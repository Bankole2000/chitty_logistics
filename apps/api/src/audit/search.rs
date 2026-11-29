//! Searching the audit log (FT-067, FR-023): admins find who changed what and when.
//!
//! - `GET /audit-entries` (`audit.view`): entries newest first, optionally only those by one
//!   staff member (`actor_id`), about one kind of record (`record_type`) or one record
//!   (`record_type` and `record_id`), and within a time range (`from`, `to`). Filters combine.
//!
//! Pages are cut by an opaque cursor (keyset on `created_at` then `id`, both descending), so
//! every entry appears exactly once across pages even when entries are added meanwhile (new
//! ones are newer than any cursor and only show on a fresh first page). `limit` defaults to
//! [`DEFAULT_LIMIT`] and may be at most `AUDIT_PAGE_MAX` (default 200).
//!
//! The log is read-only here; entries stay append-only (crate::audit).

use axum::{
    Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    http::StatusCode,
    routing::get,
};
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::{Permission, StaffIdentity},
    error::{ApiError, ErrorBody, code_for_status},
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new().route("/audit-entries", get(list))
}

/// Page size when `limit` is not given (lowered to `AUDIT_PAGE_MAX` if that is smaller).
pub const DEFAULT_LIMIT: u32 = 50;

/// Longest `record_type` and `record_id` accepted as filters.
const FILTER_MAX_LENGTH: usize = 200;

// --- Requests and responses ---

/// Query parameters of `GET /audit-entries`. All optional; given filters combine (AND).
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
    /// Only entries by this staff member (the actor's id).
    #[param(value_type = Option<Uuid>)]
    pub actor_id: Option<String>,
    /// Only entries about this kind of record, e.g. `staff`, `driver`, `fare_rule`.
    #[param(example = "staff")]
    pub record_type: Option<String>,
    /// Only entries about this record; needs `record_type`.
    pub record_id: Option<String>,
    /// Only entries at or after this time (ISO 8601 / RFC 3339 date-time with offset, e.g.
    /// `2026-11-01T00:00:00Z`).
    #[param(value_type = Option<DateTime<Utc>>)]
    pub from: Option<String>,
    /// Only entries at or before this time (ISO 8601 / RFC 3339 date-time with offset).
    #[param(value_type = Option<DateTime<Utc>>)]
    pub to: Option<String>,
    /// Entries per page: 1 to `AUDIT_PAGE_MAX` (default 200); default 50.
    #[param(value_type = Option<u32>, minimum = 1, example = 50)]
    pub limit: Option<String>,
    /// `next_cursor` of the previous page; omit for the first page.
    pub cursor: Option<String>,
}

/// The staff member who made a change.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuditActor {
    pub id: Uuid,
    #[schema(example = "Ada Obi")]
    pub name: String,
    #[schema(example = "ada@example.com")]
    pub email: String,
}

/// The record a change was made to.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuditRecord {
    /// The kind of record, e.g. `staff`, `driver`, `fare_rule`.
    #[serde(rename = "type")]
    #[schema(example = "staff")]
    pub record_type: String,
    /// The record's id within its kind.
    pub id: String,
}

/// One audit entry: who changed which record, how, when and why.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuditLogEntry {
    pub id: Uuid,
    /// Who made the change; null for changes made by the system.
    #[schema(required = true)]
    pub actor: Option<AuditActor>,
    /// What was done, e.g. `staff.archive`.
    #[schema(example = "staff.archive")]
    pub action: String,
    pub record: AuditRecord,
    /// Why, as given by the staff member; null when none was given.
    #[schema(required = true)]
    pub reason: Option<String>,
    /// The `x-request-id` of the request that made the change, linking it to the logs.
    #[schema(required = true)]
    pub request_id: Option<String>,
    /// When the change was made.
    pub created_at: DateTime<Utc>,
    /// The recorded state before the change; null when the record was created.
    #[schema(value_type = Option<Object>, required = true)]
    pub before: Option<Value>,
    /// The recorded state after the change; null when the record was removed.
    #[schema(value_type = Option<Object>, required = true)]
    pub after: Option<Value>,
}

/// A page of audit entries.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuditEntryPage {
    /// Matching entries, newest first.
    pub entries: Vec<AuditLogEntry>,
    /// Pass as `cursor` for the next page; null on the last page.
    #[schema(required = true)]
    pub next_cursor: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    actor_id: Option<Uuid>,
    actor_name: Option<String>,
    actor_email: Option<String>,
    action: String,
    record_type: String,
    record_id: String,
    reason: Option<String>,
    request_id: Option<String>,
    created_at: DateTime<Utc>,
    before: Option<Value>,
    after: Option<Value>,
}

impl From<Row> for AuditLogEntry {
    fn from(r: Row) -> Self {
        let actor = match (r.actor_id, r.actor_name, r.actor_email) {
            (Some(id), Some(name), Some(email)) => Some(AuditActor { id, name, email }),
            _ => None,
        };
        Self {
            id: r.id,
            actor,
            action: r.action,
            record: AuditRecord {
                record_type: r.record_type,
                id: r.record_id,
            },
            reason: r.reason,
            request_id: r.request_id,
            created_at: r.created_at,
            before: r.before,
            after: r.after,
        }
    }
}

// --- Validation ---

fn invalid(field: &'static str, problem: &'static str, message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid_request", message)
        .with_details(json!({"fields": {field: problem}}))
}

/// Present and not blank, trimmed.
fn given(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn time(v: &Option<String>, field: &'static str) -> Result<Option<DateTime<Utc>>, ApiError> {
    given(v)
        .map(|s| {
            DateTime::parse_from_rfc3339(s)
                .map(|t| t.with_timezone(&Utc))
                .map_err(|_| {
                    invalid(
                        field,
                        "format",
                        "Give the time as an ISO 8601 date-time with a time zone, e.g. 2026-11-01T00:00:00Z.",
                    )
                })
        })
        .transpose()
}

fn text_filter(v: &Option<String>, field: &'static str) -> Result<Option<String>, ApiError> {
    match given(v) {
        Some(s) if s.chars().count() > FILTER_MAX_LENGTH => Err(invalid(
            field,
            "length",
            "Filters must have at most 200 characters.",
        )),
        other => Ok(other.map(str::to_string)),
    }
}

/// A position in the log: the last entry of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cursor {
    created_at: DateTime<Utc>,
    id: Uuid,
}

impl Cursor {
    fn encode(&self) -> String {
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!(
            "{}:{}",
            self.created_at.timestamp_micros(),
            self.id
        ))
    }

    fn decode(s: &str) -> Option<Self> {
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(s)
            .ok()?;
        let text = String::from_utf8(bytes).ok()?;
        let (micros, id) = text.split_once(':')?;
        Some(Self {
            created_at: DateTime::from_timestamp_micros(micros.parse().ok()?)?,
            id: id.parse().ok()?,
        })
    }
}

/// The validated query.
#[derive(Debug)]
struct Search {
    actor_id: Option<Uuid>,
    record_type: Option<String>,
    record_id: Option<String>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: u32,
    after: Option<Cursor>,
}

impl Search {
    fn parse(q: &AuditQuery, page_max: u32) -> Result<Self, ApiError> {
        let actor_id = given(&q.actor_id)
            .map(|s| {
                s.parse::<Uuid>()
                    .map_err(|_| invalid("actor_id", "format", "actor_id must be a staff id."))
            })
            .transpose()?;
        let record_type = text_filter(&q.record_type, "record_type")?;
        let record_id = text_filter(&q.record_id, "record_id")?;
        if record_id.is_some() && record_type.is_none() {
            return Err(invalid(
                "record_type",
                "required",
                "Give record_type with record_id: record ids are unique only within a type.",
            ));
        }
        let from = time(&q.from, "from")?;
        let to = time(&q.to, "to")?;
        if let (Some(f), Some(t)) = (from, to)
            && f > t
        {
            return Err(invalid("to", "before_from", "to must not be before from."));
        }
        let limit = match given(&q.limit) {
            None => DEFAULT_LIMIT.min(page_max),
            Some(s) => match s.parse::<u32>() {
                Ok(n) if (1..=page_max).contains(&n) => n,
                _ => {
                    return Err(invalid(
                        "limit",
                        "range",
                        &format!("limit must be a whole number from 1 to {page_max}."),
                    ));
                }
            },
        };
        let after = given(&q.cursor)
            .map(|s| {
                Cursor::decode(s).ok_or_else(|| {
                    invalid(
                        "cursor",
                        "format",
                        "Use the next_cursor of the previous page, unchanged.",
                    )
                })
            })
            .transpose()?;
        Ok(Self {
            actor_id,
            record_type,
            record_id,
            from,
            to,
            limit,
            after,
        })
    }

    /// The query, with every value bound (never formatted into the SQL).
    fn query(&self) -> QueryBuilder<Postgres> {
        let mut q = QueryBuilder::new(
            "SELECT a.id, a.staff_id AS actor_id, s.name AS actor_name, s.email AS actor_email,
                    a.action, a.record_type, a.record_id, a.reason, a.request_id, a.created_at,
                    a.before, a.after
             FROM audit_entries a LEFT JOIN staff s ON s.id = a.staff_id
             WHERE TRUE",
        );
        if let Some(id) = self.actor_id {
            q.push(" AND a.staff_id = ").push_bind(id);
        }
        if let Some(t) = &self.record_type {
            q.push(" AND a.record_type = ").push_bind(t.clone());
        }
        if let Some(id) = &self.record_id {
            q.push(" AND a.record_id = ").push_bind(id.clone());
        }
        if let Some(from) = self.from {
            q.push(" AND a.created_at >= ").push_bind(from);
        }
        if let Some(to) = self.to {
            q.push(" AND a.created_at <= ").push_bind(to);
        }
        if let Some(c) = self.after {
            q.push(" AND (a.created_at, a.id) < (")
                .push_bind(c.created_at)
                .push(", ")
                .push_bind(c.id)
                .push(")");
        }
        // One extra row tells whether there is a next page.
        q.push(" ORDER BY a.created_at DESC, a.id DESC LIMIT ")
            .push_bind(i64::from(self.limit) + 1);
        q
    }
}

// --- Handler ---

/// `GET /audit-entries`
#[utoipa::path(
    get,
    path = "/audit-entries",
    tag = "audit",
    operation_id = "audit_entries_list",
    summary = "Search the audit log by staff member, record and date",
    description = "Audit entries newest first (by time, then id), optionally filtered by the staff member who made the change (`actor_id`), the kind of record (`record_type`), one record (`record_type` with `record_id`) and a time range (`from` and `to`, both inclusive, ISO 8601 date-times with a time zone). Filters combine. Paginated with `limit` (default 50, at most `AUDIT_PAGE_MAX`, default 200) and `cursor` (the previous page's `next_cursor`); across pages every entry appears once. Entries cannot be changed or deleted. Needs `audit.view`.",
    params(AuditQuery),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "A page of matching entries.", body = AuditEntryPage),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `audit.view`.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a bad `actor_id`, `from`, `to`, `limit` or `cursor`, `to` before `from`, or `record_id` without `record_type` (`details.fields`).", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    staff: StaffIdentity,
    query: Result<Query<AuditQuery>, QueryRejection>,
) -> Result<Json<AuditEntryPage>, ApiError> {
    staff.require(Permission::AuditView)?;
    let Query(query) = query.map_err(|e| {
        let status = e.status();
        ApiError::new(status, code_for_status(status), e.body_text())
    })?;
    let search = Search::parse(&query, state.config.audit_page_max)?;
    let mut query = search.query();
    let mut rows: Vec<Row> = query.build_query_as().fetch_all(&state.db).await?;
    let limit = search.limit as usize;
    let next_cursor = if rows.len() > limit {
        rows.truncate(limit);
        rows.last().map(|r| {
            Cursor {
                created_at: r.created_at,
                id: r.id,
            }
            .encode()
        })
    } else {
        None
    };
    Ok(Json(AuditEntryPage {
        entries: rows.into_iter().map(AuditLogEntry::from).collect(),
        next_cursor,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(pairs: &[(&str, &str)]) -> AuditQuery {
        let mut q = AuditQuery::default();
        for (k, v) in pairs {
            let v = Some(v.to_string());
            match *k {
                "actor_id" => q.actor_id = v,
                "record_type" => q.record_type = v,
                "record_id" => q.record_id = v,
                "from" => q.from = v,
                "to" => q.to = v,
                "limit" => q.limit = v,
                "cursor" => q.cursor = v,
                _ => unreachable!(),
            }
        }
        q
    }

    fn field(e: ApiError) -> (StatusCode, Value) {
        (e.status, e.details.unwrap()["fields"].clone())
    }

    #[test]
    fn cursor_round_trips_at_microsecond_precision() {
        let c = Cursor {
            created_at: DateTime::from_timestamp_micros(1_795_000_000_123_456).unwrap(),
            id: Uuid::new_v4(),
        };
        assert_eq!(Cursor::decode(&c.encode()), Some(c));
        assert_eq!(Cursor::decode("not a cursor"), None);
        assert_eq!(Cursor::decode(""), None);
    }

    #[test]
    fn defaults_are_the_first_page_of_50() {
        let s = Search::parse(&AuditQuery::default(), 200).unwrap();
        assert_eq!(s.limit, 50);
        assert!(s.after.is_none() && s.from.is_none() && s.actor_id.is_none());
        assert_eq!(Search::parse(&AuditQuery::default(), 20).unwrap().limit, 20);
    }

    #[test]
    fn limit_must_be_within_the_page_max() {
        assert_eq!(
            Search::parse(&q(&[("limit", "200")]), 200).unwrap().limit,
            200
        );
        for bad in ["0", "201", "-1", "ten"] {
            let e = Search::parse(&q(&[("limit", bad)]), 200).unwrap_err();
            assert_eq!(
                field(e),
                (StatusCode::UNPROCESSABLE_ENTITY, json!({"limit": "range"})),
                "{bad}"
            );
        }
    }

    #[test]
    fn dates_must_be_rfc3339_with_an_offset_and_in_order() {
        let s = Search::parse(&q(&[("from", "2026-11-01T01:00:00+01:00")]), 200).unwrap();
        assert_eq!(s.from.unwrap().to_rfc3339(), "2026-11-01T00:00:00+00:00");
        for bad in ["2026-11-01", "yesterday", "2026-13-01T00:00:00Z"] {
            let e = Search::parse(&q(&[("to", bad)]), 200).unwrap_err();
            assert_eq!(field(e).1, json!({"to": "format"}), "{bad}");
        }
        let e = Search::parse(
            &q(&[
                ("from", "2026-11-02T00:00:00Z"),
                ("to", "2026-11-01T00:00:00Z"),
            ]),
            200,
        )
        .unwrap_err();
        assert_eq!(field(e).1, json!({"to": "before_from"}));
    }

    #[test]
    fn record_id_needs_record_type_and_actor_must_be_a_uuid() {
        let e = Search::parse(&q(&[("record_id", "abc")]), 200).unwrap_err();
        assert_eq!(field(e).1, json!({"record_type": "required"}));
        let e = Search::parse(&q(&[("actor_id", "abc")]), 200).unwrap_err();
        assert_eq!(field(e).1, json!({"actor_id": "format"}));
        let e = Search::parse(&q(&[("cursor", "abc")]), 200).unwrap_err();
        assert_eq!(field(e).1, json!({"cursor": "format"}));
    }

    #[test]
    fn blank_filters_are_ignored() {
        let s = Search::parse(&q(&[("actor_id", " "), ("record_type", "")]), 200).unwrap();
        assert!(s.actor_id.is_none() && s.record_type.is_none());
    }
}
