use rs7_domain::{ConnectionMode, TransportError};
use rs7_protocol::{DecodedPacket, ProtocolCodec, ProtocolCommand, SimulatedProtocolCodec};

#[test]
fn simulated_battery_query_and_notifications_validate_checksum() {
    let codec = SimulatedProtocolCodec::default();

    let query = codec
        .encode_command(ConnectionMode::UsbWired, ProtocolCommand::QueryBattery)
        .expect("USB simulated battery query encodes");
    assert!(!query.raw_bytes.is_empty());

    let mut notif = codec.encode_simulated_battery_event(72, true);
    assert_eq!(
        codec.decode_packet(ConnectionMode::UsbWired, &notif),
        Ok(DecodedPacket::BatteryReport {
            percentage: 72,
            is_charging: true,
        })
    );

    notif[3] ^= 0x04;
    assert!(matches!(
        codec.decode_packet(ConnectionMode::UsbWired, &notif),
        Err(TransportError::InvalidChecksum { .. })
    ));
}
