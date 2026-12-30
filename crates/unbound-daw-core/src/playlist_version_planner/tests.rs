use super::{
    MAX_ITEMS_PER_VERSION, MAX_VERSIONS_PER_TRACK, PLAYLIST_VERSION_SCHEMA_KEY, PlaylistItemId,
    PlaylistTrackId, PlaylistVersionError, PlaylistVersionId, PlaylistVersionStore,
    VersionClipPlacement, VersionDiffKind,
};

fn sample_clip(id: u64, start: u64, len: u64) -> VersionClipPlacement {
    VersionClipPlacement {
        item_id: PlaylistItemId(id),
        source_tag: format!("clip_{id}"),
        start_samples: start,
        len_samples: len,
        gain_millidb: 0,
        muted: false,
        fade_curve_kind: 1,
    }
}

#[test]
fn schema_key_matches_contract() {
    assert_eq!(PLAYLIST_VERSION_SCHEMA_KEY, "playlist_version_planner_v1");
}

#[test]
fn register_track_initializes_active_version() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(1);
    let v1 = store.register_track(track, "主版本")?;
    let bank = match store.banks.get(&track) {
        Some(bank) => bank,
        None => return Err(PlaylistVersionError::TrackNotFound(track)),
    };
    assert_eq!(bank.active_version, v1);
    assert_eq!(bank.versions.len(), 1);
    let snap = match bank.versions.get(&v1) {
        Some(snap) => snap,
        None => return Err(PlaylistVersionError::VersionNotFound(v1)),
    };
    assert_eq!(snap.name, "主版本");
    assert_eq!(snap.parent_version, None);
    assert!(!snap.pinned);
    Ok(())
}

#[test]
fn clone_version_has_zero_diff() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(10);
    let v1 = store.register_track(track, "原始编排")?;
    store.put_item(track, v1, sample_clip(1, 0, 1000))?;
    store.put_item(track, v1, sample_clip(2, 2000, 1500))?;

    let v2 = store.clone_version(track, v1, "备份编排")?;
    let report = store.diff_versions(track, v1, v2)?;
    assert_eq!(report.changed_count, 0);
    assert!(report.entries.is_empty());
    Ok(())
}

#[test]
fn clone_version_enforces_max_limit() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(2);
    let v1 = store.register_track(track, "基准")?;
    for idx in 1..MAX_VERSIONS_PER_TRACK {
        store.clone_version(track, v1, &format!("克隆_{idx}"))?;
    }
    let err = store.clone_version(track, v1, "超限克隆");
    assert_eq!(
        err,
        Err(PlaylistVersionError::VersionLimitExceeded(
            MAX_VERSIONS_PER_TRACK + 1
        ))
    );
    Ok(())
}

#[test]
fn put_item_enforces_max_limit() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(3);
    let v1 = store.register_track(track, "满载版本")?;
    for idx in 0..MAX_ITEMS_PER_VERSION {
        store.put_item(track, v1, sample_clip(idx as u64, idx as u64 * 10, 5))?;
    }
    let err = store.put_item(
        track,
        v1,
        sample_clip(MAX_ITEMS_PER_VERSION as u64, 999_999, 5),
    );
    assert_eq!(
        err,
        Err(PlaylistVersionError::ItemLimitExceeded(
            MAX_ITEMS_PER_VERSION + 1
        ))
    );
    store.put_item(track, v1, sample_clip(0, 100, 20))?;
    Ok(())
}

#[test]
fn cannot_delete_active_version() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(4);
    let v1 = store.register_track(track, "活动")?;
    let err = store.remove_version(track, v1);
    assert_eq!(
        err,
        Err(PlaylistVersionError::CannotDeleteActiveVersion(v1))
    );
    Ok(())
}

#[test]
fn cannot_delete_pinned_version() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(5);
    let v1 = store.register_track(track, "基准")?;
    let v2 = store.clone_version(track, v1, "固定版本")?;
    store.set_pinned(track, v2, true)?;
    let err = store.remove_version(track, v2);
    assert_eq!(
        err,
        Err(PlaylistVersionError::CannotDeletePinnedVersion(v2))
    );
    store.set_pinned(track, v2, false)?;
    store.remove_version(track, v2)?;
    Ok(())
}

#[test]
fn switch_active_allows_removing_previous_version() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(6);
    let v1 = store.register_track(track, "旧活动")?;
    let v2 = store.clone_version(track, v1, "新活动")?;
    store.switch_active(track, v2)?;
    store.remove_version(track, v1)?;
    let bank = match store.banks.get(&track) {
        Some(bank) => bank,
        None => return Err(PlaylistVersionError::TrackNotFound(track)),
    };
    assert_eq!(bank.active_version, v2);
    assert!(!bank.versions.contains_key(&v1));
    Ok(())
}

#[test]
fn diff_counts_added_removed_and_modified() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(7);
    let v1 = store.register_track(track, "基准")?;
    store.put_item(track, v1, sample_clip(1, 0, 500))?;
    store.put_item(track, v1, sample_clip(2, 600, 400))?;
    store.put_item(track, v1, sample_clip(3, 1200, 300))?;

    let v2 = store.clone_version(track, v1, "目标")?;
    {
        let bank = match store.banks.get_mut(&track) {
            Some(bank) => bank,
            None => return Err(PlaylistVersionError::TrackNotFound(track)),
        };
        let snap = match bank.versions.get_mut(&v2) {
            Some(snap) => snap,
            None => return Err(PlaylistVersionError::VersionNotFound(v2)),
        };
        snap.items.remove(&PlaylistItemId(2));
    }
    let mut modified = sample_clip(3, 1250, 350);
    modified.gain_millidb = -300;
    store.put_item(track, v2, modified)?;
    store.put_item(track, v2, sample_clip(4, 2000, 600))?;

    let report = store.diff_versions(track, v1, v2)?;
    assert_eq!(report.changed_count, 3);
    assert_eq!(report.entries[0].item_id, PlaylistItemId(2));
    assert_eq!(report.entries[0].kind, VersionDiffKind::Removed);
    assert_eq!(report.entries[1].item_id, PlaylistItemId(3));
    assert_eq!(report.entries[1].kind, VersionDiffKind::Modified);
    assert_eq!(report.entries[2].item_id, PlaylistItemId(4));
    assert_eq!(report.entries[2].kind, VersionDiffKind::Added);
    Ok(())
}

#[test]
fn promote_window_preserves_outside_items_identically() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(8);
    let from = store.register_track(track, "来源")?;
    store.put_item(track, from, sample_clip(10, 0, 400))?;
    store.put_item(track, from, sample_clip(11, 1000, 500))?;
    store.put_item(track, from, sample_clip(12, 3000, 400))?;

    let to = store.clone_version(track, from, "目标")?;
    {
        let bank = match store.banks.get_mut(&track) {
            Some(bank) => bank,
            None => return Err(PlaylistVersionError::TrackNotFound(track)),
        };
        let snap = match bank.versions.get_mut(&to) {
            Some(snap) => snap,
            None => return Err(PlaylistVersionError::VersionNotFound(to)),
        };
        snap.items.clear();
    }
    let outside_left = sample_clip(20, 0, 500);
    let inside_target = sample_clip(21, 1100, 300);
    let outside_right = sample_clip(22, 3200, 600);
    store.put_item(track, to, outside_left.clone())?;
    store.put_item(track, to, inside_target)?;
    store.put_item(track, to, outside_right.clone())?;

    let plan = store.plan_promote_window(track, from, to, 1000, 1000)?;
    assert!(plan.replaced_items.contains(&PlaylistItemId(21)));
    assert!(!plan.replaced_items.contains(&PlaylistItemId(20)));
    assert!(!plan.replaced_items.contains(&PlaylistItemId(22)));
    assert_eq!(plan.inserted_items.len(), 1);
    assert_eq!(plan.inserted_items[0].item_id, PlaylistItemId(11));

    store.apply_promote_plan(&plan)?;
    let bank = match store.banks.get(&track) {
        Some(bank) => bank,
        None => return Err(PlaylistVersionError::TrackNotFound(track)),
    };
    let snap = match bank.versions.get(&to) {
        Some(snap) => snap,
        None => return Err(PlaylistVersionError::VersionNotFound(to)),
    };
    assert_eq!(snap.items.get(&PlaylistItemId(20)), Some(&outside_left));
    assert_eq!(snap.items.get(&PlaylistItemId(22)), Some(&outside_right));
    assert_eq!(snap.items.get(&PlaylistItemId(21)), None);
    assert_eq!(
        snap.items.get(&PlaylistItemId(11)),
        Some(&sample_clip(11, 1000, 500))
    );
    Ok(())
}

#[test]
fn promote_window_rejects_invalid_and_same_version() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(9);
    let v1 = store.register_track(track, "版本一")?;
    let v2 = store.clone_version(track, v1, "版本二")?;

    assert_eq!(
        store.plan_promote_window(track, v1, v2, 100, 0),
        Err(PlaylistVersionError::InvalidPromoteWindow { start: 100, len: 0 })
    );
    assert_eq!(
        store.plan_promote_window(track, v1, v2, u64::MAX - 5, 10),
        Err(PlaylistVersionError::InvalidPromoteWindow {
            start: u64::MAX - 5,
            len: 10
        })
    );
    assert_eq!(
        store.plan_promote_window(track, v1, v1, 0, 500),
        Err(PlaylistVersionError::SameVersion(v1))
    );
    Ok(())
}

#[test]
fn missing_track_and_version_return_errors() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let missing_track = PlaylistTrackId(99);
    let missing_ver = PlaylistVersionId(999);
    assert_eq!(
        store.switch_active(missing_track, missing_ver),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );
    assert_eq!(
        store.diff_versions(missing_track, missing_ver, missing_ver),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );

    let track = PlaylistTrackId(11);
    let v1 = store.register_track(track, "存在")?;
    assert_eq!(
        store.switch_active(track, missing_ver),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.clone_version(track, missing_ver, "失败"),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.diff_versions(track, v1, missing_ver),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    Ok(())
}

#[test]
fn json_roundtrip_preserves_full_store() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(12);
    let v1 = store.register_track(track, "第一版")?;
    store.put_item(track, v1, sample_clip(1, 0, 1024))?;
    store.put_item(track, v1, sample_clip(2, 2048, 512))?;
    let v2 = store.clone_version(track, v1, "第二版")?;
    store.set_pinned(track, v2, true)?;
    store.switch_active(track, v2)?;

    let encoded = store.to_json_value()?;
    let decoded = PlaylistVersionStore::from_json_value(&encoded)?;
    assert_eq!(decoded, store);
    Ok(())
}

#[test]
fn diff_entries_are_deterministically_ordered() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(13);
    let v1 = store.register_track(track, "基准")?;
    let v2 = store.clone_version(track, v1, "变更")?;
    store.put_item(track, v2, sample_clip(50, 0, 100))?;
    store.put_item(track, v2, sample_clip(10, 200, 100))?;
    store.put_item(track, v2, sample_clip(30, 400, 100))?;

    let report = store.diff_versions(track, v1, v2)?;
    let ids: Vec<PlaylistItemId> = report.entries.iter().map(|entry| entry.item_id).collect();
    assert_eq!(
        ids,
        vec![PlaylistItemId(10), PlaylistItemId(30), PlaylistItemId(50)]
    );
    Ok(())
}

#[test]
fn boundary_touching_items_are_not_treated_as_window_overlap() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(14);
    let from = store.register_track(track, "源")?;
    let to = store.clone_version(track, from, "目标")?;
    store.put_item(track, to, sample_clip(1, 0, 1000))?;
    store.put_item(track, to, sample_clip(2, 2000, 1000))?;
    store.put_item(track, from, sample_clip(3, 1000, 1000))?;

    let plan = store.plan_promote_window(track, from, to, 1000, 1000)?;
    assert!(plan.replaced_items.is_empty());
    assert_eq!(plan.inserted_items.len(), 1);
    assert_eq!(plan.inserted_items[0].item_id, PlaylistItemId(3));
    Ok(())
}

#[test]
fn json_decode_invalid_value_returns_codec_error() {
    let bad = serde_json::json!({ "invalid": true });
    let err = PlaylistVersionStore::from_json_value(&bad);
    assert!(matches!(err, Err(PlaylistVersionError::Codec(_))));
}
