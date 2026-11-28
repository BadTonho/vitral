# Vitral

Vitral is a general-purpose, GPU-accelerated UI framework for Rust desktop applications of any kind: productivity tools, media and creative apps, dashboards, business software, launchers, settings panels and developer tools. Simple windows and complex, data-heavy interfaces use the same building blocks.

Goals:

- **General purpose:** no API is shaped around one kind of application. Building blocks such as layout, text, lists, menus, overlays and animations fit any interface, and specialized widgets go in optional crates.
- **One portable backend:** drawing goes through `wgpu` on Windows and Linux.
- **Accessibility from the start:** the element tree is exposed to screen readers through `accesskit`.
- **Embedded webviews** as part of the framework, not an afterthought.
- **Fast with large interfaces:** long virtualized lists, large amounts of text and many panes stay smooth, without slowing down small apps.

> Status: early skeleton. Only `vitral-core` (geometry and colors) has code so far.

## Crates

| Crate | Purpose |
| --- | --- |
| `vitral-core` | Geometry, colors and the types every other crate shares. No dependencies. |
| `vitral-layout` | Flexbox and Grid layout. |
| `vitral-render` | GPU drawing: rectangles, rounded corners, borders, shadows, images, SVG and text. |
| `vitral-animation` | Value transitions with easing curves driven by the frame clock. |
| `vitral-a11y` | Screen reader support through `accesskit`. |
| `vitral-platform` | Windows, input events and embedded webviews. |
| `vitral-workspace-checks` | Internal, not published. Fails the tests if the workspace depends on code outside it. |

## Building

```sh
cargo build --workspace
cargo test --workspace
```

See [docs/en/README.md](docs/en/README.md) for the documentation. Portuguese: [docs/pt-BR/README.md](docs/pt-BR/README.md).

## License

MIT. See [LICENSE](LICENSE).
