use super::{
    CachePageKey, DirtyReason, DirtyRebuildScheduler, MipmapLevel, PeakBin, PeakMipmapPyramid,
    PyramidLruCache, RebuildPriority, RenderMode, SampleRange, ViewportSpec, WaveformCacheError,
    WaveformCachePage, select_optimal_level,
};

fn build_deterministic_signal(frame_count: usize, phase_offset: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let angle = (i as f32) * 0.013 + phase_offset;
        let sample = (angle.sin() * 0.75) + ((angle * 3.0).cos() * 0.2);
        out.push(sample);
    }
    out
}

fn assert_close(actual: f32, expected: f32, tol: f32, label: &str) -> Result<(), String> {
    if (actual - expected).abs() > tol {
        return Err(format!(
            "{}超出容差：预期 {}，实际 {}，允许容差 {}",
            label, expected, actual, tol
        ));
    }
    Ok(())
}

#[test]
fn test_pyramid_multi_level_reduction_accuracy() -> Result<(), String> {
    let total_frames = 20000;
    let left = build_deterministic_signal(total_frames, 0.0);
    let right = build_deterministic_signal(total_frames, 1.1);
    let pyramid = PeakMipmapPyramid::build_from_planar_pcm(42, &[&left, &right])
        .map_err(|e| format!("构建多级金字塔失败：{}", e))?;

    assert_eq!(pyramid.clip_id(), 42, "音频片段标识不匹配");
    assert_eq!(pyramid.channel_count(), 2, "声道数不匹配");
    assert_eq!(pyramid.total_frames(), total_frames as u64, "总帧数不匹配");
    assert_eq!(pyramid.revision(), 1, "初始修订号应为 1");
    assert!(
        pyramid.estimated_memory_bytes() > 0,
        "金字塔估算内存占用应大于零"
    );

    let expected_counts = [
        (MipmapLevel::Level0, total_frames.div_ceil(64)),
        (MipmapLevel::Level1, total_frames.div_ceil(256)),
        (MipmapLevel::Level2, total_frames.div_ceil(1024)),
        (MipmapLevel::Level3, total_frames.div_ceil(4096)),
        (MipmapLevel::Level4, total_frames.div_ceil(16384)),
    ];

    for (level, expected_len) in expected_counts {
        let bins = pyramid
            .level_bins(level, 0)
            .ok_or_else(|| format!("缺少层级 {:?} 的左声道分箱数据", level))?;
        assert_eq!(bins.len(), expected_len, "层级 {:?} 分箱数量不匹配", level);

        let step = level.samples_per_bin();
        for (idx, bin) in bins.iter().enumerate() {
            let start = idx * step;
            let end = (start + step).min(total_frames);
            let reference = PeakBin::from_samples(&left[start..end], 0, start)
                .map_err(|e| format!("计算参考分箱失败：{}", e))?;
            assert_close(bin.min_sample, reference.min_sample, 1e-6, "最小值归约精度")?;
            assert_close(bin.max_sample, reference.max_sample, 1e-6, "最大值归约精度")?;
            assert_close(bin.rms, reference.rms, 1e-5, "加权均方根归约精度")?;
            assert_eq!(
                bin.sample_count, reference.sample_count,
                "尾部分箱采样计数必须精确一致"
            );
        }
    }

    let digest = pyramid.integrity_digest();
    pyramid
        .verify_integrity(digest)
        .map_err(|e| format!("完整性摘要校验意外失败：{}", e))?;
    Ok(())
}

#[test]
fn test_viewport_samples_per_pixel_level_selection() -> Result<(), String> {
    let direct_spec = ViewportSpec {
        start_frame: 0,
        end_frame: 32000,
        viewport_width_px: 1000,
        device_pixel_ratio: 1.0,
        oversample_factor: 1.0,
    };
    let direct =
        select_optimal_level(&direct_spec).map_err(|e| format!("极近缩放选层失败：{}", e))?;
    assert_eq!(
        direct.render_mode,
        RenderMode::DirectPcm,
        "每像素不足 64 采样时应切换为原始采样直绘模式"
    );
    assert_eq!(direct.level, MipmapLevel::Level0, "直绘回退层级应为 Level0");

    let cases = [
        (80_000_u64, 1000_u32, 1.0_f32, 1.0_f32, MipmapLevel::Level0),
        (400_000_u64, 1000_u32, 1.0_f32, 1.0_f32, MipmapLevel::Level1),
        (
            1_500_000_u64,
            1000_u32,
            1.0_f32,
            1.0_f32,
            MipmapLevel::Level2,
        ),
        (
            6_000_000_u64,
            1000_u32,
            1.0_f32,
            1.0_f32,
            MipmapLevel::Level3,
        ),
        (
            30_000_000_u64,
            1000_u32,
            1.0_f32,
            1.0_f32,
            MipmapLevel::Level4,
        ),
        (
            30_000_000_u64,
            1000_u32,
            2.0_f32,
            2.0_f32,
            MipmapLevel::Level3,
        ),
    ];

    for (span, width, dpr, oversample, expected_level) in cases {
        let spec = ViewportSpec {
            start_frame: 1024,
            end_frame: 1024 + span,
            viewport_width_px: width,
            device_pixel_ratio: dpr,
            oversample_factor: oversample,
        };
        let selection =
            select_optimal_level(&spec).map_err(|e| format!("视口选层计算失败：{}", e))?;
        assert_eq!(
            selection.render_mode,
            RenderMode::MipmapPyramid,
            "应当启用多级金字塔渲染模式"
        );
        assert_eq!(
            selection.level, expected_level,
            "每像素采样密度 {} 未命中预期层级",
            selection.effective_target_spp
        );
        assert!(
            selection.visible_bin_end > selection.visible_bin_start,
            "可见分箱区间应非空"
        );
        assert!(
            selection.samples_per_pixel > 0.0,
            "每像素采样数应严格大于零"
        );
    }
    Ok(())
}

#[test]
fn test_dirty_range_incremental_rebuild_matches_full_build() -> Result<(), String> {
    let total_frames = 32768;
    let mut left = build_deterministic_signal(total_frames, 0.25);
    let mut right = build_deterministic_signal(total_frames, 0.75);

    let mut incremental = PeakMipmapPyramid::build_from_planar_pcm(7, &[&left, &right])
        .map_err(|e| format!("初始化金字塔失败：{}", e))?;
    let initial_digest = incremental.integrity_digest();

    for idx in 4000..4300 {
        left[idx] = if idx % 2 == 0 { 0.98 } else { -0.95 };
        right[idx] = 0.5;
    }

    let dirty = SampleRange::new(4000, 4300).map_err(|e| format!("构造脏区间失败：{}", e))?;
    let stats = incremental
        .rebuild_dirty_range(&[&left, &right], dirty)
        .map_err(|e| format!("局部脏区增量重建失败：{}", e))?;

    assert_eq!(stats.new_revision, 2, "增量重建后修订号应递增至 2");
    assert_eq!(
        stats
            .updated_bins_by_level
            .get(&MipmapLevel::Level0)
            .copied(),
        Some(12),
        "Level0 受影响分箱数应精确为每声道 6 个合计 12 个"
    );
    assert!(
        stats.total_updated_bins < 40,
        "局部脏区重算不应触发全量金字塔重建"
    );

    let rebuilt_full = PeakMipmapPyramid::build_from_planar_pcm(7, &[&left, &right])
        .map_err(|e| format!("全量参考重建失败：{}", e))?;
    let full_digest = rebuilt_full.integrity_digest();

    assert_ne!(initial_digest, full_digest, "修改采样后摘要应当变化");
    assert_eq!(
        incremental.integrity_digest(),
        full_digest,
        "增量重建结果与全量重建结果摘要必须逐位一致"
    );
    Ok(())
}

#[test]
fn test_dirty_range_coalescing_and_priority_scheduling() -> Result<(), String> {
    let mut scheduler = DirtyRebuildScheduler::new(128);
    let viewport = SampleRange::new(10_000, 20_000).map_err(|e| format!("视口区间非法：{}", e))?;

    let r1 = SampleRange::new(1_000, 2_000).map_err(|e| format!("区间构造失败：{}", e))?;
    let r2 = SampleRange::new(2_100, 3_000).map_err(|e| format!("区间构造失败：{}", e))?;
    let r_vis = SampleRange::new(12_000, 14_000).map_err(|e| format!("区间构造失败：{}", e))?;
    let r_rec = SampleRange::new(30_000, 35_000).map_err(|e| format!("区间构造失败：{}", e))?;

    scheduler
        .mark_dirty(1, r1, DirtyReason::BackgroundPrefetch, Some(viewport))
        .map_err(|e| format!("标记脏区失败：{}", e))?;
    let count_after_merge = scheduler
        .mark_dirty(1, r2, DirtyReason::ClipEdit, Some(viewport))
        .map_err(|e| format!("合并相邻脏区失败：{}", e))?;
    assert_eq!(
        count_after_merge, 1,
        "间隔小于等于合并阈值的脏区间应自动合并为单任务"
    );

    scheduler
        .mark_dirty(2, r_rec, DirtyReason::LiveRecording, Some(viewport))
        .map_err(|e| format!("标记录音尾端脏区失败：{}", e))?;
    scheduler
        .mark_dirty(3, r_vis, DirtyReason::GainOrNormalize, Some(viewport))
        .map_err(|e| format!("标记可见区脏区失败：{}", e))?;

    assert_eq!(scheduler.pending_task_count(), 3, "待处理任务数应为 3");
    assert_eq!(
        scheduler.pending_dirty_frames(1),
        2_000,
        "合并后片段 1 的脏帧跨度应为 2000 帧"
    );

    let batch1 = scheduler
        .pop_next_batch(2, 4_000)
        .map_err(|e| format!("调度首批次失败：{}", e))?;
    assert_eq!(batch1.len(), 2, "首批次应按预算派出 2 个任务");
    assert_eq!(
        batch1[0].priority,
        RebuildPriority::CriticalVisible,
        "与当前视口相交的脏区必须获得最高优先级"
    );
    assert_eq!(batch1[0].clip_id, 3, "首个派发任务应为视口可见片段 3");
    assert_eq!(
        batch1[1].priority,
        RebuildPriority::HighRecordingTail,
        "第二优先级应为实时录音尾端任务"
    );
    assert_eq!(
        batch1[1].range.len_frames(),
        2_000,
        "超出单批帧预算的录音脏区应自动切分为 2000 帧子任务"
    );
    assert_eq!(
        scheduler.pending_dirty_frames(2),
        3_000,
        "切分后片段 2 应保留剩余 3000 帧待续算"
    );

    let batch2 = scheduler
        .pop_next_batch(4, 10_000)
        .map_err(|e| format!("调度次批次失败：{}", e))?;
    assert_eq!(batch2.len(), 2, "次批次应清空剩余 2 个任务");
    assert_eq!(
        batch2[0].clip_id, 2,
        "切分剩余的高优任务应先于普通编辑任务执行"
    );
    assert_eq!(batch2[1].clip_id, 1, "最后执行合并后的普通编辑任务");
    assert_eq!(
        scheduler.pending_task_count(),
        0,
        "所有任务完成后队列应为空"
    );
    Ok(())
}

#[test]
fn test_lru_cache_eviction_and_pinning_protection() -> Result<(), String> {
    let sample_bins = vec![
        PeakBin {
            min_sample: -0.5,
            max_sample: 0.5,
            rms: 0.35,
            sample_count: 64,
        };
        16
    ];

    let key0 = CachePageKey {
        clip_id: 10,
        level: MipmapLevel::Level0,
        page_index: 0,
    };
    let key1 = CachePageKey {
        clip_id: 10,
        level: MipmapLevel::Level0,
        page_index: 1,
    };
    let key2 = CachePageKey {
        clip_id: 10,
        level: MipmapLevel::Level0,
        page_index: 2,
    };
    let key3 = CachePageKey {
        clip_id: 10,
        level: MipmapLevel::Level0,
        page_index: 3,
    };

    let p0 = WaveformCachePage::new(key0, sample_bins.clone(), 1, true);
    let page_bytes = p0.byte_size;
    let mut cache =
        PyramidLruCache::new(page_bytes * 2).map_err(|e| format!("创建 LRU 缓存失败：{}", e))?;

    cache
        .put_page(p0)
        .map_err(|e| format!("写入锁定页 0 失败：{}", e))?;
    cache
        .put_page(WaveformCachePage::new(key1, sample_bins.clone(), 1, false))
        .map_err(|e| format!("写入非锁定页 1 失败：{}", e))?;

    let hit = cache
        .get_page(key1)
        .map_err(|e| format!("读取页 1 失败：{}", e))?;
    assert!(hit.is_some(), "页 1 应当命中缓存");
    let miss = cache
        .get_page(key3)
        .map_err(|e| format!("查询未命中页失败：{}", e))?;
    assert!(miss.is_none(), "页 3 不应在缓存中");

    let evicted = cache
        .put_page(WaveformCachePage::new(key2, sample_bins.clone(), 1, true))
        .map_err(|e| format!("写入锁定页 2 失败：{}", e))?;
    assert_eq!(evicted, vec![key1], "页 0 被锁定保护，应精准淘汰非锁定页 1");

    let exhausted = cache.put_page(WaveformCachePage::new(key3, sample_bins, 1, false));
    assert!(
        matches!(
            exhausted,
            Err(WaveformCacheError::PinnedBudgetExhausted { .. })
        ),
        "全部缓存页被锁定时继续写入必须返回锁定预算耗尽错误"
    );

    let removed = cache.invalidate_clip_range(10, MipmapLevel::Level0, 0, 2);
    assert_eq!(removed, 1, "区间失效仅应移除页索引落入 [0, 2) 的页 0");

    let stats = cache.stats();
    assert_eq!(stats.page_count, 1, "失效后应仅剩页 2");
    assert_eq!(stats.hit_count, 1, "命中计数应为 1");
    assert_eq!(stats.miss_count, 1, "未命中计数应为 1");
    assert_eq!(stats.eviction_count, 1, "淘汰计数应为 1");
    assert!(
        stats.current_bytes <= stats.max_bytes,
        "缓存占用不得超过内存上限"
    );
    Ok(())
}

#[test]
fn test_cache_page_integrity_corruption_detection() -> Result<(), String> {
    let key = CachePageKey {
        clip_id: 99,
        level: MipmapLevel::Level2,
        page_index: 4,
    };
    let page = WaveformCachePage::new(
        key,
        vec![PeakBin {
            min_sample: -0.25,
            max_sample: 0.75,
            rms: 0.4,
            sample_count: 1024,
        }],
        3,
        false,
    );
    let mut cache =
        PyramidLruCache::new(page.byte_size * 4).map_err(|e| format!("初始化缓存失败：{}", e))?;
    cache
        .put_page(page)
        .map_err(|e| format!("写入缓存页失败：{}", e))?;

    if let Some(corrupted) = cache.get_page_mut(key) {
        corrupted.bins[0].max_sample = 0.99;
    }

    let check = cache.get_page(key);
    match check {
        Err(WaveformCacheError::IntegrityMismatch { expected, actual }) => {
            assert_ne!(expected, actual, "损坏后的摘要不应与原始摘要相等");
        }
        other => {
            return Err(format!("预期返回完整性摘要校验失败，实际结果：{:?}", other));
        }
    }

    let mono = build_deterministic_signal(128, 0.5);
    let pyramid = PeakMipmapPyramid::build_from_planar_pcm(99, &[&mono])
        .map_err(|e| format!("构建测试金字塔失败：{}", e))?;
    let mismatch = pyramid.verify_integrity(pyramid.integrity_digest() ^ 1);
    assert!(
        matches!(mismatch, Err(WaveformCacheError::IntegrityMismatch { .. })),
        "传入错误摘要时金字塔完整性校验必须拦截"
    );
    Ok(())
}

#[test]
fn test_invalid_parameters_rejected_with_chinese_diagnostics() -> Result<(), String> {
    let empty_err = PeakMipmapPyramid::build_from_planar_pcm(1, &[]);
    let empty_frames_err = PeakMipmapPyramid::build_from_planar_pcm(1, &[&[]]);
    let mismatch_err = PeakMipmapPyramid::build_from_planar_pcm(1, &[&[0.0; 64], &[0.0; 32]]);
    let nan_err = PeakMipmapPyramid::build_from_planar_pcm(1, &[&[0.1, f32::NAN, 0.2]]);
    let range_err = SampleRange::new(100, 100);
    let vp_width_err = select_optimal_level(&ViewportSpec {
        start_frame: 0,
        end_frame: 1000,
        viewport_width_px: 0,
        device_pixel_ratio: 1.0,
        oversample_factor: 1.0,
    });
    let vp_dpr_err = select_optimal_level(&ViewportSpec {
        start_frame: 0,
        end_frame: 1000,
        viewport_width_px: 800,
        device_pixel_ratio: -1.0,
        oversample_factor: 1.0,
    });
    let vp_over_err = select_optimal_level(&ViewportSpec {
        start_frame: 0,
        end_frame: 1000,
        viewport_width_px: 800,
        device_pixel_ratio: 1.0,
        oversample_factor: f32::INFINITY,
    });
    let bin_err = PeakBin::merge_bins(&[]);
    let zero_cache_err = PyramidLruCache::new(0);
    let mut scheduler = DirtyRebuildScheduler::new(0);
    let zero_batch_err = scheduler.pop_next_batch(0, 100);

    let mut tiny_cache = PyramidLruCache::new(16).map_err(|e| format!("初始化失败：{}", e))?;
    let oversized_page = WaveformCachePage::new(
        CachePageKey {
            clip_id: 1,
            level: MipmapLevel::Level0,
            page_index: 0,
        },
        vec![PeakBin {
            min_sample: 0.0,
            max_sample: 0.0,
            rms: 0.0,
            sample_count: 64,
        }],
        1,
        false,
    );
    let page_budget_err = tiny_cache.put_page(oversized_page);

    let errors: Vec<Result<(), WaveformCacheError>> = vec![
        empty_err.map(|_| ()),
        empty_frames_err.map(|_| ()),
        mismatch_err.map(|_| ()),
        nan_err.map(|_| ()),
        range_err.map(|_| ()),
        vp_width_err.map(|_| ()),
        vp_dpr_err.map(|_| ()),
        vp_over_err.map(|_| ()),
        bin_err.map(|_| ()),
        zero_cache_err.map(|_| ()),
        zero_batch_err.map(|_| ()),
        page_budget_err.map(|_| ()),
    ];

    for (idx, item) in errors.into_iter().enumerate() {
        match item {
            Err(err) => {
                let text = err.to_string();
                assert!(
                    text.chars()
                        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                    "第 {} 项错误诊断必须包含简体中文文案：{}",
                    idx,
                    text
                );
            }
            Ok(()) => {
                return Err(format!("第 {} 项非法参数未被拦截", idx));
            }
        }
    }
    Ok(())
}

#[test]
fn test_single_frame_and_exact_boundary_pyramid() -> Result<(), String> {
    let single = [0.6_f32];
    let single_pyramid = PeakMipmapPyramid::build_from_planar_pcm(55, &[&single])
        .map_err(|e| format!("单帧金字塔构建失败：{}", e))?;
    for level in MipmapLevel::all() {
        let bins = single_pyramid
            .level_bins(level, 0)
            .ok_or_else(|| format!("单帧金字塔缺少层级 {:?}", level))?;
        assert_eq!(bins.len(), 1, "单帧音频各层级均应仅有 1 个分箱");
        assert_close(bins[0].min_sample, 0.6, 1e-6, "单帧最小值")?;
        assert_close(bins[0].max_sample, 0.6, 1e-6, "单帧最大值")?;
        assert_close(bins[0].rms, 0.6, 1e-6, "单帧均方根")?;
        assert_eq!(bins[0].sample_count, 1, "单帧分箱计数应为 1");
    }

    let exact_boundary = vec![-0.4_f32; 16384];
    let boundary_pyramid = PeakMipmapPyramid::build_from_planar_pcm(56, &[&exact_boundary])
        .map_err(|e| format!("整边界金字塔构建失败：{}", e))?;
    let top_bins = boundary_pyramid
        .level_bins(MipmapLevel::Level4, 0)
        .ok_or_else(|| "缺少顶层 Level4 分箱".to_string())?;
    assert_eq!(top_bins.len(), 1, "16384 帧在 Level4 应恰好归约为 1 个分箱");
    assert_eq!(
        top_bins[0].sample_count, 16384,
        "Level4 分箱采样计数应为 16384"
    );
    assert_close(top_bins[0].rms, 0.4, 1e-5, "恒定直流信号均方根应等于幅值")?;
    Ok(())
}
