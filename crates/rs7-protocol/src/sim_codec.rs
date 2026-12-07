use rs7_domain::{ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel, TransportError};

use crate::capabilities::{ensure_supported, ProtocolCapabilityMatrix};
use crate::traits::{
    ChecksumStrategy, DecodedPacket, EncodedFrame, ProtocolCodec, ProtocolCommand,
};

const SIM_FRAME_MAGIC: u8 = 0x5A;
const SIM_CMD_BATTERY_QUERY: u8 = 0x01;
const SIM_CMD_READ_CONFIG: u8 = 0x02;
const SIM_CMD_SET_DPI: u8 = 0x03;
const SIM_CMD_SET_PERF: u8 = 0x04;
const SIM_CMD_SET_BUTTONS: u8 = 0x05;
const SIM_CMD_SAVE_MACRO: u8 = 0x06;
const SIM_CMD_EXEC_MACRO: u8 = 0x07;
const SIM_CMD_FACTORY_RESET: u8 = 0x08;
const SIM_CMD_SET_POLLING_RATE: u8 = 0x09;
const SIM_CMD_READ_BUTTONS: u8 = 0x0A;
const SIM_EVT_BATTERY_REPORT: u8 = 0x81;
const SIM_RSP_ACK: u8 = 0x82;
const SIM_RSP_CONFIG: u8 = 0x83;
const SIM_RSP_BUTTONS: u8 = 0x84;

/// Deterministic 16-bit XOR+Sum checksum used **exclusively** by the offline simulator.
///
/// This is NOT the real RS7 hardware checksum (which awaits Phase 2 reverse engineering).
#[derive(Debug, Clone, Copy, Default)]
pub struct XorSum16Checksum;

impl ChecksumStrategy for XorSum16Checksum {
    fn compute(&self, payload_without_checksum: &[u8]) -> u16 {
        let mut sum: u8 = 0;
        let mut xor: u8 = 0x55;
        for &byte in payload_without_checksum {
            sum = sum.wrapping_add(byte);
            xor ^= byte;
        }
        u16::from_le_bytes([sum, xor])
    }

    fn verify(&self, full_packet: &[u8]) -> Result<(), TransportError> {
        if full_packet.len() < 6 {
            return Err(TransportError::MalformedPacket {
                reason: "simulated frame shorter than 6-byte minimum".to_string(),
            });
        }
        let split = full_packet.len() - 2;
        let expected = self.compute(&full_packet[..split]);
        let actual = u16::from_le_bytes([full_packet[split], full_packet[split + 1]]);
        if expected != actual {
            return Err(TransportError::InvalidChecksum { expected, actual });
        }
        Ok(())
    }
}

/// Offline simulated protocol codec for hardware-free testing (`ExecutionOrigin::Simulated`).
///
/// Does NOT invent or claim compatibility with real Mouse RS7 wire packets.
#[derive(Debug, Clone)]
pub struct SimulatedProtocolCodec {
    capabilities: ProtocolCapabilityMatrix,
    checksum: XorSum16Checksum,
}

impl Default for SimulatedProtocolCodec {
    fn default() -> Self {
        Self::new(ProtocolCapabilityMatrix::simulator_default())
    }
}

impl SimulatedProtocolCodec {
    /// Creates a simulated codec with the provided per-mode capabilities.
    #[must_use]
    pub const fn new(capabilities: ProtocolCapabilityMatrix) -> Self {
        Self {
            capabilities,
            checksum: XorSum16Checksum,
        }
    }

    /// Encodes a simulated inbound battery notification frame.
    #[must_use]
    pub fn encode_simulated_battery_event(&self, percentage: u8, is_charging: bool) -> Vec<u8> {
        self.build_frame(
            SIM_EVT_BATTERY_REPORT,
            &[percentage.min(100), u8::from(is_charging)],
        )
    }

    /// Encodes a simulated inbound command acknowledgement frame.
    #[must_use]
    pub fn encode_simulated_ack(&self, accepted: bool, command_label: &str) -> Vec<u8> {
        let mut payload = Vec::with_capacity(1 + command_label.len());
        payload.push(u8::from(accepted));
        payload.extend_from_slice(command_label.as_bytes());
        self.build_frame(SIM_RSP_ACK, &payload)
    }

    /// Encodes a simulated inbound configuration snapshot frame.
    #[must_use]
    pub fn encode_simulated_config_snapshot(&self, data: &[u8]) -> Vec<u8> {
        self.build_frame(SIM_RSP_CONFIG, data)
    }

    /// Encodes a simulated inbound 8-button keymap snapshot frame.
    #[must_use]
    pub fn encode_simulated_button_snapshot(&self, data: &[u8]) -> Vec<u8> {
        self.build_frame(SIM_RSP_BUTTONS, data)
    }

    fn build_frame(&self, tag: u8, payload: &[u8]) -> Vec<u8> {
        let len = payload.len() as u16;
        let len_bytes = len.to_le_bytes();
        let mut frame = Vec::with_capacity(4 + payload.len() + 2);
        frame.push(SIM_FRAME_MAGIC);
        frame.push(tag);
        frame.extend_from_slice(&len_bytes);
        frame.extend_from_slice(payload);
        let csum = self.checksum.compute(&frame);
        frame.extend_from_slice(&csum.to_le_bytes());
        frame
    }
}

impl ProtocolCodec for SimulatedProtocolCodec {
    fn support_for(&self, mode: ConnectionMode, feature: FeatureId) -> SupportLevel {
        self.capabilities.support_for(mode, feature)
    }

    fn encode_command(
        &self,
        mode: ConnectionMode,
        command: ProtocolCommand,
    ) -> Result<EncodedFrame, TransportError> {
        let feature = command.feature_id();
        ensure_supported(self.support_for(mode, feature), feature, mode)?;

        let (tag, label, payload) = match command {
            ProtocolCommand::QueryBattery => (SIM_CMD_BATTERY_QUERY, "SimQueryBattery", Vec::new()),
            ProtocolCommand::ReadConfig => (SIM_CMD_READ_CONFIG, "SimReadConfig", Vec::new()),
            ProtocolCommand::SetDpiStages {
                active_stage_index,
                stages,
            } => {
                let mut buf = vec![active_stage_index, stages.len() as u8];
                for (dpi, r, g, b) in stages {
                    buf.extend_from_slice(&dpi.to_le_bytes());
                    buf.extend_from_slice(&[r, g, b]);
                }
                (SIM_CMD_SET_DPI, "SimSetDpiStages", buf)
            }
            ProtocolCommand::SetPollingRate { polling_rate_hz } => (
                SIM_CMD_SET_POLLING_RATE,
                "SimSetPollingRate",
                polling_rate_hz.to_le_bytes().to_vec(),
            ),
            ProtocolCommand::SetPerformance {
                polling_rate_hz,
                lod_code,
                motion_sync,
                angle_snap,
                ripple_control,
                debounce_ms,
            } => {
                let mut buf = Vec::with_capacity(7);
                buf.extend_from_slice(&polling_rate_hz.to_le_bytes());
                buf.push(lod_code);
                buf.push(u8::from(motion_sync));
                buf.push(u8::from(angle_snap));
                buf.push(u8::from(ripple_control));
                buf.push(debounce_ms);
                (SIM_CMD_SET_PERF, "SimSetPerformance", buf)
            }
            ProtocolCommand::ReadButtons => (SIM_CMD_READ_BUTTONS, "SimReadButtons", Vec::new()),
            ProtocolCommand::SetButtonMappings { slots } => {
                let mut buf = vec![slots.len() as u8];
                for (id, action) in slots {
                    buf.push(id);
                    buf.extend_from_slice(&action.to_le_bytes());
                }
                (SIM_CMD_SET_BUTTONS, "SimSetButtonMappings", buf)
            }
            ProtocolCommand::SetButtonProfile { slots } => {
                let mut buf = vec![slots.len() as u8];
                for slot in slots {
                    buf.push(slot.physical_id);
                }
                (SIM_CMD_SET_BUTTONS, "SimSetButtonProfile", buf)
            }
            ProtocolCommand::SaveMacro { slot_index, events } => {
                let mut buf = vec![slot_index, events.len() as u8];
                for (kind, val, delay) in events {
                    buf.push(kind);
                    buf.extend_from_slice(&val.to_le_bytes());
                    buf.extend_from_slice(&delay.to_le_bytes());
                }
                (SIM_CMD_SAVE_MACRO, "SimSaveMacro", buf)
            }
            ProtocolCommand::ExecuteMacro { slot_index } => {
                (SIM_CMD_EXEC_MACRO, "SimExecuteMacro", vec![slot_index])
            }
            ProtocolCommand::RestoreFactoryDefaults => {
                (SIM_CMD_FACTORY_RESET, "SimFactoryReset", Vec::new())
            }
        };

        Ok(EncodedFrame {
            feature,
            command_label: label.to_string(),
            raw_bytes: self.build_frame(tag, &payload),
            origin: ExecutionOrigin::Simulated,
        })
    }

    fn decode_packet(
        &self,
        _mode: ConnectionMode,
        raw_bytes: &[u8],
    ) -> Result<DecodedPacket, TransportError> {
        self.checksum.verify(raw_bytes)?;

        if raw_bytes[0] != SIM_FRAME_MAGIC {
            return Err(TransportError::MalformedPacket {
                reason: format!("unexpected simulated magic byte 0x{:02X}", raw_bytes[0]),
            });
        }

        let tag = raw_bytes[1];
        let declared_len = u16::from_le_bytes([raw_bytes[2], raw_bytes[3]]) as usize;
        let payload = &raw_bytes[4..raw_bytes.len() - 2];
        if payload.len() != declared_len {
            return Err(TransportError::MalformedPacket {
                reason: format!(
                    "declared payload length {} does not match actual {}",
                    declared_len,
                    payload.len()
                ),
            });
        }

        match tag {
            SIM_EVT_BATTERY_REPORT => {
                if payload.len() < 2 {
                    return Err(TransportError::MalformedPacket {
                        reason: "battery report payload requires 2 bytes".to_string(),
                    });
                }
                Ok(DecodedPacket::BatteryReport {
                    percentage: payload[0].min(100),
                    is_charging: payload[1] != 0,
                })
            }
            SIM_RSP_ACK => {
                if payload.is_empty() {
                    return Err(TransportError::MalformedPacket {
                        reason: "ack payload missing status byte".to_string(),
                    });
                }
                let label = String::from_utf8_lossy(&payload[1..]).into_owned();
                Ok(DecodedPacket::CommandAck {
                    command_label: label,
                    accepted: payload[0] != 0,
                })
            }
            SIM_RSP_CONFIG => Ok(DecodedPacket::ConfigSnapshot {
                data: payload.to_vec(),
            }),
            SIM_RSP_BUTTONS => Ok(DecodedPacket::ButtonMapSnapshot {
                data: payload.to_vec(),
            }),
            other => Err(TransportError::MalformedPacket {
                reason: format!("unknown simulated packet tag 0x{other:02X}"),
            }),
        }
    }
}
