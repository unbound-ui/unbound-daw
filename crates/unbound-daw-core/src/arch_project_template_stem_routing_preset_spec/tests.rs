use std::collections::BTreeMap;

use super::{
    BusId, BusNameConflictPolicy, BusResolution, ChannelLayout, DanglingEdgeReason, ExistingBus,
    ExistingTrack, HardwareFallbackPolicy, HardwareFallbackReason, HardwarePortId,
    HardwarePortSpec, InstantiationOptions, ProjectNodeRef, ProjectRoutingSnapshot,
    ProjectTemplateStemPreset, ResolvedOutputTarget, RoutingEdgeKind, SidechainTapPoint, StemRole,
    TemplateInstantiationError, TemplateNodeId, TemplateOutputTarget, TemplateSendEdgeSpec,
    TemplateSidechainEdgeSpec, TemplateStemBusSpec, TemplateTrackSpec, TrackId,
    TrackNameConflictPolicy, TrackNameResolution, apply_instantiation_to_snapshot,
    instantiate_stem_routing_preset,
};

fn build_base_snapshot() -> ProjectRoutingSnapshot {
    let master_id = BusId(1);
    let drums_bus_id = BusId(10);
    let vocal_bus_id = BusId(11);
    let hw_main = HardwarePortId("Main Out 1-2".to_string());
    let hw_cue = HardwarePortId("Cue Out 3-4".to_string());

    let mut buses = BTreeMap::new();
    buses.insert(
        master_id,
        ExistingBus {
            id: master_id,
            name: "Master".to_string(),
            layout: ChannelLayout::Stereo,
            is_master: true,
            output: ResolvedOutputTarget::HardwarePort(hw_main.clone()),
        },
    );
    buses.insert(
        drums_bus_id,
        ExistingBus {
            id: drums_bus_id,
            name: "Drums".to_string(),
            layout: ChannelLayout::Stereo,
            is_master: false,
            output: ResolvedOutputTarget::MasterBus(master_id),
        },
    );
    buses.insert(
        vocal_bus_id,
        ExistingBus {
            id: vocal_bus_id,
            name: "Vocals".to_string(),
            layout: ChannelLayout::Mono,
            is_master: false,
            output: ResolvedOutputTarget::MasterBus(master_id),
        },
    );

    let mut tracks = BTreeMap::new();
    tracks.insert(
        TrackId(5),
        ExistingTrack {
            id: TrackId(5),
            name: "Kick".to_string(),
            layout: ChannelLayout::Mono,
            output: ResolvedOutputTarget::Bus(drums_bus_id),
        },
    );

    let mut hardware_ports = BTreeMap::new();
    hardware_ports.insert(
        hw_main.clone(),
        HardwarePortSpec {
            id: hw_main,
            layout: ChannelLayout::Stereo,
            online: true,
        },
    );
    hardware_ports.insert(
        hw_cue.clone(),
        HardwarePortSpec {
            id: hw_cue,
            layout: ChannelLayout::Stereo,
            online: false,
        },
    );

    ProjectRoutingSnapshot {
        master_bus_id: master_id,
        tracks,
        buses,
        hardware_ports,
        sends: Vec::new(),
        sidechains: Vec::new(),
        next_track_id_hint: 1,
        next_bus_id_hint: 1,
    }
}

#[test]
fn deterministic_id_remapping_independent_of_input_order() -> Result<(), String> {
    let snapshot = build_base_snapshot();
    let options = InstantiationOptions {
        bus_conflict_policy: BusNameConflictPolicy::AlwaysSuffix,
        track_conflict_policy: TrackNameConflictPolicy::AutoSuffix,
        ..InstantiationOptions::default()
    };

    let preset_a = ProjectTemplateStemPreset {
        preset_id: "stem-mix-v1".to_string(),
        preset_name: "标准分干混音模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(200),
                name: "FX Return".to_string(),
                role: StemRole::Fx,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(100),
                name: "Bass Stem".to_string(),
                role: StemRole::Bass,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
        ],
        tracks: vec![
            TemplateTrackSpec {
                template_id: TemplateNodeId(302),
                name: "Sub Bass".to_string(),
                layout: ChannelLayout::Mono,
                output: TemplateOutputTarget::TemplateBus(TemplateNodeId(100)),
            },
            TemplateTrackSpec {
                template_id: TemplateNodeId(301),
                name: "Kick".to_string(),
                layout: ChannelLayout::Mono,
                output: TemplateOutputTarget::TemplateBus(TemplateNodeId(100)),
            },
        ],
        sends: vec![TemplateSendEdgeSpec {
            edge_id: "send-1".to_string(),
            source_template_id: TemplateNodeId(301),
            target_bus_template_id: TemplateNodeId(200),
            gain_db: -6.0,
            pre_fader: false,
            enabled: true,
        }],
        sidechains: vec![TemplateSidechainEdgeSpec {
            edge_id: "sc-1".to_string(),
            consumer_template_id: TemplateNodeId(302),
            source_template_id: TemplateNodeId(301),
            tap_point: SidechainTapPoint::PostFader,
            bus_slot_index: 0,
        }],
    };

    let mut preset_b = preset_a.clone();
    preset_b.stem_buses.reverse();
    preset_b.tracks.reverse();

    let plan_a = instantiate_stem_routing_preset(&snapshot, &preset_a, &options)
        .map_err(|e| e.to_string())?;
    let plan_b = instantiate_stem_routing_preset(&snapshot, &preset_b, &options)
        .map_err(|e| e.to_string())?;

    assert_eq!(plan_a, plan_b);
    assert_eq!(
        plan_a.bus_id_map.get(&TemplateNodeId(100)),
        Some(&BusId(12))
    );
    assert_eq!(
        plan_a.bus_id_map.get(&TemplateNodeId(200)),
        Some(&BusId(13))
    );
    assert_eq!(
        plan_a.track_id_map.get(&TemplateNodeId(301)),
        Some(&TrackId(6))
    );
    assert_eq!(
        plan_a.track_id_map.get(&TemplateNodeId(302)),
        Some(&TrackId(7))
    );
    assert_eq!(
        plan_a.active_sends[0].source,
        ProjectNodeRef::Track(TrackId(6))
    );
    assert_eq!(
        plan_a.active_sidechains[0].consumer,
        ProjectNodeRef::Track(TrackId(7))
    );
    assert_eq!(
        plan_a.track_resolutions.get(&TemplateNodeId(301)),
        Some(&TrackNameResolution::Suffixed {
            template_id: TemplateNodeId(301),
            assigned_track_id: TrackId(6),
            original_name: "Kick".to_string(),
            resolved_name: "Kick (2)".to_string(),
            suffix_index: 2,
        })
    );
    Ok(())
}

#[test]
fn bus_name_conflict_reuse_and_channel_mismatch_fallback() -> Result<(), String> {
    let snapshot = build_base_snapshot();
    let preset = ProjectTemplateStemPreset {
        preset_id: "stem-reuse".to_string(),
        preset_name: "分干复用模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(10),
                name: "  drums ".to_string(),
                role: StemRole::Drums,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(11),
                name: "Vocals".to_string(),
                role: StemRole::Vocals,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
        ],
        tracks: vec![TemplateTrackSpec {
            template_id: TemplateNodeId(20),
            name: "Snare".to_string(),
            layout: ChannelLayout::Mono,
            output: TemplateOutputTarget::TemplateBus(TemplateNodeId(10)),
        }],
        sends: Vec::new(),
        sidechains: Vec::new(),
    };

    let options = InstantiationOptions::default();
    let plan =
        instantiate_stem_routing_preset(&snapshot, &preset, &options).map_err(|e| e.to_string())?;

    assert_eq!(plan.bus_id_map.get(&TemplateNodeId(10)), Some(&BusId(10)));
    assert_eq!(
        plan.bus_resolutions.get(&TemplateNodeId(10)),
        Some(&BusResolution::ReusedExisting {
            template_id: TemplateNodeId(10),
            existing_bus_id: BusId(10),
            bus_name: "Drums".to_string(),
        })
    );
    assert_eq!(plan.reused_bus_route_skips.len(), 1);
    assert_eq!(
        plan.bus_resolutions.get(&TemplateNodeId(11)),
        Some(&BusResolution::CreatedWithSuffix {
            template_id: TemplateNodeId(11),
            assigned_bus_id: BusId(12),
            original_name: "Vocals".to_string(),
            resolved_name: "Vocals (2)".to_string(),
            suffix_index: 2,
        })
    );
    assert_eq!(plan.instantiated_tracks.len(), 1);
    assert_eq!(
        plan.instantiated_tracks[0].output,
        ResolvedOutputTarget::Bus(BusId(10))
    );

    let strict_options = InstantiationOptions {
        bus_conflict_policy: BusNameConflictPolicy::ReuseExistingStrict,
        ..InstantiationOptions::default()
    };
    let strict_err = instantiate_stem_routing_preset(&snapshot, &preset, &strict_options);
    assert_eq!(
        strict_err,
        Err(TemplateInstantiationError::BusReuseChannelMismatch {
            template_id: TemplateNodeId(11),
            bus_name: "Vocals".to_string(),
            existing_layout: ChannelLayout::Mono,
            template_layout: ChannelLayout::Stereo,
        })
    );
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("严格复用失败"));
    }
    Ok(())
}

#[test]
fn bus_name_conflict_suffix_chain_and_master_collision() -> Result<(), String> {
    let mut snapshot = build_base_snapshot();
    snapshot.buses.insert(
        BusId(12),
        ExistingBus {
            id: BusId(12),
            name: "Drums (2)".to_string(),
            layout: ChannelLayout::Stereo,
            is_master: false,
            output: ResolvedOutputTarget::MasterBus(BusId(1)),
        },
    );

    let preset = ProjectTemplateStemPreset {
        preset_id: "suffix-chain".to_string(),
        preset_name: "后缀递进测试模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(1),
                name: "Drums".to_string(),
                role: StemRole::Drums,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(2),
                name: "Master".to_string(),
                role: StemRole::Custom,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
        ],
        tracks: Vec::new(),
        sends: Vec::new(),
        sidechains: Vec::new(),
    };

    let options = InstantiationOptions {
        bus_conflict_policy: BusNameConflictPolicy::AlwaysSuffix,
        ..InstantiationOptions::default()
    };
    let plan =
        instantiate_stem_routing_preset(&snapshot, &preset, &options).map_err(|e| e.to_string())?;

    assert_eq!(
        plan.bus_resolutions.get(&TemplateNodeId(1)),
        Some(&BusResolution::CreatedWithSuffix {
            template_id: TemplateNodeId(1),
            assigned_bus_id: BusId(13),
            original_name: "Drums".to_string(),
            resolved_name: "Drums (3)".to_string(),
            suffix_index: 3,
        })
    );
    assert_eq!(
        plan.bus_resolutions.get(&TemplateNodeId(2)),
        Some(&BusResolution::CreatedWithSuffix {
            template_id: TemplateNodeId(2),
            assigned_bus_id: BusId(14),
            original_name: "Master".to_string(),
            resolved_name: "Master (2)".to_string(),
            suffix_index: 2,
        })
    );

    let strict_options = InstantiationOptions {
        bus_conflict_policy: BusNameConflictPolicy::ReuseExistingStrict,
        ..InstantiationOptions::default()
    };
    let err = instantiate_stem_routing_preset(&snapshot, &preset, &strict_options);
    assert_eq!(
        err,
        Err(TemplateInstantiationError::BusReuseConflictsWithMaster {
            template_id: TemplateNodeId(2),
            bus_name: "Master".to_string(),
            master_bus_id: BusId(1),
        })
    );
    Ok(())
}

#[test]
fn missing_offline_and_narrow_hardware_ports_fallback_to_master() -> Result<(), String> {
    let snapshot = build_base_snapshot();
    let preset = ProjectTemplateStemPreset {
        preset_id: "hw-fallback".to_string(),
        preset_name: "外部硬件回退测试模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(1),
                name: "ADAT Stem".to_string(),
                role: StemRole::Music,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::HardwarePort(HardwarePortId("ADAT 7-8".to_string())),
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(2),
                name: "Cue Stem".to_string(),
                role: StemRole::Ambience,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::HardwarePort(HardwarePortId(
                    "Cue Out 3-4".to_string(),
                )),
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(3),
                name: "Surround Stem".to_string(),
                role: StemRole::Dialogue,
                layout: ChannelLayout::Surround51,
                output: TemplateOutputTarget::HardwarePort(HardwarePortId(
                    "Main Out 1-2".to_string(),
                )),
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(4),
                name: "Main Direct Stem".to_string(),
                role: StemRole::Fx,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::HardwarePort(HardwarePortId(
                    "Main Out 1-2".to_string(),
                )),
            },
        ],
        tracks: Vec::new(),
        sends: Vec::new(),
        sidechains: Vec::new(),
    };

    let plan =
        instantiate_stem_routing_preset(&snapshot, &preset, &InstantiationOptions::default())
            .map_err(|e| e.to_string())?;

    assert_eq!(plan.hardware_fallbacks.len(), 3);
    assert_eq!(
        plan.hardware_fallbacks[0].reason,
        HardwareFallbackReason::PortNotFound
    );
    assert_eq!(
        plan.hardware_fallbacks[1].reason,
        HardwareFallbackReason::PortOffline
    );
    assert_eq!(
        plan.hardware_fallbacks[2].reason,
        HardwareFallbackReason::ChannelLayoutMismatch
    );
    assert_eq!(
        plan.instantiated_buses[0].output,
        ResolvedOutputTarget::MasterBus(BusId(1))
    );
    assert_eq!(
        plan.instantiated_buses[3].output,
        ResolvedOutputTarget::HardwarePort(HardwarePortId("Main Out 1-2".to_string()))
    );

    let strict_options = InstantiationOptions {
        hardware_fallback_policy: HardwareFallbackPolicy::StrictError,
        ..InstantiationOptions::default()
    };
    let strict_res = instantiate_stem_routing_preset(&snapshot, &preset, &strict_options);
    assert_eq!(
        strict_res,
        Err(TemplateInstantiationError::StrictHardwarePortUnavailable {
            template_id: TemplateNodeId(1),
            port_id: HardwarePortId("ADAT 7-8".to_string()),
            reason: HardwareFallbackReason::PortNotFound,
        })
    );
    Ok(())
}

#[test]
fn dangling_send_and_sidechain_edges_are_cleaned_and_audited() -> Result<(), String> {
    let snapshot = build_base_snapshot();
    let preset = ProjectTemplateStemPreset {
        preset_id: "dangling-audit".to_string(),
        preset_name: "悬空边清理审计模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(10),
                name: "SubGroup A".to_string(),
                role: StemRole::Music,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::TemplateBus(TemplateNodeId(11)),
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(11),
                name: "SubGroup B".to_string(),
                role: StemRole::Fx,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::ProjectMaster,
            },
        ],
        tracks: vec![TemplateTrackSpec {
            template_id: TemplateNodeId(20),
            name: "Synth".to_string(),
            layout: ChannelLayout::Stereo,
            output: TemplateOutputTarget::TemplateBus(TemplateNodeId(10)),
        }],
        sends: vec![
            TemplateSendEdgeSpec {
                edge_id: "s1-missing-src".to_string(),
                source_template_id: TemplateNodeId(999),
                target_bus_template_id: TemplateNodeId(11),
                gain_db: -3.0,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s2-missing-dst".to_string(),
                source_template_id: TemplateNodeId(20),
                target_bus_template_id: TemplateNodeId(888),
                gain_db: -3.0,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s3-target-is-track".to_string(),
                source_template_id: TemplateNodeId(10),
                target_bus_template_id: TemplateNodeId(20),
                gain_db: -6.0,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s4-self-loop".to_string(),
                source_template_id: TemplateNodeId(10),
                target_bus_template_id: TemplateNodeId(10),
                gain_db: 0.0,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s5-feedback-cycle".to_string(),
                source_template_id: TemplateNodeId(11),
                target_bus_template_id: TemplateNodeId(10),
                gain_db: -12.0,
                pre_fader: true,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s6-bad-gain".to_string(),
                source_template_id: TemplateNodeId(20),
                target_bus_template_id: TemplateNodeId(11),
                gain_db: f64::NAN,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s7-valid-a".to_string(),
                source_template_id: TemplateNodeId(20),
                target_bus_template_id: TemplateNodeId(11),
                gain_db: -4.5,
                pre_fader: false,
                enabled: true,
            },
            TemplateSendEdgeSpec {
                edge_id: "s8-duplicate".to_string(),
                source_template_id: TemplateNodeId(20),
                target_bus_template_id: TemplateNodeId(11),
                gain_db: -2.0,
                pre_fader: false,
                enabled: true,
            },
        ],
        sidechains: vec![
            TemplateSidechainEdgeSpec {
                edge_id: "sc1-missing-src".to_string(),
                consumer_template_id: TemplateNodeId(11),
                source_template_id: TemplateNodeId(777),
                tap_point: SidechainTapPoint::PostFader,
                bus_slot_index: 0,
            },
            TemplateSidechainEdgeSpec {
                edge_id: "sc2-missing-consumer".to_string(),
                consumer_template_id: TemplateNodeId(778),
                source_template_id: TemplateNodeId(20),
                tap_point: SidechainTapPoint::PreFader,
                bus_slot_index: 0,
            },
            TemplateSidechainEdgeSpec {
                edge_id: "sc3-self-loop".to_string(),
                consumer_template_id: TemplateNodeId(20),
                source_template_id: TemplateNodeId(20),
                tap_point: SidechainTapPoint::PostFx,
                bus_slot_index: 0,
            },
            TemplateSidechainEdgeSpec {
                edge_id: "sc4-feedback".to_string(),
                consumer_template_id: TemplateNodeId(20),
                source_template_id: TemplateNodeId(11),
                tap_point: SidechainTapPoint::PostFader,
                bus_slot_index: 1,
            },
            TemplateSidechainEdgeSpec {
                edge_id: "sc5-valid".to_string(),
                consumer_template_id: TemplateNodeId(11),
                source_template_id: TemplateNodeId(20),
                tap_point: SidechainTapPoint::PostFx,
                bus_slot_index: 0,
            },
            TemplateSidechainEdgeSpec {
                edge_id: "sc6-duplicate".to_string(),
                consumer_template_id: TemplateNodeId(11),
                source_template_id: TemplateNodeId(20),
                tap_point: SidechainTapPoint::PreFader,
                bus_slot_index: 0,
            },
        ],
    };

    let plan =
        instantiate_stem_routing_preset(&snapshot, &preset, &InstantiationOptions::default())
            .map_err(|e| e.to_string())?;

    assert_eq!(plan.active_sends.len(), 1);
    assert_eq!(plan.active_sends[0].edge_id, "s7-valid-a");
    assert_eq!(plan.active_sidechains.len(), 1);
    assert_eq!(plan.active_sidechains[0].edge_id, "sc5-valid");
    assert_eq!(plan.summary.cleaned_dangling_sends, 7);
    assert_eq!(plan.summary.cleaned_dangling_sidechains, 5);

    let send_reasons: Vec<DanglingEdgeReason> = plan
        .dangling_edge_audits
        .iter()
        .filter(|r| r.edge_kind == RoutingEdgeKind::Send)
        .map(|r| r.reason)
        .collect();
    assert_eq!(
        send_reasons,
        vec![
            DanglingEdgeReason::MissingSourceEndpoint,
            DanglingEdgeReason::MissingTargetEndpoint,
            DanglingEdgeReason::TargetIsNotBus,
            DanglingEdgeReason::SelfLoopAfterRemap,
            DanglingEdgeReason::FeedbackCyclePrevented,
            DanglingEdgeReason::InvalidGainValue,
            DanglingEdgeReason::DuplicateEdgeCollapsed,
        ]
    );

    let sc_reasons: Vec<DanglingEdgeReason> = plan
        .dangling_edge_audits
        .iter()
        .filter(|r| r.edge_kind == RoutingEdgeKind::Sidechain)
        .map(|r| r.reason)
        .collect();
    assert_eq!(
        sc_reasons,
        vec![
            DanglingEdgeReason::MissingSourceEndpoint,
            DanglingEdgeReason::MissingTargetEndpoint,
            DanglingEdgeReason::SelfLoopAfterRemap,
            DanglingEdgeReason::FeedbackCyclePrevented,
            DanglingEdgeReason::DuplicateEdgeCollapsed,
        ]
    );

    for record in &plan.dangling_edge_audits {
        assert!(!record.message.is_empty());
    }
    let summary_text = plan.render_zh_summary();
    assert!(summary_text.contains("清理悬空或非法发送边 7 条、侧链边 5 条"));
    Ok(())
}

#[test]
fn detects_template_bus_routing_cycle() {
    let snapshot = build_base_snapshot();
    let preset = ProjectTemplateStemPreset {
        preset_id: "cycle-preset".to_string(),
        preset_name: "循环拓扑模板".to_string(),
        stem_buses: vec![
            TemplateStemBusSpec {
                template_id: TemplateNodeId(1),
                name: "Bus A".to_string(),
                role: StemRole::Music,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::TemplateBus(TemplateNodeId(2)),
            },
            TemplateStemBusSpec {
                template_id: TemplateNodeId(2),
                name: "Bus B".to_string(),
                role: StemRole::Fx,
                layout: ChannelLayout::Stereo,
                output: TemplateOutputTarget::TemplateBus(TemplateNodeId(1)),
            },
        ],
        tracks: Vec::new(),
        sends: Vec::new(),
        sidechains: Vec::new(),
    };

    let result =
        instantiate_stem_routing_preset(&snapshot, &preset, &InstantiationOptions::default());
    assert_eq!(
        result,
        Err(TemplateInstantiationError::RoutingCycleDetected {
            cycle_nodes: vec![TemplateNodeId(1), TemplateNodeId(2), TemplateNodeId(1)],
        })
    );
    if let Err(err) = result {
        assert!(err.to_string().contains("循环路由"));
    }
}

#[test]
fn apply_plan_to_snapshot_and_reimport_succeeds() -> Result<(), String> {
    let snapshot = build_base_snapshot();
    let preset = ProjectTemplateStemPreset {
        preset_id: "apply-test".to_string(),
        preset_name: "工程应用测试模板".to_string(),
        stem_buses: vec![TemplateStemBusSpec {
            template_id: TemplateNodeId(1),
            name: "Strings".to_string(),
            role: StemRole::Music,
            layout: ChannelLayout::Stereo,
            output: TemplateOutputTarget::ProjectMaster,
        }],
        tracks: vec![TemplateTrackSpec {
            template_id: TemplateNodeId(2),
            name: "Violin".to_string(),
            layout: ChannelLayout::Stereo,
            output: TemplateOutputTarget::TemplateBus(TemplateNodeId(1)),
        }],
        sends: Vec::new(),
        sidechains: Vec::new(),
    };

    let first_plan =
        instantiate_stem_routing_preset(&snapshot, &preset, &InstantiationOptions::default())
            .map_err(|e| e.to_string())?;
    let merged =
        apply_instantiation_to_snapshot(&snapshot, &first_plan).map_err(|e| e.to_string())?;

    assert_eq!(merged.buses.len(), 4);
    assert_eq!(merged.tracks.len(), 2);
    assert_eq!(merged.next_bus_id_hint, 13);
    assert_eq!(merged.next_track_id_hint, 7);

    let second_plan =
        instantiate_stem_routing_preset(&merged, &preset, &InstantiationOptions::default())
            .map_err(|e| e.to_string())?;
    assert_eq!(second_plan.summary.reused_buses, 1);
    assert_eq!(second_plan.summary.created_buses, 0);
    assert_eq!(second_plan.summary.created_tracks, 1);
    assert_eq!(second_plan.summary.suffixed_tracks, 1);
    assert_eq!(
        second_plan.instantiated_tracks[0].output,
        ResolvedOutputTarget::Bus(BusId(12))
    );
    Ok(())
}
