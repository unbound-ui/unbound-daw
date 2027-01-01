use super::{
    AuditError, AuditPolicy, AuditVerdict, CircuitBreaker, CircuitState, FloatAnomalyKind,
    FtzDazMode, PipelineAuditReport, SanitizeAction, StageDescriptor, classify_sample,
    compute_report_checksum, inspect_and_sanitize_block, inspect_block_readonly,
    is_effective_subnormal, is_mode_compliant,
};

fn rt_descriptor(stage_id: &str, frames: usize, channels: usize) -> StageDescriptor {
    StageDescriptor {
        stage_id: stage_id.to_string(),
        sample_rate_hz: 48_000,
        block_frames: frames,
        channels,
        is_realtime: true,
        ftz_daz_mode: FtzDazMode::FtzAndDaz,
    }
}

#[test]
fn classify_detects_all_anomaly_kinds() {
    let threshold = 1.0e-30_f32;
    assert_eq!(
        classify_sample(f32::NAN, threshold),
        Some(FloatAnomalyKind::NaN)
    );
    assert_eq!(
        classify_sample(f32::INFINITY, threshold),
        Some(FloatAnomalyKind::PositiveInf)
    );
    assert_eq!(
        classify_sample(f32::NEG_INFINITY, threshold),
        Some(FloatAnomalyKind::NegativeInf)
    );
    assert_eq!(
        classify_sample(1.0e-40_f32, threshold),
        Some(FloatAnomalyKind::Subnormal)
    );
    assert_eq!(
        classify_sample(1.0e-32_f32, threshold),
        Some(FloatAnomalyKind::Subnormal)
    );
    assert_eq!(classify_sample(0.0_f32, threshold), None);
    assert_eq!(classify_sample(-0.5_f32, threshold), None);
    assert!(!is_effective_subnormal(0.0_f32, threshold));
    assert!(!is_effective_subnormal(f32::NAN, threshold));
    assert!(is_effective_subnormal(1.0e-38_f32, threshold));
}

#[test]
fn policy_and_descriptor_validation_return_chinese_errors() {
    let mut bad_policy = AuditPolicy::strict_realtime();
    bad_policy.subnormal_flush_threshold = f32::NAN;
    let err = bad_policy.validate();
    assert!(matches!(
        err,
        Err(AuditError::InvalidSubnormalThreshold { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("非规格化"));
    }

    let mut bad_limit = AuditPolicy::strict_realtime();
    bad_limit.clamp_abs_limit = 0.0_f32;
    assert!(matches!(
        bad_limit.validate(),
        Err(AuditError::InvalidClampLimit { .. })
    ));

    let mut bad_trip = AuditPolicy::strict_realtime();
    bad_trip.trip_after_consecutive_fault_blocks = 0;
    assert!(matches!(
        bad_trip.validate(),
        Err(AuditError::InvalidTripThreshold { value: 0 })
    ));

    let mut bad_recover = AuditPolicy::strict_realtime();
    bad_recover.recover_after_clean_blocks = 0;
    assert!(matches!(
        bad_recover.validate(),
        Err(AuditError::InvalidRecoverThreshold { value: 0 })
    ));

    let bad_stage = StageDescriptor {
        stage_id: "   ".to_string(),
        sample_rate_hz: 48_000,
        block_frames: 64,
        channels: 2,
        is_realtime: true,
        ftz_daz_mode: FtzDazMode::FtzAndDaz,
    };
    assert!(matches!(
        bad_stage.validate(),
        Err(AuditError::EmptyStageId)
    ));
}

#[test]
fn inspect_readonly_and_sanitize_block_handle_faults() -> Result<(), AuditError> {
    let policy = AuditPolicy::strict_realtime();
    let desc = rt_descriptor("eq_band_1", 4, 2);
    let mut samples = vec![
        0.25_f32,
        1.0e-40_f32,
        f32::INFINITY,
        -20.0_f32,
        f32::NAN,
        f32::NEG_INFINITY,
        0.5_f32,
        -0.25_f32,
    ];

    let readonly = inspect_block_readonly(&desc, &policy, &samples)?;
    assert_eq!(readonly.nan_count, 1);
    assert_eq!(readonly.pos_inf_count, 1);
    assert_eq!(readonly.neg_inf_count, 1);
    assert_eq!(readonly.inf_count(), 2);
    assert_eq!(readonly.subnormal_count, 1);
    assert_eq!(readonly.first_fault_index, Some(4));
    assert_eq!(readonly.first_fault_kind, Some(FloatAnomalyKind::NaN));
    assert!(readonly.has_fatal());

    let (sanitized, action) = inspect_and_sanitize_block(&desc, &policy, &mut samples)?;
    assert_eq!(sanitized.nan_count, 1);
    assert_eq!(sanitized.flushed_count, 4);
    assert_eq!(sanitized.clamped_count, 1);
    assert_eq!(action, SanitizeAction::MuteBlock);
    assert!(samples.iter().all(|s| *s == 0.0_f32));
    Ok(())
}

#[test]
fn sanitize_block_flush_and_clamp_modes() -> Result<(), AuditError> {
    let policy = AuditPolicy::strict_realtime();
    let desc = rt_descriptor("master_bus", 2, 2);

    let mut subnormal_buf = vec![0.1_f32, 1.0e-35_f32, -0.2_f32, 0.3_f32];
    let (counts, action) = inspect_and_sanitize_block(&desc, &policy, &mut subnormal_buf)?;
    assert_eq!(counts.subnormal_count, 1);
    assert_eq!(counts.flushed_count, 1);
    assert_eq!(action, SanitizeAction::FlushToZero);
    assert_eq!(subnormal_buf[1], 0.0_f32);

    let mut hot_buf = vec![0.1_f32, 32.0_f32, -40.0_f32, 0.0_f32];
    let (hot_counts, hot_action) = inspect_and_sanitize_block(&desc, &policy, &mut hot_buf)?;
    assert_eq!(hot_counts.clamped_count, 2);
    assert_eq!(hot_action, SanitizeAction::ClampToLimit);
    assert_eq!(hot_buf[1], policy.clamp_abs_limit);
    assert_eq!(hot_buf[2], -policy.clamp_abs_limit);
    Ok(())
}

#[test]
fn circuit_breaker_lifecycle_and_ftz_daz_enforcement() -> Result<(), AuditError> {
    let mut policy = AuditPolicy::strict_realtime();
    policy.trip_after_consecutive_fault_blocks = 2;
    policy.recover_after_clean_blocks = 2;
    let mut breaker = CircuitBreaker::new(policy.clone())?;
    let desc = rt_descriptor("comp_1", 2, 1);

    let clean = inspect_block_readonly(&desc, &policy, &[0.1_f32, -0.1_f32])?;
    let tr0 = breaker.record_block(&clean, FtzDazMode::Disabled, true);
    assert_eq!(tr0.to, CircuitState::Degraded);
    assert!(tr0.reason_zh.contains("FTZ/DAZ"));

    let tr1 = breaker.record_block(&clean, FtzDazMode::FtzAndDaz, true);
    assert_eq!(tr1.to, CircuitState::Closed);

    let fault = inspect_block_readonly(&desc, &policy, &[f32::NAN, 0.0_f32])?;
    let tr2 = breaker.record_block(&fault, FtzDazMode::FtzAndDaz, true);
    assert_eq!(tr2.to, CircuitState::Degraded);
    assert_eq!(breaker.consecutive_fault_blocks(), 1);

    let tr3 = breaker.record_block(&fault, FtzDazMode::FtzAndDaz, true);
    assert_eq!(tr3.to, CircuitState::Open);
    assert_eq!(breaker.total_trips(), 1);

    let invalid_reopen = breaker.record_block(&clean, FtzDazMode::FtzAndDaz, true);
    assert_eq!(invalid_reopen.to, CircuitState::Open);

    let half = breaker.enter_half_open()?;
    assert_eq!(half.to, CircuitState::HalfOpen);
    assert!(matches!(
        breaker.enter_half_open(),
        Err(AuditError::InvalidCircuitTransition { .. })
    ));

    let probe1 = breaker.record_block(&clean, FtzDazMode::FtzAndDaz, true);
    assert_eq!(probe1.to, CircuitState::HalfOpen);
    let probe2 = breaker.record_block(&clean, FtzDazMode::FtzAndDaz, true);
    assert_eq!(probe2.to, CircuitState::Closed);
    assert_eq!(breaker.state(), CircuitState::Closed);

    breaker.force_reset();
    assert_eq!(breaker.total_trips(), 1);
    assert!(breaker.last_reason_zh().is_some());
    Ok(())
}

#[test]
fn pipeline_report_digest_is_deterministic_and_localized() -> Result<(), AuditError> {
    let policy = AuditPolicy::strict_realtime();
    let mut report_a = PipelineAuditReport::new("run-2027-01-01", policy.clone())?;
    let mut report_b = PipelineAuditReport::new("run-2027-01-01", policy.clone())?;

    let stage_1 = rt_descriptor("track_01_fx", 2, 1);
    let stage_2 = StageDescriptor {
        stage_id: "track_02_synth".to_string(),
        sample_rate_hz: 48_000,
        block_frames: 2,
        channels: 1,
        is_realtime: true,
        ftz_daz_mode: FtzDazMode::FtzOnly,
    };

    let clean = inspect_block_readonly(&stage_1, &policy, &[0.2_f32, -0.2_f32])?;
    let fault = inspect_block_readonly(&stage_2, &policy, &[f32::INFINITY, 0.0_f32])?;

    report_a.record_stage_block(
        &stage_1,
        &clean,
        SanitizeAction::PassThrough,
        CircuitState::Closed,
    )?;
    report_a.record_stage_block(
        &stage_2,
        &fault,
        SanitizeAction::MuteBlock,
        CircuitState::Open,
    )?;

    report_b.record_stage_block(
        &stage_2,
        &fault,
        SanitizeAction::MuteBlock,
        CircuitState::Open,
    )?;
    report_b.record_stage_block(
        &stage_1,
        &clean,
        SanitizeAction::PassThrough,
        CircuitState::Closed,
    )?;

    let digest_a = report_a.finalize()?;
    let digest_b = report_b.finalize()?;
    assert_eq!(digest_a.manifest_checksum, digest_b.manifest_checksum);
    assert_eq!(digest_a.verdict, AuditVerdict::Tripped);
    assert!(!digest_a.verdict.is_pass());
    assert_eq!(digest_a.tripped_stages, vec!["track_02_synth".to_string()]);
    assert_eq!(
        digest_a.ftz_daz_non_compliant_stages,
        vec!["track_02_synth".to_string()]
    );

    let md = digest_a.render_markdown_zh();
    assert!(md.contains("DSP 浮点异常巡检与熔断报告"));
    assert!(md.contains("熔断失败"));
    assert!(md.contains("track_02_synth"));

    let empty_report = PipelineAuditReport::new("empty-run", policy)?;
    assert!(matches!(
        empty_report.finalize(),
        Err(AuditError::EmptyReport)
    ));

    assert!(is_mode_compliant(
        FtzDazMode::FtzAndDaz,
        FtzDazMode::FtzOnly
    ));
    assert!(!is_mode_compliant(
        FtzDazMode::FtzOnly,
        FtzDazMode::FtzAndDaz
    ));
    assert_eq!(
        compute_report_checksum("abc"),
        compute_report_checksum("abc")
    );
    Ok(())
}

#[test]
fn buffer_mismatch_and_offline_policy_behave_as_specified() -> Result<(), AuditError> {
    let policy = AuditPolicy::offline_analysis();
    let desc = rt_descriptor("offline_bounce", 4, 2);
    let err = inspect_block_readonly(&desc, &policy, &[0.0_f32; 4]);
    assert!(matches!(
        err,
        Err(AuditError::BufferLengthMismatch {
            expected: 8,
            actual: 4
        })
    ));

    let samples = [
        1.0e-40_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
        0.0_f32,
    ];
    let counts = inspect_block_readonly(&desc, &policy, &samples)?;
    let mut breaker = CircuitBreaker::new(policy)?;
    let tr = breaker.record_block(&counts, FtzDazMode::Disabled, false);
    assert_eq!(tr.to, CircuitState::Closed);
    Ok(())
}
