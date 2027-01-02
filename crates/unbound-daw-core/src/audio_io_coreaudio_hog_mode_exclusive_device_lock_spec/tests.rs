use std::collections::BTreeSet;

use super::{
    AudioClientKind, CompetingProcess, CoreAudioHogController, CoreAudioHogSpecConfig,
    DiagnosticCollector, HealthGrade, HogLockMachine, HogLockState, HogSpecError, LatencyBudget,
    LifecycleEvent, LifecycleEventKind, MitigationAction, PreemptionDetector, PreemptionPolicy,
    PreemptionSeverity, ReacquireOutcome, ReacquireQueue, SampleRateDecision, SampleRateNegotiator,
    SampleRatePlan, SampleRatePolicy, TelemetrySample,
};

fn default_supported_rates() -> BTreeSet<u32> {
    let mut rates = BTreeSet::new();
    for rate in [44_100_u32, 48_000, 88_200, 96_000, 176_400, 192_000] {
        rates.insert(rate);
    }
    rates
}

#[test]
fn hog_lock_lifecycle_acquire_and_release() {
    let mut machine = match HogLockMachine::new("dev-coreaudio-01", 4242) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    assert_eq!(machine.state(), HogLockState::Released);
    let epoch = match machine.begin_acquire(100, None) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "申请失败: {}", err);
            return;
        }
    };
    assert_eq!(machine.state(), HogLockState::Acquiring);
    assert_eq!(epoch, 1);

    let lease = match machine.confirm_locked(4242, epoch, Some(48_000), 105) {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "确认锁定失败: {}", err);
            return;
        }
    };
    assert_eq!(machine.state(), HogLockState::Locked);
    assert_eq!(lease.owner_pid, 4242);
    assert_eq!(lease.locked_sample_rate_hz, Some(48_000));

    assert!(machine.begin_release(4242, 200).is_ok());
    assert_eq!(machine.state(), HogLockState::Releasing);
    assert!(machine.finish_release(205).is_ok());
    assert_eq!(machine.state(), HogLockState::Released);
    assert!(machine.active_lease().is_none());
}

#[test]
fn hog_lock_rejects_external_owner_and_stale_epoch() {
    let mut machine = match HogLockMachine::new("dev-coreaudio-02", 1000) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let err = machine.begin_acquire(10, Some(9999));
    assert_eq!(
        err,
        Err(HogSpecError::AlreadyLockedByExternal { owner_pid: 9999 })
    );
    assert_eq!(machine.external_owner_pid(), Some(9999));

    let epoch = match machine.begin_acquire(20, None) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "重新申请失败: {}", err);
            return;
        }
    };
    let stale_err = machine.confirm_locked(1000, epoch.saturating_sub(1), Some(48_000), 25);
    assert_eq!(
        stale_err,
        Err(HogSpecError::StaleLockEpoch {
            current: epoch,
            provided: epoch.saturating_sub(1),
        })
    );
    let pid_err = machine.confirm_locked(2000, epoch, Some(48_000), 26);
    assert_eq!(
        pid_err,
        Err(HogSpecError::PidOwnershipMismatch {
            expected: 1000,
            actual: 2000,
        })
    );
}

#[test]
fn preemption_detector_handles_alert_and_voice_call() {
    let mut detector = match PreemptionDetector::new(1000, PreemptionPolicy::RejectOnConflict) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "初始化检测器失败: {}", err);
            return;
        }
    };

    let alert = CompetingProcess {
        pid: 201,
        process_name: String::from("systemsoundserverd"),
        kind: AudioClientKind::SystemAlert,
        requests_exclusive: false,
        requested_sample_rate_hz: Some(48_000),
        detected_at_ms: 500,
    };
    let conflict = match detector.register_process(alert, HogLockState::Locked, Some(48_000)) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "注册提示音进程失败: {}", err);
            return;
        }
    };
    assert!(conflict.is_some());
    if let Some(c) = conflict {
        assert_eq!(c.severity, PreemptionSeverity::Warning);
        assert_eq!(c.action, MitigationAction::KeepExclusive);
    }
    assert!(detector.suppressed_alert_pids().contains(&201));

    detector.set_policy(PreemptionPolicy::AllowSystemAlertBypass);
    let voice = CompetingProcess {
        pid: 301,
        process_name: String::from("callservicesd"),
        kind: AudioClientKind::VoiceCall,
        requests_exclusive: true,
        requested_sample_rate_hz: Some(48_000),
        detected_at_ms: 600,
    };
    let voice_conflict = match detector.register_process(voice, HogLockState::Locked, Some(48_000))
    {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "注册通话进程失败: {}", err);
            return;
        }
    };
    assert!(voice_conflict.is_some());
    if let Some(c) = voice_conflict {
        assert_eq!(c.severity, PreemptionSeverity::Critical);
        assert_eq!(c.action, MitigationAction::YieldToVoiceCall);
    }

    let removed = detector.remove_process(201);
    assert!(removed.is_some());
    assert!(!detector.suppressed_alert_pids().contains(&201));
    assert_eq!(detector.active_count(), 1);
}

#[test]
fn sample_rate_negotiation_policies() {
    let supported = default_supported_rates();
    let plan_mismatch = SampleRatePlan {
        requested_hz: 64_000,
        device_current_hz: 48_000,
        supported_rates_hz: supported.clone(),
        external_client_hz: None,
        drift_tolerance_ppm: 50,
        measured_drift_ppm: 5,
    };

    let strict = SampleRateNegotiator::new(SampleRatePolicy::StrictLock);
    assert!(matches!(
        strict.negotiate(&plan_mismatch),
        Ok(SampleRateDecision::Rejected { .. })
    ));

    let nearest = SampleRateNegotiator::new(SampleRatePolicy::PreferExactElseNearest);
    assert!(matches!(
        nearest.negotiate(&plan_mismatch),
        Ok(SampleRateDecision::LockedNearest {
            rate_hz: 48_000,
            ..
        })
    ));

    let fallback = SampleRateNegotiator::new(SampleRatePolicy::FallbackSharedOnMismatch);
    assert!(matches!(
        fallback.negotiate(&plan_mismatch),
        Ok(SampleRateDecision::FallbackShared {
            shared_rate_hz: 48_000,
            ..
        })
    ));

    let drift_plan = SampleRatePlan {
        requested_hz: 48_000,
        device_current_hz: 48_000,
        supported_rates_hz: supported,
        external_client_hz: None,
        drift_tolerance_ppm: 20,
        measured_drift_ppm: 80,
    };
    assert!(matches!(
        fallback.negotiate(&drift_plan),
        Ok(SampleRateDecision::FallbackShared { .. })
    ));
}

#[test]
fn reacquire_queue_backoff_and_stale_epoch_guard() {
    let mut queue = match ReacquireQueue::new(4, 100, 400, 3) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "初始化队列失败: {}", err);
            return;
        }
    };

    let reattach = LifecycleEvent {
        kind: LifecycleEventKind::DeviceReattached,
        device_id: String::from("usb-dac-1"),
        timestamp_ms: 1_000,
        event_epoch: 2,
    };
    assert!(matches!(
        queue.handle_event(reattach),
        Ok(Some(ReacquireOutcome::Enqueued {
            seq_id: 1,
            ready_at_ms: 1_100,
        }))
    ));
    assert!(queue.is_device_attached("usb-dac-1"));

    let stale = LifecycleEvent {
        kind: LifecycleEventKind::DeviceUnplugged,
        device_id: String::from("usb-dac-1"),
        timestamp_ms: 1_010,
        event_epoch: 1,
    };
    assert!(matches!(
        queue.handle_event(stale),
        Ok(Some(ReacquireOutcome::SkippedStale {
            event_epoch: 1,
            latest_epoch: 2,
        }))
    ));

    assert!(queue.pop_ready(1_050).is_none());
    let entry1 = match queue.pop_ready(1_100) {
        Some(e) => e,
        None => {
            assert!(false, "预期 1100ms 可弹出接管项");
            return;
        }
    };
    assert!(matches!(
        queue.report_attempt_failed(entry1, 1_100),
        ReacquireOutcome::Rescheduled {
            next_ready_at_ms: 1_300,
            attempts: 1,
            ..
        }
    ));

    let entry2 = match queue.pop_ready(1_300) {
        Some(e) => e,
        None => {
            assert!(false, "预期 1300ms 可弹出第二次重试项");
            return;
        }
    };
    assert!(matches!(
        queue.report_attempt_failed(entry2, 1_300),
        ReacquireOutcome::Rescheduled {
            next_ready_at_ms: 1_700,
            attempts: 2,
            ..
        }
    ));

    let entry3 = match queue.pop_ready(1_700) {
        Some(e) => e,
        None => {
            assert!(false, "预期 1700ms 可弹出第三次重试项");
            return;
        }
    };
    assert!(matches!(
        queue.report_attempt_failed(entry3, 1_700),
        ReacquireOutcome::Exhausted { attempts: 3, .. }
    ));
}

#[test]
fn diagnostics_report_optimal_and_critical_grades() {
    let mut collector = match DiagnosticCollector::new(LatencyBudget::default(), 32) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化诊断器失败: {}", err);
            return;
        }
    };
    assert_eq!(collector.build_report(), Err(HogSpecError::EmptyTelemetry));

    for i in 0..10_u32 {
        let sample = TelemetrySample {
            timestamp_ms: u64::from(i) * 10,
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            callback_latency_us: 800 + i * 20,
            jitter_us: 40,
            dropped_frames: 0,
            is_exclusive: true,
        };
        assert!(collector.record_sample(sample).is_ok());
    }
    let optimal = match collector.build_report() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "生成健康报告失败: {}", err);
            return;
        }
    };
    assert_eq!(optimal.grade, HealthGrade::Optimal);
    assert_eq!(optimal.buffer_period_us, 2_666);
    assert_eq!(optimal.total_dropped_frames, 0);

    assert!(
        collector
            .record_sample(TelemetrySample {
                timestamp_ms: 200,
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                callback_latency_us: 3_100,
                jitter_us: 420,
                dropped_frames: 64,
                is_exclusive: true,
            })
            .is_ok()
    );
    collector.record_preemption();
    let critical = match collector.build_report() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "生成告警报告失败: {}", err);
            return;
        }
    };
    assert_eq!(critical.grade, HealthGrade::Critical);
    assert_eq!(critical.total_dropped_frames, 64);
    assert_eq!(critical.preemption_count, 1);
    assert!(!critical.recommendations.is_empty());
}

#[test]
fn controller_end_to_end_acquire_preempt_and_sleep_wake() {
    let config = CoreAudioHogSpecConfig {
        device_id: String::from("apogee-symphony"),
        host_pid: 8888,
        preemption_policy: PreemptionPolicy::AutoReclaimAfterGrace,
        sample_rate_policy: SampleRatePolicy::FallbackSharedOnMismatch,
        queue_capacity: 8,
        base_backoff_ms: 50,
        max_backoff_ms: 400,
        max_attempts: 3,
        latency_budget: LatencyBudget::default(),
        max_telemetry_samples: 64,
    };
    let mut controller = match CoreAudioHogController::new(config) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "控制器初始化失败: {}", err);
            return;
        }
    };
    let plan = SampleRatePlan {
        requested_hz: 96_000,
        device_current_hz: 48_000,
        supported_rates_hz: default_supported_rates(),
        external_client_hz: None,
        drift_tolerance_ppm: 50,
        measured_drift_ppm: 3,
    };
    assert!(matches!(
        controller.acquire_with_rate_plan(&plan, None, 100),
        Ok(SampleRateDecision::LockedExact {
            rate_hz: 96_000,
            reconfigured: true,
            ..
        })
    ));
    assert_eq!(controller.lock.state(), HogLockState::Locked);

    let rival = CompetingProcess {
        pid: 7777,
        process_name: String::from("obs-capture"),
        kind: AudioClientKind::ScreenRecorder,
        requests_exclusive: true,
        requested_sample_rate_hz: Some(48_000),
        detected_at_ms: 200,
    };
    let conflict = match controller.handle_external_process(rival, 200) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "处理外部抢占失败: {}", err);
            return;
        }
    };
    assert!(conflict.is_some());
    assert_eq!(controller.lock.state(), HogLockState::Preempted);
    assert_eq!(controller.reacquire_queue.len(), 1);

    let sleep = LifecycleEvent {
        kind: LifecycleEventKind::SystemWillSleep,
        device_id: String::from("apogee-symphony"),
        timestamp_ms: 300,
        event_epoch: 5,
    };
    assert!(controller.handle_lifecycle_event(sleep).is_ok());
    assert_eq!(controller.lock.state(), HogLockState::Suspended);
    assert_eq!(controller.reacquire_queue.len(), 0);

    let wake = LifecycleEvent {
        kind: LifecycleEventKind::SystemDidWake,
        device_id: String::from("apogee-symphony"),
        timestamp_ms: 5_000,
        event_epoch: 6,
    };
    assert!(matches!(
        controller.handle_lifecycle_event(wake),
        Ok(Some(ReacquireOutcome::Enqueued { .. }))
    ));
    assert_eq!(controller.reacquire_queue.len(), 1);
}
