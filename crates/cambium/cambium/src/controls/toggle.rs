//! Check boxes and switches.
use crate::{
    El, Focusable, GenetCtx, GenetElement, OnClick, OptionalAction, PointerClick, View, clickable,
    el, part, with_ids,
};

/// Whether a box is ticked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Checked {
    #[default]
    Off,
    On,
    /// For a box that stands for several others, of which only some are ticked.
    Mixed,
}

impl Checked {
    /// What a box shows that stands for these others.
    pub fn of(others: impl IntoIterator<Item = bool>) -> Self {
        let mut others = others.into_iter();
        let Some(first) = others.next() else {
            return Self::Off;
        };
        match others.all(|other| other == first) {
            true => first.into(),
            false => Self::Mixed,
        }
    }

    /// Whether a press leaves the box ticked. It does with a mixed one, as on a web page.
    pub fn pressed(self) -> bool {
        self != Self::On
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Off => "false",
            Self::On => "true",
            Self::Mixed => "mixed",
        }
    }
}

impl From<bool> for Checked {
    fn from(on: bool) -> Self {
        match on {
            true => Self::On,
            false => Self::Off,
        }
    }
}

pub type CheckElement<State, Action> = El<Drawn<State, Action>, State, Action>;

/// The frame of a check box or a switch, smaller than what takes the press, and its mark.
type Drawn<State, Action> = El<El<(), State, Action>, State, Action>;

/// A check box or a switch. `F` answers a press.
pub type CheckControl<State, Action, F> =
    Focusable<OnClick<CheckElement<State, Action>, State, Action, F>>;

/// One over a plain `bool`, which a press turns over.
pub type Checkbox = CheckControl<bool, (), fn(&mut bool, PointerClick)>;

fn check_element<State: 'static, Action: 'static>(
    role: &'static str,
    label: String,
    checked: Checked,
) -> CheckElement<State, Action> {
    let class = match (role, checked) {
        ("switch", Checked::On) => "toggle checked",
        ("switch", _) => "toggle",
        (_, Checked::Off) => "checkbox",
        (_, Checked::On) => "checkbox checked",
        (_, Checked::Mixed) => "checkbox mixed",
    };
    let mark = el::<_, State, Action>("span", ()).attr("class", "control-mark");
    let frame = el::<_, State, Action>("span", mark).attr("class", "control-frame");
    el::<_, State, Action>("span", frame)
        .attr("role", role)
        .attr("aria-label", label)
        .attr("aria-checked", checked.as_str())
        .attr("class", class)
}

fn flip(on: &mut bool, _: PointerClick) {
    *on = !*on;
}

/// A check box. Its label is what a screen reader calls it, and [`CheckControl::with_text`] also
/// shows it.
pub fn checkbox(label: impl Into<String>, on: bool) -> Checkbox {
    clickable(check_element("checkbox", label.into(), on.into()), flip)
}

/// A check box over any state, which can be mixed. The handler hears whether it is to be ticked.
pub fn checkbox_with<State, Action, OA, F>(
    label: impl Into<String>,
    checked: impl Into<Checked>,
    handler: F,
) -> CheckControl<State, Action, impl Fn(&mut State, PointerClick) -> OA + 'static>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, bool) -> OA + 'static,
{
    let checked = checked.into();
    clickable(
        check_element("checkbox", label.into(), checked),
        move |state: &mut State, _| handler(state, checked.pressed()),
    )
}

/// A switch: what it turns on works at once. Its label stays the same whether it is on or off.
pub fn toggle(label: impl Into<String>, on: bool) -> Checkbox {
    clickable(check_element("switch", label.into(), on.into()), flip)
}

/// A switch over any state. The handler hears whether it is to be on.
pub fn toggle_with<State, Action, OA, F>(
    label: impl Into<String>,
    on: bool,
    handler: F,
) -> CheckControl<State, Action, impl Fn(&mut State, PointerClick) -> OA + 'static>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, bool) -> OA + 'static,
{
    clickable(
        check_element("switch", label.into(), on.into()),
        move |state: &mut State, _| handler(state, !on),
    )
}

impl<State, Action, OA, F> CheckControl<State, Action, F>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    /// The control with its label beside it as text. A press on the text is one on the control.
    pub fn with_text(
        self,
    ) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, OA, F>
    {
        let element = self.inner().inner();
        let label = element.text_of("aria-label").unwrap_or_default().to_owned();
        let class = match element.text_of("aria-disabled") {
            Some("true") => "check-label disabled",
            _ => "check-label",
        };
        let text = el::<_, State, Action>("span", label)
            .attr("class", "check-text")
            .attr("id", part("text"));
        let control = self.attr("aria-labelledby", part("text"));
        with_ids(el::<_, State, Action>("label", (control, text)).attr("class", class))
    }
}
