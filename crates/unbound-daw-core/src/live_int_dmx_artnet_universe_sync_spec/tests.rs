use super::{
    ArtDmxPacket, ArtNetDmxError, ArtNetPortAddress, ArtNetUniverseSyncState, DispatchReason,
    DmxFrame512, RefreshPolicy,
};

#[test]
fn port_address_roundtrip_and_bounds() -> Result<(), ArtNetDmxError> {
    let addr = ArtNetPortAddress::new(127, 15, 15)?;
    assert_eq!(addr.to_raw(), 0x7FFF);
    assert_eq!(addr.sub_uni(), 0xFF);
    assert_eq!(ArtNetPortAddress::from_raw(0x7FFF)?, addr);
    assert_eq!(ArtNetPortAddress::from_wire_bytes(0xFF, 127)?, addr);

    let mid = ArtNetPortAddress::new(3, 5, 9)?;
    assert_eq!(mid.to_raw(), (3u16 << 8) | (5u16 << 4) | 9u16);
    assert_eq!(ArtNetPortAddress::from_raw(mid.to_raw())?, mid);

    assert_eq!(
        ArtNetPortAddress::new(128, 0, 0),
        Err(ArtNetDmxError::InvalidNet { value: 128 })
    );
    assert_eq!(
        ArtNetPortAddress::new(0, 16, 0),
        Err(ArtNetDmxError::InvalidSubNet { value: 16 })
    );
    assert_eq!(
        ArtNetPortAddress::new(0, 0, 16),
        Err(ArtNetDmxError::InvalidUniverse { value: 16 })
    );
    assert_eq!(
        ArtNetPortAddress::from_raw(0x8000),
        Err(ArtNetDmxError::InvalidPortAddress { value: 0x8000 })
    );
    Ok(())
}

#[test]
fn dmx_frame_channel_ops_and_diff() -> Result<(), ArtNetDmxError> {
    let mut frame_a = DmxFrame512::new_with_length(4)?;
    assert!(frame_a.set_channel(1, 255)?);
    assert!(!frame_a.set_channel(1, 255)?);
    assert_eq!(frame_a.get_channel(1)?, 255);
    assert_eq!(frame_a.active_length(), 4);

    let changed = frame_a.set_range(5, &[10, 20, 30])?;
    assert_eq!(changed, 3);
    assert_eq!(frame_a.active_length(), 8);

    let mut frame_b = frame_a.clone();
    assert!(frame_b.set_channel(512, 128)?);
    assert_eq!(frame_b.active_length(), 512);
    let diffs = frame_a.diff_channels(&frame_b);
    assert_eq!(diffs.len(), 1);
    assert!(diffs.contains(&512));

    assert_eq!(
        frame_a.set_channel(0, 1),
        Err(ArtNetDmxError::InvalidChannel { channel: 0 })
    );
    assert_eq!(
        frame_a.set_channel(513, 1),
        Err(ArtNetDmxError::InvalidChannel { channel: 513 })
    );
    assert_eq!(
        frame_a.set_range(511, &[1, 2, 3]),
        Err(ArtNetDmxError::InvalidChannelRange {
            start: 511,
            count: 3
        })
    );
    assert_eq!(
        DmxFrame512::from_slice(&[1]),
        Err(ArtNetDmxError::InvalidPayloadLength { length: 1 })
    );
    assert_eq!(
        DmxFrame512::from_slice(&[1, 2, 3]),
        Err(ArtNetDmxError::OddPayloadLength { length: 3 })
    );
    Ok(())
}

#[test]
fn artdmx_packet_encode_decode_roundtrip() -> Result<(), ArtNetDmxError> {
    let addr = ArtNetPortAddress::new(2, 4, 11)?;
    let mut frame = DmxFrame512::blank();
    frame.set_channel(1, 0xAA)?;
    frame.set_channel(256, 0x55)?;
    frame.set_channel(512, 0xFF)?;
    let packet = ArtDmxPacket::new(42, 3, addr, frame);
    let wire = packet.encode();

    assert_eq!(wire.len(), 18 + 512);
    assert_eq!(&wire[..8], b"Art-Net\0");
    assert_eq!(u16::from_le_bytes([wire[8], wire[9]]), 0x5000);
    assert_eq!(u16::from_be_bytes([wire[10], wire[11]]), 14);
    assert_eq!(wire[12], 42);
    assert_eq!(wire[13], 3);
    assert_eq!(wire[14], addr.sub_uni());
    assert_eq!(wire[15], addr.net());
    assert_eq!(u16::from_be_bytes([wire[16], wire[17]]), 512);

    let decoded = ArtDmxPacket::decode(&wire)?;
    assert_eq!(decoded, packet);
    Ok(())
}

#[test]
fn artdmx_packet_rejects_corrupted_headers() -> Result<(), ArtNetDmxError> {
    let addr = ArtNetPortAddress::new(0, 0, 1)?;
    let frame = DmxFrame512::from_slice(&[12, 34, 56, 78])?;
    let packet = ArtDmxPacket::new(1, 0, addr, frame);
    let base = packet.encode();

    assert_eq!(
        ArtDmxPacket::decode(&base[..10]),
        Err(ArtNetDmxError::PacketTooShort {
            actual: 10,
            expected_min: 20
        })
    );

    let mut bad_header = base.clone();
    bad_header[0] = b'X';
    assert_eq!(
        ArtDmxPacket::decode(&bad_header),
        Err(ArtNetDmxError::InvalidHeader)
    );

    let mut bad_op = base.clone();
    bad_op[8] = 0x00;
    bad_op[9] = 0x20;
    assert_eq!(
        ArtDmxPacket::decode(&bad_op),
        Err(ArtNetDmxError::UnsupportedOpCode { opcode: 0x2000 })
    );

    let mut bad_ver = base.clone();
    bad_ver[10] = 0;
    bad_ver[11] = 13;
    assert_eq!(
        ArtDmxPacket::decode(&bad_ver),
        Err(ArtNetDmxError::UnsupportedProtocolVersion { version: 13 })
    );

    let mut bad_len = base;
    bad_len[17] = 6;
    assert_eq!(
        ArtDmxPacket::decode(&bad_len),
        Err(ArtNetDmxError::PacketLengthMismatch {
            declared: 6,
            actual: 4
        })
    );
    Ok(())
}

#[test]
fn sync_state_throttling_and_keepalive() -> Result<(), ArtNetDmxError> {
    let policy = RefreshPolicy::new(40, 1000, 1, true)?;
    assert_eq!(policy.min_interval_us(), 25_000);
    assert_eq!(policy.keepalive_us(), 1_000_000);

    let addr = ArtNetPortAddress::new(1, 2, 3)?;
    let mut state = ArtNetUniverseSyncState::new(policy);
    state.register_universe(addr, 7);
    assert_eq!(state.registered_universes(), vec![addr]);

    let first = state.poll_due_packets(100_000)?;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].1, DispatchReason::InitialSync);
    assert_eq!(first[0].2.sequence(), 1);

    assert!(state.update_channel(addr, 10, 200)?);
    assert_eq!(state.pending_dirty_count(addr)?, 1);

    let throttled = state.poll_due_packets(110_000)?;
    assert!(throttled.is_empty());
    assert_eq!(state.stats(addr)?.throttled_ticks, 1);

    let flushed = state.poll_due_packets(125_000)?;
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].1, DispatchReason::DirtyFlush);
    assert_eq!(flushed[0].2.sequence(), 2);
    assert_eq!(flushed[0].2.frame().get_channel(10)?, 200);
    assert_eq!(state.pending_dirty_count(addr)?, 0);

    let idle = state.poll_due_packets(900_000)?;
    assert!(idle.is_empty());

    let keepalive = state.poll_due_packets(1_125_000)?;
    assert_eq!(keepalive.len(), 1);
    assert_eq!(keepalive[0].1, DispatchReason::KeepaliveResync);
    assert_eq!(keepalive[0].2.sequence(), 3);

    let stats = state.stats(addr)?;
    assert_eq!(stats.tx_packets, 3);
    assert_eq!(stats.dirty_packets, 1);
    assert_eq!(stats.keepalive_packets, 1);
    assert_eq!(stats.total_channel_updates, 1);

    assert_eq!(
        state.poll_due_packets(1_000_000),
        Err(ArtNetDmxError::ClockRegression {
            previous_us: 1_125_000,
            current_us: 1_000_000
        })
    );
    Ok(())
}

#[test]
fn policy_validation_and_chinese_errors() -> Result<(), ArtNetDmxError> {
    let bad_hz = RefreshPolicy::new(45, 500, 1, true);
    assert_eq!(
        bad_hz,
        Err(ArtNetDmxError::InvalidRefreshRateHz { hz: 45, max_hz: 44 })
    );
    if let Err(err) = bad_hz {
        assert!(err.to_string().contains("刷新率无效"));
    }

    let bad_keepalive = RefreshPolicy::new(40, 0, 1, true);
    assert_eq!(
        bad_keepalive,
        Err(ArtNetDmxError::InvalidKeepaliveMs { keepalive_ms: 0 })
    );
    if let Err(err) = bad_keepalive {
        assert!(err.to_string().contains("保活重发周期无效"));
    }

    let mut state = ArtNetUniverseSyncState::new(RefreshPolicy::default_live());
    let missing = ArtNetPortAddress::new(0, 0, 0)?;
    let err = state.update_channel(missing, 1, 1);
    assert_eq!(
        err,
        Err(ArtNetDmxError::UniverseNotRegistered { address: missing })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("未注册的目标宇宙"));
    }

    state.register_universe(missing, 0);
    assert_eq!(state.update_range(missing, 1, &[1, 2, 3])?, 3);
    assert!(state.unregister_universe(missing));
    assert!(!state.unregister_universe(missing));
    Ok(())
}
