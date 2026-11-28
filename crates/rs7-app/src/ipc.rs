use rs7_domain::{
    ConnectionMode, DeviceDescriptor, DomainError, ExecutionOrigin, TransportCapabilities,
    TransportError,
};
use rs7_transport::{ChecksumStatus, DeviceConnectionState, DeviceSnapshot, PacketDirection};
use serde::{Deserialize, Serialize};

/// Standardized IPC error codes exposed to the Web frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApiErrorCode {
    /// Feature is unverified or unsupported in the active connection mode.
    UnimplementedInMode,
    /// Packet checksum verification failed.
    ChecksumMismatch,
    /// Device communication timed out.
    CommunicationTimeout,
    /// OS denied access to HID or BLE resource.
    PermissionDenied,
    /// Domain or profile validation rejected the input.
    ValidationError,
    /// No active device connection exists.
    NotConnected,
    /// Recoverable transport or filesystem I/O failure.
    IoFailure,
}

/// Structured, recoverable IPC error payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorDto {
    /// Machine-readable error code.
    pub code: ApiErrorCode,
    /// User-friendly error message.
    pub message: String,
    /// Indicates the application remains stable and operational.
    pub recoverable: bool,
    /// Confirms user configuration in memory/profile was preserved.
    pub preserved_local_state: bool,
}

/// Envelope returned by all Tauri IPC commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    /// True when the operation succeeded.
    pub ok: bool,
    /// Response payload when `ok == true`.
    pub data: Option<T>,
    /// Error metadata when `ok == false`.
    pub error: Option<ApiErrorDto>,
}

impl<T> ApiResponse<T> {
    /// Builds a successful IPC response.
    #[must_use]
    pub const fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    /// Builds a recoverable failure IPC response preserving local state.
    #[must_use]
    pub fn err(code: ApiErrorCode, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(ApiErrorDto {
                code,
                message: message.into(),
                recoverable: true,
                preserved_local_state: true,
            }),
        }
    }
}

impl From<&TransportError> for ApiErrorDto {
    fn from(err: &TransportError) -> Self {
        let code = match err {
            TransportError::NotConnected | TransportError::DeviceNotFound => {
                ApiErrorCode::NotConnected
            }
            TransportError::PermissionDenied { .. } => ApiErrorCode::PermissionDenied,
            TransportError::UnsupportedInMode { .. }
            | TransportError::UnimplementedProtocolFeature { .. } => {
                ApiErrorCode::UnimplementedInMode
            }
            TransportError::Timeout { .. } => ApiErrorCode::CommunicationTimeout,
            TransportError::IoFailure { .. } => ApiErrorCode::IoFailure,
            TransportError::InvalidChecksum { .. } | TransportError::MalformedPacket { .. } => {
                ApiErrorCode::ChecksumMismatch
            }
        };
        Self {
            code,
            message: err.to_string(),
            recoverable: true,
            preserved_local_state: true,
        }
    }
}

impl From<&DomainError> for ApiErrorDto {
    fn from(err: &DomainError) -> Self {
        let code = match err {
            DomainError::SerializationError { .. } => ApiErrorCode::IoFailure,
            _ => ApiErrorCode::ValidationError,
        };
        Self {
            code,
            message: err.to_string(),
            recoverable: true,
            preserved_local_state: true,
        }
    }
}

/// Transport capability matrix DTO.
pub type TransportCapabilitiesDto = TransportCapabilities;

/// Detected device metadata DTO.
pub type DeviceDescriptorDto = DeviceDescriptor;

/// Battery status string representation across IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryReadStatusDto {
    /// Initial state before the first valid reading arrives.
    WaitingInitialReading,
    /// Stabilized valid reading.
    Valid,
    /// Temporarily unavailable (e.g. disconnected).
    Unavailable,
    /// Telemetry unsupported on active connection mode.
    Unsupported,
}

/// Battery telemetry DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryStateDto {
    /// Lifecycle status of the reading.
    pub status: BatteryReadStatusDto,
    /// Stabilized percentage (`0..=100`) when `Valid`.
    pub percentage: Option<u8>,
    /// Charging state if reported.
    pub is_charging: Option<bool>,
    /// Unfiltered raw percentage for diagnostics.
    pub raw_percentage: Option<u8>,
    /// Timestamp of last accepted sample in Unix ms.
    pub updated_at_ms: Option<u64>,
}

impl Default for BatteryStateDto {
    fn default() -> Self {
        Self {
            status: BatteryReadStatusDto::WaitingInitialReading,
            percentage: None,
            is_charging: None,
            raw_percentage: None,
            updated_at_ms: None,
        }
    }
}

/// Device session snapshot DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSessionSnapshotDto {
    /// Active device descriptor if detected.
    pub descriptor: Option<DeviceDescriptorDto>,
    /// Current connection state.
    pub connection_state: DeviceConnectionState,
    /// Last recoverable error message.
    pub last_error: Option<String>,
}

impl From<DeviceSnapshot> for DeviceSessionSnapshotDto {
    fn from(value: DeviceSnapshot) -> Self {
        Self {
            descriptor: value.descriptor,
            connection_state: value.connection_state,
            last_error: value.last_error,
        }
    }
}

/// Synchronization status between hardware memory and local profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SyncStatusDto {
    /// No hardware connected; local profile only.
    #[default]
    LocalOnly,
    /// Local profile matches hardware memory.
    InSync,
    /// Local profile and hardware differ; awaiting explicit user choice.
    Diverged,
    /// Hardware read is unverified on the active mode.
    UnverifiedHardwareState,
}

/// Single DPI stage DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStageDto {
    /// 1-based stage index (`1..=6`).
    pub index: u8,
    /// DPI sensitivity (`50..=26000` in steps of 50).
    pub dpi: u16,
    /// Hex RGB indicator color (`#RRGGBB`).
    pub color_hex: String,
    /// Whether stage is enabled.
    pub enabled: bool,
}

/// DPI configuration DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiConfigurationDto {
    /// Configured stages (`1..=6`).
    pub stages: Vec<DpiStageDto>,
    /// Active 0-based stage index.
    pub active_stage_index: u8,
}

/// Sensor and polling performance DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceSettingsDto {
    /// Polling rate in Hz (`125`, `250`, `500`, `1000`, `2000`, `4000`, `8000`).
    pub polling_rate_hz: u16,
    /// LOD option label or raw code.
    pub lod: String,
    /// Motion Sync flag.
    pub motion_sync: bool,
    /// Angle Snap flag.
    pub angle_snap: bool,
    /// Ripple Control flag.
    pub ripple_control: bool,
    /// Click debounce time (`0..=20` ms).
    pub debounce_ms: u8,
}

/// Single physical button slot DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonSlotDto {
    /// Physical button index (`1..=8`).
    pub physical_id: u8,
    /// Assigned action variant identifier.
    pub action_kind: String,
    /// Optional action argument (key, macro id, etc.).
    pub action_value: Option<String>,
}

/// Eight-button mapping DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonMappingDto {
    /// All 8 button assignments.
    pub slots: Vec<ButtonSlotDto>,
}

/// Single macro event DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEventDto {
    /// Event kind (`KeyDown`, `KeyUp`, `MouseDown`, `MouseUp`).
    pub kind: String,
    /// Key or mouse button code.
    pub code: String,
    /// Inter-event delay in milliseconds.
    pub delay_ms: u32,
}

/// Macro definition DTO (max 32 per profile).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinitionDto {
    /// Unique macro identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Repeat policy (`Once`, `WhileHeld`, `Toggle`, or `Count(n)`).
    pub repeat_mode: String,
    /// Ordered event sequence.
    pub events: Vec<MacroEventDto>,
}

/// Full configuration profile DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProfileDto {
    /// Schema version string.
    pub schema_version: String,
    /// Human-readable profile name.
    pub profile_name: String,
    /// DPI configuration.
    pub dpi: DpiConfigurationDto,
    /// Sensor and polling configuration.
    pub performance: PerformanceSettingsDto,
    /// 8-button mappings.
    pub buttons: ButtonMappingDto,
    /// Macro bank (up to 32 macros).
    pub macros: Vec<MacroDefinitionDto>,
    /// Profile provenance (`HardwareRead`, `LocalSaved`, `ImportedXml`, `ImportedJson`, `FactoryDefault`).
    pub source_origin: String,
}

/// Combined application session state DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSessionStateDto {
    /// Active device connection snapshot.
    pub session: DeviceSessionSnapshotDto,
    /// Current battery telemetry state.
    pub battery: BatteryStateDto,
    /// Active profile in memory (optional until loaded in US5).
    pub profile: Option<DeviceProfileDto>,
    /// Hardware vs local sync status.
    pub sync_status: SyncStatusDto,
    /// True when UI edits await explicit "Apply" submission.
    pub has_pending_changes: bool,
}

/// Apply action result DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyOutcomeDto {
    /// Whether the operation succeeded.
    pub applied: bool,
    /// Real hardware vs simulator origin.
    pub execution_origin: ExecutionOrigin,
    /// Outcome summary message.
    pub message: String,
}

/// Packet inspector entry DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketInspectionEntryDto {
    /// Monotonic sequence id.
    pub seq_id: u64,
    /// Capture timestamp in Unix ms.
    pub timestamp_ms: u64,
    /// Outbound or inbound direction.
    pub direction: PacketDirection,
    /// Connection mode associated with the packet.
    pub transport: ConnectionMode,
    /// Command identifier or `"Unknown"`.
    pub command_code: Option<String>,
    /// Hex-formatted payload bytes.
    pub raw_bytes_hex: String,
    /// Checksum validation outcome.
    pub checksum_status: ChecksumStatus,
    /// Real hardware vs simulation origin.
    pub execution_mode: ExecutionOrigin,
    /// Concise summary.
    pub summary: String,
}

/// Simulation fault selection DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulationFaultDto {
    /// Fault kind (`None`, `Timeout`, `Disconnected`, `InvalidChecksumResponse`, `IoFailure`).
    pub kind: String,
    /// Optional detail message for `IoFailure`.
    pub detail: Option<String>,
}

/// Application toast/banner notification DTO (`app://notification`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppNotificationDto {
    /// Severity level (`info`, `warning`, `error`).
    pub severity: String,
    /// Short notification title.
    pub title: String,
    /// User-facing explanation in Portuguese or technical diagnostic summary.
    pub message: String,
}
