use rs7_app::inspector::{format_hex, to_inspector_dto, PacketInspector};
use rs7_domain::{ConnectionMode, ExecutionOrigin};
use rs7_transport::{ChecksumStatus, PacketDirection, PacketInspectionRecord, PacketInspectorSink};

#[test]
fn packet_inspector_records_valid_invalid_real_and_simulated_entries() {
    let inspector = PacketInspector::new(3);
    let mut rx = inspector.subscribe();

    inspector.log_frame(
        100,
        PacketDirection::Outbound,
        ConnectionMode::UsbWired,
        Some("SetDpi".to_string()),
        vec![0x5A, 0x03, 0x00],
        ChecksumStatus::Valid,
        ExecutionOrigin::Simulated,
        "Simulated outbound DPI packet",
    );

    inspector.log_frame(
        200,
        PacketDirection::Inbound,
        ConnectionMode::Wireless24Ghz,
        Some("Unknown".to_string()),
        vec![0xAA, 0xBB],
        ChecksumStatus::Invalid {
            expected: 0x1122,
            actual: 0x3344,
        },
        ExecutionOrigin::RealHardware,
        "Corrupted checksum rejected",
    );

    let recent = inspector.list_recent(10);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].seq_id, 1);
    assert_eq!(recent[0].execution_mode, ExecutionOrigin::Simulated);
    assert_eq!(recent[1].seq_id, 2);
    assert_eq!(recent[1].execution_mode, ExecutionOrigin::RealHardware);
    assert_eq!(
        recent[1].checksum_status,
        ChecksumStatus::Invalid {
            expected: 0x1122,
            actual: 0x3344
        }
    );

    let live_dto = rx.try_recv().expect("live broadcast emitted");
    assert_eq!(live_dto.raw_bytes_hex, "5A 03 00");
    assert_eq!(format_hex(&[0x0A, 0xFF]), "0A FF");

    let dto2 = to_inspector_dto(&recent[1]);
    assert_eq!(dto2.command_code.as_deref(), Some("Unknown"));

    // Ring buffer capacity eviction check (capacity = 3)
    inspector.record(PacketInspectionRecord {
        seq_id: 0,
        timestamp_ms: 300,
        direction: PacketDirection::Inbound,
        transport: ConnectionMode::UsbWired,
        command_code: None,
        raw_bytes: vec![0x01],
        checksum_status: ChecksumStatus::NotApplicable,
        execution_mode: ExecutionOrigin::Simulated,
        summary: "Third".to_string(),
    });
    inspector.record(PacketInspectionRecord {
        seq_id: 0,
        timestamp_ms: 400,
        direction: PacketDirection::Inbound,
        transport: ConnectionMode::UsbWired,
        command_code: None,
        raw_bytes: vec![0x02],
        checksum_status: ChecksumStatus::Valid,
        execution_mode: ExecutionOrigin::Simulated,
        summary: "Fourth".to_string(),
    });

    let capped = inspector.list_recent(10);
    assert_eq!(capped.len(), 3);
    assert_eq!(capped[0].seq_id, 2);
    assert_eq!(capped[2].seq_id, 4);

    inspector.clear();
    assert!(inspector.list_recent(10).is_empty());
}
