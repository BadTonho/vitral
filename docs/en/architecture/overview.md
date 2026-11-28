# Architecture Overview

## Layers

```
vitral-platform  ─► windows, input, webviews (winit, wry)
vitral-a11y      ─► screen readers (accesskit)
vitral-render    ─► GPU drawing (wgpu, text shaping)
vitral-animation ─► transitions and easing
vitral-layout    ─► Flexbox and Grid
        │
        ▼
vitral-core      ─► geometry, colors, shared types (no dependencies)
```

Every crate may depend on `vitral-core`. Higher layers depend on lower ones only where they need to, so a crate such as `vitral-layout` can be used and tested without a window or a GPU.

## `vitral-core`

- `Point`, `Size`, `Rect` and `Edges` describe positions and sizes in logical pixels, with `y` growing downward. Sizes are never negative.
- `Rect::contains` includes the top and left edges and excludes the right and bottom edges, so two rectangles placed side by side never both claim the same point.
- `Rect::intersect` returns `None` when rectangles only touch. `Rect::inset` shrinks a rectangle by padding or border widths without producing a negative size.
- `Color` stores straight (not premultiplied) alpha with channels between 0.0 and 1.0. It parses `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`, and `lerp` mixes two colors for transitions.

## Scope

Vitral is a general-purpose framework for every kind of desktop application, from a small settings window to a media editor, a dashboard or a developer tool. The core crates hold only building blocks that any interface needs. Widgets that only make sense for one kind of application go in optional crates built on the public API, so applications that do not need them never pay for them.

## Independence

The framework is developed alongside an application but must work without it:

- No crate may depend on code outside this repository, and applications built with the framework are never its dependencies. `vitral-workspace-checks` runs `cargo metadata` on the workspace during `cargo test --workspace` and lists every `path` dependency that leaves the repository.
- The framework does not write logs. It returns errors and lets the application record them.
- User-facing text comes from the application, so the framework has no translations of its own.
