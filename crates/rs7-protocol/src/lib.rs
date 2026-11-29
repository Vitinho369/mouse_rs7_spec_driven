//! Pure protocol codec, checksum strategy, and capability matrix for Mouse RS7 Controller.

pub mod capabilities;
pub mod rs7_buttons;
pub mod rs7_checksum;
pub mod rs7_codec;
pub mod sim_codec;
pub mod traits;

pub use capabilities::{ensure_supported, ProtocolCapabilityMatrix};
pub use rs7_buttons::{
    decode_rs7_button_action, encode_rs7_button_action, hid_slot_to_physical_id,
    parse_rs7_button_snapshot, physical_id_to_hid_slot, RS7_BUTTON_BLOCK_LEN,
    RS7_DEFAULT_BUTTON_BLOCK,
};
pub use rs7_checksum::{
    Rs7ChecksumStrategy, RS7_DEVICE_MAGIC, RS7_HOST_MAGIC, RS7_INBOUND_REPORT_LEN,
    RS7_OUTBOUND_REPORT_LEN,
};
pub use rs7_codec::{
    hz_to_rs7_rate_code, parse_rs7_config_snapshot, rs7_rate_code_to_hz, Rs7HardwareConfig,
    Rs7ProtocolCodec,
};
pub use sim_codec::{SimulatedProtocolCodec, XorSum16Checksum};
pub use traits::{ChecksumStrategy, DecodedPacket, EncodedFrame, ProtocolCodec, ProtocolCommand};
