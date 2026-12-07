use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use rs7_config::{
    CanonicalJsonCodec, LocalProfileRepository, MacroManagerPort, ProfileCodec, ProfileRepository,
};
use rs7_domain::{
    ButtonAction, ButtonMapping, ButtonSlot, DeviceProfile, DpiConfiguration, DpiStage,
    ExecutionOrigin, FeatureId, LodLevel, PerformanceSettings, PollingRate, ProfileOrigin,
    RgbColor, SupportLevel, SyncStatus, TransportError,
};
use rs7_protocol::{
    parse_rs7_button_snapshot, parse_rs7_config_snapshot, ProtocolCodec, ProtocolCommand,
};
use rs7_transport::{DeviceManagerPort, DeviceSnapshot, DeviceTransport, PacketInspectorSink};
use tokio::sync::RwLock;

use crate::device_manager::DeviceManager;
use crate::dto_mapper::{
    button_action_to_code, buttons_from_dto, dpi_from_dto, lod_to_protocol_code,
    macro_events_to_protocol, macro_from_dto, macro_to_dto, performance_from_dto, profile_to_dto,
};
use crate::inspector::{to_inspector_dto, PacketInspector};
use crate::ipc::{
    ApiErrorCode, ApiErrorDto, AppSessionStateDto, ApplyOutcomeDto, BatteryStateDto,
    ButtonMappingDto, DeviceDescriptorDto, DeviceProfileDto, DeviceSessionSnapshotDto,
    DpiConfigurationDto, MacroDefinitionDto, PacketInspectionEntryDto, PerformanceSettingsDto,
    SyncStatusDto,
};
use crate::macro_manager::MacroManager;

/// Builds a neutral local editing workspace profile (`ProfileOrigin::LocalSaved`).
///
/// These initial values are local UI editing placeholders and MUST NOT be interpreted
/// as confirmed Mouse RS7 factory hardware defaults (pending Phase 2 RE).
#[must_use]
pub fn default_local_workspace_profile() -> DeviceProfile {
    DeviceProfile {
        schema_version: "1.0".to_string(),
        profile_name: "Perfil Local RS7".to_string(),
        dpi: DpiConfiguration::new(
            vec![DpiStage {
                index: 1,
                dpi: 800,
                color_rgb: RgbColor {
                    r: 59,
                    g: 130,
                    b: 246,
                },
                enabled: true,
            }],
            0,
        )
        .expect("default local workspace DPI valid"),
        performance: PerformanceSettings {
            polling_rate_hz: PollingRate::Hz1000,
            lod: LodLevel::Low,
            motion_sync: false,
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
                action: ButtonAction::Back,
            },
            ButtonSlot {
                physical_id: 5,
                action: ButtonAction::Forward,
            },
            ButtonSlot {
                physical_id: 6,
                action: ButtonAction::DpiCycle,
            },
            ButtonSlot {
                physical_id: 7,
                action: ButtonAction::ScrollUp,
            },
            ButtonSlot {
                physical_id: 8,
                action: ButtonAction::ScrollDown,
            },
        ])
        .expect("default local workspace buttons valid"),
        macros: Vec::new(),
        source_origin: ProfileOrigin::LocalSaved,
    }
}

/// Shared in-memory application state retained for backwards compatibility with early unit tests.
#[derive(Default)]
pub struct AppState {
    /// Active injected transport when set directly in unit tests.
    pub active_transport: Option<Arc<dyn DeviceTransport>>,
    /// Immutable device session snapshot.
    pub session: DeviceSnapshot,
    /// Current battery telemetry state.
    pub battery: BatteryStateDto,
    /// Synchronization status between hardware memory and local profile.
    pub sync_status: SyncStatusDto,
    /// True when UI edits await explicit "Aplicar" submission.
    pub has_pending_changes: bool,
}

/// Thin application layer facade coordinating domain, protocol, persistence, and injected transports.
///
/// Holds no direct dependency on `hidapi`, `btleplug`, `rs7-simulator`, or `tauri`.
pub struct ApplicationService {
    legacy_transport: RwLock<Option<Arc<dyn DeviceTransport>>>,
    device_manager: Arc<DeviceManager>,
    codec: Arc<dyn ProtocolCodec>,
    inspector_sink: Option<Arc<dyn PacketInspectorSink>>,
    inspector: Option<Arc<PacketInspector>>,
    repository: Option<LocalProfileRepository>,
    profile: RwLock<DeviceProfile>,
    macro_manager: RwLock<MacroManager>,
    has_pending_changes: RwLock<bool>,
}

impl ApplicationService {
    /// Creates a new `ApplicationService` with an injected `ProtocolCodec` and optional inspector sink.
    #[must_use]
    pub fn new(
        codec: Arc<dyn ProtocolCodec>,
        inspector: Option<Arc<dyn PacketInspectorSink>>,
    ) -> Self {
        let device_manager = Arc::new(DeviceManager::new(Arc::clone(&codec), inspector.clone()));
        let profile = default_local_workspace_profile();
        let macro_manager = MacroManager::new();
        Self {
            legacy_transport: RwLock::new(None),
            device_manager,
            codec,
            inspector_sink: inspector,
            inspector: None,
            repository: None,
            profile: RwLock::new(profile),
            macro_manager: RwLock::new(macro_manager),
            has_pending_changes: RwLock::new(false),
        }
    }

    /// Creates a complete `ApplicationService` wired with live `PacketInspector` and `LocalProfileRepository`.
    #[must_use]
    pub fn with_components(
        codec: Arc<dyn ProtocolCodec>,
        inspector: Arc<PacketInspector>,
        repository: Option<LocalProfileRepository>,
    ) -> Self {
        Self::with_real_and_sim_components(codec, None, inspector, repository)
    }

    /// Creates a complete `ApplicationService` supporting separate simulated (`sim://`) and real-hardware codecs.
    #[must_use]
    pub fn with_real_and_sim_components(
        codec: Arc<dyn ProtocolCodec>,
        real_codec: Option<Arc<dyn ProtocolCodec>>,
        inspector: Arc<PacketInspector>,
        repository: Option<LocalProfileRepository>,
    ) -> Self {
        let sink: Arc<dyn PacketInspectorSink> = inspector.clone();
        let device_manager = Arc::new(DeviceManager::with_codecs(
            Arc::clone(&codec),
            real_codec,
            Some(sink.clone()),
        ));

        let mut profile = default_local_workspace_profile();
        if let Some(repo) = &repository {
            if let Ok(Some(saved)) = repo.load_active() {
                profile = saved;
            }
        }
        let mut macro_manager = MacroManager::new();
        let _ = macro_manager.load_all(profile.macros.clone());

        Self {
            legacy_transport: RwLock::new(None),
            device_manager,
            codec,
            inspector_sink: Some(sink),
            inspector: Some(inspector),
            repository,
            profile: RwLock::new(profile),
            macro_manager: RwLock::new(macro_manager),
            has_pending_changes: RwLock::new(false),
        }
    }

    /// Returns the underlying `DeviceManager`.
    #[must_use]
    pub fn device_manager(&self) -> &Arc<DeviceManager> {
        &self.device_manager
    }

    /// Returns a reference to the injected protocol codec.
    #[must_use]
    pub fn codec(&self) -> &Arc<dyn ProtocolCodec> {
        &self.codec
    }

    /// Returns a reference to the optional packet inspector sink.
    #[must_use]
    pub fn inspector(&self) -> Option<&Arc<dyn PacketInspectorSink>> {
        self.inspector_sink.as_ref()
    }

    /// Returns the concrete `PacketInspector` when constructed via `with_components`.
    #[must_use]
    pub fn packet_inspector(&self) -> Option<&Arc<PacketInspector>> {
        self.inspector.as_ref()
    }

    /// Registers a transport candidate inside the managed `DeviceManager`.
    pub async fn register_transport(&self, transport: Box<dyn DeviceTransport>) {
        self.device_manager.register_transport(transport).await;
    }

    /// Registers or clears a direct transport reference (legacy helper).
    pub async fn set_transport(&self, transport: Option<Arc<dyn DeviceTransport>>) {
        *self.legacy_transport.write().await = transport;
    }

    /// Returns a snapshot of the current device session.
    pub async fn snapshot(&self) -> DeviceSnapshot {
        self.device_manager.current_snapshot()
    }

    /// Returns the current battery state DTO.
    pub async fn battery_state(&self) -> BatteryStateDto {
        self.device_manager.battery_dto()
    }

    /// Returns the current synchronization status.
    pub async fn sync_status(&self) -> SyncStatusDto {
        self.device_manager.sync_status_dto()
    }

    /// Marks whether UI configuration has pending unapplied edits.
    pub async fn set_pending_changes(&self, pending: bool) {
        *self.has_pending_changes.write().await = pending;
    }

    /// Returns whether UI configuration has pending unapplied edits.
    pub async fn has_pending_changes(&self) -> bool {
        *self.has_pending_changes.read().await
    }

    /// Checks whether a transport is currently registered or connected.
    pub async fn require_transport(
        &self,
    ) -> Result<Option<Arc<dyn DeviceTransport>>, TransportError> {
        if let Some(t) = self.legacy_transport.read().await.clone() {
            return Ok(Some(t));
        }
        if self.device_manager.is_connected().await {
            return Ok(None);
        }
        Err(TransportError::NotConnected)
    }

    /// Scans registered transport descriptors (`scan_devices` command).
    pub async fn scan_devices(
        &self,
        include_simulated: bool,
    ) -> Result<Vec<DeviceDescriptorDto>, ApiErrorDto> {
        let mut devices = self
            .device_manager
            .scan_devices()
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;
        if !include_simulated {
            devices.retain(|d| !d.device_id.starts_with("sim://"));
        }
        Ok(devices)
    }

    /// Connects to an explicit device id or selects highest-priority transport (`USB > 2.4G > BLE`).
    pub async fn connect_device(
        &self,
        device_id: Option<&str>,
    ) -> Result<DeviceSessionSnapshotDto, ApiErrorDto> {
        let snap = self
            .device_manager
            .connect(device_id)
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        if let Some(ref desc) = snap.descriptor {
            if !desc.device_id.starts_with("sim://") {
                let raw_cfg = self.device_manager.last_config_snapshot();
                let raw_btn = self.device_manager.last_button_snapshot();
                if raw_cfg.is_some() || raw_btn.is_some() {
                    self.reconcile_hardware_snapshots(raw_cfg.as_deref(), raw_btn.as_deref())
                        .await;
                }
            }
        }

        Ok(DeviceSessionSnapshotDto::from(snap))
    }

    async fn reconcile_hardware_snapshots(&self, raw_cfg: Option<&[u8]>, raw_btn: Option<&[u8]>) {
        let hw_perf = raw_cfg.and_then(|raw| {
            let hw_cfg = parse_rs7_config_snapshot(raw).ok()?;
            let stages: Vec<DpiStage> = hw_cfg
                .stages
                .iter()
                .enumerate()
                .map(|(idx, &(dpi, r, g, b))| DpiStage {
                    index: u8::try_from(idx + 1).unwrap_or(6),
                    dpi,
                    color_rgb: RgbColor { r, g, b },
                    enabled: true,
                })
                .collect();
            let hw_dpi = DpiConfiguration::new(stages, hw_cfg.active_stage_index).ok()?;
            let hw_rate = PollingRate::try_from(hw_cfg.polling_rate_hz).ok()?;
            Some((hw_dpi, hw_rate))
        });

        let hw_buttons = raw_btn.and_then(|raw| parse_rs7_button_snapshot(raw).ok());
        if hw_perf.is_none() && hw_buttons.is_none() {
            return;
        }
        if *self.has_pending_changes.read().await {
            return;
        }

        let has_saved_disk = self
            .repository
            .as_ref()
            .and_then(|r| r.load_active().ok())
            .flatten()
            .is_some();

        let mut profile = self.profile.write().await;
        let perf_matches = hw_perf.as_ref().map_or(true, |(dpi, rate)| {
            profile.dpi == *dpi && profile.performance.polling_rate_hz == *rate
        });
        let btn_matches = hw_buttons
            .as_ref()
            .map_or(true, |btns| profile.buttons == *btns);
        if perf_matches && btn_matches {
            self.device_manager.set_sync_status(SyncStatus::InSync);
            return;
        }

        if !has_saved_disk || profile.source_origin == ProfileOrigin::HardwareRead {
            if let Some((hw_dpi, hw_rate)) = hw_perf {
                profile.dpi = hw_dpi;
                profile.performance.polling_rate_hz = hw_rate;
            }
            if let Some(hw_btns) = hw_buttons {
                profile.buttons = hw_btns;
            }
            profile.source_origin = ProfileOrigin::HardwareRead;
            self.device_manager.set_sync_status(SyncStatus::InSync);
            self.device_manager.emit_notification(
                "info",
                "Configuracao lida do hardware",
                format!(
                    "Carregados {} estagios DPI, {} Hz e 8 botoes do Mouse RS7.",
                    profile.dpi.stages.len(),
                    profile.performance.polling_rate_hz.as_hz()
                ),
            );
        }
    }

    /// Disconnects the currently active transport while preserving local profile state.
    pub async fn disconnect_device(&self) -> Result<(), ApiErrorDto> {
        self.device_manager
            .disconnect()
            .await
            .map_err(|err| ApiErrorDto::from(&err))
    }

    /// Returns full combined `AppSessionStateDto` for UI initialization/resync.
    pub async fn session_state(&self) -> AppSessionStateDto {
        let profile_dto = {
            let guard = self.profile.read().await;
            profile_to_dto(&guard)
        };
        AppSessionStateDto {
            session: DeviceSessionSnapshotDto::from(self.device_manager.current_snapshot()),
            battery: self.device_manager.battery_dto(),
            profile: Some(profile_dto),
            sync_status: self.device_manager.sync_status_dto(),
            has_pending_changes: *self.has_pending_changes.read().await,
        }
    }

    /// Validates and applies DPI stage configuration (`T042`).
    pub async fn apply_dpi_config(
        &self,
        dto: DpiConfigurationDto,
    ) -> Result<ApplyOutcomeDto, ApiErrorDto> {
        let domain_cfg = dpi_from_dto(&dto).map_err(|err| ApiErrorDto::from(&err))?;
        let stages = domain_cfg
            .stages
            .iter()
            .map(|s| (s.dpi, s.color_rgb.r, s.color_rgb.g, s.color_rgb.b))
            .collect();

        let outcome = self
            .device_manager
            .dispatch_command(ProtocolCommand::SetDpiStages {
                active_stage_index: domain_cfg.active_stage_index,
                stages,
            })
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        {
            let mut profile = self.profile.write().await;
            profile.dpi = domain_cfg;
            profile.source_origin = ProfileOrigin::LocalSaved;
            self.persist_profile(&profile)?;
        }
        *self.has_pending_changes.write().await = false;
        self.device_manager.set_sync_status(SyncStatus::InSync);

        Ok(ApplyOutcomeDto {
            applied: outcome.accepted,
            execution_origin: outcome.execution_origin,
            message: outcome.summary,
        })
    }

    /// Validates and applies polling rate, LOD, sensor toggles, and debounce (`T042`).
    pub async fn apply_performance_config(
        &self,
        dto: PerformanceSettingsDto,
    ) -> Result<ApplyOutcomeDto, ApiErrorDto> {
        let domain_perf = performance_from_dto(&dto).map_err(|err| ApiErrorDto::from(&err))?;
        let active_caps = self.device_manager.active_capabilities();
        let polling_only = active_caps.as_ref().is_some_and(|caps| {
            matches!(caps.sensor_settings, SupportLevel::Unimplemented)
                && !matches!(caps.polling_rate, SupportLevel::Unimplemented)
        });

        let command = if polling_only {
            ProtocolCommand::SetPollingRate {
                polling_rate_hz: domain_perf.polling_rate_hz.as_hz(),
            }
        } else {
            ProtocolCommand::SetPerformance {
                polling_rate_hz: domain_perf.polling_rate_hz.as_hz(),
                lod_code: lod_to_protocol_code(domain_perf.lod),
                motion_sync: domain_perf.motion_sync,
                angle_snap: domain_perf.angle_snap,
                ripple_control: domain_perf.ripple_control,
                debounce_ms: domain_perf.debounce_ms,
            }
        };

        let outcome = self
            .device_manager
            .dispatch_command(command)
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        {
            let mut profile = self.profile.write().await;
            if polling_only {
                profile.performance.polling_rate_hz = domain_perf.polling_rate_hz;
            } else {
                profile.performance = domain_perf;
            }
            profile.source_origin = ProfileOrigin::LocalSaved;
            self.persist_profile(&profile)?;
        }
        *self.has_pending_changes.write().await = false;
        self.device_manager.set_sync_status(SyncStatus::InSync);

        Ok(ApplyOutcomeDto {
            applied: outcome.accepted,
            execution_origin: outcome.execution_origin,
            message: outcome.summary,
        })
    }

    /// Validates 8-button mappings (`PrimaryButtonProtected` + valid `MacroRef`) and dispatches (`T048`).
    pub async fn apply_button_mappings(
        &self,
        dto: ButtonMappingDto,
    ) -> Result<ApplyOutcomeDto, ApiErrorDto> {
        let domain_buttons = buttons_from_dto(&dto).map_err(|err| ApiErrorDto::from(&err))?;

        {
            let macro_guard = self.macro_manager.read().await;
            for slot in &domain_buttons.slots {
                if let ButtonAction::MacroRef { macro_id } = &slot.action {
                    if macro_guard.get(macro_id).is_none() {
                        return Err(ApiErrorDto {
                            code: ApiErrorCode::ValidationError,
                            message: format!(
                                "Botao {} referencia macro inexistente '{}'",
                                slot.physical_id, macro_id
                            ),
                            recoverable: true,
                            preserved_local_state: true,
                        });
                    }
                }
            }
        }

        let use_typed_profile = self
            .device_manager
            .active_capabilities()
            .is_some_and(|c| matches!(c.button_mapping, SupportLevel::Proven));

        let command = if use_typed_profile {
            ProtocolCommand::SetButtonProfile {
                slots: domain_buttons.slots.to_vec(),
            }
        } else {
            let pairs = domain_buttons
                .slots
                .iter()
                .map(|s| (s.physical_id, button_action_to_code(&s.action)))
                .collect();
            ProtocolCommand::SetButtonMappings { slots: pairs }
        };

        let outcome = self
            .device_manager
            .dispatch_command(command)
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        // Verify persistence on real hardware by reading back `0x08` after `0x09`.
        if use_typed_profile {
            self.device_manager
                .dispatch_command(ProtocolCommand::ReadButtons)
                .await
                .map_err(|err| ApiErrorDto::from(&err))?;
            let raw_btn =
                self.device_manager
                    .last_button_snapshot()
                    .ok_or_else(|| ApiErrorDto {
                        code: ApiErrorCode::IoFailure,
                        message: "Leitura de verificacao (0x08) nao retornou bloco de botoes."
                            .to_string(),
                        recoverable: true,
                        preserved_local_state: true,
                    })?;
            let readback = parse_rs7_button_snapshot(&raw_btn).map_err(|err| ApiErrorDto {
                code: ApiErrorCode::IoFailure,
                message: format!("Falha ao interpretar leitura de verificacao (0x08): {err}"),
                recoverable: true,
                preserved_local_state: true,
            })?;
            if readback != domain_buttons {
                return Err(ApiErrorDto {
                    code: ApiErrorCode::IoFailure,
                    message: "O hardware nao persistiu o novo mapeamento de botoes na leitura de verificacao (0x08).".to_string(),
                    recoverable: true,
                    preserved_local_state: true,
                });
            }
        }

        {
            let mut profile = self.profile.write().await;
            profile.buttons = domain_buttons;
            profile.source_origin = ProfileOrigin::LocalSaved;
            self.persist_profile(&profile)?;
        }
        *self.has_pending_changes.write().await = false;
        self.device_manager.set_sync_status(SyncStatus::InSync);

        Ok(ApplyOutcomeDto {
            applied: outcome.accepted,
            execution_origin: outcome.execution_origin,
            message: outcome.summary,
        })
    }

    /// Lists all locally managed macros (max 32, `T054`).
    pub async fn list_macros(&self) -> Vec<MacroDefinitionDto> {
        self.macro_manager
            .read()
            .await
            .list_macros()
            .iter()
            .map(macro_to_dto)
            .collect()
    }

    /// Validates, inserts/updates macro (enforcing 32-item limit), and syncs to transport when controllable (`T054`).
    pub async fn save_macro(
        &self,
        dto: MacroDefinitionDto,
    ) -> Result<MacroDefinitionDto, ApiErrorDto> {
        let domain_macro = macro_from_dto(&dto).map_err(|err| ApiErrorDto::from(&err))?;
        let slot_index = {
            let mut mgr = self.macro_manager.write().await;
            mgr.upsert_macro(domain_macro.clone())
                .map_err(|err| ApiErrorDto::from(&err))?;
            mgr.list_macros()
                .iter()
                .position(|m| m.id == domain_macro.id)
                .unwrap_or(0) as u8
        };

        if self.device_manager.is_connected().await {
            let events = macro_events_to_protocol(&domain_macro);
            if let Err(err) = self
                .device_manager
                .dispatch_command(ProtocolCommand::SaveMacro { slot_index, events })
                .await
            {
                if matches!(err, TransportError::UnimplementedProtocolFeature { .. }) {
                    self.device_manager.emit_notification(
                        "warning",
                        "Macro salva apenas localmente",
                        "O modo de conexao ativo nao suporta gravacao de macros no dispositivo; macro mantida no banco local.",
                    );
                }
            }
        }

        {
            let mut profile = self.profile.write().await;
            profile.macros = self.macro_manager.read().await.list_macros().to_vec();
            self.persist_profile(&profile)?;
        }

        Ok(macro_to_dto(&domain_macro))
    }

    /// Deletes a macro by id after verifying it is not referenced by any button slot (`T054`).
    pub async fn delete_macro(&self, macro_id: &str) -> Result<(), ApiErrorDto> {
        {
            let profile = self.profile.read().await;
            if let Some(slot) = profile.buttons.slots.iter().find(
                |s| matches!(&s.action, ButtonAction::MacroRef { macro_id: id } if id == macro_id),
            ) {
                return Err(ApiErrorDto {
                    code: ApiErrorCode::ValidationError,
                    message: format!(
                        "Nao e possivel excluir a macro '{}': vinculada ao botao {}",
                        macro_id, slot.physical_id
                    ),
                    recoverable: true,
                    preserved_local_state: true,
                });
            }
        }

        let updated_macros = {
            let mut mgr = self.macro_manager.write().await;
            mgr.delete_macro(macro_id)
                .map_err(|err| ApiErrorDto::from(&err))?;
            mgr.list_macros().to_vec()
        };

        let mut profile = self.profile.write().await;
        profile.macros = updated_macros;
        self.persist_profile(&profile)?;
        Ok(())
    }

    /// Dispatches `ExecuteMacro` on the active transport (`T054`).
    pub async fn execute_macro(&self, macro_id: &str) -> Result<ApplyOutcomeDto, ApiErrorDto> {
        let slot_index = {
            let mgr = self.macro_manager.read().await;
            mgr.list_macros()
                .iter()
                .position(|m| m.id == macro_id)
                .ok_or_else(|| ApiErrorDto {
                    code: ApiErrorCode::ValidationError,
                    message: format!("Macro '{macro_id}' nao encontrada"),
                    recoverable: true,
                    preserved_local_state: true,
                })? as u8
        };

        let outcome = self
            .device_manager
            .dispatch_command(ProtocolCommand::ExecuteMacro { slot_index })
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        Ok(ApplyOutcomeDto {
            applied: outcome.accepted,
            execution_origin: outcome.execution_origin,
            message: outcome.summary,
        })
    }

    /// Exports active profile in JSON (canonical) or returns `UnimplementedInMode` for XML (`T060` pending).
    pub async fn export_profile(
        &self,
        format: &str,
        target_path: &str,
    ) -> Result<String, ApiErrorDto> {
        match format.trim().to_ascii_lowercase().as_str() {
            "json" => {
                let profile = self.profile.read().await.clone();
                let encoded = CanonicalJsonCodec
                    .serialize(&profile)
                    .map_err(|err| ApiErrorDto::from(&err))?;
                let path = PathBuf::from(target_path);
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).map_err(|err| ApiErrorDto {
                            code: ApiErrorCode::IoFailure,
                            message: format!("Falha ao criar diretorio: {err}"),
                            recoverable: true,
                            preserved_local_state: true,
                        })?;
                    }
                }
                fs::write(&path, encoded).map_err(|err| ApiErrorDto {
                    code: ApiErrorCode::IoFailure,
                    message: format!("Falha ao exportar perfil JSON: {err}"),
                    recoverable: true,
                    preserved_local_state: true,
                })?;
                Ok(path.display().to_string())
            }
            "xml" => Err(ApiErrorDto::from(
                &TransportError::UnimplementedProtocolFeature {
                    feature: FeatureId::ReadDeviceConfig,
                },
            )),
            other => Err(ApiErrorDto {
                code: ApiErrorCode::ValidationError,
                message: format!("Formato de exportacao nao suportado: {other}"),
                recoverable: true,
                preserved_local_state: true,
            }),
        }
    }

    /// Imports and validates a JSON profile non-destructively (XML awaits `T060`).
    pub async fn import_profile(
        &self,
        format: &str,
        source_path: &str,
    ) -> Result<DeviceProfileDto, ApiErrorDto> {
        match format.trim().to_ascii_lowercase().as_str() {
            "json" => {
                let content = fs::read_to_string(source_path).map_err(|err| ApiErrorDto {
                    code: ApiErrorCode::IoFailure,
                    message: format!("Falha ao ler arquivo '{source_path}': {err}"),
                    recoverable: true,
                    preserved_local_state: true,
                })?;
                let mut loaded = CanonicalJsonCodec
                    .deserialize(&content)
                    .map_err(|err| ApiErrorDto::from(&err))?;
                loaded.source_origin = ProfileOrigin::ImportedJson;
                loaded.validate().map_err(|err| ApiErrorDto::from(&err))?;

                {
                    let mut mgr = self.macro_manager.write().await;
                    mgr.load_all(loaded.macros.clone())
                        .map_err(|err| ApiErrorDto::from(&err))?;
                }
                {
                    let mut profile = self.profile.write().await;
                    *profile = loaded.clone();
                    self.persist_profile(&profile)?;
                }
                *self.has_pending_changes.write().await = true;
                if self.device_manager.is_connected().await {
                    self.device_manager.set_sync_status(SyncStatus::Diverged);
                }

                Ok(profile_to_dto(&loaded))
            }
            "xml" => Err(ApiErrorDto::from(
                &TransportError::UnimplementedProtocolFeature {
                    feature: FeatureId::ReadDeviceConfig,
                },
            )),
            other => Err(ApiErrorDto {
                code: ApiErrorCode::ValidationError,
                message: format!("Formato de importacao nao suportado: {other}"),
                recoverable: true,
                preserved_local_state: true,
            }),
        }
    }

    /// Dispatches factory reset (`SC-010`) requiring explicit user confirmation and preserving state on failure/unimplemented.
    pub async fn restore_factory_defaults(
        &self,
        confirmed: bool,
    ) -> Result<DeviceProfileDto, ApiErrorDto> {
        if !confirmed {
            return Err(ApiErrorDto {
                code: ApiErrorCode::ValidationError,
                message: "Confirmacao explicita obrigatoria antes de restaurar padroes."
                    .to_string(),
                recoverable: true,
                preserved_local_state: true,
            });
        }

        let outcome = self
            .device_manager
            .dispatch_command(ProtocolCommand::RestoreFactoryDefaults)
            .await
            .map_err(|err| ApiErrorDto::from(&err))?;

        let mut reset_profile = default_local_workspace_profile();
        reset_profile.source_origin = ProfileOrigin::FactoryDefault;
        {
            let mut mgr = self.macro_manager.write().await;
            mgr.load_all(Vec::new())
                .map_err(|err| ApiErrorDto::from(&err))?;
        }
        {
            let mut profile = self.profile.write().await;
            *profile = reset_profile.clone();
            self.persist_profile(&profile)?;
        }
        *self.has_pending_changes.write().await = false;
        self.device_manager.set_sync_status(SyncStatus::InSync);

        let origin_label = if outcome.execution_origin == ExecutionOrigin::RealHardware {
            "hardware"
        } else {
            "simulacao"
        };
        self.device_manager.emit_notification(
            "info",
            "Restauracao concluida",
            format!("Configuracoes restauradas em modo {origin_label}."),
        );

        Ok(profile_to_dto(&reset_profile))
    }

    /// Resolves `Diverged` sync status explicitly by pushing/keeping the local profile decision.
    pub async fn reconcile_keep_local(&self) -> AppSessionStateDto {
        self.device_manager.reconcile_keep_local();
        self.session_state().await
    }

    /// Returns recent captured frames for the Packet Inspector (`T065`).
    pub fn get_packet_log(&self, limit: Option<usize>) -> Vec<PacketInspectionEntryDto> {
        let cap = limit.unwrap_or(200);
        self.inspector_sink
            .as_ref()
            .map(|sink| sink.list_recent(cap).iter().map(to_inspector_dto).collect())
            .unwrap_or_default()
    }

    /// Clears captured frames from the Packet Inspector (`T065`).
    pub fn clear_packet_log(&self) {
        if let Some(sink) = &self.inspector_sink {
            sink.clear();
        }
    }

    fn persist_profile(&self, profile: &DeviceProfile) -> Result<(), ApiErrorDto> {
        if let Some(repo) = &self.repository {
            repo.save_active(profile)
                .map_err(|err| ApiErrorDto::from(&err))?;
        }
        Ok(())
    }
}
