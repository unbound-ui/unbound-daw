#[allow(unused_imports)]
#[path = "../src/playlist_version_planner/mod.rs"]
mod playlist_version_planner;

use playlist_version_planner::{
    MAX_ITEMS_PER_VERSION, MAX_VERSIONS_PER_TRACK, PLAYLIST_VERSION_SCHEMA_KEY, PlaylistItemId,
    PlaylistTrackId, PlaylistVersionError, PlaylistVersionId, PlaylistVersionStore, PromotePlan,
    VersionClipPlacement, VersionDiffKind, VersionDiffReport,
};
use std::collections::BTreeSet;

fn make_clip(id: u64, start: u64, len: u64) -> VersionClipPlacement {
    VersionClipPlacement {
        item_id: PlaylistItemId(id),
        source_tag: format!("take_{id}"),
        start_samples: start,
        len_samples: len,
        gain_millidb: 0,
        muted: false,
        fade_curve_kind: 1,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn default_and_new_initialize_empty_deterministic_store() {
    let from_new = PlaylistVersionStore::new();
    let from_default = PlaylistVersionStore::default();
    assert_eq!(from_new, from_default);
    assert!(from_new.banks.is_empty());
    assert_eq!(from_new.next_version_seq, 1);
    assert_eq!(PLAYLIST_VERSION_SCHEMA_KEY, "playlist_version_planner_v1");
}

#[test]
fn register_multiple_tracks_allocates_monotonic_unique_ids() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let t1 = PlaylistTrackId(101);
    let t2 = PlaylistTrackId(202);
    let t3 = PlaylistTrackId(303);

    let v1 = store.register_track(t1, "人声主轨")?;
    let v2 = store.register_track(t2, "鼓组主轨")?;
    let v3 = store.register_track(t3, "贝斯主轨")?;

    assert!(v1 < v2);
    assert!(v2 < v3);
    assert_eq!(store.banks.len(), 3);
    assert_eq!(store.next_version_seq, v3.0.saturating_add(1));

    let bank2 = store
        .banks
        .get(&t2)
        .ok_or(PlaylistVersionError::TrackNotFound(t2))?;
    assert_eq!(bank2.active_version, v2);
    assert_eq!(bank2.versions.len(), 1);
    let snap2 = bank2
        .versions
        .get(&v2)
        .ok_or(PlaylistVersionError::VersionNotFound(v2))?;
    assert_eq!(snap2.name, "鼓组主轨");
    assert_eq!(snap2.parent_version, None);
    assert!(!snap2.pinned);
    Ok(())
}

#[test]
fn clone_version_tracks_parent_chain_and_isolates_mutations() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(1);
    let v1 = store.register_track(track, "初稿")?;
    store.put_item(track, v1, make_clip(1, 0, 1000))?;

    let v2 = store.clone_version(track, v1, "二稿")?;
    store.put_item(track, v2, make_clip(2, 1000, 1000))?;
    let v3 = store.clone_version(track, v2, "三稿")?;
    store.put_item(track, v3, make_clip(3, 2000, 1000))?;

    let bank = store
        .banks
        .get(&track)
        .ok_or(PlaylistVersionError::TrackNotFound(track))?;
    let s1 = bank
        .versions
        .get(&v1)
        .ok_or(PlaylistVersionError::VersionNotFound(v1))?;
    let s2 = bank
        .versions
        .get(&v2)
        .ok_or(PlaylistVersionError::VersionNotFound(v2))?;
    let s3 = bank
        .versions
        .get(&v3)
        .ok_or(PlaylistVersionError::VersionNotFound(v3))?;

    assert_eq!(s1.items.len(), 1);
    assert_eq!(s2.items.len(), 2);
    assert_eq!(s3.items.len(), 3);
    assert_eq!(s2.parent_version, Some(v1));
    assert_eq!(s3.parent_version, Some(v2));
    Ok(())
}

#[test]
fn version_limit_enforced_and_reopened_after_removal() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(2);
    let v1 = store.register_track(track, "基准")?;
    let mut last_clone = v1;
    for idx in 1..MAX_VERSIONS_PER_TRACK {
        last_clone = store.clone_version(track, v1, &format!("分支_{idx}"))?;
    }

    let seq_before = store.next_version_seq;
    let err = store.clone_version(track, v1, "超限");
    assert_eq!(
        err,
        Err(PlaylistVersionError::VersionLimitExceeded(
            MAX_VERSIONS_PER_TRACK + 1
        ))
    );
    assert_eq!(store.next_version_seq, seq_before);

    store.remove_version(track, last_clone)?;
    let reopened = store.clone_version(track, v1, "补位分支")?;
    assert!(reopened.0 >= seq_before);
    Ok(())
}

#[test]
fn item_limit_allows_overwrite_but_rejects_new_item() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(3);
    let v1 = store.register_track(track, "满载")?;
    for idx in 0..MAX_ITEMS_PER_VERSION {
        let id = idx as u64;
        store.put_item(track, v1, make_clip(id, id.saturating_mul(64), 32))?;
    }

    assert_eq!(
        store.put_item(
            track,
            v1,
            make_clip(MAX_ITEMS_PER_VERSION as u64, 500_000, 64)
        ),
        Err(PlaylistVersionError::ItemLimitExceeded(
            MAX_ITEMS_PER_VERSION + 1
        ))
    );

    let mut updated = make_clip(0, 128, 96);
    updated.gain_millidb = -250;
    store.put_item(track, v1, updated.clone())?;

    let bank = store
        .banks
        .get(&track)
        .ok_or(PlaylistVersionError::TrackNotFound(track))?;
    let snap = bank
        .versions
        .get(&v1)
        .ok_or(PlaylistVersionError::VersionNotFound(v1))?;
    assert_eq!(snap.items.len(), MAX_ITEMS_PER_VERSION);
    assert_eq!(snap.items.get(&PlaylistItemId(0)), Some(&updated));
    Ok(())
}

#[test]
fn active_guard_takes_precedence_over_pinned_guard() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(4);
    let v1 = store.register_track(track, "主版本")?;
    let v2 = store.clone_version(track, v1, "候选")?;

    store.set_pinned(track, v1, true)?;
    assert_eq!(
        store.remove_version(track, v1),
        Err(PlaylistVersionError::CannotDeleteActiveVersion(v1))
    );

    store.switch_active(track, v2)?;
    assert_eq!(
        store.remove_version(track, v1),
        Err(PlaylistVersionError::CannotDeletePinnedVersion(v1))
    );

    store.set_pinned(track, v1, false)?;
    store.remove_version(track, v1)?;
    Ok(())
}

#[test]
fn diff_detects_metadata_only_changes_with_identical_spans() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(5);
    let v1 = store.register_track(track, "原版")?;
    store.put_item(track, v1, make_clip(1, 0, 500))?;
    store.put_item(track, v1, make_clip(2, 600, 500))?;
    store.put_item(track, v1, make_clip(3, 1200, 500))?;
    store.put_item(track, v1, make_clip(4, 1800, 500))?;

    let v2 = store.clone_version(track, v1, "微调版")?;

    let mut c1 = make_clip(1, 0, 500);
    c1.gain_millidb = 150;
    let mut c2 = make_clip(2, 600, 500);
    c2.muted = true;
    let mut c3 = make_clip(3, 1200, 500);
    c3.fade_curve_kind = 3;
    let mut c4 = make_clip(4, 1800, 500);
    c4.source_tag = "take_4_alt".to_owned();

    store.put_item(track, v2, c1)?;
    store.put_item(track, v2, c2)?;
    store.put_item(track, v2, c3)?;
    store.put_item(track, v2, c4)?;

    let report = store.diff_versions(track, v1, v2)?;
    assert_eq!(report.changed_count, 4);
    for entry in &report.entries {
        assert_eq!(entry.kind, VersionDiffKind::Modified);
        assert_eq!(entry.base_span, entry.target_span);
    }
    Ok(())
}

#[test]
fn diff_symmetry_and_self_diff_determinism() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(6);
    let v1 = store.register_track(track, "基准")?;
    store.put_item(track, v1, make_clip(30, 0, 100))?;
    store.put_item(track, v1, make_clip(10, 200, 100))?;

    let v2 = store.clone_version(track, v1, "目标")?;
    {
        let bank = store
            .banks
            .get_mut(&track)
            .ok_or(PlaylistVersionError::TrackNotFound(track))?;
        let snap = bank
            .versions
            .get_mut(&v2)
            .ok_or(PlaylistVersionError::VersionNotFound(v2))?;
        snap.items.remove(&PlaylistItemId(30));
    }
    store.put_item(track, v2, make_clip(20, 400, 150))?;
    store.put_item(track, v2, make_clip(5, 600, 50))?;

    let self_report = store.diff_versions(track, v1, v1)?;
    assert_eq!(self_report.changed_count, 0);
    assert!(self_report.entries.is_empty());

    let fwd = store.diff_versions(track, v1, v2)?;
    let rev = store.diff_versions(track, v2, v1)?;
    assert_eq!(fwd.changed_count, 3);
    assert_eq!(rev.changed_count, 3);

    let fwd_ids: Vec<PlaylistItemId> = fwd.entries.iter().map(|e| e.item_id).collect();
    let rev_ids: Vec<PlaylistItemId> = rev.entries.iter().map(|e| e.item_id).collect();
    assert_eq!(
        fwd_ids,
        vec![PlaylistItemId(5), PlaylistItemId(20), PlaylistItemId(30)]
    );
    assert_eq!(rev_ids, fwd_ids);

    let e0_fwd = fwd
        .entries
        .first()
        .ok_or(PlaylistVersionError::Codec("missing entry".to_owned()))?;
    let e0_rev = rev
        .entries
        .first()
        .ok_or(PlaylistVersionError::Codec("missing entry".to_owned()))?;
    assert_eq!(e0_fwd.kind, VersionDiffKind::Added);
    assert_eq!(e0_rev.kind, VersionDiffKind::Removed);
    assert_eq!(e0_fwd.target_span, e0_rev.base_span);
    Ok(())
}

#[test]
fn promote_window_handles_zero_length_and_partial_overlap_edges() -> Result<(), PlaylistVersionError>
{
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(7);
    let from = store.register_track(track, "来源")?;
    let to = store.clone_version(track, from, "目标")?;

    store.put_item(track, from, make_clip(1, 999, 0))?;
    store.put_item(track, from, make_clip(2, 1000, 0))?;
    store.put_item(track, from, make_clip(3, 2000, 0))?;
    store.put_item(track, from, make_clip(4, 900, 101))?;
    store.put_item(track, from, make_clip(5, 1999, 500))?;
    store.put_item(track, from, make_clip(6, 500, 500))?;
    store.put_item(track, from, make_clip(7, 2000, 500))?;

    store.put_item(track, to, make_clip(10, 1500, 0))?;
    store.put_item(track, to, make_clip(11, 2000, 0))?;

    let plan = store.plan_promote_window(track, from, to, 1000, 1000)?;
    assert!(plan.replaced_items.contains(&PlaylistItemId(10)));
    assert!(!plan.replaced_items.contains(&PlaylistItemId(11)));

    let inserted_ids: BTreeSet<PlaylistItemId> =
        plan.inserted_items.iter().map(|c| c.item_id).collect();
    let wanted: BTreeSet<PlaylistItemId> = [2, 4, 5].into_iter().map(PlaylistItemId).collect();
    assert_eq!(inserted_ids, wanted);

    store.apply_promote_plan(&plan)?;
    let bank = store
        .banks
        .get(&track)
        .ok_or(PlaylistVersionError::TrackNotFound(track))?;
    let snap = bank
        .versions
        .get(&to)
        .ok_or(PlaylistVersionError::VersionNotFound(to))?;
    assert!(!snap.items.contains_key(&PlaylistItemId(10)));
    assert!(snap.items.contains_key(&PlaylistItemId(11)));
    assert!(snap.items.contains_key(&PlaylistItemId(2)));
    assert!(snap.items.contains_key(&PlaylistItemId(4)));
    assert!(snap.items.contains_key(&PlaylistItemId(5)));
    Ok(())
}

#[test]
fn apply_promote_plan_rejects_item_limit_overflow_atomically() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(8);
    let from = store.register_track(track, "来源")?;
    let to = store.clone_version(track, from, "目标")?;

    for idx in 0..MAX_ITEMS_PER_VERSION {
        let id = idx as u64;
        store.put_item(track, to, make_clip(id, id.saturating_mul(10), 5))?;
    }
    store.put_item(
        track,
        from,
        make_clip(MAX_ITEMS_PER_VERSION as u64, 900_000, 100),
    )?;

    let plan = store.plan_promote_window(track, from, to, 900_000, 100)?;
    assert!(plan.replaced_items.is_empty());
    assert_eq!(plan.inserted_items.len(), 1);

    let err = store.apply_promote_plan(&plan);
    assert_eq!(
        err,
        Err(PlaylistVersionError::ItemLimitExceeded(
            MAX_ITEMS_PER_VERSION + 1
        ))
    );

    let bank = store
        .banks
        .get(&track)
        .ok_or(PlaylistVersionError::TrackNotFound(track))?;
    let snap = bank
        .versions
        .get(&to)
        .ok_or(PlaylistVersionError::VersionNotFound(to))?;
    assert_eq!(snap.items.len(), MAX_ITEMS_PER_VERSION);
    Ok(())
}

#[test]
fn apply_promote_plan_validates_window_and_ids() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track = PlaylistTrackId(9);
    let v1 = store.register_track(track, "源")?;
    let v2 = store.clone_version(track, v1, "目标")?;
    let missing_track = PlaylistTrackId(999);
    let missing_ver = PlaylistVersionId(999);

    let zero_len = PromotePlan {
        track_id: track,
        from_version: v1,
        to_version: v2,
        window_start: 10,
        window_len: 0,
        replaced_items: BTreeSet::new(),
        inserted_items: Vec::new(),
    };
    assert_eq!(
        store.apply_promote_plan(&zero_len),
        Err(PlaylistVersionError::InvalidPromoteWindow { start: 10, len: 0 })
    );

    let overflow = PromotePlan {
        window_start: u64::MAX,
        window_len: 1,
        ..zero_len.clone()
    };
    assert_eq!(
        store.apply_promote_plan(&overflow),
        Err(PlaylistVersionError::InvalidPromoteWindow {
            start: u64::MAX,
            len: 1
        })
    );

    let same_ver = PromotePlan {
        to_version: v1,
        window_len: 100,
        ..zero_len.clone()
    };
    assert_eq!(
        store.apply_promote_plan(&same_ver),
        Err(PlaylistVersionError::SameVersion(v1))
    );

    let bad_track = PromotePlan {
        track_id: missing_track,
        window_len: 100,
        ..zero_len.clone()
    };
    assert_eq!(
        store.apply_promote_plan(&bad_track),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );

    let bad_from = PromotePlan {
        from_version: missing_ver,
        window_len: 100,
        ..zero_len.clone()
    };
    assert_eq!(
        store.apply_promote_plan(&bad_from),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );

    let bad_to = PromotePlan {
        to_version: missing_ver,
        window_len: 100,
        ..zero_len
    };
    assert_eq!(
        store.apply_promote_plan(&bad_to),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    Ok(())
}

#[test]
fn missing_track_and_version_errors_cover_all_mutators() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let missing_track = PlaylistTrackId(404);
    let missing_ver = PlaylistVersionId(505);

    assert_eq!(
        store.set_pinned(missing_track, missing_ver, true),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );
    assert_eq!(
        store.remove_version(missing_track, missing_ver),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );
    assert_eq!(
        store.put_item(missing_track, missing_ver, make_clip(1, 0, 10)),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );
    assert_eq!(
        store.plan_promote_window(missing_track, missing_ver, PlaylistVersionId(6), 0, 10),
        Err(PlaylistVersionError::TrackNotFound(missing_track))
    );

    let track = PlaylistTrackId(10);
    let v1 = store.register_track(track, "存在")?;
    assert_eq!(
        store.set_pinned(track, missing_ver, true),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.remove_version(track, missing_ver),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.put_item(track, missing_ver, make_clip(1, 0, 10)),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.plan_promote_window(track, v1, missing_ver, 0, 10),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    assert_eq!(
        store.plan_promote_window(track, missing_ver, v1, 0, 10),
        Err(PlaylistVersionError::VersionNotFound(missing_ver))
    );
    Ok(())
}

#[test]
fn all_error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        PlaylistVersionError::TrackNotFound(PlaylistTrackId(1)),
        PlaylistVersionError::VersionNotFound(PlaylistVersionId(2)),
        PlaylistVersionError::CannotDeleteActiveVersion(PlaylistVersionId(3)),
        PlaylistVersionError::CannotDeletePinnedVersion(PlaylistVersionId(4)),
        PlaylistVersionError::VersionLimitExceeded(33),
        PlaylistVersionError::ItemLimitExceeded(2049),
        PlaylistVersionError::InvalidPromoteWindow { start: 10, len: 0 },
        PlaylistVersionError::SameVersion(PlaylistVersionId(5)),
        PlaylistVersionError::Codec("损坏".to_owned()),
    ];

    let wanted_keywords = [
        "未找到轨道播放列表库",
        "未找到播放列表版本",
        "当前活动版本不可删除",
        "固定版本不可删除",
        "单轨版本数量超出上限",
        "版本内片段数量超出上限",
        "提升区间无效",
        "源版本与目标版本相同",
        "版本数据编解码失败",
    ];

    for (err, keyword) in errors.iter().zip(wanted_keywords.iter()) {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(contains_cjk(&msg));
        assert!(msg.contains(keyword));
    }
}

#[test]
fn cross_track_operations_remain_isolated() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track_a = PlaylistTrackId(11);
    let track_b = PlaylistTrackId(12);
    let a1 = store.register_track(track_a, "轨甲")?;
    let a2 = store.clone_version(track_a, a1, "轨甲新")?;
    let b1 = store.register_track(track_b, "轨乙")?;

    let b_clip = make_clip(7, 1000, 500);
    store.put_item(track_b, b1, b_clip.clone())?;
    store.put_item(track_a, a1, make_clip(7, 1000, 250))?;

    let plan = store.plan_promote_window(track_a, a1, a2, 1000, 500)?;
    store.apply_promote_plan(&plan)?;

    let bank_b = store
        .banks
        .get(&track_b)
        .ok_or(PlaylistVersionError::TrackNotFound(track_b))?;
    let snap_b = bank_b
        .versions
        .get(&b1)
        .ok_or(PlaylistVersionError::VersionNotFound(b1))?;
    assert_eq!(snap_b.items.get(&PlaylistItemId(7)), Some(&b_clip));
    Ok(())
}

#[test]
fn json_roundtrip_covers_store_diff_report_and_promote_plan() -> Result<(), PlaylistVersionError> {
    let mut store = PlaylistVersionStore::new();
    let track_a = PlaylistTrackId(21);
    let track_b = PlaylistTrackId(22);
    let a1 = store.register_track(track_a, "编排甲")?;
    let mut clip = make_clip(1, 512, 1024);
    clip.gain_millidb = -600;
    clip.muted = true;
    clip.fade_curve_kind = 4;
    store.put_item(track_a, a1, clip)?;
    let a2 = store.clone_version(track_a, a1, "编排乙")?;
    store.set_pinned(track_a, a1, true)?;
    store.switch_active(track_a, a2)?;
    store.put_item(track_a, a2, make_clip(2, 2048, 256))?;

    let b1 = store.register_track(track_b, "伴奏")?;
    store.put_item(track_b, b1, make_clip(99, 0, 4096))?;

    let encoded = store.to_json_value()?;
    let decoded = PlaylistVersionStore::from_json_value(&encoded)?;
    assert_eq!(decoded, store);

    let report = store.diff_versions(track_a, a1, a2)?;
    let report_json = serde_json::to_value(&report)
        .map_err(|err| PlaylistVersionError::Codec(err.to_string()))?;
    let report_decoded: VersionDiffReport = serde_json::from_value(report_json)
        .map_err(|err| PlaylistVersionError::Codec(err.to_string()))?;
    assert_eq!(report_decoded, report);

    let plan = store.plan_promote_window(track_a, a2, a1, 2048, 256)?;
    let plan_json =
        serde_json::to_value(&plan).map_err(|err| PlaylistVersionError::Codec(err.to_string()))?;
    let plan_decoded: PromotePlan = serde_json::from_value(plan_json)
        .map_err(|err| PlaylistVersionError::Codec(err.to_string()))?;
    assert_eq!(plan_decoded, plan);
    Ok(())
}

#[test]
fn json_decode_rejects_malformed_inputs() {
    let cases = [
        serde_json::json!(null),
        serde_json::json!(42),
        serde_json::json!("not-an-object"),
        serde_json::json!({ "banks": "wrong" }),
        serde_json::json!({ "banks": {} }),
    ];
    for case in &cases {
        assert!(matches!(
            PlaylistVersionStore::from_json_value(case),
            Err(PlaylistVersionError::Codec(_))
        ));
    }
}
