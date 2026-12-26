//! Text that leads somewhere else. What does something where it is, is a button.
use crate::{
    El, Focusable, GenetCtx, GenetElement, OnClick, OptionalAction, PointerClick, clickable, el,
};
use meristem::ViewSequence;

/// A press or Enter follows it. Space is left to the page, as everywhere.
pub fn link<State, Action, OA, F>(
    label: impl Into<String>,
    follow: F,
) -> Focusable<OnClick<El<String, State, Action>, State, Action, F>>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
{
    link_with(label.into(), follow)
}

pub fn link_with<Seq, State, Action, OA, F>(
    child: Seq,
    follow: F,
) -> Focusable<OnClick<El<Seq, State, Action>, State, Action, F>>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, PointerClick) -> OA + 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    let link = el::<_, State, Action>("a", child)
        .attr("class", "link")
        .attr("role", "link");
    clickable(link, follow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NamedKey;
    use crate::test_page::Page;

    #[test]
    fn enter_follows_it_and_space_does_not() {
        let mut page = Page::new(0, |_: &u32| {
            Box::new(link("Help", |followed: &mut u32, _: PointerClick| {
                *followed += 1
            }))
        });
        let help = page.find("link", "Help");
        assert_eq!(page.runner.tab_stops(), [help]);
        page.focus(help);
        assert!(!page.press(NamedKey::Space), "it is left to the page");
        assert_eq!(*page.state(), 0);
        page.press(NamedKey::Enter);
        page.click(help);
        assert_eq!(*page.state(), 2);
    }
}
