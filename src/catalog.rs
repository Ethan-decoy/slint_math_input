//! Shared, inspectable catalog of mathematical input actions.
//!
//! Entries describe notation and editing actions; they do not evaluate expressions.
use crate::{Action, Template};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

/// One function, symbol or structural insertion in the mouse catalog.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    /// Stable identifier accepted by [`crate::Editor::insert_catalog`].
    pub id: String,
    /// Human-readable group heading.
    pub category: String,
    /// Short button label.
    pub label: String,
    /// Accessible description of the insertion.
    pub description: String,
    /// Atomic editing action, shared by GUI and non-GUI hosts.
    pub action: Action,
}

/// All built-in functions, symbols and templates, in display order.
pub fn entries() -> &'static [CatalogEntry] {
    static ENTRIES: OnceLock<Vec<CatalogEntry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/math-catalog.json"))
            .expect("bundled mathematical catalog is validated by the coverage tests")
    })
}

/// Look up a stable catalog identifier.
pub fn entry(id: &str) -> Option<&'static CatalogEntry> {
    entries().iter().find(|entry| entry.id == id)
}

/// Whether a complete typed name invokes a built-in structure, function or symbol.
/// Hosts can hand an unfinished command to the editor without maintaining a
/// second shortcut vocabulary. Ordinary prose stays host-owned.
///
/// ```rust
/// use slint_math_input::catalog::is_typing_command;
/// assert!(is_typing_command("epsilon"));
/// assert!(!is_typing_command("epsil"));
/// ```
pub fn is_typing_command(name: &str) -> bool {
    typing_commands().lookup(name).is_some()
}

pub(crate) enum Command {
    Symbol(&'static str),
    Template(Template),
    Function(&'static str),
}

/// Both the host query and the editor use the same vocabulary and priorities.
pub(crate) struct TypingCommands {
    names: HashMap<&'static str, Command>,
    prefixes: HashSet<&'static str>,
    pub(crate) longest: usize,
}

impl TypingCommands {
    pub(crate) fn lookup(&self, name: &str) -> Option<&Command> {
        self.names.get(name)
    }

    pub(crate) fn prefix(&self, text: &str) -> Option<&'static str> {
        self.prefixes.get(text).copied()
    }
}

pub(crate) fn typing_commands() -> &'static TypingCommands {
    static COMMANDS: OnceLock<TypingCommands> = OnceLock::new();
    COMMANDS.get_or_init(|| {
        let mut names: HashMap<_, _> = function_names()
            .map(|name| (name, Command::Function(name)))
            .collect();
        for (name, template) in [
            ("sqrt", Template::Root),
            ("nthroot", Template::IndexedRoot),
            ("frac", Template::Fraction),
            ("binom", Template::Binomial),
            (
                "ddx",
                Template::Derivative {
                    partial: false,
                    order: 1,
                },
            ),
            (
                "pdiff",
                Template::Derivative {
                    partial: true,
                    order: 1,
                },
            ),
            ("hat", Template::Accent(crate::Accent::Hat)),
            ("bar", Template::Accent(crate::Accent::Bar)),
            ("vec", Template::Accent(crate::Accent::Vector)),
        ] {
            names.insert(name, Command::Template(template));
        }
        for operator in crate::model::LargeOperator::ALL {
            names.insert(
                operator.command,
                Command::Template(Template::LargeOperator {
                    symbol: operator.symbol,
                    bounded: true,
                }),
            );
        }
        // Symbols take priority over functions with the same spelling (beta, gamma).
        for &(name, symbol) in crate::model::SYMBOLS {
            if name.bytes().all(|c| c.is_ascii_alphabetic())
                && (name.len() >= 3 || matches!(name, "pi" | "mu" | "nu" | "xi"))
            {
                names.insert(name, Command::Symbol(symbol));
            }
        }
        let longest = names.keys().map(|name| name.len()).max().unwrap_or(0);
        let prefixes = names
            .keys()
            .flat_map(|&name| {
                name.char_indices()
                    .skip(1)
                    .map(move |(end, _)| &name[..end])
            })
            .collect();
        TypingCommands {
            names,
            prefixes,
            longest,
        }
    })
}

pub(crate) fn function_names() -> impl Iterator<Item = &'static str> {
    entries().iter().filter_map(|entry| match &entry.action {
        Action::Function(name) | Action::Template(Template::Limit(name)) => Some(name.as_str()),
        Action::Template(Template::LogBase) => Some("log"),
        _ => None,
    })
}

// This is a LaTeX/amsopn vocabulary, separate from the application's function catalog.
pub(crate) const STANDARD_FUNCTIONS: &[&str] = &[
    "arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "deg", "det", "dim",
    "exp", "gcd", "hom", "inf", "ker", "lg", "lim", "liminf", "limsup", "ln", "log", "max", "min",
    "Pr", "sec", "sin", "sinh", "sup", "tan", "tanh",
];
