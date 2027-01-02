use std::collections::BTreeMap;

use super::{
    AudioBlockTelemetryFrame, BallisticsProfile, ChannelMeterReading, MeterBridgeError,
    MeterBridgeSpecConfig, MeterBridgeUiEngine, PublishOutcome, RingOverflowPolicy,
    SpscTelemetryRing, TrackMeterSnapshot, UiRefreshRateHz, UiTickReport,
};

fn make_reading(
    peak_dbfs: f64,
    rms_dbfs: f64,
    true_peak_dbtp: f64,
    clip_latched: bool,
    clip_sample_count: u32,
    gain_reduction_db: f64,
) -> ChannelMeterReading {
    ChannelMeterReading {
        peak_dbfs,
        rms_dbfs,
        true_peak_dbtp,
        clip_latched,
        clip_sample_count,
        gain_reduction_db,
    }
}

fn make_single_track_frame(
    sequence_id: u64,
    audio_time_us: u64,
    track_id: u32,
    channels: Vec<ChannelMeterReading>,
) -> AudioBlockTelemetryFrame {
    let mut tracks = BTreeMap::new();
    tracks.insert(track_id, TrackMeterSnapshot { track_id, channels });
    AudioBlockTelemetryFrame {
        sequence_id,
        audio_time_us,
        block_span_count: 1,
        tracks,
    }
}

#[test]
fn test_multi_block_peak_preserving_merge() -> Result<(), String> {
    let cfg = MeterBridgeSpecConfig::studio_default();
    let mut ring = SpscTelemetryRing::new(cfg).map_err(|e| e.to_string())?;

    let f1 = make_single_track_frame(
        1,
        2_666,
        10,
        vec![
            make_reading(-12.0, -18.0, -11.5, false, 0, 2.5),
            make_reading(-14.0, -20.0, -13.2, false, 0, 1.0),
        ],
    );
    let f2 = make_single_track_frame(
        2,
        5_333,
        10,
        vec![
            make_reading(-1.2, -10.5, 0.3, true, 4, 6.0),
            make_reading(-9.0, -15.0, -8.5, false, 0, 3.5),
        ],
    );
    let f3 = make_single_track_frame(
        3,
        8_000,
        10,
        vec![
            make_reading(-24.0, -30.0, -23.0, false, 0, 0.5),
            make_reading(-6.0, -12.0, -5.8, true, 2, 4.0),
        ],
    );

    ring.publish_nonblocking(f1).map_err(|e| e.to_string())?;
    ring.publish_nonblocking(f2).map_err(|e| e.to_string())?;
    ring.publish_nonblocking(f3).map_err(|e| e.to_string())?;

    let merged = ring
        .drain_coalesced_for_ui()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("期望排空后得到聚合遥测快照，但结果为空"))?;

    assert_eq!(merged.sequence_id, 3, "聚合后的序列号应取最新音频块序列号");
    assert_eq!(
        merged.audio_time_us, 8_000,
        "聚合后的时间戳应取最新音频块时间"
    );
    assert_eq!(
        merged.block_span_count, 3,
        "聚合后的跨块数量应等于三个音频块"
    );

    let track = merged
        .tracks
        .get(&10)
        .ok_or_else(|| String::from("聚合结果缺少音轨 10"))?;
    assert!(
        (track.channels[0].peak_dbfs - (-1.2)).abs() < 1e-9,
        "左声道峰值应保留跨块最大值"
    );
    assert!(
        (track.channels[0].rms_dbfs - (-10.5)).abs() < 1e-9,
        "左声道均方根应保留跨块最大值"
    );
    assert!(
        (track.channels[0].true_peak_dbtp - 0.3).abs() < 1e-9,
        "左声道真峰值应保留跨块最大值"
    );
    assert!(track.channels[0].clip_latched, "左声道瞬态削波锁存不可丢失");
    assert_eq!(
        track.channels[0].clip_sample_count, 4,
        "左声道削波采样计数应准确累加"
    );
    assert!(
        (track.channels[0].gain_reduction_db - 6.0).abs() < 1e-9,
        "左声道增益衰减应保留跨块最大值"
    );
    assert!(track.channels[1].clip_latched, "右声道削波锁存应被保留");
    assert_eq!(
        track.channels[1].clip_sample_count, 2,
        "右声道削波采样计数应为 2"
    );
    Ok(())
}

#[test]
fn test_clip_latch_persistence_and_clear() -> Result<(), String> {
    let cfg = MeterBridgeSpecConfig::studio_default();
    let mut ring = SpscTelemetryRing::new(cfg.clone()).map_err(|e| e.to_string())?;
    let mut ui = MeterBridgeUiEngine::new(cfg).map_err(|e| e.to_string())?;

    let mut tracks = BTreeMap::new();
    tracks.insert(
        1,
        TrackMeterSnapshot {
            track_id: 1,
            channels: vec![make_reading(0.2, -6.0, 0.5, false, 3, 1.0)],
        },
    );
    tracks.insert(
        2,
        TrackMeterSnapshot {
            track_id: 2,
            channels: vec![make_reading(-3.0, -9.0, 0.1, false, 1, 0.0)],
        },
    );
    ring.publish_nonblocking(AudioBlockTelemetryFrame {
        sequence_id: 1,
        audio_time_us: 2_666,
        block_span_count: 1,
        tracks,
    })
    .map_err(|e| e.to_string())?;

    let first_tick = ui
        .advance_ui_tick(&mut ring, 20.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(snap1) = first_tick else {
        return Err(String::from("首帧步进超过刷新周期，理应触发渲染"));
    };
    assert!(
        snap1.active_clip_tracks.contains(&1) && snap1.active_clip_tracks.contains(&2),
        "峰值或真峰值越过 0 dBFS 时必须自动触发削波锁存"
    );

    ring.publish_nonblocking(make_single_track_frame(
        2,
        20_000,
        1,
        vec![make_reading(-48.0, -54.0, -47.0, false, 0, 0.0)],
    ))
    .map_err(|e| e.to_string())?;

    let second_tick = ui
        .advance_ui_tick(&mut ring, 20.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(snap2) = second_tick else {
        return Err(String::from("第二帧理应触发渲染"));
    };
    assert!(
        snap2.active_clip_tracks.contains(&1),
        "低电平后续音频块不得自动清除已锁存的削波状态"
    );

    ui.clear_track_clip_latch(1).map_err(|e| e.to_string())?;
    let third_tick = ui
        .advance_ui_tick(&mut ring, 20.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(snap3) = third_tick else {
        return Err(String::from("清除单轨锁存后理应正常渲染"));
    };
    assert!(
        !snap3.active_clip_tracks.contains(&1),
        "清除音轨 1 削波锁存后不应再标记削波"
    );
    assert!(
        snap3.active_clip_tracks.contains(&2),
        "清除音轨 1 不得误清音轨 2 的削波锁存"
    );

    let cleared = ui.clear_all_clip_latches();
    assert_eq!(cleared, 1, "全局清除应返回实际被清除的削波音轨数");
    Ok(())
}

#[test]
fn test_ballistics_fallback_and_peak_hold_curve() -> Result<(), String> {
    let mut cfg = MeterBridgeSpecConfig::studio_default();
    cfg.ballistics = BallisticsProfile {
        peak_fall_db_per_sec: 20.0,
        rms_fall_db_per_sec: 10.0,
        gain_reduction_release_db_per_sec: 15.0,
        peak_hold_ms: 500,
        floor_db: -96.0,
        clip_threshold_dbfs: 0.0,
    };

    let mut ring = SpscTelemetryRing::new(cfg.clone()).map_err(|e| e.to_string())?;
    let mut ui = MeterBridgeUiEngine::new(cfg).map_err(|e| e.to_string())?;

    ring.publish_nonblocking(make_single_track_frame(
        1,
        1_000,
        7,
        vec![make_reading(-6.0, -12.0, -5.5, false, 0, 9.0)],
    ))
    .map_err(|e| e.to_string())?;

    let tick1 = ui
        .advance_ui_tick(&mut ring, 20.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(s1) = tick1 else {
        return Err(String::from("起音帧理应渲染"));
    };
    let ch1 = s1
        .tracks
        .get(&7)
        .ok_or_else(|| String::from("缺少音轨 7"))?
        .channels[0];
    assert!(
        (ch1.display_peak_dbfs - (-6.0)).abs() < 1e-9,
        "峰值表应瞬时响应起音电平"
    );
    assert!(
        (ch1.peak_hold_dbfs - (-6.0)).abs() < 1e-9,
        "峰值保持指示线应锁定起音峰值"
    );

    let tick2 = ui
        .advance_ui_tick(&mut ring, 250.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(s2) = tick2 else {
        return Err(String::from("衰减期首帧理应渲染"));
    };
    let ch2 = s2
        .tracks
        .get(&7)
        .ok_or_else(|| String::from("缺少音轨 7"))?
        .channels[0];
    assert!(
        (ch2.display_peak_dbfs - (-11.0)).abs() < 1e-6,
        "250 毫秒按 20 dB/s 衰减应精确下降 5 dB 至 -11 dBFS"
    );
    assert!(
        (ch2.display_rms_dbfs - (-14.5)).abs() < 1e-6,
        "均方根按 10 dB/s 衰减 250 毫秒应下降 2.5 dB"
    );
    assert!(
        (ch2.display_gain_reduction_db - 5.25).abs() < 1e-6,
        "增益衰减按 15 dB/s 释放 250 毫秒应从 9.0 降至 5.25 dB"
    );
    assert!(
        (ch2.peak_hold_dbfs - (-6.0)).abs() < 1e-9,
        "500 毫秒峰值保持期内峰值保持线不得提前回落"
    );

    let tick3 = ui
        .advance_ui_tick(&mut ring, 500.0)
        .map_err(|e| e.to_string())?;
    let UiTickReport::Rendered(s3) = tick3 else {
        return Err(String::from("峰值保持到期帧理应渲染"));
    };
    let ch3 = s3
        .tracks
        .get(&7)
        .ok_or_else(|| String::from("缺少音轨 7"))?
        .channels[0];
    assert!(
        (ch3.peak_hold_dbfs - (-11.0)).abs() < 1e-6,
        "剩余 250 毫秒保持期结束后，额外 250 毫秒应使峰值保持线按 20 dB/s 回落 5 dB"
    );
    Ok(())
}

#[test]
fn test_ui_refresh_rate_downsampling_throttling() -> Result<(), String> {
    let rates = [
        (UiRefreshRateHz::Hz30, 30u16, 15.0, 20.0),
        (UiRefreshRateHz::Hz60, 60u16, 8.0, 10.0),
        (UiRefreshRateHz::Hz120, 120u16, 4.0, 5.0),
    ];

    for (rate, expected_hz, short_step_ms, second_step_ms) in rates {
        let mut cfg = MeterBridgeSpecConfig::studio_default();
        cfg.ui_refresh_rate = rate;
        let mut ring = SpscTelemetryRing::new(cfg.clone()).map_err(|e| e.to_string())?;
        let mut ui = MeterBridgeUiEngine::new(cfg).map_err(|e| e.to_string())?;

        ring.publish_nonblocking(make_single_track_frame(
            1,
            2_666,
            1,
            vec![make_reading(-10.0, -14.0, -9.8, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;

        let skip_report = ui
            .advance_ui_tick(&mut ring, short_step_ms)
            .map_err(|e| e.to_string())?;
        match skip_report {
            UiTickReport::ThrottledSkipped {
                pending_ring_slots, ..
            } => {
                assert_eq!(
                    pending_ring_slots, 1,
                    "帧率节流跳过渲染时应保留环形缓冲内待聚合快照"
                );
            }
            UiTickReport::Rendered(_) => {
                return Err(String::from("未达到目标刷新周期前不应提前触发界面渲染"));
            }
        }

        ring.publish_nonblocking(make_single_track_frame(
            2,
            5_333,
            1,
            vec![make_reading(-3.0, -8.0, -2.5, false, 0, 2.0)],
        ))
        .map_err(|e| e.to_string())?;

        let render_report = ui
            .advance_ui_tick(&mut ring, second_step_ms)
            .map_err(|e| e.to_string())?;
        let UiTickReport::Rendered(snap) = render_report else {
            return Err(String::from("累计时长达到刷新周期后必须触发渲染"));
        };
        assert_eq!(
            snap.target_refresh_hz, expected_hz,
            "渲染快照刷新率应与配置一致"
        );
        assert_eq!(
            snap.drained_audio_blocks, 2,
            "节流到期后应一次性聚合排空两个音频块"
        );
        assert!(
            snap.diagnostic_summary.contains("电平表桥第 1 帧已渲染"),
            "渲染诊断摘要必须包含简体中文帧状态信息"
        );
    }
    Ok(())
}

#[test]
fn test_ring_overflow_policies_and_backpressure_stats() -> Result<(), String> {
    let mut cfg_drop = MeterBridgeSpecConfig::studio_default();
    cfg_drop.ring_capacity_slots = 2;
    cfg_drop.overflow_policy = RingOverflowPolicy::DropNewestPreserveHistory;
    let mut ring_drop = SpscTelemetryRing::new(cfg_drop).map_err(|e| e.to_string())?;
    ring_drop
        .publish_nonblocking(make_single_track_frame(
            1,
            1_000,
            1,
            vec![make_reading(-12.0, -16.0, -11.8, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    ring_drop
        .publish_nonblocking(make_single_track_frame(
            2,
            2_000,
            1,
            vec![make_reading(-10.0, -14.0, -9.8, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    let drop_res = ring_drop
        .publish_nonblocking(make_single_track_frame(
            3,
            3_000,
            1,
            vec![make_reading(-2.0, -6.0, -1.8, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        drop_res,
        PublishOutcome::DroppedNewest { sequence_id: 3 },
        "丢弃新帧策略满环时应返回 DroppedNewest"
    );
    assert_eq!(
        ring_drop.backpressure_stats().dropped_newest_total,
        1,
        "背压统计应记录 1 次丢弃新帧"
    );

    let mut cfg_overwrite = MeterBridgeSpecConfig::studio_default();
    cfg_overwrite.ring_capacity_slots = 2;
    cfg_overwrite.overflow_policy = RingOverflowPolicy::OverwriteOldestKeepLatest;
    let mut ring_ov = SpscTelemetryRing::new(cfg_overwrite).map_err(|e| e.to_string())?;
    ring_ov
        .publish_nonblocking(make_single_track_frame(
            10,
            1_000,
            1,
            vec![make_reading(-18.0, -22.0, -17.5, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    ring_ov
        .publish_nonblocking(make_single_track_frame(
            11,
            2_000,
            1,
            vec![make_reading(-12.0, -16.0, -11.5, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    let ov_res = ring_ov
        .publish_nonblocking(make_single_track_frame(
            12,
            3_000,
            1,
            vec![make_reading(-4.0, -8.0, -3.5, false, 0, 0.0)],
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        ov_res,
        PublishOutcome::OverwrittenOldest {
            evicted_sequence_id: 10,
            slot_index: 0,
        },
        "覆盖最旧策略满环时应淘汰序列号 10"
    );
    assert_eq!(
        ring_ov.backpressure_stats().overwritten_oldest_total,
        1,
        "背压统计应记录 1 次覆盖最旧槽位"
    );

    let mut cfg_coalesce = MeterBridgeSpecConfig::studio_default();
    cfg_coalesce.ring_capacity_slots = 2;
    cfg_coalesce.overflow_policy = RingOverflowPolicy::CoalesceIntoTailPeakPreserve;
    let mut ring_co = SpscTelemetryRing::new(cfg_coalesce).map_err(|e| e.to_string())?;
    ring_co
        .publish_nonblocking(make_single_track_frame(
            20,
            1_000,
            1,
            vec![make_reading(-15.0, -20.0, -14.5, false, 0, 1.0)],
        ))
        .map_err(|e| e.to_string())?;
    ring_co
        .publish_nonblocking(make_single_track_frame(
            21,
            2_000,
            1,
            vec![make_reading(-8.0, -12.0, -7.5, false, 0, 2.0)],
        ))
        .map_err(|e| e.to_string())?;
    let co_res = ring_co
        .publish_nonblocking(make_single_track_frame(
            22,
            3_000,
            1,
            vec![make_reading(-1.0, -7.0, 0.2, true, 2, 5.0)],
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(
        co_res,
        PublishOutcome::CoalescedIntoTail {
            merged_block_span: 2,
            slot_index: 1,
        },
        "尾部保峰合并策略满环时应将新帧并入尾部槽位"
    );
    assert_eq!(
        ring_co.backpressure_stats().coalesced_tail_total,
        1,
        "背压统计应记录 1 次尾部保峰合并"
    );
    let drained = ring_co
        .drain_coalesced_for_ui()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("排空保峰合并环不应为空"))?;
    assert_eq!(
        drained.block_span_count, 3,
        "尾部合并后总跨块数应保留全部三个音频块"
    );
    assert!(
        drained.tracks[&1].channels[0].clip_latched,
        "满环尾部保峰合并不得丢失削波锁存事件"
    );
    Ok(())
}

#[test]
fn test_invalid_channel_count_and_layout_mismatch_rejected() -> Result<(), String> {
    let cfg = MeterBridgeSpecConfig::studio_default();
    let mut ring = SpscTelemetryRing::new(cfg.clone()).map_err(|e| e.to_string())?;

    let zero_ch = make_single_track_frame(1, 1_000, 5, Vec::new());
    let err_zero = ring.publish_nonblocking(zero_ch);
    assert!(
        matches!(
            err_zero,
            Err(MeterBridgeError::InvalidChannelCount {
                track_id: 5,
                channel_count: 0,
                max_allowed: 12
            })
        ),
        "零通道音轨快照必须被拦截"
    );

    let mut too_many = Vec::new();
    for _ in 0..13 {
        too_many.push(make_reading(-20.0, -24.0, -19.5, false, 0, 0.0));
    }
    let err_many = ring.publish_nonblocking(make_single_track_frame(2, 2_000, 6, too_many));
    assert!(
        matches!(
            err_many,
            Err(MeterBridgeError::InvalidChannelCount {
                track_id: 6,
                channel_count: 13,
                max_allowed: 12
            })
        ),
        "超出单轨通道数上限的快照必须被拦截"
    );

    let err_nan = ring.publish_nonblocking(make_single_track_frame(
        3,
        3_000,
        8,
        vec![make_reading(f64::NAN, -18.0, -12.0, false, 0, 0.0)],
    ));
    assert!(
        matches!(err_nan, Err(MeterBridgeError::InvalidSampleMetric { .. })),
        "非有限峰值电平必须被指标校验拦截"
    );

    let err_neg_gr = ring.publish_nonblocking(make_single_track_frame(
        4,
        4_000,
        8,
        vec![make_reading(-12.0, -18.0, -11.0, false, 0, -1.5)],
    ));
    assert!(
        matches!(
            err_neg_gr,
            Err(MeterBridgeError::InvalidSampleMetric { .. })
        ),
        "负值增益衰减量必须被拦截"
    );

    ring.publish_nonblocking(make_single_track_frame(
        5,
        5_000,
        9,
        vec![make_reading(-12.0, -18.0, -11.5, false, 0, 0.0)],
    ))
    .map_err(|e| e.to_string())?;
    ring.publish_nonblocking(make_single_track_frame(
        6,
        6_000,
        9,
        vec![
            make_reading(-10.0, -15.0, -9.5, false, 0, 0.0),
            make_reading(-11.0, -16.0, -10.5, false, 0, 0.0),
        ],
    ))
    .map_err(|e| e.to_string())?;
    let mismatch = ring.drain_coalesced_for_ui();
    assert!(
        matches!(
            mismatch,
            Err(MeterBridgeError::ChannelLayoutMismatch {
                track_id: 9,
                expected: 1,
                actual: 2
            })
        ),
        "同一音轨跨块通道布局不一致时必须返回通道布局不匹配错误"
    );

    let mut ui = MeterBridgeUiEngine::new(cfg).map_err(|e| e.to_string())?;
    let bad_dt = ui.advance_ui_tick(&mut ring, -5.0);
    assert!(
        matches!(bad_dt, Err(MeterBridgeError::InvalidElapsedTime { .. })),
        "负帧步进时长必须被拦截"
    );
    Ok(())
}

#[test]
fn test_config_validation_and_zero_blocking_contract() -> Result<(), String> {
    let mut bad_cap = MeterBridgeSpecConfig::studio_default();
    bad_cap.ring_capacity_slots = 12;
    assert!(
        matches!(
            SpscTelemetryRing::new(bad_cap),
            Err(MeterBridgeError::InvalidRingCapacity { capacity: 12 })
        ),
        "非 2 次幂环形容量必须被拒绝"
    );

    let mut bad_tracks = MeterBridgeSpecConfig::studio_default();
    bad_tracks.max_tracks = 0;
    assert!(
        matches!(
            SpscTelemetryRing::new(bad_tracks),
            Err(MeterBridgeError::InvalidTrackLimit { max_tracks: 0 })
        ),
        "零音轨上限配置必须被拒绝"
    );

    let mut bad_timing = MeterBridgeSpecConfig::studio_default();
    bad_timing.audio_block_frames = 0;
    assert!(
        matches!(
            SpscTelemetryRing::new(bad_timing),
            Err(MeterBridgeError::InvalidAudioTiming { .. })
        ),
        "非法音频块帧数必须被拒绝"
    );

    let mut bad_ballistics = MeterBridgeSpecConfig::studio_default();
    bad_ballistics.ballistics.peak_fall_db_per_sec = 0.0;
    assert!(
        matches!(
            SpscTelemetryRing::new(bad_ballistics),
            Err(MeterBridgeError::InvalidBallistics { .. })
        ),
        "零弹道衰减速率必须被拒绝"
    );

    let cfg = MeterBridgeSpecConfig::studio_default();
    let ring = SpscTelemetryRing::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(ring.config().ring_capacity_slots, 16, "默认容量应为 16 槽");
    let contract = ring.publish_contract();
    assert!(
        contract.is_single_producer_single_consumer,
        "契约必须声明单生产单消费模型"
    );
    assert!(
        contract.uses_power_of_two_bitmask,
        "契约必须声明 2 次幂位掩码索引"
    );
    assert_eq!(
        contract.audio_thread_mutex_count, 0,
        "音频线程发布路径互斥锁数量必须严格为零"
    );
    assert!(
        (contract.nominal_blocks_per_ui_frame - 6.25).abs() < 1e-6,
        "48000 赫兹 128 帧音频块对应 60 赫兹界面的名义降采样比应为 6.25"
    );
    assert!(
        contract
            .contract_summary
            .contains("单生产单消费无锁环形遥测契约"),
        "零阻塞发布契约摘要必须为简体中文"
    );
    Ok(())
}

#[test]
fn test_track_limit_and_unknown_track_clear_guard() -> Result<(), String> {
    let mut cfg = MeterBridgeSpecConfig::studio_default();
    cfg.max_tracks = 1;
    let mut ring = SpscTelemetryRing::new(cfg.clone()).map_err(|e| e.to_string())?;

    let mut tracks = BTreeMap::new();
    tracks.insert(
        1,
        TrackMeterSnapshot {
            track_id: 1,
            channels: vec![make_reading(-10.0, -14.0, -9.8, false, 0, 0.0)],
        },
    );
    tracks.insert(
        2,
        TrackMeterSnapshot {
            track_id: 2,
            channels: vec![make_reading(-12.0, -16.0, -11.5, false, 0, 0.0)],
        },
    );
    let over_limit = ring.publish_nonblocking(AudioBlockTelemetryFrame {
        sequence_id: 1,
        audio_time_us: 2_666,
        block_span_count: 1,
        tracks,
    });
    assert!(
        matches!(
            over_limit,
            Err(MeterBridgeError::TrackLimitExceeded {
                current: 2,
                max_tracks: 1
            })
        ),
        "超出最大音轨数上限的遥测帧必须被拦截"
    );

    let mut ui = MeterBridgeUiEngine::new(cfg).map_err(|e| e.to_string())?;
    let unknown = ui.clear_track_clip_latch(999);
    match unknown {
        Err(err) => {
            let msg = err.to_string();
            assert!(
                msg.contains("未找到编号为 999 的音轨电平状态"),
                "错误文案必须为简体中文并明确指出缺失音轨编号"
            );
        }
        Ok(()) => {
            return Err(String::from("清除不存在音轨的削波锁存理应返回错误"));
        }
    }
    Ok(())
}
