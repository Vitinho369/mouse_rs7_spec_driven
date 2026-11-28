pub mod buttons;
pub mod device;
pub mod inspector;
pub mod macros;
pub mod performance;
pub mod profile;

use rs7_app::{ApiErrorDto, ApiResponse};

/// Canonical Tauri async IPC return type wrapping `ApiResponse<T>`.
pub type IpcResult<T> = Result<ApiResponse<T>, String>;

/// Maps a service `Result` into the canonical `IpcResult<T>` envelope.
pub fn into_response<T>(res: Result<T, ApiErrorDto>) -> IpcResult<T> {
    let envelope = match res {
        Ok(data) => ApiResponse::ok(data),
        Err(err) => ApiResponse {
            ok: false,
            data: None,
            error: Some(err),
        },
    };
    Ok(envelope)
}
