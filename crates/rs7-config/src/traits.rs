use rs7_domain::DomainError;

/// Supported profile interchange formats (RF09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFormat {
    /// Legacy XML format compatible with original RS7 driver (`YJXUI.dll`).
    XmlLegacy,
    /// Canonical JSON profile format.
    JsonCanonical,
}

/// Serialization/deserialization boundary for configuration profiles.
pub trait ProfileCodec: Send + Sync {
    /// Target profile model type.
    type Profile;

    /// Returns the format handled by this codec.
    fn format(&self) -> ProfileFormat;

    /// Serializes a validated profile to text.
    fn serialize(&self, profile: &Self::Profile) -> Result<String, DomainError>;

    /// Parses and validates a profile from text without mutating active state on failure.
    fn deserialize(&self, input: &str) -> Result<Self::Profile, DomainError>;
}

/// Local storage boundary for persisting the active user profile across sessions.
pub trait ProfileRepository: Send + Sync {
    /// Target profile model type.
    type Profile;

    /// Loads the saved local profile if present.
    fn load_active(&self) -> Result<Option<Self::Profile>, DomainError>;

    /// Atomically saves the active profile to local user storage.
    fn save_active(&self, profile: &Self::Profile) -> Result<(), DomainError>;
}

/// Domain port for managing up to 32 macros (RF08).
pub trait MacroManagerPort: Send + Sync {
    /// Macro definition type.
    type Macro;

    /// Lists all stored macros.
    fn list_macros(&self) -> &[Self::Macro];

    /// Inserts or updates a macro while enforcing the 32-macro limit.
    fn upsert_macro(&mut self, macro_def: Self::Macro) -> Result<(), DomainError>;

    /// Deletes a macro by identifier.
    fn delete_macro(&mut self, macro_id: &str) -> Result<(), DomainError>;

    /// Validates that adding another macro will not exceed 32 items.
    fn validate_limit(&self) -> Result<(), DomainError>;
}
