use async_trait::async_trait;
use rs7_domain::{
    ConnectionMode, DeviceDescriptor, ExecutionOrigin, FeatureId, TransportCapabilities,
    TransportError,
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

/// Broadcast receiver for raw inbound packets/notifications from a transport.
pub type NotificationReceiver = broadcast::Receiver<Vec<u8>>;

/// Connection lifecycle state exposed by `DeviceManagerPort`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceConnectionState {
    /// No device currently selected or attached.
    Disconnected,
    /// Opening endpoint or probing descriptors.
    Connecting,
    /// Connected with at least one proven or simulated write/control feature.
    ConnectedControllable,
    /// Connected without write control interface (e.g., BLE HID-only fallback).
    ConnectedReadOnly,
    /// Recoverable error occurred while preserving active local configuration.
    ErrorPreservingConfig {
        /// Diagnostic message describing the communication failure.
        reason: String,
    },
}

/// Immutable snapshot of the active device session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSnapshot {
    /// Active device descriptor, if any.
    pub descriptor: Option<DeviceDescriptor>,
    /// Current lifecycle state.
    pub connection_state: DeviceConnectionState,
    /// Most recent recoverable error, if any.
    pub last_error: Option<String>,
}

impl Default for DeviceSnapshot {
    fn default() -> Self {
        Self {
            descriptor: None,
            connection_state: DeviceConnectionState::Disconnected,
            last_error: None,
        }
    }
}

/// Outcome returned when dispatching an abstract command through `DeviceManagerPort`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandOutcome {
    /// Whether the command succeeded on the target transport.
    pub accepted: bool,
    /// Origin (`RealHardware` or `Simulated`).
    pub execution_origin: ExecutionOrigin,
    /// Human-readable operation summary.
    pub summary: String,
}

/// Direction of a logged protocol frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PacketDirection {
    /// Host -> Device.
    Outbound,
    /// Device -> Host.
    Inbound,
}

/// Result of packet checksum verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChecksumStatus {
    /// Checksum matched expected calculation.
    Valid,
    /// Checksum did not match expected calculation.
    Invalid {
        /// Expected checksum computed by codec.
        expected: u16,
        /// Actual checksum present in the packet.
        actual: u16,
    },
    /// Packet does not carry a checksum (e.g., raw unframed report).
    NotApplicable,
}

/// Transport/protocol inspection record emitted to `PacketInspectorSink`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketInspectionRecord {
    /// Monotonic sequence identifier within the session.
    pub seq_id: u64,
    /// Capture timestamp in Unix milliseconds.
    pub timestamp_ms: u64,
    /// Outbound or inbound direction.
    pub direction: PacketDirection,
    /// Physical mode (or mode simulated).
    pub transport: ConnectionMode,
    /// Interpreted command code or `"Unknown"`.
    pub command_code: Option<String>,
    /// Complete raw payload bytes.
    pub raw_bytes: Vec<u8>,
    /// Verification status of the packet checksum.
    pub checksum_status: ChecksumStatus,
    /// Real hardware vs offline simulation origin.
    pub execution_mode: ExecutionOrigin,
    /// Concise human-readable description.
    pub summary: String,
}

/// Low-level hardware or simulated transport boundary.
///
/// Implemented separately by HID, BLE, and Simulator crates so business logic
/// never depends directly on `hidapi` or `btleplug`.
#[async_trait]
pub trait DeviceTransport: Send + Sync {
    /// Metadata describing the endpoint and its mode.
    fn descriptor(&self) -> &DeviceDescriptor;

    /// Capability matrix supported by this transport instance.
    fn capabilities(&self) -> &TransportCapabilities;

    /// Opens the underlying endpoint without blocking the UI thread.
    async fn open(&mut self) -> Result<(), TransportError>;

    /// Gracefully closes the endpoint.
    async fn close(&mut self) -> Result<(), TransportError>;

    /// Returns true while the endpoint is open.
    fn is_open(&self) -> bool;

    /// Sends an already-encoded and checksum-validated frame.
    async fn send_packet(&self, frame: &[u8]) -> Result<(), TransportError>;

    /// Sends a frame and awaits a correlated response before `timeout_ms`.
    async fn transceive(&self, frame: &[u8], timeout_ms: u64) -> Result<Vec<u8>, TransportError>;

    /// Reads the next queued inbound packet without transmitting a new frame.
    ///
    /// Used when an unsolicited asynchronous notification precedes the expected
    /// response in an underlying HID input queue.
    async fn read_next_packet(&self, _timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        Err(TransportError::Timeout {
            operation: "read_next_packet".to_string(),
        })
    }

    /// Subscribes to asynchronous inbound packets/notifications (e.g. battery).
    fn subscribe_notifications(&self) -> NotificationReceiver;
}

/// High-level device discovery and lifecycle manager port.
#[async_trait]
pub trait DeviceManagerPort: Send + Sync {
    /// Scans all available transports asynchronously.
    async fn scan_devices(&self) -> Result<Vec<DeviceDescriptor>, TransportError>;

    /// Connects to an explicit `device_id` or selects automatically by priority (`USB > 2.4G > BLE`).
    async fn connect(&self, device_id: Option<&str>) -> Result<DeviceSnapshot, TransportError>;

    /// Disconnects the currently active transport while preserving local state.
    async fn disconnect(&self) -> Result<(), TransportError>;

    /// Returns the current immutable session snapshot.
    fn current_snapshot(&self) -> DeviceSnapshot;

    /// Dispatches raw encoded frame for a target feature with error handling.
    async fn dispatch_raw(
        &self,
        feature: FeatureId,
        frame: &[u8],
    ) -> Result<CommandOutcome, TransportError>;
}

/// Sink observing outbound and inbound protocol frames for diagnostics (RF11).
pub trait PacketInspectorSink: Send + Sync {
    /// Appends a packet inspection record.
    fn record(&self, entry: PacketInspectionRecord);

    /// Returns up to `limit` recent packet inspection records.
    fn list_recent(&self, limit: usize) -> Vec<PacketInspectionRecord>;

    /// Clears stored records.
    fn clear(&self);
}
