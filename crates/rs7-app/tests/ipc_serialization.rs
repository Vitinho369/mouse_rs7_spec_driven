use rs7_app::{
    ApiErrorCode, ApiErrorDto, ApiResponse, ApplicationService, BatteryReadStatusDto,
    BatteryStateDto, SyncStatusDto,
};
use rs7_domain::{ConnectionMode, DomainError, FeatureId, TransportError};
use rs7_protocol::SimulatedProtocolCodec;
use std::sync::Arc;

#[test]
fn api_response_serializes_all_recoverable_error_codes() {
    let errors = [
        (
            TransportError::UnimplementedProtocolFeature {
                feature: FeatureId::FactoryReset,
            },
            ApiErrorCode::UnimplementedInMode,
        ),
        (
            TransportError::InvalidChecksum {
                expected: 0x0001,
                actual: 0x0002,
            },
            ApiErrorCode::ChecksumMismatch,
        ),
        (
            TransportError::Timeout {
                operation: "transceive".to_string(),
            },
            ApiErrorCode::CommunicationTimeout,
        ),
        (
            TransportError::PermissionDenied {
                os_hint: "udev rule required".to_string(),
            },
            ApiErrorCode::PermissionDenied,
        ),
        (TransportError::NotConnected, ApiErrorCode::NotConnected),
        (
            TransportError::IoFailure {
                detail: "broken pipe".to_string(),
            },
            ApiErrorCode::IoFailure,
        ),
        (
            TransportError::UnsupportedInMode {
                feature: FeatureId::DpiStages,
                mode: ConnectionMode::BluetoothLe,
            },
            ApiErrorCode::UnimplementedInMode,
        ),
    ];

    for (err, expected_code) in errors {
        let dto = ApiErrorDto::from(&err);
        assert_eq!(dto.code, expected_code);
        assert!(dto.recoverable);
        assert!(dto.preserved_local_state);

        let resp: ApiResponse<()> = ApiResponse::err(dto.code, dto.message);
        let json = serde_json::to_string(&resp).expect("serialize error response");
        let back: ApiResponse<()> =
            serde_json::from_str(&json).expect("deserialize error response");
        assert!(!back.ok);
        assert_eq!(back.error.expect("error present").code, expected_code);
    }

    let dom_dto = ApiErrorDto::from(&DomainError::PrimaryButtonProtected);
    assert_eq!(dom_dto.code, ApiErrorCode::ValidationError);
}

#[tokio::test]
async fn application_service_initializes_safely_without_hardware() {
    let svc = ApplicationService::new(Arc::new(SimulatedProtocolCodec::default()), None);
    let battery: BatteryStateDto = svc.battery_state().await;
    assert_eq!(battery.status, BatteryReadStatusDto::WaitingInitialReading);
    assert_eq!(battery.percentage, None);
    assert_eq!(svc.sync_status().await, SyncStatusDto::LocalOnly);
    assert!(!svc.has_pending_changes().await);
    assert_eq!(
        svc.require_transport().await.err(),
        Some(TransportError::NotConnected)
    );
}
