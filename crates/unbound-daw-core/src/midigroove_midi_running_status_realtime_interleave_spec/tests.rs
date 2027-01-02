use super::{
    ByteKind, CodecError, DecoderConfig, EncoderConfig, RunningStatusDecoder, RunningStatusEncoder,
    StreamEvent, extract_realtime_stream, realtime_wire_delay_micros, verify_roundtrip,
};
use std::collections::BTreeMap;

#[test]
fn classify_midi_byte_ranges() {
    assert_eq!(ByteKind::classify(0x00), ByteKind::Data(0x00));
    assert_eq!(ByteKind::classify(0x7F), ByteKind::Data(0x7F));
    assert_eq!(ByteKind::classify(0x80), ByteKind::ChannelVoice(0x80));
    assert_eq!(ByteKind::classify(0x90), ByteKind::ChannelVoice(0x90));
    assert_eq!(ByteKind::classify(0xEF), ByteKind::ChannelVoice(0xEF));
    assert_eq!(ByteKind::classify(0xF0), ByteKind::SystemCommon(0xF0));
    assert_eq!(ByteKind::classify(0xF7), ByteKind::SystemCommon(0xF7));
    assert_eq!(ByteKind::classify(0xF8), ByteKind::SystemRealTime(0xF8));
    assert_eq!(ByteKind::classify(0xFF), ByteKind::SystemRealTime(0xFF));
    assert!(ByteKind::is_undefined_realtime(0xF9));
    assert!(ByteKind::is_undefined_realtime(0xFD));
    assert!(!ByteKind::is_undefined_realtime(0xF8));
}

#[test]
fn encode_compresses_consecutive_channel_voice_status() {
    let mut enc = RunningStatusEncoder::new(EncoderConfig::default());
    let b1 = enc.encode_channel_voice(0x90, &[60, 100]);
    assert_eq!(b1, Ok(vec![0x90, 60, 100]));
    let b2 = enc.encode_channel_voice(0x90, &[64, 110]);
    assert_eq!(b2, Ok(vec![64, 110]));
    let b3 = enc.encode_channel_voice(0x90, &[67, 90]);
    assert_eq!(b3, Ok(vec![67, 90]));
    assert_eq!(enc.metrics().status_bytes_omitted, 2);
    assert_eq!(enc.metrics().bytes_saved(), 2);
    assert_eq!(enc.metrics().raw_bytes_total, 9);
    assert_eq!(enc.metrics().emitted_bytes_total, 7);
}

#[test]
fn encode_periodic_status_refresh() {
    let cfg = EncoderConfig {
        enable_running_status: true,
        allow_realtime_interleave: true,
        drop_undefined_realtime: false,
        max_running_status_run: 2,
    };
    let mut enc = RunningStatusEncoder::new(cfg);
    assert_eq!(
        enc.encode_channel_voice(0xB0, &[1, 10]),
        Ok(vec![0xB0, 1, 10])
    );
    assert_eq!(enc.encode_channel_voice(0xB0, &[1, 20]), Ok(vec![1, 20]));
    assert_eq!(
        enc.encode_channel_voice(0xB0, &[1, 30]),
        Ok(vec![0xB0, 1, 30])
    );
    assert_eq!(enc.metrics().status_refreshes, 1);
    assert_eq!(enc.metrics().status_bytes_omitted, 1);
}

#[test]
fn encode_system_common_and_sysex_clear_running_status() {
    let mut enc = RunningStatusEncoder::new(EncoderConfig::default());
    assert_eq!(
        enc.encode_channel_voice(0x90, &[60, 100]),
        Ok(vec![0x90, 60, 100])
    );
    assert_eq!(enc.encode_system_common(0xF6, &[]), Ok(vec![0xF6]));
    assert_eq!(enc.running_status(), None);
    assert_eq!(
        enc.encode_channel_voice(0x90, &[62, 100]),
        Ok(vec![0x90, 62, 100])
    );
    assert_eq!(
        enc.encode_sysex(&[0x7E, 0x01]),
        Ok(vec![0xF0, 0x7E, 0x01, 0xF7])
    );
    assert_eq!(enc.running_status(), None);
    assert_eq!(
        enc.encode_channel_voice(0x90, &[64, 100]),
        Ok(vec![0x90, 64, 100])
    );
    assert_eq!(enc.metrics().system_common_clears, 1);
    assert_eq!(enc.metrics().sysex_clears, 1);
}

#[test]
fn decode_realtime_interleaved_inside_channel_and_running_status() {
    let wire = [0x90, 0xF8, 60, 0xFE, 100, 0xF8, 64, 0xFA, 110, 0xFB, 0xFC];
    let mut dec = RunningStatusDecoder::new(DecoderConfig::default());
    let events = dec.feed_bytes(&wire);
    assert_eq!(
        events,
        Ok(vec![
            StreamEvent::RealTime(0xF8),
            StreamEvent::RealTime(0xFE),
            StreamEvent::ChannelVoice {
                status: 0x90,
                data: vec![60, 100],
            },
            StreamEvent::RealTime(0xF8),
            StreamEvent::RealTime(0xFA),
            StreamEvent::ChannelVoice {
                status: 0x90,
                data: vec![64, 110],
            },
            StreamEvent::RealTime(0xFB),
            StreamEvent::RealTime(0xFC),
        ])
    );
    assert_eq!(dec.metrics().running_status_reuses, 1);
    assert_eq!(dec.metrics().realtime_inside_channel, 2);
    assert_eq!(dec.metrics().realtime_events, 6);
}

#[test]
fn decode_realtime_interleaved_inside_sysex() {
    let wire = [0xF0, 0x7E, 0xF8, 0x00, 0xFE, 0x06, 0xF7];
    let mut dec = RunningStatusDecoder::new(DecoderConfig::default());
    let events = dec.feed_bytes(&wire);
    assert_eq!(
        events,
        Ok(vec![
            StreamEvent::RealTime(0xF8),
            StreamEvent::RealTime(0xFE),
            StreamEvent::SysEx {
                payload: vec![0x7E, 0x00, 0x06],
                terminated: true,
            },
        ])
    );
    assert_eq!(dec.metrics().realtime_inside_sysex, 2);
}

#[test]
fn decode_one_byte_channel_voice_running_status() {
    let wire = [0xC1, 10, 11, 12];
    let mut dec = RunningStatusDecoder::new(DecoderConfig::default());
    let events = dec.feed_bytes(&wire);
    assert_eq!(
        events,
        Ok(vec![
            StreamEvent::ChannelVoice {
                status: 0xC1,
                data: vec![10],
            },
            StreamEvent::ChannelVoice {
                status: 0xC1,
                data: vec![11],
            },
            StreamEvent::ChannelVoice {
                status: 0xC1,
                data: vec![12],
            },
        ])
    );
    assert_eq!(dec.metrics().running_status_reuses, 2);
}

#[test]
fn decode_orphan_data_strict_and_lenient() {
    let mut lenient = RunningStatusDecoder::new(DecoderConfig::default());
    assert_eq!(lenient.feed_byte(60), Ok(None));
    assert_eq!(lenient.metrics().orphan_data_bytes, 1);

    let mut strict = RunningStatusDecoder::new(DecoderConfig {
        max_sysex_len: 16,
        reject_undefined_realtime: false,
        strict_orphan_data: true,
    });
    assert_eq!(
        strict.feed_byte(60),
        Err(CodecError::OrphanDataByte { byte: 60 })
    );
}

#[test]
fn decode_rejects_undefined_realtime_and_sysex_overflow() {
    let mut dec = RunningStatusDecoder::new(DecoderConfig {
        max_sysex_len: 2,
        reject_undefined_realtime: true,
        strict_orphan_data: false,
    });
    assert_eq!(
        dec.feed_byte(0xF9),
        Err(CodecError::UndefinedRealtimeRejected { byte: 0xF9 })
    );
    assert_eq!(dec.feed_byte(0xF0), Ok(None));
    assert_eq!(dec.feed_byte(1), Ok(None));
    assert_eq!(dec.feed_byte(2), Ok(None));
    assert_eq!(
        dec.feed_byte(3),
        Err(CodecError::SysExOverflow { limit: 2 })
    );
}

#[test]
fn encode_interleave_plan_and_extract() {
    let mut enc = RunningStatusEncoder::new(EncoderConfig::default());
    let mut plan = BTreeMap::new();
    plan.insert(0usize, vec![0xF8]);
    plan.insert(2usize, vec![0xFE, 0xFA]);
    let raw = [0x90, 60, 100];
    let mixed = enc.encode_with_interleaved_realtime(&raw, &plan);
    assert_eq!(mixed, Ok(vec![0xF8, 0x90, 60, 0xFE, 0xFA, 100]));
    let (rt, body) = extract_realtime_stream(&[0xF8, 0x90, 60, 0xFE, 0xFA, 100]);
    assert_eq!(rt, vec![0xF8, 0xFE, 0xFA]);
    assert_eq!(body, vec![0x90, 60, 100]);
}

#[test]
fn roundtrip_and_error_messages_are_chinese() {
    let events = vec![
        StreamEvent::ChannelVoice {
            status: 0x90,
            data: vec![60, 100],
        },
        StreamEvent::RealTime(0xF8),
        StreamEvent::ChannelVoice {
            status: 0x90,
            data: vec![64, 100],
        },
        StreamEvent::SystemCommon {
            status: 0xF2,
            data: vec![1, 2],
        },
        StreamEvent::ChannelVoice {
            status: 0x90,
            data: vec![67, 100],
        },
        StreamEvent::SysEx {
            payload: vec![0x7E, 0x7F],
            terminated: true,
        },
    ];
    let report = verify_roundtrip(&events, EncoderConfig::default(), DecoderConfig::default());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.status_bytes_omitted, 1);
        assert_eq!(r.realtime_events, 1);
        assert_eq!(r.bytes_saved, 1);
    }

    assert_eq!(realtime_wire_delay_micros(1, 31_250), Ok(320));
    assert_eq!(
        realtime_wire_delay_micros(1, 0),
        Err(CodecError::ZeroBaudRate)
    );

    let msg = format!("{}", CodecError::OrphanDataByte { byte: 0x3C });
    assert!(msg.contains("孤立数据字节"));
}
