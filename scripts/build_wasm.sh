#!/usr/bin/env bash
# The WASM build pipeline (src/project-structure.md section 15, packaging/build-rules.md).
#   ./scripts/build_wasm.sh            full pipeline, release
#   SKIP_CHECKS=1 ./scripts/build_wasm.sh   only build and package (development)
#   OPT=z|s|3 ./scripts/build_wasm.sh       try another opt-level (compare size and speed first)
# Output: dist/public/ (everybody) and dist/protected/ (signed-in bundle), each with index.html and assets/.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/usr/lib/rust-1.97/bin:$HOME/.cargo/bin:$PATH"

PROFILE=wasm-release
PROFDIR=wasm-release
BR_Q=11
BUNDLES="${BUNDLES:-public app}"
# FAST=1: unoptimised build and quick compression, only to look at the UI while developing (never for release)
if [ -n "${FAST:-}" ]; then PROFILE=dev; PROFDIR=debug; BR_Q=4; BUDGET_BR_BYTES=999999999; fi
BUDGET_BR_BYTES="${BUDGET_BR_BYTES:-2500000}"   # Brotli size budget per bundle (docs/adr/0008)
[ -n "${OPT:-}" ] && export CARGO_PROFILE_WASM_RELEASE_OPT_LEVEL="$OPT"
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
WORK="$TARGET_DIR/bundles"

step() { printf '\n== %s\n' "$1"; }
hash_of() { sha256sum "$1" | cut -c1-12; }

if [ -z "${SKIP_CHECKS:-}" ]; then
  step "1. formatting";                   cargo fmt --all -- --check
  step "2. architecture and dependency rules"; ./scripts/check_deps.sh
  step "3. native check (all targets, locked)"; cargo check --workspace --all-targets --locked
  step "4. frontend WASM checks"
  cargo check -p frontend --lib --target wasm32-unknown-unknown --features bundle-public --locked
  cargo check -p frontend --lib --target wasm32-unknown-unknown --features bundle-app --locked
fi

if [ -z "${KEEP_DIST:-}" ]; then rm -rf dist; fi
rm -rf "$WORK"; mkdir -p "$WORK"
declare -A SCOPE_DIR=( [public]=public [app]=protected )

for bundle in $BUNDLES; do
  scope="${SCOPE_DIR[$bundle]}"
  step "5. build the '$bundle' bundle ($PROFILE, opt-level ${CARGO_PROFILE_WASM_RELEASE_OPT_LEVEL:-from Cargo.toml})"
  cargo build -p frontend --lib --profile "$PROFILE" --locked --target wasm32-unknown-unknown --features "bundle-$bundle"

  step "6. wasm-bindgen ($bundle)"
  out="$WORK/$bundle"; mkdir -p "$out"
  wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name "ibadah_$bundle" \
    "$TARGET_DIR/wasm32-unknown-unknown/$PROFDIR/frontend.wasm"

  step "7. wasm-opt ($bundle)"
  v=$(wasm-opt --version 2>/dev/null | grep -oE '[0-9]+' | head -1 || echo 0)
  if [ "${v:-0}" -ge 119 ]; then
    wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int -o "$out/opt.wasm" "$out/ibadah_${bundle}_bg.wasm" && mv "$out/opt.wasm" "$out/ibadah_${bundle}_bg.wasm"
  else
    echo "  skipped: wasm-opt $v is older than 119 and cannot read this module (the file is simply larger)"
  fi

  step "8. hash names and write the generated loader ($bundle)"
  assets="dist/$scope/assets"; mkdir -p "$assets"
  wh=$(hash_of "$out/ibadah_${bundle}_bg.wasm")
  cp "$out/ibadah_${bundle}_bg.wasm" "$assets/ibadah-$wh.wasm"
  sed "s#ibadah_${bundle}_bg.wasm#ibadah-$wh.wasm#g" "$out/ibadah_$bundle.js" > "$out/glue.js"
  jh=$(hash_of "$out/glue.js")
  cp "$out/glue.js" "$assets/ibadah-$jh.js"

  # ---- the generated loader: the only HTML, kept as a template in this script ----
  cat > "$out/loader.js" <<LOADER
import init from "/assets/$scope/ibadah-$jh.js";
const loading = document.getElementById("loading");
const failed = document.getElementById("failed");
try {
  await init({ module_or_path: "/assets/$scope/ibadah-$wh.wasm" });
  loading.remove();
} catch (error) {
  console.error(error);
  loading.hidden = true;
  failed.hidden = false;
}
LOADER
  cat > "$out/loader.css" <<'CSS'
html, body { margin: 0; height: 100%; background: #f8f3ea; font-family: sans-serif; color: #2c3a33; }
canvas { display: block; }
main { padding: 2rem; }
CSS
  lh=$(hash_of "$out/loader.js"); ch=$(hash_of "$out/loader.css")
  cp "$out/loader.js" "$assets/loader-$lh.js"; cp "$out/loader.css" "$assets/loader-$ch.css"
  cat > "dist/$scope/index.html" <<HTML
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Personal Ibadah Record</title>
<link rel="stylesheet" href="/assets/$scope/loader-$ch.css">
<link rel="preload" href="/assets/$scope/ibadah-$wh.wasm" as="fetch" type="application/wasm" crossorigin>
<script type="module" src="/assets/$scope/loader-$lh.js"></script>
</head>
<body>
<main id="loading"><p>Loading Personal Ibadah Record…</p><noscript><p>This app needs JavaScript and WebAssembly to run.</p></noscript></main>
<main id="failed" hidden><p>The app could not start. Check your connection, then <a href="/">try again</a>. If it keeps happening, tell the person who runs this installation.</p></main>
</body>
</html>
HTML

  step "9. Brotli quality 11 ($bundle)"
  for f in "$assets"/*; do case "$f" in *.br) ;; *) brotli -q $BR_Q -f -k "$f" ;; esac; done
done

step "10. manifest and size budget"
{
  echo '{'
  first=1
  for f in $(find dist -type f ! -name '*.br' | sort); do
    raw=$(stat -c %s "$f"); br=$(stat -c %s "$f.br" 2>/dev/null || echo 0)
    [ $first -eq 1 ] || echo ','
    first=0
    printf '  "%s": { "bytes": %s, "brotli_bytes": %s }' "${f#dist/}" "$raw" "$br"
  done
  echo; echo '}'
} > dist/manifest.json
status=0
for scope in $([ "$BUNDLES" = "public app" ] && echo "public protected"); do
  total=$(cat dist/$scope/assets/*.br | wc -c)
  printf '  %-9s Brotli total %9s bytes (budget %s)\n' "$scope" "$total" "$BUDGET_BR_BYTES"
  [ "$total" -le "$BUDGET_BR_BYTES" ] || { echo "  OVER BUDGET: $scope"; status=1; }
done

step "11. verify the output"
for scope in $([ "$BUNDLES" = "public app" ] && echo "public protected"); do
  test -f dist/$scope/index.html && ls dist/$scope/assets/*.wasm >/dev/null && ls dist/$scope/assets/*.wasm.br >/dev/null || { echo "  missing files in dist/$scope"; status=1; }
done
echo "  MIME types and content-encoding headers are verified by tests/live (static_bundles_are_split_between_public_and_protected)."
echo "  browser startup is verified by the browser tests (tests/e2e)."
exit $status
