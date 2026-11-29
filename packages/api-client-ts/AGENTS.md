# AGENTS.md — packages/api-client-ts

These instructions add to the repository root `AGENTS.md`; they never relax it. Read the root file first.

## What this package is
- Purpose: the typed TypeScript client every Vue app uses to call apps/api. Types are generated from `packages/api-contract/openapi.json`, so a contract change shows up as a type error in the apps (docs/TECHNICAL.md, ADR-001).
- Kind: API client (generated from the API contract)
- Used by: admin-web, driver-web, later customer-web (each through `"@chitty/api-client-ts": "workspace:*"` in the pnpm workspace). Its source is packages/api-contract.
- Stack: TypeScript; types generated with openapi-typescript (`scripts/generate.mjs`); requests through openapi-fetch; tests with Vitest.

## Using it
- `createApiClient({ baseUrl })` returns an openapi-fetch client typed by the contract: `const { data, error, response } = await client.GET("/health")`. `baseUrl` comes from the app's public configuration; never pass secrets.
- Every request gets an `x-request-id` (a random UUID, or the app's `requestId` function) unless the caller sets one.
- `unwrap(client.GET(...))` returns the data or throws an `ApiError` (`status`, `code`, `message`, `requestId`, `details`) built from the standard error body (docs/TECHNICAL.md, Error responses). `toApiError(error, response)` does the same without throwing. A body that is not the standard one (e.g. a proxy's 502 page) gets the code `unexpected_response`. `/health` answers 503 with a `Health` body, so read its result directly rather than through `unwrap`.

## Rules for this package
- Packages are not deployed or versioned on their own; they ship inside the apps that use them.
- A change here affects every consumer. Run the checks of every app listed under "Used by" (README [Commands](../../README.md#commands) section), not just this package's.
- Breaking changes (renamed or removed exports, changed shapes) must update every consumer in the same PR, or be made additive first. API contracts also follow the compatibility rules in docs/TECHNICAL.md, because released mobile and desktop apps keep using old versions.
- Never import from an app. Never put secrets or environment-specific values here.
- Generated files: `src/schema.ts` is generated from `packages/api-contract/openapi.json` with `pnpm --filter @chitty/api-client-ts generate` (it writes the file itself; never redirect the output). Never edit it by hand. `pnpm --filter @chitty/api-client-ts check` fails, locally and in CI, while it is out of date with the spec, so regenerate it in the same PR as every contract change.
