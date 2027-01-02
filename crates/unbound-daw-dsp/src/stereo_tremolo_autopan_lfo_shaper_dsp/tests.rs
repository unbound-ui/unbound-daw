use super::*;

fn assert_close_f64(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "actual={} expected={} diff={} tol={}",
        actual,
        expected,
        diff,
        tol
    );
}

#[test]
fn math_kernels_match_reference_accuracy() {
    let angles: [f64; 10] = [
        -3.5 * core::f64::consts::PI,
        -core::f64::consts::PI,
        -core::f64::consts::FRAC_PI_2,
        -0.37,
        0.0,
        0.52,
        core::f64::consts::FRAC_PI_4,
        core::f64::consts::FRAC_PI_2,
        core::f64::consts::PI,
        5.25 * core::f64::consts::PI,
    ];
    for x in angles {
        assert_close_f64(sin_approx_f64(x), x.sin(), 1.0e-10);
        assert_close_f64(cos_approx_f64(x), x.cos(), 1.0e-10);
    }

    let exps: [f64; 7] = [-10.0, -2.5, -0.5, 0.0, 0.5, 2.5, 8.0];
    for x in exps {
        let reference = x.exp();
        assert!((exp_approx_f64(x) - reference).abs() / reference < 1.0e-9);
    }

    let sqrts: [f64; 8] = [0.0, 1.0e-6, 0.25, 0.5, 1.0, 2.0, 9.0, 12_345.678];
    for x in sqrts {
        assert_close_f64(sqrt_approx_f64(x), x.sqrt(), 1.0e-11);
    }

    let tanhs: [f64; 7] = [-10.0, -2.0, -0.5, 0.0, 0.5, 2.0, 10.0];
    for x in tanhs {
        assert_close_f64(tanh_approx_f64(x), x.tanh(), 1.0e-9);
    }

    assert_close_f64(db_to_linear_f64(0.0), 1.0, 1.0e-10);
    assert_close_f64(db_to_linear_f64(-6.020599913279624), 0.5, 1.0e-7);
    assert_close_f64(db_to_linear_f64(6.020599913279624), 2.0, 1.0e-7);
    assert_eq!(sin_approx_f64(f64::NAN), 0.0);
    assert_eq!(sqrt_approx_f64(-4.0), 0.0);
}

#[test]
fn wrap_unit_phase_handles_negative_and_large_values() {
    assert_close_f64(wrap_unit_phase(0.0), 0.0, 1.0e-12);
    assert_close_f64(wrap_unit_phase(1.0), 0.0, 1.0e-12);
    assert_close_f64(wrap_unit_phase(2.25), 0.25, 1.0e-12);
    assert_close_f64(wrap_unit_phase(-0.25), 0.75, 1.0e-12);
    assert_close_f64(wrap_unit_phase(-3.1), 0.9, 1.0e-12);
    assert_eq!(wrap_unit_phase(f64::INFINITY), 0.0);
    assert_eq!(wrap_unit_phase(f64::NAN), 0.0);
}

#[test]
fn all_waveforms_stay_bounded_and_continuous() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SoftSquare,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
    ];
    let steps = 2_000usize;
    for wf in waveforms {
        let mut prev = evaluate_lfo_waveform(0.0, wf, 0.5, 0.1, 0.0);
        let (mut min_v, mut max_v, mut max_jump) = (prev, prev, 0.0_f64);
        for i in 1..=steps {
            let v = evaluate_lfo_waveform((i as f64) / (steps as f64), wf, 0.5, 0.1, 0.0);
            assert!(v.is_finite() && (-1.000_001..=1.000_001).contains(&v));
            min_v = min_v.min(v);
            max_v = max_v.max(v);
            max_jump = max_jump.max((v - prev).abs());
            prev = v;
        }
        assert!(min_v <= -0.95 && max_v >= 0.95 && max_jump < 0.08);
    }
}

#[test]
fn symmetry_warps_duty_cycle_and_slope() {
    let high_narrow = (0..1_000)
        .filter(|&i| {
            evaluate_lfo_waveform(
                (i as f64) / 1_000.0,
                LfoWaveform::SoftSquare,
                0.25,
                0.05,
                0.0,
            ) > 0.0
        })
        .count();
    let high_wide = (0..1_000)
        .filter(|&i| {
            evaluate_lfo_waveform(
                (i as f64) / 1_000.0,
                LfoWaveform::SoftSquare,
                0.75,
                0.05,
                0.0,
            ) > 0.0
        })
        .count();
    assert!((201..300).contains(&high_narrow));
    assert!((701..800).contains(&high_wide));
    assert_close_f64(
        evaluate_lfo_waveform(0.1, LfoWaveform::Sine, 0.2, 0.1, 0.0),
        1.0,
        1.0e-6,
    );
    assert_close_f64(
        evaluate_lfo_waveform(0.2, LfoWaveform::Sine, 0.2, 0.1, 0.0),
        0.0,
        1.0e-6,
    );
}

#[test]
fn shape_curve_fattens_and_pinches_while_preserving_endpoints() {
    for curve in [0.8, -0.8] {
        assert_close_f64(apply_lfo_shape_curve(-1.0, curve), -1.0, 1.0e-9);
        assert_close_f64(apply_lfo_shape_curve(0.0, curve), 0.0, 1.0e-9);
        assert_close_f64(apply_lfo_shape_curve(1.0, curve), 1.0, 1.0e-9);
    }
    let linear = apply_lfo_shape_curve(0.5, 0.0);
    assert!(apply_lfo_shape_curve(0.5, 0.8) > linear);
    assert!(apply_lfo_shape_curve(0.5, -0.8) < linear);
}

#[test]
fn equal_power_pan_law_preserves_constant_energy() {
    for i in 0..=200 {
        let pan = -1.0 + 2.0 * (i as f64) / 200.0;
        let (gl, gr) = evaluate_pan_law(pan, PanLaw::ConstantPowerSinCos, false);
        assert_close_f64(gl * gl + gr * gr, 1.0, 1.0e-10);
    }
    let (cl, cr) = evaluate_pan_law(0.0, PanLaw::ConstantPowerSinCos, true);
    assert_close_f64(cl, 1.0, 1.0e-9);
    assert_close_f64(cr, 1.0, 1.0e-9);

    let (m45_l, m45_r) = evaluate_pan_law(0.0, PanLaw::ConstantPowerMinus45Db, false);
    assert_close_f64(m45_l, m45_r, 1.0e-9);
    assert!(m45_l > 0.58 && m45_l < 0.61);

    let (lin_l, lin_r) = evaluate_pan_law(0.0, PanLaw::LinearMinus6Db, false);
    assert_close_f64(lin_l, 0.5, 1.0e-9);
    assert_close_f64(lin_r, 0.5, 1.0e-9);
    let (lin_cl, lin_cr) = evaluate_pan_law(0.0, PanLaw::LinearMinus6Db, true);
    assert_close_f64(lin_cl, 1.0, 1.0e-9);
    assert_close_f64(lin_cr, 1.0, 1.0e-9);
}

#[test]
fn stereo_phase_offset_controls_channel_relationship() {
    let mut cfg = StereoTremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_mode: LfoRateMode::FreeHz(2.0),
        depth: 1.0,
        mode_morph: 0.0,
        stereo_phase_deg: 0.0,
        max_slew_per_ms: 20.0,
        smoothing_ms: 0.5,
        ..StereoTremoloConfig::default()
    };

    let Ok(mut in_phase) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化同相处理器失败");
        return;
    };
    for _ in 0..6_000 {
        let (l, r) = in_phase.process_sample_f64(1.0, 1.0);
        assert_close_f64(l, r, 1.0e-6);
    }

    cfg.stereo_phase_deg = 180.0;
    let Ok(mut anti_phase) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化反相处理器失败");
        return;
    };
    for _ in 0..6_000 {
        let (l, r) = anti_phase.process_sample_f64(1.0, 1.0);
        assert_close_f64(l + r, 1.0, 1.0e-3);
    }

    cfg.stereo_phase_deg = 90.0;
    let Ok(mut quad) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化正交处理器失败");
        return;
    };
    let mut diff_energy = 0.0;
    for _ in 0..6_000 {
        let (l, r) = quad.process_sample_f64(1.0, 1.0);
        diff_energy += (l - r) * (l - r);
    }
    assert!(diff_energy > 100.0);
    let snap = quad.snapshot();
    assert_close_f64(
        wrap_unit_phase(snap.right_phase_unit - snap.left_phase_unit),
        0.25,
        1.0e-6,
    );
}

#[test]
fn autopan_mode_maintains_equal_power_across_cycle() {
    let cfg = StereoTremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_mode: LfoRateMode::FreeHz(2.0),
        depth: 1.0,
        mode_morph: 1.0,
        stereo_phase_deg: 180.0,
        center_unity_compensation: false,
        max_slew_per_ms: 20.0,
        smoothing_ms: 0.5,
        ..StereoTremoloConfig::default()
    };
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化自动声像处理器失败");
        return;
    };
    let (mut min_l, mut max_l, mut min_r, mut max_r) = (10.0_f64, 0.0_f64, 10.0_f64, 0.0_f64);
    for _ in 0..24_000 {
        let (l, r) = dsp.process_sample_f64(1.0, 1.0);
        assert_close_f64(l * l + r * r, 1.0, 1.0e-3);
        min_l = min_l.min(l);
        max_l = max_l.max(l);
        min_r = min_r.min(r);
        max_r = max_r.max(r);
    }
    assert!(min_l < 0.02 && max_l > 0.98 && min_r < 0.02 && max_r > 0.98);
    assert_close_f64(dsp.snapshot().equal_power_sum_sq, 1.0, 1.0e-8);
}

#[test]
fn mode_morph_blends_tremolo_and_autopan_smoothly() {
    let cfg = StereoTremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_mode: LfoRateMode::FreeHz(4.0),
        depth: 0.8,
        mode_morph: 0.0,
        smoothing_ms: 15.0,
        max_slew_per_ms: 1.0,
        ..StereoTremoloConfig::default()
    };
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化模式切换处理器失败");
        return;
    };
    let (mut prev_l, mut prev_r, mut max_step) = (1.0_f64, 1.0_f64, 0.0_f64);
    for i in 0..4_800 {
        if i == 1_200 {
            assert!(dsp.set_mode_morph(1.0).is_ok());
        } else if i == 2_400 {
            assert!(dsp.set_mode_morph(0.5).is_ok());
        }
        let (l, r) = dsp.process_sample_f64(1.0, 1.0);
        if i > 0 {
            max_step = max_step.max((l - prev_l).abs()).max((r - prev_r).abs());
        }
        prev_l = l;
        prev_r = r;
    }
    assert!(max_step <= (1.0 * 1_000.0) / 48_000.0 + 1.0e-4);
}

#[test]
fn slew_limiter_prevents_clicks_on_abrupt_depth_and_soft_square() {
    let cfg = StereoTremoloConfig {
        sample_rate_hz: 48_000.0,
        waveform: LfoWaveform::SoftSquare,
        rate_mode: LfoRateMode::FreeHz(12.0),
        depth: 0.0,
        stereo_phase_deg: 180.0,
        edge_softness: 0.01,
        smoothing_ms: 0.2,
        max_slew_per_ms: 0.5,
        ..StereoTremoloConfig::default()
    };
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化斜率限制处理器失败");
        return;
    };
    let mut left = [1.0_f32; 2_048];
    let mut right = [1.0_f32; 2_048];
    assert!(dsp.set_depth(1.0).is_ok());
    let Ok(summary) = dsp.process_block(&mut left, &mut right) else {
        assert!(false, "块处理失败");
        return;
    };
    let max_allowed = ((0.5 * 1_000.0) / 48_000.0) as f32 + 1.0e-5;
    assert!(summary.max_gain_step_left <= max_allowed);
    assert!(summary.max_gain_step_right <= max_allowed);
    assert_eq!(summary.frames_processed, 2_048);
}

#[test]
fn tempo_sync_computes_accurate_cycles_per_second() {
    let cfg = StereoTremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_mode: LfoRateMode::TempoSync {
            bpm: 120.0,
            division: NoteDivision::Eighth,
        },
        ..StereoTremoloConfig::default()
    };
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(cfg) else {
        assert!(false, "初始化节拍同步处理器失败");
        return;
    };
    assert_close_f64(dsp.snapshot().effective_rate_hz, 4.0, 1.0e-9);
    for _ in 0..12_001 {
        let _ = dsp.process_sample(0.5, 0.5);
    }
    let p = dsp.snapshot().left_phase_unit;
    assert!(p.min(1.0 - p) < 1.0e-6);
}

#[test]
fn block_and_interleaved_processing_match_per_sample() {
    let cfg = StereoTremoloConfig::rhythmic_soft_chop(44_100.0, 128.0);
    let (Ok(mut dsp_s), Ok(mut dsp_b), Ok(mut dsp_i)) = (
        StereoTremoloAutopanDsp::new(cfg),
        StereoTremoloAutopanDsp::new(cfg),
        StereoTremoloAutopanDsp::new(cfg),
    ) else {
        assert!(false, "初始化对比处理器失败");
        return;
    };

    const N: usize = 256;
    let (mut ref_l, mut ref_r) = ([0.0_f32; N], [0.0_f32; N]);
    let (mut blk_l, mut blk_r) = ([0.0_f32; N], [0.0_f32; N]);
    let mut inter = [0.0_f32; N * 2];

    for i in 0..N {
        let sl = sin_approx_f64(0.11 * (i as f64)) as f32;
        let sr = cos_approx_f64(0.07 * (i as f64)) as f32;
        blk_l[i] = sl;
        blk_r[i] = sr;
        inter[i * 2] = sl;
        inter[i * 2 + 1] = sr;
        (ref_l[i], ref_r[i]) = dsp_s.process_sample(sl, sr);
    }

    let Ok(sum_blk) = dsp_b.process_block(&mut blk_l, &mut blk_r) else {
        assert!(false, "块处理返回错误");
        return;
    };
    let Ok(sum_int) = dsp_i.process_interleaved(&mut inter) else {
        assert!(false, "交错处理返回错误");
        return;
    };
    assert_eq!(sum_blk.frames_processed, N);
    assert_eq!(sum_int.frames_processed, N);
    for i in 0..N {
        assert_close_f64(blk_l[i] as f64, ref_l[i] as f64, 1.0e-6);
        assert_close_f64(blk_r[i] as f64, ref_r[i] as f64, 1.0e-6);
        assert_close_f64(inter[i * 2] as f64, ref_l[i] as f64, 1.0e-6);
        assert_close_f64(inter[i * 2 + 1] as f64, ref_r[i] as f64, 1.0e-6);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_corrupting_state() {
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(StereoTremoloConfig::classic_autopan(48_000.0))
    else {
        assert!(false, "初始化处理器失败");
        return;
    };
    assert_eq!(dsp.process_sample(f32::NAN, f32::INFINITY), (0.0, 0.0));
    assert_eq!(dsp.process_sample(f32::NEG_INFINITY, -0.0), (0.0, 0.0));
    let (l3, r3) = dsp.process_sample(0.75, -0.5);
    assert!(l3.is_finite() && r3.is_finite() && l3.abs() > 0.01 && r3.abs() > 0.01);
}

#[test]
fn reset_and_retrigger_restore_deterministic_output() {
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(StereoTremoloConfig::default()) else {
        assert!(false, "初始化默认处理器失败");
        return;
    };
    let mut first_run = [(0.0_f32, 0.0_f32); 64];
    for slot in &mut first_run {
        *slot = dsp.process_sample(0.6, -0.4);
    }
    assert_eq!(dsp.snapshot().processed_frames, 64);
    dsp.reset();
    assert_eq!(dsp.snapshot().processed_frames, 0);
    for expected in &first_run {
        let actual = dsp.process_sample(0.6, -0.4);
        assert_close_f64(actual.0 as f64, expected.0 as f64, 1.0e-7);
        assert_close_f64(actual.1 as f64, expected.1 as f64, 1.0e-7);
    }
    assert!(dsp.reset_phase(90.0).is_ok());
    let _ = dsp.process_sample(0.5, 0.5);
    assert_close_f64(dsp.snapshot().left_phase_unit, 0.25, 1.0e-3);
    assert_eq!(
        dsp.reset_phase(400.0),
        Err(StereoTremoloError::InvalidRetriggerPhaseDeg)
    );
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let base = StereoTremoloConfig::default();
    let bad_configs = [
        (
            StereoTremoloConfig {
                sample_rate_hz: 1_000.0,
                ..base
            },
            StereoTremoloError::InvalidSampleRate,
        ),
        (
            StereoTremoloConfig {
                rate_mode: LfoRateMode::FreeHz(0.0),
                ..base
            },
            StereoTremoloError::InvalidRateHz,
        ),
        (
            StereoTremoloConfig {
                rate_mode: LfoRateMode::TempoSync {
                    bpm: 500.0,
                    division: NoteDivision::Quarter,
                },
                ..base
            },
            StereoTremoloError::InvalidBpm,
        ),
        (
            StereoTremoloConfig { depth: 1.5, ..base },
            StereoTremoloError::InvalidDepth,
        ),
        (
            StereoTremoloConfig {
                mode_morph: -0.1,
                ..base
            },
            StereoTremoloError::InvalidModeMorph,
        ),
        (
            StereoTremoloConfig {
                stereo_phase_deg: 361.0,
                ..base
            },
            StereoTremoloError::InvalidStereoPhaseDeg,
        ),
        (
            StereoTremoloConfig {
                symmetry: 0.01,
                ..base
            },
            StereoTremoloError::InvalidSymmetry,
        ),
        (
            StereoTremoloConfig {
                edge_softness: 0.8,
                ..base
            },
            StereoTremoloError::InvalidEdgeSoftness,
        ),
        (
            StereoTremoloConfig {
                shape_curve: 2.0,
                ..base
            },
            StereoTremoloError::InvalidShapeCurve,
        ),
        (
            StereoTremoloConfig {
                smoothing_ms: 0.0,
                ..base
            },
            StereoTremoloError::InvalidSmoothingMs,
        ),
        (
            StereoTremoloConfig {
                max_slew_per_ms: 0.0,
                ..base
            },
            StereoTremoloError::InvalidSlewRate,
        ),
        (
            StereoTremoloConfig {
                wet_mix: -0.2,
                ..base
            },
            StereoTremoloError::InvalidWetMix,
        ),
        (
            StereoTremoloConfig {
                output_gain_db: 36.0,
                ..base
            },
            StereoTremoloError::InvalidOutputGainDb,
        ),
    ];
    for (cfg, expected) in bad_configs {
        assert_eq!(StereoTremoloAutopanDsp::new(cfg).err(), Some(expected));
        let msg = expected.message();
        assert!(!msg.is_empty() && msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    for err in [
        StereoTremoloError::InvalidRetriggerPhaseDeg,
        StereoTremoloError::MismatchedChannelLengths,
        StereoTremoloError::OddInterleavedLength,
    ] {
        let msg = err.message();
        assert!(!msg.is_empty() && msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn buffer_errors_and_runtime_setters_behave_correctly() {
    let Ok(mut dsp) = StereoTremoloAutopanDsp::new(StereoTremoloConfig::default()) else {
        assert!(false, "初始化默认处理器失败");
        return;
    };
    let (mut l3, mut r4, mut odd) = ([0.1_f32; 3], [0.1_f32; 4], [0.1_f32; 5]);
    assert_eq!(
        dsp.process_block(&mut l3, &mut r4),
        Err(StereoTremoloError::MismatchedChannelLengths)
    );
    assert_eq!(
        dsp.process_interleaved(&mut odd),
        Err(StereoTremoloError::OddInterleavedLength)
    );

    let (mut empty_l, mut empty_r, mut empty_inter): ([f32; 0], [f32; 0], [f32; 0]) = ([], [], []);
    assert!(
        matches!(dsp.process_block(&mut empty_l, &mut empty_r), Ok(s) if s.frames_processed == 0)
    );
    assert!(matches!(dsp.process_interleaved(&mut empty_inter), Ok(s) if s.frames_processed == 0));

    assert!(dsp.set_rate_mode(LfoRateMode::FreeHz(6.5)).is_ok());
    assert!(dsp.set_depth(0.6).is_ok());
    assert!(dsp.set_mode_morph(0.4).is_ok());
    assert!(dsp.set_stereo_phase_deg(120.0).is_ok());
    dsp.set_waveform(LfoWaveform::SawUp);
    assert!(
        dsp.update_config(StereoTremoloConfig::classic_autopan(48_000.0))
            .is_ok()
    );
    assert_eq!(dsp.config().stereo_phase_deg, 180.0);
    assert!(core::mem::size_of::<StereoTremoloAutopanDsp>() < 1_024);
}
