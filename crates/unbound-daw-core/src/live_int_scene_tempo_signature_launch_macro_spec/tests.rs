use super::{
    LaunchMacroSpec, LaunchQuantize, MacroAction, MacroActionKind, MacroRegistry, SceneLaunchMode,
    SceneTempoSignatureMacroError, TempoRampCurve, TempoTarget, TimeSignature, TriggerSource,
};

fn build_sample_registry() -> MacroRegistry {
    let mut registry = MacroRegistry::new();
    let _ = registry.register_scene(1);
    let _ = registry.register_scene(2);
    let _ = registry.register_scene(3);
    registry
}

#[test]
fn time_signature_validation_and_metrics() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert!(sig_4_4.is_ok());
    if let Ok(sig) = sig_4_4 {
        assert_eq!(sig.bar_sixteenths(), Ok(16));
        assert_eq!(sig.beat_sixteenths(), Ok(4));
        assert!(!sig.is_compound());
    }

    let sig_6_8 = TimeSignature::new(6, 8);
    assert!(sig_6_8.is_ok());
    if let Ok(sig) = sig_6_8 {
        assert_eq!(sig.bar_sixteenths(), Ok(12));
        assert_eq!(sig.beat_sixteenths(), Ok(2));
        assert!(sig.is_compound());
    }

    let sig_7_8 = TimeSignature::new(7, 8);
    assert!(sig_7_8.is_ok());
    if let Ok(sig) = sig_7_8 {
        assert_eq!(sig.bar_sixteenths(), Ok(14));
        assert!(!sig.is_compound());
    }

    assert_eq!(
        TimeSignature::new(0, 4),
        Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        })
    );
    assert_eq!(
        TimeSignature::new(4, 3),
        Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
    assert_eq!(
        TimeSignature::new(33, 4),
        Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
            numerator: 33,
            denominator: 4,
        })
    );
}

#[test]
fn tempo_ramp_curve_interpolation() {
    let start = 120_000u32;
    let target = 140_000u32;

    assert_eq!(
        TempoRampCurve::Step.interpolate_bpm_millis(start, target, 0),
        Ok(start)
    );
    assert_eq!(
        TempoRampCurve::Step.interpolate_bpm_millis(start, target, 500),
        Ok(start)
    );
    assert_eq!(
        TempoRampCurve::Step.interpolate_bpm_millis(start, target, 1_000),
        Ok(target)
    );
    assert_eq!(
        TempoRampCurve::Linear.interpolate_bpm_millis(start, target, 500),
        Ok(130_000)
    );
    assert_eq!(
        TempoRampCurve::EaseIn.interpolate_bpm_millis(start, target, 500),
        Ok(125_000)
    );
    assert_eq!(
        TempoRampCurve::EaseOut.interpolate_bpm_millis(start, target, 500),
        Ok(135_000)
    );
    assert_eq!(
        TempoRampCurve::SCurve.interpolate_bpm_millis(start, target, 500),
        Ok(130_000)
    );
    assert_eq!(
        TempoRampCurve::Linear.interpolate_bpm_millis(target, start, 250),
        Ok(135_000)
    );
}

#[test]
fn tempo_target_validation_boundaries() {
    assert!(TempoTarget::new(20_000, 0, TempoRampCurve::Step).is_ok());
    assert!(TempoTarget::new(300_000, 256, TempoRampCurve::Linear).is_ok());
    assert_eq!(
        TempoTarget::new(19_999, 0, TempoRampCurve::Step),
        Err(SceneTempoSignatureMacroError::InvalidTempoBpm { bpm_millis: 19_999 })
    );
    assert_eq!(
        TempoTarget::new(300_001, 0, TempoRampCurve::Step),
        Err(SceneTempoSignatureMacroError::InvalidTempoBpm {
            bpm_millis: 300_001
        })
    );
    assert_eq!(
        TempoTarget::new(120_000, 257, TempoRampCurve::Linear),
        Err(SceneTempoSignatureMacroError::InvalidTempoRampBeats { beats: 257 })
    );
}

#[test]
fn launch_quantize_alignment() {
    let sig = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        LaunchQuantize::Immediate.next_trigger_sixteenth(7, &sig),
        Ok(7)
    );
    assert_eq!(
        LaunchQuantize::Sixteenth.next_trigger_sixteenth(7, &sig),
        Ok(7)
    );
    assert_eq!(
        LaunchQuantize::Eighth.next_trigger_sixteenth(7, &sig),
        Ok(8)
    );
    assert_eq!(LaunchQuantize::Beat.next_trigger_sixteenth(5, &sig), Ok(8));
    assert_eq!(
        LaunchQuantize::HalfBar.next_trigger_sixteenth(9, &sig),
        Ok(16)
    );
    assert_eq!(LaunchQuantize::Bar.next_trigger_sixteenth(16, &sig), Ok(16));
    assert_eq!(LaunchQuantize::Bar.next_trigger_sixteenth(17, &sig), Ok(32));
    assert_eq!(
        LaunchQuantize::TwoBars.next_trigger_sixteenth(17, &sig),
        Ok(32)
    );
    assert_eq!(
        LaunchQuantize::FourBars.next_trigger_sixteenth(17, &sig),
        Ok(64)
    );
}

#[test]
fn macro_registry_register_resolve_and_plan_execution() {
    let mut registry = build_sample_registry();
    let target = match TempoTarget::new(128_000, 4, TempoRampCurve::EaseOut) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let sig_3_4 = match TimeSignature::new(3, 4) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let sig_4_4 = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let spec = match LaunchMacroSpec::new(10, "副歌加速变拍", 100, LaunchQuantize::Bar, 250) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_require_running_transport(true)
    .with_trigger(TriggerSource::Pad {
        channel: 1,
        note: 36,
    })
    .with_trigger(TriggerSource::Hotkey {
        key_code: "f5".to_string(),
    })
    .with_action(MacroAction {
        action_id: 2,
        kind: MacroActionKind::LaunchScene {
            scene_id: 2,
            launch_mode: SceneLaunchMode::Trigger,
        },
        offset_beats: 1,
        enabled: true,
    })
    .with_action(MacroAction {
        action_id: 1,
        kind: MacroActionKind::SetTempoAndSignature {
            target,
            signature: sig_3_4,
        },
        offset_beats: 0,
        enabled: true,
    });

    assert_eq!(registry.register_macro(spec), Ok(()));
    assert!(
        registry
            .resolve_trigger(&TriggerSource::Hotkey {
                key_code: "F5".to_string(),
            })
            .is_some()
    );

    let stopped_err = registry.plan_trigger_execution(10, 5, 120_000, sig_4_4, false);
    assert_eq!(
        stopped_err,
        Err(SceneTempoSignatureMacroError::TransportNotRunning)
    );

    let plan = match registry.plan_trigger_execution(10, 5, 120_000, sig_4_4, true) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(plan.macro_id, 10);
    assert_eq!(plan.trigger_sixteenth, 16);
    assert_eq!(plan.resulting_bpm_millis, 128_000);
    assert_eq!(plan.resulting_signature, sig_3_4);
    assert_eq!(plan.events.len(), 2);
    assert_eq!(plan.events[0].action_id, 1);
    assert_eq!(plan.events[0].execute_sixteenth, 16);
    assert_eq!(plan.events[1].action_id, 2);
    assert_eq!(plan.events[1].execute_sixteenth, 20);
}

#[test]
fn macro_registry_rejects_duplicate_triggers_and_missing_scene() {
    let mut registry = build_sample_registry();
    let base_action = MacroAction {
        action_id: 1,
        kind: MacroActionKind::LaunchScene {
            scene_id: 1,
            launch_mode: SceneLaunchMode::Toggle,
        },
        offset_beats: 0,
        enabled: true,
    };

    let m1 = match LaunchMacroSpec::new(1, "宏一", 10, LaunchQuantize::Beat, 0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_trigger(TriggerSource::Pad {
        channel: 1,
        note: 60,
    })
    .with_action(base_action.clone());

    let m2 = match LaunchMacroSpec::new(2, "宏二", 20, LaunchQuantize::Beat, 0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_trigger(TriggerSource::Pad {
        channel: 1,
        note: 60,
    })
    .with_action(base_action);

    assert_eq!(registry.register_macro(m1), Ok(()));
    assert_eq!(
        registry.register_macro(m2),
        Err(SceneTempoSignatureMacroError::DuplicateTriggerBinding {
            trigger_key: "pad:1:60".to_string(),
        })
    );

    let bad_scene = match LaunchMacroSpec::new(3, "无效场景宏", 10, LaunchQuantize::Bar, 0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_action(MacroAction {
        action_id: 1,
        kind: MacroActionKind::LaunchScene {
            scene_id: 99,
            launch_mode: SceneLaunchMode::Trigger,
        },
        offset_beats: 0,
        enabled: true,
    });
    assert_eq!(
        registry.register_macro(bad_scene),
        Err(SceneTempoSignatureMacroError::MissingSceneReference { scene_id: 99 })
    );
}

#[test]
fn macro_registry_detects_follow_chain_cycles() {
    let mut registry = build_sample_registry();
    let m1 = match LaunchMacroSpec::new(1, "链一", 10, LaunchQuantize::Bar, 0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_action(MacroAction {
        action_id: 1,
        kind: MacroActionKind::ChainMacro {
            next_macro_id: 2,
            delay_beats: 4,
        },
        offset_beats: 0,
        enabled: true,
    });

    let m2 = match LaunchMacroSpec::new(2, "链二", 10, LaunchQuantize::Bar, 0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_action(MacroAction {
        action_id: 1,
        kind: MacroActionKind::ChainMacro {
            next_macro_id: 1,
            delay_beats: 4,
        },
        offset_beats: 0,
        enabled: true,
    });

    assert_eq!(registry.register_macro(m1), Ok(()));
    assert_eq!(registry.register_macro(m2), Ok(()));
    assert!(matches!(
        registry.detect_follow_cycles(),
        Err(SceneTempoSignatureMacroError::CycleDetectedInFollowChain { .. })
    ));
    assert!(registry.snapshot().has_follow_cycles);

    assert_eq!(registry.set_action_enabled(2, 1, false), Ok(()));
    assert_eq!(registry.detect_follow_cycles(), Ok(()));
    assert!(!registry.snapshot().has_follow_cycles);
}

#[test]
fn macro_disable_unregister_and_effective_getters() {
    let mut registry = build_sample_registry();
    let t1 = match TempoTarget::new(110_000, 2, TempoRampCurve::Linear) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let t2 = match TempoTarget::new(135_000, 4, TempoRampCurve::SCurve) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let sig_5_4 = match TimeSignature::new(5, 4) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let spec = match LaunchMacroSpec::new(7, "双速过渡", 50, LaunchQuantize::Immediate, 100) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    }
    .with_action(MacroAction {
        action_id: 1,
        kind: MacroActionKind::SetTempo { target: t1 },
        offset_beats: 0,
        enabled: true,
    })
    .with_action(MacroAction {
        action_id: 2,
        kind: MacroActionKind::SetTempoAndSignature {
            target: t2,
            signature: sig_5_4,
        },
        offset_beats: 4,
        enabled: true,
    });

    assert_eq!(spec.effective_tempo_target(), Some(&t2));
    assert_eq!(spec.effective_signature(), Some(&sig_5_4));
    assert_eq!(registry.register_macro(spec), Ok(()));
    assert_eq!(registry.set_macro_enabled(7, false), Ok(()));

    let sig_4_4 = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        registry.plan_trigger_execution(7, 0, 120_000, sig_4_4, true),
        Err(SceneTempoSignatureMacroError::MacroDisabled { macro_id: 7 })
    );

    let snap = registry.snapshot();
    assert_eq!(snap.total_macros, 1);
    assert_eq!(snap.enabled_macros, 0);
    assert_eq!(snap.total_actions, 2);
    assert_eq!(snap.registered_scenes, 3);

    assert!(registry.unregister_macro(7).is_ok());
    assert!(registry.get_macro(7).is_none());
}
