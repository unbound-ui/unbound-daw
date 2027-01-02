use super::*;

fn sample_timeline() -> RippleTimeline {
    let mut tl = RippleTimeline::new();
    tl.add_track(1, "主唱", false, true).ok();
    tl.add_track(2, "吉他", false, true).ok();
    tl.add_track(3, "环境底噪", true, true).ok();
    tl.add_track(4, "参考轨", false, false).ok();

    if let Ok(c) = RippleClip::new(101, 1, 0, 100, false) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(102, 1, 200, 400, false) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(201, 2, 150, 350, false) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(301, 3, 200, 500, false) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(401, 4, 250, 450, false) {
        let _ = tl.add_clip(c);
    }

    let _ = tl.add_marker(TimelineMarker {
        marker_id: 1,
        position_tick: 100,
        kind: MarkerKind::Section,
        protection: MarkerProtection::Movable,
        label: "主歌".to_owned(),
    });
    let _ = tl.add_marker(TimelineMarker {
        marker_id: 2,
        position_tick: 300,
        kind: MarkerKind::Section,
        protection: MarkerProtection::Movable,
        label: "副歌".to_owned(),
    });
    let _ = tl.add_marker(TimelineMarker {
        marker_id: 3,
        position_tick: 320,
        kind: MarkerKind::TempoAnchor,
        protection: MarkerProtection::Movable,
        label: "速度变化".to_owned(),
    });
    let _ = tl.add_marker(TimelineMarker {
        marker_id: 4,
        position_tick: 360,
        kind: MarkerKind::Cue,
        protection: MarkerProtection::Locked,
        label: "锁定提示".to_owned(),
    });
    tl
}

#[test]
fn single_track_insert_gap_keeps_other_tracks_and_markers_stable() {
    let mut tl = sample_timeline();
    let cfg = RippleEditConfig {
        scope: RippleScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipLocked,
        marker_mode: MarkerLinkMode::FollowIfAfterAnchor,
        allow_tempo_marker_shift: false,
        enforce_no_overlap: true,
        preserve_clip_fade_clamping: true,
    };
    let cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 1,
        start_tick: 150,
        end_tick: 150,
        delta_ticks: 100,
    };
    let report = match tl.apply_edit(&cmd, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(report.shifted_clips, 1);
    assert_eq!(report.shifted_markers, 0);
    assert_eq!(tl.clip(1, 102).map(|c| c.start_tick), Some(300));
    assert_eq!(tl.clip(2, 201).map(|c| c.start_tick), Some(150));
    assert_eq!(tl.clip(3, 301).map(|c| c.start_tick), Some(200));
    assert_eq!(tl.marker(2).map(|m| m.position_tick), Some(300));
}

#[test]
fn all_tracks_insert_gap_skips_locked_and_disabled_tracks_and_protects_markers() {
    let mut tl = sample_timeline();
    let cfg = RippleEditConfig::default();
    let cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 1,
        start_tick: 150,
        end_tick: 150,
        delta_ticks: 80,
    };
    let report = match tl.apply_edit(&cmd, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(report.shifted_clips, 2);
    assert!(report.skipped_locked_tracks.contains(&3));
    assert_eq!(report.shifted_markers, 1);
    assert_eq!(report.skipped_locked_markers, 2);
    assert_eq!(tl.clip(1, 102).map(|c| c.start_tick), Some(280));
    assert_eq!(tl.clip(2, 201).map(|c| c.start_tick), Some(230));
    assert_eq!(tl.clip(3, 301).map(|c| c.start_tick), Some(200));
    assert_eq!(tl.clip(4, 401).map(|c| c.start_tick), Some(250));
    assert_eq!(tl.marker(1).map(|m| m.position_tick), Some(100));
    assert_eq!(tl.marker(2).map(|m| m.position_tick), Some(380));
    assert_eq!(tl.marker(3).map(|m| m.position_tick), Some(320));
    assert_eq!(tl.marker(4).map(|m| m.position_tick), Some(360));
}

#[test]
fn abort_policy_rejects_locked_track_conflict_atomically() {
    let mut tl = sample_timeline();
    let before = tl.state_checksum();
    let cfg = RippleEditConfig {
        scope: RippleScope::AllTracks,
        locked_policy: LockedTrackPolicy::AbortOnLockedConflict,
        marker_mode: MarkerLinkMode::FollowEdit,
        allow_tempo_marker_shift: true,
        enforce_no_overlap: true,
        preserve_clip_fade_clamping: true,
    };
    let cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 1,
        start_tick: 100,
        end_tick: 100,
        delta_ticks: 50,
    };
    let err = tl.apply_edit(&cmd, &cfg);
    assert_eq!(err, Err(RippleEditError::LockedTrackConflict(3)));
    assert_eq!(tl.state_checksum(), before);
}

#[test]
fn delete_range_removes_trims_shifts_and_clamps_fades() {
    let mut tl = RippleTimeline::new();
    let _ = tl.add_track(1, "主轨", false, true);
    if let Ok(c) = RippleClip::new(10, 1, 0, 200, false).and_then(|c| c.with_fades(20, 90)) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(11, 1, 220, 280, false) {
        let _ = tl.add_clip(c);
    }
    if let Ok(c) = RippleClip::new(12, 1, 350, 500, false) {
        let _ = tl.add_clip(c);
    }
    let _ = tl.add_marker(TimelineMarker {
        marker_id: 10,
        position_tick: 250,
        kind: MarkerKind::Section,
        protection: MarkerProtection::Movable,
        label: "删除区内".to_owned(),
    });
    let _ = tl.add_marker(TimelineMarker {
        marker_id: 11,
        position_tick: 400,
        kind: MarkerKind::Section,
        protection: MarkerProtection::Movable,
        label: "删除区后".to_owned(),
    });

    let cmd = RippleEditCommand {
        kind: EditOperationKind::DeleteRange,
        anchor_track_id: 1,
        start_tick: 100,
        end_tick: 300,
        delta_ticks: 0,
    };
    let report = match tl.apply_edit(&cmd, &RippleEditConfig::default()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(report.trimmed_clips, 1);
    assert_eq!(report.removed_clips, 1);
    assert_eq!(report.shifted_clips, 1);
    assert_eq!(report.removed_markers, 1);
    assert_eq!(report.shifted_markers, 1);

    let trimmed = tl.clip(1, 10);
    assert_eq!(trimmed.map(|c| (c.start_tick, c.end_tick)), Some((0, 100)));
    assert_eq!(
        trimmed.map(|c| (c.fade_in_ticks, c.fade_out_ticks)),
        Some((20, 80))
    );
    assert!(tl.clip(1, 11).is_none());
    assert_eq!(
        tl.clip(1, 12).map(|c| (c.start_tick, c.end_tick)),
        Some((150, 300))
    );
    assert!(tl.marker(10).is_none());
    assert_eq!(tl.marker(11).map(|m| m.position_tick), Some(200));
}

#[test]
fn move_ripple_detects_underflow_and_overlap_without_mutating_state() {
    let mut tl = sample_timeline();
    let before = tl.state_checksum();
    let cfg = RippleEditConfig {
        scope: RippleScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipLocked,
        marker_mode: MarkerLinkMode::Ignore,
        allow_tempo_marker_shift: false,
        enforce_no_overlap: true,
        preserve_clip_fade_clamping: true,
    };
    let underflow = RippleEditCommand {
        kind: EditOperationKind::MoveRipple,
        anchor_track_id: 1,
        start_tick: 150,
        end_tick: 150,
        delta_ticks: -500,
    };
    assert_eq!(
        tl.apply_edit(&underflow, &cfg),
        Err(RippleEditError::TimeUnderflow)
    );
    assert_eq!(tl.state_checksum(), before);

    let overlap = RippleEditCommand {
        kind: EditOperationKind::MoveRipple,
        anchor_track_id: 1,
        start_tick: 150,
        end_tick: 150,
        delta_ticks: -150,
    };
    assert_eq!(
        tl.apply_edit(&overlap, &cfg),
        Err(RippleEditError::OverlapDetected {
            track_id: 1,
            left_clip: 101,
            right_clip: 102,
        })
    );
    assert_eq!(tl.state_checksum(), before);
}

#[test]
fn locked_source_track_and_locked_clip_behave_per_spec() {
    let mut tl = sample_timeline();
    let locked_cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 3,
        start_tick: 0,
        end_tick: 0,
        delta_ticks: 50,
    };
    assert_eq!(
        tl.apply_edit(&locked_cmd, &RippleEditConfig::default()),
        Err(RippleEditError::SourceTrackLocked(3))
    );

    if let Ok(locked_clip) = RippleClip::new(103, 1, 500, 600, true) {
        let _ = tl.add_clip(locked_clip);
    }
    let cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 1,
        start_tick: 450,
        end_tick: 450,
        delta_ticks: 100,
    };
    let report = match tl.apply_edit(&cmd, &RippleEditConfig::default()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(report.skipped_locked_clips, 1);
    assert_eq!(tl.clip(1, 103).map(|c| c.start_tick), Some(500));
}

#[test]
fn ripple_off_is_noop_and_tempo_marker_can_follow_when_enabled() {
    let mut tl = sample_timeline();
    let before = tl.state_checksum();
    let off_cfg = RippleEditConfig {
        scope: RippleScope::Off,
        ..RippleEditConfig::default()
    };
    let cmd = RippleEditCommand {
        kind: EditOperationKind::InsertGap,
        anchor_track_id: 1,
        start_tick: 150,
        end_tick: 150,
        delta_ticks: 40,
    };
    let off_report = match tl.apply_edit(&cmd, &off_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(off_report.checksum, before);
    assert_eq!(off_report.shifted_clips, 0);

    let tempo_cfg = RippleEditConfig {
        allow_tempo_marker_shift: true,
        ..RippleEditConfig::default()
    };
    let tempo_report = match tl.apply_edit(&cmd, &tempo_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(tempo_report.shifted_markers, 2);
    assert_eq!(tl.marker(3).map(|m| m.position_tick), Some(360));
    assert_eq!(tl.marker(4).map(|m| m.position_tick), Some(360));
}

#[test]
fn validation_errors_emit_chinese_messages() {
    let err = RippleEditError::LockedTrackConflict(7);
    assert!(err.to_string().contains("轨道 7 已锁定"));
    let err_empty = RippleEditError::EmptyTrackName;
    assert_eq!(err_empty.to_string(), "轨道名称不能为空");
    assert_eq!(
        RippleClip::new(1, 1, 200, 100, false),
        Err(RippleEditError::InvalidClipRange {
            clip_id: 1,
            start: 200,
            end: 100,
        })
    );
    assert_eq!(
        RippleClip::new(2, 1, 0, 50, false).and_then(|c| c.with_fades(30, 30)),
        Err(RippleEditError::InvalidFadeDuration { clip_id: 2 })
    );
}
