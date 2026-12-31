use super::{
    CompiledVelocityCurveLut, MidiVelocityCurveError, VelocityCurveConfig, VelocityCurveKind,
};

type TestResult = Result<(), MidiVelocityCurveError>;

#[test]
fn linear_curve_preserves_identity_mapping() -> TestResult {
    let config = VelocityCurveConfig::default();
    let lut = config.compile_lut()?;
    assert!(lut.is_monotonic_non_decreasing());
    for raw in 0..=127_u8 {
        assert_eq!(config.map_velocity(raw)?, raw);
        assert_eq!(lut.lookup(raw)?, raw);
    }
    Ok(())
}

#[test]
fn soft_and_hard_curves_bend_midrange_in_opposite_directions() -> TestResult {
    let soft = VelocityCurveConfig::default_with_kind(VelocityCurveKind::soft_default());
    let hard = VelocityCurveConfig::default_with_kind(VelocityCurveKind::hard_default());
    let mid = 64_u8;
    let soft_mid = soft.map_velocity(mid)?;
    let hard_mid = hard.map_velocity(mid)?;
    assert!(soft_mid > mid);
    assert!(hard_mid < mid);
    assert_eq!(soft.map_velocity(0)?, 0);
    assert_eq!(hard.map_velocity(0)?, 0);
    assert_eq!(soft.map_velocity(127)?, 127);
    assert_eq!(hard.map_velocity(127)?, 127);
    Ok(())
}

#[test]
fn log_and_exp_curves_are_monotonic_and_distinct() -> TestResult {
    let log_cfg = VelocityCurveConfig::default_with_kind(VelocityCurveKind::log_default());
    let exp_cfg = VelocityCurveConfig::default_with_kind(VelocityCurveKind::exp_default());
    let log_lut = log_cfg.compile_lut()?;
    let exp_lut = exp_cfg.compile_lut()?;
    assert!(log_lut.is_monotonic_non_decreasing());
    assert!(exp_lut.is_monotonic_non_decreasing());
    assert!(log_lut.lookup(40)? > exp_lut.lookup(40)?);
    assert_eq!(log_lut.lookup(1)?, 1);
    assert_eq!(exp_lut.lookup(1)?, 1);
    assert_eq!(log_lut.lookup(127)?, 127);
    assert_eq!(exp_lut.lookup(127)?, 127);
    Ok(())
}

#[test]
fn fixed_curve_respects_note_off_and_output_bounds() -> TestResult {
    let mut cfg = VelocityCurveConfig::default_with_kind(VelocityCurveKind::fixed(96));
    assert_eq!(cfg.map_velocity(0)?, 0);
    assert_eq!(cfg.map_velocity(1)?, 96);
    assert_eq!(cfg.map_velocity(127)?, 96);

    cfg.output_max = 80;
    assert_eq!(cfg.map_velocity(50)?, 80);

    cfg.preserve_zero_note_off = false;
    assert_eq!(cfg.map_velocity(0)?, 80);
    Ok(())
}

#[test]
fn custom_input_and_output_ranges_clamp_correctly() -> TestResult {
    let cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Linear,
        input_min: 20,
        input_max: 100,
        output_min: 30,
        output_max: 110,
        preserve_zero_note_off: true,
    };
    assert_eq!(cfg.map_velocity(0)?, 0);
    assert_eq!(cfg.map_velocity(10)?, 30);
    assert_eq!(cfg.map_velocity(20)?, 30);
    assert_eq!(cfg.map_velocity(60)?, 70);
    assert_eq!(cfg.map_velocity(100)?, 110);
    assert_eq!(cfg.map_velocity(127)?, 110);
    Ok(())
}

#[test]
fn batch_mapping_matches_lut_and_validates_buffer_len() -> TestResult {
    let cfg = VelocityCurveConfig::default_with_kind(VelocityCurveKind::log_default());
    let lut: CompiledVelocityCurveLut = cfg.compile_lut()?;
    let inputs = [0_u8, 1, 16, 32, 64, 96, 127];
    let mut direct_out = [0_u8; 7];
    let mut lut_out = [0_u8; 7];
    assert_eq!(cfg.map_velocity_batch(&inputs, &mut direct_out)?, 7);
    assert_eq!(lut.map_slice(&inputs, &mut lut_out)?, 7);
    assert_eq!(direct_out, lut_out);

    let mut short_out = [0_u8; 3];
    let err = cfg.map_velocity_batch(&inputs, &mut short_out);
    assert!(matches!(
        err,
        Err(MidiVelocityCurveError::OutputBufferTooShort {
            required: 7,
            actual: 3
        })
    ));
    Ok(())
}

#[test]
fn rejects_out_of_range_and_non_finite_parameters() {
    let bad_vel = VelocityCurveConfig::default().map_velocity(128);
    assert!(matches!(
        bad_vel,
        Err(MidiVelocityCurveError::VelocityOutOfRange { value: 128 })
    ));

    let bad_fixed = VelocityCurveKind::fixed(0).validate();
    assert!(matches!(
        bad_fixed,
        Err(MidiVelocityCurveError::FixedVelocityOutOfRange { value: 0 })
    ));

    let bad_soft = VelocityCurveKind::Soft { power: 1.5 }.validate();
    assert!(matches!(
        bad_soft,
        Err(MidiVelocityCurveError::ParameterOutOfRange {
            field: "soft.power",
            ..
        })
    ));

    let bad_hard = VelocityCurveKind::Hard { power: 0.5 }.validate();
    assert!(matches!(
        bad_hard,
        Err(MidiVelocityCurveError::ParameterOutOfRange {
            field: "hard.power",
            ..
        })
    ));

    let bad_nan = VelocityCurveKind::Log { strength: f64::NAN }.validate();
    assert!(matches!(
        bad_nan,
        Err(MidiVelocityCurveError::NonFiniteParameter {
            field: "log.strength"
        })
    ));

    let bad_exp = VelocityCurveKind::Exp { strength: 12.0 }.validate();
    assert!(matches!(
        bad_exp,
        Err(MidiVelocityCurveError::ParameterOutOfRange {
            field: "exp.strength",
            ..
        })
    ));

    let bad_range = VelocityCurveConfig {
        kind: VelocityCurveKind::Linear,
        input_min: 100,
        input_max: 50,
        output_min: 1,
        output_max: 127,
        preserve_zero_note_off: true,
    }
    .validate();
    assert!(matches!(
        bad_range,
        Err(MidiVelocityCurveError::InputRangeInvalid { .. })
    ));

    let bad_out = VelocityCurveConfig {
        kind: VelocityCurveKind::Linear,
        input_min: 1,
        input_max: 127,
        output_min: 90,
        output_max: 20,
        preserve_zero_note_off: true,
    }
    .validate();
    assert!(matches!(
        bad_out,
        Err(MidiVelocityCurveError::OutputRangeInvalid { .. })
    ));
}

#[test]
fn labels_and_error_messages_are_chinese() {
    let kinds = [
        VelocityCurveKind::Linear,
        VelocityCurveKind::soft_default(),
        VelocityCurveKind::hard_default(),
        VelocityCurveKind::log_default(),
        VelocityCurveKind::exp_default(),
        VelocityCurveKind::fixed(64),
    ];
    for kind in kinds {
        let label = kind.label_zh();
        assert!(!label.is_empty());
        assert!(
            label
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
    let msg = MidiVelocityCurveError::VelocityOutOfRange { value: 200 }.to_string();
    assert!(msg.contains("MIDI 力度值超出合法范围"));
    assert!(msg.contains("200"));
}

#[test]
fn lookup_clamped_handles_out_of_bounds_without_error() -> TestResult {
    let lut = VelocityCurveConfig::default().compile_lut()?;
    assert_eq!(lut.lookup_clamped(255), 127);
    assert_eq!(lut.as_slice().len(), 128);
    Ok(())
}
