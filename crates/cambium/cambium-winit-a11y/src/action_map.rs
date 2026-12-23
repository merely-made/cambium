use accesskit::{Action, ActionData, ScrollHint};
use cambium_rootstock::{A11yAction, ScrollAlign};

pub(crate) fn action_of(action: Action, data: Option<ActionData>) -> Option<A11yAction> {
    Some(match (action, data) {
        (Action::Click, _) => A11yAction::Click,
        (Action::Focus, _) => A11yAction::Focus,
        (Action::Increment, _) => A11yAction::Increment,
        (Action::Decrement, _) => A11yAction::Decrement,
        (Action::Expand, _) => A11yAction::Expand,
        (Action::Collapse, _) => A11yAction::Collapse,
        (Action::ShowContextMenu, _) => A11yAction::ShowContextMenu,
        (Action::SetValue, Some(ActionData::NumericValue(value))) if value.is_finite() => {
            A11yAction::SetValue(value)
        },
        (Action::SetValue, Some(ActionData::Value(text))) => A11yAction::SetText(text.into()),
        (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => {
            A11yAction::ReplaceSelectedText(text.into())
        },
        (Action::ScrollIntoView, hint) => A11yAction::ScrollIntoView(align_of(hint)),
        _ => return None,
    })
}

fn align_of(hint: Option<ActionData>) -> ScrollAlign {
    match hint {
        Some(ActionData::ScrollHint(ScrollHint::TopLeft | ScrollHint::TopEdge)) => {
            ScrollAlign::Start
        },
        Some(ActionData::ScrollHint(ScrollHint::BottomRight | ScrollHint::BottomEdge)) => {
            ScrollAlign::End
        },
        _ => ScrollAlign::Nearest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_routed_action_keeps_its_data() {
        let text = || Some(ActionData::Value("caf\u{e9}".into()));
        let hint = |hint| Some(ActionData::ScrollHint(hint));
        let scroll = |data| action_of(Action::ScrollIntoView, data);
        for (action, data, want) in [
            (Action::Click, None, A11yAction::Click),
            (Action::Focus, None, A11yAction::Focus),
            (Action::Increment, None, A11yAction::Increment),
            (Action::Decrement, None, A11yAction::Decrement),
            (Action::Expand, None, A11yAction::Expand),
            (Action::Collapse, None, A11yAction::Collapse),
            (Action::ShowContextMenu, None, A11yAction::ShowContextMenu),
            (
                Action::SetValue,
                Some(ActionData::NumericValue(2.5)),
                A11yAction::SetValue(2.5),
            ),
            (
                Action::SetValue,
                text(),
                A11yAction::SetText("caf\u{e9}".into()),
            ),
            (
                Action::ReplaceSelectedText,
                text(),
                A11yAction::ReplaceSelectedText("caf\u{e9}".into()),
            ),
        ] {
            assert_eq!(action_of(action, data), Some(want), "{action:?}");
        }
        for (data, align) in [
            (None, ScrollAlign::Nearest),
            (hint(ScrollHint::TopEdge), ScrollAlign::Start),
            (hint(ScrollHint::TopLeft), ScrollAlign::Start),
            (hint(ScrollHint::BottomEdge), ScrollAlign::End),
            (hint(ScrollHint::BottomRight), ScrollAlign::End),
            (hint(ScrollHint::LeftEdge), ScrollAlign::Nearest),
        ] {
            assert_eq!(scroll(data), Some(A11yAction::ScrollIntoView(align)));
        }
    }

    #[test]
    fn missing_or_unusable_data_maps_to_nothing() {
        for (action, data) in [
            (Action::SetValue, None),
            (Action::SetValue, Some(ActionData::NumericValue(f64::NAN))),
            (
                Action::SetValue,
                Some(ActionData::NumericValue(f64::INFINITY)),
            ),
            (Action::ReplaceSelectedText, None),
            (
                Action::ReplaceSelectedText,
                Some(ActionData::NumericValue(1.0)),
            ),
            (Action::CustomAction, Some(ActionData::CustomAction(3))),
        ] {
            assert_eq!(action_of(action, data.clone()), None, "{action:?} {data:?}");
        }
    }
}
