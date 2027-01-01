#!/usr/bin/env bash
set -euo pipefail

bash scripts/check_platform_isolation.sh
cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo build --examples
