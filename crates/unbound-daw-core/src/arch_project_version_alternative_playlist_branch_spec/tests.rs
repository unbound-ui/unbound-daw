use super::*;

fn setup_manager() -> ProjectAlternativeManager {
    let mut manager = match ProjectAlternativeManager::new(BranchPolicy::default()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化管理器失败：{}", e);
            return ProjectAlternativeManager {
                policy: BranchPolicy::default(),
                pool: SharedMetadataPool {
                    assets: BTreeMap::new(),
                    hash_index: BTreeMap::new(),
                    ref_counts: BTreeMap::new(),
                    max_assets: 1,
                },
                branches: BTreeMap::new(),
                snapshots: BTreeMap::new(),
                deltas: BTreeMap::new(),
                branch_delta_chains: BTreeMap::new(),
                active_branch_id: None,
                transport: TransportSnapshot::default(),
                switch_history: VecDeque::new(),
                next_switch_seq: 1,
                next_revision: 1,
            };
        }
    };
    assert!(
        manager
            .create_root_branch("main", "主版本", "snap-main-1", "制作人甲", 1000)
            .is_ok()
    );
    manager
}

fn register_audio_asset(
    manager: &mut ProjectAlternativeManager,
    id: &str,
    seed: &str,
    size: u64,
) -> String {
    let rec = match AssetRecord::new(
        id,
        AssetKind::AudioRegion,
        ContentHash::from_text(seed),
        size,
        format!("音频素材-{}", id),
        1000,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造资源失败：{}", e);
            return String::new();
        }
    };
    let rec = match rec.with_audio_format(48_000, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "设置格式失败：{}", e);
            return String::new();
        }
    };
    match manager.register_asset(rec) {
        Ok((resolved, _)) => resolved,
        Err(e) => {
            assert!(false, "注册音频素材失败：{}", e);
            String::new()
        }
    }
}

fn add_track_and_clip(
    manager: &mut ProjectAlternativeManager,
    branch_id: &str,
    delta_id: &str,
    target_snap_id: &str,
    track_id: &str,
    clip_id: &str,
    asset_id: &str,
    ts: u64,
) {
    let base_id = match manager.branch(branch_id) {
        Ok(node) => node.head_snapshot_id.clone(),
        Err(e) => {
            assert!(false, "读取分支头失败：{}", e);
            return;
        }
    };
    let mut delta = match PlaylistDelta::new(
        delta_id,
        base_id,
        target_snap_id,
        branch_id,
        0,
        ts,
        "制作人甲",
        format!("添加轨道 {} 与片段 {}", track_id, clip_id),
    ) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "构造增量失败：{}", e);
            return;
        }
    };
    let track = match TrackMetadata::new(track_id, format!("轨道-{}", track_id), 1, "master") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "构造轨道失败：{}", e);
            return;
        }
    };
    let range = match TimeRange::new(0, 1920) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "构造时间区间失败：{}", e);
            return;
        }
    };
    let clip = match ClipPlacement::new(clip_id, track_id, asset_id, range) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "构造片段失败：{}", e);
            return;
        }
    };
    delta
        .track_ops
        .insert(track_id.to_string(), DeltaOp::Upsert(track));
    delta
        .clip_ops
        .insert(clip_id.to_string(), DeltaOp::Upsert(clip));
    assert!(manager.commit_delta(branch_id, delta).is_ok());
}

#[test]
fn test_error_display_chinese_messages() {
    let cases = vec![
        BranchSpecError::EmptyIdentifier("branch_id"),
        BranchSpecError::DuplicateId("版本分支", "alt-1".to_string()),
        BranchSpecError::NotFound("共享资源", "asset-9".to_string()),
        BranchSpecError::InvalidState("已归档".to_string()),
        BranchSpecError::QuotaExceeded("版本分支", 10, 10),
        BranchSpecError::CycleDetected("b1".to_string()),
        BranchSpecError::ProtectedBranch("main".to_string()),
        BranchSpecError::MergeConflict(
            "main".to_string(),
            "clip-1".to_string(),
            "双端修改".to_string(),
        ),
        BranchSpecError::IntegrityViolation("引用异常".to_string()),
        BranchSpecError::InvalidParameter("bpm_milli", "越界".to_string()),
        BranchSpecError::UnsupportedOperation("禁止直接设置激活状态".to_string()),
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_content_hash_and_time_range_operations() {
    let h1 = ContentHash::from_text("kick-drum-take-1");
    let h2 = ContentHash::from_text("kick-drum-take-1");
    let h3 = ContentHash::from_text("kick-drum-take-2");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
    assert_eq!(h1.to_hex().len(), 16);
    assert_ne!(h1.combine(h3), h3.combine(h1));

    let r1 = TimeRange::new(100, 500);
    let r2 = TimeRange::new(300, 700);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(a.duration(), 400);
        assert!(!a.is_empty());
        assert!(a.overlaps(&b));
        assert!(a.contains_tick(250));
        assert!(!a.contains_tick(500));
        assert_eq!(a.union(&b).start_tick, 100);
        assert_eq!(a.union(&b).end_tick, 700);
        assert_eq!(a.intersection(&b).map(|r| r.duration()), Some(200));
    }
    assert!(TimeRange::new(500, 100).is_err());
}

#[test]
fn test_tempo_point_and_validation() {
    let tp = TempoPoint::new(0, 128_500, 4, 4);
    assert!(tp.is_ok());
    if let Ok(point) = tp {
        assert_eq!(point.bpm_display(), "128.500");
        assert_eq!(point.content_hash(), point.content_hash());
    }
    assert!(TempoPoint::new(0, 10_000, 4, 4).is_err());
    assert!(TempoPoint::new(0, 500_000, 4, 4).is_err());
    assert!(TempoPoint::new(0, 120_000, 0, 4).is_err());
    assert!(TempoPoint::new(0, 120_000, 4, 3).is_err());
}

#[test]
fn test_shared_metadata_pool_dedup_and_gc() {
    let mut pool = match SharedMetadataPool::new(10) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let h = ContentHash::from_text("same-audio-bytes");
    let a1 = match AssetRecord::new("a1", AssetKind::AudioRegion, h, 4096, "人声1", 100) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let a2 = match AssetRecord::new("a2", AssetKind::AudioRegion, h, 4096, "人声2", 200) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(pool.register_or_dedup(a1), Ok(("a1".to_string(), false)));
    assert_eq!(pool.register_or_dedup(a2), Ok(("a1".to_string(), true)));
    assert_eq!(pool.len(), 1);
    assert_eq!(pool.total_unique_bytes(), 4096);
    assert_eq!(pool.increment_ref("a1"), Ok(1));
    assert_eq!(pool.logical_referenced_bytes(), 4096);
    assert_eq!(pool.increment_ref("a1"), Ok(2));
    assert_eq!(pool.logical_referenced_bytes(), 8192);
    assert!(pool.collect_unreferenced(true).candidate_ids.is_empty());
    assert_eq!(pool.decrement_ref("a1"), Ok(1));
    assert_eq!(pool.decrement_ref("a1"), Ok(0));
    assert!(pool.decrement_ref("a1").is_err());
    let dry = pool.collect_unreferenced(true);
    assert_eq!(dry.candidate_ids, vec!["a1".to_string()]);
    assert_eq!(dry.reclaimed_bytes, 4096);
    assert_eq!(dry.removed_count, 0);
    assert_eq!(pool.collect_unreferenced(false).removed_count, 1);
    assert!(pool.is_empty());
}

#[test]
fn test_branch_lifecycle_fork_and_ancestry() {
    let mut manager = setup_manager();
    assert_eq!(manager.active_branch_id(), Some("main"));
    let asset_a = register_audio_asset(&mut manager, "asset-a", "pcm-a", 10_000);
    add_track_and_clip(
        &mut manager,
        "main",
        "d-1",
        "snap-main-2",
        "trk-1",
        "clip-1",
        &asset_a,
        1100,
    );
    assert_eq!(
        manager.fork_branch(
            "main",
            "alt-radio",
            "电台剪辑版",
            "缩短前奏",
            Some(ShareMode::CopyOnWrite),
            1200
        ),
        Ok("alt-radio".to_string())
    );
    assert_eq!(
        manager.fork_branch(
            "alt-radio",
            "alt-radio-loud",
            "电台响度版",
            "提升响度",
            Some(ShareMode::SharedImmutable),
            1300
        ),
        Ok("alt-radio-loud".to_string())
    );
    assert_eq!(
        manager.ancestry_chain("alt-radio-loud"),
        Ok(vec![
            "alt-radio-loud".to_string(),
            "alt-radio".to_string(),
            "main".to_string()
        ])
    );
    assert_eq!(manager.branch_depth("alt-radio-loud"), Ok(2));
    assert_eq!(
        manager.find_common_ancestor("alt-radio-loud", "main"),
        Ok(Some("main".to_string()))
    );
    let savings = manager.storage_savings_report();
    assert!(savings.saved_bytes > 0);
    assert!(savings.dedup_ratio_permille > 0);
}

#[test]
fn test_switch_plan_execute_and_rollback() {
    let mut manager = setup_manager();
    let asset_shared = register_audio_asset(&mut manager, "shared-drum", "pcm-drum", 20_000);
    let asset_only_alt = register_audio_asset(&mut manager, "alt-synth", "pcm-synth", 8_000);
    add_track_and_clip(
        &mut manager,
        "main",
        "d-main-1",
        "snap-main-2",
        "trk-drum",
        "clip-drum",
        &asset_shared,
        1100,
    );
    assert!(
        manager
            .fork_branch(
                "main",
                "alt-synth",
                "合成器版",
                "新增主音合成器",
                None,
                1200
            )
            .is_ok()
    );
    add_track_and_clip(
        &mut manager,
        "alt-synth",
        "d-alt-1",
        "snap-alt-2",
        "trk-lead",
        "clip-lead",
        &asset_only_alt,
        1300,
    );

    let mut transport = TransportSnapshot::default();
    transport.playhead_tick = 3840;
    transport.is_playing = true;
    transport.monitored_tracks.insert("trk-drum".to_string());
    assert!(manager.update_transport(transport).is_ok());

    let plan = match manager.plan_switch("alt-synth", Some(SwitchStrategy::KeepTransportPosition)) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划切换失败：{}", e);
            return;
        }
    };
    assert_eq!(plan.transfer_plan.keep_resident.len(), 1);
    assert_eq!(plan.transfer_plan.to_preload.len(), 1);
    assert_eq!(plan.transfer_plan.to_evict.len(), 0);
    assert_eq!(plan.transfer_plan.estimated_preload_bytes, 8_000);
    assert_eq!(plan.transfer_plan.estimated_reused_bytes, 20_000);
    assert_eq!(plan.adjusted_transport.playhead_tick, 3840);
    assert!(plan.adjusted_transport.is_playing);

    assert!(
        manager
            .switch_to_branch(
                "alt-synth",
                Some(SwitchStrategy::KeepTransportPosition),
                1400
            )
            .is_ok()
    );
    assert_eq!(manager.active_branch_id(), Some("alt-synth"));
    assert!(manager.rollback_last_switch(1500).is_ok());
    assert_eq!(manager.active_branch_id(), Some("main"));
    assert_eq!(manager.switch_history().len(), 2);
}

#[test]
fn test_safe_flush_and_clean_switch_policy() {
    let mut policy = BranchPolicy::default();
    policy.require_clean_switch = true;
    let mut manager = match ProjectAlternativeManager::new(policy) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        manager
            .create_root_branch("main", "主版本", "s0", "作者", 100)
            .is_ok()
    );
    assert!(
        manager
            .fork_branch("main", "alt-1", "分支1", "描述", None, 200)
            .is_ok()
    );
    assert!(manager.mark_branch_dirty("main", true).is_ok());
    assert!(manager.switch_to_branch("alt-1", None, 300).is_err());
    assert!(manager.mark_branch_dirty("main", false).is_ok());
    let mut t = TransportSnapshot::default();
    t.is_playing = true;
    t.monitored_tracks.insert("t1".to_string());
    assert!(manager.update_transport(t).is_ok());
    assert!(
        manager
            .switch_to_branch("alt-1", Some(SwitchStrategy::SafeFlush), 400)
            .is_ok()
    );
    assert!(!manager.transport().is_playing);
    assert!(manager.transport().monitored_tracks.is_empty());
}

#[test]
fn test_branch_protection_tags_and_delete() {
    let mut manager = setup_manager();
    assert!(manager.delete_branch("main").is_err());
    assert!(
        manager
            .fork_branch("main", "alt-temp", "临时版本", "试验", None, 1200)
            .is_ok()
    );
    assert!(manager.add_branch_tag("alt-temp", "vocal-v2").is_ok());
    assert!(manager.add_branch_tag("alt-temp", "review").is_ok());
    assert_eq!(manager.remove_branch_tag("alt-temp", "review"), Ok(true));
    assert!(manager.rename_branch("alt-temp", "临时试验版").is_ok());
    assert!(manager.set_branch_protected("alt-temp", true).is_ok());
    assert!(manager.delete_branch("alt-temp").is_err());
    assert!(manager.set_branch_protected("alt-temp", false).is_ok());
    assert!(manager.delete_branch("alt-temp").is_ok());
    assert!(manager.branch("alt-temp").is_err());
}

#[test]
fn test_three_way_merge_and_conflict_resolution() {
    let mut manager = setup_manager();
    let asset = register_audio_asset(&mut manager, "vox-1", "pcm-vox", 4096);
    add_track_and_clip(
        &mut manager,
        "main",
        "d-base",
        "snap-main-2",
        "trk-vox",
        "clip-vox",
        &asset,
        1000,
    );
    assert!(
        manager
            .fork_branch("main", "alt-a", "分支A", "改人声", None, 1100)
            .is_ok()
    );
    assert!(
        manager
            .fork_branch("main", "alt-b", "分支B", "改标记", None, 1150)
            .is_ok()
    );

    let base_a = match manager.head_snapshot("alt-a") {
        Ok(s) => s.clone(),
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut snap_a = base_a.clone();
    if let Some(t) = snap_a.tracks.get_mut("trk-vox") {
        assert!(t.set_gain_milli_db(3000).is_ok());
    }
    snap_a.snapshot_id = "snap-a-2".to_string();
    let delta_a = match PlaylistDelta::from_snapshots("da-1", &base_a, &snap_a) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(manager.commit_delta("alt-a", delta_a).is_ok());

    let base_b = match manager.head_snapshot("alt-b") {
        Ok(s) => s.clone(),
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut snap_b = base_b.clone();
    let marker = match MarkerRecord::new("m-chorus", 3840, "副歌") {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    snap_b.markers.insert("m-chorus".to_string(), marker);
    snap_b.snapshot_id = "snap-b-2".to_string();
    let delta_b = match PlaylistDelta::from_snapshots("db-1", &base_b, &snap_b) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(manager.commit_delta("alt-b", delta_b).is_ok());

    let report = manager.merge_branch(
        "alt-b",
        "alt-a",
        MergeResolution::FailOnConflict,
        "snap-a-merged",
        "制作人甲",
        1500,
    );
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.applied_changes, 1);
        assert!(r.conflicts.is_empty());
    }
    if let Ok(s) = manager.head_snapshot("alt-a") {
        assert!(s.markers.contains_key("m-chorus"));
    }
}

#[test]
fn test_delta_compaction_and_manifest_audit() {
    let mut policy = BranchPolicy::default();
    policy.auto_compact_threshold = 2;
    let mut manager = match ProjectAlternativeManager::new(policy) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        manager
            .create_root_branch("main", "主版本", "s0", "作者", 100)
            .is_ok()
    );
    let a1 = register_audio_asset(&mut manager, "a1", "pcm-1", 1024);
    let a2 = register_audio_asset(&mut manager, "a2", "pcm-2", 2048);
    add_track_and_clip(&mut manager, "main", "d1", "s1", "t1", "c1", &a1, 110);
    add_track_and_clip(&mut manager, "main", "d2", "s2", "t2", "c2", &a2, 120);
    assert_eq!(manager.compact_branch_deltas("main"), Ok(Some(2)));
    let audit = manager.audit();
    assert!(audit.healthy, "审计失败：{:?}", audit.issues);
    assert_eq!(audit.total_branches, 1);
    assert_eq!(audit.total_snapshots, 3);
    assert_eq!(audit.total_deltas, 1);
    let manifest = manager.export_manifest();
    assert!(manifest.contains("manifest_version=1"));
    assert!(manifest.contains("active_branch=main"));
    assert!(manifest.contains("branch id=main"));
}
