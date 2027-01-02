use super::*;

fn make_audio_port(
    client: &str,
    port: &str,
    direction: PortDirection,
    physicality: PortPhysicality,
    sample_rate_hz: u32,
    channel_role: AudioChannelRole,
) -> PortDescriptor {
    PortDescriptor {
        id: PortEndpointId::new(client, port),
        pipewire_node_id: Some(100),
        pipewire_port_id: Some(1),
        backend: GraphBackend::PipeWire,
        direction,
        media_kind: PortMediaKind::Audio,
        physicality,
        format: PortFormat::Audio {
            sample_rate_hz,
            channel_role,
            bit_depth: 32,
            floating_point: true,
        },
        aliases: BTreeSet::new(),
        device_identity: None,
        is_terminal: physicality == PortPhysicality::Physical,
        latency_frames_min: 64,
        latency_frames_max: 128,
        online: true,
    }
}

fn make_midi_port(
    client: &str,
    port: &str,
    direction: PortDirection,
    physicality: PortPhysicality,
    protocol: MidiProtocol,
) -> PortDescriptor {
    PortDescriptor {
        id: PortEndpointId::new(client, port),
        pipewire_node_id: Some(200),
        pipewire_port_id: Some(2),
        backend: GraphBackend::PipeWireJackBridge,
        direction,
        media_kind: PortMediaKind::Midi,
        physicality,
        format: PortFormat::Midi {
            protocol,
            clock_sync_capable: true,
        },
        aliases: BTreeSet::new(),
        device_identity: None,
        is_terminal: physicality == PortPhysicality::Physical,
        latency_frames_min: 0,
        latency_frames_max: 32,
        online: true,
    }
}

fn must_pattern(pat: &str) -> WildcardPattern {
    match WildcardPattern::new(pat) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "测试通配符构建失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn endpoint_parse_and_port_metadata_validation() {
    let parsed = PortEndpointId::parse("unbound_daw:master_L");
    assert!(parsed.is_ok());
    if let Ok(ep) = parsed {
        assert_eq!(ep.client_name, "unbound_daw");
        assert_eq!(ep.port_name, "master_L");
        assert_eq!(ep.full_name(), "unbound_daw:master_L");
    }

    assert!(PortEndpointId::parse("invalid_without_colon").is_err());
    assert!(PortEndpointId::parse(":empty_client").is_err());
    assert!(PortEndpointId::parse("empty_port:").is_err());

    let mut bad_port = make_audio_port(
        "daw",
        "out_1",
        PortDirection::Output,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    bad_port.media_kind = PortMediaKind::Midi;
    assert!(matches!(
        bad_port.validate(),
        Err(PortGraphError::PortMetadataInconsistent { .. })
    ));

    let mut bad_rate = make_audio_port(
        "daw",
        "out_2",
        PortDirection::Output,
        PortPhysicality::Virtual,
        0,
        AudioChannelRole::FrontRight,
    );
    assert!(bad_rate.validate().is_err());
    bad_rate.format = PortFormat::Audio {
        sample_rate_hz: 48_000,
        channel_role: AudioChannelRole::FrontRight,
        bit_depth: 12,
        floating_point: false,
    };
    assert!(bad_rate.validate().is_err());

    let mut bad_latency = make_audio_port(
        "daw",
        "out_3",
        PortDirection::Output,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::Mono,
    );
    bad_latency.latency_frames_min = 256;
    bad_latency.latency_frames_max = 64;
    assert!(bad_latency.validate().is_err());
}

#[test]
fn wildcard_matching_and_specificity_ranking() {
    assert!(WildcardPattern::new("").is_err());

    let p_exact = must_pattern("alsa_output.usb-Focusrite-01");
    let p_qmark = must_pattern("alsa_output.usb-Focusrite-0?");
    let p_star = must_pattern("alsa_output.*Focusrite*");

    assert!(p_exact.matches("alsa_output.usb-Focusrite-01"));
    assert!(p_qmark.matches("alsa_output.usb-Focusrite-01"));
    assert!(p_qmark.matches("alsa_output.usb-Focusrite-02"));
    assert!(!p_qmark.matches("alsa_output.usb-Focusrite-100"));
    assert!(p_star.matches("alsa_output.usb-Focusrite-01"));
    assert!(!p_star.matches("alsa_input.usb-Focusrite-01"));

    assert!(p_exact.specificity_score() > p_qmark.specificity_score());
    assert!(p_qmark.specificity_score() > p_star.specificity_score());
    assert_eq!(p_star.as_str(), "alsa_output.*Focusrite*");
}

#[test]
fn autoconnect_priority_role_matching_and_exclusive_destination() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::PipeWire,
        HotplugRecoveryPolicy::studio_default(),
    );
    assert_eq!(engine.backend(), GraphBackend::PipeWire);

    assert!(
        engine
            .register_port(make_audio_port(
                "unbound_daw",
                "master_L",
                PortDirection::Output,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::FrontLeft,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "unbound_daw",
                "master_R",
                PortDirection::Output,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::FrontRight,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "aux_player",
                "out_L",
                PortDirection::Output,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::FrontLeft,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "system_dac",
                "playback_FL",
                PortDirection::Input,
                PortPhysicality::Physical,
                48_000,
                AudioChannelRole::FrontLeft,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "system_dac",
                "playback_FR",
                PortDirection::Input,
                PortPhysicality::Physical,
                48_000,
                AudioChannelRole::FrontRight,
            ))
            .is_ok()
    );

    let high_rule = AutoconnectRule {
        rule_id: "rule_daw_master_exclusive".to_string(),
        priority: 100,
        enabled: true,
        source_selector: PortSelector {
            client_pattern: must_pattern("unbound_daw"),
            port_pattern: must_pattern("master_*"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: Some(PortPhysicality::Virtual),
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        destination_selector: PortSelector {
            client_pattern: must_pattern("system_dac"),
            port_pattern: must_pattern("playback_*"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: Some(PortPhysicality::Physical),
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        require_same_channel_role: true,
        allow_sample_rate_resampling: false,
        allow_midi_protocol_bridge: false,
        allow_loopback_within_client: false,
        exclusive_destination: true,
        max_fanout_per_source: Some(1),
        max_fanin_per_destination: Some(1),
    };
    let low_rule = AutoconnectRule {
        rule_id: "rule_aux_fallback".to_string(),
        priority: 20,
        enabled: true,
        source_selector: PortSelector {
            client_pattern: must_pattern("aux_*"),
            port_pattern: must_pattern("out_*"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: None,
            required_role: Some(AudioChannelRole::FrontLeft),
            required_midi_protocol: None,
            alias_pattern: None,
        },
        destination_selector: PortSelector {
            client_pattern: must_pattern("system_dac"),
            port_pattern: must_pattern("playback_FL"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: None,
            required_role: Some(AudioChannelRole::FrontLeft),
            required_midi_protocol: None,
            alias_pattern: None,
        },
        require_same_channel_role: true,
        allow_sample_rate_resampling: false,
        allow_midi_protocol_bridge: false,
        allow_loopback_within_client: false,
        exclusive_destination: false,
        max_fanout_per_source: None,
        max_fanin_per_destination: None,
    };

    assert!(engine.upsert_rule(high_rule).is_ok());
    assert!(engine.upsert_rule(low_rule).is_ok());

    let plan = engine.plan_diff(1_000, false);
    assert!(!plan.is_empty_mutation());
    assert_eq!(plan.connects.len(), 2);
    assert_eq!(plan.disconnects.len(), 0);
    assert_eq!(plan.diagnostics.len(), 1);
    assert!(matches!(
        plan.diagnostics[0].violation,
        GuardViolationKind::DestinationExclusiveOccupied { .. }
    ));
    assert!(plan.summary_zh().contains("新建 2 条"));

    let applied = engine.apply_diff_plan(&plan);
    assert!(matches!(applied, Ok(2)));
    assert_eq!(engine.active_links().len(), 2);
    assert!(engine.active_links().contains(&PortLink::new(
        PortEndpointId::new("unbound_daw", "master_L"),
        PortEndpointId::new("system_dac", "playback_FL"),
    )));
    assert!(engine.active_links().contains(&PortLink::new(
        PortEndpointId::new("unbound_daw", "master_R"),
        PortEndpointId::new("system_dac", "playback_FR"),
    )));

    let stale_apply = engine.apply_diff_plan(&plan);
    assert!(matches!(
        stale_apply,
        Err(PortGraphError::DiffPlanRevisionMismatch { .. })
    ));
}

#[test]
fn hotplug_orphan_semantic_recovery_across_renamed_usb_node() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::PipeWire,
        HotplugRecoveryPolicy::studio_default(),
    );

    let daw_out = make_audio_port(
        "unbound_daw",
        "out_FL",
        PortDirection::Output,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    let mut usb_in_v1 = make_audio_port(
        "alsa_output.usb-Focusrite-01",
        "playback_FL",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    usb_in_v1.device_identity = Some(DeviceIdentity {
        hardware_id: "usb:1235:8211".to_string(),
        device_serial: Some("SN-SCARLETT-9001".to_string()),
        alsa_card_name: Some("Scarlett2i2".to_string()),
        bus_path: Some("pci-0000:00:14.0-usb-0:2:1.0".to_string()),
    });
    usb_in_v1.aliases.insert("Scarlett_Main_L".to_string());

    assert!(engine.register_port(daw_out).is_ok());
    assert!(engine.register_port(usb_in_v1.clone()).is_ok());
    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("unbound_daw", "out_FL"),
                usb_in_v1.id.clone(),
            ))
            .is_ok()
    );

    let orphans = engine.remove_port(&usb_in_v1.id, 10_000);
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].missing_side, OrphanedSide::DestinationMissing);
    assert_eq!(engine.active_links().len(), 0);
    assert_eq!(engine.orphaned_links().len(), 1);

    let mut usb_in_v2 = make_audio_port(
        "alsa_output.usb-Focusrite-02",
        "playback_FL",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    usb_in_v2.device_identity = Some(DeviceIdentity {
        hardware_id: "usb:1235:8211".to_string(),
        device_serial: Some("SN-SCARLETT-9001".to_string()),
        alsa_card_name: Some("Scarlett2i2".to_string()),
        bus_path: Some("pci-0000:00:14.0-usb-0:4:1.0".to_string()),
    });
    assert!(engine.register_port(usb_in_v2.clone()).is_ok());

    let plan = engine.plan_diff(15_000, false);
    assert_eq!(plan.connects.len(), 1);
    match &plan.connects[0] {
        LinkDiffAction::Connect {
            link,
            reason,
            reason_zh,
        } => {
            assert_eq!(link.source, PortEndpointId::new("unbound_daw", "out_FL"));
            assert_eq!(link.destination, usb_in_v2.id);
            assert!(matches!(
                reason,
                DiffReason::HotplugSemanticRecovery {
                    tier: RecoveryMatchTier::DeviceSerialAndRole,
                    ..
                }
            ));
            assert!(reason_zh.contains("硬件序列号与声道语义匹配"));
        }
        other => {
            assert!(false, "预期为新建连接动作，实际为 {:?}", other);
        }
    }
    assert!(matches!(engine.apply_diff_plan(&plan), Ok(1)));
    assert_eq!(engine.orphaned_links().len(), 0);
}

#[test]
fn hotplug_orphan_expiration_and_offline_toggle() {
    let mut policy = HotplugRecoveryPolicy::studio_default();
    policy.max_orphan_ttl_ms = 5_000;
    let mut engine = PortGraphAutoconnectEngine::new(GraphBackend::Jack, policy);

    let p_out = make_audio_port(
        "synth",
        "out_1",
        PortDirection::Output,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::Mono,
    );
    let p_in = make_audio_port(
        "mixer",
        "in_1",
        PortDirection::Input,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::Mono,
    );
    assert!(engine.register_port(p_out.clone()).is_ok());
    assert!(engine.register_port(p_in.clone()).is_ok());
    assert!(
        engine
            .add_active_link(PortLink::new(p_out.id.clone(), p_in.id.clone()))
            .is_ok()
    );

    let offline_orphans = engine.set_port_online(&p_out.id, false, 1_000);
    assert!(matches!(offline_orphans, Ok(ref list) if list.len() == 1));
    assert_eq!(engine.orphaned_links().len(), 1);

    let outcome = engine.reconcile_hotplug(7_000);
    assert_eq!(outcome.expired_orphans.len(), 1);
    assert_eq!(outcome.recovered_links.len(), 0);
    assert_eq!(engine.orphaned_links().len(), 0);
    assert!(
        engine
            .set_port_online(&PortEndpointId::new("missing", "p"), true, 8_000)
            .is_err()
    );
}

#[test]
fn cycle_detection_and_format_mismatch_safety_guards() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::Jack,
        HotplugRecoveryPolicy::studio_default(),
    );

    for client in ["node_a", "node_b", "node_c"] {
        assert!(
            engine
                .register_port(make_audio_port(
                    client,
                    "in_L",
                    PortDirection::Input,
                    PortPhysicality::Virtual,
                    48_000,
                    AudioChannelRole::FrontLeft,
                ))
                .is_ok()
        );
        assert!(
            engine
                .register_port(make_audio_port(
                    client,
                    "out_L",
                    PortDirection::Output,
                    PortPhysicality::Virtual,
                    48_000,
                    AudioChannelRole::FrontLeft,
                ))
                .is_ok()
        );
    }

    assert!(
        engine
            .register_port(make_audio_port(
                "rate_96k",
                "in_L",
                PortDirection::Input,
                PortPhysicality::Virtual,
                96_000,
                AudioChannelRole::FrontLeft,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "role_right",
                "in_R",
                PortDirection::Input,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::FrontRight,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_midi_port(
                "midi_ctrl",
                "out_1",
                PortDirection::Output,
                PortPhysicality::Physical,
                MidiProtocol::Midi1Legacy,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_midi_port(
                "midi_synth",
                "in_2",
                PortDirection::Input,
                PortPhysicality::Virtual,
                MidiProtocol::Midi2Ump,
            ))
            .is_ok()
    );

    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("node_a", "out_L"),
                PortEndpointId::new("node_b", "in_L"),
            ))
            .is_ok()
    );
    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("node_b", "out_L"),
                PortEndpointId::new("node_c", "in_L"),
            ))
            .is_ok()
    );

    let cycle_attempt = engine.add_active_link(PortLink::new(
        PortEndpointId::new("node_c", "out_L"),
        PortEndpointId::new("node_a", "in_L"),
    ));
    match cycle_attempt {
        Err(PortGraphError::LinkRejected { diagnostic }) => {
            assert!(matches!(
                diagnostic.violation,
                GuardViolationKind::GraphCycleDetected { .. }
            ));
            assert!(diagnostic.message_zh.contains("反馈环路"));
        }
        other => {
            assert!(false, "预期拦截环路，实际为 {:?}", other);
        }
    }

    let same_client = engine.add_active_link(PortLink::new(
        PortEndpointId::new("node_a", "out_L"),
        PortEndpointId::new("node_a", "in_L"),
    ));
    assert!(matches!(
        same_client,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::SameClientLoopbackBlocked { .. })
    ));

    let rate_mismatch = engine.add_active_link(PortLink::new(
        PortEndpointId::new("node_a", "out_L"),
        PortEndpointId::new("rate_96k", "in_L"),
    ));
    assert!(matches!(
        rate_mismatch,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::SampleRateMismatch { .. })
    ));

    let role_conflict = engine.add_active_link(PortLink::new(
        PortEndpointId::new("node_a", "out_L"),
        PortEndpointId::new("role_right", "in_R"),
    ));
    assert!(matches!(
        role_conflict,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::ChannelRoleConflict { .. })
    ));

    let media_mismatch = engine.add_active_link(PortLink::new(
        PortEndpointId::new("midi_ctrl", "out_1"),
        PortEndpointId::new("node_a", "in_L"),
    ));
    assert!(matches!(
        media_mismatch,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::MediaKindMismatch { .. })
    ));

    let midi_mismatch = engine.add_active_link(PortLink::new(
        PortEndpointId::new("midi_ctrl", "out_1"),
        PortEndpointId::new("midi_synth", "in_2"),
    ));
    assert!(matches!(
        midi_mismatch,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::MidiProtocolMismatch { .. })
    ));

    let dir_mismatch = engine.add_active_link(PortLink::new(
        PortEndpointId::new("node_a", "in_L"),
        PortEndpointId::new("node_b", "out_L"),
    ));
    assert!(matches!(
        dir_mismatch,
        Err(PortGraphError::LinkRejected { ref diagnostic })
            if matches!(diagnostic.violation, GuardViolationKind::DirectionMismatch { .. })
    ));
}

#[test]
fn manual_pin_preservation_and_prune_unmanaged_diff_plan() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::PipeWireJackBridge,
        HotplugRecoveryPolicy::studio_default(),
    );

    assert!(
        engine
            .register_port(make_midi_port(
                "kb_controller",
                "midi_out",
                PortDirection::Output,
                PortPhysicality::Physical,
                MidiProtocol::Midi1Legacy,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_midi_port(
                "daw_midi",
                "midi_in_1",
                PortDirection::Input,
                PortPhysicality::Virtual,
                MidiProtocol::Midi1Ump,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_midi_port(
                "daw_midi",
                "midi_in_2",
                PortDirection::Input,
                PortPhysicality::Virtual,
                MidiProtocol::Midi1Legacy,
            ))
            .is_ok()
    );

    let pinned_link = PortLink::new(
        PortEndpointId::new("kb_controller", "midi_out"),
        PortEndpointId::new("daw_midi", "midi_in_2"),
    );
    assert!(engine.pin_manual_link(pinned_link.clone()).is_ok());

    let bridge_rule = AutoconnectRule {
        rule_id: "midi_bridge_ump".to_string(),
        priority: 50,
        enabled: true,
        source_selector: PortSelector {
            client_pattern: must_pattern("kb_*"),
            port_pattern: must_pattern("midi_out"),
            media_kind: Some(PortMediaKind::Midi),
            physicality: Some(PortPhysicality::Physical),
            required_role: None,
            required_midi_protocol: Some(MidiProtocol::Midi1Legacy),
            alias_pattern: None,
        },
        destination_selector: PortSelector {
            client_pattern: must_pattern("daw_midi"),
            port_pattern: must_pattern("midi_in_1"),
            media_kind: Some(PortMediaKind::Midi),
            physicality: Some(PortPhysicality::Virtual),
            required_role: None,
            required_midi_protocol: Some(MidiProtocol::Midi1Ump),
            alias_pattern: None,
        },
        require_same_channel_role: false,
        allow_sample_rate_resampling: false,
        allow_midi_protocol_bridge: true,
        allow_loopback_within_client: false,
        exclusive_destination: false,
        max_fanout_per_source: Some(4),
        max_fanin_per_destination: Some(2),
    };
    assert!(engine.upsert_rule(bridge_rule).is_ok());

    let plan = engine.plan_diff(2_000, true);
    assert_eq!(plan.kept, vec![pinned_link.clone()]);
    assert_eq!(plan.connects.len(), 1);
    assert_eq!(plan.disconnects.len(), 0);
    assert!(matches!(engine.apply_diff_plan(&plan), Ok(1)));
    assert_eq!(engine.active_links().len(), 2);

    assert!(engine.unpin_manual_link(&pinned_link));
    let prune_plan = engine.plan_diff(3_000, true);
    assert_eq!(prune_plan.disconnects.len(), 1);
    assert!(matches!(
        prune_plan.disconnects[0],
        LinkDiffAction::Disconnect {
            reason: DiffReason::PolicyPruneUnmanaged,
            ..
        }
    ));
    assert!(matches!(engine.apply_diff_plan(&prune_plan), Ok(1)));
    assert_eq!(engine.active_links().len(), 1);
    assert!(engine.remove_rule("midi_bridge_ump"));

    let summary = engine.snapshot_topology_summary_zh();
    assert!(summary.contains("PipeWire-JACK 兼容桥接层"));
    assert!(summary.contains("端口总数 3"));
    assert_eq!(engine.ports().len(), 3);
    assert!(engine.revision() > 0);
}

#[test]
fn hotplug_recovery_tiers_hardware_id_alias_and_client_prefix() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::PipeWire,
        HotplugRecoveryPolicy::studio_default(),
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "daw_bus",
                "out_FL",
                PortDirection::Output,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::FrontLeft,
            ))
            .is_ok()
    );

    let mut hw_dst = make_audio_port(
        "usb_dac_1",
        "in_FL",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    hw_dst.device_identity = Some(DeviceIdentity {
        hardware_id: "usb:0763:2030".to_string(),
        device_serial: None,
        alsa_card_name: Some("MTrack".to_string()),
        bus_path: None,
    });
    assert!(engine.register_port(hw_dst.clone()).is_ok());
    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("daw_bus", "out_FL"),
                hw_dst.id.clone(),
            ))
            .is_ok()
    );
    let _ = engine.remove_port(&hw_dst.id, 1_000);

    let mut hw_dst_replug = make_audio_port(
        "usb_dac_9",
        "in_FL",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    hw_dst_replug.device_identity = Some(DeviceIdentity {
        hardware_id: "usb:0763:2030".to_string(),
        device_serial: None,
        alsa_card_name: Some("MTrack".to_string()),
        bus_path: None,
    });
    assert!(engine.register_port(hw_dst_replug.clone()).is_ok());
    let outcome_hw = engine.reconcile_hotplug(2_000);
    assert_eq!(outcome_hw.recovered_links.len(), 1);
    assert_eq!(
        outcome_hw.recovered_links[0].tier,
        RecoveryMatchTier::HardwareIdAndRole
    );

    let mut alias_dst = make_audio_port(
        "rack_a",
        "ch1",
        PortDirection::Input,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    alias_dst.aliases.insert("Studio_Monitor_L".to_string());
    assert!(engine.register_port(alias_dst.clone()).is_ok());
    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("daw_bus", "out_FL"),
                alias_dst.id.clone(),
            ))
            .is_ok()
    );
    let _ = engine.remove_port(&alias_dst.id, 3_000);

    let mut alias_dst_new = make_audio_port(
        "rack_b",
        "ch1_new",
        PortDirection::Input,
        PortPhysicality::Virtual,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    alias_dst_new.aliases.insert("Studio_Monitor_L".to_string());
    assert!(engine.register_port(alias_dst_new).is_ok());
    let outcome_alias = engine.reconcile_hotplug(4_000);
    assert_eq!(outcome_alias.recovered_links.len(), 1);
    assert_eq!(
        outcome_alias.recovered_links[0].tier,
        RecoveryMatchTier::AliasAndRole
    );

    let prefix_dst = make_audio_port(
        "bt_headset-01",
        "play_L",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    assert!(engine.register_port(prefix_dst.clone()).is_ok());
    assert!(
        engine
            .add_active_link(PortLink::new(
                PortEndpointId::new("daw_bus", "out_FL"),
                prefix_dst.id.clone(),
            ))
            .is_ok()
    );
    let _ = engine.remove_port(&prefix_dst.id, 5_000);

    let prefix_dst_new = make_audio_port(
        "bt_headset-02",
        "play_L",
        PortDirection::Input,
        PortPhysicality::Physical,
        48_000,
        AudioChannelRole::FrontLeft,
    );
    assert!(engine.register_port(prefix_dst_new).is_ok());
    let outcome_prefix = engine.reconcile_hotplug(6_000);
    assert_eq!(outcome_prefix.recovered_links.len(), 1);
    assert_eq!(
        outcome_prefix.recovered_links[0].tier,
        RecoveryMatchTier::ClientPrefixAndRole
    );
}

#[test]
fn fanout_fanin_limits_and_chinese_error_display() {
    let mut engine = PortGraphAutoconnectEngine::new(
        GraphBackend::Jack,
        HotplugRecoveryPolicy::studio_default(),
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "src_a",
                "out_1",
                PortDirection::Output,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::Mono,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "dst_1",
                "in_1",
                PortDirection::Input,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::Mono,
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_port(make_audio_port(
                "dst_2",
                "in_1",
                PortDirection::Input,
                PortPhysicality::Virtual,
                48_000,
                AudioChannelRole::Mono,
            ))
            .is_ok()
    );

    let invalid_rule = AutoconnectRule {
        rule_id: "bad_zero_fanout".to_string(),
        priority: 10,
        enabled: true,
        source_selector: PortSelector {
            client_pattern: must_pattern("*"),
            port_pattern: must_pattern("*"),
            media_kind: None,
            physicality: None,
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        destination_selector: PortSelector {
            client_pattern: must_pattern("*"),
            port_pattern: must_pattern("*"),
            media_kind: None,
            physicality: None,
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        require_same_channel_role: false,
        allow_sample_rate_resampling: false,
        allow_midi_protocol_bridge: false,
        allow_loopback_within_client: false,
        exclusive_destination: false,
        max_fanout_per_source: Some(0),
        max_fanin_per_destination: None,
    };
    let rule_err = engine.upsert_rule(invalid_rule);
    assert!(rule_err.is_err());
    if let Err(err) = rule_err {
        assert!(err.to_string().contains("最大扇出数量不能为 0"));
    }

    let capped_rule = AutoconnectRule {
        rule_id: "fanout_cap_1".to_string(),
        priority: 50,
        enabled: true,
        source_selector: PortSelector {
            client_pattern: must_pattern("src_a"),
            port_pattern: must_pattern("out_1"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: None,
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        destination_selector: PortSelector {
            client_pattern: must_pattern("dst_*"),
            port_pattern: must_pattern("in_1"),
            media_kind: Some(PortMediaKind::Audio),
            physicality: None,
            required_role: None,
            required_midi_protocol: None,
            alias_pattern: None,
        },
        require_same_channel_role: false,
        allow_sample_rate_resampling: false,
        allow_midi_protocol_bridge: false,
        allow_loopback_within_client: false,
        exclusive_destination: false,
        max_fanout_per_source: Some(1),
        max_fanin_per_destination: Some(1),
    };
    assert!(engine.upsert_rule(capped_rule).is_ok());

    let plan = engine.plan_diff(100, false);
    assert_eq!(plan.connects.len(), 1);
    assert_eq!(plan.diagnostics.len(), 1);
    assert!(matches!(
        plan.diagnostics[0].violation,
        GuardViolationKind::FanOutLimitExceeded { limit: 1 }
    ));
    assert!(plan.diagnostics[0].message_zh.contains("最大扇出上限 1"));

    let empty_err = PortGraphError::EmptyWildcardPattern;
    assert!(empty_err.to_string().contains("不能为空字符串"));
}
