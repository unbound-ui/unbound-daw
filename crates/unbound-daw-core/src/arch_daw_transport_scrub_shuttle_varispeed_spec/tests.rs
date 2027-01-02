use super::*;

fn sine_wave(len: usize, freq_hz: f64, sample_rate_hz: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let phase = 2.0 * std::f64::consts::PI * freq_hz * (i as f64) / sample_rate_hz;
        out.push(phase.sin() as f32);
    }
    out
}

#[test]
fn presets_validate_and_query_by_mode() {
    let registry = match CurvePresetRegistry::with_builtins() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "初始化内置预设失败: {err}");
            return;
        }
    };
    let names = registry.names();
    assert_eq!(names.len(), 3);
    assert!(names.contains(&String::from("shuttle_standard")));
    assert!(names.contains(&String::from("jog_precision")));
    assert!(names.contains(&String::from("tape_spool")));

    let shuttle_names = registry.by_mode(TransportScrubMode::Shuttle);
    assert_eq!(shuttle_names, vec![String::from("shuttle_standard")]);

    let tags = match registry.tags_for("tape_spool") {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "读取标签失败: {err}");
            return;
        }
    };
    assert!(tags.contains("analog"));

    let missing = registry.get("nonexistent");
    assert!(matches!(
        missing,
        Err(ScrubShuttleError::PresetNotFound { .. })
    ));
    if let Err(err) = missing {
        assert!(err.to_string().contains("未找到阻尼预设"));
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.sample_rate_hz = 1_000;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(ScrubShuttleError::InvalidSampleRate { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.dead_zone = 0.8;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidDeadZone { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.max_speed = 128.0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidSpeedBound { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.curve_exponent = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidCurveExponent { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.damping_ratio = 9.0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidDampingRatio { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.inertia_sec = 0.0001;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidInertia { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.reverse_gain_scale = 3.0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidReverseGainScale { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.mute_speed_threshold = 99.0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidMuteThreshold { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.zero_cross_window_frames = 0;
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::InvalidZeroCrossWindow { .. })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.detents.push(ShuttleDetent {
        id: 1,
        label: String::from("重复"),
        target_speed: 0.5,
        snap_half_width: 0.1,
        magnetic_strength: 0.5,
    });
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::DuplicateDetentId { id: 1 })
    ));

    let mut cfg = DampingCurveConfig::canonical_default();
    cfg.detents.push(ShuttleDetent {
        id: 99,
        label: String::from("超界"),
        target_speed: 20.0,
        snap_half_width: 0.1,
        magnetic_strength: 0.5,
    });
    assert!(matches!(
        cfg.validate(),
        Err(ScrubShuttleError::DetentOutOfRange { id: 99, .. })
    ));
}

#[test]
fn detent_constructor_and_registry_reject_bad_inputs() {
    assert!(matches!(
        ShuttleDetent::new(7, "   ", 1.0, 0.1, 0.5),
        Err(ScrubShuttleError::InvalidDetent { id: 7, .. })
    ));
    assert!(matches!(
        ShuttleDetent::new(8, "异常", f64::NAN, 0.1, 0.5),
        Err(ScrubShuttleError::InvalidDetent { id: 8, .. })
    ));
    assert!(matches!(
        ShuttleDetent::new(9, "半宽", 1.0, 3.0, 0.5),
        Err(ScrubShuttleError::InvalidDetent { id: 9, .. })
    ));
    assert!(matches!(
        ShuttleDetent::new(10, "磁力", 1.0, 0.1, 1.5),
        Err(ScrubShuttleError::InvalidDetent { id: 10, .. })
    ));

    let mut reg = CurvePresetRegistry::new();
    assert!(matches!(
        reg.register("  ", DampingCurveConfig::canonical_default(), &[]),
        Err(ScrubShuttleError::EmptyPresetName)
    ));
    let ok = reg.register("dup", DampingCurveConfig::canonical_default(), &["a"]);
    assert!(ok.is_ok());
    assert!(matches!(
        reg.register("dup", DampingCurveConfig::jog_wheel_default(), &["b"]),
        Err(ScrubShuttleError::DuplicatePresetName { .. })
    ));
}

#[test]
fn curve_math_is_monotonic_and_bounded() {
    let kinds = [
        DampingCurveKind::Linear,
        DampingCurveKind::Quadratic,
        DampingCurveKind::Cubic,
        DampingCurveKind::Exponential,
        DampingCurveKind::SCurveSmoothstep,
        DampingCurveKind::HyperbolicTangent,
    ];
    for kind in kinds {
        let mut prev = -0.01;
        for step in 0..=20 {
            let x = step as f64 / 20.0;
            let y = evaluate_normalized_curve(kind, x, 2.5);
            assert!(y >= 0.0 && y <= 1.0);
            assert!(y + 1.0e-9 >= prev);
            prev = y;
        }
        assert!((evaluate_normalized_curve(kind, 0.0, 2.5)).abs() < 1.0e-6);
        assert!((evaluate_normalized_curve(kind, 1.0, 2.5) - 1.0).abs() < 1.0e-6);
    }

    assert_eq!(apply_dead_zone(0.03, 0.05), 0.0);
    assert_eq!(apply_dead_zone(-0.04, 0.05), 0.0);
    assert!(apply_dead_zone(1.0, 0.05) > 0.999);
    assert!(apply_dead_zone(-1.0, 0.05) < -0.999);
}

#[test]
fn engine_maps_detents_and_evaluates_table() {
    let cfg = DampingCurveConfig::canonical_default();
    let engine = match ScrubShuttleEngine::new(cfg, 0, 48_000) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建引擎失败: {err}");
            return;
        }
    };

    assert!(matches!(
        engine.map_input_speed(1.5),
        Err(ScrubShuttleError::InvalidNormalizedInput { .. })
    ));
    assert!(matches!(
        engine.evaluate_curve_table(1),
        Err(ScrubShuttleError::InvalidCurveSteps { steps: 1 })
    ));

    let zero_pt = match engine.map_input_speed(0.02) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "映射死区失败: {err}");
            return;
        }
    };
    assert_eq!(zero_pt.mapped_speed, 0.0);
    assert_eq!(zero_pt.direction, DirectionPolarity::Stopped);
    assert_eq!(zero_pt.snapped_detent_id, Some(3));

    let table = match engine.evaluate_curve_table(41) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "生成曲线表失败: {err}");
            return;
        }
    };
    assert_eq!(table.len(), 41);
    assert!(table[0].mapped_speed < -7.5);
    assert!(table[40].mapped_speed > 7.5);
    assert_eq!(table[20].mapped_speed, 0.0);
}

#[test]
fn engine_steps_reverses_releases_and_records_audit() {
    let pcm = sine_wave(48_000, 440.0, 48_000.0);
    let mut engine =
        match ScrubShuttleEngine::new(DampingCurveConfig::canonical_default(), 0, 48_000) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "创建引擎失败: {err}");
                return;
            }
        };

    for _ in 0..20 {
        let res = engine.step(0.55, 0.01, &pcm);
        assert!(res.is_ok());
    }
    assert!(engine.state().current_speed > 0.5);
    assert_eq!(engine.state().direction, DirectionPolarity::Forward);

    for _ in 0..25 {
        let res = engine.step(-0.6, 0.01, &pcm);
        assert!(res.is_ok());
    }
    assert!(engine.state().current_speed < -0.5);
    assert_eq!(engine.state().direction, DirectionPolarity::Reverse);

    let mut last_plan = None;
    for _ in 0..80 {
        match engine.release_to_stop(0.01, &pcm) {
            Ok(plan) => last_plan = Some(plan),
            Err(err) => {
                assert!(false, "释放停带失败: {err}");
                return;
            }
        }
    }
    assert!(engine.state().current_speed.abs() < 0.05);

    let audit = engine.audit();
    assert_eq!(audit.steps_processed, 125);
    assert!(audit.direction_reversals >= 1);
    assert!(audit.peak_abs_speed > 0.5);
    assert!(audit.total_frames_traversed > 0.0);
    assert!(!audit.mode_counts.is_empty());

    if let Some(plan) = last_plan {
        let rendered = match engine.render_varispeed_block(&pcm, &plan, 128) {
            Ok(buf) => buf,
            Err(err) => {
                assert!(false, "渲染变速音频块失败: {err}");
                return;
            }
        };
        assert_eq!(rendered.len(), 128);
        assert!(
            rendered
                .iter()
                .all(|s| s.is_finite() && *s >= -1.0 && *s <= 1.0)
        );
    }

    engine.set_mode(TransportScrubMode::TapeVarispeed);
    assert_eq!(engine.config().mode, TransportScrubMode::TapeVarispeed);
    engine.reset_audit();
    assert_eq!(engine.audit().steps_processed, 0);
}

#[test]
fn zero_crossing_snap_and_boundary_fade_work() {
    let pcm = sine_wave(4_096, 220.0, 48_000.0);
    let engine = match ScrubShuttleEngine::new(DampingCurveConfig::jog_wheel_default(), 0, 4_096) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建引擎失败: {err}");
            return;
        }
    };

    let snapped = match engine.snap_to_zero_crossing(&pcm, 200) {
        Ok(idx) => idx as usize,
        Err(err) => {
            assert!(false, "过零点吸附失败: {err}");
            return;
        }
    };
    assert!(pcm[snapped].abs() < 0.05);

    let empty_err = engine.snap_to_zero_crossing(&[], 0);
    assert!(matches!(empty_err, Err(ScrubShuttleError::TimelineEmpty)));

    let mut samples = vec![1.0_f32; 64];
    engine.apply_boundary_fade(&mut samples, 16, 16);
    assert!(samples[0] < 0.1);
    assert!((samples[32] - 1.0).abs() < 1.0e-6);
    assert!(samples[63] < 0.1);

    let gain_preserved = compute_audible_gain(2.0, 0.05, 0.9, PitchBehavior::PitchPreserved);
    assert!(gain_preserved > 0.25 && gain_preserved <= 1.0);
    assert_eq!(
        compute_audible_gain(0.01, 0.05, 0.9, PitchBehavior::MuteBelowThreshold),
        0.0
    );
    assert_eq!(
        compute_audible_gain(-2.0, 0.05, 0.8, PitchBehavior::NaturalVarispeed),
        0.8
    );

    assert!(matches!(
        ScrubShuttleState::new(-1.0),
        Err(ScrubShuttleError::InvalidPlayheadFrame { .. })
    ));
    assert!(matches!(
        ScrubShuttleEngine::new(DampingCurveConfig::canonical_default(), 500, 500),
        Err(ScrubShuttleError::InvalidFrameRange { .. })
    ));
}
