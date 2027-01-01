use super::{
    CalibrationPreset, PhaseRotatorError, RotationPolarity, RotatorConfig, StereoPhaseRotator,
};
use core::f32::consts::PI;

fn sin_test(phase: f32) -> f32 {
    let wrapped = phase - ((phase / (2.0 * PI)) as i32 as f32) * (2.0 * PI);
    let x = if wrapped > PI {
        wrapped - 2.0 * PI
    } else if wrapped < -PI {
        wrapped + 2.0 * PI
    } else {
        wrapped
    };
    super::sin_approx(x)
}

fn cos_test(phase: f32) -> f32 {
    sin_test(phase + PI * 0.5)
}

#[test]
fn config_validation_rejects_invalid_values() -> Result<(), &'static str> {
    let mut cfg = RotatorConfig::default();
    cfg.sample_rate = 1000.0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidSampleRate) {
        return Err("采样率下界校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.stage_count = 0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidStageCount) {
        return Err("级数下界校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.stage_count = 9;
    if cfg.validate() != Err(PhaseRotatorError::InvalidStageCount) {
        return Err("级数上界校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.base_freq_hz = 10.0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidBaseFrequency) {
        return Err("基准频率下界校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.spread_ratio = 5.0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidSpreadRatio) {
        return Err("频率扩散比校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.stereo_offset_oct = 3.0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidStereoOffset) {
        return Err("立体声偏移校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.mix = 1.5;
    if cfg.validate() != Err(PhaseRotatorError::InvalidMix) {
        return Err("干湿比校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.smoothing_ms = -1.0;
    if cfg.validate() != Err(PhaseRotatorError::InvalidSmoothingMs) {
        return Err("平滑时间校验失败");
    }

    let mut cfg = RotatorConfig::default();
    cfg.base_freq_hz = f32::NAN;
    if cfg.validate() != Err(PhaseRotatorError::NonFiniteParameter) {
        return Err("非有限参数校验失败");
    }

    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() -> Result<(), &'static str> {
    let errors = [
        PhaseRotatorError::InvalidSampleRate,
        PhaseRotatorError::InvalidStageCount,
        PhaseRotatorError::InvalidBaseFrequency,
        PhaseRotatorError::InvalidSpreadRatio,
        PhaseRotatorError::InvalidStereoOffset,
        PhaseRotatorError::InvalidMix,
        PhaseRotatorError::InvalidSmoothingMs,
        PhaseRotatorError::MismatchedChannelLength,
        PhaseRotatorError::NonFiniteParameter,
    ];
    for err in errors {
        let msg = err.message_zh();
        if msg.is_empty() || msg.is_ascii() {
            return Err("错误文案不是非空中文");
        }
    }
    Ok(())
}

#[test]
fn presets_initialize_and_report_frequencies() -> Result<(), &'static str> {
    let cfg = RotatorConfig::for_preset(48_000.0, CalibrationPreset::BroadcastSymmetry)
        .map_err(|_| "预设创建失败")?;
    let rotator = StereoPhaseRotator::new(cfg).map_err(|_| "旋转器创建失败")?;
    if rotator.stage_count() != 6 {
        return Err("广播预设级数不符");
    }
    let f0 = rotator
        .stage_frequency_hz(0, false)
        .ok_or("缺少第0级频率")?;
    let f1 = rotator
        .stage_frequency_hz(1, false)
        .ok_or("缺少第1级频率")?;
    if f1 <= f0 {
        return Err("级联频率应递增");
    }
    if rotator.stage_frequency_hz(6, false).is_some() {
        return Err("越界级数应返回 None");
    }
    Ok(())
}

#[test]
fn allpass_preserves_sine_rms_energy() -> Result<(), &'static str> {
    let cfg = RotatorConfig {
        sample_rate: 48_000.0,
        stage_count: 4,
        base_freq_hz: 200.0,
        spread_ratio: 1.5,
        stereo_offset_oct: 0.25,
        mix: 1.0,
        bypass: false,
        polarity: RotationPolarity::Normal,
        smoothing_ms: 0.0,
        preset: CalibrationPreset::Custom,
    };
    let mut rotator = StereoPhaseRotator::new(cfg).map_err(|_| "旋转器创建失败")?;
    let mut in_energy = 0.0_f64;
    let mut out_energy = 0.0_f64;
    let warmup = 1024;
    let measure = 4096;
    let freq = 440.0_f32;
    let sr = 48_000.0_f32;

    for n in 0..(warmup + measure) {
        let s = 0.5 * sin_test(2.0 * PI * freq * (n as f32) / sr);
        let (out_l, _) = rotator.process_sample(s, s);
        if n >= warmup {
            in_energy += (s as f64) * (s as f64);
            out_energy += (out_l as f64) * (out_l as f64);
        }
    }

    let ratio = out_energy / in_energy;
    if !(0.95..=1.05).contains(&ratio) {
        return Err("全通滤波未保持能量守恒");
    }
    Ok(())
}

#[test]
fn asymmetric_waveform_symmetry_improves() -> Result<(), &'static str> {
    let cfg = RotatorConfig {
        sample_rate: 48_000.0,
        stage_count: 4,
        base_freq_hz: 180.0,
        spread_ratio: 1.3,
        stereo_offset_oct: 0.0,
        mix: 1.0,
        bypass: false,
        polarity: RotationPolarity::Normal,
        smoothing_ms: 0.0,
        preset: CalibrationPreset::VocalCrest,
    };
    let mut rotator = StereoPhaseRotator::new(cfg).map_err(|_| "旋转器创建失败")?;
    let freq = 200.0_f32;
    let sr = 48_000.0_f32;

    for n in 0..1024 {
        let p = 2.0 * PI * freq * (n as f32) / sr;
        let s = 0.35 * cos_test(p) + 0.25 * cos_test(2.0 * p);
        let _ = rotator.process_sample(s, s);
    }
    rotator.reset_telemetry();
    for n in 1024..5120 {
        let p = 2.0 * PI * freq * (n as f32) / sr;
        let s = 0.35 * cos_test(p) + 0.25 * cos_test(2.0 * p);
        let _ = rotator.process_sample(s, s);
    }
    let tel = rotator.telemetry();
    if tel.asymmetry_in <= 0.1 {
        return Err("测试信号不对称度不足");
    }
    if tel.asymmetry_out >= tel.asymmetry_in {
        return Err("相位旋转后峰值不对称度未降低");
    }
    Ok(())
}

#[test]
fn sanitizes_non_finite_and_denormal_inputs() -> Result<(), &'static str> {
    let cfg = RotatorConfig::default();
    let mut rotator = StereoPhaseRotator::new(cfg).map_err(|_| "旋转器创建失败")?;
    let (ol, or) = rotator.process_sample(f32::NAN, f32::INFINITY);
    if ol != 0.0 || or != 0.0 {
        return Err("非有限输入未置零");
    }
    let (ol2, or2) = rotator.process_sample(1.0e-30, -1.0e-30);
    if ol2 != 0.0 || or2 != 0.0 {
        return Err("非规格化输入未归零");
    }
    let tel = rotator.telemetry();
    if tel.sanitized_samples < 4 {
        return Err("清理计数异常");
    }
    Ok(())
}

#[test]
fn block_processing_validates_lengths_and_bypass() -> Result<(), &'static str> {
    let mut cfg = RotatorConfig::default();
    cfg.bypass = true;
    cfg.smoothing_ms = 0.0;
    let mut rotator = StereoPhaseRotator::new(cfg).map_err(|_| "旋转器创建失败")?;

    let mut l_short = [0.1_f32; 4];
    let mut r_long = [0.1_f32; 6];
    if rotator.process_block(&mut l_short, &mut r_long)
        != Err(PhaseRotatorError::MismatchedChannelLength)
    {
        return Err("声道长度不一致未报错");
    }

    let orig = [0.1_f32, -0.2, 0.3, -0.4];
    let mut l = orig;
    let mut r = orig;
    rotator
        .process_block(&mut l, &mut r)
        .map_err(|_| "直通处理失败")?;
    if l != orig || r != orig {
        return Err("直通模式修改了输入信号");
    }
    Ok(())
}

#[test]
fn inverted_polarity_negates_wet_output() -> Result<(), &'static str> {
    let mut cfg = RotatorConfig::default();
    cfg.smoothing_ms = 0.0;
    cfg.mix = 1.0;
    let mut norm = StereoPhaseRotator::new(cfg).map_err(|_| "正向实例创建失败")?;
    cfg.polarity = RotationPolarity::Inverted;
    let mut inv = StereoPhaseRotator::new(cfg).map_err(|_| "反相实例创建失败")?;

    let (nl, nr) = norm.process_sample(0.5, -0.25);
    let (il, ir) = inv.process_sample(0.5, -0.25);
    if (nl + il).abs() > 1.0e-6 || (nr + ir).abs() > 1.0e-6 {
        return Err("极性反转输出未严格反相");
    }
    Ok(())
}
