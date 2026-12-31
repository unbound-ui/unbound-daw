use super::*;

#[test]
fn default_spec_is_valid() {
    let spec = DitherShapingSpec::default();
    let report = match validate_spec(&spec) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "默认配置校验失败: {e}");
            return;
        }
    };
    assert!(report.should_apply_dither);
    assert!(report.should_apply_shaping);
    assert!(report.target_lsb_step.is_some());
    assert!(report.target_snr_db.is_some());
    assert!(report.feedback_l1_norm > 0.0);
    assert!((report.estimated_variance_lsb_sq - 1.0 / 6.0).abs() < 1e-12);
    assert!((report.effective_headroom_margin_db - 0.3).abs() < 1e-12);
}

#[test]
fn sample_format_lsb_and_requirement_math() {
    assert_eq!(SampleFormat::Pcm16.bit_depth(), 16);
    assert!(SampleFormat::Pcm24.is_integer_pcm());
    assert!(SampleFormat::Float32.is_floating_point());
    assert_eq!(SampleFormat::Float32.lsb_step(), None);
    assert_eq!(SampleFormat::Float64.theoretical_snr_db(), None);

    let lsb16 = match SampleFormat::Pcm16.lsb_step() {
        Some(v) => v,
        None => {
            assert!(false, "Pcm16 应返回 LSB 步长");
            return;
        }
    };
    assert!((lsb16 - (1.0 / 32_768.0)).abs() < 1e-15);

    assert!(SampleFormat::Pcm16.requires_dither_from(SampleFormat::Float32));
    assert!(SampleFormat::Pcm16.requires_dither_from(SampleFormat::Pcm24));
    assert!(!SampleFormat::Pcm24.requires_dither_from(SampleFormat::Pcm16));
    assert!(!SampleFormat::Float32.requires_dither_from(SampleFormat::Float64));
}

#[test]
fn rejects_invalid_and_non_standard_sample_rates() {
    let mut spec = DitherShapingSpec::default();
    spec.sample_rate_hz = 4_000;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::InvalidSampleRate { rate_hz: 4_000 })
    ));

    spec.sample_rate_hz = 50_000;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::NonStandardSampleRate { rate_hz: 50_000 })
    ));

    spec.allow_non_standard_rate = true;
    assert!(validate_spec(&spec).is_ok());

    spec.sample_rate_hz = 384_000;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::ShapingUnsupportedSampleRate { rate_hz: 384_000 })
    ));
}

#[test]
fn rejects_floating_target_and_bit_depth_expansion() {
    let mut spec = DitherShapingSpec::default();
    spec.target_format = SampleFormat::Float32;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::UnnecessaryFloatingDither { .. })
    ));

    spec.source_format = SampleFormat::Pcm16;
    spec.target_format = SampleFormat::Pcm24;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::UnnecessaryBitDepthExpansion {
            source_bits: 16,
            target_bits: 24,
        })
    ));
}

#[test]
fn rejects_redundant_redither_unless_allowed() {
    let mut spec = DitherShapingSpec::default();
    spec.previously_dithered = true;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::RedundantRedither)
    ));

    spec.allow_redither = true;
    assert!(validate_spec(&spec).is_ok());
}

#[test]
fn validates_dither_amplitude_and_shaping_coupling() {
    let mut spec = DitherShapingSpec::default();
    spec.amplitude_lsb = f64::NAN;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::InvalidAmplitude { .. })
    ));

    spec.amplitude_lsb = 3.0;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::InvalidAmplitude { .. })
    ));

    spec.dither_type = DitherType::None;
    spec.amplitude_lsb = 1.0;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::ShapingWithoutDither)
    ));

    spec.shaping_profile = NoiseShapingProfile::None;
    assert!(matches!(
        validate_spec(&spec),
        Err(DitherShapingError::DisabledDitherNonZeroAmplitude { .. })
    ));

    spec.amplitude_lsb = 0.0;
    assert!(validate_spec(&spec).is_ok());
}

#[test]
fn validates_custom_noise_shaping_stability() {
    let valid_custom = NoiseShapingProfile::Custom {
        fir_feedback: vec![1.5, -0.75, 0.25],
        max_pole_radius: 0.92,
    };
    assert!(validate_shaping_profile(&valid_custom, 48_000).is_ok());

    let empty = NoiseShapingProfile::Custom {
        fir_feedback: vec![],
        max_pole_radius: 0.5,
    };
    assert!(matches!(
        validate_shaping_profile(&empty, 48_000),
        Err(DitherShapingError::EmptyCustomShapingTaps)
    ));

    let too_many = NoiseShapingProfile::Custom {
        fir_feedback: vec![0.1; 20],
        max_pole_radius: 0.5,
    };
    assert!(matches!(
        validate_shaping_profile(&too_many, 48_000),
        Err(DitherShapingError::TooManyCustomShapingTaps { count: 20, max: 16 })
    ));

    let non_finite = NoiseShapingProfile::Custom {
        fir_feedback: vec![0.5, f64::INFINITY],
        max_pole_radius: 0.5,
    };
    assert!(matches!(
        validate_shaping_profile(&non_finite, 48_000),
        Err(DitherShapingError::NonFiniteShapingCoefficient { index: 1, .. })
    ));

    let bad_pole = NoiseShapingProfile::Custom {
        fir_feedback: vec![1.0],
        max_pole_radius: 1.0,
    };
    assert!(matches!(
        validate_shaping_profile(&bad_pole, 48_000),
        Err(DitherShapingError::InvalidPoleRadius { .. })
    ));

    let unstable_norm = NoiseShapingProfile::Custom {
        fir_feedback: vec![2.5, -2.5],
        max_pole_radius: 0.9,
    };
    assert!(matches!(
        validate_shaping_profile(&unstable_norm, 48_000),
        Err(DitherShapingError::ExcessiveFeedbackNorm { .. })
    ));
}

#[test]
fn validates_prng_and_headroom_specs() {
    let mut prng = PrngSeedSpec::default();
    prng.base_seed = 0;
    assert!(matches!(
        validate_prng_spec(&prng),
        Err(DitherShapingError::ZeroBaseSeed)
    ));

    prng.base_seed = 42;
    prng.channel_count = 0;
    assert!(matches!(
        validate_prng_spec(&prng),
        Err(DitherShapingError::InvalidChannelCount { count: 0 })
    ));

    prng.channel_count = 2;
    prng.seed_stride = 0;
    assert!(matches!(
        validate_prng_spec(&prng),
        Err(DitherShapingError::ZeroDecorrelationStride)
    ));

    let mut headroom = HeadroomGuardSpec::default();
    headroom.ceiling_dbfs = 0.5;
    assert!(matches!(
        validate_headroom_spec(&headroom),
        Err(DitherShapingError::InvalidHeadroomCeiling { .. })
    ));

    headroom.ceiling_dbfs = -0.3;
    headroom.silence_threshold_dbfs = -10.0;
    assert!(matches!(
        validate_headroom_spec(&headroom),
        Err(DitherShapingError::InvalidSilenceThreshold { .. })
    ));
}

#[test]
fn auto_bypass_for_silence_and_neg_inf() {
    let spec = DitherShapingSpec::default();
    assert!(should_bypass_for_peak(&spec, -120.0));
    assert!(should_bypass_for_peak(&spec, f64::NEG_INFINITY));
    assert!(!should_bypass_for_peak(&spec, -40.0));
    assert!(!should_bypass_for_peak(&spec, f64::NAN));
}

#[test]
fn tpdf_samples_bounded_decorrelated_and_zero_mean() {
    let spec = PrngSeedSpec::default();
    let mut left = SplitMix64::from_channel_seed(&spec, 0);
    let mut right = SplitMix64::from_channel_seed(&spec, 1);

    let mut samples_l = Vec::with_capacity(4_096);
    let mut identical_count = 0usize;
    for _ in 0..4_096 {
        let sl = left.next_tpdf_lsb(1.0);
        let sr = right.next_tpdf_lsb(1.0);
        assert!((-1.0..=1.0).contains(&sl));
        assert!((-1.0..=1.0).contains(&sr));
        if (sl - sr).abs() < 1e-12 {
            identical_count += 1;
        }
        samples_l.push(sl);
    }
    assert!(identical_count < 4);

    let (mean, var) = dc_bias_and_variance(&samples_l);
    assert!(mean.abs() < 0.03);
    assert!((var - 1.0 / 6.0).abs() < 0.03);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        DitherShapingError::InvalidSampleRate { rate_hz: 1 },
        DitherShapingError::NonStandardSampleRate { rate_hz: 45_000 },
        DitherShapingError::ShapingUnsupportedSampleRate { rate_hz: 384_000 },
        DitherShapingError::UnnecessaryFloatingDither {
            target: SampleFormat::Float32,
        },
        DitherShapingError::UnnecessaryBitDepthExpansion {
            source_bits: 16,
            target_bits: 24,
        },
        DitherShapingError::RedundantRedither,
        DitherShapingError::InvalidAmplitude { amplitude_lsb: 9.0 },
        DitherShapingError::DisabledDitherNonZeroAmplitude { amplitude_lsb: 1.0 },
        DitherShapingError::ShapingWithoutDither,
        DitherShapingError::EmptyCustomShapingTaps,
        DitherShapingError::TooManyCustomShapingTaps { count: 20, max: 16 },
        DitherShapingError::NonFiniteShapingCoefficient {
            index: 0,
            value: f64::NAN,
        },
        DitherShapingError::ExcessiveFeedbackNorm {
            l1_norm: 5.0,
            max: 4.0,
        },
        DitherShapingError::InvalidPoleRadius { radius: 1.2 },
        DitherShapingError::ZeroBaseSeed,
        DitherShapingError::InvalidChannelCount { count: 0 },
        DitherShapingError::ZeroDecorrelationStride,
        DitherShapingError::InvalidHeadroomCeiling { ceiling_dbfs: 1.0 },
        DitherShapingError::InvalidSilenceThreshold {
            threshold_dbfs: -10.0,
        },
    ];
    for err in &errors {
        let msg = err.to_string();
        let has_cjk = msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        assert!(has_cjk, "错误文案缺少中文: {msg}");
    }
}
