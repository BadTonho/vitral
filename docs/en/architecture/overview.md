# Architecture Overview

## Crates

```
vitral            ─► what applications use: re-exports and a prelude
  │
vitral-platform   ─► App, windows, event loop (winit)
  │
vitral-view       ─► element tree, builders, pointer events
  ├─► vitral-reactive ─► signals, memos, effects, scopes
  ├─► vitral-layout   ─► Flexbox and Grid (taffy)
  └─► vitral-render   ─► scenes and the GPU renderer (wgpu)
        └─► vitral-text ─► fonts, shaping, glyphs (cosmic-text)

vitral-core       ─► geometry, colors, paint types (used by all, depends on nothing)
```

Each crate can be used and tested without the ones above it. `vitral-layout`, `vitral-text` and `vitral-reactive` need no window or GPU; `vitral-view` needs neither, which is how `vitral-testing` drives whole interfaces in tests.

Not started yet: `vitral-a11y` (stage 3) and `vitral-animation` (stage 4).

## A frame, step by step

1. **Build, once.** `App::window` takes a view function. When the window opens, `ViewTree::new` runs it and turns the returned `Element` description into live elements. Properties given as closures become effects. See [reactivity](reactivity.md).
2. **Change.** A signal changes, usually inside an event handler. The effects reading it store the new value in their element and mark what it needs: a repaint (a color), a new layout (visibility) or a new measurement (text content).
3. **Schedule.** The reactive runtime calls its change hook; the platform wakes the event loop and asks only the windows whose tree changed to redraw.
4. **Layout.** `ViewTree::frame` runs layout only if something marked it, measuring text leaves with `vitral-text`.
5. **Paint.** The tree is walked in order into a `Scene`: per element, its shadow, its box, its text, then its children, clipped if the element clips.
6. **Draw.** The `Renderer` turns the scene into GPU instances at the window's scale and draws them in one pass. See [rendering](rendering.md).

Pointer events go the other way: the platform converts the cursor position to logical pixels, the tree finds the element under it (the topmost, last drawn) and calls the nearest handler from that element up through its ancestors.

## Rules the code follows

- **Logical pixels everywhere** above the renderer. Only the renderer multiplies by the display scale, so text and shapes stay sharp on high-DPI screens.
- **No borrow held while application code runs.** The reactive runtime and the element tree take handlers and effect bodies out before calling them. A click handler can change a signal whose effects update the very tree that dispatched the click.
- **Errors are returned, not logged.** `App::run` returns why it could not start; `App::on_error` receives problems that do not stop the application.

## `vitral-core`

- `Point`, `Size`, `Rect` and `Edges` describe positions and sizes in logical pixels, with `y` growing downward. Sizes are never negative.
- `Rect::contains` includes the top and left edges and excludes the right and bottom edges, so two rectangles placed side by side never both claim the same point.
- `Rect::intersect` returns `None` when rectangles only touch. `Rect::inset` shrinks a rectangle by padding; `Rect::expanded` and `Rect::translated` grow and move it.
- `Color` stores straight (not premultiplied) alpha with channels between 0.0 and 1.0. It parses `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`, and `lerp` mixes two colors.
- `Corners` (a radius per corner, limited to half the shorter side), `Border` and `Shadow` describe how a box is painted.

## Scope

Vitral is a general-purpose framework for every kind of desktop application, from a small settings window to a media editor, a dashboard or a developer tool. The core crates hold only building blocks that any interface needs. Widgets that only make sense for one kind of application go in optional crates built on the public API, so applications that do not need them never pay for them.

## Independence

The framework is developed alongside an application but must work without it:

- No crate may depend on code outside this repository, and applications built with the framework are never its dependencies. `vitral-workspace-checks` runs `cargo metadata` on the workspace during `cargo test --workspace` and lists every `path` dependency that leaves the repository.
- The framework does not write logs. It returns errors and lets the application record them.
- User-facing text comes from the application, so the framework has no translations of its own.
