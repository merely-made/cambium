use std::{cell::RefCell, rc::Rc};

use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;
use workbench::{
    CollapsedStack, ContentSource, DocumentRef, PresentationEvent, StackPresentation, TabStack,
    WorkbenchPresentation,
};

use super::*;
use crate::{
    DomHandle, GenetAppRunner, GenetElement, Key, KeyEvent, NamedKey, PointerArea, PointerEvent,
    PointerPhase, frisket_presented_with,
};

struct State {
    tree: TileTree,
    presentation: WorkbenchPresentation,
}

type Panes = Box<dyn AnyView<State, (), GenetCtx, GenetElement>>;
type Runner = GenetAppRunner<State, fn(&State) -> Panes, Panes, ()>;

fn stack(id: u64, title: &str) -> TileTree {
    let tile = |id: u64, title: String| Tile {
        id: TileId(id),
        title,
        content: ContentSource::Document(DocumentRef(format!("doc:{id}"))),
        accent: None,
    };
    let tabs = vec![tile(id, title.into()), tile(id + 1, format!("{title} 2"))];
    TileTree::Stack(TabStack { tabs, active: 0 })
}

fn split(axis: SplitAxis, children: Vec<(f32, TileTree)>) -> TileTree {
    let children = children.into_iter();
    let children = children.map(|(fraction, tree)| TileBranch { fraction, tree });
    TileTree::Split {
        axis,
        children: children.collect(),
    }
}

/// Notes beside a map over its legend, and links.
fn sample() -> TileTree {
    let map = split(
        SplitAxis::Column,
        vec![(0.75, stack(10, "Map")), (0.25, stack(20, "Legend"))],
    );
    split(
        SplitAxis::Row,
        vec![
            (0.5, stack(1, "Notes")),
            (0.3, map),
            (0.2, stack(30, "Links")),
        ],
    )
}

fn mounted(view: fn(&State) -> Panes) -> Runner {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let presentation = WorkbenchPresentation::default();
    Runner::new(
        dom,
        view,
        State {
            tree: sample(),
            presentation,
        },
    )
}

fn plain(state: &State) -> Panes {
    Box::new(frisket(&state.tree, |state: &mut State, event| {
        state.tree.apply(&event);
    }))
}

fn presented(state: &State) -> Panes {
    Box::new(frisket_presented_with(
        &state.tree,
        None,
        &|_| None,
        &state.presentation,
        |state: &mut State, event| {
            state.tree.apply(&event);
        },
        |_: &mut State, _: PresentationEvent| {},
        |_: &Tile| Slot::Hole,
    ))
}

fn says(runner: &Runner, node: NodeId, name: &str) -> Option<String> {
    let dom = runner.dom();
    let dom = dom.borrow();
    let says = dom.attribute(node, &Default::default(), &name.into());
    says.map(str::to_owned)
}

/// The divider after a pane of the split at a path.
fn divider_at(runner: &Runner, path: &[usize], index: usize) -> NodeId {
    let lines = runner
        .dom()
        .borrow()
        .all_with_class(runner.root(), "frisket-divider");
    let place = Some(DividerTarget {
        path: TilePath(path.to_vec()),
        index,
    });
    let mut lines = lines.into_iter();
    lines
        .find(|line| divider_target(&*runner.dom().borrow(), *line) == place)
        .expect("a divider")
}

fn fractions(runner: &Runner, path: &[usize]) -> Vec<f32> {
    let fractions = runner
        .state()
        .tree
        .fractions_at(&TilePath(path.to_vec()))
        .expect("a split");
    let rounded = fractions
        .iter()
        .map(|part| (part * 1000.0).round() / 1000.0);
    rounded.collect()
}

fn press_key(runner: &mut Runner, line: NodeId, key: NamedKey) {
    runner.set_focus(Some(line));
    runner.dispatch_key(KeyEvent::new(Key::Named(key)));
}

#[test]
fn a_divider_is_named_after_the_pane_in_front_of_it() {
    for view in [plain, presented] {
        let runner = mounted(view);
        for (path, index, orientation, name, now) in [
            (&[][..], 0, "vertical", "Notes", "63"),
            (&[], 1, "vertical", "Map", "60"),
            (&[1], 0, "horizontal", "Map", "75"),
        ] {
            let line = divider_at(&runner, path, index);
            assert_eq!(
                says(&runner, line, "aria-orientation").as_deref(),
                Some(orientation)
            );
            assert_eq!(says(&runner, line, "aria-label").as_deref(), Some(name));
            assert_eq!(says(&runner, line, "aria-valuenow").as_deref(), Some(now));
            assert_eq!(says(&runner, line, "tabindex").as_deref(), Some("0"));
            let pane = runner.dom().borrow().prev_sibling(line).expect("a pane");
            let named = says(&runner, line, "aria-controls").expect("the pane's id");
            assert_eq!(says(&runner, pane, "id"), Some(named));
        }
    }
}

#[test]
fn keys_give_a_pane_room_from_the_one_after_it() {
    for view in [plain, presented] {
        let mut runner = mounted(view);
        let line = divider_at(&runner, &[], 1);
        press_key(&mut runner, line, NamedKey::ArrowRight);
        assert_eq!(fractions(&runner, &[]), [0.5, 0.305, 0.195]);
        press_key(&mut runner, line, NamedKey::Enter);
        assert_eq!(fractions(&runner, &[]), [0.5, 0.025, 0.475]);
        press_key(&mut runner, line, NamedKey::Enter);
        assert_eq!(fractions(&runner, &[]), [0.5, 0.305, 0.195]);
        let line = divider_at(&runner, &[1], 0);
        press_key(&mut runner, line, NamedKey::ArrowUp);
        assert_eq!(fractions(&runner, &[1]), [0.74, 0.26]);
    }
}

#[test]
fn a_drag_moves_the_line_between_its_two_panes() {
    for view in [plain, presented] {
        let mut runner = mounted(view);
        let line = divider_at(&runner, &[], 1);
        // Two lines of 10 leave 1000 for the panes, and this one starts at 810.
        let event = |phase, x| {
            let area = PointerArea {
                local: (x, 5.0),
                size: (1020.0, 100.0),
            };
            PointerEvent::new(phase, (x - 810.0, 5.0), (10.0, 100.0)).with_area(Some(area))
        };
        runner.dispatch_pointer_down(line, event(PointerPhase::Down, 810.0));
        runner.dispatch_pointer_move(event(PointerPhase::Move, 710.0));
        assert_eq!(fractions(&runner, &[]), [0.5, 0.2, 0.3]);
        runner.dispatch_pointer_move(event(PointerPhase::Move, 0.0));
        assert_eq!(
            fractions(&runner, &[]),
            [0.5, 0.025, 0.475],
            "a pane keeps a little"
        );
        runner.dispatch_pointer_up(event(PointerPhase::Up, 0.0));
    }
}

#[test]
fn a_line_beside_a_rail_stays() {
    let mut runner = mounted(presented);
    runner.update(|state| {
        let collapsed = CollapsedStack {
            label: "Notes".into(),
            rail_width: 40.0,
            open: false,
            drawer: None,
        };
        state.presentation.stacks.push(StackPresentation {
            anchor: TileId(1),
            min_width: 0.0,
            collapsed: Some(collapsed),
        });
    });
    let beside = divider_at(&runner, &[], 0);
    assert_eq!(says(&runner, beside, "role").as_deref(), Some("separator"));
    assert_eq!(says(&runner, beside, "tabindex"), None);
    assert_eq!(says(&runner, beside, "aria-valuenow"), None);

    // The rail and its line take 50, another line 10, and of the 1000 left the two have half.
    let line = divider_at(&runner, &[], 1);
    let event = |phase, x| {
        let area = PointerArea {
            local: (x, 5.0),
            size: (1060.0, 100.0),
        };
        PointerEvent::new(phase, (x - 350.0, 5.0), (10.0, 100.0)).with_area(Some(area))
    };
    runner.dispatch_pointer_down(line, event(PointerPhase::Down, 350.0));
    runner.dispatch_pointer_move(event(PointerPhase::Move, 300.0));
    runner.dispatch_pointer_up(event(PointerPhase::Up, 300.0));
    assert_eq!(fractions(&runner, &[]), [0.5, 0.25, 0.25]);
}
