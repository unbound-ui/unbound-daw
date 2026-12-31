use super::{
    ClockDriftPllError, LockState, PllConfig, SecondOrderClockPll, simulate_constant_drift,
};

#[test]
fn default_config_is_valid_and_computes_expected_gains() {
    let config = PllConfig::default_48k();
    assert!(config.validate().is_ok());

    let pll = match SecondOrderClockPll::new(config) {
        Ok(value) => value,
        Err(err) => panic!("默认配置初始化失败: {}", err),
    };
    let gains = pll.gains();
    assert!(gains.dt_sec > 0.0);
    assert!(gains.kp > 0.0);
    assert!(gains.ki > 0.0);
    assert!((gains.omega_n - std::f64::consts::PI).abs() < 1e-12);
    assert_eq!(pll.lock_state(), LockState::Acquiring);
    assert_eq!(pll.current_ratio(), 1.0);
    assert_eq!(pll.current_ppm(), 0.0);
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut bad_sr = PllConfig::default_48k();
    bad_sr.sample_rate_hz = 1_000.0;
    let err = SecondOrderClockPll::new(bad_sr).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidSampleRate { .. })
    ));
    if let Some(message) = err.map(|e| e.to_string()) {
        assert!(message.contains("采样率"));
    }

    let mut bad_bw = PllConfig::default_48k();
    bad_bw.natural_frequency_hz = 100.0;
    let err = SecondOrderClockPll::new(bad_bw).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidBandwidth { .. })
    ));
    if let Some(message) = err.map(|e| e.to_string()) {
        assert!(message.contains("环路自然频率"));
    }

    let mut bad_damp = PllConfig::default_48k();
    bad_damp.damping_ratio = 0.05;
    let err = SecondOrderClockPll::new(bad_damp).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidDampingRatio { .. })
    ));

    let mut bad_target = PllConfig::default_48k();
    bad_target.target_buffer_frames = bad_target.buffer_capacity_frames as f64;
    let err = SecondOrderClockPll::new(bad_target).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidTargetBufferFrames { .. })
    ));

    let mut bad_max_ppm = PllConfig::default_48k();
    bad_max_ppm.max_ppm_offset = 10_000.0;
    let err = SecondOrderClockPll::new(bad_max_ppm).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidMaxPpmOffset { .. })
    ));

    let mut bad_confirm = PllConfig::default_48k();
    bad_confirm.lock_confirm_blocks = 0;
    let err = SecondOrderClockPll::new(bad_confirm).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidLockConfirmBlocks { .. })
    ));
}

#[test]
fn tracks_positive_clock_drift_and_locks() {
    let config = PllConfig::default_48k();
    let summary = match simulate_constant_drift(config, 120.0, 0.0, 4_000) {
        Ok(value) => value,
        Err(err) => panic!("正漂移仿真失败: {}", err),
    };
    assert_eq!(summary.final_lock_state, LockState::Locked);
    assert!(summary.settled_block.is_some());
    assert!(summary.ppm_error_abs < 1.0);
    assert!(summary.final_phase_error_frames.abs() < 1.0);
}

#[test]
fn tracks_negative_clock_drift_with_initial_offset() {
    let config = PllConfig::default_48k();
    let summary = match simulate_constant_drift(config, -85.0, -32.0, 4_000) {
        Ok(value) => value,
        Err(err) => panic!("负漂移仿真失败: {}", err),
    };
    assert_eq!(summary.final_lock_state, LockState::Locked);
    assert!(summary.ppm_error_abs < 1.0);
    assert!(summary.final_phase_error_frames.abs() < 1.0);
}

#[test]
fn saturates_and_marks_out_of_range_when_drift_exceeds_limit() {
    let mut config = PllConfig::default_48k();
    config.max_ppm_offset = 50.0;
    let summary = match simulate_constant_drift(config, 300.0, 40.0, 500) {
        Ok(value) => value,
        Err(err) => panic!("越界漂移仿真失败: {}", err),
    };
    assert!((summary.final_ppm - 50.0).abs() < 1e-6);
    assert_eq!(summary.final_lock_state, LockState::UnlockedOutOfRange);
}

#[test]
fn holdover_and_reset_restore_expected_state() {
    let config = PllConfig::default_48k();
    let mut pll = match SecondOrderClockPll::new(config) {
        Ok(value) => value,
        Err(err) => panic!("初始化失败: {}", err),
    };
    let step = pll.update_from_phase_error(10.0);
    assert!(step.is_ok());
    assert_eq!(pll.total_steps(), 1);
    assert!(pll.max_abs_phase_error_frames() >= 10.0);

    pll.enter_holdover();
    assert_eq!(pll.lock_state(), LockState::Holdover);

    pll.reset();
    assert_eq!(pll.lock_state(), LockState::Acquiring);
    assert_eq!(pll.total_steps(), 0);
    assert_eq!(pll.current_ppm(), 0.0);
    assert_eq!(pll.current_ratio(), 1.0);
    assert_eq!(pll.max_abs_phase_error_frames(), 0.0);
}

#[test]
fn nco_phase_step_wraps_fraction_and_counts_integer_advance() {
    let (frac, advance) = match SecondOrderClockPll::step_nco_phase(0.75, 1.0005) {
        Ok(value) => value,
        Err(err) => panic!("NCO 相位步进失败: {}", err),
    };
    assert_eq!(advance, 1);
    assert!((frac - 0.7505).abs() < 1e-12);

    let err = SecondOrderClockPll::step_nco_phase(-0.1, 1.0).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidPhaseError { .. })
    ));

    let err = SecondOrderClockPll::step_nco_phase(0.0, 0.0).err();
    assert!(matches!(
        err,
        Some(ClockDriftPllError::InvalidRatioInput { .. })
    ));
}

#[test]
fn rejects_non_finite_runtime_inputs() {
    let config = PllConfig::default_48k();
    let mut pll = match SecondOrderClockPll::new(config.clone()) {
        Ok(value) => value,
        Err(err) => panic!("初始化失败: {}", err),
    };
    assert!(matches!(
        pll.update_from_phase_error(f64::NAN),
        Err(ClockDriftPllError::InvalidPhaseError { .. })
    ));
    assert!(matches!(
        pll.update_from_buffer_level(f64::INFINITY),
        Err(ClockDriftPllError::InvalidBufferLevel { .. })
    ));
    assert!(matches!(
        simulate_constant_drift(config.clone(), f64::NAN, 0.0, 10),
        Err(ClockDriftPllError::InvalidDriftInput { .. })
    ));
    assert!(matches!(
        simulate_constant_drift(config, 10.0, 0.0, 0),
        Err(ClockDriftPllError::InvalidSimulationBlocks { .. })
    ));
}
