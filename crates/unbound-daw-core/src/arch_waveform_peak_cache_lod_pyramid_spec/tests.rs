use super::*;

fn make_sine_pcm(len: usize, freq_hz: f32, sample_rate_hz: f32, amp: f32) -> Vec<f32> {
    (0..len)
        .map(|i| (2.0 * std::f32::consts::PI * freq_hz * (i as f32) / sample_rate_hz).sin() * amp)
        .collect()
}

fn make_fingerprint(
    path: &str,
    size: u64,
    mtime: u64,
    header_hash: u64,
    full_hash: Option<u64>,
    total_frames: u64,
) -> SourceFileFingerprint {
    SourceFileFingerprint {
        canonical_path: path.to_string(),
        file_size_bytes: size,
        modified_unix_ms: mtime,
        header_hash_fnv64: header_hash,
        full_content_hash_fnv64: full_hash,
        sample_rate_hz: 48_000,
        channel_count: 2,
        total_frames,
    }
}

#[test]
fn test_peak_bucket_energy_preserving_merge_and_quantization() {
    let left = PeakBucket::from_samples(&[-0.5_f32, 0.25, 0.9995, f32::NAN], 0.999);
    let right = PeakBucket::from_samples(&[-0.8_f32, 0.4], 0.999);
    let (Ok(left), Ok(right)) = (left, right) else {
        assert!(false, "构建峰值桶失败");
        return;
    };
    assert_eq!(left.clipped_samples, 1);
    assert_eq!(left.nan_sanitized_count, 1);
    assert!((left.abs_peak() - 0.9995).abs() < 1.0e-5);

    let merged = PeakBucket::merge_pair(&left, &right);
    assert_eq!(merged.sample_count, 6);
    let exact_rms = ((left.sum_squares + right.sum_squares) / 6.0).sqrt() as f32;
    assert!((merged.rms - exact_rms).abs() < 1.0e-6);
    assert_eq!(PeakBucket::merge_slice(&[left, right]), Ok(merged));
    assert_eq!(
        PeakBucket::merge_slice(&[]),
        Err(PeakCacheError::EmptyBucketReduction)
    );
}

#[test]
fn test_pyramid_2k_levels_enclosure_and_multichannel_mixdown() {
    let config = PyramidSpecConfig {
        base_samples_per_bucket: 64,
        max_lod_levels: 8,
        chunk_buckets_l0: 32,
        ..PyramidSpecConfig::default()
    };
    assert!(config.validate().is_ok());
    assert_eq!(default_schema_version(), 4);
    assert_eq!(config.samples_per_l0_chunk(), 2048);

    let ch0 = make_sine_pcm(4096, 440.0, 48_000.0, 0.75);
    let ch1 = make_sine_pcm(4096, 880.0, 48_000.0, 0.50);
    let Ok(multi) = MultiChannelPeakPyramid::build_from_planar(48_000, &[&ch0, &ch1], &config)
    else {
        assert!(false, "多声道金字塔构建失败");
        return;
    };
    assert_eq!(
        multi.total_disk_bytes(),
        config.estimate_disk_bytes(4096, 2)
    );

    let Ok(left) = multi.channel(0) else {
        assert!(false, "获取左声道失败");
        return;
    };
    assert_eq!(left.highest_level(), 6);
    assert!(left.verify_enclosure_invariants().is_empty());
    assert_eq!(left.query_bucket_range(0, 128, 384).map(|s| s.len()), Ok(4));
    assert!(matches!(
        multi.channel(5),
        Err(PeakCacheError::ChannelOutOfRange(_, _))
    ));
}

#[test]
fn test_zoom_density_lod_selection_and_hysteresis() {
    let config = PyramidSpecConfig {
        base_samples_per_bucket: 64,
        max_lod_levels: 10,
        ..PyramidSpecConfig::default()
    };
    let mapper = LodZoomMapper;

    let raw_q = ViewportZoomQuery {
        viewport_width_px: 1000,
        device_pixel_ratio: 2.0,
        visible_start_frame: 0,
        visible_end_frame: 10_000,
        oversample_factor: 1.0,
        hysteresis_margin: 0.15,
        previous_lod: None,
    };
    let Ok(raw_dec) = mapper.select_lod(&config, 1_000_000, &raw_q) else {
        assert!(false, "原始采样映射失败");
        return;
    };
    assert_eq!(raw_dec.mode, LodRenderMode::RawSamples);
    assert_eq!(raw_dec.estimated_draw_columns, 2000);

    let mid_q = ViewportZoomQuery {
        viewport_width_px: 1000,
        device_pixel_ratio: 1.0,
        visible_start_frame: 0,
        visible_end_frame: 256_000,
        oversample_factor: 1.0,
        hysteresis_margin: 0.15,
        previous_lod: None,
    };
    let Ok(mid_dec) = mapper.select_lod(&config, 1_000_000, &mid_q) else {
        assert!(false, "中倍率映射失败");
        return;
    };
    assert_eq!(mid_dec.selected_level, 2);

    let held_q = ViewportZoomQuery {
        visible_end_frame: 530_000,
        previous_lod: Some(2),
        ..mid_q.clone()
    };
    let Ok(held_dec) = mapper.select_lod(&config, 1_000_000, &held_q) else {
        assert!(false, "迟滞保持测试失败");
        return;
    };
    assert_eq!(held_dec.selected_level, 2);
    assert!(held_dec.hysteresis_retained);

    let bad_vp = ViewportZoomQuery {
        viewport_width_px: 0,
        ..mid_q
    };
    assert!(matches!(
        mapper.select_lod(&config, 1_000_000, &bad_vp),
        Err(PeakCacheError::InvalidViewport(_))
    ));
}

#[test]
fn test_async_chunk_scheduler_priority_retry_and_cancel() {
    let config = PyramidSpecConfig {
        base_samples_per_bucket: 64,
        chunk_buckets_l0: 16,
        ..PyramidSpecConfig::default()
    };
    let mut scheduler = AsyncChunkIndexScheduler::new(2, 2);
    assert_eq!(
        scheduler.register_asset_chunks("stem_vocal", 4096, &config),
        Ok(4)
    );
    assert!(
        scheduler
            .reprioritize_for_viewport("stem_vocal", 2048, 3072, 1024)
            .is_ok()
    );

    let batch = scheduler.dispatch_next_batch(100);
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].chunk_index, 2);
    assert_eq!(batch[0].priority, ChunkPriority::ViewportVisible);
    assert_eq!(batch[1].chunk_index, 3);
    assert_eq!(batch[1].priority, ChunkPriority::PlayheadLookahead);

    assert!(
        scheduler
            .mark_building("stem_vocal", batch[0].chunk_index, batch[0].worker_id)
            .is_ok()
    );
    assert!(
        scheduler
            .complete_chunk("stem_vocal", batch[0].chunk_index, batch[0].worker_id, 150)
            .is_ok()
    );
    assert_eq!(
        scheduler.fail_chunk(
            "stem_vocal",
            batch[1].chunk_index,
            batch[1].worker_id,
            "磁盘读取超时".to_string()
        ),
        Ok(ChunkBuildState::Pending)
    );

    let retry_batch = scheduler.dispatch_next_batch(200);
    if let Some(task) = retry_batch.iter().find(|t| t.chunk_index == 3) {
        assert_eq!(
            scheduler.fail_chunk(
                "stem_vocal",
                3,
                task.worker_id,
                "磁盘校验持续失败".to_string()
            ),
            Ok(ChunkBuildState::Failed)
        );
    } else {
        assert!(false, "分块 3 未被重新派发");
    }

    let Ok(progress) = scheduler.progress_snapshot("stem_vocal") else {
        assert!(false, "进度快照获取失败");
        return;
    };
    assert!(progress.viewport_ready && progress.ready_chunks == 1 && progress.failed_chunks == 1);
    assert!(scheduler.cancel_asset("stem_vocal") >= 2);
    assert_eq!(scheduler.active_worker_count(), 0);
}

#[test]
fn test_source_invalidation_policies_and_hash_probes() {
    let probe = compute_probe_hash(b"RIFFWAVE", b"MID_DATA", b"TAIL_END", 4096);
    let full = compute_fnv1a_64(b"FULL_AUDIO_CONTENT_V1");
    let fp_v1 = make_fingerprint("/audio/kick.wav", 4096, 1_000, probe, Some(full), 4096);
    let record = CacheEntryRecord {
        asset_key: "kick".to_string(),
        fingerprint: fp_v1.clone(),
        schema_version: default_schema_version(),
        disk_bytes: 512,
        created_at_ms: 100,
        last_accessed_ms: 100,
        access_sequence: 1,
        hit_count: 0,
        pin_count: 0,
        is_dirty_rebuilding: false,
    };
    let eval = InvalidationEvaluator;

    assert_eq!(
        eval.evaluate(
            None,
            &fp_v1,
            default_schema_version(),
            InvalidationPolicy::MetadataPlusHeaderProbe
        )
        .verdict,
        InvalidationVerdict::MissingCacheEntry
    );
    let touched = SourceFileFingerprint {
        modified_unix_ms: 2_000,
        ..fp_v1.clone()
    };
    assert_eq!(
        eval.evaluate(
            Some(&record),
            &touched,
            default_schema_version(),
            InvalidationPolicy::FastMetadataOnly
        )
        .verdict,
        InvalidationVerdict::StaleMtimeChanged
    );
    assert_eq!(
        eval.evaluate(
            Some(&record),
            &touched,
            default_schema_version(),
            InvalidationPolicy::MetadataPlusHeaderProbe
        )
        .verdict,
        InvalidationVerdict::ValidHitMetadataRefreshed
    );
    assert_eq!(
        eval.evaluate(
            Some(&record),
            &touched,
            default_schema_version(),
            InvalidationPolicy::StrictFullContentHash
        )
        .verdict,
        InvalidationVerdict::ValidHitMetadataRefreshed
    );
    let mutated = SourceFileFingerprint {
        full_content_hash_fnv64: Some(compute_fnv1a_64(b"FULL_AUDIO_CONTENT_V2")),
        ..fp_v1.clone()
    };
    assert_eq!(
        eval.evaluate(
            Some(&record),
            &mutated,
            default_schema_version(),
            InvalidationPolicy::StrictFullContentHash
        )
        .verdict,
        InvalidationVerdict::StaleFullHashMismatch
    );
    assert_eq!(
        eval.evaluate(
            Some(&record),
            &fp_v1,
            default_schema_version() + 1,
            InvalidationPolicy::FastMetadataOnly
        )
        .verdict,
        InvalidationVerdict::StaleSchemaVersionMismatch
    );
}

#[test]
fn test_lru_disk_budget_eviction_state_machine_and_pinning() {
    let budget = DiskBudgetConfig {
        hard_limit_bytes: 2000,
        soft_watermark_bytes: 1600,
        target_reclaim_bytes: 1000,
        max_entries: 4,
        min_entry_age_ms: 500,
        cooldown_window_ms: 300,
    };
    let Ok(mut machine) = DiskBudgetEvictionMachine::new(budget) else {
        assert!(false, "预算状态机初始化失败");
        return;
    };
    let fp = make_fingerprint("/audio/a.wav", 1024, 10, 1, None, 1024);
    machine.upsert_entry("a", fp.clone(), 4, 600, 100, false);
    machine.upsert_entry("b", fp.clone(), 4, 600, 200, false);
    machine.upsert_entry("c", fp.clone(), 4, 600, 300, false);
    assert!(machine.pin("a").is_ok());

    let Ok(soft_rep) = machine.evaluate_and_reclaim(1_000) else {
        assert!(false, "软水位回收失败");
        return;
    };
    assert_eq!(
        soft_rep.evicted_keys,
        vec!["b".to_string(), "c".to_string()]
    );
    assert_eq!(soft_rep.remaining_bytes, 600);
    assert_eq!(soft_rep.phase_after, EvictionPhase::Cooldown);

    machine.upsert_entry("d", fp.clone(), 4, 1200, 1_100, false);
    let Ok(cd_rep) = machine.evaluate_and_reclaim(1_150) else {
        assert!(false, "冷却期评估失败");
        return;
    };
    assert!(cd_rep.evicted_keys.is_empty());

    machine.upsert_entry("e", fp, 4, 800, 1_160, false);
    assert!(machine.pin("d").is_ok() && machine.pin("e").is_ok());
    assert!(matches!(
        machine.evaluate_and_reclaim(1_170),
        Err(PeakCacheError::BudgetExhaustedAllPinned(_, _, 3))
    ));
    assert_eq!(machine.phase(), EvictionPhase::BlockedAllPinned);

    assert!(machine.unpin("d").is_ok() && machine.unpin("e").is_ok());
    let Ok(em_rep) = machine.evaluate_and_reclaim(1_180) else {
        assert!(false, "解除固定后紧急回收失败");
        return;
    };
    assert!(em_rep.remaining_bytes <= 1000 && machine.audit_invariants().is_valid);
    assert!(machine.remove_entry("a").is_some());
    assert_eq!(machine.entry_count(), 0);
}

#[test]
fn test_end_to_end_spec_engine_probe_build_viewport_and_audit() {
    let pyramid_cfg = PyramidSpecConfig {
        base_samples_per_bucket: 64,
        max_lod_levels: 8,
        chunk_buckets_l0: 16,
        ..PyramidSpecConfig::default()
    };
    let budget_cfg = DiskBudgetConfig {
        hard_limit_bytes: 8000,
        soft_watermark_bytes: 7000,
        target_reclaim_bytes: 4000,
        max_entries: 8,
        min_entry_age_ms: 100,
        cooldown_window_ms: 100,
    };
    let Ok(mut engine) = WaveformPeakCacheSpecEngine::new(
        pyramid_cfg,
        budget_cfg,
        InvalidationPolicy::MetadataPlusHeaderProbe,
        2,
        2,
    ) else {
        assert!(false, "协调引擎初始化失败");
        return;
    };

    let ch0 = make_sine_pcm(4096, 220.0, 48_000.0, 0.8);
    let ch1 = make_sine_pcm(4096, 330.0, 48_000.0, 0.6);
    let fp_a = make_fingerprint("/proj/bass.wav", 32768, 1_000, 0x1111, None, 4096);
    let Ok(probe_a) = engine.on_source_probe("bass", fp_a.clone(), 100) else {
        assert!(false, "探测 bass 失败");
        return;
    };
    assert!(probe_a.invalidation.requires_rebuild && probe_a.scheduled_chunks == 4);

    let Ok(commit_a) = engine.commit_built_pyramid("bass", fp_a.clone(), &[&ch0, &ch1], 200) else {
        assert!(false, "提交 bass 失败");
        return;
    };
    assert!(commit_a.evicted_keys.is_empty());

    let query = ViewportZoomQuery {
        viewport_width_px: 32,
        device_pixel_ratio: 1.0,
        visible_start_frame: 0,
        visible_end_frame: 4096,
        oversample_factor: 1.0,
        hysteresis_margin: 0.1,
        previous_lod: None,
    };
    let Ok(vp_res) = engine.query_viewport("bass", 0, &query, 1024, 16, 300) else {
        assert!(false, "视口查询失败");
        return;
    };
    assert_eq!(vp_res.rendered_columns.len(), 16);

    let fp_a_touched = SourceFileFingerprint {
        modified_unix_ms: 2_000,
        ..fp_a
    };
    let Ok(probe_hit) = engine.on_source_probe("bass", fp_a_touched, 400) else {
        assert!(false, "二次探测失败");
        return;
    };
    assert_eq!(
        probe_hit.invalidation.verdict,
        InvalidationVerdict::ValidHitMetadataRefreshed
    );

    let fp_b = make_fingerprint("/proj/drums.wav", 32768, 1_500, 0x2222, None, 4096);
    assert!(
        engine
            .commit_built_pyramid("drums", fp_b, &[&ch0, &ch1], 500)
            .is_ok()
    );
    let fp_c = make_fingerprint("/proj/lead.wav", 32768, 1_600, 0x3333, None, 4096);
    let Ok(commit_c) = engine.commit_built_pyramid("lead", fp_c, &[&ch0, &ch1], 700) else {
        assert!(false, "提交 lead 失败");
        return;
    };
    assert!(commit_c.evicted_keys.contains(&"bass".to_string()));
    assert!(engine.evicted_asset_archive.contains("bass"));

    let audit = engine.eviction.audit_invariants();
    assert!(audit.is_valid);
    assert_eq!(engine.pyramid_config.base_samples_per_bucket, 64);
    assert_eq!(engine.scheduler.active_worker_count(), 0);
    assert!(engine.eviction.used_bytes() <= 8000);
    assert!(engine.eviction.pin("lead").is_ok());
}

#[test]
fn test_error_display_messages_are_chinese_and_config_validation() {
    let bad_cfgs = [
        PyramidSpecConfig {
            base_samples_per_bucket: 50,
            ..PyramidSpecConfig::default()
        },
        PyramidSpecConfig {
            max_lod_levels: 0,
            ..PyramidSpecConfig::default()
        },
        PyramidSpecConfig {
            chunk_buckets_l0: 10,
            ..PyramidSpecConfig::default()
        },
        PyramidSpecConfig {
            clip_threshold: 0.0,
            ..PyramidSpecConfig::default()
        },
        PyramidSpecConfig {
            bytes_per_bucket_disk: 0,
            ..PyramidSpecConfig::default()
        },
    ];
    for cfg in &bad_cfgs {
        if let Err(err) = cfg.validate() {
            assert!(
                err.to_string()
                    .chars()
                    .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
            );
        } else {
            assert!(false, "非法配置不应通过校验");
        }
    }
    let bad_budget = DiskBudgetConfig {
        hard_limit_bytes: 1000,
        soft_watermark_bytes: 1200,
        target_reclaim_bytes: 800,
        max_entries: 10,
        min_entry_age_ms: 0,
        cooldown_window_ms: 0,
    };
    assert!(matches!(
        bad_budget.validate(),
        Err(PeakCacheError::InvalidBudgetBounds(_, _, _))
    ));

    let errors = [
        PeakCacheError::InvalidAudioGeometry(0, 0),
        PeakCacheError::LodLevelOutOfRange(20, 12),
        PeakCacheError::ChunkNotFound("k".to_string(), 9),
        PeakCacheError::InvalidChunkTransition(
            "k".to_string(),
            1,
            ChunkBuildState::Pending,
            ChunkBuildState::Ready,
        ),
        PeakCacheError::WorkerMismatch("k".to_string(), 1, Some(1), 2),
        PeakCacheError::UnpinUnderflow("k".to_string()),
    ];
    for err in &errors {
        assert!(
            err.to_string()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
