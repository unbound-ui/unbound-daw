use super::{
    CompRegion, CompSpec, CompSpecError, CompViolationKind, CrossfadeCurve, TakeLane,
    build_comp_summary,
};

fn build_valid_spec() -> Result<CompSpec, CompSpecError> {
    let mut spec = CompSpec::new("vocal-comp-01", 0, 1000, 48_000, 16, 128, false)?;
    spec.add_lane(TakeLane::new("take-1", "录制一", 1200, 1, false))?;
    spec.add_lane(TakeLane::new("take-2", "录制二", 1000, 2, false))?;
    spec.add_region(CompRegion::new(
        "r1",
        "take-1",
        0,
        400,
        0,
        64,
        0.0,
        CrossfadeCurve::EqualPower,
    ))?;
    spec.add_region(CompRegion::new(
        "r2",
        "take-2",
        400,
        1000,
        64,
        32,
        -1.5,
        CrossfadeCurve::EqualPower,
    ))?;
    Ok(spec)
}

#[test]
fn valid_full_coverage_comp_passes() -> Result<(), CompSpecError> {
    let spec = build_valid_spec()?;
    let report = spec.ensure_valid()?;
    assert!(report.valid);
    assert_eq!(report.total_timeline_frames, 1000);
    assert_eq!(report.covered_frames, 1000);
    assert_eq!(report.gap_frames, 0);
    assert!((report.coverage_ratio - 1.0).abs() < 1e-9);
    assert!(report.gaps.is_empty());
    assert_eq!(report.boundaries.len(), 1);
    assert_eq!(report.boundaries[0].effective_crossfade_frames, 64);
    assert!(report.boundaries[0].curve_match);
    assert_eq!(report.used_lane_ids.len(), 2);
    let summary = build_comp_summary(&report);
    assert!(summary.contains("通过"));
    assert!(summary.contains("100.0%"));
    Ok(())
}

#[test]
fn constructor_rejects_invalid_parameters() {
    assert!(matches!(
        CompSpec::new("  ", 0, 100, 48_000, 0, 64, false),
        Err(CompSpecError::EmptyIdentifier { .. })
    ));
    assert!(matches!(
        CompSpec::new("s1", 100, 100, 48_000, 0, 64, false),
        Err(CompSpecError::InvalidTimelineRange { .. })
    ));
    assert!(matches!(
        CompSpec::new("s1", 0, 100, 0, 0, 64, false),
        Err(CompSpecError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        CompSpec::new("s1", 0, 100, 48_000, 80, 40, false),
        Err(CompSpecError::InvalidCrossfadeBounds { .. })
    ));
}

#[test]
fn detects_overlap_and_gap_violations() -> Result<(), CompSpecError> {
    let mut spec = CompSpec::new("comp-bad", 0, 1000, 48_000, 10, 100, false)?;
    spec.add_lane(TakeLane::new("t1", "轨一", 1000, 1, false))?;
    spec.add_region(CompRegion::new(
        "a",
        "t1",
        0,
        500,
        0,
        32,
        0.0,
        CrossfadeCurve::Linear,
    ))?;
    spec.add_region(CompRegion::new(
        "b",
        "t1",
        400,
        700,
        32,
        0,
        0.0,
        CrossfadeCurve::Linear,
    ))?;
    let report = spec.validate();
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::OverlappingRegions)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::UncoveredGap)
    );
    assert_eq!(report.gaps.len(), 1);
    assert_eq!(report.gaps[0].start_frame, 700);
    assert_eq!(report.gaps[0].end_frame, 1000);
    Ok(())
}

#[test]
fn allows_gaps_when_configured() -> Result<(), CompSpecError> {
    let mut spec = CompSpec::new("comp-gaps-ok", 0, 1000, 48_000, 0, 100, true)?;
    spec.add_lane(TakeLane::new("t1", "轨一", 1000, 1, false))?;
    spec.add_region(CompRegion::new(
        "a",
        "t1",
        100,
        400,
        0,
        0,
        0.0,
        CrossfadeCurve::SCurve,
    ))?;
    let report = spec.ensure_valid()?;
    assert_eq!(report.gaps.len(), 2);
    assert_eq!(report.gap_frames, 700);
    assert_eq!(report.covered_frames, 300);
    Ok(())
}

#[test]
fn detects_crossfade_curve_mismatch_and_bounds() -> Result<(), CompSpecError> {
    let mut spec = CompSpec::new("comp-xfade", 0, 600, 48_000, 32, 64, false)?;
    spec.add_lane(TakeLane::new("t1", "轨一", 600, 1, false))?;
    spec.add_region(CompRegion::new(
        "a",
        "t1",
        0,
        200,
        0,
        10,
        0.0,
        CrossfadeCurve::Linear,
    ))?;
    spec.add_region(CompRegion::new(
        "b",
        "t1",
        200,
        400,
        10,
        100,
        0.0,
        CrossfadeCurve::EqualPower,
    ))?;
    spec.add_region(CompRegion::new(
        "c",
        "t1",
        400,
        600,
        100,
        0,
        0.0,
        CrossfadeCurve::EqualPower,
    ))?;
    let report = spec.validate();
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::CrossfadeCurveMismatch)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::CrossfadeTooShort)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::CrossfadeTooLong)
    );
    Ok(())
}

#[test]
fn detects_lane_and_gain_violations() -> Result<(), CompSpecError> {
    let mut spec = CompSpec::new("comp-lane-err", 0, 500, 48_000, 0, 100, false)?;
    spec.add_lane(TakeLane::new("muted", "静音轨", 300, 1, true))?;
    spec.add_region(CompRegion::new(
        "r1",
        "muted",
        0,
        400,
        250,
        250,
        18.0,
        CrossfadeCurve::Linear,
    ))?;
    spec.add_region(CompRegion::new(
        "r2",
        "missing",
        400,
        550,
        0,
        0,
        f64::NAN,
        CrossfadeCurve::Linear,
    ))?;
    let report = spec.validate();
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::MutedLaneReferenced)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::RegionExceedsLaneLength)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::InvalidFadeLength)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::UnknownLane)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::RegionOutOfTimelineBounds)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == CompViolationKind::InvalidGainDb)
    );
    Ok(())
}
