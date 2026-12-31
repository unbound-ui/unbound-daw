use super::{
    AuditEventKind, ClipSlotSpec, FollowActionKind, FollowActionSpec, LiveSceneTriggerMatrix,
    MAX_BPM, MAX_MIDI_CHANNEL, MAX_MIDI_NOTE, MAX_SCENE_COUNT, MAX_TRACK_COUNT, MIN_BPM,
    SceneRowSpec, SceneTriggerError, SlotLaunchState, TriggerQuantization,
};

fn make_clip(
    clip_id: &str,
    track_index: usize,
    scene_index: usize,
    midi_channel: u8,
    follow_action: FollowActionSpec,
) -> ClipSlotSpec {
    ClipSlotSpec {
        clip_id: clip_id.to_string(),
        label: format!("片段 {}", clip_id),
        track_index,
        scene_index,
        length_bars: 1,
        looping: true,
        quantization: None,
        follow_action,
        midi_channel,
        trigger_note: Some(60),
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn quantized_clip_launch_waits_until_bar_boundary() {
    let mut matrix = LiveSceneTriggerMatrix::new(2, 4, 480, 4, 120, TriggerQuantization::Bar)
        .expect("matrix init");
    matrix
        .set_clip(make_clip("c0", 0, 0, 0, FollowActionSpec::default()))
        .expect("clip insert");

    assert_eq!(matrix.advance_to_tick(240).expect("advance"), 0);
    let scheduled = matrix.trigger_clip(0, 0, None).expect("trigger clip");
    assert_eq!(scheduled, 1920);
    assert_eq!(
        matrix.slot_state(0, 0).expect("state"),
        SlotLaunchState::Queued { launch_tick: 1920 }
    );

    assert_eq!(matrix.advance_to_tick(1919).expect("before boundary"), 0);
    assert!(matches!(
        matrix.slot_state(0, 0).expect("state"),
        SlotLaunchState::Queued { .. }
    ));

    assert_eq!(matrix.advance_to_tick(1920).expect("at boundary"), 1);
    assert_eq!(
        matrix.slot_state(0, 0).expect("state"),
        SlotLaunchState::Playing {
            started_tick: 1920,
            playhead_ticks: 0
        }
    );
}

#[test]
fn scene_trigger_launches_present_clips_and_stops_missing_tracks() {
    let mut matrix = LiveSceneTriggerMatrix::new(2, 3, 480, 4, 120, TriggerQuantization::Bar)
        .expect("matrix init");
    matrix
        .set_clip(make_clip("t0_s0", 0, 0, 0, FollowActionSpec::default()))
        .expect("clip");
    matrix
        .set_clip(make_clip("t1_s0", 1, 0, 1, FollowActionSpec::default()))
        .expect("clip");
    matrix
        .set_clip(make_clip("t0_s1", 0, 1, 0, FollowActionSpec::default()))
        .expect("clip");
    matrix
        .set_scene(
            1,
            SceneRowSpec {
                scene_id: "chorus".to_string(),
                scene_name: "副歌".to_string(),
                bpm_override: Some(128),
                default_quantization: TriggerQuantization::HalfBar,
            },
        )
        .expect("scene");

    matrix
        .trigger_scene(0, Some(TriggerQuantization::Immediate))
        .expect("scene 0");
    assert_eq!(matrix.advance_to_tick(0).expect("tick 0"), 2);
    assert!(matches!(
        matrix.slot_state(0, 0).expect("state"),
        SlotLaunchState::Playing { .. }
    ));
    assert!(matches!(
        matrix.slot_state(1, 0).expect("state"),
        SlotLaunchState::Playing { .. }
    ));

    let scheduled = matrix.trigger_scene(1, None).expect("scene 1");
    assert_eq!(scheduled, 0);
    assert_eq!(matrix.advance_to_tick(0).expect("tick 0 switch"), 2);
    assert_eq!(matrix.bpm(), 128);
    assert!(matches!(
        matrix.slot_state(0, 1).expect("state"),
        SlotLaunchState::Playing { .. }
    ));
    assert_eq!(
        matrix.slot_state(1, 0).expect("state"),
        SlotLaunchState::Stopped
    );
}

#[test]
fn follow_action_chain_advances_and_breaks_infinite_cycle() {
    let mut matrix = LiveSceneTriggerMatrix::new(1, 3, 480, 4, 120, TriggerQuantization::Immediate)
        .expect("matrix init");
    matrix
        .set_clip(make_clip(
            "a",
            0,
            0,
            2,
            FollowActionSpec {
                action: FollowActionKind::Next,
                delay_bars: 1,
                max_chain_steps: 2,
            },
        ))
        .expect("clip a");
    matrix
        .set_clip(make_clip(
            "b",
            0,
            1,
            2,
            FollowActionSpec {
                action: FollowActionKind::JumpTo { scene_index: 0 },
                delay_bars: 1,
                max_chain_steps: 2,
            },
        ))
        .expect("clip b");

    matrix.trigger_clip(0, 0, None).expect("launch a");
    matrix.advance_to_tick(0).expect("start a");
    matrix.advance_to_tick(1920).expect("follow to b");
    assert!(matches!(
        matrix.slot_state(0, 1).expect("b playing"),
        SlotLaunchState::Playing { .. }
    ));
    matrix.advance_to_tick(3840).expect("follow back to a");
    assert!(matches!(
        matrix.slot_state(0, 0).expect("a playing"),
        SlotLaunchState::Playing { .. }
    ));

    let err = matrix
        .advance_to_tick(5760)
        .expect_err("should break cycle");
    assert!(matches!(
        err,
        SceneTriggerError::FollowChainExceeded {
            track_index: 0,
            depth: 3
        }
    ));
    assert_eq!(
        matrix.slot_state(0, 0).expect("stopped after break"),
        SlotLaunchState::Stopped
    );
    assert!(matrix.audit_events().iter().any(|e| matches!(
        e.kind,
        AuditEventKind::FollowActionCircuitBroken {
            track_index: 0,
            depth: 3
        }
    )));
}

#[test]
fn panic_halts_active_slots_sorts_midi_channels_and_requires_ack() {
    let mut matrix = LiveSceneTriggerMatrix::new(3, 2, 480, 4, 120, TriggerQuantization::Immediate)
        .expect("matrix init");
    matrix
        .set_clip(make_clip("p1", 0, 0, 9, FollowActionSpec::default()))
        .expect("clip");
    matrix
        .set_clip(make_clip("p2", 1, 0, 1, FollowActionSpec::default()))
        .expect("clip");
    matrix
        .set_clip(make_clip("p3", 2, 0, 5, FollowActionSpec::default()))
        .expect("clip");

    matrix.trigger_scene(0, None).expect("trigger scene");
    matrix.advance_to_tick(0).expect("start scene");
    matrix
        .trigger_clip(0, 1, Some(TriggerQuantization::Bar))
        .expect_err("empty slot");

    let report = matrix
        .trigger_panic("舞台主备音频异常")
        .expect("panic report");
    assert_eq!(report.halted_clips, 3);
    assert_eq!(report.all_notes_off_channels, vec![1, 5, 9]);
    assert!(matrix.is_panic_latched());
    assert!(matches!(
        matrix.trigger_clip(0, 0, None),
        Err(SceneTriggerError::PanicLatched)
    ));
    assert!(matches!(
        matrix.advance_to_tick(480),
        Err(SceneTriggerError::PanicLatched)
    ));
    assert!(matches!(
        matrix.clear_panic("   "),
        Err(SceneTriggerError::EmptyOperatorAck)
    ));

    let restored = matrix.clear_panic("舞台监督-已复核").expect("clear panic");
    assert_eq!(restored, 3);
    assert!(!matrix.is_panic_latched());
    assert_eq!(
        matrix.slot_state(0, 0).expect("restored"),
        SlotLaunchState::Stopped
    );
}

#[test]
fn deterministic_audit_summary_fingerprint_matches_for_identical_runs() {
    let run = || {
        let mut matrix = LiveSceneTriggerMatrix::new(2, 2, 480, 4, 124, TriggerQuantization::Beat)
            .expect("matrix");
        matrix
            .set_clip(make_clip("x", 0, 0, 0, FollowActionSpec::default()))
            .expect("clip");
        matrix
            .set_clip(make_clip("y", 1, 1, 3, FollowActionSpec::default()))
            .expect("clip");
        matrix.trigger_clip(0, 0, None).expect("trigger x");
        matrix.advance_to_tick(480).expect("tick 480");
        matrix.trigger_clip(1, 1, None).expect("trigger y");
        matrix.advance_to_tick(960).expect("tick 960");
        matrix.audit_summary()
    };

    let s1 = run();
    let s2 = run();
    assert_eq!(s1, s2);
    assert_eq!(s1.playing_count, 2);
    assert_eq!(s1.active_midi_channels, vec![0, 3]);
    assert!(has_cjk(&s1.format_zh()));
}

#[test]
fn error_messages_are_pure_simplified_chinese_and_cover_bounds() {
    let samples = vec![
        SceneTriggerError::InvalidMatrixDimensions {
            track_count: MAX_TRACK_COUNT + 1,
            scene_count: MAX_SCENE_COUNT + 1,
        },
        SceneTriggerError::InvalidClockConfig {
            ppq: 0,
            beats_per_bar: 4,
        },
        SceneTriggerError::InvalidBpm { bpm: MIN_BPM - 1 },
        SceneTriggerError::InvalidBpm { bpm: MAX_BPM + 1 },
        SceneTriggerError::InvalidMidiChannel {
            midi_channel: MAX_MIDI_CHANNEL + 1,
        },
        SceneTriggerError::InvalidMidiNote {
            note: MAX_MIDI_NOTE + 1,
        },
        SceneTriggerError::PanicLatched,
        SceneTriggerError::PanicNotLatched,
        SceneTriggerError::EmptyPanicReason,
        SceneTriggerError::EmptyOperatorAck,
        SceneTriggerError::TickMovedBackward {
            current_tick: 100,
            target_tick: 50,
        },
        SceneTriggerError::TickOverflow,
    ];

    for err in samples {
        let msg = err.to_string();
        assert!(has_cjk(&msg), "error message missing CJK: {msg}");
    }
}
