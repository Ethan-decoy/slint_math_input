//! Structural editing rules grounded in page observations and pinned DesQuill source.
use slint_math_input::{Action, Direction, Editor, Template};

fn insert(editor: &mut Editor, text: &str) {
    editor.apply(Action::Insert(text.into())).unwrap();
}
fn action(editor: &mut Editor, action: Action) {
    editor.apply(action).unwrap();
}

#[test]
fn denominator_boundary_backspace_removes_bar_and_preserves_both_rows() {
    let mut editor = Editor::new();
    insert(&mut editor, "12/34");
    action(&mut editor, Action::Home(false));
    action(&mut editor, Action::Backspace);
    assert_eq!(editor.latex().unwrap(), "1234");
    assert_eq!(editor.cursor().offset, 2);
    action(&mut editor, Action::Undo);
    assert_eq!(editor.latex().unwrap(), r"\frac{12}{34}");
}
#[test]
fn backspace_from_after_a_fraction_enters_its_denominator() {
    let mut editor = Editor::new();
    insert(&mut editor, "1/23");
    action(&mut editor, Action::Escape(Direction::Right));
    action(&mut editor, Action::Backspace);
    action(&mut editor, Action::Backspace);
    assert_eq!(editor.latex().unwrap(), r"\frac{1}{2}");
}

#[test]
fn desmos_keypad_trace_traverses_and_unwraps_a_fraction_without_losing_the_denominator() {
    let mut editor = Editor::new();
    insert(&mut editor, "1/2");
    for direction in [
        Direction::Right,
        Direction::Left,
        Direction::Left,
        Direction::Left,
    ] {
        action(&mut editor, Action::Move(direction, false));
    }
    action(&mut editor, Action::Backspace);
    assert_eq!(editor.latex_preview(), r"\frac{}{2}");
    action(&mut editor, Action::Backspace);
    assert_eq!(editor.latex().unwrap(), "2");
    assert_eq!(
        editor.cursor(),
        slint_math_input::Position { row: 0, offset: 0 }
    );
    action(&mut editor, Action::Undo);
    assert_eq!(editor.latex_preview(), r"\frac{}{2}");
}
#[test]
fn opening_bracket_captures_the_right_tail_and_closing_releases_the_remainder() {
    let mut editor = Editor::new();
    insert(&mut editor, "abcd");
    action(&mut editor, Action::Home(false));
    action(&mut editor, Action::Move(Direction::Right, false));
    insert(&mut editor, "(");
    assert_eq!(editor.latex_preview(), r"a\left(bcd\right.");
    action(&mut editor, Action::Move(Direction::Right, false));
    insert(&mut editor, ")");
    assert_eq!(editor.latex().unwrap(), r"a\left(b\right)cd");
}
#[test]
fn right_bracket_can_be_completed_by_its_left_partner() {
    let mut editor = Editor::new();
    insert(&mut editor, "x+1)");
    assert!(editor.latex().is_err());
    let saved = editor.draft().unwrap();
    let mut editor = Editor::from_draft(&saved).unwrap();
    action(&mut editor, Action::Home(false));
    insert(&mut editor, "(");
    assert_eq!(editor.latex().unwrap(), r"\left(x+1\right)");
}

#[test]
fn a_closing_delimiter_can_leave_a_completed_nested_field() {
    for (prefix, close, expected) in [
        ("(1/2", ")", r"\left(\frac{1}{2}\right)"),
        ("[x^2_1", "]", r"\left[x_{1}^{2}\right]"),
        ("|x^2", "|", r"\left|x^{2}\right|"),
        ("‖x^2", "‖", r"\left\lVert x^{2}\right\rVert"),
    ] {
        let mut editor = Editor::new();
        insert(&mut editor, prefix);
        let before = editor.draft().unwrap();
        insert(&mut editor, close);
        assert_eq!(editor.latex().unwrap(), expected, "{prefix}{close}");
        assert!(editor.at_root());
        action(&mut editor, Action::Undo);
        assert_eq!(editor.draft().unwrap(), before);
        action(&mut editor, Action::Redo);
        assert_eq!(editor.latex().unwrap(), expected);
        assert!(editor.at_root());
    }
}

#[test]
fn closing_through_a_nested_field_keeps_the_outer_tail_and_respects_inner_boundaries() {
    let mut editor = Editor::new();
    editor.import_latex(r"\left(x^2+z\right.").unwrap();
    action(&mut editor, Action::RootHome(false));
    for _ in 0..4 {
        action(&mut editor, Action::Move(Direction::Right, false));
    }
    action(&mut editor, Action::End(false));
    insert(&mut editor, ")");
    insert(&mut editor, "y");
    assert_eq!(editor.latex().unwrap(), r"\left(x^{2}\right)y+z");

    for prefix in ["([x^2", "(1/"] {
        let mut editor = Editor::new();
        insert(&mut editor, prefix);
        insert(&mut editor, ")");
        assert!(!editor.at_root(), "{prefix}");
        assert!(editor.latex().is_err(), "{prefix}");
    }
}

#[test]
fn retyping_a_missing_left_bar_repairs_the_existing_group() {
    for delimiter in ["|", "‖"] {
        let mut editor = Editor::new();
        insert(&mut editor, &format!("{delimiter}x{delimiter}"));
        let original = editor.latex().unwrap();
        action(&mut editor, Action::RootHome(false));
        action(&mut editor, Action::Delete);
        let incomplete = editor.draft().unwrap();
        assert!(editor.latex().is_err());
        insert(&mut editor, delimiter);
        assert_eq!(editor.latex().unwrap(), original);
        action(&mut editor, Action::Undo);
        assert_eq!(editor.draft().unwrap(), incomplete);
        action(&mut editor, Action::Redo);
        insert(&mut editor, "y");
        assert_eq!(editor.latex().unwrap(), original.replace('x', "yx"));
    }
}

#[test]
fn symmetric_delimiters_wrap_selection_even_inside_a_matching_group() {
    for (delimiter, template) in [("|", Template::Absolute), ("‖", Template::Norm)] {
        let mut editor = Editor::new();
        insert(&mut editor, &format!("{delimiter}x"));
        action(&mut editor, Action::Home(true));
        let selected = editor.draft().unwrap();
        let mut reference = editor.clone();
        action(&mut reference, Action::Template(template));
        insert(&mut editor, delimiter);
        assert_eq!(editor.draft().unwrap(), reference.draft().unwrap());
        assert!(!editor.has_selection());
        action(&mut editor, Action::Undo);
        assert_eq!(editor.draft().unwrap(), selected);
    }
}

#[test]
fn inequality_backspace_restores_the_strict_operator() {
    let mut editor = Editor::new();
    insert(&mut editor, "x<=");
    action(&mut editor, Action::Backspace);
    assert_eq!(editor.latex().unwrap(), "x<");
}
#[test]
fn typing_extends_function_names_and_prefers_the_longest_operator() {
    for (text, expected) in [("sinh", r"\sinh"), ("arcsin", r"\arcsin")] {
        let mut editor = Editor::new();
        insert(&mut editor, text);
        assert_eq!(editor.latex().unwrap(), expected);
    }
}
#[test]
fn entering_an_existing_script_does_not_duplicate_the_selected_fragment() {
    let mut editor = Editor::new();
    insert(&mut editor, "x^2");
    action(&mut editor, Action::Escape(Direction::Right));
    insert(&mut editor, "ab");
    action(&mut editor, Action::Move(Direction::Left, true));
    action(&mut editor, Action::Move(Direction::Left, true));
    insert(&mut editor, "^");
    assert_eq!(editor.latex().unwrap(), "x^{2ab}");
}

#[test]
fn plain_piecewise_and_list_paste_keep_their_visible_delimiters() {
    for (text, expected) in [
        ("{x<0:-x,x>=0:x}", r"\left\{x<0:-x,x\ge 0:x\right\}"),
        ("[1,2,3]", r"\left[1,2,3\right]"),
    ] {
        let mut editor = Editor::new();
        editor.paste(text).unwrap();
        assert_eq!(editor.latex().unwrap(), expected);
    }
}

#[test]
fn matrix_navigation_visits_adjacent_cells_and_preserves_columns() {
    let mut editor = Editor::new();
    editor
        .import_latex(r"\begin{bmatrix}1&2\\3&4\end{bmatrix}")
        .unwrap();
    action(&mut editor, Action::Move(Direction::Left, false));
    insert(&mut editor, "x");
    assert_eq!(
        editor.latex().unwrap(),
        r"\begin{bmatrix}1&2\\3&4x\end{bmatrix}"
    );
    action(&mut editor, Action::Move(Direction::Up, false));
    insert(&mut editor, "y");
    assert_eq!(
        editor.latex().unwrap(),
        r"\begin{bmatrix}1&2y\\3&4x\end{bmatrix}"
    );
}

#[test]
fn shrinking_a_matrix_moves_a_removed_cell_to_the_nearest_remaining_cell() {
    for (moves, row_delta, column_delta, expected) in [
        (2, 0, -1, r"\begin{bmatrix}&x\\&\\&\end{bmatrix}"),
        (6, -1, 0, r"\begin{bmatrix}&&\\x&&\end{bmatrix}"),
    ] {
        let mut editor = Editor::new();
        action(
            &mut editor,
            Action::Template(Template::Matrix {
                rows: 3,
                columns: 3,
            }),
        );
        for _ in 0..moves {
            action(&mut editor, Action::Move(Direction::Right, false));
        }
        let before = editor.draft().unwrap();
        action(
            &mut editor,
            Action::ResizeMatrix {
                row_delta,
                column_delta,
            },
        );
        action(&mut editor, Action::Undo);
        assert_eq!(editor.draft().unwrap(), before);
        action(&mut editor, Action::Redo);
        insert(&mut editor, "x");
        assert_eq!(editor.latex_preview(), expected);
    }
}

#[test]
fn deletion_after_retracting_a_selection_never_selects_a_neighbor() {
    for (source, offset, deletion, expected) in [
        ("abc", 3, Action::Backspace, "abz"),
        ("abc", 2, Action::Backspace, "azc"),
        (r"\frac{1}{2}", 1, Action::Backspace, r"\frac{1}{2z}"),
        (r"\frac{1}{2}", 0, Action::Delete, r"\frac{z1}{2}"),
    ] {
        let mut editor = Editor::new();
        editor.import_latex(source).unwrap();
        let at = slint_math_input::Position {
            offset,
            ..editor.cursor()
        };
        editor.set_position(at, false).unwrap();
        let (away, back) = if offset == 0 {
            (Direction::Right, Direction::Left)
        } else {
            (Direction::Left, Direction::Right)
        };
        action(&mut editor, Action::Move(away, true));
        action(&mut editor, Action::Move(back, true));
        assert!(!editor.has_selection());
        action(&mut editor, deletion);
        assert!(!editor.has_selection());
        let before = editor.draft().unwrap();
        insert(&mut editor, "z");
        assert_eq!(editor.latex().unwrap(), expected);
        action(&mut editor, Action::Undo);
        assert_eq!(editor.draft().unwrap(), before);
    }
}

#[test]
fn reversing_a_cross_structure_shift_selection_collapses_without_sticking() {
    let mut editor = Editor::new();
    insert(&mut editor, "1/2");
    action(&mut editor, Action::Move(Direction::Right, true));
    assert_eq!(editor.copy_latex(), r"\frac{1}{2}");
    action(&mut editor, Action::Move(Direction::Left, true));
    assert!(!editor.has_selection());
    insert(&mut editor, "x");
    assert_eq!(editor.latex().unwrap(), r"x\frac{1}{2}");
    action(&mut editor, Action::Undo);
    assert_eq!(editor.latex().unwrap(), r"\frac{1}{2}");
}

#[test]
fn dragging_back_into_the_starting_field_preserves_the_pointer_anchor() {
    let mut editor = Editor::new();
    editor.import_latex(r"\frac{abc}{de}+z").unwrap();
    let far = editor.layout().caret(editor.cursor()).unwrap().rect;
    action(&mut editor, Action::RootHome(false));
    action(&mut editor, Action::Move(Direction::Right, false));
    action(&mut editor, Action::Move(Direction::Right, false));
    let start = editor.cursor();
    let near = editor.layout().caret(start).unwrap().rect;
    let y = near.y + near.height * 0.5;

    editor.pointer(near.x, y, false).unwrap();
    assert_eq!(editor.cursor(), start);
    editor
        .pointer(far.x + 30.0, far.y + far.height * 0.5, true)
        .unwrap();
    assert_eq!(editor.copy_latex(), r"\frac{abc}{de}+z");
    assert!(editor.apply(Action::Insert("\n".into())).is_err());
    let selected = editor.draft().unwrap();
    editor.apply(Action::Insert(String::new())).unwrap();
    editor.paste("").unwrap();
    editor.paste_latex(" \t ").unwrap();
    editor.paste("$$\n$$").unwrap();
    assert_eq!(editor.draft().unwrap(), selected);

    editor.pointer(near.x, y, true).unwrap();
    assert!(!editor.has_selection());
    assert_eq!(editor.cursor(), start);
    insert(&mut editor, "y");
    assert_eq!(editor.latex().unwrap(), r"\frac{aybc}{de}+z");
}

#[test]
fn importing_a_formula_resets_the_vertical_navigation_column() {
    let mut editor = Editor::new();
    editor.font_size = 22.0;
    insert(&mut editor, "1/2");
    action(&mut editor, Action::Move(Direction::Up, false));
    editor.import_latex(r"\frac{12}{ab}").unwrap();
    action(&mut editor, Action::Move(Direction::Up, false));
    assert_eq!(
        editor.cursor().offset,
        2,
        "navigate from the new formula's end"
    );
}

#[test]
fn home_and_end_reset_the_vertical_navigation_column() {
    for end in [false, true] {
        let mut editor = Editor::new();
        insert(&mut editor, "12/34");
        if end {
            action(&mut editor, Action::Home(false));
        }
        action(&mut editor, Action::Move(Direction::Up, false));
        action(
            &mut editor,
            if end {
                Action::End(false)
            } else {
                Action::Home(false)
            },
        );
        action(&mut editor, Action::Move(Direction::Down, false));
        assert_eq!(editor.cursor().offset, if end { 2 } else { 0 });
    }
}

#[test]
fn exiting_a_structure_resets_the_vertical_navigation_column() {
    let mut editor = Editor::new();
    insert(&mut editor, "12/34");
    action(&mut editor, Action::Home(false));
    action(&mut editor, Action::Move(Direction::Up, false));
    action(&mut editor, Action::Escape(Direction::Right));
    action(&mut editor, Action::Move(Direction::Up, false));
    assert_eq!(editor.cursor().offset, 2);
}

#[test]
fn catalog_function_insertion_resets_the_vertical_navigation_column() {
    let mut editor = Editor::new();
    insert(&mut editor, "1/2");
    action(&mut editor, Action::Move(Direction::Up, false));
    editor.insert_catalog("fn-sin").unwrap();
    action(&mut editor, Action::Move(Direction::Down, false));
    assert_eq!(editor.cursor().offset, 1);
}

#[test]
fn rejected_edits_preserve_the_existing_vertical_navigation_column() {
    for rejected in 0..3 {
        let mut editor = Editor::new();
        editor.import_latex(r"\frac{12345}{1}").unwrap();
        action(&mut editor, Action::Move(Direction::Up, false));
        let numerator_end = editor.cursor();
        assert_eq!(numerator_end.offset, 5);
        action(&mut editor, Action::Move(Direction::Down, false));
        let before = editor.draft().unwrap();
        let result = match rejected {
            0 => editor.import_latex(r"\unsupported{x}"),
            1 => editor.paste(r"\unsupported{x}"),
            _ => editor.apply(Action::Insert("(".repeat(70))),
        };
        assert!(result.is_err());
        assert_eq!(editor.draft().unwrap(), before);
        action(&mut editor, Action::Move(Direction::Up, false));
        assert_eq!(editor.cursor(), numerator_end, "rejected edit {rejected}");
    }
}
