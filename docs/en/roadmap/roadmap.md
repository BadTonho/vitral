# Roadmap and Decisions

Vitral is a general-purpose UI framework for Rust desktop applications of any kind. This page records the product decisions taken so far and the order in which the framework is built.

## Decisions

| Topic | Decision |
| --- | --- |
| Platforms | Windows, Linux and macOS. Mobile and web are out of scope for now. |
| Writing interfaces | Plain Rust with chained methods, such as `button("Save").on_click(...)`. An optional macro may come later as a convenience, never as a requirement. |
| License | `MIT OR Apache-2.0`, at the user's option. |
| Default look | Open. The goal is to offer three: Vitral's own design language, a look that follows each operating system, and an unstyled mode for applications that draw everything themselves. Decided in the last stage. |
| Minimum Rust version | 1.89 (edition 2024), checked by CI. Raised from 1.85 in 0.0.2, because `cosmic-text` and `wgpu` need it. |
| Releases | Early `0.0.x` versions on crates.io, so the names belong to the project. They are honest about the current state. |

## Architecture choices

- **Retained element tree with reactive signals.** When a value changes, only the parts of the interface that read it update, which keeps large interfaces fast and small ones simple.
- **Behavior separate from appearance.** Every component has two layers: behavior (state, events, focus and accessibility), which never draws anything, and a theme, which decides how the component looks. The three default looks above are themes over the same behavior, so choosing between them never means rewriting components.
- **Async without a fixed runtime.** Background work reports results to the interface, and the application chooses the executor.
- **Optional parts behind Cargo features,** such as webviews, SVG and the software renderer, so applications pay only for what they use.
- **Foundations:** `taffy` (layout), `cosmic-text` (text), `wgpu` (GPU), `resvg` (SVG), `winit` (windows and input), `accesskit` (accessibility) and `wry` (webviews), plus a software renderer for machines without a usable GPU, such as virtual machines and remote desktops.

## Stages

1. **Core** (done in 0.0.2): application and window, element tree with signals, Flexbox/Grid layout, rectangles with rounded corners, borders and shadows, plain text, mouse input and a test harness that runs without a window. Ends with "hello world" and "counter" examples.
2. **Interaction:** text editing with input methods (IME), focus and Tab navigation, keyboard shortcuts and actions, clipboard, scrolling, virtualized lists, and theme tokens (light, dark, high contrast).
3. **Basic components,** each with behavior, theme and accessibility: button, checkbox, radio button, switch, slider, text and number fields, select, progress bar and image.
4. **Layers and windows:** animations (transitions, springs and the system "reduce motion" setting), popups, menus, dialogs, toasts, multiple windows and file dialogs.
5. **Media:** images, SVG, a vector canvas, an application-owned `wgpu` surface (for games, CAD, video and 3D) and drag and drop.
6. **Advanced components:** data grid, tree, tabs, split panes, an element inspector and the software renderer.
7. **System integration:** webviews, system tray, notifications, and optional crates such as charts, date and color pickers, a code view and docking panels.
8. **Default look:** settle the open decision above and ship the chosen themes.

Each stage adds tests for everything it delivers and examples from different kinds of applications.
