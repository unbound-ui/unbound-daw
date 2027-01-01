use super::{
    ClockSample, ConflictResolution, LamportVersion, LinkSessionNode, LinkSyncConfig,
    LinkSyncError, PeerAnnouncement, PeerId, RttClockFilter, SessionId, SyncEvent, TimelineState,
    beat_for_time, clamp_bpm, clamp_phase_delta, clamp_quantum, compute_snapshot_checksum,
    next_quantum_boundary, phase_for_beat, resolve_version_conflict, time_for_beat,
};

fn make_node(peer: &str, session: &str, start_us: i64) -> Result<LinkSessionNode, LinkSyncError> {
    let peer_id = PeerId::new(peer)?;
    let session_id = SessionId::new(session)?;
    let config = LinkSyncConfig::default_config();
    LinkSessionNode::new(
        peer_id,
        session_id,
        format!("节点-{peer}"),
        start_us,
        config,
    )
}

#[test]
fn peer_id_and_session_id_reject_empty() -> Result<(), String> {
    let peer_err = PeerId::new("   ");
    if peer_err.is_ok() {
        return Err("空白节点标识应当被拒绝".to_string());
    }
    let session_err = SessionId::new("");
    if session_err.is_ok() {
        return Err("空白会话标识应当被拒绝".to_string());
    }
    let p = PeerId::new("node-a").map_err(|e| e.to_string())?;
    let s = SessionId::new("studio-1").map_err(|e| e.to_string())?;
    assert_eq!(p.as_str(), "node-a");
    assert_eq!(s.as_str(), "studio-1");
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_bounds() -> Result<(), String> {
    let mut cfg = LinkSyncConfig::default_config();
    assert!(cfg.validate().is_ok());

    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    assert!(cfg.validate().is_err());

    cfg = LinkSyncConfig::default_config();
    cfg.peer_ttl_us = 0;
    assert!(cfg.validate().is_err());

    cfg = LinkSyncConfig::default_config();
    cfg.rtt_window_size = 0;
    assert!(cfg.validate().is_err());

    cfg = LinkSyncConfig::default_config();
    cfg.max_rtt_us = -10;
    assert!(cfg.validate().is_err());

    cfg = LinkSyncConfig::default_config();
    cfg.max_phase_jump_beats = 0.0;
    assert!(cfg.validate().is_err());
    Ok(())
}

#[test]
fn beat_time_mapping_and_quantum_phase() -> Result<(), String> {
    let origin = PeerId::new("alpha").map_err(|e| e.to_string())?;
    let mut tl = TimelineState::initial(origin, 1_000_000);
    tl.bpm = 120.0;
    tl.quantum = 4.0;

    let beat_1s = beat_for_time(&tl, 2_000_000).map_err(|e| e.to_string())?;
    assert!((beat_1s - 2.0).abs() < 1e-6);

    let time_4b = time_for_beat(&tl, 4.0).map_err(|e| e.to_string())?;
    assert_eq!(time_4b, 3_000_000);

    let phase = phase_for_beat(5.5, 4.0).map_err(|e| e.to_string())?;
    assert!((phase - 1.5).abs() < 1e-6);

    let boundary = next_quantum_boundary(5.5, 4.0).map_err(|e| e.to_string())?;
    assert!((boundary - 8.0).abs() < 1e-6);

    let exact_boundary = next_quantum_boundary(8.0, 4.0).map_err(|e| e.to_string())?;
    assert!((exact_boundary - 8.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn bpm_quantum_and_phase_clamping() -> Result<(), String> {
    let (bpm_hi, clamped_hi) = clamp_bpm(2500.0, 20.0, 999.0).map_err(|e| e.to_string())?;
    assert!((bpm_hi - 999.0).abs() < 1e-6);
    assert!(clamped_hi);

    let (bpm_lo, clamped_lo) = clamp_bpm(5.0, 20.0, 999.0).map_err(|e| e.to_string())?;
    assert!((bpm_lo - 20.0).abs() < 1e-6);
    assert!(clamped_lo);

    let (q, q_clamped) = clamp_quantum(128.0, 1.0, 64.0).map_err(|e| e.to_string())?;
    assert!((q - 64.0).abs() < 1e-6);
    assert!(q_clamped);

    let (delta, d_clamped) = clamp_phase_delta(3.5, 2.0).map_err(|e| e.to_string())?;
    assert!((delta - 2.0).abs() < 1e-6);
    assert!(d_clamped);

    assert!(clamp_bpm(f64::NAN, 20.0, 999.0).is_err());
    assert!(clamp_quantum(0.0, 1.0, 64.0).is_err());
    Ok(())
}

#[test]
fn lamport_conflict_resolution_is_deterministic() -> Result<(), String> {
    let a = PeerId::new("alpha").map_err(|e| e.to_string())?;
    let b = PeerId::new("beta").map_err(|e| e.to_string())?;

    let v1 = LamportVersion::new(3, a.clone());
    let v2 = LamportVersion::new(4, a.clone());
    assert_eq!(
        resolve_version_conflict(&v1, &v2),
        ConflictResolution::AdoptedRemote
    );
    assert_eq!(
        resolve_version_conflict(&v2, &v1),
        ConflictResolution::KeptLocal
    );

    let v_tie_low = LamportVersion::new(5, a.clone());
    let v_tie_high = LamportVersion::new(5, b.clone());
    assert_eq!(
        resolve_version_conflict(&v_tie_low, &v_tie_high),
        ConflictResolution::AdoptedRemote
    );
    assert_eq!(
        resolve_version_conflict(&v_tie_high, &v_tie_low),
        ConflictResolution::KeptLocal
    );

    let merged = v1.merge_next(&v_tie_high, a);
    assert_eq!(merged.lamport, 6);
    Ok(())
}

#[test]
fn peer_discovery_timeline_consensus_and_leave() -> Result<(), String> {
    let mut node_a = make_node("alpha", "main-room", 1_000_000).map_err(|e| e.to_string())?;
    let node_b_id = PeerId::new("beta").map_err(|e| e.to_string())?;
    let session = SessionId::new("main-room").map_err(|e| e.to_string())?;

    let mut tl_b = TimelineState::initial(node_b_id.clone(), 1_000_000);
    tl_b.bpm = 132.0;
    tl_b.timeline_version = LamportVersion::new(5, node_b_id.clone());
    tl_b.start_stop_version = LamportVersion::new(5, node_b_id.clone());
    tl_b.is_playing = true;

    let ann = PeerAnnouncement {
        peer_id: node_b_id.clone(),
        session_id: session,
        display_name: "节点-beta".to_string(),
        announced_at_us: 1_100_000,
        timeline: tl_b,
    };
    let res = node_a
        .receive_announcement(ann, 1_100_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(res, ConflictResolution::AdoptedRemote);
    assert_eq!(node_a.peer_count(), 2);
    assert!((node_a.timeline().bpm - 132.0).abs() < 1e-6);
    assert!(node_a.timeline().is_playing);

    let active = node_a.active_peer_ids();
    assert!(active.contains(&node_b_id));

    node_a
        .peer_leave(&node_b_id, 1_500_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(node_a.peer_count(), 1);
    let local_id = node_a.local_peer_id().clone();
    assert!(node_a.peer_leave(&local_id, 1_600_000).is_err());
    Ok(())
}

#[test]
fn ghost_peer_ttl_pruning_removes_stale_peers() -> Result<(), String> {
    let mut node_a = make_node("alpha", "jam", 0).map_err(|e| e.to_string())?;
    let ghost_id = PeerId::new("ghost").map_err(|e| e.to_string())?;
    let fresh_id = PeerId::new("fresh").map_err(|e| e.to_string())?;
    let session = SessionId::new("jam").map_err(|e| e.to_string())?;

    let ann_ghost = PeerAnnouncement {
        peer_id: ghost_id.clone(),
        session_id: session.clone(),
        display_name: "失联节点".to_string(),
        announced_at_us: 1_000_000,
        timeline: TimelineState::initial(ghost_id.clone(), 1_000_000),
    };
    node_a
        .receive_announcement(ann_ghost, 1_000_000)
        .map_err(|e| e.to_string())?;

    let ann_fresh = PeerAnnouncement {
        peer_id: fresh_id.clone(),
        session_id: session,
        display_name: "在线节点".to_string(),
        announced_at_us: 4_000_000,
        timeline: TimelineState::initial(fresh_id.clone(), 4_000_000),
    };
    node_a
        .receive_announcement(ann_fresh, 4_000_000)
        .map_err(|e| e.to_string())?;

    let pruned = node_a
        .prune_ghost_peers(7_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(pruned, vec![ghost_id]);
    assert_eq!(node_a.peer_count(), 2);
    assert!(node_a.active_peer_ids().contains(&fresh_id));
    Ok(())
}

#[test]
fn session_mismatch_and_clock_regression_are_rejected() -> Result<(), String> {
    let mut node_a = make_node("alpha", "room-a", 10_000).map_err(|e| e.to_string())?;
    let other_peer = PeerId::new("beta").map_err(|e| e.to_string())?;
    let wrong_session = SessionId::new("room-b").map_err(|e| e.to_string())?;

    let bad_ann = PeerAnnouncement {
        peer_id: other_peer.clone(),
        session_id: wrong_session,
        display_name: "错误会话".to_string(),
        announced_at_us: 12_000,
        timeline: TimelineState::initial(other_peer, 12_000),
    };
    assert!(matches!(
        node_a.receive_announcement(bad_ann, 12_000),
        Err(LinkSyncError::SessionMismatch { .. })
    ));

    let reg_err = node_a.set_tempo(128.0, 5_000);
    assert!(matches!(
        reg_err,
        Err(LinkSyncError::ClockRegression {
            previous_us: 10_000,
            current_us: 5_000
        })
    ));
    let events = node_a.drain_events();
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, SyncEvent::ClockRegressionBlocked { .. }))
    );
    Ok(())
}

#[test]
fn tempo_change_preserves_continuous_beat_and_clamps() -> Result<(), String> {
    let mut node = make_node("alpha", "live", 0).map_err(|e| e.to_string())?;
    let beat_before = node.beat_at_time(2_000_000).map_err(|e| e.to_string())?;
    assert!((beat_before - 4.0).abs() < 1e-6);

    let applied = node
        .set_tempo(5000.0, 2_000_000)
        .map_err(|e| e.to_string())?;
    assert!((applied - 999.0).abs() < 1e-6);

    let beat_after = node.beat_at_time(2_000_000).map_err(|e| e.to_string())?;
    assert!((beat_after - beat_before).abs() < 1e-6);

    let q = node
        .set_quantum(8.0, 2_100_000)
        .map_err(|e| e.to_string())?;
    assert!((q - 8.0).abs() < 1e-6);

    let aligned = node
        .request_beat_at_time(7.0, 2_200_000, 8.0)
        .map_err(|e| e.to_string())?;
    assert!(aligned.is_finite());

    let start_beat = node
        .set_is_playing(true, 2_300_000)
        .map_err(|e| e.to_string())?;
    let start_phase = phase_for_beat(start_beat, 8.0).map_err(|e| e.to_string())?;
    assert!(start_phase < 1e-6);
    assert!(node.timeline().is_playing);

    let _stop_beat = node
        .set_is_playing(false, 2_400_000)
        .map_err(|e| e.to_string())?;
    assert!(!node.timeline().is_playing);
    Ok(())
}

#[test]
fn rtt_clock_filter_median_and_rejection() -> Result<(), String> {
    let mut filter = RttClockFilter::new(5, 100_000).map_err(|e| e.to_string())?;
    let samples = [
        ClockSample {
            local_send_us: 1_000,
            remote_recv_us: 1_510,
            remote_send_us: 1_520,
            local_recv_us: 1_040,
        },
        ClockSample {
            local_send_us: 2_000,
            remote_recv_us: 2_515,
            remote_send_us: 2_525,
            local_recv_us: 2_050,
        },
        ClockSample {
            local_send_us: 3_000,
            remote_recv_us: 3_900,
            remote_send_us: 3_910,
            local_recv_us: 3_060,
        },
    ];
    for s in samples {
        filter.push_sample(s).map_err(|e| e.to_string())?;
    }
    let bad_order = ClockSample {
        local_send_us: 5_000,
        remote_recv_us: 5_100,
        remote_send_us: 5_110,
        local_recv_us: 4_900,
    };
    assert!(filter.push_sample(bad_order).is_err());

    let stats = filter.stats();
    assert_eq!(stats.sample_count, 3);
    assert_eq!(stats.accepted_count, 3);
    assert_eq!(stats.rejected_count, 1);
    assert!(stats.median_offset_us > 490 && stats.median_offset_us < 510);
    assert!(stats.median_rtt_us > 0);

    filter.reset();
    assert_eq!(filter.stats().sample_count, 0);
    Ok(())
}

#[test]
fn snapshot_checksum_and_diagnostic_report() -> Result<(), String> {
    let mut node = make_node("alpha", "diag-room", 0).map_err(|e| e.to_string())?;
    let peer_b = PeerId::new("beta").map_err(|e| e.to_string())?;
    let session = SessionId::new("diag-room").map_err(|e| e.to_string())?;

    let ann = PeerAnnouncement {
        peer_id: peer_b.clone(),
        session_id: session,
        display_name: "节点-beta".to_string(),
        announced_at_us: 100_000,
        timeline: TimelineState::initial(peer_b, 100_000),
    };
    let _res = node
        .receive_announcement(ann, 100_000)
        .map_err(|e| e.to_string())?;
    let _sample = node
        .record_clock_sample(ClockSample {
            local_send_us: 200_000,
            remote_recv_us: 201_000,
            remote_send_us: 201_020,
            local_recv_us: 200_060,
        })
        .map_err(|e| e.to_string())?;
    let mapped = node.local_to_session_time_us(500_000);
    assert!(mapped > 500_000);

    let snap1 = node.snapshot(300_000).map_err(|e| e.to_string())?;
    let snap2 = node.snapshot(300_000).map_err(|e| e.to_string())?;
    assert_eq!(snap1.checksum, snap2.checksum);
    assert_eq!(snap1.checksum, compute_snapshot_checksum(&snap1));

    let report = node.diagnostic_report(300_000).map_err(|e| e.to_string())?;
    assert!(report.is_synced);
    assert_eq!(report.active_peers, 2);
    assert!(report.summary.contains("diag-room"));
    Ok(())
}

#[test]
fn start_stop_sync_preemption_and_ignore() -> Result<(), String> {
    let mut node = make_node("alpha", "ss-room", 0).map_err(|e| e.to_string())?;
    let peer_b = PeerId::new("beta").map_err(|e| e.to_string())?;
    let session = SessionId::new("ss-room").map_err(|e| e.to_string())?;

    let mut tl_remote = TimelineState::initial(peer_b.clone(), 0);
    tl_remote.timeline_version = LamportVersion::new(0, peer_b.clone());
    tl_remote.is_playing = true;
    tl_remote.start_stop_version = LamportVersion::new(4, peer_b.clone());

    let res_adopt = node
        .receive_announcement(
            PeerAnnouncement {
                peer_id: peer_b.clone(),
                session_id: session.clone(),
                display_name: "节点-beta".to_string(),
                announced_at_us: 50_000,
                timeline: tl_remote,
            },
            50_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(res_adopt, ConflictResolution::StartStopAdopted);
    assert!(node.timeline().is_playing);

    let mut tl_stale = TimelineState::initial(peer_b.clone(), 0);
    tl_stale.timeline_version = LamportVersion::new(0, peer_b.clone());
    tl_stale.is_playing = false;
    tl_stale.start_stop_version = LamportVersion::new(2, peer_b.clone());

    let res_ignore = node
        .receive_announcement(
            PeerAnnouncement {
                peer_id: peer_b,
                session_id: session,
                display_name: "节点-beta".to_string(),
                announced_at_us: 60_000,
                timeline: tl_stale,
            },
            60_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(res_ignore, ConflictResolution::StartStopIgnored);
    assert!(node.timeline().is_playing);
    Ok(())
}

#[test]
fn node_time_at_beat_and_next_quantum_match_helpers() -> Result<(), String> {
    let node = make_node("alpha", "helper-room", 0).map_err(|e| e.to_string())?;
    let t = node.time_at_beat(4.0).map_err(|e| e.to_string())?;
    assert_eq!(t, 2_000_000);
    let p = node
        .phase_at_time(1_500_000, 4.0)
        .map_err(|e| e.to_string())?;
    assert!((p - 3.0).abs() < 1e-6);
    let next_q = node
        .next_quantum_beat(3.2, 4.0)
        .map_err(|e| e.to_string())?;
    assert!((next_q - 4.0).abs() < 1e-6);
    assert!(node.config().start_stop_sync_enabled);
    Ok(())
}
