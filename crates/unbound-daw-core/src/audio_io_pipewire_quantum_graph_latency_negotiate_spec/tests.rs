use super::{
    ClientClockRequest, ClockForceDirective, GraphEdge, GraphNodeLatencySpec, JackPortKind,
    PipeWireNegotiateError, PipeWirePortDescriptor, SpaLatencyDirection, XRunDowngradeLevel,
    XRunSample, XRunWindowConfig, arbitrate_clock_plan, build_jack_bridge_port_map,
    evaluate_xrun_window, format_pipewire_clock_metadata, is_power_of_two_quantum,
    is_supported_rate, propagate_spa_latency,
};

fn base_directive() -> ClockForceDirective {
    ClockForceDirective {
        force_quantum: None,
        force_rate: None,
        allowed_min_quantum: 64,
        allowed_max_quantum: 1024,
        allowed_min_rate: 44_100,
        allowed_max_rate: 96_000,
    }
}

#[test]
fn clock_arbitration_picks_minimum_quantum_and_realtime_rate() -> Result<(), PipeWireNegotiateError>
{
    let requests = vec![
        ClientClockRequest {
            node_id: 20,
            client_name: String::from("player"),
            requested_quantum: 512,
            requested_rate: 44_100,
            priority: 10,
            is_realtime: false,
        },
        ClientClockRequest {
            node_id: 10,
            client_name: String::from("daw"),
            requested_quantum: 128,
            requested_rate: 48_000,
            priority: 80,
            is_realtime: true,
        },
        ClientClockRequest {
            node_id: 30,
            client_name: String::from("synth"),
            requested_quantum: 128,
            requested_rate: 96_000,
            priority: 95,
            is_realtime: true,
        },
    ];
    let plan = arbitrate_clock_plan(&base_directive(), &requests)?;
    assert_eq!(plan.active_quantum, 128);
    assert_eq!(plan.active_rate, 96_000);
    assert_eq!(plan.quantum_winner_node, Some(30));
    assert_eq!(plan.rate_winner_node, Some(30));
    assert!(!plan.forced_quantum_applied);
    assert!(!plan.forced_rate_applied);
    assert_eq!(plan.cycle_duration_us, 1333);
    assert!(plan.clamped_clients.contains(&10));
    assert!(plan.clamped_clients.contains(&20));
    assert!(!plan.clamped_clients.contains(&30));

    let meta = format_pipewire_clock_metadata(&plan);
    assert_eq!(
        meta.get("clock.force-quantum").map(String::as_str),
        Some("0")
    );
    assert_eq!(meta.get("clock.force-rate").map(String::as_str), Some("0"));
    assert_eq!(meta.get("clock.rate").map(String::as_str), Some("96000"));
    Ok(())
}

#[test]
fn clock_force_overrides_client_requests() -> Result<(), PipeWireNegotiateError> {
    let directive = ClockForceDirective {
        force_quantum: Some(256),
        force_rate: Some(48_000),
        ..base_directive()
    };
    let requests = vec![ClientClockRequest {
        node_id: 7,
        client_name: String::from("daw"),
        requested_quantum: 64,
        requested_rate: 96_000,
        priority: 100,
        is_realtime: true,
    }];
    let plan = arbitrate_clock_plan(&directive, &requests)?;
    assert_eq!(plan.active_quantum, 256);
    assert_eq!(plan.active_rate, 48_000);
    assert!(plan.forced_quantum_applied);
    assert!(plan.forced_rate_applied);
    assert_eq!(plan.quantum_winner_node, None);
    assert_eq!(plan.rate_winner_node, None);
    let meta = format_pipewire_clock_metadata(&plan);
    assert_eq!(
        meta.get("clock.force-quantum").map(String::as_str),
        Some("256")
    );
    assert_eq!(
        meta.get("clock.force-rate").map(String::as_str),
        Some("48000")
    );
    Ok(())
}

#[test]
fn clock_validation_rejects_invalid_quantum_and_rate() {
    assert!(!is_power_of_two_quantum(100));
    assert!(is_power_of_two_quantum(128));
    assert!(!is_supported_rate(32_000));
    assert!(is_supported_rate(48_000));

    let bad = ClockForceDirective {
        force_quantum: Some(300),
        ..base_directive()
    };
    let err = arbitrate_clock_plan(&bad, &[]).err();
    assert_eq!(
        err,
        Some(PipeWireNegotiateError::InvalidQuantum { value: 300 })
    );
}

#[test]
fn spa_latency_propagates_input_and_output_through_diamond_dag()
-> Result<(), PipeWireNegotiateError> {
    let nodes = vec![
        GraphNodeLatencySpec {
            node_id: 1,
            node_name: String::from("capture"),
            internal_input_frames: 64,
            internal_output_frames: 0,
            internal_input_ns: 1_000_000,
            internal_output_ns: 0,
        },
        GraphNodeLatencySpec {
            node_id: 2,
            node_name: String::from("fast_fx"),
            internal_input_frames: 32,
            internal_output_frames: 16,
            internal_input_ns: 500_000,
            internal_output_ns: 250_000,
        },
        GraphNodeLatencySpec {
            node_id: 3,
            node_name: String::from("slow_fx"),
            internal_input_frames: 128,
            internal_output_frames: 64,
            internal_input_ns: 2_000_000,
            internal_output_ns: 1_000_000,
        },
        GraphNodeLatencySpec {
            node_id: 4,
            node_name: String::from("playback"),
            internal_input_frames: 0,
            internal_output_frames: 64,
            internal_input_ns: 0,
            internal_output_ns: 1_000_000,
        },
    ];
    let edges = vec![
        GraphEdge {
            from_node: 1,
            to_node: 2,
        },
        GraphEdge {
            from_node: 1,
            to_node: 3,
        },
        GraphEdge {
            from_node: 2,
            to_node: 4,
        },
        GraphEdge {
            from_node: 3,
            to_node: 4,
        },
    ];

    let propagated = propagate_spa_latency(&nodes, &edges, 128, 48_000)?;
    let n4 = match propagated.get(&4) {
        Some(v) => v,
        None => return Err(PipeWireNegotiateError::UnknownNode { node_id: 4 }),
    };
    assert_eq!(n4.input_param.direction, SpaLatencyDirection::Input);
    assert_eq!(n4.input_param.min_rate_frames, 96);
    assert_eq!(n4.input_param.max_rate_frames, 192);
    assert_eq!(n4.output_param.max_rate_frames, 64);
    assert_eq!(n4.total_roundtrip_frames, 256);

    let n1 = match propagated.get(&1) {
        Some(v) => v,
        None => return Err(PipeWireNegotiateError::UnknownNode { node_id: 1 }),
    };
    assert_eq!(n1.output_param.direction, SpaLatencyDirection::Output);
    assert_eq!(n1.output_param.min_rate_frames, 80);
    assert_eq!(n1.output_param.max_rate_frames, 128);
    assert_eq!(n1.output_param.max_quantum_milli, 1000);
    Ok(())
}

#[test]
fn spa_latency_detects_cycle() {
    let nodes = vec![
        GraphNodeLatencySpec {
            node_id: 1,
            node_name: String::from("a"),
            internal_input_frames: 16,
            internal_output_frames: 0,
            internal_input_ns: 0,
            internal_output_ns: 0,
        },
        GraphNodeLatencySpec {
            node_id: 2,
            node_name: String::from("b"),
            internal_input_frames: 16,
            internal_output_frames: 0,
            internal_input_ns: 0,
            internal_output_ns: 0,
        },
    ];
    let edges = vec![
        GraphEdge {
            from_node: 1,
            to_node: 2,
        },
        GraphEdge {
            from_node: 2,
            to_node: 1,
        },
    ];
    let err = propagate_spa_latency(&nodes, &edges, 128, 48_000).err();
    assert_eq!(
        err,
        Some(PipeWireNegotiateError::CycleDetected { node_id: 1 })
    );
}

#[test]
fn jack_bridge_maps_physical_and_virtual_ports() -> Result<(), PipeWireNegotiateError> {
    let ports = vec![
        PipeWirePortDescriptor {
            node_id: 1,
            pipewire_port_id: 101,
            client_name: String::from("alsa_input"),
            port_name: String::from("capture_FL"),
            kind: JackPortKind::AudioInput,
            is_physical: true,
            channel_index: 0,
        },
        PipeWirePortDescriptor {
            node_id: 2,
            pipewire_port_id: 102,
            client_name: String::from("unbound_daw"),
            port_name: String::from("monitor_1"),
            kind: JackPortKind::AudioOutput,
            is_physical: false,
            channel_index: 0,
        },
    ];
    let mapped = build_jack_bridge_port_map(&ports)?;
    let phys = match mapped.get("alsa_input:capture_FL") {
        Some(v) => v,
        None => {
            return Err(PipeWireNegotiateError::InvalidPortName {
                name: String::from("alsa_input:capture_FL"),
            });
        }
    };
    assert_eq!(phys.jack_alias, "system:capture_1");
    assert!(phys.is_physical);
    assert!(!phys.is_monitor);

    let mon = match mapped.get("unbound_daw:monitor_1") {
        Some(v) => v,
        None => {
            return Err(PipeWireNegotiateError::InvalidPortName {
                name: String::from("unbound_daw:monitor_1"),
            });
        }
    };
    assert_eq!(mon.jack_alias, "unbound_daw:monitor_1");
    assert!(mon.is_monitor);
    Ok(())
}

#[test]
fn xrun_sliding_window_recommends_step_up_and_emergency() -> Result<(), PipeWireNegotiateError> {
    let config = XRunWindowConfig {
        window_size: 4,
        observe_threshold: 2,
        step_up_threshold: 5,
        emergency_threshold: 10,
        high_load_percent: 80,
        max_quantum: 1024,
    };

    let samples = vec![
        XRunSample {
            timestamp_ms: 100,
            xrun_count: 9,
            dsp_load_percent: 95,
        },
        XRunSample {
            timestamp_ms: 200,
            xrun_count: 1,
            dsp_load_percent: 40,
        },
        XRunSample {
            timestamp_ms: 300,
            xrun_count: 0,
            dsp_load_percent: 45,
        },
        XRunSample {
            timestamp_ms: 400,
            xrun_count: 1,
            dsp_load_percent: 85,
        },
        XRunSample {
            timestamp_ms: 500,
            xrun_count: 0,
            dsp_load_percent: 50,
        },
    ];

    let rec = evaluate_xrun_window(&samples, 128, &config)?;
    assert_eq!(rec.total_xruns_in_window, 2);
    assert_eq!(rec.peak_dsp_load_percent, 85);
    assert_eq!(rec.level, XRunDowngradeLevel::StepUpQuantum);
    assert_eq!(rec.recommended_quantum, 256);

    let emergency_samples = vec![XRunSample {
        timestamp_ms: 600,
        xrun_count: 12,
        dsp_load_percent: 98,
    }];
    let em = evaluate_xrun_window(&emergency_samples, 256, &config)?;
    assert_eq!(em.level, XRunDowngradeLevel::EmergencyFallback);
    assert_eq!(em.recommended_quantum, 1024);
    Ok(())
}
