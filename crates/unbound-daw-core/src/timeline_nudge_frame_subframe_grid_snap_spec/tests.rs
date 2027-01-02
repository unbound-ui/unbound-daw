use super::{
    BoundaryPolicy, GridSpec, NudgeDirection, NudgeRejectionReason, NudgeSpecError,
    NudgeStepConfig, NudgeUnit, RoundingMode, SnapMode, TimecodePosition, TimecodeRate,
    TimelineClip, TimelineNudgeSession, compute_nudge_target, div_round_u128,
    microseconds_to_samples_round, milliseconds_to_samples_round, quantize_to_grid,
    samples_to_milliseconds_round, subframe_step_to_samples, ticks_to_samples_round,
};

fn make_clip(id: &str, track_id: &str, start: u64, duration: u64) -> TimelineClip {
    TimelineClip {
        id: id.to_owned(),
        track_id: track_id.to_owned(),
        start_samples: start,
        duration_samples: duration,
        locked: false,
        group_id: None,
    }
}

fn default_config(unit: NudgeUnit) -> NudgeStepConfig {
    NudgeStepConfig {
        sample_rate_hz: 48_000,
        unit,
        multiplier: 1,
        rounding: RoundingMode::Nearest,
        boundary_policy: BoundaryPolicy::ClampToZero,
        grid: GridSpec::disabled(),
    }
}

#[test]
fn test_div_round_modes() -> Result<(), NudgeSpecError> {
    assert_eq!(div_round_u128(7, 4, RoundingMode::Floor)?, 1);
    assert_eq!(div_round_u128(7, 4, RoundingMode::Ceil)?, 2);
    assert_eq!(div_round_u128(7, 4, RoundingMode::Nearest)?, 2);
    assert_eq!(div_round_u128(5, 4, RoundingMode::Nearest)?, 1);
    assert_eq!(div_round_u128(6, 4, RoundingMode::Nearest)?, 2);
    assert_eq!(div_round_u128(8, 4, RoundingMode::Ceil)?, 2);
    assert!(div_round_u128(10, 0, RoundingMode::Nearest).is_err());
    Ok(())
}

#[test]
fn test_milliseconds_and_microseconds_conversion() -> Result<(), NudgeSpecError> {
    assert_eq!(
        milliseconds_to_samples_round(10, 48_000, RoundingMode::Nearest)?,
        480
    );
    assert_eq!(
        milliseconds_to_samples_round(1, 44_100, RoundingMode::Floor)?,
        44
    );
    assert_eq!(
        milliseconds_to_samples_round(1, 44_100, RoundingMode::Ceil)?,
        45
    );
    assert_eq!(
        microseconds_to_samples_round(250, 48_000, RoundingMode::Nearest)?,
        12
    );
    assert_eq!(
        samples_to_milliseconds_round(480, 48_000, RoundingMode::Nearest)?,
        10
    );
    assert!(milliseconds_to_samples_round(1, 0, RoundingMode::Nearest).is_err());
    assert!(milliseconds_to_samples_round(1, 800_000, RoundingMode::Nearest).is_err());
    Ok(())
}

#[test]
fn test_subframe_conversion_and_timecode_roundtrip() -> Result<(), NudgeSpecError> {
    let one_frame_24 = subframe_step_to_samples(
        1,
        0,
        TimecodeRate::Fps24,
        100,
        48_000,
        RoundingMode::Nearest,
    )?;
    assert_eq!(one_frame_24, 2_000);

    let quarter_frame_24 = subframe_step_to_samples(
        0,
        25,
        TimecodeRate::Fps24,
        100,
        48_000,
        RoundingMode::Nearest,
    )?;
    assert_eq!(quarter_frame_24, 500);

    let one_frame_30 =
        subframe_step_to_samples(1, 0, TimecodeRate::Fps30, 80, 48_000, RoundingMode::Nearest)?;
    assert_eq!(one_frame_30, 1_600);

    let pos = TimecodePosition {
        hours: 0,
        minutes: 1,
        seconds: 12,
        frames: 15,
        subframes: 40,
        rate: TimecodeRate::Fps25,
        subframes_per_frame: 80,
    };
    let samples = pos.to_samples(48_000, RoundingMode::Nearest)?;
    let restored = TimecodePosition::from_samples(samples, 48_000, TimecodeRate::Fps25, 80)?;
    assert_eq!(restored, pos);
    Ok(())
}

#[test]
fn test_drop_frame_timecode_roundtrip() -> Result<(), NudgeSpecError> {
    let tc_before = TimecodePosition {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        subframes: 0,
        rate: TimecodeRate::Fps29_97Drop,
        subframes_per_frame: 100,
    };
    let samples = tc_before.to_samples(48_000, RoundingMode::Nearest)?;
    let tc_after =
        TimecodePosition::from_samples(samples, 48_000, TimecodeRate::Fps29_97Drop, 100)?;
    assert_eq!(tc_after.hours, 0);
    assert_eq!(tc_after.minutes, 1);
    assert_eq!(tc_after.seconds, 0);
    assert_eq!(tc_after.frames, 2);
    assert_eq!(tc_after.subframes, 0);
    Ok(())
}

#[test]
fn test_ticks_to_samples_conversion() -> Result<(), NudgeSpecError> {
    let samples = ticks_to_samples_round(480, 480, 120_000, 48_000, RoundingMode::Nearest)?;
    assert_eq!(samples, 24_000);
    let sixteenth = ticks_to_samples_round(120, 480, 120_000, 48_000, RoundingMode::Nearest)?;
    assert_eq!(sixteenth, 6_000);
    assert!(ticks_to_samples_round(120, 0, 120_000, 48_000, RoundingMode::Nearest).is_err());
    assert!(ticks_to_samples_round(120, 480, 0, 48_000, RoundingMode::Nearest).is_err());
    Ok(())
}

#[test]
fn test_quantize_to_grid_modes() -> Result<(), NudgeSpecError> {
    assert_eq!(
        quantize_to_grid(1_050, 1_000, 0, RoundingMode::Nearest)?,
        1_000
    );
    assert_eq!(
        quantize_to_grid(1_500, 1_000, 0, RoundingMode::Nearest)?,
        2_000
    );
    assert_eq!(
        quantize_to_grid(1_950, 1_000, 0, RoundingMode::Floor)?,
        1_000
    );
    assert_eq!(
        quantize_to_grid(1_010, 1_000, 0, RoundingMode::Ceil)?,
        2_000
    );
    assert_eq!(
        quantize_to_grid(1_250, 500, 200, RoundingMode::Nearest)?,
        1_200
    );
    assert_eq!(quantize_to_grid(100, 500, 600, RoundingMode::Nearest)?, 100);
    assert!(quantize_to_grid(100, 0, 0, RoundingMode::Nearest).is_err());
    Ok(())
}

#[test]
fn test_grid_snap_modes_and_validation() -> Result<(), NudgeSpecError> {
    let invalid = GridSpec {
        interval_samples: 1_000,
        origin_samples: 0,
        snap_mode: SnapMode::Magnetic {
            tolerance_samples: 600,
        },
    };
    assert_eq!(
        invalid.validate(),
        Err(NudgeSpecError::InvalidSnapTolerance)
    );

    let abs_grid = GridSpec {
        interval_samples: 500,
        origin_samples: 0,
        snap_mode: SnapMode::AbsoluteGrid,
    };
    let (pos, snapped, clamped) = compute_nudge_target(
        100,
        NudgeDirection::Right,
        480,
        &abs_grid,
        RoundingMode::Nearest,
        BoundaryPolicy::ClampToZero,
        "c1",
    )?;
    assert_eq!(pos, 500);
    assert!(snapped);
    assert!(!clamped);

    let rel_grid = GridSpec {
        interval_samples: 500,
        origin_samples: 0,
        snap_mode: SnapMode::RelativeOffset,
    };
    let (rel_pos, rel_snapped, _) = compute_nudge_target(
        123,
        NudgeDirection::Right,
        480,
        &rel_grid,
        RoundingMode::Nearest,
        BoundaryPolicy::ClampToZero,
        "c1",
    )?;
    assert_eq!(rel_pos, 623);
    assert!(rel_snapped);

    let mag_grid = GridSpec {
        interval_samples: 1_000,
        origin_samples: 0,
        snap_mode: SnapMode::Magnetic {
            tolerance_samples: 80,
        },
    };
    let (mag_hit, hit_flag, _) = compute_nudge_target(
        0,
        NudgeDirection::Right,
        950,
        &mag_grid,
        RoundingMode::Nearest,
        BoundaryPolicy::ClampToZero,
        "c1",
    )?;
    assert_eq!(mag_hit, 1_000);
    assert!(hit_flag);

    let (mag_miss, miss_flag, _) = compute_nudge_target(
        0,
        NudgeDirection::Right,
        850,
        &mag_grid,
        RoundingMode::Nearest,
        BoundaryPolicy::ClampToZero,
        "c1",
    )?;
    assert_eq!(mag_miss, 850);
    assert!(!miss_flag);
    Ok(())
}

#[test]
fn test_boundary_policy_clamp_and_reject() -> Result<(), NudgeSpecError> {
    let grid = GridSpec::disabled();
    let (clamped_pos, _, clamped) = compute_nudge_target(
        200,
        NudgeDirection::Left,
        500,
        &grid,
        RoundingMode::Nearest,
        BoundaryPolicy::ClampToZero,
        "c1",
    )?;
    assert_eq!(clamped_pos, 0);
    assert!(clamped);

    let rejected = compute_nudge_target(
        200,
        NudgeDirection::Left,
        500,
        &grid,
        RoundingMode::Nearest,
        BoundaryPolicy::RejectNegative,
        "c1",
    );
    assert_eq!(
        rejected,
        Err(NudgeSpecError::NegativePositionNotAllowed {
            clip_id: String::from("c1"),
        })
    );
    Ok(())
}

#[test]
fn test_session_single_nudge_undo_redo() -> Result<(), NudgeSpecError> {
    let mut session = TimelineNudgeSession::new(48_000)?;
    session.insert_clip(make_clip("clip_a", "t1", 4_800, 9_600))?;

    let mut cfg = default_config(NudgeUnit::Milliseconds(10));
    cfg.multiplier = 2;
    let outcome = session.nudge_clip("clip_a", NudgeDirection::Right, &cfg)?;
    assert_eq!(outcome.previous_start, 4_800);
    assert_eq!(outcome.new_start, 5_760);
    assert_eq!(outcome.applied_delta, 960);
    assert_eq!(session.history_len(), 1);
    assert_eq!(session.redo_len(), 0);

    let undone = session.undo_last();
    assert!(undone.is_some());
    assert_eq!(session.clip("clip_a").map(|c| c.start_samples), Some(4_800));
    assert_eq!(session.history_len(), 0);
    assert_eq!(session.redo_len(), 1);

    let redone = session.redo_last();
    assert!(redone.is_some());
    assert_eq!(session.clip("clip_a").map(|c| c.start_samples), Some(5_760));
    assert_eq!(session.history_len(), 1);
    assert_eq!(session.redo_len(), 0);
    Ok(())
}

#[test]
fn test_session_batch_group_and_locked_skip() -> Result<(), NudgeSpecError> {
    let mut session = TimelineNudgeSession::new(48_000)?;
    let mut c1 = make_clip("c1", "t1", 1_000, 4_000);
    c1.group_id = Some(String::from("drums"));
    let mut c2 = make_clip("c2", "t2", 2_000, 4_000);
    c2.group_id = Some(String::from("drums"));
    c2.locked = true;
    let c3 = make_clip("c3", "t3", 3_000, 4_000);

    session.insert_clip(c1)?;
    session.insert_clip(c2)?;
    session.insert_clip(c3)?;
    assert_eq!(session.clip_count(), 3);

    let selected = session.select_group("drums");
    assert_eq!(selected, 2);
    assert_eq!(session.selection_count(), 2);

    let cfg = default_config(NudgeUnit::Samples(256));
    let report = session.nudge_selected(NudgeDirection::Left, &cfg)?;
    assert_eq!(report.applied_count, 1);
    assert_eq!(report.skipped_count, 1);
    assert_eq!(
        report.skipped.get("c2"),
        Some(&NudgeRejectionReason::Locked)
    );
    assert_eq!(session.clip("c1").map(|c| c.start_samples), Some(744));
    assert_eq!(session.clip("c2").map(|c| c.start_samples), Some(2_000));
    assert_eq!(session.clip("c3").map(|c| c.start_samples), Some(3_000));
    assert_eq!(report.total_abs_delta_samples, 256);

    session.clear_selection();
    assert_eq!(
        session.nudge_selected(NudgeDirection::Right, &cfg),
        Err(NudgeSpecError::ZeroBatchSelection)
    );
    Ok(())
}

#[test]
fn test_session_batch_reject_negative_and_missing() -> Result<(), NudgeSpecError> {
    let mut session = TimelineNudgeSession::new(48_000)?;
    session.insert_clip(make_clip("early", "t1", 100, 1_000))?;
    session.insert_clip(make_clip("late", "t2", 2_000, 1_000))?;

    let mut cfg = default_config(NudgeUnit::Samples(500));
    cfg.boundary_policy = BoundaryPolicy::RejectNegative;
    let ids = vec![
        String::from("early"),
        String::from("late"),
        String::from("missing"),
    ];
    let report = session.nudge_ids(&ids, NudgeDirection::Left, &cfg)?;
    assert_eq!(report.applied_count, 1);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(
        report.skipped.get("early"),
        Some(&NudgeRejectionReason::NegativePosition)
    );
    assert_eq!(
        report.skipped.get("missing"),
        Some(&NudgeRejectionReason::NotFound)
    );
    assert_eq!(session.clip("late").map(|c| c.start_samples), Some(1_500));
    Ok(())
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let err = NudgeSpecError::InvalidSampleRate { sample_rate_hz: 0 };
    assert!(err.to_string().contains("无效采样率"));
    let err2 = NudgeSpecError::LockedClip {
        clip_id: String::from("x1"),
    };
    assert!(err2.to_string().contains("锁定状态"));

    let mut bad_cfg = default_config(NudgeUnit::Samples(0));
    assert_eq!(
        bad_cfg.validate(),
        Err(NudgeSpecError::InvalidStepMagnitude)
    );
    bad_cfg.unit = NudgeUnit::Samples(10);
    bad_cfg.multiplier = 0;
    assert_eq!(
        bad_cfg.validate(),
        Err(NudgeSpecError::InvalidStepMagnitude)
    );
    bad_cfg.multiplier = 1;
    bad_cfg.unit = NudgeUnit::TimecodeFrames {
        frames: 0,
        subframes: 0,
        rate: TimecodeRate::Custom {
            numerator: 0,
            denominator: 1,
        },
        subframes_per_frame: 80,
    };
    assert_eq!(bad_cfg.validate(), Err(NudgeSpecError::InvalidTimecodeRate));
}
