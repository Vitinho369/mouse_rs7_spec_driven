use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

use rs7_domain::{ConnectionMode, ExecutionOrigin};
use rs7_transport::{ChecksumStatus, PacketDirection, PacketInspectionRecord, PacketInspectorSink};
use tokio::sync::broadcast;

use crate::ipc::PacketInspectionEntryDto;

/// Default bounded history size for the packet inspector ring buffer.
pub const DEFAULT_INSPECTOR_CAPACITY: usize = 500;

/// Domain/application packet inspection entry (`data-model.md §1.9`).
pub type PacketInspectionEntry = PacketInspectionRecord;

/// Formats raw packet bytes as uppercase space-separated hex pairs.
#[must_use]
pub fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Converts a `PacketInspectionEntry` into its IPC DTO representation.
#[must_use]
pub fn to_inspector_dto(entry: &PacketInspectionEntry) -> PacketInspectionEntryDto {
    PacketInspectionEntryDto {
        seq_id: entry.seq_id,
        timestamp_ms: entry.timestamp_ms,
        direction: entry.direction,
        transport: entry.transport,
        command_code: entry.command_code.clone(),
        raw_bytes_hex: format_hex(&entry.raw_bytes),
        checksum_status: entry.checksum_status.clone(),
        execution_mode: entry.execution_mode,
        summary: entry.summary.clone(),
    }
}

/// Thread-safe bounded ring-buffer packet inspector implementing `PacketInspectorSink` (RF11).
pub struct PacketInspector {
    capacity: usize,
    next_seq: AtomicU64,
    entries: RwLock<VecDeque<PacketInspectionEntry>>,
    tx: broadcast::Sender<PacketInspectionEntryDto>,
}

impl Default for PacketInspector {
    fn default() -> Self {
        Self::new(DEFAULT_INSPECTOR_CAPACITY)
    }
}

impl PacketInspector {
    /// Creates a new `PacketInspector` retaining up to `capacity` entries.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(128);
        Self {
            capacity: capacity.max(1),
            next_seq: AtomicU64::new(1),
            entries: RwLock::new(VecDeque::with_capacity(capacity.max(1))),
            tx,
        }
    }

    /// Subscribes to live packet inspection DTOs for `protocol://packet-logged`.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<PacketInspectionEntryDto> {
        self.tx.subscribe()
    }

    /// Helper to construct and record a `PacketInspectionEntry` with an auto-incremented `seq_id`.
    #[allow(clippy::too_many_arguments)]
    pub fn log_frame(
        &self,
        timestamp_ms: u64,
        direction: PacketDirection,
        transport: ConnectionMode,
        command_code: Option<String>,
        raw_bytes: Vec<u8>,
        checksum_status: ChecksumStatus,
        execution_mode: ExecutionOrigin,
        summary: impl Into<String>,
    ) -> PacketInspectionEntry {
        let seq_id = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let entry = PacketInspectionEntry {
            seq_id,
            timestamp_ms,
            direction,
            transport,
            command_code,
            raw_bytes,
            checksum_status,
            execution_mode,
            summary: summary.into(),
        };
        self.record(entry.clone());
        entry
    }
}

impl PacketInspectorSink for PacketInspector {
    fn record(&self, mut entry: PacketInspectionEntry) {
        if entry.seq_id == 0 {
            entry.seq_id = self.next_seq.fetch_add(1, Ordering::Relaxed);
        }
        let dto = to_inspector_dto(&entry);
        if let Ok(mut guard) = self.entries.write() {
            while guard.len() >= self.capacity {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
        let _ = self.tx.send(dto);
    }

    fn list_recent(&self, limit: usize) -> Vec<PacketInspectionEntry> {
        self.entries
            .read()
            .map(|guard| {
                let len = guard.len();
                let skip = len.saturating_sub(limit);
                guard.iter().skip(skip).cloned().collect()
            })
            .unwrap_or_default()
    }

    fn clear(&self) {
        if let Ok(mut guard) = self.entries.write() {
            guard.clear();
        }
    }
}
