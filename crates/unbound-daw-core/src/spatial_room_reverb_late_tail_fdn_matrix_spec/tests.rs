use super::*;

#[test]
fn householder_canonical_matrices_are_orthogonal_and_symmetric() -> Result<(), FdnMatrixSpecError> {
    for order in [FdnOrder::Four, FdnOrder::Eight, FdnOrder::Sixteen] {
        let matrix = HouseholderMatrix::canonical_uniform(order);
        let ortho_err = matrix.verify_orthogonality(1.0e-12)?;
        let sym_err = matrix.verify_symmetry(1.0e-12)?;
        assert!(ortho_err < 1.0e-12);
        assert!(sym_err < 1.0e-12);
        assert_eq!(matrix.determinant_sign(), -1);
    }
    Ok(())
}

#[test]
fn householder_is_involution_and_preserves_energy() -> Result<(), FdnMatrixSpecError> {
    let matrix = HouseholderMatrix::canonical_uniform(FdnOrder::Eight);
    let input = [0.75, -0.4, 1.2, 0.05, -0.9, 0.33, 0.61, -0.18];
    let mut once = [0.0; 8];
    let mut twice = [0.0; 8];
    matrix.apply(&input, &mut once)?;
    matrix.apply(&once, &mut twice)?;
    let energy_err = matrix.energy_preservation_error(&input)?;
    assert!(energy_err < 1.0e-12);
    for (a, b) in input.iter().zip(twice.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }
    Ok(())
}

#[test]
fn custom_and_signed_householder_vectors_work() -> Result<(), FdnMatrixSpecError> {
    let custom = HouseholderMatrix::from_reflection_vector(FdnOrder::Four, &[1.0, -2.0, 0.5, 1.5])?;
    assert!(custom.verify_orthogonality(1.0e-12)? < 1.0e-12);
    assert!(custom.verify_symmetry(1.0e-12)? < 1.0e-12);

    let signed = HouseholderMatrix::from_signed_vector(FdnOrder::Four, &[1.0, -1.0, 1.0, -1.0])?;
    assert!(signed.verify_orthogonality(1.0e-12)? < 1.0e-12);
    assert!(signed.energy_preservation_error(&[1.0, 2.0, 3.0, 4.0])? < 1.0e-12);
    Ok(())
}

#[test]
fn invalid_householder_inputs_return_chinese_errors() {
    let zero_res = HouseholderMatrix::from_reflection_vector(FdnOrder::Four, &[0.0; 4]);
    assert_eq!(zero_res, Err(FdnMatrixSpecError::InvalidHouseholderVector));
    if let Err(err) = zero_res {
        assert!(err.to_string().contains("Householder"));
        assert!(err.to_string().contains("零向量"));
    }

    let bad_raw = HouseholderMatrix::from_raw_entries(FdnOrder::Four, vec![2.0; 16]);
    assert!(matches!(
        bad_raw,
        Err(FdnMatrixSpecError::NonOrthogonalMatrix { .. })
    ));
    if let Err(err) = bad_raw {
        assert!(err.to_string().contains("正交"));
    }

    let bad_order = FdnOrder::from_usize(6);
    assert_eq!(
        bad_order,
        Err(FdnMatrixSpecError::InvalidChannelOrder { order: 6 })
    );
    if let Err(err) = bad_order {
        assert!(err.to_string().contains("通道阶数无效"));
    }
}

#[test]
fn damping_gains_decrease_with_delay_and_hf_rt60() -> Result<(), FdnMatrixSpecError> {
    let damping =
        HighFreqDampingParams::new(DampingCurveKind::DualBandSplit, 2.5, 1.0, 3_500.0, 48_000)?;
    let g_short_dc = damping.channel_feedback_gain(1_000)?;
    let g_long_dc = damping.channel_feedback_gain(3_000)?;
    let g_long_hf = damping.channel_high_freq_gain(3_000)?;
    assert!(g_short_dc > g_long_dc);
    assert!(g_long_dc > g_long_hf);
    assert!(g_long_hf > 0.0 && g_short_dc < 1.0);
    let coeff = damping.one_pole_damping_coeff(2_000)?;
    assert!((0.0..0.995).contains(&coeff));
    let (dc, ratio) = damping.high_shelf_gains(2_000)?;
    assert!((dc - damping.channel_feedback_gain(2_000)?).abs() < 1.0e-12);
    assert!(ratio > 0.0 && ratio < 1.0);
    assert!((damping.rt60_ratio() - 0.4).abs() < 1.0e-12);
    assert!(damping.excess_hf_decay_db_per_sec() > 0.0);
    Ok(())
}

#[test]
fn damping_validation_rejects_inverted_rt60_and_bad_crossover() {
    let inverted =
        HighFreqDampingParams::new(DampingCurveKind::OnePoleLowpass, 1.2, 2.0, 4_000.0, 48_000);
    assert!(matches!(
        inverted,
        Err(FdnMatrixSpecError::DampingExceedsRt60 { .. })
    ));
    if let Err(err) = inverted {
        assert!(err.to_string().contains("高频阻尼"));
    }

    let bad_xover =
        HighFreqDampingParams::new(DampingCurveKind::HighShelf, 2.0, 1.0, 24_000.0, 48_000);
    assert!(matches!(
        bad_xover,
        Err(FdnMatrixSpecError::InvalidCrossoverFreq { .. })
    ));
    if let Err(err) = bad_xover {
        assert!(err.to_string().contains("转折频率"));
    }
}

#[test]
fn scaled_prime_delays_stay_distinct_and_prime_across_sample_rates()
-> Result<(), FdnMatrixSpecError> {
    for sr in [44_100, 48_000, 96_000, 192_000] {
        let delays = default_delay_lengths(FdnOrder::Sixteen, RoomTailPresetKind::Hall, sr)?;
        assert_eq!(delays.len(), 16);
        let mut unique = BTreeSet::new();
        for &d in &delays {
            assert!(is_prime(d));
            assert!(unique.insert(d));
        }
    }
    Ok(())
}

#[test]
fn default_catalog_presets_validate_and_are_stable() -> Result<(), FdnMatrixSpecError> {
    let catalog = FdnPresetCatalog::with_default_presets(48_000)?;
    assert_eq!(catalog.len(), 5);
    assert!(!catalog.is_empty());
    let names = catalog.names();
    assert!(names.contains("chamber_4"));
    assert!(names.contains("studio_8"));
    assert!(names.contains("hall_8"));
    assert!(names.contains("cathedral_16"));
    assert!(names.contains("plate_8"));

    for name in &names {
        let spec = catalog.get(name)?;
        let report = spec.evaluate_stability()?;
        assert!(report.is_stable);
        assert!(report.all_delays_prime);
        assert!((report.coprime_pair_ratio - 1.0).abs() < 1.0e-12);
        assert!(report.spectral_radius_upper_bound < 1.0);
        assert_eq!(spec.delay_profiles().len(), spec.order.as_usize());
        assert_eq!(
            spec.per_channel_damping_coeffs()?.len(),
            spec.order.as_usize()
        );
        assert!(spec.delay_spread_ratio() > 1.5);
        assert!(spec.echo_density_estimate_per_sec() > 50.0);
        let fp = spec.compute_preset_fingerprint();
        assert_eq!(fp.len(), 16);
        assert_eq!(fp, spec.compute_preset_fingerprint());
    }

    assert_eq!(catalog.filter_by_order(FdnOrder::Eight).len(), 3);
    assert_eq!(
        catalog.filter_by_kind(RoomTailPresetKind::Cathedral).len(),
        1
    );
    let missing = catalog.get("nonexistent_preset");
    assert!(matches!(
        missing,
        Err(FdnMatrixSpecError::PresetNotFound { .. })
    ));
    Ok(())
}

#[test]
fn spec_rejects_duplicate_delay_lengths_and_empty_name() -> Result<(), FdnMatrixSpecError> {
    let catalog = FdnPresetCatalog::with_default_presets(48_000)?;
    let mut spec = catalog.get("chamber_4")?.clone();
    spec.delay_lengths[1] = spec.delay_lengths[0];
    let dup_res = spec.validate();
    assert!(matches!(
        dup_res,
        Err(FdnMatrixSpecError::DuplicateDelayLength { .. })
    ));
    if let Err(err) = dup_res {
        assert!(err.to_string().contains("重复值"));
    }

    let mut empty_name = catalog.get("chamber_4")?.clone();
    empty_name.preset_name = "   ".to_string();
    assert_eq!(
        empty_name.validate(),
        Err(FdnMatrixSpecError::EmptyPresetName)
    );
    Ok(())
}
