use super::*;

fn sample_state() -> Result<TimelineState, RippleEditError> {
    let mut state = TimelineState::new();
    state.add_track(TrackSpec {
        id: 1,
        name: "人声".to_string(),
        locked: false,
    })?;
    state.add_track(TrackSpec {
        id: 2,
        name: "吉他".to_string(),
        locked: false,
    })?;
    state.add_track(TrackSpec {
        id: 3,
        name: "锁定鼓轨".to_string(),
        locked: true,
    })?;
    let mut group_tracks = BTreeSet::new();
    group_tracks.insert(1);
    group_tracks.insert(2);
    state.add_group(TrackGroup {
        id: 10,
        name: "主唱吉他组".to_string(),
        track_ids: group_tracks,
        link_ripple: true,
        link_automation: true,
    })?;
    state.add_clip(TimelineClip {
        id: 100,
        track_id: 1,
        start_tick: 0,
        duration_ticks: 100,
        source_offset_ticks: 0,
    })?;
    state.add_clip(TimelineClip {
        id: 101,
        track_id: 1,
        start_tick: 120,
        duration_ticks: 80,
        source_offset_ticks: 0,
    })?;
    state.add_clip(TimelineClip {
        id: 102,
        track_id: 1,
        start_tick: 250,
        duration_ticks: 100,
        source_offset_ticks: 0,
    })?;
    state.add_clip(TimelineClip {
        id: 200,
        track_id: 2,
        start_tick: 240,
        duration_ticks: 60,
        source_offset_ticks: 0,
    })?;
    state.add_clip(TimelineClip {
        id: 300,
        track_id: 3,
        start_tick: 240,
        duration_ticks: 60,
        source_offset_ticks: 0,
    })?;
    state.add_keyframe(AutomationKeyframe {
        id: 1,
        track_id: 1,
        lane_id: 1,
        tick: 150,
        value_bp: 500,
    })?;
    state.add_keyframe(AutomationKeyframe {
        id: 2,
        track_id: 1,
        lane_id: 1,
        tick: 260,
        value_bp: 1200,
    })?;
    state.add_keyframe(AutomationKeyframe {
        id: 3,
        track_id: 2,
        lane_id: 1,
        tick: 270,
        value_bp: -300,
    })?;
    state.add_marker(TimelineMarker {
        id: 1,
        name: "副歌".to_string(),
        tick: 260,
        pinned: false,
    })?;
    state.add_marker(TimelineMarker {
        id: 2,
        name: "锁定标记".to_string(),
        tick: 280,
        pinned: true,
    })?;
    Ok(state)
}

#[test]
fn single_track_delete_range_trims_and_shifts_automation() -> Result<(), RippleEditError> {
    let state = sample_state()?;
    let outcome = apply_ripple_edit(
        &state,
        &RippleScope::SingleTrack { track_id: 1 },
        &RippleOperation::DeleteRange {
            start_tick: 100,
            end_tick: 200,
        },
        &RippleOptions::default(),
        1,
        "单轨波纹删除",
    )?;
    assert_eq!(outcome.report.removed_clips, 1);
    assert_eq!(outcome.report.shifted_clips, 1);
    assert_eq!(outcome.report.removed_keyframes, 1);
    assert_eq!(outcome.report.shifted_keyframes, 1);
    assert_eq!(
        outcome.state.clips.get(&102).map(|c| c.start_tick),
        Some(150)
    );
    assert_eq!(
        outcome.state.clips.get(&200).map(|c| c.start_tick),
        Some(240)
    );
    assert_eq!(outcome.state.automation.get(&2).map(|k| k.tick), Some(160));
    assert_eq!(outcome.state.automation.get(&3).map(|k| k.tick), Some(270));
    assert_eq!(outcome.state.markers.get(&1).map(|m| m.tick), Some(260));
    Ok(())
}

#[test]
fn group_ripple_insert_splits_clip_and_links_group() -> Result<(), RippleEditError> {
    let state = sample_state()?;
    let outcome = apply_ripple_edit(
        &state,
        &RippleScope::Group { group_id: 10 },
        &RippleOperation::InsertGap {
            at_tick: 50,
            length_ticks: 40,
        },
        &RippleOptions::default(),
        2,
        "编组波纹插入",
    )?;
    assert_eq!(outcome.report.split_clips, 1);
    assert_eq!(outcome.report.shifted_clips, 3);
    assert_eq!(
        outcome.state.clips.get(&100).map(|c| c.duration_ticks),
        Some(50)
    );
    assert_eq!(
        outcome.state.clips.get(&200).map(|c| c.start_tick),
        Some(280)
    );
    assert_eq!(
        outcome.state.clips.get(&300).map(|c| c.start_tick),
        Some(240)
    );
    assert_eq!(outcome.state.automation.get(&3).map(|k| k.tick), Some(310));
    Ok(())
}

#[test]
fn all_tracks_delete_skips_locked_and_shifts_markers() -> Result<(), RippleEditError> {
    let state = sample_state()?;
    let outcome = apply_ripple_edit(
        &state,
        &RippleScope::AllTracks,
        &RippleOperation::DeleteRange {
            start_tick: 100,
            end_tick: 150,
        },
        &RippleOptions::default(),
        3,
        "全轨波纹删除",
    )?;
    assert!(outcome.report.skipped_locked_tracks.contains(&3));
    assert_eq!(
        outcome.state.clips.get(&300).map(|c| c.start_tick),
        Some(240)
    );
    assert_eq!(
        outcome.state.clips.get(&200).map(|c| c.start_tick),
        Some(190)
    );
    assert_eq!(outcome.state.markers.get(&1).map(|m| m.tick), Some(210));
    assert_eq!(outcome.state.markers.get(&2).map(|m| m.tick), Some(280));
    Ok(())
}

#[test]
fn protected_crossfade_rejects_crossing_delete() -> Result<(), RippleEditError> {
    let mut state = sample_state()?;
    state.add_crossfade(CrossfadeEdge {
        id: 77,
        track_id: 1,
        left_clip_id: 100,
        right_clip_id: 101,
        start_tick: 90,
        end_tick: 130,
        protected: true,
    })?;
    let result = apply_ripple_edit(
        &state,
        &RippleScope::SingleTrack { track_id: 1 },
        &RippleOperation::DeleteRange {
            start_tick: 100,
            end_tick: 140,
        },
        &RippleOptions {
            crossfade_policy: CrossfadePolicy::RejectIfCrossed,
            ..RippleOptions::default()
        },
        4,
        "受保护淡化拦截",
    );
    assert!(matches!(
        result,
        Err(RippleEditError::CrossfadeProtected { crossfade_id: 77 })
    ));
    Ok(())
}

#[test]
fn protected_crossfade_preserve_and_clamp_modes_work() -> Result<(), RippleEditError> {
    let mut state = sample_state()?;
    state.add_crossfade(CrossfadeEdge {
        id: 88,
        track_id: 1,
        left_clip_id: 100,
        right_clip_id: 101,
        start_tick: 110,
        end_tick: 150,
        protected: true,
    })?;
    let preserved = apply_ripple_edit(
        &state,
        &RippleScope::SingleTrack { track_id: 1 },
        &RippleOperation::InsertGap {
            at_tick: 120,
            length_ticks: 30,
        },
        &RippleOptions {
            crossfade_policy: CrossfadePolicy::PreserveAndShift,
            ..RippleOptions::default()
        },
        5,
        "受保护淡化保持平移",
    )?;
    assert_eq!(preserved.report.protected_crossfades, 1);
    assert_eq!(
        preserved
            .state
            .crossfades
            .get(&88)
            .map(|c| (c.start_tick, c.end_tick)),
        Some((140, 180))
    );

    let clamped = apply_ripple_edit(
        &state,
        &RippleScope::SingleTrack { track_id: 1 },
        &RippleOperation::InsertGap {
            at_tick: 120,
            length_ticks: 30,
        },
        &RippleOptions {
            crossfade_policy: CrossfadePolicy::ClampToBoundary,
            ..RippleOptions::default()
        },
        6,
        "受保护淡化边界钳位",
    )?;
    assert_eq!(clamped.report.clamped_crossfades, 1);
    assert_eq!(
        clamped
            .state
            .crossfades
            .get(&88)
            .map(|c| (c.start_tick, c.end_tick)),
        Some((110, 120))
    );
    Ok(())
}

#[test]
fn undo_redo_stack_restores_exact_digest() -> Result<(), RippleEditError> {
    let initial = sample_state()?;
    let initial_digest = initial.digest_fnv1a64();
    let mut stack = UndoStack::new();

    let first = apply_ripple_edit(
        &initial,
        &RippleScope::AllTracks,
        &RippleOperation::InsertGap {
            at_tick: 200,
            length_ticks: 60,
        },
        &RippleOptions::default(),
        10,
        "第一次插入",
    )?;
    let first_digest = first.state.digest_fnv1a64();
    stack.push_snapshot(first.undo_snapshot);

    let second = apply_ripple_edit(
        &first.state,
        &RippleScope::SingleTrack { track_id: 1 },
        &RippleOperation::DeleteRange {
            start_tick: 100,
            end_tick: 120,
        },
        &RippleOptions::default(),
        11,
        "第二次删除",
    )?;
    stack.push_snapshot(second.undo_snapshot);

    let restored_first = stack.undo(&second.state)?;
    assert_eq!(restored_first.digest_fnv1a64(), first_digest);
    let restored_initial = stack.undo(&restored_first)?;
    assert_eq!(restored_initial.digest_fnv1a64(), initial_digest);
    let redone_first = stack.redo(&restored_initial)?;
    assert_eq!(redone_first.digest_fnv1a64(), first_digest);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_validation_catches_conflicts() -> Result<(), RippleEditError> {
    let state = sample_state()?;
    let conflict = apply_ripple_edit(
        &state,
        &RippleScope::AllTracks,
        &RippleOperation::InsertGap {
            at_tick: 10,
            length_ticks: 10,
        },
        &RippleOptions {
            expected_revision: Some(99),
            ..RippleOptions::default()
        },
        12,
        "版本冲突测试",
    );
    match conflict {
        Err(err) => assert!(err.to_string().contains("修订号冲突")),
        Ok(_) => return Err(RippleEditError::EmptyUndoStack),
    }

    let locked = apply_ripple_edit(
        &state,
        &RippleScope::SingleTrack { track_id: 3 },
        &RippleOperation::InsertGap {
            at_tick: 10,
            length_ticks: 10,
        },
        &RippleOptions::default(),
        13,
        "锁定轨测试",
    );
    match locked {
        Err(err) => assert!(err.to_string().contains("已锁定")),
        Ok(_) => return Err(RippleEditError::EmptyUndoStack),
    }
    Ok(())
}
