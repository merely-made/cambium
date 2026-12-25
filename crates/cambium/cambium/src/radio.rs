use std::rc::Rc;

use crate::pod::GenetElement;
use crate::runner::ItemFocus;
use crate::{
    GenetCtx, Key, ListAxis, ListNavigation, NamedKey, View, el, on_click, on_key, request_focus,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioGroup {
    pub selected: usize,
    pub label: String,
    /// The option that gets the focus when the app asks for it. Keys move it by themselves.
    pub focus_request: Option<usize>,
}

impl RadioGroup {
    pub fn new(selected: usize) -> Self {
        Self {
            selected,
            label: "Options".into(),
            focus_request: None,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioOption {
    pub label: String,
    pub disabled: bool,
    pub attrs: Vec<(String, String)>,
}

impl RadioOption {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
            attrs: Vec::new(),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attrs.push((name.into(), value.into()));
        self
    }
}

pub fn radio_group<OptionLabel>(
    state: &RadioGroup,
    options: &[OptionLabel],
) -> impl View<RadioGroup, (), GenetCtx, Element = GenetElement> + use<OptionLabel>
where
    OptionLabel: AsRef<str>,
{
    let options: Vec<RadioOption> = options
        .iter()
        .map(|label| RadioOption::new(label.as_ref()))
        .collect();
    radio_options(state, &options)
}

pub fn radio_options(
    state: &RadioGroup,
    options: &[RadioOption],
) -> impl View<RadioGroup, (), GenetCtx, Element = GenetElement> + use<> {
    let usable: Rc<[bool]> = options.iter().map(|option| !option.disabled).collect();
    let stop = match usable.get(state.selected) {
        Some(true) => Some(state.selected),
        _ => usable.iter().position(|usable| *usable),
    };
    let navigation = ListNavigation::new(options.len())
        .wrapping()
        .with_axis(ListAxis::Both);
    let items: Vec<_> = options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let selected = index == state.selected;
            let disabled = option.disabled;
            let mut row = el::<_, RadioGroup, ()>(
                "div",
                (
                    el::<_, RadioGroup, ()>("span", ()).attr("class", "radio-indicator"),
                    el::<_, RadioGroup, ()>("span", option.label.clone())
                        .attr("class", "radio-label"),
                ),
            )
            .attr("role", "radio")
            .attr("aria-label", option.label.clone())
            .attr("aria-checked", if selected { "true" } else { "false" })
            .attr("aria-disabled", if disabled { "true" } else { "false" })
            .attr("tabindex", if stop == Some(index) { "0" } else { "-1" })
            .attr(
                "class",
                match (selected, disabled) {
                    (true, false) => "radio selected",
                    (false, false) => "radio",
                    (true, true) => "radio selected disabled",
                    (false, true) => "radio disabled",
                },
            );
            for (name, value) in &option.attrs {
                row = row.attr(name.clone(), value.clone());
            }
            let item = on_click(row, move |s: &mut RadioGroup, _| {
                if !disabled {
                    s.selected = index;
                    s.focus_request = None;
                }
            });
            let usable = usable.clone();
            let keyboard = on_key(item, move |state: &mut RadioGroup, event| {
                let next = if matches!(event.key, Key::Named(NamedKey::Space)) {
                    (!disabled && !event.is_shortcut()).then_some(index)
                } else {
                    navigation.go(&event, Some(index), |index| usable[index])
                };
                let Some(next) = next.filter(|next| usable[*next]) else {
                    return;
                };
                state.selected = next;
                state.focus_request = None;
                event
                    .prop
                    .request_item_focus(ItemFocus::Selected("radio", next));
                event.prevent_default();
            })
            .focusable(!disabled);
            request_focus(keyboard, state.focus_request == Some(index) && !disabled)
        })
        .collect();
    el::<_, RadioGroup, ()>("div", items)
        .attr("role", "radiogroup")
        .attr("aria-label", state.label.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_holds_selection() {
        assert_eq!(RadioGroup::new(2).selected, 2);
        assert_eq!(RadioGroup::default().selected, 0);
        assert_eq!(RadioGroup::default().label, "Options");
        assert_eq!(RadioGroup::default().focus_request, None);
    }

    #[test]
    fn accepts_owned_option_labels() {
        let options = ["Left".to_owned(), "Right".to_owned()];
        let _view = radio_group(&RadioGroup::default(), &options);
    }
}
