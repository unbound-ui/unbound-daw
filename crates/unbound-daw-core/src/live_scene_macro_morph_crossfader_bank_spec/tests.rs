use super::{
    CrossfaderSlot, MacroAssignmentPolicy, MacroParamSpec, MacroScaleMode, MorphBankError,
    MorphCurve, MorphPlaybackState, MorphSyncMode, SceneMacroMorphBank, beat_duration_to_ms,
    samples_to_ms,
};
use std::collections::{BTreeMap, BTreeSet};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn make_linear_macro(
    macro_id: u32,
    name: &str,
    min: f64,
    max: f64,
    default: f64,
) -> MacroParamSpec {
    MacroParamSpec {
        macro_id,
        name: name.to_string(),
        unit: "%".to_string(),
        min_value: min,
        max_value: max,
        default_value: default,
        scale_mode: MacroScaleMode::Linear,
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: None,
    }
}

fn build_demo_bank() -> Result<SceneMacroMorphBank, MorphBankError> {
    let mut bank = SceneMacroMorphBank::new(1, "主舞台 A/B 推子组")?;
    bank.register_macro(MacroParamSpec {
        macro_id: 10,
        name: "主滤波器截止频率".to_string(),
        unit: "Hz".to_string(),
        min_value: 100.0,
        max_value: 10_000.0,
        default_value: 1_000.0,
        scale_mode: MacroScaleMode::Logarithmic,
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: None,
    })?;
    bank.register_macro(make_linear_macro(20, "混响干湿比", 0.0, 100.0, 20.0))?;
    bank.register_macro(MacroParamSpec {
        macro_id: 30,
        name: "谐波驱动档位".to_string(),
        unit: "档".to_string(),
        min_value: 0.0,
        max_value: 4.0,
        default_value: 1.0,
        scale_mode: MacroScaleMode::Stepped { steps: 5 },
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: None,
    })?;

    let mut scene_a = BTreeMap::new();
    scene_a.insert(10, 100.0);
    scene_a.insert(20, 10.0);
    scene_a.insert(30, 0.0);

    let mut scene_b = BTreeMap::new();
    scene_b.insert(10, 10_000.0);
    scene_b.insert(20, 90.0);
    scene_b.insert(30, 4.0);

    bank.capture_scene(1, "主歌铺底", &scene_a, None, BTreeSet::new())?;
    bank.capture_scene(2, "副歌爆发", &scene_b, None, BTreeSet::new())?;
    bank.assign_slot(CrossfaderSlot::SceneA, 1)?;
    bank.assign_slot(CrossfaderSlot::SceneB, 2)?;
    bank.set_curve(MorphCurve::Linear);
    Ok(bank)
}

#[test]
fn register_macro_and_validation_rejects_invalid_inputs() {
    let mut bank = match SceneMacroMorphBank::new(1, "校验测试组") {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let empty_name = make_linear_macro(1, "   ", 0.0, 1.0, 0.5);
    assert_eq!(
        bank.register_macro(empty_name),
        Err(MorphBankError::EmptyMacroName)
    );

    let bad_range = make_linear_macro(2, "范围错误", 10.0, 5.0, 7.0);
    assert!(matches!(
        bank.register_macro(bad_range),
        Err(MorphBankError::InvalidRange { .. })
    ));

    let bad_log = MacroParamSpec {
        macro_id: 3,
        name: "非法对数".to_string(),
        unit: "Hz".to_string(),
        min_value: 0.0,
        max_value: 1000.0,
        default_value: 100.0,
        scale_mode: MacroScaleMode::Logarithmic,
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: None,
    };
    assert!(matches!(
        bank.register_macro(bad_log),
        Err(MorphBankError::InvalidRange { .. })
    ));

    let bad_steps = MacroParamSpec {
        macro_id: 4,
        name: "非法步进".to_string(),
        unit: "档".to_string(),
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        scale_mode: MacroScaleMode::Stepped { steps: 1 },
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: None,
    };
    assert_eq!(
        bank.register_macro(bad_steps),
        Err(MorphBankError::InvalidStepCount { steps: 1 })
    );
}

#[test]
fn crossfader_endpoints_match_scene_a_and_scene_b() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    let snap_a = bank.set_crossfader_position(0.0)?;
    assert!(approx_eq(snap_a.values[&10].raw_value, 100.0, 1e-6));
    assert!(approx_eq(snap_a.values[&20].raw_value, 10.0, 1e-6));
    assert!(approx_eq(snap_a.values[&30].raw_value, 0.0, 1e-6));

    let snap_b = bank.set_crossfader_position(1.0)?;
    assert!(approx_eq(snap_b.values[&10].raw_value, 10_000.0, 1e-6));
    assert!(approx_eq(snap_b.values[&20].raw_value, 90.0, 1e-6));
    assert!(approx_eq(snap_b.values[&30].raw_value, 4.0, 1e-6));
    Ok(())
}

#[test]
fn logarithmic_linear_and_stepped_interpolation_at_midpoint() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    let snap_mid = bank.set_crossfader_position(0.5)?;
    assert!(approx_eq(snap_mid.values[&10].raw_value, 1_000.0, 1e-4));
    assert!(approx_eq(snap_mid.values[&20].raw_value, 50.0, 1e-6));
    assert!(approx_eq(snap_mid.values[&30].raw_value, 2.0, 1e-6));
    Ok(())
}

#[test]
fn morph_curves_are_bounded_and_monotonic() {
    let curves = [
        MorphCurve::Linear,
        MorphCurve::SmoothStep,
        MorphCurve::EqualPower,
        MorphCurve::ExponentialIn,
        MorphCurve::ExponentialOut,
        MorphCurve::SCurve,
    ];
    for curve in curves {
        assert!(approx_eq(curve.evaluate(0.0), 0.0, 1e-9));
        assert!(approx_eq(curve.evaluate(1.0), 1.0, 1e-9));
        let mut prev = -0.1;
        for step in 0..=20 {
            let t = step as f64 / 20.0;
            let val = curve.evaluate(t);
            assert!(val >= prev - 1e-12);
            assert!((0.0..=1.0).contains(&val));
            prev = val;
        }
    }
    assert!(approx_eq(
        MorphCurve::EqualPower.evaluate(0.5),
        core::f64::consts::FRAC_1_SQRT_2,
        1e-9
    ));
}

#[test]
fn macro_policies_instant_snap_and_locked_ignore() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    bank.set_macro_policy(20, MacroAssignmentPolicy::InstantSnap)?;
    bank.set_macro_policy(30, MacroAssignmentPolicy::LockedIgnore)?;

    let before_mid = bank.set_crossfader_position(0.49)?;
    assert!(approx_eq(before_mid.values[&20].raw_value, 10.0, 1e-6));
    assert!(approx_eq(before_mid.values[&30].raw_value, 1.0, 1e-6));

    let after_mid = bank.set_crossfader_position(0.5)?;
    assert!(approx_eq(after_mid.values[&20].raw_value, 90.0, 1e-6));
    assert!(approx_eq(after_mid.values[&30].raw_value, 1.0, 1e-6));
    Ok(())
}

#[test]
fn timed_morph_transition_lifecycle_pause_resume_complete() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    let plan = bank.start_morph(
        1.0,
        MorphSyncMode::FreeTimeMs(1000.0),
        120.0,
        Some(MorphCurve::Linear),
    )?;
    assert_eq!(plan.state, MorphPlaybackState::Morphing);

    let mid = bank.advance_morph_ms(500.0)?;
    assert!(approx_eq(mid.position, 0.5, 1e-6));
    assert_eq!(mid.playback_state, MorphPlaybackState::Morphing);

    bank.pause_morph()?;
    let paused = bank.advance_morph_ms(300.0)?;
    assert!(approx_eq(paused.position, 0.5, 1e-6));
    assert_eq!(paused.playback_state, MorphPlaybackState::Paused);

    bank.resume_morph()?;
    let done = bank.advance_morph_ms(600.0)?;
    assert!(approx_eq(done.position, 1.0, 1e-6));
    assert_eq!(done.playback_state, MorphPlaybackState::Completed);
    Ok(())
}

#[test]
fn beat_quantized_morph_duration_and_sample_conversion() -> Result<(), MorphBankError> {
    let ms = beat_duration_to_ms(4.0, 120.0)?;
    assert!(approx_eq(ms, 2000.0, 1e-9));
    let sample_ms = samples_to_ms(48_000, 48_000)?;
    assert!(approx_eq(sample_ms, 1000.0, 1e-9));

    let mut bank = build_demo_bank()?;
    let plan = bank.start_morph(
        1.0,
        MorphSyncMode::BeatQuantized { beats: 2.0 },
        120.0,
        Some(MorphCurve::Linear),
    )?;
    assert!(approx_eq(plan.duration_ms, 1000.0, 1e-9));
    let snap = bank.advance_morph_ms(250.0)?;
    assert!(approx_eq(snap.position, 0.25, 1e-6));
    Ok(())
}

#[test]
fn slew_rate_limiter_clamps_fast_jumps_and_reports_flag() -> Result<(), MorphBankError> {
    let mut bank = SceneMacroMorphBank::new(2, "斜率限制测试")?;
    bank.register_macro(MacroParamSpec {
        macro_id: 1,
        name: "主音量推子".to_string(),
        unit: "%".to_string(),
        min_value: 0.0,
        max_value: 100.0,
        default_value: 0.0,
        scale_mode: MacroScaleMode::Linear,
        policy: MacroAssignmentPolicy::Morphable,
        curve_override: None,
        max_slew_per_sec: Some(20.0),
    })?;
    let mut a = BTreeMap::new();
    a.insert(1, 0.0);
    let mut b = BTreeMap::new();
    b.insert(1, 100.0);
    bank.capture_scene(1, "静音", &a, None, BTreeSet::new())?;
    bank.capture_scene(2, "满量程", &b, None, BTreeSet::new())?;
    bank.assign_slot(CrossfaderSlot::SceneA, 1)?;
    bank.assign_slot(CrossfaderSlot::SceneB, 2)?;

    bank.set_crossfader_position(1.0)?;
    bank.last_outputs.insert(1, 0.0);
    let snap = bank.evaluate_with_slew(500.0)?;
    assert!(snap.values[&1].slew_limited);
    assert!(approx_eq(snap.values[&1].raw_value, 10.0, 1e-6));
    assert!(snap.diagnostic_zh.contains("斜率限制"));
    Ok(())
}

#[test]
fn swap_slots_inverts_position_and_updates_diff() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    let diff_before = bank.compute_diff_between_slots()?;
    assert!(approx_eq(diff_before[&20], 80.0, 1e-6));

    bank.set_crossfader_position(0.25)?;
    bank.swap_slots()?;
    assert!(approx_eq(bank.assignment().position, 0.75, 1e-6));
    let diff_after = bank.compute_diff_between_slots()?;
    assert!(approx_eq(diff_after[&20], -80.0, 1e-6));
    Ok(())
}

#[test]
fn invalid_operations_and_audit_report_return_chinese_messages() -> Result<(), MorphBankError> {
    let mut bank = build_demo_bank()?;
    let err_same = bank.assign_slot(CrossfaderSlot::SceneB, 1);
    assert_eq!(err_same, Err(MorphBankError::SameSceneSlot { scene_id: 1 }));
    assert!(
        err_same
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
            .contains("不能同时分配")
    );

    let err_pos = bank.set_crossfader_position(1.5);
    assert!(matches!(
        err_pos,
        Err(MorphBankError::InvalidCrossfaderPosition { .. })
    ));

    let err_nan = bank.set_crossfader_position(f64::NAN);
    assert!(matches!(
        err_nan,
        Err(MorphBankError::InvalidCrossfaderPosition { .. })
    ));

    let report = bank.format_status_report_zh();
    assert!(report.contains("变形推子库"));
    assert!(report.contains("主歌铺底"));
    assert!(report.contains("副歌爆发"));
    assert!(bank.audit_log().is_empty());
    bank.set_crossfader_position(0.4)?;
    assert_eq!(bank.audit_log().len(), 1);
    Ok(())
}
