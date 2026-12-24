use super::text_measure::LaidText;
use super::*;
use cambium::TRANSIENT_ATTRIBUTE;
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDomMut, QualName};

const FIELD: &str = "font:20px/20px Ahem;white-space:pre-wrap;";

pub(super) enum Piece<'a> {
    Text(&'a str),
    Span(&'a str),
    Transient(&'a str),
}

fn name(name: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(name))
}

pub(super) fn field(pieces: &[Piece<'_>], style: &str) -> (ScriptedDom, OwnedLayout, NodeId) {
    let mut dom = ScriptedDom::new();
    let node = dom.create_element(name("div"));
    // The window takes the outermost box's direction and overflow, so the field goes inside one.
    let page = dom.create_element(name("div"));
    dom.append_child(dom.document(), page);
    dom.append_child(page, node);
    dom.set_attribute(node, name("style"), &format!("{FIELD}{style}"));
    for piece in pieces {
        let (parent, text) = match piece {
            Piece::Text(text) => (node, text),
            Piece::Span(text) | Piece::Transient(text) => {
                let span = dom.create_element(name("span"));
                dom.append_child(node, span);
                if matches!(piece, Piece::Transient(_)) {
                    dom.set_attribute(span, name(TRANSIENT_ATTRIBUTE), "");
                }
                (span, text)
            },
        };
        let text = dom.create_text(text);
        dom.append_child(parent, text);
    }
    let fonts = [crate::HostFont {
        family: Some("Ahem".into()),
        bytes: include_bytes!("../../../../../ports/pelt/examples/Ahem.ttf").to_vec(),
    }];
    let layout = OwnedLayout::new(&dom, &[""], 400.0, 400.0, &fonts, &Default::default());
    (dom, layout, node)
}

fn caret(byte: usize, affinity: VisualAffinity) -> VisualCaret {
    VisualCaret { byte, affinity }
}

fn stands(pieces: &[Piece<'_>], style: &str) -> Vec<(f32, f32)> {
    let (dom, layout, node) = field(pieces, style);
    (0..=node_text(&dom, node).len())
        .map(|byte| {
            let rect = layout
                .caret_rect_at(&dom, node, caret(byte, VisualAffinity::Downstream))
                .expect("a laid out field has a caret");
            assert_eq!(rect.height, 20.0, "byte {byte}");
            (rect.x, rect.y)
        })
        .collect()
}

#[test]
fn a_caret_on_an_empty_line_stands_on_that_line() {
    let expected = [
        (0.0, 0.0),
        (20.0, 0.0),
        (40.0, 0.0),
        (0.0, 20.0),
        (0.0, 40.0),
        (20.0, 40.0),
        (40.0, 40.0),
        (0.0, 60.0),
    ];
    assert_eq!(
        stands(&[Piece::Text("ab\n\ncd\n")], "width:200px"),
        expected
    );
    assert_eq!(
        stands(
            &[Piece::Span("ab"), Piece::Span("\n\ncd"), Piece::Text("\n")],
            "width:200px"
        ),
        expected,
        "wherever the text nodes meet"
    );
    assert_eq!(
        stands(&[Piece::Text("ab\ncd")], "width:200px"),
        [
            (0.0, 0.0),
            (20.0, 0.0),
            (40.0, 0.0),
            (0.0, 20.0),
            (20.0, 20.0),
            (40.0, 20.0)
        ]
    );
    assert_eq!(
        stands(
            &[Piece::Text("\n\nab")],
            "width:200px;padding:5px;border:2px solid"
        ),
        [
            (7.0, 7.0),
            (7.0, 27.0),
            (7.0, 47.0),
            (27.0, 47.0),
            (47.0, 47.0)
        ]
    );
    assert_eq!(stands(&[], "width:200px"), [(0.0, 0.0)]);
    assert_eq!(stands(&[], "width:200px;text-align:center"), [(100.0, 0.0)]);
    assert_eq!(stands(&[], "width:200px;text-align:right"), [(199.0, 0.0)]);
    assert_eq!(stands(&[], "width:200px;direction:rtl"), [(199.0, 0.0)]);
}

#[test]
fn a_caret_between_wrapped_lines_stands_before_the_next_character() {
    let (dom, layout, node) = field(&[Piece::Text("aa bb cc")], "width:100px");
    let at = |affinity| {
        let rect = layout
            .caret_rect_at(&dom, node, caret(6, affinity))
            .unwrap();
        (rect.x, rect.y)
    };
    assert_eq!(at(VisualAffinity::Downstream), (0.0, 20.0));
    assert_eq!(
        at(VisualAffinity::Upstream),
        (99.0, 0.0),
        "the space that ends the line reaches past the field, its caret doesn't"
    );
    let clicked = |x, y| layout.caret_position_at_point(&dom, node, x, y).unwrap();
    assert_eq!(clicked(119.0, 10.0), caret(6, VisualAffinity::Upstream));
    assert_eq!(clicked(1.0, 30.0), caret(6, VisualAffinity::Downstream));
    assert_eq!(clicked(1.0, 10.0), caret(0, VisualAffinity::Downstream));
    assert_eq!(clicked(39.0, 30.0), caret(8, VisualAffinity::Downstream));
}

#[test]
fn a_line_that_starts_in_hebrew_has_its_caret_on_the_right() {
    let (dom, layout, node) = field(
        &[Piece::Text("ab\n\u{5d0}\u{5d1}")],
        "width:100px;line-height:20px",
    );
    let text = LaidText::of(&dom, node);
    let letter = layout.text_plane().text_boxes(&text, 3..5).unwrap()[0];
    let stands = layout
        .caret_rect_at(&dom, node, caret(3, VisualAffinity::Downstream))
        .unwrap();
    assert_eq!(stands.y, letter.y);
    assert_eq!(stands.x + stands.width, letter.x + letter.width);
}

#[test]
fn text_that_is_not_part_of_the_value_is_left_out() {
    let boxes = |pieces: &[Piece<'_>], value: &str| {
        let (dom, layout, node) = field(pieces, "width:300px");
        let text = LaidText::committed(&dom, node, value)?;
        let characters = value.char_indices().map(|(byte, character)| {
            let boxes = layout
                .text_plane()
                .text_boxes(&text, byte..byte + character.len_utf8())
                .unwrap();
            boxes.first().map(|rect| rect.x)
        });
        Some(characters.collect::<Vec<_>>())
    };
    let composing = [Piece::Text("ab"), Piece::Transient("x"), Piece::Text("cd")];
    assert_eq!(
        boxes(&composing, "abcd").unwrap(),
        [Some(0.0), Some(20.0), Some(60.0), Some(80.0)]
    );
    assert_eq!(
        boxes(&composing, "abQRcd").unwrap(),
        [Some(0.0), Some(20.0), None, None, Some(60.0), Some(80.0)],
        "the text being replaced is not on screen"
    );
    assert_eq!(boxes(&[Piece::Transient("a hint")], ""), Some(Vec::new()));
    assert_eq!(boxes(&composing, "abcx"), None);
    assert_eq!(boxes(&composing, "ab"), None);
}

#[test]
fn text_the_screen_shows_differently_has_no_boxes() {
    let shown = |text: &str, style: &str| {
        let (dom, layout, node) = field(&[Piece::Text(text)], style);
        let text = LaidText::committed(&dom, node, text).unwrap();
        let len = text.part(0).unwrap().2.len();
        layout
            .text_plane()
            .text_boxes(&text, 0..len)
            .map(|boxes| boxes.len())
    };
    assert_eq!(shown("ab cd", "width:300px;text-transform:uppercase"), None);
    assert_eq!(shown("ab   cd", "width:300px;white-space:normal"), None);
    assert_eq!(
        shown("ab\ncd", "width:300px;white-space:normal"),
        Some(1),
        "a line break shown as a space is still one character"
    );
    assert_eq!(shown("ab cd", "width:300px"), Some(1));
}
