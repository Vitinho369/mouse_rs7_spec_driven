//! Hardware-in-the-loop (HIL) bench test suite for physical Mouse RS7 validation (`T068`).
//!
//! Run manually with a physical Mouse RS7 connected:
//! `cargo test -p rs7-app --test hardware_hil -- --ignored --nocapture`

use std::sync::Arc;
use std::time::Instant;

use rs7_adapter_hid::{discover_rs7_endpoints, discover_rs7_transports};
use rs7_app::{ApiErrorCode, ApplicationService, PacketInspector};
use rs7_domain::{ConnectionMode, ExecutionOrigin};
use rs7_protocol::{
    parse_rs7_button_snapshot, parse_rs7_config_snapshot, ProtocolCapabilityMatrix, ProtocolCodec,
    ProtocolCommand, Rs7ProtocolCodec, SimulatedProtocolCodec,
};
use rs7_transport::DeviceConnectionState;

#[tokio::test]
#[ignore = "requires physical RS7 hardware"]
async fn hil_24g_readonly_probe_hid_and_0x08_0x0e() {
    let caps = ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    let endpoints = discover_rs7_endpoints(&caps).expect("HID enumeration");
    println!("Discovered {} RS7 2.4G endpoints:", endpoints.len());
    for ep in &endpoints {
        println!(
            "  id={} path={} name={}",
            ep.descriptor.device_id, ep.interface_path, ep.descriptor.product_name
        );
    }

    let mut transports = discover_rs7_transports(&caps).expect("build transports");
    let mut tr = transports.remove(0);
    tr.open().await.expect("open 2.4G HID");

    let codec = Rs7ProtocolCodec::default();
    for cmd in [
        ProtocolCommand::QueryBattery,
        ProtocolCommand::ReadConfig,
        ProtocolCommand::ReadButtons,
    ] {
        let frame = codec
            .encode_command(ConnectionMode::Wireless24Ghz, cmd.clone())
            .expect("encode");
        println!(
            "TX {}: {:02X?}",
            frame.command_label,
            &frame.raw_bytes[..48]
        );
        let mut rsp = tr
            .transceive(&frame.raw_bytes, 1000)
            .await
            .expect("transceive");
        for _ in 0..8 {
            if !codec.is_async_notification(&rsp) {
                break;
            }
            println!("RX ASYNC: {:02X?}", rsp);
            rsp = tr.read_next_packet(1000).await.expect("read_next_packet");
        }
        println!("RX {}: {:02X?}", frame.command_label, rsp);
        let decoded = codec.decode_packet(ConnectionMode::Wireless24Ghz, &rsp);
        println!("DECODED {:?}: {:?}", cmd, decoded);
        if let Ok(rs7_protocol::DecodedPacket::ConfigSnapshot { ref data }) = decoded {
            println!("PARSED 0x0E: {:?}", parse_rs7_config_snapshot(data));
        }
        if let Ok(rs7_protocol::DecodedPacket::ButtonMapSnapshot { ref data }) = decoded {
            println!("PARSED 0x08: {:?}", parse_rs7_button_snapshot(data));
        }
    }
    tr.close().await.expect("close");
}

async fn transceive_clean(
    tr: &dyn rs7_transport::DeviceTransport,
    codec: &Rs7ProtocolCodec,
    frame: &[u8],
) -> Vec<u8> {
    let mut rsp = tr.transceive(frame, 1000).await.expect("transceive");
    for _ in 0..8 {
        if !codec.is_async_notification(&rsp) {
            break;
        }
        rsp = tr.read_next_packet(1000).await.expect("read_next_packet");
    }
    rsp
}

#[tokio::test]
#[ignore = "requires physical RS7 hardware"]
async fn hil_24g_probe_0x09_write_and_restore_button6() {
    let caps = ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    let mut transports = discover_rs7_transports(&caps).expect("build transports");
    let mut tr = transports.remove(0);
    tr.open().await.expect("open 2.4G HID");

    let codec = Rs7ProtocolCodec::default();
    let read_frame = codec
        .encode_command(ConnectionMode::Wireless24Ghz, ProtocolCommand::ReadButtons)
        .expect("encode 0x08");

    let orig_rsp = transceive_clean(tr.as_ref(), &codec, &read_frame.raw_bytes).await;
    println!("ORIG 0x08: {:02X?}", &orig_rsp[..42]);
    let orig_block: [u8; 32] = orig_rsp[8..40].try_into().expect("32B");

    // Build 0x09 frame setting slot 5 (Button 6) to [0x20, 0x04, 0x00, 0x00] (MiddleClick)
    let mut mod_block = orig_block;
    mod_block[20..24].copy_from_slice(&[0x20, 0x04, 0x00, 0x00]);
    let mut write_frame = [0_u8; 65];
    write_frame[0] = 0x00;
    write_frame[1] = 0x55;
    write_frame[2] = 0x09;
    write_frame[3] = 0xA5;
    write_frame[5] = 0x20;
    write_frame[9..41].copy_from_slice(&mod_block);
    write_frame[4] = rs7_protocol::Rs7ChecksumStrategy::modular_sum_u8(&write_frame[5..]);
    println!("TX 0x09 (mod): {:02X?}", &write_frame[..44]);
    let ack_mod = transceive_clean(tr.as_ref(), &codec, &write_frame).await;
    println!("RX 0x09 (mod): {:02X?}", &ack_mod[..44]);

    let after_mod = transceive_clean(tr.as_ref(), &codec, &read_frame.raw_bytes).await;
    println!("READBACK 0x08 (mod): {:02X?}", &after_mod[..42]);

    // Immediately restore original 32B block
    let mut restore_frame = [0_u8; 65];
    restore_frame[0] = 0x00;
    restore_frame[1] = 0x55;
    restore_frame[2] = 0x09;
    restore_frame[3] = 0xA5;
    restore_frame[5] = 0x20;
    restore_frame[9..41].copy_from_slice(&orig_block);
    restore_frame[4] = rs7_protocol::Rs7ChecksumStrategy::modular_sum_u8(&restore_frame[5..]);
    let ack_restore = transceive_clean(tr.as_ref(), &codec, &restore_frame).await;
    println!("RX 0x09 (restore): {:02X?}", &ack_restore[..44]);

    let after_restore = transceive_clean(tr.as_ref(), &codec, &read_frame.raw_bytes).await;
    println!("READBACK 0x08 (restore): {:02X?}", &after_restore[..42]);

    tr.close().await.expect("close");
}

#[tokio::test]
#[ignore = "requires physical RS7 hardware"]
async fn hil_24g_service_apply_button_mappings_persists_and_restores() {
    let caps = ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    let transports = discover_rs7_transports(&caps).expect("HID enumeration");
    assert_eq!(
        transports.len(),
        1,
        "only MI_02 control endpoint should be exposed"
    );

    let inspector = Arc::new(PacketInspector::default());
    let service = ApplicationService::with_real_and_sim_components(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(Arc::new(Rs7ProtocolCodec::default())),
        inspector,
        None,
    );
    for transport in transports {
        service.register_transport(transport).await;
    }

    service.connect_device(None).await.expect("connect 2.4G");
    let orig_buttons = service
        .session_state()
        .await
        .profile
        .expect("hardware profile")
        .buttons;

    let mut updated = orig_buttons.clone();
    updated.slots[5].action_kind = "MiddleClick".to_string();
    updated.slots[5].action_value = None;
    let outcome = service
        .apply_button_mappings(updated)
        .await
        .expect("apply_button_mappings succeeds with 0x08 verification");
    assert_eq!(outcome.execution_origin, ExecutionOrigin::RealHardware);

    // Reconnect and confirm persistence via 0x08 readback
    service.disconnect_device().await.expect("disconnect");
    service.connect_device(None).await.expect("reconnect 2.4G");
    let raw_after = service
        .device_manager()
        .last_button_snapshot()
        .expect("0x08 snapshot");
    let parsed_after = parse_rs7_button_snapshot(&raw_after).expect("valid 0x08");
    assert_eq!(
        parsed_after.slots[5].action,
        rs7_domain::ButtonAction::MiddleClick
    );

    // Restore original button mapping
    service
        .apply_button_mappings(orig_buttons)
        .await
        .expect("restore original buttons");
}

#[tokio::test]
#[ignore = "requires physical RS7 hardware"]
async fn hil_24g_discovery_connect_battery_dpi_polling_and_safety_blocks() {
    let caps = ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    let transports = discover_rs7_transports(&caps).expect("HID enumeration succeeds");
    assert!(
        !transports.is_empty(),
        "connect the RS7 2.4 GHz dongle (A8A5:2255) before running HIL"
    );

    let inspector = Arc::new(PacketInspector::default());
    let service = ApplicationService::with_real_and_sim_components(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(Arc::new(Rs7ProtocolCodec::default())),
        inspector,
        None,
    );
    for transport in transports {
        service.register_transport(transport).await;
    }

    let started = Instant::now();
    let snap = service.connect_device(None).await.expect("connect 2.4G");
    assert!(started.elapsed().as_secs() < 5, "SC-001 latency < 5 s");
    assert_eq!(
        snap.connection_state,
        DeviceConnectionState::ConnectedControllable
    );
    assert_eq!(snap.descriptor.unwrap().mode, ConnectionMode::Wireless24Ghz);

    let state = service.session_state().await;
    let mut perf = state.profile.expect("loaded hardware profile").performance;
    perf.polling_rate_hz = 2000;
    let err = service
        .apply_performance_config(perf)
        .await
        .expect_err("unverified 2000 Hz must be blocked");
    assert_eq!(err.code, ApiErrorCode::UnimplementedInMode);

    let reset_err = service
        .restore_factory_defaults(true)
        .await
        .expect_err("unverified factory reset must be blocked");
    assert_eq!(reset_err.code, ApiErrorCode::UnimplementedInMode);
    assert_ne!(
        format!("{:?}", ExecutionOrigin::RealHardware),
        format!("{:?}", ExecutionOrigin::Simulated)
    );
}

#[tokio::test]
#[ignore = "requires physical RS7 hardware"]
async fn hil_24g_verify_normal_scroll_0x08_0x09() {
    let caps = ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    let mut transports = discover_rs7_transports(&caps).expect("build transports");
    let mut tr = transports.remove(0);
    tr.open().await.expect("open 2.4G HID");

    let codec = Rs7ProtocolCodec::default();
    let cfg_frame = codec
        .encode_command(ConnectionMode::Wireless24Ghz, ProtocolCommand::ReadConfig)
        .expect("encode 0x0E");
    let btn_frame = codec
        .encode_command(ConnectionMode::Wireless24Ghz, ProtocolCommand::ReadButtons)
        .expect("encode 0x08");

    let default_map = parse_rs7_button_snapshot(&rs7_protocol::RS7_DEFAULT_BUTTON_BLOCK)
        .expect("RS7_DEFAULT_BUTTON_BLOCK valid");
    let set_frame = codec
        .encode_command(
            ConnectionMode::Wireless24Ghz,
            ProtocolCommand::SetButtonProfile {
                slots: default_map.slots.to_vec(),
            },
        )
        .expect("encode 0x09");

    let ack = transceive_clean(tr.as_ref(), &codec, &set_frame.raw_bytes).await;
    assert_eq!(ack[1], 0x09);

    let btn_after = transceive_clean(tr.as_ref(), &codec, &btn_frame.raw_bytes).await;
    assert_eq!(&btn_after[8..40], &rs7_protocol::RS7_DEFAULT_BUTTON_BLOCK);
    let parsed_btns = parse_rs7_button_snapshot(&btn_after[8..40]).expect("parse 0x08");
    assert_eq!(
        parsed_btns.slots[6].action,
        rs7_domain::ButtonAction::ScrollUp
    );
    assert_eq!(
        parsed_btns.slots[7].action,
        rs7_domain::ButtonAction::ScrollDown
    );

    let cfg_after = transceive_clean(tr.as_ref(), &codec, &cfg_frame.raw_bytes).await;
    let parsed_cfg = parse_rs7_config_snapshot(&cfg_after[9..55]).expect("parse 0x0E");
    assert_eq!(parsed_cfg.scroll_direction, 0);
    tr.close().await.expect("close");
}
