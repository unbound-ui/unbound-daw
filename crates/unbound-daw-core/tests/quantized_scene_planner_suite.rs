use std::collections::{BTreeMap, BTreeSet};

#[allow(dead_code)]
#[path = "../src/quantized_scene_planner/mod.rs"]
mod quantized_scene_planner;

use quantized_scene_planner::beat_follow::{
    MAX_SAMPLE_RATE_HZ, MAX_TEMPO_BPM, MIN_SAMPLE_RATE_HZ, MIN_TEMPO_BPM,
    advance_beat_follow_state, compute_quantized_sample_at, samples_per_bar, samples_per_quarter,
    validate_sample_rate, validate_tempo,
};
use quantized_scene_planner::choke_solver::{resolve_choke_group_state, validate_follow_chain_nodes};
use quantized_scene_planner::{
    BeatFollowSnapshot, ChokeResolutionPlan, FollowLinkNode, MAX_FOLLOW_CHAIN_DEPTH,
    MAX_PENDING_TRIGGERS, PLANNER_EXTRA_FIELD_KEY, PendingLaunchEvent, QuantizeDivision,
    QuantizedScenePlanner, ScenePlannerError, TriggerTargetKind,
};

#[test]
fn quantization_boundaries_cover_all_divisions_and_on_grid_hits() -> Result<(), ScenePlannerError> {
    let planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let cases = [
        (QuantizeDivision::Immediate, 1_000_u64, 1_000_u64),
        (QuantizeDivision::Sixteenth, 1_000_u64, 6_000_u64),
        (QuantizeDivision::Sixteenth, 6_000_u64, 6_000_u64),
        (QuantizeDivision::Eighth, 1_000_u64, 12_000_u64),
        (QuantizeDivision::Eighth, 12_000_u64, 12_000_u64),
        (QuantizeDivision::Quarter, 1_000_u64, 24_000_u64),
        (QuantizeDivision::Quarter, 24_000_u64, 24_000_u64),
        (QuantizeDivision::Half, 1_000_u64, 48_000_u64),
        (QuantizeDivision::Half, 48_000_u64, 48_000_u64),
        (QuantizeDivision::Bar1, 1_000_u64, 96_000_u64),
        (QuantizeDivision::Bar1, 96_000_u64, 96_000_u64),
        (QuantizeDivision::Bar2, 1_000_u64, 192_000_u64),
        (QuantizeDivision::Bar2, 192_000_u64, 192_000_u64),
        (QuantizeDivision::Bar4, 1_000_u64, 384_000_u64),
        (QuantizeDivision::Bar4, 384_000_u64, 384_000_u64),
        (QuantizeDivision::Bar8, 1_000_u64, 768_000_u64),
        (QuantizeDivision::Bar8, 768_000_u64, 768_000_u64),
    ];

    for (division, now_sample, target_sample) in cases {
        assert_eq!(
            planner.compute_quantized_sample(now_sample, division),
            target_sample
        );
    }

    assert_eq!(
        planner.compute_quantized_sample(0, QuantizeDivision::Bar8),
        0
    );
    Ok(())
}

#[test]
fn quantization_boundaries_respect_odd_meters_and_extreme_rates() -> Result<(), ScenePlannerError> {
    let waltz = QuantizedScenePlanner::new(48_000, 120.0, 3, 4)?;
    assert_eq!(
        waltz.compute_quantized_sample(100, QuantizeDivision::Bar1),
        72_000
    );
    assert_eq!(
        waltz.compute_quantized_sample(72_001, QuantizeDivision::Bar1),
        144_000
    );

    let compound = QuantizedScenePlanner::new(48_000, 120.0, 6, 8)?;
    assert_eq!(
        compound.compute_quantized_sample(100, QuantizeDivision::Bar1),
        72_000
    );

    let odd_seven_eight = QuantizedScenePlanner::new(48_000, 120.0, 7, 8)?;
    assert_eq!(
        odd_seven_eight.compute_quantized_sample(1, QuantizeDivision::Bar1),
        84_000
    );

    let zero_meter = QuantizedScenePlanner::new(48_000, 120.0, 0, 0)?;
    assert_eq!(
        zero_meter.compute_quantized_sample(1, QuantizeDivision::Bar1),
        96_000
    );

    assert!((samples_per_quarter(48_000, 0.0) - 24_000.0).abs() < 1.0e-6);
    assert!((samples_per_quarter(48_000, f64::NAN) - 24_000.0).abs() < 1.0e-6);
    assert!((samples_per_bar(44_100, 120.0, 4, 4) - 88_200.0).abs() < 1.0e-6);

    let min_planner = QuantizedScenePlanner::new(MIN_SAMPLE_RATE_HZ, MIN_TEMPO_BPM, 4, 4)?;
    assert_eq!(
        min_planner.compute_quantized_sample(1, QuantizeDivision::Quarter),
        24_000
    );

    let max_planner = QuantizedScenePlanner::new(MAX_SAMPLE_RATE_HZ, MAX_TEMPO_BPM, 4, 4)?;
    assert_eq!(
        max_planner.compute_quantized_sample(1, QuantizeDivision::Quarter),
        76_800
    );

    let saturated =
        compute_quantized_sample_at(48_000, 120.0, 4, 4, u64::MAX, QuantizeDivision::Bar8);
    assert_eq!(saturated, u64::MAX);
    Ok(())
}

#[test]
fn beat_follow_clamps_alpha_slews_and_tracks_non_four_four_bars() -> Result<(), ScenePlannerError>
{
    let mut bpm = 120.0_f64;
    let clamped_nan = advance_beat_follow_state(48_000, &mut bpm, 140.0, 4, 4, 0, f64::NAN);
    assert!((clamped_nan.current_bpm - 120.0).abs() < 1.0e-9);
    assert!(!clamped_nan.locked);

    let clamped_neg = advance_beat_follow_state(48_000, &mut bpm, 140.0, 4, 4, 24_000, -5.0);
    assert!((clamped_neg.current_bpm - 120.0).abs() < 1.0e-9);
    assert_eq!(clamped_neg.beat_in_bar, 1);

    let clamped_high = advance_beat_follow_state(48_000, &mut bpm, 140.0, 4, 4, 96_000, 3.0);
    assert!((clamped_high.current_bpm - 140.0).abs() < 1.0e-9);
    assert!(clamped_high.locked);

    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 3, 4)?;
    planner.set_target_bpm(120.000_5)?;
    let locked_snap = planner.advance_beat_follow(72_000, 0.5);
    assert!(locked_snap.locked);
    assert_eq!(locked_snap.bar_index, 1);
    assert_eq!(locked_snap.beat_in_bar, 0);
    assert!((0.0..1.0).contains(&locked_snap.beat_phase_0_to_1));
    assert!((0.0..1.0).contains(&locked_snap.bar_phase_0_to_1));
    Ok(())
}

#[test]
fn choke_group_conflicts_stop_only_previous_owner_per_group() -> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;

    let p1 = planner.resolve_choke_group("hats", "open_hat");
    assert!(p1.started_tracks.contains("open_hat"));
    assert!(p1.stopped_tracks.is_empty());

    let p2 = planner.resolve_choke_group("hats", "open_hat");
    assert!(p2.started_tracks.contains("open_hat"));
    assert!(p2.stopped_tracks.is_empty());

    let p3 = planner.resolve_choke_group("hats", "closed_hat");
    assert!(p3.started_tracks.contains("closed_hat"));
    assert_eq!(p3.stopped_tracks.len(), 1);
    assert!(p3.stopped_tracks.contains("open_hat"));

    let p4 = planner.resolve_choke_group("hats", "pedal_hat");
    assert!(p4.started_tracks.contains("pedal_hat"));
    assert_eq!(p4.stopped_tracks.len(), 1);
    assert!(p4.stopped_tracks.contains("closed_hat"));

    let p5 = planner.resolve_choke_group("leads", "synth_a");
    assert!(p5.stopped_tracks.is_empty());
    assert_eq!(
        p5.active_by_group.get("hats").map(String::as_str),
        Some("pedal_hat")
    );
    assert_eq!(
        p5.active_by_group.get("leads").map(String::as_str),
        Some("synth_a")
    );

    let mut raw_owners = BTreeMap::new();
    let r1 = resolve_choke_group_state(&mut raw_owners, "perc", "clap");
    assert!(r1.stopped_tracks.is_empty());
    let r2 = resolve_choke_group_state(&mut raw_owners, "perc", "snare");
    assert!(r2.stopped_tracks.contains("clap"));
    assert_eq!(
        raw_owners.get("perc").map(String::as_str),
        Some("snare")
    );
    Ok(())
}

#[test]
fn queue_orders_same_sample_events_deterministically_and_drains_by_cutoff()
-> Result<(), ScenePlannerError> {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let e1 = planner.schedule_trigger(
        500,
        TriggerTargetKind::FullScene,
        None,
        Some(String::from("scene_a")),
        QuantizeDivision::Quarter,
        Some(String::from("main")),
    )?;
    let e2 = planner.schedule_trigger(
        1_200,
        TriggerTargetKind::ClipSlot,
        Some(String::from("track_1")),
        Some(String::from("scene_a")),
        QuantizeDivision::Quarter,
        Some(String::from("drums")),
    )?;
    let e3 = planner.schedule_trigger(
        500,
        TriggerTargetKind::StopTrack,
        Some(String::from("track_2")),
        None,
        QuantizeDivision::Bar1,
        None,
    )?;
    let e4 = planner.schedule_trigger(
        24_000,
        TriggerTargetKind::StopAll,
        None,
        None,
        QuantizeDivision::Immediate,
        None,
    )?;

    assert_eq!(e1.scheduled_sample, 24_000);
    assert_eq!(e2.scheduled_sample, 24_000);
    assert_eq!(e3.scheduled_sample, 96_000);
    assert_eq!(e4.scheduled_sample, 24_000);
    assert!(planner.pop_due_events(23_999).is_empty());
    assert_eq!(planner.pending_count(), 4);

    let batch = planner.pop_due_events(24_000);
    let ids: Vec<u64> = batch.iter().map(|item| item.event_id).collect();
    assert_eq!(ids, vec![1, 2, 4]);
    assert_eq!(planner.pending_count(), 1);

    planner.clear_pending();
    assert_eq!(planner.pending_count(), 0);
    assert!(planner.pop_due_events(u64::MAX).is_empty());
    Ok(())
}

#[test]
fn error_paths_validate_rates_tempos_queue_capacity_and_follow_chains()
-> Result<(), ScenePlannerError> {
    for bad_rate in [0_u32, 7_999, 384_001, u32::MAX] {
        assert_eq!(
            validate_sample_rate(bad_rate),
            Err(ScenePlannerError::InvalidSampleRate {
                sample_rate_hz: bad_rate
            })
        );
        assert_eq!(
            QuantizedScenePlanner::new(bad_rate, 120.0, 4, 4).err(),
            Some(ScenePlannerError::InvalidSampleRate {
                sample_rate_hz: bad_rate
            })
        );
    }

    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    for bad_bpm in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -12.5,
        0.0,
        19.999,
        300.001,
    ] {
        assert!(matches!(
            validate_tempo(bad_bpm),
            Err(ScenePlannerError::InvalidTempo { .. })
        ));
        assert!(matches!(
            QuantizedScenePlanner::new(48_000, bad_bpm, 4, 4).err(),
            Some(ScenePlannerError::InvalidTempo { .. })
        ));
        assert!(matches!(
            planner.set_target_bpm(bad_bpm).err(),
            Some(ScenePlannerError::InvalidTempo { .. })
        ));
    }

    for _ in 0..MAX_PENDING_TRIGGERS {
        planner.schedule_trigger(
            0,
            TriggerTargetKind::ClipSlot,
            Some(String::from("t")),
            None,
            QuantizeDivision::Immediate,
            None,
        )?;
    }
    assert_eq!(planner.pending_count(), MAX_PENDING_TRIGGERS);
    assert_eq!(
        planner
            .schedule_trigger(
                0,
                TriggerTargetKind::StopAll,
                None,
                None,
                QuantizeDivision::Immediate,
                None,
            )
            .err(),
        Some(ScenePlannerError::QueueFull {
            count: MAX_PENDING_TRIGGERS,
            max: MAX_PENDING_TRIGGERS,
        })
    );
    assert_eq!(planner.pending_count(), MAX_PENDING_TRIGGERS);

    let self_loop = [FollowLinkNode {
        scene_id: String::from("solo"),
        next_scene_id: Some(String::from("solo")),
        after_cycles: 1,
    }];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&self_loop, "solo"),
        Err(ScenePlannerError::FollowActionCycle {
            scene_id: String::from("solo"),
        })
    );

    let entry_cycle = [
        FollowLinkNode {
            scene_id: String::from("intro"),
            next_scene_id: Some(String::from("a")),
            after_cycles: 1,
        },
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
        validate_follow_chain_nodes(&entry_cycle, "intro", MAX_FOLLOW_CHAIN_DEPTH),
        Err(ScenePlannerError::FollowActionCycle {
            scene_id: String::from("a"),
        })
    );

    let empty: [FollowLinkNode; 0] = [];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&empty, "missing"),
        Err(ScenePlannerError::UnknownTargetScene {
            scene_id: String::from("missing"),
        })
    );

    let mut exact_depth = Vec::new();
    for idx in 0..MAX_FOLLOW_CHAIN_DEPTH {
        let next_scene_id = if idx + 1 < MAX_FOLLOW_CHAIN_DEPTH {
            Some(format!("s{}", idx + 1))
        } else {
            None
        };
        exact_depth.push(FollowLinkNode {
            scene_id: format!("s{idx}"),
            next_scene_id,
            after_cycles: 1,
        });
    }
    let valid_chain = QuantizedScenePlanner::validate_follow_chain(&exact_depth, "s0")?;
    assert_eq!(valid_chain.len(), MAX_FOLLOW_CHAIN_DEPTH);

    let mut too_deep = exact_depth;
    if let Some(last) = too_deep.last_mut() {
        last.next_scene_id = Some(format!("s{MAX_FOLLOW_CHAIN_DEPTH}"));
    }
    too_deep.push(FollowLinkNode {
        scene_id: format!("s{MAX_FOLLOW_CHAIN_DEPTH}"),
        next_scene_id: None,
        after_cycles: 1,
    });
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&too_deep, "s0"),
        Err(ScenePlannerError::FollowChainTooDeep {
            depth: MAX_FOLLOW_CHAIN_DEPTH + 1,
            max: MAX_FOLLOW_CHAIN_DEPTH,
        })
    );

    let conflict_err = ScenePlannerError::ChokeGroupConflict {
        group_id: String::from("drums"),
        track_id: String::from("kick_a"),
        conflict_track_id: String::from("kick_b"),
    };
    let all_errors = [
        ScenePlannerError::InvalidSampleRate { sample_rate_hz: 1 },
        ScenePlannerError::QueueFull {
            count: 128,
            max: 128,
        },
        ScenePlannerError::FollowActionCycle {
            scene_id: String::from("s1"),
        },
        ScenePlannerError::FollowChainTooDeep { depth: 17, max: 16 },
        conflict_err,
        ScenePlannerError::UnknownTargetScene {
            scene_id: String::from("ghost"),
        },
        ScenePlannerError::InvalidTempo {
            bpm: String::from("999"),
        },
    ];
    for err in all_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }
    Ok(())
}

#[test]
fn deterministic_json_serialization_and_round_trip() -> Result<(), serde_json::Error> {
    assert_eq!(PLANNER_EXTRA_FIELD_KEY, "quantized_scene_planner_v1");

    let division_order = [
        QuantizeDivision::Immediate,
        QuantizeDivision::Sixteenth,
        QuantizeDivision::Eighth,
        QuantizeDivision::Quarter,
        QuantizeDivision::Half,
        QuantizeDivision::Bar1,
        QuantizeDivision::Bar2,
        QuantizeDivision::Bar4,
        QuantizeDivision::Bar8,
    ];
    assert!(
        division_order
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );

    let event = PendingLaunchEvent {
        event_id: 7,
        target_kind: TriggerTargetKind::ClipSlot,
        track_id: Some(String::from("track_a")),
        scene_id: Some(String::from("scene_2")),
        scheduled_sample: 96_000,
        quantize: QuantizeDivision::Bar1,
        choke_group: Some(String::from("hats")),
    };
    let event_json_a = serde_json::to_string(&event)?;
    let event_json_b = serde_json::to_string(&event)?;
    assert_eq!(event_json_a, event_json_b);
    let event_decoded: PendingLaunchEvent = serde_json::from_str(&event_json_a)?;
    assert_eq!(event_decoded, event);

    let snapshot = BeatFollowSnapshot {
        current_sample: 48_000,
        sample_rate_hz: 48_000,
        current_bpm: 124.5,
        target_bpm: 128.0,
        time_sig_num: 4,
        time_sig_den: 4,
        bar_index: 0,
        beat_in_bar: 2,
        beat_phase_0_to_1: 0.25,
        bar_phase_0_to_1: 0.5625,
        locked: false,
    };
    let snap_json_a = serde_json::to_string(&snapshot)?;
    let snap_json_b = serde_json::to_string(&snapshot)?;
    assert_eq!(snap_json_a, snap_json_b);
    let snap_decoded: BeatFollowSnapshot = serde_json::from_str(&snap_json_a)?;
    assert_eq!(snap_decoded, snapshot);

    let node = FollowLinkNode {
        scene_id: String::from("verse"),
        next_scene_id: Some(String::from("chorus")),
        after_cycles: 4,
    };
    let node_json = serde_json::to_string(&node)?;
    let node_decoded: FollowLinkNode = serde_json::from_str(&node_json)?;
    assert_eq!(node_decoded, node);

    let mut started_a = BTreeSet::new();
    started_a.insert(String::from("z_track"));
    started_a.insert(String::from("a_track"));
    let mut active_a = BTreeMap::new();
    active_a.insert(String::from("z_group"), String::from("t2"));
    active_a.insert(String::from("a_group"), String::from("t1"));
    let plan_a = ChokeResolutionPlan {
        started_tracks: started_a,
        stopped_tracks: BTreeSet::new(),
        active_by_group: active_a,
    };

    let mut started_b = BTreeSet::new();
    started_b.insert(String::from("a_track"));
    started_b.insert(String::from("z_track"));
    let mut active_b = BTreeMap::new();
    active_b.insert(String::from("a_group"), String::from("t1"));
    active_b.insert(String::from("z_group"), String::from("t2"));
    let plan_b = ChokeResolutionPlan {
        started_tracks: started_b,
        stopped_tracks: BTreeSet::new(),
        active_by_group: active_b,
    };

    let plan_json_a = serde_json::to_string(&plan_a)?;
    let plan_json_b = serde_json::to_string(&plan_b)?;
    assert_eq!(plan_json_a, plan_json_b);
    let plan_decoded: ChokeResolutionPlan = serde_json::from_str(&plan_json_a)?;
    assert_eq!(plan_decoded, plan_a);

    for kind in [
        TriggerTargetKind::ClipSlot,
        TriggerTargetKind::FullScene,
        TriggerTargetKind::StopTrack,
        TriggerTargetKind::StopAll,
    ] {
        let encoded = serde_json::to_string(&kind)?;
        let decoded: TriggerTargetKind = serde_json::from_str(&encoded)?;
        assert_eq!(decoded, kind);
    }

    for division in division_order {
        let encoded = serde_json::to_string(&division)?;
        let decoded: QuantizeDivision = serde_json::from_str(&encoded)?;
        assert_eq!(decoded, division);
    }
    Ok(())
}
