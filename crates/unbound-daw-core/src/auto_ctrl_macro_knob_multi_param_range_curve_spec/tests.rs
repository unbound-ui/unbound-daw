use super::*;

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "预期 {expected}，实际 {actual}，误差超过 {tol}"
    );
}

#[test]
fn identifier_and_error_messages_are_chinese() {
    let err_macro = MacroId::new("   ").err();
    assert!(err_macro.is_some());
    if let Some(e) = err_macro {
        assert!(e.to_string().contains("宏旋钮标识无效"));
    }
    let err_param = TargetParamId::new("").err();
    assert!(err_param.is_some());
    if let Some(e) = err_param {
        assert!(e.to_string().contains("目标参数标识无效"));
    }
    let err_snap = SnapshotId::new("\t").err();
    assert!(err_snap.is_some());
    if let Some(e) = err_snap {
        assert!(e.to_string().contains("快照标识无效"));
    }
}

#[test]
fn single_macro_multi_target_forward_and_inverted() {
    let macro_id = match MacroId::new("macro_tone") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let mut knob = match MacroKnob::new(macro_id, "音色宏", 0.5, 4) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    let cutoff = match TargetParamId::new("filter.cutoff") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let resonance = match TargetParamId::new("filter.resonance") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let drive = match TargetParamId::new("amp.drive") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    let r_cut = match ParamRange::new(200.0, 12000.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let r_res = match ParamRange::new(0.1, 0.9) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let r_drv = match ParamRange::new(0.0, 24.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    let b_cut = match ParamBinding::new(
        cutoff.clone(),
        r_cut,
        MappingDirection::Forward,
        ResponseCurve::Linear,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let b_res = match ParamBinding::new(
        resonance.clone(),
        r_res,
        MappingDirection::Inverted,
        ResponseCurve::Linear,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let mut b_drv = match ParamBinding::new(
        drive.clone(),
        r_drv,
        MappingDirection::Forward,
        ResponseCurve::Linear,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    b_drv.set_enabled(false);

    assert!(knob.add_binding(b_cut).is_ok());
    assert!(knob.add_binding(b_res).is_ok());
    assert!(knob.add_binding(b_drv).is_ok());
    assert!(knob.set_position(0.25).is_ok());

    let evaluated = match knob.evaluate_all() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(evaluated.len(), 2);
    assert_approx(evaluated[&cutoff], 3150.0, 1.0e-6);
    assert_approx(evaluated[&resonance], 0.7, 1.0e-6);
    assert!(!evaluated.contains_key(&drive));

    knob.reset();
    assert_approx(knob.position(), 0.5, 1.0e-9);
    assert!(knob.remove_binding(&drive).is_ok());
    assert!(knob.remove_binding(&drive).is_err());
}

#[test]
fn response_curves_shape_and_validation() {
    let linear = ResponseCurve::Linear;
    let log = ResponseCurve::Logarithmic { base: 10.0 };
    let exp = ResponseCurve::Exponential { exponent: 2.0 };
    let scurve = ResponseCurve::SCurve { steepness: 8.0 };
    let stepped = ResponseCurve::Stepped { steps: 5 };

    assert_approx(linear.shape(0.5).unwrap_or(-1.0), 0.5, 1.0e-6);
    assert_approx(exp.shape(0.5).unwrap_or(-1.0), 0.25, 1.0e-6);
    assert!(log.shape(0.5).unwrap_or(-1.0) > 0.5);
    assert_approx(scurve.shape(0.0).unwrap_or(-1.0), 0.0, 1.0e-6);
    assert_approx(scurve.shape(0.5).unwrap_or(-1.0), 0.5, 1.0e-6);
    assert_approx(scurve.shape(1.0).unwrap_or(-1.0), 1.0, 1.0e-6);
    assert_approx(stepped.shape(0.24).unwrap_or(-1.0), 0.0, 1.0e-6);
    assert_approx(stepped.shape(0.25).unwrap_or(-1.0), 0.25, 1.0e-6);
    assert_approx(stepped.shape(0.99).unwrap_or(-1.0), 0.75, 1.0e-6);
    assert_approx(stepped.shape(1.0).unwrap_or(-1.0), 1.0, 1.0e-6);

    assert!(ResponseCurve::Logarithmic { base: 1.0 }.validate().is_err());
    assert!(
        ResponseCurve::Exponential { exponent: 0.0 }
            .validate()
            .is_err()
    );
    assert!(
        ResponseCurve::SCurve { steepness: -2.0 }
            .validate()
            .is_err()
    );
    assert!(ResponseCurve::Stepped { steps: 1 }.validate().is_err());
}

#[test]
fn bipolar_center_deadzone_and_offset() {
    let cfg = match BipolarConfig::new(0.5, 0.1, 0.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_approx(cfg.apply(0.5).unwrap_or(-1.0), 0.5, 1.0e-6);
    assert_approx(cfg.apply(0.42).unwrap_or(-1.0), 0.5, 1.0e-6);
    assert_approx(cfg.apply(0.58).unwrap_or(-1.0), 0.5, 1.0e-6);
    assert_approx(cfg.apply(0.0).unwrap_or(-1.0), 0.0, 1.0e-6);
    assert_approx(cfg.apply(1.0).unwrap_or(-1.0), 1.0, 1.0e-6);

    let shifted = match BipolarConfig::new(0.5, 0.0, 0.2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_approx(shifted.apply(0.5).unwrap_or(-1.0), 0.6, 1.0e-6);
    assert!(BipolarConfig::new(0.5, 0.5, 0.0).is_err());
    assert!(BipolarConfig::new(0.5, 0.0, 1.5).is_err());
}

fn build_conflict_bank(policy: ConflictArbitrationPolicy) -> MacroBank {
    let mut bank = MacroBank::new(policy);
    let m1 = MacroId::new("m1").ok();
    let m2 = MacroId::new("m2").ok();
    let target = TargetParamId::new("reverb.mix").ok();
    if let (Some(id1), Some(id2), Some(tid)) = (m1, m2, target) {
        if let (Ok(mut k1), Ok(mut k2), Ok(range)) = (
            MacroKnob::new(id1, "宏一", 0.2, 4),
            MacroKnob::new(id2, "宏二", 0.8, 4),
            ParamRange::new(0.0, 1.0),
        ) {
            if let (Ok(b1), Ok(b2)) = (
                ParamBinding::new(
                    tid.clone(),
                    range.clone(),
                    MappingDirection::Forward,
                    ResponseCurve::Linear,
                ),
                ParamBinding::new(tid, range, MappingDirection::Forward, ResponseCurve::Linear),
            ) {
                let b1 = b1.with_priority(10).with_weight(1.0).ok();
                let b2 = b2.with_priority(5).with_weight(3.0).ok();
                if let (Some(b1), Some(b2)) = (b1, b2) {
                    let _ = k1.add_binding(b1);
                    let _ = k2.add_binding(b2);
                    let _ = bank.register_macro(k1);
                    let _ = bank.register_macro(k2);
                }
            }
        }
    }
    bank
}

#[test]
fn conflict_arbitration_policies() {
    let tid = match TargetParamId::new("reverb.mix") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    let last = build_conflict_bank(ConflictArbitrationPolicy::LastWins);
    assert_eq!(last.detect_conflicts().len(), 1);
    assert_approx(
        last.evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.8,
        1.0e-6,
    );

    let prio = build_conflict_bank(ConflictArbitrationPolicy::HighestPriority);
    assert_approx(
        prio.evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.2,
        1.0e-6,
    );

    let avg = build_conflict_bank(ConflictArbitrationPolicy::WeightedAverage);
    assert_approx(
        avg.evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.65,
        1.0e-6,
    );

    let add = build_conflict_bank(ConflictArbitrationPolicy::Additive);
    assert_approx(
        add.evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        1.0,
        1.0e-6,
    );

    let mul = build_conflict_bank(ConflictArbitrationPolicy::Multiply);
    assert_approx(
        mul.evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.16,
        1.0e-6,
    );

    let max_v = build_conflict_bank(ConflictArbitrationPolicy::MaxValue);
    assert_approx(
        max_v
            .evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.8,
        1.0e-6,
    );

    let min_v = build_conflict_bank(ConflictArbitrationPolicy::MinValue);
    assert_approx(
        min_v
            .evaluate_resolved()
            .ok()
            .map(|m| m[&tid].value)
            .unwrap_or(-1.0),
        0.2,
        1.0e-6,
    );

    let reject = build_conflict_bank(ConflictArbitrationPolicy::RejectConflict);
    let err = reject.evaluate_resolved().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("存在绑定冲突"));
    }
}

#[test]
fn snapshot_capture_recall_and_interpolation() {
    let mut bank = MacroBank::new(ConflictArbitrationPolicy::HighestPriority);
    let m1 = match MacroId::new("macro_a") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let tid = match TargetParamId::new("synth.brightness") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let range = match ParamRange::new(100.0, 1100.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let binding = match ParamBinding::new(
        tid.clone(),
        range,
        MappingDirection::Forward,
        ResponseCurve::Linear,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let mut knob = match MacroKnob::new(m1.clone(), "亮度", 0.0, 2) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(knob.add_binding(binding).is_ok());
    assert!(bank.register_macro(knob).is_ok());

    let s_dark = match SnapshotId::new("dark") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let s_bright = match SnapshotId::new("bright") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    assert!(bank.capture_snapshot(s_dark.clone(), "暗色").is_ok());
    assert!(bank.set_macro_position(&m1, 1.0).is_ok());
    assert!(bank.capture_snapshot(s_bright.clone(), "明亮").is_ok());

    let linear_mid = match bank.evaluate_interpolated_snapshots(
        &s_dark,
        &s_bright,
        0.5,
        InterpolationMode::Linear,
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_approx(linear_mid[&tid].value, 600.0, 1.0e-6);

    let smooth_quarter =
        match bank.interpolate_snapshots(&s_dark, &s_bright, 0.25, InterpolationMode::SmoothStep) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "意外错误：{e}");
                return;
            }
        };
    assert_approx(smooth_quarter[&m1], 0.15625, 1.0e-6);

    let cubic_mid = match bank.interpolate_snapshots(
        &s_dark,
        &s_bright,
        0.5,
        InterpolationMode::EaseInOutCubic,
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_approx(cubic_mid[&m1], 0.5, 1.0e-6);

    assert!(bank.recall_snapshot(&s_dark).is_ok());
    assert_approx(
        bank.get_macro(&m1).map(MacroKnob::position).unwrap_or(-1.0),
        0.0,
        1.0e-9,
    );
}

#[test]
fn binding_limit_and_invalid_range_rejected() {
    let mid = match MacroId::new("limit_macro") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let mut knob = match MacroKnob::new(mid, "限制宏", 0.0, 1) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let r = match ParamRange::new(0.0, 1.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let t1 = match TargetParamId::new("p1") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let t2 = match TargetParamId::new("p2") {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    if let (Ok(b1), Ok(b2)) = (
        ParamBinding::new(
            t1,
            r.clone(),
            MappingDirection::Forward,
            ResponseCurve::Linear,
        ),
        ParamBinding::new(t2, r, MappingDirection::Forward, ResponseCurve::Linear),
    ) {
        assert!(knob.add_binding(b1).is_ok());
        assert!(knob.add_binding(b2).is_err());
    }
    assert!(ParamRange::new(1.0, 1.0).is_err());
    assert!(ParamRange::new(f64::NAN, 1.0).is_err());
}
