use super::{
    BusNodeKind, ExportNode, NamingCollisionPolicy, NamingContext, NamingTemplate, NodeId,
    RoutingEdge, RoutingEdgeKind, StemChannelLayout, StemExportGraph, StemExportOptions,
    StemExportPlanError, StemGroupId, StemRenderMode, StemScope, StemTailPolicy,
    build_stem_export_plan, sanitize_filename, topological_sort_layers, transitive_dependencies,
};
use std::collections::BTreeMap;

fn make_node(
    id: u64,
    name: &str,
    track_index: u32,
    kind: BusNodeKind,
    tail_ms: u32,
    included: bool,
) -> ExportNode {
    ExportNode {
        id: NodeId(id),
        name: name.to_string(),
        track_index,
        kind,
        muted: false,
        soloed: false,
        channel_count: 2,
        tail_ms,
        included_in_export: included,
        parent_group: Some(StemGroupId(1)),
    }
}

fn default_options(template_str: &str) -> Result<StemExportOptions, StemExportPlanError> {
    let mut group_names = BTreeMap::new();
    group_names.insert(StemGroupId(1), "Drums".to_string());
    Ok(StemExportOptions {
        scope: StemScope::SelectedOnly,
        render_mode: StemRenderMode::PostGroupBus,
        tail_policy: StemTailPolicy::AutoMaxDependency,
        channel_layout: StemChannelLayout::PreserveSource,
        collision_policy: NamingCollisionPolicy::SuffixIndex,
        template: NamingTemplate::parse(template_str)?,
        group_names,
        date: "20261231".to_string(),
        bpm: 120,
        sample_rate: 48000,
        bit_depth: 24,
        ext: "wav".to_string(),
        max_filename_len: 64,
        include_sidechain_deps: true,
        include_aux_deps: true,
    })
}

fn sample_dag() -> Result<StemExportGraph, StemExportPlanError> {
    let mut graph = StemExportGraph::new();
    graph.insert_node(make_node(1, "Kick", 1, BusNodeKind::AudioTrack, 120, true))?;
    graph.insert_node(make_node(2, "Snare", 2, BusNodeKind::AudioTrack, 240, true))?;
    graph.insert_node(make_node(3, "DrumBus", 3, BusNodeKind::GroupBus, 500, true))?;
    graph.insert_node(make_node(
        4,
        "ReverbAux",
        4,
        BusNodeKind::AuxSendBus,
        2500,
        true,
    ))?;
    graph.insert_node(make_node(5, "Master", 5, BusNodeKind::MasterBus, 300, true))?;
    graph.add_edge(RoutingEdge {
        source: NodeId(1),
        target: NodeId(3),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(2),
        target: NodeId(3),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(2),
        target: NodeId(4),
        kind: RoutingEdgeKind::PostFaderSend,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(3),
        target: NodeId(5),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(4),
        target: NodeId(5),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;
    Ok(graph)
}

#[test]
fn test_topological_layers_and_parallel_grouping() -> Result<(), StemExportPlanError> {
    let graph = sample_dag()?;
    let layers = topological_sort_layers(&graph, true, true)?;
    assert_eq!(
        layers,
        vec![
            vec![NodeId(1), NodeId(2)],
            vec![NodeId(3), NodeId(4)],
            vec![NodeId(5)],
        ]
    );
    Ok(())
}

#[test]
fn test_cycle_detection_returns_chinese_error() -> Result<(), StemExportPlanError> {
    let mut graph = StemExportGraph::new();
    graph.insert_node(make_node(10, "BusA", 1, BusNodeKind::GroupBus, 100, true))?;
    graph.insert_node(make_node(20, "BusB", 2, BusNodeKind::GroupBus, 100, true))?;
    graph.add_edge(RoutingEdge {
        source: NodeId(10),
        target: NodeId(20),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(20),
        target: NodeId(10),
        kind: RoutingEdgeKind::SidechainKey,
        enabled: true,
    })?;
    let err = graph.validate().err();
    assert!(matches!(
        err,
        Some(StemExportPlanError::CycleDetected { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("环路"));
    }
    Ok(())
}

#[test]
fn test_dangling_edge_and_self_loop_rejected() -> Result<(), StemExportPlanError> {
    let mut graph = StemExportGraph::new();
    graph.insert_node(make_node(1, "Vocal", 1, BusNodeKind::AudioTrack, 0, true))?;
    let self_loop = graph.add_edge(RoutingEdge {
        source: NodeId(1),
        target: NodeId(1),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    });
    assert!(matches!(
        self_loop,
        Err(StemExportPlanError::SelfLoop(NodeId(1)))
    ));

    let dangling = graph.add_edge(RoutingEdge {
        source: NodeId(1),
        target: NodeId(99),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    });
    assert!(matches!(
        dangling,
        Err(StemExportPlanError::DanglingEdge {
            source: NodeId(1),
            target: NodeId(99)
        })
    ));
    Ok(())
}

#[test]
fn test_transitive_dependencies_respect_sidechain_and_aux_flags() -> Result<(), StemExportPlanError>
{
    let mut graph = sample_dag()?;
    graph.insert_node(make_node(6, "Bass", 6, BusNodeKind::AudioTrack, 50, true))?;
    graph.add_edge(RoutingEdge {
        source: NodeId(1),
        target: NodeId(6),
        kind: RoutingEdgeKind::SidechainKey,
        enabled: true,
    })?;
    graph.add_edge(RoutingEdge {
        source: NodeId(6),
        target: NodeId(5),
        kind: RoutingEdgeKind::MainOutput,
        enabled: true,
    })?;

    let with_all = transitive_dependencies(&graph, NodeId(5), true, true);
    assert!(with_all.contains(&NodeId(1)));
    assert!(with_all.contains(&NodeId(4)));
    assert!(with_all.contains(&NodeId(6)));

    let without_aux = transitive_dependencies(&graph, NodeId(5), true, false);
    assert!(without_aux.contains(&NodeId(4)));
    assert!(without_aux.contains(&NodeId(1)));

    let bass_no_sc = transitive_dependencies(&graph, NodeId(6), false, false);
    assert!(!bass_no_sc.contains(&NodeId(1)));
    Ok(())
}

#[test]
fn test_solo_and_mute_isolation_in_plan() -> Result<(), StemExportPlanError> {
    let mut graph = sample_dag()?;
    if let Some(kick) = graph.nodes.get_mut(&NodeId(1)) {
        kick.soloed = true;
    }
    if let Some(snare) = graph.nodes.get_mut(&NodeId(2)) {
        snare.muted = true;
    }
    let mut options = default_options("{index:02}_{track}_{mode}.{ext}")?;
    options.scope = StemScope::MasterPlusStems;
    let plan = build_stem_export_plan(&graph, &options)?;
    assert!(!plan.warnings_zh.is_empty());
    let exported_ids: Vec<NodeId> = plan.steps.iter().map(|s| s.node_id).collect();
    assert!(exported_ids.contains(&NodeId(1)));
    assert!(exported_ids.contains(&NodeId(5)));
    assert!(!exported_ids.contains(&NodeId(2)));
    assert!(plan.skipped_nodes.contains(&NodeId(2)));
    Ok(())
}

#[test]
fn test_tail_propagation_auto_max_dependency() -> Result<(), StemExportPlanError> {
    let graph = sample_dag()?;
    let options = default_options("{index:03}_{track}.{ext}")?;
    let plan = build_stem_export_plan(&graph, &options)?;
    let master_step = plan.steps.iter().find(|s| s.node_id == NodeId(5));
    assert_eq!(master_step.map(|s| s.effective_tail_ms), Some(2500));
    assert_eq!(plan.total_estimated_tail_ms, 2500);
    Ok(())
}

#[test]
fn test_naming_template_render_and_sanitization() -> Result<(), StemExportPlanError> {
    let tpl = NamingTemplate::parse("{index:02}_{group}_{track}_{mode}_{bpm}bpm_{channels}.{ext}")?;
    let ctx = NamingContext {
        index: 3,
        track_name: "Lead:Vox/Left*".to_string(),
        bus_name: "音频轨".to_string(),
        group_name: "Vox".to_string(),
        mode: StemRenderMode::PostFader,
        date: "20261231".to_string(),
        bpm: 128,
        sample_rate: 48000,
        bit_depth: 24,
        ext: "wav".to_string(),
        channels: 2,
    };
    let rendered = tpl.render(&ctx, 64)?;
    assert_eq!(rendered, "03_Vox_Lead_Vox_Left_postfader_128bpm_2ch.wav");
    assert_eq!(sanitize_filename("CON.wav", 64), "CON_stem.wav");
    Ok(())
}

#[test]
fn test_invalid_templates_rejected() {
    assert!(matches!(
        NamingTemplate::parse("   "),
        Err(StemExportPlanError::EmptyTemplate)
    ));
    assert!(matches!(
        NamingTemplate::parse("{index:02"),
        Err(StemExportPlanError::UnclosedTemplatePlaceholder(0))
    ));
    assert!(matches!(
        NamingTemplate::parse("{track}}"),
        Err(StemExportPlanError::UnmatchedClosingBrace(_))
    ));
    assert!(matches!(
        NamingTemplate::parse("{unknown_field}"),
        Err(StemExportPlanError::UnknownTemplateToken(_))
    ));
    assert!(matches!(
        NamingTemplate::parse("{index:abc}"),
        Err(StemExportPlanError::InvalidIndexFormat(_))
    ));
}

#[test]
fn test_collision_policies_suffix_hash_and_reject() -> Result<(), StemExportPlanError> {
    let mut graph = StemExportGraph::new();
    graph.insert_node(make_node(1, "Dup", 1, BusNodeKind::AudioTrack, 0, true))?;
    graph.insert_node(make_node(2, "Dup", 2, BusNodeKind::AudioTrack, 0, true))?;

    let reject_opts = {
        let mut o = default_options("{track}.{ext}")?;
        o.collision_policy = NamingCollisionPolicy::Reject;
        o
    };
    assert!(matches!(
        build_stem_export_plan(&graph, &reject_opts),
        Err(StemExportPlanError::FilenameCollision { .. })
    ));

    let suffix_opts = {
        let mut o = default_options("{track}.{ext}")?;
        o.collision_policy = NamingCollisionPolicy::SuffixIndex;
        o
    };
    let suffix_plan = build_stem_export_plan(&graph, &suffix_opts)?;
    assert_eq!(suffix_plan.steps[0].resolved_filename, "Dup.wav");
    assert_eq!(suffix_plan.steps[1].resolved_filename, "Dup_2.wav");

    let hash_opts = {
        let mut o = default_options("{track}.{ext}")?;
        o.collision_policy = NamingCollisionPolicy::HashSuffix;
        o
    };
    let hash_plan = build_stem_export_plan(&graph, &hash_opts)?;
    assert_ne!(
        hash_plan.steps[0].resolved_filename,
        hash_plan.steps[1].resolved_filename
    );
    Ok(())
}

#[test]
fn test_channel_layout_override() -> Result<(), StemExportPlanError> {
    let graph = sample_dag()?;
    let mut opts = default_options("{index:02}_{track}_{channels}.{ext}")?;
    opts.channel_layout = StemChannelLayout::Mono;
    let plan = build_stem_export_plan(&graph, &opts)?;
    assert!(plan.steps.iter().all(|s| s.effective_channels == 1));
    assert!(plan.steps[0].resolved_filename.contains("_1ch.wav"));
    Ok(())
}
