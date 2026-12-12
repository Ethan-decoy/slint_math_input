use crate::{
    Accent, Alphabet, Error, Layout, MatrixStyle, Rendered, catalog, latex,
    model::{MAX_BYTES, Node, PendingDelimiter, Row},
};
use serde::{Deserialize, Serialize};

mod draft;
mod fields;
mod selection;
mod speech;
mod structured_input;
mod templates;
mod typing;

/// A stable row identifier and a boundary between its atoms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    /// Stable identifier, preserved by drafts and undo.
    pub row: u64,
    /// Atom boundary, from zero through the row's length.
    pub offset: usize,
}
/// Direction of a cursor movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// Previous visual position.
    Left,
    /// Next visual position.
    Right,
    /// Nearest position above, keeping the preferred horizontal coordinate.
    Up,
    /// Nearest position below, keeping the preferred horizontal coordinate.
    Down,
}
/// Structured insertions available to toolbars and hosts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Template {
    /// A fraction, capturing the term or selection to its left.
    Fraction,
    /// A square root.
    Root,
    /// A root with an editable degree.
    IndexedRoot,
    /// A superscript.
    Power,
    /// Square the preceding atom or selected expression, returning to its parent row.
    Square,
    /// A subscript.
    Subscript,
    /// Paired parentheses.
    Parentheses,
    /// Paired square brackets.
    Brackets,
    /// Paired braces for sets and piecewise expressions.
    Braces,
    /// Absolute value bars.
    Absolute,
    /// A summation with editable bounds.
    Sum,
    /// A product with editable bounds.
    Product,
    /// An integral with editable bounds.
    Integral,
    /// An upright limit operator with an editable condition below it.
    Limit(String),
    /// A logarithm with an editable base and a parenthesized argument.
    LogBase,
    /// A differential operator with an editable denominator; order is in 1..=16.
    Derivative {
        /// Use partial differential symbols instead of ordinary differential letters.
        partial: bool,
        /// Order of the derivative, in 1..=16.
        order: u8,
    },
    /// A binomial coefficient with editable upper and lower arguments.
    Binomial,
    /// Scalable floor brackets.
    Floor,
    /// Scalable ceiling brackets.
    Ceiling,
    /// Scalable double bars.
    Norm,
    /// Scalable angle brackets.
    Angle,
    /// A scalable decoration around an editable expression.
    Accent(Accent),
    /// Apply a mathematical alphabet to an editable expression.
    Styled(Alphabet),
    /// An editable annotation centered above a base expression.
    Overset,
    /// An editable annotation centered below a base expression.
    Underset,
    /// A supported large operator, optionally with editable bounds.
    LargeOperator {
        /// Supported mathematical operator glyph.
        symbol: char,
        /// Create editable lower and upper bounds.
        bounded: bool,
    },
    /// A matrix, determinant, aligned block or piecewise expression.
    StyledMatrix {
        /// Number of rows, in 1..=16.
        rows: usize,
        /// Number of columns, in 1..=16; cases require two.
        columns: usize,
        /// Delimiters and column alignment.
        style: MatrixStyle,
    },
    /// A rectangular matrix of editable cells.
    Matrix {
        /// Number of rows, in 1..=16.
        rows: usize,
        /// Number of columns, in 1..=16.
        columns: usize,
    },
    /// Literal upright text.
    Text(String),
}
/// A serializable user operation. Failed edits leave the editor unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Type text using mathematical shortcuts. In structured typing mode, an
    /// individual key can also undo to the spelling before shortcut expansion.
    Insert(String),
    /// Insert one upright function name as a single editable atom.
    Function(String),
    /// Add or remove rows/columns in the containing matrix. Nonempty cells are preserved.
    ResizeMatrix {
        /// Signed change to the row count.
        row_delta: i32,
        /// Signed change to the column count.
        column_delta: i32,
    },
    /// Move the caret; the boolean extends the selection when true.
    Move(Direction, bool),
    /// Go to the row's beginning; the boolean extends selection.
    Home(bool),
    /// Go to the row's end; the boolean extends selection.
    End(bool),
    /// Exit the containing structure toward the left or right.
    Escape(Direction),
    /// Visit the next editable field, or the previous one when true.
    NextField(bool),
    /// Delete from the cursor to the beginning or end of its current row.
    DeleteToBoundary(Direction),
    /// Move to the document beginning, optionally extending selection.
    RootHome(bool),
    /// Move to the document end, optionally extending selection.
    RootEnd(bool),
    /// Delete to the left, entering or unwrapping structures at boundaries.
    Backspace,
    /// Delete to the right.
    Delete,
    /// Select the whole expression.
    SelectAll,
    /// Insert a structural template.
    Template(Template),
    /// Restore the preceding edit, including cursor and selection.
    Undo,
    /// Restore an undone edit.
    Redo,
    /// Empty the document, with undo support.
    Clear,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    pub root: Row,
    pub next_id: u64,
    pub cursor: Position,
    pub anchor: Option<Position>,
}
impl State {
    fn valid_position(&self, position: Position) -> bool {
        self.root
            .find(position.row)
            .is_some_and(|row| position.offset <= row.nodes.len())
    }

    fn validate(&self) -> Result<(), Error> {
        self.root.validate(self.next_id)?;
        if !self.valid_position(self.cursor) || self.anchor.is_some_and(|p| !self.valid_position(p))
        {
            return Err(Error::new("Invalid draft cursor or selection"));
        }
        Ok(())
    }

    fn reconcile_delimiters(&mut self) -> bool {
        self.root.reconcile_delimiters(|row, offset, removed| {
            for position in std::iter::once(&mut self.cursor).chain(self.anchor.iter_mut()) {
                if position.row == removed {
                    *position = Position { row, offset };
                } else if position.row == row && position.offset > offset {
                    position.offset -= 1;
                }
            }
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingShortcut {
    LogBase { row: u64, explicit: bool },
    Radicand(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TypingState {
    pending: Option<PendingShortcut>,
    barrier: Option<Position>,
    continuation: Option<typing::Continuation>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputSource {
    Typing,
    Paste,
}

#[derive(Clone, Debug)]
struct EditSnapshot {
    document: State,
    typing: TypingState,
}

/// An independent mathematical document and its editing history.
#[derive(Clone, Debug)]
pub struct Editor {
    pub(crate) state: State,
    undo: Vec<EditSnapshot>,
    redo: Vec<EditSnapshot>,
    preferred_x: Option<f32>,
    // Crossing a structure projects the visible selection to whole atoms.
    // Keep the original pointer anchor so dragging back can undo that projection.
    pointer_anchor: Option<Position>,
    typing: TypingState,
    shortcut_source: Option<EditSnapshot>,
    /// Opt into typed logarithm/limit templates, field navigation and reversible
    /// shortcut expansion. Disabled by default for existing host integrations.
    pub structured_typing: bool,
    /// Base font size used for geometric keyboard navigation, in logical pixels.
    pub font_size: f32,
}
impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
impl Editor {
    /// Insert a built-in mathematical catalog item as one undoable action.
    pub fn insert_catalog(&mut self, id: &str) -> Result<(), Error> {
        let entry = catalog::entry(id)
            .ok_or_else(|| Error::new(format!("Unknown mathematical catalog item: {id}")))?;
        let action = if self.structured_typing && id == "fn-log" {
            Action::Template(Template::LogBase)
        } else {
            entry.action.clone()
        };
        self.apply(action)
    }
    /// Create an empty expression.
    pub fn new() -> Self {
        Self {
            state: State {
                root: Row {
                    id: 0,
                    nodes: vec![],
                },
                next_id: 1,
                cursor: Position { row: 0, offset: 0 },
                anchor: None,
            },
            undo: vec![],
            redo: vec![],
            preferred_x: None,
            pointer_anchor: None,
            typing: TypingState::default(),
            shortcut_source: None,
            structured_typing: false,
            font_size: 32.0,
        }
    }
    /// Return the active cursor boundary.
    pub fn cursor(&self) -> Position {
        self.state.cursor
    }
    /// Return the selection anchor, if selection is being extended.
    pub fn anchor(&self) -> Option<Position> {
        self.state.anchor
    }
    /// Whether the anchor and caret enclose a nonempty structural selection.
    pub fn has_selection(&self) -> bool {
        self.selection_range().is_some()
    }
    /// Whether the cursor is in the top-level expression row.
    pub fn at_root(&self) -> bool {
        self.state.cursor.row == self.state.root.id
    }
    /// Whether the last edit can be undone.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    /// Whether an edit can be redone.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Strict LaTeX export: incomplete structures are reported as errors.
    pub fn latex(&self) -> Result<String, Error> {
        latex::export(&self.state.root, true)
    }
    /// LaTeX with empty arguments retained for diagnostics and clipboard exchange.
    /// Use [`Self::draft`] for lossless persistence, including ghost brackets.
    pub fn latex_preview(&self) -> String {
        latex::export(&self.state.root, false).expect("permissive export")
    }
    /// Export the selection or whole expression as raw LaTeX for [`Self::paste_latex`].
    /// Use [`Self::copy_for_clipboard`] when transferring through a text clipboard.
    pub fn copy_latex(&self) -> String {
        if let Some((id, start, end)) = self.selection_range() {
            let row = self.row(id);
            latex::export_nodes(&row.nodes[start..end], false).expect("permissive export")
        } else {
            self.latex_preview()
        }
    }
    /// Copy the selection or whole expression for [`Self::paste`]. Delimiters
    /// identify fragments such as `pi` or `a/b` as LaTeX on a text-only clipboard.
    ///
    /// ```
    /// use slint_math_input::Editor;
    /// let mut source = Editor::new();
    /// source.import_latex("a/b")?;
    /// let mut target = Editor::new();
    /// target.paste(&source.copy_for_clipboard())?;
    /// assert_eq!(target.latex()?, "a/b");
    /// # Ok::<(), slint_math_input::Error>(())
    /// ```
    pub fn copy_for_clipboard(&self) -> String {
        let fragment = self.copy_latex();
        if fragment.is_empty() || latex::has_explicit_markup(&fragment) {
            fragment
        } else {
            format!("${fragment}$")
        }
    }
    /// Replace the document atomically with supported LaTeX. Empty arguments remain editable.
    pub fn import_latex(&mut self, source: &str) -> Result<(), Error> {
        let (root, next_id) = latex::parse(source)?;
        let before = self.snapshot();
        self.state = State {
            cursor: Position {
                row: root.id,
                offset: root.nodes.len(),
            },
            root,
            next_id,
            anchor: None,
        };
        if let Err(error) = self.validate() {
            self.replace_snapshot(before);
            return Err(error);
        }
        self.preferred_x = None;
        self.pointer_anchor = None;
        self.typing = TypingState::default();
        self.record_replacement(before);
        Ok(())
    }
    /// Paste supported LaTeX or ordinary mathematical text at the selection.
    /// ASCII whitespace alone and parse errors leave the expression and selection intact.
    pub fn paste(&mut self, source: &str) -> Result<(), Error> {
        if source.trim_ascii().is_empty() {
            return Ok(());
        }
        if latex::has_explicit_markup(source) {
            self.paste_latex(source)
        } else {
            self.apply_from(Action::Insert(source.into()), InputSource::Paste)
        }
    }
    /// Insert a known LaTeX fragment at the selection as one edit. Bare letters
    /// and inline slashes keep their LaTeX meaning. An empty fragment is a no-op.
    pub fn paste_latex(&mut self, source: &str) -> Result<(), Error> {
        let (nodes, next_id) = latex::parse_fragment(source, self.state.next_id)?;
        if nodes.is_empty() {
            return Ok(());
        }
        let before = self.snapshot();
        self.state.next_id = next_id;
        self.remove_selection();
        self.splice(nodes);
        self.state.reconcile_delimiters();
        if let Err(error) = self.validate() {
            self.replace_snapshot(before);
            return Err(error);
        }
        self.preferred_x = None;
        self.pointer_anchor = None;
        self.typing = TypingState::default();
        self.push_undo(before);
        Ok(())
    }
    /// Build the shared mathematical geometry in logical pixels.
    pub fn layout(&self) -> Layout {
        Layout::build(&self.state.root, self.font_size)
    }
    /// Render a transparent premultiplied RGBA image at the requested pixel density.
    pub fn render(&self, scale: f32) -> Result<Rendered, Error> {
        crate::render::render(self, scale)
    }
    /// Position or extend the caret using the same geometry that draws the expression.
    pub fn pointer(&mut self, x: f32, y: f32, extend: bool) -> Result<(), Error> {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::new("Invalid pointer coordinates"));
        }
        let position = self.layout().hit_test(x, y);
        self.set_position(position, extend)
    }
    /// Set a validated caret position. Invalid positions leave selection unchanged.
    pub fn set_position(&mut self, position: Position, extend: bool) -> Result<(), Error> {
        if !self.state.valid_position(position) {
            return Err(Error::new("Cursor does not belong to this document"));
        }
        if extend {
            let origin = self.state.anchor.unwrap_or(self.state.cursor);
            self.state.anchor = Some(*self.pointer_anchor.get_or_insert(origin));
        } else {
            self.pointer_anchor = None;
        }
        self.move_to(position, extend);
        self.preferred_x = None;
        self.typing = TypingState::default();
        Ok(())
    }
    /// Apply one operation atomically, recording content changes for undo.
    pub fn apply(&mut self, action: Action) -> Result<(), Error> {
        self.apply_from(action, InputSource::Typing)
    }
    fn apply_from(&mut self, action: Action, source: InputSource) -> Result<(), Error> {
        if matches!(&action, Action::Insert(text) if text.is_empty()) {
            return Ok(());
        }
        self.shortcut_source = None;
        if matches!(action, Action::Undo) {
            if let Some(snapshot) = self.undo.pop() {
                let current = self.replace_snapshot(snapshot);
                self.redo.push(current);
            }
            self.preferred_x = None;
            self.pointer_anchor = None;
            return Ok(());
        }
        if matches!(action, Action::Redo) {
            if let Some(snapshot) = self.redo.pop() {
                let current = self.replace_snapshot(snapshot);
                self.undo.push(current);
            }
            self.preferred_x = None;
            self.pointer_anchor = None;
            return Ok(());
        }
        // These commands only move validated positions. They never change
        // the tree or consume redo history. NextField and Escape can commit
        // delimiters, so they still use the transactional path below.
        if matches!(
            action,
            Action::Move(..)
                | Action::Home(_)
                | Action::End(_)
                | Action::RootHome(_)
                | Action::RootEnd(_)
                | Action::SelectAll
        ) {
            self.pointer_anchor = None;
            self.typing = TypingState::default();
            if !matches!(action, Action::Move(Direction::Up | Direction::Down, _)) {
                self.preferred_x = None;
            }
            return self.apply_inner(action, source);
        }
        let preferred_x = self.preferred_x;
        let before = self.snapshot();
        let is_insert = matches!(action, Action::Insert(_));
        let replaces_selection = self.has_selection()
            && match &action {
                // Spaces navigate between fields without inserting content.
                Action::Insert(text) => text.bytes().any(|byte| byte != b' '),
                Action::Template(_) | Action::Function(_) => true,
                _ => false,
            };
        if !is_insert {
            self.typing = TypingState::default();
        }
        if let Err(error) = self.apply_inner(action, source).and_then(|()| {
            if !is_insert && self.state.root != before.document.root {
                self.state.reconcile_delimiters();
            }
            self.validate()
        }) {
            self.replace_snapshot(before);
            self.shortcut_source = None;
            self.preferred_x = preferred_x;
            return Err(error);
        }
        self.preferred_x = None;
        self.pointer_anchor = None;
        if replaces_selection {
            self.record_replacement(before);
        } else {
            self.record(before);
        }
        if let Some(mut raw) = self.shortcut_source.take() {
            raw.document.reconcile_delimiters();
            // A shortcut may fit even when its unexpanded spelling exceeds a limit.
            if raw.document.validate().is_ok() {
                self.record(raw);
            }
        }
        Ok(())
    }
    /// Check structural and cursor invariants; useful in operation replays.
    pub fn validate(&self) -> Result<(), Error> {
        self.state.validate()
    }
    fn snapshot(&self) -> EditSnapshot {
        EditSnapshot {
            document: self.state.clone(),
            typing: self.typing,
        }
    }
    fn replace_snapshot(&mut self, snapshot: EditSnapshot) -> EditSnapshot {
        EditSnapshot {
            document: std::mem::replace(&mut self.state, snapshot.document),
            typing: std::mem::replace(&mut self.typing, snapshot.typing),
        }
    }
    fn record(&mut self, before: EditSnapshot) {
        if before.document.root != self.state.root {
            self.push_undo(before);
        }
    }
    fn record_replacement(&mut self, before: EditSnapshot) {
        if before.document != self.state || before.typing != self.typing {
            self.push_undo(before);
        }
    }
    fn push_undo(&mut self, before: EditSnapshot) {
        self.undo.push(before);
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn row(&self, id: u64) -> &Row {
        self.state.root.find(id).expect("validated row")
    }
    fn current(&self) -> &Row {
        self.row(self.state.cursor.row)
    }
    fn current_mut(&mut self) -> &mut Row {
        self.state
            .root
            .find_mut(self.state.cursor.row)
            .expect("validated row")
    }
    fn new_row(&mut self, nodes: Vec<Node>) -> Row {
        Row::allocate(&mut self.state.next_id, nodes)
    }
    fn splice(&mut self, nodes: Vec<Node>) {
        let at = self.state.cursor.offset;
        let length = nodes.len();
        self.current_mut().nodes.splice(at..at, nodes);
        self.state.cursor.offset += length;
        self.state.anchor = None;
    }
    fn apply_inner(&mut self, action: Action, source: InputSource) -> Result<(), Error> {
        match action {
            Action::Function(name) => {
                if name.is_empty()
                    || name.len() > MAX_BYTES
                    || !name.chars().all(|c| c.is_ascii_alphabetic())
                {
                    return Err(Error::new("Function names must contain ASCII letters"));
                }
                self.remove_selection();
                self.splice(vec![Node::Function { name }]);
            }
            Action::ResizeMatrix {
                row_delta,
                column_delta,
            } => self.resize_matrix(row_delta, column_delta)?,
            Action::Insert(text) => {
                let characters = text.chars().take(crate::model::MAX_NODES + 1).count();
                if text.len() > MAX_BYTES
                    || characters > crate::model::MAX_NODES
                    || text.chars().any(char::is_control)
                {
                    return Err(Error::new("Input must be single-line mathematical text"));
                }
                // Each key sees the same document as it would in a standalone
                // edit. The enclosing action commits one history snapshot.
                let record_literal = source == InputSource::Typing && characters == 1;
                let mut has_pending = self.state.root.has_pending_delimiters();
                let mut spare_depth = 0u64;
                for (index, ch) in text.chars().enumerate() {
                    let previous_id = self.state.next_id;
                    self.type_char(ch, record_literal, &mut has_pending)?;
                    if has_pending {
                        has_pending = self.state.reconcile_delimiters();
                    }
                    // Bound nesting before the next key walks the tree. Each new
                    // level needs a row. Shortcut extensions can also release rows.
                    if index + 1 < characters && self.state.next_id > previous_id {
                        let added = self.state.next_id - previous_id;
                        spare_depth = match spare_depth.checked_sub(added) {
                            Some(left) => left,
                            None => self.remaining_typing_depth()?,
                        };
                    }
                }
            }
            Action::Template(template) => {
                self.template(template)?;
            }
            Action::Move(direction, extend) => self.move_direction(direction, extend),
            Action::Home(extend) => self.move_to(
                Position {
                    row: self.state.cursor.row,
                    offset: 0,
                },
                extend,
            ),
            Action::End(extend) => self.move_to(
                Position {
                    row: self.state.cursor.row,
                    offset: self.current().nodes.len(),
                },
                extend,
            ),
            Action::RootHome(extend) => self.move_to(
                Position {
                    row: self.state.root.id,
                    offset: 0,
                },
                extend,
            ),
            Action::RootEnd(extend) => self.move_to(
                Position {
                    row: self.state.root.id,
                    offset: self.state.root.nodes.len(),
                },
                extend,
            ),
            Action::NextField(backward) => self.next_field(backward),
            Action::Escape(direction) if self.structured_typing => self.exit_scope(direction)?,
            Action::Escape(direction) => {
                if matches!(direction, Direction::Up | Direction::Down) {
                    return Err(Error::new("Escape requires a left or right direction"));
                }
                if let Some((row, index)) = self.state.root.parent(self.state.cursor.row) {
                    let argument = if direction == Direction::Right {
                        self.logarithm_argument(row, index, self.state.cursor.row)
                    } else {
                        None
                    };
                    self.move_to(
                        argument.unwrap_or(Position {
                            row,
                            offset: index + usize::from(direction == Direction::Right),
                        }),
                        false,
                    );
                }
            }
            Action::DeleteToBoundary(direction) => {
                if matches!(direction, Direction::Up | Direction::Down) {
                    return Err(Error::new(
                        "Boundary deletion requires a left or right direction",
                    ));
                }
                if self.selection_range().is_none() {
                    let forward = direction == Direction::Right;
                    let target = if forward {
                        self.current().nodes.len()
                    } else {
                        0
                    };
                    if target == self.state.cursor.offset {
                        self.delete(forward);
                        return Ok(());
                    }
                    self.state.anchor = Some(self.state.cursor);
                    self.state.cursor.offset = target;
                }
                self.remove_selection();
            }
            Action::SelectAll => {
                self.state.anchor = Some(Position {
                    row: self.state.root.id,
                    offset: 0,
                });
                self.state.cursor = Position {
                    row: self.state.root.id,
                    offset: self.state.root.nodes.len(),
                };
            }
            Action::Backspace => self.delete(false),
            Action::Delete => self.delete(true),
            Action::Clear => {
                self.state.root.nodes.clear();
                self.state.cursor = Position {
                    row: self.state.root.id,
                    offset: 0,
                };
                self.state.anchor = None;
            }
            Action::Undo | Action::Redo => unreachable!(),
        }
        Ok(())
    }
    fn close_group(&mut self, close: char) -> bool {
        if self.has_selection() {
            return false;
        }
        let mut cursor = self.state.cursor;
        let (parent, index) = loop {
            let Some((parent, index)) = self.state.root.parent(cursor.row) else {
                return false;
            };
            let node = &self.row(parent).nodes[index];
            if let Node::Group {
                close: expected, ..
            } = node
            {
                if *expected != close {
                    return false;
                }
                break (parent, index);
            }
            // A delimiter can close across filled fields only at the end of
            // the active row. Project to the end of the node that owns it.
            if node.children().any(|field| {
                field.nodes.is_empty()
                    || (field.id == cursor.row && field.nodes.len() != cursor.offset)
            }) {
                return false;
            }
            cursor = Position {
                row: parent,
                offset: index + 1,
            };
        };
        if close == ')' && self.finish_root_call(cursor, true) {
            return true;
        }
        let parent_row = self.state.root.find_mut(parent).expect("parent");
        let Node::Group {
            closed,
            ghost_open,
            pending,
            body,
            ..
        } = &mut parent_row.nodes[index]
        else {
            unreachable!("resolved enclosing delimiter");
        };
        *closed = true;
        if pending.take().is_some() && !body.nodes.is_empty() {
            *ghost_open = false;
        }
        let end = body.end_after_log_argument(cursor.offset);
        let tail = body.nodes.split_off(end);
        parent_row.nodes.splice(index + 1..index + 1, tail);
        self.move_to(
            Position {
                row: parent,
                offset: index + 1,
            },
            false,
        );
        true
    }
    fn fill_opening(&mut self, open: char) -> bool {
        if self.has_selection() {
            return false;
        }
        let cursor = self.state.cursor;
        if let Some(Node::Group {
            open: expected,
            ghost_open,
            pending,
            body,
            ..
        }) = self.current_mut().nodes.get_mut(cursor.offset)
            && *ghost_open
            && *expected == open
        {
            *ghost_open = false;
            *pending = None;
            let target = Position {
                row: body.id,
                offset: 0,
            };
            self.move_to(target, false);
            return true;
        }
        if let Some((parent, index)) = self.state.root.parent(cursor.row)
            && let Node::Group {
                open: expected,
                ghost_open,
                pending,
                body,
                ..
            } = &mut self.state.root.find_mut(parent).expect("parent").nodes[index]
            && *ghost_open
            && *expected == open
        {
            *ghost_open = false;
            *pending = None;
            let prefix = body.take_edit_range(0..cursor.offset);
            let body_id = body.id;
            self.state
                .root
                .find_mut(parent)
                .expect("parent")
                .nodes
                .splice(index..index, prefix);
            self.move_to(
                Position {
                    row: body_id,
                    offset: 0,
                },
                false,
            );
            return true;
        }
        false
    }
    fn open_from_right(&mut self, close: char) {
        let selected = self.take_selection(true);
        let ghost_open = selected.is_none();
        let contents = if let Some(selected) = selected {
            selected
        } else {
            let cursor = self.state.cursor;
            self.take_range(cursor.row, 0..cursor.offset)
        };
        let body = self.new_row(contents);
        self.splice(vec![Node::Group {
            open: match close {
                ']' => '[',
                '}' => '{',
                '⌋' => '⌊',
                '⌉' => '⌈',
                '⟩' => '⟨',
                _ => '(',
            },
            close,
            closed: true,
            ghost_open,
            pending: None,
            body,
        }]);
    }
    fn resize_matrix(&mut self, row_delta: i32, column_delta: i32) -> Result<(), Error> {
        let mut child = self.state.cursor.row;
        while let Some((parent, index)) = self.state.root.parent(child) {
            if let Node::Matrix { cells, style } = &self.row(parent).nodes[index] {
                let rows = i32::try_from(cells.len())
                    .unwrap()
                    .checked_add(row_delta)
                    .ok_or_else(|| Error::new("Matrix dimension overflow"))?;
                let columns = i32::try_from(cells[0].len())
                    .unwrap()
                    .checked_add(column_delta)
                    .ok_or_else(|| Error::new("Matrix dimension overflow"))?;
                if !(1..=16).contains(&rows) || !(1..=16).contains(&columns) {
                    return Err(Error::new("Matrix dimensions must be in 1..=16"));
                }
                if *style == MatrixStyle::Cases && columns != 2 {
                    return Err(Error::new("Cases need two columns"));
                }
                let (rows, columns) = (rows as usize, columns as usize);
                if cells.iter().enumerate().any(|(r, row)| {
                    row.iter()
                        .enumerate()
                        .any(|(c, cell)| (r >= rows || c >= columns) && !cell.nodes.is_empty())
                }) {
                    return Err(Error::new(
                        "Remove cell contents before shrinking the matrix",
                    ));
                }
                let (r, c) = fields::matrix_coordinates(cells, child).expect("matrix cell");
                // Keep the unaffected coordinate when shrinking removes the active cell.
                // If the cell survives, retain the caret even inside a nested field.
                let target = cells[r.min(rows - 1)][c.min(columns - 1)].id;
                let mut cells = cells.clone();
                let style = *style;
                if target != child {
                    self.state.cursor = Position {
                        row: target,
                        offset: 0,
                    };
                }
                cells.truncate(rows);
                for row in &mut cells {
                    row.truncate(columns);
                    while row.len() < columns {
                        row.push(self.new_row(vec![]));
                    }
                }
                while cells.len() < rows {
                    cells.push((0..columns).map(|_| self.new_row(vec![])).collect());
                }
                self.state
                    .root
                    .find_mut(parent)
                    .expect("matrix parent")
                    .nodes[index] = Node::Matrix { cells, style };
                self.state.anchor = None;
                return Ok(());
            }
            child = parent;
        }
        Err(Error::new(
            "Place the cursor in a matrix or piecewise expression first",
        ))
    }
    // Legacy arrow and escape navigation enter the argument of a based log
    // directly from either script. Tab can visit the scripts individually.
    fn logarithm_argument(&self, parent: u64, index: usize, child: u64) -> Option<Position> {
        let log = fields::Logarithm::starting_at(self.row(parent), index)?;
        (log.base.is_some() && log.has_script(child)).then_some(Position {
            row: log.argument.id,
            offset: 0,
        })
    }
    fn move_direction(&mut self, direction: Direction, extend: bool) {
        if matches!(direction, Direction::Up | Direction::Down) {
            let layout = self.layout();
            let x = self
                .preferred_x
                .unwrap_or_else(|| layout.caret(self.state.cursor).map_or(0.0, |c| c.rect.x));
            let down = direction == Direction::Down;
            let mut child_id = self.state.cursor.row;
            let mut target_row = None;
            while let Some((parent, index)) = self.state.root.parent(child_id) {
                target_row = match &self.row(parent).nodes[index] {
                    Node::Fraction {
                        numerator,
                        denominator,
                    }
                    | Node::Binomial {
                        upper: numerator,
                        lower: denominator,
                    } => {
                        if down && child_id == numerator.id {
                            Some(denominator.id)
                        } else if !down && child_id == denominator.id {
                            Some(numerator.id)
                        } else {
                            None
                        }
                    }
                    Node::Script {
                        placement: _,
                        base,
                        sub,
                        sup,
                    }
                    | Node::Stacked {
                        base,
                        under: sub,
                        over: sup,
                    } => {
                        if child_id == base.id {
                            if down {
                                sub.as_ref().map(|r| r.id)
                            } else {
                                sup.as_ref().map(|r| r.id)
                            }
                        } else if (down && sup.as_ref().is_some_and(|r| r.id == child_id))
                            || (!down && sub.as_ref().is_some_and(|r| r.id == child_id))
                        {
                            Some(base.id)
                        } else {
                            None
                        }
                    }
                    Node::Root {
                        index: Some(index),
                        body,
                    } => {
                        if down && child_id == index.id {
                            Some(body.id)
                        } else if !down && child_id == body.id {
                            Some(index.id)
                        } else {
                            None
                        }
                    }
                    Node::Large { lower, upper, .. } => {
                        if down && upper.as_ref().is_some_and(|r| child_id == r.id) {
                            lower.as_ref().map(|r| r.id)
                        } else if !down && lower.as_ref().is_some_and(|r| child_id == r.id) {
                            upper.as_ref().map(|r| r.id)
                        } else {
                            None
                        }
                    }
                    Node::Matrix { cells, .. } => fields::matrix_coordinates(cells, child_id)
                        .and_then(|(r, c)| {
                            let next_row = if down {
                                cells.get(r + 1)
                            } else {
                                r.checked_sub(1).and_then(|r| cells.get(r))
                            };
                            next_row.map(|row| row[c].id)
                        }),
                    _ => None,
                };
                if target_row.is_some() {
                    break;
                }
                child_id = parent;
            }
            let position = target_row
                .and_then(|row| layout.nearest_in_row(row, x))
                .or_else(|| layout.vertical(self.state.cursor, down, x));
            if let Some(position) = position {
                self.move_to(position, extend);
            }
            self.preferred_x = Some(x);
            return;
        }
        self.preferred_x = None;
        let right = direction == Direction::Right;
        if !extend && let Some((row, start, end)) = self.selection_range() {
            self.move_to(
                Position {
                    row,
                    offset: if right { end } else { start },
                },
                false,
            );
            return;
        }
        let cursor = self.state.cursor;
        let index = if right {
            cursor.offset
        } else {
            cursor.offset.saturating_sub(1)
        };
        if (right && cursor.offset < self.current().nodes.len()) || (!right && cursor.offset > 0) {
            let node = &self.current().nodes[index];
            let entry = if extend {
                None
            } else if let Some(mut fields) = fields::horizontal_fields(node) {
                if right {
                    fields.next()
                } else {
                    fields.next_back()
                }
            } else if let Node::Script { base, .. } | Node::Stacked { base, .. } = node {
                if right { Some(base) } else { node.entry() }
            } else {
                node.entry()
            };
            let target = if let Some(row) = entry {
                Position {
                    row: row.id,
                    offset: if right { 0 } else { row.nodes.len() },
                }
            } else {
                Position {
                    row: cursor.row,
                    offset: if right {
                        cursor.offset + 1
                    } else {
                        cursor.offset - 1
                    },
                }
            };
            self.move_to(target, extend);
        } else if let Some((parent, node_index)) = self.state.root.parent(cursor.row) {
            let node = &self.row(parent).nodes[node_index];
            let mut target = Position {
                row: parent,
                offset: node_index + usize::from(right),
            };
            if !extend
                && let Some(fields) = fields::horizontal_fields(node)
                && let Some(adjacent) = fields::adjacent(fields, cursor.row, !right)
            {
                target = adjacent;
            }
            if !extend
                && let Node::Script {
                    placement: _,
                    base,
                    sup,
                    sub,
                }
                | Node::Stacked {
                    base,
                    over: sup,
                    under: sub,
                } = node
            {
                let script = sup.as_ref().or(sub.as_ref());
                if base.id == cursor.row && right {
                    if let Some(script) = script {
                        target = Position {
                            row: script.id,
                            offset: 0,
                        };
                    }
                } else if base.id != cursor.row && !right {
                    target = Position {
                        row: base.id,
                        offset: base.nodes.len(),
                    };
                }
            }
            if right
                && !extend
                && let Some(argument) = self.logarithm_argument(parent, node_index, cursor.row)
            {
                target = argument;
            }
            self.move_to(target, extend);
        }
    }
    fn delete(&mut self, forward: bool) {
        if self.remove_selection() {
            return;
        }
        let cursor = self.state.cursor;
        let len = self.current().nodes.len();
        if (!forward && cursor.offset > 0) || (forward && cursor.offset < len) {
            let index = if forward {
                cursor.offset
            } else {
                cursor.offset - 1
            };
            if !forward {
                let replacement = match self.current().nodes[index].text() {
                    Some("≤") => Some("<"),
                    Some("≥") => Some(">"),
                    Some("→") => Some("−"),
                    _ => None,
                };
                if let Some(text) = replacement {
                    self.current_mut().nodes[index] = Node::symbol(text);
                    return;
                }
            }
            if let Node::Group {
                closed,
                ghost_open,
                body,
                ..
            } = &mut self.current_mut().nodes[index]
            {
                if (forward && !*closed) || (!forward && *ghost_open) {
                    let node = self.current_mut().nodes.remove(index);
                    let contents = node.into_contents();
                    let length = contents.len();
                    self.current_mut().nodes.splice(index..index, contents);
                    self.state.cursor.offset = index + if forward { 0 } else { length };
                    return;
                }
                if forward {
                    *ghost_open = true;
                } else {
                    *closed = false;
                }
                self.state.cursor = Position {
                    row: body.id,
                    offset: if forward { 0 } else { body.nodes.len() },
                };
                return;
            }
            if forward && matches!(&self.current().nodes[index], Node::Root { index: None, .. }) {
                let node = self.current_mut().nodes.remove(index);
                let contents = node.into_contents();
                self.current_mut().nodes.splice(index..index, contents);
                return;
            }
            let node = &self.current().nodes[index];
            if let Some(row) = if forward {
                node.children().next()
            } else {
                node.children().next_back()
            } && node.children().any(|child| !child.nodes.is_empty())
            {
                self.state.cursor = Position {
                    row: row.id,
                    offset: if forward { 0 } else { row.nodes.len() },
                };
                return;
            }
            self.current_mut().nodes.remove(index);
            self.state.cursor.offset = index;
        } else if let Some((parent, index)) = self.state.root.parent(cursor.row) {
            let node = &self.row(parent).nodes[index];
            let mut offset = 0;
            for child in node.children() {
                if child.id == cursor.row {
                    if forward {
                        offset += child.nodes.len();
                    }
                    break;
                }
                offset += child.nodes.len();
            }
            let node = self
                .state
                .root
                .find_mut(parent)
                .expect("parent row")
                .nodes
                .remove(index);
            let contents = node.into_contents();
            self.state
                .root
                .find_mut(parent)
                .expect("parent row")
                .nodes
                .splice(index..index, contents);
            self.state.cursor = Position {
                row: parent,
                offset: index + offset,
            };
        }
        self.preferred_x = None;
    }
}
