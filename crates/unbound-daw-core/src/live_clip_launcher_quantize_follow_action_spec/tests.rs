use std::collections::BTreeSet;

use super::{
    ClipLauncherEngine, ClipLauncherSpecError, ClipPlayState, ClipSlotSpec, FollowActionBranch,
    FollowActionKind, FollowActionSpec, LaunchAuditEvent, LaunchMode, LaunchQuantization,
    SceneSpec, SceneSyncStatus, TimeSignature, TrackSceneActionKind, compute_legato_phase,
    compute_next_launch_tick, contiguous_clip_group, evaluate_follow_action,
    resolve_launch_quantization, ticks_per_beat,
};

fn make_loop_clip(
    track_id: u32,
    scene_index: u32,
    clip_id: &str,
    bars: u64,
    quantization: LaunchQuantization,
    legato_enabled: bool,
) -> ClipSlotSpec {
    let bar_ticks = TimeSignature::four_four().bar_ticks();
    let length_ticks = bar_ticks * bars;
    ClipSlotSpec {
        track_id,
        scene_index,
        clip_id: clip_id.to_string(),
        length_ticks,
        loop_enabled: true,
        loop_start_ticks: 0,
        loop_end_ticks: length_ticks,
        quantization,
        launch_mode: LaunchMode::Trigger,
        legato_enabled,
        follow_action: None,
    }
}

#[test]
fn quantization_intervals_cover_sixteenth_beat_to_eight_bars() -> Result<(), String> {
    let sig = TimeSignature::four_four();
    let beat = ticks_per_beat();
    let bar = beat * 4;

    let expected = [
        (LaunchQuantization::None, 0),
        (LaunchQuantization::SixteenthBeat, beat / 16),
        (LaunchQuantization::EighthBeat, beat / 8),
        (LaunchQuantization::QuarterBeat, beat / 4),
        (LaunchQuantization::HalfBeat, beat / 2),
        (LaunchQuantization::OneBeat, beat),
        (LaunchQuantization::TwoBeats, beat * 2),
        (LaunchQuantization::OneBar, bar),
        (LaunchQuantization::TwoBars, bar * 2),
        (LaunchQuantization::FourBars, bar * 4),
        (LaunchQuantization::EightBars, bar * 8),
    ];

    for (quant, ticks) in expected {
        let actual = quant.interval_ticks(sig).map_err(|e| e.to_string())?;
        assert_eq!(actual, ticks);
        assert!(!quant.label_zh().is_empty());
    }

    let unresolved = LaunchQuantization::Global.interval_ticks(sig);
    assert_eq!(
        unresolved,
        Err(ClipLauncherSpecError::UnresolvedGlobalQuantization)
    );
    Ok(())
}

#[test]
fn quantization_aligns_odd_time_signatures_and_boundaries() -> Result<(), String> {
    let sig_7_8 = TimeSignature::new(7, 8).map_err(|e| e.to_string())?;
    assert_eq!(sig_7_8.beat_ticks(), 480);
    assert_eq!(sig_7_8.bar_ticks(), 3360);

    let on_grid = compute_next_launch_tick(3360, LaunchQuantization::OneBar, sig_7_8)
        .map_err(|e| e.to_string())?;
    assert_eq!(on_grid, 3360);

    let mid_bar = compute_next_launch_tick(3361, LaunchQuantization::OneBar, sig_7_8)
        .map_err(|e| e.to_string())?;
    assert_eq!(mid_bar, 6720);

    let immediate = compute_next_launch_tick(1234, LaunchQuantization::None, sig_7_8)
        .map_err(|e| e.to_string())?;
    assert_eq!(immediate, 1234);

    let bad_sig = TimeSignature::new(0, 4);
    assert!(matches!(
        bad_sig,
        Err(ClipLauncherSpecError::InvalidTimeSignature { .. })
    ));
    Ok(())
}

#[test]
fn quantization_resolution_precedence_clip_over_scene_over_global() -> Result<(), String> {
    let global_only = resolve_launch_quantization(
        LaunchQuantization::OneBar,
        LaunchQuantization::Global,
        LaunchQuantization::Global,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(global_only, LaunchQuantization::OneBar);

    let scene_wins = resolve_launch_quantization(
        LaunchQuantization::OneBar,
        LaunchQuantization::TwoBars,
        LaunchQuantization::Global,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(scene_wins, LaunchQuantization::TwoBars);

    let clip_wins = resolve_launch_quantization(
        LaunchQuantization::OneBar,
        LaunchQuantization::TwoBars,
        LaunchQuantization::QuarterBeat,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(clip_wins, LaunchQuantization::QuarterBeat);

    let invalid_global = resolve_launch_quantization(
        LaunchQuantization::Global,
        LaunchQuantization::OneBar,
        LaunchQuantization::OneBeat,
    );
    assert_eq!(
        invalid_global,
        Err(ClipLauncherSpecError::InvalidGlobalQuantization)
    );
    Ok(())
}

#[test]
fn clip_state_machine_transitions_stopped_queued_playing_stopping_stopped() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::OneBar, TimeSignature::four_four(), 42)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "鼓组主轨");
    engine
        .upsert_clip(make_loop_clip(
            1,
            0,
            "drum-intro",
            2,
            LaunchQuantization::Global,
            false,
        ))
        .map_err(|e| e.to_string())?;

    let bar = TimeSignature::four_four().bar_ticks();
    engine.trigger_clip(1, 0, 500).map_err(|e| e.to_string())?;
    let state_queued = engine
        .tracks
        .get(&1)
        .ok_or_else(|| "缺少轨道 1".to_string())?
        .state_of(0);
    assert_eq!(
        state_queued,
        ClipPlayState::Queued {
            target_start_tick: bar,
            scheduled_playhead_tick: 0,
        }
    );
    assert_eq!(state_queued.label_zh(), "已排队等待量化起播");

    let start_events = engine.advance_transport(bar).map_err(|e| e.to_string())?;
    assert!(start_events
        .iter()
        .any(|e| matches!(e, LaunchAuditEvent::ClipStarted { started_at_tick, .. } if *started_at_tick == bar)));
    let state_playing = engine
        .tracks
        .get(&1)
        .ok_or_else(|| "缺少轨道 1".to_string())?
        .state_of(0);
    assert_eq!(
        state_playing,
        ClipPlayState::Playing {
            started_at_tick: bar,
            playhead_tick: 0,
            elapsed_ticks: 0,
        }
    );

    engine.stop_track(1, bar + 300).map_err(|e| e.to_string())?;
    let state_stopping = engine
        .tracks
        .get(&1)
        .ok_or_else(|| "缺少轨道 1".to_string())?
        .state_of(0);
    assert_eq!(
        state_stopping,
        ClipPlayState::Stopping {
            target_stop_tick: bar * 2,
        }
    );

    engine
        .advance_transport(bar * 2)
        .map_err(|e| e.to_string())?;
    let state_stopped = engine
        .tracks
        .get(&1)
        .ok_or_else(|| "缺少轨道 1".to_string())?
        .state_of(0);
    assert_eq!(state_stopped, ClipPlayState::Stopped);
    Ok(())
}

#[test]
fn legato_mode_preserves_phase_seamlessly_across_clips() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::OneBeat, TimeSignature::four_four(), 7)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "合成器贝斯");
    engine
        .upsert_clip(make_loop_clip(
            1,
            0,
            "bass-a",
            2,
            LaunchQuantization::Global,
            true,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .upsert_clip(make_loop_clip(
            1,
            1,
            "bass-b",
            1,
            LaunchQuantization::Global,
            true,
        ))
        .map_err(|e| e.to_string())?;

    let beat = ticks_per_beat();
    engine.trigger_clip(1, 0, 0).map_err(|e| e.to_string())?;
    engine
        .advance_transport(beat * 5)
        .map_err(|e| e.to_string())?;

    engine
        .trigger_clip(1, 1, beat * 5 + 120)
        .map_err(|e| e.to_string())?;
    let events = engine
        .advance_transport(beat * 6)
        .map_err(|e| e.to_string())?;

    let started = events.iter().find_map(|event| match event {
        LaunchAuditEvent::ClipStarted {
            scene_index: 1,
            playhead_tick,
            legato_applied,
            ..
        } => Some((*playhead_tick, *legato_applied)),
        _ => None,
    });
    assert_eq!(started, Some((beat * 2, true)));

    let incoming = make_loop_clip(1, 2, "bass-c", 1, LaunchQuantization::OneBeat, true);
    let fallback = compute_legato_phase(None, None, &incoming);
    assert!(fallback.fallback_used);
    assert_eq!(fallback.target_playhead_ticks, 0);
    Ok(())
}

#[test]
fn toggle_and_gate_launch_modes_behave_deterministically() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::OneBeat, TimeSignature::four_four(), 99)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "主音轨");

    let mut toggle_clip = make_loop_clip(1, 0, "lead-toggle", 2, LaunchQuantization::Global, false);
    toggle_clip.launch_mode = LaunchMode::Toggle;
    engine.upsert_clip(toggle_clip).map_err(|e| e.to_string())?;

    let mut gate_clip = make_loop_clip(1, 1, "fx-gate", 2, LaunchQuantization::None, false);
    gate_clip.launch_mode = LaunchMode::Gate;
    engine.upsert_clip(gate_clip).map_err(|e| e.to_string())?;

    let beat = ticks_per_beat();
    engine.trigger_clip(1, 0, 0).map_err(|e| e.to_string())?;
    assert!(matches!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .state_of(0),
        ClipPlayState::Playing { .. }
    ));

    engine.trigger_clip(1, 0, 200).map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .state_of(0),
        ClipPlayState::Stopping {
            target_stop_tick: beat
        }
    );

    engine.advance_transport(beat).map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .state_of(0),
        ClipPlayState::Stopped
    );

    engine
        .trigger_clip(1, 1, beat + 100)
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .state_of(1),
        ClipPlayState::Playing { .. }
    ));

    engine
        .release_clip_gate(1, 1, beat + 300)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .state_of(1),
        ClipPlayState::Stopped
    );
    Ok(())
}

#[test]
fn follow_action_weighted_deterministic_selection_and_group_rules() -> Result<(), String> {
    let occupied: BTreeSet<u32> = [0, 1, 2, 5, 6].into_iter().collect();
    assert_eq!(contiguous_clip_group(&occupied, 1), vec![0, 1, 2]);
    assert_eq!(contiguous_clip_group(&occupied, 5), vec![5, 6]);

    let only_a = FollowActionSpec {
        trigger_after_ticks: 3840,
        action_a: FollowActionKind::Next,
        weight_a: 10,
        action_b: FollowActionKind::Stop,
        weight_b: 0,
        linked_to_clip_length: true,
    };
    let dec_next =
        evaluate_follow_action(&only_a, &occupied, 1, 2, 0, 12345).map_err(|e| e.to_string())?;
    assert_eq!(dec_next.branch, FollowActionBranch::ActionA);
    assert_eq!(dec_next.chosen_action, FollowActionKind::Next);
    assert_eq!(dec_next.target_scene_index, Some(0));
    assert!(!dec_next.should_stop);

    let only_b = FollowActionSpec {
        trigger_after_ticks: 3840,
        action_a: FollowActionKind::First,
        weight_a: 0,
        action_b: FollowActionKind::Previous,
        weight_b: 5,
        linked_to_clip_length: true,
    };
    let dec_prev =
        evaluate_follow_action(&only_b, &occupied, 1, 0, 0, 12345).map_err(|e| e.to_string())?;
    assert_eq!(dec_prev.branch, FollowActionBranch::ActionB);
    assert_eq!(dec_prev.target_scene_index, Some(2));

    let dual = FollowActionSpec {
        trigger_after_ticks: 3840,
        action_a: FollowActionKind::Other,
        weight_a: 70,
        action_b: FollowActionKind::PlayAgain,
        weight_b: 30,
        linked_to_clip_length: true,
    };
    let first_run =
        evaluate_follow_action(&dual, &occupied, 1, 1, 4, 8888).map_err(|e| e.to_string())?;
    let second_run =
        evaluate_follow_action(&dual, &occupied, 1, 1, 4, 8888).map_err(|e| e.to_string())?;
    assert_eq!(first_run, second_run);

    let mut count_a = 0usize;
    let mut count_b = 0usize;
    for cycle in 0..200u64 {
        let dec = evaluate_follow_action(&dual, &occupied, 1, 1, cycle, 2027)
            .map_err(|e| e.to_string())?;
        match dec.branch {
            FollowActionBranch::ActionA => {
                count_a += 1;
                assert!(dec.target_scene_index != Some(1));
                assert!(matches!(dec.target_scene_index, Some(0) | Some(2)));
            }
            FollowActionBranch::ActionB => {
                count_b += 1;
                assert_eq!(dec.target_scene_index, Some(1));
            }
            FollowActionBranch::None => return Err("不应命中空分支".to_string()),
        }
    }
    assert!(count_a > 100 && count_b > 30);

    let single_group: BTreeSet<u32> = [4].into_iter().collect();
    let other_single = FollowActionSpec {
        trigger_after_ticks: 960,
        action_a: FollowActionKind::Other,
        weight_a: 1,
        action_b: FollowActionKind::None,
        weight_b: 0,
        linked_to_clip_length: false,
    };
    let dec_single = evaluate_follow_action(&other_single, &single_group, 1, 4, 0, 1)
        .map_err(|e| e.to_string())?;
    assert_eq!(dec_single.target_scene_index, None);

    let zero_weights = FollowActionSpec {
        trigger_after_ticks: 960,
        action_a: FollowActionKind::Next,
        weight_a: 0,
        action_b: FollowActionKind::Stop,
        weight_b: 0,
        linked_to_clip_length: false,
    };
    let dec_zero =
        evaluate_follow_action(&zero_weights, &occupied, 1, 0, 0, 1).map_err(|e| e.to_string())?;
    assert_eq!(dec_zero.branch, FollowActionBranch::None);
    assert_eq!(dec_zero.chosen_action, FollowActionKind::None);
    Ok(())
}

#[test]
fn transport_advance_executes_follow_action_automatically() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::None, TimeSignature::four_four(), 555)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "旋律切片");

    let bar = TimeSignature::four_four().bar_ticks();
    let mut clip0 = make_loop_clip(1, 0, "slice-0", 1, LaunchQuantization::None, false);
    clip0.follow_action = Some(FollowActionSpec {
        trigger_after_ticks: bar,
        action_a: FollowActionKind::Next,
        weight_a: 1,
        action_b: FollowActionKind::Stop,
        weight_b: 0,
        linked_to_clip_length: true,
    });
    let clip1 = make_loop_clip(1, 1, "slice-1", 1, LaunchQuantization::None, true);

    engine.upsert_clip(clip0).map_err(|e| e.to_string())?;
    engine.upsert_clip(clip1).map_err(|e| e.to_string())?;

    engine.trigger_clip(1, 0, 0).map_err(|e| e.to_string())?;
    let events = engine.advance_transport(bar).map_err(|e| e.to_string())?;

    assert!(events.iter().any(|e| matches!(
        e,
        LaunchAuditEvent::FollowActionTriggered {
            from_scene_index: 0,
            decision,
            ..
        } if decision.target_scene_index == Some(1)
    )));
    assert_eq!(
        engine
            .tracks
            .get(&1)
            .ok_or_else(|| "缺少轨道 1".to_string())?
            .active_scene,
        Some(1)
    );
    Ok(())
}

#[test]
fn scene_launch_sync_audit_detects_aligned_staggered_and_empty_stop() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::OneBar, TimeSignature::four_four(), 101)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "鼓组");
    engine.register_track(2, "贝斯");
    engine.register_track(3, "铺底和弦");

    engine
        .upsert_clip(make_loop_clip(
            1,
            0,
            "drums-s0",
            2,
            LaunchQuantization::Global,
            false,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .upsert_clip(make_loop_clip(
            2,
            0,
            "bass-s0",
            2,
            LaunchQuantization::Global,
            false,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .upsert_clip(make_loop_clip(
            3,
            0,
            "pad-s0",
            2,
            LaunchQuantization::Global,
            false,
        ))
        .map_err(|e| e.to_string())?;

    engine
        .upsert_clip(make_loop_clip(
            1,
            1,
            "drums-s1",
            2,
            LaunchQuantization::QuarterBeat,
            false,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .upsert_clip(make_loop_clip(
            2,
            1,
            "bass-s1",
            2,
            LaunchQuantization::TwoBars,
            true,
        ))
        .map_err(|e| e.to_string())?;

    engine.upsert_scene(SceneSpec {
        scene_index: 0,
        name: "主歌 A".to_string(),
        override_quantization: LaunchQuantization::Global,
        tempo_bpm: Some(124),
        time_signature: None,
        stop_empty_slots: true,
    });
    engine.upsert_scene(SceneSpec {
        scene_index: 1,
        name: "副歌爆发".to_string(),
        override_quantization: LaunchQuantization::Global,
        tempo_bpm: Some(124),
        time_signature: None,
        stop_empty_slots: true,
    });
    engine.upsert_scene(SceneSpec {
        scene_index: 2,
        name: "静默尾声".to_string(),
        override_quantization: LaunchQuantization::OneBar,
        tempo_bpm: None,
        time_signature: None,
        stop_empty_slots: true,
    });

    let bar = TimeSignature::four_four().bar_ticks();
    let report0 = engine.trigger_scene(0, 100).map_err(|e| e.to_string())?;
    assert_eq!(report0.status, SceneSyncStatus::AllAligned);
    assert_eq!(report0.max_skew_ticks, 0);
    assert_eq!(report0.aligned_track_count, 3);
    assert_eq!(report0.min_launch_tick, Some(bar));

    engine.advance_transport(bar).map_err(|e| e.to_string())?;

    let report1 = engine
        .trigger_scene(1, bar + 100)
        .map_err(|e| e.to_string())?;
    assert_eq!(report1.status, SceneSyncStatus::StaggeredByClipOverride);
    assert_eq!(report1.aligned_track_count, 1);
    assert_eq!(report1.staggered_track_count, 1);
    assert_eq!(report1.stopped_track_count, 1);
    assert!(report1.max_skew_ticks > 0);
    assert!(
        report1
            .entries
            .iter()
            .any(|e| e.track_id == 3 && e.action == TrackSceneActionKind::StopTrack)
    );

    let report2 = engine
        .audit_scene_sync(2, bar + 100)
        .map_err(|e| e.to_string())?;
    assert_eq!(report2.status, SceneSyncStatus::EmptyScene);
    Ok(())
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() -> Result<(), String> {
    let mut engine =
        ClipLauncherEngine::new(LaunchQuantization::OneBar, TimeSignature::four_four(), 1)
            .map_err(|e| e.to_string())?;
    engine.register_track(1, "测试轨");

    let empty_id_clip = make_loop_clip(1, 0, "   ", 1, LaunchQuantization::OneBar, false);
    let err_empty = engine.upsert_clip(empty_id_clip);
    assert!(matches!(
        err_empty,
        Err(ClipLauncherSpecError::EmptyClipIdentifier { .. })
    ));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("片段标识不能为空"));
    }

    let mut bad_loop = make_loop_clip(1, 0, "bad-loop", 1, LaunchQuantization::OneBar, false);
    bad_loop.loop_start_ticks = 2000;
    bad_loop.loop_end_ticks = 1000;
    let err_loop = engine.upsert_clip(bad_loop);
    assert!(matches!(
        err_loop,
        Err(ClipLauncherSpecError::InvalidLoopRange { .. })
    ));

    engine.advance_transport(960).map_err(|e| e.to_string())?;
    let err_rewind = engine.advance_transport(480);
    assert!(matches!(
        err_rewind,
        Err(ClipLauncherSpecError::NonMonotonicTransport { .. })
    ));
    if let Err(err) = err_rewind {
        assert!(err.to_string().contains("走带刻度不可回退"));
    }
    Ok(())
}
