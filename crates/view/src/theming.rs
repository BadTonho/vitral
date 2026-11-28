//! The theme and system preferences of the interface being built.

use vitral_reactive::{Memo, Signal, memo, signal, use_context};
use vitral_theme::{SystemPreferences, Theme, Variant};

/// Which theme a window uses.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeChoice {
    /// Vitral's own theme in this variant, following the system preferences: light or dark,
    /// high contrast, accent color, font, text size and reduced motion.
    FollowSystem(Variant),
    /// Exactly this theme, whatever the system preferences. Build it with
    /// [`ThemeChoice::fixed`].
    Fixed(Box<Theme>),
}

impl Default for ThemeChoice {
    fn default() -> Self {
        ThemeChoice::FollowSystem(Variant::Balanced)
    }
}

impl ThemeChoice {
    /// Exactly `theme`, whatever the system preferences.
    pub fn fixed(theme: Theme) -> Self {
        ThemeChoice::Fixed(Box::new(theme))
    }

    /// The theme this choice gives with `preferences`.
    pub fn resolve(&self, preferences: &SystemPreferences) -> Theme {
        match self {
            ThemeChoice::FollowSystem(variant) => Theme::from_preferences(*variant, preferences),
            ThemeChoice::Fixed(theme) => (**theme).clone(),
        }
    }
}

/// The theme state the tree provides to everything built inside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ThemeContext {
    pub choice: Signal<ThemeChoice>,
    pub preferences: Signal<SystemPreferences>,
    pub theme: Memo<Theme>,
}

impl ThemeContext {
    /// Creates the signals in the running scope.
    pub fn new(choice: ThemeChoice, preferences: Option<Signal<SystemPreferences>>) -> Self {
        let choice = signal(choice);
        let preferences = preferences.unwrap_or_else(|| signal(SystemPreferences::default()));
        let theme = memo(move || {
            preferences.with(|preferences| choice.with(|choice| choice.resolve(preferences)))
        });
        Self {
            choice,
            preferences,
            theme,
        }
    }
}

fn context() -> ThemeContext {
    use_context::<ThemeContext>().unwrap_or_else(|| ThemeContext::new(ThemeChoice::default(), None))
}

/// The theme of the window being built. Reactive: read it in closure properties and they
/// update when the theme changes, for example when the system switches to dark mode.
///
/// Outside a window, Vitral's default theme.
pub fn use_theme() -> Memo<Theme> {
    context().theme
}

/// The theme choice of the window being built. Setting it switches theme, variant or mode at
/// run time; everything that reads the theme updates.
pub fn use_theme_choice() -> Signal<ThemeChoice> {
    context().choice
}

/// The system preferences, kept up to date by the platform layer.
pub fn use_system_preferences() -> Signal<SystemPreferences> {
    context().preferences
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_reactive::{Scope, provide_context};
    use vitral_theme::{ColorScheme, Mode};

    #[test]
    fn the_theme_follows_the_choice_and_the_preferences() {
        let scope = Scope::new();
        scope.run(|| {
            provide_context(ThemeContext::new(ThemeChoice::default(), None));
            let theme = use_theme();
            assert_eq!(theme.get().mode, Mode::Light);
            use_system_preferences().update(|p| p.color_scheme = ColorScheme::Dark);
            assert_eq!(theme.get().mode, Mode::Dark);
            use_theme_choice().set(ThemeChoice::fixed(Theme::vitral(
                Variant::Neutral,
                Mode::HighContrastLight,
            )));
            assert_eq!(theme.get().mode, Mode::HighContrastLight);
            assert_eq!(theme.get().variant, Variant::Neutral);
        });
        scope.dispose();
    }
}
