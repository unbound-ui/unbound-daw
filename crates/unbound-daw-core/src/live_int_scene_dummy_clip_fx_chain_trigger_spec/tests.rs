use super::*;

fn make_filter_chain() -> FxChainSpec {
    let mut parameters = BTreeMap::new();
    parameters.insert(
        "cutoff".to_string(),
        FxParameterSpec {
            param_id: "cutoff".to_string(),
            label: "低通截止频率".to_string(),
            min_value: 200.0,
            max_value: 20000.0,
            default_value: 10100.0,
            bypass_threshold: Some(0.05),
            smooth_time_ms: 12.0,
        },
    );
    parameters.insert(
        "wet".to_string(),
        FxParameterSpec {
            param_id: "wet".to_string(),
            label: "混响干湿比".to_string(),
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.2,
            bypass_threshold: None,
            smooth_time_ms: 8.0,
        },
    );
    FxChainSpec {
        chain_id: "fx_main".to_string(),
        track_id: "trk_synth".to_string(),
        label: "主合成器效果链".to_string(),
        bypassed: false,
        parameters,
    }
}

fn make_sweep_clip(
    id: &str,
    priority: u8,
    q: LaunchQuantization,
    loop_mode: EnvelopeLoopMode,
    group: Option<&str>,
    target_end: f64,
) -> DummyClipSpec {
    DummyClipSpec {
        clip_id: id.to_string(),
        label: format!("扫描片段-{}", id),
        track_id: "trk_synth".to_string(),
        length_beats: 4.0,
        quantization: q,
        retrigger_policy: RetriggerPolicy::RestartFromZero,
        priority,
        exclusive_group: group.map(str::to_string),
        fade_in_beats: 0.0,
        fade_out_beats: 0.0,
        follow_action: FollowActionKind::None,
        lanes: vec![EnvelopeLane {
            chain_id: "fx_main".to_string(),
            param_id: "cutoff".to_string(),
            loop_mode,
            length_beats: 4.0,
            points: vec![
                EnvelopePoint {
                    beat_offset: 0.0,
                    normalized_value: 0.0,
                    curve: EnvelopeCurveKind::Linear,
                },
                EnvelopePoint {
                    beat_offset: 4.0,
                    normalized_value: target_end,
                    curve: EnvelopeCurveKind::Linear,
                },
            ],
            blend_weight: 1.0,
            restore_on_stop: true,
        }],
    }
}

#[test]
fn test_register_and_chinese_errors() {
    let mut engine = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok();
    assert!(engine.is_some());
    let Some(ref mut eng) = engine else {
        return;
    };
    let bad_chain = FxChainSpec {
        chain_id: " ".to_string(),
        track_id: "trk_1".to_string(),
        label: "无效链".to_string(),
        bypassed: false,
        parameters: BTreeMap::new(),
    };
    let err = eng.register_fx_chain(bad_chain).err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不能为空"));
    }

    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());
    let dup = eng.register_fx_chain(make_filter_chain()).err();
    assert!(dup.is_some());
    if let Some(e) = dup {
        assert!(e.to_string().contains("效果链已存在"));
    }

    let missing_clip_err = eng.trigger_clip("unknown", 0, None).err();
    assert!(missing_clip_err.is_some());
    if let Some(e) = missing_clip_err {
        assert!(e.to_string().contains("未找到哑片段"));
    }
}

#[test]
fn test_quantized_arm_and_envelope_curves() {
    let Some(mut eng) = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok() else {
        return;
    };
    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());
    let clip = make_sweep_clip(
        "c_bar",
        10,
        LaunchQuantization::Bar,
        EnvelopeLoopMode::OneShot,
        None,
        1.0,
    );
    assert!(eng.register_dummy_clip(clip).is_ok());

    let launch = eng.trigger_clip("c_bar", 500, None).ok();
    assert_eq!(launch, Some(3840));
    assert_eq!(eng.summary().armed_count, 1);

    let mid = eng.advance_to(3840 + 1920).ok();
    assert!(mid.is_some());
    if let Some(map) = mid {
        let key = ("fx_main".to_string(), "cutoff".to_string());
        let val = map.get(&key);
        assert!(val.is_some());
        if let Some(target) = val {
            assert!((target.normalized_value - 0.5).abs() < 1e-6);
            assert!(!target.is_bypassed_by_threshold);
        }
    }

    let step_lane = EnvelopeLane {
        chain_id: "fx_main".to_string(),
        param_id: "wet".to_string(),
        loop_mode: EnvelopeLoopMode::PingPong,
        length_beats: 2.0,
        points: vec![
            EnvelopePoint {
                beat_offset: 0.0,
                normalized_value: 0.2,
                curve: EnvelopeCurveKind::StepHold,
            },
            EnvelopePoint {
                beat_offset: 2.0,
                normalized_value: 0.8,
                curve: EnvelopeCurveKind::SmoothStep,
            },
        ],
        blend_weight: 1.0,
        restore_on_stop: false,
    };
    assert!((step_lane.sample_at_beat(1.0) - 0.2).abs() < 1e-6);
    assert!((step_lane.sample_at_beat(2.0) - 0.8).abs() < 1e-6);
}

#[test]
fn test_loop_ping_pong_and_one_shot_follow_action() {
    let Some(mut eng) = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok() else {
        return;
    };
    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());

    let mut clip1 = make_sweep_clip(
        "c1",
        5,
        LaunchQuantization::Immediate,
        EnvelopeLoopMode::OneShot,
        None,
        1.0,
    );
    clip1.follow_action = FollowActionKind::TriggerClip("c2".to_string());

    let clip2 = make_sweep_clip(
        "c2",
        5,
        LaunchQuantization::Immediate,
        EnvelopeLoopMode::Loop,
        None,
        0.8,
    );
    assert!(eng.register_dummy_clip(clip1).is_ok());
    assert!(eng.register_dummy_clip(clip2).is_ok());

    assert!(eng.trigger_clip("c1", 0, None).is_ok());
    assert!(eng.advance_to(3840).is_ok());
    assert!(!eng.active_clips().contains_key("c1"));
    assert!(eng.active_clips().contains_key("c2"));

    assert!(eng.advance_to(3840 + 1920).is_ok());
    let eval = eng.evaluate_at(3840 + 1920);
    let key = ("fx_main".to_string(), "cutoff".to_string());
    if let Some(target) = eval.get(&key) {
        assert!((target.normalized_value - 0.4).abs() < 1e-6);
    }
}

#[test]
fn test_exclusive_group_preempt_and_scene_reject_conflict() {
    let Some(mut eng) = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok() else {
        return;
    };
    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());
    assert!(
        eng.register_dummy_clip(make_sweep_clip(
            "a",
            1,
            LaunchQuantization::Immediate,
            EnvelopeLoopMode::Loop,
            Some("grp_filter"),
            0.4,
        ))
        .is_ok()
    );
    assert!(
        eng.register_dummy_clip(make_sweep_clip(
            "b",
            2,
            LaunchQuantization::Immediate,
            EnvelopeLoopMode::Loop,
            Some("grp_filter"),
            0.9,
        ))
        .is_ok()
    );

    assert!(eng.trigger_clip("a", 0, None).is_ok());
    assert!(eng.trigger_clip("b", 100, None).is_ok());
    assert!(!eng.active_clips().contains_key("a"));
    assert!(eng.active_clips().contains_key("b"));

    let conflict_scene = SceneTriggerSpec {
        scene_id: "sc_bad".to_string(),
        label: "冲突场景".to_string(),
        clip_ids: vec!["a".to_string(), "b".to_string()],
        quantization: LaunchQuantization::Immediate,
        conflict_resolution: ConflictResolution::Reject,
        auto_stop_other_scenes: false,
        restore_unmapped_baselines: false,
    };
    assert!(eng.register_scene(conflict_scene).is_ok());
    let res = eng.trigger_scene("sc_bad", 200).err();
    assert!(res.is_some());
    if let Some(e) = res {
        assert!(e.to_string().contains("冲突"));
    }
}

#[test]
fn test_scene_priority_and_average_blend_and_panic_clear() {
    let Some(mut eng) = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok() else {
        return;
    };
    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());
    assert!(
        eng.register_dummy_clip(make_sweep_clip(
            "low",
            1,
            LaunchQuantization::Immediate,
            EnvelopeLoopMode::Loop,
            None,
            0.2,
        ))
        .is_ok()
    );
    assert!(
        eng.register_dummy_clip(make_sweep_clip(
            "high",
            10,
            LaunchQuantization::Immediate,
            EnvelopeLoopMode::Loop,
            None,
            1.0,
        ))
        .is_ok()
    );

    let sc_prio = SceneTriggerSpec {
        scene_id: "sc_prio".to_string(),
        label: "优先级场景".to_string(),
        clip_ids: vec!["low".to_string(), "high".to_string()],
        quantization: LaunchQuantization::Immediate,
        conflict_resolution: ConflictResolution::HigherPriority,
        auto_stop_other_scenes: true,
        restore_unmapped_baselines: true,
    };
    let sc_blend = SceneTriggerSpec {
        scene_id: "sc_blend".to_string(),
        label: "均值混合场景".to_string(),
        clip_ids: vec!["low".to_string(), "high".to_string()],
        quantization: LaunchQuantization::Immediate,
        conflict_resolution: ConflictResolution::AverageBlend,
        auto_stop_other_scenes: true,
        restore_unmapped_baselines: false,
    };
    assert!(eng.register_scene(sc_prio).is_ok());
    assert!(eng.register_scene(sc_blend).is_ok());

    assert!(eng.trigger_scene("sc_prio", 0).is_ok());
    let eval_prio = eng.evaluate_at(1920);
    let key = ("fx_main".to_string(), "cutoff".to_string());
    if let Some(target) = eval_prio.get(&key) {
        assert!((target.normalized_value - 0.5).abs() < 1e-6);
    }

    assert!(eng.trigger_scene("sc_blend", 0).is_ok());
    let eval_blend = eng.evaluate_at(1920);
    if let Some(target) = eval_blend.get(&key) {
        assert!((target.normalized_value - 0.3).abs() < 1e-6);
        assert_eq!(target.contributing_clips.len(), 2);
    }

    eng.set_locked(true, 10);
    assert!(eng.trigger_clip("low", 20, None).is_err());
    eng.set_locked(false, 30);

    let cleared = eng.panic_clear_all(40);
    assert_eq!(cleared, 2);
    assert_eq!(eng.summary().playing_count, 0);
}

#[test]
fn test_fade_out_stopping_and_non_monotonic_guard() {
    let Some(mut eng) = DummyClipFxTriggerEngine::new(EngineConfig::default()).ok() else {
        return;
    };
    assert!(eng.register_fx_chain(make_filter_chain()).is_ok());
    let mut clip = make_sweep_clip(
        "fade_clip",
        3,
        LaunchQuantization::Immediate,
        EnvelopeLoopMode::Loop,
        None,
        1.0,
    );
    clip.fade_in_beats = 1.0;
    clip.fade_out_beats = 1.0;
    assert!(eng.register_dummy_clip(clip).is_ok());

    assert!(eng.trigger_clip("fade_clip", 0, None).is_ok());
    assert!(eng.advance_to(960).is_ok());
    assert!(eng.stop_clip("fade_clip", 960).is_ok());
    assert_eq!(eng.summary().stopping_count, 1);

    assert!(eng.advance_to(960 + 960).is_ok());
    assert_eq!(eng.summary().stopping_count, 0);

    let back_err = eng.advance_to(100).err();
    assert!(back_err.is_some());
    if let Some(e) = back_err {
        assert!(e.to_string().contains("单调递增"));
    }
}

#[test]
fn test_deterministic_fingerprint_and_audit_cap() {
    let cfg = EngineConfig {
        max_audit_events: 3,
        ..EngineConfig::default()
    };
    let Some(mut e1) = DummyClipFxTriggerEngine::new(cfg.clone()).ok() else {
        return;
    };
    let Some(mut e2) = DummyClipFxTriggerEngine::new(cfg).ok() else {
        return;
    };
    assert!(e1.register_fx_chain(make_filter_chain()).is_ok());
    assert!(e2.register_fx_chain(make_filter_chain()).is_ok());
    let clip = make_sweep_clip(
        "fp_clip",
        5,
        LaunchQuantization::Beat,
        EnvelopeLoopMode::Loop,
        None,
        0.5,
    );
    assert!(e1.register_dummy_clip(clip.clone()).is_ok());
    assert!(e2.register_dummy_clip(clip).is_ok());

    assert!(e1.trigger_clip("fp_clip", 0, None).is_ok());
    assert!(e2.trigger_clip("fp_clip", 0, None).is_ok());
    e1.set_locked(true, 10);
    e2.set_locked(true, 10);
    e1.set_locked(false, 20);
    e2.set_locked(false, 20);
    e1.set_locked(true, 30);
    e2.set_locked(true, 30);

    assert_eq!(e1.audit_events().len(), 3);
    assert_eq!(e1.summary().fingerprint, e2.summary().fingerprint);
    assert!(e1.summary().current_tick == 0);
}
