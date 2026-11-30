# Browser and size matrix

Run: `cargo test -p tests --test e2e -- --test-threads=1` (needs `dist/` from `./scripts/build_wasm.sh` and a Chromium; `IBADAH_CHROME=/path/to/chrome`).

| Browser | Status |
|---|---|
| Chromium (headless, version of `/opt/pw-browsers/chromium-1243`) | tested (below) |
| Firefox | **not tested** |
| Safari / WebKit | **not tested** |
| Real phones and tablets | **not tested** (only emulated window sizes) |

## Window sizes checked in Chromium (no blank page, no sideways page scroll)

| Size | Public bundle | Signed-in app (dashboard, daily, people) |
|---|---|---|
| 320 x 640 | yes | yes |
| 390 x 844 | yes | yes |
| 768 x 1024 | yes | yes |
| 1280 x 900 | yes | yes (all 13 routes) |
| 1920 x 1080 | yes | yes |
| 2560 x 1440 | yes | yes |

Not checked: 200% browser zoom, text scale 150%/200% (the setting exists and is unit-tested only), dark mode, high contrast mode, reduced motion in a browser,
right-to-left text, keyboard-only use of every screen (only sign-in and set-up are keyboard-driven in the tests).
