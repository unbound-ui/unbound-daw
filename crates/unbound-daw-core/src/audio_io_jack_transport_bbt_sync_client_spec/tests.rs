use super::{
    BbtPosition, ClientSyncState, HandoffReason, JackTransportCoordinator, JackTransportError,
    SyncArbiterAction, SyncClientConfig, TimebaseClaimMode, TimeoutPolicy, TransportState,
};

fn build_client(id: &str, slow: bool, timeout_us: u64, max_timeouts: u32) -> SyncClientConfig {
    SyncClientConfig {
        client_id: id.to_owned(),
        is_slow_sync: slow,
        timeout_us,
        max_consecutive_timeouts: max_timeouts,
        priority: 10,
    }
}

#[test]
fn slow_sync_waits_then_rolls_on_ready() {
    let mut coord =
        JackTransportCoordinator::new(48_000, 256, 50_000, TimeoutPolicy::StartAnyway).ok();
    assert!(coord.is_some());
    let Some(ref mut c) = coord else { return };

    assert!(
        c.register_client(build_client("daw-main", true, 40_000, 2))
            .is_ok()
    );
    assert!(
        c.register_client(build_client("synth-fast", false, 20_000, 2))
            .is_ok()
    );

    assert_eq!(
        c.request_locate_and_start(96_000, 1_000),
        Ok(TransportState::Starting)
    );
    let wait_report = c.arbitrate_sync_cycle(15_000);
    assert!(wait_report.is_ok());
    if let Ok(report) = wait_report {
        assert_eq!(report.next_state, TransportState::Starting);
        assert_eq!(report.action, SyncArbiterAction::HoldStarting);
        assert_eq!(report.pending_clients, vec!["daw-main".to_owned()]);
    }

    assert_eq!(
        c.acknowledge_client_ready("daw-main", 22_000),
        Ok(ClientSyncState::Ready)
    );
    let go_report = c.arbitrate_sync_cycle(23_000);
    assert!(go_report.is_ok());
    if let Ok(report) = go_report {
        assert_eq!(report.next_state, TransportState::Rolling);
        assert_eq!(report.action, SyncArbiterAction::StartRolling);
        assert!(report.pending_clients.is_empty());
    }
    assert_eq!(c.advance_transport_cycle(256), Ok(96_256));
}

#[test]
fn slow_sync_timeout_abort_and_bypass_policies() {
    let mut coord_abort =
        JackTransportCoordinator::new(48_000, 256, 30_000, TimeoutPolicy::AbortStart).ok();
    let Some(ref mut ca) = coord_abort else {
        return;
    };
    assert!(
        ca.register_client(build_client("disk-slow", true, 20_000, 1))
            .is_ok()
    );
    assert_eq!(
        ca.request_locate_and_start(0, 1_000),
        Ok(TransportState::Starting)
    );
    let abort_report = ca.arbitrate_sync_cycle(25_000);
    assert!(abort_report.is_ok());
    if let Ok(report) = abort_report {
        assert_eq!(report.next_state, TransportState::Stopped);
        assert_eq!(report.action, SyncArbiterAction::AbortToStopped);
        assert_eq!(report.timed_out_clients, vec!["disk-slow".to_owned()]);
    }

    let mut coord_bypass =
        JackTransportCoordinator::new(48_000, 256, 50_000, TimeoutPolicy::DegradeBypassClient).ok();
    let Some(ref mut cb) = coord_bypass else {
        return;
    };
    assert!(
        cb.register_client(build_client("tape-slow", true, 10_000, 2))
            .is_ok()
    );
    assert!(
        cb.claim_timebase_master("tape-slow", TimebaseClaimMode::Conditional, 1_000)
            .is_ok()
    );

    assert_eq!(
        cb.request_locate_and_start(0, 2_000),
        Ok(TransportState::Starting)
    );
    let first = cb.arbitrate_sync_cycle(15_000);
    assert!(first.is_ok());
    if let Ok(report) = first {
        assert_eq!(report.next_state, TransportState::Rolling);
        assert_eq!(report.action, SyncArbiterAction::ProceedWithTimeout);
        assert!(report.newly_bypassed_clients.is_empty());
    }
    assert!(cb.snapshot().master.is_some());

    assert_eq!(
        cb.request_locate_and_start(48_000, 20_000),
        Ok(TransportState::Starting)
    );
    let second = cb.arbitrate_sync_cycle(35_000);
    assert!(second.is_ok());
    if let Ok(report) = second {
        assert_eq!(report.next_state, TransportState::Rolling);
        assert_eq!(report.newly_bypassed_clients, vec!["tape-slow".to_owned()]);
    }
    assert!(cb.snapshot().master.is_none());
    assert!(cb.active_sync_client_ids().is_empty());
    let last_handoff = cb.handoff_history().last();
    assert_eq!(
        last_handoff.map(|h| h.reason),
        Some(HandoffReason::MasterBypassed)
    );
}

#[test]
fn bbt_compute_and_publish_with_epoch_checks() {
    let mut coord =
        JackTransportCoordinator::new(48_000, 256, 50_000, TimeoutPolicy::StartAnyway).ok();
    let Some(ref mut c) = coord else { return };
    assert!(
        c.register_client(build_client("master-a", false, 20_000, 2))
            .is_ok()
    );
    assert!(
        c.register_client(build_client("master-b", false, 20_000, 2))
            .is_ok()
    );

    let claimed = c.claim_timebase_master("master-a", TimebaseClaimMode::Conditional, 1_000);
    assert!(claimed.is_ok());
    let epoch_a = claimed.ok().map(|m| m.epoch).unwrap_or(0);

    let bbt = BbtPosition::compute_from_frame(
        96_000,
        48_000,
        120_000,
        4,
        4,
        960,
        epoch_a,
        "master-a".to_owned(),
    );
    assert!(bbt.is_ok());
    let Ok(bbt_pos) = bbt else { return };
    assert_eq!(bbt_pos.bar, 2);
    assert_eq!(bbt_pos.beat, 1);
    assert_eq!(bbt_pos.tick, 0);
    assert_eq!(bbt_pos.to_total_ticks(), Ok(3_840));

    let receipt = c.publish_bbt("master-a", bbt_pos.clone());
    assert!(receipt.is_ok());
    let advanced = bbt_pos.advance_frames(24_000);
    assert!(advanced.is_ok());
    if let Ok(next_pos) = advanced {
        assert_eq!(next_pos.bar, 2);
        assert_eq!(next_pos.beat, 2);
        assert_eq!(next_pos.tick, 0);
        assert!(c.publish_bbt("master-a", next_pos).is_ok());
    }

    assert_eq!(
        c.publish_bbt("master-a", bbt_pos.clone()),
        Err(JackTransportError::BbtFrameOutOfOrder {
            last_frame: 120_000,
            actual_frame: 96_000,
        })
    );

    let handoff = c.handoff_timebase_master("master-a", "master-b", 5_000);
    assert!(handoff.is_ok());
    let epoch_b = handoff.ok().map(|m| m.epoch).unwrap_or(0);
    assert!(epoch_b > epoch_a);

    assert_eq!(
        c.publish_bbt("master-a", bbt_pos.clone()),
        Err(JackTransportError::NotTimebaseMaster {
            requested: "master-a".to_owned(),
            holder: Some("master-b".to_owned()),
        })
    );

    let stale = BbtPosition::compute_from_frame(
        144_000,
        48_000,
        120_000,
        4,
        4,
        960,
        epoch_a,
        "master-b".to_owned(),
    );
    assert!(stale.is_ok());
    if let Ok(stale_pos) = stale {
        assert_eq!(
            c.publish_bbt("master-b", stale_pos),
            Err(JackTransportError::TimebaseEpochMismatch {
                expected: epoch_b,
                actual: epoch_a,
            })
        );
    }
}

#[test]
fn timebase_conditional_preemptive_and_unregister_handoff() {
    let mut coord =
        JackTransportCoordinator::new(48_000, 128, 50_000, TimeoutPolicy::StartAnyway).ok();
    let Some(ref mut c) = coord else { return };
    assert!(
        c.register_client(build_client("client-1", false, 20_000, 2))
            .is_ok()
    );
    assert!(
        c.register_client(build_client("client-2", false, 20_000, 2))
            .is_ok()
    );

    assert!(
        c.claim_timebase_master("client-1", TimebaseClaimMode::Conditional, 100)
            .is_ok()
    );
    assert_eq!(
        c.claim_timebase_master("client-2", TimebaseClaimMode::Conditional, 200),
        Err(JackTransportError::TimebaseAlreadyHeld {
            holder: "client-1".to_owned(),
            requested: "client-2".to_owned(),
        })
    );
    assert_eq!(
        c.handoff_timebase_master("client-1", "client-1", 250),
        Err(JackTransportError::HandoffToSelf("client-1".to_owned()))
    );
    assert!(
        c.claim_timebase_master("client-2", TimebaseClaimMode::Unconditional, 300)
            .is_ok()
    );
    assert_eq!(c.unregister_client("client-2", 400), Ok(true));
    assert!(c.snapshot().master.is_none());
    let error_text = JackTransportError::InvalidTimeSignature {
        beats_per_bar: 0,
        beat_type: 4,
    }
    .to_string();
    assert!(error_text.contains("拍号无效"));
}
