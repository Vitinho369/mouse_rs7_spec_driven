use serde::{Deserialize, Serialize};

use crate::error::DomainError;

/// Maximum number of macros allowed per profile/bank (RF08).
pub const MAX_MACROS: usize = 32;
/// Maximum macro name length in characters (`data-model.md §1.7`).
pub const MAX_MACRO_NAME_LEN: usize = 64;

/// Repeat mode for macro playback (`data-model.md §1.7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroRepeatMode {
    /// Execute sequence once.
    Once,
    /// Execute sequence a fixed number of times.
    Count(u16),
    /// Repeat while physical button remains pressed.
    WhileHeld,
    /// Toggle repeating playback on press.
    Toggle,
}

/// Kind of recorded input event inside a macro (`data-model.md §1.7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroEventKind {
    /// Keyboard key press.
    KeyDown(String),
    /// Keyboard key release.
    KeyUp(String),
    /// Mouse button press.
    MouseDown(String),
    /// Mouse button release.
    MouseUp(String),
}

/// Ordered macro event with inter-event delay in milliseconds (`data-model.md §1.7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEvent {
    /// Input action kind and key/button code.
    pub kind: MacroEventKind,
    /// Delay interval in milliseconds (`>= 0`).
    pub delay_ms: u32,
}

/// Named macro definition (`data-model.md §1.7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinition {
    /// Unique macro identifier.
    pub id: String,
    /// Non-empty macro display name (`1..=64` chars after trim).
    pub name: String,
    /// Playback repeat mode.
    pub repeat_mode: MacroRepeatMode,
    /// Ordered sequence of events (non-empty for active macro).
    pub events: Vec<MacroEvent>,
}

impl MacroDefinition {
    /// Validates `MacroDefinition` invariants.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.id.trim().is_empty() {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec!["macro id cannot be empty".to_string()],
            });
        }
        let trimmed_name = self.name.trim();
        if trimmed_name.is_empty() || trimmed_name.chars().count() > MAX_MACRO_NAME_LEN {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!(
                    "macro '{}' name must be 1..={} characters",
                    self.id, MAX_MACRO_NAME_LEN
                )],
            });
        }
        if self.events.is_empty() {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!(
                    "macro '{}' must contain at least one event",
                    self.id
                )],
            });
        }
        if matches!(self.repeat_mode, MacroRepeatMode::Count(0)) {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("macro '{}' repeat count must be >= 1", self.id)],
            });
        }
        Ok(())
    }
}

/// In-memory macro bank enforcing the 32-macro capacity limit (RF08).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroBank {
    macros: Vec<MacroDefinition>,
}

impl MacroBank {
    /// Creates an empty macro bank.
    #[must_use]
    pub const fn new() -> Self {
        Self { macros: Vec::new() }
    }

    /// Creates a validated `MacroBank` from an existing list.
    pub fn from_vec(macros: Vec<MacroDefinition>) -> Result<Self, DomainError> {
        if macros.len() > MAX_MACROS {
            return Err(DomainError::MacroLimitExceeded { max: MAX_MACROS });
        }
        let mut bank = Self::new();
        for macro_def in macros {
            bank.upsert(macro_def)?;
        }
        Ok(bank)
    }

    /// Returns all stored macros.
    #[must_use]
    pub fn list(&self) -> &[MacroDefinition] {
        &self.macros
    }

    /// Checks whether inserting another new macro would exceed 32 items.
    pub fn validate_insert_capacity(&self) -> Result<(), DomainError> {
        if self.macros.len() >= MAX_MACROS {
            return Err(DomainError::MacroLimitExceeded { max: MAX_MACROS });
        }
        Ok(())
    }

    /// Inserts a new macro or updates an existing macro by `id`.
    pub fn upsert(&mut self, macro_def: MacroDefinition) -> Result<(), DomainError> {
        macro_def.validate()?;
        if let Some(existing) = self.macros.iter_mut().find(|m| m.id == macro_def.id) {
            *existing = macro_def;
            return Ok(());
        }
        self.validate_insert_capacity()?;
        self.macros.push(macro_def);
        Ok(())
    }

    /// Deletes a macro by `id`, returning `MacroNotFound` if absent.
    pub fn delete(&mut self, macro_id: &str) -> Result<(), DomainError> {
        let Some(pos) = self.macros.iter().position(|m| m.id == macro_id) else {
            return Err(DomainError::MacroNotFound {
                macro_id: macro_id.to_string(),
            });
        };
        self.macros.remove(pos);
        Ok(())
    }

    /// Finds a macro by `id`.
    #[must_use]
    pub fn get(&self, macro_id: &str) -> Option<&MacroDefinition> {
        self.macros.iter().find(|m| m.id == macro_id)
    }
}
