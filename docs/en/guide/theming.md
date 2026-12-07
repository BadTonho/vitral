# Theming

Every window has a theme, built from tokens, that follows the system preferences unless the application fixes it. Components and applications read tokens instead of fixed values, so switching variant or mode changes how everything looks without changing how anything behaves.

## Choosing a theme

```rust
App::new()
    .theme(ThemeChoice::FollowSystem(Variant::Glass))
    .window(options, view)
    .run()
```

- `ThemeChoice::FollowSystem(variant)` (the default, with `Variant::Balanced`) uses Vitral's own theme in that variant, following the system's light or dark mode, high contrast, accent color, interface font, text size and reduced motion.
- `ThemeChoice::follow_with(id, builder)` resolves a custom or [system theme](system-themes.md) reactively from `SystemPreferences`.
- `ThemeChoice::fixed(theme)` uses exactly `theme`.

Views can switch at run time, for example from a settings screen:

```rust
let choice = use_theme_choice();
container(text("Dark")).on_click(move |_| {
    choice.set(ThemeChoice::fixed(Theme::vitral(Variant::Balanced, Mode::Dark)))
})
```

## Reading the theme

`use_theme()` returns the theme as a reactive `Memo<Theme>`. Read it in closure properties and they follow every change:

```rust
let theme = use_theme();
container(text("Card"))
    .background(move || theme.get().colors.raised_surface)
    .corner_radius(move || Corners::all(theme.get().shape.radii.large))
    .shadow(move || theme.get().elevation.shadow(2))
```

Text without a color uses the theme's text color. A container's color and text style (`.color`, `.text_style`, `.font_size`, ...) pass to the text inside it that sets none. A window without a background color uses the theme's surface color. Layout and text style properties accept closures too, so spacing and typography follow the theme:

```rust
column(content)
    .gap(move || theme.get().spacing.step(3))
    .text_style(move || theme.get().typography.body.clone())
```

`use_system_preferences()` gives the system preferences themselves.

## Tokens

| Group | Contents |
| --- | --- |
| `colors` | Colors by role: surface, raised surface, text, muted text, accent, accent text, border, control border, focus ring, danger, danger text, warning, success, selection, scrollbar, and disabled text, surface and border; plus `data`, eight colors for data that must be told apart, such as chart series or code tokens, each with a contrast of at least 4.5:1 against the surface. |
| `shape` | Corner radii (small, medium, large), border widths, focus ring width and offset, scrollbar width. |
| `spacing` | Eight spacing steps, from tight to loose. |
| `typography` | A `TextStyle` per text role: display, title, heading, body, label, caption and code. |
| `elevation` | A shadow per level, from 0 (flat) to 4. |
| `materials` | Opaque or translucent with blur, per layer: base, raised, floating and overlay. Draw one with `Element::material`; `Material::fallback` gives its opaque color. |
| `motion` | Durations (fast, normal, slow, caret blink) and easing curves (standard, enter, exit), all zero when the system asks to reduce motion. |

`StateStyle<T>` holds a value per interaction state for component styles.

## Vitral's own theme

`Theme::vitral(variant, mode)` builds it directly, and `Theme::from_preferences(variant, &preferences)` follows the given preferences. External theme families can apply `preferences` to any base `Theme` with `Theme::with_preferences(&preferences)`; see [system themes](system-themes.md).

- **Variants:** `Neutral` (opaque everywhere), `Balanced` (translucent only on floating layers and overlays) and `Glass` (translucent layers throughout, with stronger secondary text). The blur shows what the window itself draws behind a surface; the window's own background stays opaque. High contrast, and the system setting that reduces transparency, make every material opaque.
- Text and secondary text reach at least 4.5:1 on every translucent material, over anything behind it.
- **Modes:** `Light`, `Dark`, `HighContrastLight` and `HighContrastDark`. High contrast is always opaque and keeps its own accent.
- Text colors reach a contrast ratio of at least 4.5:1 on every surface (7:1 in high contrast); the focus ring, the accent and the outlines of controls (`control_border`) at least 3:1. Disabled text, which WCAG exempts, keeps at least 2:1. A system accent color is adjusted when needed to keep these ratios, and the text on it is black or white, whichever reads better. Selection highlights are kept light enough for the text over them.

`contrast_ratio`, `with_contrast`, `readable_on` and `contrast_problems` let applications check their own palettes the same way.

## Components

Vitral's components follow the theme through their style values, such as `ButtonStyle::from_theme`; see [custom looks](custom-looks.md). Floating layers, such as menus and a select's list, use the theme's floating material, and dialogs the overlay material.

```rust
container(toolbar).material(move || theme.get().materials.get(Layer::Raised))
```

## System preferences

See [system preferences](../architecture/system-preferences.md) for where each one comes from on Windows, Linux and macOS.
