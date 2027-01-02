use super::*;

#[test]
fn fader_14bit_msb_lsb_pairing_and_roundtrip() {
    let mut session = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    let ch = match FaderChannel::new(3) {
        Ok(c) => c,
        Err(e) => return assert!(false, "通道创建失败：{e}"),
    };
    let target = match FaderValue14::new(0x2B45) {
        Ok(v) => v,
        Err(e) => return assert!(false, "推子值创建失败：{e}"),
    };
    let [msb_msg, lsb_msg] = session.encode_fader_feedback(ch, target);

    let first = session.decode_message(msb_msg, 100);
    assert_eq!(first, Ok(None));
    let second = session.decode_message(lsb_msg, 105);
    assert_eq!(
        second,
        Ok(Some(HuiFrameEvent::FaderMoved {
            fader: ch,
            value: target,
            msb: target.msb(),
            lsb: target.lsb(),
        }))
    );

    let state = match session.fader_state(ch) {
        Ok(s) => s,
        Err(e) => return assert!(false, "读取推子状态失败：{e}"),
    };
    assert_eq!(state.value, target);
    assert_eq!(state.pending_msb, None);
    assert_eq!(state.move_count, 1);
    assert_eq!(state.last_update_ms, 105);
}

#[test]
fn zone_port_selection_touch_and_channel_strip_snapshot() {
    let mut session = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    let zone = match ZoneId::new(2) {
        Ok(z) => z,
        Err(e) => return assert!(false, "分区创建失败：{e}"),
    };
    let mute = match PortId::new(ChannelStripPort::Mute.port_index()) {
        Ok(p) => p,
        Err(e) => return assert!(false, "端口创建失败：{e}"),
    };
    let touch = match PortId::new(ChannelStripPort::Touch.port_index()) {
        Ok(p) => p,
        Err(e) => return assert!(false, "端口创建失败：{e}"),
    };
    let ch = match FaderChannel::new(2) {
        Ok(c) => c,
        Err(e) => return assert!(false, "通道创建失败：{e}"),
    };

    let [z1, p1] = session.encode_zone_port_led(zone, mute, HuiSwitchState::On);
    let [z2, p2] = session.encode_zone_port_led(zone, touch, HuiSwitchState::On);
    let events = match session.decode_batch(&[(10, z1), (11, p1), (12, z2), (13, p2)]) {
        Ok(ev) => ev,
        Err(e) => return assert!(false, "批量解码失败：{e}"),
    };
    assert_eq!(events.len(), 4);

    let snap = match session.channel_strip_snapshot(ch) {
        Ok(s) => s,
        Err(e) => return assert!(false, "快照失败：{e}"),
    };
    assert!(snap.mute);
    assert!(snap.touched);
    assert!(!snap.solo);
    assert_eq!(session.zone_ports().total_active_ports(), 2);
}

#[test]
fn orphan_port_switch_and_reserved_bits_rejected() {
    let mut session = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    let orphan = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 0,
            controller: 0x2F,
            value: 0x41,
        },
        20,
    );
    assert_eq!(orphan, Err(HuiError::OrphanPortSwitch { raw_value: 0x41 }));
    assert_eq!(session.stats().orphan_port_count, 1);

    let select_zone = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 0,
            controller: 0x0F,
            value: 1,
        },
        21,
    );
    assert!(select_zone.is_ok());

    let reserved = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 0,
            controller: 0x2F,
            value: 0x50,
        },
        22,
    );
    assert_eq!(
        reserved,
        Err(HuiError::ReservedPortBits { raw_value: 0x50 })
    );
}

#[test]
fn ping_timeout_and_channel_filtering() {
    let mut session = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    assert!(session.is_ping_timed_out(1000));

    let ignored = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 5,
            controller: 0x0F,
            value: 0,
        },
        100,
    );
    assert_eq!(ignored, Ok(None));
    assert_eq!(session.stats().ignored_channel_count, 1);

    let ping = session.encode_ping();
    let res = session.decode_message(ping, 1000);
    assert_eq!(res, Ok(Some(HuiFrameEvent::ActiveSensingPing)));
    assert!(!session.is_ping_timed_out(3000));
    assert!(session.is_ping_timed_out(4000));
}

#[test]
fn coarse_mode_and_deadband_suppression() {
    let mut session = match HuiSession::new(HuiConfig::coarse_msb_only()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    let ev1 = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 0,
            controller: 0,
            value: 64,
        },
        10,
    );
    assert!(matches!(ev1, Ok(Some(HuiFrameEvent::FaderMoved { .. }))));

    let ev2 = session.decode_message(
        HuiMidiMessage::ControlChange {
            channel: 0,
            controller: 0x20,
            value: 8,
        },
        11,
    );
    assert_eq!(ev2, Ok(None));
    assert_eq!(session.stats().deadband_suppressed_count, 1);
}

#[test]
fn normalized_conversion_and_approx_db() {
    assert_eq!(FaderValue14::zero().approx_db(), f64::NEG_INFINITY);
    let unity = FaderValue14::unity();
    assert!(unity.approx_db().abs() < 1e-9);
    let max = FaderValue14::max();
    assert!((max.approx_db() - 10.0).abs() < 1e-9);

    let round = match FaderValue14::from_normalized(0.5) {
        Ok(v) => v,
        Err(e) => return assert!(false, "归一化转换失败：{e}"),
    };
    assert!((round.to_normalized() - 0.5).abs() < 0.001);
    assert!(FaderValue14::from_normalized(1.2).is_err());
    assert!(FaderValue14::from_normalized(f64::NAN).is_err());
}

#[test]
fn diff_fingerprint_and_audit_report() {
    let a = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    let mut b = match HuiSession::new(HuiConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "初始化失败：{e}"),
    };
    assert_eq!(a.fingerprint_fnv1a64(), b.fingerprint_fnv1a64());
    assert!(a.diff(&b).is_empty());

    let zone = match ZoneId::new(13) {
        Ok(z) => z,
        Err(e) => return assert!(false, "分区创建失败：{e}"),
    };
    let port = match PortId::new(4) {
        Ok(p) => p,
        Err(e) => return assert!(false, "端口创建失败：{e}"),
    };
    let [zm, pm] = b.encode_zone_port_led(zone, port, HuiSwitchState::On);
    let _ = b.decode_batch(&[(100, zm), (101, pm)]);
    let _ = b.decode_message(HuiMidiMessage::SysExPing, 102);

    assert_ne!(a.fingerprint_fnv1a64(), b.fingerprint_fnv1a64());
    let diff = a.diff(&b);
    assert_eq!(diff.zone_port_diffs.len(), 1);
    assert_eq!(diff.active_zone_after, Some(zone));

    let report = b.audit_integrity(500);
    assert_eq!(report.fader_count, 8);
    assert_eq!(report.active_port_count, 1);
    assert!(report.ping_alive);
}

#[test]
fn error_messages_are_simplified_chinese_and_zone_kinds_mapped() {
    let err = HuiError::InvalidFaderChannel { index: 9 };
    assert!(err.to_string().contains("无效的推子通道索引"));
    assert_eq!(
        ZoneId::new(0).map(ZoneId::kind),
        Ok(HuiZoneKind::ChannelStrip(0))
    );
    assert_eq!(
        ZoneId::new(13).map(ZoneId::kind),
        Ok(HuiZoneKind::Transport)
    );
    assert_eq!(ZoneId::new(29).map(ZoneId::kind), Ok(HuiZoneKind::Reserved));
    assert!(ZoneId::new(30).is_err());
    assert!(PortId::new(8).is_err());
}
