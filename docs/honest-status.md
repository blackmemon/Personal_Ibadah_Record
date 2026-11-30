# Honest status (version 0.2.0)

Only what was actually run is marked as verified.

## Run and passing
| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `./scripts/check_deps.sh` | all 26 rules hold; also shown to fail on injected violations |
| `cargo clippy --workspace --all-targets -- -D warnings` (native) | clean |
| `cargo clippy -p frontend --target wasm32-unknown-unknown` (both bundle features, `-D warnings`) | clean |
| `cargo test --workspace --exclude tests` (unit tests of every crate, 81 of them in `frontend`) | 153 passed, 0 failed |
| `tests` crate, no browser: query_engine 13, services 10, authorization 5, security 10, concurrency 5, jobs 8, fault 6, drills 3, contract 3, live (real gateway over HTTP) 13 | 76 passed, 0 failed |
| Browser E2E in headless Chromium against the **release** bundles (`tests/e2e`), one run | 9 passed, 0 failed: first-run set-up by keyboard; wrong password then right password and sign-out; add a day, then change it (versions 1 and 2, change log); every screen by URL; member gets no admin screens and the server answers 403; expired session; legal pages; public bundle at six window sizes; signed-in app at five sizes |
| `./scripts/build_wasm.sh` (release, locked) | public bundle 1,549,046 bytes and signed-in bundle 1,766,090 bytes of Brotli, budget 2,500,000 each |

## Not done, or known to be incomplete
* **Browsers and devices:** only Chromium. No Firefox, Safari, real phone or tablet. 200% zoom and text scale 150%/200% were not exercised in a browser.
* **Accessibility:** the interface is a canvas. No screen reader, no browser find, no IME (Urdu/Arabic) input, no WCAG audit. Keyboard: Tab, Shift+Tab, Enter, Space and Escape work through `app/focus.rs`; only sign-in and set-up were keyboard-tested end to end. The `select` component is mouse and touch only.
* **Cosmetic:** at 390 px the "Add a person" button text wraps and is cut off in the page header; the dashboard's prayer-card row scrolls sideways inside its own area; the prayer pictures' hill overlaps the time-of-day word.
* **Security:** no encryption of the database or backups, no passkeys, no step-up verification for unusual sign-in activity, no password-reset command (a lost administrator password needs a backup restore or a new data folder), per-address rate limits are per process, no `cargo audit` / `cargo deny`, no external review. 2FA shows the secret and link as text; there is no QR code.
* **Scale and operations:** no load test, no soak test, no restore on another machine beyond the in-test drill, no rolling release or rollback drill. The "1 million concurrent users" target of the standard is **not claimed** (ADR 0002).
* **Build:** `wasm-opt` is skipped (installed Binaryen is 108, needs 119+). The opt-level comparison (`z`, `s`, `3`) of ADR 0008 was not done; `s` is provisional.
* **Features:** the text-size setting is not saved between visits; CSV import cells are text (no file preview of more than 200 problem rows); legal pages are generic text for a personal tool and have not been reviewed by a lawyer.
* **Process:** the skill's design-review round before coding was replaced by the owner's instruction to decide independently; the decisions are in `docs/adr/`.

## Deviations from the skill (owner decisions to confirm)
* Redis and DuckDB are not used; Turso only (ADR 0002).
* `worker` depends on `backend` (ADR 0007).
* Two shell scripts are build tooling required by the skill (ADR 0010).
* Look B colours and fonts instead of Look A (ADR 0005); no companies or tenants (ADR 0003).
