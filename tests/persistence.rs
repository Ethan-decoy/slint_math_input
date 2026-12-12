//! Draft persistence and transaction boundaries.
use slint_math_input::{Action, Direction, Editor, Template};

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
fn saving_to_a_long_valid_filename_keeps_the_draft_replaceable() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("local_artifacts/test_runs");
    std::fs::create_dir_all(&directory).unwrap();
    let name = format!("{}-{}.json", "draft".repeat(46), std::process::id());
    let path = directory.join(name);
    let mut editor = Editor::new();
    editor.save_draft_to(&path).unwrap();
    editor.apply(Action::Insert("x/".into())).unwrap();
    editor.save_draft_to(&path).unwrap();
    let loaded = Editor::load_draft_from(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(loaded.draft().unwrap(), editor.draft().unwrap());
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
fn script_and_operator_templates_only_allocate_rows_that_are_inserted() {
    for (source, template, new_rows, expected) in [
        ("x", Template::Power, 2, "x^{}"),
        ("x_1", Template::Power, 1, "x_{1}^{}"),
        ("x^2", Template::Power, 0, "x^{2}"),
        (r"\sum_1", Template::Subscript, 0, r"\sum_{1}"),
        (
            "",
            Template::LargeOperator {
                symbol: '∫',
                bounded: false,
            },
            0,
            r"\int",
        ),
    ] {
        let mut editor = Editor::new();
        editor.import_latex(source).unwrap();
        let mut draft: serde_json::Value = serde_json::from_str(&editor.draft().unwrap()).unwrap();
        draft["state"]["next_id"] = (1_000_000_000u64 - new_rows).into();
        let mut restored = Editor::from_draft(&draft.to_string()).unwrap();
        restored.apply(Action::Template(template)).unwrap();
        assert_eq!(restored.latex_preview(), expected);
        assert!(Editor::from_draft(&restored.draft().unwrap()).is_ok());
    }
}

#[test]
fn extended_commands_release_their_temporary_template_rows() {
    for (word, budget, expected) in [
        ("limsup", 2, r"\limsup_{}"),
        ("liminf", 2, r"\liminf_{}"),
        ("loggamma", 0, r"\operatorname{loggamma}"),
        ("binomialdist", 0, r"\operatorname{binomialdist}"),
    ] {
        let mut draft: serde_json::Value =
            serde_json::from_str(&Editor::new().draft().unwrap()).unwrap();
        draft["state"]["next_id"] = (1_000_000_000u64 - budget).into();
        let mut editor = Editor::from_draft(&draft.to_string()).unwrap();
        editor.structured_typing = true;
        editor.apply(Action::Insert(word.into())).unwrap();
        assert_eq!(editor.latex_preview(), expected);
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.latex_preview(), "");
        editor.apply(Action::Redo).unwrap();
        assert_eq!(editor.latex_preview(), expected);
    }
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
fn spoken_summary_marks_where_bounds_and_annotations_end() {
    let summarize = |source| {
        let mut editor = Editor::new();
        editor.import_latex(source).unwrap();
        editor
            .spoken_text()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    for (outside, inside) in [
        (r"\int_{0}^{1}x", r"\int_{0}^{1x}"),
        (r"\sum^{n}x", r"\sum^{nx}"),
        (r"\overset{a}{x}b", r"\overset{ab}{x}"),
        (r"\underset{n}{y}k", r"\underset{nk}{y}"),
    ] {
        assert_ne!(
            summarize(outside),
            summarize(inside),
            "{outside} vs {inside}"
        );
    }
    assert!(summarize(r"\int_{}^1").contains("lower bound blank"));
    assert!(!summarize(r"\int^1").contains("lower bound blank"));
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
