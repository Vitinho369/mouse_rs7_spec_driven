use serde::{Deserialize, Serialize};

use crate::types::{ConnectionMode, FeatureId, SupportLevel};

/// Explicit per-feature verification matrix for a transport or device session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportCapabilities {
    /// Support status for battery percentage and charging telemetry.
    pub battery_telemetry: SupportLevel,
    /// Support status for reading current device configuration.
    pub read_device_config: SupportLevel,
    /// Support status for DPI stage configuration and RGB indicator colors.
    pub dpi_stages: SupportLevel,
    /// Support status for polling rate configuration.
    pub polling_rate: SupportLevel,
    /// Support status for LOD, Motion Sync, Angle Snap, and Ripple Control.
    pub sensor_settings: SupportLevel,
    /// Support status for debounce configuration.
    pub debounce: SupportLevel,
    /// Support status for remapping the 8 physical buttons.
    pub button_mapping: SupportLevel,
    /// Support status for storing macros on device.
    pub macro_storage: SupportLevel,
    /// Support status for executing macros.
    pub macro_execution: SupportLevel,
    /// Support status for restoring device factory defaults.
    pub factory_reset: SupportLevel,
}

impl Default for TransportCapabilities {
    fn default() -> Self {
        Self::all_unimplemented()
    }
}

impl TransportCapabilities {
    /// Safe baseline where all features start as `Unimplemented`.
    #[must_use]
    pub const fn all_unimplemented() -> Self {
        Self {
            battery_telemetry: SupportLevel::Unimplemented,
            read_device_config: SupportLevel::Unimplemented,
            dpi_stages: SupportLevel::Unimplemented,
            polling_rate: SupportLevel::Unimplemented,
            sensor_settings: SupportLevel::Unimplemented,
            debounce: SupportLevel::Unimplemented,
            button_mapping: SupportLevel::Unimplemented,
            macro_storage: SupportLevel::Unimplemented,
            macro_execution: SupportLevel::Unimplemented,
            factory_reset: SupportLevel::Unimplemented,
        }
    }

    /// Offline simulator matrix where supported features are marked `Simulated`.
    #[must_use]
    pub const fn all_simulated() -> Self {
        Self {
            battery_telemetry: SupportLevel::Simulated,
            read_device_config: SupportLevel::Simulated,
            dpi_stages: SupportLevel::Simulated,
            polling_rate: SupportLevel::Simulated,
            sensor_settings: SupportLevel::Simulated,
            debounce: SupportLevel::Simulated,
            button_mapping: SupportLevel::Simulated,
            macro_storage: SupportLevel::Simulated,
            macro_execution: SupportLevel::Simulated,
            factory_reset: SupportLevel::Simulated,
        }
    }

    /// Returns the support level for the requested feature.
    #[must_use]
    pub const fn support_for(&self, feature: FeatureId) -> SupportLevel {
        match feature {
            FeatureId::BatteryTelemetry => self.battery_telemetry,
            FeatureId::ReadDeviceConfig => self.read_device_config,
            FeatureId::DpiStages => self.dpi_stages,
            FeatureId::PollingRate => self.polling_rate,
            FeatureId::SensorSettings => self.sensor_settings,
            FeatureId::Debounce => self.debounce,
            FeatureId::ButtonMapping => self.button_mapping,
            FeatureId::MacroStorage => self.macro_storage,
            FeatureId::MacroExecution => self.macro_execution,
            FeatureId::FactoryReset => self.factory_reset,
        }
    }

    /// Returns true if any write/control capability is `Proven` or `Simulated`.
    #[must_use]
    pub const fn has_write_control(&self) -> bool {
        !matches!(self.dpi_stages, SupportLevel::Unimplemented)
            || !matches!(self.polling_rate, SupportLevel::Unimplemented)
            || !matches!(self.sensor_settings, SupportLevel::Unimplemented)
            || !matches!(self.debounce, SupportLevel::Unimplemented)
            || !matches!(self.button_mapping, SupportLevel::Unimplemented)
            || !matches!(self.macro_storage, SupportLevel::Unimplemented)
            || !matches!(self.factory_reset, SupportLevel::Unimplemented)
    }
}

/// Detected Mouse RS7 instance metadata and capabilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceDescriptor {
    /// Stable identifier of the detected transport endpoint.
    pub device_id: String,
    /// Connection mode recognized by the adapter.
    pub mode: ConnectionMode,
    /// Vendor ID reported by the OS descriptor (`None` if unavailable).
    pub vendor_id: u16,
    /// Product ID reported by the OS descriptor (`None` if unavailable).
    pub product_id: u16,
    /// Human-readable product name from the OS descriptor.
    pub product_name: String,
    /// Firmware version if a proven query command exists.
    pub firmware_version: Option<String>,
    /// Per-feature support matrix for this transport.
    pub capabilities: TransportCapabilities,
}
