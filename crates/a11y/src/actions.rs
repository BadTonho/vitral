//! Turning the requests of assistive technologies into semantic actions.

use accesskit::{Action, ActionData, ActionRequest};
use vitral_view::SemanticAction;

pub(crate) fn translate(request: &ActionRequest) -> Option<SemanticAction> {
    let text = || match &request.data {
        Some(ActionData::Value(value)) => Some(value.to_string()),
        _ => None,
    };
    Some(match request.action {
        Action::Click => SemanticAction::Click,
        Action::Focus => SemanticAction::Focus,
        Action::Blur => SemanticAction::Blur,
        Action::Increment => SemanticAction::Increment,
        Action::Decrement => SemanticAction::Decrement,
        Action::SetValue => match &request.data {
            Some(ActionData::NumericValue(value)) => SemanticAction::SetNumericValue(*value),
            _ => SemanticAction::SetValue(text()?),
        },
        Action::ReplaceSelectedText => SemanticAction::ReplaceSelectedText(text()?),
        Action::Expand => SemanticAction::Expand,
        Action::Collapse => SemanticAction::Collapse,
        Action::ScrollIntoView => SemanticAction::ScrollIntoView,
        _ => return None,
    })
}
