use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn timeline_beat_and_time_round_trip() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let timeline = LinkTimeline::new(120.0, 0.0, 1_000_000, 4.0, &config)?;
    let beat_at_2s = timeline.beat_at_time(2_000_000)?;
    assert_close(beat_at_2s, 2.0, 1e-9);
    let time_at_8 = timeline.time_at_beat(8.0)?;
    assert_eq!(time_at_8, 5_000_000);
    let phase = timeline.phase_at_time(2_500_000, 4.0)?;
    assert_close(phase, 3.0, 1e-9);
    let norm = timeline.normalized_phase(2_500_000)?;
    assert_close(norm, 0.75, 1e-9);
    Ok(())
}

#[test]
fn tempo_change_preserves_beat_continuity() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut timeline = LinkTimeline::new(120.0, 0.0, 0, 4.0, &config)?;
    let before = timeline.beat_at_time(1_500_000)?;
    assert_close(before, 3.0, 1e-9);
    timeline.set_tempo(60.0, 1_500_000, &config)?;
    let at_switch = timeline.beat_at_time(1_500_000)?;
    assert_close(at_switch, 3.0, 1e-9);
    let after = timeline.beat_at_time(2_500_000)?;
    assert_close(after, 4.0, 1e-9);
    assert_eq!(timeline.epoch, 2);
    Ok(())
}

#[test]
fn request_beat_at_time_aligns_to_shortest_quantum_delta() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut timeline = LinkTimeline::new(120.0, 3.8, 0, 4.0, &config)?;
    let shift = timeline.request_beat_at_time(0.0, 0, 4.0, &config)?;
    assert_close(shift, 0.2, 1e-9);
    let aligned_phase = timeline.phase_at_time(0, 4.0)?;
    assert_close(aligned_phase, 0.0, 1e-9);
    Ok(())
}

#[test]
fn session_peer_lifecycle_and_expiration() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut engine = LinkSessionEngine::new("stage-a", 128.0, 4.0, 1_000_000, config)?;
    engine.register_peer("daw-main", "stage-a", 1_000_000, 1_500, true)?;
    engine.register_peer("synth-pad", "stage-a", 1_100_000, -500, false)?;
    assert_eq!(engine.peer_count(), 2);
    assert_eq!(engine.primary_peer()?.peer_id, "daw-main");
    engine.record_heartbeat("daw-main", 4_500_000, 200, 12.5)?;
    let expired = engine.prune_expired_peers(6_500_000)?;
    assert_eq!(expired, vec!["synth-pad".to_owned()]);
    assert_eq!(engine.peer_count(), 1);
    let active = engine.active_peer_ids();
    assert!(active.contains("daw-main"));
    assert!(!active.contains("synth-pad"));
    Ok(())
}

#[test]
fn start_stop_quantized_schedule_commit_and_cancel() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut engine = LinkSessionEngine::new("live-room", 120.0, 4.0, 0, config)?;
    engine.register_peer("deck-1", "live-room", 0, 0, true)?;
    let cmd = engine.schedule_start_stop("deck-1", true, 500_000, true)?;
    assert_eq!(engine.transport_state(), LinkTransportState::ArmedStart);
    assert_eq!(cmd.quantum_aligned_beat, Some(4.0));
    assert_eq!(cmd.trigger_time_us, 2_000_000);
    let early = engine.commit_due_start_stop(1_500_000)?;
    assert_eq!(early, None);
    let committed = engine.commit_due_start_stop(2_000_000)?;
    assert_eq!(committed, Some(LinkTransportState::Playing));
    assert!(engine.is_playing());
    let stop_cmd = engine.schedule_start_stop("deck-1", false, 2_250_000, true)?;
    assert_eq!(stop_cmd.trigger_time_us, 4_000_000);
    assert!(engine.cancel_pending_start_stop(2_500_000)?);
    assert_eq!(engine.transport_state(), LinkTransportState::Playing);
    assert!(engine.is_playing());
    Ok(())
}

#[test]
fn remote_timeline_conflict_resolution_and_mute() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut engine = LinkSessionEngine::new("club", 120.0, 4.0, 0, config.clone())?;
    engine.register_peer("peer-a", "club", 0, 0, false)?;
    engine.register_peer("peer-b", "club", 0, 0, true)?;
    let stale = LinkTimeline {
        tempo_bpm: 130.0,
        beat_origin: 0.0,
        time_origin_us: 0,
        quantum_beats: 4.0,
        epoch: 1,
        revision: 1,
    };
    let stale_err = engine.apply_remote_timeline("peer-a", &stale, 100_000);
    assert_eq!(stale_err, Err(LinkSyncError::StaleTimelineEpoch));
    let newer = LinkTimeline {
        tempo_bpm: 132.0,
        beat_origin: 1.0,
        time_origin_us: 200_000,
        quantum_beats: 4.0,
        epoch: 3,
        revision: 1,
    };
    let adopted = engine.apply_remote_timeline("peer-b", &newer, 200_000)?;
    assert!(adopted);
    assert_close(engine.timeline().tempo_bpm, 132.0, 1e-9);
    engine.set_peer_muted("peer-a", true)?;
    let muted_res = engine.apply_remote_timeline(
        "peer-a",
        &LinkTimeline {
            epoch: 9,
            revision: 9,
            ..newer
        },
        300_000,
    )?;
    assert!(!muted_res);
    Ok(())
}

#[test]
fn phase_alignment_report_and_latency_compensation() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut engine = LinkSessionEngine::new("studio", 120.0, 4.0, 0, config.clone())?;
    engine.register_peer("remote-1", "studio", 0, 2_000, false)?;
    let remote = LinkTimeline::new(120.0, 0.25, 0, 4.0, &config)?;
    let report = engine.evaluate_phase_alignment(1_000_000, &remote, 0, 0, 4.0)?;
    assert!(!report.is_locked);
    assert_close(report.phase_error_beats, -0.25, 1e-9);
    assert_close(report.recommended_shift_beats, 0.25, 1e-9);
    let comp = engine.compute_compensated_time_us(100_000, "remote-1")?;
    assert_eq!(comp, 98_000);
    let shift = engine.align_phase_to_quantum(report.remote_beat, 1_000_000, 4.0)?;
    assert_close(shift, 0.25, 1e-9);
    let locked_report = engine.evaluate_phase_alignment(1_000_000, &remote, 0, 0, 4.0)?;
    assert!(locked_report.is_locked);
    Ok(())
}

#[test]
fn snapshot_round_trip_and_corruption_detection() -> Result<(), LinkSyncError> {
    let config = LinkProtocolConfig::standard();
    let mut engine = LinkSessionEngine::new("tour", 124.0, 4.0, 10_000, config)?;
    engine.register_peer("main-rig", "tour", 10_000, 500, true)?;
    let snap = engine.snapshot();
    let restored = LinkSessionEngine::restore_from_snapshot(&snap)?;
    assert_eq!(restored.session_id(), "tour");
    assert_eq!(restored.peer_count(), 1);
    assert_close(restored.timeline().tempo_bpm, 124.0, 1e-9);
    let mut tampered = snap;
    tampered.timeline.tempo_bpm = 140.0;
    let err = LinkSessionEngine::restore_from_snapshot(&tampered);
    assert!(matches!(err, Err(LinkSyncError::SnapshotCorrupted)));
    Ok(())
}

#[test]
fn error_messages_and_validation_guardrails() -> Result<(), LinkSyncError> {
    let mut config = LinkProtocolConfig::standard();
    config.start_stop_sync_enabled = false;
    let mut engine = LinkSessionEngine::new("sync-off", 120.0, 4.0, 0, config)?;
    engine.register_peer("p1", "sync-off", 0, 0, true)?;
    let err = engine.schedule_start_stop("p1", true, 100, true);
    assert_eq!(err, Err(LinkSyncError::StartStopSyncDisabled));
    let mismatch = engine.register_peer("p2", "other", 100, 0, false);
    assert_eq!(mismatch, Err(LinkSyncError::SessionMismatch));
    engine.record_heartbeat("p1", 100, 0, 0.0)?;
    let back = engine.record_heartbeat("p1", 50, 0, 0.0);
    assert_eq!(back, Err(LinkSyncError::ClockWentBackwards));
    let bad_tempo = engine.set_session_tempo(10.0, 200);
    assert_eq!(bad_tempo, Err(LinkSyncError::InvalidTempoBpm));
    let msg = format!("{}", LinkSyncError::StartStopSyncDisabled);
    assert!(msg.contains("启停同步"));
    Ok(())
}
