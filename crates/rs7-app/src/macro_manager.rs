use rs7_config::MacroManagerPort;
use rs7_domain::{DomainError, MacroBank, MacroDefinition};

/// Application-level macro bank manager enforcing the 32-macro limit (RF08).
#[derive(Debug, Clone, Default)]
pub struct MacroManager {
    bank: MacroBank,
}

impl MacroManager {
    /// Creates an empty `MacroManager`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bank: MacroBank::new(),
        }
    }

    /// Replaces the entire bank from a validated slice of macros.
    pub fn load_all(&mut self, macros: Vec<MacroDefinition>) -> Result<(), DomainError> {
        self.bank = MacroBank::from_vec(macros)?;
        Ok(())
    }

    /// Retrieves a macro by identifier.
    #[must_use]
    pub fn get(&self, macro_id: &str) -> Option<&MacroDefinition> {
        self.bank.get(macro_id)
    }
}

impl MacroManagerPort for MacroManager {
    type Macro = MacroDefinition;

    fn list_macros(&self) -> &[Self::Macro] {
        self.bank.list()
    }

    fn upsert_macro(&mut self, macro_def: Self::Macro) -> Result<(), DomainError> {
        self.bank.upsert(macro_def)
    }

    fn delete_macro(&mut self, macro_id: &str) -> Result<(), DomainError> {
        self.bank.delete(macro_id)
    }

    fn validate_limit(&self) -> Result<(), DomainError> {
        self.bank.validate_insert_capacity()
    }
}
