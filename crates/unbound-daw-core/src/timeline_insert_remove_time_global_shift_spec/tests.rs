use super::*;

fn sample_state() -> TimelineState {
    let mut state = TimelineState::default();
    state.next_clip_id = 10;

    state.tracks.insert(
        TrackId(1),
        TrackState {
            id: TrackId(1),
            label: "主唱".to_string(),
            protection: TrackProtection::Unlocked,
            group_id: Some(GroupId(1)),
        },
    );
    state.tracks.insert(
        TrackId(2),
        TrackState {
            id: TrackId(2),
            label: "吉他".to_string(),
            protection: TrackProtection::Unlocked,
            group_id: Some(GroupId(1)),
        },
    );
    state.tracks.insert(
        TrackId(3),
        TrackState {
            id: TrackId(3),
            label: "锁定参考轨".to_string(),
            protection: TrackProtection::Locked,
            group_id: Some(GroupId(1)),
        },
    );
    state.tracks.insert(
        TrackId(4),
        TrackState {
            id: TrackId(4),
            label: "冻结合成器".to_string(),
            protection: TrackProtection::Frozen,
            group_id: None,
        },
    );

    state.clips.insert(
        ClipId(1),
        ClipRecord {
            id: ClipId(1),
            track_id: TrackId(1),
            start_tick: 0,
            end_tick: 960,
            source_offset_ticks: 0,
            label: "前奏".to_string(),
        },
    );
    state.clips.insert(
        ClipId(2),
        ClipRecord {
            id: ClipId(2),
            track_id: TrackId(1),
            start_tick: 960,
            end_tick: 2880,
            source_offset_ticks: 100,
            label: "主歌".to_string(),
        },
    );
    state.clips.insert(
        ClipId(3),
        ClipRecord {
            id: ClipId(3),
            track_id: TrackId(2),
            start_tick: 2400,
            end_tick: 3840,
            source_offset_ticks: 0,
            label: "副歌吉他".to_string(),
        },
    );
    state.clips.insert(
        ClipId(4),
        ClipRecord {
            id: ClipId(4),
            track_id: TrackId(3),
            start_tick: 1500,
            end_tick: 3000,
            source_offset_ticks: 0,
            label: "参考音轨".to_string(),
        },
    );
    state.clips.insert(
        ClipId(5),
        ClipRecord {
            id: ClipId(5),
            track_id: TrackId(4),
            start_tick: 2000,
            end_tick: 3200,
            source_offset_ticks: 0,
            label: "冻结铺底".to_string(),
        },
    );

    state.markers.insert(
        MarkerId(1),
        MarkerRecord {
            id: MarkerId(1),
            tick: 0,
            label: "起点".to_string(),
        },
    );
    state.markers.insert(
        MarkerId(2),
        MarkerRecord {
            id: MarkerId(2),
            tick: 1920,
            label: "插入点标记".to_string(),
        },
    );
    state.markers.insert(
        MarkerId(3),
        MarkerRecord {
            id: MarkerId(3),
            tick: 2880,
            label: "副歌".to_string(),
        },
    );

    state.tempo_points.insert(
        TempoPointId(1),
        TempoPointRecord {
            id: TempoPointId(1),
            tick: 0,
            bpm_milli: 120_000,
        },
    );
    state.tempo_points.insert(
        TempoPointId(2),
        TempoPointRecord {
            id: TempoPointId(2),
            tick: 2400,
            bpm_milli: 128_000,
        },
    );

    state.meter_points.insert(
        MeterPointId(1),
        MeterPointRecord {
            id: MeterPointId(1),
            tick: 0,
            numerator: 4,
            denominator: 4,
        },
    );
    state.meter_points.insert(
        MeterPointId(2),
        MeterPointRecord {
            id: MeterPointId(2),
            tick: 2400,
            numerator: 3,
            denominator: 4,
        },
    );

    state.automation_points.insert(
        AutomationPointId(1),
        AutomationPointRecord {
            id: AutomationPointId(1),
            track_id: TrackId(1),
            lane_key: "volume".to_string(),
            tick: 1000,
            value_milli: 0,
        },
    );
    state.automation_points.insert(
        AutomationPointId(2),
        AutomationPointRecord {
            id: AutomationPointId(2),
            track_id: TrackId(1),
            lane_key: "volume".to_string(),
            tick: 2400,
            value_milli: -300,
        },
    );
    state.automation_points.insert(
        AutomationPointId(3),
        AutomationPointRecord {
            id: AutomationPointId(3),
            track_id: TrackId(3),
            lane_key: "volume".to_string(),
            tick: 2400,
            value_milli: 0,
        },
    );

    state
}

#[test]
fn insert_time_splits_straddling_shifts_unlocked_and_exempts_locked_frozen() {
    let state = sample_state();
    let range = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let op = TimeEditOperation::InsertTime { range };
    let config = ShiftConfig::default();

    let (next, report) = match apply_time_shift(&state, op, &config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(report.delta_ticks, 960);
    assert_eq!(
        report.affected_tracks,
        BTreeSet::from([TrackId(1), TrackId(2)])
    );
    assert_eq!(
        report.exempted_locked_tracks,
        BTreeSet::from([TrackId(3), TrackId(4)])
    );
    assert_eq!(report.split_clips, 1);
    assert_eq!(report.shifted_clips, 2);
    assert_eq!(report.shifted_automation_points, 1);
    assert_eq!(report.shifted_markers, 2);
    assert_eq!(report.shifted_tempo_points, 1);
    assert_eq!(report.shifted_meter_points, 1);

    let left = next.clips.get(&ClipId(2));
    assert_eq!(left.map(|c| (c.start_tick, c.end_tick)), Some((960, 1920)));
    let right = next.clips.get(&ClipId(10));
    assert_eq!(
        right.map(|c| (c.start_tick, c.end_tick, c.source_offset_ticks)),
        Some((2880, 3840, 1060))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(3))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((3360, 4800))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(4))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((1500, 3000))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(5))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((2000, 3200))
    );
    assert_eq!(
        next.automation_points
            .get(&AutomationPointId(3))
            .map(|p| p.tick),
        Some(2400)
    );
    assert_eq!(
        next.automation_points
            .get(&AutomationPointId(2))
            .map(|p| p.tick),
        Some(3360)
    );
    assert_eq!(
        next.tempo_points.get(&TempoPointId(1)).map(|p| p.tick),
        Some(0)
    );
    assert_eq!(
        next.tempo_points.get(&TempoPointId(2)).map(|p| p.tick),
        Some(3360)
    );
    assert_eq!(next.revision, 1);
}

#[test]
fn remove_time_excises_spanning_clip_and_preserves_locked_tracks() {
    let state = sample_state();
    let range = match TimeRange::new(1440, 2400) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let op = TimeEditOperation::RemoveTime { range };
    let config = ShiftConfig::default();

    let (next, report) = match apply_time_shift(&state, op, &config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(report.delta_ticks, 960);
    assert_eq!(report.split_clips, 1);
    assert_eq!(report.shifted_clips, 2);
    assert_eq!(report.removed_markers, 1);
    assert_eq!(report.shifted_markers, 1);

    assert_eq!(
        next.clips
            .get(&ClipId(2))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 1440))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(10))
            .map(|c| (c.start_tick, c.end_tick, c.source_offset_ticks)),
        Some((1440, 1920, 1540))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(3))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((1440, 2880))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(4))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((1500, 3000))
    );
    assert!(next.markers.get(&MarkerId(2)).is_none());
    assert_eq!(next.markers.get(&MarkerId(3)).map(|m| m.tick), Some(1920));
    assert_eq!(
        next.tempo_points.get(&TempoPointId(2)).map(|p| p.tick),
        Some(1440)
    );
}

#[test]
fn remove_time_trims_left_and_right_overlapping_clips_and_removes_inner() {
    let mut state = TimelineState::default();
    state.tracks.insert(
        TrackId(1),
        TrackState {
            id: TrackId(1),
            label: "鼓组".to_string(),
            protection: TrackProtection::Unlocked,
            group_id: None,
        },
    );
    state.clips.insert(
        ClipId(1),
        ClipRecord {
            id: ClipId(1),
            track_id: TrackId(1),
            start_tick: 100,
            end_tick: 600,
            source_offset_ticks: 0,
            label: "左跨".to_string(),
        },
    );
    state.clips.insert(
        ClipId(2),
        ClipRecord {
            id: ClipId(2),
            track_id: TrackId(1),
            start_tick: 500,
            end_tick: 900,
            source_offset_ticks: 0,
            label: "全内".to_string(),
        },
    );
    state.clips.insert(
        ClipId(3),
        ClipRecord {
            id: ClipId(3),
            track_id: TrackId(1),
            start_tick: 800,
            end_tick: 1400,
            source_offset_ticks: 20,
            label: "右跨".to_string(),
        },
    );

    let range = match TimeRange::new(400, 1000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let (next, report) = match apply_time_shift(
        &state,
        TimeEditOperation::RemoveTime { range },
        &ShiftConfig::default(),
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(report.removed_clips, 1);
    assert_eq!(report.split_clips, 2);
    assert_eq!(
        next.clips
            .get(&ClipId(1))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((100, 400))
    );
    assert!(next.clips.get(&ClipId(2)).is_none());
    assert_eq!(
        next.clips
            .get(&ClipId(3))
            .map(|c| (c.start_tick, c.end_tick, c.source_offset_ticks)),
        Some((400, 800, 220))
    );
}

#[test]
fn strict_locked_mode_rejects_edit_in_scope() {
    let state = sample_state();
    let range = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let config = ShiftConfig {
        scope: TrackScope::EditGroup(GroupId(1)),
        allow_partial_locked_exemption: false,
        ..ShiftConfig::default()
    };

    let err = apply_time_shift(&state, TimeEditOperation::InsertTime { range }, &config);
    assert_eq!(err, Err(ShiftError::ProtectedTrackConflict(TrackId(3))));
}

#[test]
fn reject_straddling_policy_blocks_split() {
    let state = sample_state();
    let range = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let config = ShiftConfig {
        split_policy: SplitPolicy::RejectStraddlingClip,
        ..ShiftConfig::default()
    };

    let err = apply_time_shift(&state, TimeEditOperation::InsertTime { range }, &config);
    assert_eq!(err, Err(ShiftError::StraddlingClipRejected(ClipId(2))));
}

#[test]
fn keep_intact_policy_skips_splitting_straddling_clip() {
    let state = sample_state();
    let range = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let config = ShiftConfig {
        split_policy: SplitPolicy::KeepIntactShiftIfAfterStart,
        ..ShiftConfig::default()
    };

    let (next, report) =
        match apply_time_shift(&state, TimeEditOperation::InsertTime { range }, &config) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误: {e}");
                return;
            }
        };

    assert_eq!(report.split_clips, 0);
    assert_eq!(
        next.clips
            .get(&ClipId(2))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 2880))
    );
    assert_eq!(
        next.clips
            .get(&ClipId(3))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((3360, 4800))
    );
}

#[test]
fn max_tick_exceeded_and_invalid_range_return_chinese_errors() {
    let state = sample_state();
    let bad_range = TimeRange::new(2000, 1000);
    assert_eq!(
        bad_range,
        Err(ShiftError::InvalidRange {
            start_tick: 2000,
            end_tick: 1000,
        })
    );
    if let Err(err) = bad_range {
        assert!(err.to_string().contains("时间区间无效"));
    }

    let range = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let config = ShiftConfig {
        max_tick: 4000,
        ..ShiftConfig::default()
    };
    let err = apply_time_shift(&state, TimeEditOperation::InsertTime { range }, &config);
    assert!(matches!(err, Err(ShiftError::MaxTickExceeded { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("超出时间轴上限"));
    }
}

#[test]
fn bar_one_tempo_and_meter_protected_when_inserting_at_zero() {
    let state = sample_state();
    let range = match TimeRange::new(0, 960) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let (next, _) = match apply_time_shift(
        &state,
        TimeEditOperation::InsertTime { range },
        &ShiftConfig::default(),
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(
        next.tempo_points.get(&TempoPointId(1)).map(|p| p.tick),
        Some(0)
    );
    assert_eq!(
        next.meter_points.get(&MeterPointId(1)).map(|p| p.tick),
        Some(0)
    );
    assert_eq!(
        next.tempo_points.get(&TempoPointId(2)).map(|p| p.tick),
        Some(3360)
    );
    assert_eq!(
        next.meter_points.get(&MeterPointId(2)).map(|p| p.tick),
        Some(3360)
    );
}

#[test]
fn session_undo_redo_roundtrip_is_exact_and_detects_revision_conflict() {
    let initial = sample_state();
    let mut session = ShiftSession::new(initial.clone(), 16);

    let r1 = match TimeRange::new(1920, 2880) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let config = ShiftConfig::default();

    let preview = match session.preview(TimeEditOperation::InsertTime { range: r1 }, &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(preview.split_clips, 1);
    assert_eq!(session.state(), &initial);

    let conflict = session.apply(
        "冲突操作".to_string(),
        99,
        TimeEditOperation::InsertTime { range: r1 },
        &config,
    );
    assert_eq!(
        conflict,
        Err(ShiftError::RevisionConflict {
            expected: 99,
            actual: 0,
        })
    );

    if let Err(e) = session.apply(
        "插入一小节空白".to_string(),
        0,
        TimeEditOperation::InsertTime { range: r1 },
        &config,
    ) {
        assert!(false, "意外错误: {e}");
        return;
    }
    let after_insert = session.state().clone();
    assert_eq!(session.undo_len(), 1);
    assert_eq!(session.redo_len(), 0);

    if let Err(e) = session.undo() {
        assert!(false, "意外错误: {e}");
        return;
    }
    assert_eq!(session.state(), &initial);
    assert_eq!(session.undo_len(), 0);
    assert_eq!(session.redo_len(), 1);

    if let Err(e) = session.redo() {
        assert!(false, "意外错误: {e}");
        return;
    }
    assert_eq!(session.state(), &after_insert);
}

#[test]
fn empty_scope_and_selected_missing_track_return_errors() {
    let state = sample_state();
    let range = match TimeRange::new(960, 1920) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let only_locked = ShiftConfig {
        scope: TrackScope::SelectedTracks(BTreeSet::from([TrackId(3)])),
        ..ShiftConfig::default()
    };
    assert_eq!(
        apply_time_shift(
            &state,
            TimeEditOperation::InsertTime { range },
            &only_locked
        ),
        Err(ShiftError::NoUnlockedTracksInScope)
    );

    let missing_track = ShiftConfig {
        scope: TrackScope::SelectedTracks(BTreeSet::from([TrackId(999)])),
        ..ShiftConfig::default()
    };
    assert_eq!(
        apply_time_shift(
            &state,
            TimeEditOperation::InsertTime { range },
            &missing_track
        ),
        Err(ShiftError::TrackNotFound(TrackId(999)))
    );
}
