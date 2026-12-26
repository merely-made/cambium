//! Moves things on screen in the two ways that each of them offers: a drag, and one press that
//! takes them up with another that puts them down.
use cambium::{
    AnyView, DividerTarget, FRISKET_CSS, GenetCtx, GenetElement, ReorderItem, ReorderMove,
    ReorderState, ResizeBounds, Split, SplitAxis as Along, button, divider_target, el, frisket,
    lens, map_action, reorderable_list, resize_handle, split,
};
use cambium_genet_winit_host::Harness;
use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom as _;
use workbench::{
    ContentSource, SplitAxis, TabStack, Tile, TileBranch, TileEvent, TileId, TilePath, TileTree,
};

/// Everything stands apart, and the panes have lines of 10 between them.
const SHEET: &str = "#page { position:relative; width:1000px; height:700px; } \
    #panes, #halves, #box, #list, #below { position:absolute; } \
    #panes { left:0; top:0; width:520px; height:200px; } \
    #panes .frisket-split { width:520px; height:200px; } \
    #halves { left:600px; top:0; } #box { left:0; top:250px; } \
    #list { left:600px; top:250px; width:200px; } \
    #below { left:0; top:600px; width:900px; height:80px; padding:0; border:0; } \
    .reorder-instructions, .reorder-status, .reorder-drop-indicator { display:none; } \
    .reorder-items { margin:0; padding:0; } .reorder-item { display:block; height:20px; }";

struct App {
    tree: TileTree,
    halves: Split,
    size: (u32, u32),
    order: Vec<&'static str>,
    reorder: ReorderState<&'static str>,
    clicks_below: usize,
}

type Child = Box<dyn AnyView<App, (), GenetCtx, GenetElement>>;
type TestHost = Harness<App, fn(&App) -> Child, Child>;

fn pane(id: u64, fraction: f32) -> TileBranch {
    let kind = "test".into();
    let tile = Tile {
        id: TileId(id),
        title: format!("Tile {id}"),
        content: ContentSource::Open {
            kind,
            id: id.to_string(),
        },
        accent: None,
    };
    let stack = TabStack {
        tabs: vec![tile],
        active: 0,
    };
    TileBranch::new(fraction, TileTree::Stack(stack))
}

fn view(app: &App) -> Child {
    let panes = frisket(&app.tree, |app: &mut App, event: TileEvent| {
        app.tree.apply(&event);
    });
    let halves = split(
        &app.halves,
        300.0,
        206.0,
        |app: &mut App, ratio| app.halves.ratio = ratio,
        el("div", ()),
        el("div", ()),
    );
    let (width, height) = app.size;
    let resized = el(
        "div",
        resize_handle(
            app.size,
            ResizeBounds::new(50, 50, 500, 300),
            "Resize",
            |app: &mut App, event| app.size = event.size(),
        ),
    );
    let items: Vec<_> = app
        .order
        .iter()
        .map(|id| ReorderItem::new(*id, *id))
        .collect();
    let list = map_action(
        lens(
            move |reorder: &mut ReorderState<&'static str>| reorderable_list(reorder, &items),
            |app: &mut App| &mut app.reorder,
        ),
        |app: &mut App, moved: ReorderMove<&'static str>| {
            let item = app.order.remove(moved.from);
            app.order.insert(moved.to, item);
        },
    );
    let below = button("Below", |app: &mut App, _| app.clicks_below += 1);
    Box::new(
        el(
            "div",
            (
                el("div", panes).attr("id", "panes"),
                el("div", halves).attr("id", "halves"),
                resized
                    .attr("id", "box")
                    .attr("style", format!("width:{width}px;height:{height}px;")),
                el("div", list).attr("id", "list"),
                below.attr("id", "below"),
            ),
        )
        .attr("id", "page"),
    )
}

fn open() -> TestHost {
    let app = App {
        tree: TileTree::Split {
            axis: SplitAxis::Row,
            children: vec![pane(1, 0.5), pane(2, 0.3), pane(3, 0.2)],
        },
        halves: Split::new(Along::Vertical, 0.5),
        size: (200, 100),
        order: vec!["one", "two", "three"],
        reorder: ReorderState::new(),
        clicks_below: 0,
    };
    let sheet = format!("{FRISKET_CSS} {SHEET}");
    let mut host = Harness::new(sheet, app, view as fn(&App) -> Child);
    host.layout_at(1000.0, 700.0);
    host
}

/// The line after a pane.
fn line(host: &TestHost, index: usize) -> NodeId {
    let place = Some(DividerTarget {
        path: TilePath(Vec::new()),
        index,
    });
    host.with_dom(|dom| {
        let lines = dom.all_with_class(dom.document(), "frisket-divider");
        lines
            .into_iter()
            .find(|line| divider_target(dom, *line) == place)
            .expect("a line")
    })
}

fn by_class(host: &TestHost, class: &str) -> NodeId {
    host.with_dom(|dom| dom.first_with_class(dom.document(), class))
        .expect("an element")
}

fn place(host: &TestHost, node: NodeId) -> (f32, f32) {
    let (x, y, _, _) = host.painted_rect(node).expect("a place on screen");
    (x.round(), y.round())
}

#[test]
fn a_dragged_line_stays_under_the_pointer_however_many_moves_a_frame_has() {
    let mut host = open();
    let line = line(&host, 1);
    assert_eq!(
        place(&host, line).0,
        410.0,
        "after 250, a line of 10 and 150"
    );
    host.press_at(414.0, 100.0);
    for (moves, x) in [
        (&[404.0, 384.0, 364.0][..], 360.0),
        (&[344.0], 340.0),
        (&[350.0, 414.0], 410.0),
    ] {
        for x in moves {
            host.move_to(*x, 100.0);
        }
        host.relayout();
        assert_eq!(place(&host, line).0, x, "after {moves:?}");
    }
    host.release_at(414.0, 100.0);
    host.move_to(300.0, 100.0);
    host.relayout();
    assert_eq!(place(&host, line).0, 410.0, "let go");
}

#[test]
fn a_line_taken_up_goes_along_until_the_next_press_anywhere() {
    let mut host = open();
    let line = line(&host, 0);
    assert_eq!(place(&host, line).0, 250.0);
    host.click_at(253.0, 100.0);
    host.relayout();
    assert_eq!(place(&host, line).0, 250.0, "it is only in hand");
    assert_eq!(host.focus(), Some(line));
    for x in [283.0, 183.0] {
        // Not over the panes at all.
        host.move_to(x, 500.0);
        host.relayout();
        assert_eq!(place(&host, line).0, x - 3.0);
    }
    host.click_at(203.0, 640.0);
    host.relayout();
    assert_eq!(place(&host, line).0, 200.0);
    assert_eq!(host.state().clicks_below, 0, "the press was for the line");
    host.move_to(400.0, 100.0);
    host.relayout();
    assert_eq!(place(&host, line).0, 200.0, "put down");
    host.click_at(203.0, 640.0);
    assert_eq!(host.state().clicks_below, 1);
}

#[test]
fn halves_go_with_a_level_line() {
    let mut host = open();
    let line = by_class(&host, "split-divider");
    assert_eq!(place(&host, line), (600.0, 100.0));
    host.press_at(700.0, 102.0);
    host.move_to(700.0, 122.0);
    host.move_to(740.0, 152.0);
    host.release_at(740.0, 152.0);
    host.relayout();
    assert_eq!(place(&host, line), (600.0, 150.0));
    host.click_at(700.0, 152.0);
    host.relayout();
    host.move_to(100.0, 52.0);
    host.relayout();
    assert_eq!(place(&host, line), (600.0, 50.0));
}

#[test]
fn a_corner_resizes_by_as_much_as_the_pointer_goes() {
    let mut host = open();
    let corner = by_class(&host, "resize-handle");
    assert_eq!(place(&host, corner), (182.0, 332.0));
    host.press_at(190.0, 340.0);
    host.move_to(210.0, 350.0);
    host.move_to(230.0, 360.0);
    assert_eq!(host.state().size, (240, 120), "two moves before a frame");
    host.relayout();
    host.move_to(240.0, 360.0);
    assert_eq!(host.state().size, (250, 120));
    host.relayout();
    host.release_at(240.0, 360.0);
    assert_eq!(host.state().size, (250, 120));

    host.relayout();
    host.click_at(240.0, 360.0);
    host.relayout();
    host.move_to(290.0, 380.0);
    host.relayout();
    assert_eq!(host.state().size, (300, 140));
    host.click_at(190.0, 340.0);
    assert_eq!(host.state().size, (200, 100));
}

#[test]
fn an_item_goes_where_the_pointer_puts_it() {
    let mut host = open();
    host.press_at(650.0, 260.0);
    host.move_to(650.0, 275.0);
    host.relayout();
    host.release_at(650.0, 275.0);
    assert_eq!(host.state().order, ["two", "one", "three"], "a drag");
    host.relayout();
    host.click_at(650.0, 260.0);
    host.relayout();
    host.move_to(650.0, 300.0);
    host.relayout();
    assert_eq!(host.state().reorder.destination(), Some(2));
    host.click_at(650.0, 640.0);
    assert_eq!(host.state().order, ["one", "three", "two"], "two presses");
    assert_eq!(host.state().clicks_below, 0);
}
