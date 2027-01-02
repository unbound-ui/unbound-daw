use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|e| format!("预期成功但返回错误：{}", e))
}

fn must_err<T, E>(res: Result<T, E>, ctx: &str) -> Result<E, String> {
    match res {
        Ok(_) => Err(format!("预期失败（{}）但返回成功", ctx)),
        Err(e) => Ok(e),
    }
}

fn build_usb_fp(
    vid: u16,
    pid: u16,
    mfr: &str,
    prod: &str,
    serial: Option<&str>,
    port_name: &str,
    dir: MidiPortDirection,
    chain: Vec<u8>,
    jack: u8,
) -> Result<DeviceVendorFingerprint, String> {
    let topo = must_ok(UsbTopologyPath::new(0, 1, chain, 1, 0, jack))?;
    must_ok(DeviceVendorFingerprint::new(
        vid,
        pid,
        mfr,
        prod,
        serial.map(|s| s.to_string()),
        port_name,
        dir,
        MidiTransportProtocol::UsbMidi1,
        Some(topo),
        0x0100,
    ))
}

#[test]
fn test_usb_topology_canonical_roundtrip_and_distance() -> Result<(), String> {
    let path_a = must_ok(UsbTopologyPath::new(0, 1, vec![2, 3, 1], 1, 0, 2))?;
    let canonical = path_a.canonical_string();
    assert_eq!(canonical, "usb-hc0-bus1:2.3.1/if1.alt0/jack2");
    let parsed = must_ok(UsbTopologyPath::parse_canonical(&canonical))?;
    assert_eq!(parsed, path_a);
    assert_eq!(path_a.topology_distance(&parsed), 0);

    let sibling = must_ok(UsbTopologyPath::new(0, 1, vec![2, 3, 4], 1, 0, 2))?;
    assert!(path_a.same_physical_hub(&sibling));
    assert_eq!(path_a.topology_distance(&sibling), 16);

    let other_hc = must_ok(UsbTopologyPath::new(1, 1, vec![2, 3, 1], 1, 0, 2))?;
    assert!(!path_a.same_physical_hub(&other_hc));
    assert_eq!(path_a.topology_distance(&other_hc), 100);

    let _ = must_err(UsbTopologyPath::new(0, 1, vec![], 1, 0, 0), "空端口链")?;
    let _ = must_err(UsbTopologyPath::new(0, 1, vec![1, 0], 1, 0, 0), "含0端口")?;
    let _ = must_err(UsbTopologyPath::parse_canonical("bad-path"), "非法格式")?;
    Ok(())
}

#[test]
fn test_vendor_fingerprint_scoring_and_strict_policies() -> Result<(), String> {
    let expected = build_usb_fp(
        0x1235,
        0x00a1,
        "Novation",
        "SL MkIII",
        Some("SN-NOV-001"),
        "MIDI In 1",
        MidiPortDirection::Input,
        vec![1, 2],
        0,
    )?;
    let relocated = build_usb_fp(
        0x1235,
        0x00a1,
        "Novation",
        "SL MkIII",
        Some("SN-NOV-001"),
        "MIDI In 1",
        MidiPortDirection::Input,
        vec![1, 4],
        0,
    )?;
    let wrong_serial = build_usb_fp(
        0x1235,
        0x00a1,
        "Novation",
        "SL MkIII",
        Some("SN-NOV-999"),
        "MIDI In 1",
        MidiPortDirection::Input,
        vec![1, 2],
        0,
    )?;

    let exact_score =
        evaluate_fingerprint_match(&expected, &expected, FingerprintMatchPolicy::default());
    assert_eq!(exact_score.level, FingerprintMatchLevel::ExactIdentity);
    assert!(exact_score.eligible_for_auto_reconnect);
    assert_eq!(exact_score.score, 1000);

    let moved_score =
        evaluate_fingerprint_match(&expected, &relocated, FingerprintMatchPolicy::default());
    assert!(moved_score.eligible_for_auto_reconnect);
    assert!(moved_score.serial_matched);
    assert!(!moved_score.topology_exact);

    let strict_reject = evaluate_fingerprint_match(
        &expected,
        &relocated,
        FingerprintMatchPolicy::strict_studio_rack(),
    );
    assert_eq!(strict_reject.level, FingerprintMatchLevel::Incompatible);
    assert!(!strict_reject.eligible_for_auto_reconnect);

    let conflict_score =
        evaluate_fingerprint_match(&expected, &wrong_serial, FingerprintMatchPolicy::default());
    assert_eq!(conflict_score.level, FingerprintMatchLevel::Incompatible);
    assert!(!conflict_score.eligible_for_auto_reconnect);
    Ok(())
}

#[test]
fn test_hotplug_suspend_cleanup_and_auto_reconnect_relocation() -> Result<(), String> {
    let mut engine = must_ok(MidiHotplugAliasRoutingEngine::new("编曲工作站主会话"))?;
    let key_alias = must_ok(LogicalAliasId::new("master_keys_in"))?;
    let synth_alias = must_ok(LogicalAliasId::new("hardware_synth_out"))?;
    let key_fp = build_usb_fp(
        0x0944,
        0x0117,
        "Korg",
        "Keystage 61",
        Some("KG-61-007"),
        "Keystage MIDI In",
        MidiPortDirection::Input,
        vec![1, 1],
        0,
    )?;
    let synth_fp = build_usb_fp(
        0x0582,
        0x0244,
        "Roland",
        "Juno-X",
        Some("RL-JX-88"),
        "Juno-X MIDI Out",
        MidiPortDirection::Output,
        vec![2, 1],
        0,
    )?;

    must_ok(engine.register_alias(
        key_alias.clone(),
        "主控键盘",
        key_fp.clone(),
        FingerprintMatchPolicy::default(),
        true,
        30_000,
        1_000,
    ))?;
    must_ok(engine.register_alias(
        synth_alias.clone(),
        "硬件合成器",
        synth_fp.clone(),
        FingerprintMatchPolicy::default(),
        true,
        30_000,
        1_000,
    ))?;

    let key_port_1 = must_ok(PhysicalPortId::new("usb_port_key_1"))?;
    let synth_port_1 = must_ok(PhysicalPortId::new("usb_port_synth_1"))?;
    let out1 = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: key_port_1.clone(),
        fingerprint: key_fp,
        timestamp_ms: 1_100,
    }))?;
    assert_eq!(out1.rebound_aliases.len(), 1);
    let out2 = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: synth_port_1.clone(),
        fingerprint: synth_fp,
        timestamp_ms: 1_200,
    }))?;
    assert_eq!(out2.rebound_aliases.len(), 1);

    let rule = RoutingMatrixRule {
        rule_id: must_ok(RouteRuleId::new("route_main"))?,
        source_alias: key_alias.clone(),
        destination_alias: synth_alias.clone(),
        enabled: true,
        priority: 10,
        channel_mask: ChannelMask::all(),
        message_filter: MessageFilterFlags::default(),
        remap_mode: ChannelRemapMode::Preserve,
        note_range: NoteRangeFilter::default(),
        transpose_semitones: 0,
        velocity_curve: VelocityCurveMode::Linear,
        cc_filter: CcFilterMode::AllowAll,
    };
    must_ok(engine.add_route_rule(rule, 1_300))?;

    let _ = must_ok(engine.route_incoming_midi(&key_port_1, MidiEvent::NoteOn(0, 60, 100)))?;
    let _ = must_ok(engine.route_incoming_midi(&key_port_1, MidiEvent::ControlChange(0, 64, 127)))?;
    let _ = must_ok(engine.route_incoming_midi(&key_port_1, MidiEvent::PitchBend(0, 12000)))?;
    assert_eq!(engine.voice_tracker().active_note_count(&synth_alias), 1);

    let detach = must_ok(engine.process_hotplug_event(HotplugEvent::Detached {
        port_id: key_port_1,
        timestamp_ms: 2_000,
    }))?;
    assert_eq!(detach.suspended_aliases, vec![key_alias.clone()]);
    assert!(
        detach
            .cleanup_packets
            .iter()
            .any(|p| p.event == MidiEvent::NoteOff(0, 60, 0))
    );
    assert!(
        detach
            .cleanup_packets
            .iter()
            .any(|p| p.event == MidiEvent::ControlChange(0, 64, 0))
    );
    assert!(
        detach
            .cleanup_packets
            .iter()
            .any(|p| p.event == MidiEvent::ControlChange(0, 123, 0))
    );
    assert!(
        detach
            .cleanup_packets
            .iter()
            .any(|p| p.event == MidiEvent::PitchBend(0, 8192))
    );
    assert_eq!(engine.voice_tracker().total_active_notes(), 0);

    let key_fp_relocated = build_usb_fp(
        0x0944,
        0x0117,
        "Korg",
        "Keystage 61",
        Some("KG-61-007"),
        "Keystage MIDI In",
        MidiPortDirection::Input,
        vec![1, 3],
        0,
    )?;
    let key_port_2 = must_ok(PhysicalPortId::new("usb_port_key_2"))?;
    let reattach = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: key_port_2.clone(),
        fingerprint: key_fp_relocated,
        timestamp_ms: 5_000,
    }))?;
    assert_eq!(
        reattach.rebound_aliases,
        vec![(key_alias.clone(), key_port_2.clone())]
    );
    let entry = engine
        .aliases()
        .get(&key_alias)
        .ok_or_else(|| "缺失别名".to_string())?;
    assert_eq!(entry.reconnect_count, 1);

    let routed = must_ok(engine.route_incoming_midi(&key_port_2, MidiEvent::NoteOn(0, 64, 90)))?;
    assert_eq!(routed.len(), 1);
    assert_eq!(routed[0].target_port_id, Some(synth_port_1));
    Ok(())
}

#[test]
fn test_dual_identical_serial_less_devices_disambiguation_and_conflict() -> Result<(), String> {
    let mut engine = must_ok(MidiHotplugAliasRoutingEngine::new("双同型号键盘现场"))?;
    let left_alias = must_ok(LogicalAliasId::new("keys_left"))?;
    let right_alias = must_ok(LogicalAliasId::new("keys_right"))?;
    let fp_left = build_usb_fp(
        0x09e8,
        0x0028,
        "Akai",
        "MPK mini",
        None,
        "MPK mini MIDI",
        MidiPortDirection::Input,
        vec![1, 1],
        0,
    )?;
    let fp_right = build_usb_fp(
        0x09e8,
        0x0028,
        "Akai",
        "MPK mini",
        None,
        "MPK mini MIDI",
        MidiPortDirection::Input,
        vec![1, 2],
        0,
    )?;

    must_ok(engine.register_alias(
        left_alias.clone(),
        "左键盘",
        fp_left.clone(),
        FingerprintMatchPolicy::default(),
        true,
        10_000,
        100,
    ))?;
    must_ok(engine.register_alias(
        right_alias.clone(),
        "右键盘",
        fp_right.clone(),
        FingerprintMatchPolicy::default(),
        true,
        10_000,
        100,
    ))?;

    let p1 = must_ok(PhysicalPortId::new("akai_port_a"))?;
    let p2 = must_ok(PhysicalPortId::new("akai_port_b"))?;
    let res1 = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: p1.clone(),
        fingerprint: fp_left,
        timestamp_ms: 200,
    }))?;
    assert_eq!(res1.rebound_aliases, vec![(left_alias.clone(), p1.clone())]);

    let res2 = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: p2.clone(),
        fingerprint: fp_right,
        timestamp_ms: 250,
    }))?;
    assert_eq!(
        res2.rebound_aliases,
        vec![(right_alias.clone(), p2.clone())]
    );

    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Detached {
        port_id: p1,
        timestamp_ms: 300,
    }))?;
    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Detached {
        port_id: p2,
        timestamp_ms: 310,
    }))?;

    let unknown_hub_fp = build_usb_fp(
        0x09e8,
        0x0028,
        "Akai",
        "MPK mini",
        None,
        "MPK mini MIDI",
        MidiPortDirection::Input,
        vec![3, 1],
        0,
    )?;
    let p3 = must_ok(PhysicalPortId::new("akai_port_unknown"))?;
    let conflict_out = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: p3.clone(),
        fingerprint: unknown_hub_fp,
        timestamp_ms: 400,
    }))?;
    assert_eq!(conflict_out.conflict_aliases.len(), 2);

    must_ok(engine.bind_alias_manually(&left_alias, &p3, 500))?;
    assert_eq!(
        engine
            .aliases()
            .get(&left_alias)
            .and_then(|a| a.bound_port_id()),
        Some(&p3)
    );
    assert!(matches!(
        engine.aliases().get(&right_alias).map(|a| &a.state),
        Some(AliasBindingState::Conflict { .. })
    ));
    Ok(())
}

#[test]
fn test_channel_filter_matrix_remap_transpose_velocity_and_cc() -> Result<(), String> {
    let mut cc_remap = BTreeMap::new();
    cc_remap.insert(1, 74);
    let rule = RoutingMatrixRule {
        rule_id: must_ok(RouteRuleId::new("lead_split"))?,
        source_alias: must_ok(LogicalAliasId::new("in_a"))?,
        destination_alias: must_ok(LogicalAliasId::new("out_b"))?,
        enabled: true,
        priority: 1,
        channel_mask: must_ok(ChannelMask::from_channels(&[0, 1]))?,
        message_filter: MessageFilterFlags::default(),
        remap_mode: ChannelRemapMode::ForceChannel(5),
        note_range: must_ok(NoteRangeFilter::new(48, 72))?,
        transpose_semitones: 12,
        velocity_curve: VelocityCurveMode::Fixed(110),
        cc_filter: CcFilterMode::Remap(cc_remap),
    };
    must_ok(rule.validate())?;

    assert_eq!(
        must_ok(rule.transform_event(MidiEvent::NoteOn(2, 60, 80)))?,
        None
    );
    assert_eq!(
        must_ok(rule.transform_event(MidiEvent::NoteOn(0, 40, 80)))?,
        None
    );
    assert_eq!(
        must_ok(rule.transform_event(MidiEvent::NoteOn(1, 60, 50)))?,
        Some(MidiEvent::NoteOn(5, 72, 110))
    );
    assert_eq!(
        must_ok(rule.transform_event(MidiEvent::ControlChange(0, 1, 99)))?,
        Some(MidiEvent::ControlChange(5, 74, 99))
    );
    assert_eq!(must_ok(rule.transform_event(MidiEvent::Clock))?, None);

    let mut allow_only = BTreeSet::new();
    allow_only.insert(64);
    let cc_only = CcFilterMode::AllowOnly(allow_only);
    assert_eq!(cc_only.transform_cc(64), Some(64));
    assert_eq!(cc_only.transform_cc(1), None);
    assert_eq!(VelocityCurveMode::Hard.apply(64), 32);
    assert!(VelocityCurveMode::Soft.apply(64) > 64);
    Ok(())
}

#[test]
fn test_manifest_export_import_tamper_detection_and_raw_midi() -> Result<(), String> {
    let mut engine = must_ok(MidiHotplugAliasRoutingEngine::new("跨会话持久化工程"))?;
    let src_id = must_ok(LogicalAliasId::new("pad_in"))?;
    let dst_id = must_ok(LogicalAliasId::new("drum_out"))?;
    let src_fp = build_usb_fp(
        0x17cc,
        0x1610,
        "Native Instruments",
        "Maschine",
        Some("NI-01"),
        "Maschine In",
        MidiPortDirection::Input,
        vec![2, 1],
        0,
    )?;
    let dst_fp = build_usb_fp(
        0x1935,
        0x0014,
        "Elektron",
        "Digitakt",
        Some("EL-99"),
        "Digitakt Out",
        MidiPortDirection::Output,
        vec![2, 2],
        0,
    )?;
    must_ok(engine.register_alias(
        src_id.clone(),
        "打击垫输入",
        src_fp,
        FingerprintMatchPolicy::default(),
        true,
        15_000,
        10,
    ))?;
    must_ok(engine.register_alias(
        dst_id.clone(),
        "鼓机输出",
        dst_fp,
        FingerprintMatchPolicy::default(),
        true,
        15_000,
        10,
    ))?;
    must_ok(engine.add_route_rule(
        RoutingMatrixRule {
            rule_id: must_ok(RouteRuleId::new("r_drum"))?,
            source_alias: src_id,
            destination_alias: dst_id,
            enabled: true,
            priority: 5,
            channel_mask: must_ok(ChannelMask::single(9))?,
            message_filter: MessageFilterFlags::default(),
            remap_mode: ChannelRemapMode::Offset(1),
            note_range: NoteRangeFilter::default(),
            transpose_semitones: 0,
            velocity_curve: VelocityCurveMode::Linear,
            cc_filter: CcFilterMode::AllowAll,
        },
        20,
    ))?;

    let mut manifest = engine.export_manifest(100);
    let restored = must_ok(MidiHotplugAliasRoutingEngine::import_manifest(
        &manifest, 200,
    ))?;
    assert_eq!(restored.aliases().len(), 2);
    assert_eq!(restored.routes().len(), 1);

    manifest.session_name = "被篡改的工程".to_string();
    let _ = must_err(
        MidiHotplugAliasRoutingEngine::import_manifest(&manifest, 300),
        "校验和篡改",
    )?;

    let events = [
        MidiEvent::NoteOn(3, 64, 108),
        MidiEvent::ControlChange(9, 74, 55),
        MidiEvent::ProgramChange(1, 42),
        MidiEvent::PitchBend(0, 12345),
        MidiEvent::Clock,
    ];
    for ev in events {
        let bytes = must_ok(ev.to_raw_bytes())?;
        assert_eq!(must_ok(MidiEvent::from_raw_bytes(&bytes))?, ev);
    }
    let _ = must_err(MidiEvent::from_raw_bytes(&[]), "空帧")?;
    let _ = must_err(
        MidiEvent::from_raw_bytes(&[0x90, 0x80, 0x40]),
        "非法数据字节",
    )?;
    Ok(())
}

#[test]
fn test_global_panic_swap_disable_and_health_report() -> Result<(), String> {
    let mut engine = must_ok(MidiHotplugAliasRoutingEngine::new("全局健康与紧急消音"))?;
    let in_a = must_ok(LogicalAliasId::new("in_1"))?;
    let in_b = must_ok(LogicalAliasId::new("in_2"))?;
    let out_a = must_ok(LogicalAliasId::new("out_1"))?;

    let fp_a = build_usb_fp(
        0x1234,
        0x0001,
        "VendorA",
        "KeysA",
        Some("SA"),
        "InA",
        MidiPortDirection::Input,
        vec![1, 1],
        0,
    )?;
    let fp_b = build_usb_fp(
        0x1234,
        0x0002,
        "VendorB",
        "KeysB",
        Some("SB"),
        "InB",
        MidiPortDirection::Input,
        vec![1, 2],
        0,
    )?;
    let fp_out = build_usb_fp(
        0x1234,
        0x0003,
        "VendorC",
        "SynthC",
        Some("SC"),
        "OutC",
        MidiPortDirection::Output,
        vec![1, 3],
        0,
    )?;

    must_ok(engine.register_alias(
        in_a.clone(),
        "输入A",
        fp_a.clone(),
        FingerprintMatchPolicy::default(),
        true,
        5_000,
        1,
    ))?;
    must_ok(engine.register_alias(
        in_b.clone(),
        "输入B",
        fp_b.clone(),
        FingerprintMatchPolicy::default(),
        true,
        5_000,
        1,
    ))?;
    must_ok(engine.register_alias(
        out_a.clone(),
        "输出C",
        fp_out.clone(),
        FingerprintMatchPolicy::default(),
        true,
        5_000,
        1,
    ))?;

    let pa = must_ok(PhysicalPortId::new("pa"))?;
    let pb = must_ok(PhysicalPortId::new("pb"))?;
    let pc = must_ok(PhysicalPortId::new("pc"))?;
    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: pa.clone(),
        fingerprint: fp_a,
        timestamp_ms: 2,
    }))?;
    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: pb.clone(),
        fingerprint: fp_b,
        timestamp_ms: 3,
    }))?;
    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Attached {
        port_id: pc,
        fingerprint: fp_out,
        timestamp_ms: 4,
    }))?;

    must_ok(engine.add_route_rule(
        RoutingMatrixRule {
            rule_id: must_ok(RouteRuleId::new("r1"))?,
            source_alias: in_a.clone(),
            destination_alias: out_a,
            enabled: true,
            priority: 1,
            channel_mask: ChannelMask::all(),
            message_filter: MessageFilterFlags::default(),
            remap_mode: ChannelRemapMode::Preserve,
            note_range: NoteRangeFilter::default(),
            transpose_semitones: 0,
            velocity_curve: VelocityCurveMode::Linear,
            cc_filter: CcFilterMode::AllowAll,
        },
        5,
    ))?;

    let _ = must_ok(engine.route_incoming_midi(&pa, MidiEvent::NoteOn(0, 60, 100)))?;
    let swap_cleanup = must_ok(engine.swap_alias_bindings(&in_a, &in_b, 10))?;
    assert!(!swap_cleanup.is_empty());
    assert_eq!(
        engine.aliases().get(&in_a).and_then(|a| a.bound_port_id()),
        Some(&pb)
    );
    assert_eq!(
        engine.aliases().get(&in_b).and_then(|a| a.bound_port_id()),
        Some(&pa)
    );

    let panic_packets = must_ok(engine.trigger_global_panic(20))?;
    assert_eq!(panic_packets.len(), 16 * 5);

    let _ = must_ok(engine.process_hotplug_event(HotplugEvent::Detached {
        port_id: pa,
        timestamp_ms: 25,
    }))?;
    let expired = engine.sweep_expired_suspensions(10_000);
    assert_eq!(expired, vec![in_b.clone()]);

    let _ = must_ok(engine.disable_alias(&in_b, 30))?;
    let report = engine.health_report();
    assert_eq!(report.online_physical_ports, 2);
    assert_eq!(report.bound_aliases, 2);
    assert_eq!(report.disabled_aliases, 1);
    assert_eq!(report.active_routes, 1);
    assert_eq!(report.active_voice_notes, 0);
    Ok(())
}
