use super::*;

#[test]
fn peer_id_validation_and_chinese_errors() {
    let valid = PeerId::new("node-alpha_01:9000");
    assert!(valid.is_ok());
    let invalid_empty = PeerId::new("   ");
    assert!(invalid_empty.is_err());
    if let Err(err) = invalid_empty {
        assert!(err.to_string().contains("节点标识无效"));
    }
    let invalid_char = PeerId::new("node/bad");
    assert!(invalid_char.is_err());
}

#[test]
fn clock_offset_median_filter_rejects_outliers_and_bad_rtt() -> Result<(), LinkSpecError> {
    let mut filter = ClockOffsetFilter::new(5)?;
    let samples = [
        ClockOffsetSample {
            local_send_us: 1_000,
            peer_recv_us: 2_010,
            peer_send_us: 2_030,
            local_recv_us: 1_040,
        },
        ClockOffsetSample {
            local_send_us: 2_000,
            peer_recv_us: 3_012,
            peer_send_us: 3_022,
            local_recv_us: 2_030,
        },
        ClockOffsetSample {
            local_send_us: 3_000,
            peer_recv_us: 14_010,
            peer_send_us: 14_020,
            local_recv_us: 3_030,
        },
        ClockOffsetSample {
            local_send_us: 4_000,
            peer_recv_us: 5_008,
            peer_send_us: 5_018,
            local_recv_us: 4_028,
        },
        ClockOffsetSample {
            local_send_us: 5_000,
            peer_recv_us: 6_011,
            peer_send_us: 6_021,
            local_recv_us: 5_031,
        },
    ];
    let mut last_median = 0;
    for sample in samples {
        last_median = filter.push_sample(sample)?;
    }
    assert_eq!(filter.sample_count(), 5);
    assert_eq!(last_median, 1_000);
    assert_eq!(filter.last_rtt_us(), Some(21));

    let bad_rtt = ClockOffsetSample {
        local_send_us: 1_000,
        peer_recv_us: 1_100,
        peer_send_us: 1_200,
        local_recv_us: 1_050,
    };
    assert!(matches!(
        bad_rtt.evaluate(),
        Err(LinkSpecError::InvalidRtt(-50))
    ));
    Ok(())
}

#[test]
fn quantum_phase_alignment_and_start_stop_scheduling() -> Result<(), LinkSpecError> {
    let local = PeerId::new("local-daw")?;
    let mut session = LinkSessionSpec::new(
        local,
        LinkSessionSpec::default_session_id(),
        LinkSessionSpec::default_tempo_bpm(),
        LinkSessionSpec::default_quantum_beats(),
        0,
    )?;

    assert!((session.beat_at_time(500_000) - 1.0).abs() < 1e-6);
    assert!((session.phase_at_time(1_500_000) - 3.0).abs() < 1e-6);
    assert_eq!(session.next_quantum_boundary_time_us(1_500_000), 2_000_000);
    assert_eq!(session.nearest_quantum_boundary_time_us(250_000), 0);
    assert_eq!(
        session.nearest_quantum_boundary_time_us(1_500_000),
        2_000_000
    );

    let start = session.schedule_transition(
        1_500_000,
        true,
        StartStopMode::NextBoundary,
        WriteStamp::new(1_500_000, 1),
    )?;
    assert_eq!(start.target_time_us, 2_000_000);
    assert!(start.is_playing);
    assert!(start.message.contains("下一拍组边界对齐"));

    session.request_beat_at_time(0.0, 2_250_000);
    assert!((session.phase_at_time(2_250_000) - 0.0).abs() < 1e-6);

    session.force_beat_at_time(8.0, 3_000_000);
    assert!((session.beat_at_time(3_000_000) - 8.0).abs() < 1e-6);
    assert!((session.phase_at_time(3_000_000) - 0.0).abs() < 1e-6);

    session.set_start_stop_sync_enabled(false);
    let disabled = session.schedule_transition(
        3_000_000,
        false,
        StartStopMode::Immediate,
        WriteStamp::new(3_000_000, 2),
    );
    assert!(matches!(disabled, Err(LinkSpecError::StartStopDisabled)));
    Ok(())
}

#[test]
fn lww_tempo_and_transport_arbitration() -> Result<(), LinkSpecError> {
    let local = PeerId::new("node-b")?;
    let peer_a = PeerId::new("node-a")?;
    let peer_c = PeerId::new("node-c")?;
    let mut session = LinkSessionSpec::new(local, "studio-lan", 120.0, 4.0, 0)?;
    let _ = session.join_peer(peer_a.clone(), 100_000, 120.0, false, 4.0)?;
    let _ = session.join_peer(peer_c.clone(), 100_000, 120.0, false, 4.0)?;

    let stale = session.merge_tempo_proposal(TempoProposal {
        peer_id: peer_a.clone(),
        tempo_bpm: 95.0,
        stamp: WriteStamp::new(0, 0),
        effective_time_us: 500_000,
    })?;
    assert_eq!(stale.decision, ArbitrationDecision::RejectedTieBreak);
    assert!((session.tempo_bpm() - 120.0).abs() < 1e-6);

    let remote_win = session.merge_tempo_proposal(TempoProposal {
        peer_id: peer_a.clone(),
        tempo_bpm: 128.0,
        stamp: WriteStamp::new(1_000_000, 1),
        effective_time_us: 1_000_000,
    })?;
    assert_eq!(remote_win.decision, ArbitrationDecision::AcceptedRemote);
    assert_eq!(remote_win.winning_peer, peer_a);
    assert!((session.tempo_bpm() - 128.0).abs() < 1e-6);

    let tie_win = session.merge_tempo_proposal(TempoProposal {
        peer_id: peer_c.clone(),
        tempo_bpm: 132.0,
        stamp: WriteStamp::new(1_000_000, 1),
        effective_time_us: 1_000_000,
    })?;
    assert_eq!(tie_win.decision, ArbitrationDecision::AcceptedTieBreak);
    assert_eq!(tie_win.winning_peer, peer_c);
    assert!((session.tempo_bpm() - 132.0).abs() < 1e-6);

    let transport = session.merge_transport_proposal(TransportProposal {
        peer_id: peer_c,
        is_playing: true,
        stamp: WriteStamp::new(2_000_000, 3),
        target_time_us: 2_500_000,
    })?;
    assert_eq!(transport.decision, ArbitrationDecision::AcceptedRemote);
    assert!(session.is_playing());
    assert!(transport.message.contains("播放"));
    Ok(())
}

#[test]
fn peer_discovery_heartbeat_eviction_and_snapshot() -> Result<(), LinkSpecError> {
    let local = PeerId::new("host-0")?;
    let peer_1 = PeerId::new("synth-1")?;
    let peer_2 = PeerId::new("drum-2")?;
    let mut session = LinkSessionSpec::new(local, "stage-a", 124.0, 4.0, 0)?;
    session.set_heartbeat_timeout_us(3_000_000)?;
    session.set_offset_window_size(3)?;

    let join_msg = session.join_peer(peer_1.clone(), 1_000_000, 124.0, false, 4.0)?;
    assert!(join_msg.contains("已加入会话"));
    let _ = session.join_peer(peer_2.clone(), 1_000_000, 124.0, false, 4.0)?;
    assert_eq!(session.active_peer_count(), 3);
    assert_eq!(session.remote_peer_count(), 2);

    let offset = session.record_peer_heartbeat(
        &peer_1,
        2_500_000,
        Some(ClockOffsetSample {
            local_send_us: 2_499_000,
            peer_recv_us: 2_501_005,
            peer_send_us: 2_501_015,
            local_recv_us: 2_499_020,
        }),
    )?;
    assert_eq!(offset, Some(2_000));
    assert_eq!(session.peer_clock_offset_us(&peer_1)?, 2_000);

    let report = session.evict_stale_peers(4_500_000);
    assert_eq!(report.evicted_peers, vec![peer_2.clone()]);
    assert_eq!(report.remaining_peers, 1);
    assert!(report.message.contains("drum-2"));

    let snapshot = session.snapshot();
    assert_eq!(snapshot.active_peer_ids.len(), 2);
    assert_eq!(snapshot.peer_offsets_us.get("synth-1"), Some(&Some(2_000)));
    assert_eq!(snapshot.quantum_beats, 4.0);

    let leave_msg = session.leave_peer(&peer_1)?;
    assert!(leave_msg.contains("主动退出"));
    assert_eq!(session.active_peer_count(), 1);
    assert!(matches!(
        session.leave_peer(&peer_2),
        Err(LinkSpecError::PeerNotFound(_))
    ));
    Ok(())
}
