use super::{
    ClockOffsetFilter, ClockPingPongSample, ForceBeatMode, LinkSessionEngine, LinkSyncConfig,
    LinkSyncError, PeerAnnouncement, PeerId, SessionId, SessionMergeDecision,
    SharedSessionTimeline, TransportIngestOutcome, TransportSyncState, default_quantum,
    max_tempo_bpm, phase_at_beat,
};

fn assert_close(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "actual={actual}, expected={expected}, eps={eps}"
    );
}

#[test]
fn beat_time_bijection_and_arbitrary_quantum_phases() -> Result<(), String> {
    let timeline =
        SharedSessionTimeline::new(0.0, 1_000_000, 120.0, 1).map_err(|e| e.to_string())?;
    assert_close(timeline.micros_per_beat(), 500_000.0, 1e-9);
    assert_close(timeline.beat_at_time(1_000_000), 0.0, 1e-9);
    assert_close(timeline.beat_at_time(2_500_000), 3.0, 1e-9);
    assert_close(timeline.beat_at_time(500_000), -1.0, 1e-9);

    let t_at_5 = timeline.time_at_beat(5.5).map_err(|e| e.to_string())?;
    assert_eq!(t_at_5, 3_750_000);
    assert_close(timeline.beat_at_time(t_at_5), 5.5, 1e-9);

    for quantum in [default_quantum(), 3.0, 6.0, 7.0, 2.5] {
        for sample_time in [0_i64, 500_000, 1_000_000, 1_750_000, 4_250_000] {
            let phase = timeline
                .phase_at_time(sample_time, quantum)
                .map_err(|e| e.to_string())?;
            assert!(phase >= 0.0 && phase < quantum);
        }
    }

    let neg_tiny_phase = phase_at_beat(-1e-18, 4.0).map_err(|e| e.to_string())?;
    assert_eq!(neg_tiny_phase, 0.0);

    let changed = timeline
        .with_tempo_at_time(150.0, 2_000_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(changed.generation(), 2);
    assert_close(changed.beat_at_time(2_000_000), 2.0, 1e-9);
    assert_close(changed.beat_at_time(2_400_000), 3.0, 1e-9);
    assert_close(max_tempo_bpm(), 999.0, 1e-9);
    Ok(())
}

#[test]
fn request_beat_preserves_phase_while_force_beat_resets_origin_and_generation() -> Result<(), String>
{
    let local_id = PeerId::new("node-a").map_err(|e| e.to_string())?;
    let session_id = SessionId::new("session-alpha").map_err(|e| e.to_string())?;
    let mut engine =
        LinkSessionEngine::new(local_id, session_id, 120.0, 0, LinkSyncConfig::default())
            .map_err(|e| e.to_string())?;

    let phase_before = engine
        .phase_at_local_time(1_750_000, 4.0)
        .map_err(|e| e.to_string())?;
    assert_close(phase_before, 3.5, 1e-9);

    let req_outcome = engine
        .request_beat_at_time(12.0, 1_750_000, 4.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(req_outcome.quantum_shift_count, 2);
    assert_close(req_outcome.mapped_beat, 11.5, 1e-9);
    assert_close(req_outcome.preserved_phase, 3.5, 1e-9);
    assert!(!req_outcome.broadcast_required);
    assert_eq!(req_outcome.generation, 1);

    let phase_after_request = engine
        .phase_at_local_time(1_750_000, 4.0)
        .map_err(|e| e.to_string())?;
    assert_close(phase_after_request, phase_before, 1e-9);

    let force_outcome = engine
        .force_beat_at_time(12.0, 1_750_000, 4.0, ForceBeatMode::SingleNodeOnly)
        .map_err(|e| e.to_string())?;
    assert_close(force_outcome.mapped_beat, 12.0, 1e-9);
    assert_close(force_outcome.preserved_phase, 0.0, 1e-9);
    assert!(force_outcome.broadcast_required);
    assert_eq!(force_outcome.generation, 2);

    let peer_b = PeerId::new("node-b").map_err(|e| e.to_string())?;
    let peer_session = SessionId::new("session-alpha").map_err(|e| e.to_string())?;
    let peer_timeline = SharedSessionTimeline::new(0.0, 0, 120.0, 1).map_err(|e| e.to_string())?;
    let _ = engine
        .ingest_peer_announcement(
            PeerAnnouncement {
                peer_id: peer_b,
                session_id: peer_session,
                session_node_count: 2,
                timeline: peer_timeline,
                transport: None,
            },
            2_000_000,
        )
        .map_err(|e| e.to_string())?;

    let denied = engine.force_beat_at_time(0.0, 2_000_000, 4.0, ForceBeatMode::SingleNodeOnly);
    assert!(matches!(
        denied,
        Err(LinkSyncError::ForceBeatDeniedWithPeers { active_peers: 1 })
    ));

    let override_ok = engine
        .force_beat_at_time(0.0, 2_000_000, 4.0, ForceBeatMode::ExplicitHostOverride)
        .map_err(|e| e.to_string())?;
    assert_eq!(override_ok.generation, 3);
    assert!(override_ok.broadcast_required);
    Ok(())
}

#[test]
fn median_clock_offset_filter_and_jitter_rejection() -> Result<(), String> {
    let mut filter = ClockOffsetFilter::new(5, 20_000, 3_000.0).map_err(|e| e.to_string())?;
    let samples = [
        ClockPingPongSample {
            t1_local_send_us: 100_000,
            t2_remote_recv_us: 151_000,
            t3_remote_send_us: 152_000,
            t4_local_recv_us: 103_000,
        },
        ClockPingPongSample {
            t1_local_send_us: 200_000,
            t2_remote_recv_us: 251_200,
            t3_remote_send_us: 252_200,
            t4_local_recv_us: 203_400,
        },
        ClockPingPongSample {
            t1_local_send_us: 300_000,
            t2_remote_recv_us: 355_000,
            t3_remote_send_us: 356_000,
            t4_local_recv_us: 304_000,
        },
    ];
    for s in samples {
        let _ = filter.push_sample(s).map_err(|e| e.to_string())?;
    }
    assert_eq!(filter.sample_count(), 3);
    assert_eq!(filter.median_offset_us(), Some(50_000));
    assert_eq!(filter.local_to_remote_time_us(500_000), Some(550_000));
    assert_eq!(filter.remote_to_local_time_us(550_000), Some(500_000));
    let jitter = filter
        .rtt_jitter_us()
        .ok_or_else(|| String::from("缺少抖动指标"))?;
    assert!(jitter > 0.0 && jitter < 3_000.0);

    let noisy = ClockPingPongSample {
        t1_local_send_us: 400_000,
        t2_remote_recv_us: 459_000,
        t3_remote_send_us: 460_000,
        t4_local_recv_us: 419_000,
    };
    let jitter_err = filter.push_sample(noisy);
    assert!(matches!(
        jitter_err,
        Err(LinkSyncError::RttJitterExceeded { .. })
    ));

    let too_slow = ClockPingPongSample {
        t1_local_send_us: 500_000,
        t2_remote_recv_us: 560_000,
        t3_remote_send_us: 561_000,
        t4_local_recv_us: 530_000,
    };
    assert!(matches!(
        filter.push_sample(too_slow),
        Err(LinkSyncError::RttExceeded { .. })
    ));
    Ok(())
}

#[test]
fn peer_session_merge_arbitration_and_ttl_eviction() -> Result<(), String> {
    let local_id = PeerId::new("daw-local").map_err(|e| e.to_string())?;
    let local_session = SessionId::new("session-m").map_err(|e| e.to_string())?;
    let mut config = LinkSyncConfig::default();
    config.peer_ttl_us = 2_000_000;
    let mut engine = LinkSessionEngine::new(local_id, local_session, 120.0, 100_000, config)
        .map_err(|e| e.to_string())?;

    let peer_z = PeerId::new("daw-z").map_err(|e| e.to_string())?;
    let session_z = SessionId::new("session-z").map_err(|e| e.to_string())?;
    let timeline_z =
        SharedSessionTimeline::new(0.0, 100_000, 128.0, 1).map_err(|e| e.to_string())?;
    let keep = engine
        .ingest_peer_announcement(
            PeerAnnouncement {
                peer_id: peer_z.clone(),
                session_id: session_z,
                session_node_count: 1,
                timeline: timeline_z,
                transport: None,
            },
            200_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(keep, SessionMergeDecision::KeptLocal);
    assert_eq!(engine.session_id().as_str(), "session-m");

    let peer_a = PeerId::new("daw-a").map_err(|e| e.to_string())?;
    let session_a = SessionId::new("session-a").map_err(|e| e.to_string())?;
    let timeline_a =
        SharedSessionTimeline::new(4.0, 250_000, 132.0, 2).map_err(|e| e.to_string())?;
    let adopt_lex = engine
        .ingest_peer_announcement(
            PeerAnnouncement {
                peer_id: peer_a.clone(),
                session_id: session_a,
                session_node_count: 1,
                timeline: timeline_a,
                transport: None,
            },
            300_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(adopt_lex, SessionMergeDecision::AdoptedRemote);
    assert_eq!(engine.session_id().as_str(), "session-a");
    assert_close(engine.timeline().tempo_bpm(), 132.0, 1e-9);

    let peer_big = PeerId::new("daw-big").map_err(|e| e.to_string())?;
    let session_big = SessionId::new("session-z-cluster").map_err(|e| e.to_string())?;
    let timeline_big =
        SharedSessionTimeline::new(8.0, 400_000, 140.0, 5).map_err(|e| e.to_string())?;
    let adopt_size = engine
        .ingest_peer_announcement(
            PeerAnnouncement {
                peer_id: peer_big.clone(),
                session_id: session_big,
                session_node_count: 4,
                timeline: timeline_big,
                transport: None,
            },
            400_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(adopt_size, SessionMergeDecision::AdoptedRemote);
    assert_eq!(engine.session_id().as_str(), "session-z-cluster");
    assert_eq!(engine.active_peer_count(), 3);

    let _ = engine
        .record_peer_ping_pong(
            &peer_big,
            ClockPingPongSample {
                t1_local_send_us: 2_300_000,
                t2_remote_recv_us: 2_311_000,
                t3_remote_send_us: 2_312_000,
                t4_local_recv_us: 2_303_000,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .peer_median_offset_us(&peer_big)
            .map_err(|e| e.to_string())?,
        10_000
    );

    let evicted = engine
        .evict_expired_peers(2_500_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(evicted.len(), 2);
    assert!(evicted.contains(&peer_z));
    assert!(evicted.contains(&peer_a));
    assert_eq!(engine.active_peer_count(), 1);
    assert!(engine.peer_ids().contains(&peer_big));
    Ok(())
}

#[test]
fn start_stop_sync_quantized_launch_and_loopback_suppression() -> Result<(), String> {
    let local_id = PeerId::new("host-live").map_err(|e| e.to_string())?;
    let remote_id = PeerId::new("guest-live").map_err(|e| e.to_string())?;
    let session_id = SessionId::new("stage-1").map_err(|e| e.to_string())?;
    let mut engine = LinkSessionEngine::new(
        local_id.clone(),
        session_id.clone(),
        120.0,
        0,
        LinkSyncConfig::default(),
    )
    .map_err(|e| e.to_string())?;

    assert!(!engine.start_stop_sync_enabled());
    let remote_play = TransportSyncState {
        is_playing: true,
        transport_change_time_us: 500_000,
        transport_generation: 1,
        origin_peer_id: remote_id.clone(),
    };
    let ignored_disabled = engine
        .ingest_remote_transport(&remote_play, &remote_id, 500_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(ignored_disabled, TransportIngestOutcome::IgnoredDisabled);
    assert!(!engine.transport().is_playing);

    engine.set_start_stop_sync_enabled(true);
    let plan = engine
        .request_beat_at_start_playing_time(0.0, 750_000, 4.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.launch_time_us, 2_000_000);
    assert_close(plan.beat_mapping.preserved_phase, 0.0, 1e-9);
    assert!(plan.transport_state.is_playing);
    assert!(plan.broadcast_transport.is_some());

    let loopback = engine
        .ingest_remote_transport(&plan.transport_state, &remote_id, 2_100_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(loopback, TransportIngestOutcome::IgnoredLoopback);

    let stale = TransportSyncState {
        is_playing: false,
        transport_change_time_us: 1_900_000,
        transport_generation: 1,
        origin_peer_id: remote_id.clone(),
    };
    let stale_res = engine
        .ingest_remote_transport(&stale, &remote_id, 2_200_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(stale_res, TransportIngestOutcome::IgnoredStale);

    let remote_stop = TransportSyncState {
        is_playing: false,
        transport_change_time_us: 2_300_000,
        transport_generation: 2,
        origin_peer_id: remote_id.clone(),
    };
    let applied = engine
        .ingest_remote_transport(&remote_stop, &remote_id, 2_300_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(applied, TransportIngestOutcome::Applied);
    assert!(!engine.transport().is_playing);

    let broadcast = engine
        .set_is_playing(true, 2_400_000)
        .map_err(|e| e.to_string())?;
    assert!(broadcast.is_some());
    assert_eq!(engine.transport().transport_generation, 3);

    let updated_tl = engine
        .set_tempo_at_time(125.0, 2_500_000)
        .map_err(|e| e.to_string())?;
    assert_close(updated_tl.tempo_bpm(), 125.0, 1e-9);
    assert!(engine.peer_record(&remote_id).is_none());
    Ok(())
}

#[test]
fn chinese_error_messages_cover_all_validation_paths() -> Result<(), String> {
    let errors: Vec<LinkSyncError> = vec![
        SharedSessionTimeline::new(0.0, 0, 0.0, 1)
            .err()
            .ok_or_else(|| String::from("预期节拍速度为 0 报错"))?,
        SharedSessionTimeline::new(0.0, 0, 1000.0, 1)
            .err()
            .ok_or_else(|| String::from("预期节拍速度超限报错"))?,
        phase_at_beat(1.0, 0.0)
            .err()
            .ok_or_else(|| String::from("预期量子网格为 0 报错"))?,
        phase_at_beat(f64::NAN, 4.0)
            .err()
            .ok_or_else(|| String::from("预期非法拍位报错"))?,
        PeerId::new("bad peer id")
            .err()
            .ok_or_else(|| String::from("预期非法节点标识报错"))?,
        SessionId::new("")
            .err()
            .ok_or_else(|| String::from("预期空会话标识报错"))?,
        ClockOffsetFilter::new(0, 10_000, 1_000.0)
            .err()
            .ok_or_else(|| String::from("预期非法配置报错"))?,
    ];

    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }

    let local_id = PeerId::new("clock-check").map_err(|e| e.to_string())?;
    let session_id = SessionId::new("clock-session").map_err(|e| e.to_string())?;
    let mut engine = LinkSessionEngine::new(
        local_id,
        session_id,
        120.0,
        10_000,
        LinkSyncConfig::default(),
    )
    .map_err(|e| e.to_string())?;
    let rollback = engine.advance_local_clock(9_999);
    assert!(matches!(
        rollback,
        Err(LinkSyncError::ClockRollback {
            previous_us: 10_000,
            current_us: 9_999
        })
    ));
    if let Err(err) = rollback {
        assert!(err.to_string().contains("单调时钟回退"));
    }

    let mut filter = ClockOffsetFilter::new(4, 10_000, 5_000.0).map_err(|e| e.to_string())?;
    let remote_rb = filter.push_sample(ClockPingPongSample {
        t1_local_send_us: 100,
        t2_remote_recv_us: 500,
        t3_remote_send_us: 400,
        t4_local_recv_us: 200,
    });
    assert!(matches!(
        remote_rb,
        Err(LinkSyncError::RemoteClockRollback { .. })
    ));
    Ok(())
}
