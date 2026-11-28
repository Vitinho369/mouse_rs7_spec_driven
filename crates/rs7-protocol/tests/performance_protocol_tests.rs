use rs7_domain::{ConnectionMode, FeatureId, TransportError};
use rs7_protocol::{ProtocolCodec, ProtocolCommand, SimulatedProtocolCodec};

#[test]
fn simulated_performance_commands_encode_and_reject_ble_unimplemented() {
    let codec = SimulatedProtocolCodec::default();

    let dpi_frame = codec
        .encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::SetDpiStages {
                active_stage_index: 1,
                stages: vec![(800, 255, 0, 0), (1600, 0, 255, 0)],
            },
        )
        .expect("2.4G simulated DPI command encodes");
    assert!(!dpi_frame.raw_bytes.is_empty());

    let perf_frame = codec
        .encode_command(
            ConnectionMode::UsbWired,
            ProtocolCommand::SetPerformance {
                polling_rate_hz: 4000,
                lod_code: 1,
                motion_sync: true,
                angle_snap: false,
                ripple_control: true,
                debounce_ms: 2,
            },
        )
        .expect("USB simulated performance command encodes");
    assert!(!perf_frame.raw_bytes.is_empty());

    assert_eq!(
        codec.encode_command(
            ConnectionMode::BluetoothLe,
            ProtocolCommand::SetPerformance {
                polling_rate_hz: 125,
                lod_code: 0,
                motion_sync: false,
                angle_snap: false,
                ripple_control: false,
                debounce_ms: 8,
            },
        ),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::SensorSettings
        })
    );
}
