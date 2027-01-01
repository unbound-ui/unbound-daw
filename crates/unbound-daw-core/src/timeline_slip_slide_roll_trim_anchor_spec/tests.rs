use std::collections::BTreeSet;

use super::*;

fn build_three_clip_engine(policy: EnginePolicy) -> TimelineEditEngine {
    let mut engine = TimelineEditEngine::new(policy);
    let mut zc = BTreeSet::new();
    zc.insert(390);
    zc.insert(405);
    zc.insert(595);
    zc.insert(1_410);
    zc.insert(1_598);

    assert!(
        engine
            .register_source(
                SourceMediaSpec::new(SourceMediaId(1), 4_000, 48_000).with_zero_crossings(zc)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackSpec::new(TrackId(1), "主音轨"))
            .is_ok()
    );

    let mut left = TimelineClip::new(ClipId(10), TrackId(1), SourceMediaId(1), 0, 1_000, 500);
    left.sync_point_offset_frames = 200;

    let mut middle = TimelineClip::new(ClipId(20), TrackId(1), SourceMediaId(1), 1_000, 1_000, 500);
    middle.sync_point_offset_frames = 300;

    let mut right = TimelineClip::new(ClipId(30), TrackId(1), SourceMediaId(1), 2_000, 1_000, 500);
    right.sync_point_offset_frames = 400;

    assert!(engine.add_clip(left).is_ok());
    assert!(engine.add_clip(middle).is_ok());
    assert!(engine.add_clip(right).is_ok());
    engine
}

#[test]
fn slip_clamps_to_source_handles_and_keeps_timeline_bounds() {
    let mut engine = build_three_clip_engine(EnginePolicy::default());

    let res = engine.apply_slip(SlipRequest {
        clip_id: ClipId(20),
        delta_source_frames: -900,
        sync_policy: SyncPointPolicy::PreserveTimelinePosition,
        propagate_to_group: false,
    });
    let Ok(summary) = res else {
        assert!(false, "滑移钳制应成功");
        return;
    };
    assert!(summary.clamped);
    assert_eq!(summary.applied_delta_frames, -500);
    let Some(clip) = engine.clip(ClipId(20)) else {
        assert!(false, "片段应存在");
        return;
    };
    assert_eq!(clip.timeline_start_frame, 1_000);
    assert_eq!(clip.duration_frames, 1_000);
    assert_eq!(clip.source_offset_frames, 0);
    assert_eq!(clip.sync_point_offset_frames, 300);

    let tail_res = engine.apply_slip(SlipRequest {
        clip_id: ClipId(20),
        delta_source_frames: 5_000,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    let Ok(tail_summary) = tail_res else {
        assert!(false, "尾部余量钳制应成功");
        return;
    };
    assert!(tail_summary.clamped);
    assert_eq!(tail_summary.applied_delta_frames, 3_000);
    let Some(clip_after) = engine.clip(ClipId(20)) else {
        assert!(false, "片段应存在");
        return;
    };
    assert_eq!(clip_after.source_offset_frames, 3_000);
    assert_eq!(clip_after.source_end_frame(), 4_000);
    assert!(engine.verify_invariants().is_ok());
}

#[test]
fn slip_rejects_handle_exhaustion_when_clamping_disabled() {
    let mut policy = EnginePolicy::default();
    policy.clamp_slip_to_handles = false;
    let mut engine = build_three_clip_engine(policy);
    let digest_before = engine.state_digest_fnv1a64();

    let res = engine.apply_slip(SlipRequest {
        clip_id: ClipId(20),
        delta_source_frames: -600,
        sync_policy: SyncPointPolicy::PreserveTimelinePosition,
        propagate_to_group: false,
    });
    assert!(matches!(
        res,
        Err(TimelineEditError::SourceHandleExhausted {
            clip_id: ClipId(20),
            available_frames: 500,
            requested_frames: 600
        })
    ));
    assert_eq!(engine.state_digest_fnv1a64(), digest_before);
}

#[test]
fn slide_shifts_middle_clip_trims_neighbors_and_rebuilds_crossfades() {
    let mut engine = build_three_clip_engine(EnginePolicy::default());

    let res = engine.apply_slide(SlideRequest {
        clip_id: ClipId(20),
        delta_timeline_frames: 200,
        sync_policy: SyncPointPolicy::FollowClipStart,
        propagate_to_group: false,
    });
    let Ok(summary) = res else {
        assert!(false, "滑移应成功");
        return;
    };
    assert_eq!(summary.operation, EditOperationKind::Slide);
    assert_eq!(summary.rebuilt_crossfades, 2);
    assert_eq!(summary.affected_clips.len(), 3);

    let (Some(left), Some(mid), Some(right)) = (
        engine.clip(ClipId(10)),
        engine.clip(ClipId(20)),
        engine.clip(ClipId(30)),
    ) else {
        assert!(false, "三段片段均应存在");
        return;
    };
    assert_eq!(left.duration_frames, 1_200);
    assert_eq!(mid.timeline_start_frame, 1_200);
    assert_eq!(mid.duration_frames, 1_000);
    assert_eq!(mid.source_offset_frames, 500);
    assert_eq!(mid.sync_point_offset_frames, 300);
    assert_eq!(right.timeline_start_frame, 2_200);
    assert_eq!(right.source_offset_frames, 700);
    assert_eq!(right.duration_frames, 800);
    assert!(engine.crossfades().contains_key(&(ClipId(10), ClipId(20))));
    assert!(engine.crossfades().contains_key(&(ClipId(20), ClipId(30))));
    assert!(engine.verify_invariants().is_ok());
}

#[test]
fn slide_rejects_when_neighbor_handle_exhausted_or_min_duration_violated() {
    let mut engine = build_three_clip_engine(EnginePolicy::default());
    let digest_before = engine.state_digest_fnv1a64();

    let left_fail = engine.apply_slide(SlideRequest {
        clip_id: ClipId(20),
        delta_timeline_frames: -600,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    assert!(matches!(
        left_fail,
        Err(TimelineEditError::SourceHandleExhausted {
            clip_id: ClipId(30),
            available_frames: 500,
            requested_frames: 600
        })
    ));
    assert_eq!(engine.state_digest_fnv1a64(), digest_before);

    let min_fail = engine.apply_slide(SlideRequest {
        clip_id: ClipId(20),
        delta_timeline_frames: 960,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    assert!(matches!(
        min_fail,
        Err(TimelineEditError::MinClipDurationViolated {
            clip_id: ClipId(30),
            resulting_frames: 40,
            min_frames: 64
        })
    ));
    assert_eq!(engine.state_digest_fnv1a64(), digest_before);
}

#[test]
fn roll_moves_shared_seam_and_enforces_handles_and_min_duration() {
    let mut engine = build_three_clip_engine(EnginePolicy::default());

    let res = engine.apply_roll(RollRequest {
        left_clip_id: ClipId(10),
        right_clip_id: ClipId(20),
        delta_seam_frames: -300,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    let Ok(summary) = res else {
        assert!(false, "接缝滚动应成功");
        return;
    };
    assert_eq!(summary.operation, EditOperationKind::Roll);
    let (Some(left), Some(right)) = (engine.clip(ClipId(10)), engine.clip(ClipId(20))) else {
        assert!(false, "相邻片段应存在");
        return;
    };
    assert_eq!(left.duration_frames, 700);
    assert_eq!(right.timeline_start_frame, 700);
    assert_eq!(right.source_offset_frames, 200);
    assert_eq!(right.duration_frames, 1_300);

    let fail_res = engine.apply_roll(RollRequest {
        left_clip_id: ClipId(10),
        right_clip_id: ClipId(20),
        delta_seam_frames: -250,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    assert!(matches!(
        fail_res,
        Err(TimelineEditError::SourceHandleExhausted {
            clip_id: ClipId(20),
            available_frames: 200,
            requested_frames: 250
        })
    ));

    let min_fail = engine.apply_roll(RollRequest {
        left_clip_id: ClipId(10),
        right_clip_id: ClipId(20),
        delta_seam_frames: 1_260,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    assert!(matches!(
        min_fail,
        Err(TimelineEditError::MinClipDurationViolated {
            clip_id: ClipId(20),
            resulting_frames: 40,
            min_frames: 64
        })
    ));
}

#[test]
fn trim_supports_grid_snap_zero_crossing_snap_and_sync_point_policies() {
    let mut engine = TimelineEditEngine::new(EnginePolicy::default());
    let mut zc = BTreeSet::new();
    zc.insert(398);
    zc.insert(1_404);
    assert!(
        engine
            .register_source(
                SourceMediaSpec::new(SourceMediaId(1), 4_000, 48_000).with_zero_crossings(zc)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackSpec::new(TrackId(1), "人声轨"))
            .is_ok()
    );

    let mut clip = TimelineClip::new(ClipId(1), TrackId(1), SourceMediaId(1), 1_000, 1_000, 500);
    clip.sync_point_offset_frames = 300;
    assert!(engine.add_clip(clip).is_ok());

    let res = engine.apply_trim(TrimRequest {
        clip_id: ClipId(1),
        edge: TrimEdge::Head,
        delta_frames: -95,
        sync_policy: SyncPointPolicy::PreserveTimelinePosition,
        snap: SnapConfig {
            grid_interval_frames: Some(100),
            zero_crossing_radius_frames: Some(10),
            require_zero_crossing_hit: true,
        },
        propagate_to_group: false,
    });
    let Ok(summary) = res else {
        assert!(false, "带网格与过零点吸附的头部修剪应成功");
        return;
    };
    assert!(summary.snapped_to_grid);
    assert!(summary.snapped_to_zero_crossing);
    let Some(updated) = engine.clip(ClipId(1)) else {
        assert!(false, "片段应存在");
        return;
    };
    assert_eq!(updated.timeline_start_frame, 898);
    assert_eq!(updated.source_offset_frames, 398);
    assert_eq!(updated.duration_frames, 1_102);
    assert_eq!(updated.sync_point_timeline_frame(), 1_300);

    let miss_zc = engine.apply_trim(TrimRequest {
        clip_id: ClipId(1),
        edge: TrimEdge::Tail,
        delta_frames: 200,
        sync_policy: SyncPointPolicy::PreserveTimelinePosition,
        snap: SnapConfig {
            grid_interval_frames: None,
            zero_crossing_radius_frames: Some(5),
            require_zero_crossing_hit: true,
        },
        propagate_to_group: false,
    });
    assert!(matches!(
        miss_zc,
        Err(TimelineEditError::ZeroCrossingNotFound {
            clip_id: ClipId(1),
            ..
        })
    ));
}

#[test]
fn group_linkage_commits_atomically_and_rolls_back_when_any_member_fails() {
    let mut engine = TimelineEditEngine::new(EnginePolicy::default());
    assert!(
        engine
            .register_source(SourceMediaSpec::new(SourceMediaId(1), 3_000, 48_000))
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackSpec::new(TrackId(1), "鼓组左"))
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackSpec::new(TrackId(2), "鼓组右"))
            .is_ok()
    );

    let mut members = BTreeSet::new();
    members.insert(TrackId(1));
    members.insert(TrackId(2));
    assert!(
        engine
            .add_group(EditGroupSpec::new(GroupId(7), "鼓组编组", members))
            .is_ok()
    );

    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(101),
                TrackId(1),
                SourceMediaId(1),
                0,
                1_000,
                500
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(102),
                TrackId(1),
                SourceMediaId(1),
                1_000,
                1_000,
                500
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(201),
                TrackId(2),
                SourceMediaId(1),
                0,
                1_000,
                500
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(202),
                TrackId(2),
                SourceMediaId(1),
                1_000,
                1_000,
                500
            ))
            .is_ok()
    );

    assert!(engine.set_track_locked(TrackId(2), true).is_ok());
    let digest_before = engine.state_digest_fnv1a64();
    let rev_before = engine.revision();

    let locked_fail = engine.apply_roll(RollRequest {
        left_clip_id: ClipId(101),
        right_clip_id: ClipId(102),
        delta_seam_frames: 120,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: true,
    });
    assert!(matches!(
        locked_fail,
        Err(TimelineEditError::GroupLinkageFailed {
            group_id: GroupId(7),
            track_id: TrackId(2),
            ..
        })
    ));
    assert_eq!(engine.state_digest_fnv1a64(), digest_before);
    assert_eq!(engine.revision(), rev_before);
    assert_eq!(engine.undo_depth(), 0);

    assert!(engine.set_track_locked(TrackId(2), false).is_ok());
    let ok_res = engine.apply_roll(RollRequest {
        left_clip_id: ClipId(101),
        right_clip_id: ClipId(102),
        delta_seam_frames: 120,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: true,
    });
    let Ok(summary) = ok_res else {
        assert!(false, "解锁后编组联动接缝滚动应成功");
        return;
    };
    assert_eq!(summary.affected_tracks.len(), 2);
    assert_eq!(summary.affected_clips.len(), 4);
    assert_eq!(
        engine.clip(ClipId(201)).map(|c| c.duration_frames),
        Some(1_120)
    );
    assert_eq!(
        engine.clip(ClipId(202)).map(|c| c.timeline_start_frame),
        Some(1_120)
    );
}

#[test]
fn undo_redo_roundtrip_restores_exact_state_and_fnv1a_digest() {
    let mut engine = build_three_clip_engine(EnginePolicy::default());
    let digest_0 = engine.state_digest_fnv1a64();

    let slip_res = engine.apply_slip(SlipRequest {
        clip_id: ClipId(10),
        delta_source_frames: 150,
        sync_policy: SyncPointPolicy::FollowClipStart,
        propagate_to_group: false,
    });
    let Ok(slip_summary) = slip_res else {
        assert!(false, "首次编辑应成功");
        return;
    };
    let digest_1 = slip_summary.digest_after;
    assert_ne!(digest_0, digest_1);

    let slide_res = engine.apply_slide(SlideRequest {
        clip_id: ClipId(20),
        delta_timeline_frames: -100,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        propagate_to_group: false,
    });
    let Ok(slide_summary) = slide_res else {
        assert!(false, "二次编辑应成功");
        return;
    };
    let digest_2 = slide_summary.digest_after;
    assert_ne!(digest_1, digest_2);
    assert_eq!(engine.undo_depth(), 2);
    assert_eq!(engine.redo_depth(), 0);

    let Ok(u1) = engine.undo() else {
        assert!(false, "首次撤销应成功");
        return;
    };
    assert_eq!(u1.digest_after, digest_1);
    assert_eq!(engine.state_digest_fnv1a64(), digest_1);
    assert_eq!(engine.redo_depth(), 1);

    let Ok(u2) = engine.undo() else {
        assert!(false, "二次撤销应成功");
        return;
    };
    assert_eq!(u2.digest_after, digest_0);
    assert_eq!(engine.state_digest_fnv1a64(), digest_0);
    assert!(matches!(
        engine.undo(),
        Err(TimelineEditError::EmptyUndoStack)
    ));

    let Ok(r1) = engine.redo() else {
        assert!(false, "首次重做应成功");
        return;
    };
    assert_eq!(r1.digest_after, digest_1);

    let Ok(r2) = engine.redo() else {
        assert!(false, "二次重做应成功");
        return;
    };
    assert_eq!(r2.digest_after, digest_2);
    assert!(matches!(
        engine.redo(),
        Err(TimelineEditError::EmptyRedoStack)
    ));
    assert!(engine.verify_invariants().is_ok());
}

#[test]
fn follow_source_anchor_clip_lock_and_crossfade_curves_behave_deterministically() {
    let mut linear_policy = EnginePolicy::default();
    linear_policy.default_crossfade_curve = CrossfadeCurve::Linear;
    let mut engine = build_three_clip_engine(linear_policy);
    assert_eq!(
        engine.policy().default_crossfade_curve,
        CrossfadeCurve::Linear
    );
    assert!(engine.track(TrackId(1)).is_some());
    assert!(engine.source(SourceMediaId(1)).is_some());
    assert_eq!(engine.snapshot().revision, 0);

    let ok_slip = engine.apply_slip(SlipRequest {
        clip_id: ClipId(20),
        delta_source_frames: 100,
        sync_policy: SyncPointPolicy::FollowSourceFrame,
        propagate_to_group: false,
    });
    assert!(ok_slip.is_ok());
    assert_eq!(
        engine.clip(ClipId(20)).map(|c| c.sync_point_offset_frames),
        Some(200)
    );

    let oob_slip = engine.apply_slip(SlipRequest {
        clip_id: ClipId(20),
        delta_source_frames: 300,
        sync_policy: SyncPointPolicy::FollowSourceFrame,
        propagate_to_group: false,
    });
    assert!(matches!(
        oob_slip,
        Err(TimelineEditError::SyncPointOutOfBounds {
            clip_id: ClipId(20),
            ..
        })
    ));

    assert!(engine.set_clip_locked(ClipId(20), true).is_ok());
    let locked_trim = engine.apply_trim(TrimRequest {
        clip_id: ClipId(20),
        edge: TrimEdge::Tail,
        delta_frames: -100,
        sync_policy: SyncPointPolicy::ClampInsideClip,
        snap: SnapConfig::default(),
        propagate_to_group: false,
    });
    assert!(matches!(
        locked_trim,
        Err(TimelineEditError::ClipLocked(ClipId(20)))
    ));

    let mut scurve_policy = EnginePolicy::default();
    scurve_policy.default_crossfade_curve = CrossfadeCurve::SCurve;
    let mut scurve_engine = build_three_clip_engine(scurve_policy);
    assert!(
        scurve_engine
            .apply_roll(RollRequest {
                left_clip_id: ClipId(10),
                right_clip_id: ClipId(20),
                delta_seam_frames: 50,
                sync_policy: SyncPointPolicy::ClampInsideClip,
                propagate_to_group: false,
            })
            .is_ok()
    );
    assert_eq!(
        scurve_engine
            .crossfades()
            .get(&(ClipId(10), ClipId(20)))
            .map(|s| s.curve),
        Some(CrossfadeCurve::SCurve)
    );
}

#[test]
fn seam_detection_and_chinese_error_messages_work_deterministically() {
    let mut engine = TimelineEditEngine::new(EnginePolicy::default());
    assert!(
        engine
            .register_source(SourceMediaSpec::new(SourceMediaId(1), 4_000, 48_000))
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackSpec::new(TrackId(1), "采样轨"))
            .is_ok()
    );
    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(1),
                TrackId(1),
                SourceMediaId(1),
                0,
                500,
                100
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_clip(TimelineClip::new(
                ClipId(2),
                TrackId(1),
                SourceMediaId(1),
                750,
                500,
                100
            ))
            .is_ok()
    );

    let Ok(seams) = engine.detect_track_seams(TrackId(1)) else {
        assert!(false, "接缝检测应成功");
        return;
    };
    assert_eq!(seams.len(), 1);
    assert_eq!(seams[0].relation, OverlapOrGapKind::Gap { gap_frames: 250 });

    let err = TimelineEditError::EmptyUndoStack;
    assert_eq!(err.to_string(), "撤销栈为空，无可撤销的编辑事务");
    assert_eq!(default_min_clip_duration_frames(), 64);
    assert_eq!(default_crossfade_frames(), 128);
    assert_eq!(default_max_undo_depth(), 64);
}
