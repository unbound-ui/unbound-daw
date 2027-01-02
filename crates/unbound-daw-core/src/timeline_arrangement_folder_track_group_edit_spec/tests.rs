use super::{
    ArrangementSpecConfig, ClipId, ClipItem, ClipRange, EditGroup, EditMode, FadeCurve,
    FolderCollapseMode, FolderGroupEditError, FolderId, FolderNode, FolderTrackArrangement,
    GroupEditCommand, GroupId, GroupSyncAttribute, LockConflictPolicy, TrackFlags, TrackId,
    TrackKind, TrackNode,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_clip(
    id: u64,
    track_id: u64,
    name: &str,
    start: u64,
    len: u64,
) -> Result<ClipItem, FolderGroupEditError> {
    Ok(ClipItem {
        id: ClipId(id),
        track_id: TrackId(track_id),
        name: name.to_string(),
        range: ClipRange::new(start, len)?,
        source_offset_tick: 0,
        fade_in_tick: 0,
        fade_out_tick: 0,
        fade_in_curve: FadeCurve::EqualPower,
        fade_out_curve: FadeCurve::EqualPower,
        muted: false,
        locked: false,
        gain_mb: 0,
        automation_points: BTreeMap::new(),
    })
}

fn build_demo_arrangement() -> Result<FolderTrackArrangement, FolderGroupEditError> {
    let mut arr = FolderTrackArrangement::new(ArrangementSpecConfig::default())?;
    arr.add_folder(FolderNode::new(FolderId(1), "鼓组".to_string(), 0)?)?;
    let mut sub = FolderNode::new(FolderId(2), "军鼓子组".to_string(), 1)?;
    sub.parent_folder = Some(FolderId(1));
    arr.add_folder(sub)?;

    let mut t1 = TrackNode::new(TrackId(10), "底鼓".to_string(), TrackKind::Audio, 0)?;
    t1.parent_folder = Some(FolderId(1));
    arr.add_track(t1)?;

    let mut t2 = TrackNode::new(TrackId(20), "军鼓上麦".to_string(), TrackKind::Audio, 1)?;
    t2.parent_folder = Some(FolderId(2));
    arr.add_track(t2)?;

    let mut t3 = TrackNode::new(TrackId(30), "贝斯".to_string(), TrackKind::Instrument, 2)?;
    t3.parent_folder = None;
    arr.add_track(t3)?;

    let mut g = EditGroup::new(GroupId(100), "鼓组联动".to_string())?;
    g.member_folders.insert(FolderId(1));
    g.synced_attrs.insert(GroupSyncAttribute::Mute);
    g.synced_attrs.insert(GroupSyncAttribute::Color);
    g.synced_attrs.insert(GroupSyncAttribute::Height);
    arr.add_group(g)?;
    arr.set_folder_linked_group(FolderId(1), Some(GroupId(100)))?;

    let mut c1 = make_clip(1, 10, "底鼓主段", 480, 1920)?;
    c1.automation_points.insert(240, -100);
    c1.automation_points.insert(1200, 200);
    arr.add_clip(c1)?;

    let mut c2 = make_clip(2, 20, "军鼓主段", 480, 1920)?;
    c2.automation_points.insert(960, 150);
    arr.add_clip(c2)?;

    let c3 = make_clip(3, 30, "贝斯主段", 960, 960)?;
    arr.add_clip(c3)?;
    Ok(arr)
}

#[test]
fn hierarchy_cycle_and_depth_guard() -> Result<(), FolderGroupEditError> {
    let mut cfg = ArrangementSpecConfig::default();
    cfg.max_folder_depth = 2;
    let mut arr = FolderTrackArrangement::new(cfg)?;
    arr.add_folder(FolderNode::new(FolderId(1), "根".to_string(), 0)?)?;
    let mut f2 = FolderNode::new(FolderId(2), "子".to_string(), 1)?;
    f2.parent_folder = Some(FolderId(1));
    arr.add_folder(f2)?;

    let mut f3 = FolderNode::new(FolderId(3), "孙".to_string(), 2)?;
    f3.parent_folder = Some(FolderId(2));
    let depth_err = arr.add_folder(f3);
    assert!(matches!(
        depth_err,
        Err(FolderGroupEditError::FolderDepthExceeded { .. })
    ));

    let cycle_err = arr.set_folder_parent(FolderId(1), Some(FolderId(2)));
    assert!(matches!(
        cycle_err,
        Err(FolderGroupEditError::FolderCycleDetected(1))
    ));
    Ok(())
}

#[test]
fn folder_summary_and_collapse_mode() -> Result<(), FolderGroupEditError> {
    let mut arr = build_demo_arrangement()?;
    arr.set_folder_collapse_mode(FolderId(1), FolderCollapseMode::CollapsedSummary)?;
    let summary = arr.folder_summary(FolderId(1))?;
    assert_eq!(summary.collapse_mode, FolderCollapseMode::CollapsedSummary);
    assert_eq!(summary.descendant_folder_count, 1);
    assert_eq!(summary.descendant_track_count, 2);
    assert_eq!(summary.total_clip_count, 2);
    assert_eq!(summary.earliest_start_tick, Some(480));
    assert_eq!(summary.latest_end_tick, Some(2400));
    assert_eq!(summary.clip_spans.len(), 2);
    Ok(())
}

#[test]
fn linked_split_and_undo_redo_exact_fingerprint() -> Result<(), FolderGroupEditError> {
    let mut arr = build_demo_arrangement()?;
    let fp0 = arr.state_fingerprint();
    let mut seed = BTreeSet::new();
    seed.insert(TrackId(10));

    let report = arr.apply_group_edit(
        &seed,
        GroupEditCommand::SplitAt {
            split_tick: 1440,
            next_clip_id_seed: 50,
        },
    )?;
    assert_eq!(report.applied_tracks, 2);
    assert_eq!(report.created_clips, 2);
    assert_eq!(report.before_fingerprint, fp0);
    assert_ne!(report.after_fingerprint, fp0);

    let t1 = arr
        .tracks()
        .get(&TrackId(10))
        .ok_or(FolderGroupEditError::TrackNotFound(10))?;
    assert_eq!(t1.clips.len(), 2);
    let left = t1
        .clips
        .get(&ClipId(1))
        .ok_or(FolderGroupEditError::ClipNotFound(1))?;
    assert_eq!(left.range.length_tick, 960);
    assert_eq!(left.automation_points.get(&240), Some(&-100));
    assert!(!left.automation_points.contains_key(&1200));

    let right = t1
        .clips
        .get(&ClipId(50))
        .ok_or(FolderGroupEditError::ClipNotFound(50))?;
    assert_eq!(right.range.start_tick, 1440);
    assert_eq!(right.source_offset_tick, 960);
    assert_eq!(right.automation_points.get(&240), Some(&200));

    let t3 = arr
        .tracks()
        .get(&TrackId(30))
        .ok_or(FolderGroupEditError::TrackNotFound(30))?;
    assert_eq!(t3.clips.len(), 1);

    let undo_out = arr.undo()?;
    assert_eq!(undo_out.after_fingerprint, fp0);
    assert_eq!(arr.state_fingerprint(), fp0);

    let redo_out = arr.redo()?;
    assert_eq!(redo_out.after_fingerprint, report.after_fingerprint);
    Ok(())
}

#[test]
fn move_grid_shuffle_and_ripple_all() -> Result<(), FolderGroupEditError> {
    let mut arr = build_demo_arrangement()?;
    let mut seed = BTreeSet::new();
    seed.insert(TrackId(10));

    let _ = arr.apply_group_edit(
        &seed,
        GroupEditCommand::MoveRange {
            source_start: 0,
            source_end: 3000,
            delta_tick: 250,
            mode: EditMode::Grid,
        },
    )?;
    let t1 = arr
        .tracks()
        .get(&TrackId(10))
        .ok_or(FolderGroupEditError::TrackNotFound(10))?;
    let c1 = t1
        .clips
        .get(&ClipId(1))
        .ok_or(FolderGroupEditError::ClipNotFound(1))?;
    assert_eq!(c1.range.start_tick, 960);

    let _ = arr.apply_group_edit(
        &seed,
        GroupEditCommand::MoveRange {
            source_start: 0,
            source_end: 4000,
            delta_tick: 480,
            mode: EditMode::RippleAll,
        },
    )?;
    let t3 = arr
        .tracks()
        .get(&TrackId(30))
        .ok_or(FolderGroupEditError::TrackNotFound(30))?;
    let c3 = t3
        .clips
        .get(&ClipId(3))
        .ok_or(FolderGroupEditError::ClipNotFound(3))?;
    assert_eq!(c3.range.start_tick, 1440);

    let _ = arr.apply_group_edit(
        &seed,
        GroupEditCommand::MoveRange {
            source_start: 0,
            source_end: 4000,
            delta_tick: 0,
            mode: EditMode::Shuffle,
        },
    )?;
    let t1_after = arr
        .tracks()
        .get(&TrackId(10))
        .ok_or(FolderGroupEditError::TrackNotFound(10))?;
    let c1_after = t1_after
        .clips
        .get(&ClipId(1))
        .ok_or(FolderGroupEditError::ClipNotFound(1))?;
    assert_eq!(c1_after.range.start_tick, 0);
    Ok(())
}

#[test]
fn lock_and_freeze_policies() -> Result<(), FolderGroupEditError> {
    let mut arr = build_demo_arrangement()?;
    let mut locked_flags = TrackFlags::default();
    locked_flags.locked = true;
    arr.set_track_flags(TrackId(20), locked_flags)?;

    let mut seed = BTreeSet::new();
    seed.insert(TrackId(10));
    let rej = arr.plan_group_edit(&seed, &GroupEditCommand::ToggleMute { muted: true });
    assert!(matches!(
        rej,
        Err(FolderGroupEditError::LockedTrackConflict(20))
    ));

    let mut arr2 = build_demo_arrangement()?;
    arr2.set_track_flags(TrackId(20), locked_flags)?;
    let mut g2 = EditGroup::new(GroupId(200), "跳过锁定".to_string())?;
    g2.member_tracks.insert(TrackId(10));
    g2.member_tracks.insert(TrackId(20));
    g2.synced_attrs.insert(GroupSyncAttribute::Mute);
    g2.lock_policy = LockConflictPolicy::SkipLockedTracks;
    arr2.add_group(g2)?;
    let report = arr2.apply_group_edit(&seed, GroupEditCommand::ToggleMute { muted: true })?;
    assert_eq!(report.applied_tracks, 1);
    assert_eq!(report.skipped_locked_tracks, 1);
    let t1 = arr2
        .tracks()
        .get(&TrackId(10))
        .ok_or(FolderGroupEditError::TrackNotFound(10))?;
    let t2 = arr2
        .tracks()
        .get(&TrackId(20))
        .ok_or(FolderGroupEditError::TrackNotFound(20))?;
    assert!(t1.flags.muted);
    assert!(!t2.flags.muted);

    let mut frozen_flags = TrackFlags::default();
    frozen_flags.frozen = true;
    arr2.set_track_flags(TrackId(10), frozen_flags)?;
    let frz = arr2.plan_group_edit(
        &seed,
        &GroupEditCommand::SplitAt {
            split_tick: 1000,
            next_clip_id_seed: 90,
        },
    );
    assert!(matches!(
        frz,
        Err(FolderGroupEditError::FrozenTrackConflict(10))
    ));
    Ok(())
}

#[test]
fn delete_range_ripple_trim_fade_and_rollback() -> Result<(), FolderGroupEditError> {
    let mut arr = build_demo_arrangement()?;
    let mut seed = BTreeSet::new();
    seed.insert(TrackId(10));
    let fp0 = arr.state_fingerprint();

    let r1 = arr.apply_group_edit(
        &seed,
        GroupEditCommand::SetFade {
            range_start: 0,
            range_end: 3000,
            fade_in_tick: 120,
            fade_out_tick: 240,
            curve: FadeCurve::SCurve,
        },
    )?;
    let r2 = arr.apply_group_edit(
        &seed,
        GroupEditCommand::DeleteRange {
            start_tick: 960,
            end_tick: 1440,
            ripple: true,
        },
    )?;
    assert_eq!(r2.created_clips, 2);

    let t1 = arr
        .tracks()
        .get(&TrackId(10))
        .ok_or(FolderGroupEditError::TrackNotFound(10))?;
    assert_eq!(t1.clips.len(), 2);
    let left = t1
        .clips
        .get(&ClipId(1))
        .ok_or(FolderGroupEditError::ClipNotFound(1))?;
    assert_eq!(left.range.start_tick, 480);
    assert_eq!(left.range.length_tick, 480);
    assert_eq!(left.fade_in_tick, 120);

    let _ = arr.apply_group_edit(
        &seed,
        GroupEditCommand::TrimRight {
            range_start: 400,
            range_end: 900,
            new_end: 840,
        },
    )?;
    let _ = arr.apply_group_edit(&seed, GroupEditCommand::SetTrackHeight { height_px: 120 })?;

    let rolled = arr.rollback_to_transaction(r1.transaction_id)?;
    assert_eq!(rolled, 4);
    assert_eq!(arr.state_fingerprint(), fp0);
    Ok(())
}

#[test]
fn audit_report_and_chinese_errors() -> Result<(), FolderGroupEditError> {
    let arr = build_demo_arrangement()?;
    let audit = arr.audit_arrangement()?;
    assert_eq!(audit.track_count, 3);
    assert_eq!(audit.folder_count, 2);
    assert_eq!(audit.group_count, 1);
    assert_eq!(audit.max_observed_depth, 2);
    assert_eq!(audit.total_clip_count, 3);
    assert_eq!(audit.overlapping_clip_pairs, 0);
    assert_eq!(audit.empty_group_count, 0);
    let summary = audit.format_summary_zh();
    assert!(summary.contains("编曲状态审计"));
    assert!(summary.contains("指纹"));

    let err_msg = FolderGroupEditError::UndoStackEmpty.to_string();
    assert!(err_msg.contains("撤销栈为空"));
    let height_err = FolderGroupEditError::InvalidTrackHeight { height_px: 10 }.to_string();
    assert!(height_err.contains("轨道高度"));
    Ok(())
}
