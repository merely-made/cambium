use super::*;

fn update(list: &mut List, layout: &mut OwnedLayout, viewport: (f32, f32)) -> crate::LayoutUpdate {
    let mut mutations = Vec::new();
    list.dom.drain_mutations(&mut mutations);
    layout.update(&list.dom, viewport, Some(&mutations))
}

#[test]
fn a_known_change_keeps_the_layout() {
    let mut list = List::new(40, PLAIN);
    let mut layout = list.session();
    assert!(!layout.last_update().retained);
    list.dom.set_text(list.rows[7].label, "changed");
    let work = update(&mut list, &mut layout, VIEWPORT);
    assert!(work.retained);
    assert_eq!(work.restyled_elements, 0);
    assert!(work.laid_out_fragments < layout.fragments().fragments().len());
    list.assert_equivalent(&mut layout, false, "known change");
}

#[test]
fn unknown_changes_start_over() {
    let mut list = List::new(40, STRUCTURAL);
    let mut layout = list.session();
    let gone = list.rows.remove(3);
    list.dom.remove(gone.node);
    list.dom.set_text(list.rows[7].label, "changed");
    list.dom
        .set_attribute(list.rows[9].node, name("class"), "row tall");
    list.dom.drain_mutations(&mut Vec::new());
    assert!(!layout.update(&list.dom, VIEWPORT, None).retained);
    list.assert_equivalent(&mut layout, false, "unknown changes");
}

#[test]
fn a_new_sheet_and_a_new_size_match_a_fresh_layout() {
    let mut list = List::new(40, PLAIN);
    let mut layout = list.session();
    list.sheet = STRUCTURAL;
    layout.replace_sheets(&[STRUCTURAL]);
    list.dom.set_text(list.rows[7].label, "changed");
    update(&mut list, &mut layout, VIEWPORT);
    list.assert_equivalent(&mut layout, false, "new sheet");
    assert!(!update(&mut list, &mut layout, (300.0, 200.0)).retained);
    assert!(!update(&mut list, &mut layout, VIEWPORT).retained);
    list.assert_equivalent(&mut layout, false, "there and back");
}

#[test]
fn a_host_can_paint_with_the_lent_planes() {
    let mut list = List::new(12, PLAIN);
    let mut layout = list.session();
    list.dom.set_text(list.rows[7].label, "changed");
    update(&mut list, &mut layout, VIEWPORT);
    let size = DeviceIntSize::new(VIEWPORT.0 as i32, VIEWPORT.1 as i32);
    let own = layout.emit_paint_list_with_leaves(&list.dom, size, None, |_| None, |_| None);
    let planes = layout.paint_planes();
    let mut lent = emit_paint_list_with_text_system_scrolled_with_images(
        &list.dom,
        planes.styles,
        planes.fragments,
        size,
        0,
        planes.text,
        &Default::default(),
        &HashMap::<String, Vec<u8>>::new(),
    );
    lent.splice_text_paint_slots(|_, _| None);
    assert_eq!(
        format!("{:?}", own.commands()),
        format!("{:?}", lent.commands())
    );
}

#[test]
fn a_change_concerns_only_the_window_it_is_in() {
    let mut list = List::new(3, PLAIN);
    let root = list.dom.document();
    let other = list.dom.create_element(name("div"));
    list.dom.append_child(root, other);
    let guest = list.dom.create_element(name("div"));
    list.dom.append_child(other, guest);
    list.dom.drain_mutations(&mut Vec::new());
    let concerned = |list: &mut List| {
        let mut mutations = Vec::new();
        list.dom.drain_mutations(&mut mutations);
        assert!(!mutations.is_empty());
        [list.list, other].map(|window| {
            let window = WindowDom::new(&list.dom, window);
            mutations.iter().any(|mutation| window.concerns(mutation))
        })
    };

    list.dom.set_text(list.rows[1].label, "changed");
    assert_eq!(concerned(&mut list), [true, false]);
    list.dom.set_attribute(guest, name("class"), "row");
    assert_eq!(concerned(&mut list), [false, true]);
    list.dom.set_attribute(other, name("style"), "height: 10px");
    assert_eq!(concerned(&mut list), [false, true]);
    list.dom.move_before(other, list.rows[0].node, None);
    assert_eq!(concerned(&mut list), [true, true]);
    list.dom.remove(guest);
    assert_eq!(concerned(&mut list), [false, true]);
    let unplaced = list.dom.create_element(name("div"));
    list.dom.set_attribute(unplaced, name("class"), "row");
    assert_eq!(concerned(&mut list), [true, true]);
}
