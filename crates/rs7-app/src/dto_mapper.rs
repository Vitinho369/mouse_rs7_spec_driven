//! Pure bidirectional conversions between domain entities and IPC DTOs.

use rs7_domain::{
    BatteryReadStatus, BatteryState, ButtonAction, ButtonMapping, ButtonSlot, DeviceProfile,
    DomainError, DpiConfiguration, DpiStage, LodLevel, MacroDefinition, MacroEvent, MacroEventKind,
    MacroRepeatMode, PerformanceSettings, PollingRate, ProfileOrigin, RgbColor, SyncStatus,
    PHYSICAL_BUTTON_COUNT,
};

use crate::ipc::{
    BatteryReadStatusDto, BatteryStateDto, ButtonMappingDto, ButtonSlotDto, DeviceProfileDto,
    DpiConfigurationDto, DpiStageDto, MacroDefinitionDto, MacroEventDto, PerformanceSettingsDto,
    SyncStatusDto,
};

/// Maps domain `BatteryState` into `BatteryStateDto`.
#[must_use]
pub fn battery_to_dto(state: &BatteryState) -> BatteryStateDto {
    let status = match state.status {
        BatteryReadStatus::WaitingInitialReading => BatteryReadStatusDto::WaitingInitialReading,
        BatteryReadStatus::Valid => BatteryReadStatusDto::Valid,
        BatteryReadStatus::Unavailable => BatteryReadStatusDto::Unavailable,
        BatteryReadStatus::Unsupported => BatteryReadStatusDto::Unsupported,
    };
    BatteryStateDto {
        status,
        percentage: state.percentage,
        is_charging: state.is_charging,
        raw_percentage: state.raw_percentage,
        updated_at_ms: state.updated_at_ms,
    }
}

/// Maps domain `SyncStatus` into `SyncStatusDto`.
#[must_use]
pub const fn sync_status_to_dto(status: SyncStatus) -> SyncStatusDto {
    match status {
        SyncStatus::LocalOnly => SyncStatusDto::LocalOnly,
        SyncStatus::InSync => SyncStatusDto::InSync,
        SyncStatus::Diverged => SyncStatusDto::Diverged,
        SyncStatus::UnverifiedHardwareState => SyncStatusDto::UnverifiedHardwareState,
    }
}

/// Maps domain `DpiConfiguration` into `DpiConfigurationDto`.
#[must_use]
pub fn dpi_to_dto(cfg: &DpiConfiguration) -> DpiConfigurationDto {
    DpiConfigurationDto {
        stages: cfg
            .stages
            .iter()
            .map(|s| DpiStageDto {
                index: s.index,
                dpi: s.dpi,
                color_hex: s.color_rgb.to_hex(),
                enabled: s.enabled,
            })
            .collect(),
        active_stage_index: cfg.active_stage_index,
    }
}

/// Converts and validates `DpiConfigurationDto` into `DpiConfiguration`.
pub fn dpi_from_dto(dto: &DpiConfigurationDto) -> Result<DpiConfiguration, DomainError> {
    let stages = dto
        .stages
        .iter()
        .map(|s| {
            Ok(DpiStage {
                index: s.index,
                dpi: s.dpi,
                color_rgb: RgbColor::from_hex(&s.color_hex)?,
                enabled: s.enabled,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;
    DpiConfiguration::new(stages, dto.active_stage_index)
}

/// Encodes `LodLevel` as canonical string for IPC/UI display.
#[must_use]
pub fn lod_to_string(lod: LodLevel) -> String {
    match lod {
        LodLevel::Low => "Low".to_string(),
        LodLevel::Medium => "Medium".to_string(),
        LodLevel::High => "High".to_string(),
        LodLevel::Unknown(code) => format!("Unknown({code})"),
    }
}

/// Parses `LodLevel` from IPC string representation.
pub fn lod_from_string(raw: &str) -> Result<LodLevel, DomainError> {
    match raw.trim() {
        "Low" => Ok(LodLevel::Low),
        "Medium" => Ok(LodLevel::Medium),
        "High" => Ok(LodLevel::High),
        other => {
            if let Some(inner) = other
                .strip_prefix("Unknown(")
                .and_then(|s| s.strip_suffix(')'))
            {
                if let Ok(code) = inner.trim().parse::<u8>() {
                    return Ok(LodLevel::Unknown(code));
                }
            }
            Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid LOD value: {other}")],
            })
        }
    }
}

/// Maps `LodLevel` to the abstract protocol LOD byte code.
#[must_use]
pub const fn lod_to_protocol_code(lod: LodLevel) -> u8 {
    match lod {
        LodLevel::Low => 0,
        LodLevel::Medium => 1,
        LodLevel::High => 2,
        LodLevel::Unknown(code) => code,
    }
}

/// Maps domain `PerformanceSettings` into `PerformanceSettingsDto`.
#[must_use]
pub fn performance_to_dto(perf: &PerformanceSettings) -> PerformanceSettingsDto {
    PerformanceSettingsDto {
        polling_rate_hz: perf.polling_rate_hz.as_hz(),
        lod: lod_to_string(perf.lod),
        motion_sync: perf.motion_sync,
        angle_snap: perf.angle_snap,
        ripple_control: perf.ripple_control,
        debounce_ms: perf.debounce_ms,
    }
}

/// Converts and validates `PerformanceSettingsDto` into `PerformanceSettings`.
pub fn performance_from_dto(
    dto: &PerformanceSettingsDto,
) -> Result<PerformanceSettings, DomainError> {
    let perf = PerformanceSettings {
        polling_rate_hz: PollingRate::try_from(dto.polling_rate_hz)?,
        lod: lod_from_string(&dto.lod)?,
        motion_sync: dto.motion_sync,
        angle_snap: dto.angle_snap,
        ripple_control: dto.ripple_control,
        debounce_ms: dto.debounce_ms,
    };
    perf.validate()?;
    Ok(perf)
}

/// Maps domain `ButtonAction` into `(action_kind, action_value)` pair.
#[must_use]
pub fn button_action_to_parts(action: &ButtonAction) -> (String, Option<String>) {
    match action {
        ButtonAction::PrimaryClick => ("PrimaryClick".to_string(), None),
        ButtonAction::SecondaryClick => ("SecondaryClick".to_string(), None),
        ButtonAction::MiddleClick => ("MiddleClick".to_string(), None),
        ButtonAction::Forward => ("Forward".to_string(), None),
        ButtonAction::Back => ("Back".to_string(), None),
        ButtonAction::ScrollUp => ("ScrollUp".to_string(), None),
        ButtonAction::ScrollDown => ("ScrollDown".to_string(), None),
        ButtonAction::DpiCycle => ("DpiCycle".to_string(), None),
        ButtonAction::DpiUp => ("DpiUp".to_string(), None),
        ButtonAction::DpiDown => ("DpiDown".to_string(), None),
        ButtonAction::KeyCombo(keys) => ("KeyCombo".to_string(), Some(keys.join("+"))),
        ButtonAction::Media(cmd) => ("Media".to_string(), Some(cmd.clone())),
        ButtonAction::MacroRef { macro_id } => ("MacroRef".to_string(), Some(macro_id.clone())),
        ButtonAction::Disabled => ("Disabled".to_string(), None),
    }
}

/// Maps a `ButtonAction` to an abstract numeric code for protocol serialization.
#[must_use]
pub const fn button_action_to_code(action: &ButtonAction) -> u16 {
    match action {
        ButtonAction::Disabled => 0,
        ButtonAction::PrimaryClick => 1,
        ButtonAction::SecondaryClick => 2,
        ButtonAction::MiddleClick => 3,
        ButtonAction::Forward => 4,
        ButtonAction::Back => 5,
        ButtonAction::ScrollUp => 6,
        ButtonAction::ScrollDown => 7,
        ButtonAction::DpiCycle => 8,
        ButtonAction::DpiUp => 9,
        ButtonAction::DpiDown => 10,
        ButtonAction::KeyCombo(_) => 11,
        ButtonAction::Media(_) => 12,
        ButtonAction::MacroRef { .. } => 13,
    }
}

/// Parses `(action_kind, action_value)` into domain `ButtonAction`.
pub fn button_action_from_parts(
    kind: &str,
    value: Option<&str>,
) -> Result<ButtonAction, DomainError> {
    match kind.trim() {
        "PrimaryClick" => Ok(ButtonAction::PrimaryClick),
        "SecondaryClick" => Ok(ButtonAction::SecondaryClick),
        "MiddleClick" => Ok(ButtonAction::MiddleClick),
        "Forward" => Ok(ButtonAction::Forward),
        "Back" => Ok(ButtonAction::Back),
        "ScrollUp" => Ok(ButtonAction::ScrollUp),
        "ScrollDown" => Ok(ButtonAction::ScrollDown),
        "DpiCycle" => Ok(ButtonAction::DpiCycle),
        "DpiUp" => Ok(ButtonAction::DpiUp),
        "DpiDown" => Ok(ButtonAction::DpiDown),
        "Disabled" => Ok(ButtonAction::Disabled),
        "KeyCombo" => {
            let keys: Vec<String> = value
                .unwrap_or_default()
                .split(['+', ','])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
            if keys.is_empty() {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec!["KeyCombo requires at least one key".to_string()],
                });
            }
            Ok(ButtonAction::KeyCombo(keys))
        }
        "Media" => {
            let media = value.unwrap_or_default().trim();
            if media.is_empty() {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec!["Media action requires target identifier".to_string()],
                });
            }
            Ok(ButtonAction::Media(media.to_string()))
        }
        "MacroRef" => {
            let macro_id = value.unwrap_or_default().trim();
            if macro_id.is_empty() {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec!["MacroRef requires macro_id".to_string()],
                });
            }
            Ok(ButtonAction::MacroRef {
                macro_id: macro_id.to_string(),
            })
        }
        other => Err(DomainError::ProfileValidationFailed {
            reasons: vec![format!("unsupported button action_kind: {other}")],
        }),
    }
}

/// Maps domain `ButtonMapping` into `ButtonMappingDto`.
#[must_use]
pub fn buttons_to_dto(mapping: &ButtonMapping) -> ButtonMappingDto {
    ButtonMappingDto {
        slots: mapping
            .slots
            .iter()
            .map(|slot| {
                let (action_kind, action_value) = button_action_to_parts(&slot.action);
                ButtonSlotDto {
                    physical_id: slot.physical_id,
                    action_kind,
                    action_value,
                }
            })
            .collect(),
    }
}

/// Converts and validates `ButtonMappingDto` into domain `ButtonMapping`.
pub fn buttons_from_dto(dto: &ButtonMappingDto) -> Result<ButtonMapping, DomainError> {
    if dto.slots.len() != PHYSICAL_BUTTON_COUNT {
        return Err(DomainError::ProfileValidationFailed {
            reasons: vec![format!(
                "expected exactly {PHYSICAL_BUTTON_COUNT} button slots, found {}",
                dto.slots.len()
            )],
        });
    }
    let vec_slots = dto
        .slots
        .iter()
        .map(|slot| {
            Ok(ButtonSlot {
                physical_id: slot.physical_id,
                action: button_action_from_parts(&slot.action_kind, slot.action_value.as_deref())?,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;

    let arr: [ButtonSlot; PHYSICAL_BUTTON_COUNT] =
        vec_slots
            .try_into()
            .map_err(|_| DomainError::ProfileValidationFailed {
                reasons: vec!["failed to convert 8 button slots".to_string()],
            })?;
    ButtonMapping::new(arr)
}

/// Maps domain `MacroDefinition` into `MacroDefinitionDto`.
#[must_use]
pub fn macro_to_dto(m: &MacroDefinition) -> MacroDefinitionDto {
    let repeat_mode = match m.repeat_mode {
        MacroRepeatMode::Once => "Once".to_string(),
        MacroRepeatMode::WhileHeld => "WhileHeld".to_string(),
        MacroRepeatMode::Toggle => "Toggle".to_string(),
        MacroRepeatMode::Count(n) => format!("Count({n})"),
    };
    let events = m
        .events
        .iter()
        .map(|ev| {
            let (kind, code) = match &ev.kind {
                MacroEventKind::KeyDown(c) => ("KeyDown", c.clone()),
                MacroEventKind::KeyUp(c) => ("KeyUp", c.clone()),
                MacroEventKind::MouseDown(c) => ("MouseDown", c.clone()),
                MacroEventKind::MouseUp(c) => ("MouseUp", c.clone()),
            };
            MacroEventDto {
                kind: kind.to_string(),
                code,
                delay_ms: ev.delay_ms,
            }
        })
        .collect();
    MacroDefinitionDto {
        id: m.id.clone(),
        name: m.name.clone(),
        repeat_mode,
        events,
    }
}

/// Converts and validates `MacroDefinitionDto` into `MacroDefinition`.
pub fn macro_from_dto(dto: &MacroDefinitionDto) -> Result<MacroDefinition, DomainError> {
    let repeat_mode = match dto.repeat_mode.trim() {
        "Once" => MacroRepeatMode::Once,
        "WhileHeld" => MacroRepeatMode::WhileHeld,
        "Toggle" => MacroRepeatMode::Toggle,
        other => {
            if let Some(inner) = other
                .strip_prefix("Count(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let count = inner.trim().parse::<u16>().map_err(|_| {
                    DomainError::ProfileValidationFailed {
                        reasons: vec![format!("invalid repeat count: {other}")],
                    }
                })?;
                MacroRepeatMode::Count(count)
            } else {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec![format!("invalid repeat_mode: {other}")],
                });
            }
        }
    };

    let events = dto
        .events
        .iter()
        .map(|ev| {
            let code = ev.code.trim();
            if code.is_empty() {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec!["macro event code cannot be empty".to_string()],
                });
            }
            let kind = match ev.kind.trim() {
                "KeyDown" => MacroEventKind::KeyDown(code.to_string()),
                "KeyUp" => MacroEventKind::KeyUp(code.to_string()),
                "MouseDown" => MacroEventKind::MouseDown(code.to_string()),
                "MouseUp" => MacroEventKind::MouseUp(code.to_string()),
                other => {
                    return Err(DomainError::ProfileValidationFailed {
                        reasons: vec![format!("invalid macro event kind: {other}")],
                    });
                }
            };
            Ok(MacroEvent {
                kind,
                delay_ms: ev.delay_ms,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;

    let def = MacroDefinition {
        id: dto.id.clone(),
        name: dto.name.clone(),
        repeat_mode,
        events,
    };
    def.validate()?;
    Ok(def)
}

/// Converts a `MacroDefinition` to abstract protocol event tuples `(kind_code, value, delay_ms)`.
#[must_use]
pub fn macro_events_to_protocol(m: &MacroDefinition) -> Vec<(u8, u16, u32)> {
    m.events
        .iter()
        .map(|ev| {
            let (kind_code, label) = match &ev.kind {
                MacroEventKind::KeyDown(c) => (1_u8, c.as_str()),
                MacroEventKind::KeyUp(c) => (2_u8, c.as_str()),
                MacroEventKind::MouseDown(c) => (3_u8, c.as_str()),
                MacroEventKind::MouseUp(c) => (4_u8, c.as_str()),
            };
            let code_val = label
                .bytes()
                .fold(0_u16, |acc, b| acc.wrapping_add(u16::from(b)));
            (kind_code, code_val, ev.delay_ms)
        })
        .collect()
}

/// Maps domain `DeviceProfile` into `DeviceProfileDto`.
#[must_use]
pub fn profile_to_dto(profile: &DeviceProfile) -> DeviceProfileDto {
    let source_origin = match profile.source_origin {
        ProfileOrigin::HardwareRead => "HardwareRead",
        ProfileOrigin::LocalSaved => "LocalSaved",
        ProfileOrigin::ImportedXml => "ImportedXml",
        ProfileOrigin::ImportedJson => "ImportedJson",
        ProfileOrigin::FactoryDefault => "FactoryDefault",
    }
    .to_string();

    DeviceProfileDto {
        schema_version: profile.schema_version.clone(),
        profile_name: profile.profile_name.clone(),
        dpi: dpi_to_dto(&profile.dpi),
        performance: performance_to_dto(&profile.performance),
        buttons: buttons_to_dto(&profile.buttons),
        macros: profile.macros.iter().map(macro_to_dto).collect(),
        source_origin,
    }
}

/// Converts and validates `DeviceProfileDto` into domain `DeviceProfile`.
pub fn profile_from_dto(dto: &DeviceProfileDto) -> Result<DeviceProfile, DomainError> {
    let source_origin = match dto.source_origin.trim() {
        "HardwareRead" => ProfileOrigin::HardwareRead,
        "LocalSaved" => ProfileOrigin::LocalSaved,
        "ImportedXml" => ProfileOrigin::ImportedXml,
        "ImportedJson" => ProfileOrigin::ImportedJson,
        "FactoryDefault" => ProfileOrigin::FactoryDefault,
        other => {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid profile source_origin: {other}")],
            });
        }
    };

    let profile = DeviceProfile {
        schema_version: dto.schema_version.clone(),
        profile_name: dto.profile_name.clone(),
        dpi: dpi_from_dto(&dto.dpi)?,
        performance: performance_from_dto(&dto.performance)?,
        buttons: buttons_from_dto(&dto.buttons)?,
        macros: dto
            .macros
            .iter()
            .map(macro_from_dto)
            .collect::<Result<Vec<_>, DomainError>>()?,
        source_origin,
    };
    profile.validate()?;
    Ok(profile)
}
