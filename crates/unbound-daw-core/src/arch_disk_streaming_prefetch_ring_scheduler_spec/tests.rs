use super::{
    AudioFileHandleId, CompletionDisposition, DiskIoPriorityScheduler, DiskStreamingConfig,
    FailureDisposition, LoopFrameRange, PlaybackDirection, PrefetchUrgency, RingWatermarkLevel,
    StorageMediaClass, StreamTrackId, StreamingSpecError, TrackPriorityClass, TrackRegistration,
    compute_chunk_checksum,
};

fn base_config() -> DiskStreamingConfig {
    DiskStreamingConfig {
        sample_rate_hz: 48_000,
        bytes_per_sample: 4,
        chunk_frames: 1024,
        ring_slot_count: 8,
        low_watermark_slots: 2,
        high_watermark_slots: 6,
        prefetch_lead_chunks: 6,
        max_inflight_io_ops: 4,
        io_bandwidth_budget_bytes_per_tick: 128 * 1024,
        max_total_memory_bytes: 512 * 1024,
        starvation_aging_ticks: 3,
        max_coalesce_chunks: 4,
        max_io_retries: 2,
        media_class: StorageMediaClass::NvmeSsd,
    }
}

fn stereo_track(
    track_id: u32,
    file_id: u64,
    total_frames: u64,
    priority_class: TrackPriorityClass,
) -> TrackRegistration {
    TrackRegistration {
        track_id: StreamTrackId(track_id),
        file_id: AudioFileHandleId(file_id),
        channel_count: 2,
        file_total_frames: total_frames,
        start_frame: 0,
        direction: PlaybackDirection::Forward,
        priority_class,
        loop_range: None,
    }
}

#[test]
fn test_config_validation_rejects_invalid_parameters() {
    let mut cfg = base_config();
    cfg.ring_slot_count = 6;
    let err = match DiskIoPriorityScheduler::new(cfg) {
        Err(e) => e,
        Ok(_) => {
            assert!(false, "非 2 的整数次幂环形槽位数应当被拒绝");
            return;
        }
    };
    assert!(
        err.to_string().contains("2 的整数次幂"),
        "错误消息应当为简体中文并指明槽位要求"
    );

    let mut cfg_wm = base_config();
    cfg_wm.low_watermark_slots = 6;
    cfg_wm.high_watermark_slots = 6;
    assert!(
        DiskIoPriorityScheduler::new(cfg_wm).is_err(),
        "低水位等于高水位时应当拒绝初始化"
    );

    let mut cfg_sr = base_config();
    cfg_sr.sample_rate_hz = 100;
    assert!(
        DiskIoPriorityScheduler::new(cfg_sr).is_err(),
        "过低采样率应当被配置校验拦截"
    );

    let mut cfg_bw = base_config();
    cfg_bw.io_bandwidth_budget_bytes_per_tick = 0;
    assert!(
        DiskIoPriorityScheduler::new(cfg_bw).is_err(),
        "零带宽预算应当被拦截"
    );

    assert_eq!(
        StorageMediaClass::HddMechanical.seek_penalty_weight(),
        8,
        "机械硬盘寻道惩罚权重应高于固态硬盘"
    );
    assert_eq!(
        StorageMediaClass::SataSsd.label_zh(),
        "SATA 固态硬盘",
        "存储介质中文标签应准确"
    );
    assert_eq!(
        StorageMediaClass::NetworkNas.label_zh(),
        "网络存储 NAS",
        "网络存储中文标签应准确"
    );
    assert_eq!(
        PrefetchUrgency::NormalPrefetch.label_zh(),
        "常规顺序预读",
        "预读紧急度中文标签应准确"
    );
}

#[test]
fn test_memory_budget_admission_and_track_lifecycle() {
    let mut cfg = base_config();
    cfg.max_total_memory_bytes = 128 * 1024;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "合法配置初始化失败：{}", e);
            return;
        }
    };

    assert_eq!(
        sched.config().chunk_bytes_for_channels(2),
        8192,
        "立体声 32 位 1024 帧分块应占 8192 字节"
    );
    assert_eq!(
        sched.config().ring_memory_bytes_for_channels(2),
        65_536,
        "8 槽位立体声环形缓存应占 65536 字节"
    );

    assert!(
        sched
            .register_track(stereo_track(
                1,
                101,
                16_384,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "第一条音轨应在内存预算内注册成功"
    );
    assert!(
        sched
            .register_track(stereo_track(2, 102, 16_384, TrackPriorityClass::ArmedVoice))
            .is_ok(),
        "第二条音轨应恰好占满 128 KiB 内存预算"
    );

    let overflow = sched.register_track(stereo_track(
        3,
        103,
        16_384,
        TrackPriorityClass::BackgroundPreload,
    ));
    match overflow {
        Err(StreamingSpecError::MemoryBudgetExceeded {
            track_id,
            requested_bytes,
            allocated_bytes,
            budget_bytes,
        }) => {
            assert_eq!(track_id, StreamTrackId(3), "超预算音轨编号应匹配");
            assert_eq!(requested_bytes, 65_536, "申请字节数应为 65536");
            assert_eq!(allocated_bytes, 131_072, "已分配字节数应为 131072");
            assert_eq!(budget_bytes, 131_072, "总预算应为 131072");
        }
        other => {
            assert!(
                false,
                "超出全局内存预算应当返回 MemoryBudgetExceeded：{:?}",
                other
            );
        }
    }

    assert!(
        sched.unregister_track(StreamTrackId(2)).is_ok(),
        "注销音轨 2 应释放对应环形缓存内存"
    );
    assert!(
        sched
            .register_track(stereo_track(
                3,
                103,
                16_384,
                TrackPriorityClass::CueLoopTarget
            ))
            .is_ok(),
        "释放内存后音轨 3 应当可以正常注册"
    );
}

#[test]
fn test_normal_forward_streaming_prefetch_and_zero_underrun() {
    let mut sched = match DiskIoPriorityScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                201,
                10_240,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册播放音轨失败"
    );

    let tick1 = sched.schedule_tick();
    assert!(
        !tick1.dispatched_batches.is_empty(),
        "首次调度周期应当派发预读批次"
    );

    for batch in &tick1.dispatched_batches {
        let disp = match sched.complete_io_batch(batch.batch_id, batch.total_bytes) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "完成在途批次失败：{}", e);
                return;
            }
        };
        match disp {
            CompletionDisposition::Committed {
                chunks_committed, ..
            } => {
                assert!(chunks_committed >= 1, "至少应提交一个缓存块");
            }
            other => {
                assert!(false, "正常批次应当提交成功，实际结果：{:?}", other);
            }
        }
    }

    let c1 = match sched.consume_audio_frames(StreamTrackId(1), 2048) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "消费音频帧失败：{}", e);
            return;
        }
    };
    assert!(!c1.underrun_occurred, "预读就绪后消费不应发生欠载");
    assert_eq!(c1.frames_delivered, 2048, "应当完整交付 2048 帧");
    assert_eq!(c1.frames_zero_filled, 0, "静音补零帧数应为 0");
    assert_eq!(c1.new_cursor_frame, 2048, "消费后游标应推进至 2048");

    let stats = sched.telemetry();
    assert_eq!(
        stats.cache_hit_rate_bps, 10_000,
        "全命中时命中率万分比应为 10000"
    );
    assert_eq!(stats.total_underrun_events, 0, "总欠载次数应为 0");
}

#[test]
fn test_priority_ordering_emergency_preempts_background_and_muted_skipped() {
    let mut cfg = base_config();
    cfg.max_inflight_io_ops = 1;
    cfg.max_coalesce_chunks = 1;
    cfg.io_bandwidth_budget_bytes_per_tick = 8192;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                301,
                16_384,
                TrackPriorityClass::BackgroundPreload
            ))
            .is_ok(),
        "注册后台轨失败"
    );
    assert!(
        sched
            .register_track(stereo_track(
                2,
                302,
                16_384,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册核心播放轨失败"
    );
    assert!(
        sched
            .register_track(stereo_track(
                3,
                303,
                16_384,
                TrackPriorityClass::MutedSuspended
            ))
            .is_ok(),
        "注册静音挂起轨失败"
    );

    let tick1 = sched.schedule_tick();
    assert_eq!(
        tick1.dispatched_batches.len(),
        1,
        "单并发槽位限制下仅应派发 1 个最高优先级批次"
    );
    assert_eq!(
        tick1.dispatched_batches[0].track_id,
        StreamTrackId(2),
        "核心实时播放轨应当抢占后台预加载轨率先获得 I/O 槽位"
    );
    assert!(
        tick1.deferred_by_inflight_limit >= 1,
        "其余待处理请求应计入并发槽位受限延迟"
    );

    let health_muted = match sched.track_health(StreamTrackId(3)) {
        Some(h) => h,
        None => {
            assert!(false, "应当能够查询静音挂起轨健康快照");
            return;
        }
    };
    assert_eq!(
        health_muted.priority_class,
        TrackPriorityClass::MutedSuspended,
        "静音挂起轨优先级应保持不变"
    );
    assert_eq!(
        health_muted.ready_slots, 0,
        "静音挂起轨不应消耗磁盘 I/O 预读槽位"
    );

    assert!(
        sched
            .set_track_priority(StreamTrackId(2), TrackPriorityClass::MutedSuspended)
            .is_ok(),
        "动态将核心轨切为静音挂起应成功"
    );
}

#[test]
fn test_anti_starvation_aging_promotes_waiting_low_priority_request() {
    let mut cfg = base_config();
    cfg.max_inflight_io_ops = 1;
    cfg.max_coalesce_chunks = 1;
    cfg.io_bandwidth_budget_bytes_per_tick = 8192;
    cfg.starvation_aging_ticks = 2;
    cfg.prefetch_lead_chunks = 4;
    cfg.high_watermark_slots = 4;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                401,
                32_768,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册高优轨失败"
    );
    assert!(
        sched
            .register_track(stereo_track(
                2,
                402,
                32_768,
                TrackPriorityClass::BackgroundPreload
            ))
            .is_ok(),
        "注册后台轨失败"
    );

    let mut background_dispatched = false;
    for _ in 0..8 {
        let rep = sched.schedule_tick();
        for batch in &rep.dispatched_batches {
            if batch.track_id == StreamTrackId(2) {
                background_dispatched = true;
            }
            assert!(
                sched
                    .complete_io_batch(batch.batch_id, batch.total_bytes)
                    .is_ok(),
                "完成批次不应报错"
            );
        }
    }

    assert!(
        background_dispatched,
        "经过防饥饿老化提权周期后，后台预加载轨应当获得调度机会而非永久饥饿"
    );
}

#[test]
fn test_seek_increments_epoch_and_discards_stale_inflight_io() {
    let mut sched = match DiskIoPriorityScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                501,
                65_536,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册音轨失败"
    );

    let tick1 = sched.schedule_tick();
    assert!(!tick1.dispatched_batches.is_empty(), "应存在在途旧代次批次");
    let stale_batch_id = tick1.dispatched_batches[0].batch_id;
    let stale_bytes = tick1.dispatched_batches[0].total_bytes;

    let new_epoch = match sched.seek_track(StreamTrackId(1), 32_768, None) {
        Ok(ep) => ep,
        Err(e) => {
            assert!(false, "跳转定位失败：{}", e);
            return;
        }
    };
    assert_eq!(new_epoch, 2, "跳转后环形缓存代次应递增为 2");

    let disp = match sched.complete_io_batch(stale_batch_id, stale_bytes) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理旧代次回写不应报错：{}", e);
            return;
        }
    };
    assert_eq!(
        disp,
        CompletionDisposition::DiscardedStaleEpoch {
            batch_epoch: 1,
            current_epoch: 2
        },
        "旧代次在途回写必须被精确丢弃，禁止污染新跳转窗口"
    );

    let tick2 = sched.schedule_tick();
    assert!(
        tick2
            .dispatched_batches
            .iter()
            .any(|b| b.epoch == 2 && b.start_chunk_index == 32),
        "跳转后下个调度周期应立即针对第 32 块（32768 帧）发起新代次预读"
    );
    assert_eq!(
        sched.telemetry().total_stale_discarded,
        1,
        "遥测应记录 1 次过期回写丢弃"
    );
}

#[test]
fn test_loop_boundary_prewarming_eliminates_wraparound_dropout() {
    let mut cfg = base_config();
    cfg.prefetch_lead_chunks = 4;
    cfg.high_watermark_slots = 4;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                601,
                16_384,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册音轨失败"
    );
    assert!(
        sched
            .set_track_loop(
                StreamTrackId(1),
                Some(LoopFrameRange {
                    start_frame: 1024,
                    end_frame: 3072,
                }),
            )
            .is_ok(),
        "设置合法循环区间应成功"
    );
    assert!(
        sched.seek_track(StreamTrackId(1), 2048, None).is_ok(),
        "定位至循环尾块应成功"
    );

    let tick1 = sched.schedule_tick();
    let mut loaded_chunks = Vec::new();
    for batch in &tick1.dispatched_batches {
        for offset in 0..batch.chunk_count {
            loaded_chunks.push(batch.start_chunk_index + offset as u64);
        }
        assert!(
            sched
                .complete_io_batch(batch.batch_id, batch.total_bytes)
                .is_ok(),
            "完成循环预热批次应成功"
        );
    }
    assert!(
        loaded_chunks.contains(&2) && loaded_chunks.contains(&1),
        "循环边界前瞻应同时预热当前尾块（块 2）与回绕起点块（块 1）"
    );

    let res = match sched.consume_audio_frames(StreamTrackId(1), 1536) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "跨越循环边界消费失败：{}", e);
            return;
        }
    };
    assert!(res.wrapped_loop, "消费 1536 帧应跨越循环尾端并回绕");
    assert!(!res.underrun_occurred, "循环预热后跨越接缝应实现零欠载");
    assert_eq!(
        res.new_cursor_frame, 1536,
        "回绕后游标应准确落在 1024 + 512 = 1536"
    );
}

#[test]
fn test_reverse_playback_prefetch_direction() {
    let mut sched = match DiskIoPriorityScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    let mut reg = stereo_track(1, 701, 16_384, TrackPriorityClass::CriticalActive);
    reg.start_frame = 4095;
    reg.direction = PlaybackDirection::Reverse;
    assert!(sched.register_track(reg).is_ok(), "注册倒放音轨应成功");

    let tick1 = sched.schedule_tick();
    assert!(
        !tick1.dispatched_batches.is_empty(),
        "倒放轨道应生成预读任务"
    );
    for batch in &tick1.dispatched_batches {
        assert!(
            sched
                .complete_io_batch(batch.batch_id, batch.total_bytes)
                .is_ok(),
            "完成倒放预读批次失败"
        );
    }

    let c = match sched.consume_audio_frames(StreamTrackId(1), 1500) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "倒放消费音频帧失败：{}", e);
            return;
        }
    };
    assert!(!c.underrun_occurred, "倒放预读完整时不应发生欠载");
    assert_eq!(c.frames_delivered, 1500, "倒放应完整交付 1500 帧");
    assert_eq!(
        c.new_cursor_frame, 2595,
        "倒放游标应准确递减至 4095 - 1500 = 2595"
    );
}

#[test]
fn test_contiguous_chunk_coalescing_reduces_io_ops() {
    let mut cfg = base_config();
    cfg.media_class = StorageMediaClass::HddMechanical;
    cfg.max_coalesce_chunks = 4;
    cfg.prefetch_lead_chunks = 4;
    cfg.high_watermark_slots = 4;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                801,
                32_768,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册音轨失败"
    );

    let tick1 = sched.schedule_tick();
    assert_eq!(
        tick1.dispatched_batches.len(),
        1,
        "机械硬盘下 4 个连续块应当合并为 1 次顺序读取批次"
    );
    assert_eq!(
        tick1.dispatched_batches[0].chunk_count, 4,
        "合并批次应包含 4 个连续分块"
    );
    assert_eq!(
        tick1.dispatched_batches[0].total_bytes,
        4 * 8192,
        "合并批次总字节数应等于 4 块之和"
    );
    assert_eq!(
        sched.telemetry().total_coalesced_batches,
        1,
        "遥测应统计 1 次合并批次"
    );
}

#[test]
fn test_io_failure_retry_and_permanent_fault_plus_chinese_diagnostics() {
    let mut cfg = base_config();
    cfg.max_inflight_io_ops = 1;
    cfg.max_coalesce_chunks = 1;
    cfg.max_io_retries = 1;
    let mut sched = match DiskIoPriorityScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };

    assert!(
        sched
            .register_track(stereo_track(
                1,
                901,
                16_384,
                TrackPriorityClass::CriticalActive
            ))
            .is_ok(),
        "注册音轨失败"
    );

    let tick1 = sched.schedule_tick();
    let batch1 = tick1.dispatched_batches[0].batch_id;
    let fail1 = match sched.fail_io_batch(batch1, "磁盘扇区瞬时超时") {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "记录首次失败不应报错：{}", e);
            return;
        }
    };
    assert_eq!(
        fail1,
        FailureDisposition::RequeuedForRetry {
            retry_count: 1,
            chunks_requeued: 1
        },
        "首次读取失败应进入高优重试队列"
    );

    let tick2 = sched.schedule_tick();
    let batch2 = tick2.dispatched_batches[0].batch_id;
    let fail2 = match sched.fail_io_batch(batch2, "磁盘持续坏道无法读取") {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "记录第二次失败不应报错：{}", e);
            return;
        }
    };
    assert_eq!(
        fail2,
        FailureDisposition::MarkedFaulted { chunks_faulted: 1 },
        "重试耗尽后应将槽位标记为故障"
    );

    let underrun = match sched.consume_audio_frames(StreamTrackId(1), 512) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "欠载消费不应中断音频线程：{}", e);
            return;
        }
    };
    assert!(
        underrun.underrun_occurred,
        "读取故障块时应触发欠载与静音补零"
    );
    assert_eq!(underrun.frames_zero_filled, 512, "欠载应补零 512 帧");
    assert_eq!(
        underrun.watermark_after,
        RingWatermarkLevel::UnderrunRisk,
        "空环欠载后水位应为欠载风险"
    );

    let checksum_a = compute_chunk_checksum(901, 0, 1024, 1, 8192);
    let checksum_b = compute_chunk_checksum(901, 0, 1024, 2, 8192);
    assert_ne!(checksum_a, checksum_b, "不同代次的块校验摘要应具有区分度");

    let summary = sched.format_chinese_diagnostic_summary();
    assert!(
        summary.contains("磁盘流式预读调度诊断报告"),
        "诊断摘要应包含简体中文标题"
    );
    assert!(
        summary.contains("故障次数：1"),
        "诊断摘要应反映故障次数统计"
    );
    assert!(
        !sched.diagnostic_events().is_empty(),
        "诊断事件流应记录重试、故障与欠载事件"
    );
}
