use rs7_domain::{ConnectionMode, FeatureId, TransportError};
use rs7_protocol::{ProtocolCodec, ProtocolCommand, SimulatedProtocolCodec};

#[test]
fn simulated_button_mapping_encodes_and_blocks_ble_unimplemented() {
    let codec = SimulatedProtocolCodec::default();
    let cmd = ProtocolCommand::SetButtonMappings {
        slots: vec![
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 0),
            (8, 0),
        ],
    };

    let usb_frame = codec
        .encode_command(ConnectionMode::UsbWired, cmd.clone())
        .expect("USB simulated button mapping encodes");
    assert!(!usb_frame.raw_bytes.is_empty());

    assert_eq!(
        codec.encode_command(ConnectionMode::BluetoothLe, cmd),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::ButtonMapping
        })
    );
}
