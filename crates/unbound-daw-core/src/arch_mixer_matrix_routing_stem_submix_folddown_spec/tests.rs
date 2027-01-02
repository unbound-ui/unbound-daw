use super::{
    BusKind, BusNodeSpec, ChannelFormat, CrosspointSpec, FolddownCoeff, MatrixRoutingError,
    MatrixRoutingGraph, PhaseBranchSample, PhaseSafetyStatus, Polarity, SendTapPoint,
    compute_folddown_matrix, crosspoint_linear_signed, db_to_linear, detect_feedback_cycles,
    effective_solo_set, evaluate_phase_cancellation, linear_to_db, topological_order,
    validate_matrix_graph,
};

fn make_node(id: &str, kind: BusKind, fader_db: f64) -> BusNodeSpec {
    BusNodeSpec {
        id: id.to_string(),
        name: id.to_string(),
        kind,
        format: ChannelFormat::Stereo,
        fader_db,
        muted: false,
        solo: false,
        max_output_db: 18.0,
    }
}

fn make_cp(src: &str, dst: &str, gain_db: f64, polarity: Polarity) -> CrosspointSpec {
    CrosspointSpec {
        source: src.to_string(),
        destination: dst.to_string(),
        gain_db,
        polarity,
        enabled: true,
        tap_point: SendTapPoint::PostFader,
        delay_ms: 0.0,
        pan: 0.0,
    }
}

fn standard_stem_graph() -> MatrixRoutingGraph {
    let mut g = MatrixRoutingGraph::new("主控矩阵下混");
    assert!(
        g.add_node(make_node("in_drums", BusKind::Input, 0.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("in_bass", BusKind::Input, 0.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("stem_rhythm", BusKind::Stem, 0.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("sub_band", BusKind::Submix, -3.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("mtx_broadcast", BusKind::Matrix, 0.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("master", BusKind::Master, 0.0))
            .is_ok()
    );
    assert!(
        g.add_node(make_node("fd_mono", BusKind::Folddown, 0.0))
            .is_ok()
    );

    assert!(
        g.set_crosspoint(make_cp("in_drums", "stem_rhythm", 0.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("in_bass", "stem_rhythm", -2.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("stem_rhythm", "sub_band", 0.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("sub_band", "mtx_broadcast", -1.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("sub_band", "master", 0.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("master", "fd_mono", 0.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.add_folddown_rule(FolddownCoeff {
            source_format: ChannelFormat::Surround51,
            target_format: ChannelFormat::Stereo,
            lfe_included: false,
            lfe_gain_db: -120.0,
            center_gain_db: -3.0,
            surround_gain_db: -3.0,
            height_gain_db: -6.0,
            normalize_rms: true,
        })
        .is_ok()
    );
    g
}

#[test]
fn valid_matrix_graph_passes_full_validation() {
    let g = standard_stem_graph();
    let summary = validate_matrix_graph(&g);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.node_count, 7);
        assert_eq!(s.active_crosspoint_count, 6);
        assert_eq!(s.topo_order.len(), 7);
        assert_eq!(s.folddown_reports.len(), 1);
        assert!(s.phase_warnings.is_empty());
        assert!(s.max_predicted_bus_db <= 18.0);
    }
}

#[test]
fn db_and_linear_roundtrip_and_polarity_sign() {
    let unity = db_to_linear(0.0);
    assert!(unity.is_ok());
    if let Ok(val) = unity {
        assert!((val - 1.0).abs() < 1e-9);
    }
    let silence = db_to_linear(-120.0);
    assert!(silence.is_ok());
    if let Ok(val) = silence {
        assert_eq!(val, 0.0);
    }
    assert!((linear_to_db(0.5) - (-6.0205999)).abs() < 1e-3);
    assert!(db_to_linear(f64::NAN).is_err());

    let cp_inv = make_cp("a", "b", 0.0, Polarity::Inverted);
    let signed = crosspoint_linear_signed(&cp_inv);
    assert!(signed.is_ok());
    if let Ok(val) = signed {
        assert!((val + 1.0).abs() < 1e-9);
    }
    assert_eq!(Polarity::Normal.toggled(), Polarity::Inverted);
}

#[test]
fn rejects_self_loop_and_missing_nodes() {
    let mut g = standard_stem_graph();
    let err = g.set_crosspoint(make_cp("stem_rhythm", "stem_rhythm", 0.0, Polarity::Normal));
    assert!(matches!(err, Err(MatrixRoutingError::SelfLoop { .. })));

    let missing = g.set_crosspoint(make_cp("ghost", "master", 0.0, Polarity::Normal));
    assert!(matches!(
        missing,
        Err(MatrixRoutingError::MissingNode { .. })
    ));
}

#[test]
fn detects_multi_hop_feedback_cycle_and_blocks_validation() {
    let mut g = standard_stem_graph();
    assert!(
        g.set_crosspoint(make_cp(
            "mtx_broadcast",
            "stem_rhythm",
            -6.0,
            Polarity::Normal
        ))
        .is_ok()
    );

    let cycles = detect_feedback_cycles(&g);
    assert_eq!(cycles.len(), 1);
    assert_eq!(
        cycles[0],
        vec![
            "stem_rhythm".to_string(),
            "sub_band".to_string(),
            "mtx_broadcast".to_string(),
            "stem_rhythm".to_string(),
        ]
    );

    let topo = topological_order(&g);
    assert!(matches!(
        topo,
        Err(MatrixRoutingError::DirectFeedbackCycle { .. })
    ));

    let summary = validate_matrix_graph(&g);
    assert!(matches!(
        summary,
        Err(MatrixRoutingError::DirectFeedbackCycle { .. })
    ));
}

#[test]
fn rejects_forbidden_reverse_routing_direction() {
    let mut g = standard_stem_graph();
    assert!(
        g.set_crosspoint(make_cp("master", "in_drums", -12.0, Polarity::Normal))
            .is_ok()
    );
    let summary = validate_matrix_graph(&g);
    assert!(matches!(
        summary,
        Err(MatrixRoutingError::InvalidDirection { .. })
    ));
}

#[test]
fn flags_severe_phase_cancellation_on_inverted_pair() {
    let mut g = standard_stem_graph();
    assert!(
        g.set_crosspoint(make_cp("in_bass", "stem_rhythm", 0.0, Polarity::Inverted))
            .is_ok()
    );
    let summary = validate_matrix_graph(&g);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.phase_warnings.len(), 1);
        assert_eq!(s.phase_warnings[0].destination, "stem_rhythm");
        assert_eq!(
            s.phase_warnings[0].report.status,
            PhaseSafetyStatus::SevereCancelRisk
        );
    }

    let branches = vec![
        PhaseBranchSample {
            source: "a".to_string(),
            gain_db: 0.0,
            polarity: Polarity::Normal,
            delay_ms: 0.0,
        },
        PhaseBranchSample {
            source: "b".to_string(),
            gain_db: 0.0,
            polarity: Polarity::Normal,
            delay_ms: 0.5,
        },
    ];
    let report = evaluate_phase_cancellation(&branches, 1000.0);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.status, PhaseSafetyStatus::SevereCancelRisk);
    }
}

#[test]
fn detects_headroom_overflow_and_fan_in_limit() {
    let mut g = standard_stem_graph();
    if let Some(node) = g.nodes.get_mut("stem_rhythm") {
        node.max_output_db = 3.0;
    }
    assert!(
        g.set_crosspoint(make_cp("in_drums", "stem_rhythm", 6.0, Polarity::Normal))
            .is_ok()
    );
    assert!(
        g.set_crosspoint(make_cp("in_bass", "stem_rhythm", 6.0, Polarity::Normal))
            .is_ok()
    );
    assert!(matches!(
        validate_matrix_graph(&g),
        Err(MatrixRoutingError::HeadroomOverflow { .. })
    ));

    let mut g2 = standard_stem_graph();
    g2.max_fan_in = 1;
    assert!(matches!(
        validate_matrix_graph(&g2),
        Err(MatrixRoutingError::FanInExceeded { .. })
    ));
}

#[test]
fn folddown_matrix_rejects_upmix_and_normalizes_rms() {
    let bad = FolddownCoeff {
        source_format: ChannelFormat::Stereo,
        target_format: ChannelFormat::Surround51,
        lfe_included: false,
        lfe_gain_db: -120.0,
        center_gain_db: -3.0,
        surround_gain_db: -3.0,
        height_gain_db: -6.0,
        normalize_rms: true,
    };
    assert!(matches!(
        compute_folddown_matrix(&bad),
        Err(MatrixRoutingError::InvalidFolddownRule { .. })
    ));

    let ok = FolddownCoeff {
        source_format: ChannelFormat::Atmos714,
        target_format: ChannelFormat::Stereo,
        lfe_included: true,
        lfe_gain_db: -6.0,
        center_gain_db: -3.0,
        surround_gain_db: -3.0,
        height_gain_db: -6.0,
        normalize_rms: true,
    };
    let report = compute_folddown_matrix(&ok);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.normalization_scale < 1.0);
        assert!(r.lfe_linear > 0.0);
        assert!(r.energy_norm > 1.0);
    }
}

#[test]
fn solo_propagation_and_missing_master_guard() {
    let mut g = standard_stem_graph();
    if let Some(n) = g.nodes.get_mut("in_drums") {
        n.solo = true;
    }
    let solo = effective_solo_set(&g);
    assert!(solo.contains("in_drums"));
    assert!(solo.contains("stem_rhythm"));
    assert!(solo.contains("sub_band"));
    assert!(solo.contains("master"));
    assert!(!solo.contains("in_bass"));

    let mut no_master = MatrixRoutingGraph::new("无主母线");
    assert!(
        no_master
            .add_node(make_node("a", BusKind::Input, 0.0))
            .is_ok()
    );
    assert!(matches!(
        validate_matrix_graph(&no_master),
        Err(MatrixRoutingError::MissingTerminalMaster)
    ));
}
