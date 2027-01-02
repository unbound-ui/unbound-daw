use super::{
    BounceDitherPlan, BounceDitherSpec, BouncePlanError, DeterministicNoiseSource, DitherAlgorithm,
    ExportFormat, ExportMatrixTarget, NoiseShapingCurve, SilenceGateConfig, SourceDitherState,
    TargetBitDepth, quantize_with_plan,
};
use std::collections::BTreeSet;

fn make_target(
    output_key: &str,
    format: ExportFormat,
    depth: TargetBitDepth,
) -> ExportMatrixTarget {
    ExportMatrixTarget {
        output_key: output_key.to_string(),
        format,
        spec: BounceDitherSpec::default_for(depth, 48_000, 2),
    }
}

#[test]
fn bit_depth_properties_match_expected_precision() {
    assert_eq!(TargetBitDepth::Int16.bits(), 16);
    assert_eq!(TargetBitDepth::Int24.bits(), 24);
    assert_eq!(TargetBitDepth::Float32.bits(), 32);
    assert!(TargetBitDepth::Float32.is_float());
    assert!(TargetBitDepth::Int16.is_integer());
    assert!(TargetBitDepth::Int24.is_integer());
    assert!((TargetBitDepth::Int16.lsb_amplitude() - (1.0 / 32_768.0)).abs() < 1e-12);
    assert!((TargetBitDepth::Int24.lsb_amplitude() - (1.0 / 8_388_608.0)).abs() < 1e-15);
    assert_eq!(TargetBitDepth::Float32.lsb_amplitude(), 0.0);
}

#[test]
fn deterministic_dither_bounds_and_repeatability() {
    let mut a = DeterministicNoiseSource::new(42);
    let mut b = DeterministicNoiseSource::new(42);

    for _ in 0..256 {
        let r_a = a.sample_dither(DitherAlgorithm::Rpdf);
        let r_b = b.sample_dither(DitherAlgorithm::Rpdf);
        assert_eq!(r_a, r_b);
        assert!((-0.5..=0.5).contains(&r_a));

        let t_a = a.sample_dither(DitherAlgorithm::Tpdf);
        let t_b = b.sample_dither(DitherAlgorithm::Tpdf);
        assert_eq!(t_a, t_b);
        assert!((-1.0..=1.0).contains(&t_a));

        let g_a = a.sample_dither(DitherAlgorithm::Gaussian);
        let g_b = b.sample_dither(DitherAlgorithm::Gaussian);
        assert_eq!(g_a, g_b);
        assert!((-1.5..=1.5).contains(&g_a));
    }
}

#[test]
fn noise_shaping_curves_enforce_order_and_sample_rate() {
    assert_eq!(NoiseShapingCurve::None.order(), 0);
    assert_eq!(NoiseShapingCurve::FirstOrder.coefficients().len(), 1);
    assert_eq!(NoiseShapingCurve::SecondOrder.coefficients().len(), 2);
    assert_eq!(NoiseShapingCurve::ThirdOrder.coefficients().len(), 3);
    assert_eq!(
        NoiseShapingCurve::PsychoacousticLight.coefficients().len(),
        5
    );
    assert_eq!(
        NoiseShapingCurve::PsychoacousticHeavy.coefficients().len(),
        9
    );

    let mut spec = BounceDitherSpec::default_for(TargetBitDepth::Int16, 44_100, 2);
    spec.noise_shaping = NoiseShapingCurve::PsychoacousticHeavy;
    let err = spec.validate_for_format(ExportFormat::Wav);
    assert_eq!(
        err,
        Err(BouncePlanError::SampleRateTooLowForCurve {
            curve: NoiseShapingCurve::PsychoacousticHeavy,
            sample_rate_hz: 44_100,
            min_required_hz: 48_000,
        })
    );
}

#[test]
fn double_dither_guard_blocks_unless_forced() {
    let mut spec = BounceDitherSpec::default_for(TargetBitDepth::Int16, 48_000, 2);
    spec.source_state = SourceDitherState::AlreadyDithered;
    assert_eq!(
        spec.validate_for_format(ExportFormat::Wav),
        Err(BouncePlanError::DoubleDitherRisk {
            source_state: SourceDitherState::AlreadyDithered,
            target_depth: TargetBitDepth::Int16,
        })
    );

    spec.source_state = SourceDitherState::AlreadyQuantizedInt16;
    assert!(matches!(
        spec.validate_for_format(ExportFormat::Flac),
        Err(BouncePlanError::DoubleDitherRisk { .. })
    ));

    spec.allow_forced_redither = true;
    assert!(spec.validate_for_format(ExportFormat::Wav).is_ok());

    let mut down_24_to_16 = BounceDitherSpec::default_for(TargetBitDepth::Int16, 48_000, 2);
    down_24_to_16.source_state = SourceDitherState::AlreadyQuantizedInt24;
    assert!(down_24_to_16.validate_for_format(ExportFormat::Wav).is_ok());
}

#[test]
fn float_target_and_shaping_invariants_are_enforced() {
    let mut float_spec = BounceDitherSpec::default_for(TargetBitDepth::Float32, 48_000, 2);
    float_spec.dither = DitherAlgorithm::Tpdf;
    assert_eq!(
        float_spec.validate_for_format(ExportFormat::Wav),
        Err(BouncePlanError::DitherOnFloatTarget)
    );

    let mut no_dither_spec = BounceDitherSpec::default_for(TargetBitDepth::Int16, 48_000, 2);
    no_dither_spec.dither = DitherAlgorithm::None;
    no_dither_spec.noise_shaping = NoiseShapingCurve::FirstOrder;
    assert_eq!(
        no_dither_spec.validate_for_format(ExportFormat::Wav),
        Err(BouncePlanError::ShapingWithoutDither)
    );
}

#[test]
fn lossy_formats_and_channel_limits_are_validated() {
    let mut mp3_target = make_target("preview", ExportFormat::Mp3, TargetBitDepth::Int16);
    assert!(
        mp3_target
            .spec
            .validate_for_format(ExportFormat::Mp3)
            .is_err()
    );

    mp3_target.spec.dither = DitherAlgorithm::None;
    mp3_target.spec.noise_shaping = NoiseShapingCurve::None;
    assert!(
        mp3_target
            .spec
            .validate_for_format(ExportFormat::Mp3)
            .is_ok()
    );

    mp3_target.spec.channels = 4;
    assert_eq!(
        mp3_target.spec.validate_for_format(ExportFormat::Mp3),
        Err(BouncePlanError::InvalidChannelCount {
            format: ExportFormat::Mp3,
            channels: 4,
        })
    );

    let flac_float = make_target("bad", ExportFormat::Flac, TargetBitDepth::Float32);
    assert_eq!(
        flac_float.spec.validate_for_format(ExportFormat::Flac),
        Err(BouncePlanError::UnsupportedFormatBitDepth {
            format: ExportFormat::Flac,
            bit_depth: TargetBitDepth::Float32,
        })
    );
}

#[test]
fn silence_gate_keeps_digital_silence_exact_zero() {
    let spec = BounceDitherSpec::default_for(TargetBitDepth::Int16, 48_000, 2);
    let silence = vec![0.0_f64; 128];
    let out = match quantize_with_plan(&silence, &spec, 1337) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };
    assert!(out.iter().all(|&s| s == 0.0));

    let bad_gate = SilenceGateConfig {
        enabled: true,
        threshold_db: -10.0,
        hold_samples: 32,
    };
    assert_eq!(
        bad_gate.validate(),
        Err(BouncePlanError::InvalidSilenceThreshold {
            threshold_db: -10.0,
        })
    );

    let bad_hold = SilenceGateConfig {
        enabled: true,
        threshold_db: -96.0,
        hold_samples: 100_000,
    };
    assert_eq!(
        bad_hold.validate(),
        Err(BouncePlanError::InvalidSilenceHoldSamples {
            hold_samples: 100_000,
        })
    );
}

#[test]
fn quantize_rejects_non_finite_samples() {
    let spec = BounceDitherSpec::default_for(TargetBitDepth::Int24, 48_000, 2);
    let err = quantize_with_plan(&[0.0, f64::NAN, 0.1], &spec, 7);
    assert_eq!(err, Err(BouncePlanError::InvalidSampleInput { index: 1 }));
}

#[test]
fn multi_format_matrix_builds_and_checks_completeness() {
    let mut mp3_spec = BounceDitherSpec::default_for(TargetBitDepth::Int16, 48_000, 2);
    mp3_spec.dither = DitherAlgorithm::None;
    mp3_spec.noise_shaping = NoiseShapingCurve::None;

    let targets = vec![
        make_target("master", ExportFormat::Wav, TargetBitDepth::Int24),
        make_target("cd", ExportFormat::Wav, TargetBitDepth::Int16),
        make_target("archive", ExportFormat::Wav, TargetBitDepth::Float32),
        make_target("streaming", ExportFormat::Flac, TargetBitDepth::Int16),
        ExportMatrixTarget {
            output_key: "preview".to_string(),
            format: ExportFormat::Mp3,
            spec: mp3_spec,
        },
    ];

    let plan = match BounceDitherPlan::build(&targets) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建矩阵失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.entries.len(), 5);
    assert_eq!(plan.format_counts.get("wav"), Some(&3));
    assert_eq!(plan.format_counts.get("flac"), Some(&1));
    assert_eq!(plan.format_counts.get("mp3"), Some(&1));
    assert!(plan.depth_coverage.contains("16i"));
    assert!(plan.depth_coverage.contains("24i"));
    assert!(plan.depth_coverage.contains("32f"));
    assert!(!plan.has_double_dither_override);

    let mut required = BTreeSet::new();
    required.insert("master:wav:24i".to_string());
    required.insert("preview:mp3:16i".to_string());
    assert!(plan.validate_matrix_completeness(&required).is_ok());

    required.insert("missing:ogg:16i".to_string());
    assert_eq!(
        plan.validate_matrix_completeness(&required),
        Err(BouncePlanError::MissingMatrixEntry {
            entry_key: "missing:ogg:16i".to_string(),
        })
    );
}

#[test]
fn matrix_rejects_empty_and_duplicate_entries() {
    assert_eq!(
        BounceDitherPlan::build(&[]),
        Err(BouncePlanError::EmptyFormatMatrix)
    );

    let dup = vec![
        make_target("master", ExportFormat::Wav, TargetBitDepth::Int24),
        make_target("master", ExportFormat::Wav, TargetBitDepth::Int24),
    ];
    assert_eq!(
        BounceDitherPlan::build(&dup),
        Err(BouncePlanError::DuplicateMatrixEntry {
            entry_key: "master:wav:24i".to_string(),
        })
    );
}

#[test]
fn error_messages_are_localized_in_simplified_chinese() {
    let err = BouncePlanError::DitherOnFloatTarget;
    assert_eq!(err.to_string(), "32位浮点目标禁止启用抖动或噪声整形");

    let empty = BouncePlanError::EmptyFormatMatrix;
    assert!(empty.to_string().contains("导出矩阵"));

    let bad_rate = BouncePlanError::InvalidSampleRate {
        sample_rate_hz: 1_000,
    };
    assert!(bad_rate.to_string().contains("采样率无效"));
}
