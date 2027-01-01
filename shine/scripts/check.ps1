$ErrorActionPreference = 'Stop'

cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo build --examples
