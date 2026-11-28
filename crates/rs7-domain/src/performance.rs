use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::DomainError;

/// Minimum allowed DPI setting (RF03).
pub const MIN_DPI: u16 = 50;
/// Maximum allowed DPI setting (RF03).
pub const MAX_DPI: u16 = 26_000;
/// Required DPI increment step (RF03).
pub const DPI_STEP: u16 = 50;
/// Maximum number of DPI stages (RF03).
pub const MAX_DPI_STAGES: usize = 6;
/// Maximum click debounce duration in milliseconds (RF06).
pub const MAX_DEBOUNCE_MS: u8 = 20;

/// RGB color used as DPI stage indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
}

impl RgbColor {
    /// Formats color as `#RRGGBB` uppercase hex string.
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Parses `#RRGGBB` hex string into `RgbColor`.
    pub fn from_hex(hex: &str) -> Result<Self, DomainError> {
        let stripped = hex.strip_prefix('#').unwrap_or(hex);
        if stripped.len() != 6 {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid RGB hex color: {hex}")],
            });
        }
        let r = u8::from_str_radix(&stripped[0..2], 16).map_err(|_| {
            DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid RGB red channel in {hex}")],
            }
        })?;
        let g = u8::from_str_radix(&stripped[2..4], 16).map_err(|_| {
            DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid RGB green channel in {hex}")],
            }
        })?;
        let b = u8::from_str_radix(&stripped[4..6], 16).map_err(|_| {
            DomainError::ProfileValidationFailed {
                reasons: vec![format!("invalid RGB blue channel in {hex}")],
            }
        })?;
        Ok(Self { r, g, b })
    }
}

/// Single DPI stage configuration (`data-model.md §1.4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage {
    /// 1-based stage index (`1..=6`).
    pub index: u8,
    /// Sensitivity in DPI (`50..=26000` in steps of `50`).
    pub dpi: u16,
    /// Indicator RGB color.
    pub color_rgb: RgbColor,
    /// Whether this stage is active in DPI cycling.
    pub enabled: bool,
}

impl DpiStage {
    /// Validates stage index and DPI value constraints.
    pub fn validate(&self) -> Result<(), DomainError> {
        if !(1..=MAX_DPI_STAGES as u8).contains(&self.index) {
            return Err(DomainError::InvalidDpiStageCount {
                count: usize::from(self.index),
            });
        }
        if !(MIN_DPI..=MAX_DPI).contains(&self.dpi) || self.dpi % DPI_STEP != 0 {
            return Err(DomainError::InvalidDpiValue { value: self.dpi });
        }
        Ok(())
    }
}

/// DPI configuration grouping 1..=6 stages (`data-model.md §1.4`).
///
/// Factory default DPI values are NOT assumed here and must be loaded from
/// reverse-engineering evidence or user/device profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiConfiguration {
    /// Configured DPI stages (`1..=6`).
    pub stages: Vec<DpiStage>,
    /// 0-based active stage index (`< stages.len()`).
    pub active_stage_index: u8,
}

impl DpiConfiguration {
    /// Validates and constructs a `DpiConfiguration`.
    pub fn new(stages: Vec<DpiStage>, active_stage_index: u8) -> Result<Self, DomainError> {
        let cfg = Self {
            stages,
            active_stage_index,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates stage count, unique indices, DPI bounds/steps, and active stage invariant.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.stages.is_empty() || self.stages.len() > MAX_DPI_STAGES {
            return Err(DomainError::InvalidDpiStageCount {
                count: self.stages.len(),
            });
        }
        let mut seen = HashSet::new();
        let mut any_enabled = false;
        for stage in &self.stages {
            stage.validate()?;
            if !seen.insert(stage.index) {
                return Err(DomainError::ProfileValidationFailed {
                    reasons: vec![format!("duplicate DPI stage index {}", stage.index)],
                });
            }
            any_enabled |= stage.enabled;
        }
        if !any_enabled {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec!["at least one DPI stage must remain enabled".to_string()],
            });
        }
        if usize::from(self.active_stage_index) >= self.stages.len() {
            return Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!(
                    "active_stage_index {} out of bounds for {} stages",
                    self.active_stage_index,
                    self.stages.len()
                )],
            });
        }
        Ok(())
    }
}

/// Allowed USB/wireless polling rates in Hz (RF04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PollingRate {
    /// 125 Hz (8 ms interval).
    Hz125 = 125,
    /// 250 Hz (4 ms interval).
    Hz250 = 250,
    /// 500 Hz (2 ms interval).
    Hz500 = 500,
    /// 1,000 Hz (1 ms interval).
    Hz1000 = 1000,
    /// 2,000 Hz (0.5 ms interval).
    Hz2000 = 2000,
    /// 4,000 Hz (0.25 ms interval).
    Hz4000 = 4000,
    /// 8,000 Hz (0.125 ms interval).
    Hz8000 = 8000,
}

impl PollingRate {
    /// Returns numeric frequency in Hz.
    #[must_use]
    pub const fn as_hz(self) -> u16 {
        self as u16
    }
}

impl TryFrom<u16> for PollingRate {
    type Error = DomainError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            125 => Ok(Self::Hz125),
            250 => Ok(Self::Hz250),
            500 => Ok(Self::Hz500),
            1000 => Ok(Self::Hz1000),
            2000 => Ok(Self::Hz2000),
            4000 => Ok(Self::Hz4000),
            8000 => Ok(Self::Hz8000),
            other => Err(DomainError::ProfileValidationFailed {
                reasons: vec![format!("unsupported polling rate: {other} Hz")],
            }),
        }
    }
}

/// Lift-Off Distance discrete level (`data-model.md §1.5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LodLevel {
    /// Low lift-off distance.
    Low,
    /// Medium lift-off distance.
    Medium,
    /// High lift-off distance.
    High,
    /// Unmapped raw protocol value kept explicit per Constitution Principle IX.
    Unknown(u8),
}

/// Sensor and response settings (`data-model.md §1.5`, RF04–RF06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceSettings {
    /// Selected polling rate (`125..=8000` Hz).
    pub polling_rate_hz: PollingRate,
    /// Lift-Off Distance level.
    pub lod: LodLevel,
    /// Motion Sync flag.
    pub motion_sync: bool,
    /// Angle Snap flag.
    pub angle_snap: bool,
    /// Ripple Control flag.
    pub ripple_control: bool,
    /// Click debounce time in ms (`0..=20`).
    pub debounce_ms: u8,
}

impl PerformanceSettings {
    /// Validates `PerformanceSettings` constraints.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.debounce_ms > MAX_DEBOUNCE_MS {
            return Err(DomainError::InvalidDebounce {
                ms: self.debounce_ms,
            });
        }
        Ok(())
    }
}
