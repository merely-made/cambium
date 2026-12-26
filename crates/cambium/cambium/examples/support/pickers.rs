//! What finds or picks something: lists, a combo box, a date and the command palette.
use cambium::{
    Calendar, ComboBox, CommandEvent, CommandPalette, Date, DateField, El, FieldSpec, GenetCtx,
    GenetElement, ItemEvent, Key, KeyEvent, ListBox, ListItem, NamedKey, PointerClick,
    SelectionMode, View, Weekday, button, combo_box, command_palette, date_field_with, el, lens,
    link, list_box, map_action,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, command_items, find_id, find_where, node_text};

const TOPICS: [&str; 5] = ["Birds", "Frogs", "Mosses", "Ferns", "Rivers"];
const PLACES: [(&str, &str); 6] = [
    ("Bern", "Switzerland"),
    ("Berlin", "Germany"),
    ("Bergen", "Norway"),
    ("Haarlem", "Netherlands"),
    ("New Haven", "United States"),
    ("New York", "United States"),
];

pub struct Pickers {
    topics: ListBox<usize>,
    place: ComboBox<usize>,
    day: DateField,
    palette: CommandPalette,
    is_open: bool,
    ran: Option<Vec<usize>>,
    followed: usize,
}

fn date(text: &str) -> Date {
    Date::from_iso(text).expect("a date")
}

impl Default for Pickers {
    fn default() -> Self {
        let days = Calendar::new(
            date("2026-01-01"),
            date("2027-12-31"),
            Some(date("2026-12-23")),
        );
        Self {
            topics: ListBox::new(SelectionMode::Several).with_selected(1),
            place: ComboBox::default(),
            day: DateField::new(days.with_value(Some(date("2026-12-25")))),
            palette: CommandPalette::new("Commands").with_placeholder("Find a command"),
            is_open: false,
            ran: None,
            followed: 0,
        }
    }
}

/// Rivers are for later, and New York is out of use.
fn topics() -> Vec<ListItem<usize>> {
    let topics = TOPICS.iter().enumerate();
    topics
        .map(|(id, name)| {
            let group = if id < 2 { "Animals" } else { "Others" };
            ListItem::new(id, *name)
                .in_group(group)
                .disabled(*name == "Rivers")
        })
        .collect()
}

fn places() -> Vec<ListItem<usize>> {
    let places = PLACES.iter().enumerate();
    places
        .map(|(id, (name, country))| {
            let place = ListItem::new(id, *name).with_detail(*country);
            place.disabled(*name == "New York")
        })
        .collect()
}

fn row<V>(name: &str, picker: V) -> El<V, Pickers, ()>
where
    V: View<Pickers, (), GenetCtx, Element = GenetElement>,
{
    el("div", picker)
        .attr("id", format!("catalog-picker-{name}"))
        .attr("class", "catalog-row")
}

pub fn view(
    state: &mut Pickers,
) -> impl View<Pickers, (), GenetCtx, Element = GenetElement> + use<> {
    let ignore = |_: &mut Pickers, _: ItemEvent<usize>| ();
    let topics = lens(
        |list: &mut ListBox<usize>| {
            let spec = FieldSpec::new("Topics").with_hint("As many as you like.");
            list_box(list, &topics(), &spec)
        },
        |state: &mut Pickers| &mut state.topics,
    );
    let place = lens(
        |combo: &mut ComboBox<usize>| combo_box(combo, &places(), &FieldSpec::new("Place")),
        |state: &mut Pickers| &mut state.place,
    );
    let day = lens(
        |day: &mut DateField| {
            let spec = FieldSpec::new("Day").with_hint("Closed on Sundays.");
            date_field_with(day, &spec, |day| day.weekday() != Weekday::Sunday)
        },
        |state: &mut Pickers| &mut state.day,
    );
    let palette = state.is_open.then(|| {
        let palette = lens(
            |palette: &mut CommandPalette| command_palette(palette, &command_items()),
            |state: &mut Pickers| &mut state.palette,
        );
        map_action(palette, |state: &mut Pickers, event| {
            state.is_open = false;
            state.palette = Pickers::default().palette;
            if let CommandEvent::Activate(path) | CommandEvent::Toggle(path) = event {
                state.ran = Some(path);
            }
        })
    });
    let opener = button("Find a command", |state: &mut Pickers, _| {
        state.is_open = true;
    });
    let help = link("About picking", |state: &mut Pickers, _: PointerClick| {
        state.followed += 1;
    });
    el(
        "section",
        (
            el::<_, Pickers, ()>("h2", "Finding and picking").attr("class", "catalog-label"),
            row("topics", map_action(topics, ignore)),
            row("place", map_action(place, ignore)),
            row("day", day),
            row(
                "palette",
                el("div", (opener.attr("class", "catalog-button"), palette)),
            ),
            row("link", help),
        ),
    )
    .attr("id", "pickers-section")
    .attr("class", "catalog-section")
}

fn with_role(dom: &ScriptedDom, root: NodeId, name: &str, role: &str) -> Vec<NodeId> {
    fn add(dom: &ScriptedDom, node: NodeId, role: &str, found: &mut Vec<NodeId>) {
        use layout_dom_api::LayoutDom;
        if attr(dom, node, "role") == Some(role) {
            found.push(node);
        }
        for child in dom.dom_children(node) {
            add(dom, child, role, found);
        }
    }
    let mut found = Vec::new();
    let row = find_id(dom, root, &format!("catalog-picker-{name}"));
    add(dom, row, role, &mut found);
    found
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let topics = with_role(dom, root, "topics", "listbox")[0];
    assert_attr(dom, topics, "aria-multiselectable", "true");
    let names = |name, role, attribute| -> Vec<_> {
        let nodes = with_role(dom, root, name, role);
        nodes
            .iter()
            .map(|node| attr(dom, *node, attribute).unwrap_or_default())
            .collect()
    };
    assert_eq!(
        names("topics", "group", "aria-label"),
        ["Animals", "Others"]
    );
    assert_eq!(names("topics", "option", "aria-label"), TOPICS);
    let selected = names("topics", "option", "aria-selected");
    assert_eq!(selected, ["false", "true", "false", "false", "false"]);

    let place = with_role(dom, root, "place", "combobox")[0];
    assert_attr(dom, place, "aria-expanded", "false");
    assert_attr(dom, place, "aria-haspopup", "listbox");

    assert_eq!(
        names("day", "spinbutton", "aria-label"),
        ["Year", "Month", "Day"]
    );
    assert_eq!(
        names("day", "spinbutton", "aria-valuenow"),
        ["2026", "12", "25"]
    );
    let toggle = find_where(dom, root, &|dom, node| {
        attr(dom, node, "class") == Some("date-field-toggle")
    })
    .expect("a button for the calendar");
    assert_attr(dom, toggle, "aria-haspopup", "dialog");
    let tip = attr(dom, toggle, "aria-labelledby").expect("a tip that names it");
    assert_eq!(node_text(dom, find_id(dom, root, tip)), "Choose Day");
    assert_eq!(with_role(dom, root, "link", "link").len(), 1);
}

pub fn run_interactions(runner: &mut CatalogRunner, state: fn(&CatalogRunner) -> &Pickers) {
    let root = runner.root();
    let the = |runner: &CatalogRunner, name: &str, role: &str| {
        with_role(&runner.dom().borrow(), root, name, role)[0]
    };
    let press = |runner: &mut CatalogRunner, key: NamedKey| {
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
    };
    let topics = with_role(&runner.dom().borrow(), root, "topics", "option");
    runner.set_focus(Some(topics[1]));
    press(runner, NamedKey::ArrowDown);
    press(runner, NamedKey::Space);
    let selected: Vec<_> = state(runner).topics.all_selected().copied().collect();
    assert_eq!(selected, [1, 2]);

    let place = the(runner, "place", "combobox");
    runner.set_focus(Some(place));
    for letter in ["b", "e", "r"] {
        runner.dispatch_key(KeyEvent::new(Key::Character(letter.into())));
    }
    let options = with_role(&runner.dom().borrow(), root, "place", "option");
    assert_eq!(options.len(), 3);
    let says =
        |runner: &CatalogRunner| node_text(&runner.dom().borrow(), the(runner, "place", "status"));
    assert_eq!(says(runner), "3 options");
    press(runner, NamedKey::ArrowDown);
    press(runner, NamedKey::Enter);
    assert_eq!(state(runner).place.value(), Some(&1));

    let day = with_role(&runner.dom().borrow(), root, "day", "spinbutton");
    runner.set_focus(Some(day[2]));
    press(runner, NamedKey::ArrowUp);
    assert_eq!(state(runner).day.value(), Some(date("2026-12-26")));

    let opener = {
        let dom = runner.dom();
        let dom = dom.borrow();
        let row = find_id(&dom, root, "catalog-picker-palette");
        find_where(&dom, row, &|dom, node| {
            node_text(dom, node) == "Find a command"
        })
    };
    let opener = opener.expect("a button for the palette");
    runner.set_focus(Some(opener));
    press(runner, NamedKey::Enter);
    let field = the(runner, "palette", "combobox");
    assert_eq!(runner.focus(), Some(field));
    press(runner, NamedKey::ArrowDown);
    press(runner, NamedKey::Enter);
    assert_eq!(state(runner).ran.as_deref(), Some(&[2][..]));
    assert_eq!(runner.focus(), Some(opener), "the focus comes back");

    let help = the(runner, "link", "link");
    runner.set_focus(Some(help));
    press(runner, NamedKey::Enter);
    assert_eq!(state(runner).followed, 1);
}
