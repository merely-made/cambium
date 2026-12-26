use crate::{AnyView, BESIDE_MODAL_ATTRIBUTE, GenetCtx, GenetElement, el};

pub type TitleBarSlot<State> = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;

pub const TITLE_BAR_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/title_bar.css"));

pub fn title_bar<State: 'static>(
    ornament: TitleBarSlot<State>,
    title: TitleBarSlot<State>,
    actions: TitleBarSlot<State>,
    captions: TitleBarSlot<State>,
) -> TitleBarSlot<State> {
    Box::new(
        el(
            "header",
            (
                el("div", ornament).attr("class", "title-bar-ornament"),
                el("div", title).attr("class", "title-bar-title"),
                el("div", actions).attr("class", "title-bar-actions"),
                // A window with an open dialog can still be put away or closed.
                el("div", captions)
                    .attr("class", "title-bar-captions")
                    .attr(BESIDE_MODAL_ATTRIBUTE, "any"),
            ),
        )
        .attr("class", "cambium-title-bar"),
    )
}

pub fn icon_button<State, Action, OA, F>(
    mark: &'static str,
    label: impl Into<String>,
    handler: F,
) -> crate::Focusable<
    crate::OnClick<crate::El<crate::ShellSlot<State, Action>, State, Action>, State, Action, F>,
>
where
    State: 'static,
    Action: 'static,
    OA: crate::OptionalAction<Action>,
    F: Fn(&mut State, crate::PointerClick) -> OA + 'static,
{
    let label = label.into();
    let face: crate::ShellSlot<State, Action> = Box::new(
        el(
            "span",
            (
                el("span", mark)
                    .attr("aria-hidden", "true")
                    .attr("class", "title-command-mark"),
                el("span", label.clone())
                    .attr("aria-hidden", "true")
                    .attr("class", "title-command-hint"),
            ),
        )
        .attr("class", "title-command-face"),
    );
    crate::button_with(face, handler)
        .attr("data-icon-button", "true")
        .attr(crate::TIP_ATTRIBUTE, "")
        .attr("aria-label", label.clone())
        .attr("title", label)
}
