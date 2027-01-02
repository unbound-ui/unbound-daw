use super::{
    HotSwitchDecision, HotSwitchPolicy, NodeLatencySpec, PipeWireNodeConfig,
    PipeWireQuantumCoordinator, QuantumAlignmentMode, QuantumBounds, QuantumConstraintSource,
    SpecError, align_power_of_two, build_property_updates, compute_latency_micros,
    is_power_of_two_quantum, negotiate_quantum,
};

fn base_node(node_id: &str) -> PipeWireNodeConfig {
    PipeWireNodeConfig {
        node_id: node_id.to_owned(),
        sample_rate_hz: 48_000,
        node_latency: None,
        force_quantum: None,
        min_quantum: 32,
        max_quantum: 2048,
        alignment: QuantumAlignmentMode::NearestPow2,
        hot_switch_policy: HotSwitchPolicy::CrossfadeDrain,
    }
}

#[test]
fn parse_and_rescale_node_latency() -> Result<(), SpecError> {
    let latency = NodeLatencySpec::parse(" 128 / 48000 ")?;
    assert_eq!(latency.numerator, 128);
    assert_eq!(latency.denominator, 48_000);
    assert_eq!(latency.format_prop(), "128/48000");
    assert_eq!(latency.rescaled_quantum(96_000)?, 256);
    assert_eq!(latency.rescaled_quantum(48_000)?, 128);
    let us = latency.latency_micros()?;
    assert!((us - 2666.666_666_666_666_5).abs() < 0.001);
    Ok(())
}

#[test]
fn invalid_node_latency_formats_are_rejected() {
    for raw in [
        "",
        "128",
        "0/48000",
        "128/0",
        "128/48000/2",
        "abc/48000",
        "128/100",
    ] {
        let err = NodeLatencySpec::parse(raw);
        assert!(matches!(
            err,
            Err(SpecError::InvalidNodeLatencyFormat { .. })
        ));
    }
}

#[test]
fn quantum_bounds_validation_and_intersection() -> Result<(), SpecError> {
    assert!(is_power_of_two_quantum(16));
    assert!(is_power_of_two_quantum(4096));
    assert!(!is_power_of_two_quantum(12));
    assert!(!is_power_of_two_quantum(100));

    let a = QuantumBounds::new(32, 1024)?;
    let b = QuantumBounds::new(64, 512)?;
    let inter = a.intersect(b)?;
    assert_eq!(inter.min_quantum, 64);
    assert_eq!(inter.max_quantum, 512);
    assert!(inter.contains(128));
    assert!(!inter.contains(32));
    assert_eq!(inter.clamp(2048), 512);

    let disjoint_a = QuantumBounds::new(32, 64)?;
    let disjoint_b = QuantumBounds::new(128, 256)?;
    assert!(matches!(
        disjoint_a.intersect(disjoint_b),
        Err(SpecError::InvalidQuantumBounds { .. })
    ));
    Ok(())
}

#[test]
fn power_of_two_alignment_modes() -> Result<(), SpecError> {
    let bounds = QuantumBounds::new(32, 1024)?;
    assert_eq!(
        align_power_of_two(100, QuantumAlignmentMode::FloorPow2, bounds)?,
        64
    );
    assert_eq!(
        align_power_of_two(100, QuantumAlignmentMode::CeilPow2, bounds)?,
        128
    );
    assert_eq!(
        align_power_of_two(96, QuantumAlignmentMode::NearestPow2, bounds)?,
        64
    );
    assert_eq!(
        align_power_of_two(110, QuantumAlignmentMode::NearestPow2, bounds)?,
        128
    );
    assert_eq!(
        align_power_of_two(8, QuantumAlignmentMode::FloorPow2, bounds)?,
        32
    );
    assert_eq!(
        align_power_of_two(4096, QuantumAlignmentMode::CeilPow2, bounds)?,
        1024
    );
    assert!(matches!(
        align_power_of_two(0, QuantumAlignmentMode::NearestPow2, bounds),
        Err(SpecError::QuantumOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn negotiate_prefers_force_quantum_then_latency_then_default() -> Result<(), SpecError> {
    let global = QuantumBounds::new(32, 4096)?;

    let mut cfg = base_node("daw-main");
    let def = negotiate_quantum(&cfg, 48_000, global)?;
    assert_eq!(def.effective_quantum, 32);
    assert_eq!(def.source, QuantumConstraintSource::GlobalDefault);
    assert!(!def.was_clamped);

    cfg.node_latency = Some(NodeLatencySpec::parse("250/48000")?);
    let from_lat = negotiate_quantum(&cfg, 48_000, global)?;
    assert_eq!(from_lat.effective_quantum, 256);
    assert_eq!(from_lat.aligned_from, 250);
    assert_eq!(from_lat.source, QuantumConstraintSource::NodeLatency);

    cfg.force_quantum = Some(90);
    let from_force = negotiate_quantum(&cfg, 48_000, global)?;
    assert_eq!(from_force.effective_quantum, 64);
    assert_eq!(from_force.source, QuantumConstraintSource::ForceQuantum);

    cfg.force_quantum = Some(4096);
    let clamped = negotiate_quantum(&cfg, 48_000, global)?;
    assert_eq!(clamped.effective_quantum, 2048);
    assert_eq!(clamped.source, QuantumConstraintSource::NodeRangeClamp);
    assert!(clamped.was_clamped);
    Ok(())
}

#[test]
fn negotiate_rejects_invalid_inputs_with_chinese_errors() {
    let global = QuantumBounds::default();

    let mut cfg = base_node("   ");
    let err = negotiate_quantum(&cfg, 48_000, global);
    assert!(matches!(err, Err(SpecError::EmptyNodeId)));
    if let Err(e) = err {
        assert!(e.to_string().contains("节点标识"));
    }

    cfg.node_id = "daw-a".to_owned();
    cfg.sample_rate_hz = 44_100;
    let mismatch = negotiate_quantum(&cfg, 48_000, global);
    assert!(matches!(mismatch, Err(SpecError::RateMismatch { .. })));
    if let Err(e) = mismatch {
        assert!(e.to_string().contains("采样率"));
    }

    cfg.sample_rate_hz = 48_000;
    cfg.force_quantum = Some(0);
    let bad_force = negotiate_quantum(&cfg, 48_000, global);
    assert!(matches!(
        bad_force,
        Err(SpecError::InvalidForceQuantum { value: 0 })
    ));
    if let Err(e) = bad_force {
        assert!(e.to_string().contains("clock.force-quantum"));
    }
}

#[test]
fn graph_negotiation_picks_minimum_quantum_and_limiting_nodes() -> Result<(), SpecError> {
    let mut coord = PipeWireQuantumCoordinator::new(48_000, QuantumBounds::new(32, 4096)?)?;
    assert_eq!(coord.graph_rate_hz(), 48_000);
    assert_eq!(coord.global_bounds(), QuantumBounds::new(32, 4096)?);

    let mut n1 = base_node("monitor");
    n1.node_latency = Some(NodeLatencySpec::parse("128/48000")?);
    let mut n2 = base_node("playback");
    n2.node_latency = Some(NodeLatencySpec::parse("512/48000")?);
    let mut n3 = base_node("record");
    n3.force_quantum = Some(128);

    coord.register_node(n1)?;
    coord.register_node(n2)?;
    coord.register_node(n3)?;

    let summary = coord.negotiate_graph()?;
    assert_eq!(summary.effective_graph_quantum, 128);
    assert!(summary.limiting_nodes.contains("monitor"));
    assert!(summary.limiting_nodes.contains("record"));
    assert!(!summary.limiting_nodes.contains("playback"));
    assert_eq!(summary.node_results.len(), 3);
    Ok(())
}

#[test]
fn hot_switch_crossfade_drain_cooldown_and_require_idle() -> Result<(), SpecError> {
    let mut coord = PipeWireQuantumCoordinator::new(48_000, QuantumBounds::new(32, 2048)?)?;
    let mut drain_node = base_node("mix-bus");
    drain_node.force_quantum = Some(256);
    drain_node.hot_switch_policy = HotSwitchPolicy::CrossfadeDrain;
    coord.register_node(drain_node)?;

    let same = coord.plan_hot_switch("mix-bus", Some(256), None, true, 10)?;
    assert_eq!(same.decision, HotSwitchDecision::NoChange);
    assert_eq!(same.transition_cycles, 0);

    let plan = coord.commit_hot_switch("mix-bus", Some(128), None, true, 10)?;
    assert_eq!(plan.decision, HotSwitchDecision::DrainAndSwitch);
    assert_eq!(plan.transition_cycles, 2);
    assert_eq!(coord.active_quantum("mix-bus"), Some(128));
    assert_eq!(
        plan.property_updates
            .get("clock.force-quantum")
            .map(String::as_str),
        Some("128")
    );

    let cooldown_err = coord.plan_hot_switch("mix-bus", Some(64), None, true, 11);
    assert!(matches!(
        cooldown_err,
        Err(SpecError::HotSwitchCooldownActive {
            remaining_cycles: 1
        })
    ));

    let after_cooldown = coord.commit_hot_switch("mix-bus", Some(64), None, false, 12)?;
    assert_eq!(
        after_cooldown.decision,
        HotSwitchDecision::ScheduledNextCycle
    );
    assert_eq!(coord.history().len(), 2);

    let mut idle_node = base_node("master-out");
    idle_node.force_quantum = Some(512);
    idle_node.hot_switch_policy = HotSwitchPolicy::RequireIdle;
    coord.register_node(idle_node)?;

    let deferred = coord.plan_hot_switch("master-out", Some(256), None, true, 20)?;
    assert_eq!(deferred.decision, HotSwitchDecision::DeferredUntilIdle);
    assert!(matches!(
        coord.commit_hot_switch("master-out", Some(256), None, true, 20),
        Err(SpecError::HotSwitchBlockedBusy { .. })
    ));

    let ok_idle = coord.commit_hot_switch("master-out", Some(256), None, false, 20)?;
    assert_eq!(ok_idle.decision, HotSwitchDecision::ScheduledNextCycle);
    assert_eq!(coord.active_quantum("master-out"), Some(256));
    Ok(())
}

#[test]
fn property_updates_and_latency_micros_helpers() -> Result<(), SpecError> {
    let bounds = QuantumBounds::new(32, 1024)?;
    let lat = NodeLatencySpec::parse("128/48000")?;
    let props = build_property_updates(Some(lat), None, bounds);
    assert_eq!(
        props.get("clock.min-quantum").map(String::as_str),
        Some("32")
    );
    assert_eq!(
        props.get("clock.max-quantum").map(String::as_str),
        Some("1024")
    );
    assert_eq!(
        props.get("node.latency").map(String::as_str),
        Some("128/48000")
    );
    assert_eq!(
        props.get("clock.force-quantum").map(String::as_str),
        Some("0")
    );

    let us = compute_latency_micros(64, 48_000)?;
    assert!((us - 1333.333_333_333_333_3).abs() < 0.001);
    assert!(matches!(
        compute_latency_micros(0, 48_000),
        Err(SpecError::QuantumOutOfRange { .. })
    ));
    Ok(())
}
