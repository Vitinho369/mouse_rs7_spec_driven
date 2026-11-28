use rs7_config::{
    CanonicalJsonCodec, LocalProfileRepository, ProfileCodec, ProfileFormat, ProfileRepository,
};
use rs7_domain::{
    ButtonAction, ButtonMapping, ButtonSlot, DeviceProfile, DpiConfiguration, DpiStage, LodLevel,
    MacroDefinition, MacroEvent, MacroEventKind, MacroRepeatMode, PerformanceSettings, PollingRate,
    ProfileOrigin, RgbColor,
};

fn sample_valid_profile() -> DeviceProfile {
    DeviceProfile {
        schema_version: "1.0".to_string(),
        profile_name: "FPS Baseline".to_string(),
        dpi: DpiConfiguration::new(
            vec![
                DpiStage {
                    index: 1,
                    dpi: 800,
                    color_rgb: RgbColor { r: 255, g: 0, b: 0 },
                    enabled: true,
                },
                DpiStage {
                    index: 2,
                    dpi: 1600,
                    color_rgb: RgbColor { r: 0, g: 255, b: 0 },
                    enabled: true,
                },
            ],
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
                action: ButtonAction::MacroRef {
                    macro_id: "m1".to_string(),
                },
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
        macros: vec![MacroDefinition {
            id: "m1".to_string(),
            name: "Quick Reload".to_string(),
            repeat_mode: MacroRepeatMode::Once,
            events: vec![
                MacroEvent {
                    kind: MacroEventKind::KeyDown("KeyR".to_string()),
                    delay_ms: 10,
                },
                MacroEvent {
                    kind: MacroEventKind::KeyUp("KeyR".to_string()),
                    delay_ms: 15,
                },
            ],
        }],
        source_origin: ProfileOrigin::LocalSaved,
    }
}

#[test]
fn canonical_json_codec_preserves_all_fields_and_rejects_corrupt_input() {
    let codec = CanonicalJsonCodec;
    assert_eq!(codec.format(), ProfileFormat::JsonCanonical);

    let profile = sample_valid_profile();
    let json = codec.serialize(&profile).expect("serialize JSON");
    let decoded = codec.deserialize(&json).expect("deserialize JSON");
    assert_eq!(decoded, profile);

    assert!(codec.deserialize("{not valid json").is_err());

    let broken_dpi = json.replace("\"dpi\": 800", "\"dpi\": 825");
    assert!(codec.deserialize(&broken_dpi).is_err());
}

#[test]
fn local_profile_repository_persists_atomically_and_handles_missing_file() {
    let dir = std::env::temp_dir().join(format!("rs7_repo_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("active_profile.json");

    let repo = LocalProfileRepository::new(&path);
    assert_eq!(repo.load_active().expect("missing file returns None"), None);

    let profile = sample_valid_profile();
    repo.save_active(&profile).expect("atomic save succeeds");
    let loaded = repo
        .load_active()
        .expect("load succeeds")
        .expect("profile exists");
    assert_eq!(loaded, profile);

    let _ = std::fs::remove_dir_all(&dir);
}
