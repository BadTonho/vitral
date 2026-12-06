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

/// What most applications need: `use vitral::prelude::*;`.
pub mod prelude {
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
        ScrollHandle, ThemeChoice, View, bitmap, canvas, column, container, dynamic, empty,
        for_each, gpu_surface, row, text, text_edit, use_clipboard, use_theme, use_theme_choice,
        virtual_list,
    };
    pub use vitral_view::{NativeBounds, NativeHostHandle, WindowKey, native_host, use_service};
    pub use vitral_widgets::{
        Binding, Emphasis, GridColumn, GridSort, Look, Menu, MenuItem, NumberFormat, SelectOption,
        Tab, Toast, ToastKind, TreeItem, button, checkbox, context_menu, data_grid, dialog, image,
        menu_button, number_field, popover, progress_bar, provide_look, radio, radio_group, select,
        slider, split_pane, switch, tabs, text_field, toast_host, toaster, tree_view,
    };
    #[cfg(feature = "svg")]
    pub use vitral_widgets::{SvgImage, svg_image};
}
