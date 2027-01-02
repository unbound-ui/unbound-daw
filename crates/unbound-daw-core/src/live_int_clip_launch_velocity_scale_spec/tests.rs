use std::collections::BTreeMap;

use super::{
    ClipLaunchVelocitySpec, LaunchDecisionReason, VelocityCurveMode, VelocityScaleError,
    VelocityScaleRegistry, gain_to_db,
};

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

#[test]
fn linear_curve_scales_full_range() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec::default_linear();
    let zero = spec.evaluate(0)?;
    assert!(zero.muted);
    assert_eq!(zero.reason, LaunchDecisionReason::MutedByZeroVelocity);
    assert!(approx_eq(zero.effective_gain, 0.0, 1e-9));
    assert_eq!(zero.gain_db, None);

    let mid = spec.evaluate(64)?;
    assert!(!mid.muted);
    assert_eq!(mid.reason, LaunchDecisionReason::Triggered);
    assert!(approx_eq(mid.effective_gain, 64.0 / 127.0, 1e-9));
    assert!(mid.gain_db.is_some());

    let max = spec.evaluate(127)?;
    assert!(!max.muted);
    assert!(approx_eq(max.effective_gain, 1.0, 1e-9));
    let max_db = match max.gain_db {
        Some(value) => value,
        None => 1.0,
    };
    assert!(approx_eq(max_db, 0.0, 1e-9));
    Ok(())
}

#[test]
fn exponential_curve_matches_power() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec::default_exponential(2.0)?;
    let mid = spec.evaluate(64)?;
    let target_gain = (64.0_f64 / 127.0_f64).powf(2.0);
    assert!(approx_eq(mid.effective_gain, target_gain, 1e-9));
    assert!(mid.effective_gain < 64.0 / 127.0);
    Ok(())
}

#[test]
fn soft_exponential_boosts_low_velocity() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec::default_exponential(0.5)?;
    let low = spec.evaluate(32)?;
    let target_gain = (32.0_f64 / 127.0_f64).sqrt();
    assert!(approx_eq(low.effective_gain, target_gain, 1e-9));
    assert!(low.effective_gain > 32.0 / 127.0);
    Ok(())
}

#[test]
fn sensitivity_blends_with_unity_gain() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 0.5,
        mute_threshold: 0,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    let out = spec.evaluate(1)?;
    let target_gain = 0.5 + 0.5 * (1.0 / 127.0);
    assert!(approx_eq(out.effective_gain, target_gain, 1e-9));

    let zero_sens = ClipLaunchVelocitySpec {
        sensitivity: 0.0,
        ..spec
    };
    let full = zero_sens.evaluate(10)?;
    assert!(approx_eq(full.effective_gain, 1.0, 1e-9));
    Ok(())
}

#[test]
fn mute_threshold_mutes_and_remaps_above() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 1.0,
        mute_threshold: 27,
        min_gain: 0.0,
        max_gain: 1.0,
    };

    let at_threshold = spec.evaluate(27)?;
    assert!(at_threshold.muted);
    assert_eq!(at_threshold.reason, LaunchDecisionReason::MutedByThreshold);
    assert_eq!(at_threshold.gain_db, None);

    let below_threshold = spec.evaluate(12)?;
    assert!(below_threshold.muted);
    assert_eq!(
        below_threshold.reason,
        LaunchDecisionReason::MutedByThreshold
    );

    let above_mid = spec.evaluate(77)?;
    assert!(!above_mid.muted);
    assert!(approx_eq(above_mid.effective_gain, 0.5, 1e-9));

    let max = spec.evaluate(127)?;
    assert!(approx_eq(max.effective_gain, 1.0, 1e-9));
    Ok(())
}

#[test]
fn max_threshold_mutes_all_velocities() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 1.0,
        mute_threshold: 127,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    let out = spec.evaluate(127)?;
    assert!(out.muted);
    assert_eq!(out.reason, LaunchDecisionReason::MutedByThreshold);
    Ok(())
}

#[test]
fn fixed_gain_ignores_sensitivity_above_threshold() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec::with_fixed_gain(0.75, 10)?;
    let muted = spec.evaluate(10)?;
    assert!(muted.muted);

    let low = spec.evaluate(11)?;
    let high = spec.evaluate(127)?;
    assert!(approx_eq(low.effective_gain, 0.75, 1e-9));
    assert!(approx_eq(high.effective_gain, 0.75, 1e-9));
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let bad_vel = ClipLaunchVelocitySpec::default_linear().evaluate(128);
    assert_eq!(
        bad_vel,
        Err(VelocityScaleError::InvalidVelocity { velocity: 128 })
    );
    if let Err(err) = bad_vel {
        assert!(err.to_string().contains("超出有效范围"));
    }

    let bad_exp = ClipLaunchVelocitySpec::default_exponential(0.1);
    assert!(matches!(
        bad_exp,
        Err(VelocityScaleError::InvalidExponent { .. })
    ));
    if let Err(err) = bad_exp {
        assert!(err.to_string().contains("指数系数"));
    }

    let bad_nan = ClipLaunchVelocitySpec::default_exponential(f64::NAN);
    assert!(matches!(
        bad_nan,
        Err(VelocityScaleError::InvalidExponent { .. })
    ));

    let bad_sens = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 1.5,
        mute_threshold: 0,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    assert!(matches!(
        bad_sens.validate(),
        Err(VelocityScaleError::InvalidSensitivity { .. })
    ));

    let bad_range = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 1.0,
        mute_threshold: 0,
        min_gain: 0.8,
        max_gain: 0.2,
    };
    assert!(matches!(
        bad_range.validate(),
        Err(VelocityScaleError::InvalidGainRange { .. })
    ));

    let bad_thresh = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Linear,
        sensitivity: 1.0,
        mute_threshold: 200,
        min_gain: 0.0,
        max_gain: 1.0,
    };
    assert!(matches!(
        bad_thresh.validate(),
        Err(VelocityScaleError::InvalidMuteThreshold { threshold: 200 })
    ));
}

#[test]
fn lookup_table_is_monotonic() -> Result<(), VelocityScaleError> {
    let spec = ClipLaunchVelocitySpec::default_exponential(1.8)?;
    let table = spec.build_lookup_table()?;
    assert_eq!(table.len(), 128);
    assert!(approx_eq(table[0], 0.0, 1e-9));
    assert!(approx_eq(table[127], 1.0, 1e-9));
    for window in table.windows(2) {
        assert!(window[0] <= window[1]);
    }
    Ok(())
}

#[test]
fn batch_and_scene_registry_evaluate_cleanly() -> Result<(), VelocityScaleError> {
    let linear = ClipLaunchVelocitySpec::default_linear();
    assert_eq!(
        linear.evaluate_batch(&[]),
        Err(VelocityScaleError::EmptyBatch)
    );
    let batch = linear.evaluate_batch(&[0, 64, 127])?;
    assert_eq!(batch.len(), 3);
    assert!(batch[0].muted);
    assert!(!batch[1].muted);
    assert!(!batch[2].muted);

    let mut registry = VelocityScaleRegistry::new();
    registry.register(1, linear)?;
    let dup = registry.register(1, linear);
    assert_eq!(dup, Err(VelocityScaleError::DuplicateSlot { slot_id: 1 }));

    let gated = ClipLaunchVelocitySpec {
        curve_mode: VelocityCurveMode::Exponential { exponent: 2.0 },
        sensitivity: 1.0,
        mute_threshold: 20,
        min_gain: 0.1,
        max_gain: 0.9,
    };
    registry.register(2, gated)?;
    registry.validate_all()?;
    assert_eq!(registry.slot_ids().len(), 2);

    let mut triggers = BTreeMap::new();
    triggers.insert(1, 100);
    triggers.insert(2, 15);
    let report = registry.evaluate_scene_triggers(&triggers)?;
    assert_eq!(report.total_slots, 2);
    assert_eq!(report.triggered_count, 1);
    assert_eq!(report.muted_count, 1);
    assert!(report.active_slots.contains(&1));
    assert!(report.muted_slots.contains(&2));
    assert_eq!(
        registry.evaluate_slot(99, 64),
        Err(VelocityScaleError::SlotNotFound { slot_id: 99 })
    );
    assert_eq!(gain_to_db(0.0), None);
    let unity_db = match gain_to_db(1.0) {
        Some(value) => value,
        None => -1.0,
    };
    assert!(approx_eq(unity_db, 0.0, 1e-9));
    Ok(())
}
