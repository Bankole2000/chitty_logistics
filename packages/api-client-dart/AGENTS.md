# AGENTS.md — packages/api-client-dart

These instructions add to the repository root `AGENTS.md`; they never relax it. Read the root file first.

## What this package is
- Purpose: the typed Dart client the Flutter apps use to call the api, generated from `packages/api-contract/openapi.json` (ADR-001). `ChittyApi` wraps the generated `ChittyClient`: it sends an `x-request-id` with every request and turns the standard `ErrorBody` into an `ApiException`.
- Kind: API contract (generated client)
- Used by: driver-mobile-app, admin-app, and later customer-mobile-app.
- Stack: Dart (pub package `chitty_api_client`, a member of the pub workspace in the root `pubspec.yaml`; Flutter SDK pinned in `.fvmrc`), dio; generated with swagger_parser 2 (plain Dio clients and plain Dart JSON codecs, so no build_runner step), which needs no JVM.

## Rules for this package
- Packages are not deployed or versioned on their own; they ship inside the apps that use them.
- A change here affects every consumer. Run the checks of every app listed under "Used by" (README [Commands](../../README.md#commands) section), not just this package's.
- Breaking changes (renamed or removed exports, changed shapes) must update every consumer in the same PR, or be made additive first. API contracts also follow the compatibility rules in docs/TECHNICAL.md, because released mobile and desktop apps keep using old versions.
- Never import from an app. Never put secrets or environment-specific values here: the base URL is passed in by each app from its public configuration.
- Generated files: everything in `lib/src/generated/` and `lib/src/generated.dart`, written by `dart run tool/generate.dart` (run in this folder) from `../api-contract/openapi.json` and `swagger_parser.yaml`. Never edit them by hand; change the api, regenerate the contract, then regenerate this client and commit both. `dart run tool/generate.dart --check` (run in CI) fails while they are stale or uncommitted.
- Hand-written code is `lib/chitty_api_client.dart` and `lib/src/{chitty_api,api_exception,request_id}.dart`; apps import only `package:chitty_api_client/chitty_api_client.dart`.
