use std::collections::BTreeMap;

use super::{
    ChannelRole, ConflictSeverity, DmxFrame, DmxFrameTiming, DmxRdmError, DmxRefreshPolicy,
    DmxUniverseScheduler, FixturePatch, FixtureProfile, PatchConflictKind, PatchTable,
    RdmCommandClass, RdmDiscoveredDevice, RdmDiscoverySession, RdmPacket, RdmUid,
    decode_discovery_response, encode_discovery_response,
};

#[test]
fn dmx_frame_timing_and_refresh_validation() -> Result<(), String> {
    let timing = DmxFrameTiming::standard_512();
    timing.validate().map_err(|e| e.to_string())?;
    let duration = timing.packet_duration_us();
    assert_eq!(duration, 176 + 12 + 513 * 44);
    assert!(timing.max_refresh_rate_hz() > 43.0);
    assert!(timing.max_refresh_rate_hz() < 45.0);

    let bad_timing = DmxFrameTiming {
        break_us: 80,
        ..timing
    };
    let err = bad_timing
        .validate()
        .err()
        .ok_or_else(|| "应拒绝过短的 Break 时序".to_string())?;
    assert!(err.message_zh().contains("92"));

    let rate_err = DmxRefreshPolicy::new(45.0, 100_000, timing)
        .err()
        .ok_or_else(|| "应拒绝超过 44Hz 的刷新率".to_string())?;
    assert!(rate_err.message_zh().contains("44.0"));
    Ok(())
}

#[test]
fn dmx_frame_wire_roundtrip_and_diff() -> Result<(), String> {
    let mut frame = DmxFrame::dimmer(1).map_err(|e| e.to_string())?;
    frame.set_channel(1, 255).map_err(|e| e.to_string())?;
    frame.set_channel(512, 128).map_err(|e| e.to_string())?;
    assert_eq!(frame.get_channel(1).map_err(|e| e.to_string())?, 255);
    assert_eq!(frame.get_channel(512).map_err(|e| e.to_string())?, 128);

    let wire = frame.to_wire_bytes(512).map_err(|e| e.to_string())?;
    assert_eq!(wire.len(), 513);
    let restored = DmxFrame::from_wire_bytes(1, &wire).map_err(|e| e.to_string())?;
    assert_eq!(restored.get_channel(1).map_err(|e| e.to_string())?, 255);
    assert_eq!(restored.get_channel(512).map_err(|e| e.to_string())?, 128);

    let mut updated = restored.clone();
    updated.set_channel(10, 77).map_err(|e| e.to_string())?;
    let diffs = restored.diff_channels(&updated);
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs.get(&10), Some(&(0, 77)));

    let overflow = frame.set_channel(513, 1);
    assert_eq!(overflow, Err(DmxRdmError::InvalidChannel(513)));
    Ok(())
}

#[test]
fn dmx_scheduler_dirty_rate_limit_and_keepalive() -> Result<(), String> {
    let timing = DmxFrameTiming::standard_512();
    let policy = DmxRefreshPolicy::new(40.0, 100_000, timing).map_err(|e| e.to_string())?;
    let mut scheduler = DmxUniverseScheduler::new(2, policy).map_err(|e| e.to_string())?;

    let first = scheduler
        .poll_frame(0)
        .ok_or_else(|| "首次轮询应立即发送帧".to_string())?;
    assert_eq!(first.sequence, 1);

    scheduler
        .stage_slice(1, &[200, 150, 100])
        .map_err(|e| e.to_string())?;
    assert!(scheduler.poll_frame(10_000).is_none());

    let second = scheduler
        .poll_frame(25_000)
        .ok_or_else(|| "到达最小帧间隔后应发送脏数据帧".to_string())?;
    assert_eq!(second.sequence, 2);
    assert_eq!(second.get_channel(2).map_err(|e| e.to_string())?, 150);

    assert!(scheduler.poll_frame(80_000).is_none());
    let keepalive = scheduler
        .poll_frame(125_000)
        .ok_or_else(|| "空闲保活超时后应重发帧".to_string())?;
    assert_eq!(keepalive.sequence, 3);
    assert_eq!(scheduler.stats().keepalive_frames, 1);
    Ok(())
}

#[test]
fn rdm_packet_encode_decode_and_checksum_guard() -> Result<(), String> {
    let controller = RdmUid::parse_colon_hex("12AB:00000001").map_err(|e| e.to_string())?;
    let fixture = RdmUid::parse_colon_hex("5566:778899AA").map_err(|e| e.to_string())?;
    assert_eq!(controller.to_string(), "12AB:00000001");

    let packet = RdmPacket {
        destination_uid: fixture,
        source_uid: controller,
        transaction_number: 7,
        port_id_or_response_type: 1,
        message_count: 0,
        sub_device: 0,
        command_class: RdmCommandClass::GetCommand,
        pid: 0x00F0,
        parameter_data: vec![0x00, 0x01],
    };

    let wire = packet.encode().map_err(|e| e.to_string())?;
    let decoded = RdmPacket::decode(&wire).map_err(|e| e.to_string())?;
    assert_eq!(decoded, packet);

    let mut corrupted = wire;
    if let Some(last) = corrupted.last_mut() {
        *last ^= 0xFF;
    }
    let err = RdmPacket::decode(&corrupted)
        .err()
        .ok_or_else(|| "应拒绝校验和损坏的 RDM 报文".to_string())?;
    assert!(err.message_zh().contains("校验和"));
    Ok(())
}

#[test]
fn rdm_discovery_binary_search_finds_all_devices() -> Result<(), String> {
    let uid_a = RdmUid::new(0x1000, 0x0000_0001);
    let encoded = encode_discovery_response(uid_a);
    let decoded = decode_discovery_response(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, uid_a);

    let bus_devices = vec![
        RdmDiscoveredDevice {
            uid: RdmUid::new(0x1000, 0x0000_0001),
            dmx_start_address: Some(1),
            footprint: 4,
            label: "前排面光1".to_string(),
            model_id: 101,
            muted: false,
            last_seen_us: 1000,
        },
        RdmDiscoveredDevice {
            uid: RdmUid::new(0x1000, 0x0000_0002),
            dmx_start_address: Some(5),
            footprint: 4,
            label: "前排面光2".to_string(),
            model_id: 101,
            muted: false,
            last_seen_us: 1000,
        },
        RdmDiscoveredDevice {
            uid: RdmUid::new(0x7F00, 0xABCD_0010),
            dmx_start_address: Some(25),
            footprint: 16,
            label: "主光束灯".to_string(),
            model_id: 205,
            muted: false,
            last_seen_us: 1000,
        },
    ];

    let mut session = RdmDiscoverySession::new(RdmUid::new(0x0001, 0x0000_0001));
    let found = session
        .run_simulated_discovery(&bus_devices)
        .map_err(|e| e.to_string())?;
    assert_eq!(found.len(), 3);
    assert_eq!(session.muted_count(), 3);
    assert!(session.collisions_detected >= 2);
    assert!(session.devices().contains_key(&uid_a));
    Ok(())
}

#[test]
fn patch_table_conflict_detection_and_strict_mode() -> Result<(), String> {
    let mut table = PatchTable::new();
    let profile = FixtureProfile {
        profile_id: "wash-4ch".to_string(),
        manufacturer: "UnboundLight".to_string(),
        model: "RGBW-4".to_string(),
        footprint: 4,
        channels: vec![
            ChannelRole::Red,
            ChannelRole::Green,
            ChannelRole::Blue,
            ChannelRole::White,
        ],
    };
    table.register_profile(profile).map_err(|e| e.to_string())?;

    let uid1 = RdmUid::new(0x2000, 1);
    let uid2 = RdmUid::new(0x2000, 2);
    table
        .add_patch_strict(FixturePatch {
            fixture_id: "fx-1".to_string(),
            label: "洗墙灯1".to_string(),
            profile_id: "wash-4ch".to_string(),
            universe: 1,
            start_channel: 1,
            footprint: 4,
            rdm_uid: Some(uid1),
            inverted_pan: false,
            inverted_tilt: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let overlap_err = table
        .add_patch_strict(FixturePatch {
            fixture_id: "fx-2".to_string(),
            label: "洗墙灯2".to_string(),
            profile_id: "wash-4ch".to_string(),
            universe: 1,
            start_channel: 4,
            footprint: 4,
            rdm_uid: Some(uid2),
            inverted_pan: false,
            inverted_tilt: false,
            enabled: true,
        })
        .err()
        .ok_or_else(|| "严格模式应拒绝通道重叠".to_string())?;
    assert!(overlap_err.message_zh().contains("冲突"));

    table
        .add_patch(FixturePatch {
            fixture_id: "fx-3".to_string(),
            label: "冲突灯".to_string(),
            profile_id: "wash-4ch".to_string(),
            universe: 1,
            start_channel: 3,
            footprint: 4,
            rdm_uid: Some(uid1),
            inverted_pan: false,
            inverted_tilt: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let conflicts = table.detect_conflicts();
    assert!(
        conflicts
            .iter()
            .any(|c| c.kind == PatchConflictKind::AddressOverlap
                && c.severity == ConflictSeverity::Error)
    );
    assert!(
        conflicts
            .iter()
            .any(|c| c.kind == PatchConflictKind::DuplicateRdmUid
                && c.severity == ConflictSeverity::Error)
    );

    let audit = table.audit_universe(1).map_err(|e| e.to_string())?;
    assert_eq!(audit.used_channels, 6);
    assert_eq!(audit.overlap_channels, 2);

    let next_free = table
        .suggest_next_free_channel(1, 4)
        .map_err(|e| e.to_string())?;
    assert_eq!(next_free, Some(7));
    Ok(())
}

#[test]
fn patch_reconcile_with_rdm_and_apply_inverted_pan() -> Result<(), String> {
    let mut table = PatchTable::new();
    table
        .register_profile(FixtureProfile {
            profile_id: "spot-3ch".to_string(),
            manufacturer: "UnboundLight".to_string(),
            model: "Spot-3".to_string(),
            footprint: 3,
            channels: vec![ChannelRole::Dimmer, ChannelRole::Pan, ChannelRole::Tilt],
        })
        .map_err(|e| e.to_string())?;

    let uid_patched = RdmUid::new(0x3000, 10);
    let uid_orphan = RdmUid::new(0x3000, 99);
    table
        .add_patch_strict(FixturePatch {
            fixture_id: "spot-1".to_string(),
            label: "追光1".to_string(),
            profile_id: "spot-3ch".to_string(),
            universe: 1,
            start_channel: 10,
            footprint: 3,
            rdm_uid: Some(uid_patched),
            inverted_pan: true,
            inverted_tilt: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let mut frame = DmxFrame::dimmer(1).map_err(|e| e.to_string())?;
    table
        .apply_fixture_values("spot-1", &[255, 20, 80], &mut frame)
        .map_err(|e| e.to_string())?;
    assert_eq!(frame.get_channel(10).map_err(|e| e.to_string())?, 255);
    assert_eq!(frame.get_channel(11).map_err(|e| e.to_string())?, 235);
    assert_eq!(frame.get_channel(12).map_err(|e| e.to_string())?, 80);

    let mut discovered = BTreeMap::new();
    discovered.insert(
        uid_patched,
        RdmDiscoveredDevice {
            uid: uid_patched,
            dmx_start_address: Some(15),
            footprint: 3,
            label: "追光1".to_string(),
            model_id: 1,
            muted: true,
            last_seen_us: 2000,
        },
    );
    discovered.insert(
        uid_orphan,
        RdmDiscoveredDevice {
            uid: uid_orphan,
            dmx_start_address: Some(30),
            footprint: 4,
            label: "未配接灯".to_string(),
            model_id: 2,
            muted: true,
            last_seen_us: 2000,
        },
    );

    let findings = table.reconcile_with_rdm(1, &discovered);
    assert!(
        findings
            .iter()
            .any(|f| f.kind == PatchConflictKind::RdmAddressMismatch)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == PatchConflictKind::OrphanRdmDevice)
    );
    Ok(())
}
