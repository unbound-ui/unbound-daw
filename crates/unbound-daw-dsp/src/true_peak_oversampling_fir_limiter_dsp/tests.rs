use super::{
    ChannelMode, LimiterConfig, LimiterError, PolyphaseFirTruePeakEstimator,
    TruePeakOversamplingFirLimiter, db_to_linear_f64, exp_f64, linear_to_db_f64, ln_f64,
};

#[test]
fn pure_core_math_matches_reference_precision() {
    let exp_inputs = [-12.0_f64, -3.5, -0.5, 0.0, 0.25, 1.0, 4.75, 10.0];
    for &x in &exp_inputs {
        let approx = exp_f64(x);
        let exact = x.exp();
        let rel_err = (approx - exact).abs() / exact.max(1.0e-12);
        assert!(
            rel_err < 1.0e-11,
            "指数计算相对误差超限: x={x}, err={rel_err}"
        );
    }

    let ln_inputs = [1.0e-6_f64, 0.01, 0.5, 1.0, 2.0, 10.0, 48_000.0];
    for &x in &ln_inputs {
        let approx = ln_f64(x);
        let exact = x.ln();
        let abs_err = (approx - exact).abs();
        assert!(abs_err < 1.0e-11, "对数计算误差超限: x={x}, err={abs_err}");
    }

    let db_val = -6.0_f64;
    let lin = db_to_linear_f64(db_val);
    let roundtrip = linear_to_db_f64(lin);
    assert!((roundtrip - db_val).abs() < 1.0e-9);
}

#[test]
fn polyphase_fir_preserves_unity_dc_and_detects_intersample_peaks() {
    let mut dc_est = PolyphaseFirTruePeakEstimator::new();
    let mut last_phases = [0.0; 4];
    for _ in 0..32 {
        last_phases = dc_est.process_sample(1.0);
    }
    for &val in &last_phases {
        assert!((val - 1.0).abs() < 1.0e-9, "直流增益偏离单位值: {val}");
    }

    let mut sine_est = PolyphaseFirTruePeakEstimator::new();
    let mut max_sample_peak = 0.0_f64;
    let mut max_true_peak = 0.0_f64;
    for n in 0..64 {
        let angle = 0.5 * core::f64::consts::PI * (n as f64) + 0.25 * core::f64::consts::PI;
        let sample = angle.cos();
        max_sample_peak = max_sample_peak.max(sample.abs());
        let tp = sine_est.estimate_true_peak(sample);
        if n >= 16 {
            max_true_peak = max_true_peak.max(tp);
        }
    }
    assert!(max_sample_peak < 0.72);
    assert!(
        max_true_peak > 0.96,
        "四倍过采样未检出 fs/4 样本间真峰值: {max_true_peak}"
    );

    let mut sq_est = PolyphaseFirTruePeakEstimator::new();
    let mut max_sq_tp = 0.0_f64;
    for n in 0..64 {
        let sample = if (n % 4) < 2 { 1.0 } else { -1.0 };
        let tp = sq_est.estimate_true_peak(sample);
        if n >= 16 {
            max_sq_tp = max_sq_tp.max(tp);
        }
    }
    assert!(
        max_sq_tp > 1.35,
        "交替满度序列样本间过冲检出偏低: {max_sq_tp}"
    );
}

#[test]
fn config_validation_returns_simplified_chinese_errors() {
    let mut cfg = LimiterConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidSampleRate));
    assert!(
        LimiterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut cfg = LimiterConfig::default();
    cfg.ceiling_dbtp = 0.5;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidCeilingDb));
    assert!(
        LimiterError::InvalidCeilingDb
            .message_zh()
            .contains("天花板")
    );

    let mut cfg = LimiterConfig::default();
    cfg.input_gain_db = 30.0;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidInputGainDb));

    let mut cfg = LimiterConfig::default();
    cfg.lookahead_ms = 50.0;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidLookaheadMs));

    let mut cfg = LimiterConfig::default();
    cfg.fast_release_ms = 300.0;
    cfg.slow_release_ms = 100.0;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidReleaseMs));

    let mut cfg = LimiterConfig::default();
    cfg.adaptive_release_blend = 1.5;
    assert_eq!(cfg.validate(), Err(LimiterError::InvalidAdaptiveBlend));
}

#[test]
fn lookahead_delay_line_and_group_delay_report_are_exact() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: 0.0,
        input_gain_db: 0.0,
        lookahead_ms: 2.0,
        fast_release_ms: 20.0,
        slow_release_ms: 200.0,
        adaptive_release_blend: 0.5,
        channel_mode: ChannelMode::Mono,
        strict_output_true_peak_clamp: true,
    };
    let Ok(mut limiter) = TruePeakOversamplingFirLimiter::new(cfg) else {
        assert!(false, "初始化有效限制器配置失败");
        return;
    };

    let report = limiter.group_delay_report();
    assert_eq!(report.audio_path_lookahead_samples, 96);
    assert!((report.fir_oversampling_group_delay_samples - 5.875).abs() < 1.0e-12);
    assert!((report.total_compensated_delay_samples - 101.875).abs() < 1.0e-12);
    assert!((report.audio_path_latency_ms - 2.0).abs() < 1.0e-9);

    let mut impulse_pos = None;
    for idx in 0..160 {
        let input = if idx == 0 { 0.5 } else { 0.0 };
        let Ok(out) = limiter.process_mono_sample(input) else {
            assert!(false, "单声道脉冲处理失败");
            return;
        };
        if out > 0.45 && impulse_pos.is_none() {
            impulse_pos = Some(idx);
        }
    }
    assert_eq!(impulse_pos, Some(96));
}

#[test]
fn brickwall_ceiling_clamps_overdriven_and_intersample_overshoots() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -1.0,
        input_gain_db: 12.0,
        lookahead_ms: 5.0,
        fast_release_ms: 25.0,
        slow_release_ms: 250.0,
        adaptive_release_blend: 0.65,
        channel_mode: ChannelMode::Stereo,
        strict_output_true_peak_clamp: true,
    };
    let Ok(mut limiter) = TruePeakOversamplingFirLimiter::new(cfg) else {
        assert!(false, "初始化砖墙限制器失败");
        return;
    };
    let ceiling_lin = db_to_linear_f64(-1.0);

    let mut max_out_sample = 0.0_f64;
    let mut external_tp_l = PolyphaseFirTruePeakEstimator::new();
    let mut external_tp_r = PolyphaseFirTruePeakEstimator::new();
    let mut max_ext_tp = 0.0_f64;

    for n in 0..2048 {
        let in_l = if (n % 4) < 2 { 0.95 } else { -0.95 };
        let in_r = (0.5 * core::f64::consts::PI * (n as f64) + 0.25 * core::f64::consts::PI).cos();
        let Ok([out_l, out_r]) = limiter.process_stereo_frame(in_l, in_r) else {
            assert!(false, "立体声帧限幅处理失败");
            return;
        };
        max_out_sample = max_out_sample.max(out_l.abs()).max(out_r.abs());
        let tp_l = external_tp_l.estimate_true_peak(out_l);
        let tp_r = external_tp_r.estimate_true_peak(out_r);
        if n > 300 {
            max_ext_tp = max_ext_tp.max(tp_l).max(tp_r);
        }
    }

    assert!(
        max_out_sample <= ceiling_lin + 1.0e-9,
        "输出样本峰值突破天花板: {max_out_sample} > {ceiling_lin}"
    );
    assert!(
        max_ext_tp <= ceiling_lin * 1.03,
        "输出真峰值超出严格保护阈值: {max_ext_tp} vs {ceiling_lin}"
    );
    let tel = limiter.telemetry();
    assert!(tel.max_gain_reduction_db < -9.0);
    assert_eq!(tel.processed_frames, 2048);
}

#[test]
fn dual_release_recovers_faster_after_transient_than_sustained_load() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -3.0,
        input_gain_db: 0.0,
        lookahead_ms: 2.0,
        fast_release_ms: 15.0,
        slow_release_ms: 350.0,
        adaptive_release_blend: 0.85,
        channel_mode: ChannelMode::Mono,
        strict_output_true_peak_clamp: true,
    };

    let Ok(mut transient_lim) = TruePeakOversamplingFirLimiter::new(cfg) else {
        assert!(false, "瞬态测试限制器初始化失败");
        return;
    };
    let Ok(mut sustained_lim) = TruePeakOversamplingFirLimiter::new(cfg) else {
        assert!(false, "持续测试限制器初始化失败");
        return;
    };

    for n in 0..480 {
        let s = if n < 24 { 2.0 } else { 0.0 };
        let Ok(_) = transient_lim.process_mono_sample(s) else {
            assert!(false, "瞬态信号处理失败");
            return;
        };
    }
    for _ in 0..4_800 {
        let Ok(_) = sustained_lim.process_mono_sample(2.0) else {
            assert!(false, "持续过载信号处理失败");
            return;
        };
    }
    for _ in 0..1_200 {
        let Ok(_) = transient_lim.process_mono_sample(0.0) else {
            assert!(false, "瞬态释放段处理失败");
            return;
        };
        let Ok(_) = sustained_lim.process_mono_sample(0.0) else {
            assert!(false, "持续释放段处理失败");
            return;
        };
    }

    let t_tel = transient_lim.telemetry();
    let s_tel = sustained_lim.telemetry();
    assert!(
        t_tel.current_gain_reduction_db > s_tel.current_gain_reduction_db + 0.5,
        "瞬态快释未明显快于持续慢释: transient={}, sustained={}",
        t_tel.current_gain_reduction_db,
        s_tel.current_gain_reduction_db
    );
}

#[test]
fn stereo_link_and_error_guards_behave_deterministically() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000.0,
        ceiling_dbtp: -6.0,
        input_gain_db: 0.0,
        lookahead_ms: 0.0,
        fast_release_ms: 20.0,
        slow_release_ms: 200.0,
        adaptive_release_blend: 0.5,
        channel_mode: ChannelMode::Stereo,
        strict_output_true_peak_clamp: true,
    };
    let Ok(mut limiter) = TruePeakOversamplingFirLimiter::new(cfg) else {
        assert!(false, "立体声联动测试初始化失败");
        return;
    };

    assert_eq!(
        limiter.process_stereo_frame(f64::NAN, 0.0),
        Err(LimiterError::NonFiniteSample)
    );

    let mut left_buf = [0.0; 4];
    let mut right_buf = [0.0; 3];
    assert_eq!(
        limiter.process_stereo_block(&mut left_buf, &mut right_buf),
        Err(LimiterError::InvalidBlockLength)
    );

    let mut last_frame = [0.0; 2];
    for _ in 0..64 {
        let Ok(frame) = limiter.process_stereo_frame(1.0, 0.25) else {
            assert!(false, "立体声联动帧处理失败");
            return;
        };
        last_frame = frame;
    }
    let ratio = last_frame[1] / last_frame[0];
    assert!((ratio - 0.25).abs() < 1.0e-3, "立体声声像比例偏移: {ratio}");

    limiter.reset();
    assert_eq!(limiter.telemetry().processed_frames, 0);
    assert_eq!(limiter.telemetry().status_label_zh(), "空闲无衰减");
}
