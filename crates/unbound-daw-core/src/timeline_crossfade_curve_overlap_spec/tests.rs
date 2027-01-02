use super::*;

fn make_clip(
    clip_id: u64,
    track_id: u64,
    start_sample: u64,
    end_sample: u64,
    head_handle_samples: u64,
    tail_handle_samples: u64,
    priority: u32,
) -> AudioClipSpan {
    AudioClipSpan {
        clip_id,
        track_id,
        start_sample,
        end_sample,
        head_handle_samples,
        tail_handle_samples,
        priority,
    }
}

fn make_spec(
    spec_id: u64,
    track_id: u64,
    outgoing_clip_id: u64,
    incoming_clip_id: u64,
    overlap_start_sample: u64,
    overlap_end_sample: u64,
    curve: CrossfadeCurveKind,
) -> CrossfadeOverlapSpec {
    CrossfadeOverlapSpec {
        spec_id,
        track_id,
        outgoing_clip_id,
        incoming_clip_id,
        overlap_start_sample,
        overlap_end_sample,
        curve,
        min_overlap_samples: 16,
        max_overlap_samples: 20_000,
        allow_auto_clamp: true,
        enabled: true,
    }
}

#[test]
fn curve_boundary_conditions_hold_for_all_curves() -> Result<(), CrossfadeSpecError> {
    let curves = [
        CrossfadeCurveKind::Linear,
        CrossfadeCurveKind::EqualPower,
        CrossfadeCurveKind::SCurve,
    ];
    for curve in curves {
        assert!(verify_curve_boundary_conditions(curve, 1e-9)?);
        assert!(!curve.display_name_zh().is_empty());
    }
    Ok(())
}

#[test]
fn equal_power_midpoint_preserves_unity_power() -> Result<(), CrossfadeSpecError> {
    let pair = CrossfadeCurveKind::EqualPower.evaluate_gains(0.5)?;
    assert!((pair.power_sum - 1.0).abs() < 1e-12);
    assert!((pair.fade_in_gain - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    assert!((pair.fade_out_gain - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    Ok(())
}

#[test]
fn curve_rejects_out_of_range_and_nan() {
    assert!(CrossfadeCurveKind::Linear.evaluate_gains(-0.01).is_err());
    assert!(CrossfadeCurveKind::EqualPower.evaluate_gains(1.01).is_err());
    assert!(CrossfadeCurveKind::SCurve.evaluate_gains(f64::NAN).is_err());
    assert!(
        CrossfadeCurveKind::Linear
            .evaluate_gains(f64::INFINITY)
            .is_err()
    );
}

#[test]
fn sample_curve_table_produces_monotonic_fade_in() -> Result<(), CrossfadeSpecError> {
    let table = sample_curve_table(CrossfadeCurveKind::SCurve, 9)?;
    assert_eq!(table.len(), 9);
    for pair in table.windows(2) {
        assert!(pair[1].fade_in_gain >= pair[0].fade_in_gain);
        assert!(pair[1].fade_out_gain <= pair[0].fade_out_gain);
    }
    assert!(sample_curve_table(CrossfadeCurveKind::Linear, 1).is_err());
    Ok(())
}

#[test]
fn single_spec_clamps_to_geometric_overlap() -> Result<(), CrossfadeSpecError> {
    let out_clip = make_clip(1, 10, 0, 1000, 0, 200, 1);
    let in_clip = make_clip(2, 10, 800, 2000, 200, 0, 1);
    let spec = make_spec(100, 10, 1, 2, 700, 1100, CrossfadeCurveKind::Linear);
    let policy = CrossfadeOverlapPolicy::default();

    let resolved = validate_single_spec(&out_clip, &in_clip, &spec, &policy)?;
    assert_eq!(resolved.spec.overlap_start_sample, 800);
    assert_eq!(resolved.spec.overlap_end_sample, 1000);
    assert!(matches!(
        resolved.action,
        CrossfadeResolutionAction::ClampedWindow { .. }
    ));
    Ok(())
}

#[test]
fn single_spec_rejects_when_policy_disallows_clamping() {
    let out_clip = make_clip(1, 10, 0, 1000, 0, 0, 1);
    let in_clip = make_clip(2, 10, 800, 2000, 0, 0, 1);
    let spec = make_spec(101, 10, 1, 2, 750, 1050, CrossfadeCurveKind::EqualPower);
    let policy = CrossfadeOverlapPolicy {
        strategy: ConflictResolutionStrategy::RejectOnConflict,
        ..CrossfadeOverlapPolicy::default()
    };

    assert!(validate_single_spec(&out_clip, &in_clip, &spec, &policy).is_err());
}

#[test]
fn single_spec_disables_when_clamped_below_min() -> Result<(), CrossfadeSpecError> {
    let out_clip = make_clip(1, 10, 0, 1000, 0, 0, 1);
    let in_clip = make_clip(2, 10, 990, 2000, 0, 0, 1);
    let spec = make_spec(102, 10, 1, 2, 990, 1000, CrossfadeCurveKind::SCurve);
    let policy = CrossfadeOverlapPolicy::default();

    let resolved = validate_single_spec(&out_clip, &in_clip, &spec, &policy)?;
    assert!(!resolved.spec.enabled);
    assert_eq!(resolved.action, CrossfadeResolutionAction::Disabled);
    Ok(())
}

#[test]
fn single_spec_rejects_cross_track_mismatch() {
    let out_clip = make_clip(1, 10, 0, 1000, 0, 0, 1);
    let in_clip = make_clip(2, 20, 800, 2000, 0, 0, 1);
    let spec = make_spec(103, 10, 1, 2, 800, 1000, CrossfadeCurveKind::Linear);
    let policy = CrossfadeOverlapPolicy::default();

    assert!(validate_single_spec(&out_clip, &in_clip, &spec, &policy).is_err());
}

#[test]
fn batch_resolves_chained_overlap_by_midpoint_split() -> Result<(), CrossfadeSpecError> {
    let c1 = make_clip(1, 1, 0, 1000, 0, 100, 1);
    let c2 = make_clip(2, 1, 500, 1500, 100, 100, 1);
    let c3 = make_clip(3, 1, 800, 2000, 100, 0, 1);

    let s1 = make_spec(10, 1, 1, 2, 500, 1000, CrossfadeCurveKind::EqualPower);
    let s2 = make_spec(11, 1, 2, 3, 800, 1500, CrossfadeCurveKind::SCurve);

    let policy = CrossfadeOverlapPolicy {
        strategy: ConflictResolutionStrategy::SplitAtMidpoint,
        ..CrossfadeOverlapPolicy::default()
    };

    let report = resolve_track_overlaps(&[c1, c2, c3], &[s1, s2], &policy)?;
    let track_items = match report.resolved_by_track.get(&1) {
        Some(v) => v,
        None => {
            return Err(CrossfadeSpecError::InvalidParameter(
                "缺少音轨 1 的结果".to_string(),
            ));
        }
    };
    assert_eq!(track_items.len(), 2);
    assert_eq!(track_items[0].spec.overlap_end_sample, 900);
    assert_eq!(track_items[1].spec.overlap_start_sample, 900);
    assert_eq!(report.active_count, 2);
    assert_eq!(report.clamped_count, 2);
    assert_eq!(report.disabled_count, 0);
    assert!(!report.conflicts.is_empty());
    Ok(())
}

#[test]
fn batch_prioritize_incoming_and_outgoing_strategies() -> Result<(), CrossfadeSpecError> {
    let c1 = make_clip(1, 1, 0, 1000, 0, 0, 1);
    let c2 = make_clip(2, 1, 500, 1500, 0, 0, 1);
    let c3 = make_clip(3, 1, 800, 2000, 0, 0, 1);
    let s1 = make_spec(10, 1, 1, 2, 500, 1000, CrossfadeCurveKind::Linear);
    let s2 = make_spec(11, 1, 2, 3, 800, 1500, CrossfadeCurveKind::Linear);

    let incoming_policy = CrossfadeOverlapPolicy {
        strategy: ConflictResolutionStrategy::PrioritizeIncomingClip,
        ..CrossfadeOverlapPolicy::default()
    };
    let in_report = resolve_track_overlaps(
        &[c1.clone(), c2.clone(), c3.clone()],
        &[s1.clone(), s2.clone()],
        &incoming_policy,
    )?;
    let in_items = match in_report.resolved_by_track.get(&1) {
        Some(v) => v,
        None => {
            return Err(CrossfadeSpecError::InvalidParameter(
                "缺少音轨 1 的结果".to_string(),
            ));
        }
    };
    assert_eq!(in_items[0].spec.overlap_end_sample, 800);
    assert_eq!(in_items[1].spec.overlap_start_sample, 800);

    let outgoing_policy = CrossfadeOverlapPolicy {
        strategy: ConflictResolutionStrategy::PrioritizeOutgoingClip,
        ..CrossfadeOverlapPolicy::default()
    };
    let out_report = resolve_track_overlaps(&[c1, c2, c3], &[s1, s2], &outgoing_policy)?;
    let out_items = match out_report.resolved_by_track.get(&1) {
        Some(v) => v,
        None => {
            return Err(CrossfadeSpecError::InvalidParameter(
                "缺少音轨 1 的结果".to_string(),
            ));
        }
    };
    assert_eq!(out_items[0].spec.overlap_end_sample, 1000);
    assert_eq!(out_items[1].spec.overlap_start_sample, 1000);
    Ok(())
}

#[test]
fn batch_rejects_duplicate_ids() {
    let c1 = make_clip(1, 1, 0, 1000, 0, 0, 1);
    let c2 = make_clip(1, 1, 500, 1500, 0, 0, 1);
    let policy = CrossfadeOverlapPolicy::default();
    assert!(matches!(
        resolve_track_overlaps(&[c1, c2], &[], &policy),
        Err(CrossfadeSpecError::DuplicateClip(1))
    ));

    let c3 = make_clip(2, 1, 500, 1500, 0, 0, 1);
    let s1 = make_spec(99, 1, 1, 2, 500, 1000, CrossfadeCurveKind::Linear);
    let s2 = make_spec(99, 1, 1, 2, 550, 950, CrossfadeCurveKind::EqualPower);
    assert!(matches!(
        resolve_track_overlaps(&[make_clip(1, 1, 0, 1000, 0, 0, 1), c3], &[s1, s2], &policy),
        Err(CrossfadeSpecError::DuplicateSpec(99))
    ));
}
