use super::*;

#[test]
fn playlist_initializes_with_default_active_version() {
    let playlist = TrackVersionPlaylist::new(
        TrackId(7),
        "  Main Take  ",
        TrackVersionSwitchPolicy::default(),
    );
    assert!(playlist.is_ok());
    let Ok(playlist) = playlist else {
        return;
    };
    assert_eq!(playlist.track_id(), TrackId(7));
    assert_eq!(playlist.version_count(), 1);
    assert_eq!(playlist.active_version_id(), TrackVersionId(1));
    let active = playlist.active_version();
    assert!(active.is_ok());
    if let Ok(entry) = active {
        assert_eq!(entry.name, "Main Take");
        assert_eq!(entry.clip_count(), 0);
        assert!(!entry.locked);
    }
    assert_eq!(playlist.verify_snapshot_isolation(), Ok(()));
}

#[test]
fn deduplicate_name_appends_monotonic_suffix_case_insensitive() {
    let mut playlist =
        TrackVersionPlaylist::new(TrackId(1), "Vocal", TrackVersionSwitchPolicy::default())
            .err()
            .map_or_else(
                || {
                    TrackVersionPlaylist::new(
                        TrackId(1),
                        "Vocal",
                        TrackVersionSwitchPolicy::default(),
                    )
                },
                Err,
            );
    assert!(playlist.is_ok());
    let Ok(ref mut p) = playlist else {
        return;
    };
    let v2 = p.create_empty_version("vocal");
    let v3 = p.create_empty_version("VOCAL");
    let v4 = p.create_empty_version("  Vocal  ");
    assert!(v2.is_ok());
    assert!(v3.is_ok());
    assert!(v4.is_ok());
    if let (Ok(id2), Ok(id3), Ok(id4)) = (v2, v3, v4) {
        assert_eq!(p.version(id2).map(|v| v.name.as_str()), Some("vocal (2)"));
        assert_eq!(p.version(id3).map(|v| v.name.as_str()), Some("VOCAL (3)"));
        assert_eq!(p.version(id4).map(|v| v.name.as_str()), Some("Vocal (4)"));
    }
    assert_eq!(p.find_version_by_name("VOCAL (3)"), Some(TrackVersionId(3)));
    assert_eq!(p.verify_snapshot_isolation(), Ok(()));
}

#[test]
fn duplicate_version_isolates_clip_snapshots_completely() {
    let Ok(mut p) =
        TrackVersionPlaylist::new(TrackId(2), "Guitar", TrackVersionSwitchPolicy::default())
    else {
        assert!(false);
        return;
    };
    let v1 = p.active_version_id();
    let Ok(c1) = p.insert_clip(v1, 0, 960, 0, 0, false, 60, 60, "Intro") else {
        assert!(false);
        return;
    };
    let Ok(v2) = p.duplicate_version(v1, None) else {
        assert!(false);
        return;
    };
    assert_eq!(p.version(v2).map(|v| v.name.as_str()), Some("Guitar (2)"));
    assert_eq!(p.compare_versions(v1, v2).map(|d| d.same_layout), Ok(true));
    let v2_clip_id = p.version(v2).and_then(|v| v.clips.keys().next().copied());
    assert!(v2_clip_id.is_some());
    let Some(c2) = v2_clip_id else {
        return;
    };
    assert_ne!(c1, c2);

    assert_eq!(p.update_clip_gain(v2, c2, -600), Ok(()));
    assert_eq!(p.move_clip(v2, c2, 480), Ok(()));
    assert_eq!(p.set_clip_muted(v2, c2, true), Ok(()));

    let v1_clip = p.version(v1).and_then(|v| v.clips.get(&c1));
    assert_eq!(v1_clip.map(|c| c.gain_millidb), Some(0));
    assert_eq!(v1_clip.map(|c| c.start_tick), Some(0));
    assert_eq!(v1_clip.map(|c| c.muted), Some(false));

    assert_eq!(p.compare_versions(v1, v2).map(|d| d.same_layout), Ok(false));
    assert!(p.remove_clip(v2, c2).is_ok());
    assert_eq!(p.version(v1).map(|v| v.clip_count()), Some(1));
    assert_eq!(p.version(v2).map(|v| v.clip_count()), Some(0));
    assert_eq!(p.verify_snapshot_isolation(), Ok(()));
}

#[test]
fn switch_version_records_history_and_enforces_playback_policy() {
    let mut policy = TrackVersionSwitchPolicy::default();
    policy.allow_switch_when_playing = false;
    let Ok(mut p) = TrackVersionPlaylist::new(TrackId(3), "Drums", policy) else {
        assert!(false);
        return;
    };
    let v1 = p.active_version_id();
    let Ok(v2) = p.create_empty_version("Alt Drums") else {
        assert!(false);
        return;
    };
    assert!(
        p.insert_clip(v1, 0, 1920, 0, 0, false, 0, 0, "Beat A")
            .is_ok()
    );
    assert!(
        p.insert_clip(v2, 0, 960, 0, -100, false, 0, 0, "Beat B1")
            .is_ok()
    );
    assert!(
        p.insert_clip(v2, 960, 960, 0, -100, false, 0, 0, "Beat B2")
            .is_ok()
    );

    let blocked = p.switch_version(TrackVersionSwitchRequest {
        target_version_id: v2,
        is_playing: true,
        playhead_tick: 1200,
    });
    assert_eq!(
        blocked,
        Err(TrackVersionError::SwitchBlockedDuringPlayback { target_id: v2 })
    );
    assert_eq!(p.active_version_id(), v1);

    let ok_switch = p.switch_version(TrackVersionSwitchRequest {
        target_version_id: v2,
        is_playing: false,
        playhead_tick: 1200,
    });
    assert_eq!(
        ok_switch,
        Ok(TrackVersionSwitchRecord {
            from_version_id: v1,
            to_version_id: v2,
            playhead_tick: 1200,
            switched_during_playback: false,
            preserved_clip_count: 1,
            activated_clip_count: 2,
            seq: 1,
        })
    );
    assert_eq!(p.active_version_id(), v2);
    assert_eq!(p.switch_history().len(), 1);

    let self_switch = p.switch_version(TrackVersionSwitchRequest {
        target_version_id: v2,
        is_playing: false,
        playhead_tick: 0,
    });
    assert_eq!(
        self_switch,
        Err(TrackVersionError::SelfSwitchNoOp { id: v2 })
    );
}

#[test]
fn rename_and_lock_protect_version_integrity() {
    let Ok(mut p) =
        TrackVersionPlaylist::new(TrackId(4), "Bass", TrackVersionSwitchPolicy::default())
    else {
        assert!(false);
        return;
    };
    let v1 = p.active_version_id();
    let Ok(v2) = p.create_empty_version("Bass DI") else {
        assert!(false);
        return;
    };
    assert_eq!(
        p.rename_version(v2, "bass"),
        Err(TrackVersionError::DuplicateVersionName {
            name: String::from("bass")
        })
    );
    assert_eq!(
        p.rename_version(v2, "Bass Amp"),
        Ok(String::from("Bass Amp"))
    );
    assert_eq!(p.find_version_by_name("Bass DI"), None);
    assert_eq!(p.find_version_by_name("bass amp"), Some(v2));

    assert_eq!(p.set_version_locked(v2, true), Ok(()));
    assert_eq!(
        p.rename_version(v2, "Bass Locked"),
        Err(TrackVersionError::VersionLocked { id: v2 })
    );
    assert_eq!(
        p.insert_clip(v2, 0, 480, 0, 0, false, 0, 0, "Note"),
        Err(TrackVersionError::VersionLocked { id: v2 })
    );
    assert_eq!(
        p.delete_version(v2),
        Err(TrackVersionError::VersionLocked { id: v2 })
    );
    assert_eq!(
        p.delete_version(v1),
        Err(TrackVersionError::CannotDeleteActiveVersion { id: v1 })
    );

    assert_eq!(p.set_version_locked(v2, false), Ok(()));
    assert!(p.delete_version(v2).is_ok());
    assert_eq!(
        p.delete_version(v1),
        Err(TrackVersionError::CannotDeleteLastVersion { id: v1 })
    );
    assert_eq!(p.verify_snapshot_isolation(), Ok(()));
}

#[test]
fn invalid_clip_bounds_and_fade_ranges_are_rejected() {
    let Ok(mut p) =
        TrackVersionPlaylist::new(TrackId(5), "Synth", TrackVersionSwitchPolicy::default())
    else {
        assert!(false);
        return;
    };
    let v1 = p.active_version_id();
    assert_eq!(
        p.insert_clip(v1, 0, 0, 0, 0, false, 0, 0, "Zero"),
        Err(TrackVersionError::InvalidClipDuration {
            clip_id: ClipSnapshotId(1)
        })
    );
    assert_eq!(
        p.insert_clip(v1, 0, 100, 0, 0, false, 60, 50, "BadFade"),
        Err(TrackVersionError::InvalidFadeRange {
            clip_id: ClipSnapshotId(1),
            duration_tick: 100,
            fade_sum_tick: 110
        })
    );
    assert_eq!(
        p.insert_clip(v1, u64::MAX - 10, 50, 0, 0, false, 0, 0, "Overflow"),
        Err(TrackVersionError::ClipTickOverflow {
            clip_id: ClipSnapshotId(1)
        })
    );
    assert_eq!(p.version(v1).map(|v| v.clip_count()), Some(0));
}

#[test]
fn truncated_deduplicate_name_respects_max_chars() {
    let mut policy = TrackVersionSwitchPolicy::default();
    policy.max_name_chars = 10;
    let Ok(mut p) = TrackVersionPlaylist::new(TrackId(6), "1234567890", policy) else {
        assert!(false);
        return;
    };
    let Ok(v2) = p.create_empty_version("1234567890") else {
        assert!(false);
        return;
    };
    let name2 = p.version(v2).map(|v| v.name.as_str());
    assert_eq!(name2, Some("123456 (2)"));
    assert_eq!(name2.map(|s| s.chars().count()), Some(10));
    assert_eq!(p.verify_snapshot_isolation(), Ok(()));
}

#[test]
fn error_display_messages_are_chinese_and_non_empty() {
    let err = TrackVersionError::CrossVersionClipLeak {
        clip_id: ClipSnapshotId(9),
        first_version: TrackVersionId(1),
        second_version: TrackVersionId(2),
    };
    let msg = format!("{err}");
    assert!(msg.contains("跨版本片段快照共享泄漏"));
    assert!(!msg.is_empty());
}
