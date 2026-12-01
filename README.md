# Vitral

Vitral is a general-purpose, GPU-accelerated UI framework for Rust desktop applications of any kind: productivity tools, media and creative apps, dashboards, business software, launchers, settings panels and developer tools. Simple windows and complex, data-heavy interfaces use the same building blocks.

```rust
use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Counter").size(360.0, 240.0), counter)
        .run()
}

fn counter() -> impl View {
    let count = signal(0);
    column((
        text(move || format!("Clicks: {}", count.get())).font_size(22.0),
        button("Add")
            .emphasis(Emphasis::Primary)
            .on_click(move || count.update(|count| *count += 1)),
    ))
    .gap(16.0)
    .grow(1.0)
    .center()
}
```

Goals:

- **General purpose:** no API is shaped around one kind of application. Building blocks such as layout, text, lists, menus, overlays and animations fit any interface, and specialized widgets go in optional crates.
- **Plain Rust:** interfaces are written with chained methods. No macros or extra language are required.
- **Fine-grained reactivity:** the view function runs once; when a signal changes, only the properties that read it are updated and redrawn.
- **One portable backend:** drawing goes through `wgpu` on Windows, Linux and macOS.
- **Accessibility from the start:** the element tree is exposed to screen readers through `accesskit`.
- **Embedded webviews** as part of the framework, not an afterthought.
- **Fast with large interfaces:** long virtualized lists, large amounts of text and many panes stay smooth, without slowing down small apps.

> Status: stages 1 to 4 of the [roadmap](docs/en/roadmap/roadmap.md) are done: windows, signals, Flexbox/Grid layout, rounded boxes with borders and shadows, text, images, mouse and keyboard input, focus, shortcuts and actions, text editing with input methods, the clipboard, scrolling, virtual lists, theme tokens and the system's appearance preferences, the [basic components](docs/en/guide/components.md), [animations](docs/en/guide/animation.md), [popovers, menus, dialogs and toasts](docs/en/guide/menus-and-dialogs.md), [several windows and file dialogs](docs/en/guide/windows-and-files.md), translucent surfaces with background blur and screen reader support, all testable without a window. Screen reader support has [known problems and unchecked parts](docs/en/roadmap/roadmap.md#technical-debt). Media comes next.

## Getting started

See the [getting started guide](docs/en/guide/getting-started.md). The examples run with:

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
```

## Crates

| Crate | Purpose |
| --- | --- |
| `vitral` | The crate applications add (`cargo add vitral`). Brings the other crates together, with a `prelude`. |
| `vitral-core` | Geometry, colors, corners, borders and shadows. No dependencies. |
| `vitral-reactive` | Signals, memos, effects, scopes and context. |
| `vitral-text` | Fonts, shaping, measuring, glyph rasterization (`cosmic-text`) and editable text. |
| `vitral-layout` | Flexbox and Grid layout (`taffy`), with scrolling. |
| `vitral-theme` | Theme tokens, Vitral's own theme in its variants and modes, and the system preferences. |
| `vitral-render` | Scenes and the GPU renderer (`wgpu`): rounded boxes, borders, shadows and text, in a window or an image. |
| `vitral-view` | The element tree, the builders (`column`, `row`, `container`, `text`, `text_edit`, `bitmap`, `dynamic`, `for_each`, `virtual_list`), input, focus, controls, overlays, semantics, shortcuts and actions. |
| `vitral-widgets` | The basic components: behavior, the unstyled look and Vitral's look (`vitral-look` feature). |
| `vitral-platform` | `App`, windows, the event loop (`winit`), the clipboard (`arboard`) and the system preferences. |
| `vitral-animation` | Values that move: interpolation, easing, springs and tweens. |
| `vitral-a11y` | Screen reader support: the interface's semantics to AccessKit and back. |
| `vitral-testing` | Internal for now: drives interfaces in tests without a window. |
| `vitral-workspace-checks` | Internal: fails the tests if the workspace depends on code outside it or a published crate lacks its license files. |

## Building

Requires Rust 1.89 or newer.

```sh
cargo build --workspace
cargo test --workspace
```

See [docs/en/README.md](docs/en/README.md) for the documentation. Portuguese: [docs/pt-BR/README.md](docs/pt-BR/README.md).

## Security

Report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
