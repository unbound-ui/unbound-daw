use super::{
    DiscreteFlipPolicy, MacroParamId, MacroParamSpec, MacroParamValue, MacroSnapshot,
    MacroSnapshotBank, MorphChannelOutcome, MorphConfig, MorphCurve, MorphError, SnapshotId,
};
use std::collections::BTreeMap;

fn make_bank() -> Result<MacroSnapshotBank, MorphError> {
    let mut bank = MacroSnapshotBank::new(MorphConfig::default())?;
    bank.register_param(MacroParamSpec {
        id: MacroParamId(1),
        name: String::from("截止频率"),
        min_value: Some(0.0),
        max_value: Some(1.0),
        curve_override: None,
        flip_policy: DiscreteFlipPolicy::Midpoint,
        locked: false,
    })?;
    bank.register_param(MacroParamSpec {
        id: MacroParamId(2),
        name: String::from("滤波器模式"),
        min_value: None,
        max_value: None,
        curve_override: None,
        flip_policy: DiscreteFlipPolicy::Midpoint,
        locked: false,
    })?;
    bank.register_param(MacroParamSpec {
        id: MacroParamId(3),
        name: String::from("旁通开关"),
        min_value: None,
        max_value: None,
        curve_override: None,
        flip_policy: DiscreteFlipPolicy::Midpoint,
        locked: false,
    })?;
    bank.register_param(MacroParamSpec {
        id: MacroParamId(4),
        name: String::from("锁定增益"),
        min_value: Some(0.0),
        max_value: Some(2.0),
        curve_override: None,
        flip_policy: DiscreteFlipPolicy::Midpoint,
        locked: true,
    })?;

    let mut values_a = BTreeMap::new();
    values_a.insert(MacroParamId(1), MacroParamValue::Continuous(0.2));
    values_a.insert(MacroParamId(2), MacroParamValue::Discrete(0));
    values_a.insert(MacroParamId(3), MacroParamValue::Toggle(false));
    values_a.insert(MacroParamId(4), MacroParamValue::Continuous(0.5));
    bank.add_snapshot(MacroSnapshot {
        id: SnapshotId(10),
        name: String::from("快照A"),
        values: values_a,
    })?;

    let mut values_b = BTreeMap::new();
    values_b.insert(MacroParamId(1), MacroParamValue::Continuous(1.0));
    values_b.insert(MacroParamId(2), MacroParamValue::Discrete(3));
    values_b.insert(MacroParamId(3), MacroParamValue::Toggle(true));
    values_b.insert(MacroParamId(4), MacroParamValue::Continuous(1.9));
    bank.add_snapshot(MacroSnapshot {
        id: SnapshotId(20),
        name: String::from("快照B"),
        values: values_b,
    })?;

    Ok(bank)
}

#[test]
fn test_ab_linear_interpolation_and_locked_exclusion() -> Result<(), MorphError> {
    let bank = make_bank()?;
    let mut current = BTreeMap::new();
    current.insert(MacroParamId(4), MacroParamValue::Continuous(1.25));

    let result = bank.morph_ab(SnapshotId(10), SnapshotId(20), 0.25, &current)?;
    assert_eq!(
        result.resolved_values.get(&MacroParamId(1)),
        Some(&MacroParamValue::Continuous(0.4))
    );
    assert_eq!(
        result.resolved_values.get(&MacroParamId(2)),
        Some(&MacroParamValue::Discrete(0))
    );
    assert_eq!(
        result.resolved_values.get(&MacroParamId(3)),
        Some(&MacroParamValue::Toggle(false))
    );
    assert_eq!(
        result.resolved_values.get(&MacroParamId(4)),
        Some(&MacroParamValue::Continuous(1.25))
    );
    assert!(result.excluded_locked_ids.contains(&MacroParamId(4)));
    assert!(bank.audit_locked_exclusions(&result, &current));
    Ok(())
}

#[test]
fn test_discrete_and_toggle_midpoint_flip() -> Result<(), MorphError> {
    let bank = make_bank()?;
    let current = BTreeMap::new();

    let below = bank.morph_ab(SnapshotId(10), SnapshotId(20), 0.499, &current)?;
    assert_eq!(
        below.resolved_values.get(&MacroParamId(2)),
        Some(&MacroParamValue::Discrete(0))
    );
    assert_eq!(
        below.resolved_values.get(&MacroParamId(3)),
        Some(&MacroParamValue::Toggle(false))
    );
    assert!(matches!(
        below.outcomes.get(&MacroParamId(2)),
        Some(MorphChannelOutcome::FlippedDiscrete {
            flipped_to_target: false,
            ..
        })
    ));

    let at_mid = bank.morph_ab(SnapshotId(10), SnapshotId(20), 0.5, &current)?;
    assert_eq!(
        at_mid.resolved_values.get(&MacroParamId(2)),
        Some(&MacroParamValue::Discrete(3))
    );
    assert_eq!(
        at_mid.resolved_values.get(&MacroParamId(3)),
        Some(&MacroParamValue::Toggle(true))
    );
    assert!(matches!(
        at_mid.outcomes.get(&MacroParamId(3)),
        Some(MorphChannelOutcome::FlippedDiscrete {
            flipped_to_target: true,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_morph_curves_and_custom_flip_policies() -> Result<(), MorphError> {
    assert!((MorphCurve::EaseIn.apply(0.5)? - 0.25).abs() < 1e-9);
    assert!((MorphCurve::EaseOut.apply(0.5)? - 0.75).abs() < 1e-9);
    assert!((MorphCurve::SmoothStep.apply(0.5)? - 0.5).abs() < 1e-9);
    let log_mid = MorphCurve::Logarithmic { strength: 9.0 }.apply(0.5)?;
    assert!(log_mid > 0.5 && log_mid < 1.0);

    assert!(!DiscreteFlipPolicy::HoldSource.should_flip(0.99)?);
    assert!(DiscreteFlipPolicy::HoldSource.should_flip(1.0)?);
    assert!(!DiscreteFlipPolicy::SnapTarget.should_flip(0.0)?);
    assert!(DiscreteFlipPolicy::SnapTarget.should_flip(0.001)?);
    assert!(!DiscreteFlipPolicy::Threshold(0.75).should_flip(0.74)?);
    assert!(DiscreteFlipPolicy::Threshold(0.75).should_flip(0.75)?);
    Ok(())
}

#[test]
fn test_sequence_multi_snapshot_morph() -> Result<(), MorphError> {
    let mut bank = make_bank()?;
    let mut values_c = BTreeMap::new();
    values_c.insert(MacroParamId(1), MacroParamValue::Continuous(0.6));
    values_c.insert(MacroParamId(2), MacroParamValue::Discrete(7));
    values_c.insert(MacroParamId(3), MacroParamValue::Toggle(false));
    values_c.insert(MacroParamId(4), MacroParamValue::Continuous(0.1));
    bank.add_snapshot(MacroSnapshot {
        id: SnapshotId(30),
        name: String::from("快照C"),
        values: values_c,
    })?;

    let mut current = BTreeMap::new();
    current.insert(MacroParamId(4), MacroParamValue::Continuous(0.88));
    let seq = [SnapshotId(10), SnapshotId(20), SnapshotId(30)];

    let r0 = bank.morph_sequence(&seq, 0.0, &current)?;
    assert_eq!(
        r0.resolved_values.get(&MacroParamId(1)),
        Some(&MacroParamValue::Continuous(0.2))
    );

    let r75 = bank.morph_sequence(&seq, 0.75, &current)?;
    let v = match r75.resolved_values.get(&MacroParamId(1)) {
        Some(MacroParamValue::Continuous(x)) => *x,
        _ => 0.0,
    };
    assert!((v - 0.8).abs() < 1e-9);
    assert_eq!(
        r75.resolved_values.get(&MacroParamId(2)),
        Some(&MacroParamValue::Discrete(7))
    );
    assert_eq!(
        r75.resolved_values.get(&MacroParamId(4)),
        Some(&MacroParamValue::Continuous(0.88))
    );
    assert!((r75.position - 0.75).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_multi_weighted_morph_and_dominant_discrete() -> Result<(), MorphError> {
    let mut bank = make_bank()?;
    let mut values_c = BTreeMap::new();
    values_c.insert(MacroParamId(1), MacroParamValue::Continuous(0.0));
    values_c.insert(MacroParamId(2), MacroParamValue::Discrete(9));
    values_c.insert(MacroParamId(3), MacroParamValue::Toggle(false));
    values_c.insert(MacroParamId(4), MacroParamValue::Continuous(0.0));
    bank.add_snapshot(MacroSnapshot {
        id: SnapshotId(30),
        name: String::from("快照C"),
        values: values_c,
    })?;

    let mut weights = BTreeMap::new();
    weights.insert(SnapshotId(10), 1.0);
    weights.insert(SnapshotId(20), 1.0);
    weights.insert(SnapshotId(30), 2.0);

    let mut current = BTreeMap::new();
    current.insert(MacroParamId(4), MacroParamValue::Continuous(1.7));

    let result = bank.morph_multi_weighted(&weights, &current)?;
    let v = match result.resolved_values.get(&MacroParamId(1)) {
        Some(MacroParamValue::Continuous(x)) => *x,
        _ => -1.0,
    };
    assert!((v - 0.3).abs() < 1e-9);
    assert_eq!(
        result.resolved_values.get(&MacroParamId(2)),
        Some(&MacroParamValue::Discrete(9))
    );
    assert_eq!(
        result.resolved_values.get(&MacroParamId(4)),
        Some(&MacroParamValue::Continuous(1.7))
    );
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_validation_holds() -> Result<(), MorphError> {
    let bank = make_bank()?;
    let current = BTreeMap::new();

    let err = bank.morph_ab(SnapshotId(10), SnapshotId(20), 1.5, &current);
    assert!(matches!(err, Err(MorphError::InvalidPosition { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("变形插值位置"));
    }

    let bad_curve = MorphCurve::Logarithmic { strength: 0.0 }.apply(0.5);
    assert!(matches!(
        bad_curve,
        Err(MorphError::InvalidCurveStrength { .. })
    ));

    let bad_threshold = DiscreteFlipPolicy::Threshold(1.2).validate();
    assert!(matches!(
        bad_threshold,
        Err(MorphError::InvalidThreshold { .. })
    ));

    let missing_snap = bank.morph_ab(SnapshotId(10), SnapshotId(999), 0.5, &current);
    assert!(matches!(
        missing_snap,
        Err(MorphError::SnapshotNotFound { .. })
    ));
    Ok(())
}
