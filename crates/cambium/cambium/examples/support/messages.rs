//! What tells or asks a person something: bars, a gauge, notices, dialogs and tips.
use cambium::{
    AnswerKind, Band, Dialog, DialogAnswer, DialogEvent, El, FieldSpec, GenetCtx, GenetElement,
    Key, KeyEvent, Meter, NamedKey, Notice, NoticeEvent, Notices, Progress, StatusSeverity,
    TextInput, Tooltip, ValueText, View, button, dialog, el, form_field, lens, map_action, meter,
    notices, progress_bar, tooltip,
};
use genet_scripted_dom::{NodeId, ScriptedDom};

use super::{CatalogRunner, assert_attr, attr, find_id, find_where, node_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Rename,
    Delete,
}

pub struct Messages {
    notices: Notices,
    asked: Option<Asked>,
    name: TextInput,
    answers: Vec<String>,
}

impl Default for Messages {
    fn default() -> Self {
        Self {
            notices: Notices::default(),
            asked: None,
            name: TextInput::new("Moss"),
            answers: Vec::new(),
        }
    }
}

impl Messages {
    fn answer(&mut self, event: DialogEvent) {
        self.asked = None;
        if let DialogEvent::Answer(key) = event {
            self.answers.push(key);
        }
    }
}

fn row<V>(name: &str, shown: V) -> El<V, Messages, ()>
where
    V: View<Messages, (), GenetCtx, Element = GenetElement>,
{
    el("div", shown)
        .attr("id", format!("catalog-message-{name}"))
        .attr("class", "catalog-row")
}

fn answer(key: &str, label: &str, kind: AnswerKind) -> DialogAnswer {
    DialogAnswer::new(key, label, kind)
}

pub fn view(
    state: &mut Messages,
) -> impl View<Messages, (), GenetCtx, Element = GenetElement> + use<> {
    let copied = Progress::new("Copying", Some(3.0), 10.0).with_text("3 of 10 files");
    let filled = Meter::new("Storage", 82.0, 0.0, 100.0)
        .with_text(ValueText::Percent)
        .with_bands([
            Band::new(0.0, "", StatusSeverity::Quiet),
            Band::new(80.0, "nearly full", StatusSeverity::Warning),
        ]);
    let save = button("Save the note", |state: &mut Messages, _| {
        state
            .notices
            .show(Notice::new("saved", "The note is saved."));
    });
    let remove = button("\u{00d7}", |state: &mut Messages, _| {
        state
            .notices
            .show(Notice::new("removed", "The tag is gone.").with_action("Undo"));
    });
    let rename = button("Rename the note", |state: &mut Messages, _| {
        state.asked = Some(Asked::Rename);
    });
    let delete = button("Delete the note", |state: &mut Messages, _| {
        state.asked = Some(Asked::Delete);
    });
    let renaming = (state.asked == Some(Asked::Rename)).then(|| {
        let asks = Dialog::new("A new name").with_answers([
            answer("keep", "Keep the old name", AnswerKind::Cancel),
            answer("rename", "Rename", AnswerKind::Main),
        ]);
        let name = lens(
            |name: &mut TextInput| form_field(name, &FieldSpec::new("Name of the note")),
            |state: &mut Messages| &mut state.name,
        );
        dialog(&asks, name, Messages::answer)
    });
    let deleting = (state.asked == Some(Asked::Delete)).then(|| {
        let asks = Dialog::alert("Delete the note?", "Nobody can bring it back.").with_answers([
            answer("keep", "Keep it", AnswerKind::Cancel),
            answer("delete", "Delete it", AnswerKind::Destructive),
        ]);
        dialog(&asks, (), Messages::answer)
    });
    let told = lens(
        |state: &mut Notices| notices(state),
        |state: &mut Messages| &mut state.notices,
    );
    let told = map_action(told, |state: &mut Messages, event| {
        if let NoticeEvent::Act(key) = event {
            state.answers.push(format!("undo {key}"));
        }
    });
    let class = "catalog-button";
    let buttons = (
        tooltip("Ctrl+S", save.attr("class", class)),
        tooltip(
            Tooltip::new("Remove the tag").naming(),
            remove.attr("class", class),
        ),
        rename.attr("class", class),
        delete.attr("class", class),
    );
    el(
        "section",
        (
            el::<_, Messages, ()>("h2", "Progress and messages").attr("class", "catalog-label"),
            row("copying", progress_bar(&copied)),
            row(
                "waiting",
                progress_bar(&Progress::new("Looking for peers", None, 1.0)),
            ),
            row("storage", meter(&filled)),
            row(
                "buttons",
                el("div", buttons).attr("class", "catalog-buttons"),
            ),
            renaming,
            deleting,
            told,
        ),
    )
    .attr("id", "messages-section")
    .attr("class", "catalog-section")
}

fn with_role(dom: &ScriptedDom, root: NodeId, role: &str) -> Option<NodeId> {
    let section = find_id(dom, root, "messages-section");
    find_where(dom, section, &|dom, node| {
        attr(dom, node, "role") == Some(role)
    })
}

fn saying(dom: &ScriptedDom, root: NodeId, words: &str) -> NodeId {
    let section = find_id(dom, root, "messages-section");
    find_where(dom, section, &|dom, node| node_text(dom, node) == words)
        .unwrap_or_else(|| panic!("a button that says {words}"))
}

pub fn assert_semantics(dom: &ScriptedDom, root: NodeId) {
    let bar = |name: &str, role: &str| {
        let row = find_id(dom, root, &format!("catalog-message-{name}"));
        find_where(dom, row, &|dom, node| attr(dom, node, "role") == Some(role)).expect("a bar")
    };
    let copying = bar("copying", "progressbar");
    assert_attr(dom, copying, "aria-valuenow", "3");
    assert_attr(dom, copying, "aria-valuemax", "10");
    assert_attr(dom, copying, "aria-valuetext", "3 of 10 files");
    assert_eq!(
        attr(dom, bar("waiting", "progressbar"), "aria-valuenow"),
        None
    );
    let storage = bar("storage", "meter");
    assert_attr(dom, storage, "aria-valuetext", "82%, nearly full");

    let tip = |button: NodeId, by: &str| {
        let id = attr(dom, button, by).expect("a tip");
        let tip = find_id(dom, root, id);
        assert_attr(dom, tip, "role", "tooltip");
        node_text(dom, tip)
    };
    assert_eq!(
        tip(saying(dom, root, "Save the note"), "aria-describedby"),
        "Ctrl+S"
    );
    assert_eq!(
        tip(saying(dom, root, "\u{00d7}"), "aria-labelledby"),
        "Remove the tag"
    );
    for role in ["dialog", "alertdialog", "region"] {
        assert!(
            with_role(dom, root, role).is_none(),
            "there is no {role} yet"
        );
    }
}

pub fn run_interactions(runner: &mut CatalogRunner, state: fn(&CatalogRunner) -> &Messages) {
    let root = runner.root();
    let the = |runner: &CatalogRunner, role: &str| with_role(&runner.dom().borrow(), root, role);
    let press = |runner: &mut CatalogRunner, key: NamedKey| {
        runner.dispatch_key(KeyEvent::new(Key::Named(key)));
    };
    let open = |runner: &mut CatalogRunner, words: &str| {
        let button = saying(&runner.dom().borrow(), root, words);
        runner.set_focus(Some(button));
        press(runner, NamedKey::Enter);
        button
    };
    let on = |runner: &CatalogRunner| {
        let node = runner.focus().expect("something has the focus");
        node_text(&runner.dom().borrow(), node)
    };

    let rename = open(runner, "Rename the note");
    let dialog = the(runner, "dialog").expect("a dialog");
    assert_attr(&runner.dom().borrow(), dialog, "aria-modal", "true");
    assert_eq!(on(runner), "Moss", "it starts in the field");
    press(runner, NamedKey::Escape);
    assert_eq!(the(runner, "dialog"), None);
    assert_eq!(runner.focus(), Some(rename), "the focus comes back");

    open(runner, "Delete the note");
    assert!(the(runner, "alertdialog").is_some());
    assert_eq!(on(runner), "Keep it", "it starts on the safe answer");
    press(runner, NamedKey::Enter);
    assert_eq!(state(runner).answers, ["keep"]);

    open(runner, "\u{00d7}");
    assert!(the(runner, "region").is_some());
    let undo = saying(&runner.dom().borrow(), root, "Undo");
    runner.set_focus(Some(undo));
    press(runner, NamedKey::Enter);
    assert_eq!(state(runner).answers, ["keep", "undo removed"]);
    assert_eq!(the(runner, "region"), None);
}
