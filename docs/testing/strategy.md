# Testing strategy

Real Turso file, real services, real HTTP, no mocks. Categories (one `[[test]]` each in `tests/`): `query_engine`, `services`, `authorization`, `security`, `concurrency`,
`jobs`, `fault`, `drills`, `contract`, `live` (real gateway over HTTP), `e2e` (real Chromium). Unit tests sit in each crate (`cargo test --workspace`).
Frontend logic (state, update, focus, tokens, every screen's view) is tested natively without a browser; the browser tests prove startup and the main journeys.
Nothing is reported as passed unless it was run: see `docs/honest-status.md`.
