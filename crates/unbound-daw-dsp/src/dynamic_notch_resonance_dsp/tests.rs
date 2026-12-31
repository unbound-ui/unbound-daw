use super::*;

const TEST_FS: f64 = 48_000.0;

fn rms_db(samples: &[f64]) -> f64 {
    let mut sum = 0.0;
    let mut i = 0;
    while i < samples.len() {
        sum += samples[i] * samples[i];
        i += 1;
    }
    let mean = if samples.is_empty() {
        0.0
    } else {
        sum / (samples.len() as f64)
    };
    LN_TO_DB_FACTOR * 0.5 * ln_f64(max_f64(mean, MIN_LINEAR_LEVEL * MIN_LINEAR_LEVEL))
}

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, frame: usize, amp: f64) -> f64 {
    let phase = TAU * freq_hz * (frame as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    s * amp
}

fn single_band_dsp(band: DynamicNotchBandConfig) -> DynamicNotchResonanceDsp {
    let mut bands = [DynamicNotchBandConfig::default(); MAX_BANDS];
    bands[0] = band;
    let config = DynamicNotchConfig {
        sample_rate_hz: TEST_FS,
        channels: 2,
        band_count: 1,
        global_bypass: false,
        listen_mode: ListenMode::Normal,
        dry_wet: 1.0,
        output_trim_db: 0.0,
        bands,
    };
    match DynamicNotchResonanceDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "创建测试 DSP 失败: {}", err.message());
            loop {}
        }
    }
}

#[test]
fn validation_rejects_invalid_params_with_chinese_errors() {
    let mut cfg = DynamicNotchConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = DynamicNotchResonanceDsp::new(cfg);
    assert_eq!(err.err(), Some(DynamicNotchError::InvalidSampleRate));
    assert!(
        DynamicNotchError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut cfg_freq = DynamicNotchConfig::default();
    cfg_freq.bands[0].freq_hz = TEST_FS * 0.5;
    assert_eq!(
        DynamicNotchResonanceDsp::new(cfg_freq).err(),
        Some(DynamicNotchError::InvalidFrequency)
    );

    let mut cfg_q = DynamicNotchConfig::default();
    cfg_q.bands[0].base_q = 12.0;
    cfg_q.bands[0].max_q = 4.0;
    assert_eq!(
        DynamicNotchResonanceDsp::new(cfg_q).err(),
        Some(DynamicNotchError::InvalidMaxQ)
    );

    let mut cfg_ch = DynamicNotchConfig::default();
    cfg_ch.channels = 4;
    assert_eq!(
        DynamicNotchResonanceDsp::new(cfg_ch).err(),
        Some(DynamicNotchError::InvalidChannelCount)
    );
}

#[test]
fn suppresses_loud_resonance_and_links_q_narrower() {
    let band = DynamicNotchBandConfig {
        enabled: true,
        freq_hz: 1_000.0,
        base_q: 3.0,
        max_q: 24.0,
        q_link_strength: 1.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_db: 2.0,
        max_cut_db: 18.0,
        attack_ms: 1.0,
        release_ms: 60.0,
    };
    let mut dsp = single_band_dsp(band);
    let mut input = [0.0f64; 2_400];
    let mut output = [0.0f64; 2_400];
    let mut i = 0;
    while i < input.len() {
        let s = sine_sample(1_000.0, TEST_FS, i, 0.8);
        input[i] = s;
        output[i] = dsp.process_sample_mono(s);
        i += 1;
    }
    let in_db = rms_db(&input[1_200..]);
    let out_db = rms_db(&output[1_200..]);
    assert!(
        in_db - out_db > 10.0,
        "共振衰减不足: in={in_db}, out={out_db}"
    );
    let tel = dsp.telemetry();
    assert!(tel.peak_reduction_db > 10.0);
    assert!(
        tel.bands[0].effective_q > 12.0,
        "Q 值未随衰减加深而收窄: {}",
        tel.bands[0].effective_q
    );
}

#[test]
fn preserves_distant_frequency_and_below_threshold_signal() {
    let band = DynamicNotchBandConfig {
        enabled: true,
        freq_hz: 2_000.0,
        base_q: 8.0,
        max_q: 32.0,
        q_link_strength: 1.0,
        threshold_db: -18.0,
        ratio: 6.0,
        knee_db: 4.0,
        max_cut_db: 18.0,
        attack_ms: 1.0,
        release_ms: 50.0,
    };
    let mut dsp = single_band_dsp(band);
    let mut input = [0.0f64; 2_000];
    let mut output = [0.0f64; 2_000];
    let mut i = 0;
    while i < input.len() {
        let s = sine_sample(200.0, TEST_FS, i, 0.5);
        input[i] = s;
        output[i] = dsp.process_sample_mono(s);
        i += 1;
    }
    let diff = abs_f64(rms_db(&input[1_000..]) - rms_db(&output[1_000..]));
    assert!(diff < 0.25, "远端频段被误衰减: diff={diff}");
    assert!(dsp.telemetry().peak_reduction_db < 0.1);
}

#[test]
fn stereo_link_and_listen_modes_behave_consistently() {
    let band = DynamicNotchBandConfig {
        enabled: true,
        freq_hz: 1_500.0,
        base_q: 5.0,
        max_q: 25.0,
        q_link_strength: 0.9,
        threshold_db: -30.0,
        ratio: 6.0,
        knee_db: 4.0,
        max_cut_db: 16.0,
        attack_ms: 1.0,
        release_ms: 80.0,
    };
    let mut dsp_normal = single_band_dsp(band);
    let mut dsp_delta = single_band_dsp(band);
    dsp_delta.set_listen_mode(ListenMode::RemovedDelta);

    let mut i = 0;
    while i < 1_500 {
        let l = sine_sample(1_500.0, TEST_FS, i, 0.7);
        let r = 0.0;
        let (nl, nr) = dsp_normal.process_sample_stereo(l, r);
        let (dl, dr) = dsp_delta.process_sample_stereo(l, r);
        assert!(abs_f64((nl + dl) - l) < 1.0e-9);
        assert!(abs_f64((nr + dr) - r) < 1.0e-9);
        i += 1;
    }
    assert_eq!(ListenMode::Normal.label_zh(), "正常输出");
    assert_eq!(ListenMode::RemovedDelta.label_zh(), "差值监听");
    assert_eq!(ListenMode::DetectorBand.label_zh(), "检测频带");
}

#[test]
fn bypass_and_non_finite_sanitization_are_safe() {
    let mut dsp = match DynamicNotchResonanceDsp::with_default_config(TEST_FS) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "初始化失败: {}", err.message());
            loop {}
        }
    };
    dsp.set_global_bypass(true);
    let bypassed = dsp.process_sample_mono(0.42);
    assert!(abs_f64(bypassed - 0.42) < 1.0e-12);

    dsp.set_global_bypass(false);
    let mut left = [0.2f64, f64::NAN, f64::INFINITY];
    let mut right = [0.2f64, 0.1, -0.1];
    assert_eq!(
        dsp.process_block_checked_stereo(&mut left, &mut right)
            .err(),
        Some(DynamicNotchError::NonFiniteInput)
    );
    dsp.process_block_stereo(&mut left, &mut right);
    let mut i = 0;
    while i < left.len() {
        assert!(left[i].is_finite() && right[i].is_finite());
        i += 1;
    }
}

#[test]
fn magnitude_estimate_reflects_center_notch_depth() {
    let band = DynamicNotchBandConfig {
        enabled: true,
        freq_hz: 1_000.0,
        base_q: 4.0,
        max_q: 24.0,
        q_link_strength: 1.0,
        threshold_db: -30.0,
        ratio: 10.0,
        knee_db: 2.0,
        max_cut_db: 18.0,
        attack_ms: 0.5,
        release_ms: 50.0,
    };
    let mut dsp = single_band_dsp(band);
    let mut i = 0;
    while i < 2_000 {
        let s = sine_sample(1_000.0, TEST_FS, i, 0.9);
        let _ = dsp.process_sample_mono(s);
        i += 1;
    }
    let at_center = match dsp.estimate_band_magnitude_db(0, 1_000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "频响估计失败: {}", err.message());
            0.0
        }
    };
    let far_away = match dsp.estimate_band_magnitude_db(0, 200.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "频响估计失败: {}", err.message());
            0.0
        }
    };
    assert!(at_center < -10.0, "中心频点陷波深度不足: {at_center}");
    assert!(abs_f64(far_away) < 0.25, "远端频响偏移过大: {far_away}");
}

#[test]
fn reset_and_f32_block_processing_clear_state() {
    let band = DynamicNotchBandConfig {
        enabled: true,
        freq_hz: 800.0,
        base_q: 4.0,
        max_q: 20.0,
        q_link_strength: 1.0,
        threshold_db: -30.0,
        ratio: 8.0,
        knee_db: 2.0,
        max_cut_db: 15.0,
        attack_ms: 0.5,
        release_ms: 100.0,
    };
    let mut dsp = single_band_dsp(band);
    let mut l = [0.5f32; 512];
    let mut r = [0.5f32; 512];
    let mut i = 0;
    while i < l.len() {
        let s = sine_sample(800.0, TEST_FS, i, 0.6) as f32;
        l[i] = s;
        r[i] = s;
        i += 1;
    }
    dsp.process_block_stereo_f32(&mut l, &mut r);
    assert!(dsp.telemetry().peak_reduction_db > 1.0);
    dsp.reset();
    let after = dsp.telemetry();
    assert_eq!(after.peak_reduction_db, 0.0);
    assert!(abs_f64(after.bands[0].effective_q - band.base_q) < 1.0e-12);
}

#[test]
fn math_helpers_are_accurate_without_std() {
    let (s, c) = sin_cos_f64(PI / 6.0);
    assert!(abs_f64(s - 0.5) < 1.0e-10);
    assert!(abs_f64(c - 0.8660254037844386) < 1.0e-10);
    assert!(abs_f64(db_to_linear(-20.0) - 0.1) < 1.0e-10);
    assert!(abs_f64(linear_to_db(0.1) - (-20.0)) < 1.0e-8);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-12);
}
