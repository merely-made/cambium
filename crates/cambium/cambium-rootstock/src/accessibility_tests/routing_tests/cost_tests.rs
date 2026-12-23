use super::*;
use crate::semantics::take_projections;

struct Lamp {
    lit: bool,
}

impl sprigging::Leaf for Lamp {
    fn measure(&mut self, _: sprigging::SizeHint, _: sprigging::SizeHint) -> sprigging::Size {
        sprigging::Size {
            width: 10.0,
            height: 10.0,
        }
    }
    fn paint(&mut self, _: &mut sprigging::PaintCx<'_>) {}
    fn accessibility(&self, node: &mut accesskit::Node) {
        node.set_role(accesskit::Role::Switch);
        node.set_toggled(self.lit.into());
        node.add_action(Action::Click);
    }
    fn paint_dirty(&self) -> bool {
        false
    }
}

fn room(_: &u32) -> Built<u32> {
    let rows: Vec<_> = (0..200)
        .map(|i| button(format!("row {i}"), |_: &mut u32, _| {}).attr("id", format!("row{i}")))
        .collect();
    let lamp = el::<_, u32, ()>("div", cambium::custom_leaf::<u32, ()>(5, 10, 10));
    Box::new(el("main", (lamp, rows)))
}

fn same_request(host: &Shown<u32>, id: &str, action: Do) -> Vec<A11yRequest> {
    vec![A11yRequest::node(action, by_id(host, id)); 100]
}

fn lamp_node(host: &Shown<u32>) -> crate::NodeId {
    let runner = host.s.runner.as_ref().unwrap();
    let dom = runner.dom();
    let dom = dom.borrow();
    let window = WindowDom::new(&dom, runner.mount());
    let mut nodes = window.members().map(crate::window_dom::WindowMember::node);
    nodes
        .find(|node| crate::owned_layout::custom_leaf_key(&window, *node) == Some(5))
        .unwrap()
}

#[test]
fn a_hundred_requests_read_an_unchanged_window_once() {
    let mut host = host_of(room as Make<u32>, 0);
    let row = by_id(&host, "row7");
    host.s.runner.as_mut().unwrap().set_focus(Some(row));
    host.relayout(640.0, 480.0);
    let focus = same_request(&host, "row7", Do::Focus);
    take_projections();
    assert_eq!(host.apply_a11y_requests(&focus), [D::Unchanged; 100]);
    assert_eq!(take_projections(), 1);
    assert_eq!(host.apply_a11y_requests(&focus), [D::Unchanged; 100]);
    assert_eq!(take_projections(), 0);

    host.s
        .shared
        .leaves
        .insert(5, Box::new(Lamp { lit: false }));
    let lamp = lamp_node(&host);
    let click = vec![A11yRequest::node(Do::Click, lamp); 100];
    assert_eq!(host.apply_a11y_requests(&click), [D::Unhandled; 100]);
    assert_eq!(take_projections(), 1, "a leaf is read, not the window");
    let leaves = &mut host.s.shared.leaves;
    leaves.get_mut_as::<Lamp>(&5).unwrap().lit = true;
    host.apply_a11y_requests(&click[..1]);
    assert_eq!(take_projections(), 1, "the leaf says something else");
}

#[test]
fn a_request_reads_the_window_its_neighbour_changed() {
    let mut host = host_of(room as Make<u32>, 0);
    host.s
        .shared
        .leaves
        .insert(5, Box::new(Lamp { lit: false }));
    let first = by_id(&host, "row1");
    let second = by_id(&host, "row2");
    let requests = [first, second, first].map(|node| A11yRequest::node(Do::Focus, node));
    assert_eq!(host.apply_a11y_requests(&requests), [D::Handled; 3]);
    let focus = host.s.runner.as_ref().unwrap().focus();
    assert_eq!(focus, Some(first));
}
