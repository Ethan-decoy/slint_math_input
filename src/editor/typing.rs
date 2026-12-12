//! Literal key handling and reversible expansion of mathematical names.
use super::{Direction, Editor, Error, Node, PendingShortcut, Position, Template};
use crate::{
    catalog::{self, Command},
    model::MAX_DEPTH,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Continuation {
    prefix: &'static str,
    start: Position,
    template_end: usize,
    next_id: u64,
    escaped: bool,
}

impl Editor {
    // Wrapping the current row from the right can deepen the expression
    // without moving the caret. Check all rows, including captured content.
    pub(super) fn remaining_typing_depth(&self) -> Result<u64, Error> {
        let mut remaining = MAX_DEPTH;
        let mut rows = vec![(&self.state.root, MAX_DEPTH)];
        while let Some((row, available)) = rows.pop() {
            remaining = remaining.min(available);
            for child in row.nodes.iter().flat_map(Node::children) {
                let next = available
                    .checked_sub(1)
                    .ok_or_else(|| Error::new("Expression nesting limit exceeded"))?;
                rows.push((child, next));
            }
        }
        Ok(remaining as u64)
    }

    pub(super) fn type_char(
        &mut self,
        ch: char,
        record_literal: bool,
        has_pending_delimiters: &mut bool,
    ) -> Result<(), Error> {
        // A separator applies to the current run of letters. A delimiter can
        // move that run into a different row, making its old offset meaningless.
        if !ch.is_ascii_alphabetic() {
            self.typing.barrier = None;
            self.typing.continuation = None;
        }
        let pending = self.typing.pending.take();
        if self.structured_typing && self.log_input(ch, pending)? {
            return Ok(());
        }
        match ch {
            '/' => return self.template(Template::Fraction),
            '^' => return self.template(Template::Power),
            '_' => return self.template(Template::Subscript),
            '(' | '[' | '{' | '⌊' | '⌈' | '⟨' => {
                if ch == '('
                    && self.structured_typing
                    && pending == Some(PendingShortcut::Radicand(self.state.cursor.row))
                    && self.current().nodes.is_empty()
                    && !self.has_selection()
                {
                    *has_pending_delimiters = true;
                    return self.open_root_call();
                }
                if self.fill_opening(ch) {
                    return Ok(());
                }
                return self.template(match ch {
                    '(' => Template::Parentheses,
                    '[' => Template::Brackets,
                    '⌊' => Template::Floor,
                    '⌈' => Template::Ceiling,
                    '⟨' => Template::Angle,
                    _ => Template::Braces,
                });
            }
            '|' | '‖' => {
                if self.fill_opening(ch) || self.close_group(ch) {
                    return Ok(());
                }
                return self.template(if ch == '|' {
                    Template::Absolute
                } else {
                    Template::Norm
                });
            }
            ')' | ']' | '}' | '⌋' | '⌉' | '⟩' => {
                if self.close_group(ch) {
                    return Ok(());
                }
                self.open_from_right(ch);
                return Ok(());
            }
            ' ' => {
                if self.structured_typing {
                    self.exit_scope(Direction::Right)?;
                } else {
                    self.move_direction(Direction::Right, false);
                }
                if self.structured_typing {
                    self.typing.barrier = Some(self.state.cursor);
                }
                return Ok(());
            }
            '√' => return self.type_root_shortcut(),
            _ => {}
        }
        self.remove_selection();
        let value = match ch {
            '*' => '·',
            '-' => '−',
            '\'' => '′',
            _ => ch,
        };
        let at = self.state.cursor.offset;
        if value == '>' && at > 0 && self.current().nodes[at - 1].text() == Some("−") {
            self.current_mut().nodes[at - 1] = Node::symbol("→");
            return Ok(());
        }
        if value == '=' && at > 0 {
            let prior = self.current().nodes[at - 1].text().unwrap_or("");
            let replacement = match prior {
                "<" => Some("≤"),
                ">" => Some("≥"),
                "!" => Some("≠"),
                _ => None,
            };
            if let Some(text) = replacement {
                self.current_mut().nodes[at - 1] = Node::symbol(text);
                return Ok(());
            }
        }
        self.splice(vec![Node::symbol(value.to_string())]);
        if ch.is_ascii_alphabetic() && !self.in_styled_row() {
            self.continue_command(ch);
            *has_pending_delimiters |= self.auto_command(record_literal)?;
        }
        Ok(())
    }

    fn in_styled_row(&self) -> bool {
        self.state
            .root
            .parent(self.state.cursor.row)
            .is_some_and(|(parent, index)| {
                matches!(self.row(parent).nodes[index], Node::Styled { .. })
            })
    }

    /// A shorter command may already have produced a symbol or entered a
    /// template. Only restore its spelling when the longer name is complete.
    fn continue_command(&mut self, ch: char) {
        let Some(mut pending) = self.typing.continuation.take() else {
            return;
        };
        let commands = catalog::typing_commands();
        let word = format!("{}{ch}", pending.prefix);
        if commands.lookup(&word).is_some() {
            let cursor = self.state.cursor;
            let end = if cursor.row == pending.start.row {
                cursor.offset
            } else {
                // Inside the provisional template. take_range also carries
                // the owned argument of a structured logarithm.
                pending.template_end
            };
            self.take_range(pending.start.row, pending.start.offset..end);
            // Only uninterrupted letters extend a shortcut. Every new row
            // since its expansion belonged to the discarded template.
            self.state.next_id = pending.next_id;
            // Restore an explicit boundary too, so a\sinh cannot become asinh.
            let spelling = pending
                .escaped
                .then_some('\\')
                .into_iter()
                .chain(word.chars());
            self.splice(spelling.map(|c| Node::symbol(c.to_string())).collect());
        } else if let Some(prefix) = commands.prefix(&word) {
            pending.prefix = prefix;
            self.typing.continuation = Some(pending);
        }
    }

    fn auto_command(&mut self, record_literal: bool) -> Result<bool, Error> {
        let commands = catalog::typing_commands();
        let Position { row, offset: end } = self.state.cursor;
        let nodes = &self.current().nodes;
        let start = self
            .typing
            .barrier
            .filter(|p| p.row == row)
            .map_or(0, |p| p.offset);
        let mut word = String::with_capacity(commands.longest);
        let mut matched = None;
        let mut extension = None;
        // Inspect only suffixes beginning on atom boundaries. A function
        // such as sin can extend to sinh, but cannot be split in two.
        for index in (start..end).rev() {
            let letters = match &nodes[index] {
                Node::Function { name } => name,
                Node::Symbol { text } if text.as_bytes()[0].is_ascii_alphabetic() => text,
                _ => break,
            };
            if word.len() + letters.len() > commands.longest {
                break;
            }
            word.insert_str(0, letters);
            if let Some(command) = commands.lookup(&word) {
                matched = Some((index, command));
                extension = None;
            }
            if matched.is_some()
                && let Some(prefix) = commands.prefix(&word)
            {
                extension = Some((index, prefix));
            }
        }
        let Some((mut from, command)) = matched else {
            return Ok(false);
        };
        let escaped = from > 0 && nodes[from - 1].text() == Some("\\");
        if escaped {
            from -= 1;
        }
        if self.structured_typing && record_literal {
            self.shortcut_source = Some(self.snapshot());
        }
        self.typing.continuation = extension.map(|(index, prefix)| {
            let start = Position {
                row,
                offset: index.min(from),
            };
            // In \varepsilon, expanding "var" consumed the backslash before
            // "psi" matched inside the same longer command.
            let escaped = escaped
                || self
                    .typing
                    .continuation
                    .is_some_and(|prior| prior.start == start && prior.escaped);
            Continuation {
                prefix,
                start,
                template_end: from + 1,
                next_id: self.state.next_id,
                escaped,
            }
        });
        self.current_mut().nodes.drain(from..end);
        self.state.cursor.offset = from;
        match command {
            Command::Symbol(text) => self.splice(vec![Node::symbol(*text)]),
            Command::Template(Template::Root) => self.type_root_shortcut()?,
            Command::Template(template) => self.template(template.clone())?,
            Command::Function("log") if self.structured_typing => {
                self.template(Template::LogBase)?;
                self.typing.pending = Some(PendingShortcut::LogBase {
                    row: self.state.cursor.row,
                    explicit: false,
                });
                return Ok(true);
            }
            Command::Function(name @ ("lim" | "limsup" | "liminf")) if self.structured_typing => {
                self.template(Template::Limit((*name).into()))?;
            }
            Command::Function(name) => self.splice(vec![Node::Function {
                name: (*name).into(),
            }]),
        }
        Ok(false)
    }
}
