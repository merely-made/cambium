use genet_scripted_dom::NodeId;

use super::*;
use crate::test_page::{Page, PageView};
use crate::{CommandKind, clickable, lens, map_action};

struct App {
    palette: CommandPalette,
    items: Vec<CommandItem>,
    open: bool,
    heard: Vec<CommandEvent>,
}

/// A button, and the palette over it while it is open.
fn view(app: &App) -> PageView<App> {
    let items = app.items.clone();
    let opener = clickable(el("button", "Commands"), |app: &mut App, _| app.open = true);
    let palette = app.open.then(|| {
        let palette = lens(
            move |palette: &mut CommandPalette| command_palette(palette, &items),
            |app: &mut App| &mut app.palette,
        );
        map_action(palette, |app: &mut App, event| {
            app.open = false;
            app.heard.push(event);
        })
    });
    Box::new(el("div", (opener, palette)))
}

fn items() -> Vec<CommandItem> {
    vec![
        CommandItem::new("Open").disabled_because("There is nothing to open"),
        CommandItem::new("Open folder").with_shortcut("Ctrl+O"),
        CommandItem::separator(),
        CommandItem::new("Edit").with_children([
            CommandItem::new("Copy"),
            CommandItem::separator(),
            CommandItem::new("Copy as").with_children([CommandItem::new("Plain text")]),
        ]),
        CommandItem::new("Copy"),
        CommandItem::new("Export")
            .with_children([CommandItem::new("PDF")])
            .disabled_because("Save it first"),
        CommandItem::check("Show the grid", true),
    ]
}

fn page() -> Page<App> {
    let app = App {
        palette: CommandPalette::new("Commands"),
        items: items(),
        open: false,
        heard: Vec::new(),
    };
    let mut page = Page::new(app, view);
    let opener = page.the("button");
    page.focus(opener);
    page.press(NamedKey::Enter);
    page
}

impl Page<App> {
    fn field(&self) -> NodeId {
        self.the("combobox")
    }

    fn options(&self) -> Vec<String> {
        let options = self.all("option");
        let label = |node: &NodeId| {
            let parts = self.within(*node);
            let is_label =
                |part: &&NodeId| self.attr(**part, "class").as_deref() == Some("command-label");
            self.text(*parts.iter().find(is_label).expect("a label"))
        };
        options.iter().map(label).collect()
    }

    fn pointed(&self) -> String {
        let pointed = self.named_by(self.field(), "aria-activedescendant");
        let options = self.all("option");
        let at = |node: &NodeId| options.iter().position(|option| option == node);
        pointed
            .iter()
            .map(|node| self.options()[at(node).expect("it is an option")].clone())
            .collect()
    }
}

#[test]
fn it_opens_with_the_focus_in_its_field_and_gives_it_back() {
    let mut page = page();
    let field = page.field();
    assert_eq!(page.runner.focus(), Some(field));
    assert_eq!(page.name(field), "Commands");
    assert_eq!(page.name(page.the("dialog")), "Commands");
    assert_eq!(page.named_by(field, "aria-controls"), [page.the("listbox")]);
    assert_eq!(page.attr(field, "aria-expanded").as_deref(), Some("true"));
    assert_eq!(page.runner.tab_stops(), [field], "nothing behind it");
    page.press(NamedKey::Escape);
    assert_eq!(page.state().heard, [CommandEvent::Dismiss]);
    assert_eq!(page.runner.focus(), Some(page.the("button")));
}

#[test]
fn it_lists_what_lies_in_menus_and_says_what_is_out_of_use() {
    let page = page();
    let all = [
        "Open",
        "Open folder",
        "Edit: Copy",
        "Edit: Copy as: Plain text",
        "Copy",
        "Export",
        "Show the grid",
    ];
    assert_eq!(page.options(), all);
    assert_eq!(page.text(page.the("status")), "7 commands");
    let options = page.all("option");
    assert_eq!(page.description(options[5]), "Save it first");
    assert_eq!(
        page.attr(options[6], "aria-checked").as_deref(),
        Some("true")
    );
    assert_eq!(page.pointed(), "Open folder", "the first that can be used");
}

#[test]
fn typing_finds_commands_by_every_word_of_theirs() {
    let mut page = page();
    page.type_in("COPY ed");
    assert_eq!(page.options(), ["Edit: Copy", "Edit: Copy as: Plain text"]);
    assert_eq!(page.pointed(), "Edit: Copy");
    page.press(NamedKey::ArrowDown);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().heard, [CommandEvent::Activate(vec![3, 2, 0])]);
}

#[test]
fn the_field_is_one_for_text_and_the_arrow_keys_go_through_the_list() {
    let mut page = page();
    page.type_in("copy");
    page.press(NamedKey::ArrowUp);
    assert_eq!(page.pointed(), "Copy", "it goes round");
    page.press(NamedKey::Home);
    page.type_in("as ");
    assert_eq!(page.state().palette.text.text(), "as copy");
    assert_eq!(page.pointed(), "Edit: Copy as: Plain text");
    page.type_in("zzz");
    assert!(page.options().is_empty());
    assert_eq!(page.text(page.the("status")), "No commands");
    assert_eq!(
        page.attr(page.field(), "aria-expanded").as_deref(),
        Some("false")
    );
    assert!(
        page.press(NamedKey::Enter),
        "it does nothing behind the palette"
    );
    assert!(page.state().heard.is_empty());
}

#[test]
fn the_highlight_stays_with_its_command_when_the_list_changes() {
    let mut page = page();
    for _ in 0..3 {
        page.press(NamedKey::ArrowDown);
    }
    assert_eq!(page.pointed(), "Copy");
    page.runner.update(|app| {
        app.items.remove(0);
    });
    assert_eq!(page.pointed(), "Copy");
    page.press(NamedKey::Enter);
    assert_eq!(page.state().heard, [CommandEvent::Activate(vec![3])]);
}

#[test]
fn a_press_takes_a_command_and_one_beside_the_palette_closes_it() {
    let mut page = page();
    let options = page.all("option");
    page.click(options[0]);
    assert!(page.state().heard.is_empty(), "it is out of use");
    page.click(options[1]);
    assert_eq!(page.state().heard, [CommandEvent::Activate(vec![1])]);

    let opener = page.the("button");
    page.click(opener);
    let dialog = page.the("dialog");
    let backdrop = page.within(page.runner.root()).into_iter().find(|node| {
        page.attr(*node, "class").as_deref() == Some("dialog-backdrop") && *node != dialog
    });
    page.click(backdrop.expect("something that keeps presses away"));
    assert_eq!(page.state().heard.last(), Some(&CommandEvent::Dismiss));
}

#[test]
fn a_request_to_close_the_list_closes_the_palette() {
    let mut page = page();
    let field = page.field();
    for expanded in [true, false] {
        page.runner
            .dispatch_operation(field, ExpandEvent { expanded });
    }
    assert_eq!(page.state().heard, [CommandEvent::Dismiss]);
}

#[test]
fn check_items_are_chosen_like_the_others() {
    let mut page = page();
    page.type_in("grid");
    let CommandKind::Check(on) = page.state().items[6].kind else {
        panic!("it is one");
    };
    assert!(on);
    page.press(NamedKey::Enter);
    assert_eq!(page.state().heard, [CommandEvent::Activate(vec![6])]);
}
