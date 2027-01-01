use super::{
    ClipPlayState, ClipQuantizationOverride, ClipSlotSpec, FollowActionKind, FollowActionSpec,
    FollowActionTarget, LaunchEvent, LaunchMode, LaunchQuantization, LaunchSpecError,
    LiveLaunchEngine, TimeSignature, compute_legato_offset,
};

fn sample_clip(
    name: &str,
    length_beats: f64,
    looping: bool,
    legato: bool,
    launch_mode: LaunchMode,
    quantization_override: ClipQuantizationOverride,
    follow_action: Option<FollowActionSpec>,
) -> ClipSlotSpec {
    ClipSlotSpec {
        name: name.to_string(),
        length_beats,
        looping,
        legato,
        launch_mode,
        quantization_override,
        follow_action,
    }
}

fn time_sig_4_4() -> Result<TimeSignature, LaunchSpecError> {
    TimeSignature::new(4, 4)
}

#[test]
fn quantization_grid_intervals_and_labels() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    assert_eq!(ts44.beats_per_bar(), 4.0);
    assert_eq!(LaunchQuantization::None.interval_beats(ts44), None);
    assert_eq!(
        LaunchQuantization::Sixteenth.interval_beats(ts44),
        Some(0.25)
    );
    assert_eq!(LaunchQuantization::Eighth.interval_beats(ts44), Some(0.5));
    assert_eq!(LaunchQuantization::OneBeat.interval_beats(ts44), Some(1.0));
    assert_eq!(LaunchQuantization::OneBar.interval_beats(ts44), Some(4.0));
    assert_eq!(LaunchQuantization::TwoBars.interval_beats(ts44), Some(8.0));
    assert_eq!(
        LaunchQuantization::FourBars.interval_beats(ts44),
        Some(16.0)
    );

    let ts68 = TimeSignature::new(6, 8)?;
    assert_eq!(ts68.beats_per_bar(), 3.0);
    assert_eq!(LaunchQuantization::OneBar.interval_beats(ts68), Some(3.0));
    assert_eq!(LaunchQuantization::TwoBars.interval_beats(ts68), Some(6.0));
    assert_eq!(
        LaunchQuantization::FourBars.interval_beats(ts68),
        Some(12.0)
    );

    assert_eq!(LaunchQuantization::None.label_zh(), "无量化");
    assert_eq!(LaunchQuantization::Sixteenth.label_zh(), "十六分音符");
    assert_eq!(LaunchQuantization::Eighth.label_zh(), "八分音符");
    assert_eq!(LaunchQuantization::OneBeat.label_zh(), "一拍");
    assert_eq!(LaunchQuantization::OneBar.label_zh(), "一小节");
    assert_eq!(LaunchQuantization::TwoBars.label_zh(), "两小节");
    assert_eq!(LaunchQuantization::FourBars.label_zh(), "四小节");

    assert_eq!(LaunchMode::Trigger.label_zh(), "触发");
    assert_eq!(LaunchMode::Gate.label_zh(), "门限");
    assert_eq!(LaunchMode::Toggle.label_zh(), "切换");
    assert_eq!(LaunchMode::Repeat.label_zh(), "重复");

    assert_eq!(FollowActionKind::None.label_zh(), "无动作");
    assert_eq!(FollowActionKind::Stop.label_zh(), "停止音轨");
    assert_eq!(FollowActionKind::PlayAgain.label_zh(), "重播当前乐句");
    assert_eq!(FollowActionKind::NextClip.label_zh(), "下一乐句");
    assert_eq!(FollowActionKind::PreviousClip.label_zh(), "上一乐句");
    assert_eq!(FollowActionKind::FirstClip.label_zh(), "首个乐句");
    assert_eq!(FollowActionKind::LastClip.label_zh(), "末尾乐句");
    assert_eq!(FollowActionKind::AnyClip.label_zh(), "任意乐句");
    assert_eq!(FollowActionKind::OtherClip.label_zh(), "其他乐句");

    assert_eq!(
        TimeSignature::new(4, 3),
        Err(LaunchSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
    Ok(())
}

#[test]
fn quantization_next_launch_beat_alignment() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    assert_eq!(LaunchQuantization::None.next_launch_beat(1.37, ts44)?, 1.37);
    assert_eq!(
        LaunchQuantization::Sixteenth.next_launch_beat(0.10, ts44)?,
        0.25
    );
    assert_eq!(
        LaunchQuantization::Eighth.next_launch_beat(0.50, ts44)?,
        0.50
    );
    assert_eq!(
        LaunchQuantization::OneBeat.next_launch_beat(2.01, ts44)?,
        3.0
    );
    assert_eq!(LaunchQuantization::OneBar.next_launch_beat(4.0, ts44)?, 4.0);
    assert_eq!(LaunchQuantization::OneBar.next_launch_beat(4.1, ts44)?, 8.0);
    assert_eq!(
        LaunchQuantization::TwoBars.next_launch_beat(5.0, ts44)?,
        8.0
    );
    assert_eq!(
        LaunchQuantization::FourBars.next_launch_beat(1.0, ts44)?,
        16.0
    );
    assert_eq!(
        LaunchQuantization::OneBar.next_launch_beat(-0.5, ts44),
        Err(LaunchSpecError::InvalidBeatPosition { beats: -0.5 })
    );
    Ok(())
}

#[test]
fn legato_phase_continuation_looping_and_oneshot() -> Result<(), LaunchSpecError> {
    let looped = compute_legato_offset(1.5, 0.0, 9.0, 4.0, true)?;
    assert_eq!(looped.offset_beats, 2.5);
    assert_eq!(looped.wrapped_cycles, 2);
    assert!(looped.preserved_phase);

    let exact_boundary = compute_legato_offset(0.0, 0.0, 8.0, 4.0, true)?;
    assert_eq!(exact_boundary.offset_beats, 0.0);
    assert_eq!(exact_boundary.wrapped_cycles, 2);
    assert!(exact_boundary.preserved_phase);

    let oneshot_inside = compute_legato_offset(0.5, 2.0, 4.0, 8.0, false)?;
    assert_eq!(oneshot_inside.offset_beats, 2.5);
    assert_eq!(oneshot_inside.wrapped_cycles, 0);
    assert!(oneshot_inside.preserved_phase);

    let oneshot_past = compute_legato_offset(1.0, 0.0, 10.0, 8.0, false)?;
    assert_eq!(oneshot_past.offset_beats, 0.0);
    assert_eq!(oneshot_past.wrapped_cycles, 0);
    assert!(!oneshot_past.preserved_phase);

    assert_eq!(
        compute_legato_offset(0.0, 4.0, 2.0, 4.0, true),
        Err(LaunchSpecError::InvalidBeatPosition { beats: 2.0 })
    );
    assert_eq!(
        compute_legato_offset(0.0, 0.0, 1.0, 0.0, true),
        Err(LaunchSpecError::InvalidLoopLength { length_beats: 0.0 })
    );
    Ok(())
}

#[test]
fn trigger_gate_toggle_and_repeat_modes() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    let mut engine = LiveLaunchEngine::new(LaunchQuantization::OneBeat, ts44, 120.0)?;
    engine.add_track(
        1,
        vec![
            Some(sample_clip(
                "触发",
                4.0,
                true,
                false,
                LaunchMode::Trigger,
                ClipQuantizationOverride::InheritGlobal,
                None,
            )),
            Some(sample_clip(
                "门限",
                4.0,
                true,
                false,
                LaunchMode::Gate,
                ClipQuantizationOverride::InheritGlobal,
                None,
            )),
            Some(sample_clip(
                "切换",
                4.0,
                true,
                false,
                LaunchMode::Toggle,
                ClipQuantizationOverride::InheritGlobal,
                None,
            )),
            Some(sample_clip(
                "重复",
                4.0,
                true,
                false,
                LaunchMode::Repeat,
                ClipQuantizationOverride::Override(LaunchQuantization::Eighth),
                None,
            )),
        ],
    )?;

    let e_trig = engine.press_clip(1, 0, 0.0)?;
    assert_eq!(
        e_trig,
        vec![LaunchEvent::Started {
            track_id: 1,
            slot_index: 0,
            beat: 0.0,
            start_offset_beats: 0.0,
            stopped_slot: None,
        }]
    );
    let e_trig_rel = engine.release_clip(1, 0, 0.5)?;
    assert!(matches!(
        e_trig_rel.as_slice(),
        [LaunchEvent::Ignored {
            track_id: 1,
            slot_index: 0,
            ..
        }]
    ));

    let e_gate = engine.press_clip(1, 1, 1.0)?;
    assert!(matches!(
        e_gate.as_slice(),
        [
            LaunchEvent::Stopped {
                track_id: 1,
                slot_index: 0,
                beat: 1.0,
            },
            LaunchEvent::Started {
                track_id: 1,
                slot_index: 1,
                beat: 1.0,
                start_offset_beats: 0.0,
                stopped_slot: Some(0),
            }
        ]
    ));
    let e_gate_rel = engine.release_clip(1, 1, 1.2)?;
    assert_eq!(
        e_gate_rel,
        vec![LaunchEvent::QueuedStop {
            track_id: 1,
            slot_index: 1,
            stop_beat: 2.0,
        }]
    );
    let e_gate_adv = engine.advance_to(2.0)?;
    assert_eq!(
        e_gate_adv,
        vec![LaunchEvent::Stopped {
            track_id: 1,
            slot_index: 1,
            beat: 2.0,
        }]
    );

    let _ = engine.press_clip(1, 2, 2.0)?;
    let e_toggle_off = engine.press_clip(1, 2, 2.4)?;
    assert_eq!(
        e_toggle_off,
        vec![LaunchEvent::QueuedStop {
            track_id: 1,
            slot_index: 2,
            stop_beat: 3.0,
        }]
    );
    let _ = engine.advance_to(3.0)?;
    assert_eq!(engine.track_state(1)?.active_slot, None);

    let _ = engine.press_clip(1, 3, 3.0)?;
    let e_rep = engine.advance_to(4.0)?;
    assert_eq!(
        e_rep,
        vec![
            LaunchEvent::Retriggered {
                track_id: 1,
                slot_index: 3,
                beat: 3.5,
            },
            LaunchEvent::Retriggered {
                track_id: 1,
                slot_index: 3,
                beat: 4.0,
            },
        ]
    );
    let e_rep_rel = engine.release_clip(1, 3, 4.0)?;
    assert_eq!(
        e_rep_rel,
        vec![LaunchEvent::Stopped {
            track_id: 1,
            slot_index: 3,
            beat: 4.0,
        }]
    );
    Ok(())
}

#[test]
fn mutual_exclusion_preemption_legato_and_scene_launch() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    let mut engine = LiveLaunchEngine::new(LaunchQuantization::OneBar, ts44, 128.0)?;
    engine.add_track(
        10,
        vec![
            Some(sample_clip(
                "主旋律甲",
                4.0,
                true,
                true,
                LaunchMode::Trigger,
                ClipQuantizationOverride::InheritGlobal,
                None,
            )),
            Some(sample_clip(
                "主旋律乙",
                4.0,
                true,
                true,
                LaunchMode::Trigger,
                ClipQuantizationOverride::Override(LaunchQuantization::OneBeat),
                None,
            )),
            Some(sample_clip(
                "主旋律丙",
                4.0,
                true,
                false,
                LaunchMode::Trigger,
                ClipQuantizationOverride::Override(LaunchQuantization::OneBeat),
                None,
            )),
        ],
    )?;
    engine.add_track(
        20,
        vec![Some(sample_clip(
            "鼓组",
            4.0,
            true,
            false,
            LaunchMode::Trigger,
            ClipQuantizationOverride::InheritGlobal,
            None,
        ))],
    )?;
    let scene_idx = engine.register_scene(vec![(10, 0), (20, 0)])?;
    let e_scene = engine.trigger_scene(scene_idx, 0.0)?;
    assert_eq!(e_scene.len(), 2);

    let e_preempt1 = engine.press_clip(10, 1, 1.2)?;
    assert_eq!(
        e_preempt1,
        vec![LaunchEvent::QueuedLaunch {
            track_id: 10,
            slot_index: 1,
            launch_beat: 2.0,
            start_offset_beats: 2.0,
            preempted_slot: None,
        }]
    );

    let e_preempt2 = engine.press_clip(10, 2, 1.5)?;
    assert_eq!(
        e_preempt2,
        vec![LaunchEvent::QueuedLaunch {
            track_id: 10,
            slot_index: 2,
            launch_beat: 2.0,
            start_offset_beats: 0.0,
            preempted_slot: Some(1),
        }]
    );
    assert_eq!(engine.track_state(10)?.states[1], ClipPlayState::Stopped);

    let e_adv = engine.advance_to(2.0)?;
    assert_eq!(
        e_adv,
        vec![
            LaunchEvent::Stopped {
                track_id: 10,
                slot_index: 0,
                beat: 2.0,
            },
            LaunchEvent::Started {
                track_id: 10,
                slot_index: 2,
                beat: 2.0,
                start_offset_beats: 0.0,
                stopped_slot: Some(0),
            },
        ]
    );
    assert_eq!(engine.track_state(10)?.active_slot, Some(2));
    assert_eq!(engine.track_state(20)?.active_slot, Some(0));
    Ok(())
}

#[test]
fn follow_action_validation_and_dispatch() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    let spec = FollowActionSpec {
        after_bars: 1,
        after_beats: 2.0,
        primary: FollowActionKind::NextClip,
        secondary: FollowActionKind::FirstClip,
        primary_chance_percent: 70,
    };
    spec.validate(ts44)?;
    assert_eq!(spec.total_duration_beats(ts44)?, 6.0);
    assert_eq!(spec.select_action(0)?, FollowActionKind::NextClip);
    assert_eq!(spec.select_action(69)?, FollowActionKind::NextClip);
    assert_eq!(spec.select_action(70)?, FollowActionKind::FirstClip);
    assert_eq!(
        spec.select_action(100),
        Err(LaunchSpecError::InvalidRollPercent { roll_percent: 100 })
    );

    let invalid_chance = FollowActionSpec {
        primary_chance_percent: 101,
        ..spec
    };
    assert_eq!(
        invalid_chance.validate(ts44),
        Err(LaunchSpecError::InvalidFollowActionChance {
            chance_percent: 101
        })
    );

    let invalid_dur = FollowActionSpec {
        after_bars: 0,
        after_beats: 0.0,
        ..spec
    };
    assert_eq!(
        invalid_dur.validate(ts44),
        Err(LaunchSpecError::InvalidFollowActionDuration {
            bars: 0,
            beats: 0.0
        })
    );

    let flags = [true, false, true];
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::NextClip, 0)?,
        FollowActionTarget::LaunchSlot { slot_index: 2 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 2, &flags, FollowActionKind::PreviousClip, 0)?,
        FollowActionTarget::LaunchSlot { slot_index: 0 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 2, &flags, FollowActionKind::NextClip, 0)?,
        FollowActionTarget::StopTrack
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::LastClip, 0)?,
        FollowActionTarget::LaunchSlot { slot_index: 2 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::PlayAgain, 0)?,
        FollowActionTarget::LaunchSlot { slot_index: 0 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::AnyClip, 1)?,
        FollowActionTarget::LaunchSlot { slot_index: 2 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::OtherClip, 0)?,
        FollowActionTarget::LaunchSlot { slot_index: 2 }
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::None, 0)?,
        FollowActionTarget::NoOp
    );
    assert_eq!(
        spec.resolve_target_slot(1, 0, &flags, FollowActionKind::Stop, 0)?,
        FollowActionTarget::StopTrack
    );

    let single_only = [true, false, false];
    assert!(matches!(
        spec.resolve_target_slot(1, 0, &single_only, FollowActionKind::OtherClip, 0),
        Err(LaunchSpecError::InvalidFollowActionTarget {
            track_id: 1,
            source_slot: 0,
            ..
        })
    ));

    let mut engine = LiveLaunchEngine::new(LaunchQuantization::OneBar, ts44, 120.0)?;
    engine.add_track(
        5,
        vec![
            Some(sample_clip(
                "段落甲",
                4.0,
                true,
                false,
                LaunchMode::Trigger,
                ClipQuantizationOverride::InheritGlobal,
                Some(spec),
            )),
            None,
            Some(sample_clip(
                "段落丙",
                4.0,
                true,
                false,
                LaunchMode::Trigger,
                ClipQuantizationOverride::InheritGlobal,
                Some(FollowActionSpec {
                    after_bars: 1,
                    after_beats: 0.0,
                    primary: FollowActionKind::Stop,
                    secondary: FollowActionKind::None,
                    primary_chance_percent: 100,
                }),
            )),
        ],
    )?;
    let _ = engine.press_clip(5, 0, 0.0)?;
    let fa_events = engine.evaluate_follow_action(5, 0, 0.0, 20, 0)?;
    assert_eq!(
        fa_events,
        vec![
            LaunchEvent::FollowActionScheduled {
                track_id: 5,
                source_slot: 0,
                trigger_beat: 6.0,
                target: FollowActionTarget::LaunchSlot { slot_index: 2 },
            },
            LaunchEvent::QueuedLaunch {
                track_id: 5,
                slot_index: 2,
                launch_beat: 6.0,
                start_offset_beats: 0.0,
                preempted_slot: None,
            },
        ]
    );
    let _ = engine.advance_to(6.0)?;
    assert_eq!(engine.track_state(5)?.active_slot, Some(2));
    let stop_fa = engine.evaluate_follow_action(5, 2, 6.0, 10, 0)?;
    assert_eq!(
        stop_fa,
        vec![
            LaunchEvent::FollowActionScheduled {
                track_id: 5,
                source_slot: 2,
                trigger_beat: 10.0,
                target: FollowActionTarget::StopTrack,
            },
            LaunchEvent::QueuedStop {
                track_id: 5,
                slot_index: 2,
                stop_beat: 10.0,
            },
        ]
    );
    let _ = engine.advance_to(10.0)?;
    assert_eq!(engine.track_state(5)?.active_slot, None);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_scene_validation() -> Result<(), LaunchSpecError> {
    let ts44 = time_sig_4_4()?;
    assert_eq!(
        LiveLaunchEngine::new(LaunchQuantization::OneBar, ts44, 0.0).err(),
        Some(LaunchSpecError::InvalidTempo { bpm: 0.0 })
    );
    let msg = format!("{}", LaunchSpecError::InvalidTempo { bpm: 0.0 });
    assert!(msg.contains("速度无效"));
    let msg_sig = format!(
        "{}",
        LaunchSpecError::InvalidTimeSignature {
            numerator: 5,
            denominator: 3,
        }
    );
    assert!(msg_sig.contains("拍号无效"));

    let mut engine = LiveLaunchEngine::new(LaunchQuantization::OneBar, ts44, 120.0)?;
    engine.add_track(
        1,
        vec![
            Some(sample_clip(
                "乐句甲",
                4.0,
                true,
                false,
                LaunchMode::Trigger,
                ClipQuantizationOverride::InheritGlobal,
                None,
            )),
            None,
        ],
    )?;
    assert_eq!(
        engine.register_scene(vec![(1, 0), (1, 0)]),
        Err(LaunchSpecError::DuplicateSceneTrack { track_id: 1 })
    );
    assert_eq!(
        engine.register_scene(vec![(1, 1)]),
        Err(LaunchSpecError::EmptyClipSlot {
            track_id: 1,
            slot_index: 1,
        })
    );
    assert_eq!(
        engine.trigger_scene(0, 0.0),
        Err(LaunchSpecError::InvalidSceneIndex {
            scene_index: 0,
            scene_count: 0,
        })
    );
    assert_eq!(
        engine.press_clip(99, 0, 0.0),
        Err(LaunchSpecError::InvalidTrackId { track_id: 99 })
    );
    assert_eq!(
        engine.press_clip(1, 9, 0.0),
        Err(LaunchSpecError::InvalidSlotIndex {
            track_id: 1,
            slot_index: 9,
            slot_count: 2,
        })
    );
    Ok(())
}
