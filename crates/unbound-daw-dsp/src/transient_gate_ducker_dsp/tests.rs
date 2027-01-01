use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = DuckerConfig::default();
    assert!(cfg.validate().is_ok());
    let ducker = TransientGateDucker::new(cfg);
    assert!(ducker.is_ok());
}

#[test]
fn invalid_config_returns_chinese_error() {
    let mut cfg = DuckerConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = TransientGateDucker::new(cfg).err();
    assert_eq!(err, Some(DuckerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(!e.message_zh().is_ascii());
    }
}

#[test]
fn bypass_passes_signal_unchanged() {
    let cfg = DuckerConfig {
        bypass: true,
        ..DuckerConfig::default()
    };
    let Ok(mut ducker) = TransientGateDucker::new(cfg) else {
        return;
    };
    let (l, r) = ducker.process_frame(0.25, -0.5);
    assert_eq!(l, 0.25);
    assert_eq!(r, -0.5);
    assert_eq!(ducker.telemetry().gain_reduction_db, 0.0);
}

#[test]
fn internal_transient_triggers_ducking() {
    let cfg = DuckerConfig {
        transient_threshold_db: 4.0,
        duck_depth_db: 12.0,
        attack_ms: 1.0,
        hold_ms: 20.0,
        release_ms: 80.0,
        gate_threshold_db: -80.0,
        ..DuckerConfig::default()
    };
    let Ok(mut ducker) = TransientGateDucker::new(cfg) else {
        return;
    };
    for _ in 0..256 {
        let _ = ducker.process_frame(0.01, 0.01);
    }
    for _ in 0..64 {
        let _ = ducker.process_frame(0.9, 0.9);
    }
    let tel = ducker.telemetry();
    assert!(tel.trigger_count >= 1);
    assert!(tel.peak_gain_reduction_db > 1.0);
}

#[test]
fn external_key_triggers_ducking_on_quiet_program() {
    let cfg = DuckerConfig {
        trigger_mode: TriggerMode::ExternalKey,
        transient_threshold_db: 4.0,
        duck_depth_db: 10.0,
        attack_ms: 1.0,
        hold_ms: 15.0,
        release_ms: 60.0,
        gate_threshold_db: -80.0,
        ..DuckerConfig::default()
    };
    let Ok(mut ducker) = TransientGateDucker::new(cfg) else {
        return;
    };
    for _ in 0..128 {
        let _ = ducker.process_frame_with_key(0.1, 0.1, 0.005, 0.005);
    }
    for _ in 0..64 {
        let _ = ducker.process_frame_with_key(0.1, 0.1, 0.95, 0.95);
    }
    let tel = ducker.telemetry();
    assert!(tel.trigger_count >= 1);
    assert!(tel.gain_reduction_db > 0.5);
}

#[test]
fn gate_attenuates_below_threshold() {
    let cfg = DuckerConfig {
        gate_threshold_db: -30.0,
        gate_range_db: 24.0,
        hysteresis_db: 3.0,
        duck_depth_db: 0.0,
        ..DuckerConfig::default()
    };
    let Ok(mut ducker) = TransientGateDucker::new(cfg) else {
        return;
    };
    for _ in 0..512 {
        let _ = ducker.process_frame(0.001, 0.001);
    }
    assert!(ducker.telemetry().gain_reduction_db > 10.0);
}

#[test]
fn sanitizes_non_finite_samples() {
    let Ok(mut ducker) = TransientGateDucker::new(DuckerConfig::default()) else {
        return;
    };
    let (l, r) = ducker.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert!(ducker.telemetry().sanitized_samples >= 2);
}

#[test]
fn process_block_validates_lengths() {
    let Ok(mut ducker) = TransientGateDucker::new(DuckerConfig::default()) else {
        return;
    };
    let mut left = [0.1_f32; 8];
    let mut right = [0.1_f32; 7];
    let res = ducker.process_block(&mut left, &mut right, None, None);
    assert_eq!(res, Err(DuckerError::ChannelLengthMismatch));
}
