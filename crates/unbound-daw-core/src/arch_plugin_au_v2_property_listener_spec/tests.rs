use super::*;

fn sample_registry() -> AuPropertyListenerRegistry {
    match AuPropertyListenerRegistry::new(AuPropertyListenerPolicy::recommended()) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化注册表失败：{err}");
            loop {}
        }
    }
}

#[test]
fn register_and_unregister_listener_roundtrip() {
    let mut reg = sample_registry();
    let id = reg.register(
        101,
        AuPropertyId::Latency,
        AuScope::Global,
        0,
        "pdc_sync",
        DispatchThread::WorkerRecomputeThread,
        10,
    );
    assert!(id.is_ok());
    let listener_id = match id {
        Ok(val) => val,
        Err(_) => return,
    };

    assert_eq!(reg.audit_snapshot().total_listeners, 1);
    assert_eq!(reg.audit_snapshot().active_listeners, 1);

    let key = ListenerKey {
        unit_instance_id: 101,
        property_id: AuPropertyId::Latency,
        scope: AuScope::Global,
        element: 0,
    };
    assert_eq!(reg.listeners_for(&key).len(), 1);

    let removed = reg.unregister(listener_id);
    assert!(removed.is_ok());
    assert_eq!(reg.audit_snapshot().total_listeners, 0);
    assert!(reg.listeners_for(&key).is_empty());
}

#[test]
fn rejects_realtime_thread_registration_and_duplicate_tags() {
    let mut reg = sample_registry();
    let rt_err = reg.register(
        7,
        AuPropertyId::Latency,
        AuScope::Global,
        0,
        "rt_hook",
        DispatchThread::AudioRenderThread,
        0,
    );
    assert!(matches!(
        rt_err,
        Err(SpecError::RealtimeDispatchForbidden { .. })
    ));

    let first = reg.register(
        7,
        AuPropertyId::ParameterList,
        AuScope::Global,
        0,
        "ui_refresh",
        DispatchThread::WorkerRecomputeThread,
        20,
    );
    assert!(first.is_ok());
    let first_id = match first {
        Ok(val) => val,
        Err(_) => return,
    };
    assert_eq!(
        reg.get_listener(first_id).map(|r| r.preferred_thread),
        Some(DispatchThread::MainUiThread)
    );

    let dup = reg.register(
        7,
        AuPropertyId::ParameterList,
        AuScope::Global,
        0,
        "ui_refresh",
        DispatchThread::MainUiThread,
        20,
    );
    assert!(matches!(dup, Err(SpecError::DuplicateListener { .. })));
}

#[test]
fn latency_event_coalesces_reroutes_and_plans_recompute() {
    let mut reg = sample_registry();
    let id = match reg.register(
        42,
        AuPropertyId::Latency,
        AuScope::Global,
        0,
        "graph_pdc",
        DispatchThread::WorkerRecomputeThread,
        15,
    ) {
        Ok(val) => val,
        Err(_) => {
            assert!(false, "注册监听器失败");
            return;
        }
    };

    let outcome1 = match reg.ingest_event(
        PropertyChangeEvent {
            seq: 1,
            unit_instance_id: 42,
            property_id: AuPropertyId::Latency,
            scope: AuScope::Global,
            element: 0,
            source_thread: DispatchThread::AudioRenderThread,
            timestamp_us: 1_000,
            payload_version: 1,
            reported_latency_seconds: Some(0.01),
        },
        48_000.0,
    ) {
        Ok(val) => val,
        Err(_) => {
            assert!(false, "注入首个事件失败");
            return;
        }
    };

    assert_eq!(outcome1.enqueued_dispatches, 1);
    assert_eq!(outcome1.coalesced_dispatches, 0);
    assert_eq!(outcome1.rerouted_from_realtime, 1);
    let plan1 = outcome1.recompute_plan;
    assert!(plan1.is_some());
    if let Some(p) = plan1 {
        assert_eq!(p.new_latency_samples, 480);
        assert_eq!(p.delta_samples, 480);
        assert!(p.requires_pdc_rebuild);
        assert!(p.requires_graph_mute_fade);
        assert_eq!(p.target_thread, DispatchThread::WorkerRecomputeThread);
    }

    let outcome2 = match reg.ingest_event(
        PropertyChangeEvent {
            seq: 2,
            unit_instance_id: 42,
            property_id: AuPropertyId::Latency,
            scope: AuScope::Global,
            element: 0,
            source_thread: DispatchThread::HostCallbackThread,
            timestamp_us: 2_000,
            payload_version: 2,
            reported_latency_seconds: Some(0.010_5),
        },
        48_000.0,
    ) {
        Ok(val) => val,
        Err(_) => {
            assert!(false, "注入合并事件失败");
            return;
        }
    };

    assert_eq!(outcome2.enqueued_dispatches, 0);
    assert_eq!(outcome2.coalesced_dispatches, 1);
    assert_eq!(reg.cached_latency_samples(42), Some(504));

    assert!(
        reg.drain_dispatch_for_thread(DispatchThread::WorkerRecomputeThread, 15_999)
            .is_empty()
    );
    let drained = reg.drain_dispatch_for_thread(DispatchThread::WorkerRecomputeThread, 16_000);
    assert_eq!(drained.len(), 1);
    assert_eq!(drained[0].listener_id, id);
    assert_eq!(drained[0].event_seq, 2);
    assert_eq!(drained[0].coalesced_count, 2);
}

#[test]
fn rejects_regressing_seq_and_stale_payload_version() {
    let mut reg = sample_registry();
    let _ = reg.register(
        9,
        AuPropertyId::TailTime,
        AuScope::Global,
        0,
        "tail_watch",
        DispatchThread::WorkerRecomputeThread,
        0,
    );

    let first = reg.ingest_event(
        PropertyChangeEvent {
            seq: 10,
            unit_instance_id: 9,
            property_id: AuPropertyId::TailTime,
            scope: AuScope::Global,
            element: 0,
            source_thread: DispatchThread::HostCallbackThread,
            timestamp_us: 500,
            payload_version: 5,
            reported_latency_seconds: None,
        },
        44_100.0,
    );
    assert!(first.is_ok());

    let regressed = reg.ingest_event(
        PropertyChangeEvent {
            seq: 9,
            unit_instance_id: 9,
            property_id: AuPropertyId::TailTime,
            scope: AuScope::Global,
            element: 0,
            source_thread: DispatchThread::HostCallbackThread,
            timestamp_us: 600,
            payload_version: 6,
            reported_latency_seconds: None,
        },
        44_100.0,
    );
    assert!(matches!(
        regressed,
        Err(SpecError::EventSequenceRegression { .. })
    ));

    let stale = reg.ingest_event(
        PropertyChangeEvent {
            seq: 11,
            unit_instance_id: 9,
            property_id: AuPropertyId::TailTime,
            scope: AuScope::Global,
            element: 0,
            source_thread: DispatchThread::HostCallbackThread,
            timestamp_us: 700,
            payload_version: 4,
            reported_latency_seconds: None,
        },
        44_100.0,
    );
    assert!(matches!(stale, Err(SpecError::StalePayloadVersion { .. })));
}

#[test]
fn validates_latency_bounds_and_disable_clears_pending() {
    let mut reg = sample_registry();
    let id = match reg.register(
        55,
        AuPropertyId::BypassEffect,
        AuScope::Output,
        1,
        "bypass_sync",
        DispatchThread::MainUiThread,
        5,
    ) {
        Ok(val) => val,
        Err(_) => {
            assert!(false, "注册监听器失败");
            return;
        }
    };

    let bad_rate = reg.recalculate_latency(55, AuPropertyId::Latency, 0.001, 1000.0);
    assert!(matches!(bad_rate, Err(SpecError::InvalidSampleRate { .. })));

    let bad_lat = reg.recalculate_latency(55, AuPropertyId::Latency, 99.0, 48_000.0);
    assert!(matches!(bad_lat, Err(SpecError::InvalidLatencyValue(_))));

    let _ = reg.ingest_event(
        PropertyChangeEvent {
            seq: 1,
            unit_instance_id: 55,
            property_id: AuPropertyId::BypassEffect,
            scope: AuScope::Output,
            element: 1,
            source_thread: DispatchThread::HostCallbackThread,
            timestamp_us: 100,
            payload_version: 1,
            reported_latency_seconds: Some(0.0),
        },
        48_000.0,
    );
    assert_eq!(reg.audit_snapshot().pending_dispatches, 1);
    assert!(reg.set_listener_enabled(id, false).is_ok());
    assert_eq!(reg.audit_snapshot().pending_dispatches, 0);
    assert_eq!(reg.audit_snapshot().active_listeners, 0);
}
