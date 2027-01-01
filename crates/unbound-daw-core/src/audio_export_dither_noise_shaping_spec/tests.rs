use super::*;

fn sine_wave(frames: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> Vec<f64> {
    (0..frames)
        .map(|i| amp * (std::f64::consts::TAU * freq_hz * (i as f64) / sample_rate_hz).sin())
        .collect()
}

#[test]
fn bit_depth_specs_and_validation() {
    assert_eq!(TargetBitDepth::from_bits(16), Ok(TargetBitDepth::Int16));
    assert_eq!(TargetBitDepth::from_bits(24), Ok(TargetBitDepth::Int24));
    assert_eq!(TargetBitDepth::from_bits(32), Ok(TargetBitDepth::Int32));
    assert_eq!(TargetBitDepth::Int16.min_code(), -32_768);
    assert_eq!(TargetBitDepth::Int24.max_code(), 8_388_607);
    assert_eq!(TargetBitDepth::Int32.min_code(), i32::MIN);
    assert!((TargetBitDepth::Int16.theoretical_snr_db() - 98.09).abs() < 0.05);

    let err = TargetBitDepth::from_bits(20);
    assert!(matches!(
        err,
        Err(ExportDitherError::InvalidBitDepth { bit_depth: 20 })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("不支持的目标导出位深"));
    }
}

#[test]
fn config_and_shaping_curve_validation() {
    let valid_curves = [
        NoiseShapingCurve::None,
        NoiseShapingCurve::FirstOrder,
        NoiseShapingCurve::SecondOrder,
        NoiseShapingCurve::PowR1,
        NoiseShapingCurve::PowR2,
        NoiseShapingCurve::PowR3,
        NoiseShapingCurve::Lipshitz,
        NoiseShapingCurve::FWeighted,
    ];
    for curve in valid_curves {
        assert!(curve.validate().is_ok());
    }

    assert!(matches!(
        NoiseShapingCurve::Custom(vec![]).validate(),
        Err(ExportDitherError::InvalidShapingCoefficientsEmpty)
    ));
    assert!(matches!(
        NoiseShapingCurve::Custom(vec![0.1; 17]).validate(),
        Err(ExportDitherError::TooManyShapingTaps { count: 17, max: 16 })
    ));
    assert!(matches!(
        NoiseShapingCurve::Custom(vec![f64::NAN]).validate(),
        Err(ExportDitherError::NonFiniteShapingTap { index: 0 })
    ));
    assert!(matches!(
        NoiseShapingCurve::Custom(vec![3.5, -3.5, 3.5, -3.5]).validate(),
        Err(ExportDitherError::UnstableShapingCurve { .. })
    ));
}

#[test]
fn batch_validation_rejects_bad_inputs() {
    let empty: [&[f64]; 0] = [];
    assert!(matches!(
        validate_audio_batch(&empty),
        Err(ExportDitherError::InvalidChannelCount { channels: 0 })
    ));

    let empty_frame: [&[f64]; 1] = [&[]];
    assert!(matches!(
        validate_audio_batch(&empty_frame),
        Err(ExportDitherError::EmptyAudioBatch)
    ));

    let a = [0.0, 0.1];
    let b = [0.0];
    assert!(matches!(
        validate_audio_batch(&[&a, &b]),
        Err(ExportDitherError::ChannelLengthMismatch {
            channel: 1,
            expected: 2,
            actual: 1
        })
    ));

    let nan_buf = [0.0, f64::NAN, 0.2];
    assert!(matches!(
        validate_audio_batch(&[&nan_buf]),
        Err(ExportDitherError::NonFiniteSample {
            channel: 0,
            frame: 1
        })
    ));
}

#[test]
fn deterministic_tpdf_rpdf_gaussian_quantization() {
    let left = sine_wave(1024, 997.0, 48_000.0, 0.5);
    let right = sine_wave(1024, 440.0, 48_000.0, 0.35);

    for dist in [
        DitherDistribution::Tpdf,
        DitherDistribution::Rpdf,
        DitherDistribution::HighPassTpdf,
        DitherDistribution::Gaussian,
    ] {
        let cfg = ExportDitherConfig {
            bit_depth: TargetBitDepth::Int16,
            dither: dist,
            shaping: NoiseShapingCurve::Lipshitz,
            ..ExportDitherConfig::default()
        };
        let r1 = quantize_export_batch(&[&left, &right], &cfg);
        let r2 = quantize_export_batch(&[&left, &right], &cfg);
        assert!(r1.is_ok());
        assert!(r2.is_ok());
        if let (Ok(a), Ok(b)) = (r1, r2) {
            assert_eq!(a.digest_fnv1a64, b.digest_fnv1a64);
            assert_eq!(a.quantized_channels, b.quantized_channels);
            assert_eq!(a.total_samples, 2048);
            assert!(a.aggregate_error_rms_lsb > 0.0);
            assert!(a.aggregate_error_rms_lsb < 6.0);
            assert!(a.aggregate_snr_db > 65.0);
        }
    }
}

#[test]
fn bit_depth_24_and_32_higher_snr_than_16() {
    let sig = sine_wave(2048, 1000.0, 48_000.0, 0.7);
    let r16 = quantize_export_batch(&[&sig], &recommended_config(TargetBitDepth::Int16, 48_000));
    let r24 = quantize_export_batch(&[&sig], &recommended_config(TargetBitDepth::Int24, 48_000));
    let r32 = quantize_export_batch(&[&sig], &recommended_config(TargetBitDepth::Int32, 48_000));
    assert!(r16.is_ok() && r24.is_ok() && r32.is_ok());
    if let (Ok(a), Ok(b), Ok(c)) = (r16, r24, r32) {
        assert!(b.aggregate_snr_db > a.aggregate_snr_db + 35.0);
        assert!(c.aggregate_snr_db > b.aggregate_snr_db + 35.0);
    }
}

#[test]
fn clip_protection_modes_behave_as_specified() {
    let hot = [0.5, 1.25, -1.5, 0.0];

    let reject_cfg = ExportDitherConfig {
        clip_protection: ClipProtectionMode::Reject,
        headroom_db: 0.0,
        ..ExportDitherConfig::default()
    };
    assert!(matches!(
        quantize_export_batch(&[&hot], &reject_cfg),
        Err(ExportDitherError::ClippingRejected {
            channel: 0,
            frame: 1,
            ..
        })
    ));

    let clamp_cfg = ExportDitherConfig {
        clip_protection: ClipProtectionMode::HardClamp,
        headroom_db: -0.5,
        dither: DitherDistribution::None,
        shaping: NoiseShapingCurve::None,
        ..ExportDitherConfig::default()
    };
    let clamped = quantize_export_batch(&[&hot], &clamp_cfg);
    assert!(clamped.is_ok());
    if let Ok(r) = clamped {
        assert_eq!(r.total_clipped_samples, 2);
        assert!(r.quantized_channels[0][1] < TargetBitDepth::Int16.max_code());
    }

    let soft_cfg = ExportDitherConfig {
        clip_protection: ClipProtectionMode::SoftKnee { knee_ratio: 0.2 },
        headroom_db: 0.0,
        dither: DitherDistribution::None,
        shaping: NoiseShapingCurve::None,
        ..ExportDitherConfig::default()
    };
    let softened = quantize_export_batch(&[&hot], &soft_cfg);
    assert!(softened.is_ok());
    if let Ok(r) = softened {
        assert_eq!(r.total_clipped_samples, 2);
        assert!(r.quantized_channels[0][1] <= TargetBitDepth::Int16.max_code());
    }
}

#[test]
fn auto_silence_bypass_zeros_noise_floor() {
    let silence = [0.0; 256];
    let cfg = ExportDitherConfig {
        bit_depth: TargetBitDepth::Int16,
        dither: DitherDistribution::Tpdf,
        shaping: NoiseShapingCurve::PowR3,
        auto_silence_bypass: true,
        silence_threshold_db: -120.0,
        ..ExportDitherConfig::default()
    };
    let res = quantize_export_batch(&[&silence], &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.total_bypassed_samples, 256);
        assert_eq!(r.aggregate_error_energy_lsb2, 0.0);
        assert!(r.quantized_channels[0].iter().all(|&s| s == 0));
    }
}
