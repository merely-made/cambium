//! The browser's own fields that stand for text fields of every role.
use super::*;
use cambium_rootstock::{LeafRegistry, OwnedLayout, ProducerRegistry, field_use};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDomMut as _;

/// What the page gets for each element of `html`: the kind of field, what it holds and what is
/// said of it.
fn written(html: &str) -> Vec<(Option<FieldKind>, Option<String>, String)> {
    let mut dom = ScriptedDom::new();
    let root = dom.document();
    dom.set_inner_html(root, html);
    let layout = OwnedLayout::new(&dom, &[""], 600.0, 400.0, &[], &Default::default());
    let window = WindowDom::document(&dom);
    let (leaves, producers) = (LeafRegistry::new(), ProducerRegistry::new());
    let projection =
        cambium_rootstock::project_semantics(&window, &layout, &leaves, &producers, None);
    let mut nodes = plan(&projection, 1.0);
    say_uses(&mut nodes, &|id| field_use(&window, id));
    let said = |node: &MirrorNode| {
        let attrs = node.attrs.iter().filter(|(name, _)| *name != "aria-label");
        let attrs: Vec<_> = attrs
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        attrs.join(" ")
    };
    nodes
        .iter()
        .map(|node| (node.field, node.text.clone(), said(node)))
        .collect()
}

#[test]
fn a_text_field_of_any_role_is_a_field_of_the_browser() {
    let line = Some(FieldKind::Line);
    let text = |text: &str| Some(text.to_owned());
    for (html, wanted) in [
        (
            "<div role=searchbox aria-label=Find data-cambium-text-value=map>map</div>",
            (
                line,
                text("map"),
                "role=searchbox inputmode=search enterkeyhint=search",
            ),
        ),
        (
            "<div role=spinbutton aria-label=Width data-cambium-text-value='20 px' \
             aria-valuenow=20 aria-valuemin=0 aria-valuemax=90>20 px</div>",
            (
                line,
                text("20 px"),
                "role=spinbutton aria-valuenow=20 aria-valuemin=0 aria-valuemax=90 \
                 inputmode=decimal",
            ),
        ),
        (
            "<div role=combobox aria-label=Town aria-autocomplete=list aria-expanded=false \
             data-cambium-text-value=Ulm>Ulm</div>",
            (
                line,
                text("Ulm"),
                "role=combobox aria-expanded=false aria-autocomplete=list aria-haspopup=listbox",
            ),
        ),
        (
            "<div role=combobox aria-label=Colour aria-expanded=false tabindex=0>Red</div>",
            (
                None,
                text("Red"),
                "role=combobox aria-expanded=false aria-haspopup=listbox",
            ),
        ),
        (
            "<div role=spinbutton aria-label=Month aria-valuenow=5 aria-valuetext=May></div>",
            (
                None,
                None,
                "role=spinbutton aria-valuenow=5 aria-valuetext=May",
            ),
        ),
    ] {
        let [(field, holds, said)] = &written(html)[..] else {
            panic!("{html}")
        };
        assert_eq!((*field, holds.clone(), said.as_str()), wanted, "{html}");
    }
}

#[test]
fn a_field_says_what_it_asks_for() {
    let said = |more: &str| {
        let html =
            format!("<div role=textbox aria-label=A data-cambium-text-value='' {more}></div>");
        let [(_, _, said)] = &written(&html)[..] else {
            panic!("{html}")
        };
        said.replace("role=textbox", "").trim().to_owned()
    };
    for (more, wanted) in [
        ("", ""),
        ("autocomplete=name", "autocomplete=name"),
        ("autocomplete=email", "inputmode=email autocomplete=email"),
        (
            "autocomplete=tel-national",
            "inputmode=tel autocomplete=tel-national",
        ),
        ("autocomplete=url", "inputmode=url autocomplete=url"),
        (
            "autocomplete=one-time-code",
            "inputmode=numeric autocomplete=one-time-code",
        ),
        ("autocomplete=postal-code", "autocomplete=postal-code"),
        ("autocomplete=anything", ""),
        (
            "autocomplete=new-password data-cambium-secret",
            "autocomplete=new-password",
        ),
    ] {
        assert_eq!(said(more), wanted, "{more}");
    }
}

#[test]
fn a_number_that_may_be_below_zero_keeps_the_keyboard_with_a_minus() {
    let keys = |bounds: &str| {
        let html =
            format!("<div role=spinbutton aria-label=A data-cambium-text-value=1 {bounds}>1</div>");
        written(&html)[0].2.contains("inputmode=decimal")
    };
    assert!(keys("aria-valuemin=0"));
    assert!(!keys("aria-valuemin=-10"));
    assert!(!keys(""), "it has no least number");
}
