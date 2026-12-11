# Technical Specification

Status: Draft | Owner: @bankole2000 | Version: 0.9 | Last updated: 2026-12-11
References: FEATURES.md, PRD.md, DESIGN.md
<!-- review:focus ADR-001, "admin-app", "customer-mobile-app", "src/auth (staff authorization)", "geoBoundaries", "src/boundaries", ADR-004 -->

## Architecture overview
{{How the apps fit together: which clients call which services, data stores, external services. A component diagram helps.}}

## Components
One row per deployable app in `apps/`, per shared package in `packages/`, and for `infra/` if used. App names match folder names, `app:` labels and release tags. Kinds: web client, mobile client, desktop client, server/API, worker, shared package, infrastructure.

| Component | Path | Kind | Stack and version | Deploys to | Owner | Requirements |
|---|---|---|---|---|---|---|
| customer-web | apps/customer-web | Web client | Vue 3, Vite and TypeScript; client from packages/api-client-ts (ADR-001) | {{hosting}} | @bankole2000 | FR-001–FR-009, FR-011–FR-014, FR-025, FR-030, FR-031, FR-035 |
| customer-mobile-app | apps/customer-mobile-app | Mobile client | Flutter (stable, pinned) for Android and iOS; client from packages/api-client-dart (ADR-001); minimum Android API 24, iOS 15 (defaults) | App Store / Google Play | @bankole2000 | FR-001–FR-009, FR-011–FR-014, FR-025, FR-030, FR-031, FR-035 |
| driver-web | apps/driver-web | Web client | Vue 3, Vite and TypeScript; client from packages/api-client-ts (ADR-001) | {{hosting}} | @bankole2000 | FR-011, FR-012, FR-015, FR-018, FR-025 |
| driver-mobile-app | apps/driver-mobile-app | Mobile client | Flutter (stable, pinned) for Android and iOS; client from packages/api-client-dart (ADR-001); minimum Android API 24, iOS 15 (defaults) | App Store / Google Play | @bankole2000 | FR-004, FR-007, FR-010, FR-011, FR-012, FR-015–FR-018, FR-025, FR-031–FR-033, FR-035 |
| admin-web | apps/admin-web | Web client | Vue 3, Vite and TypeScript; client from packages/api-client-ts (ADR-001) | {{hosting}} | @bankole2000 | FR-018–FR-029, FR-031 |
| admin-app | apps/admin-app | Mobile client, desktop client | Flutter (stable, pinned) for Windows, macOS, Android and iOS; client from packages/api-client-dart (ADR-001); minimum OS versions set when the app is created | App Store / Google Play; {{desktop distribution}} | @bankole2000 | FR-018–FR-029, FR-031 |
| api | apps/api | Server/API | Rust (stable, pinned in rust-toolchain.toml), axum on tokio, sqlx with migrations, Postgres 17 with PostGIS 3 (ADR-001) | {{hosting}} | @bankole2000 | FR-001–FR-035 |
| worker | apps/worker | Worker | Rust, same Cargo workspace and database layer as api (ADR-001) | {{hosting}} | @bankole2000 | FR-004, FR-006, FR-012, FR-014, FR-018, FR-034 |
| api-contract | packages/api-contract | Shared package | OpenAPI 3.1 spec generated from the api with utoipa, committed as openapi.json; typed clients are generated from it into packages/api-client-ts and packages/api-client-dart | Not deployed | @bankole2000 | — |
| api-client-ts | packages/api-client-ts | Shared package | TypeScript types generated with openapi-typescript and an openapi-fetch wrapper, in a pnpm workspace; used by the Vue apps | Not deployed | @bankole2000 | — |
| api-client-dart | packages/api-client-dart | Shared package | Dart client generated from openapi.json without a JVM, in a pub workspace; used by the Flutter apps | Not deployed | @bankole2000 | — |

## Local development
Defaults that avoid the usual clashes on a developer machine; change them only with a reason.
- **Ports:** uncommon ones, so the apps don't collide with other local tools (3000, 5173, 8000 and 8080 are often taken): api 18081, Postgres 15481 (chosen to stay clear of other projects and their Postgres containers); admin-web 13000, driver-web 13001, customer-web 13002 (Vite dev servers on `127.0.0.1`). Record each app's port in its `.env.example`.
- **Host:** use `127.0.0.1`, not `localhost`, in URLs and bind addresses. `localhost` can resolve to IPv6 first, which adds a delay to every database connection on some systems and makes some dev servers listen on IPv6 only.
- **Databases and other services** run in `docker-compose.yml` (committed) with trust authentication on `127.0.0.1` for local use and CI only, so no password sits in the repository. Each developer's extra services (caches, queues, other databases) go in a gitignored `docker-compose.override.yml`, which Compose loads automatically; commented-out services there cost nothing until needed. Turn off automatic restarts for local containers.
- **CORS:** each server reads the allowed client origins from configuration (e.g. `API_CORS_ORIGINS`), with defaults for every local client: the web dev server and the desktop and mobile shells.

## Repository and workspace
- Monorepo tooling: see ADR-001. A Cargo workspace at the repository root holds the Rust apps (api, later worker); a pnpm workspace holds the Vue apps and TypeScript packages, and a Dart pub workspace holds the Flutter apps and Dart packages (ADR-001).
- Dependency rules: apps may depend on packages; packages never depend on apps; apps never import from another app's folder.
- {{Naming, code style, generated-code locations}}

Commands are listed in the README [Commands](../README.md#commands) section, not here.

## Modules
Significant modules within each component.

| Component | Module | Responsibility | Dependencies | Requirements |
|---|---|---|---|---|
| {{Component}} | {{Module}} | {{Purpose}} | {{Dependencies}} | FR-001 |
| api | `src/auth` (staff authorization) | Permission keys defined once in `src/auth/permissions.rs` and synced to the `permissions` table on startup; `StaffIdentity` extractor with `require(Permission)` returning 403 `forbidden`; only active staff hold permissions. Roles are data (`roles`, `role_permissions`, `staff_roles`; ADR-003). **Drafted default role sets, for the owner to change** (seeded in `migrations/20261127000000_staff_rbac.sql`): admin = every permission; operations = driver.view/approve/suspend, customer.view/suspend, ticket.view/reply/assign; finance = driver.view, payout.view/approve, refund.create, report.view; there is no HR role (dropped 2026-11-28; a migration removes it). Admins will define roles and their permissions through the api (FT-118, proposed) | Postgres; sign-in (`src/auth/session.rs`) puts the identity on the request | FR-019 |
| api | `src/auth` (staff sign-in and sessions) | Two-step sign-in (`sign_in.rs`): email and password (argon2id) give a challenge, a TOTP code (RFC 6238, SHA-1, 6 digits, 30 s, one step of drift, each step accepted once) completes it. First admin from `api create-admin`, which prints a one-time enrolment token for `POST /staff/enrolment`. Sessions (`session.rs`, ADR-003): 256-bit tokens, only their SHA-256 hash stored, idle expiry moved forward on each use, refused once revoked or the staff member is not active. TOTP secrets encrypted with AES-256-GCM (`TOTP_ENCRYPTION_KEY`, staff id as associated data). Failed attempts limited per account and per IP (`rate_limit.rs`) | Postgres | FR-019 |
| api | `src/staff` (staff accounts) | Invite (`invited` account plus a single-use invitation, which is an enrolment token valid for `STAFF_INVITE_TTL_HOURS`, default 168; accepting it through `POST /staff/enrolment` and the first code makes the account `active`), reissue invitations, change roles, archive (revokes every session at once, ends invitations) and restore (`active` with existing credentials if enrolled, else `invited`). Invitations go through the swappable `InvitationSender` (`invitation.rs`): development logs them, every other environment refuses (503) until an email provider is chosen. The last active holder of `staff.edit_role` cannot be archived or demoted (409 `last_admin`; checked by permission under a transaction advisory lock). Every change is audited in its transaction | Postgres; `src/auth`, `src/audit` | FR-019, FR-022 |
| api | `src/boundaries`, `src/service_areas` (service areas) | `api import-boundaries` loads geoBoundaries states and LGAs into `admin_areas` (MultiPolygon, SRID 4326; upsert by code; an LGA's state is found spatially). Admins mark states served, group LGAs of one state into cities (an LGA in at most one active city, enforced by a partial unique index; the city's boundary is the union of its LGAs) and add inter-state routes (one per ordered pair of served states). Nothing is deleted; cities and routes are deactivated. Other modules call `service_areas::city_at(db, lon, lat)` and `service_areas::route(db, from, to)`. Reading needs `service_area.edit` or `fare_rule.edit`, writing `service_area.edit`; every change is audited with its reason | Postgres with PostGIS; `src/auth`, `src/audit` | FR-028 |
| api | `src/audit` (audit entries) | `audit::record` writes an `audit_entries` row (who, action, record type and id, before/after JSON, reason, request id, time) inside the transaction of the change, so both commit or neither does; the table is append-only (a trigger rejects updates and deletes) | Postgres | FR-022 |

## Domain and data model
Start from the resources (R-) in FEATURES.md: each stored resource becomes an entity, "Belongs to" becomes a relationship, and derived resources become queries or views. The users (U-) and the actions each may take (the coverage matrix) become the roles and permissions.

{{Entities, fields, relationships, constraints, indexes, migrations. Which component owns each data store.}}

## API and integrations
| ID | Operation | Input/output | Auth and errors | Requirement |
|---|---|---|---|---|
| API-001 | {{Method/path or operation}} | {{Contract}} | {{Policy/errors}} | FR-001 |
| API-STAFF-01 | `POST /staff/enrolment` | `{token, password}` → `{challenge, expires_at, totp: {secret, otpauth_uri, algorithm, digits, period}}` | Public; one-time enrolment token. 401 `invalid_enrolment_token`, 422 `invalid_request` (password length) | FR-019 |
| API-STAFF-02 | `POST /staff/sign-in` | `{email, password}` → `{challenge, expires_at}` | Public. 401 `invalid_credentials` (same for unknown email), 403 `totp_enrolment_required`, 429 `rate_limited` with `Retry-After` | FR-019 |
| API-STAFF-03 | `POST /staff/sign-in/verify` | `{challenge, code}` → `{token, token_type: "Bearer", expires_at, staff}` | Public. 401 `invalid_code`, 401 `challenge_expired` (expired, used or unknown), 429 `rate_limited` | FR-019 |
| API-STAFF-04 | `POST /staff/sign-out` | → 204 | Staff session. 401 `unauthenticated` | FR-019 |
| API-STAFF-05 | `GET /staff/me` | → `{id, email, name, status, roles, permissions}` | Staff session. 401 `unauthenticated` | FR-019 |
| API-STAFF-06 | `GET /staff`, `GET /staff/{id}` | → `{staff: [StaffMember]}` / `StaffMember` = `{id, email, name, status, roles, created_at, archived_at, invitation_expires_at}`; list not paginated (tens of staff) | `staff.view`. 401 `unauthenticated`, 403 `forbidden`, 404 `not_found` | FR-019 |
| API-STAFF-07 | `POST /staff` | `{email, name, role, reason?}` → 201 `StaffMember` (status `invited`; never the token) | `staff.create`. 409 `email_taken`, 422 `invalid_request` (`details.fields`), 503 `invitation_delivery_unavailable` / `invitation_delivery_failed` (nothing created) | FR-019, FR-022 |
| API-STAFF-08 | `POST /staff/{id}/invitation` | → `StaffMember`; new invitation, earlier ones end | `staff.create`. 404, 409 `not_invited`, 503 as above | FR-019, FR-022 |
| API-STAFF-09 | `PATCH /staff/{id}` | `{role, reason?}` → `StaffMember`; replaces the roles | `staff.edit_role`. 404, 409 `last_admin`, 422 `invalid_request` | FR-019, FR-022 |
| API-STAFF-10 | `POST /staff/{id}/archive` | `{reason}` → `StaffMember`; revokes every session, ends invitations | `staff.archive`. 404, 409 `cannot_archive_self` / `last_admin` / `already_archived`, 422 `invalid_request` | FR-019, FR-022 |
| API-STAFF-11 | `POST /staff/{id}/restore` | `{reason}` → `StaffMember` (`active` if enrolled, else `invited`) | `staff.restore`. 404, 409 `not_archived`, 422 `invalid_request` | FR-019, FR-022 |

{{External integrations, timeouts, retries, idempotency, events/workflows where needed}}

### Error responses
Every error response from a server has the same JSON body, with `Content-Type: application/json`:

```json
{"error": {"code": "not_found", "message": "The requested resource was not found.", "request_id": "…", "details": null}}
```

- `code`: stable snake_case identifier clients branch on (e.g. `not_found`, `forbidden`, `unauthenticated`, `invalid_request`, `rate_limited`, `internal`). New codes may be added; existing ones never change meaning.
- `message`: human-readable, safe to show; never contains internal details (those are logged).
- `request_id`: the request's `x-request-id` (sent by the client or generated), also returned as a response header and present on every log line for the request.
- `details`: an object with code-specific data (e.g. which fields are invalid), or null.

### API contracts
Every server app has a contract package. List every consumer, including other servers.

| Provider | Contract | Consumers | Consumer auth | Compatibility rule |
|---|---|---|---|---|
| api | packages/api-contract | customer-web, customer-mobile-app | Customer sessions (phone and one-time code) | Installed-client window (below) |
| api | packages/api-contract | driver-web, driver-mobile-app | Driver sessions (phone and one-time code) | Installed-client window (below) |
| api | packages/api-contract | admin-web, admin-app | Staff sessions (email, password and second factor), checked per role | Installed-client window (below), for admin-app |
| Starpath (separate repository, Bankole2000/starpath) | Starpath's versioned OpenAPI (`/v1`) | api (server-to-server: routes, matrix, geocoding, tracking; from M2) | Starpath application credentials for Chitty, held only by the api | Starpath's own compatibility policy (its M12); Chitty pins the Starpath API version it was tested against |
| api | packages/api-contract | mcp (server-to-server; planned for M6, added to the project setup when built) | Service credentials, acting for the person who granted the assistant connection; never that person's own session token | Rolling-deploy window |

The worker has no api of its own: it reads and writes the same data store as the api and takes jobs from a queue, so it deploys together with the api and follows the rolling-deploy rule below for shared data and job formats.

### API compatibility
- Clients and servers use generated or shared types from the contract package; they don't hand-write request shapes.
- Versioning: {{e.g. additive changes only within /v1; breaking changes need /v2}}.
- Installed clients (mobile, desktop) cannot be force-updated instantly. A provider with installed-client consumers supports every client version released in the last {{N months / N versions}}.
- Server-to-server: services deploy independently, so for the duration of a rollout both the old and new version of each service are live. Every change must work with the previous version of each consumer and provider.
- Breaking a field or endpoint: add the replacement → release consumers that use it → wait out the compatibility window → remove the old one. Record each step in an ADR.
- Forced upgrade: {{how an installed client learns its version is unsupported, e.g. a minimum-version endpoint checked at startup}}.

## Infrastructure
- Tool and layout: see ADR-002 and `infra/AGENTS.md`. {{e.g. modules/ plus environments/<env>/}}
- What it manages: {{networks, databases, hosting, DNS, queues, secret store entries; per environment}}
- What it does not manage: {{e.g. app stores, third-party SaaS configured by hand; list them so nothing is forgotten}}
- State: {{remote backend and locking}}. Applying changes is a release step (DEPLOYMENT.md).

## Third-party services and costs
| Service | Used by | Purpose | Plan / tier | Expected monthly cost | Limits and lock-in notes |
|---|---|---|---|---|---|
| Paystack | api, worker | Card and bank transfer payments, wallet top-ups, refunds; possibly driver payouts | {{Free / paid tier}} | {{Estimate}} | Which provider handles which method and payouts is an open decision (PRD) |
| OPay | api, worker | Card and bank transfer payments, wallet top-ups; possibly driver payouts | {{Free / paid tier}} | {{Estimate}} | As for Paystack; keep both behind one payment interface so either can be switched off |
| Starpath (Bankole2000/starpath) | api; clients for map display | Routing, distance and duration (fares, driver matching), geocoding and place search, vector tiles, live tracking (ADR-004) | Self-hosted by the owner | Hosting cost of the Starpath deployment, shared with the owner's other products | Chitty depends on Starpath's delivery schedule (its M3 to M6) and uptime; clients credit OpenStreetMap (ODbL) |
| geoBoundaries (www.geoboundaries.org) | api (`api import-boundaries`); every client that shows boundaries | Official state (ADM1) and LGA (ADM2) boundaries of Nigeria, imported once into `admin_areas` for service areas (FT-068) | Open data, gbOpen release pinned in `src/boundaries.rs` (URLs and SHA-256 checksums) | Free | Licence CC BY 4.0: clients that show boundaries credit "Administrative boundaries © geoBoundaries (www.geoboundaries.org), CC BY 4.0" (`boundaries::ATTRIBUTION`). Downloaded only by the import command, never at runtime, in tests or CI. LGAs have no ISO code, so their codes are the release's shape ids; moving to another release means checking cities keep their LGAs |

## Error handling
{{How errors are classified, surfaced to users (messages, codes) and to developers; retry and fallback rules; offline behavior for mobile and desktop; what must never be shown to users}}

## Logging and observability
{{What each component logs and at which level, structured format, request/correlation IDs passed from client to server and between services, crash reporting for mobile and desktop, what must never be logged (secrets, personal data), metrics and tracing. Alerting and dashboards are in DEPLOYMENT.md.}}

## Security and privacy
- Client apps (web, mobile, desktop) are public: their code and configuration ship to users. They hold no secrets; anything they can access, an attacker can too. All authorization is enforced server-side.
- Internal apps (e.g. admin, ops) are still public on the internet unless the network says otherwise; they rely on server-side authorization like any other client.
- Server-to-server calls use service credentials scoped to what the caller needs, never a forwarded user token.
- {{Identity, permissions, input validation, secrets storage, sensitive data, threat mitigations, retention}}

## Technical decisions
| ID | Decision | Rationale | Status |
|---|---|---|---|
| ADR-001 | Stack and workspace: Rust in a Cargo workspace (apps/api, apps/worker); axum on tokio; sqlx (compile-checked SQL, migrations) on Postgres 17 with PostGIS; OpenAPI generated with utoipa into packages/api-contract | SeaORM: less SQL but weaker PostGIS support. Separate services per client: rejected, one api serves every client by role. Clients (@bankole2000, 2026-11-28): Vue 3 with Vite and TypeScript for the web apps; Flutter for the mobile apps and the admin app (mobile and desktop); typed clients generated from openapi.json (packages/api-client-ts, packages/api-client-dart). Alternatives considered: TypeScript everywhere (React, Expo, Tauri), which shares more code across clients; Rust clients (Leptos, Dioxus), whose mobile support is immature. Flutter was chosen for performance on low-end Android phones and one codebase for the admin app's mobile and desktop builds | Accepted (@bankole2000, 2026-11-26; clients 2026-11-28) |
| ADR-002 | Infrastructure-as-code tool: {{tool, or "none: managed hosting configured by hand"}} | {{Alternatives and tradeoffs; state storage}} | Proposed |
| ADR-003 | Sessions: opaque random tokens; only their hash is stored in Postgres, with expiry and last use. Authorization checks permissions; roles are data that map to permissions, so changing what a role may do needs no code change | JWT access and refresh tokens: no lookup per request, but sign-out, archiving staff (FT-064) and revoking assistants only take effect when the token expires | Accepted (@bankole2000, 2026-11-26) |
| ADR-004 | Maps, routing, geocoding and live tracking come from Starpath (Bankole2000/starpath), the owner's self-hosted geospatial platform, which runs Valhalla, VROOM, vector tiles for MapLibre, Nominatim or Pelias and WebSocket tracking behind one versioned REST API. Chitty is one Starpath application with its own credentials and isolated data. Chitty does not run a routing engine, tile server or geocoder of its own. apps/api calls Starpath server to server (routes and matrices for fares and driver matching; geocoding; tracking) through a `Geo` interface in apps/api, so tests use a fake and Starpath's API can change behind one module. Starpath credentials live only in the api. Clients render maps with MapLibre (`maplibre-gl` in the Vue apps, `maplibre_gl` in the Flutter apps) and credit OpenStreetMap (ODbL). Still open (PRD, Open decisions): whether clients load tiles and live positions from Starpath directly or through apps/api, and what Chitty uses if Starpath's routing, tiles, geocoding and tracking are not ready when M2 starts | Owner's decision (2026-12-11): one geospatial platform shared by the owner's location-based products instead of a separate map stack in each. Alternatives: running Valhalla, tiles and a geocoder inside Chitty (duplicates Starpath); Google Maps or Mapbox (paid per request, terms tie results to their maps). Starpath delivers these in its M3 (routing), M4 (tiles), M5 (geocoding) and M6 (live tracking); it is in its M1 as of 2026-12-11, so Chitty's M2 depends on Starpath's schedule | Proposed |

## Open decisions and approval
{{Human approver, revision, unresolved risks}}
