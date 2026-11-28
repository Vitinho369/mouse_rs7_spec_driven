use serde::{Deserialize, Serialize};

/// Lifecycle status of battery telemetry readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryReadStatus {
    /// Initial state before the first valid reading arrives (`"--%"`).
    WaitingInitialReading,
    /// Stabilized valid reading ready for display.
    Valid,
    /// Temporarily unavailable (e.g., after disconnect).
    Unavailable,
    /// Telemetry unsupported or unverified on the active connection mode.
    Unsupported,
}

/// Hysteresis and consecutive-confirmation filter for noisy battery voltage readings.
///
/// # Technical Justification
/// Wireless gaming mice experience brief battery terminal voltage sag during
/// high-current RF TX bursts, optical sensor wake-ups, or LED spikes. Quantized
/// firmware voltage-to-percent tables can therefore emit transient drops (e.g.
/// `100% -> 80% -> 100%`). Requiring `required_confirmations` consecutive samples
/// inside `band_tolerance` for abrupt deltas (`> abrupt_delta_threshold`) prevents
/// UI flicker while accepting gradual discharge and charger state transitions immediately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StabilityWindow {
    /// Minimum consecutive consistent samples required to accept an abrupt percentage jump.
    pub required_confirmations: u8,
    /// Delta threshold above which confirmation is required.
    pub abrupt_delta_threshold: u8,
    /// Tolerance band around the candidate target percentage.
    pub band_tolerance: u8,
    candidate_percentage: Option<u8>,
    candidate_hits: u8,
}

impl Default for StabilityWindow {
    fn default() -> Self {
        Self::new(3, 5, 5)
    }
}

impl StabilityWindow {
    /// Creates a new stability filter window.
    #[must_use]
    pub const fn new(
        required_confirmations: u8,
        abrupt_delta_threshold: u8,
        band_tolerance: u8,
    ) -> Self {
        Self {
            required_confirmations: if required_confirmations == 0 {
                1
            } else {
                required_confirmations
            },
            abrupt_delta_threshold,
            band_tolerance,
            candidate_percentage: None,
            candidate_hits: 0,
        }
    }

    /// Resets candidate tracking when switching devices or clearing telemetry.
    pub fn reset(&mut self) {
        self.candidate_percentage = None;
        self.candidate_hits = 0;
    }

    fn evaluate(&mut self, current: Option<u8>, raw: u8, charging_changed: bool) -> u8 {
        let clamped = raw.min(100);
        let Some(prev) = current else {
            self.reset();
            return clamped;
        };

        if charging_changed || prev.abs_diff(clamped) <= self.abrupt_delta_threshold {
            self.reset();
            return clamped;
        }

        match self.candidate_percentage {
            Some(target) if target.abs_diff(clamped) <= self.band_tolerance => {
                self.candidate_hits = self.candidate_hits.saturating_add(1);
                if self.candidate_hits >= self.required_confirmations {
                    self.reset();
                    clamped
                } else {
                    prev
                }
            }
            _ => {
                self.candidate_percentage = Some(clamped);
                self.candidate_hits = 1;
                if self.required_confirmations <= 1 {
                    self.reset();
                    clamped
                } else {
                    prev
                }
            }
        }
    }
}

/// Domain battery telemetry state (RF02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryState {
    /// Current telemetry status (`WaitingInitialReading` before first valid packet).
    pub status: BatteryReadStatus,
    /// Stabilized battery percentage (`0..=100`) when `Valid`.
    pub percentage: Option<u8>,
    /// Active charging indicator when reported by the device.
    pub is_charging: Option<bool>,
    /// Last unfiltered raw percentage sample for inspector/diagnostics.
    pub raw_percentage: Option<u8>,
    /// Timestamp of the last accepted telemetry update in Unix ms.
    pub updated_at_ms: Option<u64>,
    /// Anti-noise stability filter state.
    pub stability_window: StabilityWindow,
}

impl Default for BatteryState {
    fn default() -> Self {
        Self::new()
    }
}

impl BatteryState {
    /// Initializes telemetry in `WaitingInitialReading` (`"--%"`) before first reading.
    #[must_use]
    pub fn new() -> Self {
        Self {
            status: BatteryReadStatus::WaitingInitialReading,
            percentage: None,
            is_charging: None,
            raw_percentage: None,
            updated_at_ms: None,
            stability_window: StabilityWindow::default(),
        }
    }

    /// Processes a raw battery sample through the stability filter.
    pub fn record_sample(&mut self, raw_percentage: u8, is_charging: bool, timestamp_ms: u64) {
        let clamped_raw = raw_percentage.min(100);
        let charging_changed = self
            .is_charging
            .is_some_and(|prev_charging| prev_charging != is_charging);

        let stabilized =
            self.stability_window
                .evaluate(self.percentage, clamped_raw, charging_changed);

        self.status = BatteryReadStatus::Valid;
        self.percentage = Some(stabilized);
        self.is_charging = Some(is_charging);
        self.raw_percentage = Some(clamped_raw);
        self.updated_at_ms = Some(timestamp_ms);
    }

    /// Marks telemetry as temporarily unavailable (e.g. after disconnection).
    pub fn mark_unavailable(&mut self) {
        self.status = BatteryReadStatus::Unavailable;
        self.stability_window.reset();
    }

    /// Marks telemetry as unsupported on the active mode (e.g. BLE without battery channel).
    pub fn mark_unsupported(&mut self) {
        self.status = BatteryReadStatus::Unsupported;
        self.percentage = None;
        self.is_charging = None;
        self.stability_window.reset();
    }
}
