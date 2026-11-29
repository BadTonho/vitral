//! The style of text: a base, such as one from the theme's typography, and the fields set
//! over it. Keeping them apart lets each be reactive on its own, in any order.

use super::Element;
use crate::prop::{IntoProp, Prop};
use std::mem::discriminant;
use vitral_text::{FontFamily, TextStyle};

/// One field set over the base text style.
#[derive(Clone, Debug)]
pub(crate) enum TextOverride {
    Size(f32),
    Weight(u16),
    Italic(bool),
    Family(FontFamily),
    LineHeight(f32),
}

#[derive(Clone, Default)]
pub(crate) struct TextStyleParts {
    /// `None` takes the style of the element around this one.
    pub base: Option<TextStyle>,
    overrides: Vec<TextOverride>,
}

impl TextStyleParts {
    /// Sets a field, replacing an earlier value of the same one.
    pub fn set(&mut self, value: TextOverride) {
        self.remove(discriminant(&value));
        self.overrides.push(value);
    }

    fn remove(&mut self, field: std::mem::Discriminant<TextOverride>) {
        self.overrides
            .retain(|existing| discriminant(existing) != field);
    }

    /// The style, where `inherited` is the one of the element around this one.
    pub fn resolve(&self, inherited: &TextStyle) -> TextStyle {
        let mut style = self.base.clone().unwrap_or_else(|| inherited.clone());
        for value in &self.overrides {
            match value {
                TextOverride::Size(size) => style.size = *size,
                TextOverride::Weight(weight) => style.weight = *weight,
                TextOverride::Italic(italic) => style.italic = *italic,
                TextOverride::Family(family) => style.family = family.clone(),
                TextOverride::LineHeight(line_height) => style.line_height = *line_height,
            }
        }
        style
    }
}

impl Element {
    fn text_override<T: Default + 'static>(
        mut self,
        prop: Prop<T>,
        wrap: fn(T) -> TextOverride,
    ) -> Self {
        // The value of the default only tells which field this is.
        let field = discriminant(&wrap(T::default()));
        self.text_bindings.retain(|(bound, _)| *bound != field);
        match prop {
            Prop::Static(value) => self.text.set(wrap(value)),
            Prop::Dynamic(compute) => {
                self.text.remove(field);
                self.text_bindings
                    .push((field, Prop::Dynamic(Box::new(move || wrap(compute())))));
            }
        }
        self
    }

    /// The font size of a text element, in logical pixels.
    pub fn font_size(self, size: impl IntoProp<f32>) -> Self {
        self.text_override(size.into_prop(), TextOverride::Size)
    }

    /// From 100 (thin) to 900 (black); 400 is regular and 700 bold.
    pub fn weight(self, weight: impl IntoProp<u16>) -> Self {
        self.text_override(weight.into_prop(), TextOverride::Weight)
    }

    pub fn bold(self) -> Self {
        self.weight(700)
    }

    pub fn italic(self) -> Self {
        self.text_override(Prop::Static(true), TextOverride::Italic)
    }

    pub fn family(self, family: FontFamily) -> Self {
        self.text_override(Prop::Static(family), TextOverride::Family)
    }

    /// Distance between lines of a text element, as a multiple of the font size.
    pub fn line_height(self, line_height: impl IntoProp<f32>) -> Self {
        self.text_override(line_height.into_prop(), TextOverride::LineHeight)
    }

    /// Replaces the whole text style, for example with one from the theme's typography.
    /// Fields set after this, such as [`Element::weight`], apply over it.
    ///
    /// A container passes its text style, and the fields set on it, to the text inside it;
    /// each element's own settings apply over what it receives.
    pub fn text_style(mut self, style: impl IntoProp<TextStyle>) -> Self {
        self.text = TextStyleParts::default();
        self.text_bindings.clear();
        self.text_base = None;
        match style.into_prop() {
            Prop::Static(style) => self.text.base = Some(style),
            dynamic => self.text_base = Some(dynamic),
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_apply_over_the_base_and_the_last_value_wins() {
        let mut parts = TextStyleParts::default();
        parts.set(TextOverride::Size(20.0));
        parts.set(TextOverride::Weight(700));
        parts.set(TextOverride::Size(24.0));
        let inherited = TextStyle {
            size: 10.0,
            italic: true,
            ..TextStyle::default()
        };
        let style = parts.resolve(&inherited);
        assert_eq!(style.size, 24.0);
        assert_eq!(style.weight, 700);
        assert!(style.italic);
        parts.base = Some(TextStyle::default());
        assert!(!parts.resolve(&inherited).italic);
    }
}
