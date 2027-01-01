use super::{
    DetectorMode, DynamicBellError, DynamicBellParams, DynamicBellPreset,
    DynamicBellSidechainProcessor, DynamicMode, RbjBiquadCoeffs, SidechainSource, StereoMode,
    compute_dynamic_gain_db, db_to_linear, linear_to_db, sin_cos_f64,
};

fn sine_sample(sample_rate_hz: f64, freq_hz: f64, index: usize, amplitude: f64) -> f64 {
    let omega = 6.28318530717958647692 * freq_hz / sample_rate_hz;
    let (s, _) = sin_cos_f64(omega * (index as f64));
    s * amplitude
}

#[test]
fn test_math_and_rbj_frequency_response() {
    let sr = 48000.0;
    let (s0, c0) = sin_cos_f64(0.0);
    assert!((s0 - 0.0).abs() < 1.0e-12);
    assert!((c0 - 1.0).abs() < 1.0e-12);

    let gain = db_to_linear(6.0);
    let back_db = linear_to_db(gain);
    assert!((back_db - 6.0).abs() < 1.0e-4);

    let bell_boost = RbjBiquadCoeffs::peaking_eq(sr, 2000.0, 2.0, 9.0);
    let at_center = bell_boost.magnitude_response_db(sr, 2000.0);
    let at_low = bell_boost.magnitude_response_db(sr, 40.0);
    assert!((at_center - 9.0).abs() < 0.05);
    assert!(at_low.abs() < 0.1);

    let bp = RbjBiquadCoeffs::bandpass_constant_peak(sr, 3000.0, 4.0);
    let bp_center = bp.magnitude_response_db(sr, 3000.0);
    let bp_far = bp.magnitude_response_db(sr, 120.0);
    assert!(bp_center.abs() < 0.05);
    assert!(bp_far < -20.0);
}

#[test]
fn test_validation_and_chinese_errors() {
    let mut p = DynamicBellParams::default();
    p.sample_rate_hz = 100.0;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidSampleRate));
    assert!(
        DynamicBellError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    p = DynamicBellParams::default();
    p.center_freq_hz = 30000.0;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidCenterFrequency));

    p = DynamicBellParams::default();
    p.min_gain_db = 2.0;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidGainClampBounds));

    p = DynamicBellParams::default();
    p.ratio = 0.5;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidRatio));

    p = DynamicBellParams::default();
    p.sidechain_q = 0.1;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidSidechainQ));

    p = DynamicBellParams::default();
    p.mix = 1.5;
    assert_eq!(p.validate(), Err(DynamicBellError::InvalidMix));

    assert_eq!(DynamicMode::Compress.label_zh(), "动态衰减压缩");
    assert_eq!(DetectorMode::Hybrid.label_zh(), "峰值均方根混合检测");
    assert_eq!(SidechainSource::External.label_zh(), "外部独立侧链");
    assert_eq!(StereoMode::MidOnly.label_zh(), "仅中置声道");
    assert_eq!(
        DynamicBellPreset::VocalDeHarsh.label_zh(),
        "人声刺耳频段柔化"
    );
}

#[test]
fn test_dynamic_gain_computer_compress_expand_and_clamp() {
    let comp_below = compute_dynamic_gain_db(-30.0, -18.0, 4.0, 0.0, -12.0, DynamicMode::Compress);
    assert_eq!(comp_below, 0.0);

    let comp_above = compute_dynamic_gain_db(-6.0, -18.0, 4.0, 0.0, -12.0, DynamicMode::Compress);
    assert!((comp_above - (-9.0)).abs() < 1.0e-6);

    let comp_clamped = compute_dynamic_gain_db(10.0, -18.0, 10.0, 0.0, -8.0, DynamicMode::Compress);
    assert_eq!(comp_clamped, -8.0);

    let exp_above = compute_dynamic_gain_db(-6.0, -18.0, 4.0, 0.0, 6.0, DynamicMode::Expand);
    assert_eq!(exp_above, 6.0);

    let bidir_neg =
        compute_dynamic_gain_db(-6.0, -18.0, 4.0, 6.0, -10.0, DynamicMode::Bidirectional);
    let bidir_pos =
        compute_dynamic_gain_db(-6.0, -18.0, 4.0, 6.0, 10.0, DynamicMode::Bidirectional);
    assert!(bidir_neg < -5.0 && bidir_neg >= -10.0);
    assert!(bidir_pos > 5.0 && bidir_pos <= 10.0);
}

#[test]
fn test_external_sidechain_bandpass_triggers_compression() {
    let sr = 48000.0;
    let mut params = DynamicBellParams::from_preset(DynamicBellPreset::VocalDeHarsh, sr);
    params.sidechain_source = SidechainSource::External;
    params.threshold_db = -20.0;
    params.ratio = 6.0;
    params.dynamic_range_db = -12.0;
    params.attack_ms = 2.0;
    params.release_ms = 80.0;

    let proc_res = DynamicBellSidechainProcessor::new(params);
    assert!(proc_res.is_ok());
    let Ok(mut proc_inband) = proc_res else {
        return;
    };
    let Ok(mut proc_outband) = DynamicBellSidechainProcessor::new(params) else {
        return;
    };

    let frames = 2400;
    let mut i = 0;
    while i < frames {
        let audio = sine_sample(sr, 3200.0, i, 0.2);
        let sc_in = sine_sample(sr, 3400.0, i, 0.8);
        let sc_out = sine_sample(sr, 120.0, i, 0.8);
        let _ = proc_inband.process_sample_stereo(audio, audio, sc_in, sc_in);
        let _ = proc_outband.process_sample_stereo(audio, audio, sc_out, sc_out);
        i += 1;
    }

    let t_in = proc_inband.telemetry();
    let t_out = proc_outband.telemetry();
    assert!(t_in.dynamic_gain_db_l < -4.0);
    assert!(t_in.detector_level_db_l > t_out.detector_level_db_l + 15.0);
    assert!(t_out.dynamic_gain_db_l.abs() < 0.1);
}

#[test]
fn test_stereo_modes_and_reset_determinism() {
    let sr = 48000.0;
    let mut params = DynamicBellParams::from_preset(DynamicBellPreset::SnarePresenceLift, sr);
    params.stereo_mode = StereoMode::DualMono;
    params.stereo_link = 0.0;
    params.dynamic_mode = DynamicMode::Expand;

    let Ok(mut proc_dual) = DynamicBellSidechainProcessor::new(params) else {
        return;
    };
    assert_eq!(proc_dual.latency_samples(), 0);

    let mut left_buf = [0.0_f64; 512];
    let mut right_buf = [0.0_f64; 512];
    let mut idx = 0;
    while idx < left_buf.len() {
        left_buf[idx] = sine_sample(sr, 2600.0, idx, 0.8);
        right_buf[idx] = sine_sample(sr, 2600.0, idx, 0.005);
        idx += 1;
    }
    let processed = proc_dual.process_block_internal_stereo(&mut left_buf, &mut right_buf);
    assert_eq!(processed, 512);
    let tel = proc_dual.telemetry();
    assert!(tel.dynamic_gain_db_l > 0.5);
    assert!(tel.dynamic_gain_db_r < tel.dynamic_gain_db_l);

    let digest_before_reset = proc_dual.state_digest();
    proc_dual.reset();
    let mut idx2 = 0;
    while idx2 < left_buf.len() {
        left_buf[idx2] = sine_sample(sr, 2600.0, idx2, 0.8);
        right_buf[idx2] = sine_sample(sr, 2600.0, idx2, 0.005);
        idx2 += 1;
    }
    let _ = proc_dual.process_block_internal_stereo(&mut left_buf, &mut right_buf);
    assert_eq!(proc_dual.state_digest(), digest_before_reset);
}

#[test]
fn test_bypass_and_nan_inf_sanitization() {
    let sr = 48000.0;
    let mut params = DynamicBellParams::from_preset(DynamicBellPreset::KickBoomControl, sr);
    params.bypass = true;
    let Ok(mut processor) = DynamicBellSidechainProcessor::new(params) else {
        return;
    };
    processor.snap_smoothing();

    let (yl, yr) = processor.process_sample_stereo(0.25, -0.25, 0.25, -0.25);
    assert!((yl - 0.25).abs() < 1.0e-12);
    assert!((yr + 0.25).abs() < 1.0e-12);

    let (nl, nr) =
        processor.process_sample_stereo(f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN);
    assert!(nl.is_finite() && nr.is_finite());
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
}

#[test]
fn test_all_presets_validate_and_apply() {
    let presets = [
        DynamicBellPreset::FlatNeutral,
        DynamicBellPreset::VocalDeHarsh,
        DynamicBellPreset::KickBoomControl,
        DynamicBellPreset::SnarePresenceLift,
        DynamicBellPreset::GuitarPalmMuteTame,
        DynamicBellPreset::MasterSibilanceTame,
    ];
    let Ok(mut processor) = DynamicBellSidechainProcessor::new(DynamicBellParams::default()) else {
        return;
    };
    let mut i = 0;
    while i < presets.len() {
        assert!(processor.apply_preset(presets[i]).is_ok());
        assert!(processor.params().validate().is_ok());
        i += 1;
    }
}
