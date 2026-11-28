# Building and Testing

## Requirements

- Rust 1.85 or newer (the `rust-version` of every crate; CI checks it), with the `rustfmt` and `clippy` components.

## Commands

Run from the framework folder:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test --workspace` includes two workspace checks. `vitral_workspace_is_self_contained` fails when any crate has a `path` dependency outside this repository. `published_crates_ship_the_license_files` fails when a crate that can be published lacks `LICENSE-MIT` or `LICENSE-APACHE`, or its copies differ from the ones at the root: Cargo only packages files inside the crate folder, so each published crate keeps its own copy. The tests need `cargo` available, which is always true when they run through Cargo.

## Conventions

- Keep crates focused; split one when it mixes concerns.
- Add or update tests with every change in behavior, including failure cases.
- Support Windows, Linux and macOS.
- Update `docs/en/` and the matching file in `docs/pt-BR/` in the same change.
