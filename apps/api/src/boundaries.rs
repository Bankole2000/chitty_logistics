//! Official boundaries (TASK-007; FT-068): Nigeria's states and the FCT (ADM1) and its local
//! government areas (ADM2) from geoBoundaries, imported into `admin_areas` by
//! `api import-boundaries`.
//!
//! - `--download` fetches the pinned [`RELEASE`] and checks every file's SHA-256 before
//!   importing anything; a mismatch is refused and nothing changes.
//! - `--file <path> --level state|lga` imports a file already downloaded.
//!
//! Each file is imported in one transaction, upserting by code, so re-running gives the same
//! rows. Codes are the ISO 3166-2 code where geoBoundaries has one (`shapeISO`, e.g. `NG-LA`
//! for states) and the release's `shapeID` otherwise (LGAs have no ISO code). geoBoundaries
//! does not name an LGA's state, so the parent is the imported state that contains a point
//! inside the LGA (or, failing that, overlaps it most): import states first. Importing LGAs
//! also recomputes the boundaries of existing cities from their LGAs.
//!
//! The data is CC BY 4.0: clients that show boundaries credit [`ATTRIBUTION`]
//! (docs/TECHNICAL.md, Third-party services). Data files are never committed.

use std::{collections::HashSet, fmt, process::Command};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};

use crate::audit::{self, AuditEntry};

/// `admin_areas.source` of imported rows.
pub const SOURCE: &str = "geoBoundaries";
pub const LICENCE: &str = "CC BY 4.0";
/// The credit clients show next to boundaries.
pub const ATTRIBUTION: &str =
    "Administrative boundaries © geoBoundaries (www.geoboundaries.org), CC BY 4.0";

/// A level of `admin_areas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The 36 states and the FCT (geoBoundaries ADM1).
    State,
    /// The 774 local government areas (geoBoundaries ADM2).
    Lga,
}

impl Level {
    pub const fn key(self) -> &'static str {
        match self {
            Level::State => "state",
            Level::Lga => "lga",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "state" => Some(Level::State),
            "lga" => Some(Level::Lga),
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// One file of a pinned release.
#[derive(Debug, Clone, Copy)]
pub struct ReleaseFile {
    pub level: Level,
    pub url: &'static str,
    /// Lower-case hex SHA-256 of the file.
    pub sha256: &'static str,
}

/// A pinned geoBoundaries release: the files `--download` fetches, states first.
#[derive(Debug, Clone, Copy)]
pub struct Release {
    /// Stored as `admin_areas.source_version`.
    pub version: &'static str,
    pub files: &'static [ReleaseFile],
}

/// geoBoundaries gbOpen v6.0.0 for Nigeria (NGA), pinned to a commit of
/// github.com/wmgeolab/geoBoundaries, so the files cannot change under the checksums.
pub const RELEASE: Release = Release {
    version: "gbOpen v6.0.0 (9469f09)",
    files: &[
        ReleaseFile {
            level: Level::State,
            url: "https://github.com/wmgeolab/geoBoundaries/raw/9469f09/releaseData/gbOpen/NGA/ADM1/geoBoundaries-NGA-ADM1.geojson",
            sha256: "{{SHA-256 of geoBoundaries-NGA-ADM1.geojson at commit 9469f09}}",
        },
        ReleaseFile {
            level: Level::Lga,
            url: "https://github.com/wmgeolab/geoBoundaries/raw/9469f09/releaseData/gbOpen/NGA/ADM2/geoBoundaries-NGA-ADM2.geojson",
            sha256: "{{SHA-256 of geoBoundaries-NGA-ADM2.geojson at commit 9469f09}}",
        },
    ],
};

/// Why an import failed. Nothing is imported from a file that fails.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("could not download {url}: {cause}")]
    Download { url: String, cause: String },
    #[error("checksum mismatch for {url}: expected {expected}, got {actual}. Nothing was imported")]
    Checksum {
        url: String,
        expected: String,
        actual: String,
    },
    #[error("not a GeoJSON FeatureCollection: {0}")]
    Format(String),
    #[error("feature {index}: {problem}")]
    Feature { index: usize, problem: String },
    #[error("the code {0} appears more than once in the file")]
    DuplicateCode(String),
    #[error("{code} is already imported as {existing}, not {level}")]
    LevelConflict {
        code: String,
        existing: String,
        level: Level,
    },
    #[error("LGA {code} ({name}) lies in no imported state: import the states first")]
    NoParentState { code: String, name: String },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// What one file's import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub level: Level,
    pub inserted: u64,
    pub updated: u64,
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `Ok` when `bytes` has the SHA-256 `expected` (hex, any case).
pub fn verify(url: &str, bytes: &[u8], expected: &str) -> Result<(), ImportError> {
    let actual = sha256_hex(bytes);
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(ImportError::Checksum {
            url: url.into(),
            expected: expected.into(),
            actual,
        })
    }
}

/// Fetches `url` with the system `curl` (Windows 10+, macOS and Linux ship it), following
/// redirects and failing on HTTP errors. The integrity check is the pinned checksum.
pub fn curl(url: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "900",
            "--proto",
            "=https",
            url,
        ])
        .output()
        .map_err(|e| format!("could not run curl ({e})"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Downloads every file of `release` with `fetch`, checks all their checksums, then imports
/// them in order. A failed download or checksum imports nothing.
pub async fn download_and_import(
    db: &PgPool,
    release: &Release,
    fetch: impl Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<ImportReport>, ImportError> {
    let mut files = Vec::with_capacity(release.files.len());
    for file in release.files {
        tracing::info!(url = file.url, "downloading boundaries");
        let bytes = fetch(file.url).map_err(|cause| ImportError::Download {
            url: file.url.into(),
            cause,
        })?;
        verify(file.url, &bytes, file.sha256)?;
        files.push((file.level, bytes));
    }
    let mut reports = Vec::with_capacity(files.len());
    for (level, bytes) in files {
        reports.push(import_geojson(db, level, &bytes, release.version).await?);
    }
    Ok(reports)
}

/// One feature of the file, checked.
struct Area {
    code: String,
    name: String,
    geometry: String,
}

fn parse(geojson: &[u8]) -> Result<Vec<Area>, ImportError> {
    let doc: Value =
        serde_json::from_slice(geojson).map_err(|e| ImportError::Format(e.to_string()))?;
    if doc["type"] != "FeatureCollection" {
        return Err(ImportError::Format(
            "its type is not FeatureCollection".into(),
        ));
    }
    let features = doc["features"]
        .as_array()
        .ok_or_else(|| ImportError::Format("it has no features array".into()))?;
    let mut seen = HashSet::new();
    let mut areas = Vec::with_capacity(features.len());
    for (index, f) in features.iter().enumerate() {
        let problem = |p: &str| ImportError::Feature {
            index,
            problem: p.into(),
        };
        let props = &f["properties"];
        let text = |key: &str| {
            props[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let name = text("shapeName").ok_or_else(|| problem("no shapeName"))?;
        let code = text("shapeISO")
            .or_else(|| text("shapeID"))
            .ok_or_else(|| problem("neither shapeISO nor shapeID"))?;
        let geometry = &f["geometry"];
        if !matches!(geometry["type"].as_str(), Some("Polygon" | "MultiPolygon")) {
            return Err(problem("its geometry is not a Polygon or MultiPolygon"));
        }
        if !seen.insert(code.clone()) {
            return Err(ImportError::DuplicateCode(code));
        }
        areas.push(Area {
            code,
            name,
            geometry: geometry.to_string(),
        });
    }
    Ok(areas)
}

/// The geometry parameter `$1` as a valid MultiPolygon in SRID 4326.
macro_rules! geometry_sql {
    () => {
        "ST_Multi(ST_CollectionExtract(ST_MakeValid(ST_SetSRID(ST_GeomFromGeoJSON($1::text), 4326)), 3))"
    };
}

/// Imports one GeoJSON FeatureCollection of `level` areas in a transaction, upserting by code.
pub async fn import_geojson(
    db: &PgPool,
    level: Level,
    geojson: &[u8],
    source_version: &str,
) -> Result<ImportReport, ImportError> {
    let areas = parse(geojson)?;
    let mut tx = db.begin().await?;
    let mut report = ImportReport {
        level,
        inserted: 0,
        updated: 0,
    };
    for area in &areas {
        let parent = match level {
            Level::State => None,
            Level::Lga => Some(parent_state(&mut tx, area).await?),
        };
        let inserted: Option<bool> = sqlx::query_scalar(concat!(
            "INSERT INTO admin_areas (code, name, level, parent_code, boundary, source, source_version)
             VALUES ($2, $3, $4, $5, ",
            geometry_sql!(),
            ", $6, $7)
             ON CONFLICT (code) DO UPDATE SET
                 name = EXCLUDED.name, parent_code = EXCLUDED.parent_code,
                 boundary = EXCLUDED.boundary, source = EXCLUDED.source,
                 source_version = EXCLUDED.source_version, imported_at = now()
             WHERE admin_areas.level = EXCLUDED.level
             RETURNING (xmax = 0)"
        ))
        .bind(&area.geometry)
        .bind(&area.code)
        .bind(&area.name)
        .bind(level.key())
        .bind(&parent)
        .bind(SOURCE)
        .bind(source_version)
        .fetch_optional(&mut *tx)
        .await?;
        match inserted {
            Some(true) => report.inserted += 1,
            Some(false) => report.updated += 1,
            None => {
                let existing: String =
                    sqlx::query_scalar("SELECT level FROM admin_areas WHERE code = $1")
                        .bind(&area.code)
                        .fetch_one(&mut *tx)
                        .await?;
                return Err(ImportError::LevelConflict {
                    code: area.code.clone(),
                    existing,
                    level,
                });
            }
        }
    }
    if level == Level::Lga {
        recompute_city_boundaries(&mut tx).await?;
    }
    audit::record(
        &mut tx,
        &AuditEntry {
            staff_id: None,
            action: "admin_areas.import",
            record_type: "admin_areas",
            record_id: level.key().into(),
            before: None,
            after: Some(json!({
                "source": SOURCE, "source_version": source_version,
                "areas": areas.len(), "inserted": report.inserted, "updated": report.updated,
            })),
            reason: Some("api import-boundaries".into()),
            request_id: None,
        },
    )
    .await?;
    tx.commit().await?;
    tracing::info!(
        level = %level, inserted = report.inserted, updated = report.updated,
        "boundaries imported"
    );
    Ok(report)
}

/// The imported state containing a point inside the LGA or, when boundaries of the two
/// levels disagree there, the one overlapping it most.
async fn parent_state(
    tx: &mut Transaction<'_, Postgres>,
    area: &Area,
) -> Result<String, ImportError> {
    let parent: Option<String> = sqlx::query_scalar(concat!(
        "WITH g AS (SELECT ",
        geometry_sql!(),
        " AS geom)
         SELECT s.code FROM admin_areas s, g
         WHERE s.level = 'state' AND ST_Intersects(s.boundary, g.geom)
         ORDER BY ST_Covers(s.boundary, ST_PointOnSurface(g.geom)) DESC,
                  ST_Area(ST_Intersection(s.boundary, g.geom)) DESC, s.code
         LIMIT 1"
    ))
    .bind(&area.geometry)
    .fetch_optional(&mut **tx)
    .await?;
    parent.ok_or_else(|| ImportError::NoParentState {
        code: area.code.clone(),
        name: area.name.clone(),
    })
}

/// Sets every city's boundary to the union of its LGAs' current boundaries.
pub(crate) async fn recompute_city_boundaries(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE service_cities c SET boundary = u.geom
         FROM (SELECT l.city_id,
                      ST_Multi(ST_CollectionExtract(ST_Union(a.boundary), 3)) AS geom
               FROM service_city_lgas l JOIN admin_areas a ON a.code = l.lga_code
               GROUP BY l.city_id) u
         WHERE u.city_id = c.id AND c.boundary IS DISTINCT FROM u.geom",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_is_lower_case_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(
            verify(
                "u",
                b"abc",
                "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
            )
            .is_ok()
        );
        assert!(matches!(
            verify("u", b"abd", &sha256_hex(b"abc")),
            Err(ImportError::Checksum { .. })
        ));
    }

    #[test]
    fn levels_round_trip() {
        for l in [Level::State, Level::Lga] {
            assert_eq!(Level::from_key(l.key()), Some(l));
        }
        assert_eq!(Level::from_key("ward"), None);
    }

    #[test]
    fn parse_prefers_iso_codes_and_rejects_bad_features() {
        let square = json!({"type": "Polygon", "coordinates": [[[0,0],[1,0],[1,1],[0,1],[0,0]]]});
        let doc = |features: Value| {
            json!({"type": "FeatureCollection", "features": features}).to_string()
        };
        let areas = parse(
            doc(json!([
                {"type": "Feature", "properties": {"shapeName": "Lagos", "shapeISO": "NG-LA", "shapeID": "X1"}, "geometry": square},
                {"type": "Feature", "properties": {"shapeName": "Ikeja", "shapeISO": "", "shapeID": "X2"}, "geometry": square},
            ]))
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(areas[0].code, "NG-LA");
        assert_eq!(areas[1].code, "X2");

        let point = json!({"type": "Point", "coordinates": [0, 0]});
        assert!(matches!(
            parse(doc(json!([{"type": "Feature", "properties": {"shapeName": "A", "shapeID": "1"}, "geometry": point}])).as_bytes()),
            Err(ImportError::Feature { index: 0, .. })
        ));
        assert!(matches!(
            parse(doc(json!([
                {"type": "Feature", "properties": {"shapeName": "A", "shapeID": "1"}, "geometry": square},
                {"type": "Feature", "properties": {"shapeName": "B", "shapeID": "1"}, "geometry": square},
            ])).as_bytes()),
            Err(ImportError::DuplicateCode(_))
        ));
        assert!(matches!(parse(b"[]"), Err(ImportError::Format(_))));
    }
}
