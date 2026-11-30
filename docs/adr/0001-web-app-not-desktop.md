# 0001 – A web application (Iced compiled to WebAssembly), not a desktop program

**Status:** accepted. **Source:** `src/project-structure.md` section 1.

The supplied `design.md` described a desktop program. The skill standard requires a browser application:
Rust + Iced compiled to WASM, a Rust gateway (hyper, no Axum), no native desktop crate. The design (look, screens, numbers) is kept; only
the delivery changes. A native build of the frontend exists only so the UI logic can be unit tested on a normal computer.
