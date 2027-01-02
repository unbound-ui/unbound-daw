use super::{
    AccelerationCurveConfig, AccelerationCurveKind, CurvePoint, DecoderPolicy, EncoderBinding,
    EncoderMapError, EncoderMapRegistry, ModifierKeyState, ParameterScaleMode,
    RelativeEncodingMode, TargetParameterSpec, decode_raw_delta, decode_with_policy,
    detect_relative_encoding_mode,
};

fn default_target(id: &str) -> TargetParameterSpec {
    TargetParameterSpec {
        parameter_id: id.to_string(),
        display_name_zh: "滤波器截止频率".to_string(),
        scale: ParameterScaleMode::NormalizedLinear,
        default_normalized: 0.5,
        wrap_normalized: false,
        quantization_steps: None,
    }
}

#[test]
fn decode_twos_complement_and_sign_magnitude_boundaries() {
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 0),
        Ok(0)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 1),
        Ok(1)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 63),
        Ok(63)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 64),
        Ok(-64)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 127),
        Ok(-1)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::TwosComplement, 125),
        Ok(-3)
    );

    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 0),
        Ok(0)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 1),
        Ok(1)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 63),
        Ok(63)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 64),
        Ok(0)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 65),
        Ok(-1)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::SignMagnitude, 127),
        Ok(-63)
    );

    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::BinaryOffset64, 64),
        Ok(0)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::BinaryOffset64, 67),
        Ok(3)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::BinaryOffset64, 61),
        Ok(-3)
    );

    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::RelativeSignedBit2, 65),
        Ok(1)
    );
    assert_eq!(
        decode_raw_delta(RelativeEncodingMode::RelativeSignedBit2, 2),
        Ok(-2)
    );

    let err = decode_raw_delta(RelativeEncodingMode::TwosComplement, 128);
    assert!(matches!(
        err,
        Err(EncoderMapError::InvalidRawValue { value: 128 })
    ));
    assert!(
        err.err()
            .map(|e| e.message_zh().contains("无效"))
            .unwrap_or(false)
    );
}

#[test]
fn decoder_policy_applies_deadzone_clamp_and_inversion() {
    let policy = DecoderPolicy {
        mode: RelativeEncodingMode::TwosComplement,
        invert_direction: true,
        deadzone_steps: 2,
        max_abs_delta: 5,
        ignore_zero_delta: true,
    };
    assert_eq!(decode_with_policy(&policy, 0), Ok(0));
    assert_eq!(decode_with_policy(&policy, 2), Ok(0));
    assert_eq!(decode_with_policy(&policy, 126), Ok(0));
    assert_eq!(decode_with_policy(&policy, 3), Ok(-3));
    assert_eq!(decode_with_policy(&policy, 20), Ok(-5));
    assert_eq!(decode_with_policy(&policy, 108), Ok(5));
}

#[test]
fn acceleration_curves_monotonic_and_bounded() {
    let exp_cfg = AccelerationCurveConfig::default();
    assert!(exp_cfg.validate().is_ok());
    let slow = exp_cfg.evaluate_multiplier(2.0);
    let fast = exp_cfg.evaluate_multiplier(80.0);
    assert!(fast > slow);
    assert!(fast <= exp_cfg.max_multiplier);

    let log_cfg = AccelerationCurveConfig {
        kind: AccelerationCurveKind::Logarithmic { steepness: 0.2 },
        ..AccelerationCurveConfig::default()
    };
    assert!(log_cfg.evaluate_multiplier(50.0) > log_cfg.evaluate_multiplier(1.0));

    let s_cfg = AccelerationCurveConfig {
        kind: AccelerationCurveKind::SCurve {
            midpoint_velocity: 25.0,
            steepness: 0.15,
        },
        ..AccelerationCurveConfig::default()
    };
    assert!(s_cfg.evaluate_multiplier(60.0) > s_cfg.evaluate_multiplier(5.0));

    let pw_cfg = AccelerationCurveConfig {
        kind: AccelerationCurveKind::PiecewiseLinear {
            points: vec![
                CurvePoint {
                    velocity_ticks_per_sec: 0.0,
                    multiplier: 0.5,
                },
                CurvePoint {
                    velocity_ticks_per_sec: 20.0,
                    multiplier: 1.5,
                },
                CurvePoint {
                    velocity_ticks_per_sec: 60.0,
                    multiplier: 4.5,
                },
            ],
        },
        ..AccelerationCurveConfig::default()
    };
    assert!(pw_cfg.validate().is_ok());
    assert!((pw_cfg.evaluate_multiplier(10.0) - 1.0).abs() < 1e-9);
    assert!((pw_cfg.evaluate_multiplier(40.0) - 3.0).abs() < 1e-9);

    let adaptive_cfg = AccelerationCurveConfig {
        kind: AccelerationCurveKind::AdaptiveStep {
            slow_multiplier: 0.5,
            fast_multiplier: 4.0,
            fast_threshold_ticks_per_sec: 30.0,
        },
        ..AccelerationCurveConfig::default()
    };
    assert!((adaptive_cfg.evaluate_multiplier(10.0) - 0.5).abs() < 1e-9);
    assert!((adaptive_cfg.evaluate_multiplier(35.0) - 4.0).abs() < 1e-9);
}

#[test]
fn invalid_curve_config_returns_chinese_error() {
    let bad = AccelerationCurveConfig {
        kind: AccelerationCurveKind::PiecewiseLinear {
            points: vec![
                CurvePoint {
                    velocity_ticks_per_sec: 20.0,
                    multiplier: 1.0,
                },
                CurvePoint {
                    velocity_ticks_per_sec: 10.0,
                    multiplier: 2.0,
                },
            ],
        },
        ..AccelerationCurveConfig::default()
    };
    let err = bad.validate().err();
    assert!(err.is_some());
    assert!(
        err.map(|e| e.message_zh().contains("严格递增"))
            .unwrap_or(false)
    );
}

#[test]
fn binding_updates_velocity_modifiers_and_timestamp_guard() {
    let mut binding = match EncoderBinding::new(
        "cutoff",
        0,
        16,
        DecoderPolicy::default(),
        AccelerationCurveConfig::default(),
        TargetParameterSpec {
            parameter_id: "filter.cutoff".to_string(),
            display_name_zh: "截止频率".to_string(),
            scale: ParameterScaleMode::LogarithmicRange {
                min: 20.0,
                max: 20_000.0,
            },
            default_normalized: 0.5,
            wrap_normalized: false,
            quantization_steps: None,
        },
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化绑定失败：{err}");
            return;
        }
    };

    let fine = binding.apply_cc_event(1, 100, ModifierKeyState::Fine);
    assert!(fine.is_ok());
    let fine_step = fine.map(|u| u.normalized_value - 0.5).unwrap_or(0.0);

    binding.reset_to_default();
    let coarse = binding.apply_cc_event(1, 100, ModifierKeyState::Coarse);
    assert!(coarse.is_ok());
    let coarse_step = coarse.map(|u| u.normalized_value - 0.5).unwrap_or(0.0);
    assert!(coarse_step > fine_step * 5.0);

    let reg_err = binding.apply_cc_event(1, 50, ModifierKeyState::None);
    assert!(matches!(
        reg_err,
        Err(EncoderMapError::TimestampRegression {
            previous_ms: 100,
            current_ms: 50
        })
    ));
}

#[test]
fn discrete_stepped_parameter_accumulates_and_wraps() {
    let curve = AccelerationCurveConfig {
        kind: AccelerationCurveKind::Linear,
        base_step_normalized: 0.005,
        ..AccelerationCurveConfig::default()
    };
    let target = TargetParameterSpec {
        parameter_id: "osc.wave".to_string(),
        display_name_zh: "波形选择".to_string(),
        scale: ParameterScaleMode::SteppedDiscrete {
            min_index: 0,
            max_index: 3,
            wrap: true,
        },
        default_normalized: 0.0,
        wrap_normalized: true,
        quantization_steps: None,
    };
    let mut binding =
        match EncoderBinding::new("wave", 1, 20, DecoderPolicy::default(), curve, target) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "创建离散绑定失败：{err}");
                return;
            }
        };
    let r1 = binding.apply_cc_event(1, 10, ModifierKeyState::None);
    assert!(r1.is_ok());
    assert_eq!(r1.map(|u| u.changed).unwrap_or(true), false);

    let r2 = binding.apply_cc_event(1, 30, ModifierKeyState::None);
    assert!(r2.is_ok());
    assert_eq!(r2.map(|u| u.changed).unwrap_or(false), true);
    assert!((binding.current_scaled() - 1.0).abs() < 1e-9);

    let r3 = binding.apply_cc_event(4, 50, ModifierKeyState::None);
    assert!(r3.is_ok());
    assert!((binding.current_scaled() - 3.0).abs() < 1e-9);

    let r4 = binding.apply_cc_event(2, 70, ModifierKeyState::None);
    assert!(r4.is_ok());
    assert!((binding.current_scaled() - 0.0).abs() < 1e-9);
}

#[test]
fn detect_encoding_mode_distinguishes_twos_and_sign_magnitude() {
    let twos_samples = [1u8, 2, 1, 127, 126, 127, 1];
    let twos_res = detect_relative_encoding_mode(&twos_samples);
    assert!(twos_res.is_ok());
    let twos = twos_res.ok();
    assert_eq!(
        twos.map(|r| r.detected_mode),
        Some(RelativeEncodingMode::TwosComplement)
    );
    assert!(twos.map(|r| r.confidence_bps >= 8000).unwrap_or(false));

    let sm_samples = [1u8, 2, 65, 66, 1, 65];
    let sm_res = detect_relative_encoding_mode(&sm_samples);
    assert!(sm_res.is_ok());
    assert_eq!(
        sm_res.ok().map(|r| r.detected_mode),
        Some(RelativeEncodingMode::SignMagnitude)
    );

    let short_err = detect_relative_encoding_mode(&[1, 2]);
    assert!(matches!(
        short_err,
        Err(EncoderMapError::InvalidLearnSamples { .. })
    ));
}

#[test]
fn registry_conflict_checksum_and_summary() {
    let mut registry = EncoderMapRegistry::new();
    let b1 = match EncoderBinding::new(
        "macro_1",
        0,
        10,
        DecoderPolicy::default(),
        AccelerationCurveConfig::default(),
        default_target("macro.1"),
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化绑定 b1 失败：{err}");
            return;
        }
    };
    let b2_dup_cc = match EncoderBinding::new(
        "macro_2",
        0,
        10,
        DecoderPolicy::default(),
        AccelerationCurveConfig::default(),
        default_target("macro.2"),
    ) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化绑定 b2 失败：{err}");
            return;
        }
    };
    assert!(registry.register(b1).is_ok());
    assert!(matches!(
        registry.register(b2_dup_cc),
        Err(EncoderMapError::DuplicateCcBinding { channel: 0, cc: 10 })
    ));

    let checksum_before = registry.state_checksum();
    assert!(registry.verify_checksum(checksum_before).is_ok());

    let ev = registry.handle_cc_event(0, 10, 2, 100, ModifierKeyState::None);
    assert!(ev.is_ok());
    assert!(registry.verify_checksum(checksum_before).is_err());

    let summary = registry.render_summary_zh();
    assert!(summary.contains("MIDI 相对编码器映射表"));
    assert!(summary.contains("二进制补码"));
}
