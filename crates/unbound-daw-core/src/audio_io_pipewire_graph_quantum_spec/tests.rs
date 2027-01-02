use super::*;

fn sample_node(
    node_id: &str,
    role: NodeRole,
    min_quantum: u32,
    max_quantum: u32,
    preferred_quantum: u32,
    priority: u32,
) -> NodeQuantumRequest {
    NodeQuantumRequest {
        node_id: node_id.to_string(),
        role,
        min_quantum,
        max_quantum,
        preferred_quantum,
        preferred_rate_hz: 48_000,
        latency_budget_ms: None,
        force_policy: ForceClockPolicy::FollowGraph,
        force_clock_source_id: None,
        locked: false,
        priority,
    }
}

#[test]
fn quantum_bounds_validation_and_clamp() {
    let bounds = QuantumBounds::new(64, 1_024, 256, true);
    assert!(bounds.is_ok());
    let bounds = match bounds {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(bounds.contains(128));
    assert!(!bounds.contains(100));
    assert!(!bounds.contains(32));
    assert_eq!(bounds.clamp(16), 64);
    assert_eq!(bounds.clamp(200), 256);
    assert_eq!(bounds.clamp(4_096), 1_024);
}

#[test]
fn quantum_bounds_rejects_invalid_and_non_power_of_two() {
    assert!(matches!(
        QuantumBounds::new(512, 128, 256, true),
        Err(QuantumSpecError::InvalidQuantumBounds { .. })
    ));
    assert!(matches!(
        QuantumBounds::new(64, 512, 128, true).and_then(|b| b.period_ms(48_000, 100)),
        Err(QuantumSpecError::InvalidQuantumValue { quantum: 100 })
    ));
    assert!(matches!(
        QuantumBounds::new(64, 300, 128, true),
        Err(QuantumSpecError::NonPowerOfTwoQuantum { quantum: 300 })
    ));
}

#[test]
fn quantum_bounds_intersection() {
    let a = QuantumBounds::new(32, 1_024, 256, true).ok();
    let b = QuantumBounds::new(128, 512, 128, true).ok();
    assert!(a.is_some() && b.is_some());
    if let (Some(left), Some(right)) = (&a, &b) {
        let inter = left.intersect(right);
        assert_eq!(
            inter,
            Some(QuantumBounds {
                min_quantum: 128,
                max_quantum: 512,
                default_quantum: 256,
                require_power_of_two: true,
            })
        );
    }
    let c = QuantumBounds::new(1_024, 2_048, 1_024, true).ok();
    if let (Some(right), Some(far)) = (&b, &c) {
        assert_eq!(right.intersect(far), None);
    }
}

#[test]
fn graph_negotiates_minimum_quantum_driver() {
    let source = ClockSourceSpec::default_hardware("alsa_card_0");
    assert!(source.is_ok());
    let Ok(source) = source else { return };
    let graph = PipeWireQuantumGraphSpec::new(source, 32, 2_048, true);
    assert!(graph.is_ok());
    let Ok(mut graph) = graph else { return };

    let add_daw = graph.add_node(sample_node(
        "unbound_daw",
        NodeRole::DawEngine,
        64,
        1_024,
        128,
        80,
    ));
    let add_browser = graph.add_node(sample_node(
        "media_player",
        NodeRole::PlaybackClient,
        256,
        2_048,
        1_024,
        20,
    ));
    assert!(add_daw.is_ok() && add_browser.is_ok());

    let plan = graph.negotiate();
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.quantum, 128);
    assert_eq!(plan.sample_rate_hz, 48_000);
    assert_eq!(plan.winning_node_id.as_deref(), Some("unbound_daw"));
    assert_eq!(plan.reason, NegotiationReason::GraphMinimumDriver);
    assert_eq!(plan.node_clamped_flags.get("unbound_daw"), Some(&false));
    assert_eq!(plan.node_clamped_flags.get("media_player"), Some(&true));
    assert_eq!(
        plan.metadata_properties
            .get("clock.quantum")
            .map(String::as_str),
        Some("128")
    );
}

#[test]
fn graph_global_force_policy_overrides_nodes() {
    let Ok(source) = ClockSourceSpec::default_hardware("alsa_card_0") else {
        return;
    };
    let Ok(mut graph) = PipeWireQuantumGraphSpec::new(source, 32, 2_048, true) else {
        return;
    };
    assert!(
        graph
            .add_node(sample_node("daw", NodeRole::DawEngine, 64, 1_024, 256, 50))
            .is_ok()
    );
    assert!(
        graph
            .set_global_force_policy(ForceClockPolicy::ForceRateAndQuantum {
                rate_hz: 96_000,
                quantum: 64,
            })
            .is_ok()
    );
    let Ok(plan) = graph.negotiate() else { return };
    assert_eq!(plan.sample_rate_hz, 96_000);
    assert_eq!(plan.quantum, 64);
    assert_eq!(plan.reason, NegotiationReason::ForcedClockOverride);
    assert_eq!(
        plan.metadata_properties
            .get("clock.force-rate")
            .map(String::as_str),
        Some("96000")
    );
    assert_eq!(
        plan.metadata_properties
            .get("clock.force-quantum")
            .map(String::as_str),
        Some("64")
    );
}

#[test]
fn graph_forced_clock_source_and_conflict_detection() {
    let Ok(hw) = ClockSourceSpec::default_hardware("hw_main") else {
        return;
    };
    let forced = ClockSourceSpec {
        id: "ptp_sync".to_string(),
        kind: ClockSourceKind::ForcedNode,
        priority: 200,
        default_rate_hz: 96_000,
        allowed_rates_hz: standard_allowed_rates_hz(),
        bounds: QuantumBounds {
            min_quantum: 64,
            max_quantum: 512,
            default_quantum: 128,
            require_power_of_two: true,
        },
        supports_dynamic_switch: false,
    };
    let Ok(mut graph) = PipeWireQuantumGraphSpec::new(hw, 32, 2_048, true) else {
        return;
    };
    assert!(graph.register_source(forced).is_ok());

    let mut node_a = sample_node("sync_a", NodeRole::Driver, 64, 512, 128, 90);
    node_a.force_clock_source_id = Some("ptp_sync".to_string());
    assert!(graph.add_node(node_a).is_ok());

    let Ok(plan) = graph.negotiate() else { return };
    assert_eq!(plan.clock_source_id, "ptp_sync");
    assert_eq!(plan.clock_source_kind, ClockSourceKind::ForcedNode);
    assert!(matches!(
        graph.plan_dynamic_switch(256, Some(96_000)),
        Err(QuantumSpecError::DynamicSwitchUnsupported { .. })
    ));

    let mut node_b = sample_node("sync_b", NodeRole::Driver, 64, 512, 128, 90);
    node_b.force_clock_source_id = Some("hw_main".to_string());
    assert!(graph.add_node(node_b).is_ok());
    assert!(matches!(
        graph.negotiate(),
        Err(QuantumSpecError::ForcedPolicyConflict { .. })
    ));
}

#[test]
fn graph_locked_node_and_latency_budget_enforcement() {
    let Ok(source) = ClockSourceSpec::default_hardware("alsa_card_0") else {
        return;
    };
    let Ok(mut graph) = PipeWireQuantumGraphSpec::new(source, 32, 2_048, true) else {
        return;
    };
    let mut locked_node = sample_node("live_synth", NodeRole::CaptureClient, 32, 512, 64, 100);
    locked_node.locked = true;
    locked_node.latency_budget_ms = Some(2.0);
    assert!(graph.add_node(locked_node).is_ok());

    let other = sample_node("mix_bus", NodeRole::DawEngine, 64, 1_024, 512, 40);
    assert!(graph.add_node(other).is_ok());

    let Ok(plan) = graph.negotiate() else { return };
    assert_eq!(plan.quantum, 64);
    assert_eq!(plan.reason, NegotiationReason::LockedNodeRequest);
    assert!(plan.period_ms < 2.0);

    let mut strict_node = sample_node(
        "strict_monitor",
        NodeRole::MonitorClient,
        64,
        1_024,
        512,
        120,
    );
    strict_node.locked = true;
    strict_node.latency_budget_ms = Some(1.0);
    assert!(graph.add_node(strict_node).is_ok());
    assert!(matches!(
        graph.negotiate(),
        Err(QuantumSpecError::LatencyBudgetExceeded { .. })
    ));
}

#[test]
fn graph_dynamic_switch_and_error_messages_are_chinese() {
    let Ok(source) = ClockSourceSpec::default_hardware("alsa_card_0") else {
        return;
    };
    let Ok(mut graph) = PipeWireQuantumGraphSpec::new(source, 32, 2_048, true) else {
        return;
    };
    assert!(matches!(
        graph.negotiate(),
        Err(QuantumSpecError::GraphEmpty)
    ));
    assert!(
        graph
            .add_node(sample_node("daw", NodeRole::DawEngine, 64, 1_024, 256, 50))
            .is_ok()
    );
    let Ok(switched) = graph.plan_dynamic_switch(512, Some(44_100)) else {
        return;
    };
    assert_eq!(switched.quantum, 512);
    assert_eq!(switched.sample_rate_hz, 44_100);
    let err = QuantumSpecError::GraphEmpty.to_string();
    assert!(err.contains("音频图"));
}
