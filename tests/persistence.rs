//! Draft persistence and transaction boundaries.
use slint_math_input::{Action, Direction, Editor};

#[test]
fn disk_round_trip_and_atomic_replacement_preserve_a_half_finished_expression() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("local_artifacts/test_runs");
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(format!("draft-{}.json", std::process::id()));
    let mut editor = Editor::new();
    editor.apply(Action::Insert("(1/".into())).unwrap();
    editor.save_draft_to(&path).unwrap();
    let restored = Editor::load_draft_from(&path).unwrap();
    assert_eq!(restored.draft().unwrap(), editor.draft().unwrap());
    editor.apply(Action::Insert("2".into())).unwrap();
    editor.save_draft_to(&path).unwrap();
    assert_eq!(
        Editor::load_draft_from(&path).unwrap().draft().unwrap(),
        editor.draft().unwrap()
    );
    std::fs::remove_file(&path).unwrap();
}
#[test]
fn draft_restore_is_undoable_and_invalid_restore_is_atomic() {
    let mut source = Editor::new();
    source.apply(Action::Insert("1/".into())).unwrap();
    let mut target = Editor::new();
    target.apply(Action::Insert("abc".into())).unwrap();
    let before = target.draft().unwrap();
    target.restore_draft(&source.draft().unwrap()).unwrap();
    assert_eq!(target.draft().unwrap(), source.draft().unwrap());
    target.apply(Action::Undo).unwrap();
    assert_eq!(target.draft().unwrap(), before);
    assert!(target.restore_draft("{bad json}").is_err());
    assert_eq!(target.draft().unwrap(), before);
}

#[test]
fn restoring_a_draft_with_the_same_formula_restores_selection_through_history() {
    let mut editor = Editor::new();
    editor.import_latex(r"\frac{a}{b}").unwrap();
    editor.apply(Action::RootHome(false)).unwrap();
    editor.apply(Action::Move(Direction::Right, false)).unwrap();
    editor.apply(Action::End(true)).unwrap();
    let saved = editor.draft().unwrap();
    editor.apply(Action::RootEnd(false)).unwrap();
    let before = editor.draft().unwrap();

    editor.restore_draft(&saved).unwrap();
    assert_eq!(editor.draft().unwrap(), saved);
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.draft().unwrap(), before);
    editor.restore_draft(&before).unwrap();
    editor.apply(Action::Redo).unwrap();
    assert_eq!(editor.draft().unwrap(), saved);
}

#[test]
fn reimporting_the_same_latex_restores_the_previous_selection_on_undo() {
    let mut editor = Editor::new();
    editor.import_latex("x+y").unwrap();
    editor.apply(Action::Move(Direction::Left, true)).unwrap();
    let selected = editor.draft().unwrap();
    editor.import_latex("x+y").unwrap();
    assert!(!editor.has_selection());
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.draft().unwrap(), selected);
}

#[test]
fn latex_paste_into_a_restored_draft_only_uses_ids_for_inserted_rows() {
    let mut source = Editor::new();
    source.import_latex("x").unwrap();
    source.apply(Action::SelectAll).unwrap();
    let mut draft: serde_json::Value = serde_json::from_str(&source.draft().unwrap()).unwrap();
    draft["state"]["next_id"] = 999_999_999u64.into();
    let mut editor = Editor::from_draft(&draft.to_string()).unwrap();
    let before = editor.draft().unwrap();

    // There is room for a radicand, but not for both rows of a fraction.
    assert!(editor.paste_latex(r"\frac{a}{b}").is_err());
    assert_eq!(editor.draft().unwrap(), before);
    editor.paste_latex(r"\sqrt{x}").unwrap();
    assert_eq!(editor.latex().unwrap(), r"\sqrt{x}");
    editor.apply(Action::SelectAll).unwrap();
    let selected = editor.draft().unwrap();

    editor.paste("$$").unwrap();
    editor.paste_latex("{}").unwrap();
    assert_eq!(editor.draft().unwrap(), selected);
    for (fragment, expected) in [("{{a}}", "a"), (r"\text{ }", r"\text{ }")] {
        editor.paste_latex(fragment).unwrap();
        assert_eq!(editor.latex().unwrap(), expected);
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.draft().unwrap(), selected);
    }
}

#[test]
fn undoing_draft_restore_recovers_a_live_shortcut_even_when_the_formula_is_equal() {
    let mut editor = Editor::new();
    editor.structured_typing = true;
    editor.apply(Action::Insert("sqrt".into())).unwrap();
    let saved = editor.draft().unwrap();
    editor.restore_draft(&saved).unwrap();
    editor.apply(Action::Undo).unwrap();
    editor.apply(Action::Insert("(3)/2".into())).unwrap();
    assert_eq!(editor.latex().unwrap(), r"\frac{\sqrt{3}}{2}");
}

#[test]
fn shortcut_undo_and_redo_only_restore_loadable_drafts_at_the_node_limit() {
    for count in [9_999, 10_000] {
        let mut editor = Editor::new();
        editor.structured_typing = true;
        let prefix = "0".repeat(count - 1);
        editor.import_latex(&format!("{prefix}p")).unwrap();
        let before = editor.draft().unwrap();
        editor.apply(Action::Insert("i".into())).unwrap();
        assert_eq!(editor.latex().unwrap(), format!(r"{prefix}\pi"));
        let expanded = editor.draft().unwrap();

        editor.apply(Action::Undo).unwrap();
        editor.validate().unwrap();
        let undone = editor.draft().unwrap();
        assert_eq!(
            Editor::from_draft(&undone).unwrap().draft().unwrap(),
            undone
        );
        if count == 10_000 {
            assert_eq!(undone, before);
        } else {
            assert_eq!(editor.latex().unwrap(), format!("{prefix}pi"));
            editor.apply(Action::Undo).unwrap();
            assert_eq!(editor.draft().unwrap(), before);
            editor.apply(Action::Redo).unwrap();
            assert_eq!(editor.draft().unwrap(), undone);
        }
        editor.apply(Action::Redo).unwrap();
        assert_eq!(editor.draft().unwrap(), expanded);
    }
}

#[test]
fn spoken_summary_distinguishes_nested_slots() {
    let mut editor = Editor::new();
    editor.import_latex(r"\frac{x^{2}}{}").unwrap();
    let spoken = editor.spoken_text();
    assert!(spoken.contains("superscript"));
    assert!(spoken.contains("denominator blank"));
}

#[test]
fn deep_valid_drafts_restore_and_excessive_json_is_rejected_before_recursion() {
    let mut editor = Editor::new();
    editor
        .import_latex(&format!("{}x{}", r"\sqrt{".repeat(64), "}".repeat(64)))
        .unwrap();
    let draft = editor.draft().unwrap();
    assert_eq!(Editor::from_draft(&draft).unwrap().draft().unwrap(), draft);
    let too_deep = format!("{}0{}", "[".repeat(513), "]".repeat(513));
    assert!(
        Editor::from_draft(&too_deep)
            .unwrap_err()
            .message
            .contains("nesting limit")
    );
    let before = editor.draft().unwrap();
    assert!(editor.restore_draft(&(draft + " trailing")).is_err());
    assert_eq!(editor.draft().unwrap(), before);
}
