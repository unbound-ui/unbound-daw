use std::collections::BTreeSet;

use super::{
    CleanupPolicy, CleanupScope, ClipChangeKind, ClipDiffField, ClipId, CloneVersionOptions,
    GroupId, IntervalDiffKind, PlaylistClip, RetentionReason, SwitchTriggerSource, TimeRange,
    TrackId, TrackVersionError, TrackVersionPlaylistRegistry, VersionId,
};

fn build_clip(
    clip_id: u64,
    asset: &str,
    start_tick: u64,
    end_tick: u64,
    gain_millidb: i32,
    muted: bool,
) -> PlaylistClip {
    PlaylistClip {
        clip_id: ClipId(clip_id),
        source_asset_id: asset.to_string(),
        range: TimeRange {
            start_tick,
            end_tick,
        },
        source_offset_tick: 0,
        gain_millidb,
        muted,
        fade_in_ticks: 10,
        fade_out_ticks: 10,
        color_tag: "海蓝".to_string(),
        label: format!("素材片段{}", clip_id),
    }
}

#[test]
fn single_track_version_lifecycle_and_clone() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(
        TrackId(1),
        "主唱轨",
        "初版主唱",
        Some("take_a".to_string()),
        false,
        1_000,
    );
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };

    let clip1 = build_clip(101, "vocal_take_1.wav", 0, 1_000, 0, false);
    assert!(registry.upsert_clip(TrackId(1), v1, clip1, 1_100).is_ok());

    let overlap_clip = build_clip(102, "vocal_take_2.wav", 500, 1_500, 0, false);
    let overlap_err = registry.upsert_clip(TrackId(1), v1, overlap_clip, 1_200);
    assert!(matches!(
        overlap_err,
        Err(TrackVersionError::ClipOverlap { .. })
    ));

    let v2_res = registry.clone_version(
        TrackId(1),
        v1,
        CloneVersionOptions {
            new_name: "精修版主唱".to_string(),
            group_sync_key: Some("take_b".to_string()),
            activate_immediately: true,
            copy_notes: true,
        },
        2_000,
    );
    assert!(v2_res.is_ok());
    let Ok(v2) = v2_res else {
        return;
    };

    let active = registry.active_version(TrackId(1));
    assert!(active.is_ok());
    if let Ok(active_ver) = active {
        assert_eq!(active_ver.version_id, v2);
        assert_eq!(active_ver.parent_version_id, Some(v1));
        assert_eq!(active_ver.clips.len(), 1);
    }

    let prev = registry.switch_active_version(TrackId(1), v1, 2_500);
    assert_eq!(prev, Ok(v2));
    assert_eq!(registry.switch_audit_log().len(), 2);
    assert_eq!(
        registry.switch_audit_log()[1].source,
        SwitchTriggerSource::SingleTrack
    );
}

#[test]
fn group_linked_clone_and_atomic_switch() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    assert!(
        registry
            .register_track(
                TrackId(10),
                "底鼓轨",
                "鼓组A",
                Some("drum_a".to_string()),
                false,
                100
            )
            .is_ok()
    );
    assert!(
        registry
            .register_track(
                TrackId(11),
                "军鼓轨",
                "鼓组A",
                Some("drum_a".to_string()),
                false,
                100
            )
            .is_ok()
    );

    let mut members = BTreeSet::new();
    members.insert(TrackId(10));
    members.insert(TrackId(11));
    assert!(
        registry
            .create_group(GroupId(1), "鼓组编组", members, true, true)
            .is_ok()
    );

    let cloned_res = registry.clone_group_versions(GroupId(1), "鼓组B", "drum_b", true, 500);
    assert!(cloned_res.is_ok());
    let Ok(cloned_map) = cloned_res else {
        return;
    };
    assert_eq!(cloned_map.len(), 2);

    if let Ok(active10) = registry.active_version(TrackId(10)) {
        assert_eq!(active10.group_sync_key.as_deref(), Some("drum_b"));
    }
    if let Ok(active11) = registry.active_version(TrackId(11)) {
        assert_eq!(active11.group_sync_key.as_deref(), Some("drum_b"));
    }

    let missing_err = registry.switch_group_by_sync_key(GroupId(1), "drum_missing", 600);
    assert!(matches!(
        missing_err,
        Err(TrackVersionError::GroupSyncKeyNotFound { .. })
    ));

    let back_res = registry.switch_group_by_sync_key(GroupId(1), "drum_a", 700);
    assert!(back_res.is_ok());
    if let Ok(outcome) = back_res {
        assert_eq!(outcome.switched_tracks.len(), 2);
        assert!(outcome.skipped_tracks.is_empty());
    }
}

#[test]
fn group_relaxed_switch_reports_skipped_tracks() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    assert!(
        registry
            .register_track(
                TrackId(20),
                "吉他左",
                "吉他A",
                Some("gtr_a".to_string()),
                false,
                100
            )
            .is_ok()
    );
    assert!(
        registry
            .register_track(
                TrackId(21),
                "吉他右",
                "吉他A",
                Some("gtr_a".to_string()),
                false,
                100
            )
            .is_ok()
    );
    assert!(
        registry
            .create_blank_version(TrackId(20), "吉他B", Some("gtr_b".to_string()), false, 200)
            .is_ok()
    );

    let mut members = BTreeSet::new();
    members.insert(TrackId(20));
    members.insert(TrackId(21));
    assert!(
        registry
            .create_group(GroupId(2), "吉他宽松组", members, true, false)
            .is_ok()
    );

    let switch_res = registry.switch_group_by_sync_key(GroupId(2), "gtr_b", 300);
    assert!(switch_res.is_ok());
    if let Ok(outcome) = switch_res {
        assert_eq!(outcome.switched_tracks.len(), 1);
        assert!(outcome.switched_tracks.contains_key(&TrackId(20)));
        assert_eq!(outcome.skipped_tracks.len(), 1);
        assert!(outcome.skipped_tracks.contains_key(&TrackId(21)));
    }
}

#[test]
fn version_clip_and_timeline_interval_diff_accuracy() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(TrackId(30), "贝斯轨", "版本1", None, false, 100);
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };

    assert!(
        registry
            .upsert_clip(
                TrackId(30),
                v1,
                build_clip(1, "bass_a.wav", 0, 1_000, 0, false),
                110
            )
            .is_ok()
    );
    assert!(
        registry
            .upsert_clip(
                TrackId(30),
                v1,
                build_clip(2, "bass_b.wav", 1_000, 2_000, 0, false),
                120
            )
            .is_ok()
    );
    assert!(
        registry
            .upsert_clip(
                TrackId(30),
                v1,
                build_clip(3, "bass_c.wav", 2_000, 3_000, 0, false),
                130
            )
            .is_ok()
    );

    let v2_res = registry.clone_version(
        TrackId(30),
        v1,
        CloneVersionOptions {
            new_name: "版本2".to_string(),
            group_sync_key: None,
            activate_immediately: false,
            copy_notes: false,
        },
        200,
    );
    assert!(v2_res.is_ok());
    let Ok(v2) = v2_res else {
        return;
    };

    assert!(
        registry
            .upsert_clip(
                TrackId(30),
                v2,
                build_clip(2, "bass_b.wav", 1_000, 2_000, -300, false),
                210
            )
            .is_ok()
    );
    assert!(
        registry
            .remove_clip(TrackId(30), v2, ClipId(3), 220)
            .is_ok()
    );
    assert!(
        registry
            .upsert_clip(
                TrackId(30),
                v2,
                build_clip(4, "bass_d.wav", 3_000, 4_000, 0, false),
                230
            )
            .is_ok()
    );

    let report_res = registry.diff_versions(TrackId(30), v1, v2);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };

    assert_eq!(report.summary.unchanged_clips, 1);
    assert_eq!(report.summary.modified_clips, 1);
    assert_eq!(report.summary.removed_clips, 1);
    assert_eq!(report.summary.added_clips, 1);
    assert_eq!(report.summary.total_covered_ticks, 4_000);
    assert_eq!(report.summary.identical_ticks, 1_000);
    assert_eq!(report.summary.diff_ticks, 3_000);
    assert_eq!(report.summary.similarity_bps, 2_500);
    assert_eq!(report.summary.interval_diff_count, 3);

    let clip2_diff = report.clip_diffs.iter().find(|d| d.clip_id == ClipId(2));
    assert!(clip2_diff.is_some());
    if let Some(d2) = clip2_diff {
        assert_eq!(d2.kind, ClipChangeKind::Modified);
        assert!(d2.changed_fields.contains(&ClipDiffField::Gain));
    }

    assert_eq!(report.timeline_diffs.len(), 4);
    assert_eq!(report.timeline_diffs[0].kind, IntervalDiffKind::Identical);
    assert_eq!(
        report.timeline_diffs[1].kind,
        IntervalDiffKind::ContentChanged
    );
    assert_eq!(report.timeline_diffs[2].kind, IntervalDiffKind::OnlyInBase);
    assert_eq!(
        report.timeline_diffs[3].kind,
        IntervalDiffKind::OnlyInTarget
    );

    let same_err = registry.diff_versions(TrackId(30), v1, v1);
    assert!(matches!(
        same_err,
        Err(TrackVersionError::SameVersionDiffNotAllowed { .. })
    ));
}

#[test]
fn readonly_lock_protection_and_clone_from_locked() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(TrackId(40), "钢琴轨", "定稿版", None, false, 100);
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };
    let v2_res = registry.create_blank_version(TrackId(40), "备用版", None, true, 150);
    assert!(v2_res.is_ok());
    let Ok(v2) = v2_res else {
        return;
    };

    assert!(
        registry
            .lock_version(TrackId(40), v1, "客户已确认定稿", 200)
            .is_ok()
    );

    assert!(matches!(
        registry.rename_version(TrackId(40), v1, "尝试改名", 210),
        Err(TrackVersionError::VersionLocked { .. })
    ));
    assert!(matches!(
        registry.update_version_notes(TrackId(40), v1, "尝试改备注", 220),
        Err(TrackVersionError::VersionLocked { .. })
    ));
    assert!(matches!(
        registry.upsert_clip(
            TrackId(40),
            v1,
            build_clip(1, "piano.wav", 0, 500, 0, false),
            230
        ),
        Err(TrackVersionError::VersionLocked { .. })
    ));
    assert!(matches!(
        registry.delete_version(TrackId(40), v1),
        Err(TrackVersionError::VersionLocked { .. })
    ));

    let cloned_from_locked = registry.clone_version(
        TrackId(40),
        v1,
        CloneVersionOptions {
            new_name: "基于定稿微调".to_string(),
            group_sync_key: None,
            activate_immediately: false,
            copy_notes: true,
        },
        240,
    );
    assert!(cloned_from_locked.is_ok());
    if let Ok(v3) = cloned_from_locked {
        if let Ok(v3_state) = registry.get_version(TrackId(40), v3) {
            assert!(!v3_state.locked);
        }
        assert!(
            registry
                .upsert_clip(
                    TrackId(40),
                    v3,
                    build_clip(2, "piano_edit.wav", 0, 500, 0, false),
                    250
                )
                .is_ok()
        );
    }

    assert!(registry.switch_active_version(TrackId(40), v1, 260).is_ok());
    assert!(registry.switch_active_version(TrackId(40), v2, 270).is_ok());
    assert!(registry.unlock_version(TrackId(40), v1, 280).is_ok());
    assert!(
        registry
            .rename_version(TrackId(40), v1, "解锁后可改名", 290)
            .is_ok()
    );
}

#[test]
fn inactive_version_cleanup_audit_and_execution() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(TrackId(50), "合成器轨", "草稿1", None, false, 1_000);
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };
    assert!(
        registry
            .upsert_clip(
                TrackId(50),
                v1,
                build_clip(1, "synth1.wav", 0, 400, 0, false),
                1_000
            )
            .is_ok()
    );

    let v2_res = registry.create_blank_version(TrackId(50), "锁版2", None, false, 2_000);
    assert!(v2_res.is_ok());
    let Ok(v2) = v2_res else {
        return;
    };
    assert!(
        registry
            .lock_version(TrackId(50), v2, "母带备份", 2_000)
            .is_ok()
    );

    let v3_res = registry.create_blank_version(TrackId(50), "父版本3", None, false, 3_000);
    assert!(v3_res.is_ok());
    let Ok(v3) = v3_res else {
        return;
    };

    let v4_res = registry.clone_version(
        TrackId(50),
        v3,
        CloneVersionOptions {
            new_name: "当前激活4".to_string(),
            group_sync_key: None,
            activate_immediately: true,
            copy_notes: false,
        },
        4_000,
    );
    assert!(v4_res.is_ok());
    let Ok(v4) = v4_res else {
        return;
    };

    let v5_res = registry.create_blank_version(TrackId(50), "最新备用5", None, false, 9_500);
    assert!(v5_res.is_ok());
    let Ok(v5) = v5_res else {
        return;
    };

    let policy = CleanupPolicy {
        min_keep_inactive_per_track: 1,
        min_age_ms: 1_000,
        protect_locked: true,
        protect_parent_of_active: true,
        protect_group_synced: false,
        max_delete_per_run: Some(5),
    };

    let plan_res =
        registry.audit_inactive_cleanup(10_000, CleanupScope::SingleTrack(TrackId(50)), &policy);
    assert!(plan_res.is_ok());
    let Ok(plan) = plan_res else {
        return;
    };

    assert_eq!(plan.reclaimable_versions, 1);
    assert_eq!(plan.reclaimable_clips, 1);
    assert_eq!(plan.candidates[0].version_id, v1);

    let find_reasons = |vid: VersionId| -> BTreeSet<RetentionReason> {
        match plan.retained.iter().find(|r| r.version_id == vid) {
            Some(r) => r.reasons.clone(),
            None => BTreeSet::new(),
        }
    };
    assert!(find_reasons(v2).contains(&RetentionReason::ReadOnlyLocked));
    assert!(find_reasons(v3).contains(&RetentionReason::ParentOfActiveVersion));
    assert!(find_reasons(v4).contains(&RetentionReason::ActiveVersion));
    assert!(find_reasons(v5).contains(&RetentionReason::WithinMinAgeWindow));
    assert!(find_reasons(v5).contains(&RetentionReason::KeepRecentInactiveQuota));

    let exec_res =
        registry.execute_inactive_cleanup(10_000, CleanupScope::SingleTrack(TrackId(50)), &policy);
    assert!(exec_res.is_ok());
    let Ok(record) = exec_res else {
        return;
    };
    assert_eq!(record.deleted_versions.len(), 1);
    assert_eq!(record.reclaimed_clips, 1);
    assert_eq!(registry.cleanup_audit_log().len(), 1);
    assert!(registry.get_version(TrackId(50), v1).is_err());
    assert!(registry.get_version(TrackId(50), v2).is_ok());
    assert!(registry.get_version(TrackId(50), v3).is_ok());
    assert!(registry.get_version(TrackId(50), v4).is_ok());
    assert!(registry.get_version(TrackId(50), v5).is_ok());
}

#[test]
fn group_diff_and_error_messages_are_chinese() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let t1_v1 = registry.register_track(
        TrackId(60),
        "弦乐1",
        "编曲A",
        Some("arr_a".to_string()),
        false,
        100,
    );
    let t2_v1 = registry.register_track(
        TrackId(61),
        "弦乐2",
        "编曲A",
        Some("arr_a".to_string()),
        false,
        100,
    );
    assert!(t1_v1.is_ok() && t2_v1.is_ok());

    let mut members = BTreeSet::new();
    members.insert(TrackId(60));
    members.insert(TrackId(61));
    assert!(
        registry
            .create_group(GroupId(6), "弦乐组", members, true, true)
            .is_ok()
    );

    let cloned = registry.clone_group_versions(GroupId(6), "编曲B", "arr_b", false, 200);
    assert!(cloned.is_ok());
    if let Ok(map) = cloned {
        if let Some(&v60_b) = map.get(&TrackId(60)) {
            assert!(
                registry
                    .upsert_clip(
                        TrackId(60),
                        v60_b,
                        build_clip(7, "strings.wav", 0, 800, 0, false),
                        250
                    )
                    .is_ok()
            );
        }
    }

    let group_diff = registry.diff_group_versions(GroupId(6), "arr_a", "arr_b");
    assert!(group_diff.is_ok());
    if let Ok(gd) = group_diff {
        assert_eq!(gd.track_reports.len(), 2);
        assert!(gd.missing_tracks.is_empty());
        if let Some(r60) = gd.track_reports.get(&TrackId(60)) {
            assert_eq!(r60.summary.added_clips, 1);
        }
    }

    let err_text = TrackVersionError::InvalidTimeRange {
        start_tick: 100,
        end_tick: 50,
    }
    .to_string();
    assert!(err_text.contains("时间区间无效"));

    let bad_policy = CleanupPolicy {
        max_delete_per_run: Some(0),
        ..CleanupPolicy::default()
    };
    let policy_err = registry.audit_inactive_cleanup(1_000, CleanupScope::AllTracks, &bad_policy);
    assert!(matches!(
        policy_err,
        Err(TrackVersionError::InvalidCleanupPolicy { .. })
    ));
}

#[test]
fn group_lock_unlock_dissolve_and_validation_guards() {
    let mut registry = TrackVersionPlaylistRegistry::with_max_versions_per_track(2);
    let v1_res = registry.register_track(
        TrackId(70),
        "打击乐1",
        "初版",
        Some("perc_v1".to_string()),
        false,
        100,
    );
    let v2_res = registry.register_track(
        TrackId(71),
        "打击乐2",
        "初版",
        Some("perc_v1".to_string()),
        false,
        100,
    );
    assert!(v1_res.is_ok() && v2_res.is_ok());
    let (Ok(v1), Ok(_v2)) = (v1_res, v2_res) else {
        return;
    };

    let mut members = BTreeSet::new();
    members.insert(TrackId(70));
    members.insert(TrackId(71));
    assert!(
        registry
            .create_group(GroupId(7), "打击乐编组", members, true, true)
            .is_ok()
    );

    let locked_map =
        registry.lock_group_versions_by_sync_key(GroupId(7), "perc_v1", "联排锁版", 200);
    assert!(locked_map.is_ok());
    assert!(matches!(
        registry.rename_version(TrackId(70), v1, "不可修改", 210),
        Err(TrackVersionError::VersionLocked { .. })
    ));

    let unlocked_map = registry.unlock_group_versions_by_sync_key(GroupId(7), "perc_v1", 220);
    assert!(unlocked_map.is_ok());
    assert!(registry.dissolve_group(GroupId(7)).is_ok());
    assert!(matches!(
        registry.group_state(GroupId(7)),
        Err(TrackVersionError::GroupNotFound { .. })
    ));

    assert!(matches!(
        registry.delete_version(TrackId(70), v1),
        Err(TrackVersionError::CannotDeleteActiveVersion { .. })
    ));

    assert!(
        registry
            .create_blank_version(TrackId(70), "第二版", None, false, 300)
            .is_ok()
    );
    assert!(matches!(
        registry.create_blank_version(TrackId(70), "超限第三版", None, false, 400),
        Err(TrackVersionError::VersionLimitExceeded { .. })
    ));

    let bad_fade = PlaylistClip {
        fade_in_ticks: 300,
        fade_out_ticks: 300,
        ..build_clip(99, "bad.wav", 0, 500, 0, false)
    };
    assert!(matches!(
        registry.upsert_clip(TrackId(70), v1, bad_fade, 410),
        Err(TrackVersionError::InvalidClipFade { .. })
    ));

    let bad_gain = build_clip(100, "loud.wav", 0, 500, 30_000, false);
    assert!(matches!(
        registry.upsert_clip(TrackId(70), v1, bad_gain, 420),
        Err(TrackVersionError::InvalidClipGain { .. })
    ));
}

#[test]
fn cleanup_respects_group_sync_protection_and_max_delete_cap() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(
        TrackId(80),
        "主旋律",
        "同步版1",
        Some("sync_1".to_string()),
        false,
        100,
    );
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };
    let v2_res = registry.create_blank_version(TrackId(80), "散落版2", None, false, 200);
    let v3_res = registry.create_blank_version(TrackId(80), "散落版3", None, false, 300);
    let v4_res = registry.create_blank_version(TrackId(80), "激活版4", None, true, 400);
    assert!(v2_res.is_ok() && v3_res.is_ok() && v4_res.is_ok());

    let mut members = BTreeSet::new();
    members.insert(TrackId(80));
    assert!(
        registry
            .create_group(GroupId(8), "保护组", members, true, true)
            .is_ok()
    );

    let policy = CleanupPolicy {
        min_keep_inactive_per_track: 0,
        min_age_ms: 0,
        protect_locked: true,
        protect_parent_of_active: false,
        protect_group_synced: true,
        max_delete_per_run: Some(1),
    };
    let plan_res = registry.audit_inactive_cleanup(5_000, CleanupScope::Group(GroupId(8)), &policy);
    assert!(plan_res.is_ok());
    let Ok(plan) = plan_res else {
        return;
    };
    assert_eq!(plan.reclaimable_versions, 1);
    let v1_retained = plan.retained.iter().find(|r| r.version_id == v1);
    assert!(v1_retained.is_some());
    if let Some(item) = v1_retained {
        assert!(item.reasons.contains(&RetentionReason::GroupSyncProtected));
    }
    let capped_exists = plan.retained.iter().any(|r| {
        r.reasons
            .contains(&RetentionReason::ExceededMaxDeletePerRun)
    });
    assert!(capped_exists);
}

#[test]
fn overlapping_clips_mode_interval_diff_and_merge() {
    let mut registry = TrackVersionPlaylistRegistry::new();
    let v1_res = registry.register_track(TrackId(90), "叠加音效轨", "层次A", None, true, 100);
    assert!(v1_res.is_ok());
    let Ok(v1) = v1_res else {
        return;
    };
    assert!(
        registry
            .upsert_clip(
                TrackId(90),
                v1,
                build_clip(1, "ambience.wav", 0, 1_000, 0, false),
                110
            )
            .is_ok()
    );
    assert!(
        registry
            .upsert_clip(
                TrackId(90),
                v1,
                build_clip(2, "fx_hit.wav", 400, 600, 0, false),
                120
            )
            .is_ok()
    );

    let v2_res = registry.clone_version(
        TrackId(90),
        v1,
        CloneVersionOptions {
            new_name: "层次B".to_string(),
            group_sync_key: None,
            activate_immediately: false,
            copy_notes: false,
        },
        200,
    );
    assert!(v2_res.is_ok());
    let Ok(v2) = v2_res else {
        return;
    };
    assert!(
        registry
            .remove_clip(TrackId(90), v2, ClipId(2), 210)
            .is_ok()
    );

    let diff_res = registry.diff_active_against(TrackId(90), v2);
    assert!(diff_res.is_ok());
    let Ok(report) = diff_res else {
        return;
    };
    assert_eq!(report.summary.total_covered_ticks, 1_000);
    assert_eq!(report.summary.identical_ticks, 800);
    assert_eq!(report.summary.diff_ticks, 200);
    assert_eq!(report.summary.similarity_bps, 8_000);
    assert_eq!(report.timeline_diffs.len(), 3);
    assert_eq!(report.timeline_diffs[0].kind, IntervalDiffKind::Identical);
    assert_eq!(
        report.timeline_diffs[1].kind,
        IntervalDiffKind::ContentChanged
    );
    assert_eq!(report.timeline_diffs[2].kind, IntervalDiffKind::Identical);
}
