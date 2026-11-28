use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::DomainError;

/// Exact number of physical buttons on Mouse RS7 (RF07).
pub const PHYSICAL_BUTTON_COUNT: usize = 8;

/// Assignable action for a physical mouse button (`data-model.md §1.6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonAction {
    /// Left / primary click (protected invariant: at least 1 slot must keep this).
    PrimaryClick,
    /// Right / secondary click.
    SecondaryClick,
    /// Middle / wheel click.
    MiddleClick,
    /// Browser / side forward button.
    Forward,
    /// Browser / side back button.
    Back,
    /// Wheel scroll up.
    ScrollUp,
    /// Wheel scroll down.
    ScrollDown,
    /// Cycle DPI stages.
    DpiCycle,
    /// Increase DPI stage.
    DpiUp,
    /// Decrease DPI stage.
    DpiDown,
    /// Keyboard key or combination (e.g., `["Ctrl", "C"]`).
    KeyCombo(Vec<String>),
    /// Multimedia control identifier.
    Media(String),
    /// Reference to a macro identifier in the profile's macro bank.
    MacroRef {
        /// Referenced macro identifier.
        macro_id: String,
    },
    /// Button disabled.
    Disabled,
}

/// Mapping for a single physical button (`data-model.md §1.6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonSlot {
    /// 1-based physical button identifier (`1..=8`).
    pub physical_id: u8,
    /// Action bound to this physical button.
    pub action: ButtonAction,
}

/// Eight-button physical mapping enforcing primary click protection (RF07).
///
/// Exact hardware assignments of physical slots (including slots 7 and 8)
/// remain unconfirmed hypotheses until validated during Phase 2 RE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonMapping {
    /// Fixed array of 8 physical button slots (`1..=8`).
    pub slots: [ButtonSlot; PHYSICAL_BUTTON_COUNT],
}

impl ButtonMapping {
    /// Validates slots and builds a `ButtonMapping`.
    pub fn new(slots: [ButtonSlot; PHYSICAL_BUTTON_COUNT]) -> Result<Self, DomainError> {
        let mapping = Self { slots };
        mapping.validate()?;
        Ok(mapping)
    }

    /// Validates slot uniqueness (`1..=8`) and ensures at least one `PrimaryClick` remains.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut seen = HashSet::new();
        let mut primary_count = 0usize;

        for slot in &self.slots {
            if !(1..=PHYSICAL_BUTTON_COUNT as u8).contains(&slot.physical_id) {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec![format!("invalid physical button id {}", slot.physical_id)],
                });
            }
            if !seen.insert(slot.physical_id) {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec![format!("duplicate physical button id {}", slot.physical_id)],
                });
            }
            if matches!(slot.action, ButtonAction::PrimaryClick) {
                primary_count += 1;
            }
        }

        if primary_count == 0 {
            return Err(DomainError::PrimaryButtonProtected);
        }
        Ok(())
    }

    /// Attempts to update a physical slot's action while enforcing `PrimaryButtonProtected`.
    pub fn assign(&mut self, physical_id: u8, new_action: ButtonAction) -> Result<(), DomainError> {
        let Some(idx) = self
            .slots
            .iter()
            .position(|slot| slot.physical_id == physical_id)
        else {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("unknown physical button id {physical_id}")],
            });
        };

        let previous = self.slots[idx].action.clone();
        self.slots[idx].action = new_action;
        if let Err(err) = self.validate() {
            self.slots[idx].action = previous;
            return Err(err);
        }
        Ok(())
    }
}
