use super::*;

fn mk(mode: CompensationMode) -> PdcGraph {
    let policy = PdcPolicy {
        mode,
        ..PdcPolicy::default()
    };
    match (SampleRateHz::new(48_000), BlockSize::new(256)) {
        (Ok(r), Ok(b)) => match PdcGraph::new(r, b, policy) {
            Ok(g) => g,
            Err(e) => {
                assert!(false, "{e}");
                loop {}
            }
        },
        _ => {
            assert!(false, "无效测试参数");
            loop {}
        }
    }
}

fn node(
    g: &mut PdcGraph,
    id: u64,
    name: &str,
    kind: NodeKind,
    lat: u64,
    ins: &[(u64, PortKind, u16)],
    outs: &[(u64, PortKind, u16)],
) -> NodeId {
    let nid = NodeId(id);
    let mut n = NodeSpec::new(nid, name, kind, DomainId(1))
        .with_latency(NodeLatencySpec::with_reported(lat));
    for (p, k, c) in ins {
        assert!(
            n.add_port(PortSpec::new(
                PortId(*p),
                nid,
                PortDirection::Input,
                *k,
                *c,
                "in"
            ))
            .is_ok()
        );
    }
    for (p, k, c) in outs {
        assert!(
            n.add_port(PortSpec::new(
                PortId(*p),
                nid,
                PortDirection::Output,
                *k,
                *c,
                "out"
            ))
            .is_ok()
        );
    }
    assert!(g.add_node(n).is_ok());
    nid
}

fn ln(g: &mut PdcGraph, eid: u64, fnid: u64, fpid: u64, tnid: u64, tpid: u64, kind: EdgeKind) {
    assert!(
        g.add_edge(EdgeSpec::new(
            EdgeId(eid),
            NodeId(fnid),
            PortId(fpid),
            NodeId(tnid),
            PortId(tpid),
            kind
        ))
        .is_ok()
    );
}

#[test]
fn test_samples_and_rate_conversions() {
    assert!(SampleRateHz::new(1_000).is_err());
    assert!(SampleRateHz::new(1_000_000).is_err());
    assert!(BlockSize::new(4).is_err());
    assert!(BlockSize::new(65_536).is_err());
    if let Ok(r) = SampleRateHz::new(48_000) {
        assert!((Samples(480).to_ms(r) - 10.0).abs() < 1e-6);
        assert_eq!(Samples::from_ms_ceil(10.0, r), Ok(Samples(480)));
        assert!(Samples::from_ms_ceil(-1.0, r).is_err());
        assert!(Samples::from_ms_ceil(f64::NAN, r).is_err());
        assert_eq!(
            Samples(100).checked_add(Samples(50), "加"),
            Ok(Samples(150))
        );
        assert_eq!(Samples(100).checked_sub(Samples(40), "减"), Ok(Samples(60)));
        assert!(Samples(10).checked_sub(Samples(20), "下溢").is_err());
        assert!(Samples(u64::MAX).checked_add(Samples(1), "上溢").is_err());
    }
}

#[test]
fn test_policy_and_duplicate_checks() {
    let mut p = PdcPolicy::default();
    assert!(p.validate().is_ok());
    p.max_node_latency_samples = Samples::zero();
    assert!(
        p.validate()
            .err()
            .map(|e| e.to_string().contains("策略限制字段"))
            .unwrap_or(false)
    );
    p = PdcPolicy::default();
    p.max_total_path_latency_samples = Samples(10);
    assert!(p.validate().is_err());
    p = PdcPolicy::default();
    p.crossfade_max_samples = Samples(16);
    p.crossfade_min_samples = Samples(128);
    assert!(p.validate().is_err());

    let mut g = mk(CompensationMode::FullDagAligned);
    assert_eq!(g.solve().err(), Some(PdcError::EmptyGraph));
    let n1 = node(
        &mut g,
        1,
        "轨",
        NodeKind::TrackSource,
        0,
        &[],
        &[(10, PortKind::MainAudio, 2)],
    );
    assert_eq!(
        g.add_node(NodeSpec::new(n1, "重", NodeKind::TrackSource, DomainId(1))),
        Err(PdcError::DuplicateNode(n1))
    );
    assert_eq!(
        g.add_port_to_node(
            n1,
            PortSpec::new(
                PortId(10),
                n1,
                PortDirection::Output,
                PortKind::MainAudio,
                2,
                "d"
            )
        ),
        Err(PdcError::DuplicatePort(PortId(10)))
    );
    assert_eq!(
        g.add_port_to_node(
            n1,
            PortSpec::new(
                PortId(11),
                n1,
                PortDirection::Output,
                PortKind::MainAudio,
                0,
                "b"
            )
        ),
        Err(PdcError::InvalidChannelCount(PortId(11), 0))
    );
}

#[test]
fn test_linear_chain_and_parallel_alignment() {
    let mut g = mk(CompensationMode::FullDagAligned);
    node(
        &mut g,
        1,
        "源",
        NodeKind::TrackSource,
        0,
        &[],
        &[(101, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        2,
        "EQ",
        NodeKind::InsertPlugin,
        128,
        &[(201, PortKind::MainAudio, 2)],
        &[(202, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        3,
        "LIM",
        NodeKind::InsertPlugin,
        512,
        &[(301, PortKind::MainAudio, 2)],
        &[(302, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        4,
        "主",
        NodeKind::MasterSink,
        64,
        &[(401, PortKind::MainAudio, 2)],
        &[],
    );
    ln(&mut g, 1, 1, 101, 2, 201, EdgeKind::MainSignal);
    ln(&mut g, 2, 2, 202, 3, 301, EdgeKind::MainSignal);
    ln(&mut g, 3, 3, 302, 4, 401, EdgeKind::MainSignal);
    if let Ok(p) = g.solve() {
        assert_eq!(p.max_graph_latency, Samples(704));
        assert_eq!(p.total_delay_samples, 0);
        assert_eq!(
            p.topology.ordered_nodes,
            vec![NodeId(1), NodeId(2), NodeId(3), NodeId(4)]
        );
        assert!(p.master_reports[0].all_inputs_aligned);
        assert!(g.verify_plan(&p).is_valid);
    } else {
        assert!(false, "线性链失败");
    }

    let mut gp = mk(CompensationMode::FullDagAligned);
    node(
        &mut gp,
        1,
        "鼓",
        NodeKind::TrackSource,
        0,
        &[],
        &[(101, PortKind::MainAudio, 2)],
    );
    node(
        &mut gp,
        2,
        "慢",
        NodeKind::InsertPlugin,
        1024,
        &[(201, PortKind::MainAudio, 2)],
        &[(202, PortKind::MainAudio, 2)],
    );
    node(
        &mut gp,
        3,
        "快",
        NodeKind::InsertPlugin,
        128,
        &[(301, PortKind::MainAudio, 2)],
        &[(302, PortKind::MainAudio, 2)],
    );
    node(
        &mut gp,
        4,
        "混",
        NodeKind::MasterSink,
        0,
        &[(401, PortKind::MainAudio, 2), (402, PortKind::MainAudio, 2)],
        &[],
    );
    ln(&mut gp, 1, 1, 101, 2, 201, EdgeKind::MainSignal);
    ln(&mut gp, 2, 1, 101, 3, 301, EdgeKind::ParallelSend);
    ln(&mut gp, 3, 2, 202, 4, 401, EdgeKind::MainSignal);
    ln(&mut gp, 4, 3, 302, 4, 402, EdgeKind::ParallelSend);
    if let Ok(p) = gp.solve() {
        assert_eq!(p.max_graph_latency, Samples(1024));
        assert_eq!(p.total_delay_samples, 896);
        assert_eq!(p.total_memory_bytes, 896 * 2 * 4);
        assert_eq!(
            p.edge_compensations
                .get(&EdgeId(4))
                .map(|c| c.skew_residual_samples),
            Some(0)
        );
        assert_eq!(
            p.node_timings
                .get(&NodeId(4))
                .map(|t| t.parallel_skew_before),
            Some(Samples(896))
        );
        assert!(gp.verify_plan(&p).is_valid);
    } else {
        assert!(false, "并行分支失败");
    }
}

#[test]
fn test_sidechain_both_directions() {
    let mut g = mk(CompensationMode::SidechainStrict);
    node(
        &mut g,
        1,
        "贝斯",
        NodeKind::TrackSource,
        0,
        &[],
        &[(101, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        2,
        "EQ",
        NodeKind::InsertPlugin,
        640,
        &[(201, PortKind::MainAudio, 2)],
        &[(202, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        3,
        "底鼓",
        NodeKind::TrackSource,
        0,
        &[],
        &[(301, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        4,
        "塑",
        NodeKind::InsertPlugin,
        160,
        &[(401, PortKind::MainAudio, 2)],
        &[(402, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        5,
        "闪避",
        NodeKind::SidechainProcessor,
        64,
        &[
            (501, PortKind::MainAudio, 2),
            (502, PortKind::SidechainAudio, 2),
        ],
        &[(503, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        6,
        "主",
        NodeKind::MasterSink,
        0,
        &[(601, PortKind::MainAudio, 2)],
        &[],
    );
    ln(&mut g, 1, 1, 101, 2, 201, EdgeKind::MainSignal);
    ln(&mut g, 2, 2, 202, 5, 501, EdgeKind::MainSignal);
    ln(&mut g, 3, 3, 301, 4, 401, EdgeKind::MainSignal);
    ln(&mut g, 4, 4, 402, 5, 502, EdgeKind::SidechainKey);
    ln(&mut g, 5, 5, 503, 6, 601, EdgeKind::MainSignal);
    if let Ok(p) = g.solve() {
        let r = &p.sidechain_alignments[0];
        assert_eq!(r.delayed_side, SidechainDelayTarget::SidechainInput);
        assert_eq!(r.delta_samples, 480);
        assert_eq!(r.compensated_samples, Samples(480));
        assert!(r.is_aligned && g.verify_plan(&p).is_valid);
    } else {
        assert!(false, "侧链键控延时失败");
    }

    let mut g2 = mk(CompensationMode::SidechainStrict);
    node(
        &mut g2,
        1,
        "铺底",
        NodeKind::TrackSource,
        100,
        &[],
        &[(101, PortKind::MainAudio, 2)],
    );
    node(
        &mut g2,
        2,
        "底鼓",
        NodeKind::TrackSource,
        900,
        &[],
        &[(201, PortKind::MainAudio, 2)],
    );
    node(
        &mut g2,
        3,
        "侧链",
        NodeKind::SidechainProcessor,
        0,
        &[
            (301, PortKind::MainAudio, 2),
            (302, PortKind::SidechainAudio, 2),
        ],
        &[(303, PortKind::MainAudio, 2)],
    );
    ln(&mut g2, 1, 1, 101, 3, 301, EdgeKind::MainSignal);
    ln(&mut g2, 2, 2, 201, 3, 302, EdgeKind::SidechainKey);
    if let Ok(p) = g2.solve() {
        let r = &p.sidechain_alignments[0];
        assert_eq!(r.delayed_side, SidechainDelayTarget::MainInput);
        assert_eq!(r.delta_samples, -800);
        assert_eq!(r.compensated_samples, Samples(800));
        assert!(r.is_aligned && g2.verify_plan(&p).is_valid);
    } else {
        assert!(false, "侧链主路延时失败");
    }
}

#[test]
fn test_cycle_feedback_live_and_disabled() {
    let mut g = mk(CompensationMode::FullDagAligned);
    node(
        &mut g,
        1,
        "甲",
        NodeKind::InsertPlugin,
        64,
        &[(101, PortKind::MainAudio, 2)],
        &[(102, PortKind::MainAudio, 2)],
    );
    node(
        &mut g,
        2,
        "乙",
        NodeKind::InsertPlugin,
        64,
        &[(201, PortKind::MainAudio, 2)],
        &[(202, PortKind::MainAudio, 2)],
    );
    ln(&mut g, 1, 1, 102, 2, 201, EdgeKind::MainSignal);
    ln(&mut g, 2, 2, 202, 1, 101, EdgeKind::MainSignal);
    assert!(matches!(
        g.solve().err(),
        Some(PdcError::CycleDetected(_, _))
    ));
    assert!(g.remove_edge(EdgeId(2)).is_ok());
    ln(&mut g, 3, 2, 202, 1, 101, EdgeKind::FeedbackBreak);
    if let Ok(p) = g.solve() {
        assert_eq!(p.metrics.feedback_break_count, 1);
        assert!(
            p.warnings
                .iter()
                .any(|w| matches!(w, PdcWarning::FeedbackBreakSkipped(_, _, _)))
        );
    } else {
        assert!(false, "断环求解失败");
    }

    let mut gl = mk(CompensationMode::LiveLowLatency);
    node(
        &mut gl,
        1,
        "人声",
        NodeKind::TrackSource,
        0,
        &[],
        &[(101, PortKind::MainAudio, 2)],
    );
    node(
        &mut gl,
        2,
        "母带",
        NodeKind::InsertPlugin,
        1024,
        &[(201, PortKind::MainAudio, 2)],
        &[(202, PortKind::MainAudio, 2)],
    );
    node(
        &mut gl,
        3,
        "主出",
        NodeKind::MasterSink,
        0,
        &[(301, PortKind::MainAudio, 2)],
        &[],
    );
    ln(&mut gl, 1, 1, 101, 2, 201, EdgeKind::MainSignal);
    ln(&mut gl, 2, 2, 202, 3, 301, EdgeKind::MainSignal);
    if let Ok(p) = gl.solve() {
        assert_eq!(p.max_graph_latency, Samples(0));
        assert_eq!(
            p.node_timings.get(&NodeId(2)).map(|t| t.live_skipped),
            Some(true)
        );
    } else {
        assert!(false, "实时模式失败");
    }
    assert!(
        gl.set_policy(PdcPolicy {
            mode: CompensationMode::Disabled,
            ..PdcPolicy::default()
        })
        .is_ok()
    );
    if let Ok(p) = gl.solve() {
        assert!(p.warnings.contains(&PdcWarning::CompensationDisabledGlobal));
    } else {
        assert!(false, "禁用模式失败");
    }
}

#[test]
fn test_lookahead_midi_diff_and_edge_errors() {
    let mut g = mk(CompensationMode::FullDagAligned);
    let mut spec = NodeLatencySpec::default();
    spec.lookahead = LookaheadSpec {
        lookahead_samples: Samples(64),
        algorithmic_samples: Samples(32),
        linear_phase_tail_samples: Samples(128),
        oversampling_factor: 4,
    };
    spec.hardware_roundtrip = Samples(40);
    spec.dry_wet = DryWetMixSpec {
        enabled: true,
        wet_ratio_bps: 5_000,
        internal_dry_aligned: false,
    };
    let mut s = NodeSpec::new(NodeId(1), "合成", NodeKind::Instrument, DomainId(1))
        .with_latency(spec)
        .with_bus_group(BusGroupId(7));
    assert!(
        s.add_port(PortSpec::new(
            PortId(101),
            NodeId(1),
            PortDirection::Output,
            PortKind::MainAudio,
            2,
            "o"
        ))
        .is_ok()
    );
    assert!(g.add_node(s).is_ok());
    node(
        &mut g,
        2,
        "MIDI",
        NodeKind::TrackSource,
        0,
        &[],
        &[(201, PortKind::MidiEvent, 1)],
    );
    node(
        &mut g,
        3,
        "汇聚",
        NodeKind::MasterSink,
        0,
        &[(301, PortKind::MainAudio, 2), (302, PortKind::MidiEvent, 1)],
        &[],
    );
    ln(&mut g, 1, 1, 101, 3, 301, EdgeKind::MainSignal);
    ln(&mut g, 2, 2, 201, 3, 302, EdgeKind::MidiSchedule);
    if let Ok(p) = g.solve() {
        assert_eq!(
            p.node_timings
                .get(&NodeId(1))
                .map(|t| t.effective_node_latency),
            Some(Samples(360))
        );
        assert_eq!(
            p.node_timings
                .get(&NodeId(1))
                .map(|t| t.dry_wet_internal_delay),
            Some(Samples(360))
        );
        assert_eq!(p.midi_alignments[0].advance_samples, Samples(360));
        assert!(p.bus_alignments.contains_key(&BusGroupId(7)));
    } else {
        assert!(false, "预读与MIDI失败");
    }

    let build = |lat: u64| {
        let mut x = mk(CompensationMode::FullDagAligned);
        node(
            &mut x,
            1,
            "源",
            NodeKind::TrackSource,
            0,
            &[],
            &[(101, PortKind::MainAudio, 2)],
        );
        node(
            &mut x,
            2,
            "甲",
            NodeKind::InsertPlugin,
            lat,
            &[(201, PortKind::MainAudio, 2)],
            &[(202, PortKind::MainAudio, 2)],
        );
        node(
            &mut x,
            3,
            "乙",
            NodeKind::InsertPlugin,
            64,
            &[(301, PortKind::MainAudio, 2)],
            &[(302, PortKind::MainAudio, 2)],
        );
        node(
            &mut x,
            4,
            "主",
            NodeKind::MasterSink,
            0,
            &[(401, PortKind::MainAudio, 2), (402, PortKind::MainAudio, 2)],
            &[],
        );
        ln(&mut x, 1, 1, 101, 2, 201, EdgeKind::MainSignal);
        ln(&mut x, 2, 1, 101, 3, 301, EdgeKind::ParallelSend);
        ln(&mut x, 3, 2, 202, 4, 401, EdgeKind::MainSignal);
        ln(&mut x, 4, 3, 302, 4, 402, EdgeKind::ParallelSend);
        x
    };
    if let (Ok(p1), Ok(p2)) = (build(256).solve(), build(768).solve()) {
        assert_ne!(p1.plan_fingerprint, p2.plan_fingerprint);
        if let Ok(tr) = diff_plans(&p1, &p2, &PdcPolicy::default()) {
            assert!(tr.requires_crossfade_epoch && !tr.atomic_swap_safe);
            assert_eq!(tr.max_delay_jump_samples, Samples(512));
            assert_eq!(tr.changed_edges[0].kind, DelayLineDiffKind::Resized);
            assert_eq!(tr.changed_edges[0].delta_signed, 512);
        } else {
            assert!(false, "差分失败");
        }
    } else {
        assert!(false, "差分前置求解失败");
    }

    let mut ge = mk(CompensationMode::FullDagAligned);
    node(
        &mut ge,
        1,
        "甲",
        NodeKind::TrackSource,
        0,
        &[(101, PortKind::MainAudio, 2)],
        &[(102, PortKind::MainAudio, 2)],
    );
    node(
        &mut ge,
        2,
        "乙",
        NodeKind::InsertPlugin,
        0,
        &[(201, PortKind::MidiEvent, 1)],
        &[(202, PortKind::MainAudio, 2)],
    );
    assert!(matches!(
        ge.add_edge(EdgeSpec::new(
            EdgeId(1),
            NodeId(1),
            PortId(102),
            NodeId(1),
            PortId(101),
            EdgeKind::MainSignal
        )),
        Err(PdcError::SelfLoopDetected(_, _))
    ));
    assert!(matches!(
        ge.add_edge(EdgeSpec::new(
            EdgeId(2),
            NodeId(1),
            PortId(101),
            NodeId(2),
            PortId(201),
            EdgeKind::MainSignal
        )),
        Err(PdcError::InvalidPortDirection(_, _, _, _))
    ));
    assert!(matches!(
        ge.add_edge(EdgeSpec::new(
            EdgeId(3),
            NodeId(1),
            PortId(102),
            NodeId(2),
            PortId(201),
            EdgeKind::MainSignal
        )),
        Err(PdcError::IncompatiblePortKind(_, _, _, _))
    ));
}
