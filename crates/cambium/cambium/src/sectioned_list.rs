use crate::pod::GenetElement;
use crate::{GenetCtx, OptionalAction, PointerClick, View, clickable, el};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListRowKind {
    Plain,
    Muted,
    Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    pub text: String,
    pub kind: ListRowKind,
}

impl ListRow {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ListRowKind::Plain,
        }
    }

    pub fn muted(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ListRowKind::Muted,
        }
    }

    pub fn action(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ListRowKind::Action,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListSection {
    pub title: String,
    pub rows: Vec<ListRow>,
}

impl ListSection {
    pub fn new(title: impl Into<String>, rows: Vec<ListRow>) -> Self {
        Self {
            title: title.into(),
            rows,
        }
    }
}

pub fn sectioned_list<State, Action, OA, OnRow>(
    sections: &[ListSection],
    on_row: OnRow,
) -> impl View<State, Action, GenetCtx, Element = GenetElement> + use<State, Action, OA, OnRow>
where
    State: 'static,
    Action: 'static,
    OA: OptionalAction<Action> + 'static,
    OnRow: Fn(&mut State, usize, usize) -> OA + Clone + 'static,
{
    let mut children: Vec<Box<dyn crate::AnyView<State, Action, GenetCtx, GenetElement>>> =
        Vec::new();
    for (si, section) in sections.iter().enumerate() {
        children.push(Box::new(
            el::<_, State, Action>("div", section.title.clone())
                .attr("class", "list-section-title")
                .attr("role", "heading")
                .attr("aria-level", "2"),
        ));
        for (ri, row) in section.rows.iter().enumerate() {
            let class = match row.kind {
                ListRowKind::Plain => "list-row",
                ListRowKind::Muted => "list-row muted",
                ListRowKind::Action => "list-row action",
            };
            if row.kind == ListRowKind::Muted {
                children.push(Box::new(
                    el::<_, State, Action>("div", row.text.clone()).attr("class", class),
                ));
                continue;
            }
            let on_row = on_row.clone();
            children.push(Box::new(clickable(
                el::<_, State, Action>("div", row.text.clone())
                    .attr("class", class)
                    .attr("role", "button")
                    .attr("tabindex", "0"),
                move |state: &mut State, _click: PointerClick| on_row(state, si, ri),
            )));
        }
    }
    el::<_, State, Action>("div", children).attr("class", "list")
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::{LayoutDom, LocalName, Namespace};

    use super::*;
    use crate::{
        Action, AnyView, DomHandle, GenetAppRunner, Key, KeyEvent, NamedKey, PointerClick,
    };

    #[derive(Default)]
    struct S {
        hits: Vec<(usize, usize)>,
    }

    type V = Box<dyn AnyView<S, (), GenetCtx, GenetElement>>;

    fn view(_s: &S) -> V {
        Box::new(sectioned_list(
            &[
                ListSection::new(
                    "Recent",
                    vec![ListRow::plain("alpha"), ListRow::muted("none yet")],
                ),
                ListSection::new("Removed", vec![ListRow::action("Recover beta")]),
            ],
            |s: &mut S, si, ri| s.hits.push((si, ri)),
        ))
    }

    #[test]
    fn rows_render_with_their_classes_and_only_activatable_rows_click() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), view as fn(&S) -> V, S::default());
        let (plain, muted, action) = {
            let d = dom.borrow();
            let ns = Namespace::from("");
            let class = LocalName::from("class");
            let all = d.all_with_class(d.document(), "list-row");
            assert_eq!(all.len(), 3);
            let by = |want: &str| {
                *all.iter()
                    .find(|&&n| d.attribute(n, &ns, &class) == Some(want))
                    .unwrap()
            };
            (by("list-row"), by("list-row muted"), by("list-row action"))
        };
        runner.dispatch_click(plain, PointerClick::at((1.0, 1.0)));
        runner.dispatch_click(muted, PointerClick::at((1.0, 1.0)));
        runner.dispatch_click(action, PointerClick::at((1.0, 1.0)));
        assert_eq!(
            runner.state().hits,
            vec![(0, 0), (1, 0)],
            "plain and action rows report (section, row); the muted row is inert"
        );
    }

    #[derive(Debug, PartialEq)]
    struct Picked(usize, usize);
    impl Action for Picked {}

    #[test]
    fn a_row_tells_the_app_the_same_by_key_as_by_press() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let rows = [ListSection::new("Recent", vec![ListRow::plain("alpha")])];
        let mut runner = GenetAppRunner::<(), _, _, Picked>::new(
            dom,
            move |_: &()| sectioned_list(&rows, |_: &mut (), si, ri| Picked(si, ri)),
            (),
        );
        let row = runner.tab_stops()[0];
        assert_eq!(
            runner.dispatch_click(row, PointerClick::at((1.0, 1.0))),
            [Picked(0, 0)]
        );
        for key in [NamedKey::Enter, NamedKey::Space] {
            assert_eq!(
                runner.dispatch_key(KeyEvent::new(Key::Named(key))),
                [Picked(0, 0)]
            );
        }
    }

    #[test]
    fn headers_are_headings_and_inert() {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), view as fn(&S) -> V, S::default());
        let header = {
            let d = dom.borrow();
            let all = d.all_with_class(d.document(), "list-section-title");
            assert_eq!(all.len(), 2);
            all[0]
        };
        runner.dispatch_click(header, PointerClick::at((1.0, 1.0)));
        assert!(
            runner.state().hits.is_empty(),
            "a header click reports nothing"
        );
    }
}
