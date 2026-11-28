use std::sync::Arc;

use rs7_app::DeviceManager;
use rs7_domain::{ExecutionOrigin, FeatureId, TransportError};
use rs7_protocol::{ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::SimulatedDeviceTransport;
use rs7_transport::DeviceManagerPort;

#[tokio::test]
async fn button_mapping_dispatches_in_simulator_and_blocks_in_ble_readonly() {
    let manager = DeviceManager::new(Arc::new(SimulatedProtocolCodec::default()), None);
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_ble_read_only()))
        .await;

    manager.connect(None).await.expect("USB connect");
    let outcome = manager
        .dispatch_command(ProtocolCommand::SetButtonMappings {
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
        })
        .await
        .expect("simulated buttons succeed");
    assert_eq!(outcome.execution_origin, ExecutionOrigin::Simulated);

    manager
        .connect(Some("sim://rs7-ble-0"))
        .await
        .expect("BLE connect");
    assert_eq!(
        manager
            .dispatch_command(ProtocolCommand::SetButtonMappings {
                slots: vec![(1, 1)],
            })
            .await,
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::ButtonMapping
        })
    );
}
