use super::{
    AutomationCopyPasteError, AutomationLane, AutomationPoint, CrossTrackPolicy, CurveShape,
    GridSnapMode, OffsetAlignMode, ParameterDomain, ParameterScaling, ParameterUnit,
    PasteConflictPolicy, PasteOptions, RangeRemapMode, compute_lane_checksum, copy_lane_selection,
    paste_clipboard_to_lane, paste_clipboard_to_lanes, remap_clipboard_value,
    resolve_destination_tick, snap_tick_to_grid,
};

fn db_domain() -> ParameterDomain {
    ParameterDomain {
        min_value: -60.0,
        max_value: 6.0,
        unit: ParameterUnit::Decibel,
        scaling: ParameterScaling::DecibelFloor { floor_db: -60.0 },
    }
}

fn hz_log_domain() -> ParameterDomain {
    ParameterDomain {
        min_value: 20.0,
        max_value: 20_000.0,
        unit: ParameterUnit::Hertz,
        scaling: ParameterScaling::Logarithmic,
    }
}

fn pct_linear_domain() -> ParameterDomain {
    ParameterDomain {
        min_value: 0.0,
        max_value: 100.0,
        unit: ParameterUnit::Percent,
        scaling: ParameterScaling::Linear,
    }
}

fn sample_source_lane() -> AutomationLane {
    AutomationLane {
        lane_id: "track-1-vol".to_string(),
        track_id: 1,
        parameter_id: "volume".to_string(),
        domain: db_domain(),
        points: vec![
            AutomationPoint {
                point_id: 1,
                tick: 0,
                value: -60.0,
                shape: CurveShape::Linear,
                tension: 0.0,
            },
            AutomationPoint {
                point_id: 2,
                tick: 960,
                value: -27.0,
                shape: CurveShape::Bezier,
                tension: 0.25,
            },
            AutomationPoint {
                point_id: 3,
                tick: 1920,
                value: 6.0,
                shape: CurveShape::StepHold,
                tension: 0.0,
            },
            AutomationPoint {
                point_id: 4,
                tick: 3840,
                value: -12.0,
                shape: CurveShape::Linear,
                tension: 0.0,
            },
        ],
    }
}

fn default_options(target_tick: u64) -> PasteOptions {
    PasteOptions {
        target_tick,
        align_mode: OffsetAlignMode::AbsoluteRelativeToSelectionStart,
        conflict_policy: PasteConflictPolicy::MergeKeepSource,
        cross_track_policy: CrossTrackPolicy::AllowAnyTrack,
        remap_mode: RangeRemapMode::PreserveNormalized,
        time_scale: 1.0,
        include_boundary_hold_points: false,
        max_points: 1024,
    }
}

#[test]
fn copy_selection_normalizes_and_preserves_order() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 0, 1920, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(clip.items.len(), 3);
    assert_eq!(clip.items[0].relative_tick, 0);
    assert!((clip.items[0].normalized_value - 0.0).abs() < 1e-9);
    assert_eq!(clip.items[1].relative_tick, 960);
    assert!((clip.items[1].normalized_value - 0.5).abs() < 1e-9);
    assert_eq!(clip.items[2].relative_tick, 1920);
    assert!((clip.items[2].normalized_value - 1.0).abs() < 1e-9);
}

#[test]
fn copy_selection_synthesizes_boundary_hold_points() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 480, 1440, true) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(clip.items.len(), 3);
    assert_eq!(clip.items[0].relative_tick, 0);
    assert!((clip.items[0].raw_value - (-43.5)).abs() < 1e-6);
    assert_eq!(clip.items[1].relative_tick, 480);
    assert_eq!(clip.items[2].relative_tick, 960);
    assert!((clip.items[2].raw_value - (-10.5)).abs() < 1e-6);
}

#[test]
fn copy_rejects_invalid_range_and_empty_selection() {
    let lane = sample_source_lane();
    assert!(matches!(
        copy_lane_selection(&lane, 2000, 1000, false),
        Err(AutomationCopyPasteError::InvalidSourceRange { .. })
    ));
    assert!(matches!(
        copy_lane_selection(&lane, 2000, 2500, false),
        Err(AutomationCopyPasteError::EmptySelection)
    ));
}

#[test]
fn logarithmic_and_exponential_round_trip() {
    let hz = hz_log_domain();
    let norm = match hz.to_normalized(200.0) {
        Ok(n) => n,
        Err(err) => return assert!(false, "{err}"),
    };
    let back = match hz.from_normalized(norm) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((back - 200.0).abs() < 1e-6);

    let exp_domain = ParameterDomain {
        min_value: 0.0,
        max_value: 10.0,
        unit: ParameterUnit::Custom("ratio".to_string()),
        scaling: ParameterScaling::Exponential { exponent: 2.0 },
    };
    let exp_norm = match exp_domain.to_normalized(2.5) {
        Ok(n) => n,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((exp_norm - 0.5).abs() < 1e-9);
    let exp_back = match exp_domain.from_normalized(exp_norm) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((exp_back - 2.5).abs() < 1e-9);
}

#[test]
fn remap_db_to_percent_and_invert() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 0, 1920, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    let target = AutomationLane {
        lane_id: "track-2-mix".to_string(),
        track_id: 2,
        parameter_id: "wet_mix".to_string(),
        domain: pct_linear_domain(),
        points: Vec::new(),
    };
    let mut opts = default_options(480);
    opts.remap_mode = RangeRemapMode::PreserveNormalized;
    let report = match paste_clipboard_to_lane(&clip, &target, &opts, 100) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(report.inserted_count, 3);
    assert!((report.resulting_points[0].value - 0.0).abs() < 1e-9);
    assert!((report.resulting_points[1].value - 50.0).abs() < 1e-9);
    assert!((report.resulting_points[2].value - 100.0).abs() < 1e-9);

    let (inv_val, inv_clamped) = match remap_clipboard_value(
        &clip.items[0],
        &target.domain,
        RangeRemapMode::PreserveNormalizedInverted,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(!inv_clamped);
    assert!((inv_val - 100.0).abs() < 1e-9);
}

#[test]
fn remap_raw_clamped_and_scale_bias_reports_clamp() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 0, 1920, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    let pct = pct_linear_domain();
    let (raw_low, clamped_low) =
        match remap_clipboard_value(&clip.items[0], &pct, RangeRemapMode::PreserveRawClamped) {
            Ok(v) => v,
            Err(err) => return assert!(false, "{err}"),
        };
    assert!((raw_low - 0.0).abs() < 1e-9);
    assert!(clamped_low);

    let (scaled_val, clamped_high) = match remap_clipboard_value(
        &clip.items[2],
        &pct,
        RangeRemapMode::ScaleAndBias {
            scale: 1.5,
            bias: 0.2,
        },
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((scaled_val - 100.0).abs() < 1e-9);
    assert!(clamped_high);
}

#[test]
fn grid_snap_and_offset_modes_work_deterministically() {
    assert_eq!(snap_tick_to_grid(250, 240, GridSnapMode::Floor), Ok(240));
    assert_eq!(snap_tick_to_grid(250, 240, GridSnapMode::Ceil), Ok(480));
    assert_eq!(snap_tick_to_grid(370, 240, GridSnapMode::Nearest), Ok(480));
    assert!(matches!(
        snap_tick_to_grid(100, 0, GridSnapMode::Nearest),
        Err(AutomationCopyPasteError::InvalidGridDivision { grid_ticks: 0 })
    ));

    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 960, 1920, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    let mut opts = default_options(2000);
    opts.align_mode = OffsetAlignMode::FixedSignedOffset { offset_ticks: -960 };
    assert_eq!(
        resolve_destination_tick(&clip, &clip.items[0], &opts),
        Ok(0)
    );
    opts.align_mode = OffsetAlignMode::FixedSignedOffset {
        offset_ticks: -2000,
    };
    assert!(matches!(
        resolve_destination_tick(&clip, &clip.items[0], &opts),
        Err(AutomationCopyPasteError::NegativeOffsetUnderflow { .. })
    ));
}

#[test]
fn conflict_policies_behave_as_specified() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 0, 960, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    let target = AutomationLane {
        lane_id: "track-1-vol".to_string(),
        track_id: 1,
        parameter_id: "volume".to_string(),
        domain: db_domain(),
        points: vec![
            AutomationPoint {
                point_id: 10,
                tick: 0,
                value: -10.0,
                shape: CurveShape::Linear,
                tension: 0.0,
            },
            AutomationPoint {
                point_id: 11,
                tick: 480,
                value: -20.0,
                shape: CurveShape::Linear,
                tension: 0.0,
            },
        ],
    };

    let mut reject_opts = default_options(0);
    reject_opts.conflict_policy = PasteConflictPolicy::RejectOnConflict;
    assert!(matches!(
        paste_clipboard_to_lane(&clip, &target, &reject_opts, 50),
        Err(AutomationCopyPasteError::DuplicatePointConflict { tick: 0 })
    ));

    let mut keep_target_opts = default_options(0);
    keep_target_opts.conflict_policy = PasteConflictPolicy::MergeKeepTarget;
    let keep_report = match paste_clipboard_to_lane(&clip, &target, &keep_target_opts, 50) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(keep_report.skipped_count, 1);
    assert_eq!(keep_report.inserted_count, 1);
    assert!((keep_report.resulting_points[0].value - (-10.0)).abs() < 1e-9);

    let mut overwrite_opts = default_options(0);
    overwrite_opts.conflict_policy = PasteConflictPolicy::OverwriteRange;
    let ow_report = match paste_clipboard_to_lane(&clip, &target, &overwrite_opts, 50) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(ow_report.resulting_points.len(), 2);
    assert_eq!(ow_report.replaced_count, 2);
}

#[test]
fn cross_track_policy_and_batch_paste_checksum_deterministic() {
    let lane = sample_source_lane();
    let clip = match copy_lane_selection(&lane, 0, 1920, false) {
        Ok(c) => c,
        Err(err) => return assert!(false, "{err}"),
    };
    let other_param = AutomationLane {
        lane_id: "track-2-pan".to_string(),
        track_id: 2,
        parameter_id: "pan".to_string(),
        domain: pct_linear_domain(),
        points: Vec::new(),
    };
    let mut strict_opts = default_options(240);
    strict_opts.cross_track_policy = CrossTrackPolicy::RequireSameParameter;
    assert!(matches!(
        paste_clipboard_to_lane(&clip, &other_param, &strict_opts, 1),
        Err(AutomationCopyPasteError::TargetParameterMismatch { .. })
    ));

    let same_param_target = AutomationLane {
        lane_id: "track-3-vol".to_string(),
        track_id: 3,
        parameter_id: "volume".to_string(),
        domain: db_domain(),
        points: Vec::new(),
    };
    let reports_a =
        match paste_clipboard_to_lanes(&clip, &[same_param_target.clone()], &strict_opts, 10) {
            Ok(r) => r,
            Err(err) => return assert!(false, "{err}"),
        };
    let reports_b = match paste_clipboard_to_lanes(&clip, &[same_param_target], &strict_opts, 10) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    let h_a = compute_lane_checksum(&reports_a["track-3-vol"].resulting_points);
    let h_b = compute_lane_checksum(&reports_b["track-3-vol"].resulting_points);
    assert_eq!(h_a, h_b);
}
