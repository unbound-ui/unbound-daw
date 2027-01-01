use super::*;

fn sample_addr() -> Result<ArtNetAddress, CueSyncError> {
    ArtNetAddress::new(1, 2, 3)
}

#[test]
fn protocol_accessors_match_standards() {
    assert_eq!(dmx_channel_count(), 512);
    assert_eq!(dmx_max_refresh_hz(), 44);
    assert_eq!(artnet_udp_port(), 6454);
    assert_eq!(artnet_protocol_version(), 14);
    assert_eq!(default_sync_tolerance_us(), 2_000);
    assert_eq!(default_resync_threshold_us(), 20_000);
}

#[test]
fn artnet_address_roundtrip_and_bounds() -> Result<(), CueSyncError> {
    let addr = sample_addr()?;
    let packed = addr.port_address();
    let unpacked = ArtNetAddress::from_port_address(packed)?;
    assert_eq!(unpacked, addr);

    assert_eq!(
        ArtNetAddress::new(128, 0, 0),
        Err(CueSyncError::InvalidArtNetNet(128))
    );
    assert_eq!(
        ArtNetAddress::new(0, 16, 0),
        Err(CueSyncError::InvalidArtNetSubNet(16))
    );
    assert_eq!(
        ArtNetAddress::new(0, 0, 16),
        Err(CueSyncError::InvalidArtNetUniverse(16))
    );
    assert_eq!(
        ArtNetAddress::from_port_address(0x8000),
        Err(CueSyncError::InvalidPortAddress(0x8000))
    );
    Ok(())
}

#[test]
fn dmx_channel_range_validation_and_overlap() -> Result<(), CueSyncError> {
    let a = DmxChannelRange::new(1, 16)?;
    let b = DmxChannelRange::new(16, 8)?;
    let c = DmxChannelRange::new(24, 4)?;
    assert!(a.contains(1));
    assert!(a.contains(16));
    assert!(!a.contains(17));
    assert!(a.overlaps(&b));
    assert!(!a.overlaps(&c));
    assert!(DmxChannelRange::new(0, 4).is_err());
    assert!(DmxChannelRange::new(500, 14).is_err());
    Ok(())
}

#[test]
fn timecode_roundtrip_non_drop_and_drop_frame() -> Result<(), CueSyncError> {
    let tc25 = SmpteTimecode::new(1, 23, 45, 12, TimecodeRate::Fps25)?;
    let frames25 = tc25.to_total_frames()?;
    let rebuilt25 = SmpteTimecode::from_total_frames(frames25, TimecodeRate::Fps25)?;
    assert_eq!(rebuilt25, tc25);
    assert_eq!(tc25.to_string(), "01:23:45:12");

    let tc_df = SmpteTimecode::new(0, 1, 0, 2, TimecodeRate::Fps2997Drop)?;
    let frames_df = tc_df.to_total_frames()?;
    assert_eq!(frames_df, 1800);
    let rebuilt_df = SmpteTimecode::from_total_frames(frames_df, TimecodeRate::Fps2997Drop)?;
    assert_eq!(rebuilt_df, tc_df);
    assert_eq!(tc_df.to_string(), "00:01:00;02");

    let invalid_df = SmpteTimecode::new(0, 1, 0, 0, TimecodeRate::Fps2997Drop);
    assert_eq!(
        invalid_df,
        Err(CueSyncError::InvalidDropFrameTimecode {
            minutes: 1,
            seconds: 0,
            frames: 0,
        })
    );

    let tc_df_10 = SmpteTimecode::new(0, 10, 0, 0, TimecodeRate::Fps2997Drop)?;
    assert_eq!(tc_df_10.to_string(), "00:10:00;00");
    Ok(())
}

#[test]
fn fade_curves_boundaries_and_validation() -> Result<(), CueSyncError> {
    assert_eq!(DmxFadeCurve::Linear.apply(0)?, 0);
    assert_eq!(DmxFadeCurve::Linear.apply(500)?, 500);
    assert_eq!(DmxFadeCurve::Linear.apply(1000)?, 1000);
    assert_eq!(DmxFadeCurve::QuadraticIn.apply(500)?, 250);
    assert_eq!(DmxFadeCurve::QuadraticOut.apply(500)?, 750);
    assert_eq!(DmxFadeCurve::SCurve.apply(500)?, 500);
    assert_eq!(DmxFadeCurve::SnapStart.apply(0)?, 0);
    assert_eq!(DmxFadeCurve::SnapStart.apply(1)?, 1000);
    assert_eq!(DmxFadeCurve::SnapEnd.apply(999)?, 0);
    assert_eq!(DmxFadeCurve::SnapEnd.apply(1000)?, 1000);
    assert_eq!(
        DmxFadeCurve::Linear.apply(1001),
        Err(CueSyncError::InvalidFadeProgress(1001))
    );
    Ok(())
}

#[test]
fn artnet_dmx_and_sync_packet_codec() -> Result<(), CueSyncError> {
    let addr = sample_addr()?;
    let payload = vec![255u8, 128, 64, 0];
    let packet = ArtNetDmxPacket::new(42, 1, addr, payload.clone())?;
    let wire = packet.encode()?;
    assert_eq!(wire.len(), 18 + payload.len());
    let decoded = ArtNetDmxPacket::decode(&wire)?;
    assert_eq!(decoded, packet);

    let sync_wire = encode_artnet_sync_packet();
    assert_eq!(decode_artnet_sync_packet(&sync_wire), Ok(()));

    let mut bad_header = wire.clone();
    bad_header[0] = b'X';
    assert_eq!(
        ArtNetDmxPacket::decode(&bad_header),
        Err(CueSyncError::InvalidArtNetHeader)
    );
    assert!(ArtNetDmxPacket::new(0, 0, addr, vec![1, 2, 3]).is_err());
    assert!(ArtNetDmxPacket::decode(&wire[..10]).is_err());
    Ok(())
}

#[test]
fn universe_htp_ltp_and_blackout_behavior() -> Result<(), CueSyncError> {
    let addr = sample_addr()?;
    let mut state = DmxUniverseState::new(addr);
    state.apply_channel(DmxChannelValue::new(1, 200, DmxMergeMode::Htp)?)?;
    state.apply_channel(DmxChannelValue::new(1, 120, DmxMergeMode::Htp)?)?;
    assert_eq!(state.slots[0], 200);

    state.apply_channel(DmxChannelValue::new(2, 180, DmxMergeMode::Ltp)?)?;
    state.apply_channel(DmxChannelValue::new(2, 50, DmxMergeMode::Ltp)?)?;
    assert_eq!(state.slots[1], 50);

    state.blackout();
    assert!(state.slots.iter().all(|&v| v == 0));
    Ok(())
}

#[test]
fn cue_list_scheduling_conflict_and_frame_render() -> Result<(), CueSyncError> {
    let addr = sample_addr()?;
    let tc = SmpteTimecode::new(0, 0, 10, 0, TimecodeRate::Fps25)?;
    let mut list = CueListSpec::new();

    list.add_cue(LightingCue {
        id: 1,
        name: "主歌暖光".to_string(),
        trigger: CueTriggerSource::Timecode(tc),
        universe: addr,
        fade_in_ms: 1000,
        fade_out_ms: 500,
        curve: DmxFadeCurve::Linear,
        priority: CuePriority::Normal,
        channels: vec![DmxChannelValue::new(1, 200, DmxMergeMode::Ltp)?],
    })?;

    list.add_cue(LightingCue {
        id: 2,
        name: "副歌强光".to_string(),
        trigger: CueTriggerSource::Timecode(tc),
        universe: addr,
        fade_in_ms: 0,
        fade_out_ms: 200,
        curve: DmxFadeCurve::Linear,
        priority: CuePriority::High,
        channels: vec![DmxChannelValue::new(1, 255, DmxMergeMode::Ltp)?],
    })?;

    let due = list.due_cues_at_timecode(tc, 2_000)?;
    assert_eq!(due, vec![2, 1]);

    let metrics = list.metrics();
    assert_eq!(metrics.total_cues, 2);
    assert_eq!(metrics.universe_count, 1);
    assert_eq!(metrics.conflict_count, 1);

    let mut triggered = BTreeMap::new();
    triggered.insert(1, 10_000_000);
    let half = list.render_universe_frame(addr, 10_500_000, &triggered, false)?;
    assert_eq!(half.slots[0], 100);

    triggered.insert(2, 10_500_000);
    let high = list.render_universe_frame(addr, 10_500_000, &triggered, false)?;
    assert_eq!(high.slots[0], 255);

    let dark = list.render_universe_frame(addr, 10_500_000, &triggered, true)?;
    assert_eq!(dark.slots[0], 0);
    Ok(())
}

#[test]
fn timecode_sync_report_drift_thresholds() {
    let ok_report = TimecodeSyncReport::evaluate(1_000_000, 1_001_500, 2_000, 20_000);
    assert!(ok_report.in_sync);
    assert!(!ok_report.needs_resync);
    assert_eq!(ok_report.drift_us, 1_500);

    let late_report = TimecodeSyncReport::evaluate(1_000_000, 975_000, 2_000, 20_000);
    assert!(!late_report.in_sync);
    assert!(late_report.needs_resync);
    assert_eq!(late_report.drift_us, -25_000);
}

#[test]
fn chinese_error_messages_and_duplicate_checks() -> Result<(), CueSyncError> {
    let err = CueSyncError::InvalidDmxChannel(999);
    let msg = err.to_string();
    assert!(msg.contains("DMX512"));
    assert!(msg.contains("通道号"));

    let addr = sample_addr()?;
    let cue = LightingCue {
        id: 10,
        name: "重复通道校验".to_string(),
        trigger: CueTriggerSource::ManualFollow { delay_ms: 100 },
        universe: addr,
        fade_in_ms: 0,
        fade_out_ms: 0,
        curve: DmxFadeCurve::Linear,
        priority: CuePriority::Normal,
        channels: vec![
            DmxChannelValue::new(5, 100, DmxMergeMode::Htp)?,
            DmxChannelValue::new(5, 200, DmxMergeMode::Htp)?,
        ],
    };
    assert_eq!(
        cue.validate(),
        Err(CueSyncError::DuplicateDmxChannel {
            cue_id: 10,
            channel: 5,
        })
    );
    Ok(())
}
