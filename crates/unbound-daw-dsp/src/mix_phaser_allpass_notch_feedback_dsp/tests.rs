use super::{
    PhaserConfig, PhaserError, PhaserProcessor, compute_allpass_coeff, exp_f64, ln_f64,
    soft_clip_tanh_approx,
};

fn build_default_processor() -> PhaserProcessor {
    match PhaserProcessor::new(PhaserConfig::default()) {
        Ok(proc_inst) => proc_inst,
        Err(err) => {
            assert!(false, "{}", err.message());
            loop {}
        }
    }
}

fn build_processor(config: PhaserConfig) -> PhaserProcessor {
    match PhaserProcessor::new(config) {
        Ok(proc_inst) => proc_inst,
        Err(err) => {
            assert!(false, "{}", err.message());
            loop {}
        }
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = PhaserConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidSampleRate)
    );
    assert!(PhaserError::InvalidSampleRate.message().contains("采样率"));

    cfg = PhaserConfig::default();
    cfg.stage_count = 3;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidStageCount)
    );
    assert!(PhaserError::InvalidStageCount.message().contains("偶数"));

    cfg = PhaserConfig::default();
    cfg.min_freq_hz = 4_000.0;
    cfg.max_freq_hz = 2_000.0;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidPoleFrequencyRange)
    );

    cfg = PhaserConfig::default();
    cfg.lfo_rate_hz = 50.0;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidLfoRate)
    );

    cfg = PhaserConfig::default();
    cfg.depth = 1.2;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidDepth)
    );

    cfg = PhaserConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidFeedback)
    );

    cfg = PhaserConfig::default();
    cfg.mix = -0.1;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidMix)
    );

    cfg = PhaserConfig::default();
    cfg.stereo_phase_offset = 1.5;
    assert_eq!(
        PhaserProcessor::new(cfg).err(),
        Some(PhaserError::InvalidPhaseOffset)
    );
}

#[test]
fn stereo_buffer_length_mismatch_errors() {
    let mut phaser = build_default_processor();
    let mut left = [0.0f32; 8];
    let mut right = [0.0f32; 6];
    let res = phaser.process_stereo_block(&mut left, &mut right);
    assert_eq!(res, Err(PhaserError::BufferLengthMismatch));
    assert!(PhaserError::BufferLengthMismatch.message().contains("长度"));
}

#[test]
fn quadrature_lfo_stays_unit_circle_and_rotates() {
    let mut phaser = build_default_processor();
    let mut max_radius_err = 0.0f32;
    for _ in 0..4_800 {
        let t = phaser.telemetry();
        let radius_sq = t.lfo_in_phase * t.lfo_in_phase + t.lfo_quadrature * t.lfo_quadrature;
        let err = (radius_sq - 1.0).abs();
        if err > max_radius_err {
            max_radius_err = err;
        }
        let _ = phaser.process_frame(0.0, 0.0);
    }
    assert!(max_radius_err < 1.0e-5);
}

#[test]
fn pole_frequency_clamping_respects_nyquist_limit() {
    let cfg = PhaserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 6,
        min_freq_hz: 100.0,
        max_freq_hz: 30_000.0,
        lfo_rate_hz: 1.0,
        depth: 1.0,
        feedback: 0.4,
        mix: 0.5,
        stereo_phase_offset: 0.25,
        feedback_soft_clip: true,
        feedback_dc_block: true,
    };
    let phaser = build_processor(cfg);
    let (hi_hz, _clamped) = phaser.pole_frequency_hz_from_lfo(1.0);
    let (over_hz, was_clamped) = phaser.pole_frequency_hz_from_lfo(2.5);
    let (nan_hz, nan_clamped) = phaser.pole_frequency_hz_from_lfo(f32::NAN);
    assert!(hi_hz <= 48_000.0 * 0.45 + 1.0e-3);
    assert!(over_hz <= 48_000.0 * 0.45 + 1.0e-3);
    assert!(was_clamped);
    assert!(nan_hz.is_finite());
    assert!(nan_clamped);
}

#[test]
fn allpass_coeff_remains_strictly_stable() {
    for &freq in &[20.0f32, 120.0, 1_000.0, 12_000.0, 21_600.0, 40_000.0] {
        let a = compute_allpass_coeff(freq, 48_000.0);
        assert!(a.is_finite());
        assert!(a.abs() < 1.0);
    }
    let quarter = compute_allpass_coeff(12_000.0, 48_000.0);
    assert!(quarter.abs() < 1.0e-4);
}

#[test]
fn four_stage_phaser_creates_deep_notch_at_pole_frequency() {
    let cfg = PhaserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 4,
        min_freq_hz: 1_000.0,
        max_freq_hz: 4_000.0,
        lfo_rate_hz: 0.5,
        depth: 0.0,
        feedback: 0.0,
        mix: 0.5,
        stereo_phase_offset: 0.0,
        feedback_soft_clip: true,
        feedback_dc_block: true,
    };
    let phaser = build_processor(cfg);
    assert_eq!(phaser.notch_count(), 2);
    let pole_hz = 2_000.0;
    let at_dc = phaser.estimate_magnitude_response(5.0, pole_hz);
    assert!(at_dc > 0.95);
    let mut min_mag = 2.0f32;
    for idx in 1..400 {
        let f = 100.0 + (idx as f32) * 50.0;
        let mag = phaser.estimate_magnitude_response(f, pole_hz);
        if mag < min_mag {
            min_mag = mag;
        }
    }
    assert!(min_mag < 0.05);
}

#[test]
fn high_feedback_impulse_stays_bounded_and_decays() {
    let cfg = PhaserConfig {
        sample_rate_hz: 48_000.0,
        stage_count: 8,
        min_freq_hz: 180.0,
        max_freq_hz: 4_800.0,
        lfo_rate_hz: 0.8,
        depth: 0.9,
        feedback: 0.96,
        mix: 0.5,
        stereo_phase_offset: 0.25,
        feedback_soft_clip: true,
        feedback_dc_block: true,
    };
    let mut phaser = build_processor(cfg);
    let mut peak = 0.0f32;
    for i in 0..24_000 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = phaser.process_frame(inp, inp);
        assert!(l.is_finite());
        assert!(r.is_finite());
        if l.abs() > peak {
            peak = l.abs();
        }
        if r.abs() > peak {
            peak = r.abs();
        }
    }
    assert!(peak < 2.0);
    let (tail_l, tail_r) = phaser.process_frame(0.0, 0.0);
    assert!(tail_l.abs() < 0.25);
    assert!(tail_r.abs() < 0.25);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut phaser = build_default_processor();
    let (l1, r1) = phaser.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    let (l2, r2) = phaser.process_frame(0.25, -0.25);
    assert!(l2.is_finite());
    assert!(r2.is_finite());
}

#[test]
fn stereo_block_and_reset_work_deterministically() {
    let mut phaser_a = build_default_processor();
    let mut phaser_b = build_default_processor();

    let mut left_a = [0.2f32, -0.1, 0.4, -0.3, 0.1, 0.05, -0.2, 0.15];
    let mut right_a = [0.15f32, -0.2, 0.05, 0.1, -0.3, 0.4, -0.1, 0.2];
    let res = phaser_a.process_stereo_block(&mut left_a, &mut right_a);
    assert_eq!(res, Ok(()));

    phaser_a.reset();
    let mut left_a2 = [0.2f32, -0.1, 0.4, -0.3, 0.1, 0.05, -0.2, 0.15];
    let mut right_a2 = [0.15f32, -0.2, 0.05, 0.1, -0.3, 0.4, -0.1, 0.2];
    let res2 = phaser_a.process_stereo_block(&mut left_a2, &mut right_a2);
    assert_eq!(res2, Ok(()));

    let mut left_b = [0.2f32, -0.1, 0.4, -0.3, 0.1, 0.05, -0.2, 0.15];
    let mut right_b = [0.15f32, -0.2, 0.05, 0.1, -0.3, 0.4, -0.1, 0.2];
    let res_b = phaser_b.process_stereo_block(&mut left_b, &mut right_b);
    assert_eq!(res_b, Ok(()));

    assert_eq!(left_a, left_a2);
    assert_eq!(right_a, right_a2);
    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    for &x in &[0.25f64, 1.0, 2.5, 10.0, 220.0, 4_800.0] {
        let rt = exp_f64(ln_f64(x));
        let rel_err = (rt - x).abs() / x;
        assert!(rel_err < 1.0e-6);
    }
    assert_eq!(soft_clip_tanh_approx(0.0), 0.0);
    assert_eq!(soft_clip_tanh_approx(5.0), 1.0);
    assert_eq!(soft_clip_tanh_approx(-5.0), -1.0);
    assert!(soft_clip_tanh_approx(0.5) > 0.0 && soft_clip_tanh_approx(0.5) < 0.5);
}
