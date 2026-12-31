use super::{
    CompSelection, CompingConfig, CompingError, CompingProjectSpec, CrossfadeCurve, GapFillPolicy,
    SeamAlignment, TakeLaneSpec, TakeMediaSpan, TimeRange,
};

fn build_take(
    take_id: u32,
    label: &str,
    rating: u8,
    muted: bool,
    start: u64,
    end: u64,
    source_offset: u64,
    source_total_frames: u64,
) -> Result<TakeLaneSpec, CompingError> {
    Ok(TakeLaneSpec {
        take_id,
        label: String::from(label),
        rating,
        muted,
        locked: false,
        color_index: (take_id % 8) as u8,
        spans: vec![TakeMediaSpan {
            timeline_range: TimeRange::new(start, end)?,
            source_offset,
            source_total_frames,
            gain_db: 0.0,
        }],
    })
}

fn setup_default_project() -> Result<CompingProjectSpec, CompingError> {
    let mut project = CompingProjectSpec::new(CompingConfig::default_48k())?;
    project.add_take_lane(build_take(
        1,
        "主唱 Take 1",
        3,
        false,
        0,
        100_000,
        1_000,
        110_000,
    )?)?;
    project.add_take_lane(build_take(
        2,
        "主唱 Take 2",
        5,
        false,
        0,
        100_000,
        2_000,
        110_000,
    )?)?;
    project.add_take_lane(build_take(
        3,
        "主唱 Take 3",
        4,
        false,
        0,
        100_000,
        500,
        110_000,
    )?)?;
    Ok(project)
}

#[test]
fn time_range_overlap_and_subtraction_work() -> Result<(), CompingError> {
    let full = TimeRange::new(100, 500)?;
    let mid = TimeRange::new(200, 350)?;
    assert!(full.overlaps(mid));
    assert!(full.covers(mid));
    assert_eq!(full.intersection(mid), Some(mid));

    let parts = full.subtract(mid);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], TimeRange::new(100, 200)?);
    assert_eq!(parts[1], TimeRange::new(350, 500)?);

    let edge = TimeRange::new(500, 700)?;
    assert!(!full.overlaps(edge));
    assert!(full.touches_or_overlaps(edge));
    assert_eq!(full.subtract(edge), vec![full]);
    Ok(())
}

#[test]
fn crossfade_curves_preserve_expected_properties() {
    let (lin_out, lin_in) = CrossfadeCurve::Linear.gain_pair(0.3);
    assert!((lin_out + lin_in - 1.0).abs() < 1e-9);

    let (ep_out, ep_in) = CrossfadeCurve::EqualPower.gain_pair(0.4);
    assert!((ep_out * ep_out + ep_in * ep_in - 1.0).abs() < 1e-9);

    let (s_out, s_in) = CrossfadeCurve::SCurve.gain_pair(0.5);
    assert!((s_out - 0.5).abs() < 1e-9);
    assert!((s_in - 0.5).abs() < 1e-9);

    let (log_out_0, log_in_0) = CrossfadeCurve::Logarithmic.gain_pair(0.0);
    assert!((log_out_0 - 1.0).abs() < 1e-9);
    assert!(log_in_0.abs() < 1e-9);

    let (log_out_1, log_in_1) = CrossfadeCurve::Logarithmic.gain_pair(1.0);
    assert!(log_out_1.abs() < 1e-9);
    assert!((log_in_1 - 1.0).abs() < 1e-9);
}

#[test]
fn resolve_comp_overrides_by_priority_and_merges_contiguous_same_take() -> Result<(), CompingError>
{
    let project = setup_default_project()?;
    let window = TimeRange::new(0, 60_000)?;
    let selections = vec![
        CompSelection {
            take_id: 1,
            range: TimeRange::new(0, 20_000)?,
            priority: 1,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
        CompSelection {
            take_id: 1,
            range: TimeRange::new(20_000, 40_000)?,
            priority: 2,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
        CompSelection {
            take_id: 2,
            range: TimeRange::new(15_000, 30_000)?,
            priority: 3,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
        CompSelection {
            take_id: 3,
            range: TimeRange::new(40_000, 60_000)?,
            priority: 4,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
    ];

    let plan = project.resolve_comp(window, &selections)?;
    assert!(plan.coverage.is_complete);
    assert_eq!(plan.coverage.covered_samples, 60_000);
    assert_eq!(plan.coverage.uncovered_samples, 0);
    assert_eq!(plan.regions.len(), 4);
    assert_eq!(plan.regions[0].take_id, 1);
    assert_eq!(plan.regions[0].range, TimeRange::new(0, 15_000)?);
    assert_eq!(plan.regions[1].take_id, 2);
    assert_eq!(plan.regions[1].range, TimeRange::new(15_000, 30_000)?);
    assert_eq!(plan.regions[2].take_id, 1);
    assert_eq!(plan.regions[2].range, TimeRange::new(30_000, 40_000)?);
    assert_eq!(plan.regions[3].take_id, 3);
    assert_eq!(plan.regions[3].range, TimeRange::new(40_000, 60_000)?);
    assert_eq!(plan.seams.len(), 3);
    assert_eq!(plan.active_take_ids, vec![1, 2, 3]);
    assert_eq!(plan.seams[0].duration_samples, 240);
    assert_eq!(plan.seams[0].fade_start, 14_880);
    assert_eq!(plan.seams[0].fade_end, 15_120);
    Ok(())
}

#[test]
fn adjacent_same_take_regions_merge_into_single_region() -> Result<(), CompingError> {
    let project = setup_default_project()?;
    let window = TimeRange::new(0, 40_000)?;
    let selections = vec![
        CompSelection {
            take_id: 2,
            range: TimeRange::new(0, 10_000)?,
            priority: 1,
            curve_in: CrossfadeCurve::Linear,
            curve_out: CrossfadeCurve::Linear,
        },
        CompSelection {
            take_id: 2,
            range: TimeRange::new(10_000, 25_000)?,
            priority: 2,
            curve_in: CrossfadeCurve::Linear,
            curve_out: CrossfadeCurve::EqualPower,
        },
        CompSelection {
            take_id: 2,
            range: TimeRange::new(25_000, 40_000)?,
            priority: 3,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::SCurve,
        },
    ];

    let plan = project.resolve_comp(window, &selections)?;
    assert_eq!(plan.regions.len(), 1);
    assert_eq!(plan.regions[0].merged_count, 3);
    assert_eq!(plan.total_merged_selections, 2);
    assert_eq!(plan.seams.len(), 0);
    assert_eq!(plan.regions[0].curve_out, CrossfadeCurve::SCurve);
    Ok(())
}

#[test]
fn seam_alignment_and_handle_clipping_modes_work() -> Result<(), CompingError> {
    let mut cfg = CompingConfig::default_48k();
    cfg.default_crossfade_ms = 10.0;
    cfg.alignment = SeamAlignment::Centered;
    cfg.allow_handle_clipping = false;

    let mut strict_project = CompingProjectSpec::new(cfg)?;
    strict_project.add_take_lane(build_take(1, "轨道一", 4, false, 0, 50_000, 0, 50_000)?)?;
    strict_project.add_take_lane(build_take(2, "轨道二", 5, false, 0, 50_000, 0, 50_000)?)?;

    let window = TimeRange::new(0, 40_000)?;
    let selections = vec![
        CompSelection {
            take_id: 1,
            range: TimeRange::new(0, 20_000)?,
            priority: 1,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
        CompSelection {
            take_id: 2,
            range: TimeRange::new(20_000, 40_000)?,
            priority: 2,
            curve_in: CrossfadeCurve::EqualPower,
            curve_out: CrossfadeCurve::EqualPower,
        },
    ];

    let plan = strict_project.resolve_comp(window, &selections)?;
    assert_eq!(plan.seams.len(), 1);
    assert!(!plan.seams[0].clipped_by_handle);
    assert_eq!(plan.seams[0].duration_samples, 480);

    let mut short_cfg = CompingConfig::default_48k();
    short_cfg.default_crossfade_ms = 10.0;
    short_cfg.alignment = SeamAlignment::Centered;
    short_cfg.allow_handle_clipping = false;
    let mut tight_project = CompingProjectSpec::new(short_cfg)?;
    tight_project.add_take_lane(build_take(1, "短尾轨道", 3, false, 0, 20_000, 0, 20_000)?)?;
    tight_project.add_take_lane(build_take(
        2,
        "短头轨道",
        4,
        false,
        20_000,
        40_000,
        0,
        20_000,
    )?)?;

    let err = tight_project.resolve_comp(window, &selections);
    assert!(matches!(
        err,
        Err(CompingError::InsufficientMediaHandle {
            take_id: 2,
            available_samples: 0,
            ..
        })
    ));

    let mut clip_cfg = CompingConfig::default_48k();
    clip_cfg.default_crossfade_ms = 10.0;
    clip_cfg.alignment = SeamAlignment::PreBoundary;
    clip_cfg.allow_handle_clipping = true;
    let mut clipped_project = CompingProjectSpec::new(clip_cfg)?;
    clipped_project.add_take_lane(build_take(1, "轨道甲", 3, false, 0, 20_000, 0, 20_000)?)?;
    clipped_project.add_take_lane(build_take(
        2,
        "轨道乙",
        4,
        false,
        20_000,
        40_000,
        100,
        20_100,
    )?)?;

    let clipped_plan = clipped_project.resolve_comp(window, &selections)?;
    assert_eq!(clipped_plan.seams.len(), 1);
    assert!(clipped_plan.seams[0].clipped_by_handle);
    assert_eq!(clipped_plan.seams[0].duration_samples, 100);
    assert_eq!(clipped_plan.seams[0].fade_start, 19_900);
    assert_eq!(clipped_plan.seams[0].fade_end, 20_000);
    Ok(())
}

#[test]
fn gap_policy_and_auto_fill_select_highest_rated_unmuted_take() -> Result<(), CompingError> {
    let mut cfg = CompingConfig::default_48k();
    cfg.gap_policy = GapFillPolicy::RejectOnGap;
    let mut project = CompingProjectSpec::new(cfg)?;
    project.add_take_lane(build_take(1, "备选轨", 2, false, 0, 50_000, 0, 50_000)?)?;
    project.add_take_lane(build_take(2, "静音高分轨", 5, true, 0, 50_000, 0, 50_000)?)?;
    project.add_take_lane(build_take(3, "精选轨", 4, false, 0, 50_000, 0, 50_000)?)?;

    let window = TimeRange::new(0, 50_000)?;
    let partial = vec![CompSelection {
        take_id: 1,
        range: TimeRange::new(10_000, 25_000)?,
        priority: 1,
        curve_in: CrossfadeCurve::EqualPower,
        curve_out: CrossfadeCurve::EqualPower,
    }];

    let gap_err = project.resolve_comp(window, &partial);
    assert!(matches!(
        gap_err,
        Err(CompingError::CoverageIncomplete {
            gap_start: 0,
            gap_end: 10_000
        })
    ));

    let filled = project.auto_fill_gaps(window, &partial)?;
    let plan = project.resolve_comp(window, &filled)?;
    assert!(plan.coverage.is_complete);
    assert_eq!(plan.regions.len(), 3);
    assert_eq!(plan.regions[0].take_id, 3);
    assert_eq!(plan.regions[0].range, TimeRange::new(0, 10_000)?);
    assert_eq!(plan.regions[1].take_id, 1);
    assert_eq!(plan.regions[1].range, TimeRange::new(10_000, 25_000)?);
    assert_eq!(plan.regions[2].take_id, 3);
    assert_eq!(plan.regions[2].range, TimeRange::new(25_000, 50_000)?);
    Ok(())
}

#[test]
fn apply_swipe_splits_existing_selections_nondestructively() -> Result<(), CompingError> {
    let project = setup_default_project()?;
    let existing = vec![CompSelection {
        take_id: 1,
        range: TimeRange::new(0, 30_000)?,
        priority: 1,
        curve_in: CrossfadeCurve::EqualPower,
        curve_out: CrossfadeCurve::EqualPower,
    }];
    let swipe = CompSelection {
        take_id: 2,
        range: TimeRange::new(10_000, 20_000)?,
        priority: 2,
        curve_in: CrossfadeCurve::SCurve,
        curve_out: CrossfadeCurve::SCurve,
    };

    let updated = project.apply_swipe(&existing, swipe)?;
    assert_eq!(updated.len(), 3);
    assert_eq!(updated[0].take_id, 1);
    assert_eq!(updated[0].range, TimeRange::new(0, 10_000)?);
    assert_eq!(updated[1].take_id, 2);
    assert_eq!(updated[1].range, TimeRange::new(10_000, 20_000)?);
    assert_eq!(updated[2].take_id, 1);
    assert_eq!(updated[2].range, TimeRange::new(20_000, 30_000)?);
    Ok(())
}

#[test]
fn error_messages_are_localized_in_chinese() {
    let samples = [
        CompingError::InvalidSampleRate { value: 123 },
        CompingError::InvalidCrossfadeDuration { value_ms: -1.0 },
        CompingError::EmptyTakeLabel { take_id: 1 },
        CompingError::DuplicateTakeId { take_id: 2 },
        CompingError::TakeNotFound { take_id: 3 },
        CompingError::MutedTakeSelected { take_id: 4 },
        CompingError::InvalidTimeRange { start: 50, end: 10 },
        CompingError::EmptySelectionPlan,
        CompingError::CoverageIncomplete {
            gap_start: 10,
            gap_end: 20,
        },
        CompingError::TimelineOverflow,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
