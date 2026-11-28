use rs7_domain::{ConnectionMode, TransportError};
use rs7_protocol::{DecodedPacket, ProtocolCodec, ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::{SimulatedDeviceTransport, SimulationFault};
use rs7_transport::DeviceTransport;

#[tokio::test]
async fn simulator_handles_valid_transceive_and_notifications() {
    let mut sim = SimulatedDeviceTransport::new_usb();
    assert!(!sim.is_open());

    sim.open().await.expect("simulated open succeeds");
    assert!(sim.is_open());

    let mut rx = sim.subscribe_notifications();
    sim.inject_battery_noise_sequence(&[(100, false), (80, false), (100, false)]);

    let codec = SimulatedProtocolCodec::default();
    let frame = codec
        .encode_command(
            ConnectionMode::UsbWired,
            ProtocolCommand::SetDpiStages {
                active_stage_index: 0,
                stages: vec![(800, 0, 255, 0)],
            },
        )
        .expect("simulated encode succeeds");

    let rsp = sim
        .transceive(&frame.raw_bytes, 500)
        .await
        .expect("transceive succeeds");
    assert_eq!(
        codec.decode_packet(ConnectionMode::UsbWired, &rsp),
        Ok(DecodedPacket::CommandAck {
            command_label: "SimulatedAck".to_string(),
            accepted: true,
        })
    );
    assert_eq!(sim.recorded_frames().len(), 1);

    let first_notif = rx.recv().await.expect("battery notification received");
    assert_eq!(
        codec.decode_packet(ConnectionMode::UsbWired, &first_notif),
        Ok(DecodedPacket::BatteryReport {
            percentage: 100,
            is_charging: false,
        })
    );

    sim.close().await.expect("close succeeds");
    assert!(!sim.is_open());
}

#[tokio::test]
async fn simulator_injects_timeout_disconnected_and_invalid_checksum_safely() {
    let mut sim = SimulatedDeviceTransport::new_wireless_24g();
    sim.open().await.expect("open succeeds");

    let codec = SimulatedProtocolCodec::default();
    let frame = codec
        .encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::RestoreFactoryDefaults,
        )
        .expect("encode succeeds");

    sim.set_fault(SimulationFault::Timeout);
    assert!(matches!(
        sim.transceive(&frame.raw_bytes, 100).await,
        Err(TransportError::Timeout { .. })
    ));

    sim.set_fault(SimulationFault::InvalidChecksumResponse);
    let bad_rsp = sim
        .transceive(&frame.raw_bytes, 100)
        .await
        .expect("returns corrupted frame for codec detection");
    assert!(matches!(
        codec.decode_packet(ConnectionMode::Wireless24Ghz, &bad_rsp),
        Err(TransportError::InvalidChecksum { .. })
    ));

    sim.set_fault(SimulationFault::Disconnected);
    assert_eq!(
        sim.send_packet(&frame.raw_bytes).await,
        Err(TransportError::NotConnected)
    );
    assert!(!sim.is_open());
}

#[tokio::test]
async fn simulator_ble_read_only_rejects_writes() {
    let mut sim = SimulatedDeviceTransport::new_ble_read_only();
    sim.open().await.expect("BLE read-only opens");
    assert!(!sim.capabilities().has_write_control());

    let codec = SimulatedProtocolCodec::default();
    let frame = codec
        .encode_command(
            ConnectionMode::UsbWired,
            ProtocolCommand::RestoreFactoryDefaults,
        )
        .expect("USB encode succeeds");

    assert!(matches!(
        sim.send_packet(&frame.raw_bytes).await,
        Err(TransportError::UnsupportedInMode {
            mode: ConnectionMode::BluetoothLe,
            ..
        })
    ));
}
