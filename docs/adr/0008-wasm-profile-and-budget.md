# 0008 – WASM release profile and size budget

Profile `wasm-release`: `opt-level = "s"`, fat LTO, one codegen unit, `panic = "abort"`, debug info stripped. Budget: **2,500,000 bytes of Brotli per bundle**
(`BUDGET_BR_BYTES`). `OPT=z|s|3 ./scripts/build_wasm.sh` rebuilds with another level.
**Not done yet:** the comparison of `z`, `s` and `3` for size *and speed* that `packaging/build-rules.md` asks for. `s` is a provisional choice.
`wasm-opt` is skipped because the installed Binaryen (108) is older than 119.
