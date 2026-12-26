use super::*;

#[test]
fn checkbox_toggles_and_reflects_state() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner =
        GenetAppRunner::<_, _, _, ()>::new(dom.clone(), |c: &bool| checkbox("Wrap", *c), false);
    let cb = runner.root();
    assert_eq!(
        attr(&dom.borrow(), cb, "aria-label").as_deref(),
        Some("Wrap")
    );

    assert_eq!(runner.state(), &false);
    assert_eq!(
        attr(&dom.borrow(), cb, "aria-checked").as_deref(),
        Some("false")
    );
    assert_eq!(
        attr(&dom.borrow(), cb, "class").as_deref(),
        Some("checkbox")
    );

    runner.dispatch_click(cb, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state(), &true);
    assert_eq!(
        attr(&dom.borrow(), cb, "aria-checked").as_deref(),
        Some("true")
    );
    assert_eq!(
        attr(&dom.borrow(), cb, "class").as_deref(),
        Some("checkbox checked")
    );

    runner.dispatch_click(cb, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state(), &false);

    runner.set_focus(Some(cb));
    runner.dispatch_key(named(NamedKey::Enter));
    assert_eq!(runner.state(), &false, "Enter does not toggle a checkbox");
    runner.dispatch_key(named(NamedKey::Space));
    assert!(*runner.state(), "Space toggles a checkbox");
}

#[test]
fn select_opens_picks_and_closes() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let opts = ["red", "green", "blue"];
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        move |s: &SelectState| select(s, &opts),
        SelectState::new(0),
    );
    let root = runner.root();

    assert_eq!(runner.state().selected, 0);
    assert!(!runner.state().open);
    assert_eq!(
        dom.borrow().dom_children(root).count(),
        1,
        "closed: box only"
    );

    let box_node = dom.borrow().dom_children(root).next().expect("box");
    runner.dispatch_click(box_node, PointerClick::at((0.0, 0.0)));
    assert!(runner.state().open, "clicking the box opens the list");
    assert_eq!(
        dom.borrow().dom_children(root).count(),
        2,
        "open: box + list"
    );

    let opt1 = {
        let dom = dom.borrow();
        let list = dom.dom_children(root).nth(1).expect("list");
        dom.dom_children(list).nth(1).expect("second option")
    };
    runner.dispatch_click(opt1, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().selected, 1, "picking option 1 selects it");
    assert!(!runner.state().open, "picking an option closes the list");
    assert_eq!(
        dom.borrow().dom_children(root).count(),
        1,
        "closed again: box only"
    );

    let box_node = dom.borrow().dom_children(root).next().expect("box");
    assert_eq!(
        text_child(&dom.borrow(), box_node).as_deref(),
        Some("green")
    );

    runner.set_focus(Some(box_node));
    runner.dispatch_key(named(NamedKey::ArrowDown));
    assert_eq!(runner.state().selected, 1);
    assert!(runner.state().open, "ArrowDown opens the list");
    runner.dispatch_key(named(NamedKey::Escape));
    assert!(!runner.state().open, "Escape closes the list");
}

#[test]
fn radio_group_selects_one() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let opts = ["a", "b", "c"];
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        move |s: &RadioGroup| radio_group(s, &opts),
        RadioGroup::new(0),
    );
    let root = runner.root();
    assert_eq!(runner.state().selected, 0);

    let opt2 = {
        dom.borrow()
            .dom_children(root)
            .nth(2)
            .expect("third option")
    };
    runner.dispatch_click(opt2, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().selected, 2, "clicking option 2 selects it");

    let opt0 = dom
        .borrow()
        .dom_children(root)
        .next()
        .expect("first option");
    let opt2 = dom
        .borrow()
        .dom_children(root)
        .nth(2)
        .expect("third option");
    assert_eq!(
        attr(&dom.borrow(), opt2, "aria-checked").as_deref(),
        Some("true")
    );
    assert_eq!(
        attr(&dom.borrow(), opt0, "aria-checked").as_deref(),
        Some("false")
    );

    assert_eq!(attr(&dom.borrow(), opt2, "tabindex").as_deref(), Some("0"));
    assert_eq!(attr(&dom.borrow(), opt0, "tabindex").as_deref(), Some("-1"));
    runner.set_focus(Some(opt2));
    runner.dispatch_key(named(NamedKey::ArrowRight));
    assert_eq!(runner.state().selected, 0, "radio arrows wrap and select");
    assert_eq!(runner.focus(), Some(opt0));
    assert!(
        runner.default_prevented(),
        "the radio component consumes navigation"
    );

    runner.dispatch_key(named(NamedKey::End));
    assert_eq!(
        runner.state().selected,
        2,
        "End remains a Cambium extension"
    );
    assert_eq!(runner.focus(), Some(opt2));
    runner.dispatch_key(named(NamedKey::Space));
    assert_eq!(runner.state().selected, 2, "Space checks the focused radio");
    assert!(
        runner.default_prevented(),
        "the radio component consumes Space"
    );

    let opt1 = dom
        .borrow()
        .dom_children(root)
        .nth(1)
        .expect("second option");
    runner.set_focus(Some(opt1));
    runner.dispatch_key(named(NamedKey::Space));
    assert_eq!(
        runner.state().selected,
        1,
        "Space checks the focused, previously unselected radio"
    );
    runner.set_focus(Some(opt0));
    runner.dispatch_key(named(NamedKey::ArrowLeft));
    assert_eq!(
        runner.state().selected,
        2,
        "Arrow navigation starts from the focused radio"
    );
    assert_eq!(runner.focus(), Some(opt2));

    runner.set_focus(None);
    runner.update(|state| state.selected = 1);
    assert_eq!(runner.state().selected, 1);
    assert_eq!(runner.focus(), None);
}

#[test]
fn radio_options_skip_disabled_and_draw_a_separate_indicator() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &RadioGroup| {
            radio_options(
                s,
                &[
                    RadioOption::new("Auto"),
                    RadioOption::new("Reader")
                        .disabled(true)
                        .with_attr("data-id", "reader"),
                    RadioOption::new("Genet"),
                    RadioOption::new("Servo").disabled(true),
                ],
            )
        },
        RadioGroup::new(0),
    );
    let root = runner.root();
    let option = |i: usize| dom.borrow().dom_children(root).nth(i).expect("option");
    let (auto, reader, genet, servo) = (option(0), option(1), option(2), option(3));

    assert_eq!(
        attr(&dom.borrow(), reader, "aria-disabled").as_deref(),
        Some("true")
    );
    assert_eq!(
        attr(&dom.borrow(), reader, "class").as_deref(),
        Some("radio disabled")
    );
    assert_eq!(
        attr(&dom.borrow(), reader, "data-id").as_deref(),
        Some("reader")
    );
    assert_eq!(
        attr(&dom.borrow(), reader, "aria-label").as_deref(),
        Some("Reader")
    );
    assert_eq!(
        attr(&dom.borrow(), auto, "class").as_deref(),
        Some("radio selected")
    );
    assert_eq!(
        attr(&dom.borrow(), reader, "tabindex").as_deref(),
        Some("-1")
    );
    assert_eq!(attr(&dom.borrow(), auto, "tabindex").as_deref(), Some("0"));

    let parts: Vec<_> = dom.borrow().dom_children(genet).collect();
    assert_eq!(parts.len(), 2, "indicator and label are separate nodes");
    assert_eq!(
        attr(&dom.borrow(), parts[0], "class").as_deref(),
        Some("radio-indicator")
    );
    let label = dom
        .borrow()
        .dom_children(parts[1])
        .next()
        .expect("label text");
    assert_eq!(dom.borrow().text(label).as_deref(), Some("Genet"));

    runner.dispatch_click(reader, PointerClick::at((0.0, 0.0)));
    runner.dispatch_click(servo, PointerClick::at((0.0, 0.0)));
    assert_eq!(runner.state().selected, 0, "disabled options ignore clicks");

    runner.set_focus(Some(auto));
    runner.dispatch_key(named(NamedKey::ArrowRight));
    assert_eq!(runner.state().selected, 2, "arrows skip disabled options");
    assert_eq!(runner.focus(), Some(genet));
    runner.dispatch_key(named(NamedKey::End));
    assert_eq!(
        runner.state().selected,
        2,
        "End stops at the last enabled option"
    );
    runner.dispatch_key(named(NamedKey::Home));
    assert_eq!(
        runner.state().selected,
        0,
        "Home goes to the first enabled option"
    );
    runner.set_focus(Some(reader));
    runner.dispatch_key(named(NamedKey::Space));
    assert_eq!(
        runner.state().selected,
        0,
        "a disabled option cannot be activated"
    );
}

#[test]
fn radio_options_keep_a_disabled_selection_but_move_the_tab_stop() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |s: &RadioGroup| {
            radio_options(
                s,
                &[RadioOption::new("a"), RadioOption::new("b").disabled(true)],
            )
        },
        RadioGroup::new(1),
    );
    let root = runner.root();
    let b = dom.borrow().dom_children(root).nth(1).expect("b");
    let a = dom.borrow().dom_children(root).next().expect("a");
    assert_eq!(
        attr(&dom.borrow(), b, "aria-checked").as_deref(),
        Some("true")
    );
    assert_eq!(attr(&dom.borrow(), b, "tabindex").as_deref(), Some("-1"));
    assert_eq!(attr(&dom.borrow(), a, "tabindex").as_deref(), Some("0"));
}

#[test]
fn checkbox_mark_is_a_child_and_disabled_is_inert() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |c: &bool| checkbox("Wrap", *c).disabled(true),
        true,
    );
    let cb = runner.root();
    runner.dispatch_click(cb, PointerClick::at((0.0, 0.0)));
    runner.set_focus(Some(cb));
    runner.dispatch_key(named(NamedKey::Space));
    assert!(*runner.state(), "neither the mouse nor a key turns it over");
    assert!(runner.tab_stops().is_empty());
    assert_eq!(
        attr(&dom.borrow(), cb, "aria-disabled").as_deref(),
        Some("true")
    );
    assert_eq!(
        attr(&dom.borrow(), cb, "class").as_deref(),
        Some("checkbox checked")
    );
    let mut drawn = cb;
    for class in ["control-frame", "control-mark"] {
        drawn = dom.borrow().dom_children(drawn).next().expect(class);
        assert_eq!(attr(&dom.borrow(), drawn, "class").as_deref(), Some(class));
    }
    assert!(
        dom.borrow().dom_children(drawn).next().is_none(),
        "no glyph text"
    );
    assert_eq!(attr(&dom.borrow(), cb, "tabindex"), None);
}

#[test]
fn a_box_for_several_others_is_mixed_until_it_is_pressed() {
    type Layers = [bool; 3];
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |layers: &Layers| {
            checkbox_with(
                "All layers",
                Checked::of(*layers),
                |layers: &mut Layers, on| {
                    *layers = [on; 3];
                },
            )
        },
        [true, false, true],
    );
    let all = runner.root();
    for (checked, class, then) in [
        ("mixed", "checkbox mixed", [true; 3]),
        ("true", "checkbox checked", [false; 3]),
        ("false", "checkbox", [true; 3]),
    ] {
        assert_eq!(
            attr(&dom.borrow(), all, "aria-checked").as_deref(),
            Some(checked)
        );
        assert_eq!(attr(&dom.borrow(), all, "class").as_deref(), Some(class));
        runner.dispatch_click(all, PointerClick::at((0.0, 0.0)));
        assert_eq!(runner.state(), &then, "after a press on {checked}");
    }
    assert_eq!(Checked::of([]), Checked::Off);
}

#[test]
fn a_press_on_the_text_beside_a_box_is_one_on_the_box() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |state: &(bool, bool)| {
            let off = state.1;
            toggle_with("Snap to grid", state.0, |state: &mut (bool, bool), on| {
                state.0 = on
            })
            .disabled(off)
            .with_text()
        },
        (false, false),
    );
    let label = runner.root();
    let (control, text) = {
        let dom = dom.borrow();
        let mut parts = dom.dom_children(label);
        (
            parts.next().expect("the switch"),
            parts.next().expect("its text"),
        )
    };
    assert_eq!(
        attr(&dom.borrow(), control, "role").as_deref(),
        Some("switch")
    );
    assert_eq!(
        attr(&dom.borrow(), control, "aria-labelledby"),
        attr(&dom.borrow(), text, "id"),
        "the text is its name"
    );
    runner.note_press(text);
    assert_eq!(runner.focus(), Some(control));
    runner.dispatch_click(text, PointerClick::at((0.0, 0.0)));
    assert!(runner.state().0);
    runner.dispatch_click(control, PointerClick::at((0.0, 0.0)));
    assert!(!runner.state().0, "once, although the label is around it");

    runner.update(|state| state.1 = true);
    assert_eq!(
        attr(&dom.borrow(), label, "class").as_deref(),
        Some("check-label disabled")
    );
    runner.dispatch_click(text, PointerClick::at((0.0, 0.0)));
    assert!(!runner.state().0);
}

#[test]
fn a_button_says_whether_it_is_down_open_or_out_of_use() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |state: &(bool, u32)| {
            button("Filter", |state: &mut (bool, u32), _| state.1 += 1)
                .pressed(state.0)
                .expanded(!state.0)
                .disabled(state.0)
        },
        (false, 0),
    );
    let root = runner.root();
    let says = |name: &str| attr(&dom.borrow(), root, name);
    assert_eq!(says("aria-pressed").as_deref(), Some("false"));
    assert_eq!(says("aria-expanded").as_deref(), Some("true"));
    assert_eq!(says("aria-disabled"), None);
    runner.dispatch_click(root, PointerClick::at((0.0, 0.0)));
    runner.update(|state| state.0 = true);
    assert_eq!(says("aria-pressed").as_deref(), Some("true"));
    assert_eq!(says("aria-expanded").as_deref(), Some("false"));
    assert_eq!(says("aria-disabled").as_deref(), Some("true"));
    assert_eq!(says("disabled").as_deref(), Some(""));
    runner.dispatch_click(root, PointerClick::at((0.0, 0.0)));
    assert_eq!(
        runner.state().1,
        1,
        "it hears nothing while it is out of use"
    );
}

#[test]
fn runner_does_not_invent_radio_behavior_from_roles() {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::<_, _, _, ()>::new(
        dom.clone(),
        |_: &usize| {
            let radios: Vec<_> = (0..2)
                .map(|index| {
                    focusable(on_click(
                        el::<_, usize, ()>("div", format!("radio {index}"))
                            .attr("role", "radio")
                            .attr("aria-checked", "false"),
                        move |count: &mut usize, _| *count += index + 1,
                    ))
                })
                .collect();
            el::<_, usize, ()>("div", radios).attr("role", "radiogroup")
        },
        0usize,
    );
    let root = runner.root();
    let first = dom
        .borrow()
        .dom_children(root)
        .next()
        .expect("first semantic radio");
    runner.set_focus(Some(first));

    runner.dispatch_key(named(NamedKey::ArrowRight));
    assert_eq!(runner.state(), &0, "Arrow does not synthesize a click");
    assert_eq!(runner.focus(), Some(first), "Arrow does not move focus");
    assert!(
        !runner.default_prevented(),
        "an unhandled semantic role does not consume Arrow"
    );

    runner.dispatch_key(named(NamedKey::Space));
    assert_eq!(runner.state(), &0, "Space does not synthesize a click");
    assert_eq!(runner.focus(), Some(first), "Space leaves focus unchanged");
    assert!(
        !runner.default_prevented(),
        "an unhandled semantic role does not consume Space"
    );
}
