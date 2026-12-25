//! Check boxes, switches, a select box and tabs in each of their states.
use cambium::{
    AnyView, Checked, GenetCtx, GenetElement, Key, KeyEvent, NamedKey, Orientation, PointerClick,
    RadioGroup, RadioOption, SelectOption, SelectState, TabActivation, TabBar, TabItem, TabStrip,
    View, checkbox, checkbox_with, el, lens, radio_options, select_options, tab_bar_view,
    tab_strip, toggle,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

type Row = Box<dyn AnyView<Choices, (), GenetCtx, GenetElement>>;

const LAYERS: [&str; 3] = ["Roads", "Rivers", "Labels"];

pub struct Choices {
    layers: [bool; 3],
    snap: bool,
    font: SelectState,
    format: SelectState,
    quality: RadioGroup,
    notes: Vec<&'static str>,
    open: TabStrip,
    parts: TabStrip,
}

impl Default for Choices {
    fn default() -> Self {
        let mut font = SelectState::new(1).with_label("Font");
        font.open = true;
        let mut format = SelectState::new(0).with_label("Format");
        format.disabled = true;
        Self {
            layers: [true, false, true],
            snap: true,
            font,
            format,
            quality: RadioGroup::new(0).with_label("Quality"),
            notes: vec!["Plan", "Letters", "Sources"],
            open: TabStrip::new(1),
            parts: TabStrip::new(0)
                .with_orientation(Orientation::Vertical)
                .with_activation(TabActivation::Manual),
        }
    }
}

fn row(id: &str, child: impl View<Choices, (), GenetCtx, Element = GenetElement> + 'static) -> Row {
    let id = format!("catalog-choice-{id}");
    Box::new(el("div", child).attr("id", id).attr("class", "catalog-row"))
}

fn layers(choices: &Choices) -> Row {
    let boxes: Vec<_> = LAYERS
        .iter()
        .enumerate()
        .map(|(at, name)| {
            lens(
                move |on: &mut bool| checkbox(*name, *on).with_text(),
                move |choices: &mut Choices| &mut choices.layers[at],
            )
        })
        .collect();
    let all = checkbox_with(
        "All layers",
        Checked::of(choices.layers),
        |choices: &mut Choices, on| choices.layers = [on; 3],
    );
    let offline = checkbox_with("Satellite", false, |_: &mut Choices, _| ()).disabled(true);
    row(
        "layers",
        el("div", (all.with_text(), boxes, offline.with_text()))
            .attr("role", "group")
            .attr("aria-label", "Layers")
            .attr("class", "catalog-stack"),
    )
}

fn notes(choices: &Choices) -> Row {
    let items: Vec<_> = choices
        .notes
        .iter()
        .map(|name| TabItem::new(*name).with_id(format!("catalog-note-{name}")))
        .map(|item| item.controls("catalog-note"))
        .collect();
    let strip = tab_bar_view(
        TabBar::new(&items, choices.open.selected).with_label("Notes"),
        |choices: &mut Choices, at| choices.open.selected = at,
        Some(|choices: &mut Choices, at: usize| {
            choices.notes.remove(at);
            if choices.open.selected >= at {
                choices.open.selected = choices.open.selected.saturating_sub(1);
            }
        }),
    );
    let shown = choices.notes.get(choices.open.selected).map(|name| {
        el::<_, Choices, ()>("div", format!("{name}, as it was saved."))
            .attr("id", "catalog-note")
            .attr("role", "tabpanel")
            .attr("aria-labelledby", format!("catalog-note-{name}"))
            .attr("class", "catalog-tab-panel")
    });
    row("notes", el("div", (strip, shown)))
}

pub fn view(
    choices: &mut Choices,
) -> impl View<Choices, (), GenetCtx, Element = GenetElement> + use<> {
    el(
        "section",
        (
            el::<_, Choices, ()>("h2", "Choices").attr("class", "catalog-label"),
            layers(choices),
            row(
                "snap",
                lens(
                    |on: &mut bool| toggle("Snap to grid", *on).with_text(),
                    |choices: &mut Choices| &mut choices.snap,
                ),
            ),
            row(
                "quality",
                lens(
                    |quality: &mut RadioGroup| {
                        radio_options(
                            quality,
                            &[
                                RadioOption::new("Draft"),
                                RadioOption::new("Print").disabled(true),
                                RadioOption::new("Screen"),
                            ],
                        )
                    },
                    |choices: &mut Choices| &mut choices.quality,
                ),
            ),
            row(
                "font",
                lens(
                    |font: &mut SelectState| {
                        select_options(
                            font,
                            &[
                                SelectOption::new("Garamond"),
                                SelectOption::new("Gill Sans"),
                                SelectOption::new("Helvetica").disabled(true),
                                SelectOption::new("Palatino"),
                            ],
                        )
                    },
                    |choices: &mut Choices| &mut choices.font,
                ),
            ),
            row(
                "format",
                lens(
                    |format: &mut SelectState| select_options(format, &[SelectOption::new("PDF")]),
                    |choices: &mut Choices| &mut choices.format,
                ),
            ),
            notes(choices),
            row(
                "parts",
                lens(
                    |parts: &mut TabStrip| tab_strip::<()>(parts, &["Body", "Margins", "Index"]),
                    |choices: &mut Choices| &mut choices.parts,
                ),
            ),
        ),
    )
    .attr("id", "choices-section")
    .attr("class", "catalog-section")
}

fn within(dom: &ScriptedDom, root: NodeId, row: &str, role: &str, name: &str) -> NodeId {
    let around = find_id(dom, root, &format!("catalog-choice-{row}"));
    find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some(role)
            && (attr(dom, node, "aria-label") == Some(name) || node_text(dom, node) == name)
    })
    .unwrap_or_else(|| panic!("the {row} row has the {role} {name}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    for (name, checked) in [
        ("All layers", "mixed"),
        ("Roads", "true"),
        ("Rivers", "false"),
        ("Labels", "true"),
        ("Satellite", "false"),
    ] {
        let node = within(dom, root, "layers", "checkbox", name);
        assert_attr(dom, node, "aria-checked", checked);
        let text = attr(dom, node, "aria-labelledby").expect("the text beside it names it");
        assert_eq!(node_text(dom, find_id(dom, root, text)), name);
        let off = (name == "Satellite").then_some("true");
        assert_eq!(attr(dom, node, "aria-disabled"), off, "{name}");
    }
    let snap = within(dom, root, "snap", "switch", "Snap to grid");
    assert_attr(dom, snap, "aria-checked", "true");

    let font = within(dom, root, "font", "combobox", "Font");
    assert_attr(dom, font, "aria-expanded", "true");
    let list = attr(dom, font, "aria-controls").expect("it names its list");
    assert_attr(dom, find_id(dom, root, list), "role", "listbox");
    let active = attr(dom, font, "aria-activedescendant").expect("one option is highlighted");
    assert_eq!(node_text(dom, find_id(dom, root, active)), "Gill Sans");
    let helvetica = within(dom, root, "font", "option", "Helvetica");
    assert_attr(dom, helvetica, "aria-disabled", "true");
    let format = within(dom, root, "format", "combobox", "Format");
    assert_attr(dom, format, "aria-disabled", "true");
    assert_eq!(attr(dom, format, "tabindex"), None);

    let letters = within(dom, root, "notes", "tab", "Letters");
    assert_attr(dom, letters, "aria-selected", "true");
    assert_attr(dom, letters, "aria-controls", "catalog-note");
    assert_attr(
        dom,
        find_id(dom, root, "catalog-note"),
        "aria-labelledby",
        "catalog-note-Letters",
    );
    let around = find_id(dom, root, "catalog-choice-parts");
    let parts = find_where(dom, around, &|dom, node| {
        attr(dom, node, "role") == Some("tablist")
    });
    let parts = parts.expect("the vertical strip");
    assert_attr(dom, parts, "aria-orientation", "vertical");
}

pub fn run_interactions(runner: &mut CatalogRunner, choices: fn(&CatalogRunner) -> &Choices) {
    let root = runner.root();
    let find = |runner: &CatalogRunner, row: &str, role: &str, name: &str| {
        within(&runner.dom().borrow(), root, row, role, name)
    };
    let press = |runner: &mut CatalogRunner, keys: &[NamedKey]| {
        for key in keys {
            runner.dispatch_key(KeyEvent::new(Key::Named(*key)));
        }
    };

    let all = find(runner, "layers", "checkbox", "All layers");
    runner.set_focus(Some(all));
    press(runner, &[NamedKey::Space]);
    assert_eq!(choices(runner).layers, [true; 3]);
    let rivers = find(runner, "layers", "checkbox", "Rivers");
    let text = attr(&runner.dom().borrow(), rivers, "aria-labelledby").map(str::to_owned);
    let text = find_id(&runner.dom().borrow(), root, &text.expect("it has a text"));
    runner.dispatch_click(text, PointerClick::at((2.0, 2.0)));
    assert_eq!(choices(runner).layers, [true, false, true]);
    let satellite = find(runner, "layers", "checkbox", "Satellite");
    runner.dispatch_click(satellite, PointerClick::at((2.0, 2.0)));

    let draft = find(runner, "quality", "radio", "Draft");
    runner.set_focus(Some(draft));
    press(runner, &[NamedKey::ArrowDown]);
    assert_eq!(choices(runner).quality.selected, 2, "print is out of use");

    let font = find(runner, "font", "combobox", "Font");
    runner.set_focus(Some(font));
    press(runner, &[NamedKey::ArrowDown]);
    assert_eq!(choices(runner).font.selected, 1, "the highlight has moved");
    press(runner, &[NamedKey::Enter]);
    assert_eq!(choices(runner).font.selected, 3, "Helvetica is out of use");
    assert!(!choices(runner).font.open);

    let letters = find(runner, "notes", "tab", "Letters");
    runner.set_focus(Some(letters));
    press(runner, &[NamedKey::Delete]);
    assert_eq!(choices(runner).notes, ["Plan", "Sources"]);
    assert_eq!(runner.focus(), Some(find(runner, "notes", "tab", "Plan")));

    let body = find(runner, "parts", "tab", "Body");
    runner.set_focus(Some(body));
    press(runner, &[NamedKey::ArrowDown]);
    assert_eq!(choices(runner).parts.selected, 0, "it opens when asked");
    press(runner, &[NamedKey::Enter]);
    assert_eq!(choices(runner).parts.selected, 1);
}
