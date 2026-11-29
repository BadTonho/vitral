//! Progress bars.

use crate::{
    common::Common,
    look::{SharedSkin, Skin, shared, use_look},
    range::Range,
};
use std::{ops::RangeInclusive, rc::Rc};
use vitral_reactive::{Memo, memo, untrack};
use vitral_view::{Element, NumericValue, Role, Semantics, View};

/// What a progress bar's skin draws.
pub struct ProgressParts {
    /// How much is done, from 0 to 1, or `None` while that is unknown.
    pub fraction: Memo<Option<f32>>,
}

/// How far a task has come: `value` returns the amount done, from 0 to 1 unless
/// [`ProgressBar::range`] says otherwise, or `None` while that is unknown. Name it with
/// [`ProgressBar::accessible_label`] or [`ProgressBar::labelled_by`].
///
/// An unknown amount is shown as an even pattern along the whole bar, which cannot be taken
/// for a part done. It does not move yet; animation comes with a later version.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::progress_bar;
///
/// let downloaded = signal(Some(0.25));
/// let bar = progress_bar(move || downloaded.get()).accessible_label("Download");
/// ```
pub fn progress_bar(value: impl Fn() -> Option<f64> + 'static) -> ProgressBar {
    ProgressBar {
        value: Rc::new(value),
        min: 0.0,
        max: 1.0,
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct ProgressBar {
    value: Rc<dyn Fn() -> Option<f64>>,
    min: f64,
    max: f64,
    skin: Option<SharedSkin<ProgressParts>>,
    common: Common,
}

impl ProgressBar {
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.min = *range.start();
        self.max = *range.end();
        self
    }

    pub fn skin(mut self, skin: impl Skin<ProgressParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

impl View for ProgressBar {
    fn into_element(self) -> Element {
        untrack(move || {
            let range = Range::new(self.min, self.max, None);
            let value = self.value;
            let fraction = {
                let value = value.clone();
                memo(move || {
                    value()
                        .filter(|value| !value.is_nan())
                        .map(|value| range.fraction(value) as f32)
                })
            };
            let skin = self.skin.unwrap_or_else(|| use_look().progress_bar);
            let element = skin.build(ProgressParts { fraction });
            let mut semantics =
                Semantics::new(Role::ProgressIndicator).numeric(move || NumericValue {
                    value: value()
                        .filter(|value| !value.is_nan())
                        .map(|value| range.clamp(value)),
                    min: Some(range.min),
                    max: Some(range.max),
                    step: None,
                });
            if let Some(label) = self.common.labelled_by {
                semantics = semantics.labelled_by(label);
            }
            self.common.apply(element.semantics(semantics))
        })
    }
}
