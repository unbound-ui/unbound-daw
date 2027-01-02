use super::{
    OptoCompressorConfig, OptoCompressorError, SoftKneeFeedforwardRmsOptoCompressor,
    StereoLinkMode, compute_soft_knee_gr_db, cos_f64, db_to_linear, exp_f64, linear_to_db, ln_f64,
    sanitize_sample, sin_f64, sqrt_f64,
};
use core::f64::consts::PI;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn make_compressor(
    config: OptoCompressorConfig,
) -> Result<SoftKneeFeedforwardRmsOptoCompressor, OptoCompressorError> {
    SoftKneeFeedforwardRmsOptoCompressor::new(config)
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!(approx_eq(sqrt_f64(4.0), 2.0, 1.0e-11));
    assert!(approx_eq(sqrt_f64(2.0), 1.4142135623730951, 1.0e-11));
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-11));
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-11));
    assert!(approx_eq(ln_f64(exp_f64(3.25)), 3.25, 1.0e-10));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-11));
    assert!(approx_eq(db_to_linear(-6.0205999), 0.5, 1.0e-5));
    assert!(approx_eq(linear_to_db(db_to_linear(-18.0)), -18.0, 1.0e-8));
    assert!(approx_eq(sin_f64(0.0), 0.0, 1.0e-11));
    assert!(approx_eq(sin_f64(PI * 0.5), 1.0, 1.0e-10));
    assert!(approx_eq(cos_f64(0.0), 1.0, 1.0e-10));
    assert!(approx_eq(cos_f64(PI), -1.0, 1.0e-10));
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = SoftKneeFeedforwardRmsOptoCompressor::new(cfg);
    assert!(matches!(
        err,
        Err(OptoCompressorError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(format!("{e}").contains("采样率"));
    }

    let mut cfg = OptoCompressorConfig::default();
    cfg.ratio = 25.0;
    let err = SoftKneeFeedforwardRmsOptoCompressor::new(cfg);
    assert!(matches!(err, Err(OptoCompressorError::InvalidRatio { .. })));
    if let Err(e) = err {
        assert!(format!("{e}").contains("压缩比"));
    }

    let mut cfg = OptoCompressorConfig::default();
    cfg.fast_release_ms = 300.0;
    cfg.slow_release_ms = 100.0;
    let err = SoftKneeFeedforwardRmsOptoCompressor::new(cfg);
    assert!(matches!(
        err,
        Err(OptoCompressorError::InvalidReleaseOrder { .. })
    ));
    if let Err(e) = err {
        assert!(format!("{e}").contains("慢释放时间"));
    }

    let mut cfg = OptoCompressorConfig::default();
    cfg.sidechain_hpf_hz = 10.0;
    let err = SoftKneeFeedforwardRmsOptoCompressor::new(cfg);
    assert!(matches!(
        err,
        Err(OptoCompressorError::InvalidSidechainHpfHz { .. })
    ));
    if let Err(e) = err {
        assert!(format!("{e}").contains("侧链高通"));
    }
}

#[test]
fn soft_knee_quadratic_curve_is_continuous() {
    let thr = -18.0;
    let ratio = 4.0;
    let knee = 8.0;
    let lower = thr - knee * 0.5;
    let upper = thr + knee * 0.5;

    assert!(approx_eq(
        compute_soft_knee_gr_db(lower - 0.5, thr, ratio, knee),
        0.0,
        1.0e-12
    ));
    assert!(approx_eq(
        compute_soft_knee_gr_db(lower, thr, ratio, knee),
        0.0,
        1.0e-12
    ));

    let mid = compute_soft_knee_gr_db(thr, thr, ratio, knee);
    let expected_mid = knee * (1.0 - 1.0 / ratio) / 8.0;
    assert!(approx_eq(mid, expected_mid, 1.0e-10));

    let just_below = compute_soft_knee_gr_db(upper - 1.0e-5, thr, ratio, knee);
    let just_above = compute_soft_knee_gr_db(upper + 1.0e-5, thr, ratio, knee);
    assert!(approx_eq(just_below, just_above, 1.0e-4));

    let high = compute_soft_knee_gr_db(thr + 12.0, thr, ratio, knee);
    assert!(approx_eq(high, 12.0 * (1.0 - 1.0 / ratio), 1.0e-10));
}

#[test]
fn hard_knee_matches_exact_ratio() {
    let thr = -20.0;
    let ratio = 5.0;
    assert!(approx_eq(
        compute_soft_knee_gr_db(-25.0, thr, ratio, 0.0),
        0.0,
        1.0e-12
    ));
    assert!(approx_eq(
        compute_soft_knee_gr_db(-10.0, thr, ratio, 0.0),
        8.0,
        1.0e-10
    ));
}

#[test]
fn sidechain_hpf_reduces_low_frequency_compression() {
    let sr = 48_000.0;
    let mut cfg_on = OptoCompressorConfig::default();
    cfg_on.sample_rate_hz = sr;
    cfg_on.sidechain_hpf_enabled = true;
    cfg_on.sidechain_hpf_hz = 250.0;
    cfg_on.threshold_db = -24.0;
    cfg_on.ratio = 4.0;

    let mut cfg_off = cfg_on;
    cfg_off.sidechain_hpf_enabled = false;

    let (Ok(mut comp_on), Ok(mut comp_off)) = (make_compressor(cfg_on), make_compressor(cfg_off))
    else {
        assert!(false, "初始化压缩器失败");
        return;
    };

    for i in 0..8_000 {
        let t = (i as f64) / (sr as f64);
        let sample = (0.5 * sin_f64(2.0 * PI * 50.0 * t)) as f32;
        let _ = comp_on.process_sample(sample);
        let _ = comp_off.process_sample(sample);
    }

    assert!(
        comp_on.telemetry().gain_reduction_db_left + 1.0
            < comp_off.telemetry().gain_reduction_db_left
    );
}

#[test]
fn dual_stage_opto_release_shows_memory_tail() {
    let sr = 48_000.0;
    let mut cfg = OptoCompressorConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.sidechain_hpf_enabled = false;
    cfg.threshold_db = -24.0;
    cfg.ratio = 4.0;
    cfg.rms_window_ms = 5.0;
    cfg.attack_ms = 2.0;
    cfg.fast_release_ms = 20.0;
    cfg.slow_release_ms = 1_200.0;
    cfg.memory_blend = 0.7;
    cfg.memory_charge_ms = 80.0;
    cfg.memory_decay_ms = 2_000.0;

    let Ok(mut comp_short) = make_compressor(cfg) else {
        assert!(false, "初始化短激发压缩器失败");
        return;
    };
    let Ok(mut comp_long) = make_compressor(cfg) else {
        assert!(false, "初始化长激发压缩器失败");
        return;
    };

    for _ in 0..1_000 {
        let _ = comp_short.process_sample(0.6);
    }
    for _ in 0..15_000 {
        let _ = comp_long.process_sample(0.6);
    }
    let mem_short = comp_short.telemetry().memory_charge_left;
    let mem_long = comp_long.telemetry().memory_charge_left;
    assert!(mem_long > mem_short);

    for _ in 0..4_800 {
        let _ = comp_short.process_sample(0.0);
        let _ = comp_long.process_sample(0.0);
    }
    let gr_short_after = comp_short.telemetry().gain_reduction_db_left;
    let gr_long_after = comp_long.telemetry().gain_reduction_db_left;
    assert!(gr_long_after > gr_short_after);
}

#[test]
fn stereo_link_modes_behave_as_expected() {
    let sr = 48_000.0;
    let mut cfg_dual = OptoCompressorConfig::default();
    cfg_dual.sample_rate_hz = sr;
    cfg_dual.sidechain_hpf_enabled = false;
    cfg_dual.stereo_link_mode = StereoLinkMode::DualMono;

    let mut cfg_max = cfg_dual;
    cfg_max.stereo_link_mode = StereoLinkMode::Max;

    let mut cfg_avg = cfg_dual;
    cfg_avg.stereo_link_mode = StereoLinkMode::Average;

    let (Ok(mut c_dual), Ok(mut c_max), Ok(mut c_avg)) = (
        make_compressor(cfg_dual),
        make_compressor(cfg_max),
        make_compressor(cfg_avg),
    ) else {
        assert!(false, "初始化立体声压缩器失败");
        return;
    };

    for _ in 0..6_000 {
        let _ = c_dual.process_stereo(0.8, 0.0);
        let _ = c_max.process_stereo(0.8, 0.0);
        let _ = c_avg.process_stereo(0.8, 0.0);
    }

    let t_dual = c_dual.telemetry();
    let t_max = c_max.telemetry();
    let t_avg = c_avg.telemetry();

    assert!(t_dual.gain_reduction_db_left > 1.0);
    assert!(approx_eq(
        t_dual.gain_reduction_db_right as f64,
        0.0,
        1.0e-5
    ));
    assert!(approx_eq(
        t_max.gain_reduction_db_left as f64,
        t_max.gain_reduction_db_right as f64,
        1.0e-5
    ));
    assert!(t_max.gain_reduction_db_left > t_avg.gain_reduction_db_left);
}

#[test]
fn bypass_and_block_length_validation_work() {
    let mut cfg = OptoCompressorConfig::default();
    cfg.bypass = true;
    let Ok(mut comp) = make_compressor(cfg) else {
        assert!(false, "初始化旁路压缩器失败");
        return;
    };
    assert!(approx_eq(comp.process_sample(0.42) as f64, 0.42, 1.0e-6));
    let (l, r) = comp.process_stereo(-0.3, 0.7);
    assert!(approx_eq(l as f64, -0.3, 1.0e-6));
    assert!(approx_eq(r as f64, 0.7, 1.0e-6));

    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 3];
    let err = comp.process_block_stereo(&mut left, &mut right);
    assert!(matches!(
        err,
        Err(OptoCompressorError::InvalidBlockLength { left: 4, right: 3 })
    ));
    if let Err(e) = err {
        assert!(format!("{e}").contains("长度不一致"));
    }
}

#[test]
fn non_finite_inputs_are_sanitized_and_reset_is_deterministic() {
    assert!(approx_eq(sanitize_sample(f32::NAN) as f64, 0.0, 1.0e-12));
    assert!(approx_eq(
        sanitize_sample(f32::INFINITY) as f64,
        0.0,
        1.0e-12
    ));
    assert!(approx_eq(
        sanitize_sample(f32::NEG_INFINITY) as f64,
        0.0,
        1.0e-12
    ));

    let Ok(mut comp) = make_compressor(OptoCompressorConfig::vocal_smooth(48_000.0)) else {
        assert!(false, "初始化人声预设压缩器失败");
        return;
    };
    let out1 = comp.process_sample(0.5);
    let _ = comp.process_sample(f32::NAN);
    let _ = comp.process_sample(f32::INFINITY);
    assert!(comp.telemetry().gain_reduction_db_left.is_finite());

    comp.reset();
    let out2 = comp.process_sample(0.5);
    assert!(approx_eq(out1 as f64, out2 as f64, 1.0e-6));
}
