use super::*;

fn make_clip(id: u64, start: u64, end: u64, label: &str) -> ClipSegment {
    ClipSegment {
        clip_id: ClipId(id),
        source_id: id * 10,
        range: TimeRange { start, end },
        source_offset: 0,
        gain_db_milli: 0,
        fade_in_samples: 0,
        fade_out_samples: 0,
        muted: false,
        locked: false,
        label: label.to_string(),
    }
}

fn setup_track() -> (TrackPlaylists, PlaylistId, PlaylistId) {
    let mut track = TrackPlaylists::new(TrackId(1), "主音轨".to_string());
    let alt_a = match track.add_playlist("演唱版 A".to_string(), PlaylistRole::Alternate) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建播放列表失败：{err}");
            PlaylistId(0)
        }
    };
    let alt_b = match track.add_playlist("演唱版 B".to_string(), PlaylistRole::CompDraft) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "创建播放列表失败：{err}");
            PlaylistId(0)
        }
    };
    let main_id = track.main_playlist_id;
    let c1 = track.allocate_clip_id();
    if let Some(lane) = track.playlists.get_mut(&main_id.0) {
        lane.insert_clip(make_clip(c1.0, 0, 2000, "主轨底稿"));
    }
    let c2 = track.allocate_clip_id();
    if let Some(lane) = track.playlists.get_mut(&alt_a.0) {
        lane.insert_clip(make_clip(c2.0, 400, 1200, "A-主歌"));
    }
    let c3 = track.allocate_clip_id();
    if let Some(lane) = track.playlists.get_mut(&alt_b.0) {
        lane.insert_clip(make_clip(c3.0, 800, 1600, "B-副歌"));
    }
    (track, alt_a, alt_b)
}

#[test]
fn time_range_validation_and_subtract() {
    assert!(TimeRange::new(100, 100).is_err());
    assert!(TimeRange::new(200, 100).is_err());
    let Ok(base) = TimeRange::new(0, 1000) else {
        assert!(false, "合法范围不应报错");
        return;
    };
    let Ok(mid) = TimeRange::new(300, 700) else {
        assert!(false, "合法范围不应报错");
        return;
    };
    let split = base.subtract(mid);
    assert_eq!(
        split,
        vec![
            TimeRange { start: 0, end: 300 },
            TimeRange {
                start: 700,
                end: 1000
            }
        ]
    );
}

#[test]
fn resolve_selection_overlaps_respects_priority_and_merges() {
    let selections = vec![
        CompSelection {
            source_playlist: PlaylistId(2),
            range: TimeRange {
                start: 0,
                end: 1000,
            },
            priority: 1,
            crossfade_override: None,
        },
        CompSelection {
            source_playlist: PlaylistId(3),
            range: TimeRange {
                start: 400,
                end: 800,
            },
            priority: 5,
            crossfade_override: None,
        },
    ];
    let resolved = resolve_selection_overlaps(&selections);
    assert_eq!(resolved.len(), 3);
    assert_eq!(resolved[0].source_playlist, PlaylistId(2));
    assert_eq!(resolved[0].range, TimeRange { start: 0, end: 400 });
    assert_eq!(resolved[1].source_playlist, PlaylistId(3));
    assert_eq!(
        resolved[1].range,
        TimeRange {
            start: 400,
            end: 800
        }
    );
    assert_eq!(resolved[2].source_playlist, PlaylistId(2));
    assert_eq!(
        resolved[2].range,
        TimeRange {
            start: 800,
            end: 1000
        }
    );
}

#[test]
fn promote_trim_existing_splits_and_stitches_crossfades() {
    let (mut track, alt_a, alt_b) = setup_track();
    let selections = vec![
        CompSelection {
            source_playlist: alt_a,
            range: TimeRange {
                start: 400,
                end: 1200,
            },
            priority: 1,
            crossfade_override: None,
        },
        CompSelection {
            source_playlist: alt_b,
            range: TimeRange {
                start: 800,
                end: 1600,
            },
            priority: 2,
            crossfade_override: Some(CrossfadeSpec {
                length_samples: 120,
                curve: CrossfadeCurve::SCurve,
                center_ratio_bps: 5000,
                min_guard_samples: 16,
            }),
        },
    ];
    let policy = PromotePolicy::default();
    let Ok(plan) = apply_promote(&mut track, &selections, &policy) else {
        assert!(false, "提升至主轨应当成功");
        return;
    };
    assert_eq!(plan.result_clips.len(), 4);
    assert_eq!(plan.total_promoted_samples, 1200);
    assert_eq!(plan.seams.len(), 3);
    assert!(plan.backup_playlist_id.is_some());
    assert!(plan.trim_actions.iter().any(|t| t.kind == TrimKind::Split));

    if let Some(main_lane) = track.playlists.get(&track.main_playlist_id.0) {
        let issues = audit_main_lane_integrity(main_lane);
        assert!(issues.is_empty(), "主轨完整性异常：{issues:?}");
    } else {
        assert!(false, "主轨不存在");
    }
}

#[test]
fn promote_reject_overlap_returns_chinese_error() {
    let (track, alt_a, _) = setup_track();
    let selections = vec![CompSelection {
        source_playlist: alt_a,
        range: TimeRange {
            start: 400,
            end: 800,
        },
        priority: 1,
        crossfade_override: None,
    }];
    let policy = PromotePolicy {
        conflict_policy: ConflictPolicy::RejectOverlap,
        ..PromotePolicy::default()
    };
    let Err(err) = plan_promote(&track, &selections, &policy) else {
        assert!(false, "拒绝重叠策略应当返回错误");
        return;
    };
    assert!(err.to_string().contains("冲突策略拒绝重叠"));
}

#[test]
fn promote_keep_existing_preserves_main_and_promotes_only_gap() {
    let (mut track, alt_a, _) = setup_track();
    let extra = track.allocate_clip_id();
    if let Some(lane) = track.playlists.get_mut(&alt_a.0) {
        lane.insert_clip(make_clip(extra.0, 1800, 2600, "A-尾奏"));
    }
    let selections = vec![CompSelection {
        source_playlist: alt_a,
        range: TimeRange {
            start: 1800,
            end: 2600,
        },
        priority: 1,
        crossfade_override: None,
    }];
    let policy = PromotePolicy {
        conflict_policy: ConflictPolicy::KeepExisting,
        auto_backup_main: false,
        ..PromotePolicy::default()
    };
    let Ok(plan) = apply_promote(&mut track, &selections, &policy) else {
        assert!(false, "保留既有策略应当成功");
        return;
    };
    assert_eq!(plan.total_promoted_samples, 600);
    assert_eq!(plan.seams.len(), 1);
    assert_eq!(plan.backup_playlist_id, None);
    assert_eq!(
        plan.result_clips[0].range,
        TimeRange {
            start: 0,
            end: 2000
        }
    );
    assert_eq!(
        plan.result_clips[1].range,
        TimeRange {
            start: 2000,
            end: 2600
        }
    );
}

#[test]
fn promote_respects_locked_main_clip() {
    let (track, alt_a, _) = setup_track();
    let mut locked_track = track;
    if let Some(main_lane) = locked_track
        .playlists
        .get_mut(&locked_track.main_playlist_id.0)
    {
        if let Some(clip) = main_lane.clips.values_mut().next() {
            clip.locked = true;
        }
    }
    let selections = vec![CompSelection {
        source_playlist: alt_a,
        range: TimeRange {
            start: 400,
            end: 900,
        },
        priority: 1,
        crossfade_override: None,
    }];
    let Ok(plan) = plan_promote(&locked_track, &selections, &PromotePolicy::default()) else {
        assert!(false, "裁剪策略跳过锁定切片不应报错");
        return;
    };
    assert_eq!(plan.total_promoted_samples, 0);
    assert!(
        plan.trim_actions
            .iter()
            .any(|t| t.kind == TrimKind::SkippedLocked)
    );
}

#[test]
fn crossfade_clamping_and_gain_curves() {
    let spec = CrossfadeSpec {
        length_samples: 1000,
        curve: CrossfadeCurve::EqualPower,
        center_ratio_bps: 5000,
        min_guard_samples: 10,
    };
    let Some((range, clamped)) = compute_crossfade_range(500, 100, 120, &spec) else {
        assert!(false, "应当生成被限幅的交叉淡化范围");
        return;
    };
    assert!(clamped);
    assert!(range.start >= 450 && range.end <= 560);

    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Exponential,
        CrossfadeCurve::Logarithmic,
    ] {
        let (out0, in0) = evaluate_crossfade_gains(curve, 0);
        let (out1, in1) = evaluate_crossfade_gains(curve, 10_000);
        assert_eq!(out0, 10_000);
        assert_eq!(in0, 0);
        assert_eq!(out1, 0);
        assert_eq!(in1, 10_000);
    }
}

#[test]
fn muted_source_is_skipped_when_disallowed() {
    let (mut track, alt_a, _) = setup_track();
    if let Some(lane) = track.playlists.get_mut(&alt_a.0) {
        lane.muted = true;
    }
    let selections = vec![CompSelection {
        source_playlist: alt_a,
        range: TimeRange {
            start: 400,
            end: 800,
        },
        priority: 1,
        crossfade_override: None,
    }];
    let Ok(plan) = plan_promote(&track, &selections, &PromotePolicy::default()) else {
        assert!(false, "跳过静音源应当正常返回计划");
        return;
    };
    assert_eq!(plan.total_promoted_samples, 0);
    assert!(!plan.diagnostics.is_empty());
}

#[test]
fn invalid_policy_and_main_self_promote_fail() {
    let (track, _, _) = setup_track();
    let bad_policy = PromotePolicy {
        crossfade: CrossfadeSpec {
            center_ratio_bps: 10_001,
            ..CrossfadeSpec::default()
        },
        ..PromotePolicy::default()
    };
    let sel = vec![CompSelection {
        source_playlist: track.main_playlist_id,
        range: TimeRange { start: 0, end: 100 },
        priority: 1,
        crossfade_override: None,
    }];
    assert!(matches!(
        plan_promote(&track, &sel, &bad_policy),
        Err(PromoteError::InvalidCrossfadeRatio(10_001))
    ));
    assert!(matches!(
        plan_promote(&track, &sel, &PromotePolicy::default()),
        Err(PromoteError::CannotPromoteMainToSelf(_))
    ));
}
