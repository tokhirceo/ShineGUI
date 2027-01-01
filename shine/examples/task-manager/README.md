# Task Manager

An offline desktop task manager built with the public `shine-gui` API and SQLite. It demonstrates a multi-page widget application with task and category workflows, forms, theming, and persistent data.

Run it from the crate root:

```sh
cargo run --manifest-path examples/task-manager/Cargo.toml
```

Run its tests with:

```sh
cargo test --manifest-path examples/task-manager/Cargo.toml
```

The example is a standalone binary package and is excluded from the library's crates.io package because its local path dependency is intended for this repository checkout.