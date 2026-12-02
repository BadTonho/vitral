//! Images.

use crate::{
    common::Common,
    look::{SharedSkin, Skin, shared, use_look},
};
use vitral_core::{Bitmap, Color, Corners, ImageFilter};
use vitral_reactive::untrack;
use vitral_view::{Element, Fit, IntoProp, Prop, Role, Semantics, View, bitmap};

/// What an image's skin draws.
pub struct ImageParts {
    /// The image, ready to be framed.
    pub picture: Element,
}

/// An image from pixels the application decoded: see [`Bitmap`]. Reading files and vector
/// images come with a later version.
///
/// Name it with [`Image::accessible_label`], saying what it shows, or mark it
/// [`Image::decorative`] when it carries no meaning.
///
/// ```
/// use vitral_core::Bitmap;
/// use vitral_widgets::image;
///
/// let swatch = Bitmap::from_rgba8(1, 1, vec![255, 128, 0, 255]).expect("one pixel");
/// let picture = image(swatch).accessible_label("Orange swatch");
/// ```
pub fn image(source: impl IntoProp<Bitmap>) -> Image {
    Image {
        source: source.into_prop(),
        fit: Fit::default(),
        density: 1.0,
        filter: ImageFilter::default(),
        tint: None,
        corners: None,
        decorative: false,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Image {
    source: Prop<Bitmap>,
    fit: Fit,
    density: f32,
    filter: ImageFilter,
    tint: Option<Prop<Color>>,
    corners: Option<Corners>,
    decorative: bool,
    skin: Option<SharedSkin<ImageParts>>,
    common: Common,
}

impl Image {
    /// How the image fills a size of another shape.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// How many image pixels make one logical pixel, such as 2 for an image made for
    /// screens of that scale.
    pub fn pixel_density(mut self, density: f32) -> Self {
        self.density = density;
        self
    }

    /// How the image is sampled when scaled (`Linear` or `Nearest`).
    pub fn filter(mut self, filter: ImageFilter) -> Self {
        self.filter = filter;
        self
    }

    /// Multiplies the image's colors by `color`.
    pub fn tint(mut self, color: impl IntoProp<Color>) -> Self {
        self.tint = Some(color.into_prop());
        self
    }

    pub fn corner_radius(mut self, corners: impl Into<Corners>) -> Self {
        self.corners = Some(corners.into());
        self
    }

    /// Hides the image from assistive technologies, because it only decorates.
    pub fn decorative(mut self) -> Self {
        self.decorative = true;
        self
    }

    pub fn skin(mut self, skin: impl Skin<ImageParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

/// A property given back as the value or the closure it was made from.
struct Source(Prop<Bitmap>);

impl IntoProp<Bitmap> for Source {
    fn into_prop(self) -> Prop<Bitmap> {
        self.0
    }
}

struct TintProp(Prop<Color>);

impl IntoProp<Color> for TintProp {
    fn into_prop(self) -> Prop<Color> {
        self.0
    }
}

impl View for Image {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let mut picture = bitmap(Source(self.source))
                .fit(self.fit)
                .pixel_density(self.density)
                .filter(self.filter);
            if let Some(tint) = self.tint {
                picture = picture.tint(TintProp(tint));
            }
            if let Some(corners) = self.corners {
                picture = picture.corner_radius(corners);
            }
            let picture = if self.decorative {
                picture.semantics_hidden()
            } else {
                let mut semantics = Semantics::new(Role::Image);
                if let Some(label) = common.labelled_by {
                    semantics = semantics.labelled_by(label);
                }
                picture.semantics(semantics)
            };
            // The name belongs to the picture; size and place to what the skin returns.
            let picture = common.apply_target(picture);
            let skin = self.skin.unwrap_or_else(|| use_look().image);
            let element = skin.build(ImageParts { picture });
            common.apply_root(element)
        })
    }
}
