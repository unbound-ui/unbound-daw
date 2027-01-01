use super::*;

fn make_cid(last_byte: u8) -> Result<SacnCid, LightingSpecError> {
    let mut bytes = [0u8; 16];
    bytes[0] = 0xAA;
    bytes[15] = last_byte;
    SacnCid::new(bytes)
}

fn make_frame(
    cid: SacnCid,
    source_name: &str,
    universe: SacnUniverse,
    priority: SacnPriority,
    sequence: u8,
    dmx_slots: Vec<u8>,
    timestamp_ms: u64,
) -> SacnSourceFrame {
    SacnSourceFrame {
        cid,
        source_name: source_name.to_string(),
        universe,
        priority,
        sequence,
        sync_universe: None,
        preview_data: false,
        stream_terminated: false,
        per_channel_priority: None,
        dmx_slots,
        timestamp_ms,
    }
}

#[test]
fn sacn_universe_priority_and_cid_validation() -> Result<(), LightingSpecError> {
    assert_eq!(
        SacnUniverse::new(0),
        Err(LightingSpecError::InvalidUniverse(0))
    );
    assert_eq!(
        SacnUniverse::new(64_000),
        Err(LightingSpecError::InvalidUniverse(64_000))
    );
    assert!(SacnUniverse::is_discovery_universe(64_214));
    assert!(!SacnUniverse::is_discovery_universe(1));

    let u1 = SacnUniverse::new(1)?;
    assert_eq!(u1.value(), 1);
    assert_eq!(u1.multicast_ipv4(), [239, 255, 0, 1]);
    assert_eq!(u1.multicast_ipv4_string(), "239.255.0.1");

    let u_max = SacnUniverse::new(63_999)?;
    assert_eq!(u_max.multicast_ipv4(), [239, 255, 249, 255]);
    assert_eq!(u_max.multicast_ipv4_string(), "239.255.249.255");

    assert_eq!(
        SacnPriority::new(201),
        Err(LightingSpecError::InvalidPriority(201))
    );
    let p_def = SacnPriority::default_priority();
    assert_eq!(p_def.value(), 100);
    assert_eq!(SacnPriority::new(200)?.value(), 200);

    assert_eq!(SacnCid::new([0u8; 16]), Err(LightingSpecError::InvalidCid));
    let cid = make_cid(0x0F)?;
    assert_eq!(cid.bytes()[0], 0xAA);
    assert_eq!(cid.to_hex_string().len(), 32);
    assert!(cid.to_hex_string().starts_with("AA"));
    assert!(cid.to_hex_string().ends_with("0F"));
    Ok(())
}

#[test]
fn sacn_sequence_wraparound_and_out_of_order_protection() {
    assert_eq!(
        validate_sequence_order(10, 11),
        SequenceDecision::Accepted { delta: 1 }
    );
    assert_eq!(
        validate_sequence_order(255, 0),
        SequenceDecision::Accepted { delta: 1 }
    );
    assert_eq!(
        validate_sequence_order(250, 5),
        SequenceDecision::Accepted { delta: 11 }
    );
    assert_eq!(validate_sequence_order(42, 42), SequenceDecision::Duplicate);
    assert_eq!(
        validate_sequence_order(10, 8),
        SequenceDecision::OutOfOrderDropped { lag: 2 }
    );
    assert_eq!(
        validate_sequence_order(2, 250),
        SequenceDecision::OutOfOrderDropped { lag: 8 }
    );
    assert_eq!(
        validate_sequence_order(20, 1),
        SequenceDecision::OutOfOrderDropped { lag: 19 }
    );
    assert_eq!(
        validate_sequence_order(20, 0),
        SequenceDecision::ResyncAccepted { jump: 20 }
    );
    assert_eq!(
        validate_sequence_order(10, 200),
        SequenceDecision::ResyncAccepted { jump: 66 }
    );
}

#[test]
fn dmx_merge_htp_priority_arbitration_and_conflicts() -> Result<(), LightingSpecError> {
    let mut engine = DmxMergeEngine::default_engine();
    let u1 = SacnUniverse::new(1)?;
    let cid_a = make_cid(1)?;
    let cid_b = make_cid(2)?;
    let cid_c = make_cid(3)?;

    let f_a = make_frame(
        cid_a,
        "主控台A",
        u1,
        SacnPriority::new(120)?,
        1,
        vec![100, 200, 50],
        1_000,
    );
    let f_b = make_frame(
        cid_b,
        "主控台A",
        u1,
        SacnPriority::new(120)?,
        1,
        vec![180, 150, 90],
        1_050,
    );
    let f_c = make_frame(
        cid_c,
        "备用台C",
        u1,
        SacnPriority::new(100)?,
        1,
        vec![255, 255, 255],
        1_080,
    );

    assert!(matches!(
        engine.ingest_frame(f_a)?,
        IngestOutcome::AcceptedLive { .. }
    ));
    assert!(matches!(
        engine.ingest_frame(f_b)?,
        IngestOutcome::AcceptedLive { .. }
    ));
    assert!(matches!(
        engine.ingest_frame(f_c)?,
        IngestOutcome::AcceptedLive { .. }
    ));

    let merged = engine.merge_universe(u1, 1_100);
    assert!(!merged.failsafe_engaged);
    assert_eq!(merged.active_source_count, 3);
    assert_eq!(merged.slots[0], 180);
    assert_eq!(merged.slots[1], 200);
    assert_eq!(merged.slots[2], 90);
    assert_eq!(merged.slots[3], 0);
    assert_eq!(merged.conflicts.len(), 2);
    assert!(merged.conflicts.iter().any(|c| matches!(
        c,
        SourceConflict::EqualHighestPriority {
            priority,
            conflicting_cids,
            ..
        } if priority.value() == 120 && conflicting_cids.len() == 2
    )));
    assert!(merged.conflicts.iter().any(|c| matches!(
        c,
        SourceConflict::DuplicateSourceName {
            source_name,
            conflicting_cids,
            ..
        } if source_name == "主控台A" && conflicting_cids.len() == 2
    )));

    let dropped = engine.ingest_frame(make_frame(
        cid_a,
        "主控台A",
        u1,
        SacnPriority::new(120)?,
        1,
        vec![1, 1, 1],
        1_200,
    ))?;
    assert_eq!(
        dropped,
        IngestOutcome::DroppedSequence {
            sequence_decision: SequenceDecision::Duplicate
        }
    );
    Ok(())
}

#[test]
fn dmx_merge_ltp_per_channel_priority_and_sync_universe() -> Result<(), LightingSpecError> {
    let mut engine = DmxMergeEngine::new(DmxMergePolicy::Ltp, 2_000, FailsafeMode::Blackout, true)?;
    let u2 = SacnUniverse::new(2)?;
    let sync_u = SacnUniverse::new(500)?;
    let cid_a = make_cid(10)?;
    let cid_b = make_cid(11)?;

    let mut preview = make_frame(
        cid_a,
        "预览源",
        u2,
        SacnPriority::new(150)?,
        1,
        vec![255, 255],
        100,
    );
    preview.preview_data = true;
    assert_eq!(engine.ingest_frame(preview)?, IngestOutcome::IgnoredPreview);

    let mut f_a = make_frame(
        cid_a,
        "控台甲",
        u2,
        SacnPriority::new(100)?,
        1,
        vec![40, 220, 10],
        1_000,
    );
    f_a.per_channel_priority = Some(vec![150, 100, 0]);
    f_a.sync_universe = Some(sync_u);

    let mut f_b = make_frame(
        cid_b,
        "控台乙",
        u2,
        SacnPriority::new(100)?,
        1,
        vec![99, 88, 77],
        1_020,
    );
    f_b.per_channel_priority = Some(vec![120, 100, 100]);

    assert!(matches!(
        engine.ingest_frame(f_a)?,
        IngestOutcome::StagedForSync { sync_universe, .. } if sync_universe == sync_u
    ));
    assert!(matches!(
        engine.ingest_frame(f_b)?,
        IngestOutcome::AcceptedLive { .. }
    ));

    let before_sync = engine.merge_universe(u2, 1_050);
    assert_eq!(before_sync.active_source_count, 1);
    assert_eq!(before_sync.slots[0], 99);
    assert_eq!(before_sync.slots[1], 88);
    assert_eq!(before_sync.slots[2], 77);

    let commit = engine.trigger_sync_frame(sync_u, 1_100);
    assert_eq!(commit.committed_frames, 1);
    assert_eq!(commit.affected_universes, vec![u2]);
    assert_eq!(commit.committed_at_ms, 1_100);

    let after_sync = engine.merge_universe(u2, 1_150);
    assert_eq!(after_sync.active_source_count, 2);
    assert_eq!(after_sync.slots[0], 40);
    assert_eq!(after_sync.slots[1], 220);
    assert_eq!(after_sync.slots[2], 77);
    assert!(
        after_sync
            .conflicts
            .iter()
            .any(|c| matches!(c, SourceConflict::SyncUniverseMismatch { .. }))
    );

    let mut term = make_frame(
        cid_a,
        "控台甲",
        u2,
        SacnPriority::new(100)?,
        2,
        vec![0],
        1_200,
    );
    term.stream_terminated = true;
    assert_eq!(engine.ingest_frame(term)?, IngestOutcome::StreamTerminated);

    let after_timeout = engine.merge_universe(u2, 5_000);
    assert!(after_timeout.failsafe_engaged);
    assert_eq!(after_timeout.active_source_count, 0);
    assert_eq!(after_timeout.slots[0], 0);
    assert_eq!(after_timeout.slots[1], 0);
    Ok(())
}

#[test]
fn dmx_merge_failsafe_hold_and_snapshot_and_validation_errors() -> Result<(), LightingSpecError> {
    assert_eq!(
        DmxMergeEngine::new(DmxMergePolicy::Htp, 0, FailsafeMode::Blackout, true).err(),
        Some(LightingSpecError::InvalidTimeout(0))
    );
    assert_eq!(
        DmxMergeEngine::new(
            DmxMergePolicy::Htp,
            1_000,
            FailsafeMode::Snapshot(vec![0u8; 513]),
            true,
        )
        .err(),
        Some(LightingSpecError::InvalidFailsafeSnapshot(513))
    );

    let u3 = SacnUniverse::new(3)?;
    let cid = make_cid(21)?;
    let mut hold_engine = DmxMergeEngine::default_engine();
    hold_engine.ingest_frame(make_frame(
        cid,
        "主控",
        u3,
        SacnPriority::new(100)?,
        1,
        vec![123, 45],
        1_000,
    ))?;
    let live = hold_engine.merge_universe(u3, 1_500);
    assert_eq!(live.slots[0], 123);
    assert_eq!(live.slots[1], 45);

    let held = hold_engine.merge_universe(u3, 5_000);
    assert!(held.failsafe_engaged);
    assert_eq!(held.slots[0], 123);
    assert_eq!(held.slots[1], 45);

    let mut snap_engine = DmxMergeEngine::new(
        DmxMergePolicy::Htp,
        500,
        FailsafeMode::Snapshot(vec![200, 100]),
        true,
    )?;
    let snap = snap_engine.merge_universe(u3, 1_000);
    assert!(snap.failsafe_engaged);
    assert_eq!(snap.slots[0], 200);
    assert_eq!(snap.slots[1], 100);
    assert_eq!(snap.slots[2], 0);

    let bad_empty_name = make_frame(cid, "  ", u3, SacnPriority::new(100)?, 2, vec![1], 2_000);
    assert_eq!(
        snap_engine.ingest_frame(bad_empty_name),
        Err(LightingSpecError::InvalidSourceName)
    );
    let bad_slots = make_frame(cid, "源", u3, SacnPriority::new(100)?, 3, vec![], 2_000);
    assert_eq!(
        snap_engine.ingest_frame(bad_slots),
        Err(LightingSpecError::InvalidDmxSlotCount(0))
    );
    let mut bad_pcp = make_frame(cid, "源", u3, SacnPriority::new(100)?, 4, vec![10], 2_000);
    bad_pcp.per_channel_priority = Some(vec![201]);
    assert_eq!(
        snap_engine.ingest_frame(bad_pcp),
        Err(LightingSpecError::InvalidPerChannelPriority {
            channel: 1,
            priority: 201,
        })
    );
    Ok(())
}

#[test]
fn rdm_discovery_binary_tree_state_machine() -> Result<(), LightingSpecError> {
    let uid_low = RdmUid::new(0x1234, 0x0000_0001)?;
    let uid_high = RdmUid::new(0x9000, 0x0000_0002)?;
    assert_eq!(uid_low.manufacturer_id(), 0x1234);
    assert_eq!(uid_low.device_id(), 1);
    assert_eq!(uid_low.format_canonical(), "1234:00000001");
    assert!(RdmUid::broadcast_all().is_broadcast());
    assert!(RdmUid::broadcast_vendor(0x1234)?.is_broadcast());
    assert!(RdmUid::new(0, 0).is_err());
    assert!(RdmUid::broadcast_vendor(0).is_err());

    let mut machine = RdmDiscoveryMachine::default();
    assert_eq!(*machine.state(), RdmDiscoveryState::Idle);
    assert_eq!(
        machine.start_discovery()?,
        RdmDiscoveryCommand::BroadcastUnmute
    );
    assert!(machine.start_discovery().is_err());

    let first_branch = machine.on_unmute_complete()?;
    assert!(matches!(
        first_branch,
        RdmDiscoveryCommand::UniqueBranch { lower: 0, .. }
    ));

    let left_branch = machine.on_branch_response(RdmBranchResponse::Collision)?;
    assert_eq!(machine.collision_count(), 1);
    assert!(matches!(
        left_branch,
        RdmDiscoveryCommand::UniqueBranch { lower: 0, .. }
    ));

    let mute_low = machine.on_branch_response(RdmBranchResponse::SingleDevice(uid_low))?;
    assert_eq!(mute_low, RdmDiscoveryCommand::MuteDevice(uid_low));
    assert!(machine.on_mute_ack(uid_high, true).is_err());

    let recheck_left = machine.on_mute_ack(uid_low, true)?;
    assert!(matches!(
        recheck_left,
        RdmDiscoveryCommand::UniqueBranch { lower: 0, .. }
    ));

    let right_branch = machine.on_branch_response(RdmBranchResponse::NoResponse)?;
    assert!(matches!(
        right_branch,
        RdmDiscoveryCommand::UniqueBranch { lower, .. } if lower > 0
    ));

    let mute_high = machine.on_branch_response(RdmBranchResponse::SingleDevice(uid_high))?;
    assert_eq!(mute_high, RdmDiscoveryCommand::MuteDevice(uid_high));
    let _recheck_right = machine.on_mute_ack(uid_high, true)?;
    let finished = machine.on_branch_response(RdmBranchResponse::NoResponse)?;
    assert_eq!(
        finished,
        RdmDiscoveryCommand::Finish {
            discovered_count: 2
        }
    );
    assert_eq!(
        *machine.state(),
        RdmDiscoveryState::Completed {
            discovered_count: 2
        }
    );
    assert_eq!(machine.discovered_uids().len(), 2);
    assert_eq!(machine.muted_uids().len(), 2);

    machine.reset();
    assert_eq!(*machine.state(), RdmDiscoveryState::Idle);
    assert!(machine.on_unmute_complete().is_err());
    Ok(())
}

#[test]
fn rdm_pid_parameter_request_validation() -> Result<(), LightingSpecError> {
    let uid = RdmUid::new(0x4567, 0x0001_0002)?;

    let valid_get_info = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::GetCommand,
        pid: RdmPid::DeviceInfo,
        parameter_data: vec![],
    };
    let validated = validate_rdm_request(&valid_get_info)?;
    assert_eq!(validated.pid_code, 0x0060);
    assert_eq!(validated.payload_len, 0);

    let valid_set_addr = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::SetCommand,
        pid: RdmPid::DmxStartAddress,
        parameter_data: vec![0x01, 0x00],
    };
    assert_eq!(validate_rdm_request(&valid_set_addr)?.pid_code, 0x00F0);

    let valid_label = RdmParameterRequest {
        destination: uid,
        sub_device: 1,
        command_class: RdmCommandClass::SetCommand,
        pid: RdmPid::DeviceLabel,
        parameter_data: "主舞台面光灯".as_bytes().to_vec(),
    };
    assert_eq!(validate_rdm_request(&valid_label)?.pid_code, 0x0082);

    let valid_identify = RdmParameterRequest {
        destination: RdmUid::broadcast_all(),
        sub_device: 0xFFFF,
        command_class: RdmCommandClass::SetCommand,
        pid: RdmPid::IdentifyDevice,
        parameter_data: vec![1],
    };
    assert_eq!(validate_rdm_request(&valid_identify)?.pid_code, 0x1000);

    let valid_personality = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::SetCommand,
        pid: RdmPid::DmxPersonality,
        parameter_data: vec![2],
    };
    assert_eq!(validate_rdm_request(&valid_personality)?.pid_code, 0x00E0);

    let valid_sensor = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::GetCommand,
        pid: RdmPid::SensorValue,
        parameter_data: vec![0],
    };
    assert_eq!(validate_rdm_request(&valid_sensor)?.pid_code, 0x0201);

    let valid_custom = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::SetCommand,
        pid: RdmPid::ManufacturerSpecific(0x8100),
        parameter_data: vec![1, 2, 3],
    };
    assert_eq!(validate_rdm_request(&valid_custom)?.pid_code, 0x8100);

    let valid_supported = RdmParameterRequest {
        destination: uid,
        sub_device: 0,
        command_class: RdmCommandClass::GetCommand,
        pid: RdmPid::SupportedParameters,
        parameter_data: vec![],
    };
    assert_eq!(validate_rdm_request(&valid_supported)?.pid_code, 0x0050);

    let invalid_cases = vec![
        RdmParameterRequest {
            destination: RdmUid::broadcast_all(),
            sub_device: 0,
            command_class: RdmCommandClass::GetCommand,
            pid: RdmPid::DeviceInfo,
            parameter_data: vec![],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0xFFFF,
            command_class: RdmCommandClass::GetCommand,
            pid: RdmPid::DmxStartAddress,
            parameter_data: vec![],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 600,
            command_class: RdmCommandClass::GetCommand,
            pid: RdmPid::DeviceInfo,
            parameter_data: vec![],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::DeviceInfo,
            parameter_data: vec![],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::DmxStartAddress,
            parameter_data: vec![0x02, 0x01],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::IdentifyDevice,
            parameter_data: vec![2],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::DmxPersonality,
            parameter_data: vec![0],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::DeviceLabel,
            parameter_data: vec![0xFF, 0xFE],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::ManufacturerSpecific(0x7FFF),
            parameter_data: vec![],
        },
        RdmParameterRequest {
            destination: uid,
            sub_device: 0,
            command_class: RdmCommandClass::SetCommand,
            pid: RdmPid::ManufacturerSpecific(0x8001),
            parameter_data: vec![0u8; 232],
        },
    ];

    for bad in invalid_cases {
        let err = validate_rdm_request(&bad);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(!e.to_string().is_empty());
        }
    }
    Ok(())
}

#[test]
fn fixture_address_conflict_detection_patch_export_and_audit() -> Result<(), LightingSpecError> {
    let u1 = SacnUniverse::new(1)?;
    let u2 = SacnUniverse::new(2)?;
    let uid1 = RdmUid::new(0x1001, 1)?;
    let uid2 = RdmUid::new(0x1001, 2)?;

    let f1 = FixturePatchEntry {
        fixture_id: "FIX-01".to_string(),
        fixture_name: "前区面光 1".to_string(),
        model_name: "BeamPro 350".to_string(),
        rdm_uid: Some(uid1),
        universe: u1,
        dmx_start_address: 1,
        footprint: 24,
        personality_index: 1,
        group_tag: "前区".to_string(),
    };
    let f2_overlap = FixturePatchEntry {
        fixture_id: "FIX-02".to_string(),
        fixture_name: "前区面光 2".to_string(),
        model_name: "BeamPro 350".to_string(),
        rdm_uid: Some(uid2),
        universe: u1,
        dmx_start_address: 20,
        footprint: 16,
        personality_index: 1,
        group_tag: "前区".to_string(),
    };

    let conflicts = detect_fixture_address_conflicts(&[f2_overlap.clone(), f1.clone()])?;
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].universe, u1);
    assert_eq!(conflicts[0].overlap_start, 20);
    assert_eq!(conflicts[0].overlap_end, 24);
    assert_eq!(conflicts[0].fixture_a_id, "FIX-01");
    assert_eq!(conflicts[0].fixture_b_id, "FIX-02");

    let mut table = FixturePatchTable::new();
    assert!(table.is_empty());
    table.register_fixture(f1.clone())?;
    assert_eq!(
        table.register_fixture(f1.clone()),
        Err(LightingSpecError::DuplicateFixtureId("FIX-01".to_string()))
    );
    assert!(matches!(
        table.register_fixture(f2_overlap),
        Err(LightingSpecError::FixtureAddressOverlap {
            overlap_start: 20,
            overlap_end: 24,
            ..
        })
    ));

    let f2_clean = FixturePatchEntry {
        fixture_id: "FIX-02".to_string(),
        fixture_name: "侧区染色,左".to_string(),
        model_name: "WashLED 600".to_string(),
        rdm_uid: Some(uid2),
        universe: u1,
        dmx_start_address: 40,
        footprint: 460,
        personality_index: 2,
        group_tag: "侧区".to_string(),
    };
    table.register_fixture(f2_clean)?;

    let f3_u2 = FixturePatchEntry {
        fixture_id: "FIX-03".to_string(),
        fixture_name: "背景频闪".to_string(),
        model_name: "StrobeX".to_string(),
        rdm_uid: None,
        universe: u2,
        dmx_start_address: 1,
        footprint: 12,
        personality_index: 1,
        group_tag: "后区".to_string(),
    };
    table.register_fixture(f3_u2)?;
    assert_eq!(table.len(), 3);

    let csv = table.export_patch_csv();
    let csv_lines: Vec<&str> = csv.lines().collect();
    assert_eq!(csv_lines.len(), 4);
    assert!(csv_lines[1].starts_with("1,1,24,24,FIX-01,"));
    assert!(csv_lines[2].contains("\"侧区染色,左\""));
    assert!(csv_lines[3].starts_with("2,1,12,12,FIX-03,"));

    let audit = table.audit_utilization();
    assert_eq!(audit.total_universes, 2);
    assert_eq!(audit.total_fixtures, 3);
    assert_eq!(audit.total_used_channels, 24 + 460 + 12);
    assert_eq!(audit.total_capacity_channels, 1_024);
    assert_eq!(audit.rdm_coverage_bps, 6_666);

    let Some(u1_audit) = audit.per_universe.get(&u1) else {
        assert!(false);
        return Ok(());
    };
    assert_eq!(u1_audit.used_channels, 484);
    assert_eq!(u1_audit.free_channels, 28);
    assert_eq!(u1_audit.largest_contiguous_free_block, 15);
    assert_eq!(u1_audit.largest_free_block_start, Some(25));
    assert_eq!(u1_audit.occupied_ranges, vec![(1, 24), (40, 499)]);
    assert_eq!(audit.warnings.len(), 2);

    let report_text = audit.format_deterministic_report();
    assert!(report_text.contains("演出现场通道利用率审计报告"));
    assert!(report_text.contains("239.255.0.1"));
    assert!(report_text.contains("告警："));
    Ok(())
}

#[test]
fn all_error_messages_are_chinese_and_non_empty() -> Result<(), LightingSpecError> {
    let errors = vec![
        LightingSpecError::InvalidUniverse(0),
        LightingSpecError::InvalidPriority(250),
        LightingSpecError::InvalidCid,
        LightingSpecError::InvalidSourceName,
        LightingSpecError::InvalidDmxSlotCount(600),
        LightingSpecError::InvalidPerChannelPriority {
            channel: 1,
            priority: 220,
        },
        LightingSpecError::InvalidTimeout(0),
        LightingSpecError::InvalidFailsafeSnapshot(600),
        LightingSpecError::InvalidRdmUid {
            manufacturer_id: 0,
            device_id: 0,
        },
        LightingSpecError::InvalidRdmDiscoveryTransition("状态异常".to_string()),
        LightingSpecError::InvalidRdmRequest("请求非法".to_string()),
        LightingSpecError::InvalidFixtureEntry("条目非法".to_string()),
        LightingSpecError::DuplicateFixtureId("F1".to_string()),
        LightingSpecError::DuplicateRdmUid("0001:00000001".to_string()),
        LightingSpecError::FixtureAddressOverlap {
            universe: 1,
            existing_id: "F1".to_string(),
            incoming_id: "F2".to_string(),
            overlap_start: 1,
            overlap_end: 4,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
