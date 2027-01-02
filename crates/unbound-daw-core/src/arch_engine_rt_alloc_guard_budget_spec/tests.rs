use super::{
    AlertSeverity, AllocEvent, AllocOpKind, BudgetPolicy, CallbackPhase, GuardMode, RtGuardMonitor,
    SpecError,
};
use std::collections::BTreeMap;

#[test]
fn budget_math_matches_48khz_128frames() -> Result<(), SpecError> {
    let policy = BudgetPolicy::default_low_latency(48_000, 128)?;
    let period = policy.period_ns()?;
    let usable = policy.usable_budget_ns()?;
    assert_eq!(period, 2_666_666);
    assert_eq!(usable, 2_133_332);
    let dsp = policy.phase_budget_ns(CallbackPhase::DspGraph)?;
    assert_eq!(dsp, 682_666);
    assert!(policy.guard_mode().blocks_allocation());
    Ok(())
}

#[test]
fn rejects_invalid_policy_parameters() {
    assert_eq!(
        BudgetPolicy::default_low_latency(4_000, 128),
        Err(SpecError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );
    assert_eq!(
        BudgetPolicy::default_low_latency(48_000, 8),
        Err(SpecError::InvalidBufferFrames { buffer_frames: 8 })
    );
    let policy_res = BudgetPolicy::default_low_latency(48_000, 128);
    assert!(policy_res.is_ok());
    if let Ok(mut policy) = policy_res {
        assert_eq!(
            policy.set_thresholds_bps(7000, 6000, 9000, 10000),
            Err(SpecError::InvalidThresholdOrder)
        );
        assert_eq!(
            policy.set_phase_share_bps(CallbackPhase::PluginHost, 9000),
            Err(SpecError::InvalidPhaseShareSum { sum_bps: 16000 })
        );
        assert_eq!(
            policy.set_usable_ratio_bps(500),
            Err(SpecError::InvalidUsableRatio { ratio_bps: 500 })
        );
        assert_eq!(
            policy.set_rolling_window_size(0),
            Err(SpecError::InvalidWindowSize { window_size: 0 })
        );
        assert_eq!(
            policy.set_consecutive_escalation(0),
            Err(SpecError::InvalidConsecutiveLimit { limit: 0 })
        );
        assert_eq!(
            policy.set_max_event_records(0),
            Err(SpecError::InvalidMaxEventRecords { max_records: 0 })
        );
    }
}

#[test]
fn strict_guard_blocks_and_escalates_alloc_violation() -> Result<(), SpecError> {
    let policy = BudgetPolicy::default_low_latency(48_000, 256)?;
    let mut monitor = RtGuardMonitor::new(policy)?;
    monitor.register_rt_thread(7)?;
    let seq = monitor.begin_callback(7)?;

    let blocked = monitor.record_alloc_attempt(AllocEvent {
        event_id: 101,
        thread_id: 7,
        callback_seq: seq,
        phase: CallbackPhase::PluginHost,
        op: AllocOpKind::Alloc,
        bytes: 512,
        align: 16,
        blocked: false,
    })?;
    assert!(blocked);

    let dup = monitor.record_alloc_attempt(AllocEvent {
        event_id: 101,
        thread_id: 7,
        callback_seq: seq,
        phase: CallbackPhase::PluginHost,
        op: AllocOpKind::Alloc,
        bytes: 512,
        align: 16,
        blocked: false,
    });
    assert_eq!(dup, Err(SpecError::DuplicateEventId { event_id: 101 }));

    let mut timings = BTreeMap::new();
    timings.insert(CallbackPhase::DspGraph, 200_000);
    let report = monitor.end_callback(seq, 7, &timings)?;
    assert_eq!(report.base_severity, AlertSeverity::Nominal);
    assert_eq!(report.effective_severity, AlertSeverity::Critical);
    assert!(report.escalated);
    assert_eq!(report.alloc_violations_in_callback, 1);
    assert!(report.alert_message_zh.contains("堆分配违规"));

    let summary = monitor.summary();
    assert_eq!(summary.total_alloc_violations, 1);
    assert_eq!(summary.blocked_alloc_violations, 1);
    assert!(!summary.is_healthy());
    Ok(())
}

#[test]
fn audit_and_disabled_modes_behave_as_specified() -> Result<(), SpecError> {
    let mut policy = BudgetPolicy::default_low_latency(48_000, 256)?;
    policy.set_guard_mode(GuardMode::AuditOnly);
    let mut monitor = RtGuardMonitor::new(policy)?;
    monitor.register_rt_thread(9)?;
    let seq = monitor.begin_callback(9)?;

    let blocked_audit = monitor.record_alloc_attempt(AllocEvent {
        event_id: 1,
        thread_id: 9,
        callback_seq: seq,
        phase: CallbackPhase::MixingBus,
        op: AllocOpKind::Realloc,
        bytes: 128,
        align: 8,
        blocked: false,
    })?;
    assert!(!blocked_audit);
    assert_eq!(monitor.guard_state().audit_violations(), 1);
    assert_eq!(monitor.guard_state().blocked_violations(), 0);

    monitor.policy_mut().set_guard_mode(GuardMode::Disabled);
    let blocked_disabled = monitor.record_alloc_attempt(AllocEvent {
        event_id: 2,
        thread_id: 9,
        callback_seq: seq,
        phase: CallbackPhase::MixingBus,
        op: AllocOpKind::Dealloc,
        bytes: 64,
        align: 8,
        blocked: false,
    })?;
    assert!(!blocked_disabled);
    assert_eq!(monitor.guard_state().total_violations(), 1);
    Ok(())
}

#[test]
fn consecutive_overruns_escalate_severity_to_emergency() -> Result<(), SpecError> {
    let mut policy = BudgetPolicy::default_low_latency(48_000, 256)?;
    policy.set_consecutive_escalation(2)?;
    policy.set_rolling_window_size(2)?;
    let usable = policy.usable_budget_ns()?;
    let mut monitor = RtGuardMonitor::new(policy)?;
    monitor.register_rt_thread(11)?;

    let mut timings = BTreeMap::new();
    timings.insert(CallbackPhase::DspGraph, (usable * 96) / 100);

    let seq1 = monitor.begin_callback(11)?;
    let r1 = monitor.end_callback(seq1, 11, &timings)?;
    assert_eq!(r1.base_severity, AlertSeverity::Critical);
    assert_eq!(r1.effective_severity, AlertSeverity::Critical);
    assert!(!r1.escalated);

    let seq2 = monitor.begin_callback(11)?;
    let r2 = monitor.end_callback(seq2, 11, &timings)?;
    assert_eq!(r2.base_severity, AlertSeverity::Critical);
    assert_eq!(r2.effective_severity, AlertSeverity::Emergency);
    assert!(r2.escalated);
    assert!(r2.effective_severity.requires_audio_mute());

    let summary = monitor.summary();
    assert_eq!(summary.total_callbacks, 2);
    assert_eq!(summary.total_overruns, 2);
    assert_eq!(summary.consecutive_overruns, 2);
    assert_eq!(summary.max_consecutive_overruns, 2);
    assert_eq!(monitor.alerts().len(), 2);
    Ok(())
}

#[test]
fn rejects_unregistered_thread_and_invalid_alignment() -> Result<(), SpecError> {
    let policy = BudgetPolicy::default_low_latency(48_000, 128)?;
    let mut monitor = RtGuardMonitor::new(policy)?;
    assert_eq!(monitor.begin_callback(0), Err(SpecError::InvalidThreadId));
    assert_eq!(
        monitor.begin_callback(42),
        Err(SpecError::ThreadNotRegistered { thread_id: 42 })
    );
    monitor.register_rt_thread(42)?;
    let seq = monitor.begin_callback(42)?;
    let bad_align = monitor.record_alloc_attempt(AllocEvent {
        event_id: 5,
        thread_id: 42,
        callback_seq: seq,
        phase: CallbackPhase::InputCapture,
        op: AllocOpKind::AllocZeroed,
        bytes: 32,
        align: 3,
        blocked: false,
    });
    assert_eq!(bad_align, Err(SpecError::InvalidAlignment { align: 3 }));
    Ok(())
}
