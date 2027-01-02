use super::*;

fn make_slot(id: u64, name: &str, category: PluginCategory, latency: u64) -> PluginSlotSpec {
    PluginSlotSpec::new(
        PluginSlotId(id),
        String::from(name),
        category,
        latency,
        ChannelLayout::Stereo,
    )
    .ok()
    .map_or_else(
        || PluginSlotSpec {
            id: PluginSlotId(id),
            name: String::from(name),
            category,
            bypassed: false,
            enabled: true,
            algorithmic_latency_samples: latency,
            lookahead_samples: 0,
            oversampling_factor: 1,
            tail_samples: 0,
            internal_wet_ratio: 1.0,
            cpu_weight: 1.0,
            channel_layout: ChannelLayout::Stereo,
        },
        |slot| slot,
    )
}

fn make_branch(id: u64, label: &str, mode: BranchRoutingMode, order: u32) -> ParallelBranchSpec {
    ParallelBranchSpec {
        id: BranchId(id),
        label: String::from(label),
        routing_mode: mode,
        slots: Vec::new(),
        nested_container: None,
        mix_state: BranchMixState::default(),
        manual_delay_offset_samples: 0,
        sidechain_enabled: false,
        order_index: order,
    }
}

fn make_container(id: u64, name: &str, sample_rate_hz: u32) -> ParallelSplitterContainer {
    ParallelSplitterContainer {
        id: ContainerId(id),
        name: String::from(name),
        sample_rate_hz,
        channel_layout: ChannelLayout::Stereo,
        mix_law: MixLaw::EqualPowerCosSin,
        alignment_policy: AlignmentPolicy::AutoLongestBranch,
        global_wet_ratio: 0.5,
        global_bypass: false,
        dry_path_polarity: PhasePolarity::Normal,
        dry_path_trim_db: 0.0,
        solo_behavior: SoloBehavior::Exclusive,
        crossover: None,
        branches: BTreeMap::new(),
        edges: BTreeMap::new(),
        metadata: BTreeMap::new(),
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_identifier_and_empty_name_validation() {
    let bad_container = ParallelSplitterContainer::new(
        ContainerId(0),
        String::from("主容器"),
        48_000,
        ChannelLayout::Stereo,
    );
    assert!(bad_container.is_err());
    if let Err(err) = bad_container {
        assert!(format!("{}", err).contains("容器"));
    }

    let empty_name = ParallelSplitterContainer::new(
        ContainerId(1),
        String::from("   "),
        48_000,
        ChannelLayout::Stereo,
    );
    assert!(empty_name.is_err());
    if let Err(err) = empty_name {
        assert!(format!("{}", err).contains("不能为空"));
    }

    let bad_branch = ParallelBranchSpec::new(
        BranchId(0),
        String::from("支路A"),
        BranchRoutingMode::FullBand,
        0,
    );
    assert!(bad_branch.is_err());

    let bad_slot = PluginSlotSpec::new(
        PluginSlotId(0),
        String::from("压缩器"),
        PluginCategory::Dynamics,
        0,
        ChannelLayout::Stereo,
    );
    assert!(bad_slot.is_err());
}

#[test]
fn test_sample_rate_and_oversampling_validation() {
    assert!(validate_sample_rate(44_100).is_ok());
    assert!(validate_sample_rate(48_000).is_ok());
    assert!(validate_sample_rate(96_000).is_ok());
    assert!(validate_sample_rate(1_000).is_err());
    assert!(validate_sample_rate(999_999).is_err());

    assert!(validate_oversampling_factor(1).is_ok());
    assert!(validate_oversampling_factor(2).is_ok());
    assert!(validate_oversampling_factor(4).is_ok());
    assert!(validate_oversampling_factor(8).is_ok());
    assert!(validate_oversampling_factor(0).is_err());
    assert!(validate_oversampling_factor(3).is_err());
    assert!(validate_oversampling_factor(128).is_err());
}

#[test]
fn test_wet_dry_equal_power_laws() {
    let linear = compute_wet_dry_gains(0.5, MixLaw::Linear);
    assert!(linear.is_ok());
    if let Ok(g) = linear {
        assert!(approx_eq(g.dry_gain, 0.5, 1e-9));
        assert!(approx_eq(g.wet_gain, 0.5, 1e-9));
        assert!(approx_eq(g.peak_sum, 1.0, 1e-9));
    }

    let eq = compute_wet_dry_gains(0.5, MixLaw::EqualPower);
    assert!(eq.is_ok());
    if let Ok(g) = eq {
        assert!(approx_eq(g.power_sum, 1.0, 1e-9));
        assert!(approx_eq(g.dry_gain, INV_SQRT_2, 1e-9));
        assert!(approx_eq(g.wet_gain, INV_SQRT_2, 1e-9));
    }

    for step in 0..=10 {
        let ratio = (step as f64) * 0.1;
        let res = compute_wet_dry_gains(ratio, MixLaw::EqualPowerCosSin);
        assert!(res.is_ok());
        if let Ok(g) = res {
            assert!(approx_eq(g.power_sum, 1.0, 1e-9));
        }
    }

    let comp = compute_wet_dry_gains(0.5, MixLaw::ConstantGainCompensation);
    assert!(comp.is_ok());
    if let Ok(g) = comp {
        assert!(approx_eq(g.peak_sum, 1.0, 1e-9));
    }

    assert!(compute_wet_dry_gains(-0.1, MixLaw::EqualPower).is_err());
    assert!(compute_wet_dry_gains(1.1, MixLaw::EqualPower).is_err());
    assert!(compute_wet_dry_gains(f64::NAN, MixLaw::EqualPower).is_err());
    assert!(compute_wet_dry_gains(f64::INFINITY, MixLaw::EqualPower).is_err());
}

#[test]
fn test_gain_pan_and_time_conversions() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-9));
    assert!(approx_eq(db_to_linear(-6.020_599_913), 0.5, 1e-5));
    assert!(approx_eq(db_to_linear(-96.0), 0.0, 1e-9));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(linear_to_db(0.0), MIN_TRIM_DB, 1e-9));

    let center = compute_pan_gains(0.0);
    assert!(center.is_ok());
    if let Ok((l, r)) = center {
        assert!(approx_eq(l, INV_SQRT_2, 1e-9));
        assert!(approx_eq(r, INV_SQRT_2, 1e-9));
        assert!(approx_eq(l * l + r * r, 1.0, 1e-9));
    }

    let hard_left = compute_pan_gains(-1.0);
    assert!(hard_left.is_ok());
    if let Ok((l, r)) = hard_left {
        assert!(approx_eq(l, 1.0, 1e-9));
        assert!(approx_eq(r, 0.0, 1e-9));
    }

    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert!(approx_eq(samples_to_ms(480, 48_000), 10.0, 1e-9));
    assert!(compute_pan_gains(1.5).is_err());
}

#[test]
fn test_plugin_slot_latency_and_bypass() {
    let mut slot = make_slot(1, "线性均衡", PluginCategory::Equalizer, 128);
    slot.lookahead_samples = 32;
    slot.oversampling_factor = 4;
    slot.tail_samples = 512;

    let active_latency = slot.effective_latency_samples(BranchId(1));
    assert_eq!(active_latency, Ok(128 + 32 + 32));
    assert_eq!(slot.effective_tail_samples(), 512);

    slot.bypassed = true;
    assert_eq!(slot.effective_latency_samples(BranchId(1)), Ok(0));
    assert_eq!(slot.effective_tail_samples(), 0);

    slot.bypassed = false;
    slot.enabled = false;
    assert_eq!(slot.effective_latency_samples(BranchId(1)), Ok(0));
}

#[test]
fn test_branch_duplicate_and_slot_limits() {
    let mut branch = make_branch(1, "压缩支路", BranchRoutingMode::FullBand, 0);
    assert!(
        branch
            .add_slot(make_slot(1, "A", PluginCategory::Dynamics, 10))
            .is_ok()
    );
    let dup = branch.add_slot(make_slot(1, "B", PluginCategory::Dynamics, 20));
    assert!(matches!(dup, Err(SplitterError::DuplicateSlot { .. })));

    assert!(branch.remove_slot(PluginSlotId(1)).is_ok());
    assert!(matches!(
        branch.remove_slot(PluginSlotId(99)),
        Err(SplitterError::MissingSlot { .. })
    ));

    for idx in 1..=MAX_SLOTS_PER_BRANCH {
        assert!(
            branch
                .add_slot(make_slot(idx as u64, "插件", PluginCategory::Utility, 1))
                .is_ok()
        );
    }
    let overflow = branch.add_slot(make_slot(999, "超限", PluginCategory::Utility, 1));
    assert!(matches!(
        overflow,
        Err(SplitterError::SlotLimitExceeded { .. })
    ));
}

#[test]
fn test_auto_longest_branch_alignment_and_dry_padding() {
    let mut container = make_container(1, "并行压缩机架", 48_000);
    let mut fast = make_branch(1, "直通湿路", BranchRoutingMode::FullBand, 0);
    assert!(
        fast.add_slot(make_slot(1, "染色", PluginCategory::Saturation, 12))
            .is_ok()
    );

    let mut slow = make_branch(2, "母带压缩", BranchRoutingMode::FullBand, 1);
    assert!(
        slow.add_slot(make_slot(2, "压缩", PluginCategory::Dynamics, 180))
            .is_ok()
    );
    assert!(
        slow.add_slot(make_slot(3, "限幅", PluginCategory::Dynamics, 64))
            .is_ok()
    );

    let mut mid = make_branch(3, "中频延迟", BranchRoutingMode::FullBand, 2);
    mid.manual_delay_offset_samples = 40;
    assert!(
        mid.add_slot(make_slot(4, "均衡", PluginCategory::Equalizer, 60))
            .is_ok()
    );

    assert!(container.add_branch(fast).is_ok());
    assert!(container.add_branch(slow).is_ok());
    assert!(container.add_branch(mid).is_ok());

    let report = container.compute_alignment_report(&BTreeMap::new());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.all_aligned);
        assert_eq!(r.longest_branch_id, Some(BranchId(2)));
        assert_eq!(r.max_branch_latency_samples, 244);
        assert_eq!(r.dry_path_padding_samples, 244);
        assert_eq!(
            r.branch_reports
                .get(&BranchId(1))
                .map(|b| b.padding_samples),
            Some(232)
        );
        assert_eq!(
            r.branch_reports
                .get(&BranchId(2))
                .map(|b| b.padding_samples),
            Some(0)
        );
        assert_eq!(
            r.branch_reports
                .get(&BranchId(3))
                .map(|b| b.padding_samples),
            Some(144)
        );
    }
}

#[test]
fn test_manual_and_disabled_alignment_policies() {
    let mut container = make_container(1, "手动对齐容器", 48_000);
    let mut b1 = make_branch(1, "短支路", BranchRoutingMode::FullBand, 0);
    assert!(
        b1.add_slot(make_slot(1, "EQ", PluginCategory::Equalizer, 50))
            .is_ok()
    );
    let mut b2 = make_branch(2, "长支路", BranchRoutingMode::FullBand, 1);
    assert!(
        b2.add_slot(make_slot(2, "Comp", PluginCategory::Dynamics, 200))
            .is_ok()
    );
    assert!(container.add_branch(b1).is_ok());
    assert!(container.add_branch(b2).is_ok());

    container.alignment_policy = AlignmentPolicy::ManualFixedSamples(100);
    let manual = container.compute_alignment_report(&BTreeMap::new());
    assert!(manual.is_ok());
    if let Ok(r) = manual {
        assert!(!r.all_aligned);
        assert_eq!(r.dry_path_padding_samples, 100);
        assert_eq!(
            r.branch_reports
                .get(&BranchId(1))
                .map(|b| b.padding_samples),
            Some(50)
        );
        assert_eq!(
            r.branch_reports
                .get(&BranchId(2))
                .map(|b| b.alignment_error_samples),
            Some(100)
        );
    }

    container.alignment_policy = AlignmentPolicy::Disabled;
    let disabled = container.compute_alignment_report(&BTreeMap::new());
    assert!(disabled.is_ok());
    if let Ok(r) = disabled {
        assert!(!r.all_aligned);
        assert_eq!(r.dry_path_padding_samples, 0);
    }
}

#[test]
fn test_crossover_validation_and_band_routing() {
    let valid = CrossoverConfig::new(
        48_000,
        vec![200.0, 2_500.0],
        CrossoverSlope::Db24PerOct,
        true,
        0.707,
    );
    assert!(valid.is_ok());
    if let Ok(cfg) = valid {
        assert_eq!(cfg.band_count(), 3);
        let bands = cfg.build_bands();
        assert!(bands.is_ok());
        if let Ok(list) = bands {
            assert_eq!(list.len(), 3);
            assert_eq!(list[0].label, "低频");
            assert_eq!(list[1].label, "中频");
            assert_eq!(list[2].label, "高频");
        }
        assert_eq!(cfg.classify_frequency_band(100.0), Ok(0));
        assert_eq!(cfg.classify_frequency_band(1_000.0), Ok(1));
        assert_eq!(cfg.classify_frequency_band(10_000.0), Ok(2));
    }

    assert!(
        CrossoverConfig::new(
            48_000,
            vec![2_000.0, 500.0],
            CrossoverSlope::Db12PerOct,
            false,
            0.7
        )
        .is_err()
    );
    assert!(
        CrossoverConfig::new(
            48_000,
            vec![23_500.0],
            CrossoverSlope::Db12PerOct,
            false,
            0.7
        )
        .is_err()
    );
    assert!(CrossoverConfig::new(48_000, vec![], CrossoverSlope::Db12PerOct, false, 0.7).is_err());

    let mut container = make_container(1, "分频机架", 48_000);
    assert!(
        container
            .add_branch(make_branch(
                1,
                "低频轨",
                BranchRoutingMode::CrossoverBand { band_index: 0 },
                0
            ))
            .is_ok()
    );
    assert!(matches!(
        container.validate_routing(),
        Err(SplitterError::CrossoverNotConfigured { .. })
    ));

    let cfg = CrossoverConfig::new(
        48_000,
        vec![300.0],
        CrossoverSlope::Db24PerOct,
        false,
        0.707,
    );
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        assert!(container.set_crossover(c).is_ok());
    }
    assert!(container.validate_routing().is_ok());
}

#[test]
fn test_mid_side_codec_and_pairing_validation() {
    let original = StereoFrame {
        left: 0.75,
        right: -0.25,
    };
    let ms = encode_mid_side(original);
    let restored = decode_mid_side(ms);
    assert!(approx_eq(original.left, restored.left, 1e-12));
    assert!(approx_eq(original.right, restored.right, 1e-12));

    let mono_width = apply_stereo_width(original, 0.0);
    assert!(mono_width.is_ok());
    if let Ok(f) = mono_width {
        assert!(approx_eq(f.left, f.right, 1e-12));
    }

    let corr_same = compute_stereo_correlation(&[0.5, -0.5, 0.25], &[0.5, -0.5, 0.25]);
    assert!(corr_same.is_ok());
    if let Ok(c) = corr_same {
        assert!(approx_eq(c, 1.0, 1e-9));
    }

    let corr_inv = compute_stereo_correlation(&[0.5, -0.5, 0.25], &[-0.5, 0.5, -0.25]);
    assert!(corr_inv.is_ok());
    if let Ok(c) = corr_inv {
        assert!(approx_eq(c, -1.0, 1e-9));
    }

    let mut container = make_container(1, "MS机架", 48_000);
    assert!(
        container
            .add_branch(make_branch(1, "中置", BranchRoutingMode::MidOnly, 0))
            .is_ok()
    );
    assert!(matches!(
        container.validate_routing(),
        Err(SplitterError::MidSidePairingIncomplete {
            mid_count: 1,
            side_count: 0
        })
    ));

    assert!(
        container
            .add_branch(make_branch(2, "侧边", BranchRoutingMode::SideOnly, 1))
            .is_ok()
    );
    assert!(container.validate_routing().is_ok());
}

#[test]
fn test_branch_cycle_detection_and_topological_sort() {
    let mut container = make_container(1, "DAG容器", 48_000);
    assert!(
        container
            .add_branch(make_branch(1, "B1", BranchRoutingMode::FullBand, 0))
            .is_ok()
    );
    assert!(
        container
            .add_branch(make_branch(2, "B2", BranchRoutingMode::FullBand, 1))
            .is_ok()
    );
    assert!(
        container
            .add_branch(make_branch(3, "B3", BranchRoutingMode::FullBand, 2))
            .is_ok()
    );

    let self_loop = RoutingEdge::new(
        RoutingEdgeId(1),
        BranchId(1),
        BranchId(1),
        0.0,
        TapPoint::PostFader,
    );
    assert!(matches!(self_loop, Err(SplitterError::SelfLoopEdge { .. })));

    let e1 = RoutingEdge::new(
        RoutingEdgeId(1),
        BranchId(1),
        BranchId(2),
        0.0,
        TapPoint::PostFader,
    );
    let e2 = RoutingEdge::new(
        RoutingEdgeId(2),
        BranchId(2),
        BranchId(3),
        0.0,
        TapPoint::PostFader,
    );
    if let (Ok(edge1), Ok(edge2)) = (e1, e2) {
        assert!(container.add_edge(edge1).is_ok());
        assert!(container.add_edge(edge2).is_ok());
    }
    let topo = container.topological_sort_branches();
    assert_eq!(topo, Ok(vec![BranchId(1), BranchId(2), BranchId(3)]));

    let e3 = RoutingEdge::new(
        RoutingEdgeId(3),
        BranchId(3),
        BranchId(1),
        0.0,
        TapPoint::PostFader,
    );
    if let Ok(edge3) = e3 {
        assert!(container.add_edge(edge3).is_ok());
    }
    assert!(matches!(
        container.topological_sort_branches(),
        Err(SplitterError::BranchCycleDetected { .. })
    ));
}

#[test]
fn test_nested_container_registry_cycle_and_latency_propagation() {
    let mut child = make_container(2, "子机架", 48_000);
    let mut cb = make_branch(10, "子支路", BranchRoutingMode::FullBand, 0);
    assert!(
        cb.add_slot(make_slot(10, "混响前置", PluginCategory::Reverb, 150))
            .is_ok()
    );
    assert!(child.add_branch(cb).is_ok());

    let mut parent = make_container(1, "父机架", 48_000);
    let mut pb = make_branch(1, "嵌套支路", BranchRoutingMode::FullBand, 0);
    pb.nested_container = Some(ContainerId(2));
    assert!(
        pb.add_slot(make_slot(1, "前置EQ", PluginCategory::Equalizer, 50))
            .is_ok()
    );
    assert!(parent.add_branch(pb).is_ok());

    let mut registry = ContainerRegistry::new();
    assert!(registry.insert(parent).is_ok());
    assert!(registry.insert(child).is_ok());

    let latencies = registry.resolve_all_latencies();
    assert!(latencies.is_ok());
    if let Ok(map) = latencies {
        assert_eq!(map.get(&ContainerId(2)), Some(&150));
        assert_eq!(map.get(&ContainerId(1)), Some(&200));
    }

    if let Some(child_mut) = registry.containers.get_mut(&ContainerId(2)) {
        if let Some(cb_mut) = child_mut.branches.get_mut(&BranchId(10)) {
            cb_mut.nested_container = Some(ContainerId(1));
        }
    }
    assert!(matches!(
        registry.validate_hierarchy(),
        Err(SplitterError::ContainerCycleDetected { .. })
    ));
}

#[test]
fn test_impulse_response_exact_delay_alignment() {
    let mut container = make_container(1, "脉冲对齐验证", 48_000);
    container.mix_law = MixLaw::EqualPowerCosSin;
    container.global_wet_ratio = 0.5;

    let mut short_branch = make_branch(1, "零延时支路", BranchRoutingMode::FullBand, 0);
    assert!(
        short_branch
            .add_slot(make_slot(1, "直通", PluginCategory::Utility, 0))
            .is_ok()
    );

    let mut long_branch = make_branch(2, "4采样延时支路", BranchRoutingMode::FullBand, 1);
    assert!(
        long_branch
            .add_slot(make_slot(2, "延时", PluginCategory::Delay, 4))
            .is_ok()
    );

    assert!(container.add_branch(short_branch).is_ok());
    assert!(container.add_branch(long_branch).is_ok());

    let mut input_l = vec![0.0; 10];
    let mut input_r = vec![0.0; 10];
    input_l[0] = 1.0;
    input_r[0] = 1.0;

    let result = process_stereo_block(&container, &BTreeMap::new(), &input_l, &input_r);
    assert!(result.is_ok());
    if let Ok((out_l, out_r)) = result {
        assert_eq!(out_l.len(), 10);
        let dry_gain = INV_SQRT_2;
        let wet_gain = INV_SQRT_2;
        let pan_center = INV_SQRT_2;
        let target_at_0 = wet_gain * pan_center;
        let target_at_4 = dry_gain + wet_gain * pan_center;
        assert!(approx_eq(out_l[0], target_at_0, 1e-9));
        assert!(approx_eq(out_l[4], target_at_4, 1e-9));
        assert!(approx_eq(out_r[4], target_at_4, 1e-9));
        assert!(approx_eq(out_l[1], 0.0, 1e-9));
    }
}

#[test]
fn test_audit_snapshot_and_diff() {
    let mut container = make_container(1, "快照测试", 48_000);
    let mut b1 = make_branch(1, "主湿路", BranchRoutingMode::FullBand, 0);
    assert!(
        b1.add_slot(make_slot(1, "母带限制", PluginCategory::Dynamics, 2_000))
            .is_ok()
    );
    b1.mix_state.polarity = PhasePolarity::Inverted;
    assert!(container.add_branch(b1).is_ok());

    let diags = audit_container(&container, &BTreeMap::new());
    assert!(diags.iter().any(|d| d.code == "W129_HIGH_LATENCY"));
    assert!(diags.iter().any(|d| d.code == "W129_BRANCH_PHASE_INVERTED"));

    let snap_before = take_snapshot(&container, &BTreeMap::new());
    assert!(snap_before.is_ok());

    container.global_wet_ratio = 0.75;
    let b2 = make_branch(2, "新增支路", BranchRoutingMode::FullBand, 1);
    assert!(container.add_branch(b2).is_ok());

    let snap_after = take_snapshot(&container, &BTreeMap::new());
    assert!(snap_after.is_ok());

    if let (Ok(before), Ok(after)) = (snap_before, snap_after) {
        let diff = diff_snapshots(&before, &after);
        assert!(diff.is_ok());
        if let Ok(d) = diff {
            assert!(d.fingerprint_changed);
            assert_eq!(d.added_branches, vec![BranchId(2)]);
            assert!(d.removed_branches.is_empty());
            assert!(approx_eq(d.wet_ratio_delta, 0.25, 1e-9));
        }
    }
}
