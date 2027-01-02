use super::{
    BackpressureState, CoalescePolicy, OscAddress, OscAddressPattern, OscArg, OscBundle,
    OscBundleThrottler, OscMessage, OscPacket, OscRouteTable, OscTimetag, OscUdpSpecError,
    SubmitOutcome, ThrottleConfig, decode_bundle, decode_message, encode_bundle, encode_message,
    pack_messages_into_bundles, pad4,
};

fn build_msg(path: &str, args: Vec<OscArg>) -> Result<OscMessage, OscUdpSpecError> {
    Ok(OscMessage {
        address: OscAddress::parse(path)?,
        args,
    })
}

#[test]
fn address_validation_rejects_invalid_forms() {
    assert_eq!(OscAddress::parse(""), Err(OscUdpSpecError::EmptyAddress));
    assert_eq!(
        OscAddress::parse("track/1/gain"),
        Err(OscUdpSpecError::MissingLeadingSlash)
    );
    assert_eq!(
        OscAddress::parse("/track//gain"),
        Err(OscUdpSpecError::EmptySegment)
    );
    assert!(matches!(
        OscAddress::parse("/track/*/gain"),
        Err(OscUdpSpecError::InvalidAddressChar { .. })
    ));
    assert!(matches!(
        OscAddress::parse("/track/1 gain"),
        Err(OscUdpSpecError::InvalidAddressChar { .. })
    ));
    assert!(OscAddress::parse("/").is_ok());
    assert!(OscAddress::parse("/mixer/track/1/volume").is_ok());
}

#[test]
fn pattern_wildcards_match_expected_addresses() -> Result<(), OscUdpSpecError> {
    let star = OscAddressPattern::compile("/track/*/gain")?;
    assert!(star.matches(&OscAddress::parse("/track/1/gain")?));
    assert!(star.matches(&OscAddress::parse("/track/drums/gain")?));
    assert!(!star.matches(&OscAddress::parse("/track/1/2/gain")?));
    assert!(!star.matches(&OscAddress::parse("/track/1/pan")?));

    let single = OscAddressPattern::compile("/ch/?/mute")?;
    assert!(single.matches(&OscAddress::parse("/ch/1/mute")?));
    assert!(single.matches(&OscAddress::parse("/ch/A/mute")?));
    assert!(!single.matches(&OscAddress::parse("/ch/10/mute")?));

    let class = OscAddressPattern::compile("/bus/[1-4]/send")?;
    assert!(class.matches(&OscAddress::parse("/bus/1/send")?));
    assert!(class.matches(&OscAddress::parse("/bus/4/send")?));
    assert!(!class.matches(&OscAddress::parse("/bus/5/send")?));

    let negated = OscAddressPattern::compile("/bus/[!0-3]/send")?;
    assert!(!negated.matches(&OscAddress::parse("/bus/2/send")?));
    assert!(negated.matches(&OscAddress::parse("/bus/4/send")?));

    let group = OscAddressPattern::compile("/fx/{reverb,delay,chorus}/wet")?;
    assert!(group.matches(&OscAddress::parse("/fx/reverb/wet")?));
    assert!(group.matches(&OscAddress::parse("/fx/delay/wet")?));
    assert!(!group.matches(&OscAddress::parse("/fx/eq/wet")?));
    Ok(())
}

#[test]
fn pattern_syntax_errors_report_chinese_messages() {
    let err_bracket = OscAddressPattern::compile("/track/[1-4/gain");
    assert!(matches!(
        err_bracket,
        Err(OscUdpSpecError::UnclosedBracket { .. })
    ));
    if let Err(err) = err_bracket {
        assert!(err.to_string().contains("方括号未闭合"));
    }

    let err_brace = OscAddressPattern::compile("/fx/{a,b/wet");
    assert!(matches!(
        err_brace,
        Err(OscUdpSpecError::UnclosedBrace { .. })
    ));

    let err_range = OscAddressPattern::compile("/bus/[z-a]/send");
    assert!(matches!(
        err_range,
        Err(OscUdpSpecError::InvalidCharRange { .. })
    ));

    let err_empty = OscAddressPattern::compile("/fx/{}/wet");
    assert!(matches!(
        err_empty,
        Err(OscUdpSpecError::EmptyPatternGroup { .. })
    ));
}

#[test]
fn route_table_orders_exact_before_wildcard() -> Result<(), OscUdpSpecError> {
    let mut table = OscRouteTable::new();
    table.register("/track/*/gain", "wildcard_all")?;
    table.register("/track/1/gain", "exact_track_1")?;
    table.register("/track/[1-4]/gain", "range_1_to_4")?;

    let addr = OscAddress::parse("/track/1/gain")?;
    let hits = table.resolve(&addr);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].target_id, "exact_track_1");
    assert!(hits[0].is_exact);
    assert_eq!(hits[1].target_id, "range_1_to_4");
    assert_eq!(hits[2].target_id, "wildcard_all");

    assert!(table.unregister("/track/1/gain", "exact_track_1"));
    assert_eq!(table.route_count(), 2);
    Ok(())
}

#[test]
fn osc_message_codec_roundtrip_all_types() -> Result<(), OscUdpSpecError> {
    let tt = OscTimetag::from_nanos(12_345_678_900);
    let msg = build_msg(
        "/daw/track/1/params",
        vec![
            OscArg::Int32(-42),
            OscArg::Float32(0.75),
            OscArg::String("混音母线".to_string()),
            OscArg::Blob(vec![1, 2, 3, 4, 5]),
            OscArg::Int64(9_876_543_210),
            OscArg::Timetag(tt),
            OscArg::Bool(true),
            OscArg::Bool(false),
            OscArg::Nil,
            OscArg::Impulse,
        ],
    )?;

    assert_eq!(pad4(5), 8);
    assert_eq!(pad4(8), 8);

    let encoded = encode_message(&msg)?;
    assert_eq!(encoded.len() % 4, 0);
    let decoded = decode_message(&encoded)?;
    assert_eq!(decoded.address, msg.address);
    assert_eq!(decoded.args.len(), msg.args.len());
    assert_eq!(decoded.args[0], OscArg::Int32(-42));
    assert_eq!(decoded.args[1], OscArg::Float32(0.75));
    assert_eq!(decoded.args[2], OscArg::String("混音母线".to_string()));
    assert_eq!(decoded.args[3], OscArg::Blob(vec![1, 2, 3, 4, 5]));
    assert_eq!(decoded.args[4], OscArg::Int64(9_876_543_210));
    assert_eq!(decoded.args[6], OscArg::Bool(true));
    assert_eq!(decoded.args[7], OscArg::Bool(false));
    assert_eq!(decoded.args[8], OscArg::Nil);
    assert_eq!(decoded.args[9], OscArg::Impulse);
    Ok(())
}

#[test]
fn osc_message_rejects_nan_and_unaligned_packet() -> Result<(), OscUdpSpecError> {
    let nan_msg = build_msg("/track/1/gain", vec![OscArg::Float32(f32::NAN)])?;
    assert_eq!(
        encode_message(&nan_msg),
        Err(OscUdpSpecError::FloatNaNNotAllowed)
    );
    assert_eq!(
        decode_message(&[b'/', b'a', 0]),
        Err(OscUdpSpecError::InvalidAlignment { len: 3 })
    );
    Ok(())
}

#[test]
fn bundle_codec_and_nested_roundtrip() -> Result<(), OscUdpSpecError> {
    let m1 = build_msg("/a/1", vec![OscArg::Float32(1.0)])?;
    let m2 = build_msg("/b/2", vec![OscArg::Int32(7)])?;
    let inner = OscBundle {
        timetag: OscTimetag::from_nanos(5_000_000),
        elements: vec![OscPacket::Message(m2)],
    };
    let outer = OscBundle {
        timetag: OscTimetag::immediate(),
        elements: vec![OscPacket::Message(m1), OscPacket::Bundle(inner)],
    };

    let bytes = encode_bundle(&outer, 1200)?;
    let decoded = decode_bundle(&bytes)?;
    assert!(decoded.timetag.is_immediate());
    assert_eq!(decoded.elements.len(), 2);
    assert!(matches!(decoded.elements[0], OscPacket::Message(_)));
    assert!(matches!(decoded.elements[1], OscPacket::Bundle(_)));

    let too_small = encode_bundle(&outer, 24);
    assert!(matches!(
        too_small,
        Err(OscUdpSpecError::PayloadTooLarge { .. })
    ));
    Ok(())
}

#[test]
fn pack_messages_splits_by_mtu_limit() -> Result<(), OscUdpSpecError> {
    let mut messages = Vec::new();
    for idx in 0..8 {
        messages.push(build_msg(
            &format!("/track/{idx}/volume"),
            vec![OscArg::Float32(idx as f32 * 0.1)],
        )?);
    }
    let bundles = pack_messages_into_bundles(OscTimetag::immediate(), &messages, 128)?;
    assert!(bundles.len() >= 2);
    let mut total_msgs = 0usize;
    for b in &bundles {
        let raw = encode_bundle(b, 128)?;
        assert!(raw.len() <= 128);
        total_msgs += b.elements.len();
    }
    assert_eq!(total_msgs, messages.len());
    Ok(())
}

#[test]
fn throttler_coalesces_and_respects_backpressure_watermarks() -> Result<(), OscUdpSpecError> {
    let cfg = ThrottleConfig {
        window_us: 1_000,
        max_pending: 4,
        high_watermark: 3,
        low_watermark: 1,
        max_bundle_bytes: 512,
        max_batch_messages: 4,
    };
    let mut throttler = OscBundleThrottler::new(cfg)?;

    let m1 = build_msg("/t/1/gain", vec![OscArg::Float32(0.2)])?;
    let m1_next = build_msg("/t/1/gain", vec![OscArg::Float32(0.5)])?;
    let m1_delta = build_msg("/t/1/gain", vec![OscArg::Float32(0.25)])?;
    let m2 = build_msg("/t/2/gain", vec![OscArg::Float32(0.3)])?;
    let m3 = build_msg("/t/3/gain", vec![OscArg::Float32(0.4)])?;
    let m4 = build_msg("/t/4/gain", vec![OscArg::Float32(0.6)])?;
    let m5 = build_msg("/t/5/gain", vec![OscArg::Float32(0.7)])?;

    assert_eq!(
        throttler.submit(m1, 100, CoalescePolicy::KeepLatest),
        SubmitOutcome::Enqueued
    );
    assert_eq!(
        throttler.submit(m1_next, 200, CoalescePolicy::KeepLatest),
        SubmitOutcome::Coalesced
    );
    assert_eq!(
        throttler.submit(m1_delta, 250, CoalescePolicy::AccumulateFloat),
        SubmitOutcome::Coalesced
    );
    assert_eq!(
        throttler.submit(m2, 300, CoalescePolicy::KeepFirst),
        SubmitOutcome::Enqueued
    );
    assert_eq!(
        throttler.submit(m3, 350, CoalescePolicy::KeepLatest),
        SubmitOutcome::Enqueued
    );
    assert_eq!(throttler.backpressure_state(), BackpressureState::Elevated);
    assert_eq!(
        throttler.submit(m4, 400, CoalescePolicy::KeepLatest),
        SubmitOutcome::Enqueued
    );
    assert_eq!(throttler.backpressure_state(), BackpressureState::Saturated);
    assert_eq!(
        throttler.submit(m5, 450, CoalescePolicy::DropWhenFull),
        SubmitOutcome::Dropped
    );
    assert_eq!(throttler.oldest_pending_age_us(600), Some(500));

    let first_flush = throttler.flush_due(600, OscTimetag::immediate())?;
    assert_eq!(first_flush.len(), 1);
    assert_eq!(first_flush[0].elements.len(), 4);
    assert_eq!(throttler.backpressure_state(), BackpressureState::Normal);
    assert_eq!(throttler.metrics().coalesced, 2);
    assert_eq!(throttler.metrics().dropped, 1);

    let m6 = build_msg("/t/6/gain", vec![OscArg::Float32(0.9)])?;
    assert_eq!(
        throttler.submit(m6, 900, CoalescePolicy::KeepLatest),
        SubmitOutcome::Enqueued
    );
    assert!(
        throttler
            .flush_due(1_200, OscTimetag::immediate())?
            .is_empty()
    );
    let second_flush = throttler.flush_due(1_700, OscTimetag::immediate())?;
    assert_eq!(second_flush.len(), 1);
    assert_eq!(second_flush[0].elements.len(), 1);
    Ok(())
}

#[test]
fn throttle_config_validation_guards_invariants() {
    let mut cfg = ThrottleConfig::default_daw();
    assert!(cfg.validate().is_ok());

    cfg.window_us = 0;
    assert!(matches!(
        cfg.validate(),
        Err(OscUdpSpecError::InvalidInterval { value: 0 })
    ));

    cfg = ThrottleConfig::default_daw();
    cfg.low_watermark = cfg.high_watermark + 1;
    assert_eq!(cfg.validate(), Err(OscUdpSpecError::InvalidWatermark));
}
