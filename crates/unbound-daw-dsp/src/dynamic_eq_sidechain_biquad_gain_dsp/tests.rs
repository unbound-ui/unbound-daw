use super::*;

fn synth_sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amp: f32) -> f32 {
    let phase = TWO_PI * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    (s as f32) * amp
}

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    let mut i = 0;
    while i < samples.len() {
        let v = samples[i] as f64;
        acc += v * v;
        i += 1;
    }
    sqrt_f64(acc / (samples.len() as f64))
}

#[test]
fn test_below_threshold_transparency() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::new_peaking(1_000.0, 1.4, -12.0);
    cfg.knee_db = 4.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 40.0;
    cfg.static_gain_db = 0.0;

    let mut band = match DynamicEqBand::new(cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut max_diff: f32 = 0.0;
    let mut idx = 0;
    while idx < 2_400 {
        let x = synth_sine_sample(1_000.0, sr, idx, 0.05);
        let y = band.process_sample(x, None);
        let diff = if x > y { x - y } else { y - x };
        if diff > max_diff {
            max_diff = diff;
        }
        idx += 1;
    }

    let meter = band.meter_reading();
    assert!(meter.active);
    assert!(meter.dynamic_gain_db == 0.0);
    assert!(meter.total_gain_db == 0.0);
    assert!(max_diff < 1.0e-5);
}

#[test]
fn test_above_threshold_dynamic_cut_attenuation() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::new_peaking(1_000.0, 1.5, -24.0);
    cfg.ratio = 8.0;
    cfg.knee_db = 4.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 50.0;
    cfg.min_dynamic_gain_db = -10.0;
    cfg.coeff_smooth_ms = 1.0;

    let mut band = match DynamicEqBand::new(cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let total_len = 4_800;
    let mut input_tail = [0.0f32; 1_024];
    let mut output_tail = [0.0f32; 1_024];
    let mut idx = 0;
    while idx < total_len {
        let x = synth_sine_sample(1_000.0, sr, idx, 0.8);
        let y = band.process_sample(x, None);
        if idx >= total_len - 1_024 {
            let slot = idx - (total_len - 1_024);
            input_tail[slot] = x;
            output_tail[slot] = y;
        }
        idx += 1;
    }

    let in_rms = measure_rms(&input_tail);
    let out_rms = measure_rms(&output_tail);
    let meter = band.meter_reading();

    assert!(meter.dynamic_gain_db < -6.0);
    assert!(meter.dynamic_gain_db >= -10.0);
    assert!(out_rms < in_rms * 0.6);
}

#[test]
fn test_external_sidechain_keying_and_bandpass_selectivity() {
    let sr = 48_000.0;
    let mut cfg = DynamicEqBandConfig::new_peaking(2_000.0, 2.0, -20.0);
    cfg.sidechain_source = SidechainSource::External;
    cfg.sidechain_filter_enabled = true;
    cfg.sidechain_freq_hz = 2_000.0;
    cfg.sidechain_q = 4.0;
    cfg.attack_ms = 1.5;
    cfg.release_ms = 40.0;
    cfg.ratio = 10.0;
    cfg.knee_db = 2.0;
    cfg.min_dynamic_gain_db = -12.0;

    let mut band = match DynamicEqBand::new(cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut idx = 0;
    while idx < 3_600 {
        let main_sig = synth_sine_sample(2_000.0, sr, idx, 0.03);
        let off_band_sc = synth_sine_sample(120.0, sr, idx, 0.9);
        let _ = band.process_sample(main_sig, Some(off_band_sc));
        idx += 1;
    }
    let off_band_gain = band.meter_reading().dynamic_gain_db;
    assert!(off_band_gain > -0.5);

    band.reset();
    let mut in_buf = [0.0f32; 1_024];
    let mut out_buf = [0.0f32; 1_024];
    let mut i = 0;
    while i < 4_800 {
        let main_sig = synth_sine_sample(2_000.0, sr, i, 0.03);
        let on_band_sc = synth_sine_sample(2_000.0, sr, i, 0.85);
        let y = band.process_sample(main_sig, Some(on_band_sc));
        if i >= 4_800 - 1_024 {
            let slot = i - (4_800 - 1_024);
            in_buf[slot] = main_sig;
            out_buf[slot] = y;
        }
        i += 1;
    }

    let meter = band.meter_reading();
    assert!(meter.dynamic_gain_db < -8.0);
    assert!(measure_rms(&out_buf) < measure_rms(&in_buf) * 0.5);
}

#[test]
fn test_expand_boost_and_bidirectional_clamping() {
    let sr = 48_000.0;
    let mut boost_cfg = DynamicEqBandConfig::new_peaking(1_200.0, 1.2, -24.0);
    boost_cfg.dynamic_mode = DynamicMode::ExpandBoost;
    boost_cfg.ratio = 6.0;
    boost_cfg.knee_db = 6.0;
    boost_cfg.max_dynamic_gain_db = 8.0;
    boost_cfg.attack_ms = 2.0;
    boost_cfg.release_ms = 40.0;

    let mut boost_band = match DynamicEqBand::new(boost_cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut idx = 0;
    while idx < 3_600 {
        let x = synth_sine_sample(1_200.0, sr, idx, 0.9);
        let _ = boost_band.process_sample(x, None);
        idx += 1;
    }
    let boost_meter = boost_band.meter_reading();
    assert!(boost_meter.dynamic_gain_db > 5.0);
    assert!(boost_meter.dynamic_gain_db <= 8.0);

    let mut bi_cfg = DynamicEqBandConfig::new_peaking(1_000.0, 1.2, -12.0);
    bi_cfg.dynamic_mode = DynamicMode::Bidirectional;
    bi_cfg.lower_threshold_db = -30.0;
    bi_cfg.noise_floor_db = -72.0;
    bi_cfg.ratio = 4.0;
    bi_cfg.knee_db = 4.0;
    bi_cfg.min_dynamic_gain_db = -9.0;
    bi_cfg.max_dynamic_gain_db = 6.0;
    bi_cfg.attack_ms = 2.0;
    bi_cfg.release_ms = 30.0;

    let mut bi_band = match DynamicEqBand::new(bi_cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut k = 0;
    while k < 4_800 {
        let quiet = synth_sine_sample(1_000.0, sr, k, 0.005);
        let _ = bi_band.process_sample(quiet, None);
        k += 1;
    }
    let quiet_gain = bi_band.meter_reading().dynamic_gain_db;
    assert!(quiet_gain > 2.0);
    assert!(quiet_gain <= 6.0);

    let mut m = 0;
    while m < 4_800 {
        let loud = synth_sine_sample(1_000.0, sr, m, 0.85);
        let _ = bi_band.process_sample(loud, None);
        m += 1;
    }
    let loud_gain = bi_band.meter_reading().dynamic_gain_db;
    assert!(loud_gain < -4.0);
    assert!(loud_gain >= -9.0);
}

#[test]
fn test_multiband_four_band_cascade_and_meter_snapshot() {
    let sr = 48_000.0;
    let mut b0 = DynamicEqBandConfig::new_peaking(120.0, 0.9, -22.0);
    b0.shape = FilterShape::LowShelf;
    b0.attack_ms = 3.0;
    b0.release_ms = 60.0;
    b0.min_dynamic_gain_db = -9.0;

    let mut b1 = DynamicEqBandConfig::new_peaking(800.0, 1.8, -18.0);
    b1.shape = FilterShape::Peaking;
    b1.attack_ms = 2.0;
    b1.release_ms = 50.0;

    let mut b2 = DynamicEqBandConfig::new_peaking(3_200.0, 2.0, -24.0);
    b2.shape = FilterShape::Peaking;
    b2.dynamic_mode = DynamicMode::ExpandBoost;
    b2.max_dynamic_gain_db = 6.0;
    b2.attack_ms = 2.0;
    b2.release_ms = 50.0;

    let mut b3 = DynamicEqBandConfig::new_peaking(9_000.0, 0.8, -20.0);
    b3.shape = FilterShape::HighShelf;
    b3.attack_ms = 2.0;
    b3.release_ms = 50.0;

    let configs = [b0, b1, b2, b3];
    let mut chain = match DynamicEqChain::new(&configs, sr) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "多频段链初始化失败: {}", e.message());
            return;
        }
    };
    assert_eq!(chain.band_count(), max_band_count());

    let mut block = [0.0f32; 2_048];
    let mut i = 0;
    while i < block.len() {
        let low = synth_sine_sample(120.0, sr, i, 0.45);
        let high_mid = synth_sine_sample(3_200.0, sr, i, 0.35);
        block[i] = low + high_mid;
        i += 1;
    }

    let status = chain.process_block(&mut block, None);
    assert!(status.is_ok());

    let mut j = 0;
    while j < block.len() {
        assert!(block[j].is_finite());
        j += 1;
    }

    let snap = chain.meter_snapshot();
    assert_eq!(snap.band_count, 4);
    assert!(snap.peak_gain_reduction_db < -1.0);
    assert!(snap.peak_gain_boost_db > 1.0);
}

#[test]
fn test_control_rate_smoothing_and_rms_vs_peak_detector() {
    let sr = 48_000.0;
    let mut peak_cfg = DynamicEqBandConfig::new_peaking(1_000.0, 1.5, -30.0);
    peak_cfg.detector_mode = DetectorMode::Peak;
    peak_cfg.attack_ms = 1.0;
    peak_cfg.release_ms = 120.0;
    peak_cfg.update_rate = CoeffUpdateRate::PerSample;
    peak_cfg.coeff_smooth_ms = 1.5;

    let mut rms_cfg = peak_cfg;
    rms_cfg.detector_mode = DetectorMode::Rms;
    rms_cfg.update_rate = CoeffUpdateRate::ControlRate(16);
    rms_cfg.coeff_smooth_ms = 3.0;

    let mut peak_band = match DynamicEqBand::new(peak_cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "峰值检波器初始化失败: {}", e.message());
            return;
        }
    };
    let mut rms_band = match DynamicEqBand::new(rms_cfg, sr) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "均方根检波器初始化失败: {}", e.message());
            return;
        }
    };

    let mut idx = 0;
    while idx < 6_000 {
        let x = synth_sine_sample(1_000.0, sr, idx, 0.5);
        let y_peak = peak_band.process_sample(x, None);
        let y_rms = rms_band.process_sample(x, None);
        assert!(y_peak.is_finite());
        assert!(y_rms.is_finite());
        idx += 1;
    }

    let peak_level = peak_band.meter_reading().detector_level_db;
    let rms_level = rms_band.meter_reading().detector_level_db;
    let level_diff = peak_level - rms_level;
    assert!(level_diff > 1.5);
    assert!(level_diff < 4.5);
}

#[test]
fn test_invalid_parameter_errors_in_chinese() {
    let base = DynamicEqBandConfig::new_peaking(1_000.0, 1.0, -18.0);

    let err_sr = DynamicEqBand::new(base, 0.0);
    assert_eq!(err_sr.err(), Some(DynamicEqError::InvalidSampleRate));

    let mut bad_freq = base;
    bad_freq.center_freq_hz = 24_000.0;
    assert_eq!(
        DynamicEqBand::new(bad_freq, 48_000.0).err(),
        Some(DynamicEqError::InvalidCenterFrequency)
    );

    let mut bad_q = base;
    bad_q.q = f64::NAN;
    assert_eq!(
        DynamicEqBand::new(bad_q, 48_000.0).err(),
        Some(DynamicEqError::InvalidQFactor)
    );

    let mut bad_ratio = base;
    bad_ratio.ratio = 0.5;
    assert_eq!(
        DynamicEqBand::new(bad_ratio, 48_000.0).err(),
        Some(DynamicEqError::InvalidRatio)
    );

    let mut bad_range = base;
    bad_range.min_dynamic_gain_db = 2.0;
    assert_eq!(
        DynamicEqBand::new(bad_range, 48_000.0).err(),
        Some(DynamicEqError::InvalidDynamicRange)
    );

    let mut bad_interval = base;
    bad_interval.update_rate = CoeffUpdateRate::ControlRate(0);
    assert_eq!(
        DynamicEqBand::new(bad_interval, 48_000.0).err(),
        Some(DynamicEqError::InvalidControlInterval)
    );

    let five_bands = [base, base, base, base, base];
    assert_eq!(
        DynamicEqChain::new(&five_bands, 48_000.0).err(),
        Some(DynamicEqError::InvalidBandCount)
    );

    let mut chain = match DynamicEqChain::new(&[base], 48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "链初始化失败: {}", e.message());
            return;
        }
    };
    let mut main_buf = [0.0f32; 16];
    let short_sc = [0.0f32; 8];
    assert_eq!(
        chain.process_block(&mut main_buf, Some(&short_sc)),
        Err(DynamicEqError::SidechainLengthMismatch)
    );
    assert_eq!(
        chain.band_meter(3).err(),
        Some(DynamicEqError::InvalidBandIndex)
    );

    let all_errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::InvalidCenterFrequency,
        DynamicEqError::InvalidSidechainFrequency,
        DynamicEqError::InvalidQFactor,
        DynamicEqError::InvalidSidechainQFactor,
        DynamicEqError::InvalidThreshold,
        DynamicEqError::InvalidLowerThreshold,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidKneeWidth,
        DynamicEqError::InvalidAttackTime,
        DynamicEqError::InvalidReleaseTime,
        DynamicEqError::InvalidDynamicRange,
        DynamicEqError::InvalidStaticGain,
        DynamicEqError::InvalidControlInterval,
        DynamicEqError::InvalidSmoothingTime,
        DynamicEqError::InvalidBandCount,
        DynamicEqError::InvalidBandIndex,
        DynamicEqError::SidechainLengthMismatch,
    ];
    let mut e_idx = 0;
    while e_idx < all_errors.len() {
        let msg = all_errors[e_idx].message();
        assert!(!msg.is_empty());
        assert!(msg.is_ascii() == false);
        e_idx += 1;
    }
}
