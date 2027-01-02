use super::{
    AuditCode, ChannelLayout, CompensationMode, DagEdge, DagNode, DagPort, EdgeKind,
    LatencyBreakdown, NodeKind, PdcDag, PdcDagError, PortDirection, PortRole, audit_pdc_plan,
    broadcast_strict_policy, diff_pdc_plans, live_tracking_policy, mastering_precision_policy,
    solve_pdc_plan, studio_mixing_policy, verify_plan_fingerprint,
};

fn make_port(
    port_id: &str,
    direction: PortDirection,
    role: PortRole,
    layout: ChannelLayout,
) -> DagPort {
    DagPort {
        port_id: port_id.to_string(),
        direction,
        role,
        layout,
        label: port_id.to_string(),
    }
}

fn build_sidechain_bass_ducking_dag() -> Result<PdcDag, PdcDagError> {
    let mut dag = PdcDag::new();

    dag.add_node(
        DagNode::new("kick", "底鼓轨", NodeKind::AudioTrack)
            .with_latency(LatencyBreakdown {
                plugin_frames: 64,
                lookahead_frames: 32,
                oversampling_frames: 0,
                hardware_frames: 0,
                resampling_frames: 0,
            })
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Mono,
            ))
            .with_port(make_port(
                "sc_out",
                PortDirection::Output,
                PortRole::SidechainKey,
                ChannelLayout::Mono,
            )),
    )?;

    dag.add_node(
        DagNode::new("bass", "贝斯轨", NodeKind::AudioTrack)
            .with_latency(LatencyBreakdown::from_plugin(256))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            )),
    )?;

    dag.add_node(
        DagNode::new("bass_comp", "贝斯侧链压缩", NodeKind::PluginInsert)
            .with_latency(LatencyBreakdown {
                plugin_frames: 128,
                lookahead_frames: 64,
                oversampling_frames: 0,
                hardware_frames: 0,
                resampling_frames: 0,
            })
            .with_port(make_port(
                "in",
                PortDirection::Input,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            ))
            .with_port(make_port(
                "sc_in",
                PortDirection::Input,
                PortRole::SidechainKey,
                ChannelLayout::Mono,
            ))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            )),
    )?;

    dag.add_node(
        DagNode::new("master", "主总线", NodeKind::MasterBus)
            .with_latency(LatencyBreakdown::from_plugin(512))
            .with_port(make_port(
                "in",
                PortDirection::Input,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            ))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            )),
    )?;

    dag.add_edge(DagEdge::new(
        "e_bass_to_comp",
        "bass",
        "out",
        "bass_comp",
        "in",
        EdgeKind::MainSignal,
    ))?;
    dag.add_edge(DagEdge::new(
        "e_kick_sc",
        "kick",
        "sc_out",
        "bass_comp",
        "sc_in",
        EdgeKind::SidechainKey,
    ))?;
    dag.add_edge(DagEdge::new(
        "e_comp_to_master",
        "bass_comp",
        "out",
        "master",
        "in",
        EdgeKind::MainSignal,
    ))?;
    dag.add_edge(DagEdge::new(
        "e_kick_to_master",
        "kick",
        "out",
        "master",
        "in",
        EdgeKind::MainSignal,
    ))?;

    Ok(dag)
}

#[test]
fn sidechain_key_delayed_to_match_main_path() -> Result<(), PdcDagError> {
    let dag = build_sidechain_bass_ducking_dag()?;
    let policy = studio_mixing_policy();
    let plan = solve_pdc_plan(&dag, &policy)?;

    let sc_delay = plan.delay_lines.get("e_kick_sc");
    assert!(sc_delay.is_some());
    if let Some(dl) = sc_delay {
        assert_eq!(dl.delay_frames, 160);
    }

    let kick_to_master = plan.delay_lines.get("e_kick_to_master");
    assert!(kick_to_master.is_some());
    if let Some(dl) = kick_to_master {
        assert_eq!(dl.delay_frames, 352);
    }

    assert_eq!(plan.max_output_latency_frames, 960);
    verify_plan_fingerprint(&plan, &policy)?;
    let report = audit_pdc_plan(&dag, &policy, &plan);
    assert_eq!(report.error_count, 0);
    assert!(report.sample_accurate_aligned);
    Ok(())
}

#[test]
fn longer_sidechain_path_shifts_main_path_forward() -> Result<(), PdcDagError> {
    let mut dag = PdcDag::new();
    dag.add_node(
        DagNode::new("sc_src", "侧链键控源", NodeKind::SidechainBus)
            .with_latency(LatencyBreakdown::from_plugin(1024))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::SidechainKey,
                ChannelLayout::Mono,
            )),
    )?;
    dag.add_node(
        DagNode::new("vocal", "人声轨", NodeKind::AudioTrack)
            .with_latency(LatencyBreakdown::from_plugin(128))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Mono,
            )),
    )?;
    dag.add_node(
        DagNode::new("ducker", "闪避器", NodeKind::PluginInsert)
            .with_latency(LatencyBreakdown::from_plugin(64))
            .with_port(make_port(
                "in",
                PortDirection::Input,
                PortRole::MainAudio,
                ChannelLayout::Mono,
            ))
            .with_port(make_port(
                "sc_in",
                PortDirection::Input,
                PortRole::SidechainKey,
                ChannelLayout::Mono,
            ))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Mono,
            )),
    )?;
    dag.add_edge(DagEdge::new(
        "e_vocal",
        "vocal",
        "out",
        "ducker",
        "in",
        EdgeKind::MainSignal,
    ))?;
    dag.add_edge(DagEdge::new(
        "e_sc",
        "sc_src",
        "out",
        "ducker",
        "sc_in",
        EdgeKind::SidechainKey,
    ))?;

    let policy = studio_mixing_policy();
    let plan = solve_pdc_plan(&dag, &policy)?;
    let ducker_res = plan.node_results.get("ducker");
    assert!(ducker_res.is_some());
    if let Some(res) = ducker_res {
        assert!(res.sidechain_shifted_main);
        assert_eq!(res.effective_input_arrival_frames, 1024);
        assert_eq!(res.output_arrival_frames, 1088);
    }
    let vocal_dl = plan.delay_lines.get("e_vocal");
    assert!(vocal_dl.is_some());
    if let Some(dl) = vocal_dl {
        assert_eq!(dl.delay_frames, 896);
    }
    Ok(())
}

#[test]
fn cycle_detection_returns_chinese_error() -> Result<(), PdcDagError> {
    let mut dag = PdcDag::new();
    dag.add_node(
        DagNode::new("a", "节点甲", NodeKind::AuxBus)
            .with_port(make_port(
                "in",
                PortDirection::Input,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            ))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            )),
    )?;
    dag.add_node(
        DagNode::new("b", "节点乙", NodeKind::AuxBus)
            .with_port(make_port(
                "in",
                PortDirection::Input,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            ))
            .with_port(make_port(
                "out",
                PortDirection::Output,
                PortRole::MainAudio,
                ChannelLayout::Stereo,
            )),
    )?;
    dag.add_edge(DagEdge::new(
        "e1",
        "a",
        "out",
        "b",
        "in",
        EdgeKind::MainSignal,
    ))?;
    dag.add_edge(DagEdge::new(
        "e2",
        "b",
        "out",
        "a",
        "in",
        EdgeKind::MainSignal,
    ))?;

    let result = solve_pdc_plan(&dag, &studio_mixing_policy());
    assert!(matches!(result, Err(PdcDagError::CycleDetected(_))));
    if let Err(err) = result {
        assert!(err.message_zh().contains("循环依赖"));
    }
    Ok(())
}

#[test]
fn record_low_latency_mode_skips_armed_compensation() -> Result<(), PdcDagError> {
    let mut dag = build_sidechain_bass_ducking_dag()?;
    dag.set_node_record_armed("bass_comp", true)?;
    let policy = live_tracking_policy();
    let plan = solve_pdc_plan(&dag, &policy)?;
    let report = audit_pdc_plan(&dag, &policy, &plan);
    assert!(!report.sample_accurate_aligned);
    assert!(
        report
            .findings
            .iter()
            .any(|f| matches!(f.code, AuditCode::RecordLowLatencyDrop))
    );
    Ok(())
}

#[test]
fn plan_diff_detects_delay_change_and_crossfade() -> Result<(), PdcDagError> {
    let mut dag = build_sidechain_bass_ducking_dag()?;
    let policy = studio_mixing_policy();
    let old_plan = solve_pdc_plan(&dag, &policy)?;
    dag.update_node_latency("bass", LatencyBreakdown::from_plugin(1024))?;
    let new_plan = solve_pdc_plan(&dag, &policy)?;

    let diff = diff_pdc_plans(&old_plan, &new_plan, policy.crossfade_frames_on_change);
    assert!(!diff.changed_delay_lines.is_empty());
    assert!(diff.glitch_free_transition_possible);
    assert!(diff.new_max_latency_frames > diff.old_max_latency_frames);
    Ok(())
}

#[test]
fn broadcast_strict_rejects_mono_to_stereo_mismatch() -> Result<(), PdcDagError> {
    let dag = build_sidechain_bass_ducking_dag()?;
    let policy = broadcast_strict_policy();
    let result = solve_pdc_plan(&dag, &policy);
    assert!(matches!(
        result,
        Err(PdcDagError::IncompatibleChannelLayout { .. })
    ));
    if let Err(err) = result {
        assert!(err.message_zh().contains("声道布局不兼容"));
    }
    Ok(())
}

#[test]
fn presets_and_bypassed_mode_validate() -> Result<(), PdcDagError> {
    let mastering = mastering_precision_policy();
    assert!(mastering.validate().is_ok());

    let mut bypassed = studio_mixing_policy();
    bypassed.compensation_mode = CompensationMode::Bypassed;
    let dag = build_sidechain_bass_ducking_dag()?;
    let plan = solve_pdc_plan(&dag, &bypassed)?;
    assert_eq!(plan.compensated_edge_count, 0);
    assert_eq!(plan.total_delay_buffer_samples, 0);
    Ok(())
}
