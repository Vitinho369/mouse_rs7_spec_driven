use rs7_app::{
    ApiErrorCode, ApiResponse, AppSessionStateDto, DeviceDescriptorDto, DeviceSessionSnapshotDto,
    SimulationFaultDto,
};
use serde::Serialize;
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::{ManagedService, SimulationRegistry};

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
    into_response(service.0.scan_devices(include_simulated).await)
}

/// Connects to a specific `device_id` or picks highest-priority transport (`USB > 2.4G > BLE`) (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn connect_device(
    service: State<'_, ManagedService>,
    device_id: Option<String>,
) -> IpcResult<DeviceSessionSnapshotDto> {
    into_response(service.0.connect_device(device_id.as_deref()).await)
}

/// Disconnects active transport while preserving local configuration (`T035`).
#[tauri::command(rename_all = "snake_case")]
pub async fn disconnect_device(
    service: State<'_, ManagedService>,
) -> IpcResult<DisconnectOutcomeDto> {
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
