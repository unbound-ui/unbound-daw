use super::{
    ClockDomainId, ClockDomainRole, ClockSourceKind, DeviceId, DiagnosticSeverity, MadiFrameMode,
    NetworkAudioProtocol, PatchRouteId, PatchbayDevice, PatchbayMatrixError, PatchbayMatrixSpec,
    SampleRateHz, SignalPolarity,
};

fn make_dante_console(id: u32, domain: u32, rate: SampleRateHz) -> PatchbayDevice {
    PatchbayDevice {
        id: DeviceId::new(id),
        name: format!("主控调音台{}", id),
        protocol: NetworkAudioProtocol::DantePrimary,
        sample_rate: rate,
        madi_frame_mode: None,
        tx_channels: 64,
        rx_channels: 64,
        max_tx_flows: 4,
        max_rx_flows: 4,
        nominal_latency_us: 1_000,
        redundant_capable: true,
        asrc_enabled: false,
        clock_domain: ClockDomainId::new(domain),
        clock_role: ClockDomainRole::GrandMaster,
        clock_source: ClockSourceKind::PtpV2GrandMaster,
        clock_priority: 10,
        intrinsic_jitter_ps: 120,
    }
}

fn make_madi_stagebox(
    id: u32,
    domain: u32,
    rate: SampleRateHz,
    mode: MadiFrameMode,
    channels: u16,
) -> PatchbayDevice {
    PatchbayDevice {
        id: DeviceId::new(id),
        name: format!("舞台接口箱{}", id),
        protocol: NetworkAudioProtocol::MadiOptical,
        sample_rate: rate,
        madi_frame_mode: Some(mode),
        tx_channels: channels,
        rx_channels: channels,
        max_tx_flows: 0,
        max_rx_flows: 0,
        nominal_latency_us: 500,
        redundant_capable: false,
        asrc_enabled: false,
        clock_domain: ClockDomainId::new(domain),
        clock_role: ClockDomainRole::Follower,
        clock_source: ClockSourceKind::MadiEmbeddedClock,
        clock_priority: 50,
        intrinsic_jitter_ps: 180,
    }
}

#[test]
fn test_madi_smux_channel_limits_by_sample_rate() -> Result<(), String> {
    assert_eq!(
        MadiFrameMode::Legacy56.max_channels_at(SampleRateHz::Hz48000),
        56
    );
    assert_eq!(
        MadiFrameMode::Legacy56.max_channels_at(SampleRateHz::Hz96000),
        28
    );
    assert_eq!(
        MadiFrameMode::Legacy56.max_channels_at(SampleRateHz::Hz192000),
        14
    );
    assert_eq!(
        MadiFrameMode::Extended64.max_channels_at(SampleRateHz::Hz44100),
        64
    );
    assert_eq!(
        MadiFrameMode::Extended64.max_channels_at(SampleRateHz::Hz88200),
        32
    );
    assert_eq!(
        MadiFrameMode::Extended64.max_channels_at(SampleRateHz::Hz176400),
        16
    );

    let mut matrix = PatchbayMatrixSpec::default();
    assert_eq!(PatchbayMatrixSpec::schema_version(), 1);

    let invalid_96k =
        make_madi_stagebox(2, 1, SampleRateHz::Hz96000, MadiFrameMode::Extended64, 48);
    let err = match matrix.register_device(invalid_96k) {
        Ok(()) => return Err("应拦截96千赫MADI超过32通道的配置".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        err,
        PatchbayMatrixError::InvalidChannelCapacity {
            device_id: DeviceId::new(2),
            protocol: "MADI光纤",
            requested: 48,
            limit: 32,
        }
    );

    let valid_96k = make_madi_stagebox(2, 1, SampleRateHz::Hz96000, MadiFrameMode::Extended64, 32);
    matrix
        .register_device(valid_96k)
        .map_err(|e| e.to_string())?;
    assert!(matrix.device(DeviceId::new(2)).is_some());
    Ok(())
}

#[test]
fn test_dante_madi_bridge_routing_and_patch_sheet() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let console = make_dante_console(1, 10, SampleRateHz::Hz48000);
    let mut bridge =
        make_madi_stagebox(2, 10, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 64);
    bridge.protocol = NetworkAudioProtocol::MadiCoaxial;
    bridge.clock_role = ClockDomainRole::BoundaryMaster;
    bridge.clock_source = ClockSourceKind::WordClockBnc;
    assert!(bridge.protocol.is_madi_family());

    matrix.register_device(console).map_err(|e| e.to_string())?;
    matrix.register_device(bridge).map_err(|e| e.to_string())?;
    matrix
        .add_clock_sync_link(DeviceId::new(1), DeviceId::new(2), 90)
        .map_err(|e| e.to_string())?;

    let r1 = matrix
        .add_patch_route(
            DeviceId::new(2),
            3,
            DeviceId::new(1),
            1,
            -1.5,
            SignalPolarity::Normal,
            None,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;
    let r2 = matrix
        .add_patch_route(
            DeviceId::new(1),
            2,
            DeviceId::new(2),
            4,
            0.0,
            SignalPolarity::Inverted,
            Some(101),
            false,
            true,
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(r1.get(), 1);
    assert_eq!(r2.get(), 2);
    assert!(matrix.route(r1).is_some());

    let report = matrix.validate_matrix().map_err(|e| e.to_string())?;
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.device_count, 2);
    assert_eq!(report.active_route_count, 2);

    let sheet = matrix.export_patch_sheet();
    assert_eq!(sheet.len(), 2);
    assert_eq!(sheet[0].dest_device, DeviceId::new(1));
    assert_eq!(sheet[0].dest_channel, 1);
    assert_eq!(sheet[0].total_latency_us, 1_500);
    assert_eq!(sheet[0].sample_rate_label_zh, "48千赫");
    assert_eq!(sheet[0].polarity_label_zh, "正相");
    assert_eq!(sheet[1].dest_device, DeviceId::new(2));
    assert_eq!(sheet[1].polarity_label_zh, "反相");
    assert_eq!(sheet[1].multicast_group, Some(101));
    Ok(())
}

#[test]
fn test_rx_channel_conflict_and_disabled_route_reenable() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let mut dev1 = make_dante_console(1, 1, SampleRateHz::Hz48000);
    dev1.clock_source = ClockSourceKind::PtpV1Dante;
    let mut dev2 = make_dante_console(2, 1, SampleRateHz::Hz48000);
    dev2.clock_role = ClockDomainRole::Follower;
    dev2.protocol = NetworkAudioProtocol::DanteRedundant;

    matrix.register_device(dev1).map_err(|e| e.to_string())?;
    matrix.register_device(dev2).map_err(|e| e.to_string())?;

    let active_route = matrix
        .add_patch_route(
            DeviceId::new(1),
            1,
            DeviceId::new(2),
            1,
            0.0,
            SignalPolarity::Normal,
            None,
            true,
            true,
        )
        .map_err(|e| e.to_string())?;

    let conflict_err = match matrix.add_patch_route(
        DeviceId::new(1),
        2,
        DeviceId::new(2),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        true,
        true,
    ) {
        Ok(_) => return Err("应拦截目标接收通道冲突".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        conflict_err,
        PatchbayMatrixError::RxChannelConflict {
            dest_device: DeviceId::new(2),
            dest_channel: 1,
            existing_route: active_route,
        }
    );

    let standby_route = matrix
        .add_patch_route(
            DeviceId::new(1),
            2,
            DeviceId::new(2),
            1,
            0.0,
            SignalPolarity::Normal,
            None,
            true,
            false,
        )
        .map_err(|e| e.to_string())?;

    assert!(matrix.set_route_enabled(standby_route, true).is_err());

    matrix
        .set_route_enabled(active_route, false)
        .map_err(|e| e.to_string())?;
    matrix
        .set_route_enabled(standby_route, true)
        .map_err(|e| e.to_string())?;
    matrix
        .set_route_enabled(standby_route, true)
        .map_err(|e| e.to_string())?;
    assert!(
        matrix
            .set_route_enabled(PatchRouteId::new(999), true)
            .is_err()
    );
    Ok(())
}

#[test]
fn test_sample_rate_mismatch_and_asrc_clock_domain_bridge() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let d1 = make_dante_console(1, 1, SampleRateHz::Hz48000);
    let mut d2 = make_dante_console(2, 4, SampleRateHz::Hz96000);
    d2.protocol = NetworkAudioProtocol::Aes67Bridge;
    let mut d3 = make_dante_console(3, 2, SampleRateHz::Hz48000);
    d3.asrc_enabled = false;
    let mut d4 = make_dante_console(4, 3, SampleRateHz::Hz48000);
    d4.asrc_enabled = true;

    matrix.register_device(d1).map_err(|e| e.to_string())?;
    matrix.register_device(d2).map_err(|e| e.to_string())?;
    matrix.register_device(d3).map_err(|e| e.to_string())?;
    matrix.register_device(d4).map_err(|e| e.to_string())?;

    let rate_err = match matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(2),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    ) {
        Ok(_) => return Err("应拦截采样率不匹配".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        rate_err,
        PatchbayMatrixError::SampleRateMismatch {
            source_device: DeviceId::new(1),
            source_rate: 48_000,
            dest_device: DeviceId::new(2),
            dest_rate: 96_000,
        }
    );

    let domain_err = match matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(3),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    ) {
        Ok(_) => return Err("应拦截无ASRC的跨时钟域路由".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        domain_err,
        PatchbayMatrixError::ClockDomainMismatch {
            source_device: DeviceId::new(1),
            source_domain: ClockDomainId::new(1),
            dest_device: DeviceId::new(3),
            dest_domain: ClockDomainId::new(2),
        }
    );

    matrix
        .add_patch_route(
            DeviceId::new(1),
            1,
            DeviceId::new(4),
            1,
            0.0,
            SignalPolarity::Normal,
            None,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;

    let report = matrix.validate_matrix().map_err(|e| e.to_string())?;
    let has_asrc_warning = report
        .diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Warning && d.message_zh.contains("异步重采样"));
    assert!(has_asrc_warning);
    Ok(())
}

#[test]
fn test_dante_unicast_flow_budget_and_multicast_relief() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let mut src = make_dante_console(1, 1, SampleRateHz::Hz48000);
    src.max_tx_flows = 2;
    matrix.register_device(src).map_err(|e| e.to_string())?;

    for idx in 2..=4 {
        let mut dst = make_dante_console(idx, 1, SampleRateHz::Hz48000);
        dst.clock_role = ClockDomainRole::Follower;
        matrix.register_device(dst).map_err(|e| e.to_string())?;
    }

    matrix
        .add_patch_route(
            DeviceId::new(1),
            1,
            DeviceId::new(2),
            1,
            0.0,
            SignalPolarity::Normal,
            None,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;
    matrix
        .add_patch_route(
            DeviceId::new(1),
            1,
            DeviceId::new(3),
            1,
            0.0,
            SignalPolarity::Normal,
            None,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;

    let flow_err = match matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(4),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    ) {
        Ok(_) => return Err("单播流数超出2条上限应被拦截".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        flow_err,
        PatchbayMatrixError::DanteFlowBudgetExceeded {
            device_id: DeviceId::new(1),
            active_flows: 3,
            max_flows: 2,
        }
    );

    let mut mcast_matrix = PatchbayMatrixSpec::new();
    let mut src2 = make_dante_console(1, 1, SampleRateHz::Hz48000);
    src2.max_tx_flows = 1;
    mcast_matrix
        .register_device(src2)
        .map_err(|e| e.to_string())?;
    for idx in 2..=4 {
        let mut dst = make_dante_console(idx, 1, SampleRateHz::Hz48000);
        dst.clock_role = ClockDomainRole::Follower;
        mcast_matrix
            .register_device(dst)
            .map_err(|e| e.to_string())?;
        mcast_matrix
            .add_patch_route(
                DeviceId::new(1),
                1,
                DeviceId::new(idx),
                1,
                0.0,
                SignalPolarity::Normal,
                Some(7),
                false,
                true,
            )
            .map_err(|e| e.to_string())?;
    }
    let usage = mcast_matrix.compute_device_flow_usage();
    let Some(src_usage) = usage.get(&DeviceId::new(1)) else {
        return Err("缺少发送端流统计".to_string());
    };
    assert_eq!(src_usage.active_tx_flows, 1);
    assert!(src_usage.multicast_groups.contains(&7));
    assert_eq!(src_usage.used_tx_channels, 1);
    Ok(())
}

#[test]
fn test_redundant_network_protection_and_protocol_multicast() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let dante = make_dante_console(1, 1, SampleRateHz::Hz48000);
    let madi = make_madi_stagebox(2, 1, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 64);
    matrix.register_device(dante).map_err(|e| e.to_string())?;
    matrix.register_device(madi).map_err(|e| e.to_string())?;

    let red_err = match matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(2),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        true,
        true,
    ) {
        Ok(_) => return Err("非冗余设备应拒绝冗余保护路由".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        red_err,
        PatchbayMatrixError::RedundancyUnsupported {
            device_id: DeviceId::new(2),
        }
    );

    let mcast_err = match matrix.add_patch_route(
        DeviceId::new(2),
        1,
        DeviceId::new(1),
        1,
        0.0,
        SignalPolarity::Normal,
        Some(12),
        false,
        true,
    ) {
        Ok(_) => return Err("MADI协议不应支持多播分组".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        mcast_err,
        PatchbayMatrixError::MulticastUnsupportedForProtocol {
            source_device: DeviceId::new(2),
            protocol: "MADI光纤",
        }
    );
    Ok(())
}

#[test]
fn test_clock_hierarchy_grandmaster_and_jitter_accumulation() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let master = make_dante_console(1, 5, SampleRateHz::Hz48000);
    let mut boundary = make_dante_console(2, 5, SampleRateHz::Hz48000);
    boundary.clock_role = ClockDomainRole::BoundaryMaster;
    boundary.clock_priority = 20;
    boundary.intrinsic_jitter_ps = 150;

    let mut leaf = make_madi_stagebox(3, 5, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 64);
    leaf.clock_priority = 40;
    leaf.intrinsic_jitter_ps = 200;

    let mut freerun =
        make_madi_stagebox(4, 5, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 32);
    freerun.clock_role = ClockDomainRole::FreeRun;
    freerun.clock_source = ClockSourceKind::InternalOscillator;

    matrix.register_device(master).map_err(|e| e.to_string())?;
    matrix
        .register_device(boundary)
        .map_err(|e| e.to_string())?;
    matrix.register_device(leaf).map_err(|e| e.to_string())?;
    matrix.register_device(freerun).map_err(|e| e.to_string())?;

    matrix
        .add_clock_sync_link(DeviceId::new(1), DeviceId::new(2), 80)
        .map_err(|e| e.to_string())?;
    matrix
        .add_clock_sync_link(DeviceId::new(2), DeviceId::new(3), 100)
        .map_err(|e| e.to_string())?;

    let summary = matrix
        .build_clock_hierarchy(ClockDomainId::new(5))
        .map_err(|e| e.to_string())?;
    assert_eq!(summary.grand_master, DeviceId::new(1));
    assert_eq!(
        summary.backup_candidates,
        vec![DeviceId::new(2), DeviceId::new(3)]
    );
    assert_eq!(summary.max_hops, 2);
    assert_eq!(summary.max_jitter_ps, 650);

    let Some(leaf_status) = summary.nodes.get(&DeviceId::new(3)) else {
        return Err("缺少叶子节点时钟状态".to_string());
    };
    assert_eq!(leaf_status.hops_from_master, 2);
    assert_eq!(leaf_status.cumulative_jitter_ps, 650);
    assert_eq!(leaf_status.role.label_zh(), "从时钟");
    assert_eq!(leaf_status.source_kind.label_zh(), "MADI内嵌时钟");

    let mut noisy = make_madi_stagebox(5, 5, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 32);
    noisy.intrinsic_jitter_ps = 500;
    matrix.register_device(noisy).map_err(|e| e.to_string())?;
    matrix
        .add_clock_sync_link(DeviceId::new(3), DeviceId::new(5), 200)
        .map_err(|e| e.to_string())?;

    let jitter_err = match matrix.build_clock_hierarchy(ClockDomainId::new(5)) {
        Ok(_) => return Err("超抖动预算应报错".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        jitter_err,
        PatchbayMatrixError::ClockJitterBudgetExceeded { .. }
    ));
    Ok(())
}

#[test]
fn test_clock_sync_cycle_and_multiple_master_rejection() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let m1 = make_dante_console(1, 1, SampleRateHz::Hz48000);
    let m2 = make_dante_console(2, 1, SampleRateHz::Hz48000);
    matrix.register_device(m1).map_err(|e| e.to_string())?;
    matrix.register_device(m2).map_err(|e| e.to_string())?;

    let multi_err = match matrix.build_clock_hierarchy(ClockDomainId::new(1)) {
        Ok(_) => return Err("多主时钟冲突应被拦截".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        multi_err,
        PatchbayMatrixError::ClockDomainMultipleMasters { .. }
    ));

    let mut cycle_matrix = PatchbayMatrixSpec::new();
    let master = make_dante_console(1, 1, SampleRateHz::Hz48000);
    let mut f1 = make_dante_console(2, 1, SampleRateHz::Hz48000);
    f1.clock_role = ClockDomainRole::Follower;
    let mut f2 = make_dante_console(3, 1, SampleRateHz::Hz48000);
    f2.clock_role = ClockDomainRole::Follower;

    cycle_matrix
        .register_device(master)
        .map_err(|e| e.to_string())?;
    cycle_matrix
        .register_device(f1)
        .map_err(|e| e.to_string())?;
    cycle_matrix
        .register_device(f2)
        .map_err(|e| e.to_string())?;

    cycle_matrix
        .add_clock_sync_link(DeviceId::new(2), DeviceId::new(3), 50)
        .map_err(|e| e.to_string())?;
    let cycle_err = match cycle_matrix.add_clock_sync_link(DeviceId::new(3), DeviceId::new(2), 50) {
        Ok(()) => return Err("时钟同步成环应被拦截".to_string()),
        Err(e) => e,
    };
    assert!(matches!(
        cycle_err,
        PatchbayMatrixError::ClockSyncCycleDetected { .. }
    ));
    Ok(())
}

#[test]
fn test_clock_failover_master_deterministic_election() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let m1 = make_dante_console(1, 7, SampleRateHz::Hz48000);
    let mut b1 = make_dante_console(2, 7, SampleRateHz::Hz48000);
    b1.clock_role = ClockDomainRole::Follower;
    b1.clock_priority = 30;
    let mut b2 = make_dante_console(3, 7, SampleRateHz::Hz48000);
    b2.clock_role = ClockDomainRole::BoundaryMaster;
    b2.clock_priority = 15;

    matrix.register_device(m1).map_err(|e| e.to_string())?;
    matrix.register_device(b1).map_err(|e| e.to_string())?;
    matrix.register_device(b2).map_err(|e| e.to_string())?;

    let elected = matrix
        .evaluate_failover_master(ClockDomainId::new(7), DeviceId::new(1))
        .map_err(|e| e.to_string())?;
    assert_eq!(elected.domain_id, ClockDomainId::new(7));
    assert_eq!(elected.failed_device, DeviceId::new(1));
    assert_eq!(elected.elected_master, DeviceId::new(3));
    assert!(elected.summary_zh.contains("自动选举"));

    let empty_err = match matrix.evaluate_failover_master(ClockDomainId::new(99), DeviceId::new(1))
    {
        Ok(_) => return Err("无候补节点时应报错".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        empty_err,
        PatchbayMatrixError::NoFailoverMasterAvailable {
            domain_id: ClockDomainId::new(99),
        }
    );
    Ok(())
}

#[test]
fn test_self_loopback_and_gain_trim_bounds() -> Result<(), String> {
    let mut matrix = PatchbayMatrixSpec::new();
    let console = make_dante_console(1, 1, SampleRateHz::Hz48000);
    matrix.register_device(console).map_err(|e| e.to_string())?;

    let loop_err = match matrix.add_patch_route(
        DeviceId::new(1),
        5,
        DeviceId::new(1),
        5,
        0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    ) {
        Ok(_) => return Err("同设备同通道自环应被拦截".to_string()),
        Err(e) => e,
    };
    assert_eq!(
        loop_err,
        PatchbayMatrixError::SelfLoopbackRejected {
            device_id: DeviceId::new(1),
            channel: 5,
        }
    );

    let gain_nan = matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(1),
        2,
        f64::NAN,
        SignalPolarity::Normal,
        None,
        false,
        true,
    );
    assert!(matches!(
        gain_nan,
        Err(PatchbayMatrixError::InvalidGainTrimDb { .. })
    ));

    let gain_high = matrix.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(1),
        2,
        18.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    );
    assert!(matches!(
        gain_high,
        Err(PatchbayMatrixError::InvalidGainTrimDb { .. })
    ));

    matrix
        .add_patch_route(
            DeviceId::new(1),
            1,
            DeviceId::new(1),
            2,
            -6.0,
            SignalPolarity::Normal,
            None,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_deterministic_digest_independent_of_insertion_order() -> Result<(), String> {
    let mut a = PatchbayMatrixSpec::new();
    let mut b = PatchbayMatrixSpec::new();

    let d1 = make_dante_console(1, 1, SampleRateHz::Hz48000);
    let mut d2 = make_madi_stagebox(2, 1, SampleRateHz::Hz48000, MadiFrameMode::Extended64, 64);
    d2.clock_role = ClockDomainRole::Follower;

    a.register_device(d1.clone()).map_err(|e| e.to_string())?;
    a.register_device(d2.clone()).map_err(|e| e.to_string())?;
    a.add_clock_sync_link(DeviceId::new(1), DeviceId::new(2), 60)
        .map_err(|e| e.to_string())?;
    a.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(2),
        1,
        0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    )
    .map_err(|e| e.to_string())?;
    a.add_patch_route(
        DeviceId::new(2),
        2,
        DeviceId::new(1),
        2,
        -3.0,
        SignalPolarity::Inverted,
        None,
        false,
        true,
    )
    .map_err(|e| e.to_string())?;

    b.register_device(d2).map_err(|e| e.to_string())?;
    b.register_device(d1).map_err(|e| e.to_string())?;
    b.add_clock_sync_link(DeviceId::new(1), DeviceId::new(2), 60)
        .map_err(|e| e.to_string())?;
    b.add_patch_route(
        DeviceId::new(2),
        2,
        DeviceId::new(1),
        2,
        -3.0,
        SignalPolarity::Inverted,
        None,
        false,
        true,
    )
    .map_err(|e| e.to_string())?;
    b.add_patch_route(
        DeviceId::new(1),
        1,
        DeviceId::new(2),
        1,
        -0.0,
        SignalPolarity::Normal,
        None,
        false,
        true,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(
        a.deterministic_digest_fnv1a64(),
        b.deterministic_digest_fnv1a64()
    );
    Ok(())
}

#[test]
fn test_all_error_messages_and_labels_are_simplified_chinese() -> Result<(), String> {
    let sample_errors = [
        PatchbayMatrixError::EmptyDeviceName,
        PatchbayMatrixError::DuplicateDevice {
            device_id: DeviceId::new(1),
        },
        PatchbayMatrixError::DeviceNotFound {
            device_id: DeviceId::new(2),
        },
        PatchbayMatrixError::InvalidNominalLatency {
            device_id: DeviceId::new(1),
            latency_us: 0,
        },
        PatchbayMatrixError::InvalidFlowBudget {
            device_id: DeviceId::new(1),
        },
        PatchbayMatrixError::ChannelOutOfRange {
            device_id: DeviceId::new(1),
            direction: "发送",
            channel: 99,
            capacity: 64,
        },
        PatchbayMatrixError::RouteNotFound {
            route_id: PatchRouteId::new(7),
        },
        PatchbayMatrixError::RouteIdOverflow,
        PatchbayMatrixError::ClockDomainMissingMaster {
            domain_id: ClockDomainId::new(1),
        },
        PatchbayMatrixError::ClockNodeUnreachable {
            domain_id: ClockDomainId::new(1),
            device_id: DeviceId::new(2),
        },
        PatchbayMatrixError::ClockSyncCrossDomain {
            upstream: DeviceId::new(1),
            downstream: DeviceId::new(2),
        },
        PatchbayMatrixError::ClockSyncSelfLoop {
            device_id: DeviceId::new(1),
        },
        PatchbayMatrixError::ClockSyncDuplicateDownstream {
            downstream: DeviceId::new(2),
        },
        PatchbayMatrixError::ClockMasterCannotFollow {
            device_id: DeviceId::new(1),
        },
        PatchbayMatrixError::ClockHopLimitExceeded {
            domain_id: ClockDomainId::new(1),
            device_id: DeviceId::new(9),
            hops: 9,
            limit: 8,
        },
    ];

    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    assert_eq!(SampleRateHz::Hz44100.label_zh(), "44.1千赫");
    assert_eq!(SampleRateHz::Hz88200.label_zh(), "88.2千赫");
    assert_eq!(SampleRateHz::Hz96000.label_zh(), "96千赫");
    assert_eq!(SampleRateHz::Hz176400.label_zh(), "176.4千赫");
    assert_eq!(SampleRateHz::Hz192000.label_zh(), "192千赫");
    assert_eq!(ClockDomainRole::GrandMaster.label_zh(), "主时钟");
    assert_eq!(ClockDomainRole::BoundaryMaster.label_zh(), "边界主时钟");
    assert_eq!(ClockDomainRole::FreeRun.label_zh(), "自由运行");
    assert_eq!(ClockSourceKind::PtpV2GrandMaster.label_zh(), "PTPv2主时钟");
    assert_eq!(ClockSourceKind::PtpV1Dante.label_zh(), "Dante-PTPv1时钟");
    assert_eq!(ClockSourceKind::WordClockBnc.label_zh(), "BNC字时钟");
    assert_eq!(ClockSourceKind::InternalOscillator.label_zh(), "内部晶振");
    Ok(())
}
