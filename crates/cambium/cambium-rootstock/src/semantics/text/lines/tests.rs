use super::*;

/// The lengths of a part's characters, where its words start and how many bytes it has.
type Parted = (Vec<u8>, Vec<u8>, usize);

fn shape_of(lines: &Lines) -> Vec<(usize, Vec<Parted>)> {
    let parts = |line: &Line| {
        let parts = line.parts.iter();
        parts
            .map(|part| (part.lengths.clone(), part.words.clone(), part.bytes))
            .collect()
    };
    lines.iter().map(|line| (line.bytes, parts(line))).collect()
}

fn serials(lines: &Lines) -> Vec<u64> {
    lines.iter().map(|line| line.serial).collect()
}

fn take_stale(lines: &mut Lines) -> Vec<bool> {
    let parts = lines.parts_mut();
    parts
        .map(|(_, part)| std::mem::take(&mut part.stale))
        .collect()
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) as usize % sides
    }
}

#[test]
fn edited_lines_equal_fresh_ones() {
    let pieces = [
        "a",
        "b ",
        "\n",
        "\n\n",
        "e\u{301}",
        "\u{1f469}\u{200d}\u{1f4bb}",
        "\u{5d0}",
        "\u{4f60}",
        "\r\n",
        "one two",
        "",
    ];
    let mut dice = Dice(7);
    let mut lines = Lines::default();
    let mut serial = 0;
    let mut count = || {
        serial += 1;
        serial
    };
    let mut value = String::new();
    for round in 0..2_000 {
        let bounds: Vec<_> = (0..=value.len())
            .filter(|byte| value.is_char_boundary(*byte))
            .collect();
        let from = bounds[dice.roll(bounds.len())];
        let ahead = if value.len() > 120 { 60 } else { 8 };
        let to = *bounds
            .iter()
            .rev()
            .find(|to| **to <= from + dice.0 as usize % ahead)
            .unwrap()
            .max(&from);
        let piece = pieces[dice.roll(pieces.len())];
        value.replace_range(from..to, piece);
        lines.set(&value, &mut count);

        let mut fresh = Lines::default();
        fresh.set(&value, || 0);
        assert_eq!(
            shape_of(&lines),
            shape_of(&fresh),
            "round {round}: {value:?}"
        );
        let mut names = serials(&lines);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), lines.lines.len(), "round {round}");

        let stale = take_stale(&mut lines).into_iter().filter(|stale| *stale);
        assert!(
            stale.count() <= piece.matches('\n').count() + 2,
            "round {round}"
        );
    }
    assert!(!lines.set(&value, count));
}

#[test]
fn an_edit_leaves_the_other_lines_as_they_were() {
    let mut lines = Lines::default();
    let mut serial = 0;
    let mut count = || {
        serial += 1;
        serial
    };
    lines.set("one\ntwo\nthree\nfour", &mut count);
    assert_eq!(serials(&lines), [1, 2, 3, 4]);
    take_stale(&mut lines);
    lines.set("one\ntwxo\nthree\nfour", &mut count);
    assert_eq!(serials(&lines), [1, 2, 3, 4]);
    assert_eq!(take_stale(&mut lines), [false, true, false, false]);
    lines.set("one\ntw\nxo\nthree\nfour", &mut count);
    assert_eq!(serials(&lines), [1, 2, 5, 3, 4]);
    assert_eq!(take_stale(&mut lines), [false, true, true, false, false]);
    lines.set("one\nthree\nfour", &mut count);
    assert_eq!(
        take_stale(&mut lines)
            .iter()
            .filter(|stale| **stale)
            .count(),
        1
    );
    assert_eq!(lines.lines.len(), 3);
    lines.set("one\nthree\nfour\n", &mut count);
    assert_eq!(lines.lines.last().map(|line| line.bytes), Some(0));
    lines.set("", &mut count);
    assert_eq!(lines.lines.len(), 1);
}

#[test]
fn a_part_holds_as_many_characters_as_accesskit_can_count() {
    let mut lines = Lines::default();
    let long = "ab ".repeat(200);
    lines.set(&long, || 0);
    let parts: Vec<_> = lines.lines[0].parts.iter().collect();
    let counts: Vec<_> = parts.iter().map(|part| part.lengths.len()).collect();
    assert_eq!(counts, [255, 255, 90]);
    assert_eq!(parts[1].words.first(), Some(&0));
    assert_eq!(
        parts.iter().map(|part| part.words.len()).sum::<usize>(),
        200
    );

    let zalgo = format!("x{}", "\u{301}".repeat(400));
    lines.set(&zalgo, || 0);
    let part = &lines.lines[0].parts[0];
    let bytes: usize = part.lengths.iter().map(|length| usize::from(*length)).sum();
    assert_eq!(bytes, zalgo.len());
    let mut at = 0;
    for length in &part.lengths {
        at += usize::from(*length);
        assert!(zalgo.is_char_boundary(at));
    }
}

#[test]
fn words_start_where_the_editor_stops() {
    for text in [
        "one, two  three",
        " a-b c_d",
        "\u{4f60}\u{597d} ok",
        "don't 3.5",
    ] {
        let mut lines = Lines::default();
        lines.set(text, || 0);
        let part = &lines.lines[0].parts[0];
        let starts: Vec<_> = part
            .words
            .iter()
            .map(|word| {
                let before = &part.lengths[..usize::from(*word)];
                before
                    .iter()
                    .map(|length| usize::from(*length))
                    .sum::<usize>()
            })
            .collect();
        let expected: Vec<_> = cambium::word_ranges(text).map(|word| word.start).collect();
        assert_eq!(starts, expected, "{text:?}");
    }
}
