use super::text_measure_tests::{Piece, field};
use super::*;
use VisualAffinity::{Downstream, Upstream};

/// A field in letters of 20 by 20, except those the font lacks.
struct Laid {
    dom: genet_scripted_dom::ScriptedDom,
    layout: OwnedLayout,
    node: NodeId,
    value: &'static str,
}

const LEFT: CaretStep = CaretStep::Across { right: false };
const RIGHT: CaretStep = CaretStep::Across { right: true };
const UP: CaretStep = CaretStep::Lines {
    down: false,
    page: 0.0,
};
const DOWN: CaretStep = CaretStep::Lines {
    down: true,
    page: 0.0,
};
const HOME: CaretStep = CaretStep::LineEdge { end: false };
const END: CaretStep = CaretStep::LineEdge { end: true };

fn at(byte: usize, affinity: VisualAffinity) -> VisualCaret {
    VisualCaret { byte, affinity }
}

fn selected(anchor: usize, focus: usize) -> VisualSelection {
    VisualSelection {
        anchor: at(anchor, Downstream),
        focus: at(focus, Downstream),
    }
}

impl Laid {
    fn new(value: &'static str, style: &str) -> Self {
        let (dom, layout, node) = field(&[Piece::Text(value)], style);
        Self {
            dom,
            layout,
            node,
            value,
        }
    }

    fn placed(&self) -> PlacedText<'_> {
        self.layout
            .placed_text(&self.dom, self.node, self.value)
            .unwrap()
    }

    fn pressed(&self, x: f32, y: f32) -> (usize, VisualAffinity) {
        let held = self.placed().held_at(x, y, PressUnit::Place).unwrap();
        assert_eq!(held.anchor, held.focus);
        (held.focus.byte, held.focus.affinity)
    }

    fn held(&self, x: f32, y: f32, unit: PressUnit) -> &'static str {
        let held = self.placed().held_at(x, y, unit).unwrap();
        &self.value[held.anchor.byte..held.focus.byte]
    }

    /// Where the caret goes with each of these steps, as the host takes them one after another.
    fn go(&self, from: VisualCaret, steps: &[CaretStep]) -> Vec<(usize, VisualAffinity)> {
        let placed = self.placed();
        let mut selection = VisualSelection {
            anchor: from,
            focus: from,
        };
        let mut across = None;
        let mut went = Vec::new();
        for step in steps {
            let moved = placed.moved(selection, *step, false, across).unwrap();
            assert_eq!(moved.selection.anchor, moved.selection.focus);
            (selection, across) = (moved.selection, moved.across);
            went.push((selection.focus.byte, selection.focus.affinity));
        }
        went
    }
}

#[test]
fn a_press_goes_to_the_nearest_place_on_the_nearest_line() {
    // Painted as "aa bb " and "cc", then an empty line and "dd".
    let text = Laid::new("aa bb cc\n\ndd", "width:100px;height:200px");
    assert_eq!(text.pressed(1.0, 10.0), (0, Downstream));
    assert_eq!(text.pressed(-50.0, 10.0), (0, Downstream));
    assert_eq!(text.pressed(29.0, 10.0), (1, Downstream));
    assert_eq!(text.pressed(31.0, 10.0), (2, Downstream));
    assert_eq!(text.pressed(300.0, 10.0), (6, Upstream), "past a soft wrap");
    assert_eq!(text.pressed(1.0, 30.0), (6, Downstream));
    assert_eq!(text.pressed(300.0, 30.0), (8, Downstream));
    assert_eq!(text.pressed(70.0, 50.0), (9, Downstream), "an empty line");
    assert_eq!(text.pressed(70.0, 70.0), (12, Downstream));
    assert_eq!(text.pressed(70.0, 190.0), (12, Downstream), "below it all");
    assert_eq!(text.pressed(75.0, -9.0), (4, Downstream), "above it all");
}

#[test]
fn an_empty_field_has_one_place() {
    let text = Laid::new("", "width:100px;height:40px");
    assert_eq!(text.pressed(70.0, 30.0), (0, Downstream));
    assert_eq!(text.held(70.0, 30.0, PressUnit::Word), "");
    assert_eq!(text.held(70.0, 30.0, PressUnit::Paragraph), "");
}

#[test]
fn a_double_press_takes_a_word_and_a_triple_press_a_paragraph() {
    let text = Laid::new("one, two\n\nit's e\u{301}t\u{e9}", "width:300px");
    let word = |x, y| text.held(x, y, PressUnit::Word);
    assert_eq!(word(1.0, 10.0), "one");
    assert_eq!(word(59.0, 10.0), "one");
    assert_eq!(word(61.0, 10.0), ",");
    assert_eq!(word(90.0, 10.0), " ", "what lies between two words");
    assert_eq!(word(119.0, 10.0), "two");
    assert_eq!(word(299.0, 10.0), "two", "past the end of a line");
    assert_eq!(word(50.0, 30.0), "", "an empty line");
    assert_eq!(word(30.0, 50.0), "it's");
    assert_eq!(word(299.0, 50.0), "e\u{301}t\u{e9}");
    let paragraph = |x, y| text.held(x, y, PressUnit::Paragraph);
    assert_eq!(paragraph(70.0, 10.0), "one, two");
    assert_eq!(paragraph(70.0, 30.0), "");
    assert_eq!(paragraph(70.0, 50.0), "it's e\u{301}t\u{e9}");
}

#[test]
fn up_and_down_go_by_painted_lines_and_keep_their_place_across() {
    // Painted as "aa bb ", "cccc ", "d", then an empty line and "eeee".
    let text = Laid::new("aa bb cccc d\n\neeee", "width:100px");
    let from = at(4, Downstream);
    assert_eq!(
        text.go(
            from,
            &[DOWN, DOWN, DOWN, DOWN, DOWN, UP, UP, UP, UP, UP, UP]
        ),
        [
            (10, Downstream),
            (12, Downstream),
            (13, Downstream),
            (18, Downstream),
            (18, Downstream),
            (13, Downstream),
            (12, Downstream),
            (10, Downstream),
            (4, Downstream),
            (0, Downstream),
            (0, Downstream),
        ]
    );
    assert_eq!(
        text.go(at(6, Upstream), &[DOWN, UP]),
        [(11, Upstream), (6, Upstream)],
        "from the end of a wrapped line to the end of the next"
    );
}

#[test]
fn a_page_keeps_one_line() {
    let text = Laid::new("a\nb\nc\nd\ne\nf\ng", "width:100px");
    let page = |down| CaretStep::Lines { down, page: 60.0 };
    let went = text.go(at(0, Downstream), &[page(true), page(true), page(false)]);
    assert_eq!(
        went.iter().map(|(byte, _)| *byte).collect::<Vec<_>>(),
        [4, 8, 4]
    );
    let last = text.go(at(12, Downstream), &[page(true), page(false)]);
    assert_eq!(last, [(13, Downstream), (8, Downstream)]);
}

#[test]
fn a_line_break_of_two_characters_is_one_break() {
    let text = Laid::new("ab\r\n\r\ncd", "width:300px");
    let went = text.go(at(1, Downstream), &[DOWN, DOWN, UP, UP]);
    assert_eq!(
        went.iter().map(|(byte, _)| *byte).collect::<Vec<_>>(),
        [4, 7, 4, 1]
    );
    assert_eq!(text.held(30.0, 10.0, PressUnit::Paragraph), "ab");
}

#[test]
fn home_and_end_stay_on_the_painted_line() {
    let text = Laid::new("aa bb cc\ndd", "width:100px");
    assert_eq!(
        text.go(at(4, Downstream), &[END, END, HOME, HOME]),
        [
            (6, Upstream),
            (6, Upstream),
            (0, Downstream),
            (0, Downstream)
        ]
    );
    assert_eq!(
        text.go(at(6, Downstream), &[HOME, END]),
        [(6, Downstream), (8, Downstream)],
        "the same byte, as the start of the second line"
    );
    assert_eq!(text.go(at(9, Downstream), &[END]), [(11, Downstream)]);
}

#[test]
fn a_selection_grows_with_shift_and_ends_without() {
    let text = Laid::new("aa bb cc\ndd", "width:100px");
    let placed = text.placed();
    let moved = |from, step, extend| placed.moved(from, step, extend, None).unwrap().selection;
    assert_eq!(
        moved(selected(1, 4), END, true),
        VisualSelection {
            anchor: at(1, Downstream),
            focus: at(6, Upstream),
        }
    );
    assert_eq!(moved(selected(4, 1), DOWN, true).anchor.byte, 4);
    assert_eq!(moved(selected(4, 1), DOWN, true).focus.byte, 7);
    assert_eq!(moved(selected(1, 7), HOME, false), selected(0, 0));
    assert_eq!(moved(selected(7, 1), END, false), selected(8, 8));
    assert_eq!(moved(selected(7, 1), UP, false), selected(0, 0));
    assert_eq!(moved(selected(1, 7), DOWN, false), selected(10, 10));
}

#[test]
fn a_field_keeps_its_own_keys_where_the_painted_text_adds_nothing() {
    let line = Laid::new("aa bb", "width:300px");
    let caret = selected(1, 1);
    assert!(line.placed().moved(caret, UP, false, None).is_none());
    assert!(line.placed().moved(caret, DOWN, false, None).is_none());
    assert!(line.placed().moved(caret, RIGHT, false, None).is_none());
    assert!(line.placed().moved(caret, END, false, None).is_some());
    let placed = |dom, style: &str, value| {
        let (dom, layout, node) = field(&[Piece::Text(dom)], style);
        layout.placed_text(&dom, node, value).is_some()
    };
    assert!(placed("aa bb", "width:300px", "aa bb"));
    assert!(!placed("aa bb", "width:300px", "aa cc"));
    assert!(!placed("aa bb", "text-transform:uppercase", "aa bb"));
}

#[test]
fn the_arrows_go_by_sight_through_hebrew() {
    // Read from right to left, so painted as "ab בא cd" with א to the right of ב.
    let text = Laid::new("ab \u{5d0}\u{5d1} cd", "width:300px");
    let bytes = |from, steps: &[CaretStep]| {
        let went = text.go(from, steps).into_iter();
        went.map(|(byte, _)| byte).collect::<Vec<_>>()
    };
    let right = bytes(at(0, Downstream), &[RIGHT; 9]);
    let back = bytes(at(10, Downstream), &[LEFT; 9]);
    let place = |byte| {
        let placed = text.placed();
        placed.edge(at(byte, Downstream)).unwrap()
    };
    assert_eq!(right[..3], [1, 2, 3], "{right:?}");
    assert_eq!(right[8], 10, "{right:?}");
    assert_eq!(back[..2], [9, 8], "{back:?}");
    assert_eq!(back[8], 0, "{back:?}");
    assert!(place(3) > place(5), "the text runs left inside the word");
    // Every step goes on in its direction.
    let mut x = place(0);
    let mut caret = at(0, Downstream);
    let mut across = Vec::new();
    for _ in 0..8 {
        let step = text.go(caret, &[RIGHT])[0];
        caret = at(step.0, step.1);
        let next = text.placed().edge(caret).unwrap();
        across.push(next);
        assert!(next > x, "{across:?}");
        x = next;
    }
}

#[test]
fn a_right_to_left_field_moves_on_to_the_left() {
    let text = Laid::new(
        "\u{5d0}\u{5d1}\n\u{5d2}\u{5d3}",
        "width:300px;direction:rtl",
    );
    let went = text.go(at(0, Downstream), &[LEFT, LEFT, LEFT, LEFT, LEFT, LEFT]);
    let bytes: Vec<_> = went.iter().map(|(byte, _)| *byte).collect();
    assert_eq!(bytes, [2, 4, 5, 7, 9, 9]);
    let went = text.go(at(9, Downstream), &[RIGHT; 6]);
    let bytes: Vec<_> = went.iter().map(|(byte, _)| *byte).collect();
    assert_eq!(bytes, [7, 5, 4, 2, 0, 0]);
    let placed = text.placed();
    let left = placed.moved(selected(0, 4), LEFT, false, None).unwrap();
    assert_eq!(left.selection, selected(4, 4), "left is onward here");
}

#[test]
fn an_accent_is_never_split_from_its_letter() {
    let text = Laid::new("\u{5d0} e\u{301}x", "width:300px");
    let went = text.go(at(3, Downstream), &[RIGHT, RIGHT, LEFT, LEFT]);
    let bytes: Vec<_> = went.iter().map(|(byte, _)| *byte).collect();
    assert_eq!(bytes, [6, 7, 6, 3]);
    let accent = text.pressed(text.placed().edge(at(3, Downstream)).unwrap() + 19.0, 10.0);
    assert_eq!(accent.0, 6);
}
