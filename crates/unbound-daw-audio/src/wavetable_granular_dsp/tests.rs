use super::{
    DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS, DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE,
    GranularEngine, GranularParams, OnePoleSmoother, SanitizeStats, StereoFrame, WavetableBank,
    WavetableGranularDsp, WavetableOscillator, hann_window, sanitize_and_clamp, sanitize_sample,
    sanitize_sample_tracked, wrap_phase,
};

#[test]
fn sanitize_handles_nan_inf_and_subnormal() {
    let mut stats = SanitizeStats::new();
    let subnormal = f32::from_bits(1);
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(subnormal), 0.0);
    assert_eq!(sanitize_sample(1.0e-35), 0.0);
    assert_eq!(sanitize_sample(0.25), 0.25);

    assert_eq!(sanitize_sample_tracked(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(f32::NEG_INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(subnormal, &mut stats), 0.0);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.subnormal_count, 1);
    assert_eq!(stats.total_sanitized(), 4);

    assert_eq!(sanitize_and_clamp(2.5, 1.0, &mut stats), 1.0);
    assert_eq!(sanitize_and_clamp(-2.5, 1.0, &mut stats), -1.0);
    assert_eq!(stats.clamp_count, 2);
}

#[test]
fn wrap_phase_keeps_unit_interval() {
    assert_eq!(wrap_phase(0.0), 0.0);
    assert_eq!(wrap_phase(1.0), 0.0);
    assert!((wrap_phase(1.25) - 0.25).abs() < 1.0e-6);
    assert!((wrap_phase(-0.25) - 0.75).abs() < 1.0e-6);
    assert_eq!(wrap_phase(f32::NAN), 0.0);
    assert_eq!(wrap_phase(f32::INFINITY), 0.0);
}

#[test]
fn hann_window_shape_is_symmetric_and_zero_at_edges() {
    assert_eq!(hann_window(-0.1), 0.0);
    assert_eq!(hann_window(0.0), 0.0);
    assert_eq!(hann_window(1.0), 0.0);
    assert_eq!(hann_window(1.2), 0.0);
    assert_eq!(hann_window(f32::NAN), 0.0);
    assert!((hann_window(0.5) - 1.0).abs() < 1.0e-6);
    assert!((hann_window(0.25) - hann_window(0.75)).abs() < 1.0e-6);
    assert!((hann_window(0.25) - 0.5).abs() < 1.0e-6);
}

#[test]
fn one_pole_smoother_converges_and_ignores_non_finite() {
    let mut smoother = OnePoleSmoother::new(0.0, 2.0, 48_000.0);
    smoother.set_target(1.0);
    for _ in 0..1000 {
        let _ = smoother.next_value();
    }
    assert!((smoother.current() - 1.0).abs() < 1.0e-3);
    smoother.set_target(f32::NAN);
    assert!((smoother.next_value() - 1.0).abs() < 1.0e-3);
    smoother.snap(0.25);
    assert_eq!(smoother.current(), 0.25);
}

#[test]
fn wavetable_linear_frame_and_morph_interpolation() {
    let mut bank: WavetableBank<2, 4> = WavetableBank::zeroed();
    assert!(bank.set_frame(0, &[0.0, 1.0, 0.0, -1.0]));
    assert!(bank.set_frame(1, &[1.0, 1.0, 1.0, 1.0]));
    assert!(!bank.set_frame(2, &[0.0, 0.0, 0.0, 0.0]));

    assert!((bank.sample_frame_linear(0, 0.125) - 0.5).abs() < 1.0e-6);
    assert!((bank.sample_frame_linear(0, 0.875) - (-0.5)).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.5, 0.0) - 0.5).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.5, 0.25) - 1.0).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.5, 0.75) - 0.0).abs() < 1.0e-6);
}

#[test]
fn wavetable_bank_sanitizes_custom_frame_samples() {
    let mut bank: WavetableBank<2, 4> = WavetableBank::zeroed();
    let subnormal = f32::from_bits(1);
    assert!(bank.set_frame(0, &[f32::NAN, f32::INFINITY, subnormal, 0.5]));
    assert_eq!(bank.sample_frame_linear(0, 0.0), 0.0);
    assert_eq!(bank.sample_frame_linear(0, 0.25), 0.0);
    assert_eq!(bank.sample_frame_linear(0, 0.5), 0.0);
    assert!((bank.sample_frame_linear(0, 0.75) - 0.5).abs() < 1.0e-6);
}

#[test]
fn oscillator_phase_accumulates_and_wraps() {
    let mut osc: WavetableOscillator<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE> =
        WavetableOscillator::new(48_000.0);
    osc.set_frequency_hz(480.0);
    osc.set_gain(0.8);
    osc.set_phase(0.0);

    for _ in 0..100 {
        let s = osc.next_sample();
        assert!(s.is_finite());
        assert!(s.abs() <= 0.8 + 1.0e-6);
    }
    assert!(osc.phase() < 0.01 || osc.phase() > 0.99);

    let pm_out = osc.next_sample_with_pm(f32::NAN);
    assert!(pm_out.is_finite());
    assert!(osc.stats().nan_count >= 1);
}

#[test]
fn granular_engine_triggers_and_caps_active_grains() {
    let mut engine: GranularEngine<1024, 4> = GranularEngine::new(48_000.0);
    engine.set_params(GranularParams {
        grain_size_samples: 128,
        density_hz: 0.0,
        pitch_ratio: 1.0,
        position_norm: 0.1,
        spray_norm: 0.0,
        stereo_width: 0.5,
        mix: 1.0,
        safety_ceiling: 1.0,
    });
    assert!(engine.trigger_grain());
    assert!(engine.trigger_grain());
    assert!(engine.trigger_grain());
    assert!(engine.trigger_grain());
    assert!(!engine.trigger_grain());
    assert_eq!(engine.active_grain_count(), 4);

    for _ in 0..128 {
        let out = engine.process_sample(StereoFrame::new(0.5, 0.5));
        assert!(out.left.is_finite());
        assert!(out.right.is_finite());
    }
    assert_eq!(engine.active_grain_count(), 0);
}

#[test]
fn granular_engine_overlap_add_is_bounded_and_deterministic() {
    let params = GranularParams {
        grain_size_samples: 256,
        density_hz: 120.0,
        pitch_ratio: 1.25,
        position_norm: 0.3,
        spray_norm: 0.2,
        stereo_width: 0.8,
        mix: 0.75,
        safety_ceiling: 1.0,
    };
    let mut a: GranularEngine<DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS> =
        GranularEngine::new(48_000.0);
    let mut b: GranularEngine<DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS> =
        GranularEngine::new(48_000.0);
    a.set_params(params);
    b.set_params(params);
    a.seed_rng(42);
    b.seed_rng(42);

    let mut energy = 0.0_f32;
    for i in 0..1024usize {
        let x = ((i as f32) * 0.05).sin() * 0.7;
        let out_a = a.process_sample(StereoFrame::new(x, -x * 0.5));
        let out_b = b.process_sample(StereoFrame::new(x, -x * 0.5));
        assert_eq!(out_a, out_b);
        assert!(out_a.left.is_finite() && out_a.left.abs() <= 1.0);
        assert!(out_a.right.is_finite() && out_a.right.abs() <= 1.0);
        energy += out_a.left * out_a.left + out_a.right * out_a.right;
    }
    assert!(energy > 1.0);
}

#[test]
fn granular_engine_sanitizes_corrupted_stereo_block() {
    let mut engine: GranularEngine<1024, 8> = GranularEngine::new(48_000.0);
    let subnormal = f32::from_bits(1);
    let in_l = [f32::NAN, f32::INFINITY, subnormal, 0.5, -0.5, 0.2];
    let in_r = [f32::NEG_INFINITY, f32::NAN, 0.3, subnormal, 0.4, -0.2];
    let mut out_l = [0.0_f32; 6];
    let mut out_r = [0.0_f32; 6];
    engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);

    for i in 0..6 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
    let stats = engine.stats();
    assert!(stats.nan_count >= 2);
    assert!(stats.inf_count >= 2);
    assert!(stats.subnormal_count >= 2);
}

#[test]
fn synth_dsp_produces_stereo_output_and_respects_bypass() {
    let mut dsp: WavetableGranularDsp = WavetableGranularDsp::new(48_000.0);
    dsp.set_osc_frequency_hz(330.0);
    dsp.set_osc_morph(0.4);
    dsp.set_osc_gain(0.6);
    dsp.set_granular_params(GranularParams {
        grain_size_samples: 256,
        density_hz: 60.0,
        pitch_ratio: 1.0,
        position_norm: 0.2,
        spray_norm: 0.15,
        stereo_width: 0.9,
        mix: 0.8,
        safety_ceiling: 1.0,
    });

    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];
    dsp.process_synth_block(&mut out_l, &mut out_r);

    let mut max_abs = 0.0_f32;
    for i in 0..512 {
        assert!(out_l[i].is_finite() && out_l[i].abs() <= 1.0);
        assert!(out_r[i].is_finite() && out_r[i].abs() <= 1.0);
        max_abs = max_abs.max(out_l[i].abs()).max(out_r[i].abs());
    }
    assert!(max_abs > 0.05);

    dsp.set_bypass(true);
    let mut left = [f32::NAN, 0.25, 2.0, -2.0];
    let mut right = [f32::INFINITY, f32::from_bits(1), -0.5, 0.5];
    dsp.process_stereo_inplace(&mut left, &mut right);
    assert_eq!(left[0], 0.0);
    assert_eq!(left[1], 0.25);
    assert_eq!(left[2], 1.0);
    assert_eq!(left[3], -1.0);
    assert_eq!(right[0], 0.0);
    assert_eq!(right[1], 0.0);
    assert_eq!(right[2], -0.5);
    assert_eq!(right[3], 0.5);
    assert!(dsp.stats().total_sanitized() >= 3);

    dsp.reset();
    assert_eq!(dsp.stats(), SanitizeStats::new());
    assert_eq!(dsp.granular().active_grain_count(), 0);
}
