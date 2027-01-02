use super::{
    CacheBudgetConfig, ChannelLayout, ClipId, EvictionReason, FormantPreservationMode,
    PitchFormantCacheError, PitchFormantCacheKey, PitchFormantLruCache, PitchFormantRenderParams,
    PitchShiftSpec, PlaybackDirection, SampleRateHz, SegmentRange, SourceMediaRevision,
    StretchQualityTier, TimelineClipCandidate, TimelinePlacement,
};

fn build_params(
    revision: u64,
    semitones: i16,
    cents: i16,
    formant: FormantPreservationMode,
    quality: StretchQualityTier,
) -> PitchFormantRenderParams {
    let Ok(pitch_shift) = PitchShiftSpec::new(semitones, cents) else {
        return PitchFormantRenderParams {
            source_revision: SourceMediaRevision(revision),
            pitch_shift: PitchShiftSpec {
                semitones: 0,
                cents: 0,
            },
            formant_mode: formant,
            quality_tier: quality,
            sample_rate: SampleRateHz(48_000),
            channel_layout: ChannelLayout::Stereo,
        };
    };
    PitchFormantRenderParams {
        source_revision: SourceMediaRevision(revision),
        pitch_shift,
        formant_mode: formant,
        quality_tier: quality,
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
    }
}

fn build_key(
    clip_id: u64,
    start: u64,
    count: u64,
    params: &PitchFormantRenderParams,
) -> PitchFormantCacheKey {
    let Ok(segment) = SegmentRange::new(start, count) else {
        return PitchFormantCacheKey {
            clip_id: ClipId(clip_id),
            segment: SegmentRange {
                start_frame: start,
                frame_count: 1,
            },
            param_fingerprint: params.fingerprint(),
        };
    };
    match PitchFormantCacheKey::from_params(ClipId(clip_id), segment, params) {
        Ok(key) => key,
        Err(_) => PitchFormantCacheKey {
            clip_id: ClipId(clip_id),
            segment,
            param_fingerprint: params.fingerprint(),
        },
    }
}

fn build_placement(start: u64, end: u64) -> TimelinePlacement {
    match TimelinePlacement::new(start, end) {
        Ok(placement) => placement,
        Err(_) => TimelinePlacement {
            timeline_start_frame: start,
            timeline_end_frame: start.saturating_add(1),
        },
    }
}

fn default_budget(max_memory_bytes: u64, max_entry_bytes: u64) -> CacheBudgetConfig {
    CacheBudgetConfig {
        max_memory_bytes,
        pinned_reserve_bytes: max_memory_bytes / 4,
        max_entry_bytes,
        playhead_guard_radius_frames: 48_000,
        prefetch_ahead_frames: 240_000,
        max_concurrent_prefetch_jobs: 2,
    }
}

#[test]
fn test_illegal_budget_and_parameter_rejected() {
    let zero_budget = CacheBudgetConfig {
        max_memory_bytes: 0,
        pinned_reserve_bytes: 0,
        max_entry_bytes: 1024,
        playhead_guard_radius_frames: 1024,
        prefetch_ahead_frames: 4096,
        max_concurrent_prefetch_jobs: 2,
    };
    let err_zero = PitchFormantLruCache::new(zero_budget);
    assert!(
        matches!(err_zero, Err(PitchFormantCacheError::InvalidBudget { .. })),
        "零内存预算应当被拦截"
    );
    if let Err(err) = err_zero {
        assert!(
            err.to_string().contains("大于零字节"),
            "非法预算报错文案应当使用简体中文说明原因"
        );
    }

    let reserve_exceeds = CacheBudgetConfig {
        max_memory_bytes: 4096,
        pinned_reserve_bytes: 8192,
        max_entry_bytes: 2048,
        playhead_guard_radius_frames: 1024,
        prefetch_ahead_frames: 4096,
        max_concurrent_prefetch_jobs: 2,
    };
    assert!(
        matches!(
            PitchFormantLruCache::new(reserve_exceeds),
            Err(PitchFormantCacheError::InvalidBudget { .. })
        ),
        "钉住保留配额大于总预算时应当报错"
    );

    let entry_exceeds = CacheBudgetConfig {
        max_memory_bytes: 4096,
        pinned_reserve_bytes: 1024,
        max_entry_bytes: 8192,
        playhead_guard_radius_frames: 1024,
        prefetch_ahead_frames: 4096,
        max_concurrent_prefetch_jobs: 2,
    };
    assert!(
        matches!(
            PitchFormantLruCache::new(entry_exceeds),
            Err(PitchFormantCacheError::InvalidBudget { .. })
        ),
        "单条上限大于总预算时应当报错"
    );

    let zero_concurrency = CacheBudgetConfig {
        max_memory_bytes: 4096,
        pinned_reserve_bytes: 1024,
        max_entry_bytes: 2048,
        playhead_guard_radius_frames: 1024,
        prefetch_ahead_frames: 4096,
        max_concurrent_prefetch_jobs: 0,
    };
    assert!(
        matches!(
            PitchFormantLruCache::new(zero_concurrency),
            Err(PitchFormantCacheError::InvalidBudget { .. })
        ),
        "并发预取数为零时应当被拒绝"
    );

    assert!(
        matches!(
            PitchShiftSpec::new(60, 0),
            Err(PitchFormantCacheError::InvalidParameter { .. })
        ),
        "超出范围的半音变调参数应当报错"
    );
    assert!(
        matches!(
            FormantPreservationMode::CustomShiftCents(3000).validate(),
            Err(PitchFormantCacheError::InvalidParameter { .. })
        ),
        "超出范围的自定义共振峰偏移应当报错"
    );
}

#[test]
fn test_cache_hit_miss_and_telemetry_accuracy() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(16_384, 8_192)) else {
        assert!(false, "合法预算配置不应初始化失败");
        return;
    };

    let params = build_params(
        1,
        2,
        15,
        FormantPreservationMode::VocalAdaptive,
        StretchQualityTier::StudioBalanced,
    );
    let key = build_key(10, 0, 48_000, &params);
    let placement = build_placement(500_000, 548_000);

    assert!(cache.get(&key).is_none(), "首次查询未写入条目应返回未命中");

    let insert_res = cache.insert(key, placement, 4_096, 48_000);
    assert!(insert_res.is_ok(), "预算充足时写入缓存应当成功");

    let hit_first = cache.get(&key);
    assert!(hit_first.is_some(), "写入后首次查询应当命中");
    let first_tick = hit_first.map_or(0, |entry| entry.last_access_tick);

    let hit_second = cache.get(&key);
    assert!(hit_second.is_some(), "二次查询应当继续命中");
    let second_tick = hit_second.map_or(0, |entry| entry.last_access_tick);
    assert!(second_tick > first_tick, "命中访问应当递增逻辑访问时钟");

    let snap = cache.telemetry_snapshot();
    assert_eq!(snap.lookup_hits, 2, "命中计数应精确为 2");
    assert_eq!(snap.lookup_misses, 1, "未命中计数应精确为 1");
    assert_eq!(snap.hit_rate_bps(), 6_666, "命中率万分比应精确为 6666");
    assert_eq!(
        snap.memory_utilization_bps(),
        2_500,
        "内存占用万分比应为 2500"
    );
    assert!(
        snap.diagnostic_summary().contains("离线变调共振峰缓存遥测"),
        "遥测诊断摘要应当包含简体中文前缀"
    );
}

#[test]
fn test_lru_eviction_order_under_memory_budget() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(10_000, 5_000)) else {
        assert!(false, "初始化固定内存缓存失败");
        return;
    };
    cache.set_playhead_frame(0);

    let params = build_params(
        1,
        -3,
        0,
        FormantPreservationMode::StrictSpectralEnvelope,
        StretchQualityTier::StudioBalanced,
    );
    let key_a = build_key(1, 0, 24_000, &params);
    let key_b = build_key(2, 0, 24_000, &params);
    let key_c = build_key(3, 0, 24_000, &params);
    let key_d = build_key(4, 0, 24_000, &params);

    assert!(
        cache
            .insert(key_a, build_placement(200_000, 224_000), 3_000, 24_000)
            .is_ok(),
        "写入条目甲应当成功"
    );
    assert!(
        cache
            .insert(key_b, build_placement(300_000, 324_000), 3_000, 24_000)
            .is_ok(),
        "写入条目乙应当成功"
    );
    assert!(
        cache
            .insert(key_c, build_placement(400_000, 424_000), 3_000, 24_000)
            .is_ok(),
        "写入条目丙应当成功"
    );

    assert!(
        cache.get(&key_a).is_some(),
        "访问条目甲以刷新其最近使用时间"
    );

    let Ok(outcome) = cache.insert(key_d, build_placement(500_000, 524_000), 4_000, 24_000) else {
        assert!(false, "超预算写入条目丁应通过淘汰最久未使用条目成功");
        return;
    };

    assert_eq!(
        outcome.evicted_entries.len(),
        1,
        "应当精确淘汰 1 个最久未访问条目"
    );
    assert_eq!(
        outcome.evicted_entries[0].key, key_b,
        "条目乙最久未访问应当优先被淘汰"
    );
    assert_eq!(
        outcome.evicted_entries[0].reason,
        EvictionReason::LruMemoryPressure,
        "淘汰原因应当记录为内存压力淘汰"
    );
    assert!(cache.contains_key(&key_a), "近期刷新过的条目甲应当保留");
    assert!(!cache.contains_key(&key_b), "条目乙应当已被移除");
    assert!(cache.contains_key(&key_c), "条目丙应当保留");
    assert!(cache.contains_key(&key_d), "新写入条目丁应当存在");

    let snap = cache.telemetry_snapshot();
    assert_eq!(snap.lru_eviction_count, 1, "淘汰次数统计应为 1");
    assert_eq!(snap.lru_evicted_bytes, 3_000, "淘汰字节数统计应为 3000");
    assert_eq!(snap.used_bytes, 10_000, "淘汰后总占用应恰好贴合预算上限");
}

#[test]
fn test_playhead_guard_and_explicit_pin_prevent_eviction() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(10_000, 6_000)) else {
        assert!(false, "初始化缓存失败");
        return;
    };
    cache.set_playhead_frame(100_000);

    let params = build_params(
        2,
        4,
        0,
        FormantPreservationMode::VocalAdaptive,
        StretchQualityTier::MasteringHighPrecision,
    );
    let active_playhead_key = build_key(101, 0, 48_000, &params);
    let explicit_pinned_key = build_key(102, 0, 48_000, &params);
    let distant_unpinned_key = build_key(103, 0, 48_000, &params);
    let incoming_fit_key = build_key(104, 0, 48_000, &params);
    let incoming_overflow_key = build_key(105, 0, 48_000, &params);

    assert!(
        cache
            .insert(
                active_playhead_key,
                build_placement(90_000, 138_000),
                4_000,
                48_000
            )
            .is_ok(),
        "写入播放头所在活跃片段应当成功"
    );
    assert!(
        cache
            .insert(
                explicit_pinned_key,
                build_placement(800_000, 848_000),
                3_000,
                48_000
            )
            .is_ok(),
        "写入显式钉住片段应当成功"
    );
    assert!(
        cache.pin_entry(&explicit_pinned_key).is_ok(),
        "显式钉住条目应当成功"
    );
    assert!(
        cache
            .insert(
                distant_unpinned_key,
                build_placement(900_000, 948_000),
                3_000,
                48_000
            )
            .is_ok(),
        "写入远端未钉住片段应当成功"
    );

    assert!(
        cache.is_entry_protected(&active_playhead_key),
        "播放头保护窗口内的条目应当自动受保护"
    );
    assert!(
        cache.is_entry_protected(&explicit_pinned_key),
        "显式钉住条目应当受保护"
    );
    assert!(
        !cache.is_entry_protected(&distant_unpinned_key),
        "远端未钉住条目不应受保护"
    );

    let Ok(outcome) = cache.insert(
        incoming_fit_key,
        build_placement(1_000_000, 1_048_000),
        3_000,
        48_000,
    ) else {
        assert!(false, "淘汰远端未钉住条目后应当能够写入新条目");
        return;
    };
    assert_eq!(outcome.evicted_entries.len(), 1, "只应淘汰远端未钉住条目");
    assert_eq!(
        outcome.evicted_entries[0].key, distant_unpinned_key,
        "不得误杀更早写入但处于播放头保护区或显式钉住的条目"
    );

    let blocked = cache.insert(
        incoming_overflow_key,
        build_placement(1_100_000, 1_148_000),
        5_000,
        48_000,
    );
    assert!(
        matches!(
            blocked,
            Err(PitchFormantCacheError::BudgetExhaustedByPinned { .. })
        ),
        "当仅剩受保护条目且空间不足时必须拒绝淘汰并返回钉住耗尽错误"
    );
    assert!(
        cache.contains_key(&active_playhead_key) && cache.contains_key(&explicit_pinned_key),
        "拒绝写入后所有受保护条目必须完整保留"
    );

    let snap = cache.telemetry_snapshot();
    assert_eq!(
        snap.pinned_eviction_block_count, 1,
        "钉住防误杀拦截次数应为 1"
    );
    assert_eq!(snap.pinned_entry_count, 2, "当前受保护条目数应为 2");
    assert_eq!(snap.pinned_bytes, 7_000, "当前受保护字节数应为 7000");
}

#[test]
fn test_param_change_precision_invalidation_and_inflight_cancel() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(32_768, 8_192)) else {
        assert!(false, "初始化缓存失败");
        return;
    };
    cache.set_playhead_frame(100_000);

    let params_old = build_params(
        1,
        0,
        0,
        FormantPreservationMode::Bypass,
        StretchQualityTier::DraftRealtime,
    );
    let params_new = build_params(
        1,
        5,
        0,
        FormantPreservationMode::VocalAdaptive,
        StretchQualityTier::MasteringHighPrecision,
    );

    let clip_a_old = build_key(20, 0, 48_000, &params_old);
    let clip_a_new = build_key(20, 0, 48_000, &params_new);
    let clip_a_inflight_old = build_key(20, 48_000, 48_000, &params_old);
    let clip_b_untouched = build_key(21, 0, 48_000, &params_old);

    assert!(
        cache
            .insert(clip_a_old, build_placement(100_000, 148_000), 4_000, 48_000)
            .is_ok(),
        "写入片段甲旧参数条目应当成功"
    );
    assert!(
        cache
            .insert(clip_a_new, build_placement(100_000, 148_000), 4_500, 48_000)
            .is_ok(),
        "写入片段甲新参数条目应当成功"
    );
    assert!(
        cache
            .insert(
                clip_b_untouched,
                build_placement(150_000, 198_000),
                3_500,
                48_000
            )
            .is_ok(),
        "写入片段乙条目应当成功"
    );

    let plan = cache.schedule_prefetch_window(
        PlaybackDirection::Forward,
        &[TimelineClipCandidate {
            key: clip_a_inflight_old,
            placement: build_placement(148_000, 196_000),
            estimated_bytes: 4_000,
        }],
    );
    assert_eq!(
        plan.scheduled_jobs.len(),
        1,
        "应当先登记片段甲旧参数的在途预取任务"
    );

    let report = cache.invalidate_on_param_change(ClipId(20), params_new.fingerprint());
    assert_eq!(
        report.removed_entries, 1,
        "精准失效只应移除片段甲旧参数条目"
    );
    assert_eq!(report.reclaimed_bytes, 4_000, "精准失效回收字节数应为 4000");
    assert_eq!(
        report.cancelled_prefetch_jobs, 1,
        "片段甲旧参数的在途预取任务应当同步取消"
    );
    assert!(!cache.contains_key(&clip_a_old), "片段甲旧参数条目应被清除");
    assert!(
        cache.contains_key(&clip_a_new),
        "片段甲匹配新指纹的条目应保留"
    );
    assert!(
        cache.contains_key(&clip_b_untouched),
        "其他音频片段乙的缓存不得受到波及"
    );
}

#[test]
fn test_prefetch_window_priority_concurrency_and_completion() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(20_000, 6_000)) else {
        assert!(false, "初始化缓存失败");
        return;
    };
    cache.set_playhead_frame(100_000);

    let params = build_params(
        3,
        -2,
        50,
        FormantPreservationMode::VocalAdaptive,
        StretchQualityTier::StudioBalanced,
    );
    let cached_key = build_key(30, 0, 24_000, &params);
    let near_key = build_key(31, 0, 24_000, &params);
    let mid_key = build_key(32, 0, 24_000, &params);
    let far_in_window_key = build_key(33, 0, 24_000, &params);
    let out_of_window_key = build_key(34, 0, 24_000, &params);

    assert!(
        cache
            .insert(cached_key, build_placement(100_000, 124_000), 4_000, 24_000)
            .is_ok(),
        "预置已缓存片段应当成功"
    );

    let candidates = vec![
        TimelineClipCandidate {
            key: far_in_window_key,
            placement: build_placement(300_000, 324_000),
            estimated_bytes: 4_000,
        },
        TimelineClipCandidate {
            key: cached_key,
            placement: build_placement(100_000, 124_000),
            estimated_bytes: 4_000,
        },
        TimelineClipCandidate {
            key: mid_key,
            placement: build_placement(200_000, 224_000),
            estimated_bytes: 4_000,
        },
        TimelineClipCandidate {
            key: near_key,
            placement: build_placement(130_000, 154_000),
            estimated_bytes: 4_000,
        },
        TimelineClipCandidate {
            key: out_of_window_key,
            placement: build_placement(600_000, 624_000),
            estimated_bytes: 4_000,
        },
    ];

    let plan = cache.schedule_prefetch_window(PlaybackDirection::Forward, &candidates);
    assert_eq!(plan.skipped_already_cached, 1, "已缓存片段应当跳过预取");
    assert_eq!(
        plan.scheduled_jobs.len(),
        2,
        "并发上限为 2 时应精确调度 2 个最近任务"
    );
    assert_eq!(
        plan.deferred_by_concurrency, 1,
        "窗口内第 3 个任务应因并发上限延后"
    );
    assert_eq!(
        plan.scheduled_jobs[0].key, near_key,
        "距离播放头最近的片段应排在首位"
    );
    assert_eq!(plan.scheduled_jobs[1].key, mid_key, "次近片段应排在第二位");

    let second_plan = cache.schedule_prefetch_window(PlaybackDirection::Forward, &candidates);
    assert_eq!(
        second_plan.skipped_in_flight, 2,
        "重复调度时在途任务应自动去重跳过"
    );
    assert_eq!(
        second_plan.scheduled_jobs.len(),
        0,
        "并发槽位已满时不应重复派发"
    );

    let complete_res = cache.complete_prefetch_job(near_key, 4_200, 24_000);
    assert!(complete_res.is_ok(), "合法在途预取任务完成后应成功落盘缓存");
    assert!(
        cache.contains_key(&near_key),
        "完成后缓存中应能命中预取条目"
    );

    let snap = cache.telemetry_snapshot();
    assert_eq!(snap.prefetch_scheduled_count, 2, "累计调度预取数应为 2");
    assert_eq!(snap.prefetch_completed_count, 1, "累计完成预取数应为 1");
    assert_eq!(snap.in_flight_prefetch_count, 1, "当前剩余在途预取数应为 1");
}

#[test]
fn test_stale_prefetch_completion_rejected_after_invalidation() {
    let Ok(mut cache) = PitchFormantLruCache::new(default_budget(16_384, 8_192)) else {
        assert!(false, "初始化缓存失败");
        return;
    };
    cache.set_playhead_frame(50_000);

    let params = build_params(
        7,
        3,
        0,
        FormantPreservationMode::CustomShiftCents(-200),
        StretchQualityTier::StudioBalanced,
    );
    let key = build_key(77, 0, 48_000, &params);
    let plan = cache.schedule_prefetch_window(
        PlaybackDirection::Forward,
        &[TimelineClipCandidate {
            key,
            placement: build_placement(60_000, 108_000),
            estimated_bytes: 4_000,
        }],
    );
    assert_eq!(plan.scheduled_jobs.len(), 1, "预取任务应当调度成功");

    let report = cache.invalidate_clip(ClipId(77));
    assert_eq!(
        report.cancelled_prefetch_jobs, 1,
        "整片段失效时应取消在途预取任务"
    );

    let stale_res = cache.complete_prefetch_job(key, 4_000, 48_000);
    assert!(
        matches!(
            stale_res,
            Err(PitchFormantCacheError::StaleOrUnknownPrefetchJob { .. })
        ),
        "已取消的过期预取任务回写必须被拒绝，防止脏数据污染缓存"
    );
    assert!(
        !cache.contains_key(&key),
        "被拒绝的过期预取结果不得写入缓存"
    );
}

#[test]
fn test_pitch_and_formant_fingerprint_canonical_uniqueness() {
    let Ok(pitch_a) = PitchShiftSpec::new(1, 0) else {
        assert!(false, "构造变调参数失败");
        return;
    };
    let Ok(pitch_b) = PitchShiftSpec::from_total_cents(100) else {
        assert!(false, "按总音分构造变调参数失败");
        return;
    };
    assert_eq!(pitch_a, pitch_b, "等价半音与总音分应规范化为一致结构");

    let base = PitchFormantRenderParams {
        source_revision: SourceMediaRevision(10),
        pitch_shift: pitch_a,
        formant_mode: FormantPreservationMode::VocalAdaptive,
        quality_tier: StretchQualityTier::StudioBalanced,
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
    };
    let same = PitchFormantRenderParams {
        pitch_shift: pitch_b,
        ..base
    };
    let diff_formant = PitchFormantRenderParams {
        formant_mode: FormantPreservationMode::StrictSpectralEnvelope,
        ..base
    };
    let diff_revision = PitchFormantRenderParams {
        source_revision: SourceMediaRevision(11),
        ..base
    };

    assert_eq!(
        base.fingerprint(),
        same.fingerprint(),
        "规范化等价参数必须产出确定性相同指纹"
    );
    assert_ne!(
        base.fingerprint(),
        diff_formant.fingerprint(),
        "共振峰保持模式变化必须产出不同缓存指纹"
    );
    assert_ne!(
        base.fingerprint(),
        diff_revision.fingerprint(),
        "源音频素材版本变化必须产出不同缓存指纹"
    );
}
