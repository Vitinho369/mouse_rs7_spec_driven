use std::sync::Arc;

use rs7_app::DeviceManager;
use rs7_config::{CanonicalJsonCodec, LocalProfileRepository, ProfileCodec, ProfileRepository};
use rs7_domain::{
    ButtonAction, ButtonMapping, ButtonSlot, DeviceProfile, DpiConfiguration, DpiStage,
    ExecutionOrigin, FeatureId, LodLevel, PerformanceSettings, PollingRate, ProfileOrigin,
    RgbColor, SyncStatus, TransportError,
};
use rs7_protocol::{ProtocolCommand, SimulatedProtocolCodec};
use rs7_simulator::SimulatedDeviceTransport;
use rs7_transport::DeviceManagerPort;

fn sample_profile() -> DeviceProfile {
    DeviceProfile {
        schema_version: "1.0".to_string(),
        profile_name: "Saved Local".to_string(),
        dpi: DpiConfiguration::new(
            vec![DpiStage {
                index: 1,
                dpi: 800,
                color_rgb: RgbColor {
                    r: 0,
                    g: 120,
                    b: 255,
                },
                enabled: true,
            }],
            0,
        )
        .expect("valid DPI"),
        performance: PerformanceSettings {
            polling_rate_hz: PollingRate::Hz1000,
            lod: LodLevel::Low,
            motion_sync: true,
            angle_snap: false,
            ripple_control: false,
            debounce_ms: 4,
        },
        buttons: ButtonMapping::new([
            ButtonSlot {
                physical_id: 1,
                action: ButtonAction::PrimaryClick,
            },
            ButtonSlot {
                physical_id: 2,
                action: ButtonAction::SecondaryClick,
            },
            ButtonSlot {
                physical_id: 3,
                action: ButtonAction::MiddleClick,
            },
            ButtonSlot {
                physical_id: 4,
                action: ButtonAction::Forward,
            },
            ButtonSlot {
                physical_id: 5,
                action: ButtonAction::Back,
            },
            ButtonSlot {
                physical_id: 6,
                action: ButtonAction::DpiCycle,
            },
            ButtonSlot {
                physical_id: 7,
                action: ButtonAction::Disabled,
            },
            ButtonSlot {
                physical_id: 8,
                action: ButtonAction::Disabled,
            },
        ])
        .expect("valid buttons"),
        macros: Vec::new(),
        source_origin: ProfileOrigin::LocalSaved,
    }
}

#[tokio::test]
async fn profile_json_sync_and_factory_reset_respect_non_destructive_rules() {
    let dir = std::env::temp_dir().join(format!("rs7_app_profile_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let repo = LocalProfileRepository::new(dir.join("active.json"));

    let profile = sample_profile();
    repo.save_active(&profile).expect("save active profile");

    let codec = CanonicalJsonCodec;
    let exported = codec.serialize(&profile).expect("export JSON");
    assert!(codec.deserialize("{invalid").is_err());

    // Stored profile on disk remains intact after failed import
    let reloaded = repo.load_active().expect("load").expect("present");
    assert_eq!(reloaded, profile);
    assert_eq!(
        codec.deserialize(&exported).expect("re-import valid"),
        profile
    );

    let manager = DeviceManager::new(Arc::new(SimulatedProtocolCodec::default()), None);
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;
    manager
        .register_transport(Box::new(SimulatedDeviceTransport::new_ble_read_only()))
        .await;

    // On connect, SyncStatus starts Diverged (never silently overwrites local or hardware)
    manager.connect(None).await.expect("USB connect");
    assert_eq!(manager.sync_status(), SyncStatus::Diverged);
    manager.reconcile_keep_local();
    assert_eq!(manager.sync_status(), SyncStatus::InSync);

    // SC-010 simulated factory reset succeeds when supported, blocked when Unimplemented
    let reset_outcome = manager
        .dispatch_command(ProtocolCommand::RestoreFactoryDefaults)
        .await
        .expect("simulated factory reset succeeds");
    assert_eq!(reset_outcome.execution_origin, ExecutionOrigin::Simulated);

    manager
        .connect(Some("sim://rs7-ble-0"))
        .await
        .expect("BLE connect");
    assert_eq!(manager.sync_status(), SyncStatus::UnverifiedHardwareState);
    assert_eq!(
        manager
            .dispatch_command(ProtocolCommand::RestoreFactoryDefaults)
            .await,
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::FactoryReset
        })
    );

    let _ = std::fs::remove_dir_all(&dir);
}
