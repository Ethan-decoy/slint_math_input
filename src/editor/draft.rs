//! Versioned wire format and validated, undoable draft replacement.
use super::{Editor, Error, State, TypingState};
use crate::model::MAX_DRAFT_BYTES;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft<T> {
    version: u32,
    state: T,
}

impl Editor {
    /// Serialize a versioned draft, preserving holes, cursor, and selection.
    /// Drafts with pending template delimiters use version 2. Other drafts use version 1.
    /// Undo history is session-local and is deliberately not persisted.
    pub fn draft(&self) -> Result<String, Error> {
        let draft = Draft {
            version: if self.state.root.has_pending_delimiters() {
                2
            } else {
                1
            },
            state: &self.state,
        };
        let mut bytes = Vec::new();
        let mut serializer = serde_json::Serializer::new(&mut bytes);
        draft
            .serialize(serde_stacker::Serializer::new(&mut serializer))
            .map_err(|e| Error::new(e.to_string()))?;
        Ok(String::from_utf8(bytes).expect("JSON serializer emits UTF-8"))
    }
    /// Load a validated draft. Unknown versions and malformed structures are rejected.
    pub fn from_draft(source: &str) -> Result<Self, Error> {
        if source.len() > MAX_DRAFT_BYTES {
            return Err(Error::new("Draft size limit exceeded"));
        }
        // Bound JSON nesting before using a growing serde stack. Valid formula
        // depth 64 can exceed serde_json's default 128 JSON-container limit.
        let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
        for (offset, byte) in source.bytes().enumerate() {
            if quoted {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quoted = false;
                }
            } else {
                match byte {
                    b'"' => quoted = true,
                    b'{' | b'[' => {
                        depth += 1;
                        if depth > 512 {
                            return Err(Error::at("Draft JSON nesting limit exceeded", offset));
                        }
                    }
                    b'}' | b']' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        let mut deserializer = serde_json::Deserializer::from_str(source);
        deserializer.disable_recursion_limit();
        let draft =
            Draft::<State>::deserialize(serde_stacker::Deserializer::new(&mut deserializer))
                .map_err(|e| Error::new(format!("Invalid draft: {e}")))?;
        deserializer
            .end()
            .map_err(|e| Error::new(format!("Invalid draft: {e}")))?;
        if !matches!(draft.version, 1 | 2) {
            return Err(Error::new("Unsupported draft version"));
        }
        let editor = Self {
            state: draft.state,
            ..Self::new()
        };
        editor.validate()?;
        if draft.version == 1 && editor.state.root.has_pending_delimiters() {
            return Err(Error::new("Pending delimiters require draft version 2"));
        }
        Ok(editor)
    }
    /// Restore a draft as an undoable edit, preserving this host's font size.
    pub fn restore_draft(&mut self, source: &str) -> Result<(), Error> {
        let incoming = Self::from_draft(source)?;
        let before = self.snapshot();
        self.state = incoming.state;
        self.typing = TypingState::default();
        self.record_replacement(before);
        self.preferred_x = None;
        self.pointer_anchor = None;
        Ok(())
    }
    /// Persist a draft with a same-directory temporary file and atomic replacement.
    pub fn save_draft_to(&self, path: impl AsRef<std::path::Path>) -> Result<(), Error> {
        crate::storage::save(path.as_ref(), &self.draft()?)
    }
    /// Load and validate a draft from a file without opening a UI.
    pub fn load_draft_from(path: impl AsRef<std::path::Path>) -> Result<Self, Error> {
        Self::from_draft(&crate::storage::load(path.as_ref())?)
    }
}
