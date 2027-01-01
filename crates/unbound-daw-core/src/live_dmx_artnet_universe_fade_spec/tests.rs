use super::{
    ArtNetAddress, BlackoutState, ChannelRange, ChannelResolution, DmxUniverseFrame, FadeCurve,
    FineChannelPair, FrameEmitReason, MergeMode, SceneLayer, UniverseFadeError, UniverseFadeMixer,
    artnet_packet_len, dmx_channel_count, evaluate_fade_curve, validate_channel,
};

#[test]
fn artnet_address_and_packet_roundtrip() -> Result<(), UniverseFadeError> {
    let addr = ArtNetAddress::new(3, 5, 11)?;
    let port = addr.port_address();
    let decoded_addr = ArtNetAddress::from_port_address(port)?;
    assert_eq!(addr, decoded_addr);
    assert_eq!(decoded_addr.net(), 3);
    assert_eq!(decoded_addr.subnet(), 5);
    assert_eq!(decoded_addr.universe(), 11);

    let mut frame = DmxUniverseFrame::zeroed(addr, 7, 123_456);
    frame.set_channel(1, 255)?;
    frame.set_channel(512, 128)?;
    let pair = FineChannelPair::consecutive(10)?;
    frame.set_fine_u16(pair, 0xABCD);
    assert_eq!(frame.get_fine_u16(pair), 0xABCD);

    let packet = frame.encode_artdmx_packet();
    assert_eq!(packet.len(), artnet_packet_len());
    assert_eq!(dmx_channel_count(), 512);

    let parsed = DmxUniverseFrame::decode_artdmx_packet(&packet, 999_000)?;
    assert_eq!(parsed.address(), addr);
    assert_eq!(parsed.sequence(), 7);
    assert_eq!(parsed.get_channel(1)?, 255);
    assert_eq!(parsed.get_channel(512)?, 128);
    assert_eq!(parsed.get_fine_u16(pair), 0xABCD);
    assert_eq!(parsed.digest_fnv1a64(), frame.digest_fnv1a64());

    let mut bad = packet;
    bad[0] = b'X';
    assert!(DmxUniverseFrame::decode_artdmx_packet(&bad, 0).is_err());
    assert!(DmxUniverseFrame::decode_artdmx_packet(&[0u8; 10], 0).is_err());
    Ok(())
}

#[test]
fn bounds_and_error_messages_are_chinese() -> Result<(), UniverseFadeError> {
    let err_low = validate_channel(0).err();
    assert!(matches!(
        err_low,
        Some(UniverseFadeError::InvalidChannelNumber { channel: 0 })
    ));
    let err_high = validate_channel(513).err();
    assert!(matches!(
        err_high,
        Some(UniverseFadeError::InvalidChannelNumber { channel: 513 })
    ));
    if let Some(err) = err_low {
        assert!(err.message_zh().contains("越界"));
        assert!(!err.to_string().is_empty());
    }

    assert!(ChannelRange::new(0, 10).is_err());
    assert!(ChannelRange::new(20, 10).is_err());
    assert!(ChannelRange::new(1, 513).is_err());
    assert!(ArtNetAddress::new(128, 0, 0).is_err());
    assert!(ArtNetAddress::new(0, 16, 0).is_err());
    assert!(ArtNetAddress::new(0, 0, 16).is_err());
    assert!(ArtNetAddress::from_port_address(32_768).is_err());
    assert!(FineChannelPair::new(5, 5).is_err());
    assert!(FineChannelPair::consecutive(512).is_err());
    assert_eq!(ChannelResolution::Bit16.label_zh(), "16 位精细通道");
    Ok(())
}

#[test]
fn htp_ltp_override_and_multiply_merge() -> Result<(), UniverseFadeError> {
    let addr = ArtNetAddress::new(0, 0, 0)?;
    let mut mixer = UniverseFadeMixer::new(addr, 40.0)?;
    mixer.set_channel_default_merge(1, MergeMode::Htp)?;
    mixer.set_channel_default_merge(2, MergeMode::Ltp)?;
    mixer.set_channel_default_merge(3, MergeMode::Override)?;

    let mut base = SceneLayer::new("base", 10, 1.0, MergeMode::Htp)?;
    base.set_channel(1, 200)?;
    base.set_channel(2, 50)?;
    base.set_channel(3, 100)?;
    mixer.upsert_layer(base)?;

    let mut accent = SceneLayer::new("accent", 20, 1.0, MergeMode::Htp)?;
    accent.set_channel(1, 120)?;
    accent.set_channel(2, 220)?;
    accent.set_channel(3, 40)?;
    accent.set_channel_merge_override(3, MergeMode::Override)?;
    mixer.upsert_layer(accent)?;

    let mut dimmer = SceneLayer::new("dimmer", 30, 1.0, MergeMode::Multiply)?;
    dimmer.set_channel(1, 128)?;
    mixer.upsert_layer(dimmer)?;

    let report = mixer.tick(0, true);
    assert_eq!(report.active_layer_count, 3);
    assert_eq!(report.emit_reason, Some(FrameEmitReason::ForcedImmediate));
    let Some(frame) = report.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(frame.get_channel(1)?, 100);
    assert_eq!(frame.get_channel(2)?, 220);
    assert_eq!(frame.get_channel(3)?, 40);
    Ok(())
}

#[test]
fn fine_16bit_interpolation_and_overlap_protection() -> Result<(), UniverseFadeError> {
    let addr = ArtNetAddress::new(0, 1, 2)?;
    let mut mixer = UniverseFadeMixer::new(addr, 44.0)?;
    let pan = FineChannelPair::consecutive(1)?;
    mixer.register_fine_pair(pan)?;
    assert!(
        mixer
            .register_fine_pair(FineChannelPair::new(2, 3)?)
            .is_err()
    );

    let mut target = DmxUniverseFrame::zeroed(addr, 1, 0);
    target.set_fine_u16(pan, 40_000);
    mixer.start_scene_crossfade(&target, 0, 1_000, FadeCurve::Linear, 1.0)?;

    let start_report = mixer.tick(0, false);
    assert_eq!(start_report.emit_reason, Some(FrameEmitReason::SceneCommit));
    let Some(start_frame) = start_report.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(start_frame.get_fine_u16(pan), 0);

    let mid_report = mixer.tick(500_000, true);
    let Some(mid_frame) = mid_report.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(mid_frame.get_fine_u16(pan), 20_000);

    let end_report = mixer.tick(1_000_000, true);
    let Some(end_frame) = end_report.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(end_frame.get_fine_u16(pan), 40_000);
    Ok(())
}

#[test]
fn frame_rate_limiter_suppresses_burst_frames() -> Result<(), UniverseFadeError> {
    let addr = ArtNetAddress::new(0, 0, 1)?;
    let mut mixer = UniverseFadeMixer::new(addr, 20.0)?;
    assert!(mixer.set_target_frame_rate(0.5).is_err());
    assert!(mixer.set_target_frame_rate(45.0).is_err());

    let r1 = mixer.tick(0, false);
    assert!(r1.emitted_frame.is_some());
    assert_eq!(r1.emitted_frames_total, 1);

    let r2 = mixer.tick(10_000, false);
    assert!(r2.emitted_frame.is_none());
    assert_eq!(r2.suppressed_frames_total, 1);

    let r3 = mixer.tick(50_000, false);
    assert!(r3.emitted_frame.is_some());
    assert_eq!(r3.emit_reason, Some(FrameEmitReason::Scheduled));
    assert_eq!(r3.emitted_frames_total, 2);
    Ok(())
}

#[test]
fn blackout_fade_out_and_restore_cycle() -> Result<(), UniverseFadeError> {
    let addr = ArtNetAddress::new(1, 0, 0)?;
    let mut mixer = UniverseFadeMixer::new(addr, 40.0)?;
    let tilt = FineChannelPair::consecutive(5)?;
    mixer.register_fine_pair(tilt)?;

    let mut scene = SceneLayer::new("main", 1, 1.0, MergeMode::Htp)?;
    scene.set_channel(1, 200)?;
    scene.set_fine_u16(tilt, 50_000);
    mixer.upsert_layer(scene)?;

    let initial = mixer.tick(0, true);
    let Some(f0) = initial.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(f0.get_channel(1)?, 200);
    assert_eq!(f0.get_fine_u16(tilt), 50_000);

    mixer.trigger_blackout(0, 1_000, FadeCurve::Linear, 1.0)?;
    let bo_mid = mixer.tick(500_000, false);
    assert_eq!(bo_mid.blackout_state, BlackoutState::FadingOut);
    assert_eq!(
        bo_mid.emit_reason,
        Some(FrameEmitReason::BlackoutTransition)
    );
    let Some(f_mid) = bo_mid.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(f_mid.get_channel(1)?, 100);
    assert_eq!(f_mid.get_fine_u16(tilt), 25_000);

    let bo_done = mixer.tick(1_000_000, true);
    assert_eq!(bo_done.blackout_state, BlackoutState::BlackoutActive);
    let Some(f_done) = bo_done.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(f_done.get_channel(1)?, 0);
    assert_eq!(f_done.get_fine_u16(tilt), 0);

    mixer.release_blackout(1_000_000, 0, FadeCurve::SnapStart, 1.0)?;
    let restored = mixer.tick(1_000_000, false);
    assert_eq!(restored.blackout_state, BlackoutState::Normal);
    let Some(f_restored) = restored.emitted_frame else {
        return Err(UniverseFadeError::PacketHeaderInvalid);
    };
    assert_eq!(f_restored.get_channel(1)?, 200);
    assert_eq!(f_restored.get_fine_u16(tilt), 50_000);
    Ok(())
}

#[test]
fn fade_curve_properties_and_determinism() -> Result<(), UniverseFadeError> {
    assert_eq!(evaluate_fade_curve(FadeCurve::Linear, 0.5, 1.0)?, 0.5);
    assert_eq!(evaluate_fade_curve(FadeCurve::SmoothStep, 0.0, 1.0)?, 0.0);
    assert_eq!(evaluate_fade_curve(FadeCurve::SmoothStep, 0.5, 1.0)?, 0.5);
    assert_eq!(evaluate_fade_curve(FadeCurve::SmoothStep, 1.0, 1.0)?, 1.0);
    assert_eq!(evaluate_fade_curve(FadeCurve::SnapStart, 0.1, 1.0)?, 1.0);
    assert_eq!(evaluate_fade_curve(FadeCurve::SnapEnd, 0.9, 1.0)?, 0.0);
    assert_eq!(evaluate_fade_curve(FadeCurve::SnapEnd, 1.0, 1.0)?, 1.0);
    assert!(evaluate_fade_curve(FadeCurve::Exponential, 0.5, 0.1).is_err());
    assert!(evaluate_fade_curve(FadeCurve::Exponential, 0.5, 9.0).is_err());
    Ok(())
}
