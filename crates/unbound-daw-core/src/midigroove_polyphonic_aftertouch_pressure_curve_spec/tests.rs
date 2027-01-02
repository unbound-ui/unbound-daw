use super::{
    CalibrationTable, ChannelFallbackMode, ChannelPressureFallbackSummary, CubicBezierParams,
    CurveDiagnostics, CurvePoint, CurvePreset, CurveShapeKind, CurveSpec, DeadzoneConfig,
    DeadzoneMode, KeyZoneRange, LutTable, NoteCalibration, PolyAftertouchError,
    PolyAftertouchEvent, PresetCategory, PressureCurveEngine, PressureResolution, SmoothingConfig,
    SmoothingFilterKind, SnapshotRecord, StreamStatistics, ThinningPolicy, ZoneProfile,
};

fn approx_eq(actual: f64, expected: f64, tol: f64) -> bool {
    (actual - expected).abs() <= tol
}

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "期望成功但收到错误: {err}");
            loop {}
        }
    }
}

fn assert_err_zh<T>(result: Result<T, PolyAftertouchError>, keyword: &str) {
    match result {
        Ok(_) => assert!(false, "期望错误包含 `{keyword}` 但实际返回 Ok"),
        Err(err) => {
            let msg = err.to_string();
            assert!(
                msg.contains(keyword),
                "错误信息 `{msg}` 未包含期望关键词 `{keyword}`"
            );
        }
    }
}

#[test]
fn pressure_resolution_roundtrip_and_bounds() {
    assert_eq!(PressureResolution::Bit7.max_integer_value(), 127);
    assert_eq!(PressureResolution::Bit14.max_integer_value(), 16383);
    assert_eq!(PressureResolution::Normalized.label(), "norm");
    assert_eq!(PressureResolution::Bit7.label(), "7bit");
    assert_eq!(PressureResolution::Bit14.label(), "14bit");

    let n7 = must_ok(PressureResolution::Bit7.normalize_raw(64));
    assert!(approx_eq(n7, 64.0 / 127.0, 1e-6));
    assert_eq!(PressureResolution::denormalize_7bit(n7), 64);

    let n14 = must_ok(PressureResolution::Bit14.normalize_raw(8192));
    assert!(approx_eq(n14, 8192.0 / 16383.0, 1e-6));
    assert_eq!(PressureResolution::denormalize_14bit(n14), 8192);

    assert_err_zh(
        PressureResolution::Bit7.normalize_raw(128),
        "7 位复音触后压力值超出范围",
    );
    assert_err_zh(
        PressureResolution::Bit14.normalize_raw(16384),
        "14 位复音触后压力值超出范围",
    );
}

#[test]
fn curve_shapes_monotonicity_and_bounds() {
    let shapes = [
        CurveShapeKind::Linear,
        CurveShapeKind::Exponential,
        CurveShapeKind::Logarithmic,
        CurveShapeKind::SCurve,
        CurveShapeKind::InverseSCurve,
        CurveShapeKind::CubicBezier,
        CurveShapeKind::StepQuantized,
        CurveShapeKind::PiecewiseLinear,
        CurveShapeKind::DeadzoneRamp,
        CurveShapeKind::SoftKneeLimit,
        CurveShapeKind::Sigmoid,
        CurveShapeKind::CustomSpline,
    ];
    for shape in shapes {
        let key = shape.as_str();
        assert_eq!(must_ok(CurveShapeKind::parse_key(key)), shape);
        let mut spec = CurveSpec::default();
        spec.shape = shape;
        spec.gamma = 2.0;
        spec.breakpoints = vec![
            must_ok(CurvePoint::new(0.0, 0.0)),
            must_ok(CurvePoint::new(0.35, 0.25)),
            must_ok(CurvePoint::new(0.7, 0.8)),
            must_ok(CurvePoint::new(1.0, 1.0)),
        ];
        must_ok(spec.validate());
        let y0 = spec.evaluate(0.0);
        let y1 = spec.evaluate(1.0);
        assert!(y0 >= 0.0 && y0 <= 1.0);
        assert!(y1 >= 0.0 && y1 <= 1.0);
        assert!(y1 >= y0);
        for i in 0..=20 {
            let x = (i as f64) / 20.0;
            let y = spec.evaluate(x);
            assert!(y.is_finite() && y >= 0.0 && y <= 1.0);
        }
    }
    assert_err_zh(CurveShapeKind::parse_key("unknown_curve"), "未知曲线类型");
}

#[test]
fn curve_validation_and_invert_floor_ceiling() {
    let exp = must_ok(CurveSpec::exponential(2.0));
    assert!(approx_eq(exp.evaluate(0.5), 0.25, 1e-6));

    let logc = must_ok(CurveSpec::logarithmic(2.0));
    assert!(logc.evaluate(0.5) > 0.5);

    let sc = must_ok(CurveSpec::s_curve(3.0));
    assert!(approx_eq(sc.evaluate(0.5), 0.5, 1e-3));

    let mut inv = CurveSpec::linear();
    inv.invert = true;
    inv.output_floor = 0.2;
    inv.output_ceiling = 0.8;
    must_ok(inv.validate());
    assert!(approx_eq(inv.evaluate(0.0), 0.8, 1e-6));
    assert!(approx_eq(inv.evaluate(1.0), 0.2, 1e-6));
    assert!(approx_eq(inv.evaluate(0.5), 0.5, 1e-6));

    assert_err_zh(CurveSpec::exponential(0.05), "幂指数");
    assert_err_zh(CurveSpec::exponential(f64::NAN), "幂指数");
    assert_err_zh(CurveSpec::step_quantized(1), "阶梯量化级数");
    assert_err_zh(CurveSpec::step_quantized(256), "阶梯量化级数");
    assert_err_zh(
        CubicBezierParams::new(1.2, 0.0, 0.5, 1.0),
        "三次贝塞尔控制点",
    );
    assert_err_zh(
        CurveSpec::piecewise(vec![must_ok(CurvePoint::new(0.0, 0.0))]),
        "分段折线控制点数量",
    );
    assert_err_zh(
        CurveSpec::piecewise(vec![
            must_ok(CurvePoint::new(0.5, 0.2)),
            must_ok(CurvePoint::new(0.5, 0.8)),
        ]),
        "严格递增",
    );
    let mut bad_bounds = CurveSpec::linear();
    bad_bounds.output_floor = 0.9;
    bad_bounds.output_ceiling = 0.2;
    assert_err_zh(bad_bounds.validate(), "死区阈值上下界无效");
}

#[test]
fn cubic_bezier_and_spline_accuracy() {
    let linear_bez = must_ok(CubicBezierParams::new(0.25, 0.25, 0.75, 0.75));
    let bez_spec = must_ok(CurveSpec::cubic_bezier(linear_bez));
    assert!(approx_eq(bez_spec.evaluate(0.0), 0.0, 1e-6));
    assert!(approx_eq(bez_spec.evaluate(0.5), 0.5, 1e-3));
    assert!(approx_eq(bez_spec.evaluate(1.0), 1.0, 1e-6));

    let fast_bez = must_ok(CubicBezierParams::new(0.1, 0.8, 0.3, 1.0));
    let fast_spec = must_ok(CurveSpec::cubic_bezier(fast_bez));
    assert!(fast_spec.evaluate(0.25) > 0.45);

    let spline = must_ok(CurveSpec::spline(vec![
        must_ok(CurvePoint::new(0.0, 0.0)),
        must_ok(CurvePoint::new(0.25, 0.15)),
        must_ok(CurvePoint::new(0.6, 0.75)),
        must_ok(CurvePoint::new(1.0, 1.0)),
    ]));
    assert!(approx_eq(spline.evaluate(0.0), 0.0, 1e-6));
    assert!(approx_eq(spline.evaluate(0.25), 0.15, 1e-6));
    assert!(approx_eq(spline.evaluate(0.6), 0.75, 1e-6));
    assert!(approx_eq(spline.evaluate(1.0), 1.0, 1e-6));
}

#[test]
fn deadzone_modes_and_hysteresis_gate() {
    for mode in [
        DeadzoneMode::HardCut,
        DeadzoneMode::LinearRescale,
        DeadzoneMode::SmoothStep,
        DeadzoneMode::HysteresisGate,
    ] {
        assert_eq!(must_ok(DeadzoneMode::parse_key(mode.as_str())), mode);
    }
    assert_err_zh(DeadzoneMode::parse_key("bad_mode"), "未知死区模式");

    let mut dz = DeadzoneConfig {
        lower_threshold: 0.1,
        upper_threshold: 0.9,
        hysteresis: 0.04,
        release_floor: 0.0,
        mode: DeadzoneMode::LinearRescale,
        hold_ticks: 0,
    };
    must_ok(dz.validate());
    assert!(approx_eq(dz.apply_stateless(0.05), 0.0, 1e-6));
    assert!(approx_eq(dz.apply_stateless(0.5), 0.5, 1e-6));
    assert!(approx_eq(dz.apply_stateless(0.95), 1.0, 1e-6));

    dz.mode = DeadzoneMode::HardCut;
    assert!(approx_eq(dz.apply_stateless(0.09), 0.0, 1e-6));
    assert!(approx_eq(dz.apply_stateless(0.5), 0.5, 1e-6));

    dz.mode = DeadzoneMode::SmoothStep;
    assert!(approx_eq(dz.apply_stateless(0.5), 0.5, 1e-6));
    assert!(dz.apply_stateless(0.3) < 0.25);
    assert!(dz.apply_stateless(0.7) > 0.75);

    dz.mode = DeadzoneMode::HysteresisGate;
    dz.hold_ticks = 2;
    let mut gate = false;
    let mut hold = 0u64;
    assert!(approx_eq(
        dz.apply_with_gate(0.11, &mut gate, &mut hold),
        0.0,
        1e-6
    ));
    assert!(!gate);
    assert!(dz.apply_with_gate(0.13, &mut gate, &mut hold) > 0.0);
    assert!(gate);
    assert!(dz.apply_with_gate(0.09, &mut gate, &mut hold) > 0.0);
    assert!(gate);
    assert!(approx_eq(
        dz.apply_with_gate(0.07, &mut gate, &mut hold),
        0.0,
        1e-6
    ));
    assert!(gate);
    assert_eq!(hold, 1);
    assert!(approx_eq(
        dz.apply_with_gate(0.07, &mut gate, &mut hold),
        0.0,
        1e-6
    ));
    assert!(gate);
    assert_eq!(hold, 0);
    assert!(approx_eq(
        dz.apply_with_gate(0.07, &mut gate, &mut hold),
        0.0,
        1e-6
    ));
    assert!(!gate);

    let mut invalid_dz = DeadzoneConfig::default();
    invalid_dz.lower_threshold = 0.8;
    invalid_dz.upper_threshold = 0.7;
    assert_err_zh(invalid_dz.validate(), "死区阈值上下界无效");

    let mut bad_hyst = DeadzoneConfig::default();
    bad_hyst.hysteresis = 0.9;
    assert_err_zh(bad_hyst.validate(), "迟滞宽度");
}

#[test]
fn smoothing_filters_and_time_coeff() {
    for kind in [
        SmoothingFilterKind::None,
        SmoothingFilterKind::OnePole,
        SmoothingFilterKind::AsymmetricAttackRelease,
        SmoothingFilterKind::MedianOfThree,
        SmoothingFilterKind::MovingAverage,
        SmoothingFilterKind::SlewLimited,
    ] {
        assert_eq!(must_ok(SmoothingFilterKind::parse_key(kind.as_str())), kind);
    }
    assert_err_zh(SmoothingFilterKind::parse_key("fft"), "未知滤波类型");

    let coeff_zero = must_ok(SmoothingConfig::coeff_from_time_ms(0.0, 960.0));
    assert!(approx_eq(coeff_zero, 1.0, 1e-6));
    let coeff_slow = must_ok(SmoothingConfig::coeff_from_time_ms(100.0, 960.0));
    let coeff_fast = must_ok(SmoothingConfig::coeff_from_time_ms(10.0, 960.0));
    assert!(coeff_fast > coeff_slow && coeff_slow > 0.0);
    assert_err_zh(
        SmoothingConfig::coeff_from_time_ms(10.0, 5.0),
        "时钟 Tick 速率",
    );

    let mut engine = PressureCurveEngine::new();
    let dz = DeadzoneConfig {
        lower_threshold: 0.0,
        upper_threshold: 1.0,
        hysteresis: 0.0,
        release_floor: 0.0,
        mode: DeadzoneMode::HardCut,
        hold_ticks: 0,
    };
    must_ok(engine.set_default_deadzone(dz));
    must_ok(engine.set_default_smoothing(SmoothingConfig {
        kind: SmoothingFilterKind::SlewLimited,
        attack_coeff: 0.5,
        release_coeff: 0.2,
        slew_up_per_tick: 0.1,
        slew_down_per_tick: 0.05,
        window_size: 3,
    }));

    let e0 = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(0, 0, 60, 0))));
    let e1 = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(1, 0, 60, 127))));
    assert!(approx_eq(e0.output_norm, 0.0, 1e-6));
    assert!(approx_eq(e1.output_norm, 0.1, 1e-6));
    let e2 = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(2, 0, 60, 0))));
    assert!(approx_eq(e2.output_norm, 0.05, 1e-6));

    engine.reset_all_states();
    must_ok(engine.set_default_smoothing(SmoothingConfig {
        kind: SmoothingFilterKind::MedianOfThree,
        ..SmoothingConfig::default()
    }));
    let _ = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(0, 0, 62, 10))));
    let _ = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(1, 0, 62, 127))));
    let m2 = must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(2, 0, 62, 12))));
    assert!(m2.output_norm < 0.2);

    engine.reset_note(0, 62);
    assert!(engine.voice_state(0, 62).is_none());
}

#[test]
fn calibration_table_and_zone_routing() {
    let mut cal = CalibrationTable::new();
    let c60 = NoteCalibration {
        note: 60,
        baseline_offset: 0.05,
        peak_scale: 1.2,
        min_trigger: 0.05,
        max_saturation: 0.9,
    };
    must_ok(cal.set(c60));
    assert_eq!(cal.len(), 1);
    assert!(!cal.is_empty());
    assert_eq!(cal.notes(), vec![60]);
    assert!(cal.get(60).is_some());
    assert!(approx_eq(cal.apply(60, 0.04), 0.0, 1e-6));
    assert!(approx_eq(cal.apply(60, 0.95), 1.0, 1e-6));
    assert!(approx_eq(cal.apply(61, 0.5), 0.5, 1e-6));
    let _ = cal.remove(60);
    assert!(cal.is_empty());
    cal.clear();

    assert_err_zh(NoteCalibration::neutral(200), "MIDI 音符编号超出有效范围");
    let bad_cal = NoteCalibration {
        note: 60,
        baseline_offset: 0.0,
        peak_scale: 1.0,
        min_trigger: 0.8,
        max_saturation: 0.5,
    };
    assert_err_zh(cal.set(bad_cal), "最小触发点必须小于最大饱和点");

    let mut engine = PressureCurveEngine::new();
    let low_range = must_ok(KeyZoneRange::new(0, 59));
    let high_range = must_ok(KeyZoneRange::new(60, 127));
    assert_eq!(low_range.note_count(), 60);
    assert!(KeyZoneRange::full_keyboard().contains(64));
    assert!(!low_range.overlaps(&high_range));

    let mut z_low = must_ok(ZoneProfile::new("bass", "低音区", low_range));
    z_low.gain = 0.5;
    let mut z_high = must_ok(ZoneProfile::new("treble", "高音区", high_range));
    z_high.gain = 1.5;
    z_high.priority = 10;
    must_ok(engine.add_zone(z_low));
    must_ok(engine.add_zone(z_high));
    must_ok(engine.validate_no_zone_overlap());
    assert_eq!(engine.zones().len(), 2);

    let ev_low =
        must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(0, 0, 48, 80))));
    let ev_high =
        must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(1, 0, 72, 80))));
    assert_eq!(ev_low.zone_id.as_deref(), Some("bass"));
    assert_eq!(ev_high.zone_id.as_deref(), Some("treble"));
    assert!(ev_high.output_norm > ev_low.output_norm);

    let overlap_zone = must_ok(ZoneProfile::new(
        "mid_overlap",
        "重叠区",
        must_ok(KeyZoneRange::new(55, 65)),
    ));
    must_ok(engine.add_zone(overlap_zone));
    assert_err_zh(engine.validate_no_zone_overlap(), "键位音域重叠");
    assert!(engine.remove_zone("mid_overlap").is_some());
    assert_err_zh(
        ZoneProfile::new("", "空", high_range),
        "键位区域标识不能为空",
    );
    assert_err_zh(
        ZoneProfile::new("x", "", high_range),
        "键位区域名称不能为空",
    );
    assert_err_zh(KeyZoneRange::new(70, 60), "键位音域范围无效");
}

#[test]
fn thinning_lut_diagnostics_and_fallback() {
    let mut engine = PressureCurveEngine::new();
    must_ok(engine.set_default_deadzone(DeadzoneConfig {
        lower_threshold: 0.05,
        upper_threshold: 0.95,
        hysteresis: 0.01,
        release_floor: 0.0,
        mode: DeadzoneMode::LinearRescale,
        hold_ticks: 0,
    }));
    must_ok(engine.set_default_thinning(ThinningPolicy {
        enabled: true,
        min_delta_norm: 0.05,
        min_interval_ticks: 2,
        always_keep_zero: true,
        always_keep_peak: true,
    }));

    let stream = vec![
        must_ok(PolyAftertouchEvent::from_7bit(0, 0, 60, 0)),
        must_ok(PolyAftertouchEvent::from_7bit(1, 0, 60, 60)),
        must_ok(PolyAftertouchEvent::from_7bit(2, 0, 60, 61)),
        must_ok(PolyAftertouchEvent::from_7bit(5, 0, 60, 127)),
        must_ok(PolyAftertouchEvent::from_7bit(6, 0, 60, 0)),
        must_ok(PolyAftertouchEvent::from_7bit(6, 0, 64, 90)),
    ];
    let (processed, stats) = must_ok(engine.process_stream(&stream));
    assert_eq!(processed.len(), 6);
    assert_eq!(stats.total_input, 6);
    assert!(stats.total_thinned >= 1);
    assert!(stats.thinning_ratio() > 0.0);
    assert!(stats.suppression_ratio() > 0.0);
    assert_eq!(stats.unique_notes.len(), 2);
    assert_eq!(stats.unique_channels.len(), 1);
    assert_eq!(stats.peak_note, Some(60));
    assert!(StreamStatistics::from_processed(&[]).total_input == 0);

    for mode in [
        ChannelFallbackMode::Max,
        ChannelFallbackMode::Mean,
        ChannelFallbackMode::Latest,
        ChannelFallbackMode::SumClamped,
    ] {
        let reduced = ChannelPressureFallbackSummary::reduce(&processed, mode);
        assert_eq!(reduced.mode, mode);
        assert!(!reduced.points.is_empty());
        assert!(reduced.peak_norm >= 0.0 && reduced.peak_norm <= 1.0);
    }

    let lut_direct = must_ok(LutTable::build(
        engine.default_curve(),
        engine.default_deadzone(),
    ));
    assert_eq!(lut_direct.lookup_7bit(127), 127);
    let lut = must_ok(engine.build_default_lut());
    assert_eq!(lut.table_7bit().len(), 128);
    assert_eq!(lut.table_256().len(), 256);
    assert_eq!(lut.lookup_7bit(0), 0);
    assert_eq!(lut.lookup_7bit(127), 127);
    assert!(approx_eq(lut.lookup_normalized(0.5), 0.5, 0.05));

    let diag_direct = must_ok(CurveDiagnostics::analyze(
        engine.default_curve(),
        engine.default_deadzone(),
        65,
    ));
    assert!(diag_direct.is_monotonic());
    let diag = must_ok(engine.diagnose_default_curve(129));
    assert!(diag.is_monotonic());
    assert_eq!(diag.sample_count, 129);
    assert!(diag.deadzone_ratio > 0.0);
    assert!(diag.effective_dynamic_range > 0.9);
}

#[test]
fn presets_snapshot_roundtrip_and_errors() {
    let presets = CurvePreset::builtin_presets();
    assert!(presets.len() >= 10);
    assert_eq!(PresetCategory::Strings.label_zh(), "弦乐");
    assert_eq!(PresetCategory::MpeExpressive.label_zh(), "MPE 表现力");

    let mut engine = PressureCurveEngine::new();
    must_ok(engine.set_sample_rate(96_000.0));
    assert!(approx_eq(engine.sample_rate_hz(), 96_000.0, 1e-6));
    must_ok(engine.set_tick_rate(1920.0));
    assert!(approx_eq(engine.tick_rate_hz(), 1920.0, 1e-6));
    assert_err_zh(engine.set_sample_rate(100.0), "采样率");
    assert_err_zh(engine.set_tick_rate(1.0), "时钟 Tick 速率");

    assert!(engine.preset_ids().len() >= 10);
    assert!(engine.get_preset("strings_vibrato").is_some());
    must_ok(engine.apply_preset("strings_vibrato"));
    assert_err_zh(
        engine.apply_preset("no_such_preset"),
        "未找到指定的压感预设",
    );

    let mut custom = presets[0].clone();
    custom.id = "custom_test".to_string();
    must_ok(engine.register_preset(custom));
    assert!(engine.get_preset("custom_test").is_some());

    let snap = must_ok(engine.export_snapshot());
    let mut restored = PressureCurveEngine::new();
    must_ok(restored.import_snapshot(&snap));
    assert_eq!(restored.default_curve().shape, engine.default_curve().shape);
    assert_eq!(
        restored.default_deadzone().mode,
        engine.default_deadzone().mode
    );
    assert_eq!(
        restored.default_smoothing().kind,
        engine.default_smoothing().kind
    );
    assert_eq!(
        restored.default_thinning().enabled,
        engine.default_thinning().enabled
    );

    let mut tampered = snap.clone();
    tampered.checksum = "0000000000000000".to_string();
    assert_err_zh(restored.import_snapshot(&tampered), "校验和不匹配");

    let mut bad_ver = SnapshotRecord {
        schema_version: 99,
        payload: snap.payload.clone(),
        checksum: snap.checksum.clone(),
    };
    assert_err_zh(restored.import_snapshot(&bad_ver), "不支持的快照架构版本");
    bad_ver.schema_version = 1;
    bad_ver.payload = "invalid_line_without_eq".to_string();
    assert_err_zh(bad_ver.decode(), "校验和不匹配");

    assert_err_zh(engine.process_stream(&[]), "事件流为空");
    let _ =
        must_ok(engine.process_event(must_ok(PolyAftertouchEvent::from_14bit(10, 1, 60, 8000))));
    assert_err_zh(
        engine.process_event(must_ok(PolyAftertouchEvent::from_7bit(5, 1, 60, 40))),
        "事件时间戳非单调递增",
    );
    assert_err_zh(
        PolyAftertouchEvent::from_7bit(0, 16, 60, 10),
        "MIDI 通道超出有效范围",
    );
    assert!(engine.active_voice_count() == 1);
    engine.reset_channel(1);
    assert!(engine.active_voice_count() == 0);
}
