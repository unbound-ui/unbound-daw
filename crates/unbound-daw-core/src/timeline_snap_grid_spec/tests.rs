use super::*;

#[test]
fn time_signature_bar_and_beat_ticks_match_ppq() -> Result<(), SnapGridError> {
    let four_four = TimeSignature::new(4, 4)?;
    assert_eq!(four_four.beat_ticks(960)?, 960);
    assert_eq!(four_four.bar_ticks(960)?, 3840);

    let six_eight = TimeSignature::new(6, 8)?;
    assert_eq!(six_eight.beat_ticks(960)?, 480);
    assert_eq!(six_eight.bar_ticks(960)?, 2880);

    let five_four = TimeSignature::new(5, 4)?;
    assert_eq!(five_four.bar_ticks(960)?, 4800);
    Ok(())
}

#[test]
fn invalid_time_signature_and_ppq_return_chinese_errors() {
    let err = TimeSignature::new(0, 4).err();
    assert!(matches!(
        err,
        Some(SnapGridError::InvalidTimeSignatureNumerator(0))
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("拍号分子"));
    }

    let err = TimeSignature::new(4, 3).err();
    assert!(matches!(
        err,
        Some(SnapGridError::InvalidTimeSignatureDenominator(3))
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("拍号分母"));
    }

    let err = TimeSignature::four_four().beat_ticks(0).err();
    assert!(matches!(err, Some(SnapGridError::InvalidPpq(0))));
    if let Some(e) = err {
        assert!(e.to_string().contains("大于零"));
    }
}

#[test]
fn triplet_and_dotted_step_ticks_are_exact_at_960_ppq() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    assert_eq!(cfg.step_ticks_exact()?, 240);

    cfg.division = GridBaseDivision::Quarter;
    cfg.feel = GridFeel::Triplet;
    assert_eq!(cfg.step_ticks_exact()?, 640);

    cfg.division = GridBaseDivision::Eighth;
    cfg.feel = GridFeel::Triplet;
    assert_eq!(cfg.step_ticks_exact()?, 320);

    cfg.division = GridBaseDivision::Sixteenth;
    cfg.feel = GridFeel::Triplet;
    assert_eq!(cfg.step_ticks_exact()?, 160);

    cfg.division = GridBaseDivision::Eighth;
    cfg.feel = GridFeel::Dotted;
    assert_eq!(cfg.step_ticks_exact()?, 720);

    cfg.division = GridBaseDivision::Quarter;
    cfg.feel = GridFeel::Quintuplet;
    assert_eq!(cfg.step_ticks_exact()?, 768);
    Ok(())
}

#[test]
fn non_divisible_tuplet_reports_reduced_rational_error() {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.ppq = 480;
    cfg.division = GridBaseDivision::Sixteenth;
    cfg.feel = GridFeel::Septuplet;

    let err = cfg.step_ticks_exact().err();
    assert!(matches!(
        err,
        Some(SnapGridError::NonIntegerGridStep {
            numerator: 480,
            denominator: 7
        })
    ));
}

#[test]
fn absolute_rounding_modes_handle_midpoint_ties() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Quarter;
    cfg.rounding = SnapRounding::NearestPreferDown;
    assert_eq!(snap_tick(480, &cfg, 0)?.snapped_tick, 0);

    cfg.rounding = SnapRounding::NearestPreferUp;
    assert_eq!(snap_tick(480, &cfg, 0)?.snapped_tick, 960);

    cfg.rounding = SnapRounding::Floor;
    assert_eq!(snap_tick(959, &cfg, 0)?.snapped_tick, 0);

    cfg.rounding = SnapRounding::Ceil;
    assert_eq!(snap_tick(1, &cfg, 0)?.snapped_tick, 960);
    Ok(())
}

#[test]
fn relative_mode_preserves_phase_offset() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Quarter;
    cfg.mode = SnapMode::Relative;

    let result = snap_tick(1050, &cfg, 120)?;
    assert_eq!(result.snapped_tick, 1080);
    assert_eq!(result.delta_ticks, 30);
    assert!(result.was_snapped);
    Ok(())
}

#[test]
fn magnetic_mode_respects_radius_threshold() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Quarter;
    cfg.mode = SnapMode::Magnetic;
    cfg.magnet_radius_ticks = 50;

    let inside = snap_tick(920, &cfg, 0)?;
    assert_eq!(inside.snapped_tick, 960);
    assert!(inside.was_snapped);

    let outside = snap_tick(850, &cfg, 0)?;
    assert_eq!(outside.snapped_tick, 850);
    assert!(!outside.was_snapped);
    assert_eq!(outside.delta_ticks, 0);
    Ok(())
}

#[test]
fn snap_strength_interpolates_deterministically() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Quarter;
    cfg.strength_pct = 50;

    let half = snap_tick(800, &cfg, 0)?;
    assert_eq!(half.snapped_tick, 880);

    cfg.strength_pct = 0;
    let zero = snap_tick(800, &cfg, 0)?;
    assert_eq!(zero.snapped_tick, 800);
    assert!(!zero.was_snapped);

    cfg.strength_pct = 101;
    assert!(matches!(
        snap_tick(800, &cfg, 0),
        Err(SnapGridError::InvalidSnapStrength(101))
    ));
    Ok(())
}

#[test]
fn snap_delta_signed_and_range_preserve_length() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Quarter;

    let res = snap_delta_signed(960, -50, &cfg)?;
    assert_eq!(res.snapped_tick, 960);

    let underflow = snap_delta_signed(100, -200, &cfg);
    assert!(matches!(underflow, Err(SnapGridError::TickUnderflow)));

    let (new_start, new_end) = snap_range_preserving_length(100, 500, &cfg)?;
    assert_eq!(new_start, 0);
    assert_eq!(new_end - new_start, 400);
    Ok(())
}

#[test]
fn navigation_and_alignment_helpers_work_for_triplets() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Eighth;
    cfg.feel = GridFeel::Triplet;

    assert!(is_aligned_to_grid(0, &cfg)?);
    assert!(is_aligned_to_grid(320, &cfg)?);
    assert!(!is_aligned_to_grid(240, &cfg)?);

    assert_eq!(next_grid_line(0, &cfg)?, 320);
    assert_eq!(next_grid_line(1, &cfg)?, 320);
    assert_eq!(prev_grid_line(640, &cfg)?, 320);
    assert_eq!(prev_grid_line(500, &cfg)?, 320);
    Ok(())
}

#[test]
fn adaptive_division_scales_with_zoom_density() -> Result<(), SnapGridError> {
    let ts = TimeSignature::four_four();
    let far = AdaptiveGridRule::new(40.0, 24.0)?;
    assert_eq!(
        select_adaptive_division(ts, GridFeel::Straight, far)?,
        GridBaseDivision::Bar
    );

    let mid = AdaptiveGridRule::new(160.0, 24.0)?;
    assert_eq!(
        select_adaptive_division(ts, GridFeel::Straight, mid)?,
        GridBaseDivision::Quarter
    );

    let close = AdaptiveGridRule::new(1280.0, 24.0)?;
    assert_eq!(
        select_adaptive_division(ts, GridFeel::Straight, close)?,
        GridBaseDivision::ThirtySecond
    );

    assert!(matches!(
        AdaptiveGridRule::new(f64::NAN, 16.0),
        Err(SnapGridError::InvalidAdaptiveDensity)
    ));
    Ok(())
}

#[test]
fn enumerate_grid_lines_labels_bar_beat_and_triplet_ticks() -> Result<(), SnapGridError> {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::Eighth;
    cfg.feel = GridFeel::Triplet;

    let lines = enumerate_grid_lines(0, 3840, &cfg)?;
    assert_eq!(lines.len(), 12);
    assert_eq!(lines[0].kind, GridLineKind::Bar);
    assert_eq!(lines[0].bar_index, 0);
    assert_eq!(lines[0].beat_index, 0);
    assert_eq!(lines[1].kind, GridLineKind::TupletSubdivision);
    assert_eq!(lines[1].tick, 320);
    assert_eq!(lines[3].kind, GridLineKind::Beat);
    assert_eq!(lines[3].tick, 960);
    assert_eq!(lines[3].beat_index, 1);

    let err = enumerate_grid_lines(960, 960, &cfg);
    assert!(matches!(
        err,
        Err(SnapGridError::EmptyGridRange {
            start_tick: 960,
            end_tick: 960
        })
    ));
    Ok(())
}

#[test]
fn enumerate_grid_lines_guards_against_excessive_output() {
    let mut cfg = SnapConfig::default_sixteenth();
    cfg.division = GridBaseDivision::CustomTicks(1);
    let err = enumerate_grid_lines(0, 20_000, &cfg);
    assert!(matches!(
        err,
        Err(SnapGridError::TooManyGridLines {
            estimated: 20_000,
            limit: MAX_GRID_LINES
        })
    ));
}
