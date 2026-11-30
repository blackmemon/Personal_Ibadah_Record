# shared/ – registry of reusable modules

`shared` depends on no other project crate and on no I/O library (serde, serde_json, chrono only).
It compiles for the server and for `wasm32-unknown-unknown`.

| Module | What it holds |
|---|---|
| `ids` | `UserId`, `JobId` |
| `time` | RFC 3339 helpers |
| `errors` | `Problem` (problem+json), `FieldError`, error codes |
| `paging` | `Page<T>` |
| `session` | `SessionInfo` |
| `auth` | login, set-up, MFA, password, TOTP, recovery-code contracts |
| `query` | Universal Data Query Engine contracts (`QueryRequest`, `FilterNode`, `ModuleSchema`, `MetricsRequest`, saved queries, `describe`) |
| `jobs` | `JobStatus`, `JobView`, `JobAccepted` |
| `format` | money and number formatting, pace projection |
| `modules/*` | prayers, sadaqah, users and roles, settings, audit and change log, backup, imports, dashboard metrics, calendar helpers |

Rule: reuse first, extend second, create only when necessary. Business rules live in `backend/`.
