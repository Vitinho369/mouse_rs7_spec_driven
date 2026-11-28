use rs7_app::{ApplyOutcomeDto, DpiConfigurationDto, PerformanceSettingsDto};
use tauri::State;

use crate::commands::{into_response, IpcResult};
use crate::ManagedService;

/// Applies validated DPI stages (`1..=6`, `50..=26000` step `50`) to active transport (`T042`).
#[tauri::command(rename_all = "snake_case")]
pub async fn apply_dpi_config(
    service: State<'_, ManagedService>,
    config: DpiConfigurationDto,
) -> IpcResult<ApplyOutcomeDto> {
    into_response(service.0.apply_dpi_config(config).await)
}

/// Applies validated polling rate, LOD, sensor toggles, and debounce (`T042`).
#[tauri::command(rename_all = "snake_case")]
pub async fn apply_performance_config(
    service: State<'_, ManagedService>,
    settings: PerformanceSettingsDto,
) -> IpcResult<ApplyOutcomeDto> {
    into_response(service.0.apply_performance_config(settings).await)
}
