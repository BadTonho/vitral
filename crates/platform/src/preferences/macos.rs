//! System preferences on macOS, from AppKit.

use super::PreferencesError;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor, NSColorSpace, NSFont,
    NSWorkspace,
};
use objc2_foundation::NSArray;
use vitral_core::Color;
use vitral_theme::{ColorScheme, SystemPreferences};

#[allow(unused_unsafe)]
pub(crate) fn read() -> Result<SystemPreferences, PreferencesError> {
    let Some(main_thread) = MainThreadMarker::new() else {
        return Err(PreferencesError(
            "the preferences are read on the main thread".into(),
        ));
    };
    let mut preferences = SystemPreferences::default();
    // SAFETY: these AppKit calls are made on the main thread, which `main_thread` proves, and
    // the appearance names are constants AppKit provides.
    unsafe {
        let application = NSApplication::sharedApplication(main_thread);
        let appearance = application.effectiveAppearance();
        let names = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
        if let Some(best) = appearance.bestMatchFromAppearancesWithNames(&names)
            && &*best == NSAppearanceNameDarkAqua
        {
            preferences.color_scheme = ColorScheme::Dark;
        }

        let accent = NSColor::controlAccentColor();
        if let Some(srgb) = accent.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) {
            preferences.accent = Some(Color::rgba(
                srgb.redComponent() as f32,
                srgb.greenComponent() as f32,
                srgb.blueComponent() as f32,
                1.0,
            ));
        }

        let workspace = NSWorkspace::sharedWorkspace();
        preferences.high_contrast = workspace.accessibilityDisplayShouldIncreaseContrast();
        preferences.reduce_motion = workspace.accessibilityDisplayShouldReduceMotion();
        preferences.reduce_transparency = workspace.accessibilityDisplayShouldReduceTransparency();

        let font = NSFont::systemFontOfSize(0.0);
        preferences.font_family = font.familyName().map(|name| name.to_string());
    }
    Ok(preferences.sanitized())
}

/// macOS reports appearance changes to the window, and the other preferences are read again
/// when the application becomes active, so nothing needs to listen in the background.
pub(crate) struct Watcher;

pub(crate) fn watch(
    _notify: impl Fn() + Send + Sync + Clone + 'static,
) -> Result<Watcher, PreferencesError> {
    Ok(Watcher)
}
