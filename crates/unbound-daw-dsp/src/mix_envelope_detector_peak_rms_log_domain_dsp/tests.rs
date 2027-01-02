use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    let diff = abs_f64(actual - expected);
    assert!(
        diff <= tol,
        "预期 {expected:.6}，实际 {actual:.6}，偏差 {diff:.6} 超出容差 {tol:.6}"
    );
}

#[test]
fn math_helpers_accuracy() {
    assert_close(ln_f64(1.0), 0.0, 1e-14);
    assert_close(ln_f64(core::f64::consts::E), 1.0, 1e-13);
    assert_close(ln_f64(2.0), core::f64::consts::LN_2, 1e-13);
    assert_close(ln_f64(10.0), core::f64::consts::LN_10, 1e-13);
    assert_close(exp_f64(0.0), 1.0, 1e-14);
    assert_close(exp_f64(1.0), core::f64::consts::E, 1e-13);
    assert_close(exp_f64(-1.0), 1.0 / core::f64::consts::E, 1e-13);
    assert_close(sqrt_f64(4.0), 2.0, 1e-13);
    assert_close(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1e-13);
    assert_close(db_to_linear(0.0), 1.0, 1e-13);
    assert_close(db_to_linear(-6.020599913279624), 0.5, 1e-12);
    assert_close(
        linear_to_db(0.5, -120.0, db_to_linear(-120.0)),
        -6.020599913279624,
        1e-11,
    );
    assert_close(db_to_linear(-120.0), 1e-6, 1e-16);
}

#[test]
fn config_validation_chinese_errors() {
    let mut cfg = DetectorConfig::default();
    cfg.sample_rate_hz = 0.0;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidSampleRate);
    assert!(err.message_zh().contains("采样率"));

    let mut cfg = DetectorConfig::default();
    cfg.attack_ms = 0.0;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidAttackTime);
    assert!(err.message_zh().contains("起音"));

    let mut cfg = DetectorConfig::default();
    cfg.release_ms = 9999.0;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidReleaseTime);
    assert!(err.message_zh().contains("释放"));

    let mut cfg = DetectorConfig::default();
    cfg.rms_window_ms = 0.1;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidRmsWindow);
    assert!(err.message_zh().contains("均方根"));

    let mut cfg = DetectorConfig::default();
    cfg.peak_rms_blend = 1.5;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidPeakRmsBlend);
    assert!(err.message_zh().contains("混合"));

    let mut cfg = DetectorConfig::default();
    cfg.floor_db = -10.0;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidFloorDb);
    assert!(err.message_zh().contains("底噪"));

    let mut cfg = DetectorConfig::default();
    cfg.stereo_link = -0.1;
    let err = LogDomainEnvelopeDetector::new(cfg).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::InvalidStereoLink);
    assert!(err.message_zh().contains("立体声"));
}

#[test]
fn peak_mode_tracks_step_and_decays() {
    let cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::Peak,
        topology: BallisticsTopology::Decoupled,
        attack_ms: 0.1,
        release_ms: 50.0,
        hold_ms: 0.0,
        floor_db: -120.0,
        ..DetectorConfig::default()
    };
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    let mut out = 0.0;
    for _ in 0..480 {
        out = det.process_sample(1.0);
    }
    assert_close(out, 0.0, 0.05);

    let after_attack = det.current_envelope_db();
    for _ in 0..2400 {
        out = det.process_sample(0.0);
    }
    assert!(out < after_attack - 30.0);
    assert!(out > -120.0);
}

#[test]
fn rms_mode_converges_on_sine_wave() {
    let cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::Rms,
        topology: BallisticsTopology::Decoupled,
        attack_ms: 1.0,
        release_ms: 10.0,
        rms_window_ms: 20.0,
        floor_db: -120.0,
        ..DetectorConfig::default()
    };
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    let freq = 1000.0;
    let two_pi = 2.0 * core::f64::consts::PI;
    let mut env_db = -120.0;
    for n in 0..48_000 {
        let phase = (n as f64) * freq / 48_000.0;
        let frac = phase - (phase as u64 as f64);
        let s = fast_sine(two_pi * frac);
        env_db = det.process_sample(s);
    }
    assert_close(env_db, -3.0103, 0.15);
    assert_close(det.current_crest_factor_db(), 3.0103, 0.35);
}

fn fast_sine(x: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let mut t = x;
    while t > pi {
        t -= 2.0 * pi;
    }
    while t < -pi {
        t += 2.0 * pi;
    }
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut k = 1.0;
    while k <= 7.0 {
        term *= -t2 / ((2.0 * k) * (2.0 * k + 1.0));
        sum += term;
        k += 1.0;
    }
    sum
}

#[test]
fn hold_time_preserves_envelope_before_release() {
    let cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::Peak,
        attack_ms: 0.05,
        release_ms: 40.0,
        hold_ms: 10.0,
        floor_db: -120.0,
        ..DetectorConfig::default()
    };
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    for _ in 0..100 {
        det.process_sample(0.5);
    }
    let peak_before_hold = det.current_envelope_db();
    for _ in 0..400 {
        det.process_sample(0.0);
    }
    assert!(det.telemetry().is_holding);
    assert_close(det.current_envelope_db(), peak_before_hold, 1e-6);

    for _ in 0..400 {
        det.process_sample(0.0);
    }
    assert!(!det.telemetry().is_holding);
    assert!(det.current_envelope_db() < peak_before_hold - 5.0);
}

#[test]
fn stereo_link_and_dual_mono_behavior() {
    let linked_cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::Peak,
        attack_ms: 0.1,
        release_ms: 100.0,
        stereo_link: 1.0,
        ..DetectorConfig::default()
    };
    let mut linked = LogDomainEnvelopeDetector::new(linked_cfg).unwrap();
    let mut l_db = 0.0;
    let mut r_db = 0.0;
    for _ in 0..200 {
        let pair = linked.process_stereo_frame(1.0, 0.0);
        l_db = pair.0;
        r_db = pair.1;
    }
    assert_close(l_db, r_db, 1e-9);

    let unlinked_cfg = DetectorConfig {
        stereo_link: 0.0,
        ..linked_cfg
    };
    let mut unlinked = LogDomainEnvelopeDetector::new(unlinked_cfg).unwrap();
    for _ in 0..200 {
        let pair = unlinked.process_stereo_frame(1.0, 0.0);
        l_db = pair.0;
        r_db = pair.1;
    }
    assert!(l_db > -1.0);
    assert_close(r_db, -120.0, 1e-6);
}

#[test]
fn program_dependent_release_accelerates_on_high_crest() {
    let cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::Peak,
        topology: BallisticsTopology::ProgramDependent,
        attack_ms: 0.1,
        release_ms: 200.0,
        rms_window_ms: 30.0,
        auto_release_strength: 1.0,
        crest_smoothing_ms: 10.0,
        ..DetectorConfig::default()
    };
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    det.process_sample(1.0);
    for _ in 0..480 {
        det.process_sample(0.0);
    }
    let tel = det.telemetry();
    assert!(tel.crest_factor_db > 6.0);
    assert!(tel.dynamic_release_ms < 200.0);
}

#[test]
fn branching_and_dual_stage_modes_stay_finite() {
    let cfg = DetectorConfig {
        sample_rate_hz: 48_000.0,
        mode: DetectionMode::DualStage,
        topology: BallisticsTopology::Branching,
        attack_ms: 2.0,
        release_ms: 80.0,
        rms_window_ms: 15.0,
        peak_rms_blend: 0.6,
        dc_block_enabled: true,
        ..DetectorConfig::default()
    };
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    let input = [0.0, f64::NAN, f64::INFINITY, 0.8, -0.8, 0.2, 0.0];
    let mut out = [0.0; 7];
    det.process_block_db(&input, &mut out).unwrap();
    assert_eq!(det.telemetry().non_finite_sanitized_count, 2);
    for v in out {
        assert!(v.is_finite());
        assert!(v >= -120.0);
    }

    let mut out_short = [0.0; 3];
    let err = det.process_block_db(&input, &mut out_short).unwrap_err();
    assert_eq!(err, EnvelopeDetectorError::BufferLengthMismatch);
}

#[test]
fn block_linear_and_f32_processing_and_reset() {
    let cfg = DetectorConfig::default();
    let mut det = LogDomainEnvelopeDetector::new(cfg).unwrap();
    let input = [0.5; 64];
    let mut out_lin = [0.0; 64];
    det.process_block_linear(&input, &mut out_lin).unwrap();
    assert!(out_lin[63] > 0.0);

    let input_f32 = [0.25_f32; 32];
    let mut out_f32 = [0.0_f32; 32];
    det.process_block_f32_db(&input_f32, &mut out_f32).unwrap();
    assert!(out_f32[31].is_finite());

    det.reset();
    assert_eq!(det.telemetry().processed_frames, 0);
    assert_close(det.current_envelope_db(), -120.0, 1e-9);
}
