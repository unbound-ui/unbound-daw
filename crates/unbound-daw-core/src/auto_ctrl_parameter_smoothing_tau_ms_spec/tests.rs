use super::*;

fn sample_spec(
    id: &str,
    tau_ms: f64,
    mode: SmoothingMode,
) -> Result<ParameterSmoothingSpec, SmoothingSpecError> {
    let range = ParameterRange::new(-60.0, 12.0)?;
    Ok(ParameterSmoothingSpec {
        parameter_id: id.to_string(),
        tau_ms,
        mode,
        range,
        relative_tolerance: 0.001,
        abs_tolerance: 1e-6,
    })
}

#[test]
fn coeff_conversion_and_round_trip() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let coeffs = compute_coefficients(48_000.0, 256, 20.0, SmoothingMode::PerBlock, &policy)?;
    assert!((coeffs.time_constant_samples - 960.0).abs() < 1e-9);
    assert!(coeffs.pole_per_sample > 0.0 && coeffs.pole_per_sample < 1.0);
    assert!(coeffs.pole_per_block > 0.0 && coeffs.pole_per_block < coeffs.pole_per_sample);
    assert!((coeffs.pole_per_sample + coeffs.feed_per_sample - 1.0).abs() < 1e-12);
    assert!((coeffs.pole_per_block + coeffs.feed_per_block - 1.0).abs() < 1e-12);

    let tau_from_sample = pole_to_tau_ms(
        coeffs.pole_per_sample,
        48_000.0,
        256,
        SmoothingMode::PerSample,
    )?;
    let tau_from_block = pole_to_tau_ms(
        coeffs.pole_per_block,
        48_000.0,
        256,
        SmoothingMode::PerBlock,
    )?;
    assert!((tau_from_sample - 20.0).abs() < 1e-6);
    assert!((tau_from_block - 20.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn block_vs_sample_power_consistency() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let diff = verify_coefficient_consistency(96_000.0, 512, 12.5, &policy, 1e-12)?;
    assert!(diff <= 1e-12);
    Ok(())
}

#[test]
fn instant_bypass_and_zero_tau_settle_immediately() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let coeffs = compute_coefficients(44_100.0, 128, 0.0, SmoothingMode::PerBlock, &policy)?;
    assert_eq!(coeffs.pole_per_sample, 0.0);
    assert_eq!(coeffs.feed_per_sample, 1.0);
    assert_eq!(coeffs.pole_per_block, 0.0);
    assert_eq!(coeffs.feed_per_block, 1.0);

    let spec = sample_spec("gain_bypass", 0.0, SmoothingMode::InstantBypass)?;
    let report = simulate_step_convergence(&spec, 44_100.0, 128, -24.0, 0.0, 4, &policy)?;
    assert!(report.converged);
    assert_eq!(report.settle_block_index, Some(1));
    assert_eq!(report.final_abs_error, 0.0);
    assert!(report.monotonic);
    assert_convergence_or_error(&report)?;
    Ok(())
}

#[test]
fn step_convergence_matches_theoretical_block_bound() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let spec = sample_spec("track_gain", 10.0, SmoothingMode::PerBlock)?;
    let coeffs = compute_coefficients(48_000.0, 64, 10.0, SmoothingMode::PerBlock, &policy)?;
    let needed =
        required_blocks_for_tolerance(&coeffs, 12.0, spec.abs_tolerance, spec.relative_tolerance)?;
    assert!(needed > 1);

    let report = simulate_step_convergence(&spec, 48_000.0, 64, -12.0, 0.0, needed, &policy)?;
    assert!(report.converged);
    assert!(report.monotonic);
    assert_eq!(report.settle_block_index, Some(needed));
    assert_eq!(report.expected_settle_blocks_upper, needed);
    assert!(validate_steady_state_sample(
        report.final_value,
        0.0,
        12.0,
        spec.abs_tolerance,
        spec.relative_tolerance
    )?);
    Ok(())
}

#[test]
fn non_convergence_reports_chinese_error() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let spec = sample_spec("slow_cutoff", 500.0, SmoothingMode::PerBlock)?;
    let report = simulate_step_convergence(&spec, 48_000.0, 64, -40.0, 0.0, 5, &policy)?;
    assert!(!report.converged);
    assert_eq!(report.settle_block_index, None);
    let err = assert_convergence_or_error(&report).err();
    assert!(matches!(
        err,
        Some(SmoothingSpecError::ConvergenceFailed { .. })
    ));
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("未能"));
        assert!(msg.contains("slow_cutoff"));
    }
    Ok(())
}

#[test]
fn registry_btreemap_groups_and_batch_audit() -> Result<(), SmoothingSpecError> {
    let policy = SmoothingPolicy::default();
    let mut reg = SmoothingSpecRegistry::new(policy)?;
    reg.register(sample_spec("alpha_gain", 5.0, SmoothingMode::PerBlock)?)?;
    reg.register(sample_spec("beta_pan", 200.0, SmoothingMode::PerSample)?)?;
    reg.register(sample_spec(
        "gamma_mute",
        0.0,
        SmoothingMode::InstantBypass,
    )?)?;
    assert_eq!(reg.len(), 3);
    assert!(!reg.is_empty());

    let dup = reg.register(sample_spec("alpha_gain", 10.0, SmoothingMode::PerBlock)?);
    assert!(matches!(
        dup,
        Err(SmoothingSpecError::DuplicateParameterId { .. })
    ));

    let all_coeffs = reg.compute_all(48_000.0, 128)?;
    assert_eq!(all_coeffs.len(), 3);

    let mut transitions = BTreeMap::new();
    transitions.insert("alpha_gain".to_string(), (-20.0, 0.0));
    transitions.insert("beta_pan".to_string(), (-10.0, 10.0));
    transitions.insert("gamma_mute".to_string(), (-60.0, 0.0));
    let summary = reg.audit_batch_convergence(48_000.0, 128, &transitions, 20)?;
    assert_eq!(summary.total_count, 3);
    assert_eq!(summary.converged_count, 2);
    assert_eq!(summary.failed_ids.len(), 1);
    assert!(summary.failed_ids.contains("beta_pan"));

    let removed = reg.remove("gamma_mute")?;
    assert_eq!(removed.parameter_id, "gamma_mute");
    assert_eq!(reg.len(), 2);
    assert!(!reg.mode_groups().contains_key("瞬时直通"));
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_zh_messages() {
    let policy = SmoothingPolicy::default();
    let bad_rate = compute_coefficients(1_000.0, 64, 10.0, SmoothingMode::PerBlock, &policy);
    assert!(matches!(
        bad_rate,
        Err(SmoothingSpecError::InvalidSampleRate { .. })
    ));
    if let Err(e) = bad_rate {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_tau = compute_coefficients(48_000.0, 64, -1.0, SmoothingMode::PerBlock, &policy);
    assert!(matches!(
        bad_tau,
        Err(SmoothingSpecError::InvalidTauMs { .. })
    ));
    if let Err(e) = bad_tau {
        assert!(e.to_string().contains("平滑时间常数"));
    }

    let bad_nan = compute_coefficients(f64::NAN, 64, 10.0, SmoothingMode::PerBlock, &policy);
    assert!(matches!(
        bad_nan,
        Err(SmoothingSpecError::NonFiniteValue { .. })
    ));

    let bad_pole = pole_to_tau_ms(1.0, 48_000.0, 64, SmoothingMode::PerBlock);
    assert!(matches!(
        bad_pole,
        Err(SmoothingSpecError::InvalidCoefficient { .. })
    ));

    let bad_range = ParameterRange::new(5.0, 5.0);
    assert!(matches!(
        bad_range,
        Err(SmoothingSpecError::InvalidParameterRange { .. })
    ));
}
