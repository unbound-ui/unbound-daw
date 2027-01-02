use super::{
    AbletonLinkSessionEngine, ClockJitterFilter, ClockMeasurement, LatencyCompensationConfig,
    LinkSyncError, PeerId, PeerStatus, QuantumGrid, SessionId, SessionTransitionPlan,
    StartStopState, TempoNegotiationPolicy, TempoProposal, TimelineAnchor, negotiate_tempo,
    schedule_start_at_next_quantum,
};

fn assert_close(actual: f64, reference: f64, epsilon: f64) {
    assert!(
        (actual - reference).abs() <= epsilon,
        "浮点断言失败：实际值 {actual}，参考值 {reference}，允许误差 {epsilon}"
    );
}

#[test]
fn peer_discovery_heartbeat_renewal_and_ttl_expiry() {
    let grid = QuantumGrid::default_four_beats();
    let latency = LatencyCompensationConfig::zero();
    let engine_result = AbletonLinkSessionEngine::new(
        PeerId(1),
        SessionId(100),
        120.0,
        1_000_000,
        grid,
        latency,
        8,
    );
    assert!(engine_result.is_ok());
    let mut engine = match engine_result {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let peer_timeline = match TimelineAnchor::new(0.0, 1_000_000, 120.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造时间线失败：{err}");
            return;
        }
    };
    let peer_start_stop = StartStopState::new(false, 1_000_000, PeerId(2), 1);

    assert_eq!(
        engine.upsert_peer(
            PeerId(2),
            SessionId(100),
            "舞台主机二号",
            1_000_000,
            2_000_000,
            peer_timeline.clone(),
            peer_start_stop,
        ),
        Ok(())
    );
    assert_eq!(
        engine.upsert_peer(
            PeerId(3),
            SessionId(100),
            "合成器节点三号",
            1_000_000,
            1_000_000,
            peer_timeline.clone(),
            StartStopState::new(false, 1_000_000, PeerId(3), 1),
        ),
        Ok(())
    );

    assert_eq!(engine.active_peer_ids(1_400_000).len(), 2);

    let renew_status = engine.refresh_peer_heartbeat(PeerId(2), 2_200_000);
    assert_eq!(renew_status, Ok(PeerStatus::Active));

    let removed = engine.prune_expired_peers(2_200_000);
    assert!(removed.contains(&PeerId(3)));
    assert!(!removed.contains(&PeerId(2)));
    assert_eq!(engine.active_peer_ids(2_200_000).len(), 1);

    assert_eq!(
        engine.refresh_peer_heartbeat(PeerId(3), 2_300_000),
        Err(LinkSyncError::PeerNotFound(PeerId(3)))
    );

    let bad_ttl = engine.upsert_peer(
        PeerId(4),
        SessionId(100),
        "非法节点",
        2_300_000,
        0,
        peer_timeline,
        peer_start_stop,
    );
    assert_eq!(bad_ttl, Err(LinkSyncError::InvalidTtlUs(0)));
}

#[test]
fn timeline_monotonic_mapping_and_tempo_reanchor_continuity() {
    let timeline = match TimelineAnchor::new(4.0, 10_000_000, 120.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建时间线失败：{err}");
            return;
        }
    };

    assert_close(timeline.beat(), 4.0, 1e-12);
    assert_eq!(timeline.time_us(), 10_000_000);
    assert_close(timeline.tempo_bpm(), 120.0, 1e-12);

    assert_close(timeline.beat_at_time(10_500_000), 5.0, 1e-9);
    assert_close(timeline.beat_at_time(12_000_000), 8.0, 1e-9);
    assert_eq!(timeline.time_at_beat(8.0), Ok(12_000_000));
    assert_eq!(timeline.time_at_beat(2.0), Ok(9_000_000));

    let reanchored = match timeline.reanchor_tempo(150.0, 12_000_000) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "重锚拍速失败：{err}");
            return;
        }
    };
    assert_close(reanchored.beat_at_time(12_000_000), 8.0, 1e-9);
    assert_close(reanchored.beat_at_time(12_400_000), 9.0, 1e-9);

    let grid = QuantumGrid::default_four_beats();
    let aligned = match reanchored.request_beat_at_time(10.0, 12_400_000, grid) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "强制对齐失败：{err}");
            return;
        }
    };
    assert_close(grid.phase_at_time(&aligned, 12_400_000), 2.0, 1e-9);
}

#[test]
fn quantum_phase_modulo_negative_beats_and_next_boundary_prediction() {
    let grid4 = QuantumGrid::default_four_beats();
    assert_close(grid4.phase_at_beat(0.0), 0.0, 1e-9);
    assert_close(grid4.phase_at_beat(5.25), 1.25, 1e-9);
    assert_close(grid4.phase_at_beat(-0.75), 3.25, 1e-9);
    assert_close(grid4.phase_at_beat(-4.0), 0.0, 1e-9);

    assert_close(grid4.beats_until_next_boundary(4.0, true), 0.0, 1e-9);
    assert_close(grid4.beats_until_next_boundary(4.0, false), 4.0, 1e-9);
    assert_close(grid4.next_boundary_beat(5.25, true), 8.0, 1e-9);

    let grid3 = match QuantumGrid::new(3.0) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "构造三拍量子失败：{err}");
            return;
        }
    };
    let timeline = match TimelineAnchor::new(0.0, 0, 120.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造时间线失败：{err}");
            return;
        }
    };

    assert_close(grid3.phase_at_time(&timeline, 2_000_000), 1.0, 1e-9);
    let next_boundary = grid3.next_boundary_time_us(&timeline, 2_000_000, true);
    match next_boundary {
        Ok((beat, time_us)) => {
            assert_close(beat, 6.0, 1e-9);
            assert_eq!(time_us, 3_000_000);
        }
        Err(err) => assert!(false, "预测下一量子边界失败：{err}"),
    }

    assert_eq!(
        QuantumGrid::new(0.0),
        Err(LinkSyncError::InvalidQuantum(0.0))
    );
    assert_eq!(
        QuantumGrid::new(-2.0),
        Err(LinkSyncError::InvalidQuantum(-2.0))
    );
}

#[test]
fn multi_peer_tempo_negotiation_and_smooth_session_join_no_jump() {
    let proposals = [
        TempoProposal {
            peer_id: PeerId(10),
            tempo_bpm: 118.0,
            updated_at_us: 1_000,
            weight: 1,
        },
        TempoProposal {
            peer_id: PeerId(2),
            tempo_bpm: 124.0,
            updated_at_us: 3_000,
            weight: 3,
        },
        TempoProposal {
            peer_id: PeerId(5),
            tempo_bpm: 128.0,
            updated_at_us: 3_000,
            weight: 2,
        },
    ];

    let latest = negotiate_tempo(&proposals, TempoNegotiationPolicy::LatestTimestampWins);
    assert_eq!(latest, Ok(124.0));

    let lowest_id = negotiate_tempo(&proposals, TempoNegotiationPolicy::LowestPeerIdWins);
    assert_eq!(lowest_id, Ok(124.0));

    let median = negotiate_tempo(&proposals, TempoNegotiationPolicy::WeightedMedian);
    assert_eq!(median, Ok(124.0));

    let grid = QuantumGrid::default_four_beats();
    let local = match TimelineAnchor::new(1.0, 0, 120.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造本地时间线失败：{err}");
            return;
        }
    };
    let remote = match TimelineAnchor::new(2.2, 0, 128.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造远端时间线失败：{err}");
            return;
        }
    };

    let plan = match SessionTransitionPlan::plan_smooth_join(&local, &remote, 0, 1_000_000, grid) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划平滑合并失败：{err}");
            return;
        }
    };

    assert_eq!(plan.start_time_us(), 0);
    assert_eq!(plan.end_time_us(), 1_000_000);
    assert_close(plan.phase_correction_beats(), 1.2, 1e-9);
    assert!(plan.effective_slew_tempo_bpm() > 128.0);
    assert!(!plan.is_completed(500_000));
    assert!(plan.is_completed(1_000_000));

    let mut prev_beat = plan.sample_smooth_beat(0);
    assert_close(prev_beat, 1.0, 1e-9);
    for step in 1..=10 {
        let t = step * 100_000;
        let current = plan.sample_smooth_beat(t);
        assert!(current > prev_beat, "过渡期间拍数必须严格单调递增");
        prev_beat = current;
    }

    let final_phase = grid.phase_at_beat(plan.sample_smooth_beat(1_000_000));
    let remote_phase = grid.phase_at_time(&remote, 1_000_000);
    assert_close(final_phase, remote_phase, 1e-6);
}

#[test]
fn start_stop_sync_propagation_conflict_resolution_and_latency_compensation() {
    let grid = QuantumGrid::default_four_beats();
    let latency = match LatencyCompensationConfig::new(25_000, 5_000, -2_000) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "构造延迟配置失败：{err}");
            return;
        }
    };
    assert_eq!(latency.total_compensation_us(), 28_000);

    let timeline = match TimelineAnchor::new(0.0, 0, 120.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造时间线失败：{err}");
            return;
        }
    };

    let scheduled = match schedule_start_at_next_quantum(&timeline, 1_980_000, grid, latency) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "调度启动对齐失败：{err}");
            return;
        }
    };
    assert_close(scheduled.aligned_beat, 8.0, 1e-9);
    assert_eq!(scheduled.audible_time_us, 4_000_000);
    assert_eq!(scheduled.scheduled_host_time_us, 3_972_000);
    assert_eq!(scheduled.total_compensation_us, 28_000);

    let mut engine =
        match AbletonLinkSessionEngine::new(PeerId(1), SessionId(50), 120.0, 0, grid, latency, 6) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "初始化引擎失败：{err}");
                return;
            }
        };

    let local_state = engine.set_local_playing(true, 100_000);
    assert!(local_state.is_playing);
    assert_eq!(local_state.revision, 1);

    let older_remote = StartStopState::new(false, 90_000, PeerId(9), 5);
    assert!(!engine.apply_remote_start_stop(older_remote));

    let tie_higher_rev = StartStopState::new(false, 100_000, PeerId(2), 2);
    assert!(engine.apply_remote_start_stop(tie_higher_rev));

    let tie_higher_peer = StartStopState::new(true, 100_000, PeerId(9), 2);
    assert!(engine.apply_remote_start_stop(tie_higher_peer));

    engine.set_start_stop_sync_enabled(false);
    let newer_blocked = StartStopState::new(false, 200_000, PeerId(9), 3);
    assert!(!engine.apply_remote_start_stop(newer_blocked));
}

#[test]
fn clock_jitter_filter_outlier_rejection_and_timestamp_conversion() {
    let mut filter = match ClockJitterFilter::new(6) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "初始化时钟滤波器失败：{err}");
            return;
        }
    };

    let samples = [
        ClockMeasurement {
            local_send_us: 1_000,
            remote_recv_us: 6_100,
            remote_send_us: 6_120,
            local_recv_us: 1_220,
        },
        ClockMeasurement {
            local_send_us: 2_000,
            remote_recv_us: 7_090,
            remote_send_us: 7_110,
            local_recv_us: 2_200,
        },
        ClockMeasurement {
            local_send_us: 3_000,
            remote_recv_us: 8_105,
            remote_send_us: 8_115,
            local_recv_us: 3_215,
        },
        ClockMeasurement {
            local_send_us: 4_000,
            remote_recv_us: 14_000,
            remote_send_us: 14_010,
            local_recv_us: 9_500,
        },
        ClockMeasurement {
            local_send_us: 5_000,
            remote_recv_us: 10_098,
            remote_send_us: 10_108,
            local_recv_us: 5_206,
        },
    ];

    let mut latest_est = None;
    for sample in samples {
        match filter.push_measurement(sample) {
            Ok(est) => latest_est = Some(est),
            Err(err) => assert!(false, "写入时钟测量失败：{err}"),
        }
    }

    let est = match latest_est {
        Some(e) => e,
        None => {
            assert!(false, "未得到有效时钟估算");
            return;
        }
    };
    assert_eq!(est.sample_count, 5);
    assert_eq!(est.retained_count, 2);
    assert!(est.min_rtt_us <= 200);
    assert!((est.offset_us - 5_000).abs() <= 20);
    assert!(est.jitter_us <= 20.0);

    let local_time = filter.remote_to_local_us(15_000);
    let remote_time = filter.local_to_remote_us(10_000);
    match (local_time, remote_time) {
        (Some(lt), Some(rt)) => {
            assert!((lt - 10_000).abs() <= 20);
            assert!((rt - 15_000).abs() <= 20);
        }
        _ => assert!(false, "时间戳转换失败"),
    }

    let invalid_sample = ClockMeasurement {
        local_send_us: 2_000,
        remote_recv_us: 5_000,
        remote_send_us: 4_900,
        local_recv_us: 2_100,
    };
    assert_eq!(
        filter.push_measurement(invalid_sample),
        Err(LinkSyncError::InvalidClockMeasurement)
    );
}

#[test]
fn end_to_end_session_engine_multi_peer_lifecycle() {
    let grid = QuantumGrid::default_four_beats();
    let latency = match LatencyCompensationConfig::new(12_000, 3_000, 0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "构造延迟配置失败：{err}");
            return;
        }
    };
    let mut engine =
        match AbletonLinkSessionEngine::new(PeerId(1), SessionId(1), 120.0, 0, grid, latency, 4) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "初始化引擎失败：{err}");
                return;
            }
        };

    assert!(engine.set_local_tempo(125.0, 500_000).is_ok());

    let peer_tl = match TimelineAnchor::new(2.0, 10_500_000, 130.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构造远端时间线失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .upsert_peer(
                PeerId(20),
                SessionId(99),
                "主控鼓机",
                500_000,
                3_000_000,
                peer_tl,
                StartStopState::new(true, 500_000, PeerId(20), 1),
            )
            .is_ok()
    );

    let est = engine.record_peer_clock_measurement(
        PeerId(20),
        ClockMeasurement {
            local_send_us: 500_000,
            remote_recv_us: 10_500_050,
            remote_send_us: 10_500_060,
            local_recv_us: 500_110,
        },
    );
    assert!(est.is_ok());
    assert!(engine.peer_clock_estimate(PeerId(20)).is_ok());

    let plan = engine.join_peer_session(PeerId(20), 500_000, 500_000);
    assert!(plan.is_ok());

    let mid_snap = engine.snapshot(750_000);
    assert!(mid_snap.in_smooth_transition);
    assert_eq!(mid_snap.session_id, SessionId(99));

    let end_phase = engine.current_phase(1_000_000);
    assert!((0.0..4.0).contains(&end_phase));

    let done_snap = engine.snapshot(1_200_000);
    assert!(!done_snap.in_smooth_transition);
    assert_close(done_snap.tempo_bpm, 130.0, 1e-9);

    let updated_latency = match LatencyCompensationConfig::new(10_000, 0, 0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "更新延迟配置失败：{err}");
            return;
        }
    };
    engine.set_latency_compensation(updated_latency);
    let schedule = engine.schedule_compensated_start(1_200_000);
    assert!(schedule.is_ok());
}

#[test]
fn error_messages_are_chinese_and_reject_invalid_inputs() {
    let errors = [
        LinkSyncError::InvalidTempo(0.0),
        LinkSyncError::InvalidBeat(f64::NAN),
        LinkSyncError::InvalidQuantum(-1.0),
        LinkSyncError::InvalidTtlUs(-10),
        LinkSyncError::InvalidSlewDurationUs(0),
        LinkSyncError::InvalidWindowSize(0),
        LinkSyncError::InvalidClockMeasurement,
        LinkSyncError::EmptyPeerName,
        LinkSyncError::PeerNotFound(PeerId(42)),
        LinkSyncError::EmptyNegotiationCandidates,
        LinkSyncError::InvalidLatencyOffset(3_000_000),
    ];

    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "错误文本必须包含简体中文：{text}"
        );
    }

    assert_eq!(
        TimelineAnchor::new(f64::INFINITY, 0, 120.0),
        Err(LinkSyncError::InvalidBeat(f64::INFINITY))
    );
    assert_eq!(
        TimelineAnchor::new(0.0, 0, 10.0),
        Err(LinkSyncError::InvalidTempo(10.0))
    );
    assert_eq!(
        negotiate_tempo(&[], TempoNegotiationPolicy::WeightedMedian),
        Err(LinkSyncError::EmptyNegotiationCandidates)
    );
    assert_eq!(
        ClockJitterFilter::new(0),
        Err(LinkSyncError::InvalidWindowSize(0))
    );
    assert_eq!(
        LatencyCompensationConfig::new(2_500_000, 0, 0),
        Err(LinkSyncError::InvalidLatencyOffset(2_500_000))
    );
}
