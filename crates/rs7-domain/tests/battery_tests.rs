use rs7_domain::{BatteryReadStatus, BatteryState};

#[test]
fn battery_starts_in_waiting_initial_reading_state() {
    let battery = BatteryState::new();
    assert_eq!(battery.status, BatteryReadStatus::WaitingInitialReading);
    assert_eq!(battery.percentage, None);
    assert_eq!(battery.is_charging, None);
    assert_eq!(battery.raw_percentage, None);
    assert_eq!(battery.updated_at_ms, None);
}

#[test]
fn battery_accepts_first_valid_reading_immediately_and_filters_transient_spikes() {
    let mut battery = BatteryState::new();

    // First sample accepted immediately (`< 5 s` initial display requirement).
    battery.record_sample(100, false, 1_000);
    assert_eq!(battery.status, BatteryReadStatus::Valid);
    assert_eq!(battery.percentage, Some(100));

    // Single transient voltage drop (100% -> 80% -> 100%) must not flicker UI.
    battery.record_sample(80, false, 6_000);
    assert_eq!(battery.percentage, Some(100));
    assert_eq!(battery.raw_percentage, Some(80));

    battery.record_sample(100, false, 11_000);
    assert_eq!(battery.percentage, Some(100));
}

#[test]
fn battery_promotes_persistent_change_and_immediate_charging_transition() {
    let mut battery = BatteryState::new();
    battery.record_sample(100, false, 1_000);

    // 3 consecutive samples around 80% confirm genuine new level.
    battery.record_sample(80, false, 6_000);
    assert_eq!(battery.percentage, Some(100));
    battery.record_sample(80, false, 11_000);
    assert_eq!(battery.percentage, Some(100));
    battery.record_sample(80, false, 16_000);
    assert_eq!(battery.percentage, Some(80));

    // Gradual discharge within <= 5% updates immediately.
    battery.record_sample(76, false, 21_000);
    assert_eq!(battery.percentage, Some(76));

    // Charging state transition updates immediately.
    battery.record_sample(90, true, 22_000);
    assert_eq!(battery.is_charging, Some(true));
    assert_eq!(battery.percentage, Some(90));
}
