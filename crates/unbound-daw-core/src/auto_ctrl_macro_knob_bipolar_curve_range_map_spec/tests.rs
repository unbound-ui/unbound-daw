use super::*;

type TestResult = Result<(), MacroMapError>;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "数值断言失败: actual={actual}, expected={expected}, diff={diff}, tol={tol}"
    );
}

#[test]
fn identifier_validation_and_display() -> TestResult {
    let m = MacroKnobId::new("  macro_1  ")?;
    assert_eq!(m.as_str(), "macro_1");
    assert_eq!(m.to_string(), "macro_1");

    let t = TargetParamId::new("target_a")?;
    assert_eq!(t.to_string(), "target_a");

    let s = ModSourceId::new("lfo_1")?;
    assert_eq!(s.to_string(), "lfo_1");

    let b = MappingBindingId::new("bind_1")?;
    assert_eq!(b.to_string(), "bind_1");

    let c = CalibrationProfileId::new("cal_1")?;
    assert_eq!(c.to_string(), "cal_1");

    assert!(MacroKnobId::new("   ").is_err());
    assert!(TargetParamId::new("").is_err());
    let long_id = "x".repeat(129);
    assert!(ModSourceId::new(&long_id).is_err());
    assert!(MappingBindingId::new(&long_id).is_err());
    assert!(CalibrationProfileId::new(&long_id).is_err());
    Ok(())
}

#[test]
fn polarity_and_unit_conversions() -> TestResult {
    assert_eq!(MacroPolarity::Unipolar.input_bounds(), (0.0, 1.0));
    assert_eq!(MacroPolarity::Bipolar.input_bounds(), (-1.0, 1.0));
    assert_close(MacroPolarity::Unipolar.center_value(), 0.5, 1e-12);
    assert_close(MacroPolarity::Bipolar.center_value(), 0.0, 1e-12);

    assert_close(MacroPolarity::Bipolar.to_unit(-1.0)?, 0.0, 1e-12);
    assert_close(MacroPolarity::Bipolar.to_unit(0.0)?, 0.5, 1e-12);
    assert_close(MacroPolarity::Bipolar.to_unit(1.0)?, 1.0, 1e-12);
    assert_close(MacroPolarity::Bipolar.from_unit(0.25)?, -0.5, 1e-12);

    assert_eq!(
        MacroPolarity::parse_label(MacroPolarity::Bipolar.label())?,
        MacroPolarity::Bipolar
    );
    assert!(MacroPolarity::parse_label("unknown").is_err());

    assert_close(decibel_to_linear(0.0)?, 1.0, 1e-9);
    assert_close(decibel_to_linear(-6.0205999)?, 0.5, 1e-5);
    assert_close(decibel_to_linear(-130.0)?, 0.0, 1e-12);
    assert_close(linear_to_decibel(1.0)?, 0.0, 1e-9);
    assert_close(linear_to_decibel(0.0)?, -120.0, 1e-9);

    assert_close(semitone_to_ratio(12.0)?, 2.0, 1e-9);
    assert_close(ratio_to_semitone(0.5)?, -12.0, 1e-9);
    assert!(ratio_to_semitone(0.0).is_err());

    assert_eq!(
        ParameterUnit::parse_symbol(ParameterUnit::Decibels.symbol()),
        ParameterUnit::Decibels
    );
    assert_eq!(
        ParameterUnit::parse_symbol("custom_u"),
        ParameterUnit::Custom("custom_u".to_string())
    );
    Ok(())
}

#[test]
fn macro_and_target_spec_rules() -> TestResult {
    let mid = MacroKnobId::new("m_gain")?;
    let mut spec = MacroKnobSpec::new(mid.clone(), "增益宏", MacroPolarity::Bipolar, 0.0)?;
    spec.validate()?;
    assert_close(spec.set_value(0.75)?, 0.75, 1e-12);
    assert_close(spec.current_unit()?, 0.875, 1e-12);
    spec.locked = true;
    assert!(matches!(
        spec.set_value(0.1),
        Err(MacroMapError::MacroLocked { .. })
    ));
    spec.locked = false;
    assert_close(spec.reset_to_default()?, 0.0, 1e-12);
    assert!(spec.set_value(f64::NAN).is_err());
    assert!(spec.set_value(1.5).is_err());

    let tid = TargetParamId::new("cutoff")?;
    let hz_target =
        TargetParamSpec::new(tid, "截止频率", ParameterUnit::Hertz, 20.0, 20000.0, 0.5)?;
    hz_target.validate()?;
    let mid_hz = hz_target.norm_to_physical(0.5)?;
    assert_close(hz_target.physical_to_norm(mid_hz)?, 0.5, 1e-9);
    assert_close(mid_hz, (20.0_f64 * 20000.0_f64).sqrt(), 1e-6);

    assert!(
        TargetParamSpec::new(
            TargetParamId::new("bad")?,
            "无效",
            ParameterUnit::Percent,
            100.0,
            10.0,
            0.5
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn range_interval_normal_and_inverted() -> TestResult {
    let normal = RangeInterval::new(0.2, 0.8)?;
    assert!(!normal.is_inverted());
    assert!(!normal.is_collapsed());
    assert_close(normal.span(), 0.6, 1e-12);
    assert_close(normal.signed_span(), 0.6, 1e-12);
    assert!(normal.contains_output(0.5));
    assert!(!normal.contains_output(0.9));
    assert_close(normal.map_unit(0.0)?, 0.2, 1e-12);
    assert_close(normal.map_unit(0.5)?, 0.5, 1e-12);
    assert_close(normal.map_unit(1.0)?, 0.8, 1e-12);
    assert_close(normal.inverse_map_unit(0.5)?, 0.5, 1e-12);

    let inv = normal.flip();
    assert!(inv.is_inverted());
    assert_close(inv.signed_span(), -0.6, 1e-12);
    assert_close(inv.map_unit(0.0)?, 0.8, 1e-12);
    assert_close(inv.map_unit(1.0)?, 0.2, 1e-12);
    assert_close(inv.inverse_map_unit(0.8)?, 0.0, 1e-12);
    assert_close(inv.inverse_map_unit(0.2)?, 1.0, 1e-12);

    let mut snapped = RangeInterval::full();
    snapped.snap_epsilon = 0.02;
    assert_close(snapped.map_unit(0.015)?, 0.0, 1e-12);
    assert_close(snapped.map_unit(0.985)?, 1.0, 1e-12);

    let collapsed = RangeInterval::new(0.4, 0.4)?;
    assert!(collapsed.is_collapsed());
    assert_close(collapsed.inverse_map_unit(0.4)?, 0.5, 1e-12);
    Ok(())
}

#[test]
fn curves_forward_inverse_and_lut() -> TestResult {
    let probes = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];
    let specs = vec![
        CurveSpec::linear(),
        CurveSpec::exponential(3.5)?,
        CurveSpec::exponential(-3.0)?,
        CurveSpec::logarithmic(4.0)?,
        CurveSpec::s_curve(8.0, 0.0)?,
        CurveSpec::s_curve(5.0, 0.15)?,
        CurveSpec::power(2.2)?,
        CurveSpec::hermite_blend(1.0)?,
    ];

    for spec in &specs {
        spec.validate()?;
        for &x in &probes {
            let y = spec.apply_curve(x)?;
            let back = spec.invert_curve(y)?;
            assert_close(back, x, 1e-4);
        }
        let lut = spec.build_lut(129)?;
        assert!(lut.monotonic_non_decreasing);
        assert!(lut.max_endpoint_error < 1e-6);
        let max_dev = lut.max_deviation_from(spec, 257)?;
        assert!(max_dev < 0.01, "查找表偏差过大: {max_dev}");
    }

    let mut sym_curve = CurveSpec::exponential(3.0)?;
    sym_curve.symmetry = true;
    assert_close(sym_curve.apply_curve(0.5)?, 0.5, 1e-9);
    let low = sym_curve.apply_curve(0.25)?;
    let high = sym_curve.apply_curve(0.75)?;
    assert_close(low + high, 1.0, 1e-9);
    assert_close(sym_curve.invert_curve(high)?, 0.75, 1e-4);

    let step = CurveSpec::step_quantized(5)?;
    assert_close(step.apply_curve(0.11)?, 0.0, 1e-9);
    assert_close(step.apply_curve(0.26)?, 0.25, 1e-9);
    assert_close(step.apply_curve(0.99)?, 1.0, 1e-9);
    assert!(CurveSpec::step_quantized(1).is_err());
    assert!(CurveLookupTable::from_spec(&CurveSpec::linear(), 1).is_err());
    Ok(())
}

#[test]
fn deadzone_modes_hysteresis_and_calibration() -> TestResult {
    let dz = DeadzoneSpec::center_symmetric(0.5, 0.05)?;
    assert_close(dz.apply(0.47)?, 0.5, 1e-12);
    assert_close(dz.apply(0.53)?, 0.5, 1e-12);
    assert_close(dz.apply(0.0)?, 0.0, 1e-12);
    assert_close(dz.apply(1.0)?, 1.0, 1e-12);

    let hyst = DeadzoneSpec::hysteresis_center(0.5, 0.04, 0.03)?;
    let mut state = DeadzoneState::default();
    assert_close(hyst.apply_with_state(0.52, &mut state)?, 0.5, 1e-12);
    assert!(state.latched_center);
    assert_eq!(state.snap_count, 1);
    assert_close(hyst.apply_with_state(0.56, &mut state)?, 0.5, 1e-12);
    assert!(state.latched_center);
    let exited = hyst.apply_with_state(0.60, &mut state)?;
    assert!(exited > 0.5);
    assert!(!state.latched_center);
    assert_eq!(state.exit_count, 1);

    let edge = DeadzoneSpec {
        center: 0.5,
        half_width: 0.05,
        hysteresis: 0.0,
        mode: DeadzoneMode::EdgeSnap,
        snap_strength: 1.0,
        soft_knee: 0.0,
    };
    assert_close(edge.apply(0.03)?, 0.0, 1e-12);
    assert_close(edge.apply(0.97)?, 1.0, 1e-12);
    assert_close(edge.apply(0.5)?, 0.5, 1e-12);

    let samples = [
        CalibrationSample {
            raw_value: 0.498,
            timestamp_ms: 1,
        },
        CalibrationSample {
            raw_value: 0.502,
            timestamp_ms: 2,
        },
        CalibrationSample {
            raw_value: 0.501,
            timestamp_ms: 3,
        },
        CalibrationSample {
            raw_value: 0.499,
            timestamp_ms: 4,
        },
        CalibrationSample {
            raw_value: 0.500,
            timestamp_ms: 5,
        },
    ];
    let report = calibrate_center_deadzone(&samples, 0.5, 0.02)?;
    assert!(report.passed);
    assert!(report.recommended_half_width >= 0.005);
    assert!(report.summary_zh.contains("通过"));

    let bad_samples = &samples[..2];
    assert!(matches!(
        calibrate_center_deadzone(bad_samples, 0.5, 0.02),
        Err(MacroMapError::InsufficientCalibrationSamples { .. })
    ));

    let profile = KnobCalibrationProfile::new(
        CalibrationProfileId::new("cal_m1")?,
        MacroKnobId::new("m1")?,
        0.0,
        0.5,
        1.0,
        dz,
        100,
    )?;
    assert_close(profile.normalize_raw(0.49)?, 0.5, 1e-12);
    assert_close(profile.normalize_raw(0.0)?, 0.0, 1e-12);
    assert_close(profile.normalize_raw(1.0)?, 1.0, 1e-12);
    Ok(())
}

#[test]
fn multi_source_modulation_combine_and_limiting() -> TestResult {
    let target_id = TargetParamId::new("amp")?;
    let mut lfo = ModSourceSpec::new(
        ModSourceId::new("lfo1")?,
        "主低频振荡",
        ModSourceKind::Lfo,
        true,
        0.8,
    )?;
    lfo.value = 1.0;

    let mut env = ModSourceSpec::new(
        ModSourceId::new("env1")?,
        "包络发生器",
        ModSourceKind::Envelope,
        false,
        0.7,
    )?;
    env.value = 1.0;

    let mut off_src = ModSourceSpec::new(
        ModSourceId::new("cc1")?,
        "外部踏板",
        ModSourceKind::ExternalCc,
        false,
        0.9,
    )?;
    off_src.enabled = false;
    off_src.value = 1.0;

    let sources = [(&lfo, 1.0), (&env, 1.0), (&off_src, 1.0)];
    let hard = combine_and_limit_modulations(
        &target_id,
        0.5,
        &sources,
        ModCombineMode::Additive,
        LimiterMode::HardClip,
    )?;
    assert!(hard.clipped);
    assert_close(hard.pre_limit_sum, 2.0, 1e-12);
    assert_close(hard.post_limit_value, 1.0, 1e-12);
    assert_close(hard.limiter_attenuation, 1.0, 1e-12);
    assert!(hard.contributions[2].bypassed);

    let soft = combine_and_limit_modulations(
        &target_id,
        0.5,
        &sources,
        ModCombineMode::Additive,
        LimiterMode::SoftKneeTanh,
    )?;
    assert!(soft.post_limit_value <= 1.0 && soft.post_limit_value > 0.9);

    let folded = LimiterMode::FoldBack.apply(1.25, 0.0, 1.0)?;
    assert!(folded.1);
    assert_close(folded.0, 0.75, 1e-12);

    let cubic = LimiterMode::CubicSoftClip.apply(1.4, 0.0, 1.0)?;
    assert!(cubic.1);
    assert!(cubic.0 <= 1.0);

    let bipolar_sum = combine_and_limit_modulations(
        &target_id,
        0.5,
        &[(&lfo, 1.0), (&env, 1.0)],
        ModCombineMode::BipolarSum,
        LimiterMode::ScaleNormalize,
    )?;
    assert_close(bipolar_sum.post_limit_value, 1.0, 1e-9);

    let mut slew_src = ModSourceSpec::new(
        ModSourceId::new("slew")?,
        "压摆源",
        ModSourceKind::Expression,
        false,
        1.0,
    )?;
    slew_src.slew_limit_per_sec = 2.0;
    assert_close(slew_src.step_toward(1.0, 0.1)?, 0.2, 1e-9);
    assert_close(slew_src.step_toward(1.0, 1.0)?, 1.0, 1e-9);
    Ok(())
}

#[test]
fn cycle_detection_self_loop_and_topological_order() -> TestResult {
    let mut engine = MacroKnobRangeMapEngine::new();
    let ma = MacroKnobId::new("macro_a")?;
    let mb = MacroKnobId::new("macro_b")?;
    let mc = MacroKnobId::new("macro_c")?;
    engine.register_macro(MacroKnobSpec::new(
        ma.clone(),
        "宏A",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;
    engine.register_macro(MacroKnobSpec::new(
        mb.clone(),
        "宏B",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;
    engine.register_macro(MacroKnobSpec::new(
        mc.clone(),
        "宏C",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;

    let mut t_self = TargetParamSpec::new(
        TargetParamId::new("t_a")?,
        "目标A",
        ParameterUnit::Normalized,
        0.0,
        1.0,
        0.5,
    )?;
    t_self.linked_macro_id = Some(ma.clone());
    engine.register_target(t_self)?;

    let mut t_b = TargetParamSpec::new(
        TargetParamId::new("t_b")?,
        "目标B",
        ParameterUnit::Normalized,
        0.0,
        1.0,
        0.5,
    )?;
    t_b.linked_macro_id = Some(mb.clone());
    engine.register_target(t_b)?;

    let mut t_c = TargetParamSpec::new(
        TargetParamId::new("t_c")?,
        "目标C",
        ParameterUnit::Normalized,
        0.0,
        1.0,
        0.5,
    )?;
    t_c.linked_macro_id = Some(mc.clone());
    engine.register_target(t_c)?;

    let self_bind = MacroBinding::new(
        MappingBindingId::new("b_self")?,
        ma.clone(),
        TargetParamId::new("t_a")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?;
    assert!(matches!(
        engine.bind_macro_to_target(self_bind),
        Err(MacroMapError::SelfLoopForbidden { .. })
    ));

    engine.bind_macro_to_target(MacroBinding::new(
        MappingBindingId::new("b_ab")?,
        ma.clone(),
        TargetParamId::new("t_b")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?)?;
    engine.bind_macro_to_target(MacroBinding::new(
        MappingBindingId::new("b_bc")?,
        mb.clone(),
        TargetParamId::new("t_c")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?)?;

    let order = engine.topological_order()?;
    let pos_a = order.iter().position(|x| x == &ma);
    let pos_b = order.iter().position(|x| x == &mb);
    let pos_c = order.iter().position(|x| x == &mc);
    assert!(pos_a < pos_b && pos_b < pos_c);

    let cycle_bind = MacroBinding::new(
        MappingBindingId::new("b_ca")?,
        mc,
        TargetParamId::new("t_a")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?;
    let cycle_err = engine.bind_macro_to_target(cycle_bind);
    assert!(matches!(
        cycle_err,
        Err(MacroMapError::CircularDependency { .. })
    ));
    assert!(engine.detect_cycles().is_empty());
    assert_eq!(engine.dependency_edges().len(), 2);
    Ok(())
}

#[test]
fn presets_snapshot_diff_undo_and_audit() -> TestResult {
    let mut filter = build_filter_cutoff_macro_preset()?;
    filter.set_macro_value(&MacroKnobId::new("macro_tone")?, 0.8)?;
    let evals = filter.evaluate_all()?;
    assert_eq!(evals.len(), 2);
    let audit = filter.audit();
    assert!(!audit.has_errors());
    assert_eq!(audit.cycle_count, 0);

    let snap = filter.export_snapshot();
    let restored = MacroKnobRangeMapEngine::import_snapshot(&snap)?;
    let diff = filter.diff_against(&restored);
    assert!(diff.is_empty());

    let mut tilt = build_tilt_eq_macro_preset()?;
    let tilt_evals = tilt.evaluate_macro(&MacroKnobId::new("macro_tilt")?)?;
    assert_eq!(tilt_evals.len(), 2);
    assert_close(tilt_evals[0].mapped_norm, 0.5, 1e-9);
    assert_close(tilt_evals[1].mapped_norm, 0.5, 1e-9);

    let mut space = build_stereo_width_macro_preset()?;
    space.register_mod_source(ModSourceSpec::new(
        ModSourceId::new("lfo_w")?,
        "宽度调制",
        ModSourceKind::Lfo,
        true,
        0.2,
    )?)?;
    space.set_mod_source_value(&ModSourceId::new("lfo_w")?, 0.5)?;
    space.link_mod_source_to_target(
        &TargetParamId::new("stereo_width")?,
        &ModSourceId::new("lfo_w")?,
        1.0,
    )?;
    let frame = space.evaluate_target_with_modulation(
        &TargetParamId::new("stereo_width")?,
        ModCombineMode::Additive,
        LimiterMode::HardClip,
    )?;
    assert_close(frame.post_limit_value, 0.6, 1e-9);

    let mut eng = MacroKnobRangeMapEngine::new().with_history_limit(4);
    eng.register_macro(MacroKnobSpec::new(
        MacroKnobId::new("m_u")?,
        "撤销测试",
        MacroPolarity::Unipolar,
        0.0,
    )?)?;
    assert_eq!(eng.history_len(), 1);
    eng.undo()?;
    assert_eq!(eng.counts().0, 0);
    assert!(matches!(eng.undo(), Err(MacroMapError::HistoryEmpty)));
    Ok(())
}

#[test]
fn inversion_forbidden_and_binding_limits() -> TestResult {
    let mut engine = MacroKnobRangeMapEngine::new();
    let mid = MacroKnobId::new("m_lim")?;
    let mut m_spec = MacroKnobSpec::new(mid.clone(), "限额宏", MacroPolarity::Unipolar, 0.0)?;
    m_spec.max_bindings = 1;
    engine.register_macro(m_spec)?;

    let mut t1 = TargetParamSpec::new(
        TargetParamId::new("t1")?,
        "禁反转目标",
        ParameterUnit::Percent,
        0.0,
        100.0,
        0.0,
    )?;
    t1.allow_inversion = false;
    engine.register_target(t1)?;
    engine.register_target(TargetParamSpec::new(
        TargetParamId::new("t2")?,
        "普通目标",
        ParameterUnit::Percent,
        0.0,
        100.0,
        0.0,
    )?)?;

    let inv_bind = MacroBinding::new(
        MappingBindingId::new("b_inv")?,
        mid.clone(),
        TargetParamId::new("t1")?,
        RangeInterval::inverted_full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?;
    assert!(matches!(
        engine.bind_macro_to_target(inv_bind),
        Err(MacroMapError::InversionForbidden { .. })
    ));

    let ok_bind = MacroBinding::new(
        MappingBindingId::new("b_ok")?,
        mid.clone(),
        TargetParamId::new("t1")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?;
    engine.bind_macro_to_target(ok_bind)?;

    let extra_bind = MacroBinding::new(
        MappingBindingId::new("b_extra")?,
        mid,
        TargetParamId::new("t2")?,
        RangeInterval::full(),
        CurveSpec::linear(),
        DeadzoneSpec::disabled(),
    )?;
    assert!(matches!(
        engine.bind_macro_to_target(extra_bind),
        Err(MacroMapError::BindingLimitExceeded { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        MacroMapError::EmptyIdentifier {
            field: "名称".to_string(),
        },
        MacroMapError::HistoryEmpty,
        MacroMapError::SelfLoopForbidden {
            macro_id: MacroKnobId("m1".to_string()),
        },
        MacroMapError::MacroLocked {
            macro_id: MacroKnobId("m1".to_string()),
        },
        MacroMapError::InvalidDeadzone {
            reason: "过宽".to_string(),
        },
        MacroMapError::LutSizeInvalid { size: 1 },
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c > '\u{4e00}'));
    }
}
