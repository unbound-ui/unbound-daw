use super::*;
use std::collections::BTreeMap;

fn cid(hex: &str) -> BridgeResult<ClockIdentity> {
    ClockIdentity::from_hex(hex)
}

fn bmca(
    node: &str,
    protocol: NetworkProtocol,
    priority1: u8,
    clock_class: u8,
    hex: &str,
    preferred: bool,
    ext_present: bool,
    ptp_ver: Option<PtpVersion>,
    lock_state: ClockLockState,
) -> BridgeResult<BmcaDataset> {
    Ok(BmcaDataset {
        node_id: BridgeNodeId::new(node)?,
        protocol,
        priority1,
        clock_class,
        clock_accuracy: 0x20,
        offset_scaled_log_variance: 0x4e5d,
        priority2: 128,
        clock_identity: cid(hex)?,
        steps_removed: 0,
        preferred_master: preferred,
        external_clock_present: ext_present,
        ptp_version: ptp_ver,
        ptp_domain: None,
        lock_state,
    })
}

fn build_sample_node(
    id: &str,
    domain: &str,
    protocol: NetworkProtocol,
    rate: SampleRateHz,
    hex: &str,
    dual_nic: bool,
    hw_src: bool,
    preferred: bool,
    ptp_ver: Option<PtpVersion>,
) -> BridgeResult<ClockNodeSpec> {
    let ds = bmca(
        id,
        protocol,
        128,
        248,
        hex,
        preferred,
        false,
        ptp_ver,
        ClockLockState::Locked,
    )?;
    let mut node = ClockNodeSpec::new(
        BridgeNodeId::new(id)?,
        format!("测试节点 {}", id),
        ClockDomainId::new(domain)?,
        protocol,
        rate,
        ds,
    )?;
    node.hardware_src_available = hw_src;
    node.add_port(NetworkPortSpec::new(
        PortId::new("p-main")?,
        protocol,
        if dual_nic {
            RedundancyRole::Primary
        } else {
            RedundancyRole::Standalone
        },
        PortRole::BoundaryBridge,
    ))?;
    if dual_nic {
        node.add_port(NetworkPortSpec::new(
            PortId::new("p-sec")?,
            protocol,
            RedundancyRole::Secondary,
            PortRole::Passive,
        ))?;
    }
    Ok(node)
}

#[test]
fn test_identifier_validation_errors_zh() {
    let e1 = BridgeNodeId::new("   ");
    assert!(e1.is_err());
    if let Err(err) = e1 {
        assert!(err.to_string().contains("节点"));
    }
    let e2 = ClockDomainId::new("");
    assert!(e2.is_err());
    let e3 = LinkId::new("");
    assert!(e3.is_err());
    let e4 = PortId::new(" ");
    assert!(e4.is_err());
}

#[test]
fn test_ptp_domain_and_sample_rate_rules() -> BridgeResult<()> {
    let d0 = PtpDomainNumber::new(0)?;
    assert_eq!(d0.value(), 0);
    let d127 = PtpDomainNumber::new(127)?;
    assert_eq!(d127.value(), 127);
    assert!(PtpDomainNumber::new(128).is_err());

    let r48 = SampleRateHz::from_u32(48_000)?;
    let r96 = SampleRateHz::from_u32(96_000)?;
    let r441 = SampleRateHz::from_u32(44_100)?;
    assert!(r48.is_same_family(r96));
    assert!(!r48.is_same_family(r441));
    assert!(r48.is_aes50_supported());
    assert!(r96.is_aes50_supported());
    assert!(!r441.is_aes50_supported());
    assert_eq!(r48.integer_ratio(r96), Some((2, 1)));
    assert_eq!(r48.integer_ratio(r441), None);
    assert!(SampleRateHz::from_u32(32_000).is_err());
    Ok(())
}

#[test]
fn test_aes50_frame_modes_and_status() {
    assert_eq!(Aes50FrameMode::Standard48k.max_channels_per_link(), 48);
    assert_eq!(Aes50FrameMode::Double96k.max_channels_per_link(), 24);
    assert_eq!(
        Aes50FrameMode::Standard48k.expected_sample_rate(),
        SampleRateHz::Hz48000
    );
    assert_eq!(
        Aes50FrameMode::Double96k.expected_sample_rate(),
        SampleRateHz::Hz96000
    );
}

#[test]
fn test_clock_identity_parsing_and_formatting() -> BridgeResult<()> {
    let id = cid("00:1d:c1:ff:fe:01:23:45")?;
    assert_eq!(id.to_formatted_hex(), "00:1d:c1:ff:fe:01:23:45");
    assert_eq!(id.as_bytes()[0], 0x00);
    assert_eq!(id.as_bytes()[7], 0x45);
    assert!(ClockIdentity::from_slice(&[1, 2, 3]).is_err());
    assert!(ClockIdentity::from_hex("zz:11:22:33:44:55:66:77").is_err());
    Ok(())
}

#[test]
fn test_topology_registration_and_validation() -> BridgeResult<()> {
    let mut topo = ClockDomainBridgeTopology::new();
    topo.register_domain(ClockDomainSpec {
        domain_id: ClockDomainId::new("dante-main")?,
        label: "主 Dante 域".to_string(),
        protocol: NetworkProtocol::DantePtpV2,
        ptp_domain: Some(PtpDomainNumber::new(0)?),
        nominal_sample_rate: SampleRateHz::Hz48000,
        require_hardware_src_on_bridge: true,
    })?;
    topo.register_domain(ClockDomainSpec {
        domain_id: ClockDomainId::new("aes50-stage")?,
        label: "舞台 AES50 域".to_string(),
        protocol: NetworkProtocol::Aes50Sync,
        ptp_domain: None,
        nominal_sample_rate: SampleRateHz::Hz96000,
        require_hardware_src_on_bridge: true,
    })?;

    let mut n1 = build_sample_node(
        "dante-core",
        "dante-main",
        NetworkProtocol::DantePtpV2,
        SampleRateHz::Hz48000,
        "00:1d:c1:00:00:00:00:01",
        true,
        true,
        true,
        Some(PtpVersion::V2),
    )?;
    n1.add_port(NetworkPortSpec::new(
        PortId::new("aes-bridge")?,
        NetworkProtocol::Aes50Sync,
        RedundancyRole::Primary,
        PortRole::BoundaryBridge,
    ))?;
    let mut n2 = build_sample_node(
        "aes50-box",
        "aes50-stage",
        NetworkProtocol::Aes50Sync,
        SampleRateHz::Hz96000,
        "00:1d:c1:00:00:00:00:02",
        true,
        false,
        false,
        None,
    )?;
    n2.is_bridge_boundary = true;

    topo.register_node(n1)?;
    topo.register_node(n2)?;
    topo.register_link(BridgeLinkSpec {
        link_id: LinkId::new("lk-bridge-1")?,
        src_node: BridgeNodeId::new("dante-core")?,
        src_port: PortId::new("aes-bridge")?,
        dst_node: BridgeNodeId::new("aes50-box")?,
        dst_port: PortId::new("p-main")?,
        protocol: NetworkProtocol::Aes50Sync,
        redundancy_role: RedundancyRole::Primary,
        one_way_delay_ps: 120_000,
        mtu_bytes: 1500,
        enabled: true,
    })?;
    topo.validate_topology()?;
    assert_eq!(topo.cross_domain_links().len(), 1);
    Ok(())
}

#[test]
fn test_topology_cycle_detection() -> BridgeResult<()> {
    let mut topo = ClockDomainBridgeTopology::new();
    topo.register_domain(ClockDomainSpec {
        domain_id: ClockDomainId::new("d0")?,
        label: "测试域".to_string(),
        protocol: NetworkProtocol::DantePtpV2,
        ptp_domain: Some(PtpDomainNumber::new(0)?),
        nominal_sample_rate: SampleRateHz::Hz48000,
        require_hardware_src_on_bridge: false,
    })?;
    for (id, hex) in [
        ("n1", "00:00:00:00:00:00:00:01"),
        ("n2", "00:00:00:00:00:00:00:02"),
        ("n3", "00:00:00:00:00:00:00:03"),
    ] {
        topo.register_node(build_sample_node(
            id,
            "d0",
            NetworkProtocol::DantePtpV2,
            SampleRateHz::Hz48000,
            hex,
            false,
            false,
            false,
            Some(PtpVersion::V2),
        )?)?;
    }
    for (lid, s, d) in [("l1", "n1", "n2"), ("l2", "n2", "n3"), ("l3", "n3", "n1")] {
        topo.register_link(BridgeLinkSpec {
            link_id: LinkId::new(lid)?,
            src_node: BridgeNodeId::new(s)?,
            src_port: PortId::new("p-main")?,
            dst_node: BridgeNodeId::new(d)?,
            dst_port: PortId::new("p-main")?,
            protocol: NetworkProtocol::DantePtpV2,
            redundancy_role: RedundancyRole::Standalone,
            one_way_delay_ps: 50_000,
            mtu_bytes: 1500,
            enabled: true,
        })?;
    }
    assert!(topo.detect_sync_cycle().is_some());
    assert!(topo.validate_topology().is_err());
    Ok(())
}

#[test]
fn test_bmca_election_and_split_brain() -> BridgeResult<()> {
    let arb = BmcaArbitrator::default();
    let c1 = bmca(
        "node-a",
        NetworkProtocol::DantePtpV2,
        128,
        248,
        "00:1d:c1:00:00:00:00:0a",
        true,
        true,
        Some(PtpVersion::V2),
        ClockLockState::Locked,
    )?;
    let c2 = bmca(
        "node-b",
        NetworkProtocol::DantePtpV1,
        128,
        248,
        "00:1d:c1:00:00:00:00:0b",
        true,
        false,
        Some(PtpVersion::V1),
        ClockLockState::Locked,
    )?;
    let c3 = bmca(
        "node-c",
        NetworkProtocol::Aes50Sync,
        200,
        255,
        "00:1d:c1:00:00:00:00:0c",
        false,
        false,
        None,
        ClockLockState::Unlocked,
    )?;
    let dec = arb.elect(&[c2, c3, c1], Some(&BridgeNodeId::new("node-b")?))?;
    assert_eq!(dec.elected_master.as_str(), "node-a");
    assert!(dec.master_switched);
    assert!(dec.split_brain_detected);
    assert!(dec.ptp_version_mixed);
    assert_eq!(dec.traces.len(), 1);
    Ok(())
}

#[test]
fn test_clock_lock_state_machine_and_ppm_drift() -> BridgeResult<()> {
    let mut sm = ClockLockStateMachine::new(DriftThresholdProfile::dante_default(), 500_000)?;
    assert_eq!(sm.current_state(), ClockLockState::FreeRunning);
    for i in 0..4u64 {
        let ev = sm.ingest_sample(ClockDriftSample {
            timestamp_us: i * 100_000,
            measured_ppm: 1.5,
            jitter_ns: 100,
            phase_offset_ns: 20,
        });
        assert_eq!(ev.severity, DriftSeverity::Normal);
    }
    assert_eq!(sm.current_state(), ClockLockState::Locked);

    let ev_bad = sm.ingest_sample(ClockDriftSample {
        timestamp_us: 600_000,
        measured_ppm: 250.0,
        jitter_ns: 5_000,
        phase_offset_ns: 10_000,
    });
    assert_eq!(ev_bad.severity, DriftSeverity::LossOfLock);
    assert_eq!(sm.current_state(), ClockLockState::Unlocked);
    assert!(ev_bad.recommend_enable_src);
    assert!(!sm.transitions().is_empty());
    Ok(())
}

#[test]
fn test_src_policy_bypass_async_and_blocked() -> BridgeResult<()> {
    let eval = SrcPolicyEvaluator;
    let d1 = eval.evaluate(&SrcPolicyRequest {
        source_domain: ClockDomainId::new("d1")?,
        target_domain: ClockDomainId::new("d2")?,
        source_rate: SampleRateHz::Hz48000,
        target_rate: SampleRateHz::Hz48000,
        shared_master_clock: true,
        measured_ppm_drift: 0.4,
        ppm_bypass_limit: 2.0,
        hardware_src_available: true,
        quality_tier: SrcQualityTier::LiveStandard,
        latency_budget_us: 500,
    })?;
    assert_eq!(d1.mode, SrcDecisionMode::BypassBitExact);
    assert!(d1.bypass_safe);

    let d2 = eval.evaluate(&SrcPolicyRequest {
        source_domain: ClockDomainId::new("d1")?,
        target_domain: ClockDomainId::new("d2")?,
        source_rate: SampleRateHz::Hz48000,
        target_rate: SampleRateHz::Hz96000,
        shared_master_clock: false,
        measured_ppm_drift: 12.0,
        ppm_bypass_limit: 2.0,
        hardware_src_available: true,
        quality_tier: SrcQualityTier::BroadcastUltra,
        latency_budget_us: 1000,
    })?;
    assert_eq!(d2.mode, SrcDecisionMode::EnableAsyncDomain);
    assert!(!d2.within_latency_budget);
    assert!(d2.warning_zh.is_some());

    let d3 = eval.evaluate(&SrcPolicyRequest {
        source_domain: ClockDomainId::new("d1")?,
        target_domain: ClockDomainId::new("d2")?,
        source_rate: SampleRateHz::Hz48000,
        target_rate: SampleRateHz::Hz96000,
        shared_master_clock: false,
        measured_ppm_drift: 0.0,
        ppm_bypass_limit: 2.0,
        hardware_src_available: false,
        quality_tier: SrcQualityTier::LiveStandard,
        latency_budget_us: 1000,
    })?;
    assert_eq!(d3.mode, SrcDecisionMode::BlockedIncompatible);
    Ok(())
}

#[test]
fn test_redundancy_switch_controller_failover_and_flap() -> BridgeResult<()> {
    let mut ctrl = RedundancySwitchController::new(FailoverPolicy {
        cooldown_ms: 1000,
        flap_window_ms: 10_000,
        max_switches_in_window: 2,
        ..FailoverPolicy::default_policy()
    })?;
    let ok = NicHealthMetrics::healthy_default();
    let down = NicHealthMetrics {
        link_up: false,
        ..ok
    };
    let d1 = ctrl.evaluate(1000, &down, &ok, None);
    assert!(d1.switched);
    assert_eq!(d1.active_role, RedundancyRole::Secondary);
    assert!(d1.hitless);
    assert_eq!(d1.trigger, FailoverTrigger::LinkDown);

    let d_cool = ctrl.evaluate(1500, &ok, &down, None);
    assert!(!d_cool.switched);

    let d2 = ctrl.evaluate(2500, &ok, &down, None);
    assert!(d2.switched);
    assert_eq!(d2.active_role, RedundancyRole::Primary);

    let d_flap = ctrl.evaluate(4000, &down, &ok, None);
    assert!(!d_flap.switched);
    assert!(d_flap.flap_protection_tripped);
    Ok(())
}

#[test]
fn test_sample_slip_diagnostics_and_causes() -> BridgeResult<()> {
    let mut diag = SampleSlipDiagnostics::new(32);
    let node = BridgeNodeId::new("bridge-1")?;
    let dom = ClockDomainId::new("aes50-a")?;
    let e1 = diag.record(100, node.clone(), dom.clone(), 480, 480, 50, false, false)?;
    assert_eq!(e1.classification, SlipClassification::None);
    let e2 = diag.record(200, node.clone(), dom.clone(), 480, 482, 52, false, false)?;
    assert_eq!(e2.classification, SlipClassification::IsolatedTransient);
    let e3 = diag.record(300, node.clone(), dom.clone(), 480, 483, 55, false, false)?;
    assert_eq!(e3.classification, SlipClassification::PeriodicDrift);
    let e4 = diag.record(400, node.clone(), dom.clone(), 480, 470, 50, true, false)?;
    assert_eq!(e4.classification, SlipClassification::FailoverGlitch);
    let e5 = diag.record(500, node.clone(), dom.clone(), 480, 476, 3, false, false)?;
    assert_eq!(e5.classification, SlipClassification::BufferUnderrun);
    let e6 = diag.record(600, node.clone(), dom.clone(), 480, 400, 50, false, false)?;
    assert_eq!(e6.classification, SlipClassification::DomainStepJump);

    assert!(
        diag.record(700, node, dom, 480, 480, 120, false, false)
            .is_err()
    );

    let stats = diag.analyze_window();
    assert_eq!(stats.total_events, 6);
    assert_eq!(stats.max_abs_delta_samples, 80);
    assert!(
        stats
            .suspected_causes
            .contains(&SlipRootCause::SrcIncorrectlyBypassed)
    );
    assert!(
        stats
            .suspected_causes
            .contains(&SlipRootCause::RedundantSwitchover)
    );
    assert!(
        stats
            .suspected_causes
            .contains(&SlipRootCause::BufferSizingTooSmall)
    );
    Ok(())
}

#[test]
fn test_full_audit_report_generation() -> BridgeResult<()> {
    let mut topo = ClockDomainBridgeTopology::new();
    topo.register_domain(ClockDomainSpec {
        domain_id: ClockDomainId::new("dante-a")?,
        label: "Dante 主控".to_string(),
        protocol: NetworkProtocol::DantePtpV2,
        ptp_domain: Some(PtpDomainNumber::new(0)?),
        nominal_sample_rate: SampleRateHz::Hz48000,
        require_hardware_src_on_bridge: true,
    })?;
    topo.register_domain(ClockDomainSpec {
        domain_id: ClockDomainId::new("aes50-b")?,
        label: "AES50 舞台".to_string(),
        protocol: NetworkProtocol::Aes50Sync,
        ptp_domain: None,
        nominal_sample_rate: SampleRateHz::Hz96000,
        require_hardware_src_on_bridge: true,
    })?;
    let mut n1 = build_sample_node(
        "gw-main",
        "dante-a",
        NetworkProtocol::DantePtpV2,
        SampleRateHz::Hz48000,
        "00:1d:c1:11:11:11:11:01",
        true,
        true,
        true,
        Some(PtpVersion::V2),
    )?;
    n1.add_port(NetworkPortSpec::new(
        PortId::new("aes-a")?,
        NetworkProtocol::Aes50Sync,
        RedundancyRole::Primary,
        PortRole::BoundaryBridge,
    ))?;
    let n2 = build_sample_node(
        "stage-rack",
        "aes50-b",
        NetworkProtocol::Aes50Sync,
        SampleRateHz::Hz96000,
        "00:1d:c1:11:11:11:11:02",
        true,
        true,
        false,
        None,
    )?;
    topo.register_node(n1)?;
    topo.register_node(n2)?;
    topo.register_link(BridgeLinkSpec {
        link_id: LinkId::new("lk-dante-aes50")?,
        src_node: BridgeNodeId::new("gw-main")?,
        src_port: PortId::new("aes-a")?,
        dst_node: BridgeNodeId::new("stage-rack")?,
        dst_port: PortId::new("p-main")?,
        protocol: NetworkProtocol::Aes50Sync,
        redundancy_role: RedundancyRole::Primary,
        one_way_delay_ps: 80_000,
        mtu_bytes: 1500,
        enabled: true,
    })?;

    let orch = BridgeSpecOrchestrator::default();
    let diag = SampleSlipDiagnostics::new(16);
    let mut ppm_map = BTreeMap::new();
    ppm_map.insert(BridgeNodeId::new("stage-rack")?, 0.8);
    let report = orch.run_full_audit(&topo, &diag, &ppm_map)?;
    assert!(report.passed);
    assert_eq!(report.critical_count(), 0);
    let text = report.render_text_report();
    assert!(text.contains("通过"));
    assert!(text.contains("BMCA"));
    assert!(text.contains("SRC"));
    Ok(())
}

#[test]
fn test_bmca_tiebreaker_by_clock_identity() -> BridgeResult<()> {
    let arb = BmcaArbitrator::default();
    let a = bmca(
        "tie-1",
        NetworkProtocol::DantePtpV2,
        128,
        248,
        "00:1d:c1:00:00:00:00:01",
        false,
        false,
        Some(PtpVersion::V2),
        ClockLockState::Locked,
    )?;
    let b = bmca(
        "tie-2",
        NetworkProtocol::DantePtpV2,
        128,
        248,
        "00:1d:c1:00:00:00:00:02",
        false,
        false,
        Some(PtpVersion::V2),
        ClockLockState::Locked,
    )?;
    let (ord, field) = arb.compare_datasets(&a, &b);
    assert_eq!(ord, std::cmp::Ordering::Less);
    assert_eq!(field, BmcaComparisonField::ClockIdentity);
    let dec = arb.elect(&[b, a], None)?;
    assert_eq!(dec.elected_master.as_str(), "tie-1");
    assert_eq!(
        dec.backup_master.as_ref().map(BridgeNodeId::as_str),
        Some("tie-2")
    );
    assert!(!dec.split_brain_detected);
    Ok(())
}
