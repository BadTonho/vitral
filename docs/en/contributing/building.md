# Building and Testing

## Requirements

- A recent stable Rust toolchain with the `rustfmt` and `clippy` components.

## Commands

Run from the framework folder:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo test --workspace` includes `vitral_workspace_is_self_contained`, which fails when any crate depends on code outside the framework folder or on an application crate. The test needs `cargo` available, which is always true when it runs through Cargo.

## Conventions

- Keep crates focused; split one when it mixes concerns.
- Add or update tests with every change in behavior, including failure cases.
- Support Windows and Linux.
- Update `docs/en/` and the matching file in `docs/pt-BR/` in the same change.
