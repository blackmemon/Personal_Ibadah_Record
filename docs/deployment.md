# Deployment

1. `./scripts/build_wasm.sh` produces `dist/public` and `dist/protected` (hashed, Brotli precompressed, manifest).
2. `cargo build --release --locked -p gateway -p worker -p database` then run `migrate` (release step), `gateway` and optionally `worker` (set `IBADAH_EMBEDDED_WORKER=false` for the gateway if the worker runs).
3. Environment: `IBADAH_ENV` (development, staging, production), `IBADAH_BIND`, `IBADAH_DATA_DIR`, `IBADAH_DIST_DIR`, `IBADAH_SECURE_COOKIES`, `IBADAH_EMBEDDED_WORKER`. Production refuses to start without secure cookies.
4. Put a reverse proxy with HTTPS in front. Health: `/health/live`, `/health/ready`.
5. Roll back by starting the previous binary and `dist/`; keep old hashed assets while tabs may still be open. Restore data from `data/backups`.
Not drilled: a rolling release and a rollback drill.
