use std::sync::Arc;

use rs7_app::{DeviceManager, PacketInspector};
use rs7_domain::{ExecutionOrigin, FeatureId, TransportError};
use rs7_protocol::{ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::SimulatedDeviceTransport;
use rs7_transport::{DeviceManagerPort, PacketInspectorSink};

#[tokio::test]
async fn performance_commands_apply_in_simulator_and_block_in_ble_readonly() {
    let inspector = Arc::new(PacketInspector::default());
    let manager = DeviceManager::new(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(inspector.clone()),
    );

    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_ble_read_only()))
        .await;

    manager.connect(None).await.expect("USB connect");
    let dpi_outcome = manager
        .dispatch_command(ProtocolCommand::SetDpiStages {
            active_stage_index: 0,
            stages: vec![(800, 255, 0, 0), (1600, 0, 255, 0)],
        })
        .await
        .expect("simulated DPI succeeds");
    assert!(dpi_outcome.accepted);
    assert_eq!(dpi_outcome.execution_origin, ExecutionOrigin::Simulated);

    let perf_outcome = manager
        .dispatch_command(ProtocolCommand::SetPerformance {
            polling_rate_hz: 1000,
            lod_code: 1,
            motion_sync: true,
            angle_snap: false,
            ripple_control: false,
            debounce_ms: 4,
        })
        .await
        .expect("simulated performance succeeds");
    assert!(perf_outcome.accepted);
    assert_eq!(inspector.list_recent(10).len(), 4);

    // Switching to BLE ReadOnly rejects write before touching transport
    manager
        .connect(Some("sim://rs7-ble-0"))
        .await
        .expect("BLE connect");
    assert_eq!(
        manager
            .dispatch_command(ProtocolCommand::SetDpiStages {
                active_stage_index: 0,
                stages: vec![(800, 255, 0, 0)],
            })
            .await,
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::DpiStages
        })
    );
}
