use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::buttons::{ButtonAction, ButtonMapping};
use crate::error::DomainError;
use crate::macros::{MacroDefinition, MAX_MACROS};
use crate::performance::{DpiConfiguration, PerformanceSettings};

/// Origin of the currently loaded `DeviceProfile` (`data-model.md §1.8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileOrigin {
    /// Read directly from device hardware memory.
    HardwareRead,
    /// Loaded from local application storage.
    LocalSaved,
    /// Imported from XML profile file.
    ImportedXml,
    /// Imported from JSON profile file.
    ImportedJson,
    /// Restored factory defaults.
    FactoryDefault,
}

/// Synchronization status between hardware memory and local profile (`data-model.md §2.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncStatus {
    /// No device connected; session operates on local profile only.
    LocalOnly,
    /// Local profile matches hardware memory reading.
    InSync,
    /// Hardware and local profiles differ; user explicitly decides how to reconcile.
    Diverged,
    /// Active mode lacks proven hardware config read; never silently overwrites local or flash.
    UnverifiedHardwareState,
}

/// Complete serializable Mouse RS7 configuration profile (`data-model.md §1.8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProfile {
    /// Canonical schema version string.
    pub schema_version: String,
    /// Human-readable profile name.
    pub profile_name: String,
    /// DPI stages configuration.
    pub dpi: DpiConfiguration,
    /// Polling rate, sensor parameters, and debounce.
    pub performance: PerformanceSettings,
    /// Eight physical button mappings.
    pub buttons: ButtonMapping,
    /// Macro bank (up to 32 macros).
    pub macros: Vec<MacroDefinition>,
    /// Origin metadata for UI/sync display.
    pub source_origin: ProfileOrigin,
}

impl DeviceProfile {
    /// Validates schema version, profile name, all sub-configs, and macro references.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut reasons = Vec::new();

        if self.schema_version.trim().is_empty() {
            reasons.push("schema_version cannot be empty".to_string());
        }
        if self.profile_name.trim().is_empty() {
            reasons.push("profile_name cannot be empty".to_string());
        }

        if let Err(err) = self.dpi.validate() {
            reasons.push(err.to_string());
        }
        if let Err(err) = self.performance.validate() {
            reasons.push(err.to_string());
        }
        if let Err(err) = self.buttons.validate() {
            reasons.push(err.to_string());
        }

        if self.macros.len() > MAX_MACROS {
            reasons.push(format!("cannot exceed {MAX_MACROS} macros"));
        }

        let mut macro_ids = HashSet::new();
        for m in &self.macros {
            if let Err(err) = m.validate() {
                reasons.push(err.to_string());
            }
            if !macro_ids.insert(m.id.clone()) {
                reasons.push(format!("duplicate macro id '{}'", m.id));
            }
        }

        for slot in &self.buttons.slots {
            if let ButtonAction::MacroRef { macro_id } = &slot.action {
                if !macro_ids.contains(macro_id) {
                    reasons.push(format!(
                        "button {} references missing macro '{}'",
                        slot.physical_id, macro_id
                    ));
                }
            }
        }

        if reasons.is_empty() {
            Ok(())
        } else {
            Err(DomainError::ProfileValidationFailed { reasons })
        }
    }
}
