use super::*;

fn sample_timeline() -> TimelineState {
    TimelineState {
        tracks: vec![
            TrackState {
                id: TrackId(1),
                name: String::from("主唱"),
                locked: false,
                ripple_exempt: false,
                clips: vec![
                    TimelineClip {
                        id: ClipId(101),
                        start_tick: 1_000,
                        length_ticks: 1_000,
                        source_offset_ticks: 0,
                        locked: false,
                    },
                    TimelineClip {
                        id: ClipId(102),
                        start_tick: 3_000,
                        length_ticks: 1_500,
                        source_offset_ticks: 200,
                        locked: false,
                    },
                ],
            },
            TrackState {
                id: TrackId(2),
                name: String::from("鼓组"),
                locked: false,
                ripple_exempt: false,
                clips: vec![TimelineClip {
                    id: ClipId(201),
                    start_tick: 2_500,
                    length_ticks: 1_000,
                    source_offset_ticks: 0,
                    locked: false,
                }],
            },
            TrackState {
                id: TrackId(3),
                name: String::from("旁白锁定"),
                locked: true,
                ripple_exempt: false,
                clips: vec![TimelineClip {
                    id: ClipId(301),
                    start_tick: 3_000,
                    length_ticks: 1_000,
                    source_offset_ticks: 0,
                    locked: false,
                }],
            },
        ],
        markers: vec![
            TimelineMarker {
                id: MarkerId(10),
                label: String::from("主歌"),
                position_tick: 500,
                locked: false,
            },
            TimelineMarker {
                id: MarkerId(11),
                label: String::from("副歌"),
                position_tick: 3_000,
                locked: false,
            },
            TimelineMarker {
                id: MarkerId(12),
                label: String::from("固定参考"),
                position_tick: 3_500,
                locked: true,
            },
        ],
        automation_lanes: vec![
            AutomationLane {
                id: LaneId(1),
                track_id: TrackId(1),
                parameter: String::from("音量"),
                locked: false,
                points: vec![
                    AutomationPoint {
                        id: PointId(1),
                        tick: 1_000,
                        value_milli: 0,
                    },
                    AutomationPoint {
                        id: PointId(2),
                        tick: 3_200,
                        value_milli: -3_000,
                    },
                ],
            },
            AutomationLane {
                id: LaneId(2),
                track_id: TrackId(2),
                parameter: String::from("声像"),
                locked: true,
                points: vec![AutomationPoint {
                    id: PointId(3),
                    tick: 3_400,
                    value_milli: 250,
                }],
            },
        ],
    }
}

#[test]
fn all_track_insert_gap_shifts_items_and_exempts_locked() -> Result<(), RippleError> {
    let timeline = sample_timeline();
    let request = RippleRequest {
        scope: RippleScope::AllTracks,
        operation: RippleOperation::InsertGap {
            anchor_tick: 2_500,
            duration_ticks: 1_000,
        },
        config: RippleConfig::default(),
    };

    let result = execute_ripple_edit(&timeline, &request)?;
    assert_eq!(result.plan.affected_tracks, vec![TrackId(1), TrackId(2)]);
    assert_eq!(result.plan.exempt_tracks, vec![TrackId(3)]);
    assert_eq!(result.plan.exempt_markers, vec![MarkerId(12)]);
    assert_eq!(result.plan.exempt_lanes, vec![LaneId(2)]);
    assert_eq!(result.next_timeline.tracks[0].clips[0].start_tick, 1_000);
    assert_eq!(result.next_timeline.tracks[0].clips[1].start_tick, 4_000);
    assert_eq!(result.next_timeline.tracks[1].clips[0].start_tick, 3_500);
    assert_eq!(result.next_timeline.tracks[2].clips[0].start_tick, 3_000);
    assert_eq!(result.next_timeline.markers[0].position_tick, 500);
    assert_eq!(result.next_timeline.markers[1].position_tick, 4_000);
    assert_eq!(result.next_timeline.markers[2].position_tick, 3_500);
    assert_eq!(
        result.next_timeline.automation_lanes[0].points[1].tick,
        4_200
    );
    assert_eq!(
        result.next_timeline.automation_lanes[1].points[0].tick,
        3_400
    );

    let restored = apply_ripple_undo(&result.next_timeline, &result.undo_plan)?;
    assert_eq!(restored, timeline);
    Ok(())
}

#[test]
fn single_track_delete_range_trims_and_roundtrips() -> Result<(), RippleError> {
    let timeline = sample_timeline();
    let request = RippleRequest {
        scope: RippleScope::SingleTrack {
            track_id: TrackId(1),
        },
        operation: RippleOperation::DeleteRange {
            start_tick: 1_500,
            end_tick: 3_500,
        },
        config: RippleConfig::default(),
    };

    let result = execute_ripple_edit(&timeline, &request)?;
    assert_eq!(result.plan.net_delta_ticks, -2_000);
    assert_eq!(result.next_timeline.tracks[0].clips[0].start_tick, 1_000);
    assert_eq!(result.next_timeline.tracks[0].clips[0].length_ticks, 500);
    assert_eq!(result.next_timeline.tracks[0].clips[1].start_tick, 1_500);
    assert_eq!(result.next_timeline.tracks[0].clips[1].length_ticks, 1_000);
    assert_eq!(
        result.next_timeline.tracks[0].clips[1].source_offset_ticks,
        700
    );
    assert_eq!(result.next_timeline.tracks[1].clips[0].start_tick, 2_500);
    assert_eq!(result.next_timeline.markers[1].position_tick, 3_000);
    assert_eq!(result.next_timeline.automation_lanes[0].points.len(), 1);
    assert_eq!(result.undo_plan.automation_restore_count, 1);

    let restored = apply_ripple_undo(&result.next_timeline, &result.undo_plan)?;
    assert_eq!(restored, timeline);
    Ok(())
}

#[test]
fn strict_reject_on_locked_track_returns_chinese_error() {
    let timeline = sample_timeline();
    let request = RippleRequest {
        scope: RippleScope::AllTracks,
        operation: RippleOperation::InsertGap {
            anchor_tick: 0,
            duration_ticks: 500,
        },
        config: RippleConfig {
            locked_track_policy: LockedTrackPolicy::StrictReject,
            ..RippleConfig::default()
        },
    };

    let err = execute_ripple_edit(&timeline, &request).err();
    assert_eq!(err, Some(RippleError::LockedTrackConflict { track_id: 3 }));
    if let Some(actual) = err {
        let msg = actual.to_string();
        assert!(msg.contains("已锁定"));
    }
}

#[test]
fn slip_offset_detects_overlap_and_underflow() {
    let timeline = sample_timeline();
    let overlap_req = RippleRequest {
        scope: RippleScope::SingleTrack {
            track_id: TrackId(1),
        },
        operation: RippleOperation::SlipOffset {
            anchor_tick: 2_500,
            delta_ticks: -1_500,
        },
        config: RippleConfig::default(),
    };
    let overlap_err = execute_ripple_edit(&timeline, &overlap_req).err();
    assert_eq!(
        overlap_err,
        Some(RippleError::ClipOverlapConflict {
            track_id: 1,
            left_clip_id: 101,
            right_clip_id: 102,
        })
    );

    let underflow_req = RippleRequest {
        scope: RippleScope::SingleTrack {
            track_id: TrackId(1),
        },
        operation: RippleOperation::SlipOffset {
            anchor_tick: 0,
            delta_ticks: -1_500,
        },
        config: RippleConfig::default(),
    };
    let underflow_err = execute_ripple_edit(&timeline, &underflow_req).err();
    assert_eq!(
        underflow_err,
        Some(RippleError::TimelineUnderflow {
            entity: "片段",
            id: 101,
            delta_ticks: -1_500,
        })
    );
}

#[test]
fn selected_tracks_and_always_sync_markers_work() -> Result<(), RippleError> {
    let timeline = sample_timeline();
    let request = RippleRequest {
        scope: RippleScope::SelectedTracks {
            track_ids: vec![TrackId(2)],
        },
        operation: RippleOperation::SlipOffset {
            anchor_tick: 2_000,
            delta_ticks: 600,
        },
        config: RippleConfig {
            marker_sync_policy: MarkerSyncPolicy::AlwaysSync,
            ..RippleConfig::default()
        },
    };

    let result = execute_ripple_edit(&timeline, &request)?;
    assert_eq!(result.next_timeline.tracks[0].clips[1].start_tick, 3_000);
    assert_eq!(result.next_timeline.tracks[1].clips[0].start_tick, 3_100);
    assert_eq!(result.next_timeline.markers[1].position_tick, 3_600);
    assert_eq!(result.next_timeline.markers[2].position_tick, 3_500);

    let restored = apply_ripple_undo(&result.next_timeline, &result.undo_plan)?;
    assert_eq!(restored, timeline);
    Ok(())
}

#[test]
fn disallow_clip_trim_rejects_partial_delete() {
    let timeline = sample_timeline();
    let request = RippleRequest {
        scope: RippleScope::SingleTrack {
            track_id: TrackId(1),
        },
        operation: RippleOperation::DeleteRange {
            start_tick: 1_500,
            end_tick: 2_000,
        },
        config: RippleConfig {
            allow_clip_trim_on_delete: false,
            ..RippleConfig::default()
        },
    };

    let err = execute_ripple_edit(&timeline, &request).err();
    assert_eq!(
        err,
        Some(RippleError::ClipTrimDisallowed {
            track_id: 1,
            clip_id: 101,
        })
    );
}
