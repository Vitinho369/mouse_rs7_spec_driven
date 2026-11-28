use rs7_app::{ApiResponse, PacketInspectionEntryDto};
use serde::Serialize;
use tauri::State;

use crate::commands::IpcResult;
use crate::ManagedService;

/// Response payload for `clear_packet_log`.
#[derive(Debug, Clone, Serialize)]
pub struct ClearLogOutcomeDto {
    /// Confirms ring buffer cleared.
    pub cleared: bool,
}

/// Returns captured protocol packets in chronological order (`T065`).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_packet_log(
    service: State<'_, ManagedService>,
    limit: Option<usize>,
) -> IpcResult<Vec<PacketInspectionEntryDto>> {
    Ok(ApiResponse::ok(service.0.get_packet_log(limit)))
}

/// Clears captured packet inspector history (`T065`).
#[tauri::command(rename_all = "snake_case")]
pub async fn clear_packet_log(service: State<'_, ManagedService>) -> IpcResult<ClearLogOutcomeDto> {
    service.0.clear_packet_log();
    Ok(ApiResponse::ok(ClearLogOutcomeDto { cleared: true }))
}
