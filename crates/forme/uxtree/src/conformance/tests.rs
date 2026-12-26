use super::*;
use accesskit::{Node, Toggled, TreeInfo};

struct Part {
    node: Node,
    holds: Vec<Part>,
}

fn part(role: Role, name: &str, holds: impl IntoIterator<Item = Part>) -> Part {
    let mut node = Node::new(role);
    if !name.is_empty() {
        node.set_label(name);
    }
    let holds = holds.into_iter().collect();
    Part { node, holds }
}

impl Part {
    fn with(mut self, change: impl FnOnce(&mut Node)) -> Self {
        change(&mut self.node);
        self
    }

    fn used(self) -> Self {
        self.with(|node| {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        })
    }
}

fn button(name: &str) -> Part {
    part(Role::Button, name, []).used()
}

fn words(text: &str) -> Part {
    part(Role::Label, "", []).with(|node| node.set_value(text))
}

/// A window that holds the parts. Ids count from 1 in reading order, and 1 is the window.
fn window(holds: impl IntoIterator<Item = Part>) -> TreeUpdate {
    fn put(part: Part, nodes: &mut Vec<(NodeId, Node)>) -> NodeId {
        let id = NodeId(nodes.len() as u64 + 1);
        nodes.push((id, Node::new(Role::Unknown)));
        let mut node = part.node;
        let children: Vec<NodeId> = part.holds.into_iter().map(|one| put(one, nodes)).collect();
        node.set_children(children);
        nodes[id.0 as usize - 1].1 = node;
        id
    }
    let mut nodes = Vec::new();
    let root = part(Role::Window, "App", holds).with(|node| node.set_language("en"));
    let root = put(root, &mut nodes);
    TreeUpdate {
        tree_id: TreeId::ROOT,
        tree: Some(TreeInfo::new(root)),
        nodes,
        focus: root,
    }
}

const fn at(id: u64) -> TreeAddress {
    (TreeId::ROOT, NodeId(id))
}

/// Facts of a window where everything is in order.
fn fine() -> Facts {
    Facts {
        shown: Some(HashMap::new()),
        written: Some(Vec::new()),
        unrouted: Some(Vec::new()),
        covered: Some(Vec::new()),
        unmarked: Some(Vec::new()),
        contrasts: Some(Vec::new()),
        targets: Some(Vec::new()),
        ..Facts::default()
    }
}

fn found(tree: &TreeUpdate, facts: &Facts) -> Vec<String> {
    let report = inspect(TreeId::ROOT, std::slice::from_ref(tree), None, facts, &[]);
    report.findings.iter().map(ToString::to_string).collect()
}

#[test]
fn the_tree_answers_for_names_roles_states_and_places() {
    let slider = |value: Option<f64>| {
        part(Role::Slider, "Zoom", []).with(|node| {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(3.0);
            value.map(|value| node.set_numeric_value(value));
        })
    };
    let option =
        |name| part(Role::ListBoxOption, name, []).with(|node| node.add_action(Action::Click));
    let plain = |holds| part(Role::GenericContainer, "", [holds]);
    let tab = |holds: Vec<Part>| part(Role::Tab, "Notes", holds).used();
    let item = |holds: Vec<Part>| part(Role::MenuItem, "Open", holds).used();
    let menu = |holds: Vec<Part>| part(Role::Menu, "File", holds);
    let row = |cell| part(Role::Row, "", [part(cell, "Ada", [])]);
    let labelled = part(Role::TextInput, "", [])
        .used()
        .with(|node| node.set_labelled_by([NodeId(2)]));

    let fine_ones: Vec<Vec<Part>> = vec![
        vec![
            button("Save"),
            part(Role::Heading, "Notes", []).with(|node| node.set_level(1)),
        ],
        vec![words("Name"), labelled],
        vec![part(Role::Button, "", [words("Save")]).used()],
        vec![slider(Some(1.0))],
        vec![part(
            Role::ListBox,
            "Sizes",
            [part(Role::Group, "Small", [option("S")]), option("M")],
        )],
        vec![part(Role::TabList, "Pages", [plain(tab(vec![]))])],
        vec![menu(vec![
            item(vec![menu(vec![item(vec![])])]),
            part(Role::Splitter, "", []),
        ])],
        vec![part(
            Role::Table,
            "People",
            [part(Role::RowGroup, "", [row(Role::Cell)])],
        )],
        vec![part(
            Role::List,
            "Files",
            [part(Role::ListItem, "", [button("Open")]), words("none")],
        )],
    ];
    for parts in fine_ones {
        let tree = window(parts);
        assert_eq!(found(&tree, &fine()), Vec::<String>::new());
    }

    let faulty: Vec<(Vec<Part>, &str)> = vec![
        (vec![button("")], "name: Button has no name (WCAG 4.1.2)"),
        (
            vec![part(Role::Image, " ", [])],
            "name: Image has no name (WCAG 4.1.2)",
        ),
        (
            vec![part(Role::GenericContainer, "Map", []).used()],
            r#"role: GenericContainer "Map" can be used and has no role (WCAG 4.1.2)"#,
        ),
        (
            vec![slider(None)],
            r#"required-state: Slider "Zoom" doesn't say a value (ARIA 5.2.2)"#,
        ),
        (
            vec![part(Role::Switch, "Wrap", [])],
            r#"required-state: Switch "Wrap" doesn't say whether it is on (ARIA 5.2.2)"#,
        ),
        (
            vec![part(Role::Group, "Sizes", [option("S")])],
            r#"parent: ListBoxOption "S" lies in a Window, not in a ListBox (ARIA 5.2.7)"#,
        ),
        (
            vec![part(Role::Table, "People", [row(Role::Button)])],
            r#"children: Row holds Button "Ada" (ARIA 5.2.6)"#,
        ),
        (
            vec![part(
                Role::List,
                "Files",
                [plain(button("Open")), button("Save")],
            )],
            r#"children: List "Files" holds Button "Open" and 1 more (ARIA 5.2.6)"#,
        ),
        (
            vec![part(
                Role::TabList,
                "Pages",
                [tab(vec![plain(button("Close"))])],
            )],
            r#"nested-control: Tab "Notes" holds Button "Close" (ARIA 5.2.9)"#,
        ),
        (
            vec![menu(vec![item(vec![button("Pin")])])],
            r#"nested-control: MenuItem "Open" holds Button "Pin" (ARIA 5.2.9)"#,
        ),
        (
            vec![part(Role::Main, "", []), part(Role::Main, "", [])],
            "landmark: Main is one of 2 in the window (ARIA banner, contentinfo and main)",
        ),
    ];
    for (parts, wanted) in faulty {
        let tree = window(parts);
        assert_eq!(found(&tree, &fine()), [wanted]);
    }
}

#[test]
fn a_highlighted_item_lies_in_what_its_control_opens() {
    let page = |highlighted: u64| {
        let option = |name| part(Role::ListBoxOption, name, []);
        let list = |name, option| part(Role::ListBox, name, [option]);
        let combo = part(Role::ComboBox, "Size", []).with(|node| {
            node.set_expanded(true);
            node.set_controls([NodeId(3)]);
            node.set_active_descendant(NodeId(highlighted));
        });
        window([
            combo,
            list("Sizes", option("Small")),
            list("Fonts", option("Serif")),
        ])
    };
    assert_eq!(found(&page(4), &fine()), Vec::<String>::new());
    let elsewhere = r#"reference: ComboBox "Size" highlights ListBoxOption "Serif", which isn't in what it controls (ARIA aria-activedescendant)"#;
    assert_eq!(found(&page(6), &fine()), [elsewhere]);
    let nowhere = r#"reference: ComboBox "Size" highlights something that isn't there (ARIA aria-activedescendant)"#;
    assert_eq!(found(&page(9), &fine()), [nowhere]);
}

#[test]
fn the_focus_is_in_the_dialog_on_top() {
    let page = |focus: u64, change: fn(&mut TreeUpdate)| {
        let dialog = |name| part(Role::Dialog, name, [button("Close")]);
        let modal = dialog("Settings").with(Node::set_modal);
        let mut tree = window([button("Open"), dialog("Find"), modal]);
        tree.focus = NodeId(focus);
        change(&mut tree);
        found(&tree, &fine())
    };
    assert_eq!(page(6, |_| {}), Vec::<String>::new());
    assert_eq!(page(5, |_| {}), Vec::<String>::new());
    let outside = r#"focus: Dialog "Settings" is modal, and the focus is outside on Button "Open" (WCAG 2.4.3)"#;
    assert_eq!(page(2, |_| {}), [outside]);
    let hidden = page(2, |tree| tree.nodes[1].1.set_hidden());
    let lost = r#"focus: Window "App" has the focus on something hidden or gone (WCAG 2.4.3)"#;
    assert_eq!(hidden, [lost]);
    let two = page(6, |tree| tree.nodes[2].1.set_modal());
    let both = r#"focus: Dialog "Find" is modal, and so is Dialog "Settings" (WCAG 2.4.3)"#;
    assert_eq!(two, [both]);
}

#[test]
fn words_say_which_language_they_are_in() {
    let mut tree = window([
        button("Save").with(|node| node.set_language("en")),
        words("Bonjour"),
        words("Au revoir"),
    ]);
    assert_eq!(found(&tree, &fine()), Vec::<String>::new());
    tree.nodes[0].1.clear_language();
    let wanted = r#"language: Window "App" and 3 of 4 things with words don't say their language (WCAG 3.1.1)"#;
    assert_eq!(found(&tree, &fine()), [wanted]);
}

#[test]
fn tab_stops_once_in_a_list_and_reaches_every_list() {
    let page = || {
        let tab = |name| part(Role::Tab, name, []).used();
        let close = |name| part(Role::GenericContainer, "", [tab(name), button("Close")]);
        let tabs = part(Role::TabList, "Pages", [close("Notes"), close("Links")]);
        let cell = part(Role::GridCell, "", [button("Open"), button("Remove")]).used();
        let grid = part(Role::Grid, "Files", [part(Role::Row, "", [cell])]);
        window([tabs, grid])
    };
    let stops = |tree: &TreeUpdate, stops: &[u64]| {
        let stops = stops.iter().map(|id| at(*id)).collect();
        let facts = Facts {
            tab_stops: Some(stops),
            ..fine()
        };
        let said = found(tree, &facts).into_iter();
        said.filter(|line| line.starts_with("tab-stop"))
            .collect::<Vec<_>>()
    };
    // The window, the tab list, a wrapper, a tab and its button, the same again, then the grid.
    let (notes, close, links, cell, open, remove) = (4, 5, 7, 11, 12, 13);
    let mut tree = page();
    assert_eq!(stops(&tree, &[notes, close, cell]), Vec::<String>::new());
    assert_eq!(
        stops(&tree, &[notes, links, cell]),
        [r#"tab-stop: TabList "Pages" has 2 Tab stops: Tab "Notes", Tab "Links" (ARIA patterns)"#]
    );
    assert_eq!(
        stops(&tree, &[notes, cell, open]),
        [
            r#"tab-stop: Grid "Files" has 2 Tab stops: GridCell "Open Remove", Button "Open" (ARIA patterns)"#
        ]
    );
    assert_eq!(
        stops(&tree, &[cell]),
        [r#"tab-stop: TabList "Pages" is never reached by Tab (ARIA patterns)"#]
    );
    // Someone has gone into the cell.
    tree.focus = NodeId(open);
    assert_eq!(
        stops(&tree, &[notes, cell, open, remove]),
        Vec::<String>::new()
    );
    // Something else speaks for the list.
    let search = part(Role::ComboBox, "Find", []).with(|node| {
        node.set_expanded(true);
        node.set_controls([NodeId(3)]);
    });
    let option = part(Role::ListBoxOption, "Ada", []).used();
    let tree = window([search, part(Role::ListBox, "Found", [option])]);
    assert_eq!(stops(&tree, &[2]), Vec::<String>::new());
}

#[test]
fn what_the_host_found_is_reported_where_it_is() {
    let tree = window([button("Save as"), button("Close"), words("Faint")]);
    let place = |x, width, height| Target {
        x,
        y: 0.0,
        width,
        height,
        is_exempt: false,
        is_cut: false,
        view: 0,
    };
    let text = |ratio| Contrast {
        of: Seen::Text,
        ratio,
    };
    let mut cases: Vec<(Facts, &str)> = Vec::new();
    let mut case = |change: &dyn Fn(&mut Facts), wanted| {
        let mut facts = fine();
        change(&mut facts);
        cases.push((facts, wanted));
    };
    case(
        &|facts| {
            facts.shown = Some(HashMap::from([
                (at(2), "Save…".into()),
                (at(3), "×".into()),
            ]))
        },
        "",
    );
    case(
        &|facts| facts.shown = Some(HashMap::from([(at(3), " Done ".into())])),
        r#"label-in-name: Button "Close" shows "Done" (WCAG 2.5.3)"#,
    );
    case(
        &|facts| facts.written = Some(vec![(at(2), Written::Unheard("aria-label"))]),
        r#"name-allowed: Button "Save as" has aria-label, and nobody hears it on this role (ARIA 5.2.8.3)"#,
    );
    case(
        &|facts| facts.written = Some(vec![(at(2), Written::Missing("aria-checked"))]),
        r#"required-state: Button "Save as" doesn't write aria-checked (ARIA 5.2.2)"#,
    );
    case(
        &|facts| {
            let id = "hint".into();
            let attribute = "aria-describedby";
            facts.written = Some(vec![(at(2), Written::Dangling { attribute, id })]);
        },
        r#"reference: Button "Save as" names "hint" in aria-describedby, which nothing has (ARIA aria-activedescendant)"#,
    );
    case(
        &|facts| facts.unrouted = Some(vec![(at(3), Action::Click)]),
        r#"route: Button "Close" offers Click, and nothing takes it (Section 508 502.3.11)"#,
    );
    case(
        &|facts| facts.covered = Some(vec![(at(3), "a banner".into())]),
        r#"focus-covered: Button "Close" is hidden by a banner (WCAG 2.4.11)"#,
    );
    case(
        &|facts| facts.unmarked = Some(vec![at(3)]),
        r#"focus-visible: Button "Close" looks the same with the focus (WCAG 2.4.7)"#,
    );
    case(
        &|facts| facts.contrasts = Some(vec![(at(4), text(4.5))]),
        "",
    );
    case(
        &|facts| facts.contrasts = Some(vec![(at(4), text(4.494))]),
        r#"contrast: Label "Faint" has text at 4.49 to 1, under 4.5 (WCAG 1.4.3 and 1.4.11)"#,
    );
    // 20 px wide, with 4 px between them and then without.
    case(
        &|facts| {
            let (one, next) = (place(0.0, 20.0, 30.0), place(24.0, 20.0, 30.0));
            facts.targets = Some(vec![(at(2), one), (at(3), next)]);
        },
        "",
    );
    case(
        &|facts| {
            let (one, next) = (place(0.0, 20.0, 30.0), place(20.0, 40.0, 30.0));
            facts.targets = Some(vec![(at(2), one), (at(3), next)]);
        },
        r#"target-size: Button "Save as" is 20 by 30 px and close to Button "Close" (WCAG 2.5.8)"#,
    );
    // Of one that is partly out of view, the middle isn't where its part is.
    for (is_cut, wanted) in [
        (true, ""),
        (
            false,
            r#"target-size: Button "Save as" is 20 by 30 px and close to Button "Close" (WCAG 2.5.8)"#,
        ),
    ] {
        case(
            &|facts| {
                let part = Target {
                    is_exempt: true,
                    is_cut,
                    ..place(26.0, 4.0, 30.0)
                };
                facts.targets = Some(vec![(at(2), place(0.0, 20.0, 30.0)), (at(3), part)]);
            },
            wanted,
        );
    }
    // What was looked at elsewhere isn't close, and what was looked at twice is found once.
    case(
        &|facts| {
            let (one, next) = (place(0.0, 20.0, 30.0), place(20.0, 40.0, 30.0));
            let further = Target { view: 1, ..next };
            facts.targets = Some(vec![(at(2), one), (at(3), further)]);
        },
        "",
    );
    case(
        &|facts| {
            let (one, next) = (place(0.0, 20.0, 30.0), place(20.0, 40.0, 30.0));
            let again = |target| Target { view: 1, ..target };
            let targets = [(at(2), one), (at(3), next)];
            let again = targets.map(|(at, target)| (at, again(target)));
            facts.targets = Some(targets.into_iter().chain(again).collect());
        },
        r#"target-size: Button "Save as" is 20 by 30 px and close to Button "Close" (WCAG 2.5.8)"#,
    );
    for (facts, wanted) in cases {
        let wanted: Vec<&str> = Some(wanted)
            .filter(|line| !line.is_empty())
            .into_iter()
            .collect();
        assert_eq!(found(&tree, &facts), wanted);
    }
    // What is out of use may be faint, and its label too.
    let mut off = window([part(Role::Group, "Page", [button("Next")])]);
    off.nodes[1].1.set_disabled();
    let faint = |node| Facts {
        contrasts: Some(vec![(at(node), text(1.5))]),
        ..fine()
    };
    assert_eq!(found(&off, &faint(3)), Vec::<String>::new());
    let labelled = |is_off: bool| {
        part(Role::Switch, "", []).used().with(move |node| {
            node.set_labelled_by([NodeId(2)]);
            node.set_toggled(Toggled::False);
            if is_off {
                node.set_disabled();
            }
        })
    };
    let off = window([words("Wrap"), labelled(true)]);
    assert_eq!(found(&off, &faint(2)), Vec::<String>::new());
    let one_on = window([words("Wrap"), labelled(true), labelled(false)]);
    assert_eq!(found(&one_on, &faint(2)).len(), 1);
}

#[test]
fn a_waiver_names_a_rule_a_node_and_a_reason() {
    let tree = window([button(""), part(Role::Switch, "Wrap", []).used()]);
    let facts = Facts {
        keys: HashMap::from([(at(2), "toolbar.pin".into())]),
        ..Facts::default()
    };
    let key = || Excused::Key("toolbar.pin".into());
    let wrap = || Excused::Named(Role::Switch, "Wrap".into());
    let look = |waivers: &[Waiver]| {
        let report = inspect(
            TreeId::ROOT,
            std::slice::from_ref(&tree),
            None,
            &facts,
            waivers,
        );
        let findings: Vec<Rule> = report.findings.iter().map(|one| one.rule).collect();
        let waived: Vec<Rule> = report.waived.iter().map(|(one, _)| one.rule).collect();
        (findings, waived, report.unused.len())
    };
    use Rule::{Name, RequiredState, TargetSize};
    assert_eq!(look(&[]), (vec![Name, RequiredState], vec![], 0));
    let excused = [
        Waiver::new(Name, key(), "the toolbar is drawn by the guest"),
        Waiver::new(RequiredState, wrap(), "until the next landing"),
    ];
    assert_eq!(look(&excused), (vec![], vec![Name, RequiredState], 0));
    let here = [Waiver::new(Name, Excused::At(at(2)), "known")];
    assert_eq!(look(&here), (vec![RequiredState], vec![Name], 0));
    let useless = [
        Waiver::new(Name, key(), " "),
        Waiver::new(TargetSize, key(), "it is small on purpose"),
        Waiver::new(Name, wrap(), "it has one"),
    ];
    assert_eq!(look(&useless), (vec![Name, RequiredState], vec![], 3));
}

#[test]
fn a_part_of_a_window_is_checked_alone() {
    let nameless = || vec![button("")];
    let tree = window([
        part(Role::Group, "Page", nameless()),
        part(Role::Group, "Notes", nameless()),
        button(""),
    ]);
    let waivers = [Waiver::new(Rule::Name, Excused::At(at(3)), "known")];
    let look = |part: Option<TreeAddress>| {
        let trees = std::slice::from_ref(&tree);
        let report = inspect(TreeId::ROOT, trees, part, &fine(), &waivers);
        let findings: Vec<u64> = report.findings.iter().map(|one| one.node.0).collect();
        let excused = (report.waived.len(), report.unused.len());
        (report.nodes, findings, excused)
    };
    assert_eq!(look(None), (6, vec![5, 6], (1, 0)));
    assert_eq!(look(Some(at(2))), (2, vec![], (1, 0)));
    assert_eq!(look(Some(at(4))), (2, vec![5], (0, 1)));
    assert_eq!(look(Some(at(6))), (1, vec![6], (0, 1)));
    assert_eq!(look(Some(at(9))), (0, vec![], (0, 1)));
}

#[test]
fn a_rule_without_facts_is_named() {
    let tree = window([button("Save")]);
    let look = |facts: &Facts| {
        let report = inspect(TreeId::ROOT, std::slice::from_ref(&tree), None, facts, &[]);
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        assert_eq!(report.nodes, 2);
        report.unchecked
    };
    let unknown = [
        Rule::LabelInName,
        Rule::NameAllowed,
        Rule::RequiredState,
        Rule::Reference,
        Rule::TabStop,
        Rule::Route,
        Rule::FocusCovered,
        Rule::FocusVisible,
        Rule::Contrast,
        Rule::TargetSize,
    ];
    assert_eq!(look(&Facts::default()), unknown);
    assert_eq!(look(&fine()), [Rule::TabStop]);
}

#[test]
fn an_unsound_tree_is_read_once() {
    let mut tree = window([button("Save"), part(Role::Group, "Page", [button("Next")])]);
    tree.nodes[2]
        .1
        .set_children(vec![NodeId(1), NodeId(2), NodeId(4), NodeId(9)]);
    let report = inspect(
        TreeId::ROOT,
        std::slice::from_ref(&tree),
        None,
        &fine(),
        &[],
    );
    assert_eq!((report.nodes, report.findings.len()), (4, 0));
    let empty = inspect(TreeId::ROOT, &[], None, &fine(), &[]);
    assert_eq!((empty.nodes, empty.findings.len()), (0, 0));
}

#[test]
fn a_guest_is_read_where_it_is_grafted() {
    let guest_id = crate::tree_id_for_path("conformance/guest");
    let mut guest = window([button("")]);
    guest.tree_id = guest_id;
    guest.focus = NodeId(2);
    let slot = part(Role::Group, "Guest", []).with(|node| node.set_tree_id(guest_id));
    let mut host = window([
        slot,
        part(Role::Switch, "Wrap", []).with(|node| node.set_toggled(Toggled::True)),
    ]);
    host.focus = NodeId(2);
    let report = inspect(TreeId::ROOT, &[host, guest], None, &fine(), &[]);
    let found: Vec<(Rule, TreeId, NodeId)> = report
        .findings
        .iter()
        .map(|one| (one.rule, one.tree, one.node))
        .collect();
    assert_eq!(found, [(Rule::Name, guest_id, NodeId(2))]);
}

#[test]
fn every_rule_has_a_name_of_its_own() {
    for rule in Rule::ALL {
        assert_eq!(Rule::from_token(rule.token()), Some(*rule));
        assert!(!rule.source().is_empty());
    }
    assert_eq!(Rule::from_token("contrasts"), None);
}
