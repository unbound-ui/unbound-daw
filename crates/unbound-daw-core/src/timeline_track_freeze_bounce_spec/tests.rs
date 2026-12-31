use super::*;

fn sample_spec() -> FreezeTrackSpec {
    FreezeTrackSpec {
        track_id: String::from("track-lead-01"),
        sample_rate_hz: 48_000,
        channels: 2,
        block_size: 512,
        sample_format: FreezeSampleFormat::Float32,
        scope: FreezeScope::PreFader,
        bounce_mode: BounceMode::OfflineFastest,
        tail_mode: TailStopMode::Hybrid,
        region_start_frame: 0,
        region_end_frame: 48_000 * 10,
        silence_threshold_db: -60.0,
        silence_hold_ms: 250,
        safety_margin_ms: 100,
        plugins: vec![
            PluginTailSpec {
                plugin_id: String::from("synth.analog"),
                latency_frames: 128,
                reported_tail_ms: 800,
                stateful_modulation: false,
                bypassed: false,
            },
            PluginTailSpec {
                plugin_id: String::from("fx.plate_reverb"),
                latency_frames: 256,
                reported_tail_ms: 2_500,
                stateful_modulation: true,
                bypassed: false,
            },
        ],
    }
}

#[test]
fn converts_ms_and_frames_symmetrically() {
    assert_eq!(ms_to_frames(250, 48_000), Ok(12_000));
    assert_eq!(frames_to_ms(12_000, 48_000), Ok(250));
    assert_eq!(ms_to_frames(1, 44_100), Ok(45));
}

#[test]
fn calculates_bytes_for_all_sample_formats() {
    assert_eq!(
        estimate_audio_bytes(100, 2, FreezeSampleFormat::Int24),
        Ok(600)
    );
    assert_eq!(
        estimate_audio_bytes(100, 2, FreezeSampleFormat::Float32),
        Ok(800)
    );
    assert_eq!(
        estimate_audio_bytes(100, 2, FreezeSampleFormat::Float64),
        Ok(1_600)
    );
}

#[test]
fn rejects_invalid_sample_rate_and_channels() {
    let mut spec = sample_spec();
    spec.sample_rate_hz = 4_000;
    let err = validate_freeze_spec(&spec, FreezeBudgetLimits::default());
    assert!(matches!(
        err,
        Err(TrackFreezeError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let err_ch = estimate_audio_bytes(1_000, 0, FreezeSampleFormat::Float32);
    assert!(matches!(
        err_ch,
        Err(TrackFreezeError::InvalidChannelCount { .. })
    ));
}

#[test]
fn plans_hybrid_fixed_threshold_and_bounce_modes() {
    let spec = sample_spec();
    let plan = plan_track_freeze(&spec, FreezeBudgetLimits::default());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.active_plugin_count, 2);
        assert_eq!(p.content_frames, 480_000);
        assert_eq!(p.latency_compensation_frames, 384);
        assert_eq!(p.plugin_tail_frames, 120_000);
        assert_eq!(p.safety_margin_frames, 4_800);
        assert_eq!(p.effective_tail_frames, 136_800);
        assert_eq!(p.effective_tail_ms, 2_850);
        assert_eq!(p.total_render_frames, 480_000 + 384 + 136_800);
        assert!(p.requires_realtime_lock);
        assert!(!p.tail_clamped_by_limit);
        let expected_bytes = p.total_render_frames * 2 * 4;
        assert_eq!(p.estimated_cache_bytes, expected_bytes);
    }

    let mut fixed = sample_spec();
    fixed.scope = FreezeScope::PostFader;
    fixed.bounce_mode = BounceMode::OfflineChunked;
    fixed.tail_mode = TailStopMode::FixedDurationMs(500);
    fixed.plugins[1].stateful_modulation = false;
    let fixed_plan = plan_track_freeze(&fixed, FreezeBudgetLimits::default());
    assert!(fixed_plan.is_ok());
    if let Ok(p) = fixed_plan {
        assert_eq!(p.effective_tail_frames, 24_000);
        assert!(!p.requires_realtime_lock);
    }

    let mut threshold = sample_spec();
    threshold.bounce_mode = BounceMode::RealtimeLocked;
    threshold.tail_mode = TailStopMode::ThresholdHold;
    threshold.plugins[1].stateful_modulation = false;
    let thr_plan = plan_track_freeze(&threshold, FreezeBudgetLimits::default());
    assert!(thr_plan.is_ok());
    if let Ok(p) = thr_plan {
        assert_eq!(p.effective_tail_frames, 124_800);
        assert!(p.requires_realtime_lock);
    }
}

#[test]
fn clamps_tail_when_exceeding_budget_limit() {
    let spec = sample_spec();
    let limits = FreezeBudgetLimits {
        max_memory_bytes: 512 * 1024 * 1024,
        max_total_frames: 48_000 * 60,
        max_tail_ms: 2_600,
    };
    let plan = plan_track_freeze(&spec, limits);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.tail_clamped_by_limit);
        assert_eq!(p.effective_tail_frames, 124_800);
    }
}

#[test]
fn respects_scope_and_bypassed_plugins() {
    let mut spec = sample_spec();
    spec.scope = FreezeScope::InstrumentOnly;
    let plan = plan_track_freeze(&spec, FreezeBudgetLimits::default());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.active_plugin_count, 1);
        assert_eq!(p.latency_compensation_frames, 128);
        assert!(!p.requires_realtime_lock);
    }

    spec.scope = FreezeScope::PreFader;
    spec.plugins[1].bypassed = true;
    let plan_bypass = plan_track_freeze(&spec, FreezeBudgetLimits::default());
    assert!(plan_bypass.is_ok());
    if let Ok(p) = plan_bypass {
        assert_eq!(p.active_plugin_count, 1);
        assert_eq!(p.plugin_tail_frames, 38_400);
        assert!(!p.requires_realtime_lock);
    }
}

#[test]
fn rejects_out_of_range_insert_slot() {
    let mut spec = sample_spec();
    spec.scope = FreezeScope::UpToInsertSlot(5);
    let err = plan_track_freeze(&spec, FreezeBudgetLimits::default());
    assert!(matches!(
        err,
        Err(TrackFreezeError::InsertSlotOutOfRange {
            slot_index: 5,
            plugin_count: 2
        })
    ));
}

#[test]
fn enforces_memory_and_frame_budgets() {
    let spec = sample_spec();
    let mem_limits = FreezeBudgetLimits {
        max_memory_bytes: 1_024,
        max_total_frames: 10_000_000,
        max_tail_ms: 10_000,
    };
    let err_mem = plan_track_freeze(&spec, mem_limits);
    assert!(matches!(
        err_mem,
        Err(TrackFreezeError::MemoryBudgetExceeded { .. })
    ));

    let frame_limits = FreezeBudgetLimits {
        max_memory_bytes: 512 * 1024 * 1024,
        max_total_frames: 100_000,
        max_tail_ms: 10_000,
    };
    let err_frames = plan_track_freeze(&spec, frame_limits);
    assert!(matches!(
        err_frames,
        Err(TrackFreezeError::TotalFramesExceeded { .. })
    ));
}

#[test]
fn evaluates_tail_envelope_and_errors() {
    let samples = [0.5, -0.25, 0.002, 0.0005, 0.0, -0.0001];
    let eval = evaluate_tail_envelope(&samples, 0.001, 3);
    assert!(eval.is_ok());
    if let Ok(ev) = eval {
        assert_eq!(ev.frames_above_threshold, 3);
        assert_eq!(ev.trailing_silent_frames, 3);
        assert!(ev.tail_ended);
        assert!((ev.peak_abs - 0.5).abs() < 1e-12);
    }

    let bad = evaluate_tail_envelope(&[0.0, f64::NAN], 0.001, 2);
    assert_eq!(bad, Err(TrackFreezeError::NonFiniteSample));

    let bad_thr = evaluate_tail_envelope(&[0.0], -0.1, 2);
    assert_eq!(bad_thr, Err(TrackFreezeError::NegativeSilenceThreshold));
}

#[test]
fn detects_cache_validity_and_fingerprint_mismatch() {
    let spec = sample_spec();
    let plan = plan_track_freeze(&spec, FreezeBudgetLimits::default());
    assert!(plan.is_ok());
    let Ok(p) = plan else {
        return;
    };

    let unfrozen = check_cache_invalidation(None, &spec);
    assert_eq!(unfrozen, Ok((TrackFreezeStatus::Unfrozen, Vec::new())));

    let snap = FreezeCacheSnapshot {
        fingerprint: p.fingerprint,
        sample_rate_hz: spec.sample_rate_hz,
        channels: spec.channels,
        scope: spec.scope,
        bounce_mode: spec.bounce_mode,
        tail_mode: spec.tail_mode,
        region_start_frame: spec.region_start_frame,
        region_end_frame: spec.region_end_frame,
        active_plugin_count: p.active_plugin_count,
        cached_frames: p.total_render_frames,
        cached_bytes: p.estimated_cache_bytes,
    };

    assert_eq!(verify_cache_fingerprint(&snap, &spec), Ok(()));
    let valid = check_cache_invalidation(Some(&snap), &spec);
    assert_eq!(valid, Ok((TrackFreezeStatus::FrozenValid, Vec::new())));

    let mut mutated = spec.clone();
    mutated.sample_rate_hz = 96_000;
    mutated.region_end_frame = 96_000 * 10;
    assert_eq!(
        verify_cache_fingerprint(&snap, &mutated),
        Err(TrackFreezeError::FingerprintMismatch)
    );
    let stale = check_cache_invalidation(Some(&snap), &mutated);
    assert!(stale.is_ok());
    if let Ok((status, reasons)) = stale {
        assert_eq!(status, TrackFreezeStatus::FrozenStale);
        assert!(reasons.contains(&InvalidationReason::SampleRateChanged));
        assert!(reasons.contains(&InvalidationReason::RegionRangeChanged));
        assert!(reasons.contains(&InvalidationReason::SpecFingerprintChanged));
    }
}

#[test]
fn summarizes_bounce_batch_and_rejects_empty() {
    let empty_err = summarize_bounce_batch(&[]);
    assert_eq!(empty_err, Err(TrackFreezeError::InvalidBatchTrackCount));

    let spec_a = sample_spec();
    let mut spec_b = sample_spec();
    spec_b.track_id = String::from("track-bass-02");
    spec_b.tail_mode = TailStopMode::ClipBoundary;
    spec_b.plugins = vec![PluginTailSpec {
        plugin_id: String::from("synth.bass"),
        latency_frames: 64,
        reported_tail_ms: 0,
        stateful_modulation: false,
        bypassed: false,
    }];

    let plan_a = plan_track_freeze(&spec_a, FreezeBudgetLimits::default());
    let plan_b = plan_track_freeze(&spec_b, FreezeBudgetLimits::default());
    assert!(plan_a.is_ok() && plan_b.is_ok());
    if let (Ok(pa), Ok(pb)) = (plan_a, plan_b) {
        let summary = summarize_bounce_batch(&[pa.clone(), pb.clone()]);
        assert!(summary.is_ok());
        if let Ok(s) = summary {
            assert_eq!(s.track_count, 2);
            assert_eq!(
                s.total_render_frames,
                pa.total_render_frames + pb.total_render_frames
            );
            assert_eq!(s.total_tail_frames, pa.effective_tail_frames);
            assert_eq!(s.max_single_track_frames, pa.total_render_frames);
            assert_eq!(s.realtime_locked_tracks, 1);
            assert_eq!(s.clamped_tracks, 0);
        }
    }
}
