#[path = "../src/wavetable_granular_dsp/mod.rs"]
mod wavetable_granular_dsp;

use core::mem::size_of;
use wavetable_granular_dsp::{
    DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS, DEFAULT_SAFETY_CEILING, DEFAULT_SAMPLE_RATE,
    DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE, GranularEngine, GranularParams, MAX_SAFETY_CEILING,
    MAX_SAMPLE_RATE, MIN_GRAIN_SIZE, MIN_SAFETY_CEILING, MIN_SAMPLE_RATE, OnePoleSmoother,
    SanitizeStats, StereoFrame, WavetableBank, WavetableGranularDsp, WavetableOscillator,
    hann_window, sanitize_and_clamp, sanitize_sample, sanitize_sample_rate,
    sanitize_sample_tracked, sanitize_unit, wrap_phase,
};

fn assert_copy_send_sync<T: Copy + Clone + Send + Sync>() {}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    let len = a.len().min(b.len());
    let mut best = 0.0_f32;
    let mut i = 0usize;
    while i < len {
        let diff = (a[i] - b[i]).abs();
        if diff > best {
            best = diff;
        }
        i += 1;
    }
    best
}

#[test]
fn phase_wrap_handles_boundaries_and_non_finite_values() {
    assert_eq!(wrap_phase(0.0), 0.0);
    assert_eq!(wrap_phase(-0.0), 0.0);
    assert_eq!(wrap_phase(1.0), 0.0);
    assert_eq!(wrap_phase(2.0), 0.0);
    assert_eq!(wrap_phase(-1.0), 0.0);
    assert_eq!(wrap_phase(f32::NAN), 0.0);
    assert_eq!(wrap_phase(f32::INFINITY), 0.0);
    assert_eq!(wrap_phase(f32::NEG_INFINITY), 0.0);
    assert_eq!(wrap_phase(f32::from_bits(1)), 0.0);

    assert!((wrap_phase(1.375) - 0.375).abs() < 1.0e-6);
    assert!((wrap_phase(42.25) - 0.25).abs() < 1.0e-5);
    assert!((wrap_phase(-0.125) - 0.875).abs() < 1.0e-6);
    assert!((wrap_phase(-3.625) - 0.375).abs() < 1.0e-6);

    let tiny_neg = -1.0e-7_f32;
    let wrapped_tiny = wrap_phase(tiny_neg);
    assert!(wrapped_tiny >= 0.0 && wrapped_tiny < 1.0);
}

#[test]
fn oscillator_phase_accumulation_wraps_across_multiple_cycles_and_pm() {
    let mut osc: WavetableOscillator<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE> =
        WavetableOscillator::new(DEFAULT_SAMPLE_RATE);
    osc.set_frequency_hz(480.0);
    osc.set_gain(1.0);
    osc.set_phase(0.0);

    for _ in 0..500 {
        let sample = osc.next_sample();
        assert!(sample.is_finite());
        assert!(sample.abs() <= 1.0 + 1.0e-6);
        let p = osc.phase();
        assert!(p >= 0.0 && p < 1.0);
    }
    assert!(osc.phase() < 0.02 || osc.phase() > 0.98);

    osc.set_phase(-0.25);
    assert!((osc.phase() - 0.75).abs() < 1.0e-6);
    osc.set_phase(2.5);
    assert!((osc.phase() - 0.5).abs() < 1.0e-6);

    let mut bank: WavetableBank<1, 4> = WavetableBank::zeroed();
    assert!(bank.set_frame(0, &[0.0, 1.0, 0.0, -1.0]));
    let mut pm_osc = WavetableOscillator::with_bank(DEFAULT_SAMPLE_RATE, bank);
    pm_osc.set_frequency_hz(0.0);
    pm_osc.set_gain(1.0);
    pm_osc.set_phase(0.875);
    let wrapped_pm = pm_osc.next_sample_with_pm(0.375);
    assert!((wrapped_pm - 1.0).abs() < 1.0e-6);
    let neg_pm = pm_osc.next_sample_with_pm(-0.125);
    assert!((neg_pm - (-1.0)).abs() < 1.0e-6);

    let nan_pm = pm_osc.next_sample_with_pm(f32::NAN);
    assert!(nan_pm.is_finite());
    assert!(pm_osc.stats().nan_count >= 1);
}

#[test]
fn oscillator_frequency_and_gain_respect_safe_clamps() {
    let mut osc: WavetableOscillator<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE> =
        WavetableOscillator::new(48_000.0);
    osc.set_frequency_hz(100_000.0);
    assert!((osc.frequency_hz() - (48_000.0 * 0.49)).abs() < 1.0e-3);
    osc.set_frequency_hz(-50.0);
    assert_eq!(osc.frequency_hz(), 0.0);
    let prev_freq = osc.frequency_hz();
    osc.set_frequency_hz(f32::NAN);
    assert_eq!(osc.frequency_hz(), prev_freq);

    osc.set_gain(10.0);
    assert_eq!(osc.gain(), 2.0);
    osc.set_gain(-1.0);
    assert_eq!(osc.gain(), 0.0);
    osc.set_gain(f32::INFINITY);
    assert_eq!(osc.gain(), 0.0);

    osc.set_morph_position(0.35);
    assert!((osc.morph_position() - 0.35).abs() < 1.0e-6);
    assert!(osc.set_frame(0, &[0.25, 0.5, -0.5, -0.25]));
    assert!(!osc.set_frame(DEFAULT_TABLE_FRAMES, &[0.0]));
}

#[test]
fn cross_frame_morph_interpolation_is_exact_and_clamped() {
    let mut bank: WavetableBank<3, 4> = WavetableBank::zeroed();
    assert!(bank.set_frame(0, &[0.0, 0.0, 0.0, 0.0]));
    assert!(bank.set_frame(1, &[0.5, 1.0, 0.5, 0.0]));
    assert!(bank.set_frame(2, &[1.0, 0.0, -1.0, 0.0]));
    assert!(!bank.set_frame(3, &[1.0, 1.0, 1.0, 1.0]));

    assert!((bank.sample_morph_linear(0.0, 0.25) - 0.0).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.25, 0.25) - 0.5).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.5, 0.25) - 1.0).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.75, 0.25) - 0.5).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(1.0, 0.25) - 0.0).abs() < 1.0e-6);

    assert!((bank.sample_morph_linear(0.75, 0.5) - (-0.25)).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.5, 0.875) - 0.25).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(1.0, 0.875) - 0.5).abs() < 1.0e-6);
    assert!((bank.sample_morph_linear(0.75, 0.875) - 0.375).abs() < 1.0e-6);

    assert_eq!(bank.sample_morph_linear(-2.0, 0.0), 0.0);
    assert!((bank.sample_morph_linear(5.0, 0.0) - 1.0).abs() < 1.0e-6);
    assert_eq!(bank.sample_morph_linear(f32::NAN, 0.25), 0.0);
    assert_eq!(bank.sample_morph_linear(f32::INFINITY, 0.25), 0.0);

    let mut single: WavetableBank<1, 4> = WavetableBank::zeroed();
    assert!(single.set_frame(0, &[0.2, 0.6, -0.4, 0.0]));
    assert!((single.sample_morph_linear(0.9, 0.125) - 0.4).abs() < 1.0e-6);
}

#[test]
fn builtin_morph_bank_evolves_across_frames_and_stays_bounded() {
    let bank: WavetableBank<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE> =
        WavetableBank::builtin_morph();
    let mut frame_zero = [0.0_f32; 32];
    let mut frame_last = [0.0_f32; 32];
    for i in 0..32usize {
        let phase = i as f32 / 32.0;
        let a = bank.sample_morph_linear(0.0, phase);
        let mid = bank.sample_morph_linear(0.5, phase);
        let b = bank.sample_morph_linear(1.0, phase);
        assert!(a.is_finite() && a.abs() <= 1.0);
        assert!(mid.is_finite() && mid.abs() <= 1.0);
        assert!(b.is_finite() && b.abs() <= 1.0);
        frame_zero[i] = a;
        frame_last[i] = b;
    }
    assert!(max_abs_diff(&frame_zero, &frame_last) > 0.25);
}

#[test]
fn hann_window_properties_and_overlap_sum_normalization() {
    assert_eq!(hann_window(0.0), 0.0);
    assert_eq!(hann_window(1.0), 0.0);
    assert_eq!(hann_window(-0.5), 0.0);
    assert_eq!(hann_window(1.5), 0.0);
    assert_eq!(hann_window(f32::NAN), 0.0);
    assert_eq!(hann_window(f32::INFINITY), 0.0);
    assert_eq!(hann_window(f32::NEG_INFINITY), 0.0);
    assert!((hann_window(0.5) - 1.0).abs() < 1.0e-6);

    for step in 1..20usize {
        let p = step as f32 / 20.0;
        let w1 = hann_window(p);
        let w2 = hann_window(1.0 - p);
        assert!(w1 >= 0.0 && w1 <= 1.0);
        assert!((w1 - w2).abs() < 1.0e-6);
    }

    for i in 0..100usize {
        let p = i as f32 / 100.0;
        let p_half = wrap_phase(p + 0.5);
        let cola_50 = hann_window(p) + hann_window(p_half);
        assert!((cola_50 - 1.0).abs() < 1.0e-5);
        let cola_75 = hann_window(p)
            + hann_window(wrap_phase(p + 0.25))
            + hann_window(wrap_phase(p + 0.5))
            + hann_window(wrap_phase(p + 0.75));
        assert!((cola_75 - 2.0).abs() < 1.0e-5);
    }
}

#[test]
fn granular_overlap_add_normalizes_stacked_hann_grains_without_clipping() {
    let mut engine: GranularEngine<2048, 8> = GranularEngine::new(DEFAULT_SAMPLE_RATE);
    engine.set_params(GranularParams {
        grain_size_samples: 128,
        density_hz: 0.0,
        pitch_ratio: 1.0,
        position_norm: 0.0,
        spray_norm: 0.0,
        stereo_width: 0.0,
        mix: 1.0,
        safety_ceiling: 2.0,
    });
    engine.seed_rng(7);

    for _ in 0..512 {
        let _ = engine.process_sample(StereoFrame::new(1.0, 1.0));
    }

    for _ in 0..8 {
        assert!(engine.trigger_grain());
    }
    assert_eq!(engine.active_grain_count(), 8);

    let mut peak = 0.0_f32;
    let pan_center = core::f32::consts::FRAC_1_SQRT_2;
    for _ in 0..128 {
        let out = engine.process_sample(StereoFrame::new(1.0, 1.0));
        assert!(out.left.is_finite() && out.right.is_finite());
        assert!((out.left - out.right).abs() < 1.0e-5);
        assert!(out.left <= pan_center + 1.0e-4);
        assert!(out.left >= 0.0);
        if out.left > peak {
            peak = out.left;
        }
    }
    assert!(peak > 0.5);
    assert_eq!(engine.stats().clamp_count, 0);
    assert_eq!(engine.active_grain_count(), 0);
}

#[test]
fn deterministic_spray_repeats_with_same_seed_and_diverges_across_seeds() {
    let params = GranularParams {
        grain_size_samples: 192,
        density_hz: 150.0,
        pitch_ratio: 1.15,
        position_norm: 0.45,
        spray_norm: 0.65,
        stereo_width: 0.85,
        mix: 1.0,
        safety_ceiling: DEFAULT_SAFETY_CEILING,
    };

    let mut input_l = [0.0_f32; 768];
    let mut input_r = [0.0_f32; 768];
    for i in 0..768usize {
        let t = i as f32;
        input_l[i] = (t * 0.031).sin() * 0.8;
        input_r[i] = (t * 0.073).cos() * 0.7;
    }

    let mut out_a_l = [0.0_f32; 768];
    let mut out_a_r = [0.0_f32; 768];
    let mut out_b_l = [0.0_f32; 768];
    let mut out_b_r = [0.0_f32; 768];
    let mut out_c_l = [0.0_f32; 768];
    let mut out_c_r = [0.0_f32; 768];

    let mut a: GranularEngine<DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS> =
        GranularEngine::new(DEFAULT_SAMPLE_RATE);
    let mut b: GranularEngine<DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS> =
        GranularEngine::new(DEFAULT_SAMPLE_RATE);
    let mut c: GranularEngine<DEFAULT_GRAIN_BUFFER_LEN, DEFAULT_MAX_GRAINS> =
        GranularEngine::new(DEFAULT_SAMPLE_RATE);

    a.set_params(params);
    b.set_params(params);
    c.set_params(params);
    a.seed_rng(0xDEAD_BEEF);
    b.seed_rng(0xDEAD_BEEF);
    c.seed_rng(0xCAFE_BABE);

    a.process_block(&input_l, &input_r, &mut out_a_l, &mut out_a_r);
    b.process_block(&input_l, &input_r, &mut out_b_l, &mut out_b_r);
    c.process_block(&input_l, &input_r, &mut out_c_l, &mut out_c_r);

    for i in 0..768usize {
        assert_eq!(out_a_l[i].to_bits(), out_b_l[i].to_bits());
        assert_eq!(out_a_r[i].to_bits(), out_b_r[i].to_bits());
    }
    assert!(max_abs_diff(&out_a_l, &out_c_l) > 1.0e-3 || max_abs_diff(&out_a_r, &out_c_r) > 1.0e-3);

    a.reset();
    b.reset();
    a.set_params(params);
    b.set_params(params);
    a.seed_rng(0);
    b.seed_rng(0);
    a.process_block(&input_l, &input_r, &mut out_a_l, &mut out_a_r);
    b.process_block(&input_l, &input_r, &mut out_b_l, &mut out_b_r);
    for i in 0..768usize {
        assert_eq!(out_a_l[i].to_bits(), out_b_l[i].to_bits());
        assert_eq!(out_a_r[i].to_bits(), out_b_r[i].to_bits());
    }

    let no_jitter = GranularParams {
        spray_norm: 0.0,
        stereo_width: 0.0,
        ..params
    };
    a.reset();
    c.reset();
    a.set_params(no_jitter);
    c.set_params(no_jitter);
    a.seed_rng(111);
    c.seed_rng(99999);
    a.process_block(&input_l, &input_r, &mut out_a_l, &mut out_a_r);
    c.process_block(&input_l, &input_r, &mut out_c_l, &mut out_c_r);
    for i in 0..768usize {
        assert_eq!(out_a_l[i].to_bits(), out_c_l[i].to_bits());
        assert_eq!(out_a_r[i].to_bits(), out_c_r[i].to_bits());
    }
}

#[test]
fn zero_allocation_types_and_zero_sized_boundaries_are_safe() {
    assert_copy_send_sync::<SanitizeStats>();
    assert_copy_send_sync::<StereoFrame>();
    assert_copy_send_sync::<OnePoleSmoother>();
    assert_copy_send_sync::<GranularParams>();
    assert_copy_send_sync::<WavetableBank<4, 64>>();
    assert_copy_send_sync::<WavetableOscillator<4, 64>>();
    assert_copy_send_sync::<GranularEngine<256, 8>>();
    assert_copy_send_sync::<WavetableGranularDsp<4, 64, 256, 8>>();

    assert!(size_of::<WavetableBank<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE>>() > 0);
    assert_eq!(
        size_of::<WavetableBank<DEFAULT_TABLE_FRAMES, DEFAULT_TABLE_SIZE>>(),
        DEFAULT_TABLE_FRAMES * DEFAULT_TABLE_SIZE * size_of::<f32>()
    );
    assert!(size_of::<WavetableGranularDsp>() < 65_536);

    let zero_bank: WavetableBank<0, 0> = WavetableBank::builtin_morph();
    assert_eq!(zero_bank.sample_frame_linear(0, 0.25), 0.0);
    assert_eq!(zero_bank.sample_morph_linear(0.5, 0.25), 0.0);

    let mut zero_osc: WavetableOscillator<0, 0> = WavetableOscillator::new(DEFAULT_SAMPLE_RATE);
    assert_eq!(zero_osc.next_sample(), 0.0);
    let mut empty_mono: [f32; 0] = [];
    zero_osc.process_block(&mut empty_mono);

    let mut zero_engine: GranularEngine<0, 0> = GranularEngine::new(DEFAULT_SAMPLE_RATE);
    assert!(!zero_engine.trigger_grain());
    assert_eq!(zero_engine.active_grain_count(), 0);
    assert_eq!(
        zero_engine.process_sample(StereoFrame::new(0.5, -0.5)),
        StereoFrame::ZERO
    );

    let empty_in: [f32; 0] = [];
    let mut empty_out_l: [f32; 0] = [];
    let mut empty_out_r: [f32; 0] = [];
    zero_engine.process_block(&empty_in, &empty_in, &mut empty_out_l, &mut empty_out_r);
    zero_engine.process_inplace(&mut empty_out_l, &mut empty_out_r);

    let mut zero_dsp: WavetableGranularDsp<0, 0, 0, 0> =
        WavetableGranularDsp::new(DEFAULT_SAMPLE_RATE);
    assert_eq!(zero_dsp.process_synth_sample(), StereoFrame::ZERO);
    zero_dsp.process_synth_block(&mut empty_out_l, &mut empty_out_r);
    zero_dsp.process_stereo_block(&empty_in, &empty_in, &mut empty_out_l, &mut empty_out_r);
    zero_dsp.process_stereo_inplace(&mut empty_out_l, &mut empty_out_r);
}

#[test]
fn extreme_parameter_and_mismatched_slice_boundaries_never_produce_non_finite() {
    assert_eq!(sanitize_sample_rate(0.0), MIN_SAMPLE_RATE);
    assert_eq!(sanitize_sample_rate(-500.0), MIN_SAMPLE_RATE);
    assert_eq!(sanitize_sample_rate(1.0e9), MAX_SAMPLE_RATE);
    assert_eq!(sanitize_sample_rate(f32::NAN), DEFAULT_SAMPLE_RATE);
    assert_eq!(sanitize_sample_rate(f32::INFINITY), DEFAULT_SAMPLE_RATE);

    assert_eq!(sanitize_unit(-1.0, 0.5), 0.0);
    assert_eq!(sanitize_unit(2.0, 0.5), 1.0);
    assert_eq!(sanitize_unit(f32::NAN, 0.4), 0.4);

    let extreme = GranularParams {
        grain_size_samples: 0,
        density_hz: f32::INFINITY,
        pitch_ratio: f32::NEG_INFINITY,
        position_norm: f32::NAN,
        spray_norm: 3.0,
        stereo_width: -2.0,
        mix: f32::NAN,
        safety_ceiling: 0.0,
    }
    .clamped(64);
    assert_eq!(extreme.grain_size_samples, MIN_GRAIN_SIZE);
    assert!(extreme.density_hz.is_finite());
    assert!(extreme.pitch_ratio.is_finite());
    assert!((extreme.position_norm - 0.25).abs() < 1.0e-6);
    assert_eq!(extreme.spray_norm, 1.0);
    assert_eq!(extreme.stereo_width, 0.0);
    assert!((extreme.mix - 0.5).abs() < 1.0e-6);
    assert_eq!(extreme.safety_ceiling, MIN_SAFETY_CEILING);

    let mut stats = SanitizeStats::new();
    assert_eq!(
        sanitize_and_clamp(10.0, f32::NAN, &mut stats),
        DEFAULT_SAFETY_CEILING
    );
    assert_eq!(
        sanitize_and_clamp(-10.0, 99.0, &mut stats),
        -MAX_SAFETY_CEILING
    );
    assert_eq!(sanitize_sample_tracked(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_sample(f32::from_bits(1)), 0.0);
    assert_eq!(stats.clamp_count, 2);
    assert_eq!(stats.nan_count, 1);

    let mut dsp: WavetableGranularDsp<4, 32, 256, 4> = WavetableGranularDsp::new(f32::NAN);
    dsp.set_sample_rate(-1.0);
    dsp.set_safety_ceiling(99.0);
    dsp.set_granular_params(GranularParams {
        grain_size_samples: usize::MAX,
        density_hz: 9999.0,
        pitch_ratio: 99.0,
        position_norm: 9.0,
        spray_norm: 9.0,
        stereo_width: 9.0,
        mix: 9.0,
        safety_ceiling: f32::NAN,
    });

    let in_l = [0.5_f32, f32::NAN, 3.0, -3.0, 0.1];
    let in_r = [f32::INFINITY, -0.5, 0.2];
    let mut out_l = [99.0_f32; 4];
    let mut out_r = [99.0_f32; 2];
    dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
    for i in 0..2usize {
        assert!(out_l[i].is_finite() && out_l[i].abs() <= DEFAULT_SAFETY_CEILING + 1.0e-6);
        assert!(out_r[i].is_finite() && out_r[i].abs() <= DEFAULT_SAFETY_CEILING + 1.0e-6);
    }
    assert_eq!(out_l[2], 99.0);
    assert_eq!(out_l[3], 99.0);

    dsp.set_bypass(true);
    assert!(dsp.is_bypassed());
    let mut b_l = [f32::NAN, 2.5];
    let mut b_r = [f32::from_bits(1), -2.5];
    dsp.process_stereo_inplace(&mut b_l, &mut b_r);
    assert_eq!(b_l, [0.0, DEFAULT_SAFETY_CEILING]);
    assert_eq!(b_r, [0.0, -DEFAULT_SAFETY_CEILING]);
    assert!(dsp.stats().total_sanitized() >= 4);

    dsp.set_osc_morph(0.6);
    assert!((dsp.oscillator().morph_position() - 0.6).abs() < 1.0e-6);
    dsp.oscillator_mut().set_phase(0.25);
    assert!((dsp.oscillator().phase() - 0.25).abs() < 1.0e-6);
    dsp.granular_mut().seed_rng(123);

    dsp.reset_stats();
    assert_eq!(dsp.stats(), SanitizeStats::new());
}
