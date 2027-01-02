use super::{
    ActivePlaybackState, ClipTimingSpec, LaunchMode, LegatoAlignmentKind, LegatoOffsetRequest,
    LegatoSyncError, LoopRegion, QuantizeGrid, TrackLegatoLedger, beats_per_bar,
    compute_legato_offset_plan, compute_quantized_launch_tick, default_ppq, validate_clip_spec,
    wrap_tick_into_loop,
};

fn base_source(track_id: u32, clip_id: u64, playhead_tick: u64) -> ActivePlaybackState {
    ActivePlaybackState {
        clip_id,
        track_id,
        playhead_tick,
        elapsed_since_launch_tick: playhead_tick,
        loop_wrap_count: 0,
        is_playing: true,
    }
}

fn base_target(track_id: u32, clip_id: u64, total_length_tick: u64) -> ClipTimingSpec {
    ClipTimingSpec {
        clip_id,
        track_id,
        total_length_tick,
        loop_region: LoopRegion::new(0, total_length_tick),
        start_offset_tick: 0,
        warp_enabled: true,
        launch_mode: LaunchMode::Legato,
        quantize_grid: QuantizeGrid::None,
    }
}

#[test]
fn validates_clip_spec_and_reports_chinese_errors() {
    let mut bad_len = base_target(1, 10, 0);
    bad_len.loop_region = LoopRegion::disabled();
    let err = validate_clip_spec(&bad_len).err();
    assert_eq!(
        err,
        Some(LegatoSyncError::InvalidClipLength { clip_id: 10 })
    );
    assert!(err.is_some_and(|e| e.to_string().contains("总长度必须大于零")));

    let mut bad_loop_len = base_target(1, 11, 3840);
    bad_loop_len.loop_region = LoopRegion::new(0, 0);
    let err = validate_clip_spec(&bad_loop_len).err();
    assert_eq!(
        err,
        Some(LegatoSyncError::InvalidLoopLength { clip_id: 11 })
    );
    assert!(err.is_some_and(|e| e.to_string().contains("循环区间长度必须大于零")));

    let mut bad_bounds = base_target(1, 12, 3840);
    bad_bounds.loop_region = LoopRegion::new(1920, 2400);
    let err = validate_clip_spec(&bad_bounds).err();
    assert_eq!(
        err,
        Some(LegatoSyncError::LoopOutOfBounds {
            clip_id: 12,
            loop_end: 4320,
            total_length: 3840,
        })
    );
    assert!(err.is_some_and(|e| e.to_string().contains("超出总长度")));

    let mut bad_offset = base_target(1, 13, 1920);
    bad_offset.start_offset_tick = 1920;
    let err = validate_clip_spec(&bad_offset).err();
    assert_eq!(
        err,
        Some(LegatoSyncError::StartOffsetOutOfBounds {
            clip_id: 13,
            start_offset: 1920,
            total_length: 1920,
        })
    );
    assert!(err.is_some_and(|e| e.to_string().contains("起始偏移")));

    let mut bad_quant = base_target(1, 14, 1920);
    bad_quant.quantize_grid = QuantizeGrid::CustomTicks(0);
    let err = validate_clip_spec(&bad_quant).err();
    assert_eq!(err, Some(LegatoSyncError::InvalidCustomQuantizeTicks));
    assert!(err.is_some_and(|e| e.to_string().contains("自定义量化网格步长必须大于零")));
}

#[test]
fn quantized_launch_tick_aligns_all_grids() {
    let ppq = default_ppq();
    assert_eq!(beats_per_bar(), 4);
    assert_eq!(
        compute_quantized_launch_tick(123, ppq, QuantizeGrid::None),
        Ok(123)
    );
    assert_eq!(
        compute_quantized_launch_tick(0, ppq, QuantizeGrid::Bar),
        Ok(0)
    );
    assert_eq!(
        compute_quantized_launch_tick(1, ppq, QuantizeGrid::Bar),
        Ok(3840)
    );
    assert_eq!(
        compute_quantized_launch_tick(960, ppq, QuantizeGrid::Beat),
        Ok(960)
    );
    assert_eq!(
        compute_quantized_launch_tick(961, ppq, QuantizeGrid::Beat),
        Ok(1920)
    );
    assert_eq!(
        compute_quantized_launch_tick(481, ppq, QuantizeGrid::HalfBeat),
        Ok(960)
    );
    assert_eq!(
        compute_quantized_launch_tick(241, ppq, QuantizeGrid::QuarterBeat),
        Ok(480)
    );
    assert_eq!(
        compute_quantized_launch_tick(100, ppq, QuantizeGrid::CustomTicks(320)),
        Ok(320)
    );
    assert_eq!(
        compute_quantized_launch_tick(100, 0, QuantizeGrid::Beat),
        Err(LegatoSyncError::InvalidPpq)
    );
}

#[test]
fn wrap_tick_into_loop_handles_boundaries_and_nonzero_start() {
    let region = LoopRegion::new(960, 1920);
    assert_eq!(wrap_tick_into_loop(1, 500, &region), Ok((500, 0)));
    assert_eq!(wrap_tick_into_loop(1, 960, &region), Ok((960, 0)));
    assert_eq!(wrap_tick_into_loop(1, 2879, &region), Ok((2879, 0)));
    assert_eq!(wrap_tick_into_loop(1, 2880, &region), Ok((960, 1)));
    assert_eq!(wrap_tick_into_loop(1, 4800 + 480, &region), Ok((1440, 2)));
}

#[test]
fn legato_launch_inherits_phase_and_wraps_modulo() {
    let ppq = default_ppq();
    let source = base_source(2, 100, 4320);
    let target = base_target(2, 101, 3840);
    let req = LegatoOffsetRequest {
        source,
        target,
        launch_tick: 4320,
        tempo_bpm_milli: 120_000,
    };
    let plan = compute_legato_offset_plan(&req, ppq);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.resolved_start_tick, 480);
        assert_eq!(p.phase_delta_tick, 4320);
        assert_eq!(p.loop_wrap_count, 1);
        assert_eq!(p.alignment_kind, LegatoAlignmentKind::LoopWrappedPhase);
        assert_eq!(p.remaining_until_loop_end_tick, 3360);
        assert!(p.seamless_phase_locked);
    }
}

#[test]
fn legato_launch_with_quantized_carry_over_and_start_offset() {
    let ppq = default_ppq();
    let source = base_source(3, 200, 500);
    let mut target = base_target(3, 201, 3840);
    target.start_offset_tick = 480;
    target.quantize_grid = QuantizeGrid::Beat;
    let req = LegatoOffsetRequest {
        source,
        target,
        launch_tick: 500,
        tempo_bpm_milli: 128_000,
    };
    let plan = compute_legato_offset_plan(&req, ppq);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.quantized_launch_tick, 960);
        assert_eq!(p.phase_delta_tick, 960);
        assert_eq!(p.resolved_start_tick, 1440);
        assert_eq!(p.loop_wrap_count, 0);
        assert_eq!(p.alignment_kind, LegatoAlignmentKind::QuantizedCarryOver);
        assert_eq!(p.remaining_until_loop_end_tick, 2400);
        assert!(p.seamless_phase_locked);
    }
}

#[test]
fn non_legato_trigger_resets_to_start_offset() {
    let ppq = default_ppq();
    let source = base_source(1, 300, 2400);
    let mut target = base_target(1, 301, 3840);
    target.launch_mode = LaunchMode::Trigger;
    target.start_offset_tick = 240;
    let req = LegatoOffsetRequest {
        source,
        target,
        launch_tick: 2400,
        tempo_bpm_milli: 120_000,
    };
    let plan = compute_legato_offset_plan(&req, ppq);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.resolved_start_tick, 240);
        assert_eq!(p.phase_delta_tick, 0);
        assert_eq!(p.loop_wrap_count, 0);
        assert_eq!(p.alignment_kind, LegatoAlignmentKind::DirectRestart);
        assert!(!p.seamless_phase_locked);
    }
}

#[test]
fn one_shot_target_clamps_when_inherited_phase_exceeds_length() {
    let ppq = default_ppq();
    let source = base_source(4, 400, 3000);
    let mut target = base_target(4, 401, 1920);
    target.loop_region = LoopRegion::disabled();
    let req = LegatoOffsetRequest {
        source,
        target,
        launch_tick: 3000,
        tempo_bpm_milli: 120_000,
    };
    let plan = compute_legato_offset_plan(&req, ppq);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.resolved_start_tick, 1920);
        assert_eq!(p.alignment_kind, LegatoAlignmentKind::ClampedToOneShotEnd);
        assert_eq!(p.remaining_until_loop_end_tick, 0);
        assert!(!p.seamless_phase_locked);
    }
}

#[test]
fn rejects_track_mismatch_and_stopped_source_and_zero_tempo() {
    let ppq = default_ppq();
    let target = base_target(5, 501, 3840);
    let mismatch = LegatoOffsetRequest {
        source: base_source(6, 500, 120),
        target,
        launch_tick: 120,
        tempo_bpm_milli: 120_000,
    };
    assert_eq!(
        compute_legato_offset_plan(&mismatch, ppq),
        Err(LegatoSyncError::TrackMismatch {
            source_track_id: 6,
            target_track_id: 5,
        })
    );

    let mut stopped = base_source(5, 500, 120);
    stopped.is_playing = false;
    let stopped_req = LegatoOffsetRequest {
        source: stopped,
        target,
        launch_tick: 120,
        tempo_bpm_milli: 120_000,
    };
    assert_eq!(
        compute_legato_offset_plan(&stopped_req, ppq),
        Err(LegatoSyncError::SourceNotPlaying {
            source_clip_id: 500
        })
    );

    let zero_tempo_req = LegatoOffsetRequest {
        source: base_source(5, 500, 120),
        target,
        launch_tick: 120,
        tempo_bpm_milli: 0,
    };
    assert_eq!(
        compute_legato_offset_plan(&zero_tempo_req, ppq),
        Err(LegatoSyncError::InvalidTempo)
    );
}

#[test]
fn ledger_isolates_tracks_and_records_wraps_deterministically() {
    let ppq = default_ppq();
    let mut ledger = TrackLegatoLedger::new();
    ledger.register_active(base_source(1, 10, 4000));
    ledger.register_active(base_source(2, 20, 480));
    assert_eq!(ledger.active_count(), 2);

    let missing = ledger.launch_clip(base_target(9, 99, 1920), 0, 120_000, ppq);
    assert_eq!(
        missing,
        Err(LegatoSyncError::TrackNotActive { track_id: 9 })
    );

    let plan1 = ledger.launch_clip(base_target(1, 11, 3840), 4000, 120_000, ppq);
    assert!(plan1.is_ok());
    assert_eq!(ledger.active_state(1).map(|s| s.playhead_tick), Some(160));
    assert_eq!(ledger.active_state(2).map(|s| s.playhead_tick), Some(480));
    assert!(ledger.wrapped_clip_ids().contains(&11));
    assert!(!ledger.wrapped_clip_ids().contains(&20));

    let advanced = ledger.advance_track(2, 3840, &LoopRegion::new(0, 1920));
    assert!(advanced.is_ok());
    if let Ok(state) = advanced {
        assert_eq!(state.playhead_tick, 480);
        assert_eq!(state.loop_wrap_count, 2);
    }
    assert!(ledger.wrapped_clip_ids().contains(&20));
    assert_eq!(ledger.audit_history().len(), 1);
}
