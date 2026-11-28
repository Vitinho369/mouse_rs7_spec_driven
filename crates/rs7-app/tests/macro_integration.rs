use std::sync::Arc;

use rs7_app::{DeviceManager, MacroManager};
use rs7_config::MacroManagerPort;
use rs7_domain::{
    ExecutionOrigin, FeatureId, MacroDefinition, MacroEvent, MacroEventKind, MacroRepeatMode,
    TransportError,
};
use rs7_protocol::{ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::SimulatedDeviceTransport;
use rs7_transport::DeviceManagerPort;

#[tokio::test]
async fn macro_manager_and_simulated_dispatch_enforce_limits_and_capabilities() {
    let mut macro_mgr = MacroManager::new();
    macro_mgr
        .upsert_macro(MacroDefinition {
            id: "m1".to_string(),
            name: "Jump Macro".to_string(),
            repeat_mode: MacroRepeatMode::Once,
            events: vec![MacroEvent {
                kind: MacroEventKind::KeyDown("Space".to_string()),
                delay_ms: 20,
            }],
        })
        .expect("macro saved");
    assert_eq!(macro_mgr.list_macros().len(), 1);

    let manager = DeviceManager::new(Arc::new(SimulatedProtocolCodec::default()), None);
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_ble_read_only()))
        .await;

    manager.connect(None).await.expect("USB connect");
    let save_out = manager
        .dispatch_command(ProtocolCommand::SaveMacro {
            slot_index: 0,
            events: vec![(1, 0x2C, 20)],
        })
        .await
        .expect("save macro in simulator");
    assert_eq!(save_out.execution_origin, ExecutionOrigin::Simulated);

    let exec_out = manager
        .dispatch_command(ProtocolCommand::ExecuteMacro { slot_index: 0 })
        .await
        .expect("execute macro in simulator");
    assert!(exec_out.accepted);

    manager
        .connect(Some("sim://rs7-ble-0"))
        .await
        .expect("BLE connect");
    assert_eq!(
        manager
            .dispatch_command(ProtocolCommand::ExecuteMacro { slot_index: 0 })
            .await,
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::MacroExecution
        })
    );
}
