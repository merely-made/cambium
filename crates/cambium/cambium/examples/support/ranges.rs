//! Sliders: with a unit, with names, upright, from the right, and out of use.
use cambium::{
    AnyView, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, Orientation, Slider, ValueText, View,
    el, lens, slider,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where};

type Row = Box<dyn AnyView<Ranges, (), GenetCtx, GenetElement>>;

pub struct Ranges {
    size: Slider,
    pace: Slider,
    back: Slider,
    level: Slider,
    opacity: Slider,
}

impl Default for Ranges {
    fn default() -> Self {
        let paces = ["Slow", "Even", "Fast"].map(str::to_owned);
        let paces = (0..).map(f64::from).zip(paces).collect();
        let mut back = Slider::new(0.25).with_label("From the right");
        back.right_to_left = true;
        Self {
            size: Slider::between(8.0, 72.0, 12.0)
                .with_steps(1.0, 8.0)
                .snapping()
                .with_text(ValueText::Unit(" pt".into()))
                .with_label("Size"),
            pace: Slider::between(0.0, 2.0, 1.0)
                .with_steps(1.0, 1.0)
                .snapping()
                .with_text(ValueText::Names(paces))
                .with_label("Pace"),
            back,
            level: Slider::new(0.6)
                .with_orientation(Orientation::Vertical)
                .with_label("Level"),
            opacity: Slider::new(0.4).with_label("Opacity").disabled(true),
        }
    }
}

fn row(id: &str, of: fn(&mut Ranges) -> &mut Slider) -> Row {
    let id = format!("catalog-range-{id}");
    let slider = lens(|value: &mut Slider| slider(value), of);
    Box::new(
        el("div", slider)
            .attr("id", id)
            .attr("class", "catalog-row"),
    )
}

pub fn view(_: &mut Ranges) -> impl View<Ranges, (), GenetCtx, Element = GenetElement> + use<> {
    el(
        "section",
        (
            el::<_, Ranges, ()>("h2", "Sliders").attr("class", "catalog-label"),
            row("size", |ranges| &mut ranges.size),
            row("pace", |ranges| &mut ranges.pace),
            row("back", |ranges| &mut ranges.back),
            row("level", |ranges| &mut ranges.level),
            row("opacity", |ranges| &mut ranges.opacity),
        ),
    )
    .attr("id", "ranges-section")
    .attr("class", "catalog-section")
}

fn track(dom: &ScriptedDom, root: NodeId, row: &str) -> NodeId {
    let around = find_id(dom, root, &format!("catalog-range-{row}"));
    let track = find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some("slider")
    });
    track.unwrap_or_else(|| panic!("the {row} row has a slider"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    for (row, name, bounds, value, text) in [
        ("size", "Size", ["8", "72"], "12", "12 pt"),
        ("pace", "Pace", ["0", "2"], "1", "Even"),
        ("back", "From the right", ["0", "1"], "0.25", "25%"),
        ("level", "Level", ["0", "1"], "0.6", "60%"),
        ("opacity", "Opacity", ["0", "1"], "0.4", "40%"),
    ] {
        let track = track(dom, root, row);
        assert_attr(dom, track, "aria-label", name);
        assert_attr(dom, track, "aria-valuemin", bounds[0]);
        assert_attr(dom, track, "aria-valuemax", bounds[1]);
        assert_attr(dom, track, "aria-valuenow", value);
        assert_attr(dom, track, "aria-valuetext", text);
        let orientation = match row {
            "level" => "vertical",
            _ => "horizontal",
        };
        assert_attr(dom, track, "aria-orientation", orientation);
        let off = (row == "opacity").then_some("true");
        assert_eq!(attr(dom, track, "aria-disabled"), off, "{row}");
    }
}

pub fn run_interactions(runner: &mut CatalogRunner, ranges: fn(&CatalogRunner) -> &Ranges) {
    let root = runner.root();
    for (row, keys, value) in [
        ("size", &[NamedKey::PageUp, NamedKey::ArrowLeft][..], 19.0),
        ("pace", &[NamedKey::ArrowUp, NamedKey::ArrowUp], 2.0),
        ("back", &[NamedKey::ArrowLeft], 0.26),
        ("level", &[NamedKey::Home], 0.0),
        ("opacity", &[NamedKey::End], 0.4),
    ] {
        let track = track(&runner.dom().borrow(), root, row);
        runner.set_focus(Some(track));
        for key in keys {
            runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
        }
        let ranges = ranges(runner);
        let now = match row {
            "size" => &ranges.size,
            "pace" => &ranges.pace,
            "back" => &ranges.back,
            "level" => &ranges.level,
            _ => &ranges.opacity,
        };
        assert_eq!(now.value, value, "{row}");
    }
}
