use super::*;

#[test]
fn ms_roundtrip_orthonormal_and_half_sum_diff() {
    let left = [0.25, -0.5, 0.8, 0.0, -0.125];
    let right = [-0.25, 0.35, 0.4, 0.0, 0.625];

    let err_ortho =
        verify_roundtrip_identity(&left, &right, MsEncodingConvention::SqrtHalfOrthonormal);
    assert!(err_ortho.is_ok());
    assert!(err_ortho.ok() <= Some(1.0e-12));

    let err_hsd = verify_roundtrip_identity(&left, &right, MsEncodingConvention::HalfSumDifference);
    assert!(err_hsd.is_ok());
    assert!(err_hsd.ok() <= Some(1.0e-12));
}

#[test]
fn rotation_matrix_is_orthonormal_across_angles() {
    let angles = [
        -180.0, -135.0, -90.0, -45.0, -15.0, 0.0, 15.0, 45.0, 90.0, 135.0, 180.0,
    ];
    for angle in angles {
        let matrix = build_ms_rotation_matrix(angle, RotationMode::PhasePreservingMatrix);
        assert!(matrix.is_ok());
        if let Ok(m) = matrix {
            assert!(m.is_orthonormal(1.0e-12));
            assert!((m.determinant() - 1.0).abs() <= 1.0e-12);
            let inv = m.inverse();
            assert!(inv.is_some());
            if let Some(inv_m) = inv {
                let prod = m.multiply(inv_m);
                assert!((prod.m00 - 1.0).abs() <= 1.0e-12);
                assert!(prod.m01.abs() <= 1.0e-12);
                assert!(prod.m10.abs() <= 1.0e-12);
                assert!((prod.m11 - 1.0).abs() <= 1.0e-12);
            }
        }
    }
}

#[test]
fn energy_preserved_under_phase_preserving_rotation() {
    let cfg = RotationSpecConfig {
        rotation_angle_deg: 37.5,
        protection_mode: MonoFoldProtectionMode::Disabled,
        preserve_energy: true,
        ..RotationSpecConfig::default()
    };
    let processor = MidSideRotationProcessor::new(cfg);
    assert!(processor.is_ok());
    if let Ok(proc_inst) = processor {
        assert!(proc_inst.verify_phase_preservation(1.0e-12));
        let left = [0.6, -0.3, 0.45, -0.7, 0.2, 0.55];
        let right = [0.1, 0.5, -0.2, -0.4, 0.8, 0.25];
        let result = proc_inst.process_buffer(&left, &right);
        assert!(result.is_ok());
        if let Ok((_, _, report)) = result {
            assert!(report.energy_delta_db.abs() <= 1.0e-9);
            assert_eq!(report.frame_count, left.len());
        }
    }
}

#[test]
fn anti_phase_input_triggers_strict_mono_fold_guard() {
    let cfg = RotationSpecConfig {
        rotation_angle_deg: 0.0,
        stereo_width: 1.0,
        protection_mode: MonoFoldProtectionMode::StrictPhaseGuard,
        min_correlation_threshold: 0.25,
        max_mono_fold_loss_db: 3.0,
        ..RotationSpecConfig::default()
    };
    let processor = MidSideRotationProcessor::new(cfg);
    assert!(processor.is_ok());
    if let Ok(proc_inst) = processor {
        let left = [0.8, -0.8, 0.6, -0.6, 0.5, -0.5];
        let right = [-0.4, 0.4, -0.3, 0.3, -0.25, 0.25];
        let result = proc_inst.process_buffer(&left, &right);
        assert!(result.is_ok());
        if let Ok((_, _, report)) = result {
            assert!(report.input_metrics.pearson_correlation < 0.0);
            assert!(report.protection.protection_triggered);
            assert!(report.output_metrics.pearson_correlation >= 0.249_999);
            assert!(report.output_metrics.mono_fold_loss_db <= 3.000_001);
            assert!(proc_inst.validate_output_compliance(&report).is_ok());
        }
    }
}

#[test]
fn adaptive_mid_preserving_protects_mid_energy() {
    let cfg = RotationSpecConfig {
        protection_mode: MonoFoldProtectionMode::AdaptiveMidPreserving,
        min_correlation_threshold: 0.2,
        max_mono_fold_loss_db: 2.5,
        preserve_energy: true,
        ..RotationSpecConfig::default()
    };
    let processor = MidSideRotationProcessor::new(cfg);
    assert!(processor.is_ok());
    if let Ok(proc_inst) = processor {
        let left = [0.7, -0.7, 0.5, -0.5];
        let right = [-0.2, 0.2, -0.1, 0.1];
        let result = proc_inst.process_buffer(&left, &right);
        assert!(result.is_ok());
        if let Ok((_, _, report)) = result {
            assert!(report.protection.protection_triggered);
            assert!(report.protection.applied_mid_gain >= 1.0);
            assert!(report.protection.applied_side_gain < 1.0);
            assert!(report.output_metrics.mid_rms >= report.input_metrics.mid_rms);
        }
    }
}

#[test]
fn validation_rejects_invalid_and_non_finite_parameters() {
    let bad_angle = RotationSpecConfig {
        rotation_angle_deg: 200.0,
        ..RotationSpecConfig::default()
    };
    assert!(matches!(
        bad_angle.validate(),
        Err(MidSideRotationError::OutOfRangeAngle { .. })
    ));

    let nan_width = RotationSpecConfig {
        stereo_width: f64::NAN,
        ..RotationSpecConfig::default()
    };
    assert!(matches!(
        nan_width.validate(),
        Err(MidSideRotationError::NonFiniteInput { .. })
    ));

    let bad_trim = RotationSpecConfig {
        mid_trim_db: 30.0,
        ..RotationSpecConfig::default()
    };
    assert!(matches!(
        bad_trim.validate(),
        Err(MidSideRotationError::InvalidTrimGainDb { .. })
    ));

    let bad_corr = RotationSpecConfig {
        min_correlation_threshold: 1.5,
        ..RotationSpecConfig::default()
    };
    assert!(matches!(
        bad_corr.validate(),
        Err(MidSideRotationError::InvalidCorrelationThreshold { .. })
    ));

    let bad_sr = RotationSpecConfig {
        sample_rate_hz: 12_345,
        ..RotationSpecConfig::default()
    };
    assert!(matches!(
        bad_sr.validate(),
        Err(MidSideRotationError::InvalidSampleRate { .. })
    ));
}

#[test]
fn buffer_errors_and_chinese_messages() {
    let err_empty = evaluate_correlation(&[], &[], 0.0);
    assert!(matches!(err_empty, Err(MidSideRotationError::EmptyBuffer)));

    let err_mismatch = evaluate_correlation(&[0.1, 0.2], &[0.1], 0.0);
    assert!(matches!(
        err_mismatch,
        Err(MidSideRotationError::BufferLengthMismatch { .. })
    ));

    if let Err(e) = err_mismatch {
        let text = format!("{}", e);
        assert!(text.contains("左右声道长度不一致"));
        assert!(!e.message_zh().is_empty());
    }
}

#[test]
fn preset_catalog_is_deterministic_and_rejects_duplicates() {
    let mut catalog = PresetCatalog::new_builtin();
    let fp1 = catalog.catalog_fingerprint_fnv1a();
    let catalog2 = PresetCatalog::new_builtin();
    assert_eq!(fp1, catalog2.catalog_fingerprint_fnv1a());
    assert_eq!(catalog.len(), StereoFieldPresetId::all().len());

    let keys = catalog.keys_sorted();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);

    let dup = catalog.register("neutral", RotationSpecConfig::default());
    assert!(matches!(
        dup,
        Err(MidSideRotationError::DuplicatePresetId { .. })
    ));

    let missing = catalog.get("nonexistent");
    assert!(matches!(
        missing,
        Err(MidSideRotationError::UnknownPresetId { .. })
    ));

    let custom_ok = catalog.register(
        "custom_safe",
        RotationSpecConfig::from_preset(StereoFieldPresetId::BroadcastSafeWide),
    );
    assert!(custom_ok.is_ok());
    assert!(catalog.get("custom_safe").is_ok());
}

#[test]
fn constant_power_and_mirror_safe_modes_behave_deterministically() {
    let m1 = build_ms_rotation_matrix(90.0, RotationMode::ConstantPowerAzimuth);
    let m2 = build_ms_rotation_matrix(150.0, RotationMode::SymmetricStereoMirrorSafe);
    let m3 = build_ms_rotation_matrix(90.0, RotationMode::SymmetricStereoMirrorSafe);
    assert!(m1.is_ok() && m2.is_ok() && m3.is_ok());
    assert_eq!(m2, m3);
    if let Ok(m) = m1 {
        assert!(m.is_orthonormal(1.0e-12));
    }
}

#[test]
fn db_and_linear_conversion_and_config_hash() {
    assert!((db_to_linear(0.0) - 1.0).abs() <= 1.0e-12);
    assert!((linear_to_db(1.0) - 0.0).abs() <= 1.0e-12);
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert_eq!(linear_to_db(0.0), -120.0);

    let c1 = RotationSpecConfig::from_preset(StereoFieldPresetId::GentleClockwise);
    let c2 = RotationSpecConfig::from_preset(StereoFieldPresetId::GentleCounterClockwise);
    assert_eq!(c1.fingerprint_fnv1a(), c1.fingerprint_fnv1a());
    assert_ne!(c1.fingerprint_fnv1a(), c2.fingerprint_fnv1a());
}
