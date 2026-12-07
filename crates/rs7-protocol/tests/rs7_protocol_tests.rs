use rs7_domain::{
    ButtonAction, ButtonSlot, ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel,
    TransportError,
};
use rs7_protocol::{
    decode_rs7_button_action, encode_rs7_button_action, hid_slot_to_physical_id,
    hz_to_rs7_rate_code, parse_rs7_button_snapshot, parse_rs7_config_snapshot,
    physical_id_to_hid_slot, rs7_rate_code_to_hz, ChecksumStrategy, DecodedPacket, ProtocolCodec,
    ProtocolCommand, Rs7ChecksumStrategy, Rs7ProtocolCodec, RS7_BUTTON_BLOCK_LEN,
    RS7_DEFAULT_BUTTON_BLOCK, RS7_DEVICE_MAGIC, RS7_HOST_MAGIC, RS7_INBOUND_REPORT_LEN,
    RS7_OUTBOUND_REPORT_LEN,
};

#[test]
fn rs7_checksum_validates_outbound_inbound_async_and_detects_bit_flip() {
    let codec = Rs7ProtocolCodec::default();
    let frame = codec
        .encode_command(ConnectionMode::Wireless24Ghz, ProtocolCommand::ReadConfig)
        .expect("0x0E encodes");
    assert_eq!(frame.raw_bytes.len(), RS7_OUTBOUND_REPORT_LEN);
    assert_eq!(frame.raw_bytes[0], 0x00);
    assert_eq!(frame.raw_bytes[1], RS7_HOST_MAGIC);
    assert_eq!(frame.origin, ExecutionOrigin::RealHardware);
    assert!(Rs7ChecksumStrategy.verify(&frame.raw_bytes).is_ok());

    let mut async_bat = vec![0_u8; RS7_INBOUND_REPORT_LEN];
    async_bat[0] = RS7_DEVICE_MAGIC;
    async_bat[1] = 0xFA;
    async_bat[2] = 0xA5;
    async_bat[4] = 0x38;
    async_bat[8] = 0xD0;
    async_bat[9] = 86;
    async_bat[3] = Rs7ChecksumStrategy::modular_sum_u8(&async_bat[4..]);

    assert!(codec.is_async_notification(&async_bat));
    assert_eq!(
        codec.decode_packet(ConnectionMode::Wireless24Ghz, &async_bat),
        Ok(DecodedPacket::BatteryReport {
            percentage: 86,
            is_charging: false,
        })
    );

    async_bat[9] ^= 0x01;
    assert!(matches!(
        codec.decode_packet(ConnectionMode::Wireless24Ghz, &async_bat),
        Err(TransportError::InvalidChecksum { .. })
    ));
}

#[test]
fn rs7_codec_handles_battery_dpi_polling_and_blocks_unverified_features() {
    let codec = Rs7ProtocolCodec::default();

    assert_eq!(hz_to_rs7_rate_code(125), Some(1));
    assert_eq!(hz_to_rs7_rate_code(1000), Some(4));
    assert_eq!(hz_to_rs7_rate_code(2000), None);
    assert_eq!(rs7_rate_code_to_hz(3), Some(500));

    let bat_query = codec
        .encode_command(ConnectionMode::Wireless24Ghz, ProtocolCommand::QueryBattery)
        .expect("0x30 encodes");
    let mut bat_rsp = vec![0_u8; RS7_INBOUND_REPORT_LEN];
    bat_rsp[0] = RS7_DEVICE_MAGIC;
    bat_rsp[1] = 0x30;
    bat_rsp[2] = 0xA5;
    bat_rsp[3] = bat_query.raw_bytes[4];
    bat_rsp[4] = 0x0A;
    bat_rsp[8] = 75;
    bat_rsp[9] = 1;
    assert_eq!(
        codec.decode_packet(ConnectionMode::Wireless24Ghz, &bat_rsp),
        Ok(DecodedPacket::BatteryReport {
            percentage: 75,
            is_charging: true,
        })
    );

    let dpi_frame = codec
        .encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::SetDpiStages {
                active_stage_index: 1,
                stages: vec![(800, 10, 20, 30), (1600, 40, 50, 60)],
            },
        )
        .expect("0x0F encodes");
    let parsed_cfg = parse_rs7_config_snapshot(&dpi_frame.raw_bytes[10..56]).expect("46B block");
    assert_eq!(parsed_cfg.active_stage_index, 1);
    assert_eq!(parsed_cfg.scroll_direction, 0);
    assert_eq!(parsed_cfg.sensor_flags, 0x10);
    assert_eq!(parsed_cfg.debounce_ms, 4);
    assert_eq!(parsed_cfg.sleep_minutes, 5);
    assert_eq!(
        parsed_cfg.stages,
        vec![(800, 10, 20, 30), (1600, 40, 50, 60)]
    );

    // High polling rates, sensor settings, macros, factory reset, USB & BLE stay Unimplemented
    assert_eq!(
        codec.encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::SetPollingRate {
                polling_rate_hz: 4000,
            },
        ),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::PollingRate
        })
    );
    assert_eq!(
        codec.encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::RestoreFactoryDefaults,
        ),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::FactoryReset
        })
    );
    assert_eq!(
        codec.support_for(ConnectionMode::UsbWired, FeatureId::DpiStages),
        SupportLevel::Unimplemented
    );
    assert_eq!(
        codec.encode_command(ConnectionMode::UsbWired, ProtocolCommand::QueryBattery),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::BatteryTelemetry
        })
    );
    assert_eq!(
        codec.encode_command(ConnectionMode::BluetoothLe, ProtocolCommand::ReadConfig),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::ReadDeviceConfig
        })
    );
}

#[test]
fn rs7_buttons_round_trip_and_reject_macro_ref() {
    assert_eq!(RS7_DEFAULT_BUTTON_BLOCK.len(), RS7_BUTTON_BLOCK_LEN);
    assert_eq!(hid_slot_to_physical_id(0), Some(1));
    assert_eq!(physical_id_to_hid_slot(8), Some(7));

    let default_map =
        parse_rs7_button_snapshot(&RS7_DEFAULT_BUTTON_BLOCK).expect("default 32B block valid");
    assert_eq!(default_map.slots[0].action, ButtonAction::PrimaryClick);
    assert_eq!(default_map.slots[5].action, ButtonAction::DpiCycle);
    assert_eq!(default_map.slots[6].action, ButtonAction::ScrollUp);
    assert_eq!(default_map.slots[7].action, ButtonAction::ScrollDown);
    assert_eq!(
        encode_rs7_button_action(&ButtonAction::ScrollUp),
        Ok([0x21, 0x38, 0x01, 0x00])
    );
    assert_eq!(
        encode_rs7_button_action(&ButtonAction::ScrollDown),
        Ok([0x21, 0x38, 0xFF, 0x00])
    );

    let combo = ButtonAction::KeyCombo(vec!["Ctrl".to_string(), "C".to_string()]);
    let encoded_combo = encode_rs7_button_action(&combo).expect("Ctrl+C encodes");
    assert_eq!(decode_rs7_button_action(&encoded_combo), Ok(combo));

    let media = ButtonAction::Media("PlayPause".to_string());
    let encoded_media = encode_rs7_button_action(&media).expect("Media encodes");
    assert_eq!(decode_rs7_button_action(&encoded_media), Ok(media));

    assert_eq!(
        encode_rs7_button_action(&ButtonAction::MacroRef {
            macro_id: "m1".to_string(),
        }),
        Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::ButtonMapping
        })
    );

    let codec = Rs7ProtocolCodec::default();
    let mut slots: Vec<ButtonSlot> = default_map.slots.to_vec();
    slots[5].action = ButtonAction::KeyCombo(vec!["Ctrl".to_string(), "C".to_string()]);
    let btn_frame = codec
        .encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::SetButtonProfile { slots },
        )
        .expect("0x09 encodes");
    let reparsed = parse_rs7_button_snapshot(&btn_frame.raw_bytes[9..41]).expect("32B block valid");
    assert_eq!(
        reparsed.slots[5].action,
        ButtonAction::KeyCombo(vec!["Ctrl".to_string(), "C".to_string()])
    );
}
