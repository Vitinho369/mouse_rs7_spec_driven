use rs7_domain::{
    DomainError, DpiConfiguration, DpiStage, LodLevel, PerformanceSettings, PollingRate, RgbColor,
};

fn stage(index: u8, dpi: u16) -> DpiStage {
    DpiStage {
        index,
        dpi,
        color_rgb: RgbColor {
            r: 0x10,
            g: 0x80,
            b: 0xFF,
        },
        enabled: true,
    }
}

#[test]
fn dpi_configuration_accepts_valid_boundaries_and_six_stages() {
    let stages = vec![
        stage(1, 50),
        stage(2, 800),
        stage(3, 1600),
        stage(4, 3200),
        stage(5, 12000),
        stage(6, 26000),
    ];
    let cfg = DpiConfiguration::new(stages, 5).expect("valid 6-stage boundary DPI config");
    assert_eq!(cfg.stages.len(), 6);
    assert_eq!(cfg.active_stage_index, 5);
}

#[test]
fn dpi_configuration_rejects_out_of_range_non_step_and_over_six_stages() {
    assert_eq!(
        DpiConfiguration::new(vec![stage(1, 0)], 0),
        Err(DomainError::InvalidDpiValue { value: 0 })
    );
    assert_eq!(
        DpiConfiguration::new(vec![stage(1, 26_050)], 0),
        Err(DomainError::InvalidDpiValue { value: 26_050 })
    );
    assert_eq!(
        DpiConfiguration::new(vec![stage(1, 825)], 0),
        Err(DomainError::InvalidDpiValue { value: 825 })
    );
    assert_eq!(
        DpiConfiguration::new(vec![], 0),
        Err(DomainError::InvalidDpiStageCount { count: 0 })
    );

    let too_many = (1..=7).map(|i| stage(i, 800)).collect();
    assert_eq!(
        DpiConfiguration::new(too_many, 0),
        Err(DomainError::InvalidDpiStageCount { count: 7 })
    );
}

#[test]
fn polling_rate_and_debounce_enforce_specification_limits() {
    for hz in [125, 250, 500, 1000, 2000, 4000, 8000] {
        let rate = PollingRate::try_from(hz).expect("supported polling rate");
        assert_eq!(rate.as_hz(), hz);
    }
    assert!(PollingRate::try_from(750).is_err());

    let valid_perf = PerformanceSettings {
        polling_rate_hz: PollingRate::Hz1000,
        lod: LodLevel::Low,
        motion_sync: true,
        angle_snap: false,
        ripple_control: false,
        debounce_ms: 20,
    };
    assert!(valid_perf.validate().is_ok());

    let invalid_perf = PerformanceSettings {
        debounce_ms: 21,
        ..valid_perf
    };
    assert_eq!(
        invalid_perf.validate(),
        Err(DomainError::InvalidDebounce { ms: 21 })
    );
}
