use super::{
    AudioGraphEdge, AudioGraphNode, AudioGraphSpec, AudioNodeKind, BarrierAuditVerdict,
    DiagnosticSeverity, SchedulerConfig, SchedulingPolicy, SignalEdgeKind, WavefrontScheduleError,
    build_wavefront_schedule,
};

fn make_node(id: &str, kind: AudioNodeKind, cost_us: u64) -> AudioGraphNode {
    AudioGraphNode {
        node_id: id.to_string(),
        display_name: format!("节点_{}", id),
        node_kind: kind,
        estimated_cost_us: cost_us,
        bypass_cost_us: Some(5),
        bypassed: false,
        channel_width: 2,
        affinity_group: None,
    }
}

fn make_edge(from: &str, to: &str, kind: SignalEdgeKind) -> AudioGraphEdge {
    AudioGraphEdge {
        from_node_id: from.to_string(),
        to_node_id: to.to_string(),
        edge_kind: kind,
    }
}

fn default_config(workers: usize, policy: SchedulingPolicy) -> SchedulerConfig {
    SchedulerConfig {
        worker_count: workers,
        audio_buffer_budget_us: 2_666,
        barrier_sync_cost_us: 12,
        cross_worker_handoff_cost_us: 4,
        policy,
        max_imbalance_warning_bps: 3_500,
    }
}

#[test]
fn linear_chain_wavefronts_and_elidable_barriers() {
    let spec = AudioGraphSpec {
        graph_id: "chain_graph".to_string(),
        nodes: vec![
            make_node("in_1", AudioNodeKind::InputBus, 40),
            make_node("eq_1", AudioNodeKind::TrackDsp, 120),
            make_node("master", AudioNodeKind::MasterBus, 80),
            make_node("hw_out", AudioNodeKind::HardwareOut, 30),
        ],
        edges: vec![
            make_edge("in_1", "eq_1", SignalEdgeKind::MainAudio),
            make_edge("eq_1", "master", SignalEdgeKind::MainAudio),
            make_edge("master", "hw_out", SignalEdgeKind::MainAudio),
        ],
    };

    let config = default_config(2, SchedulingPolicy::WavefrontBarriered);
    let plan = match build_wavefront_schedule(&spec, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "线性图调度失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.wavefronts.len(), 4);
    assert_eq!(plan.critical_path_us, 270);
    assert_eq!(plan.total_work_us, 270);
    assert_eq!(plan.makespan_us, 270);
    assert_eq!(
        plan.critical_path_nodes,
        vec![
            "in_1".to_string(),
            "eq_1".to_string(),
            "master".to_string(),
            "hw_out".to_string()
        ]
    );

    assert_eq!(plan.barrier_audit.raw_barrier_count, 3);
    assert_eq!(plan.barrier_audit.necessary_barrier_count, 0);
    assert_eq!(plan.barrier_audit.elidable_barrier_count, 3);
    assert_eq!(plan.barrier_audit.same_worker_local_edges, 3);
    assert_eq!(plan.barrier_audit.cross_worker_handoff_edges, 0);
    assert_eq!(plan.barrier_audit.saved_barrier_overhead_us, 36);
    assert_eq!(
        plan.barrier_audit.verdict,
        BarrierAuditVerdict::ReducibleBarriers
    );
    assert!(!plan.exceeds_realtime_budget);

    let summary = plan.format_audit_summary_zh();
    assert!(summary.contains("音频图调度规范审计报告：chain_graph"));
    assert!(summary.contains("可消除 3 次"));
}

#[test]
fn diamond_dag_critical_path_priority_and_load_balance() {
    let spec = AudioGraphSpec {
        graph_id: "diamond_mix".to_string(),
        nodes: vec![
            make_node("src", AudioNodeKind::InputBus, 50),
            make_node("heavy_synth", AudioNodeKind::TrackDsp, 300),
            make_node("light_perc", AudioNodeKind::TrackDsp, 100),
            make_node("mid_pad", AudioNodeKind::TrackDsp, 180),
            make_node("reverb_send", AudioNodeKind::SendBus, 90),
            make_node("master", AudioNodeKind::MasterBus, 60),
        ],
        edges: vec![
            make_edge("src", "heavy_synth", SignalEdgeKind::MainAudio),
            make_edge("src", "light_perc", SignalEdgeKind::MainAudio),
            make_edge("src", "mid_pad", SignalEdgeKind::MainAudio),
            make_edge("mid_pad", "reverb_send", SignalEdgeKind::AuxSend),
            make_edge("heavy_synth", "master", SignalEdgeKind::MainAudio),
            make_edge("light_perc", "master", SignalEdgeKind::MainAudio),
            make_edge("reverb_send", "master", SignalEdgeKind::AuxSend),
        ],
    };

    let config = default_config(2, SchedulingPolicy::WavefrontBarriered);
    let plan = match build_wavefront_schedule(&spec, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "菱形图调度失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.wavefronts.len(), 4);
    assert_eq!(
        plan.wavefronts[1].ordered_node_ids,
        vec![
            "heavy_synth".to_string(),
            "mid_pad".to_string(),
            "light_perc".to_string()
        ]
    );
    assert_eq!(plan.critical_path_us, 410);
    assert_eq!(
        plan.critical_path_nodes,
        vec![
            "src".to_string(),
            "heavy_synth".to_string(),
            "master".to_string()
        ]
    );

    if let Some(heavy_metrics) = plan.node_metrics.get("heavy_synth") {
        assert!(heavy_metrics.is_critical);
        assert_eq!(heavy_metrics.slack_us, 0);
        assert_eq!(heavy_metrics.critical_tail_us, 360);
    } else {
        assert!(false, "缺少 heavy_synth 时序指标");
    }

    if let Some(light_metrics) = plan.node_metrics.get("light_perc") {
        assert!(!light_metrics.is_critical);
        assert_eq!(light_metrics.slack_us, 200);
    } else {
        assert!(false, "缺少 light_perc 时序指标");
    }

    assert_eq!(plan.makespan_us, 500);
    assert!(plan.barrier_audit.cross_worker_handoff_edges > 0);
    assert!(plan.barrier_audit.necessary_barrier_count >= 1);
}

#[test]
fn critical_path_list_scheduling_beats_strict_wavefront_barriers() {
    let spec = AudioGraphSpec {
        graph_id: "asymmetric_list_sched".to_string(),
        nodes: vec![
            make_node("a_heavy", AudioNodeKind::TrackDsp, 400),
            make_node("b_fast_1", AudioNodeKind::TrackDsp, 100),
            make_node("b_fast_2", AudioNodeKind::TrackDsp, 100),
            make_node("b_fast_3", AudioNodeKind::SidechainTap, 100),
            make_node("mix", AudioNodeKind::MasterBus, 50),
        ],
        edges: vec![
            make_edge("b_fast_1", "b_fast_2", SignalEdgeKind::MainAudio),
            make_edge("b_fast_2", "b_fast_3", SignalEdgeKind::Sidechain),
            make_edge("a_heavy", "mix", SignalEdgeKind::MainAudio),
            make_edge("b_fast_3", "mix", SignalEdgeKind::ControlModulation),
        ],
    };

    let barrier_plan = match build_wavefront_schedule(
        &spec,
        &default_config(2, SchedulingPolicy::WavefrontBarriered),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "波前调度失败：{}", err);
            return;
        }
    };

    let list_plan = match build_wavefront_schedule(
        &spec,
        &default_config(2, SchedulingPolicy::CriticalPathListScheduling),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "列表调度失败：{}", err);
            return;
        }
    };

    assert_eq!(barrier_plan.makespan_us, 650);
    assert_eq!(list_plan.makespan_us, 450);
    assert!(list_plan.makespan_us < barrier_plan.makespan_us);
    assert_eq!(list_plan.critical_path_us, 450);
    assert!(list_plan.parallel_efficiency_bps > barrier_plan.parallel_efficiency_bps);
}

#[test]
fn bypassed_node_shifts_critical_path_deterministically() {
    let mut heavy_bypassed = make_node("heavy_fx", AudioNodeKind::TrackDsp, 500);
    heavy_bypassed.bypassed = true;
    heavy_bypassed.bypass_cost_us = Some(10);

    let mut default_bypass = make_node("zero_bypass", AudioNodeKind::TrackDsp, 200);
    default_bypass.bypassed = true;
    default_bypass.bypass_cost_us = None;

    let spec = AudioGraphSpec {
        graph_id: "bypass_shift".to_string(),
        nodes: vec![
            heavy_bypassed,
            default_bypass,
            make_node("active_fx", AudioNodeKind::TrackDsp, 180),
            make_node("out", AudioNodeKind::MasterBus, 40),
        ],
        edges: vec![
            make_edge("heavy_fx", "out", SignalEdgeKind::MainAudio),
            make_edge("zero_bypass", "out", SignalEdgeKind::MainAudio),
            make_edge("active_fx", "out", SignalEdgeKind::MainAudio),
        ],
    };

    let plan = match build_wavefront_schedule(
        &spec,
        &default_config(2, SchedulingPolicy::WavefrontBarriered),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "旁路切换调度失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.critical_path_us, 220);
    assert_eq!(
        plan.critical_path_nodes,
        vec!["active_fx".to_string(), "out".to_string()]
    );
    if let Some(m) = plan.node_metrics.get("zero_bypass") {
        assert_eq!(m.effective_cost_us, 0);
    } else {
        assert!(false, "缺少 zero_bypass 指标");
    }
}

#[test]
fn detects_cycle_and_returns_chinese_diagnostic() {
    let spec = AudioGraphSpec {
        graph_id: "cyclic_graph".to_string(),
        nodes: vec![
            make_node("in_0", AudioNodeKind::InputBus, 20),
            make_node("bus_a", AudioNodeKind::SendBus, 50),
            make_node("bus_b", AudioNodeKind::SendBus, 60),
            make_node("bus_c", AudioNodeKind::SendBus, 70),
        ],
        edges: vec![
            make_edge("in_0", "bus_a", SignalEdgeKind::MainAudio),
            make_edge("bus_a", "bus_b", SignalEdgeKind::AuxSend),
            make_edge("bus_b", "bus_c", SignalEdgeKind::AuxSend),
            make_edge("bus_c", "bus_a", SignalEdgeKind::Sidechain),
        ],
    };

    let result = build_wavefront_schedule(
        &spec,
        &default_config(2, SchedulingPolicy::WavefrontBarriered),
    );
    match result {
        Err(WavefrontScheduleError::CycleDetected { cycle_nodes }) => {
            assert_eq!(
                cycle_nodes,
                vec![
                    "bus_a".to_string(),
                    "bus_b".to_string(),
                    "bus_c".to_string(),
                    "bus_a".to_string()
                ]
            );
            let msg = format!("{}", WavefrontScheduleError::CycleDetected { cycle_nodes });
            assert!(msg.contains("有向环路"));
        }
        other => {
            assert!(false, "预期返回环路错误，实际为：{:?}", other);
        }
    }
}

#[test]
fn rejects_invalid_specs_and_configs_with_chinese_errors() {
    let base_node = make_node("n1", AudioNodeKind::TrackDsp, 50);
    let valid_cfg = default_config(2, SchedulingPolicy::WavefrontBarriered);

    let empty_id = AudioGraphSpec {
        graph_id: "   ".to_string(),
        nodes: vec![base_node.clone()],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&empty_id, &valid_cfg),
        Err(WavefrontScheduleError::EmptyGraphId)
    );

    let empty_graph = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&empty_graph, &valid_cfg),
        Err(WavefrontScheduleError::EmptyGraph)
    );

    let mut zero_workers = valid_cfg.clone();
    zero_workers.worker_count = 0;
    let single = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![base_node.clone()],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&single, &zero_workers),
        Err(WavefrontScheduleError::InvalidWorkerCount)
    );

    let mut zero_budget = valid_cfg.clone();
    zero_budget.audio_buffer_budget_us = 0;
    assert_eq!(
        build_wavefront_schedule(&single, &zero_budget),
        Err(WavefrontScheduleError::InvalidRealtimeBudget)
    );

    let empty_node_id = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![make_node("", AudioNodeKind::TrackDsp, 10)],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&empty_node_id, &valid_cfg),
        Err(WavefrontScheduleError::EmptyNodeId)
    );

    let dup_node = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![base_node.clone(), base_node.clone()],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&dup_node, &valid_cfg),
        Err(WavefrontScheduleError::DuplicateNodeId {
            node_id: "n1".to_string()
        })
    );

    let mut zero_ch = base_node.clone();
    zero_ch.channel_width = 0;
    let zero_ch_spec = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![zero_ch],
        edges: vec![],
    };
    assert_eq!(
        build_wavefront_schedule(&zero_ch_spec, &valid_cfg),
        Err(WavefrontScheduleError::ZeroChannelWidth {
            node_id: "n1".to_string()
        })
    );

    let self_loop = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![base_node.clone()],
        edges: vec![make_edge("n1", "n1", SignalEdgeKind::MainAudio)],
    };
    assert_eq!(
        build_wavefront_schedule(&self_loop, &valid_cfg),
        Err(WavefrontScheduleError::SelfLoopDetected {
            node_id: "n1".to_string()
        })
    );

    let missing_ep = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![base_node.clone()],
        edges: vec![make_edge("n1", "ghost", SignalEdgeKind::MainAudio)],
    };
    assert_eq!(
        build_wavefront_schedule(&missing_ep, &valid_cfg),
        Err(WavefrontScheduleError::MissingEdgeEndpoint {
            from_node_id: "n1".to_string(),
            to_node_id: "ghost".to_string(),
            missing_node_id: "ghost".to_string()
        })
    );

    let dup_edge = AudioGraphSpec {
        graph_id: "g".to_string(),
        nodes: vec![base_node, make_node("n2", AudioNodeKind::MasterBus, 30)],
        edges: vec![
            make_edge("n1", "n2", SignalEdgeKind::MainAudio),
            make_edge("n1", "n2", SignalEdgeKind::AuxSend),
        ],
    };
    assert_eq!(
        build_wavefront_schedule(&dup_edge, &valid_cfg),
        Err(WavefrontScheduleError::DuplicateEdge {
            from_node_id: "n1".to_string(),
            to_node_id: "n2".to_string()
        })
    );

    let err_texts = vec![
        format!("{}", WavefrontScheduleError::EmptyGraphId),
        format!("{}", WavefrontScheduleError::EmptyGraph),
        format!("{}", WavefrontScheduleError::InvalidWorkerCount),
        format!("{}", WavefrontScheduleError::InvalidRealtimeBudget),
        format!("{}", WavefrontScheduleError::EmptyNodeId),
        format!(
            "{}",
            WavefrontScheduleError::DuplicateNodeId {
                node_id: "n1".to_string()
            }
        ),
        format!(
            "{}",
            WavefrontScheduleError::ZeroChannelWidth {
                node_id: "n1".to_string()
            }
        ),
        format!(
            "{}",
            WavefrontScheduleError::MissingEdgeEndpoint {
                from_node_id: "a".to_string(),
                to_node_id: "b".to_string(),
                missing_node_id: "b".to_string()
            }
        ),
        format!(
            "{}",
            WavefrontScheduleError::SelfLoopDetected {
                node_id: "a".to_string()
            }
        ),
        format!(
            "{}",
            WavefrontScheduleError::DuplicateEdge {
                from_node_id: "a".to_string(),
                to_node_id: "b".to_string()
            }
        ),
    ];
    for text in err_texts {
        assert!(!text.is_empty());
    }
}

#[test]
fn detects_realtime_budget_overrun_and_labels_are_chinese() {
    let spec = AudioGraphSpec {
        graph_id: "overloaded_session".to_string(),
        nodes: vec![
            make_node("synth_a", AudioNodeKind::TrackDsp, 900),
            make_node("synth_b", AudioNodeKind::TrackDsp, 850),
            make_node("master_lim", AudioNodeKind::MasterBus, 400),
        ],
        edges: vec![
            make_edge("synth_a", "master_lim", SignalEdgeKind::MainAudio),
            make_edge("synth_b", "master_lim", SignalEdgeKind::MainAudio),
        ],
    };

    let config = SchedulerConfig {
        worker_count: 2,
        audio_buffer_budget_us: 1_000,
        barrier_sync_cost_us: 20,
        cross_worker_handoff_cost_us: 5,
        policy: SchedulingPolicy::WavefrontBarriered,
        max_imbalance_warning_bps: 1_000,
    };

    let plan = match build_wavefront_schedule(&spec, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预算超限测试意外失败：{}", err);
            return;
        }
    };

    assert!(plan.exceeds_realtime_budget);
    assert_eq!(
        plan.barrier_audit.verdict,
        BarrierAuditVerdict::BudgetExceeded
    );
    assert!(plan.diagnostics.iter().any(
        |d| d.severity == DiagnosticSeverity::Critical && d.code == "ARCH_W53_BUDGET_OVERFLOW"
    ));

    assert_eq!(AudioNodeKind::InputBus.label_zh(), "输入总线");
    assert_eq!(AudioNodeKind::TrackDsp.label_zh(), "音轨处理节点");
    assert_eq!(AudioNodeKind::SendBus.label_zh(), "发送总线");
    assert_eq!(AudioNodeKind::SidechainTap.label_zh(), "侧链分接节点");
    assert_eq!(AudioNodeKind::MasterBus.label_zh(), "主控总线");
    assert_eq!(AudioNodeKind::HardwareOut.label_zh(), "硬件输出");

    assert_eq!(SignalEdgeKind::MainAudio.label_zh(), "主音频信号");
    assert_eq!(SignalEdgeKind::Sidechain.label_zh(), "侧链触发信号");
    assert_eq!(SignalEdgeKind::AuxSend.label_zh(), "辅助发送信号");
    assert_eq!(SignalEdgeKind::ControlModulation.label_zh(), "控制调制信号");

    assert_eq!(
        SchedulingPolicy::WavefrontBarriered.label_zh(),
        "波前屏障严格同步调度"
    );
    assert_eq!(
        SchedulingPolicy::CriticalPathListScheduling.label_zh(),
        "关键路径优先列表调度"
    );

    assert_eq!(DiagnosticSeverity::Info.label_zh(), "提示");
    assert_eq!(DiagnosticSeverity::Warning.label_zh(), "警告");
    assert_eq!(DiagnosticSeverity::Critical.label_zh(), "严重");

    assert_eq!(
        BarrierAuditVerdict::Optimal.label_zh(),
        "同步屏障与负载均衡达到最优"
    );
    assert_eq!(
        BarrierAuditVerdict::CriticalPathDominated.label_zh(),
        "关键路径主导耗时且并行度受限"
    );
}

#[test]
fn schedule_is_deterministic_regardless_of_input_order() {
    let nodes_a = vec![
        make_node("t1", AudioNodeKind::TrackDsp, 220),
        make_node("t2", AudioNodeKind::TrackDsp, 180),
        make_node("t3", AudioNodeKind::TrackDsp, 180),
        make_node("t4", AudioNodeKind::TrackDsp, 140),
        make_node("bus", AudioNodeKind::MasterBus, 100),
    ];
    let edges_a = vec![
        make_edge("t1", "bus", SignalEdgeKind::MainAudio),
        make_edge("t2", "bus", SignalEdgeKind::MainAudio),
        make_edge("t3", "bus", SignalEdgeKind::MainAudio),
        make_edge("t4", "bus", SignalEdgeKind::MainAudio),
    ];

    let mut nodes_b = nodes_a.clone();
    nodes_b.reverse();
    let mut edges_b = edges_a.clone();
    edges_b.reverse();

    let spec_a = AudioGraphSpec {
        graph_id: "det_check".to_string(),
        nodes: nodes_a,
        edges: edges_a,
    };
    let spec_b = AudioGraphSpec {
        graph_id: "det_check".to_string(),
        nodes: nodes_b,
        edges: edges_b,
    };

    let cfg = default_config(2, SchedulingPolicy::WavefrontBarriered);
    let plan_a = match build_wavefront_schedule(&spec_a, &cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "plan_a 失败：{}", err);
            return;
        }
    };
    let plan_b = match build_wavefront_schedule(&spec_b, &cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "plan_b 失败：{}", err);
            return;
        }
    };

    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.barrier_audit.verdict, BarrierAuditVerdict::Optimal);
    assert!(
        plan_a
            .diagnostics
            .iter()
            .any(|d| d.code == "ARCH_W53_SCHEDULE_HEALTHY")
    );
}
