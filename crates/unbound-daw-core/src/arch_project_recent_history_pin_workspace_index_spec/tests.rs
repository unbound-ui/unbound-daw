use super::*;

fn sample_snapshot(title: &str, mtime: u64, size: u64) -> ProjectMetadataSnapshot {
    let mut tags = BTreeSet::new();
    tags.insert(String::from("混音"));
    tags.insert(String::from("母带"));
    ProjectMetadataSnapshot {
        title: title.to_string(),
        sample_rate_hz: 48_000,
        bit_depth: 24,
        bpm_milli: 120_000,
        track_count: 32,
        duration_ms: 215_000,
        file_size_bytes: size,
        schema_version: 3,
        modified_at_ms: mtime,
        content_digest: 0x0123_4567_89ab_cdef,
        tags,
    }
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let bad = WorkspaceIndexConfig {
        max_pinned_entries: 50,
        max_recent_entries: 10,
        ..WorkspaceIndexConfig::default()
    };
    let err = match WorkspaceRecentIndex::with_config(bad) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(err.to_string().contains("置顶工程上限"));

    let empty_err = match normalize_project_path("   ", 128, true) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(empty_err.to_string().contains("不能为空"));
}

#[test]
fn test_path_normalization_and_dedup() {
    let win_key = match normalize_project_path(r"d:\Projects\.\Album/../Demo.udaw", 512, true) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };
    assert_eq!(win_key.display_path, "D:/Projects/Demo.udaw");
    assert_eq!(win_key.dedup_key, "d:/projects/demo.udaw");
    assert_eq!(win_key.file_name, "Demo.udaw");

    let mut index = WorkspaceRecentIndex::new();
    let r1 = index.record_open(
        "proj-a",
        r"D:\Projects\Demo.udaw",
        "演示工程",
        ProjectVolumeKind::LocalFixed,
        1_000,
    );
    assert!(r1.is_ok());

    let conflict = index.record_open(
        "proj-b",
        "d:/projects/demo.udaw",
        "冲突工程",
        ProjectVolumeKind::LocalFixed,
        2_000,
    );
    assert!(matches!(
        conflict,
        Err(WorkspaceIndexError::DuplicateCanonicalPath { .. })
    ));
}

#[test]
fn test_pin_slots_locking_groups_and_reorder() {
    let mut index = WorkspaceRecentIndex::new();
    assert!(
        index
            .record_open(
                "p1",
                "/studio/one.udaw",
                "第一首",
                ProjectVolumeKind::LocalFixed,
                1_000,
            )
            .is_ok()
    );
    assert!(
        index
            .record_open(
                "p2",
                "/studio/two.udaw",
                "第二首",
                ProjectVolumeKind::LocalFixed,
                2_000,
            )
            .is_ok()
    );
    assert!(
        index
            .record_open(
                "p3",
                "/studio/three.udaw",
                "第三首",
                ProjectVolumeKind::LocalFixed,
                3_000,
            )
            .is_ok()
    );

    assert_eq!(index.pin_project("p1", "专辑A", None, true, 4_000), Ok(0));
    assert_eq!(
        index.pin_project("p2", "专辑A", Some(0), false, 5_000),
        Ok(0)
    );
    assert_eq!(index.pinned_count(), 2);

    assert!(matches!(
        index.unpin_project("p1", false),
        Err(WorkspaceIndexError::PinLocked { .. })
    ));
    assert!(index.assign_pin_group("p1", "母带交付").is_ok());
    assert!(index.move_pin_slot("p1", 0).is_ok());

    let pinned_items = index.query(
        &RecentQuery {
            only_pinned: true,
            ..RecentQuery::default()
        },
        6_000,
    );
    assert_eq!(pinned_items.len(), 2);
    assert_eq!(pinned_items[0].project_id, "p1");
    assert_eq!(pinned_items[0].pin_group.as_deref(), Some("母带交付"));
    assert_eq!(pinned_items[1].project_id, "p2");

    assert!(index.unpin_project("p1", true).is_ok());
    assert_eq!(index.pinned_count(), 1);
}

#[test]
fn test_eviction_preserves_pinned_entries() {
    let config = WorkspaceIndexConfig {
        max_recent_entries: 3,
        max_pinned_entries: 2,
        eviction_policy: EvictionPolicy::LeastRecentlyOpened,
        ..WorkspaceIndexConfig::default()
    };
    let mut index = match WorkspaceRecentIndex::with_config(config) {
        Ok(i) => i,
        Err(_) => return assert!(false),
    };
    assert!(
        index
            .record_open(
                "keep",
                "/work/keep.udaw",
                "置顶工程",
                ProjectVolumeKind::LocalFixed,
                100,
            )
            .is_ok()
    );
    assert!(index.pin_project("keep", "常用", None, true, 150).is_ok());
    assert!(
        index
            .record_open(
                "old",
                "/work/old.udaw",
                "较旧工程",
                ProjectVolumeKind::LocalFixed,
                200,
            )
            .is_ok()
    );
    assert!(
        index
            .record_open(
                "mid",
                "/work/mid.udaw",
                "中间工程",
                ProjectVolumeKind::LocalFixed,
                300,
            )
            .is_ok()
    );
    let evicted = index.record_open(
        "new",
        "/work/new.udaw",
        "最新工程",
        ProjectVolumeKind::LocalFixed,
        400,
    );
    assert_eq!(evicted, Ok(Some(String::from("old"))));
    assert!(index.get_entry("keep").is_some());
    assert!(index.get_entry("old").is_none());
}

#[test]
fn test_broken_link_detection_suggestion_relink_and_prune() {
    let config = WorkspaceIndexConfig {
        max_missing_strikes: 2,
        missing_retention_ms: 1_000,
        auto_prune_missing: false,
        ..WorkspaceIndexConfig::default()
    };
    let mut index = match WorkspaceRecentIndex::with_config(config) {
        Ok(i) => i,
        Err(_) => return assert!(false),
    };
    assert!(
        index
            .record_open(
                "lost",
                "/old_drive/session.udaw",
                "丢失工程",
                ProjectVolumeKind::ExternalRemovable,
                100,
            )
            .is_ok()
    );
    assert!(
        index
            .record_open(
                "pin_lost",
                "/old_drive/pinned.udaw",
                "置顶断链",
                ProjectVolumeKind::NetworkShare,
                100,
            )
            .is_ok()
    );
    assert!(
        index
            .pin_project("pin_lost", "重要", None, false, 120)
            .is_ok()
    );

    let mut probes = BTreeMap::new();
    probes.insert(String::from("lost"), LinkProbeResult::MissingFile);
    probes.insert(String::from("pin_lost"), LinkProbeResult::VolumeOffline);
    let b1 = index.batch_probe(&probes, 500);
    assert!(b1.is_ok());

    let s2 = index.probe_entry("lost", LinkProbeResult::MissingFile, 1_500, None);
    assert_eq!(s2, Ok(LinkHealthState::Missing));

    let candidates = vec![
        String::from("/new_drive/archive/session.udaw"),
        String::from("/new_drive/archive/other.udaw"),
    ];
    let suggested = index.suggest_relink_candidates("lost", &candidates);
    assert_eq!(
        suggested,
        Ok(vec![String::from("/new_drive/archive/session.udaw")])
    );

    assert!(
        index
            .relink_project(
                "lost",
                "/new_drive/archive/session.udaw",
                ProjectVolumeKind::LocalFixed,
                1_600,
            )
            .is_ok()
    );
    let entry = match index.get_entry("lost") {
        Some(e) => e,
        None => return assert!(false),
    };
    assert_eq!(entry.link_diagnosis.state, LinkHealthState::Relinked);

    assert!(
        index
            .record_open(
                "gone",
                "/tmp/gone.udaw",
                "已删除",
                ProjectVolumeKind::LocalFixed,
                100,
            )
            .is_ok()
    );
    assert!(
        index
            .probe_entry("gone", LinkProbeResult::MissingFile, 500, None)
            .is_ok()
    );
    assert!(
        index
            .probe_entry("gone", LinkProbeResult::MissingFile, 1_500, None)
            .is_ok()
    );
    let pruned = index.prune_expired_missing();
    assert_eq!(pruned, vec![String::from("gone")]);
    assert!(index.get_entry("pin_lost").is_some());
}

#[test]
fn test_metadata_cache_ttl_mtime_size_and_invalidation() {
    let config = WorkspaceIndexConfig {
        cache_ttl_ms: 5_000,
        ..WorkspaceIndexConfig::default()
    };
    let mut index = match WorkspaceRecentIndex::with_config(config) {
        Ok(i) => i,
        Err(_) => return assert!(false),
    };
    assert!(
        index
            .record_open(
                "mix1",
                "/mix/song.udaw",
                "原始标题",
                ProjectVolumeKind::LocalFixed,
                1_000,
            )
            .is_ok()
    );

    let fp =
        index.upsert_metadata_cache("mix1", sample_snapshot("正式母带工程", 1_000, 4096), 1_000);
    assert!(fp.is_ok());

    let hit = match index.get_metadata_cache("mix1", 2_000, Some(1_000), Some(4096)) {
        Ok(Some(c)) => c,
        _ => return assert!(false),
    };
    assert_eq!(hit.status, CacheStatus::Fresh);
    assert_eq!(hit.hit_count, 1);

    let stale_mtime = match index.get_metadata_cache("mix1", 2_500, Some(2_000), Some(4096)) {
        Ok(Some(c)) => c,
        _ => return assert!(false),
    };
    assert_eq!(stale_mtime.status, CacheStatus::StaleByMtime);

    assert!(
        index
            .upsert_metadata_cache(
                "mix1",
                sample_snapshot("正式母带工程V2", 2_000, 8192),
                3_000
            )
            .is_ok()
    );
    let stale_size = match index.get_metadata_cache("mix1", 3_500, Some(2_000), Some(9999)) {
        Ok(Some(c)) => c,
        _ => return assert!(false),
    };
    assert_eq!(stale_size.status, CacheStatus::StaleBySize);

    assert!(
        index
            .upsert_metadata_cache(
                "mix1",
                sample_snapshot("正式母带工程V3", 3_000, 8192),
                4_000
            )
            .is_ok()
    );
    let refreshed = index.refresh_cache_statuses(10_000);
    assert_eq!(refreshed, 1);

    assert!(index.invalidate_metadata_cache("mix1").is_ok());
    let inv = match index.get_metadata_cache("mix1", 10_000, None, None) {
        Ok(Some(c)) => c,
        _ => return assert!(false),
    };
    assert_eq!(inv.status, CacheStatus::Invalidated);
}

#[test]
fn test_query_filter_integrity_checksum_and_summary() {
    let mut index = WorkspaceRecentIndex::new();
    assert!(
        index
            .record_open(
                "s1",
                "/cloud/alpha.udaw",
                "晨光序曲",
                ProjectVolumeKind::CloudSynced,
                1_000,
            )
            .is_ok()
    );
    assert!(
        index
            .record_open(
                "s2",
                "/local/beta.udaw",
                "夜航船歌",
                ProjectVolumeKind::LocalFixed,
                2_000,
            )
            .is_ok()
    );
    assert!(
        index
            .upsert_metadata_cache("s1", sample_snapshot("晨光序曲", 1_000, 2048), 1_000)
            .is_ok()
    );

    let mut req_tags = BTreeSet::new();
    req_tags.insert(String::from("混音"));
    let results = index.query(
        &RecentQuery {
            keyword: Some(String::from("晨光")),
            volume_kind: Some(ProjectVolumeKind::CloudSynced),
            required_tags: req_tags,
            ..RecentQuery::default()
        },
        5_000,
    );
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].project_id, "s1");

    let checksum = index.compute_index_checksum();
    assert!(index.verify_index_integrity(checksum).is_ok());
    assert!(matches!(
        index.verify_index_integrity(checksum ^ 1),
        Err(WorkspaceIndexError::ChecksumMismatch { .. })
    ));

    let report = index.build_audit_report();
    assert_eq!(report.total_entries, 2);
    assert_eq!(report.healthy_count, 2);
    assert_eq!(report.health_score_bps, 10_000);
    let summary = index.render_summary_zh();
    assert!(summary.contains("最近工程索引汇总"));
    assert!(summary.contains("10000 bps"));
}
