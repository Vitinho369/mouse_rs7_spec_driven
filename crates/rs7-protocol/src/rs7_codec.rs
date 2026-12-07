use std::sync::RwLock;

use rs7_domain::{
    ConnectionMode, ExecutionOrigin, FeatureId, SupportLevel, TransportError, DPI_STEP, MAX_DPI,
    MAX_DPI_STAGES, MIN_DPI, PHYSICAL_BUTTON_COUNT,
};

use crate::capabilities::{ensure_supported, ProtocolCapabilityMatrix};
use crate::rs7_buttons::{encode_rs7_button_action, physical_id_to_hid_slot, RS7_BUTTON_BLOCK_LEN};
use crate::rs7_checksum::{
    Rs7ChecksumStrategy, RS7_DEVICE_MAGIC, RS7_HOST_MAGIC, RS7_INBOUND_REPORT_LEN,
    RS7_OUTBOUND_REPORT_LEN,
};
use crate::traits::{
    ChecksumStrategy, DecodedPacket, EncodedFrame, ProtocolCodec, ProtocolCommand,
};

const RS7_CONFIG_BLOCK_LEN: usize = 46;

const CMD_READ_BUTTONS: u8 = 0x08;
const CMD_WRITE_BUTTONS: u8 = 0x09;
const CMD_READ_CONFIG: u8 = 0x0E;
const CMD_WRITE_CONFIG: u8 = 0x0F;
const CMD_SET_POLLING_RATE: u8 = 0x23;
const CMD_QUERY_BATTERY: u8 = 0x30;
const EVT_ASYNC_NOTIFY: u8 = 0xFA;
const SUB_ASYNC_BATTERY: u8 = 0xD0;

const DEFAULT_CONFIG_BLOCK: [u8; RS7_CONFIG_BLOCK_LEN] = [
    0x00, 0x04, 0x06, 0x01, // light_mode=0, rate=4 (1000Hz), count=6, active=1 (idx 0)
    0x90, 0x01, 0xB0, 0x04, 0xC0, 0x12, 0x80, 0x25, 0x50, 0x46, 0xC0, 0x5D, // 400..24000 DPI
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, // RGB 1..6
    0x00, 0x00, 0x00, 0x00, 0x00, // reserved (bytes 34..39)
    0x00, 0x00, 0x10, 0x04, 0x05, 0x00,
    0x00, // scroll_dir=0 (normal), lod=0, sensor=0x10, debounce=4, sleep=5, reserved=0,0
];

/// Parsed 46-byte RS7 hardware configuration block (`0x0E` / `0x0F`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rs7HardwareConfig {
    /// Lighting mode byte.
    pub light_mode: u8,
    /// Active polling rate in Hz (`125`, `250`, `500`, `1000`).
    pub polling_rate_hz: u16,
    /// 0-based active DPI stage index (`0..stages.len()`).
    pub active_stage_index: u8,
    /// Stage tuples `(dpi, r, g, b)`.
    pub stages: Vec<(u16, u8, u8, u8)>,
    /// Scroll wheel direction byte.
    pub scroll_direction: u8,
    /// Raw LOD byte (kept unmapped/read-only per Constitution Principle IX).
    pub lod_raw: u8,
    /// Raw sensor flags byte.
    pub sensor_flags: u8,
    /// Raw debounce byte.
    pub debounce_ms: u8,
    /// Raw sleep timeout byte.
    pub sleep_minutes: u8,
}

/// Converts a verified 2.4 GHz polling rate in Hz into the RS7 wire rate code (`1..=4`).
///
/// Rates above `1000 Hz` (`2000`, `4000`, `8000`) are unverified on `A8A5:2255` and return `None`.
#[must_use]
pub const fn hz_to_rs7_rate_code(hz: u16) -> Option<u8> {
    match hz {
        125 => Some(1),
        250 => Some(2),
        500 => Some(3),
        1000 => Some(4),
        _ => None,
    }
}

/// Converts an RS7 wire rate code (`1..=4`) into Hz (`125`, `250`, `500`, `1000`).
#[must_use]
pub const fn rs7_rate_code_to_hz(code: u8) -> Option<u16> {
    match code {
        1 => Some(125),
        2 => Some(250),
        3 => Some(500),
        4 => Some(1000),
        _ => None,
    }
}

/// Parses the 46-byte RS7 hardware configuration block (`rsp[9..55]` of `0x0E`).
pub fn parse_rs7_config_snapshot(raw: &[u8]) -> Result<Rs7HardwareConfig, TransportError> {
    if raw.len() < RS7_CONFIG_BLOCK_LEN {
        return Err(TransportError::MalformedPacket {
            reason: format!(
                "RS7 config block must be at least {RS7_CONFIG_BLOCK_LEN} bytes (got {})",
                raw.len()
            ),
        });
    }

    let light_mode = raw[0];
    let polling_rate_hz =
        rs7_rate_code_to_hz(raw[1]).ok_or_else(|| TransportError::MalformedPacket {
            reason: format!("unknown RS7 polling rate code 0x{:02X}", raw[1]),
        })?;

    let stage_count = usize::from(raw[2]);
    if stage_count == 0 || stage_count > MAX_DPI_STAGES {
        return Err(TransportError::MalformedPacket {
            reason: format!("invalid RS7 DPI stage count {stage_count}"),
        });
    }

    let active_1_based = usize::from(raw[3]);
    if active_1_based == 0 || active_1_based > stage_count {
        return Err(TransportError::MalformedPacket {
            reason: format!(
                "invalid RS7 active stage index {active_1_based} for {stage_count} stages"
            ),
        });
    }

    let mut stages = Vec::with_capacity(stage_count);
    for i in 0..stage_count {
        let dpi_off = 4 + i * 2;
        let dpi = u16::from_le_bytes([raw[dpi_off], raw[dpi_off + 1]]);
        let rgb_off = 16 + i * 3;
        stages.push((dpi, raw[rgb_off], raw[rgb_off + 1], raw[rgb_off + 2]));
    }

    Ok(Rs7HardwareConfig {
        light_mode,
        polling_rate_hz,
        active_stage_index: (active_1_based - 1) as u8,
        stages,
        scroll_direction: raw[39],
        lod_raw: raw[40],
        sensor_flags: raw[41],
        debounce_ms: raw[42],
        sleep_minutes: raw[43],
    })
}

/// Real hardware `ProtocolCodec` implementing only the experimentally `Proven` 2.4 GHz (`A8A5:2255`)
/// subset: `0x30`, `0xFA/0xD0`, `0x0E`, `0x0F`, `0x23` (`125..=1000 Hz`), `0x08`, and `0x09`.
///
/// Unverified commands (`UsbWired`, `BluetoothLe`, `2000..=8000 Hz`, sensor toggles, LOD,
/// debounce, hardware macros, and factory reset) are rejected with `UnimplementedProtocolFeature`.
pub struct Rs7ProtocolCodec {
    capabilities: ProtocolCapabilityMatrix,
    checksum: Rs7ChecksumStrategy,
    cached_config_block: RwLock<[u8; RS7_CONFIG_BLOCK_LEN]>,
}

impl Default for Rs7ProtocolCodec {
    fn default() -> Self {
        Self::new(ProtocolCapabilityMatrix::rs7_verified_24g())
    }
}

impl Rs7ProtocolCodec {
    /// Creates a real RS7 codec governed by the provided capability matrix.
    #[must_use]
    pub const fn new(capabilities: ProtocolCapabilityMatrix) -> Self {
        Self {
            capabilities,
            checksum: Rs7ChecksumStrategy,
            cached_config_block: RwLock::new(DEFAULT_CONFIG_BLOCK),
        }
    }

    fn base_outbound_frame(cmd: u8) -> [u8; RS7_OUTBOUND_REPORT_LEN] {
        let mut frame = [0_u8; RS7_OUTBOUND_REPORT_LEN];
        frame[0] = 0x00;
        frame[1] = RS7_HOST_MAGIC;
        frame[2] = cmd;
        frame[3] = 0xA5;
        frame
    }

    fn finalize_outbound(mut frame: [u8; RS7_OUTBOUND_REPORT_LEN]) -> Vec<u8> {
        frame[4] = Rs7ChecksumStrategy::modular_sum_u8(&frame[5..]);
        frame.to_vec()
    }

    fn cache_config_block(&self, block: &[u8]) {
        if block.len() >= RS7_CONFIG_BLOCK_LEN {
            if let Ok(mut guard) = self.cached_config_block.write() {
                guard.copy_from_slice(&block[..RS7_CONFIG_BLOCK_LEN]);
            }
        }
    }
}

impl ProtocolCodec for Rs7ProtocolCodec {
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

        if mode != ConnectionMode::Wireless24Ghz {
            return Err(TransportError::UnimplementedProtocolFeature { feature });
        }

        let (label, raw_bytes) = match command {
            ProtocolCommand::QueryBattery => {
                let frame = Self::base_outbound_frame(CMD_QUERY_BATTERY);
                ("Rs7QueryBattery", Self::finalize_outbound(frame))
            }
            ProtocolCommand::ReadConfig => {
                let mut frame = Self::base_outbound_frame(CMD_READ_CONFIG);
                frame[5] = RS7_CONFIG_BLOCK_LEN as u8;
                ("Rs7ReadConfig", Self::finalize_outbound(frame))
            }
            ProtocolCommand::SetDpiStages {
                active_stage_index,
                stages,
            } => {
                if stages.is_empty() || stages.len() > MAX_DPI_STAGES {
                    return Err(TransportError::MalformedPacket {
                        reason: format!(
                            "DPI stage count {} outside 1..={MAX_DPI_STAGES}",
                            stages.len()
                        ),
                    });
                }
                if usize::from(active_stage_index) >= stages.len() {
                    return Err(TransportError::MalformedPacket {
                        reason: format!(
                            "active DPI stage index {active_stage_index} out of range for {} stages",
                            stages.len()
                        ),
                    });
                }

                let mut block = self
                    .cached_config_block
                    .read()
                    .map(|g| *g)
                    .unwrap_or(DEFAULT_CONFIG_BLOCK);
                block[2] = stages.len() as u8;
                block[3] = active_stage_index + 1;
                block[4..34].fill(0);

                for (idx, (dpi, r, g, b)) in stages.into_iter().enumerate() {
                    if !(MIN_DPI..=MAX_DPI).contains(&dpi) || dpi % DPI_STEP != 0 {
                        return Err(TransportError::MalformedPacket {
                            reason: format!(
                                "invalid DPI value {dpi} (must be {MIN_DPI}..={MAX_DPI} step {DPI_STEP})"
                            ),
                        });
                    }
                    let dpi_off = 4 + idx * 2;
                    let le = dpi.to_le_bytes();
                    block[dpi_off] = le[0];
                    block[dpi_off + 1] = le[1];

                    let rgb_off = 16 + idx * 3;
                    block[rgb_off] = r;
                    block[rgb_off + 1] = g;
                    block[rgb_off + 2] = b;
                }

                let mut frame = Self::base_outbound_frame(CMD_WRITE_CONFIG);
                frame[5] = RS7_CONFIG_BLOCK_LEN as u8;
                frame[10..10 + RS7_CONFIG_BLOCK_LEN].copy_from_slice(&block);
                ("Rs7SetDpiStages", Self::finalize_outbound(frame))
            }
            ProtocolCommand::SetPollingRate { polling_rate_hz } => {
                let code = hz_to_rs7_rate_code(polling_rate_hz).ok_or(
                    TransportError::UnimplementedProtocolFeature {
                        feature: FeatureId::PollingRate,
                    },
                )?;
                let mut frame = Self::base_outbound_frame(CMD_SET_POLLING_RATE);
                frame[5] = 0x03;
                frame[11] = code;
                ("Rs7SetPollingRate", Self::finalize_outbound(frame))
            }
            ProtocolCommand::ReadButtons => {
                let mut frame = Self::base_outbound_frame(CMD_READ_BUTTONS);
                frame[5] = RS7_BUTTON_BLOCK_LEN as u8;
                ("Rs7ReadButtons", Self::finalize_outbound(frame))
            }
            ProtocolCommand::SetButtonProfile { slots } => {
                if slots.len() != PHYSICAL_BUTTON_COUNT {
                    return Err(TransportError::MalformedPacket {
                        reason: format!(
                            "expected {PHYSICAL_BUTTON_COUNT} button slots, got {}",
                            slots.len()
                        ),
                    });
                }
                let mut block = [0_u8; RS7_BUTTON_BLOCK_LEN];
                let mut seen = [false; PHYSICAL_BUTTON_COUNT];
                for slot in &slots {
                    let hid_idx = physical_id_to_hid_slot(slot.physical_id).ok_or_else(|| {
                        TransportError::MalformedPacket {
                            reason: format!("invalid physical button id {}", slot.physical_id),
                        }
                    })?;
                    if seen[hid_idx] {
                        return Err(TransportError::MalformedPacket {
                            reason: format!("duplicate physical button id {}", slot.physical_id),
                        });
                    }
                    seen[hid_idx] = true;
                    let encoded = encode_rs7_button_action(&slot.action)?;
                    let offset = hid_idx * 4;
                    block[offset..offset + 4].copy_from_slice(&encoded);
                }

                let mut frame = Self::base_outbound_frame(CMD_WRITE_BUTTONS);
                frame[5] = RS7_BUTTON_BLOCK_LEN as u8;
                frame[9..9 + RS7_BUTTON_BLOCK_LEN].copy_from_slice(&block);
                ("Rs7SetButtonProfile", Self::finalize_outbound(frame))
            }
            ProtocolCommand::SetButtonMappings { .. }
            | ProtocolCommand::SetPerformance { .. }
            | ProtocolCommand::SaveMacro { .. }
            | ProtocolCommand::ExecuteMacro { .. }
            | ProtocolCommand::RestoreFactoryDefaults => {
                return Err(TransportError::UnimplementedProtocolFeature { feature });
            }
        };

        Ok(EncodedFrame {
            feature,
            command_label: label.to_string(),
            raw_bytes,
            origin: ExecutionOrigin::RealHardware,
        })
    }

    fn decode_packet(
        &self,
        mode: ConnectionMode,
        raw_bytes: &[u8],
    ) -> Result<DecodedPacket, TransportError> {
        if mode != ConnectionMode::Wireless24Ghz {
            return Err(TransportError::UnimplementedProtocolFeature {
                feature: FeatureId::ReadDeviceConfig,
            });
        }

        self.checksum.verify(raw_bytes)?;

        let cmd = raw_bytes[1];
        match cmd {
            CMD_QUERY_BATTERY => Ok(DecodedPacket::BatteryReport {
                percentage: raw_bytes[8].min(100),
                is_charging: raw_bytes[9] != 0,
            }),
            EVT_ASYNC_NOTIFY => {
                if raw_bytes[8] == SUB_ASYNC_BATTERY {
                    Ok(DecodedPacket::BatteryReport {
                        percentage: raw_bytes[9].min(100),
                        is_charging: raw_bytes[10] != 0,
                    })
                } else {
                    Ok(DecodedPacket::CommandAck {
                        command_label: format!("Rs7AsyncEvent_0x{:02X}", raw_bytes[8]),
                        accepted: true,
                    })
                }
            }
            CMD_READ_CONFIG => {
                let block = &raw_bytes[9..9 + RS7_CONFIG_BLOCK_LEN];
                let _ = parse_rs7_config_snapshot(block)?;
                self.cache_config_block(block);
                Ok(DecodedPacket::ConfigSnapshot {
                    data: block.to_vec(),
                })
            }
            CMD_WRITE_CONFIG => {
                let block = &raw_bytes[9..9 + RS7_CONFIG_BLOCK_LEN];
                if parse_rs7_config_snapshot(block).is_ok() {
                    self.cache_config_block(block);
                }
                Ok(DecodedPacket::CommandAck {
                    command_label: "Rs7SetDpiStages".to_string(),
                    accepted: true,
                })
            }
            CMD_SET_POLLING_RATE => {
                if let Some(hz_code) = Some(raw_bytes[10]) {
                    if rs7_rate_code_to_hz(hz_code).is_some() {
                        if let Ok(mut guard) = self.cached_config_block.write() {
                            guard[1] = hz_code;
                        }
                    }
                }
                Ok(DecodedPacket::CommandAck {
                    command_label: "Rs7SetPollingRate".to_string(),
                    accepted: true,
                })
            }
            CMD_READ_BUTTONS => {
                let block = &raw_bytes[8..8 + RS7_BUTTON_BLOCK_LEN];
                Ok(DecodedPacket::ButtonMapSnapshot {
                    data: block.to_vec(),
                })
            }
            CMD_WRITE_BUTTONS => Ok(DecodedPacket::CommandAck {
                command_label: "Rs7SetButtonProfile".to_string(),
                accepted: true,
            }),
            other => Err(TransportError::MalformedPacket {
                reason: format!("unrecognized RS7 response opcode 0x{other:02X}"),
            }),
        }
    }

    fn is_async_notification(&self, raw_bytes: &[u8]) -> bool {
        raw_bytes.len() >= RS7_INBOUND_REPORT_LEN
            && raw_bytes[0] == RS7_DEVICE_MAGIC
            && raw_bytes[1] == EVT_ASYNC_NOTIFY
    }
}
