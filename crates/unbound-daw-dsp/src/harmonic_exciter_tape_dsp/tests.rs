use core::f32::consts::TAU;

use super::{
    DENORMAL_FLUSH_THRESHOLD, HarmonicMode, StereoTapeExciterDsp, TapeExciterConfig,
    TapeExciterDsp, TapeExciterError, sanitize_sample, soft_clip_approx,
};

fn harmonic_magnitude(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let w = core::f64::consts::TAU * (freq_hz as f64) / (sample_rate_hz as f64);
    for (idx, &sample) in samples.iter().enumerate() {
        let angle = w * (idx as f64);
        let s = sample as f64;
        re += s * angle.cos();
        im -= s * angle.sin();
    }
    let scale = samples.len().max(1) as f64;
    (((re * re + im * im).sqrt()) / scale) as f32
}

fn contains_ascii_alpha(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphabetic())
}

fn assert_chinese_error(err: TapeExciterError) {
    let msg = err.to_string();
    assert!(!msg.is_empty(), "错误文案不应为空");
    let stripped = msg
        .replace("Hz", "")
        .replace("dB", "")
        .replace("NaN", "")
        .replace("inf", "");
    assert!(
        !contains_ascii_alpha(&stripped),
        "错误文案包含未本地化的英文单词：{msg}"
    );
    assert!(
        msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
        "错误文案必须包含简体中文：{msg}"
    );
}

#[test]
fn odd_mode_generates_strong_odd_harmonics_and_minimal_even() -> Result<(), TapeExciterError> {
    let sample_rate_hz = 48_000.0;
    let freq_hz = 1_000.0;
    let cfg = TapeExciterConfig {
        sample_rate_hz,
        mode: HarmonicMode::Odd,
        drive_db: 18.0,
        bias: 0.0,
        harmonic_amount: 1.0,
        dc_block_hz: 15.0,
        output_gain_db: 0.0,
        mix: 1.0,
    };
    let mut dsp = TapeExciterDsp::new(cfg)?;

    let mut out = [0.0_f32; 4096];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = 0.6 * (TAU * freq_hz * (i as f32) / sample_rate_hz).sin();
        *slot = dsp.process_sample(x);
    }
    let analysis = &out[2048..];
    let h2 = harmonic_magnitude(analysis, freq_hz * 2.0, sample_rate_hz);
    let h3 = harmonic_magnitude(analysis, freq_hz * 3.0, sample_rate_hz);

    assert!(h3 > 0.05, "奇次模式应产生显著三次谐波，实际 h3={h3}");
    assert!(
        h3 > h2 * 10.0,
        "奇次模式三次谐波应远大于二次谐波：h3={h3}, h2={h2}"
    );
    Ok(())
}

#[test]
fn even_mode_generates_strong_second_harmonic() -> Result<(), TapeExciterError> {
    let sample_rate_hz = 48_000.0;
    let freq_hz = 1_000.0;
    let cfg = TapeExciterConfig {
        sample_rate_hz,
        mode: HarmonicMode::Even,
        drive_db: 12.0,
        bias: 0.4,
        harmonic_amount: 1.0,
        dc_block_hz: 20.0,
        output_gain_db: 0.0,
        mix: 1.0,
    };
    let mut dsp = TapeExciterDsp::new(cfg)?;

    let mut out = [0.0_f32; 4096];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = 0.5 * (TAU * freq_hz * (i as f32) / sample_rate_hz).sin();
        *slot = dsp.process_sample(x);
    }
    let analysis = &out[2048..];
    let h2 = harmonic_magnitude(analysis, freq_hz * 2.0, sample_rate_hz);

    assert!(h2 > 0.02, "偶次模式应产生显著二次谐波，实际 h2={h2}");
    Ok(())
}

#[test]
fn dc_blocker_removes_constant_offset_on_even_mode() -> Result<(), TapeExciterError> {
    let cfg = TapeExciterConfig {
        sample_rate_hz: 48_000.0,
        mode: HarmonicMode::Even,
        drive_db: 14.0,
        bias: 0.8,
        harmonic_amount: 1.0,
        dc_block_hz: 30.0,
        output_gain_db: 0.0,
        mix: 1.0,
    };
    let mut dsp = TapeExciterDsp::new(cfg)?;

    let mut last = 0.0_f32;
    for _ in 0..8000 {
        last = dsp.process_sample(0.45);
    }
    assert!(
        last.abs() < 0.01,
        "输出端直流阻隔应在稳态消除直流偏置，实际 last={last}"
    );
    Ok(())
}

#[test]
fn soft_clip_approx_is_bounded_and_odd_symmetric() {
    assert!((soft_clip_approx(0.0)).abs() < 1.0e-7);
    assert!((soft_clip_approx(10.0) - 1.0).abs() < 1.0e-6);
    assert!((soft_clip_approx(-10.0) + 1.0).abs() < 1.0e-6);
    for &x in &[0.1_f32, 0.5, 1.2, 2.5, 2.99] {
        let pos = soft_clip_approx(x);
        let neg = soft_clip_approx(-x);
        assert!((pos + neg).abs() < 1.0e-6, "软削波应奇对称：x={x}");
        assert!(pos > 0.0 && pos <= 1.0);
    }
}

#[test]
fn dry_wet_mix_and_output_gain_behave_as_expected() -> Result<(), TapeExciterError> {
    let cfg_dry = TapeExciterConfig {
        sample_rate_hz: 48_000.0,
        mode: HarmonicMode::Odd,
        drive_db: 24.0,
        bias: 0.5,
        harmonic_amount: 1.0,
        dc_block_hz: 20.0,
        output_gain_db: 6.0,
        mix: 0.0,
    };
    let mut dry_dsp = TapeExciterDsp::new(cfg_dry)?;
    assert!((dry_dsp.process_sample(0.37) - 0.37).abs() < 1.0e-6);

    let cfg_gain = TapeExciterConfig {
        output_gain_db: 6.020_6,
        mix: 1.0,
        drive_db: 0.0,
        bias: 0.0,
        harmonic_amount: 0.0,
        ..cfg_dry
    };
    let mut gain_dsp = TapeExciterDsp::new(cfg_gain)?;
    let out = gain_dsp.process_sample(0.2);
    assert!(
        out > 0.35 && out < 0.45,
        "约 +6dB 补偿增益应放大信号约两倍，实际 out={out}"
    );
    Ok(())
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() -> Result<(), TapeExciterError> {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_FLUSH_THRESHOLD * 0.1), 0.0);

    let mut dsp = TapeExciterDsp::new(TapeExciterConfig::default())?;
    for &bad in &[
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30_f32,
        -1.0e-30_f32,
    ] {
        let out = dsp.process_sample(bad);
        assert!(out.is_finite(), "输出必须为有限值，输入={bad}, 输出={out}");
        assert!(
            out == 0.0 || out.abs() >= DENORMAL_FLUSH_THRESHOLD,
            "输出不应为非正规数，输出={out}"
        );
    }
    let recovery = dsp.process_sample(0.25);
    assert!(recovery.is_finite() && recovery.abs() > 0.0);
    Ok(())
}

#[test]
fn error_messages_are_100_percent_simplified_chinese() -> Result<(), TapeExciterError> {
    let base = TapeExciterConfig::default();
    let invalid_cases = [
        TapeExciterConfig {
            sample_rate_hz: 1_000.0,
            ..base
        },
        TapeExciterConfig {
            drive_db: 99.0,
            ..base
        },
        TapeExciterConfig {
            bias: f32::NAN,
            ..base
        },
        TapeExciterConfig {
            harmonic_amount: 1.5,
            ..base
        },
        TapeExciterConfig {
            dc_block_hz: 0.5,
            ..base
        },
        TapeExciterConfig {
            output_gain_db: -40.0,
            ..base
        },
        TapeExciterConfig { mix: -0.1, ..base },
    ];

    for cfg in invalid_cases {
        let res = TapeExciterDsp::new(cfg);
        assert!(res.is_err(), "预期无效配置返回错误：{cfg:?}");
        if let Err(err) = res {
            assert_chinese_error(err);
        }
    }

    let mut mono = TapeExciterDsp::new(base)?;
    let mut out = [0.0_f32; 2];
    let buf_res = mono.process_block(&[0.1_f32; 4], &mut out);
    assert!(buf_res.is_err(), "预期缓冲区长度不一致返回错误");
    if let Err(buf_err) = buf_res {
        assert_chinese_error(buf_err);
    }

    let mut stereo = StereoTapeExciterDsp::new(base)?;
    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 3];
    let stereo_res = stereo.process_stereo_in_place(&mut left, &mut right);
    assert!(stereo_res.is_err(), "预期立体声声道长度不一致返回错误");
    if let Err(stereo_err) = stereo_res {
        assert_chinese_error(stereo_err);
    }
    Ok(())
}

#[test]
fn stereo_processor_and_reset_work_identically_per_channel() -> Result<(), TapeExciterError> {
    let cfg = TapeExciterConfig::default();
    let mut stereo = StereoTapeExciterDsp::new(cfg)?;
    let (l1, r1) = stereo.process_frame(0.3, 0.3);
    assert!((l1 - r1).abs() < 1.0e-7, "对称输入应得到对称输出");

    let mut left = [0.2_f32; 64];
    let mut right = [-0.2_f32; 64];
    let res = stereo.process_stereo_in_place(&mut left, &mut right);
    assert!(res.is_ok(), "立体声原地处理应成功");
    stereo.reset();
    let (l2, r2) = stereo.process_frame(0.3, 0.3);
    assert!((l2 - l1).abs() < 1.0e-7 && (r2 - r1).abs() < 1.0e-7);
    Ok(())
}
