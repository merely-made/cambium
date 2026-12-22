use super::*;
use scenograph::SortKey;
use scenograph::filter::{Condition, FilterOp};

#[test]
fn a_filter_and_a_grouping_are_one_undo_step_each_and_reopen_from_the_save() {
    let mut editor = ProjectionEditor::new(valid_draft());
    let keep = vec![Condition::new("shelf", FilterOp::IsNotEmpty, None)];
    editor.reduce(DraftEdit::SetFilter(keep.clone()), 0);
    editor.reduce(DraftEdit::SetGroup(vec![SortKey::ascending("shelf")]), 5);
    editor.reduce(DraftEdit::SetGroup(vec![SortKey::descending("shelf")]), 10);
    let saved = editor
        .draft()
        .to_definition()
        .unwrap()
        .to_json_bytes()
        .unwrap();
    let reopened: scenograph::ProjectionDefinition = serde_json::from_slice(&saved).unwrap();
    assert_eq!(reopened.reading.filter, keep);
    assert_eq!(reopened.reading.group, [SortKey::descending("shelf")]);
    assert!(editor.undo());
    assert_eq!(editor.draft().reading.group, [SortKey::ascending("shelf")]);
    assert!(editor.undo());
    assert!(editor.draft().reading.group.is_empty());
    assert!(editor.undo());
    assert!(editor.draft().reading.filter.is_empty());
    assert!(!editor.can_undo());
}

#[test]
fn each_sort_is_one_undo_step_even_inside_the_coalescing_window() {
    let mut editor = ProjectionEditor::new(valid_draft());
    editor.reduce(DraftEdit::SetSort(vec![SortKey::ascending("score")]), 0);
    editor.reduce(DraftEdit::SetSort(vec![SortKey::descending("score")]), 10);
    assert_eq!(editor.draft().reading.sort, [SortKey::descending("score")]);
    assert!(editor.undo());
    assert_eq!(editor.draft().reading.sort, [SortKey::ascending("score")]);
    assert!(editor.undo());
    assert!(editor.draft().reading.sort.is_empty());
    assert!(!editor.can_undo());
    assert!(editor.redo());
    let saved = editor.draft().to_definition().unwrap();
    let json = String::from_utf8(saved.to_json_bytes().unwrap()).unwrap();
    assert!(json.contains(r#""sort":[{"field":"score"}]"#), "{json}");
}
