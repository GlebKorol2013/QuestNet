#!/usr/bin/env bash
# Everything that can be verified without Windows: shell UI in Chromium + pure Rust logic.
set -u
cd "$(dirname "$0")/../.."
status=0
node tests/sandbox-ui/run.cjs || status=1
tmp=$(mktemp -d)
for m in mini_geometry popup_geometry popup_focus; do
  rustc --test --edition 2021 "src-tauri/src/$m.rs" -o "$tmp/$m" 2>"$tmp/$m.err" && "$tmp/$m" -q || { echo "FAIL rust:$m"; status=1; }
done
exit $status
