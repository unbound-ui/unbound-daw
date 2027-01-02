use super::{
    HuiFaderBank, HuiHeartbeatAction, HuiHeartbeatConfig, HuiHeartbeatMonitor, HuiHeartbeatState,
    HuiProtocolError, HuiScribbleStripCache, HuiStripFunction, HuiZonePortKey, HuiZonePortMatrix,
    decode_scribble_sysex, encode_scribble_sysex, format_scribble_ascii_4,
};

#[test]
fn heartbeat_handshake_online_and_timeout_reconnect() -> Result<(), HuiProtocolError> {
    let config = HuiHeartbeatConfig {
        ping_interval_ms: 500,
        timeout_ms: 1500,
        max_missed_pings: 2,
        max_reconnect_attempts: 2,
        reconnect_backoff_ms: 200,
    };
    let mut monitor = HuiHeartbeatMonitor::new(config)?;
    assert_eq!(monitor.state(), HuiHeartbeatState::Disconnected);

    let start = monitor.start_handshake(100);
    assert_eq!(start, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));
    assert_eq!(monitor.state(), HuiHeartbeatState::WaitingAck);

    let ack = monitor.on_inbound_ping([0x90, 0x00, 0x7F], 250)?;
    assert_eq!(ack, HuiHeartbeatAction::MarkOnline);
    assert_eq!(monitor.state(), HuiHeartbeatState::Online);

    let periodic = monitor.tick(760);
    assert_eq!(periodic, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));

    let miss_one = monitor.tick(1750);
    assert_eq!(miss_one, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));
    assert_eq!(monitor.missed_pings(), 1);

    let reconnect = monitor.tick(1760);
    assert_eq!(
        reconnect,
        HuiHeartbeatAction::EnterReconnecting {
            attempt: 1,
            delay_ms: 200,
        }
    );
    assert_eq!(monitor.state(), HuiHeartbeatState::Reconnecting);

    assert_eq!(monitor.tick(1959), HuiHeartbeatAction::None);
    let retry = monitor.tick(1960);
    assert_eq!(retry, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));

    let miss_a = monitor.tick(1970);
    assert_eq!(miss_a, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));
    let reconnect_2 = monitor.tick(1980);
    assert_eq!(
        reconnect_2,
        HuiHeartbeatAction::EnterReconnecting {
            attempt: 2,
            delay_ms: 400,
        }
    );

    let retry_2 = monitor.tick(2380);
    assert_eq!(retry_2, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));
    let miss_b = monitor.tick(2390);
    assert_eq!(miss_b, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x00]));
    let fault = monitor.tick(2400);
    assert_eq!(fault, HuiHeartbeatAction::MarkFaulted { attempts: 3 });
    assert_eq!(monitor.state(), HuiHeartbeatState::Faulted);
    Ok(())
}

#[test]
fn heartbeat_inbound_ping_request_replies_ack() -> Result<(), HuiProtocolError> {
    let mut monitor = HuiHeartbeatMonitor::new(HuiHeartbeatConfig::default())?;
    let reply = monitor.on_inbound_ping([0x90, 0x00, 0x00], 50)?;
    assert_eq!(reply, HuiHeartbeatAction::SendPing([0x90, 0x00, 0x7F]));
    assert_eq!(monitor.state(), HuiHeartbeatState::Online);
    assert!(HuiHeartbeatMonitor::parse_ping_packet([0x90, 0x01, 0x7F]).is_err());
    Ok(())
}

#[test]
fn heartbeat_config_validation_returns_chinese_error() {
    let bad = HuiHeartbeatConfig {
        ping_interval_ms: 2000,
        timeout_ms: 1000,
        ..HuiHeartbeatConfig::default()
    };
    let err = match HuiHeartbeatMonitor::new(bad) {
        Ok(_) => String::new(),
        Err(e) => e.to_zh_message(),
    };
    assert!(err.contains("心跳超时阈值"));
}

#[test]
fn zone_port_matrix_press_release_and_errors() -> Result<(), HuiProtocolError> {
    let mut matrix = HuiZonePortMatrix::new();
    let unexpected = matrix.ingest_cc([0xB0, 0x2F, 0x42]);
    assert_eq!(unexpected, Err(HuiProtocolError::UnexpectedPortWithoutZone));

    let packets =
        HuiZonePortMatrix::encode_switch_packets(3, HuiStripFunction::Mute.port_index(), true)?;
    assert_eq!(matrix.ingest_cc(packets[0])?, None);
    assert_eq!(matrix.pending_zone(), Some(3));
    let event = matrix.ingest_cc(packets[1])?;
    assert_eq!(
        event.map(|ev| (ev.key, ev.pressed)),
        Some((HuiZonePortKey { zone: 3, port: 2 }, true))
    );
    assert!(matrix.is_pressed(3, 2));
    assert_eq!(matrix.active_keys().len(), 1);
    assert_eq!(
        HuiStripFunction::from_port_index(2),
        Some(HuiStripFunction::Mute)
    );

    let release = HuiZonePortMatrix::encode_switch_packets(3, 2, false)?;
    assert_eq!(matrix.ingest_cc(release[0])?, None);
    let rel_ev = matrix.ingest_cc(release[1])?;
    assert_eq!(rel_ev.map(|ev| ev.pressed), Some(false));
    assert!(!matrix.is_pressed(3, 2));
    assert!(matrix.active_keys().is_empty());
    Ok(())
}

#[test]
fn dual_byte_fader_sync_and_touch_guard() -> Result<(), HuiProtocolError> {
    let mut bank = HuiFaderBank::new();
    let packets = HuiFaderBank::encode_fader_packets(2, 12345)?;
    assert_eq!(bank.ingest_fader_cc(packets[0])?, None);
    let update = bank.ingest_fader_cc(packets[1])?;
    assert_eq!(
        update.map(|u| (u.channel, u.position_14bit)),
        Some((2, 12345))
    );

    let (msb, lsb) = HuiFaderBank::split_14bit(16383)?;
    assert_eq!(HuiFaderBank::combine_14bit(msb, lsb)?, 16383);
    assert!((HuiFaderBank::normalize_14bit(16383)? - 1.0).abs() < 1e-6);

    let mut matrix = HuiZonePortMatrix::new();
    let touch_on = HuiZonePortMatrix::encode_switch_packets(2, 0, true)?;
    let _ = matrix.ingest_cc(touch_on[0])?;
    if let Some(ev) = matrix.ingest_cc(touch_on[1])? {
        assert_eq!(bank.apply_touch_event(ev), None);
    }
    assert!(bank.channel_state(2)?.touched);
    assert_eq!(bank.sync_host_target(2, 8192)?, None);
    assert_eq!(bank.channel_state(2)?.position_14bit, 12345);

    let touch_off = HuiZonePortMatrix::encode_switch_packets(2, 0, false)?;
    let _ = matrix.ingest_cc(touch_off[0])?;
    let snap = match matrix.ingest_cc(touch_off[1])? {
        Some(ev) => bank.apply_touch_event(ev),
        None => None,
    };
    assert_eq!(snap, Some(HuiFaderBank::encode_fader_packets(2, 8192)?));
    assert_eq!(bank.channel_state(2)?.position_14bit, 8192);
    assert!(!bank.channel_state(2)?.touched);
    assert!(HuiFaderBank::encode_fader_packets(8, 0).is_err());
    assert!(HuiFaderBank::split_14bit(16384).is_err());
    Ok(())
}

#[test]
fn scribble_strip_ascii_truncation_sysex_and_cache() -> Result<(), HuiProtocolError> {
    assert_eq!(format_scribble_ascii_4("Guitar"), *b"Guit");
    assert_eq!(format_scribble_ascii_4("Vo"), *b"Vo  ");
    assert_eq!(format_scribble_ascii_4("主唱\n"), *b"    ");
    assert_eq!(format_scribble_ascii_4("A\x07B\x7FC"), *b"A B ");

    let frame = encode_scribble_sysex(5, "BassLead")?;
    let (ch, text) = decode_scribble_sysex(&frame)?;
    assert_eq!(ch, 5);
    assert_eq!(text, *b"Bass");

    let mut cache = HuiScribbleStripCache::new();
    let first = cache.update_if_changed(5, "BassLead")?;
    assert_eq!(first, Some(frame));
    let duplicate = cache.update_if_changed(5, "BassSolo")?;
    assert_eq!(duplicate, None);
    let changed = cache.update_if_changed(5, "Drum")?;
    assert!(changed.is_some());
    assert_eq!(cache.get(5), Some(*b"Drum"));

    let mut bad = frame;
    bad[12] = 0x00;
    assert_eq!(
        decode_scribble_sysex(&bad),
        Err(HuiProtocolError::InvalidSysExFrame)
    );
    Ok(())
}
