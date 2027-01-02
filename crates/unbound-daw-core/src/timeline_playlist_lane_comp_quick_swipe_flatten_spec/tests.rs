use super::*;

fn must<T, E: fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {:?}", err);
            unreachable_never()
        }
    }
}

fn unreachable_never<T>() -> T {
    loop {}
}

fn build_demo_playlist() -> Playlist {
    let pid = must(PlaylistId::new(1));
    let tid = must(TrackId::new(10));
    let mut pl = must(Playlist::new(pid, tid, String::from("主唱录制列表"), 48000));

    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));
    let l3 = must(LaneId::new(3));

    let mut lane1 = must(PlaylistLane::new(
        l1,
        String::from("Take 1"),
        LaneKind::Take,
        0,
    ));
    let mut lane2 = must(PlaylistLane::new(
        l2,
        String::from("Take 2"),
        LaneKind::Take,
        1,
    ));
    let mut lane3 = must(PlaylistLane::new(
        l3,
        String::from("Take 3"),
        LaneKind::Take,
        2,
    ));

    let c1 = must(TakeClip::new(
        must(TakeClipId::new(101)),
        String::from("主唱第一遍"),
        must(SampleRange::new(0, 48000)),
        1001,
        10,
    ));
    let mut c2 = must(TakeClip::new(
        must(TakeClipId::new(201)),
        String::from("主唱第二遍"),
        must(SampleRange::new(0, 48000)),
        1002,
        20,
    ));
    c2.quality = ClipQualityTag::Favorite;
    let mut c3 = must(TakeClip::new(
        must(TakeClipId::new(301)),
        String::from("主唱第三遍"),
        must(SampleRange::new(8000, 40000)),
        1003,
        30,
    ));
    c3.gain_db = 2.5;

    must(lane1.insert_clip(c1));
    must(lane2.insert_clip(c2));
    must(lane3.insert_clip(c3));
    must(pl.add_lane(lane1));
    must(pl.add_lane(lane2));
    must(pl.add_lane(lane3));
    pl
}

#[test]
fn id_and_range_validation_rules() {
    assert!(TrackId::new(0).is_err());
    assert!(PlaylistId::new(0).is_err());
    assert!(LaneId::new(0).is_err());
    assert!(TakeClipId::new(0).is_err());
    assert!(SwipeRegionId::new(0).is_err());
    assert!(CompVersionId::new(0).is_err());
    assert!(ArchiveId::new(0).is_err());

    let r1 = must(SampleRange::new(100, 500));
    let r2 = must(SampleRange::new(300, 700));
    let r3 = must(SampleRange::new(500, 900));
    assert!(r1.overlaps(r2));
    assert!(!r1.overlaps(r3));
    assert!(r1.touches(r3));
    assert_eq!(r1.intersection(r2), Some(must(SampleRange::new(300, 500))));
    assert_eq!(r1.subtract(r2), vec![must(SampleRange::new(100, 300))]);
    assert!(SampleRange::new(500, 500).is_err());
    assert!(SampleRange::new(600, 500).is_err());
}

#[test]
fn lane_clip_overlap_and_lock_guards() {
    let l1 = must(LaneId::new(1));
    let mut lane = must(PlaylistLane::new(
        l1,
        String::from("吉他轨"),
        LaneKind::Take,
        0,
    ));
    let clip_a = must(TakeClip::new(
        must(TakeClipId::new(1)),
        String::from("前奏"),
        must(SampleRange::new(0, 10000)),
        11,
        1,
    ));
    let clip_b = must(TakeClip::new(
        must(TakeClipId::new(2)),
        String::from("重叠段"),
        must(SampleRange::new(5000, 15000)),
        12,
        2,
    ));
    must(lane.insert_clip(clip_a));
    assert!(matches!(
        lane.insert_clip(clip_b),
        Err(CompSpecError::ClipOverlap { .. })
    ));

    lane.locked = true;
    let clip_c = must(TakeClip::new(
        must(TakeClipId::new(3)),
        String::from("锁定写入"),
        must(SampleRange::new(12000, 20000)),
        13,
        3,
    ));
    assert!(matches!(
        lane.insert_clip(clip_c),
        Err(CompSpecError::LaneLocked(1))
    ));
}

#[test]
fn clip_split_preserves_source_offset_continuity() {
    let clip = must(TakeClip::new(
        must(TakeClipId::new(50)),
        String::from("主旋律"),
        must(SampleRange::new(1000, 9000)),
        777,
        5,
    ));
    let (left, right) = must(clip.split_at(4000, must(TakeClipId::new(51))));
    assert_eq!(left.range.len(), 3000);
    assert_eq!(right.range.len(), 5000);
    assert_eq!(left.source_offset_samples, 0);
    assert_eq!(right.source_offset_samples, 3000);
    assert!(clip.split_at(1000, must(TakeClipId::new(52))).is_err());
    assert!(clip.split_at(9000, must(TakeClipId::new(53))).is_err());
}

#[test]
fn quick_swipe_comp_and_merge_same_source() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));
    let l3 = must(LaneId::new(3));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 48000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    assert_eq!(pl.active_segments().len(), 1);

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l2,
        target_range: must(SampleRange::new(12000, 24000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    assert_eq!(pl.active_segments().len(), 3);
    assert_eq!(pl.active_segments()[0].lane_id, l1);
    assert_eq!(pl.active_segments()[1].lane_id, l2);
    assert_eq!(pl.active_segments()[2].lane_id, l1);

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l3,
        target_range: must(SampleRange::new(18000, 30000)),
        snap_mode: SnapMode::GridSamples(1000),
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    let audit = pl.audit_active_comp();
    assert_eq!(audit.coverage_permille, 1000);
    assert_eq!(audit.covered_samples, 48000);
    assert!(audit.crossfade_count >= 2);
}

#[test]
fn quick_swipe_respects_pinned_segments() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));

    let inserted = must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 24000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    must(pl.set_swipe_pinned(inserted[0], true));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l2,
        target_range: must(SampleRange::new(0, 48000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: true,
        default_crossfade: CrossfadeSpec::default(),
    }));

    assert_eq!(pl.active_segments().len(), 2);
    assert_eq!(pl.active_segments()[0].lane_id, l1);
    assert_eq!(
        pl.active_segments()[0].range,
        must(SampleRange::new(0, 24000))
    );
    assert_eq!(pl.active_segments()[1].lane_id, l2);
    assert_eq!(
        pl.active_segments()[1].range,
        must(SampleRange::new(24000, 48000))
    );
}

#[test]
fn move_swipe_boundary_and_outside_clip_rejection() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l3 = must(LaneId::new(3));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 20000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l3,
        target_range: must(SampleRange::new(20000, 36000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));

    let left_id = pl.active_segments()[0].id;
    let right_id = pl.active_segments()[1].id;
    must(pl.move_swipe_boundary(left_id, right_id, 16000));
    assert_eq!(pl.active_segments()[0].range.end(), 16000);
    assert_eq!(pl.active_segments()[1].range.start(), 16000);

    let bad = pl.move_swipe_boundary(left_id, right_id, 4000);
    assert!(matches!(bad, Err(CompSpecError::SwipeOutsideClip { .. })));
}

#[test]
fn comp_version_save_switch_diff_and_delete() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));

    must(pl.promote_lane_full_range(l1));
    let v2 = must(CompVersionId::new(2));
    must(pl.save_comp_version(v2, String::from("备选版本"), String::from("纯 Take 1"), 100));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l2,
        target_range: must(SampleRange::new(0, 24000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    let v1 = must(CompVersionId::new(1));
    let diff = must(pl.compare_comp_versions(v1, v2));
    assert!(!diff.identical);
    assert!(diff.added_segments > 0 || diff.removed_segments > 0);

    let v3 = must(CompVersionId::new(3));
    must(pl.duplicate_comp_version(v2, v3, String::from("副本版本"), 200));
    must(pl.switch_comp_version(v2));
    assert!(matches!(
        pl.delete_comp_version(v2),
        Err(CompSpecError::CannotDeleteActiveVersion(2))
    ));
    must(pl.delete_comp_version(v3));
}

#[test]
fn auto_select_best_lane_prefers_favorite_tag() {
    let pl = build_demo_playlist();
    let l2 = must(LaneId::new(2));
    let chosen = pl.auto_select_best_lane_for_range(must(SampleRange::new(10000, 20000)));
    assert_eq!(chosen, Some(l2));
}

#[test]
fn crossfade_curves_endpoints_and_equal_power_unity() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::EqualGain,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::CosineHalf,
    ];
    for curve in curves {
        let (o0, i0) = curve.evaluate_pair(0.0);
        let (o1, i1) = curve.evaluate_pair(1.0);
        assert!((o0 - 1.0).abs() < 1e-9);
        assert!(i0.abs() < 1e-9);
        assert!(o1.abs() < 1e-9);
        assert!((i1 - 1.0).abs() < 1e-9);
    }
    let (om, im) = CrossfadeCurve::EqualPower.evaluate_pair(0.5);
    let power = om * om + im * im;
    assert!((power - 1.0).abs() < 1e-9);
}

#[test]
fn flatten_and_archive_restore_roundtrip() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));
    let l3 = must(LaneId::new(3));
    let out_lane = must(LaneId::new(99));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 48000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l2,
        target_range: must(SampleRange::new(10000, 26000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l3,
        target_range: must(SampleRange::new(26000, 38000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));

    let options = FlattenOptions {
        mode: FlattenMode::FlattenAndArchiveOriginals,
        bake_gain_trim: true,
        bake_crossfades: true,
        preserve_locked_lanes: true,
        archive_label: String::from("主唱最终归档"),
        min_segment_samples: 64,
        created_at_tick: 500,
    };

    let plan = must(pl.preview_flatten(&options));
    assert_eq!(plan.total_samples, 48000);
    assert_eq!(plan.clips.len(), 4);
    assert_eq!(plan.archived_lane_ids.len(), 3);

    let receipt = must(pl.execute_flatten(out_lane, &options));
    assert_eq!(receipt.output_clip_count, 4);
    assert_eq!(receipt.archived_lane_count, 3);
    assert_eq!(pl.lanes.len(), 1);
    assert!(pl.lanes.contains_key(&out_lane));
    assert_eq!(pl.archive_count(), 1);

    let archive_id = match receipt.archive_id {
        Some(id) => id,
        None => {
            assert!(false, "应当生成归档记录");
            unreachable_never()
        }
    };
    must(pl.verify_archive_integrity(archive_id));
    let restored = must(pl.restore_from_archive(archive_id));
    assert_eq!(restored, 3);
    assert!(pl.lanes.contains_key(&l1));
    assert!(pl.lanes.contains_key(&l2));
    assert!(pl.lanes.contains_key(&l3));
}

#[test]
fn flatten_keep_muted_backup_and_merge_contiguous() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let out_lane = must(LaneId::new(88));

    must(pl.split_take_clip(
        l1,
        must(TakeClipId::new(101)),
        24000,
        must(TakeClipId::new(102)),
    ));
    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 48000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));

    let options = FlattenOptions {
        mode: FlattenMode::FlattenAndMergeContiguous,
        bake_gain_trim: true,
        bake_crossfades: false,
        preserve_locked_lanes: true,
        archive_label: String::from("合并测试"),
        min_segment_samples: 16,
        created_at_tick: 800,
    };
    let plan = must(pl.preview_flatten(&options));
    assert_eq!(plan.clips.len(), 1);
    assert_eq!(plan.clips[0].merged_from_count, 2);

    let backup_opts = FlattenOptions {
        mode: FlattenMode::FlattenKeepMutedBackup,
        ..options
    };
    let receipt = must(pl.execute_flatten(out_lane, &backup_opts));
    assert_eq!(receipt.archived_lane_count, 3);
    let lane1 = match pl.lanes.get(&l1) {
        Some(l) => l,
        None => {
            assert!(false, "备份泳道应被保留");
            unreachable_never()
        }
    };
    assert!(lane1.muted);
    assert_eq!(lane1.kind, LaneKind::ArchivedBackup);
}

#[test]
fn undo_redo_and_canonical_summary() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let initial_undo = pl.undo_depth();

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 24000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: true,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    assert_eq!(pl.undo_depth(), initial_undo + 1);
    assert_eq!(pl.active_segments().len(), 1);

    must(pl.undo());
    assert_eq!(pl.active_segments().len(), 0);
    assert_eq!(pl.redo_depth(), 1);

    must(pl.redo());
    assert_eq!(pl.active_segments().len(), 1);

    let summary = pl.export_canonical_summary();
    assert!(summary.contains("主唱录制列表"));
    assert!(summary.contains("48000Hz"));
}

#[test]
fn audit_detects_gap_muted_lane_and_rejected_clip() {
    let mut pl = build_demo_playlist();
    let l1 = must(LaneId::new(1));
    let l2 = must(LaneId::new(2));
    must(pl.tag_clip_quality(l1, must(TakeClipId::new(101)), ClipQualityTag::Rejected));
    must(pl.set_lane_muted(l2, true));

    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l1,
        target_range: must(SampleRange::new(0, 10000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: false,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));
    must(pl.apply_quick_swipe(QuickSwipeGesture {
        lane_id: l2,
        target_range: must(SampleRange::new(20000, 30000)),
        snap_mode: SnapMode::Free,
        auto_crossfade: false,
        preserve_pinned: false,
        default_crossfade: CrossfadeSpec::default(),
    }));

    let report = pl.audit_active_comp();
    assert!(!report.is_clean());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == CompAuditIssueKind::GapInCoverage)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == CompAuditIssueKind::MutedSourceLane)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == CompAuditIssueKind::RejectedClipSelected)
    );
}
