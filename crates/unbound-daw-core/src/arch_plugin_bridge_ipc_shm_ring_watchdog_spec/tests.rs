use super::{
    BridgeId, BridgeWatchdogError, PluginBridgeWatchdogRegistry, RingAnomalyKind,
    RingCursorSnapshot, SampleFormat, ShmRingLayoutSpec, WatchdogAction, WatchdogPhase,
    WatchdogPolicy, WatchdogStepInput,
};

fn make_snapshot(
    layout: &ShmRingLayoutSpec,
    epoch: u64,
    sequence_id: u64,
    out_w: u64,
    out_r: u64,
    in_w: u64,
    in_r: u64,
) -> RingCursorSnapshot {
    RingCursorSnapshot {
        epoch,
        sequence_id,
        outbound_write_index: out_w,
        outbound_read_index: out_r,
        inbound_write_index: in_w,
        inbound_read_index: in_r,
        underrun_delta: 0,
        overrun_delta: 0,
        header_checksum: layout.checksum_for_epoch(epoch),
    }
}

#[test]
fn layout_geometry_is_aligned_and_disjoint() -> Result<(), BridgeWatchdogError> {
    let layout = ShmRingLayoutSpec::standard(2, 256, 8);
    let geom = layout.compute_geometry()?;
    assert!(geom.cursors_are_cache_line_isolated());
    assert!(geom.regions_are_ordered_and_disjoint());
    assert_eq!(geom.slot_stride_bytes, 2 * 256 * 4);
    assert_eq!(geom.audio_ring_bytes, geom.slot_stride_bytes * 8);
    assert!(geom.total_bytes > geom.footer_offset);
    Ok(())
}

#[test]
fn layout_rejects_invalid_parameters() {
    let mut bad_magic = ShmRingLayoutSpec::standard(2, 256, 8);
    bad_magic.magic = 0x1234;
    assert!(matches!(
        bad_magic.validate(),
        Err(BridgeWatchdogError::InvalidMagic { .. })
    ));

    let mut bad_version = ShmRingLayoutSpec::standard(2, 256, 8);
    bad_version.protocol_major = 9;
    assert!(matches!(
        bad_version.validate(),
        Err(BridgeWatchdogError::UnsupportedVersion { .. })
    ));

    let mut bad_frames = ShmRingLayoutSpec::standard(2, 300, 8);
    bad_frames.sample_format = SampleFormat::F64Planar;
    assert!(matches!(
        bad_frames.validate(),
        Err(BridgeWatchdogError::InvalidBlockFrames { .. })
    ));

    let bad_slots = ShmRingLayoutSpec::standard(2, 256, 6);
    assert!(matches!(
        bad_slots.validate(),
        Err(BridgeWatchdogError::InvalidSlotCount { .. })
    ));

    let mut bad_header = ShmRingLayoutSpec::standard(2, 256, 8);
    bad_header.header_bytes = 130;
    assert!(matches!(
        bad_header.validate(),
        Err(BridgeWatchdogError::InvalidHeaderSize { .. })
    ));
}

#[test]
fn handshake_and_healthy_step_flow() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(42);
    let layout = ShmRingLayoutSpec::standard(2, 128, 8);
    let policy = WatchdogPolicy::standard();
    reg.register_bridge(id, String::from("EQ-Pro"), layout.clone(), policy, 100)?;

    let bad_cs = reg.confirm_handshake(id, 1, 999, 120);
    assert!(matches!(
        bad_cs,
        Err(BridgeWatchdogError::ChecksumMismatch { .. })
    ));

    let ev = reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 150)?;
    assert_eq!(ev.from_phase, WatchdogPhase::Initializing);
    assert_eq!(ev.to_phase, WatchdogPhase::Healthy);
    assert_eq!(ev.action, WatchdogAction::RestoreHealthy);

    let outcome = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 200,
        heartbeat_received: true,
        snapshot: make_snapshot(&layout, 1, 1, 4, 3, 3, 2),
    })?;
    assert_eq!(outcome.phase, WatchdogPhase::Healthy);
    assert!(outcome.health.anomalies.is_empty());
    assert_eq!(outcome.health.outbound_occupancy, 1);
    assert_eq!(outcome.health.inbound_occupancy, 1);
    assert!(outcome.event.is_none());
    reg.validate_all_invariants()?;
    Ok(())
}

#[test]
fn degraded_and_recovery_transitions() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(7);
    let layout = ShmRingLayoutSpec::standard(2, 128, 8);
    let mut policy = WatchdogPolicy::standard();
    policy.healthy_recovery_heartbeats = 2;
    reg.register_bridge(id, String::from("Comp"), layout.clone(), policy, 0)?;
    reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 10)?;

    let degraded = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 200,
        heartbeat_received: false,
        snapshot: make_snapshot(&layout, 1, 1, 2, 2, 2, 2),
    })?;
    assert_eq!(degraded.phase, WatchdogPhase::Degraded);
    assert_eq!(degraded.action, WatchdogAction::MarkDegraded);

    let first_ok = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 250,
        heartbeat_received: true,
        snapshot: make_snapshot(&layout, 1, 2, 3, 3, 3, 3),
    })?;
    assert_eq!(first_ok.phase, WatchdogPhase::Degraded);

    let recovered = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 300,
        heartbeat_received: true,
        snapshot: make_snapshot(&layout, 1, 3, 4, 4, 4, 4),
    })?;
    assert_eq!(recovered.phase, WatchdogPhase::Healthy);
    assert_eq!(recovered.action, WatchdogAction::RestoreHealthy);
    Ok(())
}

#[test]
fn frozen_cursor_triggers_auto_bypass() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(99);
    let layout = ShmRingLayoutSpec::standard(2, 128, 8);
    let mut policy = WatchdogPolicy::standard();
    policy.max_frozen_cycles = 3;
    reg.register_bridge(id, String::from("Reverb"), layout.clone(), policy, 0)?;
    reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 10)?;

    for step in 1..=2 {
        let out = reg.step_watchdog(WatchdogStepInput {
            bridge_id: id,
            now_ms: 10 + step * 20,
            heartbeat_received: true,
            snapshot: make_snapshot(&layout, 1, step, step, 0, 0, 0),
        })?;
        assert_eq!(out.phase, WatchdogPhase::Healthy);
    }

    let stalled = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 70,
        heartbeat_received: true,
        snapshot: make_snapshot(&layout, 1, 3, 3, 0, 0, 0),
    })?;
    assert_eq!(stalled.phase, WatchdogPhase::Bypassed);
    assert_eq!(stalled.action, WatchdogAction::TriggerBypass);
    assert!(stalled.health.anomalies.contains(&RingAnomalyKind::CursorFrozen));

    let clear_ev = reg.clear_bypass(id, 100)?;
    assert_eq!(clear_ev.to_phase, WatchdogPhase::Recovering);
    let slot = reg.get(id).ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
    assert_eq!(slot.epoch, 2);
    Ok(())
}

#[test]
fn crash_loop_trips_quarantine_breaker() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(500);
    let layout = ShmRingLayoutSpec::standard(2, 256, 8);
    let policy = WatchdogPolicy::standard();
    reg.register_bridge(id, String::from("Synth"), layout.clone(), policy, 1_000)?;
    reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 1_050)?;

    let e1 = reg.record_worker_crash(id, 2_000, "信号中断")?;
    assert_eq!(e1.to_phase, WatchdogPhase::Recovering);
    assert_eq!(e1.action, WatchdogAction::ScheduleRestart { backoff_ms: 250 });

    let e2 = reg.record_worker_crash(id, 5_000, "段错误")?;
    assert_eq!(e2.to_phase, WatchdogPhase::Recovering);
    assert_eq!(e2.action, WatchdogAction::ScheduleRestart { backoff_ms: 500 });

    let e3 = reg.record_worker_crash(id, 10_000, "异常终止")?;
    assert_eq!(e3.to_phase, WatchdogPhase::Quarantined);
    assert_eq!(e3.action, WatchdogAction::Quarantine);

    let snap = reg.export_snapshot();
    assert_eq!(snap.total_bridges, 1);
    assert_eq!(snap.total_restarts, 2);
    assert!(snap.quarantined_ids.contains(&id));
    Ok(())
}

#[test]
fn corrupt_occupancy_and_epoch_mismatch_detected() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(12);
    let layout = ShmRingLayoutSpec::standard(2, 64, 4);
    let mut policy = WatchdogPolicy::standard();
    policy.auto_bypass_on_stall = false;
    reg.register_bridge(id, String::from("Delay"), layout.clone(), policy, 0)?;
    reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 10)?;

    let bad = reg.step_watchdog(WatchdogStepInput {
        bridge_id: id,
        now_ms: 20,
        heartbeat_received: true,
        snapshot: RingCursorSnapshot {
            epoch: 2,
            sequence_id: 1,
            outbound_write_index: 10,
            outbound_read_index: 1,
            inbound_write_index: 1,
            inbound_read_index: 1,
            underrun_delta: 2,
            overrun_delta: 1,
            header_checksum: 0,
        },
    })?;
    assert_eq!(bad.phase, WatchdogPhase::Stalled);
    assert!(bad.health.anomalies.contains(&RingAnomalyKind::EpochMismatch));
    assert!(bad.health.anomalies.contains(&RingAnomalyKind::InvalidChecksum));
    assert!(bad.health.anomalies.contains(&RingAnomalyKind::CorruptOccupancy));
    assert!(bad.health.anomalies.contains(&RingAnomalyKind::RingUnderrun));
    assert!(bad.health.anomalies.contains(&RingAnomalyKind::RingOverrun));

    let snap = reg.export_snapshot();
    assert_eq!(snap.total_underruns, 2);
    assert_eq!(snap.total_overruns, 1);
    Ok(())
}

#[test]
fn timestamp_regression_and_termination_errors() -> Result<(), BridgeWatchdogError> {
    let mut reg = PluginBridgeWatchdogRegistry::new();
    let id = BridgeId(3);
    let layout = ShmRingLayoutSpec::standard(1, 64, 4);
    let policy = WatchdogPolicy::standard();
    reg.register_bridge(id, String::from("Limiter"), layout.clone(), policy, 100)?;

    let regressed = reg.confirm_handshake(id, 1, layout.checksum_for_epoch(1), 50);
    assert!(matches!(
        regressed,
        Err(BridgeWatchdogError::TimestampRegression { .. })
    ));

    let term = reg.terminate_bridge(id, 200)?;
    assert_eq!(term.to_phase, WatchdogPhase::Terminated);
    let err_msg = BridgeWatchdogError::BridgeNotFound { id }.to_string();
    assert!(err_msg.contains("未找到插件桥接实例"));
    Ok(())
}
