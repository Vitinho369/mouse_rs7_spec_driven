use std::sync::{Arc, Mutex as StdMutex};

use async_trait::async_trait;
use rs7_app::{
    ApiErrorCode, ApplicationService, BatteryReadStatusDto, ButtonMappingDto, ButtonSlotDto,
    DeviceManager, DpiConfigurationDto, DpiStageDto, MacroDefinitionDto, MacroEventDto,
    PacketInspector, PerformanceSettingsDto, SyncStatusDto,
};
use rs7_domain::{
    ConnectionMode, DeviceDescriptor, ExecutionOrigin, FeatureId, TransportCapabilities,
    TransportError,
};
use rs7_protocol::{
    parse_rs7_button_snapshot, ProtocolCapabilityMatrix, ProtocolCommand, Rs7ChecksumStrategy,
    Rs7ProtocolCodec, SimulatedProtocolCodec, RS7_DEFAULT_BUTTON_BLOCK,
};
use rs7_simulator::SimulatedDeviceTransport;
use rs7_transport::{
    DeviceManagerPort, DeviceTransport, NotificationReceiver, PacketInspectorSink,
};
use tokio::sync::broadcast;

struct MockReal24gTransport {
    descriptor: DeviceDescriptor,
    opened: bool,
    tx: broadcast::Sender<Vec<u8>>,
    config_block: StdMutex<Vec<u8>>,
    button_block: StdMutex<Vec<u8>>,
    outbound_log: StdMutex<Vec<Vec<u8>>>,
    pending_extra: StdMutex<Vec<Vec<u8>>>,
    inject_async_on_write: bool,
}

impl MockReal24gTransport {
    fn new() -> Self {
        Self::with_async_injection(false)
    }

    fn with_async_injection(inject_async_on_write: bool) -> Self {
        let (tx, _) = broadcast::channel(16);
        let initial_46: Vec<u8> = vec![
            0x00, 0x04, 0x06, 0x03, // light_mode=0, rate=4(1000Hz), count=6, active=3(idx 2)
            0x90, 0x01, 0xB0, 0x04, 0xC0, 0x12, 0x80, 0x25, 0x50, 0x46, 0xC0,
            0x5D, // 400..24000
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, // RGB 1..6
            0x00, 0x00, 0x00, 0x00, 0x00, // reserved (bytes 34..39)
            0x00, 0x00, 0x10, 0x04, 0x05, 0x00,
            0x00, // scroll_dir=0, lod=0, sensor=0x10, debounce=4, sleep=5, reserved=0,0
        ];
        Self {
            descriptor: DeviceDescriptor {
                device_id: "hid://rs7-24g/MOCK_DONGLE".to_string(),
                mode: ConnectionMode::Wireless24Ghz,
                vendor_id: 0xA8A5,
                product_id: 0x2255,
                product_name: "USB Receiver (Mock 2.4G)".to_string(),
                firmware_version: None,
                capabilities: ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g,
            },
            opened: false,
            tx,
            config_block: StdMutex::new(initial_46),
            button_block: StdMutex::new(RS7_DEFAULT_BUTTON_BLOCK.to_vec()),
            outbound_log: StdMutex::new(Vec::new()),
            pending_extra: StdMutex::new(Vec::new()),
            inject_async_on_write,
        }
    }
}

#[async_trait]
impl DeviceTransport for MockReal24gTransport {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn capabilities(&self) -> &TransportCapabilities {
        &self.descriptor.capabilities
    }

    async fn open(&mut self) -> Result<(), TransportError> {
        self.opened = true;
        Ok(())
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        self.opened = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.opened
    }

    async fn send_packet(&self, _frame: &[u8]) -> Result<(), TransportError> {
        Ok(())
    }

    async fn transceive(&self, frame: &[u8], _timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        if !self.opened {
            return Err(TransportError::NotConnected);
        }
        self.outbound_log.lock().unwrap().push(frame.to_vec());
        // Outbound frame is 65 bytes (`[0x00, 0x55, cmd, 0xA5, cksum, ...]`)
        let cmd = frame[2];
        let mut rsp = vec![0u8; 64];
        rsp[0] = 0xAA;
        rsp[1] = cmd;
        rsp[2] = 0xA5;
        match cmd {
            0x30 => {
                // Dongle echoes cmd checksum in byte[3], sets len=0x0A in byte[4], returns battery in byte[8]
                rsp[3] = frame[4];
                rsp[4] = 0x0A;
                rsp[8] = 90;
                rsp[9] = 0;
            }
            0x08 => {
                let block = self.button_block.lock().unwrap();
                rsp[4] = 0x20;
                rsp[8..40].copy_from_slice(&block);
                rsp[3] = Rs7ChecksumStrategy::modular_sum_u8(&rsp[4..]);
            }
            0x09 => {
                let mut block = self.button_block.lock().unwrap();
                block.copy_from_slice(&frame[9..41]);
                rsp[2] = 0xA5;
                rsp[4] = 0x20;
                rsp[8..40].copy_from_slice(&block);
                rsp[3] = Rs7ChecksumStrategy::modular_sum_u8(&rsp[4..]);
            }
            0x0E => {
                let block = self.config_block.lock().unwrap();
                rsp[4] = 0x2E;
                rsp[9..55].copy_from_slice(&block);
                rsp[3] = Rs7ChecksumStrategy::modular_sum_u8(&rsp[4..]);
            }
            0x0F => {
                // Outbound batch write stores 46-byte block at frame[10..56] (`0x00` lead at 0)
                let mut block = self.config_block.lock().unwrap();
                block.copy_from_slice(&frame[10..56]);
                rsp[2] = 0xAE;
                rsp[4] = 0x2E;
                rsp[9..55].copy_from_slice(&block);
                rsp[3] = Rs7ChecksumStrategy::modular_sum_u8(&rsp[4..]);
                if self.inject_async_on_write {
                    self.pending_extra.lock().unwrap().push(rsp);
                    let mut notify = vec![0u8; 64];
                    notify[0] = 0xAA;
                    notify[1] = 0xFA;
                    notify[2] = 0xA5;
                    notify[3] = 0x5E;
                    notify[4] = 0x38;
                    notify[8] = 0xD0;
                    notify[9] = 86;
                    return Ok(notify);
                }
            }
            0x23 => {
                let rate_code = frame[11];
                let mut block = self.config_block.lock().unwrap();
                block[1] = rate_code;
                rsp[2] = 0xAE;
                rsp[4] = 0x03;
                rsp[10] = rate_code;
                rsp[3] = Rs7ChecksumStrategy::modular_sum_u8(&rsp[4..]);
            }
            _ => {
                rsp[3] = frame[4];
            }
        }
        Ok(rsp)
    }

    async fn read_next_packet(&self, _timeout_ms: u64) -> Result<Vec<u8>, TransportError> {
        self.pending_extra
            .lock()
            .unwrap()
            .pop()
            .ok_or_else(|| TransportError::Timeout {
                operation: "read_next_packet".to_string(),
            })
    }

    fn subscribe_notifications(&self) -> NotificationReceiver {
        self.tx.subscribe()
    }
}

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

#[tokio::test]
async fn dual_codec_routes_real_24g_config_battery_dpi_polling_rate_and_blocks_unverified() {
    let inspector = Arc::new(PacketInspector::default());
    let service = ApplicationService::with_real_and_sim_components(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(Arc::new(Rs7ProtocolCodec::default())),
        Arc::clone(&inspector),
        None,
    );

    service
        .register_transport(Box::new(MockReal24gTransport::new()))
        .await;
    service
        .register_transport(Box::new(SimulatedDeviceTransport::new_usb()))
        .await;

    // Connect explicitly to the non-simulated 2.4 GHz transport
    let snap = service
        .connect_device(Some("hid://rs7-24g/MOCK_DONGLE"))
        .await
        .expect("connect mock real 2.4G");
    assert_eq!(snap.descriptor.unwrap().mode, ConnectionMode::Wireless24Ghz);

    let session = service.session_state().await;
    assert_eq!(session.sync_status, SyncStatusDto::InSync);
    assert_eq!(session.battery.status, BatteryReadStatusDto::Valid);
    assert_eq!(session.battery.percentage, Some(90));

    let profile = session.profile.expect("loaded hardware profile");
    assert_eq!(profile.dpi.stages.len(), 6);
    assert_eq!(profile.dpi.stages[0].dpi, 400);
    assert_eq!(profile.dpi.stages[1].dpi, 1200);
    assert_eq!(profile.dpi.active_stage_index, 2);
    assert_eq!(profile.performance.polling_rate_hz, 1000);

    // Apply updated DPI + PollingRate 500 Hz via RealHardware path
    let dpi_res = service
        .apply_dpi_config(DpiConfigurationDto {
            stages: vec![
                DpiStageDto {
                    index: 1,
                    dpi: 800,
                    color_hex: "#000000".to_string(),
                    enabled: true,
                },
                DpiStageDto {
                    index: 2,
                    dpi: 1650,
                    color_hex: "#000000".to_string(),
                    enabled: true,
                },
            ],
            active_stage_index: 1,
        })
        .await
        .expect("apply DPI on real 2.4G codec");
    assert_eq!(dpi_res.execution_origin, ExecutionOrigin::RealHardware);

    let mut perf_dto = PerformanceSettingsDto {
        polling_rate_hz: 500,
        lod: "Low".to_string(),
        motion_sync: false,
        angle_snap: false,
        ripple_control: false,
        debounce_ms: 4,
    };
    let rate_res = service
        .apply_performance_config(perf_dto.clone())
        .await
        .expect("apply 500 Hz polling rate on real 2.4G codec");
    assert_eq!(rate_res.execution_origin, ExecutionOrigin::RealHardware);

    // 2000 Hz is unverified on 2.4 GHz and must fail safely
    perf_dto.polling_rate_hz = 2000;
    let err = service
        .apply_performance_config(perf_dto)
        .await
        .expect_err("2000 Hz must be rejected on real 2.4G");
    assert_eq!(err.code, ApiErrorCode::UnimplementedInMode);

    // Buttons should also be loaded from 0x08 and writable via 0x09 on real 2.4G
    assert_eq!(profile.buttons.slots[5].action_kind, "DpiCycle");
    assert_eq!(profile.buttons.slots[6].action_kind, "ScrollUp");
    assert_eq!(profile.buttons.slots[7].action_kind, "ScrollDown");

    let mut updated_buttons = profile.buttons.clone();
    updated_buttons.slots[5].action_kind = "KeyCombo".to_string();
    updated_buttons.slots[5].action_value = Some("Ctrl+C".to_string());
    let btn_res = service
        .apply_button_mappings(updated_buttons.clone())
        .await
        .expect("apply KeyCombo button mapping on real 2.4G");
    assert_eq!(btn_res.execution_origin, ExecutionOrigin::RealHardware);

    service
        .device_manager()
        .dispatch_command(ProtocolCommand::ReadButtons)
        .await
        .expect("re-read 0x08 buttons");
    let raw_btns = service
        .device_manager()
        .last_button_snapshot()
        .expect("button snapshot available");
    let parsed_btns = parse_rs7_button_snapshot(&raw_btns).expect("valid button map");
    assert_eq!(
        parsed_btns.slots[5].action,
        rs7_domain::ButtonAction::KeyCombo(vec!["Ctrl".to_string(), "C".to_string()])
    );

    // MacroRef button remains unimplemented on real hardware even for a valid local macro
    service
        .save_macro(MacroDefinitionDto {
            id: "macro-1".to_string(),
            name: "Local Macro".to_string(),
            repeat_mode: "Once".to_string(),
            events: vec![MacroEventDto {
                kind: "KeyDown".to_string(),
                code: "KeyE".to_string(),
                delay_ms: 10,
            }],
        })
        .await
        .expect("local macro saved");
    let macro_btns = ButtonMappingDto {
        slots: (1..=8)
            .map(|id| ButtonSlotDto {
                physical_id: id,
                action_kind: if id == 1 {
                    "PrimaryClick"
                } else if id == 6 {
                    "MacroRef"
                } else {
                    "Disabled"
                }
                .to_string(),
                action_value: if id == 6 {
                    Some("macro-1".to_string())
                } else {
                    None
                },
            })
            .collect(),
    };
    let macro_btn_err = service
        .apply_button_mappings(macro_btns)
        .await
        .expect_err("MacroRef rejected on real hardware");
    assert_eq!(macro_btn_err.code, ApiErrorCode::UnimplementedInMode);

    // Factory reset must remain unimplemented
    let reset_err = service
        .restore_factory_defaults(true)
        .await
        .expect_err("factory reset unimplemented");
    assert_eq!(reset_err.code, ApiErrorCode::UnimplementedInMode);
}

#[tokio::test]
async fn real_24g_skips_unsolicited_fa_notification_and_reads_true_write_ack() {
    let inspector = Arc::new(PacketInspector::default());
    let service = ApplicationService::with_real_and_sim_components(
        Arc::new(SimulatedProtocolCodec::default()),
        Some(Arc::new(Rs7ProtocolCodec::default())),
        Arc::clone(&inspector),
        None,
    );
    service
        .register_transport(Box::new(MockReal24gTransport::with_async_injection(true)))
        .await;
    service.connect_device(None).await.expect("connect");

    let mut dpi = service.session_state().await.profile.expect("profile").dpi;
    dpi.stages[1].dpi = 1250;
    service
        .apply_dpi_config(dpi)
        .await
        .expect("apply DPI despite AA FA");

    let bat = service.session_state().await.battery;
    assert_eq!(bat.percentage, Some(86));

    // Subsequent ReadConfig must immediately receive 0x0E (`1250`), not stale 0x0F ACK
    service
        .device_manager()
        .dispatch_command(ProtocolCommand::ReadConfig)
        .await
        .expect("read config");
    let raw = service
        .device_manager()
        .last_config_snapshot()
        .expect("snapshot");
    let parsed = rs7_protocol::parse_rs7_config_snapshot(&raw).expect("valid 0x0E");
    assert_eq!(parsed.stages[1].0, 1250);
}
