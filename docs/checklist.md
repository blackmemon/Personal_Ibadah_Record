# Acceptance checklist (docs/checklist.md of the standard, answered honestly)

Legend: **yes** = verified by a command or test named here; **partly**; **no**.

| Area | Item | Answer |
|---|---|---|
| Structure | the 11 workspace crates and `bench/` exist; folders that are not crates have no `Cargo.toml` | yes (`check_deps.sh`) |
| Structure | dependency directions as the standard, with the documented `worker -> backend` exception | yes (`check_deps.sh`, ADR 0007) |
| Technology | Rust only in the application; Iced only in `frontend`; no Axum/Egui/Tantivy; hyper gateway | yes (`check_deps.sh`) |
| Technology | Turso database; Redis and DuckDB | Turso yes; Redis and DuckDB **no** (ADR 0002) |
| Frontend | colours, fonts, sizes only in `frontend/src/theme/` | yes (`check_deps.sh`; WCAG contrast unit tests) |
| Frontend | shared components in `components/<name>/`; locked admin shell; focus module; URL routes | yes (unit tests; browser: every route by URL) |
| Frontend | public bundle and signed-in bundle, protected bundle only after sign-in | yes (`tests/live` static test, E2E) |
| Backend | one query engine for every list; metrics by id; no business rules in the gateway or frontend | yes (query_engine and services tests; the dashboard calculation lives in `analytics`) |
| API | problem+json, `If-Match`/ETag, `Idempotency-Key`, pagination, health endpoints | yes (`tests/live`, `tests/concurrency`, `tests/contract`) |
| Security | Argon2id, hashed session tokens, 20 min idle / 24 h limit, CSRF, lock-out, TOTP | yes (`tests/security`, `tests/live`) |
| Security | authorization denied by default, isolation between people | yes (`tests/authorization`, `tests/query_engine`) |
| Security | encryption at rest, step-up verification, passkeys | **no** |
| Data | migrations, constraints, append-only audit log, backups and restore drill | yes (`database` tests, `tests/drills`) |
| Jobs | outbox, queued exports, timeouts, worker loop | yes (`tests/jobs`) |
| Testing | unit, integration, concurrency, fault, drills, real HTTP, real browser | yes (see `docs/honest-status.md`) |
| Testing | load test, Firefox/Safari, screen reader, real devices | **no** |
| Packaging | hashed assets, Brotli q11, manifest, size budget, generated loader only HTML | yes (`build_wasm.sh`); `wasm-opt` skipped |
| Docs | requirements, architecture, API, security, database, testing, ADRs, honest status | yes |
