# 0009 – Choices the skill leaves open

* HTTP server library: **hyper 1.x** with a small router written in the project (`gateway/src/router.rs`). No Axum.
* Iced renderer: **tiny-skia** (software canvas) with `web-colors`, `canvas` and `svg`. No WebGL/WebGPU is needed.
* Two-step verification: **TOTP** (RFC 6238, `totp-rs`) with ten one-time recovery codes. Passkeys are not implemented.
* IDs are integers (not UUID v7). Timestamps are RFC 3339 UTC strings.
* Step-up verification for unusual sign-in activity is **not implemented** (see `docs/honest-status.md`).
