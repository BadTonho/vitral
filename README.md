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
        container(text("Add").color(Color::WHITE))
            .padding(Edges::symmetric(10.0, 20.0))
            .background(Color::from_hex("#3366ff").unwrap())
            .corner_radius(8.0)
            .on_click(move |_| count.update(|count| *count += 1)),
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

> Status: stages 1 and 2 of the [roadmap](docs/en/roadmap/roadmap.md) are done: windows, signals, Flexbox/Grid layout, rounded boxes with borders and shadows, text, mouse and keyboard input, focus and Tab navigation, shortcuts and actions, text editing with input methods, the clipboard, scrolling, virtual lists, theme tokens and the system's appearance preferences, all testable without a window. Ready-made components come next.

## Getting started

See the [getting started guide](docs/en/guide/getting-started.md). The examples run with:

```sh
cargo run -p vitral --example hello
cargo run -p vitral --example counter
cargo run -p vitral --example form
cargo run -p vitral --example notes
cargo run -p vitral --example log_viewer
cargo run -p vitral --example themes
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
| `vitral-view` | The element tree, the builders (`column`, `row`, `container`, `text`, `text_edit`, `dynamic`, `for_each`, `virtual_list`), input, focus, shortcuts and actions. |
| `vitral-platform` | `App`, windows, the event loop (`winit`), the clipboard (`arboard`) and the system preferences. |
| `vitral-animation` | Not started: transitions and easing (stage 4). |
| `vitral-a11y` | Not started: screen reader support (stage 3). |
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
