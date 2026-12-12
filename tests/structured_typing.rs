//! User-level continuous typing: command expansion, fields, grouping and history.
use slint_math_input::{Action, Direction, Editor, Position, Template, catalog};

fn editor() -> Editor {
    let mut editor = Editor::new();
    editor.structured_typing = true;
    editor
}
fn typed(editor: &mut Editor, text: &str) {
    for ch in text.chars() {
        editor.apply(Action::Insert(ch.to_string())).unwrap();
        editor.validate().unwrap();
    }
}

#[test]
fn longer_commands_survive_an_earlier_symbol_or_template_expansion() {
    for name in [
        "epsilon",
        "exists",
        "upsilon",
        "varepsilon",
        "Upsilon",
        "simeq",
        "subseteq",
        "supseteq",
        "subsetneq",
        "supsetneq",
        "nexists",
        "coloneqq",
        "cdots",
        "binomialdist",
        "chisqdist",
        "loggamma",
        "setminus",
    ] {
        assert!(catalog::is_typing_command(name));
        let mut reference = Editor::new();
        reference.import_latex(&format!(r"a+\{name}+b")).unwrap();
        for structured in [false, true] {
            let mut keys = Editor::new();
            keys.structured_typing = structured;
            keys.import_latex("a++b").unwrap();
            keys.set_position(
                Position {
                    offset: 2,
                    ..keys.cursor()
                },
                false,
            )
            .unwrap();
            let mut batch = keys.clone();
            typed(&mut keys, name);
            batch.paste(name).unwrap();
            assert_eq!(
                keys.latex_preview(),
                reference.latex().unwrap(),
                "{name}, structured={structured}"
            );
            assert_eq!(keys.draft().unwrap(), batch.draft().unwrap());
            batch.apply(Action::Undo).unwrap();
            assert_eq!(batch.latex().unwrap(), "a++b");
        }
    }
}

#[test]
fn explicit_command_boundaries_survive_a_longer_match_and_literal_undo() {
    for (keys, expected, literal) in [
        (r"a\sinh", r"a\sinh", r"a\backslash sinh"),
        (r"\subseteq", r"\subseteq", r"\backslash subseteq"),
        (r"\epsilon", r"\epsilon", r"\backslash epsilon"),
        (r"a\varepsilon", r"a\varepsilon", r"a\backslash varepsilon"),
    ] {
        let mut structured = editor();
        let mut plain = Editor::new();
        for ed in [&mut plain, &mut structured] {
            typed(ed, keys);
            assert_eq!(ed.latex().unwrap(), expected, "{keys}");
        }
        structured.apply(Action::Undo).unwrap();
        assert_eq!(structured.latex().unwrap(), literal);
        structured.apply(Action::Redo).unwrap();
        assert_eq!(structured.latex().unwrap(), expected);
    }
}

#[test]
fn continuing_a_shortcut_respects_history_and_explicit_boundaries() {
    let mut editor = editor();
    typed(&mut editor, "subset");
    assert_eq!(editor.latex().unwrap(), r"\subset");
    typed(&mut editor, "e");
    editor.apply(Action::Undo).unwrap();
    editor.apply(Action::Redo).unwrap();
    typed(&mut editor, "q");
    assert_eq!(editor.latex().unwrap(), r"\subseteq");
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.latex().unwrap(), "subseteq");
    editor.apply(Action::Redo).unwrap();
    typed(&mut editor, "+subset eq");
    assert_eq!(editor.latex().unwrap(), r"\subseteq +\subset eq");

    editor.import_latex(r"\subset").unwrap();
    typed(&mut editor, "eq");
    assert_eq!(editor.latex().unwrap(), r"\subset eq");
}

#[test]
fn logarithm_typing_and_catalog_share_base_and_argument_fields() {
    for entry in [None, Some("log-base"), Some("fn-log")] {
        let mut editor = editor();
        if let Some(entry) = entry {
            editor.insert_catalog(entry).unwrap();
        } else {
            typed(&mut editor, "log");
        }
        assert!(editor.latex().is_err());
        let base = editor.cursor().row;
        typed(&mut editor, "n+1");
        assert_eq!(editor.cursor().row, base);
        editor.apply(Action::NextField(false)).unwrap();
        let argument = editor.cursor().row;
        assert_ne!(argument, base);
        typed(&mut editor, "x");
        assert_eq!(editor.latex().unwrap(), r"\log_{n+1}\left(x\right)");
        editor.apply(Action::NextField(true)).unwrap();
        assert_eq!(editor.cursor().row, base);
    }
}

#[test]
fn a_powered_logarithm_returns_from_its_exponent_to_its_argument() {
    let mut editor = editor();
    editor.import_latex(r"\log^{2}\left(x\right)").unwrap();
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    editor.apply(Action::NextField(true)).unwrap();
    let mut exponent = editor.clone();
    typed(&mut exponent, "q");
    assert_eq!(exponent.latex().unwrap(), r"\log^{2q}\left(x\right)");
    editor.apply(Action::NextField(false)).unwrap();
    typed(&mut editor, "q");
    assert_eq!(editor.latex().unwrap(), r"\log^{2}\left(qx\right)");
}

#[test]
fn a_square_group_after_a_logarithm_keeps_its_own_fields_and_delimiters() {
    let mut editor = editor();
    editor.import_latex(r"\log_{2}\left.x\right]").unwrap();
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    typed(&mut editor, "y");
    assert_eq!(editor.latex_preview(), r"\log_{2}\left.xy\right]");
    assert!(editor.latex().is_err());
    editor.apply(Action::NextField(true)).unwrap();
    typed(&mut editor, "q");
    assert_eq!(editor.latex().unwrap(), r"\log_{2}q\left[xy\right]");
}

#[test]
fn separate_groups_exit_at_their_own_left_edge() {
    for (source, expected) in [
        (r"\log_{2}\left[x\right]", r"\log_{2}q\left[x\right]"),
        (r"\log_{2}+\left(x\right)", r"\log_{2}+q\left(x\right)"),
        (r"\sin^{2}\left(x\right)", r"\sin^{2}q\left(x\right)"),
        (
            r"\log_{2}\left(x\right)\left(y\right)",
            r"\log_{2}\left(x\right)q\left(y\right)",
        ),
    ] {
        let mut document = editor();
        document.import_latex(source).unwrap();
        document
            .apply(Action::Move(Direction::Left, false))
            .unwrap();
        document.apply(Action::NextField(true)).unwrap();
        typed(&mut document, "q");
        assert_eq!(document.latex().unwrap(), expected, "{source}");
    }
}

#[test]
fn explicitly_leaving_a_logarithm_stays_in_the_enclosing_numerator() {
    for (exit, expected) in [
        (
            Action::Insert(" ".into()),
            r"\frac{\log^{2}\left(x\right)q}{d}",
        ),
        (
            Action::Escape(Direction::Left),
            r"\frac{q\log^{2}\left(x\right)}{d}",
        ),
    ] {
        let mut editor = editor();
        editor
            .import_latex(r"\frac{\log^{2}\left(x\right)}{d}")
            .unwrap();
        editor.apply(Action::RootHome(false)).unwrap();
        editor.apply(Action::Move(Direction::Right, false)).unwrap();
        editor.apply(Action::End(false)).unwrap();
        editor.apply(Action::Move(Direction::Left, false)).unwrap();
        if matches!(exit, Action::Insert(_)) {
            editor.apply(Action::NextField(true)).unwrap();
        }
        editor.apply(exit).unwrap();
        typed(&mut editor, "q");
        assert_eq!(editor.latex().unwrap(), expected);
    }
}

#[test]
fn bidirectional_log_fields_agree_after_typing_catalog_import_and_restore() {
    let source = r"\log_{b}^{2}\left(x\right)";
    let mut keyboard = editor();
    typed(&mut keyboard, "logb^2");
    keyboard.apply(Action::NextField(false)).unwrap();
    typed(&mut keyboard, "x");
    let mut catalog = editor();
    catalog.insert_catalog("log-base").unwrap();
    typed(&mut catalog, "b");
    catalog.apply(Action::Template(Template::Power)).unwrap();
    typed(&mut catalog, "2");
    catalog.apply(Action::NextField(false)).unwrap();
    typed(&mut catalog, "x");
    let mut imported = editor();
    imported.import_latex(source).unwrap();
    for (origin, mut document) in [
        ("keyboard", keyboard),
        ("catalog", catalog),
        ("LaTeX", imported),
    ] {
        assert_eq!(document.latex().unwrap(), source, "{origin}");
        document.apply(Action::RootEnd(false)).unwrap();
        document
            .apply(Action::Move(Direction::Left, false))
            .unwrap();
        document.apply(Action::NextField(true)).unwrap();
        let mut restored = editor();
        restored.restore_draft(&document.draft().unwrap()).unwrap();
        for mut version in [document, restored] {
            version.apply(Action::NextField(true)).unwrap();
            typed(&mut version, "q");
            version.apply(Action::NextField(false)).unwrap();
            typed(&mut version, "r");
            version.apply(Action::NextField(false)).unwrap();
            typed(&mut version, "s");
            assert_eq!(
                version.latex().unwrap(),
                r"\log_{bq}^{r2}\left(sx\right)",
                "{origin}"
            );
        }
    }
}

#[test]
fn written_log_syntax_survives_automatic_expansion() {
    for (text, expected) in [
        ("log_2(x)", r"\log_{2}\left(x\right)"),
        ("log(x)", r"\log \left(x\right)"),
        ("log_(n+1)(x)", r"\log_{\left(n+1\right)}\left(x\right)"),
    ] {
        let mut editor = editor();
        typed(&mut editor, text);
        assert_eq!(
            editor
                .latex()
                .unwrap_or_else(|error| panic!("{text}: {error}")),
            expected,
            "{text}"
        );
    }
}

#[test]
fn root_parentheses_close_the_root_before_the_next_operator() {
    for (text, expected) in [
        ("sqrt(3)/2", r"\frac{\sqrt{3}}{2}"),
        ("√(3)/2", r"\frac{\sqrt{3}}{2}"),
        ("sqrt(3)+x", r"\sqrt{3}+x"),
        ("sqrt(sqrt(3))/2", r"\frac{\sqrt{\sqrt{3}}}{2}"),
        ("sqrt((a+b))/2", r"\frac{\sqrt{\left(a+b\right)}}{2}"),
    ] {
        let mut editor = editor();
        typed(&mut editor, text);
        assert_eq!(editor.latex().unwrap(), expected, "{text}");
    }
}

#[test]
fn typed_root_and_logarithm_delimiters_close_after_nested_fields() {
    for (input, expected) in [
        ("sqrt(x^2)/2", r"\frac{\sqrt{x^{2}}}{2}"),
        ("sqrt(1/2)/3", r"\frac{\sqrt{\frac{1}{2}}}{3}"),
        ("log2(x^2)+y", r"\log_{2}\left(x^{2}\right)+y"),
    ] {
        let mut keys = editor();
        typed(&mut keys, input);
        assert_eq!(keys.latex().unwrap(), expected, "{input}");
        let mut batch = editor();
        let empty = batch.draft().unwrap();
        batch.apply(Action::Insert(input.into())).unwrap();
        let completed = keys.draft().unwrap();
        assert_eq!(batch.draft().unwrap(), completed);
        batch.apply(Action::Undo).unwrap();
        assert_eq!(batch.draft().unwrap(), empty);
        batch.apply(Action::Redo).unwrap();
        assert_eq!(batch.draft().unwrap(), completed);
    }
}

#[test]
fn tab_visits_fields_and_space_exits_without_moving_through_their_text() {
    let mut editor = editor();
    editor.apply(Action::Template(Template::Fraction)).unwrap();
    let numerator = editor.cursor().row;
    typed(&mut editor, "a+b");
    editor.apply(Action::NextField(false)).unwrap();
    let denominator = editor.cursor().row;
    assert_ne!(numerator, denominator);
    typed(&mut editor, "23");
    editor.apply(Action::NextField(true)).unwrap();
    assert_eq!(editor.cursor().row, numerator);
    editor.apply(Action::NextField(false)).unwrap();
    editor.apply(Action::Home(false)).unwrap();
    typed(&mut editor, " ");
    assert!(editor.at_root());
    typed(&mut editor, "+x");
    assert_eq!(editor.latex().unwrap(), r"\frac{a+b}{23}+x");
}

#[test]
fn undo_restores_literal_command_then_redo_restores_its_template() {
    for word in ["log", "sqrt", "sum", "lim", "sin"] {
        let mut editor = editor();
        typed(&mut editor, word);
        let expanded = editor.latex_preview();
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.latex_preview(), word, "{word}");
        editor.apply(Action::Redo).unwrap();
        assert_eq!(editor.latex_preview(), expanded, "{word}");
    }
}

#[test]
fn redoing_a_typed_shortcut_restores_its_continuation() {
    for (prefix, suffix, expected) in [
        ("log", "(x)", r"\log \left(x\right)"),
        ("sqrt", "(3)/2", r"\frac{\sqrt{3}}{2}"),
    ] {
        let mut editor = editor();
        typed(&mut editor, prefix);
        let mut uninterrupted = editor.clone();
        typed(&mut uninterrupted, suffix);

        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.latex_preview(), prefix);
        editor.apply(Action::Redo).unwrap();
        typed(&mut editor, suffix);
        assert_eq!(editor.latex().unwrap(), expected);
        assert_eq!(editor.draft().unwrap(), uninterrupted.draft().unwrap());
    }
}

#[test]
fn undo_restores_a_typing_separator_before_retyping() {
    let mut editor = editor();
    typed(&mut editor, "p i");
    assert_eq!(editor.latex().unwrap(), "pi");
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.latex().unwrap(), "p");
    typed(&mut editor, "i");
    assert_eq!(editor.latex().unwrap(), "pi");
}

#[test]
fn undoing_document_replacement_restores_the_shortcut_at_the_caret() {
    let saved = Editor::new().draft().unwrap();
    for operation in ["import", "paste", "restore"] {
        let mut editor = editor();
        typed(&mut editor, "sqrt");
        match operation {
            "import" => editor.import_latex(r"\alpha").unwrap(),
            "paste" => editor.paste(r"\alpha").unwrap(),
            "restore" => editor.restore_draft(&saved).unwrap(),
            _ => unreachable!(),
        }
        editor.apply(Action::Undo).unwrap();
        typed(&mut editor, "(3)/2");
        assert_eq!(
            editor.latex().unwrap(),
            r"\frac{\sqrt{3}}{2}",
            "{operation}"
        );
    }
}

#[test]
fn exponent_scope_and_longer_function_names_remain_stable() {
    let mut editor = editor();
    typed(&mut editor, "P^n+m");
    assert_eq!(editor.latex().unwrap(), "P^{n+m}");
    editor.apply(Action::Escape(Direction::Right)).unwrap();
    typed(&mut editor, "+q");
    assert_eq!(editor.latex().unwrap(), "P^{n+m}+q");
    let mut editor = self::editor();
    typed(&mut editor, "sinh(x)");
    assert_eq!(editor.latex().unwrap(), r"\sinh \left(x\right)");
}

#[test]
fn a_draft_keeps_template_fields_and_the_hosts_typing_policy() {
    let mut editor = editor();
    typed(&mut editor, "log");
    let draft = editor.draft().unwrap();
    editor.restore_draft(&draft).unwrap();
    assert!(editor.structured_typing);
    typed(&mut editor, "2");
    editor.apply(Action::NextField(false)).unwrap();
    typed(&mut editor, "x");
    assert_eq!(editor.latex().unwrap(), r"\log_{2}\left(x\right)");
}

fn log_with_base() -> Editor {
    let mut editor = editor();
    typed(&mut editor, "log2");
    editor
}

fn select_log_operator(editor: &mut Editor) {
    editor.apply(Action::RootHome(false)).unwrap();
    editor.apply(Action::Move(Direction::Right, true)).unwrap();
    assert_eq!(editor.copy_latex(), r"\log_{2}");
}

#[test]
fn opening_parenthesis_wraps_a_selection_before_an_unused_argument() {
    let mut editor = log_with_base();
    select_log_operator(&mut editor);
    let mut from_template = editor.clone();
    from_template.insert_catalog("parentheses").unwrap();
    let before = editor.draft().unwrap();
    typed(&mut editor, "(");
    assert_eq!(editor.draft().unwrap(), from_template.draft().unwrap());
    assert!(!editor.has_selection());
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.draft().unwrap(), before);
    editor.apply(Action::Redo).unwrap();
    editor.apply(Action::End(false)).unwrap();
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    typed(&mut editor, "y");
    assert_eq!(
        editor.latex().unwrap(),
        r"\left(\log_{2}\left(y\right)\right)"
    );
}

#[test]
fn completing_an_opening_at_a_collapsed_selection_clears_its_anchor() {
    let mut editor = log_with_base();
    editor.apply(Action::RootHome(false)).unwrap();
    editor.apply(Action::Move(Direction::Right, true)).unwrap();
    let gap = editor.cursor();
    editor.set_position(gap, false).unwrap();
    editor.set_position(gap, true).unwrap();
    assert!(!editor.has_selection());
    typed(&mut editor, "(x)");
    assert_eq!(editor.latex().unwrap(), r"\log_{2}\left(x\right)");
    assert!(editor.at_root());
}

#[test]
fn deleting_the_log_preserves_an_explicit_delimiter_with_the_same_appearance() {
    let automatic = log_with_base();
    let mut explicit = log_with_base();
    typed(&mut explicit, "()");
    explicit.apply(Action::RootHome(false)).unwrap();
    explicit
        .set_position(
            Position {
                offset: 1,
                ..explicit.cursor()
            },
            false,
        )
        .unwrap();
    explicit.apply(Action::Delete).unwrap();
    assert_eq!(automatic.latex_preview(), explicit.latex_preview());
    assert_eq!(explicit.latex_preview(), r"\log_{2}\left.\right)");

    for (source, expected) in [(automatic, ""), (explicit, r"\left.\right)")] {
        let saved = source.draft().unwrap();
        let draft: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(draft["version"], if expected.is_empty() { 2 } else { 1 });
        let mut restored = Editor::from_draft(&saved).unwrap();
        select_log_operator(&mut restored);
        let before = restored.draft().unwrap();
        restored.apply(Action::Backspace).unwrap();
        assert_eq!(restored.latex_preview(), expected);
        restored.apply(Action::Undo).unwrap();
        assert_eq!(restored.draft().unwrap(), before);
        restored.apply(Action::Redo).unwrap();
        assert_eq!(restored.latex_preview(), expected);
    }
}

#[test]
fn wrapping_the_log_moves_its_pending_argument_with_it() {
    for (template, expected) in [
        (Template::Root, r"\sqrt{\log_{2}\left.\right)}"),
        (Template::Fraction, r"\frac{\log_{2}\left.\right)}{}"),
    ] {
        let mut editor = log_with_base();
        select_log_operator(&mut editor);
        let before = editor.draft().unwrap();
        editor.apply(Action::Template(template)).unwrap();
        assert_eq!(editor.latex_preview(), expected);
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.draft().unwrap(), before);
        editor.apply(Action::Redo).unwrap();
        assert_eq!(editor.latex_preview(), expected);
    }

    let mut editor = log_with_base();
    editor.apply(Action::RootHome(false)).unwrap();
    editor
        .set_position(
            Position {
                offset: 1,
                ..editor.cursor()
            },
            false,
        )
        .unwrap();
    typed(&mut editor, "/");
    assert_eq!(editor.latex_preview(), r"\frac{\log_{2}\left.\right)}{}");
}

#[test]
fn square_captures_the_same_log_operand_with_and_without_selection() {
    let mut selected = log_with_base();
    select_log_operator(&mut selected);
    selected.apply(Action::Template(Template::Square)).unwrap();
    assert_eq!(selected.latex_preview(), r"{\log_{2}\left.\right)}^{2}");
    for offset in [1, 2] {
        let mut editor = log_with_base();
        editor.apply(Action::RootHome(false)).unwrap();
        editor
            .set_position(
                Position {
                    offset,
                    ..editor.cursor()
                },
                false,
            )
            .unwrap();
        let before = editor.draft().unwrap();
        editor.apply(Action::Template(Template::Square)).unwrap();
        assert_eq!(
            editor.draft().unwrap(),
            selected.draft().unwrap(),
            "{offset}"
        );
        assert!(editor.latex().is_err());
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.draft().unwrap(), before);
    }
}

#[test]
fn structural_templates_keep_a_selected_pending_argument_with_its_logarithm() {
    for (template, expected, after_edit) in [
        (
            Template::Square,
            r"{\log_{2}\left.\right)}^{2}",
            r"{\log_{2}\left.\right)}^{2}y",
        ),
        (
            Template::Fraction,
            r"\frac{\log_{2}\left.\right)}{}",
            r"\frac{\log_{2}\left.\right)}{y}",
        ),
    ] {
        let mut selected = log_with_base();
        selected.apply(Action::RootEnd(false)).unwrap();
        selected.apply(Action::Move(Direction::Left, true)).unwrap();
        assert_eq!(selected.copy_latex(), r"\left.\right)");
        let before = selected.draft().unwrap();
        let mut reference = log_with_base();
        select_log_operator(&mut reference);
        reference.apply(Action::Template(template.clone())).unwrap();
        selected.apply(Action::Template(template)).unwrap();
        assert_eq!(selected.latex_preview(), expected);
        assert_eq!(selected.draft().unwrap(), reference.draft().unwrap());
        selected.apply(Action::Undo).unwrap();
        assert_eq!(selected.draft().unwrap(), before);
        selected.apply(Action::Redo).unwrap();
        typed(&mut selected, "y");
        assert_eq!(selected.latex_preview(), after_edit);
    }

    // An explicit selection replacement can remove just the unused argument.
    let mut editor = log_with_base();
    editor.apply(Action::RootEnd(false)).unwrap();
    editor.apply(Action::Move(Direction::Left, true)).unwrap();
    typed(&mut editor, "y");
    assert_eq!(editor.latex().unwrap(), r"\log_{2}y");
}

#[test]
fn power_after_an_unused_argument_edits_its_operator() {
    let mut editor = log_with_base();
    editor.apply(Action::RootEnd(false)).unwrap();
    editor.apply(Action::Template(Template::Power)).unwrap();
    typed(&mut editor, "3");
    editor.apply(Action::NextField(false)).unwrap();
    typed(&mut editor, "x");
    assert_eq!(editor.latex().unwrap(), r"\log_{2}^{3}\left(x\right)");
}

#[test]
fn batched_input_sees_the_same_delimiters_as_single_keys() {
    let mut batch = log_with_base();
    batch.apply(Action::RootHome(false)).unwrap();
    batch
        .set_position(
            Position {
                offset: 1,
                ..batch.cursor()
            },
            false,
        )
        .unwrap();
    let before = batch.draft().unwrap();
    let mut keys = batch.clone();
    typed(&mut keys, "x(y");
    batch.apply(Action::Insert("x(y".into())).unwrap();
    assert_eq!(batch.latex_preview(), r"\log_{2}x\left(y\right.");
    assert!(batch.latex().is_err());
    assert_eq!(batch.draft().unwrap(), keys.draft().unwrap());
    batch.apply(Action::Undo).unwrap();
    assert_eq!(batch.draft().unwrap(), before);
    batch.apply(Action::Redo).unwrap();
    assert_eq!(batch.draft().unwrap(), keys.draft().unwrap());
}

#[test]
fn batched_input_checks_the_nesting_limit_before_a_typed_root_closes() {
    // The shortcut's opening parenthesis adds a temporary level until ')' arrives.
    let mut at_limit = editor();
    at_limit.apply(Action::Insert("(".repeat(62))).unwrap();
    let mut keys = at_limit.clone();
    typed(&mut keys, "sqrt(x)");
    at_limit.apply(Action::Insert("sqrt(x)".into())).unwrap();
    assert_eq!(at_limit.draft().unwrap(), keys.draft().unwrap());

    let mut over_limit = editor();
    over_limit.apply(Action::Insert("(".repeat(63))).unwrap();
    let saved = over_limit.draft().unwrap();
    let mut keys = over_limit.clone();
    typed(&mut keys, "sqrt");
    assert!(keys.apply(Action::Insert("(".into())).is_err());
    let error = over_limit
        .apply(Action::Insert("sqrt(x)".into()))
        .unwrap_err();
    assert!(error.message.contains("nesting limit"));
    assert_eq!(over_limit.draft().unwrap(), saved);
    assert!(over_limit.paste("sqrt(x)").is_err());
    assert_eq!(over_limit.draft().unwrap(), saved);
    over_limit.apply(Action::Undo).unwrap();
    assert_eq!(over_limit.latex_preview(), "");
    over_limit.apply(Action::Redo).unwrap();
    assert_eq!(over_limit.draft().unwrap(), saved);
}

#[test]
fn a_batch_of_right_first_delimiters_checks_the_depth_of_its_captured_content() {
    let mut editor = editor();
    let before = editor.draft().unwrap();
    editor.paste(&format!("{}x", ")".repeat(64))).unwrap();
    let accepted = editor.draft().unwrap();
    editor.apply(Action::Undo).unwrap();
    assert!(editor.paste(&format!("{}x", ")".repeat(65))).is_err());
    assert_eq!(editor.draft().unwrap(), before);
    editor.apply(Action::Redo).unwrap();
    assert_eq!(editor.draft().unwrap(), accepted);
}

#[test]
fn a_batch_ending_in_a_shortcut_is_one_undoable_edit() {
    let mut editor = editor();
    let empty = editor.draft().unwrap();
    editor.apply(Action::Insert("sqrt".into())).unwrap();
    editor.apply(Action::Undo).unwrap();
    assert_eq!(editor.draft().unwrap(), empty);
    editor.apply(Action::Redo).unwrap();
    typed(&mut editor, "(3)/2");
    assert_eq!(editor.latex().unwrap(), r"\frac{\sqrt{3}}{2}");
}

#[test]
fn pasting_the_last_letter_of_a_shortcut_is_one_undoable_edit() {
    for (prefix, suffix, latex) in [("p", "i", r"\pi"), ("m", "u", r"\mu"), ("si", "n", r"\sin")] {
        let mut editor = editor();
        typed(&mut editor, prefix);
        let before = editor.draft().unwrap();
        editor.paste(suffix).unwrap();
        assert_eq!(editor.latex().unwrap(), latex);
        let after = editor.draft().unwrap();
        editor.apply(Action::Undo).unwrap();
        assert_eq!(editor.draft().unwrap(), before);
        editor.apply(Action::Redo).unwrap();
        assert_eq!(editor.draft().unwrap(), after);
    }
}

#[test]
fn a_right_first_delimiter_starts_a_fresh_shortcut_outside_the_group() {
    for close in [')', ']', '}', '⌋', '⌉', '⟩'] {
        for prefix in ["ab ", "ab c"] {
            for (word, expected) in [("pi", r"\pi"), ("sin", r"\sin")] {
                let input = format!("{prefix}{close}{word}");
                let mut reference = editor();
                typed(&mut reference, &input.replace(' ', ""));
                assert!(reference.latex_preview().ends_with(expected));
                let mut separated = editor();
                typed(&mut separated, &input);
                assert_eq!(
                    separated.draft().unwrap(),
                    reference.draft().unwrap(),
                    "{input}"
                );
            }
        }
    }
}

#[test]
fn navigation_leaves_grouping_in_imported_roots_intact() {
    let source = r"\sqrt{\left(x\right)}";
    for exit in [Action::NextField(false), Action::Escape(Direction::Right)] {
        let mut editor = editor();
        editor.import_latex(source).unwrap();
        let mut editor = Editor::from_draft(&editor.draft().unwrap()).unwrap();
        editor.structured_typing = true;
        editor.apply(Action::Move(Direction::Left, false)).unwrap();
        editor.apply(Action::Move(Direction::Left, false)).unwrap();
        let group = editor.cursor().row;
        editor.apply(exit).unwrap();
        assert_ne!(editor.cursor().row, group);
        assert_eq!(editor.latex().unwrap(), source);
        assert!(!editor.can_undo());
    }
}

#[test]
fn arrow_navigation_leaves_an_imported_half_delimiter_incomplete() {
    let source = r"\log_{2}\left.x\right)";
    let mut editor = editor();
    editor.import_latex(source).unwrap();
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    assert_eq!(editor.latex_preview(), source);
    assert!(editor.latex().is_err());
}

#[test]
fn unfinished_root_shortcuts_survive_draft_restore() {
    let mut editor = editor();
    typed(&mut editor, "sqrt(3");
    let saved = editor.draft().unwrap();
    let draft: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(draft["version"], 2);
    let mut restored = Editor::from_draft(&saved).unwrap();
    restored.structured_typing = true;
    typed(&mut restored, ")/2");
    assert_eq!(restored.latex().unwrap(), r"\frac{\sqrt{3}}{2}");

    let mut editor = self::editor();
    editor.import_latex(r"\sqrt{}").unwrap();
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    typed(&mut editor, "(3)");
    assert_eq!(editor.latex().unwrap(), r"\sqrt{\left(3\right)}");
}

#[test]
fn closing_a_typed_root_at_the_caret_keeps_the_following_term() {
    let mut editor = editor();
    typed(&mut editor, "sqrt(12");
    editor.apply(Action::Move(Direction::Left, false)).unwrap();
    typed(&mut editor, ")+");
    assert_eq!(editor.latex().unwrap(), r"\sqrt{1}+2");
}

#[test]
fn version_one_drafts_keep_ambiguous_delimiters_and_completed_formulas() {
    let mut editor = editor();
    editor.import_latex(r"\log_{2}\left.\right)").unwrap();
    let draft: serde_json::Value = serde_json::from_str(&editor.draft().unwrap()).unwrap();
    assert_eq!(draft["version"], 1);
    let mut restored = Editor::from_draft(&draft.to_string()).unwrap();
    select_log_operator(&mut restored);
    restored.apply(Action::Delete).unwrap();
    assert_eq!(restored.latex_preview(), r"\left.\right)");

    let mut completed = log_with_base();
    completed.apply(Action::NextField(false)).unwrap();
    typed(&mut completed, "x");
    let draft: serde_json::Value = serde_json::from_str(&completed.draft().unwrap()).unwrap();
    assert_eq!(draft["version"], 1);
    assert!(draft["state"]["root"]["nodes"][1].get("pending").is_none());
    let mut imported = Editor::new();
    imported.import_latex(&completed.latex().unwrap()).unwrap();
    let imported: serde_json::Value = serde_json::from_str(&imported.draft().unwrap()).unwrap();
    assert_eq!(imported["version"], 1);
    assert_eq!(
        draft["state"]["root"]["nodes"][1]["kind"],
        imported["state"]["root"]["nodes"][1]["kind"]
    );
}

#[test]
fn malformed_pending_delimiter_drafts_are_rejected_atomically() {
    let mut editor = log_with_base();
    let before = editor.draft().unwrap();
    let valid: serde_json::Value = serde_json::from_str(&before).unwrap();
    let mut old_version = valid.clone();
    old_version["version"] = 1.into();
    assert!(editor.restore_draft(&old_version.to_string()).is_err());

    let mut wrong_owner = valid;
    wrong_owner["state"]["root"]["nodes"][1]["pending"]["log_argument"] = 0.into();
    assert!(editor.restore_draft(&wrong_owner.to_string()).is_err());
    assert_eq!(editor.draft().unwrap(), before);
}

#[test]
fn space_separates_shortcuts_and_slot_paste_keeps_auto_parentheses_complete() {
    let mut editor = editor();
    typed(&mut editor, "p i");
    assert_eq!(editor.latex().unwrap(), "pi");
    let mut editor = self::editor();
    typed(&mut editor, "log2");
    editor.apply(Action::NextField(false)).unwrap();
    editor.paste(r"\frac{1}{2}").unwrap();
    assert_eq!(editor.latex().unwrap(), r"\log_{2}\left(\frac{1}{2}\right)");
}

#[test]
fn editing_inside_a_logarithm_base_keeps_parentheses_at_the_caret() {
    let mut editor = editor();
    typed(&mut editor, "log12");
    let base = editor.cursor().row;
    editor.apply(Action::Home(false)).unwrap();
    typed(&mut editor, "(3)");
    assert_eq!(editor.cursor().row, base);
    editor.apply(Action::NextField(false)).unwrap();
    typed(&mut editor, "x");
    assert_eq!(
        editor.latex().unwrap(),
        r"\log_{\left(3\right)12}\left(x\right)"
    );
}

#[test]
fn leaving_a_function_argument_confirms_its_suggested_closing_parenthesis() {
    for field_key in [false, true] {
        for (source, expected) in [
            ("sin(x", r"\sin \left(x\right)+q"),
            ("sqrt(3", r"\sqrt{3}+q"),
        ] {
            let mut editor = editor();
            typed(&mut editor, source);
            assert!(editor.latex().is_err(), "unfinished: {source}");
            if field_key {
                editor.apply(Action::NextField(false)).unwrap();
            } else {
                typed(&mut editor, " ");
            }
            typed(&mut editor, "+q");
            assert_eq!(
                editor.latex().unwrap(),
                expected,
                "{source}, field={field_key}"
            );
        }
    }
}

#[cfg(feature = "slint-ui")]
#[test]
fn physical_and_onscreen_field_navigation_use_the_same_typing_policy() {
    use slint::platform::Key;
    use slint_math_input::gui::{ClipboardAccess, MathInputController};
    struct NoClipboard;
    impl ClipboardAccess for NoClipboard {
        fn read_text(&mut self) -> Result<String, slint_math_input::Error> {
            unreachable!("no clipboard read");
        }
        fn write_text(&mut self, _: String) -> Result<(), slint_math_input::Error> {
            unreachable!("no clipboard write");
        }
    }
    for onscreen in [false, true] {
        let mut input = MathInputController::with_clipboard(NoClipboard);
        input.editor.structured_typing = true;
        input.keypad("catalog:fraction", false);
        input.insert("a+b");
        let numerator = input.editor.cursor().row;
        if onscreen {
            input.keypad("key:next", false);
        } else {
            assert!(input.key(&char::from(Key::Tab).to_string(), false, false, false));
        }
        input.insert("2");
        assert_eq!(input.editor.latex().unwrap(), r"\frac{a+b}{2}");
        assert!(input.key(&char::from(Key::Tab).to_string(), false, true, false));
        assert_eq!(input.editor.cursor().row, numerator);
        input.insert(" ");
        assert!(input.editor.at_root());
        assert!(input.error.is_none());
    }
}
