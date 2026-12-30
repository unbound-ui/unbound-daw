use super::*;

fn sample_template() -> GrooveTemplate {
    GrooveTemplate {
        schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
        template_id: "swing-16-basic".to_string(),
        name: "十六分音符轻摇摆".to_string(),
        ppq: DEFAULT_PPQ,
        grid_division: 16,
        length_beats: 4,
        swing_amount: 0.5,
        steps: vec![
            GrooveStep {
                step_index: 0,
                timing_offset_ticks: 0,
                velocity_scale: 1.25,
                gate_scale: 1.0,
            },
            GrooveStep {
                step_index: 1,
                timing_offset_ticks: 10,
                velocity_scale: 0.75,
                gate_scale: 0.5,
            },
            GrooveStep {
                step_index: 2,
                timing_offset_ticks: -5,
                velocity_scale: 1.0,
                gate_scale: 1.5,
            },
        ],
    }
}

#[test]
fn test_storage_key_and_defaults() -> Result<(), GrooveQuantizeError> {
    assert_eq!(GROOVE_QUANTIZE_STORAGE_KEY, "groove_quantize_model_v1");
    let template = GrooveTemplate::straight_16th("straight-16", "标准十六分量化", DEFAULT_PPQ)?;
    assert_eq!(template.step_ticks()?, 120);
    assert_eq!(template.total_steps()?, 16);
    assert_eq!(template.loop_length_ticks()?, 1920);
    assert!(template.steps.is_empty());
    Ok(())
}

#[test]
fn test_json_roundtrip() -> Result<(), GrooveQuantizeError> {
    let original = sample_template();
    let json = original.to_json()?;
    let decoded = GrooveTemplate::from_json(&json)?;
    assert_eq!(decoded.schema_version, original.schema_version);
    assert_eq!(decoded.template_id, original.template_id);
    assert_eq!(decoded.name, original.name);
    assert_eq!(decoded.ppq, original.ppq);
    assert_eq!(decoded.grid_division, original.grid_division);
    assert_eq!(decoded.length_beats, original.length_beats);
    assert!((decoded.swing_amount - original.swing_amount).abs() < 1e-12);
    assert_eq!(decoded.steps.len(), original.steps.len());
    for (left, right) in decoded.steps.iter().zip(original.steps.iter()) {
        assert_eq!(left.step_index, right.step_index);
        assert_eq!(left.timing_offset_ticks, right.timing_offset_ticks);
        assert!((left.velocity_scale - right.velocity_scale).abs() < 1e-12);
        assert!((left.gate_scale - right.gate_scale).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn test_validate_rejects_duplicate_and_unsorted_steps() {
    let mut dup = sample_template();
    dup.steps.push(GrooveStep::neutral(1));
    let err = dup.validate();
    assert!(matches!(
        err,
        Err(GrooveQuantizeError::UnsortedSteps {
            previous: 2,
            current: 1
        })
    ));

    let mut dup_sorted = sample_template();
    dup_sorted.steps.insert(1, GrooveStep::neutral(0));
    let err_dup = dup_sorted.validate();
    assert!(matches!(
        err_dup,
        Err(GrooveQuantizeError::DuplicateStepIndex { step_index: 0 })
    ));

    assert!(matches!(
        dup_sorted.canonicalize_steps(),
        Err(GrooveQuantizeError::DuplicateStepIndex { step_index: 0 })
    ));
}

#[test]
fn test_validate_rejects_nan_and_inf() {
    let mut bad_swing = sample_template();
    bad_swing.swing_amount = f64::NAN;
    assert!(matches!(
        bad_swing.validate(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "swing_amount",
            ..
        })
    ));

    let mut bad_velocity = sample_template();
    bad_velocity.steps[0].velocity_scale = f64::INFINITY;
    assert!(matches!(
        bad_velocity.validate(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "velocity_scale",
            ..
        })
    ));

    let mut bad_gate = sample_template();
    bad_gate.steps[0].gate_scale = f64::NEG_INFINITY;
    assert!(matches!(
        bad_gate.validate(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "gate_scale",
            ..
        })
    ));

    let bad_params = QuantizeParams {
        timing_strength: f64::NAN,
        velocity_strength: 1.0,
        gate_strength: 1.0,
        preserve_offbeat: false,
    };
    assert!(matches!(
        bad_params.validate(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "timing_strength",
            ..
        })
    ));
    assert!(matches!(
        bad_params.clamped(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "timing_strength",
            ..
        })
    ));
}

#[test]
fn test_validate_rejects_out_of_range_values() {
    let mut bad_version = sample_template();
    bad_version.schema_version = 99;
    assert!(matches!(
        bad_version.validate(),
        Err(GrooveQuantizeError::UnsupportedSchemaVersion {
            expected: 1,
            found: 99
        })
    ));

    let mut bad_id = sample_template();
    bad_id.template_id = "bad id!".to_string();
    assert!(matches!(
        bad_id.validate(),
        Err(GrooveQuantizeError::InvalidTemplateId { .. })
    ));

    let mut bad_name = sample_template();
    bad_name.name = "   ".to_string();
    assert!(matches!(
        bad_name.validate(),
        Err(GrooveQuantizeError::InvalidTemplateName { .. })
    ));

    let mut bad_swing = sample_template();
    bad_swing.swing_amount = 1.5;
    assert!(matches!(
        bad_swing.validate(),
        Err(GrooveQuantizeError::OutOfRange {
            field: "swing_amount",
            ..
        })
    ));

    let mut bad_offset = sample_template();
    bad_offset.steps[0].timing_offset_ticks = 300;
    assert!(matches!(
        bad_offset.validate(),
        Err(GrooveQuantizeError::TimingOffsetOutOfRange {
            step_index: 0,
            offset_ticks: 300,
            max_abs_offset_ticks: 240,
        })
    ));

    let mut bad_index = sample_template();
    bad_index.steps.push(GrooveStep::neutral(16));
    assert!(matches!(
        bad_index.validate(),
        Err(GrooveQuantizeError::StepIndexOutOfBounds {
            step_index: 16,
            total_steps: 16,
        })
    ));
}

#[test]
fn test_canonicalize_steps_sorts_deterministically() -> Result<(), GrooveQuantizeError> {
    let mut template = sample_template();
    template.steps.reverse();
    template.canonicalize_steps()?;
    let indices: Vec<u32> = template.steps.iter().map(|s| s.step_index).collect();
    assert_eq!(indices, vec![0, 1, 2]);
    template.validate()?;
    Ok(())
}

#[test]
fn test_apply_to_tick_swing_and_preserve_offbeat() -> Result<(), GrooveQuantizeError> {
    let template = sample_template();
    let full = QuantizeParams::full();
    assert_eq!(template.apply_to_tick(118, &full)?, 160);
    assert_eq!(template.apply_to_tick(242, &full)?, 235);
    assert_eq!(template.apply_to_tick(0, &full)?, 0);

    let preserve = QuantizeParams {
        timing_strength: 1.0,
        velocity_strength: 1.0,
        gate_strength: 1.0,
        preserve_offbeat: true,
    };
    assert_eq!(template.apply_to_tick(118, &preserve)?, 130);

    let half = QuantizeParams {
        timing_strength: 0.5,
        velocity_strength: 0.5,
        gate_strength: 0.5,
        preserve_offbeat: false,
    };
    assert_eq!(template.apply_to_tick(120, &half)?, 140);
    assert_eq!(template.apply_to_tick(10, &QuantizeParams::neutral())?, 10);
    Ok(())
}

#[test]
fn test_apply_to_velocity_and_gate() -> Result<(), GrooveQuantizeError> {
    let template = sample_template();
    let full = QuantizeParams::full();
    assert_eq!(template.apply_to_velocity(100, 0, &full)?, 125);
    assert_eq!(template.apply_to_velocity(120, 0, &full)?, 127);
    assert_eq!(template.apply_to_velocity(100, 1, &full)?, 75);
    assert_eq!(template.apply_to_velocity(100, 15, &full)?, 100);
    assert_eq!(template.apply_to_gate(100, 1, &full)?, 50);
    assert_eq!(template.apply_to_gate(100, 2, &full)?, 150);
    assert_eq!(template.apply_to_gate(0, 1, &full)?, 0);
    Ok(())
}

#[test]
fn test_clamped_params_and_error_messages_are_chinese() -> Result<(), GrooveQuantizeError> {
    let raw = QuantizeParams {
        timing_strength: -0.25,
        velocity_strength: 1.75,
        gate_strength: 0.5,
        preserve_offbeat: true,
    };
    let clamped = raw.clamped()?;
    assert!((clamped.timing_strength - 0.0).abs() < 1e-12);
    assert!((clamped.velocity_strength - 1.0).abs() < 1e-12);
    assert!((clamped.gate_strength - 0.5).abs() < 1e-12);

    let err_msg = GrooveQuantizeError::UnsupportedSchemaVersion {
        expected: 1,
        found: 2,
    }
    .to_string();
    assert!(err_msg.contains("不支持"));
    Ok(())
}

#[test]
fn test_swing_16th_factory_and_too_many_steps() -> Result<(), GrooveQuantizeError> {
    let swing = GrooveTemplate::swing_16th("swing-16-60", "摇摆六十", DEFAULT_PPQ, 0.5)?;
    assert_eq!(swing.swing_offset_ticks(0)?, 0);
    assert_eq!(swing.swing_offset_ticks(1)?, 30);

    let mut too_many = GrooveTemplate::straight_16th("many", "超量步进", DEFAULT_PPQ)?;
    too_many.length_beats = 64;
    too_many.grid_division = 64;
    too_many.steps = (0..(MAX_GROOVE_STEPS as u32 + 1))
        .map(GrooveStep::neutral)
        .collect();
    assert!(matches!(
        too_many.validate(),
        Err(GrooveQuantizeError::TooManySteps { count: 257 })
    ));
    Ok(())
}
