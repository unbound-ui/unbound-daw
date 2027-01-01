use super::{
    CubicBezierParams, GlideCurveShape, GlideDirection, GlideSegmentSpec, LoopBoundaryMode,
    RetriggerMode, SequencerLaneConfig, SequencerStep, StepGlideCurveError, StepSequencerGlideSpec,
    SwingFeel, SwingGrid, SwingSpec, evaluate_cubic_bezier, evaluate_curve_progress,
    interpolate_step_pair,
};

#[test]
fn enum_labels_and_errors_are_simplified_chinese() {
    let shapes = [
        GlideCurveShape::Hold,
        GlideCurveShape::Linear,
        GlideCurveShape::Exponential,
        GlideCurveShape::Logarithmic,
        GlideCurveShape::SCurve,
        GlideCurveShape::SineEase,
        GlideCurveShape::QuadraticIn,
        GlideCurveShape::QuadraticOut,
        GlideCurveShape::CubicBezier,
    ];
    for shape in shapes {
        assert!(!shape.label_zh().is_empty());
        assert_eq!(shape.to_string(), shape.label_zh());
    }
    let grids = [
        SwingGrid::Eighth,
        SwingGrid::Sixteenth,
        SwingGrid::ThirtySecond,
    ];
    for grid in grids {
        assert!(!grid.label_zh().is_empty());
        assert_eq!(grid.to_string(), grid.label_zh());
    }
    let feels = [
        SwingFeel::Straight,
        SwingFeel::Light,
        SwingFeel::Medium,
        SwingFeel::Heavy,
        SwingFeel::Triplet,
        SwingFeel::Custom,
    ];
    for feel in feels {
        assert!(!feel.label_zh().is_empty());
        assert_eq!(feel.to_string(), feel.label_zh());
    }
    let directions = [
        GlideDirection::Bidirectional,
        GlideDirection::RisingOnly,
        GlideDirection::FallingOnly,
    ];
    for dir in directions {
        assert!(!dir.label_zh().is_empty());
        assert_eq!(dir.to_string(), dir.label_zh());
    }
    let boundaries = [
        LoopBoundaryMode::WrapAround,
        LoopBoundaryMode::ClampHold,
        LoopBoundaryMode::JumpReset,
    ];
    for mode in boundaries {
        assert!(!mode.label_zh().is_empty());
        assert_eq!(mode.to_string(), mode.label_zh());
    }
    let retriggers = [
        RetriggerMode::AlwaysReset,
        RetriggerMode::LegatoTie,
        RetriggerMode::ContinuousPhase,
    ];
    for mode in retriggers {
        assert!(!mode.label_zh().is_empty());
        assert_eq!(mode.to_string(), mode.label_zh());
    }
    let err = StepGlideCurveError::InvalidStepCount { count: 0 };
    assert!(err.message_zh().contains("步数"));
    assert_eq!(err.to_string(), err.message_zh());
    let err_empty = StepGlideCurveError::EmptyLaneName;
    assert!(err_empty.message_zh().contains("不能为空"));
    let err_empty_tbl = StepGlideCurveError::EmptyTimingTable;
    assert!(err_empty_tbl.message_zh().contains("为空"));
}

#[test]
fn cubic_bezier_and_curves_evaluate_deterministically() -> Result<(), StepGlideCurveError> {
    let bezier = CubicBezierParams::default();
    assert_eq!(evaluate_cubic_bezier(bezier, 0.0)?, 0.0);
    assert_eq!(evaluate_cubic_bezier(bezier, 1.0)?, 1.0);
    let mid = evaluate_cubic_bezier(bezier, 0.5)?;
    assert!((mid - 0.5).abs() < 1.0e-4);

    let all_shapes = [
        GlideCurveShape::Linear,
        GlideCurveShape::Exponential,
        GlideCurveShape::Logarithmic,
        GlideCurveShape::SCurve,
        GlideCurveShape::SineEase,
        GlideCurveShape::QuadraticIn,
        GlideCurveShape::QuadraticOut,
        GlideCurveShape::CubicBezier,
    ];
    for shape in all_shapes {
        assert_eq!(evaluate_curve_progress(shape, 0.0, 0.25, bezier)?, 0.0);
        assert_eq!(evaluate_curve_progress(shape, 1.0, 0.25, bezier)?, 1.0);
        let q1 = evaluate_curve_progress(shape, 0.25, 0.25, bezier)?;
        let q2 = evaluate_curve_progress(shape, 0.5, 0.25, bezier)?;
        let q3 = evaluate_curve_progress(shape, 0.75, 0.25, bezier)?;
        assert!(q1 <= q2 && q2 <= q3);
    }
    assert_eq!(
        evaluate_curve_progress(GlideCurveShape::Hold, 0.75, 0.0, bezier)?,
        0.0
    );
    let neg_exp = evaluate_curve_progress(GlideCurveShape::Exponential, 0.5, -0.5, bezier)?;
    assert!(neg_exp > 0.5);
    let neg_scurve = evaluate_curve_progress(GlideCurveShape::SCurve, 0.25, -0.5, bezier)?;
    assert!((0.0..=1.0).contains(&neg_scurve));
    Ok(())
}

#[test]
fn glide_direction_and_fraction_behave_accurately() -> Result<(), StepGlideCurveError> {
    let rising = GlideSegmentSpec {
        shape: GlideCurveShape::Linear,
        tension: 0.0,
        glide_fraction: 0.5,
        direction: GlideDirection::RisingOnly,
        bezier: CubicBezierParams::default(),
    };
    let (c_up, v_up, active_up) = interpolate_step_pair(0.2, 0.8, 0.25, rising)?;
    assert!(active_up);
    assert!((c_up - 0.5).abs() < 1.0e-9);
    assert!((v_up - 0.5).abs() < 1.0e-9);

    let (_, v_up_after, _) = interpolate_step_pair(0.2, 0.8, 0.8, rising)?;
    assert!((v_up_after - 0.8).abs() < 1.0e-9);

    let (_, v_down_blocked, active_down) = interpolate_step_pair(0.8, 0.2, 0.5, rising)?;
    assert!(!active_down);
    assert!((v_down_blocked - 0.8).abs() < 1.0e-9);

    let falling = GlideSegmentSpec {
        direction: GlideDirection::FallingOnly,
        glide_fraction: 1.0,
        ..rising
    };
    let (_, v_fall, active_fall) = interpolate_step_pair(0.8, 0.2, 0.5, falling)?;
    assert!(active_fall);
    assert!((v_fall - 0.5).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn swing_timing_resolution_and_micro_offset() -> Result<(), StepGlideCurveError> {
    let config = SequencerLaneConfig {
        total_steps: 4,
        ppq: 480,
        bpm: 120.0,
        swing: SwingSpec {
            grid: SwingGrid::Sixteenth,
            feel: SwingFeel::Triplet,
            ratio: 0.5,
            groove_depth: 1.0,
            offset_ticks: 0,
        },
        ..SequencerLaneConfig::default()
    };
    let mut spec = StepSequencerGlideSpec::new(config)?;
    let mut offset_step = SequencerStep::new(2, 0.75);
    offset_step.micro_offset_ratio = 0.1;
    spec.set_step(offset_step)?;

    let timings = spec.resolve_step_timings()?;
    assert_eq!(timings.len(), 4);
    assert_eq!(timings[0].start_tick, 0);
    assert!(!timings[0].is_swung_offbeat);
    assert!(timings[1].is_swung_offbeat);
    assert!(timings[0].duration_ticks > timings[1].duration_ticks);
    assert_eq!(timings[3].end_tick, 480);

    let sec = spec.tick_to_seconds(480)?;
    assert!((sec - 0.5).abs() < 1.0e-9);
    assert_eq!(spec.seconds_to_tick(0.5)?, 480);
    assert_eq!(spec.loop_duration_ticks()?, 480);
    Ok(())
}

#[test]
fn sampling_boundaries_ties_and_telemetry_digest() -> Result<(), StepGlideCurveError> {
    let config = SequencerLaneConfig {
        lane_id: 42,
        name: String::from("包络调制轨"),
        total_steps: 4,
        ppq: 480,
        bpm: 120.0,
        loop_mode: LoopBoundaryMode::WrapAround,
        retrigger_mode: RetriggerMode::LegatoTie,
        min_output: 20.0,
        max_output: 2000.0,
        ..SequencerLaneConfig::default()
    };
    let mut spec = StepSequencerGlideSpec::new(config)?;
    assert_eq!(spec.config().lane_id, 42);
    assert_eq!(spec.steps().len(), 4);
    spec.set_step(SequencerStep::new(0, 0.0))?;
    let mut step1 = SequencerStep::new(1, 1.0);
    step1.tie_next = true;
    spec.set_step(step1)?;
    let mut step2 = SequencerStep::new(2, 0.5);
    step2.glide_override = Some(GlideSegmentSpec {
        shape: GlideCurveShape::QuadraticOut,
        ..GlideSegmentSpec::default()
    });
    spec.set_step(step2)?;
    let mut step3 = SequencerStep::new(3, 0.25);
    step3.enabled = false;
    spec.set_step(step3)?;

    let s_mid = spec.sample_at_tick(60)?;
    assert_eq!(s_mid.step_index, 0);
    assert_eq!(s_mid.next_step_index, 1);
    assert!(s_mid.glide_active);
    assert!((s_mid.normalized_value - 0.5).abs() < 1.0e-9);
    assert!((s_mid.scaled_value - 1010.0).abs() < 1.0e-6);

    let s_tie = spec.sample_at_tick(180)?;
    assert!(!s_tie.glide_active);
    assert!((s_tie.normalized_value - 1.0).abs() < 1.0e-9);

    let s_disabled = spec.sample_at_tick(400)?;
    assert!(!s_disabled.glide_active);
    assert_eq!(s_disabled.normalized_value, 0.0);

    let s_wrap = spec.sample_at_tick(480 + 60)?;
    assert_eq!(s_wrap.step_index, 0);
    assert!((s_wrap.normalized_value - s_mid.normalized_value).abs() < 1.0e-9);

    let block = spec.sample_uniform_block(0, 60, 4)?;
    assert_eq!(block.len(), 4);

    let t1 = spec.compute_telemetry()?;
    let t2 = spec.compute_telemetry()?;
    assert_eq!(t1, t2);
    assert_eq!(t1.enabled_steps, 3);
    assert_eq!(t1.tied_steps, 1);
    assert_eq!(t1.override_steps, 1);

    let mut clamp_cfg = spec.config().clone();
    clamp_cfg.loop_mode = LoopBoundaryMode::ClampHold;
    let clamp_spec = StepSequencerGlideSpec::new(clamp_cfg)?;
    let clamped = clamp_spec.sample_at_tick(999)?;
    assert_eq!(clamped.step_index, 3);

    let mut jump_cfg = spec.config().clone();
    jump_cfg.loop_mode = LoopBoundaryMode::JumpReset;
    let jump_spec = StepSequencerGlideSpec::new(jump_cfg)?;
    let jumped = jump_spec.sample_at_tick(999)?;
    assert_eq!(jumped.normalized_value, 0.0);
    assert_eq!(jumped.scaled_value, 20.0);
    Ok(())
}

#[test]
fn validation_rejects_out_of_range_inputs() {
    let mut cfg = SequencerLaneConfig::default();
    cfg.name = String::from("   ");
    assert_eq!(
        StepSequencerGlideSpec::new(cfg.clone()),
        Err(StepGlideCurveError::EmptyLaneName)
    );
    cfg.name = String::from("有效通道");
    cfg.total_steps = 0;
    assert!(matches!(
        StepSequencerGlideSpec::new(cfg.clone()),
        Err(StepGlideCurveError::InvalidStepCount { count: 0 })
    ));
    cfg.total_steps = 16;
    cfg.ppq = 12;
    assert!(matches!(
        StepSequencerGlideSpec::new(cfg.clone()),
        Err(StepGlideCurveError::InvalidPpq { ppq: 12 })
    ));
    cfg.ppq = 480;
    cfg.bpm = 500.0;
    assert!(matches!(
        StepSequencerGlideSpec::new(cfg.clone()),
        Err(StepGlideCurveError::InvalidBpm { .. })
    ));
    cfg.bpm = 120.0;
    cfg.min_output = 2.0;
    cfg.max_output = 1.0;
    assert_eq!(
        StepSequencerGlideSpec::new(cfg),
        Err(StepGlideCurveError::InvalidOutputRange)
    );

    let bad_bezier = CubicBezierParams {
        x1: 1.5,
        y1: 0.0,
        x2: 0.5,
        y2: 1.0,
    };
    assert_eq!(
        evaluate_cubic_bezier(bad_bezier, 0.5),
        Err(StepGlideCurveError::InvalidBezierPoint)
    );

    let valid = SequencerLaneConfig::default();
    let spec_res = StepSequencerGlideSpec::new(valid);
    assert!(spec_res.is_ok());
    if let Ok(mut spec) = spec_res {
        assert!(matches!(
            spec.sample_uniform_block(0, 10, 0),
            Err(StepGlideCurveError::InvalidBlockCount { count: 0 })
        ));
        assert!(matches!(
            spec.sample_uniform_block(0, 0, 4),
            Err(StepGlideCurveError::InvalidTickStep { tick_step: 0 })
        ));
        assert_eq!(
            spec.seconds_to_tick(-1.0),
            Err(StepGlideCurveError::NegativeTimeSeconds)
        );
        let mut bad_step = SequencerStep::new(0, 1.2);
        assert!(matches!(
            spec.set_step(bad_step.clone()),
            Err(StepGlideCurveError::InvalidStepValue { .. })
        ));
        bad_step.value = 0.5;
        bad_step.gate_fraction = 0.0;
        assert!(matches!(
            spec.set_step(bad_step.clone()),
            Err(StepGlideCurveError::InvalidGateFraction { .. })
        ));
        bad_step.gate_fraction = 1.0;
        bad_step.probability = 1.5;
        assert!(matches!(
            spec.set_step(bad_step.clone()),
            Err(StepGlideCurveError::InvalidProbability { .. })
        ));
        bad_step.probability = 1.0;
        bad_step.micro_offset_ratio = 0.9;
        assert!(matches!(
            spec.set_step(bad_step),
            Err(StepGlideCurveError::InvalidMicroOffset { .. })
        ));
    }
}
