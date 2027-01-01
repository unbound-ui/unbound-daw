use super::*;

fn make_binding(
    target: ParamTargetId,
    label: &str,
    min_value: f64,
    max_value: f64,
    direction: MappingDirection,
    curve: CurveShape,
    priority: u16,
) -> TargetBinding {
    TargetBinding {
        target,
        label: String::from(label),
        range: RangeBounds {
            min_value,
            max_value,
        },
        direction,
        curve,
        enabled: true,
        priority,
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn fanout_forward_and_reverse_mapping() {
    let mut bank = MacroRangeMapBank::new(ClampPolicy::Clamp, ConflictPolicy::RejectDuplicate);
    let knob = MacroKnobId(1);
    assert!(
        bank.register_knob(knob, String::from("主音色宏"), 0.5)
            .is_ok()
    );

    let cutoff = ParamTargetId::new(1, 0, 10);
    let resonance = ParamTargetId::new(1, 0, 11);
    let wet = ParamTargetId::new(2, 1, 5);

    assert!(
        bank.bind_target(
            knob,
            make_binding(
                cutoff,
                "滤波截止频率",
                200.0,
                12_000.0,
                MappingDirection::Forward,
                CurveShape::Linear,
                1,
            ),
        )
        .is_ok()
    );
    assert!(
        bank.bind_target(
            knob,
            make_binding(
                resonance,
                "共振反向补偿",
                0.1,
                0.9,
                MappingDirection::Reverse,
                CurveShape::Linear,
                1,
            ),
        )
        .is_ok()
    );
    let mut disabled = make_binding(
        wet,
        "禁用湿声",
        0.0,
        1.0,
        MappingDirection::Forward,
        CurveShape::Linear,
        1,
    );
    disabled.enabled = false;
    assert!(bank.bind_target(knob, disabled).is_ok());

    let outputs = bank.evaluate_knob(knob, 0.25);
    assert!(outputs.is_ok());
    let items = outputs.unwrap_or_default();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].target, cutoff);
    assert!(approx_eq(items[0].mapped_value, 3150.0, 1e-6));
    assert_eq!(items[1].target, resonance);
    assert!(approx_eq(items[1].mapped_value, 0.7, 1e-6));
}

#[test]
fn curve_bias_monotonic_and_roundtrip() {
    let curves = [
        CurveShape::Linear,
        CurveShape::Exponential { bias: 0.6 },
        CurveShape::Exponential { bias: -0.5 },
        CurveShape::Logarithmic { bias: 0.7 },
        CurveShape::Logarithmic { bias: -0.7 },
        CurveShape::SCurve { bias: 0.8 },
        CurveShape::SCurve { bias: -0.6 },
    ];

    for curve in curves {
        let mut prev = -1.0;
        for step in 0..=20 {
            let t = f64::from(step) / 20.0;
            let y_res = eval_curve(curve, t);
            assert!(y_res.is_ok());
            let y = y_res.unwrap_or_default();
            assert!(y >= prev - 1e-12);
            prev = y;

            let inv_res = invert_curve(curve, y);
            assert!(inv_res.is_ok());
            let back = inv_res.unwrap_or_default();
            assert!(approx_eq(back, t, 1e-6));
        }
        assert!(approx_eq(eval_curve(curve, 0.0).unwrap_or(1.0), 0.0, 1e-9));
        assert!(approx_eq(eval_curve(curve, 1.0).unwrap_or(0.0), 1.0, 1e-9));
    }

    let stepped = CurveShape::Stepped { steps: 5 };
    assert!(approx_eq(
        eval_curve(stepped, 0.0).unwrap_or(-1.0),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        eval_curve(stepped, 0.24).unwrap_or(-1.0),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        eval_curve(stepped, 0.25).unwrap_or(-1.0),
        0.25,
        1e-9
    ));
    assert!(approx_eq(
        eval_curve(stepped, 0.99).unwrap_or(-1.0),
        0.75,
        1e-9
    ));
    assert!(approx_eq(
        eval_curve(stepped, 1.0).unwrap_or(-1.0),
        1.0,
        1e-9
    ));
}

#[test]
fn clamp_and_strict_policies() {
    let mut clamped_bank = MacroRangeMapBank::new(ClampPolicy::Clamp, ConflictPolicy::KeepFirst);
    let knob = MacroKnobId(2);
    let target = ParamTargetId::new(0, 0, 1);
    assert!(
        clamped_bank
            .register_knob(knob, String::from("钳位宏"), 1.5)
            .is_ok()
    );
    assert!(
        clamped_bank
            .bind_target(
                knob,
                make_binding(
                    target,
                    "增益",
                    -24.0,
                    6.0,
                    MappingDirection::Forward,
                    CurveShape::Linear,
                    0,
                ),
            )
            .is_ok()
    );

    let low = clamped_bank.evaluate_knob(knob, -0.4).unwrap_or_default();
    assert_eq!(low.len(), 1);
    assert!(low[0].input_clamped);
    assert!(approx_eq(low[0].raw_normalized, 0.0, 1e-9));
    assert!(approx_eq(low[0].mapped_value, -24.0, 1e-9));

    let high = clamped_bank.evaluate_knob(knob, 2.2).unwrap_or_default();
    assert!(high[0].input_clamped);
    assert!(approx_eq(high[0].mapped_value, 6.0, 1e-9));

    let mut strict_bank =
        MacroRangeMapBank::new(ClampPolicy::Strict, ConflictPolicy::RejectDuplicate);
    assert!(
        strict_bank
            .register_knob(knob, String::from("严格宏"), 0.5)
            .is_ok()
    );
    let err = strict_bank.evaluate_knob(knob, 1.1);
    assert!(matches!(
        err,
        Err(MacroMapError::KnobValueOutOfRange { .. })
    ));
    let nan_err = strict_bank.evaluate_knob(knob, f64::NAN);
    assert!(matches!(
        nan_err,
        Err(MacroMapError::InvalidKnobValue { .. })
    ));
}

#[test]
fn conflict_deduplication_policies() {
    let target = ParamTargetId::new(3, 2, 9);
    let k1 = MacroKnobId(1);
    let k2 = MacroKnobId(2);

    let mut reject_bank =
        MacroRangeMapBank::new(ClampPolicy::Clamp, ConflictPolicy::RejectDuplicate);
    assert!(
        reject_bank
            .register_knob(k1, String::from("宏一"), 0.0)
            .is_ok()
    );
    assert!(
        reject_bank
            .bind_target(
                k1,
                make_binding(
                    target,
                    "初始目标",
                    0.0,
                    1.0,
                    MappingDirection::Forward,
                    CurveShape::Linear,
                    1,
                ),
            )
            .is_ok()
    );
    let dup = reject_bank.bind_target(
        k1,
        make_binding(
            target,
            "重复目标",
            0.2,
            0.8,
            MappingDirection::Reverse,
            CurveShape::Linear,
            2,
        ),
    );
    assert!(matches!(dup, Err(MacroMapError::DuplicateTarget { .. })));

    let mut overwrite_bank =
        MacroRangeMapBank::new(ClampPolicy::Clamp, ConflictPolicy::OverwriteLast);
    assert!(
        overwrite_bank
            .register_knob(k1, String::from("宏一"), 0.5)
            .is_ok()
    );
    assert!(
        overwrite_bank
            .register_knob(k2, String::from("宏二"), 0.5)
            .is_ok()
    );
    assert!(
        overwrite_bank
            .bind_target(
                k1,
                make_binding(
                    target,
                    "低优先级",
                    0.0,
                    1.0,
                    MappingDirection::Forward,
                    CurveShape::Linear,
                    1,
                ),
            )
            .is_ok()
    );
    assert!(
        overwrite_bank
            .bind_target(
                k2,
                make_binding(
                    target,
                    "高优先级",
                    0.0,
                    10.0,
                    MappingDirection::Forward,
                    CurveShape::Linear,
                    5,
                ),
            )
            .is_ok()
    );
    assert_eq!(overwrite_bank.total_binding_count(), 2);

    let report = overwrite_bank.deduplicate_targets(ConflictPolicy::KeepFirst);
    assert!(report.is_ok());
    let summary = report.unwrap_or(DeduplicationReport {
        kept_count: 0,
        removed_count: 0,
        removed_targets: Vec::new(),
    });
    assert_eq!(summary.kept_count, 1);
    assert_eq!(summary.removed_count, 1);
    assert_eq!(summary.removed_targets, vec![target]);
    assert_eq!(overwrite_bank.knob(k1).map(|k| k.bindings.len()), Some(0));
    assert_eq!(overwrite_bank.knob(k2).map(|k| k.bindings.len()), Some(1));
}

#[test]
fn inverse_evaluation_and_digest_determinism() {
    let mut bank_a = MacroRangeMapBank::new(ClampPolicy::Strict, ConflictPolicy::RejectDuplicate);
    let mut bank_b = MacroRangeMapBank::new(ClampPolicy::Strict, ConflictPolicy::RejectDuplicate);
    let knob = MacroKnobId(7);
    let t1 = ParamTargetId::new(1, 0, 100);
    let t2 = ParamTargetId::new(1, 0, 50);

    assert!(
        bank_a
            .register_knob(knob, String::from("动态宏"), 0.5)
            .is_ok()
    );
    assert!(
        bank_b
            .register_knob(knob, String::from("动态宏"), 0.5)
            .is_ok()
    );

    let b1 = make_binding(
        t1,
        "混响衰减",
        0.5,
        8.5,
        MappingDirection::Reverse,
        CurveShape::SCurve { bias: 0.4 },
        2,
    );
    let b2 = make_binding(
        t2,
        "预延迟",
        0.0,
        120.0,
        MappingDirection::Forward,
        CurveShape::Exponential { bias: 0.5 },
        1,
    );

    assert!(bank_a.bind_target(knob, b1.clone()).is_ok());
    assert!(bank_a.bind_target(knob, b2.clone()).is_ok());
    assert!(bank_b.bind_target(knob, b2).is_ok());
    assert!(bank_b.bind_target(knob, b1).is_ok());

    assert_eq!(bank_a.deterministic_digest(), bank_b.deterministic_digest());

    let forward = bank_a.evaluate_knob(knob, 0.32).unwrap_or_default();
    let rev_value = forward
        .iter()
        .find(|item| item.target == t1)
        .map(|item| item.mapped_value)
        .unwrap_or_default();
    let back_knob = bank_a.inverse_evaluate_single(knob, t1, rev_value);
    assert!(back_knob.is_ok());
    assert!(approx_eq(back_knob.unwrap_or_default(), 0.32, 1e-6));

    let oob = bank_a.inverse_evaluate_single(knob, t1, 99.0);
    assert!(matches!(
        oob,
        Err(MacroMapError::TargetValueOutOfRange { .. })
    ));
}

#[test]
fn validation_errors_are_chinese() {
    let cases = [
        MacroMapError::EmptyLabel,
        MacroMapError::LabelTooLong {
            len: 200,
            limit: 128,
        },
        MacroMapError::InvalidKnobValue { value: f64::NAN },
        MacroMapError::KnobValueOutOfRange { value: 1.5 },
        MacroMapError::InvalidRangeBounds {
            min_value: 5.0,
            max_value: 1.0,
        },
        MacroMapError::InvalidCurveBias { bias: 1.2 },
        MacroMapError::InvalidStepCount {
            steps: 1,
            min: 2,
            max: 4096,
        },
        MacroMapError::InvalidTargetValue {
            value: f64::INFINITY,
        },
        MacroMapError::TargetValueOutOfRange {
            value: 2.0,
            min_value: 0.0,
            max_value: 1.0,
        },
        MacroMapError::KnobNotFound {
            knob_id: MacroKnobId(9),
        },
        MacroMapError::DuplicateKnob {
            knob_id: MacroKnobId(1),
        },
        MacroMapError::TooManyKnobs { limit: 64 },
        MacroMapError::TooManyBindings {
            knob_id: MacroKnobId(1),
            limit: 64,
        },
        MacroMapError::DuplicateTarget {
            knob_id: MacroKnobId(1),
            target: ParamTargetId::new(1, 2, 3),
        },
        MacroMapError::TargetNotFound {
            knob_id: MacroKnobId(1),
            target: ParamTargetId::new(1, 2, 3),
        },
        MacroMapError::CollapsedRange {
            knob_id: MacroKnobId(1),
            target: ParamTargetId::new(1, 2, 3),
        },
        MacroMapError::DisabledBinding {
            knob_id: MacroKnobId(1),
            target: ParamTargetId::new(1, 2, 3),
        },
    ];

    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
