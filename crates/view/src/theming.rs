//! The theme and system preferences of the interface being built.

use std::{fmt, rc::Rc};
use vitral_reactive::{Memo, Signal, memo, signal, use_context};
use vitral_theme::{SystemPreferences, Theme, Variant};

/// A reactive theme builder keyed by a stable identifier so choices can be compared for
/// equality in controls such as radio groups and selects.
#[derive(Clone)]
pub struct ThemeSource {
    id: &'static str,
    build: Rc<dyn Fn(&SystemPreferences) -> Theme>,
}

impl ThemeSource {
    /// Creates a named reactive theme source.
    pub fn new(id: &'static str, build: impl Fn(&SystemPreferences) -> Theme + 'static) -> Self {
        Self {
            id,
            build: Rc::new(build),
        }
    }

    /// Identifier of this theme source.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Resolves the theme for `preferences`.
    pub fn build(&self, preferences: &SystemPreferences) -> Theme {
        (self.build)(preferences)
    }
}

impl PartialEq for ThemeSource {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl fmt::Debug for ThemeSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ThemeSource").field(&self.id).finish()
    }
}

/// Which theme a window uses.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeChoice {
    /// Vitral's own theme in this variant, following the system preferences: light or dark,
    /// high contrast, accent color, font, text size and reduced motion.
    FollowSystem(Variant),
    /// A custom theme family (such as a system look) built reactively from the system
    /// preferences. Build it with [`ThemeChoice::follow_with`].
    Custom(ThemeSource),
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
    /// A theme family that follows the system preferences using `build`.
    pub fn follow_with(
        id: &'static str,
        build: impl Fn(&SystemPreferences) -> Theme + 'static,
    ) -> Self {
        ThemeChoice::Custom(ThemeSource::new(id, build))
    }

    /// Exactly `theme`, whatever the system preferences.
    pub fn fixed(theme: Theme) -> Self {
        ThemeChoice::Fixed(Box::new(theme))
    }

    /// The theme this choice gives with `preferences`.
    pub fn resolve(&self, preferences: &SystemPreferences) -> Theme {
        match self {
            ThemeChoice::FollowSystem(variant) => Theme::from_preferences(*variant, preferences),
            ThemeChoice::Custom(source) => source.build(preferences),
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

    #[test]
    fn custom_theme_choice_follows_preferences_and_compares_by_id() {
        let make = || {
            ThemeChoice::follow_with("example-system", |preferences| {
                Theme::vitral(Variant::Neutral, Mode::from_preferences(preferences))
                    .with_preferences(preferences)
            })
        };
        assert_eq!(make(), make());
        assert_ne!(
            make(),
            ThemeChoice::follow_with("other", |_| Theme::default())
        );

        let scope = Scope::new();
        scope.run(|| {
            provide_context(ThemeContext::new(make(), None));
            let theme = use_theme();
            assert_eq!(theme.get().mode, Mode::Light);
            let base_size = theme.get().typography.body.size;
            use_system_preferences().update(|p| {
                p.color_scheme = ColorScheme::Dark;
                p.text_scale = 1.5;
            });
            assert_eq!(theme.get().mode, Mode::Dark);
            assert!((theme.get().typography.body.size - base_size * 1.5).abs() < 1e-4);
            use_system_preferences().update(|p| p.high_contrast = true);
            assert_eq!(theme.get().mode, Mode::HighContrastDark);
        });
        scope.dispose();
    }
}
