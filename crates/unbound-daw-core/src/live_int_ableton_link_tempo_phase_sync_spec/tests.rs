use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "期望成功但返回错误: {err}");
            loop {}
        }
    }
}

fn make_node(raw: &str) -> LinkNodeId {
    must_ok(LinkNodeId::new(raw))
}

fn make_session(raw: &str) -> LinkSessionId {
    must_ok(LinkSessionId::new(raw))
}

fn make_tempo(bpm: f64) -> TempoBpm {
    must_ok(TempoBpm::new(bpm))
}

fn make_quantum(q: f64) -> Quantum {
    must_ok(Quantum::new(q))
}

fn make_default_engine(node: &str, session: &str, start_us: u64) -> LinkSyncEngine {
    must_ok(LinkSyncEngine::new(
        make_node(node),
        make_session(session),
        "测试设备",
        start_us,
    ))
}

fn make_announce(
    node: &str,
    session: &str,
    tempo_bpm: f64,
    beat_origin: f64,
    time_origin_us: u64,
    revision: u64,
) -> LinkPeerAnnounce {
    let timeline = must_ok(LinkTimeline::new(
        make_tempo(tempo_bpm),
        beat_origin,
        time_origin_us,
    ))
    .with_revision(revision);
    LinkPeerAnnounce {
        node_id: make_node(node),
        display_name: String::from("远端节点"),
        session_id: make_session(session),
        role: LinkDiscoveryRole::Participant,
        protocol_version: LinkProtocolVersion::current(),
        timeline,
        start_stop: LinkStartStopState::new_stopped(make_node(node), time_origin_us),
        rtt_us: 1_200,
    }
}

fn assert_close(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "数值偏差超出容限: actual={actual}, expected={expected}, eps={eps}"
    );
}

#[test]
fn identifier_and_endpoint_validation_works() {
    assert_eq!(LinkNodeId::new(""), Err(LinkSyncError::EmptyNodeId));
    assert!(matches!(
        LinkNodeId::new("bad node!"),
        Err(LinkSyncError::InvalidNodeId(_))
    ));
    assert_eq!(LinkSessionId::new(""), Err(LinkSyncError::EmptySessionId));
    assert!(matches!(
        LinkSessionId::new("中文会话"),
        Err(LinkSyncError::InvalidSessionId(_))
    ));
    assert!(matches!(
        LinkEndpoint::new("127.0.0.1", 0),
        Err(LinkSyncError::InvalidEndpointPort(0))
    ));
    assert!(matches!(
        LinkEndpoint::new("127.0.0.1 bad", 20808),
        Err(LinkSyncError::InvalidEndpointHost(_))
    ));
    let ep = LinkEndpoint::default_multicast();
    assert_eq!(ep.format_addr(), "224.76.78.75:20808");
}

#[test]
fn error_display_messages_are_chinese() {
    let err = LinkSyncError::ClockRegression {
        previous_us: 500,
        observed_us: 400,
    };
    let text = err.to_string();
    assert!(text.contains("单调时钟倒退"));
    assert!(text.contains("500"));
    assert!(text.contains("400"));
    assert!(
        LinkSyncError::StartStopSyncDisabled
            .to_string()
            .contains("启停")
    );
    assert!(LinkSyncError::EngineDisabled.to_string().contains("禁用"));
}

#[test]
fn tempo_quantum_and_phase_offset_math() {
    assert!(matches!(
        TempoBpm::new(19.9),
        Err(LinkSyncError::InvalidTempo(_))
    ));
    assert!(matches!(
        TempoBpm::new(1000.0),
        Err(LinkSyncError::InvalidTempo(_))
    ));
    assert!(matches!(
        TempoBpm::new(f64::NAN),
        Err(LinkSyncError::InvalidTempo(_))
    ));

    let t = make_tempo(120.0);
    assert_close(t.beat_duration_us(), 500_000.0, 1e-6);
    let adjusted = must_ok(t.clamped_adjust(950.0));
    assert_close(adjusted.get(), 999.0, 1e-9);
    assert_close(make_tempo(120.0).ratio_to(make_tempo(60.0)), 2.0, 1e-9);

    assert!(matches!(
        Quantum::new(0.5),
        Err(LinkSyncError::InvalidQuantum(_))
    ));
    assert!(matches!(
        Quantum::new(65.0),
        Err(LinkSyncError::InvalidQuantum(_))
    ));

    let q = make_quantum(4.0);
    let p_neg = must_ok(q.normalize_phase(-0.5));
    assert_close(p_neg.value(), 3.5, 1e-9);
    assert_eq!(must_ok(q.bar_index(7.9)), 1);
    assert_eq!(must_ok(q.bar_index(-0.1)), -1);

    let p = must_ok(PhaseOffset::new(3.0, q));
    assert_close(p.fraction(), 0.75, 1e-9);
    assert_close(must_ok(p.distance_forward_to(1.0)), 2.0, 1e-9);
    assert_close(must_ok(p.signed_error_from(0.5)), -1.5, 1e-9);
    assert!(matches!(
        PhaseOffset::new(4.0, q),
        Err(LinkSyncError::InvalidPhaseOffset { .. })
    ));
}

#[test]
fn timeline_beat_time_mapping_and_rebase_continuity() {
    let tl = must_ok(LinkTimeline::new(make_tempo(120.0), 0.0, 1_000_000));
    assert_close(must_ok(tl.beat_at_time(1_500_000)), 1.0, 1e-9);
    assert_close(must_ok(tl.beat_at_time(2_000_000)), 2.0, 1e-9);
    assert_eq!(must_ok(tl.time_at_beat(4.0)), 3_000_000);
    assert_close(must_ok(tl.beat_at_time(750_000)), -0.5, 1e-9);

    let rebased = must_ok(tl.rebase_at_time(make_tempo(60.0), 2_000_000));
    assert_close(must_ok(rebased.beat_at_time(2_000_000)), 2.0, 1e-9);
    assert_close(must_ok(rebased.beat_at_time(3_000_000)), 3.0, 1e-9);
    assert_eq!(rebased.revision(), tl.revision() + 1);
}

#[test]
fn timeline_alignment_request_force_and_interpolation() {
    let q = make_quantum(4.0);
    let tl = must_ok(LinkTimeline::new(make_tempo(120.0), 1.25, 1_000_000));
    assert_eq!(must_ok(tl.time_at_next_beat(1_000_000)), 1_375_000);
    assert_eq!(must_ok(tl.time_at_next_quantum(1_000_000, q)), 2_375_000);
    assert_eq!(
        must_ok(tl.time_at_next_bar_multiple(1_000_000, q, 2)),
        4_375_000
    );
    assert_eq!(must_ok(tl.time_at_phase(2.0, 1_000_000, q)), 1_375_000);

    let aligned = must_ok(tl.request_beat_at_time(0.0, 1_000_000, q));
    assert_close(
        must_ok(aligned.phase_at_time(1_000_000, q)).value(),
        0.0,
        1e-9,
    );

    let forced = must_ok(tl.force_beat_at_time(8.0, 1_000_000));
    assert_close(must_ok(forced.beat_at_time(1_000_000)), 8.0, 1e-9);

    let other = must_ok(LinkTimeline::new(make_tempo(140.0), 5.25, 1_000_000));
    assert!(!must_ok(tl.is_compatible_with(&other, 1_000_000, 0.01)));
    let mid = must_ok(tl.interpolate_towards(&other, 0.5, 1_000_000));
    assert_close(mid.tempo().get(), 130.0, 1e-9);
    assert_close(must_ok(mid.beat_at_time(1_000_000)), 3.25, 1e-9);
    assert!(matches!(
        tl.interpolate_towards(&other, 1.5, 1_000_000),
        Err(LinkSyncError::InvalidAlpha(_))
    ));
}

#[test]
fn start_stop_state_ordering_and_transitions() {
    let a = make_node("node-a");
    let b = make_node("node-b");
    let s0 = LinkStartStopState::new_stopped(a.clone(), 1_000_000);
    assert_eq!(s0.effective_state_at(1_000_000), TransportState::Stopped);

    let s1 = s0.schedule_transition(true, 2_000_000, a.clone());
    assert_eq!(
        s1.effective_state_at(1_500_000),
        TransportState::PendingStart
    );
    assert_eq!(s1.effective_state_at(2_000_000), TransportState::Playing);

    let s_tie_b = LinkStartStopState::new_playing(b, 2_000_000, s1.revision());
    assert!(s1.is_newer_than(&s_tie_b));

    let (merged, changed) = s_tie_b.merge_with(&s1);
    assert!(changed);
    assert_eq!(merged.changed_by().as_str(), "node-a");

    let s2 = s1.schedule_transition(false, 3_000_000, a);
    assert_eq!(
        s2.effective_state_at(2_500_000),
        TransportState::PendingStop
    );
    assert_eq!(s2.effective_state_at(3_000_000), TransportState::Stopped);
}

#[test]
fn peer_registry_discovery_heartbeat_eviction_and_quality() {
    let mut reg = must_ok(LinkPeerRegistry::new(2));
    let p1 = make_announce("peer-1", "sess-a", 120.0, 0.0, 1_000_000, 1);
    let mut p2 = make_announce("peer-2", "sess-a", 120.0, 0.0, 1_000_000, 1);
    p2.rtt_us = 30_000;

    must_ok(reg.upsert_announce(p1, 1_000_000));
    must_ok(reg.upsert_announce(p2, 1_000_000));
    assert_eq!(reg.alive_count(), 2);
    assert_eq!(reg.median_rtt_us(), 15_600);

    let p3 = make_announce("peer-3", "sess-a", 120.0, 0.0, 1_000_000, 1);
    assert!(matches!(
        reg.upsert_announce(p3, 1_000_000),
        Err(LinkSyncError::PeerLimitExceeded(2))
    ));

    must_ok(reg.record_heartbeat(&make_node("peer-1"), 2_000_000, 1_600, 40));
    must_ok(reg.record_dropped_packet(&make_node("peer-2")));
    let hist = reg.clock_quality_histogram();
    assert_eq!(hist.get("极佳").copied(), Some(1));
    assert_eq!(hist.get("降级").copied(), Some(1));

    let stale = reg.evict_stale_peers(7_000_000, 4_000_000);
    assert_eq!(stale, vec![make_node("peer-1"), make_node("peer-2")]);
    assert_eq!(reg.alive_count(), 0);
    assert_eq!(reg.purge_dead_peers(), 2);
    assert!(reg.is_empty());
}

#[test]
fn session_merger_prefers_peer_count_then_revision_then_id() {
    let mut reg = must_ok(LinkPeerRegistry::new(8));
    must_ok(reg.upsert_announce(
        make_announce("p-remote", "sess-z", 128.0, 2.0, 1_000_000, 5),
        1_000_000,
    ));

    let local = LinkSessionSnapshot {
        session_id: make_session("sess-a"),
        peer_count: 1,
        timeline: must_ok(LinkTimeline::new(make_tempo(120.0), 0.0, 1_000_000)).with_revision(2),
        start_stop: LinkStartStopState::new_stopped(make_node("local"), 1_000_000),
    };
    let remote_more_peers = LinkSessionSnapshot {
        session_id: make_session("sess-z"),
        peer_count: 3,
        timeline: must_ok(LinkTimeline::new(make_tempo(128.0), 2.0, 1_000_000)).with_revision(5),
        start_stop: LinkStartStopState::new_playing(make_node("p-remote"), 1_000_000, 2),
    };

    let receipt = must_ok(LinkSessionMerger::plan_merge(
        &local,
        &remote_more_peers,
        &mut reg,
        1_000_000,
    ));
    assert_eq!(receipt.winning_session, make_session("sess-z"));
    assert_eq!(receipt.absorbed_session, make_session("sess-a"));
    assert_close(receipt.tempo_delta_bpm, 8.0, 1e-9);
    assert_close(receipt.beat_delta, 2.0, 1e-9);
    assert!(receipt.start_stop_updated);

    let same_err = LinkSessionMerger::select_winner(&local, &local);
    assert!(matches!(
        same_err,
        Err(LinkSyncError::SessionMergeConflict(_))
    ));

    let tie_rev_win = LinkSessionSnapshot {
        session_id: make_session("sess-b"),
        peer_count: 1,
        timeline: must_ok(LinkTimeline::new(make_tempo(124.0), 0.0, 1_000_000)).with_revision(9),
        start_stop: LinkStartStopState::new_stopped(make_node("p-rev"), 1_000_000),
    };
    assert!(must_ok(LinkSessionMerger::select_winner(
        &local,
        &tie_rev_win
    )));

    let tie_lex = LinkSessionSnapshot {
        session_id: make_session("sess-0"),
        peer_count: 1,
        timeline: must_ok(LinkTimeline::new(make_tempo(120.0), 0.0, 1_000_000)).with_revision(2),
        start_stop: LinkStartStopState::new_stopped(make_node("p-lex"), 1_000_000),
    };
    assert!(must_ok(LinkSessionMerger::select_winner(&local, &tie_lex)));
}

#[test]
fn monotonic_clock_guard_policies_prevent_regression() {
    let mut strict = MonotonicClockGuard::new(ClockGuardPolicy::StrictReject, 1_000);
    assert_eq!(must_ok(strict.advance(1_500)), 1_500);
    assert!(matches!(
        strict.advance(1_200),
        Err(LinkSyncError::ClockRegression {
            previous_us: 1_500,
            observed_us: 1_200
        })
    ));
    assert_eq!(strict.backward_jump_count(), 1);
    assert_eq!(strict.max_backward_jump_us(), 300);

    let mut clamp = MonotonicClockGuard::new(ClockGuardPolicy::ClampMonotonic, 2_000);
    assert_eq!(must_ok(clamp.advance(2_500)), 2_500);
    assert_eq!(must_ok(clamp.advance(2_100)), 2_500);
    assert_eq!(clamp.backward_jump_count(), 1);

    let mut smooth = MonotonicClockGuard::new(ClockGuardPolicy::SmoothVirtualOffset, 5_000);
    assert_eq!(must_ok(smooth.advance(6_000)), 6_000);
    assert_eq!(must_ok(smooth.advance(5_500)), 6_000);
    assert_eq!(smooth.virtual_offset_us(), 500);
    assert_eq!(must_ok(smooth.advance(6_000)), 6_500);
    assert!(smooth.estimate_drift_ppm() > 0.0);

    smooth.reset_to(10_000);
    assert_eq!(smooth.virtual_offset_us(), 0);
    assert_eq!(smooth.last_monotonic_us(), 10_000);
}

#[test]
fn latency_compensator_and_quantum_crossings() {
    let offset = must_ok(LatencyOffsetMicros::new(2_500));
    assert_close(offset.as_millis_f64(), 2.5, 1e-9);
    assert!(matches!(
        LatencyOffsetMicros::new(600_000),
        Err(LinkSyncError::InvalidLatencyOffset(_))
    ));

    let comp = must_ok(LatencyCompensator::new(offset, 48_000, 256, 1_500));
    assert_eq!(comp.total_compensation_us(), 4_000);
    let audible = must_ok(comp.callback_to_audible_time_us(100_000));
    assert_eq!(audible, 104_000);
    assert_eq!(must_ok(comp.audible_to_callback_time_us(audible)), 100_000);

    let tl = must_ok(LinkTimeline::new(make_tempo(120.0), 0.0, 1_000_000));
    let q = make_quantum(4.0);
    let crossings = must_ok(comp.detect_quantum_crossings(&tl, q, 2_992_000, 512));
    assert_eq!(crossings.len(), 1);
    assert_eq!(crossings[0].bar_index, 1);
    assert_eq!(crossings[0].beat_index, 4);
    assert_eq!(crossings[0].event_time_us, 3_000_000);
}

#[test]
fn wire_frame_codec_roundtrip_and_checksum_guard() {
    let msg = LinkWireMessage {
        version: LinkProtocolVersion::current(),
        kind: LinkWireKind::TimelineUpdate,
        sender: make_node("studio-a"),
        session_id: make_session("jam-2027"),
        timestamp_us: 4_500_000,
        tempo_bpm: 128.5,
        beat_origin: 12.25,
        quantum: 4.0,
        is_playing: true,
        revision: 42,
    };
    let frame = must_ok(LinkFrameCodec::encode(&msg));
    let decoded = must_ok(LinkFrameCodec::decode(&frame));
    assert_eq!(decoded, msg);

    let tampered = frame.replace("128.500000", "129.000000");
    assert!(matches!(
        LinkFrameCodec::decode(&tampered),
        Err(LinkSyncError::WireChecksumMismatch { .. })
    ));
    assert!(matches!(
        LinkFrameCodec::decode("BAD|FRAME"),
        Err(LinkSyncError::MalformedWireFrame(_))
    ));
}

#[test]
fn engine_end_to_end_sync_lifecycle_and_diagnostics() {
    let mut engine = make_default_engine("daw-main", "sess-main", 1_000_000);
    assert!(matches!(
        engine.set_tempo(make_tempo(125.0), 1_000_000),
        Err(LinkSyncError::EngineDisabled)
    ));

    must_ok(engine.enable(1_000_000));
    must_ok(engine.set_tempo(make_tempo(125.0), 1_200_000));
    engine.set_quantum(make_quantum(4.0));
    engine.set_latency_offset(must_ok(LatencyOffsetMicros::new(2_000)));
    must_ok(engine.request_beat_at_time(2.0, 1_500_000));
    must_ok(engine.force_beat_at_time(4.0, 1_600_000));

    let start_at = must_ok(engine.request_play(1_700_000, QuantizeAlignmentMode::NextQuantum));
    assert!(start_at >= 1_700_000);
    assert_eq!(
        engine.start_stop_state().effective_state_at(1_700_000),
        TransportState::PendingStart
    );

    let remote_same = make_announce("daw-sub", "sess-main", 125.0, 4.0, 1_600_000, 3);
    let no_merge = must_ok(engine.ingest_peer_announce(remote_same, 1_800_000));
    assert!(no_merge.is_none());

    let remote_other = make_announce("daw-ext", "sess-000", 132.0, 8.0, 1_900_000, 9);
    let merged = must_ok(engine.ingest_peer_announce(remote_other, 1_900_000));
    let receipt = must_ok(merged.ok_or("期望触发会话合并"));
    assert_eq!(receipt.winning_session, make_session("sess-main"));
    assert_eq!(receipt.absorbed_session, make_session("sess-000"));
    assert_eq!(engine.session_id(), &make_session("sess-main"));
    assert_close(engine.timeline().tempo().get(), 125.0, 1e-9);

    let slice = must_ok(engine.capture_audio_slice(2_000_000, 256));
    assert_eq!(slice.sample_rate_hz, 48_000);
    assert_eq!(slice.frame_count, 256);
    assert!(slice.end_beat > slice.start_beat);

    let wire = engine.build_alive_wire_message(2_100_000);
    let encoded = must_ok(LinkFrameCodec::encode(&wire));
    assert!(LinkFrameCodec::decode(&encoded).is_ok());

    let snap_id = must_ok(engine.record_snapshot(2_200_000));
    assert_eq!(snap_id, 1);

    let tick_report = must_ok(engine.tick(8_000_000));
    assert!(tick_report.heartbeat_due);
    assert_eq!(tick_report.timed_out_peers.len(), 2);

    let diag = engine.diagnostics();
    assert!(diag.enabled);
    assert_eq!(diag.snapshot_count, 1);
    assert_eq!(diag.alive_peer_count, 0);
    assert!(diag.event_count >= 6);

    must_ok(engine.disable(8_100_000));
    assert!(!engine.is_enabled());
}

#[test]
fn engine_rejects_disabled_start_stop_sync_and_bad_protocol_version() {
    let mut engine = make_default_engine("daw-iso", "sess-iso", 0);
    must_ok(engine.enable(100));
    engine.set_start_stop_sync_enabled(false);
    assert!(matches!(
        engine.request_play(200, QuantizeAlignmentMode::Immediate),
        Err(LinkSyncError::StartStopSyncDisabled)
    ));
    assert!(matches!(
        engine.request_stop(200, QuantizeAlignmentMode::Immediate),
        Err(LinkSyncError::StartStopSyncDisabled)
    ));
    let incoming = LinkStartStopState::new_playing(make_node("peer-x"), 200, 5);
    assert!(matches!(
        engine.ingest_start_stop_update(incoming, 250),
        Err(LinkSyncError::StartStopSyncDisabled)
    ));

    let mut bad_ver = make_announce("peer-old", "sess-iso", 120.0, 0.0, 200, 1);
    bad_ver.protocol_version = must_ok(LinkProtocolVersion::new(2, 0));
    assert!(matches!(
        engine.ingest_peer_announce(bad_ver, 300),
        Err(LinkSyncError::InvalidProtocolVersion { major: 2, minor: 0 })
    ));
}
