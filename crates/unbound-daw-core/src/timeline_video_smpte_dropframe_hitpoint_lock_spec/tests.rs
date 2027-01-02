use super::*;

fn ensure_ok<T>(res: Result<T, SmpteHitpointError>) -> Result<T, String> {
    res.map_err(|e| e.to_string())
}

#[test]
fn test_spec_version_non_empty() {
    assert!(spec_version().contains("dropframe_hitpoint_lock_spec"));
}

#[test]
fn test_frame_rate_metadata() {
    assert_eq!(SmpteFrameRate::Fps2997Df.frames_per_hour(), 107_892);
    assert_eq!(SmpteFrameRate::Fps5994Df.frames_per_hour(), 215_784);
    assert_eq!(SmpteFrameRate::Fps2997Ndf.frames_per_hour(), 108_000);
    assert_eq!(SmpteFrameRate::Fps5994Ndf.frames_per_hour(), 216_000);
    assert!(SmpteFrameRate::Fps2997Df.is_drop_frame());
    assert!(SmpteFrameRate::Fps5994Df.is_drop_frame());
    assert!(!SmpteFrameRate::Fps2997Ndf.is_drop_frame());
    assert_eq!(SmpteFrameRate::Fps2997Df.separator(), ';');
    assert_eq!(SmpteFrameRate::Fps30.separator(), ':');
    assert_eq!(SmpteFrameRate::all().len(), 10);
}

#[test]
fn test_2997_df_minute_rollover_boundaries() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Df;
    let tc_before = ensure_ok(SmpteTimecode::from_frame_index(rate, 1799))?;
    assert_eq!(tc_before.format_canonical(), "00:00:59;29");

    let tc_after = ensure_ok(SmpteTimecode::from_frame_index(rate, 1800))?;
    assert_eq!(tc_after.format_canonical(), "00:01:00;02");

    let tc_before_10 = ensure_ok(SmpteTimecode::from_frame_index(rate, 17_981))?;
    assert_eq!(tc_before_10.format_canonical(), "00:09:59;29");

    let tc_at_10 = ensure_ok(SmpteTimecode::from_frame_index(rate, 17_982))?;
    assert_eq!(tc_at_10.format_canonical(), "00:10:00;00");

    let tc_at_10_01 = ensure_ok(SmpteTimecode::from_frame_index(rate, 17_983))?;
    assert_eq!(tc_at_10_01.format_canonical(), "00:10:00;01");

    let tc_at_10_02 = ensure_ok(SmpteTimecode::from_frame_index(rate, 17_984))?;
    assert_eq!(tc_at_10_02.format_canonical(), "00:10:00;02");

    let tc_at_11_02 = ensure_ok(SmpteTimecode::from_frame_index(rate, 19_782))?;
    assert_eq!(tc_at_11_02.format_canonical(), "00:11:00;02");

    let tc_one_hour = ensure_ok(SmpteTimecode::from_frame_index(rate, 107_892))?;
    assert_eq!(tc_one_hour.format_canonical(), "01:00:00;00");
    Ok(())
}

#[test]
fn test_5994_df_minute_rollover_boundaries() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps5994Df;
    let tc_before = ensure_ok(SmpteTimecode::from_frame_index(rate, 3599))?;
    assert_eq!(tc_before.format_canonical(), "00:00:59;59");

    let tc_after = ensure_ok(SmpteTimecode::from_frame_index(rate, 3600))?;
    assert_eq!(tc_after.format_canonical(), "00:01:00;04");

    let tc_at_10 = ensure_ok(SmpteTimecode::from_frame_index(rate, 35_964))?;
    assert_eq!(tc_at_10.format_canonical(), "00:10:00;00");

    let tc_at_10_03 = ensure_ok(SmpteTimecode::from_frame_index(rate, 35_967))?;
    assert_eq!(tc_at_10_03.format_canonical(), "00:10:00;03");

    let tc_at_10_04 = ensure_ok(SmpteTimecode::from_frame_index(rate, 35_968))?;
    assert_eq!(tc_at_10_04.format_canonical(), "00:10:00;04");

    let tc_one_hour = ensure_ok(SmpteTimecode::from_frame_index(rate, 215_784))?;
    assert_eq!(tc_one_hour.format_canonical(), "01:00:00;00");
    Ok(())
}

#[test]
fn test_drop_frame_roundtrip_dense() -> Result<(), String> {
    for rate in [SmpteFrameRate::Fps2997Df, SmpteFrameRate::Fps5994Df] {
        for frame in (0..45_000).step_by(37) {
            let tc = ensure_ok(SmpteTimecode::from_frame_index(rate, frame))?;
            let back = ensure_ok(tc.to_frame_index())?;
            assert_eq!(back, frame);
        }
    }
    Ok(())
}

#[test]
fn test_reject_dropped_timecode_values() {
    let err29 = SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 0);
    assert!(matches!(
        err29,
        Err(SmpteHitpointError::DroppedTimecodeValue { .. })
    ));
    let err29_1 = SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 1);
    assert!(matches!(
        err29_1,
        Err(SmpteHitpointError::DroppedTimecodeValue { .. })
    ));
    assert!(SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 10, 0, 0).is_ok());
    assert!(SmpteTimecode::new(SmpteFrameRate::Fps5994Df, 0, 2, 0, 3).is_err());
    assert!(SmpteTimecode::new(SmpteFrameRate::Fps5994Df, 0, 2, 0, 4).is_ok());
}

#[test]
fn test_parse_and_format_canonical() -> Result<(), String> {
    let tc_df = ensure_ok(SmpteTimecode::parse(
        SmpteFrameRate::Fps2997Df,
        "01:00:00;00",
    ))?;
    assert_eq!(tc_df.format_canonical(), "01:00:00;00");
    assert_eq!(ensure_ok(tc_df.to_frame_index())?, 107_892);

    let wrong_sep = SmpteTimecode::parse(SmpteFrameRate::Fps2997Df, "01:00:00:00");
    assert!(matches!(
        wrong_sep,
        Err(SmpteHitpointError::InvalidSeparator {
            expected: ';',
            found: ':'
        })
    ));

    let bad_fmt = SmpteTimecode::parse(SmpteFrameRate::Fps24, "1:00:00:00");
    assert!(matches!(
        bad_fmt,
        Err(SmpteHitpointError::InvalidTimecodeFormat(_))
    ));
    Ok(())
}

#[test]
fn test_sample_and_subframe_conversions() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Df;
    let tc = ensure_ok(SmpteTimecode::from_frame_index(rate, 107_892))?;
    let samples = ensure_ok(tc.to_samples(48_000))?;
    let back = ensure_ok(SmpteTimecode::from_samples(rate, samples, 48_000))?;
    assert_eq!(back, tc);

    let half_frame = ensure_ok(subframe_offset_samples(SmpteFrameRate::Fps30, 40, 48_000))?;
    assert_eq!(half_frame, 800);

    assert!(matches!(
        subframe_offset_samples(SmpteFrameRate::Fps30, 80, 48_000),
        Err(SmpteHitpointError::InvalidSubframe(80))
    ));
    Ok(())
}

#[test]
fn test_df_ndf_drift_one_hour() -> Result<(), String> {
    let report = ensure_ok(compute_df_ndf_drift(SmpteFrameRate::Fps2997Df, 107_892))?;
    assert_eq!(report.df_timecode.format_canonical(), "01:00:00;00");
    assert_eq!(report.ndf_timecode.format_canonical(), "00:59:56:12");
    assert_eq!(report.drift_frames, 108);
    assert!((report.drift_milliseconds - 3603.6).abs() < 0.1);
    Ok(())
}

#[test]
fn test_hitpoint_registry_locking_and_tempo_update() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Df;
    let mut reg = ensure_ok(HitpointRegistry::new(rate, 48_000, 107_892))?;

    let hp1 = ensure_ok(reg.register(
        1,
        "开场冲击".to_string(),
        HitpointCategory::Impact,
        HitpointLockMode::LockedToTimecode,
        300,
        Some(4.0),
    ))?;
    assert_eq!(hp1.timecode.format_canonical(), "01:00:10;00");

    ensure_ok(reg.register(
        2,
        "主旋律重音".to_string(),
        HitpointCategory::MusicAccent,
        HitpointLockMode::LockedToBeat,
        600,
        Some(8.0),
    ))?;
    assert_eq!(reg.locked_count(), 2);

    assert!(matches!(
        reg.reposition_by_frame(1, 350),
        Err(SmpteHitpointError::HitpointLocked(1))
    ));
    assert!(matches!(
        reg.remove(2),
        Err(SmpteHitpointError::HitpointLocked(2))
    ));

    let map = ensure_ok(TempoMap::new_constant(120.0, 4, 4, 960))?;
    let updated = ensure_ok(reg.apply_tempo_map_to_beat_locked(&map))?;
    assert_eq!(updated, 1);

    let after_hp1 = reg.get(1);
    let after_hp2 = reg.get(2);
    assert_eq!(after_hp1.map(|h| h.frame_index), Some(300));
    if let Some(h2) = after_hp2 {
        assert!((h2.seconds - 4.0).abs() < 1e-9);
    } else {
        return Err("击点 2 不应为空".to_string());
    }

    ensure_ok(reg.set_lock_mode(2, HitpointLockMode::Free))?;
    let removed = ensure_ok(reg.remove(2))?;
    assert_eq!(removed.id, 2);
    assert_eq!(reg.count(), 1);
    Ok(())
}

#[test]
fn test_tempo_map_bar_beat_tick() -> Result<(), String> {
    let map = ensure_ok(TempoMap::new_constant(120.0, 4, 4, 960))?;
    assert!((ensure_ok(map.beat_to_seconds(4.0))? - 2.0).abs() < 1e-9);
    assert!((ensure_ok(map.seconds_to_beat(2.0))? - 4.0).abs() < 1e-9);
    assert_eq!(ensure_ok(map.beat_to_tick(1.5))?, 1440);
    assert_eq!(ensure_ok(map.beat_to_bar_beat_tick(5.5))?, (2, 2, 480));
    Ok(())
}

#[test]
fn test_solve_uniform_tempo_exact() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps2997Df;
    let mut reg = ensure_ok(HitpointRegistry::new(rate, 48_000, 0))?;
    for (id, sec, beat) in [(1, 0.0, 0.0), (2, 2.0, 4.0), (3, 4.0, 8.0)] {
        let frame = ensure_ok(reg.snap_to_nearest_frame(sec))?;
        ensure_ok(reg.register(
            id,
            format!("击点{id}"),
            HitpointCategory::Cut,
            HitpointLockMode::LockedToTimecode,
            frame,
            Some(beat),
        ))?;
    }
    let list = reg.ordered_by_time();
    let fit = ensure_ok(solve_uniform_tempo(
        &list,
        TempoRangePolicy::standard_film(),
        rate,
        20.0,
    ))?;
    assert!((fit.bpm - 120.0).abs() < 0.5);
    assert_eq!(fit.matched_count, 3);
    assert!(fit.max_abs_error_ms < 20.0);
    Ok(())
}

#[test]
fn test_solve_piecewise_tempo_exact() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps24;
    let mut reg = ensure_ok(HitpointRegistry::new(rate, 48_000, 0))?;
    ensure_ok(reg.register(
        1,
        "起点".to_string(),
        HitpointCategory::CueStart,
        HitpointLockMode::LockedToTimecode,
        0,
        Some(0.0),
    ))?;
    ensure_ok(reg.register(
        2,
        "加速段".to_string(),
        HitpointCategory::Impact,
        HitpointLockMode::LockedToTimecode,
        48,
        Some(4.0),
    ))?;
    ensure_ok(reg.register(
        3,
        "终点".to_string(),
        HitpointCategory::CueEnd,
        HitpointLockMode::LockedToTimecode,
        96,
        Some(10.0),
    ))?;
    let list = reg.ordered_by_time();
    let fit = ensure_ok(solve_piecewise_tempo(
        &list,
        TempoRangePolicy::standard_film(),
        rate,
        4,
        4,
        960,
    ))?;
    assert_eq!(fit.tempo_map.segments().len(), 2);
    assert!((fit.min_segment_bpm - 120.0).abs() < 1e-6);
    assert!((fit.max_segment_bpm - 180.0).abs() < 1e-6);
    assert!(fit.max_abs_error_ms < 1e-6);
    Ok(())
}

#[test]
fn test_grid_search_constant_tempo() -> Result<(), String> {
    let rate = SmpteFrameRate::Fps24;
    let mut reg = ensure_ok(HitpointRegistry::new(rate, 48_000, 0))?;
    for (id, frame) in [(1, 0), (2, 12), (3, 24), (4, 36), (5, 48)] {
        ensure_ok(reg.register(
            id,
            format!("网格{id}"),
            HitpointCategory::MusicAccent,
            HitpointLockMode::Free,
            frame,
            None,
        ))?;
    }
    let list = reg.ordered_by_time();
    let res = ensure_ok(find_best_constant_tempo_grid_search(
        &list,
        TempoRangePolicy {
            min_bpm: 100.0,
            max_bpm: 140.0,
            default_bpm: 120.0,
        },
        1.0,
        5.0,
        5,
    ))?;
    assert_eq!(res.best.matched_count, 5);
    assert!((res.best.bpm - 120.0).abs() < 1.5);
    assert_eq!(res.top_candidates.len(), 5);
    Ok(())
}

#[test]
fn test_evaluate_alignment_and_offset_frames() -> Result<(), String> {
    let tc = ensure_ok(SmpteTimecode::new(SmpteFrameRate::Fps2997Df, 0, 1, 0, 2))?;
    let prev = ensure_ok(tc.offset_frames(-1))?;
    assert_eq!(prev.format_canonical(), "00:00:59;29");

    let rate = SmpteFrameRate::Fps24;
    let mut reg = ensure_ok(HitpointRegistry::new(rate, 48_000, 0))?;
    ensure_ok(reg.register(
        1,
        "A".to_string(),
        HitpointCategory::Cut,
        HitpointLockMode::Free,
        24,
        Some(2.0),
    ))?;
    let map = ensure_ok(TempoMap::new_constant(120.0, 4, 4, 960))?;
    let report = ensure_ok(evaluate_hitpoint_alignment(
        &reg.ordered_by_time(),
        &map,
        rate,
        1.0,
    ))?;
    assert_eq!(report.matched_count, 1);
    assert!(report.max_abs_error_ms < 1e-6);
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() {
    let samples = [
        SmpteHitpointError::FrameIndexOverflow,
        SmpteHitpointError::NegativeTimeValue,
        SmpteHitpointError::NoHitpointsProvided,
        SmpteHitpointError::TooFewHitpointsForFit,
        SmpteHitpointError::InvalidBeatOrder,
        SmpteHitpointError::InvalidTimeOrder,
        SmpteHitpointError::HitpointLocked(7),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
