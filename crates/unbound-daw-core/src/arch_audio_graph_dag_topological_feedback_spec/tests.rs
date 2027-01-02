use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "操作失败：{}", e);
            loop {}
        }
    }
}

fn build_standard_mix_graph() -> AudioGraphSpec {
    let mut g = AudioGraphSpec::new();
    let specs = [
        AudioNodeSpec::new(NodeId(1), "底鼓音源", NodeKind::InstrumentGenerator).with_dsp_us(120),
        AudioNodeSpec::new(NodeId(2), "贝斯音源", NodeKind::InstrumentGenerator).with_dsp_us(150),
        AudioNodeSpec::new(NodeId(3), "人声输入", NodeKind::AudioInput).with_dsp_us(80),
        AudioNodeSpec::new(NodeId(10), "贝斯侧链压缩器", NodeKind::EffectProcessor)
            .with_dsp_us(200),
        AudioNodeSpec::new(NodeId(11), "人声混响", NodeKind::EffectProcessor).with_dsp_us(240),
        AudioNodeSpec::new(NodeId(20), "鼓贝编组总线", NodeKind::MixerBus).with_dsp_us(90),
        AudioNodeSpec::new(NodeId(30), "主输出母带", NodeKind::MasterOutput).with_dsp_us(110),
    ];
    for node in specs {
        must_ok(g.add_node(node));
    }
    let edges = [
        AudioEdgeSpec::audio(EdgeId(100), NodeId(1), NodeId(20), EdgeKind::MainAudio),
        AudioEdgeSpec::audio(EdgeId(101), NodeId(2), NodeId(10), EdgeKind::MainAudio),
        AudioEdgeSpec::sidechain(
            EdgeId(102),
            NodeId(1),
            NodeId(10),
            SidechainTapPoint::PostFader,
            true,
        ),
        AudioEdgeSpec::audio(EdgeId(103), NodeId(10), NodeId(20), EdgeKind::MainAudio),
        AudioEdgeSpec::audio(EdgeId(104), NodeId(3), NodeId(11), EdgeKind::MainAudio),
        AudioEdgeSpec::audio(EdgeId(105), NodeId(20), NodeId(30), EdgeKind::MainAudio),
        AudioEdgeSpec::audio(EdgeId(106), NodeId(11), NodeId(30), EdgeKind::MainAudio),
    ];
    for edge in edges {
        must_ok(g.add_edge(edge));
    }
    g
}

#[test]
fn test_kahn_wavefront_layering_and_invariants() {
    let g = build_standard_mix_graph();
    let cfg = SchedulerConfig::default();
    let plan = must_ok(compile_audio_graph_plan(&g, &cfg));

    assert_eq!(plan.topological_order.len(), 7);
    assert_eq!(plan.wavefronts.len(), 4);
    assert_eq!(plan.node_wave_map.get(&NodeId(1)), Some(&WaveIndex(0)));
    assert_eq!(plan.node_wave_map.get(&NodeId(2)), Some(&WaveIndex(0)));
    assert_eq!(plan.node_wave_map.get(&NodeId(3)), Some(&WaveIndex(0)));
    assert_eq!(plan.node_wave_map.get(&NodeId(10)), Some(&WaveIndex(1)));
    assert_eq!(plan.node_wave_map.get(&NodeId(11)), Some(&WaveIndex(1)));
    assert_eq!(plan.node_wave_map.get(&NodeId(20)), Some(&WaveIndex(2)));
    assert_eq!(plan.node_wave_map.get(&NodeId(30)), Some(&WaveIndex(3)));

    assert!(plan.estimated_makespan_us < plan.total_active_dsp_us);
    assert!(plan.parallel_speedup_x100 > 100);
    assert!(plan.within_block_budget);
    assert_eq!(plan.sidechain_analysis.active_virtual_count, 1);

    let inv = verify_execution_plan_invariants(&g, &cfg, &plan);
    assert!(inv.passed);
    assert_eq!(inv.checked_invariants, 6);
}

#[test]
fn test_deterministic_plan_across_insertion_permutations() {
    let g_forward = build_standard_mix_graph();
    let mut g_reverse = AudioGraphSpec::new();
    for n in g_forward.nodes().values().rev().cloned() {
        must_ok(g_reverse.add_node(n));
    }
    for e in g_forward.edges().values().rev().cloned() {
        must_ok(g_reverse.add_edge(e));
    }
    let cfg = SchedulerConfig::default();
    let plan_a = must_ok(compile_audio_graph_plan(&g_forward, &cfg));
    let plan_b = must_ok(compile_audio_graph_plan(&g_reverse, &cfg));

    assert_eq!(plan_a.topological_order, plan_b.topological_order);
    assert_eq!(plan_a.wavefronts, plan_b.wavefronts);
    assert_eq!(plan_a.plan_fingerprint, plan_b.plan_fingerprint);
}

#[test]
fn test_static_feedback_detection_and_min_cut_diagnosis() {
    let mut g = AudioGraphSpec::new();
    must_ok(g.add_node(AudioNodeSpec::new(NodeId(1), "总线甲", NodeKind::MixerBus)));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(2),
        "混响效果器",
        NodeKind::EffectProcessor,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(NodeId(3), "总线乙", NodeKind::MixerBus)));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(4),
        "主输出",
        NodeKind::MasterOutput,
    )));

    must_ok(
        g.add_edge(
            AudioEdgeSpec::audio(EdgeId(1), NodeId(1), NodeId(2), EdgeKind::MainAudio)
                .with_cut_weight(100),
        ),
    );
    must_ok(
        g.add_edge(
            AudioEdgeSpec::audio(EdgeId(2), NodeId(2), NodeId(3), EdgeKind::MainAudio)
                .with_cut_weight(100),
        ),
    );
    must_ok(
        g.add_edge(
            AudioEdgeSpec::audio(EdgeId(3), NodeId(3), NodeId(1), EdgeKind::AuxSend)
                .with_cut_weight(15)
                .with_fallback(true),
        ),
    );
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(4),
        NodeId(3),
        NodeId(4),
        EdgeKind::MainAudio,
    )));

    let diag = diagnose_static_feedback(&g, 8);
    assert!(diag.has_cycles);
    assert_eq!(diag.sccs.len(), 1);
    assert_eq!(diag.sccs[0].nodes, vec![NodeId(1), NodeId(2), NodeId(3)]);
    assert_eq!(diag.min_cut_edges.len(), 1);
    assert_eq!(diag.min_cut_edges[0].edge_id, EdgeId(3));

    assert!(matches!(
        compile_audio_graph_plan(&g, &SchedulerConfig::default()),
        Err(GraphSpecError::StaticFeedbackCycleDetected { .. })
    ));

    let auto_cfg = SchedulerConfig {
        feedback_policy: FeedbackPolicy::AutoBreakMinCut,
        enable_idle_culling: false,
        ..SchedulerConfig::default()
    };
    let auto_plan = must_ok(compile_audio_graph_plan(&g, &auto_cfg));
    assert_eq!(auto_plan.feedback_delay_breaks.len(), 1);
    assert_eq!(auto_plan.feedback_delay_breaks[0].edge_id, EdgeId(3));
}

#[test]
fn test_sidechain_cycle_demotion_policy() {
    let mut g = AudioGraphSpec::new();
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(1),
        "吉他总线",
        NodeKind::MixerBus,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(2),
        "合成器总线",
        NodeKind::MixerBus,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(3),
        "主输出",
        NodeKind::MasterOutput,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(10),
        NodeId(1),
        NodeId(2),
        EdgeKind::MainAudio,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::sidechain(
        EdgeId(11),
        NodeId(2),
        NodeId(1),
        SidechainTapPoint::PreFader,
        true,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(12),
        NodeId(2),
        NodeId(3),
        EdgeKind::MainAudio,
    )));

    let cfg = SchedulerConfig {
        feedback_policy: FeedbackPolicy::DemoteSidechainOnly,
        enable_idle_culling: false,
        ..SchedulerConfig::default()
    };
    let plan = must_ok(compile_audio_graph_plan(&g, &cfg));
    assert_eq!(plan.feedback_delay_breaks[0].edge_id, EdgeId(11));
    assert_eq!(plan.sidechain_analysis.demoted_fallback_count, 1);
    assert_eq!(plan.sidechain_analysis.bindings[0].delay_blocks, 1);
}

#[test]
fn test_explicit_feedback_delay_edge_allows_valid_dag() {
    let mut g = AudioGraphSpec::new();
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(1),
        "输入源",
        NodeKind::AudioInput,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(2),
        "延迟回声",
        NodeKind::EffectProcessor,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(3),
        "主输出",
        NodeKind::MasterOutput,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(1),
        NodeId(1),
        NodeId(2),
        EdgeKind::MainAudio,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(2),
        NodeId(2),
        NodeId(2),
        EdgeKind::ExplicitFeedbackDelay,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(3),
        NodeId(2),
        NodeId(3),
        EdgeKind::MainAudio,
    )));

    let plan = must_ok(compile_audio_graph_plan(&g, &SchedulerConfig::default()));
    assert_eq!(
        plan.topological_order,
        vec![NodeId(1), NodeId(2), NodeId(3)]
    );
    assert!(plan.feedback_delay_breaks.is_empty());
}

#[test]
fn test_idle_culling_disconnected_muted_and_tail_preservation() {
    let mut g = AudioGraphSpec::new();
    must_ok(g.add_node(
        AudioNodeSpec::new(NodeId(1), "活跃鼓组", NodeKind::InstrumentGenerator).with_dsp_us(100),
    ));
    must_ok(
        g.add_node(
            AudioNodeSpec::new(NodeId(2), "静音弦乐", NodeKind::InstrumentGenerator)
                .with_dsp_us(180)
                .with_run_state(NodeRunState::Muted),
        ),
    );
    must_ok(
        g.add_node(
            AudioNodeSpec::new(NodeId(3), "尾音未散混响", NodeKind::EffectProcessor)
                .with_dsp_us(220)
                .with_run_state(NodeRunState::IdleSilent)
                .with_silence(40, 2048),
        ),
    );
    must_ok(g.add_node(
        AudioNodeSpec::new(NodeId(4), "孤立废弃效果器", NodeKind::EffectProcessor).with_dsp_us(300),
    ));
    must_ok(
        g.add_node(AudioNodeSpec::new(NodeId(5), "主输出", NodeKind::MasterOutput).with_dsp_us(50)),
    );
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(1),
        NodeId(1),
        NodeId(5),
        EdgeKind::MainAudio,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(2),
        NodeId(2),
        NodeId(3),
        EdgeKind::MainAudio,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(3),
        NodeId(3),
        NodeId(5),
        EdgeKind::MainAudio,
    )));

    let plan = must_ok(compile_audio_graph_plan(&g, &SchedulerConfig::default()));
    assert!(plan.culling_report.active_nodes.contains(&NodeId(1)));
    assert!(plan.culling_report.active_nodes.contains(&NodeId(3)));
    assert!(plan.culling_report.active_nodes.contains(&NodeId(5)));
    assert_eq!(
        plan.culling_report
            .culled_nodes
            .get(&NodeId(2))
            .map(|r| r.reason),
        Some(CullReason::MutedTerminalBranch)
    );
    assert_eq!(
        plan.culling_report
            .culled_nodes
            .get(&NodeId(4))
            .map(|r| r.reason),
        Some(CullReason::DisconnectedFromSink)
    );
    assert_eq!(plan.culling_report.saved_dsp_us, 480);
}

#[test]
fn test_sidechain_wakeup_and_channel_warning() {
    let mut g = AudioGraphSpec::new();
    must_ok(
        g.add_node(
            AudioNodeSpec::new(NodeId(1), "静默触发源", NodeKind::InstrumentGenerator)
                .with_channels(0, 1)
                .with_silence(50, 0),
        ),
    );
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(2),
        "活跃铺底合成器",
        NodeKind::InstrumentGenerator,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(3),
        "闪避压缩器",
        NodeKind::SidechainDetector,
    )));
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(4),
        "主输出",
        NodeKind::MasterOutput,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::sidechain(
        EdgeId(1),
        NodeId(1),
        NodeId(3),
        SidechainTapPoint::PreFader,
        true,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(2),
        NodeId(2),
        NodeId(3),
        EdgeKind::MainAudio,
    )));
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(3),
        NodeId(3),
        NodeId(4),
        EdgeKind::MainAudio,
    )));

    let plan = must_ok(compile_audio_graph_plan(&g, &SchedulerConfig::default()));
    assert!(plan.culling_report.active_nodes.contains(&NodeId(1)));
    assert_eq!(plan.sidechain_analysis.tap_warnings_zh.len(), 1);
    assert!(plan.sidechain_analysis.tap_warnings_zh[0].contains("超出源节点"));
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut g = AudioGraphSpec::new();
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(1),
        "节点一",
        NodeKind::EffectProcessor,
    )));
    let dup_err = g.add_node(AudioNodeSpec::new(
        NodeId(1),
        "重复节点",
        NodeKind::EffectProcessor,
    ));
    assert!(matches!(
        dup_err,
        Err(GraphSpecError::DuplicateNodeId(NodeId(1)))
    ));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("节点标识重复"));
    }

    let self_loop = g.add_edge(AudioEdgeSpec::audio(
        EdgeId(9),
        NodeId(1),
        NodeId(1),
        EdgeKind::MainAudio,
    ));
    assert!(matches!(
        self_loop,
        Err(GraphSpecError::SelfLoopForbidden { .. })
    ));
    if let Err(e) = self_loop {
        assert!(e.to_string().contains("零延迟自环"));
    }

    let bad_cfg = SchedulerConfig {
        max_workers: 0,
        ..SchedulerConfig::default()
    };
    let cfg_err = compile_audio_graph_plan(&g, &bad_cfg);
    assert!(matches!(
        cfg_err,
        Err(GraphSpecError::InvalidSchedulerConfig(_))
    ));
    if let Err(e) = cfg_err {
        assert!(e.to_string().contains("并行工作线程数"));
    }
}

#[test]
fn test_state_mutation_and_node_removal_recompilation() {
    let mut g = build_standard_mix_graph();
    let cfg = SchedulerConfig::default();

    let plan_before = must_ok(compile_audio_graph_plan(&g, &cfg));
    must_ok(g.set_node_run_state(NodeId(3), NodeRunState::Muted));
    let plan_after = must_ok(compile_audio_graph_plan(&g, &cfg));
    assert_ne!(plan_before.plan_fingerprint, plan_after.plan_fingerprint);
    assert!(!plan_after.culling_report.active_nodes.contains(&NodeId(3)));
    assert!(!plan_after.culling_report.active_nodes.contains(&NodeId(11)));

    assert!(g.remove_node(NodeId(11)).is_some());
    let plan_removed = must_ok(compile_audio_graph_plan(&g, &cfg));
    assert!(verify_execution_plan_invariants(&g, &cfg, &plan_removed).passed);
}

#[test]
fn test_large_multi_cycle_scc_greedy_min_cut() {
    let mut g = AudioGraphSpec::new();
    for i in 1..=8u64 {
        must_ok(g.add_node(AudioNodeSpec::new(
            NodeId(i),
            format!("总线{}", i),
            NodeKind::MixerBus,
        )));
    }
    must_ok(g.add_node(AudioNodeSpec::new(
        NodeId(99),
        "主输出",
        NodeKind::MasterOutput,
    )));
    let mut eid = 1u64;
    for i in 1..=7u64 {
        must_ok(
            g.add_edge(
                AudioEdgeSpec::audio(EdgeId(eid), NodeId(i), NodeId(i + 1), EdgeKind::MainAudio)
                    .with_cut_weight(100),
            ),
        );
        eid += 1;
    }
    for i in 2..=8u64 {
        must_ok(
            g.add_edge(
                AudioEdgeSpec::audio(EdgeId(eid), NodeId(i), NodeId(1), EdgeKind::AuxSend)
                    .with_cut_weight(10)
                    .with_fallback(true),
            ),
        );
        eid += 1;
    }
    must_ok(
        g.add_edge(
            AudioEdgeSpec::audio(EdgeId(eid), NodeId(8), NodeId(4), EdgeKind::AuxSend)
                .with_cut_weight(12)
                .with_fallback(true),
        ),
    );
    eid += 1;
    must_ok(g.add_edge(AudioEdgeSpec::audio(
        EdgeId(eid),
        NodeId(8),
        NodeId(99),
        EdgeKind::MainAudio,
    )));

    let cfg = SchedulerConfig {
        feedback_policy: FeedbackPolicy::AutoBreakMinCut,
        enable_idle_culling: false,
        ..SchedulerConfig::default()
    };
    let plan = must_ok(compile_audio_graph_plan(&g, &cfg));
    assert!(!plan.feedback_delay_breaks.is_empty());
    assert_eq!(plan.topological_order.len(), 9);
    assert!(verify_execution_plan_invariants(&g, &cfg, &plan).passed);
}

#[test]
fn test_invariant_verifier_detects_tampered_fingerprint() {
    let g = build_standard_mix_graph();
    let cfg = SchedulerConfig::default();
    let mut plan = must_ok(compile_audio_graph_plan(&g, &cfg));
    plan.plan_fingerprint ^= 0x55aa;

    let inv = verify_execution_plan_invariants(&g, &cfg, &plan);
    assert!(!inv.passed);
    assert!(
        inv.violations
            .iter()
            .any(|v| v.code == "INV_FINGERPRINT_TAMPERED")
    );
}
