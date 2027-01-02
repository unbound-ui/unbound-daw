use super::*;

#[test]
fn default_stereo_spec_is_valid() {
    let spec = default_channel_spec("ch_vox_lead", ChannelLayout::Stereo);
    let report = validate_channel_topology(&spec);
    assert!(report.valid);
    assert_eq!(collect_error_count(&report), 0);
    assert_eq!(
        report.ordered_kinds,
        vec![
            StageKind::InputTrim,
            StageKind::PolarityInvert,
            StageKind::MonoFold,
            StageKind::InsertRack,
        ]
    );
    assert!(!report.metrics.cancellation_risk);
}

#[test]
fn empty_channel_id_reports_error() {
    let spec = default_channel_spec("   ", ChannelLayout::Stereo);
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::EmptyChannelId)
    );
}

#[test]
fn detects_cycle_in_edges() {
    let mut spec = default_channel_spec("ch_cycle", ChannelLayout::Stereo);
    spec.edges.push(TopologyEdge {
        from: String::from("inserts"),
        to: String::from("trim"),
    });
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::CycleDetected)
    );
}

#[test]
fn detects_self_loop_and_unknown_target() {
    let mut spec = default_channel_spec("ch_bad_edges", ChannelLayout::Stereo);
    spec.edges.push(TopologyEdge {
        from: String::from("trim"),
        to: String::from("trim"),
    });
    spec.edges.push(TopologyEdge {
        from: String::from("trim"),
        to: String::from("ghost"),
    });
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::SelfLoopEdge)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::UnregisteredEdgeTarget)
    );
}

#[test]
fn detects_insert_before_conditioning() {
    let mut spec = default_channel_spec("ch_insert_first", ChannelLayout::Stereo);
    spec.edges = vec![
        TopologyEdge {
            from: String::from("inserts"),
            to: String::from("trim"),
        },
        TopologyEdge {
            from: String::from("trim"),
            to: String::from("polarity"),
        },
        TopologyEdge {
            from: String::from("polarity"),
            to: String::from("mono_fold"),
        },
    ];
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::InsertBeforeConditioning)
    );
}

#[test]
fn detects_fold_before_asymmetric_polarity() {
    let mut spec = default_channel_spec("ch_asym_order", ChannelLayout::Stereo);
    spec.stages[1].polarity = PolarityMode::InvertLeftOnly;
    spec.stages[2].enabled = true;
    spec.edges = vec![
        TopologyEdge {
            from: String::from("trim"),
            to: String::from("mono_fold"),
        },
        TopologyEdge {
            from: String::from("mono_fold"),
            to: String::from("polarity"),
        },
        TopologyEdge {
            from: String::from("polarity"),
            to: String::from("inserts"),
        },
    ];
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::FoldBeforeAsymmetricPolarity)
    );
    assert!(report.metrics.cancellation_risk);
}

#[test]
fn detects_trim_after_fold_risk() {
    let mut spec = default_channel_spec("ch_trim_late", ChannelLayout::Stereo);
    spec.edges = vec![
        TopologyEdge {
            from: String::from("polarity"),
            to: String::from("mono_fold"),
        },
        TopologyEdge {
            from: String::from("mono_fold"),
            to: String::from("trim"),
        },
        TopologyEdge {
            from: String::from("trim"),
            to: String::from("inserts"),
        },
    ];
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::TrimAfterFoldRisk)
    );
}

#[test]
fn detects_mono_layout_asymmetric_polarity_mismatch() {
    let mut spec = default_channel_spec("ch_mono", ChannelLayout::Mono);
    spec.stages[1].polarity = PolarityMode::InvertRightOnly;
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::LayoutPolarityMismatch)
    );
}

#[test]
fn detects_mid_side_fold_hazard() {
    let mut spec = default_channel_spec("ch_ms", ChannelLayout::MidSide);
    spec.stages[2].enabled = true;
    spec.stages[2].mono_law = MonoFoldLaw::EqualPower;
    let report = validate_channel_topology(&spec);
    assert!(!report.valid);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::MidSideFoldOrderHazard)
    );

    spec.stages[2].mono_law = MonoFoldLaw::MidExtract;
    let safe_report = validate_channel_topology(&spec);
    assert!(safe_report.valid);
}

#[test]
fn bypassed_active_polarity_emits_warning_only() {
    let mut spec = default_channel_spec("ch_bypass_pol", ChannelLayout::Stereo);
    spec.stages[1].enabled = false;
    spec.stages[1].polarity = PolarityMode::InvertAll;
    let report = validate_channel_topology(&spec);
    assert!(report.valid);
    assert_eq!(collect_error_count(&report), 0);
    assert_eq!(collect_warning_count(&report), 1);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == OrderViolationKind::BypassWithActiveMode)
    );
}

#[test]
fn build_canonical_topology_reorders_and_validates() {
    let mut spec = default_channel_spec("ch_reorder", ChannelLayout::Stereo);
    spec.policy = FoldPlacementPolicy::PolarityThenTrimThenFold;
    spec.edges.clear();
    let rebuilt = build_canonical_topology(&spec);
    assert!(rebuilt.is_ok());
    if let Ok(canonical) = rebuilt {
        let report = validate_channel_topology(&canonical);
        assert!(report.valid);
        assert_eq!(
            report.ordered_kinds,
            vec![
                StageKind::PolarityInvert,
                StageKind::InputTrim,
                StageKind::MonoFold,
                StageKind::InsertRack,
            ]
        );
    }
}

#[test]
fn batch_summary_and_zh_format_work() {
    let spec_a = default_channel_spec("ch_a", ChannelLayout::Stereo);
    let mut spec_b = default_channel_spec("ch_b", ChannelLayout::DualMono);
    spec_b.stages[0].trim_db = 30.0;
    let summary = summarize_batch(&[spec_a, spec_b]);
    assert_eq!(summary.len(), 2);
    assert!(summary.get("ch_a").is_some_and(|r| r.valid));
    assert!(summary.get("ch_b").is_some_and(|r| !r.valid));
    if let Some(report_a) = summary.get("ch_a") {
        let text = format_report_zh(report_a);
        assert!(text.contains("通道 ch_a 校验通过"));
        assert!(text.contains("前置微调 -> 极性反转 -> 单声道折叠 -> 下游插入链"));
    }
}
