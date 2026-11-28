//! Hardware-agnostic transport traits and inspection sinks for Mouse RS7 Controller.

pub mod traits;

pub use traits::{
    ChecksumStatus, CommandOutcome, DeviceConnectionState, DeviceManagerPort, DeviceSnapshot,
    DeviceTransport, NotificationReceiver, PacketDirection, PacketInspectionRecord,
    PacketInspectorSink,
};
