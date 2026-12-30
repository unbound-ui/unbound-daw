use std::f64::consts::PI;

use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::mastering_chain::{
    MasteringLimiterConfig, SidechainCompressorConfig, SidechainSource,
};
use unbound_daw_dsp::mod_matrix_rt::{
    MAX_TRACK_MOD_SOURCES, ModCurveKind, ModPolarity, ModRouteConfig, ModScope, ModTargetDescriptor,
};
use unbound_daw_dsp::nodes::{NoteSource, ParametricEqParams, SynthPolyParams, Waveform};
use unbound_daw_dsp::simd_kernels::{
    BlockGainRamp, BranchlessBlockSmoother, DEFAULT_EQ_CONTROL_INTERVAL,
    DEFAULT_MOD_CONTROL_INTERVAL, EngineScratchBuffers, FastMasteringLimiter,
    FastSidechainCompressor, MonotonicMaxWindow, RouteDrivenModEvaluator, SIMD_LANE_WIDTH,
    SOA_MAX_VOICES, SoaVoiceBank, StereoBiquadCoeffs, StereoBiquadState, StereoMultiBandEq,
    StereoThreeBandEq, fill_ramp_buffer, mix_add_mono_ramp, mix_add_stereo_pan_send,
    mix_add_stereo_ramp,
};
use unbound_daw_dsp::smoother::{DENORMAL_FLUSH_THRESHOLD, param_key_hash};

const BLOCK_LENS: [usize; 22] = [
    0, 1, 2, 3, 5, 7, 8, 9, 13, 15, 16, 17, 31, 33, 37, 63, 64, 65, 127, 128, 129, 193,
];

const SAMPLE_RATE_HZ: f64 = 48_000.0;

fn pathological_pattern() -> [f64; 16] {
    [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        1e-310,
        -1e-310,
        f64::MIN_POSITIVE * 0.5,
        -f64::MIN_POSITIVE * 0.5,
        f64::from_bits(1),
        f64::from_bits(1 | (1_u64 << 63)),
        0.25,
        -0.5,
        0.85,
        -0.95,
        1.0,
    ]
}

fn subnormal_pattern() -> [f64; 12] {
    [
        1e-310,
        -1e-310,
        1e-315,
        -1e-315,
        f64::MIN_POSITIVE * 0.5,
        -f64::MIN_POSITIVE * 0.5,
        f64::MIN_POSITIVE * 0.1,
        -f64::MIN_POSITIVE * 0.1,
        f64::from_bits(1),
        f64::from_bits(1 | (1_u64 << 63)),
        0.0,
        -0.0,
    ]
}

fn assert_all_finite(samples: &[f64]) {
    for &sample in samples {
        assert!(sample.is_finite());
    }
}

fn assert_all_finite_bounded(samples: &[f64], max_abs: f64) {
    for &sample in samples {
        assert!(sample.is_finite());
        assert!(sample.abs() <= max_abs);
    }
}

fn default_limiter_config(enabled: bool, dc_block_enabled: bool) -> MasteringLimiterConfig {
    MasteringLimiterConfig {
        enabled,
        drive_db: 4.5,
        ceiling_dbtp: -1.0,
        release_ms: 60.0,
        tape_warmth: 0.4,
        dc_block_enabled,
        smoothing_tau_ms: 5.0,
    }
}

fn default_compressor_config(
    enabled: bool,
    sidechain_source: SidechainSource,
    smoothing_tau_ms: f64,
) -> SidechainCompressorConfig {
    SidechainCompressorConfig {
        enabled,
        sidechain_source,
        threshold_db: -18.0,
        ratio: 4.0,
        attack_ms: 6.0,
        release_ms: 80.0,
        knee_db: 6.0,
        makeup_gain_db: 2.0,
        dry_wet: 0.75,
        sidechain_hpf_hz: 90.0,
        smoothing_tau_ms,
    }
}

#[test]
fn branchless_block_smoother_rejects_non_finite_and_handles_subnormals() {
    let bad_values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    for bad in bad_values {
        let mut sm = BranchlessBlockSmoother::new(bad, 8.0, SAMPLE_RATE_HZ);
        assert!(sm.current().is_finite());
        assert!(sm.target().is_finite());
        assert_eq!(sm.current(), 0.0);
        assert_eq!(sm.target(), 0.0);

        sm.set_target(0.65);
        assert_eq!(sm.target(), 0.65);
        sm.set_target(bad);
        assert_eq!(sm.target(), 0.65);

        sm.reset(bad);
        assert_eq!(sm.current(), 0.0);
        assert_eq!(sm.target(), 0.0);
    }

    let mut sm = BranchlessBlockSmoother::new(1e-312, 6.0, SAMPLE_RATE_HZ);
    sm.set_target(0.0);
    for &len in &BLOCK_LENS {
        let mut buf = vec![f64::NAN; len];
        sm.fill_block(&mut buf);
        assert_all_finite(&buf);
        assert!(sm.current().is_finite());
        assert!(sm.target().is_finite());
    }

    let mut ramp_sm = BranchlessBlockSmoother::new(0.1, 4.0, SAMPLE_RATE_HZ);
    ramp_sm.set_target(0.95);
    for &len in &BLOCK_LENS {
        let ramp = ramp_sm.advance_block(len);
        for idx in 0..len {
            let v = ramp.sample_at(idx);
            assert!(v.is_finite());
        }
        assert!(ramp_sm.current().is_finite());
    }

    let settled = BranchlessBlockSmoother::new(0.5, 5.0, SAMPLE_RATE_HZ);
    assert!(settled.is_settled());
    assert_eq!(SIMD_LANE_WIDTH, 8);
}

#[test]
fn block_gain_ramp_and_mix_add_non_multiple_of_eight_and_subnormals() {
    let subnormals = subnormal_pattern();

    for &len in &BLOCK_LENS {
        let mut ramp_buf = vec![0.0_f64; len];
        fill_ramp_buffer(&mut ramp_buf, BlockGainRamp::constant(0.5));
        assert_all_finite(&ramp_buf);

        let linear = BlockGainRamp::linear(0.1, 0.9, len);
        fill_ramp_buffer(&mut ramp_buf, linear);
        assert_all_finite(&ramp_buf);

        let mut sm = BranchlessBlockSmoother::new(0.2, 5.0, SAMPLE_RATE_HZ);
        sm.set_target(0.8);
        let exp_ramp = sm.advance_block(len);
        fill_ramp_buffer(&mut ramp_buf, exp_ramp);
        assert_all_finite(&ramp_buf);

        let src_l: Vec<f64> = (0..len).map(|i| subnormals[i % subnormals.len()]).collect();
        let src_r: Vec<f64> = (0..len)
            .map(|i| subnormals[(i + 5) % subnormals.len()])
            .collect();

        let mut dst_mono = vec![0.0_f64; len];
        let mut ref_mono = vec![0.0_f64; len];
        mix_add_mono_ramp(&mut dst_mono, &src_l, exp_ramp);
        for i in 0..len {
            ref_mono[i] += src_l[i] * exp_ramp.sample_at(i);
            assert!(dst_mono[i].is_finite());
            assert!((dst_mono[i] - ref_mono[i]).abs() <= 1e-12);
        }

        let mut bus_l = vec![0.0_f64; len];
        let mut bus_r = vec![0.0_f64; len];
        mix_add_stereo_ramp(
            &mut bus_l,
            &mut bus_r,
            &src_l,
            &src_r,
            linear,
            BlockGainRamp::constant(0.4),
        );
        assert_all_finite(&bus_l);
        assert_all_finite(&bus_r);

        let mut send_l = vec![0.0_f64; len];
        let mut send_r = vec![0.0_f64; len];
        mix_add_stereo_pan_send(
            &mut bus_l,
            &mut bus_r,
            &mut send_l,
            &mut send_r,
            &src_l,
            &src_r,
            exp_ramp,
            linear,
            BlockGainRamp::constant(0.25),
        );
        assert_all_finite(&bus_l);
        assert_all_finite(&bus_r);
        assert_all_finite(&send_l);
        assert_all_finite(&send_r);

        let mut scratch = EngineScratchBuffers::new();
        scratch.track_l.fill(1.0);
        scratch.track_r.fill(1.0);
        scratch.aux_l.fill(1.0);
        scratch.aux_r.fill(1.0);
        scratch.clear_track(len);
        scratch.clear_aux(len);
        let cleared = len.min(BLOCK_FRAMES);
        for i in 0..cleared {
            assert_eq!(scratch.track_l[i], 0.0);
            assert_eq!(scratch.track_r[i], 0.0);
            assert_eq!(scratch.aux_l[i], 0.0);
            assert_eq!(scratch.aux_r[i], 0.0);
        }
    }
}

#[test]
fn fast_mastering_limiter_immune_to_nan_inf_subnormal_and_tail_lengths() {
    let pattern = pathological_pattern();
    let ceiling_linear = 10.0_f64.powf((-1.0 - 0.25) / 20.0);

    for (enabled, dc_block) in [(true, true), (true, false), (false, true)] {
        let cfg = default_limiter_config(enabled, dc_block);
        let limiter_res = FastMasteringLimiter::new(cfg, SAMPLE_RATE_HZ);
        assert!(limiter_res.is_ok());
        let Ok(mut limiter) = limiter_res else {
            return;
        };

        for &len in &BLOCK_LENS {
            let in_l: Vec<f64> = (0..len).map(|i| pattern[i % pattern.len()]).collect();
            let in_r: Vec<f64> = (0..len).map(|i| pattern[(i + 7) % pattern.len()]).collect();
            let mut out_l = vec![f64::NAN; len];
            let mut out_r = vec![f64::NAN; len];

            limiter.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
            if enabled {
                assert_all_finite_bounded(&out_l, ceiling_linear + 1e-12);
                assert_all_finite_bounded(&out_r, ceiling_linear + 1e-12);
            } else {
                assert_all_finite(&out_l);
                assert_all_finite(&out_r);
            }
        }

        let clean_l: Vec<f64> = (0..128)
            .map(|i| (2.0 * PI * 440.0 * (i as f64) / SAMPLE_RATE_HZ).sin() * 0.4)
            .collect();
        let clean_r: Vec<f64> = (0..128)
            .map(|i| (2.0 * PI * 660.0 * (i as f64) / SAMPLE_RATE_HZ).cos() * 0.4)
            .collect();
        let mut out_l = vec![0.0_f64; 128];
        let mut out_r = vec![0.0_f64; 128];
        limiter.process_block(&clean_l, &clean_r, &mut out_l, &mut out_r);
        assert_all_finite(&out_l);
        assert_all_finite(&out_r);
        assert!(limiter.peak_gain_reduction_db().is_finite());
        assert!(limiter.max_output_true_peak_dbtp().is_finite());
    }
}

#[test]
fn fast_sidechain_compressor_immune_to_nan_inf_subnormal_main_and_key() {
    let pattern = pathological_pattern();
    let cases = [
        (true, SidechainSource::Internal, 5.0),
        (true, SidechainSource::External, 5.0),
        (true, SidechainSource::External, 0.5),
        (false, SidechainSource::Internal, 5.0),
    ];

    for (enabled, source, tau_ms) in cases {
        let cfg = default_compressor_config(enabled, source, tau_ms);
        let comp_res = FastSidechainCompressor::new(cfg, SAMPLE_RATE_HZ);
        assert!(comp_res.is_ok());
        let Ok(mut comp) = comp_res else {
            return;
        };

        for &len in &BLOCK_LENS {
            let in_l: Vec<f64> = (0..len).map(|i| pattern[i % pattern.len()]).collect();
            let in_r: Vec<f64> = (0..len).map(|i| pattern[(i + 3) % pattern.len()]).collect();
            let key_l: Vec<f64> = (0..len).map(|i| pattern[(i + 5) % pattern.len()]).collect();
            let key_r: Vec<f64> = (0..len).map(|i| pattern[(i + 9) % pattern.len()]).collect();
            let mut out_l = vec![f64::NAN; len];
            let mut out_r = vec![f64::NAN; len];

            comp.process_block(&in_l, &in_r, &key_l, &key_r, &mut out_l, &mut out_r);
            assert_all_finite(&out_l);
            assert_all_finite(&out_r);
        }

        let clean_l = vec![0.3_f64; 64];
        let clean_r = vec![-0.25_f64; 64];
        let mut out_l = vec![0.0_f64; 64];
        let mut out_r = vec![0.0_f64; 64];
        comp.process_block(
            &clean_l, &clean_r, &clean_l, &clean_r, &mut out_l, &mut out_r,
        );
        assert_all_finite(&out_l);
        assert_all_finite(&out_r);
        assert!(comp.peak_gain_reduction_db().is_finite());
    }
}

#[test]
fn monotonic_max_window_handles_subnormals_non_multiple_lengths_and_reset() {
    let mut win = MonotonicMaxWindow::<13>::new();
    let seq = [
        0.0_f64,
        1e-310,
        f64::from_bits(1),
        f64::MIN_POSITIVE * 0.5,
        0.0,
        0.0,
        0.0,
        0.25,
        1e-308,
        0.1,
        0.5,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1e-312,
        0.75,
        0.2,
    ];
    let mut ring = [0.0_f64; 13];
    let mut pos = 0usize;
    for &val in &seq {
        ring[pos] = val;
        pos = (pos + 1) % 13;
        let want = ring.iter().copied().fold(0.0_f64, f64::max);
        let actual = win.push(val);
        assert!(actual.is_finite());
        assert_eq!(actual, want);
    }

    win.reset();
    assert_eq!(win.current_max(), 0.0);
    assert_eq!(win.push(1e-310), 1e-310);
}

#[test]
fn route_driven_mod_evaluator_immune_to_nan_inf_subnormal_and_tail_lengths() {
    let targets = [
        ModTargetDescriptor {
            node_idx: 0,
            param_hash: 101,
            base_norm: 0.5,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            smooth_ms: 4.0,
        },
        ModTargetDescriptor {
            node_idx: 0,
            param_hash: 102,
            base_norm: 0.25,
            param_min: -12.0,
            param_max: 12.0,
            param_log_scale: false,
            smooth_ms: 0.0,
        },
    ];
    let routes = [
        ModRouteConfig {
            source_idx: 0,
            via_source_idx: Some(1),
            target_node_idx: 0,
            target_param_hash: 101,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            depth: 0.8,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::SCurve,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 2,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: 101,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            depth: -0.6,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Exponential,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 1,
            via_source_idx: Some(3),
            target_node_idx: 0,
            target_param_hash: 102,
            param_min: -12.0,
            param_max: 12.0,
            param_log_scale: false,
            depth: 1.0,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Logarithmic,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 3,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: 102,
            param_min: -12.0,
            param_max: 12.0,
            param_log_scale: false,
            depth: 0.5,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
    ];

    let eval_res = RouteDrivenModEvaluator::compile(
        SAMPLE_RATE_HZ,
        4,
        &routes,
        &targets,
        DEFAULT_MOD_CONTROL_INTERVAL,
    );
    assert!(eval_res.is_ok());
    let Ok(mut eval) = eval_res else {
        return;
    };

    let pattern = pathological_pattern();
    for &len in &BLOCK_LENS {
        let mut frames = Vec::with_capacity(len);
        for i in 0..len {
            let mut src = [0.0_f64; MAX_TRACK_MOD_SOURCES];
            src[0] = pattern[i % pattern.len()];
            src[1] = pattern[(i + 1) % pattern.len()];
            src[2] = pattern[(i + 2) % pattern.len()];
            src[3] = pattern[(i + 3) % pattern.len()];
            frames.push(src);
        }
        let mut out = vec![f64::NAN; len];
        let written = eval.evaluate_block(&frames, 0, &mut out);
        assert_eq!(written, len);
        assert_all_finite_bounded(&out, 20_000.0 + 1e-9);
        for &v in &out {
            assert!(v >= 20.0 - 1e-9);
        }

        if let Some(t0) = eval.target_physical_value(0) {
            assert!(t0.is_finite());
            assert!((20.0..=20_000.0).contains(&t0));
        }
        if let Some(t1) = eval.target_physical_value(1) {
            assert!(t1.is_finite());
            assert!((-12.0..=12.0).contains(&t1));
        }
    }
}

#[test]
fn stereo_three_band_eq_rejects_non_finite_params_and_flushes_subnormals() {
    let mut biquad = StereoBiquadState::new();
    let coeffs = StereoBiquadCoeffs::peak(1_000.0, 6.0, 2.0, SAMPLE_RATE_HZ);
    let tiny = [
        DENORMAL_FLUSH_THRESHOLD * 0.1,
        -DENORMAL_FLUSH_THRESHOLD * 0.1,
    ];
    let out_pair = biquad.process_pair(tiny, coeffs);
    assert_all_finite(&out_pair);
    biquad.reset();
    let after_reset = biquad.process_pair([0.0, 0.0], coeffs);
    assert_eq!(after_reset, [0.0, 0.0]);

    let mut multi = StereoMultiBandEq::<4>::new();
    multi.set_band_coeffs(0, StereoBiquadCoeffs::low_shelf(100.0, 3.0, SAMPLE_RATE_HZ));
    multi.set_band_coeffs(
        1,
        StereoBiquadCoeffs::peak(900.0, -3.5, 1.8, SAMPLE_RATE_HZ),
    );
    multi.set_band_coeffs(
        2,
        StereoBiquadCoeffs::high_shelf(6_500.0, 2.0, SAMPLE_RATE_HZ),
    );
    multi.set_band_coeffs(3, StereoBiquadCoeffs::bypass());

    let params = ParametricEqParams::default();
    let mut eq = StereoThreeBandEq::with_control_interval(
        params,
        SAMPLE_RATE_HZ,
        DEFAULT_EQ_CONTROL_INTERVAL,
    );

    let hashes = [
        param_key_hash("low_freq_hz"),
        param_key_hash("low_gain_db"),
        param_key_hash("mid_freq_hz"),
        param_key_hash("mid_gain_db"),
        param_key_hash("mid_q"),
        param_key_hash("high_freq_hz"),
        param_key_hash("high_gain_db"),
        param_key_hash("output_gain_db"),
        param_key_hash("mix"),
    ];
    for &hash in &hashes {
        assert!(!eq.set_float_param_by_hash(hash, f64::NAN));
        assert!(!eq.set_float_param_by_hash(hash, f64::INFINITY));
        assert!(!eq.set_float_param_by_hash(hash, f64::NEG_INFINITY));
    }

    let subnormals = subnormal_pattern();
    for (step, &len) in BLOCK_LENS.iter().enumerate() {
        if step == 5 {
            assert!(eq.set_float_param_by_hash(param_key_hash("mid_gain_db"), 4.5));
            assert!(eq.set_float_param_by_hash(param_key_hash("output_gain_db"), -2.0));
            assert!(eq.set_float_param_by_hash(param_key_hash("mix"), 0.8));
        }

        let in_l: Vec<f64> = (0..len).map(|i| subnormals[i % subnormals.len()]).collect();
        let in_r: Vec<f64> = (0..len)
            .map(|i| subnormals[(i + 4) % subnormals.len()])
            .collect();
        let mut out_l = vec![f64::NAN; len];
        let mut out_r = vec![f64::NAN; len];
        eq.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        assert_all_finite(&out_l);
        assert_all_finite(&out_r);

        let mut m_out_l = vec![f64::NAN; len];
        let mut m_out_r = vec![f64::NAN; len];
        multi.process_block(&in_l, &in_r, &mut m_out_l, &mut m_out_r);
        assert_all_finite(&m_out_l);
        assert_all_finite(&m_out_r);
    }
}

#[test]
fn soa_voice_bank_handles_all_waveforms_non_multiple_of_eight_and_stealing() {
    let waveforms = [
        Waveform::Sine,
        Waveform::Saw,
        Waveform::Square,
        Waveform::Triangle,
    ];

    for waveform in waveforms {
        let params = SynthPolyParams {
            waveform,
            attack_ms: 2.0,
            decay_ms: 10.0,
            sustain: 0.55,
            release_ms: 12.0,
            detune_cents: 8.0,
            gain: 0.9,
        };
        let mut bank = SoaVoiceBank::new(params, SAMPLE_RATE_HZ);

        for idx in 0..(SOA_MAX_VOICES + 6) {
            let pitch = 40_u8.saturating_add((idx as u8) * 2);
            let vel = 70_u8.saturating_add((idx as u8) * 2);
            bank.note_on(pitch, vel, NoteSource::Sequence);
        }
        assert!(bank.active_voice_count() <= SOA_MAX_VOICES);

        for (step, &len) in BLOCK_LENS.iter().enumerate() {
            if step == 8 {
                bank.note_off(44, NoteSource::Sequence);
                bank.note_off(48, NoteSource::Sequence);
            }
            if step == 14 {
                bank.all_notes_off();
            }
            if step == 18 {
                bank.hard_fade(19);
            }
            let mut out_l = vec![f64::NAN; len];
            let mut out_r = vec![f64::NAN; len];
            bank.render_block(&mut out_l, &mut out_r);
            assert_all_finite_bounded(&out_l, 8.0);
            assert_all_finite_bounded(&out_r, 8.0);
            assert!(bank.active_voice_count() <= SOA_MAX_VOICES);
        }
    }
}
