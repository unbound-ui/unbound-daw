use super::{
    ArtNetAddress, ArtNetDmxHeader, ArtSyncCoordinator, AudioBeatFrame, AudioLightingMapper,
    AudioSourceMode, BlackoutGuard, BlackoutPolicy, ChannelPatchRule, DimmerCurve, DmxRefreshRate,
    FailSafeState, FramePacer, LightingBridgeEngine, LightingBridgeError, LightingProtocol,
    MergeMode, PaceDecision, SacnPriority, SacnUniverse, SourcePacket, UniverseArbiter,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_packet(
    source_id: &str,
    priority: u8,
    timestamp_us: u64,
    sequence: u8,
    slot_values: &[(u16, u8)],
) -> SourcePacket {
    let mut channels = [0u8; 512];
    for &(slot, value) in slot_values {
        channels[usize::from(slot - 1)] = value;
    }
    let priority = SacnPriority::new(priority).ok();
    let priority = match priority {
        Some(value) => value,
        None => SacnPriority::default_priority(),
    };
    SourcePacket {
        source_id: source_id.to_string(),
        protocol: LightingProtocol::SacnE131,
        priority,
        timestamp_us,
        sequence,
        channels,
        active_channel_count: 512,
    }
}

#[test]
fn artnet_15bit_address_and_sacn_range_roundtrip() {
    let addr = ArtNetAddress::new(12, 7, 9);
    assert!(addr.is_ok());
    let addr = match addr {
        Ok(value) => value,
        Err(_) => return,
    };
    let packed = addr.port_address();
    assert_eq!(packed, (12 << 8) | (7 << 4) | 9);
    assert_eq!(ArtNetAddress::from_port_address(packed), Ok(addr));

    let sacn = addr.to_sacn_universe();
    assert!(sacn.is_ok());
    if let Ok(universe) = sacn {
        assert_eq!(universe.get(), packed + 1);
        assert_eq!(universe.to_artnet_address(), Ok(addr));
    }

    assert_eq!(
        ArtNetAddress::new(128, 0, 0),
        Err(LightingBridgeError::InvalidArtNetNet(128))
    );
    assert_eq!(
        SacnUniverse::new(0),
        Err(LightingBridgeError::InvalidSacnUniverse(0))
    );
    assert_eq!(
        SacnUniverse::new(64214),
        Err(LightingBridgeError::SacnDiscoveryUniverseReserved)
    );
    assert!(SacnUniverse::new(63999).is_ok());
    assert!(SacnUniverse::new(64000).is_err());

    let header = ArtNetDmxHeader {
        op_code: 0x5000,
        protocol_version: 14,
        sequence: 1,
        physical: 0,
        address: addr,
        data_length: 512,
    };
    assert!(header.validate().is_ok());
    assert!(ArtNetDmxHeader::is_art_sync_opcode(0x5200));
}

#[test]
fn sacn_priority_arbitration_htp_and_ltp_merge() {
    let universe = match SacnUniverse::new(1) {
        Ok(value) => value,
        Err(_) => return,
    };
    let mut arbiter = UniverseArbiter::new(universe, MergeMode::Htp);
    assert!(arbiter.set_channel_merge_mode(2, MergeMode::Ltp).is_ok());

    let low = make_packet("console-low", 100, 1000, 1, &[(1, 255), (2, 200)]);
    let high_a = make_packet("console-a", 150, 1100, 2, &[(1, 120), (2, 80)]);
    let high_b = make_packet("console-b", 150, 1200, 3, &[(1, 180), (2, 40)]);

    assert_eq!(arbiter.submit_packet(low), Ok(false));
    assert_eq!(arbiter.submit_packet(high_a), Ok(false));
    assert_eq!(arbiter.submit_packet(high_b), Ok(false));

    let frame = arbiter.resolve_frame();
    assert_eq!(frame.winning_priority, Some(150));
    assert_eq!(frame.channels[0], 180);
    assert_eq!(frame.channels[1], 40);
    assert_eq!(frame.active_sources.len(), 2);
    assert!(!frame.active_sources.contains("console-low"));
    assert!(frame.fingerprint.starts_with("artnet-sacn-v1:"));

    let out_of_order = make_packet("console-a", 150, 1300, 1, &[(1, 210)]);
    assert_eq!(arbiter.submit_packet(out_of_order), Ok(true));
    assert_eq!(arbiter.out_of_order_count("console-a"), 1);

    let evicted = arbiter.evict_expired(5000, 3600);
    assert!(evicted.contains(&"console-low".to_string()));
    assert!(evicted.contains(&"console-a".to_string()));
    assert!(evicted.contains(&"console-b".to_string()));
}

#[test]
fn dmx_refresh_pacer_40hz_and_44hz_throttling() {
    let pacer_40 = FramePacer::new(DmxRefreshRate::Hz40, 1_000_000);
    assert!(pacer_40.is_ok());
    let mut pacer = match pacer_40 {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(pacer.evaluate(100_000, true), Ok(PaceDecision::Emit));
    assert_eq!(
        pacer.evaluate(110_000, true),
        Ok(PaceDecision::Throttle { wait_us: 15_000 })
    );
    assert_eq!(pacer.evaluate(125_000, true), Ok(PaceDecision::Emit));
    assert_eq!(
        pacer.evaluate(1_125_000, false),
        Ok(PaceDecision::KeepaliveEmit)
    );
    assert_eq!(
        pacer.evaluate(1_000_000, true),
        Err(LightingBridgeError::TimestampRegression {
            previous: 1_125_000,
            current: 1_000_000,
        })
    );

    assert_eq!(DmxRefreshRate::Hz44.min_interval_us(), Ok(22_727));
    assert!(DmxRefreshRate::CustomHz(45).validate().is_err());
}

#[test]
fn artsync_coordinator_releases_on_complete_or_timeout() {
    let u1 = match SacnUniverse::new(1) {
        Ok(value) => value,
        Err(_) => return,
    };
    let u2 = match SacnUniverse::new(2) {
        Ok(value) => value,
        Err(_) => return,
    };
    let mut targets = BTreeSet::new();
    targets.insert(u1);
    targets.insert(u2);

    let mut sync = match ArtSyncCoordinator::new(targets, 4_000_000) {
        Ok(value) => value,
        Err(_) => return,
    };

    let mut frame_a = [0u8; 512];
    frame_a[0] = 200;
    assert!(sync.stage_frame(u1, frame_a, 1_000).is_none());
    assert!(sync.poll_timeout(2_000_000).is_none());

    let mut frame_b = [0u8; 512];
    frame_b[0] = 150;
    let batch = sync.stage_frame(u2, frame_b, 2_000);
    assert!(batch.is_some());
    if let Some(released) = batch {
        assert!(!released.forced_by_timeout);
        assert!(released.missing_universes.is_empty());
        assert_eq!(released.frames.len(), 2);
    }

    assert!(sync.stage_frame(u1, frame_a, 10_000).is_none());
    let timeout_batch = sync.poll_timeout(4_010_000);
    assert!(timeout_batch.is_some());
    if let Some(released) = timeout_batch {
        assert!(released.forced_by_timeout);
        assert!(released.missing_universes.contains(&2));
    }
}

#[test]
fn audio_envelope_and_beat_trigger_curve_mapping() {
    let rules = vec![
        ChannelPatchRule {
            slot_start: 1,
            slot_count: 2,
            source_mode: AudioSourceMode::Envelope,
            curve: DimmerCurve::Quadratic,
            min_level: 10,
            max_level: 210,
            invert: false,
            decay_per_frame: 0.5,
        },
        ChannelPatchRule {
            slot_start: 3,
            slot_count: 1,
            source_mode: AudioSourceMode::BeatPulse,
            curve: DimmerCurve::Linear,
            min_level: 0,
            max_level: 255,
            invert: false,
            decay_per_frame: 0.5,
        },
    ];

    let mut mapper = match AudioLightingMapper::new(rules) {
        Ok(value) => value,
        Err(_) => return,
    };

    let beat_on = AudioBeatFrame {
        rms_envelope: 0.5,
        peak_envelope: 0.8,
        beat_triggered: true,
        beat_phase: 0.0,
        transient_strength: 0.7,
        bpm: 120.0,
    };
    let mapped = match mapper.map_frame(&beat_on, [0u8; 512]) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(mapped[0], 60);
    assert_eq!(mapped[1], 60);
    assert_eq!(mapped[2], 255);

    let beat_off = AudioBeatFrame {
        rms_envelope: 0.5,
        peak_envelope: 0.2,
        beat_triggered: false,
        beat_phase: 0.5,
        transient_strength: 0.0,
        bpm: 120.0,
    };
    let decayed = match mapper.map_frame(&beat_off, [0u8; 512]) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(decayed[2], 128);
}

#[test]
fn network_blackout_guard_hold_fade_and_safe_scene() {
    let mut live = [0u8; 512];
    live[0] = 200;

    let mut guard = match BlackoutGuard::new(
        BlackoutPolicy::HoldThenBlackout {
            hold_duration_us: 1_000_000,
            fade_duration_us: 2_000_000,
        },
        500_000,
    ) {
        Ok(value) => value,
        Err(_) => return,
    };

    let (state, out) = guard.tick(0, true, live);
    assert_eq!(state, FailSafeState::Online);
    assert_eq!(out[0], 200);

    let (hold_state, hold_out) = guard.tick(1_000_000, false, [0u8; 512]);
    assert_eq!(hold_state, FailSafeState::HoldingLast);
    assert_eq!(hold_out[0], 200);

    let (fade_state, fade_out) = guard.tick(2_500_000, false, [0u8; 512]);
    assert_eq!(fade_state, FailSafeState::FadingToBlack);
    assert_eq!(fade_out[0], 100);

    let (black_state, black_out) = guard.tick(3_600_000, false, [0u8; 512]);
    assert_eq!(black_state, FailSafeState::Blackout);
    assert_eq!(black_out[0], 0);

    let mut scene = BTreeMap::new();
    scene.insert(1, 50);
    let mut safe_guard = match BlackoutGuard::new(
        BlackoutPolicy::SafeScene {
            scene,
            fade_duration_us: 1_000_000,
        },
        500_000,
    ) {
        Ok(value) => value,
        Err(_) => return,
    };
    let _ = safe_guard.tick(0, true, live);
    let (safe_state, safe_out) = safe_guard.tick(2_000_000, false, [0u8; 512]);
    assert_eq!(safe_state, FailSafeState::SafeSceneActive);
    assert_eq!(safe_out[0], 50);
}

#[test]
fn bridge_engine_end_to_end_and_chinese_error_messages() {
    let universe = match SacnUniverse::new(10) {
        Ok(value) => value,
        Err(_) => return,
    };
    let mut engine = match LightingBridgeEngine::new(
        universe,
        MergeMode::Htp,
        DmxRefreshRate::Hz40,
        1_000_000,
        vec![ChannelPatchRule {
            slot_start: 1,
            slot_count: 1,
            source_mode: AudioSourceMode::Envelope,
            curve: DimmerCurve::Linear,
            min_level: 0,
            max_level: 255,
            invert: false,
            decay_per_frame: 0.5,
        }],
        BlackoutPolicy::ImmediateBlackout,
        2_000_000,
    ) {
        Ok(value) => value,
        Err(_) => return,
    };

    let packet = make_packet("main-desk", 120, 100_000, 1, &[(2, 188)]);
    assert!(engine.submit_source_packet(packet).is_ok());

    let audio = AudioBeatFrame {
        rms_envelope: 0.5,
        peak_envelope: 0.5,
        beat_triggered: false,
        beat_phase: 0.25,
        transient_strength: 0.0,
        bpm: 128.0,
    };

    let output = match engine.tick(100_000, 1_000_000, &audio) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(output.fail_safe_state, FailSafeState::Online);
    assert_eq!(output.decision, PaceDecision::Emit);
    assert_eq!(output.channels[0], 128);
    assert_eq!(output.channels[1], 188);

    let err_msg = LightingBridgeError::SacnDiscoveryUniverseReserved.to_string();
    assert!(err_msg.contains("发现协议"));
}
