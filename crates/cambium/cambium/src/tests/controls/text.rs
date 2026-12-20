use super::*;

#[test]
fn text_field_edits_its_own_buffer() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &TextInput| text_field(s),
        TextInput::default(),
    );
    let root = runner.root();

    let input = {
        let d = dom.borrow();
        find_textbox(&d, root).expect("the field renders a textbox")
    };

    runner.set_focus(Some(input));
    type_hi_y(&mut runner);

    assert_eq!(runner.state().text(), "hi y", "the field edited its buffer");
    assert_eq!(
        runner.state().caret(),
        4,
        "caret sits at the end after typing"
    );
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "hi y",
        "the rendered children match the clean buffer"
    );
    assert_eq!(
        dom.borrow().attribute(
            input,
            &Namespace::from(""),
            &LocalName::from("data-cambium-text-value")
        ),
        Some("hi y"),
        "the semantic value contains committed text"
    );
}

#[test]
fn text_field_caret_moves_and_edits() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &TextInput| text_field(s),
        TextInput::default(),
    );
    let input = {
        let d = dom.borrow();
        find_textbox(&d, runner.root()).expect("a textbox")
    };
    runner.set_focus(Some(input));

    runner.key(ch("h"));
    runner.key(ch("i"));
    runner.key(named(NamedKey::ArrowLeft));
    runner.key(ch("X"));
    assert_eq!(runner.state().text(), "hXi");
    assert_eq!(runner.state().caret(), 2, "caret after the inserted X");
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "hXi",
        "DOM text is the clean buffer; the caret is painted, not in the text"
    );

    runner.key(named(NamedKey::ArrowLeft));
    runner.key(named(NamedKey::ArrowLeft));
    runner.key(named(NamedKey::Delete));
    assert_eq!(runner.state().text(), "Xi");
    assert_eq!(runner.state().caret(), 0);

    runner.key(named(NamedKey::ArrowRight));
    runner.key(named(NamedKey::Backspace));
    assert_eq!(runner.state().text(), "i");
    assert_eq!(runner.state().caret(), 0, "caret back at the start");
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "i",
        "DOM text is the clean buffer"
    );
}

#[test]
fn text_input_edits_are_char_correct() {
    let mut t = TextInput::new("aé");
    assert_eq!(t.caret(), 2);
    t.move_left(false);
    t.insert_str("X");
    assert_eq!(t.text(), "aXé");
    assert_eq!(t.caret(), 2);
    t.backspace();
    assert_eq!(t.text(), "aé");
    t.delete();
    assert_eq!(t.text(), "a");
    assert_eq!(t.caret(), 1);
    assert_eq!(t.display(), "a|");
}

#[test]
fn text_field_composes_under_lens() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |_f: &Form| {
            el::<_, Form, ()>(
                "div",
                lens(
                    |s: &mut TextInput| text_field(s),
                    |f: &mut Form| &mut f.name,
                ),
            )
        },
        Form {
            name: TextInput::default(),
            other: "untouched".to_string(),
        },
    );
    let root = runner.root();

    let input = {
        let d = dom.borrow();
        find_textbox(&d, root).expect("the field renders a textbox")
    };

    runner.set_focus(Some(input));
    type_hi_y(&mut runner);

    assert_eq!(
        runner.state().name.text(),
        "hi y",
        "only the lensed field changed"
    );
    assert_eq!(
        runner.state().other,
        "untouched",
        "the sibling field must be untouched"
    );
    assert_eq!(
        text_child(&dom.borrow(), input).as_deref(),
        Some("hi y"),
        "the rebuild reflected edits into the lensed field's rendered text"
    );
}

#[test]
fn text_field_home_end_move_caret() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &TextInput| text_field(s),
        TextInput::default(),
    );
    let input = {
        let d = dom.borrow();
        find_textbox(&d, runner.root()).expect("a textbox")
    };
    runner.set_focus(Some(input));

    runner.key(ch("a"));
    runner.key(ch("b"));
    runner.key(ch("c"));
    runner.key(named(NamedKey::Home));
    assert_eq!(runner.state().caret(), 0, "Home jumps to the start");
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "abc",
        "Home moves the caret, not the buffer text"
    );

    runner.key(named(NamedKey::End));
    assert_eq!(runner.state().caret(), 3, "End jumps to the end");
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "abc",
        "End moves the caret, not the buffer text"
    );
}

#[test]
fn textinput_line_navigation() {
    use crate::TextInput;
    let mut t = TextInput::new("abc\nde\nfghi");
    assert_eq!(t.caret(), 11, "new() puts the caret at the end");
    t.move_up(false);
    assert_eq!(
        t.caret(),
        6,
        "up: goal col 4 clamps to end of 'de' (offset 6)"
    );
    t.move_up(false);
    assert_eq!(
        t.caret(),
        3,
        "up: sticky goal col 4 clamps to end of 'abc' (offset 3)"
    );
    t.move_down(false);
    assert_eq!(
        t.caret(),
        6,
        "down: sticky goal col 4 clamps to end of 'de' (offset 6)"
    );
    t.home_line(false);
    assert_eq!(
        t.caret(),
        4,
        "home: start of 'de' (offset 4); resets the goal column"
    );
    t.end_line(false);
    assert_eq!(t.caret(), 6, "end: end of 'de' (offset 6)");
}

#[test]
fn textinput_preedit_renders_inline() {
    use crate::TextInput;
    let mut t = TextInput::new("ab");
    t.move_left(false);
    t.set_preedit("XY");
    assert_eq!(t.render_text(), "aXYb", "preedit spliced at the caret");
    assert_eq!(t.text(), "ab", "buffer stays clean (preedit not committed)");
    assert_eq!(t.caret_byte_in_render(), 3);

    t.clear_preedit();
    assert_eq!(t.render_text(), "ab", "cleared preedit → plain buffer");
    assert_eq!(t.caret_byte_in_render(), 1);
}

#[test]
fn textinput_ghost_is_uncommitted_until_accepted() {
    use crate::TextInput;
    let mut t = TextInput::new(">ros");
    t.set_ghost("ter");
    assert_eq!(t.ghost(), "ter");
    assert_eq!(t.text(), ">ros", "ghost is not in the committed buffer");
    assert_eq!(
        t.render_text(),
        ">ros",
        "ghost is not in the rendered (caret) text"
    );
    assert_eq!(
        t.caret_byte_in_render(),
        4,
        "the caret sits before the ghost"
    );

    t.accept_ghost();
    assert_eq!(t.text(), ">roster");
    assert_eq!(t.ghost(), "", "ghost cleared after accept");
    assert_eq!(t.caret(), 7, "caret moved to the new end");

    t.accept_ghost();
    assert_eq!(t.text(), ">roster");
}

#[test]
fn textinput_select_all_covers_the_buffer() {
    use crate::TextInput;
    let mut t = TextInput::new("hello");
    t.move_left(false);
    assert!(!t.has_selection());
    t.select_all();
    assert!(t.has_selection());
    assert_eq!(t.selection(), (0, 5));
    assert_eq!(t.selected_text(), "hello");
}

#[test]
fn text_input_selection_model() {
    let mut t = TextInput::new("hello");
    assert!(!t.has_selection());
    assert_eq!(t.selected_text(), "", "no selection → empty");
    t.home(false);
    t.end(true);
    assert!(t.has_selection());
    assert_eq!(t.selection(), (0, 5));
    assert_eq!(t.selected_text(), "hello");
    t.insert_str("X");
    assert_eq!(t.text(), "X");
    assert_eq!(t.caret(), 1);
    assert!(!t.has_selection());

    let mut t = TextInput::new("abcd");
    t.home(false);
    t.move_right(false);
    t.move_right(true);
    t.move_right(true);
    assert_eq!(t.selection(), (1, 3));
    assert_eq!(t.selected_text(), "bc");
    t.backspace();
    assert_eq!(t.text(), "ad");
    assert_eq!(t.caret(), 1);
    assert!(!t.has_selection());

    let mut t = TextInput::new("abc");
    t.move_left(true);
    t.move_left(true);
    assert_eq!(t.selection(), (1, 3));
    t.move_left(false);
    assert!(!t.has_selection());
    assert_eq!(t.caret(), 1);
}

#[test]
fn text_field_keyboard_selection_replaces() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &TextInput| text_field(s),
        TextInput::default(),
    );
    let input = {
        let d = dom.borrow();
        find_textbox(&d, runner.root()).expect("a textbox")
    };
    runner.set_focus(Some(input));

    runner.key(ch("a"));
    runner.key(ch("b"));
    runner.key(ch("c"));
    runner.key(shift_named(NamedKey::ArrowLeft));
    runner.key(shift_named(NamedKey::ArrowLeft));
    assert!(runner.state().has_selection());
    assert_eq!(runner.state().selection(), (1, 3));

    runner.key(ch("X"));
    assert_eq!(runner.state().text(), "aX");
    assert!(!runner.state().has_selection());
    assert_eq!(
        field_text(&dom.borrow(), runner.root()),
        "aX",
        "DOM text is the clean buffer after the replace"
    );
}
