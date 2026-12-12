//! Structural descriptions for hosts that expose the formula as an accessible label.
use super::{Accent, Alphabet, Editor, MatrixStyle, Node, Row};
use crate::model::LargeOperator;

impl Editor {
    /// An English spoken summary, including blank fields and structure boundaries.
    /// Use a draft or LaTeX for interchange. The wording can evolve.
    pub fn spoken_text(&self) -> String {
        let mut speech = Speech(String::new());
        speech.row(&self.state.root);
        speech.0
    }
}

// Build a single string even for deep expressions. Only insert spaces between
// spoken tokens, leaving the contents of a literal text run untouched.
struct Speech(String);

impl Speech {
    fn word(&mut self, text: &str) {
        if !self.0.is_empty() {
            self.0.push(' ');
        }
        self.0.push_str(text);
    }

    fn row(&mut self, row: &Row) {
        if row.nodes.is_empty() {
            self.word("blank");
        }
        for node in &row.nodes {
            self.node(node);
        }
    }

    fn field(&mut self, label: &str, row: &Option<Row>) {
        if let Some(row) = row {
            self.word(label);
            self.row(row);
            self.word("end");
            self.word(label);
        }
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Symbol { text } => self.word(match text.as_str() {
                "+" => "plus",
                "−" => "minus",
                "=" => "equals",
                "·" | "×" => "times",
                _ => text,
            }),
            Node::Function { name } => self.word(name),
            Node::Text { text } => self.word(text),
            Node::Fraction {
                numerator,
                denominator,
            } => {
                self.word("fraction numerator");
                self.row(numerator);
                self.word("denominator");
                self.row(denominator);
                self.word("end fraction");
            }
            Node::Binomial { upper, lower } => {
                self.word("binomial upper");
                self.row(upper);
                self.word("lower");
                self.row(lower);
                self.word("end binomial");
            }
            Node::Accent { accent, body } => {
                self.word(match accent {
                    Accent::Hat => "hat",
                    Accent::Bar => "bar",
                    Accent::Underline => "underline",
                    Accent::Vector => "vector",
                    Accent::Dot => "dot",
                    Accent::DoubleDot => "double dot",
                    Accent::Tilde => "tilde",
                    Accent::Overbrace => "overbrace",
                    Accent::Underbrace => "underbrace",
                });
                self.row(body);
                self.word("end accent");
            }
            Node::Styled { alphabet, body } => {
                self.word(match alphabet {
                    Alphabet::Bold => "bold",
                    Alphabet::DoubleStruck => "double struck",
                    Alphabet::Calligraphic => "calligraphic",
                    Alphabet::Fraktur => "fraktur",
                    Alphabet::Italic => "italic",
                    Alphabet::SansSerif => "sans serif",
                    Alphabet::Monospace => "monospace",
                });
                self.row(body);
                self.word("end alphabet");
            }
            Node::Stacked { base, over, under } => {
                self.word("annotation");
                self.row(base);
                self.field("above", over);
                self.field("below", under);
                self.word("end annotation");
            }
            Node::Root { index, body } => {
                self.field("degree", index);
                self.word("root");
                self.row(body);
                self.word("end root");
            }
            Node::Script { base, sub, sup, .. } => {
                self.row(base);
                self.field("subscript", sub);
                self.field("superscript", sup);
            }
            Node::Group {
                open,
                close,
                body,
                closed,
                ghost_open,
                ..
            } => {
                if *ghost_open {
                    self.word("ghost");
                }
                self.word("open");
                self.word(&open.to_string());
                self.row(body);
                if !closed {
                    self.word("ghost");
                }
                self.word("close");
                self.word(&close.to_string());
            }
            Node::Large {
                symbol,
                lower,
                upper,
                ..
            } => {
                let op = LargeOperator::by_symbol(*symbol).expect("validated large operator");
                self.word(op.spoken);
                self.field("lower bound", lower);
                self.field("upper bound", upper);
            }
            Node::Matrix { cells, style } => {
                self.word(match style {
                    MatrixStyle::Plain => "matrix",
                    MatrixStyle::Brackets => "bracketed matrix",
                    MatrixStyle::Parentheses => "parenthesized matrix",
                    MatrixStyle::Braces => "braced matrix",
                    MatrixStyle::Bars => "vertical bar matrix",
                    MatrixStyle::DoubleBars => "double bar matrix",
                    MatrixStyle::Cases => "cases",
                    MatrixStyle::Aligned => "aligned equations",
                });
                self.word(&format!("{} rows {} columns", cells.len(), cells[0].len()));
                for (i, row) in cells.iter().enumerate() {
                    if i != 0 {
                        self.word("next row");
                    }
                    for (j, cell) in row.iter().enumerate() {
                        if j != 0 {
                            self.word("next cell");
                        }
                        self.row(cell);
                    }
                }
                self.word("end matrix");
            }
        }
    }
}
