# API (`/api/v1`)

JSON; fields are snake_case; errors are `application/problem+json` (`type`, `title`, `status`, `code`, `request_id`, `errors[]`). Every API answer is `Cache-Control: no-store`.
Codes: 400 bad_request · 401 not_authenticated / bad_credentials / mfa_required · 403 forbidden / csrf_failed · 404 not_found · 409 conflict / duplicate ·
412 stale_version (with `ETag`) · 413 too_large · 422 validation_failed · 428 precondition_required · 429 rate_limited (`Retry-After`) · 503 unavailable · 500 internal.

| Method and path | Notes |
|---|---|
| `GET /health/live`, `GET /health/ready` | not under `/api`; ready needs the database |
| `GET /auth/csrf` | pre-login token (also set as a cookie); says whether set-up is needed |
| `POST /auth/setup`, `POST /auth/login` | double-submit CSRF; login answers `done` or `mfa_required` (+ session CSRF token) |
| `POST /auth/mfa/verify`, `POST /auth/logout` | pending session allowed |
| `GET /session`, `POST /session/refresh-activity` | |
| `GET /me`, `POST /me/password`, `POST /me/mfa/totp`, `POST /me/mfa/totp/confirm`, `POST /me/mfa/totp/disable`, `POST /me/recovery-codes`, `POST /me/data/clear` | |
| `POST /users`, `GET/PATCH /users/{id}`, `POST /users/{id}/erase`, `GET /roles`, `GET /security` | `users.manage` |
| `POST /prayer-records`, `GET/PATCH/DELETE /prayer-records/{id}` | `Idempotency-Key` on create, `If-Match` on change |
| `POST /sadaqah-records`, `GET/PATCH/DELETE /sadaqah-records/{id}` | same |
| `GET/PATCH /settings` | |
| `GET /query/{module}/schema`, `POST /query/{module}`, `POST /query/{module}/metrics` | modules: prayers, sadaqah, users, audit_log, change_log |
| `GET/POST /saved-queries?module=`, `DELETE /saved-queries/{id}` | |
| `GET /imports/{module}/template`, `POST /imports/{module}?mode=&dry_run=` (text/csv) | modules: prayers, sadaqah |
| `POST /exports/{module}` | 200 file, or 202 + job for large results |
| `GET /reports/summary.csv` | |
| `GET /jobs/{id}`, `GET /jobs/{id}/result`, `POST /jobs/{id}/cancel` | status: queued, running, succeeded, failed, cancelled, timed_out |
| `GET/POST /backups`, `GET /backups/{name}/download`, `POST /backups/{name}/restore` | `backup.manage` |

Contract tests: `tests/contract`. The wire types are the Rust types in `shared/`.
