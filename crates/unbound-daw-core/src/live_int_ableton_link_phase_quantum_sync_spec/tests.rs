use super::{
    ClockDriftFilter, ClockFilterConfig, ClockFilterState, ClockSample, LinkSessionEngine,
    LinkSyncConfig, LinkSyncError, PeerBeacon, PeerDescriptor, PeerHealth, PeerNodeId, PeerRole,
    PhaseLockConfig, PhaseLockController, PhaseLockMode, PreemptionMode, QuantumBoundary,
    SessionId, SessionTimeline, StartStopArbiter, StartStopDecision, StartStopEpoch,
    StartStopPolicy, TempoBpm, TimelineMergeDecision, TransportState, arbitrate_timeline_merge,
    normalize_phase, signed_phase_error,
};

type TestResult = Result<(), LinkSyncError>;

fn make_engine(
    policy: StartStopPolicy,
    preemption: PreemptionMode,
    role: PeerRole,
) -> Result<LinkSessionEngine, LinkSyncError> {
    let mut cfg = LinkSyncConfig::default();
    cfg.start_stop_policy = policy;
    cfg.preemption_mode = preemption;
    let sid = SessionId::new(100)?;
    let local_id = PeerNodeId::new(10)?;
    let local = PeerDescriptor::new(local_id, "主工作站", role, true)?;
    let tempo = TempoBpm::new(120.0)?;
    LinkSessionEngine::new(cfg, sid, local, tempo, QuantumBoundary::Four, 1_000_000)
}

#[test]
fn ids_and_quantum_validation() -> TestResult {
    assert!(PeerNodeId::new(0).is_err());
    assert!(SessionId::new(0).is_err());
    assert_eq!(PeerNodeId::new(7)?.raw(), 7);
    assert_eq!(SessionId::new(9)?.raw(), 9);
    assert_eq!(format!("{}", PeerNodeId::new(3)?), "node-3");
    assert_eq!(format!("{}", SessionId::new(5)?), "session-5");

    for beats in QuantumBoundary::supported_values() {
        let q = QuantumBoundary::from_beats(beats)?;
        assert_eq!(q.beats(), beats);
        assert_eq!(q.beats_f64(), f64::from(beats));
    }
    assert!(QuantumBoundary::from_beats(0).is_err());
    assert!(QuantumBoundary::from_beats(2).is_err());
    assert!(QuantumBoundary::from_beats(5).is_err());
    assert!(QuantumBoundary::from_beats(7).is_err());
    assert!(QuantumBoundary::from_beats(16).is_err());
    assert_eq!(format!("{}", QuantumBoundary::Six), "6拍");
    Ok(())
}

#[test]
fn tempo_bounds_and_conversions() -> TestResult {
    assert!(TempoBpm::new(19.9).is_err());
    assert!(TempoBpm::new(999.1).is_err());
    assert!(TempoBpm::new(f64::NAN).is_err());
    assert!(TempoBpm::new(f64::INFINITY).is_err());
    let t = TempoBpm::new(120.0)?;
    assert!((t.micros_per_beat() - 500_000.0).abs() < 1e-6);
    assert!((t.beats_per_microsecond() - 2e-6).abs() < 1e-12);
    assert_eq!(format!("{t}"), "120.000 BPM");
    Ok(())
}

#[test]
fn timeline_beat_time_and_quantum_boundaries() -> TestResult {
    let sid = SessionId::new(1)?;
    let peer = PeerNodeId::new(1)?;
    let tempo = TempoBpm::new(120.0)?;
    let tl = SessionTimeline::new(sid, tempo, 0.0, 1_000_000, 1, peer, QuantumBoundary::Four)?;

    assert!((tl.beat_at_time(1_500_000) - 1.0).abs() < 1e-9);
    assert!((tl.beat_at_time(3_000_000) - 4.0).abs() < 1e-9);
    assert_eq!(tl.time_at_beat(4.0)?, 3_000_000);
    assert!((tl.phase_at_time(2_250_000) - 2.5).abs() < 1e-9);

    assert!((tl.next_quantum_beat(1_000_000, true) - 0.0).abs() < 1e-9);
    assert!((tl.next_quantum_beat(1_000_000, false) - 4.0).abs() < 1e-9);
    assert_eq!(tl.next_quantum_time_us(2_250_000, false)?, 3_000_000);

    let rebased = tl.rebase_tempo(TempoBpm::new(60.0)?, 2_000_000, peer);
    assert_eq!(rebased.revision(), 2);
    assert!((rebased.beat_at_time(2_000_000) - 2.0).abs() < 1e-9);
    assert!((rebased.beat_at_time(3_000_000) - 3.0).abs() < 1e-9);

    let tl3 = tl.rebase_quantum(QuantumBoundary::Three, 2_000_000, peer);
    assert_eq!(tl3.quantum(), QuantumBoundary::Three);
    assert!((tl3.next_quantum_beat(2_000_000, false) - 3.0).abs() < 1e-9);

    let tl8 = tl.rebase_quantum(QuantumBoundary::Eight, 2_000_000, peer);
    assert_eq!(tl8.quantum(), QuantumBoundary::Eight);
    assert!((tl8.next_quantum_beat(2_000_000, false) - 8.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn phase_normalization_and_signed_error() {
    assert!((normalize_phase(4.0, 4.0) - 0.0).abs() < 1e-9);
    assert!((normalize_phase(-0.5, 4.0) - 3.5).abs() < 1e-9);
    assert!((normalize_phase(7.25, 3.0) - 1.25).abs() < 1e-9);

    assert!((signed_phase_error(0.1, 3.9, 4.0) - (-0.2)).abs() < 1e-9);
    assert!((signed_phase_error(3.9, 0.1, 4.0) - 0.2).abs() < 1e-9);
    assert!((signed_phase_error(1.0, 1.0, 6.0) - 0.0).abs() < 1e-9);
}

#[test]
fn timeline_merge_arbitration_rules() -> TestResult {
    let sid = SessionId::new(10)?;
    let p1 = PeerNodeId::new(1)?;
    let p2 = PeerNodeId::new(2)?;
    let local = SessionTimeline::new(
        sid,
        TempoBpm::new(120.0)?,
        0.0,
        1_000_000,
        2,
        p1,
        QuantumBoundary::Four,
    )?;

    let stale = SessionTimeline::new(
        sid,
        TempoBpm::new(140.0)?,
        0.0,
        1_000_000,
        1,
        p2,
        QuantumBoundary::Four,
    )?;
    let out_stale = arbitrate_timeline_merge(&local, &stale, 1_500_000, 10_000_000, 0.001)?;
    assert_eq!(out_stale.decision, TimelineMergeDecision::KeepLocal);

    let same_rev_higher_peer = SessionTimeline::new(
        sid,
        TempoBpm::new(128.0)?,
        0.0,
        1_000_000,
        2,
        p2,
        QuantumBoundary::Four,
    )?;
    let out_tie =
        arbitrate_timeline_merge(&local, &same_rev_higher_peer, 1_500_000, 10_000_000, 0.001)?;
    assert_eq!(out_tie.decision, TimelineMergeDecision::AdoptRemote);
    assert!((out_tie.adopted_timeline.tempo().value() - 128.0).abs() < 1e-6);

    let same_tempo = SessionTimeline::new(
        sid,
        TempoBpm::new(120.0)?,
        0.25,
        1_000_000,
        3,
        p2,
        QuantumBoundary::Four,
    )?;
    let out_same = arbitrate_timeline_merge(&local, &same_tempo, 1_500_000, 10_000_000, 0.001)?;
    assert_eq!(out_same.decision, TimelineMergeDecision::RebaseSameTempo);

    let far_origin = SessionTimeline::new(
        sid,
        TempoBpm::new(130.0)?,
        0.0,
        90_000_000,
        9,
        p2,
        QuantumBoundary::Four,
    )?;
    let out_far = arbitrate_timeline_merge(&local, &far_origin, 1_500_000, 5_000_000, 0.001)?;
    assert_eq!(out_far.decision, TimelineMergeDecision::RejectedInvalid);

    let wrong_sid = SessionTimeline::new(
        SessionId::new(99)?,
        TempoBpm::new(120.0)?,
        0.0,
        1_000_000,
        5,
        p2,
        QuantumBoundary::Four,
    )?;
    assert!(matches!(
        arbitrate_timeline_merge(&local, &wrong_sid, 1_500_000, 5_000_000, 0.001),
        Err(LinkSyncError::SessionMismatch { .. })
    ));
    Ok(())
}

#[test]
fn phase_lock_controller_modes_and_launch_plan() -> TestResult {
    let cfg = PhaseLockConfig::default();
    let mut ctrl = PhaseLockController::new(cfg)?;
    let sid = SessionId::new(2)?;
    let p = PeerNodeId::new(1)?;
    let t = TempoBpm::new(120.0)?;

    let local = SessionTimeline::new(sid, t, 0.0, 0, 1, p, QuantumBoundary::Four)?;
    let locked_target = SessionTimeline::new(sid, t, 0.002, 0, 2, p, QuantumBoundary::Four)?;
    let rep_lock = ctrl.step_lock(&local, &locked_target, 500_000)?;
    assert_eq!(rep_lock.mode, PhaseLockMode::Locked);
    assert_eq!(ctrl.lock_streak_ticks(), 1);

    let soft_target = SessionTimeline::new(sid, t, 0.20, 0, 3, p, QuantumBoundary::Four)?;
    let rep_soft = ctrl.step_lock(&local, &soft_target, 500_000)?;
    assert_eq!(rep_soft.mode, PhaseLockMode::SoftPull);
    assert!((rep_soft.applied_correction_beats - 0.08).abs() < 1e-9);

    let snap_target = SessionTimeline::new(sid, t, 1.2, 0, 4, p, QuantumBoundary::Four)?;
    let rep_snap = ctrl.step_lock(&local, &snap_target, 500_000)?;
    assert_eq!(rep_snap.mode, PhaseLockMode::HardSnapPending);
    assert_eq!(ctrl.hard_snap_count(), 1);

    let plan = ctrl.plan_quantized_launch(&local, 100_000, 20_000, Some(QuantumBoundary::Six))?;
    assert_eq!(plan.quantum, QuantumBoundary::Six);
    assert!((plan.target_beat - 6.0).abs() < 1e-9);
    assert_eq!(plan.target_time_us, 3_000_000);
    assert!(matches!(
        ctrl.plan_quantized_launch(&local, 100_000, 1_000, None),
        Err(LinkSyncError::LaunchLeadTimeTooShort { .. })
    ));
    Ok(())
}

#[test]
fn start_stop_arbiter_preemption_and_alignment() -> TestResult {
    let sid = SessionId::new(3)?;
    let p1 = PeerNodeId::new(1)?;
    let p2 = PeerNodeId::new(2)?;
    let tl = SessionTimeline::new(
        sid,
        TempoBpm::new(120.0)?,
        0.0,
        1_000_000,
        1,
        p1,
        QuantumBoundary::Four,
    )?;

    let mut arbiter = StartStopArbiter::new(
        StartStopPolicy::FollowSession,
        PreemptionMode::AlignNextQuantum,
        p1,
        1_000_000,
    );
    let local_start = arbiter.request_local(true, &tl, 1_200_000, p1, true)?;
    assert_eq!(local_start.decision, StartStopDecision::ScheduledAtQuantum);
    assert_eq!(arbiter.transport_state(), TransportState::PreRoll);
    assert!(arbiter.advance_to(2_500_000).is_none());
    let fired = arbiter.advance_to(3_000_000);
    assert!(fired.is_some());
    assert_eq!(arbiter.transport_state(), TransportState::Playing);

    let older_stop = StartStopEpoch::new(false, 1_100_000, 1, p2, 1.0)?;
    let out_old = arbiter.ingest_remote(&older_stop, &tl, 3_100_000)?;
    assert_eq!(out_old.decision, StartStopDecision::IgnoredOlder);

    let newer_stop = StartStopEpoch::new(false, 3_200_000, 5, p2, 4.4)?;
    let out_stop = arbiter.ingest_remote(&newer_stop, &tl, 3_200_000)?;
    assert_eq!(out_stop.decision, StartStopDecision::ScheduledAtQuantum);
    assert_eq!(arbiter.transport_state(), TransportState::Stopping);
    assert!(arbiter.preemption_count() >= 1);
    assert!(arbiter.advance_to(5_000_000).is_some());
    assert_eq!(arbiter.transport_state(), TransportState::Stopped);

    arbiter.set_policy(StartStopPolicy::LocalOnly);
    let ignored = arbiter.ingest_remote(
        &StartStopEpoch::new(true, 6_000_000, 9, p2, 10.0)?,
        &tl,
        6_000_000,
    )?;
    assert_eq!(ignored.decision, StartStopDecision::IgnoredDisabled);
    Ok(())
}

#[test]
fn start_stop_reject_when_playing_and_protected() -> TestResult {
    let sid = SessionId::new(4)?;
    let p1 = PeerNodeId::new(1)?;
    let p2 = PeerNodeId::new(2)?;
    let tl = SessionTimeline::new(
        sid,
        TempoBpm::new(120.0)?,
        0.0,
        0,
        1,
        p1,
        QuantumBoundary::Four,
    )?;

    let mut reject_arbiter = StartStopArbiter::new(
        StartStopPolicy::FollowSession,
        PreemptionMode::RejectWhenPlaying,
        p1,
        0,
    );
    let _ = reject_arbiter.request_local(true, &tl, 0, p1, false)?;
    let stop_epoch = StartStopEpoch::new(false, 500_000, 3, p2, 1.0)?;
    let res = reject_arbiter.ingest_remote(&stop_epoch, &tl, 500_000)?;
    assert_eq!(res.decision, StartStopDecision::RejectedProtected);
    assert_eq!(reject_arbiter.transport_state(), TransportState::Playing);

    reject_arbiter.set_policy(StartStopPolicy::AllowPreempt);
    let res2 = reject_arbiter.ingest_remote(&stop_epoch, &tl, 550_000)?;
    assert_eq!(res2.decision, StartStopDecision::PreemptedLocal);
    assert_eq!(reject_arbiter.transport_state(), TransportState::Stopped);
    Ok(())
}

#[test]
fn clock_drift_filter_state_machine() -> TestResult {
    let mut cfg = ClockFilterConfig::default();
    cfg.warmup_samples = 3;
    cfg.window_size = 8;
    cfg.max_rtt_us = 10_000;
    cfg.outlier_threshold_us = 2_000.0;
    cfg.holdover_bad_samples = 2;
    cfg.fault_bad_samples = 4;
    let mut filter = ClockDriftFilter::new(cfg)?;
    let peer = PeerNodeId::new(8)?;

    for i in 0..3_i64 {
        let base = i * 1_000_000;
        let sample = ClockSample {
            peer_id: peer,
            local_tx_us: base,
            remote_rx_us: base + 1_500,
            remote_tx_us: base + 2_000,
            local_rx_us: base + 3_000,
        };
        let snap = filter.ingest_sample(&sample)?;
        if i < 2 {
            assert_eq!(snap.state, ClockFilterState::Warmup);
        } else {
            assert_eq!(snap.state, ClockFilterState::Tracking);
        }
    }

    let bad_rtt = ClockSample {
        peer_id: peer,
        local_tx_us: 4_000_000,
        remote_rx_us: 4_010_000,
        remote_tx_us: 4_011_000,
        local_rx_us: 4_030_000,
    };
    let s1 = filter.ingest_sample(&bad_rtt)?;
    assert_eq!(s1.consecutive_bad, 1);
    let s2 = filter.ingest_sample(&bad_rtt)?;
    assert_eq!(s2.state, ClockFilterState::Holdover);
    let _ = filter.ingest_sample(&bad_rtt)?;
    let s4 = filter.ingest_sample(&bad_rtt)?;
    assert_eq!(s4.state, ClockFilterState::Faulted);

    let invalid = ClockSample {
        peer_id: peer,
        local_tx_us: 100,
        remote_rx_us: 100,
        remote_tx_us: 100,
        local_rx_us: 50,
    };
    assert!(matches!(
        filter.ingest_sample(&invalid),
        Err(LinkSyncError::InvalidClockSample { .. })
    ));
    Ok(())
}

#[test]
fn engine_beacon_merge_mute_eviction_and_snapshot() -> TestResult {
    let mut engine = make_engine(
        StartStopPolicy::FollowSession,
        PreemptionMode::AlignNextQuantum,
        PeerRole::Participant,
    )?;
    let sid = engine.session_id();
    let remote_id = PeerNodeId::new(20)?;
    let remote_desc = PeerDescriptor::new(remote_id, "副节点", PeerRole::Participant, true)?;
    let remote_tl = SessionTimeline::new(
        sid,
        TempoBpm::new(128.0)?,
        1.0,
        1_000_000,
        5,
        remote_id,
        QuantumBoundary::Eight,
    )?;
    let beacon = PeerBeacon {
        descriptor: remote_desc.clone(),
        timeline: remote_tl,
        start_stop_epoch: StartStopEpoch::new(true, 1_100_000, 3, remote_id, 1.0)?,
        sent_at_us: 1_100_000,
        received_at_us: 1_200_000,
        clock_sample: Some(ClockSample {
            peer_id: remote_id,
            local_tx_us: 1_198_000,
            remote_rx_us: 1_199_000,
            remote_tx_us: 1_199_200,
            local_rx_us: 1_200_000,
        }),
    };

    let outcome = engine.ingest_peer_beacon(&beacon)?;
    assert_eq!(
        outcome.timeline_merge.decision,
        TimelineMergeDecision::AdoptRemote
    );
    assert_eq!(outcome.peer_health, PeerHealth::Healthy);
    assert_eq!(engine.timeline().quantum(), QuantumBoundary::Eight);
    assert_eq!(engine.transport_state(), TransportState::PreRoll);

    engine.set_peer_muted(remote_id, true)?;
    assert!(engine.muted_peer_ids().contains(&remote_id));
    engine.set_peer_muted(remote_id, false)?;
    assert!(!engine.muted_peer_ids().contains(&remote_id));

    let evict_mid = engine.evict_stale_peers(5_000_000)?;
    assert_eq!(evict_mid.degraded_peers, vec![remote_id]);
    assert!(evict_mid.evicted_peers.is_empty());

    let health = engine.health_report();
    assert_eq!(health.active_peer_count, 1);
    assert_eq!(health.total_merges, 1);

    let snap = engine.export_snapshot();
    assert_eq!(snap.session_id, sid);
    assert!(snap.active_peers.contains(&remote_id));

    let evict_end = engine.evict_stale_peers(20_000_000)?;
    assert_eq!(evict_end.evicted_peers, vec![remote_id]);
    assert_eq!(evict_end.remaining_active_count, 0);
    Ok(())
}

#[test]
fn engine_observer_and_time_regression_guards() -> TestResult {
    let mut observer = make_engine(
        StartStopPolicy::FollowSession,
        PreemptionMode::AlignNextQuantum,
        PeerRole::Observer,
    )?;
    assert!(matches!(
        observer.request_tempo_change(TempoBpm::new(130.0)?),
        Err(LinkSyncError::ObserverCannotLead { .. })
    ));
    assert!(matches!(
        observer.request_quantum_change(QuantumBoundary::Three),
        Err(LinkSyncError::ObserverCannotLead { .. })
    ));
    assert!(matches!(
        observer.request_local_start(true),
        Err(LinkSyncError::ObserverCannotLead { .. })
    ));
    assert!(matches!(
        observer.advance_to(500_000),
        Err(LinkSyncError::TimeRegression { .. })
    ));

    let mut leader = make_engine(
        StartStopPolicy::FollowSession,
        PreemptionMode::LastWriterWins,
        PeerRole::ProtectedLeader,
    )?;
    let _ = leader.request_local_start(false)?;
    let _ = leader.request_tempo_change(TempoBpm::new(140.0)?)?;
    let _ = leader.request_quantum_change(QuantumBoundary::Three)?;
    let _ = leader.request_local_stop()?;
    assert_eq!(leader.transport_state(), TransportState::Stopped);
    let err_text = format!("{}", LinkSyncError::UnsupportedQuantum { beats: 5 });
    assert!(err_text.contains("不支持的拍组边界"));
    Ok(())
}

#[test]
fn config_validation_and_error_messages() {
    let mut cfg = LinkSyncConfig::default();
    cfg.max_peers = 0;
    assert!(cfg.validate().is_err());

    let mut phase = PhaseLockConfig::default();
    phase.tolerance_beats = 0.0;
    assert!(phase.validate().is_err());

    let mut clock = ClockFilterConfig::default();
    clock.fault_bad_samples = clock.holdover_bad_samples;
    assert!(clock.validate().is_err());

    let desc_err = PeerDescriptor::new(
        match PeerNodeId::new(1) {
            Ok(id) => id,
            Err(_) => return,
        },
        "   ",
        PeerRole::Participant,
        true,
    );
    assert!(desc_err.is_err());
    if let Err(err) = desc_err {
        assert!(format!("{err}").contains("不能为空白"));
    }
}
