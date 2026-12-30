use super::{
    FollowLinkNode, MAX_FOLLOW_CHAIN_DEPTH, MAX_PENDING_TRIGGERS, PLANNER_EXTRA_FIELD_KEY,
    QuantizeDivision, QuantizedScenePlanner, ScenePlannerError, TriggerTargetKind,
};

#[test]
fn validates_sample_rate_boundaries() {
    assert!(QuantizedScenePlanner::new(48_000, 120.0, 4, 4).is_ok());
    assert!(QuantizedScenePlanner::new(8_000, 120.0, 4, 4).is_ok());
    assert!(QuantizedScenePlanner::new(384_000, 120.0, 4, 4).is_ok());
    assert_eq!(
        QuantizedScenePlanner::new(0, 120.0, 4, 4).err(),
        Some(ScenePlannerError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        QuantizedScenePlanner::new(400_000, 120.0, 4, 4).err(),
        Some(ScenePlannerError::InvalidSampleRate {
            sample_rate_hz: 400_000
        })
    );
    assert_eq!(PLANNER_EXTRA_FIELD_KEY, "quantized_scene_planner_v1");
}

#[test]
fn computes_exact_boundary_for_all_nine_quantize_divisions() -> Result<(), ScenePlannerError> {
    let planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let now = 1_000_u64;
    let cases = [
        (QuantizeDivision::Immediate, 1_000_u64),
        (QuantizeDivision::Sixteenth, 6_000_u64),
        (QuantizeDivision::Eighth, 12_000_u64),
        (QuantizeDivision::Quarter, 24_000_u64),
        (QuantizeDivision::Half, 48_000_u64),
        (QuantizeDivision::Bar1, 96_000_u64),
        (QuantizeDivision::Bar2, 192_000_u64),
        (QuantizeDivision::Bar4, 384_000_u64),
        (QuantizeDivision::Bar8, 768_000_u64),
    ];

    for (division, expected) in cases {
        assert_eq!(planner.compute_quantized_sample(now, division), expected);
    }
    assert_eq!(
        planner.compute_quantized_sample(24_000, QuantizeDivision::Quarter),
        24_000
    );
    Ok(())
}

#[test]
fn schedule_trigger_sorts_by_sample_and_enforces_queue_limit() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let late = planner.schedule_trigger(
        10,
        TriggerTargetKind::FullScene,
        None,
        Some(String::from("scene_b")),
        QuantizeDivision::Bar1,
        None,
    )?;
    let early = planner.schedule_trigger(
        10,
        TriggerTargetKind::ClipSlot,
        Some(String::from("track_1")),
        Some(String::from("scene_a")),
        QuantizeDivision::Quarter,
        None,
    )?;
    assert!(early.scheduled_sample < late.scheduled_sample);

    while planner.pending_count() < MAX_PENDING_TRIGGERS {
        planner.schedule_trigger(
            100,
            TriggerTargetKind::StopTrack,
            Some(String::from("track_1")),
            None,
            QuantizeDivision::Immediate,
            None,
        )?;
    }

    let overflow = planner.schedule_trigger(
        100,
        TriggerTargetKind::StopAll,
        None,
        None,
        QuantizeDivision::Immediate,
        None,
    );
    assert_eq!(
        overflow.err(),
        Some(ScenePlannerError::QueueFull {
            count: MAX_PENDING_TRIGGERS,
            max: MAX_PENDING_TRIGGERS,
        })
    );
    let popped = planner.pop_due_events(u64::MAX);
    assert_eq!(popped.first().map(|e| e.event_id), Some(3));
    assert_eq!(popped.first().map(|e| e.scheduled_sample), Some(100));
    assert_eq!(popped.last().map(|e| e.event_id), Some(1));
    assert!(
        popped
            .windows(2)
            .all(|pair| pair[0].scheduled_sample <= pair[1].scheduled_sample)
    );
    Ok(())
}

#[test]
fn pop_due_events_only_returns_events_up_to_cutoff() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    planner.schedule_trigger(
        1_000,
        TriggerTargetKind::ClipSlot,
        Some(String::from("t1")),
        None,
        QuantizeDivision::Quarter,
        None,
    )?;
    planner.schedule_trigger(
        1_000,
        TriggerTargetKind::FullScene,
        None,
        Some(String::from("s1")),
        QuantizeDivision::Bar1,
        None,
    )?;
    let none_due = planner.pop_due_events(23_999);
    assert!(none_due.is_empty());
    assert_eq!(planner.pending_count(), 2);

    let first_due = planner.pop_due_events(24_000);
    assert_eq!(first_due.len(), 1);
    assert_eq!(first_due[0].scheduled_sample, 24_000);
    assert_eq!(planner.pending_count(), 1);
    Ok(())
}

#[test]
fn advance_beat_follow_slews_smoothly_and_bounds_phase() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    planner.set_target_bpm(130.0)?;
    let mut prev_bpm = 120.0_f64;

    for step in 0..20_u64 {
        let snap = planner.advance_beat_follow(step * 4_096, 0.25);
        assert!(snap.current_bpm >= prev_bpm);
        assert!(snap.current_bpm <= 130.0);
        assert!((0.0..1.0).contains(&snap.beat_phase_0_to_1));
        assert!((0.0..1.0).contains(&snap.bar_phase_0_to_1));
        prev_bpm = snap.current_bpm;
    }

    let final_snap = planner.advance_beat_follow(96_000, 1.0);
    assert!(final_snap.locked);
    assert!((final_snap.current_bpm - 130.0).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn bar_index_and_beat_in_bar_advance_across_bar_boundary() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let s0 = planner.advance_beat_follow(0, 0.0);
    assert_eq!(s0.bar_index, 0);
    assert_eq!(s0.beat_in_bar, 0);

    let s1 = planner.advance_beat_follow(24_000, 0.0);
    assert_eq!(s1.bar_index, 0);
    assert_eq!(s1.beat_in_bar, 1);

    let s3 = planner.advance_beat_follow(72_000, 0.0);
    assert_eq!(s3.bar_index, 0);
    assert_eq!(s3.beat_in_bar, 3);

    let s4 = planner.advance_beat_follow(96_000, 0.0);
    assert_eq!(s4.bar_index, 1);
    assert_eq!(s4.beat_in_bar, 0);
    Ok(())
}

#[test]
fn choke_group_switch_stops_previous_owner_and_keeps_winner() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let first = planner.resolve_choke_group("hats", "track_open_hat");
    assert!(first.started_tracks.contains("track_open_hat"));
    assert!(first.stopped_tracks.is_empty());

    let second = planner.resolve_choke_group("hats", "track_closed_hat");
    assert!(second.started_tracks.contains("track_closed_hat"));
    assert!(second.stopped_tracks.contains("track_open_hat"));
    assert_eq!(
        second.active_by_group.get("hats").map(String::as_str),
        Some("track_closed_hat")
    );
    Ok(())
}

#[test]
fn multiple_choke_groups_stay_independent() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let _ = planner.resolve_choke_group("hats", "track_open_hat");
    let bass = planner.resolve_choke_group("bass", "track_sub_bass");
    assert!(bass.stopped_tracks.is_empty());
    assert_eq!(
        bass.active_by_group.get("hats").map(String::as_str),
        Some("track_open_hat")
    );
    assert_eq!(
        bass.active_by_group.get("bass").map(String::as_str),
        Some("track_sub_bass")
    );
    Ok(())
}

#[test]
fn linear_follow_action_chain_expands_in_order() -> Result<(), ScenePlannerError> {
    let nodes = vec![
        FollowLinkNode {
            scene_id: String::from("intro"),
            next_scene_id: Some(String::from("verse")),
            after_cycles: 2,
        },
        FollowLinkNode {
            scene_id: String::from("verse"),
            next_scene_id: Some(String::from("chorus")),
            after_cycles: 4,
        },
        FollowLinkNode {
            scene_id: String::from("chorus"),
            next_scene_id: None,
            after_cycles: 4,
        },
    ];
    let chain = QuantizedScenePlanner::validate_follow_chain(&nodes, "intro")?;
    assert_eq!(chain, vec!["intro", "verse", "chorus"]);
    Ok(())
}

#[test]
fn cyclic_follow_action_chain_returns_cycle_error() {
    let nodes = vec![
        FollowLinkNode {
            scene_id: String::from("a"),
            next_scene_id: Some(String::from("b")),
            after_cycles: 1,
        },
        FollowLinkNode {
            scene_id: String::from("b"),
            next_scene_id: Some(String::from("a")),
            after_cycles: 1,
        },
    ];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&nodes, "a").err(),
        Some(ScenePlannerError::FollowActionCycle {
            scene_id: String::from("a"),
        })
    );
}

#[test]
fn follow_action_chain_exceeding_max_depth_is_rejected() {
    let mut nodes = Vec::new();
    for idx in 0..=MAX_FOLLOW_CHAIN_DEPTH {
        let next = if idx < MAX_FOLLOW_CHAIN_DEPTH {
            Some(format!("s{}", idx + 1))
        } else {
            None
        };
        nodes.push(FollowLinkNode {
            scene_id: format!("s{idx}"),
            next_scene_id: next,
            after_cycles: 1,
        });
    }
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&nodes, "s0").err(),
        Some(ScenePlannerError::FollowChainTooDeep {
            depth: MAX_FOLLOW_CHAIN_DEPTH + 1,
            max: MAX_FOLLOW_CHAIN_DEPTH,
        })
    );
}

#[test]
fn unknown_target_scene_in_follow_chain_is_rejected() {
    let nodes = vec![FollowLinkNode {
        scene_id: String::from("intro"),
        next_scene_id: Some(String::from("missing")),
        after_cycles: 1,
    }];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&nodes, "intro").err(),
        Some(ScenePlannerError::UnknownTargetScene {
            scene_id: String::from("missing"),
        })
    );
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&nodes, "absent").err(),
        Some(ScenePlannerError::UnknownTargetScene {
            scene_id: String::from("absent"),
        })
    );
}

#[test]
fn invalid_tempo_values_are_rejected() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    for bad in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -90.0,
        19.9,
        300.1,
    ] {
        assert!(matches!(
            QuantizedScenePlanner::new(48_000, bad, 4, 4).err(),
            Some(ScenePlannerError::InvalidTempo { .. })
        ));
        assert!(matches!(
            planner.set_target_bpm(bad).err(),
            Some(ScenePlannerError::InvalidTempo { .. })
        ));
    }
    Ok(())
}

#[test]
fn clear_pending_empties_queue() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    planner.schedule_trigger(
        50,
        TriggerTargetKind::FullScene,
        None,
        Some(String::from("scene_1")),
        QuantizeDivision::Bar1,
        Some(String::from("main")),
    )?;
    assert_eq!(planner.pending_count(), 1);
    planner.clear_pending();
    assert_eq!(planner.pending_count(), 0);
    Ok(())
}
