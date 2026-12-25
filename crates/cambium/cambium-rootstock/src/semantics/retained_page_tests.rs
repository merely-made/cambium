//! What a page says beyond its controls, in the whole tree and in the patched one alike:
//! `Table::frame` compares the two.
use super::tests::{Table, name};
use super::*;
use crate::WindowDom;
use crate::window_dom::WindowMember;
use accesskit::{Node, Role};
use layout_dom_api::{LayoutDomMut, LocalName, Namespace};

const SHEET: &str = "
    .shown { display: block; height: 40px; overflow: auto; }
    .narrow { display: block; width: 60px; font-size: 10px; }
    .tall { display: block; height: 400px; }";

impl Table {
    fn with_id(&self, wanted: &str) -> NodeId {
        let page = WindowDom::document(&self.dom);
        let (none, id) = (Namespace::from(""), LocalName::from("id"));
        page.members()
            .map(WindowMember::node)
            .find(|node| page.attribute(*node, &none, &id) == Some(wanted))
            .expect("the page has it")
    }

    fn published(&self, wanted: &str) -> &Node {
        let id = A11yNodeId(self.dom.opaque_id(self.with_id(wanted)));
        &self.retained.projection.tree.nodes[self.retained.index[&id]].1
    }

    /// The words that stand by themselves, and the top of each.
    fn words(&self) -> Vec<(&str, f64)> {
        let nodes = self.retained.projection.tree.nodes.iter();
        let words = nodes.filter(|(_, node)| node.role() == Role::Label);
        let mut words: Vec<_> = words
            .map(|(id, node)| {
                let place = self.retained.absolute[id].expect("words are painted somewhere");
                (node.value().expect("they say something"), place.y0)
            })
            .collect();
        words.sort_by(|a, b| a.1.total_cmp(&b.1));
        words
    }
}

#[test]
fn words_in_a_plain_box_are_read_where_they_are_painted() {
    let mut page = Table::page(
        r#"<main><div class="shown" id="box"><div id="first">One <b>line</b></div>
        <div id="second">Two <button>Go</button></div><div class="tall"></div></div></main>"#,
        SHEET,
    );
    let top = |page: &Table, id: &str| {
        let view = WindowDom::document(&page.dom);
        let place = page.layout.painted_rect(&view, page.with_id(id));
        f64::from(place.unwrap().1)
    };
    let (first, second) = (top(&page, "first"), top(&page, "second"));
    assert_eq!(page.words()[0], ("One line", first));
    assert_eq!(page.words()[1].0, "Two");
    let below = page.words()[1].1 - second;

    let shown = page.with_id("box");
    let view = WindowDom::document(&page.dom);
    let scrolled = HashMap::from([(shown, (0.0, 30.0))]);
    page.layout.set_element_scroll(&view, scrolled);
    let changes = page.frame().expect("a scroll patches");
    assert!(changes.added.is_empty() && changes.removed.is_empty());
    assert_eq!(top(&page, "first"), first - 30.0);
    assert_eq!(
        page.words(),
        [("One line", first - 30.0), ("Two", second - 30.0 + below)]
    );
}

#[test]
fn a_link_over_several_lines_has_its_whole_place() {
    let page = Table::page(
        r##"<p class="narrow">See <a id="link" href="#x">the notes on tides and moons</a></p>"##,
        SHEET,
    );
    let view = WindowDom::document(&page.dom);
    let id = A11yNodeId(page.dom.opaque_id(page.with_id("link")));
    let whole = page.retained.absolute[&id].unwrap();
    let first = page.layout.painted_rect(&view, page.with_id("link"));
    let (_, y, _, line) = first.unwrap();
    assert_eq!(whole.y0, f64::from(y));
    assert!(whole.height() >= 3.0 * f64::from(line), "{whole:?}");
    assert_eq!(whole.x0, 0.0, "the second line begins further left");
}

/// Line breaks between a link and the blocks in it leave it without a box of its own.
#[test]
fn a_link_like_a_card_has_the_place_of_what_it_holds() {
    let mut page = Table::page(
        "<div class=\"shown\" id=\"box\"><div class=\"tall\"></div>\n<a id=\"card\" href=\"#x\">\n\
         <div id=\"title\">Tides</div>\n<p id=\"text\">And moons</p>\n</a>\n</div>",
        SHEET,
    );
    let place = |page: &Table, id: &str| {
        let id = A11yNodeId(page.dom.opaque_id(page.with_id(id)));
        page.retained.absolute[&id].expect("it has a place")
    };
    assert_eq!(page.published("card").label(), Some("Tides And moons"));
    for by in [0.0, 30.0] {
        let shown = page.with_id("box");
        page.layout
            .set_element_scroll(&WindowDom::document(&page.dom), [(shown, (0.0, by))].into());
        page.frame();
        let [card, title, text] = ["card", "title", "text"].map(|id| place(&page, id));
        assert_eq!(card, title.union(text), "scrolled by {by}");
    }
}

fn list(options: usize) -> String {
    let option = |n| format!(r#"<div role="option" id="option-{n}">Choice {n}</div>"#);
    let options: String = (1..=options).map(option).collect();
    format!(r#"<div role="listbox" id="list" aria-label="Choices">{options}</div>"#)
}

#[test]
fn an_open_select_box_reads_out_where_it_is() {
    let mut page = Table::page(
        r#"<div id="box" role="combobox" tabindex="0" aria-label="Choice" aria-haspopup="listbox"
        aria-expanded="false">Choice 2</div><div id="popup"></div>"#,
        SHEET,
    );
    let (select, popup) = (page.with_id("box"), page.with_id("popup"));
    page.focus = Some(page.dom.opaque_id(select));
    page.frame();
    assert!(page.published("box").controls().is_empty());

    page.dom.set_inner_html(popup, &list(12));
    for (attribute, value) in [
        ("aria-expanded", "true"),
        ("aria-controls", "list"),
        ("aria-activedescendant", "option-3"),
    ] {
        page.dom.set_attribute(select, name(attribute), value);
    }
    let changes = page.frame().expect("opening it patches");
    assert_eq!(changes.added.len(), 13, "{changes:?}");
    let id = |page: &Table, id: &str| A11yNodeId(page.dom.opaque_id(page.with_id(id)));
    let node = page.published("box");
    assert_eq!(
        (node.value(), node.is_expanded()),
        (Some("Choice 2"), Some(true))
    );
    assert_eq!(node.controls(), [id(&page, "list")]);
    assert_eq!(node.active_descendant(), Some(id(&page, "option-3")));
    assert_eq!(page.published("option-3").position_in_set(), Some(2));
    assert_eq!(page.published("list").size_of_set(), Some(12));

    let next = name("aria-activedescendant");
    page.dom.set_attribute(select, next, "option-4");
    let changes = page.frame().expect("going on in it patches");
    assert_eq!(changes.changed, [id(&page, "box")]);

    // The box still names the list that is gone.
    let list = page.with_id("list");
    page.dom.remove(list);
    let changes = page.frame().expect("closing it patches");
    assert_eq!(changes.removed.len(), 13);
    assert!(changes.changed.contains(&id(&page, "box")), "{changes:?}");
    let node = page.published("box");
    assert!(node.controls().is_empty());
    assert_eq!(node.active_descendant(), None);
}

#[test]
fn a_message_that_appears_is_announced() {
    let mut page = Table::page(
        r#"<div id="saved" role="status"></div><div id="here"></div>"#,
        SHEET,
    );
    let saved = page.with_id("saved");
    let text = page.dom.create_text("Saved");
    page.dom.append_child(saved, text);
    page.frame().expect("a message patches");
    let node = page.published("saved");
    assert_eq!(node.label(), Some("Saved"));
    assert_eq!(node.live(), Some(accesskit::Live::Polite));
    assert!(node.is_live_atomic());

    let here = page.with_id("here");
    let alert = page.dom.create_element(name("div"));
    page.dom.set_attribute(alert, name("role"), "alert");
    page.dom.set_attribute(alert, name("id"), "alert");
    let text = page.dom.create_text("Disk full");
    page.dom.append_child(alert, text);
    page.dom.append_child(here, alert);
    let changes = page.frame().expect("an alert patches");
    assert_eq!(changes.added.len(), 1);
    let node = page.published("alert");
    assert_eq!(node.label(), Some("Disk full"));
    assert_eq!(node.live(), Some(accesskit::Live::Assertive));
}

#[test]
fn an_app_says_its_language_on_its_outermost_element() {
    let page = Table::page(
        r#"<div id="app" lang="de"><button id="save">Sichern</button><i id="name" lang="en">Save</i></div>"#,
        SHEET,
    );
    let said = ["app", "save", "name"].map(|id| page.published(id).language());
    assert_eq!(said, [Some("de"), None, Some("en")]);
}
