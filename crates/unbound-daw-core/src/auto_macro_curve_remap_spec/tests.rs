use super::{
    CurveBreakpoint, CurveShape, DeadzoneSpec, MacroCurveRemapError, MacroKnobController,
    MacroTargetBinding, PolarityMode, SyncState, ValueRange,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn linear_log_scurve_and_piecewise_evaluation() {
    assert!(approx_eq(
        CurveShape::Linear
            .eval(0.25)
            .ok()
            .or(Some(-1.0))
            .map_or(-1.0, |v| v),
        0.25,
        1e-9
    ));

    let log_curve = CurveShape::Logarithmic { base: 10.0 };
    assert!(approx_eq(
        log_curve.eval(0.0).map_or(-1.0, |v| v),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        log_curve.eval(1.0).map_or(-1.0, |v| v),
        1.0,
        1e-9
    ));
    let log_mid = log_curve.eval(0.5).map_or(-1.0, |v| v);
    assert!(log_mid > 0.5 && log_mid < 1.0);

    let s_curve = CurveShape::SCurve { steepness: 8.0 };
    assert!(approx_eq(s_curve.eval(0.0).map_or(-1.0, |v| v), 0.0, 1e-9));
    assert!(approx_eq(s_curve.eval(0.5).map_or(-1.0, |v| v), 0.5, 1e-9));
    assert!(approx_eq(s_curve.eval(1.0).map_or(-1.0, |v| v), 1.0, 1e-9));
    let s_low = s_curve.eval(0.2).map_or(-1.0, |v| v);
    let s_high = s_curve.eval(0.8).map_or(-1.0, |v| v);
    assert!(s_low < 0.2 && s_high > 0.8);

    let pts = match (
        CurveBreakpoint::new(0.0, 0.0),
        CurveBreakpoint::new(0.25, 0.5),
        CurveBreakpoint::new(1.0, 1.0),
    ) {
        (Ok(a), Ok(b), Ok(c)) => vec![a, b, c],
        _ => return assert!(false),
    };
    let pw = CurveShape::PiecewiseLinear { points: pts };
    assert!(approx_eq(pw.eval(0.125).map_or(-1.0, |v| v), 0.25, 1e-9));
    assert!(approx_eq(pw.eval(0.625).map_or(-1.0, |v| v), 0.75, 1e-9));
}

#[test]
fn polarity_inversion_and_bipolar_mapping() {
    assert!(approx_eq(
        PolarityMode::UnipolarNormal.apply(0.3),
        0.3,
        1e-9
    ));
    assert!(approx_eq(
        PolarityMode::UnipolarInverted.apply(0.3),
        0.7,
        1e-9
    ));
    assert!(approx_eq(
        PolarityMode::BipolarNormal.to_bipolar(0.5),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        PolarityMode::BipolarNormal.to_bipolar(0.0),
        -1.0,
        1e-9
    ));
    assert!(approx_eq(
        PolarityMode::BipolarNormal.to_bipolar(1.0),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        PolarityMode::BipolarInverted.apply(0.25),
        0.75,
        1e-9
    ));
}

#[test]
fn deadzone_clamping_and_center_snap() {
    let dz = match DeadzoneSpec::new(0.1, 0.9, 0.1) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(
        dz.apply(0.05, false).map_or(-1.0, |v| v),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        dz.apply(0.95, false).map_or(-1.0, |v| v),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        dz.apply(0.5, false).map_or(-1.0, |v| v),
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        dz.apply(0.54, true).map_or(-1.0, |v| v),
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        dz.apply(0.46, true).map_or(-1.0, |v| v),
        0.5,
        1e-9
    ));

    let invalid = DeadzoneSpec::new(0.8, 0.2, 0.0);
    assert!(matches!(
        invalid,
        Err(MacroCurveRemapError::InvalidDeadzone { .. })
    ));
}

#[test]
fn range_validation_and_chinese_error_messages() {
    let bad_range = ValueRange::new(100.0, 100.0);
    assert!(matches!(
        bad_range,
        Err(MacroCurveRemapError::InvalidRange { .. })
    ));
    if let Err(err) = bad_range {
        assert!(err.to_string().contains("最小值必须严格小于最大值"));
    }

    let range = match ValueRange::new(20.0, 20000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(approx_eq(range.normalized_to_domain(0.5), 10010.0, 1e-6));
    assert!(approx_eq(
        range.domain_to_normalized(10010.0).map_or(-1.0, |v| v),
        0.5,
        1e-6
    ));

    let bad_base = CurveShape::Logarithmic { base: 1.0 }.eval(0.5);
    assert!(matches!(
        bad_base,
        Err(MacroCurveRemapError::InvalidCurveParam { .. })
    ));
    let bad_pts = CurveShape::PiecewiseLinear { points: Vec::new() }.validate();
    assert!(matches!(
        bad_pts,
        Err(MacroCurveRemapError::InsufficientBreakpoints { count: 0 })
    ));
    let dup_id = MacroKnobController::new("   ", 0.5);
    assert!(matches!(dup_id, Err(MacroCurveRemapError::EmptyId { .. })));
}

#[test]
fn multi_target_sync_state_machine_and_bypass() {
    let mut ctrl = match MacroKnobController::new("macro-1", 0.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert_eq!(ctrl.sync_state, SyncState::Idle);
    assert!(matches!(
        ctrl.sync_all_targets(),
        Err(MacroCurveRemapError::EmptyTargetList)
    ));

    let r_freq = match ValueRange::new(100.0, 1000.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let r_mix = match ValueRange::new(0.0, 1.0) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let t1 = match MacroTargetBinding::new(
        "t-freq",
        "滤波器频率",
        r_freq,
        CurveShape::Linear,
        PolarityMode::UnipolarNormal,
        DeadzoneSpec::passthrough(),
    ) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    let t2 = match MacroTargetBinding::new(
        "t-mix",
        "干湿比",
        r_mix,
        CurveShape::Linear,
        PolarityMode::UnipolarInverted,
        DeadzoneSpec::passthrough(),
    ) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };

    assert!(ctrl.add_target(t1.clone()).is_ok());
    assert!(matches!(
        ctrl.add_target(t1),
        Err(MacroCurveRemapError::DuplicateTargetId { .. })
    ));
    assert!(ctrl.add_target(t2).is_ok());

    let out = match ctrl.set_macro_value(0.5) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(ctrl.sync_state, SyncState::Synced);
    assert_eq!(ctrl.revision, 1);
    assert_eq!(out.len(), 2);
    assert!(approx_eq(out[0].mapped_value, 550.0, 1e-6));
    assert!(approx_eq(out[1].mapped_value, 0.5, 1e-6));

    assert!(ctrl.set_target_enabled("t-mix", false).is_ok());
    let out2 = match ctrl.set_macro_value(1.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(ctrl.revision, 2);
    assert!(approx_eq(out2[0].mapped_value, 1000.0, 1e-6));
    assert!(out2[1].bypassed);
    assert!(approx_eq(out2[1].normalized_output, 0.5, 1e-6));

    let fp1 = ctrl.fingerprint_fnv1a64();
    let fp2 = ctrl.fingerprint_fnv1a64();
    assert_eq!(fp1, fp2);

    assert!(matches!(
        ctrl.transition_sync(SyncState::Applying),
        Err(MacroCurveRemapError::InvalidSyncTransition { .. })
    ));
    assert!(ctrl.reset_sync().is_ok());
    assert_eq!(ctrl.sync_state, SyncState::Idle);
    assert!(ctrl.remove_target("t-mix").is_ok());
    assert!(matches!(
        ctrl.remove_target("t-mix"),
        Err(MacroCurveRemapError::TargetNotFound { .. })
    ));
}
