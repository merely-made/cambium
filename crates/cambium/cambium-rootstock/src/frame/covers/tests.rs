use std::{cell::RefCell, rc::Rc, sync::Arc};

use cambium::{AnyView, FocusScope, GenetCtx, GenetElement, el, focus_scope, pop_up};
use paint_list_api::{PaintCmd, PaintList as _};

use super::*;
use crate::{HostHooks, HostOptions, HostState, HostWake, Runner};

#[test]
fn a_bar_shows_beside_what_lies_over_it() {
    let bar = (190.0, 0.0, 8.0, 100.0);
    let left = |covers: &[Rect]| uncovered(bar, ScrollAxis::Vertical, covers);
    assert_eq!(left(&[]), [bar]);
    assert_eq!(left(&[(0.0, 20.0, 180.0, 30.0)]), [bar], "beside it");
    assert_eq!(
        left(&[(100.0, 20.0, 180.0, 30.0)]),
        [(190.0, 0.0, 8.0, 20.0), (190.0, 50.0, 8.0, 50.0)]
    );
    assert!(left(&[(0.0, -10.0, 300.0, 70.0), (0.0, 60.0, 300.0, 70.0)]).is_empty());
    let across = uncovered(
        (0.0, 90.0, 100.0, 8.0),
        ScrollAxis::Horizontal,
        &[(40.0, 0.0, 60.0, 200.0)],
    );
    assert_eq!(across, [(0.0, 90.0, 40.0, 8.0)]);
}

/// A box that scrolls, a menu over the middle of its bar, and a dialog with a box of its own.
const SHEET: &str = "main { --cambium-scrollbar-thumb: #0a1420; } \
     .rows { width: 200px; height: 200px; overflow-y: auto; } .rows > div { height: 210px; } \
     .menu { position: absolute; left: 100px; top: 50px; width: 150px; height: 40px; } \
     .dialog { position: absolute; left: 0; top: 0; width: 120px; height: 120px; } \
     .dialog > .rows { width: 120px; height: 120px; }";

#[derive(Default)]
struct App {
    menu: bool,
    dialog: bool,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type Logic = fn(&App) -> Child;

fn rows(name: &'static str) -> Child {
    let rows = el("div", el("div", "")).attr("class", "rows");
    Box::new(rows.attr("id", name))
}

fn page(app: &App) -> Child {
    let menu = app
        .menu
        .then(|| pop_up(el("div", "Print").attr("class", "menu")));
    let dialog = app.dialog.then(|| {
        let dialog = el("div", rows("inside")).attr("class", "dialog");
        focus_scope(dialog, FocusScope::modal())
    });
    Box::new(el("main", (rows("page"), menu, dialog)))
}

struct Window(Host<App, Logic, Child>);

impl Window {
    fn open() -> Self {
        let mut state: HostState<App, Logic, Child> = HostState::new();
        state.shared.sheet = SHEET.into();
        state.runner = Some(Runner::new(
            Rc::new(RefCell::new(ScriptedDom::new())),
            page as Logic,
            App::default(),
        ));
        let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
        let hooks = HostHooks::inert();
        let mut host = Host::new(HostOptions::default(), None, hooks, state, wake);
        host.relayout(400.0, 300.0);
        Self(host)
    }

    fn show(&mut self, change: impl FnOnce(&mut App)) {
        self.0.s.runner.as_mut().unwrap().update(change);
        self.0.relayout(400.0, 300.0);
    }

    /// Where the thumb of a scroll bar is painted down the page, with the pointer at a point.
    fn thumbs(&mut self, at: (f32, f32)) -> Vec<(i32, i32)> {
        self.0.s.cursor = at;
        let list = self.0.emit_paint_list(400.0, 300.0, None).unwrap();
        let thumb = |command: &PaintCmd| {
            let PaintCmd::DrawRect(rect) = command else {
                return None;
            };
            let bounds = rect.placement.bounds;
            let is_thumb = (rect.color.b - 32.0 / 255.0).abs() < 0.001 && rect.color.a > 0.0;
            is_thumb.then(|| (bounds.min.y.round() as i32, bounds.max.y.round() as i32))
        };
        list.commands().iter().filter_map(thumb).collect()
    }

    fn takes_the_pointer(&mut self, at: (f32, f32)) -> bool {
        self.0.s.cursor = at;
        let pressed = self.0.press_scrollbar();
        self.0.release_scrollbar();
        pressed
    }
}

#[test]
fn a_menu_over_a_scroll_bar_hides_that_part_of_it() {
    let mut window = Window::open();
    let whole = window.thumbs((20.0, 20.0));
    assert_eq!(whole.len(), 1, "{whole:?}");
    let (top, bottom) = whole[0];
    assert!(top < 50 && bottom > 90, "{whole:?}");
    assert!(window.takes_the_pointer((195.0, 70.0)));

    window.show(|app| app.menu = true);
    assert_eq!(window.thumbs((20.0, 20.0)), [(top, 50), (90, bottom)]);
    assert!(
        !window.takes_the_pointer((195.0, 70.0)),
        "the menu is there"
    );
    assert!(window.takes_the_pointer((195.0, 120.0)));
    window.show(|app| app.menu = false);
    assert_eq!(window.thumbs((20.0, 20.0)), whole);
}

#[test]
fn behind_a_dialog_no_scroll_bar_shows() {
    let mut window = Window::open();
    assert_eq!(window.thumbs((20.0, 160.0)).len(), 1);
    window.show(|app| app.dialog = true);
    assert!(window.thumbs((20.0, 160.0)).is_empty(), "the page's");
    assert_eq!(window.thumbs((20.0, 20.0)).len(), 1, "its own");
}
