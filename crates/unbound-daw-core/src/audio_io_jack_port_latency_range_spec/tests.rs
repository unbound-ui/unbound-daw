use super::{
    DiagnosticSeverity, JackConnection, JackGraphSpec, JackInternalRoute, JackLatencyBudget,
    JackLatencyGraphRegistry, JackLatencyMode, JackLatencyRange, JackLatencySpecError,
    JackNodeSpec, JackPortDirection, JackPortRole, JackPortSpec, evaluate_jack_latency_graph,
    frames_to_micros,
};

fn build_linear_chain_spec() -> JackGraphSpec {
    JackGraphSpec {
        graph_id: String::from("linear-chain-48k"),
        sample_rate_hz: 48_000,
        period_frames: 128,
        periods_per_cycle: 2,
        nodes: vec![
            JackNodeSpec {
                node_id: String::from("hw_capture"),
                processing_latency: JackLatencyRange::zero(),
                lookahead_frames: 0,
                ports: vec![JackPortSpec {
                    port_id: String::from("hw_cap_out"),
                    direction: JackPortDirection::Output,
                    role: JackPortRole::PhysicalTerminal,
                    terminal_capture_range: Some(JackLatencyRange::fixed(128)),
                    terminal_playback_range: None,
                }],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("dsp_fx"),
                processing_latency: JackLatencyRange::fixed(64),
                lookahead_frames: 32,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("fx_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("fx_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                ],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("hw_playback"),
                processing_latency: JackLatencyRange::zero(),
                lookahead_frames: 0,
                ports: vec![JackPortSpec {
                    port_id: String::from("hw_play_in"),
                    direction: JackPortDirection::Input,
                    role: JackPortRole::PhysicalTerminal,
                    terminal_capture_range: None,
                    terminal_playback_range: Some(JackLatencyRange::fixed(256)),
                }],
                internal_routes: Vec::new(),
            },
        ],
        connections: vec![
            JackConnection {
                from_port: String::from("hw_cap_out"),
                to_port: String::from("fx_in"),
            },
            JackConnection {
                from_port: String::from("fx_out"),
                to_port: String::from("hw_play_in"),
            },
        ],
        budget: JackLatencyBudget {
            max_roundtrip_frames: Some(512),
            max_spread_frames: Some(0),
            max_compensation_frames: Some(0),
        },
    }
}

#[test]
fn latency_range_operations_and_micros_conversion() -> Result<(), String> {
    let range_a = JackLatencyRange::new(64, 128).map_err(|e| e.to_string())?;
    let range_b = JackLatencyRange::new(32, 256).map_err(|e| e.to_string())?;
    let merged = range_a.union(&range_b);
    assert_eq!(merged.min_frames, 32);
    assert_eq!(merged.max_frames, 256);
    assert_eq!(merged.spread_frames(), 224);
    assert!(merged.is_variable());

    let micros = frames_to_micros(480, 48_000).map_err(|e| e.to_string())?;
    assert_eq!(micros, 10_000);

    let invalid = JackLatencyRange::new(200, 100);
    assert!(matches!(
        invalid,
        Err(JackLatencySpecError::InvalidRange {
            min_frames: 200,
            max_frames: 100
        })
    ));
    Ok(())
}

#[test]
fn linear_chain_forward_and_backward_propagation() -> Result<(), String> {
    let spec = build_linear_chain_spec();
    let report = evaluate_jack_latency_graph(&spec).map_err(|e| e.to_string())?;

    assert!(report.compliant);
    assert_eq!(report.hardware_io_cycle_frames, 256);
    assert_eq!(
        report.topological_nodes,
        vec!["hw_capture", "dsp_fx", "hw_playback"]
    );
    assert_eq!(
        report.callback_plan.capture_pass_nodes,
        vec!["hw_capture", "dsp_fx", "hw_playback"]
    );
    assert_eq!(
        report.callback_plan.playback_pass_nodes,
        vec!["hw_playback", "dsp_fx", "hw_capture"]
    );

    let fx_in = report
        .port_latencies
        .get("fx_in")
        .ok_or_else(|| String::from("缺少 fx_in 快照"))?;
    assert_eq!(fx_in.capture_range, JackLatencyRange::fixed(128));
    assert_eq!(fx_in.playback_range, JackLatencyRange::fixed(352));
    assert_eq!(fx_in.roundtrip_range, JackLatencyRange::fixed(480));

    let fx_out = report
        .port_latencies
        .get("fx_out")
        .ok_or_else(|| String::from("缺少 fx_out 快照"))?;
    assert_eq!(fx_out.capture_range, JackLatencyRange::fixed(224));
    assert_eq!(fx_out.playback_range, JackLatencyRange::fixed(256));
    assert_eq!(fx_out.roundtrip_range, JackLatencyRange::fixed(480));

    assert_eq!(report.max_roundtrip_frames, 480);
    assert_eq!(report.max_roundtrip_micros, 10_000);
    Ok(())
}

#[test]
fn parallel_diamond_graph_computes_pdc_and_spread_diagnostics() -> Result<(), String> {
    let spec = JackGraphSpec {
        graph_id: String::from("diamond-pdc"),
        sample_rate_hz: 48_000,
        period_frames: 128,
        periods_per_cycle: 2,
        nodes: vec![
            JackNodeSpec {
                node_id: String::from("source"),
                processing_latency: JackLatencyRange::zero(),
                lookahead_frames: 0,
                ports: vec![JackPortSpec {
                    port_id: String::from("src_out"),
                    direction: JackPortDirection::Output,
                    role: JackPortRole::PhysicalTerminal,
                    terminal_capture_range: Some(JackLatencyRange::fixed(64)),
                    terminal_playback_range: None,
                }],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("branch_fast"),
                processing_latency: JackLatencyRange::fixed(16),
                lookahead_frames: 0,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("fast_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("fast_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                ],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("branch_slow"),
                processing_latency: JackLatencyRange::new(128, 192).map_err(|e| e.to_string())?,
                lookahead_frames: 64,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("slow_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("slow_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                ],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("summing_bus"),
                processing_latency: JackLatencyRange::fixed(8),
                lookahead_frames: 0,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("bus_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::MonitorBus,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("bus_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::PhysicalTerminal,
                        terminal_capture_range: None,
                        terminal_playback_range: Some(JackLatencyRange::fixed(128)),
                    },
                ],
                internal_routes: vec![JackInternalRoute {
                    input_port_id: String::from("bus_in"),
                    output_port_id: String::from("bus_out"),
                    extra_latency: JackLatencyRange::fixed(4),
                }],
            },
        ],
        connections: vec![
            JackConnection {
                from_port: String::from("src_out"),
                to_port: String::from("fast_in"),
            },
            JackConnection {
                from_port: String::from("src_out"),
                to_port: String::from("slow_in"),
            },
            JackConnection {
                from_port: String::from("fast_out"),
                to_port: String::from("bus_in"),
            },
            JackConnection {
                from_port: String::from("slow_out"),
                to_port: String::from("bus_in"),
            },
        ],
        budget: JackLatencyBudget {
            max_roundtrip_frames: Some(1024),
            max_spread_frames: Some(512),
            max_compensation_frames: Some(512),
        },
    };

    let report = evaluate_jack_latency_graph(&spec).map_err(|e| e.to_string())?;
    assert!(report.compliant);

    let bus_in = report
        .port_latencies
        .get("bus_in")
        .ok_or_else(|| String::from("缺少 bus_in 快照"))?;
    assert_eq!(bus_in.capture_range.min_frames, 80);
    assert_eq!(bus_in.capture_range.max_frames, 320);

    assert_eq!(report.branch_compensations.len(), 2);
    let fast_comp = report
        .branch_compensations
        .iter()
        .find(|c| c.source_port_id == "fast_out")
        .ok_or_else(|| String::from("缺少 fast_out 补偿记录"))?;
    assert_eq!(fast_comp.target_aligned_max_frames, 320);
    assert_eq!(fast_comp.compensation_frames, 240);
    assert_eq!(fast_comp.residual_spread_frames, 0);

    let slow_comp = report
        .branch_compensations
        .iter()
        .find(|c| c.source_port_id == "slow_out")
        .ok_or_else(|| String::from("缺少 slow_out 补偿记录"))?;
    assert_eq!(slow_comp.compensation_frames, 0);
    assert_eq!(slow_comp.residual_spread_frames, 64);

    assert!(
        report.diagnostics.iter().any(
            |d| d.code == "PDC_COMPENSATION_REQUIRED" && d.severity == DiagnosticSeverity::Info
        )
    );
    assert!(report.diagnostics.iter().any(|d| {
        d.code == "VARIABLE_LATENCY_SPREAD_AT_MERGE" && d.severity == DiagnosticSeverity::Warning
    }));
    Ok(())
}

#[test]
fn rejects_cycle_and_invalid_connections_with_chinese_errors() -> Result<(), String> {
    let cyclic_spec = JackGraphSpec {
        graph_id: String::from("cyclic-graph"),
        sample_rate_hz: 48_000,
        period_frames: 128,
        periods_per_cycle: 2,
        nodes: vec![
            JackNodeSpec {
                node_id: String::from("node_a"),
                processing_latency: JackLatencyRange::fixed(16),
                lookahead_frames: 0,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("a_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("a_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                ],
                internal_routes: Vec::new(),
            },
            JackNodeSpec {
                node_id: String::from("node_b"),
                processing_latency: JackLatencyRange::fixed(16),
                lookahead_frames: 0,
                ports: vec![
                    JackPortSpec {
                        port_id: String::from("b_in"),
                        direction: JackPortDirection::Input,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                    JackPortSpec {
                        port_id: String::from("b_out"),
                        direction: JackPortDirection::Output,
                        role: JackPortRole::ClientPort,
                        terminal_capture_range: None,
                        terminal_playback_range: None,
                    },
                ],
                internal_routes: Vec::new(),
            },
        ],
        connections: vec![
            JackConnection {
                from_port: String::from("a_out"),
                to_port: String::from("b_in"),
            },
            JackConnection {
                from_port: String::from("b_out"),
                to_port: String::from("a_in"),
            },
        ],
        budget: JackLatencyBudget::default(),
    };

    let cycle_err = match evaluate_jack_latency_graph(&cyclic_spec) {
        Err(err) => err,
        Ok(_) => return Err(String::from("有向环路应当返回错误")),
    };
    assert!(matches!(
        cycle_err,
        JackLatencySpecError::CycleDetected { .. }
    ));
    let cycle_msg = cycle_err.to_string();
    assert!(cycle_msg.contains("音频图存在有向环路"));

    let mut wrong_dir = build_linear_chain_spec();
    wrong_dir.connections = vec![JackConnection {
        from_port: String::from("fx_in"),
        to_port: String::from("hw_cap_out"),
    }];
    let dir_err = match evaluate_jack_latency_graph(&wrong_dir) {
        Err(err) => err,
        Ok(_) => return Err(String::from("反向连接应当返回错误")),
    };
    assert!(matches!(
        dir_err,
        JackLatencySpecError::InvalidConnectionDirection { .. }
    ));
    assert!(dir_err.to_string().contains("端口连接方向非法"));
    Ok(())
}

#[test]
fn detects_budget_violations_and_non_power_of_two_period() -> Result<(), String> {
    let mut spec = build_linear_chain_spec();
    spec.period_frames = 192;
    spec.budget = JackLatencyBudget {
        max_roundtrip_frames: Some(256),
        max_spread_frames: Some(0),
        max_compensation_frames: Some(0),
    };

    let report = evaluate_jack_latency_graph(&spec).map_err(|e| e.to_string())?;
    assert!(!report.compliant);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "BUDGET_ROUNDTRIP_EXCEEDED"
                && d.severity == DiagnosticSeverity::Error)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "NON_POWER_OF_TWO_PERIOD"
                && d.severity == DiagnosticSeverity::Warning)
    );
    Ok(())
}

#[test]
fn detects_disconnected_client_port_and_callback_step_modes() -> Result<(), String> {
    let mut spec = build_linear_chain_spec();
    spec.nodes.push(JackNodeSpec {
        node_id: String::from("orphan_client"),
        processing_latency: JackLatencyRange::fixed(16),
        lookahead_frames: 0,
        ports: vec![JackPortSpec {
            port_id: String::from("orphan_in"),
            direction: JackPortDirection::Input,
            role: JackPortRole::ClientPort,
            terminal_capture_range: None,
            terminal_playback_range: None,
        }],
        internal_routes: Vec::new(),
    });

    let report = evaluate_jack_latency_graph(&spec).map_err(|e| e.to_string())?;
    assert!(report.diagnostics.iter().any(|d| {
        d.code == "DISCONNECTED_CLIENT_PORT"
            && d.subject_id == "orphan_in"
            && d.severity == DiagnosticSeverity::Warning
    }));

    let capture_steps = report
        .callback_plan
        .steps
        .iter()
        .filter(|s| s.mode == JackLatencyMode::Capture)
        .count();
    let playback_steps = report
        .callback_plan
        .steps
        .iter()
        .filter(|s| s.mode == JackLatencyMode::Playback)
        .count();
    assert_eq!(capture_steps, 4);
    assert_eq!(playback_steps, 4);
    Ok(())
}

#[test]
fn registry_and_deterministic_fingerprint_work_consistently() -> Result<(), String> {
    let spec_a = build_linear_chain_spec();
    let mut spec_b = build_linear_chain_spec();
    spec_b.graph_id = String::from("over-budget-graph");
    spec_b.budget.max_roundtrip_frames = Some(100);

    let mut registry = JackLatencyGraphRegistry::new();
    let report_a1 = registry
        .register_graph(&spec_a)
        .map_err(|e| e.to_string())?;
    let report_a2 = evaluate_jack_latency_graph(&spec_a).map_err(|e| e.to_string())?;
    assert_eq!(
        report_a1.spec_fingerprint_fnv1a64,
        report_a2.spec_fingerprint_fnv1a64
    );

    registry
        .register_graph(&spec_b)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        registry.list_graph_ids(),
        vec!["linear-chain-48k", "over-budget-graph"]
    );
    assert_eq!(
        registry.non_compliant_graph_ids(),
        vec!["over-budget-graph"]
    );

    let fetched = registry
        .get_report("linear-chain-48k")
        .map_err(|e| e.to_string())?;
    assert_eq!(fetched.max_roundtrip_frames, 480);

    assert!(registry.remove_graph("over-budget-graph"));
    assert!(matches!(
        registry.get_report("over-budget-graph"),
        Err(JackLatencySpecError::SnapshotNotFound { .. })
    ));
    Ok(())
}

#[test]
fn latency_overflow_is_reported_cleanly() -> Result<(), String> {
    let max_range = JackLatencyRange::fixed(u32::MAX);
    let delta = JackLatencyRange::fixed(1);
    let err = match max_range.checked_add(&delta, "边界溢出测试") {
        Err(e) => e,
        Ok(_) => return Err(String::from("溢出加法应当失败")),
    };
    assert!(matches!(err, JackLatencySpecError::LatencyOverflow { .. }));
    assert!(err.to_string().contains("无符号整型溢出"));
    Ok(())
}
