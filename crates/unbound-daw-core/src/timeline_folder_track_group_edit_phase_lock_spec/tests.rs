use super::{
    ClipActionKind, ClipId, ClipNode, FadeSpec, FolderEditError, FolderTrackProject,
    FolderTreePolicy, GroupEditKind, GroupEditRequest, GroupId, ProtectedTrackPolicy, SkipReason,
    TimelineSpan, TrackId, TrackKind, TrackNode,
};

fn make_folder(id: u64, name: &str, parent_id: Option<u64>, collapsed: bool) -> TrackNode {
    TrackNode {
        id: TrackId(id),
        name: name.to_string(),
        kind: TrackKind::Folder,
        parent_id: parent_id.map(TrackId),
        child_ids: Vec::new(),
        collapsed,
        locked: false,
        hidden: false,
        group_id: None,
    }
}

fn make_audio_track(
    id: u64,
    name: &str,
    parent_id: Option<u64>,
    group_id: Option<u64>,
    locked: bool,
    hidden: bool,
) -> TrackNode {
    TrackNode {
        id: TrackId(id),
        name: name.to_string(),
        kind: TrackKind::Audio,
        parent_id: parent_id.map(TrackId),
        child_ids: Vec::new(),
        collapsed: false,
        locked,
        hidden,
        group_id: group_id.map(GroupId),
    }
}

fn make_clip(id: u64, track_id: u64, start: u64, end: u64, source_offset: u64) -> ClipNode {
    let span = match TimelineSpan::new(start, end) {
        Ok(value) => value,
        Err(_) => TimelineSpan {
            start_sample: start,
            end_sample: start.saturating_add(1),
        },
    };
    ClipNode {
        id: ClipId(id),
        track_id: TrackId(track_id),
        span,
        source_offset_samples: source_offset,
        fade: FadeSpec::default(),
        phase_anchor_sample: start,
    }
}

fn build_drum_project() -> FolderTrackProject {
    let mut project = FolderTrackProject::new(FolderTreePolicy::default());
    let _ = project.add_track(make_folder(1, "鼓组总文件夹", None, false));
    let _ = project.add_track(make_folder(2, "近场话筒", Some(1), false));
    let _ = project.add_track(make_audio_track(
        10,
        "底鼓",
        Some(2),
        Some(100),
        false,
        false,
    ));
    let _ = project.add_track(make_audio_track(
        11,
        "军鼓",
        Some(2),
        Some(100),
        false,
        false,
    ));
    let _ = project.add_track(make_audio_track(
        12,
        "房间话筒",
        Some(1),
        Some(100),
        false,
        false,
    ));

    let _ = project.add_clip(make_clip(1, 10, 1000, 5000, 200));
    let _ = project.add_clip(make_clip(2, 11, 1000, 5000, 200));
    let _ = project.add_clip(make_clip(3, 12, 1200, 5400, 400));
    project
}

#[test]
fn hierarchy_validation_detects_cycle_and_depth_limit() {
    let mut cycle_project = FolderTrackProject::new(FolderTreePolicy::default());
    assert!(
        cycle_project
            .add_track(make_folder(1, "甲", Some(2), false))
            .is_ok()
    );
    assert!(
        cycle_project
            .add_track(make_folder(2, "乙", Some(1), false))
            .is_ok()
    );
    assert!(matches!(
        cycle_project.validate_hierarchy(),
        Err(FolderEditError::CycleDetected { .. })
    ));

    let mut deep_policy = FolderTreePolicy::default();
    deep_policy.max_depth = 2;
    let mut deep_project = FolderTrackProject::new(deep_policy);
    assert!(
        deep_project
            .add_track(make_folder(1, "层0", None, false))
            .is_ok()
    );
    assert!(
        deep_project
            .add_track(make_folder(2, "层1", Some(1), false))
            .is_ok()
    );
    assert!(
        deep_project
            .add_track(make_folder(3, "层2", Some(2), false))
            .is_ok()
    );
    assert!(
        deep_project
            .add_track(make_audio_track(4, "超深音轨", Some(3), None, false, false))
            .is_ok()
    );
    assert!(matches!(
        deep_project.validate_hierarchy(),
        Err(FolderEditError::MaxDepthExceeded {
            depth: 3,
            max_depth: 2,
            ..
        })
    ));
}

#[test]
fn folder_overview_aggregates_nested_clips_and_respects_hidden_policy() {
    let mut project = build_drum_project();
    assert!(project.set_track_hidden(TrackId(12), true).is_ok());

    let overview = match project.aggregate_folder_overview(TrackId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(overview.folder_id, TrackId(1));
    assert_eq!(overview.span.start_sample, 1000);
    assert_eq!(overview.span.end_sample, 5000);
    assert_eq!(overview.source_clip_count, 2);
    assert_eq!(overview.included_track_ids, vec![TrackId(10), TrackId(11)]);
    assert_eq!(overview.skipped_hidden_track_ids, vec![TrackId(12)]);
}

#[test]
fn collapse_hides_descendant_tracks_from_visible_list() {
    let mut project = build_drum_project();
    assert!(project.set_folder_collapsed(TrackId(2), true).is_ok());

    let visible = match project.visible_tracks() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(visible.contains(&TrackId(1)));
    assert!(visible.contains(&TrackId(2)));
    assert!(visible.contains(&TrackId(12)));
    assert!(!visible.contains(&TrackId(10)));
    assert!(!visible.contains(&TrackId(11)));
}

#[test]
fn group_edit_split_move_trim_fade_fanout_keeps_zero_phase_drift() {
    let mut project = build_drum_project();
    let target_span = match TimelineSpan::new(1000, 5400) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let move_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span,
        operation: GroupEditKind::Move { delta_samples: 500 },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    let move_plan = match project.apply_group_edit(&move_req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(move_plan.actions.len(), 3);
    assert!(
        move_plan
            .phase_report
            .as_ref()
            .is_some_and(|r| r.zero_drift)
    );
    assert_eq!(
        project.clip(ClipId(1)).map(|c| c.span.start_sample),
        Some(1500)
    );
    assert_eq!(
        project.clip(ClipId(3)).map(|c| c.span.start_sample),
        Some(1700)
    );

    let shifted_span = match TimelineSpan::new(1500, 5900) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let split_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span: shifted_span,
        operation: GroupEditKind::Split { cut_sample: 3000 },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    let split_plan = match project.apply_group_edit(&split_req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(split_plan.actions.len(), 3);
    assert!(
        split_plan
            .phase_report
            .as_ref()
            .is_some_and(|r| r.zero_drift)
    );
    assert_eq!(project.clips_on_track(TrackId(10)).len(), 2);
    assert_eq!(project.clips_on_track(TrackId(11)).len(), 2);
    assert_eq!(project.clips_on_track(TrackId(12)).len(), 2);
    assert!(split_plan.actions.iter().all(|a| matches!(
        a.action,
        ClipActionKind::Split {
            cut_sample: 3000,
            ..
        }
    )));

    let left_span = match TimelineSpan::new(1500, 3000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let drifted_trim_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span: left_span,
        operation: GroupEditKind::TrimStart {
            new_start_sample: 1800,
        },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    assert!(matches!(
        project.apply_group_edit(&drifted_trim_req),
        Err(FolderEditError::PhaseDriftDetected {
            track_id: TrackId(12),
            drift_samples: 200,
        })
    ));

    let unlocked_trim_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span: left_span,
        operation: GroupEditKind::TrimStart {
            new_start_sample: 1800,
        },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: false,
    };
    let trim_start_plan = match project.apply_group_edit(&unlocked_trim_req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(trim_start_plan.actions.len(), 3);
    assert!(trim_start_plan.phase_report.is_none());
    assert_eq!(
        project.clip(ClipId(1)).map(|c| c.source_offset_samples),
        Some(500)
    );

    let trim_end_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span: left_span,
        operation: GroupEditKind::TrimEnd {
            new_end_sample: 2800,
        },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    assert!(project.apply_group_edit(&trim_end_req).is_ok());

    let fade_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span: left_span,
        operation: GroupEditKind::Fade {
            fade_in_samples: 120,
            fade_out_samples: 180,
        },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    let fade_plan = match project.apply_group_edit(&fade_req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(fade_plan.actions.len(), 3);
    assert_eq!(
        project.clip(ClipId(1)).map(|c| c.fade),
        Some(FadeSpec {
            fade_in_samples: 120,
            fade_out_samples: 180,
        })
    );
}

#[test]
fn locked_and_hidden_child_tracks_support_block_and_skip_policies() {
    let mut project = build_drum_project();
    assert!(project.set_track_locked(TrackId(11), true).is_ok());
    assert!(project.set_track_hidden(TrackId(12), true).is_ok());

    let target_span = match TimelineSpan::new(1000, 5400) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let blocked_locked_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span,
        operation: GroupEditKind::Move { delta_samples: 100 },
        locked_policy: ProtectedTrackPolicy::Block,
        hidden_policy: ProtectedTrackPolicy::Skip,
        phase_lock_enabled: true,
    };
    assert!(matches!(
        project.apply_group_edit(&blocked_locked_req),
        Err(FolderEditError::BlockedByLockedTrack {
            track_id: TrackId(11)
        })
    ));

    let blocked_hidden_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span,
        operation: GroupEditKind::Move { delta_samples: 100 },
        locked_policy: ProtectedTrackPolicy::Skip,
        hidden_policy: ProtectedTrackPolicy::Block,
        phase_lock_enabled: true,
    };
    assert!(matches!(
        project.apply_group_edit(&blocked_hidden_req),
        Err(FolderEditError::BlockedByHiddenTrack {
            track_id: TrackId(12)
        })
    ));

    let skip_req = GroupEditRequest {
        group_id: GroupId(100),
        initiator_track_id: TrackId(10),
        target_span,
        operation: GroupEditKind::Move { delta_samples: 250 },
        locked_policy: ProtectedTrackPolicy::Skip,
        hidden_policy: ProtectedTrackPolicy::Skip,
        phase_lock_enabled: true,
    };
    let plan = match project.apply_group_edit(&skip_req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(plan.actions.len(), 1);
    assert_eq!(plan.actions[0].track_id, TrackId(10));
    assert_eq!(plan.skipped_tracks.len(), 2);
    assert_eq!(plan.skipped_tracks[0].track_id, TrackId(11));
    assert_eq!(plan.skipped_tracks[0].reason, SkipReason::Locked);
    assert_eq!(plan.skipped_tracks[1].track_id, TrackId(12));
    assert_eq!(plan.skipped_tracks[1].reason, SkipReason::Hidden);
    assert_eq!(
        project.clip(ClipId(1)).map(|c| c.span.start_sample),
        Some(1250)
    );
    assert_eq!(
        project.clip(ClipId(2)).map(|c| c.span.start_sample),
        Some(1000)
    );
    assert_eq!(
        project.clip(ClipId(3)).map(|c| c.span.start_sample),
        Some(1200)
    );
}
