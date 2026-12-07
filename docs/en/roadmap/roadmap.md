# Roadmap and Decisions

Vitral is a general-purpose UI framework for Rust desktop applications of any kind. This page records the product decisions taken so far and the order in which the framework is built.

## Decisions

| Topic | Decision |
| --- | --- |
| Platforms | Windows, Linux and macOS. Mobile and web are out of scope for now. |
| Writing interfaces | Plain Rust with chained methods, such as `button("Save").on_click(...)`. An optional macro may come later as a convenience, never as a requirement. |
| License | `MIT OR Apache-2.0`, at the user's option. |
| Looks | Three kinds of theme over the same components: unstyled, Vitral's own theme (in three variants) and themes that follow each operating system's look. See [Themes](#themes). |
| Default look | Vitral's own theme, adapted to the system's preferences, in its Balanced variant. |
| Minimum Rust version | 1.89 (edition 2024), checked by CI. Raised from 1.85 in 0.0.2, because `cosmic-text` and `wgpu` need it. |
| Releases | Early `0.0.x` versions on crates.io, so the names belong to the project. They are honest about the current state. |

## Architecture choices

- **Retained element tree with reactive signals.** When a value changes, only the parts of the interface that read it update, which keeps large interfaces fast and small ones simple.
- **Behavior separate from appearance.** Every component has two layers: behavior (state, events, focus and accessibility), which never draws anything, and a theme, which decides how the component looks in each state (normal, hovered, pressed, focused, disabled). Every look below is a theme over the same behavior, so switching looks never means rewriting components.
- **Async without a fixed runtime.** Background work reports results to the interface, and the application chooses the executor.
- **Optional parts behind Cargo features,** such as webviews, SVG and the software renderer, so applications pay only for what they use.
- **Foundations:** `taffy` (layout), `cosmic-text` (text), `wgpu` (GPU), `resvg` (SVG), `winit` (windows and input), `accesskit` (accessibility) and `wry` (webviews), plus a software renderer for machines without a usable GPU, such as virtual machines and remote desktops.

## Themes

Applications choose a look; nothing about a component's behavior changes with it.

### Unstyled

Components with full behavior, keyboard support and accessibility, but no appearance. The application draws every state itself. Meant for applications with their own visual identity, such as branded products, launchers, creative tools and game menus. This layer is the base every other theme builds on.

### Vitral's own theme

A designed theme with light, dark and high-contrast modes, in three variants the application picks from:

| Variant | Character |
| --- | --- |
| **Neutral** | Clean and quiet. Opaque surfaces; fits any application without drawing attention to itself. |
| **Balanced** (default) | A neutral, highly legible base, with translucency only on layers that float above the content: menus, popups, dialogs and toasts. |
| **Glass** | Vitral's most distinctive look: translucent surfaces with blur, layering and depth, inspired by the name. Legibility comes first: text always sits on a surface with enough contrast. |

Theme values are reactive, so an application can let its users switch variant or mode at run time, for example from a settings screen, without restarting.

### System look

Optional crates whose themes follow each operating system's design, drawn by Vitral rather than using the system's own widgets (mixing native controls with a GPU-drawn surface breaks layering, clipping and animation). Planned order:

1. `vitral-theme-fluent`: Windows 11.
2. `vitral-theme-macos`: macOS.
3. `vitral-theme-adwaita` and `vitral-theme-breeze`: GNOME and KDE, since Linux has no single native look.

They use the system's fonts and icons where they are installed, but never bundle assets whose license forbids it, such as Segoe UI, SF Pro or SF Symbols. Each theme is complete or not shipped, to avoid a look that is almost, but not quite, native.

### System preferences

Every theme can read what the user chose in the operating system: light or dark mode, accent color, default font and text scale, high contrast and "reduce motion". Vitral's own theme follows them by default, which gives much of the feel of a native application without imitating one.

### Theme tokens

All themes are built on the same tokens, so they can be mixed and adjusted:

- **Colors by role**, not by hue: surface, raised surface, text, muted text, accent, accent text, border, focus ring, danger, warning, success, selection and scrollbar.
- **Shape and space:** corner radii, spacing steps, border widths.
- **Typography:** families, sizes, weights and line heights for each text role.
- **Depth and materials:** shadows for each elevation, and whether a surface is opaque or translucent with blur.
- **Motion:** durations and easing curves, set to zero when the system asks to reduce motion.
- **Component styles by state:** how each component looks when normal, hovered, pressed, focused or disabled.

## Stages

1. **Core** (done in 0.0.2): application and window, element tree with signals, Flexbox/Grid layout, rectangles with rounded corners, borders and shadows, plain text, mouse input and a test harness that runs without a window. Ends with "hello world" and "counter" examples.
2. **Interaction** (done in 0.0.3): text editing with input methods (IME), focus and Tab navigation, keyboard shortcuts and actions, clipboard, scrolling, virtualized lists, the theme tokens above, and reading the system preferences (mode, accent color, font, contrast, reduced motion).
3. **Basic components** (done in 0.0.4, with [screen reader technical debt](#technical-debt)), each with unstyled behavior, accessibility and Vitral's theme in its Neutral and Balanced variants: button, checkbox, radio button, switch, slider, text and number fields, select, progress bar and image. Screen reader support on macOS (VoiceOver) and Linux (Orca) is not verified yet.
4. **Layers and windows** (done in 0.0.5): animations (transitions, springs and the system "reduce motion" setting), popovers, menus, dialogs, toasts, multiple windows and file dialogs, and translucent surfaces with background blur, which complete the Balanced variant and enable the Glass variant. The blur shows what is behind a surface inside the window; the window itself is opaque. The new components have not been checked with a screen reader.
5. **Media** (done in 0.0.6): image decoding (`images` feature), nearest/linear filtering and tinting, HiDPI SVG rendering via `resvg` (`svg` feature), a reactive 2D vector canvas, an application-owned `wgpu` surface composited with rounded corners and translucent overlays (for games, CAD, video and 3D), and internal plus OS file drag and drop.
6. **Advanced components** (implemented in the current development version): an editable, virtualized data grid, a virtualized tree, tabs, split panes, a read-only element inspector and optional software rendering with GPU initialization fallback. See [Advanced Components](../guide/advanced-components.md).
7. **System integration** (implemented in the current development version): an extension point for optional crates (platform extensions, services and native hosts), a system tray icon, system notifications and webviews, plus optional crates for charts, date and color pickers, a code view and docking panels, each behind a feature of `vitral`. See [System integration](../guide/system-integration.md), [Charts](../guide/charts.md), [Date and color pickers](../guide/pickers.md), [Code view](../guide/code-view.md), [Docking panels](../guide/docking.md) and [Extensions](../architecture/extensions.md).
8. **System looks** (implemented in the current development version): optional theme and look crates (`vitral-theme-fluent`, `vitral-theme-macos`, `vitral-theme-adwaita` and `vitral-theme-breeze`) behind `theme-*` / `system-themes` features, `system_theme_choice()` and `system_look()`, full skin structs for advanced components (`ItemStyle`, `TabStyle`, `SplitterStyle`) and final polish of Vitral's own variants. See [System themes](../guide/system-themes.md).

Each stage adds tests for everything it delivers and examples from different kinds of applications.

## Technical debt

Known problems that do not block the next stage.

### Screen readers

Found with Narrator on Windows (in Portuguese), using the `gallery` example with its default style.

- **Wrong position in sets.** Radio buttons and list options are announced one place too high. Vitral counts positions from one, while AccessKit counts from zero, and `vitral-a11y` passes the number on unchanged.
- **Missing set size.** Narrator does not say how many options there are. The cause seen in the code is that `vitral-a11y` sets the size on each item, while AccessKit expects it on the group or list.
- **Missing test.** Tests check positions in Vitral's own tree, not in the converted AccessKit nodes. The fix needs a test of the latter, and radio groups and selects need to be checked with Narrator again.
- **To be confirmed.** A progress bar with no known value is read as "0%", although Vitral sends no current value. Deleting selected text was read as "new line" the one time it was tried. Neither was compared with another application.
- **Not checked.** The Neutral and Unstyled styles, the light, dark and high-contrast modes picked in the example, invalid fields, descriptions and the other examples.
- **Stage 4 components.** Popovers, menus, dialogs, toasts and their announcements have not been tried with Narrator or any other screen reader. Their semantics are only checked in tests.
- **Stage 6 components.** The data grid, tree, tabs and split panes have automated keyboard and accessibility coverage. Their announcements still need hands-on testing with Narrator, VoiceOver and Orca.
- **Stage 7 components.** Charts, calendars, color pickers, the code view and docking panels are checked in tests only. The code view does not expose its selection to assistive technologies yet.

### Stage 7

- **Manual checks.** The tray icon, notifications and webviews were built and tested with fakes, and their system code compiles for each platform in CI. They still need to be tried by hand: on Windows, with the `background_sync` and `help_browser` examples, and on Linux (KDE, GNOME with AppIndicator, Xfce) and macOS, where nothing has been tried yet.
- **Webviews on Wayland.** A page cannot be placed inside a Wayland window, so it reports `Unsupported` there. XWayland works.
- **Webviews above the interface.** A page is a native window, so it always shows above what Vitral draws. It hides while something covers it instead of being drawn underneath.
- **Notifications on macOS** need the application to be in a bundle.
- **Code view.** There is no line wrap. Characters that fonts draw wider than one cell, such as many East Asian ones, are not measured. A Shift-click does not extend the selection, because pointer events do not carry modifier keys.
- **Overlays that do not fit.** A popover or calendar taller than the window is cut off instead of shrinking or scrolling.
- **Docking.** Tabs cannot be dragged between windows, so a floating group only goes back when its window closes or through its tab menu. Floating windows open at the system's default position.
