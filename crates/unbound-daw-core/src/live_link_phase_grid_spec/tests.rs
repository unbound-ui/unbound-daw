use super::*;

fn make_peer(
    id: &str,
    tempo_bpm: f64,
    beat_origin: f64,
    time_origin_micros: u64,
    last_heartbeat_micros: u64,
) -> Result<LinkPeerState, PhaseLinkError> {
    Ok(LinkPeerState {
        peer_id: id.to_string(),
        display_name: format!("节点-{id}"),
        timeline: TimelineState::new(tempo_bpm, beat_origin, time_origin_micros)?,
        play_state: LinkPlayState::Playing,
        start_stop_time_micros: last_heartbeat_micros,
        clock_offset_micros: 0,
        round_trip_micros: 2000,
        last_heartbeat_micros,
        quantum: 4,
        is_local: false,
    })
}

#[test]
fn timeline_beat_and_time_round_trip() -> Result<(), PhaseLinkError> {
    let timeline = TimelineState::new(120.0, 2.0, 1_000_000)?;
    let beat = timeline.beat_at_time(2_500_000, 4)?;
    assert!((beat - 5.0).abs() < 1e-9);
    let phase = timeline.phase_at_time(2_500_000, 4)?;
    assert!((phase - 1.0).abs() < 1e-9);
    let computed_time = timeline.time_at_beat(5.0, 4)?;
    assert_eq!(computed_time, 2_500_000);
    Ok(())
}

#[test]
fn request_tempo_preserves_continuity() -> Result<(), PhaseLinkError> {
    let mut timeline = TimelineState::new(120.0, 0.0, 0)?;
    let beat_before = timeline.beat_at_time(1_000_000, 4)?;
    assert!((beat_before - 2.0).abs() < 1e-9);
    timeline.request_tempo(60.0, 1_000_000)?;
    let beat_at_change = timeline.beat_at_time(1_000_000, 4)?;
    assert!((beat_at_change - beat_before).abs() < 1e-9);
    let beat_later = timeline.beat_at_time(2_000_000, 4)?;
    assert!((beat_later - 3.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn shortest_phase_delta_wraps_symmetrically() -> Result<(), PhaseLinkError> {
    let forward = shortest_phase_delta(3.8, 0.2, 4)?;
    assert!((forward - 0.4).abs() < 1e-9);
    let backward = shortest_phase_delta(0.2, 3.8, 4)?;
    assert!((backward + 0.4).abs() < 1e-9);
    Ok(())
}

#[test]
fn clock_offset_estimation_handles_rtt() -> Result<(), PhaseLinkError> {
    let (offset, rtt) = estimate_clock_offset_micros(1000, 1520, 1540, 1060)?;
    assert_eq!(offset, 500);
    assert_eq!(rtt, 40);
    Ok(())
}

#[test]
fn peer_drift_and_smooth_slew_alignment() -> Result<(), PhaseLinkError> {
    let mut config = LinkConfig::default();
    config.alignment_policy = PhaseAlignmentPolicy::SmoothSlew;
    let mut session = LinkSession::new("stage-main".to_string(), config)?;
    let peer = make_peer("deck-a", 120.0, 0.4, 0, 1_000_000)?;
    session.upsert_peer(peer)?;

    let report = session.evaluate_peer_drift("deck-a", 1_000_000)?;
    assert!(!report.in_phase_lock);
    assert!(report.requires_slew);
    assert!((report.phase_error_beats - 0.4).abs() < 1e-9);
    assert!((report.recommended_slew_beats - 0.1).abs() < 1e-9);

    let applied = session.apply_phase_alignment("deck-a", 1_000_000)?;
    assert!((applied - 0.1).abs() < 1e-9);
    let beat_after = session.beat_at_time(1_000_000)?;
    assert!((beat_after - 2.1).abs() < 1e-9);
    Ok(())
}

#[test]
fn consensus_tempo_and_start_stop_sync() -> Result<(), PhaseLinkError> {
    let mut session = LinkSession::new("club-set".to_string(), LinkConfig::default())?;
    session.upsert_peer(make_peer("peer-1", 126.0, 0.0, 0, 2_000_000)?)?;
    session.upsert_peer(make_peer("peer-2", 132.0, 0.0, 0, 2_000_000)?)?;
    let consensus = session.reconcile_consensus_tempo(2_000_000)?;
    assert!((consensus - 126.0).abs() < 1e-9);
    let adopted = session.adopt_remote_start_stop("peer-1")?;
    assert!(adopted);
    assert_eq!(session.play_state, LinkPlayState::Playing);
    assert_eq!(session.start_stop_time_micros, 2_000_000);
    Ok(())
}

#[test]
fn prune_stale_peers_removes_only_expired() -> Result<(), PhaseLinkError> {
    let mut config = LinkConfig::default();
    config.stale_peer_timeout_micros = 3_000_000;
    let mut session = LinkSession::new("prune-test".to_string(), config)?;
    session.upsert_peer(make_peer("fresh", 120.0, 0.0, 0, 8_000_000)?)?;
    session.upsert_peer(make_peer("stale", 120.0, 0.0, 0, 2_000_000)?)?;
    let pruned = session.prune_stale_peers(10_000_000);
    assert_eq!(pruned, vec!["stale".to_string()]);
    assert_eq!(session.peer_count(), 1);
    assert!(session.get_peer("fresh").is_some());
    Ok(())
}

#[test]
fn snapshot_encode_decode_round_trip() -> Result<(), PhaseLinkError> {
    let mut session = LinkSession::new("snap-01".to_string(), LinkConfig::default())?;
    session.set_tempo(128.5, 500_000)?;
    session.set_quantum(8)?;
    session.set_play_state(LinkPlayState::CountIn, 600_000)?;
    session.set_sync_mode(LinkSyncMode::Follower);
    session.upsert_peer(make_peer("master", 128.5, 0.0, 0, 600_000)?)?;

    let snapshot = session.snapshot();
    let encoded = snapshot.encode()?;
    let decoded = BeatGridSnapshot::decode(&encoded)?;
    assert_eq!(decoded, snapshot);

    let mut restored = LinkSession::new("other".to_string(), LinkConfig::default())?;
    restored.restore_snapshot(&decoded)?;
    assert_eq!(restored.session_id, "snap-01");
    assert_eq!(restored.quantum, 8);
    assert_eq!(restored.play_state, LinkPlayState::CountIn);
    assert_eq!(restored.sync_mode, LinkSyncMode::Follower);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_validate_bounds() {
    let err = TimelineState::new(10.0, 0.0, 0);
    assert!(matches!(err, Err(PhaseLinkError::InvalidTempoBpm { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("速度值非法"));
    }

    let q_err = wrap_phase(1.0, 0);
    assert!(matches!(q_err, Err(PhaseLinkError::InvalidQuantum { .. })));
    if let Err(e) = q_err {
        assert!(e.to_string().contains("节拍量化周期非法"));
    }

    let bad_snap = BeatGridSnapshot::decode("schema_version=99\nsession_id=x");
    assert!(matches!(
        bad_snap,
        Err(PhaseLinkError::UnsupportedSchemaVersion { version: 99 })
    ));
}
