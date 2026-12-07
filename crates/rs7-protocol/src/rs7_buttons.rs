use rs7_domain::{
    ButtonAction, ButtonMapping, ButtonSlot, FeatureId, TransportError, PHYSICAL_BUTTON_COUNT,
};

/// Exact byte length of the 8-button keymap block (`8 × 4 B` slots for commands `0x08` / `0x09`).
pub const RS7_BUTTON_BLOCK_LEN: usize = 32;

const SLOT_DISABLED: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

/// Real Mouse RS7 2.4 GHz (`A8A5:2255`) wire action tags observed in `0x08` / `0x09`.
const TYPE_MOUSE: u8 = 0x20;
const TYPE_SPECIAL: u8 = 0x21;
const TYPE_KEYBOARD: u8 = 0x10;
const TYPE_MEDIA: u8 = 0x11;

const SPECIAL_DPI_CYCLE: u8 = 0x55;
const SPECIAL_DPI_UP: u8 = 0x56;
const SPECIAL_DPI_DOWN: u8 = 0x57;
const SPECIAL_SCROLL: u8 = 0x38;

/// Default 8-button hardware keymap block observed live on `A8A5:2255` via `0x08`:
/// `PrimaryClick`, `SecondaryClick`, `MiddleClick`, `Back`, `Forward`, `DpiCycle`,
/// `ScrollUp`, `ScrollDown`.
pub const RS7_DEFAULT_BUTTON_BLOCK: [u8; RS7_BUTTON_BLOCK_LEN] = [
    TYPE_MOUSE,
    0x01,
    0x00,
    0x00, // 1: PrimaryClick
    TYPE_MOUSE,
    0x02,
    0x00,
    0x00, // 2: SecondaryClick
    TYPE_MOUSE,
    0x04,
    0x00,
    0x00, // 3: MiddleClick
    TYPE_MOUSE,
    0x08,
    0x00,
    0x00, // 4: Back
    TYPE_MOUSE,
    0x10,
    0x00,
    0x00, // 5: Forward
    TYPE_SPECIAL,
    SPECIAL_DPI_CYCLE,
    0x00,
    0x00, // 6: DpiCycle
    TYPE_SPECIAL,
    SPECIAL_SCROLL,
    0x01,
    0x00, // 7: ScrollUp (+1 HID Wheel)
    TYPE_SPECIAL,
    SPECIAL_SCROLL,
    0xFF,
    0x00, // 8: ScrollDown (-1 HID Wheel)
];

/// Converts a 0-based HID slot index (`0..8`) into a 1-based physical button ID (`1..=8`).
#[must_use]
pub const fn hid_slot_to_physical_id(slot_index: usize) -> Option<u8> {
    if slot_index < PHYSICAL_BUTTON_COUNT {
        Some((slot_index as u8) + 1)
    } else {
        None
    }
}

/// Converts a 1-based physical button ID (`1..=8`) into a 0-based HID slot index (`0..8`).
#[must_use]
pub const fn physical_id_to_hid_slot(physical_id: u8) -> Option<usize> {
    if physical_id >= 1 && physical_id <= PHYSICAL_BUTTON_COUNT as u8 {
        Some((physical_id - 1) as usize)
    } else {
        None
    }
}

fn modifier_bit(token: &str) -> Option<u8> {
    match token.trim().to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "lctrl" | "rctrl" => Some(0x01),
        "shift" | "lshift" | "rshift" => Some(0x02),
        "alt" | "lalt" | "ralt" => Some(0x04),
        "win" | "meta" | "super" | "cmd" | "gui" => Some(0x08),
        _ => None,
    }
}

fn key_name_to_hid_usage(token: &str) -> Option<u8> {
    let trimmed = token.trim();
    let upper = trimmed.to_ascii_uppercase();
    let normalized = upper.strip_prefix("KEY").unwrap_or(&upper);
    if normalized.len() == 1 {
        let ch = normalized.as_bytes()[0];
        if ch.is_ascii_uppercase() {
            return Some(0x04 + (ch - b'A'));
        }
        if ch.is_ascii_digit() {
            return Some(if ch == b'0' { 0x27 } else { 0x1E + (ch - b'1') });
        }
    }
    if let Some(digit) = upper.strip_prefix("DIGIT") {
        if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() {
            let ch = digit.as_bytes()[0];
            return Some(if ch == b'0' { 0x27 } else { 0x1E + (ch - b'1') });
        }
    }
    if let Some(fnum) = upper.strip_prefix('F').and_then(|s| s.parse::<u8>().ok()) {
        if (1..=12).contains(&fnum) {
            return Some(0x3A + (fnum - 1));
        }
    }
    match upper.as_str() {
        "ENTER" | "RETURN" => Some(0x28),
        "ESC" | "ESCAPE" => Some(0x29),
        "BACKSPACE" => Some(0x2A),
        "TAB" => Some(0x2B),
        "SPACE" => Some(0x2C),
        "MINUS" | "-" => Some(0x2D),
        "EQUAL" | "=" => Some(0x2E),
        "CAPSLOCK" => Some(0x39),
        "PRINTSCREEN" => Some(0x46),
        "INSERT" => Some(0x49),
        "HOME" => Some(0x4A),
        "PAGEUP" => Some(0x4B),
        "DELETE" => Some(0x4C),
        "END" => Some(0x4D),
        "PAGEDOWN" => Some(0x4E),
        "RIGHT" | "ARROWRIGHT" => Some(0x4F),
        "LEFT" | "ARROWLEFT" => Some(0x50),
        "DOWN" | "ARROWDOWN" => Some(0x51),
        "UP" | "ARROWUP" => Some(0x52),
        _ => None,
    }
}

fn hid_usage_to_key_name(usage: u8) -> Option<String> {
    match usage {
        0x04..=0x1D => Some(String::from((b'A' + (usage - 0x04)) as char)),
        0x1E..=0x26 => Some(String::from((b'1' + (usage - 0x1E)) as char)),
        0x27 => Some("0".to_string()),
        0x28 => Some("Enter".to_string()),
        0x29 => Some("Escape".to_string()),
        0x2A => Some("Backspace".to_string()),
        0x2B => Some("Tab".to_string()),
        0x2C => Some("Space".to_string()),
        0x2D => Some("Minus".to_string()),
        0x2E => Some("Equal".to_string()),
        0x39 => Some("CapsLock".to_string()),
        0x3A..=0x45 => Some(format!("F{}", (usage - 0x3A) + 1)),
        0x46 => Some("PrintScreen".to_string()),
        0x49 => Some("Insert".to_string()),
        0x4A => Some("Home".to_string()),
        0x4B => Some("PageUp".to_string()),
        0x4C => Some("Delete".to_string()),
        0x4D => Some("End".to_string()),
        0x4E => Some("PageDown".to_string()),
        0x4F => Some("Right".to_string()),
        0x50 => Some("Left".to_string()),
        0x51 => Some("Down".to_string()),
        0x52 => Some("Up".to_string()),
        _ => None,
    }
}

fn encode_media_code(name: &str) -> Option<u8> {
    match name.trim().to_ascii_lowercase().as_str() {
        "playpause" | "play" | "pause" => Some(0x01),
        "volumeup" => Some(0x02),
        "volumedown" => Some(0x03),
        "mute" => Some(0x04),
        "nexttrack" | "next" => Some(0x05),
        "prevtrack" | "prev" | "previoustrack" => Some(0x06),
        "stop" => Some(0x07),
        _ => None,
    }
}

fn decode_media_code(code: u8) -> Option<&'static str> {
    match code {
        0x01 => Some("PlayPause"),
        0x02 => Some("VolumeUp"),
        0x03 => Some("VolumeDown"),
        0x04 => Some("Mute"),
        0x05 => Some("NextTrack"),
        0x06 => Some("PrevTrack"),
        0x07 => Some("Stop"),
        _ => None,
    }
}

/// Encodes a domain `ButtonAction` into a 4-byte RS7 button slot (`0x20` mouse, `0x21` DPI/scroll).
///
/// `ButtonAction::MacroRef` remains `Unimplemented` on hardware per Constitution Principle IX.
pub fn encode_rs7_button_action(action: &ButtonAction) -> Result<[u8; 4], TransportError> {
    match action {
        ButtonAction::Disabled => Ok(SLOT_DISABLED),
        ButtonAction::PrimaryClick => Ok([TYPE_MOUSE, 0x01, 0x00, 0x00]),
        ButtonAction::SecondaryClick => Ok([TYPE_MOUSE, 0x02, 0x00, 0x00]),
        ButtonAction::MiddleClick => Ok([TYPE_MOUSE, 0x04, 0x00, 0x00]),
        ButtonAction::Back => Ok([TYPE_MOUSE, 0x08, 0x00, 0x00]),
        ButtonAction::Forward => Ok([TYPE_MOUSE, 0x10, 0x00, 0x00]),
        ButtonAction::DpiCycle => Ok([TYPE_SPECIAL, SPECIAL_DPI_CYCLE, 0x00, 0x00]),
        ButtonAction::DpiUp => Ok([TYPE_SPECIAL, SPECIAL_DPI_UP, 0x00, 0x00]),
        ButtonAction::DpiDown => Ok([TYPE_SPECIAL, SPECIAL_DPI_DOWN, 0x00, 0x00]),
        ButtonAction::ScrollUp => Ok([TYPE_SPECIAL, SPECIAL_SCROLL, 0x01, 0x00]),
        ButtonAction::ScrollDown => Ok([TYPE_SPECIAL, SPECIAL_SCROLL, 0xFF, 0x00]),
        ButtonAction::KeyCombo(keys) => {
            let mut mods = 0_u8;
            let mut key_usage = 0_u8;
            for token in keys {
                if let Some(bit) = modifier_bit(token) {
                    mods |= bit;
                } else if let Some(usage) = key_name_to_hid_usage(token) {
                    key_usage = usage;
                } else {
                    return Err(TransportError::MalformedPacket {
                        reason: format!("unsupported KeyCombo key '{token}' for RS7 4-byte slot"),
                    });
                }
            }
            if mods == 0 && key_usage == 0 {
                return Err(TransportError::MalformedPacket {
                    reason: "KeyCombo requires at least one modifier or key".to_string(),
                });
            }
            Ok([TYPE_KEYBOARD, mods, key_usage, 0x00])
        }
        ButtonAction::Media(name) => {
            let code =
                encode_media_code(name).ok_or(TransportError::UnimplementedProtocolFeature {
                    feature: FeatureId::ButtonMapping,
                })?;
            Ok([TYPE_MEDIA, code, 0x00, 0x00])
        }
        ButtonAction::MacroRef { .. } => Err(TransportError::UnimplementedProtocolFeature {
            feature: FeatureId::ButtonMapping,
        }),
    }
}

/// Decodes a 4-byte RS7 button slot into a domain `ButtonAction`.
pub fn decode_rs7_button_action(raw: &[u8; 4]) -> Result<ButtonAction, TransportError> {
    match raw[0] {
        0x00 => Ok(ButtonAction::Disabled),
        TYPE_MOUSE => match raw[1] {
            0x01 => Ok(ButtonAction::PrimaryClick),
            0x02 => Ok(ButtonAction::SecondaryClick),
            0x04 => Ok(ButtonAction::MiddleClick),
            0x08 => Ok(ButtonAction::Back),
            0x10 => Ok(ButtonAction::Forward),
            other => Err(TransportError::MalformedPacket {
                reason: format!("unknown RS7 mouse button code 0x{other:02X}"),
            }),
        },
        TYPE_SPECIAL => match raw[1] {
            SPECIAL_DPI_CYCLE => Ok(ButtonAction::DpiCycle),
            SPECIAL_DPI_UP => Ok(ButtonAction::DpiUp),
            SPECIAL_DPI_DOWN => Ok(ButtonAction::DpiDown),
            SPECIAL_SCROLL => match raw[2] {
                0x01 => Ok(ButtonAction::ScrollUp),
                0xFF => Ok(ButtonAction::ScrollDown),
                other => Err(TransportError::MalformedPacket {
                    reason: format!("unknown RS7 scroll direction 0x{other:02X}"),
                }),
            },
            other => Err(TransportError::MalformedPacket {
                reason: format!("unknown RS7 special button subcode 0x{other:02X}"),
            }),
        },
        TYPE_KEYBOARD => {
            let mut keys = Vec::new();
            let mods = raw[1];
            if mods & 0x01 != 0 {
                keys.push("Ctrl".to_string());
            }
            if mods & 0x02 != 0 {
                keys.push("Shift".to_string());
            }
            if mods & 0x04 != 0 {
                keys.push("Alt".to_string());
            }
            if mods & 0x08 != 0 {
                keys.push("Win".to_string());
            }
            if raw[2] != 0 {
                let key = hid_usage_to_key_name(raw[2]).ok_or_else(|| {
                    TransportError::MalformedPacket {
                        reason: format!("unknown HID key usage 0x{:02X} in button slot", raw[2]),
                    }
                })?;
                keys.push(key);
            }
            if keys.is_empty() {
                return Err(TransportError::MalformedPacket {
                    reason: "empty keyboard button slot".to_string(),
                });
            }
            Ok(ButtonAction::KeyCombo(keys))
        }
        TYPE_MEDIA => {
            let name =
                decode_media_code(raw[1]).ok_or_else(|| TransportError::MalformedPacket {
                    reason: format!("unknown RS7 media code 0x{:02X}", raw[1]),
                })?;
            Ok(ButtonAction::Media(name.to_string()))
        }
        other => Err(TransportError::MalformedPacket {
            reason: format!("unknown RS7 button action type 0x{other:02X}"),
        }),
    }
}

/// Parses a 32-byte `0x08` / `0x09` button keymap block into a validated `ButtonMapping`.
pub fn parse_rs7_button_snapshot(raw: &[u8]) -> Result<ButtonMapping, TransportError> {
    if raw.len() != RS7_BUTTON_BLOCK_LEN {
        return Err(TransportError::MalformedPacket {
            reason: format!(
                "RS7 button block must be {RS7_BUTTON_BLOCK_LEN} bytes (got {})",
                raw.len()
            ),
        });
    }

    let mut slots_vec = Vec::with_capacity(PHYSICAL_BUTTON_COUNT);
    for slot_idx in 0..PHYSICAL_BUTTON_COUNT {
        let offset = slot_idx * 4;
        let chunk: [u8; 4] =
            raw[offset..offset + 4]
                .try_into()
                .map_err(|_| TransportError::MalformedPacket {
                    reason: "failed to slice 4-byte RS7 button slot".to_string(),
                })?;
        let physical_id =
            hid_slot_to_physical_id(slot_idx).ok_or_else(|| TransportError::MalformedPacket {
                reason: format!("button slot index {slot_idx} out of range"),
            })?;
        let action = decode_rs7_button_action(&chunk)?;
        slots_vec.push(ButtonSlot {
            physical_id,
            action,
        });
    }

    let slots: [ButtonSlot; PHYSICAL_BUTTON_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| TransportError::MalformedPacket {
                reason: "failed to assemble 8 button slots".to_string(),
            })?;

    ButtonMapping::new(slots).map_err(|err| TransportError::MalformedPacket {
        reason: err.to_string(),
    })
}
