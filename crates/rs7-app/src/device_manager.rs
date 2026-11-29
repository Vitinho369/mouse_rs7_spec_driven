use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use rs7_domain::{
    BatteryState, ConnectionMode, DeviceDescriptor, ExecutionOrigin, FeatureId, SupportLevel,
    SyncStatus, TransportError,
};
use rs7_protocol::{DecodedPacket, ProtocolCodec, ProtocolCommand};
use rs7_transport::{
    ChecksumStatus, CommandOutcome, DeviceConnectionState, DeviceManagerPort, DeviceSnapshot,
    DeviceTransport, PacketDirection, PacketInspectionRecord, PacketInspectorSink,
};
use tokio::sync::{broadcast, Mutex};
use tokio::task::JoinHandle;

use crate::dto_mapper::{battery_to_dto, sync_status_to_dto};
use crate::ipc::{AppNotificationDto, BatteryStateDto, DeviceSessionSnapshotDto, SyncStatusDto};

/// Provisional non-blocking battery polling interval (`5–10 s` per `/speckit-clarify`).
pub const PROVISIONAL_BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(5);
/// Default packet response deadline in milliseconds.
pub const DEFAULT_TRANSCEIVE_TIMEOUT_MS: u64 = 1_000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

type SharedTransport = Arc<Mutex<Box<dyn DeviceTransport>>>;

#[derive(Clone)]
struct DispatchContext {
    snapshot: Arc<RwLock<DeviceSnapshot>>,
    battery: Arc<RwLock<BatteryState>>,
    codec: Arc<dyn ProtocolCodec>,
    real_codec: Option<Arc<dyn ProtocolCodec>>,
    last_config_snapshot: Arc<RwLock<Option<Vec<u8>>>>,
    last_button_snapshot: Arc<RwLock<Option<Vec<u8>>>>,
    inspector: Option<Arc<dyn PacketInspectorSink>>,
    session_tx: broadcast::Sender<DeviceSessionSnapshotDto>,
    battery_tx: broadcast::Sender<BatteryStateDto>,
    notification_tx: broadcast::Sender<AppNotificationDto>,
}

impl DispatchContext {
    fn codec_for(&self, device_id: &str) -> &Arc<dyn ProtocolCodec> {
        if !device_id.starts_with("sim://") {
            if let Some(real) = &self.real_codec {
                return real;
            }
        }
        &self.codec
    }
}

/// Coordinates device discovery, priority selection (`USB > 2.4G > BLE`),
/// non-blocking telemetry updates, and hardware-agnostic command dispatch.
///
/// Depends strictly on `DeviceTransport` and `ProtocolCodec` traits (Constitution III).
pub struct DeviceManager {
    candidates: Mutex<Vec<SharedTransport>>,
    active: Mutex<Option<SharedTransport>>,
    snapshot: Arc<RwLock<DeviceSnapshot>>,
    battery: Arc<RwLock<BatteryState>>,
    sync_status: RwLock<SyncStatus>,
    codec: Arc<dyn ProtocolCodec>,
    real_codec: Option<Arc<dyn ProtocolCodec>>,
    last_config_snapshot: Arc<RwLock<Option<Vec<u8>>>>,
    last_button_snapshot: Arc<RwLock<Option<Vec<u8>>>>,
    inspector: Option<Arc<dyn PacketInspectorSink>>,
    poll_interval: Duration,
    bg_tasks: Mutex<Vec<JoinHandle<()>>>,
    session_tx: broadcast::Sender<DeviceSessionSnapshotDto>,
    battery_tx: broadcast::Sender<BatteryStateDto>,
    notification_tx: broadcast::Sender<AppNotificationDto>,
}

impl DeviceManager {
    /// Creates a new `DeviceManager` with an injected `ProtocolCodec` and optional inspector.
    #[must_use]
    pub fn new(
        codec: Arc<dyn ProtocolCodec>,
        inspector: Option<Arc<dyn PacketInspectorSink>>,
    ) -> Self {
        Self::with_codecs(codec, None, inspector)
    }

    /// Creates a `DeviceManager` supporting separate simulated (`sim://`) and real-hardware codecs.
    #[must_use]
    pub fn with_codecs(
        codec: Arc<dyn ProtocolCodec>,
        real_codec: Option<Arc<dyn ProtocolCodec>>,
        inspector: Option<Arc<dyn PacketInspectorSink>>,
    ) -> Self {
        let (session_tx, _) = broadcast::channel(64);
        let (battery_tx, _) = broadcast::channel(64);
        let (notification_tx, _) = broadcast::channel(64);
        Self {
            candidates: Mutex::new(Vec::new()),
            active: Mutex::new(None),
            snapshot: Arc::new(RwLock::new(DeviceSnapshot::default())),
            battery: Arc::new(RwLock::new(BatteryState::new())),
            sync_status: RwLock::new(SyncStatus::LocalOnly),
            codec,
            real_codec,
            last_config_snapshot: Arc::new(RwLock::new(None)),
            last_button_snapshot: Arc::new(RwLock::new(None)),
            inspector,
            poll_interval: PROVISIONAL_BATTERY_POLL_INTERVAL,
            bg_tasks: Mutex::new(Vec::new()),
            session_tx,
            battery_tx,
            notification_tx,
        }
    }

    /// Returns the raw configuration payload captured from the latest `ReadConfig` response.
    #[must_use]
    pub fn last_config_snapshot(&self) -> Option<Vec<u8>> {
        self.last_config_snapshot
            .read()
            .ok()
            .and_then(|g| g.clone())
    }

    /// Returns the raw 32-byte keymap block captured from the latest `ReadButtons` response.
    #[must_use]
    pub fn last_button_snapshot(&self) -> Option<Vec<u8>> {
        self.last_button_snapshot
            .read()
            .ok()
            .and_then(|g| g.clone())
    }

    /// Returns the active transport's declared capabilities, if connected.
    #[must_use]
    pub fn active_capabilities(&self) -> Option<rs7_domain::TransportCapabilities> {
        self.snapshot
            .read()
            .ok()
            .and_then(|s| s.descriptor.as_ref().map(|d| d.capabilities.clone()))
    }

    /// Overrides the provisional polling cadence (primarily for tests).
    #[must_use]
    pub const fn with_poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval;
        self
    }

    /// Registers an available transport endpoint (injected by composition root or tests).
    pub async fn register_transport(&self, transport: Box<dyn DeviceTransport>) {
        self.candidates
            .lock()
            .await
            .push(Arc::new(Mutex::new(transport)));
    }

    /// Replaces registered transport endpoints atomically (preserving active disconnected check if needed).
    pub async fn replace_transports(&self, transports: Vec<Box<dyn DeviceTransport>>) {
        let mut candidates = self.candidates.lock().await;
        candidates.clear();
        for transport in transports {
            candidates.push(Arc::new(Mutex::new(transport)));
        }
    }

    /// Refreshes non-simulated hardware transport candidates while leaving `sim://` transports intact.
    pub async fn refresh_real_transports(&self, real_transports: Vec<Box<dyn DeviceTransport>>) {
        if self.is_connected().await {
            return;
        }
        let mut candidates = self.candidates.lock().await;
        let mut retained = Vec::new();
        for cand in candidates.drain(..) {
            let is_sim = cand
                .lock()
                .await
                .descriptor()
                .device_id
                .starts_with("sim://");
            if is_sim {
                retained.push(cand);
            }
        }
        for transport in real_transports {
            retained.push(Arc::new(Mutex::new(transport)));
        }
        *candidates = retained;
    }

    /// Subscribes to `device://connection-changed` snapshot updates.
    #[must_use]
    pub fn subscribe_session(&self) -> broadcast::Receiver<DeviceSessionSnapshotDto> {
        self.session_tx.subscribe()
    }

    /// Subscribes to `device://battery-updated` telemetry updates.
    #[must_use]
    pub fn subscribe_battery(&self) -> broadcast::Receiver<BatteryStateDto> {
        self.battery_tx.subscribe()
    }

    /// Subscribes to `app://notification` messages.
    #[must_use]
    pub fn subscribe_notifications(&self) -> broadcast::Receiver<AppNotificationDto> {
        self.notification_tx.subscribe()
    }

    /// Broadcasts an application notification to listeners.
    pub fn emit_notification(
        &self,
        severity: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) {
        let _ = self.notification_tx.send(AppNotificationDto {
            severity: severity.into(),
            title: title.into(),
            message: message.into(),
        });
    }

    /// Returns whether an active transport is currently bound.
    pub async fn is_connected(&self) -> bool {
        self.active.lock().await.is_some()
    }

    /// Returns the current stabilized `BatteryState`.
    #[must_use]
    pub fn battery_state(&self) -> BatteryState {
        self.battery
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| BatteryState::new())
    }

    /// Returns the current battery state as IPC DTO.
    #[must_use]
    pub fn battery_dto(&self) -> BatteryStateDto {
        battery_to_dto(&self.battery_state())
    }

    /// Returns the current hardware vs local `SyncStatus`.
    #[must_use]
    pub fn sync_status(&self) -> SyncStatus {
        self.sync_status
            .read()
            .map(|g| *g)
            .unwrap_or(SyncStatus::LocalOnly)
    }

    /// Returns the current synchronization status as IPC DTO.
    #[must_use]
    pub fn sync_status_dto(&self) -> SyncStatusDto {
        sync_status_to_dto(self.sync_status())
    }

    /// Updates `SyncStatus` explicitly.
    pub fn set_sync_status(&self, status: SyncStatus) {
        if let Ok(mut guard) = self.sync_status.write() {
            *guard = status;
        }
    }

    /// Resolves a `Diverged` state by keeping the user's local profile.
    pub fn reconcile_keep_local(&self) {
        self.set_sync_status(SyncStatus::InSync);
    }

    /// Dispatches a domain `ProtocolCommand` with capability validation,
    /// checksum verification, packet logging, and crash-free error handling.
    pub async fn dispatch_command(
        &self,
        command: ProtocolCommand,
    ) -> Result<CommandOutcome, TransportError> {
        let active = self
            .active
            .lock()
            .await
            .clone()
            .ok_or(TransportError::NotConnected)?;
        Self::execute_command_inner(&self.dispatch_context(), &active, command).await
    }

    fn dispatch_context(&self) -> DispatchContext {
        DispatchContext {
            snapshot: Arc::clone(&self.snapshot),
            battery: Arc::clone(&self.battery),
            codec: Arc::clone(&self.codec),
            real_codec: self.real_codec.clone(),
            last_config_snapshot: Arc::clone(&self.last_config_snapshot),
            last_button_snapshot: Arc::clone(&self.last_button_snapshot),
            inspector: self.inspector.clone(),
            session_tx: self.session_tx.clone(),
            battery_tx: self.battery_tx.clone(),
            notification_tx: self.notification_tx.clone(),
        }
    }

    async fn execute_command_inner(
        ctx: &DispatchContext,
        active: &SharedTransport,
        command: ProtocolCommand,
    ) -> Result<CommandOutcome, TransportError> {
        let (device_id, mode, has_write) = {
            let guard = active.lock().await;
            (
                guard.descriptor().device_id.clone(),
                guard.descriptor().mode,
                guard.capabilities().has_write_control(),
            )
        };

        let codec = ctx.codec_for(&device_id);
        let feature = command.feature_id();
        let support = codec.support_for(mode, feature);
        if matches!(support, SupportLevel::Unimplemented) {
            let err = TransportError::UnimplementedProtocolFeature { feature };
            Self::notify_error(ctx, &err);
            return Err(err);
        }

        if !has_write && !matches!(feature, FeatureId::BatteryTelemetry) {
            let err = TransportError::UnsupportedInMode { feature, mode };
            Self::notify_error(ctx, &err);
            return Err(err);
        }

        let frame = codec.encode_command(mode, command)?;
        Self::record_packet(
            &ctx.inspector,
            PacketDirection::Outbound,
            mode,
            Some(frame.command_label.clone()),
            frame.raw_bytes.clone(),
            ChecksumStatus::Valid,
            frame.origin,
            format!("Sent {}", frame.command_label),
        );

        let transceive_res = {
            let guard = active.lock().await;
            guard
                .transceive(&frame.raw_bytes, DEFAULT_TRANSCEIVE_TIMEOUT_MS)
                .await
        };

        let mut raw_rsp = match transceive_res {
            Ok(bytes) => bytes,
            Err(err) => {
                Self::record_packet(
                    &ctx.inspector,
                    PacketDirection::Inbound,
                    mode,
                    Some(frame.command_label),
                    Vec::new(),
                    ChecksumStatus::NotApplicable,
                    frame.origin,
                    format!("Transport error: {err}"),
                );
                Self::record_recoverable_error_with_ctx(ctx, &err);
                return Err(err);
            }
        };

        // Skip unsolicited asynchronous notifications (e.g. RS7 `AA FA ...` battery/DPI events)
        // that may arrive between request write and response read on the shared HID input endpoint.
        for _ in 0..8 {
            if !codec.is_async_notification(&raw_rsp) {
                break;
            }
            if let Ok(async_decoded) = codec.decode_packet(mode, &raw_rsp) {
                Self::record_packet(
                    &ctx.inspector,
                    PacketDirection::Inbound,
                    mode,
                    Some("AsyncNotification".to_string()),
                    raw_rsp,
                    ChecksumStatus::Valid,
                    frame.origin,
                    format!("Async notification during transceive: {async_decoded:?}"),
                );
                if let DecodedPacket::BatteryReport {
                    percentage,
                    is_charging,
                } = async_decoded
                {
                    Self::record_battery_sample_and_emit(
                        &ctx.battery,
                        &ctx.battery_tx,
                        percentage,
                        is_charging,
                    );
                }
            }
            let next_res = {
                let guard = active.lock().await;
                guard.read_next_packet(DEFAULT_TRANSCEIVE_TIMEOUT_MS).await
            };
            raw_rsp = match next_res {
                Ok(bytes) => bytes,
                Err(err) => {
                    Self::record_recoverable_error_with_ctx(ctx, &err);
                    return Err(err);
                }
            };
        }

        match codec.decode_packet(mode, &raw_rsp) {
            Ok(decoded) => {
                Self::record_packet(
                    &ctx.inspector,
                    PacketDirection::Inbound,
                    mode,
                    Some(frame.command_label.clone()),
                    raw_rsp,
                    ChecksumStatus::Valid,
                    frame.origin,
                    format!("Decoded response: {decoded:?}"),
                );
                match &decoded {
                    DecodedPacket::BatteryReport {
                        percentage,
                        is_charging,
                    } => {
                        Self::record_battery_sample_and_emit(
                            &ctx.battery,
                            &ctx.battery_tx,
                            *percentage,
                            *is_charging,
                        );
                    }
                    DecodedPacket::ConfigSnapshot { data } => {
                        if let Ok(mut guard) = ctx.last_config_snapshot.write() {
                            *guard = Some(data.clone());
                        }
                    }
                    DecodedPacket::ButtonMapSnapshot { data } => {
                        if let Ok(mut guard) = ctx.last_button_snapshot.write() {
                            *guard = Some(data.clone());
                        }
                    }
                    _ => {}
                }
                Ok(CommandOutcome {
                    accepted: true,
                    execution_origin: frame.origin,
                    summary: format!("{} completed", frame.command_label),
                })
            }
            Err(err) => {
                let status = match &err {
                    TransportError::InvalidChecksum { expected, actual } => {
                        ChecksumStatus::Invalid {
                            expected: *expected,
                            actual: *actual,
                        }
                    }
                    _ => ChecksumStatus::NotApplicable,
                };
                Self::record_packet(
                    &ctx.inspector,
                    PacketDirection::Inbound,
                    mode,
                    Some("Unknown".to_string()),
                    raw_rsp,
                    status,
                    frame.origin,
                    err.to_string(),
                );
                Self::record_recoverable_error_with_ctx(ctx, &err);
                Err(err)
            }
        }
    }

    async fn stop_background_tasks(&self) {
        let mut tasks = self.bg_tasks.lock().await;
        for handle in tasks.drain(..) {
            handle.abort();
        }
    }

    fn record_battery_sample_and_emit(
        battery: &Arc<RwLock<BatteryState>>,
        battery_tx: &broadcast::Sender<BatteryStateDto>,
        percentage: u8,
        is_charging: bool,
    ) {
        if let Ok(mut bat) = battery.write() {
            let prev = (bat.status, bat.percentage, bat.is_charging);
            bat.record_sample(percentage, is_charging, now_ms());
            if prev != (bat.status, bat.percentage, bat.is_charging) {
                let _ = battery_tx.send(battery_to_dto(&bat));
            }
        }
    }

    fn notify_error(ctx: &DispatchContext, err: &TransportError) {
        let (severity, title) = match err {
            TransportError::PermissionDenied { .. } => ("error", "Permissao negada no sistema"),
            TransportError::UnimplementedProtocolFeature { .. }
            | TransportError::UnsupportedInMode { .. } => {
                ("warning", "Recurso indisponivel no modo")
            }
            TransportError::Timeout { .. } => ("warning", "Tempo limite de comunicacao"),
            TransportError::InvalidChecksum { .. } | TransportError::MalformedPacket { .. } => {
                ("error", "Falha de integridade de pacote")
            }
            TransportError::NotConnected | TransportError::DeviceNotFound => {
                ("warning", "Dispositivo desconectado")
            }
            TransportError::IoFailure { .. } => ("error", "Erro de I/O recuperavel"),
        };
        let _ = ctx.notification_tx.send(AppNotificationDto {
            severity: severity.to_string(),
            title: title.to_string(),
            message: err.to_string(),
        });
    }

    fn record_recoverable_error_with_ctx(ctx: &DispatchContext, err: &TransportError) {
        if let Ok(mut snap) = ctx.snapshot.write() {
            snap.last_error = Some(err.to_string());
            if matches!(err, TransportError::NotConnected) {
                snap.connection_state = DeviceConnectionState::ErrorPreservingConfig {
                    reason: err.to_string(),
                };
            }
            let _ = ctx
                .session_tx
                .send(DeviceSessionSnapshotDto::from(snap.clone()));
        }
        if matches!(err, TransportError::NotConnected) {
            if let Ok(mut bat) = ctx.battery.write() {
                bat.mark_unavailable();
                let _ = ctx.battery_tx.send(battery_to_dto(&bat));
            }
        }
        Self::notify_error(ctx, err);
    }

    #[allow(clippy::too_many_arguments)]
    fn record_packet(
        inspector: &Option<Arc<dyn PacketInspectorSink>>,
        direction: PacketDirection,
        transport: ConnectionMode,
        command_code: Option<String>,
        raw_bytes: Vec<u8>,
        checksum_status: ChecksumStatus,
        execution_mode: ExecutionOrigin,
        summary: String,
    ) {
        if let Some(sink) = inspector {
            sink.record(PacketInspectionRecord {
                seq_id: 0,
                timestamp_ms: now_ms(),
                direction,
                transport,
                command_code,
                raw_bytes,
                checksum_status,
                execution_mode,
                summary,
            });
        }
    }
}

#[async_trait]
impl DeviceManagerPort for DeviceManager {
    async fn scan_devices(&self) -> Result<Vec<DeviceDescriptor>, TransportError> {
        let candidates = self.candidates.lock().await.clone();
        let mut list = Vec::with_capacity(candidates.len());
        for cand in candidates {
            let guard = cand.lock().await;
            list.push(guard.descriptor().clone());
        }
        list.sort_by_key(|d| {
            (
                u8::from(d.device_id.starts_with("sim://")),
                d.mode.priority_rank(),
            )
        });
        Ok(list)
    }

    async fn connect(&self, device_id: Option<&str>) -> Result<DeviceSnapshot, TransportError> {
        self.stop_background_tasks().await;

        let candidates = self.candidates.lock().await.clone();
        let mut ranked: Vec<(u8, u8, String, SharedTransport)> = Vec::new();
        for cand in candidates {
            let guard = cand.lock().await;
            let desc = guard.descriptor();
            ranked.push((
                u8::from(desc.device_id.starts_with("sim://")),
                desc.mode.priority_rank(),
                desc.device_id.clone(),
                Arc::clone(&cand),
            ));
        }
        ranked.sort_by_key(|(is_sim, rank, _, _)| (*is_sim, *rank));

        let selected = match device_id {
            Some(wanted) => ranked
                .into_iter()
                .find(|(_, _, id, _)| id == wanted)
                .map(|(_, _, _, c)| c)
                .ok_or(TransportError::DeviceNotFound)?,
            None => ranked
                .into_iter()
                .next()
                .map(|(_, _, _, c)| c)
                .ok_or(TransportError::DeviceNotFound)?,
        };

        let ctx = self.dispatch_context();
        let (descriptor, mut notif_rx) = {
            let mut guard = selected.lock().await;
            if let Err(err) = guard.open().await {
                Self::record_recoverable_error_with_ctx(&ctx, &err);
                return Err(err);
            }
            (guard.descriptor().clone(), guard.subscribe_notifications())
        };

        let conn_state = if descriptor.capabilities.has_write_control() {
            DeviceConnectionState::ConnectedControllable
        } else {
            DeviceConnectionState::ConnectedReadOnly
        };

        let snap = DeviceSnapshot {
            descriptor: Some(descriptor.clone()),
            connection_state: conn_state.clone(),
            last_error: None,
        };

        *self.active.lock().await = Some(Arc::clone(&selected));
        if let Ok(mut s) = self.snapshot.write() {
            *s = snap.clone();
        }
        let _ = self
            .session_tx
            .send(DeviceSessionSnapshotDto::from(snap.clone()));

        if conn_state == DeviceConnectionState::ConnectedReadOnly {
            self.emit_notification(
                "warning",
                "Modo somente leitura (BLE)",
                "O transporte selecionado nao oferece canal proprietario de escrita; ajustes de configuracao ficam bloqueados.",
            );
        } else {
            let origin_label = if matches!(descriptor.capabilities.dpi_stages, SupportLevel::Proven)
            {
                "hardware"
            } else {
                "simulacao"
            };
            self.emit_notification(
                "info",
                "Dispositivo conectado",
                format!(
                    "Conectado via {} (modo {origin_label}).",
                    descriptor.product_name
                ),
            );
        }

        // Initial battery state stays WaitingInitialReading unless telemetry unsupported.
        if let Ok(mut bat) = self.battery.write() {
            *bat = BatteryState::new();
            if matches!(
                descriptor.capabilities.battery_telemetry,
                SupportLevel::Unimplemented
            ) {
                bat.mark_unsupported();
            }
            let _ = self.battery_tx.send(battery_to_dto(&bat));
        }

        // Non-destructive initial sync state (`data-model.md §2.2`): never overwrites local/hardware silently.
        if let Ok(mut guard) = self.last_config_snapshot.write() {
            *guard = None;
        }
        if let Ok(mut guard) = self.last_button_snapshot.write() {
            *guard = None;
        }
        let new_sync = match descriptor.capabilities.read_device_config {
            SupportLevel::Proven | SupportLevel::Simulated => SyncStatus::Diverged,
            SupportLevel::Unimplemented => SyncStatus::UnverifiedHardwareState,
        };
        self.set_sync_status(new_sync);

        // On real hardware, fetch initial config (`0x0E`), button map (`0x08`), and battery (`0x30`).
        if !descriptor.device_id.starts_with("sim://") {
            let init_ctx = self.dispatch_context();
            if !matches!(
                descriptor.capabilities.read_device_config,
                SupportLevel::Unimplemented
            ) {
                let _ =
                    Self::execute_command_inner(&init_ctx, &selected, ProtocolCommand::ReadConfig)
                        .await;
            }
            if !matches!(
                descriptor.capabilities.button_mapping,
                SupportLevel::Unimplemented
            ) {
                let _ =
                    Self::execute_command_inner(&init_ctx, &selected, ProtocolCommand::ReadButtons)
                        .await;
            }
            if !matches!(
                descriptor.capabilities.battery_telemetry,
                SupportLevel::Unimplemented
            ) {
                let _ = Self::execute_command_inner(
                    &init_ctx,
                    &selected,
                    ProtocolCommand::QueryBattery,
                )
                .await;
            }
        }

        // Spawn non-blocking notification receiver task updating battery & inspector.
        let mode = descriptor.mode;
        let notif_device_id = descriptor.device_id.clone();
        let notif_ctx = self.dispatch_context();
        let origin = if matches!(
            descriptor.capabilities.battery_telemetry,
            SupportLevel::Proven
        ) {
            ExecutionOrigin::RealHardware
        } else {
            ExecutionOrigin::Simulated
        };
        let notif_handle = tokio::spawn(async move {
            while let Ok(bytes) = notif_rx.recv().await {
                match notif_ctx
                    .codec_for(&notif_device_id)
                    .decode_packet(mode, &bytes)
                {
                    Ok(decoded) => {
                        Self::record_packet(
                            &notif_ctx.inspector,
                            PacketDirection::Inbound,
                            mode,
                            Some("Notification".to_string()),
                            bytes,
                            ChecksumStatus::Valid,
                            origin,
                            format!("Async notification: {decoded:?}"),
                        );
                        if let DecodedPacket::BatteryReport {
                            percentage,
                            is_charging,
                        } = decoded
                        {
                            Self::record_battery_sample_and_emit(
                                &notif_ctx.battery,
                                &notif_ctx.battery_tx,
                                percentage,
                                is_charging,
                            );
                        }
                    }
                    Err(err) => {
                        let status = match &err {
                            TransportError::InvalidChecksum { expected, actual } => {
                                ChecksumStatus::Invalid {
                                    expected: *expected,
                                    actual: *actual,
                                }
                            }
                            _ => ChecksumStatus::NotApplicable,
                        };
                        Self::record_packet(
                            &notif_ctx.inspector,
                            PacketDirection::Inbound,
                            mode,
                            Some("Unknown".to_string()),
                            bytes,
                            status,
                            origin,
                            err.to_string(),
                        );
                    }
                }
            }
        });

        let mut tasks = self.bg_tasks.lock().await;
        tasks.push(notif_handle);

        // Spawn provisional periodic non-blocking battery poll (`5–10 s` interval) when supported.
        if !matches!(
            descriptor.capabilities.battery_telemetry,
            SupportLevel::Unimplemented
        ) {
            let poll_ctx = self.dispatch_context();
            let poll_transport = Arc::clone(&selected);
            let poll_cadence = self.poll_interval;
            let poll_handle = tokio::spawn(async move {
                loop {
                    tokio::time::sleep(poll_cadence).await;
                    let res = Self::execute_command_inner(
                        &poll_ctx,
                        &poll_transport,
                        ProtocolCommand::QueryBattery,
                    )
                    .await;
                    if matches!(res, Err(TransportError::NotConnected)) {
                        break;
                    }
                }
            });
            tasks.push(poll_handle);
        }

        Ok(snap)
    }

    async fn disconnect(&self) -> Result<(), TransportError> {
        self.stop_background_tasks().await;
        if let Some(active) = self.active.lock().await.take() {
            let mut guard = active.lock().await;
            guard.close().await?;
        }
        if let Ok(mut snap) = self.snapshot.write() {
            snap.descriptor = None;
            snap.connection_state = DeviceConnectionState::Disconnected;
            snap.last_error = None;
            let _ = self
                .session_tx
                .send(DeviceSessionSnapshotDto::from(snap.clone()));
        }
        if let Ok(mut bat) = self.battery.write() {
            bat.mark_unavailable();
            let _ = self.battery_tx.send(battery_to_dto(&bat));
        }
        if let Ok(mut guard) = self.last_config_snapshot.write() {
            *guard = None;
        }
        if let Ok(mut guard) = self.last_button_snapshot.write() {
            *guard = None;
        }
        self.set_sync_status(SyncStatus::LocalOnly);
        self.emit_notification(
            "info",
            "Dispositivo desconectado",
            "Sessao encerrada; configuracoes locais preservadas.",
        );
        Ok(())
    }

    fn current_snapshot(&self) -> DeviceSnapshot {
        self.snapshot.read().map(|g| g.clone()).unwrap_or_default()
    }

    async fn dispatch_raw(
        &self,
        feature: FeatureId,
        frame: &[u8],
    ) -> Result<CommandOutcome, TransportError> {
        let active = self
            .active
            .lock()
            .await
            .clone()
            .ok_or(TransportError::NotConnected)?;
        let guard = active.lock().await;
        let mode = guard.descriptor().mode;
        let support = guard.capabilities().support_for(feature);
        if matches!(support, SupportLevel::Unimplemented) {
            return Err(TransportError::UnimplementedProtocolFeature { feature });
        }
        let origin = match support {
            SupportLevel::Proven => ExecutionOrigin::RealHardware,
            SupportLevel::Simulated => ExecutionOrigin::Simulated,
            SupportLevel::Unimplemented => unreachable!(),
        };
        Self::record_packet(
            &self.inspector,
            PacketDirection::Outbound,
            mode,
            Some(format!("Raw:{feature:?}")),
            frame.to_vec(),
            ChecksumStatus::NotApplicable,
            origin,
            format!("Sent raw {feature:?}"),
        );
        let rsp = guard
            .transceive(frame, DEFAULT_TRANSCEIVE_TIMEOUT_MS)
            .await?;
        Self::record_packet(
            &self.inspector,
            PacketDirection::Inbound,
            mode,
            Some(format!("Raw:{feature:?}")),
            rsp,
            ChecksumStatus::NotApplicable,
            origin,
            format!("Raw response for {feature:?}"),
        );
        Ok(CommandOutcome {
            accepted: true,
            execution_origin: origin,
            summary: format!("Raw dispatch for {feature:?} in {mode:?} succeeded"),
        })
    }
}
