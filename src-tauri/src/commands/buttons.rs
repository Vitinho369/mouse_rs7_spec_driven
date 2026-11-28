use rs7_app::{ApplyOutcomeDto, ButtonMappingDto};
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::ManagedService;

/// Validates and applies 8-button mappings protecting `PrimaryClick` (`T048`).
#[tauri::command(rename_all = "snake_case")]
pub async fn apply_button_mappings(
    service: State<'_, ManagedService>,
    mapping: ButtonMappingDto,
) -> IpcResult<ApplyOutcomeDto> {
    into_response(service.0.apply_button_mappings(mapping).await)
}
