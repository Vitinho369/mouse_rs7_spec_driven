use serde::{Deserialize, Serialize};

/// Active physical transport mode for a detected Mouse RS7 device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionMode {
    /// Wired USB HID connection.
    UsbWired,
    /// Wireless 2.4 GHz dongle HID connection.
    Wireless24Ghz,
    /// Bluetooth Low Energy GATT connection.
    BluetoothLe,
}

impl ConnectionMode {
    /// Returns automatic selection priority (`USB > 2.4 GHz > BLE`).
    #[must_use]
    pub const fn priority_rank(self) -> u8 {
        match self {
            Self::UsbWired => 0,
            Self::Wireless24Ghz => 1,
            Self::BluetoothLe => 2,
        }
    }
}

/// Functional capabilities tracked per connection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FeatureId {
    /// Battery percentage and charging indicator telemetry.
    BatteryTelemetry,
    /// Reading current configuration from mouse hardware memory.
    ReadDeviceConfig,
    /// DPI stages and indicator RGB colors.
    DpiStages,
    /// USB/wireless polling rate selection.
    PollingRate,
    /// Sensor options (LOD, Motion Sync, Angle Snap, Ripple Control).
    SensorSettings,
    /// Click debounce time configuration.
    Debounce,
    /// Physical button 1..=8 remapping.
    ButtonMapping,
    /// Persistent macro storage in hardware or profile.
    MacroStorage,
    /// Macro playback/execution.
    MacroExecution,
    /// Factory defaults restoration command.
    FactoryReset,
}

/// Provenance and verification level for a feature or protocol command.
///
/// Enforces Constitution Principle IX: unverified commands must stay `Unimplemented`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportLevel {
    /// Verified by real hardware capture and reproducible protocol testing.
    Proven,
    /// Emulated offline in the simulator crate for hardware-free testing.
    Simulated,
    /// Unknown or not verified on the active transport; blocked from hardware transmission.
    Unimplemented,
}

/// Origin of a packet or execution event recorded by the inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExecutionOrigin {
    /// Traffic exchanged with a real physical device.
    RealHardware,
    /// Traffic exchanged with the offline simulator.
    Simulated,
}
