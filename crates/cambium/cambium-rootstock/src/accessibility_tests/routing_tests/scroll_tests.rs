use super::*;
use crate::ScrollAlign;

fn list_view(_: &()) -> Built<()> {
    let rows: Vec<_> = (0..10)
        .map(|i| {
            el::<_, (), ()>("div", el::<_, (), ()>("span", format!("Row {i}")))
                .attr("id", format!("row{i}"))
        })
        .collect();
    Box::new(el(
        "main",
        el("section", rows)
            .attr("class", "scroll")
            .attr("id", "list"),
    ))
}

fn offset(host: &Shown<()>) -> f32 {
    let list = by_id(host, "list");
    let layout = host.s.layout.as_ref().unwrap();
    layout.element_scroll().get(&list).map_or(0.0, |at| at.1)
}

#[test]
fn scrolling_into_view_moves_only_as_far_as_it_was_asked() {
    let mut host = host_of(list_view as Make<()>, ());
    let to = |align| Do::ScrollIntoView(align);
    assert_eq!(
        ask(&mut host, to(ScrollAlign::Nearest), "row1"),
        D::Unchanged
    );
    assert_eq!(ask(&mut host, to(ScrollAlign::Nearest), "row4"), D::Handled);
    assert_eq!(offset(&host), 90.0);
    assert_eq!(
        ask(&mut host, to(ScrollAlign::Nearest), "row4"),
        D::Unchanged
    );
    assert_eq!(ask(&mut host, to(ScrollAlign::Start), "row4"), D::Handled);
    assert_eq!(offset(&host), 120.0);
    assert_eq!(ask(&mut host, to(ScrollAlign::End), "row4"), D::Handled);
    assert_eq!(offset(&host), 90.0);
}

#[test]
fn a_disabled_row_can_still_be_scrolled_to() {
    fn view(_: &()) -> Built<()> {
        let row = |id: &'static str, off: &'static str| {
            el::<_, (), ()>("div", id)
                .attr("id", id)
                .attr("role", "button")
                .attr("aria-disabled", off)
        };
        let rows = (
            row("a", "false"),
            row("b", "false"),
            row("c", "false"),
            row("d", "true"),
        );
        Box::new(el("main", el("section", rows).attr("class", "scroll")))
    }
    let mut host = host_of(view as Make<()>, ());
    assert_eq!(offered(&host, "d"), [Action::ScrollIntoView]);
    let near = Do::ScrollIntoView(ScrollAlign::Nearest);
    assert_eq!(ask(&mut host, near, "d"), D::Handled);
    assert_eq!(ask(&mut host, Do::Click, "d"), D::Rejected(R::Disabled));
}
