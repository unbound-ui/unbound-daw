use super::*;

fn must_ok<T>(res: Result<T, PhaserError>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.message(), "");
            loop {}
        }
    }
}

fn assert_near(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(diff <= tol);
}

#[test]
fn default_config_is_valid_and_constructs_phaser() {
    let cfg = PhaserConfig::default();
    assert!(cfg.validate().is_ok());
    let phaser = must_ok(BiquadAllpassPhaser::new(cfg));
    let tel = phaser.telemetry();
    assert_eq!(tel.active_stages, 6);
    assert_near(tel.lfo_phase_left_turns, 0.0, 1.0e-12);
    assert_near(tel.lfo_phase_right_turns, 0.25, 1.0e-12);
}

#[test]
fn validates_all_config_error_boundaries_with_chinese_messages() {
    let base = PhaserConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(PhaserError::InvalidSampleRate));

    let mut bad_stages_low = base;
    bad_stages_low.stages = 1;
    assert_eq!(
        bad_stages_low.validate(),
        Err(PhaserError::InvalidStageCount)
    );

    let mut bad_stages_high = base;
    bad_stages_high.stages = 13;
    assert_eq!(
        bad_stages_high.validate(),
        Err(PhaserError::InvalidStageCount)
    );

    let mut bad_freq = base;
    bad_freq.min_freq_hz = 2_000.0;
    bad_freq.max_freq_hz = 1_000.0;
    assert_eq!(bad_freq.validate(), Err(PhaserError::InvalidFrequencyRange));

    let mut bad_q = base;
    bad_q.stage_q = 0.01;
    assert_eq!(bad_q.validate(), Err(PhaserError::InvalidStageQ));

    let mut bad_rate = base;
    bad_rate.lfo_rate_hz = 25.0;
    assert_eq!(bad_rate.validate(), Err(PhaserError::InvalidLfoRate));

    let mut bad_depth = base;
    bad_depth.lfo_depth = 1.2;
    assert_eq!(bad_depth.validate(), Err(PhaserError::InvalidLfoDepth));

    let mut bad_manual = base;
    bad_manual.manual_offset = -0.1;
    assert_eq!(bad_manual.validate(), Err(PhaserError::InvalidManualOffset));

    let mut bad_phase = base;
    bad_phase.stereo_phase_offset_deg = 400.0;
    assert_eq!(
        bad_phase.validate(),
        Err(PhaserError::InvalidStereoPhaseOffset)
    );

    let mut bad_fb = base;
    bad_fb.feedback = 0.995;
    assert_eq!(bad_fb.validate(), Err(PhaserError::InvalidFeedback));

    let mut bad_cross = base;
    bad_cross.cross_feedback = 0.6;
    assert_eq!(bad_cross.validate(), Err(PhaserError::InvalidCrossFeedback));

    let mut bad_combined = base;
    bad_combined.feedback = 0.7;
    bad_combined.cross_feedback = 0.35;
    assert_eq!(
        bad_combined.validate(),
        Err(PhaserError::CombinedFeedbackExceedsLimit)
    );

    let mut bad_ceil = base;
    bad_ceil.feedback_ceiling = 0.1;
    assert_eq!(
        bad_ceil.validate(),
        Err(PhaserError::InvalidFeedbackCeiling)
    );

    let mut bad_drive = base;
    bad_drive.saturation_drive = 10.0;
    assert_eq!(
        bad_drive.validate(),
        Err(PhaserError::InvalidSaturationDrive)
    );

    let mut bad_mix = base;
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(PhaserError::InvalidMix));

    let mut bad_gain = base;
    bad_gain.output_gain = -0.5;
    assert_eq!(bad_gain.validate(), Err(PhaserError::InvalidOutputGain));

    let mut bad_spread = base;
    bad_spread.stage_spread_octaves = 2.0;
    assert_eq!(bad_spread.validate(), Err(PhaserError::InvalidStageSpread));

    let mut bad_smooth = base;
    bad_smooth.coeff_smooth_ms = -1.0;
    assert_eq!(
        bad_smooth.validate(),
        Err(PhaserError::InvalidSmoothingTime)
    );

    let all_errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidStageCount,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidStageQ,
        PhaserError::InvalidLfoRate,
        PhaserError::InvalidLfoDepth,
        PhaserError::InvalidManualOffset,
        PhaserError::InvalidStereoPhaseOffset,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidCrossFeedback,
        PhaserError::CombinedFeedbackExceedsLimit,
        PhaserError::InvalidFeedbackCeiling,
        PhaserError::InvalidSaturationDrive,
        PhaserError::InvalidMix,
        PhaserError::InvalidOutputGain,
        PhaserError::InvalidStageSpread,
        PhaserError::InvalidSmoothingTime,
        PhaserError::InvalidLfoPhase,
        PhaserError::InvalidAnalysisFrequency,
        PhaserError::ChannelLengthMismatch,
        PhaserError::OddInterleavedLength,
    ];
    for err in all_errors {
        assert!(!err.message().is_empty());
        assert!(!err.message().is_ascii());
    }
}

#[test]
fn elementary_math_approximations_match_analytic_properties() {
    assert_near(sin_turns(0.0), 0.0, 1.0e-12);
    assert_near(sin_turns(0.25), 1.0, 1.0e-11);
    assert_near(sin_turns(0.5), 0.0, 1.0e-11);
    assert_near(sin_turns(0.75), -1.0, 1.0e-11);
    assert_near(cos_rad(0.0), 1.0, 1.0e-11);
    assert_near(cos_rad(PI), -1.0, 1.0e-11);

    let angles = [0.1, 0.7, 1.3, 2.4, 4.9];
    for angle in angles {
        let s = sin_rad(angle);
        let c = cos_rad(angle);
        assert_near(s * s + c * c, 1.0, 1.0e-10);
    }

    assert_near(exp2_approx(0.0), 1.0, 1.0e-11);
    assert_near(exp2_approx(3.0), 8.0, 1.0e-10);
    assert_near(exp2_approx(-2.0), 0.25, 1.0e-11);
    assert_near(exp2_approx(0.5), core::f64::consts::SQRT_2, 1.0e-10);

    let values = [0.25, 0.5, 1.0, 2.0, 7.5, 128.0];
    for v in values {
        let roundtrip = exp_approx(ln_approx(v));
        assert_near(roundtrip, v, v * 1.0e-9);
    }

    assert_near(tanh_approx(0.0), 0.0, 1.0e-12);
    assert_near(tanh_approx(25.0), 1.0, 1.0e-12);
    assert_near(tanh_approx(-25.0), -1.0, 1.0e-12);
    assert_near(tanh_approx(0.6) + tanh_approx(-0.6), 0.0, 1.0e-12);

    assert_near(sqrt_approx(9.0), 3.0, 1.0e-12);
    assert_near(sqrt_approx(2.0), core::f64::consts::SQRT_2, 1.0e-12);
    assert_near(atan2_approx(1.0, 1.0), PI * 0.25, 1.0e-10);
    assert_near(atan2_approx(1.0, -1.0), PI * 0.75, 1.0e-10);
    assert_near(atan2_approx(-1.0, -1.0), -PI * 0.75, 1.0e-10);
}

#[test]
fn exponential_frequency_sweep_mapping_is_geometric() {
    let mut cfg = PhaserConfig::default();
    cfg.min_freq_hz = 200.0;
    cfg.max_freq_hz = 3_200.0;
    let phaser = must_ok(BiquadAllpassPhaser::new(cfg));

    assert_near(phaser.map_lfo_to_freq_hz(0.0), 200.0, 1.0e-6);
    assert_near(phaser.map_lfo_to_freq_hz(0.25), 400.0, 1.0e-4);
    assert_near(phaser.map_lfo_to_freq_hz(0.5), 800.0, 1.0e-4);
    assert_near(phaser.map_lfo_to_freq_hz(0.75), 1_600.0, 1.0e-4);
    assert_near(phaser.map_lfo_to_freq_hz(1.0), 3_200.0, 1.0e-4);
}

#[test]
fn allpass_cascade_maintains_unity_magnitude_and_expected_phase_shift() {
    let mut cfg = PhaserConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.stages = 4;
    cfg.min_freq_hz = 1_000.0;
    cfg.max_freq_hz = 1_000.0;
    cfg.stage_q = 1.0;
    cfg.lfo_rate_hz = 0.0;
    cfg.feedback = 0.0;
    let phaser = must_ok(BiquadAllpassPhaser::new(cfg));

    let probe_freqs = [60.0, 250.0, 1_000.0, 4_000.0, 12_000.0, 20_000.0];
    for freq in probe_freqs {
        let (mag, _) = must_ok(phaser.cascade_frequency_response(false, freq));
        assert_near(mag, 1.0, 1.0e-7);
    }

    let (_, phase_at_center) = must_ok(phaser.cascade_frequency_response(false, 1_000.0));
    assert_near(phase_at_center.abs(), 4.0 * PI, 1.0e-5);
}

#[test]
fn supports_all_stage_counts_from_2_to_12() {
    let mut stage_count = 2;
    while stage_count <= 12 {
        let mut cfg = PhaserConfig::default();
        cfg.stages = stage_count;
        cfg.feedback = 0.5;
        let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
        assert!(phaser.stage_coefficients(false, stage_count - 1).is_some());
        assert!(phaser.stage_coefficients(false, stage_count).is_none());

        let mut i = 0;
        while i < 128 {
            let x = sin_rad(2.0 * PI * 440.0 * (i as f64) / 48_000.0) * 0.5;
            let (l, r) = phaser.process_sample(x, x);
            assert!(l.is_finite());
            assert!(r.is_finite());
            i += 1;
        }
        assert_eq!(phaser.telemetry().active_stages, stage_count);
        stage_count += 1;
    }
}

#[test]
fn dry_wet_mix_and_polarity_inversion_behave_accurately() {
    let mut cfg = PhaserConfig::default();
    cfg.stages = 2;
    cfg.min_freq_hz = 1_000.0;
    cfg.max_freq_hz = 1_000.0;
    cfg.lfo_rate_hz = 0.0;
    cfg.feedback = 0.0;
    cfg.mix = 0.0;
    cfg.invert_wet = false;
    cfg.coeff_smooth_ms = 0.0;

    let mut dry_only = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut i = 0;
    while i < 64 {
        let sample = sin_rad(TAU * 600.0 * (i as f64) / 48_000.0);
        let (l, r) = dry_only.process_sample(sample, -sample);
        assert_near(l, sample, 1.0e-12);
        assert_near(r, -sample, 1.0e-12);
        i += 1;
    }

    let mut wet_pos_cfg = cfg;
    wet_pos_cfg.mix = 1.0;
    wet_pos_cfg.invert_wet = false;

    let mut wet_neg_cfg = cfg;
    wet_neg_cfg.mix = 1.0;
    wet_neg_cfg.invert_wet = true;

    let mut wet_pos = must_ok(BiquadAllpassPhaser::new(wet_pos_cfg));
    let mut wet_neg = must_ok(BiquadAllpassPhaser::new(wet_neg_cfg));

    let mut k = 0;
    while k < 128 {
        let sample = sin_rad(TAU * 850.0 * (k as f64) / 48_000.0) * 0.7;
        let (pl, pr) = wet_pos.process_sample(sample, sample);
        let (nl, nr) = wet_neg.process_sample(sample, sample);
        assert_near(pl + nl, 0.0, 1.0e-12);
        assert_near(pr + nr, 0.0, 1.0e-12);
        k += 1;
    }
}

#[test]
fn stereo_quadrature_lfo_produces_distinct_left_and_right_sweeps() {
    let mut cfg = PhaserConfig::default();
    cfg.stages = 4;
    cfg.min_freq_hz = 200.0;
    cfg.max_freq_hz = 3_200.0;
    cfg.lfo_rate_hz = 2.0;
    cfg.lfo_depth = 1.0;
    cfg.stereo_phase_offset_deg = 90.0;
    cfg.feedback = 0.3;
    cfg.mix = 0.5;

    let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
    let tel0 = phaser.telemetry();
    assert_near(tel0.center_freq_left_hz, 800.0, 1.0e-3);
    assert_near(tel0.center_freq_right_hz, 3_200.0, 1.0e-3);

    let mut max_stereo_diff = 0.0;
    let mut i = 0;
    while i < 512 {
        let x = sin_rad(TAU * 1_100.0 * (i as f64) / 48_000.0) * 0.6;
        let (l, r) = phaser.process_sample(x, x);
        let diff = (l - r).abs();
        if diff > max_stereo_diff {
            max_stereo_diff = diff;
        }
        i += 1;
    }
    assert!(max_stereo_diff > 0.05);

    let mut mono_phase_cfg = cfg;
    mono_phase_cfg.stereo_phase_offset_deg = 0.0;
    let mut mono_phaser = must_ok(BiquadAllpassPhaser::new(mono_phase_cfg));
    let mut j = 0;
    while j < 256 {
        let x = sin_rad(TAU * 1_100.0 * (j as f64) / 48_000.0) * 0.6;
        let (l, r) = mono_phaser.process_sample(x, x);
        assert_near(l, r, 1.0e-12);
        j += 1;
    }
}

#[test]
fn extreme_positive_and_negative_feedback_never_diverge() {
    let polarities = [0.98, -0.98];
    for fb in polarities {
        let mut cfg = PhaserConfig::default();
        cfg.stages = 12;
        cfg.min_freq_hz = 120.0;
        cfg.max_freq_hz = 4_800.0;
        cfg.stage_q = 4.0;
        cfg.lfo_rate_hz = 3.5;
        cfg.feedback = fb;
        cfg.cross_feedback = 0.0;
        cfg.feedback_ceiling = 1.2;
        cfg.saturation_drive = 2.0;
        cfg.mix = 0.7;

        let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
        let mut i = 0;
        while i < 4_000 {
            let x = if i < 2_000 {
                2.5 * sin_rad(TAU * 500.0 * (i as f64) / 48_000.0)
            } else {
                0.0
            };
            let (l, r) = phaser.process_sample(x, -x);
            assert!(l.is_finite());
            assert!(r.is_finite());
            assert!(l.abs() < 10.0);
            assert!(r.abs() < 10.0);
            i += 1;
        }
        let tel = phaser.telemetry();
        assert!(tel.peak_feedback_level <= cfg.feedback_ceiling + 1.0e-6);
        assert!(tel.saturation_engaged_samples > 0);
        assert!(tel.divergence_guard_activations > 0);
    }
}

#[test]
fn feedback_dc_blocker_prevents_dc_latching_under_positive_feedback() {
    let mut cfg = PhaserConfig::default();
    cfg.stages = 6;
    cfg.feedback = 0.92;
    cfg.feedback_ceiling = 1.5;
    cfg.lfo_rate_hz = 0.0;
    cfg.mix = 1.0;

    let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut i = 0;
    while i < 16_000 {
        let input = if i < 500 { 0.8 } else { 0.0 };
        let (l, _) = phaser.process_sample(input, input);
        assert!(l.is_finite());
        i += 1;
    }

    let mut tail_sum = 0.0;
    let mut j = 0;
    while j < 500 {
        let (l, _) = phaser.process_sample(0.0, 0.0);
        tail_sum += l;
        j += 1;
    }
    let tail_dc = (tail_sum / 500.0).abs();
    assert!(tail_dc < 0.02);
}

#[test]
fn cross_feedback_couples_left_impulse_into_right_channel() {
    let mut cfg = PhaserConfig::default();
    cfg.stages = 4;
    cfg.feedback = 0.2;
    cfg.cross_feedback = 0.45;
    cfg.mix = 1.0;
    cfg.lfo_rate_hz = 0.0;

    let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut right_energy = 0.0;
    let mut i = 0;
    while i < 64 {
        let left_in = if i == 0 { 1.0 } else { 0.0 };
        let (_, r) = phaser.process_sample(left_in, 0.0);
        right_energy += r * r;
        i += 1;
    }
    assert!(right_energy > 0.01);
}

#[test]
fn block_interleaved_and_f32_interfaces_match_sample_processing() {
    let cfg = PhaserConfig::default();
    let mut p_sample = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut p_block = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut p_interleaved = must_ok(BiquadAllpassPhaser::new(cfg));
    let mut p_f32 = must_ok(BiquadAllpassPhaser::new(cfg));

    let mut left_ref = [0.0_f64; 64];
    let mut right_ref = [0.0_f64; 64];
    let mut left_blk = [0.0_f64; 64];
    let mut right_blk = [0.0_f64; 64];
    let mut interleaved = [0.0_f64; 128];
    let mut left_f32 = [0.0_f32; 64];
    let mut right_f32 = [0.0_f32; 64];

    let mut i = 0;
    while i < 64 {
        let l = sin_rad(TAU * 330.0 * (i as f64) / 48_000.0) * 0.5;
        let r = cos_rad(TAU * 550.0 * (i as f64) / 48_000.0) * 0.5;
        left_blk[i] = l;
        right_blk[i] = r;
        interleaved[i * 2] = l;
        interleaved[i * 2 + 1] = r;
        left_f32[i] = l as f32;
        right_f32[i] = r as f32;
        let frame = p_sample.process_frame(StereoFrame::new(l, r));
        left_ref[i] = frame.left;
        right_ref[i] = frame.right;
        i += 1;
    }

    assert!(p_block.process_block(&mut left_blk, &mut right_blk).is_ok());
    assert!(p_interleaved.process_interleaved(&mut interleaved).is_ok());
    assert!(
        p_f32
            .process_block_f32(&mut left_f32, &mut right_f32)
            .is_ok()
    );

    let mut k = 0;
    while k < 64 {
        assert_near(left_blk[k], left_ref[k], 1.0e-12);
        assert_near(right_blk[k], right_ref[k], 1.0e-12);
        assert_near(interleaved[k * 2], left_ref[k], 1.0e-12);
        assert_near(interleaved[k * 2 + 1], right_ref[k], 1.0e-12);
        assert_near(left_f32[k] as f64, left_ref[k], 1.0e-5);
        assert_near(right_f32[k] as f64, right_ref[k], 1.0e-5);
        k += 1;
    }

    let mut short_buf = [0.0_f64; 3];
    let mut long_buf = [0.0_f64; 4];
    assert_eq!(
        p_block.process_block(&mut short_buf, &mut long_buf),
        Err(PhaserError::ChannelLengthMismatch)
    );
    assert_eq!(
        p_interleaved.process_interleaved(&mut short_buf),
        Err(PhaserError::OddInterleavedLength)
    );
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut phaser = must_ok(BiquadAllpassPhaser::new(PhaserConfig::default()));
    let (l1, r1) = phaser.process_sample(f64::NAN, f64::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());

    let (l2, r2) = phaser.process_sample(f64::NEG_INFINITY, 1.0e-30);
    assert!(l2.is_finite());
    assert!(r2.is_finite());

    let mut i = 0;
    while i < 64 {
        let (l, r) = phaser.process_sample(0.25, -0.25);
        assert!(l.is_finite());
        assert!(r.is_finite());
        i += 1;
    }
}

#[test]
fn all_lfo_waveforms_and_stage_spread_operate_cleanly() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SmoothSquare,
        LfoWaveform::ExpSine,
    ];
    for wf in waveforms {
        let mut cfg = PhaserConfig::default();
        cfg.lfo_waveform = wf;
        cfg.stage_spread_octaves = 0.75;
        cfg.lfo_rate_hz = 4.0;
        let mut phaser = must_ok(BiquadAllpassPhaser::new(cfg));
        let mut buf = [0.0_f64; 128];
        let mut i = 0;
        while i < 128 {
            buf[i] = sin_rad(TAU * 700.0 * (i as f64) / 48_000.0) * 0.4;
            i += 1;
        }
        assert!(phaser.process_mono_block(&mut buf).is_ok());
        for s in buf {
            assert!(s.is_finite());
        }
    }
}

#[test]
fn setters_reset_and_frequency_analysis_errors_work_deterministically() {
    let mut phaser = must_ok(BiquadAllpassPhaser::new(PhaserConfig::default()));
    assert!(phaser.set_stages(8).is_ok());
    assert!(phaser.set_feedback(-0.55).is_ok());
    assert!(phaser.set_cross_feedback(0.2).is_ok());
    assert!(phaser.set_mix(0.65).is_ok());
    phaser.set_invert_wet(true);
    assert!(phaser.set_lfo_rate_hz(1.5).is_ok());
    assert!(phaser.set_lfo_depth(0.9).is_ok());
    assert!(phaser.set_stereo_phase_offset_deg(120.0).is_ok());
    assert!(phaser.set_frequency_range(150.0, 4_200.0).is_ok());
    assert!(phaser.set_stage_q(1.2).is_ok());
    assert!(phaser.set_lfo_phase(0.35).is_ok());
    assert_eq!(
        phaser.set_lfo_phase(f64::NAN),
        Err(PhaserError::InvalidLfoPhase)
    );
    assert_eq!(
        phaser.cascade_frequency_response(false, -10.0),
        Err(PhaserError::InvalidAnalysisFrequency)
    );
    assert_eq!(
        phaser.cascade_frequency_response(false, 30_000.0),
        Err(PhaserError::InvalidAnalysisFrequency)
    );

    let first_run = phaser.process_frame(StereoFrame::mono(0.5));
    phaser.reset();
    assert!(phaser.set_lfo_phase(0.35).is_ok());
    let second_run = phaser.process_frame(StereoFrame::mono(0.5));
    assert_near(first_run.left, second_run.left, 1.0e-12);
    assert_near(first_run.right, second_run.right, 1.0e-12);
    assert_eq!(phaser.telemetry().saturation_engaged_samples, 0);
}
