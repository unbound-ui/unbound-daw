use super::*;

#[test]
fn universe_multicast_ipv4_and_validation() -> Result<(), SacnBridgeError> {
    assert_eq!(sacn_default_udp_port(), 5568);
    assert_eq!(sacn_discovery_universe_id(), 64214);
    assert_eq!(sacn_dmx_slot_capacity(), 512);
    assert_eq!(sacn_max_priority_value(), 200);
    assert_eq!(sacn_null_start_code(), 0x00);
    assert_eq!(sacn_per_address_priority_start_code(), 0xDD);

    let u1 = UniverseId::new(1)?;
    assert_eq!(u1.multicast_ipv4(), [239, 255, 0, 1]);
    let u258 = UniverseId::new(0x0102)?;
    assert_eq!(u258.multicast_ipv4(), [239, 255, 1, 2]);
    let u_max = UniverseId::new(63999)?;
    assert_eq!(u_max.multicast_ipv4(), [239, 255, 249, 255]);

    assert!(UniverseId::new(0).is_err());
    assert!(UniverseId::new(64000).is_err());
    assert!(SacnPriority::new(201).is_err());
    assert!(DmxSlot::new(0).is_err());
    assert!(DmxSlot::new(513).is_err());
    assert!(SlotRange::new(DmxSlot::new(510)?, 4).is_err());
    assert!(SourceCid::new([0u8; 16]).is_err());

    let msg = format!("{}", SacnBridgeError::InvalidUniverse(0));
    assert!(msg.contains("无效"));
    Ok(())
}

#[test]
fn e131_data_packet_roundtrip_and_corruption_guards() -> Result<(), SacnBridgeError> {
    let cid = SourceCid::from_seed(42);
    let universe = UniverseId::new(7)?;
    let packet = SacnDataPacket::new(
        cid,
        "Unbound-DAW Stage Rig".to_string(),
        SacnPriority::new(110)?,
        0,
        25,
        PacketOptions {
            preview_data: true,
            stream_terminated: false,
            force_synchronization: false,
        },
        universe,
        StartCode::Dmx512Null,
        vec![255, 128, 64, 0, 19],
    )?;

    let wire = encode_data_packet(&packet)?;
    assert_eq!(wire.len(), 126 + 5);
    let decoded = decode_data_packet(&wire)?;
    assert_eq!(decoded, packet);

    let mut bad_id = wire.clone();
    bad_id[6] = b'X';
    assert!(matches!(
        decode_data_packet(&bad_id),
        Err(SacnBridgeError::InvalidAcnIdentifier)
    ));

    let mut bad_len = wire.clone();
    bad_len.pop();
    assert!(decode_data_packet(&bad_len).is_err());

    let mut bad_start_code = wire;
    bad_start_code[125] = 0x55;
    assert!(matches!(
        decode_data_packet(&bad_start_code),
        Err(SacnBridgeError::InvalidStartCode(0x55))
    ));
    Ok(())
}

#[test]
fn sequence_number_evaluation_handles_wraparound() {
    assert_eq!(evaluate_sequence_number(10, 11), SequenceDecision::Accepted);
    assert_eq!(evaluate_sequence_number(255, 0), SequenceDecision::Accepted);
    assert_eq!(
        evaluate_sequence_number(10, 10),
        SequenceDecision::DroppedOutOfOrder
    );
    assert_eq!(
        evaluate_sequence_number(10, 5),
        SequenceDecision::DroppedOutOfOrder
    );
    assert_eq!(
        evaluate_sequence_number(10, 15),
        SequenceDecision::AcceptedAfterGap
    );
}

#[test]
fn universe_merger_htp_priority_pap_and_termination() -> Result<(), SacnBridgeError> {
    let universe = UniverseId::new(1)?;
    let mut merger = UniverseMerger::new(universe, MergePolicy::PriorityThenHtp, true, true);
    let cid_a = SourceCid::from_seed(1);
    let cid_b = SourceCid::from_seed(2);

    let pkt_a = SacnDataPacket::new(
        cid_a,
        "Console A".to_string(),
        SacnPriority::new(100)?,
        0,
        1,
        PacketOptions::normal(),
        universe,
        StartCode::Dmx512Null,
        vec![200, 50, 100],
    )?;
    let pkt_b = SacnDataPacket::new(
        cid_b,
        "Console B".to_string(),
        SacnPriority::new(120)?,
        0,
        1,
        PacketOptions::normal(),
        universe,
        StartCode::Dmx512Null,
        vec![10, 220, 80],
    )?;
    let pkt_preview = SacnDataPacket::new(
        SourceCid::from_seed(3),
        "Preview".to_string(),
        SacnPriority::new(200)?,
        0,
        1,
        PacketOptions {
            preview_data: true,
            stream_terminated: false,
            force_synchronization: false,
        },
        universe,
        StartCode::Dmx512Null,
        vec![255, 255, 255],
    )?;

    assert_eq!(
        merger.ingest_packet(&pkt_a, 100)?,
        SequenceDecision::Accepted
    );
    assert_eq!(
        merger.ingest_packet(&pkt_b, 110)?,
        SequenceDecision::Accepted
    );
    assert_eq!(
        merger.ingest_packet(&pkt_preview, 120)?,
        SequenceDecision::DroppedOutOfOrder
    );
    let merged = merger.merge()?;
    assert_eq!(merged.active_slice(), &[10, 220, 80]);

    let pap_b = SacnDataPacket::new(
        cid_b,
        "Console B".to_string(),
        SacnPriority::new(120)?,
        0,
        2,
        PacketOptions::normal(),
        universe,
        StartCode::PerAddressPriority,
        vec![0, 150, 90],
    )?;
    merger.ingest_packet(&pap_b, 130)?;
    let merged_pap = merger.merge()?;
    assert_eq!(merged_pap.active_slice(), &[200, 220, 100]);

    let term_b = SacnDataPacket::new(
        cid_b,
        "Console B".to_string(),
        SacnPriority::new(120)?,
        0,
        3,
        PacketOptions {
            preview_data: false,
            stream_terminated: true,
            force_synchronization: false,
        },
        universe,
        StartCode::Dmx512Null,
        vec![0, 0, 0],
    )?;
    merger.ingest_packet(&term_b, 140)?;
    assert_eq!(merger.active_source_count(), 1);
    assert_eq!(merger.merge()?.active_slice(), &[200, 50, 100]);

    assert_eq!(merger.prune_expired(5000, 2500), 1);
    assert_eq!(merger.active_source_count(), 0);
    Ok(())
}

#[test]
fn cue_bridge_fade_rate_limit_master_blackout_and_seek() -> Result<(), SacnBridgeError> {
    let mut bridge = LightingCueBridge::new(stage_concert_preset(99))?;
    let u1 = UniverseId::new(1)?;
    bridge.register_universe(u1, 8)?;
    bridge.register_fixture(FixturePatch {
        fixture_id: 1,
        name: "主光灯 1".to_string(),
        universe: u1,
        range: SlotRange::new(DmxSlot::new(1)?, 4)?,
        master_dimmer_offset: Some(0),
    })?;
    assert!(matches!(
        bridge.register_fixture(FixturePatch {
            fixture_id: 2,
            name: "重叠灯具".to_string(),
            universe: u1,
            range: SlotRange::new(DmxSlot::new(4)?, 2)?,
            master_dimmer_offset: None,
        }),
        Err(SacnBridgeError::FixturePatchOverlap {
            universe: 1,
            slot: 4
        })
    ));

    bridge.append_cue(LightingCue {
        cue_id: 10,
        name: "前奏渐亮".to_string(),
        trigger_tick: 960,
        fade_duration_ms: 1000,
        curve: FadeCurve::Linear,
        targets: vec![
            SlotCueTarget {
                universe: u1,
                slot: DmxSlot::new(1)?,
                value: 200,
                dimmer_scaled: true,
            },
            SlotCueTarget {
                universe: u1,
                slot: DmxSlot::new(2)?,
                value: 100,
                dimmer_scaled: false,
            },
        ],
    })?;
    bridge.append_cue(LightingCue {
        cue_id: 20,
        name: "副歌全亮".to_string(),
        trigger_tick: 3840,
        fade_duration_ms: 0,
        curve: FadeCurve::SnapStart,
        targets: vec![SlotCueTarget {
            universe: u1,
            slot: DmxSlot::new(1)?,
            value: 255,
            dimmer_scaled: true,
        }],
    })?;

    assert_eq!(bridge.advance_to(960, 1000)?, 1);
    let pkts_start = bridge.build_tx_packets(1000)?;
    assert_eq!(pkts_start.len(), 1);
    assert_eq!(pkts_start[0].values[0], 0);

    assert_eq!(bridge.advance_to(1200, 1500)?, 0);
    assert_eq!(bridge.universe_slot_value(u1, DmxSlot::new(1)?), Some(100));
    assert_eq!(bridge.universe_slot_value(u1, DmxSlot::new(2)?), Some(50));

    bridge.set_grand_master(128);
    let pkts_mid = bridge.build_tx_packets(1500)?;
    assert_eq!(pkts_mid.len(), 1);
    assert_eq!(pkts_mid[0].values[0], 50);
    assert_eq!(pkts_mid[0].values[1], 50);

    assert!(bridge.build_tx_packets(1510)?.is_empty());
    let pkts_keepalive = bridge.build_tx_packets(2400)?;
    assert_eq!(pkts_keepalive.len(), 1);

    bridge.set_blackout(true);
    let pkts_blackout = bridge.build_tx_packets(2500)?;
    assert_eq!(pkts_blackout[0].values, vec![0; 8]);
    bridge.set_blackout(false);

    assert_eq!(bridge.seek_to_tick(3840, 2600)?, 2);
    assert_eq!(bridge.universe_slot_value(u1, DmxSlot::new(1)?), Some(255));
    let report = bridge.audit_report();
    assert_eq!(report.universe_count, 1);
    assert_eq!(report.fixture_count, 1);
    assert_eq!(report.cue_count, 2);
    assert_eq!(report.active_fade_count, 0);
    assert!(report.fingerprint != 0);

    let term = bridge.build_termination_packets()?;
    assert_eq!(term.len(), 1);
    assert!(term[0].options.stream_terminated);
    Ok(())
}

#[test]
fn presets_validate_and_curve_endpoints_match() -> Result<(), SacnBridgeError> {
    stage_concert_preset(1).validate()?;
    theater_rehearsal_preset(2).validate()?;
    club_synced_preset(3).validate()?;

    for curve in [
        FadeCurve::Linear,
        FadeCurve::EqualPowerApprox,
        FadeCurve::EaseInOutQuadratic,
        FadeCurve::SnapStart,
        FadeCurve::SnapEnd,
    ] {
        assert_eq!(curve.interpolate(20, 240, 1000), 240);
    }
    assert_eq!(FadeCurve::Linear.interpolate(20, 240, 0), 20);
    assert_eq!(FadeCurve::SnapStart.interpolate(20, 240, 0), 240);
    assert_eq!(FadeCurve::SnapEnd.interpolate(20, 240, 500), 20);
    assert_eq!(FadeCurve::EaseInOutQuadratic.interpolate(0, 200, 500), 100);
    Ok(())
}
