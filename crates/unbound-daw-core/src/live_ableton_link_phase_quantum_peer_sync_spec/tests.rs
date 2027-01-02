use super::{
    BeatTimeline, ClockMicros, ClockOffsetMedianFilter, ClockProbeSample, DiagnosticSeverity,
    LinkPeerSyncEngine, LinkPeerSyncError, LinkSyncConfig, PeerAnnouncement, PeerHealthState,
    PeerId, PhaseAlignmentPolicy, SessionConnectivityMode, SessionId, SessionMergeDecision,
    StartStopState, max_supported_bpm, max_supported_quantum, min_supported_bpm,
    min_supported_quantum,
};

fn build_engine(
    peer_id: u64,
    session_id: u64,
    bpm: f64,
    quantum: f64,
) -> Result<LinkPeerSyncEngine, LinkPeerSyncError> {
    let mut cfg = LinkSyncConfig::default_for(PeerId(peer_id), SessionId(session_id));
    cfg.initial_bpm = bpm;
    cfg.quantum_beats = quantum;
    LinkPeerSyncEngine::new(cfg, ClockMicros(0))
}

fn make_announcement(
    peer_id: u64,
    session_id: u64,
    session_peer_count: usize,
    tempo_bpm: f64,
    anchor_beat: f64,
    anchor_time_us: i64,
    revision: u64,
    rtt_us: u64,
    offset_us: i64,
) -> Result<PeerAnnouncement, LinkPeerSyncError> {
    let timeline = BeatTimeline::new(
        tempo_bpm,
        anchor_beat,
        ClockMicros(anchor_time_us),
        revision,
        PeerId(peer_id),
    )?;
    Ok(PeerAnnouncement {
        peer_id: PeerId(peer_id),
        session_id: SessionId(session_id),
        session_peer_count,
        timeline,
        start_stop_state: StartStopState::Stopped,
        start_stop_revision: 0,
        start_stop_target_beat: None,
        rtt_us,
        raw_clock_offset_us: offset_us,
    })
}

#[test]
fn test_config_validation_rejects_invalid_bounds_in_chinese() {
    assert!(min_supported_bpm() < max_supported_bpm());
    assert!(min_supported_quantum() < max_supported_quantum());

    let mut bad_bpm = LinkSyncConfig::default_for(PeerId(1), SessionId(10));
    bad_bpm.initial_bpm = 10.0;
    let bpm_err = bad_bpm.validate();
    assert!(matches!(bpm_err, Err(LinkPeerSyncError::InvalidBpm { .. })));
    if let Err(err) = bpm_err {
        let msg = err.to_string();
        assert!(msg.contains("节拍速度无效"));
    }

    let mut bad_quantum = LinkSyncConfig::default_for(PeerId(1), SessionId(10));
    bad_quantum.quantum_beats = 0.5;
    let quantum_err = bad_quantum.validate();
    assert!(matches!(
        quantum_err,
        Err(LinkPeerSyncError::InvalidQuantum { .. })
    ));
    if let Err(err) = quantum_err {
        assert!(err.to_string().contains("相位量子长度无效"));
    }

    let mut bad_window = LinkSyncConfig::default_for(PeerId(1), SessionId(10));
    bad_window.rtt_filter_window = 6;
    let window_err = bad_window.validate();
    assert!(matches!(
        window_err,
        Err(LinkPeerSyncError::InvalidFilterWindow { .. })
    ));
    if let Err(err) = window_err {
        assert!(err.to_string().contains("中位数滤波窗口长度无效"));
    }

    let mut bad_ttl = LinkSyncConfig::default_for(PeerId(1), SessionId(10));
    bad_ttl.heartbeat_ttl_us = 1000;
    assert!(matches!(
        bad_ttl.validate(),
        Err(LinkPeerSyncError::InvalidHeartbeatTtl { .. })
    ));

    let mut bad_slew = LinkSyncConfig::default_for(PeerId(1), SessionId(10));
    bad_slew.max_bpm_slew_per_sec = -2.0;
    assert!(matches!(
        bad_slew.validate(),
        Err(LinkPeerSyncError::InvalidSlewRate { .. })
    ));
}

#[test]
fn test_beat_timeline_mapping_and_continuous_reanchor() -> Result<(), LinkPeerSyncError> {
    let timeline = BeatTimeline::new(120.0, 0.0, ClockMicros(0), 1, PeerId(1))?;
    assert!((timeline.beat_at(ClockMicros(500_000)) - 1.0).abs() < 1e-6);
    assert!((timeline.beat_at(ClockMicros(2_000_000)) - 4.0).abs() < 1e-6);
    assert_eq!(timeline.time_at_beat(4.0), ClockMicros(2_000_000));

    let reanchored = timeline.reanchor_with_bpm(150.0, ClockMicros(2_000_000), PeerId(1))?;
    assert_eq!(reanchored.revision, 2);
    assert!((reanchored.beat_at(ClockMicros(2_000_000)) - 4.0).abs() < 1e-6);
    assert!((reanchored.beat_at(ClockMicros(2_400_000)) - 5.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_quantum_phase_alignment_across_odd_and_even_quanta() -> Result<(), LinkPeerSyncError> {
    let timeline = BeatTimeline::new(120.0, 0.0, ClockMicros(0), 1, PeerId(1))?;
    let test_time = ClockMicros(3_250_000);
    let beat_now = timeline.beat_at(test_time);
    assert!((beat_now - 6.5).abs() < 1e-6);

    let cases = [
        (3.0, 0.5, 9.0),
        (4.0, 2.5, 8.0),
        (5.0, 1.5, 10.0),
        (7.0, 6.5, 7.0),
        (8.0, 6.5, 8.0),
    ];

    for (quantum, want_phase, want_next_beat) in cases {
        let phase = timeline.phase_at(test_time, quantum)?;
        let next_beat = timeline.next_quantum_boundary_beat(test_time, quantum)?;
        let wait_us = timeline.time_until_next_quantum_us(test_time, quantum)?;
        assert!((phase - want_phase).abs() < 1e-6);
        assert!((next_beat - want_next_beat).abs() < 1e-6);
        assert!(wait_us >= 0);
    }
    Ok(())
}

#[test]
fn test_median_filter_rejects_rtt_outliers_and_computes_mad_jitter() -> Result<(), LinkPeerSyncError>
{
    let mut filter = ClockOffsetMedianFilter::new(5, 50_000)?;
    let samples = [
        (12_000, 1_000, true),
        (14_000, 1_100, true),
        (95_000, 99_000, false),
        (13_000, 1_050, true),
        (15_000, 1_200, true),
        (11_000, 950, true),
    ];
    for (idx, (rtt_us, offset_us, should_accept)) in samples.into_iter().enumerate() {
        let accepted = filter.push_sample(ClockProbeSample {
            rtt_us,
            clock_offset_us: offset_us,
            observed_at_us: ClockMicros((idx as i64) * 100_000),
        })?;
        assert_eq!(accepted, should_accept);
    }

    assert_eq!(filter.rejected_outliers(), 1);
    assert_eq!(filter.sample_count(), 5);
    let est = match filter.estimate() {
        Some(val) => val,
        None => return Err(LinkPeerSyncError::InvalidRttLimit { max_rtt_us: 0 }),
    };
    assert_eq!(est.median_rtt_us, 13_000);
    assert_eq!(est.median_offset_us, 1_050);
    assert_eq!(est.jitter_mad_us, 50);
    assert_eq!(est.rejected_outliers, 1);
    Ok(())
}

#[test]
fn test_peer_discovery_and_heartbeat_ttl_health_transitions() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    let ann = make_announcement(2, 100, 2, 120.0, 0.0, 0, 1, 8_000, 0)?;
    let _ = engine.ingest_peer_announcement(ann, ClockMicros(100_000))?;
    assert!(engine.active_peer_ids().contains(&PeerId(2)));
    assert_eq!(
        engine.peer_state(PeerId(2)).map(|p| p.health),
        Some(PeerHealthState::Healthy)
    );

    let evicted_mid = engine.evict_expired_peers(ClockMicros(2_100_000));
    assert!(evicted_mid.is_empty());
    assert_eq!(
        engine.peer_state(PeerId(2)).map(|p| p.health),
        Some(PeerHealthState::Suspect)
    );

    let evicted_late = engine.evict_expired_peers(ClockMicros(3_200_000));
    assert!(evicted_late.contains(&PeerId(2)));
    assert!(engine.peer_state(PeerId(2)).is_none());
    Ok(())
}

#[test]
fn test_session_merge_larger_peer_count_wins() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    let remote_ann = make_announcement(2, 200, 3, 128.0, 0.0, 0, 1, 6_000, 0)?;
    let report = engine.ingest_peer_announcement(remote_ann, ClockMicros(10_000))?;

    assert_eq!(report.decision, SessionMergeDecision::AdoptRemoteSession);
    assert_eq!(report.previous_session_id, SessionId(100));
    assert_eq!(report.active_session_id, SessionId(200));
    assert_eq!(engine.active_session_id(), SessionId(200));
    assert!((engine.target_timeline().tempo_bpm - 128.0).abs() < 1e-6);
    assert!(report.reason_zh.contains("采纳远端会话"));
    Ok(())
}

#[test]
fn test_session_merge_tiebreak_by_revision_and_session_id() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(10, 500, 120.0, 4.0)?;
    let higher_rev = make_announcement(20, 600, 1, 125.0, 0.0, 0, 5, 5_000, 0)?;
    let r1 = engine.ingest_peer_announcement(higher_rev, ClockMicros(10_000))?;
    assert_eq!(r1.decision, SessionMergeDecision::AdoptRemoteSession);
    assert_eq!(engine.active_session_id(), SessionId(600));

    let mut engine_tie = build_engine(10, 500, 120.0, 4.0)?;
    let smaller_id = make_announcement(20, 400, 1, 118.0, 0.0, 0, 1, 5_000, 0)?;
    let r2 = engine_tie.ingest_peer_announcement(smaller_id, ClockMicros(10_000))?;
    assert_eq!(r2.decision, SessionMergeDecision::AdoptRemoteSession);
    assert_eq!(engine_tie.active_session_id(), SessionId(400));

    let mut engine_keep = build_engine(10, 300, 120.0, 4.0)?;
    let larger_id = make_announcement(20, 400, 1, 118.0, 0.0, 0, 1, 5_000, 0)?;
    let r3 = engine_keep.ingest_peer_announcement(larger_id, ClockMicros(10_000))?;
    assert_eq!(r3.decision, SessionMergeDecision::KeepLocalSession);
    assert_eq!(engine_keep.active_session_id(), SessionId(300));
    Ok(())
}

#[test]
fn test_slew_limited_bpm_catchup_prevents_tempo_jumps() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    engine.set_local_tempo(140.0, ClockMicros(0))?;

    let step1 = engine.advance_clock(ClockMicros(250_000))?;
    assert!(step1.slew_clamped);
    assert!(!step1.hard_snapped);
    assert!((step1.applied_bpm - 123.0).abs() < 1e-6);

    let step2 = engine.advance_clock(ClockMicros(500_000))?;
    assert!(step2.slew_clamped);
    assert!((step2.applied_bpm - 126.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_phase_catchup_converges_within_deadband() -> Result<(), LinkPeerSyncError> {
    let mut cfg = LinkSyncConfig::default_for(PeerId(1), SessionId(100));
    cfg.initial_bpm = 120.0;
    cfg.quantum_beats = 4.0;
    cfg.max_bpm_slew_per_sec = 40.0;
    cfg.phase_correction_gain_bpm_per_beat = 30.0;
    cfg.max_phase_pull_bpm = 20.0;
    cfg.phase_deadband_beats = 0.005;
    let mut engine = LinkPeerSyncEngine::new(cfg, ClockMicros(0))?;

    let remote_ann = make_announcement(2, 100, 2, 120.0, 0.25, 0, 2, 4_000, 0)?;
    let _ = engine.ingest_peer_announcement(remote_ann, ClockMicros(0))?;

    let mut last_error = 1.0_f64;
    for step in 1..=160 {
        let now = ClockMicros(step * 50_000);
        if step % 20 == 0 {
            let keepalive = make_announcement(2, 100, 2, 120.0, 0.25, 0, 2, 4_000, 0)?;
            let _ = engine.ingest_peer_announcement(keepalive, now)?;
        }
        let res = engine.advance_clock(now)?;
        assert!(!res.hard_snapped);
        last_error = res.phase_error_after_beats;
    }

    assert!(last_error.abs() < 0.03);
    Ok(())
}

#[test]
fn test_quantum_boundary_snap_and_immediate_phase_lock_policies() -> Result<(), LinkPeerSyncError> {
    let mut cfg = LinkSyncConfig::default_for(PeerId(1), SessionId(100));
    cfg.phase_policy = PhaseAlignmentPolicy::ImmediatePhaseLock;
    cfg.hard_snap_threshold_beats = 0.5;
    let mut engine = LinkPeerSyncEngine::new(cfg, ClockMicros(0))?;

    let remote_ann = make_announcement(2, 100, 2, 120.0, 1.5, 0, 2, 5_000, 0)?;
    let _ = engine.ingest_peer_announcement(remote_ann, ClockMicros(0))?;
    let res = engine.advance_clock(ClockMicros(100_000))?;
    assert!(res.hard_snapped);
    assert!(res.phase_error_after_beats.abs() < 1e-6);

    let mut boundary_cfg = LinkSyncConfig::default_for(PeerId(1), SessionId(100));
    boundary_cfg.phase_policy = PhaseAlignmentPolicy::QuantumBoundarySnap;
    boundary_cfg.hard_snap_threshold_beats = 0.5;
    let mut boundary_engine = LinkPeerSyncEngine::new(boundary_cfg, ClockMicros(0))?;
    let remote_ann2 = make_announcement(2, 100, 2, 120.0, 1.5, 0, 2, 5_000, 0)?;
    let _ = boundary_engine.ingest_peer_announcement(remote_ann2, ClockMicros(0))?;

    let mid_res = boundary_engine.advance_clock(ClockMicros(500_000))?;
    assert!(!mid_res.hard_snapped);
    Ok(())
}

#[test]
fn test_start_stop_sync_armed_at_quantum_and_remote_conflict() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    let _ = engine.advance_clock(ClockMicros(750_000))?;
    let launch_beat = engine.trigger_local_start(ClockMicros(750_000))?;
    assert!((launch_beat - 4.0).abs() < 1e-6);
    assert_eq!(engine.transport().state, StartStopState::ArmedAtQuantum);

    let _ = engine.advance_clock(ClockMicros(2_000_000))?;
    assert_eq!(engine.transport().state, StartStopState::Playing);

    let mut remote_stop = make_announcement(2, 100, 2, 120.0, 0.0, 0, 1, 5_000, 0)?;
    remote_stop.start_stop_state = StartStopState::Stopped;
    remote_stop.start_stop_revision = 5;
    let _ = engine.ingest_peer_announcement(remote_stop, ClockMicros(2_100_000))?;
    assert_eq!(engine.transport().state, StartStopState::Stopped);

    engine.trigger_local_stop(ClockMicros(2_200_000))?;
    assert_eq!(engine.transport().state, StartStopState::Stopped);
    Ok(())
}

#[test]
fn test_island_self_hold_on_total_peer_loss_and_smooth_rejoin() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    let ann = make_announcement(2, 100, 2, 124.0, 0.0, 0, 2, 5_000, 0)?;
    let _ = engine.ingest_peer_announcement(ann, ClockMicros(100_000))?;
    assert_eq!(
        engine.connectivity_mode(),
        SessionConnectivityMode::SynchronizedMesh
    );

    let _ = engine.advance_clock(ClockMicros(500_000))?;
    let beat_before_drop = engine.local_timeline().beat_at(ClockMicros(3_500_000));
    let drop_res = engine.advance_clock(ClockMicros(3_500_000))?;
    assert_eq!(
        drop_res.connectivity_mode,
        SessionConnectivityMode::IslandSelfHold
    );
    assert!(
        (engine.local_timeline().beat_at(ClockMicros(3_500_000)) - beat_before_drop).abs() < 1e-6
    );

    let snap_island = engine.snapshot(ClockMicros(4_000_000))?;
    assert_eq!(snap_island.active_peer_count, 0);
    assert_eq!(snap_island.island_hold_elapsed_us, 500_000);

    let rejoin_ann = make_announcement(2, 100, 2, 126.0, 0.0, 0, 3, 6_000, 0)?;
    let _ = engine.ingest_peer_announcement(rejoin_ann, ClockMicros(4_100_000))?;
    assert_eq!(
        engine.connectivity_mode(),
        SessionConnectivityMode::RejoiningSmooth
    );

    let rejoin_step = engine.advance_clock(ClockMicros(6_500_000))?;
    assert_eq!(
        rejoin_step.connectivity_mode,
        SessionConnectivityMode::SynchronizedMesh
    );
    Ok(())
}

#[test]
fn test_non_monotonic_clock_self_peer_and_capacity_errors() -> Result<(), LinkPeerSyncError> {
    let mut cfg = LinkSyncConfig::default_for(PeerId(1), SessionId(100));
    cfg.max_peers = 1;
    let mut engine = LinkPeerSyncEngine::new(cfg, ClockMicros(1_000))?;

    let back_err = engine.advance_clock(ClockMicros(500));
    assert!(matches!(
        back_err,
        Err(LinkPeerSyncError::NonMonotonicTimestamp { .. })
    ));

    let self_ann = make_announcement(1, 100, 2, 120.0, 0.0, 0, 1, 4_000, 0)?;
    let self_err = engine.ingest_peer_announcement(self_ann, ClockMicros(1_000));
    assert!(matches!(
        self_err,
        Err(LinkPeerSyncError::SelfPeerForbidden { .. })
    ));

    let p2 = make_announcement(2, 100, 2, 120.0, 0.0, 0, 1, 4_000, 0)?;
    let _ = engine.ingest_peer_announcement(p2, ClockMicros(1_100))?;
    let p3 = make_announcement(3, 100, 2, 120.0, 0.0, 0, 1, 4_000, 0)?;
    let cap_err = engine.ingest_peer_announcement(p3, ClockMicros(1_200));
    assert!(matches!(
        cap_err,
        Err(LinkPeerSyncError::PeerCapacityExceeded { limit: 1 })
    ));
    Ok(())
}

#[test]
fn test_snapshot_and_chinese_diagnostics_audit_trail() -> Result<(), LinkPeerSyncError> {
    let mut engine = build_engine(1, 100, 120.0, 4.0)?;
    engine.set_quantum(7.0, ClockMicros(10_000))?;
    let ann = make_announcement(2, 100, 2, 120.0, 0.0, 0, 1, 9_500, 200)?;
    let _ = engine.ingest_peer_announcement(ann, ClockMicros(20_000))?;

    let snap = engine.snapshot(ClockMicros(50_000))?;
    assert_eq!(snap.local_peer_id, PeerId(1));
    assert_eq!(snap.active_session_id, SessionId(100));
    assert_eq!(snap.active_peer_count, 1);
    assert_eq!(snap.quantum_beats, 7.0);
    assert_eq!(snap.cluster_median_rtt_us, Some(9_500));
    assert!(snap.diagnostic_count >= 3);

    for event in engine.diagnostics() {
        assert!(!event.message_zh.is_empty());
        assert!(
            event
                .message_zh
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(matches!(
            event.severity,
            DiagnosticSeverity::Info | DiagnosticSeverity::Warning | DiagnosticSeverity::Critical
        ));
    }
    Ok(())
}
