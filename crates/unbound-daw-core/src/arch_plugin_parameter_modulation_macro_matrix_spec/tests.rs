use super::*;

fn build_sample_matrix() -> MacroModulationMatrix {
    let matrix = MacroModulationMatrix::new(default_studio_config()).ok();
    let m1 = MacroId::new(1).ok();
    let m2 = MacroId::new(2).ok();
    let t1 = TargetId::new(101).ok();
    let t2 = TargetId::new(102).ok();
    let r1 = RouteId::new(1001).ok();
    let r2 = RouteId::new(1002).ok();
    assert!(
        matrix.is_some()
            && m1.is_some()
            && m2.is_some()
            && t1.is_some()
            && t2.is_some()
            && r1.is_some()
            && r2.is_some()
    );
    let mut mat = match matrix {
        Some(v) => v,
        None => loop {},
    };
    let (m1, m2) = match (m1, m2) {
        (Some(a), Some(b)) => (a, b),
        _ => return mat,
    };
    let (t1, t2) = match (t1, t2) {
        (Some(a), Some(b)) => (a, b),
        _ => return mat,
    };
    let (r1, r2) = match (r1, r2) {
        (Some(a), Some(b)) => (a, b),
        _ => return mat,
    };

    if let Ok(slot1) = MacroSlotSpec::new(m1, "截止宏", 0.5, MappingPolarity::Bipolar) {
        assert!(mat.register_macro(slot1).is_ok());
    }
    if let Ok(slot2) = MacroSlotSpec::new(m2, "激励宏", 0.25, MappingPolarity::Unipolar) {
        assert!(mat.register_macro(slot2).is_ok());
    }
    if let Ok(tgt1) = TargetRangeSpec::new(t1, "滤波器频率", 0.5, 20.0, 20_000.0, "Hz") {
        assert!(mat.register_target(tgt1).is_ok());
    }
    if let Ok(tgt2) = TargetRangeSpec::new(t2, "谐波饱和度", 0.2, 0.0, 100.0, "%") {
        assert!(mat.register_target(tgt2).is_ok());
    }
    if let Ok(route1) =
        ModulationRoute::from_center_depth(r1, m1, t1, 0.4, 1.0, MappingCurve::Linear)
    {
        assert!(mat.add_route(route1).is_ok());
    }
    if let Ok(route2) = ModulationRoute::new(
        r2,
        m2,
        t2,
        MappingPolarity::Unipolar,
        0.0,
        0.6,
        1.0,
        MappingCurve::Exponential(2.0),
    ) {
        assert!(mat.add_route(route2).is_ok());
    }
    mat
}

#[test]
fn test_presets_and_config_validation() {
    assert!(default_studio_config().validate().is_ok());
    assert!(live_performance_config().validate().is_ok());
    assert!(sound_design_deep_config().validate().is_ok());

    let mut bad = default_studio_config();
    bad.max_macros = 0;
    let err = bad.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("宏矩阵配置无效"));
    }

    let mut bad_knee = default_studio_config();
    bad_knee.soft_clip_knee = 0.9;
    assert!(bad_knee.validate().is_err());
}

#[test]
fn test_bipolar_and_inverted_bipolar_evaluation() {
    let mut mat = build_sample_matrix();
    let m1 = MacroId(1);
    let t1 = TargetId(101);

    let center_eval = mat.evaluate_target(t1);
    assert!(center_eval.is_ok());
    if let Ok(ev) = center_eval {
        assert!((ev.total_delta - 0.0).abs() < 1e-9);
        assert!((ev.final_normalized - 0.5).abs() < 1e-9);
    }

    assert!(mat.set_macro_value(m1, 1.0).is_ok());
    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!((ev.total_delta - 0.4).abs() < 1e-9);
        assert!((ev.final_normalized - 0.9).abs() < 1e-9);
    }

    assert!(mat.set_macro_value(m1, 0.0).is_ok());
    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!((ev.total_delta + 0.4).abs() < 1e-9);
        assert!((ev.final_normalized - 0.1).abs() < 1e-9);
    }

    let inv_route = ModulationRoute::new(
        RouteId(2001),
        m1,
        t1,
        MappingPolarity::InvertedBipolar,
        -0.2,
        0.2,
        1.0,
        MappingCurve::Linear,
    );
    assert!(inv_route.is_ok());
    if let Ok(r) = inv_route {
        let d_low = r.evaluate_delta(0.0, 0.5);
        let d_high = r.evaluate_delta(1.0, 0.5);
        assert!(d_low.is_ok() && d_high.is_ok());
        if let (Ok(lo), Ok(hi)) = (d_low, d_high) {
            assert!((lo - 0.2).abs() < 1e-9);
            assert!((hi + 0.2).abs() < 1e-9);
        }
    }
}

#[test]
fn test_curves_and_deadzone_behavior() {
    assert!(MappingCurve::Linear.validate().is_ok());
    assert!(MappingCurve::Exponential(0.0).validate().is_err());
    assert!(MappingCurve::Stepped(1).validate().is_err());
    assert!(MappingCurve::DeadzoneCenter(0.8).validate().is_err());

    let dz = MappingCurve::DeadzoneCenter(0.2);
    if let Ok(mid) = dz.shape_unit(0.45) {
        assert!((mid - 0.5).abs() < 1e-9);
    }
    if let Ok(mid2) = dz.shape_unit(0.55) {
        assert!((mid2 - 0.5).abs() < 1e-9);
    }
    if let Ok(zero) = dz.shape_unit(0.0) {
        assert!(zero.abs() < 1e-9);
    }
    if let Ok(one) = dz.shape_unit(1.0) {
        assert!((one - 1.0).abs() < 1e-9);
    }

    let stepped = MappingCurve::Stepped(5);
    if let Ok(s) = stepped.shape_unit(0.26) {
        assert!((s - 0.25).abs() < 1e-9);
    }

    let scurve = MappingCurve::SCurve(1.0);
    if let Ok(s_mid) = scurve.shape_unit(0.5) {
        assert!((s_mid - 0.5).abs() < 1e-9);
    }
    let log_curve = MappingCurve::Logarithmic(9.0);
    if let Ok(v) = log_curve.shape_unit(1.0) {
        assert!((v - 1.0).abs() < 1e-9);
    }
}

#[test]
fn test_solo_mute_bypass_and_combine_modes() {
    let mut mat = build_sample_matrix();
    let m2 = MacroId(2);
    let t1 = TargetId(101);
    assert!(mat.set_macro_value(MacroId(1), 1.0).is_ok());
    assert!(mat.set_macro_value(m2, 1.0).is_ok());

    let extra = ModulationRoute::new(
        RouteId(1003),
        m2,
        t1,
        MappingPolarity::Unipolar,
        0.0,
        0.2,
        1.0,
        MappingCurve::Linear,
    );
    assert!(extra.is_ok());
    if let Ok(r) = extra {
        assert!(mat.add_route(r).is_ok());
    }

    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!(!ev.solo_active);
        assert!((ev.total_delta - 0.6).abs() < 1e-9);
        assert!(ev.was_clamped);
        assert!((ev.final_normalized - 1.0).abs() < 1e-9);
    }

    assert!(
        mat.set_route_state(RouteId(1003), RouteState::Soloed)
            .is_ok()
    );
    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!(ev.solo_active);
        assert!((ev.total_delta - 0.2).abs() < 1e-9);
        assert!((ev.final_normalized - 0.7).abs() < 1e-9);
    }

    assert!(
        mat.set_route_state(RouteId(1003), RouteState::Muted)
            .is_ok()
    );
    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!(!ev.solo_active);
        assert!((ev.total_delta - 0.4).abs() < 1e-9);
    }

    assert!(
        mat.set_route_state(RouteId(1001), RouteState::Bypassed)
            .is_ok()
    );
    if let Ok(ev) = mat.evaluate_target(t1) {
        assert!(ev.total_delta.abs() < 1e-9);
    }
}

#[test]
fn test_clamp_modes_and_quantization() {
    let mut cfg = default_studio_config();
    cfg.soft_clip_knee = 0.2;
    let Ok(mut mat) = MacroModulationMatrix::new(cfg) else {
        return;
    };
    let m1 = MacroId(1);
    let t_soft = TargetId(10);
    let t_wrap = TargetId(11);
    let t_fold = TargetId(12);

    if let Ok(slot) = MacroSlotSpec::new(m1, "强力宏", 1.0, MappingPolarity::Unipolar) {
        assert!(mat.register_macro(slot).is_ok());
    }
    if let Ok(mut target) = TargetRangeSpec::new(t_soft, "软限幅", 0.8, 0.0, 10.0, "dB") {
        target.clamp_mode = RangeClampMode::SoftClip;
        assert!(mat.register_target(target).is_ok());
    }
    if let Ok(mut target) = TargetRangeSpec::new(t_wrap, "环绕", 0.8, 0.0, 1.0, "") {
        target.clamp_mode = RangeClampMode::WrapAround;
        assert!(mat.register_target(target).is_ok());
    }
    if let Ok(mut target) = TargetRangeSpec::new(t_fold, "折叠", 0.8, 0.0, 1.0, "") {
        target.clamp_mode = RangeClampMode::FoldBack;
        target.step_count = Some(11);
        assert!(mat.register_target(target).is_ok());
    }

    for (rid, tid) in [(1u64, t_soft), (2, t_wrap), (3, t_fold)] {
        if let Ok(r) = ModulationRoute::new(
            RouteId(rid),
            m1,
            tid,
            MappingPolarity::Unipolar,
            0.0,
            0.5,
            1.0,
            MappingCurve::Linear,
        ) {
            assert!(mat.add_route(r).is_ok());
        }
    }

    if let Ok(ev) = mat.evaluate_target(t_soft) {
        assert!(ev.final_normalized > 0.8 && ev.final_normalized < 1.0);
        assert!(ev.was_clamped);
    }
    if let Ok(ev) = mat.evaluate_target(t_wrap) {
        assert!((ev.final_normalized - 0.3).abs() < 1e-9);
    }
    if let Ok(ev) = mat.evaluate_target(t_fold) {
        assert!((ev.final_normalized - 0.7).abs() < 1e-9);
    }
}

#[test]
fn test_lock_reset_and_remove_cascade() {
    let mut mat = build_sample_matrix();
    let m1 = MacroId(1);
    assert!(mat.set_macro_locked(m1, true).is_ok());
    let locked_err = mat.set_macro_value(m1, 0.9);
    assert!(locked_err.is_err());
    if let Err(e) = locked_err {
        assert!(e.to_string().contains("锁定"));
    }

    assert!(mat.set_macro_value(MacroId(2), 0.8).is_ok());
    let count = mat.reset_all_macros();
    assert_eq!(count, 1);
    if let Ok(m2) = mat.get_macro(MacroId(2)) {
        assert!((m2.value - 0.25).abs() < 1e-9);
    }

    let removed = mat.remove_macro(m1);
    assert!(removed.is_ok());
    if let Ok(ids) = removed {
        assert_eq!(ids, vec![RouteId(1001)]);
    }
    assert!(mat.routes_for_target(TargetId(101)).is_empty());
}

#[test]
fn test_snapshot_diff_audit_and_fingerprint() {
    let mut mat = build_sample_matrix();
    let fp1 = mat.fingerprint_u64();
    assert!(mat.verify_fingerprint(fp1).is_ok());
    let snap1 = mat.snapshot_values();
    assert!(snap1.is_ok());

    assert!(mat.set_macro_value(MacroId(1), 0.75).is_ok());
    let fp2 = mat.fingerprint_u64();
    assert_ne!(fp1, fp2);
    let mismatch = mat.verify_fingerprint(fp1);
    assert!(mismatch.is_err());
    if let Err(e) = mismatch {
        assert!(e.to_string().contains("指纹校验失败"));
    }

    let snap2 = mat.snapshot_values();
    assert!(snap2.is_ok());
    if let (Ok(s1), Ok(s2)) = (snap1, snap2) {
        let diffs = MacroModulationMatrix::diff_snapshots(&s1, &s2, 1e-6);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].target_id, TargetId(101));
        assert!((diffs[0].diff - 0.2).abs() < 1e-9);
    }

    if let Ok(audit) = mat.audit() {
        assert_eq!(audit.macro_count, 2);
        assert_eq!(audit.target_count, 2);
        assert_eq!(audit.route_count, 2);
        assert_eq!(audit.active_route_count, 2);
        assert_eq!(audit.fingerprint, fp2);
    }
}

#[test]
fn test_live_config_disallows_zero_amount_and_enforces_physical_roundtrip() {
    let Ok(mut mat) = MacroModulationMatrix::new(live_performance_config()) else {
        return;
    };
    let m1 = MacroId(1);
    let t1 = TargetId(1);
    if let Ok(slot) = MacroSlotSpec::new(m1, "表演宏", 0.5, MappingPolarity::Bipolar) {
        assert!(mat.register_macro(slot).is_ok());
    }
    let tgt = TargetRangeSpec::new(t1, "增益", 0.5, -24.0, 6.0, "dB");
    assert!(tgt.is_ok());
    if let Ok(target) = tgt {
        let norm = target.from_physical(-9.0);
        assert!(norm.is_ok());
        if let Ok(n) = norm {
            assert!((n - 0.5).abs() < 1e-9);
            assert!((target.to_physical(n) + 9.0).abs() < 1e-9);
        }
        assert!(mat.register_target(target).is_ok());
    }

    if let Ok(zero_route) = ModulationRoute::new(
        RouteId(99),
        m1,
        t1,
        MappingPolarity::Unipolar,
        0.0,
        1.0,
        0.0,
        MappingCurve::Linear,
    ) {
        let err = mat.add_route(zero_route);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(e.to_string().contains("零深度"));
        }
    }
}
