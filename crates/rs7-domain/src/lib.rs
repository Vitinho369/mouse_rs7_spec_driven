//! Core domain entities, validation rules, and invariants for Mouse RS7 Controller.

pub mod battery;
pub mod buttons;
pub mod device;
pub mod error;
pub mod macros;
pub mod performance;
pub mod profile;
pub mod types;

pub use battery::{BatteryReadStatus, BatteryState, StabilityWindow};
pub use buttons::{ButtonAction, ButtonMapping, ButtonSlot, PHYSICAL_BUTTON_COUNT};
pub use device::{DeviceDescriptor, TransportCapabilities};
pub use error::{DomainError, TransportError};
pub use macros::{
    MacroBank, MacroDefinition, MacroEvent, MacroEventKind, MacroRepeatMode, MAX_MACROS,
    MAX_MACRO_NAME_LEN,
};
pub use performance::{
    DpiConfiguration, DpiStage, LodLevel, PerformanceSettings, PollingRate, RgbColor, DPI_STEP,
    MAX_DEBOUNCE_MS, MAX_DPI, MAX_DPI_STAGES, MIN_DPI,
};
pub use profile::{DeviceProfile, ProfileOrigin, SyncStatus};
pub use types::{ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel};
