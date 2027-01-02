use super::*;
use AppIsolationMode as IM;
use AsrcQualityProfile as QP;
use MonitorProtectionActionKind as AK;
use RoutingEdgeKind as EK;
use RoutingNodeKind as NK;
use SystemCaptureBackend as SB;

fn nd(id: &str, kind: NK) -> RoutingNodeSpec {
    RoutingNodeSpec {
        id: id.to_string(),
        kind,
        channel_count: 2,
        clock_domain_id: "master_48k".to_string(),
        record_armed: false,
        input_monitor_enabled: false,
    }
}

fn ed(id: &str, from: &str, to: &str, kind: EK, gain_db: f64) -> RoutingEdgeSpec {
    RoutingEdgeSpec {
        id: id.to_string(),
        from_node: from.to_string(),
        to_node: to.to_string(),
        kind,
        gain_db,
        muted: false,
        latency_samples: 0,
    }
}

fn req(app_id: &str, pid: u32, ch: u16, mode: IM, priority: u8, excl: bool) -> AppCaptureRequest {
    AppCaptureRequest {
        app_id: app_id.to_string(),
        process_id: pid,
        display_name: format!("App-{}", app_id),
        requested_channels: ch,
        isolation_mode: mode,
        priority,
        exclude_from_system_mix: excl,
    }
}

fn pool(
    id: &str,
    backend: SB,
    total: u16,
    reclaim: bool,
    max_sub: u16,
) -> VirtualBusChannelPoolSpec {
    VirtualBusChannelPoolSpec {
        bus_id: id.to_string(),
        backend,
        total_channels: total,
        reserved_system_channels: 2,
        alignment_step: 2,
        allow_dynamic_reclaim: reclaim,
        max_apps_per_submix: max_sub,
    }
}

fn br(id: &str, src: &str, dst: &str, profile: QP, ring: u32) -> AsyncRateBridgeSpec {
    AsyncRateBridgeSpec {
        bridge_id: id.to_string(),
        source_domain_id: src.to_string(),
        target_domain_id: dst.to_string(),
        quality_profile: profile,
        ring_buffer_frames: ring,
        target_fill_ratio: 0.5,
    }
}

fn domains() -> Vec<ClockDomainSpec> {
    vec![
        ClockDomainSpec {
            domain_id: "master_48k".into(),
            nominal_sample_rate_hz: 48_000,
            buffer_frames: 128,
            drift_ppm: 0.0,
            jitter_ms: 0.4,
        },
        ClockDomainSpec {
            domain_id: "sys_44k1".into(),
            nominal_sample_rate_hz: 44_100,
            buffer_frames: 256,
            drift_ppm: 35.0,
            jitter_ms: 0.8,
        },
    ]
}

#[test]
fn acyclic_loopback_capture_topology_produces_deterministic_order() {
    let nodes = vec![
        nd("app_browser", NK::SystemAppCapture),
        nd("loopback_1", NK::VirtualLoopbackBus),
        nd("track_rec", NK::DawTrack),
        nd("mon_main", NK::MonitorBus),
        nd("hw_speakers", NK::HardwareOutput),
    ];
    let edges = vec![
        ed("e1", "app_browser", "loopback_1", EK::LoopbackTap, 0.0),
        ed("e2", "loopback_1", "track_rec", EK::DirectSend, 0.0),
        ed("e3", "track_rec", "mon_main", EK::MonitorFeed, -3.0),
        ed("e4", "mon_main", "hw_speakers", EK::DirectSend, 0.0),
    ];
    let res = analyze_routing_cycles(&nodes, &edges, -12.0);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!(r.is_acyclic && r.active_howling_cycle_count == 0 && r.cycles.is_empty());
        let target: Vec<String> = [
            "app_browser",
            "loopback_1",
            "track_rec",
            "mon_main",
            "hw_speakers",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        assert_eq!(r.topological_order, target);
    }
}

#[test]
fn detects_multi_hop_implicit_loopback_cycle_and_self_loop() {
    let nodes = vec![
        nd("loopback_sys", NK::VirtualLoopbackBus),
        nd("track_vox", NK::DawTrack),
        nd("mon_bus", NK::MonitorBus),
        nd("bus_self", NK::VirtualLoopbackBus),
    ];
    let edges = vec![
        ed("e_tap", "loopback_sys", "track_vox", EK::LoopbackTap, 0.0),
        ed("e_mon", "track_vox", "mon_bus", EK::MonitorFeed, 0.0),
        ed(
            "e_ret",
            "mon_bus",
            "loopback_sys",
            EK::SystemMixReturn,
            -1.0,
        ),
        ed("e_self", "bus_self", "bus_self", EK::LoopbackTap, -2.0),
    ];
    let res = analyze_routing_cycles(&nodes, &edges, -12.0);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!(!r.is_acyclic && r.cycles.len() == 2 && r.active_howling_cycle_count == 2);
        assert!(
            r.cycles
                .iter()
                .any(|c| c.is_self_loop && c.suggested_cut_edge_id == "e_self")
        );
        assert!(r.cycles.iter().any(|c| !c.is_self_loop
            && c.risk_level == FeedbackRiskLevel::CriticalHowling
            && c.suggested_cut_edge_id == "e_mon"));
    }
}

#[test]
fn auto_monitor_protection_mutes_feedback_and_disables_hardware_direct_monitor() {
    let nodes = vec![
        nd("lb", NK::VirtualLoopbackBus),
        nd("trk", NK::DawTrack),
        nd("mon", NK::MonitorBus),
    ];
    let edges = vec![
        ed("e1", "lb", "trk", EK::LoopbackTap, 0.0),
        ed("e2", "trk", "mon", EK::MonitorFeed, 0.0),
        ed("e3", "mon", "lb", EK::SystemMixReturn, 0.0),
    ];
    let tracks = vec![TrackMonitorState {
        track_node_id: "trk".into(),
        record_armed: true,
        software_monitor_enabled: true,
        hardware_direct_monitor_enabled: true,
        monitor_gain_db: 0.0,
    }];
    let res = evaluate_monitor_protection(
        &nodes,
        &edges,
        &tracks,
        &AutoMonitorProtectionPolicy::default(),
    );
    assert!(res.is_ok());
    if let Ok(p) = res {
        assert!(p.howling_prevented && p.remaining_active_howling_cycles == 0);
        assert!(
            p.actions
                .iter()
                .any(|a| a.kind == AK::DisableHardwareDirectMonitor)
        );
        assert!(
            p.actions
                .iter()
                .any(|a| a.kind == AK::MuteMonitorEdge && a.target_id == "e2")
        );
        assert!(
            p.actions
                .iter()
                .any(|a| a.kind == AK::MuteTrackInputMonitor)
        );
        assert!(
            !p.updated_tracks[0].hardware_direct_monitor_enabled
                && !p.updated_tracks[0].software_monitor_enabled
        );
    }
}

#[test]
fn strict_block_and_attenuate_policies_behave_per_contract() {
    let nodes = vec![nd("lb", NK::VirtualLoopbackBus), nd("trk", NK::DawTrack)];
    let edges = vec![
        ed("e1", "lb", "trk", EK::LoopbackTap, 0.0),
        ed("e2", "trk", "lb", EK::MonitorFeed, 0.0),
    ];
    let strict = AutoMonitorProtectionPolicy {
        mode: MonitorProtectionMode::StrictBlock,
        ..AutoMonitorProtectionPolicy::default()
    };
    let blocked = evaluate_monitor_protection(&nodes, &edges, &[], &strict);
    assert!(matches!(
        blocked,
        Err(LoopbackRoutingError::FeedbackCycleBlocked(_, _))
    ));
    if let Err(err) = blocked {
        assert!(err.to_string().contains("严格阻断策略"));
    }
    let atten_pol = AutoMonitorProtectionPolicy {
        mode: MonitorProtectionMode::AttenuateToSafeFloor,
        safe_loop_gain_ceiling_db: -12.0,
        attenuate_floor_db: -48.0,
        disable_hardware_direct_monitor_on_record_arm: true,
    };
    let atten = evaluate_monitor_protection(&nodes, &edges, &[], &atten_pol);
    assert!(atten.is_ok());
    if let Ok(p) = atten {
        assert!(p.howling_prevented && p.remaining_active_howling_cycles == 0);
        assert!(p.actions.iter().any(|a| a.kind == AK::AttenuateMonitorEdge));
    }
}

#[test]
fn channel_mapping_matrix_presets_and_overload_rejection() {
    if let Ok(s) = validate_channel_mapping_matrix(&ChannelMappingMatrix::stereo_to_mono("s2m")) {
        assert_eq!((s.input_channels, s.output_channels), (2, 1));
        assert!(s.unmapped_inputs.is_empty() && s.unmapped_outputs.is_empty());
    } else {
        assert!(false);
    }
    if let Ok(s) =
        validate_channel_mapping_matrix(&ChannelMappingMatrix::surround51_to_stereo_itu("itu51"))
    {
        assert_eq!(s.unmapped_inputs, vec![3]);
    } else {
        assert!(false);
    }
    let hot = ChannelMappingMatrix {
        id: "overload".into(),
        input_layout: ChannelLayoutSpec::Stereo,
        output_layout: ChannelLayoutSpec::Mono,
        downmix_policy: DownmixPolicy::UnitySum,
        max_output_gain_linear: 1.0,
        crosspoints: vec![
            MatrixCrosspoint {
                input_channel: 0,
                output_channel: 0,
                gain_db: 0.0,
                phase_invert: false,
            },
            MatrixCrosspoint {
                input_channel: 1,
                output_channel: 0,
                gain_db: 0.0,
                phase_invert: false,
            },
        ],
    };
    let err = validate_channel_mapping_matrix(&hot);
    assert!(matches!(
        err,
        Err(LoopbackRoutingError::MatrixOutputOverload(_, _, _))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("削波上限"));
    }
}

#[test]
fn multi_app_capture_isolation_and_shared_submix_allocation() {
    let p_spec = pool("vbus_cap", SB::CoreAudioProcessTap, 16, false, 2);
    let reqs = vec![
        req("daw_self", 1001, 2, IM::ExcludeFromSystemMix, 100, true),
        req("chrome", 2001, 2, IM::ExclusiveChannelBlock, 90, true),
        req("discord", 2002, 2, IM::ExclusiveChannelBlock, 80, false),
        req(
            "game_a",
            3001,
            2,
            IM::SharedSubmixGroup("games".into()),
            50,
            false,
        ),
        req(
            "game_b",
            3002,
            2,
            IM::SharedSubmixGroup("games".into()),
            40,
            false,
        ),
    ];
    let res = allocate_app_capture_channels(&p_spec, &reqs);
    assert!(res.is_ok());
    if let Ok(p) = res {
        assert!(p.zero_crosstalk_verified && p.used_channels == 8 && p.remaining_channels == 8);
        assert_eq!(p.excluded_pids_from_system_mix, vec![1001, 2001]);
        let ga = p.allocations.iter().find(|a| a.app_id == "game_a");
        let gb = p.allocations.iter().find(|a| a.app_id == "game_b");
        if let (Some(a), Some(b)) = (ga, gb) {
            assert_eq!(a.start_channel, b.start_channel);
            assert!(!a.isolated_from_crosstalk);
        } else {
            assert!(ga.is_some() && gb.is_some());
        }
    }
}

#[test]
fn app_capture_quota_exhaustion_and_reclaim_behavior() {
    let p_strict = pool("vbus_sm", SB::WasapiProcessLoopback, 6, false, 2);
    let reqs = vec![
        req("a1", 11, 2, IM::ExclusiveChannelBlock, 90, false),
        req("a2", 12, 2, IM::ExclusiveChannelBlock, 80, false),
        req("a3", 13, 2, IM::ExclusiveChannelBlock, 70, false),
    ];
    let err = allocate_app_capture_channels(&p_strict, &reqs);
    assert!(matches!(
        err,
        Err(LoopbackRoutingError::ChannelPoolExhausted(_, _, _))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("通道配额不足"));
    }
    let p_rec = pool("vbus_sm", SB::WasapiProcessLoopback, 6, true, 2);
    let ok = allocate_app_capture_channels(&p_rec, &reqs);
    assert!(ok.is_ok());
    if let Ok(p) = ok {
        assert_eq!(p.reclaimed_app_ids, vec!["a2".to_string()]);
        assert!(p.zero_crosstalk_verified);
    }
}

#[test]
fn async_sample_rate_bridge_pdc_and_underrun_guard() {
    let doms = domains();
    let bridges = vec![
        br(
            "b_same",
            "master_48k",
            "master_48k",
            QP::BalancedPolyphase,
            256,
        ),
        br(
            "b_async",
            "sys_44k1",
            "master_48k",
            QP::BalancedPolyphase,
            512,
        ),
    ];
    let res = evaluate_async_rate_bridges("master_48k", &doms, &bridges, 25.0);
    assert!(res.is_ok());
    if let Ok(c) = res {
        assert!(
            c.within_budget
                && c.bridge_reports[0].asrc_bypassed
                && !c.bridge_reports[1].asrc_bypassed
        );
        assert!(
            c.total_pdc_samples > 200 && (0.0..1.0).contains(&c.total_fractional_residual_samples)
        );
    }
    let tiny = vec![br(
        "b_tiny",
        "sys_44k1",
        "master_48k",
        QP::MasteringSinc,
        64,
    )];
    let err = evaluate_async_rate_bridges("master_48k", &doms, &tiny, 25.0);
    assert!(matches!(
        err,
        Err(LoopbackRoutingError::AsyncRingBufferUnderrunRisk(_, _, _))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("欠载风险"));
    }
}

#[test]
fn full_spec_audit_is_deterministic_and_surfaces_diagnostics() {
    let spec = LoopbackRoutingSpec {
        spec_id: "w93_prod_audit".into(),
        master_clock_domain_id: "master_48k".into(),
        max_end_to_end_latency_budget_ms: 20.0,
        nodes: vec![
            nd("app_cap", NK::SystemAppCapture),
            nd("lb_1", NK::VirtualLoopbackBus),
            nd("trk_1", NK::DawTrack),
            nd("mon_1", NK::MonitorBus),
        ],
        edges: vec![
            ed("e_cap", "app_cap", "lb_1", EK::LoopbackTap, 0.0),
            ed("e_rec", "lb_1", "trk_1", EK::DirectSend, 0.0),
            ed("e_mon", "trk_1", "mon_1", EK::MonitorFeed, 0.0),
            ed("e_ret", "mon_1", "lb_1", EK::SystemMixReturn, -1.5),
        ],
        track_monitors: vec![TrackMonitorState {
            track_node_id: "trk_1".into(),
            record_armed: true,
            software_monitor_enabled: true,
            hardware_direct_monitor_enabled: true,
            monitor_gain_db: 0.0,
        }],
        monitor_policy: AutoMonitorProtectionPolicy::default(),
        matrices: vec![
            ChannelMappingMatrix::identity("id_st", ChannelLayoutSpec::Stereo),
            ChannelMappingMatrix::mono_to_stereo_dual("m2s"),
            ChannelMappingMatrix::surround51_to_stereo_itu("itu51"),
        ],
        channel_pool: pool("vbus_main", SB::PipeWireNodeIsolate, 16, true, 4),
        app_requests: vec![
            req("daw_host", 500, 2, IM::ExcludeFromSystemMix, 100, true),
            req("browser", 501, 2, IM::ExclusiveChannelBlock, 90, true),
            req("voip", 502, 2, IM::ExclusiveChannelBlock, 85, false),
        ],
        clock_domains: domains(),
        rate_bridges: vec![
            br(
                "b_same",
                "master_48k",
                "master_48k",
                QP::ZeroLatencyLinear,
                256,
            ),
            br(
                "b_441_to_48",
                "sys_44k1",
                "master_48k",
                QP::BalancedPolyphase,
                512,
            ),
        ],
    };
    let (r1, r2) = (
        evaluate_loopback_routing_spec(&spec),
        evaluate_loopback_routing_spec(&spec),
    );
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(a.audit_fingerprint, b.audit_fingerprint);
        assert!(
            a.monitor_plan.howling_prevented
                && a.allocation_plan.zero_crosstalk_verified
                && a.latency_contract.within_budget
        );
        assert!(
            a.diagnostics
                .iter()
                .any(|d| d.code == "LOOPBACK_CYCLE_MITIGATED")
        );
        assert!(
            a.diagnostics
                .iter()
                .any(|d| d.code == "MATRIX_UNMAPPED_CHANNELS")
        );
        assert!(
            a.diagnostics
                .iter()
                .any(|d| d.code == "ASRC_SAME_DOMAIN_BYPASS")
        );
    }
}
