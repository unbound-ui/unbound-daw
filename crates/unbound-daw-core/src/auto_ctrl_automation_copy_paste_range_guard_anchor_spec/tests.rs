use super::{
    AutomationPoint, AutomationRange, CopyRangePayload, GuardAnchorRole, GuardInsertionPolicy,
    GuardInterpolation, RangeGuardSpecError, RelativeAutomationPoint, build_lane_guard_index,
    copy_automation_range, paste_automation_range_with_guards, plan_paste_guard_anchors,
    sample_lane_value_at, validate_policy, validate_range, verify_outer_lane_preservation,
};

fn pt(tick: u64, value: f64, curve: GuardInterpolation) -> AutomationPoint {
    AutomationPoint {
        tick,
        value,
        curve,
        is_guard: false,
        role: None,
    }
}

#[test]
fn copy_and_paste_inserts_outer_guard_anchors_and_preserves_exterior()
-> Result<(), RangeGuardSpecError> {
    let policy = GuardInsertionPolicy {
        guard_offset_ticks: 2,
        ..GuardInsertionPolicy::default()
    };
    let source = vec![
        pt(0, 0.2, GuardInterpolation::Linear),
        pt(100, 0.8, GuardInterpolation::Linear),
        pt(200, 0.4, GuardInterpolation::Linear),
    ];
    let payload = copy_automation_range(
        7,
        &source,
        AutomationRange {
            start_tick: 50,
            end_tick: 150,
        },
        &policy,
    )?;

    assert!((payload.start_boundary_value - 0.5).abs() <= 1.0e-6);
    assert!((payload.end_boundary_value - 0.6).abs() <= 1.0e-6);

    let target = vec![
        pt(0, 0.1, GuardInterpolation::Linear),
        pt(1000, 0.9, GuardInterpolation::Linear),
    ];
    let outcome = paste_automation_range_with_guards(7, &target, 400, &payload, &policy, true)?;
    assert_eq!(
        outcome.paste_range,
        AutomationRange {
            start_tick: 400,
            end_tick: 500,
        }
    );
    assert!(verify_outer_lane_preservation(
        &target,
        &outcome.points,
        outcome.paste_range,
        &policy
    )?);

    let index = build_lane_guard_index(&outcome.points);
    assert!(
        index
            .get(&398)
            .is_some_and(|roles| roles.contains(&GuardAnchorRole::PrePasteStart))
    );
    assert!(
        index
            .get(&502)
            .is_some_and(|roles| roles.contains(&GuardAnchorRole::PostPasteEnd))
    );
    Ok(())
}

#[test]
fn deduplicates_existing_guard_points_within_offset() -> Result<(), RangeGuardSpecError> {
    let policy = GuardInsertionPolicy {
        guard_offset_ticks: 5,
        deduplicate_existing_within_offset: true,
        preserve_boundary_step: true,
        ..GuardInsertionPolicy::default()
    };
    let source = vec![
        pt(0, 0.8, GuardInterpolation::Hold),
        pt(100, 0.8, GuardInterpolation::Hold),
    ];
    let payload = copy_automation_range(
        1,
        &source,
        AutomationRange {
            start_tick: 0,
            end_tick: 100,
        },
        &policy,
    )?;
    let target = vec![
        pt(195, 0.2, GuardInterpolation::Linear),
        pt(305, 0.2, GuardInterpolation::Linear),
    ];
    let plan = plan_paste_guard_anchors(1, &target, 200, &payload, &policy, true)?;
    assert!(plan.pre_paste_guard.is_none());
    assert!(plan.post_paste_guard.is_none());
    assert_eq!(plan.skipped_redundant_count, 2);
    Ok(())
}

#[test]
fn validates_policy_range_and_lane_mismatch() {
    let bad_policy = GuardInsertionPolicy {
        guard_offset_ticks: 0,
        ..GuardInsertionPolicy::default()
    };
    assert!(matches!(
        validate_policy(&bad_policy),
        Err(RangeGuardSpecError::InvalidPolicy(_))
    ));

    let bad_range = AutomationRange {
        start_tick: 120,
        end_tick: 120,
    };
    assert!(matches!(
        validate_range(bad_range),
        Err(RangeGuardSpecError::InvalidRange { .. })
    ));

    let policy = GuardInsertionPolicy::default();
    let payload = CopyRangePayload {
        source_lane_id: 9,
        source_range: AutomationRange {
            start_tick: 0,
            end_tick: 10,
        },
        start_boundary_value: 0.2,
        end_boundary_value: 0.8,
        start_curve: GuardInterpolation::Linear,
        end_curve: GuardInterpolation::Linear,
        relative_points: vec![RelativeAutomationPoint {
            offset_tick: 25,
            value: 0.5,
            curve: GuardInterpolation::Linear,
            is_guard: false,
            role: None,
        }],
    };
    assert!(matches!(
        plan_paste_guard_anchors(9, &[], 0, &payload, &policy, true),
        Err(RangeGuardSpecError::PayloadRangeMismatch)
    ));

    let valid_payload = CopyRangePayload {
        relative_points: vec![],
        ..payload
    };
    assert!(matches!(
        plan_paste_guard_anchors(3, &[], 0, &valid_payload, &policy, true),
        Err(RangeGuardSpecError::LaneMismatch {
            expected: 9,
            actual: 3
        })
    ));
}

#[test]
fn supports_multiple_interpolation_curves_for_guard_sampling() -> Result<(), RangeGuardSpecError> {
    let policy = GuardInsertionPolicy::default();
    let hold_lane = vec![
        pt(0, 0.25, GuardInterpolation::Hold),
        pt(100, 0.75, GuardInterpolation::Hold),
    ];
    let (v_hold, _) = sample_lane_value_at(&hold_lane, 50, &policy)?;
    assert!((v_hold - 0.25).abs() <= 1.0e-6);

    let exp_lane = vec![
        pt(0, 0.0, GuardInterpolation::Exponential),
        pt(100, 1.0, GuardInterpolation::Exponential),
    ];
    let (v_exp, _) = sample_lane_value_at(&exp_lane, 50, &policy)?;
    assert!((v_exp - 0.25).abs() <= 1.0e-6);

    let smooth_lane = vec![
        pt(0, 0.0, GuardInterpolation::SmoothStep),
        pt(100, 1.0, GuardInterpolation::SmoothStep),
    ];
    let (v_smooth, _) = sample_lane_value_at(&smooth_lane, 50, &policy)?;
    assert!((v_smooth - 0.5).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn paste_at_zero_skips_pre_guard_without_underflow() -> Result<(), RangeGuardSpecError> {
    let policy = GuardInsertionPolicy {
        guard_offset_ticks: 4,
        ..GuardInsertionPolicy::default()
    };
    let source = vec![
        pt(10, 0.3, GuardInterpolation::Linear),
        pt(60, 0.7, GuardInterpolation::Linear),
    ];
    let payload = copy_automation_range(
        2,
        &source,
        AutomationRange {
            start_tick: 10,
            end_tick: 60,
        },
        &policy,
    )?;
    let target = vec![
        pt(0, 0.1, GuardInterpolation::Linear),
        pt(200, 0.9, GuardInterpolation::Linear),
    ];
    let outcome = paste_automation_range_with_guards(2, &target, 0, &payload, &policy, true)?;
    assert_eq!(outcome.paste_range.start_tick, 0);
    assert_eq!(outcome.paste_range.end_tick, 50);
    assert!(outcome.overwritten_points >= 1);
    assert_eq!(outcome.skipped_redundant_guards, 1);
    Ok(())
}

#[test]
fn rejects_non_finite_and_out_of_bounds_values() {
    let policy = GuardInsertionPolicy::default();
    let nan_points = vec![pt(0, f64::NAN, GuardInterpolation::Linear)];
    assert!(matches!(
        sample_lane_value_at(&nan_points, 0, &policy),
        Err(RangeGuardSpecError::NonFiniteValue)
    ));

    let oob_points = vec![pt(0, 1.5, GuardInterpolation::Linear)];
    assert!(matches!(
        sample_lane_value_at(&oob_points, 0, &policy),
        Err(RangeGuardSpecError::ValueOutOfBounds { .. })
    ));
}
