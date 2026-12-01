# System Preferences

`vitral-platform` reads the user's appearance preferences when the application starts and keeps them up to date in a `Signal<SystemPreferences>` shared by every window. Themes that follow the system read it, so a change in the system settings restyles every window without restarting.

| Preference | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Light or dark | `UISettings` background color | Portal `org.freedesktop.appearance` `color-scheme` | Effective appearance (Aqua or Dark Aqua) |
| Accent color | `UISettings` accent color | Portal `accent-color` | `NSColor.controlAccentColor` |
| Interface font | System message font (`SystemParametersInfoW`) | GNOME `font-name` or KDE `font`, through the portal | System font family |
| Text scale | `UISettings.TextScaleFactor` | GNOME `text-scaling-factor` | Not available; always 1 |
| High contrast | `AccessibilitySettings.HighContrast` | Portal `contrast` | Increase contrast |
| Reduce motion | `UISettings.AnimationsEnabled` | Portal `reduced-motion`, GNOME `enable-animations` or KDE `AnimationDurationFactor` | Reduce motion |
| Reduce transparency | `UISettings.AdvancedEffectsEnabled` | Not available; always off | Reduce transparency |

On Linux, everything comes from the XDG desktop portal's settings interface, which GNOME, KDE and other desktops provide; the portal's own `org.freedesktop.appearance` values win over the desktop-specific ones.

## Changes

- **Windows:** change events from `UISettings` and `AccessibilitySettings`.
- **Linux:** the portal's `SettingChanged` signal, received on a background thread.
- **macOS:** the window's appearance change, and a new read whenever the application becomes active again, which covers changes made in System Settings.

On every system the preferences are also read again when the system reports a theme change or a window gains focus.

## When they cannot be read

Without a desktop portal or a session bus, as in minimal containers, the defaults are used silently. Other failures are reported through `App::on_error` as `Error::Preferences`, and the application keeps running with defaults.

Values are checked before use: a text scale that is not a positive number becomes 1 and is limited to between 0.5 and 4, and empty font names are dropped.

## Code

`crates/platform/src/preferences/` holds one module per system plus `parse.rs`, which turns the values each system stores (portal values, Pango and Qt font descriptions, Windows colors and font names) into `SystemPreferences`. The parsers are tested on every system.
