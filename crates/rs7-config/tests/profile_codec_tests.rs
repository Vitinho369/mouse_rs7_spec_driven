use rs7_config::{CanonicalJsonCodec, LegacyXmlCodec, ProfileCodec, ProfileFormat};
use rs7_domain::{
    ButtonAction, ButtonMapping, ButtonSlot, DeviceProfile, DpiConfiguration, DpiStage, LodLevel,
    MacroDefinition, MacroEvent, MacroEventKind, MacroRepeatMode, PerformanceSettings, PollingRate,
    ProfileOrigin, RgbColor, MAX_MACROS,
};

fn build_full_profile() -> DeviceProfile {
    let stages = (1..=6)
        .map(|idx| DpiStage {
            index: idx,
            dpi: u16::from(idx) * 800,
            color_rgb: RgbColor {
                r: idx * 30,
                g: 100,
                b: 255 - idx * 20,
            },
            enabled: true,
        })
        .collect();

    let macros = (1..=MAX_MACROS)
        .map(|i| MacroDefinition {
            id: format!("m{i}"),
            name: format!("Macro {i}"),
            repeat_mode: MacroRepeatMode::Count(2),
            events: vec![
                MacroEvent {
                    kind: MacroEventKind::KeyDown("KeyE".to_string()),
                    delay_ms: 15,
                },
                MacroEvent {
                    kind: MacroEventKind::KeyUp("KeyE".to_string()),
                    delay_ms: 20,
                },
            ],
        })
        .collect();

    DeviceProfile {
        schema_version: "1.0".to_string(),
        profile_name: "Full 32-Macro Profile".to_string(),
        dpi: DpiConfiguration::new(stages, 2).expect("valid 6 stages"),
        performance: PerformanceSettings {
            polling_rate_hz: PollingRate::Hz1000,
            lod: LodLevel::Medium,
            motion_sync: true,
            angle_snap: false,
            ripple_control: true,
            debounce_ms: 8,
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
                action: ButtonAction::KeyCombo(vec!["Ctrl".to_string(), "C".to_string()]),
            },
            ButtonSlot {
                physical_id: 8,
                action: ButtonAction::MacroRef {
                    macro_id: "m1".to_string(),
                },
            },
        ])
        .expect("valid buttons"),
        macros,
        source_origin: ProfileOrigin::LocalSaved,
    }
}

#[test]
fn json_round_trip_preserves_full_profile_and_rejects_domain_violations() {
    let codec = CanonicalJsonCodec;
    let profile = build_full_profile();
    let json = codec
        .serialize(&profile)
        .expect("serialize 32-macro profile");
    let decoded = codec.deserialize(&json).expect("round-trip succeeds");
    assert_eq!(decoded, profile);

    // Non-multiple-of-50 DPI rejected
    let bad_dpi = json.replace("\"dpi\": 800", "\"dpi\": 825");
    assert!(codec.deserialize(&bad_dpi).is_err());

    // Debounce > 20 ms rejected
    let bad_debounce = json.replace("\"debounce_ms\": 8", "\"debounce_ms\": 25");
    assert!(codec.deserialize(&bad_debounce).is_err());

    // PrimaryButtonProtected enforced on import
    let no_primary = json.replace("\"PrimaryClick\"", "\"SecondaryClick\"");
    assert!(codec.deserialize(&no_primary).is_err());

    // Orphan MacroRef rejected on import
    let orphan_macro = json.replace("\"macro_id\": \"m1\"", "\"macro_id\": \"missing-macro\"");
    assert!(codec.deserialize(&orphan_macro).is_err());

    // >32 macros rejected on import
    let mut too_many = profile;
    too_many.macros.push(MacroDefinition {
        id: "m33".to_string(),
        name: "Macro 33".to_string(),
        repeat_mode: MacroRepeatMode::Once,
        events: vec![MacroEvent {
            kind: MacroEventKind::KeyDown("Space".to_string()),
            delay_ms: 10,
        }],
    });
    assert!(codec.serialize(&too_many).is_err());
}

#[test]
fn legacy_xml_codec_validates_syntax_and_reports_unverified_schema() {
    let xml = LegacyXmlCodec;
    assert_eq!(xml.format(), ProfileFormat::XmlLegacy);

    let malformed = xml.deserialize("<Profile><Unclosed></Profile>");
    assert!(malformed.is_err());

    let well_formed = xml.deserialize("<Profile name=\"rs7\" />");
    assert!(well_formed.is_err());
}
