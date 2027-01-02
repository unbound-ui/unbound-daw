use super::{
    DspNodeRole, DspNodeSpec, DspRouteEdge, DspRoutingGraph, FeedbackScheduleConfig,
    FeedbackScheduleError, RouteEdgeKind,
};

fn make_node(
    node_id: u32,
    label: &str,
    role: DspNodeRole,
    intrinsic_latency_samples: u32,
    is_bypassed: bool,
) -> DspNodeSpec {
    DspNodeSpec {
        node_id,
        label: String::from(label),
        role,
        intrinsic_latency_samples,
        is_bypassed,
    }
}

fn make_edge(
    edge_id: u32,
    source_node_id: u32,
    target_node_id: u32,
    kind: RouteEdgeKind,
    linear_gain: f64,
    extra_delay_samples: u32,
    break_priority_bias: u16,
) -> DspRouteEdge {
    DspRouteEdge {
        edge_id,
        source_node_id,
        target_node_id,
        kind,
        linear_gain,
        extra_delay_samples,
        break_priority_bias,
    }
}

#[test]
fn acyclic_graph_passes_through_without_delay_nodes() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(1, "人声轨", DspNodeRole::InputTrack, 16, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(2, "均衡器", DspNodeRole::EffectInsert, 64, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(
                3,
                "旁通压缩器",
                DspNodeRole::EffectInsert,
                96,
                true
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(
                4,
                "母线输出",
                DspNodeRole::MasterOutput,
                32,
                false
            ))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(10, 1, 2, RouteEdgeKind::MainSignal, 1.0, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(11, 2, 3, RouteEdgeKind::MainSignal, 1.0, 8, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(12, 3, 4, RouteEdgeKind::MainSignal, 0.9, 0, 0))
            .is_ok()
    );

    assert_eq!(graph.nodes().len(), 4, "节点数量应为 4");
    assert_eq!(graph.edges().len(), 3, "路由边数量应为 3");
    assert!(
        graph.detect_cyclic_sccs().is_empty(),
        "无环图不应检出强连通环"
    );

    let config = FeedbackScheduleConfig::default();
    let schedule = match graph.compile_schedule(&config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "无环图调度不应失败：{}", err);
            return;
        }
    };

    assert!(schedule.detected_cyclic_sccs.is_empty(), "不应存在反馈环");
    assert!(schedule.break_decisions.is_empty(), "不应产生断环决策");
    assert!(schedule.inserted_delay_nodes.is_empty(), "不应插入延迟节点");
    assert!(schedule.feedback_read_order.is_empty(), "反馈读阶段应为空");
    assert!(schedule.feedback_write_order.is_empty(), "反馈写阶段应为空");
    assert_eq!(
        schedule.topological_node_order,
        vec![1, 2, 3, 4],
        "拓扑排序结果应严格遵循信号流向"
    );
    assert_eq!(
        schedule.latency_budget_audit.dag_critical_path_samples, 120,
        "旁通节点不应计入固有延迟，关键路径应为 16+64+8+32=120 采样点"
    );
    assert_eq!(
        schedule.latency_budget_audit.total_feedback_delay_samples, 0,
        "无环图反馈延迟总采样点应为 0"
    );
    assert!(
        schedule.latency_budget_audit.within_budget,
        "无环图必然满足延迟预算"
    );
    assert_eq!(
        schedule.loop_gain_audit.max_observed_gain_linear, 0.0,
        "无环图最大观测环路增益应为 0"
    );
    assert_eq!(
        schedule.loop_gain_audit.max_observed_gain_db, -120.0,
        "零增益分贝表示应为 -120 dB"
    );
}

#[test]
fn single_feedback_loop_prefers_aux_send_over_main_signal() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(1, "编组总线", DspNodeRole::BusMixer, 32, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(2, "混响返回", DspNodeRole::AuxReturn, 64, false))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(100, 1, 2, RouteEdgeKind::MainSignal, 1.0, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(101, 2, 1, RouteEdgeKind::AuxSend, 0.5, 0, 0))
            .is_ok()
    );

    let config = FeedbackScheduleConfig::default();
    let schedule = match graph.compile_schedule(&config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "安全增益单环图调度不应失败：{}", err);
            return;
        }
    };

    assert_eq!(
        schedule.detected_cyclic_sccs.len(),
        1,
        "应检测到 1 个反馈环"
    );
    assert_eq!(
        schedule.detected_cyclic_sccs[0].component_index, 0,
        "强连通分量编号应从 0 开始"
    );
    assert!(
        !schedule.detected_cyclic_sccs[0].is_self_loop,
        "双节点环非自环"
    );
    assert_eq!(schedule.break_decisions.len(), 1, "单环只需断开 1 条边");

    let decision = &schedule.break_decisions[0];
    assert_eq!(decision.edge_id, 101, "应优先断开辅助发送边而非主信号边");
    assert_eq!(
        decision.edge_kind,
        RouteEdgeKind::AuxSend,
        "断环边类型应为辅助发送边"
    );
    assert_eq!(decision.source_node_id, 2, "断环边源节点应为 2");
    assert_eq!(decision.target_node_id, 1, "断环边目标节点应为 1");
    assert_eq!(decision.cycle_hit_count, 1, "应覆盖 1 条简单环路");
    assert!(
        decision.reason_summary.contains("辅助发送边"),
        "断环说明应包含简体中文边类型描述"
    );

    assert_eq!(
        schedule.inserted_delay_nodes.len(),
        1,
        "应自动插入 1 个单块延迟节点"
    );
    let delay_node = &schedule.inserted_delay_nodes[0];
    assert_eq!(delay_node.original_edge_id, 101, "延迟节点应绑定原边 101");
    assert_eq!(delay_node.write_source_node_id, 2, "延迟写端应为节点 2");
    assert_eq!(delay_node.read_target_node_id, 1, "延迟读端应为节点 1");
    assert_eq!(delay_node.delay_samples, 128, "单块延迟应等于块大小 128");
    assert_eq!(delay_node.linear_gain, 0.5, "延迟节点应保留原边增益 0.5");

    assert_eq!(
        schedule.feedback_read_order,
        vec![delay_node.delay_node_id],
        "反馈读阶段应包含插入的延迟节点"
    );
    assert_eq!(
        schedule.feedback_write_order,
        vec![delay_node.delay_node_id],
        "反馈写阶段应包含插入的延迟节点"
    );
    assert_eq!(
        schedule.topological_node_order,
        vec![1, 2],
        "断开 2->1 后拓扑排序应为 [1, 2]"
    );
    assert_eq!(
        schedule.latency_budget_audit.total_feedback_delay_samples, 128,
        "总反馈延迟应为 128 采样点"
    );
    assert!(
        schedule.latency_budget_audit.total_feedback_delay_ms > 2.6
            && schedule.latency_budget_audit.total_feedback_delay_ms < 2.7,
        "48kHz 下 128 采样点应约等于 2.667 毫秒"
    );
    assert!(
        schedule.latency_budget_audit.dag_critical_path_ms > 1.9,
        "关键路径毫秒数应正确换算"
    );
}

#[test]
fn explicit_feedback_edge_outranks_aux_send_and_sidechain() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(10, "节点甲", DspNodeRole::BusMixer, 0, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(20, "节点乙", DspNodeRole::EffectInsert, 0, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(30, "节点丙", DspNodeRole::AuxReturn, 0, false))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(1, 10, 20, RouteEdgeKind::Sidechain, 0.8, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(2, 20, 30, RouteEdgeKind::AuxSend, 0.8, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(
                3,
                30,
                10,
                RouteEdgeKind::ExplicitFeedback,
                0.8,
                0,
                0
            ))
            .is_ok()
    );

    assert!(
        RouteEdgeKind::ExplicitFeedback.break_priority_rank()
            > RouteEdgeKind::AuxSend.break_priority_rank(),
        "显式反馈边断环优先级应高于辅助发送边"
    );
    assert!(
        RouteEdgeKind::AuxSend.break_priority_rank()
            > RouteEdgeKind::Sidechain.break_priority_rank(),
        "辅助发送边断环优先级应高于侧链边"
    );
    assert!(
        RouteEdgeKind::Sidechain.break_priority_rank()
            > RouteEdgeKind::MainSignal.break_priority_rank(),
        "侧链边断环优先级应高于主信号边"
    );

    let config = FeedbackScheduleConfig::default();
    let schedule = match graph.compile_schedule(&config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "三节点混合环调度不应失败：{}", err);
            return;
        }
    };

    assert_eq!(schedule.break_decisions.len(), 1, "应仅断开 1 条边");
    assert_eq!(
        schedule.break_decisions[0].edge_id, 3,
        "应优先选择显式反馈边（边 3）"
    );
    assert_eq!(
        schedule.break_decisions[0].edge_kind,
        RouteEdgeKind::ExplicitFeedback,
        "断环边类型应为显式反馈边"
    );
    assert_eq!(
        schedule.topological_node_order,
        vec![10, 20, 30],
        "断开 30->10 后拓扑排序应为 [10, 20, 30]"
    );
}

#[test]
fn nested_multi_loop_scc_breaks_shared_feedback_edge_minimally() {
    let mut graph = DspRoutingGraph::new();
    for nid in 1..=4 {
        assert!(
            graph
                .add_node(make_node(
                    nid,
                    "嵌套节点",
                    DspNodeRole::EffectInsert,
                    16,
                    false
                ))
                .is_ok()
        );
    }

    assert!(
        graph
            .add_edge(make_edge(11, 1, 2, RouteEdgeKind::MainSignal, 0.9, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(12, 2, 3, RouteEdgeKind::MainSignal, 0.9, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(13, 1, 4, RouteEdgeKind::MainSignal, 0.9, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(14, 4, 3, RouteEdgeKind::MainSignal, 0.9, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(15, 3, 1, RouteEdgeKind::AuxSend, 0.5, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(16, 2, 1, RouteEdgeKind::AuxSend, 0.5, 0, 0))
            .is_ok()
    );

    let config = FeedbackScheduleConfig::default();
    let schedule = match graph.compile_schedule(&config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "多嵌套环调度不应失败：{}", err);
            return;
        }
    };

    assert_eq!(
        schedule.detected_cyclic_sccs.len(),
        1,
        "嵌套环应归属同一强连通分量"
    );
    assert_eq!(
        schedule.loop_gain_audit.evaluated_cycles.len(),
        3,
        "应精确枚举出全部 3 条简单环路"
    );
    assert_eq!(
        schedule.break_decisions.len(),
        2,
        "两条共享与独立回传边均应被断开"
    );
    assert_eq!(
        schedule.break_decisions[0].edge_id, 15,
        "首轮应优先断开覆盖 2 条环路的共享回传边 15"
    );
    assert_eq!(
        schedule.break_decisions[0].cycle_hit_count, 2,
        "共享回传边 15 应命中 2 条环路"
    );
    assert_eq!(
        schedule.break_decisions[1].edge_id, 16,
        "次轮应断开剩余环路的辅助发送边 16"
    );
    assert_eq!(
        schedule.topological_node_order,
        vec![1, 2, 4, 3],
        "断环后拓扑排序应确定性输出 [1, 2, 4, 3]"
    );
}

#[test]
fn disjoint_multi_scc_and_self_loop_all_resolved_deterministically() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(
                1,
                "自环延迟器",
                DspNodeRole::EffectInsert,
                8,
                false
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(2, "混音总线甲", DspNodeRole::BusMixer, 16, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(3, "混音总线乙", DspNodeRole::BusMixer, 16, false))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(
                201,
                1,
                1,
                RouteEdgeKind::ExplicitFeedback,
                0.4,
                0,
                0
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(202, 1, 2, RouteEdgeKind::MainSignal, 1.0, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(203, 2, 3, RouteEdgeKind::MainSignal, 0.8, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(204, 3, 2, RouteEdgeKind::MainSignal, 0.7, 0, 5))
            .is_ok()
    );

    let config = FeedbackScheduleConfig {
        block_size_samples: 64,
        sample_rate_hz: 48_000,
        max_loop_gain_linear: 0.95,
        max_feedback_delay_nodes: 4,
        max_feedback_delay_budget_samples: 256,
    };

    let schedule = match graph.compile_schedule(&config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "多独立环与自环图调度不应失败：{}", err);
            return;
        }
    };

    assert_eq!(
        schedule.detected_cyclic_sccs.len(),
        2,
        "应检出 1 个自环分量和 1 个双节点环分量"
    );
    assert!(
        schedule.detected_cyclic_sccs[0].is_self_loop,
        "首个分量应为自环"
    );
    assert_eq!(
        schedule.inserted_delay_nodes.len(),
        2,
        "共应插入 2 个单块延迟节点"
    );
    assert_eq!(
        schedule.break_decisions[0].edge_id, 201,
        "自环边 201 应被断开"
    );
    assert_eq!(
        schedule.break_decisions[1].edge_id, 204,
        "同为主信号边时应优先断开权重偏置更高或增益更低的边 204"
    );
    assert_eq!(
        schedule.latency_budget_audit.inserted_delay_node_count, 2,
        "审计记录应统计 2 个延迟节点"
    );
    assert_eq!(
        schedule.latency_budget_audit.total_feedback_delay_samples, 128,
        "两个 64 采样点延迟节点总计 128 采样点"
    );
    assert_eq!(
        schedule.latency_budget_audit.budget_limit_samples, 256,
        "延迟预算上限应与配置一致"
    );
    assert_eq!(
        schedule.topological_node_order,
        vec![1, 2, 3],
        "断环后拓扑排序应为 [1, 2, 3]"
    );
}

#[test]
fn loop_gain_exceeding_safety_ceiling_is_rejected() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(1, "推子甲", DspNodeRole::BusMixer, 0, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(2, "推子乙", DspNodeRole::EffectInsert, 0, false))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(1, 1, 2, RouteEdgeKind::MainSignal, 1.0, 0, 0))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(2, 2, 1, RouteEdgeKind::AuxSend, 0.99, 0, 0))
            .is_ok()
    );

    let config = FeedbackScheduleConfig::default();
    let result = graph.compile_schedule(&config);
    match result {
        Err(
            err @ FeedbackScheduleError::LoopGainSafetyExceeded {
                observed_gain_linear,
                safety_ceiling_linear,
                ..
            },
        ) => {
            assert!(
                observed_gain_linear >= safety_ceiling_linear,
                "观测环路增益应大于或等于安全上限"
            );
            let msg = format!("{}", err);
            assert!(
                msg.contains("自激啸叫风险"),
                "错误信息应明确提示自激啸叫风险：{}",
                msg
            );
        }
        other => {
            assert!(false, "环路增益超限时应返回安全上限错误，实际：{:?}", other);
        }
    }
}

#[test]
fn feedback_delay_budget_and_node_limit_exceeded_are_rejected() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(1, "环一", DspNodeRole::EffectInsert, 0, false))
            .is_ok()
    );
    assert!(
        graph
            .add_node(make_node(2, "环二", DspNodeRole::EffectInsert, 0, false))
            .is_ok()
    );

    assert!(
        graph
            .add_edge(make_edge(
                1,
                1,
                1,
                RouteEdgeKind::ExplicitFeedback,
                0.3,
                0,
                0
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(make_edge(
                2,
                2,
                2,
                RouteEdgeKind::ExplicitFeedback,
                0.3,
                0,
                0
            ))
            .is_ok()
    );

    let tight_budget = FeedbackScheduleConfig {
        block_size_samples: 256,
        sample_rate_hz: 48_000,
        max_loop_gain_linear: 0.98,
        max_feedback_delay_nodes: 4,
        max_feedback_delay_budget_samples: 256,
    };
    match graph.compile_schedule(&tight_budget) {
        Err(
            err @ FeedbackScheduleError::FeedbackDelayBudgetExceeded {
                required_samples: 512,
                budget_limit_samples: 256,
            },
        ) => {
            let msg = format!("{}", err);
            assert!(
                msg.contains("反馈断环总延迟预算超限"),
                "延迟预算超限错误应为简体中文：{}",
                msg
            );
        }
        other => {
            assert!(false, "延迟预算不足时应报错，实际：{:?}", other);
        }
    }

    let tight_node_limit = FeedbackScheduleConfig {
        block_size_samples: 128,
        sample_rate_hz: 48_000,
        max_loop_gain_linear: 0.98,
        max_feedback_delay_nodes: 1,
        max_feedback_delay_budget_samples: 1024,
    };
    match graph.compile_schedule(&tight_node_limit) {
        Err(
            err @ FeedbackScheduleError::FeedbackDelayNodeLimitExceeded {
                required_nodes: 2,
                max_allowed_nodes: 1,
            },
        ) => {
            let msg = format!("{}", err);
            assert!(
                msg.contains("单块延迟节点数量超限"),
                "延迟节点数量超限错误应为简体中文：{}",
                msg
            );
        }
        other => {
            assert!(false, "延迟节点数量超限时应报错，实际：{:?}", other);
        }
    }
}

#[test]
fn invalid_node_reference_duplicate_ids_and_bad_config_return_chinese_errors() {
    let mut graph = DspRoutingGraph::new();
    assert!(
        graph
            .add_node(make_node(1, "输入轨", DspNodeRole::InputTrack, 0, false))
            .is_ok()
    );

    match graph.add_node(make_node(1, "重复节点", DspNodeRole::InputTrack, 0, false)) {
        Err(err @ FeedbackScheduleError::DuplicateNodeId { node_id: 1 }) => {
            assert!(
                format!("{}", err).contains("重复的音频路由节点编号"),
                "重复节点错误应为简体中文"
            );
        }
        other => assert!(false, "重复节点应报错，实际：{:?}", other),
    }

    match graph.add_edge(make_edge(10, 99, 1, RouteEdgeKind::MainSignal, 1.0, 0, 0)) {
        Err(
            err @ FeedbackScheduleError::UnknownNodeReference {
                edge_id: 10,
                missing_node_id: 99,
                endpoint_role: "源端",
            },
        ) => {
            assert!(
                format!("{}", err).contains("不存在的源端节点编号"),
                "缺失源节点错误应为简体中文"
            );
        }
        other => assert!(false, "缺失源节点应报错，实际：{:?}", other),
    }

    match graph.add_edge(make_edge(11, 1, 88, RouteEdgeKind::MainSignal, 1.0, 0, 0)) {
        Err(
            err @ FeedbackScheduleError::UnknownNodeReference {
                edge_id: 11,
                missing_node_id: 88,
                endpoint_role: "目标端",
            },
        ) => {
            assert!(
                format!("{}", err).contains("不存在的目标端节点编号"),
                "缺失目标节点错误应为简体中文"
            );
        }
        other => assert!(false, "缺失目标节点应报错，实际：{:?}", other),
    }

    match graph.add_edge(make_edge(12, 1, 1, RouteEdgeKind::MainSignal, -0.5, 0, 0)) {
        Err(err @ FeedbackScheduleError::InvalidEdgeGain { edge_id: 12, .. }) => {
            assert!(
                format!("{}", err).contains("线性增益非法"),
                "负增益错误应为简体中文"
            );
        }
        other => assert!(false, "负增益边应报错，实际：{:?}", other),
    }

    assert!(
        graph
            .add_edge(make_edge(
                13,
                1,
                1,
                RouteEdgeKind::ExplicitFeedback,
                0.2,
                0,
                0
            ))
            .is_ok()
    );
    match graph.add_edge(make_edge(
        13,
        1,
        1,
        RouteEdgeKind::ExplicitFeedback,
        0.2,
        0,
        0,
    )) {
        Err(err @ FeedbackScheduleError::DuplicateEdgeId { edge_id: 13 }) => {
            assert!(
                format!("{}", err).contains("重复的音频路由边编号"),
                "重复边错误应为简体中文"
            );
        }
        other => assert!(false, "重复边应报错，实际：{:?}", other),
    }

    let bad_configs = [
        FeedbackScheduleConfig {
            block_size_samples: 0,
            ..FeedbackScheduleConfig::default()
        },
        FeedbackScheduleConfig {
            sample_rate_hz: 0,
            ..FeedbackScheduleConfig::default()
        },
        FeedbackScheduleConfig {
            max_loop_gain_linear: 1.0,
            ..FeedbackScheduleConfig::default()
        },
        FeedbackScheduleConfig {
            max_feedback_delay_budget_samples: 0,
            ..FeedbackScheduleConfig::default()
        },
    ];
    for cfg in &bad_configs {
        match graph.compile_schedule(cfg) {
            Err(err @ FeedbackScheduleError::InvalidConfig { .. }) => {
                assert!(
                    format!("{}", err).contains("调度配置参数非法"),
                    "非法配置错误应为简体中文"
                );
            }
            other => assert!(false, "非法配置应报错，实际：{:?}", other),
        }
    }

    let topo_err = FeedbackScheduleError::TopologicalSortIncomplete {
        scheduled_count: 1,
        total_node_count: 2,
    };
    assert!(
        format!("{}", topo_err).contains("拓扑排序未覆盖全部节点"),
        "拓扑排序未完成错误应为简体中文"
    );
}
