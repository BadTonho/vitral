//! Vitral: a general-purpose, GPU-accelerated UI framework for Rust desktop applications of
//! any kind.
//!
//! ```no_run
//! use vitral::prelude::*;
//!
//! fn main() -> vitral::Result {
//!     App::new()
//!         .window(WindowOptions::new("Counter").size(360.0, 240.0), counter)
//!         .run()
//! }
//!
//! fn counter() -> impl View {
//!     let count = signal(0);
//!     column((
//!         text(move || format!("Clicks: {}", count.get())).font_size(20.0),
//!         container(text("Add").color(Color::WHITE))
//!             .padding(Edges::symmetric(8.0, 16.0))
//!             .background(Color::from_hex("#3366ff").unwrap())
//!             .corner_radius(8.0)
//!             .on_click(move |_| count.update(|count| *count += 1)),
//!     ))
//!     .gap(12.0)
//!     .padding(24.0)
//! }
//! ```
//!
//! The view function runs once. Closures passed as properties, such as the text above, run
//! again when the signals they read change, and only what they set is updated and redrawn.
//!
//! The crates behind this one are also available as modules, for less common needs.

#[cfg(feature = "images")]
pub use vitral_core::ImageDecodeError;
pub use vitral_core::{
    Bitmap, BitmapError, Border, Color, Corners, Edges, ImageFilter, Outline, ParseColorError,
    Point, Rect, Shadow, Size,
};
pub use vitral_platform::{
    App, Error, ExtensionCx, ExtensionProxy, PlatformExtension, PreferencesError,
    RendererPreference, WindowAccess, WindowOptions,
};

/// Line, area, bar, scatter and pie charts.
#[cfg(feature = "charts")]
pub use vitral_charts as charts;
/// A read-only code view with line numbers, selection and highlighting.
#[cfg(feature = "code-view")]
pub use vitral_code_view as code_view;
/// A color picker and a button that opens one.
#[cfg(feature = "color-picker")]
pub use vitral_color_picker as color_picker;
/// Geometry, colors and paint types.
pub use vitral_core as core;
/// A calendar and a date field.
#[cfg(feature = "date-picker")]
pub use vitral_date_picker as date_picker;
/// Panels in tab groups that people split, rearrange and float into windows.
#[cfg(feature = "dock")]
pub use vitral_dock as dock;
/// Flexbox and Grid layout.
pub use vitral_layout as layout;
/// The system's notifications.
#[cfg(feature = "notifications")]
pub use vitral_notify as notify;
/// Windows and the event loop.
pub use vitral_platform as platform;
/// Signals, memos and effects.
pub use vitral_reactive as reactive;
/// Scenes and the GPU renderer.
pub use vitral_render as render;
/// Fonts, shaping, measuring and editable text.
pub use vitral_text as text_system;
/// Theme tokens, Vitral's own theme and the system preferences.
pub use vitral_theme as theme;
/// GNOME Adwaita theme and look.
#[cfg(feature = "theme-adwaita")]
pub use vitral_theme_adwaita as theme_adwaita;
/// KDE Plasma Breeze theme and look.
#[cfg(feature = "theme-breeze")]
pub use vitral_theme_breeze as theme_breeze;
/// Windows 11 Fluent 2 theme and look.
#[cfg(feature = "theme-fluent")]
pub use vitral_theme_fluent as theme_fluent;
/// macOS HIG theme and look.
#[cfg(feature = "theme-macos")]
pub use vitral_theme_macos as theme_macos;
/// An icon with a menu in the system tray.
#[cfg(feature = "tray")]
pub use vitral_tray as tray;
/// Elements, builders, input, focus, shortcuts and actions.
pub use vitral_view as view;
/// Web pages inside the interface.
#[cfg(feature = "webview")]
pub use vitral_webview as webview;
/// The basic components, their looks and Vitral's own look.
pub use vitral_widgets as widgets;

/// The result of running an application.
pub type Result<T = (), E = Error> = std::result::Result<T, E>;

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn is_kde_desktop(xdg_current_desktop: Option<&str>) -> bool {
    xdg_current_desktop.is_some_and(|desktop| {
        desktop
            .split(':')
            .any(|entry| entry.trim().eq_ignore_ascii_case("KDE"))
    })
}

/// The reactive [`ThemeChoice`](vitral_view::ThemeChoice) that matches the current
/// operating system when the matching `theme-*` feature is enabled, falling back to
/// Vitral's balanced default theme otherwise.
pub fn system_theme_choice() -> vitral_view::ThemeChoice {
    #[cfg(all(target_os = "windows", feature = "theme-fluent"))]
    {
        return vitral_theme_fluent::theme_choice();
    }
    #[cfg(all(target_os = "macos", feature = "theme-macos"))]
    {
        return vitral_theme_macos::theme_choice();
    }
    #[cfg(all(
        not(any(target_os = "windows", target_os = "macos")),
        any(feature = "theme-breeze", feature = "theme-adwaita")
    ))]
    {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
        if is_kde_desktop(desktop.as_deref()) {
            #[cfg(feature = "theme-breeze")]
            return vitral_theme_breeze::theme_choice();
        }
        #[cfg(feature = "theme-adwaita")]
        return vitral_theme_adwaita::theme_choice();
        #[cfg(all(not(feature = "theme-adwaita"), feature = "theme-breeze"))]
        return vitral_theme_breeze::theme_choice();
    }
    #[allow(unreachable_code)]
    vitral_view::ThemeChoice::default()
}

/// The [`Look`](vitral_widgets::Look) that matches the current operating system when the
/// matching `theme-*` feature is enabled, falling back to [`Look::default`](vitral_widgets::Look::default)
/// otherwise.
pub fn system_look() -> vitral_widgets::Look {
    #[cfg(all(target_os = "windows", feature = "theme-fluent"))]
    {
        return vitral_theme_fluent::look();
    }
    #[cfg(all(target_os = "macos", feature = "theme-macos"))]
    {
        return vitral_theme_macos::look();
    }
    #[cfg(all(
        not(any(target_os = "windows", target_os = "macos")),
        any(feature = "theme-breeze", feature = "theme-adwaita")
    ))]
    {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
        if is_kde_desktop(desktop.as_deref()) {
            #[cfg(feature = "theme-breeze")]
            return vitral_theme_breeze::look();
        }
        #[cfg(feature = "theme-adwaita")]
        return vitral_theme_adwaita::look();
        #[cfg(all(not(feature = "theme-adwaita"), feature = "theme-breeze"))]
        return vitral_theme_breeze::look();
    }
    #[allow(unreachable_code)]
    vitral_widgets::Look::default()
}

/// What most applications need: `use vitral::prelude::*;`.
pub mod prelude {
    pub use crate::{system_look, system_theme_choice};
    pub use vitral_core::{
        Bitmap, Border, Color, Corners, Edges, ImageFilter, Outline, Point, Rect, Shadow, Size,
    };
    pub use vitral_layout::{Align, Inset, Justify, Length, Track};
    pub use vitral_platform::{App, RendererPreference, WindowOptions};
    pub use vitral_reactive::{Memo, Signal, batch, effect, memo, signal};
    pub use vitral_render::{
        CanvasDrawing, ColorStop, FillRule, GpuFrameContext, GpuPainter, GpuSurface, LineCap,
        LineJoin, Paint, Painter, Path, PathBuilder, StrokeStyle, Transform2D,
    };
    #[cfg(feature = "svg")]
    pub use vitral_render::{Svg, SvgError};
    pub use vitral_text::FontFamily;
    pub use vitral_theme::{Mode, StateStyle, TextRole, Theme, Variant};
    #[cfg(feature = "svg")]
    pub use vitral_view::svg;
    pub use vitral_view::{
        Corner, Easing, OverlayMotion, Placement, Spring, Transition, WindowHandle, animated,
        use_file_dialog, use_timers, use_window, use_windows,
    };
    pub use vitral_view::{
        CursorIcon, DragEndEvent, DragEvent, DragPayload, DragStart, DropEffect, EditAction,
        Element, FileDropEvent, Fit, FocusHandle, GpuSurfaceHandle, Interaction, ItemHeight,
        KeyEvent, Keymap, MouseButton, Orientation, PointerEvent, Propagation, ScrollAxes,
        ScrollDelta, ScrollHandle, ThemeChoice, View, WheelEvent, bitmap, canvas, column,
        container, dynamic, empty, for_each, gpu_surface, row, text, text_edit, use_clipboard,
        use_theme, use_theme_choice, virtual_list,
    };
    pub use vitral_view::{NativeBounds, NativeHostHandle, WindowKey, native_host, use_service};
    pub use vitral_widgets::{
        Binding, Emphasis, GridColumn, GridSort, Look, Menu, MenuItem, NumberFormat, SelectOption,
        Tab, Toast, ToastKind, TreeItem, button, checkbox, context_menu, data_grid, dialog, image,
        menu_button, menu_popup, number_field, popover, progress_bar, provide_look, radio,
        radio_group, select, slider, split_pane, switch, tabs, text_field, toast_host, toaster,
        tree_view,
    };
    #[cfg(feature = "svg")]
    pub use vitral_widgets::{SvgImage, svg_image};
}

#[cfg(test)]
mod tests {
    use super::is_kde_desktop;

    #[test]
    fn kde_desktop_detection_handles_colon_lists_and_casing() {
        assert!(is_kde_desktop(Some("KDE")));
        assert!(is_kde_desktop(Some("ubuntu:kde")));
        assert!(!is_kde_desktop(Some("GNOME")));
        assert!(!is_kde_desktop(Some("ubuntu:GNOME")));
        assert!(!is_kde_desktop(None));
    }
}
