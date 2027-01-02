use super::*;

fn sine_wave(freq_hz: f32, sample_rate_hz: f32, index: usize) -> f32 {
    let phase = TWO_PI_F64 * (freq_hz as f64) * (index as f64) / (sample_rate_hz as f64);
    approx_sin_cos_f64(phase).0 as f32
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut i = 0;
    while i < samples.len() {
        let v = samples[i] as f64;
        sum += v * v;
        i += 1;
    }
    approx_sqrt_f64(sum / (samples.len() as f64)) as f32
}

#[test]
fn config_validation_rejects_out_of_range_and_non_finite() {
    let mut cfg = ShufflerConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidSampleRate));
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidSampleRate));

    cfg = ShufflerConfig::default();
    cfg.crossover_freq_hz = 10.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidCrossoverFreq));
    cfg.crossover_freq_hz = 600.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidCrossoverFreq));

    cfg = ShufflerConfig::default();
    cfg.bass_mono_amount = 1.2;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidBassMonoAmount));

    cfg = ShufflerConfig::default();
    cfg.high_width = 3.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidHighWidth));

    cfg = ShufflerConfig::default();
    cfg.low_mid_gain_db = 15.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidLowMidGainDb));

    cfg = ShufflerConfig::default();
    cfg.high_side_gain_db = -13.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidHighSideGainDb));

    cfg = ShufflerConfig::default();
    cfg.shuffle_amount = -1.5;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidShuffleAmount));

    cfg = ShufflerConfig::default();
    cfg.smoothing_ms = 0.01;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidSmoothingMs));

    cfg = ShufflerConfig::default();
    cfg.output_trim_db = 24.0;
    assert_eq!(cfg.validate(), Err(ShufflerError::InvalidTrimDb));
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let errors = [
        ShufflerError::InvalidSampleRate,
        ShufflerError::InvalidCrossoverFreq,
        ShufflerError::InvalidBassMonoAmount,
        ShufflerError::InvalidHighWidth,
        ShufflerError::InvalidLowMidGainDb,
        ShufflerError::InvalidHighSideGainDb,
        ShufflerError::InvalidShuffleAmount,
        ShufflerError::InvalidSmoothingMs,
        ShufflerError::InvalidTrimDb,
        ShufflerError::InvalidBlockLength,
    ];
    let mut i = 0;
    while i < errors.len() {
        let msg = errors[i].message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        i += 1;
    }
    assert!(!CrossoverSlope::Lr2.label_zh().is_empty());
    assert!(!CrossoverSlope::Lr4.label_zh().is_empty());
    assert!(!CompensationMode::Off.label_zh().is_empty());
    assert!(!CompensationMode::EqualEnergy.label_zh().is_empty());
    assert!(!CompensationMode::ConstantMid.label_zh().is_empty());
    assert!(!MonitorMode::Stereo.label_zh().is_empty());
    assert!(!MonitorMode::MidOnly.label_zh().is_empty());
    assert!(!MonitorMode::SideOnly.label_zh().is_empty());
    assert!(!MonitorMode::MonoFold.label_zh().is_empty());
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    let s = approx_sqrt_f64(2.0);
    assert!((s * s - 2.0).abs() < 1.0e-12);

    let (sn, cs) = approx_sin_cos_f64(PI_F64 / 3.0);
    assert!((sn - 0.866_025_403_784_438_6).abs() < 1.0e-9);
    assert!((cs - 0.5).abs() < 1.0e-9);

    let lin = db_to_lin(6.020_6);
    assert!((lin - 2.0).abs() < 1.0e-3);
    assert!((lin_to_db(lin) - 6.020_6).abs() < 1.0e-2);
}

#[test]
fn bass_mono_collapses_low_frequency_side_energy() {
    let cfg = ShufflerConfig {
        sample_rate_hz: 48_000.0,
        crossover_freq_hz: 150.0,
        slope: CrossoverSlope::Lr4,
        bass_mono_amount: 1.0,
        high_width: 1.0,
        compensation_mode: CompensationMode::Off,
        ..ShufflerConfig::default()
    };
    let Ok(mut dsp) = MidSideShufflerBassMonoDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let n = 48_000;
    let settle = 24_000;
    let mut side_out = [0.0f32; 24_000];
    let mut i = 0;
    while i < n {
        let sig = sine_wave(50.0, 48_000.0, i) * 0.5;
        let (out_l, out_r) = dsp.process_frame(sig, -sig);
        if i >= settle {
            side_out[i - settle] = 0.5 * (out_l - out_r);
        }
        i += 1;
    }
    let residual_side_rms = rms(&side_out);
    assert!(
        residual_side_rms < 0.01,
        "低频侧能量未有效收束: {}",
        residual_side_rms
    );
}

#[test]
fn high_frequency_width_widens_and_narrows_side_signal() {
    let base_cfg = ShufflerConfig {
        sample_rate_hz: 48_000.0,
        crossover_freq_hz: 120.0,
        slope: CrossoverSlope::Lr4,
        bass_mono_amount: 1.0,
        compensation_mode: CompensationMode::Off,
        ..ShufflerConfig::default()
    };

    let mut narrow_cfg = base_cfg;
    narrow_cfg.high_width = 0.25;
    let mut wide_cfg = base_cfg;
    wide_cfg.high_width = 2.0;

    let Ok(mut narrow_dsp) = MidSideShufflerBassMonoDsp::new(narrow_cfg) else {
        assert!(false, "初始化窄化处理器失败");
        return;
    };
    let Ok(mut wide_dsp) = MidSideShufflerBassMonoDsp::new(wide_cfg) else {
        assert!(false, "初始化展宽处理器失败");
        return;
    };

    let mut narrow_side = [0.0f32; 4_096];
    let mut wide_side = [0.0f32; 4_096];
    let mut i = 0;
    while i < 8_192 {
        let sig = sine_wave(4_000.0, 48_000.0, i) * 0.3;
        let (nl, nr) = narrow_dsp.process_frame(sig, -sig * 0.5);
        let (wl, wr) = wide_dsp.process_frame(sig, -sig * 0.5);
        if i >= 4_096 {
            narrow_side[i - 4_096] = 0.5 * (nl - nr);
            wide_side[i - 4_096] = 0.5 * (wl - wr);
        }
        i += 1;
    }

    let n_rms = rms(&narrow_side);
    let w_rms = rms(&wide_side);
    assert!(
        w_rms > n_rms * 6.0,
        "高频展宽比例不符合预期: wide={}, narrow={}",
        w_rms,
        n_rms
    );
}

#[test]
fn equal_energy_compensation_keeps_output_energy_bounded() {
    let cfg = ShufflerConfig {
        sample_rate_hz: 48_000.0,
        crossover_freq_hz: 120.0,
        slope: CrossoverSlope::Lr4,
        bass_mono_amount: 1.0,
        high_width: 2.2,
        compensation_mode: CompensationMode::EqualEnergy,
        ..ShufflerConfig::default()
    };
    let Ok(mut dsp) = MidSideShufflerBassMonoDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut i = 0;
    while i < 24_000 {
        let l = sine_wave(2_500.0, 48_000.0, i) * 0.4;
        let r = sine_wave(3_100.0, 48_000.0, i) * 0.4;
        let (ol, or) = dsp.process_frame(l, r);
        assert!(ol.is_finite() && or.is_finite());
        i += 1;
    }

    let tel = dsp.telemetry();
    assert!(tel.compensation_gain_linear < 1.0);
    assert!(tel.compensation_gain_linear >= MIN_COMP_GAIN);
    let energy_ratio = if tel.input_rms > 1.0e-5 {
        tel.output_rms / tel.input_rms
    } else {
        1.0
    };
    assert!(
        energy_ratio > 0.7 && energy_ratio < 1.35,
        "等能量补偿后输入输出能量比偏离过多: {}",
        energy_ratio
    );
}

#[test]
fn monitor_modes_and_bypass_and_nan_sanitization() {
    let mut cfg = ShufflerConfig {
        monitor_mode: MonitorMode::MidOnly,
        ..ShufflerConfig::default()
    };
    let Ok(mut dsp) = MidSideShufflerBassMonoDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let (ml, mr) = dsp.process_frame(0.6, 0.2);
    assert!((ml - mr).abs() < 1.0e-6);

    cfg.monitor_mode = MonitorMode::SideOnly;
    assert_eq!(dsp.set_config(cfg), Ok(()));
    let (sl, sr) = dsp.process_frame(0.6, -0.2);
    assert!((sl + sr).abs() < 1.0e-6);

    cfg.bypass = true;
    assert_eq!(dsp.set_config(cfg), Ok(()));
    let (bl, br) = dsp.process_frame(0.35, -0.15);
    assert!((bl - 0.35).abs() < 1.0e-6 && (br + 0.15).abs() < 1.0e-6);

    let (nl, nr) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(nl == 0.0 && nr == 0.0);
}

#[test]
fn process_block_validates_mismatched_lengths_and_resets_cleanly() {
    let Ok(mut dsp) = MidSideShufflerBassMonoDsp::new(ShufflerConfig::default()) else {
        assert!(false, "初始化失败");
        return;
    };
    let mut l = [0.1f32; 8];
    let mut r_bad = [0.1f32; 7];
    assert_eq!(
        dsp.process_block(&mut l, &mut r_bad),
        Err(ShufflerError::InvalidBlockLength)
    );

    let mut r_ok = [-0.1f32; 8];
    assert_eq!(dsp.process_block(&mut l, &mut r_ok), Ok(()));
    assert_eq!(dsp.telemetry().frames_processed, 8);

    dsp.reset();
    assert_eq!(dsp.telemetry().frames_processed, 0);
}
