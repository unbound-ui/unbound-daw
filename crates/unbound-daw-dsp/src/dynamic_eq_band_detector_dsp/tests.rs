use super::*;

fn has_han_char(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn sine_sample(freq_hz: f32, sample_rate: f32, index: usize, amplitude: f32) -> f32 {
    let phase = TAU * freq_hz * (index as f32) / sample_rate;
    let (s, _) = sin_cos_f32(phase);
    amplitude * s
}

#[test]
fn config_validation_and_zh_error_messages() {
    let base = DetectorConfig::default();
    assert!(base.validate().is_ok());
    assert!(
        DetectorConfig::default_vocal_deess(48_000.0)
            .validate()
            .is_ok()
    );
    assert!(
        DetectorConfig::default_mud_control(44_100.0)
            .validate()
            .is_ok()
    );
    assert!(
        DetectorConfig::default_master_tamer(96_000.0)
            .validate()
            .is_ok()
    );

    let mut invalid = base;
    invalid.sample_rate = 1_000.0;
    let err = invalid.validate().err();
    assert_eq!(err, Some(DetectorError::InvalidSampleRate));

    invalid = base;
    invalid.center_freq_hz = 25_000.0;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidCenterFreq)
    );

    invalid = base;
    invalid.q = 0.01;
    assert_eq!(invalid.validate().err(), Some(DetectorError::InvalidQ));

    invalid = base;
    invalid.threshold_db = 20.0;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidThresholdDb)
    );

    invalid = base;
    invalid.ratio = 0.5;
    assert_eq!(invalid.validate().err(), Some(DetectorError::InvalidRatio));

    invalid = base;
    invalid.knee_db = -1.0;
    assert_eq!(invalid.validate().err(), Some(DetectorError::InvalidKneeDb));

    invalid = base;
    invalid.max_reduction_db = 80.0;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidMaxReductionDb)
    );

    invalid = base;
    invalid.attack_ms = 0.0;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidAttackMs)
    );

    invalid = base;
    invalid.release_ms = 9_000.0;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidReleaseMs)
    );

    invalid = base;
    invalid.rms_window_ms = 0.01;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidRmsWindowMs)
    );

    invalid = base;
    invalid.stereo_link = 1.5;
    assert_eq!(
        invalid.validate().err(),
        Some(DetectorError::InvalidStereoLink)
    );

    let all_errors = [
        DetectorError::InvalidSampleRate,
        DetectorError::InvalidCenterFreq,
        DetectorError::InvalidQ,
        DetectorError::InvalidThresholdDb,
        DetectorError::InvalidRatio,
        DetectorError::InvalidKneeDb,
        DetectorError::InvalidMaxReductionDb,
        DetectorError::InvalidAttackMs,
        DetectorError::InvalidReleaseMs,
        DetectorError::InvalidRmsWindowMs,
        DetectorError::InvalidStereoLink,
        DetectorError::SidechainLengthMismatch,
        DetectorError::OutputLengthMismatch,
    ];
    for item in all_errors {
        let msg = item.message_zh();
        assert!(!msg.is_empty());
        assert!(has_han_char(msg));
    }
}

#[test]
fn bandpass_filter_selects_target_frequency() {
    let config = DetectorConfig {
        sample_rate: 48_000.0,
        center_freq_hz: 1_000.0,
        q: 4.0,
        envelope_mode: EnvelopeMode::Rms,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_db: 0.0,
        max_reduction_db: 24.0,
        attack_ms: 2.0,
        release_ms: 30.0,
        rms_window_ms: 5.0,
        ..DetectorConfig::default()
    };
    let mut det_in = match DynamicEqBandDetector::new(config) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut det_low = match DynamicEqBandDetector::new(config) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut det_high = match DynamicEqBandDetector::new(config) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mag_center = det_in.bandpass_magnitude_at(1_000.0);
    let mag_low = det_in.bandpass_magnitude_at(100.0);
    let mag_high = det_in.bandpass_magnitude_at(10_000.0);
    assert!(abs_f32(mag_center - 1.0) < 0.02);
    assert!(mag_low < 0.05);
    assert!(mag_high < 0.05);

    let mut frame_in = DetectorFrame {
        sidechain_level_db: FLOOR_DB,
        target_reduction_db: 0.0,
        applied_reduction_db: 0.0,
        gain_linear: 1.0,
    };
    let mut frame_low = frame_in;
    let mut frame_high = frame_in;

    for i in 0..4_800 {
        frame_in = det_in.process_mono_sample(sine_sample(1_000.0, 48_000.0, i, 0.8));
        frame_low = det_low.process_mono_sample(sine_sample(100.0, 48_000.0, i, 0.8));
        frame_high = det_high.process_mono_sample(sine_sample(10_000.0, 48_000.0, i, 0.8));
    }

    assert!(frame_in.applied_reduction_db > 10.0);
    assert!(frame_low.applied_reduction_db < 0.1);
    assert!(frame_high.applied_reduction_db < 0.1);
}

#[test]
fn peak_and_rms_envelope_modes_differ_as_expected() {
    let base = DetectorConfig {
        sample_rate: 48_000.0,
        center_freq_hz: 1_000.0,
        q: 1.0,
        threshold_db: -30.0,
        ratio: 4.0,
        knee_db: 0.0,
        max_reduction_db: 30.0,
        attack_ms: 0.5,
        release_ms: 120.0,
        rms_window_ms: 15.0,
        envelope_mode: EnvelopeMode::Peak,
        ..DetectorConfig::default()
    };
    let mut peak_det = match DynamicEqBandDetector::new(base) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rms_cfg = DetectorConfig {
        envelope_mode: EnvelopeMode::Rms,
        ..base
    };
    let mut rms_det = match DynamicEqBandDetector::new(rms_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut peak_frame = DetectorFrame {
        sidechain_level_db: FLOOR_DB,
        target_reduction_db: 0.0,
        applied_reduction_db: 0.0,
        gain_linear: 1.0,
    };
    let mut rms_frame = peak_frame;
    for i in 0..9_600 {
        let s = sine_sample(1_000.0, 48_000.0, i, 0.5);
        peak_frame = peak_det.process_mono_sample(s);
        rms_frame = rms_det.process_mono_sample(s);
    }

    let diff_db = peak_frame.sidechain_level_db - rms_frame.sidechain_level_db;
    assert!(diff_db > 1.5 && diff_db < 4.5);
    assert!(peak_frame.applied_reduction_db > rms_frame.applied_reduction_db);
}

#[test]
fn threshold_ratio_and_soft_knee_gain_curve() {
    let hard_cfg = DetectorConfig {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 0.0,
        max_reduction_db: 15.0,
        ..DetectorConfig::default()
    };
    let soft_cfg = DetectorConfig {
        knee_db: 8.0,
        ..hard_cfg
    };
    let unity_cfg = DetectorConfig {
        ratio: 1.0,
        ..hard_cfg
    };
    let hard = match DynamicEqBandDetector::new(hard_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let soft = match DynamicEqBandDetector::new(soft_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let unity = match DynamicEqBandDetector::new(unity_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(hard.compute_target_reduction_db(-30.0), 0.0);
    assert_eq!(hard.compute_target_reduction_db(-20.0), 0.0);
    assert!(abs_f32(hard.compute_target_reduction_db(-12.0) - 6.0) < 1.0e-4);
    assert_eq!(hard.compute_target_reduction_db(10.0), 15.0);

    assert_eq!(soft.compute_target_reduction_db(-24.0), 0.0);
    let mid_knee = soft.compute_target_reduction_db(-20.0);
    assert!(mid_knee > 0.0 && mid_knee < 2.0);
    assert!(abs_f32(soft.compute_target_reduction_db(-12.0) - 6.0) < 1.0e-4);

    let mut prev = 0.0;
    let mut level = -26.0;
    while level <= -10.0 {
        let cur = soft.compute_target_reduction_db(level);
        assert!(cur >= prev);
        prev = cur;
        level += 0.5;
    }

    assert_eq!(unity.compute_target_reduction_db(0.0), 0.0);
}

#[test]
fn attack_and_release_smoothing_behavior() {
    let fast_cfg = DetectorConfig {
        sample_rate: 48_000.0,
        center_freq_hz: 1_000.0,
        q: 1.0,
        envelope_mode: EnvelopeMode::Peak,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_db: 0.0,
        max_reduction_db: 24.0,
        attack_ms: 1.0,
        release_ms: 15.0,
        rms_window_ms: 5.0,
        ..DetectorConfig::default()
    };
    let slow_cfg = DetectorConfig {
        attack_ms: 40.0,
        release_ms: 300.0,
        ..fast_cfg
    };
    let mut fast = match DynamicEqBandDetector::new(fast_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut slow = match DynamicEqBandDetector::new(slow_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut fast_attack_gr = 0.0;
    let mut slow_attack_gr = 0.0;
    for i in 0..480 {
        let s = sine_sample(1_000.0, 48_000.0, i, 0.9);
        fast_attack_gr = fast.process_mono_sample(s).applied_reduction_db;
        slow_attack_gr = slow.process_mono_sample(s).applied_reduction_db;
    }
    assert!(fast_attack_gr > slow_attack_gr + 2.0);

    for i in 480..9_600 {
        let s = sine_sample(1_000.0, 48_000.0, i, 0.9);
        let _ = fast.process_mono_sample(s);
        let _ = slow.process_mono_sample(s);
    }

    let mut fast_rel_gr = 0.0;
    let mut slow_rel_gr = 0.0;
    for _ in 0..4_800 {
        fast_rel_gr = fast.process_mono_sample(0.0).applied_reduction_db;
        slow_rel_gr = slow.process_mono_sample(0.0).applied_reduction_db;
    }
    assert!(fast_rel_gr < slow_rel_gr);
    assert!(fast_rel_gr < 1.0);
}

#[test]
fn stereo_link_modes_produce_expected_coupling() {
    let base = DetectorConfig {
        sample_rate: 48_000.0,
        center_freq_hz: 1_000.0,
        q: 1.0,
        envelope_mode: EnvelopeMode::Rms,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_db: 0.0,
        max_reduction_db: 24.0,
        attack_ms: 2.0,
        release_ms: 40.0,
        rms_window_ms: 5.0,
        stereo_link: 1.0,
        stereo_link_mode: StereoLinkMode::LinkedMax,
        ..DetectorConfig::default()
    };
    let mut linked_max = match DynamicEqBandDetector::new(base) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut indep = match DynamicEqBandDetector::new(DetectorConfig {
        stereo_link_mode: StereoLinkMode::Independent,
        ..base
    }) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut linked_rms = match DynamicEqBandDetector::new(DetectorConfig {
        stereo_link_mode: StereoLinkMode::LinkedRms,
        ..base
    }) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut lm_out = StereoDetectorFrame {
        left: DetectorFrame {
            sidechain_level_db: FLOOR_DB,
            target_reduction_db: 0.0,
            applied_reduction_db: 0.0,
            gain_linear: 1.0,
        },
        right: DetectorFrame {
            sidechain_level_db: FLOOR_DB,
            target_reduction_db: 0.0,
            applied_reduction_db: 0.0,
            gain_linear: 1.0,
        },
    };
    let mut in_out = lm_out;
    let mut lr_out = lm_out;
    for i in 0..4_800 {
        let l = sine_sample(1_000.0, 48_000.0, i, 0.8);
        lm_out = linked_max.process_stereo_sample(l, 0.0);
        in_out = indep.process_stereo_sample(l, 0.0);
        lr_out = linked_rms.process_stereo_sample(l, 0.0);
    }

    assert!(abs_f32(lm_out.left.applied_reduction_db - lm_out.right.applied_reduction_db) < 1.0e-4);
    assert!(abs_f32(lr_out.left.applied_reduction_db - lr_out.right.applied_reduction_db) < 1.0e-4);
    assert!(lr_out.left.applied_reduction_db < lm_out.left.applied_reduction_db);
    assert!(in_out.left.applied_reduction_db > 10.0);
    assert_eq!(in_out.right.applied_reduction_db, 0.0);
}

#[test]
fn reset_restores_exact_bit_identical_state() {
    let config = DetectorConfig::default_vocal_deess(48_000.0);
    let mut det = match DynamicEqBandDetector::new(config) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut input = [0.0_f32; 256];
    for (i, slot) in input.iter_mut().enumerate() {
        *slot = sine_sample(6_500.0, 48_000.0, i, 0.7);
    }
    let mut first_out = [0.0_f32; 256];
    let mut second_out = [0.0_f32; 256];
    assert!(det.process_mono_block(&input, &mut first_out).is_ok());
    let tel_first = *det.telemetry();
    let gr_first = det.current_reduction_db();
    let env_first = det.current_envelope_db();

    det.reset();
    assert_eq!(det.telemetry().processed_frames, 0);
    assert_eq!(det.current_reduction_db(), (0.0, 0.0));
    assert_eq!(det.current_envelope_db(), (FLOOR_DB, FLOOR_DB));

    assert!(det.process_mono_block(&input, &mut second_out).is_ok());
    for i in 0..256 {
        assert_eq!(first_out[i].to_bits(), second_out[i].to_bits());
    }
    assert_eq!(tel_first, *det.telemetry());
    assert_eq!(gr_first, det.current_reduction_db());
    assert_eq!(env_first, det.current_envelope_db());
}

#[test]
fn sanitization_bypass_and_block_error_checks() {
    let mut det = match DynamicEqBandDetector::new(DetectorConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let f_nan = det.process_mono_sample(f32::NAN);
    let f_inf = det.process_mono_sample(f32::INFINITY);
    let f_den = det.process_mono_sample(1.0e-30);
    assert!(f_nan.gain_linear.is_finite());
    assert!(f_inf.gain_linear.is_finite());
    assert!(f_den.gain_linear.is_finite());
    assert_eq!(det.telemetry().non_finite_count, 2);
    assert_eq!(det.telemetry().denormal_flushed_count, 1);

    det.set_bypassed(true);
    let f_byp = det.process_mono_sample(1.0);
    assert_eq!(f_byp.applied_reduction_db, 0.0);
    assert_eq!(f_byp.gain_linear, 1.0);

    let sc_l = [0.1_f32; 8];
    let sc_r_short = [0.1_f32; 4];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    let mut out_short = [0.0_f32; 4];
    assert_eq!(
        det.process_mono_block(&sc_l, &mut out_short),
        Err(DetectorError::OutputLengthMismatch)
    );
    assert_eq!(
        det.process_stereo_block(&sc_l, &sc_r_short, &mut out_l, &mut out_r),
        Err(DetectorError::SidechainLengthMismatch)
    );
    assert_eq!(
        det.process_stereo_block(&sc_l, &sc_l, &mut out_short, &mut out_r),
        Err(DetectorError::OutputLengthMismatch)
    );
}
