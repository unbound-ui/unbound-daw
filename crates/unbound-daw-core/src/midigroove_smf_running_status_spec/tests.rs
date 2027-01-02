use super::*;

#[test]
fn decode_vlq_handles_single_and_multibyte_values() {
    assert_eq!(decode_vlq(&[0x00], 0), Ok((0, 1)));
    assert_eq!(decode_vlq(&[0x7F], 0), Ok((127, 1)));
    assert_eq!(decode_vlq(&[0x81, 0x00], 0), Ok((128, 2)));
    assert_eq!(decode_vlq(&[0x83, 0x60], 0), Ok((480, 2)));
    assert_eq!(decode_vlq(&[0x87, 0x40], 0), Ok((960, 2)));
    assert_eq!(
        decode_vlq(&[0xFF, 0xFF, 0xFF, 0x7F], 0),
        Ok((0x0FFF_FFFF, 4))
    );
}

#[test]
fn decode_vlq_rejects_overflow_and_eof() {
    let eof_err = decode_vlq(&[0x81], 0).err();
    assert!(eof_err.is_some());
    assert_eq!(eof_err.map(|e| e.code), Some(DecodeErrorCode::PrematureEof));

    let overflow_err = decode_vlq(&[0x81, 0x80, 0x80, 0x80, 0x00], 0).err();
    assert!(overflow_err.is_some());
    assert_eq!(
        overflow_err.map(|e| e.code),
        Some(DecodeErrorCode::InvalidVlqOverflow)
    );
}

#[test]
fn running_status_reuses_channel_status_and_marks_implicit_note_off() {
    let data = [
        0x00, 0x90, 0x3C, 0x64, 0x30, 0x40, 0x5A, 0x30, 0x3C, 0x00, 0x00, 0x40, 0x00,
    ];
    let report = match decode_smf_track(&data, &DecodeConfig::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外解码失败: {err}");
            return;
        }
    };
    assert_eq!(validate_event_sequence(&report), Ok(()));
    assert_eq!(report.events.len(), 4);
    assert_eq!(report.stats.channel_events, 4);
    assert_eq!(report.stats.running_status_hits, 3);
    assert_eq!(report.stats.implicit_note_offs, 2);
    assert_eq!(report.final_running_status, Some(0x90));
    assert_eq!(report.consumed_bytes, data.len());
    assert_eq!(report.events[0].absolute_ticks, 0);
    assert_eq!(report.events[1].absolute_ticks, 48);
    assert_eq!(report.events[2].absolute_ticks, 96);
    assert_eq!(report.events[3].absolute_ticks, 96);
    assert_eq!(report.stats.channel_counts.get(&0), Some(&4));
    assert!(report.stats.channels_seen.contains(&0));
}

#[test]
fn sysex_and_meta_reset_running_status() {
    let data = [
        0x00, 0x91, 0x3C, 0x64, 0x00, 0xF0, 0x02, 0x7E, 0xF7, 0x00, 0x3C, 0x00,
    ];
    let err = decode_smf_track(&data, &DecodeConfig::default()).err();
    assert!(err.is_some());
    assert_eq!(err.map(|e| e.code), Some(DecodeErrorCode::OrphanDataByte));

    let valid_with_meta_and_sysex = [
        0x00, 0x91, 0x3C, 0x64, 0x10, 0xF0, 0x02, 0x7E, 0xF7, 0x10, 0x91, 0x40, 0x50, 0x10, 0xFF,
        0x03, 0x02, 0x41, 0x42, 0x10, 0xF7, 0x01, 0xF7, 0x00, 0xFF, 0x2F, 0x00,
    ];
    let report = match decode_smf_track(&valid_with_meta_and_sysex, &DecodeConfig::default()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外解码失败: {e}");
            return;
        }
    };
    assert_eq!(validate_event_sequence(&report), Ok(()));
    assert_eq!(report.stats.sysex_events, 2);
    assert_eq!(report.stats.meta_events, 2);
    assert_eq!(report.stats.channel_events, 2);
    assert_eq!(report.final_running_status, None);
    assert_eq!(
        report.stats.reset_counts.get(&ResetReason::SysexStart),
        Some(&1)
    );
    assert_eq!(
        report.stats.reset_counts.get(&ResetReason::MetaEvent),
        Some(&1)
    );
}

#[test]
fn one_byte_channel_messages_decode_correctly_with_running_status() {
    let data = [0x00, 0xC2, 0x05, 0x10, 0x08, 0x00, 0xD3, 0x40, 0x08, 0x50];
    let report = match decode_smf_track(&data, &DecodeConfig::default()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外解码失败: {e}");
            return;
        }
    };
    assert_eq!(report.events.len(), 4);
    assert_eq!(report.stats.running_status_hits, 2);
    assert_eq!(report.stats.channels_seen.len(), 2);
    assert!(report.stats.channels_seen.contains(&2));
    assert!(report.stats.channels_seen.contains(&3));
    if let DecodedEventKind::Channel(ref msg) = report.events[1].kind {
        assert_eq!(msg.kind, ChannelMessageKind::ProgramChange);
        assert_eq!(msg.data1, 0x08);
        assert_eq!(msg.data2, None);
        assert!(msg.used_running_status);
    } else {
        assert!(false, "期望为通道消息");
    }
}

#[test]
fn resync_policy_recovers_from_orphan_and_system_common() {
    let data = [
        0x00, 0x3C, 0x00, 0x90, 0x3C, 0x64, 0x00, 0xF3, 0x01, 0x00, 0x90, 0x40, 0x60,
    ];
    let cfg = DecodeConfig {
        policy: RecoveryPolicy::ResyncOnNextStatus,
        max_events: default_max_events(),
        max_payload_bytes: default_max_payload_bytes(),
    };
    let report = match decode_smf_track(&data, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "恢复模式不应中止: {e}");
            return;
        }
    };
    assert_eq!(validate_event_sequence(&report), Ok(()));
    assert_eq!(report.stats.channel_events, 2);
    assert_eq!(report.stats.error_count, 2);
    assert_eq!(report.stats.recovered_count, 2);
    assert_eq!(report.diagnostics[0].code, DecodeErrorCode::OrphanDataByte);
    assert_eq!(
        report.diagnostics[1].code,
        DecodeErrorCode::DisallowedSystemCommon
    );
    assert!(report.diagnostics[0].message.contains("孤立数据字节"));
    assert!(report.diagnostics[1].message.contains("系统公共字节"));
}

#[test]
fn ignore_realtime_policy_preserves_running_status() {
    let data = [0x00, 0x90, 0x3C, 0x64, 0x00, 0xF8, 0x18, 0x3C, 0x00];
    let cfg = DecodeConfig {
        policy: RecoveryPolicy::IgnoreRealTimeKeepStatus,
        max_events: default_max_events(),
        max_payload_bytes: default_max_payload_bytes(),
    };
    let report = match decode_smf_track(&data, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "忽略实时字节策略不应失败: {e}");
            return;
        }
    };
    assert_eq!(report.stats.realtime_ignored, 1);
    assert_eq!(report.stats.channel_events, 2);
    assert_eq!(report.stats.running_status_hits, 1);
    assert_eq!(report.stats.implicit_note_offs, 1);
    assert_eq!(report.final_running_status, Some(0x90));
}

#[test]
fn strict_mode_rejects_max_events_and_truncated_channel_data() {
    let truncated = [0x00, 0x90, 0x3C];
    let err = decode_smf_track(&truncated, &DecodeConfig::default()).err();
    assert_eq!(err.map(|e| e.code), Some(DecodeErrorCode::PrematureEof));

    let cfg = DecodeConfig {
        policy: RecoveryPolicy::Strict,
        max_events: 1,
        max_payload_bytes: default_max_payload_bytes(),
    };
    let two_events = [0x00, 0x90, 0x3C, 0x64, 0x00, 0x40, 0x64];
    let limit_err = decode_smf_track(&two_events, &cfg).err();
    assert_eq!(
        limit_err.map(|e| e.code),
        Some(DecodeErrorCode::MaxEventsExceeded)
    );
}
