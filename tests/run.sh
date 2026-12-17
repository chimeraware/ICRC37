#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
: "${POCKET_IC_BIN:?Set POCKET_IC_BIN to the absolute path of the PocketIC 16.1.0 executable}"
test -x "$POCKET_IC_BIN"
cargo fmt --check
cargo fmt --manifest-path tests/Cargo.toml --check
cargo test --lib --locked
cargo build --locked --release --target wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown --example mock_ledger
if [ -n "${PREVIOUS_WASM:-}" ]; then
    set -- --include-ignored
else
    set --
fi
cargo test --manifest-path tests/Cargo.toml --locked -- --test-threads=1 "$@"
