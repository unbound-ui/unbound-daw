use super::{
    LatencyDirection, LatencyUnitPreference, NodeLatencySpec, PipewireLatencyGraph,
    PipewireLatencyOffsetError, PipewireQuantumConfig, ResolvedUnitSource, SpaLatencyOffsetProp,
};

#[test]
fn quantum_config_validates_bounds() {
    assert_eq!(
        PipewireQuantumConfig::new(0, 128),
        Err(PipewireLatencyOffsetError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        PipewireQuantumConfig::new(384_001, 128),
        Err(PipewireLatencyOffsetError::InvalidSampleRate {
            sample_rate_hz: 384_001
        })
    );
    assert_eq!(
        PipewireQuantumConfig::new(48_000, 0),
        Err(PipewireLatencyOffsetError::InvalidQuantum { quantum_frames: 0 })
    );
    assert_eq!(
        PipewireQuantumConfig::new(48_000, 16_385),
        Err(PipewireLatencyOffsetError::InvalidQuantum {
            quantum_frames: 16_385
        })
    );
}

#[test]
fn quantum_duration_and_dual_unit_rounding() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(48_000, 128)?;
    assert_eq!(cfg.quantum_duration_ns()?, 2_666_667);
    assert_eq!(cfg.samples_to_ns_round(48)?, 1_000_000);
    assert_eq!(cfg.ns_to_samples_round(1_000_000)?, 48);
    assert_eq!(cfg.samples_to_ns_round(-48)?, -1_000_000);
    assert_eq!(cfg.ns_to_samples_round(-1_000_000)?, -48);
    Ok(())
}

#[test]
fn resolve_dual_units_consistency_and_mismatch() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(48_000, 64)?;
    let tol = cfg.default_dual_unit_tolerance_ns()?;
    let prop = SpaLatencyOffsetProp::with_dual_units(1, LatencyDirection::Input, 1_000_000, 48)?;
    let resolved = prop.resolve(&cfg, LatencyUnitPreference::RequireConsistent, tol)?;
    assert_eq!(resolved.source_unit, ResolvedUnitSource::DualVerified);
    assert_eq!(resolved.resolved_ns, 1_000_000);
    assert_eq!(resolved.resolved_samples, 48);
    assert_eq!(resolved.rounding_error_ns, 0);

    let mismatched =
        SpaLatencyOffsetProp::with_dual_units(2, LatencyDirection::Output, 1_000_000, 64)?;
    let err = mismatched.resolve(&cfg, LatencyUnitPreference::RequireConsistent, tol);
    assert!(matches!(
        err,
        Err(PipewireLatencyOffsetError::DualUnitMismatch { node_id: 2, .. })
    ));

    let prefer_ns = mismatched.resolve(&cfg, LatencyUnitPreference::PreferNanoseconds, tol)?;
    assert_eq!(prefer_ns.source_unit, ResolvedUnitSource::FromNanoseconds);
    assert_eq!(prefer_ns.resolved_ns, 1_000_000);

    let prefer_samples = mismatched.resolve(&cfg, LatencyUnitPreference::PreferSamples, tol)?;
    assert_eq!(prefer_samples.source_unit, ResolvedUnitSource::FromSamples);
    assert_eq!(prefer_samples.resolved_samples, 64);
    Ok(())
}

#[test]
fn resolve_missing_property_behavior() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(44_100, 128)?;
    let empty = SpaLatencyOffsetProp::empty(9, LatencyDirection::Input);
    let defaulted = empty.resolve(&cfg, LatencyUnitPreference::PreferNanoseconds, 0)?;
    assert_eq!(defaulted.source_unit, ResolvedUnitSource::ZeroDefault);
    assert_eq!(defaulted.resolved_ns, 0);
    assert_eq!(
        empty.resolve(&cfg, LatencyUnitPreference::RequireConsistent, 0),
        Err(PipewireLatencyOffsetError::MissingLatencyProperty { node_id: 9 })
    );
    Ok(())
}

#[test]
fn offset_range_validation_errors_are_chinese() {
    let err_ns =
        SpaLatencyOffsetProp::with_nanoseconds(7, LatencyDirection::Output, 20_000_000_000);
    assert!(matches!(
        err_ns,
        Err(PipewireLatencyOffsetError::OffsetOutOfRange { node_id: 7, .. })
    ));
    if let Err(e) = err_ns {
        assert!(e.to_string().contains("超出允许范围"));
    }

    let err_rate = SpaLatencyOffsetProp::with_samples(8, LatencyDirection::Input, -5_000_000);
    assert!(matches!(
        err_rate,
        Err(PipewireLatencyOffsetError::RateOffsetOutOfRange { node_id: 8, .. })
    ));
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("超出允许范围"));
    }
}

#[test]
fn graph_aggregates_parallel_branches_and_critical_path() -> Result<(), PipewireLatencyOffsetError>
{
    let cfg = PipewireQuantumConfig::new(48_000, 128)?;
    let mut graph = PipewireLatencyGraph::new(cfg);

    let capture = NodeLatencySpec::new(
        1,
        "capture-mic",
        LatencyDirection::Input,
        500_000,
        100_000,
        1,
        SpaLatencyOffsetProp::with_samples(1, LatencyDirection::Input, 24)?,
    )?;
    let branch_fast = NodeLatencySpec::new(
        2,
        "dry-bus",
        LatencyDirection::Output,
        200_000,
        50_000,
        0,
        SpaLatencyOffsetProp::empty(2, LatencyDirection::Output),
    )?;
    let branch_slow = NodeLatencySpec::new(
        3,
        "fx-chain",
        LatencyDirection::Output,
        1_200_000,
        300_000,
        0,
        SpaLatencyOffsetProp::with_nanoseconds(3, LatencyDirection::Output, 500_000)?,
    )?;
    let master_out = NodeLatencySpec::new(
        4,
        "playback-sink",
        LatencyDirection::Output,
        400_000,
        100_000,
        1,
        SpaLatencyOffsetProp::with_nanoseconds(4, LatencyDirection::Output, -200_000)?,
    )?;

    graph.add_node(capture)?;
    graph.add_node(branch_fast)?;
    graph.add_node(branch_slow)?;
    graph.add_node(master_out)?;
    graph.connect(1, 2)?;
    graph.connect(1, 3)?;
    graph.connect(2, 4)?;
    graph.connect(3, 4)?;

    let summary = graph.aggregate_end_to_end(LatencyUnitPreference::PreferNanoseconds, 20_000)?;
    assert_eq!(summary.critical_path, vec![1, 3, 4]);
    assert_eq!(summary.branch_alignment_delays_ns.get(&4), Some(&1_750_000));
    assert_eq!(summary.total_input_offset_ns, 500_000);
    assert_eq!(summary.total_output_offset_ns, 300_000);
    assert_eq!(summary.total_end_to_end_ns, 8_733_334);
    assert!(summary.within_budget_ns(10_000_000));
    assert!(!summary.within_budget_ns(5_000_000));
    assert!(summary.underflow_clamped_nodes.is_empty());
    Ok(())
}

#[test]
fn graph_rejects_self_edge_and_cycles() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(48_000, 128)?;
    let mut graph = PipewireLatencyGraph::new(cfg);
    graph.add_node(NodeLatencySpec::new(
        1,
        "node-a",
        LatencyDirection::Input,
        100_000,
        0,
        0,
        SpaLatencyOffsetProp::empty(1, LatencyDirection::Input),
    )?)?;
    graph.add_node(NodeLatencySpec::new(
        2,
        "node-b",
        LatencyDirection::Output,
        100_000,
        0,
        0,
        SpaLatencyOffsetProp::empty(2, LatencyDirection::Output),
    )?)?;

    assert_eq!(
        graph.connect(1, 1),
        Err(PipewireLatencyOffsetError::SelfEdgeNotAllowed { node_id: 1 })
    );
    graph.connect(1, 2)?;
    assert!(matches!(
        graph.connect(2, 1),
        Err(PipewireLatencyOffsetError::CycleDetected { .. })
    ));
    assert_eq!(graph.topological_order()?, vec![1, 2]);
    Ok(())
}

#[test]
fn underflow_clamping_and_bypassed_node() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(48_000, 64)?;
    let mut graph = PipewireLatencyGraph::new(cfg);
    let clamped = NodeLatencySpec::new(
        1,
        "early-node",
        LatencyDirection::Input,
        100_000,
        0,
        0,
        SpaLatencyOffsetProp::with_nanoseconds(1, LatencyDirection::Input, -500_000)?,
    )?;
    let mut bypassed = NodeLatencySpec::new(
        2,
        "bypassed-fx",
        LatencyDirection::Output,
        5_000_000,
        1_000_000,
        2,
        SpaLatencyOffsetProp::empty(2, LatencyDirection::Output),
    )?;
    bypassed.set_bypassed(true);

    graph.add_node(clamped)?;
    graph.add_node(bypassed)?;
    graph.connect(1, 2)?;

    let summary = graph.aggregate_end_to_end(LatencyUnitPreference::PreferNanoseconds, 0)?;
    assert_eq!(summary.total_end_to_end_ns, 0);
    assert!(summary.underflow_clamped_nodes.contains(&1));
    assert_eq!(
        summary.node_breakdowns.get(&2).map(|b| b.bypassed),
        Some(true)
    );
    Ok(())
}

#[test]
fn simulate_offset_sweep_does_not_mutate_graph() -> Result<(), PipewireLatencyOffsetError> {
    let cfg = PipewireQuantumConfig::new(96_000, 128)?;
    let mut graph = PipewireLatencyGraph::new(cfg);
    graph.add_node(NodeLatencySpec::new(
        10,
        "sink",
        LatencyDirection::Output,
        1_000_000,
        0,
        0,
        SpaLatencyOffsetProp::with_nanoseconds(10, LatencyDirection::Output, 0)?,
    )?)?;

    let sweep = graph.simulate_offset_sweep(
        10,
        &[0, 500_000, 1_000_000],
        LatencyUnitPreference::PreferNanoseconds,
        10_000,
    )?;
    assert_eq!(sweep.len(), 3);
    assert_eq!(sweep[0].total_end_to_end_ns, 1_000_000);
    assert_eq!(sweep[1].total_end_to_end_ns, 1_500_000);
    assert_eq!(sweep[2].total_end_to_end_ns, 2_000_000);

    let after = graph.aggregate_end_to_end(LatencyUnitPreference::PreferNanoseconds, 10_000)?;
    assert_eq!(after.total_end_to_end_ns, 1_000_000);
    Ok(())
}
