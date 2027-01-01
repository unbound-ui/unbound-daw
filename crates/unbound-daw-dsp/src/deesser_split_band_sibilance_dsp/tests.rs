use super::*;
use core::f64::consts::PI;

fn sine_sample(sample_rate_hz: f64, freq_hz: f64, index: usize, amplitude: f64) -> f32 {
    let phase = 2.0 * PI * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    (amplitude * s) as f32
}

fn measure_rms_db(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let mut acc = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        acc += v * v;
    }
    let rms = sqrt_f64(acc / (samples.len() as f64));
    linear_to_db(rms)
}

fn measure_tone_rms_db(samples: &[f32], sample_rate_hz: f64, target_freq_hz: f64) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let phase = 2.0 * PI * target_freq_hz * (i as f64) / sample_rate_hz;
        let (sn, cs) = sin_cos_f64(phase);
        let v = s as f64;
        re += v * cs;
        im += v * sn;
    }
    let n = samples.len() as f64;
    let peak_amp = 2.0 * sqrt_f64(re * re + im * im) / n;
    let rms = peak_amp * core::f64::consts::FRAC_1_SQRT_2;
    linear_to_db(rms)
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let default_cfg = DeEsserConfig::default();
    assert!(default_cfg.validate().is_ok());

    let mut cfg = default_cfg;
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidSampleRate));
    assert!(DeEsserError::InvalidSampleRate.message().contains("采样率"));

    cfg = default_cfg;
    cfg.center_freq_hz = 1_500.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidCenterFrequency));
    assert!(
        DeEsserError::InvalidCenterFrequency
            .message()
            .contains("中心频率")
    );

    cfg = default_cfg;
    cfg.center_freq_hz = 12_500.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidCenterFrequency));

    cfg = default_cfg;
    cfg.q = 0.2;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidQ));
    assert!(DeEsserError::InvalidQ.message().contains("Q 值"));

    cfg = default_cfg;
    cfg.crossover_freq_hz = 500.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidCrossoverFrequency));
    assert!(
        DeEsserError::InvalidCrossoverFrequency
            .message()
            .contains("分频点")
    );

    cfg = default_cfg;
    cfg.threshold_db = 3.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidThreshold));
    assert!(
        DeEsserError::InvalidThreshold
            .message()
            .contains("绝对阈值")
    );

    cfg = default_cfg;
    cfg.relative_threshold_db = 15.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidRelativeThreshold));
    assert!(
        DeEsserError::InvalidRelativeThreshold
            .message()
            .contains("相对阈值")
    );

    cfg = default_cfg;
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidRatio));
    assert!(DeEsserError::InvalidRatio.message().contains("压缩比率"));

    cfg = default_cfg;
    cfg.knee_db = -1.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidKnee));
    assert!(DeEsserError::InvalidKnee.message().contains("软拐点"));

    cfg = default_cfg;
    cfg.max_range_db = 40.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidMaxRange));
    assert!(
        DeEsserError::InvalidMaxRange
            .message()
            .contains("最大衰减深度")
    );

    cfg = default_cfg;
    cfg.attack_ms = 0.01;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidAttackTime));
    assert!(
        DeEsserError::InvalidAttackTime
            .message()
            .contains("启动时间")
    );

    cfg = default_cfg;
    cfg.release_ms = 1_000.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidReleaseTime));
    assert!(
        DeEsserError::InvalidReleaseTime
            .message()
            .contains("释放时间")
    );

    cfg = default_cfg;
    cfg.stereo_link = 1.5;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidStereoLink));
    assert!(
        DeEsserError::InvalidStereoLink
            .message()
            .contains("立体声联动")
    );

    cfg = default_cfg;
    cfg.noise_floor_db = -10.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidNoiseFloor));
    assert!(
        DeEsserError::InvalidNoiseFloor
            .message()
            .contains("底噪门限")
    );

    assert!(
        DeEsserError::BufferLengthMismatch
            .message()
            .contains("缓冲区长度不一致")
    );
}

#[test]
fn test_lr24_crossover_flat_sum_and_band_separation() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let fc = 4_000.0;
    let test_freqs = [250.0, 1_000.0, 4_000.0, 8_000.0, 12_000.0];

    for &freq in &test_freqs {
        let mut xover = LinkwitzRiley24Crossover::new(sr, fc)?;
        let total = 4_096;
        let settle = 1_024;
        let mut input_tail = [0.0_f32; 3_072];
        let mut sum_tail = [0.0_f32; 3_072];
        let mut low_tail = [0.0_f32; 3_072];
        let mut high_tail = [0.0_f32; 3_072];

        for i in 0..total {
            let s = sine_sample(sr, freq, i, 0.5);
            let (l, h) = xover.split_sample(s);
            if i >= settle {
                let idx = i - settle;
                input_tail[idx] = s;
                low_tail[idx] = l;
                high_tail[idx] = h;
                sum_tail[idx] = l + h;
            }
        }

        let in_db = measure_rms_db(&input_tail);
        let sum_db = measure_rms_db(&sum_tail);
        assert!(
            (sum_db - in_db).abs() < 0.15,
            "LR24 合路平坦度超差: freq={}, diff={}",
            freq,
            sum_db - in_db
        );

        let low_db = measure_rms_db(&low_tail);
        let high_db = measure_rms_db(&high_tail);
        if (freq - fc).abs() < 1.0 {
            assert!((low_db - (in_db - 6.02)).abs() < 0.25);
            assert!((high_db - (in_db - 6.02)).abs() < 0.25);
        } else if freq < 500.0 {
            assert!(low_db > high_db + 35.0);
        } else if freq > 10_000.0 {
            assert!(high_db > low_db + 25.0);
        }
    }
    Ok(())
}

#[test]
fn test_split_band_preserves_low_vocal_while_attenuating_sibilance() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::SplitBand,
        sidechain_filter: SidechainFilterType::BandPass,
        threshold_mode: ThresholdMode::Absolute,
        center_freq_hz: 7_000.0,
        q: 2.0,
        crossover_freq_hz: 4_000.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_db: 0.0,
        max_range_db: 18.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        ..DeEsserConfig::default()
    };

    let mut deesser = DeEsserMono::new(cfg)?;
    let total = 4_800;
    let settle = 1_600;
    let mut input_tail = [0.0_f32; 3_200];
    let mut output_tail = [0.0_f32; 3_200];

    for i in 0..total {
        let low_tone = sine_sample(sr, 400.0, i, 0.35);
        let sib_tone = sine_sample(sr, 7_000.0, i, 0.35);
        let mixed = low_tone + sib_tone;
        let out = deesser.process_sample(mixed);
        if i >= settle {
            let idx = i - settle;
            input_tail[idx] = mixed;
            output_tail[idx] = out;
        }
    }

    let in_low_db = measure_tone_rms_db(&input_tail, sr, 400.0);
    let out_low_db = measure_tone_rms_db(&output_tail, sr, 400.0);
    let in_sib_db = measure_tone_rms_db(&input_tail, sr, 7_000.0);
    let out_sib_db = measure_tone_rms_db(&output_tail, sr, 7_000.0);

    assert!((out_low_db - in_low_db).abs() < 0.3);
    assert!(in_sib_db - out_sib_db > 6.0);
    assert!(deesser.metering().active_sibilance);
    Ok(())
}

#[test]
fn test_wideband_attenuates_entire_spectrum_on_sibilance() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::Wideband,
        sidechain_filter: SidechainFilterType::BandPass,
        threshold_mode: ThresholdMode::Absolute,
        center_freq_hz: 7_000.0,
        q: 2.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_db: 0.0,
        max_range_db: 18.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        ..DeEsserConfig::default()
    };

    let mut deesser = DeEsserMono::new(cfg)?;
    let total = 4_800;
    let settle = 1_600;
    let mut input_tail = [0.0_f32; 3_200];
    let mut output_tail = [0.0_f32; 3_200];

    for i in 0..total {
        let low_tone = sine_sample(sr, 400.0, i, 0.35);
        let sib_tone = sine_sample(sr, 7_000.0, i, 0.35);
        let mixed = low_tone + sib_tone;
        let out = deesser.process_sample(mixed);
        if i >= settle {
            let idx = i - settle;
            input_tail[idx] = mixed;
            output_tail[idx] = out;
        }
    }

    let in_low_db = measure_tone_rms_db(&input_tail, sr, 400.0);
    let out_low_db = measure_tone_rms_db(&output_tail, sr, 400.0);
    let in_sib_db = measure_tone_rms_db(&input_tail, sr, 7_000.0);
    let out_sib_db = measure_tone_rms_db(&output_tail, sr, 7_000.0);

    let low_drop = in_low_db - out_low_db;
    let sib_drop = in_sib_db - out_sib_db;
    assert!(low_drop > 6.0);
    assert!(sib_drop > 6.0);
    assert!((low_drop - sib_drop).abs() < 0.5);
    Ok(())
}

#[test]
fn test_relative_threshold_is_level_invariant_and_discriminates_vowels() -> Result<(), DeEsserError>
{
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::SplitBand,
        sidechain_filter: SidechainFilterType::BandPass,
        threshold_mode: ThresholdMode::Relative,
        center_freq_hz: 6_500.0,
        q: 1.5,
        crossover_freq_hz: 4_000.0,
        relative_threshold_db: -8.0,
        ratio: 6.0,
        knee_db: 0.0,
        max_range_db: 15.0,
        attack_ms: 0.5,
        release_ms: 25.0,
        ..DeEsserConfig::default()
    };

    let mut loud_sib = DeEsserMono::new(cfg)?;
    let mut quiet_sib = DeEsserMono::new(cfg)?;
    let mut vowel_only = DeEsserMono::new(cfg)?;

    for i in 0..4_800 {
        let s_loud = sine_sample(sr, 6_500.0, i, 0.5);
        let s_quiet = sine_sample(sr, 6_500.0, i, 0.05);
        let v_loud = sine_sample(sr, 300.0, i, 0.8);
        let _ = loud_sib.process_sample(s_loud);
        let _ = quiet_sib.process_sample(s_quiet);
        let _ = vowel_only.process_sample(v_loud);
    }

    let gr_loud = loud_sib.metering().gain_reduction_db;
    let gr_quiet = quiet_sib.metering().gain_reduction_db;
    let gr_vowel = vowel_only.metering().gain_reduction_db;

    assert!(gr_loud > 4.0);
    assert!((gr_loud - gr_quiet).abs() < 0.25);
    assert!(gr_vowel < 0.05);
    Ok(())
}

#[test]
fn test_max_range_clamps_gain_reduction_strictly() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let max_range_db = 4.5;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::Wideband,
        sidechain_filter: SidechainFilterType::HighShelf,
        threshold_mode: ThresholdMode::Absolute,
        center_freq_hz: 6_000.0,
        q: 0.707,
        threshold_db: -48.0,
        ratio: 20.0,
        knee_db: 0.0,
        max_range_db,
        attack_ms: 0.2,
        release_ms: 20.0,
        ..DeEsserConfig::default()
    };

    let mut deesser = DeEsserMono::new(cfg)?;
    for i in 0..4_000 {
        let s = sine_sample(sr, 8_000.0, i, 0.95);
        let _ = deesser.process_sample(s);
        assert!(deesser.metering().gain_reduction_db <= max_range_db + 1.0e-6);
    }
    assert!((deesser.metering().gain_reduction_db - max_range_db).abs() < 0.1);
    Ok(())
}

#[test]
fn test_listen_modes_sidechain_and_delta_removed() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let base_cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::SplitBand,
        sidechain_filter: SidechainFilterType::BandPass,
        threshold_mode: ThresholdMode::Absolute,
        center_freq_hz: 7_500.0,
        q: 2.5,
        crossover_freq_hz: 4_000.0,
        threshold_db: -26.0,
        ratio: 6.0,
        knee_db: 1.0,
        max_range_db: 12.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        ..DeEsserConfig::default()
    };

    let mut proc_deesser = DeEsserMono::new(base_cfg)?;
    let mut sc_deesser = DeEsserMono::new(DeEsserConfig {
        listen_mode: ListenMode::SidechainSibilance,
        ..base_cfg
    })?;
    let mut delta_deesser = DeEsserMono::new(DeEsserConfig {
        listen_mode: ListenMode::DeltaRemoved,
        ..base_cfg
    })?;

    let total = 4_096;
    let settle = 1_024;
    let mut sc_tail = [0.0_f32; 3_072];
    let mut delta_tail = [0.0_f32; 3_072];
    let mut proc_tail = [0.0_f32; 3_072];
    let mut input_tail = [0.0_f32; 3_072];

    for i in 0..total {
        let s = sine_sample(sr, 350.0, i, 0.35) + sine_sample(sr, 7_500.0, i, 0.35);
        let p = proc_deesser.process_sample(s);
        let sc = sc_deesser.process_sample(s);
        let d = delta_deesser.process_sample(s);
        if i >= settle {
            let idx = i - settle;
            input_tail[idx] = s;
            proc_tail[idx] = p;
            sc_tail[idx] = sc;
            delta_tail[idx] = d;
        }
    }

    let sc_low = measure_tone_rms_db(&sc_tail, sr, 350.0);
    let sc_sib = measure_tone_rms_db(&sc_tail, sr, 7_500.0);
    assert!(sc_sib > sc_low + 25.0);

    let delta_low = measure_tone_rms_db(&delta_tail, sr, 350.0);
    let delta_sib = measure_tone_rms_db(&delta_tail, sr, 7_500.0);
    assert!(delta_sib > delta_low + 20.0);

    let mut recon_tail = [0.0_f32; 3_072];
    for i in 0..3_072 {
        recon_tail[i] = proc_tail[i] + delta_tail[i];
    }
    let in_db = measure_rms_db(&input_tail);
    let recon_db = measure_rms_db(&recon_tail);
    assert!((recon_db - in_db).abs() < 0.2);
    Ok(())
}

#[test]
fn test_stereo_link_and_buffer_length_error() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let linked_cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::SplitBand,
        sidechain_filter: SidechainFilterType::BandPass,
        threshold_mode: ThresholdMode::Absolute,
        center_freq_hz: 7_000.0,
        q: 2.0,
        crossover_freq_hz: 4_000.0,
        threshold_db: -24.0,
        ratio: 8.0,
        max_range_db: 12.0,
        stereo_link: 1.0,
        ..DeEsserConfig::default()
    };

    let mut linked = DeEsserStereo::new(linked_cfg)?;
    let mut unlinked = DeEsserStereo::new(DeEsserConfig {
        stereo_link: 0.0,
        ..linked_cfg
    })?;

    let mut left_buf = [0.0_f32; 2_048];
    let mut right_buf = [0.0_f32; 2_048];
    for i in 0..2_048 {
        left_buf[i] = sine_sample(sr, 7_000.0, i, 0.45);
        right_buf[i] = sine_sample(sr, 300.0, i, 0.2);
    }

    let mut left_u = left_buf;
    let mut right_u = right_buf;
    linked.process_stereo_block(&mut left_buf, &mut right_buf)?;
    unlinked.process_stereo_block(&mut left_u, &mut right_u)?;

    assert!(linked.metering_left().gain_reduction_db > 4.0);
    assert!(
        (linked.metering_left().gain_reduction_db - linked.metering_right().gain_reduction_db)
            .abs()
            < 1.0e-6
    );
    assert!(unlinked.metering_left().gain_reduction_db > 4.0);
    assert!(unlinked.metering_right().gain_reduction_db < 0.05);

    let mut short_r = [0.0_f32; 16];
    let mut long_l = [0.0_f32; 32];
    assert_eq!(
        linked.process_stereo_block(&mut long_l, &mut short_r),
        Err(DeEsserError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn test_bypass_reset_and_non_finite_sanitization() -> Result<(), DeEsserError> {
    let mut cfg = DeEsserConfig::default();
    cfg.bypass = true;
    let mut deesser = DeEsserMono::new(cfg)?;
    let mut buf = [0.25_f32, -0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    deesser.process_block(&mut buf);
    assert!((buf[0] - 0.25).abs() < 1.0e-6);
    assert!((buf[1] + 0.5).abs() < 1.0e-6);
    assert_eq!(buf[2], 0.0);
    assert_eq!(buf[3], 0.0);
    assert_eq!(buf[4], 0.0);
    assert_eq!(deesser.metering().gain_reduction_db, 0.0);

    cfg.bypass = false;
    deesser.update_config(cfg)?;
    for i in 0..1_000 {
        let _ = deesser.process_sample(sine_sample(cfg.sample_rate_hz, 6_500.0, i, 0.6));
    }
    assert!(deesser.metering().gain_reduction_db > 0.5);
    deesser.reset();
    assert_eq!(deesser.metering().gain_reduction_db, 0.0);
    assert!(!deesser.metering().active_sibilance);
    Ok(())
}

#[test]
fn test_highshelf_sidechain_emphasizes_high_sibilance_band() -> Result<(), DeEsserError> {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        mode: DeEsserMode::SplitBand,
        sidechain_filter: SidechainFilterType::HighShelf,
        threshold_mode: ThresholdMode::Absolute,
        listen_mode: ListenMode::SidechainSibilance,
        center_freq_hz: 5_000.0,
        q: 0.707,
        ..DeEsserConfig::default()
    };

    let mut deesser = DeEsserMono::new(cfg)?;
    let mut low_out = [0.0_f32; 2_048];
    let mut high_out = [0.0_f32; 2_048];

    for i in 0..3_072 {
        let y = deesser.process_sample(sine_sample(sr, 300.0, i, 0.5));
        if i >= 1_024 {
            low_out[i - 1_024] = y;
        }
    }
    deesser.reset();
    for i in 0..3_072 {
        let y = deesser.process_sample(sine_sample(sr, 10_000.0, i, 0.5));
        if i >= 1_024 {
            high_out[i - 1_024] = y;
        }
    }

    let low_db = measure_rms_db(&low_out);
    let high_db = measure_rms_db(&high_out);
    assert!(high_db - low_db > 14.0);
    Ok(())
}
