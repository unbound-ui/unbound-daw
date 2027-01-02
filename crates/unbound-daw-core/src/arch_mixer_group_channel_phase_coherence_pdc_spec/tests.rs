use super::*;

fn default_policy() -> PdcPolicySpec {
    PdcPolicySpec::new(48_000, 65_536, NegativeDelayPolicy::ClampToZero)
}

#[test]
fn rejects_empty_topology_and_invalid_policy() {
    let empty_graph = PdcGraphSpec::new(default_policy(), vec![], vec![]);
    assert_eq!(empty_graph.validate(), Err(PdcSpecError::EmptyTopology));

    let bad_sr = PdcPolicySpec::new(0, 1024, NegativeDelayPolicy::ClampToZero);
    let node = MixerNodeSpec::new(1, "主母线", ChannelKind::MasterBus);
    let graph = PdcGraphSpec::new(bad_sr, vec![node], vec![]);
    assert_eq!(graph.validate(), Err(PdcSpecError::InvalidSampleRate));

    let bad_limit = PdcPolicySpec::new(48_000, 0, NegativeDelayPolicy::ClampToZero);
    let node2 = MixerNodeSpec::new(1, "主母线", ChannelKind::MasterBus);
    let graph2 = PdcGraphSpec::new(bad_limit, vec![node2], vec![]);
    assert_eq!(graph2.validate(), Err(PdcSpecError::InvalidMaxCompensation));
}

#[test]
fn detects_duplicate_nodes_edges_and_cycles() {
    let n1 = MixerNodeSpec::new(1, "编组A", ChannelKind::GroupBus);
    let n2 = MixerNodeSpec::new(1, "编组B", ChannelKind::GroupBus);
    let dup_node = PdcGraphSpec::new(default_policy(), vec![n1, n2], vec![]);
    assert_eq!(dup_node.validate(), Err(PdcSpecError::DuplicateNodeId(1)));

    let a = MixerNodeSpec::new(10, "编组A", ChannelKind::GroupBus);
    let b = MixerNodeSpec::new(20, "编组B", ChannelKind::GroupBus);
    let dup_edge = PdcGraphSpec::new(
        default_policy(),
        vec![a.clone(), b.clone()],
        vec![
            RoutingEdgeSpec::new(10, 20, false, 0),
            RoutingEdgeSpec::new(10, 20, false, 0),
        ],
    );
    assert_eq!(
        dup_edge.validate(),
        Err(PdcSpecError::DuplicateEdge(10, 20))
    );

    let cycle = PdcGraphSpec::new(
        default_policy(),
        vec![a, b],
        vec![
            RoutingEdgeSpec::new(10, 20, false, 0),
            RoutingEdgeSpec::new(20, 10, false, 0),
        ],
    );
    assert_eq!(cycle.validate(), Err(PdcSpecError::CycleDetected));
}

#[test]
fn rejects_audio_track_as_routing_target() {
    let t1 = MixerNodeSpec::new(1, "鼓轨1", ChannelKind::AudioTrack);
    let t2 = MixerNodeSpec::new(2, "鼓轨2", ChannelKind::AudioTrack);
    let graph = PdcGraphSpec::new(
        default_policy(),
        vec![t1, t2],
        vec![RoutingEdgeSpec::new(1, 2, false, 0)],
    );
    assert_eq!(
        graph.validate(),
        Err(PdcSpecError::InvalidEdgeTargetKind(2))
    );
}

#[test]
fn aligns_parallel_group_paths_with_zero_residual_skew() {
    let kick = MixerNodeSpec::new(1, "底鼓", ChannelKind::AudioTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 128, 64, BypassMode::Active, 1)]);
    let snare = MixerNodeSpec::new(2, "军鼓", ChannelKind::AudioTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 512, 0, BypassMode::Active, 2)]);
    let dry_bus =
        MixerNodeSpec::new(3, "并行干声", ChannelKind::AudioTrack).with_parallel_dry_path(true);
    let drum_group = MixerNodeSpec::new(10, "鼓组母线", ChannelKind::GroupBus);

    let graph = PdcGraphSpec::new(
        default_policy(),
        vec![kick, snare, dry_bus, drum_group],
        vec![
            RoutingEdgeSpec::new(1, 10, false, 0),
            RoutingEdgeSpec::new(2, 10, false, 0),
            RoutingEdgeSpec::new(3, 10, true, -600),
        ],
    );

    let plan = match graph.compute_alignment_plan() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let report = match plan.group_reports.get(&10) {
        Some(r) => r,
        None => {
            assert!(false, "缺少编组母线报告");
            return;
        }
    };
    assert_eq!(report.target_arrival_samples, 512);
    assert_eq!(report.max_skew_before_samples, 512);
    assert_eq!(report.max_skew_after_samples, 0);
    assert_eq!(report.status, AlignmentStatus::Compensated);

    assert_eq!(
        plan.node_plans
            .get(&1)
            .map(|p| p.required_compensation_samples),
        Some(320)
    );
    assert_eq!(
        plan.node_plans
            .get(&2)
            .map(|p| p.required_compensation_samples),
        Some(0)
    );
    assert_eq!(
        plan.node_plans
            .get(&3)
            .map(|p| p.required_compensation_samples),
        Some(512)
    );
}

#[test]
fn handles_negative_delay_clamp_shift_and_reject_policies() {
    let lead = MixerNodeSpec::new(1, "提前主唱", ChannelKind::AudioTrack).with_manual_offset(-120);
    let pad = MixerNodeSpec::new(2, "铺底合成器", ChannelKind::InstrumentTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 200, 0, BypassMode::Active, 1)]);
    let master = MixerNodeSpec::new(100, "主输出", ChannelKind::MasterBus);
    let edges = vec![
        RoutingEdgeSpec::new(1, 100, false, 0),
        RoutingEdgeSpec::new(2, 100, false, 0),
    ];

    let clamp_graph = PdcGraphSpec::new(
        PdcPolicySpec::new(48_000, 4096, NegativeDelayPolicy::ClampToZero),
        vec![lead.clone(), pad.clone(), master.clone()],
        edges.clone(),
    );
    let clamp_plan = match clamp_graph.compute_alignment_plan() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(clamp_plan.total_clamped_negative_samples, 120);
    assert_eq!(clamp_plan.global_timeline_shift_samples, 0);
    assert_eq!(
        clamp_plan.node_plans.get(&1).map(|p| p.status),
        Some(AlignmentStatus::ClampedNegative)
    );
    assert_eq!(
        clamp_plan
            .node_plans
            .get(&1)
            .map(|p| p.required_compensation_samples),
        Some(200)
    );

    let shift_graph = PdcGraphSpec::new(
        PdcPolicySpec::new(48_000, 4096, NegativeDelayPolicy::ShiftGlobalTimeline),
        vec![lead.clone(), pad.clone(), master.clone()],
        edges.clone(),
    );
    let shift_plan = match shift_graph.compute_alignment_plan() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(shift_plan.global_timeline_shift_samples, 120);
    assert_eq!(shift_plan.total_clamped_negative_samples, 0);
    assert_eq!(
        shift_plan
            .node_plans
            .get(&1)
            .map(|p| p.required_compensation_samples),
        Some(320)
    );
    assert_eq!(
        shift_plan
            .group_reports
            .get(&100)
            .map(|r| r.target_arrival_samples),
        Some(320)
    );

    let reject_graph = PdcGraphSpec::new(
        PdcPolicySpec::new(48_000, 4096, NegativeDelayPolicy::Reject),
        vec![lead, pad, master],
        edges,
    );
    assert_eq!(
        reject_graph.compute_alignment_plan(),
        Err(PdcSpecError::NegativeDelayClampRejected(1))
    );
}

#[test]
fn isolates_zero_sample_bypass_path() {
    let bypassed = MixerNodeSpec::new(1, "旁通通道", ChannelKind::AudioTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 256, 64, BypassMode::Active, 1)])
        .with_bypass(BypassMode::ZeroSampleBypass);
    let active = MixerNodeSpec::new(2, "正常通道", ChannelKind::AudioTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 300, 0, BypassMode::Active, 1)]);
    let group = MixerNodeSpec::new(10, "弦乐编组", ChannelKind::GroupBus);

    let graph = PdcGraphSpec::new(
        default_policy(),
        vec![bypassed, active, group],
        vec![
            RoutingEdgeSpec::new(1, 10, false, 0),
            RoutingEdgeSpec::new(2, 10, false, 0),
        ],
    );

    let plan = match graph.compute_alignment_plan() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(plan.zero_sample_bypass_nodes.contains(&1));
    assert_eq!(
        plan.node_plans.get(&1).map(|p| p.intrinsic_latency_samples),
        Some(0)
    );
    assert_eq!(
        plan.node_plans.get(&1).map(|p| p.status),
        Some(AlignmentStatus::ZeroSampleBypassed)
    );
    assert_eq!(
        plan.group_reports
            .get(&10)
            .map(|r| r.has_zero_sample_bypass_member),
        Some(true)
    );
}

#[test]
fn enforces_polarity_coherence_and_compensation_limit() {
    let a = MixerNodeSpec::new(1, "正相轨", ChannelKind::AudioTrack);
    let b =
        MixerNodeSpec::new(2, "反相轨", ChannelKind::AudioTrack).with_polarity(Polarity::Inverted);
    let group = MixerNodeSpec::new(10, "汇合母线", ChannelKind::GroupBus);

    let conflict_graph = PdcGraphSpec::new(
        default_policy(),
        vec![a, b, group],
        vec![
            RoutingEdgeSpec::new(1, 10, false, 0),
            RoutingEdgeSpec::new(2, 10, false, 0),
        ],
    );
    assert_eq!(
        conflict_graph.compute_alignment_plan(),
        Err(PdcSpecError::PhasePolarityConflict(10))
    );

    let limit_policy = PdcPolicySpec::new(48_000, 128, NegativeDelayPolicy::ClampToZero);
    let short_path = MixerNodeSpec::new(1, "短路径", ChannelKind::AudioTrack);
    let long_path = MixerNodeSpec::new(2, "长路径", ChannelKind::AudioTrack)
        .with_inserts(vec![InsertSlotSpec::new(1, 512, 0, BypassMode::Active, 1)]);
    let group2 = MixerNodeSpec::new(10, "汇合母线", ChannelKind::GroupBus);
    let over_limit_graph = PdcGraphSpec::new(
        limit_policy,
        vec![short_path, long_path, group2],
        vec![
            RoutingEdgeSpec::new(1, 10, false, 0),
            RoutingEdgeSpec::new(2, 10, false, 0),
        ],
    );
    assert_eq!(
        over_limit_graph.compute_alignment_plan(),
        Err(PdcSpecError::CompensationLimitExceeded {
            node_id: 1,
            required: 512,
            limit: 128,
        })
    );
}

#[test]
fn verifies_acoustic_conversion_helpers() {
    let ms = match samples_to_milliseconds(480, 48_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!((ms - 10.0).abs() < 1e-9);

    let deg = match phase_offset_degrees(24, 1000.0, 48_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!((deg - 180.0).abs() < 1e-6);

    let notch = match comb_filter_notch_hz(24, 48_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(notch, Some(1000.0));
    assert_eq!(comb_filter_notch_hz(0, 48_000), Ok(None));
    assert_eq!(
        phase_offset_degrees(10, 0.0, 48_000),
        Err(PdcSpecError::InvalidFrequency)
    );
}
