#[path = "mod.rs"]
mod subject;

use subject::{
    AutomationBlockEvent, EventMergePolicy, ParameterZipperPlanner, RampCurveKind,
    SmoothingProfile, ZipperSmoothingError, audit_samples_for_zipper, build_block_split_plan,
    evaluate_ramp_curve,
};

#[test]
fn validates_profile_and_emits_chinese_errors() {
    let mut bad_sr = SmoothingProfile::default();
    bad_sr.sample_rate_hz = 0.0;
    let err = bad_sr.validate().err();
    assert!(matches!(
        err,
        Some(ZipperSmoothingError::InvalidSampleRate { .. })
    ));
    let msg = err.map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("采样率"));

    let mut bad_bounds = SmoothingProfile::default();
    bad_bounds.min_sub_block_frames = 64;
    bad_bounds.max_sub_block_frames = 32;
    assert!(matches!(
        bad_bounds.validate(),
        Err(ZipperSmoothingError::InvalidSubBlockBounds { .. })
    ));

    let mut bad_range = SmoothingProfile::default();
    bad_range.min_value = 1.0;
    bad_range.max_value = 0.0;
    assert!(matches!(
        bad_range.validate(),
        Err(ZipperSmoothingError::InvalidValueRange { .. })
    ));
}

#[test]
fn splits_block_with_sample_accurate_linear_ramp_and_no_zipper_risk() {
    let profile = SmoothingProfile {
        sample_rate_hz: 48_000.0,
        default_ramp_ms: 2.0,
        min_sub_block_frames: 1,
        max_sub_block_frames: 128,
        max_allowed_step_delta: 0.02,
        settle_tolerance: 1.0e-6,
        min_value: 0.0,
        max_value: 1.0,
        curve_kind: RampCurveKind::Linear,
    };
    let events = vec![AutomationBlockEvent {
        frame_offset: 64,
        target_value: 1.0,
        ramp_frames: Some(96),
        curve_override: None,
    }];
    let plan = match build_block_split_plan(
        &profile,
        256,
        0.0,
        &events,
        EventMergePolicy::OverwriteLatest,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan.block_frames, 256);
    assert_eq!(plan.split_offsets, vec![64, 160]);
    assert!((plan.final_value - 1.0).abs() < 1.0e-9);
    assert_eq!(plan.dropped_events, 0);

    let mut buf = vec![0.0_f64; 256];
    let report = match plan.render_into(&mut buf) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.sample_count, 256);
    assert!(!report.has_zipper_risk);
    assert!((buf[0] - 0.0).abs() < 1.0e-9);
    assert!((buf[63] - 0.0).abs() < 1.0e-9);
    assert!(buf[64] > 0.0 && buf[64] < 0.02);
    assert!((buf[159] - 1.0).abs() < 1.0e-9);
    assert!((buf[255] - 1.0).abs() < 1.0e-9);
}

#[test]
fn detects_step_zipper_artifact_and_handles_merge_policies() {
    let profile = SmoothingProfile {
        max_allowed_step_delta: 0.05,
        curve_kind: RampCurveKind::Step,
        ..SmoothingProfile::default()
    };
    let events = vec![
        AutomationBlockEvent {
            frame_offset: 32,
            target_value: 0.4,
            ramp_frames: None,
            curve_override: None,
        },
        AutomationBlockEvent {
            frame_offset: 32,
            target_value: 0.9,
            ramp_frames: None,
            curve_override: None,
        },
    ];

    assert!(matches!(
        build_block_split_plan(
            &profile,
            64,
            0.0,
            &events,
            EventMergePolicy::RejectDuplicateFrame
        ),
        Err(ZipperSmoothingError::DuplicateEventOffset { offset: 32 })
    ));

    let keep_plan =
        match build_block_split_plan(&profile, 64, 0.0, &events, EventMergePolicy::KeepEarliest) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    assert_eq!(keep_plan.dropped_events, 1);
    assert!((keep_plan.final_value - 0.4).abs() < 1.0e-9);

    let overwrite_plan = match build_block_split_plan(
        &profile,
        64,
        0.0,
        &events,
        EventMergePolicy::OverwriteLatest,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(overwrite_plan.dropped_events, 1);
    assert!((overwrite_plan.final_value - 0.9).abs() < 1.0e-9);

    let mut out = vec![0.0_f64; 64];
    let audit = match overwrite_plan.render_into(&mut out) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(audit.has_zipper_risk);
    assert_eq!(audit.max_delta_frame, Some(32));
    assert!((audit.max_sample_delta - 0.9).abs() < 1.0e-9);
}

#[test]
fn truncates_ramp_at_next_event_boundary_deterministically() {
    let profile = SmoothingProfile {
        max_sub_block_frames: 64,
        curve_kind: RampCurveKind::Linear,
        ..SmoothingProfile::default()
    };
    let events = vec![
        AutomationBlockEvent {
            frame_offset: 10,
            target_value: 1.0,
            ramp_frames: Some(100),
            curve_override: None,
        },
        AutomationBlockEvent {
            frame_offset: 60,
            target_value: 0.0,
            ramp_frames: Some(40),
            curve_override: Some(RampCurveKind::SCurveCosine),
        },
    ];
    let plan_a = match build_block_split_plan(
        &profile,
        128,
        0.0,
        &events,
        EventMergePolicy::OverwriteLatest,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let plan_b = match build_block_split_plan(
        &profile,
        128,
        0.0,
        &events,
        EventMergePolicy::OverwriteLatest,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan_a.digest_fnv1a64(), plan_b.digest_fnv1a64());

    let mut out = vec![0.0_f64; 128];
    let report = match plan_a.render_into(&mut out) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((out[59] - 0.5).abs() < 1.0e-9);
    assert!((out[99] - 0.0).abs() < 1.0e-9);
    assert!((out[127] - 0.0).abs() < 1.0e-9);
    assert_eq!(report.sample_count, 128);
}

#[test]
fn evaluates_all_ramp_curves_and_handles_invalid_inputs() {
    let curves = [
        RampCurveKind::Step,
        RampCurveKind::Linear,
        RampCurveKind::Exponential,
        RampCurveKind::SCurveCosine,
        RampCurveKind::LogarithmicGain,
    ];
    for kind in curves {
        assert!(!kind.label_zh().is_empty());
        let start = evaluate_ramp_curve(kind, 0.1, 0.9, 0.0);
        let mid = evaluate_ramp_curve(kind, 0.1, 0.9, 0.5);
        let end = evaluate_ramp_curve(kind, 0.1, 0.9, 1.0);
        assert!(matches!(start, Ok(v) if (v - 0.1).abs() < 1.0e-9));
        assert!(matches!(end, Ok(v) if (v - 0.9).abs() < 1.0e-9));
        assert!(matches!(mid, Ok(v) if v >= 0.1 && v <= 0.9));
    }

    assert!(matches!(
        evaluate_ramp_curve(RampCurveKind::Linear, 0.0, 1.0, 1.5),
        Err(ZipperSmoothingError::InvalidNormalizedProgress { .. })
    ));
    assert!(matches!(
        evaluate_ramp_curve(RampCurveKind::Linear, f64::NAN, 1.0, 0.5),
        Err(ZipperSmoothingError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        audit_samples_for_zipper(&[0.0, f64::INFINITY], 0.0, 0.1, 1),
        Err(ZipperSmoothingError::NonFiniteValue { .. })
    ));
}

#[test]
fn planner_tracks_multiple_parameters_and_commits_state() {
    let mut planner = ParameterZipperPlanner::new();
    assert!(planner.is_empty());
    assert!(
        planner
            .register_parameter("master_gain", SmoothingProfile::default(), 0.25)
            .is_ok()
    );
    assert!(
        planner
            .register_parameter("filter_cutoff", SmoothingProfile::default(), 0.5)
            .is_ok()
    );
    assert_eq!(planner.parameter_count(), 2);
    assert!(matches!(
        planner.register_parameter("   ", SmoothingProfile::default(), 0.0),
        Err(ZipperSmoothingError::EmptyParameterId)
    ));
    assert!(matches!(
        planner.register_parameter("master_gain", SmoothingProfile::default(), 0.0),
        Err(ZipperSmoothingError::DuplicateParameterId { .. })
    ));
    assert!(matches!(
        planner.plan_block("missing", 64, &[], EventMergePolicy::OverwriteLatest),
        Err(ZipperSmoothingError::UnknownParameterId { .. })
    ));

    let digest_before = planner.snapshot_digest();
    let events = vec![AutomationBlockEvent {
        frame_offset: 0,
        target_value: 0.75,
        ramp_frames: Some(32),
        curve_override: None,
    }];
    let plan = match planner.plan_block(
        "master_gain",
        64,
        &events,
        EventMergePolicy::OverwriteLatest,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        planner
            .commit_block_final_value("master_gain", &plan)
            .is_ok()
    );
    let current = planner.current_value("master_gain");
    assert!(matches!(current, Ok(v) if (v - 0.75).abs() < 1.0e-9));
    assert_ne!(digest_before, planner.snapshot_digest());
}
