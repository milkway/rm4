#!/bin/sh
# Build the WebAssembly module into js/rm4.wasm.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../wasm"
cargo build --release --target wasm32-unknown-unknown
target=${CARGO_TARGET_DIR:-$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')}
cp "$target/wasm32-unknown-unknown/release/rm4_wasm.wasm" "$here/rm4.wasm"
ls -l "$here/rm4.wasm"
