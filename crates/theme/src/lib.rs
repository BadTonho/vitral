//! Themes for the Vitral UI framework: the tokens every theme is built from, Vitral's own
//! theme in its variants and modes, and the system preferences themes follow.
//!
//! A [`Theme`] groups tokens by kind: colors by role, shape, spacing, typography by text
//! role, elevation, the material of each layer and motion. Components read tokens, never
//! fixed values, so switching theme, variant or mode changes how everything looks without
//! changing how anything behaves.
//!
//! ```
//! use vitral_theme::{ColorScheme, Mode, SystemPreferences, Theme, Variant};
//!
//! let preferences = SystemPreferences {
//!     color_scheme: ColorScheme::Dark,
//!     reduce_motion: true,
//!     ..SystemPreferences::default()
//! };
//! let theme = Theme::from_preferences(Variant::Balanced, &preferences);
//! assert_eq!(theme.mode, Mode::Dark);
//! assert!(theme.motion.normal.is_zero());
//! ```

mod contrast;
mod preferences;
mod state;
mod theme;
mod tokens;

pub use contrast::{composite, contrast_ratio, luminance, readable_on, with_contrast};
pub use preferences::{ColorScheme, SystemPreferences};
pub use state::{InteractionState, StateStyle};
pub use theme::{Mode, Theme, Variant, contrast_problems};
pub use tokens::{
    ColorRoles, Easing, Elevation, Layer, Material, Materials, Motion, Radii, Shape, Spacing,
    TextRole, Typography,
};
