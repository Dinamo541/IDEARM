#!/usr/bin/env sh
# Start the IDEARM command line from a clone of the source (Linux and macOS; scripts/idearm.ps1 on Windows).
# cargo builds the idearm-cli crate when needed. The caller's directory stays the current one.
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd) || exit 2
if ! command -v cargo >/dev/null 2>&1; then
    echo 'IDEARM needs Rust to run from the source: install it from https://rustup.rs' >&2
    exit 2
fi
exec cargo run -q -p idearm-cli --manifest-path "$project_root/Cargo.toml" -- "$@"
