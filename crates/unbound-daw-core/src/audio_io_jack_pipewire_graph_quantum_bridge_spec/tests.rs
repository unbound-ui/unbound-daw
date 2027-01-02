use super::{
    BridgeAuditSeverity, BridgeError, BridgeSessionPhase, ClockDomainKind, GraphBackendKind,
    GraphLinkSpec, GraphNodeSpec, GraphPortSpec, LinkBridgeMode, PortDirection, PortMediaKind,
    QuantumBridgeSession, RoutingGraph, audit_bridge_plan, build_bridge_plan,
    default_jack_bridge_policy, default_pipewire_bridge_policy, frames_to_micros,
    negotiate_graph_quantum, propagate_port_latencies, safe_compatibility_bridge_policy,
    ultra_low_latency_bridge_policy, verify_bridge_plan_fingerprint,
};

fn make_node(
    node_id: u64,
    name: &str,
    backend: GraphBackendKind,
    clock_domain: ClockDomainKind,
    requested: u32,
    min_q: u32,
    max_q: u32,
    is_driver: bool,
    supports_dynamic: bool,
) -> GraphNodeSpec {
    GraphNodeSpec {
        node_id,
        name: name.to_string(),
        backend,
        clock_domain,
        requested_quantum_frames: requested,
        min_quantum_frames: min_q,
        max_quantum_frames: max_q,
        latency_offset_frames: 0,
        priority_class: 10,
        is_driver,
        is_freewheel_compatible: true,
        supports_dynamic_quantum: supports_dynamic,
    }
}

fn make_port(
    port_id: u64,
    node_id: u64,
    name: &str,
    direction: PortDirection,
    media_kind: PortMediaKind,
) -> GraphPortSpec {
    GraphPortSpec {
        port_id,
        node_id,
        name: name.to_string(),
        direction,
        media_kind,
        channel_index: 0,
        is_physical: false,
        is_terminal: false,
        latency_range_min_frames: 0,
        latency_range_max_frames: 0,
    }
}

fn build_sample_hybrid_graph() -> Result<RoutingGraph, BridgeError> {
    let mut g = RoutingGraph::new();
    g.add_node(make_node(
        1,
        "daw-engine-jack",
        GraphBackendKind::Jack,
        ClockDomainKind::HardwareAlsa,
        256,
        64,
        1_024,
        true,
        true,
    ))?;
    g.add_node(make_node(
        2,
        "pw-mix-bridge",
        GraphBackendKind::PipeWire,
        ClockDomainKind::PipeWireSystem,
        512,
        128,
        2_048,
        false,
        true,
    ))?;
    g.add_node(make_node(
        3,
        "monitor-sink-pw",
        GraphBackendKind::PipeWire,
        ClockDomainKind::PipeWireSystem,
        256,
        64,
        2_048,
        false,
        true,
    ))?;
    g.add_port(make_port(
        10,
        1,
        "out_l",
        PortDirection::Output,
        PortMediaKind::AudioFloat32,
    ))?;
    g.add_port(make_port(
        20,
        2,
        "in_l",
        PortDirection::Input,
        PortMediaKind::AudioFloat32,
    ))?;
    g.add_port(make_port(
        21,
        2,
        "out_l",
        PortDirection::Output,
        PortMediaKind::AudioFloat64,
    ))?;
    g.add_port(make_port(
        30,
        3,
        "in_l",
        PortDirection::Input,
        PortMediaKind::AudioFloat32,
    ))?;
    g.add_link(GraphLinkSpec {
        link_id: 100,
        source_port_id: 10,
        dest_port_id: 20,
        is_active: true,
        is_passive: false,
        bridge_mode: LinkBridgeMode::QuantumBufferAdapter,
        latency_penalty_frames: 16,
    })?;
    g.add_link(GraphLinkSpec {
        link_id: 101,
        source_port_id: 21,
        dest_port_id: 30,
        is_active: true,
        is_passive: false,
        bridge_mode: LinkBridgeMode::DirectZeroCopy,
        latency_penalty_frames: 8,
    })?;
    Ok(g)
}

#[test]
fn presets_validate_cleanly() {
    assert!(default_jack_bridge_policy().validate().is_ok());
    assert!(default_pipewire_bridge_policy().validate().is_ok());
    assert!(ultra_low_latency_bridge_policy().validate().is_ok());
    assert!(safe_compatibility_bridge_policy().validate().is_ok());
    assert_eq!(frames_to_micros(256, 48_000), 5_333);
}

#[test]
fn hybrid_graph_builds_bridge_plan_and_audits() -> Result<(), BridgeError> {
    let g = build_sample_hybrid_graph()?;
    let policy = default_pipewire_bridge_policy();
    let plan = build_bridge_plan(&g, &policy)?;
    assert_eq!(plan.negotiation.effective_quantum_frames, 256);
    assert_eq!(plan.topological_nodes, vec![1, 2, 3]);
    assert_eq!(plan.jack_to_pipewire_links, 1);
    assert_eq!(plan.pipewire_to_jack_links, 0);
    assert_eq!(plan.clock_domains_present.len(), 2);
    assert_eq!(plan.bridge_hops.len(), 2);
    assert_eq!(
        plan.bridge_hops[0].resolved_mode,
        LinkBridgeMode::ClockResampleAdapter
    );
    assert!(plan.bridge_hops[0].needs_fifo);
    assert!(plan.bridge_hops[0].needs_resampler);
    assert_eq!(
        plan.bridge_hops[1].resolved_mode,
        LinkBridgeMode::QuantumBufferAdapter
    );
    verify_bridge_plan_fingerprint(&plan, plan.fingerprint)?;
    let report = audit_bridge_plan(&g, &policy, &plan);
    assert!(report.is_compliant);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == BridgeAuditSeverity::Warning)
    );
    let port_latencies = propagate_port_latencies(&g, &plan)?;
    assert_eq!(port_latencies.len(), 4);
    if let Some(sink_lat) = port_latencies.get(&30) {
        assert_eq!(sink_lat.max_frames, plan.total_critical_path_frames);
    } else {
        return Err(BridgeError::MissingPort { port_id: 30 });
    }
    Ok(())
}

#[test]
fn detects_cycle_and_rejects_bad_links() -> Result<(), BridgeError> {
    let mut g = build_sample_hybrid_graph()?;
    g.add_port(make_port(
        31,
        3,
        "fb_out",
        PortDirection::Output,
        PortMediaKind::AudioFloat32,
    ))?;
    g.add_port(make_port(
        11,
        1,
        "fb_in",
        PortDirection::Input,
        PortMediaKind::AudioFloat32,
    ))?;
    g.add_link(GraphLinkSpec {
        link_id: 102,
        source_port_id: 31,
        dest_port_id: 11,
        is_active: true,
        is_passive: false,
        bridge_mode: LinkBridgeMode::DirectZeroCopy,
        latency_penalty_frames: 0,
    })?;
    let err = match g.validate() {
        Ok(()) => {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "预期检测到环路",
            });
        }
        Err(e) => e,
    };
    assert!(matches!(err, BridgeError::GraphCycleDetected { .. }));
    assert!(err.message_zh().contains("循环依赖"));
    g.remove_link(102)?;
    assert!(g.validate().is_ok());

    let self_err = g.add_link(GraphLinkSpec {
        link_id: 103,
        source_port_id: 10,
        dest_port_id: 11,
        is_active: true,
        is_passive: false,
        bridge_mode: LinkBridgeMode::DirectZeroCopy,
        latency_penalty_frames: 0,
    });
    assert!(matches!(
        self_err,
        Err(BridgeError::SelfLoopForbidden { .. })
    ));

    g.add_port(make_port(
        12,
        1,
        "midi_out",
        PortDirection::Output,
        PortMediaKind::MidiRaw,
    ))?;
    let media_err = g.add_link(GraphLinkSpec {
        link_id: 104,
        source_port_id: 12,
        dest_port_id: 20,
        is_active: true,
        is_passive: false,
        bridge_mode: LinkBridgeMode::DirectZeroCopy,
        latency_penalty_frames: 0,
    });
    assert!(matches!(
        media_err,
        Err(BridgeError::IncompatibleMediaKind { .. })
    ));
    Ok(())
}

#[test]
fn quantum_negotiation_handles_empty_intersection() -> Result<(), BridgeError> {
    let mut g = RoutingGraph::new();
    g.add_node(make_node(
        1,
        "strict-jack",
        GraphBackendKind::Jack,
        ClockDomainKind::HardwareAlsa,
        64,
        64,
        128,
        true,
        false,
    ))?;
    g.add_node(make_node(
        2,
        "large-pw",
        GraphBackendKind::PipeWire,
        ClockDomainKind::PipeWireSystem,
        512,
        512,
        1_024,
        false,
        true,
    ))?;
    let err = negotiate_graph_quantum(&g, &default_pipewire_bridge_policy());
    assert!(matches!(
        err,
        Err(BridgeError::QuantumIntersectionEmpty { .. })
    ));
    Ok(())
}

#[test]
fn session_state_machine_switches_freewheel_and_recovers() -> Result<(), BridgeError> {
    let g = build_sample_hybrid_graph()?;
    let policy = default_pipewire_bridge_policy();
    let mut session = QuantumBridgeSession::new(&policy)?;
    assert_eq!(session.phase(), BridgeSessionPhase::Idle);
    session.begin_negotiation()?;
    session.activate(256)?;
    assert_eq!(session.phase(), BridgeSessionPhase::Active);
    assert_eq!(session.active_quantum_frames(), 256);

    session.request_quantum_switch(&g, &policy, 512)?;
    assert_eq!(session.phase(), BridgeSessionPhase::SwitchingQuantum);
    let committed = session.commit_quantum_switch()?;
    assert_eq!(committed, 512);
    assert_eq!(session.switch_count(), 1);

    session.enter_freewheel(2_048)?;
    assert_eq!(session.phase(), BridgeSessionPhase::Freewheel);
    let restored = session.exit_freewheel()?;
    assert_eq!(restored, 512);

    let drift_err = session.record_clock_drift(500);
    assert!(matches!(
        drift_err,
        Err(BridgeError::ClockDriftExceeded { .. })
    ));
    assert_eq!(session.phase(), BridgeSessionPhase::Degraded);
    session.resume_from_degraded()?;
    assert_eq!(session.phase(), BridgeSessionPhase::Active);

    session.record_xrun();
    session.record_xrun();
    session.record_xrun();
    assert_eq!(session.phase(), BridgeSessionPhase::Degraded);
    session.suspend();
    assert_eq!(session.phase(), BridgeSessionPhase::Suspended);
    Ok(())
}
