use super::*;
use cambium::{focusable, on_click};

fn cells(_: &usize) -> Built<usize> {
    let cell = |id: &'static str| {
        el::<_, usize, ()>("div", id)
            .attr("id", id)
            .attr("role", "gridcell")
            .attr("tabindex", "-1")
    };
    let row = (
        focusable(cell("still")),
        focusable(on_click(cell("told"), |told: &mut usize, _| *told += 1)),
    );
    let row = el("div", row).attr("role", "row");
    let grid = el("div", row)
        .attr("role", "grid")
        .attr("aria-label", "Sums");
    Box::new(grid)
}

#[test]
fn a_press_on_a_cell_that_hears_none_brings_the_focus_there() {
    let mut host = host_of(cells as Make<usize>, 0);
    assert!(offered(&host, "still").contains(&Action::Click));
    assert_eq!(ask(&mut host, Do::Click, "still"), D::Handled);
    let still = by_id(&host, "still");
    assert_eq!(host.s.runner.as_ref().unwrap().focus(), Some(still));
    assert_eq!(ask(&mut host, Do::Click, "still"), D::Unchanged);
    assert_eq!(ask(&mut host, Do::Click, "told"), D::Handled);
    assert_eq!(*host.s.runner.as_ref().unwrap().state(), 1);

    let report = host.conformance(None, &[]).expect("laid out");
    let routes = report.findings.iter().map(ToString::to_string);
    let routes: Vec<_> = routes.filter(|said| said.starts_with("route")).collect();
    assert_eq!(routes, Vec::<String>::new());
}
