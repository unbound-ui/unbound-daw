use super::{
    LfoSourceSpec, LfoWaveform, MatrixConfig, MatrixError, ModulationRoute, TargetBounds,
    wrap_phase_unit,
};

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

fn build_sample_matrix() -> Result<MatrixConfig, MatrixError> {
    let mut cfg = MatrixConfig::new(4, 2.5);
    cfg.add_source(LfoSourceSpec::new("lfo_a", LfoWaveform::Sine, 0.25))?;
    cfg.add_source(LfoSourceSpec::new("lfo_b", LfoWaveform::Square, 0.0))?;
    cfg.add_target(TargetBounds::new("cutoff", 500.0, 200.0, 1000.0))?;
    cfg.add_target(TargetBounds::new("pan", 0.0, -1.0, 1.0))?;
    Ok(cfg)
}

#[test]
fn test_wrap_phase_unit_handles_positive_negative_and_non_finite() -> Result<(), MatrixError> {
    assert!(approx_eq(wrap_phase_unit(0.0)?, 0.0, 1e-12));
    assert!(approx_eq(wrap_phase_unit(1.25)?, 0.25, 1e-12));
    assert!(approx_eq(wrap_phase_unit(-0.25)?, 0.75, 1e-12));
    assert!(approx_eq(wrap_phase_unit(-2.0)?, 0.0, 1e-12));
    assert!(matches!(
        wrap_phase_unit(f64::NAN),
        Err(MatrixError::InvalidSamplePhase { .. })
    ));
    assert!(matches!(
        wrap_phase_unit(f64::INFINITY),
        Err(MatrixError::InvalidSamplePhase { .. })
    ));
    Ok(())
}

#[test]
fn test_waveforms_sample_bipolar_bounds() -> Result<(), MatrixError> {
    assert!(approx_eq(
        LfoWaveform::Sine.sample_bipolar(0.0)?,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Sine.sample_bipolar(0.25)?,
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Sine.sample_bipolar(0.75)?,
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Triangle.sample_bipolar(0.25)?,
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Triangle.sample_bipolar(0.5)?,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Triangle.sample_bipolar(0.75)?,
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::SawUp.sample_bipolar(0.0)?,
        -1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::SawUp.sample_bipolar(0.5)?,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::SawDown.sample_bipolar(0.0)?,
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::SawDown.sample_bipolar(0.5)?,
        0.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Square.sample_bipolar(0.25)?,
        1.0,
        1e-12
    ));
    assert!(approx_eq(
        LfoWaveform::Square.sample_bipolar(0.75)?,
        -1.0,
        1e-12
    ));
    Ok(())
}

#[test]
fn test_bipolar_depth_superposition_and_high_clamp() -> Result<(), MatrixError> {
    let mut cfg = build_sample_matrix()?;
    cfg.add_route(ModulationRoute::new("r1", "lfo_a", "cutoff", 0.8, 0.0))?;
    cfg.add_route(ModulationRoute::new("r2", "lfo_b", "cutoff", 0.7, 0.0))?;

    let eval = cfg.evaluate_target("cutoff", 0.0)?;
    assert!(approx_eq(eval.raw_delta, 600.0, 1e-9));
    assert!(approx_eq(eval.raw_value, 1100.0, 1e-9));
    assert!(approx_eq(eval.clamped_value, 1000.0, 1e-9));
    assert!(!eval.was_clamped_low);
    assert!(eval.was_clamped_high);
    assert_eq!(eval.active_route_count, 2);
    Ok(())
}

#[test]
fn test_negative_depth_inverts_polarity_and_low_clamp() -> Result<(), MatrixError> {
    let mut cfg = build_sample_matrix()?;
    cfg.add_route(ModulationRoute::new("r1", "lfo_a", "cutoff", -0.9, 0.0))?;
    cfg.add_route(ModulationRoute::new("r2", "lfo_b", "cutoff", -0.6, 0.0))?;

    let eval = cfg.evaluate_target("cutoff", 0.0)?;
    assert!(approx_eq(eval.raw_delta, -600.0, 1e-9));
    assert!(approx_eq(eval.raw_value, -100.0, 1e-9));
    assert!(approx_eq(eval.clamped_value, 200.0, 1e-9));
    assert!(eval.was_clamped_low);
    assert!(!eval.was_clamped_high);
    Ok(())
}

#[test]
fn test_route_phase_shift_and_disabled_items() -> Result<(), MatrixError> {
    let mut cfg = build_sample_matrix()?;
    cfg.add_route(ModulationRoute::new("r_shift", "lfo_a", "pan", 1.0, 0.5))?;
    let mut disabled = ModulationRoute::new("r_off", "lfo_b", "pan", 0.5, 0.0);
    disabled.enabled = false;
    cfg.add_route(disabled)?;

    let report = cfg.validate()?;
    assert_eq!(report.enabled_route_count, 1);
    assert_eq!(report.disabled_route_count, 1);

    let all = cfg.evaluate_all(0.0)?;
    let Some(pan_eval) = all.get("pan") else {
        return Err(MatrixError::TargetNotFound {
            target_id: "pan".to_string(),
        });
    };
    assert!(approx_eq(pan_eval.clamped_value, -1.0, 1e-9));
    assert_eq!(pan_eval.active_route_count, 1);
    let Some(&r_shift_phase) = pan_eval.effective_phase_map.get("r_shift") else {
        return Err(MatrixError::TargetNotFound {
            target_id: "r_shift".to_string(),
        });
    };
    assert!(approx_eq(r_shift_phase, 0.75, 1e-12));
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_phase_offset_and_bounds() {
    let bad_source = LfoSourceSpec::new("bad", LfoWaveform::Sine, 1.0);
    assert!(matches!(
        bad_source.validate(),
        Err(MatrixError::InvalidPhaseOffset { .. })
    ));

    let bad_neg_source = LfoSourceSpec::new("bad_neg", LfoWaveform::Sine, -0.1);
    assert!(matches!(
        bad_neg_source.validate(),
        Err(MatrixError::InvalidPhaseOffset { .. })
    ));

    let bad_target = TargetBounds::new("t", 1.0, 2.0, 2.0);
    assert!(matches!(
        bad_target.validate(),
        Err(MatrixError::InvalidTargetBounds { .. })
    ));

    let bad_base = TargetBounds::new("t", 3.0, 0.0, 2.0);
    assert!(matches!(
        bad_base.validate(),
        Err(MatrixError::BaseValueOutOfRange { .. })
    ));
}

#[test]
fn test_validation_rejects_depth_limit_and_unknown_refs() -> Result<(), MatrixError> {
    let mut cfg = MatrixConfig::new(1, 1.2);
    cfg.add_source(LfoSourceSpec::new("s1", LfoWaveform::Sine, 0.0))?;
    cfg.add_target(TargetBounds::new("t1", 0.5, 0.0, 1.0))?;
    cfg.add_route(ModulationRoute::new("r1", "s1", "t1", 0.8, 0.0))?;
    cfg.add_route(ModulationRoute::new("r2", "s1", "t1", 0.3, 0.0))?;
    assert!(matches!(
        cfg.validate(),
        Err(MatrixError::TargetRouteLimitExceeded { .. })
    ));

    let mut cfg_budget = MatrixConfig::new(4, 1.0);
    cfg_budget.add_source(LfoSourceSpec::new("s1", LfoWaveform::Sine, 0.0))?;
    cfg_budget.add_target(TargetBounds::new("t1", 0.5, 0.0, 1.0))?;
    cfg_budget.add_route(ModulationRoute::new("r1", "s1", "t1", 0.6, 0.0))?;
    cfg_budget.add_route(ModulationRoute::new("r2", "s1", "t1", -0.5, 0.0))?;
    assert!(matches!(
        cfg_budget.validate(),
        Err(MatrixError::TargetDepthBudgetExceeded { .. })
    ));

    let mut cfg_missing = MatrixConfig::new(4, 2.0);
    cfg_missing.add_target(TargetBounds::new("t1", 0.5, 0.0, 1.0))?;
    cfg_missing.add_route(ModulationRoute::new("r1", "ghost", "t1", 0.2, 0.0))?;
    assert!(matches!(
        cfg_missing.validate(),
        Err(MatrixError::UnknownSource { .. })
    ));
    Ok(())
}

#[test]
fn test_error_display_is_chinese() {
    let err = MatrixError::InvalidDepth {
        route_id: "r1".to_string(),
        value: 1.5,
    };
    let text = err.to_string();
    assert!(text.contains("双极性深度非法"));
}
