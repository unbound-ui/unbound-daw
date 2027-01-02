use super::{
    Adaa1FoldStage, Adaa1SoftClipStage, AntialiasMode, BuchlaCellVoicing, BuchlaParallelCellBank,
    BuchlaWavefolderConfig, BuchlaWavefolderStereoProcessor, DcBlocker, OnePoleSmoother,
    SoftClipCurve, WavefolderBlockMetrics, WavefolderError, WavefolderPreset, abs_f64,
    copysign_f64, cos_f64, db_to_linear, eval_soft_clip, eval_soft_clip_antiderivative, exp_f64,
    flush_denormal, linear_to_db, ln_cosh_f64, ln_f64, sanitize_sample, sin_f64, sqrt_f64,
    tanh_f64,
};

fn dft_bin_magnitude(samples: &[f64], bin: usize) -> f64 {
    let n = samples.len();
    let (mut re, mut im) = (0.0, 0.0);
    let phase_step = core::f64::consts::TAU * (bin as f64) / (n as f64);
    let mut i = 0;
    while i < n {
        let angle = phase_step * (i as f64);
        re += samples[i] * cos_f64(angle);
        im -= samples[i] * sin_f64(angle);
        i += 1;
    }
    sqrt_f64(re * re + im * im) * (2.0 / (n as f64))
}

fn sine_bin(bin: usize, idx: usize, n: usize, amp: f64) -> f64 {
    amp * sin_f64(core::f64::consts::TAU * (bin as f64) * (idx as f64) / (n as f64))
}

fn contains_chinese_char(text: &str) -> bool {
    for ch in text.chars() {
        if (0x4E00..=0x9FFF).contains(&(ch as u32)) {
            return true;
        }
    }
    false
}

fn build_proc(cfg: BuchlaWavefolderConfig) -> BuchlaWavefolderStereoProcessor {
    match BuchlaWavefolderStereoProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false, "测试配置构造处理器失败");
            loop {}
        }
    }
}

fn assert_invalid(cfg: BuchlaWavefolderConfig, target_err: WavefolderError) {
    assert_eq!(
        BuchlaWavefolderStereoProcessor::new(cfg).err(),
        Some(target_err)
    );
    assert!(
        contains_chinese_char(target_err.message()),
        "错误信息必须为简体中文"
    );
}

#[test]
fn pure_core_math_identities_and_precision() {
    assert!(abs_f64(sqrt_f64(2.0) * sqrt_f64(2.0) - 2.0) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-15 && abs_f64(sqrt_f64(-4.0)) < 1.0e-15);
    for x in [-8.0, -2.5, -0.3, 0.0, 0.4, 2.7, 9.0] {
        assert!(
            abs_f64(ln_f64(exp_f64(x)) - x) < 1.0e-11,
            "指数对数往返精度不足"
        );
    }
    for a in [-3.0, -1.2, 0.0, 0.7, 2.4, 6.1, 15.3] {
        let (s, c) = (sin_f64(a), cos_f64(a));
        assert!(abs_f64(s * s + c * c - 1.0) < 1.0e-12, "三角恒等式偏差过大");
    }
    let h = 1.0e-6;
    for x in [-4.5, -1.1, 0.0, 0.8, 3.7] {
        let num = (ln_cosh_f64(x + h) - ln_cosh_f64(x - h)) / (2.0 * h);
        assert!(abs_f64(num - tanh_f64(x)) < 1.0e-7, "双曲正切反导数不一致");
    }
    assert!(abs_f64(linear_to_db(db_to_linear(-6.0)) + 6.0) < 1.0e-9);
    assert!(abs_f64(copysign_f64(3.5, -1.0) + 3.5) < 1.0e-15);
    assert_eq!(flush_denormal(1.0e-30), 0.0);
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
}

#[test]
fn config_validation_rejects_invalid_values_with_chinese_errors() {
    let b = BuchlaWavefolderConfig::default();
    assert!(b.validate().is_ok());
    assert_invalid(
        BuchlaWavefolderConfig {
            sample_rate_hz: 1_000.0,
            ..b
        },
        WavefolderError::InvalidSampleRate,
    );
    assert_invalid(
        BuchlaWavefolderConfig { drive: 0.0, ..b },
        WavefolderError::InvalidDrive,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            symmetry_bias: 1.5,
            ..b
        },
        WavefolderError::InvalidSymmetryBias,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            fold_depth: -0.1,
            ..b
        },
        WavefolderError::InvalidFoldDepth,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            cell_spread: 0.1,
            ..b
        },
        WavefolderError::InvalidCellSpread,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            soft_clip_drive: 50.0,
            ..b
        },
        WavefolderError::InvalidSoftClipDrive,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            output_gain: -0.5,
            ..b
        },
        WavefolderError::InvalidOutputGain,
    );
    assert_invalid(
        BuchlaWavefolderConfig { dry_wet: 1.2, ..b },
        WavefolderError::InvalidDryWet,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            dc_blocker_hz: 0.5,
            ..b
        },
        WavefolderError::InvalidDcBlockerCutoff,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            smoothing_ms: 0.01,
            ..b
        },
        WavefolderError::InvalidSmoothingMs,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            adaa_epsilon: 0.5,
            ..b
        },
        WavefolderError::InvalidAdaaEpsilon,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            fold_stages: 4,
            ..b
        },
        WavefolderError::InvalidFoldStages,
    );
    assert_invalid(
        BuchlaWavefolderConfig {
            stereo_symmetry_spread: 0.9,
            ..b
        },
        WavefolderError::InvalidStereoSpread,
    );
}

#[test]
fn buchla_parallel_cell_bank_antiderivative_matches_numerical_derivative() {
    let h = 1.0e-6;
    for voicing in [
        BuchlaCellVoicing::Classic259,
        BuchlaCellVoicing::AggressiveWestCoast,
        BuchlaCellVoicing::WarmHarmonic,
    ] {
        let bank = BuchlaParallelCellBank::from_voicing(voicing);
        let mut step = -24;
        while step <= 24 {
            let x = (step as f64) * 0.13 + 0.025;
            let num = (bank.eval_bank_antiderivative(x + h, 1.0, 1.0)
                - bank.eval_bank_antiderivative(x - h, 1.0, 1.0))
                / (2.0 * h);
            assert!(
                abs_f64(num - bank.eval_bank(x, 1.0, 1.0)) < 1.0e-5,
                "折叠反导数求导不符"
            );
            step += 1;
        }
    }
}

#[test]
fn soft_clip_curves_antiderivatives_match_derivatives_and_bound_output() {
    let h = 1.0e-6;
    for curve in [
        SoftClipCurve::Algebraic,
        SoftClipCurve::CubicSoft,
        SoftClipCurve::HyperbolicTanh,
    ] {
        let mut step = -30;
        while step <= 30 {
            let x = (step as f64) * 0.15 + 0.017;
            let y = eval_soft_clip(x, curve);
            assert!(abs_f64(y) <= 1.0 + 1.0e-12, "软削波输出超出单位范围");
            let num = (eval_soft_clip_antiderivative(x + h, curve)
                - eval_soft_clip_antiderivative(x - h, curve))
                / (2.0 * h);
            assert!(abs_f64(num - y) < 1.0e-5, "软削波反导数求导不符");
            step += 1;
        }
    }
}

#[test]
fn symmetric_zero_bias_produces_odd_harmonics_only() {
    let mut proc = build_proc(BuchlaWavefolderConfig {
        drive: 5.5,
        symmetry_bias: 0.0,
        soft_clip_drive: 1.4,
        dc_blocker_enabled: false,
        ..BuchlaWavefolderConfig::default()
    });
    const N: usize = 512;
    const BASE_BIN: usize = 8;
    for i in 0..N {
        let s = sine_bin(BASE_BIN, i, N, 0.85);
        let _ = proc.process_sample_stereo(s, s);
    }
    let mut out = [0.0f64; N];
    for j in 0..N {
        let s = sine_bin(BASE_BIN, j, N, 0.85);
        out[j] = proc.process_sample_stereo(s, s).0;
    }
    let h1 = dft_bin_magnitude(&out, BASE_BIN);
    let h2 = dft_bin_magnitude(&out, BASE_BIN * 2);
    let h3 = dft_bin_magnitude(&out, BASE_BIN * 3);
    let h4 = dft_bin_magnitude(&out, BASE_BIN * 4);
    let h5 = dft_bin_magnitude(&out, BASE_BIN * 5);
    assert!(h1 > 0.05 && (h3 > 0.02 || h5 > 0.02), "奇次谐波生成不足");
    assert!(h2 < 1.0e-6 && h4 < 1.0e-6, "零偏置时偶次谐波应接近零");
}

#[test]
fn asymmetric_bias_generates_strong_even_harmonics() {
    let mut proc = build_proc(BuchlaWavefolderConfig {
        drive: 5.5,
        symmetry_bias: 0.45,
        soft_clip_drive: 1.4,
        dc_blocker_enabled: true,
        ..BuchlaWavefolderConfig::default()
    });
    const N: usize = 512;
    const BASE_BIN: usize = 8;
    for i in 0..(N * 4) {
        let s = sine_bin(BASE_BIN, i, N, 0.85);
        let _ = proc.process_sample_stereo(s, s);
    }
    let mut out = [0.0f64; N];
    for j in 0..N {
        let s = sine_bin(BASE_BIN, j, N, 0.85);
        out[j] = proc.process_sample_stereo(s, s).0;
    }
    let h2 = dft_bin_magnitude(&out, BASE_BIN * 2);
    let h4 = dft_bin_magnitude(&out, BASE_BIN * 4);
    assert!(h2 > 0.03 || h4 > 0.02, "不对称偏置应显著产生偶次谐波");
}

#[test]
fn first_order_adaa_suppresses_aliasing_energy_compared_to_naive() {
    let base = BuchlaWavefolderConfig {
        drive: 9.0,
        symmetry_bias: 0.15,
        fold_depth: 1.15,
        soft_clip_drive: 1.6,
        dc_blocker_enabled: false,
        ..BuchlaWavefolderConfig::default()
    };
    let mut proc_naive = build_proc(BuchlaWavefolderConfig {
        antialias_mode: AntialiasMode::Off,
        ..base
    });
    let mut proc_adaa = build_proc(BuchlaWavefolderConfig {
        antialias_mode: AntialiasMode::FirstOrderAdaa,
        ..base
    });
    const N: usize = 512;
    const BASE_BIN: usize = 39;
    for w in 0..64 {
        let s = sine_bin(BASE_BIN, w, N, 0.9);
        let _ = proc_naive.process_sample_stereo(s, s);
        let _ = proc_adaa.process_sample_stereo(s, s);
    }
    let (mut out_naive, mut out_adaa) = ([0.0f64; N], [0.0f64; N]);
    for i in 0..N {
        let s = sine_bin(BASE_BIN, i + 64, N, 0.9);
        out_naive[i] = proc_naive.process_sample_stereo(s, s).0;
        out_adaa[i] = proc_adaa.process_sample_stereo(s, s).0;
    }
    let (mut alias_naive, mut alias_adaa) = (0.0, 0.0);
    for bin in 1..(N / 2) {
        if bin % BASE_BIN != 0 {
            let mn = dft_bin_magnitude(&out_naive, bin);
            let ma = dft_bin_magnitude(&out_adaa, bin);
            alias_naive += mn * mn;
            alias_adaa += ma * ma;
        }
    }
    assert!(
        alias_adaa < alias_naive * 0.75,
        "一阶抗混叠应显著降低混叠能量"
    );
}

#[test]
fn adaa_ill_conditioning_guard_handles_constant_and_tiny_deltas() {
    let mut fold_stage = Adaa1FoldStage::default();
    let mut clip_stage = Adaa1SoftClipStage::default();
    let bank = BuchlaParallelCellBank::from_voicing(BuchlaCellVoicing::Classic259);
    for x in [
        0.5,
        0.5,
        0.5 + 1.0e-12,
        0.5 - 1.0e-11,
        0.5,
        0.0,
        0.0,
        1.0e-15,
    ] {
        let yf =
            fold_stage.process_sample(x, &bank, 1.0, 1.0, AntialiasMode::FirstOrderAdaa, 1.0e-5);
        let yc = clip_stage.process_sample(
            yf,
            1.5,
            SoftClipCurve::Algebraic,
            AntialiasMode::FirstOrderAdaa,
            1.0e-5,
        );
        assert!(yf.is_finite() && yc.is_finite(), "极小差分下输出必须有限");
    }
    assert!(fold_stage.fallback_count() >= 4 && clip_stage.fallback_count() >= 4);
}

#[test]
fn dc_blocker_removes_steady_state_asymmetric_offset() {
    let mut blocker = DcBlocker::new(48_000.0, 20.0);
    assert!(blocker.pole() > 0.99 && blocker.pole() < 1.0);
    let mut last = 0.0;
    for _ in 0..8_000 {
        last = blocker.process_sample(0.65);
    }
    assert!(abs_f64(last) < 1.0e-3, "隔直滤波器未能有效消除直流分量");

    let mut proc = build_proc(BuchlaWavefolderConfig {
        drive: 5.0,
        symmetry_bias: 0.75,
        dc_blocker_hz: 20.0,
        ..BuchlaWavefolderConfig::default()
    });
    for j in 0..12_000 {
        let s = 0.5 * sin_f64(core::f64::consts::TAU * 220.0 * (j as f64) / 48_000.0);
        let _ = proc.process_sample_stereo(s, s);
    }
    let (dc_l, dc_r) = proc.dc_estimates();
    assert!(
        abs_f64(dc_l) < 0.02 && abs_f64(dc_r) < 0.02,
        "输出直流偏置过高"
    );
}

#[test]
fn parameter_smoothing_ramps_without_abrupt_jump() {
    let mut smoother = OnePoleSmoother::new(1.0, 48_000.0, 15.0);
    assert!(smoother.is_settled());
    smoother.set_target(10.0);
    assert!(!smoother.is_settled() && smoother.target() == 10.0);
    let mut prev = smoother.next_sample();
    assert!(prev > 1.0 && prev < 1.2, "首采样平滑步进过大");
    for _ in 0..2_000 {
        let cur = smoother.next_sample();
        assert!(cur >= prev, "阶跃平滑应单调递增");
        prev = cur;
    }
    assert!(smoother.current() > 9.0, "平滑器未能收敛至目标值");

    let mut proc = build_proc(BuchlaWavefolderConfig {
        drive: 1.0,
        smoothing_ms: 20.0,
        ..BuchlaWavefolderConfig::default()
    });
    assert!(proc.smoothers_settled());
    assert!(proc.set_drive(14.0).is_ok());
    assert!(proc.set_symmetry_bias(0.25).is_ok());
    assert!(proc.set_dry_wet(0.8).is_ok());
    assert!(!proc.smoothers_settled());

    let (mut prev_out, mut max_step) = (0.0, 0.0f64);
    for idx in 0..128 {
        let (l, _) = proc.process_sample_stereo(0.2, 0.2);
        if idx > 1 {
            max_step = max_step.max(abs_f64(l - prev_out));
        }
        prev_out = l;
    }
    assert!(max_step < 0.08, "参数突变时产生过大音频跳变");
}

#[test]
fn stereo_block_interleaved_and_f32_processing_consistency() {
    let cfg = BuchlaWavefolderConfig {
        drive: 4.5,
        symmetry_bias: 0.1,
        stereo_symmetry_spread: 0.15,
        fold_stages: 2,
        ..BuchlaWavefolderConfig::default()
    };
    let (mut p_planar, mut p_inter, mut p_f32) =
        (build_proc(cfg), build_proc(cfg), build_proc(cfg));
    const FRAMES: usize = 128;
    let (mut left, mut right) = ([0.0f64; FRAMES], [0.0f64; FRAMES]);
    let mut interleaved = [0.0f64; FRAMES * 2];
    let (mut left_f32, mut right_f32) = ([0.0f32; FRAMES], [0.0f32; FRAMES]);
    for i in 0..FRAMES {
        let s = 0.6 * sin_f64(core::f64::consts::TAU * 440.0 * (i as f64) / 48_000.0);
        left[i] = s;
        right[i] = s;
        interleaved[i * 2] = s;
        interleaved[i * 2 + 1] = s;
        left_f32[i] = s as f32;
        right_f32[i] = s as f32;
    }
    let mp = match p_planar.process_block_stereo(&mut left, &mut right) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "平面立体声处理失败");
            return;
        }
    };
    let mi = match p_inter.process_interleaved_stereo(&mut interleaved) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "交错立体声处理失败");
            return;
        }
    };
    let mf = match p_f32.process_block_f32_stereo(&mut left_f32, &mut right_f32) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "单精度立体声处理失败");
            return;
        }
    };
    assert_eq!(mp.frames_processed, FRAMES);
    assert_eq!(mi.frames_processed, FRAMES);
    assert_eq!(mf.frames_processed, FRAMES);
    assert!(mp.fold_cell_activations > 0 && mp.rms_output_left > 0.0 && mp.rms_output_right > 0.0);
    let mut stereo_diff = 0.0;
    for k in 0..FRAMES {
        assert!(abs_f64(left[k] - interleaved[k * 2]) < 1.0e-12);
        assert!(abs_f64(right[k] - interleaved[k * 2 + 1]) < 1.0e-12);
        assert!(abs_f64(left[k] - (left_f32[k] as f64)) < 1.0e-4);
        stereo_diff += abs_f64(left[k] - right[k]);
    }
    assert!(stereo_diff > 0.5, "立体声不对称展宽应产生左右声道差异");
}

#[test]
fn bypass_reset_and_buffer_error_handling() {
    let cfg = BuchlaWavefolderConfig::default();
    let mut proc = build_proc(cfg);
    assert_eq!(proc.config(), cfg);
    assert_eq!(proc.cell_bank().cells.len(), 5);
    assert!(!proc.is_bypassed());
    proc.set_bypass(true);
    let (bl, br) = proc.process_sample_stereo(0.42, -0.37);
    assert!(proc.is_bypassed() && abs_f64(bl - 0.42) < 1.0e-12 && abs_f64(br + 0.37) < 1.0e-12);

    proc.set_bypass(false);
    proc.reset();
    let run1 = proc.process_sample_stereo(0.5, -0.5);
    proc.reset();
    assert_eq!(run1, proc.process_sample_stereo(0.5, -0.5));

    let (mut empty_l, mut empty_r): ([f64; 0], [f64; 0]) = ([], []);
    let (mut one, mut two, mut three) = ([0.1f64; 1], [0.1f64; 2], [0.1f64; 3]);
    assert_eq!(
        proc.process_block_stereo(&mut empty_l, &mut empty_r),
        Err(WavefolderError::EmptyAudioBuffer)
    );
    assert_eq!(
        proc.process_block_stereo(&mut one, &mut two),
        Err(WavefolderError::MismatchedStereoBuffers)
    );
    assert_eq!(
        proc.process_interleaved_stereo(&mut three),
        Err(WavefolderError::OddInterleavedLength)
    );

    let mut bad_l = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e-30];
    let mut bad_r = [f64::NEG_INFINITY, f64::NAN, 0.25, -1.0e-30];
    let metrics = match proc.process_block_stereo(&mut bad_l, &mut bad_r) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "异常浮点净化失败");
            return;
        }
    };
    assert_eq!(metrics.frames_processed, 4);
    for idx in 0..4 {
        assert!(bad_l[idx].is_finite() && bad_r[idx].is_finite());
    }
    assert_eq!(WavefolderBlockMetrics::default().frames_processed, 0);
}

#[test]
fn presets_and_runtime_config_updates_work_cleanly() {
    for preset in [
        WavefolderPreset::SubtleWarmth,
        WavefolderPreset::Buchla259Classic,
        WavefolderPreset::WestCoastLead,
        WavefolderPreset::AsymmetricGrowl,
        WavefolderPreset::ExtremeFold,
    ] {
        let mut proc = match BuchlaWavefolderStereoProcessor::from_preset(preset, 48_000.0) {
            Ok(p) => p,
            Err(_) => {
                assert!(false, "预设初始化失败");
                return;
            }
        };
        let (mut l, mut r) = ([0.0f64; 64], [0.0f64; 64]);
        for i in 0..64 {
            let s = 0.7 * sin_f64(core::f64::consts::TAU * 330.0 * (i as f64) / 48_000.0);
            l[i] = s;
            r[i] = -s;
        }
        let m = match proc.process_block_stereo(&mut l, &mut r) {
            Ok(m) => m,
            Err(_) => {
                assert!(false, "预设块处理失败");
                return;
            }
        };
        assert!(m.peak_output.is_finite() && m.peak_output <= 4.0);
        assert!(proc.set_config(preset.to_config(96_000.0)).is_ok());
    }
}
