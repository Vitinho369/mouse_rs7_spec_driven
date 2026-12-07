//! Offline simulated device transport for hardware-free testing and fault injection.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

use async_trait::async_trait;
use rs7_domain::{
    ConnectionMode, DeviceDescriptor, FeatureId, TransportCapabilities, TransportError,
};
use rs7_protocol::{
    ChecksumStrategy, ProtocolCodec, SimulatedProtocolCodec, XorSum16Checksum,
    RS7_DEFAULT_BUTTON_BLOCK,
};
use rs7_transport::{DeviceTransport, NotificationReceiver};
use tokio::sync::broadcast;

/// Fault injection modes supported by `SimulatedDeviceTransport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimulationFault {
    /// Normal simulated operation.
    None,
    /// Simulates a device response timeout.
    Timeout,
    /// Simulates abrupt disconnection / link drop.
    Disconnected,
    /// Corrupts one bit of the outbound response checksum.
    InvalidChecksumResponse,
    /// Simulates a recoverable transport I/O error.
    IoFailure(String),
}

/// Hardware-free `DeviceTransport` implementation for offline testing and demos.
///
/// All responses and events carry `ExecutionOrigin::Simulated` semantics.
pub struct SimulatedDeviceTransport {
    descriptor: DeviceDescriptor,
    codec: SimulatedProtocolCodec,
    opened: AtomicBool,
    fault: RwLock<SimulationFault>,
    tx: broadcast::Sender<Vec<u8>>,
    last_written_frames: RwLock<Vec<Vec<u8>>>,
}

impl SimulatedDeviceTransport {
    /// Creates a simulated USB wired RS7 device.
    #[must_use]
    pub fn new_usb() -> Self {
        Self::with_mode(
            "sim://rs7-usb-0",
            ConnectionMode::UsbWired,
            0xA8A4,
            0x2255,
            "Mouse RS7 (Simulated USB)",
            TransportCapabilities::all_simulated(),
        )
    }

    /// Creates a simulated 2.4 GHz wireless dongle RS7 device.
    #[must_use]
    pub fn new_wireless_24g() -> Self {
        Self::with_mode(
            "sim://rs7-24g-0",
            ConnectionMode::Wireless24Ghz,
            0xA8A5,
            0x2255,
            "Mouse RS7 (Simulated 2.4G)",
            TransportCapabilities::all_simulated(),
        )
    }

    /// Creates a simulated Bluetooth LE device in `ConnectedReadOnly` state
    /// (no proprietary write or telemetry channel).
    #[must_use]
    pub fn new_ble_read_only() -> Self {
        Self::with_mode(
            "sim://rs7-ble-0",
            ConnectionMode::BluetoothLe,
            0x2717,
            0x32B0,
            "Mouse RS7 (Simulated BLE ReadOnly)",
            TransportCapabilities::all_unimplemented(),
        )
    }

    /// Creates a simulated transport with explicit metadata and capabilities.
    #[must_use]
    pub fn with_mode(
        device_id: impl Into<String>,
        mode: ConnectionMode,
        vendor_id: u16,
        product_id: u16,
        product_name: impl Into<String>,
        capabilities: TransportCapabilities,
    ) -> Self {
        let (tx, _rx) = broadcast::channel(64);
        let descriptor = DeviceDescriptor {
            device_id: device_id.into(),
            mode,
            vendor_id,
            product_id,
            product_name: product_name.into(),
            firmware_version: Some("sim-0.1.0".to_string()),
            capabilities: capabilities.clone(),
        };
        let mut matrix = rs7_protocol::ProtocolCapabilityMatrix::simulator_default();
        match mode {
            ConnectionMode::UsbWired => matrix.usb = capabilities,
            ConnectionMode::Wireless24Ghz => matrix.wireless_24g = capabilities,
            ConnectionMode::BluetoothLe => matrix.ble = capabilities,
        }
        Self {
            descriptor,
            codec: SimulatedProtocolCodec::new(matrix),
            opened: AtomicBool::new(false),
            fault: RwLock::new(SimulationFault::None),
            tx,
            last_written_frames: RwLock::new(Vec::new()),
        }
    }

    /// Sets the active fault injection mode.
    pub fn set_fault(&self, fault: SimulationFault) {
        if let Ok(mut guard) = self.fault.write() {
            *guard = fault;
        }
    }

    /// Opens the simulated transport using interior mutability (for shared composition wrappers).
    pub async fn open_shared(&self) -> Result<(), TransportError> {
        match self.current_fault() {
            SimulationFault::Disconnected => Err(TransportError::DeviceNotFound),
            SimulationFault::Timeout => Err(TransportError::Timeout {
                operation: "open".to_string(),
            }),
            SimulationFault::IoFailure(detail) => Err(TransportError::IoFailure { detail }),
            SimulationFault::None | SimulationFault::InvalidChecksumResponse => {
                self.opened.store(true, Ordering::SeqCst);
                Ok(())
            }
        }
    }

    /// Closes the simulated transport using interior mutability.
    pub fn close_shared(&self) {
        self.opened.store(false, Ordering::SeqCst);
    }

    /// Returns a copy of frames sent to this simulator.
    #[must_use]
    pub fn recorded_frames(&self) -> Vec<Vec<u8>> {
        self.last_written_frames
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Emits a simulated battery notification frame to subscribers.
    pub fn inject_battery_notification(&self, percentage: u8, is_charging: bool) {
        let frame = self
            .codec
            .encode_simulated_battery_event(percentage, is_charging);
        let _ = self.tx.send(frame);
    }

    /// Emits a sequence of battery notifications (e.g., to test anti-noise hysteresis).
    pub fn inject_battery_noise_sequence(&self, samples: &[(u8, bool)]) {
        for &(pct, charging) in samples {
            self.inject_battery_notification(pct, charging);
        }
    }

    fn current_fault(&self) -> SimulationFault {
        self.fault
            .read()
            .map(|guard| guard.clone())
            .unwrap_or(SimulationFault::None)
    }

    fn check_ready(&self, operation: &str) -> Result<SimulationFault, TransportError> {
        if !self.opened.load(Ordering::SeqCst) {
            return Err(TransportError::NotConnected);
        }
        let fault = self.current_fault();
        match fault {
            SimulationFault::Disconnected => {
                self.opened.store(false, Ordering::SeqCst);
                Err(TransportError::NotConnected)
            }
            SimulationFault::Timeout => Err(TransportError::Timeout {
                operation: operation.to_string(),
            }),
            SimulationFault::IoFailure(detail) => Err(TransportError::IoFailure { detail }),
            other => Ok(other),
        }
    }
}

#[async_trait]
impl DeviceTransport for SimulatedDeviceTransport {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn capabilities(&self) -> &TransportCapabilities {
        &self.descriptor.capabilities
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        match self.current_fault() {
            SimulationFault::Disconnected => Err(TransportError::DeviceNotFound),
            SimulationFault::Timeout => Err(TransportError::Timeout {
                operation: "open".to_string(),
            }),
            SimulationFault::IoFailure(detail) => Err(TransportError::IoFailure { detail }),
            SimulationFault::None | SimulationFault::InvalidChecksumResponse => {
                self.opened.store(true, Ordering::SeqCst);
                Ok(())
            }
        }
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        self.opened.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.opened.load(Ordering::SeqCst)
    }

    async fn send_packet(&self, frame: &[u8]) -> Result<(), TransportError> {
        let _ = self.check_ready("send_packet")?;
        if !self.descriptor.capabilities.has_write_control() {
            return Err(TransportError::UnsupportedInMode {
                feature: FeatureId::DpiStages,
                mode: self.descriptor.mode,
            });
        }
        XorSum16Checksum.verify(frame)?;
        if let Ok(mut guard) = self.last_written_frames.write() {
            guard.push(frame.to_vec());
        }
        Ok(())
    }

    async fn transceive(&self, frame: &[u8], _timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        let fault = self.check_ready("transceive")?;
        if !self.descriptor.capabilities.has_write_control() {
            return Err(TransportError::UnsupportedInMode {
                feature: FeatureId::DpiStages,
                mode: self.descriptor.mode,
            });
        }
        XorSum16Checksum.verify(frame)?;
        if let Ok(mut guard) = self.last_written_frames.write() {
            guard.push(frame.to_vec());
        }

        let mut rsp = match frame.get(1).copied() {
            Some(0x01) => self.codec.encode_simulated_battery_event(
                85,
                self.descriptor.mode == ConnectionMode::UsbWired,
            ),
            Some(0x0A) => self
                .codec
                .encode_simulated_button_snapshot(&RS7_DEFAULT_BUTTON_BLOCK),
            _ => self.codec.encode_simulated_ack(true, "SimulatedAck"),
        };
        if matches!(fault, SimulationFault::InvalidChecksumResponse) && !rsp.is_empty() {
            let last = rsp.len() - 1;
            rsp[last] ^= 0x01;
        }
        let _ = self
            .codec
            .support_for(self.descriptor.mode, FeatureId::DpiStages);
        Ok(rsp)
    }

    fn subscribe_notifications(&self) -> NotificationReceiver {
        self.tx.subscribe()
    }
}

/// Thread-safe shared handle implementing `DeviceTransport` over `Arc<SimulatedDeviceTransport>`.
pub struct SharedSimulatedTransport(pub std::sync::Arc<SimulatedDeviceTransport>);

#[async_trait]
impl DeviceTransport for SharedSimulatedTransport {
    fn descriptor(&self) -> &DeviceDescriptor {
        self.0.descriptor()
    }

    fn capabilities(&self) -> &TransportCapabilities {
        self.0.capabilities()
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        self.0.open_shared().await
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        self.0.close_shared();
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.0.is_open()
    }

    async fn send_packet(&self, frame: &[u8]) -> Result<(), TransportError> {
        self.0.send_packet(frame).await
    }

    async fn transceive(&self, frame: &[u8], timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        self.0.transceive(frame, timeout_ms).await
    }

    fn subscribe_notifications(&self) -> NotificationReceiver {
        self.0.subscribe_notifications()
    }
}
