use super::*;

fn custom_two_tier_config() -> ArenaPoolConfig {
    ArenaPoolConfig {
        tiers: vec![
            TierSpec {
                tier_id: 10,
                max_channels: 2,
                max_frames: 64,
                slot_count: 4,
            },
            TierSpec {
                tier_id: 20,
                max_channels: 4,
                max_frames: 256,
                slot_count: 2,
            },
        ],
        watermark: WatermarkPolicy {
            warning_ratio_bps: 5_000,
            critical_ratio_bps: 7_500,
            max_leaked_handles_per_epoch: 0,
            max_internal_waste_bps: 6_000,
            max_alert_history: 16,
        },
        zero_on_release: true,
        zero_on_epoch_reset: true,
        enforce_callback_scope: true,
    }
}

#[test]
fn alignment_stride_and_hardware_64b_verification() -> Result<(), String> {
    assert_eq!(simd_alignment_bytes(), 64);
    assert_eq!(simd_f32_lanes(), 16);
    assert_eq!(aligned_channel_cache_lines(0), 0);
    assert_eq!(aligned_channel_cache_lines(1), 1);
    assert_eq!(aligned_channel_cache_lines(16), 1);
    assert_eq!(aligned_channel_cache_lines(17), 2);
    assert_eq!(aligned_channel_stride_samples(17), 32);
    assert_eq!(aligned_block_bytes(2, 17), 256);

    let mut arena = AlignedAudioBufferArena::new(ArenaPoolConfig::default_daw_preset())
        .map_err(|e| format!("初始化默认缓冲池失败：{e}"))?;
    assert!(arena.verify_all_slots_64b_aligned());
    assert!(arena.total_allocated_bytes().is_multiple_of(64));

    let epoch = arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启回调周期失败：{e}"))?;
    assert_eq!(epoch, 1);
    assert!(arena.is_in_callback());

    let handle = arena
        .borrow(2, 37, "主总线立体声")
        .map_err(|e| format!("借出音频块失败：{e}"))?;
    assert_eq!(handle.tier_id(), 1);
    assert_eq!(handle.channels(), 2);
    assert_eq!(handle.frames(), 37);
    assert_eq!(handle.aligned_channel_stride(), 48);
    assert_eq!(handle.aligned_block_bytes(), 384);

    for ch in 0..2 {
        let mut view = arena
            .channel_mut(handle, ch)
            .map_err(|e| format!("获取可写通道失败：{e}"))?;
        assert!(view.is_simd_64b_aligned());
        assert_eq!(view.frames(), 37);
        assert!(view.stride_samples() >= 48);
        assert_eq!(view.cache_lines() * 16, view.stride_samples());
        assert!(view.base_address().is_multiple_of(64));

        let payload: Vec<f32> = (0..37).map(|i| (i as f32) + (ch as f32) * 100.0).collect();
        view.copy_from_slice(&payload)
            .map_err(|e| format!("写入通道切片失败：{e}"))?;
        if let Some(block) = view.lane_block_mut(2) {
            block[15] = 999.0;
        }
        view.clear_padding();
        if let Some(block) = view.lane_block_mut(2) {
            assert_eq!(block[15], 0.0);
        }
        view.set_sample(0, 42.5)
            .map_err(|e| format!("写入单采样失败：{e}"))?;
        assert_eq!(
            view.sample(0).map_err(|e| format!("读取单采样失败：{e}"))?,
            42.5
        );
    }

    let read_ch0 = arena
        .channel_ref(handle, 0)
        .map_err(|e| format!("获取只读通道失败：{e}"))?;
    assert!(read_ch0.is_simd_64b_aligned());
    assert_eq!(read_ch0.frames(), 37);
    assert!(read_ch0.cache_lines() >= 3);
    assert!(read_ch0.stride_samples() >= 48);
    assert!(read_ch0.base_address().is_multiple_of(64));
    assert_eq!(
        read_ch0
            .sample(0)
            .map_err(|e| format!("只读单采样失败：{e}"))?,
        42.5
    );
    let mut roundtrip = vec![0.0; 37];
    read_ch0
        .copy_to_slice(&mut roundtrip)
        .map_err(|e| format!("拷贝回读失败：{e}"))?;
    assert_eq!(roundtrip[0], 42.5);
    assert_eq!(roundtrip[36], 36.0);
    if let Some(lanes) = read_ch0.lane_block(0) {
        assert_eq!(lanes[0], 42.5);
    } else {
        return Err(String::from("未能读取第 0 组 SIMD 通道块"));
    }

    arena
        .release(handle)
        .map_err(|e| format!("释放音频块失败：{e}"))?;
    let report = arena
        .end_callback_epoch_reset()
        .map_err(|e| format!("复位周期失败：{e}"))?;
    assert_eq!(report.reclaimed_count, 0);
    assert_eq!(report.post_reset_fragmentation_bps, 0);
    assert!(!arena.is_in_callback());
    assert_eq!(arena.current_epoch(), 2);
    Ok(())
}

#[test]
fn generational_handle_blocks_double_release_and_stale_reuse() -> Result<(), String> {
    let mut arena = AlignedAudioBufferArena::new(custom_two_tier_config())
        .map_err(|e| format!("初始化双档位缓冲池失败：{e}"))?;
    arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启周期失败：{e}"))?;

    let first = arena
        .borrow(2, 64, "人声轨")
        .map_err(|e| format!("首次借出失败：{e}"))?;
    assert_eq!(first.generation(), 1);
    assert_eq!(first.epoch(), 1);
    assert_eq!(first.slot_index(), 0);

    {
        let mut ch0 = arena
            .channel_mut(first, 0)
            .map_err(|e| format!("获取通道失败：{e}"))?;
        ch0.set_sample(5, 0.75)
            .map_err(|e| format!("写入采样失败：{e}"))?;
    }

    arena
        .release(first)
        .map_err(|e| format!("首次归还失败：{e}"))?;

    let double_err = arena.release(first);
    match double_err {
        Err(ArenaPoolError::DoubleRelease {
            tier_id,
            slot_index,
            generation,
        }) => {
            assert_eq!(tier_id, 10);
            assert_eq!(slot_index, 0);
            assert_eq!(generation, 1);
            assert!(
                ArenaPoolError::DoubleRelease {
                    tier_id,
                    slot_index,
                    generation,
                }
                .to_string()
                .contains("重复释放")
            );
        }
        other => return Err(format!("重复释放未按规范拦截：{other:?}")),
    }

    let second = arena
        .borrow(2, 64, "鼓组轨")
        .map_err(|e| format!("复用槽位借出失败：{e}"))?;
    assert_eq!(second.slot_index(), 0);
    assert_eq!(second.generation(), 2);

    let reused_ch0 = arena
        .channel_ref(second, 0)
        .map_err(|e| format!("读取复用槽位失败：{e}"))?;
    assert_eq!(
        reused_ch0
            .sample(5)
            .map_err(|e| format!("读取清零采样失败：{e}"))?,
        0.0
    );

    match arena.channel_ref(first, 0) {
        Err(ArenaPoolError::StaleGenerationHandle {
            handle_generation,
            current_generation,
            ..
        }) => {
            assert_eq!(handle_generation, 1);
            assert_eq!(current_generation, 2);
        }
        other => return Err(format!("旧代际句柄访问未拦截：{other:?}")),
    }

    match arena.release(first) {
        Err(ArenaPoolError::StaleGenerationHandle { .. }) => {}
        other => return Err(format!("旧代际句柄归还未拦截：{other:?}")),
    }

    let snapshot = arena.telemetry_snapshot();
    let tier10 = snapshot
        .tiers
        .get(&10)
        .ok_or_else(|| String::from("缺少档位 10 遥测"))?;
    assert_eq!(tier10.double_release_rejections, 1);
    assert_eq!(tier10.stale_handle_rejections, 1);
    Ok(())
}

#[test]
fn frame_epoch_reset_reclaims_leaks_invalidates_handles_and_defragments() -> Result<(), String> {
    let mut arena = AlignedAudioBufferArena::new(custom_two_tier_config())
        .map_err(|e| format!("初始化失败：{e}"))?;
    arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启第 1 周期失败：{e}"))?;

    let h0 = arena
        .borrow(2, 64, "混响发送")
        .map_err(|e| format!("借出 h0 失败：{e}"))?;
    let h1 = arena
        .borrow(2, 64, "延迟发送")
        .map_err(|e| format!("借出 h1 失败：{e}"))?;
    let h2 = arena
        .borrow(2, 64, "压缩侧链")
        .map_err(|e| format!("借出 h2 失败：{e}"))?;
    let h3 = arena
        .borrow(2, 64, "母带限幅")
        .map_err(|e| format!("借出 h3 失败：{e}"))?;

    arena
        .release(h0)
        .map_err(|e| format!("归还 h0 失败：{e}"))?;
    arena
        .release(h2)
        .map_err(|e| format!("归还 h2 失败：{e}"))?;

    let mid_snapshot = arena.telemetry_snapshot();
    let mid_tier10 = mid_snapshot
        .tiers
        .get(&10)
        .ok_or_else(|| String::from("缺少档位 10"))?;
    assert_eq!(mid_tier10.free_slot_fragmentation_bps, 5_000);

    let report = arena
        .end_callback_epoch_reset()
        .map_err(|e| format!("周期复位失败：{e}"))?;
    assert_eq!(report.ended_epoch, 1);
    assert_eq!(report.next_epoch, 2);
    assert_eq!(report.reclaimed_count, 2);
    assert_eq!(report.reclaimed_records.len(), 2);
    assert_eq!(report.post_reset_fragmentation_bps, 0);
    assert!(report.summary.contains("周期 1 复位完成"));
    assert_eq!(
        ReleaseOrigin::EpochResetReclaim.to_string(),
        "周期结束自动回收"
    );
    assert_eq!(ReleaseOrigin::ExplicitRelease.to_string(), "显式归还");

    arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启第 2 周期失败：{e}"))?;

    match arena.release(h1) {
        Err(ArenaPoolError::StaleEpochHandle {
            handle_epoch,
            current_epoch,
            ..
        }) => {
            assert_eq!(handle_epoch, 1);
            assert_eq!(current_epoch, 2);
        }
        other => return Err(format!("跨周期悬空归还 h1 未拦截：{other:?}")),
    }

    match arena.channel_mut(h3, 0) {
        Err(ArenaPoolError::StaleEpochHandle { .. }) => {}
        other => return Err(format!("跨周期悬空写入 h3 未拦截：{other:?}")),
    }

    let fresh = arena
        .borrow(2, 64, "第2周期首块")
        .map_err(|e| format!("第 2 周期借出失败：{e}"))?;
    assert_eq!(fresh.slot_index(), 0);
    assert_eq!(fresh.epoch(), 2);
    Ok(())
}

#[test]
fn watermark_telemetry_tier_spillover_and_exhaustion_alerts() -> Result<(), String> {
    let mut arena = AlignedAudioBufferArena::new(custom_two_tier_config())
        .map_err(|e| format!("初始化失败：{e}"))?;
    arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启周期失败：{e}"))?;

    let mut handles = Vec::new();
    for idx in 0..6 {
        let label = format!("通道任务-{idx}");
        let handle = arena
            .borrow(2, 64, &label)
            .map_err(|e| format!("第 {idx} 次借出失败：{e}"))?;
        handles.push(handle);
    }
    assert_eq!(handles[0].tier_id(), 10);
    assert_eq!(handles[3].tier_id(), 10);
    assert_eq!(handles[4].tier_id(), 20);
    assert_eq!(handles[5].tier_id(), 20);

    match arena.borrow(2, 64, "超限任务") {
        Err(ArenaPoolError::PoolExhausted {
            candidate_tiers, ..
        }) => {
            assert_eq!(candidate_tiers, vec![10, 20]);
        }
        other => return Err(format!("耗尽场景未返回 PoolExhausted：{other:?}")),
    }

    let snapshot = arena.telemetry_snapshot();
    assert_eq!(snapshot.total_active_slots, 6);
    assert_eq!(snapshot.total_capacity_slots, 6);
    assert_eq!(snapshot.global_utilization_bps, 10_000);
    assert_eq!(snapshot.global_peak_utilization_bps, 10_000);
    assert_eq!(snapshot.highest_severity, WatermarkSeverity::Exhausted);
    assert!(!snapshot.alerts.is_empty());

    let report_text = snapshot.format_diagnostic_report();
    assert!(report_text.contains("音频对齐缓冲池遥测报告"));
    assert!(report_text.contains("防碎片指标"));
    assert!(report_text.contains("耗尽"));

    assert_eq!(WatermarkSeverity::Normal.to_string(), "正常");
    assert_eq!(WatermarkSeverity::Warning.to_string(), "预警");
    assert_eq!(WatermarkSeverity::Critical.to_string(), "危急");
    assert_eq!(WatermarkSeverity::Exhausted.to_string(), "耗尽");
    Ok(())
}

#[test]
fn validation_bounds_and_error_messages_in_simplified_chinese() -> Result<(), String> {
    let empty_cfg = ArenaPoolConfig {
        tiers: Vec::new(),
        watermark: WatermarkPolicy::standard_realtime(),
        zero_on_release: true,
        zero_on_epoch_reset: true,
        enforce_callback_scope: true,
    };
    assert!(matches!(
        AlignedAudioBufferArena::new(empty_cfg),
        Err(ArenaPoolError::EmptyPoolConfig)
    ));

    let dup_cfg = ArenaPoolConfig {
        tiers: vec![
            TierSpec {
                tier_id: 1,
                max_channels: 2,
                max_frames: 64,
                slot_count: 2,
            },
            TierSpec {
                tier_id: 1,
                max_channels: 4,
                max_frames: 128,
                slot_count: 2,
            },
        ],
        watermark: WatermarkPolicy::standard_realtime(),
        zero_on_release: true,
        zero_on_epoch_reset: true,
        enforce_callback_scope: true,
    };
    assert!(matches!(
        AlignedAudioBufferArena::new(dup_cfg),
        Err(ArenaPoolError::DuplicateTierId { tier_id: 1 })
    ));

    let bad_policy = WatermarkPolicy {
        warning_ratio_bps: 9_000,
        critical_ratio_bps: 7_000,
        max_leaked_handles_per_epoch: 0,
        max_internal_waste_bps: 3_000,
        max_alert_history: 8,
    };
    assert!(matches!(
        bad_policy.validate(),
        Err(ArenaPoolError::InvalidWatermarkPolicy { .. })
    ));

    let mut arena = AlignedAudioBufferArena::new(custom_two_tier_config())
        .map_err(|e| format!("初始化失败：{e}"))?;

    assert!(matches!(
        arena.borrow(2, 64, "未开启周期"),
        Err(ArenaPoolError::CallbackNotActive { epoch: 1 })
    ));
    assert!(matches!(
        arena.end_callback_epoch_reset(),
        Err(ArenaPoolError::CallbackNotActive { epoch: 1 })
    ));

    arena
        .begin_callback_epoch()
        .map_err(|e| format!("开启周期失败：{e}"))?;
    assert!(matches!(
        arena.begin_callback_epoch(),
        Err(ArenaPoolError::CallbackAlreadyActive { epoch: 1 })
    ));

    assert!(matches!(
        arena.borrow(0, 64, "零通道"),
        Err(ArenaPoolError::InvalidRequestDimensions {
            channels: 0,
            frames: 64
        })
    ));
    assert!(matches!(
        arena.borrow(16, 4096, "超大请求"),
        Err(ArenaPoolError::NoSuitableTier {
            channels: 16,
            frames: 4096
        })
    ));

    let handle = arena
        .borrow(2, 32, "边界校验")
        .map_err(|e| format!("借出失败：{e}"))?;
    assert!(matches!(
        arena.channel_ref(handle, 2),
        Err(ArenaPoolError::ChannelOutOfBounds {
            channel: 2,
            total_channels: 2
        })
    ));
    {
        let mut ch0 = arena
            .channel_mut(handle, 0)
            .map_err(|e| format!("获取通道失败：{e}"))?;
        assert!(matches!(
            ch0.set_sample(32, 1.0),
            Err(ArenaPoolError::FrameOutOfBounds {
                frame: 32,
                total_frames: 32
            })
        ));
        assert!(matches!(
            ch0.copy_from_slice(&[0.0; 10]),
            Err(ArenaPoolError::SliceLengthMismatch {
                actual: 10,
                limit: 32
            })
        ));
        ch0.clear_all();
    }

    let sample_errors = [
        ArenaPoolError::EmptyPoolConfig,
        ArenaPoolError::UnknownTier { tier_id: 99 },
        ArenaPoolError::InvalidSlotIndex {
            tier_id: 10,
            slot_index: 99,
            capacity: 4,
        },
        ArenaPoolError::HandleMetadataMismatch {
            tier_id: 10,
            slot_index: 0,
        },
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
