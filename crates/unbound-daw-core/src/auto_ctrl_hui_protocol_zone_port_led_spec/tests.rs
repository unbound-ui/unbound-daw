use super::{
    ChannelStripControl, HeartbeatAction, HeartbeatConfig, HeartbeatState, HuiHeartbeatMonitor,
    HuiLedBank, HuiMessage, HuiSessionEngine, HuiSpecError, LedState, LedTarget, SwitchAction,
    SwitchPairDecoder, ZoneKind, decode_led_pair, decode_zone_port_switch_pair, encode_led_pair,
    encode_ping_message, encode_zone_port_switch_pair, is_ping_message,
};

#[test]
fn test_zone_port_switch_roundtrip_channel_and_transport() {
    let pair = encode_zone_port_switch_pair(
        3,
        ChannelStripControl::Mute.to_port(),
        SwitchAction::Pressed,
    )
    .ok()
    .into_iter()
    .next();
    assert!(pair.is_some());
    if let Some([z, p]) = pair {
        assert_eq!(z, [0xB0, 0x0F, 0x03]);
        assert_eq!(p, [0xB0, 0x2F, 0x42]);
        let ev = decode_zone_port_switch_pair(z, p);
        assert!(ev.is_ok());
        if let Ok(event) = ev {
            assert_eq!(event.zone, 3);
            assert_eq!(event.port, 2);
            assert_eq!(event.action, SwitchAction::Pressed);
            assert_eq!(event.zone_kind, ZoneKind::ChannelStrip(3));
            assert_eq!(event.strip_control, Some(ChannelStripControl::Mute));
        }
    }

    let transport = encode_zone_port_switch_pair(0x0E, 4, SwitchAction::Released);
    assert!(transport.is_ok());
    if let Ok([z, p]) = transport {
        assert_eq!(z, [0xB0, 0x0F, 0x0E]);
        assert_eq!(p, [0xB0, 0x2F, 0x04]);
        let ev = decode_zone_port_switch_pair(z, p);
        assert!(ev.is_ok());
        if let Ok(event) = ev {
            assert_eq!(event.zone_kind, ZoneKind::Transport);
            assert_eq!(event.strip_control, None);
            assert_eq!(event.action, SwitchAction::Released);
        }
    }
}

#[test]
fn test_switch_pair_decoder_and_error_paths() {
    let mut decoder = SwitchPairDecoder::new();
    let orphan = decoder.feed_cc([0xB0, 0x2F, 0x41]);
    assert!(matches!(
        orphan,
        Err(HuiSpecError::OrphanPortWithoutZone {
            cc: 0x2F,
            data: 0x41
        })
    ));

    assert_eq!(decoder.feed_cc([0xB0, 0x0F, 0x01]), Ok(None));
    assert_eq!(decoder.feed_cc([0xB0, 0x0F, 0x05]), Ok(None));
    assert_eq!(decoder.overwritten_zone_count(), 1);

    let msg = decoder.feed_cc([0xB0, 0x2F, 0x43]);
    assert!(matches!(
        msg,
        Ok(Some(HuiMessage::ZonePortSwitch(ev)))
            if ev.zone == 5 && ev.port == 3 && ev.strip_control == Some(ChannelStripControl::Solo)
    ));

    let bad_byte = decoder.feed_cc([0xB0, 0x0F, 0x80]);
    assert!(matches!(
        bad_byte,
        Err(HuiSpecError::InvalidMidiByte { byte: 0x80 })
    ));

    let bad_pair = decode_zone_port_switch_pair([0xB0, 0x0F, 0x00], [0xB0, 0x2C, 0x40]);
    assert!(matches!(
        bad_pair,
        Err(HuiSpecError::InvalidSwitchPair {
            first_cc: 0x0F,
            second_cc: 0x2C
        })
    ));

    let err_text = format!("{}", HuiSpecError::InvalidZone { zone: 0x20 });
    assert!(err_text.contains("Zone"));
    assert!(err_text.contains("0x20"));
}

#[test]
fn test_led_encode_decode_and_invalid_reserved_bits() {
    let target = LedTarget::channel_strip(2, ChannelStripControl::RecordArm);
    assert!(target.is_ok());
    if let Ok(t) = target {
        let pair = encode_led_pair(t, LedState::On);
        assert!(pair.is_ok());
        if let Ok([z, p]) = pair {
            assert_eq!(z, [0xB0, 0x0C, 0x02]);
            assert_eq!(p, [0xB0, 0x2C, 0x47]);
            let decoded = decode_led_pair(z, p);
            assert_eq!(decoded, Ok((t, LedState::On)));
        }
    }

    let bad_reserved = decode_led_pair([0xB0, 0x0C, 0x01], [0xB0, 0x2C, 0x61]);
    assert!(matches!(
        bad_reserved,
        Err(HuiSpecError::InvalidLedByte {
            zone: 0x01,
            raw_port_byte: 0x61
        })
    ));
}

#[test]
fn test_led_bank_dirty_flush_and_resync() {
    let mut bank = HuiLedBank::new();
    assert!(
        bank.set_channel_led(0, ChannelStripControl::Mute, LedState::On)
            .is_ok()
    );
    assert!(
        bank.set_channel_led(0, ChannelStripControl::Solo, LedState::On)
            .is_ok()
    );
    assert_eq!(bank.dirty_count(), 2);

    let snap = bank.channel_snapshot(0);
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert!(s.mute);
        assert!(s.solo);
        assert!(!s.select);
    }

    let flushed = bank.flush_dirty_commands();
    assert!(flushed.is_ok());
    if let Ok(cmds) = flushed {
        assert_eq!(cmds.len(), 2);
        assert_eq!(bank.dirty_count(), 0);
    }

    let t = LedTarget::channel_strip(0, ChannelStripControl::Mute);
    if let Ok(target) = t {
        bank.apply_hardware_feedback(target, LedState::Off);
        assert_eq!(bank.dirty_count(), 1);
    }

    let resync = bank.full_resync_commands();
    assert!(resync.is_ok());
    if let Ok(cmds) = resync {
        assert_eq!(cmds.len(), 2);
        assert_eq!(bank.dirty_count(), 0);
    }
}

#[test]
fn test_heartbeat_monitor_lifecycle_and_errors() {
    assert_eq!(
        HeartbeatConfig::new(0, 1000, 3),
        Err(HuiSpecError::InvalidPingInterval { interval_ms: 0 })
    );
    assert_eq!(
        HeartbeatConfig::new(1000, 0, 3),
        Err(HuiSpecError::InvalidTimeout { timeout_ms: 0 })
    );
    assert_eq!(
        HeartbeatConfig::new(1000, 1000, 0),
        Err(HuiSpecError::InvalidMaxMissedPings {
            max_missed_pings: 0
        })
    );

    let cfg = HeartbeatConfig {
        ping_interval_ms: 1000,
        timeout_ms: 2500,
        max_missed_pings: 2,
    };
    let mut mon = HuiHeartbeatMonitor::new(cfg);
    assert_eq!(mon.state(), HeartbeatState::Disconnected);

    let ping = encode_ping_message();
    assert!(is_ping_message(ping));
    assert!(!is_ping_message([0x90, 0x00, 0x7F]));

    assert_eq!(
        mon.record_ping_received(100),
        Ok(HeartbeatAction::Reconnected)
    );
    assert_eq!(mon.state(), HeartbeatState::Healthy);

    assert_eq!(mon.tick(100), Ok(HeartbeatAction::SendPing(ping)));
    assert_eq!(mon.missed_pings(), 1);
    assert_eq!(mon.state(), HeartbeatState::AwaitingAck);

    assert_eq!(
        mon.record_ping_received(50),
        Err(HuiSpecError::InvalidTimestamp {
            previous_ms: 100,
            current_ms: 50
        })
    );

    assert_eq!(mon.tick(1200), Ok(HeartbeatAction::SendPing(ping)));
    assert_eq!(mon.missed_pings(), 2);

    assert_eq!(
        mon.tick(2600),
        Ok(HeartbeatAction::ConnectionLost {
            missed_pings: 2,
            elapsed_ms: 2500
        })
    );
    assert_eq!(mon.state(), HeartbeatState::TimedOut);

    assert_eq!(
        mon.record_ping_received(3000),
        Ok(HeartbeatAction::Reconnected)
    );
    assert_eq!(mon.missed_pings(), 0);
}

#[test]
fn test_session_engine_reconnect_marks_leds_dirty() {
    let mut engine = HuiSessionEngine::new(HeartbeatConfig::standard());
    assert!(
        engine
            .leds_mut()
            .set_channel_led(1, ChannelStripControl::Select, LedState::On)
            .is_ok()
    );
    let initial = engine.flush_led_sync();
    assert!(initial.is_ok());
    assert_eq!(engine.leds().dirty_count(), 0);

    let ping = encode_ping_message();
    let res = engine.ingest_midi_3byte(ping, 500);
    assert_eq!(
        res,
        Ok((
            Some(HuiMessage::HeartbeatPing),
            HeartbeatAction::Reconnected
        ))
    );
    assert_eq!(engine.leds().dirty_count(), 1);

    let _ = engine.ingest_midi_3byte([0xB0, 0x0C, 0x01], 600);
    let _ = engine.ingest_midi_3byte([0xB0, 0x2C, 0x41], 601);
    assert_eq!(engine.leds().dirty_count(), 0);
}
