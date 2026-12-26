//! How a whole report comes about.
use super::*;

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
        Rule::StateVisible,
        Rule::TargetSize,
        Rule::Reflow,
        Rule::Words,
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
