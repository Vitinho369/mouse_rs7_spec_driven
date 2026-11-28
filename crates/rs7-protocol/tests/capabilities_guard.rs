use rs7_domain::{ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel, TransportError};
use rs7_protocol::{
    ChecksumStrategy, DecodedPacket, ProtocolCapabilityMatrix, ProtocolCodec, ProtocolCommand,
    SimulatedProtocolCodec, XorSum16Checksum,
};

#[test]
fn unverified_hardware_matrix_blocks_all_commands_before_serialization() {
    let matrix = ProtocolCapabilityMatrix::hardware_unverified();

    for mode in [
        ConnectionMode::UsbWired,
        ConnectionMode::Wireless24Ghz,
        ConnectionMode::BluetoothLe,
    ] {
        assert_eq!(
            matrix.support_for(mode, FeatureId::DpiStages),
            SupportLevel::Unimplemented
        );
        assert_eq!(
            matrix.support_for(mode, FeatureId::BatteryTelemetry),
            SupportLevel::Unimplemented
        );
        assert_eq!(
            matrix.support_for(mode, FeatureId::FactoryReset),
            SupportLevel::Unimplemented
        );
    }
}

#[test]
fn simulated_codec_rejects_unimplemented_ble_writes_and_accepts_usb() {
    let codec = SimulatedProtocolCodec::default();

    let ble_res = codec.encode_command(
        ConnectionMode::BluetoothLe,
        ProtocolCommand::SetDpiStages {
            active_stage_index: 0,
            stages: vec![(800, 255, 0, 0)],
        },
    );
    assert_eq!(
        ble_res,
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::DpiStages
        })
    );

    let usb_frame = codec
        .encode_command(
            ConnectionMode::UsbWired,
            ProtocolCommand::SetDpiStages {
                active_stage_index: 0,
                stages: vec![(800, 255, 0, 0)],
            },
        )
        .expect("simulated USB DPI command should encode");

    assert_eq!(usb_frame.origin, ExecutionOrigin::Simulated);
    assert!(XorSum16Checksum.verify(&usb_frame.raw_bytes).is_ok());
}

#[test]
fn simulated_codec_detects_single_bit_checksum_corruption() {
    let codec = SimulatedProtocolCodec::default();
    let mut packet = codec.encode_simulated_battery_event(85, true);

    assert_eq!(
        codec.decode_packet(ConnectionMode::UsbWired, &packet),
        Ok(DecodedPacket::BatteryReport {
            percentage: 85,
            is_charging: true,
        })
    );

    packet[4] ^= 0x01;
    let err = codec
        .decode_packet(ConnectionMode::UsbWired, &packet)
        .expect_err("corrupted checksum must be rejected");
    assert!(matches!(err, TransportError::InvalidChecksum { .. }));
}
