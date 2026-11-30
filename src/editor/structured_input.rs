//! Opt-in continuous typing and field navigation. All edits stay in the editor tree.
use super::{
    Direction, Editor, Error, Node, PendingDelimiter, PendingShortcut, Position, Template, fields,
};

impl Editor {
    fn row_mut(&mut self, id: u64) -> &mut super::Row {
        self.state.root.find_mut(id).expect("validated row")
    }

    fn accept_group(&mut self, parent: u64, index: usize) {
        if let Node::Group {
            closed,
            ghost_open,
            pending,
            ..
        } = &mut self.row_mut(parent).nodes[index]
            && !matches!(pending, Some(PendingDelimiter::RootCall(_)))
        {
            *closed = true;
            *ghost_open = false;
            *pending = None;
        }
    }

    pub(super) fn next_field(&mut self, backward: bool) {
        if !backward && self.finish_root_call(self.state.cursor, false) {
            return;
        }
        let child = self.state.cursor.row;
        let Some((parent, index)) = self.state.root.parent(child) else {
            return;
        };
        let target = fields::FieldScope::containing(self.row(parent), index, child)
            .move_field(child, backward);
        self.accept_group(parent, index);
        self.move_to(target, false);
    }

    pub(super) fn exit_scope(&mut self, direction: Direction) -> Result<(), Error> {
        if !matches!(direction, Direction::Left | Direction::Right) {
            return Err(Error::new("Escape requires a left or right direction"));
        }
        if direction == Direction::Right && self.finish_root_call(self.state.cursor, false) {
            return Ok(());
        }
        let child = self.state.cursor.row;
        if let Some((parent, index)) = self.state.root.parent(child) {
            let target = fields::FieldScope::containing(self.row(parent), index, child)
                .outside(direction == Direction::Left);
            self.accept_group(parent, index);
            self.move_to(target, false);
        }
        Ok(())
    }

    pub(super) fn log_input(
        &mut self,
        ch: char,
        pending: Option<PendingShortcut>,
    ) -> Result<bool, Error> {
        if !matches!(ch, '_' | '(') || self.has_selection() {
            return Ok(false);
        }
        let cursor = self.state.cursor;
        let Some((parent, index)) = self.state.root.parent(cursor.row) else {
            return Ok(false);
        };
        let Some(log) = fields::Logarithm::starting_at(self.row(parent), index) else {
            return Ok(false);
        };
        let Some(sub) = log.base else {
            return Ok(false);
        };
        if sub.id != cursor.row || cursor.offset != sub.nodes.len() {
            return Ok(false);
        }
        let argument = log.argument.id;
        let empty = sub.nodes.is_empty();
        let simple = log.exponent.is_none();
        if ch == '_' && empty {
            // Keep existing log_2 and log_(n+1) typing valid after automatic
            // expansion. The underscore marks an explicit base, not a nested one.
            self.typing.pending = Some(PendingShortcut::LogBase {
                row: cursor.row,
                explicit: true,
            });
            return Ok(true);
        }
        if ch != '(' {
            return Ok(false);
        }
        if empty
            && !(simple
                && pending
                    == Some(PendingShortcut::LogBase {
                        row: cursor.row,
                        explicit: false,
                    }))
        {
            return Ok(false);
        }
        if empty {
            // Explicit log(x) omits the optional base; never invent its value.
            self.row_mut(parent).nodes[index] = Node::Function { name: "log".into() };
        }
        if let Node::Group {
            ghost_open,
            pending,
            ..
        } = &mut self.row_mut(parent).nodes[index + 1]
        {
            *ghost_open = false;
            *pending = None;
        }
        self.move_to(
            Position {
                row: argument,
                offset: 0,
            },
            false,
        );
        Ok(true)
    }

    pub(super) fn type_root_shortcut(&mut self) -> Result<(), Error> {
        self.template(Template::Root)?;
        if self.structured_typing && self.current().nodes.is_empty() {
            self.typing.pending = Some(PendingShortcut::Radicand(self.state.cursor.row));
        }
        Ok(())
    }

    pub(super) fn open_root_call(&mut self) -> Result<(), Error> {
        let owner = self.state.cursor.row;
        self.template(Template::Parentheses)?;
        let Node::Group { pending, .. } = &mut self.row_mut(owner).nodes[0] else {
            unreachable!("parenthesis template inserts a group");
        };
        *pending = Some(PendingDelimiter::RootCall(owner));
        Ok(())
    }

    /// Consume the delimiter from a typed root shortcut. A typed closing
    /// parenthesis ends the radicand at the caret. A field exit keeps it whole.
    pub(super) fn finish_root_call(&mut self, cursor: Position, close_at_cursor: bool) -> bool {
        let Some((owner, 0)) = self.state.root.parent(cursor.row) else {
            return false;
        };
        if !matches!(
            self.row(owner).nodes.as_slice(),
            [Node::Group { pending: Some(PendingDelimiter::RootCall(id)), .. }] if *id == owner
        ) {
            return false;
        }
        let Some((parent, index)) = self.state.root.parent(owner) else {
            return false;
        };
        let Node::Root { body, .. } = &mut self.row_mut(parent).nodes[index] else {
            return false;
        };
        if body.id != owner {
            return false;
        }
        let Node::Group {
            body: mut grouped, ..
        } = body.nodes.remove(0)
        else {
            unreachable!();
        };
        let tail = if close_at_cursor {
            let end = grouped.end_after_log_argument(cursor.offset);
            grouped.nodes.split_off(end)
        } else {
            Vec::new()
        };
        body.nodes = grouped.nodes;
        self.row_mut(parent)
            .nodes
            .splice(index + 1..index + 1, tail);
        self.move_to(
            Position {
                row: parent,
                offset: index + 1,
            },
            false,
        );
        true
    }
}
