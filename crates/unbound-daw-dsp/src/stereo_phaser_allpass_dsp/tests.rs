use super::{
    AllpassStage, DENORMAL_THRESHOLD, MAX_FEEDBACK_ABS, PhaserConfig, PhaserError, PhaserPolarity,
    PhaserStages, QuadratureLfo, StereoPhaser, allpass_coeff_from_hz, clamp_feedback, cos_turns,
    exp_sweep_hz, sanitize_sample, sin_turns,
};

#[test]
fn stage_count_validation() {
    assert_eq!(PhaserStages::from_count(4), Ok(PhaserStages::Four));
    assert_eq!(PhaserStages::from_count(6), Ok(PhaserStages::Six));
    assert_eq!(PhaserStages::from_count(8), Ok(PhaserStages::Eight));
    assert_eq!(
        PhaserStages::from_count(2),
        Err(PhaserError::InvalidStageCount)
    );
    assert_eq!(
        PhaserStages::from_count(12),
        Err(PhaserError::InvalidStageCount)
    );
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidStageCount,
        PhaserError::InvalidLfoRate,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidMix,
        PhaserError::InvalidDepth,
        PhaserError::InvalidStereoPhaseOffset,
        PhaserError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let base = PhaserConfig::default();
    assert!(base.validate().is_ok());

    let mut cfg = base;
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidSampleRate));

    cfg = base;
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidSampleRate));

    cfg = base;
    cfg.rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidLfoRate));

    cfg = base;
    cfg.rate_hz = 25.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidLfoRate));

    cfg = base;
    cfg.min_freq_hz = 1_000.0;
    cfg.max_freq_hz = 500.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFrequencyRange));

    cfg = base;
    cfg.sample_rate_hz = 8_000.0;
    cfg.max_freq_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFrequencyRange));

    cfg = base;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));

    cfg = base;
    cfg.feedback = -1.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));

    cfg = base;
    cfg.mix = 1.1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMix));

    cfg = base;
    cfg.depth = -0.1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidDepth));

    cfg = base;
    cfg.stereo_phase_offset = 1.25;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStereoPhaseOffset));
}

#[test]
fn trig_and_exponential_sweep_accuracy() {
    assert!(sin_turns(0.0).abs() < 1.0e-6);
    assert!((sin_turns(0.25) - 1.0).abs() < 1.0e-6);
    assert!(sin_turns(0.5).abs() < 1.0e-6);
    assert!((sin_turns(0.75) + 1.0).abs() < 1.0e-6);
    assert!((cos_turns(0.0) - 1.0).abs() < 1.0e-6);
    assert!(cos_turns(0.25).abs() < 1.0e-6);

    let lo = exp_sweep_hz(200.0, 3_200.0, 0.0);
    let mid = exp_sweep_hz(200.0, 3_200.0, 0.5);
    let hi = exp_sweep_hz(200.0, 3_200.0, 1.0);
    assert!((lo - 200.0).abs() < 0.01);
    assert!((mid - 800.0).abs() < 0.5);
    assert!((hi - 3_200.0).abs() < 0.5);
    assert!((exp_sweep_hz(200.0, 3_200.0, f32::NAN) - 200.0).abs() < 0.01);
}

#[test]
fn quadrature_lfo_is_90_degrees_offset() {
    let mut lfo = QuadratureLfo::new(1.0, 400.0, 0.25);
    let mut max_err = 0.0_f32;
    let mut step = 0;
    while step < 400 {
        let phase = lfo.phase();
        let (left, right) = lfo.next_bipolar();
        let expected_left = sin_turns(phase);
        let expected_right = cos_turns(phase);
        let err = (left - expected_left)
            .abs()
            .max((right - expected_right).abs());
        if err > max_err {
            max_err = err;
        }
        let unit_radius = left * left + right * right;
        assert!((unit_radius - 1.0).abs() < 1.0e-5);
        step += 1;
    }
    assert!(max_err < 1.0e-5);
}

#[test]
fn allpass_stage_preserves_unity_magnitude() {
    let sample_rate = 48_000.0;
    let coeff = allpass_coeff_from_hz(1_500.0, sample_rate);
    assert!(coeff.abs() < 1.0);

    let mut stage = AllpassStage::new();
    let test_freq = 1_500.0;
    let mut energy_in = 0.0_f32;
    let mut energy_out = 0.0_f32;
    let mut n = 0;
    while n < 4_096 {
        let x = sin_turns((n as f32) * test_freq / sample_rate);
        let y = stage.process(x, coeff);
        if n >= 1_024 {
            energy_in += x * x;
            energy_out += y * y;
        }
        n += 1;
    }
    let ratio = energy_out / energy_in;
    assert!((ratio - 1.0).abs() < 0.02);
}

#[test]
fn allpass_coeff_at_quarter_sample_rate_is_zero() {
    let coeff = allpass_coeff_from_hz(12_000.0, 48_000.0);
    assert!(coeff.abs() < 1.0e-5);
}

#[test]
fn feedback_clamping_prevents_self_oscillation() {
    assert_eq!(clamp_feedback(2.0), MAX_FEEDBACK_ABS);
    assert_eq!(clamp_feedback(-2.0), -MAX_FEEDBACK_ABS);
    assert_eq!(clamp_feedback(f32::NAN), 0.0);
    assert_eq!(clamp_feedback(f32::INFINITY), 0.0);

    for stages in [PhaserStages::Four, PhaserStages::Six, PhaserStages::Eight] {
        for polarity in [PhaserPolarity::Positive, PhaserPolarity::Negative] {
            for fb in [MAX_FEEDBACK_ABS, -MAX_FEEDBACK_ABS] {
                let cfg = PhaserConfig {
                    sample_rate_hz: 48_000.0,
                    stages,
                    rate_hz: 0.7,
                    depth: 1.0,
                    min_freq_hz: 180.0,
                    max_freq_hz: 3_600.0,
                    feedback: fb,
                    mix: 0.8,
                    stereo_phase_offset: 0.25,
                    polarity,
                    bypass: false,
                };
                let Ok(mut phaser) = StereoPhaser::new(cfg) else {
                    assert!(false);
                    return;
                };
                let mut peak = 0.0_f32;
                let mut n = 0;
                while n < 48_000 {
                    let imp = if n == 0 { 1.0 } else { 0.0 };
                    let (out_l, out_r) = phaser.process_frame(imp, imp);
                    assert!(out_l.is_finite());
                    assert!(out_r.is_finite());
                    peak = peak.max(out_l.abs()).max(out_r.abs());
                    n += 1;
                }
                assert!(peak < 10.0);
            }
        }
    }
}

#[test]
fn dry_mix_and_bypass_match_input() {
    let cfg = PhaserConfig {
        mix: 0.0,
        ..PhaserConfig::default()
    };
    let Ok(mut phaser) = StereoPhaser::new(cfg) else {
        assert!(false);
        return;
    };
    let input_l = [0.25_f32, -0.5, 0.75, -0.125];
    let input_r = [-0.25_f32, 0.5, -0.75, 0.125];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    assert!(
        phaser
            .process_block(&input_l, &input_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert_eq!(out_l, input_l);
    assert_eq!(out_r, input_r);

    phaser.set_mix(1.0).ok();
    phaser.set_bypass(true);
    let mut out_l2 = [0.0_f32; 4];
    let mut out_r2 = [0.0_f32; 4];
    assert!(
        phaser
            .process_block(&input_l, &input_r, &mut out_l2, &mut out_r2)
            .is_ok()
    );
    assert_eq!(out_l2, input_l);
    assert_eq!(out_r2, input_r);
}

#[test]
fn nan_inf_and_denormal_protection() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD * 0.1), 0.0);
    assert_eq!(sanitize_sample(-DENORMAL_THRESHOLD * 0.1), 0.0);
    assert_eq!(sanitize_sample(0.5), 0.5);

    let Ok(mut phaser) = StereoPhaser::new(PhaserConfig::default()) else {
        assert!(false);
        return;
    };
    let inputs = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-38, 0.25];
    for x in inputs {
        let (out_l, out_r) = phaser.process_frame(x, -x);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(out_l == 0.0 || out_l.abs() >= DENORMAL_THRESHOLD);
        assert!(out_r == 0.0 || out_r.abs() >= DENORMAL_THRESHOLD);
    }
}

#[test]
fn stereo_channels_diverge_with_quadrature_lfo() {
    let cfg = PhaserConfig {
        stages: PhaserStages::Six,
        feedback: 0.4,
        mix: 0.5,
        stereo_phase_offset: 0.25,
        ..PhaserConfig::default()
    };
    let Ok(mut phaser) = StereoPhaser::new(cfg) else {
        assert!(false);
        return;
    };
    let mut max_diff = 0.0_f32;
    let mut n = 0;
    while n < 512 {
        let mono = sin_turns((n as f32) * 800.0 / 48_000.0);
        let (out_l, out_r) = phaser.process_frame(mono, mono);
        max_diff = max_diff.max((out_l - out_r).abs());
        n += 1;
    }
    assert!(max_diff > 0.05);
}

#[test]
fn stage_count_changes_processed_output_and_resets_tail() {
    let base = PhaserConfig {
        stages: PhaserStages::Four,
        feedback: 0.0,
        mix: 1.0,
        depth: 0.0,
        ..PhaserConfig::default()
    };
    let Ok(mut p4) = StereoPhaser::new(base) else {
        assert!(false);
        return;
    };
    let Ok(mut p8) = StereoPhaser::new(PhaserConfig {
        stages: PhaserStages::Eight,
        ..base
    }) else {
        assert!(false);
        return;
    };
    let mut diff = 0.0_f32;
    let mut n = 0;
    while n < 128 {
        let x = sin_turns((n as f32) * 1_000.0 / 48_000.0);
        let (l4, _) = p4.process_frame(x, x);
        let (l8, _) = p8.process_frame(x, x);
        diff = diff.max((l4 - l8).abs());
        n += 1;
    }
    assert!(diff > 0.01);

    p8.set_stages(PhaserStages::Four);
    p8.reset();
    p4.reset();
    let (a_l, a_r) = p4.process_frame(0.5, -0.5);
    let (b_l, b_r) = p8.process_frame(0.5, -0.5);
    assert_eq!(a_l, b_l);
    assert_eq!(a_r, b_r);
}

#[test]
fn block_and_in_place_mismatch_and_equivalence() {
    let Ok(mut p1) = StereoPhaser::new(PhaserConfig::default()) else {
        assert!(false);
        return;
    };
    let Ok(mut p2) = StereoPhaser::new(PhaserConfig::default()) else {
        assert!(false);
        return;
    };

    let in_l = [0.1_f32, 0.2, 0.3, 0.4];
    let in_r = [-0.1_f32, -0.2, -0.3, -0.4];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 3];
    assert_eq!(
        p1.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(PhaserError::BufferLengthMismatch)
    );

    let mut short_r = [0.0_f32; 3];
    let mut buf_l = in_l;
    assert_eq!(
        p1.process_in_place(&mut buf_l, &mut short_r),
        Err(PhaserError::BufferLengthMismatch)
    );

    let mut full_out_r = [0.0_f32; 4];
    assert!(
        p1.process_block(&in_l, &in_r, &mut out_l, &mut full_out_r)
            .is_ok()
    );

    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(p2.process_in_place(&mut ip_l, &mut ip_r).is_ok());
    assert_eq!(out_l, ip_l);
    assert_eq!(full_out_r, ip_r);
}

#[test]
fn notch_freqs_stay_within_configured_range() {
    let cfg = PhaserConfig {
        min_freq_hz: 250.0,
        max_freq_hz: 5_000.0,
        rate_hz: 2.0,
        ..PhaserConfig::default()
    };
    let Ok(mut phaser) = StereoPhaser::new(cfg) else {
        assert!(false);
        return;
    };
    let mut n = 0;
    while n < 500 {
        let (fl, fr) = phaser.current_notch_freqs_hz();
        assert!((250.0..=5_000.0).contains(&fl));
        assert!((250.0..=5_000.0).contains(&fr));
        phaser.process_frame(0.0, 0.0);
        n += 1;
    }
}
