use std::collections::BTreeSet;

use super::{
    AutomationPoint, ClipId, GlobalFollowPolicy, GlobalMarker, GroupId, LaneId, MarkerId,
    MeterChangeId, PointId, RippleEditEngine, RippleError, RippleMode, RippleOperation,
    TimeLockMode, TimeSignatureChange, TimelineClip, TimelineSnapshot, TrackId, TrackSpec,
};

fn build_track(id: u64, name: &str, locked: bool, groups: &[u64]) -> TrackSpec {
    let mut group_ids = BTreeSet::new();
    for g in groups {
        group_ids.insert(GroupId(*g));
    }
    TrackSpec {
        id: TrackId(id),
        name: String::from(name),
        locked,
        group_ids,
    }
}

fn build_demo_timeline() -> TimelineSnapshot {
    let mut tl = TimelineSnapshot::new();
    tl.insert_track(build_track(1, "主唱轨", false, &[10]));
    tl.insert_track(build_track(2, "和声轨", false, &[10]));
    tl.insert_track(build_track(3, "鼓组轨", false, &[]));

    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(101),
            track_id: TrackId(1),
            start_tick: 0,
            end_tick: 480,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(102),
            track_id: TrackId(1),
            start_tick: 960,
            end_tick: 1440,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(201),
            track_id: TrackId(2),
            start_tick: 960,
            end_tick: 1920,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(301),
            track_id: TrackId(3),
            start_tick: 960,
            end_tick: 1440,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );

    assert!(
        tl.insert_automation_point(AutomationPoint {
            id: PointId(1),
            lane_id: LaneId(10),
            track_id: TrackId(1),
            tick: 240,
            value_milli: 500,
        })
        .is_ok()
    );
    assert!(
        tl.insert_automation_point(AutomationPoint {
            id: PointId(2),
            lane_id: LaneId(10),
            track_id: TrackId(1),
            tick: 1000,
            value_milli: 800,
        })
        .is_ok()
    );
    assert!(
        tl.insert_automation_point(AutomationPoint {
            id: PointId(3),
            lane_id: LaneId(20),
            track_id: TrackId(2),
            tick: 1200,
            value_milli: 650,
        })
        .is_ok()
    );

    assert!(
        tl.insert_marker(GlobalMarker {
            id: MarkerId(1),
            name: String::from("主歌起点"),
            tick: 480,
            smpte_locked: false,
        })
        .is_ok()
    );
    assert!(
        tl.insert_marker(GlobalMarker {
            id: MarkerId(2),
            name: String::from("副歌起点"),
            tick: 960,
            smpte_locked: false,
        })
        .is_ok()
    );
    assert!(
        tl.insert_marker(GlobalMarker {
            id: MarkerId(3),
            name: String::from("片尾时间码锁点"),
            tick: 2000,
            smpte_locked: true,
        })
        .is_ok()
    );

    assert!(
        tl.insert_meter_change(TimeSignatureChange {
            id: MeterChangeId(1),
            tick: 960,
            numerator: 3,
            denominator: 4,
            smpte_locked: false,
        })
        .is_ok()
    );
    assert!(
        tl.insert_meter_change(TimeSignatureChange {
            id: MeterChangeId(2),
            tick: 2400,
            numerator: 6,
            denominator: 8,
            smpte_locked: true,
        })
        .is_ok()
    );

    tl
}

#[test]
fn test_all_tracks_ripple_insert_and_global_follow_with_rollback() {
    let mut tl = build_demo_timeline();
    let original = tl.clone();
    let policy = GlobalFollowPolicy::default();
    let op = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 960,
        duration_ticks: 480,
    };

    let tx = match RippleEditEngine::dry_run(&tl, RippleMode::AllTracks, &op, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "全轨波纹插入空白预演失败: {}", err);
            return;
        }
    };

    assert_eq!(tl, original);
    assert_eq!(tx.report.delta_ticks, 480);
    assert_eq!(tx.report.pivot_tick, 960);
    assert_eq!(tx.report.clip_shifts.len(), 3);
    assert_eq!(tx.report.automation_shifts.len(), 2);
    assert_eq!(tx.report.marker_shifts.len(), 1);
    assert_eq!(tx.report.meter_shifts.len(), 1);
    assert_eq!(tx.report.total_shifted_entities(), 7);
    assert!(tx.report.skipped_smpte_markers.contains(&MarkerId(3)));
    assert!(tx.report.skipped_smpte_meters.contains(&MeterChangeId(2)));

    assert!(RippleEditEngine::commit(&mut tl, &tx).is_ok());
    assert_eq!(tl.clips.get(&ClipId(101)).map(|c| c.start_tick), Some(0));
    assert_eq!(tl.clips.get(&ClipId(102)).map(|c| c.start_tick), Some(1440));
    assert_eq!(tl.clips.get(&ClipId(201)).map(|c| c.end_tick), Some(2400));
    assert_eq!(tl.clips.get(&ClipId(301)).map(|c| c.start_tick), Some(1440));
    assert_eq!(
        tl.automation_points.get(&PointId(1)).map(|p| p.tick),
        Some(240)
    );
    assert_eq!(
        tl.automation_points.get(&PointId(2)).map(|p| p.tick),
        Some(1480)
    );
    assert_eq!(
        tl.automation_points.get(&PointId(3)).map(|p| p.tick),
        Some(1680)
    );
    assert_eq!(tl.markers.get(&MarkerId(1)).map(|m| m.tick), Some(480));
    assert_eq!(tl.markers.get(&MarkerId(2)).map(|m| m.tick), Some(1440));
    assert_eq!(tl.markers.get(&MarkerId(3)).map(|m| m.tick), Some(2000));
    assert_eq!(
        tl.meter_changes.get(&MeterChangeId(1)).map(|m| m.tick),
        Some(1440)
    );
    assert_eq!(
        tl.meter_changes.get(&MeterChangeId(2)).map(|m| m.tick),
        Some(2400)
    );

    assert!(RippleEditEngine::rollback(&mut tl, &tx).is_ok());
    assert_eq!(tl, original);
}

#[test]
fn test_locked_track_blocks_ripple_and_optional_bypass() {
    let mut tl = build_demo_timeline();
    if let Some(track) = tl.tracks.get_mut(&TrackId(3)) {
        track.locked = true;
    }
    let snapshot_before = tl.clone();

    let op = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 960,
        duration_ticks: 240,
    };

    let strict_policy = GlobalFollowPolicy::default();
    let blocked =
        RippleEditEngine::apply_or_rollback(&mut tl, RippleMode::AllTracks, &op, &strict_policy);
    assert_eq!(
        blocked,
        Err(RippleError::LockedTrackBlocked {
            track_id: TrackId(3)
        })
    );
    if let Err(err) = blocked {
        assert!(err.to_string().contains("锁定保护状态"));
    }
    assert_eq!(tl, snapshot_before);

    let bypass_policy = GlobalFollowPolicy {
        protect_locked_tracks: false,
        ..GlobalFollowPolicy::default()
    };
    let tx = match RippleEditEngine::apply_or_rollback(
        &mut tl,
        RippleMode::AllTracks,
        &op,
        &bypass_policy,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "跳过锁定轨模式执行失败: {}", err);
            return;
        }
    };
    assert!(tx.report.skipped_locked_tracks.contains(&TrackId(3)));
    assert_eq!(tl.clips.get(&ClipId(301)).map(|c| c.start_tick), Some(960));
    assert_eq!(tl.clips.get(&ClipId(102)).map(|c| c.start_tick), Some(1200));
}

#[test]
fn test_linked_group_ripple_delete_and_automation_sync() {
    let mut tl = build_demo_timeline();
    let policy = GlobalFollowPolicy::default();
    let op = RippleOperation::RippleDelete {
        track_id: TrackId(1),
        start_tick: 960,
        end_tick: 1440,
    };

    let tx =
        match RippleEditEngine::apply_or_rollback(&mut tl, RippleMode::LinkedGroup, &op, &policy) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "编组波纹删除失败: {}", err);
                return;
            }
        };

    assert_eq!(tx.report.delta_ticks, -480);
    assert!(tx.report.affected_tracks.contains(&TrackId(1)));
    assert!(tx.report.affected_tracks.contains(&TrackId(2)));
    assert!(!tx.report.affected_tracks.contains(&TrackId(3)));
    assert!(!tl.clips.contains_key(&ClipId(102)));
    assert_eq!(tx.report.removed_clips.len(), 1);
    assert_eq!(
        tl.clips
            .get(&ClipId(201))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 1440))
    );
    assert!(!tl.automation_points.contains_key(&PointId(2)));
    assert!(!tl.automation_points.contains_key(&PointId(3)));
    assert_eq!(tx.report.removed_automation_points.len(), 2);
    assert_eq!(tl.clips.get(&ClipId(301)).map(|c| c.start_tick), Some(960));
    assert_eq!(tl.markers.get(&MarkerId(2)).map(|m| m.tick), Some(960));
}

#[test]
fn test_smpte_absolute_clip_protection_and_collision_barrier() {
    let mut tl = TimelineSnapshot::new();
    tl.insert_track(build_track(1, "对白轨", false, &[]));
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(1),
            track_id: TrackId(1),
            start_tick: 0,
            end_tick: 480,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(2),
            track_id: TrackId(1),
            start_tick: 500,
            end_tick: 800,
            time_lock: TimeLockMode::SmpteAbsolute,
        })
        .is_ok()
    );
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(3),
            track_id: TrackId(1),
            start_tick: 900,
            end_tick: 1200,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );

    let policy = GlobalFollowPolicy::default();

    let trim_locked = RippleOperation::RippleTrim {
        track_id: TrackId(1),
        clip_id: ClipId(2),
        new_end_tick: 850,
    };
    let trim_err = RippleEditEngine::dry_run(&tl, RippleMode::PerTrack, &trim_locked, &policy);
    assert_eq!(
        trim_err,
        Err(RippleError::SmpteLockedClipTrimForbidden(ClipId(2)))
    );

    let collide_op = RippleOperation::RippleDelete {
        track_id: TrackId(1),
        start_tick: 0,
        end_tick: 200,
    };
    let collide_err = RippleEditEngine::dry_run(&tl, RippleMode::PerTrack, &collide_op, &policy);
    assert_eq!(
        collide_err,
        Err(RippleError::SmpteClipCollision {
            moving_clip: ClipId(3),
            locked_clip: ClipId(2),
            track_id: TrackId(1),
        })
    );
    if let Err(err) = collide_err {
        assert!(err.to_string().contains("绝对时间锁定片段"));
    }

    let safe_insert = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 480,
        duration_ticks: 100,
    };
    let safe_tx = match RippleEditEngine::dry_run(&tl, RippleMode::PerTrack, &safe_insert, &policy)
    {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "不碰撞 SMPTE 片段的安全插入失败: {}", err);
            return;
        }
    };
    assert!(safe_tx.report.skipped_smpte_clips.contains(&ClipId(2)));
    assert_eq!(
        safe_tx
            .after_snapshot
            .clips
            .get(&ClipId(2))
            .map(|c| c.start_tick),
        Some(500)
    );
    assert_eq!(
        safe_tx
            .after_snapshot
            .clips
            .get(&ClipId(3))
            .map(|c| c.start_tick),
        Some(1000)
    );
}

#[test]
fn test_negative_time_underflow_and_boundary_validation() {
    let mut tl = TimelineSnapshot::new();
    tl.insert_track(build_track(1, "钢琴轨", false, &[]));
    tl.insert_track(build_track(2, "贝斯轨", false, &[]));
    assert!(
        tl.insert_clip(TimelineClip {
            id: ClipId(10),
            track_id: TrackId(1),
            start_tick: 120,
            end_tick: 480,
            time_lock: TimeLockMode::MusicalRelative,
        })
        .is_ok()
    );
    assert!(
        tl.insert_automation_point(AutomationPoint {
            id: PointId(10),
            lane_id: LaneId(1),
            track_id: TrackId(2),
            tick: 200,
            value_milli: 400,
        })
        .is_ok()
    );

    let policy = GlobalFollowPolicy::default();
    let shift_underflow = RippleOperation::RippleShift {
        track_id: TrackId(1),
        pivot_tick: 100,
        delta_ticks: -200,
    };
    let snapshot_before = tl.clone();
    let err = RippleEditEngine::apply_or_rollback(
        &mut tl,
        RippleMode::AllTracks,
        &shift_underflow,
        &policy,
    );
    assert_eq!(
        err,
        Err(RippleError::NegativeTimeUnderflow {
            entity_label: String::from("时间轴片段 10"),
            target_tick: -80,
        })
    );
    if let Err(detail) = err {
        assert!(detail.to_string().contains("下溢为负数"));
    }
    assert_eq!(tl, snapshot_before);

    let point_underflow = RippleOperation::RippleShift {
        track_id: TrackId(2),
        pivot_tick: 150,
        delta_ticks: -250,
    };
    let point_err = RippleEditEngine::dry_run(&tl, RippleMode::PerTrack, &point_underflow, &policy);
    assert_eq!(
        point_err,
        Err(RippleError::NegativeTimeUnderflow {
            entity_label: String::from("自动化断点 10"),
            target_tick: -50,
        })
    );

    let bad_neg_anchor = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: -10,
        duration_ticks: 100,
    };
    assert_eq!(
        RippleEditEngine::dry_run(&tl, RippleMode::AllTracks, &bad_neg_anchor, &policy),
        Err(RippleError::NegativeAnchor(-10))
    );

    let bad_duration = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 100,
        duration_ticks: 0,
    };
    assert_eq!(
        RippleEditEngine::dry_run(&tl, RippleMode::AllTracks, &bad_duration, &policy),
        Err(RippleError::InvalidDuration(0))
    );

    let bad_meter = tl.insert_meter_change(TimeSignatureChange {
        id: MeterChangeId(99),
        tick: 0,
        numerator: 4,
        denominator: 3,
        smpte_locked: false,
    });
    assert_eq!(
        bad_meter,
        Err(RippleError::InvalidTimeSignature {
            meter_id: MeterChangeId(99),
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn test_ripple_trim_per_track_and_overlap_conflict() {
    let mut tl = build_demo_timeline();
    let policy = GlobalFollowPolicy::default();

    let expand = RippleOperation::RippleTrim {
        track_id: TrackId(1),
        clip_id: ClipId(101),
        new_end_tick: 720,
    };
    let tx = match RippleEditEngine::apply_or_rollback(
        &mut tl,
        RippleMode::PerTrack,
        &expand,
        &policy,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "单轨波纹延长裁剪失败: {}", err);
            return;
        }
    };
    assert_eq!(tx.report.delta_ticks, 240);
    assert_eq!(tl.clips.get(&ClipId(101)).map(|c| c.end_tick), Some(720));
    assert_eq!(tl.clips.get(&ClipId(102)).map(|c| c.start_tick), Some(1200));
    assert_eq!(tl.clips.get(&ClipId(201)).map(|c| c.start_tick), Some(960));
    assert_eq!(
        tl.automation_points.get(&PointId(2)).map(|p| p.tick),
        Some(1240)
    );

    let overlap_off = RippleOperation::RippleTrim {
        track_id: TrackId(1),
        clip_id: ClipId(101),
        new_end_tick: 1300,
    };
    let overlap_err = RippleEditEngine::dry_run(&tl, RippleMode::Off, &overlap_off, &policy);
    assert_eq!(
        overlap_err,
        Err(RippleError::ClipOverlapConflict {
            first_clip: ClipId(101),
            second_clip: ClipId(102),
            track_id: TrackId(1),
        })
    );
}

#[test]
fn test_ripple_mode_off_and_group_global_follow_policy() {
    let mut tl = build_demo_timeline();
    let policy = GlobalFollowPolicy::default();

    let off_delete = RippleOperation::RippleDelete {
        track_id: TrackId(1),
        start_tick: 0,
        end_tick: 480,
    };
    let tx =
        match RippleEditEngine::apply_or_rollback(&mut tl, RippleMode::Off, &off_delete, &policy) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "关闭波纹模式删除失败: {}", err);
                return;
            }
        };
    assert_eq!(tx.report.delta_ticks, 0);
    assert!(!tl.clips.contains_key(&ClipId(101)));
    assert_eq!(tl.clips.get(&ClipId(102)).map(|c| c.start_tick), Some(960));
    assert_eq!(
        tl.automation_points.get(&PointId(2)).map(|p| p.tick),
        Some(1000)
    );

    let group_global_policy = GlobalFollowPolicy {
        allow_global_shift_in_group_mode: true,
        ..GlobalFollowPolicy::default()
    };
    let group_insert = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 960,
        duration_ticks: 120,
    };
    let tx_group = match RippleEditEngine::apply_or_rollback(
        &mut tl,
        RippleMode::LinkedGroup,
        &group_insert,
        &group_global_policy,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "编组模式开启全局跟随失败: {}", err);
            return;
        }
    };
    assert_eq!(tx_group.report.marker_shifts.len(), 1);
    assert_eq!(tx_group.report.meter_shifts.len(), 1);
    assert_eq!(tl.markers.get(&MarkerId(2)).map(|m| m.tick), Some(1080));
    assert_eq!(
        tl.meter_changes.get(&MeterChangeId(1)).map(|m| m.tick),
        Some(1080)
    );
}

#[test]
fn test_transaction_state_mismatch_prevents_dirty_commit_or_rollback() {
    let mut tl = build_demo_timeline();
    let policy = GlobalFollowPolicy::default();
    let op = RippleOperation::InsertSilence {
        track_id: TrackId(1),
        anchor_tick: 960,
        duration_ticks: 240,
    };

    let tx = match RippleEditEngine::dry_run(&tl, RippleMode::PerTrack, &op, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "事务预演失败: {}", err);
            return;
        }
    };

    assert!(
        tl.insert_marker(GlobalMarker {
            id: MarkerId(99),
            name: String::from("外部并发插入标记"),
            tick: 120,
            smpte_locked: false,
        })
        .is_ok()
    );

    assert_eq!(
        RippleEditEngine::commit(&mut tl, &tx),
        Err(RippleError::TransactionStateMismatch)
    );
    assert_eq!(
        RippleEditEngine::rollback(&mut tl, &tx),
        Err(RippleError::TransactionStateMismatch)
    );
}
