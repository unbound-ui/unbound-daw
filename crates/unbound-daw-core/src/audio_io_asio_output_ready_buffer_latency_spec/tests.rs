use super::{
    AsioBufferConstraints, AsioDriverCapability, AsioFutureSelector, AsioOutputReadyError,
    AsioOutputReadyRegistry, AsioSupportStatus, LatencyEvaluationPolicy, LatencyReductionMode,
    OutputReadyCoordinator, OutputReadyCycleState, OutputReadyNotifyOutcome,
    OutputReadyTimingConfig, evaluate_latency_breakdown, frames_to_micros,
};

fn build_sample_capability(
    supports_output_ready: bool,
) -> Result<AsioDriverCapability, AsioOutputReadyError> {
    let constraints = AsioBufferConstraints::new(64, 1024, 128, -1)?;
    let mut cap = AsioDriverCapability::new(
        "asio-pro-1".to_string(),
        "专业音频接口 ASIO".to_string(),
        2,
        48_000,
        8,
        8,
        32,
        48,
        16,
        constraints,
    )?;
    cap.record_probe(
        AsioFutureSelector::OutputReady,
        if supports_output_ready {
            AsioSupportStatus::Supported
        } else {
            AsioSupportStatus::Unsupported
        },
    );
    cap.record_probe(
        AsioFutureSelector::CanTimeInfo,
        AsioSupportStatus::Supported,
    );
    cap.record_probe(
        AsioFutureSelector::GetInternalBufferSamples,
        AsioSupportStatus::Unknown,
    );
    Ok(cap)
}

#[test]
fn buffer_constraints_validate_and_snap() {
    let pow2 = AsioBufferConstraints::new(64, 1024, 128, -1);
    assert!(pow2.is_ok());
    let Ok(pow2) = pow2 else {
        return;
    };
    assert!(pow2.validate_buffer_size(256).is_ok());
    assert!(pow2.validate_buffer_size(192).is_err());
    assert_eq!(pow2.nearest_valid_size(200), Ok(256));

    let linear = AsioBufferConstraints::new(32, 512, 160, 32);
    assert!(linear.is_ok());
    let Ok(linear) = linear else {
        return;
    };
    assert!(linear.validate_buffer_size(96).is_ok());
    assert!(linear.validate_buffer_size(100).is_err());
    assert_eq!(linear.nearest_valid_size(110), Ok(96));

    let fixed = AsioBufferConstraints::new(256, 256, 256, 0);
    assert!(fixed.is_ok());
    let Ok(fixed) = fixed else {
        return;
    };
    assert!(fixed.validate_buffer_size(256).is_ok());
    assert!(fixed.validate_buffer_size(128).is_err());
}

#[test]
fn selector_code_roundtrip_and_unknown_error() {
    let code = AsioFutureSelector::OutputReady.selector_code();
    assert_eq!(
        AsioFutureSelector::from_selector_code(code),
        Ok(AsioFutureSelector::OutputReady)
    );
    let err = AsioFutureSelector::from_selector_code(0x9999);
    assert!(matches!(
        err,
        Err(AsioOutputReadyError::UnsupportedSelector { selector: 0x9999 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的 ASIO 能力探测选择器"));
    }
}

#[test]
fn probe_summary_reports_confidence_and_fingerprint() {
    let cap = build_sample_capability(true);
    assert!(cap.is_ok());
    let Ok(mut cap) = cap else {
        return;
    };
    let summary_a = cap.probe_summary();
    assert_eq!(summary_a.supported_count, 2);
    assert_eq!(summary_a.unknown_count, 1);
    assert!(summary_a.output_ready_usable);
    assert_eq!(summary_a.probe_confidence_percent, 66);

    cap.record_probe(
        AsioFutureSelector::GetInternalBufferSamples,
        AsioSupportStatus::Supported,
    );
    let summary_b = cap.probe_summary();
    assert_eq!(summary_b.probe_confidence_percent, 100);
    assert_ne!(summary_a.fingerprint_u64, summary_b.fingerprint_u64);
}

#[test]
fn latency_breakdown_single_buffer_savings_and_fallback() {
    let policy = LatencyEvaluationPolicy {
        require_output_ready_probe: true,
        min_safety_margin_frames: 16,
        max_allowed_round_trip_us: 10_000,
    };

    let cap_ok = build_sample_capability(true);
    assert!(cap_ok.is_ok());
    let Ok(cap_ok) = cap_ok else {
        return;
    };
    let breakdown = evaluate_latency_breakdown(
        &cap_ok,
        128,
        LatencyReductionMode::SingleBufferSavings,
        &policy,
    );
    assert!(breakdown.is_ok());
    let Ok(breakdown) = breakdown else {
        return;
    };
    assert_eq!(breakdown.output_ready_saved_frames, 128);
    assert_eq!(
        breakdown.applied_mode,
        LatencyReductionMode::SingleBufferSavings
    );
    assert_eq!(breakdown.effective_output_latency_frames, 48 + 16 + 128);
    assert_eq!(
        breakdown.round_trip_latency_us,
        frames_to_micros(breakdown.effective_round_trip_frames, 48_000).unwrap_or(0)
    );
    assert!(breakdown.meets_safety_margin);
    assert!(breakdown.within_round_trip_budget);

    let cap_no = build_sample_capability(false);
    assert!(cap_no.is_ok());
    let Ok(cap_no) = cap_no else {
        return;
    };
    let fallback = evaluate_latency_breakdown(
        &cap_no,
        128,
        LatencyReductionMode::SingleBufferSavings,
        &policy,
    );
    assert!(fallback.is_ok());
    let Ok(fallback) = fallback else {
        return;
    };
    assert_eq!(fallback.output_ready_saved_frames, 0);
    assert_eq!(
        fallback.applied_mode,
        LatencyReductionMode::DisabledDoubleBuffered
    );
}

#[test]
fn coordinator_early_notify_and_duplicate_rejection() {
    let cap = build_sample_capability(true);
    assert!(cap.is_ok());
    let Ok(cap) = cap else {
        return;
    };
    let config = OutputReadyTimingConfig::default();
    let coord = OutputReadyCoordinator::new(cap, config);
    assert!(coord.is_ok());
    let Ok(mut coord) = coord else {
        return;
    };

    assert!(coord.begin_cycle(1, 1_000, 128).is_ok());
    let outcome = coord.notify_output_ready(3_200);
    assert!(matches!(
        outcome,
        Ok(OutputReadyNotifyOutcome::EarlyNotified {
            cycle_id: 1,
            saved_frames: 128,
            ..
        })
    ));

    let dup = coord.notify_output_ready(3_300);
    assert!(matches!(
        dup,
        Err(AsioOutputReadyError::AlreadyNotifiedInCycle { cycle_id: 1 })
    ));

    let report = coord.finish_cycle(3_600);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.final_state, OutputReadyCycleState::Completed);
    assert_eq!(report.saved_frames, 128);
    assert_eq!(coord.snapshot().total_early_notifies, 1);
}

#[test]
fn coordinator_miss_triggers_cooldown_fallback() {
    let cap = build_sample_capability(true);
    assert!(cap.is_ok());
    let Ok(cap) = cap else {
        return;
    };
    let config = OutputReadyTimingConfig {
        early_notify_enabled: true,
        lead_margin_us: 100,
        max_late_overrun_us: 200,
        auto_disable_after_misses: 2,
        cooldown_cycles: 1,
        max_history_entries: 4,
    };
    let coord = OutputReadyCoordinator::new(cap, config);
    assert!(coord.is_ok());
    let Ok(mut coord) = coord else {
        return;
    };

    assert!(coord.begin_cycle(1, 0, 128).is_ok());
    assert!(matches!(
        coord.notify_output_ready(2_650),
        Ok(OutputReadyNotifyOutcome::LateAcceptedFallback { cycle_id: 1, .. })
    ));
    assert!(coord.finish_cycle(2_700).is_ok());

    assert!(coord.begin_cycle(2, 3_000, 128).is_ok());
    assert!(matches!(
        coord.notify_output_ready(5_900),
        Err(AsioOutputReadyError::MissedDeadline { .. })
    ));
    assert!(coord.finish_cycle(6_000).is_ok());
    assert_eq!(coord.snapshot().cooldown_remaining, 1);

    assert!(coord.begin_cycle(3, 6_000, 128).is_ok());
    assert!(matches!(
        coord.notify_output_ready(7_000),
        Ok(OutputReadyNotifyOutcome::DisabledFallback { cycle_id: 3 })
    ));
    assert!(coord.finish_cycle(8_600).is_ok());
    assert_eq!(coord.snapshot().cooldown_remaining, 0);
}

#[test]
fn registry_lock_protection_and_query() {
    let registry = AsioOutputReadyRegistry::new(2);
    assert!(registry.is_ok());
    let Ok(mut registry) = registry else {
        return;
    };
    let cap = build_sample_capability(false);
    assert!(cap.is_ok());
    let Ok(cap) = cap else {
        return;
    };

    assert!(registry.register_driver(cap).is_ok());
    assert!(registry.output_ready_capable_drivers().is_empty());

    assert!(
        registry
            .update_probe(
                "asio-pro-1",
                AsioFutureSelector::OutputReady,
                AsioSupportStatus::Supported,
            )
            .is_ok()
    );
    assert_eq!(
        registry.output_ready_capable_drivers(),
        vec!["asio-pro-1".to_string()]
    );

    let fp_before = registry.fingerprint_u64();
    assert!(registry.set_driver_locked("asio-pro-1", true).is_ok());
    let fp_after = registry.fingerprint_u64();
    assert_ne!(fp_before, fp_after);

    let locked_err = registry.update_probe(
        "asio-pro-1",
        AsioFutureSelector::CanTimeInfo,
        AsioSupportStatus::Unsupported,
    );
    assert!(matches!(
        locked_err,
        Err(AsioOutputReadyError::DriverLocked { .. })
    ));
    if let Err(e) = locked_err {
        assert!(e.to_string().contains("处于锁定状态"));
    }
}
