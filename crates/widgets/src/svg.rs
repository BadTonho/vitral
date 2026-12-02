//! SVG vector images.

use crate::{
    common::Common,
    image::ImageParts,
    look::{SharedSkin, Skin, shared, use_look},
};
use vitral_core::{Color, Corners};
use vitral_reactive::untrack;
use vitral_view::{Element, Fit, IntoProp, Prop, Role, Semantics, Svg, View, svg as svg_element};

/// An SVG vector image rasterized at the window's physical display scale.
///
/// Name it with [`SvgImage::accessible_label`], saying what it shows, or mark it
/// [`SvgImage::decorative`] when it carries no meaning.
pub fn svg_image(source: impl IntoProp<Svg>) -> SvgImage {
    SvgImage {
        source: source.into_prop(),
        fit: Fit::default(),
        tint: None,
        corners: None,
        decorative: false,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct SvgImage {
    source: Prop<Svg>,
    fit: Fit,
    tint: Option<Prop<Color>>,
    corners: Option<Corners>,
    decorative: bool,
    skin: Option<SharedSkin<ImageParts>>,
    common: Common,
}

impl SvgImage {
    /// How the SVG fills a size of another shape.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// Multiplies the SVG's colors by `color` (useful for themed monochrome icons).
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

struct SvgSource(Prop<Svg>);

impl IntoProp<Svg> for SvgSource {
    fn into_prop(self) -> Prop<Svg> {
        self.0
    }
}

struct TintProp(Prop<Color>);

impl IntoProp<Color> for TintProp {
    fn into_prop(self) -> Prop<Color> {
        self.0
    }
}

impl View for SvgImage {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let mut picture = svg_element(SvgSource(self.source)).fit(self.fit);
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
            let picture = common.apply_target(picture);
            let skin = self.skin.unwrap_or_else(|| use_look().image);
            let element = skin.build(ImageParts { picture });
            common.apply_root(element)
        })
    }
}
