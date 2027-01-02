use super::*;

fn sample_leg(action: FollowActionKind, weight: u32) -> FollowActionLeg {
    FollowActionLeg {
        action,
        chance_weight: weight,
        cooldown_cycles: 0,
        allow_repeat: true,
    }
}

fn sample_chain() -> FollowActionChainSpec {
    let nodes = vec![
        FollowActionNode {
            slot_index: 0,
            label: String::from("主律动"),
            clip_length_sixteenths: 16,
            trigger_mode: ChainTriggerMode::LinkedToClipLength,
            legs: vec![
                sample_leg(FollowActionKind::Next, 70),
                sample_leg(FollowActionKind::PlayAgain, 30),
            ],
            max_consecutive_visits: 3,
            scene_group: Some(String::from("前奏")),
        },
        FollowActionNode {
            slot_index: 1,
            label: String::from("过门段"),
            clip_length_sixteenths: 12,
            trigger_mode: ChainTriggerMode::OnQuantizedBoundary { grid_sixteenths: 8 },
            legs: vec![
                sample_leg(FollowActionKind::JumpToSlot(2), 60),
                sample_leg(FollowActionKind::Previous, 40),
            ],
            max_consecutive_visits: 2,
            scene_group: Some(String::from("过渡")),
        },
        FollowActionNode {
            slot_index: 2,
            label: String::from("副歌段"),
            clip_length_sixteenths: 32,
            trigger_mode: ChainTriggerMode::AfterBarsBeats {
                bars: 1,
                beats: 2,
                sixteenths: 0,
            },
            legs: vec![
                sample_leg(FollowActionKind::First, 50),
                sample_leg(FollowActionKind::Other, 30),
                sample_leg(FollowActionKind::Stop, 20),
            ],
            max_consecutive_visits: 2,
            scene_group: None,
        },
    ];
    let built = FollowActionChainSpec::from_nodes(nodes, 0, ProbChainLimits::default_spec());
    assert!(built.is_ok());
    match built {
        Ok(spec) => spec,
        Err(err) => {
            assert!(false, "构建示例概率链失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_action_labels_zh() {
    assert_eq!(FollowActionKind::None.label_zh(), "无动作");
    assert_eq!(FollowActionKind::Stop.label_zh(), "停止");
    assert_eq!(FollowActionKind::PlayAgain.label_zh(), "重播当前");
    assert_eq!(FollowActionKind::Previous.label_zh(), "上一片段");
    assert_eq!(FollowActionKind::Next.label_zh(), "下一片段");
    assert_eq!(FollowActionKind::First.label_zh(), "首个片段");
    assert_eq!(FollowActionKind::Last.label_zh(), "末尾片段");
    assert_eq!(FollowActionKind::Any.label_zh(), "任意片段");
    assert_eq!(FollowActionKind::Other.label_zh(), "其他片段");
    assert_eq!(FollowActionKind::JumpToSlot(4).label_zh(), "跳转槽位 4");
}

#[test]
fn test_trigger_sixteenths_calculation() {
    let spec = sample_chain();
    let n0 = spec.nodes.get(&0);
    let n1 = spec.nodes.get(&1);
    let n2 = spec.nodes.get(&2);
    assert!(n0.is_some() && n1.is_some() && n2.is_some());
    if let (Some(a), Some(b), Some(c)) = (n0, n1, n2) {
        assert_eq!(spec.compute_trigger_sixteenths(a), Ok(16));
        assert_eq!(spec.compute_trigger_sixteenths(b), Ok(16));
        assert_eq!(spec.compute_trigger_sixteenths(c), Ok(24));
    }
}

#[test]
fn test_analyze_chain_and_summary() {
    let spec = sample_chain();
    let report_res = spec.analyze_chain();
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.reachable_slots.len(), 3);
        assert!(report.unreachable_slots.is_empty());
        assert!(!report.has_probability_drift);
        assert!(report.total_edges >= 6);
        let mass_sum: f64 = report.stationary_distribution.values().copied().sum();
        assert!((mass_sum - 1.0).abs() < 1e-5);
        assert!(!report.has_dead_end);
        assert!(report.absorbing_slots.is_empty());
        assert!(report.edges_by_slot.contains_key(&0));
    }
    let summary = spec.export_summary_text();
    assert!(summary.is_ok());
    if let Ok(text) = summary {
        assert!(text.contains("后续动作概率链摘要"));
        assert!(text.contains("主律动"));
        assert!(text.contains("默认场景组"));
    }
}

#[test]
fn test_deterministic_simulation() {
    let spec = sample_chain();
    let run_a = spec.simulate(42, 40);
    let run_b = spec.simulate(42, 40);
    assert!(run_a.is_ok());
    assert!(run_b.is_ok());
    if let (Ok(ra), Ok(rb)) = (run_a, run_b) {
        assert_eq!(ra, rb);
        assert!(!ra.steps.is_empty());
        assert_eq!(ra.start_slot, 0);
        assert_eq!(ra.seed, 42);
        assert!(ra.total_elapsed_sixteenths > 0);
        assert!(!ra.visit_histogram.is_empty());
        if ra.stopped_early {
            assert!(ra.stop_reason.is_some());
        }
        let first = &ra.steps[0];
        assert_eq!(first.step_index, 0);
        assert_eq!(first.from_slot, 0);
        assert!(first.drawn_roll >= 0.0 && first.drawn_roll < 1.0);
        assert!(first.trigger_sixteenth > 0);
    }
}

#[test]
fn test_cooldown_and_no_repeat_behavior() {
    let nodes = vec![
        FollowActionNode {
            slot_index: 0,
            label: String::from("循环甲"),
            clip_length_sixteenths: 8,
            trigger_mode: ChainTriggerMode::LinkedToClipLength,
            legs: vec![
                FollowActionLeg {
                    action: FollowActionKind::PlayAgain,
                    chance_weight: 80,
                    cooldown_cycles: 3,
                    allow_repeat: false,
                },
                sample_leg(FollowActionKind::Next, 20),
            ],
            max_consecutive_visits: 1,
            scene_group: None,
        },
        FollowActionNode {
            slot_index: 1,
            label: String::from("循环乙"),
            clip_length_sixteenths: 8,
            trigger_mode: ChainTriggerMode::LinkedToClipLength,
            legs: vec![sample_leg(FollowActionKind::Last, 100)],
            max_consecutive_visits: 2,
            scene_group: None,
        },
    ];
    let spec_res = FollowActionChainSpec::from_nodes(nodes, 0, ProbChainLimits::default_spec());
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        let sim = spec.simulate(0, 6);
        assert!(sim.is_ok());
        if let Ok(report) = sim {
            assert_eq!(report.steps.len(), 6);
            assert!(report.steps[0].cooldown_blocked_count >= 1);
            assert_eq!(report.steps[0].to_slot, Some(1));
        }
    }
}

#[test]
fn test_rebalance_weights_exact_sum() {
    let mut spec = sample_chain();
    let rebalanced = spec.rebalance_weights(2, 100);
    assert!(rebalanced.is_ok());
    if let Ok(weights) = rebalanced {
        let total: u32 = weights.iter().copied().sum();
        assert_eq!(total, 100);
        assert_eq!(weights, vec![50, 30, 20]);
    }
    let bad = spec.rebalance_weights(2, 0);
    assert_eq!(bad, Err(ProbChainError::InvalidTargetWeight { target: 0 }));
    let missing = spec.rebalance_weights(99, 100);
    assert_eq!(missing, Err(ProbChainError::SlotNotFound { slot: 99 }));
}

#[test]
fn test_error_messages_and_validation() {
    let empty = FollowActionChainSpec::from_nodes(vec![], 0, ProbChainLimits::default_spec());
    assert_eq!(empty, Err(ProbChainError::EmptyChain));

    let bad_limits = ProbChainLimits {
        max_nodes: 0,
        ..ProbChainLimits::default_spec()
    };
    let n = FollowActionNode {
        slot_index: 0,
        label: String::from("节点"),
        clip_length_sixteenths: 8,
        trigger_mode: ChainTriggerMode::LinkedToClipLength,
        legs: vec![sample_leg(FollowActionKind::Stop, 10)],
        max_consecutive_visits: 1,
        scene_group: None,
    };
    assert!(FollowActionChainSpec::from_nodes(vec![n.clone()], 0, bad_limits).is_err());

    let dup = FollowActionChainSpec::from_nodes(
        vec![n.clone(), n.clone()],
        0,
        ProbChainLimits::default_spec(),
    );
    assert_eq!(dup, Err(ProbChainError::DuplicateSlot { slot: 0 }));

    let mut bad_jump = n.clone();
    bad_jump.legs = vec![sample_leg(FollowActionKind::JumpToSlot(7), 10)];
    assert_eq!(
        FollowActionChainSpec::from_nodes(vec![bad_jump], 0, ProbChainLimits::default_spec()),
        Err(ProbChainError::InvalidJumpTarget {
            from_slot: 0,
            target_slot: 7,
        })
    );

    let mut zero_w = n.clone();
    zero_w.legs = vec![sample_leg(FollowActionKind::Any, 0)];
    assert_eq!(
        FollowActionChainSpec::from_nodes(vec![zero_w], 0, ProbChainLimits::default_spec()),
        Err(ProbChainError::ZeroTotalWeight { slot: 0 })
    );

    let err_samples = vec![
        ProbChainError::EmptyChain,
        ProbChainError::TooManyNodes {
            count: 99,
            limit: 64,
        },
        ProbChainError::StartSlotMissing { slot: 3 },
        ProbChainError::DuplicateSlot { slot: 1 },
        ProbChainError::EmptyLabel { slot: 2 },
        ProbChainError::InvalidClipLength {
            slot: 0,
            length: 0,
            limit: 1024,
        },
        ProbChainError::InvalidTriggerTiming {
            slot: 0,
            detail: String::from("无效"),
        },
        ProbChainError::TooManyLegs {
            slot: 0,
            count: 9,
            limit: 8,
        },
        ProbChainError::ZeroTotalWeight { slot: 0 },
        ProbChainError::WeightExceeded {
            slot: 0,
            weight: 99999,
            limit: 10000,
        },
        ProbChainError::WeightOverflow { slot: 0 },
        ProbChainError::InvalidJumpTarget {
            from_slot: 0,
            target_slot: 5,
        },
        ProbChainError::InvalidConsecutiveLimit { slot: 0 },
        ProbChainError::InvalidLimits {
            detail: String::from("测试"),
        },
        ProbChainError::InvalidRolloutSteps {
            requested: 0,
            limit: 512,
        },
        ProbChainError::InvalidTargetWeight { target: 0 },
        ProbChainError::SlotNotFound { slot: 4 },
        ProbChainError::NoEligibleCandidate { slot: 0 },
    ];
    for e in err_samples {
        let msg = format!("{}", e);
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_unreachable_and_absorbing_detection() {
    let nodes = vec![
        FollowActionNode {
            slot_index: 0,
            label: String::from("入口"),
            clip_length_sixteenths: 16,
            trigger_mode: ChainTriggerMode::LinkedToClipLength,
            legs: vec![],
            max_consecutive_visits: 1,
            scene_group: None,
        },
        FollowActionNode {
            slot_index: 1,
            label: String::from("孤立"),
            clip_length_sixteenths: 16,
            trigger_mode: ChainTriggerMode::LinkedToClipLength,
            legs: vec![sample_leg(FollowActionKind::None, 10)],
            max_consecutive_visits: 1,
            scene_group: None,
        },
    ];
    let spec_res = FollowActionChainSpec::from_nodes(nodes, 0, ProbChainLimits::default_spec());
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        let rep = spec.analyze_chain();
        assert!(rep.is_ok());
        if let Ok(r) = rep {
            assert!(r.absorbing_slots.contains(&0));
            assert!(r.absorbing_slots.contains(&1));
            assert!(r.unreachable_slots.contains(&1));
            assert!(r.has_dead_end);
        }
        let sim = spec.simulate(7, 5);
        assert!(sim.is_ok());
        if let Ok(s) = sim {
            assert!(s.stopped_early);
            assert!(s.stop_reason.is_some());
        }
    }
}
