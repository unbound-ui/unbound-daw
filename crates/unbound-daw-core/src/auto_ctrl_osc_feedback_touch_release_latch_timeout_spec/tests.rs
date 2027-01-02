use super::{
    OscControlPhase, OscFeedbackDecision, OscFeedbackFrame, OscFeedbackReason, OscTouchEvent,
    OscTouchLatchConfig, OscTouchLatchEngine, OscTouchLatchError,
};

#[test]
fn rejects_invalid_config_with_chinese_error() {
    let bad = OscTouchLatchConfig {
        latch_timeout_ms: 10,
        ..OscTouchLatchConfig::default()
    };
    let err = OscTouchLatchEngine::new(bad);
    assert!(matches!(err, Err(OscTouchLatchError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("锁存超时时间"));
    }
}

#[test]
fn touch_suppresses_feedback_until_release_and_guard_expires() -> Result<(), OscTouchLatchError> {
    let cfg = OscTouchLatchConfig {
        latch_timeout_ms: 2_000,
        heartbeat_extend_ms: 1_000,
        post_release_guard_ms: 200,
        rebound_deadband: 0.02,
        max_jump_override: 0.4,
        max_tracked_addresses: 32,
        debounce_value_window_ms: 10,
        allow_auto_renew_on_value: true,
    };
    let mut engine = OscTouchLatchEngine::new(cfg)?;
    let addr = "/track/1/volume".to_string();

    let phase = engine.process_touch_event(OscTouchEvent::Touch {
        address: addr.clone(),
        value: 0.75,
        timestamp_ms: 100,
    })?;
    assert_eq!(phase, OscControlPhase::Touched);
    assert!(engine.active_touched_addresses().contains(&addr));

    let decision = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.25,
        feedback_epoch: 1,
        timestamp_ms: 150,
    })?;
    assert_eq!(
        decision,
        OscFeedbackDecision::Suppress {
            address: addr.clone(),
            blocked_value: 0.25,
            held_value: 0.75,
            phase: OscControlPhase::Touched,
            reason: OscFeedbackReason::ActiveTouchSuppressed,
        }
    );

    let phase_after_release = engine.process_touch_event(OscTouchEvent::Release {
        address: addr.clone(),
        value: 0.80,
        timestamp_ms: 300,
    })?;
    assert_eq!(phase_after_release, OscControlPhase::PostReleaseGuard);

    let rebound = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.60,
        feedback_epoch: 2,
        timestamp_ms: 400,
    })?;
    assert_eq!(
        rebound,
        OscFeedbackDecision::Suppress {
            address: addr.clone(),
            blocked_value: 0.60,
            held_value: 0.80,
            phase: OscControlPhase::PostReleaseGuard,
            reason: OscFeedbackReason::PostReleaseGuardReboundBlocked,
        }
    );

    let stale = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.10,
        feedback_epoch: 1,
        timestamp_ms: 450,
    })?;
    assert_eq!(
        stale,
        OscFeedbackDecision::Suppress {
            address: addr.clone(),
            blocked_value: 0.10,
            held_value: 0.80,
            phase: OscControlPhase::PostReleaseGuard,
            reason: OscFeedbackReason::StaleEpochSuppressed,
        }
    );

    let accepted = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.82,
        feedback_epoch: 3,
        timestamp_ms: 520,
    })?;
    assert_eq!(
        accepted,
        OscFeedbackDecision::Accept {
            address: addr,
            value: 0.82,
            phase: OscControlPhase::Idle,
            reason: OscFeedbackReason::IdleSynced,
        }
    );

    let metrics = engine.metrics();
    assert_eq!(metrics.total_touch_events, 1);
    assert_eq!(metrics.total_release_events, 1);
    assert_eq!(metrics.active_touch_suppressed_count, 1);
    assert_eq!(metrics.rebound_suppressed_count, 1);
    assert_eq!(metrics.stale_epoch_suppressed_count, 1);
    assert_eq!(metrics.accepted_feedback_count, 1);
    Ok(())
}

#[test]
fn watchdog_force_releases_missing_release_packet() -> Result<(), OscTouchLatchError> {
    let cfg = OscTouchLatchConfig {
        latch_timeout_ms: 500,
        heartbeat_extend_ms: 300,
        post_release_guard_ms: 100,
        rebound_deadband: 0.01,
        max_jump_override: 0.3,
        max_tracked_addresses: 16,
        debounce_value_window_ms: 5,
        allow_auto_renew_on_value: false,
    };
    let mut engine = OscTouchLatchEngine::new(cfg)?;
    let addr = "/track/2/pan".to_string();

    engine.process_touch_event(OscTouchEvent::Touch {
        address: addr.clone(),
        value: 0.5,
        timestamp_ms: 1_000,
    })?;

    engine.process_touch_event(OscTouchEvent::Heartbeat {
        address: addr.clone(),
        timestamp_ms: 1_200,
    })?;

    let sweep_early = engine.sweep_timeouts(1_400)?;
    assert!(sweep_early.force_released_addresses.is_empty());
    assert_eq!(sweep_early.active_touch_count, 1);

    let sweep_expired = engine.sweep_timeouts(1_550)?;
    assert_eq!(sweep_expired.force_released_addresses, vec![addr.clone()]);
    assert_eq!(sweep_expired.active_touch_count, 0);
    assert_eq!(engine.metrics().forced_timeout_count, 1);

    let recovered = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.65,
        feedback_epoch: 2,
        timestamp_ms: 1_600,
    })?;
    assert_eq!(
        recovered,
        OscFeedbackDecision::Accept {
            address: addr,
            value: 0.65,
            phase: OscControlPhase::Idle,
            reason: OscFeedbackReason::TimeoutReleasedAccepted,
        }
    );
    Ok(())
}

#[test]
fn remote_jump_overrides_post_release_guard_when_epoch_newer() -> Result<(), OscTouchLatchError> {
    let mut engine = OscTouchLatchEngine::new(OscTouchLatchConfig::default())?;
    let addr = "/master/gain".to_string();

    engine.process_touch_event(OscTouchEvent::Touch {
        address: addr.clone(),
        value: 0.2,
        timestamp_ms: 10,
    })?;
    engine.process_touch_event(OscTouchEvent::Release {
        address: addr.clone(),
        value: 0.2,
        timestamp_ms: 20,
    })?;

    let override_decision = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.9,
        feedback_epoch: 10,
        timestamp_ms: 60,
    })?;
    assert_eq!(
        override_decision,
        OscFeedbackDecision::Accept {
            address: addr,
            value: 0.9,
            phase: OscControlPhase::Idle,
            reason: OscFeedbackReason::RemoteJumpOverrideAccepted,
        }
    );
    Ok(())
}

#[test]
fn deadband_suppresses_small_jitter_in_idle() -> Result<(), OscTouchLatchError> {
    let mut engine = OscTouchLatchEngine::new(OscTouchLatchConfig::default())?;
    let addr = "/fx/1/wet".to_string();

    let first = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.50,
        feedback_epoch: 1,
        timestamp_ms: 100,
    })?;
    assert!(matches!(first, OscFeedbackDecision::Accept { .. }));

    let jitter = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr.clone(),
        value: 0.505,
        feedback_epoch: 2,
        timestamp_ms: 120,
    })?;
    assert_eq!(
        jitter,
        OscFeedbackDecision::Suppress {
            address: addr.clone(),
            blocked_value: 0.505,
            held_value: 0.50,
            phase: OscControlPhase::Idle,
            reason: OscFeedbackReason::DeadbandJitterSuppressed,
        }
    );

    let big = engine.evaluate_feedback(OscFeedbackFrame {
        address: addr,
        value: 0.65,
        feedback_epoch: 3,
        timestamp_ms: 140,
    })?;
    assert!(matches!(big, OscFeedbackDecision::Accept { .. }));
    assert_eq!(engine.metrics().deadband_suppressed_count, 1);
    Ok(())
}

#[test]
fn rejects_timestamp_regression_and_capacity_overflow() -> Result<(), OscTouchLatchError> {
    let cfg = OscTouchLatchConfig {
        max_tracked_addresses: 1,
        ..OscTouchLatchConfig::default()
    };
    let mut engine = OscTouchLatchEngine::new(cfg)?;
    engine.process_touch_event(OscTouchEvent::Touch {
        address: "/track/1/mute".to_string(),
        value: 1.0,
        timestamp_ms: 500,
    })?;

    let reg = engine.process_touch_event(OscTouchEvent::ValueUpdate {
        address: "/track/1/mute".to_string(),
        value: 0.5,
        timestamp_ms: 400,
    });
    assert!(matches!(
        reg,
        Err(OscTouchLatchError::TimestampRegression { .. })
    ));

    let cap = engine.process_touch_event(OscTouchEvent::Touch {
        address: "/track/2/mute".to_string(),
        value: 1.0,
        timestamp_ms: 600,
    });
    assert!(matches!(
        cap,
        Err(OscTouchLatchError::CapacityExceeded { limit: 1 })
    ));

    assert!(engine.remove_address("/track/1/mute"));
    assert_eq!(engine.metrics().tracked_address_count, 0);
    Ok(())
}

#[test]
fn snapshot_and_clear_are_consistent() -> Result<(), OscTouchLatchError> {
    let mut engine = OscTouchLatchEngine::new(OscTouchLatchConfig::default())?;
    engine.process_touch_event(OscTouchEvent::Touch {
        address: "/b".to_string(),
        value: 0.3,
        timestamp_ms: 10,
    })?;
    engine.process_touch_event(OscTouchEvent::Touch {
        address: "/a".to_string(),
        value: 0.7,
        timestamp_ms: 20,
    })?;

    let snap = engine.snapshot();
    let keys: Vec<&String> = snap.states.keys().collect();
    assert_eq!(keys, vec!["/a", "/b"]);
    assert_eq!(snap.metrics.tracked_address_count, 2);

    engine.clear();
    assert_eq!(engine.metrics().tracked_address_count, 0);
    assert!(engine.active_touched_addresses().is_empty());
    Ok(())
}
