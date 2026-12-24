use super::*;
use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

type Child = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;

#[derive(Default)]
struct State {
    /// The dialogs that are open, by the id of what opened each.
    open: Vec<&'static str>,
    menu: bool,
    hidden: bool,
    initial: InitialFocus,
    asks: bool,
    gone: Vec<&'static str>,
    keeps_escape: bool,
    closes_itself: bool,
    heard: Vec<String>,
}

fn note(id: &'static str) -> impl Fn(&mut State, PointerClick) + Clone {
    move |state: &mut State, _| state.heard.push(format!("press {id}"))
}

fn listens(id: &'static str) -> impl ElementView<State, ()> {
    let button = button(id, note(id)).attr("id", id);
    on_focus(button, move |state: &mut State, event: FocusEvent| {
        let how = match event.phase {
            FocusPhase::Gained => "gained",
            FocusPhase::Lost => "lost",
        };
        state.heard.push(format!("{id} {how}"));
    })
}

fn plain(id: &'static str) -> Child {
    Box::new(listens(id))
}

fn opener(id: &'static str) -> impl ElementView<State, ()> {
    let open = move |state: &mut State, _: PointerClick| {
        state.menu = false;
        state.open.push(id);
    };
    button(id, open).attr("id", id)
}

fn opens(state: &State, id: &'static str) -> Option<Child> {
    (!state.gone.contains(&id)).then(|| Box::new(opener(id)) as Child)
}

fn dialog(state: &State, opener: &'static str, scope: FocusScope, inside: Vec<Child>) -> Child {
    let name = format!("of {opener}");
    let blank = el("p", "Read this").attr("id", format!("blank {name}"));
    let mut panel = el("div", (blank, inside)).attr("id", name.clone());
    if state.hidden {
        panel = panel.attr("hidden", "");
    }
    let panel = on_key(panel, |state: &mut State, event: KeyEvent| {
        if matches!(event.key, Key::Named(NamedKey::Escape)) {
            if state.closes_itself {
                state.open.pop();
            }
            if state.keeps_escape {
                event.prevent_default();
            }
        }
    });
    let panel = on_dismiss(panel.focusable(false), |state: &mut State, _| {
        state.open.pop();
    });
    let behind = on_click(
        el("div", ()).attr("id", format!("around {name}")),
        |state: &mut State, _: PointerClick| {
            state.open.pop();
        },
    );
    let both = el("div", (behind, focus_scope(panel, scope)));
    Box::new(both.attr(BESIDE_MODAL_ATTRIBUTE, "group"))
}

fn page(state: &State) -> Child {
    let scope = FocusScope::modal().with_initial(state.initial);
    let first = state.open.first().map(|opener| {
        let asks = state.asks;
        let mut inside = vec![plain("a"), plain("b")];
        inside.push(Box::new(request_focus(listens("asks"), asks)));
        inside.extend(opens(state, "more").map(|more| {
            let row = focusable(el("div", more).attr("id", "row"));
            Box::new(row) as Child
        }));
        dialog(state, opener, scope, inside)
    });
    let second = state
        .open
        .get(1)
        .map(|opener| dialog(state, opener, FocusScope::modal(), vec![plain("yes")]));
    let menu = state.menu.then(|| {
        let menu = el("div", request_focus(opener("item"), true)).attr("id", "menu");
        let menu = focus_scope(menu, FocusScope::returning());
        on_dismiss(menu, |state: &mut State, _| state.menu = false)
    });
    let outer = el(
        "div",
        (
            el("div", plain("close")).attr(BESIDE_MODAL_ATTRIBUTE, "any"),
            opens(state, "open"),
            plain("last"),
            menu,
            first,
            second,
        ),
    );
    let outer = on_key(outer, |state: &mut State, event: KeyEvent| {
        state.heard.push(format!("key {:?}", event.key));
    });
    Box::new(on_click(
        outer.focusable(false),
        |state: &mut State, _: PointerClick| {
            state.heard.push("press outside".into());
        },
    ))
}

struct Page {
    dom: DomHandle,
    runner: GenetAppRunner<State, fn(&State) -> Child, Child>,
}

impl Page {
    fn new(state: State) -> Self {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(dom.clone(), page as fn(&State) -> Child, state);
        Self { dom, runner }
    }

    fn find(&self, id: &str) -> Option<NodeId> {
        fn find(dom: &ScriptedDom, node: NodeId, id: &str) -> Option<NodeId> {
            if attr(dom, node, "id") == Some(id) {
                return Some(node);
            }
            dom.dom_children(node).find_map(|node| find(dom, node, id))
        }
        find(&self.dom.borrow(), self.runner.root(), id)
    }

    fn at(&self, id: &str) -> NodeId {
        self.find(id).unwrap_or_else(|| panic!("no {id}"))
    }

    fn focus(&self) -> Option<String> {
        let node = self.runner.focus()?;
        attr(&self.dom.borrow(), node, "id").map(str::to_owned)
    }

    fn press(&mut self, id: &str) -> DispatchOutcome {
        self.runner
            .dispatch_click(self.at(id), PointerClick::at((0.0, 0.0)));
        self.runner.outcome()
    }

    fn key(&mut self, key: NamedKey) {
        self.runner.dispatch_key(KeyEvent::new(Key::Named(key)));
    }

    fn tabs(&mut self, times: usize, shift: bool) -> Vec<String> {
        (0..times)
            .map(|_| {
                let mut tab = KeyEvent::new(Key::Named(NamedKey::Tab));
                tab.mods.shift = shift;
                self.runner.dispatch_key(tab);
                self.focus().unwrap_or_default()
            })
            .collect()
    }

    fn heard(&mut self) -> Vec<String> {
        self.runner
            .update_deferred(|state| std::mem::take(&mut state.heard))
    }

    fn marked(&self) -> Vec<String> {
        fn find(dom: &ScriptedDom, node: NodeId, out: &mut Vec<String>) {
            if attr(dom, node, MODAL_ATTRIBUTE) == Some("true") {
                out.push(attr(dom, node, "id").unwrap_or_default().to_owned());
            }
            dom.dom_children(node).for_each(|node| find(dom, node, out));
        }
        let mut out = Vec::new();
        find(&self.dom.borrow(), self.runner.root(), &mut out);
        out
    }
}

#[test]
fn tab_goes_round_inside_an_open_dialog() {
    let mut page = Page::new(State::default());
    assert_eq!(page.tabs(3, false), ["close", "open", "last"]);
    page.press("open");
    assert_eq!(page.focus().as_deref(), Some("a"));
    assert_eq!(page.tabs(6, false), ["b", "asks", "row", "more", "a", "b"]);
    assert_eq!(page.tabs(3, true), ["a", "more", "row"]);
    page.runner.set_focus_exits(true);
    assert_eq!(page.tabs(2, false), ["more", "a"]);
    assert_eq!(page.runner.take_focus_exit(), None);
}

#[test]
fn nothing_behind_an_open_dialog_can_be_used() {
    let mut page = Page::new(State::default());
    let last = page.at("last");
    assert_eq!(page.runner.unavailable(last), None);
    page.press("open");
    page.heard();

    assert_eq!(page.runner.unavailable(last), Some(Unavailable::Behind));
    assert_eq!(page.press("last"), DispatchOutcome::Refused);
    page.runner.set_focus(Some(last));
    assert_eq!(page.focus().as_deref(), Some("a"));
    page.runner
        .dispatch_activation(last, PointerClick::at((0.0, 0.0)));
    assert_eq!(page.runner.outcome(), DispatchOutcome::Refused);
    page.runner.dispatch_operation(last, StepEvent::Increment);
    assert_eq!(page.runner.outcome(), DispatchOutcome::Refused);
    page.runner.dispatch_value(last, ValueEvent { value: 1.0 });
    assert_eq!(page.runner.outcome(), DispatchOutcome::Refused);
    page.runner.dispatch_edit(last, TextCommand::SelectAll);
    assert_eq!(page.runner.outcome(), DispatchOutcome::Refused);
    let root = page.runner.root();
    page.runner
        .dispatch_click(root, PointerClick::at((0.0, 0.0)));
    assert_eq!(page.runner.outcome(), DispatchOutcome::Refused);
    assert_eq!(page.heard(), [""; 0]);

    assert_eq!(page.press("b"), DispatchOutcome::Handled);
    page.runner
        .dispatch_key(KeyEvent::new(Key::Character("x".into())));
    assert_eq!(
        page.heard(),
        ["a lost", "b gained", "press b"],
        "and nothing around it hears of it"
    );
}

#[test]
fn a_press_beside_a_control_keeps_the_focus_in_the_dialog() {
    let mut page = Page::new(State::default());
    page.press("open");
    page.press("blank of open");
    assert_eq!(page.focus().as_deref(), Some("of open"));
    assert_eq!(page.tabs(1, false), ["a"]);
    page.press("blank of open");
    assert_eq!(page.tabs(1, true), ["more"]);
}

#[test]
fn closing_goes_back_one_step_at_a_time() {
    let mut page = Page::new(State::default());
    page.press("open");
    page.press("more");
    assert_eq!(page.focus().as_deref(), Some("yes"));
    assert_eq!(page.marked(), ["of more"]);
    assert_eq!(page.press("a"), DispatchOutcome::Refused);
    page.key(NamedKey::Escape);
    assert_eq!(page.focus().as_deref(), Some("more"));
    assert_eq!(page.marked(), ["of open"]);
    page.key(NamedKey::Escape);
    assert_eq!(page.focus().as_deref(), Some("open"));
    assert_eq!(page.marked(), [""; 0]);
    page.key(NamedKey::Escape);
    assert_eq!(
        page.focus().as_deref(),
        Some("open"),
        "nothing is left to close"
    );
}

#[test]
fn closing_goes_to_what_is_left_around_an_opener_that_has_gone() {
    let mut page = Page::new(State::default());
    page.press("open");
    page.press("more");
    page.runner
        .update(|state| state.gone = vec!["more", "open"]);
    assert_eq!(page.focus().as_deref(), Some("yes"));
    page.key(NamedKey::Escape);
    assert_eq!(
        page.focus().as_deref(),
        Some("of open"),
        "the dialog it was in"
    );
    page.key(NamedKey::Escape);
    assert_eq!(page.focus(), None);

    let mut page = Page::new(State::default());
    page.press("open");
    page.press("more");
    page.runner.update(|state| {
        state.gone = vec!["more"];
        state.open.clear();
    });
    assert_eq!(page.focus().as_deref(), Some("open"), "both close at once");
}

#[test]
fn an_opener_that_goes_as_its_dialog_opens_leaves_the_way_back_open() {
    let mut page = Page::new(State::default());
    page.runner.set_focus(Some(page.at("open")));
    page.runner.update(|state| state.menu = true);
    assert_eq!(page.focus().as_deref(), Some("item"));
    page.press("item");
    assert_eq!(page.focus().as_deref(), Some("a"), "the menu has closed");
    page.key(NamedKey::Escape);
    assert_eq!(
        page.focus().as_deref(),
        Some("open"),
        "where the menu was opened from"
    );
}

#[test]
fn a_menu_gives_the_focus_back_but_holds_nothing_up() {
    let mut page = Page::new(State::default());
    page.runner.set_focus(Some(page.at("last")));
    page.runner.update(|state| state.menu = true);
    assert_eq!(page.focus().as_deref(), Some("item"));
    assert_eq!(page.marked(), [""; 0]);
    page.key(NamedKey::Escape);
    assert_eq!(page.focus().as_deref(), Some("last"));

    page.runner.update(|state| state.menu = true);
    assert_eq!(page.press("close"), DispatchOutcome::Handled);
    page.runner.update(|state| state.menu = false);
    assert_eq!(
        page.focus().as_deref(),
        Some("close"),
        "the focus had left it"
    );
}

#[test]
fn escape_is_for_the_topmost_thing_that_wants_it() {
    let two = || State {
        open: vec!["open", "more"],
        ..State::default()
    };
    let left = |page: &Page| page.runner.state().open.len();

    let mut page = Page::new(two());
    assert_eq!(page.marked(), ["of more"], "both were open from the start");
    page.runner.set_focus(None);
    page.key(NamedKey::Escape);
    assert_eq!(left(&page), 1, "also without the focus");
    assert!(page.runner.default_prevented());

    let mut page = Page::new(State {
        keeps_escape: true,
        ..two()
    });
    page.key(NamedKey::Escape);
    assert_eq!(left(&page), 2, "a control has used it");

    let mut page = Page::new(State {
        closes_itself: true,
        ..two()
    });
    page.key(NamedKey::Escape);
    assert_eq!(left(&page), 1, "what closed by itself takes nothing along");
}

#[test]
fn a_scope_that_cannot_be_dismissed_guards_what_is_below() {
    let below = |state: &(bool, u8)| {
        let menu = on_dismiss(el("div", ()), |state: &mut (bool, u8), _| state.1 += 1);
        let scope = FocusScope {
            contain: state.0,
            ..FocusScope::modal()
        };
        el("div", (menu, focus_scope(el("div", ()), scope)))
    };
    for (contain, dismissed) in [(true, 0), (false, 1)] {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom, below, (contain, 0));
        runner.dispatch_key(KeyEvent::new(Key::Named(NamedKey::Escape)));
        assert_eq!(runner.state().1, dismissed);
    }
}

#[test]
fn what_stays_in_use_beside_a_dialog_leaves_the_focus_in_it() {
    let mut page = Page::new(State::default());
    page.press("open");
    page.heard();
    assert_eq!(page.press("close"), DispatchOutcome::Handled);
    assert_eq!(page.focus().as_deref(), Some("a"));
    assert_eq!(page.heard(), ["press close"], "heard by nothing around it");
    assert_eq!(page.tabs(1, true), ["more"], "and Tab does not go there");

    page.press("more");
    assert_eq!(
        page.press("around of open"),
        DispatchOutcome::Refused,
        "it is only beside its own"
    );
    assert_eq!(page.press("around of more"), DispatchOutcome::Handled);
    assert_eq!(page.focus().as_deref(), Some("more"));
}

#[test]
fn a_group_waits_for_what_opens_further_in() {
    type Open = (bool, bool);
    fn grouped(
        (outer, inner): &Open,
    ) -> impl View<Open, (), GenetCtx, Element = GenetElement> + use<> {
        let named = |id: &'static str| el::<_, Open, ()>("p", id).attr("id", id);
        let modal = FocusScope::modal;
        let inner =
            inner.then(|| focus_scope(el("div", named("deep")).attr("id", "inner"), modal()));
        let outer = outer
            .then(|| focus_scope(el("div", (named("in"), inner)).attr("id", "outer"), modal()));
        el("div", (named("beside"), outer)).attr(BESIDE_MODAL_ATTRIBUTE, "group")
    }
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), grouped, (true, false));
    let root = runner.root();
    let at = |id: &str| {
        let dom = dom.borrow();
        let mut nodes = vec![root];
        while let Some(node) = nodes.pop() {
            if attr(&dom, node, "id") == Some(id) {
                return node;
            }
            nodes.extend(dom.dom_children(node));
        }
        panic!("no {id}")
    };
    let mark = |id: &str| attr(&dom.borrow(), at(id), MODAL_ATTRIBUTE).map(str::to_owned);
    assert_eq!(runner.unavailable(at("beside")), None);
    assert_eq!(mark("outer").as_deref(), Some("true"));

    runner.update(|open| open.1 = true);
    assert_eq!(runner.unavailable(at("beside")), Some(Unavailable::Behind));
    assert_eq!(runner.unavailable(at("in")), Some(Unavailable::Behind));
    assert_eq!(runner.unavailable(at("deep")), None);
    assert_eq!(mark("outer").as_deref(), Some("waiting"));
    assert_eq!(mark("inner").as_deref(), Some("true"));

    runner.update(|open| open.1 = false);
    assert_eq!(runner.unavailable(at("beside")), None);
    assert_eq!(mark("outer").as_deref(), Some("true"));
}

#[test]
fn a_scope_says_where_the_focus_begins() {
    for (initial, asks, begins) in [
        (InitialFocus::First, false, "a"),
        (InitialFocus::First, true, "asks"),
        (InitialFocus::Requested, false, "of open"),
        (InitialFocus::Requested, true, "asks"),
        (InitialFocus::Container, false, "of open"),
    ] {
        let mut page = Page::new(State {
            initial,
            asks,
            ..State::default()
        });
        page.press("open");
        assert_eq!(page.focus().as_deref(), Some(begins), "{initial:?} {asks}");
    }
}

#[test]
fn a_dialog_that_is_hidden_is_not_open() {
    let mut page = Page::new(State::default());
    page.press("open");
    page.runner.update(|state| state.hidden = true);
    assert_eq!(page.focus().as_deref(), Some("open"));
    assert_eq!(page.press("last"), DispatchOutcome::Handled);
    page.runner.update(|state| state.hidden = false);
    assert_eq!(page.focus().as_deref(), Some("a"));
    page.key(NamedKey::Escape);
    assert_eq!(page.focus().as_deref(), Some("last"));
}

#[test]
fn handlers_hear_of_every_move_of_the_focus() {
    let mut page = Page::new(State::default());
    page.runner.set_focus(Some(page.at("last")));
    page.heard();
    page.runner.update(|state| state.open.push("open"));
    assert_eq!(page.heard(), ["last lost", "a gained"]);
    page.runner.update(|state| state.asks = true);
    assert_eq!(page.heard(), ["a lost", "asks gained"]);
    page.runner.update(|state| state.open.clear());
    assert_eq!(page.heard(), ["last gained"]);
}

#[test]
fn what_a_dialog_covers_is_let_go_of() {
    #[derive(Default)]
    struct Covered(bool, Vec<&'static str>);
    let view = |state: &Covered| {
        let below = on_pointer(
            el("div", ()).attr("id", "below"),
            |state: &mut Covered, event| {
                state.1.push(match event.phase {
                    PointerPhase::Down => "down",
                    PointerPhase::Cancel => "cancelled",
                    _ => "other",
                });
            },
        );
        let below = on_hover(below, |state: &mut Covered, event| {
            state.1.push(match event.phase {
                HoverPhase::Enter => "enter",
                HoverPhase::Leave => "leave",
                HoverPhase::Move => "move",
            });
        });
        let dialog = state
            .0
            .then(|| focus_scope(el("div", ()), FocusScope::modal()));
        el("div", (below, dialog))
    };
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(dom.clone(), view, Covered::default());
    let below = dom.borrow().dom_children(runner.root()).next().unwrap();
    let hover = |phase| HoverEvent::new(phase, (0.0, 0.0), (1.0, 1.0));
    runner.dispatch_hover(below, hover(HoverPhase::Enter));
    let down = PointerEvent::new(PointerPhase::Down, (0.0, 0.0), (1.0, 1.0));
    runner.dispatch_pointer_down(below, down.clone());
    assert_eq!(runner.pointer_capture(), Some(below));
    runner.update(|state| state.0 = true);
    assert_eq!(runner.pointer_capture(), None);
    assert_eq!(runner.hover_target(below), None);
    runner.dispatch_hover(below, hover(HoverPhase::Move));
    assert_eq!(runner.outcome(), DispatchOutcome::Refused);
    runner.dispatch_hover(below, hover(HoverPhase::Leave));
    runner.dispatch_pointer_down(below, down);
    assert_eq!(runner.outcome(), DispatchOutcome::Refused);
    assert_eq!(runner.state().1, ["enter", "down", "cancelled", "leave"]);
}
