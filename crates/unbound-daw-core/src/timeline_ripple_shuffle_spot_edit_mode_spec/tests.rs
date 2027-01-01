use std::collections::BTreeSet;

use super::{
    AutomationLaneId, AutomationPoint, ClipId, EditCommand, EditGroup, EditMode, EditModeError,
    GroupId, IntegrityIssueKind, MusicalPosition, OverlapPolicy, RippleScope, SampleRange,
    SpotTarget, Timecode, TimecodeFrameRate, TimelineClip, TimelineClockSpec, TimelineEditEngine,
    TrackId, TrackLockMode,
};

fn default_clock() -> TimelineClockSpec {
    match TimelineClockSpec::new(48_000, 120_000, 4, 960) {
        Ok(c) => c,
        Err(_) => fallback_clock(),
    }
}

fn fallback_clock() -> TimelineClockSpec {
    TimelineClockSpec {
        sample_rate_hz: 48_000,
        bpm_milli: 120_000,
        beats_per_bar: 4,
        ppqn: 960,
    }
}

fn make_clip(
    id: u64,
    track_id: u64,
    start: u64,
    end: u64,
    original_timestamp: u64,
    locked: bool,
) -> TimelineClip {
    TimelineClip {
        id: ClipId(id),
        track_id: TrackId(track_id),
        range: SampleRange { start, end },
        source_offset: 0,
        original_timestamp,
        locked,
        label: format!("片段{}", id),
    }
}

#[test]
fn slip_mode_overlap_policies_and_detection() {
    let mut engine =
        TimelineEditEngine::new(default_clock(), EditMode::Slip, OverlapPolicy::Reject);
    assert!(
        engine
            .add_track(TrackId(1), "主唱轨", TrackLockMode::Unlocked)
            .is_ok()
    );

    let c1 = make_clip(1, 1, 10_000, 20_000, 10_000, false);
    assert!(
        engine
            .apply_command("插入片段1", EditCommand::InsertClip { clip: c1 })
            .is_ok()
    );

    let c2_overlap = make_clip(2, 1, 15_000, 25_000, 15_000, false);
    let err = engine.apply_command("插入重叠片段", EditCommand::InsertClip { clip: c2_overlap });
    assert!(matches!(err, Err(EditModeError::OverlapRejected(_))));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("重叠冲突"));
    }

    engine.set_overlap_policy(OverlapPolicy::AllowOverlay);
    let c2_overlay = make_clip(2, 1, 15_000, 25_000, 15_000, false);
    assert!(
        engine
            .apply_command("允许叠放", EditCommand::InsertClip { clip: c2_overlay })
            .is_ok()
    );
    let overlaps = engine.detect_overlaps(TrackId(1));
    assert!(matches!(overlaps, Ok(ref list) if list.len() == 1));
    let audit = engine.audit_integrity(false);
    assert!(!audit.passed);
    assert_eq!(audit.total_overlaps, 1);

    engine.set_overlap_policy(OverlapPolicy::TrimExisting);
    let c3_trim = make_clip(3, 1, 12_000, 22_000, 12_000, false);
    assert!(
        engine
            .apply_command(
                "覆盖裁剪已有片段",
                EditCommand::InsertClip { clip: c3_trim }
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 10_000,
            end: 12_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 22_000,
            end: 25_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.source_offset),
        Some(7_000)
    );
}

#[test]
fn shuffle_mode_insert_delete_reorder_and_trim_zero_gap() {
    let mut engine =
        TimelineEditEngine::new(default_clock(), EditMode::Shuffle, OverlapPolicy::Reject);
    assert!(
        engine
            .add_track(TrackId(1), "鼓组轨", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .add_automation_point(AutomationPoint {
                id: 100,
                lane_id: AutomationLaneId(1),
                track_id: TrackId(1),
                position: 12_000,
                value_milli: 750,
            })
            .is_ok()
    );

    assert!(
        engine
            .apply_command(
                "紧缩插入片段1",
                EditCommand::InsertClip {
                    clip: make_clip(1, 1, 5_000, 15_000, 5_000, false),
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 0,
            end: 10_000
        })
    );

    assert!(
        engine
            .apply_command(
                "紧缩插入片段2",
                EditCommand::InsertClip {
                    clip: make_clip(2, 1, 50_000, 55_000, 50_000, false),
                },
            )
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "紧缩插入片段3",
                EditCommand::InsertClip {
                    clip: make_clip(3, 1, 90_000, 98_000, 90_000, false),
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 10_000,
            end: 15_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(3)).map(|c| c.range),
        Some(SampleRange {
            start: 15_000,
            end: 23_000
        })
    );

    assert!(
        engine
            .apply_command(
                "紧缩重排片段3至首位",
                EditCommand::ShuffleReorderClip {
                    clip_id: ClipId(3),
                    target_index: 0,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(3)).map(|c| c.range),
        Some(SampleRange {
            start: 0,
            end: 8_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 8_000,
            end: 18_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 18_000,
            end: 23_000
        })
    );

    assert!(
        engine
            .apply_command(
                "紧缩裁剪片段1",
                EditCommand::TrimClipEnd {
                    clip_id: ClipId(1),
                    new_end: 14_000,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 14_000,
            end: 19_000
        })
    );

    assert!(
        engine
            .apply_command(
                "紧缩删除片段1",
                EditCommand::DeleteClip { clip_id: ClipId(1) },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(3)).map(|c| c.range),
        Some(SampleRange {
            start: 0,
            end: 8_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 8_000,
            end: 13_000
        })
    );

    let audit = engine.audit_integrity(true);
    assert!(audit.passed);
    assert_eq!(audit.total_shuffle_gaps, 0);
}

#[test]
fn ripple_single_group_and_all_tracks_with_automation_sync() {
    let mut engine = TimelineEditEngine::new(
        default_clock(),
        EditMode::Ripple(RippleScope::SingleTrack),
        OverlapPolicy::Reject,
    );
    assert!(
        engine
            .add_track(TrackId(1), "轨1", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackId(2), "轨2", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackId(3), "轨3", TrackLockMode::Unlocked)
            .is_ok()
    );

    let mut members = BTreeSet::new();
    members.insert(TrackId(1));
    members.insert(TrackId(2));
    assert!(
        engine
            .create_edit_group(EditGroup {
                id: GroupId(10),
                name: "立体声编组".to_string(),
                member_tracks: members,
                enabled: true,
                sync_ripple: true,
                sync_shuffle: true,
                sync_spot: true,
                sync_slip: true,
            })
            .is_ok()
    );

    assert!(
        engine
            .apply_command(
                "初始1",
                EditCommand::InsertClip {
                    clip: make_clip(1, 1, 0, 10_000, 0, false)
                }
            )
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "初始2",
                EditCommand::InsertClip {
                    clip: make_clip(2, 1, 10_000, 20_000, 10_000, false)
                }
            )
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "初始3",
                EditCommand::InsertClip {
                    clip: make_clip(3, 2, 10_000, 20_000, 10_000, false)
                }
            )
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "初始4",
                EditCommand::InsertClip {
                    clip: make_clip(4, 3, 10_000, 20_000, 10_000, false)
                }
            )
            .is_ok()
    );

    assert!(
        engine
            .add_automation_point(AutomationPoint {
                id: 1,
                lane_id: AutomationLaneId(1),
                track_id: TrackId(1),
                position: 15_000,
                value_milli: 500,
            })
            .is_ok()
    );
    assert!(
        engine
            .add_automation_point(AutomationPoint {
                id: 2,
                lane_id: AutomationLaneId(2),
                track_id: TrackId(2),
                position: 15_000,
                value_milli: 500,
            })
            .is_ok()
    );
    assert!(
        engine
            .add_automation_point(AutomationPoint {
                id: 3,
                lane_id: AutomationLaneId(3),
                track_id: TrackId(3),
                position: 15_000,
                value_milli: 500,
            })
            .is_ok()
    );

    engine.set_edit_mode(EditMode::Ripple(RippleScope::EditGroup));
    let diff = engine.apply_command(
        "编组波纹删除片段1",
        EditCommand::DeleteClip { clip_id: ClipId(1) },
    );
    assert!(diff.is_ok());
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 0,
            end: 10_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(3)).map(|c| c.range),
        Some(SampleRange {
            start: 0,
            end: 10_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(4)).map(|c| c.range),
        Some(SampleRange {
            start: 10_000,
            end: 20_000
        })
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(1))
            .and_then(|t| t.automation_points.get(&1))
            .map(|p| p.position),
        Some(5_000)
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(2))
            .and_then(|t| t.automation_points.get(&2))
            .map(|p| p.position),
        Some(5_000)
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(3))
            .and_then(|t| t.automation_points.get(&3))
            .map(|p| p.position),
        Some(15_000)
    );

    engine.set_edit_mode(EditMode::Ripple(RippleScope::AllTracks));
    assert!(
        engine
            .apply_command(
                "全轨波纹插入片段5",
                EditCommand::InsertClip {
                    clip: make_clip(5, 1, 0, 4_000, 0, false),
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(2)).map(|c| c.range),
        Some(SampleRange {
            start: 4_000,
            end: 14_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(3)).map(|c| c.range),
        Some(SampleRange {
            start: 4_000,
            end: 14_000
        })
    );
    assert_eq!(
        engine.find_clip(ClipId(4)).map(|c| c.range),
        Some(SampleRange {
            start: 14_000,
            end: 24_000
        })
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(3))
            .and_then(|t| t.automation_points.get(&3))
            .map(|p| p.position),
        Some(19_000)
    );
}

#[test]
fn spot_mode_timecode_bar_beat_and_original_timestamp_recovery() {
    let clock = default_clock();
    let tc = Timecode {
        hours: 0,
        minutes: 0,
        seconds: 2,
        frames: 15,
        frame_rate: TimecodeFrameRate::Fps30,
    };
    let sample_from_tc = clock.timecode_to_sample(tc);
    assert_eq!(sample_from_tc, Ok(120_000));
    assert_eq!(
        clock.sample_to_timecode(120_000, TimecodeFrameRate::Fps30),
        tc
    );

    let bar_pos = MusicalPosition {
        bar: 2,
        beat: 1,
        tick: 0,
    };
    let sample_from_bar = clock.musical_to_sample(bar_pos);
    assert_eq!(sample_from_bar, Ok(96_000));
    assert_eq!(clock.sample_to_musical(96_000), bar_pos);

    let mut engine = TimelineEditEngine::new(clock, EditMode::Spot, OverlapPolicy::Reject);
    assert!(
        engine
            .add_track(TrackId(1), "对白轨", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "插入对白片段",
                EditCommand::InsertClip {
                    clip: make_clip(1, 1, 10_000, 20_000, 48_000, false),
                },
            )
            .is_ok()
    );
    assert!(
        engine
            .add_automation_point(AutomationPoint {
                id: 7,
                lane_id: AutomationLaneId(1),
                track_id: TrackId(1),
                position: 12_000,
                value_milli: -300,
            })
            .is_ok()
    );

    assert!(
        engine
            .apply_command(
                "按时间码精准落位",
                EditCommand::SpotPlaceClip {
                    clip_id: ClipId(1),
                    target: SpotTarget::Timecode(tc),
                    shift_linked_automation: true,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 120_000,
            end: 130_000
        })
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(1))
            .and_then(|t| t.automation_points.get(&7))
            .map(|p| p.position),
        Some(122_000)
    );

    assert!(
        engine
            .apply_command(
                "按小节拍位落位",
                EditCommand::SpotPlaceClip {
                    clip_id: ClipId(1),
                    target: SpotTarget::BarBeat(bar_pos),
                    shift_linked_automation: true,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 96_000,
            end: 106_000
        })
    );

    assert!(
        engine
            .apply_command(
                "恢复原时间戳",
                EditCommand::SpotPlaceClip {
                    clip_id: ClipId(1),
                    target: SpotTarget::OriginalTimestamp,
                    shift_linked_automation: true,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 48_000,
            end: 58_000
        })
    );
    assert_eq!(
        engine
            .tracks()
            .get(&TrackId(1))
            .and_then(|t| t.automation_points.get(&7))
            .map(|p| p.position),
        Some(50_000)
    );

    assert!(
        engine
            .apply_command(
                "按采样点精准落位",
                EditCommand::SpotPlaceClip {
                    clip_id: ClipId(1),
                    target: SpotTarget::SamplePosition(5_000),
                    shift_linked_automation: false,
                },
            )
            .is_ok()
    );
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 5_000,
            end: 15_000
        })
    );
}

#[test]
fn track_lock_and_atomic_transaction_rollback() {
    let mut engine = TimelineEditEngine::new(
        default_clock(),
        EditMode::Ripple(RippleScope::AllTracks),
        OverlapPolicy::Reject,
    );
    assert!(
        engine
            .add_track(TrackId(1), "开放轨", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .add_track(TrackId(2), "锁定轨", TrackLockMode::FullLocked)
            .is_ok()
    );
    assert!(
        engine
            .set_track_lock(TrackId(2), TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "放置轨2片段",
                EditCommand::InsertClip {
                    clip: make_clip(2, 2, 10_000, 20_000, 10_000, false),
                },
            )
            .is_ok()
    );
    assert!(
        engine
            .set_track_lock(TrackId(2), TrackLockMode::PositionLocked)
            .is_ok()
    );

    let before = engine.snapshot();
    let tx_res = engine.apply_transaction(
        "原子事务测试",
        vec![
            EditCommand::InsertClip {
                clip: make_clip(1, 1, 0, 5_000, 0, false),
            },
            EditCommand::MoveClip {
                clip_id: ClipId(1),
                new_start: 2_000,
            },
        ],
    );
    assert!(matches!(
        tx_res,
        Err(EditModeError::TrackLocked {
            track_id: TrackId(2),
            lock_mode: TrackLockMode::PositionLocked
        })
    ));
    assert_eq!(engine.snapshot(), before);
    assert_eq!(engine.undo_len(), 1);
}

#[test]
fn undo_redo_deterministic_snapshot_diff_and_error_messages() {
    let mut engine =
        TimelineEditEngine::new(default_clock(), EditMode::Slip, OverlapPolicy::Reject);
    engine.set_max_history_depth(4);
    engine.set_sync_automation_on_ripple(true);
    assert_eq!(engine.edit_mode(), EditMode::Slip);
    assert_eq!(engine.clock().sample_rate_hz, 48_000);
    assert!(engine.groups().is_empty());

    assert!(
        engine
            .add_track(TrackId(1), "测试轨", TrackLockMode::Unlocked)
            .is_ok()
    );
    let diff_add = engine.apply_command(
        "添加片段1",
        EditCommand::InsertClip {
            clip: make_clip(1, 1, 1_000, 5_000, 1_000, false),
        },
    );
    assert!(matches!(diff_add, Ok(ref d) if !d.is_empty() && d.added_clips == vec![ClipId(1)]));

    let diff_move = engine.apply_command(
        "移动片段1",
        EditCommand::MoveClip {
            clip_id: ClipId(1),
            new_start: 3_000,
        },
    );
    assert!(matches!(diff_move, Ok(ref d) if d.changed_clips.len() == 1));
    assert_eq!(engine.undo_len(), 2);
    assert_eq!(engine.redo_len(), 0);

    let undo_diff = engine.undo();
    assert!(matches!(undo_diff, Ok(ref d) if d.changed_clips.len() == 1));
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 1_000,
            end: 5_000
        })
    );
    assert_eq!(engine.redo_len(), 1);

    let redo_diff = engine.redo();
    assert!(matches!(redo_diff, Ok(ref d) if d.changed_clips.len() == 1));
    assert_eq!(
        engine.find_clip(ClipId(1)).map(|c| c.range),
        Some(SampleRange {
            start: 3_000,
            end: 7_000
        })
    );

    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    let empty_err = engine.undo();
    assert!(matches!(empty_err, Err(EditModeError::HistoryEmpty)));
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("撤销栈为空"));
    }

    assert!(engine.redo().is_ok());
    assert!(engine.redo().is_ok());
    let redo_empty = engine.redo();
    assert!(matches!(redo_empty, Err(EditModeError::RedoEmpty)));
    if let Err(e) = redo_empty {
        assert!(e.to_string().contains("重做栈为空"));
    }
}

#[test]
fn clock_and_range_validation_and_audit_report_kinds() {
    assert!(matches!(
        TimelineClockSpec::new(0, 120_000, 4, 960),
        Err(EditModeError::InvalidClockSpec)
    ));
    let clock = default_clock();
    let bad_tc = Timecode {
        hours: 0,
        minutes: 60,
        seconds: 0,
        frames: 0,
        frame_rate: TimecodeFrameRate::Fps24,
    };
    assert!(matches!(
        clock.timecode_to_sample(bad_tc),
        Err(EditModeError::InvalidTimecode { .. })
    ));
    assert!(matches!(
        clock.musical_to_sample(MusicalPosition {
            bar: 0,
            beat: 1,
            tick: 0
        }),
        Err(EditModeError::InvalidMusicalPosition { .. })
    ));
    assert!(matches!(
        SampleRange::new(100, 100),
        Err(EditModeError::InvalidRange {
            start: 100,
            end: 100
        })
    ));

    let rates = [
        TimecodeFrameRate::Fps24,
        TimecodeFrameRate::Fps25,
        TimecodeFrameRate::Fps30,
        TimecodeFrameRate::Fps48,
        TimecodeFrameRate::Fps50,
        TimecodeFrameRate::Fps60,
    ];
    for r in rates {
        assert!(r.frames_per_second() >= 24);
    }

    let mut engine = TimelineEditEngine::new(clock, EditMode::Slip, OverlapPolicy::Reject);
    assert!(
        engine
            .add_track(TrackId(1), "审计轨", TrackLockMode::Unlocked)
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "放置非零起点片段",
                EditCommand::InsertClip {
                    clip: make_clip(1, 1, 500, 1_000, 500, false),
                },
            )
            .is_ok()
    );
    assert!(
        engine
            .apply_command(
                "放置留隙片段",
                EditCommand::InsertClip {
                    clip: make_clip(2, 1, 2_000, 3_000, 2_000, false),
                },
            )
            .is_ok()
    );
    let report = engine.audit_integrity(true);
    assert!(!report.passed);
    assert_eq!(report.total_tracks, 1);
    assert_eq!(report.total_clips, 2);
    assert_eq!(report.total_shuffle_gaps, 2);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::ShuffleNonZeroOrigin)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == IntegrityIssueKind::ShuffleGapDetected)
    );
}
