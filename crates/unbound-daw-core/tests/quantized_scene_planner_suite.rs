#[path = "../src/quantized_scene_planner/mod.rs"]
mod quantized_scene_planner;

use std::collections::BTreeMap;

use quantized_scene_planner::beat_follow::{
    MAX_SAMPLE_RATE_HZ, MAX_TEMPO_BPM, MIN_SAMPLE_RATE_HZ, MIN_TEMPO_BPM,
    compute_quantized_sample_at, samples_per_bar, samples_per_quarter, validate_sample_rate,
    validate_tempo,
};
use quantized_scene_planner::{
    BeatFollowSnapshot, ChokeResolutionPlan, FollowLinkNode, MAX_FOLLOW_CHAIN_DEPTH,
    MAX_PENDING_TRIGGERS, PLANNER_EXTRA_FIELD_KEY, PendingLaunchEvent, QuantizeDivision,
    QuantizedScenePlanner, ScenePlannerError, TriggerTargetKind,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn contains_han(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn suite_quantize_boundaries_across_all_divisions_and_edges() -> TestResult {
    let planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let divisions = [
        (QuantizeDivision::Immediate, 1_u64),
        (QuantizeDivision::Sixteenth, 6_000_u64),
        (QuantizeDivision::Eighth, 12_000_u64),
        (QuantizeDivision::Quarter, 24_000_u64),
        (QuantizeDivision::Half, 48_000_u64),
        (QuantizeDivision::Bar1, 96_000_u64),
        (QuantizeDivision::Bar2, 192_000_u64),
        (QuantizeDivision::Bar4, 384_000_u64),
        (QuantizeDivision::Bar8, 768_000_u64),
    ];

    for (division, step) in divisions {
        assert_eq!(planner.compute_quantized_sample(0, division), 0);
        if division == QuantizeDivision::Immediate {
            assert_eq!(planner.compute_quantized_sample(17, division), 17);
            assert_eq!(
                planner.compute_quantized_sample(u64::MAX, division),
                u64::MAX
            );
        } else {
            assert_eq!(planner.compute_quantized_sample(step - 1, division), step);
            assert_eq!(planner.compute_quantized_sample(step, division), step);
            assert_eq!(
                planner.compute_quantized_sample(step + 1, division),
                step.saturating_mul(2)
            );
            assert_eq!(
                planner.compute_quantized_sample(u64::MAX, division),
                u64::MAX
            );
        }
    }

    assert!((samples_per_quarter(48_000, 0.0) - 24_000.0).abs() < 1.0e-6);
    assert!((samples_per_quarter(48_000, f64::NAN) - 24_000.0).abs() < 1.0e-6);
    assert!((samples_per_bar(48_000, 120.0, 3, 4) - 72_000.0).abs() < 1.0e-6);
    assert!((samples_per_bar(48_000, 120.0, 6, 8) - 72_000.0).abs() < 1.0e-6);
    assert!((samples_per_bar(48_000, 120.0, 0, 0) - 96_000.0).abs() < 1.0e-6);
    assert_eq!(
        compute_quantized_sample_at(48_000, 120.0, 3, 4, 100, QuantizeDivision::Bar1),
        72_000
    );
    assert_eq!(
        compute_quantized_sample_at(44_100, 120.0, 4, 4, 1, QuantizeDivision::Quarter),
        22_050
    );
    assert_eq!(
        compute_quantized_sample_at(96_000, 120.0, 4, 4, 1, QuantizeDivision::Sixteenth),
        12_000
    );
    Ok(())
}

#[test]
fn suite_sample_rate_and_tempo_boundary_validation() {
    assert!(validate_sample_rate(MIN_SAMPLE_RATE_HZ).is_ok());
    assert!(validate_sample_rate(MAX_SAMPLE_RATE_HZ).is_ok());
    assert_eq!(
        validate_sample_rate(MIN_SAMPLE_RATE_HZ - 1),
        Err(ScenePlannerError::InvalidSampleRate {
            sample_rate_hz: MIN_SAMPLE_RATE_HZ - 1,
        })
    );
    assert_eq!(
        validate_sample_rate(MAX_SAMPLE_RATE_HZ + 1),
        Err(ScenePlannerError::InvalidSampleRate {
            sample_rate_hz: MAX_SAMPLE_RATE_HZ + 1,
        })
    );

    assert!(validate_tempo(MIN_TEMPO_BPM).is_ok());
    assert!(validate_tempo(MAX_TEMPO_BPM).is_ok());
    assert!(matches!(
        validate_tempo(MIN_TEMPO_BPM - 0.01),
        Err(ScenePlannerError::InvalidTempo { .. })
    ));
    assert!(matches!(
        validate_tempo(MAX_TEMPO_BPM + 0.01),
        Err(ScenePlannerError::InvalidTempo { .. })
    ));
    assert!(matches!(
        validate_tempo(f64::NAN),
        Err(ScenePlannerError::InvalidTempo { .. })
    ));
    assert!(matches!(
        validate_tempo(f64::INFINITY),
        Err(ScenePlannerError::InvalidTempo { .. })
    ));
}

#[test]
fn suite_beat_follow_slew_clamping_and_lock() -> TestResult {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 3, 4)?;
    planner.set_target_bpm(140.0)?;

    let frozen = planner.advance_beat_follow(0, f64::NAN);
    assert!((frozen.current_bpm - 120.0).abs() < 1.0e-9);
    assert!(!frozen.locked);
    assert_eq!(frozen.time_sig_num, 3);
    assert_eq!(frozen.time_sig_den, 4);

    let clamped_low = planner.advance_beat_follow(12_000, -5.0);
    assert!((clamped_low.current_bpm - 120.0).abs() < 1.0e-9);
    assert!(!clamped_low.locked);

    let mid = planner.advance_beat_follow(24_000, 0.5);
    assert!((mid.current_bpm - 130.0).abs() < 1.0e-9);
    assert!(!mid.locked);
    assert!((0.0..1.0).contains(&mid.beat_phase_0_to_1));
    assert!((0.0..1.0).contains(&mid.bar_phase_0_to_1));

    let clamped_high = planner.advance_beat_follow(96_000, 5.0);
    assert!((clamped_high.current_bpm - 140.0).abs() < 1.0e-9);
    assert!(clamped_high.locked);
    Ok(())
}

#[test]
fn suite_scene_queueing_ordering_cancellation_and_refill() -> TestResult {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;

    let e_bar = planner.schedule_trigger(
        500,
        TriggerTargetKind::FullScene,
        None,
        Some(String::from("scene_bar")),
        QuantizeDivision::Bar1,
        Some(String::from("main")),
    )?;
    let e_q_first = planner.schedule_trigger(
        500,
        TriggerTargetKind::ClipSlot,
        Some(String::from("trk_a")),
        Some(String::from("scene_q")),
        QuantizeDivision::Quarter,
        Some(String::from("hats")),
    )?;
    let e_q_second = planner.schedule_trigger(
        1_000,
        TriggerTargetKind::StopTrack,
        Some(String::from("trk_b")),
        None,
        QuantizeDivision::Quarter,
        None,
    )?;
    assert_eq!(e_q_first.scheduled_sample, e_q_second.scheduled_sample);
    assert!(e_q_first.event_id < e_q_second.event_id);
    assert_eq!(planner.pending_count(), 3);

    let early = planner.pop_due_events(23_999);
    assert!(early.is_empty());
    let due_q = planner.pop_due_events(24_000);
    assert_eq!(due_q.len(), 2);
    assert_eq!(due_q[0].event_id, e_q_first.event_id);
    assert_eq!(due_q[1].event_id, e_q_second.event_id);
    assert_eq!(planner.pending_count(), 1);

    planner.clear_pending();
    assert_eq!(planner.pending_count(), 0);
    assert!(planner.pop_due_events(u64::MAX).is_empty());

    let mut last_id = e_bar.event_id;
    for _ in 0..MAX_PENDING_TRIGGERS {
        let item = planner.schedule_trigger(
            100,
            TriggerTargetKind::StopAll,
            None,
            None,
            QuantizeDivision::Immediate,
            None,
        )?;
        assert!(item.event_id > last_id);
        last_id = item.event_id;
    }

    assert_eq!(
        planner.schedule_trigger(
            100,
            TriggerTargetKind::FullScene,
            None,
            Some(String::from("overflow")),
            QuantizeDivision::Immediate,
            None,
        ),
        Err(ScenePlannerError::QueueFull {
            count: MAX_PENDING_TRIGGERS,
            max: MAX_PENDING_TRIGGERS,
        })
    );
    Ok(())
}

#[test]
fn suite_choke_group_switching_and_idempotency() -> TestResult {
    let mut planner = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;

    let p1 = planner.resolve_choke_group("hats", "open_hat");
    assert!(p1.started_tracks.contains("open_hat"));
    assert!(p1.stopped_tracks.is_empty());

    let p2 = planner.resolve_choke_group("hats", "open_hat");
    assert!(p2.started_tracks.contains("open_hat"));
    assert!(p2.stopped_tracks.is_empty());

    let p3 = planner.resolve_choke_group("hats", "closed_hat");
    assert!(p3.started_tracks.contains("closed_hat"));
    assert!(p3.stopped_tracks.contains("open_hat"));
    assert_eq!(p3.stopped_tracks.len(), 1);

    let p4 = planner.resolve_choke_group("lead", "mono_synth");
    assert!(p4.stopped_tracks.is_empty());
    assert_eq!(p4.active_by_group.len(), 2);
    assert_eq!(
        p4.active_by_group.get("hats").map(String::as_str),
        Some("closed_hat")
    );
    assert_eq!(
        p4.active_by_group.get("lead").map(String::as_str),
        Some("mono_synth")
    );
    Ok(())
}

#[test]
fn suite_follow_chain_depth_cycle_and_missing_scene_boundaries() -> TestResult {
    let mut exact_max_nodes = Vec::new();
    for idx in 0..MAX_FOLLOW_CHAIN_DEPTH {
        let next = if idx + 1 < MAX_FOLLOW_CHAIN_DEPTH {
            Some(format!("scene_{}", idx + 1))
        } else {
            None
        };
        exact_max_nodes.push(FollowLinkNode {
            scene_id: format!("scene_{idx}"),
            next_scene_id: next,
            after_cycles: 1,
        });
    }
    let valid_chain = QuantizedScenePlanner::validate_follow_chain(&exact_max_nodes, "scene_0")?;
    assert_eq!(valid_chain.len(), MAX_FOLLOW_CHAIN_DEPTH);

    exact_max_nodes.push(FollowLinkNode {
        scene_id: format!("scene_{MAX_FOLLOW_CHAIN_DEPTH}"),
        next_scene_id: None,
        after_cycles: 1,
    });
    if let Some(last) = exact_max_nodes.get_mut(MAX_FOLLOW_CHAIN_DEPTH - 1) {
        last.next_scene_id = Some(format!("scene_{MAX_FOLLOW_CHAIN_DEPTH}"));
    }
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&exact_max_nodes, "scene_0"),
        Err(ScenePlannerError::FollowChainTooDeep {
            depth: MAX_FOLLOW_CHAIN_DEPTH + 1,
            max: MAX_FOLLOW_CHAIN_DEPTH,
        })
    );

    let self_cycle = vec![FollowLinkNode {
        scene_id: String::from("solo"),
        next_scene_id: Some(String::from("solo")),
        after_cycles: 2,
    }];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&self_cycle, "solo"),
        Err(ScenePlannerError::FollowActionCycle {
            scene_id: String::from("solo"),
        })
    );

    let missing_next = vec![FollowLinkNode {
        scene_id: String::from("intro"),
        next_scene_id: Some(String::from("drop")),
        after_cycles: 4,
    }];
    assert_eq!(
        QuantizedScenePlanner::validate_follow_chain(&missing_next, "intro"),
        Err(ScenePlannerError::UnknownTargetScene {
            scene_id: String::from("drop"),
        })
    );
    Ok(())
}

#[test]
fn suite_deterministic_fingerprint_for_planner_state_and_choke_order() -> TestResult {
    let build_events = || -> Result<Vec<PendingLaunchEvent>, ScenePlannerError> {
        let mut planner = QuantizedScenePlanner::new(48_000, 128.0, 4, 4)?;
        planner.schedule_trigger(
            1_000,
            TriggerTargetKind::FullScene,
            None,
            Some(String::from("intro")),
            QuantizeDivision::Bar1,
            Some(String::from("master")),
        )?;
        planner.schedule_trigger(
            1_500,
            TriggerTargetKind::ClipSlot,
            Some(String::from("drums")),
            Some(String::from("verse")),
            QuantizeDivision::Quarter,
            Some(String::from("kit")),
        )?;
        Ok(planner.pop_due_events(u64::MAX))
    };

    let json_a = serde_json::to_vec(&build_events()?)?;
    let json_b = serde_json::to_vec(&build_events()?)?;
    assert_eq!(json_a, json_b);
    assert_eq!(fnv1a_64(&json_a), fnv1a_64(&json_b));

    let mut mutated = build_events()?;
    mutated[0].scheduled_sample = mutated[0].scheduled_sample.saturating_add(1);
    let json_mutated = serde_json::to_vec(&mutated)?;
    assert_ne!(fnv1a_64(&json_a), fnv1a_64(&json_mutated));

    let mut p_order_a = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let _ = p_order_a.resolve_choke_group("hats", "closed_hat");
    let plan_a = p_order_a.resolve_choke_group("bass", "sub_bass");

    let mut p_order_b = QuantizedScenePlanner::new(48_000, 120.0, 4, 4)?;
    let _ = p_order_b.resolve_choke_group("bass", "sub_bass");
    let plan_b = p_order_b.resolve_choke_group("hats", "closed_hat");

    assert_eq!(
        fnv1a_64(&serde_json::to_vec(&plan_a.active_by_group)?),
        fnv1a_64(&serde_json::to_vec(&plan_b.active_by_group)?)
    );
    Ok(())
}

#[test]
fn suite_json_roundtrip_for_all_public_serde_types() -> TestResult {
    let mut planner = QuantizedScenePlanner::new(48_000, 125.0, 5, 4)?;
    let snapshot: BeatFollowSnapshot = planner.advance_beat_follow(24_000, 0.5);
    let snap_roundtrip: BeatFollowSnapshot =
        serde_json::from_str(&serde_json::to_string(&snapshot)?)?;
    assert_eq!(snapshot, snap_roundtrip);

    let event: PendingLaunchEvent = planner.schedule_trigger(
        5_000,
        TriggerTargetKind::ClipSlot,
        Some(String::from("trk_1")),
        Some(String::from("scene_1")),
        QuantizeDivision::Bar2,
        Some(String::from("choke_a")),
    )?;
    let event_roundtrip: PendingLaunchEvent =
        serde_json::from_str(&serde_json::to_string(&event)?)?;
    assert_eq!(event, event_roundtrip);

    let _ = planner.resolve_choke_group("choke_a", "trk_1");
    let plan: ChokeResolutionPlan = planner.resolve_choke_group("choke_a", "trk_2");
    let plan_roundtrip: ChokeResolutionPlan =
        serde_json::from_str(&serde_json::to_string(&plan)?)?;
    assert_eq!(plan, plan_roundtrip);

    let nodes = vec![
        FollowLinkNode {
            scene_id: String::from("a"),
            next_scene_id: Some(String::from("b")),
            after_cycles: 4,
        },
        FollowLinkNode {
            scene_id: String::from("b"),
            next_scene_id: None,
            after_cycles: 0,
        },
    ];
    let nodes_roundtrip: Vec<FollowLinkNode> =
        serde_json::from_str(&serde_json::to_string(&nodes)?)?;
    assert_eq!(nodes, nodes_roundtrip);

    let all_divisions = [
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
    let divisions_roundtrip: Vec<QuantizeDivision> =
        serde_json::from_str(&serde_json::to_string(&all_divisions)?)?;
    assert_eq!(divisions_roundtrip, all_divisions);

    let all_kinds = [
        TriggerTargetKind::ClipSlot,
        TriggerTargetKind::FullScene,
        TriggerTargetKind::StopTrack,
        TriggerTargetKind::StopAll,
    ];
    let kinds_roundtrip: Vec<TriggerTargetKind> =
        serde_json::from_str(&serde_json::to_string(&all_kinds)?)?;
    assert_eq!(kinds_roundtrip, all_kinds);

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra_fields.insert(
        String::from(PLANNER_EXTRA_FIELD_KEY),
        serde_json::to_value(&snapshot)?,
    );
    let extra_roundtrip: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&serde_json::to_string(&extra_fields)?)?;
    assert_eq!(extra_roundtrip, extra_fields);
    assert_eq!(PLANNER_EXTRA_FIELD_KEY, "quantized_scene_planner_v1");
    Ok(())
}

#[test]
fn suite_all_error_variants_use_simplified_chinese_messages() {
    let cases = [
        (
            ScenePlannerError::InvalidSampleRate {
                sample_rate_hz: 4000,
            },
            "采样率非法",
        ),
        (
            ScenePlannerError::QueueFull {
                count: 128,
                max: 128,
            },
            "待执行触发队列已满",
        ),
        (
            ScenePlannerError::FollowActionCycle {
                scene_id: String::from("s_loop"),
            },
            "检测到跟拍动作循环引用",
        ),
        (
            ScenePlannerError::FollowChainTooDeep { depth: 17, max: 16 },
            "跟拍动作链深度超出上限",
        ),
        (
            ScenePlannerError::ChokeGroupConflict {
                group_id: String::from("grp_1"),
                track_id: String::from("trk_a"),
                conflict_track_id: String::from("trk_b"),
            },
            "检测到互斥组冲突",
        ),
        (
            ScenePlannerError::UnknownTargetScene {
                scene_id: String::from("s_missing"),
            },
            "目标场景不存在",
        ),
        (
            ScenePlannerError::InvalidTempo {
                bpm: String::from("999"),
            },
            "速度参数非法",
        ),
    ];

    for (err, required_phrase) in cases {
        let message = err.to_string();
        assert!(contains_han(&message));
        assert!(message.contains(required_phrase));
        assert!(!message.contains("invalid"));
        assert!(!message.contains("unknown"));
    }
}
