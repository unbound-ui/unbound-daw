use super::{
    AutoGainMode, ClipCurveMode, ClipperError, OversampleFactor, SoftClipperConfig, SoftClipperDsp,
    atan_f32, cubic_soft_clip, db_to_linear, linear_to_db, max_oversample_factor, sqrt_f32,
};

fn build_dsp(config: SoftClipperConfig) -> SoftClipperDsp {
    match SoftClipperDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_out_of_range_values() {
    let mut cfg = SoftClipperConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidSampleRate));

    cfg = SoftClipperConfig::default();
    cfg.drive_db = 48.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidDriveDb));

    cfg = SoftClipperConfig::default();
    cfg.ceiling_db = 1.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidCeilingDb));

    cfg = SoftClipperConfig::default();
    cfg.asymmetry = 1.5;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidAsymmetry));

    cfg = SoftClipperConfig::default();
    cfg.bias_dc = -0.8;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidBiasDc));

    cfg = SoftClipperConfig::default();
    cfg.curve_blend = 1.2;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidCurveBlend));

    cfg = SoftClipperConfig::default();
    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidMix));

    cfg = SoftClipperConfig::default();
    cfg.output_trim_db = 30.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidOutputTrimDb));

    cfg = SoftClipperConfig::default();
    cfg.auto_gain_smooth_ms = 2.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidAutoGainSmoothMs));
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    assert!(!ClipperError::InvalidSampleRate.message_zh().is_empty());
    assert!(
        ClipperError::InvalidDriveDb
            .message_zh()
            .contains("驱动增益")
    );
    assert!(
        ClipperError::ChannelBufferMismatch
            .message_zh()
            .contains("左右声道")
    );
    assert!(
        ClipCurveMode::CubicPolynomial
            .label_zh()
            .contains("三次多项式")
    );
    assert!(ClipCurveMode::Arctangent.label_zh().contains("反正切"));
    assert!(ClipCurveMode::HybridBlend.label_zh().contains("混合"));
    assert!(OversampleFactor::X2.label_zh().contains("2倍"));
    assert!(AutoGainMode::RmsMatched.label_zh().contains("均方根"));
    assert_eq!(max_oversample_factor(), 4);
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-4);
    assert!((db_to_linear(6.0) - 1.995_262).abs() < 2.0e-3);
    assert!((linear_to_db(1.0)).abs() < 1.0e-3);
    assert!((linear_to_db(0.5) + 6.020_6).abs() < 2.0e-2);
    assert!((sqrt_f32(9.0) - 3.0).abs() < 1.0e-5);
    assert!((sqrt_f32(2.0) - 1.414_213_5).abs() < 1.0e-5);
    assert!((atan_f32(0.0)).abs() < 1.0e-5);
    assert!((atan_f32(1.0) - core::f32::consts::FRAC_PI_4).abs() < 1.0e-4);
    assert!((atan_f32(100.0) - core::f32::consts::FRAC_PI_2).abs() < 2.0e-2);
    assert!((cubic_soft_clip(0.0)).abs() < 1.0e-6);
    assert!((cubic_soft_clip(2.0) - 1.0).abs() < 1.0e-6);
    assert!((cubic_soft_clip(-2.0) + 1.0).abs() < 1.0e-6);
}

#[test]
fn cubic_and_atan_clippers_bound_output_and_differ() {
    let mut cfg = SoftClipperConfig::default();
    cfg.drive_db = 12.0;
    cfg.ceiling_db = -1.0;
    cfg.oversample_factor = OversampleFactor::X1;
    cfg.auto_gain_mode = AutoGainMode::Off;
    cfg.curve_mode = ClipCurveMode::CubicPolynomial;
    let cubic = build_dsp(cfg);

    cfg.curve_mode = ClipCurveMode::Arctangent;
    let atan = build_dsp(cfg);

    cfg.curve_mode = ClipCurveMode::HybridBlend;
    cfg.curve_blend = 0.5;
    let hybrid = build_dsp(cfg);

    let ceil = db_to_linear(-1.0);
    let y_c = cubic.sample_transfer_curve(0.5);
    let y_a = atan.sample_transfer_curve(0.5);
    let y_h = hybrid.sample_transfer_curve(0.5);
    assert!(y_c.abs() <= ceil + 1.0e-4);
    assert!(y_a.abs() <= ceil + 1.0e-4);
    assert!((y_h - 0.5 * (y_c + y_a)).abs() < 1.0e-5);
    assert!((y_c - y_a).abs() > 1.0e-4);
}

#[test]
fn asymmetry_and_dc_bias_produce_even_harmonic_shift() {
    let mut cfg = SoftClipperConfig::default();
    cfg.drive_db = 6.0;
    cfg.ceiling_db = 0.0;
    cfg.asymmetry = 0.6;
    cfg.bias_dc = 0.15;
    cfg.oversample_factor = OversampleFactor::X1;
    cfg.auto_gain_mode = AutoGainMode::Off;
    let dsp = build_dsp(cfg);

    let pos = dsp.sample_transfer_curve(0.45);
    let neg = dsp.sample_transfer_curve(-0.45);
    assert!((pos + neg).abs() > 0.02);
}

#[test]
fn dc_blocker_attenuates_residual_offset_in_stream() {
    let mut cfg = SoftClipperConfig::default();
    cfg.drive_db = 6.0;
    cfg.asymmetry = 0.8;
    cfg.bias_dc = 0.25;
    cfg.oversample_factor = OversampleFactor::X1;
    cfg.auto_gain_mode = AutoGainMode::Off;
    cfg.dc_blocker_enabled = true;
    let mut dsp = build_dsp(cfg);

    for i in 0..8_000 {
        let phase = (i as f32) * 0.08;
        let x =
            0.6 * (phase - core::f32::consts::PI * ((phase / core::f32::consts::PI) as i32 as f32));
        let out = dsp.process_sample_mono(x);
        assert!(out.is_finite());
    }
    let tel = dsp.telemetry();
    assert!(tel.dc_offset_estimate.abs() < 0.2);
    assert!(tel.even_harmonic_bias_ratio > 0.5);
    assert!(tel.total_samples == 8_000);
}

#[test]
fn oversampling_modes_x1_x2_x4_process_cleanly() {
    for factor in [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ] {
        let mut cfg = SoftClipperConfig::default();
        cfg.oversample_factor = factor;
        cfg.drive_db = 10.0;
        cfg.ceiling_db = -0.5;
        let mut dsp = build_dsp(cfg);
        assert_eq!(dsp.latency_samples(), factor.latency_samples());
        let mut buf = [0.0f32; 256];
        for (idx, s) in buf.iter_mut().enumerate() {
            let t = (idx as f32) / 16.0;
            *s = (t - 8.0) * 0.1;
        }
        dsp.process_block_mono(&mut buf);
        for s in buf {
            assert!(s.is_finite());
        }
        let tel = dsp.telemetry();
        assert_eq!(tel.oversample_factor, factor);
        assert_eq!(tel.total_samples, 256);
        assert!(tel.output_peak_linear > 0.0);
    }
}

#[test]
fn auto_gain_modes_and_stereo_mismatch_error() {
    let mut cfg = SoftClipperConfig::default();
    cfg.drive_db = 14.0;
    cfg.ceiling_db = -2.0;
    cfg.auto_gain_mode = AutoGainMode::PeakMatched;
    let mut dsp = build_dsp(cfg);

    let mut left = [0.3f32; 64];
    let mut right = [0.3f32; 63];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut right),
        Err(ClipperError::ChannelBufferMismatch)
    );

    let mut right_ok = [-0.3f32; 64];
    assert_eq!(dsp.process_block_stereo(&mut left, &mut right_ok), Ok(()));
    assert!(dsp.telemetry().auto_gain_compensation_db.is_finite());
}

#[test]
fn nan_and_infinity_inputs_are_sanitized_without_poisoning() {
    let mut dsp = build_dsp(SoftClipperConfig::default());
    let out1 = dsp.process_sample_mono(f32::NAN);
    let out2 = dsp.process_sample_mono(f32::INFINITY);
    let out3 = dsp.process_sample_mono(f32::NEG_INFINITY);
    assert!(out1.is_finite());
    assert!(out2.is_finite());
    assert!(out3.is_finite());
    dsp.reset();
    assert_eq!(dsp.telemetry().total_samples, 0);
}
