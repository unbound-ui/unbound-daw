use super::{
    HaasDelaySide, HaasWidenerConfig, HaasWidenerError, HaasWidenerProcessor, sin_cos_f64,
};

fn build_sine(freq_hz: f64, sample_rate_hz: f64, frame_idx: usize) -> f64 {
    let phase = 2.0 * core::f64::consts::PI * freq_hz * (frame_idx as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    0.5 * s
}

fn rms_slice(data: &[f32]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &sample in data {
        let v = sample as f64;
        sum += v * v;
    }
    (sum / (data.len() as f64)).sqrt()
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = HaasWidenerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidSampleRate { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.delay_ms = 55.0;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidDelayMs { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.width = 2.5;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidWidth { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.low_crossover_hz = 7_000.0;
    cfg.high_crossover_hz = 6_000.0;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidCrossoverOrder { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.high_protect_amount = -0.1;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidHighProtectAmount { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.mix = 1.2;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidMix { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.output_trim_db = 20.0;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidOutputTrimDb { .. })
    ));

    cfg = HaasWidenerConfig::default();
    cfg.correlation_alert_threshold = -1.5;
    assert!(matches!(
        cfg.validate(),
        Err(HaasWidenerError::InvalidCorrelationThreshold { .. })
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = HaasWidenerError::InvalidDelayMs { value_ms: 99.0 };
    let text = format!("{err}");
    assert!(text.contains("哈斯微延时无效"));
    assert!(text.contains("99"));

    let block_err = HaasWidenerError::InvalidBlockLength {
        left: 64,
        right: 32,
    };
    assert!(format!("{block_err}").contains("立体声块长度不一致"));
}

#[test]
fn zero_delay_and_unity_width_preserve_mono_signal() {
    let cfg = HaasWidenerConfig {
        delay_ms: 0.0,
        width: 1.0,
        high_protect_amount: 1.0,
        mix: 1.0,
        auto_mono_guard: false,
        ..HaasWidenerConfig::default()
    };
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(proc.latency_samples(), 0);
    let mut max_diff = 0.0_f64;
    for i in 0..1024 {
        let s = build_sine(1_000.0, cfg.sample_rate_hz, i);
        let (out_l, out_r) = proc.process_sample(s, s);
        let d_l = (out_l - s).abs();
        let d_r = (out_r - s).abs();
        if d_l > max_diff {
            max_diff = d_l;
        }
        if d_r > max_diff {
            max_diff = d_r;
        }
    }
    assert!(max_diff < 1.0e-5, "最大误差过大：{max_diff}");
    assert!(proc.telemetry().correlation > 0.99);
}

#[test]
fn haas_delay_shifts_selected_side_in_mid_band() {
    let sample_rate_hz = 48_000.0;
    let delay_ms = 10.0;
    let cfg = HaasWidenerConfig {
        sample_rate_hz,
        delay_ms,
        delay_side: HaasDelaySide::Right,
        width: 1.0,
        low_crossover_hz: 100.0,
        high_crossover_hz: 12_000.0,
        high_protect_amount: 0.0,
        auto_mono_guard: false,
        ..HaasWidenerConfig::default()
    };
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let mut left_out = [0.0_f32; 1024];
    let mut right_out = [0.0_f32; 1024];
    for i in 0..1024 {
        let impulse = if i == 10 { 0.8 } else { 0.0 };
        let (l, r) = proc.process_sample(impulse, impulse);
        left_out[i] = l as f32;
        right_out[i] = r as f32;
    }

    let mut peak_l_idx = 0;
    let mut peak_l_val = 0.0_f32;
    let mut peak_r_idx = 0;
    let mut peak_r_val = 0.0_f32;
    for i in 0..1024 {
        if left_out[i].abs() > peak_l_val {
            peak_l_val = left_out[i].abs();
            peak_l_idx = i;
        }
        if right_out[i].abs() > peak_r_val {
            peak_r_val = right_out[i].abs();
            peak_r_idx = i;
        }
    }
    let expected_lag = (delay_ms * 0.001 * sample_rate_hz) as isize;
    let actual_lag = peak_r_idx as isize - peak_l_idx as isize;
    assert!(
        (actual_lag - expected_lag).abs() <= 4,
        "实测延时差 {actual_lag} 与期望 {expected_lag} 偏差过大"
    );
}

#[test]
fn low_frequency_remains_mono_protected() {
    let cfg = HaasWidenerConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 15.0,
        width: 1.4,
        low_crossover_hz: 300.0,
        high_crossover_hz: 8_000.0,
        auto_mono_guard: false,
        ..HaasWidenerConfig::default()
    };
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let mut diff_energy = 0.0_f64;
    let mut sum_energy = 0.0_f64;
    for i in 0..4096 {
        let s = build_sine(60.0, cfg.sample_rate_hz, i);
        let (l, r) = proc.process_sample(s, -s);
        if i >= 1024 {
            let d = l - r;
            let m = l + r;
            diff_energy += d * d;
            sum_energy += m * m;
        }
    }
    let _ = sum_energy;
    let raw_diff_energy = 3072.0 * 0.5;
    assert!(
        diff_energy < raw_diff_energy * 0.1,
        "低频反相信号未被充分单声道保护，残余能量：{diff_energy}"
    );
}

#[test]
fn high_protect_reduces_hf_side_energy() {
    let sample_rate_hz = 48_000.0;
    let cfg_unprotected = HaasWidenerConfig {
        sample_rate_hz,
        delay_ms: 10.0,
        width: 1.0,
        low_crossover_hz: 150.0,
        high_crossover_hz: 3_000.0,
        high_protect_amount: 0.0,
        auto_mono_guard: false,
        ..HaasWidenerConfig::default()
    };
    let cfg_protected = HaasWidenerConfig {
        high_protect_amount: 1.0,
        ..cfg_unprotected
    };

    let mut p_open = match HaasWidenerProcessor::new(cfg_unprotected) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let mut p_prot = match HaasWidenerProcessor::new(cfg_protected) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let mut side_open = [0.0_f32; 2048];
    let mut side_prot = [0.0_f32; 2048];
    for i in 0..2048 {
        let s = build_sine(10_050.0, sample_rate_hz, i);
        let (ol, or) = p_open.process_sample(s, s);
        let (pl, pr) = p_prot.process_sample(s, s);
        side_open[i] = (0.5 * (ol - or)) as f32;
        side_prot[i] = (0.5 * (pl - pr)) as f32;
    }

    let rms_open = rms_slice(&side_open[1024..]);
    let rms_prot = rms_slice(&side_prot[1024..]);
    assert!(
        rms_prot < rms_open * 0.35,
        "高频保护未生效：未保护={rms_open}，保护后={rms_prot}"
    );
}

#[test]
fn correlation_alert_triggers_auto_mono_guard() {
    let cfg = HaasWidenerConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 0.0,
        width: 1.5,
        polarity_invert_delayed: true,
        correlation_alert_threshold: 0.1,
        auto_mono_guard: true,
        ..HaasWidenerConfig::default()
    };
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    for i in 0..6000 {
        let s = build_sine(1_000.0, cfg.sample_rate_hz, i);
        let _ = proc.process_sample(s, s);
    }
    let tel = proc.telemetry();
    assert!(tel.low_correlation_alert, "低相关性告警未触发");
    assert!(tel.auto_guard_gain < 0.9, "自动单声道保护未压低展宽增益");
    assert_eq!(tel.processed_frames, 6000);
}

#[test]
fn block_and_interleaved_apis_validate_lengths() {
    let cfg = HaasWidenerConfig::default();
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    let mut left = [0.1_f32; 16];
    let mut right = [0.1_f32; 8];
    assert!(matches!(
        proc.process_block_f32(&mut left, &mut right),
        Err(HaasWidenerError::InvalidBlockLength { left: 16, right: 8 })
    ));

    let mut odd = [0.0_f32; 7];
    assert!(matches!(
        proc.process_interleaved_f32(&mut odd),
        Err(HaasWidenerError::InvalidInterleavedLength { len: 7 })
    ));

    let mut even = [0.2_f32; 16];
    assert!(proc.process_interleaved_f32(&mut even).is_ok());
    assert_eq!(proc.telemetry().processed_frames, 8);
}

#[test]
fn reset_clears_state_and_telemetry() {
    let cfg = HaasWidenerConfig::default();
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    for i in 0..1024 {
        let s = build_sine(880.0, cfg.sample_rate_hz, i);
        let _ = proc.process_sample(s, -s);
    }
    assert!(proc.telemetry().processed_frames == 1024);
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert!((tel.correlation - 1.0).abs() < 1.0e-9);
    assert!((tel.auto_guard_gain - 1.0).abs() < 1.0e-9);
}

#[test]
fn non_finite_inputs_stay_bounded_and_finite() {
    let cfg = HaasWidenerConfig::default();
    let mut proc = match HaasWidenerProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let (l, r) = proc.process_sample(f64::NAN, f64::INFINITY);
    assert!(l.is_finite() && r.is_finite());
    let (l2, r2) = proc.process_sample(f64::NEG_INFINITY, 1.0e-30);
    assert!(l2.is_finite() && r2.is_finite());
}
