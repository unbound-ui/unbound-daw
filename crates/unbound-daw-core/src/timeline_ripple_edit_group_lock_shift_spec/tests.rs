use std::collections::BTreeSet;

use super::{
    AutomationEnvelope, AutomationPoint, AutomationRippleConfig, ClipBlueprint, ClipId,
    CrossfadeCurve, CrossfadeRepairConfig, EditGroup, EditGroupId, EnvelopeId, MarkerId, RegionId,
    RippleConfig, RippleError, RippleOperation, RippleScope, RippleTimelineState, StraddlePolicy,
    TempoAnchor, TempoAnchorId, TickRange, TimelineClip, TimelineMarker, TimelineRegion,
    TimelineTrack, TrackId, TrackLock, execute_ripple_edit,
};

fn build_demo_state() -> RippleTimelineState {
    let mut state = RippleTimelineState::default();
    state.add_track(TimelineTrack {
        id: TrackId(1),
        name: String::from("主唱轨"),
        lock: TrackLock::Unlocked,
        sync_lock_exempt: false,
        edit_group: Some(EditGroupId(10)),
    });
    state.add_track(TimelineTrack {
        id: TrackId(2),
        name: String::from("和声轨"),
        lock: TrackLock::Unlocked,
        sync_lock_exempt: false,
        edit_group: Some(EditGroupId(10)),
    });
    state.add_track(TimelineTrack {
        id: TrackId(3),
        name: String::from("锁定参考轨"),
        lock: TrackLock::PositionLocked,
        sync_lock_exempt: false,
        edit_group: Some(EditGroupId(10)),
    });
    state.add_track(TimelineTrack {
        id: TrackId(4),
        name: String::from("独立鼓轨"),
        lock: TrackLock::Unlocked,
        sync_lock_exempt: false,
        edit_group: None,
    });
    state.add_track(TimelineTrack {
        id: TrackId(5),
        name: String::from("完全锁定母带轨"),
        lock: TrackLock::Full,
        sync_lock_exempt: false,
        edit_group: None,
    });

    let mut members = BTreeSet::new();
    members.insert(TrackId(1));
    members.insert(TrackId(2));
    members.insert(TrackId(3));
    state.add_edit_group(EditGroup {
        id: EditGroupId(10),
        name: String::from("人声编组"),
        enabled: true,
        member_tracks: members,
    });

    let clips = [
        TimelineClip {
            id: ClipId(1),
            track_id: TrackId(1),
            start_tick: 0,
            end_tick: 480,
            source_offset_ticks: 0,
            label: String::from("主唱A"),
        },
        TimelineClip {
            id: ClipId(2),
            track_id: TrackId(1),
            start_tick: 480,
            end_tick: 960,
            source_offset_ticks: 0,
            label: String::from("主唱B"),
        },
        TimelineClip {
            id: ClipId(3),
            track_id: TrackId(2),
            start_tick: 240,
            end_tick: 720,
            source_offset_ticks: 0,
            label: String::from("和声A"),
        },
        TimelineClip {
            id: ClipId(4),
            track_id: TrackId(3),
            start_tick: 480,
            end_tick: 960,
            source_offset_ticks: 0,
            label: String::from("锁定参考"),
        },
        TimelineClip {
            id: ClipId(5),
            track_id: TrackId(4),
            start_tick: 480,
            end_tick: 960,
            source_offset_ticks: 0,
            label: String::from("鼓组B"),
        },
    ];
    for clip in clips {
        assert!(state.add_clip(clip).is_ok());
    }

    assert!(
        state
            .add_envelope(AutomationEnvelope {
                id: EnvelopeId(1),
                track_id: TrackId(1),
                parameter_name: String::from("音量"),
                points: vec![
                    AutomationPoint {
                        tick: 0,
                        value_milli: 0,
                    },
                    AutomationPoint {
                        tick: 480,
                        value_milli: 480,
                    },
                    AutomationPoint {
                        tick: 960,
                        value_milli: 960,
                    },
                ],
            })
            .is_ok()
    );

    assert!(
        state
            .add_marker(TimelineMarker {
                id: MarkerId(1),
                tick: 240,
                name: String::from("前奏"),
            })
            .is_ok()
    );
    assert!(
        state
            .add_marker(TimelineMarker {
                id: MarkerId(2),
                tick: 600,
                name: String::from("副歌"),
            })
            .is_ok()
    );
    assert!(
        state
            .add_region(TimelineRegion {
                id: RegionId(1),
                start_tick: 480,
                end_tick: 960,
                name: String::from("副歌段落"),
            })
            .is_ok()
    );
    assert!(
        state
            .add_tempo_anchor(TempoAnchor {
                id: TempoAnchorId(1),
                tick: 0,
                bpm_centi: 12000,
            })
            .is_ok()
    );
    assert!(
        state
            .add_tempo_anchor(TempoAnchor {
                id: TempoAnchorId(2),
                tick: 480,
                bpm_centi: 12800,
            })
            .is_ok()
    );

    if let Ok(lr) = TickRange::new(480, 960) {
        state.loop_range = Some(lr);
    }

    state
}

#[test]
fn test_per_track_insert_and_undo_redo_roundtrip() {
    let mut state = build_demo_state();
    let initial = state.clone();
    let cfg = RippleConfig {
        scope: RippleScope::PerTrack,
        straddle_policy: StraddlePolicy::SplitAtPivot,
        ripple_markers: false,
        ripple_loop_range: true,
        automation: AutomationRippleConfig::default(),
        crossfade_repair: CrossfadeRepairConfig::default(),
    };
    let op = RippleOperation::InsertTime {
        target_track: TrackId(1),
        at_tick: 480,
        duration_ticks: 240,
        inserted_clip: Some(ClipBlueprint {
            relative_start_ticks: 0,
            duration_ticks: 240,
            source_offset_ticks: 10,
            label: String::from("插入过门"),
        }),
    };

    let res = execute_ripple_edit(&mut state, &op, &cfg);
    assert!(res.is_ok());
    if let Ok(exec) = res {
        assert_eq!(exec.audit.net_delta_ticks, 240);
        assert_eq!(exec.audit.added_clip_count, 1);
        assert_eq!(exec.audit.shifted_clip_count, 1);
        assert_eq!(exec.audit.shifted_marker_count, 0);
        assert!(exec.audit.loop_range_updated);

        if let Some(c2) = state.clips.get(&ClipId(2)) {
            assert_eq!(c2.start_tick, 720);
            assert_eq!(c2.end_tick, 1200);
        } else {
            assert!(false);
        }
        if let Some(c5) = state.clips.get(&ClipId(5)) {
            assert_eq!(c5.start_tick, 480);
        } else {
            assert!(false);
        }
        if let Some(lr) = state.loop_range {
            assert_eq!(lr.start, 720);
            assert_eq!(lr.end, 1200);
        } else {
            assert!(false);
        }

        let after_state = state.clone();
        assert!(exec.delta.apply_undo(&mut state).is_ok());
        assert_eq!(state, initial);
        assert!(exec.delta.apply_redo(&mut state).is_ok());
        assert_eq!(state, after_state);
    }
}

#[test]
fn test_edit_group_ripple_with_lock_exemption_and_straddle_split() {
    let mut state = build_demo_state();
    let cfg = RippleConfig {
        scope: RippleScope::EditGroup,
        straddle_policy: StraddlePolicy::SplitAtPivot,
        ripple_markers: true,
        ripple_loop_range: false,
        automation: AutomationRippleConfig::default(),
        crossfade_repair: CrossfadeRepairConfig::default(),
    };
    let op = RippleOperation::InsertTime {
        target_track: TrackId(1),
        at_tick: 480,
        duration_ticks: 120,
        inserted_clip: None,
    };

    let res = execute_ripple_edit(&mut state, &op, &cfg);
    assert!(res.is_ok());
    if let Ok(exec) = res {
        assert!(exec.audit.affected_tracks.contains(&TrackId(1)));
        assert!(exec.audit.affected_tracks.contains(&TrackId(2)));
        assert!(exec.audit.locked_exempt_tracks.contains(&TrackId(3)));
        assert!(!exec.audit.affected_tracks.contains(&TrackId(4)));
        assert_eq!(exec.audit.split_clip_count, 1);
        assert_eq!(exec.audit.shifted_marker_count, 1);
        assert_eq!(exec.audit.shifted_region_count, 1);
        assert_eq!(exec.audit.shifted_tempo_anchor_count, 1);

        if let Some(c3) = state.clips.get(&ClipId(3)) {
            assert_eq!(c3.start_tick, 240);
            assert_eq!(c3.end_tick, 480);
        } else {
            assert!(false);
        }
        let split_right = state
            .clips
            .values()
            .find(|c| c.track_id == TrackId(2) && c.id != ClipId(3));
        assert!(split_right.is_some());
        if let Some(sr) = split_right {
            assert_eq!(sr.start_tick, 600);
            assert_eq!(sr.end_tick, 840);
            assert_eq!(sr.source_offset_ticks, 240);
        }
        if let Some(c4) = state.clips.get(&ClipId(4)) {
            assert_eq!(c4.start_tick, 480);
            assert_eq!(c4.end_tick, 960);
        } else {
            assert!(false);
        }
        if let Some(t1) = state.tempo_anchors.get(&TempoAnchorId(1)) {
            assert_eq!(t1.tick, 0);
        } else {
            assert!(false);
        }
        if let Some(t2) = state.tempo_anchors.get(&TempoAnchorId(2)) {
            assert_eq!(t2.tick, 600);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn test_all_tracks_delete_range_and_crossfade_rebuild() {
    let mut state = build_demo_state();
    let initial = state.clone();
    let cfg = RippleConfig {
        scope: RippleScope::AllTracks,
        straddle_policy: StraddlePolicy::SplitAtPivot,
        ripple_markers: false,
        ripple_loop_range: true,
        automation: AutomationRippleConfig::default(),
        crossfade_repair: CrossfadeRepairConfig {
            enabled: true,
            max_overlap_repair_ticks: 48,
            default_crossfade_ticks: 40,
            curve: CrossfadeCurve::EqualPower,
        },
    };
    let range = match TickRange::new(240, 480) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let op = RippleOperation::DeleteRange {
        target_track: TrackId(1),
        range,
    };

    let res = execute_ripple_edit(&mut state, &op, &cfg);
    assert!(res.is_ok());
    if let Ok(exec) = res {
        assert_eq!(exec.audit.net_delta_ticks, -240);
        assert!(exec.audit.locked_exempt_tracks.contains(&TrackId(3)));
        assert!(exec.audit.locked_exempt_tracks.contains(&TrackId(5)));
        assert!(exec.audit.rebuilt_crossfade_count >= 1);

        if let Some(c1) = state.clips.get(&ClipId(1)) {
            assert_eq!(c1.start_tick, 0);
            assert_eq!(c1.end_tick, 240);
        } else {
            assert!(false);
        }
        if let Some(c2) = state.clips.get(&ClipId(2)) {
            assert_eq!(c2.start_tick, 240);
            assert_eq!(c2.end_tick, 720);
        } else {
            assert!(false);
        }
        if let Some(c5) = state.clips.get(&ClipId(5)) {
            assert_eq!(c5.start_tick, 240);
            assert_eq!(c5.end_tick, 720);
        } else {
            assert!(false);
        }
        assert!(state.markers.get(&MarkerId(1)).is_none());
        if let Some(m2) = state.markers.get(&MarkerId(2)) {
            assert_eq!(m2.tick, 360);
        } else {
            assert!(false);
        }

        let cf_found = state.crossfades.values().any(|cf| {
            cf.track_id == TrackId(1) && cf.left_clip == ClipId(1) && cf.right_clip == ClipId(2)
        });
        assert!(cf_found);

        assert!(exec.delta.apply_undo(&mut state).is_ok());
        assert_eq!(state, initial);
    }
}

#[test]
fn test_straddle_reject_and_shift_whole_policies() {
    let mut state = build_demo_state();
    let snapshot = state.clone();
    let reject_cfg = RippleConfig {
        scope: RippleScope::EditGroup,
        straddle_policy: StraddlePolicy::RejectOverlap,
        ..RippleConfig::default()
    };
    let op = RippleOperation::InsertTime {
        target_track: TrackId(1),
        at_tick: 480,
        duration_ticks: 100,
        inserted_clip: None,
    };
    let err = execute_ripple_edit(&mut state, &op, &reject_cfg);
    assert!(matches!(
        err,
        Err(RippleError::StraddleClipRejected {
            clip_id: ClipId(3),
            pivot_tick: 480
        })
    ));
    assert_eq!(state, snapshot);

    let shift_cfg = RippleConfig {
        scope: RippleScope::EditGroup,
        straddle_policy: StraddlePolicy::ShiftWholeIfPastCenter,
        ..RippleConfig::default()
    };
    let ok_res = execute_ripple_edit(&mut state, &op, &shift_cfg);
    assert!(ok_res.is_ok());
    if let Some(c3) = state.clips.get(&ClipId(3)) {
        assert_eq!(c3.start_tick, 340);
        assert_eq!(c3.end_tick, 820);
    } else {
        assert!(false);
    }
}

#[test]
fn test_trim_tail_extend_and_shorten_ripple() {
    let mut state = build_demo_state();
    let cfg = RippleConfig {
        scope: RippleScope::PerTrack,
        ..RippleConfig::default()
    };

    let extend_op = RippleOperation::TrimTail {
        target_track: TrackId(1),
        clip_id: ClipId(1),
        new_end_tick: 600,
    };
    let r1 = execute_ripple_edit(&mut state, &extend_op, &cfg);
    assert!(r1.is_ok());
    if let Some(c2) = state.clips.get(&ClipId(2)) {
        assert_eq!(c2.start_tick, 600);
        assert_eq!(c2.end_tick, 1080);
    } else {
        assert!(false);
    }

    let shorten_op = RippleOperation::TrimTail {
        target_track: TrackId(1),
        clip_id: ClipId(1),
        new_end_tick: 360,
    };
    let r2 = execute_ripple_edit(&mut state, &shorten_op, &cfg);
    assert!(r2.is_ok());
    if let Some(c2) = state.clips.get(&ClipId(2)) {
        assert_eq!(c2.start_tick, 360);
        assert_eq!(c2.end_tick, 840);
    } else {
        assert!(false);
    }
}

#[test]
fn test_move_clip_and_paste_ripple() {
    let mut state = build_demo_state();
    let cfg = RippleConfig {
        scope: RippleScope::PerTrack,
        ..RippleConfig::default()
    };

    let move_op = RippleOperation::MoveClip {
        clip_id: ClipId(1),
        destination_track: TrackId(4),
        new_start_tick: 480,
    };
    let r1 = execute_ripple_edit(&mut state, &move_op, &cfg);
    assert!(r1.is_ok());
    if let Some(c2) = state.clips.get(&ClipId(2)) {
        assert_eq!(c2.start_tick, 0);
        assert_eq!(c2.end_tick, 480);
    } else {
        assert!(false);
    }
    if let Some(c1) = state.clips.get(&ClipId(1)) {
        assert_eq!(c1.track_id, TrackId(4));
        assert_eq!(c1.start_tick, 480);
        assert_eq!(c1.end_tick, 960);
    } else {
        assert!(false);
    }
    if let Some(c5) = state.clips.get(&ClipId(5)) {
        assert_eq!(c5.start_tick, 960);
        assert_eq!(c5.end_tick, 1440);
    } else {
        assert!(false);
    }

    let paste_op = RippleOperation::PasteRipple {
        target_track: TrackId(1),
        at_tick: 0,
        clips: vec![
            ClipBlueprint {
                relative_start_ticks: 0,
                duration_ticks: 120,
                source_offset_ticks: 0,
                label: String::from("粘贴1"),
            },
            ClipBlueprint {
                relative_start_ticks: 120,
                duration_ticks: 120,
                source_offset_ticks: 0,
                label: String::from("粘贴2"),
            },
        ],
    };
    let r2 = execute_ripple_edit(&mut state, &paste_op, &cfg);
    assert!(r2.is_ok());
    if let Ok(exec) = r2 {
        assert_eq!(exec.audit.added_clip_count, 2);
        assert_eq!(exec.audit.net_delta_ticks, 240);
    }
    if let Some(c2) = state.clips.get(&ClipId(2)) {
        assert_eq!(c2.start_tick, 240);
        assert_eq!(c2.end_tick, 720);
    } else {
        assert!(false);
    }
}

#[test]
fn test_automation_guard_points_prevent_slope_distortion() {
    let mut state = build_demo_state();
    let cfg = RippleConfig {
        scope: RippleScope::PerTrack,
        automation: AutomationRippleConfig {
            sync_automation: true,
            insert_guard_points: true,
            guard_epsilon_ticks: 2,
        },
        ..RippleConfig::default()
    };

    let insert_op = RippleOperation::InsertTime {
        target_track: TrackId(1),
        at_tick: 240,
        duration_ticks: 100,
        inserted_clip: None,
    };
    let res = execute_ripple_edit(&mut state, &insert_op, &cfg);
    assert!(res.is_ok());
    if let Ok(exec) = res {
        assert_eq!(exec.audit.inserted_guard_points, 2);
        if let Some(env) = state.envelopes.get(&EnvelopeId(1)) {
            assert!(env.points.contains(&AutomationPoint {
                tick: 240,
                value_milli: 240,
            }));
            assert!(env.points.contains(&AutomationPoint {
                tick: 340,
                value_milli: 240,
            }));
            assert!(env.points.contains(&AutomationPoint {
                tick: 580,
                value_milli: 480,
            }));
        } else {
            assert!(false);
        }
    }

    let delete_range = match TickRange::new(100, 340) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let del_op = RippleOperation::DeleteRange {
        target_track: TrackId(1),
        range: delete_range,
    };
    let del_res = execute_ripple_edit(&mut state, &del_op, &cfg);
    assert!(del_res.is_ok());
    if let Ok(exec) = del_res {
        assert!(exec.audit.inserted_guard_points >= 2);
        if let Some(env) = state.envelopes.get(&EnvelopeId(1)) {
            assert!(env.points.contains(&AutomationPoint {
                tick: 98,
                value_milli: 100,
            }));
            assert!(env.points.contains(&AutomationPoint {
                tick: 100,
                value_milli: 240,
            }));
        } else {
            assert!(false);
        }
    }
}

#[test]
fn test_micro_overlap_repair_and_limit_error() {
    let mut state = RippleTimelineState::new();
    state.add_track(TimelineTrack {
        id: TrackId(1),
        name: String::from("吉他轨"),
        lock: TrackLock::Unlocked,
        sync_lock_exempt: false,
        edit_group: None,
    });
    assert!(
        state
            .add_clip(TimelineClip {
                id: ClipId(1),
                track_id: TrackId(1),
                start_tick: 0,
                end_tick: 500,
                source_offset_ticks: 0,
                label: String::from("吉他A"),
            })
            .is_ok()
    );
    assert!(
        state
            .add_clip(TimelineClip {
                id: ClipId(2),
                track_id: TrackId(1),
                start_tick: 480,
                end_tick: 960,
                source_offset_ticks: 0,
                label: String::from("吉他B"),
            })
            .is_ok()
    );

    let repair_cfg = RippleConfig {
        scope: RippleScope::Off,
        crossfade_repair: CrossfadeRepairConfig {
            enabled: true,
            max_overlap_repair_ticks: 30,
            default_crossfade_ticks: 20,
            curve: CrossfadeCurve::SymmetricLinear,
        },
        ..RippleConfig::default()
    };
    let noop_trim = RippleOperation::TrimTail {
        target_track: TrackId(1),
        clip_id: ClipId(2),
        new_end_tick: 960,
    };
    let ok = execute_ripple_edit(&mut state, &noop_trim, &repair_cfg);
    assert!(ok.is_ok());
    if let Ok(exec) = ok {
        assert_eq!(exec.audit.repaired_overlap_count, 1);
        assert_eq!(exec.audit.rebuilt_crossfade_count, 1);
        if let (Some(c1), Some(c2)) = (state.clips.get(&ClipId(1)), state.clips.get(&ClipId(2))) {
            assert_eq!(c1.end_tick, 490);
            assert_eq!(c2.start_tick, 490);
            assert_eq!(c2.source_offset_ticks, 10);
        } else {
            assert!(false);
        }
    }

    let overflow_op = RippleOperation::TrimTail {
        target_track: TrackId(1),
        clip_id: ClipId(1),
        new_end_tick: 600,
    };
    let err = execute_ripple_edit(&mut state, &overflow_op, &repair_cfg);
    assert!(matches!(
        err,
        Err(RippleError::OverlapExceedsRepairLimit { .. })
    ));
}

#[test]
fn test_scope_off_local_delete_does_not_shift() {
    let mut state = build_demo_state();
    let cfg = RippleConfig {
        scope: RippleScope::Off,
        ..RippleConfig::default()
    };
    let range = match TickRange::new(100, 300) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let op = RippleOperation::DeleteRange {
        target_track: TrackId(1),
        range,
    };
    let res = execute_ripple_edit(&mut state, &op, &cfg);
    assert!(res.is_ok());
    if let Ok(exec) = res {
        assert_eq!(exec.audit.net_delta_ticks, 0);
        assert_eq!(exec.audit.split_clip_count, 1);
        if let Some(c2) = state.clips.get(&ClipId(2)) {
            assert_eq!(c2.start_tick, 480);
            assert_eq!(c2.end_tick, 960);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn test_simplified_chinese_error_messages() {
    let mut state = build_demo_state();
    let cfg = RippleConfig::default();

    let e_range = TickRange::new(500, 400);
    assert!(matches!(e_range, Err(RippleError::InvalidTickRange { .. })));
    if let Err(e) = e_range {
        assert!(e.to_string().contains("非法时间区间"));
    }

    let e_neg = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: -10,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &cfg,
    );
    assert!(matches!(
        e_neg,
        Err(RippleError::NegativeTimestampOutOfBounds { .. })
    ));
    if let Err(e) = e_neg {
        assert!(e.to_string().contains("负时间戳越界"));
    }

    let e_track = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(999),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &cfg,
    );
    assert!(matches!(
        e_track,
        Err(RippleError::TrackNotFound(TrackId(999)))
    ));
    if let Err(e) = e_track {
        assert!(e.to_string().contains("未找到指定轨道"));
    }

    let e_lock = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(5),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &cfg,
    );
    assert!(matches!(
        e_lock,
        Err(RippleError::TrackLockedConflict {
            track_id: TrackId(5),
            lock: TrackLock::Full
        })
    ));
    if let Err(e) = e_lock {
        assert!(e.to_string().contains("锁轨冲突"));
        assert!(e.to_string().contains("完全锁定"));
    }

    let e_no_group = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(4),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &RippleConfig {
            scope: RippleScope::EditGroup,
            ..cfg
        },
    );
    assert!(matches!(
        e_no_group,
        Err(RippleError::TrackNotInEditGroup {
            track_id: TrackId(4)
        })
    ));
    if let Err(e) = e_no_group {
        assert!(e.to_string().contains("编辑编组无效"));
    }

    if let Some(g) = state.edit_groups.get_mut(&EditGroupId(10)) {
        g.enabled = false;
    }
    let e_disabled_group = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &RippleConfig {
            scope: RippleScope::EditGroup,
            ..cfg
        },
    );
    assert!(matches!(
        e_disabled_group,
        Err(RippleError::InvalidEditGroup {
            group_id: EditGroupId(10)
        })
    ));
    if let Err(e) = e_disabled_group {
        assert!(e.to_string().contains("无效编辑编组"));
    }

    let e_empty = execute_ripple_edit(
        &mut state,
        &RippleOperation::PasteRipple {
            target_track: TrackId(1),
            at_tick: 0,
            clips: Vec::new(),
        },
        &cfg,
    );
    assert!(matches!(e_empty, Err(RippleError::EmptyPastePayload)));
    if let Err(e) = e_empty {
        assert!(e.to_string().contains("粘贴波纹内容为空"));
    }

    let e_dur = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: 0,
            duration_ticks: 0,
            inserted_clip: None,
        },
        &cfg,
    );
    assert!(matches!(
        e_dur,
        Err(RippleError::InvalidDuration { duration_ticks: 0 })
    ));
    if let Err(e) = e_dur {
        assert!(e.to_string().contains("非法时长参数"));
    }

    let e_bad_cf = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &RippleConfig {
            crossfade_repair: CrossfadeRepairConfig {
                enabled: true,
                max_overlap_repair_ticks: -1,
                default_crossfade_ticks: 10,
                curve: CrossfadeCurve::EqualPower,
            },
            ..cfg
        },
    );
    assert!(matches!(e_bad_cf, Err(RippleError::InvalidCrossfadeConfig)));
    if let Err(e) = e_bad_cf {
        assert!(e.to_string().contains("非法交叉淡化配置"));
    }

    let e_bad_auto = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: 0,
            duration_ticks: 100,
            inserted_clip: None,
        },
        &RippleConfig {
            automation: AutomationRippleConfig {
                sync_automation: true,
                insert_guard_points: true,
                guard_epsilon_ticks: 0,
            },
            ..cfg
        },
    );
    assert!(matches!(
        e_bad_auto,
        Err(RippleError::InvalidAutomationConfig)
    ));
    if let Err(e) = e_bad_auto {
        assert!(e.to_string().contains("非法自动化配置"));
    }

    let e_mismatch = execute_ripple_edit(
        &mut state,
        &RippleOperation::TrimTail {
            target_track: TrackId(2),
            clip_id: ClipId(1),
            new_end_tick: 500,
        },
        &cfg,
    );
    assert!(matches!(
        e_mismatch,
        Err(RippleError::ClipTrackMismatch { .. })
    ));
    if let Err(e) = e_mismatch {
        assert!(e.to_string().contains("片段轨道不匹配"));
    }

    let e_clip = execute_ripple_edit(
        &mut state,
        &RippleOperation::TrimTail {
            target_track: TrackId(1),
            clip_id: ClipId(999),
            new_end_tick: 500,
        },
        &cfg,
    );
    assert!(matches!(
        e_clip,
        Err(RippleError::ClipNotFound(ClipId(999)))
    ));
    if let Err(e) = e_clip {
        assert!(e.to_string().contains("未找到指定音频片段"));
    }

    let ok_exec = execute_ripple_edit(
        &mut state,
        &RippleOperation::InsertTime {
            target_track: TrackId(1),
            at_tick: 480,
            duration_ticks: 60,
            inserted_clip: None,
        },
        &cfg,
    );
    assert!(ok_exec.is_ok());
    if let Ok(exec) = ok_exec {
        state.loop_range = None;
        let undo_err = exec.delta.apply_undo(&mut state);
        assert!(matches!(
            undo_err,
            Err(RippleError::UndoStateMismatch { .. })
        ));
        if let Err(e) = undo_err {
            assert!(e.to_string().contains("撤销状态不一致"));
        }
    }
}
