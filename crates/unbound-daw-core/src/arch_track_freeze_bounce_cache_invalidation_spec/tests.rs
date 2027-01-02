use std::collections::BTreeMap;

use super::{
    AutomationLaneDigest, CacheEntryId, CacheQuotaPolicy, ClipDigest, DirtyRangePolicy,
    EvictionStrategy, FingerprintHash, FreezeCacheEntry, FreezeCacheLedger, FreezePoint,
    FreezeSnapshotManifest, FreezeSpecError, InputChangeEvent, InvalidationDecision,
    InvalidationReason, LiveFrozenTrackState, PluginSlotSpec, RenderPlanMode, SliceMergeConfig,
    TimeRange, TrackId, TrackRenderGraph, UnfreezeConflict, UnfreezeVerificationResult,
    build_incremental_render_plan, compute_freeze_fingerprints, evaluate_invalidation,
    verify_unfreeze_rollback,
};

fn sample_slot(
    slot_index: usize,
    uid: &str,
    tail_samples: u64,
    preroll_samples: u64,
    sidechain_source: Option<TrackId>,
) -> PluginSlotSpec {
    let mut parameters = BTreeMap::new();
    parameters.insert(String::from("mix"), 5000);
    parameters.insert(String::from("drive"), 1200);
    PluginSlotSpec {
        slot_index,
        plugin_uid: String::from(uid),
        plugin_version: String::from("1.0.0"),
        bypassed: false,
        latency_samples: 64,
        tail_samples,
        preroll_samples,
        preset_hash: FingerprintHash(100 + slot_index as u64),
        parameters,
        sidechain_source,
    }
}

fn sample_graph() -> TrackRenderGraph {
    let mut sc_fps = BTreeMap::new();
    sc_fps.insert(TrackId(99), FingerprintHash(0xaa11));
    TrackRenderGraph {
        track_id: TrackId(1),
        sample_rate: 48_000,
        channel_count: 2,
        bit_depth: 32,
        tempo_map_hash: FingerprintHash(0x1001),
        track_duration_samples: 480_000,
        clips: vec![
            ClipDigest {
                clip_id: 10,
                range: TimeRange {
                    start_sample: 0,
                    end_sample: 96_000,
                },
                content_hash: FingerprintHash(0x2001),
                is_midi: true,
            },
            ClipDigest {
                clip_id: 11,
                range: TimeRange {
                    start_sample: 192_000,
                    end_sample: 288_000,
                },
                content_hash: FingerprintHash(0x2002),
                is_midi: false,
            },
        ],
        slots: vec![
            sample_slot(0, "synth.lead", 4_000, 128, None),
            sample_slot(1, "dyn.comp", 500, 256, Some(TrackId(99))),
            sample_slot(2, "fx.reverb", 24_000, 0, None),
            sample_slot(3, "fx.post_eq", 128, 0, None),
        ],
        automation_lanes: vec![
            AutomationLaneDigest {
                lane_id: 1,
                target_slot: 0,
                parameter_name: String::from("cutoff"),
                content_hash: FingerprintHash(0x3001),
            },
            AutomationLaneDigest {
                lane_id: 2,
                target_slot: 3,
                parameter_name: String::from("high_shelf"),
                content_hash: FingerprintHash(0x3002),
            },
        ],
        sidechain_fingerprints: sc_fps,
        post_fader_gain_millidb: 0,
        post_fader_pan_milli: 0,
    }
}

#[test]
fn fingerprint_separates_upstream_and_downstream_at_freeze_point() {
    let base = sample_graph();
    let fp_a = match compute_freeze_fingerprints(&base, FreezePoint::AfterSlotCount(3)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };

    let mut post_changed = base.clone();
    post_changed.slots[3]
        .parameters
        .insert(String::from("drive"), 9999);
    post_changed.post_fader_gain_millidb = -300;
    post_changed.automation_lanes[1].content_hash = FingerprintHash(0x9999);

    let fp_b = match compute_freeze_fingerprints(&post_changed, FreezePoint::AfterSlotCount(3)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(fp_a.upstream_graph_hash, fp_b.upstream_graph_hash);
    assert_ne!(fp_a.downstream_graph_hash, fp_b.downstream_graph_hash);
    assert_eq!(fp_a.slot_hashes.len(), 4);
    assert_eq!(
        fp_a.sidechain_hashes.get(&TrackId(99)),
        Some(&FingerprintHash(0xaa11))
    );

    let decision = evaluate_invalidation(
        Some(&fp_a),
        &fp_b,
        &post_changed,
        &[InputChangeEvent::PostFreezePluginModified { slot_index: 3 }],
        DirtyRangePolicy {
            max_tail_cap_samples: 96_000,
            extra_safety_preroll_samples: 64,
        },
    );
    match decision {
        InvalidationDecision::DownstreamOnlyChanged { diagnostic_zh } => {
            assert!(diagnostic_zh.contains("冻结截断点后"));
        }
        other => assert!(false, "决策不符：{:?}", other),
    }

    let valid = evaluate_invalidation(
        Some(&fp_a),
        &fp_a,
        &base,
        &[],
        DirtyRangePolicy {
            max_tail_cap_samples: 96_000,
            extra_safety_preroll_samples: 64,
        },
    );
    match valid {
        InvalidationDecision::CacheValid { diagnostic_zh } => {
            assert!(diagnostic_zh.contains("复用磁盘缓存"));
        }
        other => assert!(false, "决策不符：{:?}", other),
    }

    let pre_fader_fp = match compute_freeze_fingerprints(&base, FreezePoint::PreFader) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };
    assert_eq!(pre_fader_fp.freeze_index, 4);
}

#[test]
fn midi_automation_and_sidechain_changes_expand_dirty_ranges_with_tail() {
    let base = sample_graph();
    let fp_old = match compute_freeze_fingerprints(&base, FreezePoint::AfterSlotCount(3)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };

    let mut mutated = base.clone();
    mutated.clips[0].content_hash = FingerprintHash(0x2099);
    mutated.automation_lanes[0].content_hash = FingerprintHash(0x3099);
    mutated
        .sidechain_fingerprints
        .insert(TrackId(99), FingerprintHash(0xbb22));

    let fp_new = match compute_freeze_fingerprints(&mutated, FreezePoint::AfterSlotCount(3)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };

    let r1 = match TimeRange::new(10_000, 20_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let r2 = match TimeRange::new(150_000, 160_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let r3 = match TimeRange::new(300_000, 310_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let events = vec![
        InputChangeEvent::MidiClipModified {
            affected_range: r1,
            note_release_tail_samples: 2_000,
        },
        InputChangeEvent::AutomationLaneModified {
            target_slot: 0,
            affected_range: r2,
        },
        InputChangeEvent::SidechainInputModified {
            source_track: TrackId(99),
            target_slot: 1,
            affected_range: r3,
        },
        InputChangeEvent::AutomationLaneModified {
            target_slot: 3,
            affected_range: r1,
        },
    ];

    let decision = evaluate_invalidation(
        Some(&fp_old),
        &fp_new,
        &mutated,
        &events,
        DirtyRangePolicy {
            max_tail_cap_samples: 48_000,
            extra_safety_preroll_samples: 100,
        },
    );

    match decision {
        InvalidationDecision::PartialRerenderRequired {
            dirty_ranges,
            reasons,
            diagnostic_zh,
        } => {
            assert_eq!(dirty_ranges.len(), 3);
            assert_eq!(dirty_ranges[0].start_sample, 10_000 - 256 - 100);
            assert_eq!(
                dirty_ranges[0].end_sample,
                20_000 + 4_000 + 500 + 24_000 + 2_000
            );
            assert_eq!(dirty_ranges[1].start_sample, 150_000 - 256 - 100);
            assert_eq!(dirty_ranges[1].end_sample, 160_000 + 4_000 + 500 + 24_000);
            assert_eq!(dirty_ranges[2].start_sample, 300_000 - 256 - 100);
            assert_eq!(dirty_ranges[2].end_sample, 310_000 + 500 + 24_000);
            assert!(reasons.contains(&InvalidationReason::MidiClipChanged));
            assert!(reasons.contains(&InvalidationReason::PreFreezeAutomationChanged));
            assert!(reasons.contains(&InvalidationReason::PreFreezeSidechainChanged));
            assert!(diagnostic_zh.contains("增量局部重渲"));
        }
        other => assert!(false, "决策不符：{:?}", other),
    }
}

#[test]
fn pre_freeze_plugin_change_and_missing_cache_trigger_full_rebuild() {
    let base = sample_graph();
    let fp_old = match compute_freeze_fingerprints(&base, FreezePoint::AfterSlotCount(3)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let no_cache = evaluate_invalidation(
        None,
        &fp_old,
        &base,
        &[],
        DirtyRangePolicy {
            max_tail_cap_samples: 48_000,
            extra_safety_preroll_samples: 0,
        },
    );
    match no_cache {
        InvalidationDecision::FullRebuildRequired { reasons, .. } => {
            assert!(reasons.contains(&InvalidationReason::MissingCachedFingerprint));
        }
        other => assert!(false, "决策不符：{:?}", other),
    }

    let mut plugin_changed = base.clone();
    plugin_changed.slots[1]
        .parameters
        .insert(String::from("mix"), 8000);
    let fp_new = match compute_freeze_fingerprints(&plugin_changed, FreezePoint::AfterSlotCount(3))
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let full = evaluate_invalidation(
        Some(&fp_old),
        &fp_new,
        &plugin_changed,
        &[
            InputChangeEvent::PreFreezePluginModified { slot_index: 1 },
            InputChangeEvent::GlobalFormatOrTempoModified,
        ],
        DirtyRangePolicy {
            max_tail_cap_samples: 48_000,
            extra_safety_preroll_samples: 0,
        },
    );
    match full {
        InvalidationDecision::FullRebuildRequired {
            reasons,
            diagnostic_zh,
        } => {
            assert!(reasons.contains(&InvalidationReason::PreFreezePluginChainChanged));
            assert!(reasons.contains(&InvalidationReason::GlobalAudioFormatOrTempoChanged));
            assert!(diagnostic_zh.contains("全量重渲"));
        }
        other => assert!(false, "决策不符：{:?}", other),
    }
}

#[test]
fn incremental_render_plan_coalesces_adjacent_slices_and_promotes_high_ratio() {
    let config = SliceMergeConfig {
        merge_gap_threshold_samples: 2_000,
        crossfade_samples: 256,
        preroll_lead_samples: 512,
        full_rebuild_threshold_bps: 7_500,
    };

    let skip_plan = match build_incremental_render_plan(100_000, &[], config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(skip_plan.mode, RenderPlanMode::Skip);
    assert_eq!(skip_plan.saved_samples, 100_000);
    assert_eq!(skip_plan.preserved_segments.len(), 1);

    let ranges = vec![
        TimeRange {
            start_sample: 10_000,
            end_sample: 20_000,
        },
        TimeRange {
            start_sample: 21_500,
            end_sample: 30_000,
        },
        TimeRange {
            start_sample: 60_000,
            end_sample: 70_000,
        },
    ];
    let partial = match build_incremental_render_plan(100_000, &ranges, config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(partial.mode, RenderPlanMode::PartialSlices);
    assert_eq!(partial.slices.len(), 2);
    assert_eq!(partial.slices[0].write_start, 10_000);
    assert_eq!(partial.slices[0].write_end, 30_000);
    assert_eq!(partial.slices[0].preroll_start, 9_488);
    assert_eq!(partial.slices[0].fade_in_samples, 256);
    assert_eq!(partial.slices[0].fade_out_samples, 256);
    assert_eq!(partial.preserved_segments.len(), 3);
    assert_eq!(partial.total_render_samples, 30_000);
    assert_eq!(partial.saved_samples, 70_000);
    assert_eq!(partial.dirty_ratio_bps, 3_000);
    assert!(partial.summary_zh.contains("局部重渲切片"));

    let heavy = vec![TimeRange {
        start_sample: 0,
        end_sample: 80_000,
    }];
    let promoted = match build_incremental_render_plan(100_000, &heavy, config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(promoted.mode, RenderPlanMode::FullBounce);
    assert_eq!(promoted.slices.len(), 1);
    assert_eq!(promoted.saved_samples, 0);
    assert!(promoted.summary_zh.contains("升级为全量并轨渲染"));
}

#[test]
fn unfreeze_rollback_verification_detects_clean_preservation_and_conflicts() {
    let manifest = FreezeSnapshotManifest {
        schema_version: 1,
        track_id: TrackId(7),
        freeze_index: 2,
        frozen_stem_checksum: FingerprintHash(0xdead_beef),
        original_clips_hash: FingerprintHash(0x1111),
        original_pre_freeze_slots_hash: FingerprintHash(0x2222),
        original_downstream_hash: FingerprintHash(0x3333),
        stem_clip_count: 1,
    };

    let clean_live = LiveFrozenTrackState {
        track_id: TrackId(7),
        freeze_index: 2,
        actual_stem_checksum: FingerprintHash(0xdead_beef),
        stored_clips_hash: FingerprintHash(0x1111),
        stored_pre_freeze_slots_hash: FingerprintHash(0x2222),
        current_downstream_hash: FingerprintHash(0x3333),
        stem_destructively_edited: false,
        stem_clip_count: 1,
    };
    match verify_unfreeze_rollback(&manifest, &clean_live) {
        UnfreezeVerificationResult::SafeDirectRestore { summary_zh } => {
            assert!(summary_zh.contains("直接无损回退"));
        }
        other => assert!(false, "结果不符：{:?}", other),
    }

    let mut post_edited = clean_live.clone();
    post_edited.current_downstream_hash = FingerprintHash(0x4444);
    match verify_unfreeze_rollback(&manifest, &post_edited) {
        UnfreezeVerificationResult::SafeWithPostFreezePreservation { summary_zh } => {
            assert!(summary_zh.contains("保留冻结期间的后级混音调整"));
        }
        other => assert!(false, "结果不符：{:?}", other),
    }

    let broken = LiveFrozenTrackState {
        track_id: TrackId(8),
        freeze_index: 3,
        actual_stem_checksum: FingerprintHash(0x0000),
        stored_clips_hash: FingerprintHash(0x9999),
        stored_pre_freeze_slots_hash: FingerprintHash(0x8888),
        current_downstream_hash: FingerprintHash(0x3333),
        stem_destructively_edited: true,
        stem_clip_count: 3,
    };
    match verify_unfreeze_rollback(&manifest, &broken) {
        UnfreezeVerificationResult::ConflictRequiresResolution {
            conflicts,
            summary_zh,
        } => {
            assert_eq!(conflicts.len(), 6);
            assert!(matches!(
                conflicts[0],
                UnfreezeConflict::TrackIdMismatch { .. }
            ));
            assert!(summary_zh.contains("解冻回退校验发现冲突"));
        }
        other => assert!(false, "结果不符：{:?}", other),
    }
}

#[test]
fn disk_cache_quota_eviction_respects_protection_and_strategies() {
    let mut ledger = FreezeCacheLedger::new();
    ledger.register_entry(FreezeCacheEntry {
        entry_id: CacheEntryId(1),
        track_id: TrackId(1),
        fingerprint: FingerprintHash(1),
        size_bytes: 400,
        created_tick: 1,
        last_accessed_tick: 10,
        render_cost_ms: 50,
        active_in_project: true,
        pinned: false,
    });
    ledger.register_entry(FreezeCacheEntry {
        entry_id: CacheEntryId(2),
        track_id: TrackId(2),
        fingerprint: FingerprintHash(2),
        size_bytes: 300,
        created_tick: 2,
        last_accessed_tick: 20,
        render_cost_ms: 200,
        active_in_project: false,
        pinned: true,
    });
    ledger.register_entry(FreezeCacheEntry {
        entry_id: CacheEntryId(3),
        track_id: TrackId(3),
        fingerprint: FingerprintHash(3),
        size_bytes: 350,
        created_tick: 3,
        last_accessed_tick: 30,
        render_cost_ms: 500,
        active_in_project: false,
        pinned: false,
    });
    ledger.register_entry(FreezeCacheEntry {
        entry_id: CacheEntryId(4),
        track_id: TrackId(4),
        fingerprint: FingerprintHash(4),
        size_bytes: 500,
        created_tick: 4,
        last_accessed_tick: 40,
        render_cost_ms: 100,
        active_in_project: false,
        pinned: false,
    });

    assert_eq!(ledger.total_bytes(), 1_550);
    assert_eq!(ledger.entry_count(), 4);

    let lru_policy = CacheQuotaPolicy {
        max_bytes: 1_400,
        high_watermark_bps: 9_000,
        low_watermark_bps: 7_000,
        strategy: EvictionStrategy::Lru,
    };
    let lru_plan = match ledger.plan_eviction(&lru_policy, 200, 100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(lru_plan.evict_ids, vec![CacheEntryId(3), CacheEntryId(4)]);
    assert_eq!(lru_plan.reclaimed_bytes, 850);
    assert!(lru_plan.diagnostic_zh.contains("释放 850 字节"));

    let largest_policy = CacheQuotaPolicy {
        max_bytes: 1_400,
        high_watermark_bps: 9_000,
        low_watermark_bps: 8_000,
        strategy: EvictionStrategy::LargestInactiveFirst,
    };
    let largest_plan = match ledger.plan_eviction(&largest_policy, 100, 100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(largest_plan.evict_ids, vec![CacheEntryId(4)]);

    let weighted_policy = CacheQuotaPolicy {
        max_bytes: 1_400,
        high_watermark_bps: 9_000,
        low_watermark_bps: 8_000,
        strategy: EvictionStrategy::CostWeightedLru,
    };
    let weighted_plan = match ledger.plan_eviction(&weighted_policy, 100, 100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(weighted_plan.evict_ids, vec![CacheEntryId(4)]);

    let removed = ledger.apply_eviction_plan(&largest_plan);
    assert_eq!(removed, 500);
    assert!(!ledger.contains(CacheEntryId(4)));
    assert!(ledger.contains(CacheEntryId(1)));
    assert!(ledger.contains(CacheEntryId(2)));

    assert!(ledger.touch_entry(CacheEntryId(3), 120).is_ok());
    assert!(
        ledger
            .set_entry_protection(CacheEntryId(3), false, true)
            .is_ok()
    );

    let tight_policy = CacheQuotaPolicy {
        max_bytes: 1_000,
        high_watermark_bps: 9_000,
        low_watermark_bps: 7_000,
        strategy: EvictionStrategy::Lru,
    };
    let err = ledger.plan_eviction(&tight_policy, 500, 130);
    match err {
        Err(FreezeSpecError::InsufficientEvictableSpace {
            required_reclaim_bytes,
            reclaimable_bytes,
        }) => {
            assert_eq!(required_reclaim_bytes, 550);
            assert_eq!(reclaimable_bytes, 0);
        }
        other => assert!(false, "应返回空间不足错误：{:?}", other),
    }
}

#[test]
fn error_variants_render_simplified_chinese_diagnostics() {
    let e1 = TimeRange::new(100, 100);
    assert!(matches!(e1, Err(FreezeSpecError::InvalidTimeRange { .. })));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("无效时间区间"));
    }

    let mut bad_graph = sample_graph();
    bad_graph.sample_rate = 0;
    let e2 = compute_freeze_fingerprints(&bad_graph, FreezePoint::PreFader);
    assert!(matches!(e2, Err(FreezeSpecError::InvalidSampleRate(0))));
    if let Err(err) = e2 {
        assert!(err.to_string().contains("无效采样率"));
    }

    let bad_graph2 = sample_graph();
    let e3 = compute_freeze_fingerprints(&bad_graph2, FreezePoint::AfterSlotCount(99));
    assert!(matches!(
        e3,
        Err(FreezeSpecError::InvalidFreezePoint { .. })
    ));
    if let Err(err) = e3 {
        assert!(err.to_string().contains("冻结截断点越界"));
    }

    let bad_policy = CacheQuotaPolicy {
        max_bytes: 100,
        high_watermark_bps: 5_000,
        low_watermark_bps: 8_000,
        strategy: EvictionStrategy::Lru,
    };
    let ledger = FreezeCacheLedger::new();
    let e4 = ledger.plan_eviction(&bad_policy, 10, 1);
    assert!(matches!(e4, Err(FreezeSpecError::InvalidWatermark { .. })));
    if let Err(err) = e4 {
        assert!(err.to_string().contains("缓存水位配置无效"));
    }

    let e5 = build_incremental_render_plan(
        0,
        &[],
        SliceMergeConfig {
            merge_gap_threshold_samples: 0,
            crossfade_samples: 0,
            preroll_lead_samples: 0,
            full_rebuild_threshold_bps: 8_000,
        },
    );
    assert!(matches!(e5, Err(FreezeSpecError::EmptyTrackDuration)));
    if let Err(err) = e5 {
        assert!(err.to_string().contains("不能为 0"));
    }

    let mut empty_ledger = FreezeCacheLedger::new();
    let e6 = empty_ledger.touch_entry(CacheEntryId(404), 1);
    assert!(matches!(
        e6,
        Err(FreezeSpecError::CacheEntryNotFound(CacheEntryId(404)))
    ));
    if let Err(err) = e6 {
        assert!(err.to_string().contains("未找到编号为 404"));
    }
}
