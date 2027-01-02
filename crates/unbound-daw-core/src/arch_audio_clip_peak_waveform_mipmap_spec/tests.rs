use super::*;

fn sample_fingerprint(
    clip_id: &str,
    total_frames: u64,
    content_hash: u64,
) -> SourceFileFingerprint {
    SourceFileFingerprint {
        clip_id: clip_id.to_string(),
        canonical_path: format!("/studio/media/{}.wav", clip_id),
        file_size_bytes: total_frames * 4 + 44,
        modified_epoch_secs: 1_735_000_000,
        modified_subsec_nanos: 0,
        sample_rate_hz: 48_000,
        channel_count: 2,
        total_frames,
        content_fnv1a64: content_hash,
        header_fnv1a64: compute_fnv1a64(b"RIFF_WAVE_48K_2CH"),
    }
}

fn synthetic_sine_samples(len: usize, amplitude: f32, freq_ratio: f32) -> Vec<f32> {
    (0..len)
        .map(|i| amplitude * ((i as f32) * freq_ratio).sin())
        .collect()
}

#[test]
fn lod_level_hierarchy_and_bucket_counts_are_exact() {
    let levels = MipmapLodLevel::all_levels();
    assert_eq!(levels.len(), 5);
    assert_eq!(levels[0].samples_per_bucket(), 64);
    assert_eq!(levels[1].samples_per_bucket(), 256);
    assert_eq!(levels[2].samples_per_bucket(), 1024);
    assert_eq!(levels[3].samples_per_bucket(), 4096);
    assert_eq!(levels[4].samples_per_bucket(), 16384);

    for idx in 0..4 {
        assert_eq!(levels[idx].coarser(), Some(levels[idx + 1]));
        assert_eq!(levels[idx + 1].finer(), Some(levels[idx]));
        assert_eq!(levels[idx + 1].downsample_factor_from(levels[idx]), Some(4));
        assert_eq!(
            1u32 << levels[idx].shift_bits(),
            levels[idx].samples_per_bucket()
        );
    }
    assert_eq!(levels[0].finer(), None);
    assert_eq!(levels[4].coarser(), None);
    assert_eq!(
        MipmapLodLevel::L4Samples16384.downsample_factor_from(MipmapLodLevel::L0Samples64),
        Some(256)
    );
    assert_eq!(
        MipmapLodLevel::L0Samples64.downsample_factor_from(MipmapLodLevel::L1Samples256),
        None
    );

    assert_eq!(MipmapLodLevel::L0Samples64.bucket_count_for_frames(0), 0);
    assert_eq!(MipmapLodLevel::L0Samples64.bucket_count_for_frames(64), 1);
    assert_eq!(MipmapLodLevel::L0Samples64.bucket_count_for_frames(65), 2);
    assert_eq!(
        MipmapLodLevel::L4Samples16384.bucket_count_for_frames(20_000),
        2
    );
}

#[test]
fn peak_rms_bucket_weighted_merge_matches_direct_pcm() {
    let mut pcm = Vec::new();
    for i in 0..300 {
        let v = if i < 128 {
            0.5
        } else if i < 256 {
            -0.25
        } else {
            0.8
        };
        pcm.push(v);
    }
    let direct = match PeakRmsBucket::from_pcm_slice(0, &pcm) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "直接构建峰值桶不应失败：{}", e);
            return;
        }
    };

    let mut sub_buckets = Vec::new();
    for chunk in pcm.chunks(64) {
        match PeakRmsBucket::from_pcm_slice(0, chunk) {
            Ok(b) => sub_buckets.push(b),
            Err(e) => {
                assert!(false, "子桶构建不应失败：{}", e);
                return;
            }
        }
    }
    let merged = match PeakRmsBucket::merge_buckets(&sub_buckets) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "合并峰值桶不应失败：{}", e);
            return;
        }
    };

    assert!((direct.min_peak - merged.min_peak).abs() < 1.0e-6);
    assert!((direct.max_peak - merged.max_peak).abs() < 1.0e-6);
    assert!((direct.rms - merged.rms).abs() < 1.0e-5);
    assert_eq!(direct.sample_count, 300);
    assert_eq!(merged.sample_count, 300);
    assert!((merged.peak_abs() - 0.8).abs() < 1.0e-6);
    assert!((merged.peak_to_peak() - 1.05).abs() < 1.0e-6);
    assert!(merged.crest_factor_db() > 0.0);
}

#[test]
fn non_finite_pcm_samples_are_rejected_with_chinese_error() {
    let bad_samples = [0.1f32, f32::NAN, -0.2];
    let err = match PeakRmsBucket::from_pcm_slice(1, &bad_samples) {
        Ok(_) => {
            assert!(false, "包含 NaN 的采样必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        PeakMipmapError::NonFiniteSample {
            channel: 1,
            sample_index: 1
        }
    );
    let msg = err.to_string();
    assert!(msg.contains("非有限采样值"));
    assert!(msg.contains("声道 1"));
}

#[test]
fn pyramid_build_cascades_all_five_levels_and_preserves_energy() {
    let frames = 20_000usize;
    let left = synthetic_sine_samples(frames, 0.9, 0.02);
    let right = synthetic_sine_samples(frames, 0.45, 0.05);
    let pyramid = match ClipPeakMipmapPyramid::build_from_planar_f32(
        "clip-drums-01",
        48_000,
        &[&left, &right],
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "构建多级金字塔不应失败：{}", e);
            return;
        }
    };

    assert_eq!(pyramid.channel_count(), 2);
    assert_eq!(pyramid.total_frames(), 20_000);
    assert_eq!(pyramid.level_mask(), MipmapLodLevel::full_level_mask());

    let counts = pyramid.bucket_count_by_level();
    assert_eq!(counts.get(&MipmapLodLevel::L0Samples64), Some(&313));
    assert_eq!(counts.get(&MipmapLodLevel::L1Samples256), Some(&79));
    assert_eq!(counts.get(&MipmapLodLevel::L2Samples1024), Some(&20));
    assert_eq!(counts.get(&MipmapLodLevel::L3Samples4096), Some(&5));
    assert_eq!(counts.get(&MipmapLodLevel::L4Samples16384), Some(&2));

    let l0_summary = match pyramid
        .layer(MipmapLodLevel::L0Samples64, 0)
        .and_then(|l| l.aggregate_summary().ok())
    {
        Some(s) => s,
        None => {
            assert!(false, "L0 层汇总缺失");
            return;
        }
    };
    let l4_summary = match pyramid
        .layer(MipmapLodLevel::L4Samples16384, 0)
        .and_then(|l| l.aggregate_summary().ok())
    {
        Some(s) => s,
        None => {
            assert!(false, "L4 层汇总缺失");
            return;
        }
    };
    assert!((l0_summary.min_peak - l4_summary.min_peak).abs() < 1.0e-6);
    assert!((l0_summary.max_peak - l4_summary.max_peak).abs() < 1.0e-6);
    assert!((l0_summary.rms - l4_summary.rms).abs() < 1.0e-4);
}

#[test]
fn interleaved_build_matches_planar_build_digest() {
    let frames = 1024usize;
    let left = synthetic_sine_samples(frames, 0.7, 0.03);
    let right = synthetic_sine_samples(frames, 0.3, 0.07);
    let mut interleaved = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        interleaved.push(left[i]);
        interleaved.push(right[i]);
    }
    let planar_pyr =
        match ClipPeakMipmapPyramid::build_from_planar_f32("clip-stereo", 44_100, &[&left, &right])
        {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "分轨构建失败：{}", e);
                return;
            }
        };
    let inter_pyr = match ClipPeakMipmapPyramid::build_from_interleaved_f32(
        "clip-stereo",
        44_100,
        2,
        &interleaved,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "交错构建失败：{}", e);
            return;
        }
    };
    assert_eq!(planar_pyr.digest_fnv1a64(), inter_pyr.digest_fnv1a64());
}

#[test]
fn disk_cache_validation_detects_valid_stale_and_corrupted_states() {
    let left = synthetic_sine_samples(4096, 0.8, 0.01);
    let right = synthetic_sine_samples(4096, 0.6, 0.02);
    let pyramid = match ClipPeakMipmapPyramid::build_from_planar_f32(
        "clip-vocal",
        48_000,
        &[&left, &right],
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "构建失败：{}", e);
            return;
        }
    };
    let fp = sample_fingerprint("clip-vocal", 4096, 0x1122_3344_5566_7788);
    let header = match DiskCacheHeader::from_pyramid(fp.clone(), &pyramid, 1_735_000_100) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "缓存头构建失败：{}", e);
            return;
        }
    };
    let policy = CacheValidationPolicy::default();

    let ok_report = match validate_disk_cache_header(
        &header,
        &fp,
        header.payload_fnv1a64,
        1_735_000_200,
        &policy,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "校验不应报错：{}", e);
            return;
        }
    };
    assert_eq!(ok_report.status, CacheStatus::Valid);
    assert_eq!(ok_report.reusable_levels.len(), 5);
    assert_eq!(ok_report.estimated_rebuild_frames, 0);

    let mut mutated_fp = fp.clone();
    mutated_fp.modified_epoch_secs += 30;
    mutated_fp.content_fnv1a64 ^= 0xFF;
    let stale_report = match validate_disk_cache_header(
        &header,
        &mutated_fp,
        header.payload_fnv1a64,
        1_735_000_200,
        &policy,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "过期校验不应报错：{}", e);
            return;
        }
    };
    assert_eq!(stale_report.status, CacheStatus::Stale);
    assert!(
        stale_report
            .reasons
            .contains(&CacheInvalidationReason::ContentHashChanged)
    );
    assert_eq!(stale_report.estimated_rebuild_frames, 4096);

    let corrupt_report = match validate_disk_cache_header(
        &header,
        &fp,
        header.payload_fnv1a64 ^ 1,
        1_735_000_200,
        &policy,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "损坏校验不应报错：{}", e);
            return;
        }
    };
    assert_eq!(corrupt_report.status, CacheStatus::Corrupted);
    assert!(
        corrupt_report
            .reasons
            .iter()
            .any(|r| matches!(r, CacheInvalidationReason::PayloadChecksumCorrupted { .. }))
    );
}

#[test]
fn disk_cache_store_enforces_lru_eviction_budget() {
    let left = synthetic_sine_samples(2048, 0.5, 0.04);
    let right = synthetic_sine_samples(2048, 0.5, 0.04);
    let p1 = match ClipPeakMipmapPyramid::build_from_planar_f32("clip-a", 48_000, &[&left, &right])
    {
        Ok(p) => p,
        Err(_) => return,
    };
    let single_bytes = p1.estimated_serialized_bytes();
    let mut store =
        match DiskCacheStoreSpec::new(single_bytes * 2, CacheValidationPolicy::default()) {
            Ok(s) => s,
            Err(_) => return,
        };

    for (idx, name) in ["clip-a", "clip-b", "clip-c"].iter().enumerate() {
        let p = match ClipPeakMipmapPyramid::build_from_planar_f32(*name, 48_000, &[&left, &right])
        {
            Ok(p) => p,
            Err(_) => return,
        };
        let fp = sample_fingerprint(name, 2048, 100 + idx as u64);
        let h = match DiskCacheHeader::from_pyramid(fp, &p, 1_735_000_100) {
            Ok(h) => h,
            Err(_) => return,
        };
        let digest = h.payload_fnv1a64;
        let evicted = match store.put_entry(h, digest, (idx as u64) + 1) {
            Ok(e) => e,
            Err(_) => return,
        };
        if idx == 2 {
            assert_eq!(evicted, vec!["clip-a".to_string()]);
        }
    }
    assert!(store.entry("clip-a").is_none());
    assert!(store.entry("clip-b").is_some());
    assert!(store.entry("clip-c").is_some());
    assert_eq!(store.telemetry().evicted_count, 1);
}

#[test]
fn viewport_lod_selection_covers_raw_pcm_all_levels_hysteresis_and_fallback() {
    let all: BTreeSet<MipmapLodLevel> = MipmapLodLevel::all_levels().into_iter().collect();
    let policy = ViewportLodPolicy::default();

    let raw_query = ViewportQuery {
        viewport_start_frame: 0,
        viewport_end_frame: 40_000,
        viewport_width_px: 1000,
        device_pixel_ratio: 1.0,
        previous_level: None,
    };
    let raw_sel = match select_viewport_lod(&raw_query, &policy, &all) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(raw_sel.selected_mode, WaveformRenderMode::RawPcmDirect);

    let l2_query = ViewportQuery {
        viewport_start_frame: 0,
        viewport_end_frame: 2_000_000,
        viewport_width_px: 1000,
        device_pixel_ratio: 1.0,
        previous_level: None,
    };
    let l2_sel = match select_viewport_lod(&l2_query, &policy, &all) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(
        l2_sel.selected_mode,
        WaveformRenderMode::MipmapLod(MipmapLodLevel::L2Samples1024)
    );

    let hidpi_query = ViewportQuery {
        viewport_start_frame: 0,
        viewport_end_frame: 2_000_000,
        viewport_width_px: 1000,
        device_pixel_ratio: 2.0,
        previous_level: None,
    };
    let hidpi_sel = match select_viewport_lod(&hidpi_query, &policy, &all) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(
        hidpi_sel.selected_mode,
        WaveformRenderMode::MipmapLod(MipmapLodLevel::L1Samples256)
    );

    let hyst_query = ViewportQuery {
        viewport_start_frame: 0,
        viewport_end_frame: 950_000,
        viewport_width_px: 1000,
        device_pixel_ratio: 1.0,
        previous_level: Some(MipmapLodLevel::L2Samples1024),
    };
    let hyst_sel = match select_viewport_lod(&hyst_query, &policy, &all) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(hyst_sel.used_hysteresis);
    assert_eq!(
        hyst_sel.selected_mode,
        WaveformRenderMode::MipmapLod(MipmapLodLevel::L2Samples1024)
    );

    let mut partial = BTreeSet::new();
    partial.insert(MipmapLodLevel::L0Samples64);
    partial.insert(MipmapLodLevel::L4Samples16384);
    let fallback_sel = match select_viewport_lod(&l2_query, &policy, &partial) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(fallback_sel.used_fallback);
    assert_eq!(
        fallback_sel.selected_mode,
        WaveformRenderMode::MipmapLod(MipmapLodLevel::L0Samples64)
    );
}

#[test]
fn scheduler_throttles_during_playback_and_honors_priority_promotion() {
    let config = ThrottleBudgetConfig {
        slice_frames: 65_536,
        max_concurrent_jobs: 4,
        max_frames_per_tick: 262_144,
        max_io_bytes_per_tick: 2 * 1024 * 1024,
        io_bytes_per_frame_estimate: 8,
        playback_active_budget_scale: 0.25,
        max_retries: 1,
    };
    let mut scheduler = match AsyncSliceBuildScheduler::new(config) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "调度器初始化失败：{}", e);
            return;
        }
    };

    let bg_ids =
        match scheduler.enqueue_clip_build("clip-bg", 262_144, BuildPriority::BackgroundProject, 1)
        {
            Ok(ids) => ids,
            Err(_) => return,
        };
    let fg_ids = match scheduler.enqueue_clip_build(
        "clip-visible",
        131_072,
        BuildPriority::SelectedTrack,
        2,
    ) {
        Ok(ids) => ids,
        Err(_) => return,
    };
    assert_eq!(bg_ids.len(), 4);
    assert_eq!(fg_ids.len(), 2);

    let promoted =
        scheduler.promote_clip_priority("clip-visible", BuildPriority::VisibleViewportUrgent);
    assert_eq!(promoted, 2);

    let playback_batch = scheduler.dispatch_next_batch(10, true);
    assert_eq!(playback_batch.dispatched_task_ids.len(), 1);
    assert_eq!(playback_batch.dispatched_task_ids[0], fg_ids[0]);
    assert!(playback_batch.throttled_by_concurrency);

    assert!(scheduler.complete_slice(fg_ids[0], 11).is_ok());

    let idle_batch = scheduler.dispatch_next_batch(12, false);
    assert_eq!(idle_batch.dispatched_task_ids.len(), 4);
    assert_eq!(idle_batch.dispatched_task_ids[0], fg_ids[1]);

    let retry_state = match scheduler.fail_slice(fg_ids[1], "磁盘瞬时读取超时", 13) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(retry_state, SliceJobState::Queued);
    assert_eq!(scheduler.telemetry().total_retries, 1);

    let cancelled = scheduler.cancel_clip_jobs("clip-bg");
    assert_eq!(cancelled, 4);
}

#[test]
fn integrated_engine_runs_cache_miss_build_lod_and_invariant_audit() {
    let mut engine = match PeakMipmapSpecEngine::new(
        1024 * 1024,
        CacheValidationPolicy::default(),
        ViewportLodPolicy::default(),
        ThrottleBudgetConfig::default(),
    ) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "引擎初始化失败：{}", e);
            return;
        }
    };

    let fp = sample_fingerprint("clip-bass", 16_384, 0xABCD_EF01);
    let (miss_report, tasks) = match engine.validate_or_schedule_rebuild(
        &fp,
        1_735_000_500,
        1,
        BuildPriority::VisibleViewportUrgent,
    ) {
        Ok(res) => res,
        Err(_) => return,
    };
    assert_eq!(miss_report.status, CacheStatus::Missing);
    assert_eq!(tasks.len(), 1);

    let batch = engine.dispatch_background_slices(2, false);
    assert_eq!(batch.dispatched_task_ids, tasks);
    assert!(engine.complete_background_slice(tasks[0], 3).is_ok());

    let left = synthetic_sine_samples(16_384, 1.05, 0.01);
    let right = synthetic_sine_samples(16_384, 0.5, 0.02);
    let pyramid =
        match ClipPeakMipmapPyramid::build_from_planar_f32("clip-bass", 48_000, &[&left, &right]) {
            Ok(p) => p,
            Err(_) => return,
        };
    assert!(
        engine
            .register_clip_pyramid(fp.clone(), pyramid, 1_735_000_505, 4)
            .is_ok()
    );

    let (hit_report, hit_tasks) = match engine.validate_or_schedule_rebuild(
        &fp,
        1_735_000_600,
        5,
        BuildPriority::BackgroundProject,
    ) {
        Ok(res) => res,
        Err(_) => return,
    };
    assert_eq!(hit_report.status, CacheStatus::Valid);
    assert!(hit_tasks.is_empty());

    let vp_query = ViewportQuery {
        viewport_start_frame: 0,
        viewport_end_frame: 16_384,
        viewport_width_px: 32,
        device_pixel_ratio: 1.0,
        previous_level: None,
    };
    let (selection, columns) =
        match engine.query_clip_viewport_columns("clip-bass", 0, &vp_query, 1.0) {
            Ok(res) => res,
            Err(e) => {
                assert!(false, "视口波形列查询失败：{}", e);
                return;
            }
        };
    assert_eq!(
        selection.selected_mode,
        WaveformRenderMode::MipmapLod(MipmapLodLevel::L1Samples256)
    );
    assert_eq!(columns.len(), 32);
    assert!(columns.iter().any(|c| c.clipped));
    assert!(engine.validate_invariants().is_ok());

    let tel = engine.telemetry_snapshot();
    assert_eq!(tel.loaded_pyramid_count, 1);
    assert_eq!(tel.cache.hit_count, 1);
    assert_eq!(tel.cache.miss_count, 1);
    assert!(tel.audit_record_count >= 5);
}
