use super::*;

fn make_timeline(bpm: f64, beat_origin: f64, time_origin_us: i64) -> LinkTimeline {
    LinkTimeline {
        tempo_bpm: bpm,
        beat_origin,
        time_origin_us,
    }
}

fn make_peer(
    peer_id: u64,
    bpm: f64,
    beat_origin: f64,
    quantum: f64,
    rtt_us: u64,
    last_seen_us: i64,
) -> LinkPeerSnapshot {
    LinkPeerSnapshot {
        peer_id,
        display_name: format!("设备-{peer_id}"),
        timeline: make_timeline(bpm, beat_origin, 0),
        quantum,
        rtt_us,
        clock_offset_us: 0,
        last_seen_us,
        is_playing: true,
    }
}

#[test]
fn timeline_beat_time_and_quantum_boundary_roundtrip() {
    let policy = LinkSessionPolicy::default();
    let tl = match LinkTimeline::new(120.0, 0.0, 0, &policy) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let beat_at_1s = tl.beat_at_time(1_000_000);
    assert!((beat_at_1s - 2.0).abs() < 1e-9);
    let time_at_4 = match tl.time_at_beat(4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(time_at_4, 2_000_000);
    let next_boundary_us = match tl.next_quantum_boundary_time_us(1_250_000, 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(next_boundary_us, 2_000_000);
    let rem = match tl.beats_to_next_quantum(2.5, 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((rem - 1.5).abs() < 1e-9);
}

#[test]
fn signed_phase_delta_wraps_across_quantum_seam() {
    let d1 = match signed_phase_delta(3.9, 0.1, 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((d1 - 0.2).abs() < 1e-9);

    let d2 = match signed_phase_delta(0.1, 3.9, 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((d2 + 0.2).abs() < 1e-9);

    let mean = match compute_circular_mean_phase(&[(3.9, 1.0), (0.1, 1.0)], 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(mean < 1e-6 || (4.0 - mean) < 1e-6);
}

#[test]
fn policy_validation_rejects_invalid_bounds_in_chinese() {
    let mut bad = LinkSessionPolicy::default();
    bad.min_bpm = 200.0;
    bad.max_bpm = 100.0;
    let err = match validate_policy(&bad) {
        Ok(()) => return assert!(false),
        Err(e) => e,
    };
    assert!(err.to_string().contains("速度上下界"));

    let mut bad_pct = LinkSessionPolicy::default();
    bad_pct.max_tempo_correction_pct = 50.0;
    let err2 = match validate_policy(&bad_pct) {
        Ok(()) => return assert!(false),
        Err(e) => e,
    };
    assert!(err2.to_string().contains("修正百分比"));
}

#[test]
fn registry_holds_local_when_no_active_peers() {
    let policy = LinkSessionPolicy::default();
    let reg = match LinkSessionRegistry::new(policy, make_timeline(120.0, 1.0, 0), 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let decision = match reg.plan_alignment(500_000) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(decision.mode, LinkSyncMode::HoldLocal);
    assert_eq!(decision.active_peer_count, 0);
    assert_eq!(decision.mode.label_zh(), "保持本地节拍");

    let start_plan = match reg.plan_start_stop_sync(500_000, true, true) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(start_plan.quantized_to_quantum);
    assert_eq!(start_plan.launch_time_us, 1_500_000);
    assert_eq!(start_plan.wait_us, 1_000_000);
    assert!(reg.diagnostics().is_empty());
}

#[test]
fn gradual_catchup_converges_phase_monotonically() {
    let policy = LinkSessionPolicy::default();
    let mut reg = match LinkSessionRegistry::new(policy, make_timeline(120.0, 0.0, 0), 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let peer = make_peer(1, 120.0, 0.25, 4.0, 10_000, 100_000);
    assert!(reg.register_peer(peer).is_ok());

    let first = match reg.plan_alignment(0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(first.mode, LinkSyncMode::GradualCatchUp);
    assert!(first.adjusted_tempo_bpm > first.base_tempo_bpm);
    assert!(first.estimated_converge_ms > 0);

    let mut now_us = 0i64;
    let mut prev_abs_err = first.signed_phase_error_beats.abs();
    let mut converged = false;
    for _ in 0..80 {
        let step_us = 100_000u64;
        let dec = match reg.step_gradual_catchup(now_us, step_us) {
            Ok(val) => val,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
        assert!(dec.signed_phase_error_beats.abs() <= prev_abs_err + 1e-6);
        prev_abs_err = dec.signed_phase_error_beats.abs();
        if dec.mode == LinkSyncMode::Locked {
            converged = true;
            break;
        }
        now_us += step_us as i64;
    }
    assert!(converged);
}

#[test]
fn large_phase_error_triggers_quantum_snap_and_diagnostic() {
    let policy = LinkSessionPolicy::default();
    let mut reg = match LinkSessionRegistry::new(policy, make_timeline(120.0, 0.0, 0), 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let peer = make_peer(7, 120.0, 1.5, 4.0, 5_000, 0);
    assert!(reg.register_peer(peer).is_ok());

    let dec = match reg.step_gradual_catchup(0, 50_000) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(dec.mode, LinkSyncMode::QuantumSnap);
    assert_eq!(reg.diagnostics().len(), 1);
    assert!(reg.diagnostics()[0].contains("小节边界对齐跳转"));

    let after = match reg.plan_alignment(0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(after.mode, LinkSyncMode::Locked);
}

#[test]
fn quantum_mismatch_and_peer_constraints_report_chinese_errors() {
    let policy = LinkSessionPolicy::default();
    let mut reg = match LinkSessionRegistry::new(policy, make_timeline(120.0, 0.0, 0), 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let err_zero = match reg.register_peer(make_peer(0, 120.0, 0.0, 4.0, 1_000, 0)) {
        Ok(()) => return assert!(false),
        Err(e) => e,
    };
    assert!(err_zero.to_string().contains("不能为零"));

    let err_q = match reg.register_peer(make_peer(2, 120.0, 0.0, 3.0, 1_000, 0)) {
        Ok(()) => return assert!(false),
        Err(e) => e,
    };
    assert!(err_q.to_string().contains("Quantum 小节边界不匹配"));

    assert!(
        reg.register_peer(make_peer(3, 120.0, 0.0, 4.0, 1_000, 0))
            .is_ok()
    );
    let err_dup = match reg.register_peer(make_peer(3, 120.0, 0.0, 4.0, 1_000, 0)) {
        Ok(()) => return assert!(false),
        Err(e) => e,
    };
    assert!(err_dup.to_string().contains("重复注册"));

    let err_dt = match reg.step_gradual_catchup(0, 0) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(err_dt.to_string().contains("必须大于零微秒"));
}

#[test]
fn stale_and_high_rtt_peers_are_filtered_in_consensus_and_pruned() {
    let policy = LinkSessionPolicy::default();
    let mut reg = match LinkSessionRegistry::new(policy, make_timeline(120.0, 0.0, 0), 4.0) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(
        reg.register_peer(make_peer(10, 120.0, 0.1, 4.0, 10_000, 10_000_000))
            .is_ok()
    );
    assert!(
        reg.register_peer(make_peer(11, 140.0, 2.0, 4.0, 10_000, 1_000_000))
            .is_ok()
    );
    assert!(
        reg.register_peer(make_peer(12, 150.0, 1.0, 4.0, 400_000, 10_000_000))
            .is_ok()
    );

    let summary = match reg.compute_consensus(10_000_000) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(summary.active_peer_ids.contains(&10));
    assert!(summary.stale_peer_ids.contains(&11));
    assert!(summary.high_rtt_peer_ids.contains(&12));
    assert!((summary.consensus_tempo_bpm - 120.0).abs() < 1e-9);

    let removed = reg.prune_stale_peers(10_000_000);
    assert!(removed.contains(&11));
    assert_eq!(reg.peer_count(), 2);
    assert_ne!(reg.session_fingerprint(), 0);
}
