//! A browser's field holds an app's text in its own way: a line break is one letter, or a space
//! where there is one line, and places count in UTF-16 units.
use crate::mirror::FieldKind;
use std::borrow::Cow;
use std::ops::Range;

pub(crate) fn held_text(app: &str, kind: FieldKind) -> Cow<'_, str> {
    if !app.contains(['\r', '\n']) {
        return Cow::Borrowed(app);
    }
    let line_break = match kind {
        FieldKind::Lines => "\n",
        FieldKind::Line | FieldKind::Password => " ",
    };
    let app = app.replace("\r\n", "\n");
    Cow::Owned(app.replace(['\r', '\n'], line_break))
}

/// A place in the app's text, in the bytes of what the browser holds.
pub(crate) fn from_app(app: &str, byte: usize) -> usize {
    byte - app[..byte].matches("\r\n").count()
}

pub(crate) fn to_app(app: &str, byte: usize) -> usize {
    let breaks = app.match_indices("\r\n").enumerate();
    byte + breaks
        .take_while(|(before, (at, _))| at - before < byte)
        .count()
}

pub(crate) fn units_at(held: &str, byte: usize) -> u32 {
    held[..byte].encode_utf16().count() as u32
}

pub(crate) fn byte_at(held: &str, units: u32) -> usize {
    let mut left = units as usize;
    for (at, letter) in held.char_indices() {
        if left == 0 {
            return at;
        }
        left = left.saturating_sub(letter.len_utf16());
    }
    held.len()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Change<'a> {
    pub range: Range<usize>,
    pub text: &'a str,
}

/// What came in for the stretch `at`, if no more than that was replaced.
pub(crate) fn replacement<'a>(old: &str, new: &'a str, at: Range<usize>) -> Option<Change<'a>> {
    let (before, after) = (&old[..at.start], &old[at.end..]);
    let text = new.strip_prefix(before)?.strip_suffix(after)?;
    (old != new).then_some(Change { range: at, text })
}

/// The stretch in which two texts differ. The caret stands behind what came in, which settles
/// where a letter went among others like it.
pub(crate) fn change<'a>(old: &str, new: &'a str, caret: usize) -> Option<Change<'a>> {
    fn alike(one: impl Iterator<Item = char>, other: impl Iterator<Item = char>) -> usize {
        one.zip(other)
            .take_while(|(one, other)| one == other)
            .map(|(letter, _)| letter.len_utf8())
            .sum()
    }
    let after = alike(old.chars().rev(), new[caret..].chars().rev());
    let (old_end, new_end) = (old.len() - after, new.len() - after);
    let before = alike(old[..old_end].chars(), new[..new_end].chars());
    let change = Change {
        range: before..old_end,
        text: &new[before..new_end],
    };
    (!change.range.is_empty() || !change.text.is_empty()).then_some(change)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_become_what_the_field_can_hold() {
        let app = "one\r\ntwo\rthree\n";
        assert_eq!(held_text(app, FieldKind::Lines), "one\ntwo\nthree\n");
        assert_eq!(held_text(app, FieldKind::Line), "one two three ");
        assert!(matches!(
            held_text("one", FieldKind::Password),
            Cow::Borrowed("one")
        ));
        for (ours, theirs) in [(0, 0), (3, 3), (5, 4), (8, 7), (9, 8), (15, 14)] {
            assert_eq!(from_app(app, ours), theirs);
            assert_eq!(to_app(app, theirs), ours);
        }
    }

    #[test]
    fn places_count_in_utf16_units() {
        let text = "a\u{e9}\u{1f469}b";
        for (byte, units) in [(0, 0), (1, 1), (3, 2), (7, 4), (8, 5)] {
            assert_eq!(units_at(text, byte), units);
            assert_eq!(byte_at(text, units), byte);
        }
        assert_eq!(byte_at(text, 3), 7, "half a letter counts as all of it");
        assert_eq!(byte_at(text, 99), 8);
    }

    #[test]
    fn what_was_selected_is_what_gets_replaced() {
        let found = |old, new, at| replacement(old, new, at).map(|c| (c.range, c.text));
        assert_eq!(found("say hello", "say he", 4..9), Some((4..9, "he")));
        assert_eq!(found("aaa", "aaaa", 1..1), Some((1..1, "a")));
        assert_eq!(found("hello", "hello", 0..5), None);
        assert_eq!(found("aaa", "aa", 1..1), None, "a letter behind it went");
        assert_eq!(found("hello", "hellp", 5..5), None, "one before it changed");
    }

    #[test]
    fn a_change_is_found_where_the_caret_says() {
        let found = |old, new, caret| change(old, new, caret).map(|c| (c.range, c.text));
        assert_eq!(found("same", "same", 2), None);
        assert_eq!(found("aaa", "aaaa", 1), Some((0..0, "a")));
        assert_eq!(found("aaa", "aaaa", 3), Some((2..2, "a")));
        assert_eq!(found("aaaa", "aaa", 1), Some((1..2, "")));
        assert_eq!(found("teh end", "the end", 3), Some((1..3, "he")));
        assert_eq!(found("one two", "one ", 4), Some((4..7, "")));
        assert_eq!(found("", "日本", 6), Some((0..0, "日本")));
        assert_eq!(found("日木", "日本", 6), Some((3..6, "本")));
        // While a composition goes on, the caret may stand within it.
        assert_eq!(found("ab", "a日本b", 4), Some((1..1, "日本")));
    }
}
