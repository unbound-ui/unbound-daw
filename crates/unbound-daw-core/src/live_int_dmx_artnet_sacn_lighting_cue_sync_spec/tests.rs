use super::{
    ChannelRole, CuePriority, CueTargetValue, CueTriggerMode, DmxAddress, DmxSourceInput,
    FadeCurve, FixtureKind, FixturePatch, FixtureProfile, LightingCue, LightingCueSyncEngine,
    LightingProtocol, LightingSyncError, MergePolicy, SacnFramingConfig, SyncClockState,
    TimecodeFrameRate, TimecodePosition, UniverseFrameState, UniverseKey, build_artnet_dmx_packet,
    build_dmx512_frame, build_sacn_metadata_frame, evaluate_fade, merge_universe_frame,
    parse_artnet_dmx_packet,
};

fn make_rgb_profile(id: &str) -> FixtureProfile {
    FixtureProfile {
        id: id.to_string(),
        name: "RGB 染色灯".to_string(),
        kind: FixtureKind::RgbWash,
        channel_roles: vec![
            ChannelRole::Dimmer,
            ChannelRole::Red,
            ChannelRole::Green,
            ChannelRole::Blue,
        ],
    }
}

fn make_engine_with_two_washes() -> LightingCueSyncEngine {
    let mut engine = LightingCueSyncEngine::new(MergePolicy::PriorityThenHtp);
    assert!(engine.register_profile(make_rgb_profile("rgb4")).is_ok());
    let addr1 = match DmxAddress::new(LightingProtocol::ArtNet4, 1, 1, 4) {
        Ok(addr) => addr,
        Err(err) => {
            assert!(false, "地址创建失败: {}", err);
            return engine;
        }
    };
    let addr2 = match DmxAddress::new(LightingProtocol::ArtNet4, 1, 5, 4) {
        Ok(addr) => addr,
        Err(err) => {
            assert!(false, "地址创建失败: {}", err);
            return engine;
        }
    };
    assert!(
        engine
            .patch_fixture(FixturePatch {
                fixture_id: "wash_left".to_string(),
                label: "左舞台染色".to_string(),
                profile_id: "rgb4".to_string(),
                address: addr1,
                enabled: true,
            })
            .is_ok()
    );
    assert!(
        engine
            .patch_fixture(FixturePatch {
                fixture_id: "wash_right".to_string(),
                label: "右舞台染色".to_string(),
                profile_id: "rgb4".to_string(),
                address: addr2,
                enabled: true,
            })
            .is_ok()
    );
    engine
}

#[test]
fn protocol_universe_bounds_are_enforced() {
    assert!(LightingProtocol::Dmx512.validate_universe(0).is_ok());
    assert!(LightingProtocol::Dmx512.validate_universe(16).is_ok());
    assert!(LightingProtocol::Dmx512.validate_universe(17).is_err());

    assert!(LightingProtocol::ArtNet4.validate_universe(0).is_ok());
    assert!(LightingProtocol::ArtNet4.validate_universe(32767).is_ok());
    assert!(LightingProtocol::ArtNet4.validate_universe(32768).is_err());

    assert!(LightingProtocol::SacnE131.validate_universe(0).is_err());
    assert!(LightingProtocol::SacnE131.validate_universe(1).is_ok());
    assert!(LightingProtocol::SacnE131.validate_universe(63999).is_ok());
    assert!(LightingProtocol::SacnE131.validate_universe(64000).is_err());
}

#[test]
fn dmx_address_validation_and_overlap_detection() {
    let a = DmxAddress::new(LightingProtocol::ArtNet4, 2, 1, 8);
    let b = DmxAddress::new(LightingProtocol::ArtNet4, 2, 8, 4);
    let c = DmxAddress::new(LightingProtocol::ArtNet4, 2, 9, 4);
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    if let (Ok(addr_a), Ok(addr_b), Ok(addr_c)) = (a, b, c) {
        assert_eq!(addr_a.end_channel(), 8);
        assert!(addr_a.overlaps(addr_b));
        assert!(!addr_a.overlaps(addr_c));
    }
    assert!(DmxAddress::new(LightingProtocol::ArtNet4, 0, 0, 4).is_err());
    assert!(DmxAddress::new(LightingProtocol::ArtNet4, 0, 510, 4).is_err());
}

#[test]
fn artnet_packet_roundtrip_preserves_universe_and_payload() {
    let payload = [10u8, 20, 30, 40, 255];
    let packet = build_artnet_dmx_packet(0x1234, 7, 2, &payload);
    assert!(packet.is_ok());
    if let Ok(raw) = packet {
        let parsed = parse_artnet_dmx_packet(&raw);
        assert!(parsed.is_ok());
        if let Ok(frame) = parsed {
            assert_eq!(frame.universe, 0x1234);
            assert_eq!(frame.sequence, 7);
            assert_eq!(frame.physical, 2);
            assert_eq!(frame.payload.len(), 6);
            assert_eq!(&frame.payload[..5], &payload);
            assert_eq!(frame.payload[5], 0);
        }
    }
    assert!(parse_artnet_dmx_packet(b"bad").is_err());
}

#[test]
fn sacn_metadata_frame_validates_priority_and_universe() {
    let cfg = SacnFramingConfig::new(
        [1u8; 16],
        "Unbound-DAW Stage".to_string(),
        SacnFramingConfig::default_priority(),
        10,
        Some(11),
    );
    assert!(cfg.is_ok());
    if let Ok(valid) = cfg {
        let frame = build_sacn_metadata_frame(&valid, 3, &[100, 150, 200]);
        assert!(frame.is_ok());
        if let Ok(bytes) = frame {
            assert!(bytes.len() > 80);
        }
    }
    assert!(SacnFramingConfig::new([0u8; 16], "Bad".to_string(), 201, 1, None).is_err());
    assert!(SacnFramingConfig::new([0u8; 16], " ".to_string(), 100, 1, None).is_err());
}

#[test]
fn dmx512_frame_has_start_code_and_512_channels() {
    let mut channels = [0u8; 512];
    channels[0] = 42;
    channels[511] = 250;
    let frame = build_dmx512_frame(0x00, &channels);
    assert_eq!(frame.len(), 513);
    assert_eq!(frame[0], 0x00);
    assert_eq!(frame[1], 42);
    assert_eq!(frame[512], 250);
}

#[test]
fn merge_policies_behave_as_specified() {
    let key = match UniverseKey::new(LightingProtocol::SacnE131, 5) {
        Ok(k) => k,
        Err(_) => return,
    };
    let mut state = UniverseFrameState::new(key);
    let mut ch_a = [0u8; 512];
    ch_a[0] = 120;
    let mut ch_b = [0u8; 512];
    ch_b[0] = 80;
    let input_a = DmxSourceInput {
        source_id: "src_a".to_string(),
        protocol: LightingProtocol::SacnE131,
        universe: 5,
        priority: 100,
        timestamp_ms: 1000,
        channels: ch_a,
    };
    let input_b = DmxSourceInput {
        source_id: "src_b".to_string(),
        protocol: LightingProtocol::SacnE131,
        universe: 5,
        priority: 150,
        timestamp_ms: 2000,
        channels: ch_b,
    };
    assert!(merge_universe_frame(MergePolicy::Htp, &mut state, &input_a).is_ok());
    assert!(merge_universe_frame(MergePolicy::Htp, &mut state, &input_b).is_ok());
    assert_eq!(state.channels[0], 120);

    let mut ltp_state = UniverseFrameState::new(key);
    assert!(merge_universe_frame(MergePolicy::Ltp, &mut ltp_state, &input_a).is_ok());
    assert!(merge_universe_frame(MergePolicy::Ltp, &mut ltp_state, &input_b).is_ok());
    assert_eq!(ltp_state.channels[0], 80);

    let mut prio_state = UniverseFrameState::new(key);
    assert!(merge_universe_frame(MergePolicy::PriorityThenHtp, &mut prio_state, &input_a).is_ok());
    assert!(merge_universe_frame(MergePolicy::PriorityThenHtp, &mut prio_state, &input_b).is_ok());
    assert_eq!(prio_state.channels[0], 80);
}

#[test]
fn fade_curves_interpolate_smoothly_and_clamp_non_finite() {
    assert_eq!(evaluate_fade(0, 200, 0.5, FadeCurve::Linear), 100);
    assert!(evaluate_fade(0, 200, 0.5, FadeCurve::EqualPower) > 130);
    assert_eq!(evaluate_fade(0, 200, 0.5, FadeCurve::SCurve), 100);
    assert_eq!(evaluate_fade(0, 200, 0.1, FadeCurve::SnapStart), 200);
    assert_eq!(evaluate_fade(0, 200, 0.9, FadeCurve::SnapEnd), 0);
    assert_eq!(evaluate_fade(0, 200, 1.0, FadeCurve::SnapEnd), 200);
    assert_eq!(evaluate_fade(15, 200, f64::NAN, FadeCurve::Linear), 15);
}

#[test]
fn cue_execution_fades_and_blackout_work_end_to_end() {
    let mut engine = make_engine_with_two_washes();
    let cue = LightingCue {
        cue_id: "cue_intro".to_string(),
        cue_number: 100,
        label: "开场暖光".to_string(),
        trigger_mode: CueTriggerMode::BeatQuantized {
            numerator: 4,
            denominator: 4,
        },
        priority: CuePriority::Normal,
        fade_in_ms: 1000,
        hold_ms: 2000,
        fade_out_ms: 500,
        curve: FadeCurve::Linear,
        pre_blackout: false,
        follow_cue_id: None,
        targets: vec![
            CueTargetValue {
                fixture_id: "wash_left".to_string(),
                channel_role: ChannelRole::Dimmer,
                target_value: 200,
            },
            CueTargetValue {
                fixture_id: "wash_right".to_string(),
                channel_role: ChannelRole::Red,
                target_value: 255,
            },
        ],
    };
    assert!(engine.register_cue(cue).is_ok());
    let ev = engine.trigger_cue("cue_intro", 1000);
    assert!(ev.is_ok());
    assert_eq!(engine.sync_diagnostics().active_fade_count, 2);

    let key = match UniverseKey::new(LightingProtocol::ArtNet4, 1) {
        Ok(k) => k,
        Err(_) => return,
    };
    assert!(engine.step(1500).is_ok());
    if let Ok(ch) = engine.universe_channels(key) {
        assert_eq!(ch[0], 100);
        assert_eq!(ch[5], 128);
    }

    assert!(engine.step(2000).is_ok());
    if let Ok(ch) = engine.universe_channels(key) {
        assert_eq!(ch[0], 200);
        assert_eq!(ch[5], 255);
    }
    assert_eq!(engine.sync_diagnostics().active_fade_count, 0);

    engine.set_blackout(true, 2100);
    if let Ok(ch) = engine.universe_channels(key) {
        assert_eq!(ch[0], 0);
        assert_eq!(ch[5], 0);
    }
    assert!(engine.sync_diagnostics().blackout_active);
    let artnet = engine.export_artnet_packet(key, 0);
    assert!(artnet.is_ok());
}

#[test]
fn patch_overlap_and_follow_cue_cycle_are_rejected() {
    let mut engine = make_engine_with_two_washes();
    let bad_addr = match DmxAddress::new(LightingProtocol::ArtNet4, 1, 3, 4) {
        Ok(addr) => addr,
        Err(_) => return,
    };
    let overlap_res = engine.patch_fixture(FixturePatch {
        fixture_id: "wash_overlap".to_string(),
        label: "重叠灯具".to_string(),
        profile_id: "rgb4".to_string(),
        address: bad_addr,
        enabled: true,
    });
    assert!(matches!(
        overlap_res,
        Err(LightingSyncError::ChannelOverlap { .. })
    ));

    let cue_a = LightingCue {
        cue_id: "cue_a".to_string(),
        cue_number: 1,
        label: "A".to_string(),
        trigger_mode: CueTriggerMode::Immediate,
        priority: CuePriority::Normal,
        fade_in_ms: 0,
        hold_ms: 0,
        fade_out_ms: 0,
        curve: FadeCurve::Linear,
        pre_blackout: false,
        follow_cue_id: Some("cue_b".to_string()),
        targets: vec![],
    };
    let cue_b = LightingCue {
        cue_id: "cue_b".to_string(),
        cue_number: 2,
        label: "B".to_string(),
        trigger_mode: CueTriggerMode::Immediate,
        priority: CuePriority::Normal,
        fade_in_ms: 0,
        hold_ms: 0,
        fade_out_ms: 0,
        curve: FadeCurve::Linear,
        pre_blackout: false,
        follow_cue_id: Some("cue_a".to_string()),
        targets: vec![],
    };
    assert!(engine.register_cue(cue_a).is_ok());
    assert!(engine.register_cue(cue_b).is_ok());
    assert!(matches!(
        engine.validate_all(),
        Err(LightingSyncError::FollowCueCycle(_))
    ));
}

#[test]
fn timecode_and_sync_clock_calculations_are_consistent() {
    let tc = TimecodePosition::new(1, 2, 3, 12, TimecodeFrameRate::Fps24);
    assert!(tc.is_ok());
    if let Ok(pos) = tc {
        assert_eq!(pos.to_millis(), 3_723_500);
    }
    assert!(TimecodePosition::new(0, 0, 0, 24, TimecodeFrameRate::Fps24).is_err());

    let clock = SyncClockState::new(120.0, 48_000, 5.0, 0.0);
    assert!(clock.is_ok());
    if let Ok(mut c) = clock {
        c.current_sample = 48_000;
        assert!((c.current_ms() - 1000.0).abs() < 0.001);
        assert!((c.current_beat() - 2.0).abs() < 0.001);
        assert!(!c.drift_exceeds_tolerance(1003.0));
        assert!(c.drift_exceeds_tolerance(1010.0));
    }
    assert!(SyncClockState::new(10.0, 48_000, 5.0, 0.0).is_err());
}

#[test]
fn error_messages_are_in_simplified_chinese() {
    let err = LightingSyncError::UniverseOutOfRange {
        protocol: LightingProtocol::SacnE131,
        universe: 0,
        min: 1,
        max: 63999,
    };
    let msg = err.message();
    assert!(msg.contains("宇宙编号"));
    assert!(msg.contains("超出允许范围"));
}
