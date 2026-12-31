use std::collections::BTreeSet;

use super::{
    ClipId, ClipRecord, CrossfadeAnchor, CrossfadeCurveKind, CrossfadeId, EditGroupId,
    GroupLinkFlags, MAX_TRANSACTION_SNAPSHOT_DEPTH, RippleEditOperation, RippleTargetScope,
    TIMELINE_RIPPLE_GROUP_SCHEMA, TimelineRippleGroupError, TimelineRippleGroupModel, TrackId,
};

fn build_clip(clip_id: u64, track_id: u64, start_tick: u64, duration_ticks: u64) -> ClipRecord {
    ClipRecord {
        clip_id: ClipId(clip_id),
        track_id: TrackId(track_id),
        start_tick,
        duration_ticks,
        source_offset_ticks: 0,
        locked: false,
        label_zh: format!("片段{clip_id}"),
    }
}

fn setup_session() -> Result<TimelineRippleGroupModel, TimelineRippleGroupError> {
    let mut model = TimelineRippleGroupModel::new();
    model.add_track(TrackId(1), "人声主唱")?;
    model.add_track(TrackId(2), "人声和声")?;
    model.add_track(TrackId(3), "节奏吉他")?;
    model.add_track(TrackId(4), "鼓组母线")?;

    model.add_clip(build_clip(101, 1, 0, 1000))?;
    model.add_clip(build_clip(102, 1, 1000, 1000))?;
    model.add_clip(build_clip(103, 1, 3000, 1000))?;

    model.add_clip(build_clip(201, 2, 0, 1000))?;
    model.add_clip(build_clip(202, 2, 1000, 1000))?;
    model.add_clip(build_clip(203, 2, 3000, 1000))?;

    model.add_clip(build_clip(301, 3, 2000, 1000))?;
    model.add_clip(build_clip(401, 4, 2000, 1000))?;

    let mut members = BTreeSet::new();
    members.insert(TrackId(1));
    members.insert(TrackId(2));
    model.create_edit_group(
        EditGroupId(10),
        "人声编组",
        members,
        GroupLinkFlags::default(),
    )?;

    Ok(model)
}

fn get_clip_start(
    model: &TimelineRippleGroupModel,
    track_id: u64,
    clip_id: u64,
) -> Result<u64, TimelineRippleGroupError> {
    model
        .tracks()
        .get(&TrackId(track_id))
        .ok_or(TimelineRippleGroupError::TrackNotFound(TrackId(track_id)))?
        .clips
        .get(&ClipId(clip_id))
        .ok_or(TimelineRippleGroupError::ClipNotFound(ClipId(clip_id)))
        .map(|c| c.start_tick)
}

fn get_clip_duration(
    model: &TimelineRippleGroupModel,
    track_id: u64,
    clip_id: u64,
) -> Result<u64, TimelineRippleGroupError> {
    model
        .tracks()
        .get(&TrackId(track_id))
        .ok_or(TimelineRippleGroupError::TrackNotFound(TrackId(track_id)))?
        .clips
        .get(&ClipId(clip_id))
        .ok_or(TimelineRippleGroupError::ClipNotFound(ClipId(clip_id)))
        .map(|c| c.duration_ticks)
}

#[test]
fn ripple_all_tracks_skips_locked_and_frozen_tracks() -> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    model.set_track_protection(TrackId(4), true, false)?;
    model.set_track_protection(TrackId(3), false, true)?;

    let tx = model.apply_ripple(
        "全局插入空隙",
        RippleTargetScope::AllTracks,
        RippleEditOperation::InsertGap {
            at_tick: 1500,
            gap_ticks: 500,
        },
        Some(0),
    )?;

    assert_eq!(tx.affected_tracks.len(), 2);
    assert_eq!(tx.skipped_protected_tracks.len(), 2);
    assert!(tx.skipped_protected_tracks.contains(&TrackId(3)));
    assert!(tx.skipped_protected_tracks.contains(&TrackId(4)));
    assert_eq!(get_clip_start(&model, 1, 103)?, 3500);
    assert_eq!(get_clip_start(&model, 2, 203)?, 3500);
    assert_eq!(get_clip_start(&model, 3, 301)?, 2000);
    assert_eq!(get_clip_start(&model, 4, 401)?, 2000);
    Ok(())
}

#[test]
fn selected_track_expands_through_linked_edit_group() -> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    model.set_track_selected(TrackId(1), true)?;

    let tx = model.apply_ripple(
        "选中轨组锁联动后移",
        RippleTargetScope::SelectedTracks,
        RippleEditOperation::ShiftFromAnchor {
            anchor_tick: 2500,
            delta_ticks: 400,
        },
        None,
    )?;

    assert_eq!(tx.affected_tracks.len(), 2);
    assert!(tx.affected_tracks.contains(&TrackId(1)));
    assert!(tx.affected_tracks.contains(&TrackId(2)));
    assert_eq!(get_clip_start(&model, 1, 103)?, 3400);
    assert_eq!(get_clip_start(&model, 2, 203)?, 3400);
    assert_eq!(get_clip_start(&model, 3, 301)?, 2000);
    Ok(())
}

#[test]
fn group_scope_respects_unlinked_and_write_protected_states() -> Result<(), TimelineRippleGroupError>
{
    let mut model = setup_session()?;
    model.set_group_linked(EditGroupId(10), false)?;
    let err_unlinked = model.apply_ripple(
        "未联动组编辑",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 1000,
            gap_ticks: 200,
        },
        None,
    );
    assert_eq!(
        err_unlinked,
        Err(TimelineRippleGroupError::GroupUnlinked(EditGroupId(10)))
    );

    model.set_group_linked(EditGroupId(10), true)?;
    model.set_group_write_protected(EditGroupId(10), true)?;
    let err_protected = model.apply_ripple(
        "只读组编辑",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 1000,
            gap_ticks: 200,
        },
        None,
    );
    assert_eq!(
        err_protected,
        Err(TimelineRippleGroupError::GroupWriteProtected(EditGroupId(
            10
        )))
    );

    model.set_group_write_protected(EditGroupId(10), false)?;
    model.set_group_member(EditGroupId(10), TrackId(3), true)?;
    let tx = model.apply_ripple(
        "扩展组成员后波纹移动",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::ShiftFromAnchor {
            anchor_tick: 1500,
            delta_ticks: 300,
        },
        None,
    )?;
    assert_eq!(tx.affected_tracks.len(), 3);
    assert_eq!(get_clip_start(&model, 3, 301)?, 2300);
    Ok(())
}

#[test]
fn crossfade_anchor_shifts_together_when_both_clips_move() -> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    model.register_crossfade(CrossfadeAnchor {
        crossfade_id: CrossfadeId(500),
        track_id: TrackId(1),
        outgoing_clip_id: ClipId(101),
        incoming_clip_id: ClipId(102),
        anchor_tick: 950,
        duration_ticks: 100,
        curve: CrossfadeCurveKind::EqualPower,
        protected: true,
        zero_cross_snap: true,
    })?;

    let tx = model.apply_ripple(
        "整体后移受保护接缝",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::ShiftFromAnchor {
            anchor_tick: 0,
            delta_ticks: 500,
        },
        None,
    )?;

    assert_eq!(tx.shifted_crossfade_count, 1);
    let fade = model.crossfades().get(&CrossfadeId(500)).ok_or(
        TimelineRippleGroupError::CrossfadeNotFound(CrossfadeId(500)),
    )?;
    assert_eq!(fade.anchor_tick, 1450);
    assert_eq!(fade.duration_ticks, 100);
    model.verify_crossfade_invariants()?;
    Ok(())
}

#[test]
fn protected_crossfade_blocks_breaking_ripple_atomically() -> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    model.register_crossfade(CrossfadeAnchor {
        crossfade_id: CrossfadeId(501),
        track_id: TrackId(1),
        outgoing_clip_id: ClipId(101),
        incoming_clip_id: ClipId(102),
        anchor_tick: 950,
        duration_ticks: 100,
        curve: CrossfadeCurveKind::SCurve,
        protected: true,
        zero_cross_snap: true,
    })?;

    let before_digest = model.digest();
    let err_split = model.apply_ripple(
        "拆散受保护交叉淡化",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::ShiftFromAnchor {
            anchor_tick: 1000,
            delta_ticks: 250,
        },
        None,
    );
    assert_eq!(
        err_split,
        Err(TimelineRippleGroupError::CrossfadeAnchorProtected(
            CrossfadeId(501)
        ))
    );
    assert_eq!(model.digest(), before_digest);

    let err_cut = model.apply_ripple(
        "删区间命中受保护锚点",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::DeleteRange {
            start_tick: 960,
            end_tick: 1020,
        },
        None,
    );
    assert_eq!(
        err_cut,
        Err(TimelineRippleGroupError::CrossfadeAnchorProtected(
            CrossfadeId(501)
        ))
    );
    assert_eq!(model.digest(), before_digest);
    Ok(())
}

#[test]
fn unprotected_crossfade_clamps_to_half_shorter_clip_on_trim()
-> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    model.register_crossfade(CrossfadeAnchor {
        crossfade_id: CrossfadeId(502),
        track_id: TrackId(1),
        outgoing_clip_id: ClipId(101),
        incoming_clip_id: ClipId(102),
        anchor_tick: 800,
        duration_ticks: 400,
        curve: CrossfadeCurveKind::Linear,
        protected: false,
        zero_cross_snap: false,
    })?;

    let tx = model.apply_ripple(
        "裁剪片段并钳位淡化",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::DeleteRange {
            start_tick: 400,
            end_tick: 1000,
        },
        None,
    )?;

    assert_eq!(tx.clamped_crossfade_count, 1);
    assert_eq!(get_clip_duration(&model, 1, 101)?, 400);
    let fade = model.crossfades().get(&CrossfadeId(502)).ok_or(
        TimelineRippleGroupError::CrossfadeNotFound(CrossfadeId(502)),
    )?;
    assert_eq!(fade.duration_ticks, 200);
    Ok(())
}

#[test]
fn delete_range_trims_head_removes_inside_and_advances_source_offset()
-> Result<(), TimelineRippleGroupError> {
    let mut model = TimelineRippleGroupModel::new();
    model.add_track(TrackId(1), "主轨")?;
    model.add_clip(build_clip(1, 1, 0, 500))?;
    model.add_clip(build_clip(2, 1, 600, 200))?;
    model.add_clip(build_clip(3, 1, 900, 600))?;
    model.add_clip(build_clip(4, 1, 1800, 400))?;

    let tx = model.apply_ripple(
        "区间波纹删除",
        RippleTargetScope::AllTracks,
        RippleEditOperation::DeleteRange {
            start_tick: 400,
            end_tick: 1100,
        },
        None,
    )?;

    assert_eq!(tx.removed_clip_count, 1);
    assert_eq!(tx.trimmed_clip_count, 2);
    assert_eq!(tx.shifted_clip_count, 1);
    assert_eq!(get_clip_duration(&model, 1, 1)?, 400);
    assert_eq!(
        get_clip_start(&model, 1, 2),
        Err(TimelineRippleGroupError::ClipNotFound(ClipId(2)))
    );
    let clip3 = model
        .tracks()
        .get(&TrackId(1))
        .ok_or(TimelineRippleGroupError::TrackNotFound(TrackId(1)))?
        .clips
        .get(&ClipId(3))
        .ok_or(TimelineRippleGroupError::ClipNotFound(ClipId(3)))?;
    assert_eq!(clip3.start_tick, 400);
    assert_eq!(clip3.duration_ticks, 400);
    assert_eq!(clip3.source_offset_ticks, 200);
    assert_eq!(get_clip_start(&model, 1, 4)?, 1100);
    Ok(())
}

#[test]
fn preview_matches_commit_digest_and_supports_undo_redo_roundtrip()
-> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    let initial_digest = model.digest();

    let preview = model.preview_ripple(
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 1000,
            gap_ticks: 240,
        },
    )?;
    assert_eq!(preview.before_digest_hex, initial_digest.state_hash_hex);

    let tx = model.apply_ripple(
        "插入空隙事务",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 1000,
            gap_ticks: 240,
        },
        Some(0),
    )?;
    assert_eq!(tx.before_digest_hex, preview.before_digest_hex);
    assert_eq!(tx.after_digest_hex, preview.after_digest_hex);
    assert_eq!(model.digest().state_hash_hex, preview.after_digest_hex);

    let after_digest = model.digest();
    model.undo()?;
    assert_eq!(model.digest().state_hash_hex, initial_digest.state_hash_hex);
    assert_eq!(model.undo_depth(), 0);
    assert_eq!(model.redo_depth(), 1);

    model.redo()?;
    assert_eq!(model.digest().state_hash_hex, after_digest.state_hash_hex);
    assert_eq!(model.undo_depth(), 1);
    assert_eq!(model.redo_depth(), 0);

    model.undo()?;
    let _ = model.apply_ripple(
        "分支覆盖新提交",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 500,
            gap_ticks: 100,
        },
        None,
    )?;
    assert_eq!(model.redo(), Err(TimelineRippleGroupError::NothingToRedo));
    Ok(())
}

#[test]
fn two_hundred_mixed_edits_undo_and_redo_preserve_exact_digest()
-> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    let initial_hash = model.digest().state_hash_hex;

    for step in 0..200u64 {
        let op = if step % 2 == 0 {
            RippleEditOperation::InsertGap {
                at_tick: 1500,
                gap_ticks: 10,
            }
        } else {
            RippleEditOperation::ShiftFromAnchor {
                anchor_tick: 1500,
                delta_ticks: 5,
            }
        };
        model.apply_ripple(
            format!("批量波纹{step}"),
            RippleTargetScope::Group(EditGroupId(10)),
            op,
            None,
        )?;
    }
    let final_hash = model.digest().state_hash_hex;
    assert_eq!(model.undo_depth(), 200);

    for _ in 0..200 {
        model.undo()?;
    }
    assert_eq!(model.digest().state_hash_hex, initial_hash);
    assert_eq!(model.undo(), Err(TimelineRippleGroupError::NothingToUndo));

    for _ in 0..200 {
        model.redo()?;
    }
    assert_eq!(model.digest().state_hash_hex, final_hash);
    assert_eq!(model.redo(), Err(TimelineRippleGroupError::NothingToRedo));
    Ok(())
}

#[test]
fn snapshot_stack_enforces_max_depth_and_revision_conflict() -> Result<(), TimelineRippleGroupError>
{
    let mut model = setup_session()?;
    for _ in 0..(MAX_TRANSACTION_SNAPSHOT_DEPTH + 12) {
        model.apply_ripple(
            "深度上限测试",
            RippleTargetScope::Group(EditGroupId(10)),
            RippleEditOperation::InsertGap {
                at_tick: 1500,
                gap_ticks: 1,
            },
            None,
        )?;
    }
    assert_eq!(model.undo_depth(), MAX_TRANSACTION_SNAPSHOT_DEPTH);

    let rev = model.revision();
    let err = model.apply_ripple(
        "冲突修订测试",
        RippleTargetScope::Group(EditGroupId(10)),
        RippleEditOperation::InsertGap {
            at_tick: 1500,
            gap_ticks: 1,
        },
        Some(rev + 99),
    );
    assert_eq!(
        err,
        Err(TimelineRippleGroupError::RevisionConflict {
            expected: rev + 99,
            actual: rev,
        })
    );
    Ok(())
}

#[test]
fn deterministic_digest_independent_of_insertion_order() -> Result<(), TimelineRippleGroupError> {
    let mut first = TimelineRippleGroupModel::new();
    first.add_track(TrackId(1), "轨道甲")?;
    first.add_track(TrackId(2), "轨道乙")?;
    first.add_clip(build_clip(11, 1, 0, 500))?;
    first.add_clip(build_clip(22, 2, 100, 600))?;

    let mut second = TimelineRippleGroupModel::new();
    second.add_track(TrackId(2), "轨道乙")?;
    second.add_track(TrackId(1), "轨道甲")?;
    second.add_clip(build_clip(22, 2, 100, 600))?;
    second.add_clip(build_clip(11, 1, 0, 500))?;

    assert_eq!(first.digest().schema, TIMELINE_RIPPLE_GROUP_SCHEMA);
    assert_eq!(
        first.digest().state_hash_hex,
        second.digest().state_hash_hex
    );
    Ok(())
}

#[test]
fn boundary_errors_and_simplified_chinese_display() -> Result<(), TimelineRippleGroupError> {
    let mut model = setup_session()?;
    let underflow = model.apply_ripple(
        "负向溢出测试",
        RippleTargetScope::AllTracks,
        RippleEditOperation::ShiftFromAnchor {
            anchor_tick: 0,
            delta_ticks: -1,
        },
        None,
    );
    assert_eq!(underflow, Err(TimelineRippleGroupError::TickUnderflow));
    assert!(
        TimelineRippleGroupError::TickUnderflow
            .to_string()
            .contains("溢出")
    );

    let empty_sel = model.apply_ripple(
        "空选区测试",
        RippleTargetScope::SelectedTracks,
        RippleEditOperation::InsertGap {
            at_tick: 0,
            gap_ticks: 10,
        },
        None,
    );
    assert_eq!(empty_sel, Err(TimelineRippleGroupError::EmptySelection));
    assert!(
        TimelineRippleGroupError::EmptySelection
            .to_string()
            .contains("未选中")
    );

    let mut overflow_model = TimelineRippleGroupModel::new();
    overflow_model.add_track(TrackId(1), "溢出轨")?;
    overflow_model.add_clip(build_clip(1, 1, u64::MAX - 20, 10))?;
    let overflow = overflow_model.apply_ripple(
        "正向溢出测试",
        RippleTargetScope::AllTracks,
        RippleEditOperation::InsertGap {
            at_tick: 0,
            gap_ticks: 100,
        },
        None,
    );
    assert_eq!(overflow, Err(TimelineRippleGroupError::TickOverflow));
    Ok(())
}
