use super::*;

fn default_budget() -> BandwidthBudgetSpec {
    BandwidthBudgetSpec {
        max_bytes_per_tick: 65_536,
        max_requests_per_tick: 4,
        max_concurrent_inflight_requests: 8,
        max_inflight_bytes: 262_144,
    }
}

fn sample_track_spec(track_id: u32, name: &str, priority: StreamPriority) -> TrackStreamSpec {
    TrackStreamSpec {
        track_id,
        name: name.to_string(),
        priority,
        sample_rate_hz: 48_000,
        channels: 2,
        bytes_per_sample: 4,
        total_frames: 48_000,
        ring_capacity_frames: 4_096,
        low_watermark_frames: 1_024,
        high_watermark_frames: 3_072,
        prefetch_block_frames: 1_024,
        fade_out_frames: 128,
        fade_in_frames: 256,
        recovery_threshold_frames: 1_024,
        loop_region: None,
    }
}

#[test]
fn validation_rejects_invalid_budget_and_track_specs() {
    let bad_budget = BandwidthBudgetSpec {
        max_bytes_per_tick: 0,
        max_requests_per_tick: 2,
        max_concurrent_inflight_requests: 4,
        max_inflight_bytes: 4_096,
    };
    let err = DiskStreamingRingEngine::new(bad_budget);
    assert!(matches!(err, Err(DiskStreamingError::InvalidBudgetSpec(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("带宽预算规范非法"));
    }

    let mut engine = match DiskStreamingRingEngine::new(default_budget()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let mut bad_track = sample_track_spec(1, "主唱轨", StreamPriority::Critical);
    bad_track.low_watermark_frames = 3_072;
    bad_track.high_watermark_frames = 2_048;
    let track_err = engine.register_track(bad_track);
    assert!(matches!(
        track_err,
        Err(DiskStreamingError::InvalidTrackSpec(_))
    ));
    if let Err(e) = track_err {
        assert!(e.to_string().contains("水位线"));
    }

    let mut bad_loop_track = sample_track_spec(2, "贝斯轨", StreamPriority::High);
    bad_loop_track.loop_region = Some(LoopRegionSpec {
        start_frame: 2_000,
        end_frame: 1_000,
        enabled: true,
    });
    let loop_err = engine.register_track(bad_loop_track);
    assert!(matches!(
        loop_err,
        Err(DiskStreamingError::InvalidLoopRegion(_))
    ));
    if let Err(e) = loop_err {
        assert!(e.to_string().contains("循环区间配置非法"));
    }
}

#[test]
fn watermark_triggers_prefetch_and_pauses_at_high_watermark() {
    let mut engine = match DiskStreamingRingEngine::new(default_budget()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let spec = sample_track_spec(10, "钢琴主轨", StreamPriority::Critical);
    assert!(engine.register_track(spec).is_ok());

    for _ in 0..3 {
        let plan = engine.schedule_prefetch_tick();
        assert_eq!(plan.dispatched_requests.len(), 1);
        let req_id = plan.dispatched_requests[0].request_id;
        let frames = plan.dispatched_requests[0].total_frames;
        let outcome = engine.complete_io_request(req_id, frames);
        assert!(matches!(outcome, Ok(IoCompletionOutcome::Committed { .. })));
    }

    let snap = match engine.track_snapshot(10) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取快照失败: {}", e);
            return;
        }
    };
    assert_eq!(snap.buffered_frames, 3_072);
    assert_eq!(snap.watermark_zone, WatermarkZone::HighPaused);
    assert!(!snap.prefetch_active);
    assert!(snap.bank_swap_count >= 1);
    assert_eq!(snap.bank_role, BufferBankRole::BackReadFrontPrefetch);

    let paused_plan = engine.schedule_prefetch_tick();
    assert!(paused_plan.dispatched_requests.is_empty());
    assert!(paused_plan.paused_high_watermark_tracks.contains(&10));

    assert!(engine.consume_audio_frames(10, 1_024).is_ok());
    let nominal_plan = engine.schedule_prefetch_tick();
    assert!(nominal_plan.dispatched_requests.is_empty());

    assert!(engine.consume_audio_frames(10, 1_024).is_ok());
    let snap_low = match engine.track_snapshot(10) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取快照失败: {}", e);
            return;
        }
    };
    assert_eq!(snap_low.buffered_frames, 1_024);
    assert_eq!(snap_low.watermark_zone, WatermarkZone::LowTrigger);
    assert!(snap_low.prefetch_active);

    let refill_plan = engine.schedule_prefetch_tick();
    assert_eq!(refill_plan.dispatched_requests.len(), 1);
    assert_eq!(refill_plan.dispatched_requests[0].total_frames, 1_024);
}

#[test]
fn loop_boundary_seamless_cross_segment_prefetch() {
    let mut engine = match DiskStreamingRingEngine::new(default_budget()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut spec = sample_track_spec(20, "鼓组循环轨", StreamPriority::High);
    spec.loop_region = Some(LoopRegionSpec {
        start_frame: 4_000,
        end_frame: 5_000,
        enabled: true,
    });
    assert!(engine.register_track(spec).is_ok());
    assert!(engine.seek_track(20, 4_600).is_ok());

    let plan = engine.schedule_prefetch_tick();
    assert_eq!(plan.dispatched_requests.len(), 1);
    let req = &plan.dispatched_requests[0];
    assert!(req.crossed_loop_boundary);
    assert_eq!(req.total_frames, 1_024);
    assert_eq!(req.segments.len(), 2);
    assert_eq!(
        req.segments[0],
        ReadSegment {
            start_frame: 4_600,
            frame_count: 400,
            is_loop_wrapped: false,
        }
    );
    assert_eq!(
        req.segments[1],
        ReadSegment {
            start_frame: 4_000,
            frame_count: 624,
            is_loop_wrapped: true,
        }
    );

    let snap = match engine.track_snapshot(20) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取快照失败: {}", e);
            return;
        }
    };
    assert_eq!(snap.prefetch_cursor_frame, 4_624);
    assert_eq!(snap.loop_wrap_prefetch_count, 1);

    assert!(engine.update_loop_region(20, None).is_ok());
    let loop_len = LoopRegionSpec {
        start_frame: 100,
        end_frame: 300,
        enabled: true,
    }
    .length_frames();
    assert_eq!(loop_len, 200);
}

#[test]
fn seek_increments_generation_and_discards_stale_io_completions() {
    let mut engine = match DiskStreamingRingEngine::new(default_budget()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(
        engine
            .register_track(sample_track_spec(1, "主旋律", StreamPriority::Critical))
            .is_ok()
    );
    assert!(
        engine
            .register_track(sample_track_spec(2, "和声铺底", StreamPriority::Normal))
            .is_ok()
    );

    let initial_generation = engine.transport_generation();
    assert_eq!(initial_generation, 1);

    let plan = engine.schedule_prefetch_tick();
    assert_eq!(plan.dispatched_requests.len(), 2);
    let old_req_1 = plan.dispatched_requests[0].request_id;
    let old_req_2 = plan.dispatched_requests[1].request_id;
    assert_eq!(
        engine.request_status(old_req_1),
        Some(IoRequestStatus::InFlight)
    );

    let seek_report = match engine.seek_all(12_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "全局跳转失败: {}", e);
            return;
        }
    };
    assert_eq!(seek_report.new_generation, 2);
    assert_eq!(seek_report.cancelled_request_ids.len(), 2);
    assert!(seek_report.released_inflight_bytes > 0);
    assert!(seek_report.summary.contains("世代号递增至 2"));
    assert_eq!(
        engine.request_status(old_req_1),
        Some(IoRequestStatus::CancelledStale)
    );

    let stale_completion = match engine.complete_io_request(old_req_1, 1_024) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "结算旧请求出错: {}", e);
            return;
        }
    };
    match stale_completion {
        IoCompletionOutcome::DiscardedStaleGeneration {
            request_id,
            request_generation,
            current_generation,
            diagnostic,
            ..
        } => {
            assert_eq!(request_id, old_req_1);
            assert_eq!(request_generation, 1);
            assert_eq!(current_generation, 2);
            assert!(diagnostic.contains("旧世代号"));
        }
        other => assert!(false, "不应提交旧世代数据: {:?}", other),
    }

    let stale_fail = engine.fail_io_request(old_req_2, "磁盘超时");
    assert!(matches!(
        stale_fail,
        Ok(IoCompletionOutcome::DiscardedStaleGeneration { .. })
    ));

    let snap_after = match engine.track_snapshot(1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取快照失败: {}", e);
            return;
        }
    };
    assert_eq!(snap_after.buffered_frames, 0);
    assert_eq!(snap_after.read_cursor_frame, 12_000);
    assert_eq!(snap_after.stale_discarded_count, 1);

    let out_of_range = engine.seek_all(99_999);
    assert!(matches!(
        out_of_range,
        Err(DiskStreamingError::SeekOutOfRange { .. })
    ));
}

#[test]
fn underrun_smooth_fade_out_silence_and_recovery_fade_in() {
    let mut engine = match DiskStreamingRingEngine::new(default_budget()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let spec = sample_track_spec(30, "弦乐群奏", StreamPriority::Critical);
    assert!(engine.register_track(spec).is_ok());

    let plan = engine.schedule_prefetch_tick();
    let req_id = plan.dispatched_requests[0].request_id;
    assert!(engine.complete_io_request(req_id, 200).is_ok());

    let underrun = match engine.consume_audio_frames(30, 512) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "音频消费失败: {}", e);
            return;
        }
    };
    assert!(underrun.underrun_triggered);
    assert_eq!(underrun.delivered_audio_frames, 200);
    assert_eq!(underrun.faded_out_frames, 128);
    assert_eq!(underrun.silence_padded_frames, 384);
    assert_eq!(underrun.gain_start, 1.0);
    assert_eq!(underrun.gain_end, 0.0);
    assert_eq!(underrun.fallback_state, UnderrunFallbackState::MutedSilence);
    assert!(underrun.diagnostic.is_some());

    let p2 = engine.schedule_prefetch_tick();
    assert!(
        engine
            .complete_io_request(p2.dispatched_requests[0].request_id, 512)
            .is_ok()
    );

    let still_muted = match engine.consume_audio_frames(30, 256) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "静音保持消费失败: {}", e);
            return;
        }
    };
    assert_eq!(still_muted.delivered_audio_frames, 0);
    assert_eq!(still_muted.silence_padded_frames, 256);
    assert_eq!(
        still_muted.fallback_state,
        UnderrunFallbackState::MutedSilence
    );

    let p3 = engine.schedule_prefetch_tick();
    assert!(
        engine
            .complete_io_request(p3.dispatched_requests[0].request_id, 1_024)
            .is_ok()
    );

    let fade_in_part1 = match engine.consume_audio_frames(30, 128) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "淡入恢复失败: {}", e);
            return;
        }
    };
    assert_eq!(fade_in_part1.delivered_audio_frames, 128);
    assert_eq!(fade_in_part1.fade_in_frames, 128);
    assert!(fade_in_part1.gain_end > 0.0 && fade_in_part1.gain_end < 1.0);
    assert_eq!(
        fade_in_part1.fallback_state,
        UnderrunFallbackState::RecoveringFadeIn {
            remaining_fade_frames: 128,
        }
    );

    let fade_in_part2 = match engine.consume_audio_frames(30, 128) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "淡入收尾失败: {}", e);
            return;
        }
    };
    assert_eq!(fade_in_part2.gain_end, 1.0);
    assert_eq!(fade_in_part2.fallback_state, UnderrunFallbackState::Normal);
}

#[test]
fn bandwidth_budget_prioritizes_critical_and_starved_tracks() {
    let tight_budget = BandwidthBudgetSpec {
        max_bytes_per_tick: 16_384,
        max_requests_per_tick: 2,
        max_concurrent_inflight_requests: 4,
        max_inflight_bytes: 32_768,
    };
    let mut engine = match DiskStreamingRingEngine::new(tight_budget) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(
        engine
            .register_track(sample_track_spec(1, "环境底噪", StreamPriority::Low))
            .is_ok()
    );
    assert!(
        engine
            .register_track(sample_track_spec(2, "对白主轨", StreamPriority::Critical))
            .is_ok()
    );
    assert!(
        engine
            .register_track(sample_track_spec(3, "打击节奏", StreamPriority::High))
            .is_ok()
    );
    assert!(
        engine
            .register_track(sample_track_spec(4, "辅助合成", StreamPriority::Normal))
            .is_ok()
    );

    let plan = engine.schedule_prefetch_tick();
    assert_eq!(plan.dispatched_requests.len(), 2);
    assert_eq!(plan.dispatched_requests[0].track_id, 2);
    assert_eq!(plan.dispatched_requests[1].track_id, 3);
    assert_eq!(plan.bytes_allocated_this_tick, 16_384);
    assert_eq!(plan.budget_bytes_remaining, 0);
    assert_eq!(plan.deferred_tracks.len(), 2);
    assert_eq!(plan.deferred_tracks[0].track_id, 4);
    assert_eq!(plan.deferred_tracks[1].track_id, 1);

    let fail_res =
        engine.fail_io_request(plan.dispatched_requests[1].request_id, "介质读取校验失败");
    assert!(matches!(
        fail_res,
        Ok(IoCompletionOutcome::MarkedFailed { .. })
    ));

    let health = engine.health_report();
    assert_eq!(health.track_count, 4);
    assert_eq!(health.inflight_request_count, 1);
    assert!(!health.diagnostics.is_empty());
    assert!(health.starved_tracks.contains(&1));
    assert_eq!(StreamPriority::Low.label(), "低优轨");
    assert_eq!(WatermarkZone::Nominal.label(), "平稳运行");
    assert_eq!(WatermarkZone::LowTrigger.label(), "低水位预取");
    assert_eq!(WatermarkZone::HighPaused.label(), "高水位暂停");
}
