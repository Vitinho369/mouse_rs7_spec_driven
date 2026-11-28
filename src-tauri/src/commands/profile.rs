use rs7_app::{ApiResponse, AppSessionStateDto, DeviceProfileDto};
use serde::Serialize;
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::ManagedService;

/// Response payload for `export_profile`.
#[derive(Debug, Clone, Serialize)]
pub struct ExportProfileOutcomeDto {
    /// Filesystem path written.
    pub exported_path: String,
}

/// Exports the active profile to JSON (`xml` returns `UNIMPLEMENTED_IN_MODE` pending `T060`).
#[tauri::command(rename_all = "snake_case")]
pub async fn export_profile(
    service: State<'_, ManagedService>,
    format: String,
    target_path: String,
) -> IpcResult<ExportProfileOutcomeDto> {
    into_response(
        service
            .0
            .export_profile(&format, &target_path)
            .await
            .map(|exported_path| ExportProfileOutcomeDto { exported_path }),
    )
}

/// Imports and validates a JSON profile non-destructively (`xml` awaits `T060`).
#[tauri::command(rename_all = "snake_case")]
pub async fn import_profile(
    service: State<'_, ManagedService>,
    format: String,
    source_path: String,
) -> IpcResult<DeviceProfileDto> {
    into_response(service.0.import_profile(&format, &source_path).await)
}

/// Executes factory reset (`SC-010`) with explicit confirmation, or blocks when `Unimplemented`.
#[tauri::command(rename_all = "snake_case")]
pub async fn restore_factory_defaults(
    service: State<'_, ManagedService>,
    confirmed: bool,
) -> IpcResult<DeviceProfileDto> {
    into_response(service.0.restore_factory_defaults(confirmed).await)
}

/// Reconciles `Diverged` status by explicitly confirming keeping local configuration.
#[tauri::command(rename_all = "snake_case")]
pub async fn reconcile_keep_local(
    service: State<'_, ManagedService>,
) -> IpcResult<AppSessionStateDto> {
    Ok(ApiResponse::ok(service.0.reconcile_keep_local().await))
}

/// Updates pending UI edits flag (`Aplicar` indicator).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_pending_changes(
    service: State<'_, ManagedService>,
    pending: bool,
) -> IpcResult<bool> {
    service.0.set_pending_changes(pending).await;
    Ok(ApiResponse::ok(pending))
}
