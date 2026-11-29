use rs7_domain::{
    ButtonSlot, ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel, TransportError,
};
use serde::{Deserialize, Serialize};

/// Pure checksum computation and verification contract.
pub trait ChecksumStrategy: Send + Sync {
    /// Computes checksum over packet bytes excluding the checksum field.
    fn compute(&self, payload_without_checksum: &[u8]) -> u16;

    /// Verifies the embedded checksum of a full packet before payload parsing.
    fn verify(&self, full_packet: &[u8]) -> Result<(), TransportError>;
}

/// Encoded frame ready for transport transmission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodedFrame {
    /// Feature associated with this frame.
    pub feature: FeatureId,
    /// Command label for packet inspector logs.
    pub command_label: String,
    /// Serialized bytes including validated checksum.
    pub raw_bytes: Vec<u8>,
    /// Indicates whether bytes belong to real hardware or offline simulation.
    pub origin: ExecutionOrigin,
}

/// Abstract protocol commands decoupled from concrete wire opcodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtocolCommand {
    /// Request battery level and charging status.
    QueryBattery,
    /// Read current configuration stored on device.
    ReadConfig,
    /// Configure DPI stages (`(dpi, r, g, b)` tuples and active stage index).
    SetDpiStages {
        /// Active stage index (`0..stages.len()`).
        active_stage_index: u8,
        /// Stage values `(dpi, r, g, b)`.
        stages: Vec<(u16, u8, u8, u8)>,
    },
    /// Configure polling rate (`125..=8000 Hz`, subject to mode capabilities).
    SetPollingRate {
        /// Polling rate in Hz.
        polling_rate_hz: u16,
    },
    /// Configure polling rate, LOD code, sensor flags, and debounce.
    SetPerformance {
        /// Polling rate in Hz.
        polling_rate_hz: u16,
        /// Abstract LOD level code.
        lod_code: u8,
        /// Motion Sync toggle.
        motion_sync: bool,
        /// Angle Snap toggle.
        angle_snap: bool,
        /// Ripple Control toggle.
        ripple_control: bool,
        /// Debounce time in ms (`0..=20`).
        debounce_ms: u8,
    },
    /// Read current 8-button keymap configuration stored on device (`0x08`).
    ReadButtons,
    /// Configure physical button mappings (`(physical_id, action_code)`).
    SetButtonMappings {
        /// Pairs of physical button ID and abstract action code.
        slots: Vec<(u8, u16)>,
    },
    /// Configure complete typed 8-button mappings (`ButtonSlot` including `KeyCombo`/`Media`).
    SetButtonProfile {
        /// Complete list of `ButtonSlot` entries (`physical_id 1..=8`).
        slots: Vec<ButtonSlot>,
    },
    /// Store or update a macro slot on device.
    SaveMacro {
        /// Macro slot/index.
        slot_index: u8,
        /// Encoded abstract events `(kind_code, value, delay_ms)`.
        events: Vec<(u8, u16, u32)>,
    },
    /// Execute a stored macro.
    ExecuteMacro {
        /// Macro slot/index.
        slot_index: u8,
    },
    /// Restore factory defaults on device.
    RestoreFactoryDefaults,
}

impl ProtocolCommand {
    /// Maps each abstract command to its capability identifier.
    #[must_use]
    pub const fn feature_id(&self) -> FeatureId {
        match self {
            Self::QueryBattery => FeatureId::BatteryTelemetry,
            Self::ReadConfig => FeatureId::ReadDeviceConfig,
            Self::SetDpiStages { .. } => FeatureId::DpiStages,
            Self::SetPollingRate { .. } => FeatureId::PollingRate,
            Self::SetPerformance { .. } => FeatureId::SensorSettings,
            Self::ReadButtons | Self::SetButtonMappings { .. } | Self::SetButtonProfile { .. } => {
                FeatureId::ButtonMapping
            }
            Self::SaveMacro { .. } => FeatureId::MacroStorage,
            Self::ExecuteMacro { .. } => FeatureId::MacroExecution,
            Self::RestoreFactoryDefaults => FeatureId::FactoryReset,
        }
    }
}

/// Decoded inbound response or asynchronous notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecodedPacket {
    /// Battery telemetry reading (`percentage`, `is_charging`).
    BatteryReport {
        /// Battery percentage (`0..=100`).
        percentage: u8,
        /// Charging indicator.
        is_charging: bool,
    },
    /// Command acknowledgement from device or simulator.
    CommandAck {
        /// Acknowledged command label.
        command_label: String,
        /// Whether the device accepted the command.
        accepted: bool,
    },
    /// Echoed/read configuration snapshot payload.
    ConfigSnapshot {
        /// Raw snapshot payload bytes for higher layers.
        data: Vec<u8>,
    },
    /// Read 8-button keymap snapshot payload (`32` bytes = `8 × 4 B` slots from `0x08`).
    ButtonMapSnapshot {
        /// Raw 32-byte keymap block (`slots[0..8]`).
        data: Vec<u8>,
    },
}

/// Pure, synchronous, I/O-free protocol codec contract.
pub trait ProtocolCodec: Send + Sync {
    /// Returns provenance/support level for `(mode, feature)`.
    fn support_for(&self, mode: ConnectionMode, feature: FeatureId) -> SupportLevel;

    /// Encodes a domain command into a checksum-protected frame.
    ///
    /// MUST reject any `Unimplemented` feature before emitting bytes.
    fn encode_command(
        &self,
        mode: ConnectionMode,
        command: ProtocolCommand,
    ) -> Result<EncodedFrame, TransportError>;

    /// Verifies checksum first and decodes an inbound response or notification.
    fn decode_packet(
        &self,
        mode: ConnectionMode,
        raw_bytes: &[u8],
    ) -> Result<DecodedPacket, TransportError>;

    /// Returns true if an inbound packet is an unsolicited asynchronous notification
    /// (such as RS7 `0xFA` telemetry/button event) rather than a command reply.
    fn is_async_notification(&self, _raw_bytes: &[u8]) -> bool {
        false
    }
}
