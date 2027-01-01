use std::collections::BTreeSet;

use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn check_ok<T, E: std::fmt::Debug>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(val) => Ok(val),
        Err(err) => Err(format!("预期成功但返回错误: {:?}", err)),
    }
}

fn check_err<T: std::fmt::Debug, E>(res: Result<T, E>) -> Result<E, String> {
    match res {
        Err(err) => Ok(err),
        Ok(val) => Err(format!("预期失败但返回成功: {:?}", val)),
    }
}

fn check_some<T>(opt: Option<T>, label: &str) -> Result<T, String> {
    match opt {
        Some(val) => Ok(val),
        None => Err(format!("预期存在值: {}", label)),
    }
}

fn make_default_bank() -> Result<MacroBank, String> {
    let policy = check_ok(TargetArbitrationPolicy::new(
        ConflictArbitrationStrategy::OverrideByPriority,
        BoundaryProtection::HardClamp { min: 0.0, max: 1.0 },
    ))?;
    check_ok(MacroBank::new(policy))
}

#[test]
fn macro_knob_unipolar_bipolar_quantization_lock_and_reset() -> Result<(), String> {
    let mut bipolar = check_ok(MacroKnob::new(
        "m_pan",
        "声像宏",
        "混音组",
        0.5,
        MacroDisplayMode::Bipolar,
        None,
    ))?;
    assert!(approx_eq(bipolar.display_value(), 0.0, 1e-12));
    let norm = check_ok(bipolar.set_from_display_value(-0.5))?;
    assert!(approx_eq(norm, 0.25, 1e-12));
    assert!(approx_eq(bipolar.display_value(), -0.5, 1e-12));
    let reset_val = check_ok(bipolar.reset_to_default())?;
    assert!(approx_eq(reset_val, 0.5, 1e-12));

    let mut stepped = check_ok(MacroKnob::new(
        "m_step",
        "五档滤波",
        "音色组",
        0.0,
        MacroDisplayMode::Unipolar,
        Some(5),
    ))?;
    let q = check_ok(stepped.set_value(0.36))?;
    assert!(approx_eq(q, 0.25, 1e-12));
    let q2 = check_ok(stepped.set_value(0.89))?;
    assert!(approx_eq(q2, 1.0, 1e-12));

    stepped.set_locked(true);
    let err = check_err(stepped.set_value(0.5))?;
    assert!(err.to_string().contains("已锁定"));
    Ok(())
}

#[test]
fn forward_and_reverse_range_mapping_with_offset_and_polarity() -> Result<(), String> {
    let target = check_ok(MacroTargetId::new("trk_lead", "plg_filter", "cutoff"))?;
    let forward = check_ok(MacroTargetBinding::new(
        "b_fwd",
        "m1",
        target.clone(),
        200.0,
        2000.0,
        MappingCurve::Linear,
        50.0,
        false,
        1,
    ))?;
    assert!(!forward.is_reverse_range());
    assert!(approx_eq(check_ok(forward.evaluate(0.0))?, 250.0, 1e-9));
    assert!(approx_eq(check_ok(forward.evaluate(0.5))?, 1150.0, 1e-9));
    assert!(approx_eq(check_ok(forward.evaluate(1.0))?, 2050.0, 1e-9));

    let reverse = check_ok(MacroTargetBinding::new(
        "b_rev",
        "m1",
        target.clone(),
        1.0,
        0.2,
        MappingCurve::Linear,
        0.0,
        false,
        1,
    ))?;
    assert!(reverse.is_reverse_range());
    assert!(approx_eq(check_ok(reverse.evaluate(0.0))?, 1.0, 1e-9));
    assert!(approx_eq(check_ok(reverse.evaluate(0.5))?, 0.6, 1e-9));
    assert!(approx_eq(check_ok(reverse.evaluate(1.0))?, 0.2, 1e-9));

    let inverted = check_ok(MacroTargetBinding::new(
        "b_inv",
        "m1",
        target,
        10.0,
        20.0,
        MappingCurve::Linear,
        0.0,
        true,
        1,
    ))?;
    assert!(approx_eq(check_ok(inverted.evaluate(0.0))?, 20.0, 1e-9));
    assert!(approx_eq(check_ok(inverted.evaluate(1.0))?, 10.0, 1e-9));
    Ok(())
}

#[test]
fn mapping_curves_monotonicity_and_endpoint_consistency() -> Result<(), String> {
    let curves = [
        MappingCurve::Linear,
        MappingCurve::Exponential { exponent: 2.5 },
        MappingCurve::Exponential { exponent: 0.4 },
        MappingCurve::Logarithmic { strength: 9.0 },
        MappingCurve::SCurve { steepness: 8.0 },
        MappingCurve::Stepped { steps: 6 },
    ];

    for curve in curves {
        let start = check_ok(curve.shape(0.0))?;
        let end = check_ok(curve.shape(1.0))?;
        assert!(approx_eq(start, 0.0, 1e-12));
        assert!(approx_eq(end, 1.0, 1e-12));

        let mut prev = start;
        for idx in 1..=100 {
            let t = (idx as f64) / 100.0;
            let cur = check_ok(curve.shape(t))?;
            assert!(cur + 1e-12 >= prev);
            assert!(cur >= 0.0 && cur <= 1.0);
            prev = cur;
        }
    }

    let exp_mid = check_ok(MappingCurve::Exponential { exponent: 2.0 }.shape(0.5))?;
    let log_mid = check_ok(MappingCurve::Logarithmic { strength: 9.0 }.shape(0.5))?;
    let scurve_mid = check_ok(MappingCurve::SCurve { steepness: 8.0 }.shape(0.5))?;
    assert!(exp_mid < 0.5);
    assert!(log_mid > 0.5);
    assert!(approx_eq(scurve_mid, 0.5, 1e-12));
    Ok(())
}

#[test]
fn multi_macro_conflict_arbitration_and_boundary_protection() -> Result<(), String> {
    let mut bank = make_default_bank()?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m1",
        "宏观一",
        "主控",
        0.8,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m2",
        "宏观二",
        "主控",
        0.6,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;

    let target = check_ok(MacroTargetId::new("trk_bass", "plg_drive", "amount"))?;
    check_ok(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b1",
        "m1",
        target.clone(),
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        5,
    ))?))?;
    check_ok(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b2",
        "m2",
        target.clone(),
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        10,
    ))?))?;

    let ev = check_some(check_ok(bank.evaluate_target(&target))?, "override")?;
    assert!(approx_eq(ev.final_value, 0.6, 1e-9));

    check_ok(bank.set_target_policy(
        target.clone(),
        check_ok(TargetArbitrationPolicy::new(
            ConflictArbitrationStrategy::AdditiveSum,
            BoundaryProtection::HardClamp { min: 0.0, max: 1.0 },
        ))?,
    ))?;
    let ev_sum = check_some(check_ok(bank.evaluate_target(&target))?, "sum")?;
    assert!(approx_eq(ev_sum.pre_boundary_value, 1.4, 1e-9));
    assert!(approx_eq(ev_sum.final_value, 1.0, 1e-9));
    assert!(ev_sum.boundary_clamped);

    check_ok(bank.set_target_policy(
        target.clone(),
        check_ok(TargetArbitrationPolicy::new(
            ConflictArbitrationStrategy::AdditiveSum,
            BoundaryProtection::SoftClip {
                min: 0.0,
                max: 1.0,
                knee: 0.25,
            },
        ))?,
    ))?;
    let ev_soft = check_some(check_ok(bank.evaluate_target(&target))?, "soft")?;
    assert!(ev_soft.final_value > 0.75 && ev_soft.final_value < 1.0);
    assert!(ev_soft.boundary_clamped);

    check_ok(bank.set_target_policy(
        target.clone(),
        check_ok(TargetArbitrationPolicy::new(
            ConflictArbitrationStrategy::Average,
            BoundaryProtection::Unbounded,
        ))?,
    ))?;
    let ev_avg = check_some(check_ok(bank.evaluate_target(&target))?, "avg")?;
    assert!(approx_eq(ev_avg.final_value, 0.7, 1e-9));

    check_ok(bank.set_target_policy(
        target.clone(),
        check_ok(TargetArbitrationPolicy::new(
            ConflictArbitrationStrategy::Maximum,
            BoundaryProtection::Unbounded,
        ))?,
    ))?;
    let ev_max = check_some(check_ok(bank.evaluate_target(&target))?, "max")?;
    assert!(approx_eq(ev_max.final_value, 0.8, 1e-9));

    check_ok(bank.set_target_policy(
        target.clone(),
        check_ok(TargetArbitrationPolicy::new(
            ConflictArbitrationStrategy::Minimum,
            BoundaryProtection::Unbounded,
        ))?,
    ))?;
    let ev_min = check_some(check_ok(bank.evaluate_target(&target))?, "min")?;
    assert!(approx_eq(ev_min.final_value, 0.6, 1e-9));
    Ok(())
}

#[test]
fn snapshots_recall_morph_and_constrained_randomization() -> Result<(), String> {
    let mut bank = make_default_bank()?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m1",
        "亮度",
        "音色",
        0.2,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m2",
        "混响",
        "空间",
        0.4,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m3",
        "总增益",
        "主控",
        0.75,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;

    check_ok(bank.save_snapshot("snap_a", "段落A"))?;
    check_ok(bank.set_macro_value("m1", 0.8))?;
    check_ok(bank.set_macro_value("m2", 1.0))?;
    check_ok(bank.save_snapshot("snap_b", "段落B"))?;

    check_ok(bank.get_macro_mut("m3"))?.set_locked(true);
    let morph = check_ok(bank.morph_snapshots("snap_a", "snap_b", 0.5))?;
    let m1_morphed = *check_some(morph.updated_macros.get("m1"), "m1")?;
    let m2_morphed = *check_some(morph.updated_macros.get("m2"), "m2")?;
    assert!(approx_eq(m1_morphed, 0.5, 1e-9));
    assert!(approx_eq(m2_morphed, 0.7, 1e-9));
    assert_eq!(morph.skipped_locked_macros, vec!["m3".to_string()]);

    let recall = check_ok(bank.recall_snapshot("snap_a"))?;
    assert_eq!(recall.skipped_locked_macros, vec!["m3".to_string()]);
    let m1_recalled = check_some(bank.get_macro("m1"), "m1")?.value;
    assert!(approx_eq(m1_recalled, 0.2, 1e-9));

    let mut constraints = check_ok(RandomizeConstraints::new(42, 0.25, 0.75))?;
    let mut excluded = BTreeSet::new();
    excluded.insert("m2".to_string());
    constraints.excluded_macros = excluded;
    constraints
        .per_macro_ranges
        .insert("m1".to_string(), (0.3, 0.4));

    let rand_report = check_ok(bank.randomize_macros(&constraints))?;
    let m1_rand = *check_some(rand_report.updated_macros.get("m1"), "m1_rand")?;
    assert!(m1_rand >= 0.3 && m1_rand <= 0.4);
    assert_eq!(rand_report.skipped_excluded_macros, vec!["m2".to_string()]);
    assert_eq!(rand_report.skipped_locked_macros, vec!["m3".to_string()]);
    Ok(())
}

#[test]
fn cycle_detection_duplicate_binding_audit_diff_and_summary() -> Result<(), String> {
    let mut bank = make_default_bank()?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m1",
        "宏一",
        "演奏",
        0.2,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m2",
        "宏二",
        "演奏",
        0.5,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;
    check_ok(bank.add_macro(check_ok(MacroKnob::new(
        "m3",
        "宏三",
        "空间",
        0.9,
        MacroDisplayMode::Unipolar,
        None,
    ))?))?;

    check_ok(bank.add_macro_link("m1", "m2"))?;
    check_ok(bank.add_macro_link("m2", "m3"))?;
    let cycle_err = check_err(bank.add_macro_link("m3", "m1"))?;
    assert!(cycle_err.to_string().contains("循环依赖"));
    check_ok(bank.validate_dependency_graph())?;

    let t1 = check_ok(MacroTargetId::new("trk_1", "plg_eq", "freq"))?;
    let t2 = check_ok(MacroTargetId::new("trk_1", "plg_reverb", "mix"))?;
    check_ok(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b1",
        "m1",
        t1.clone(),
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        1,
    ))?))?;
    let dup_err = check_err(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b1_dup",
        "m1",
        t1.clone(),
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        2,
    ))?))?;
    assert!(dup_err.to_string().contains("禁止重复绑定"));

    check_ok(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b2",
        "m2",
        t1.clone(),
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        2,
    ))?))?;
    check_ok(bank.add_binding(check_ok(MacroTargetBinding::new(
        "b3",
        "m3",
        t2,
        0.0,
        1.0,
        MappingCurve::Linear,
        0.0,
        false,
        1,
    ))?))?;

    let before = check_ok(bank.evaluate_all())?;
    check_ok(bank.set_macro_value("m2", 0.9))?;
    check_ok(bank.get_macro_mut("m3"))?.set_bypassed(true);
    let after = check_ok(bank.evaluate_all())?;
    assert_eq!(after.bypassed_binding_count, 1);

    let diff = check_ok(MacroBank::diff_evaluations(
        &before,
        &after,
        default_audit_epsilon(),
    ))?;
    assert_eq!(diff.changed.len(), 1);
    assert!(approx_eq(diff.changed[0].delta, 0.4, 1e-9));
    assert_eq!(diff.removed.len(), 1);

    let summary = bank.summary();
    assert_eq!(summary.total_macros, 3);
    assert_eq!(summary.bypassed_macros, 1);
    assert_eq!(summary.total_bindings, 3);
    assert_eq!(summary.unique_targets, 2);
    assert_eq!(summary.multi_macro_targets, 1);
    assert_eq!(summary.macro_link_count, 2);
    assert_eq!(summary.group_distribution.get("演奏"), Some(&2));
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_errors() -> Result<(), String> {
    let e1 = check_err(MacroKnob::new(
        "",
        "测试",
        "组",
        0.5,
        MacroDisplayMode::Unipolar,
        None,
    ))?;
    assert!(e1.to_string().contains("不能为空白字符串"));

    let e2 = check_err(MacroKnob::new(
        "m1",
        "测试",
        "组",
        1.5,
        MacroDisplayMode::Unipolar,
        None,
    ))?;
    assert!(e2.to_string().contains("超出归一化区间"));

    let e3 = check_err(MacroKnob::new(
        "m1",
        "测试",
        "组",
        0.5,
        MacroDisplayMode::Unipolar,
        Some(1),
    ))?;
    assert!(e3.to_string().contains("步进量化格数"));

    let e4 = check_err(MappingCurve::Exponential { exponent: -1.0 }.validate())?;
    assert!(e4.to_string().contains("响应曲线"));

    let e5 = check_err(BoundaryProtection::HardClamp { min: 2.0, max: 1.0 }.validate())?;
    assert!(e5.to_string().contains("边界保护范围无效"));

    let e6 = check_err(
        BoundaryProtection::SoftClip {
            min: 0.0,
            max: 1.0,
            knee: 0.8,
        }
        .validate(),
    )?;
    assert!(e6.to_string().contains("软限幅拐点宽度"));

    let e7 = check_err(RandomizeConstraints::new(1, 0.8, 0.2))?;
    assert!(e7.to_string().contains("随机化安全范围"));

    let mut bank = make_default_bank()?;
    let e8 = check_err(bank.morph_snapshots("a", "b", 1.2))?;
    assert!(e8.to_string().contains("快照插值系数"));
    Ok(())
}
