use core::f32::consts::TAU;

use super::{
    BandFilterShape, DYNAMIC_EQ_BAND_COUNT, DetectorMode, DynamicDirection, DynamicEqBandDsp,
    DynamicEqBandParams, DynamicEqConfig, DynamicEqError,
};

const SAMPLE_RATE: f32 = 48_000.0;

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = s as f64;
            v * v
        })
        .sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

fn generate_sine(freq_hz: f32, amplitude: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|n| amplitude * (TAU * freq_hz * n as f32 / SAMPLE_RATE).sin())
        .collect()
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let all_errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::InvalidBandIndex,
        DynamicEqError::InvalidFrequency,
        DynamicEqError::InvalidQ,
        DynamicEqError::InvalidSidechainQ,
        DynamicEqError::InvalidStaticGain,
        DynamicEqError::InvalidDynamicRange,
        DynamicEqError::InvalidThreshold,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidKnee,
        DynamicEqError::InvalidAttackMs,
        DynamicEqError::InvalidReleaseMs,
        DynamicEqError::InvalidQCompress,
        DynamicEqError::InvalidBypassFadeMs,
        DynamicEqError::BufferLengthMismatch,
    ];
    for err in all_errors {
        let msg = err.to_string();
        assert!(contains_cjk(&msg), "错误文案必须包含简体中文: {msg}");
        assert!(!msg.is_empty());
    }

    let bad_sr = DynamicEqConfig::default_four_band(1_000.0);
    assert_eq!(
        DynamicEqBandDsp::new(bad_sr).err(),
        Some(DynamicEqError::InvalidSampleRate)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bypass_fade_ms = 500.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidBypassFadeMs)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[0].freq_hz = 25_000.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidFrequency)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[1].q = f32::NAN;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidQ)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[1].sidechain_q = 0.01;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidSidechainQ)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].static_gain_db = 30.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidStaticGain)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].dynamic_range_db = -1.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidDynamicRange)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].threshold_db = -100.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidThreshold)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].ratio = 0.5;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidRatio)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].knee_db = 30.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidKnee)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].attack_ms = 0.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidAttackMs)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].release_ms = 5_000.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidReleaseMs)
    );

    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bands[2].q_dynamic_compress = 5.0;
    assert_eq!(
        DynamicEqBandDsp::new(cfg).err(),
        Some(DynamicEqError::InvalidQCompress)
    );

    let ok_cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    let dsp_res = DynamicEqBandDsp::new(ok_cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let p = DynamicEqBandParams::new_default(BandFilterShape::Peak, 1_000.0);
        assert_eq!(
            dsp.set_band_params(DYNAMIC_EQ_BAND_COUNT, p).err(),
            Some(DynamicEqError::InvalidBandIndex)
        );
        assert_eq!(
            dsp.band_telemetry(DYNAMIC_EQ_BAND_COUNT).err(),
            Some(DynamicEqError::InvalidBandIndex)
        );
        let mut l = [0.0_f32; 4];
        let mut r = [0.0_f32; 3];
        assert_eq!(
            dsp.process_stereo_in_place(&mut l, &mut r).err(),
            Some(DynamicEqError::BufferLengthMismatch)
        );
    }
}

#[test]
fn peak_band_attenuates_loud_tone_and_compresses_q() {
    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    for band in &mut cfg.bands {
        band.enabled = false;
    }
    cfg.bands[1] = DynamicEqBandParams {
        enabled: true,
        bypassed: false,
        shape: BandFilterShape::Peak,
        direction: DynamicDirection::Attenuate,
        detector_mode: DetectorMode::Peak,
        freq_hz: 1_000.0,
        q: 1.5,
        static_gain_db: 0.0,
        dynamic_range_db: 12.0,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_db: 0.0,
        attack_ms: 1.0,
        release_ms: 50.0,
        q_dynamic_compress: 1.5,
        sidechain_q: 2.0,
    };

    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let input = generate_sine(1_000.0, 0.8, 9_600);
    let mut output = input.clone();
    dsp.process_mono_in_place(&mut output);

    let in_rms = rms(&input[4_800..]);
    let out_rms = rms(&output[4_800..]);
    assert!(out_rms < in_rms * 0.65, "高电平单音应被明显衰减");

    let Ok(tel) = dsp.band_telemetry(1) else {
        assert!(false, "读取遥测失败");
        return;
    };
    assert!(tel.dynamic_gain_db < -3.0);
    assert!(tel.effective_q > 2.0, "动态衰减激活时 Q 值应动态收窄");
    assert!(tel.is_active);
}

#[test]
fn shelf_bands_boost_and_attenuate_independently() {
    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    for band in &mut cfg.bands {
        band.enabled = false;
    }
    cfg.bands[0] = DynamicEqBandParams {
        enabled: true,
        bypassed: false,
        shape: BandFilterShape::LowShelf,
        direction: DynamicDirection::Boost,
        detector_mode: DetectorMode::Rms,
        freq_hz: 150.0,
        q: 0.707,
        static_gain_db: 0.0,
        dynamic_range_db: 9.0,
        threshold_db: -30.0,
        ratio: 4.0,
        knee_db: 2.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        q_dynamic_compress: 0.5,
        sidechain_q: 0.707,
    };
    cfg.bands[3] = DynamicEqBandParams {
        enabled: true,
        bypassed: false,
        shape: BandFilterShape::HighShelf,
        direction: DynamicDirection::Attenuate,
        detector_mode: DetectorMode::Rms,
        freq_hz: 4_000.0,
        q: 0.707,
        static_gain_db: 0.0,
        dynamic_range_db: 9.0,
        threshold_db: -30.0,
        ratio: 4.0,
        knee_db: 2.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        q_dynamic_compress: 0.5,
        sidechain_q: 0.707,
    };

    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let low = generate_sine(80.0, 0.5, 9_600);
    let mut low_out = low.clone();
    dsp.process_mono_in_place(&mut low_out);
    assert!(rms(&low_out[4_800..]) > rms(&low[4_800..]) * 1.25);

    dsp.reset();
    let high = generate_sine(8_000.0, 0.5, 9_600);
    let mut high_out = high.clone();
    dsp.process_mono_in_place(&mut high_out);
    assert!(rms(&high_out[4_800..]) < rms(&high[4_800..]) * 0.75);
}

#[test]
fn global_bypass_crossfades_without_clicks() {
    let mut cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    cfg.bypass_fade_ms = 5.0;
    for band in &mut cfg.bands {
        band.enabled = false;
    }
    cfg.bands[1].enabled = true;
    cfg.bands[1].static_gain_db = -12.0;
    cfg.bands[1].dynamic_range_db = 0.0;
    cfg.bands[1].freq_hz = 1_000.0;

    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let tone = generate_sine(1_000.0, 0.5, 2_000);
    let mut out = Vec::with_capacity(tone.len());
    for (idx, &s) in tone.iter().enumerate() {
        if idx == 500 {
            dsp.set_global_bypass(true);
        }
        if idx == 1_200 {
            dsp.set_global_bypass(false);
        }
        out.push(dsp.process_mono_sample(s));
    }

    let mut max_step = 0.0_f32;
    for window in out.windows(2) {
        let step = (window[1] - window[0]).abs();
        if step > max_step {
            max_step = step;
        }
    }
    assert!(
        max_step < 0.25,
        "旁通淡化切换时不应出现阶跃爆音: {max_step}"
    );
    assert!((out[1_000] - tone[1_000]).abs() < 1.0e-5);
    assert!(dsp.telemetry().bypass_mix > 0.99);
}

#[test]
fn nan_inf_and_denormals_are_sanitized_cleanly() {
    let cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let bad_samples = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-40_f32,
        -1.0e-42_f32,
        0.1,
        0.2,
        -0.1,
        0.0,
    ];
    for &sample in &bad_samples {
        let y = dsp.process_mono_sample(sample);
        assert!(y.is_finite(), "输出必须保持有限数值");
    }

    let tel = dsp.telemetry();
    assert!(tel.sanitized_input_count >= 5);

    let mut left = [f32::NAN, 0.25, f32::NEG_INFINITY, 1.0e-38];
    let mut right = [f32::INFINITY, -0.25, f32::NAN, -1.0e-39];
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite() && r.is_finite());
    }
}

#[test]
fn quiet_signal_below_threshold_stays_transparent_when_static_zero() {
    let cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let quiet = generate_sine(1_000.0, 1.0e-3, 4_800);
    let mut out = quiet.clone();
    dsp.process_mono_in_place(&mut out);

    let max_diff = quiet
        .iter()
        .zip(out.iter())
        .map(|(&a, &b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff < 1.0e-5, "低于阈值且静态增益为 0 时应保持透明");
}

#[test]
fn stereo_processing_preserves_symmetry() {
    let cfg = DynamicEqConfig::default_four_band(SAMPLE_RATE);
    let Ok(mut dsp) = DynamicEqBandDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut left = generate_sine(400.0, 0.7, 2_400);
    let mut right = left.clone();
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());

    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!((l - r).abs() < 1.0e-6);
    }
}
