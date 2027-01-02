use super::*;

fn sample_sync_2997df() -> Result<VideoSyncConfig, VideoSmpteSpecError> {
    let one_hour_frames =
        SmpteTimecode::new(1, 0, 0, 0, 0, SmpteFrameRate::Fps2997DropFrame)?.to_total_frames()?;
    VideoSyncConfig::new(
        SmpteFrameRate::Fps2997DropFrame,
        one_hour_frames,
        48_000,
        960,
        PullDownMode::None,
    )
}

fn default_constraint() -> Result<TempoWarpConstraint, VideoSmpteSpecError> {
    Ok(TempoWarpConstraint {
        min_bpm_milli: 60_000,
        max_bpm_milli: 200_000,
        max_bpm_delta_milli: 25_000,
        max_residual_error_us: 2_000,
        allowed_buffer_meters: vec![
            MeterSignature::new(2, 4)?,
            MeterSignature::new(3, 4)?,
            MeterSignature::new(5, 4)?,
            MeterSignature::new(7, 8)?,
        ],
    })
}

#[test]
fn drop_frame_2997_and_5994_skip_rules_and_roundtrip() -> Result<(), String> {
    let invalid_2997 = SmpteTimecode::new(0, 1, 0, 0, 0, SmpteFrameRate::Fps2997DropFrame);
    assert!(matches!(
        invalid_2997,
        Err(VideoSmpteSpecError::InvalidDropFrameTimecode {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));

    let invalid_5994 = SmpteTimecode::new(0, 2, 0, 3, 0, SmpteFrameRate::Fps5994DropFrame);
    assert!(matches!(
        invalid_5994,
        Err(VideoSmpteSpecError::InvalidDropFrameTimecode {
            hours: 0,
            minutes: 2,
            seconds: 0,
            frames: 3
        })
    ));

    let valid_ten_min = SmpteTimecode::new(0, 10, 0, 0, 0, SmpteFrameRate::Fps2997DropFrame)
        .map_err(|e| e.to_string())?;
    let total_ten_min = valid_ten_min.to_total_frames().map_err(|e| e.to_string())?;
    assert_eq!(total_ten_min, 17_982);
    let restored =
        SmpteTimecode::from_total_frames(total_ten_min, 0, SmpteFrameRate::Fps2997DropFrame)
            .map_err(|e| e.to_string())?;
    assert_eq!(restored, valid_ten_min);
    assert_eq!(restored.format_smpte(), "00:10:00;00.00");

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, 0, SmpteFrameRate::Fps2997DropFrame)
        .map_err(|e| e.to_string())?;
    let f_before = before_drop.to_total_frames().map_err(|e| e.to_string())?;
    let after_drop =
        SmpteTimecode::from_total_frames(f_before + 1, 0, SmpteFrameRate::Fps2997DropFrame)
            .map_err(|e| e.to_string())?;
    assert_eq!(after_drop.minutes, 1);
    assert_eq!(after_drop.seconds, 0);
    assert_eq!(after_drop.frames, 2);

    let one_hour_5994 = SmpteTimecode::new(1, 0, 0, 0, 40, SmpteFrameRate::Fps5994DropFrame)
        .map_err(|e| e.to_string())?;
    let f_5994 = one_hour_5994.to_total_frames().map_err(|e| e.to_string())?;
    assert_eq!(f_5994, 215_784);
    let restored_5994 =
        SmpteTimecode::from_total_frames(f_5994, 40, SmpteFrameRate::Fps5994DropFrame)
            .map_err(|e| e.to_string())?;
    assert_eq!(restored_5994, one_hour_5994);
    Ok(())
}

#[test]
fn all_ten_frame_rates_microsecond_roundtrip_and_zh_labels() -> Result<(), String> {
    let rates = SmpteFrameRate::all();
    assert_eq!(rates.len(), 10);
    for rate in rates {
        assert!(rate.label_zh().contains("帧/秒"));
        assert!(rate.frame_duration_us() > 16_000.0 && rate.frame_duration_us() < 42_000.0);

        let tc = SmpteTimecode::new(0, 12, 34, 15, 25, rate).map_err(|e| e.to_string())?;
        let us = tc.to_microseconds().map_err(|e| e.to_string())?;
        let restored = SmpteTimecode::from_microseconds(us, rate, FrameRoundingMode::ExactSubframe)
            .map_err(|e| e.to_string())?;
        assert_eq!(restored, tc);
    }
    Ok(())
}

#[test]
fn video_sync_pull_down_and_offset_conversion_precision() -> Result<(), String> {
    let sync_none = VideoSyncConfig::new(
        SmpteFrameRate::Fps24,
        86_400,
        48_000,
        960,
        PullDownMode::None,
    )
    .map_err(|e| e.to_string())?;
    let sync_down = VideoSyncConfig::new(
        SmpteFrameRate::Fps23976,
        86_400,
        48_000,
        960,
        PullDownMode::PullDown01Percent,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(
        sync_none
            .samples_to_microseconds(48_000)
            .map_err(|e| e.to_string())?,
        1_000_000
    );
    assert_eq!(
        sync_none
            .microseconds_to_samples(1_000_000)
            .map_err(|e| e.to_string())?,
        48_000
    );

    let pulled_us = sync_down
        .samples_to_microseconds(48_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(pulled_us, 1_001_000);
    let back_samples = sync_down
        .microseconds_to_samples(pulled_us)
        .map_err(|e| e.to_string())?;
    assert_eq!(back_samples, 48_000);

    let tc_zero = sync_none
        .timeline_us_to_timecode(0, FrameRoundingMode::NearestFrame)
        .map_err(|e| e.to_string())?;
    assert_eq!(tc_zero.format_smpte(), "01:00:00:00.00");

    let tc_ten_sec = sync_none
        .timeline_us_to_timecode(10_000_000, FrameRoundingMode::NearestFrame)
        .map_err(|e| e.to_string())?;
    assert_eq!(tc_ten_sec.format_smpte(), "01:00:10:00.00");
    let back_us = sync_none
        .timecode_to_timeline_us(&tc_ten_sec)
        .map_err(|e| e.to_string())?;
    assert_eq!(back_us, 10_000_000);
    Ok(())
}

#[test]
fn rounding_modes_cover_floor_ceil_nearest_and_quarter_frame() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps25;
    let us = 1_024_000;
    let floor_tc = SmpteTimecode::from_microseconds(us, rate, FrameRoundingMode::FloorFrame)
        .map_err(|e| e.to_string())?;
    let ceil_tc = SmpteTimecode::from_microseconds(us, rate, FrameRoundingMode::CeilFrame)
        .map_err(|e| e.to_string())?;
    let nearest_tc = SmpteTimecode::from_microseconds(us, rate, FrameRoundingMode::NearestFrame)
        .map_err(|e| e.to_string())?;
    let quarter_tc =
        SmpteTimecode::from_microseconds(us, rate, FrameRoundingMode::NearestQuarterFrame)
            .map_err(|e| e.to_string())?;

    assert_eq!(floor_tc.frames, 0);
    assert_eq!(floor_tc.subframes, 0);
    assert_eq!(ceil_tc.frames, 1);
    assert_eq!(ceil_tc.subframes, 0);
    assert_eq!(nearest_tc.frames, 1);
    assert_eq!(nearest_tc.subframes, 0);
    assert_eq!(quarter_tc.frames, 0);
    assert_eq!(quarter_tc.subframes, 40);
    Ok(())
}

#[test]
fn hitpoint_snap_window_and_critical_strict_frame_enforcement() -> Result<(), String> {
    let sync = VideoSyncConfig::new(SmpteFrameRate::Fps25, 0, 48_000, 960, PullDownMode::None)
        .map_err(|e| e.to_string())?;
    let mut registry = HitpointRegistry::new();
    registry
        .insert(HitpointMarker {
            id: 1,
            label_zh: "爆炸闪白硬切".to_owned(),
            raw_us: 2_018_000,
            priority: HitpointPriority::Critical,
            smpte_locked: true,
            tolerance_ms: 25,
        })
        .map_err(|e| e.to_string())?;
    registry
        .insert(HitpointMarker {
            id: 2,
            label_zh: "镜头推近过渡".to_owned(),
            raw_us: 4_018_000,
            priority: HitpointPriority::Subtle,
            smpte_locked: false,
            tolerance_ms: 25,
        })
        .map_err(|e| e.to_string())?;

    let policy = HitpointSnapPolicy {
        rounding_mode: FrameRoundingMode::NearestFrame,
        snap_window_subframes: 15,
        enforce_strict_frame_for_critical: true,
    };

    let results = registry
        .snap_all(&sync, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(results.len(), 2);

    assert!(results[0].snapped_to_frame_grid);
    assert_eq!(results[0].snapped_timecode.subframes, 0);
    assert_eq!(results[0].snapped_us, 2_000_000);
    assert_eq!(results[0].delta_us, -18_000);
    assert!(results[0].within_tolerance);
    assert!(results[0].diagnostic_zh.contains("满足容限"));

    assert!(!results[1].snapped_to_frame_grid);
    assert_eq!(results[1].snapped_us, 4_018_000);
    assert_eq!(results[1].delta_us, 0);
    assert!(results[1].diagnostic_zh.contains("超出"));
    Ok(())
}

#[test]
fn smpte_locked_hitpoints_keep_physical_time_across_tempo_changes() -> Result<(), String> {
    let sync = sample_sync_2997df().map_err(|e| e.to_string())?;
    let mut registry = HitpointRegistry::new();
    registry
        .insert(HitpointMarker {
            id: 10,
            label_zh: "主角登场定格".to_owned(),
            raw_us: 4_000_000,
            priority: HitpointPriority::Critical,
            smpte_locked: true,
            tolerance_ms: 10,
        })
        .map_err(|e| e.to_string())?;
    registry
        .insert(HitpointMarker {
            id: 11,
            label_zh: "非锁定装饰点".to_owned(),
            raw_us: 6_000_000,
            priority: HitpointPriority::Subtle,
            smpte_locked: false,
            tolerance_ms: 20,
        })
        .map_err(|e| e.to_string())?;

    let meter = MeterSignature::new(4, 4).map_err(|e| e.to_string())?;
    let old_tempo = TempoMap::new(120_000, meter).map_err(|e| e.to_string())?;
    let new_tempo = TempoMap::new(150_000, meter).map_err(|e| e.to_string())?;

    let remapped = registry
        .remap_smpte_locked_ticks(&sync, &old_tempo, &new_tempo)
        .map_err(|e| e.to_string())?;
    assert_eq!(remapped.len(), 1);
    assert_eq!(remapped[0].hitpoint_id, 10);
    assert_eq!(remapped[0].physical_us, 4_000_000);
    assert_eq!(remapped[0].old_tick, 7_680);
    assert_eq!(remapped[0].new_tick, 9_600);
    Ok(())
}

#[test]
fn segmented_tempo_map_tick_and_microsecond_bidirectional_consistency() -> Result<(), String> {
    let meter = MeterSignature::new(4, 4).map_err(|e| e.to_string())?;
    let mut tempo = TempoMap::new(120_000, meter).map_err(|e| e.to_string())?;
    tempo
        .set_point(3_840, 150_000, meter)
        .map_err(|e| e.to_string())?;
    tempo
        .set_point(7_680, 100_000, meter)
        .map_err(|e| e.to_string())?;

    let ppqn = 960;
    let us_bar2 = tempo.tick_to_us(3_840, ppqn).map_err(|e| e.to_string())?;
    assert_eq!(us_bar2, 2_000_000);

    let us_bar3 = tempo.tick_to_us(7_680, ppqn).map_err(|e| e.to_string())?;
    assert_eq!(us_bar3, 3_600_000);

    let us_bar4 = tempo.tick_to_us(11_520, ppqn).map_err(|e| e.to_string())?;
    assert_eq!(us_bar4, 6_000_000);

    for &tick in &[0u64, 1_920, 3_840, 5_760, 7_680, 9_600, 11_520] {
        let us = tempo.tick_to_us(tick, ppqn).map_err(|e| e.to_string())?;
        let restored_tick = tempo.us_to_tick(us, ppqn).map_err(|e| e.to_string())?;
        assert_eq!(restored_tick, tick);
    }

    let err = tempo
        .hitpoint_beat_error_us(3_595_000, 7_680, ppqn)
        .map_err(|e| e.to_string())?;
    assert_eq!(err, 5_000);
    Ok(())
}

#[test]
fn solve_tempo_warp_hits_exact_frame_within_sub_millisecond_error() -> Result<(), String> {
    let constraint = default_constraint().map_err(|e| e.to_string())?;
    let sol = solve_tempo_warp_to_hitpoint(0, 0, 7_680, 3_750_000, 120_000, 960, &constraint)
        .map_err(|e| e.to_string())?;

    assert_eq!(sol.solved_bpm_milli, 128_000);
    assert_eq!(sol.bpm_delta_milli, 8_000);
    assert_eq!(sol.actual_target_us, 3_750_000);
    assert_eq!(sol.residual_error_us, 0);
    assert!(sol.within_constraints);
    assert!(sol.summary_zh.contains("128.000 拍/分"));
    Ok(())
}

#[test]
fn buffer_meter_search_discovers_minimal_tempo_shift_with_3_4_bar() -> Result<(), String> {
    let constraint = TempoWarpConstraint {
        min_bpm_milli: 90_000,
        max_bpm_milli: 150_000,
        max_bpm_delta_milli: 5_000,
        max_residual_error_us: 1_500,
        allowed_buffer_meters: vec![
            MeterSignature::new(2, 4).map_err(|e| e.to_string())?,
            MeterSignature::new(3, 4).map_err(|e| e.to_string())?,
        ],
    };
    let base_meter = MeterSignature::new(4, 4).map_err(|e| e.to_string())?;
    let candidates =
        search_buffer_meter_candidates(0, 0, 5_500_000, base_meter, 120_000, 960, &constraint)
            .map_err(|e| e.to_string())?;

    assert!(!candidates.is_empty());
    let best = &candidates[0];
    assert!(best.within_constraints);
    assert_eq!(best.regular_bar_count, 2);
    assert_eq!(
        best.buffer_meter,
        Some(MeterSignature::new(3, 4).map_err(|e| e.to_string())?)
    );
    assert_eq!(best.solved_bpm_milli, 120_000);
    assert_eq!(best.residual_error_us, 0);
    assert!(best.summary_zh.contains("3/4 拍"));
    Ok(())
}

#[test]
fn multi_hitpoint_alignment_builds_deterministic_tempo_map_for_picture() -> Result<(), String> {
    let sync = VideoSyncConfig::new(
        SmpteFrameRate::Fps24,
        86_400,
        48_000,
        960,
        PullDownMode::None,
    )
    .map_err(|e| e.to_string())?;
    let mut registry = HitpointRegistry::new();
    registry
        .insert(HitpointMarker {
            id: 1,
            label_zh: "片头标题淡入".to_owned(),
            raw_us: 4_000_000,
            priority: HitpointPriority::Critical,
            smpte_locked: true,
            tolerance_ms: 5,
        })
        .map_err(|e| e.to_string())?;
    registry
        .insert(HitpointMarker {
            id: 2,
            label_zh: "门扉重击闭合".to_owned(),
            raw_us: 7_750_000,
            priority: HitpointPriority::Critical,
            smpte_locked: true,
            tolerance_ms: 5,
        })
        .map_err(|e| e.to_string())?;
    registry
        .insert(HitpointMarker {
            id: 3,
            label_zh: "远景日出落点".to_owned(),
            raw_us: 11_750_000,
            priority: HitpointPriority::Accent,
            smpte_locked: true,
            tolerance_ms: 10,
        })
        .map_err(|e| e.to_string())?;

    let snap_policy = HitpointSnapPolicy {
        rounding_mode: FrameRoundingMode::NearestFrame,
        snap_window_subframes: 40,
        enforce_strict_frame_for_critical: true,
    };
    let base_tempo = TempoMap::new(
        120_000,
        MeterSignature::new(4, 4).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let constraint = default_constraint().map_err(|e| e.to_string())?;
    let targets = vec![
        HitpointAlignmentTarget {
            hitpoint_id: 1,
            target_tick: 7_680,
        },
        HitpointAlignmentTarget {
            hitpoint_id: 2,
            target_tick: 15_360,
        },
        HitpointAlignmentTarget {
            hitpoint_id: 3,
            target_tick: 23_040,
        },
    ];

    let report = plan_multi_hitpoint_alignment(
        &sync,
        &registry,
        &snap_policy,
        &base_tempo,
        &targets,
        &constraint,
    )
    .map_err(|e| e.to_string())?;

    assert!(report.all_within_tolerance);
    assert_eq!(report.segments.len(), 3);
    assert!(report.max_abs_error_us <= 1_000);
    assert_eq!(report.segments[0].solved_bpm_milli, 120_000);
    assert_eq!(report.segments[1].solved_bpm_milli, 128_000);
    assert!(report.summary_zh.contains("全部达标"));

    let t3_us = report
        .aligned_tempo_map
        .tick_to_us(23_040, sync.ppqn)
        .map_err(|e| e.to_string())?;
    assert!(
        t3_us.abs_diff(
            report.segments[2]
                .target_timecode
                .to_microseconds()
                .map_err(|e| e.to_string())?
                - 3_600_000_000
        ) <= 1_000
    );
    Ok(())
}

#[test]
fn invalid_inputs_return_simplified_chinese_diagnostics() -> Result<(), String> {
    let err_sr = VideoSyncConfig::new(SmpteFrameRate::Fps24, 0, 22_050, 960, PullDownMode::None);
    assert!(matches!(
        err_sr,
        Err(VideoSmpteSpecError::InvalidSampleRate {
            sample_rate_hz: 22_050
        })
    ));
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("不支持的音频采样率"));
    }

    let err_meter = MeterSignature::new(4, 3);
    assert!(matches!(
        err_meter,
        Err(VideoSmpteSpecError::InvalidMeterSignature {
            numerator: 4,
            denominator: 3
        })
    ));

    let err_bpm = TempoMap::new(
        500_000,
        MeterSignature::new(4, 4).map_err(|e| e.to_string())?,
    );
    assert!(matches!(
        err_bpm,
        Err(VideoSmpteSpecError::InvalidBpmMilli { bpm_milli: 500_000 })
    ));

    let constraint = default_constraint().map_err(|e| e.to_string())?;
    let err_warp = solve_tempo_warp_to_hitpoint(0, 0, 7_680, 500_000, 120_000, 960, &constraint);
    assert!(matches!(
        err_warp,
        Err(VideoSmpteSpecError::NoFeasibleTempoWarp { .. })
    ));
    if let Err(err) = err_warp {
        assert!(err.to_string().contains("无法满足变拍对帧速度约束"));
    }

    let mut reg = HitpointRegistry::new();
    let err_empty = reg.insert(HitpointMarker {
        id: 99,
        label_zh: "   ".to_owned(),
        raw_us: 1_000_000,
        priority: HitpointPriority::Accent,
        smpte_locked: false,
        tolerance_ms: 10,
    });
    assert!(matches!(
        err_empty,
        Err(VideoSmpteSpecError::EmptyHitpointLabel { hitpoint_id: 99 })
    ));
    Ok(())
}

#[test]
fn day_overflow_and_duplicate_hitpoint_id_are_rejected() -> Result<(), String> {
    let day_frames_24 = SmpteFrameRate::Fps24.frames_per_day();
    assert_eq!(day_frames_24, 2_073_600);
    let overflow = SmpteTimecode::from_total_frames(day_frames_24, 0, SmpteFrameRate::Fps24);
    assert!(matches!(
        overflow,
        Err(VideoSmpteSpecError::TimecodeDayOverflow { .. })
    ));

    let mut reg = HitpointRegistry::new();
    let marker = HitpointMarker {
        id: 7,
        label_zh: "转场重音".to_owned(),
        raw_us: 3_000_000,
        priority: HitpointPriority::Accent,
        smpte_locked: true,
        tolerance_ms: 15,
    };
    reg.insert(marker.clone()).map_err(|e| e.to_string())?;
    let dup = reg.insert(marker);
    assert!(matches!(
        dup,
        Err(VideoSmpteSpecError::DuplicateHitpointId { hitpoint_id: 7 })
    ));
    let removed = reg.remove(7).map_err(|e| e.to_string())?;
    assert_eq!(removed.id, 7);
    assert!(reg.is_empty());
    Ok(())
}
