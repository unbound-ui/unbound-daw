use super::*;

#[test]
fn config_validates_step_count_bounds() {
    let zero_err = StepEnvelopeConfig::new(0, 1.0, 0.0, 0.0, 0.05, GridDivision::Sixteenth);
    assert!(matches!(
        zero_err,
        Err(StepEnvelopeError::InvalidStepCount(0))
    ));

    let over_err = StepEnvelopeConfig::new(65, 1.0, 0.0, 0.0, 0.05, GridDivision::SixtyFourth);
    assert!(matches!(
        over_err,
        Err(StepEnvelopeError::InvalidStepCount(65))
    ));

    let min_ok = StepEnvelopeConfig::new(1, 1.0, 0.0, 0.0, 0.0, GridDivision::WholeBar);
    assert!(min_ok.is_ok());

    let max_ok = StepEnvelopeConfig::new(64, 4.0, 0.25, 0.0, 0.1, GridDivision::SixtyFourth);
    assert!(max_ok.is_ok());
}

#[test]
fn config_error_messages_are_chinese() {
    let err = StepEnvelopeError::InvalidSwing(0.9).to_string();
    assert!(err.contains("摇摆量"));
    let err = StepEnvelopeError::InvalidTension(f64::NAN).to_string();
    assert!(err.contains("斜率张力"));
    let err = StepEnvelopeError::InvalidSmoothingRatio(0.8).to_string();
    assert!(err.contains("防咔嗒声"));
}

#[test]
fn step_tension_curve_bends_midpoint_as_expected() {
    let linear = StepNode::new(0.0, 1.0, 0.0, StepCurveMode::Tension);
    assert!(linear.is_ok());
    let concave = StepNode::new(0.0, 1.0, 0.8, StepCurveMode::Tension);
    assert!(concave.is_ok());
    let convex = StepNode::new(0.0, 1.0, -0.8, StepCurveMode::Tension);
    assert!(convex.is_ok());

    if let (Ok(l), Ok(pos), Ok(neg)) = (linear, concave, convex) {
        let mid_l = l.eval_at(0.5);
        let mid_pos = pos.eval_at(0.5);
        let mid_neg = neg.eval_at(0.5);
        assert!((mid_l - 0.5).abs() < 1e-9);
        assert!(mid_pos < mid_l);
        assert!(mid_neg > mid_l);
    }
}

#[test]
fn step_smooth_and_hold_modes_behave_properly() {
    if let Ok(hold) = StepNode::new(0.3, 0.9, 0.0, StepCurveMode::Hold) {
        assert!((hold.eval_at(0.0) - 0.3).abs() < 1e-9);
        assert!((hold.eval_at(0.95) - 0.3).abs() < 1e-9);
    }
    if let Ok(smooth) = StepNode::new(0.0, 1.0, 0.0, StepCurveMode::Smooth) {
        assert!(smooth.eval_at(0.0).abs() < 1e-9);
        assert!((smooth.eval_at(0.5) - 0.5).abs() < 1e-9);
        assert!((smooth.eval_at(1.0) - 1.0).abs() < 1e-9);
    }
}

#[test]
fn swing_shifts_odd_boundaries_and_preserves_order() {
    let cfg_res = StepEnvelopeConfig::new(8, 1.0, 0.4, 0.0, 0.05, GridDivision::Eighth);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let spec = StepEnvelopeSpec::new(cfg);
        let bounds = spec.step_boundaries();
        assert_eq!(bounds.len(), 8);
        assert!((bounds[0].0 - 0.0).abs() < 1e-12);
        assert!((bounds[7].1 - 1.0).abs() < 1e-12);
        for (start, end) in &bounds {
            assert!(end > start);
        }
        assert!(bounds[1].0 > 0.125);
        let lines = spec.grid_lines();
        assert!(lines[1].is_swung);
        assert!(!lines[2].is_swung);
    }
}

#[test]
fn phase_offset_wraps_sampling_seamlessly() {
    let cfg = StepEnvelopeConfig::new(4, 1.0, 0.0, 0.25, 0.0, GridDivision::Quarter);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        let spec_res = StepEnvelopeSpec::from_preset(c, PresetTemplate::StairUp);
        assert!(spec_res.is_ok());
        if let Ok(spec) = spec_res {
            let v0 = spec.sample_raw(0.0);
            let v1 = spec.sample_raw(1.0);
            assert!((v0 - v1).abs() < 1e-9);
            assert!((v0 - (1.0 / 3.0)).abs() < 1e-9);
        }
    }
}

#[test]
fn declick_smoothing_reduces_step_boundary_jump() {
    let cfg_raw = StepEnvelopeConfig::new(4, 1.0, 0.0, 0.0, 0.0, GridDivision::Quarter);
    let cfg_smooth = StepEnvelopeConfig::new(4, 1.0, 0.0, 0.0, 0.1, GridDivision::Quarter);
    assert!(cfg_raw.is_ok() && cfg_smooth.is_ok());
    if let (Ok(cr), Ok(cs)) = (cfg_raw, cfg_smooth) {
        let raw_spec = StepEnvelopeSpec::from_preset(cr, PresetTemplate::GateAlternate);
        let smooth_spec = StepEnvelopeSpec::from_preset(cs, PresetTemplate::GateAlternate);
        assert!(raw_spec.is_ok() && smooth_spec.is_ok());
        if let (Ok(rs), Ok(ss)) = (raw_spec, smooth_spec) {
            let left_raw = rs.sample_raw(0.249999);
            let right_raw = rs.sample_raw(0.250001);
            let jump_raw = (right_raw - left_raw).abs();
            let jump_smooth = ss.max_boundary_delta(1e-6);
            assert!(jump_raw > 0.99);
            assert!(jump_smooth < 0.01);
        }
    }
}

#[test]
fn presets_ramp_stair_gate_and_triangle() {
    let cfg = StepEnvelopeConfig::default_sixteen();
    let ramp_up = StepEnvelopeSpec::from_preset(cfg.clone(), PresetTemplate::RampUp);
    assert!(ramp_up.is_ok());
    if let Ok(s) = ramp_up {
        assert!(s.sample_raw(0.05) < s.sample_raw(0.95));
    }

    let ramp_down = StepEnvelopeSpec::from_preset(cfg.clone(), PresetTemplate::RampDown);
    assert!(ramp_down.is_ok());
    if let Ok(s) = ramp_down {
        assert!(s.sample_raw(0.05) > s.sample_raw(0.95));
    }

    let stair_down = StepEnvelopeSpec::from_preset(cfg.clone(), PresetTemplate::StairDown);
    assert!(stair_down.is_ok());
    if let Ok(s) = stair_down {
        assert!((s.steps()[0].value - 1.0).abs() < 1e-9);
        assert!(s.steps()[15].value.abs() < 1e-9);
    }

    let pulse = StepEnvelopeSpec::from_preset(
        cfg.clone(),
        PresetTemplate::GatePulse {
            duty_numerator: 1,
            duty_denominator: 4,
        },
    );
    assert!(pulse.is_ok());
    if let Ok(s) = pulse {
        assert!((s.steps()[0].value - 1.0).abs() < 1e-9);
        assert!(s.steps()[1].value.abs() < 1e-9);
        assert!((s.steps()[4].value - 1.0).abs() < 1e-9);
    }

    let bad_pulse = StepEnvelopeSpec::from_preset(
        cfg.clone(),
        PresetTemplate::GatePulse {
            duty_numerator: 5,
            duty_denominator: 4,
        },
    );
    assert!(matches!(
        bad_pulse,
        Err(StepEnvelopeError::InvalidPresetParam(_))
    ));

    let tri = StepEnvelopeSpec::from_preset(cfg, PresetTemplate::Triangle);
    assert!(tri.is_ok());
    if let Ok(s) = tri {
        assert!(s.sample_raw(0.0) < s.sample_raw(0.49));
        assert!(s.sample_raw(0.51) > s.sample_raw(0.99));
    }
}

#[test]
fn draw_layout_and_sample_block_produce_expected_geometry() {
    let cfg = StepEnvelopeConfig::default_sixteen();
    let spec_res = StepEnvelopeSpec::from_preset(cfg, PresetTemplate::RampUp);
    assert!(spec_res.is_ok());
    if let Ok(mut spec) = spec_res {
        spec.set_metadata("track".to_string(), "Synth Lead".to_string());
        assert_eq!(
            spec.metadata().get("track").map(String::as_str),
            Some("Synth Lead")
        );

        let layout_res = spec.build_draw_layout(640, 200, 4, true);
        assert!(layout_res.is_ok());
        if let Ok(layout) = layout_res {
            assert_eq!(layout.width, 640);
            assert_eq!(layout.height, 200);
            assert_eq!(layout.grid_lines.len(), 16);
            assert_eq!(layout.segments.len(), 16);
            assert_eq!(layout.step_labels.len(), 16);
            assert_eq!(layout.segments[0].points.len(), 5);
        }

        let block_res = spec.sample_block(0.0, 0.0625, 16, true);
        assert!(block_res.is_ok());
        if let Ok(block) = block_res {
            assert_eq!(block.len(), 16);
            for v in block {
                assert!((0.0..=1.0).contains(&v));
            }
        }

        let resize_ok = spec.resize_steps(32);
        assert!(resize_ok.is_ok());
        assert_eq!(spec.steps().len(), 32);
        assert_eq!(spec.config().step_count, 32);

        let bad_resize = spec.resize_steps(0);
        assert!(matches!(
            bad_resize,
            Err(StepEnvelopeError::InvalidStepCount(0))
        ));
    }
}

#[test]
fn muted_step_outputs_zero_and_index_errors_are_checked() {
    let cfg = StepEnvelopeConfig::default_sixteen();
    let mut spec = StepEnvelopeSpec::new(cfg);
    assert!(spec.set_step_value(0, 0.85).is_ok());
    assert!(spec.set_step_muted(0, true).is_ok());
    assert!(spec.sample_raw(0.01).abs() < 1e-12);
    assert!(matches!(
        spec.set_step_tension(99, 0.5),
        Err(StepEnvelopeError::InvalidStepIndex {
            index: 99,
            count: 16
        })
    ));
}
