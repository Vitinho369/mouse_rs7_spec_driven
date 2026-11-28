//! Pure protocol codec, checksum strategy, and capability matrix for Mouse RS7 Controller.

pub mod capabilities;
pub mod sim_codec;
pub mod traits;

pub use capabilities::{ensure_supported, ProtocolCapabilityMatrix};
pub use sim_codec::{SimulatedProtocolCodec, XorSum16Checksum};
pub use traits::{ChecksumStrategy, DecodedPacket, EncodedFrame, ProtocolCodec, ProtocolCommand};
