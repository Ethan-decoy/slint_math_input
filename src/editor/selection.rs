//! Projection and consumption of keyboard and pointer selections.
use super::{Editor, Node, Position, Row};
use std::ops::Range;

impl Editor {
    pub(crate) fn selection_range(&self) -> Option<(u64, usize, usize)> {
        let a = self.state.anchor?;
        let b = self.state.cursor;
        if a == b {
            return None;
        }
        if a.row == b.row {
            return Some((a.row, a.offset.min(b.offset), a.offset.max(b.offset)));
        }
        let a_path = self.state.root.ancestry(a.row);
        let b_path = self.state.root.ancestry(b.row);
        let common = *a_path.iter().find(|id| b_path.contains(id))?;
        let project = |p: Position| {
            if p.row == common {
                return (p.offset, p.offset);
            }
            let mut id = p.row;
            loop {
                let (parent, index) = self.state.root.parent(id).expect("common ancestor");
                if parent == common {
                    return (index, index + 1);
                }
                id = parent;
            }
        };
        let (a0, a1) = project(a);
        let (b0, b1) = project(b);
        Some((common, a0.min(b0), a1.max(b1)))
    }

    pub(super) fn take_selection(&mut self, capture_operand: bool) -> Option<Vec<Node>> {
        // An edit consumes even a collapsed Shift/drag anchor. Otherwise moving
        // to a new row during deletion would reactivate the old selection.
        let range = self.selection_range();
        self.state.anchor = None;
        let (id, start, end) = range?;
        let start = if capture_operand {
            self.row(id).start_before_log_argument(start)
        } else {
            start
        };
        Some(self.take_range(id, start..end))
    }

    pub(super) fn take_range(&mut self, row: u64, range: Range<usize>) -> Vec<Node> {
        let offset = range.start;
        let nodes = self
            .state
            .root
            .find_mut(row)
            .expect("edited row")
            .take_edit_range(range);
        self.move_to(Position { row, offset }, false);
        nodes
    }

    pub(super) fn remove_selection(&mut self) -> bool {
        self.take_selection(false).is_some()
    }

    pub(super) fn move_to(&mut self, position: Position, extend: bool) {
        if extend {
            self.state.anchor.get_or_insert(self.state.cursor);
        } else {
            self.state.anchor = None;
        }
        self.state.cursor = position;
        if extend
            && let Some(anchor) = self.state.anchor
            && anchor.row != position.row
            && let Some((row, start, end)) = self.selection_range()
        {
            fn order(row: &Row, position: Position) -> Option<Vec<usize>> {
                if row.id == position.row {
                    return Some(vec![position.offset * 2]);
                }
                for (node_index, node) in row.nodes.iter().enumerate() {
                    for (child_index, child) in node.children().enumerate() {
                        if let Some(mut suffix) = order(child, position) {
                            let mut path = vec![node_index * 2 + 1, child_index];
                            path.append(&mut suffix);
                            return Some(path);
                        }
                    }
                }
                None
            }
            let forward = order(&self.state.root, anchor) < order(&self.state.root, position);
            self.state.anchor = Some(Position {
                row,
                offset: if forward { start } else { end },
            });
            self.state.cursor = Position {
                row,
                offset: if forward { end } else { start },
            };
        }
    }
}
