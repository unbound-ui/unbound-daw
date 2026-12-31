use super::*;

#[test]
fn reference_matrix_passes_all_commercial_budgets() -> Result<(), DriverMatrixError> {
    let profiles = default_reference_profiles();
    let budgets = default_commercial_rt_budgets();
    let report = audit_driver_matrix(&profiles, &budgets)?;
    assert_eq!(report.entries.len(), profiles.len() * budgets.len());
    assert_eq!(report.blocked_count, 0);
    assert_eq!(report.unsupported_count, 0);
    assert!(report.gate_passed);
    assert_eq!(report.os_coverage.get("windows").copied(), Some(2));
    assert_eq!(report.os_coverage.get("macos").copied(), Some(1));
    assert_eq!(report.os_coverage.get("linux").copied(), Some(1));
    let summary = format_matrix_audit_summary(&report);
    assert!(summary.contains("驱动矩阵审计通过"));
    Ok(())
}

#[test]
fn deterministic_digest_is_stable_across_runs() -> Result<(), DriverMatrixError> {
    let profiles = default_reference_profiles();
    let budgets = default_commercial_rt_budgets();
    let first = audit_driver_matrix(&profiles, &budgets)?;
    let second = audit_driver_matrix(&profiles, &budgets)?;
    assert_eq!(first.summary_digest, second.summary_digest);
    assert_eq!(first.summary_digest.len(), 16);
    Ok(())
}

#[test]
fn rejects_cross_os_backend_mismatch() {
    let mut profile = match default_reference_profiles().into_iter().next() {
        Some(item) => item,
        None => return,
    };
    profile.os = OsPlatform::Linux;
    profile.backend = AudioDriverBackend::Asio;
    let err = validate_driver_profile(&profile);
    assert!(matches!(
        err,
        Err(DriverMatrixError::UnsupportedBackendForOs { .. })
    ));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("不支持音频驱动后端"));
    }
}

#[test]
fn detects_zero_alloc_and_nan_violations_as_blocked() -> Result<(), DriverMatrixError> {
    let mut profile = match default_reference_profiles().into_iter().next() {
        Some(item) => item,
        None => return Ok(()),
    };
    profile.measured_alloc_calls = 3;
    profile.measured_nan_inf_count = 2;
    let budget = RtMatrixBudget {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        max_round_trip_us: 1_800.0,
        max_xrun_count: 0,
        require_zero_alloc: true,
        require_hot_plug_recovery: true,
    };
    let result = audit_driver_entry(&profile, &budget)?;
    assert_eq!(result.status, CompatibilityStatus::Blocked);
    assert!(
        result
            .findings
            .iter()
            .any(|f| f.code == "RT_ALLOC_VIOLATION")
    );
    assert!(
        result
            .findings
            .iter()
            .any(|f| f.code == "NUMERIC_NAN_INF_DETECTED")
    );
    Ok(())
}

#[test]
fn marks_unsupported_sample_rate_and_buffer_range() -> Result<(), DriverMatrixError> {
    let mut profile = match default_reference_profiles().into_iter().next() {
        Some(item) => item,
        None => return Ok(()),
    };
    profile.supported_sample_rates_hz = vec![48_000];
    profile.min_buffer_frames = 128;
    let budget = RtMatrixBudget {
        sample_rate_hz: 96_000,
        buffer_frames: 64,
        max_round_trip_us: 580.0,
        max_xrun_count: 0,
        require_zero_alloc: true,
        require_hot_plug_recovery: true,
    };
    let result = audit_driver_entry(&profile, &budget)?;
    assert_eq!(result.status, CompatibilityStatus::Unsupported);
    assert_eq!(result.findings.len(), 2);
    Ok(())
}

#[test]
fn marks_degraded_when_latency_exceeds_budget_or_hot_plug_missing() -> Result<(), DriverMatrixError>
{
    let mut profile = match default_reference_profiles().into_iter().next() {
        Some(item) => item,
        None => return Ok(()),
    };
    profile.measured_round_trip_us = 1_950.0;
    profile.supports_hot_plug_recovery = false;
    let budget = RtMatrixBudget {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        max_round_trip_us: 1_800.0,
        max_xrun_count: 0,
        require_zero_alloc: true,
        require_hot_plug_recovery: true,
    };
    let result = audit_driver_entry(&profile, &budget)?;
    assert_eq!(result.status, CompatibilityStatus::Degraded);
    assert!(result.round_trip_overhead_ratio > 0.7);
    assert_eq!(result.findings.len(), 2);
    Ok(())
}

#[test]
fn rejects_duplicate_profile_ids_and_empty_inputs() {
    let budgets = default_commercial_rt_budgets();
    assert_eq!(
        audit_driver_matrix(&[], &budgets),
        Err(DriverMatrixError::EmptyProfiles)
    );
    let profiles = default_reference_profiles();
    assert_eq!(
        audit_driver_matrix(&profiles, &[]),
        Err(DriverMatrixError::EmptyBudgets)
    );
    if let Some(first) = profiles.into_iter().next() {
        let dup = vec![first.clone(), first];
        assert!(matches!(
            audit_driver_matrix(&dup, &budgets),
            Err(DriverMatrixError::DuplicateEntryKey { .. })
        ));
    }
}

#[test]
fn classifies_buffer_tiers_and_cycle_duration() -> Result<(), DriverMatrixError> {
    assert_eq!(classify_buffer_tier(32), BufferTier::UltraLow);
    assert_eq!(classify_buffer_tier(64), BufferTier::UltraLow);
    assert_eq!(classify_buffer_tier(128), BufferTier::Low);
    assert_eq!(classify_buffer_tier(256), BufferTier::Balanced);
    assert_eq!(classify_buffer_tier(512), BufferTier::Safe);
    let cycle = theoretical_cycle_us(48_000, 128)?;
    assert!((cycle - 2_666.666_666_666_666_5).abs() < 1e-6);
    Ok(())
}

#[test]
fn chinese_error_messages_cover_validation_failures() {
    let cases = [
        DriverMatrixError::EmptyProfileId.to_string(),
        DriverMatrixError::EmptyDeviceName.to_string(),
        DriverMatrixError::InvalidSampleRate { hz: 12_345 }.to_string(),
        DriverMatrixError::InvalidBufferFrames { frames: 100 }.to_string(),
        DriverMatrixError::InvalidChannelCount {
            input: 0,
            output: 0,
        }
        .to_string(),
        DriverMatrixError::InvalidBufferRange {
            min_frames: 512,
            max_frames: 64,
        }
        .to_string(),
        DriverMatrixError::InvalidLatencyMeasurement {
            round_trip_us: -1.0,
        }
        .to_string(),
        DriverMatrixError::InvalidBudgetLimit {
            max_round_trip_us: 0.0,
        }
        .to_string(),
    ];
    for text in cases {
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
