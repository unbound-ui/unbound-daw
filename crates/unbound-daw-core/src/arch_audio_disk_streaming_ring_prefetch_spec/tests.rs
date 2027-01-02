use super::{
    AudioDiskStreamingEngine, FadeCurveShape, IoSchedulerConfig, LoopRegion, LoopShadowBuffer,
    ReadRequestKind, ReadRequestState, RingBufferSlotRole, RingBufferState, StarvationGuardConfig,
    StarvationGuardStateMachine, StarvationState, StreamingError, TrackPriorityClass,
    TrackStreamSpec, WatermarkBand, WatermarkPolicy,
};

fn build_compact_config() -> IoSchedulerConfig {
    IoSchedulerConfig {
        sample_rate_hz: 48_000,
        max_tracks: 16,
        max_concurrent_reads: 4,
        max_frames_per_io_tick: 1_024,
        starvation_age_boost_per_tick: 500,
        max_age_boost: 6_000,
        seek_coalesce_window_ticks: 2,
        watermark: WatermarkPolicy {
            ring_capacity_frames: 1_024,
            steady_block_frames: 256,
            prime_block_frames: 128,
            critical_watermark_frames: 128,
            low_watermark_frames: 384,
            high_watermark_frames: 768,
            recovery_watermark_frames: 384,
            loop_prewarm_lead_frames: 384,
            loop_shadow_capacity_frames: 512,
            max_playback_rate_millis: 2_000,
        },
        starvation_guard: StarvationGuardConfig {
            fade_out_frames: 32,
            fade_in_frames: 32,
            recovery_min_frames: 384,
            recovery_hold_blocks: 2,
            fade_curve: FadeCurveShape::RaisedCosine,
            allow_partial_fade_drain: true,
        },
    }
}

fn make_ramp_samples(start_val: f32, step: f32, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        out.push(start_val + step * (i as f32));
    }
    out
}

#[test]
fn validates_config_and_formats_chinese_errors() {
    assert!(
        IoSchedulerConfig::default_multitrack_studio()
            .validate()
            .is_ok()
    );

    let mut bad_sr = build_compact_config();
    bad_sr.sample_rate_hz = 4_000;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_sr),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_cap = build_compact_config();
    bad_cap.watermark.ring_capacity_frames = 256;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_cap),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_wm = build_compact_config();
    bad_wm.watermark.low_watermark_frames = 128;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_wm),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_prime = build_compact_config();
    bad_prime.watermark.prime_block_frames = 512;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_prime),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_fade = build_compact_config();
    bad_fade.starvation_guard.fade_out_frames = 0;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_fade),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_budget = build_compact_config();
    bad_budget.max_concurrent_reads = 0;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_budget),
        Err(StreamingError::InvalidConfig(_))
    ));

    let mut bad_rate = build_compact_config();
    bad_rate.watermark.max_playback_rate_millis = 9_999;
    assert!(matches!(
        AudioDiskStreamingEngine::new(bad_rate),
        Err(StreamingError::InvalidPlaybackRate(9_999))
    ));

    let all_errors = [
        StreamingError::InvalidConfig(String::from("参数校验失败")),
        StreamingError::InvalidPlaybackRate(50),
        StreamingError::InvalidLoopRegion(500, 400, 1_000),
        StreamingError::TrackAlreadyRegistered(1),
        StreamingError::TrackNotFound(99),
        StreamingError::TrackLimitExceeded(16),
        StreamingError::RequestNotFound(42),
        StreamingError::RequestNotInFlight(43),
        StreamingError::BufferOverflow(1, 300, 100),
        StreamingError::ZeroLengthAudioFile(2),
        StreamingError::SeekTargetOutOfRange(2_000, 999),
        StreamingError::InvalidBlockConsumption(0),
    ];
    for err in &all_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch > '\u{4e00}'));
    }
}

#[test]
fn multitrack_priority_scheduling_and_age_boost() {
    let mut cfg = build_compact_config();
    cfg.max_concurrent_reads = 2;
    let Ok(mut engine) = AudioDiskStreamingEngine::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    assert_eq!(engine.config().sample_rate_hz, 48_000);

    let bg = TrackStreamSpec::new(1, 2, 100_000, TrackPriorityClass::BackgroundAmbience);
    let stem = TrackStreamSpec::new(2, 2, 100_000, TrackPriorityClass::StemGroup);
    let lead = TrackStreamSpec::new(3, 2, 100_000, TrackPriorityClass::LeadBus);
    let armed = TrackStreamSpec::new(4, 2, 100_000, TrackPriorityClass::RecordArmed);
    let solo = TrackStreamSpec::new(5, 2, 100_000, TrackPriorityClass::SoloCritical);

    for spec in [bg, stem, lead, armed, solo] {
        assert!(engine.register_track(spec).is_ok());
    }
    assert!(matches!(
        engine.register_track(bg),
        Err(StreamingError::TrackAlreadyRegistered(1))
    ));

    let tick1 = engine.dispatch_io_tick();
    assert_eq!(tick1.dispatched_request_ids.len(), 2);
    assert!(tick1.budget_exhausted);

    let first_id = tick1.dispatched_request_ids[0];
    let second_id = tick1.dispatched_request_ids[1];
    assert!(matches!(
        engine.inspect_in_flight_request(first_id),
        Some(r) if r.track_id == 5 && r.kind == ReadRequestKind::SeekPrime
    ));
    assert!(matches!(
        engine.inspect_in_flight_request(second_id),
        Some(r) if r.track_id == 4
    ));

    assert!(engine.set_track_mixer_mute(3, true).is_ok());
    assert!(
        engine
            .set_track_priority(1, TrackPriorityClass::LeadBus)
            .is_ok()
    );

    let prime_data = make_ramp_samples(0.25, 0.0, 128);
    assert!(engine.complete_read_request(first_id, &prime_data).is_ok());
    assert!(engine.complete_read_request(second_id, &prime_data).is_ok());

    let tick2 = engine.dispatch_io_tick();
    assert_eq!(tick2.dispatched_request_ids.len(), 2);
    assert!(matches!(
        engine.inspect_in_flight_request(tick2.dispatched_request_ids[0]),
        Some(r) if r.track_id == 1
    ));
}

#[test]
fn watermark_hysteresis_and_varispeed_scaling() {
    let policy = build_compact_config().watermark;
    assert_eq!(policy.effective_watermarks(1_000), (128, 384, 768));
    let (crit2x, low2x, high2x) = policy.effective_watermarks(2_000);
    assert!(crit2x > 128 && low2x > 384 && high2x == 1_024);

    assert_eq!(policy.classify_band(100, 1_000), WatermarkBand::Critical);
    assert_eq!(policy.classify_band(300, 1_000), WatermarkBand::Low);
    assert_eq!(policy.classify_band(500, 1_000), WatermarkBand::Nominal);
    assert_eq!(policy.classify_band(800, 1_000), WatermarkBand::High);

    assert!(policy.should_schedule_prefetch(384, false, 1_000));
    assert!(!policy.should_schedule_prefetch(500, false, 1_000));
    assert!(policy.should_schedule_prefetch(500, true, 1_000));
    assert!(!policy.should_schedule_prefetch(768, true, 1_000));

    let Ok(mut engine) = AudioDiskStreamingEngine::new(build_compact_config()) else {
        assert!(false, "初始化失败");
        return;
    };
    let spec = TrackStreamSpec::new(10, 2, 10_000, TrackPriorityClass::LeadBus);
    assert!(engine.register_track(spec).is_ok());
    assert!(engine.set_track_playback_rate(10, 1_500).is_ok());
    assert!(matches!(
        engine.set_track_playback_rate(10, 3_000),
        Err(StreamingError::InvalidPlaybackRate(3_000))
    ));

    for _ in 0..6 {
        let rep = engine.dispatch_io_tick();
        for req_id in rep.dispatched_request_ids {
            let count = match engine.inspect_in_flight_request(req_id) {
                Some(r) => r.frame_count,
                None => 0,
            };
            let buf = make_ramp_samples(0.5, 0.0, count);
            assert!(engine.complete_read_request(req_id, &buf).is_ok());
        }
    }

    let snap = engine.telemetry_snapshot();
    assert!(matches!(
        snap.tracks.get(&10),
        Some(t) if t.primary_buffered_frames >= 768 && t.primed_for_current_epoch
    ));
    assert!(engine.dispatch_io_tick().dispatched_request_ids.is_empty());
}

#[test]
fn loop_region_double_buffer_prewarm_and_seamless_wrap() {
    let Ok(mut engine) = AudioDiskStreamingEngine::new(build_compact_config()) else {
        assert!(false, "初始化失败");
        return;
    };
    let spec = TrackStreamSpec::new(7, 2, 4_096, TrackPriorityClass::LeadBus);
    assert!(engine.register_track(spec).is_ok());

    assert!(matches!(
        engine.configure_loop_region(7, Some(LoopRegion::new(1_000, 1_000, true))),
        Err(StreamingError::InvalidLoopRegion(_, _, _))
    ));

    let loop_cfg = LoopRegion::new(128, 640, true);
    assert_eq!(loop_cfg.length_frames(), 512);
    assert!(engine.configure_loop_region(7, Some(loop_cfg)).is_ok());
    assert!(engine.seek_track(7, 128).is_ok());

    for _ in 0..6 {
        let rep = engine.dispatch_io_tick();
        for req_id in rep.dispatched_request_ids {
            let (role, start, count) = match engine.inspect_in_flight_request(req_id) {
                Some(r) => (r.slot_role, r.file_start_frame, r.frame_count),
                None => continue,
            };
            let base = if role == RingBufferSlotRole::LoopHeadShadow {
                0.75_f32
            } else {
                0.25_f32 + ((start as f32) * 0.0001_f32)
            };
            let data = make_ramp_samples(base, 0.0, count);
            assert!(engine.complete_read_request(req_id, &data).is_ok());
        }
    }

    assert_eq!(engine.is_loop_shadow_warm(7, 256), Some(false));

    let mut out = Vec::new();
    let r1 = engine.consume_audio_block(7, 256, &mut out);
    assert!(matches!(
        r1,
        Ok(rep) if !rep.wrapped_via_loop_shadow && rep.frames_from_ring == 256
    ));

    for _ in 0..4 {
        let rep = engine.dispatch_io_tick();
        for req_id in rep.dispatched_request_ids {
            let (role, count) = match engine.inspect_in_flight_request(req_id) {
                Some(r) => (r.slot_role, r.frame_count),
                None => continue,
            };
            let base = if role == RingBufferSlotRole::LoopHeadShadow {
                0.75_f32
            } else {
                0.35_f32
            };
            let data = make_ramp_samples(base, 0.0, count);
            assert!(engine.complete_read_request(req_id, &data).is_ok());
        }
    }

    assert_eq!(engine.is_loop_shadow_warm(7, 256), Some(true));

    let r2 = engine.consume_audio_block(7, 200, &mut out);
    assert!(matches!(
        r2,
        Ok(rep) if !rep.wrapped_via_loop_shadow && rep.frames_from_ring == 200
    ));

    let r3 = engine.consume_audio_block(7, 128, &mut out);
    assert!(matches!(
        r3,
        Ok(rep) if rep.wrapped_via_loop_shadow && rep.frames_from_ring == 128 && rep.frames_muted == 0
    ));
    assert_eq!(out.len(), 128);
    assert!((out[127] - 0.75_f32).abs() < 0.01_f32);

    let snap = engine.telemetry_snapshot();
    assert_eq!(snap.total_loop_shadow_swaps, 1);
    assert_eq!(snap.total_loop_shadow_misses, 0);

    assert!(engine.configure_loop_region(7, None).is_ok());
    assert_eq!(engine.is_loop_shadow_warm(7, 1), None);
}

#[test]
fn seek_cancels_stale_requests_and_primes_fast_first_chunk() {
    let mut cfg = build_compact_config();
    cfg.max_concurrent_reads = 1;
    let Ok(mut engine) = AudioDiskStreamingEngine::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    assert!(
        engine
            .register_track(TrackStreamSpec::new(
                1,
                2,
                20_000,
                TrackPriorityClass::SoloCritical
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_track(TrackStreamSpec::new(
                2,
                2,
                20_000,
                TrackPriorityClass::StemGroup
            ))
            .is_ok()
    );

    let tick1 = engine.dispatch_io_tick();
    assert_eq!(tick1.dispatched_request_ids.len(), 1);
    let stale_id = tick1.dispatched_request_ids[0];
    assert_eq!(
        engine.request_state(stale_id),
        Some(ReadRequestState::InFlight)
    );

    let Ok(seek_rep) = engine.seek_all_tracks(8_192) else {
        assert!(false, "跳播失败");
        return;
    };
    assert_eq!(seek_rep.new_epoch, 2);
    assert_eq!(seek_rep.target_frame, 8_192);
    assert_eq!(seek_rep.cancelled_in_flight_count, 1);
    assert_eq!(seek_rep.cancelled_queued_count, 1);
    assert_eq!(seek_rep.prime_requests_enqueued, 2);
    assert!(engine.is_within_seek_coalesce_window());

    let stale_data = make_ramp_samples(0.9, 0.0, 128);
    let Ok(stale_out) = engine.complete_read_request(stale_id, &stale_data) else {
        assert!(false, "陈旧请求回报不应报错");
        return;
    };
    assert!(stale_out.discarded_stale_epoch && stale_out.applied_frames == 0);

    let tick2 = engine.dispatch_io_tick();
    let prime_id = tick2.dispatched_request_ids[0];
    assert!(matches!(
        engine.inspect_in_flight_request(prime_id),
        Some(r) if r.kind == ReadRequestKind::SeekPrime && r.frame_count == 128 && r.file_start_frame == 8_192
    ));

    let prime_data = make_ramp_samples(0.4, 0.0, 128);
    let Ok(prime_out) = engine.complete_read_request(prime_id, &prime_data) else {
        assert!(false, "首块完成失败");
        return;
    };
    assert!(prime_out.priming_completed && !prime_out.discarded_stale_epoch);
    assert_eq!(prime_out.applied_frames, 128);
    assert_eq!(
        engine.request_state(prime_id),
        Some(ReadRequestState::Completed)
    );
    assert!(matches!(
        engine.seek_all_tracks(20_000),
        Err(StreamingError::SeekTargetOutOfRange(_, _))
    ));
}

#[test]
fn starvation_micro_fade_anti_click_and_recovery_state_machine() {
    let Ok(mut engine) = AudioDiskStreamingEngine::new(build_compact_config()) else {
        assert!(false, "初始化失败");
        return;
    };
    let spec = TrackStreamSpec::new(11, 2, 10_000, TrackPriorityClass::SoloCritical);
    assert!(engine.register_track(spec).is_ok());

    let first_req = engine.dispatch_io_tick().dispatched_request_ids[0];
    let init_data = make_ramp_samples(0.8, 0.0, 128);
    assert!(engine.complete_read_request(first_req, &init_data).is_ok());

    let mut out = Vec::new();
    let Ok(ok_rep) = engine.consume_audio_block(11, 64, &mut out) else {
        assert!(false, "正常消费失败");
        return;
    };
    assert_eq!(ok_rep.state_after, StarvationState::LowWatermarkWarn);

    let Ok(starve_rep) = engine.consume_audio_block(11, 128, &mut out) else {
        assert!(false, "欠载消费失败");
        return;
    };
    assert_eq!(starve_rep.state_after, StarvationState::StarvedMuted);
    assert!(starve_rep.frames_muted > 0 && starve_rep.max_adjacent_delta < 0.1_f32);
    assert_eq!(out[127], 0.0_f32);

    for _ in 0..4 {
        let rep = engine.dispatch_io_tick();
        for req_id in rep.dispatched_request_ids {
            let count = match engine.inspect_in_flight_request(req_id) {
                Some(r) => r.frame_count,
                None => 0,
            };
            let fill = make_ramp_samples(0.6, 0.0, count);
            assert!(engine.complete_read_request(req_id, &fill).is_ok());
        }
    }

    let Ok(rec1) = engine.consume_audio_block(11, 64, &mut out) else {
        assert!(false, "恢复块1失败");
        return;
    };
    assert_eq!(rec1.state_after, StarvationState::RecoveryRebuffering);
    assert_eq!(rec1.frames_muted, 64);

    let Ok(rec2) = engine.consume_audio_block(11, 64, &mut out) else {
        assert!(false, "恢复块2失败");
        return;
    };
    assert_eq!(rec2.state_after, StarvationState::Healthy);
    assert_eq!(rec2.frames_muted, 0);
    assert!(rec2.max_adjacent_delta < 0.1_f32 && (out[63] - 0.6_f32).abs() < 0.001_f32);
    assert_eq!(engine.telemetry_snapshot().total_underrun_events, 1);
}

#[test]
fn failure_recovery_unregister_and_low_level_primitives() {
    let Ok(mut engine) = AudioDiskStreamingEngine::new(build_compact_config()) else {
        assert!(false, "初始化失败");
        return;
    };
    let spec = TrackStreamSpec::new(21, 2, 4_096, TrackPriorityClass::LeadBus);
    assert!(engine.register_track(spec).is_ok());

    let req1 = engine.dispatch_io_tick().dispatched_request_ids[0];
    assert!(engine.fail_read_request(req1).is_ok());
    assert_eq!(engine.request_state(req1), Some(ReadRequestState::FailedIo));
    assert!(matches!(
        engine.fail_read_request(req1),
        Err(StreamingError::RequestNotInFlight(_))
    ));
    assert!(matches!(
        engine.fail_read_request(99_999),
        Err(StreamingError::RequestNotFound(99_999))
    ));

    assert_eq!(engine.dispatch_io_tick().dispatched_request_ids.len(), 1);
    assert!(engine.inspect_queued_request(99_999).is_none());

    let Ok(cancelled) = engine.unregister_track(21) else {
        assert!(false, "注销音轨失败");
        return;
    };
    assert!(cancelled >= 1);
    assert!(matches!(
        engine.unregister_track(21),
        Err(StreamingError::TrackNotFound(21))
    ));

    let mut ring = RingBufferState::new(16, 100);
    assert!(
        ring.push_samples(1, &[f32::NAN, f32::INFINITY, 0.5, -0.5])
            .is_ok()
    );
    assert_eq!(ring.fill_ratio_bps(), 2_500);
    let mut popped = Vec::new();
    assert_eq!(ring.pop_samples_into(4, &mut popped), 4);
    assert_eq!(popped, vec![0.0_f32, 0.0_f32, 0.5_f32, -0.5_f32]);
    assert!(matches!(
        ring.push_samples(1, &[0.0_f32; 32]),
        Err(StreamingError::BufferOverflow(1, 32, 16))
    ));

    let mut shadow = LoopShadowBuffer::new(8);
    shadow.retarget_loop_start(64, 1);
    assert!(
        shadow
            .push_prewarm_samples(1, &[0.1, 0.2, 0.3, 0.4])
            .is_ok()
    );
    assert!(shadow.is_warm_for(64, 4));
    assert!(shadow.swap_into_primary(1, 64, &mut ring).is_ok());
    assert_eq!(shadow.swap_count, 1);

    let guard = StarvationGuardStateMachine::new();
    assert_eq!(guard.state, StarvationState::Healthy);
    assert!(
        (StarvationGuardStateMachine::evaluate_curve(FadeCurveShape::Linear, 5, 10, true) - 0.5)
            .abs()
            < 1e-5
    );
    assert!(
        (StarvationGuardStateMachine::evaluate_curve(FadeCurveShape::RaisedCosine, 5, 10, true)
            - 0.5)
            .abs()
            < 1e-5
    );
    let sin =
        StarvationGuardStateMachine::evaluate_curve(FadeCurveShape::QuarterSine, 5, 10, false);
    assert!(sin > 0.0_f32 && sin < 1.0_f32);
    assert!(matches!(
        engine.consume_audio_block(21, 0, &mut popped),
        Err(StreamingError::InvalidBlockConsumption(0))
    ));
}
