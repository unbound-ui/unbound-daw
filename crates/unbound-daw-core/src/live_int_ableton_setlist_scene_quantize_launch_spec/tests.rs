use super::{
    ClipSlotSpec, EmptySlotBehavior, FollowActionKind, FollowActionRule, LaunchMode,
    LaunchQuantization, LegatoConfig, SceneLaunchError, SceneLaunchGridEngine, SceneSpec,
    SlotContent, TimeSignature, TrackPlaybackStatus,
};

fn build_base_engine(global_quant: LaunchQuantization) -> SceneLaunchGridEngine {
    let sig = TimeSignature::new(4, 4).unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
    });
    let mut engine =
        SceneLaunchGridEngine::new(960, 120.0, sig, global_quant).unwrap_or_else(|err| {
            loop {
                let _ = err;
            }
        });
    let _ = engine.register_track(1);
    let _ = engine.register_track(2);
    let _ = engine.register_track(3);
    engine
}

fn simple_clip(clip_id: u64, length_ticks: u64) -> ClipSlotSpec {
    ClipSlotSpec {
        clip_id,
        length_ticks,
        loop_enabled: true,
        launch_mode: None,
        quantization_override: None,
        legato: None,
    }
}

#[test]
fn quantization_grid_ticks_and_next_boundary() {
    let sig = TimeSignature::new(4, 4).unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
    });
    assert_eq!(LaunchQuantization::None.grid_ticks(960, sig), 0);
    assert_eq!(LaunchQuantization::Sixteenth.grid_ticks(960, sig), 240);
    assert_eq!(LaunchQuantization::Eighth.grid_ticks(960, sig), 480);
    assert_eq!(LaunchQuantization::Beat.grid_ticks(960, sig), 960);
    assert_eq!(LaunchQuantization::Bar1.grid_ticks(960, sig), 3840);
    assert_eq!(LaunchQuantization::Bars2.grid_ticks(960, sig), 7680);
    assert_eq!(LaunchQuantization::Bars4.grid_ticks(960, sig), 15360);
    assert_eq!(LaunchQuantization::Bars8.grid_ticks(960, sig), 30720);

    assert_eq!(LaunchQuantization::Bar1.next_launch_tick(0, 960, sig), 0);
    assert_eq!(
        LaunchQuantization::Bar1.next_launch_tick(1000, 960, sig),
        3840
    );
    assert_eq!(
        LaunchQuantization::Beat.next_launch_tick(1000, 960, sig),
        1920
    );
    assert_eq!(
        LaunchQuantization::None.next_launch_tick(1234, 960, sig),
        1234
    );
    assert_eq!(
        LaunchQuantization::resolve(LaunchQuantization::Bar1, Some(LaunchQuantization::Eighth)),
        LaunchQuantization::Eighth
    );
    assert_eq!(LaunchQuantization::Bars4.label_zh(), "四小节");
}

#[test]
fn scene_launch_empty_slot_keep_vs_remove_stop_button() {
    let mut engine = build_base_engine(LaunchQuantization::Bar1);
    let mut scene_a = SceneSpec::new(0, "主歌");
    scene_a
        .slots
        .insert(1, SlotContent::Clip(simple_clip(101, 3840)));
    scene_a
        .slots
        .insert(2, SlotContent::Clip(simple_clip(102, 3840)));
    scene_a
        .slots
        .insert(3, SlotContent::Clip(simple_clip(103, 3840)));
    assert!(engine.insert_scene(scene_a).is_ok());

    let mut scene_b = SceneSpec::new(1, "桥段");
    scene_b
        .slots
        .insert(1, SlotContent::Clip(simple_clip(201, 3840)));
    scene_b
        .slots
        .insert(2, SlotContent::Empty(EmptySlotBehavior::KeepStopButton));
    scene_b
        .slots
        .insert(3, SlotContent::Empty(EmptySlotBehavior::RemoveStopButton));
    assert!(engine.insert_scene(scene_b).is_ok());

    assert!(engine.launch_scene(0).is_ok());
    let first = engine.advance_to_tick(480, 1);
    assert!(first.is_ok());
    assert!(matches!(
        engine.track_status(1),
        Some(TrackPlaybackStatus::Playing { clip_id: 101, .. })
    ));
    assert!(matches!(
        engine.track_status(2),
        Some(TrackPlaybackStatus::Playing { clip_id: 102, .. })
    ));
    assert!(matches!(
        engine.track_status(3),
        Some(TrackPlaybackStatus::Playing { clip_id: 103, .. })
    ));

    assert!(engine.launch_scene(1).is_ok());
    assert!(engine.queued_event(1).is_some());
    assert_eq!(engine.queued_event(1).map(|ev| ev.trigger_tick), Some(3840));
    let second = engine.advance_to_tick(3840, 1);
    assert!(second.is_ok());
    assert!(matches!(
        engine.track_status(1),
        Some(TrackPlaybackStatus::Playing { clip_id: 201, .. })
    ));
    assert_eq!(engine.track_status(2), Some(&TrackPlaybackStatus::Stopped));
    assert!(matches!(
        engine.track_status(3),
        Some(TrackPlaybackStatus::Playing { clip_id: 103, .. })
    ));
}

#[test]
fn legato_phase_continuity_across_scene_switch() {
    let mut engine = build_base_engine(LaunchQuantization::Beat);
    engine.set_global_legato(LegatoConfig {
        enabled: true,
        preserve_loop_phase: true,
    });

    let mut scene_a = SceneSpec::new(0, "段落A");
    scene_a
        .slots
        .insert(1, SlotContent::Clip(simple_clip(10, 7680)));
    let mut scene_b = SceneSpec::new(1, "段落B");
    scene_b
        .slots
        .insert(1, SlotContent::Clip(simple_clip(20, 3840)));
    assert!(engine.insert_scene(scene_a).is_ok());
    assert!(engine.insert_scene(scene_b).is_ok());

    assert!(engine.launch_scene(0).is_ok());
    assert!(engine.advance_to_tick(1500, 0).is_ok());
    assert!(engine.launch_scene(1).is_ok());
    assert!(engine.advance_to_tick(1920, 0).is_ok());

    match engine.track_status(1) {
        Some(TrackPlaybackStatus::Playing {
            clip_id,
            playhead_ticks,
            legato_inherited,
            ..
        }) => {
            assert_eq!(*clip_id, 20);
            assert_eq!(*playhead_ticks, 1920);
            assert!(*legato_inherited);
        }
        other => assert!(other.is_some() && false),
    }
    assert_eq!(engine.audit_summary().total_legato_handoffs, 1);
}

#[test]
fn launch_modes_toggle_gate_and_repeat() {
    let mut engine = build_base_engine(LaunchQuantization::None);
    assert!(engine.set_repeat_interval_ticks(240).is_ok());

    let mut scene = SceneSpec::new(0, "模式测试");
    let mut toggle_clip = simple_clip(1, 3840);
    toggle_clip.launch_mode = Some(LaunchMode::Toggle);
    scene.slots.insert(1, SlotContent::Clip(toggle_clip));

    let mut gate_clip = simple_clip(2, 3840);
    gate_clip.launch_mode = Some(LaunchMode::Gate);
    scene.slots.insert(2, SlotContent::Clip(gate_clip));

    let mut repeat_clip = simple_clip(3, 3840);
    repeat_clip.launch_mode = Some(LaunchMode::Repeat);
    scene.slots.insert(3, SlotContent::Clip(repeat_clip));
    assert!(engine.insert_scene(scene).is_ok());

    assert!(engine.launch_slot(1, 0).is_ok());
    assert!(engine.advance_to_tick(100, 0).is_ok());
    assert!(matches!(
        engine.track_status(1),
        Some(TrackPlaybackStatus::Playing { clip_id: 1, .. })
    ));
    assert!(engine.launch_slot(1, 0).is_ok());
    assert!(engine.advance_to_tick(100, 0).is_ok());
    assert_eq!(engine.track_status(1), Some(&TrackPlaybackStatus::Stopped));

    assert!(engine.launch_slot(2, 0).is_ok());
    assert!(engine.advance_to_tick(300, 0).is_ok());
    assert!(engine.release_slot(2, 0).is_ok());
    assert!(engine.advance_to_tick(300, 0).is_ok());
    assert!(matches!(
        engine.track_status(2),
        Some(TrackPlaybackStatus::GatePaused {
            clip_id: 2,
            paused_phase_ticks: 200,
            ..
        })
    ));

    assert!(engine.launch_slot(3, 0).is_ok());
    assert!(engine.advance_to_tick(800, 0).is_ok());
    let summary = engine.audit_summary();
    assert!(summary.action_counts.get("重复触发").copied().unwrap_or(0) >= 2);
}

#[test]
fn follow_action_switches_scene_tempo_and_time_signature() {
    let mut engine = build_base_engine(LaunchQuantization::None);
    let mut scene_0 = SceneSpec::new(0, "引子");
    scene_0.tempo_bpm = Some(128.0);
    scene_0.time_signature = Some(TimeSignature::new(4, 4).unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
    }));
    scene_0.follow_action = Some(FollowActionRule {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        after_sixteenths: 0,
        action_a: FollowActionKind::Next,
        chance_a: 100,
        action_b: FollowActionKind::Stop,
        chance_b: 0,
    });
    scene_0
        .slots
        .insert(1, SlotContent::Clip(simple_clip(11, 3840)));

    let mut scene_1 = SceneSpec::new(1, "副歌");
    scene_1.tempo_bpm = Some(140.0);
    scene_1.time_signature = Some(TimeSignature::new(7, 8).unwrap_or(TimeSignature {
        numerator: 7,
        denominator: 8,
    }));
    scene_1
        .slots
        .insert(1, SlotContent::Clip(simple_clip(22, 3360)));

    assert!(engine.insert_scene(scene_0).is_ok());
    assert!(engine.insert_scene(scene_1).is_ok());
    assert!(engine.launch_scene(0).is_ok());

    let transitions = engine.advance_to_tick(3840, 42);
    assert!(transitions.is_ok());
    assert_eq!(engine.active_scene(), Some(1));
    assert!((engine.tempo_bpm() - 140.0).abs() < f64::EPSILON);
    assert_eq!(engine.time_signature().numerator, 7);
    assert_eq!(engine.time_signature().denominator, 8);
    assert_eq!(engine.audit_summary().total_follow_jumps, 1);
    assert!(
        engine
            .audit_summary()
            .fingerprint
            .starts_with("scene-qlaunch-v1:")
    );
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_bpm = SceneLaunchGridEngine::new(
        960,
        5.0,
        TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        LaunchQuantization::Bar1,
    );
    match bad_bpm {
        Err(SceneLaunchError::InvalidTempoBpm { .. }) => {}
        Err(other) => assert!(format!("{other}").contains("曲目速度")),
        Ok(_) => assert!(bad_bpm.is_err()),
    }

    let bad_sig = TimeSignature::new(3, 6);
    assert!(bad_sig.is_err());
    let msg = bad_sig.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("拍号无效"));

    let mut engine = build_base_engine(LaunchQuantization::Bar1);
    let mut bad_scene = SceneSpec::new(0, "无效场景");
    bad_scene.follow_action = Some(FollowActionRule {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        after_sixteenths: 0,
        action_a: FollowActionKind::Next,
        chance_a: 60,
        action_b: FollowActionKind::Stop,
        chance_b: 30,
    });
    let res = engine.insert_scene(bad_scene);
    assert!(matches!(
        res,
        Err(SceneLaunchError::InvalidFollowActionChance { .. })
    ));
    let chance_msg = res.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(chance_msg.contains("后续动作概率配置无效"));

    assert!(matches!(engine.advance_to_tick(0, 0), Ok(_)));
    assert!(matches!(
        engine.launch_scene(99),
        Err(SceneLaunchError::SceneNotFound { scene_index: 99 })
    ));
}
