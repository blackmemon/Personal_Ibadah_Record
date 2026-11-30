# Architecture

```
Browser (Iced WASM: public bundle, signed-in bundle)
   │  HTTPS, same origin, JSON (shared/ contracts), session cookie + CSRF header
   ▼
gateway/        transport only: route table (every route declares auth, csrf, permission, body limit, timeout, rate class, cache),
   │            sessions, problem+json, security headers, static bundles (public / protected), health
   ▼
backend/        application services: use cases, transactions, audit, change log, outbox, idempotency, imports/exports, jobs
   ├── domain/        pure rules and CSV parsing (no I/O)
   ├── repositories/  all SQL for application data
   ├── modules.rs     registrations for the query engine
   ├── query_engine/  (crate) the one Universal Data Query Engine
   └── analytics/     (crate) metrics over rows the engine fetched
   ▼
database/       Turso / libSQL file, pragmas, numbered migrations      auth/  Argon2id, sessions, CSRF, TOTP
worker/         jobs, daily backup, housekeeping, outbox consumer       configs/  typed settings per environment
```

Crates and their allowed dependencies are enforced by `scripts/check_deps.sh`. `frontend` depends only on `shared`.

## Request lifecycle
request id → rate limit by route class → body limit → cross-site `Origin` check → session (idle and 24 h limits) → CSRF (double submit before sign-in,
per-session after) → permission → handler with a timeout → problem+json mapping. Every write is one transaction that also writes the change log, bumps the
data version and writes an outbox event. `PATCH` and `DELETE` need `If-Match` (row_version); `POST` creates accept `Idempotency-Key`.

## Universal Data Query Engine
`query_engine/` has `registry`, `filters`, `search`, `sorting`, `pagination`, `analytics`, `cache`, `saved_queries`, `exports`, `permissions`, `core`.
Modules (`prayers`, `sadaqah`, `users`, `audit_log`, `change_log`) only register fields, scope and permissions (`backend/src/modules.rs`).
Fields are public ids; the mapping to columns never reaches the browser. Filters are trees (AND/OR/NOT, depth ≤ 3, ≤ 50 rules); values are bound parameters.
Offset paging for small sets and keyset (cursor) paging, a unique tie-breaker on every sort, totals computed over the whole filtered result.

## Frontend
`app/` (focus module, public and signed-in apps), `components/` (33 shared components, each its own folder), `layouts/`, `modules/` (screens),
`navigation/` (route ↔ URL path, Back/Forward), `theme/` (the only place with colours, fonts and sizes), `universal_query/`, `services/`.
Sizes are steps of the body size times the text scale; there are no literal pixel sizes outside `theme/`.

## Bundles
Public bundle (sign-in, set-up, legal) is served to everybody; the signed-in bundle is served from `/assets/protected/` only to a signed-in person.
After sign-in the page is reloaded so the gateway hands out the other bundle.
