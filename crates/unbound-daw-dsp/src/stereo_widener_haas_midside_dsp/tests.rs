use core::f32::consts::TAU;

use super::{StereoWidenerConfig, StereoWidenerDsp, StereoWidenerError};

fn build_dsp(config: StereoWidenerConfig) -> StereoWidenerDsp {
    match StereoWidenerDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化立体声展宽器失败: {err}");
            loop {}
        }
    }
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let mut cfg = StereoWidenerConfig::default();
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        StereoWidenerDsp::new(cfg).err(),
        Some(StereoWidenerError::InvalidSampleRate)
    );
    assert!(format!("{}", StereoWidenerError::InvalidSampleRate).contains("采样率"));

    let mut cfg_haas = StereoWidenerConfig::default();
    cfg_haas.haas_right_ms = 45.0;
    assert_eq!(
        StereoWidenerDsp::new(cfg_haas).err(),
        Some(StereoWidenerError::InvalidHaasDelay)
    );
    assert!(format!("{}", StereoWidenerError::InvalidHaasDelay).contains("Haas"));

    let mut cfg_width = StereoWidenerConfig::default();
    cfg_width.width = 2.5;
    assert_eq!(
        StereoWidenerDsp::new(cfg_width).err(),
        Some(StereoWidenerError::InvalidWidth)
    );

    let mut cfg_mid = StereoWidenerConfig::default();
    cfg_mid.mid_gain = -0.1;
    assert_eq!(
        StereoWidenerDsp::new(cfg_mid).err(),
        Some(StereoWidenerError::InvalidMidGain)
    );

    let mut cfg_xover = StereoWidenerConfig::default();
    cfg_xover.low_mono_crossover_hz = 20.0;
    assert_eq!(
        StereoWidenerDsp::new(cfg_xover).err(),
        Some(StereoWidenerError::InvalidCrossoverFreq)
    );

    let mut cfg_win = StereoWidenerConfig::default();
    cfg_win.correlation_window_samples = 16;
    assert_eq!(
        StereoWidenerDsp::new(cfg_win).err(),
        Some(StereoWidenerError::InvalidCorrelationWindow)
    );

    let mut cfg_thr = StereoWidenerConfig::default();
    cfg_thr.mono_protect_threshold = 0.99;
    assert_eq!(
        StereoWidenerDsp::new(cfg_thr).err(),
        Some(StereoWidenerError::InvalidProtectThreshold)
    );

    let mut cfg_env = StereoWidenerConfig::default();
    cfg_env.mono_protect_attack_ms = 0.1;
    assert_eq!(
        StereoWidenerDsp::new(cfg_env).err(),
        Some(StereoWidenerError::InvalidEnvelopeTime)
    );

    let mut cfg_mix = StereoWidenerConfig::default();
    cfg_mix.mix = 1.5;
    assert_eq!(
        StereoWidenerDsp::new(cfg_mix).err(),
        Some(StereoWidenerError::InvalidMix)
    );

    let mut cfg_out = StereoWidenerConfig::default();
    cfg_out.output_gain = f32::NAN;
    assert_eq!(
        StereoWidenerDsp::new(cfg_out).err(),
        Some(StereoWidenerError::InvalidOutputGain)
    );

    let mut dsp = build_dsp(StereoWidenerConfig::default());
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 7];
    assert_eq!(
        dsp.process_block(&mut left, &mut right).err(),
        Some(StereoWidenerError::BufferLengthMismatch)
    );
    assert!(format!("{}", StereoWidenerError::BufferLengthMismatch).contains("长度不一致"));
}

#[test]
fn haas_fractional_delay_linear_interpolation_accuracy() {
    let sr = 48_000.0_f32;
    let mut cfg = StereoWidenerConfig::new_default(sr);
    cfg.low_mono_enabled = false;
    cfg.mono_protect_enabled = false;
    cfg.width = 1.0;
    cfg.haas_left_ms = 0.0;
    cfg.haas_right_ms = 10.5 * 1000.0 / sr;

    let mut dsp = build_dsp(cfg);
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];
    left[4] = 1.0;
    right[4] = 1.0;

    let res = dsp.process_block(&mut left, &mut right);
    assert!(res.is_ok());

    assert!((left[4] - 1.0).abs() <= 1.0e-6);
    assert!(right[4].abs() <= 1.0e-6);
    assert!(
        (right[14] - 0.5).abs() <= 1.0e-4,
        "分数延迟第 14 帧插值偏差过大: {}",
        right[14]
    );
    assert!(
        (right[15] - 0.5).abs() <= 1.0e-4,
        "分数延迟第 15 帧插值偏差过大: {}",
        right[15]
    );
}

#[test]
fn mid_side_width_matrix_collapses_and_widens_cleanly() {
    let mut cfg_mono = StereoWidenerConfig::default();
    cfg_mono.low_mono_enabled = false;
    cfg_mono.mono_protect_enabled = false;
    cfg_mono.width = 0.0;
    let mut dsp_mono = build_dsp(cfg_mono);
    let (l_m, r_m) = dsp_mono.process_frame(0.8, 0.2);
    assert!((l_m - 0.5).abs() <= 1.0e-6);
    assert!((r_m - 0.5).abs() <= 1.0e-6);

    let mut cfg_wide = StereoWidenerConfig::default();
    cfg_wide.low_mono_enabled = false;
    cfg_wide.mono_protect_enabled = false;
    cfg_wide.width = 2.0;
    let mut dsp_wide = build_dsp(cfg_wide);
    let (l_w, r_w) = dsp_wide.process_frame(0.8, 0.2);
    assert!((l_w - 1.1).abs() <= 1.0e-6);
    assert!((r_w - (-0.1)).abs() <= 1.0e-6);
}

#[test]
fn low_frequency_crossover_keeps_bass_centered_and_highs_wide() {
    let sr = 48_000.0_f32;
    let mut cfg = StereoWidenerConfig::new_default(sr);
    cfg.low_mono_enabled = true;
    cfg.low_mono_crossover_hz = 200.0;
    cfg.mono_protect_enabled = false;
    cfg.width = 1.8;

    let frames = 4096usize;
    let mut dsp_low = build_dsp(cfg);
    let mut low_side_energy = 0.0_f32;
    let mut low_mid_energy = 0.0_f32;
    let mut i = 0usize;
    while i < frames {
        let t = (i as f32) / sr;
        let sig = (TAU * 50.0 * t).sin() * 0.5;
        let (out_l, out_r) = dsp_low.process_frame(sig, 0.0);
        if i >= 2048 {
            let m = 0.5 * (out_l + out_r);
            let s = 0.5 * (out_l - out_r);
            low_mid_energy += m * m;
            low_side_energy += s * s;
        }
        i += 1;
    }
    assert!(
        low_side_energy < low_mid_energy * 0.05,
        "低频 50Hz 侧声道能量未充分居中: side={low_side_energy}, mid={low_mid_energy}"
    );

    let mut dsp_high = build_dsp(cfg);
    let mut high_side_energy = 0.0_f32;
    let mut high_mid_energy = 0.0_f32;
    i = 0;
    while i < frames {
        let t = (i as f32) / sr;
        let sig = (TAU * 2500.0 * t).sin() * 0.5;
        let (out_l, out_r) = dsp_high.process_frame(sig, 0.0);
        if i >= 2048 {
            let m = 0.5 * (out_l + out_r);
            let s = 0.5 * (out_l - out_r);
            high_mid_energy += m * m;
            high_side_energy += s * s;
        }
        i += 1;
    }
    assert!(
        high_side_energy > high_mid_energy * 2.5,
        "高频 2500Hz 未获得展宽: side={high_side_energy}, mid={high_mid_energy}"
    );
}

#[test]
fn phase_correlation_tracks_in_phase_orthogonal_and_anti_phase() {
    let sr = 48_000.0_f32;
    let mut cfg = StereoWidenerConfig::new_default(sr);
    cfg.low_mono_enabled = false;
    cfg.mono_protect_enabled = false;
    cfg.correlation_window_samples = 256;

    let mut dsp_in = build_dsp(cfg);
    let mut i = 0usize;
    while i < 512 {
        let t = (i as f32) / sr;
        let s = (TAU * 440.0 * t).sin() * 0.5;
        let _ = dsp_in.process_frame(s, s);
        i += 1;
    }
    assert!(
        dsp_in.telemetry().phase_correlation > 0.99,
        "同相信号相关性应接近 +1.0: {}",
        dsp_in.telemetry().phase_correlation
    );

    let mut dsp_anti = build_dsp(cfg);
    i = 0;
    while i < 512 {
        let t = (i as f32) / sr;
        let s = (TAU * 440.0 * t).sin() * 0.5;
        let _ = dsp_anti.process_frame(s, -s);
        i += 1;
    }
    assert!(
        dsp_anti.telemetry().phase_correlation < -0.99,
        "反相信号相关性应接近 -1.0: {}",
        dsp_anti.telemetry().phase_correlation
    );

    let mut dsp_ortho = build_dsp(cfg);
    i = 0;
    while i < 512 {
        let t = (i as f32) / sr;
        let l = (TAU * 375.0 * t).sin() * 0.5;
        let r = (TAU * 375.0 * t).cos() * 0.5;
        let _ = dsp_ortho.process_frame(l, r);
        i += 1;
    }
    assert!(
        dsp_ortho.telemetry().phase_correlation.abs() < 0.08,
        "正交信号相关性应接近 0.0: {}",
        dsp_ortho.telemetry().phase_correlation
    );
}

#[test]
fn negative_correlation_auto_protection_converges_safely() {
    let sr = 48_000.0_f32;
    let mut cfg = StereoWidenerConfig::new_default(sr);
    cfg.low_mono_enabled = false;
    cfg.mono_protect_enabled = true;
    cfg.mono_protect_threshold = 0.0;
    cfg.mono_protect_attack_ms = 5.0;
    cfg.mono_protect_release_ms = 40.0;
    cfg.correlation_window_samples = 256;
    cfg.width = 1.6;

    let mut dsp = build_dsp(cfg);
    let mut i = 0usize;
    while i < 2400 {
        let t = (i as f32) / sr;
        let s = (TAU * 500.0 * t).sin() * 0.6;
        let _ = dsp.process_frame(s, -s);
        i += 1;
    }
    let tel_protected = dsp.telemetry();
    assert!(
        tel_protected.protection_active,
        "反相信号应触发单声道兼容保护"
    );
    assert!(
        tel_protected.protection_scale < 0.05,
        "反相保护衰减系数未充分收敛: {}",
        tel_protected.protection_scale
    );
    assert!(
        tel_protected.effective_width < 0.1,
        "受保护后的有效宽度应收敛趋近于单声道: {}",
        tel_protected.effective_width
    );

    i = 0;
    while i < 9600 {
        let t = (i as f32) / sr;
        let s = (TAU * 500.0 * t).sin() * 0.6;
        let _ = dsp.process_frame(s, s);
        i += 1;
    }
    let tel_recovered = dsp.telemetry();
    assert!(
        tel_recovered.protection_scale > 0.95,
        "恢复同相信号后保护系数应平滑回升: {}",
        tel_recovered.protection_scale
    );
    assert!(
        tel_recovered.phase_correlation > 0.98,
        "恢复同相信号后相关性应回到正值: {}",
        tel_recovered.phase_correlation
    );
}

#[test]
fn non_finite_protection_and_deterministic_reset() {
    let mut cfg = StereoWidenerConfig::new_default(48_000.0);
    cfg.haas_right_ms = 12.25;
    cfg.width = 1.5;
    cfg.low_mono_enabled = true;
    cfg.mono_protect_enabled = true;

    let mut dsp = build_dsp(cfg);
    let mut bad_l = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        0.3,
        -0.2,
    ];
    let mut bad_r = [
        f32::NEG_INFINITY,
        f32::NAN,
        1.0e-31,
        f32::INFINITY,
        -0.1,
        0.4,
    ];
    let tel = match dsp.process_block(&mut bad_l, &mut bad_r) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "非有限值输入块处理失败: {err}");
            return;
        }
    };
    assert_eq!(tel.sanitized_sample_count, 8);
    let mut i = 0usize;
    while i < bad_l.len() {
        assert!(bad_l[i].is_finite(), "左声道输出包含非有限值");
        assert!(bad_r[i].is_finite(), "右声道输出包含非有限值");
        i += 1;
    }

    dsp.reset();
    let mut fresh = build_dsp(cfg);

    let mut seq_l_a = [0.0_f32; 512];
    let mut seq_r_a = [0.0_f32; 512];
    i = 0;
    while i < 512 {
        let t = (i as f32) / 48_000.0;
        seq_l_a[i] = (TAU * 310.0 * t).sin() * 0.4 + (TAU * 1800.0 * t).cos() * 0.2;
        seq_r_a[i] = (TAU * 310.0 * t).cos() * 0.35 - (TAU * 1800.0 * t).sin() * 0.25;
        i += 1;
    }
    let mut seq_l_b = seq_l_a;
    let mut seq_r_b = seq_r_a;

    let tel_a = dsp.process_block(&mut seq_l_a, &mut seq_r_a);
    let tel_b = fresh.process_block(&mut seq_l_b, &mut seq_r_b);
    assert_eq!(tel_a, tel_b);
    i = 0;
    while i < 512 {
        assert_eq!(seq_l_a[i].to_bits(), seq_l_b[i].to_bits());
        assert_eq!(seq_r_a[i].to_bits(), seq_r_b[i].to_bits());
        i += 1;
    }
}
