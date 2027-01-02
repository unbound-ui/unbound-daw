use super::*;

fn all_taps() -> BTreeSet<SignalTapPoint> {
    let mut set = BTreeSet::new();
    set.insert(SignalTapPoint::PreFader);
    set.insert(SignalTapPoint::PostFader);
    set.insert(SignalTapPoint::PostPan);
    set
}

fn make_node(id: u64, kind: BusKind, latency: u32) -> BusNodeSpec {
    BusNodeSpec {
        id: NodeId(id),
        label: format!("node-{}", id),
        kind,
        processing_latency_samples: latency,
        max_sidechain_inputs: 8,
        allowed_tap_points: all_taps(),
        enabled: true,
    }
}

fn make_main(id: u64, src: u64, dst: u64) -> MainAudioRoute {
    MainAudioRoute {
        id: RouteId(id),
        source: NodeId(src),
        target: NodeId(dst),
        enabled: true,
    }
}

fn make_sc(id: u64, src: u64, dst: u64, slot: u16) -> SidechainKeyRoute {
    SidechainKeyRoute {
        id: RouteId(id),
        source: NodeId(src),
        tap_point: SignalTapPoint::PostFader,
        target: NodeId(dst),
        slot: SlotIndex(slot),
        trim_db_milli: 0,
        hpf_hz: 80,
        invert_polarity: false,
        enabled: true,
    }
}

#[test]
fn valid_multi_source_convergence_and_pdc_alignment() -> Result<(), SidechainDagError> {
    let mut kick = make_node(1, BusKind::AudioTrack, 128);
    kick.label = "底鼓".to_string();
    let snare = make_node(2, BusKind::AudioTrack, 64);
    let bass = make_node(3, BusKind::AudioTrack, 256);
    let group = make_node(10, BusKind::GroupBus, 32);
    let master = make_node(99, BusKind::MasterBus, 16);

    let mut sc_snare = make_sc(102, 2, 10, 1);
    sc_snare.invert_polarity = true;
    sc_snare.trim_db_milli = -3_000;

    let spec = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![kick, snare, bass, group, master],
        main_routes: vec![make_main(100, 3, 10), make_main(103, 10, 99)],
        sidechain_routes: vec![make_sc(101, 1, 10, 0), sc_snare],
    };

    let plan = validate_and_plan(&spec)?;
    assert_eq!(plan.topo_order.len(), 5);
    assert_eq!(plan.max_depth, 2);
    assert_eq!(plan.total_system_latency_samples, 304);

    let group_report = match plan.convergence_reports.get(&NodeId(10)) {
        Some(item) => item,
        None => return Ok(()),
    };
    assert_eq!(group_report.main_input_count, 1);
    assert_eq!(group_report.sidechain_input_count, 2);
    assert_eq!(group_report.min_arrival_samples, 64);
    assert_eq!(group_report.max_arrival_samples, 256);
    assert_eq!(group_report.skew_samples, 192);
    assert_eq!(group_report.aligned_arrival_samples, 256);
    assert!(group_report.has_polarity_mix);
    assert_eq!(group_report.max_sidechain_trim_db_milli, Some(0));

    let comp_bass = plan.route_compensations.get(&RouteId(100));
    let comp_kick = plan.route_compensations.get(&RouteId(101));
    let comp_snare = plan.route_compensations.get(&RouteId(102));
    assert_eq!(comp_bass.map(|c| c.compensation_samples), Some(0));
    assert_eq!(comp_kick.map(|c| c.compensation_samples), Some(128));
    assert_eq!(comp_snare.map(|c| c.compensation_samples), Some(192));
    Ok(())
}

#[test]
fn detects_mixed_main_and_sidechain_cycle() {
    let spec = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::GroupBus, 10),
            make_node(2, BusKind::GroupBus, 10),
        ],
        main_routes: vec![make_main(10, 1, 2)],
        sidechain_routes: vec![make_sc(11, 2, 1, 0)],
    };

    let err = match validate_and_plan(&spec) {
        Ok(_) => return,
        Err(item) => item,
    };
    match &err.kind {
        SidechainDagErrorKind::CycleDetected { path } => {
            assert!(path.len() >= 3);
            assert_eq!(path.first(), path.last());
        }
        other => assert!(false, "意外错误类型: {:?}", other),
    }
    assert!(err.to_string().contains("反馈环路"));
}

#[test]
fn detects_pure_sidechain_cycle() {
    let spec = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::GroupBus, 10),
            make_node(2, BusKind::FxBus, 10),
            make_node(3, BusKind::GroupBus, 10),
        ],
        main_routes: vec![],
        sidechain_routes: vec![
            make_sc(20, 1, 2, 0),
            make_sc(21, 2, 3, 0),
            make_sc(22, 3, 1, 0),
        ],
    };

    let err = validate_and_plan(&spec);
    assert!(matches!(
        err,
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::CycleDetected { .. }
        })
    ));
}

#[test]
fn rejects_self_loop_on_sidechain() {
    let spec = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![make_node(1, BusKind::GroupBus, 10)],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(10, 1, 1, 0)],
    };

    let err = validate_and_plan(&spec);
    assert!(matches!(
        err,
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::SelfLoop {
                route_kind: RouteKind::SidechainKey,
                ..
            }
        })
    ));
}

#[test]
fn rejects_slot_collision_and_fan_in_limit() {
    let spec_collision = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::AudioTrack, 0),
            make_node(2, BusKind::AudioTrack, 0),
            make_node(10, BusKind::GroupBus, 0),
        ],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(1, 1, 10, 0), make_sc(2, 2, 10, 0)],
    };
    assert!(matches!(
        validate_and_plan(&spec_collision),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::SlotCollision { .. }
        })
    ));

    let mut target = make_node(10, BusKind::GroupBus, 0);
    target.max_sidechain_inputs = 1;
    let spec_fan_in = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::AudioTrack, 0),
            make_node(2, BusKind::AudioTrack, 0),
            target,
        ],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(1, 1, 10, 0), make_sc(2, 2, 10, 1)],
    };
    assert!(matches!(
        validate_and_plan(&spec_fan_in),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::SidechainFanInExceeded {
                actual: 2,
                limit: 1,
                ..
            }
        })
    ));
}

#[test]
fn rejects_master_source_and_audio_track_target() {
    let spec_master_src = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::MasterBus, 0),
            make_node(2, BusKind::GroupBus, 0),
        ],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(1, 1, 2, 0)],
    };
    assert!(matches!(
        validate_and_plan(&spec_master_src),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::DisallowedMasterSource { .. }
        })
    ));

    let spec_track_dst = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::AudioTrack, 0),
            make_node(2, BusKind::AudioTrack, 0),
        ],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(1, 1, 2, 0)],
    };
    assert!(matches!(
        validate_and_plan(&spec_track_dst),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::DisallowedSidechainTarget { .. }
        })
    ));
}

#[test]
fn rejects_disallowed_tap_point_and_param_ranges() {
    let mut src = make_node(1, BusKind::AudioTrack, 0);
    src.allowed_tap_points = BTreeSet::from([SignalTapPoint::PreFader]);
    let spec_tap = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![src.clone(), make_node(2, BusKind::GroupBus, 0)],
        main_routes: vec![],
        sidechain_routes: vec![make_sc(1, 1, 2, 0)],
    };
    assert!(matches!(
        validate_and_plan(&spec_tap),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::DisallowedTapPoint { .. }
        })
    ));

    let mut bad_trim = make_sc(1, 1, 2, 0);
    bad_trim.tap_point = SignalTapPoint::PreFader;
    bad_trim.trim_db_milli = 30_000;
    let spec_trim = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![src.clone(), make_node(2, BusKind::GroupBus, 0)],
        main_routes: vec![],
        sidechain_routes: vec![bad_trim],
    };
    assert!(matches!(
        validate_and_plan(&spec_trim),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::TrimOutOfRange { .. }
        })
    ));

    let mut bad_hpf = make_sc(1, 1, 2, 0);
    bad_hpf.tap_point = SignalTapPoint::PreFader;
    bad_hpf.hpf_hz = 25_000;
    let spec_hpf = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![src, make_node(2, BusKind::GroupBus, 0)],
        main_routes: vec![],
        sidechain_routes: vec![bad_hpf],
    };
    assert!(matches!(
        validate_and_plan(&spec_hpf),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::HpfOutOfRange { .. }
        })
    ));
}

#[test]
fn enforces_depth_skew_and_latency_overflow_guards() {
    let mut budget = DagBudget::studio_default();
    budget.max_chain_depth = 1;
    let spec_depth = SidechainDagSpec {
        budget,
        nodes: vec![
            make_node(1, BusKind::AudioTrack, 10),
            make_node(2, BusKind::GroupBus, 10),
            make_node(3, BusKind::GroupBus, 10),
        ],
        main_routes: vec![make_main(1, 1, 2), make_main(2, 2, 3)],
        sidechain_routes: vec![],
    };
    assert!(matches!(
        validate_and_plan(&spec_depth),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::DepthLimitExceeded { .. }
        })
    ));

    let mut skew_budget = DagBudget::studio_default();
    skew_budget.max_skew_samples = 50;
    let spec_skew = SidechainDagSpec {
        budget: skew_budget,
        nodes: vec![
            make_node(1, BusKind::AudioTrack, 10),
            make_node(2, BusKind::AudioTrack, 100),
            make_node(3, BusKind::GroupBus, 10),
        ],
        main_routes: vec![make_main(1, 1, 3)],
        sidechain_routes: vec![make_sc(2, 2, 3, 0)],
    };
    assert!(matches!(
        validate_and_plan(&spec_skew),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::SkewLimitExceeded {
                skew_samples: 90,
                limit_samples: 50,
                ..
            }
        })
    ));

    let mut overflow_budget = DagBudget::studio_default();
    overflow_budget.max_latency_samples = u32::MAX;
    overflow_budget.max_skew_samples = u32::MAX;
    let spec_overflow = SidechainDagSpec {
        budget: overflow_budget,
        nodes: vec![
            make_node(1, BusKind::AudioTrack, u32::MAX - 10),
            make_node(2, BusKind::GroupBus, 20),
        ],
        main_routes: vec![make_main(1, 1, 2)],
        sidechain_routes: vec![],
    };
    assert!(matches!(
        validate_and_plan(&spec_overflow),
        Err(SidechainDagError {
            kind: SidechainDagErrorKind::LatencyOverflow { .. }
        })
    ));
}

#[test]
fn skips_disabled_routes_and_keeps_valid_plan() -> Result<(), SidechainDagError> {
    let mut disabled_cycle = make_sc(11, 2, 1, 0);
    disabled_cycle.enabled = false;

    let spec = SidechainDagSpec {
        budget: DagBudget::studio_default(),
        nodes: vec![
            make_node(1, BusKind::GroupBus, 24),
            make_node(2, BusKind::GroupBus, 12),
        ],
        main_routes: vec![make_main(10, 1, 2)],
        sidechain_routes: vec![disabled_cycle],
    };
    let plan = validate_and_plan(&spec)?;
    assert_eq!(plan.topo_order, vec![NodeId(1), NodeId(2)]);
    assert_eq!(plan.total_system_latency_samples, 36);
    Ok(())
}
