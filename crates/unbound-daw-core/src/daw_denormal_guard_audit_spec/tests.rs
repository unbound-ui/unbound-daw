use super::*;

#[test]
fn policy_validation_rejects_invalid_values() {
    let bad_sr = DenormalGuardPolicy::strict_realtime(1000.0);
    assert_eq!(
        bad_sr.validate(),
        Err(DenormalAuditError::InvalidSampleRate)
    );

    let mut bad_nan = DenormalGuardPolicy::strict_realtime(48000.0);
    bad_nan.peak_limit = f32::NAN;
    assert_eq!(
        bad_nan.validate(),
        Err(DenormalAuditError::NotFiniteParameter)
    );

    let mut bad_dc = DenormalGuardPolicy::strict_realtime(48000.0);
    bad_dc.dc_offset_value = bad_dc.silence_threshold;
    assert_eq!(bad_dc.validate(), Err(DenormalAuditError::InvalidDcOffset));

    let mut bad_ratio = DenormalGuardPolicy::strict_realtime(48000.0);
    bad_ratio.max_subnormal_ratio = 1.5;
    assert_eq!(
        bad_ratio.validate(),
        Err(DenormalAuditError::InvalidMaxRatio)
    );
}

#[test]
fn classify_and_sanitize_detects_subnormal_and_fatal_samples() {
    let policy = DenormalGuardPolicy::strict_realtime(48000.0);
    let sub = f32::from_bits(1);
    assert_eq!(classify_sample(sub, &policy), SampleAnomalyKind::Subnormal);
    assert_eq!(classify_sample(f32::NAN, &policy), SampleAnomalyKind::NaN);
    assert_eq!(
        classify_sample(f32::INFINITY, &policy),
        SampleAnomalyKind::PositiveInf
    );
    assert_eq!(
        classify_sample(f32::NEG_INFINITY, &policy),
        SampleAnomalyKind::NegativeInf
    );
    assert_eq!(
        classify_sample(9.0, &policy),
        SampleAnomalyKind::ExceedsPeakLimit
    );

    let mut buf = [
        0.25,
        sub,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        10.0,
        1.0e-8,
    ];
    let metrics = sanitize_block(&mut buf, &policy).is_ok();
    assert!(metrics);
    assert_eq!(buf[0], 0.25);
    assert_eq!(buf[1], 0.0);
    assert_eq!(buf[2], 0.0);
    assert_eq!(buf[3], 0.0);
    assert_eq!(buf[4], 0.0);
    assert_eq!(buf[5], 4.0);
    assert_eq!(buf[6], 0.0);
}

#[test]
fn readonly_audit_preserves_counts_and_rms() {
    let policy = DenormalGuardPolicy::offline_diagnostic(48000.0);
    let sub = f32::from_bits(2);
    let buf = [0.5_f32, -0.5, sub, f32::NAN];
    let res = audit_block_readonly(&buf, &policy);
    let Ok(metrics) = res else {
        assert!(false);
        return;
    };
    assert_eq!(metrics.sample_count, 4);
    assert_eq!(metrics.subnormal_count, 1);
    assert_eq!(metrics.nan_count, 1);
    assert_eq!(metrics.fatal_count(), 1);
    assert!((metrics.max_abs_peak - 0.5).abs() < 1.0e-6);
}

#[test]
fn add_dc_offset_mode_replaces_zero_and_subnormal() {
    let mut policy = DenormalGuardPolicy::strict_realtime(48000.0);
    policy.guard_mode = GuardMode::AddDcOffset;
    let sub = f32::from_bits(3);
    let mut buf = [0.0_f32, sub, 0.1];
    let Ok(metrics) = sanitize_block(&mut buf, &policy) else {
        assert!(false);
        return;
    };
    assert_eq!(metrics.sanitized_count, 2);
    assert_eq!(buf[0], policy.dc_offset_value);
    assert_eq!(buf[1], policy.dc_offset_value);
    assert_eq!(buf[2], 0.1);
}

#[test]
fn tail_decay_tracker_marks_stalled_after_limit() {
    let mut tracker = TailDecayTracker::new();
    tracker.observe_block(true, 2);
    tracker.observe_block(true, 2);
    assert!(!tracker.tail_stalled);
    tracker.observe_block(true, 2);
    assert!(tracker.tail_stalled);
    assert_eq!(tracker.peak_silent_streak, 3);
    tracker.observe_block(false, 2);
    assert_eq!(tracker.consecutive_silent_blocks, 0);
    assert_eq!(tracker.total_blocks, 4);
}

#[test]
fn report_aggregation_checksum_and_zh_rendering() {
    let policy = DenormalGuardPolicy::strict_realtime(48000.0);
    let Ok(mut report) = DenormalAuditReport::new(policy) else {
        assert!(false);
        return;
    };
    let clean_buf = [0.1_f32, -0.1, 0.2, -0.2];
    let Ok(m1) = audit_block_readonly(&clean_buf, &policy) else {
        assert!(false);
        return;
    };
    let mut t1 = TailDecayTracker::new();
    t1.observe_block(false, policy.max_tail_silent_blocks);
    let s1 = report.record_stage("混响输入", m1, t1);
    assert_eq!(s1, Ok(AuditStatus::Passed));

    let dup = report.record_stage("混响输入", m1, t1);
    assert_eq!(dup, Err(DenormalAuditError::DuplicateStageName));

    let bad_buf = [f32::from_bits(1), 0.0];
    let Ok(m2) = audit_block_readonly(&bad_buf, &policy) else {
        assert!(false);
        return;
    };
    let s2 = report.record_stage("滤波器反馈", m2, t1);
    assert_eq!(s2, Ok(AuditStatus::Failed));
    assert_eq!(report.overall_status, AuditStatus::Failed);
    assert_ne!(report.fnv1a_checksum(), 0);

    let text = report.render_summary_zh();
    assert!(text.contains("非规格化数防护与静默尾部衰减审计报告"));
    assert!(text.contains("混响输入"));
    assert!(text.contains("滤波器反馈"));
    assert!(text.contains("失败"));
}
