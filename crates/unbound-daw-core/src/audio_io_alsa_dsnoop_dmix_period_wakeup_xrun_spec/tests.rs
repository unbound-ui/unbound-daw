use super::{
    AlsaPluginKind, AlsaSharedBufferCoordinator, BackoffPolicyConfig, PolicyError, SharedRingSpec,
    WakeupPhase, WakeupSourceMode, XrunEvent, XrunKind, XrunRecoveryAction,
};

fn build_coordinator() -> Result<AlsaSharedBufferCoordinator, PolicyError> {
    let spec = SharedRingSpec::default_dmix_48k();
    let backoff = BackoffPolicyConfig::default_low_latency();
    AlsaSharedBufferCoordinator::new(spec, backoff)
}

#[test]
fn spec_validation_and_durations() {
    let spec = SharedRingSpec::default_dmix_48k();
    assert_eq!(spec.validate(), Ok(()));
    assert_eq!(spec.buffer_frames(), 512);
    assert_eq!(spec.period_duration_us(), 2_666);
    assert_eq!(spec.buffer_duration_us(), 10_664);
    assert_eq!(spec.expected_wakeup_interval_us(), 2_636);
    assert!(spec.is_over_drift_limit(501));
    assert!(!spec.is_over_drift_limit(500));

    let mut bad_rate = spec.clone();
    bad_rate.sample_rate_hz = 1_000;
    assert_eq!(
        bad_rate.validate(),
        Err(PolicyError::InvalidSampleRate(1_000))
    );

    let mut bad_slack = spec.clone();
    bad_slack.timer_slack_us = 99_999;
    assert_eq!(
        bad_slack.validate(),
        Err(PolicyError::InvalidTimerSlackUs(99_999))
    );

    let mut bad_thresh = spec;
    bad_thresh.avail_min_frames = 1024;
    assert_eq!(
        bad_thresh.validate(),
        Err(PolicyError::InvalidAvailThreshold {
            threshold: 1024,
            buffer_frames: 512,
        })
    );
}

#[test]
fn backoff_exponential_growth_and_jitter() {
    let mut cfg = BackoffPolicyConfig::default_low_latency();
    cfg.jitter_tolerance_pct = 0;
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.compute_delay_us(0, 5), 0);
    assert_eq!(cfg.compute_delay_us(1, 5), 250);
    assert_eq!(cfg.compute_delay_us(2, 5), 500);
    assert_eq!(cfg.compute_delay_us(3, 5), 1_000);
    assert_eq!(cfg.compute_delay_us(8, 5), 16_000);

    cfg.jitter_tolerance_pct = 10;
    let low = cfg.compute_delay_us(3, 0);
    let mid = cfg.compute_delay_us(3, 5);
    let high = cfg.compute_delay_us(3, 10);
    assert!(low < mid);
    assert!(mid < high);
    assert_eq!(low, 900);
    assert_eq!(mid, 1_000);
    assert_eq!(high, 1_100);
}

#[test]
fn register_arm_and_evaluate_dmix_and_dsnoop() -> Result<(), PolicyError> {
    let mut coord = build_coordinator()?;
    coord.register_client("play-main", AlsaPluginKind::Dmix, 1_000)?;
    coord.register_client("cap-mic", AlsaPluginKind::Dsnoop, 1_000)?;

    let dup = coord.register_client("play-main", AlsaPluginKind::Dmix, 1_000);
    assert_eq!(
        dup,
        Err(PolicyError::DuplicateClient("play-main".to_string()))
    );

    let dmix_deadline = coord.arm_client("play-main", 1_000)?;
    let dsnoop_deadline = coord.arm_client("cap-mic", 1_000)?;
    assert_eq!(dmix_deadline, dsnoop_deadline);
    assert_eq!(coord.active_clients().len(), 2);

    let dmix_decision = coord.evaluate_wakeup("play-main", 128, 384, 3_636)?;
    assert!(dmix_decision.should_wakeup);
    assert_eq!(dmix_decision.avail_frames, 256);
    assert_eq!(dmix_decision.drift_us, 0);
    assert_eq!(
        dmix_decision.recommended_action,
        XrunRecoveryAction::KeepRunning
    );

    let dsnoop_decision = coord.evaluate_wakeup("cap-mic", 384, 128, 3_636)?;
    assert!(dsnoop_decision.should_wakeup);
    assert_eq!(dsnoop_decision.avail_frames, 256);
    assert_eq!(
        dsnoop_decision.recommended_action,
        XrunRecoveryAction::KeepRunning
    );

    let drift_decision = coord.evaluate_wakeup("play-main", 512, 512, 9_000)?;
    assert!(drift_decision.should_wakeup);
    assert_eq!(
        drift_decision.recommended_action,
        XrunRecoveryAction::RewindAndResync
    );

    Ok(())
}

#[test]
fn xrun_escalation_recovery_and_cooldown() -> Result<(), PolicyError> {
    let mut coord = build_coordinator()?;
    coord.register_client("c1", AlsaPluginKind::Dmix, 0)?;
    let _ = coord.arm_client("c1", 0)?;

    let out1 = coord.record_xrun(
        XrunEvent {
            client_id: "c1".to_string(),
            kind: XrunKind::Underrun,
            timestamp_us: 1_000,
            missing_frames: 64,
            hw_ptr: 100,
            appl_ptr: 100,
        },
        5,
    )?;
    assert_eq!(out1.action, XrunRecoveryAction::RewindAndResync);
    assert_eq!(out1.phase, WakeupPhase::Recovering);
    assert!(!out1.requires_reopen);
    assert_eq!(out1.attempt, 1);

    let out2 = coord.record_xrun(
        XrunEvent {
            client_id: "c1".to_string(),
            kind: XrunKind::Underrun,
            timestamp_us: 2_000,
            missing_frames: 256,
            hw_ptr: 200,
            appl_ptr: 200,
        },
        5,
    )?;
    assert_eq!(out2.action, XrunRecoveryAction::PrepareAndRestart);
    assert!(!out2.requires_reopen);
    assert_eq!(out2.attempt, 2);

    let out3 = coord.record_xrun(
        XrunEvent {
            client_id: "c1".to_string(),
            kind: XrunKind::PipeBroken,
            timestamp_us: 3_000,
            missing_frames: 0,
            hw_ptr: 200,
            appl_ptr: 200,
        },
        5,
    )?;
    assert_eq!(out3.action, XrunRecoveryAction::DropAndReopen);
    assert!(out3.requires_reopen);
    assert_eq!(out3.attempt, 3);

    let phase = coord.acknowledge_recovery("c1", 4_000)?;
    assert_eq!(phase, WakeupPhase::Armed);

    let mut now = 6_636u64;
    for _ in 0..8 {
        let _ = coord.evaluate_wakeup("c1", 512, 256, now)?;
        now = now.saturating_add(2_636);
    }

    let state = coord.clients().get("c1");
    assert!(state.is_some());
    if let Some(s) = state {
        assert_eq!(s.consecutive_xruns, 0);
        assert_eq!(s.current_backoff_us, 0);
        assert_eq!(s.total_xruns, 3);
    }

    Ok(())
}

#[test]
fn backoff_exhaustion_suspends_client() -> Result<(), PolicyError> {
    let mut spec = SharedRingSpec::default_dmix_48k();
    spec.wakeup_mode = WakeupSourceMode::TimerFd;
    let mut backoff = BackoffPolicyConfig::default_low_latency();
    backoff.max_consecutive_retries = 2;
    let mut coord = AlsaSharedBufferCoordinator::new(spec, backoff)?;
    coord.register_client("mic", AlsaPluginKind::Dsnoop, 0)?;
    let _ = coord.arm_client("mic", 0)?;

    let _ = coord.record_xrun(
        XrunEvent {
            client_id: "mic".to_string(),
            kind: XrunKind::Overrun,
            timestamp_us: 100,
            missing_frames: 200,
            hw_ptr: 200,
            appl_ptr: 0,
        },
        5,
    )?;
    let _ = coord.record_xrun(
        XrunEvent {
            client_id: "mic".to_string(),
            kind: XrunKind::Overrun,
            timestamp_us: 200,
            missing_frames: 200,
            hw_ptr: 400,
            appl_ptr: 0,
        },
        5,
    )?;
    let exhausted = coord.record_xrun(
        XrunEvent {
            client_id: "mic".to_string(),
            kind: XrunKind::Overrun,
            timestamp_us: 300,
            missing_frames: 200,
            hw_ptr: 600,
            appl_ptr: 0,
        },
        5,
    );
    assert_eq!(
        exhausted,
        Err(PolicyError::BackoffExhausted {
            client_id: "mic".to_string(),
            attempts: 3,
        })
    );

    let summary = coord.snapshot_summary();
    assert_eq!(summary.total_clients, 1);
    assert_eq!(summary.active_clients, 0);
    assert_eq!(summary.suspended_clients, 1);
    assert_eq!(summary.total_xruns, 3);
    assert_eq!(summary.xrun_by_kind.get(&XrunKind::Overrun), Some(&3));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_client_lifecycle() -> Result<(), PolicyError> {
    let err = PolicyError::InvalidClientId;
    assert!(err.to_string().contains("客户端"));

    let mut coord = build_coordinator()?;
    coord.register_client("tmp", AlsaPluginKind::Dmix, 10)?;
    coord.suspend_client("tmp")?;
    assert_eq!(
        coord.arm_client("tmp", 20),
        Err(PolicyError::InvalidStateTransition {
            from: "已挂起",
            to: "已布防",
        })
    );
    let removed = coord.unregister_client("tmp")?;
    assert_eq!(removed.client_id, "tmp");
    assert_eq!(coord.clients().len(), 0);
    Ok(())
}
