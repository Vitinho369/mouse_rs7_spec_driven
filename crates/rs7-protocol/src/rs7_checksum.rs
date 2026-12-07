use rs7_domain::TransportError;

use crate::traits::ChecksumStrategy;

/// Host-to-device framing magic byte (`frame[1]` when `frame[0]` is HID Report ID `0x00`).
pub const RS7_HOST_MAGIC: u8 = 0x55;

/// Device-to-host framing magic byte (`packet[0]`).
pub const RS7_DEVICE_MAGIC: u8 = 0xAA;

/// Standard 64-byte HID Input Report length for Mouse RS7 2.4 GHz (`A8A5:2255`).
pub const RS7_INBOUND_REPORT_LEN: usize = 64;

/// Standard 65-byte HID Output Report buffer length (`0x00` Report ID + 64-byte payload).
pub const RS7_OUTBOUND_REPORT_LEN: usize = 65;

/// Checksum strategy for the proven Mouse RS7 2.4 GHz (`A8A5:2255`) protocol.
///
/// Uses an 8-bit modular sum (`wrapping_add` over payload bytes) carried in
/// `frame[4]` (outbound 65-byte buffer) and `packet[3]` (inbound 64-byte report).
#[derive(Debug, Clone, Copy, Default)]
pub struct Rs7ChecksumStrategy;

impl Rs7ChecksumStrategy {
    /// Computes the 8-bit wrapping modular sum over `bytes`.
    #[must_use]
    pub fn modular_sum_u8(bytes: &[u8]) -> u8 {
        bytes.iter().fold(0_u8, |acc, &b| acc.wrapping_add(b))
    }
}

impl ChecksumStrategy for Rs7ChecksumStrategy {
    fn compute(&self, payload_without_checksum: &[u8]) -> u16 {
        u16::from(Self::modular_sum_u8(payload_without_checksum))
    }

    fn verify(&self, full_packet: &[u8]) -> Result<(), TransportError> {
        if full_packet.len() == RS7_OUTBOUND_REPORT_LEN && full_packet[0] == 0x00 {
            if full_packet[1] != RS7_HOST_MAGIC {
                return Err(TransportError::MalformedPacket {
                    reason: format!(
                        "unexpected RS7 host magic 0x{:02X} (expected 0x{RS7_HOST_MAGIC:02X})",
                        full_packet[1]
                    ),
                });
            }
            let expected = u16::from(Self::modular_sum_u8(&full_packet[5..]));
            let actual = u16::from(full_packet[4]);
            if expected != actual {
                return Err(TransportError::InvalidChecksum { expected, actual });
            }
            return Ok(());
        }

        if full_packet.len() < RS7_INBOUND_REPORT_LEN {
            return Err(TransportError::MalformedPacket {
                reason: format!(
                    "RS7 inbound packet shorter than {RS7_INBOUND_REPORT_LEN} bytes (got {})",
                    full_packet.len()
                ),
            });
        }

        if full_packet[0] != RS7_DEVICE_MAGIC {
            return Err(TransportError::MalformedPacket {
                reason: format!(
                    "unexpected RS7 device magic 0x{:02X} (expected 0x{RS7_DEVICE_MAGIC:02X})",
                    full_packet[0]
                ),
            });
        }

        // The 2.4 GHz dongle reply for `0x30` (battery query) echoes the command checksum in
        // `packet[3]` and carries fixed header length `0x0A` in `packet[4]` instead of `sum(packet[4..])`.
        if full_packet[1] == 0x30 {
            if full_packet[4] != 0x0A {
                return Err(TransportError::MalformedPacket {
                    reason: format!(
                        "unexpected RS7 0x30 battery length byte 0x{:02X} (expected 0x0A)",
                        full_packet[4]
                    ),
                });
            }
            return Ok(());
        }

        let expected = u16::from(Self::modular_sum_u8(
            &full_packet[4..RS7_INBOUND_REPORT_LEN],
        ));
        let actual = u16::from(full_packet[3]);
        if expected != actual {
            return Err(TransportError::InvalidChecksum { expected, actual });
        }
        Ok(())
    }
}
