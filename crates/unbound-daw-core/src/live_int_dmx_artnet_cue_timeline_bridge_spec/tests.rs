use super::{
    ArtDmxPacket, ArtNetUniverseAddress, CueTargetValue, DmxArtnetBridgeError,
    DmxArtnetCueTimelineBridge, DmxChannel, DmxMergeMode, FadeCurveKind, FixtureAttributePatch,
    FixtureChannelRole, LightingCue, LightingFixturePatch, TimelineCueTrigger,
    TriggerExecutionState,
};

fn build_rgb_dimmer_fixture(
    id: &str,
    universe: ArtNetUniverseAddress,
    start: u16,
) -> Result<LightingFixturePatch, DmxArtnetBridgeError> {
    let patch = LightingFixturePatch::new(
        id,
        format!("舞台灯-{id}"),
        universe,
        DmxChannel::new(start)?,
        4,
    )?
    .with_attribute(FixtureAttributePatch {
        role: FixtureChannelRole::Dimmer,
        offset: 0,
        default_value: 0,
        inverted: false,
        merge_mode: DmxMergeMode::Htp,
    })?
    .with_attribute(FixtureAttributePatch {
        role: FixtureChannelRole::Red,
        offset: 1,
        default_value: 0,
        inverted: false,
        merge_mode: DmxMergeMode::Ltp,
    })?
    .with_attribute(FixtureAttributePatch {
        role: FixtureChannelRole::Green,
        offset: 2,
        default_value: 0,
        inverted: false,
        merge_mode: DmxMergeMode::Ltp,
    })?
    .with_attribute(FixtureAttributePatch {
        role: FixtureChannelRole::Blue,
        offset: 3,
        default_value: 0,
        inverted: false,
        merge_mode: DmxMergeMode::Ltp,
    })?;
    Ok(patch)
}

#[test]
fn universe_address_roundtrip_and_bounds() {
    let addr = ArtNetUniverseAddress::new(3, 5, 12);
    assert!(addr.is_ok());
    let addr = match addr {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(addr.sub_uni(), 0x5c);
    let port = addr.to_port_address();
    assert_eq!(port, 0x035c);
    assert_eq!(ArtNetUniverseAddress::from_port_address(port), Ok(addr));
    assert_eq!(
        ArtNetUniverseAddress::new(128, 0, 0),
        Err(DmxArtnetBridgeError::InvalidNet { net: 128 })
    );
    assert_eq!(
        ArtNetUniverseAddress::new(0, 16, 0),
        Err(DmxArtnetBridgeError::InvalidSubNet { subnet: 16 })
    );
    assert_eq!(
        ArtNetUniverseAddress::new(0, 0, 16),
        Err(DmxArtnetBridgeError::InvalidUniverse { universe: 16 })
    );
    assert_eq!(
        ArtNetUniverseAddress::from_port_address(0x8000),
        Err(DmxArtnetBridgeError::InvalidPortAddress {
            port_address: 0x8000
        })
    );
}

#[test]
fn fixture_patch_rejects_overlap_and_oob() {
    let uni = match ArtNetUniverseAddress::new(0, 0, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        DmxChannel::new(0),
        Err(DmxArtnetBridgeError::InvalidDmxChannel { channel: 0 })
    ));
    assert!(matches!(
        DmxChannel::new(513),
        Err(DmxArtnetBridgeError::InvalidDmxChannel { channel: 513 })
    ));
    let oob_start = match DmxChannel::new(510) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        LightingFixturePatch::new("f-oob", "越界灯", uni, oob_start, 4),
        Err(DmxArtnetBridgeError::FixtureOutOfBounds { .. })
    ));

    let mut bridge = match DmxArtnetCueTimelineBridge::new(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let f1 = match build_rgb_dimmer_fixture("f1", uni, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let f2 = match build_rgb_dimmer_fixture("f2", uni, 4) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(bridge.register_fixture(f1).is_ok());
    assert!(matches!(
        bridge.register_fixture(f2),
        Err(DmxArtnetBridgeError::ChannelOverlap { channel: 4, .. })
    ));
    let occupied = bridge.occupied_channels(uni);
    assert_eq!(occupied.len(), 4);
    assert!(occupied.contains(&1));
    assert!(occupied.contains(&4));
}

#[test]
fn fade_curves_are_monotonic_and_bounded() {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::EaseInQuad,
        FadeCurveKind::EaseOutQuad,
        FadeCurveKind::SmoothStep,
        FadeCurveKind::Snap,
    ];
    for curve in curves {
        assert_eq!(curve.evaluate_ppm(0), 0);
        assert_eq!(curve.evaluate_ppm(1_000_000), 1_000_000);
        let q1 = curve.evaluate_ppm(250_000);
        let q2 = curve.evaluate_ppm(500_000);
        let q3 = curve.evaluate_ppm(750_000);
        assert!(q1 <= q2 && q2 <= q3);
    }
    assert_eq!(FadeCurveKind::EaseInQuad.evaluate_ppm(500_000), 250_000);
    assert_eq!(FadeCurveKind::EaseOutQuad.evaluate_ppm(500_000), 750_000);
    assert_eq!(FadeCurveKind::Snap.evaluate_ppm(999_999), 0);
}

#[test]
fn timeline_cue_lifecycle_and_master_dimmer() {
    let uni = match ArtNetUniverseAddress::new(0, 1, 2) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bridge = match DmxArtnetCueTimelineBridge::new(1_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let fixture = match build_rgb_dimmer_fixture("wash-1", uni, 10) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(bridge.register_fixture(fixture).is_ok());

    let cue = LightingCue {
        cue_id: "intro".to_string(),
        name: "开场暖光".to_string(),
        priority: 10,
        fade_in_ms: 1_000,
        hold_ms: 2_000,
        fade_out_ms: 1_000,
        curve: FadeCurveKind::Linear,
        targets: vec![
            CueTargetValue {
                fixture_id: "wash-1".to_string(),
                role: FixtureChannelRole::Dimmer,
                value: 200,
                override_merge: None,
            },
            CueTargetValue {
                fixture_id: "wash-1".to_string(),
                role: FixtureChannelRole::Red,
                value: 255,
                override_merge: None,
            },
        ],
    };
    assert!(bridge.register_cue(cue).is_ok());
    assert!(
        bridge
            .schedule_trigger(TimelineCueTrigger {
                trigger_id: "trig-1".to_string(),
                cue_id: "intro".to_string(),
                position_samples: 1_000,
                enabled: true,
                label: "第一小节".to_string(),
            })
            .is_ok()
    );

    let r_pending = match bridge.evaluate_at_sample(500) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        r_pending.active_triggers.get("trig-1"),
        Some(&TriggerExecutionState::Pending)
    );

    let r_fade_in = match bridge.evaluate_at_sample(1_500) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        r_fade_in.active_triggers.get("trig-1"),
        Some(&TriggerExecutionState::FadingIn)
    );
    let snap = bridge.universe_snapshot(uni);
    assert!(snap.is_some());
    if let Some(buf) = snap {
        assert_eq!(buf[9], 100);
        assert_eq!(buf[10], 127);
    }

    bridge.set_master_dimmer(128);
    let r_hold = match bridge.evaluate_at_sample(3_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        r_hold.active_triggers.get("trig-1"),
        Some(&TriggerExecutionState::Holding)
    );
    if let Some(buf) = bridge.universe_snapshot(uni) {
        assert_eq!(buf[9], 100);
        assert_eq!(buf[10], 255);
    }

    let r_fade_out = match bridge.evaluate_at_sample(4_500) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        r_fade_out.active_triggers.get("trig-1"),
        Some(&TriggerExecutionState::FadingOut)
    );

    let r_done = match bridge.evaluate_at_sample(5_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        r_done.active_triggers.get("trig-1"),
        Some(&TriggerExecutionState::Completed)
    );
}

#[test]
fn htp_and_ltp_merge_resolution() {
    let uni = match ArtNetUniverseAddress::new(0, 0, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bridge = match DmxArtnetCueTimelineBridge::new(1_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let fixture = match build_rgb_dimmer_fixture("spot-1", uni, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(bridge.register_fixture(fixture).is_ok());

    let cue_low = LightingCue {
        cue_id: "low".to_string(),
        name: "低优先级".to_string(),
        priority: 1,
        fade_in_ms: 0,
        hold_ms: 5_000,
        fade_out_ms: 0,
        curve: FadeCurveKind::Linear,
        targets: vec![
            CueTargetValue {
                fixture_id: "spot-1".to_string(),
                role: FixtureChannelRole::Dimmer,
                value: 220,
                override_merge: None,
            },
            CueTargetValue {
                fixture_id: "spot-1".to_string(),
                role: FixtureChannelRole::Red,
                value: 250,
                override_merge: None,
            },
        ],
    };
    let cue_high = LightingCue {
        cue_id: "high".to_string(),
        name: "高优先级".to_string(),
        priority: 5,
        fade_in_ms: 0,
        hold_ms: 5_000,
        fade_out_ms: 0,
        curve: FadeCurveKind::Linear,
        targets: vec![
            CueTargetValue {
                fixture_id: "spot-1".to_string(),
                role: FixtureChannelRole::Dimmer,
                value: 100,
                override_merge: None,
            },
            CueTargetValue {
                fixture_id: "spot-1".to_string(),
                role: FixtureChannelRole::Red,
                value: 60,
                override_merge: None,
            },
        ],
    };
    assert!(bridge.register_cue(cue_low).is_ok());
    assert!(bridge.register_cue(cue_high).is_ok());
    assert!(
        bridge
            .schedule_trigger(TimelineCueTrigger {
                trigger_id: "t-low".to_string(),
                cue_id: "low".to_string(),
                position_samples: 0,
                enabled: true,
                label: "底光".to_string(),
            })
            .is_ok()
    );
    assert!(
        bridge
            .schedule_trigger(TimelineCueTrigger {
                trigger_id: "t-high".to_string(),
                cue_id: "high".to_string(),
                position_samples: 100,
                enabled: true,
                label: "覆盖".to_string(),
            })
            .is_ok()
    );

    assert!(bridge.evaluate_at_sample(500).is_ok());
    if let Some(buf) = bridge.universe_snapshot(uni) {
        assert_eq!(buf[0], 220);
        assert_eq!(buf[1], 60);
    } else {
        assert!(false, "缺少宇宙快照");
    }
}

#[test]
fn artdmx_codec_roundtrip_and_validation() {
    let uni = match ArtNetUniverseAddress::new(2, 4, 7) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let packet = ArtDmxPacket {
        sequence: 42,
        physical: 1,
        universe: uni,
        slots: vec![12, 34, 56, 78, 90, 255],
    };
    let encoded = match packet.encode() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(encoded.len(), 24);
    let decoded = match ArtDmxPacket::decode(&encoded) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(decoded, packet);

    let odd_packet = ArtDmxPacket {
        sequence: 1,
        physical: 0,
        universe: uni,
        slots: vec![1, 2, 3],
    };
    assert!(matches!(
        odd_packet.encode(),
        Err(DmxArtnetBridgeError::InvalidArtNetLength { length: 3 })
    ));

    let mut bad_header = encoded.clone();
    bad_header[0] = b'X';
    assert!(matches!(
        ArtDmxPacket::decode(&bad_header),
        Err(DmxArtnetBridgeError::InvalidArtNetHeader)
    ));

    let mut bad_opcode = encoded.clone();
    bad_opcode[8] = 0x01;
    assert!(matches!(
        ArtDmxPacket::decode(&bad_opcode),
        Err(DmxArtnetBridgeError::InvalidArtNetOpCode { .. })
    ));

    let mut bad_ver = encoded;
    bad_ver[11] = 13;
    assert!(matches!(
        ArtDmxPacket::decode(&bad_ver),
        Err(DmxArtnetBridgeError::UnsupportedArtNetVersion { version: 13 })
    ));
}

#[test]
fn artdmx_sequence_wraps_skipping_zero() {
    let uni = match ArtNetUniverseAddress::new(0, 0, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bridge = match DmxArtnetCueTimelineBridge::new(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let fixture = match build_rgb_dimmer_fixture("seq-lamp", uni, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(bridge.register_fixture(fixture).is_ok());

    let mut last_seq = 0u8;
    for idx in 0..257 {
        let frames = match bridge.build_artdmx_packets() {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        assert_eq!(frames.len(), 1);
        last_seq = frames[0].sequence;
        assert_ne!(last_seq, 0);
        if idx == 0 {
            assert_eq!(last_seq, 1);
        }
        if idx == 254 {
            assert_eq!(last_seq, 255);
        }
        if idx == 255 {
            assert_eq!(last_seq, 1);
        }
    }
    assert_eq!(last_seq, 2);
}

#[test]
fn inverted_attribute_and_trigger_enable_toggle() {
    let uni = match ArtNetUniverseAddress::new(0, 0, 3) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bridge = match DmxArtnetCueTimelineBridge::new(1_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let fixture = match LightingFixturePatch::new(
        "inv-1",
        "反转灯",
        uni,
        match DmxChannel::new(5) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        },
        1,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    }
    .with_attribute(FixtureAttributePatch {
        role: FixtureChannelRole::Pan,
        offset: 0,
        default_value: 20,
        inverted: true,
        merge_mode: DmxMergeMode::Ltp,
    });
    let fixture = match fixture {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(bridge.register_fixture(fixture).is_ok());
    if let Some(buf) = bridge.universe_snapshot(uni) {
        assert_eq!(buf[4], 235);
    }

    assert!(
        bridge
            .register_cue(LightingCue {
                cue_id: "pan-move".to_string(),
                name: "水平扫描".to_string(),
                priority: 1,
                fade_in_ms: 0,
                hold_ms: 1_000,
                fade_out_ms: 0,
                curve: FadeCurveKind::Linear,
                targets: vec![CueTargetValue {
                    fixture_id: "inv-1".to_string(),
                    role: FixtureChannelRole::Pan,
                    value: 200,
                    override_merge: None,
                }],
            })
            .is_ok()
    );
    assert!(
        bridge
            .schedule_trigger(TimelineCueTrigger {
                trigger_id: "t-pan".to_string(),
                cue_id: "pan-move".to_string(),
                position_samples: 0,
                enabled: true,
                label: "扫描".to_string(),
            })
            .is_ok()
    );
    assert!(bridge.evaluate_at_sample(100).is_ok());
    if let Some(buf) = bridge.universe_snapshot(uni) {
        assert_eq!(buf[4], 55);
    }
    assert!(bridge.set_trigger_enabled("t-pan", false).is_ok());
    let report = match bridge.evaluate_at_sample(200) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        report.active_triggers.get("t-pan"),
        Some(&TriggerExecutionState::Cancelled)
    );
    if let Some(buf) = bridge.universe_snapshot(uni) {
        assert_eq!(buf[4], 235);
    }
    assert!(bridge.remove_trigger("t-pan").is_ok());
    assert!(matches!(
        bridge.remove_trigger("t-pan"),
        Err(DmxArtnetBridgeError::UnknownTrigger { .. })
    ));
}
