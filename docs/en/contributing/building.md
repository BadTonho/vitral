# Building and Testing

## Requirements

- Rust 1.89 or newer (the `rust-version` of every crate; CI checks it), with the `rustfmt` and `clippy` components.
- On Linux, WebKitGTK for the `webview` feature, which `--all-features` includes: `sudo apt install libwebkit2gtk-4.1-dev` on Debian and Ubuntu, `sudo dnf install webkit2gtk4.1-devel` on Fedora.

## Commands

Run from the framework folder:

```sh
cargo build --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p vitral-widgets --no-default-features
```

`cargo test --workspace` includes two workspace checks. `vitral_workspace_is_self_contained` fails when any crate has a `path` dependency outside this repository. `published_crates_ship_the_license_files` fails when a crate that can be published lacks `LICENSE-MIT` or `LICENSE-APACHE`, or its copies differ from the ones at the root: Cargo only packages files inside the crate folder, so each published crate keeps its own copy. The tests need `cargo` available, which is always true when they run through Cargo.

`--all-features` includes the optional file dialogs and every optional crate; build `vitral` without it as well after changing them.

## GPU tests

Some tests draw on a real GPU, or a software adapter (WARP on Windows, lavapipe on Linux), and check the pixels. Without any adapter they print `SKIPPED` and return. Set `VITRAL_REQUIRE_GPU=1` to make a missing adapter fail them instead; CI does this on Windows and Linux, so a skip there never passes silently.

```sh
VITRAL_REQUIRE_GPU=1 cargo test --workspace
```

The examples open real windows; check them by hand after changes to drawing or input:

```sh
cargo run -p vitral --example hello
cargo run -p vitral --example counter
cargo run -p vitral --example form
cargo run -p vitral --example notes
cargo run -p vitral --example log_viewer
cargo run -p vitral --example themes
cargo run -p vitral --example gallery
cargo run -p vitral --example preferences
cargo run -p vitral --example order_form
cargo run -p vitral --example dashboard
cargo run -p vitral --example custom_look
cargo run -p vitral --example photo_library --features file-dialogs
cargo run -p vitral --example vector_studio --features svg
cargo run -p vitral --example background_sync --features tray,notifications
cargo run -p vitral --example help_browser --features webview
cargo run -p vitral --example sales_dashboard --features charts
cargo run -p vitral --example booking_form --features date-picker,color-picker
cargo run -p vitral --example source_browser --features code-view,dock
```

Things tests cannot cover and that are worth trying by hand: typing with an input method (for example Japanese, also in password and number fields), the system clipboard with other applications, and changing dark mode, the accent color, high contrast or the text size in the system settings while an example runs. After changes to components, use `gallery` with only the keyboard, at 100%, 150% and 200% scale, with a screen reader, and open a select near each edge of the window.

The platform code for each system compiles only there. To check the Linux and macOS code from another system, add the targets with `rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin` and run `cargo clippy --workspace --all-targets --target <target> -- -D warnings`.

## Conventions

- Keep crates focused; split one when it mixes concerns.
- Add or update tests with every change in behavior, including failure cases.
- Support Windows, Linux and macOS.
- Update `docs/en/` and the matching file in `docs/pt-BR/` in the same change.
