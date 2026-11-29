use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use rs7_app::{DeviceManager, PacketInspector};
use rs7_domain::{
    BatteryReadStatus, ConnectionMode, DeviceDescriptor, SyncStatus, TransportCapabilities,
    TransportError,
};
use rs7_protocol::{ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::{SimulatedDeviceTransport, SimulationFault};
use rs7_transport::{
    DeviceConnectionState, DeviceManagerPort, DeviceTransport, NotificationReceiver,
    PacketInspectorSink,
};

struct SharedSim(Arc<SimulatedDeviceTransport>);

#[async_trait]
impl DeviceTransport for SharedSim {
    fn descriptor(&self) -> &DeviceDescriptor {
        self.0.descriptor()
    }

    fn capabilities(&self) -> &TransportCapabilities {
        self.0.capabilities()
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        Ok(())
    }

    async fn close(&mut self) -> Result<(), TransportError> {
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

#[tokio::test]
async fn device_manager_prioritizes_usb_supports_manual_switch_and_ble_readonly() {
    let inspector = Arc::new(PacketInspector::default());
    let manager = DeviceManager::new(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(inspector.clone()),
    );

    // Register in reverse priority order (BLE -> 2.4G -> USB)
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_ble_read_only()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_wireless_24g()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;

    let scanned = manager.scan_devices().await.expect("scan succeeds");
    assert_eq!(scanned.len(), 3);
    assert_eq!(scanned[0].mode, ConnectionMode::UsbWired);
    assert_eq!(scanned[1].mode, ConnectionMode::Wireless24Ghz);
    assert_eq!(scanned[2].mode, ConnectionMode::BluetoothLe);

    // Automatic connect selects USB within < 5 s (SC-001)
    let started = Instant::now();
    let snap = manager.connect(None).await.expect("auto connect succeeds");
    assert!(started.elapsed().as_secs() < 5);
    assert_eq!(
        snap.descriptor.as_ref().expect("descriptor").mode,
        ConnectionMode::UsbWired
    );
    assert_eq!(
        snap.connection_state,
        DeviceConnectionState::ConnectedControllable
    );
    assert_eq!(
        manager.battery_state().status,
        BatteryReadStatus::WaitingInitialReading
    );

    // Manual override to BLE ReadOnly (`ConnectedReadOnly`)
    let ble_snap = manager
        .connect(Some("sim://rs7-ble-0"))
        .await
        .expect("manual BLE switch succeeds");
    assert_eq!(
        ble_snap.connection_state,
        DeviceConnectionState::ConnectedReadOnly
    );
    assert_eq!(manager.sync_status(), SyncStatus::UnverifiedHardwareState);
    assert!(matches!(
        manager
            .dispatch_command(ProtocolCommand::RestoreFactoryDefaults)
            .await,
        Err(TransportError::UnimplementedProtocolFeature { .. })
    ));

    // Manual switch to 2.4G + dispatch updates inspector
    let dongle_snap = manager
        .connect(Some("sim://rs7-24g-0"))
        .await
        .expect("switch to 2.4G");
    assert_eq!(
        dongle_snap.connection_state,
        DeviceConnectionState::ConnectedControllable
    );
    manager
        .dispatch_command(ProtocolCommand::QueryBattery)
        .await
        .expect("query succeeds in simulator");
    assert_eq!(inspector.list_recent(10).len(), 2);
}

#[tokio::test]
async fn device_manager_handles_timeout_bad_checksum_and_disconnect_without_crashing() {
    let mut inner = SimulatedDeviceTransport::new_usb();
    inner.open().await.expect("open shared sim");
    let shared = Arc::new(inner);

    let inspector = Arc::new(PacketInspector::default());
    let manager = DeviceManager::new(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(inspector.clone()),
    );
    manager
        .register_transport(Box::new(SharedSim(Arc::clone(&shared))))
        .await;
    manager.connect(None).await.expect("connect succeeds");

    // 1. Timeout fault preserves recoverable state
    shared.set_fault(SimulationFault::Timeout);
    assert!(matches!(
        manager
            .dispatch_command(ProtocolCommand::QueryBattery)
            .await,
        Err(TransportError::Timeout { .. })
    ));

    // 2. Corrupted response checksum is rejected and logged
    shared.set_fault(SimulationFault::InvalidChecksumResponse);
    assert!(matches!(
        manager
            .dispatch_command(ProtocolCommand::QueryBattery)
            .await,
        Err(TransportError::InvalidChecksum { .. })
    ));
    assert!(!inspector.list_recent(10).is_empty());

    // 3. Abrupt disconnect transitions gracefully
    shared.set_fault(SimulationFault::Disconnected);
    assert_eq!(
        manager
            .dispatch_command(ProtocolCommand::QueryBattery)
            .await,
        Err(TransportError::NotConnected)
    );
    assert!(matches!(
        manager.current_snapshot().connection_state,
        DeviceConnectionState::ErrorPreservingConfig { .. }
    ));

    manager.disconnect().await.expect("disconnect succeeds");
    assert_eq!(
        manager.current_snapshot().connection_state,
        DeviceConnectionState::Disconnected
    );
}

#[tokio::test]
async fn device_manager_prioritizes_real_hardware_over_simulated_usb() {
    struct MockRealWireless(DeviceDescriptor, tokio::sync::broadcast::Sender<Vec<u8>>);

    #[async_trait]
    impl DeviceTransport for MockRealWireless {
        fn descriptor(&self) -> &DeviceDescriptor {
            &self.0
        }
        fn capabilities(&self) -> &TransportCapabilities {
            &self.0.capabilities
        }
        async fn open(&mut self) -> Result<(), TransportError> {
            Ok(())
        }
        async fn close(&mut self) -> Result<(), TransportError> {
            Ok(())
        }
        fn is_open(&self) -> bool {
            true
        }
        async fn send_packet(&self, _frame: &[u8]) -> Result<(), TransportError> {
            Ok(())
        }
        async fn transceive(
            &self,
            _frame: &[u8],
            _timeout_ms: u64,
        ) -> Result<Vec<u8>, TransportError> {
            Err(TransportError::Timeout {
                operation: "mock".to_string(),
            })
        }
        fn subscribe_notifications(&self) -> NotificationReceiver {
            self.1.subscribe()
        }
    }

    let manager = DeviceManager::new(Arc::new(SimulatedProtocolCodec::default()), None);
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;
    let (tx, _) = tokio::sync::broadcast::channel(8);
    let real_desc = DeviceDescriptor {
        device_id: "hid://rs7-24g/REAL_TEST".to_string(),
        mode: ConnectionMode::Wireless24Ghz,
        vendor_id: 0xA8A5,
        product_id: 0x2255,
        product_name: "USB Receiver (2.4 GHz)".to_string(),
        firmware_version: None,
        capabilities: TransportCapabilities::all_simulated(),
    };
    manager
        .register_transport(Box::new(MockRealWireless(real_desc, tx)))
        .await;

    let scanned = manager.scan_devices().await.expect("scan succeeds");
    assert_eq!(scanned[0].device_id, "hid://rs7-24g/REAL_TEST");

    let snap = manager
        .connect(None)
        .await
        .expect("auto connect selects real hardware");
    assert_eq!(
        snap.descriptor.expect("descriptor").device_id,
        "hid://rs7-24g/REAL_TEST"
    );
}
