//! What a node says of itself besides its name, in ARIA's words.
use accesskit::{
    AriaCurrent, AutoComplete, HasPopup, Invalid, Live, Node, NodeId, Orientation, Role,
    SortDirection, Toggled,
};

/// `set` is how many there are in the set that the node is one of.
pub(super) fn states(
    node: &Node,
    role: Option<&str>,
    set: Option<usize>,
) -> Vec<(&'static str, String)> {
    let mut attrs = Vec::new();
    let mut say = |name, value: Option<String>| attrs.extend(value.map(|value| (name, value)));
    let flag = |is: bool| is.then(|| "true".to_owned());
    let whether = |is: Option<bool>| is.map(|is| is.to_string());
    let words = |words: Option<&str>| words.map(str::to_owned);
    let count = |count: Option<usize>| count.map(|count| count.to_string());
    let from_one = |place: Option<usize>| place.map(|place| (place + 1).to_string());
    let number = |n: Option<f64>| n.filter(|n| n.is_finite()).map(|n| n.to_string());

    say("lang", words(node.language()));
    say("aria-roledescription", words(node.role_description()));
    say("aria-keyshortcuts", words(node.keyboard_shortcut()));
    say("aria-level", from_one(node.level()));
    let position = from_one(node.position_in_set());
    let size = position
        .is_some()
        .then(|| count(set).unwrap_or_else(|| "-1".to_owned()));
    say("aria-posinset", position);
    say("aria-setsize", size);
    say("aria-modal", flag(node.is_modal()));
    say("aria-busy", flag(node.is_busy()));
    say("aria-disabled", flag(node.is_disabled()));
    say("aria-selected", whether(node.is_selected()));
    say("aria-expanded", whether(node.is_expanded()));
    say("aria-current", words(node.aria_current().map(current)));
    say(
        match role {
            Some("button") => "aria-pressed",
            _ => "aria-checked",
        },
        words(node.toggled().map(toggled)),
    );
    say("aria-multiselectable", flag(node.is_multiselectable()));
    say(
        "aria-multiline",
        flag(node.role() == Role::MultilineTextInput),
    );
    say("aria-placeholder", words(node.placeholder()));
    say(
        "aria-autocomplete",
        words(node.auto_complete().map(completes)),
    );
    say("aria-readonly", flag(node.is_read_only()));
    say("aria-required", flag(node.is_required()));
    say("aria-invalid", words(node.invalid().map(invalid)));
    let (by_itself, as_a_whole) = announced(role);
    let differs = node.live().filter(|live| Some(*live) != by_itself);
    say("aria-live", words(differs.map(live)));
    let whole = node.is_live_atomic();
    say(
        "aria-atomic",
        (node.live().is_some() && whole != as_a_whole).then(|| whole.to_string()),
    );
    say(
        "aria-orientation",
        words(node.orientation().map(orientation)),
    );
    say("aria-haspopup", words(node.has_popup().map(popup)));
    say("aria-valuenow", number(node.numeric_value()));
    say("aria-valuemin", number(node.min_numeric_value()));
    say("aria-valuemax", number(node.max_numeric_value()));
    if is_a_range(role) {
        say("aria-valuetext", words(node.value()));
    }
    say("aria-rowcount", count(node.row_count()));
    say("aria-colcount", count(node.column_count()));
    say("aria-rowindex", from_one(node.row_index()));
    say("aria-colindex", from_one(node.column_index()));
    say("aria-rowspan", count(node.row_span()));
    say("aria-colspan", count(node.column_span()));
    say("aria-sort", words(node.sort_direction().map(sort)));
    attrs
}

/// The nodes that a node names, by the attribute that names them. Those that say what it is
/// called or describe it are left out, because the words themselves are written.
pub(super) fn related(node: &Node) -> Vec<(&'static str, Vec<u64>)> {
    let one = |id: Option<NodeId>| id.into_iter().collect::<Vec<_>>();
    [
        ("aria-controls", node.controls().to_vec()),
        ("aria-details", node.details().to_vec()),
        ("aria-flowto", node.flow_to().to_vec()),
        ("aria-activedescendant", one(node.active_descendant())),
        ("aria-errormessage", one(node.error_message())),
    ]
    .into_iter()
    .filter(|(_, ids)| !ids.is_empty())
    .map(|(name, ids)| (name, ids.into_iter().map(|id| id.0).collect()))
    .collect()
}

/// How a role is announced by itself, and whether as a whole. Some readers say it twice when the
/// attributes stand there too.
fn announced(role: Option<&str>) -> (Option<Live>, bool) {
    match role {
        Some("alert") => (Some(Live::Assertive), true),
        Some("status") => (Some(Live::Polite), true),
        Some("log") => (Some(Live::Polite), false),
        Some("marquee" | "timer") => (Some(Live::Off), false),
        _ => (None, false),
    }
}

/// Whether a role has a number that words can stand for.
fn is_a_range(role: Option<&str>) -> bool {
    matches!(
        role,
        Some("meter" | "progressbar" | "scrollbar" | "separator" | "slider" | "spinbutton")
    )
}

fn live(live: Live) -> &'static str {
    match live {
        Live::Off => "off",
        Live::Polite => "polite",
        Live::Assertive => "assertive",
    }
}

fn toggled(toggled: Toggled) -> &'static str {
    match toggled {
        Toggled::True => "true",
        Toggled::False => "false",
        Toggled::Mixed => "mixed",
    }
}

fn current(current: AriaCurrent) -> &'static str {
    match current {
        AriaCurrent::False => "false",
        AriaCurrent::True => "true",
        AriaCurrent::Page => "page",
        AriaCurrent::Step => "step",
        AriaCurrent::Location => "location",
        AriaCurrent::Date => "date",
        AriaCurrent::Time => "time",
    }
}

fn invalid(invalid: Invalid) -> &'static str {
    match invalid {
        Invalid::True => "true",
        Invalid::Grammar => "grammar",
        Invalid::Spelling => "spelling",
    }
}

fn completes(completes: AutoComplete) -> &'static str {
    match completes {
        AutoComplete::Inline => "inline",
        AutoComplete::List => "list",
        AutoComplete::Both => "both",
    }
}

fn orientation(orientation: Orientation) -> &'static str {
    match orientation {
        Orientation::Horizontal => "horizontal",
        Orientation::Vertical => "vertical",
    }
}

fn popup(popup: HasPopup) -> &'static str {
    match popup {
        HasPopup::Menu => "menu",
        HasPopup::Listbox => "listbox",
        HasPopup::Tree => "tree",
        HasPopup::Grid => "grid",
        HasPopup::Dialog => "dialog",
    }
}

fn sort(direction: SortDirection) -> &'static str {
    match direction {
        SortDirection::Ascending => "ascending",
        SortDirection::Descending => "descending",
        SortDirection::Other => "other",
    }
}
