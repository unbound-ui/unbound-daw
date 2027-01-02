use super::{
    AttrDriftKind, AuditCase, LowLatencyConstraints, LowLatencyProfile, PrebufMode, PulseAttrField,
    PulseBufferAttr, PulseErrorCode, PulseSampleFormat, PulseStreamFlags, PulseStreamFormat,
    RenegotiationAction, RenegotiationPolicy, ServerLimits, UnderrunRenegotiator,
    audit_buffer_attr_matrix, plan_custom_buffer_attr, plan_low_latency_attr,
    reconcile_server_attr, validate_buffer_attr,
};

fn stereo_48k_f32() -> Result<PulseStreamFormat, String> {
    PulseStreamFormat::new(48_000, 2, PulseSampleFormat::F32Le)
        .map_err(|e| format!("构造 48kHz 立体声格式失败: {e}"))
}

fn default_server_limits() -> ServerLimits {
    ServerLimits {
        min_sink_latency_us: 2_000,
        max_sink_latency_us: 60_000,
        max_memblock_bytes: 2 * 1024 * 1024,
    }
}

#[test]
fn test_format_validation_and_frame_alignment() -> Result<(), String> {
    let err_sr = PulseStreamFormat::new(4_000, 2, PulseSampleFormat::S16Le);
    assert!(matches!(
        err_sr,
        Err(ref e) if e.code == PulseErrorCode::InvalidSampleRate && e.to_string().contains("采样率")
    ));

    let err_ch = PulseStreamFormat::new(48_000, 0, PulseSampleFormat::S16Le);
    assert!(matches!(
        err_ch,
        Err(ref e) if e.code == PulseErrorCode::InvalidChannelCount && e.to_string().contains("声道数")
    ));

    let fmt = stereo_48k_f32()?;
    assert_eq!(fmt.frame_bytes(), 8);
    assert_eq!(fmt.bytes_per_second().map_err(|e| e.to_string())?, 384_000);
    assert_eq!(fmt.align_up_bytes(13).map_err(|e| e.to_string())?, 16);
    assert_eq!(fmt.align_down_bytes(13), 8);
    let bytes_10ms = fmt
        .micros_to_aligned_bytes(10_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(bytes_10ms, 3_840);
    assert_eq!(fmt.bytes_to_frames(bytes_10ms), 480);
    assert_eq!(
        fmt.bytes_to_micros(bytes_10ms).map_err(|e| e.to_string())?,
        10_000
    );
    Ok(())
}

#[test]
fn test_plan_low_latency_profiles_and_validation() -> Result<(), String> {
    let fmt = stereo_48k_f32()?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();

    let summary = plan_low_latency_attr(
        fmt,
        LowLatencyProfile::StudioMonitoring,
        PrebufMode::TlengthMinusMinreq,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(summary.attr.tlength, 3_840);
    assert_eq!(summary.attr.minreq, 1_280);
    assert_eq!(summary.attr.prebuf, 2_560);
    assert_eq!(summary.attr.maxlength, 7_680);
    assert_eq!(summary.periods_in_tlength, 3);
    assert_eq!(summary.headroom_ratio_percent, 200);
    assert_eq!(summary.tlength_us, 10_000);

    let zero_prebuf = plan_low_latency_attr(
        fmt,
        LowLatencyProfile::UltraLowLatency,
        PrebufMode::DisabledZero,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(zero_prebuf.attr.prebuf, 0);
    assert_eq!(zero_prebuf.periods_in_tlength, 2);
    Ok(())
}

#[test]
fn test_validate_rejects_misaligned_ordering_and_deadlock() -> Result<(), String> {
    let fmt = stereo_48k_f32()?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();

    let unaligned = PulseBufferAttr {
        maxlength: 7_680,
        tlength: 3_841,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let res_align = validate_buffer_attr(fmt, unaligned, flags, constraints);
    assert!(matches!(
        res_align,
        Err(ref e) if e.code == PulseErrorCode::UnalignedBufferAttribute
    ));

    let bad_order = PulseBufferAttr {
        maxlength: 3_200,
        tlength: 3_840,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let res_order = validate_buffer_attr(fmt, bad_order, flags, constraints);
    assert!(matches!(
        res_order,
        Err(ref e) if e.code == PulseErrorCode::OrderingViolation
    ));

    let deadlock_attr = PulseBufferAttr {
        maxlength: 4_480,
        tlength: 3_840,
        prebuf: 3_840,
        minreq: 1_280,
    };
    let mut relaxed_headroom = constraints;
    relaxed_headroom.min_headroom_ratio_percent = 100;
    let res_deadlock = validate_buffer_attr(fmt, deadlock_attr, flags, relaxed_headroom);
    assert!(matches!(
        res_deadlock,
        Err(ref e) if e.code == PulseErrorCode::PrebufDeadlockRisk && e.to_string().contains("死锁")
    ));

    let auto_attr = PulseBufferAttr {
        maxlength: PulseBufferAttr::auto_sentinel(),
        tlength: 3_840,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let res_auto = validate_buffer_attr(fmt, auto_attr, flags, constraints);
    assert!(matches!(
        res_auto,
        Err(ref e) if e.code == PulseErrorCode::AutoSentinelDisallowed
    ));

    let mut no_adjust = flags;
    no_adjust.adjust_latency = false;
    let valid_attr = PulseBufferAttr {
        maxlength: 7_680,
        tlength: 3_840,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let res_flag = validate_buffer_attr(fmt, valid_attr, no_adjust, constraints);
    assert!(matches!(
        res_flag,
        Err(ref e) if e.code == PulseErrorCode::AdjustLatencyRequired
    ));
    Ok(())
}

#[test]
fn test_reconcile_server_attr_drifts_and_limits() -> Result<(), String> {
    let fmt = stereo_48k_f32()?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();
    let limits = default_server_limits();

    let requested = PulseBufferAttr {
        maxlength: PulseBufferAttr::auto_sentinel(),
        tlength: 3_840,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let actual_ok = PulseBufferAttr {
        maxlength: 11_520,
        tlength: 5_760,
        prebuf: 2_560,
        minreq: 960,
    };

    let report = reconcile_server_attr(fmt, requested, actual_ok, flags, limits, constraints)
        .map_err(|e| e.to_string())?;
    assert!(report.satisfies_constraints);
    assert_eq!(report.tlength_delta_us, 5_000);
    assert_eq!(
        report.field_drifts.get(&PulseAttrField::Maxlength),
        Some(&AttrDriftKind::ResolvedFromAuto)
    );
    assert_eq!(
        report.field_drifts.get(&PulseAttrField::Tlength),
        Some(&AttrDriftKind::ExpandedByServer)
    );
    assert_eq!(
        report.field_drifts.get(&PulseAttrField::Prebuf),
        Some(&AttrDriftKind::ExactMatch)
    );
    assert_eq!(
        report.field_drifts.get(&PulseAttrField::Minreq),
        Some(&AttrDriftKind::ShrunkByServer)
    );

    let actual_over_limit = PulseBufferAttr {
        maxlength: 3 * 1024 * 1024,
        tlength: 5_760,
        prebuf: 2_560,
        minreq: 1_280,
    };
    let report_reject = reconcile_server_attr(
        fmt,
        requested,
        actual_over_limit,
        flags,
        limits,
        constraints,
    )
    .map_err(|e| e.to_string())?;
    assert!(!report_reject.satisfies_constraints);
    assert!(matches!(
        report_reject.rejection_reason,
        Some(ref e) if e.code == PulseErrorCode::MaxlengthCapExceeded
    ));
    Ok(())
}

#[test]
fn test_underrun_renegotiator_step_up_cooldown_and_recovery() -> Result<(), String> {
    let fmt = stereo_48k_f32()?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();
    let limits = default_server_limits();
    let policy = RenegotiationPolicy::daw_default();

    let initial = plan_low_latency_attr(
        fmt,
        LowLatencyProfile::StudioMonitoring,
        PrebufMode::TlengthMinusMinreq,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?;

    let mut reneg =
        UnderrunRenegotiator::new(fmt, initial.attr, flags, constraints, limits, policy)
            .map_err(|e| e.to_string())?;

    let d1 = reneg
        .record_underrun(1_000_000, 128)
        .map_err(|e| e.to_string())?;
    assert_eq!(d1.action, RenegotiationAction::ObserveOnly);
    assert!(d1.next_attr.is_none());

    let d2 = reneg
        .record_underrun(1_200_000, 256)
        .map_err(|e| e.to_string())?;
    assert_eq!(d2.action, RenegotiationAction::StepUpBuffer);
    assert_eq!(d2.attempt_index, 1);
    assert!(d2.changed_fields.contains(&PulseAttrField::Tlength));
    let stepped_up = match d2.next_attr {
        Some(a) => a,
        None => return Err("扩容决策未返回新缓冲属性".to_string()),
    };
    assert!(stepped_up.tlength > initial.attr.tlength);

    let d3 = reneg
        .record_underrun(1_400_000, 128)
        .map_err(|e| e.to_string())?;
    assert_eq!(d3.action, RenegotiationAction::HoldCooldown);

    let early_rec = reneg
        .evaluate_recovery(5_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(early_rec.action, RenegotiationAction::HoldCooldown);

    let rec1 = reneg
        .evaluate_recovery(15_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(rec1.action, RenegotiationAction::StepDownBuffer);
    assert!(reneg.current_attr().tlength < stepped_up.tlength);

    let rec2 = reneg
        .evaluate_recovery(30_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(rec2.action, RenegotiationAction::StepDownBuffer);
    assert_eq!(reneg.current_attr(), initial.attr);

    let rec3 = reneg
        .evaluate_recovery(45_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(rec3.action, RenegotiationAction::ObserveOnly);
    assert_eq!(
        reneg
            .action_histogram()
            .get(&RenegotiationAction::StepUpBuffer),
        Some(&1)
    );
    assert_eq!(
        reneg
            .action_histogram()
            .get(&RenegotiationAction::StepDownBuffer),
        Some(&2)
    );
    Ok(())
}

#[test]
fn test_underrun_budget_exhaustion_and_non_monotonic_ts() -> Result<(), String> {
    let fmt = stereo_48k_f32()?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();
    let limits = default_server_limits();
    let mut policy = RenegotiationPolicy::daw_default();
    policy.escalation_threshold = 1;
    policy.cooldown_us = 100_000;
    policy.max_renegotiation_attempts = 1;

    let initial = plan_custom_buffer_attr(
        fmt,
        10_000,
        3,
        200,
        PrebufMode::TlengthMinusMinreq,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?;

    let mut reneg =
        UnderrunRenegotiator::new(fmt, initial.attr, flags, constraints, limits, policy)
            .map_err(|e| e.to_string())?;

    let first = reneg
        .record_underrun(500_000, 64)
        .map_err(|e| e.to_string())?;
    assert_eq!(first.action, RenegotiationAction::StepUpBuffer);

    let non_mono = reneg.record_underrun(400_000, 64);
    assert!(matches!(
        non_mono,
        Err(ref e) if e.code == PulseErrorCode::NonMonotonicTimestamp
    ));

    let exhausted = reneg
        .record_underrun(800_000, 64)
        .map_err(|e| e.to_string())?;
    assert_eq!(exhausted.action, RenegotiationAction::ExhaustedBudget);
    assert_eq!(reneg.attempts_used(), 1);
    Ok(())
}

#[test]
fn test_audit_buffer_attr_matrix_summary() -> Result<(), String> {
    let fmt_48 = stereo_48k_f32()?;
    let fmt_96 = PulseStreamFormat::new(96_000, 2, PulseSampleFormat::S24In32Le)
        .map_err(|e| e.to_string())?;
    let flags = PulseStreamFlags::low_latency_default();
    let constraints = LowLatencyConstraints::daw_default();

    let ok_48 = plan_low_latency_attr(
        fmt_48,
        LowLatencyProfile::StudioMonitoring,
        PrebufMode::TlengthMinusMinreq,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?
    .attr;

    let ok_96 = plan_low_latency_attr(
        fmt_96,
        LowLatencyProfile::UltraLowLatency,
        PrebufMode::MatchTlength,
        flags,
        constraints,
    )
    .map_err(|e| e.to_string())?
    .attr;

    let cases = vec![
        AuditCase {
            case_id: "case_48k_ok".to_string(),
            format: fmt_48,
            attr: ok_48,
            flags,
        },
        AuditCase {
            case_id: "case_96k_ok".to_string(),
            format: fmt_96,
            attr: ok_96,
            flags,
        },
        AuditCase {
            case_id: "case_bad_minreq_ratio".to_string(),
            format: fmt_48,
            attr: PulseBufferAttr {
                maxlength: 7_680,
                tlength: 3_840,
                prebuf: 0,
                minreq: 2_560,
            },
            flags,
        },
        AuditCase {
            case_id: "case_zero_tlength".to_string(),
            format: fmt_48,
            attr: PulseBufferAttr {
                maxlength: 7_680,
                tlength: 0,
                prebuf: 0,
                minreq: 1_280,
            },
            flags,
        },
    ];

    let report = audit_buffer_attr_matrix(&cases, constraints).map_err(|e| e.to_string())?;
    assert_eq!(report.passed_cases, vec!["case_48k_ok", "case_96k_ok"]);
    assert_eq!(report.rejected_cases.len(), 2);
    assert!(report.valid_sample_rates_hz.contains(&48_000));
    assert!(report.valid_sample_rates_hz.contains(&96_000));
    assert_eq!(
        report
            .error_distribution
            .get(&PulseErrorCode::MinreqRatioExceeded),
        Some(&1)
    );
    assert_eq!(
        report
            .error_distribution
            .get(&PulseErrorCode::ZeroFieldDisallowed),
        Some(&1)
    );
    Ok(())
}
