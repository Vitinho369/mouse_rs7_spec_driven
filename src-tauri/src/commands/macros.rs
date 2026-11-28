use rs7_app::{ApiResponse, ApplyOutcomeDto, MacroDefinitionDto};
use serde::Serialize;
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::ManagedService;

/// Response payload for `delete_macro`.
#[derive(Debug, Clone, Serialize)]
pub struct DeleteMacroOutcomeDto {
    /// Confirms deletion succeeded.
    pub deleted: bool,
}

/// Lists all locally managed macros (`<= 32`) (`T054`).
#[tauri::command(rename_all = "snake_case")]
pub async fn list_macros(service: State<'_, ManagedService>) -> IpcResult<Vec<MacroDefinitionDto>> {
    Ok(ApiResponse::ok(service.0.list_macros().await))
}

/// Validates and stores a macro definition (`T054`).
#[tauri::command(rename_all = "snake_case")]
pub async fn save_macro(
    service: State<'_, ManagedService>,
    macro_def: MacroDefinitionDto,
) -> IpcResult<MacroDefinitionDto> {
    into_response(service.0.save_macro(macro_def).await)
}

/// Deletes a macro when not referenced by any button slot (`T054`).
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_macro(
    service: State<'_, ManagedService>,
    macro_id: String,
) -> IpcResult<DeleteMacroOutcomeDto> {
    into_response(
        service
            .0
            .delete_macro(&macro_id)
            .await
            .map(|()| DeleteMacroOutcomeDto { deleted: true }),
    )
}

/// Executes a macro on the active transport (`T054`).
#[tauri::command(rename_all = "snake_case")]
pub async fn execute_macro(
    service: State<'_, ManagedService>,
    macro_id: String,
) -> IpcResult<ApplyOutcomeDto> {
    into_response(service.0.execute_macro(&macro_id).await)
}
