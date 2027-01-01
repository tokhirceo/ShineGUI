# SHINE GUI agent guide

## Purpose

SHINE GUI is a small, fast, composable Rust GUI library. Favor a clear API and useful defaults over broad framework scope. Keep changes tied to working user-facing behavior; do not simplify or rewrite working code without a concrete reason.

## Architecture

- `src/core/` owns widgets, elements, identity, geometry, and element state.
- `src/widgets/`, `src/layout/`, `src/style/`, and `src/theme.rs` provide UI composition and presentation.
- `src/runtime/` owns frame scheduling, input routing, focus, overlays, and UI-thread messaging.
- `src/render/` defines display lists and software rendering; `src/platform/` hosts the native desktop event loop and window surface.
- `src/state/` provides the small reactive state protocol. Keep higher-level state-management paradigms outside the core.
- Keep platform APIs out of platform-independent modules. Preserve existing module boundaries and avoid circular dependencies.

## Rust and API conventions

- Format with `cargo fmt`; keep code idiomatic, readable, and safe.
- Add public API only when required. Document every new public item with English rustdoc and include examples where they clarify usage.
- Prefer concrete types and composition over unnecessary traits, generics, or abstractions. Avoid breaking public APIs without a documented need.
- Return typed errors for recoverable failures. Do not add production `unwrap()` or `expect()` unless a local invariant makes failure impossible and is explained.
- Keep `unsafe` in `src/platform/` only, with a precise `// SAFETY:` explanation.

## Dependencies and performance

- Keep the dependency set small. Before adding a crate, check whether `std` or an existing dependency suffices; justify new dependencies and enable only needed features.
- Do not replace dependencies merely to reduce their count. Keep dependency features explicit and preserve platform functionality.
- Avoid needless allocation and work in layout, event dispatch, rebuild, and frame-render paths. Measure before introducing performance complexity.

## Platform compatibility

- The implemented host is desktop-oriented and uses `winit` plus `softbuffer`. Linux X11/Wayland features are enabled; support claims must reflect actual builds and tests.
- Do not claim a target is supported based only on dependency support. Record platform-specific validation gaps in release notes or README status.

## Testing and validation

- Add or update a focused test for behavior changes and regressions.
- Before delivery, run `cargo fmt --all --check`, `cargo check`, `cargo test`, and `cargo doc --no-deps`; validate the standalone Task Manager when it is affected.
- For release changes, run `cargo package --list`, `cargo package`, and `cargo publish --dry-run`. Never run `cargo publish` or transmit package contents to crates.io.
- Report checks that could not run and their reasons. Do not describe unverified behavior as passing.

## Documentation and release

- Keep README claims aligned with code and tested platform status. Keep examples compilable against the public API.
- Keep the library `Cargo.lock` for local development and validation; Cargo does not use a library lockfile to constrain downstream consumers. Do not ignore it.
- Preserve the declared MIT OR Apache-2.0 license. Do not change licensing or package ownership details without maintainer authorization.
- Follow semantic versioning. Check package metadata, license files, package contents, and MSRV before proposing a release.

## Git and agent boundaries

- Inspect `git status` before edits and preserve all pre-existing user changes. Do not stage, commit, push, create tags, or clean user data unless explicitly asked.
- Never access credentials, tokens, or secrets. Never publish. A local `cargo publish --dry-run` is the only allowed publish-related command.
- Delete files only when explicitly requested or when their generated/duplicate status has been verified.
