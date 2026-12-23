use std::ops::Range;

use crate::controls::{TextFieldMode, TextInput, field_element, listening};
use crate::pod::GenetElement;
use crate::{AnyView, GenetCtx, el};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleRange {
    pub range: Range<usize>,
    pub class: String,
}

pub type FieldChild<State = TextInput, Action = ()> =
    Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

fn flatten(text: &str, styles: &[StyleRange]) -> Vec<(Range<usize>, Option<String>)> {
    let len = text.len();
    let mut ordered: Vec<&StyleRange> = styles
        .iter()
        .filter(|s| {
            s.range.start < s.range.end
                && s.range.end <= len
                && text.is_char_boundary(s.range.start)
                && text.is_char_boundary(s.range.end)
        })
        .collect();
    ordered.sort_by_key(|s| std::cmp::Reverse(s.range.end - s.range.start));
    let mut paint: Vec<Option<&str>> = vec![None; len];
    for s in ordered {
        for b in s.range.clone() {
            paint[b] = Some(s.class.as_str());
        }
    }
    let mut runs = Vec::new();
    let mut i = 0;
    while i < len {
        let class = paint[i];
        let start = i;
        while i < len && paint[i] == class {
            i += 1;
        }
        runs.push((start..i, class.map(str::to_string)));
    }
    runs
}

fn emit<State: 'static, Action: 'static>(
    kids: &mut Vec<FieldChild<State, Action>>,
    text: &str,
    runs: &[(Range<usize>, Option<String>)],
    lo: usize,
    hi: usize,
) {
    for (r, class) in runs {
        let start = r.start.max(lo);
        let end = r.end.min(hi);
        if start >= end {
            continue;
        }
        let slice = text[start..end].to_string();
        match class {
            Some(c) => kids.push(Box::new(
                el::<_, State, Action>("span", slice).attr("class", c.clone()),
            )),
            None => kids.push(Box::new(slice)),
        }
    }
}

pub fn styled_text_children<State: 'static, Action: 'static>(
    text: &str,
    styles: &[StyleRange],
) -> Vec<FieldChild<State, Action>> {
    let runs = flatten(text, styles);
    let mut kids = Vec::new();
    emit(&mut kids, text, &runs, 0, text.len());
    kids
}

pub(crate) fn field_children(input: &TextInput, styles: &[StyleRange]) -> Vec<FieldChild> {
    field_children_with(
        input,
        FieldLook {
            styles,
            ..FieldLook::default()
        },
    )
}

pub const FIELD_CARET_CLASS: &str = "field-caret";

pub const FIELD_PREEDIT_CLASS: &str = "field-preedit";

pub const FIELD_PLACEHOLDER_CLASS: &str = "field-placeholder";

/// Marks what a field shows that is not part of its value: a composition, a hint, a drawn caret.
pub const TRANSIENT_ATTRIBUTE: &str = "data-cambium-transient";

fn transient<State: 'static, Action: 'static>(
    text: &str,
    attributes: &[(&str, &str)],
) -> FieldChild<State, Action> {
    let mut span = el::<_, State, Action>("span", text.to_owned());
    for (name, value) in attributes {
        span = span.attr(*name, *value);
    }
    Box::new(span.attr(TRANSIENT_ATTRIBUTE, ""))
}

/// What a field shows besides its text.
#[derive(Clone, Copy, Default)]
pub(crate) struct FieldLook<'a> {
    pub styles: &'a [StyleRange],
    pub caret: bool,
    pub placeholder: Option<&'a str>,
}

pub(crate) fn field_children_with<State: 'static, Action: 'static>(
    input: &TextInput,
    look: FieldLook,
) -> Vec<FieldChild<State, Action>> {
    let text = &*input.shown_text();
    let (before, preedit, after) = input.render_parts();
    let start = before.len();
    let end = text.len() - after.len();
    // A style may tell what a secret holds.
    let styles = if input.is_secret() { &[] } else { look.styles };
    let runs = flatten(text, styles);

    let mut kids: Vec<FieldChild<State, Action>> = Vec::new();
    let split = look.caret || !preedit.is_empty() || start != end;
    emit(
        &mut kids,
        text,
        &runs,
        0,
        if split { start } else { text.len() },
    );
    let composing = !preedit.is_empty();
    let preedit_caret = if composing {
        input.caret_byte_in_render() - start
    } else {
        0
    };
    let underlined = [
        ("class", FIELD_PREEDIT_CLASS),
        ("style", "text-decoration-line: underline;"),
    ];
    if !preedit[..preedit_caret].is_empty() {
        kids.push(transient(&preedit[..preedit_caret], &underlined));
    }
    if look.caret {
        kids.push(transient("|", &[("class", FIELD_CARET_CLASS)]));
    }
    if !preedit[preedit_caret..].is_empty() {
        kids.push(transient(&preedit[preedit_caret..], &underlined));
    }
    if split {
        emit(&mut kids, text, &runs, end, text.len());
    }
    let ghost = input.ghost();
    if !ghost.is_empty() {
        let style = "color: #8b91a0; font-style: italic;";
        kids.push(transient(ghost, &[("style", style)]));
    } else if let Some(placeholder) = look.placeholder.filter(|_| text.is_empty() && !composing) {
        kids.push(transient(
            placeholder,
            &[("class", FIELD_PLACEHOLDER_CLASS)],
        ));
    } else if text.ends_with('\n') && (!split || end < text.len()) {
        // The line a last break starts has no height of its own. Browsers fill it as well.
        kids.push(transient("\u{200b}", &[]));
    }
    kids
}

pub fn caret_field_children<State: 'static, Action: 'static>(
    input: &TextInput,
    styles: &[StyleRange],
) -> Vec<FieldChild<State, Action>> {
    field_children_with(
        input,
        FieldLook {
            styles,
            caret: true,
            placeholder: None,
        },
    )
}

pub fn styled_textarea(input: &TextInput, styles: &[StyleRange]) -> crate::TextField {
    let mode = TextFieldMode::Multiline;
    listening(
        field_element(input, mode, field_children(input, styles)),
        mode,
    )
}

pub fn styled_text_field(input: &TextInput, styles: &[StyleRange]) -> crate::TextField {
    let mode = TextFieldMode::SingleLine;
    listening(
        field_element(input, mode, field_children(input, styles)),
        mode,
    )
}

pub fn caret_text_field(input: &TextInput, styles: &[StyleRange]) -> crate::TextField {
    let mode = TextFieldMode::SingleLine;
    listening(
        field_element(input, mode, caret_field_children(input, styles)),
        mode,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_empty_styles_is_one_unstyled_run() {
        assert_eq!(flatten("abcde", &[]), vec![(0..5, None)]);
    }

    #[test]
    fn flatten_innermost_wins() {
        let styles = vec![
            StyleRange {
                range: 0..10,
                class: "a".into(),
            },
            StyleRange {
                range: 2..5,
                class: "b".into(),
            },
        ];
        assert_eq!(
            flatten("abcdefghij", &styles),
            vec![
                (0..2, Some("a".into())),
                (2..5, Some("b".into())),
                (5..10, Some("a".into())),
            ]
        );
    }

    #[test]
    fn flatten_drops_out_of_range_styles() {
        let styles = vec![StyleRange {
            range: 3..99,
            class: "x".into(),
        }];
        assert_eq!(flatten("abcd", &styles), vec![(0..4, None)]);
    }

    #[test]
    fn flatten_ignores_ranges_that_split_utf8_and_preserves_overlapping_text() {
        let text = "aé🦀z";
        let styles = vec![
            StyleRange {
                range: 0..text.len(),
                class: "outer".into(),
            },
            StyleRange {
                range: 1..7,
                class: "inner".into(),
            },
            StyleRange {
                range: 2..5,
                class: "invalid".into(),
            },
            StyleRange {
                range: 6..99,
                class: "outside".into(),
            },
            StyleRange {
                range: Range { start: 7, end: 1 },
                class: "reversed".into(),
            },
        ];
        let runs = flatten(text, &styles);
        assert_eq!(
            runs,
            vec![
                (0..1, Some("outer".into())),
                (1..7, Some("inner".into())),
                (7..8, Some("outer".into())),
            ]
        );
        let rendered: String = runs.iter().map(|(range, _)| &text[range.clone()]).collect();
        assert_eq!(rendered, text);
        assert!(flatten("", &styles).is_empty());
    }

    #[test]
    fn readonly_styled_children_preserve_utf8_text_with_no_field_artifacts() {
        use crate::{DomHandle, runner::GenetAppRunner};
        use genet_scripted_dom::ScriptedDom;
        use layout_dom_api::{LayoutDom, LocalName, Namespace};
        use std::cell::RefCell;
        use std::rc::Rc;

        const SOURCE: &str = "aé🦀z\n";
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(
            dom.clone(),
            |_: &()| {
                el(
                    "pre",
                    styled_text_children::<(), ()>(
                        SOURCE,
                        &[
                            StyleRange {
                                range: 0..SOURCE.len(),
                                class: "outer".into(),
                            },
                            StyleRange {
                                range: 1..7,
                                class: "inner".into(),
                            },
                            StyleRange {
                                range: 2..5,
                                class: "invalid".into(),
                            },
                        ],
                    ),
                )
            },
            (),
        );
        let dom = runner.dom();
        let dom = dom.borrow();
        let mut rendered = String::new();
        let mut classes = Vec::new();
        for kid in dom.dom_children(runner.root()) {
            classes.push(
                dom.attribute(kid, &Namespace::from(""), &LocalName::from("class"))
                    .unwrap()
                    .to_owned(),
            );
            for text in dom.dom_children(kid) {
                rendered.push_str(dom.text(text).unwrap());
            }
        }
        assert_eq!(rendered, SOURCE);
        assert_eq!(classes, vec!["outer", "inner", "outer"]);
    }

    #[test]
    fn a_field_splits_its_text_only_where_something_stands_in_it() {
        use crate::{DomHandle, TextField, runner::GenetAppRunner};
        use genet_scripted_dom::ScriptedDom;
        use layout_dom_api::LayoutDom;
        use std::cell::RefCell;
        use std::rc::Rc;

        fn view(input: &TextInput) -> TextField {
            super::styled_textarea(input, &[])
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let mut runner = GenetAppRunner::new(dom.clone(), view, TextInput::new("one"));
        let mut shows = |change: fn(&mut TextInput)| -> Vec<String> {
            runner.update(change);
            let dom = dom.borrow();
            let children = dom.dom_children(runner.root());
            let text = |node| match dom.text(node) {
                Some(text) => text.to_owned(),
                None => format!(
                    "<{}>",
                    dom.text(dom.dom_children(node).next().unwrap()).unwrap()
                ),
            };
            children.map(text).collect()
        };
        assert_eq!(shows(|input| input.set_caret_byte(1, false)), ["one"]);
        assert_eq!(shows(|input| input.set_preedit("X")), ["o", "<X>", "ne"]);
        assert_eq!(shows(|input| input.set_preedit("")), ["one"]);
        assert_eq!(shows(|input| input.set_ghost("more")), ["one", "<more>"]);
        let end = |input: &mut TextInput| {
            input.set_ghost("");
            input.set_caret_byte(3, false);
            input.insert_str("\n");
        };
        assert_eq!(shows(end), ["one\n", "<\u{200b}>"]);
        assert_eq!(shows(|input| input.set_preedit("X")), ["one\n", "<X>"]);
    }

    #[test]
    fn caret_field_renders_the_caret_span_at_the_split() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use genet_scripted_dom::ScriptedDom;
        use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};

        use crate::runner::GenetAppRunner;
        use crate::{DomHandle, TextField};

        let mut input = TextInput::default();
        input.insert_str("abcd");
        input.set_caret_byte(2, false);

        fn view(s: &TextInput) -> TextField {
            super::caret_text_field(s, &[])
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(dom.clone(), view, input);

        let dom = runner.dom();
        let dom = dom.borrow();
        let kids: Vec<_> = dom.dom_children(runner.root()).collect();
        assert_eq!(kids.len(), 3, "text-before, caret span, text-after");
        assert_eq!(dom.text(kids[0]), Some("ab"));
        assert_eq!(dom.kind(kids[1]), NodeKind::Element);
        assert_eq!(
            dom.attribute(kids[1], &Namespace::from(""), &LocalName::from("class")),
            Some(super::FIELD_CARET_CLASS)
        );
        assert_eq!(dom.text(kids[2]), Some("cd"));
        let caret_text = dom.dom_children(kids[1]).next().unwrap();
        assert_eq!(dom.text(caret_text), Some("|"));
    }

    #[test]
    fn textbox_metadata_contains_committed_text_while_visual_runs_keep_transients() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use genet_scripted_dom::ScriptedDom;
        use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};

        use crate::runner::GenetAppRunner;
        use crate::{DomHandle, TextField};

        let mut input = TextInput::new("abc");
        input.set_caret_byte(1, false);
        input.set_preedit("XY");
        input.set_ghost("ghost");
        fn view(input: &TextInput) -> TextField {
            super::styled_text_field(
                input,
                &[StyleRange {
                    range: 0..3,
                    class: "syntax-token".into(),
                }],
            )
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(dom.clone(), view, input);
        let dom = runner.dom();
        let dom = dom.borrow();
        let field = runner.root();
        assert_eq!(
            dom.attribute(field, &Namespace::from(""), &LocalName::from("role")),
            Some("textbox")
        );
        assert_eq!(
            dom.attribute(
                field,
                &Namespace::from(""),
                &LocalName::from("data-cambium-text-value")
            ),
            Some("abc"),
            "preedit and ghost text do not enter the accessible committed value"
        );
        let children: Vec<_> = dom.dom_children(field).collect();
        assert_eq!(
            children.len(),
            4,
            "highlighted before/after, preedit, ghost"
        );
        assert_eq!(dom.kind(children[0]), NodeKind::Element);
        assert_eq!(
            dom.attribute(children[0], &Namespace::from(""), &LocalName::from("class")),
            Some("syntax-token")
        );
        assert_eq!(
            dom.attribute(children[1], &Namespace::from(""), &LocalName::from("class")),
            Some(FIELD_PREEDIT_CLASS)
        );
        assert_eq!(
            dom.dom_children(children[1])
                .filter_map(|child| dom.text(child))
                .collect::<String>(),
            "XY"
        );
        assert_eq!(
            dom.dom_children(children[3])
                .filter_map(|child| dom.text(child))
                .collect::<String>(),
            "ghost"
        );
        fn all_text(dom: &ScriptedDom, node: genet_scripted_dom::NodeId, out: &mut String) {
            if dom.kind(node) == NodeKind::Text {
                out.push_str(dom.text(node).unwrap_or(""));
            }
            for child in dom.dom_children(node) {
                all_text(dom, child, out);
            }
        }
        let mut rendered = String::new();
        all_text(&dom, field, &mut rendered);
        assert_eq!(rendered, "aXYbcghost");
    }

    #[test]
    fn multiline_textbox_exposes_multiline_semantics() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use genet_scripted_dom::ScriptedDom;
        use layout_dom_api::{LayoutDom, LocalName, Namespace};

        use crate::runner::GenetAppRunner;
        use crate::{DomHandle, TextField};

        fn view(input: &TextInput) -> TextField {
            super::styled_textarea(input, &[])
        }
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let runner = GenetAppRunner::new(dom.clone(), view, TextInput::new("first\nsecond"));
        let dom = runner.dom();
        let dom = dom.borrow();
        let field = runner.root();
        assert_eq!(
            dom.attribute(field, &Namespace::from(""), &LocalName::from("role")),
            Some("textbox")
        );
        assert_eq!(
            dom.attribute(
                field,
                &Namespace::from(""),
                &LocalName::from("aria-multiline")
            ),
            Some("true")
        );
        assert_eq!(
            dom.attribute(
                field,
                &Namespace::from(""),
                &LocalName::from("data-cambium-text-value")
            ),
            Some("first\nsecond")
        );
    }
}
