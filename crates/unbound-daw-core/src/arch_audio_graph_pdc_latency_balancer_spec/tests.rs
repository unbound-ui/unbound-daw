use super::{
    AudioEdgeId, AudioEdgeKind, AudioEdgeSpec, AudioGraphSpec, AudioNodeId, AudioNodeKind,
    AudioNodeSpec, BufferAllocationStrategy, BypassLatencyPolicy, PdcError, PdcPlannerConfig,
    PhaseIssueKind, SmoothTransitionConfig, TransitionStrategy, collect_critical_latency_path,
    compute_pdc_balance_plan, detect_cycle_and_topological_sort, plan_dynamic_latency_rebalance,
    verify_phase_alignment,
};

fn build_multi_bus_diamond_graph() -> Result<AudioGraphSpec, PdcError> {
    let mut g = AudioGraphSpec::new();
    g.add_node(AudioNodeSpec::new(
        AudioNodeId(1),
        "鼓组轨",
        AudioNodeKind::Track,
        64,
    ))?;
    g.add_node(AudioNodeSpec::new(
        AudioNodeId(2),
        "人声轨",
        AudioNodeKind::Track,
        32,
    ))?;
    g.add_node(AudioNodeSpec::new(
        AudioNodeId(3),
        "线性相位均衡总线",
        AudioNodeKind::GroupBus,
        512,
    ))?;
    g.add_node(AudioNodeSpec::new(
        AudioNodeId(4),
        "卷积混响辅助总线",
        AudioNodeKind::AuxBus,
        1024,
    ))?;
    g.add_node(AudioNodeSpec::new(
        AudioNodeId(5),
        "母带总线",
        AudioNodeKind::MasterBus,
        128,
    ))?;

    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(10),
        AudioNodeId(1),
        AudioNodeId(3),
        AudioEdgeKind::MainSignal,
    ))?;
    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(11),
        AudioNodeId(1),
        AudioNodeId(4),
        AudioEdgeKind::SendBus,
    ))?;
    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(12),
        AudioNodeId(2),
        AudioNodeId(3),
        AudioEdgeKind::MainSignal,
    ))?;
    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(13),
        AudioNodeId(2),
        AudioNodeId(5),
        AudioEdgeKind::BypassDry,
    ))?;
    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(14),
        AudioNodeId(3),
        AudioNodeId(5),
        AudioEdgeKind::MainSignal,
    ))?;
    g.add_edge(AudioEdgeSpec::new(
        AudioEdgeId(15),
        AudioNodeId(4),
        AudioNodeId(5),
        AudioEdgeKind::SendBus,
    ))?;
    Ok(g)
}

#[test]
fn test_multi_bus_max_latency_propagation_and_critical_path() {
    let g = match build_multi_bus_diamond_graph() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构图失败: {}", e);
            return;
        }
    };

    let cfg = PdcPlannerConfig::default();
    let plan = match compute_pdc_balance_plan(&g, &cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "延迟补偿计算失败: {}", e);
            return;
        }
    };

    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(1))
            .map(|n| n.output_latency),
        Some(64)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(2))
            .map(|n| n.output_latency),
        Some(32)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(3))
            .map(|n| n.arrival_latency),
        Some(64)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(3))
            .map(|n| n.output_latency),
        Some(576)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(4))
            .map(|n| n.arrival_latency),
        Some(64)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(4))
            .map(|n| n.output_latency),
        Some(1088)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(5))
            .map(|n| n.arrival_latency),
        Some(1088)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(5))
            .map(|n| n.output_latency),
        Some(1216)
    );
    assert_eq!(plan.graph_total_latency, 1216);
    assert_eq!(plan.sink_nodes, vec![AudioNodeId(5)]);

    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(12))
            .map(|e| e.required_delay_samples),
        Some(32)
    );
    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(13))
            .map(|e| e.required_delay_samples),
        Some(1056)
    );
    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(14))
            .map(|e| e.required_delay_samples),
        Some(512)
    );
    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(15))
            .map(|e| e.required_delay_samples),
        Some(0)
    );

    let crit = match collect_critical_latency_path(&g, &plan, AudioNodeId(5)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "关键路径提取失败: {}", e);
            return;
        }
    };
    assert_eq!(crit, vec![AudioNodeId(1), AudioNodeId(4), AudioNodeId(5)]);
}

#[test]
fn test_shared_multi_tap_and_hoisted_buffer_minimization() {
    let g = match build_multi_bus_diamond_graph() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构图失败: {}", e);
            return;
        }
    };

    let independent_cfg = PdcPlannerConfig {
        allocation_strategy: BufferAllocationStrategy::PerEdgeIndependent,
        channel_count: 2,
        bytes_per_sample: 4,
        ..PdcPlannerConfig::default()
    };
    let shared_cfg = PdcPlannerConfig {
        allocation_strategy: BufferAllocationStrategy::SharedSourceMultiTap,
        channel_count: 2,
        bytes_per_sample: 4,
        ..PdcPlannerConfig::default()
    };
    let hoisted_cfg = PdcPlannerConfig {
        allocation_strategy: BufferAllocationStrategy::HoistedCommonPrefix,
        channel_count: 2,
        bytes_per_sample: 4,
        ..PdcPlannerConfig::default()
    };

    let plan_ind = match compute_pdc_balance_plan(&g, &independent_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "独立缓冲方案失败: {}", e);
            return;
        }
    };
    let plan_shared = match compute_pdc_balance_plan(&g, &shared_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "共享多抽头方案失败: {}", e);
            return;
        }
    };
    let plan_hoisted = match compute_pdc_balance_plan(&g, &hoisted_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "公共前缀上提方案失败: {}", e);
            return;
        }
    };

    assert_eq!(plan_ind.summary.naive_total_delay_samples, 1600);
    assert_eq!(plan_ind.summary.optimized_total_buffer_samples, 1600);
    assert_eq!(plan_ind.summary.saved_delay_samples, 0);
    assert_eq!(plan_ind.summary.active_buffer_count, 3);

    assert_eq!(plan_shared.summary.naive_total_delay_samples, 1600);
    assert_eq!(plan_shared.summary.optimized_total_buffer_samples, 1568);
    assert_eq!(plan_shared.summary.saved_delay_samples, 32);
    assert_eq!(plan_shared.summary.active_buffer_count, 2);
    assert_eq!(plan_shared.summary.total_memory_bytes, 1568 * 8);

    assert_eq!(
        plan_hoisted
            .node_latencies
            .get(&AudioNodeId(2))
            .map(|n| n.hoisted_output_delay),
        Some(32)
    );
    assert_eq!(
        plan_hoisted
            .edge_assignments
            .get(&AudioEdgeId(12))
            .map(|e| e.residual_tap_delay_samples),
        Some(0)
    );
    assert_eq!(
        plan_hoisted
            .edge_assignments
            .get(&AudioEdgeId(13))
            .map(|e| e.residual_tap_delay_samples),
        Some(1024)
    );
    assert_eq!(plan_hoisted.summary.saved_delay_samples, 32);

    let report_hoisted =
        match verify_phase_alignment(&g, &plan_hoisted, BypassLatencyPolicy::ZeroWhenBypassed, 0) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "相位校验失败: {}", e);
                return;
            }
        };
    assert!(report_hoisted.aligned);
    assert_eq!(report_hoisted.max_observed_skew_samples, 0);
}

#[test]
fn test_bypass_and_sidechain_phase_alignment_verification() {
    let mut g = AudioGraphSpec::new();
    let setup = (|| -> Result<(), PdcError> {
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(1),
            "贝斯主轨",
            AudioNodeKind::Track,
            20,
        ))?;
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(2),
            "底鼓侧链源",
            AudioNodeKind::SidechainTap,
            150,
        ))?;
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(3),
            "前瞻插件槽",
            AudioNodeKind::PluginSlot,
            300,
        ))?;
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(4),
            "侧链压缩母线",
            AudioNodeKind::MasterBus,
            64,
        ))?;
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(5),
            "硬件监听输出",
            AudioNodeKind::HardwareOut,
            0,
        ))?;

        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(1),
            AudioNodeId(1),
            AudioNodeId(3),
            AudioEdgeKind::MainSignal,
        ))?;
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(2),
            AudioNodeId(3),
            AudioNodeId(4),
            AudioEdgeKind::MainSignal,
        ))?;
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(3),
            AudioNodeId(1),
            AudioNodeId(4),
            AudioEdgeKind::BypassDry,
        ))?;
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(4),
            AudioNodeId(2),
            AudioNodeId(4),
            AudioEdgeKind::SidechainKey,
        ))?;
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(5),
            AudioNodeId(2),
            AudioNodeId(5),
            AudioEdgeKind::SendBus,
        ))?;
        Ok(())
    })();

    assert!(setup.is_ok());

    let cfg = PdcPlannerConfig {
        align_sinks_to_max_latency: true,
        ..PdcPlannerConfig::default()
    };
    let plan = match compute_pdc_balance_plan(&g, &cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "方案计算失败: {}", e);
            return;
        }
    };

    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(3))
            .map(|e| e.required_delay_samples),
        Some(300)
    );
    assert_eq!(
        plan.edge_assignments
            .get(&AudioEdgeId(4))
            .map(|e| e.required_delay_samples),
        Some(170)
    );
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(5))
            .map(|n| n.sink_tail_compensation),
        Some(234)
    );

    let report_ok = match verify_phase_alignment(&g, &plan, cfg.bypass_policy, 0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "对齐校验异常: {}", e);
            return;
        }
    };
    assert!(report_ok.aligned);
    assert_eq!(report_ok.checked_convergence_nodes, 1);
    assert_eq!(report_ok.checked_bypass_edges, 1);
    assert_eq!(report_ok.checked_sidechain_edges, 1);

    let mut tampered_plan = plan.clone();
    if let Some(dry) = tampered_plan.edge_assignments.get_mut(&AudioEdgeId(3)) {
        dry.residual_tap_delay_samples = 100;
    }
    if let Some(sc) = tampered_plan.edge_assignments.get_mut(&AudioEdgeId(4)) {
        sc.residual_tap_delay_samples = 120;
    }

    let report_bad = match verify_phase_alignment(&g, &tampered_plan, cfg.bypass_policy, 0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "偏移校验异常: {}", e);
            return;
        }
    };
    assert!(!report_bad.aligned);
    assert_eq!(report_bad.max_observed_skew_samples, 200);
    assert!(
        report_bad
            .issues
            .iter()
            .any(|i| i.kind == PhaseIssueKind::BypassDrySkew && i.skew_samples == 200)
    );
    assert!(
        report_bad
            .issues
            .iter()
            .any(|i| i.kind == PhaseIssueKind::SidechainKeySkew && i.skew_samples == 50)
    );
}

#[test]
fn test_bypass_policy_switch_and_dynamic_rebalance_smooth_transition() {
    let mut g = match build_multi_bus_diamond_graph() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构图失败: {}", e);
            return;
        }
    };

    let planner_cfg = PdcPlannerConfig {
        bypass_policy: BypassLatencyPolicy::ZeroWhenBypassed,
        allocation_strategy: BufferAllocationStrategy::SharedSourceMultiTap,
        buffer_headroom_samples: 256,
        ..PdcPlannerConfig::default()
    };

    let initial_plan = match compute_pdc_balance_plan(&g, &planner_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始规划失败: {}", e);
            return;
        }
    };

    assert!(g.set_node_latency(AudioNodeId(4), 1200).is_ok());
    let transition_cfg = SmoothTransitionConfig {
        strategy: TransitionStrategy::EqualPowerCrossfade,
        crossfade_samples: 512,
        block_size_samples: 128,
        max_slew_samples_per_block: 64,
    };

    let trans =
        match plan_dynamic_latency_rebalance(&initial_plan, &g, &planner_cfg, &transition_cfg) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "动态平滑重算失败: {}", e);
                return;
            }
        };

    assert_eq!(trans.previous_total_latency, 1216);
    assert_eq!(trans.target_total_latency, 1392);
    assert_eq!(trans.global_latency_delta, 176);
    assert!(trans.glitch_free_in_place);
    assert_eq!(trans.total_transition_blocks, 4);
    assert_eq!(trans.transition_blocks.len(), 4);
    assert!(trans.transition_blocks[0].dual_tap_active);
    assert!(!trans.transition_blocks[3].dual_tap_active);
    assert_eq!(trans.transition_blocks[3].new_tap_gain_bps, 10_000);
    assert_eq!(trans.transition_blocks[3].old_tap_gain_bps, 0);

    assert!(g.set_node_bypass(AudioNodeId(4), true).is_ok());
    let step_cfg = SmoothTransitionConfig {
        strategy: TransitionStrategy::BlockQuantizedStep,
        crossfade_samples: 0,
        block_size_samples: 128,
        max_slew_samples_per_block: 256,
    };
    let bypass_trans =
        match plan_dynamic_latency_rebalance(&trans.target_plan, &g, &planner_cfg, &step_cfg) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "旁路重算失败: {}", e);
                return;
            }
        };
    assert_eq!(bypass_trans.target_total_latency, 704);
    assert!(bypass_trans.global_latency_delta < 0);
    assert!(bypass_trans.total_transition_blocks >= 3);

    let preserve_cfg = PdcPlannerConfig {
        bypass_policy: BypassLatencyPolicy::PreserveWhenBypassed,
        ..planner_cfg
    };
    let preserve_plan = match compute_pdc_balance_plan(&g, &preserve_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "保留延迟旁路策略失败: {}", e);
            return;
        }
    };
    assert_eq!(preserve_plan.graph_total_latency, 1392);

    let linear_cfg = SmoothTransitionConfig {
        strategy: TransitionStrategy::LinearCrossfade,
        crossfade_samples: 256,
        block_size_samples: 128,
        max_slew_samples_per_block: 64,
    };
    let linear_trans = match plan_dynamic_latency_rebalance(
        &initial_plan,
        &g,
        &PdcPlannerConfig::default(),
        &linear_cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "线性交叉淡变失败: {}", e);
            return;
        }
    };
    assert_eq!(linear_trans.total_transition_blocks, 2);
    assert_eq!(linear_trans.transition_blocks[0].old_tap_gain_bps, 5000);
    assert_eq!(linear_trans.transition_blocks[0].new_tap_gain_bps, 5000);
}

#[test]
fn test_cycle_detection_rejects_self_loop_and_multi_hop_feedback() {
    let mut self_loop = AudioGraphSpec::new();
    assert!(
        self_loop
            .add_node(AudioNodeSpec::new(
                AudioNodeId(1),
                "自环节点",
                AudioNodeKind::AuxBus,
                10,
            ))
            .is_ok()
    );
    assert!(
        self_loop
            .add_edge(AudioEdgeSpec::new(
                AudioEdgeId(1),
                AudioNodeId(1),
                AudioNodeId(1),
                AudioEdgeKind::SendBus,
            ))
            .is_ok()
    );

    match detect_cycle_and_topological_sort(&self_loop) {
        Err(PdcError::CycleDetected { cycle_nodes }) => {
            assert_eq!(cycle_nodes, vec![AudioNodeId(1), AudioNodeId(1)]);
        }
        other => {
            assert!(false, "预期检测自环，实际返回: {:?}", other);
        }
    }

    let mut feedback = AudioGraphSpec::new();
    assert!(
        feedback
            .add_node(AudioNodeSpec::new(
                AudioNodeId(1),
                "总线甲",
                AudioNodeKind::AuxBus,
                16,
            ))
            .is_ok()
    );
    assert!(
        feedback
            .add_node(AudioNodeSpec::new(
                AudioNodeId(2),
                "总线乙",
                AudioNodeKind::AuxBus,
                32,
            ))
            .is_ok()
    );
    assert!(
        feedback
            .add_node(AudioNodeSpec::new(
                AudioNodeId(3),
                "总线丙",
                AudioNodeKind::AuxBus,
                64,
            ))
            .is_ok()
    );
    assert!(
        feedback
            .add_edge(AudioEdgeSpec::new(
                AudioEdgeId(1),
                AudioNodeId(1),
                AudioNodeId(2),
                AudioEdgeKind::SendBus,
            ))
            .is_ok()
    );
    assert!(
        feedback
            .add_edge(AudioEdgeSpec::new(
                AudioEdgeId(2),
                AudioNodeId(2),
                AudioNodeId(3),
                AudioEdgeKind::SendBus,
            ))
            .is_ok()
    );
    assert!(
        feedback
            .add_edge(AudioEdgeSpec::new(
                AudioEdgeId(3),
                AudioNodeId(3),
                AudioNodeId(1),
                AudioEdgeKind::SendBus,
            ))
            .is_ok()
    );

    match compute_pdc_balance_plan(&feedback, &PdcPlannerConfig::default()) {
        Err(err @ PdcError::CycleDetected { .. }) => {
            let text = err.to_string();
            assert!(text.contains("环路"));
            if let PdcError::CycleDetected { cycle_nodes } = err {
                assert_eq!(
                    cycle_nodes,
                    vec![
                        AudioNodeId(1),
                        AudioNodeId(2),
                        AudioNodeId(3),
                        AudioNodeId(1)
                    ]
                );
            }
        }
        other => {
            assert!(false, "预期拒绝多跳反馈环路，实际返回: {:?}", other);
        }
    }

    assert!(feedback.set_edge_enabled(AudioEdgeId(3), false).is_ok());
    let acyclic_plan = compute_pdc_balance_plan(&feedback, &PdcPlannerConfig::default());
    assert!(acyclic_plan.is_ok());
}

#[test]
fn test_error_handling_overflow_and_invalid_inputs() {
    let empty = AudioGraphSpec::new();
    match compute_pdc_balance_plan(&empty, &PdcPlannerConfig::default()) {
        Err(err @ PdcError::EmptyGraph) => {
            assert!(err.to_string().contains("音频图为空"));
        }
        other => {
            assert!(false, "预期空图报错，实际返回: {:?}", other);
        }
    }

    let mut g = AudioGraphSpec::new();
    assert!(
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(1),
            "源节点",
            AudioNodeKind::Track,
            u64::MAX - 5,
        ))
        .is_ok()
    );
    assert!(matches!(
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(1),
            "重复节点",
            AudioNodeKind::Track,
            0,
        )),
        Err(PdcError::DuplicateNode(AudioNodeId(1)))
    ));
    assert!(
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(2),
            "溢出节点",
            AudioNodeKind::MasterBus,
            10,
        ))
        .is_ok()
    );
    assert!(matches!(
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(99),
            AudioNodeId(1),
            AudioNodeId(999),
            AudioEdgeKind::MainSignal,
        )),
        Err(PdcError::UnknownNode(AudioNodeId(999)))
    ));
    assert!(
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(1),
            AudioNodeId(1),
            AudioNodeId(2),
            AudioEdgeKind::MainSignal,
        ))
        .is_ok()
    );
    assert!(matches!(
        g.add_edge(AudioEdgeSpec::new(
            AudioEdgeId(1),
            AudioNodeId(1),
            AudioNodeId(2),
            AudioEdgeKind::MainSignal,
        )),
        Err(PdcError::DuplicateEdge(AudioEdgeId(1)))
    ));

    match compute_pdc_balance_plan(&g, &PdcPlannerConfig::default()) {
        Err(
            err @ PdcError::LatencyOverflow {
                node_id: AudioNodeId(2),
            },
        ) => {
            assert!(err.to_string().contains("溢出"));
        }
        other => {
            assert!(false, "预期延迟溢出错误，实际返回: {:?}", other);
        }
    }

    let bad_cfg = PdcPlannerConfig {
        channel_count: 0,
        ..PdcPlannerConfig::default()
    };
    assert!(matches!(
        compute_pdc_balance_plan(&g, &bad_cfg),
        Err(PdcError::InvalidConfig(_))
    ));

    let bad_trans_cfg = SmoothTransitionConfig {
        strategy: TransitionStrategy::BlockQuantizedStep,
        max_slew_samples_per_block: 0,
        ..SmoothTransitionConfig::default()
    };
    assert!(matches!(
        bad_trans_cfg.validate(),
        Err(PdcError::InvalidTransitionConfig(_))
    ));
}

#[test]
fn test_headroom_exceeded_triggers_background_reallocation_and_noop_rebalance() {
    let mut g = match build_multi_bus_diamond_graph() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构图失败: {}", e);
            return;
        }
    };

    let cfg = PdcPlannerConfig {
        buffer_headroom_samples: 64,
        ..PdcPlannerConfig::default()
    };
    let plan = match compute_pdc_balance_plan(&g, &cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始规划失败: {}", e);
            return;
        }
    };

    let noop =
        match plan_dynamic_latency_rebalance(&plan, &g, &cfg, &SmoothTransitionConfig::default()) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "无变化重算失败: {}", e);
                return;
            }
        };
    assert_eq!(noop.global_latency_delta, 0);
    assert!(noop.edge_deltas.is_empty());
    assert!(noop.buffer_resizes.is_empty());
    assert_eq!(noop.total_transition_blocks, 0);
    assert!(noop.glitch_free_in_place);

    assert!(g.set_node_latency(AudioNodeId(4), 2048).is_ok());
    let realloc =
        match plan_dynamic_latency_rebalance(&plan, &g, &cfg, &SmoothTransitionConfig::default()) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "扩容重算失败: {}", e);
                return;
            }
        };
    assert!(!realloc.glitch_free_in_place);
    assert!(
        realloc
            .buffer_resizes
            .iter()
            .any(|r| r.needs_background_reallocation)
    );
}

#[test]
fn test_phase_alignment_detects_missing_and_unknown_plan_edges() {
    let g = match build_multi_bus_diamond_graph() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构图失败: {}", e);
            return;
        }
    };
    let cfg = PdcPlannerConfig::default();
    let mut plan = match compute_pdc_balance_plan(&g, &cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始规划失败: {}", e);
            return;
        }
    };

    plan.edge_assignments.remove(&AudioEdgeId(14));
    plan.edge_assignments.insert(
        AudioEdgeId(999),
        super::EdgeDelayAssignment {
            edge_id: AudioEdgeId(999),
            from: AudioNodeId(1),
            to: AudioNodeId(5),
            kind: AudioEdgeKind::SendBus,
            required_delay_samples: 12,
            residual_tap_delay_samples: 12,
            buffer_group_source: Some(AudioNodeId(1)),
        },
    );

    let report = match verify_phase_alignment(&g, &plan, cfg.bypass_policy, 0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "相位校验异常: {}", e);
            return;
        }
    };
    assert!(!report.aligned);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PhaseIssueKind::MissingEdgePlan)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PhaseIssueKind::UnknownPlanEdge)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PhaseIssueKind::MultiBusConvergenceSkew)
    );
}

#[test]
fn test_multi_sink_alignment_toggle_and_all_error_display_chinese() {
    let mut g = AudioGraphSpec::new();
    assert!(
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(1),
            "主输出",
            AudioNodeKind::MasterBus,
            256,
        ))
        .is_ok()
    );
    assert!(
        g.add_node(AudioNodeSpec::new(
            AudioNodeId(2),
            "辅助监听输出",
            AudioNodeKind::HardwareOut,
            64,
        ))
        .is_ok()
    );

    let no_align_cfg = PdcPlannerConfig {
        align_sinks_to_max_latency: false,
        ..PdcPlannerConfig::default()
    };
    let plan = match compute_pdc_balance_plan(&g, &no_align_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "双汇点规划失败: {}", e);
            return;
        }
    };
    assert_eq!(
        plan.node_latencies
            .get(&AudioNodeId(2))
            .map(|n| n.sink_tail_compensation),
        Some(0)
    );

    let errors = [
        PdcError::EmptyGraph,
        PdcError::DuplicateNode(AudioNodeId(1)),
        PdcError::DuplicateEdge(AudioEdgeId(2)),
        PdcError::UnknownNode(AudioNodeId(3)),
        PdcError::InvalidConfig("配置非法".to_string()),
        PdcError::InvalidTransitionConfig("过渡非法".to_string()),
        PdcError::LatencyOverflow {
            node_id: AudioNodeId(4),
        },
        PdcError::CycleDetected {
            cycle_nodes: vec![AudioNodeId(1), AudioNodeId(1)],
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
