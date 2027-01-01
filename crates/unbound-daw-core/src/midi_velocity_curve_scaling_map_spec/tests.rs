use super::{
    MidiVelocityEvent, VelocityCurveError, VelocityCurveKind, VelocityScalingConfig,
    VelocityScalingMap, compute_fnv1a64, validate_custom_lut,
};

#[test]
fn linear_identity_and_endpoints() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig::default())?;
    assert_eq!(map.map_velocity(0), 0);
    assert_eq!(map.map_velocity(127), 127);
    assert!(map.is_monotonic_non_decreasing());
    for v in 0u8..=127 {
        assert_eq!(map.map_velocity_checked(v)?, v);
    }
    assert_eq!(
        map.map_velocity_checked(128),
        Err(VelocityCurveError::VelocityOutOfRange(128))
    );
    Ok(())
}

#[test]
fn exponential_curve_behavior_and_monotonicity() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Exponential { exponent: 2.0 },
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.map_velocity(0), 0);
    assert_eq!(map.map_velocity(127), 127);
    assert!(map.map_velocity(64) < 64);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn logarithmic_curve_behavior_and_monotonicity() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Logarithmic { strength: 9.0 },
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.map_velocity(0), 0);
    assert_eq!(map.map_velocity(127), 127);
    assert!(map.map_velocity(32) > 32);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn scurve_endpoints_symmetry_and_monotonicity() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::SCurve { steepness: 8.0 },
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.map_velocity(0), 0);
    assert_eq!(map.map_velocity(127), 127);
    assert!(map.map_velocity(24) < 24);
    assert!(map.map_velocity(103) > 103);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn fixed_curve_respects_note_off_and_output_clamp() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Fixed { value: 110 },
        min_out: 20,
        max_out: 96,
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.map_velocity(0), 0);
    assert_eq!(map.map_velocity(1), 96);
    assert_eq!(map.map_velocity(127), 96);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn input_output_clamp_and_dynamics_adjustments() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Linear,
        min_in: 20,
        max_in: 100,
        min_out: 10,
        max_out: 110,
        compression_ratio: 2.0,
        bias: 0.1,
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.map_velocity(0), map.map_velocity(20));
    assert_eq!(map.map_velocity(100), map.map_velocity(127));
    assert!(map.map_velocity(0) >= 10);
    assert!(map.map_velocity(127) <= 110);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn deadzone_filters_low_velocity_triggers() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Linear,
        deadzone: Some(15),
        ..VelocityScalingConfig::default()
    })?;
    for v in 0u8..=15 {
        assert_eq!(map.map_velocity(v), 0);
    }
    assert!(map.map_velocity(16) > 0);
    assert_eq!(map.map_velocity(127), 127);
    assert!(map.is_monotonic_non_decreasing());
    Ok(())
}

#[test]
fn custom_lut_validation_and_monotonic_check() -> Result<(), VelocityCurveError> {
    let mut monotonic = [0u8; 128];
    for (i, slot) in monotonic.iter_mut().enumerate() {
        *slot = i as u8;
    }
    validate_custom_lut(&monotonic, true)?;
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::CustomLut(monotonic),
        ..VelocityScalingConfig::default()
    })?;
    assert_eq!(map.lut(), &monotonic);

    let mut non_monotonic = monotonic;
    non_monotonic[50] = 40;
    assert_eq!(
        validate_custom_lut(&non_monotonic, true),
        Err(VelocityCurveError::CustomLutNotMonotonic {
            index: 50,
            prev: 49,
            curr: 40,
        })
    );
    validate_custom_lut(&non_monotonic, false)?;

    let mut out_of_range = monotonic;
    out_of_range[127] = 128;
    assert_eq!(
        validate_custom_lut(&out_of_range, false),
        Err(VelocityCurveError::CustomLutValueOutOfRange {
            index: 127,
            value: 128,
        })
    );
    Ok(())
}

#[test]
fn batch_and_event_mapping_and_inverse_estimate() -> Result<(), VelocityCurveError> {
    let map = VelocityScalingMap::new(VelocityScalingConfig {
        curve: VelocityCurveKind::Exponential { exponent: 1.5 },
        ..VelocityScalingConfig::default()
    })?;
    let batch = map.map_batch(&[0, 32, 64, 96, 127]);
    assert_eq!(batch.len(), 5);
    assert_eq!(batch[0], 0);
    assert_eq!(batch[4], 127);

    let events = [
        MidiVelocityEvent {
            tick: 0,
            channel: 0,
            note: 60,
            velocity: 0,
        },
        MidiVelocityEvent {
            tick: 480,
            channel: 1,
            note: 64,
            velocity: 96,
        },
    ];
    let mapped = map.map_events(&events);
    assert_eq!(mapped[0].velocity, 0);
    assert_eq!(mapped[1].tick, 480);
    assert_eq!(mapped[1].channel, 1);
    assert_eq!(mapped[1].note, 64);
    assert_eq!(mapped[1].velocity, batch[3]);

    let estimated = map.estimate_input_velocity(batch[3])?;
    assert!(map.map_velocity(estimated).abs_diff(batch[3]) <= 1);
    assert_eq!(
        map.estimate_input_velocity(128),
        Err(VelocityCurveError::InvalidInverseTarget(128))
    );
    Ok(())
}

#[test]
fn deterministic_fnv1a64_checksum_and_chinese_errors() -> Result<(), VelocityCurveError> {
    let cfg = VelocityScalingConfig {
        curve: VelocityCurveKind::SCurve { steepness: 6.0 },
        deadzone: Some(8),
        ..VelocityScalingConfig::default()
    };
    let map_a = VelocityScalingMap::new(cfg)?;
    let map_b = VelocityScalingMap::new(cfg)?;
    assert_eq!(map_a.checksum_fnv1a64(), map_b.checksum_fnv1a64());
    assert_eq!(map_a.checksum_fnv1a64(), compute_fnv1a64(map_a.lut()));

    let samples = [
        VelocityCurveError::InvalidExponent(-1.0),
        VelocityCurveError::InvalidLogStrength(0.0),
        VelocityCurveError::InvalidSCurveSteepness(f64::NAN),
        VelocityCurveError::InvalidFixedVelocity(200),
        VelocityCurveError::InvalidInputRange {
            min_in: 60,
            max_in: 60,
        },
        VelocityCurveError::InvalidOutputRange {
            min_out: 90,
            max_out: 40,
        },
        VelocityCurveError::InvalidCompressionRatio(0.0),
        VelocityCurveError::InvalidBias(1.5),
        VelocityCurveError::InvalidDeadzone(130),
        VelocityCurveError::CustomLutValueOutOfRange {
            index: 12,
            value: 128,
        },
        VelocityCurveError::CustomLutNotMonotonic {
            index: 5,
            prev: 10,
            curr: 9,
        },
        VelocityCurveError::VelocityOutOfRange(128),
        VelocityCurveError::InvalidInverseTarget(129),
    ];
    for err in samples {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
