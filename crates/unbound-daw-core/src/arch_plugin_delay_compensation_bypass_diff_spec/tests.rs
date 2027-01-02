use super::{
    BusNodeSpec, BypassMode, BypassToggleRequest, ClicklessTransitionPolicy, CrossfadeCurve,
    DelayRetimeStrategy, DualTapDelayCrossfader, EdgeId, NodeId, NodeKind, PdcBypassCoordinator,
    PdcBypassDiffError, PdcGraph, PhaseHazardKind, PluginSlotSpec, RoutingEdgeSpec, SlotId,
    TapPoint, TransitionId, TransitionSeverity, audit_clickless_and_phase,
    build_clickless_transition_schedule, compute_bypass_diff,
};
use std::f64::consts::TAU;

fn build_parallel_mix_graph() -> Result<PdcGraph, String> {
    let mut graph = PdcGraph::new(48_000, 65_536).map_err(|e| e.to_string())?;

    graph
        .add_node(BusNodeSpec {
            node_id: NodeId(1),
            name: String::from("主唱轨"),
            kind: NodeKind::AudioTrack,
            slots: vec![
                PluginSlotSpec {
                    slot_id: SlotId(101),
                    plugin_name: String::from("线性相位均衡器"),
                    reported_latency_samples: 1024,
                    bypass_mode: BypassMode::Active,
                    supports_internal_dry_delay: true,
                    tail_samples: 256,
                    phase_invert: false,
                },
                PluginSlotSpec {
                    slot_id: SlotId(102),
                    plugin_name: String::from("前瞻限制器"),
                    reported_latency_samples: 512,
                    bypass_mode: BypassMode::Active,
                    supports_internal_dry_delay: true,
                    tail_samples: 0,
                    phase_invert: true,
                },
            ],
            hardware_io_latency_samples: 0,
            manual_offset_samples: 0,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_node(BusNodeSpec {
            node_id: NodeId(2),
            name: String::from("鼓组并行轨"),
            kind: NodeKind::InstrumentTrack,
            slots: vec![PluginSlotSpec {
                slot_id: SlotId(201),
                plugin_name: String::from("零延迟压缩器"),
                reported_latency_samples: 0,
                bypass_mode: BypassMode::Active,
                supports_internal_dry_delay: false,
                tail_samples: 0,
                phase_invert: false,
            }],
            hardware_io_latency_samples: 0,
            manual_offset_samples: 0,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_node(BusNodeSpec {
            node_id: NodeId(3),
            name: String::from("混响辅助总线"),
            kind: NodeKind::AuxSendBus,
            slots: vec![PluginSlotSpec {
                slot_id: SlotId(301),
                plugin_name: String::from("卷积混响"),
                reported_latency_samples: 256,
                bypass_mode: BypassMode::Active,
                supports_internal_dry_delay: true,
                tail_samples: 4096,
                phase_invert: false,
            }],
            hardware_io_latency_samples: 0,
            manual_offset_samples: 0,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_node(BusNodeSpec {
            node_id: NodeId(4),
            name: String::from("主输出总线"),
            kind: NodeKind::MasterBus,
            slots: vec![],
            hardware_io_latency_samples: 64,
            manual_offset_samples: 0,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(RoutingEdgeSpec {
            edge_id: EdgeId(1),
            from_node: NodeId(1),
            to_node: NodeId(4),
            tap_point: TapPoint::PostFader,
            extra_send_latency_samples: 0,
            invert_polarity: false,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(RoutingEdgeSpec {
            edge_id: EdgeId(2),
            from_node: NodeId(2),
            to_node: NodeId(4),
            tap_point: TapPoint::PostFader,
            extra_send_latency_samples: 0,
            invert_polarity: false,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(RoutingEdgeSpec {
            edge_id: EdgeId(3),
            from_node: NodeId(1),
            to_node: NodeId(3),
            tap_point: TapPoint::PreFader,
            extra_send_latency_samples: 0,
            invert_polarity: false,
        })
        .map_err(|e| e.to_string())?;

    graph
        .add_edge(RoutingEdgeSpec {
            edge_id: EdgeId(4),
            from_node: NodeId(3),
            to_node: NodeId(4),
            tap_point: TapPoint::PostFader,
            extra_send_latency_samples: 0,
            invert_polarity: false,
        })
        .map_err(|e| e.to_string())?;

    Ok(graph)
}

#[test]
fn test_pdc_graph_solution_and_soft_vs_hard_bypass_diff() -> Result<(), String> {
    let graph = build_parallel_mix_graph()?;
    let sol = graph.solve_pdc().map_err(|e| e.to_string())?;

    if sol.global_max_latency_samples != 1856 {
        return Err(format!(
            "全局最大延迟应为 1856 采样，实际为 {}",
            sol.global_max_latency_samples
        ));
    }
    let Some(edge2_comp) = sol.edge_compensations.get(&EdgeId(2)) else {
        return Err(String::from("缺少路由边 2 的补偿延迟"));
    };
    if edge2_comp.compensation_delay_samples != 1792 {
        return Err(format!(
            "鼓组并行轨补偿延迟应为 1792 采样，实际为 {}",
            edge2_comp.compensation_delay_samples
        ));
    }

    let (_soft_graph, soft_diff) = compute_bypass_diff(
        &graph,
        &[BypassToggleRequest {
            slot_id: SlotId(101),
            target_mode: BypassMode::SoftBypassKeepLatency,
        }],
    )
    .map_err(|e| e.to_string())?;

    if !soft_diff.is_latency_invariant {
        return Err(String::from("软旁路切换应保持全图延迟不变"));
    }
    if soft_diff.severity != TransitionSeverity::LocalDryWetOnly {
        return Err(format!("软旁路切换严重度错误：{:?}", soft_diff.severity));
    }
    if !soft_diff
        .hazards
        .iter()
        .any(|h| h.kind == PhaseHazardKind::TailTruncationRisk)
    {
        return Err(String::from("软旁路应识别到残余尾音截断风险"));
    }

    let (_hard_graph, hard_diff) = compute_bypass_diff(
        &graph,
        &[BypassToggleRequest {
            slot_id: SlotId(101),
            target_mode: BypassMode::HardBypassZeroLatency,
        }],
    )
    .map_err(|e| e.to_string())?;

    if hard_diff.is_latency_invariant {
        return Err(String::from("硬旁路应触发全图延迟变更"));
    }
    if hard_diff.global_latency_delta_samples != -1024 {
        return Err(format!(
            "硬旁路全局延迟变化应为 -1024，实际为 {}",
            hard_diff.global_latency_delta_samples
        ));
    }
    if hard_diff.severity != TransitionSeverity::GraphWideRetime {
        return Err(format!("硬旁路严重度错误：{:?}", hard_diff.severity));
    }
    if !hard_diff.edge_diffs.contains_key(&EdgeId(2)) {
        return Err(String::from("硬旁路应触发并行鼓组轨补偿延迟重定时"));
    }

    Ok(())
}

#[test]
fn test_clickless_schedule_strategies_and_budget_deferral() -> Result<(), String> {
    let graph = build_parallel_mix_graph()?;
    let (_next, hard_diff) = compute_bypass_diff(
        &graph,
        &[BypassToggleRequest {
            slot_id: SlotId(101),
            target_mode: BypassMode::HardBypassZeroLatency,
        }],
    )
    .map_err(|e| e.to_string())?;

    let studio = ClicklessTransitionPolicy::studio_default(48_000).map_err(|e| e.to_string())?;
    let sched = build_clickless_transition_schedule(&hard_diff, &studio, 48_000)
        .map_err(|e| e.to_string())?;

    if sched.deferred_to_transport_stop {
        return Err(String::from("录音室默认策略在 1024 采样跳变时不应延后"));
    }
    if sched.edge_actions.is_empty() {
        return Err(String::from("硬旁路调度应包含并行路由重定时动作"));
    }
    if sched.edge_actions[0].strategy != DelayRetimeStrategy::DualDelayLineCrossfade {
        return Err(format!(
            "大跳变应使用双抽头延迟线交叉淡变，实际为 {:?}",
            sched.edge_actions[0].strategy
        ));
    }

    let mut strict_live =
        ClicklessTransitionPolicy::live_low_glitch(48_000).map_err(|e| e.to_string())?;
    strict_live.realtime_retime_budget_samples = 512;
    let deferred_sched = build_clickless_transition_schedule(&hard_diff, &strict_live, 96_000)
        .map_err(|e| e.to_string())?;

    if !deferred_sched.deferred_to_transport_stop {
        return Err(String::from(
            "超出实时预算且开启延后策略时必须延后至走带停止",
        ));
    }
    if deferred_sched.severity != TransitionSeverity::DeferredByBudget {
        return Err(String::from("延后调度等级应为 DeferredByBudget"));
    }

    let (_pol_graph, pol_diff) = compute_bypass_diff(
        &graph,
        &[BypassToggleRequest {
            slot_id: SlotId(102),
            target_mode: BypassMode::SoftBypassKeepLatency,
        }],
    )
    .map_err(|e| e.to_string())?;
    let pol_sched =
        build_clickless_transition_schedule(&pol_diff, &studio, 1024).map_err(|e| e.to_string())?;
    if pol_sched.slot_actions[0].strategy != DelayRetimeStrategy::ZeroCrossingAlignedSwitch {
        return Err(String::from(
            "极性反转插槽在等延迟切换时应选择过零点对齐策略",
        ));
    }

    Ok(())
}

#[test]
fn test_dual_tap_crossfader_clickless_and_phase_aligned() -> Result<(), String> {
    let mut fader = DualTapDelayCrossfader::new(2048, 512, CrossfadeCurve::EqualPowerCosine)
        .map_err(|e| e.to_string())?;
    let sample_rate = 48_000.0;
    let freq = 220.0;
    let total_len = 2048usize;

    let mut sine = Vec::with_capacity(total_len);
    for n in 0..total_len {
        sine.push((TAU * freq * (n as f64) / sample_rate).sin());
    }

    let first_half = fader
        .process_block(&sine[..768])
        .map_err(|e| e.to_string())?;
    fader.begin_retime(128, 256).map_err(|e| e.to_string())?;
    if !fader.is_in_transition() {
        return Err(String::from("开始重定时后应处于过渡状态"));
    }
    let second_half = fader
        .process_block(&sine[768..])
        .map_err(|e| e.to_string())?;
    if fader.is_in_transition() || fader.active_delay_samples() != 128 {
        return Err(String::from("过渡完成后延迟应稳定收敛至 128 采样"));
    }

    let mut combined = first_half;
    combined.extend_from_slice(&second_half);

    let transition_window = &combined[760..1040];
    let metrics = audit_clickless_and_phase(transition_window, transition_window, 0.08)
        .map_err(|e| e.to_string())?;
    if !metrics.click_free_passed {
        return Err(format!(
            "双抽头交叉淡变过渡窗口二阶差分过高：{}",
            metrics.max_second_diff
        ));
    }

    let mut impulse_a = vec![0.0; 1024];
    impulse_a[100] = 1.0;
    let mut fader_a = DualTapDelayCrossfader::new(512, 200, CrossfadeCurve::SCurveSmoothstep)
        .map_err(|e| e.to_string())?;
    let mut fader_b =
        DualTapDelayCrossfader::new(512, 200, CrossfadeCurve::Linear).map_err(|e| e.to_string())?;
    let out_a = fader_a
        .process_block(&impulse_a)
        .map_err(|e| e.to_string())?;
    let out_b = fader_b
        .process_block(&impulse_a)
        .map_err(|e| e.to_string())?;

    let phase_metrics =
        audit_clickless_and_phase(&out_a, &out_b, 5.0).map_err(|e| e.to_string())?;
    if !phase_metrics.phase_aligned_passed || phase_metrics.measured_lag_samples != 0 {
        return Err(format!(
            "对齐后脉冲相位误差应为 0，实际为 {}",
            phase_metrics.measured_lag_samples
        ));
    }

    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPowerCosine,
        CrossfadeCurve::EqualPowerSqrt,
        CrossfadeCurve::SCurveSmoothstep,
    ] {
        let (g0, g1) = curve.eval_gains(0.0);
        let (e0, e1) = curve.eval_gains(1.0);
        if (g0 - 1.0).abs() > 1e-9 || g1.abs() > 1e-9 || e0.abs() > 1e-9 || (e1 - 1.0).abs() > 1e-9
        {
            return Err(format!(
                "淡变曲线 {:?} 端点增益不满足 [1,0] -> [0,1]",
                curve
            ));
        }
        let _ = curve.label_zh();
    }

    Ok(())
}

#[test]
fn test_coordinator_history_rollback_and_audit() -> Result<(), String> {
    let graph = build_parallel_mix_graph()?;
    let initial_fp = graph.fingerprint();
    let policy = ClicklessTransitionPolicy::studio_default(48_000).map_err(|e| e.to_string())?;
    let mut coord = PdcBypassCoordinator::new(graph, policy, 4).map_err(|e| e.to_string())?;

    let (preview_diff, _preview_sched) = coord
        .preview_toggle(
            &[BypassToggleRequest {
                slot_id: SlotId(101),
                target_mode: BypassMode::HardBypassZeroLatency,
            }],
            4096,
        )
        .map_err(|e| e.to_string())?;
    if preview_diff.global_latency_delta_samples != -1024 {
        return Err(String::from("预览差分全局延迟变化应为 -1024"));
    }
    if coord.graph().fingerprint() != initial_fp {
        return Err(String::from("预览操作不应修改当前混音图状态"));
    }

    let rec1 = coord
        .apply_toggle(
            &[BypassToggleRequest {
                slot_id: SlotId(101),
                target_mode: BypassMode::HardBypassZeroLatency,
            }],
            4096,
        )
        .map_err(|e| e.to_string())?;

    let _rec2 = coord
        .apply_toggle(
            &[BypassToggleRequest {
                slot_id: SlotId(301),
                target_mode: BypassMode::SoftBypassKeepLatency,
            }],
            8192,
        )
        .map_err(|e| e.to_string())?;

    let report = coord.audit_report().map_err(|e| e.to_string())?;
    if report.total_transitions_recorded != 2
        || report.latency_invariant_transitions != 1
        || report.graph_wide_retime_transitions != 1
    {
        return Err(format!("审计统计不符：{:?}", report));
    }
    if !report.summary_zh.contains("PDC 旁路协调器审计") {
        return Err(String::from("审计摘要应为简体中文"));
    }

    let restored_sol = coord
        .rollback_to(rec1.transition_id)
        .map_err(|e| e.to_string())?;
    if restored_sol.global_max_latency_samples != 1856 {
        return Err(String::from("回滚后全局最大延迟应恢复至 1856 采样"));
    }
    if coord.graph().fingerprint() != initial_fp {
        return Err(String::from("回滚后混音图指纹应与初始状态完全一致"));
    }
    if coord.history().len() != 2 {
        return Err(String::from("历史记录条数应保持为 2"));
    }

    let new_policy =
        ClicklessTransitionPolicy::live_low_glitch(48_000).map_err(|e| e.to_string())?;
    coord.set_policy(new_policy).map_err(|e| e.to_string())?;
    if coord.policy().crossfade_curve != CrossfadeCurve::SCurveSmoothstep {
        return Err(String::from("策略更新未生效"));
    }

    Ok(())
}

#[test]
fn test_validation_cycle_detection_and_chinese_errors() -> Result<(), String> {
    if !matches!(
        PdcGraph::new(1000, 1024),
        Err(PdcBypassDiffError::InvalidSampleRate { .. })
    ) {
        return Err(String::from("低采样率应被拒绝"));
    }

    let mut graph = build_parallel_mix_graph()?;
    let cycle_err = graph.add_edge(RoutingEdgeSpec {
        edge_id: EdgeId(99),
        from_node: NodeId(4),
        to_node: NodeId(1),
        tap_point: TapPoint::Sidechain,
        extra_send_latency_samples: 0,
        invert_polarity: false,
    });
    match cycle_err {
        Err(err @ PdcBypassDiffError::RoutingCycleDetected { .. }) => {
            if !err.message_zh().contains("环路") {
                return Err(String::from("环路错误消息应包含简体中文提示"));
            }
        }
        other => return Err(format!("反馈环路未被正确拦截：{:?}", other)),
    }

    let unsupported = compute_bypass_diff(
        &graph,
        &[BypassToggleRequest {
            slot_id: SlotId(201),
            target_mode: BypassMode::SoftBypassKeepLatency,
        }],
    );
    if !matches!(
        unsupported,
        Err(PdcBypassDiffError::SoftBypassUnsupported { .. })
    ) {
        return Err(String::from("不支持干声延迟线的插件应拒绝软旁路"));
    }

    let dup = compute_bypass_diff(
        &graph,
        &[
            BypassToggleRequest {
                slot_id: SlotId(101),
                target_mode: BypassMode::HardBypassZeroLatency,
            },
            BypassToggleRequest {
                slot_id: SlotId(101),
                target_mode: BypassMode::OfflineFrozen,
            },
        ],
    );
    if !matches!(dup, Err(PdcBypassDiffError::DuplicateToggleTarget { .. })) {
        return Err(String::from("重复切换目标应被拒绝"));
    }

    let policy = ClicklessTransitionPolicy::studio_default(48_000).map_err(|e| e.to_string())?;
    let mut coord = PdcBypassCoordinator::new(graph, policy, 2).map_err(|e| e.to_string())?;
    if !matches!(
        coord.rollback_to(TransitionId(999)),
        Err(PdcBypassDiffError::SnapshotNotFound { .. })
    ) {
        return Err(String::from("不存在的回滚快照应返回 SnapshotNotFound"));
    }

    let _ = NodeKind::GroupBus.label_zh();
    let _ = BypassMode::OfflineFrozen.label_zh();
    let _ = TapPoint::Sidechain.label_zh();
    let _ = DelayRetimeStrategy::FractionalSlewRetime.label_zh();
    let _ = PhaseHazardKind::MasterLatencyJump.label_zh();

    Ok(())
}
