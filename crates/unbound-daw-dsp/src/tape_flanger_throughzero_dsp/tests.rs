use super::{
    FlangerPolarity, TapeFlangerConfig, TapeFlangerError, TapeFlangerPreset,
    TapeFlangerThroughZeroDsp, TapeLfoWaveform, compute_comb_notch_hz, config_for_preset,
    default_sample_rate_hz, max_delay_samples,
};

fn abs_f(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn check(cond: bool, msg: &'static str) -> Result<(), &'static str> {
    if cond { Ok(()) } else { Err(msg) }
}

#[test]
fn test_default_config_and_presets_valid() -> Result<(), &'static str> {
    check(max_delay_samples() == 2048, "定长磁带缓冲容量应为 2048")?;
    check(
        abs_f(default_sample_rate_hz() - 48000.0) < 1.0e-3,
        "默认采样率应为 48000 Hz",
    )?;
    let presets = [
        TapeFlangerPreset::ClassicThroughZero,
        TapeFlangerPreset::JetSweep,
        TapeFlangerPreset::StereoRibbon,
        TapeFlangerPreset::SubtleDoubleTrack,
    ];
    for preset in presets {
        let cfg = config_for_preset(preset);
        cfg.validate().map_err(TapeFlangerError::message_zh)?;
        let engine = TapeFlangerThroughZeroDsp::from_preset(preset, 48000.0)
            .map_err(TapeFlangerError::message_zh)?;
        check(engine.latency_samples() >= 2, "延迟采样数应大于等于 2")?;
    }
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() -> Result<(), &'static str> {
    let cases = [
        TapeFlangerError::InvalidSampleRate,
        TapeFlangerError::InvalidRateHz,
        TapeFlangerError::InvalidDepthMs,
        TapeFlangerError::InvalidCenterDelayMs,
        TapeFlangerError::InvalidManualOffset,
        TapeFlangerError::InvalidFeedback,
        TapeFlangerError::InvalidCrossFeedback,
        TapeFlangerError::InvalidDampingHz,
        TapeFlangerError::InvalidStereoPhaseDeg,
        TapeFlangerError::InvalidMix,
        TapeFlangerError::InvalidTapeDrive,
        TapeFlangerError::InvalidOutputTrimDb,
        TapeFlangerError::MismatchedChannelLength,
        TapeFlangerError::OddInterleavedLength,
        TapeFlangerError::DelayOverflow,
    ];
    for err in cases {
        let msg = err.message_zh();
        check(!msg.is_empty(), "错误文案不能为空")?;
        check(
            msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "错误文案必须包含简体中文",
        )?;
    }
    Ok(())
}

#[test]
fn test_validation_rejects_bad_configs() -> Result<(), &'static str> {
    let base = TapeFlangerConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1000.0;
    check(
        TapeFlangerThroughZeroDsp::new(bad_sr).err() == Some(TapeFlangerError::InvalidSampleRate),
        "应拒绝过低采样率",
    )?;

    let mut bad_fb = base;
    bad_fb.feedback = 1.2;
    check(
        TapeFlangerThroughZeroDsp::new(bad_fb).err() == Some(TapeFlangerError::InvalidFeedback),
        "应拒绝超过 0.95 的反馈",
    )?;

    let mut nan_depth = base;
    nan_depth.depth_ms = f32::NAN;
    check(
        TapeFlangerThroughZeroDsp::new(nan_depth).err() == Some(TapeFlangerError::InvalidDepthMs),
        "应拒绝 NaN 调制深度",
    )?;

    let mut overflow = base;
    overflow.sample_rate_hz = 192000.0;
    overflow.center_delay_ms = 10.0;
    overflow.depth_ms = 5.0;
    check(
        TapeFlangerThroughZeroDsp::new(overflow).err() == Some(TapeFlangerError::DelayOverflow),
        "应拒绝超出定长缓冲的延迟配置",
    )?;

    Ok(())
}

#[test]
fn test_through_zero_exact_null_in_inverted_mode() -> Result<(), &'static str> {
    let cfg = TapeFlangerConfig {
        sample_rate_hz: 48000.0,
        rate_hz: 0.25,
        depth_ms: 0.0,
        center_delay_ms: 4.0,
        manual_offset: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        feedback_damping_hz: 8000.0,
        stereo_phase_deg: 0.0,
        mix: 1.0,
        tape_drive: 0.0,
        output_trim_db: 0.0,
        waveform: TapeLfoWaveform::Sine,
        polarity: FlangerPolarity::Inverted,
        bypass: false,
    };
    let mut engine = TapeFlangerThroughZeroDsp::new(cfg).map_err(TapeFlangerError::message_zh)?;
    let mut max_abs = 0.0_f32;
    for i in 0..512 {
        let phase = (i as f32) * 0.05;
        let s = phase.sin() * 0.6;
        let (l, r) = engine.process_sample(s, -s);
        let m = if abs_f(l) > abs_f(r) {
            abs_f(l)
        } else {
            abs_f(r)
        };
        if m > max_abs {
            max_abs = m;
        }
    }
    check(max_abs < 1.0e-6, "零延迟偏移反相模式应实现深度抵消")?;
    check(
        engine.telemetry().is_at_zero_flange,
        "遥测应标记处于零点镶边位置",
    )?;
    Ok(())
}

#[test]
fn test_through_zero_crossings_detected() -> Result<(), &'static str> {
    let cfg = TapeFlangerConfig {
        sample_rate_hz: 48000.0,
        rate_hz: 2.0,
        depth_ms: 1.5,
        center_delay_ms: 3.0,
        manual_offset: 0.0,
        feedback: 0.2,
        cross_feedback: 0.0,
        feedback_damping_hz: 6000.0,
        stereo_phase_deg: 90.0,
        mix: 1.0,
        tape_drive: 0.5,
        output_trim_db: 0.0,
        waveform: TapeLfoWaveform::Sine,
        polarity: FlangerPolarity::Inverted,
        bypass: false,
    };
    let mut engine = TapeFlangerThroughZeroDsp::new(cfg).map_err(TapeFlangerError::message_zh)?;
    for i in 0..48000 {
        let x = ((i as f32) * 0.03).sin() * 0.3;
        let _ = engine.process_sample(x, x);
    }
    let crossings = engine.telemetry().through_zero_crossings;
    check(crossings >= 2, "2 Hz 扫描 1 秒应检测到多次过零点事件")?;
    Ok(())
}

#[test]
fn test_stereo_block_and_interleaved_guards() -> Result<(), &'static str> {
    let mut engine = TapeFlangerThroughZeroDsp::new(TapeFlangerConfig::default())
        .map_err(TapeFlangerError::message_zh)?;
    let mut l = [0.1_f32; 8];
    let mut r = [0.1_f32; 7];
    check(
        engine.process_stereo_block(&mut l, &mut r).err()
            == Some(TapeFlangerError::MismatchedChannelLength),
        "应拦截左右声道长度不一致",
    )?;
    let mut odd = [0.0_f32; 5];
    check(
        engine.process_interleaved_stereo(&mut odd).err()
            == Some(TapeFlangerError::OddInterleavedLength),
        "应拦截奇数长度交错缓冲区",
    )?;
    let mut even = [0.2_f32; 64];
    engine
        .process_interleaved_stereo(&mut even)
        .map_err(TapeFlangerError::message_zh)?;
    for s in even {
        check(s.is_finite(), "输出样本必须为有限值")?;
    }
    Ok(())
}

#[test]
fn test_non_finite_input_sanitized_and_feedback_stable() -> Result<(), &'static str> {
    let cfg = config_for_preset(TapeFlangerPreset::JetSweep);
    let mut engine = TapeFlangerThroughZeroDsp::new(cfg).map_err(TapeFlangerError::message_zh)?;
    let (l0, r0) = engine.process_sample(f32::NAN, f32::INFINITY);
    check(
        l0.is_finite() && r0.is_finite(),
        "非有限输入应被净化为有限输出",
    )?;
    for i in 0..8192 {
        let s = if i % 256 == 0 { 0.9 } else { -0.1 };
        let (l, r) = engine.process_sample(s, -s);
        check(l.is_finite() && r.is_finite(), "高反馈扫频输出必须稳定有限")?;
        check(abs_f(l) < 8.0 && abs_f(r) < 8.0, "高反馈输出幅值应保持受控")?;
    }
    engine.reset();
    check(
        engine.telemetry().through_zero_crossings == 0,
        "reset 后过零计数应清零",
    )?;
    check(
        engine.telemetry().peak_output == 0.0,
        "reset 后峰值输出应清零",
    )?;
    Ok(())
}

#[test]
fn test_comb_notch_frequency_math() -> Result<(), &'static str> {
    let f_pos = compute_comb_notch_hz(24.0, 48000.0, FlangerPolarity::Positive);
    let f_inv = compute_comb_notch_hz(24.0, 48000.0, FlangerPolarity::Inverted);
    check(abs_f(f_pos - 1000.0) < 1.0e-3, "正相首陷波频率应为 1000 Hz")?;
    check(abs_f(f_inv - 2000.0) < 1.0e-3, "反相首陷波频率应为 2000 Hz")?;
    check(
        compute_comb_notch_hz(0.0, 48000.0, FlangerPolarity::Positive) == 0.0,
        "零延迟偏移应返回 0 Hz",
    )?;
    Ok(())
}

#[test]
fn test_bypass_preserves_signal_with_trim() -> Result<(), &'static str> {
    let cfg = TapeFlangerConfig {
        bypass: true,
        output_trim_db: 0.0,
        ..TapeFlangerConfig::default()
    };
    let mut engine = TapeFlangerThroughZeroDsp::new(cfg).map_err(TapeFlangerError::message_zh)?;
    let (l, r) = engine.process_sample(0.25, -0.5);
    check(abs_f(l - 0.25) < 1.0e-4, "旁通左声道应无损直通")?;
    check(abs_f(r + 0.5) < 1.0e-4, "旁通右声道应无损直通")?;
    Ok(())
}
