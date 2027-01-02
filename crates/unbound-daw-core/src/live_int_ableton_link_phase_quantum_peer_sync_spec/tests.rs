use super::{
    BeatPosition, ClockEstimator, ClockFilterMode, ClockHealth, ClockSample, LinkEventKind,
    LinkFrame, LinkMessageKind, LinkProtocolSpec, LinkSessionConfig, LinkSessionCoordinator,
    LinkSyncError, LinkTimeline, Micros, PeerCapabilities, PeerHealth, PeerId, PeerRegistry,
    PeerRole, PeerSnapshot, Quantum, SessionId, StartStopCommandKind, StartStopCoordinator,
    StartStopPolicy, SyncLockState, TempoBpm, TimelineId, TransportState,
};

fn pid(v: u64) -> PeerId {
    match PeerId::new(v) {
        Ok(id) => id,
        Err(_) => loop {
            if let Ok(id) = PeerId::new(1) {
                return id;
            }
        },
    }
}

fn sid(v: u64) -> SessionId {
    match SessionId::new(v) {
        Ok(id) => id,
        Err(_) => loop {
            if let Ok(id) = SessionId::new(1) {
                return id;
            }
        },
    }
}

fn bpm(v: f64) -> TempoBpm {
    match TempoBpm::new(v) {
        Ok(t) => t,
        Err(_) => TempoBpm::default_bpm(),
    }
}

fn qtm(v: f64) -> Quantum {
    match Quantum::new(v) {
        Ok(q) => q,
        Err(_) => Quantum::default_quantum(),
    }
}

fn beat(v: f64) -> BeatPosition {
    match BeatPosition::new(v) {
        Ok(b) => b,
        Err(_) => BeatPosition::zero(),
    }
}

fn make_session(local_id: u64, session_id: u64) -> Result<LinkSessionCoordinator, LinkSyncError> {
    let cfg = LinkSessionConfig::studio_default(pid(local_id), "主控工作站", sid(session_id));
    LinkSessionCoordinator::new(cfg, Micros::new(1_000_000))
}

#[test]
fn test_identifiers_and_micros_validation() {
    assert_eq!(PeerId::new(0), Err(LinkSyncError::InvalidPeerId));
    assert_eq!(SessionId::new(0), Err(LinkSyncError::InvalidSessionId));
    let p = PeerId::new(0x1A2B);
    assert!(p.is_ok());
    if let Ok(id) = p {
        assert_eq!(id.raw(), 0x1A2B);
        assert!(format!("{id}").starts_with("peer-"));
    }
    let s = SessionId::new(0x55AA);
    assert!(s.is_ok());
    if let Ok(id) = s {
        assert_eq!(id.raw(), 0x55AA);
        assert!(format!("{id}").starts_with("session-"));
    }
    let tid = TimelineId::new(9);
    assert_eq!(tid.raw(), 9);
    let m1 = Micros::new(1000);
    let m2 = m1.saturating_add(500);
    assert_eq!(m2.raw(), 1500);
    assert_eq!(m2.saturating_sub(m1), 500);
    assert_eq!(m1.shift(-200).raw(), 800);
    assert_eq!(format!("{m1}"), "1000us");
}

#[test]
fn test_tempo_quantum_and_beat_math() {
    assert!(TempoBpm::new(19.9).is_err());
    assert!(TempoBpm::new(999.1).is_err());
    assert!(TempoBpm::new(f64::NAN).is_err());
    let t120 = bpm(120.0);
    assert!((t120.micros_per_beat() - 500_000.0).abs() < 1e-6);
    assert!((t120.beats_per_micro() - 2e-6).abs() < 1e-12);
    assert!((t120.delta_percent(bpm(132.0)) - 10.0).abs() < 1e-6);
    assert!(format!("{t120}").contains("BPM"));

    assert!(Quantum::new(0.5).is_err());
    assert!(Quantum::new(65.0).is_err());
    assert!(Quantum::new(f64::INFINITY).is_err());
    let q4 = qtm(4.0);
    assert!(q4.is_integer());
    assert!(q4.is_power_of_two());
    let q3 = qtm(3.0);
    assert!(q3.is_integer());
    assert!(!q3.is_power_of_two());
    let q25 = qtm(2.5);
    assert!(!q25.is_integer());
    assert!(!q25.is_power_of_two());
    assert!(format!("{q4}").contains("4.00q"));

    assert!(BeatPosition::new(-0.1).is_err());
    assert!(BeatPosition::new(f64::NAN).is_err());
    let b = beat(5.25);
    assert!((b.phase_in_quantum(q4) - 1.25).abs() < 1e-9);
    assert!((b.floor_quantum(q4).value() - 4.0).abs() < 1e-9);
    assert!((b.ceil_quantum(q4).value() - 8.0).abs() < 1e-9);
    assert!((b.distance_to_next_quantum(q4) - 2.75).abs() < 1e-9);
    let aligned = beat(8.0);
    assert!((aligned.phase_in_quantum(q4)).abs() < 1e-9);
    assert!((aligned.ceil_quantum(q4).value() - 8.0).abs() < 1e-9);
    assert!((aligned.distance_to_next_quantum(q4)).abs() < 1e-9);
    assert!(format!("{b}").contains("5.2500b"));
}

#[test]
fn test_transport_state_transitions() {
    assert_eq!(TransportState::Stopped.label_zh(), "已停止");
    assert_eq!(TransportState::ArmedStart.label_zh(), "待量子启动");
    assert_eq!(TransportState::Playing.label_zh(), "播放中");
    assert_eq!(TransportState::ArmedStop.label_zh(), "待量子停止");
    assert!(!TransportState::Stopped.is_active());
    assert!(!TransportState::ArmedStart.is_active());
    assert!(TransportState::Playing.is_active());
    assert!(TransportState::ArmedStop.is_active());

    assert!(
        TransportState::Stopped
            .transition(TransportState::ArmedStart)
            .is_ok()
    );
    assert!(
        TransportState::ArmedStart
            .transition(TransportState::Playing)
            .is_ok()
    );
    assert!(
        TransportState::Playing
            .transition(TransportState::ArmedStop)
            .is_ok()
    );
    assert!(
        TransportState::ArmedStop
            .transition(TransportState::Stopped)
            .is_ok()
    );
    assert!(
        TransportState::Playing
            .transition(TransportState::Stopped)
            .is_ok()
    );
    assert!(
        TransportState::Stopped
            .transition(TransportState::Playing)
            .is_ok()
    );
    assert!(
        TransportState::Stopped
            .transition(TransportState::ArmedStop)
            .is_err()
    );
    assert!(
        TransportState::Playing
            .transition(TransportState::ArmedStart)
            .is_err()
    );
}

#[test]
fn test_protocol_presets_and_validation() {
    let lan = LinkProtocolSpec::studio_lan();
    assert!(lan.validate().is_ok());
    assert!(lan.max_payload_bytes() > 1000);
    assert!(lan.peer_timeout_us() > lan.suspect_threshold_us());

    let stage = LinkProtocolSpec::live_stage();
    assert!(stage.validate().is_ok());
    assert!(stage.sync_tolerance_us < lan.sync_tolerance_us);

    let wifi = LinkProtocolSpec::mobile_wifi();
    assert!(wifi.validate().is_ok());
    assert!(wifi.peer_timeout_ms > lan.peer_timeout_ms);

    let mut bad = lan.clone();
    bad.version = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.multicast_port = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.ttl_hops = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.max_packet_bytes = 32;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.heartbeat_interval_ms = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.discovery_interval_ms = 100;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.peer_timeout_ms = 400;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.sync_tolerance_us = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.phase_tolerance_beats = 1.2;
    assert!(bad.validate().is_err());

    let mut bad = lan.clone();
    bad.max_peers = 0;
    assert!(bad.validate().is_err());

    let mut bad = lan;
    bad.max_tempo_delta_percent = -5.0;
    assert!(bad.validate().is_err());
}

#[test]
fn test_clock_sample_and_estimator_modes() {
    assert!(
        ClockSample::new(
            Micros::new(200),
            Micros::new(250),
            Micros::new(260),
            Micros::new(100),
        )
        .is_err()
    );
    assert!(
        ClockSample::new(
            Micros::new(100),
            Micros::new(250),
            Micros::new(200),
            Micros::new(300),
        )
        .is_err()
    );

    assert!(ClockEstimator::new(ClockFilterMode::MedianWindow, 0).is_err());
    assert!(ClockEstimator::new(ClockFilterMode::MedianWindow, 200).is_err());

    let modes = [
        ClockFilterMode::MedianWindow,
        ClockFilterMode::MinRtt,
        ClockFilterMode::WeightedRtt,
    ];
    for mode in modes {
        let est_res = ClockEstimator::new(mode, 4);
        assert!(est_res.is_ok());
        if let Ok(mut est) = est_res {
            assert_eq!(est.mode(), mode);
            assert!(est.current().is_none());
            for i in 0..5_i64 {
                let t0 = 1_000_000 + i * 200_000;
                let sample = ClockSample::new(
                    Micros::new(t0),
                    Micros::new(t0 + 5_000 + 2_000),
                    Micros::new(t0 + 5_000 + 3_000),
                    Micros::new(t0 + 5_000),
                );
                assert!(sample.is_ok());
                if let Ok(s) = sample {
                    let result = est.push_sample(s);
                    assert!(result.sample_count <= 4);
                    assert!(result.confidence > 0.0);
                    assert_eq!(result.offset_us, 5_000);
                }
            }
            assert_eq!(est.sample_count(), 4);
            let cur = est.current();
            assert!(cur.is_some());
            if let Some(c) = cur {
                assert_eq!(c.health, ClockHealth::Locked);
                assert_eq!(c.health.label_zh(), "已锁定");
            }
            let rt = est.remote_to_local(Micros::new(15_000));
            let lt = est.local_to_remote(Micros::new(10_000));
            assert_eq!(rt, Some(Micros::new(10_000)));
            assert_eq!(lt, Some(Micros::new(15_000)));
        }
    }
    assert_eq!(ClockHealth::Uninitialized.label_zh(), "未初始化");
    assert_eq!(ClockHealth::Converging.label_zh(), "收敛中");
    assert_eq!(ClockHealth::Jittery.label_zh(), "抖动偏大");
}

#[test]
fn test_timeline_mapping_and_conflict_resolution() {
    let t0 = Micros::new(10_000_000);
    let tl = LinkTimeline::new(TimelineId::new(1), bpm(120.0), beat(0.0), t0, pid(10));
    let t_plus_1s = t0.saturating_add(1_000_000);
    assert!((tl.beat_at_time(t_plus_1s) - 2.0).abs() < 1e-6);
    assert_eq!(tl.time_at_beat(beat(4.0)), t0.saturating_add(2_000_000));
    assert!((tl.phase_at_time(t_plus_1s, qtm(4.0)) - 2.0).abs() < 1e-6);

    let next_q = tl.next_quantum_beat(t_plus_1s, qtm(4.0));
    assert!(next_q.is_ok());
    if let Ok(nq) = next_q {
        assert!((nq.value() - 4.0).abs() < 1e-6);
    }
    let next_qt = tl.time_at_next_quantum(t_plus_1s, qtm(4.0));
    assert_eq!(next_qt, Ok(t0.saturating_add(2_000_000)));

    let too_fast = tl.with_tempo(bpm(200.0), t_plus_1s, pid(11), 25.0);
    assert!(too_fast.is_err());

    let faster = tl.with_tempo(bpm(132.0), t_plus_1s, pid(11), 25.0);
    assert!(faster.is_ok());
    if let Ok(f_tl) = faster {
        assert_eq!(f_tl.revision, 2);
        assert!((f_tl.beat_at_time(t_plus_1s) - 2.0).abs() < 1e-6);
        let merged = LinkTimeline::resolve_conflict(&tl, &f_tl);
        assert_eq!(merged.revision, 2);
        assert_eq!(merged.updated_by, pid(11));

        let same_rev_higher_peer = LinkTimeline {
            updated_by: pid(99),
            ..f_tl.clone()
        };
        let tie_winner = LinkTimeline::resolve_conflict(&f_tl, &same_rev_higher_peer);
        assert_eq!(tie_winner.updated_by, pid(99));
    }

    let req = tl.request_beat_at_time(beat(0.0), t_plus_1s, qtm(4.0), pid(12));
    assert!(req.is_ok());
    if let Ok(r) = req {
        assert!((r.phase_at_time(t_plus_1s, qtm(4.0))).abs() < 1e-6);
        let err = tl.phase_error_against(&r, t_plus_1s, qtm(4.0));
        assert!(err.abs() > 1.9);
    }

    let start_tl = tl.request_beat_at_start_playing_time(beat(0.0), t_plus_1s, qtm(4.0), pid(13));
    assert!(start_tl.is_ok());
    if let Ok(stl) = start_tl {
        assert_eq!(stl.time_origin_us, t0.saturating_add(2_000_000));
        assert!((stl.beat_origin.value()).abs() < 1e-6);
    }
}

#[test]
fn test_peer_registry_health_and_anchor_election() {
    let mut proto = LinkProtocolSpec::studio_lan();
    proto.max_peers = 3;
    let mut reg = PeerRegistry::new(sid(42), &proto);
    assert!(reg.is_empty());
    assert!(reg.elect_anchor().is_err());
    assert!(reg.median_rtt_us().is_none());

    let p1 = PeerSnapshot {
        id: pid(1),
        label: "鼓机节点".to_string(),
        session_id: sid(42),
        role: PeerRole::Follower,
        health: PeerHealth::Online,
        last_seen_us: Micros::new(1_000_000),
        joined_at_us: Micros::new(1_000_000),
        capabilities: PeerCapabilities::minimal_follower(),
        timeline_revision: 1,
        transport_state: TransportState::Stopped,
        clock_offset_us: 0,
        rtt_us: 2000,
        jitter_us: 300.0,
        drift_ppm: 0.0,
        reported_beat: 0.0,
    };
    let p2 = PeerSnapshot {
        id: pid(2),
        label: "合成器主控".to_string(),
        role: PeerRole::SessionAnchor,
        capabilities: PeerCapabilities::full_featured(),
        rtt_us: 1500,
        ..p1.clone()
    };
    let wrong_session = PeerSnapshot {
        id: pid(3),
        session_id: sid(99),
        ..p1.clone()
    };

    assert!(reg.upsert(wrong_session).is_err());
    assert_eq!(reg.upsert(p1), Ok(true));
    assert_eq!(reg.upsert(p2), Ok(true));
    assert_eq!(reg.len(), 2);
    assert_eq!(reg.participating_count(), 2);
    assert_eq!(reg.participating_ids().len(), 2);
    assert_eq!(reg.elect_anchor(), Ok(pid(2)));
    assert!(reg.median_rtt_us().is_some());
    assert!(reg.worst_jitter_us() > 0.0);

    let p3 = PeerSnapshot {
        id: pid(3),
        label: "观察端".to_string(),
        role: PeerRole::Observer,
        session_id: sid(42),
        health: PeerHealth::Online,
        last_seen_us: Micros::new(1_000_000),
        joined_at_us: Micros::new(1_000_000),
        capabilities: PeerCapabilities::minimal_follower(),
        timeline_revision: 1,
        transport_state: TransportState::Playing,
        clock_offset_us: 0,
        rtt_us: 3000,
        jitter_us: 400.0,
        drift_ppm: 0.0,
        reported_beat: 0.0,
    };
    assert!(p3.is_playing());
    assert_eq!(reg.upsert(p3), Ok(true));

    let p4 = PeerSnapshot {
        id: pid(4),
        label: "超限节点".to_string(),
        session_id: sid(42),
        role: PeerRole::Follower,
        health: PeerHealth::Online,
        last_seen_us: Micros::new(1_000_000),
        joined_at_us: Micros::new(1_000_000),
        capabilities: PeerCapabilities::minimal_follower(),
        timeline_revision: 1,
        transport_state: TransportState::Stopped,
        clock_offset_us: 0,
        rtt_us: 1000,
        jitter_us: 100.0,
        drift_ppm: 0.0,
        reported_beat: 0.0,
    };
    assert!(reg.upsert(p4).is_err());

    assert!(reg.heartbeat(pid(2), Micros::new(4_500_000)).is_ok());
    assert!(reg.heartbeat(pid(888), Micros::new(4_500_000)).is_err());
    let expired = reg.sweep_expired(Micros::new(6_500_000));
    assert!(expired.contains(&pid(1)));
    assert!(expired.contains(&pid(3)));
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.get(pid(2)).map(|p| p.role.label_zh()), Some("会话锚点"));
    assert_eq!(PeerRole::Observer.label_zh(), "观察节点");
    assert_eq!(PeerRole::TempoLeader.label_zh(), "速度主控");
    assert_eq!(PeerRole::Follower.label_zh(), "从属节点");
    assert_eq!(PeerHealth::Suspect.label_zh(), "疑似失联");
    assert_eq!(PeerHealth::Degraded.label_zh(), "降级");
    assert_eq!(PeerHealth::Expired.label_zh(), "已超时");
    assert_eq!(PeerHealth::Online.label_zh(), "在线");
}

#[test]
fn test_start_stop_coordinator_quorum_and_debounce() {
    let mut policy = StartStopPolicy::default_policy();
    policy.min_ack_ratio = 0.6;
    policy.debounce_us = 20_000;
    let coord_res = StartStopCoordinator::new(policy);
    assert!(coord_res.is_ok());
    if let Ok(mut coord) = coord_res {
        let obs = coord.issue(
            pid(9),
            PeerRole::Observer,
            StartStopCommandKind::StartAtQuantum,
            beat(4.0),
            Micros::new(2_000_000),
            Micros::new(1_000_000),
        );
        assert_eq!(obs, Err(LinkSyncError::ObserverCannotTrigger));

        let cmd1 = coord.issue(
            pid(1),
            PeerRole::TempoLeader,
            StartStopCommandKind::StartAtQuantum,
            beat(4.0),
            Micros::new(2_000_000),
            Micros::new(1_000_000),
        );
        assert!(cmd1.is_ok());
        if let Ok(c) = cmd1 {
            assert_eq!(c.kind.label_zh(), "量子对齐启动");
            assert!(c.kind.is_start());
            assert!(c.kind.is_quantum_aligned());
            assert!(!c.kind.is_stop());
            let deb = coord.issue(
                pid(1),
                PeerRole::TempoLeader,
                StartStopCommandKind::StopAtQuantum,
                beat(8.0),
                Micros::new(4_000_000),
                Micros::new(1_005_000),
            );
            assert!(matches!(deb, Err(LinkSyncError::CommandDebounced(_))));

            assert_eq!(coord.has_quorum(c.id, 3), Ok(false));
            assert_eq!(coord.acknowledge(c.id, pid(2)), Ok(true));
            assert_eq!(coord.has_quorum(c.id, 3), Ok(true));
            let ready = coord.drain_ready(Micros::new(2_000_000), 3);
            assert_eq!(ready.len(), 1);
            assert!(ready[0].committed);
            assert_eq!(coord.committed_count(), 1);
        }

        let too_far = coord.issue(
            pid(1),
            PeerRole::TempoLeader,
            StartStopCommandKind::StartImmediate,
            beat(10.0),
            Micros::new(50_000_000),
            Micros::new(3_000_000),
        );
        assert!(matches!(
            too_far,
            Err(LinkSyncError::CommandHorizonExceeded(_))
        ));

        let cmd2 = coord.issue(
            pid(1),
            PeerRole::TempoLeader,
            StartStopCommandKind::ResyncPhase,
            beat(12.0),
            Micros::new(4_000_000),
            Micros::new(3_000_000),
        );
        assert!(cmd2.is_ok());
        if let Ok(c2) = cmd2 {
            assert_eq!(coord.pending_commands().len(), 1);
            assert_eq!(c2.kind.label_zh(), "相位重同步");
            let purged = coord.purge_expired(Micros::new(10_000_000), 1_000_000);
            assert_eq!(purged, 1);
            assert_eq!(coord.pending_count(), 0);
        }
    }
    assert_eq!(StartStopCommandKind::StartImmediate.label_zh(), "立即启动");
    assert_eq!(StartStopCommandKind::StopImmediate.label_zh(), "立即停止");
    assert_eq!(
        StartStopCommandKind::StopAtQuantum.label_zh(),
        "量子对齐停止"
    );
}

#[test]
fn test_frame_codec_roundtrip_and_errors() {
    let frame = LinkFrame {
        version: 2,
        kind: LinkMessageKind::TimelineUpdate,
        session_id: sid(7),
        sender_id: pid(101),
        sequence: 42,
        timestamp_us: Micros::new(123_456),
        payload: vec![1, 2, 3, 4, 5],
    };
    let encoded = frame.encode(1400);
    assert!(encoded.is_ok());
    if let Ok(mut bytes) = encoded {
        assert_eq!(bytes.len(), frame.encoded_len());
        let decoded = LinkFrame::decode(&bytes, 2);
        assert_eq!(decoded, Ok(frame.clone()));

        bytes[10] ^= 0xFF;
        assert!(matches!(
            LinkFrame::decode(&bytes, 2),
            Err(LinkSyncError::ChecksumMismatch { .. })
        ));
    }
    assert!(LinkFrame::decode(&[0u8; 10], 2).is_err());
    assert_eq!(LinkMessageKind::Alive.label_zh(), "节点保活");
    assert_eq!(LinkMessageKind::Response.label_zh(), "响应报文");
    assert_eq!(LinkMessageKind::ByeBye.label_zh(), "节点离开");
    assert_eq!(LinkMessageKind::StartStopState.label_zh(), "起停状态同步");
    assert_eq!(LinkMessageKind::QuantumHint.label_zh(), "量子拍提示");
    assert!(LinkMessageKind::from_byte(99).is_err());
}

#[test]
fn test_full_session_coordinator_workflow() {
    let session_res = make_session(1, 777);
    assert!(session_res.is_ok());
    if let Ok(mut session) = session_res {
        assert_eq!(session.local_peer_id(), pid(1));
        assert_eq!(session.local_label(), "主控工作站");
        assert_eq!(session.session_id(), sid(777));
        assert_eq!(session.protocol().version, 2);
        assert_eq!(session.transport_state(), TransportState::Stopped);
        assert!(session.registry().is_empty());

        session.set_quantum(qtm(4.0), Micros::new(1_000_000));
        assert_eq!(session.quantum(), qtm(4.0));
        assert!(
            session
                .propose_tempo(bpm(128.0), Micros::new(1_000_000), pid(1))
                .is_ok()
        );
        assert!(
            session
                .request_beat_at_time(beat(0.0), Micros::new(1_000_000), pid(1))
                .is_ok()
        );
        session.force_beat_at_time(beat(0.0), Micros::new(1_000_000), pid(1));

        assert_eq!(
            session.register_peer(
                pid(2),
                "贝斯轨节点",
                PeerRole::Follower,
                PeerCapabilities::full_featured(),
                Micros::new(1_000_000),
            ),
            Ok(true)
        );
        assert_eq!(
            session.register_peer(
                pid(3),
                "鼓组轨节点",
                PeerRole::TempoLeader,
                PeerCapabilities::full_featured(),
                Micros::new(1_000_000),
            ),
            Ok(true)
        );

        let sample = ClockSample::new(
            Micros::new(1_100_000),
            Micros::new(1_102_000),
            Micros::new(1_102_500),
            Micros::new(1_104_000),
        );
        assert!(sample.is_ok());
        if let Ok(s) = sample {
            assert!(
                session
                    .record_peer_clock_sample(pid(2), s, 0.213, TransportState::Stopped, 3)
                    .is_ok()
            );
            assert!(
                session
                    .record_peer_clock_sample(pid(3), s, 0.213, TransportState::Stopped, 3)
                    .is_ok()
            );
        }

        let report = session.evaluate_session_alignment(Micros::new(1_100_000));
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert_eq!(r.lock_state, SyncLockState::PhaseLocked);
            assert_eq!(r.aligned_count, 2);
            assert_eq!(r.drifted_count, 0);
        }

        let summary = session.format_report_summary(Micros::new(1_100_000));
        assert!(summary.is_ok());
        if let Ok(text) = summary {
            assert!(text.contains("相位已锁定"));
        }

        let cmd = session.trigger_start(
            pid(1),
            PeerRole::SessionAnchor,
            true,
            Micros::new(1_200_000),
        );
        assert!(cmd.is_ok());
        if let Ok(c) = cmd {
            assert_eq!(session.transport_state(), TransportState::ArmedStart);
            assert!(session.acknowledge_command(c.id, pid(2)).is_ok());
            assert_eq!(session.command_has_quorum(c.id), Ok(true));
            let committed = session.advance_to_time(c.target_time_us);
            assert_eq!(committed.len(), 1);
            assert_eq!(session.transport_state(), TransportState::Playing);
        }

        let stop_cmd = session.trigger_stop(
            pid(1),
            PeerRole::SessionAnchor,
            true,
            Micros::new(1_500_000),
        );
        assert!(stop_cmd.is_ok());
        if let Ok(sc) = stop_cmd {
            assert_eq!(session.transport_state(), TransportState::ArmedStop);
            assert!(session.cancel_command(sc.id).is_ok());
        }

        let bye = LinkFrame {
            version: 2,
            kind: LinkMessageKind::ByeBye,
            session_id: sid(777),
            sender_id: pid(3),
            sequence: 9,
            timestamp_us: Micros::new(2_000_000),
            payload: Vec::new(),
        };
        if let Ok(bytes) = bye.encode(1400) {
            assert!(session.ingest_frame(&bytes, Micros::new(2_000_000)).is_ok());
        }
        assert!(session.heartbeat(pid(2), Micros::new(2_000_000)).is_ok());
        assert!(
            session
                .ingest_frame(&[1, 2, 3], Micros::new(2_100_000))
                .is_err()
        );

        let m = session.metrics();
        assert_eq!(m.active_peers, 1);
        assert_eq!(m.committed_commands, 1);
        assert_eq!(m.rejected_frames_total, 1);
        assert!(
            session
                .events()
                .iter()
                .any(|e| e.kind == LinkEventKind::PeerLeft)
        );
        assert_eq!(LinkEventKind::PeerJoined.label_zh(), "节点加入");
        assert_eq!(LinkEventKind::PeerExpired.label_zh(), "节点超时");
        assert_eq!(LinkEventKind::TimelineUpdated.label_zh(), "时间线更新");
        assert_eq!(LinkEventKind::QuantumChanged.label_zh(), "量子变更");
        assert_eq!(LinkEventKind::CommandIssued.label_zh(), "起停指令下发");
        assert_eq!(LinkEventKind::CommandCommitted.label_zh(), "起停指令提交");
        assert_eq!(LinkEventKind::FrameRejected.label_zh(), "报文被拒绝");

        let expired = session.sweep_expired_peers(Micros::new(10_000_000));
        assert_eq!(expired, vec![pid(2)]);
        assert_eq!(session.metrics().lock_state, SyncLockState::Unlocked);
        session.clear_events();
        assert!(session.events().is_empty());
    }
}
