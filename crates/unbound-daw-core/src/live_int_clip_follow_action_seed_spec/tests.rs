use super::{
    ClipFollowActionPlan, DeterministicSeedState, FollowActionBranch, FollowActionKind,
    FollowActionSeedError, derive_clip_seed, simulate_roulette_audit, spin_follow_roulette,
    validate_and_normalize_plan, verify_seed_replay_stability,
};

fn sample_plan() -> ClipFollowActionPlan {
    ClipFollowActionPlan {
        clip_id: "clip-lead-01".to_string(),
        track_index: 2,
        slot_index: 4,
        action_after_beats: 8,
        base_seed: 0x1234_5678_9abc_def0,
        branches: vec![
            FollowActionBranch {
                id: "b-next".to_string(),
                action: FollowActionKind::NextClip,
                weight: 1,
                probability_bp: 0,
                enabled: true,
            },
            FollowActionBranch {
                id: "b-repeat".to_string(),
                action: FollowActionKind::PlayAgain,
                weight: 1,
                probability_bp: 0,
                enabled: true,
            },
            FollowActionBranch {
                id: "b-other".to_string(),
                action: FollowActionKind::OtherClip,
                weight: 1,
                probability_bp: 0,
                enabled: true,
            },
        ],
    }
}

#[test]
fn normalize_three_equal_weights_sums_strictly_to_full_bp() {
    let plan = sample_plan();
    let spec = validate_and_normalize_plan(&plan, 0);
    assert!(spec.is_ok());
    if let Ok(spec) = spec {
        assert_eq!(spec.total_bp, 10_000);
        assert_eq!(spec.total_weight, 3);
        assert_eq!(spec.branches.len(), 3);
        assert_eq!(spec.branches[0].normalized_bp, 3_334);
        assert_eq!(spec.branches[1].normalized_bp, 3_333);
        assert_eq!(spec.branches[2].normalized_bp, 3_333);
        assert_eq!(spec.branches[2].cumulative_upper_bp, 10_000);
    }
}

#[test]
fn normalize_skips_disabled_branches_and_checks_declared_sum() {
    let mut plan = sample_plan();
    plan.branches[0].probability_bp = 6_000;
    plan.branches[1].probability_bp = 4_000;
    plan.branches[2].enabled = false;
    plan.branches[2].probability_bp = 5_000;

    let spec = validate_and_normalize_plan(&plan, 0);
    assert!(spec.is_ok());
    if let Ok(spec) = spec {
        assert_eq!(spec.branches.len(), 2);
        assert_eq!(spec.total_bp, 10_000);
    }
}

#[test]
fn declared_probability_mismatch_reports_chinese_error() {
    let mut plan = sample_plan();
    plan.branches[0].probability_bp = 4_000;
    plan.branches[1].probability_bp = 4_000;
    plan.branches[2].probability_bp = 1_500;

    let err = validate_and_normalize_plan(&plan, 50);
    assert_eq!(
        err,
        Err(FollowActionSeedError::ProbabilitySumMismatch {
            total_bp: 9_500,
            expected_bp: 10_000,
            tolerance_bp: 50,
        })
    );
    if let Err(detail) = err {
        let msg = detail.to_string();
        assert!(msg.contains("万分比"));
        assert!(msg.contains("9500"));
    }
}

#[test]
fn rejects_empty_clip_id_and_zero_beats() {
    let mut empty_id = sample_plan();
    empty_id.clip_id = "   ".to_string();
    assert_eq!(
        validate_and_normalize_plan(&empty_id, 0),
        Err(FollowActionSeedError::EmptyClipId)
    );

    let mut zero_beats = sample_plan();
    zero_beats.action_after_beats = 0;
    assert_eq!(
        validate_and_normalize_plan(&zero_beats, 0),
        Err(FollowActionSeedError::ZeroActionDuration)
    );
}

#[test]
fn rejects_duplicate_branch_ids_and_self_jump() {
    let mut dup = sample_plan();
    dup.branches[1].id = "b-next".to_string();
    assert_eq!(
        validate_and_normalize_plan(&dup, 0),
        Err(FollowActionSeedError::DuplicateBranchId(
            "b-next".to_string()
        ))
    );

    let mut self_jump = sample_plan();
    self_jump.branches[0].action = FollowActionKind::JumpToSlot { slot_index: 4 };
    assert_eq!(
        validate_and_normalize_plan(&self_jump, 0),
        Err(FollowActionSeedError::SelfJumpDisallowed {
            branch_id: "b-next".to_string(),
            slot_index: 4,
        })
    );
}

#[test]
fn rejects_all_disabled_zero_weight_and_out_of_range_prob() {
    let mut all_off = sample_plan();
    for branch in &mut all_off.branches {
        branch.enabled = false;
    }
    assert_eq!(
        validate_and_normalize_plan(&all_off, 0),
        Err(FollowActionSeedError::AllBranchesDisabled)
    );

    let mut zero_w = sample_plan();
    for branch in &mut zero_w.branches {
        branch.weight = 0;
    }
    assert_eq!(
        validate_and_normalize_plan(&zero_w, 0),
        Err(FollowActionSeedError::ZeroTotalWeight)
    );

    let mut over_prob = sample_plan();
    over_prob.branches[0].probability_bp = 10_001;
    assert_eq!(
        validate_and_normalize_plan(&over_prob, 0),
        Err(FollowActionSeedError::ProbabilityOutOfRange {
            branch_id: "b-next".to_string(),
            probability_bp: 10_001,
        })
    );
}

#[test]
fn deterministic_seed_and_replay_stability() {
    let plan = sample_plan();
    let spec = validate_and_normalize_plan(&plan, 0);
    assert!(spec.is_ok());
    if let Ok(spec) = spec {
        let seed_a = derive_clip_seed(plan.base_seed, 2, 4, 7);
        let seed_b = derive_clip_seed(plan.base_seed, 2, 4, 7);
        let seed_c = derive_clip_seed(plan.base_seed, 2, 4, 8);
        assert_eq!(seed_a, seed_b);
        assert_ne!(seed_a, seed_c);

        let stable = verify_seed_replay_stability(&spec, 2, 4, &[0, 1, 2, 10, 99, 1024]);
        assert_eq!(stable, Ok(true));

        let draw = spin_follow_roulette(&spec, 2, 4, 7);
        assert!(draw.is_ok());
        if let Ok(draw) = draw {
            assert!(draw.roll_bp < 10_000);
            assert_eq!(draw.derived_seed, seed_a);
        }
    }
}

#[test]
fn roulette_simulation_audit_converges_and_counts_all_actions() {
    let plan = sample_plan();
    let audit = simulate_roulette_audit(&plan, 0, 6_000);
    assert!(audit.is_ok());
    if let Ok(audit) = audit {
        assert!(audit.valid);
        assert_eq!(audit.active_branch_count, 3);
        assert_eq!(audit.disabled_branch_count, 0);
        assert_eq!(audit.total_probability_bp, 10_000);
        assert_eq!(audit.unique_actions.len(), 3);
        let sum: u64 = audit.branch_counts.values().copied().sum();
        assert_eq!(sum, 6_000);
        assert!(audit.max_drift_bp < 350);
    }
}

#[test]
fn seed_state_outputs_bounded_basis_points() {
    let mut state = DeterministicSeedState::new(42);
    for _ in 0..128 {
        assert!(state.next_basis_point() < 10_000);
    }
    assert_eq!(
        simulate_roulette_audit(&sample_plan(), 0, 0),
        Err(FollowActionSeedError::ZeroSimulationRounds)
    );
}
