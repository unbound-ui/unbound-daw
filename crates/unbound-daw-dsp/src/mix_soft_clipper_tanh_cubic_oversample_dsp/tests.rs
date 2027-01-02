use super::*;

#[test]
fn test_default_config_valid() {
    let cfg = SoftClipperConfig::default();
    assert!(cfg.validate().is_ok());
    let dsp = MixSoftClipperDsp::new(cfg);
    assert!(dsp.is_ok());
}

#[test]
fn test_config_validation_rejects_invalid_values() {
    let mut cfg = SoftClipperConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidSampleRate));

    cfg = SoftClipperConfig::default();
    cfg.channels = 0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidChannelCount));

    cfg = SoftClipperConfig::default();
    cfg.channels = 16;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidChannelCount));

    cfg = SoftClipperConfig::default();
    cfg.drive_db = 100.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidDriveDb));

    cfg = SoftClipperConfig::default();
    cfg.trim_db = -99.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidTrimDb));

    cfg = SoftClipperConfig::default();
    cfg.threshold = 0.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidThreshold));

    cfg = SoftClipperConfig::default();
    cfg.knee_width = 1.5;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidKneeWidth));

    cfg = SoftClipperConfig::default();
    cfg.ceiling = f64::NAN;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidCeiling));

    cfg = SoftClipperConfig::default();
    cfg.curve_blend = -0.1;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidBlend));

    cfg = SoftClipperConfig::default();
    cfg.bias = 0.9;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidBias));

    cfg = SoftClipperConfig::default();
    cfg.dry_wet = 2.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidDryWet));

    cfg = SoftClipperConfig::default();
    cfg.dc_cutoff_hz = 500.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidDcCutoffHz));
}

#[test]
fn test_error_and_enum_labels_chinese() {
    let errors = [
        SoftClipperError::InvalidSampleRate,
        SoftClipperError::InvalidChannelCount,
        SoftClipperError::InvalidDriveDb,
        SoftClipperError::InvalidTrimDb,
        SoftClipperError::InvalidThreshold,
        SoftClipperError::InvalidKneeWidth,
        SoftClipperError::InvalidCeiling,
        SoftClipperError::InvalidBlend,
        SoftClipperError::InvalidBias,
        SoftClipperError::InvalidDryWet,
        SoftClipperError::InvalidDcCutoffHz,
        SoftClipperError::FrameChannelMismatch,
    ];
    for err in errors {
        let label = err.label_zh();
        assert!(!label.is_empty());
        assert!(!label.is_ascii());
    }
    assert!(!ClipCurveMode::Tanh.label_zh().is_ascii());
    assert!(!ClipCurveMode::CubicKnee.label_zh().is_ascii());
    assert!(!ClipCurveMode::HybridBlend.label_zh().is_ascii());
    assert!(!OversampleFactor::X1.label_zh().is_ascii());
    assert!(!OversampleFactor::X2.label_zh().is_ascii());
    assert!(!OversampleFactor::X4.label_zh().is_ascii());
}

#[test]
fn test_tanh_core_symmetry_bounds_monotonicity() {
    assert!((tanh_core(0.0) - 0.0).abs() < 1.0e-12);
    assert!((tanh_core(1.0) - 0.761_594_155_955_764_9).abs() < 1.0e-9);
    assert!((tanh_core(2.0) - 0.964_027_580_075_816_9).abs() < 1.0e-9);
    let mut prev = -1.0;
    let mut i = -50i32;
    while i <= 50 {
        let x = (i as f64) * 0.1;
        let y = tanh_core(x);
        let y_neg = tanh_core(-x);
        assert!((y + y_neg).abs() < 1.0e-11);
        assert!(y >= -1.0 && y <= 1.0);
        assert!(y >= prev);
        prev = y;
        i += 1;
    }
}

#[test]
fn test_cubic_knee_linearity_and_ceiling() {
    let threshold = 0.8;
    let knee = 0.2;
    let ceiling = 1.0;
    let y_lin = soft_clip_cubic_knee(0.3, threshold, knee, ceiling);
    assert!((y_lin - 0.3).abs() < 1.0e-12);

    let y_neg = soft_clip_cubic_knee(-0.3, threshold, knee, ceiling);
    assert!((y_neg + 0.3).abs() < 1.0e-12);

    let y_high = soft_clip_cubic_knee(10.0, threshold, knee, ceiling);
    assert!(y_high <= ceiling && y_high > 0.8);

    let y_low = soft_clip_cubic_knee(-10.0, threshold, knee, ceiling);
    assert!(y_low >= -ceiling && y_low < -0.8);
}

#[test]
fn test_dc_offset_suppression_reduces_bias_drift() {
    let mut cfg = SoftClipperConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.channels = 1;
    cfg.mode = ClipCurveMode::Tanh;
    cfg.oversample = OversampleFactor::X1;
    cfg.bias = 0.35;
    cfg.drive_db = 6.0;
    cfg.dc_block_enabled = true;
    cfg.dc_cutoff_hz = 30.0;

    let mut dsp = MixSoftClipperDsp::new(cfg).ok().into_iter().next();
    let mut sum = 0.0;
    let n = 48_000usize;
    if let Some(ref mut proc_dsp) = dsp {
        let mut i = 0usize;
        while i < n {
            let s = proc_dsp.process_sample(0, 0.0);
            if i >= 24_000 {
                sum += s;
            }
            i += 1;
        }
        let avg_dc = (sum / 24_000.0).abs();
        assert!(avg_dc < 0.01);
        assert!(proc_dsp.telemetry().dc_estimate.abs() > 0.05);
    } else {
        assert!(false);
    }
}

#[test]
fn test_oversample_modes_finite_and_bounded() {
    let modes = [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ];
    for os in modes {
        let mut cfg = SoftClipperConfig::default();
        cfg.oversample = os;
        cfg.channels = 2;
        cfg.drive_db = 12.0;
        cfg.ceiling = 0.9;
        let mut dsp = match MixSoftClipperDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut buf = [0.0f64; 128];
        let mut i = 0usize;
        while i < 64 {
            let v = if i % 4 < 2 { 1.5 } else { -1.5 };
            buf[i * 2] = v;
            buf[i * 2 + 1] = -v;
            i += 1;
        }
        assert!(dsp.process_interleaved(&mut buf).is_ok());
        for s in buf {
            assert!(s.is_finite());
            assert!(s.abs() <= 1.2);
        }
        assert_eq!(dsp.telemetry().processed_samples, 128);
    }
}

#[test]
fn test_non_finite_input_sanitized() {
    let cfg = SoftClipperConfig::default();
    let mut dsp = match MixSoftClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let out_nan = dsp.process_sample(0, f64::NAN);
    let out_inf = dsp.process_sample(0, f64::INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert_eq!(dsp.telemetry().finite_sanitized_count, 2);
}

#[test]
fn test_interleaved_f32_and_channel_mismatch() {
    let mut cfg = SoftClipperConfig::default();
    cfg.channels = 2;
    let mut dsp = match MixSoftClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut bad = [0.1f64; 3];
    assert_eq!(
        dsp.process_interleaved(&mut bad),
        Err(SoftClipperError::FrameChannelMismatch)
    );
    let mut buf_f32 = [0.2f32, -0.2, 0.8, -0.8];
    assert!(dsp.process_interleaved_f32(&mut buf_f32).is_ok());
    for s in buf_f32 {
        assert!(s.is_finite());
    }
}

#[test]
fn test_reset_clears_telemetry() {
    let cfg = SoftClipperConfig::default();
    let mut dsp = match MixSoftClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let _ = dsp.process_sample(0, 0.9);
    assert!(dsp.telemetry().processed_samples > 0);
    dsp.reset();
    assert_eq!(dsp.telemetry().processed_samples, 0);
    assert_eq!(dsp.telemetry().peak_in, 0.0);
    assert_eq!(dsp.telemetry().peak_out, 0.0);
}
