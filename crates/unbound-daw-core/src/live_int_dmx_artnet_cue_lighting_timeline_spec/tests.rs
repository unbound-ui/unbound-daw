use super::*;

#[test]
fn universe_address_roundtrip_and_bounds() {
    let addr = match DmxUniverseAddress::new(3, 12, 7) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let port = addr.port_address();
    let decoded = match DmxUniverseAddress::from_port_address(port) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(addr, decoded);
    assert_eq!(addr.net(), 3);
    assert_eq!(addr.subnet(), 12);
    assert_eq!(addr.universe(), 7);
    assert_eq!(addr.sub_uni_byte(), (12 << 4) | 7);

    assert!(matches!(
        DmxUniverseAddress::new(128, 0, 0),
        Err(DmxError::NetOutOfRange(128))
    ));
    assert!(matches!(
        DmxUniverseAddress::new(0, 16, 0),
        Err(DmxError::SubnetOutOfRange(16))
    ));
    assert!(matches!(
        DmxUniverseAddress::new(0, 0, 16),
        Err(DmxError::UniverseOutOfRange(16))
    ));
    assert!(matches!(
        DmxUniverseAddress::from_port_address(0x8000),
        Err(DmxError::PortAddressOutOfRange(0x8000))
    ));
}

#[test]
fn channel_and_patch_map_conflict_detection() {
    assert!(matches!(
        DmxChannel::new(0),
        Err(DmxError::ChannelOutOfRange(0))
    ));
    assert!(matches!(
        DmxChannel::new(513),
        Err(DmxError::ChannelOutOfRange(513))
    ));
    let ch1 = match DmxChannel::new(1) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(ch1.zero_based(), 0);

    let mut patch_map = UniversePatchMap::new();
    let mut dims = BTreeSet::new();
    dims.insert(1);
    let f1 = FixturePatch {
        fixture_id: "wash-1".to_string(),
        start_channel: ch1,
        footprint: 8,
        dimmer_channels: dims,
    };
    assert!(patch_map.add_fixture(f1).is_ok());
    assert_eq!(patch_map.owner_of(8), Some("wash-1"));
    assert_eq!(patch_map.owner_of(9), None);

    let ch5 = match DmxChannel::new(5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let overlap = FixturePatch {
        fixture_id: "spot-1".to_string(),
        start_channel: ch5,
        footprint: 4,
        dimmer_channels: BTreeSet::new(),
    };
    assert!(matches!(
        patch_map.add_fixture(overlap),
        Err(DmxError::FixtureOverlap { channel: 5, .. })
    ));

    let ch510 = match DmxChannel::new(510) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let overflow = FixturePatch {
        fixture_id: "beam-edge".to_string(),
        start_channel: ch510,
        footprint: 4,
        dimmer_channels: BTreeSet::new(),
    };
    assert!(matches!(
        patch_map.add_fixture(overflow),
        Err(DmxError::FixtureRangeOverflow { .. })
    ));
}

#[test]
fn artdmx_encode_decode_roundtrip_and_odd_padding() {
    let addr = match DmxUniverseAddress::new(1, 2, 3) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut frame = DmxFrame::new();
    assert!(frame.set_slot(1, 255).is_ok());
    assert!(frame.set_slot(2, 128).is_ok());
    assert!(frame.set_slot(3, 64).is_ok());

    let pkt = match ArtDmxPacket::from_frame(addr, 42, 1, &frame, 3) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(pkt.data.len(), 4);
    assert_eq!(pkt.data, vec![255, 128, 64, 0]);

    let encoded = match pkt.encode() {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(&encoded[0..8], b"Art-Net\0");
    assert_eq!(&encoded[8..10], &[0x00, 0x50]);
    assert_eq!(encoded.len(), 22);

    let decoded = match ArtDmxPacket::decode(&encoded) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(decoded, pkt);

    let mut bad = encoded.clone();
    bad[0] = b'X';
    assert!(matches!(
        ArtDmxPacket::decode(&bad),
        Err(DmxError::InvalidArtNetHeader)
    ));
}

#[test]
fn htp_and_ltp_merge_arbitration() {
    let mut arbiter = MergeArbiter::new(MergeMode::Htp);
    assert!(arbiter.set_channel_mode(2, MergeMode::Ltp).is_ok());

    let mut v1 = BTreeMap::new();
    v1.insert(1, 200);
    v1.insert(2, 40);
    let l1 = DmxLayer {
        source_id: "cue-a".to_string(),
        priority: 10,
        timestamp_us: 100,
        values: v1,
    };

    let mut v2 = BTreeMap::new();
    v2.insert(1, 120);
    v2.insert(2, 190);
    let l2 = DmxLayer {
        source_id: "cue-b".to_string(),
        priority: 10,
        timestamp_us: 200,
        values: v2,
    };

    let (frame, traces) = match arbiter.merge_layers(&[l1, l2]) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(frame.get_slot(1).ok(), Some(200));
    assert_eq!(frame.get_slot(2).ok(), Some(190));
    assert_eq!(
        traces.get(&1).map(|t| t.winning_source.as_str()),
        Some("cue-a")
    );
    assert_eq!(
        traces.get(&2).map(|t| t.winning_source.as_str()),
        Some("cue-b")
    );
}

#[test]
fn blackout_emergency_fade_and_protected_channels() {
    let mut frame = DmxFrame::new();
    assert!(frame.set_slot(1, 200).is_ok());
    assert!(frame.set_slot(10, 180).is_ok());

    let mut blackout = BlackoutController::new();
    assert!(blackout.protect_channel(10).is_ok());

    blackout.trigger_emergency(&frame);
    assert_eq!(blackout.state(), &BlackoutState::EmergencyActive);
    let mut cut = frame.clone();
    blackout.apply(&mut cut, 4.0);
    assert_eq!(cut.get_slot(1).ok(), Some(0));
    assert_eq!(cut.get_slot(10).ok(), Some(180));

    let restored = blackout.release();
    assert_eq!(restored.as_ref(), Some(&frame));
    assert_eq!(blackout.state(), &BlackoutState::Normal);

    assert!(blackout.trigger_fade_out(4.0, 2.0, &frame).is_ok());
    let mut mid = frame.clone();
    blackout.apply(&mut mid, 5.0);
    assert_eq!(mid.get_slot(1).ok(), Some(100));
    assert_eq!(mid.get_slot(10).ok(), Some(180));
}

#[test]
fn beat_synced_timeline_and_fade_curves() {
    assert!((FadeCurve::Linear.evaluate(0.5) - 0.5).abs() < 1e-9);
    assert!((FadeCurve::EaseInQuad.evaluate(0.5) - 0.25).abs() < 1e-9);
    assert!((FadeCurve::EaseOutQuad.evaluate(0.5) - 0.75).abs() < 1e-9);
    assert!((FadeCurve::EaseInOutSmoothstep.evaluate(0.5) - 0.5).abs() < 1e-9);
    assert!((FadeCurve::SCurveLog.evaluate(0.5) - 0.5).abs() < 1e-9);
    assert_eq!(FadeCurve::Snap.evaluate(0.99), 0.0);
    assert_eq!(FadeCurve::Snap.evaluate(1.0), 1.0);

    let addr = match DmxUniverseAddress::new(0, 0, 1) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut targets = BTreeMap::new();
    targets.insert(1, 200);
    let mut timeline = CueListTimeline::new();
    let cue = CuePoint {
        cue_id: "intro".to_string(),
        name: "开场渐亮".to_string(),
        universe: addr,
        trigger_beat: 4.0,
        fade_in_beats: 4.0,
        hold_beats: 8.0,
        priority: 50,
        curve: FadeCurve::Linear,
        targets,
    };
    assert!(timeline.add_cue(cue).is_ok());

    let arbiter = MergeArbiter::new(MergeMode::Htp);
    let gm = match GrandMaster::new(0.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dims = BTreeSet::new();
    dims.insert(1);
    let blackout = BlackoutController::new();

    let eval = match timeline.evaluate_at_beat(6.0, 120.0, 7, &arbiter, gm, &dims, &blackout) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((eval.time_seconds - 3.0).abs() < 1e-9);
    assert!(eval.active_cues.contains("intro"));
    assert_eq!(
        eval.frames.get(&addr).and_then(|f| f.get_slot(1).ok()),
        Some(50)
    );
    assert_eq!(eval.packets.len(), 1);
    assert_eq!(eval.packets[0].sequence, 7);
    assert_eq!(eval.packets[0].data[0], 50);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = DmxError::ChannelOutOfRange(999);
    let msg = format!("{err}");
    assert!(msg.contains("通道号"));
    assert!(msg.contains("999"));
    assert!(matches!(
        beats_to_seconds(1.0, 0.0),
        Err(DmxError::InvalidBpm(_))
    ));
}
