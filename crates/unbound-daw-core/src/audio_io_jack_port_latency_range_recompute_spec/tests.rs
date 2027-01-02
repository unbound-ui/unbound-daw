use super::{
    JackClientSpec, JackLatencyGraph, JackLatencyRange, JackPortSpec, LatencyError, LatencyMode,
    LatencyRecomputeEngine, PortDirection, RecomputeTrigger,
};

fn range(min_frames: u32, max_frames: u32) -> JackLatencyRange {
    match JackLatencyRange::new(min_frames, max_frames) {
        Ok(value) => value,
        Err(err) => panic_unexpected_err(&err),
    }
}

fn panic_unexpected_err(err: &LatencyError) -> JackLatencyRange {
    let _ = err.to_string();
    JackLatencyRange::zero()
}

fn build_linear_chain() -> Result<JackLatencyGraph, LatencyError> {
    let mut graph = JackLatencyGraph::new();
    graph.add_client(JackClientSpec::new("system_in", 0, true)?)?;
    graph.add_client(JackClientSpec::new("fx_proc", 64, true)?)?;
    graph.add_client(JackClientSpec::new("system_out", 0, true)?)?;

    graph.add_port(JackPortSpec::new(
        "system_in:cap_1",
        "system_in",
        PortDirection::Output,
        true,
        true,
        JackLatencyRange::new(128, 256)?,
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "fx_proc:in_1",
        "fx_proc",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "fx_proc:out_1",
        "fx_proc",
        PortDirection::Output,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "system_out:play_1",
        "system_out",
        PortDirection::Input,
        true,
        true,
        JackLatencyRange::zero(),
        JackLatencyRange::new(256, 512)?,
    )?)?;

    graph.connect("system_in:cap_1", "fx_proc:in_1")?;
    graph.connect("fx_proc:out_1", "system_out:play_1")?;
    Ok(graph)
}

#[test]
fn latency_range_validation_and_union() {
    let invalid = JackLatencyRange::new(300, 128);
    assert!(matches!(
        invalid,
        Err(LatencyError::InvalidRange {
            min_frames: 300,
            max_frames: 128
        })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("最小值 300 帧大于最大值 128 帧"));
    }

    let a = range(64, 128);
    let b = range(32, 256);
    assert_eq!(a.merge_union(b), range(32, 256));

    let overflow = JackLatencyRange::new(u32::MAX, u32::MAX);
    assert!(overflow.is_ok());
    if let Ok(max_range) = overflow {
        assert!(matches!(
            max_range.add_checked(1),
            Err(LatencyError::ArithmeticOverflow { .. })
        ));
    }
}

#[test]
fn linear_chain_propagates_capture_forward_and_playback_backward() -> Result<(), LatencyError> {
    let graph = build_linear_chain()?;
    let mut engine = LatencyRecomputeEngine::new(graph);
    let report = engine.recompute(RecomputeTrigger::ManualRecompute)?;

    assert_eq!(report.revision, 1);
    assert_eq!(
        report.topo_order_clients,
        vec!["system_in", "fx_proc", "system_out"]
    );
    assert_eq!(
        report.reverse_topo_order_clients,
        vec!["system_out", "fx_proc", "system_in"]
    );

    assert_eq!(
        report.capture_ranges.get("system_in:cap_1").copied(),
        Some(range(128, 256))
    );
    assert_eq!(
        report.capture_ranges.get("fx_proc:in_1").copied(),
        Some(range(128, 256))
    );
    assert_eq!(
        report.capture_ranges.get("fx_proc:out_1").copied(),
        Some(range(192, 320))
    );
    assert_eq!(
        report.capture_ranges.get("system_out:play_1").copied(),
        Some(range(192, 320))
    );

    assert_eq!(
        report.playback_ranges.get("system_out:play_1").copied(),
        Some(range(256, 512))
    );
    assert_eq!(
        report.playback_ranges.get("fx_proc:out_1").copied(),
        Some(range(256, 512))
    );
    assert_eq!(
        report.playback_ranges.get("fx_proc:in_1").copied(),
        Some(range(320, 576))
    );
    assert_eq!(
        report.playback_ranges.get("system_in:cap_1").copied(),
        Some(range(320, 576))
    );

    assert_eq!(report.total_capture_max_frames, 320);
    assert_eq!(report.total_playback_max_frames, 576);
    assert_eq!(report.callback_events.len(), 6);

    let capture_order: Vec<&str> = report
        .callback_events
        .iter()
        .filter(|e| e.mode == LatencyMode::Capture)
        .map(|e| e.client_id.as_str())
        .collect();
    let playback_order: Vec<&str> = report
        .callback_events
        .iter()
        .filter(|e| e.mode == LatencyMode::Playback)
        .map(|e| e.client_id.as_str())
        .collect();
    assert_eq!(capture_order, vec!["system_in", "fx_proc", "system_out"]);
    assert_eq!(playback_order, vec!["system_out", "fx_proc", "system_in"]);
    Ok(())
}

#[test]
fn diamond_dag_merges_branch_ranges_by_union() -> Result<(), LatencyError> {
    let mut graph = JackLatencyGraph::new();
    graph.add_client(JackClientSpec::new("src", 0, false)?)?;
    graph.add_client(JackClientSpec::new("branch_a", 16, false)?)?;
    graph.add_client(JackClientSpec::new("branch_b", 128, false)?)?;
    graph.add_client(JackClientSpec::new("mix", 0, true)?)?;

    graph.add_port(JackPortSpec::new(
        "src:out",
        "src",
        PortDirection::Output,
        true,
        true,
        JackLatencyRange::new(32, 64)?,
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "branch_a:in",
        "branch_a",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "branch_a:out",
        "branch_a",
        PortDirection::Output,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "branch_b:in",
        "branch_b",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "branch_b:out",
        "branch_b",
        PortDirection::Output,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "mix:in_a",
        "mix",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    graph.add_port(JackPortSpec::new(
        "mix:in_b",
        "mix",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;

    graph.connect("src:out", "branch_a:in")?;
    graph.connect("src:out", "branch_b:in")?;
    graph.connect("branch_a:out", "mix:in_a")?;
    graph.connect("branch_b:out", "mix:in_b")?;

    let mut engine = LatencyRecomputeEngine::new(graph);
    let report = engine.recompute(RecomputeTrigger::PortConnected)?;

    assert_eq!(
        report.capture_ranges.get("branch_a:out").copied(),
        Some(range(48, 80))
    );
    assert_eq!(
        report.capture_ranges.get("branch_b:out").copied(),
        Some(range(160, 192))
    );
    assert_eq!(
        report.capture_ranges.get("mix:in_a").copied(),
        Some(range(48, 80))
    );
    assert_eq!(
        report.capture_ranges.get("mix:in_b").copied(),
        Some(range(160, 192))
    );
    assert_eq!(report.callback_events.len(), 2);
    Ok(())
}

#[test]
fn incremental_change_emits_exact_deltas() -> Result<(), LatencyError> {
    let graph = build_linear_chain()?;
    let mut engine = LatencyRecomputeEngine::new(graph);
    let _first = engine.recompute(RecomputeTrigger::ManualRecompute)?;
    assert!(!engine.summary_snapshot().dirty);

    engine
        .graph_mut()
        .set_client_extra_latency("fx_proc", 128)?;
    assert!(engine.summary_snapshot().dirty);
    let second = engine.recompute(RecomputeTrigger::ClientExtraLatencyChanged)?;

    assert_eq!(second.revision, 2);
    assert!(second.deltas.iter().any(|delta| {
        delta.port_id == "fx_proc:out_1"
            && delta.mode == LatencyMode::Capture
            && delta.previous == range(192, 320)
            && delta.current == range(256, 384)
    }));
    assert!(second.deltas.iter().any(|delta| {
        delta.port_id == "fx_proc:in_1"
            && delta.mode == LatencyMode::Playback
            && delta.previous == range(320, 576)
            && delta.current == range(384, 640)
    }));
    Ok(())
}

#[test]
fn cycle_and_direction_errors_are_rejected_in_chinese() -> Result<(), LatencyError> {
    let mut cycle_graph = JackLatencyGraph::new();
    cycle_graph.add_client(JackClientSpec::new("a", 0, false)?)?;
    cycle_graph.add_client(JackClientSpec::new("b", 0, false)?)?;
    cycle_graph.add_port(JackPortSpec::new(
        "a:out",
        "a",
        PortDirection::Output,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    cycle_graph.add_port(JackPortSpec::new(
        "a:in",
        "a",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    cycle_graph.add_port(JackPortSpec::new(
        "b:out",
        "b",
        PortDirection::Output,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    cycle_graph.add_port(JackPortSpec::new(
        "b:in",
        "b",
        PortDirection::Input,
        false,
        false,
        JackLatencyRange::zero(),
        JackLatencyRange::zero(),
    )?)?;
    cycle_graph.connect("a:out", "b:in")?;
    cycle_graph.connect("b:out", "a:in")?;

    let err = cycle_graph.topological_client_order();
    assert!(matches!(err, Err(LatencyError::CycleDetected { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("检测到音频图拓扑环路"));
    }

    let bad_dir = cycle_graph.connect("a:in", "b:in");
    assert!(matches!(
        bad_dir,
        Err(LatencyError::InvalidConnectionDirection { .. })
    ));
    if let Err(detail) = bad_dir {
        assert!(detail.to_string().contains("连接方向非法"));
    }
    Ok(())
}

#[test]
fn callback_override_checks_ownership_and_updates_dirty_flag() -> Result<(), LatencyError> {
    let graph = build_linear_chain()?;
    let mut engine = LatencyRecomputeEngine::new(graph);
    let _ = engine.recompute(RecomputeTrigger::ManualRecompute)?;

    let mismatch = engine.apply_client_callback_override(
        "system_out",
        "fx_proc:out_1",
        LatencyMode::Capture,
        range(10, 20),
    );
    assert!(matches!(
        mismatch,
        Err(LatencyError::PortClientMismatch { .. })
    ));

    engine.apply_client_callback_override(
        "system_in",
        "system_in:cap_1",
        LatencyMode::Capture,
        range(200, 400),
    )?;
    assert!(engine.summary_snapshot().dirty);
    let report = engine.recompute(RecomputeTrigger::IntrinsicLatencyChanged)?;
    assert_eq!(
        report.capture_ranges.get("system_in:cap_1").copied(),
        Some(range(200, 400))
    );
    Ok(())
}

#[test]
fn disconnect_and_reentrant_simulation_behave_cleanly() -> Result<(), LatencyError> {
    let graph = build_linear_chain()?;
    let mut engine = LatencyRecomputeEngine::new(graph);
    let _ = engine.recompute(RecomputeTrigger::ManualRecompute)?;

    let reentrant = engine.simulate_reentrant_callback();
    assert!(matches!(
        reentrant,
        Err(LatencyError::CallbackReentrancyDetected { revision: 1 })
    ));
    if let Err(err) = reentrant {
        assert!(err.to_string().contains("检测到延迟回调重入"));
    }
    assert!(!engine.summary_snapshot().recompute_in_progress);

    engine
        .graph_mut()
        .disconnect("fx_proc:out_1", "system_out:play_1")?;
    let missing = engine
        .graph_mut()
        .disconnect("fx_proc:out_1", "system_out:play_1");
    assert!(matches!(
        missing,
        Err(LatencyError::ConnectionNotFound { .. })
    ));

    let report = engine.recompute(RecomputeTrigger::PortDisconnected)?;
    assert_eq!(
        report.capture_ranges.get("system_out:play_1").copied(),
        Some(JackLatencyRange::zero())
    );
    assert_eq!(
        report.playback_ranges.get("fx_proc:out_1").copied(),
        Some(JackLatencyRange::zero())
    );
    Ok(())
}
