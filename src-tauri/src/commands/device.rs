use std::sync::Arc;

use rs7_app::{
    ApiErrorCode, ApiResponse, AppSessionStateDto, DeviceDescriptorDto, DeviceSessionSnapshotDto,
    SimulationFaultDto,
};
use serde::Serialize;
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::{AutoConnectState, ManagedService, SimulationRegistry};

/// Response payload for `disconnect_device`.
#[derive(Debug, Clone, Serialize)]
pub struct DisconnectOutcomeDto {
    /// Confirms disconnection completed.
    pub disconnected: bool,
}

/// Response payload for `set_simulation_fault`.
#[derive(Debug, Clone, Serialize)]
pub struct FaultOutcomeDto {
    /// Confirms fault configuration was updated.
    pub active: bool,
}

/// Scans registered HID/BLE/Simulated device transports (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn scan_devices(
    service: State<'_, ManagedService>,
    include_simulated: bool,
) -> IpcResult<Vec<DeviceDescriptorDto>> {
    let caps = rs7_protocol::ProtocolCapabilityMatrix::rs7_verified_24g().wireless_24g;
    if let Ok(real_transports) = rs7_adapter_hid::discover_rs7_transports(&caps) {
        service
            .0
            .device_manager()
            .refresh_real_transports(real_transports)
            .await;
    }
    into_response(service.0.scan_devices(include_simulated).await)
}

/// Connects to a specific `device_id` or picks highest-priority transport (`Hardware > USB > 2.4G > BLE`) (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn connect_device(
    service: State<'_, ManagedService>,
    auto_connect: State<'_, Arc<AutoConnectState>>,
    device_id: Option<String>,
) -> IpcResult<DeviceSessionSnapshotDto> {
    auto_connect.set_suppressed(false).await;
    into_response(service.0.connect_device(device_id.as_deref()).await)
}

/// Disconnects active transport while preserving local configuration (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn disconnect_device(
    service: State<'_, ManagedService>,
    auto_connect: State<'_, Arc<AutoConnectState>>,
) -> IpcResult<DisconnectOutcomeDto> {
    auto_connect.set_suppressed(true).await;
    into_response(
        service
            .0
            .disconnect_device()
            .await
            .map(|()| DisconnectOutcomeDto { disconnected: true }),
    )
}

/// Returns combined session, battery, profile, and sync state (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_session_state(
    service: State<'_, ManagedService>,
) -> IpcResult<AppSessionStateDto> {
    Ok(ApiResponse::ok(service.0.session_state().await))
}

/// Configures simulated transport fault injection (`Timeout`, `Disconnected`, `InvalidChecksumResponse`, `IoFailure`).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_simulation_fault(
    service: State<'_, ManagedService>,
    registry: State<'_, SimulationRegistry>,
    fault: SimulationFaultDto,
) -> IpcResult<FaultOutcomeDto> {
    match registry.apply_fault(&fault) {
        Ok(desc) => {
            service
                .0
                .device_manager()
                .emit_notification("info", "Falha simulada atualizada", desc);
            Ok(ApiResponse::ok(FaultOutcomeDto { active: true }))
        }
        Err(msg) => Ok(ApiResponse::err(ApiErrorCode::ValidationError, msg)),
    }
}
