//! System preferences on Windows: `UISettings`, `AccessibilitySettings` and the system
//! message font.

use super::{PreferencesError, parse};
use vitral_theme::{ColorScheme, SystemPreferences};
use windows::{
    Foundation::TypedEventHandler,
    UI::ViewManagement::{AccessibilitySettings, UIColorType, UISettings},
    Win32::UI::WindowsAndMessaging::{
        NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        SystemParametersInfoW,
    },
};

fn error(context: &str, error: windows::core::Error) -> PreferencesError {
    PreferencesError(format!("{context}: {}", error.message()))
}

/// The font Windows uses for message boxes, which is the interface font.
fn message_font() -> Option<String> {
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    // SAFETY: `metrics` is a properly sized, writable NONCLIENTMETRICSW, as the call requires.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            Some(std::ptr::from_mut(&mut metrics).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.ok()?;
    parse::utf16_name(&metrics.lfMessageFont.lfFaceName)
}

pub(crate) fn read() -> Result<SystemPreferences, PreferencesError> {
    let settings = UISettings::new().map_err(|e| error("UISettings", e))?;
    let mut preferences = SystemPreferences::default();
    if let Ok(background) = settings.GetColorValue(UIColorType::Background) {
        let background =
            parse::windows_color(background.A, background.R, background.G, background.B);
        if parse::is_dark_background(background) {
            preferences.color_scheme = ColorScheme::Dark;
        }
    }
    if let Ok(accent) = settings.GetColorValue(UIColorType::Accent) {
        preferences.accent = Some(parse::windows_color(accent.A, accent.R, accent.G, accent.B));
    }
    if let Ok(scale) = settings.TextScaleFactor() {
        preferences.text_scale = scale as f32;
    }
    if let Ok(enabled) = settings.AnimationsEnabled() {
        preferences.reduce_motion = !enabled;
    }
    if let Ok(enabled) = settings.AdvancedEffectsEnabled() {
        // "Transparency effects" in the system settings.
        preferences.reduce_transparency = !enabled;
    }
    if let Ok(accessibility) = AccessibilitySettings::new()
        && let Ok(high_contrast) = accessibility.HighContrast()
    {
        preferences.high_contrast = high_contrast;
    }
    preferences.font_family = message_font();
    Ok(preferences.sanitized())
}

/// Keeps the change subscriptions alive; dropping it ends them.
pub(crate) struct Watcher {
    settings: UISettings,
    accessibility: Option<AccessibilitySettings>,
    tokens: Vec<(Kind, i64)>,
}

#[derive(Clone, Copy)]
enum Kind {
    Colors,
    TextScale,
    Animations,
    HighContrast,
}

pub(crate) fn watch(
    notify: impl Fn() + Send + Sync + Clone + 'static,
) -> Result<Watcher, PreferencesError> {
    let settings = UISettings::new().map_err(|e| error("UISettings", e))?;
    let mut tokens = Vec::new();
    let changed = notify.clone();
    let handler = TypedEventHandler::new(move |_, _| {
        changed();
        Ok(())
    });
    if let Ok(token) = settings.ColorValuesChanged(&handler) {
        tokens.push((Kind::Colors, token));
    }
    if let Ok(token) = settings.TextScaleFactorChanged(&handler) {
        tokens.push((Kind::TextScale, token));
    }
    let changed = notify.clone();
    let animations = TypedEventHandler::new(move |_, _| {
        changed();
        Ok(())
    });
    if let Ok(token) = settings.AnimationsEnabledChanged(&animations) {
        tokens.push((Kind::Animations, token));
    }
    let accessibility = AccessibilitySettings::new().ok();
    if let Some(accessibility) = &accessibility {
        let changed = notify;
        let contrast = TypedEventHandler::new(move |_, _| {
            changed();
            Ok(())
        });
        if let Ok(token) = accessibility.HighContrastChanged(&contrast) {
            tokens.push((Kind::HighContrast, token));
        }
    }
    Ok(Watcher {
        settings,
        accessibility,
        tokens,
    })
}

impl Drop for Watcher {
    fn drop(&mut self) {
        for (kind, token) in self.tokens.drain(..) {
            // Failing to unsubscribe while closing changes nothing for the application.
            let _ = match kind {
                Kind::Colors => self.settings.RemoveColorValuesChanged(token),
                Kind::TextScale => self.settings.RemoveTextScaleFactorChanged(token),
                Kind::Animations => self.settings.RemoveAnimationsEnabledChanged(token),
                Kind::HighContrast => match &self.accessibility {
                    Some(accessibility) => accessibility.RemoveHighContrastChanged(token),
                    None => Ok(()),
                },
            };
        }
    }
}
