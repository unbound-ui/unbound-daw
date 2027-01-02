use super::DivergencePanLaw;
use super::DivergenceProfileRegistry;
use super::DivergenceSpecError;
use super::DivergenceSpreadMode;
use super::DivergenceSpreadProfile;
use super::LcrDivergenceParams;
use super::LcrGainVector;
use super::PanChannelRole;
use super::build_default_lcr_profiles;
use super::compute_center_spread_ratio;
use super::compute_lcr_gains;
use super::db_to_linear;
use super::fnv1a_64_gains;
use super::sweep_pan_energy_drift;
use super::validate_params;

fn assert_ok<T, E: core::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但收到错误: {:?}", err);
            loop {}
        }
    }
}

#[test]
fn constant_power_energy_is_conserved_across_pan_sweep() {
    let base = LcrDivergenceParams {
        pan: 0.0,
        divergence: 0.45,
        width: 0.6,
        center_trim_db: -1.0,
        pan_law: DivergencePanLaw::ConstantPower,
        spread_mode: DivergenceSpreadMode::EnergyMatched,
    };
    let max_drift = assert_ok(sweep_pan_energy_drift(&base, 41, 1e-9));
    assert!(max_drift <= 1e-9);
}

#[test]
fn hard_left_and_hard_right_are_symmetric() {
    let left_params = LcrDivergenceParams {
        pan: -1.0,
        divergence: 0.35,
        width: 0.4,
        center_trim_db: 0.0,
        pan_law: DivergencePanLaw::ConstantPower,
        spread_mode: DivergenceSpreadMode::ClassicLcr,
    };
    let right_params = LcrDivergenceParams {
        pan: 1.0,
        ..left_params
    };
    let left_eval = assert_ok(compute_lcr_gains(&left_params, 1e-9));
    let right_eval = assert_ok(compute_lcr_gains(&right_params, 1e-9));
    assert!((left_eval.gains.left - right_eval.gains.right).abs() < 1e-12);
    assert!((left_eval.gains.right - right_eval.gains.left).abs() < 1e-12);
    assert!(left_eval.gains.center < 1e-12);
    assert!(right_eval.gains.center < 1e-12);
}

#[test]
fn higher_divergence_reduces_center_concentration() {
    let focused = LcrDivergenceParams {
        pan: 0.0,
        divergence: 0.0,
        width: 0.3,
        center_trim_db: 0.0,
        pan_law: DivergencePanLaw::ConstantPower,
        spread_mode: DivergenceSpreadMode::ClassicLcr,
    };
    let diffused = LcrDivergenceParams {
        divergence: 1.0,
        ..focused
    };
    let eval_focused = assert_ok(compute_lcr_gains(&focused, 1e-9));
    let eval_diffused = assert_ok(compute_lcr_gains(&diffused, 1e-9));
    assert!(eval_focused.center_leak_ratio > eval_diffused.center_leak_ratio);
    assert!(eval_diffused.effective_width >= eval_focused.effective_width);
}

#[test]
fn linear_pan_law_normalizes_amplitude_sum() {
    let params = LcrDivergenceParams {
        pan: 0.25,
        divergence: 0.6,
        width: 0.5,
        center_trim_db: 0.0,
        pan_law: DivergencePanLaw::Linear,
        spread_mode: DivergenceSpreadMode::WidthFocused,
    };
    let eval = assert_ok(compute_lcr_gains(&params, 1e-6));
    assert!((eval.gains.amplitude_sum() - 1.0).abs() < 1e-12);
    assert!(eval.gains.is_finite());
}

#[test]
fn validation_rejects_nan_and_out_of_range_inputs() {
    let mut bad = LcrDivergenceParams::centered_default();
    bad.pan = f64::NAN;
    assert!(matches!(
        validate_params(&bad),
        Err(DivergenceSpecError::NonFiniteInput { field: "pan" })
    ));

    bad = LcrDivergenceParams::centered_default();
    bad.pan = 1.5;
    assert!(matches!(
        validate_params(&bad),
        Err(DivergenceSpecError::PanOutOfRange { .. })
    ));

    bad = LcrDivergenceParams::centered_default();
    bad.divergence = -0.1;
    assert!(matches!(
        validate_params(&bad),
        Err(DivergenceSpecError::DivergenceOutOfRange { .. })
    ));

    bad = LcrDivergenceParams::centered_default();
    bad.width = 1.2;
    assert!(matches!(
        validate_params(&bad),
        Err(DivergenceSpecError::WidthOutOfRange { .. })
    ));

    bad = LcrDivergenceParams::centered_default();
    bad.center_trim_db = -20.0;
    assert!(matches!(
        validate_params(&bad),
        Err(DivergenceSpecError::CenterTrimDbOutOfRange { .. })
    ));
}

#[test]
fn default_registry_evaluates_deterministically_with_btreemap() {
    let reg = assert_ok(build_default_lcr_profiles());
    let ids = reg.active_ids();
    assert_eq!(ids.len(), 4);
    let first = assert_ok(reg.evaluate_all());
    let second = assert_ok(reg.evaluate_all());
    for (id, eval_a) in &first {
        let eval_b = match second.get(id) {
            Some(v) => v,
            None => {
                assert!(false, "缺失预设结果");
                continue;
            }
        };
        assert_eq!(eval_a.fingerprint, eval_b.fingerprint);
        assert!(eval_a.conservation_ok);
    }
    let profile = assert_ok(reg.get(2));
    assert_eq!(profile.label, "均衡 LCR 混音");
}

#[test]
fn registry_rejects_empty_and_duplicate_profiles() {
    let mut reg = DivergenceProfileRegistry::new();
    assert!(matches!(
        reg.evaluate_all(),
        Err(DivergenceSpecError::EmptyProfileSet)
    ));
    let profile = DivergenceSpreadProfile {
        profile_id: 7,
        label: String::from("测试预设"),
        params: LcrDivergenceParams::centered_default(),
        tolerance: 1e-6,
    };
    assert_ok(reg.register(profile.clone()));
    assert!(matches!(
        reg.register(profile),
        Err(DivergenceSpecError::DuplicateProfileId { id: 7 })
    ));
}

#[test]
fn btmap_export_and_spread_ratio_modes() {
    let gains = LcrGainVector {
        left: 0.5,
        center: 0.7071067811865476,
        right: 0.5,
    };
    let map = gains.as_btreemap();
    assert_eq!(map.len(), 3);
    assert!(map.contains_key(&PanChannelRole::Left));
    assert!(map.contains_key(&PanChannelRole::Center));
    assert!(map.contains_key(&PanChannelRole::Right));
    assert!(gains.side_balance().abs() < 1e-12);

    let r_classic = compute_center_spread_ratio(0.8, 0.5, DivergenceSpreadMode::ClassicLcr);
    let r_width = compute_center_spread_ratio(0.8, 0.5, DivergenceSpreadMode::WidthFocused);
    let r_energy = compute_center_spread_ratio(0.8, 0.5, DivergenceSpreadMode::EnergyMatched);
    assert!(r_energy > r_classic);
    assert!(r_classic > r_width);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
}

#[test]
fn fingerprint_changes_when_mode_changes_and_errors_are_zh() {
    let params_a = LcrDivergenceParams::centered_default();
    let params_b = LcrDivergenceParams {
        spread_mode: DivergenceSpreadMode::WidthFocused,
        ..params_a
    };
    let eval_a = assert_ok(compute_lcr_gains(&params_a, 1e-9));
    let eval_b = assert_ok(compute_lcr_gains(&params_b, 1e-9));
    assert_ne!(
        fnv1a_64_gains(&eval_a.gains, &params_a),
        fnv1a_64_gains(&eval_b.gains, &params_b)
    );
    let err = DivergenceSpecError::PanOutOfRange { value: 2.0 };
    assert!(err.to_string().contains("声像位置"));
}
