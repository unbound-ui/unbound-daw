use super::{
    CallbackFrameMetric, RtGuardError, RtGuardPolicy, RtViolationEvent, RtViolationKind,
    RtViolationSeverity, ThresholdVerdict, evaluate_rt_guard_audit,
};

fn baseline_metrics() -> Vec<CallbackFrameMetric> {
    vec![
        CallbackFrameMetric {
            callback_index: 1,
            elapsed_us: 400,
            jitter_us: 20,
            xrun_occurred: false,
        },
        CallbackFrameMetric {
            callback_index: 2,
            elapsed_us: 520,
            jitter_us: 35,
            xrun_occurred: false,
        },
        CallbackFrameMetric {
            callback_index: 3,
            elapsed_us: 480,
            jitter_us: 28,
            xrun_occurred: false,
        },
    ]
}

#[test]
fn policy_validation_and_period_math() {
    let policy = RtGuardPolicy::commercial_default(48_000, 128);
    assert!(policy.is_ok());
    if let Ok(p) = policy {
        assert_eq!(p.period_us(), Ok(2_666));
    }

    assert_eq!(
        RtGuardPolicy::commercial_default(8_000, 128),
        Err(RtGuardError::InvalidSampleRate(8_000))
    );
    assert_eq!(
        RtGuardPolicy::commercial_default(48_000, 8),
        Err(RtGuardError::InvalidBufferFrames(8))
    );

    let bad_util = RtGuardPolicy {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        warn_callback_util_ppm: 800_000,
        max_callback_util_ppm: 700_000,
        warn_jitter_us: 100,
        max_jitter_us: 200,
        max_xrun_count: 0,
        max_warning_violations: 0,
    };
    assert_eq!(
        bad_util.validate(),
        Err(RtGuardError::InvalidUtilizationPpm {
            warn_ppm: 800_000,
            max_ppm: 700_000,
        })
    );

    let bad_jitter = RtGuardPolicy {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        warn_callback_util_ppm: 500_000,
        max_callback_util_ppm: 750_000,
        warn_jitter_us: 300,
        max_jitter_us: 200,
        max_xrun_count: 0,
        max_warning_violations: 0,
    };
    assert_eq!(
        bad_jitter.validate(),
        Err(RtGuardError::InvalidJitterBudget {
            warn_us: 300,
            max_us: 200,
        })
    );
}

#[test]
fn clean_pass_audit_and_summary() {
    let policy = match RtGuardPolicy::commercial_default(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let metrics = baseline_metrics();
    let report = match evaluate_rt_guard_audit("main-mix-48k", policy, &metrics, &[]) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.verdict, ThresholdVerdict::Pass);
    assert!(!report.is_blocked());
    assert_eq!(report.total_violations, 0);
    assert_eq!(report.timing.xrun_count, 0);
    assert_eq!(report.digest_hex.len(), 16);
    let summary = report.render_summary_zh();
    assert!(summary.contains("实时音频门禁审计报告"));
    assert!(summary.contains("结论=通过"));
}

#[test]
fn critical_alloc_and_lock_violations_block() {
    let policy = match RtGuardPolicy::commercial_default(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let alloc_event = match RtViolationEvent::new(
        RtViolationKind::HeapAllocation,
        RtViolationKind::HeapAllocation.default_severity(),
        12,
        15,
        256,
        "dsp::mixer::process",
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let lock_event = match RtViolationEvent::new(
        RtViolationKind::BlockingMutexLock,
        RtViolationKind::BlockingMutexLock.default_severity(),
        10,
        5,
        0,
        "dsp::graph::swap",
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let report_a = match evaluate_rt_guard_audit(
        "rt-gate-check",
        policy,
        &baseline_metrics(),
        &[alloc_event.clone(), lock_event.clone()],
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let report_b = match evaluate_rt_guard_audit(
        "rt-gate-check",
        policy,
        &baseline_metrics(),
        &[lock_event, alloc_event],
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(report_a.is_blocked());
    assert_eq!(report_a.critical_count, 2);
    assert_eq!(report_a.digest_hex, report_b.digest_hex);
    let summary = report_a.render_summary_zh();
    assert!(summary.contains("RT-ALLOC-001"));
    assert!(summary.contains("RT-LOCK-001"));
    assert!(summary.contains("阻断原因："));
}

#[test]
fn jitter_utilization_and_xrun_thresholds() {
    let policy = match RtGuardPolicy::commercial_default(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let warn_metrics = vec![CallbackFrameMetric {
        callback_index: 1,
        elapsed_us: 1_600,
        jitter_us: 150,
        xrun_occurred: false,
    }];
    let warn_report = match evaluate_rt_guard_audit("warn-case", policy, &warn_metrics, &[]) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(warn_report.verdict, ThresholdVerdict::Warn);
    assert!(!warn_report.warning_reasons.is_empty());

    let block_metrics = vec![CallbackFrameMetric {
        callback_index: 1,
        elapsed_us: 2_300,
        jitter_us: 310,
        xrun_occurred: true,
    }];
    let block_report = match evaluate_rt_guard_audit("block-case", policy, &block_metrics, &[]) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(block_report.verdict, ThresholdVerdict::Block);
    assert_eq!(block_report.timing.xrun_count, 1);
    assert!(block_report.blocking_reasons.len() >= 3);
}

#[test]
fn all_violation_kinds_and_severities_have_labels() {
    let kinds = [
        RtViolationKind::HeapAllocation,
        RtViolationKind::HeapDeallocation,
        RtViolationKind::HeapReallocation,
        RtViolationKind::BlockingMutexLock,
        RtViolationKind::BlockingRwLock,
        RtViolationKind::ConditionWait,
        RtViolationKind::BlockingIoSyscall,
        RtViolationKind::ThreadSleepOrYield,
        RtViolationKind::DynamicDispatchPanicRisk,
        RtViolationKind::PriorityInversionSuspect,
    ];
    for kind in kinds {
        assert!(!kind.code().is_empty());
        assert!(!kind.label_zh().is_empty());
        let sev = kind.default_severity();
        assert!(!sev.code().is_empty());
        assert!(!sev.label_zh().is_empty());
    }
    assert_eq!(RtViolationSeverity::Advisory.label_zh(), "提示");
    assert_eq!(RtViolationSeverity::Warning.label_zh(), "警告");
    assert_eq!(RtViolationSeverity::Critical.label_zh(), "阻断");
}

#[test]
fn warning_and_advisory_violation_handling() {
    let mut policy = match RtGuardPolicy::commercial_default(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    policy.max_warning_violations = 1;

    let warn_ev = match RtViolationEvent::new(
        RtViolationKind::ThreadSleepOrYield,
        RtViolationSeverity::Warning,
        1,
        0,
        0,
        "dsp::yield_point",
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let adv_ev = match RtViolationEvent::new(
        RtViolationKind::DynamicDispatchPanicRisk,
        RtViolationSeverity::Advisory,
        2,
        0,
        0,
        "dsp::plugin_slot",
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let report = match evaluate_rt_guard_audit(
        "warn-allowed",
        policy,
        &baseline_metrics(),
        &[warn_ev.clone(), adv_ev],
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.verdict, ThresholdVerdict::Warn);
    assert_eq!(report.warning_count, 1);
    assert_eq!(report.advisory_count, 1);

    policy.max_warning_violations = 0;
    let blocked =
        match evaluate_rt_guard_audit("warn-blocked", policy, &baseline_metrics(), &[warn_ev]) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert_eq!(blocked.verdict, ThresholdVerdict::Block);
}

#[test]
fn chinese_error_messages_and_input_guards() {
    let policy = match RtGuardPolicy::commercial_default(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let empty_callsite = RtViolationEvent::new(
        RtViolationKind::HeapAllocation,
        RtViolationSeverity::Critical,
        0,
        0,
        16,
        "   ",
    );
    assert_eq!(empty_callsite, Err(RtGuardError::EmptyCallsite));
    assert!(RtGuardError::EmptyCallsite.to_string().contains("不能为空"));

    let empty_session = evaluate_rt_guard_audit(" ", policy, &baseline_metrics(), &[]);
    assert_eq!(empty_session, Err(RtGuardError::EmptySessionLabel));
    assert!(
        RtGuardError::EmptySessionLabel
            .to_string()
            .contains("审计会话标签")
    );

    let empty_metrics = evaluate_rt_guard_audit("s", policy, &[], &[]);
    assert_eq!(empty_metrics, Err(RtGuardError::EmptyFrameMetrics));
    assert!(
        RtGuardError::EmptyFrameMetrics
            .to_string()
            .contains("采样指标")
    );

    let bad_duration = evaluate_rt_guard_audit(
        "s",
        policy,
        &[CallbackFrameMetric {
            callback_index: 7,
            elapsed_us: 0,
            jitter_us: 0,
            xrun_occurred: false,
        }],
        &[],
    );
    assert_eq!(
        bad_duration,
        Err(RtGuardError::InvalidFrameDuration {
            callback_index: 7,
            elapsed_us: 0,
        })
    );
    assert!(
        RtGuardError::TooManyEvents {
            actual: 5000,
            limit: 4096
        }
        .to_string()
        .contains("超出上限")
    );
}
