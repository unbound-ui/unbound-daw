use std::collections::{BTreeMap, BTreeSet};

use super::{
    ChildClipRecord, ChildTrackId, ChildTrackRecord, ClipId, CrossfadeConstraint, FolderEditError,
    FolderEditOp, FolderEditRequest, FolderEditSnapshot, FolderEditValidator, FolderTrackId,
    FolderTrackNode, FolderTrackState, OverlapResolution, PropagationScope, TickRange,
    TrackProtection,
};

fn build_basic_snapshot() -> FolderEditSnapshot {
    let mut snapshot = FolderEditSnapshot::new(1);

    let mut direct_children = BTreeSet::new();
    direct_children.insert(ChildTrackId(10));
    direct_children.insert(ChildTrackId(11));

    snapshot.insert_folder(FolderTrackNode {
        folder_id: FolderTrackId(1),
        parent_folder_id: None,
        state: FolderTrackState::Collapsed,
        protection: TrackProtection::None,
        direct_children,
        child_folders: BTreeSet::new(),
        max_nesting_depth: 4,
    });

    let mut clips_a = BTreeMap::new();
    clips_a.insert(
        ClipId(100),
        ChildClipRecord {
            clip_id: ClipId(100),
            track_id: ChildTrackId(10),
            range: TickRange {
                start: 100,
                end: 500,
            },
            source_offset_ticks: 0,
            is_pinned: false,
            is_muted: false,
            edit_group: None,
        },
    );

    let mut auto_a = BTreeSet::new();
    auto_a.insert(200);
    auto_a.insert(300);
    auto_a.insert(700);

    snapshot.insert_track(ChildTrackRecord {
        track_id: ChildTrackId(10),
        parent_folder_id: FolderTrackId(1),
        depth: 1,
        protection: TrackProtection::None,
        clips: clips_a,
        automation_points: auto_a,
        selected_for_edit: true,
    });

    let mut clips_b = BTreeMap::new();
    clips_b.insert(
        ClipId(200),
        ChildClipRecord {
            clip_id: ClipId(200),
            track_id: ChildTrackId(11),
            range: TickRange {
                start: 150,
                end: 450,
            },
            source_offset_ticks: 50,
            is_pinned: false,
            is_muted: false,
            edit_group: None,
        },
    );

    snapshot.insert_track(ChildTrackRecord {
        track_id: ChildTrackId(11),
        parent_folder_id: FolderTrackId(1),
        depth: 1,
        protection: TrackProtection::None,
        clips: clips_b,
        automation_points: BTreeSet::new(),
        selected_for_edit: false,
    });

    snapshot
}

fn base_request(op: FolderEditOp) -> FolderEditRequest {
    FolderEditRequest {
        request_id: 42,
        folder_id: FolderTrackId(1),
        op,
        source_range: TickRange {
            start: 200,
            end: 400,
        },
        target_start_tick: match op {
            FolderEditOp::Cut => None,
            FolderEditOp::Copy | FolderEditOp::Move => Some(1000),
        },
        scope: PropagationScope::AllDirectChildren,
        overlap_resolution: OverlapResolution::RejectOverlap,
        allow_partial_locked_skip: false,
        propagate_automation: true,
        crossfade: CrossfadeConstraint::default(),
        max_affected_tracks: 64,
        max_affected_clips: 256,
        base_revision: 1,
    }
}

#[test]
fn cut_propagates_to_all_direct_children_and_conserves_duration() {
    let snapshot = build_basic_snapshot();
    let req = base_request(FolderEditOp::Cut);

    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &req) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };

    assert_eq!(plan.child_plans.len(), 2);
    assert_eq!(plan.total_affected_clips, 2);
    assert_eq!(plan.total_split_points, 4);
    assert_eq!(plan.total_automation_points, 2);
    assert_eq!(plan.resulting_revision, 2);
    assert!(!plan.is_partial_skip);

    let after = match FolderEditValidator::apply_plan_preview(&snapshot, &plan) {
        Ok(s) => s,
        Err(err) => return assert!(false, "预览应用失败: {err}"),
    };
    assert!(FolderEditValidator::verify_source_duration_conservation(
        &snapshot, &after, &plan
    ));
    assert_eq!(after.tracks[&ChildTrackId(10)].clips.len(), 2);
    assert_eq!(after.tracks[&ChildTrackId(10)].automation_points.len(), 1);
}

#[test]
fn copy_propagates_with_new_clip_ids_and_automation() {
    let snapshot = build_basic_snapshot();
    let req = base_request(FolderEditOp::Copy);

    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &req) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };

    let after = match FolderEditValidator::apply_plan_preview(&snapshot, &plan) {
        Ok(s) => s,
        Err(err) => return assert!(false, "预览应用失败: {err}"),
    };
    assert!(FolderEditValidator::verify_source_duration_conservation(
        &snapshot, &after, &plan
    ));
    assert_eq!(after.tracks[&ChildTrackId(10)].clips.len(), 2);
    assert_eq!(after.tracks[&ChildTrackId(10)].automation_points.len(), 5);
    assert!(
        after.tracks[&ChildTrackId(10)]
            .automation_points
            .contains(&1000)
    );
    assert!(
        after.tracks[&ChildTrackId(10)]
            .automation_points
            .contains(&1100)
    );
}

#[test]
fn move_propagates_and_preserves_total_duration() {
    let snapshot = build_basic_snapshot();
    let req = base_request(FolderEditOp::Move);

    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &req) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    let after = match FolderEditValidator::apply_plan_preview(&snapshot, &plan) {
        Ok(s) => s,
        Err(err) => return assert!(false, "预览应用失败: {err}"),
    };
    assert!(FolderEditValidator::verify_source_duration_conservation(
        &snapshot, &after, &plan
    ));
    assert_eq!(after.tracks[&ChildTrackId(10)].clips.len(), 3);
    assert_eq!(after.tracks[&ChildTrackId(10)].automation_points.len(), 3);
}

#[test]
fn rejects_expanded_folder() {
    let mut snapshot = build_basic_snapshot();
    if let Some(folder) = snapshot.folders.get_mut(&FolderTrackId(1)) {
        folder.state = FolderTrackState::Expanded;
    }
    let req = base_request(FolderEditOp::Cut);
    let err = FolderEditValidator::validate_and_plan(&snapshot, &req).err();
    assert_eq!(
        err,
        Some(FolderEditError::FolderNotCollapsed(FolderTrackId(1)))
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("折叠"));
    }
}

#[test]
fn rejects_revision_conflict() {
    let snapshot = build_basic_snapshot();
    let mut req = base_request(FolderEditOp::Cut);
    req.base_revision = 99;
    let err = FolderEditValidator::validate_and_plan(&snapshot, &req).err();
    assert_eq!(
        err,
        Some(FolderEditError::RevisionConflict {
            expected: 99,
            actual: 1
        })
    );
}

#[test]
fn rejects_locked_child_unless_partial_skip_enabled() {
    let mut snapshot = build_basic_snapshot();
    if let Some(track) = snapshot.tracks.get_mut(&ChildTrackId(11)) {
        track.protection = TrackProtection::Locked;
    }
    let req = base_request(FolderEditOp::Cut);
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &req).err(),
        Some(FolderEditError::ChildTrackProtected {
            track_id: ChildTrackId(11),
            protection: TrackProtection::Locked
        })
    );

    let mut req_skip = base_request(FolderEditOp::Cut);
    req_skip.allow_partial_locked_skip = true;
    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &req_skip) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert!(plan.is_partial_skip);
    assert_eq!(plan.child_plans.len(), 1);
    assert_eq!(plan.skipped_tracks.len(), 1);
    assert!(plan.skipped_tracks.contains_key(&ChildTrackId(11)));
}

#[test]
fn rejects_pinned_clip_on_cut_but_allows_copy() {
    let mut snapshot = build_basic_snapshot();
    if let Some(track) = snapshot.tracks.get_mut(&ChildTrackId(10)) {
        if let Some(clip) = track.clips.get_mut(&ClipId(100)) {
            clip.is_pinned = true;
        }
    }
    let cut_req = base_request(FolderEditOp::Cut);
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &cut_req).err(),
        Some(FolderEditError::PinnedClipBlocked {
            track_id: ChildTrackId(10),
            clip_id: ClipId(100)
        })
    );

    let copy_req = base_request(FolderEditOp::Copy);
    assert!(FolderEditValidator::validate_and_plan(&snapshot, &copy_req).is_ok());
}

#[test]
fn auto_crossfade_computes_clamped_windows() {
    let mut snapshot = build_basic_snapshot();
    if let Some(track) = snapshot.tracks.get_mut(&ChildTrackId(10)) {
        track.clips.insert(
            ClipId(101),
            ChildClipRecord {
                clip_id: ClipId(101),
                track_id: ChildTrackId(10),
                range: TickRange {
                    start: 1050,
                    end: 1350,
                },
                source_offset_ticks: 0,
                is_pinned: false,
                is_muted: false,
                edit_group: None,
            },
        );
    }

    let reject_req = base_request(FolderEditOp::Copy);
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &reject_req).err(),
        Some(FolderEditError::OverlapRejected {
            track_id: ChildTrackId(10),
            clip_id: ClipId(101)
        })
    );

    let mut fade_req = base_request(FolderEditOp::Copy);
    fade_req.overlap_resolution = OverlapResolution::AutoCrossfade;
    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &fade_req) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(plan.total_crossfade_windows, 1);
    assert_eq!(
        plan.child_plans[&ChildTrackId(10)].crossfade_windows[&ClipId(101)],
        150
    );
}

#[test]
fn detects_folder_cycle_and_nesting_depth_limit() {
    let mut snapshot = build_basic_snapshot();
    if let Some(root) = snapshot.folders.get_mut(&FolderTrackId(1)) {
        root.child_folders.insert(FolderTrackId(2));
        root.max_nesting_depth = 2;
    }
    let mut sub_children = BTreeSet::new();
    sub_children.insert(FolderTrackId(1));
    snapshot.insert_folder(FolderTrackNode {
        folder_id: FolderTrackId(2),
        parent_folder_id: Some(FolderTrackId(1)),
        state: FolderTrackState::Collapsed,
        protection: TrackProtection::None,
        direct_children: BTreeSet::new(),
        child_folders: sub_children,
        max_nesting_depth: 2,
    });

    let mut req = base_request(FolderEditOp::Cut);
    req.scope = PropagationScope::RecursiveSubtree;
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &req).err(),
        Some(FolderEditError::CycleDetected(FolderTrackId(1)))
    );
}

#[test]
fn selected_children_only_filters_target_tracks() {
    let snapshot = build_basic_snapshot();
    let mut req = base_request(FolderEditOp::Cut);
    req.scope = PropagationScope::SelectedChildrenOnly;
    let plan = match FolderEditValidator::validate_and_plan(&snapshot, &req) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外错误: {err}"),
    };
    assert_eq!(plan.child_plans.len(), 1);
    assert!(plan.child_plans.contains_key(&ChildTrackId(10)));
    assert!(!plan.child_plans.contains_key(&ChildTrackId(11)));
}

#[test]
fn rejects_duplicate_child_ownership_across_subtree() {
    let mut snapshot = build_basic_snapshot();
    if let Some(root) = snapshot.folders.get_mut(&FolderTrackId(1)) {
        root.child_folders.insert(FolderTrackId(2));
    }
    let mut dup_children = BTreeSet::new();
    dup_children.insert(ChildTrackId(10));
    snapshot.insert_folder(FolderTrackNode {
        folder_id: FolderTrackId(2),
        parent_folder_id: Some(FolderTrackId(1)),
        state: FolderTrackState::Collapsed,
        protection: TrackProtection::None,
        direct_children: dup_children,
        child_folders: BTreeSet::new(),
        max_nesting_depth: 4,
    });

    let mut req = base_request(FolderEditOp::Cut);
    req.scope = PropagationScope::RecursiveSubtree;
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &req).err(),
        Some(FolderEditError::DuplicateChildOwnership {
            track_id: ChildTrackId(10),
            existing_folder: FolderTrackId(1),
            duplicate_folder: FolderTrackId(2),
        })
    );
}

#[test]
fn rejects_same_range_move_and_overflow() {
    let snapshot = build_basic_snapshot();
    let mut same_req = base_request(FolderEditOp::Move);
    same_req.target_start_tick = Some(200);
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &same_req).err(),
        Some(FolderEditError::NoOpSameRange)
    );

    let mut overflow_req = base_request(FolderEditOp::Move);
    overflow_req.target_start_tick = Some(u64::MAX - 50);
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &overflow_req).err(),
        Some(FolderEditError::TargetTickOverflow)
    );
}

#[test]
fn enforces_affected_track_and_clip_limits() {
    let snapshot = build_basic_snapshot();
    let mut track_limit = base_request(FolderEditOp::Cut);
    track_limit.max_affected_tracks = 1;
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &track_limit).err(),
        Some(FolderEditError::AffectedTrackLimitExceeded { count: 2, limit: 1 })
    );

    let mut clip_limit = base_request(FolderEditOp::Cut);
    clip_limit.max_affected_clips = 1;
    assert_eq!(
        FolderEditValidator::validate_and_plan(&snapshot, &clip_limit).err(),
        Some(FolderEditError::AffectedClipLimitExceeded { count: 2, limit: 1 })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        FolderEditError::FolderNotFound(FolderTrackId(1)),
        FolderEditError::FolderNotCollapsed(FolderTrackId(2)),
        FolderEditError::MissingTargetStart,
        FolderEditError::TargetTickOverflow,
        FolderEditError::NoOpSameRange,
        FolderEditError::CrossfadeConstraintInvalid,
        FolderEditError::CycleDetected(FolderTrackId(3)),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
