use super::*;

fn sample_config() -> PdcRebalanceConfig {
    PdcRebalanceConfig {
        sample_rate_hz: 48_000,
        max_delay_samples: 4096,
        crossfade_samples: 256,
        crossfade_curve: CrossfadeCurve::EqualPower,
        barrier_timeout_frames: 512,
    }
}

fn parallel_topology() -> RebalanceTopologySnapshot {
    let mut snap = RebalanceTopologySnapshot::new();
    snap.add_node(NodeId(1), LatencySamples(128));
    snap.add_node(NodeId(2), LatencySamples(512));
    snap.add_node(NodeId(3), LatencySamples(64));
    let _ = snap.add_edge(NodeId(1), NodeId(3));
    let _ = snap.add_edge(NodeId(2), NodeId(3));
    snap
}

#[test]
fn epoch_id_increments_monotonically() {
    assert_eq!(EpochId(1).next(), Some(EpochId(2)));
    assert_eq!(EpochId(u64::MAX).next(), None);
}

#[test]
fn crossfade_curves_meet_endpoint_and_energy_constraints() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Hann,
        CrossfadeCurve::Blackman,
    ] {
        let plan = CrossfadePlan::new(curve, 128, 0);
        assert!(plan.is_ok());
        if let Ok(cf) = plan {
            assert!(cf.verify_boundary_continuity().is_ok());
            if curve.is_constant_sum() {
                if let Ok((a, b)) = curve.compute_gains(64, 128) {
                    assert!((a + b - 1.0).abs() < 1e-6);
                } else {
                    assert!(false);
                }
            }
            if curve.is_constant_power() {
                if let Ok((a, b)) = curve.compute_gains(64, 128) {
                    assert!((a * a + b * b - 1.0).abs() < 1e-6);
                } else {
                    assert!(false);
                }
            }
        }
    }
}

#[test]
fn crossfade_rejects_invalid_length_and_non_finite_samples() {
    assert!(matches!(
        CrossfadeCurve::Linear.compute_gains(0, 4),
        Err(PdcRebalanceError::InvalidCrossfadeLength { length: 4 })
    ));
    let cf = CrossfadePlan::new(CrossfadeCurve::Hann, 64, 100);
    assert!(cf.is_ok());
    if let Ok(plan) = cf {
        assert!(matches!(
            plan.mix_sample(f64::NAN, 0.5, 16),
            Err(PdcRebalanceError::GainComputationInvalid { .. })
        ));
        assert!(matches!(
            plan.mix_sample(0.5, f64::INFINITY, 16),
            Err(PdcRebalanceError::GainComputationInvalid { .. })
        ));
    }
}

#[test]
fn topology_detects_cycles_and_missing_nodes() {
    let mut snap = RebalanceTopologySnapshot::new();
    snap.add_node(NodeId(1), LatencySamples(16));
    assert!(matches!(
        snap.add_edge(NodeId(1), NodeId(99)),
        Err(PdcRebalanceError::InvalidTopologyNode { node: NodeId(99) })
    ));
    snap.add_node(NodeId(2), LatencySamples(32));
    assert!(snap.add_edge(NodeId(1), NodeId(2)).is_ok());
    assert!(snap.add_edge(NodeId(2), NodeId(1)).is_ok());
    assert!(matches!(
        snap.topological_order(),
        Err(PdcRebalanceError::CyclicDependency { .. })
    ));
}

#[test]
fn topology_computes_exact_parallel_compensation() {
    let snap = parallel_topology();
    let plan = snap.compute_compensation(4096);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.max_chain_latency, LatencySamples(576));
        assert_eq!(
            p.compensation_delays.get(&NodeId(1)),
            Some(&LatencySamples(384))
        );
        assert_eq!(
            p.compensation_delays.get(&NodeId(2)),
            Some(&LatencySamples(0))
        );
        assert_eq!(
            p.compensation_delays.get(&NodeId(3)),
            Some(&LatencySamples(0))
        );
    }
}

#[test]
fn topology_rejects_compensation_exceeding_capacity() {
    let snap = parallel_topology();
    assert!(matches!(
        snap.compute_compensation(128),
        Err(PdcRebalanceError::DelayExceedsCapacity {
            node: NodeId(1),
            required: 384,
            capacity: 128
        })
    ));
}

#[test]
fn coordinator_executes_full_epoch_commit_lifecycle() {
    let coord_res = PdcRebalanceCoordinator::new(sample_config());
    assert!(coord_res.is_ok());
    let mut coord = match coord_res {
        Ok(c) => c,
        Err(_) => return,
    };
    let snap = parallel_topology();
    let plan = coord.stage_epoch(EpochId(1), &snap, 0);
    assert!(plan.is_ok());
    assert_eq!(coord.phase(), RebalancePhase::Staged);
    assert!(coord.enter_barrier(64).is_ok());
    assert_eq!(coord.phase(), RebalancePhase::BarrierWait);

    assert_eq!(coord.acknowledge_node(EpochId(1), NodeId(1), 80), Ok(false));
    assert_eq!(coord.acknowledge_node(EpochId(1), NodeId(2), 96), Ok(false));
    assert!(matches!(
        coord.begin_crossfade(100),
        Err(PdcRebalanceError::BarrierIncomplete { missing_count: 1 })
    ));
    assert_eq!(coord.acknowledge_node(EpochId(1), NodeId(3), 112), Ok(true));

    let cf = coord.begin_crossfade(128);
    assert!(cf.is_ok());
    assert_eq!(coord.phase(), RebalancePhase::Crossfading);
    let mid = coord.mix_crossfade_sample(1.0, 0.0, 0);
    assert!(mid.is_ok());
    if let Ok(v) = mid {
        assert!((v - 1.0).abs() < 1e-6);
    }

    assert_eq!(
        coord.advance_crossfade_block(128),
        Ok(RebalancePhase::Crossfading)
    );
    assert_eq!(
        coord.advance_crossfade_block(128),
        Ok(RebalancePhase::Committed)
    );
    assert_eq!(coord.active_delay(NodeId(1)), Some(LatencySamples(384)));
    assert_eq!(coord.active_delay(NodeId(2)), Some(LatencySamples(0)));
    assert_eq!(coord.audit_log().len(), 1);
    assert_eq!(coord.audit_log()[0].outcome, RebalancePhase::Committed);
}

#[test]
fn coordinator_rejects_non_monotonic_epoch_and_frame_regression() {
    let mut coord = match PdcRebalanceCoordinator::new(sample_config()) {
        Ok(c) => c,
        Err(_) => return,
    };
    let snap = parallel_topology();
    assert!(coord.stage_epoch(EpochId(5), &snap, 100).is_ok());
    assert!(coord.rollback(EpochId(5), 120).is_ok());
    assert!(matches!(
        coord.stage_epoch(EpochId(5), &snap, 140),
        Err(PdcRebalanceError::EpochNotMonotonic {
            current: EpochId(5),
            attempted: EpochId(5)
        })
    ));
    assert!(matches!(
        coord.stage_epoch(EpochId(6), &snap, 110),
        Err(PdcRebalanceError::FrameOutOfOrder {
            last_frame: 120,
            attempted_frame: 110
        })
    ));
}

#[test]
fn coordinator_handles_barrier_timeout_and_rollback() {
    let mut coord = match PdcRebalanceCoordinator::new(sample_config()) {
        Ok(c) => c,
        Err(_) => return,
    };
    let snap = parallel_topology();
    assert!(coord.stage_epoch(EpochId(1), &snap, 0).is_ok());
    assert!(coord.enter_barrier(0).is_ok());
    assert_eq!(
        coord.acknowledge_node(EpochId(1), NodeId(1), 100),
        Ok(false)
    );
    assert_eq!(coord.check_barrier_timeout(600), Ok(true));
    assert!(matches!(
        coord.begin_crossfade(600),
        Err(PdcRebalanceError::BarrierTimedOut {
            epoch: EpochId(1),
            current_frame: 600,
            deadline_frame: 512
        })
    ));
    assert!(coord.rollback(EpochId(1), 620).is_ok());
    assert_eq!(coord.phase(), RebalancePhase::RolledBack);
    assert_eq!(coord.audit_log().len(), 1);
    assert_eq!(coord.audit_log()[0].outcome, RebalancePhase::RolledBack);
}

#[test]
fn coordinator_rejects_unknown_participant_and_wrong_epoch_ack() {
    let mut coord = match PdcRebalanceCoordinator::new(sample_config()) {
        Ok(c) => c,
        Err(_) => return,
    };
    let snap = parallel_topology();
    assert!(coord.stage_epoch(EpochId(2), &snap, 0).is_ok());
    assert!(coord.enter_barrier(10).is_ok());
    assert!(matches!(
        coord.acknowledge_node(EpochId(1), NodeId(1), 20),
        Err(PdcRebalanceError::SnapshotMismatch {
            expected_epoch: EpochId(2),
            actual_epoch: EpochId(1)
        })
    ));
    assert!(matches!(
        coord.acknowledge_node(EpochId(2), NodeId(42), 20),
        Err(PdcRebalanceError::UnknownParticipant { node: NodeId(42) })
    ));
}

#[test]
fn delay_line_plan_and_adaptive_helpers_validate_bounds() {
    let plan = DelayLinePlan {
        node: NodeId(7),
        old_delay: LatencySamples(64),
        new_delay: LatencySamples(512),
        capacity_samples: 1024,
    };
    assert!(plan.validate().is_ok());
    assert!(plan.requires_crossfade());
    assert_eq!(plan.delta_samples(), 448);

    let ms = estimate_effective_crossfade_ms(48_000, 240);
    assert!(ms.is_ok());
    if let Ok(val) = ms {
        assert!((val - 5.0).abs() < 1e-6);
    }
    assert_eq!(
        plan_adaptive_crossfade_samples(48_000, 32, 64, 1024),
        Ok(96)
    );
    assert_eq!(
        plan_adaptive_crossfade_samples(48_000, 2048, 64, 1024),
        Ok(1024)
    );
}
