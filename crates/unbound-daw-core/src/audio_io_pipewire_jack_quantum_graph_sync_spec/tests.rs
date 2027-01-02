use super::{
    AudioGraphBackend, AudioGraphTopology, ClockSyncMode, DegradationStage, GraphLink, GraphNode,
    GraphNodeRole, GraphPort, GraphSyncError, GraphSyncStateMachine, LinkDirection, PortFormat,
    QuantumPolicy, RecoveryAction, RecoveryPolicy, XRunCause, XRunEvent, audit_graph_sync,
};

fn build_nominal_topology() -> AudioGraphTopology {
    let mut graph = AudioGraphTopology::new(
        AudioGraphBackend::PipeWireJackBridge,
        ClockSyncMode::PipeWireGraphFollower,
        48_000,
        128,
    );

    let hw_in = GraphNode::new("hw_in", "物理输入", GraphNodeRole::HardwareInput)
        .with_internal_latency(32)
        .with_port(
            GraphPort::new("cap_l", "输入左声道", PortFormat::F32Planar, 0)
                .with_physical(true)
                .with_latency_range(16, 24),
        );
    let daw = GraphNode::new("daw", "DAW 核心引擎", GraphNodeRole::DawEngine)
        .with_quantum_hint(128)
        .with_internal_latency(64)
        .with_port(GraphPort::new(
            "in_l",
            "引擎输入左",
            PortFormat::F32Planar,
            0,
        ))
        .with_port(GraphPort::new(
            "out_l",
            "引擎输出左",
            PortFormat::F32Planar,
            0,
        ));
    let hw_out = GraphNode::new("hw_out", "物理输出", GraphNodeRole::HardwareOutput)
        .with_internal_latency(32)
        .with_port(
            GraphPort::new("play_l", "输出左声道", PortFormat::F32Planar, 0)
                .with_physical(true)
                .with_latency_range(16, 24),
        );

    let _ = graph.add_node(hw_in);
    let _ = graph.add_node(daw);
    let _ = graph.add_node(hw_out);
    let _ = graph.add_link(GraphLink {
        link_id: "lnk_in".to_string(),
        source_node_id: "hw_in".to_string(),
        source_port_id: "cap_l".to_string(),
        dest_node_id: "daw".to_string(),
        dest_port_id: "in_l".to_string(),
        direction: LinkDirection::InputToDaw,
        extra_latency_frames: 8,
    });
    let _ = graph.add_link(GraphLink {
        link_id: "lnk_out".to_string(),
        source_node_id: "daw".to_string(),
        source_port_id: "out_l".to_string(),
        dest_node_id: "hw_out".to_string(),
        dest_port_id: "play_l".to_string(),
        direction: LinkDirection::DawToOutput,
        extra_latency_frames: 8,
    });
    graph
}

#[test]
fn quantum_policy_validation_and_budget_math() {
    let policy = QuantumPolicy::default_pipewire();
    assert!(policy.validate().is_ok());
    assert_eq!(policy.nominal_period_us(128), Ok(2666));
    assert_eq!(policy.deadline_us(128), Ok(2266));
    assert_eq!(policy.step_up_quantum(128), Some(256));
    assert_eq!(policy.step_down_quantum(128), Some(64));
    assert_eq!(policy.nearest_allowed_quantum(192), Ok(256));

    let mut invalid = policy.clone();
    invalid.sample_rate_hz = 44_000;
    let err = invalid.validate().err();
    assert!(matches!(
        err,
        Some(GraphSyncError::InvalidSampleRate(44_000))
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut bad_q = policy;
    bad_q.preferred_quantum_frames = 100;
    assert!(matches!(
        bad_q.validate(),
        Err(GraphSyncError::InvalidQuantumFrames(100))
    ));
}

#[test]
fn topology_validation_and_latency_computation() {
    let graph = build_nominal_topology();
    assert!(graph.validate().is_ok());
    assert!(graph.has_physical_io_pair());
    assert_eq!(graph.active_node_count(), 3);
    assert_eq!(
        graph.topological_order(),
        Ok(vec![
            "hw_in".to_string(),
            "daw".to_string(),
            "hw_out".to_string()
        ])
    );
    assert_eq!(graph.total_critical_path_latency_frames(), Ok(192));
    assert_eq!(graph.total_critical_path_latency_us(), Ok(4000));
    let digest_a = graph.digest_fnv1a64();
    let digest_b = build_nominal_topology().digest_fnv1a64();
    assert_eq!(digest_a, digest_b);
}

#[test]
fn topology_cycle_detection_returns_chinese_error() {
    let mut graph = build_nominal_topology();
    let feedback = graph.add_link(GraphLink {
        link_id: "lnk_cycle".to_string(),
        source_node_id: "hw_out".to_string(),
        source_port_id: "play_l".to_string(),
        dest_node_id: "hw_in".to_string(),
        dest_port_id: "cap_l".to_string(),
        direction: LinkDirection::InternalLoopback,
        extra_latency_frames: 0,
    });
    assert!(feedback.is_ok());
    let err = graph.validate().err();
    assert!(matches!(err, Some(GraphSyncError::GraphCycleDetected(_))));
    if let Some(e) = err {
        assert!(e.message_zh().contains("环路"));
    }
}

#[test]
fn xrun_escalation_and_progressive_recovery() {
    let policy = QuantumPolicy::default_pipewire();
    let recovery = RecoveryPolicy {
        escalate_xrun_threshold: 2,
        escalate_window_ms: 5_000,
        severe_overrun_ratio_permille: 1300,
        clean_callbacks_to_recover: 3,
        cooldown_ms: 500,
        max_auto_step_ups: 3,
        fade_out_frames: 128,
        fade_in_frames: 128,
        allow_auto_recovery: true,
        preserve_driver_clock: true,
    };
    let mut sm = match GraphSyncStateMachine::new(policy, recovery) {
        Ok(m) => m,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };

    let t1 = sm.record_xrun(XRunEvent {
        sequence_id: 1,
        timestamp_ms: 1000,
        cause: XRunCause::CallbackOverrun,
        callback_elapsed_us: 2300,
        period_budget_us: 2266,
        missed_frames: 12,
        drift_ppm_abs: 10,
    });
    assert_eq!(t1, Ok(None));

    let t2 = sm.record_xrun(XRunEvent {
        sequence_id: 2,
        timestamp_ms: 1200,
        cause: XRunCause::BufferUnderrun,
        callback_elapsed_us: 2400,
        period_budget_us: 2266,
        missed_frames: 32,
        drift_ppm_abs: 15,
    });
    assert!(matches!(t2, Ok(Some(_))));
    assert_eq!(sm.stage(), DegradationStage::QuantumStepUp);
    assert_eq!(sm.active_quantum_frames(), 256);

    assert_eq!(sm.record_clean_callback(900, 5, 1400), Ok(None));
    assert_eq!(sm.record_clean_callback(920, 5, 1600), Ok(None));
    let recovered = sm.record_clean_callback(880, 5, 1900);
    assert!(matches!(recovered, Ok(Some(_))));
    assert_eq!(sm.stage(), DegradationStage::Nominal);
    assert_eq!(sm.active_quantum_frames(), 128);
}

#[test]
fn severe_overrun_and_clock_drift_escalate_immediately() {
    let policy = QuantumPolicy::default_jack();
    let recovery = RecoveryPolicy::balanced();
    let mut sm = match GraphSyncStateMachine::new(policy, recovery) {
        Ok(m) => m,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };

    let severe = sm.record_xrun(XRunEvent {
        sequence_id: 1,
        timestamp_ms: 1000,
        cause: XRunCause::PriorityInversion,
        callback_elapsed_us: 4000,
        period_budget_us: 2000,
        missed_frames: 128,
        drift_ppm_abs: 20,
    });
    assert!(matches!(severe, Ok(Some(_))));
    assert_eq!(sm.stage(), DegradationStage::QuantumStepUp);
    assert_eq!(sm.active_quantum_frames(), 256);

    let drift = sm.record_xrun(XRunEvent {
        sequence_id: 2,
        timestamp_ms: 1100,
        cause: XRunCause::ClockDrift,
        callback_elapsed_us: 1000,
        period_budget_us: 4000,
        missed_frames: 0,
        drift_ppm_abs: 300,
    });
    assert!(matches!(drift, Ok(Some(_))));
    assert_eq!(sm.stage(), DegradationStage::NonEssentialBypass);
    assert_eq!(sm.active_quantum_frames(), 512);
    assert!(
        sm.recommended_actions()
            .contains(&RecoveryAction::BypassAuxiliaryBuses)
    );
}

#[test]
fn sync_and_audit_graph_compliance() {
    let mut graph = build_nominal_topology();
    if let Some(daw) = graph.nodes.get_mut("daw") {
        daw.quantum_hint_frames = Some(256);
    }
    let policy = QuantumPolicy::default_pipewire();
    let recovery = RecoveryPolicy::balanced();
    let mut sm = match GraphSyncStateMachine::new(policy, recovery) {
        Ok(m) => m,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };

    let actions = sm.sync_with_topology(&mut graph, 500);
    assert_eq!(actions, Ok(vec![RecoveryAction::ForceQuantumFrames(256)]));
    assert_eq!(graph.active_quantum_frames, 256);
    assert_eq!(sm.active_quantum_frames(), 256);

    let _ = sm.record_clean_callback(1200, 12, 600);
    let summary = audit_graph_sync(&graph, &sm, 650);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.is_compliant);
        assert_eq!(s.effective_quantum_frames, 256);
        assert!(s.headroom_us > 0);
    }

    let report = sm.export_report_zh(650);
    assert!(report.contains("量子帧数：256"));
    let _ = sm.reset_to_nominal(800);
    assert_eq!(sm.stage(), DegradationStage::Nominal);
    assert_eq!(sm.active_quantum_frames(), 128);
}
