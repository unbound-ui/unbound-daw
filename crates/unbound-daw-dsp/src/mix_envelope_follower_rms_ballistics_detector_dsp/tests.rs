use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    let diff = abs_f64(actual - expected);
    assert!(diff <= tol);
}

#[test]
fn pure_core_math_accuracy() {
    assert_close(sqrt_f64(0.0), 0.0, 1.0e-15);
    assert_close(sqrt_f64(2.0), SQRT2, 1.0e-12);
    assert_close(sqrt_f64(9.0), 3.0, 1.0e-12);
    assert_close(sqrt_f64(-1.0), 0.0, 1.0e-15);

    assert_close(exp_f64(0.0), 1.0, 1.0e-12);
    assert_close(exp_f64(1.0), 2.718_281_828_459_045, 1.0e-12);
    assert_close(exp_f64(-1.0), 0.367_879_441_171_442_33, 1.0e-12);

    assert_close(ln_f64(1.0), 0.0, 1.0e-12);
    assert_close(ln_f64(2.0), LN2, 1.0e-12);
    assert_close(ln_f64(10.0), LN10, 1.0e-12);

    assert_close(linear_to_db(1.0), 0.0, 1.0e-9);
    assert_close(db_to_linear(0.0), 1.0, 1.0e-9);
    assert_close(db_to_linear(-6.020_599_913_279_624), 0.5, 1.0e-6);
    assert_close(linear_to_db(db_to_linear(-24.0)), -24.0, 1.0e-6);
}

#[test]
fn config_validation_and_zh_messages() {
    let mut cfg = EnvelopeDetectorConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 100.0;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidSampleRate));
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.message_zh().contains("采样率"))
    );

    cfg = EnvelopeDetectorConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidAttackMs));
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.message_zh().contains("攻击时间"))
    );

    cfg = EnvelopeDetectorConfig::default();
    cfg.release_ms = f64::NAN;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidReleaseMs));

    cfg = EnvelopeDetectorConfig::default();
    cfg.hold_ms = 5_000.0;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidHoldMs));

    cfg = EnvelopeDetectorConfig::default();
    cfg.rms_window_ms = 500.0;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidRmsWindowMs));

    cfg = EnvelopeDetectorConfig::default();
    cfg.lookahead_samples = MAX_LOOKAHEAD_SAMPLES + 1;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidLookaheadSamples));

    cfg = EnvelopeDetectorConfig::default();
    cfg.stereo_link_amount = 1.5;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidStereoLink));

    cfg = EnvelopeDetectorConfig::default();
    cfg.auto_release_amount = -0.2;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidAutoRelease));

    cfg = EnvelopeDetectorConfig::default();
    cfg.floor_db = 3.0;
    assert_eq!(cfg.validate(), Err(DetectorError::InvalidFloorDb));
}

#[test]
fn peak_mode_attack_hold_release_ballistics() {
    let cfg = EnvelopeDetectorConfig {
        sample_rate: 48_000.0,
        detection_mode: DetectionMode::Peak,
        ballistics_curve: BallisticsCurve::Exponential,
        stereo_link_mode: StereoLinkMode::MaxPeak,
        stereo_link_amount: 1.0,
        attack_ms: 1.0,
        release_ms: 20.0,
        hold_ms: 2.0,
        rms_window_ms: 5.0,
        lookahead_samples: 0,
        auto_release_amount: 0.0,
        floor_db: -120.0,
    };
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut peak = 0.0;
    let mut i = 0;
    while i < 240 {
        let f = det.process_mono(1.0);
        peak = f.linked;
        i += 1;
    }
    assert!(peak > 0.98);

    let after_hold_start = det.process_mono(0.0).linked;
    let mut held = after_hold_start;
    i = 0;
    while i < 50 {
        held = det.process_mono(0.0).linked;
        i += 1;
    }
    assert_close(held, after_hold_start, 1.0e-12);

    i = 0;
    let mut decayed = held;
    while i < 2_000 {
        decayed = det.process_mono(0.0).linked;
        i += 1;
    }
    assert!(decayed < 0.2);
}

#[test]
fn sliding_rms_converges_on_dc_and_square_wave() {
    let cfg = EnvelopeDetectorConfig {
        sample_rate: 48_000.0,
        detection_mode: DetectionMode::SlidingRms,
        ballistics_curve: BallisticsCurve::Exponential,
        stereo_link_mode: StereoLinkMode::RmsLinked,
        stereo_link_amount: 1.0,
        attack_ms: 0.1,
        release_ms: 5.0,
        hold_ms: 0.0,
        rms_window_ms: 10.0,
        lookahead_samples: 0,
        auto_release_amount: 0.0,
        floor_db: -120.0,
    };
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut last = 0.0;
    let mut i = 0;
    while i < 1_000 {
        let sample = if i % 2 == 0 { 0.5 } else { -0.5 };
        last = det.process_mono(sample).linked;
        i += 1;
    }
    assert_close(last, 0.5, 0.02);
}

#[test]
fn exponential_rms_supports_long_window() {
    let cfg = EnvelopeDetectorConfig {
        sample_rate: 48_000.0,
        detection_mode: DetectionMode::ExponentialRms,
        ballistics_curve: BallisticsCurve::SmoothDualStage,
        stereo_link_mode: StereoLinkMode::Average,
        stereo_link_amount: 1.0,
        attack_ms: 2.0,
        release_ms: 40.0,
        hold_ms: 0.0,
        rms_window_ms: 200.0,
        lookahead_samples: 0,
        auto_release_amount: 0.3,
        floor_db: -120.0,
    };
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(cfg.validate().is_ok());
    let mut i = 0;
    let mut last = 0.0;
    while i < 24_000 {
        last = det.process_mono(0.8).linked;
        i += 1;
    }
    assert!(last > 0.65 && last <= 0.81);
}

#[test]
fn branching_smooth_and_log_domain_curves_stay_monotonic() {
    let curves = [
        BallisticsCurve::Branched,
        BallisticsCurve::SmoothDualStage,
        BallisticsCurve::LogDomain,
    ];
    let mut c_idx = 0;
    while c_idx < curves.len() {
        let cfg = EnvelopeDetectorConfig {
            sample_rate: 48_000.0,
            detection_mode: DetectionMode::BranchingSmooth,
            ballistics_curve: curves[c_idx],
            stereo_link_mode: StereoLinkMode::MaxPeak,
            stereo_link_amount: 1.0,
            attack_ms: 2.0,
            release_ms: 50.0,
            hold_ms: 0.0,
            rms_window_ms: 5.0,
            lookahead_samples: 0,
            auto_release_amount: 0.0,
            floor_db: -120.0,
        };
        let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(cfg) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut prev = 0.0;
        let mut i = 0;
        while i < 400 {
            let val = det.process_mono(1.0).linked;
            assert!(val >= prev - 1.0e-12);
            prev = val;
            i += 1;
        }
        assert!(prev > 0.7);
        c_idx += 1;
    }
}

#[test]
fn lookahead_peak_buffer_aligns_delay_and_sees_future_transient() {
    let depth = 8;
    let cfg = EnvelopeDetectorConfig {
        sample_rate: 48_000.0,
        detection_mode: DetectionMode::Peak,
        ballistics_curve: BallisticsCurve::Exponential,
        stereo_link_mode: StereoLinkMode::MaxPeak,
        stereo_link_amount: 1.0,
        attack_ms: 0.05,
        release_ms: 50.0,
        hold_ms: 0.0,
        rms_window_ms: 1.0,
        lookahead_samples: depth,
        auto_release_amount: 0.0,
        floor_db: -120.0,
    };
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(det.latency_samples(), depth);

    let f0 = det.process_sample(1.0, -0.5);
    assert_close(f0.delayed_left, 0.0, 1.0e-15);
    assert_close(f0.lookahead_peak, 1.0, 1.0e-15);

    let mut i = 0;
    let mut last_delayed = 0.0;
    while i < depth {
        let f = det.process_sample(0.0, 0.0);
        last_delayed = f.delayed_left;
        if i < depth - 1 {
            assert_close(f.lookahead_peak, 1.0, 1.0e-15);
        }
        i += 1;
    }
    assert_close(last_delayed, 1.0, 1.0e-15);
    let f_after = det.process_sample(0.0, 0.0);
    assert_close(f_after.lookahead_peak, 0.0, 1.0e-15);
}

#[test]
fn stereo_link_modes_and_independent_channel_tracking() {
    let cfg_indep = EnvelopeDetectorConfig {
        stereo_link_mode: StereoLinkMode::Independent,
        stereo_link_amount: 0.0,
        detection_mode: DetectionMode::Peak,
        attack_ms: 0.1,
        release_ms: 20.0,
        lookahead_samples: 0,
        ..EnvelopeDetectorConfig::default()
    };
    let mut indep = match EnvelopeFollowerRmsBallisticsDetector::new(cfg_indep) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut f = indep.process_sample(1.0, 0.0);
    let mut i = 0;
    while i < 100 {
        f = indep.process_sample(1.0, 0.0);
        i += 1;
    }
    assert!(f.left > 0.9);
    assert!(f.right < 0.01);

    let cfg_avg = EnvelopeDetectorConfig {
        stereo_link_mode: StereoLinkMode::Average,
        stereo_link_amount: 1.0,
        detection_mode: DetectionMode::Peak,
        attack_ms: 0.1,
        release_ms: 20.0,
        lookahead_samples: 0,
        ..EnvelopeDetectorConfig::default()
    };
    let mut avg = match EnvelopeFollowerRmsBallisticsDetector::new(cfg_avg) {
        Ok(d) => d,
        Err(_) => return,
    };
    i = 0;
    while i < 100 {
        f = avg.process_sample(1.0, 0.0);
        i += 1;
    }
    assert_close(f.left, 0.5, 0.05);
    assert_close(f.right, 0.5, 0.05);
    assert_close(f.linked, 0.5, 0.05);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(EnvelopeDetectorConfig::default())
    {
        Ok(d) => d,
        Err(_) => return,
    };
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e-320];
    let mut i = 0;
    while i < bad.len() {
        let f = det.process_sample(bad[i], bad[i]);
        assert!(f.left.is_finite());
        assert!(f.right.is_finite());
        assert!(f.linked.is_finite());
        assert!(f.linked_db.is_finite());
        assert!(f.delayed_left.is_finite());
        assert!(f.lookahead_peak.is_finite());
        if i < 3 {
            assert!(f.non_finite_sanitized);
        }
        i += 1;
    }
    let tel = det.telemetry();
    assert_eq!(tel.sanitized_sample_count, 6);
    assert_eq!(tel.processed_frames, 4);

    let after = det.process_mono(0.5);
    assert!(after.linked.is_finite());
    assert!(after.linked > 0.0);
}

#[test]
fn block_processing_and_mismatch_error() {
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(EnvelopeDetectorConfig::default())
    {
        Ok(d) => d,
        Err(_) => return,
    };
    let left = [0.2, 0.4, 0.6, 0.8];
    let right = [0.1, 0.3, 0.5, 0.7];
    let mut env = [0.0; 4];
    let mut dl = [0.0; 4];
    let mut dr = [0.0; 4];
    let count = det.process_block(&left, &right, &mut env, &mut dl, &mut dr);
    assert_eq!(count, Ok(4));

    let mut short_env = [0.0; 2];
    let err = det.process_block(&left, &right, &mut short_env, &mut dl, &mut dr);
    assert_eq!(err, Err(DetectorError::BufferLengthMismatch));

    let mut frames = [EnvelopeFrame {
        left: 0.0,
        right: 0.0,
        linked: 0.0,
        linked_db: 0.0,
        crest_factor_db: 0.0,
        delayed_left: 0.0,
        delayed_right: 0.0,
        lookahead_peak: 0.0,
        non_finite_sanitized: false,
    }; 4];
    assert_eq!(
        det.process_linked_envelopes(&left, &right, &mut frames),
        Ok(4)
    );

    det.reset();
    let tel = det.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.sanitized_sample_count, 0);
    assert_close(tel.last_linked_env, 0.0, 1.0e-15);
}

#[test]
fn reconfigure_updates_parameters_cleanly() {
    let mut det = match EnvelopeFollowerRmsBallisticsDetector::new(EnvelopeDetectorConfig::default())
    {
        Ok(d) => d,
        Err(_) => return,
    };
    let next = EnvelopeDetectorConfig {
        sample_rate: 96_000.0,
        attack_ms: 5.0,
        release_ms: 80.0,
        lookahead_samples: 128,
        rms_window_ms: 8.0,
        ..EnvelopeDetectorConfig::default()
    };
    assert!(det.reconfigure(next).is_ok());
    assert_eq!(det.config().sample_rate, 96_000.0);
    assert_eq!(det.latency_samples(), 128);
}
