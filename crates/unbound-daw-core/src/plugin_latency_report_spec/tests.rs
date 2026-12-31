use super::*;

fn sample_report(
    plugin_id: &str,
    reported_samples: u64,
    sequence: u64,
    bypassed: bool,
) -> PluginLatencyReport {
    PluginLatencyReport {
        plugin_id: plugin_id.to_owned(),
        reported_samples,
        lookahead_samples: if bypassed { 0 } else { reported_samples / 2 },
        oversampling_factor: 2,
        sample_rate_hz: 48_000,
        sequence,
        change_reason: LatencyChangeReason::LookaheadAdjust,
        bypassed,
        dynamic_allowed: true,
    }
}

fn build_parallel_bus_graph() -> Result<PdcGraph, LatencySpecError> {
    let mut graph = PdcGraph::new(48_000)?;
    graph.add_node(PdcNode {
        id: "trk_vocal".to_owned(),
        label: "人声轨".to_owned(),
        kind: RoutingNodeKind::Track,
        plugin_ids: vec!["eq_a".to_owned(), "comp_a".to_owned()],
        extra_fixed_samples: 0,
        bypassed: false,
    })?;
    graph.add_node(PdcNode {
        id: "trk_dry".to_owned(),
        label: "干声轨".to_owned(),
        kind: RoutingNodeKind::Track,
        plugin_ids: vec!["eq_b".to_owned()],
        extra_fixed_samples: 0,
        bypassed: false,
    })?;
    graph.add_node(PdcNode {
        id: "bus_mix".to_owned(),
        label: "混音总线".to_owned(),
        kind: RoutingNodeKind::ParallelBus,
        plugin_ids: vec!["lim_master".to_owned()],
        extra_fixed_samples: 0,
        bypassed: false,
    })?;
    graph.add_node(PdcNode {
        id: "master".to_owned(),
        label: "主输出".to_owned(),
        kind: RoutingNodeKind::MasterBus,
        plugin_ids: Vec::new(),
        extra_fixed_samples: 16,
        bypassed: false,
    })?;
    graph.add_edge(PdcEdge {
        from: "trk_vocal".to_owned(),
        to: "bus_mix".to_owned(),
        is_sidechain: false,
        enabled: true,
    })?;
    graph.add_edge(PdcEdge {
        from: "trk_dry".to_owned(),
        to: "bus_mix".to_owned(),
        is_sidechain: false,
        enabled: true,
    })?;
    graph.add_edge(PdcEdge {
        from: "bus_mix".to_owned(),
        to: "master".to_owned(),
        is_sidechain: false,
        enabled: true,
    })?;
    Ok(graph)
}

#[test]
fn report_validation_and_monotonic_sequence() -> Result<(), LatencySpecError> {
    let mut tracker = LatencyReportTracker::new();
    let r1 = sample_report("comp_a", 256, 1, false);
    let receipt1 = tracker.submit_report(r1)?;
    assert_eq!(receipt1.previous_effective_samples, 0);
    assert_eq!(receipt1.new_effective_samples, 256);
    assert_eq!(receipt1.delta_samples, 256);
    assert!(receipt1.changed);

    let stale = sample_report("comp_a", 512, 1, false);
    let err = tracker.submit_report(stale);
    assert!(matches!(
        err,
        Err(LatencySpecError::StaleReportSequence { .. })
    ));

    let bypassed = sample_report("comp_a", 256, 2, true);
    let receipt2 = tracker.submit_report(bypassed)?;
    assert_eq!(receipt2.new_effective_samples, 0);
    assert_eq!(receipt2.delta_samples, -256);
    assert_eq!(tracker.effective_latency("comp_a"), Some(0));
    Ok(())
}

#[test]
fn report_rejects_invalid_fields() {
    let mut bad_rate = sample_report("eq_a", 128, 1, false);
    bad_rate.sample_rate_hz = 123;
    assert!(matches!(
        bad_rate.validate(),
        Err(LatencySpecError::InvalidSampleRate { .. })
    ));

    let mut bad_os = sample_report("eq_a", 128, 1, false);
    bad_os.oversampling_factor = 3;
    assert!(matches!(
        bad_os.validate(),
        Err(LatencySpecError::InvalidOversampling { .. })
    ));

    let mut bad_lookahead = sample_report("eq_a", 128, 1, false);
    bad_lookahead.lookahead_samples = 256;
    assert!(matches!(
        bad_lookahead.validate(),
        Err(LatencySpecError::LookaheadExceedsLatency { .. })
    ));

    let mut huge = sample_report("eq_a", 999_999_999, 1, false);
    huge.lookahead_samples = 0;
    assert!(matches!(
        huge.validate(),
        Err(LatencySpecError::LatencyExceedsLimit { .. })
    ));
}

#[test]
fn dynamic_change_forbidden_unless_bypass_toggle() -> Result<(), LatencySpecError> {
    let mut tracker = LatencyReportTracker::new();
    let initial = PluginLatencyReport {
        plugin_id: "fixed_fx".to_owned(),
        reported_samples: 64,
        lookahead_samples: 0,
        oversampling_factor: 1,
        sample_rate_hz: 48_000,
        sequence: 1,
        change_reason: LatencyChangeReason::InitialLoad,
        bypassed: false,
        dynamic_allowed: false,
    };
    tracker.submit_report(initial)?;

    let dynamic_try = PluginLatencyReport {
        plugin_id: "fixed_fx".to_owned(),
        reported_samples: 128,
        lookahead_samples: 0,
        oversampling_factor: 1,
        sample_rate_hz: 48_000,
        sequence: 2,
        change_reason: LatencyChangeReason::OversamplingSwitch,
        bypassed: false,
        dynamic_allowed: false,
    };
    assert!(matches!(
        tracker.submit_report(dynamic_try),
        Err(LatencySpecError::DynamicChangeForbidden { .. })
    ));

    let bypass_try = PluginLatencyReport {
        plugin_id: "fixed_fx".to_owned(),
        reported_samples: 64,
        lookahead_samples: 0,
        oversampling_factor: 1,
        sample_rate_hz: 48_000,
        sequence: 3,
        change_reason: LatencyChangeReason::BypassToggle,
        bypassed: true,
        dynamic_allowed: false,
    };
    let receipt = tracker.submit_report(bypass_try)?;
    assert_eq!(receipt.new_effective_samples, 0);
    Ok(())
}

#[test]
fn series_and_parallel_pdc_alignment() -> Result<(), LatencySpecError> {
    let graph = build_parallel_bus_graph()?;
    let mut latencies = BTreeMap::new();
    latencies.insert("eq_a".to_owned(), 100);
    latencies.insert("comp_a".to_owned(), 200);
    latencies.insert("eq_b".to_owned(), 40);
    latencies.insert("lim_master".to_owned(), 50);

    let plan = graph.recalculate_pdc(&latencies, true)?;
    let vocal = plan.node_reports.get("trk_vocal");
    let dry = plan.node_reports.get("trk_dry");
    let bus = plan.node_reports.get("bus_mix");
    let master = plan.node_reports.get("master");

    assert_eq!(vocal.map(|n| n.output_latency_samples), Some(300));
    assert_eq!(dry.map(|n| n.output_latency_samples), Some(40));
    assert_eq!(bus.map(|n| n.arrival_latency_samples), Some(300));
    assert_eq!(bus.map(|n| n.output_latency_samples), Some(350));
    assert_eq!(master.map(|n| n.output_latency_samples), Some(366));
    assert_eq!(plan.total_graph_latency_samples, 366);
    assert_eq!(plan.max_single_compensation_samples, 260);
    assert!(!plan.exceeds_live_budget);

    let delays = plan.edge_delay_map();
    assert_eq!(
        delays.get(&("trk_vocal".to_owned(), "bus_mix".to_owned(), false)),
        Some(&0)
    );
    assert_eq!(
        delays.get(&("trk_dry".to_owned(), "bus_mix".to_owned(), false)),
        Some(&260)
    );
    Ok(())
}

#[test]
fn graph_rejects_cycles_and_self_loops() -> Result<(), LatencySpecError> {
    let mut graph = PdcGraph::new(48_000)?;
    graph.add_node(PdcNode {
        id: "a".to_owned(),
        label: "节点甲".to_owned(),
        kind: RoutingNodeKind::SeriesChain,
        plugin_ids: Vec::new(),
        extra_fixed_samples: 0,
        bypassed: false,
    })?;
    graph.add_node(PdcNode {
        id: "b".to_owned(),
        label: "节点乙".to_owned(),
        kind: RoutingNodeKind::SidechainSend,
        plugin_ids: Vec::new(),
        extra_fixed_samples: 0,
        bypassed: false,
    })?;
    let self_err = graph.add_edge(PdcEdge {
        from: "a".to_owned(),
        to: "a".to_owned(),
        is_sidechain: false,
        enabled: true,
    });
    assert!(matches!(
        self_err,
        Err(LatencySpecError::SelfLoopForbidden { .. })
    ));

    graph.add_edge(PdcEdge {
        from: "a".to_owned(),
        to: "b".to_owned(),
        is_sidechain: false,
        enabled: true,
    })?;
    graph.add_edge(PdcEdge {
        from: "b".to_owned(),
        to: "a".to_owned(),
        is_sidechain: true,
        enabled: true,
    })?;
    let cycle_err = graph.recalculate_pdc(&BTreeMap::new(), false);
    assert!(matches!(
        cycle_err,
        Err(LatencySpecError::GraphCycleDetected)
    ));
    Ok(())
}

#[test]
fn anti_pop_transition_plans_match_jump_size() -> Result<(), LatencySpecError> {
    let policy = AntiPopPolicy::default();

    let stopped = plan_anti_pop_transition(
        "bus_a",
        0,
        512,
        48_000,
        TransportPlayState::Stopped,
        &policy,
    )?;
    assert_eq!(stopped.strategy, AntiPopStrategy::None);
    assert!(stopped.immediate);

    let small = plan_anti_pop_transition(
        "bus_a",
        10,
        42,
        48_000,
        TransportPlayState::Playing,
        &policy,
    )?;
    assert_eq!(small.strategy, AntiPopStrategy::CrossfadeEqualPower);
    assert!(small.requires_dual_tap);
    assert!(small.max_step_delta <= policy.max_allowed_gain_step_per_sample);

    let mid = plan_anti_pop_transition(
        "bus_a",
        0,
        512,
        48_000,
        TransportPlayState::Recording,
        &policy,
    )?;
    assert_eq!(mid.strategy, AntiPopStrategy::ZeroCrossAligned);
    assert!(mid.requires_dual_tap);

    let offline = plan_anti_pop_transition(
        "bus_a",
        0,
        512,
        48_000,
        TransportPlayState::OfflineBouncing,
        &policy,
    )?;
    assert_eq!(offline.strategy, AntiPopStrategy::CrossfadeEqualPower);

    let large = plan_anti_pop_transition(
        "bus_a",
        0,
        8192,
        48_000,
        TransportPlayState::Playing,
        &policy,
    )?;
    assert_eq!(large.strategy, AntiPopStrategy::SilentMuteRamp);
    assert!(!large.requires_dual_tap);
    assert_eq!(large.mute_hold_samples, policy.mute_hold_samples);
    Ok(())
}

#[test]
fn crossfade_eliminates_discontinuity_step() -> Result<(), LatencySpecError> {
    let old_block = vec![1.0_f32; 128];
    let new_block = vec![-1.0_f32; 128];
    let mut hard_switch = Vec::with_capacity(128);
    hard_switch.extend_from_slice(&old_block[..64]);
    hard_switch.extend_from_slice(&new_block[64..]);
    let hard_step = compute_max_sample_step(&hard_switch);

    let mut smooth_out = vec![0.0_f32; 128];
    apply_anti_pop_crossfade(
        &old_block,
        &new_block,
        AntiPopStrategy::CrossfadeEqualPower,
        0,
        128,
        &mut smooth_out,
    )?;
    let smooth_step = compute_max_sample_step(&smooth_out);

    assert!(hard_step > 1.9);
    assert!(smooth_step < 0.05);

    let (old_g, new_g) = evaluate_crossfade_gains(AntiPopStrategy::CrossfadeEqualPower, 0.5)?;
    let power = old_g * old_g + new_g * new_g;
    assert!((power - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn coordinator_atomic_update_and_rollback() -> Result<(), LatencySpecError> {
    let graph = build_parallel_bus_graph()?;
    let mut coord = LatencyReportCoordinator::new(graph, AntiPopPolicy::default())?;
    assert_eq!(coord.active_plan().total_graph_latency_samples, 16);

    let batch1 = coord.apply_latency_report(
        sample_report("comp_a", 512, 1, false),
        TransportPlayState::Playing,
    )?;
    assert_eq!(batch1.previous_total_latency_samples, 16);
    assert_eq!(batch1.new_plan.total_graph_latency_samples, 528);
    assert_eq!(batch1.total_delta_samples, 512);
    assert!(batch1.requires_audio_thread_swap);
    assert_eq!(batch1.transitions.len(), 1);
    assert_eq!(batch1.transitions[0].new_delay_samples, 512);

    let bad = sample_report("comp_a", 2048, 1, false);
    assert!(matches!(
        coord.apply_latency_report(bad, TransportPlayState::Playing),
        Err(LatencySpecError::StaleReportSequence { .. })
    ));
    assert_eq!(coord.active_plan().total_graph_latency_samples, 528);
    assert_eq!(coord.tracker().history().len(), 1);
    Ok(())
}

#[test]
fn error_messages_are_pure_simplified_chinese_without_ascii_words() {
    let errors = vec![
        LatencySpecError::EmptyIdentifier,
        LatencySpecError::GraphCycleDetected,
        LatencySpecError::ArithmeticOverflow,
        LatencySpecError::InvalidAntiPopPolicy,
        LatencySpecError::InvalidCrossfadeProgress,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }
}
