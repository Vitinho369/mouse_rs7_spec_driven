use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::types::{ConnectionMode, FeatureId};

/// Errors produced by communication transports, protocol codecs, or hardware I/O.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum TransportError {
    /// No active device connection is open.
    #[error("device is not connected")]
    NotConnected,

    /// No compatible RS7 device was found during discovery.
    #[error("compatible RS7 device not found")]
    DeviceNotFound,

    /// Operating system denied access to HID or Bluetooth hardware.
    #[error("hardware access permission denied: {os_hint}")]
    PermissionDenied {
        /// OS-specific guidance (e.g., udev rules on Linux, Input Monitoring on macOS).
        os_hint: String,
    },

    /// Requested feature is unsupported in the active connection mode.
    #[error("feature {feature:?} is not supported in mode {mode:?}")]
    UnsupportedInMode {
        /// Target feature identifier.
        feature: FeatureId,
        /// Active connection mode.
        mode: ConnectionMode,
    },

    /// Protocol command is unknown or unverified for real hardware transmission.
    #[error("protocol feature {feature:?} is not implemented or unverified")]
    UnimplementedProtocolFeature {
        /// Target feature identifier.
        feature: FeatureId,
    },

    /// Device failed to respond within the configured deadline.
    #[error("communication timeout during {operation}")]
    Timeout {
        /// Name of the timed-out operation.
        operation: String,
    },

    /// Recoverable transport read/write error.
    #[error("transport I/O failure: {detail}")]
    IoFailure {
        /// Human-readable error detail.
        detail: String,
    },

    /// Packet checksum verification failed before payload acceptance.
    #[error("invalid packet checksum (expected 0x{expected:04X}, actual 0x{actual:04X})")]
    InvalidChecksum {
        /// Checksum computed locally.
        expected: u16,
        /// Checksum carried by the packet.
        actual: u16,
    },

    /// Packet length, framing, or header did not match protocol expectations.
    #[error("malformed packet: {reason}")]
    MalformedPacket {
        /// Description of the structural mismatch.
        reason: String,
    },
}

/// Errors produced by domain validation, profile integrity, or serialization rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum DomainError {
    /// DPI value violates range (50..=26000) or step (multiple of 50).
    #[error("invalid DPI value: {value} (must be 50..=26000 in increments of 50)")]
    InvalidDpiValue {
        /// Rejected DPI value.
        value: u16,
    },

    /// Number of DPI stages is outside 1..=6.
    #[error("invalid DPI stage count: {count} (must be 1..=6)")]
    InvalidDpiStageCount {
        /// Rejected stage count.
        count: usize,
    },

    /// Debounce duration is outside 0..=20 ms.
    #[error("invalid debounce value: {ms} ms (must be 0..=20)")]
    InvalidDebounce {
        /// Rejected debounce value in milliseconds.
        ms: u8,
    },

    /// Attempted to remove or remap the last remaining primary click button.
    #[error("primary click button is protected and at least one button must keep PrimaryClick")]
    PrimaryButtonProtected,

    /// Attempted to store more than the maximum allowed 32 macros.
    #[error("macro limit exceeded (maximum {max} macros allowed)")]
    MacroLimitExceeded {
        /// Maximum supported macro count.
        max: usize,
    },

    /// Referenced macro identifier does not exist.
    #[error("macro not found: {macro_id}")]
    MacroNotFound {
        /// Missing macro identifier.
        macro_id: String,
    },

    /// Imported or edited profile failed schema/invariant validation.
    #[error("profile validation failed: {reasons:?}")]
    ProfileValidationFailed {
        /// List of validation error descriptions.
        reasons: Vec<String>,
    },

    /// XML or JSON serialization/deserialization error.
    #[error("{format} serialization error: {detail}")]
    SerializationError {
        /// Format name (`XML` or `JSON`).
        format: String,
        /// Diagnostic detail.
        detail: String,
    },
}
