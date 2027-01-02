use super::{
    BraceEndpoint, BraceRange, CyclePolarity, CycleSkipConflictPolicy, CycleSkipError,
    CycleSkipGuardState, PlayheadMotionDirection, PlayheadWrapReason,
};

fn build_default_guard(
    policy: CycleSkipConflictPolicy,
) -> Result<CycleSkipGuardState, CycleSkipError> {
    CycleSkipGuardState::new(10, 10_000, policy)
}

#[test]
fn rejects_invalid_guard_configuration() {
    assert_eq!(
        CycleSkipGuardState::new(0, 1000, CycleSkipConflictPolicy::RejectOverlap),
        Err(CycleSkipError::InvalidConfiguration)
    );
    assert_eq!(
        CycleSkipGuardState::new(100, 0, CycleSkipConflictPolicy::RejectOverlap),
        Err(CycleSkipError::InvalidConfiguration)
    );
    assert_eq!(
        CycleSkipGuardState::new(500, 100, CycleSkipConflictPolicy::RejectOverlap),
        Err(CycleSkipError::InvalidConfiguration)
    );
}

#[test]
fn brace_range_validation_and_overlap_math() {
    assert_eq!(
        BraceRange::new(100, 100, CyclePolarity::NormalLoop),
        Err(CycleSkipError::InvalidRangeBounds)
    );
    assert_eq!(
        BraceRange::new(200, 100, CyclePolarity::SkipRange),
        Err(CycleSkipError::InvalidRangeBounds)
    );

    let left = BraceRange::new(100, 300, CyclePolarity::NormalLoop);
    let adjacent = BraceRange::new(300, 500, CyclePolarity::SkipRange);
    let overlap = BraceRange::new(250, 450, CyclePolarity::SkipRange);

    assert!(left.is_ok());
    assert!(adjacent.is_ok());
    assert!(overlap.is_ok());

    if let (Ok(a), Ok(b), Ok(c)) = (left, adjacent, overlap) {
        assert_eq!(a.duration_ticks(), 200);
        assert!(a.contains_tick(100));
        assert!(a.contains_tick(299));
        assert!(!a.contains_tick(300));
        assert!(!a.overlaps(&b));
        assert!(a.is_adjacent_to(&b));
        assert_eq!(a.overlap_span(&b), 0);
        assert!(a.overlaps(&c));
        assert_eq!(a.overlap_span(&c), 50);
    }
}

#[test]
fn reject_overlap_enforces_mutual_exclusion() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    let skip_id = state.add_skip_range(400, 600);
    assert_eq!(skip_id, Ok(1));

    let overlap_skip = state.add_skip_range(550, 700);
    assert_eq!(
        overlap_skip,
        Err(CycleSkipError::SkipRangeOverlap { existing_id: 1 })
    );

    let adjacent_skip = state.add_skip_range(600, 800);
    assert_eq!(adjacent_skip, Ok(2));

    let overlap_cycle = state.set_cycle_brace(300, 500);
    assert_eq!(
        overlap_cycle,
        Err(CycleSkipError::CycleSkipOverlap { skip_id: 1 })
    );

    let clean_cycle = state.set_cycle_brace(100, 400);
    assert_eq!(clean_cycle, Ok((Vec::new(), Vec::new())));
}

#[test]
fn trim_existing_splits_and_drops_skip_ranges() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::TrimExisting) else {
        return;
    };
    let id1 = state.add_skip_range(100, 500);
    assert_eq!(id1, Ok(1));

    let split_outcome = state.set_cycle_brace(200, 300);
    assert_eq!(split_outcome, Ok((Vec::new(), vec![2])));
    assert_eq!(state.skip_ranges().len(), 2);

    if let Some(left) = state.skip_ranges().get(&1) {
        assert_eq!(left.start_tick, 100);
        assert_eq!(left.end_tick, 200);
    }
    if let Some(right) = state.skip_ranges().get(&2) {
        assert_eq!(right.start_tick, 300);
        assert_eq!(right.end_tick, 500);
    }

    let drop_outcome = state.set_cycle_brace(50, 550);
    assert_eq!(drop_outcome, Ok((vec![1, 2], Vec::new())));
    assert!(state.skip_ranges().is_empty());
}

#[test]
fn drag_endpoint_flips_polarity_and_clamps_bounds() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::TrimExisting) else {
        return;
    };
    assert!(state.set_cycle_brace(200, 400).is_ok());

    let flipped_right = state.drag_cycle_endpoint(BraceEndpoint::Right, 100);
    assert!(flipped_right.is_ok());
    if let Ok(res) = flipped_right {
        assert!(res.flipped_polarity);
        assert!(!res.clamped_to_bound);
        assert_eq!(res.updated_range.start_tick, 100);
        assert_eq!(res.updated_range.end_tick, 200);
        assert_eq!(res.updated_range.polarity, CyclePolarity::SkipRange);
    }

    let flipped_left = state.drag_cycle_endpoint(BraceEndpoint::Left, 15_000);
    assert!(flipped_left.is_ok());
    if let Ok(res) = flipped_left {
        assert!(res.flipped_polarity);
        assert!(res.clamped_to_bound);
        assert_eq!(res.updated_range.start_tick, 200);
        assert_eq!(res.updated_range.end_tick, 10_000);
        assert_eq!(res.updated_range.polarity, CyclePolarity::NormalLoop);
    }
}

#[test]
fn playhead_wraps_inside_normal_cycle_brace() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    assert!(state.set_cycle_brace(100, 300).is_ok());

    let step = state.advance_playhead(250, 120, PlayheadMotionDirection::Forward);
    assert!(step.is_ok());
    if let Ok(res) = step {
        assert_eq!(res.resolved_tick, 170);
        assert_eq!(res.wrap_count, 1);
        assert_eq!(res.reason, PlayheadWrapReason::CycleBraceWrap);
        assert!(!res.crossed_brace_exit);
    }

    let multi_wrap = state.advance_playhead(100, 450, PlayheadMotionDirection::Forward);
    assert!(multi_wrap.is_ok());
    if let Ok(res) = multi_wrap {
        assert_eq!(res.resolved_tick, 150);
        assert_eq!(res.wrap_count, 2);
        assert_eq!(res.reason, PlayheadWrapReason::CycleBraceWrap);
    }
}

#[test]
fn playhead_jumps_over_chained_skip_ranges() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    assert_eq!(state.add_skip_range(200, 300), Ok(1));
    assert_eq!(state.add_skip_range(300, 450), Ok(2));

    let forward = state.advance_playhead(150, 100, PlayheadMotionDirection::Forward);
    assert!(forward.is_ok());
    if let Ok(res) = forward {
        assert_eq!(res.resolved_tick, 500);
        assert_eq!(res.skipped_ids, vec![1, 2]);
        assert_eq!(res.reason, PlayheadWrapReason::SkipRangeJump);
    }

    let reverse = state.advance_playhead(500, 100, PlayheadMotionDirection::Reverse);
    assert!(reverse.is_ok());
    if let Ok(res) = reverse {
        assert_eq!(res.resolved_tick, 150);
        assert_eq!(res.skipped_ids, vec![2, 1]);
        assert_eq!(res.reason, PlayheadWrapReason::SkipRangeJump);
    }
}

#[test]
fn reverse_wrap_inside_normal_cycle_brace() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    assert!(state.set_cycle_brace(200, 500).is_ok());

    let rev = state.advance_playhead(250, 100, PlayheadMotionDirection::Reverse);
    assert!(rev.is_ok());
    if let Ok(res) = rev {
        assert_eq!(res.resolved_tick, 450);
        assert_eq!(res.wrap_count, 1);
        assert_eq!(res.reason, PlayheadWrapReason::CycleBraceWrap);
    }
}

#[test]
fn disabled_guard_advances_without_wrapping_or_skipping() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    assert!(state.set_cycle_brace(100, 200).is_ok());
    assert_eq!(state.add_skip_range(250, 350), Ok(1));
    state.set_enabled(false);

    let res = state.advance_playhead(150, 160, PlayheadMotionDirection::Forward);
    assert!(res.is_ok());
    if let Ok(step) = res {
        assert_eq!(step.resolved_tick, 310);
        assert_eq!(step.wrap_count, 0);
        assert!(step.skipped_ids.is_empty());
        assert_eq!(step.reason, PlayheadWrapReason::NormalAdvance);
    }
}

#[test]
fn digest_and_error_messages_are_chinese() {
    let Ok(mut state) = build_default_guard(CycleSkipConflictPolicy::RejectOverlap) else {
        return;
    };
    assert!(state.set_cycle_brace(100, 400).is_ok());
    assert_eq!(state.add_skip_range(500, 650), Ok(1));

    let digest = state.snapshot_digest();
    assert!(digest.enabled);
    assert_eq!(digest.skip_count, 1);
    assert_eq!(digest.total_skipped_ticks, 150);
    assert_eq!(digest.effective_cycle_span, 300);

    let missing = state.remove_skip_range(999);
    assert_eq!(
        missing,
        Err(CycleSkipError::SkipRangeNotFound { skip_id: 999 })
    );
    if let Err(err) = missing {
        assert!(err.to_string().contains("找不到指定编号"));
    }

    assert_eq!(CyclePolarity::NormalLoop.label_zh(), "正向循环括号");
    assert_eq!(CyclePolarity::SkipRange.label_zh(), "反向跳过区间");
    assert_eq!(
        PlayheadWrapReason::CycleBraceWrap.label_zh(),
        "循环括号折返"
    );
}
