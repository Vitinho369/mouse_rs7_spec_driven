use rs7_domain::{ConnectionMode, FeatureId, SupportLevel, TransportCapabilities, TransportError};

/// Capability matrix separating real proven hardware support from offline simulation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolCapabilityMatrix {
    /// Capabilities for wired USB (`UsbWired`).
    pub usb: TransportCapabilities,
    /// Capabilities for 2.4 GHz wireless dongle (`Wireless24Ghz`).
    pub wireless_24g: TransportCapabilities,
    /// Capabilities for Bluetooth LE (`BluetoothLe`).
    pub ble: TransportCapabilities,
}

impl Default for ProtocolCapabilityMatrix {
    fn default() -> Self {
        Self::hardware_unverified()
    }
}

impl ProtocolCapabilityMatrix {
    /// Default matrix for real hardware before Phase 2 RE proves commands.
    ///
    /// Every feature starts as `Unimplemented` per Constitution Principle IX.
    #[must_use]
    pub const fn hardware_unverified() -> Self {
        Self {
            usb: TransportCapabilities::all_unimplemented(),
            wireless_24g: TransportCapabilities::all_unimplemented(),
            ble: TransportCapabilities::all_unimplemented(),
        }
    }

    /// Offline simulation matrix where USB and 2.4 GHz are `Simulated` and BLE
    /// defaults to read-only (`Unimplemented` write/telemetry) unless overridden.
    #[must_use]
    pub const fn simulator_default() -> Self {
        Self {
            usb: TransportCapabilities::all_simulated(),
            wireless_24g: TransportCapabilities::all_simulated(),
            ble: TransportCapabilities::all_unimplemented(),
        }
    }

    /// Real hardware matrix reflecting features experimentally `Proven` on `A8A5:2255` (2.4 GHz).
    ///
    /// USB (`A8A4:2255`), BLE, sensor/debounce, buttons, macros, and factory reset stay `Unimplemented`
    /// per Constitution Principle IX until explicitly verified on physical hardware.
    #[must_use]
    pub const fn rs7_verified_24g() -> Self {
        Self {
            usb: TransportCapabilities::all_unimplemented(),
            wireless_24g: TransportCapabilities {
                battery_telemetry: SupportLevel::Proven,
                read_device_config: SupportLevel::Proven,
                dpi_stages: SupportLevel::Proven,
                polling_rate: SupportLevel::Proven,
                sensor_settings: SupportLevel::Unimplemented,
                debounce: SupportLevel::Unimplemented,
                button_mapping: SupportLevel::Proven,
                macro_storage: SupportLevel::Unimplemented,
                macro_execution: SupportLevel::Unimplemented,
                factory_reset: SupportLevel::Unimplemented,
            },
            ble: TransportCapabilities::all_unimplemented(),
        }
    }

    /// Returns capability struct for a specific `ConnectionMode`.
    #[must_use]
    pub const fn for_mode(&self, mode: ConnectionMode) -> &TransportCapabilities {
        match mode {
            ConnectionMode::UsbWired => &self.usb,
            ConnectionMode::Wireless24Ghz => &self.wireless_24g,
            ConnectionMode::BluetoothLe => &self.ble,
        }
    }

    /// Returns `SupportLevel` for `(mode, feature)`.
    #[must_use]
    pub const fn support_for(&self, mode: ConnectionMode, feature: FeatureId) -> SupportLevel {
        self.for_mode(mode).support_for(feature)
    }
}

/// Guards protocol encoding so `Unimplemented` features are never transmitted.
pub fn ensure_supported(
    level: SupportLevel,
    feature: FeatureId,
    _mode: ConnectionMode,
) -> Result<(), TransportError> {
    match level {
        SupportLevel::Proven | SupportLevel::Simulated => Ok(()),
        SupportLevel::Unimplemented => {
            Err(TransportError::UnimplementedProtocolFeature { feature })
        }
    }
}
