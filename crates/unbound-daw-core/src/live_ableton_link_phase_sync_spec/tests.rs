use super::{
    CatchUpMode, ClockPoint, JitterSample, JitterStatus, PhaseSyncConfig, PhaseSyncError,
    PhaseSyncSnapshot, QuantumGrid, TempoArbitrationMode, TempoProposal, arbitrate_tempo_proposals,
    compute_catch_up_plan, ensure_jitter_within_tolerance, evaluate_jitter_tolerance,
    simulate_catch_up_trajectory,
};
use std::collections::BTreeMap;

fn assert_ok<T>(res: Result<T, PhaseSyncError>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "调用失败：{}", err.message_zh());
            loop {}
        }
    }
}

fn assert_err<T>(res: Result<T, PhaseSyncError>) -> PhaseSyncError {
    match res {
        Ok(_) => {
            assert!(false, "预期返回错误但实际成功");
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn quantum_grid_wraps_and_aligns_boundaries() {
    let grid = assert_ok(QuantumGrid::new(4.0));
    let wrapped = assert_ok(grid.wrap_phase(13.5));
    assert!((wrapped - 1.5).abs() < 1e-9);

    let err_pos = assert_ok(grid.phase_error(3.8, 0.2));
    assert!((err_pos - 0.4).abs() < 1e-9);

    let err_neg = assert_ok(grid.phase_error(0.2, 3.8));
    assert!((err_neg + 0.4).abs() < 1e-9);

    let next = assert_ok(grid.align_to_next_boundary(5.25));
    assert!((next - 8.0).abs() < 1e-9);

    let nearest = assert_ok(grid.align_to_nearest_boundary(5.25));
    assert!((nearest - 4.0).abs() < 1e-9);

    let remaining = assert_ok(grid.beats_until_next_boundary(5.25));
    assert!((remaining - 2.75).abs() < 1e-9);

    let (cycle, phase) = assert_ok(grid.cycle_and_phase(9.5));
    assert_eq!(cycle, 2);
    assert!((phase - 1.5).abs() < 1e-9);
}

#[test]
fn quantum_grid_and_config_reject_invalid_values_in_chinese() {
    let err_q = assert_err(QuantumGrid::new(0.5));
    assert!(err_q.message_zh().contains("量子网格长度无效"));

    let valid_grid = assert_ok(QuantumGrid::new(4.0));
    let err_phase = assert_err(valid_grid.wrap_phase(f64::NAN));
    assert!(err_phase.message_zh().contains("节拍相位值无效"));

    let mut cfg = PhaseSyncConfig::default();
    cfg.deadband_beats = 0.6;
    let err_cfg = assert_err(cfg.validate());
    assert!(err_cfg.message_zh().contains("死区"));

    let default_cfg = PhaseSyncConfig::default();
    let err_bpm = assert_err(default_cfg.validate_bpm(10.0));
    assert!(err_bpm.message_zh().contains("速度值无效"));
}

#[test]
fn phase_catch_up_handles_locked_soft_slew_and_hard_snap() {
    let cfg = PhaseSyncConfig::default();
    let grid = assert_ok(QuantumGrid::new(4.0));

    let locked_pt = assert_ok(ClockPoint::new(0, 1.0005, 120.0, &cfg));
    let locked_plan = assert_ok(compute_catch_up_plan(&locked_pt, 1.0, &grid, &cfg, 10_000));
    assert_eq!(locked_plan.mode, CatchUpMode::Locked);
    assert!((locked_plan.tempo_multiplier - 1.0).abs() < 1e-12);

    let slew_pt = assert_ok(ClockPoint::new(0, 1.0, 120.0, &cfg));
    let slew_plan = assert_ok(compute_catch_up_plan(&slew_pt, 1.12, &grid, &cfg, 20_000));
    assert_eq!(slew_plan.mode, CatchUpMode::SoftSlew);
    assert!(slew_plan.effective_bpm > 120.0);
    assert!(slew_plan.effective_bpm <= 120.0 * (1.0 + cfg.max_catchup_rate) + 1e-9);
    assert!(slew_plan.step_correction_beats > 0.0);

    let snap_pt = assert_ok(ClockPoint::new(0, 1.0, 120.0, &cfg));
    let snap_plan = assert_ok(compute_catch_up_plan(&snap_pt, 1.8, &grid, &cfg, 10_000));
    assert_eq!(snap_plan.mode, CatchUpMode::HardSnap);
    assert!((snap_plan.step_correction_beats - 0.8).abs() < 1e-9);

    let traj = assert_ok(simulate_catch_up_trajectory(
        0.0, 120.0, 0.15, &grid, &cfg, 50_000, 160,
    ));
    assert_eq!(traj.len(), 160);
    if let Some(last) = traj.last() {
        assert!(last.phase_error_beats.abs() < 0.15);
    }
}

#[test]
fn tempo_arbitration_supports_modes_ttl_and_sequence_checks() {
    let cfg = PhaseSyncConfig::default();
    let now_us = 10_000_000;
    let proposals = vec![
        TempoProposal {
            peer_id: "node-a".to_string(),
            sequence: 1,
            proposed_bpm: 120.0,
            timestamp_us: 9_000_000,
            priority: 10,
            confidence: 0.8,
        },
        TempoProposal {
            peer_id: "node-b".to_string(),
            sequence: 3,
            proposed_bpm: 128.0,
            timestamp_us: 9_800_000,
            priority: 5,
            confidence: 1.0,
        },
        TempoProposal {
            peer_id: "node-c".to_string(),
            sequence: 2,
            proposed_bpm: 140.0,
            timestamp_us: 1_000_000,
            priority: 99,
            confidence: 1.0,
        },
    ];

    let latest = assert_ok(arbitrate_tempo_proposals(
        120.0,
        now_us,
        &proposals,
        TempoArbitrationMode::LatestTimestamp,
        &cfg,
    ));
    assert_eq!(latest.accepted_count, 2);
    assert_eq!(latest.rejected_count, 1);
    assert!(latest.quorum_met);
    assert_eq!(latest.winning_peer_id.as_deref(), Some("node-b"));
    assert!((latest.selected_bpm - 128.0).abs() < 1e-9);

    let prio = assert_ok(arbitrate_tempo_proposals(
        120.0,
        now_us,
        &proposals,
        TempoArbitrationMode::HighestPriority,
        &cfg,
    ));
    assert_eq!(prio.winning_peer_id.as_deref(), Some("node-a"));
    assert!((prio.selected_bpm - 120.0).abs() < 1e-9);

    let median = assert_ok(arbitrate_tempo_proposals(
        120.0,
        now_us,
        &proposals,
        TempoArbitrationMode::WeightedMedian,
        &cfg,
    ));
    assert!(median.winning_peer_id.is_none());
    assert!(median.selected_bpm >= 120.0 && median.selected_bpm <= 128.0);

    let single = vec![proposals[1].clone()];
    let quorum = assert_ok(arbitrate_tempo_proposals(
        122.0,
        now_us,
        &single,
        TempoArbitrationMode::QuorumConsensus,
        &cfg,
    ));
    assert!(!quorum.quorum_met);
    assert!((quorum.selected_bpm - 122.0).abs() < 1e-9);

    let dup = vec![proposals[0].clone(), proposals[0].clone()];
    let dup_err = assert_err(arbitrate_tempo_proposals(
        120.0,
        now_us,
        &dup,
        TempoArbitrationMode::LatestTimestamp,
        &cfg,
    ));
    assert!(dup_err.message_zh().contains("重复提议"));

    let mut reg = proposals[0].clone();
    reg.sequence = 0;
    let reg_err = assert_err(arbitrate_tempo_proposals(
        120.0,
        now_us,
        &[proposals[0].clone(), reg],
        TempoArbitrationMode::LatestTimestamp,
        &cfg,
    ));
    assert!(reg_err.message_zh().contains("序号回退"));
}

#[test]
fn jitter_tolerance_evaluation_and_snapshot_digest() {
    let cfg = PhaseSyncConfig::default();
    let grid = assert_ok(QuantumGrid::new(4.0));

    let stable_samples = vec![
        JitterSample {
            seq: 1,
            sent_us: 1_000_000,
            received_us: 1_001_000,
            remote_beat: 2.0,
            local_beat: 2.001,
        },
        JitterSample {
            seq: 2,
            sent_us: 2_000_000,
            received_us: 2_001_200,
            remote_beat: 4.0,
            local_beat: 4.001,
        },
        JitterSample {
            seq: 3,
            sent_us: 3_000_000,
            received_us: 3_000_800,
            remote_beat: 6.0,
            local_beat: 5.999,
        },
    ];
    let stable_report = assert_ok(ensure_jitter_within_tolerance(
        &stable_samples,
        120.0,
        &grid,
        &cfg,
    ));
    assert_eq!(stable_report.status, JitterStatus::Stable);
    assert_eq!(stable_report.sample_count, 3);

    let bad_samples = vec![
        JitterSample {
            seq: 1,
            sent_us: 1_000_000,
            received_us: 1_000_500,
            remote_beat: 2.0,
            local_beat: 2.0,
        },
        JitterSample {
            seq: 2,
            sent_us: 2_000_000,
            received_us: 2_015_000,
            remote_beat: 4.0,
            local_beat: 4.05,
        },
    ];
    let bad_report = assert_ok(evaluate_jitter_tolerance(&bad_samples, 120.0, &grid, &cfg));
    assert_eq!(bad_report.status, JitterStatus::Exceeded);
    let exceeded_err = assert_err(ensure_jitter_within_tolerance(
        &bad_samples,
        120.0,
        &grid,
        &cfg,
    ));
    assert!(exceeded_err.message_zh().contains("网络抖动超出容限"));

    let mut peers = BTreeMap::new();
    peers.insert(
        "peer-alpha".to_string(),
        TempoProposal {
            peer_id: "peer-alpha".to_string(),
            sequence: 5,
            proposed_bpm: 124.0,
            timestamp_us: 3_000_000,
            priority: 10,
            confidence: 0.9,
        },
    );
    let snap = PhaseSyncSnapshot {
        quantum: 4.0,
        active_bpm: 124.0,
        peers,
        jitter_status: JitterStatus::Stable,
    };
    assert_eq!(snap.digest_fnv1a64(), snap.clone().digest_fnv1a64());
}
