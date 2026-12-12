//! Template insertion, operand capture and placement of the next edit.
use super::{Editor, Error, MatrixStyle, Node, PendingDelimiter, Position, Row, State, Template};

impl State {
    fn script_field(&mut self, index: usize, upper: bool) -> Option<&mut Row> {
        let row = self.root.find_mut(self.cursor.row).expect("validated row");
        let slot = match &mut row.nodes[index] {
            Node::Script { sup, sub, .. }
            | Node::Large {
                upper: sup,
                lower: sub,
                ..
            } => {
                if upper {
                    sup
                } else {
                    sub
                }
            }
            _ => return None,
        };
        Some(slot.get_or_insert_with(|| Row::allocate(&mut self.next_id, vec![])))
    }
}

impl Editor {
    fn derivative_term(&mut self, symbol: &str, order: u8) -> Node {
        let atom = Node::symbol(symbol);
        if order == 1 {
            return atom;
        }
        let base = self.new_row(vec![atom]);
        let exponent = order
            .to_string()
            .chars()
            .map(|digit| Node::symbol(digit.to_string()))
            .collect();
        Node::Script {
            placement: Default::default(),
            base,
            sub: None,
            sup: Some(self.new_row(exponent)),
        }
    }

    fn insert_script(&mut self, upper: bool, selected: Vec<Node>) {
        let has_selection = !selected.is_empty();
        // Typed shortcuts and keypad templates share the same switch
        // from the end of one script into the other on its original base.
        if !has_selection
            && self.state.cursor.offset == self.current().nodes.len()
            && let Some((parent, index)) = self.state.root.parent(self.state.cursor.row)
            && let Node::Script { sub, sup, .. } = &self.row(parent).nodes[index]
            && (if upper { sub } else { sup })
                .as_ref()
                .is_some_and(|row| row.id == self.state.cursor.row)
        {
            self.move_to(
                Position {
                    row: parent,
                    offset: index + 1,
                },
                false,
            );
        }
        let cursor = self.state.cursor;
        let operand = self.current().previous_operand_start(cursor.offset);
        if operand.is_none() && !has_selection {
            return;
        }
        if let Some(start) = operand
            && let Some(row) = self.state.script_field(start, upper)
        {
            row.nodes.extend(selected);
            self.state.cursor = Position {
                row: row.id,
                offset: row.nodes.len(),
            };
            return;
        }
        let base_nodes = operand
            .map(|start| self.take_range(cursor.row, start..cursor.offset))
            .unwrap_or_default();
        let base = self.new_row(base_nodes);
        let power = self.new_row(selected);
        let target = Position {
            row: power.id,
            offset: power.nodes.len(),
        };
        let (sub, sup) = if upper {
            (None, Some(power))
        } else {
            (Some(power), None)
        };
        self.splice(vec![Node::Script {
            placement: Default::default(),
            base,
            sub,
            sup,
        }]);
        self.move_to(target, false);
    }

    pub(super) fn template(&mut self, template: Template) -> Result<(), Error> {
        let selection = self.take_selection(!matches!(template, Template::Text(_)));
        let has_selection = selection.is_some();
        let selected = selection.unwrap_or_default();
        let mut trailing = vec![];
        let (node, target) = match template {
            Template::Limit(name) => {
                if !crate::model::is_limit_function(&name) {
                    return Err(Error::new("Unsupported limit operator"));
                }
                let base = self.new_row(vec![Node::Function { name }]);
                let sub = self.new_row(vec![]);
                let target = sub.id;
                trailing = selected;
                (
                    Node::Script {
                        placement: Default::default(),
                        base,
                        sub: Some(sub),
                        sup: None,
                    },
                    target,
                )
            }
            Template::LogBase => {
                let base = self.new_row(vec![Node::Function { name: "log".into() }]);
                let sub = self.new_row(vec![]);
                let target = sub.id;
                let body = self.new_row(selected);
                let ghost_open = self.structured_typing && body.nodes.is_empty();
                trailing = vec![Node::Group {
                    open: '(',
                    close: ')',
                    body,
                    closed: true,
                    ghost_open,
                    pending: ghost_open.then_some(PendingDelimiter::LogArgument(base.id)),
                }];
                (
                    Node::Script {
                        placement: Default::default(),
                        base,
                        sub: Some(sub),
                        sup: None,
                    },
                    target,
                )
            }
            Template::Derivative { partial, order } => {
                if !(1..=16).contains(&order) {
                    return Err(Error::new("Derivative order must be in 1..=16"));
                }
                let differential = if partial { "∂" } else { "d" };
                let top = self.derivative_term(differential, order);
                let numerator = self.new_row(vec![top]);
                let variable = self.derivative_term("x", order);
                let denominator = self.new_row(vec![Node::symbol(differential), variable]);
                self.splice(vec![Node::Fraction {
                    numerator,
                    denominator,
                }]);
                self.splice(selected);
                return Ok(());
            }
            Template::Binomial => {
                let upper = self.new_row(selected);
                let lower = self.new_row(vec![]);
                let target = if upper.nodes.is_empty() {
                    upper.id
                } else {
                    lower.id
                };
                (Node::Binomial { upper, lower }, target)
            }
            Template::Accent(accent) => {
                let body = self.new_row(selected);
                let target = body.id;
                (Node::Accent { accent, body }, target)
            }
            Template::Styled(alphabet) => {
                let body = self.new_row(selected);
                let target = body.id;
                (Node::Styled { alphabet, body }, target)
            }
            Template::Overset | Template::Underset => {
                let base = self.new_row(selected);
                let annotation = self.new_row(vec![]);
                let target = annotation.id;
                let over = matches!(template, Template::Overset);
                (
                    Node::Stacked {
                        base,
                        over: over.then(|| annotation.clone()),
                        under: (!over).then_some(annotation),
                    },
                    target,
                )
            }
            Template::Fraction => {
                let contents = if has_selection {
                    selected
                } else {
                    let cursor = self.state.cursor;
                    let mut start = cursor.offset;
                    while start > 0 && !self.current().nodes[start - 1].is_boundary() {
                        start -= 1;
                    }
                    self.take_range(cursor.row, start..cursor.offset)
                };
                let numerator = self.new_row(contents);
                let denominator = self.new_row(vec![]);
                let target = if numerator.nodes.is_empty() {
                    numerator.id
                } else {
                    denominator.id
                };
                (
                    Node::Fraction {
                        numerator,
                        denominator,
                    },
                    target,
                )
            }
            Template::Square => {
                let cursor = self.state.cursor;
                let contents = if has_selection {
                    selected
                } else if let Some(start) = self.current().previous_operand_start(cursor.offset) {
                    self.take_range(cursor.row, start..cursor.offset)
                } else {
                    return Ok(());
                };
                let base = self.new_row(contents);
                let sup = self.new_row(vec![Node::symbol("2")]);
                self.splice(vec![Node::Script {
                    placement: Default::default(),
                    base,
                    sub: None,
                    sup: Some(sup),
                }]);
                return Ok(());
            }
            Template::Power | Template::Subscript => {
                self.insert_script(matches!(template, Template::Power), selected);
                return Ok(());
            }
            Template::Root | Template::IndexedRoot => {
                let body = self.new_row(selected);
                let index = matches!(template, Template::IndexedRoot).then(|| self.new_row(vec![]));
                let target = index.as_ref().unwrap_or(&body).id;
                (Node::Root { index, body }, target)
            }
            Template::Parentheses
            | Template::Brackets
            | Template::Braces
            | Template::Absolute
            | Template::Floor
            | Template::Ceiling
            | Template::Norm
            | Template::Angle => {
                let (open, close) = match template {
                    Template::Brackets => ('[', ']'),
                    Template::Braces => ('{', '}'),
                    Template::Absolute => ('|', '|'),
                    Template::Floor => ('⌊', '⌋'),
                    Template::Ceiling => ('⌈', '⌉'),
                    Template::Norm => ('‖', '‖'),
                    Template::Angle => ('⟨', '⟩'),
                    _ => ('(', ')'),
                };
                let contents = if has_selection {
                    selected
                } else {
                    let at = self
                        .current()
                        .end_after_log_argument(self.state.cursor.offset);
                    self.state.cursor.offset = at;
                    self.current_mut().nodes.split_off(at)
                };
                let body = self.new_row(contents);
                let target = body.id;
                (
                    Node::Group {
                        open,
                        close,
                        body,
                        closed: has_selection,
                        ghost_open: false,
                        pending: None,
                    },
                    target,
                )
            }
            Template::Sum
            | Template::Product
            | Template::Integral
            | Template::LargeOperator { .. } => {
                let symbol = match template {
                    Template::Sum => '∑',
                    Template::Product => '∏',
                    Template::LargeOperator { symbol, .. } => symbol,
                    _ => '∫',
                };
                trailing = selected;
                let bounded = !matches!(template, Template::LargeOperator { bounded: false, .. });
                if !bounded {
                    self.splice(vec![Node::Large {
                        placement: Default::default(),
                        symbol,
                        lower: None,
                        upper: None,
                    }]);
                    self.splice(trailing);
                    return Ok(());
                }
                let lower = self.new_row(if crate::model::is_integral(symbol) {
                    vec![]
                } else {
                    vec![Node::symbol("n"), Node::symbol("=")]
                });
                let upper = self.new_row(vec![]);
                let target = lower.id;
                (
                    Node::Large {
                        placement: Default::default(),
                        symbol,
                        lower: Some(lower),
                        upper: Some(upper),
                    },
                    target,
                )
            }
            Template::Matrix { rows, columns } | Template::StyledMatrix { rows, columns, .. } => {
                if rows == 0 || columns == 0 || rows > 16 || columns > 16 {
                    return Err(Error::new("Matrix dimensions must be in 1..=16"));
                }
                let style = if let Template::StyledMatrix { style, .. } = template {
                    style
                } else {
                    MatrixStyle::Brackets
                };
                if style == MatrixStyle::Cases && columns != 2 {
                    return Err(Error::new("Cases need two columns"));
                }
                let mut cells: Vec<Vec<Row>> = (0..rows)
                    .map(|_| (0..columns).map(|_| self.new_row(vec![])).collect())
                    .collect();
                let target = cells[0][0].id;
                cells[0][0].nodes = selected;
                (Node::Matrix { cells, style }, target)
            }
            Template::Text(text) => {
                self.splice(vec![Node::Text { text }]);
                return Ok(());
            }
        };
        let at_start = matches!(node, Node::Group { .. });
        self.splice(vec![node]);
        let at = self.state.cursor.offset;
        self.current_mut().nodes.splice(at..at, trailing);
        let offset = if at_start {
            0
        } else {
            self.row(target).nodes.len()
        };
        self.state.cursor = Position {
            row: target,
            offset,
        };
        self.state.anchor = None;
        Ok(())
    }
}
