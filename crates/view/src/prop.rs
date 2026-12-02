//! Properties that are either fixed values or closures re-evaluated when signals change.

use crate::event::CursorIcon;
use vitral_animation::Transition;
use vitral_core::{Bitmap, Border, Color, Corners, Edges, Outline, Point, Shadow};
use vitral_layout::{Inset, Length};
use vitral_text::TextStyle;
use vitral_theme::Material;

/// A property value: fixed, or computed by a closure that runs again when the signals it
/// reads change.
pub enum Prop<T> {
    Static(T),
    Dynamic(Box<dyn Fn() -> T>),
}

/// Accepted wherever a property can be fixed or reactive: pass a value, or a closure
/// returning one.
///
/// ```
/// # use vitral_core::Color;
/// # use vitral_reactive::signal;
/// # use vitral_view::container;
/// let active = signal(false);
/// let fixed = container(()).background(Color::WHITE);
/// let reactive = container(()).background(move || {
///     if active.get() { Color::BLACK } else { Color::WHITE }
/// });
/// ```
pub trait IntoProp<T> {
    fn into_prop(self) -> Prop<T>;
}

// `Fn` is a fundamental trait, so the compiler knows these value types are not closures and
// the impls below do not overlap with this one.
impl<T, F> IntoProp<T> for F
where
    F: Fn() -> T + 'static,
{
    fn into_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(self))
    }
}

macro_rules! static_prop {
    ($($value:ty => $target:ty),* $(,)?) => {
        $(
            impl IntoProp<$target> for $value {
                fn into_prop(self) -> Prop<$target> {
                    Prop::Static(self.into())
                }
            }
        )*
    };
}

static_prop! {
    Color => Color,
    Border => Border,
    Corners => Corners,
    f32 => Corners,
    Shadow => Option<Shadow>,
    Option<Shadow> => Option<Shadow>,
    bool => bool,
    f32 => f32,
    u16 => u16,
    f32 => Length,
    Length => Length,
    f32 => Edges,
    Edges => Edges,
    Inset => Inset,
    TextStyle => TextStyle,
    CursorIcon => CursorIcon,
    [Point; 3] => [Point; 3],
    Bitmap => Bitmap,
    Outline => Option<Outline>,
    Option<Outline> => Option<Outline>,
    Point => Point,
    Material => Material,
    Transition => Option<Transition>,
    Option<Transition> => Option<Transition>,
}

#[cfg(feature = "svg")]
static_prop! {
    vitral_render::Svg => vitral_render::Svg,
}

/// Accepted as text content: a string, or a closure returning one that runs again when the
/// signals it reads change.
pub trait IntoText {
    fn into_text(self) -> Prop<String>;
}

impl IntoText for &str {
    fn into_text(self) -> Prop<String> {
        Prop::Static(self.to_owned())
    }
}

impl IntoText for String {
    fn into_text(self) -> Prop<String> {
        Prop::Static(self)
    }
}

impl<F, S> IntoText for F
where
    F: Fn() -> S + 'static,
    S: Into<String>,
{
    fn into_text(self) -> Prop<String> {
        Prop::Dynamic(Box::new(move || self().into()))
    }
}
