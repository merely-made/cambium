use super::*;
use crate::test_page::{Page, PageView};
use crate::{NamedKey, button, el};
use genet_scripted_dom::NodeId;

struct Tools {
    words: &'static str,
    names: bool,
    note: bool,
    built: std::cell::Cell<usize>,
}

const TOOLS: Tools = Tools {
    words: "Writes it to disk",
    names: false,
    note: true,
    built: std::cell::Cell::new(0),
};

fn view(tools: &Tools) -> PageView<Tools> {
    tools.built.set(tools.built.get() + 1);
    let mut save = button("Save", |_: &mut Tools, _| {});
    if tools.note {
        save = save.attr("aria-describedby", part("note"));
    }
    let tip = Tooltip {
        names: tools.names,
        ..Tooltip::new(tools.words)
    };
    let open = button("Open", |_: &mut Tools, _| {});
    let note = el("p", "Saved a minute ago").attr("id", part("note"));
    let tools = el(
        "div",
        (tooltip(tip, save), tooltip("Reads one", open), note),
    );
    Box::new(with_ids(tools))
}

fn shown(page: &Page<Tools>) -> Vec<String> {
    let nodes = page.within(page.runner.root()).into_iter();
    let shown = nodes.filter(|&node| page.attr(node, SHOWS_ATTRIBUTE).is_some());
    shown.map(|node| page.text(node)).collect()
}

fn rest_on(page: &mut Page<Tools>, node: NodeId) {
    page.runner.pointer_over(Some(node));
    for wake in page.runner.take_wakes() {
        page.runner.dispatch_wake(wake.id);
    }
}

#[test]
fn a_tip_is_spoken_at_any_time_beside_what_else_describes_the_control() {
    let mut page = Page::new(TOOLS, view);
    let save = page.find("button", "Save");
    assert_eq!(
        page.description(save),
        "Saved a minute ago Writes it to disk"
    );
    assert_eq!(page.description(page.find("button", "Open")), "Reads one");

    page.runner
        .update(|tools| tools.words = "Writes over the file");
    assert_eq!(
        page.description(save),
        "Saved a minute ago Writes over the file"
    );
    page.runner.update(|tools| tools.note = false);
    assert_eq!(page.description(save), "Writes over the file");
    page.runner.update(|tools| tools.note = true);
    assert_eq!(
        page.description(save),
        "Saved a minute ago Writes over the file"
    );
    page.runner.update(|tools| tools.words = "");
    assert_eq!(page.description(save), "Saved a minute ago");
    assert_eq!(page.all("tooltip").len(), 1);
    page.runner.update(|tools| tools.note = false);
    assert_eq!(page.attr(save, "aria-describedby"), None);
}

#[test]
fn a_tip_can_be_the_name() {
    let mut page = Page::new(TOOLS, view);
    page.runner.update(|tools| tools.names = true);
    let save = page.find("button", "Writes it to disk");
    assert_eq!(page.description(save), "Saved a minute ago");
    page.runner.update(|tools| tools.names = false);
    assert_eq!(page.name(save), "Save");
}

#[test]
fn a_tip_shows_for_the_pointer_and_for_the_keyboard_without_the_app() {
    let mut page = Page::new(TOOLS, view);
    let [save, open] = ["Save", "Open"].map(|name| page.find("button", name));
    let built = page.state().built.get();
    assert!(shown(&page).is_empty());

    page.runner.pointer_over(Some(save));
    assert!(shown(&page).is_empty(), "not at once");
    let wake = page.runner.take_wakes()[0];
    page.runner.dispatch_wake(wake.id);
    assert!(
        page.runner.outcome().was_taken(),
        "there is something new to paint"
    );
    assert_eq!(shown(&page), ["SaveWrites it to disk"]);
    rest_on(&mut page, open);
    assert_eq!(shown(&page), ["OpenReads one"]);
    page.press(NamedKey::Escape);
    assert!(shown(&page).is_empty());
    page.runner.pointer_over(None);
    assert_eq!(page.state().built.get(), built, "it needs no rebuild");

    page.press(NamedKey::Tab);
    assert_eq!(page.runner.focus(), Some(save));
    assert_eq!(shown(&page), ["SaveWrites it to disk"]);
    page.press(NamedKey::Tab);
    assert_eq!(shown(&page), ["OpenReads one"]);
    page.click(open);
    assert!(shown(&page).is_empty(), "a press puts it away");
}
