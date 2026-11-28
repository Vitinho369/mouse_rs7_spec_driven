use rs7_domain::{ConnectionMode, FeatureId, TransportError};
use rs7_protocol::{ProtocolCodec, ProtocolCommand, SimulatedProtocolCodec};

#[test]
fn simulated_macro_commands_encode_and_block_unimplemented_ble() {
    let codec = SimulatedProtocolCodec::default();

    let save = ProtocolCommand::SaveMacro {
        slot_index: 0,
        events: vec![(1, 0x04, 10), (2, 0x04, 10)],
    };
    assert!(codec
        .encode_command(ConnectionMode::UsbWired, save.clone())
        .is_ok());
    assert_eq!(
        codec.encode_command(ConnectionMode::BluetoothLe, save),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::MacroStorage
        })
    );

    let exec = ProtocolCommand::ExecuteMacro { slot_index: 0 };
    assert!(codec
        .encode_command(ConnectionMode::Wireless24Ghz, exec.clone())
        .is_ok());
    assert_eq!(
        codec.encode_command(ConnectionMode::BluetoothLe, exec),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::MacroExecution
        })
    );
}
