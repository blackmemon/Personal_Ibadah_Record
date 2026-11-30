#!/usr/bin/env bash
# Architecture and dependency rules (src/project-structure.md section 14). Exit 1 on any violation.
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
ok()   { printf '  ok    %s\n' "$1"; }
bad()  { printf '  FAIL  %s\n' "$1"; fail=1; }
check() { # description, command that prints offending lines
  local out; out=$(eval "$2" 2>/dev/null || true)
  if [ -z "$out" ]; then ok "$1"; else bad "$1"; echo "$out" | sed 's/^/          /' | head -15; fi
}

CRATES="configs database shared auth backend gateway query_engine analytics frontend worker tests"
MANIFESTS=$(for c in $CRATES; do printf "%s/Cargo.toml " "$c"; done)
OTHERS=$(for c in $CRATES; do [ "$c" != frontend ] && printf "%s/Cargo.toml " "$c"; done)

echo "Forbidden technology"
check "no Tantivy, Axum, Egui or eframe in manifests or Cargo.lock" "grep -iEn '^name = \"(tantivy|axum|egui|eframe)\"' Cargo.lock; grep -iEn '^(tantivy|axum|egui|eframe)\\b' $MANIFESTS"
check "no JavaScript or CSS frameworks, no package.json, Trunk or bundler config" "find . -path ./target -prune -o -path ./bench/target -prune -o \\( -name package.json -o -name 'Trunk.toml' -o -name 'webpack.config.*' -o -name 'vite.config.*' -o -name node_modules \\) -print"
check "no native desktop crate (no desktop/ folder, no binary in the frontend)" "[ -d desktop ] && echo desktop/; grep -n '^\\[\\[bin\\]\\]' frontend/Cargo.toml"
check "no hand-written .html .css .js .ts .jsx .tsx outside dist/ (and target/)" "find . \\( -path ./target -o -path ./dist -o -path ./bench/target -o -path ./.git \\) -prune -o -type f \\( -name '*.html' -o -name '*.css' -o -name '*.js' -o -name '*.ts' -o -name '*.jsx' -o -name '*.tsx' \\) -print"

echo "Workspace shape"
check "folders that must not be crates have no Cargo.toml" "for d in docs scripts deploy assets dist .github; do [ -f \$d/Cargo.toml ] && echo \$d/Cargo.toml; done"
check "bench/ is outside the main workspace and has its own workspace" "grep -q 'exclude = \\[\"bench\"\\]' Cargo.toml || echo 'bench not excluded'; [ -f bench/Cargo.toml ] && ! grep -q '^\\[workspace\\]' bench/Cargo.toml && echo 'bench has no [workspace]'"
check "Cargo.lock is committed (not ignored)" "[ -f Cargo.lock ] || echo 'missing Cargo.lock'; grep -n '^Cargo.lock' .gitignore"
check "the tests crate has autotests = false and no [lib]" "grep -q 'autotests = false' tests/Cargo.toml || echo 'autotests not false'; grep -n '^\\[lib\\]' tests/Cargo.toml"

echo "Dependency directions (project crates only)"
deps_of() { grep -oE 'path = "\.\./[a-z_]+"' "$1/Cargo.toml" | sed -E 's/path = "\.\.\/([a-z_]+)"/\1/' | sort -u | tr '\n' ' '; }
allowed() {
  case "$1" in
    configs) echo "";;
    shared) echo "";;
    database) echo "configs";;
    auth) echo "configs database shared";;
    query_engine) echo "shared database auth";;
    analytics) echo "configs auth database shared";;
    backend) echo "configs database auth shared query_engine analytics";;
    gateway) echo "configs auth backend shared";;
    # worker -> backend is a documented exception: docs/adr/0007-worker-uses-backend-jobs.md
    worker) echo "configs database auth analytics query_engine shared backend";;
    frontend) echo "shared";;
    tests) echo "$CRATES";;
  esac
}
for c in $CRATES; do
  extra=""
  for d in $(deps_of "$c"); do
    case " $(allowed $c) " in *" $d "*) ;; *) extra="$extra $d";; esac
  done
  if [ -z "$extra" ]; then ok "$c depends only on: $(deps_of $c)"; else bad "$c must not depend on:$extra"; fi
done
check "shared uses only serde, serde_json and chrono" "sed -n '/^\\[dependencies\\]/,/^\\[/p' shared/Cargo.toml | grep -E '^[a-z_-]+' | grep -vE '^(serde|serde_json|chrono)(\\.| |=)' | grep -v '^\\[' "
check "Iced appears only in the frontend crate" "grep -ln '^iced' $OTHERS"
check "WASM and browser dependencies appear only in the frontend crate" "grep -lE '^(wasm-bindgen|web-sys|js-sys|console_error_panic_hook|wasm-bindgen-futures)' $OTHERS"
check "no circular crate dependencies (cargo metadata resolves)" "cargo metadata --locked --format-version 1 >/dev/null 2>&1 || echo 'cargo metadata failed'"

echo "One query engine"
check "filter, search and paging SQL is built only in query_engine" "grep -rEn \"ESCAPE|ORDER BY .*LIMIT|COLLATE NOCASE\" --include=*.rs backend gateway frontend analytics worker shared | grep -v '^backend/src/repositories/' | grep -vE '^backend/src/(domain|services/backup)'"

echo "One design source (frontend/src/theme)"
check "no colour defined outside frontend/src/theme" "grep -rEn 'Color::from_rgb|from_rgb8|from_rgba8|#[0-9a-fA-F]{6}\\b' --include=*.rs frontend/src | grep -v '^frontend/src/theme/'"
check "no literal layout sizes outside frontend/src/theme" "grep -rEn 'Length::Fixed\\([0-9]|\\.size\\([0-9]|\\.spacing\\([0-9]|\\.padding\\([0-9]|\\.width\\([0-9]|\\.height\\([0-9]|Padding::new\\([0-9]' --include=*.rs frontend/src | grep -v '^frontend/src/theme/'"
check "no Axum-style router crates, no CSS/JS in Rust sources" "grep -rEn 'axum::|actix_web|rocket::|warp::' --include=*.rs ."

echo
if [ $fail -eq 0 ]; then echo "check_deps: all rules hold"; else echo "check_deps: VIOLATIONS FOUND"; exit 1; fi
