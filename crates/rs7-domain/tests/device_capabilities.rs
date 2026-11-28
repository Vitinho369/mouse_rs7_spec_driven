use rs7_domain::{
    ConnectionMode, DeviceDescriptor, DomainError, FeatureId, SupportLevel, TransportCapabilities,
    TransportError,
};

#[test]
fn transport_capabilities_default_to_unimplemented() {
    let caps = TransportCapabilities::default();

    let all_features = [
        FeatureId::BatteryTelemetry,
        FeatureId::ReadDeviceConfig,
        FeatureId::DpiStages,
        FeatureId::PollingRate,
        FeatureId::SensorSettings,
        FeatureId::Debounce,
        FeatureId::ButtonMapping,
        FeatureId::MacroStorage,
        FeatureId::MacroExecution,
        FeatureId::FactoryReset,
    ];

    for feature in all_features {
        assert_eq!(caps.support_for(feature), SupportLevel::Unimplemented);
    }
    assert!(!caps.has_write_control());
}

#[test]
fn simulated_capabilities_expose_write_control() {
    let caps = TransportCapabilities::all_simulated();
    assert_eq!(
        caps.support_for(FeatureId::DpiStages),
        SupportLevel::Simulated
    );
    assert_eq!(
        caps.support_for(FeatureId::FactoryReset),
        SupportLevel::Simulated
    );
    assert!(caps.has_write_control());
}

#[test]
fn connection_mode_priority_matches_usb_over_24g_over_ble() {
    assert!(
        ConnectionMode::UsbWired.priority_rank() < ConnectionMode::Wireless24Ghz.priority_rank()
    );
    assert!(
        ConnectionMode::Wireless24Ghz.priority_rank() < ConnectionMode::BluetoothLe.priority_rank()
    );
}

#[test]
fn device_descriptor_preserves_unverified_firmware_and_errors_display_deterministically() {
    let desc = DeviceDescriptor {
        device_id: "sim://rs7-usb-0".to_string(),
        mode: ConnectionMode::UsbWired,
        vendor_id: 0xA8A4,
        product_id: 0x2255,
        product_name: "Mouse RS7 (Simulated)".to_string(),
        firmware_version: None,
        capabilities: TransportCapabilities::all_unimplemented(),
    };

    assert_eq!(desc.firmware_version, None);
    assert!(!desc.capabilities.has_write_control());

    let err = TransportError::InvalidChecksum {
        expected: 0x1234,
        actual: 0xABCD,
    };
    assert!(err.to_string().contains("0x1234"));
    assert!(err.to_string().contains("0xABCD"));

    let dom_err = DomainError::PrimaryButtonProtected;
    assert!(dom_err.to_string().contains("PrimaryClick"));
}
