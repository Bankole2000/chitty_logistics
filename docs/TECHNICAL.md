# Technical Specification

Status: Draft | Owner: @bankole2000 | Version: 0.9 | Last updated: 2026-12-11
References: FEATURES.md, PRD.md, DESIGN.md, Starpath (`starpath.md` in the Starpath repository)
<!-- review:focus ADR-001, ADR-004, "admin-app", "customer-mobile-app", "src/auth (staff authorization)", "geoBoundaries", "src/boundaries", "Geospatial services (Starpath)", "packages/geo" -->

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
| geo | packages/geo (created with the first M2 task that needs it) | Shared package | Rust crate in the Cargo workspace: the `GeoProvider` interface, its Starpath implementation (types generated from Starpath's published OpenAPI, pinned version) and the development stand-in (ADR-004); used by api and worker | Not deployed | @bankole2000 | FR-003–FR-005, FR-011, FR-016, FR-024, FR-030, FR-031, FR-034 |

## Local development
Defaults that avoid the usual clashes on a developer machine; change them only with a reason.
- **Ports:** uncommon ones, so the apps don't collide with other local tools (3000, 5173, 8000 and 8080 are often taken): api 18081, Postgres 15481 (chosen to stay clear of other projects and their Postgres containers); admin-web 13020, driver-web 13021, customer-web 13022 (Vite dev servers on `127.0.0.1`; moved from 13000 to 13002 on 2026-12-11, which platform_core and RaveConnect use). A local Starpath uses 19400 to 19499. Record each app's port in its `.env.example`.
- **Host:** use `127.0.0.1`, not `localhost`, in URLs and bind addresses. `localhost` can resolve to IPv6 first, which adds a delay to every database connection on some systems and makes some dev servers listen on IPv6 only.
- **Databases and other services** run in `docker-compose.yml` (committed) with trust authentication on `127.0.0.1` for local use and CI only, so no password sits in the repository. Each developer's extra services (caches, queues, other databases) go in a gitignored `docker-compose.override.yml`, which Compose loads automatically; commented-out services there cost nothing until needed. Turn off automatic restarts for local containers.
- **CORS:** each server reads the allowed client origins from configuration (e.g. `API_CORS_ORIGINS`), with defaults for every local client: the web dev server and the desktop and mobile shells.
- **Maps and location:** locally and in CI the api uses the geo stand-in (`GEO_PROVIDER=stand-in`), so no Starpath is needed. To run against a real one, set `GEO_PROVIDER=starpath`, `STARPATH_URL` and `STARPATH_API_KEY` (Geospatial services, below). A local Starpath uses its own port block, 19400 to 19499 (gateway 19480, tracking 19482), so it runs beside this project without clashes.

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
| api | packages/api-contract | mcp (server-to-server; planned for M6, added to the project setup when built) | Service credentials, acting for the person who granted the assistant connection; never that person's own session token | Rolling-deploy window |
| Starpath gateway and tracking (external, provider) | Starpath's `packages/contracts` (`openapi/gateway.v1.yaml`, `openapi/tracking.v1.yaml`, `asyncapi/tracking.v1.yaml`), pinned in packages/geo | api, worker (through packages/geo); driver-mobile-app sends positions to Starpath tracking only, with a session-scoped device token | Chitty's Starpath application credential (api and worker only); device tokens issued per driver session | Starpath's rules: additive within `/v1`, `COMPAT_WINDOW_MONTHS` (default 12) for installed clients |

The worker has no api of its own: it reads and writes the same data store as the api and takes jobs from a queue, so it deploys together with the api and follows the rolling-deploy rule below for shared data and job formats.

### API compatibility
- Clients and servers use generated or shared types from the contract package; they don't hand-write request shapes.
- Versioning: {{e.g. additive changes only within /v1; breaking changes need /v2}}.
- Installed clients (mobile, desktop) cannot be force-updated instantly. A provider with installed-client consumers supports every client version released in the last {{N months / N versions}}.
- Server-to-server: services deploy independently, so for the duration of a rollout both the old and new version of each service are live. Every change must work with the previous version of each consumer and provider.
- Breaking a field or endpoint: add the replacement → release consumers that use it → wait out the compatibility window → remove the old one. Record each step in an ADR.
- Forced upgrade: {{how an installed client learns its version is unsupported, e.g. a minimum-version endpoint checked at startup}}.

## Geospatial services (Starpath)
Routing, maps, geocoding and live tracking come from Starpath, the shared self-hosted geospatial platform (ADR-004), not from a commercial maps provider or engines of Chitty's own. Service areas stay in Chitty's own PostGIS (`src/boundaries`, `src/service_areas`): they are Chitty's business rules, not shared geography.

| Chitty needs | Requirements | Starpath capability | Starpath milestone |
|---|---|---|---|
| Road distance, duration and route geometry for fare estimates and trip records | FR-003, FR-011, FR-017 | `POST /v1/routes` (car profile) | M3 |
| The nearest eligible driver by road time | FR-004 | `GET /v1/tracking/nearby` for candidates, `POST /v1/matrix` to rank them | M6, M3 |
| Searching for pickup and drop-off places; the address of a map pin | FR-003, FR-004, FR-012, FR-013 | `GET /v1/geocode`, `/v1/reverse-geocode`, `/v1/places` | M5 |
| Maps in the customer, driver and staff apps (driver on the way, routes, the operations live map) | FR-005, FR-011, FR-024, FR-030, FR-031 | Vector tiles and styles, rendered with MapLibre | M4 |
| Driver positions, live tracking and position history | FR-005, FR-016, FR-024, FR-030, FR-031 | Tracking sessions, position ingest, WebSocket stream, history | M6 |
| Alerts when a ride leaves its route or stops too long | FR-034 | Map matching and geofences | M9 |

How Chitty uses it:
- **Only api and worker call Starpath,** through `packages/geo`: a `GeoProvider` interface with a Starpath implementation and a development stand-in. Clients never hold a Starpath credential: they ask Chitty's api, which applies Chitty's own permissions first.
- **Credentials and isolation:** each environment has its own Starpath application (e.g. `chitty-staging`, `chitty-production`) whose credential, `STARPATH_API_KEY`, is a secret of api and worker only, with just the scopes Chitty uses. Starpath derives the application from the credential, so Chitty's drivers, positions and private places are never visible to other applications on the same deployment.
- **Driver positions:** when an approved driver goes online, api opens a Starpath tracking session for them and gives driver-mobile-app a session-scoped device token. The app sends its position straight to Starpath tracking every `LOCATION_INTERVAL_SECONDS` (default 10) and buffers it while offline. Going offline, suspension and sign-out close the session, so only approved, online drivers are tracked (FR-016).
- **Following a ride:** the customer, operations and a trusted contact's share link (FR-030) subscribe to Chitty's api over a WebSocket. api checks Chitty's permissions (the customer's own ride, an operations role, a link that is still valid) and relays the driver's position from Starpath's stream. Nobody but api and the driver's app connects to Starpath.
- **Fares:** an estimate uses Starpath's road distance and duration for the car profile. A booking stores the distance, duration, route geometry and Starpath dataset version it was priced on, so a later map update never changes a booked price (BR-003).
- **Matching:** candidates are the online drivers within `MATCH_RADIUS_METERS` (default 5000) of the pickup, from Starpath. Chitty keeps those that are eligible (approved, right vehicle class, not on a ride) and ranks up to `MATCH_CANDIDATES` (default 10) by road time to the pickup with one matrix call. "Nearest" means the shortest road time, not the shortest straight line.
- **Saved places stay in Chitty:** pickup and drop-off addresses are Chitty's personal data, stored in its own database; Starpath only answers searches and reverse lookups. Nothing personal is registered with Starpath as a place.
- **Maps in the clients:** MapLibre (`maplibre-gl` in the Vue apps, `maplibre_gl` in the Flutter apps) with styles from Starpath. Every map shows "© OpenStreetMap contributors" with Starpath's attribution, as OpenStreetMap's licence requires. How clients load tiles without a credential is open (below).
- **Failures:** each call has a timeout (`STARPATH_TIMEOUT_MS`, default 3000) and only idempotent reads are retried. While Starpath is unavailable, new estimates and bookings are refused with 503 `maps_unavailable`; rides in progress continue, and the driver app keeps buffering positions.
- **Development stand-in:** `GEO_PROVIDER=stand-in` (the default locally and in CI) gives deterministic answers: straight-line distance × `STANDIN_ROUTE_FACTOR` (default 1.3) at `STANDIN_SPEED_KMH` (default 30), a small fixture list of places for search, and in-process tracking. Release builds refuse the stand-in, as they refuse the development SMS and email senders. Tests never call a real Starpath.
- **Coverage:** the Starpath deployment Chitty uses must hold a dataset covering every served state and every inter-state route (Nigeria).

Open:
- **When Starpath is ready.** Starpath is in its M1; Chitty's M2 needs Starpath's M3 to M6, Chitty's M3 operations map needs its M4 and M6, and trip monitoring (FR-034, Chitty M6) needs its M9. Drafted: build Chitty's M2 against the stand-in and launch only once those Starpath milestones are deployed where Chitty runs. The alternative is a temporary commercial provider behind `GeoProvider`. Owner: @bankole2000. Needed before M2 is planned.
- **Map tiles in the clients.** Starpath serves tiles to authenticated applications, and Chitty's clients can't hold a credential. Either Starpath issues short-lived, read-only client tokens per application (Starpath FT-097, proposed for its M4), or Chitty's api proxies tiles with caching. Owner: @bankole2000. Needed before M2's maps are built.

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
| geoBoundaries (www.geoboundaries.org) | api (`api import-boundaries`); every client that shows boundaries | Official state (ADM1) and LGA (ADM2) boundaries of Nigeria, imported once into `admin_areas` for service areas (FT-068) | Open data, gbOpen release pinned in `src/boundaries.rs` (URLs and SHA-256 checksums) | Free | Licence CC BY 4.0: clients that show boundaries credit "Administrative boundaries © geoBoundaries (www.geoboundaries.org), CC BY 4.0" (`boundaries::ATTRIBUTION`). Downloaded only by the import command, never at runtime, in tests or CI. LGAs have no ISO code, so their codes are the release's shape ids; moving to another release means checking cities keep their LGAs |
| Starpath (internal, self-hosted) | api, worker (packages/geo); driver-mobile-app (position ingest); every client that shows a map | Routing, matrices, geocoding, map tiles and styles, live tracking (Geospatial services, ADR-004) | Internal: a Chitty application on a shared Starpath deployment | No per-request fee; Chitty's share of running the Starpath host | Limits are Starpath's per-application rate limits and request bounds. The `GeoProvider` interface is the exit path |
| OpenStreetMap data (through Starpath) | every client that shows a map | The map, roads and places behind routing and geocoding | Open data | Free | ODbL: every map shows "© OpenStreetMap contributors" |

## Error handling
{{How errors are classified, surfaced to users (messages, codes) and to developers; retry and fallback rules; offline behavior for mobile and desktop; what must never be shown to users}}

## Logging and observability
{{What each component logs and at which level, structured format, request/correlation IDs passed from client to server and between services, crash reporting for mobile and desktop, what must never be logged (secrets, personal data), metrics and tracing. Alerting and dashboards are in DEPLOYMENT.md.}}

## Security and privacy
- Client apps (web, mobile, desktop) are public: their code and configuration ship to users. They hold no secrets; anything they can access, an attacker can too. All authorization is enforced server-side.
- Internal apps (e.g. admin, ops) are still public on the internet unless the network says otherwise; they rely on server-side authorization like any other client.
- Server-to-server calls use service credentials scoped to what the caller needs, never a forwarded user token.
- **Location data:** drivers' live positions and position history are held by Starpath, in Chitty's application scope; Chitty keeps each ride's route and pickup and drop-off points. Retention and deletion of location history (PRD, data protection) must be applied in both, through Starpath's retention settings and deletion APIs for its part. Positions are never logged in full; logs carry ride and driver ids, not coordinates.
- {{Identity, permissions, input validation, secrets storage, sensitive data, threat mitigations, retention}}

## Technical decisions
| ID | Decision | Rationale | Status |
|---|---|---|---|
| ADR-001 | Stack and workspace: Rust in a Cargo workspace (apps/api, apps/worker); axum on tokio; sqlx (compile-checked SQL, migrations) on Postgres 17 with PostGIS; OpenAPI generated with utoipa into packages/api-contract | SeaORM: less SQL but weaker PostGIS support. Separate services per client: rejected, one api serves every client by role. Clients (@bankole2000, 2026-11-28): Vue 3 with Vite and TypeScript for the web apps; Flutter for the mobile apps and the admin app (mobile and desktop); typed clients generated from openapi.json (packages/api-client-ts, packages/api-client-dart). Alternatives considered: TypeScript everywhere (React, Expo, Tauri), which shares more code across clients; Rust clients (Leptos, Dioxus), whose mobile support is immature. Flutter was chosen for performance on low-end Android phones and one codebase for the admin app's mobile and desktop builds | Accepted (@bankole2000, 2026-11-26; clients 2026-11-28) |
| ADR-002 | Infrastructure-as-code tool: {{tool, or "none: managed hosting configured by hand"}} | {{Alternatives and tradeoffs; state storage}} | Proposed |
| ADR-003 | Sessions: opaque random tokens; only their hash is stored in Postgres, with expiry and last use. Authorization checks permissions; roles are data that map to permissions, so changing what a role may do needs no code change | JWT access and refresh tokens: no lookup per request, but sign-out, archiving staff (FT-064) and revoking assistants only take effect when the token expires | Accepted (@bankole2000, 2026-11-26) |
| ADR-004 | Geospatial services: routing, maps, geocoding and live tracking come from Starpath, through its gateway and tracking APIs, behind a `GeoProvider` interface (`packages/geo`) with a development stand-in. Only api and worker hold Starpath credentials; driver-mobile-app sends positions with session-scoped device tokens. Service areas stay in Chitty's PostGIS (Geospatial services) | Shared, self-hosted infrastructure with no per-request fees, isolated per application, used by the owner's other location products. Alternatives: Google Maps Platform or Mapbox (fast to start, but per-request costs and lock-in), or running Valhalla, tiles and a geocoder inside Chitty (duplicates Starpath). Costs: Chitty depends on Starpath's milestones and on a Starpath deployment in every environment | Accepted (@bankole2000, 2026-12-11); the integration details are drafted for review |

## Open decisions and approval
{{Human approver, revision, unresolved risks}}
