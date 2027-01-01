use super::{
    BypassLatencyPolicy, DiagnosticSeverity, DspEdgeSpec, DspGraphDagScheduler, DspGraphTopology,
    DspNodeKind, DspNodeSpec, DspPortSpec, EdgeId, NodeId, PortDirection, PortId, SchedulerConfig,
    SchedulerError, SignalKind, VirtualBufferKey,
};

fn stereo_in_out_node(
    id: u64,
    label: &str,
    kind: DspNodeKind,
    latency: u32,
    cost_micros: u32,
) -> DspNodeSpec {
    DspNodeSpec::new(
        NodeId(id),
        label,
        kind,
        vec![
            DspPortSpec::new(
                PortId(1),
                "主输入",
                PortDirection::Input,
                SignalKind::Audio,
                2,
            ),
            DspPortSpec::new(
                PortId(2),
                "主输出",
                PortDirection::Output,
                SignalKind::Audio,
                2,
            ),
        ],
        latency,
        cost_micros,
    )
}

fn stereo_source_node(id: u64, label: &str, latency: u32, cost_micros: u32) -> DspNodeSpec {
    DspNodeSpec::new(
        NodeId(id),
        label,
        DspNodeKind::AudioTrack,
        vec![DspPortSpec::new(
            PortId(2),
            "主输出",
            PortDirection::Output,
            SignalKind::Audio,
            2,
        )],
        latency,
        cost_micros,
    )
}

fn stereo_master_node(id: u64, label: &str, latency: u32, cost_micros: u32) -> DspNodeSpec {
    DspNodeSpec::new(
        NodeId(id),
        label,
        DspNodeKind::MasterBus,
        vec![
            DspPortSpec::new(
                PortId(1),
                "输入A",
                PortDirection::Input,
                SignalKind::Audio,
                2,
            ),
            DspPortSpec::new(
                PortId(3),
                "输入B",
                PortDirection::Input,
                SignalKind::Audio,
                2,
            ),
        ],
        latency,
        cost_micros,
    )
}

#[test]
fn test_diamond_dag_waves_pdc_and_critical_path() {
    let mut graph = DspGraphTopology::new();
    assert!(
        graph
            .add_node(stereo_source_node(1, "鼓组轨道", 16, 120))
            .is_ok()
    );
    assert!(
        graph
            .add_node(stereo_in_out_node(
                2,
                "线性相位均衡",
                DspNodeKind::Effect,
                256,
                400
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_node(stereo_in_out_node(
                3,
                "并行压缩",
                DspNodeKind::Effect,
                64,
                200
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_node(stereo_master_node(4, "母带总线", 32, 150))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(10),
                NodeId(1),
                PortId(2),
                NodeId(2),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(11),
                NodeId(1),
                PortId(2),
                NodeId(3),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(12),
                NodeId(2),
                PortId(2),
                NodeId(4),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(13),
                NodeId(3),
                PortId(2),
                NodeId(4),
                PortId(3)
            ))
            .is_ok()
    );

    let config = SchedulerConfig::default();
    let plan = match DspGraphDagScheduler::compile_schedule(&graph, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期调度成功，实际失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.waves.len(), 3);
    assert_eq!(plan.waves[0].nodes, vec![NodeId(1)]);
    assert_eq!(plan.waves[1].nodes, vec![NodeId(2), NodeId(3)]);
    assert_eq!(plan.waves[2].nodes, vec![NodeId(4)]);
    assert_eq!(plan.waves[1].effective_worker_slots, 2);
    assert_eq!(plan.waves[1].estimated_wave_wall_micros, 400);

    assert_eq!(plan.max_graph_latency_samples, 304);
    assert_eq!(plan.delay_lines.len(), 1);
    assert_eq!(plan.delay_lines[0].edge_id, EdgeId(13));
    assert_eq!(plan.delay_lines[0].delay_samples, 192);
    assert_eq!(plan.delay_lines[0].delay_ms_thousandths, 4_000);

    assert_eq!(
        plan.latency_critical_path.nodes,
        vec![NodeId(1), NodeId(2), NodeId(4)]
    );
    assert_eq!(plan.latency_critical_path.total_weight, 304);
    assert_eq!(
        plan.compute_critical_path.nodes,
        vec![NodeId(1), NodeId(2), NodeId(4)]
    );
    assert_eq!(plan.compute_critical_path.total_weight, 670);
    assert_eq!(plan.total_serial_compute_micros, 870);
    assert_eq!(plan.estimated_parallel_wall_micros, 670);
    assert!(plan.parallelism_speedup_milli > 1000);
}

#[test]
fn test_feedback_cycle_and_self_loop_rejected() {
    let mut self_loop_graph = DspGraphTopology::new();
    assert!(
        self_loop_graph
            .add_node(stereo_in_out_node(
                1,
                "回授延迟",
                DspNodeKind::Effect,
                0,
                100
            ))
            .is_ok()
    );
    assert!(
        self_loop_graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(1),
                NodeId(1),
                PortId(2),
                NodeId(1),
                PortId(1)
            ))
            .is_ok()
    );

    let self_err =
        DspGraphDagScheduler::compile_schedule(&self_loop_graph, &SchedulerConfig::default());
    match self_err {
        Err(SchedulerError::FeedbackCycleDetected {
            cycle_nodes,
            cycle_edges,
            message,
        }) => {
            assert_eq!(cycle_nodes, vec![NodeId(1), NodeId(1)]);
            assert_eq!(cycle_edges, vec![EdgeId(1)]);
            assert!(message.contains("自环反馈回路"));
        }
        other => {
            assert!(false, "预期自环被拒绝，实际结果：{:?}", other);
        }
    }

    let mut cycle_graph = DspGraphTopology::new();
    assert!(
        cycle_graph
            .add_node(stereo_source_node(1, "输入源", 0, 50))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_node(stereo_in_out_node(2, "节点A", DspNodeKind::Effect, 10, 100))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_node(stereo_in_out_node(3, "节点B", DspNodeKind::Effect, 10, 100))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_node(stereo_in_out_node(4, "节点C", DspNodeKind::Effect, 10, 100))
            .is_ok()
    );

    assert!(
        cycle_graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(10),
                NodeId(1),
                PortId(2),
                NodeId(2),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(11),
                NodeId(2),
                PortId(2),
                NodeId(3),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(12),
                NodeId(3),
                PortId(2),
                NodeId(4),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(13),
                NodeId(4),
                PortId(2),
                NodeId(2),
                PortId(1)
            ))
            .is_ok()
    );

    let cycle_err =
        DspGraphDagScheduler::compile_schedule(&cycle_graph, &SchedulerConfig::default());
    match cycle_err {
        Err(SchedulerError::FeedbackCycleDetected {
            cycle_nodes,
            cycle_edges,
            message,
        }) => {
            assert_eq!(
                cycle_nodes,
                vec![NodeId(2), NodeId(3), NodeId(4), NodeId(2)]
            );
            assert_eq!(cycle_edges, vec![EdgeId(11), EdgeId(12), EdgeId(13)]);
            assert!(message.contains("音频反馈环路"));
        }
        other => {
            assert!(false, "预期三节点环路被拒绝，实际结果：{:?}", other);
        }
    }
}

#[test]
fn test_in_place_buffer_reuse_on_serial_chain() {
    let mut graph = DspGraphTopology::new();
    assert!(
        graph
            .add_node(stereo_source_node(1, "人声轨道", 0, 100))
            .is_ok()
    );
    assert!(
        graph
            .add_node(
                stereo_in_out_node(2, "去齿音", DspNodeKind::Effect, 32, 120).with_in_place(true)
            )
            .is_ok()
    );
    assert!(
        graph
            .add_node(
                stereo_in_out_node(3, "压缩器", DspNodeKind::Effect, 64, 150).with_in_place(true)
            )
            .is_ok()
    );
    assert!(
        graph
            .add_node(stereo_master_node(4, "输出总线", 0, 80))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(1),
                NodeId(1),
                PortId(2),
                NodeId(2),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(2),
                NodeId(2),
                PortId(2),
                NodeId(3),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(3),
                NodeId(3),
                PortId(2),
                NodeId(4),
                PortId(1)
            ))
            .is_ok()
    );

    let mut config = SchedulerConfig::default();
    config.enable_in_place_reuse = true;
    let plan_reuse = match DspGraphDagScheduler::compile_schedule(&graph, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期原地复用调度成功：{}", err);
            return;
        }
    };

    assert_eq!(plan_reuse.buffer_pool_plan.total_virtual_buffers, 3);
    assert_eq!(plan_reuse.buffer_pool_plan.total_physical_slots, 1);
    assert_eq!(plan_reuse.buffer_pool_plan.in_place_reused_count, 2);
    assert!(plan_reuse.buffer_pool_plan.reuse_ratio_milli >= 666);

    let key2 = VirtualBufferKey {
        node_id: NodeId(2),
        port_id: PortId(2),
    };
    let assign2 = plan_reuse.buffer_pool_plan.slot_assignments.get(&key2);
    assert!(assign2.is_some());
    if let Some(a) = assign2 {
        assert_eq!(
            a.reused_in_place_from,
            Some(VirtualBufferKey {
                node_id: NodeId(1),
                port_id: PortId(2),
            })
        );
    }

    config.enable_in_place_reuse = false;
    let plan_no_reuse = match DspGraphDagScheduler::compile_schedule(&graph, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期禁用原地复用调度成功：{}", err);
            return;
        }
    };
    assert_eq!(plan_no_reuse.buffer_pool_plan.in_place_reused_count, 0);
    assert_eq!(plan_no_reuse.buffer_pool_plan.total_physical_slots, 2);
    assert!(
        plan_no_reuse
            .diagnostics
            .iter()
            .any(|d| d.code == "PURE_SERIAL_GRAPH")
    );
}

#[test]
fn test_bypass_policy_and_pdc_budget_guard() {
    let mut graph = DspGraphTopology::new();
    assert!(
        graph
            .add_node(stereo_source_node(1, "合成器", 0, 100))
            .is_ok()
    );
    assert!(
        graph
            .add_node(
                stereo_in_out_node(2, "线性母带限制器", DspNodeKind::Effect, 4096, 300)
                    .with_bypassed(true)
            )
            .is_ok()
    );
    assert!(
        graph
            .add_node(stereo_master_node(3, "母带输出", 0, 100))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(1),
                NodeId(1),
                PortId(2),
                NodeId(2),
                PortId(1)
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(DspEdgeSpec::new(
                EdgeId(2),
                NodeId(2),
                PortId(2),
                NodeId(3),
                PortId(1)
            ))
            .is_ok()
    );

    let mut config = SchedulerConfig::default();
    config.max_allowed_pdc_samples = 4500;
    config.bypass_latency_policy = BypassLatencyPolicy::ZeroWhenBypassed;

    let plan_zero = match DspGraphDagScheduler::compile_schedule(&graph, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "旁通归零策略预期成功：{}", err);
            return;
        }
    };
    assert_eq!(plan_zero.max_graph_latency_samples, 0);

    config.bypass_latency_policy = BypassLatencyPolicy::PreserveReportedLatency;
    let plan_preserve = match DspGraphDagScheduler::compile_schedule(&graph, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "旁通保留延迟策略预期成功：{}", err);
            return;
        }
    };
    assert_eq!(plan_preserve.max_graph_latency_samples, 4096);
    assert!(
        plan_preserve
            .diagnostics
            .iter()
            .any(|d| d.code == "BYPASSED_LATENCY_PRESERVED")
    );
    assert!(
        plan_preserve
            .diagnostics
            .iter()
            .any(|d| d.code == "HIGH_PDC_UTILIZATION" && d.severity == DiagnosticSeverity::Warning)
    );

    config.max_allowed_pdc_samples = 2048;
    let over_budget = DspGraphDagScheduler::compile_schedule(&graph, &config);
    match over_budget {
        Err(SchedulerError::PdcBudgetExceeded {
            actual_samples,
            max_allowed_samples,
            message,
        }) => {
            assert_eq!(actual_samples, 4096);
            assert_eq!(max_allowed_samples, 2048);
            assert!(message.contains("超出允许上限"));
        }
        other => {
            assert!(false, "预期触发延迟预算超限错误，实际：{:?}", other);
        }
    }
}

#[test]
fn test_sidechain_and_multi_sink_alignment_and_determinism() {
    let build_graph = |reverse_insert: bool| -> DspGraphTopology {
        let mut g = DspGraphTopology::new();
        let nodes = vec![
            stereo_source_node(1, "底鼓轨道", 0, 80),
            stereo_source_node(2, "贝斯轨道", 128, 100),
            DspNodeSpec::new(
                NodeId(3),
                "侧链压缩器",
                DspNodeKind::Effect,
                vec![
                    DspPortSpec::new(
                        PortId(1),
                        "音频输入",
                        PortDirection::Input,
                        SignalKind::Audio,
                        2,
                    ),
                    DspPortSpec::new(
                        PortId(4),
                        "侧链输入",
                        PortDirection::Input,
                        SignalKind::Sidechain,
                        2,
                    ),
                    DspPortSpec::new(
                        PortId(2),
                        "音频输出",
                        PortDirection::Output,
                        SignalKind::Audio,
                        2,
                    ),
                ],
                64,
                160,
            ),
            stereo_master_node(4, "主输出", 0, 60),
            stereo_master_node(5, "监听总线", 0, 60),
        ];
        if reverse_insert {
            for node in nodes.into_iter().rev() {
                assert!(g.add_node(node).is_ok());
            }
        } else {
            for node in nodes {
                assert!(g.add_node(node).is_ok());
            }
        }

        let edges = vec![
            DspEdgeSpec::new(EdgeId(1), NodeId(2), PortId(2), NodeId(3), PortId(1)),
            DspEdgeSpec::new(EdgeId(2), NodeId(1), PortId(2), NodeId(3), PortId(4))
                .with_sidechain(true),
            DspEdgeSpec::new(EdgeId(3), NodeId(3), PortId(2), NodeId(4), PortId(1)),
            DspEdgeSpec::new(EdgeId(4), NodeId(1), PortId(2), NodeId(5), PortId(1))
                .with_gain_db_milli(-3000),
        ];
        if reverse_insert {
            for edge in edges.into_iter().rev() {
                assert!(g.add_edge(edge).is_ok());
            }
        } else {
            for edge in edges {
                assert!(g.add_edge(edge).is_ok());
            }
        }
        g
    };

    let g1 = build_graph(false);
    let g2 = build_graph(true);
    let config = SchedulerConfig::default();

    let p1 = match DspGraphDagScheduler::compile_schedule(&g1, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "正向构建调度失败：{}", err);
            return;
        }
    };
    let p2 = match DspGraphDagScheduler::compile_schedule(&g2, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "逆向构建调度失败：{}", err);
            return;
        }
    };

    assert_eq!(p1.deterministic_fingerprint, p2.deterministic_fingerprint);
    assert_eq!(p1.topological_order, p2.topological_order);
    assert_eq!(p1.max_graph_latency_samples, 192);
    assert_eq!(p1.sink_alignment_samples.get(&NodeId(5)), Some(&192));
    assert_eq!(p1.sink_alignment_samples.get(&NodeId(4)), None);

    let summary = p1.render_chinese_summary();
    assert!(summary.contains("音频图调度快照"));
    assert!(summary.contains("物理缓冲槽位"));
}

#[test]
fn test_validation_errors_and_orphan_node_warning() {
    let empty = DspGraphTopology::new();
    let empty_err = DspGraphDagScheduler::compile_schedule(&empty, &SchedulerConfig::default());
    assert!(matches!(empty_err, Err(SchedulerError::EmptyGraph { .. })));

    let mut bad_cfg = SchedulerConfig::default();
    bad_cfg.sample_rate_hz = 0;
    let mut g = DspGraphTopology::new();
    assert!(g.add_node(stereo_source_node(1, "轨道1", 0, 50)).is_ok());
    assert!(g.add_node(stereo_source_node(2, "孤立轨道", 0, 50)).is_ok());
    assert!(matches!(
        DspGraphDagScheduler::compile_schedule(&g, &bad_cfg),
        Err(SchedulerError::InvalidConfig { .. })
    ));

    let mono_node = DspNodeSpec::new(
        NodeId(3),
        "单声道效果器",
        DspNodeKind::Effect,
        vec![DspPortSpec::new(
            PortId(1),
            "单声道输入",
            PortDirection::Input,
            SignalKind::Audio,
            1,
        )],
        0,
        50,
    );
    assert!(g.add_node(mono_node).is_ok());
    let mismatch_err = g.add_edge(DspEdgeSpec::new(
        EdgeId(99),
        NodeId(1),
        PortId(2),
        NodeId(3),
        PortId(1),
    ));
    assert!(matches!(
        mismatch_err,
        Err(SchedulerError::IncompatibleConnection { .. })
    ));

    let plan = match DspGraphDagScheduler::compile_schedule(&g, &SchedulerConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "含孤立节点的合法图预期可调度：{}", err);
            return;
        }
    };
    let orphan_count = plan
        .diagnostics
        .iter()
        .filter(|d| d.code == "ORPHAN_NODE")
        .count();
    assert_eq!(orphan_count, 3);
}
