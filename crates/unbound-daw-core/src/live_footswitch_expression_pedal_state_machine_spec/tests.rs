use super::*;

fn base_spec() -> FootswitchSystemSpec {
    FootswitchSystemSpec {
        footswitches: Vec::new(),
        expression_pedals: Vec::new(),
        radio_groups: Vec::new(),
        chords: Vec::new(),
        bindings: Vec::new(),
        max_audit_events: 64,
    }
}

#[test]
fn debounce_rejects_bounce_and_emits_tap() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("fs1", "主开关");
    sw.double_tap_window_ms = 0;
    sw.debounce_ms = 25;
    spec.footswitches.push(sw);
    spec.bindings.push(BindingRoute {
        id: "b1".to_string(),
        source: BindingSource::Footswitch {
            id: "fs1".to_string(),
            gesture: FootswitchGesture::Tap,
        },
        target: BindingTarget::SceneTrigger {
            scene_id: "verse".to_string(),
        },
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert!(engine.sample_footswitch("fs1", true, 10)?.is_empty());
    assert!(engine.sample_footswitch("fs1", false, 20)?.is_empty());
    assert!(engine.tick(34)?.is_empty());

    assert!(engine.sample_footswitch("fs1", true, 40)?.is_empty());
    assert!(engine.tick(64)?.is_empty());
    assert!(engine.tick(65)?.is_empty());

    assert!(engine.sample_footswitch("fs1", false, 100)?.is_empty());
    let actions = engine.tick(125)?;
    assert_eq!(
        actions,
        vec![RoutedAction::SceneTrigger {
            scene_id: "verse".to_string()
        }]
    );
    Ok(())
}

#[test]
fn normally_closed_polarity_flips_input() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("nc1", "常闭踏板");
    sw.polarity = ContactPolarity::NormallyClosed;
    sw.trigger_timing = TriggerTiming::OnPress;
    sw.double_tap_window_ms = 0;
    sw.debounce_ms = 10;
    spec.footswitches.push(sw);
    spec.bindings.push(BindingRoute {
        id: "b_nc".to_string(),
        source: BindingSource::Footswitch {
            id: "nc1".to_string(),
            gesture: FootswitchGesture::Tap,
        },
        target: BindingTarget::BypassToggle {
            target_id: "delay".to_string(),
        },
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert!(engine.sample_footswitch("nc1", true, 10)?.is_empty());
    assert!(engine.tick(30)?.is_empty());

    assert!(engine.sample_footswitch("nc1", false, 50)?.is_empty());
    let actions = engine.tick(60)?;
    assert_eq!(
        actions,
        vec![RoutedAction::BypassToggle {
            target_id: "delay".to_string()
        }]
    );
    Ok(())
}

#[test]
fn double_tap_vs_single_tap_window() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("fs_dt", "双击踏板");
    sw.debounce_ms = 0;
    sw.double_tap_window_ms = 250;
    spec.footswitches.push(sw);
    spec.bindings.push(BindingRoute {
        id: "b_single".to_string(),
        source: BindingSource::Footswitch {
            id: "fs_dt".to_string(),
            gesture: FootswitchGesture::Tap,
        },
        target: BindingTarget::SceneTrigger {
            scene_id: "single".to_string(),
        },
        bypass_stage_lock: false,
    });
    spec.bindings.push(BindingRoute {
        id: "b_double".to_string(),
        source: BindingSource::Footswitch {
            id: "fs_dt".to_string(),
            gesture: FootswitchGesture::DoubleTap,
        },
        target: BindingTarget::LooperRecordOverdub {
            looper_id: "loop_a".to_string(),
        },
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    engine.sample_footswitch("fs_dt", true, 100)?;
    engine.sample_footswitch("fs_dt", false, 120)?;
    assert!(engine.tick(200)?.is_empty());
    engine.sample_footswitch("fs_dt", true, 240)?;
    let actions = engine.sample_footswitch("fs_dt", false, 260)?;
    assert_eq!(
        actions,
        vec![RoutedAction::LooperRecordOverdub {
            looper_id: "loop_a".to_string()
        }]
    );

    engine.sample_footswitch("fs_dt", true, 500)?;
    engine.sample_footswitch("fs_dt", false, 520)?;
    let single_actions = engine.tick(771)?;
    assert_eq!(
        single_actions,
        vec![RoutedAction::SceneTrigger {
            scene_id: "single".to_string()
        }]
    );
    Ok(())
}

#[test]
fn hold_repeat_and_release_events() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("fs_h", "长按踏板");
    sw.debounce_ms = 0;
    sw.hold_threshold_ms = 400;
    sw.hold_repeat_ms = Some(100);
    sw.double_tap_window_ms = 0;
    spec.footswitches.push(sw);
    spec.bindings.push(BindingRoute {
        id: "b_hs".to_string(),
        source: BindingSource::Footswitch {
            id: "fs_h".to_string(),
            gesture: FootswitchGesture::HoldStart,
        },
        target: BindingTarget::BypassToggle {
            target_id: "hold_start".to_string(),
        },
        bypass_stage_lock: false,
    });
    spec.bindings.push(BindingRoute {
        id: "b_hr".to_string(),
        source: BindingSource::Footswitch {
            id: "fs_h".to_string(),
            gesture: FootswitchGesture::HoldRepeat,
        },
        target: BindingTarget::BypassToggle {
            target_id: "hold_repeat".to_string(),
        },
        bypass_stage_lock: false,
    });
    spec.bindings.push(BindingRoute {
        id: "b_hrel".to_string(),
        source: BindingSource::Footswitch {
            id: "fs_h".to_string(),
            gesture: FootswitchGesture::HoldRelease,
        },
        target: BindingTarget::BypassToggle {
            target_id: "hold_release".to_string(),
        },
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert!(engine.sample_footswitch("fs_h", true, 100)?.is_empty());
    assert_eq!(
        engine.tick(500)?,
        vec![RoutedAction::BypassToggle {
            target_id: "hold_start".to_string()
        }]
    );
    assert_eq!(
        engine.tick(600)?,
        vec![RoutedAction::BypassToggle {
            target_id: "hold_repeat".to_string()
        }]
    );
    assert_eq!(
        engine.sample_footswitch("fs_h", false, 650)?,
        vec![RoutedAction::BypassToggle {
            target_id: "hold_release".to_string()
        }]
    );
    Ok(())
}

#[test]
fn radio_group_mutual_exclusion() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut a = FootswitchConfig::momentary_default("a", "A");
    a.debounce_ms = 0;
    a.radio_group_id = Some("rg".to_string());
    let mut b = FootswitchConfig::momentary_default("b", "B");
    b.debounce_ms = 0;
    b.radio_group_id = Some("rg".to_string());
    spec.footswitches.push(a);
    spec.footswitches.push(b);
    spec.radio_groups.push(RadioGroupSpec {
        id: "rg".to_string(),
        member_ids: vec!["a".to_string(), "b".to_string()],
        allow_none_active: false,
        default_active_id: Some("a".to_string()),
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert_eq!(engine.radio_group_active("rg")?, Some("a"));
    assert!(engine.is_switch_latched("a")?);
    assert!(!engine.is_switch_latched("b")?);

    engine.sample_footswitch("b", true, 10)?;
    assert_eq!(engine.radio_group_active("rg")?, Some("b"));
    assert!(!engine.is_switch_latched("a")?);
    assert!(engine.is_switch_latched("b")?);

    engine.sample_footswitch("b", false, 20)?;
    engine.sample_footswitch("b", true, 30)?;
    assert_eq!(engine.radio_group_active("rg")?, Some("b"));
    Ok(())
}

#[test]
fn chord_detection_respects_window() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut a = FootswitchConfig::momentary_default("c1", "C1");
    a.debounce_ms = 0;
    let mut b = FootswitchConfig::momentary_default("c2", "C2");
    b.debounce_ms = 0;
    spec.footswitches.push(a);
    spec.footswitches.push(b);
    spec.chords.push(ChordSpec {
        id: "bank_up".to_string(),
        member_ids: vec!["c1".to_string(), "c2".to_string()],
        window_ms: 80,
    });
    spec.bindings.push(BindingRoute {
        id: "b_chord".to_string(),
        source: BindingSource::Chord {
            id: "bank_up".to_string(),
        },
        target: BindingTarget::SceneTrigger {
            scene_id: "next_bank".to_string(),
        },
        bypass_stage_lock: true,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert!(engine.sample_footswitch("c1", true, 100)?.is_empty());
    assert!(engine.sample_footswitch("c2", true, 200)?.is_empty());
    engine.sample_footswitch("c1", false, 220)?;
    engine.sample_footswitch("c2", false, 220)?;

    assert!(engine.sample_footswitch("c1", true, 300)?.is_empty());
    let actions = engine.sample_footswitch("c2", true, 350)?;
    assert_eq!(
        actions,
        vec![RoutedAction::SceneTrigger {
            scene_id: "next_bank".to_string()
        }]
    );
    Ok(())
}

#[test]
fn calibration_curves_are_monotonic_and_bounded() -> Result<(), FootswitchSpecError> {
    let curves = vec![
        ResponseCurve::Linear,
        ResponseCurve::Logarithmic { strength: 9.0 },
        ResponseCurve::Exponential { exponent: 2.5 },
        ResponseCurve::SCurve { steepness: 8.0 },
        ResponseCurve::LookupTable {
            points: vec![(0.0, 0.0), (0.25, 0.1), (0.75, 0.9), (1.0, 1.0)],
        },
    ];
    for curve in curves {
        curve.validate("test")?;
        let mut prev = -0.001_f64;
        for step in 0..=20 {
            let x = (step as f64) / 20.0;
            let y = curve.evaluate(x);
            assert!((0.0..=1.0).contains(&y));
            assert!(y + 1e-9 >= prev);
            prev = y;
        }
    }
    Ok(())
}

#[test]
fn expression_pedal_hysteresis_slew_and_toe_switch() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut pedal = ExpressionPedalConfig::midi_14bit_default("exp1", "表情踏板");
    pedal.heel_deadzone = 0.0;
    pedal.toe_deadzone = 0.0;
    pedal.hysteresis = 0.05;
    pedal.max_slew_per_sec = 2.0;
    pedal.toe_switch = ToeSwitchConfig {
        enabled: true,
        engage_threshold: 0.9,
        release_threshold: 0.8,
    };
    spec.expression_pedals.push(pedal);
    spec.bindings.push(BindingRoute {
        id: "b_exp".to_string(),
        source: BindingSource::ExpressionPedal {
            id: "exp1".to_string(),
        },
        target: BindingTarget::MacroParameter {
            macro_id: "filter_cutoff".to_string(),
            min_value: 200.0,
            max_value: 8200.0,
        },
        bypass_stage_lock: false,
    });
    spec.bindings.push(BindingRoute {
        id: "b_toe_on".to_string(),
        source: BindingSource::ToeSwitch {
            pedal_id: "exp1".to_string(),
            engaged: true,
        },
        target: BindingTarget::BypassToggle {
            target_id: "wah".to_string(),
        },
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    engine.sample_expression_pedal("exp1", 16383, 0)?;
    let step1 = engine.tick(250)?;
    assert_eq!(step1.len(), 1);
    assert!((engine.pedal_value("exp1")? - 0.5).abs() < 1e-6);

    let step2 = engine.tick(500)?;
    assert!(step2.iter().any(|a| matches!(
        a,
        RoutedAction::BypassToggle { target_id } if target_id == "wah"
    )));
    assert!(engine.pedal_toe_engaged("exp1")?);

    engine.sample_expression_pedal("exp1", 15800, 510)?;
    assert!(engine.tick(520)?.is_empty());
    assert!(engine.pedal_toe_engaged("exp1")?);

    engine.sample_expression_pedal("exp1", 10000, 600)?;
    engine.tick(1000)?;
    assert!(!engine.pedal_toe_engaged("exp1")?);
    Ok(())
}

#[test]
fn tap_tempo_stage_lock_and_fault_detection() -> Result<(), FootswitchSpecError> {
    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("tap", "节拍踏板");
    sw.debounce_ms = 0;
    sw.double_tap_window_ms = 0;
    sw.stuck_timeout_ms = 1000;
    sw.disconnect_timeout_ms = 2000;
    spec.footswitches.push(sw);
    spec.bindings.push(BindingRoute {
        id: "b_tap".to_string(),
        source: BindingSource::Footswitch {
            id: "tap".to_string(),
            gesture: FootswitchGesture::Tap,
        },
        target: BindingTarget::TapTempoSample,
        bypass_stage_lock: false,
    });

    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    engine.sample_footswitch("tap", true, 0)?;
    let first = engine.sample_footswitch("tap", false, 10)?;
    assert_eq!(
        first,
        vec![RoutedAction::TapTempoSample { bpm_estimate: None }]
    );

    engine.sample_footswitch("tap", true, 500)?;
    let second = engine.sample_footswitch("tap", false, 510)?;
    assert_eq!(
        second,
        vec![RoutedAction::TapTempoSample {
            bpm_estimate: Some(120.0)
        }]
    );

    engine.set_stage_lock(true);
    engine.sample_footswitch("tap", true, 1000)?;
    assert!(engine.sample_footswitch("tap", false, 1010)?.is_empty());
    assert_eq!(engine.summary().total_actions_blocked_by_lock, 1);

    engine.sample_footswitch("tap", true, 1100)?;
    engine.tick(2150)?;
    assert_eq!(engine.device_health("tap")?, DeviceHealth::StuckPressed);

    engine.tick(3200)?;
    assert_eq!(engine.device_health("tap")?, DeviceHealth::Disconnected);
    assert_eq!(engine.summary().faulted_devices, 1);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_pedal = ExpressionPedalConfig::midi_14bit_default("p1", "坏踏板");
    bad_pedal.heel_min = 10000;
    bad_pedal.toe_max = 5000;
    let err = bad_pedal.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("校准配置无效"));
    }

    let bad_lut = ResponseCurve::LookupTable {
        points: vec![(0.0, 0.0), (0.5, 0.4), (0.4, 0.8), (1.0, 1.0)],
    };
    let err = bad_lut.validate("p1");
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("严格递增"));
    }

    let mut bad_spec = base_spec();
    bad_spec.bindings.push(BindingRoute {
        id: "b_missing".to_string(),
        source: BindingSource::Footswitch {
            id: "missing_fs".to_string(),
            gesture: FootswitchGesture::Tap,
        },
        target: BindingTarget::TapTempoSample,
        bypass_stage_lock: false,
    });
    let err = FootswitchRuntimeEngine::new(bad_spec);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("不存在的"));
    }
}

#[test]
fn metadata_helpers_and_audit_log_work() -> Result<(), FootswitchSpecError> {
    assert_eq!(spec_version(), 1);
    assert_eq!(midi_14bit_max(), 16383);
    let disabled = ToeSwitchConfig::disabled();
    assert!(!disabled.enabled);
    disabled.validate("exp_disabled")?;
    assert_ne!(FootswitchGesture::ChordTriggered, FootswitchGesture::Tap);

    let mut spec = base_spec();
    let mut sw = FootswitchConfig::momentary_default("fs_meta", "元信息开关");
    sw.debounce_ms = 0;
    sw.double_tap_window_ms = 0;
    spec.footswitches.push(sw);
    let mut engine = FootswitchRuntimeEngine::new(spec)?;
    assert!(!engine.is_stage_locked());
    engine.set_stage_lock(true);
    assert!(engine.is_stage_locked());
    engine.tick(42)?;
    assert_eq!(engine.current_time_ms(), 42);
    assert!(!engine.audit_log().is_empty());
    Ok(())
}
