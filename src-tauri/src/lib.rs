//! Tauri 2.0 composition root for Mouse RS7 Controller.
//!
//! Responsible solely for wiring adapters (`rs7-adapter-hid`, `rs7-adapter-ble`,
//! `rs7-simulator`), persistence (`rs7-config`), protocol codecs (`rs7-protocol`),
//! and exposing IPC commands/events over `ApplicationService` (`rs7-app`).

pub mod commands;

use std::sync::Arc;

use rs7_adapter_ble as _; // Composition hook reserved for `T032` once Phase 2 `T012` confirms BLE GATT.
use rs7_adapter_hid::{HidAdapter, HidEndpointConfig};
use rs7_app::{ApplicationService, PacketInspector, SimulationFaultDto};
use rs7_config::LocalProfileRepository;
use rs7_protocol::SimulatedProtocolCodec;
use rs7_simulator::{SharedSimulatedTransport, SimulatedDeviceTransport, SimulationFault};
use rs7_transport::DeviceTransport;
use tauri::{AppHandle, Emitter};

/// Managed application service wrapper stored in Tauri state.
pub struct ManagedService(pub Arc<ApplicationService>);

/// Managed handle to simulated transports enabling runtime fault injection (`set_simulation_fault`)
/// without introducing any `rs7-simulator` dependency into `rs7-app`.
#[derive(Clone, Default)]
pub struct SimulationRegistry {
    transports: Vec<Arc<SimulatedDeviceTransport>>,
}

impl SimulationRegistry {
    /// Creates simulated USB wired, 2.4 GHz wireless, and BLE read-only RS7 endpoints.
    #[must_use]
    pub fn default_pool() -> Self {
        Self {
            transports: vec![
                Arc::new(SimulatedDeviceTransport::new_usb()),
                Arc::new(SimulatedDeviceTransport::new_wireless_24g()),
                Arc::new(SimulatedDeviceTransport::new_ble_read_only()),
            ],
        }
    }

    /// Wraps all simulated endpoints as boxed `DeviceTransport` trait objects for `DeviceManager`.
    #[must_use]
    pub fn as_transports(&self) -> Vec<Box<dyn DeviceTransport>> {
        self.transports
            .iter()
            .map(|sim| {
                Box::new(SharedSimulatedTransport(Arc::clone(sim))) as Box<dyn DeviceTransport>
            })
            .collect()
    }

    /// Applies a fault injection profile across simulated endpoints.
    pub fn apply_fault(&self, dto: &SimulationFaultDto) -> Result<String, String> {
        let fault = match dto.kind.trim() {
            "None" => SimulationFault::None,
            "Timeout" => SimulationFault::Timeout,
            "Disconnected" => SimulationFault::Disconnected,
            "InvalidChecksumResponse" => SimulationFault::InvalidChecksumResponse,
            "IoFailure" => SimulationFault::IoFailure(
                dto.detail
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Falha simulada de transporte I/O".to_string()),
            ),
            other => return Err(format!("Tipo de falha simulada invalido: {other}")),
        };
        for sim in &self.transports {
            sim.set_fault(fault.clone());
        }
        Ok(format!("Modo de falha configurado para {}", dto.kind))
    }
}

/// Composition helper constructing real HID endpoints (`T031` binding point once Phase 2 confirms VID:PID).
#[must_use]
pub fn build_hid_transport(config: HidEndpointConfig) -> Box<dyn DeviceTransport> {
    Box::new(HidAdapter::new(config))
}

/// Builds the complete desktop `ApplicationService`, `PacketInspector`, and `SimulationRegistry`.
#[must_use]
pub fn compose_desktop_backend(
    repository: Option<LocalProfileRepository>,
) -> (
    Arc<ApplicationService>,
    Arc<PacketInspector>,
    SimulationRegistry,
) {
    let inspector = Arc::new(PacketInspector::default());
    let codec = Arc::new(SimulatedProtocolCodec::default());
    let service = Arc::new(ApplicationService::with_components(
        codec,
        Arc::clone(&inspector),
        repository,
    ));
    let registry = SimulationRegistry::default_pool();
    (service, inspector, registry)
}

async fn register_initial_transports(service: &ApplicationService, registry: &SimulationRegistry) {
    for transport in registry.as_transports() {
        service.register_transport(transport).await;
    }
}

fn spawn_event_bridges(
    app: AppHandle,
    service: Arc<ApplicationService>,
    inspector: Arc<PacketInspector>,
) {
    let dm = service.device_manager();

    let mut session_rx = dm.subscribe_session();
    let app_session = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok(payload) = session_rx.recv().await {
            let _ = app_session.emit("device://connection-changed", payload);
        }
    });

    let mut battery_rx = dm.subscribe_battery();
    let app_bat = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok(payload) = battery_rx.recv().await {
            let _ = app_bat.emit("device://battery-updated", payload);
        }
    });

    let mut packet_rx = inspector.subscribe();
    let app_pkt = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok(payload) = packet_rx.recv().await {
            let _ = app_pkt.emit("protocol://packet-logged", payload);
        }
    });

    let mut notif_rx = dm.subscribe_notifications();
    tauri::async_runtime::spawn(async move {
        while let Ok(payload) = notif_rx.recv().await {
            let _ = app.emit("app://notification", payload);
        }
    });
}

/// Runs the Tauri desktop application shell with managed `ApplicationService` and IPC handlers.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let repo = LocalProfileRepository::new(LocalProfileRepository::default_os_path());
    let (service, inspector, registry) = compose_desktop_backend(Some(repo));
    tauri::async_runtime::block_on(register_initial_transports(&service, &registry));

    let managed = ManagedService(Arc::clone(&service));
    let bridge_service = Arc::clone(&service);
    let bridge_inspector = Arc::clone(&inspector);

    tauri::Builder::default()
        .manage(managed)
        .manage(registry)
        .setup(move |app| {
            spawn_event_bridges(app.handle().clone(), bridge_service, bridge_inspector);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::device::scan_devices,
            commands::device::connect_device,
            commands::device::disconnect_device,
            commands::device::get_session_state,
            commands::device::set_simulation_fault,
            commands::performance::apply_dpi_config,
            commands::performance::apply_performance_config,
            commands::buttons::apply_button_mappings,
            commands::macros::list_macros,
            commands::macros::save_macro,
            commands::macros::delete_macro,
            commands::macros::execute_macro,
            commands::profile::export_profile,
            commands::profile::import_profile,
            commands::profile::restore_factory_defaults,
            commands::profile::reconcile_keep_local,
            commands::profile::set_pending_changes,
            commands::inspector::get_packet_log,
            commands::inspector::clear_packet_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mouse RS7 Controller");
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs7_app::{
        ButtonMappingDto, ButtonSlotDto, DpiConfigurationDto, DpiStageDto, MacroDefinitionDto,
        MacroEventDto, PerformanceSettingsDto, SyncStatusDto,
    };
    use rs7_domain::ConnectionMode;
    use rs7_transport::{ChecksumStatus, DeviceConnectionState};

    #[tokio::test]
    async fn composition_root_wires_simulated_transports_and_inspector() {
        let (service, _inspector, registry) = compose_desktop_backend(None);
        register_initial_transports(&service, &registry).await;

        let all = service
            .scan_devices(true)
            .await
            .expect("scan with simulated succeeds");
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].mode, ConnectionMode::UsbWired);
        assert_eq!(all[1].mode, ConnectionMode::Wireless24Ghz);
        assert_eq!(all[2].mode, ConnectionMode::BluetoothLe);

        let real_only = service
            .scan_devices(false)
            .await
            .expect("scan real only succeeds");
        assert!(real_only.is_empty());

        // Simulated open note: `SharedSimTransport::open` keeps simulator usable across tests
        let sim_usb = &registry.as_transports()[0];
        assert_eq!(sim_usb.descriptor().device_id, "sim://rs7-usb-0");
    }

    #[tokio::test]
    async fn tauri_service_end_to_end_commands_and_faults_preserve_state() {
        let dir = std::env::temp_dir().join(format!("rs7_tauri_e2e_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = LocalProfileRepository::new(dir.join("active.json"));

        let (service, inspector, registry) = compose_desktop_backend(Some(repo));
        register_initial_transports(&service, &registry).await;

        let mut pkt_rx = inspector.subscribe();
        let snap = service
            .connect_device(None)
            .await
            .expect("auto connect selects USB simulator");
        assert_eq!(
            snap.connection_state,
            DeviceConnectionState::ConnectedControllable
        );
        assert_eq!(service.sync_status().await, SyncStatusDto::Diverged);

        // Apply DPI + Performance + Buttons + Macro
        let dpi_res = service
            .apply_dpi_config(DpiConfigurationDto {
                stages: vec![
                    DpiStageDto {
                        index: 1,
                        dpi: 800,
                        color_hex: "#3B82F6".to_string(),
                        enabled: true,
                    },
                    DpiStageDto {
                        index: 2,
                        dpi: 1600,
                        color_hex: "#10B981".to_string(),
                        enabled: true,
                    },
                ],
                active_stage_index: 1,
            })
            .await
            .expect("apply DPI succeeds");
        assert!(dpi_res.applied);
        assert_eq!(service.sync_status().await, SyncStatusDto::InSync);

        let perf_res = service
            .apply_performance_config(PerformanceSettingsDto {
                polling_rate_hz: 1000,
                lod: "Medium".to_string(),
                motion_sync: true,
                angle_snap: false,
                ripple_control: false,
                debounce_ms: 4,
            })
            .await
            .expect("apply performance succeeds");
        assert!(perf_res.applied);

        let saved_macro = service
            .save_macro(MacroDefinitionDto {
                id: "m1".to_string(),
                name: "Dash".to_string(),
                repeat_mode: "Once".to_string(),
                events: vec![MacroEventDto {
                    kind: "KeyDown".to_string(),
                    code: "KeyW".to_string(),
                    delay_ms: 15,
                }],
            })
            .await
            .expect("save macro succeeds");
        assert_eq!(saved_macro.id, "m1");
        let exec_res = service
            .execute_macro("m1")
            .await
            .expect("execute macro succeeds");
        assert!(exec_res.applied);

        // Button protection invariant enforced via IPC service
        let protected_err = service
            .apply_button_mappings(ButtonMappingDto {
                slots: (1..=8)
                    .map(|id| ButtonSlotDto {
                        physical_id: id,
                        action_kind: "SecondaryClick".to_string(),
                        action_value: None,
                    })
                    .collect(),
            })
            .await
            .expect_err("must block removing last PrimaryClick");
        assert_eq!(protected_err.code, rs7_app::ApiErrorCode::ValidationError);

        // Inspector received live broadcast packets
        let live_pkt = pkt_rx.try_recv().expect("protocol://packet-logged emitted");
        assert_eq!(live_pkt.transport, ConnectionMode::UsbWired);
        assert!(!service.get_packet_log(Some(50)).is_empty());

        // Inject invalid checksum fault: fails safely without losing profile
        registry
            .apply_fault(&SimulationFaultDto {
                kind: "InvalidChecksumResponse".to_string(),
                detail: None,
            })
            .expect("set fault succeeds");
        let csum_err = service
            .apply_dpi_config(DpiConfigurationDto {
                stages: vec![DpiStageDto {
                    index: 1,
                    dpi: 3200,
                    color_hex: "#EF4444".to_string(),
                    enabled: true,
                }],
                active_stage_index: 0,
            })
            .await
            .expect_err("corrupted checksum response must be rejected");
        assert_eq!(csum_err.code, rs7_app::ApiErrorCode::ChecksumMismatch);
        assert!(csum_err.preserved_local_state);

        let recent = service.get_packet_log(Some(10));
        assert!(recent
            .iter()
            .any(|p| matches!(p.checksum_status, ChecksumStatus::Invalid { .. })));

        // Export JSON + XML remains UnimplementedInMode pending T060
        let json_path = dir.join("export.json");
        let exported = service
            .export_profile("json", json_path.to_str().expect("utf8 path"))
            .await
            .expect("JSON export succeeds");
        assert!(std::path::Path::new(&exported).exists());
        let xml_err = service
            .export_profile("xml", dir.join("export.xml").to_str().expect("utf8"))
            .await
            .expect_err("XML export must stay Unimplemented pending T060");
        assert_eq!(xml_err.code, rs7_app::ApiErrorCode::UnimplementedInMode);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
