# Personal Ibadah Record

A salah (five daily prayers) and sadaqah tracker. A Rust web application: the interface is **Iced compiled to WebAssembly**, the server is a Rust **gateway**
(hyper), the data lives in **Turso (libSQL)**. Open source (MIT). It follows the `rust-web-app-architecture` standard; the decisions that differ from it are in `docs/adr/`.

## Quick start

```bash
# tools: Rust 1.88+, wasm32-unknown-unknown target, wasm-bindgen-cli 0.2.130, brotli
./scripts/build_wasm.sh                       # checks, then builds dist/public and dist/protected
cargo run --release -p gateway                # http://127.0.0.1:8080  (data in ./data)
```

Open the address. The first visit asks for the first account; it becomes the administrator.
Environment variables: `IBADAH_ENV`, `IBADAH_BIND`, `IBADAH_DATA_DIR`, `IBADAH_DIST_DIR`, `IBADAH_SECURE_COOKIES`, `IBADAH_EMBEDDED_WORKER` (see `docs/deployment.md`).

## Layout

`configs` · `database` · `shared` · `auth` · `backend` · `gateway` · `query_engine` · `analytics` · `frontend` · `worker` · `tests` (+ `bench/`, `docs/`, `scripts/`). See `PROJECT_SPEC.md`.

## Checks

```bash
./scripts/check_deps.sh                       # architecture and dependency rules
cargo test --workspace                        # unit and integration tests (real Turso file, real HTTP)
cargo test -p tests --test e2e                # real Chromium (needs dist/ and a Chromium; IBADAH_CHROME=/path)
```

## Honest status

`docs/honest-status.md` lists what was run and what was not (browsers, load, accessibility, security tooling).
