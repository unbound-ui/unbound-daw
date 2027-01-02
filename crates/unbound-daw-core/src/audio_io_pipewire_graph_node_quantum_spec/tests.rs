use super::{
    PipewireGraphSpec, PipewireLinkEdge, PipewireNodeProfile, PipewireNodeRole,
    PipewireValidationError, compute_period_us, is_valid_quantum_power_of_two,
    negotiate_effective_quantum, validate_pipewire_graph,
};

fn make_node(id: &str, role: PipewireNodeRole) -> PipewireNodeProfile {
    PipewireNodeProfile {
        node_id: id.to_string(),
        role,
        sample_rate_hz: 48_000,
        quantum_frames: 128,
        min_quantum_frames: 64,
        max_quantum_frames: 512,
        force_quantum_frames: None,
        process_latency_frames: 16,
        device_latency_frames: 0,
        rt_priority: 80,
    }
}

fn make_valid_spec() -> PipewireGraphSpec {
    let mut driver = make_node("driver-hw", PipewireNodeRole::Driver);
    driver.device_latency_frames = 32;
    let fx = make_node("fx-eq", PipewireNodeRole::Filter);
    let monitor = make_node("mon-out", PipewireNodeRole::Monitor);

    PipewireGraphSpec {
        graph_name: "daw-pw-main".to_string(),
        clock_rate_hz: 48_000,
        default_quantum_frames: 128,
        min_quantum_frames: 64,
        max_quantum_frames: 512,
        max_total_latency_us: 10_000,
        nodes: vec![driver, fx, monitor],
        links: vec![
            PipewireLinkEdge {
                source_node_id: "driver-hw".to_string(),
                sink_node_id: "fx-eq".to_string(),
                channel_count: 2,
                transport_latency_frames: 8,
            },
            PipewireLinkEdge {
                source_node_id: "fx-eq".to_string(),
                sink_node_id: "mon-out".to_string(),
                channel_count: 2,
                transport_latency_frames: 8,
            },
        ],
    }
}

#[test]
fn valid_graph_produces_expected_plan() {
    let spec = make_valid_spec();
    let plan = match validate_pipewire_graph(&spec) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期合法图校验通过，实际失败: {}", err);
            return;
        }
    };

    assert_eq!(plan.effective_clock_rate_hz, 48_000);
    assert_eq!(plan.effective_quantum_frames, 128);
    assert!(!plan.used_forced_quantum);
    assert_eq!(plan.driver_node_id, "driver-hw");
    assert_eq!(plan.topological_order.len(), 3);
    assert_eq!(plan.critical_path_frames, (48 + 8 + 16 + 8 + 16) + 128);
    assert!(plan.meets_latency_budget(10_000));
    assert!(plan.node_summary("fx-eq").is_some());
}

#[test]
fn quantum_power_of_two_checks() {
    assert!(is_valid_quantum_power_of_two(16));
    assert!(is_valid_quantum_power_of_two(128));
    assert!(is_valid_quantum_power_of_two(8_192));
    assert!(!is_valid_quantum_power_of_two(0));
    assert!(!is_valid_quantum_power_of_two(8));
    assert!(!is_valid_quantum_power_of_two(96));
    assert!(!is_valid_quantum_power_of_two(16_384));
}

#[test]
fn forced_quantum_overrides_default() {
    let mut spec = make_valid_spec();
    spec.nodes[1].force_quantum_frames = Some(256);

    let result = negotiate_effective_quantum(&spec);
    assert_eq!(result, Ok((256, true)));
}

#[test]
fn forced_quantum_conflict_rejected() {
    let mut spec = make_valid_spec();
    spec.nodes[0].force_quantum_frames = Some(64);
    spec.nodes[1].force_quantum_frames = Some(256);

    let err = negotiate_effective_quantum(&spec);
    assert!(matches!(
        err,
        Err(PipewireValidationError::ForcedQuantumConflict { .. })
    ));
}

#[test]
fn incompatible_quantum_intersection_rejected() {
    let mut spec = make_valid_spec();
    spec.nodes[1].min_quantum_frames = 1_024;
    spec.nodes[1].max_quantum_frames = 2_048;
    spec.nodes[1].quantum_frames = 1_024;

    let err = negotiate_effective_quantum(&spec);
    assert!(matches!(
        err,
        Err(PipewireValidationError::IncompatibleQuantumIntersection { .. })
    ));
}

#[test]
fn driver_count_must_be_one() {
    let mut spec = make_valid_spec();
    spec.nodes[0].role = PipewireNodeRole::Follower;
    let err = validate_pipewire_graph(&spec);
    assert!(matches!(
        err,
        Err(PipewireValidationError::InvalidDriverCount { count: 0 })
    ));

    let mut spec2 = make_valid_spec();
    spec2.nodes[1].role = PipewireNodeRole::Driver;
    let err2 = validate_pipewire_graph(&spec2);
    assert!(matches!(
        err2,
        Err(PipewireValidationError::InvalidDriverCount { count: 2 })
    ));
}

#[test]
fn cycle_detection_and_missing_node() {
    let mut spec = make_valid_spec();
    spec.links.push(PipewireLinkEdge {
        source_node_id: "mon-out".to_string(),
        sink_node_id: "driver-hw".to_string(),
        channel_count: 2,
        transport_latency_frames: 4,
    });
    assert!(matches!(
        validate_pipewire_graph(&spec),
        Err(PipewireValidationError::GraphCycleDetected { .. })
    ));

    let mut spec_missing = make_valid_spec();
    spec_missing.links[0].sink_node_id = "ghost".to_string();
    assert!(matches!(
        validate_pipewire_graph(&spec_missing),
        Err(PipewireValidationError::LinkMissingNode { .. })
    ));
}

#[test]
fn bridge_node_allows_different_sample_rate() {
    let mut spec = make_valid_spec();
    let mut bridge = make_node("bridge-ext", PipewireNodeRole::Bridge);
    bridge.sample_rate_hz = 44_100;
    spec.nodes.push(bridge);

    let result = validate_pipewire_graph(&spec);
    assert!(result.is_ok());
}

#[test]
fn latency_budget_exceeded_returns_chinese_error() {
    let mut spec = make_valid_spec();
    spec.max_total_latency_us = 100;

    match validate_pipewire_graph(&spec) {
        Ok(_) => assert!(false, "预期延迟超预算被拒绝"),
        Err(err) => {
            assert!(matches!(
                err,
                PipewireValidationError::LatencyBudgetExceeded { .. }
            ));
            let msg = err.to_string();
            assert!(msg.contains("微秒"));
        }
    }
}

#[test]
fn period_computation_matches_expected_us() {
    let period = compute_period_us(48, 48_000);
    assert_eq!(period, Ok(1_000.0));
    assert!(matches!(
        compute_period_us(48, 1_000),
        Err(PipewireValidationError::InvalidClockRate { rate_hz: 1_000 })
    ));
}
