use super::{
    EdgeKind, LowLatencyConfig, MixerNode, NodeKind, PdcError, PluginBypassReason,
    PluginLatencySlot, RoutingEdge, RoutingGraph,
};

fn build_sample_diamond_graph() -> Result<RoutingGraph, PdcError> {
    let mut graph = RoutingGraph::new(48_000)?;

    let mut kick = MixerNode::new("kick", "底鼓轨", NodeKind::AudioTrack, 0);
    kick.add_plugin(PluginLatencySlot::new("k_eq", "低切均衡", 128, false))?;

    let mut snare = MixerNode::new("snare", "军鼓轨", NodeKind::AudioTrack, 0);
    snare.add_plugin(PluginLatencySlot::new("s_lin", "线性相位均衡", 640, false))?;

    let mut drum_bus = MixerNode::new("drum_bus", "鼓组总线", NodeKind::GroupBus, 0);
    drum_bus.add_plugin(PluginLatencySlot::new("d_comp", "总线压缩器", 256, false))?;

    let mut master = MixerNode::new("master", "主输出", NodeKind::MasterOut, 0);
    master.add_plugin(PluginLatencySlot::new("m_lim", "母带限幅器", 128, false))?;

    graph.add_node(kick)?;
    graph.add_node(snare)?;
    graph.add_node(drum_bus)?;
    graph.add_node(master)?;

    graph.add_edge(RoutingEdge::new(
        "e_kick_bus",
        "kick",
        "drum_bus",
        EdgeKind::MainAudio,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_snare_bus",
        "snare",
        "drum_bus",
        EdgeKind::MainAudio,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_bus_master",
        "drum_bus",
        "master",
        EdgeKind::MainAudio,
        0,
    ))?;

    Ok(graph)
}

#[test]
fn diamond_dag_kahn_sort_and_pdc_compensation() -> Result<(), PdcError> {
    let graph = build_sample_diamond_graph()?;
    let topo = graph.kahn_topological_sort();
    assert!(topo.is_dag());
    assert_eq!(topo.order, vec!["kick", "snare", "drum_bus", "master"]);

    let table = graph.solve_pdc_delay_compensation()?;
    assert_eq!(
        table.node_summaries["drum_bus"].max_upstream_arrival_samples,
        640
    );
    assert_eq!(table.branch_table["e_kick_bus"].inserted_delay_samples, 512);
    assert_eq!(table.branch_table["e_snare_bus"].inserted_delay_samples, 0);
    assert_eq!(table.total_system_latency_samples, 1024);
    assert_eq!(table.total_inserted_delay_samples, 512);
    assert!(table.fingerprint.starts_with("pdc-dag-v1:"));
    Ok(())
}

#[test]
fn cycle_detection_locates_and_prefers_cutting_sidechain_edge() -> Result<(), PdcError> {
    let mut graph = RoutingGraph::new(48_000)?;
    graph.add_node(MixerNode::new("bus_a", "总线 A", NodeKind::GroupBus, 0))?;
    graph.add_node(MixerNode::new("bus_b", "总线 B", NodeKind::AuxBus, 0))?;
    graph.add_node(MixerNode::new("master", "主输出", NodeKind::MasterOut, 0))?;

    graph.add_edge(RoutingEdge::new(
        "e_ab",
        "bus_a",
        "bus_b",
        EdgeKind::MainAudio,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_ba_sc",
        "bus_b",
        "bus_a",
        EdgeKind::SidechainKey,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_bm",
        "bus_b",
        "master",
        EdgeKind::MainAudio,
        0,
    ))?;

    let topo = graph.kahn_topological_sort();
    assert!(!topo.is_dag());
    assert_eq!(topo.cycles.len(), 1);
    assert_eq!(topo.cycles[0].suggested_cut_edge_id, "e_ba_sc");

    let err = graph.solve_pdc_delay_compensation();
    assert!(matches!(err, Err(PdcError::CycleDetected { .. })));

    let (truncated, report) = graph.truncate_cycles_for_dag();
    assert_eq!(report.cut_edges.len(), 1);
    assert_eq!(report.cut_edges[0].edge_id, "e_ba_sc");
    assert_eq!(report.cut_edges[0].kind, EdgeKind::SidechainKey);
    assert!(truncated.kahn_topological_sort().is_dag());
    let table = truncated.solve_pdc_delay_compensation()?;
    assert_eq!(table.topo_order, vec!["bus_a", "bus_b", "master"]);
    Ok(())
}

#[test]
fn sidechain_key_and_aux_send_alignment() -> Result<(), PdcError> {
    let mut graph = RoutingGraph::new(48_000)?;

    let mut kick = MixerNode::new("kick", "底鼓", NodeKind::AudioTrack, 0);
    kick.add_plugin(PluginLatencySlot::new("k_sat", "饱和器", 64, false))?;

    let mut bass = MixerNode::new("bass", "贝斯", NodeKind::AudioTrack, 0);
    bass.add_plugin(PluginLatencySlot::new("b_lin", "线性均衡", 512, false))?;

    let mut comp_bus = MixerNode::new("comp_bus", "压缩总线", NodeKind::GroupBus, 0);
    comp_bus.add_plugin(PluginLatencySlot::new("c_sc", "侧链压缩", 128, false))?;

    let mut reverb = MixerNode::new("reverb", "混响总线", NodeKind::AuxBus, 0);
    reverb.add_plugin(PluginLatencySlot::new("r_conv", "卷积混响", 1024, false))?;

    let master = MixerNode::new("master", "主输出", NodeKind::MasterOut, 0);

    graph.add_node(kick)?;
    graph.add_node(bass)?;
    graph.add_node(comp_bus)?;
    graph.add_node(reverb)?;
    graph.add_node(master)?;

    graph.add_edge(RoutingEdge::new(
        "e_bass_main",
        "bass",
        "comp_bus",
        EdgeKind::MainAudio,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_kick_sc",
        "kick",
        "comp_bus",
        EdgeKind::SidechainKey,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_bass_aux_pre",
        "bass",
        "reverb",
        EdgeKind::AuxSendPreFader,
        16,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_comp_master",
        "comp_bus",
        "master",
        EdgeKind::MainAudio,
        0,
    ))?;
    graph.add_edge(RoutingEdge::new(
        "e_reverb_master",
        "reverb",
        "master",
        EdgeKind::AuxSendPostFader,
        0,
    ))?;

    let table = graph.solve_pdc_delay_compensation()?;
    assert_eq!(table.sidechain_alignments.len(), 1);
    let sc = &table.sidechain_alignments[0];
    assert_eq!(sc.raw_key_arrival_samples, 64);
    assert_eq!(sc.main_audio_arrival_samples, 512);
    assert_eq!(sc.inserted_key_delay_samples, 448);
    assert_eq!(sc.aligned_key_arrival_samples, 512);
    assert_eq!(sc.delta_before_comp_samples, -448);
    assert!(sc.is_aligned);

    assert_eq!(table.aux_send_alignments.len(), 2);
    assert_eq!(
        table.branch_table["e_comp_master"].inserted_delay_samples,
        912
    );
    assert_eq!(
        table.branch_table["e_reverb_master"].inserted_delay_samples,
        0
    );
    assert_eq!(table.total_system_latency_samples, 1552);
    Ok(())
}

#[test]
fn low_latency_mode_bypasses_and_restores_plugins() -> Result<(), PdcError> {
    let mut graph = RoutingGraph::new(48_000)?;

    let mut vocal = MixerNode::new("vocal", "人声轨", NodeKind::AudioTrack, 32);
    vocal.add_plugin(PluginLatencySlot::new("v_tune", "音高修正", 16, true))?;
    vocal.add_plugin(PluginLatencySlot::new("v_deess", "去齿音", 96, false))?;
    vocal.add_plugin(PluginLatencySlot::new("v_lin", "线性母带均衡", 512, false))?;

    let mut other = MixerNode::new("other", "伴奏轨", NodeKind::AudioTrack, 0);
    other.add_plugin(PluginLatencySlot::new("o_heavy", "离线重混响", 1024, false))?;

    let mut vocal_bus = MixerNode::new("vocal_bus", "人声总线", NodeKind::GroupBus, 0);
    vocal_bus.add_plugin(PluginLatencySlot::new("vb_comp", "总线压限", 300, false))?;

    graph.add_node(vocal)?;
    graph.add_node(other)?;
    graph.add_node(vocal_bus)?;
    graph.add_edge(RoutingEdge::new(
        "e_v_bus",
        "vocal",
        "vocal_bus",
        EdgeKind::MainAudio,
        0,
    ))?;

    graph.set_record_armed("vocal", true)?;
    let cfg = LowLatencyConfig {
        enabled: true,
        plugin_threshold_samples: 200,
        path_budget_samples: 120,
        preserve_essential_plugins: true,
        include_downstream_busses: true,
    };

    let plan = graph.apply_low_latency_mode(&cfg)?;
    assert!(plan.monitored_nodes.contains("vocal"));
    assert!(plan.affected_paths.contains("vocal_bus"));
    assert!(!plan.affected_paths.contains("other"));

    let bypassed_ids: Vec<&str> = plan
        .bypassed_plugins
        .iter()
        .map(|b| b.plugin_id.as_str())
        .collect();
    assert_eq!(bypassed_ids, vec!["v_deess", "v_lin", "vb_comp"]);
    assert_eq!(
        plan.bypassed_plugins[0].reason,
        PluginBypassReason::LowLatencyPathBudgetExceeded
    );
    assert_eq!(
        plan.bypassed_plugins[1].reason,
        PluginBypassReason::LowLatencySingleExceeds
    );
    assert_eq!(
        plan.bypassed_plugins[2].reason,
        PluginBypassReason::LowLatencySingleExceeds
    );
    assert_eq!(plan.saved_latency_samples, 96 + 512 + 300);
    assert_eq!(
        graph.nodes["vocal"].plugins[0].effective_latency_samples(),
        16
    );
    assert_eq!(
        graph.nodes["other"].plugins[0].effective_latency_samples(),
        1024
    );

    let restored = graph.restore_low_latency_bypasses(&plan)?;
    assert_eq!(restored, 3);
    assert_eq!(
        graph.nodes["vocal"].plugins[2].effective_latency_samples(),
        512
    );
    assert_eq!(
        graph.nodes["vocal_bus"].plugins[0].effective_latency_samples(),
        300
    );
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() -> Result<(), PdcError> {
    let mut graph = RoutingGraph::new(48_000)?;
    let empty_err = graph.add_node(MixerNode::new("  ", "空", NodeKind::AudioTrack, 0));
    assert!(matches!(empty_err, Err(PdcError::EmptyNodeId)));
    assert_eq!(
        empty_err.err().map(|e| e.to_string()).as_deref(),
        Some("节点标识不能为空")
    );

    graph.add_node(MixerNode::new("a", "轨 A", NodeKind::AudioTrack, 0))?;
    let self_loop = graph.add_edge(RoutingEdge::new("self", "a", "a", EdgeKind::MainAudio, 0));
    assert!(matches!(self_loop, Err(PdcError::SelfLoop { .. })));
    if let Err(e) = self_loop {
        assert!(e.to_string().contains("检测到自环路由边"));
    }

    let sr_err = RoutingGraph::new(0);
    assert!(matches!(
        sr_err,
        Err(PdcError::InvalidSampleRate { sample_rate_hz: 0 })
    ));
    if let Err(e) = sr_err {
        assert!(e.to_string().contains("无效的采样率"));
    }

    let bad_cfg = LowLatencyConfig {
        enabled: true,
        plugin_threshold_samples: 0,
        path_budget_samples: 0,
        preserve_essential_plugins: true,
        include_downstream_busses: true,
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(PdcError::InvalidLowLatencyBudget { .. })
    ));
    Ok(())
}

#[test]
fn deterministic_fingerprint_and_aux_send_priority() -> Result<(), PdcError> {
    let g1 = build_sample_diamond_graph()?;
    let g2 = build_sample_diamond_graph()?;
    let t1 = g1.solve_pdc_delay_compensation()?;
    let t2 = g2.solve_pdc_delay_compensation()?;
    assert_eq!(t1.fingerprint, t2.fingerprint);

    let mut cyc = RoutingGraph::new(48_000)?;
    cyc.add_node(MixerNode::new("n1", "节点 1", NodeKind::GroupBus, 0))?;
    cyc.add_node(MixerNode::new("n2", "节点 2", NodeKind::AuxBus, 0))?;
    cyc.add_edge(
        RoutingEdge::new("e_main", "n1", "n2", EdgeKind::MainAudio, 0).with_priority(999),
    )?;
    cyc.add_edge(
        RoutingEdge::new("e_aux", "n2", "n1", EdgeKind::AuxSendPostFader, 0).with_priority(10),
    )?;
    let (_, report) = cyc.truncate_cycles_for_dag();
    assert_eq!(report.cut_edges.len(), 1);
    assert_eq!(report.cut_edges[0].edge_id, "e_aux");
    Ok(())
}
