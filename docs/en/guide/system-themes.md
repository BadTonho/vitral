# System Themes

Vitral provides optional theme and look crates that match the native design language of each desktop operating system, drawn entirely with Vitral's own tokens and primitives on top of the same component behavior and accessibility.

## Available themes

| Crate | `vitral` feature | Target look | Surface style |
| --- | --- | --- | --- |
| `vitral-theme-fluent` | `theme-fluent` | Windows 11 (Fluent 2) | Neutral surfaces, bottom accent indicator on focused fields, acrylic-like translucent floating layers |
| `vitral-theme-macos` | `theme-macos` | macOS (HIG) | Compact controls, accent-filled menu and select highlights, vibrancy-like translucent floating layers |
| `vitral-theme-adwaita` | `theme-adwaita` | GNOME (libadwaita) | Opaque surfaces, soft-filled borderless-at-rest buttons, generous corner radii |
| `vitral-theme-breeze` | `theme-breeze` | KDE Plasma (Breeze) | Opaque surfaces, crisp 1px outlines that highlight with the accent color on hover and focus, top accent bar on tabs |

Enable the meta-feature `system-themes` to include all four crates at once, or enable only the `theme-*` features your application needs.

## Using the current system's look

`vitral::system_theme_choice()` and `vitral::system_look()` pick the look matching the host operating system when its feature is enabled (Fluent on Windows, macOS on macOS, Breeze when `XDG_CURRENT_DESKTOP` includes `KDE` on Linux, and Adwaita otherwise on Linux), falling back to Vitral's own balanced default otherwise:

```rust
use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .theme(system_theme_choice())
        .window(WindowOptions::new("App"), root)
        .run()
}

fn root() -> impl View {
    provide_look(system_look());
    column((button("Save").emphasis(Emphasis::Primary),))
}
```

Every system theme compiles and runs on Windows, Linux and macOS, so applications can also select or preview any system look directly (for example via `vitral::theme_fluent::{theme_choice, look}`), as shown in the `system_themes` example:

```sh
cargo run -p vitral --features system-themes --example system_themes
```

## Contrast, preferences and licensing

- **No proprietary assets:** none of the system theme crates ship licensed system fonts or icon sets (such as Segoe UI, SF Pro or SF Symbols). They use `SystemPreferences.font_family` when the OS provides it and draw indicators with Vitral primitives.
- **Full preference tracking:** `theme_choice()` uses `ThemeChoice::follow_with`, so dark mode, high contrast, system accent colors, text scale, reduced motion and reduced transparency update reactively.
- **WCAG guarantees:** every theme verifies contrast in Light, Dark, HighContrastLight and HighContrastDark modes (`>= 4.5:1` text, `>= 7:1` in high contrast, `>= 3:1` controls and focus rings, `>= 2:1` disabled text), readable translucent layers over both black and white, and safe adjustment of arbitrary system accent colors.
