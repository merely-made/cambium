use crate::{El, Focusable, OnClick, PointerClick, clickable, el};

fn flip(checked: &mut bool, _: PointerClick) {
    *checked = !*checked;
}

pub type CheckElement<State, Action> = El<El<(), State, Action>, State, Action>;

pub type Checkbox =
    Focusable<OnClick<CheckElement<bool, ()>, bool, (), fn(&mut bool, PointerClick)>>;

fn check_element<State: 'static, Action: 'static>(
    kind: &'static str,
    checked: bool,
    disabled: bool,
) -> CheckElement<State, Action> {
    let toggle = kind == "toggle";
    let class = match (toggle, checked, disabled) {
        (false, false, false) => "checkbox",
        (false, true, false) => "checkbox checked",
        (false, false, true) => "checkbox disabled",
        (false, true, true) => "checkbox checked disabled",
        (true, false, false) => "toggle",
        (true, true, false) => "toggle checked",
        (true, false, true) => "toggle disabled",
        (true, true, true) => "toggle checked disabled",
    };
    let element = el::<_, State, Action>(
        "span",
        el::<_, State, Action>("span", ()).attr("class", "control-mark"),
    )
    .attr("role", if toggle { "switch" } else { "checkbox" })
    .attr("aria-label", if toggle { "Toggle" } else { "Checkbox" })
    .attr("aria-checked", if checked { "true" } else { "false" })
    .attr("class", class);
    if disabled {
        element.attr("aria-disabled", "true")
    } else {
        element
    }
}

fn build_check(kind: &'static str, checked: bool) -> Checkbox {
    let handler: fn(&mut bool, PointerClick) = flip;
    clickable(check_element(kind, checked, false), handler)
}

pub fn checkbox(checked: bool) -> Checkbox {
    build_check("checkbox", checked)
}

pub fn checkbox_typed(checked: bool) -> Checkbox {
    build_check("checkbox", checked)
}

pub fn checkbox_disabled<State: 'static, Action: 'static>(
    checked: bool,
) -> CheckElement<State, Action> {
    check_element("checkbox", checked, true)
}

pub fn toggle(checked: bool) -> Checkbox {
    build_check("toggle", checked)
}
