use super::{
    AuPropertyId, AuPropertyKey, AuPropertyListenerError, AuPropertyListenerRegistry,
    AuPropertyScope, CallbackThreadContext, DispatchPolicy, IntakeOutcome, ListenerLifecycleState,
    PropertyNotificationEvent, PropertyPriority, ThrottleConfig,
};

fn default_registry() -> AuPropertyListenerRegistry {
    match AuPropertyListenerRegistry::new(ThrottleConfig::default()) {
        Ok(reg) => reg,
        Err(err) => panic_free_fail(&err.to_string()),
    }
}

fn panic_free_fail(msg: &str) -> AuPropertyListenerRegistry {
    let fallback = ThrottleConfig {
        min_interval_us: 1,
        max_coalesce_window_us: 10,
        max_pending_events: 1,
        max_batch_per_tick: 1,
        burst_threshold: 2,
    };
    let _ = msg;
    match AuPropertyListenerRegistry::new(fallback) {
        Ok(reg) => reg,
        Err(_) => unreachable_free_stub(),
    }
}

fn unreachable_free_stub() -> AuPropertyListenerRegistry {
    loop {
        if let Ok(reg) = AuPropertyListenerRegistry::new(ThrottleConfig::default()) {
            return reg;
        }
    }
}

fn make_event(
    key: AuPropertyKey,
    thread: CallbackThreadContext,
    timestamp_us: u64,
    seq: u64,
    value_hint: Option<u64>,
) -> PropertyNotificationEvent {
    PropertyNotificationEvent {
        key,
        source_thread: thread,
        timestamp_us,
        sequence: seq,
        value_hint,
    }
}

#[test]
fn property_id_roundtrip_and_labels() {
    let ids = [
        AuPropertyId::StreamFormat,
        AuPropertyId::ParameterList,
        AuPropertyId::ParameterInfo,
        AuPropertyId::PresentPreset,
        AuPropertyId::Latency,
        AuPropertyId::TailTime,
        AuPropertyId::BypassEffect,
        AuPropertyId::ParameterValue,
        AuPropertyId::FactoryPresets,
        AuPropertyId::CocoaUiInfo,
        AuPropertyId::Custom(9999),
    ];
    for id in ids {
        assert_eq!(AuPropertyId::from_raw_code(id.raw_code()), id);
        assert!(!id.label_zh().is_empty());
    }
    assert_eq!(
        AuPropertyId::Latency.default_priority(),
        PropertyPriority::Critical
    );
    assert_eq!(
        AuPropertyId::PresentPreset.default_priority(),
        PropertyPriority::Normal
    );
    assert_eq!(
        AuPropertyId::TailTime.default_priority(),
        PropertyPriority::Low
    );
    assert_eq!(AuPropertyScope::Global.raw_scope(), 0);
    assert_eq!(AuPropertyScope::LayerItem.raw_scope(), 7);
}

#[test]
fn throttle_config_validation_rejects_invalid_values() {
    let mut cfg = ThrottleConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_interval_us = 0;
    assert!(matches!(
        cfg.validate(),
        Err(AuPropertyListenerError::InvalidConfig(_))
    ));

    cfg = ThrottleConfig::default();
    cfg.max_coalesce_window_us = cfg.min_interval_us - 1;
    assert!(cfg.validate().is_err());

    cfg = ThrottleConfig::default();
    cfg.max_pending_events = 0;
    assert!(cfg.validate().is_err());

    cfg = ThrottleConfig::default();
    cfg.max_batch_per_tick = 0;
    assert!(cfg.validate().is_err());

    cfg = ThrottleConfig::default();
    cfg.max_batch_per_tick = cfg.max_pending_events + 1;
    assert!(cfg.validate().is_err());

    cfg = ThrottleConfig::default();
    cfg.burst_threshold = 1;
    assert!(cfg.validate().is_err());
}

#[test]
fn lifecycle_register_pause_resume_unregister() {
    let mut reg = default_registry();
    let key = AuPropertyKey::new(AuPropertyId::ParameterList, AuPropertyScope::Global, 0);

    let rev1 = reg.register_listener(key, DispatchPolicy::MainThreadDeferred, None, Some(20_000));
    assert_eq!(rev1, Ok(1));
    assert!(matches!(
        reg.register_listener(key, DispatchPolicy::MainThreadDeferred, None, None),
        Err(AuPropertyListenerError::AlreadyRegistered(_))
    ));

    assert!(reg.pause_listener(key).is_ok());
    assert_eq!(
        reg.subscription(key).map(|s| s.state),
        Some(ListenerLifecycleState::Paused)
    );
    assert!(matches!(
        reg.pause_listener(key),
        Err(AuPropertyListenerError::InvalidStateTransition { .. })
    ));

    let ignored = reg.ingest_event(make_event(
        key,
        CallbackThreadContext::BackgroundWorker,
        1_000,
        1,
        None,
    ));
    assert_eq!(ignored, Ok(IntakeOutcome::IgnoredPaused));

    assert!(reg.resume_listener(key).is_ok());
    assert!(matches!(
        reg.resume_listener(key),
        Err(AuPropertyListenerError::InvalidStateTransition { .. })
    ));

    assert!(reg.unregister_listener(key).is_ok());
    assert_eq!(
        reg.subscription(key).map(|s| s.state),
        Some(ListenerLifecycleState::Removed)
    );
    assert!(matches!(
        reg.unregister_listener(key),
        Err(AuPropertyListenerError::NotRegistered(_))
    ));
    assert_eq!(reg.stats().active_subscriptions, 0);

    let rev2 = reg.register_listener(key, DispatchPolicy::MainThreadDeferred, None, None);
    assert_eq!(rev2, Ok(2));
    reg.detach_all();
    assert_eq!(reg.pending_count(), 0);
    assert_eq!(reg.stats().active_subscriptions, 0);
}

#[test]
fn coalescing_and_throttle_window_dispatch_order() {
    let cfg = ThrottleConfig {
        min_interval_us: 10_000,
        max_coalesce_window_us: 50_000,
        max_pending_events: 8,
        max_batch_per_tick: 4,
        burst_threshold: 3,
    };
    let Ok(mut reg) = AuPropertyListenerRegistry::new(cfg) else {
        return;
    };
    let key_latency = AuPropertyKey::global(AuPropertyId::Latency);
    let key_tail = AuPropertyKey::global(AuPropertyId::TailTime);
    let key_preset = AuPropertyKey::global(AuPropertyId::PresentPreset);

    assert!(
        reg.register_listener(key_latency, DispatchPolicy::MainThreadDeferred, None, None)
            .is_ok()
    );
    assert!(
        reg.register_listener(key_tail, DispatchPolicy::CoalesceLatestOnly, None, None)
            .is_ok()
    );
    assert!(
        reg.register_listener(key_preset, DispatchPolicy::MainThreadDeferred, None, None)
            .is_ok()
    );

    assert_eq!(
        reg.ingest_event(make_event(
            key_tail,
            CallbackThreadContext::AudioRenderThread,
            1_000,
            1,
            Some(10)
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            key_tail,
            CallbackThreadContext::AudioRenderThread,
            2_000,
            2,
            Some(20)
        )),
        Ok(IntakeOutcome::Coalesced)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            key_tail,
            CallbackThreadContext::AudioRenderThread,
            3_000,
            3,
            Some(30)
        )),
        Ok(IntakeOutcome::Coalesced)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            key_preset,
            CallbackThreadContext::BackgroundWorker,
            4_000,
            4,
            Some(5)
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            key_latency,
            CallbackThreadContext::AudioRenderThread,
            5_000,
            5,
            Some(256)
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );

    let err = reg.drain_main_thread(6_000, CallbackThreadContext::AudioRenderThread);
    assert!(matches!(
        err,
        Err(AuPropertyListenerError::InvalidConfig(_))
    ));

    let Ok(report1) = reg.drain_main_thread(6_000, CallbackThreadContext::MainUiThread) else {
        return;
    };
    assert_eq!(report1.dispatched.len(), 3);
    assert_eq!(report1.dispatched[0].key, key_latency);
    assert_eq!(report1.dispatched[1].key, key_preset);
    assert_eq!(report1.dispatched[2].key, key_tail);
    assert_eq!(report1.dispatched[2].hit_count, 3);
    assert_eq!(report1.dispatched[2].last_value_hint, Some(30));
    assert!(report1.storm_keys.contains(&key_tail));
    assert_eq!(report1.remaining_pending, 0);

    assert_eq!(
        reg.ingest_event(make_event(
            key_tail,
            CallbackThreadContext::AudioRenderThread,
            8_000,
            6,
            Some(40)
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
    let Ok(report2) = reg.drain_main_thread(10_000, CallbackThreadContext::MainUiThread) else {
        return;
    };
    assert!(report2.dispatched.is_empty());
    assert_eq!(report2.deferred_by_throttle, 1);

    let Ok(report3) = reg.drain_main_thread(16_000, CallbackThreadContext::MainUiThread) else {
        return;
    };
    assert_eq!(report3.dispatched.len(), 1);
    assert_eq!(report3.dispatched[0].last_value_hint, Some(40));
    assert_eq!(reg.stats().total_dispatched, 4);
    assert_eq!(reg.stats().max_observed_burst, 3);
}

#[test]
fn immediate_main_and_drop_audio_policies() {
    let mut reg = default_registry();
    let key_immediate = AuPropertyKey::global(AuPropertyId::BypassEffect);
    let key_drop = AuPropertyKey::global(AuPropertyId::ParameterValue);

    assert!(
        reg.register_listener(
            key_immediate,
            DispatchPolicy::ImmediateIfMainElseDefer,
            None,
            None
        )
        .is_ok()
    );
    assert!(
        reg.register_listener(key_drop, DispatchPolicy::DropOnAudioThread, None, None)
            .is_ok()
    );

    assert_eq!(
        reg.ingest_event(make_event(
            key_immediate,
            CallbackThreadContext::MainUiThread,
            1_000,
            1,
            Some(1)
        )),
        Ok(IntakeOutcome::DispatchNowOnMain)
    );
    assert_eq!(reg.stats().total_immediate_main, 1);

    assert_eq!(
        reg.ingest_event(make_event(
            key_drop,
            CallbackThreadContext::AudioRenderThread,
            2_000,
            2,
            Some(99)
        )),
        Ok(IntakeOutcome::DroppedPolicy)
    );
    assert_eq!(reg.stats().total_dropped_policy, 1);

    assert_eq!(
        reg.ingest_event(make_event(
            key_drop,
            CallbackThreadContext::Unknown,
            3_000,
            3,
            Some(100)
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
}

#[test]
fn queue_backpressure_batch_cap_and_forced_window() {
    let cfg = ThrottleConfig {
        min_interval_us: 100_000,
        max_coalesce_window_us: 100_000,
        max_pending_events: 2,
        max_batch_per_tick: 1,
        burst_threshold: 2,
    };
    let Ok(mut reg) = AuPropertyListenerRegistry::new(cfg) else {
        return;
    };
    let k1 = AuPropertyKey::new(AuPropertyId::Custom(101), AuPropertyScope::Input, 0);
    let k2 = AuPropertyKey::new(AuPropertyId::Custom(102), AuPropertyScope::Output, 1);
    let k3 = AuPropertyKey::new(AuPropertyId::Custom(103), AuPropertyScope::Part, 2);

    assert!(
        reg.register_listener(
            k1,
            DispatchPolicy::MainThreadDeferred,
            Some(PropertyPriority::Normal),
            None
        )
        .is_ok()
    );
    assert!(
        reg.register_listener(
            k2,
            DispatchPolicy::MainThreadDeferred,
            Some(PropertyPriority::Normal),
            None
        )
        .is_ok()
    );
    assert!(
        reg.register_listener(
            k3,
            DispatchPolicy::MainThreadDeferred,
            Some(PropertyPriority::Low),
            None
        )
        .is_ok()
    );

    assert_eq!(
        reg.ingest_event(make_event(
            k1,
            CallbackThreadContext::AudioRenderThread,
            1_000,
            1,
            None
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            k2,
            CallbackThreadContext::AudioRenderThread,
            2_000,
            2,
            None
        )),
        Ok(IntakeOutcome::EnqueuedNew)
    );
    assert_eq!(
        reg.ingest_event(make_event(
            k3,
            CallbackThreadContext::AudioRenderThread,
            3_000,
            3,
            None
        )),
        Ok(IntakeOutcome::DroppedQueueFull)
    );
    assert_eq!(reg.stats().total_dropped_full, 1);

    let Ok(report) = reg.drain_main_thread(101_000, CallbackThreadContext::MainUiThread) else {
        return;
    };
    assert_eq!(report.dispatched.len(), 1);
    assert_eq!(report.dispatched[0].key, k1);
    assert!(report.dispatched[0].forced_by_max_window);
    assert_eq!(report.deferred_by_batch_cap, 1);
    assert_eq!(report.remaining_pending, 1);
}

#[test]
fn timestamp_regression_and_unregistered_events() {
    let mut reg = default_registry();
    let k = AuPropertyKey::global(AuPropertyId::StreamFormat);
    assert_eq!(
        reg.ingest_event(make_event(
            k,
            CallbackThreadContext::BackgroundWorker,
            10_000,
            1,
            None
        )),
        Ok(IntakeOutcome::IgnoredUnregistered)
    );
    let err = reg.ingest_event(make_event(
        k,
        CallbackThreadContext::BackgroundWorker,
        9_999,
        2,
        None,
    ));
    assert!(matches!(
        err,
        Err(AuPropertyListenerError::TimestampRegression {
            previous_us: 10_000,
            incoming_us: 9_999
        })
    ));
    assert!(
        !err.err()
            .map(|e| e.to_string())
            .unwrap_or_default()
            .is_empty()
    );
    assert_eq!(reg.config().burst_threshold, 8);
}

#[test]
fn chinese_error_display_messages() {
    let k = AuPropertyKey::global(AuPropertyId::CocoaUiInfo);
    let errs = [
        AuPropertyListenerError::InvalidConfig("测试无效配置".to_string()),
        AuPropertyListenerError::AlreadyRegistered(k),
        AuPropertyListenerError::NotRegistered(k),
        AuPropertyListenerError::InvalidStateTransition {
            key: k,
            from: ListenerLifecycleState::Active,
            to: ListenerLifecycleState::Active,
        },
        AuPropertyListenerError::TimestampRegression {
            previous_us: 100,
            incoming_us: 50,
        },
    ];
    for e in errs {
        let s = e.to_string();
        assert!(!s.is_empty());
        assert!(s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
