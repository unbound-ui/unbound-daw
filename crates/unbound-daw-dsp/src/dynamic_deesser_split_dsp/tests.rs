use super::{
    DeEsserConfig, DeEsserError, DeEsserMode, DetectorFilterMode, DynamicDeEsserSplit, KneeMode,
    ListenMode, math,
};

fn sine_sample(sample_rate_hz: f32, freq_hz: f32, index: usize, amplitude: f32) -> f32 {
    let phase =
        core::f64::consts::TAU * (freq_hz as f64) * (index as f64) / (sample_rate_hz as f64);
    let (s, _) = math::sin_cos_f64(phase);
    (s as f32) * amplitude
}

fn rms_energy(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut idx = 0usize;
    while idx < buf.len() {
        let v = buf[idx] as f64;
        sum += v * v;
        idx += 1;
    }
    math::sqrt_f64(sum / (buf.len() as f64)) as f32
}

#[test]
fn pure_core_math_accuracy() {
    let sqrt_err = math::fabs_f64(math::sqrt_f64(2.0) - core::f64::consts::SQRT_2);
    assert!(sqrt_err < 1.0e-12);
    let ln_err = math::fabs_f64(math::ln_f64(core::f64::consts::E) - 1.0);
    assert!(ln_err < 1.0e-10);
    let exp_err = math::fabs_f64(math::exp_f64(1.0) - core::f64::consts::E);
    assert!(exp_err < 1.0e-8);
    let db_round = math::lin_to_db(math::db_to_lin(-18.0), 1.0e-7, -140.0);
    assert!(math::fabs_f64(db_round + 18.0) < 1.0e-6);
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_messages() {
    let Ok(base) = DeEsserConfig::vocal_sibilance_preset(48_000.0) else {
        assert!(false);
        return;
    };

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    let err = bad.validate();
    assert_eq!(err, Err(DeEsserError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.message().contains("采样率"));
    }

    bad = base;
    bad.target_freq_hz = 30_000.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidFrequency));

    bad = base;
    bad.q = 0.1;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidQ));

    bad = base;
    bad.lookahead_samples = 512;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidLookaheadSamples));

    bad = base;
    bad.stereo_link = 1.5;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidStereoLink));

    bad = base;
    bad.formant_sensitivity = -0.2;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidFormantSensitivity));
}

#[test]
fn split_band_attenuates_sibilance_and_preserves_low_vocal_body() {
    let sr = 48_000.0;
    let Ok(mut config) = DeEsserConfig::vocal_sibilance_preset(sr) else {
        assert!(false);
        return;
    };
    config.threshold_db = -26.0;
    config.max_reduction_db = 16.0;
    config.ratio = 10.0;
    config.mode = DeEsserMode::SplitBand;
    config.detector_mode = DetectorFilterMode::DualFormant;
    config.knee_mode = KneeMode::Hard;

    let Ok(mut deesser) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };

    let mut low_buf = [0.0_f32; 2048];
    let mut i = 0usize;
    while i < low_buf.len() {
        low_buf[i] = sine_sample(sr, 320.0, i, 0.35);
        i += 1;
    }
    let low_in_rms = rms_energy(&low_buf[1024..]);
    assert!(deesser.process_block_mono(&mut low_buf).is_ok());
    let low_out_rms = rms_energy(&low_buf[1024..]);
    assert!(low_out_rms > low_in_rms * 0.85);
    assert!(!deesser.telemetry().sibilance_triggered);

    deesser.reset();
    let mut sib_buf = [0.0_f32; 2048];
    i = 0;
    while i < sib_buf.len() {
        sib_buf[i] = sine_sample(sr, 6_800.0, i, 0.45);
        i += 1;
    }
    let sib_in_rms = rms_energy(&sib_buf[1024..]);
    assert!(deesser.process_block_mono(&mut sib_buf).is_ok());
    let sib_out_rms = rms_energy(&sib_buf[1024..]);
    assert!(sib_out_rms < sib_in_rms * 0.6);
    assert!(deesser.telemetry().sibilance_triggered);
    assert!(deesser.telemetry().peak_reduction_db > 4.0);
}

#[test]
fn wideband_and_dynamic_bell_modes_reduce_harsh_tone() {
    let sr = 48_000.0;
    let Ok(mut config) = DeEsserConfig::broadcast_harshness_preset(sr) else {
        assert!(false);
        return;
    };
    config.threshold_db = -28.0;
    config.max_reduction_db = 14.0;
    config.mode = DeEsserMode::Wideband;

    let Ok(mut wb) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };
    let mut buf = [0.0_f32; 2048];
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = sine_sample(sr, 4_600.0, i, 0.5);
        i += 1;
    }
    let in_rms = rms_energy(&buf[1024..]);
    assert!(wb.process_block_mono(&mut buf).is_ok());
    let out_rms = rms_energy(&buf[1024..]);
    assert!(out_rms < in_rms * 0.55);

    config.mode = DeEsserMode::DynamicBell;
    let Ok(mut bell) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };
    i = 0;
    while i < buf.len() {
        buf[i] = sine_sample(sr, 4_600.0, i, 0.5);
        i += 1;
    }
    assert!(bell.process_block_mono(&mut buf).is_ok());
    let bell_out_rms = rms_energy(&buf[1024..]);
    assert!(bell_out_rms < in_rms * 0.65);
}

#[test]
fn detector_delta_and_sidechain_listen_modes_produce_signal() {
    let sr = 48_000.0;
    let Ok(mut config) = DeEsserConfig::vocal_sibilance_preset(sr) else {
        assert!(false);
        return;
    };
    config.threshold_db = -30.0;
    config.listen_mode = ListenMode::DetectorDelta;
    let Ok(mut delta_proc) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };

    let mut buf = [0.0_f32; 1536];
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = sine_sample(sr, 6_800.0, i, 0.45);
        i += 1;
    }
    assert!(delta_proc.process_block_mono(&mut buf).is_ok());
    assert!(rms_energy(&buf[768..]) > 0.05);

    config.listen_mode = ListenMode::Sidechain;
    let Ok(mut sc_proc) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };
    i = 0;
    while i < buf.len() {
        buf[i] = sine_sample(sr, 6_800.0, i, 0.45);
        i += 1;
    }
    assert!(sc_proc.process_block_mono(&mut buf).is_ok());
    assert!(rms_energy(&buf[768..]) > 0.05);
}

#[test]
fn stereo_link_and_error_guards() {
    let sr = 48_000.0;
    let Ok(mut config) = DeEsserConfig::vocal_sibilance_preset(sr) else {
        assert!(false);
        return;
    };
    config.stereo_link = 1.0;
    config.threshold_db = -28.0;
    let Ok(mut deesser) = DynamicDeEsserSplit::new(config) else {
        assert!(false);
        return;
    };

    let mut left = [0.0_f32; 1536];
    let mut right = [0.0_f32; 1536];
    let mut i = 0usize;
    while i < left.len() {
        left[i] = sine_sample(sr, 6_800.0, i, 0.45);
        right[i] = sine_sample(sr, 6_800.0, i, 0.08);
        i += 1;
    }
    let right_in_rms = rms_energy(&right[1024..]);
    assert!(deesser.process_block_stereo(&mut left, &mut right).is_ok());
    let right_out_rms = rms_energy(&right[1024..]);
    assert!(right_out_rms < right_in_rms * 0.7);

    let mut short_r = [0.0_f32; 8];
    assert_eq!(
        deesser.process_block_stereo(&mut left, &mut short_r),
        Err(DeEsserError::ChannelCountMismatch)
    );

    let mut nan_buf = [0.1_f32, f32::NAN, 0.2_f32];
    assert_eq!(
        deesser.process_block_mono(&mut nan_buf),
        Err(DeEsserError::NonFiniteInput)
    );
}
