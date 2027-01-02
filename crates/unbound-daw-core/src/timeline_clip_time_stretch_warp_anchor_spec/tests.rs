use super::*;

fn sample_anchor(id: u64, role: WarpAnchorRole, src: u64, tl: u64, locked: bool) -> WarpAnchor {
    WarpAnchor {
        id: WarpAnchorId(id),
        role,
        source_sample: src,
        timeline_tick: tl,
        locked,
    }
}

fn build_valid_map() -> Result<WarpAnchorMap, WarpAnchorError> {
    let policy = WarpStretchPolicy::default_policy();
    WarpAnchorMap::new(
        ClipId(7),
        policy,
        vec![
            sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 1_000, true),
            sample_anchor(2, WarpAnchorRole::Interior, 48_000, 49_000, false),
            sample_anchor(3, WarpAnchorRole::EndBoundary, 96_000, 97_000, true),
        ],
    )
}

#[test]
fn valid_map_reports_unity_ratios() {
    let map = match build_valid_map() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "预期构建成功，实际失败：{err}");
            return;
        }
    };
    let reports = match map.validate() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预期校验成功，实际失败：{err}");
            return;
        }
    };
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0].ratio_bps, 10_000);
    assert_eq!(reports[1].ratio_bps, 10_000);
    assert!(reports[0].within_bounds);
    assert!(reports[1].within_bounds);
    assert_eq!(map.clip_id(), ClipId(7));
    assert_eq!(map.len(), 3);
    assert!(!map.is_empty());
}

#[test]
fn rejects_invalid_policy_parameters() {
    assert_eq!(
        WarpStretchPolicy::new(0, 20_000, 1, 1, true, 48_000, 48_000).err(),
        Some(WarpAnchorError::InvalidPolicy {
            reason: "最小局部拉伸倍率必须大于 0".to_string(),
        })
    );
    assert_eq!(
        WarpStretchPolicy::new(20_000, 10_000, 1, 1, true, 48_000, 48_000).err(),
        Some(WarpAnchorError::InvalidPolicy {
            reason: "最大局部拉伸倍率不能小于最小局部拉伸倍率".to_string(),
        })
    );
    assert!(WarpStretchPolicy::new(5_000, 20_000, 0, 1, true, 48_000, 48_000).is_err());
    assert!(WarpStretchPolicy::new(5_000, 20_000, 1, 0, true, 48_000, 48_000).is_err());
    assert!(WarpStretchPolicy::new(5_000, 20_000, 1, 1, true, 0, 48_000).is_err());
    assert!(WarpStretchPolicy::new(5_000, 20_000, 1, 1, true, 48_000, 0).is_err());
}

#[test]
fn rejects_empty_too_few_and_duplicate_ids() {
    let policy = WarpStretchPolicy::default_policy();
    assert_eq!(
        WarpAnchorMap::new(ClipId(1), policy, vec![]).err(),
        Some(WarpAnchorError::EmptyAnchors)
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true)],
        )
        .err(),
        Some(WarpAnchorError::TooFewAnchors { count: 1 })
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![
                sample_anchor(9, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(9, WarpAnchorRole::EndBoundary, 10_000, 10_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::DuplicateAnchorId {
            id: WarpAnchorId(9),
        })
    );
}

#[test]
fn enforces_boundary_roles_and_locks() {
    let policy = WarpStretchPolicy::default_policy();
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::Interior, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 48_000, 48_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::MissingStartBoundary)
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::Interior, 48_000, 48_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::MissingEndBoundary)
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, false),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 48_000, 48_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::BoundaryNotLocked {
            id: WarpAnchorId(1),
            role: WarpAnchorRole::StartBoundary,
        })
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(1),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 24_000, 24_000, true),
                sample_anchor(3, WarpAnchorRole::EndBoundary, 48_000, 48_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::BoundaryRoleMisplaced {
            id: WarpAnchorId(2),
            role: WarpAnchorRole::EndBoundary,
            index: 1,
        })
    );
}

#[test]
fn enforces_strict_monotonicity_and_minimum_gaps() {
    let policy = match WarpStretchPolicy::new(2_500, 40_000, 100, 50, true, 48_000, 48_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "策略创建失败：{err}");
            return;
        }
    };
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(2),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 500, 1_000, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 500, 2_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::NonMonotonicSource {
            prev_id: WarpAnchorId(1),
            next_id: WarpAnchorId(2),
            prev_sample: 500,
            next_sample: 500,
        })
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(2),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 1_000, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 1_000, 900, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::NonMonotonicTimeline {
            prev_id: WarpAnchorId(1),
            next_id: WarpAnchorId(2),
            prev_tick: 1_000,
            next_tick: 900,
        })
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(2),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 80, 100, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::SourceGapTooSmall {
            left_id: WarpAnchorId(1),
            right_id: WarpAnchorId(2),
            gap: 80,
            min_gap: 100,
        })
    );
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(2),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 200, 40, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::TimelineGapTooSmall {
            left_id: WarpAnchorId(1),
            right_id: WarpAnchorId(2),
            gap: 40,
            min_gap: 50,
        })
    );
}

#[test]
fn enforces_ratio_bounds_and_atomic_move_rollback() {
    let policy = match WarpStretchPolicy::new(5_000, 20_000, 1, 1, true, 48_000, 48_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "策略创建失败：{err}");
            return;
        }
    };
    let mut map = match WarpAnchorMap::new(
        ClipId(3),
        policy,
        vec![
            sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
            sample_anchor(2, WarpAnchorRole::Interior, 48_000, 48_000, false),
            sample_anchor(3, WarpAnchorRole::EndBoundary, 96_000, 96_000, true),
        ],
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "预期构建成功：{err}");
            return;
        }
    };

    assert_eq!(
        map.move_anchor_timeline(WarpAnchorId(2), 10_000).err(),
        Some(WarpAnchorError::RatioBelowMinimum {
            left_id: WarpAnchorId(1),
            right_id: WarpAnchorId(2),
            ratio_bps: 2_083,
            min_ratio_bps: 5_000,
        })
    );
    assert_eq!(
        map.get(WarpAnchorId(2)).map(|a| a.timeline_tick),
        Some(48_000)
    );

    assert_eq!(
        map.move_anchor_timeline(WarpAnchorId(2), 80_000).err(),
        Some(WarpAnchorError::RatioBelowMinimum {
            left_id: WarpAnchorId(2),
            right_id: WarpAnchorId(3),
            ratio_bps: 3_333,
            min_ratio_bps: 5_000,
        })
    );
    assert_eq!(
        map.move_anchor_timeline(WarpAnchorId(2), 100_000).err(),
        Some(WarpAnchorError::NonMonotonicTimeline {
            prev_id: WarpAnchorId(2),
            next_id: WarpAnchorId(3),
            prev_tick: 100_000,
            next_tick: 96_000,
        })
    );
    assert_eq!(
        map.clamp_timeline_range(WarpAnchorId(2)),
        Ok((24_000, 72_000))
    );
    assert!(map.move_anchor_timeline(WarpAnchorId(2), 72_000).is_ok());
    assert_eq!(
        map.get(WarpAnchorId(2)).map(|a| a.timeline_tick),
        Some(72_000)
    );
    assert_eq!(
        map.move_anchor_timeline(WarpAnchorId(1), 100).err(),
        Some(WarpAnchorError::BoundaryAnchorImmutable {
            id: WarpAnchorId(1),
            role: WarpAnchorRole::StartBoundary,
        })
    );
}

#[test]
fn detects_ratio_above_maximum() {
    let policy = match WarpStretchPolicy::new(5_000, 20_000, 1, 1, true, 48_000, 48_000) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "策略创建失败：{err}");
            return;
        }
    };
    assert_eq!(
        WarpAnchorMap::new(
            ClipId(4),
            policy,
            vec![
                sample_anchor(1, WarpAnchorRole::StartBoundary, 0, 0, true),
                sample_anchor(2, WarpAnchorRole::EndBoundary, 10_000, 25_000, true),
            ],
        )
        .err(),
        Some(WarpAnchorError::RatioAboveMaximum {
            left_id: WarpAnchorId(1),
            right_id: WarpAnchorId(2),
            ratio_bps: 25_000,
            max_ratio_bps: 20_000,
        })
    );
}

#[test]
fn insert_remove_and_lock_interior_anchors() {
    let mut map = match build_valid_map() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "构建失败：{err}");
            return;
        }
    };

    let inserted = map.insert_interior_anchor(sample_anchor(
        4,
        WarpAnchorRole::Interior,
        24_000,
        25_000,
        false,
    ));
    assert!(inserted.is_ok());
    assert_eq!(
        map.ordered_ids(),
        &[
            WarpAnchorId(1),
            WarpAnchorId(4),
            WarpAnchorId(2),
            WarpAnchorId(3)
        ]
    );
    assert_eq!(
        map.anchor_ids_by_role(WarpAnchorRole::Interior),
        BTreeSet::from([WarpAnchorId(2), WarpAnchorId(4)])
    );

    assert!(map.set_anchor_lock(WarpAnchorId(4), true).is_ok());
    assert_eq!(
        map.move_anchor_timeline(WarpAnchorId(4), 26_000).err(),
        Some(WarpAnchorError::LockedAnchorImmutable {
            id: WarpAnchorId(4),
        })
    );
    assert_eq!(
        map.remove_interior_anchor(WarpAnchorId(4)).err(),
        Some(WarpAnchorError::LockedAnchorImmutable {
            id: WarpAnchorId(4),
        })
    );
    assert!(map.set_anchor_lock(WarpAnchorId(4), false).is_ok());
    assert!(map.remove_interior_anchor(WarpAnchorId(4)).is_ok());
    assert_eq!(
        map.set_anchor_lock(WarpAnchorId(1), false).err(),
        Some(WarpAnchorError::BoundaryAnchorImmutable {
            id: WarpAnchorId(1),
            role: WarpAnchorRole::StartBoundary,
        })
    );
}

#[test]
fn maps_source_and_timeline_piecewise_linearly() {
    let mut map = match build_valid_map() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "构建失败：{err}");
            return;
        }
    };
    assert!(map.move_anchor_timeline(WarpAnchorId(2), 73_000).is_ok());
    assert_eq!(map.map_source_to_timeline(24_000), Ok(37_000));
    assert_eq!(map.map_timeline_to_source(37_000), Ok(24_000));
    assert_eq!(map.map_source_to_timeline(72_000), Ok(85_000));
    assert_eq!(map.map_timeline_to_source(85_000), Ok(72_000));
    assert_eq!(
        map.map_source_to_timeline(100_000).err(),
        Some(WarpAnchorError::SourceOutOfRange {
            source_sample: 100_000,
            start_sample: 0,
            end_sample: 96_000,
        })
    );
    assert_eq!(
        map.map_timeline_to_source(999).err(),
        Some(WarpAnchorError::TimelineOutOfRange {
            timeline_tick: 999,
            start_tick: 1_000,
            end_tick: 97_000,
        })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = WarpAnchorError::RatioAboveMaximum {
        left_id: WarpAnchorId(1),
        right_id: WarpAnchorId(2),
        ratio_bps: 45_000,
        max_ratio_bps: 40_000,
    };
    let text = err.to_string();
    assert!(text.contains("局部拉伸倍率超过上限"));
    assert!(text.contains("45000"));
    assert!(text.contains("40000"));
}
