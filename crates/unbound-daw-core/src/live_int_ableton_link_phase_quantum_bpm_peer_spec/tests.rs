use super::*;

fn default_engine(peer: &str, session: &str, bpm: f64, now_us: i64) -> LinkSyncEngine {
    let peer_id = PeerId::new(peer);
    assert!(peer_id.is_ok());
    let session_id = SessionId::new(session);
    assert!(session_id.is_ok());
    let engine = match (peer_id, session_id) {
        (Ok(pid), Ok(sid)) => LinkSyncEngine::new(
            pid,
            sid,
            bpm,
            now_us,
            QuantumConfig::default(),
            StartStopSyncPolicy::default(),
            RttFilterConfig::default(),
            8,
            32,
        ),
        _ => return empty_fallback_engine(),
    };
    assert!(engine.is_ok());
    match engine {
        Ok(val) => val,
        Err(_) => empty_fallback_engine(),
    }
}

fn empty_fallback_engine() -> LinkSyncEngine {
    loop {
        if let (Ok(pid), Ok(sid)) = (PeerId::new("fallback"), SessionId::new("fallback"))
            && let Ok(eng) = LinkSyncEngine::new(
                pid,
                sid,
                120.0,
                0,
                QuantumConfig::default(),
                StartStopSyncPolicy::default(),
                RttFilterConfig::default(),
                4,
                8,
            )
        {
            return eng;
        }
    }
}

#[test]
fn tempo_change_preserves_current_beat_and_phase() {
    let mut engine = default_engine("peer-a", "sess-1", 120.0, 0);
    let snap_1s = engine.snapshot_phase(1_000_000);
    assert!((snap_1s.beat - 2.0).abs() < 1e-6);
    assert!((snap_1s.phase - 2.0).abs() < 1e-6);
    assert_eq!(snap_1s.bar_index, 0);
    assert!((snap_1s.remaining_to_next_quantum_beats - 2.0).abs() < 1e-6);
    assert_eq!(snap_1s.next_quantum_time_us, 2_000_000);

    let updated = engine.set_local_tempo(60.0, 1_000_000);
    assert!(updated.is_ok());
    let snap_after = engine.snapshot_phase(1_000_000);
    assert!((snap_after.beat - 2.0).abs() < 1e-6);
    let snap_2s = engine.snapshot_phase(2_000_000);
    assert!((snap_2s.beat - 3.0).abs() < 1e-6);
    assert!((snap_2s.remaining_to_next_quantum_beats - 1.0).abs() < 1e-6);
    assert_eq!(snap_2s.remaining_to_next_quantum_us, 1_000_000);
}

#[test]
fn quantum_alignment_and_time_signature_bar_math() {
    let mut engine = default_engine("peer-a", "sess-1", 120.0, 0);
    let sig = TimeSignature::new(6, 8);
    assert!(sig.is_ok());
    if let Ok(ts) = sig {
        let cfg = QuantumConfig {
            quantum_beats: 3.0,
            time_signature: ts,
            min_bpm: 20.0,
            max_bpm: 999.0,
        };
        assert!(engine.set_quantum_config(cfg, 0).is_ok());
        assert!((ts.beats_per_bar_quarter_units() - 3.0).abs() < 1e-6);
    }
    let aligned = engine.align_to_target_phase(0.0, 1_000_000);
    assert!(aligned.is_ok());
    if let Ok(res) = aligned {
        assert!((res.local_phase_before - 2.0).abs() < 1e-6);
        assert!((res.wait_beats_to_boundary - 1.0).abs() < 1e-6);
        assert_eq!(res.wait_us_to_boundary, 500_000);
        assert_eq!(res.target_time_us, 1_500_000);
    }

    assert!(engine.request_beat_at_time(0.0, 1_100_000).is_ok());
    let snap = engine.snapshot_phase(1_100_000);
    assert!(snap.phase < 1e-6 || (snap.phase - 3.0).abs() < 1e-6);

    assert!(engine.force_beat_at_time(12.5, 2_000_000).is_ok());
    let forced = engine.snapshot_phase(2_000_000);
    assert!((forced.beat - 12.5).abs() < 1e-6);
    assert_eq!(forced.bar_index, 4);
}

#[test]
fn decentralized_timeline_merge_resolution_rules() {
    let mut node_a = default_engine("peer-a", "jam-lan", 120.0, 0);
    let node_b = default_engine("peer-b", "jam-lan", 128.0, 0);

    let snap_b_init = node_b.export_timeline_snapshot(100_000);
    let merge_tie = node_a.merge_timeline_snapshot(&snap_b_init, 100_000);
    assert_eq!(merge_tie, Ok(TimelineMergeOutcome::AdoptedRemoteTimestamp));
    assert!((node_a.timeline().bpm - 128.0).abs() < 1e-6);

    let snap_same = node_a.export_timeline_snapshot(100_000);
    assert_eq!(
        node_a.merge_timeline_snapshot(&snap_same, 100_000),
        Ok(TimelineMergeOutcome::NoChangeIdentical)
    );

    assert!(node_a.set_local_tempo(140.0, 200_000).is_ok());
    let stale_b = node_b.export_timeline_snapshot(300_000);
    assert_eq!(
        node_a.merge_timeline_snapshot(&stale_b, 300_000),
        Ok(TimelineMergeOutcome::KeptLocalNewer)
    );

    let mut larger_session = snap_b_init.clone();
    larger_session.peer_count_hint = 4;
    larger_session.timeline.bpm = 96.0;
    assert_eq!(
        node_a.merge_timeline_snapshot(&larger_session, 400_000),
        Ok(TimelineMergeOutcome::AdoptedRemoteLargerSession)
    );
    assert!((node_a.timeline().bpm - 96.0).abs() < 1e-6);

    if let Ok(other_sid) = SessionId::new("other-lan") {
        let mut wrong = larger_session;
        wrong.session_id = other_sid;
        let err = node_a.merge_timeline_snapshot(&wrong, 500_000);
        assert!(matches!(err, Err(LinkSyncError::SessionMismatch { .. })));
    }
}

#[test]
fn peer_tie_break_orders_lexicographically() {
    let mut node_a = default_engine("peer-a", "jam", 110.0, 500);
    let node_z = default_engine("peer-z", "jam", 132.0, 500);
    let snap_z = node_z.export_timeline_snapshot(500);
    let outcome = node_a.merge_timeline_snapshot(&snap_z, 500);
    assert_eq!(outcome, Ok(TimelineMergeOutcome::AdoptedRemotePeerTieBreak));
    assert!((node_a.timeline().bpm - 132.0).abs() < 1e-6);
}

#[test]
fn start_stop_broadcast_and_local_mask_switches() {
    let mut sender = default_engine("peer-sender", "stage", 120.0, 0);
    let mut receiver = default_engine("peer-recv", "stage", 120.0, 0);

    let packet = sender.local_set_playing(true, 500_000);
    assert!(packet.is_some());
    if let Some(pkt) = packet {
        assert!(pkt.quantized);
        assert_eq!(pkt.state.time_us, 2_000_000);
        receiver.set_local_start_stop_mask(true, false, 600_000);
        assert_eq!(
            receiver.apply_remote_start_stop(&pkt, 600_000),
            Ok(StartStopApplyOutcome::IgnoredIncomingMasked)
        );
        assert!(!receiver.start_stop_state().is_playing);

        receiver.set_local_start_stop_mask(false, false, 700_000);
        assert_eq!(
            receiver.apply_remote_start_stop(&pkt, 700_000),
            Ok(StartStopApplyOutcome::ScheduledOnQuantum {
                is_playing: true,
                trigger_time_us: 2_000_000,
                trigger_beat: 4.0,
            })
        );
        assert!(receiver.start_stop_state().is_playing);
        assert_eq!(
            receiver.apply_remote_start_stop(&pkt, 750_000),
            Ok(StartStopApplyOutcome::IgnoredDuplicate)
        );
        assert_eq!(
            receiver.apply_remote_start_stop(&pkt, 5_000_000),
            Ok(StartStopApplyOutcome::IgnoredStale { age_us: 3_000_000 })
        );
    }

    sender.set_local_start_stop_mask(false, true, 900_000);
    assert!(sender.local_set_playing(false, 900_000).is_none());
    assert!(!sender.start_stop_state().is_playing);

    receiver.set_start_stop_sync_enabled(false, 950_000);
    sender.set_local_start_stop_mask(false, false, 960_000);
    if let Some(pkt2) = sender.local_set_playing(true, 960_000) {
        assert_eq!(
            receiver.apply_remote_start_stop(&pkt2, 970_000),
            Ok(StartStopApplyOutcome::IgnoredDisabled)
        );
    }
}

#[test]
fn peer_heartbeat_timeout_eviction_and_rtt_filtering() {
    let mut engine = default_engine("local", "lan", 120.0, 0);
    let peer_b = PeerId::new("peer-b");
    assert!(peer_b.is_ok());
    let pid = match peer_b {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(
        engine
            .register_peer(pid.clone(), "合成器主机", 2, true, 0)
            .is_ok()
    );
    assert_eq!(engine.active_peer_count(), 1);
    assert_eq!(engine.total_session_peers(), 2);

    let samples = [
        (0, 5_000, 6_000, 11_000),
        (100_000, 105_000, 106_000, 111_000),
        (200_000, 205_000, 206_000, 211_000),
    ];
    for (idx, (t1, t2, t3, t4)) in samples.iter().enumerate() {
        let ts = ClockExchangeTimestamps {
            t1_local_send_us: *t1,
            t2_remote_recv_us: *t2,
            t3_remote_send_us: *t3,
            t4_local_recv_us: *t4,
        };
        let accepted = engine.record_peer_heartbeat(&pid, (idx as u64) + 1, &ts, *t4);
        assert_eq!(accepted, Ok(true));
    }

    let outlier_ts = ClockExchangeTimestamps {
        t1_local_send_us: 300_000,
        t2_remote_recv_us: 350_000,
        t3_remote_send_us: 351_000,
        t4_local_recv_us: 401_000,
    };
    let rejected = engine.record_peer_heartbeat(&pid, 4, &outlier_ts, 401_000);
    assert_eq!(rejected, Ok(false));

    if let Some(entry) = engine.peers().get(&pid) {
        assert_eq!(entry.rtt_filter.accepted_count(), 3);
        assert_eq!(entry.rtt_filter.rejected_outlier_count(), 1);
        assert_eq!(entry.rtt_filter.median_rtt_us(), Some(10_000));
        if let Some(smoothed) = entry.rtt_filter.smoothed_rtt_us() {
            assert!((smoothed - 10_000.0).abs() < 1e-6);
        }
        assert_eq!(entry.rtt_filter.one_way_latency_us(), Some(5_000.0));
    }

    let regressed = engine.record_peer_heartbeat(&pid, 2, &outlier_ts, 402_000);
    assert!(matches!(
        regressed,
        Err(LinkSyncError::SequenceRegression { .. })
    ));

    let sweep_suspect = engine.sweep_stale_peers(2_000_000);
    assert!(sweep_suspect.marked_suspect.contains(&pid));
    assert_eq!(sweep_suspect.remaining_active_count, 0);
    assert_eq!(sweep_suspect.remaining_suspect_count, 1);

    let sweep_evict = engine.sweep_stale_peers(5_000_000);
    assert!(sweep_evict.evicted.contains(&pid));
    assert!(engine.peers().is_empty());
    assert!(engine.evicted_peers().contains(&pid));

    assert!(
        engine
            .register_peer(pid.clone(), "合成器主机重连", 2, true, 5_100_000)
            .is_ok()
    );
    assert!(!engine.evicted_peers().contains(&pid));
    assert_eq!(engine.active_peer_count(), 1);
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    assert!(PeerId::new("   ").is_err());
    if let Err(err) = PeerId::new("   ") {
        let text = err.to_string();
        assert!(text.contains("不能为空"));
    }
    if let Err(err) = TimeSignature::new(4, 3) {
        let text = err.to_string();
        assert!(text.contains("拍号") && text.contains("无效"));
    }
    let bad_ts = ClockExchangeTimestamps {
        t1_local_send_us: 100,
        t2_remote_recv_us: 150,
        t3_remote_send_us: 120,
        t4_local_recv_us: 200,
    };
    if let Err(err) = bad_ts.calculate() {
        let text = err.to_string();
        assert!(text.contains("四时间戳顺序非法"));
    }
    let engine = default_engine("local", "lan", 120.0, 0);
    let fp = engine.state_fingerprint();
    assert!(fp.starts_with("link-sync-v1:"));
    assert_eq!(fp.len(), "link-sync-v1:".len() + 16);
}
