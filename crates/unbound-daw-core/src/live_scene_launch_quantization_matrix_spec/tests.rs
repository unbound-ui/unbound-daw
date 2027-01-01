use super::{
    ClipSlotSpec, FollowActionBranch, FollowActionKind, FollowActionSpec, LaunchInputAction,
    LaunchMatrixError, LaunchMode, LaunchQuantization, LegatoSpec, MatrixScheduleEvent,
    MuteGroupMode, MuteGroupSpec, QueuedCommandKind, SceneSpec, SessionLaunchMatrix, TimeSignature,
    TrackExclusivityPolicy, compute_legato_start_offset, max_event_log_capacity, ticks_per_quarter,
};
use std::collections::BTreeSet;

fn build_basic_matrix() -> Result<SessionLaunchMatrix, LaunchMatrixError> {
    let mut matrix =
        SessionLaunchMatrix::new(TimeSignature::common_four_four(), LaunchQuantization::Bar)?;
    matrix.register_track(1);
    matrix.register_track(2);
    matrix.register_track(3);
    matrix.register_scene(SceneSpec::new(0, "前奏场景")?)?;
    matrix.register_scene(SceneSpec::new(1, "主歌场景")?)?;
    matrix.register_scene(SceneSpec::new(2, "副歌场景")?)?;
    Ok(matrix)
}

#[test]
fn test_quantization_grid_ticks_across_time_signatures() -> Result<(), LaunchMatrixError> {
    let sig_4_4 = TimeSignature::new(4, 4)?;
    let sig_3_4 = TimeSignature::new(3, 4)?;
    let sig_6_8 = TimeSignature::new(6, 8)?;
    let q = ticks_per_quarter();

    assert_eq!(
        LaunchQuantization::None.grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        None
    );
    assert_eq!(
        LaunchQuantization::Bar.grid_ticks(sig_4_4, LaunchQuantization::Quarter)?,
        Some(q * 4)
    );
    assert_eq!(
        LaunchQuantization::Half.grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        Some(q * 2)
    );
    assert_eq!(
        LaunchQuantization::Quarter.grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        Some(q)
    );
    assert_eq!(
        LaunchQuantization::Eighth.grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        Some(q / 2)
    );
    assert_eq!(
        LaunchQuantization::Sixteenth.grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        Some(q / 4)
    );
    assert_eq!(
        LaunchQuantization::MultiBar(4).grid_ticks(sig_4_4, LaunchQuantization::Bar)?,
        Some(q * 16)
    );
    assert_eq!(
        LaunchQuantization::Global.grid_ticks(sig_3_4, LaunchQuantization::Bar)?,
        Some(q * 3)
    );
    assert_eq!(
        LaunchQuantization::Bar.grid_ticks(sig_6_8, LaunchQuantization::Quarter)?,
        Some(q * 3)
    );
    assert_eq!(
        LaunchQuantization::MultiBar(2).grid_ticks(sig_6_8, LaunchQuantization::Quarter)?,
        Some(q * 6)
    );
    Ok(())
}

#[test]
fn test_quantization_next_launch_tick_boundaries() -> Result<(), LaunchMatrixError> {
    let sig = TimeSignature::common_four_four();
    let bar = sig.bar_ticks()?;
    assert_eq!(
        LaunchQuantization::Bar.next_launch_tick(0, sig, LaunchQuantization::Bar, true)?,
        0
    );
    assert_eq!(
        LaunchQuantization::Bar.next_launch_tick(0, sig, LaunchQuantization::Bar, false)?,
        bar
    );
    assert_eq!(
        LaunchQuantization::Bar.next_launch_tick(1, sig, LaunchQuantization::Bar, true)?,
        bar
    );
    assert_eq!(
        LaunchQuantization::Quarter.next_launch_tick(
            ticks_per_quarter() + 10,
            sig,
            LaunchQuantization::Bar,
            true
        )?,
        ticks_per_quarter() * 2
    );
    assert_eq!(
        LaunchQuantization::None.next_launch_tick(1234, sig, LaunchQuantization::Bar, true)?,
        1234
    );
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_sig = TimeSignature::new(0, 4);
    assert!(matches!(
        bad_sig,
        Err(LaunchMatrixError::InvalidTimeSignature { .. })
    ));
    if let Err(err) = bad_sig {
        assert!(err.to_string().contains("拍号无效"));
    }

    let bad_multi = LaunchQuantization::MultiBar(1).validate();
    assert!(matches!(
        bad_multi,
        Err(LaunchMatrixError::InvalidMultiBarCount { bars: 1 })
    ));
    if let Err(err) = bad_multi {
        assert!(err.to_string().contains("多小节量化步长无效"));
    }

    let bad_global = SessionLaunchMatrix::new(
        TimeSignature::common_four_four(),
        LaunchQuantization::Global,
    );
    assert!(matches!(
        bad_global,
        Err(LaunchMatrixError::GlobalQuantizationRecursive)
    ));
    if let Err(err) = bad_global {
        assert!(err.to_string().contains("全局量化不可设置"));
    }

    let bad_clip = ClipSlotSpec::new(1, 0, "空时长", 0);
    assert!(matches!(
        bad_clip,
        Err(LaunchMatrixError::InvalidClipLength { .. })
    ));
    if let Err(err) = bad_clip {
        assert!(err.to_string().contains("片段长度无效"));
    }

    let empty_scene = SceneSpec::new(0, "   ");
    assert!(matches!(
        empty_scene,
        Err(LaunchMatrixError::EmptyName { .. })
    ));
}

#[test]
fn test_trigger_mode_press_and_release() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut clip = ClipSlotSpec::new(1, 0, "鼓组循环", ticks_per_quarter() * 4)?;
    clip.quantization = LaunchQuantization::Quarter;
    clip.launch_mode = LaunchMode::Trigger;
    matrix.set_clip_slot(clip)?;

    matrix.advance_to(100)?;
    let cmd = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    assert!(cmd.is_some());
    if let Some(c) = cmd {
        assert_eq!(c.execute_at_tick, ticks_per_quarter());
        assert!(matches!(
            c.kind,
            QueuedCommandKind::LaunchClip {
                scene_index: 0,
                use_legato: false
            }
        ));
    }

    let rel = matrix.handle_clip_input(1, 0, LaunchInputAction::Release)?;
    assert!(rel.is_none());

    let events = matrix.advance_to(ticks_per_quarter())?;
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0],
        MatrixScheduleEvent::ClipLaunched {
            track_id: 1,
            scene_index: 0,
            at_tick,
            playhead_offset_ticks: 0,
            legato_applied: false,
            ..
        } if at_tick == ticks_per_quarter()
    ));
    Ok(())
}

#[test]
fn test_gate_mode_starts_on_press_and_stops_on_release() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut clip = ClipSlotSpec::new(1, 0, "合成器门控音色", ticks_per_quarter() * 4)?;
    clip.quantization = LaunchQuantization::Eighth;
    clip.launch_mode = LaunchMode::Gate;
    matrix.set_clip_slot(clip)?;

    let eighth = ticks_per_quarter() / 2;
    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let ev_start = matrix.advance_to(0)?;
    assert_eq!(ev_start.len(), 1);
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(0));

    matrix.advance_to(120)?;
    let rel_cmd = matrix.handle_clip_input(1, 0, LaunchInputAction::Release)?;
    assert!(matches!(
        rel_cmd,
        Some(cmd) if cmd.execute_at_tick == eighth && matches!(cmd.kind, QueuedCommandKind::StopTrack)
    ));

    let ev_stop = matrix.advance_to(eighth)?;
    assert_eq!(ev_stop.len(), 1);
    assert!(matches!(
        ev_stop[0],
        MatrixScheduleEvent::ClipStopped {
            track_id: 1,
            scene_index: 0,
            at_tick,
            ..
        } if at_tick == eighth
    ));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_toggle_mode_flips_active_state() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut clip = ClipSlotSpec::new(1, 0, "贝斯开关片段", ticks_per_quarter() * 4)?;
    clip.quantization = LaunchQuantization::None;
    clip.launch_mode = LaunchMode::Toggle;
    matrix.set_clip_slot(clip)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(0)?;
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(0));

    let _ = matrix.advance_to(240)?;
    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let evs = matrix.advance_to(240)?;
    assert_eq!(evs.len(), 1);
    assert!(matches!(evs[0], MatrixScheduleEvent::ClipStopped { .. }));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_repeat_mode_retriggers_on_grid_until_release() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut clip = ClipSlotSpec::new(1, 0, "军鼓滚奏", ticks_per_quarter() * 2)?;
    clip.quantization = LaunchQuantization::Sixteenth;
    clip.launch_mode = LaunchMode::Repeat;
    matrix.set_clip_slot(clip)?;

    let sixteenth = ticks_per_quarter() / 4;
    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let evs = matrix.advance_to(sixteenth * 3)?;
    let launch_ticks: Vec<u64> = evs
        .iter()
        .filter_map(|e| match e {
            MatrixScheduleEvent::ClipLaunched { at_tick, .. } => Some(*at_tick),
            _ => None,
        })
        .collect();
    assert_eq!(
        launch_ticks,
        vec![0, sixteenth, sixteenth * 2, sixteenth * 3]
    );

    let _ = matrix.advance_to(sixteenth * 3 + 10)?;
    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Release)?;
    let stop_evs = matrix.advance_to(sixteenth * 6)?;
    let stops: Vec<u64> = stop_evs
        .iter()
        .filter_map(|e| match e {
            MatrixScheduleEvent::ClipStopped { at_tick, .. } => Some(*at_tick),
            _ => None,
        })
        .collect();
    assert_eq!(stops, vec![sixteenth * 4]);
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_legato_phase_alignment_and_track_exclusivity() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    assert_eq!(
        matrix.exclusivity_policy(),
        TrackExclusivityPolicy::SingleActiveClip
    );
    let bar = ticks_per_quarter() * 4;

    let mut clip_a = ClipSlotSpec::new(1, 0, "旋律变奏甲", bar * 2)?;
    clip_a.quantization = LaunchQuantization::None;
    matrix.set_clip_slot(clip_a)?;

    let mut clip_b = ClipSlotSpec::new(1, 1, "旋律变奏乙", bar)?;
    clip_b.quantization = LaunchQuantization::Quarter;
    clip_b.legato = LegatoSpec {
        enabled: true,
        preserve_loop_phase: true,
        anchor_offset_ticks: 0,
    };
    matrix.set_clip_slot(clip_b)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(0)?;

    matrix.advance_to(bar + ticks_per_quarter() + 120)?;
    let _ = matrix.handle_clip_input(1, 1, LaunchInputAction::Press)?;
    let switch_tick = bar + ticks_per_quarter() * 2;
    let evs = matrix.advance_to(switch_tick)?;

    assert_eq!(evs.len(), 2);
    assert!(matches!(
        evs[0],
        MatrixScheduleEvent::ClipStopped {
            track_id: 1,
            scene_index: 0,
            at_tick,
            ..
        } if at_tick == switch_tick
    ));
    assert!(matches!(
        evs[1],
        MatrixScheduleEvent::ClipLaunched {
            track_id: 1,
            scene_index: 1,
            at_tick,
            playhead_offset_ticks,
            legato_applied: true,
            ..
        } if at_tick == switch_tick && playhead_offset_ticks == ticks_per_quarter() * 2
    ));
    Ok(())
}

#[test]
fn test_legato_helper_clamps_non_looping_clip() -> Result<(), LaunchMatrixError> {
    let phase = compute_legato_start_offset(
        5000,
        3840,
        false,
        LegatoSpec {
            enabled: true,
            preserve_loop_phase: true,
            anchor_offset_ticks: 0,
        },
    )?;
    assert_eq!(phase.target_start_tick, 3840);
    assert!(phase.clamped_to_end);

    let looped = compute_legato_start_offset(
        8000,
        3840,
        true,
        LegatoSpec {
            enabled: true,
            preserve_loop_phase: true,
            anchor_offset_ticks: 160,
        },
    )?;
    assert_eq!(looped.wrapped_loops, 2);
    assert_eq!(looped.target_start_tick, 480);
    assert!(!looped.clamped_to_end);
    Ok(())
}

#[test]
fn test_follow_action_sequence_next_prev_first_last_stop() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let step_len = ticks_per_quarter();

    let mut c0 = ClipSlotSpec::new(1, 0, "段落一", step_len)?;
    c0.quantization = LaunchQuantization::None;
    c0.follow_action = FollowActionSpec {
        enabled: true,
        trigger_after_ticks: step_len,
        primary: FollowActionBranch {
            action: FollowActionKind::Next,
            weight: 100,
        },
        secondary: FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 0,
        },
        seed: 7,
    };

    let mut c1 = ClipSlotSpec::new(1, 1, "段落二", step_len)?;
    c1.quantization = LaunchQuantization::None;
    c1.follow_action = FollowActionSpec {
        enabled: true,
        trigger_after_ticks: step_len,
        primary: FollowActionBranch {
            action: FollowActionKind::Last,
            weight: 10,
        },
        secondary: FollowActionBranch {
            action: FollowActionKind::Prev,
            weight: 0,
        },
        seed: 7,
    };

    let mut c2 = ClipSlotSpec::new(1, 2, "段落三", step_len)?;
    c2.quantization = LaunchQuantization::None;
    c2.follow_action = FollowActionSpec {
        enabled: true,
        trigger_after_ticks: step_len,
        primary: FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 1,
        },
        secondary: FollowActionBranch {
            action: FollowActionKind::First,
            weight: 0,
        },
        seed: 7,
    };

    matrix.set_clip_slot(c0)?;
    matrix.set_clip_slot(c1)?;
    matrix.set_clip_slot(c2)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let evs = matrix.advance_to(step_len * 3)?;

    let launched_scenes: Vec<u16> = evs
        .iter()
        .filter_map(|e| match e {
            MatrixScheduleEvent::ClipLaunched { scene_index, .. } => Some(*scene_index),
            _ => None,
        })
        .collect();
    assert_eq!(launched_scenes, vec![0, 1, 2]);
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_follow_action_deterministic_random_and_other_reproducibility()
-> Result<(), LaunchMatrixError> {
    let run_once = |action_kind: FollowActionKind| -> Result<Vec<u16>, LaunchMatrixError> {
        let mut matrix = build_basic_matrix()?;
        let step_len = ticks_per_quarter();
        for scene in 0..=2 {
            let mut c = ClipSlotSpec::new(1, scene, format!("随机片段{scene}"), step_len)?;
            c.quantization = LaunchQuantization::None;
            c.follow_action = FollowActionSpec {
                enabled: true,
                trigger_after_ticks: step_len,
                primary: FollowActionBranch {
                    action: action_kind,
                    weight: 100,
                },
                secondary: FollowActionBranch {
                    action: FollowActionKind::None,
                    weight: 0,
                },
                seed: 20270101,
            };
            matrix.set_clip_slot(c)?;
        }
        let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
        let evs = matrix.advance_to(step_len * 6)?;
        Ok(evs
            .iter()
            .filter_map(|e| match e {
                MatrixScheduleEvent::ClipLaunched { scene_index, .. } => Some(*scene_index),
                _ => None,
            })
            .collect())
    };

    let rand_a = run_once(FollowActionKind::DeterministicRandom)?;
    let rand_b = run_once(FollowActionKind::DeterministicRandom)?;
    assert_eq!(rand_a, rand_b);
    assert_eq!(rand_a.len(), 7);

    let other_seq = run_once(FollowActionKind::Other)?;
    assert_eq!(other_seq.len(), 7);
    for pair in other_seq.windows(2) {
        assert_ne!(pair[0], pair[1]);
    }
    Ok(())
}

#[test]
fn test_follow_action_other_with_single_clip_stops_gracefully() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let step_len = ticks_per_quarter();
    let mut only_clip = ClipSlotSpec::new(1, 0, "唯一片段", step_len)?;
    only_clip.quantization = LaunchQuantization::None;
    only_clip.follow_action = FollowActionSpec {
        enabled: true,
        trigger_after_ticks: step_len,
        primary: FollowActionBranch {
            action: FollowActionKind::Other,
            weight: 10,
        },
        secondary: FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 0,
        },
        seed: 99,
    };
    matrix.set_clip_slot(only_clip)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let evs = matrix.advance_to(step_len)?;
    assert!(evs.iter().any(|e| matches!(
        e,
        MatrixScheduleEvent::FollowActionEvaluated {
            target_scene_index: None,
            ..
        }
    )));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_mute_group_exclusive_choke_stops_peer_tracks() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut members = BTreeSet::new();
    members.insert(1);
    members.insert(2);
    matrix.register_mute_group(MuteGroupSpec {
        group_id: 10,
        name: "踩镲互斥编组".to_string(),
        mode: MuteGroupMode::ExclusiveChoke,
        muted: false,
        member_tracks: members,
    })?;

    let mut open_hat = ClipSlotSpec::new(1, 0, "开镲", ticks_per_quarter() * 4)?;
    open_hat.quantization = LaunchQuantization::None;
    let mut closed_hat = ClipSlotSpec::new(2, 0, "闭镲", ticks_per_quarter() * 2)?;
    closed_hat.quantization = LaunchQuantization::Quarter;
    matrix.set_clip_slot(open_hat)?;
    matrix.set_clip_slot(closed_hat)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(0)?;
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(0));

    let _ = matrix.advance_to(100)?;
    let _ = matrix.handle_clip_input(2, 0, LaunchInputAction::Press)?;
    let evs = matrix.advance_to(ticks_per_quarter())?;

    assert!(evs.iter().any(|e| matches!(
        e,
        MatrixScheduleEvent::MuteGroupChoked {
            group_id: 10,
            source_track_id: 2,
            choked_track_id: 1,
            choked_scene_index: 0,
            ..
        }
    )));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);
    assert_eq!(matrix.track_state(2).and_then(|s| s.active_scene), Some(0));
    Ok(())
}

#[test]
fn test_mute_group_linked_mute_blocks_launch_and_stops_active() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut members = BTreeSet::new();
    members.insert(1);
    members.insert(3);
    matrix.register_mute_group(MuteGroupSpec {
        group_id: 20,
        name: "铜管静音编组".to_string(),
        mode: MuteGroupMode::LinkedMuteToggle,
        muted: false,
        member_tracks: members,
    })?;

    let mut horn = ClipSlotSpec::new(1, 0, "铜管齐奏", ticks_per_quarter() * 4)?;
    horn.quantization = LaunchQuantization::None;
    matrix.set_clip_slot(horn)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(0)?;
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(0));

    let stop_evs = matrix.set_mute_group_muted(20, true)?;
    assert_eq!(stop_evs.len(), 1);
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let blocked_evs = matrix.advance_to(0)?;
    assert_eq!(blocked_evs.len(), 1);
    assert!(matches!(
        blocked_evs[0],
        MatrixScheduleEvent::LaunchBlockedByMuteGroup {
            group_id: 20,
            track_id: 1,
            scene_index: 0,
            ..
        }
    ));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), None);

    let _ = matrix.set_mute_group_muted(20, false)?;
    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let resume_evs = matrix.advance_to(0)?;
    assert!(matches!(
        resume_evs[0],
        MatrixScheduleEvent::ClipLaunched {
            track_id: 1,
            scene_index: 0,
            ..
        }
    ));
    Ok(())
}

#[test]
fn test_scene_trigger_launches_populated_and_stops_empty_tracks() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    let mut scene_1 = SceneSpec::new(1, "副歌爆发")?;
    scene_1.quantization_override = Some(LaunchQuantization::Half);
    scene_1.tempo_bpm_x100 = Some(12800);
    matrix.register_scene(scene_1)?;

    let mut t1_s0 = ClipSlotSpec::new(1, 0, "底鼓前奏", ticks_per_quarter() * 4)?;
    t1_s0.quantization = LaunchQuantization::None;
    let mut t2_s0 = ClipSlotSpec::new(2, 0, "铺底前奏", ticks_per_quarter() * 4)?;
    t2_s0.quantization = LaunchQuantization::None;
    let mut t1_s1 = ClipSlotSpec::new(1, 1, "底鼓副歌", ticks_per_quarter() * 4)?;
    t1_s1.quantization = LaunchQuantization::Bar;

    matrix.set_clip_slot(t1_s0)?;
    matrix.set_clip_slot(t2_s0)?;
    matrix.set_clip_slot(t1_s1)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.handle_clip_input(2, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(0)?;

    let _ = matrix.advance_to(300)?;
    let cmds = matrix.trigger_scene(1)?;
    assert_eq!(cmds.len(), 2);

    let half_tick = ticks_per_quarter() * 2;
    let evs = matrix.advance_to(half_tick)?;
    assert!(evs.iter().any(|e| matches!(
        e,
        MatrixScheduleEvent::ClipLaunched {
            track_id: 1,
            scene_index: 1,
            at_tick,
            ..
        } if *at_tick == half_tick
    )));
    assert!(evs.iter().any(|e| matches!(
        e,
        MatrixScheduleEvent::ClipStopped {
            track_id: 2,
            scene_index: 0,
            at_tick,
            ..
        } if *at_tick == half_tick
    )));
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(1));
    assert_eq!(matrix.track_state(2).and_then(|s| s.active_scene), None);
    Ok(())
}

#[test]
fn test_diagnostic_snapshot_and_backward_time_guard() -> Result<(), LaunchMatrixError> {
    let mut matrix = build_basic_matrix()?;
    matrix.advance_to(ticks_per_quarter() * 5)?;
    let snap = matrix.diagnostic_snapshot()?;
    assert_eq!(snap.current_tick, ticks_per_quarter() * 5);
    assert_eq!(snap.position_zh, "第 2 小节 第 2 拍 + 0 刻");
    assert_eq!(snap.time_signature_zh, "4/4 拍");
    assert_eq!(snap.global_quantization_zh, "1 小节");
    assert_eq!(snap.track_count, 3);
    assert_eq!(snap.scene_count, 3);
    assert!(max_event_log_capacity() >= 1024);

    let err = matrix.advance_to(ticks_per_quarter() * 2);
    assert!(matches!(
        err,
        Err(LaunchMatrixError::TimeMovedBackward { .. })
    ));
    matrix.validate_all()?;
    Ok(())
}

#[test]
fn test_zh_labels_and_follow_action_jump_to_scene() -> Result<(), LaunchMatrixError> {
    assert_eq!(LaunchMode::Trigger.label_zh(), "单次触发");
    assert_eq!(LaunchMode::Gate.label_zh(), "门控按住");
    assert_eq!(LaunchMode::Toggle.label_zh(), "开关切换");
    assert_eq!(LaunchMode::Repeat.label_zh(), "按住连发");
    assert_eq!(MuteGroupMode::ExclusiveChoke.label_zh(), "编组互斥切断");
    assert_eq!(MuteGroupMode::LinkedMuteToggle.label_zh(), "编组联动静音");
    assert_eq!(FollowActionKind::JumpToScene(2).label_zh(), "跳转至场景 2");

    let mut matrix = build_basic_matrix()?;
    let step = ticks_per_quarter();
    let mut c0 = ClipSlotSpec::new(1, 0, "起点片段", step)?;
    c0.quantization = LaunchQuantization::None;
    c0.follow_action = FollowActionSpec {
        enabled: true,
        trigger_after_ticks: step,
        primary: FollowActionBranch {
            action: FollowActionKind::JumpToScene(2),
            weight: 1,
        },
        secondary: FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 0,
        },
        seed: 5,
    };
    let c2 = ClipSlotSpec::new(1, 2, "直达目标", step)?;
    matrix.set_clip_slot(c0)?;
    matrix.set_clip_slot(c2)?;

    let _ = matrix.handle_clip_input(1, 0, LaunchInputAction::Press)?;
    let _ = matrix.advance_to(step)?;
    assert_eq!(matrix.track_state(1).and_then(|s| s.active_scene), Some(2));
    Ok(())
}
