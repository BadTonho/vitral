# Architecture Overview

## Crates

```
vitral            ─► what applications use: re-exports and a prelude
  ├─► vitral-widgets  ─► the basic components, unstyled and in Vitral's look
  │
vitral-platform   ─► App, windows, event loop (winit), clipboard, system preferences
  ├─► vitral-a11y     ─► the semantic tree to AccessKit and back
  │
vitral-view       ─► element tree, builders, input, focus, controls, overlays, editing,
  │                   lists, semantics, windows and file dialog requests
  ├─► vitral-animation ─► interpolation, easing, springs, tweens
  ├─► vitral-reactive ─► signals, memos, effects, scopes, context
  ├─► vitral-layout   ─► Flexbox, Grid and scrolling (taffy)
  ├─► vitral-theme    ─► theme tokens, Vitral's theme, system preferences type
  └─► vitral-render   ─► scenes and the GPU renderer (wgpu)
        └─► vitral-text ─► fonts, shaping, glyphs, editable text (cosmic-text)

vitral-core       ─► geometry, colors, paint types (used by all, depends on nothing)
```

Each crate can be used and tested without the ones above it. `vitral-layout`, `vitral-text`, `vitral-theme` and `vitral-reactive` need no window or GPU; `vitral-view` needs neither, which is how `vitral-testing` drives whole interfaces in tests.

See [animation](animation.md) and [windows and file dialogs](windows.md).

`vitral-widgets` depends only on `vitral-view` and the crates below it: components use the same public primitives other widget crates can use. See [controls and overlays](controls-and-overlays.md) and [accessibility](accessibility.md).

`vitral-theme` holds data only: the tokens, Vitral's theme and the `SystemPreferences` type. Reading the preferences from each system is the platform's job.

## A frame, step by step

1. **Build, once.** `App::window` takes a view function. When the window opens, `ViewTree::with_options` runs it and turns the returned `Element` description into live elements. Properties given as closures become effects; `dynamic`, `for_each` and `virtual_list` rebuild their part of the tree when their signals change. See [reactivity](reactivity.md).
2. **Change.** A signal changes, usually inside an event handler. The effects reading it store the new value in their element and mark what it needs: a repaint (a color), a new layout (visibility) or a new measurement (text content).
3. **Schedule.** The reactive runtime calls its change hook; the platform wakes the event loop and asks only the windows whose tree changed to redraw.
4. **Layout.** `ViewTree::frame` runs layout only if something marked it, measuring text and editors with `vitral-text`. Scroll offsets are applied, and what depends on the layout catches up: scroll handles learn their viewport, virtual lists build the rows now in view, and editors keep their caret visible. This repeats, a few times at most, while it changes the tree.
5. **Paint.** The tree is walked in order into a `Scene`: per element, its shadow, its box, its text, image or line (or, for an editor, the selection, text, composition underline and caret), then its children, clipped if the element clips, then its scrollbars and its outline. Overlays are painted after the whole tree, each modal one after its scrim. Assistive technologies that are listening then get what changed.
6. **Draw.** The `Renderer` turns the scene into GPU instances at the window's scale and draws them in one pass. See [rendering](rendering.md).

Input goes the other way: the platform converts events to logical pixels and Vitral types, and the tree routes them to handlers, focus, editors, scroll containers and actions. See [input](input.md).

## Rules the code follows

- **Logical pixels everywhere** above the renderer. Only the renderer multiplies by the display scale, so text and shapes stay sharp on high-DPI screens.
- **No borrow held while application code runs.** The reactive runtime and the element tree take handlers and effect bodies out before calling them. A click handler can change a signal whose effects update the very tree that dispatched the click.
- **Errors are returned, not logged.** `App::run` returns why it could not start; `App::on_error` receives problems that do not stop the application, such as shortcuts that cannot be parsed, clipboard failures and preferences that cannot be read.
- **No user-facing text.** Shortcut labels take the names of keys from the application, so they can be translated.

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
