use super::*;

#[test]
fn transport_transitions_stopped_starting_rolling_and_net_starting() {
    let mut sm = JackTransportStateMachine::new(JackTransportConfig::default()).ok();
    assert!(sm.is_some());
    let Some(sm) = sm.as_mut() else {
        return;
    };

    assert_eq!(sm.state(), TransportState::Stopped);
    let err = sm.transition_direct(TransportState::Rolling, 100);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("非法的传输状态迁移"));
    }

    assert_eq!(sm.request_start(100), Ok(TransportState::Starting));
    assert_eq!(sm.request_net_start(200), Ok(TransportState::NetStarting));
    assert_eq!(
        sm.transition_direct(TransportState::Rolling, 300),
        Ok(TransportState::Rolling)
    );
    assert_eq!(sm.transition_count(), 3);

    assert_eq!(sm.request_stop(), TransportState::Stopped);
    assert_eq!(sm.request_net_start(400), Ok(TransportState::NetStarting));
    assert_eq!(sm.request_stop(), TransportState::Stopped);
}

#[test]
fn slow_sync_waits_for_all_clients_then_rolls() {
    let mut sm = match JackTransportStateMachine::new(JackTransportConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(sm.register_slow_sync_client("synth-a", 1_000_000).is_ok());
    assert!(sm.register_slow_sync_client("tape-b", 1_000_000).is_ok());
    assert!(sm.register_slow_sync_client("synth-a", 500_000).is_err());

    assert_eq!(sm.request_start(10_000), Ok(TransportState::Starting));
    assert!(
        sm.transition_direct(TransportState::Rolling, 11_000)
            .is_err()
    );

    let out1 = match sm.report_client_ready("synth-a", 20_000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(out1.current_state, TransportState::Starting);
    assert!(!out1.forced_roll);

    let out2 = match sm.report_client_ready("tape-b", 25_000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(out2.current_state, TransportState::Rolling);
    assert!(!out2.forced_roll);

    let roll_out = sm.poll_sync_cycle(30_000, 256);
    assert_eq!(roll_out.current_state, TransportState::Rolling);
    assert_eq!(sm.frame(), 256);
}

#[test]
fn slow_sync_timeout_force_roll_policy() {
    let config = JackTransportConfig {
        sync_timeout_us: 500_000,
        max_timeout_cycles: 3,
        timeout_policy: SlowSyncTimeoutPolicy::ForceRollAfterTimeout,
        ..JackTransportConfig::default()
    };
    let mut sm = match JackTransportStateMachine::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(sm.register_slow_sync_client("slow-client", 200_000).is_ok());
    assert!(sm.register_slow_sync_client("fast-client", 200_000).is_ok());
    assert_eq!(sm.request_start(0), Ok(TransportState::Starting));
    assert!(sm.report_client_ready("fast-client", 50_000).is_ok());

    let out = sm.poll_sync_cycle(600_000, 128);
    assert_eq!(out.previous_state, TransportState::Starting);
    assert_eq!(out.current_state, TransportState::Rolling);
    assert!(out.forced_roll);
    assert!(out.timed_out_clients.contains("slow-client"));
    assert!(out.dropped_clients.is_empty());
    assert!(sm.forced_release_clients().contains("slow-client"));
    assert_eq!(sm.clients().len(), 2);
}

#[test]
fn slow_sync_timeout_hold_and_drop_policies() {
    let hold_config = JackTransportConfig {
        sync_timeout_us: 100_000,
        max_timeout_cycles: 2,
        timeout_policy: SlowSyncTimeoutPolicy::HoldUntilAllReady,
        ..JackTransportConfig::default()
    };
    let mut hold_sm = match JackTransportStateMachine::new(hold_config) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(hold_sm.register_slow_sync_client("stall-a", 50_000).is_ok());
    assert_eq!(hold_sm.request_start(0), Ok(TransportState::Starting));
    let hold_out = hold_sm.poll_sync_cycle(200_000, 64);
    assert_eq!(hold_out.current_state, TransportState::Starting);
    assert!(!hold_out.forced_roll);
    assert!(hold_out.timed_out_clients.contains("stall-a"));

    let drop_config = JackTransportConfig {
        sync_timeout_us: 100_000,
        max_timeout_cycles: 2,
        timeout_policy: SlowSyncTimeoutPolicy::DropTimedOutClient,
        ..JackTransportConfig::default()
    };
    let mut drop_sm = match JackTransportStateMachine::new(drop_config) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(drop_sm.register_slow_sync_client("stall-b", 50_000).is_ok());
    assert_eq!(drop_sm.request_start(0), Ok(TransportState::Starting));
    let drop_out = drop_sm.poll_sync_cycle(200_000, 64);
    assert_eq!(drop_out.current_state, TransportState::Rolling);
    assert!(drop_out.forced_roll);
    assert!(drop_out.dropped_clients.contains("stall-b"));
    assert!(drop_sm.clients().is_empty());
}

#[test]
fn timebase_master_conditional_and_unconditional_takeover() {
    let mut sm = match JackTransportStateMachine::new(JackTransportConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };

    let first = match sm.acquire_timebase_master("daw-main", TimebaseAcquireMode::Conditional) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(first.granted_owner, "daw-main");
    assert_eq!(first.replaced_owner, None);
    assert_eq!(first.epoch, 1);

    let denied = sm.acquire_timebase_master("sequencer-b", TimebaseAcquireMode::Conditional);
    assert!(denied.is_err());
    if let Err(e) = denied {
        assert!(e.to_string().contains("条件接管失败"));
    }

    let forced = match sm.acquire_timebase_master("sequencer-b", TimebaseAcquireMode::Unconditional)
    {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(forced.granted_owner, "sequencer-b");
    assert_eq!(forced.replaced_owner.as_deref(), Some("daw-main"));
    assert_eq!(forced.epoch, 2);

    assert!(sm.release_timebase_master("daw-main").is_err());
    assert_eq!(sm.release_timebase_master("sequencer-b"), Ok(2));
    assert!(!sm.timebase_master().active);
    assert_eq!(sm.timebase_master().owner_id, None);
}

#[test]
fn bbt_and_frame_bidirectional_sync_roundtrip() {
    let config = JackTransportConfig {
        sample_rate: 48_000,
        bpm_millies: 120_000,
        beats_per_bar: 4,
        beat_type: 4,
        ticks_per_beat: 1_920,
        bbt_tolerance_frames: 1,
        ..JackTransportConfig::default()
    };
    let sm = match JackTransportStateMachine::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let bar2_frame = 96_000_u64;
    let bbt = match sm.frame_to_bbt(bar2_frame) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(bbt.bar, 2);
    assert_eq!(bbt.beat, 1);
    assert_eq!(bbt.tick, 0);

    let back = match sm.bbt_to_frame(&bbt) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(back, bar2_frame);

    for probe in [0_u64, 12_000, 24_000, 48_000, 96_000, 132_000, 240_125] {
        let report = match sm.verify_bbt_frame_roundtrip(probe) {
            Ok(v) => v,
            Err(_) => return,
        };
        assert!(report.within_tolerance);
        assert!(report.drift_frames <= 1);
    }

    let bad_bbt = BbtPosition {
        bar: 0,
        ..BbtPosition::default_start()
    };
    let err = sm.bbt_to_frame(&bad_bbt);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("小节号必须从一计数"));
    }
}

#[test]
fn locate_while_rolling_reenters_starting_sync() {
    let mut sm = match JackTransportStateMachine::new(JackTransportConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(sm.register_slow_sync_client("sampler", 500_000).is_ok());
    assert_eq!(sm.request_start(0), Ok(TransportState::Starting));
    assert!(sm.report_client_ready("sampler", 10_000).is_ok());
    assert_eq!(sm.state(), TransportState::Rolling);

    assert_eq!(sm.locate(48_000, 20_000), TransportState::Starting);
    assert_eq!(sm.frame(), 48_000);
    assert_eq!(
        sm.clients().get("sampler").map(|c| c.state),
        Some(SlowSyncClientState::Pending)
    );
}
