use std::collections::BTreeSet;

use super::*;

fn star_seg(prefix: &str, suffix: &str) -> String {
    format!("{prefix}/{}/{}", "*", suffix)
}

fn make_rule(route_id: &str, pattern: &str, param: &str) -> FeedbackRouteRule {
    FeedbackRouteRule {
        route_id: String::from(route_id),
        address_pattern: String::from(pattern),
        parameter_id: String::from(param),
        direction: RouteDirection::Bidirectional,
        deadband: 0.01,
        min_interval_ticks: 10,
        suppress_source_echo: true,
        clamp_range: Some((0.0, 1.0)),
    }
}

#[test]
fn osc_address_validation_accepts_valid_and_rejects_malformed() {
    assert_eq!(validate_osc_address("/track/1/volume"), Ok(()));
    assert_eq!(validate_osc_address("/"), Ok(()));
    assert_eq!(validate_osc_address(""), Err(OscRouterError::EmptyAddress));
    assert_eq!(
        validate_osc_address("track/1"),
        Err(OscRouterError::AddressMustStartWithSlash)
    );
    let double_slash = format!("{}{}", "/", "/track/1");
    assert_eq!(
        validate_osc_address(&double_slash),
        Err(OscRouterError::EmptyAddressSegment)
    );
    assert_eq!(
        validate_osc_address("/track/1/"),
        Err(OscRouterError::EmptyAddressSegment)
    );
    assert_eq!(
        validate_osc_address("/track/1 volume"),
        Err(OscRouterError::InvalidAddressCharacter { ch: ' ' })
    );
    assert_eq!(
        validate_osc_address(&star_seg("/track", "volume")),
        Err(OscRouterError::InvalidAddressCharacter { ch: '*' })
    );
}

#[test]
fn osc_pattern_wildcards_match_star_question_brackets_and_braces() {
    assert_eq!(
        osc_address_matches(&star_seg("/track", "volume"), "/track/12/volume"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches(&star_seg("/track", "volume"), "/track/12/send/volume"),
        Ok(false)
    );
    assert_eq!(
        osc_address_matches("/track/?/mute", "/track/4/mute"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches("/track/?/mute", "/track/14/mute"),
        Ok(false)
    );
    assert_eq!(
        osc_address_matches("/track/[1-4]/pan", "/track/3/pan"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches("/track/[!1-4]/pan", "/track/3/pan"),
        Ok(false)
    );
    assert_eq!(
        osc_address_matches("/track/[!1-4]/pan", "/track/9/pan"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches("/mixer/{volume,pan,mute}", "/mixer/pan"),
        Ok(true)
    );
    assert_eq!(
        osc_address_matches("/mixer/{volume,pan,mute}", "/mixer/solo"),
        Ok(false)
    );
}

#[test]
fn osc_pattern_rejects_unmatched_or_empty_groups() {
    assert_eq!(
        validate_osc_pattern("/track/[1-4/pan"),
        Err(OscRouterError::UnmatchedPatternBracket)
    );
    assert_eq!(
        validate_osc_pattern("/track/[]/pan"),
        Err(OscRouterError::EmptyPatternGroup)
    );
    assert_eq!(
        validate_osc_pattern("/track/[!]/pan"),
        Err(OscRouterError::EmptyPatternGroup)
    );
    assert_eq!(
        validate_osc_pattern("/mixer/{a,}/pan"),
        Err(OscRouterError::EmptyPatternGroup)
    );
    assert_eq!(
        validate_osc_pattern("/mixer/{a,b"),
        Err(OscRouterError::UnmatchedPatternBracket)
    );
}

#[test]
fn osc_message_codec_roundtrips_all_type_tags_with_4byte_alignment() {
    let msg = match OscMessage::new(
        "/daw/channel/1/state",
        vec![
            OscArg::Int32(-42),
            OscArg::Float32(0.75),
            OscArg::OscString(String::from("主混音")),
            OscArg::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01]),
            OscArg::True,
            OscArg::False,
            OscArg::Nil,
            OscArg::Impulse,
        ],
    ) {
        Ok(m) => m,
        Err(e) => {
            assert_eq!(Ok::<(), OscRouterError>(()), Err(e));
            return;
        }
    };

    let bytes = match encode_osc_message(&msg) {
        Ok(b) => b,
        Err(e) => {
            assert_eq!(Ok::<(), OscRouterError>(()), Err(e));
            return;
        }
    };
    assert_eq!(bytes.len() % 4, 0);

    let decoded = decode_osc_message(&bytes);
    assert_eq!(decoded, Ok(msg));
}

#[test]
fn osc_message_codec_rejects_bad_alignment_dirty_padding_and_non_finite_float() {
    assert_eq!(
        decode_osc_message(&[b'/', b'a', 0]),
        Err(OscRouterError::InvalidAlignment { len: 3 })
    );

    let msg = match OscMessage::new("/a", vec![OscArg::Int32(7)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut encoded = match encode_osc_message(&msg) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    encoded[3] = 0xFF;
    assert_eq!(
        decode_osc_message(&encoded),
        Err(OscRouterError::NonZeroPaddingByte { offset: 3 })
    );

    let mut with_trailing = match encode_osc_message(&msg) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    with_trailing.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(
        decode_osc_message(&with_trailing),
        Err(OscRouterError::TrailingBytes { remaining: 4 })
    );

    let missing_comma = [b'/', b'a', 0, 0, b'i', 0, 0, 0];
    assert_eq!(
        decode_osc_message(&missing_comma),
        Err(OscRouterError::MissingTypeTagComma)
    );

    let bad_utf8 = [b'/', 0xFF, 0, 0, b',', 0, 0, 0];
    assert_eq!(
        decode_osc_message(&bad_utf8),
        Err(OscRouterError::InvalidUtf8String)
    );

    assert_eq!(
        OscMessage::new("/bad", vec![OscArg::Float32(f32::NAN)]),
        Err(OscRouterError::NonFiniteFloat)
    );
    assert_eq!(
        OscMessage::new("/bad", vec![OscArg::OscString(String::from("a\0b"))]),
        Err(OscRouterError::EmbeddedNullInString)
    );
    assert_eq!(
        OscTypeTag::from_char('z'),
        Err(OscRouterError::UnsupportedTypeTag { tag: 'z' })
    );
}

#[test]
fn osc_bundle_nested_codec_depth_limit_and_timetag_monotonicity() {
    let parent_tt = match NtpTimetag::from_millis(10_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let child_tt = match NtpTimetag::from_millis(10_500) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let earlier_tt = match NtpTimetag::from_millis(9_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(parent_tt.seconds(), 10);
    assert_eq!(parent_tt.to_millis(), 10_000);
    assert_eq!(NtpTimetag::immediate().to_millis(), 0);
    assert!(child_tt.fraction() > 0);

    let m1 = match OscMessage::new("/t/1", vec![OscArg::Float32(0.5)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let m2 = match OscMessage::new("/t/2", vec![OscArg::True]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let inner = match OscBundle::new(child_tt, vec![OscPacket::Message(m2.clone())]) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let outer = match OscBundle::new(
        parent_tt,
        vec![OscPacket::Message(m1), OscPacket::Bundle(inner)],
    ) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let wire = match encode_osc_packet(&OscPacket::Bundle(outer.clone())) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(wire.len() % 4, 0);
    assert_eq!(decode_osc_packet(&wire), Ok(OscPacket::Bundle(outer)));

    let bad_inner = OscBundle {
        timetag: earlier_tt,
        elements: vec![OscPacket::Message(m2.clone())],
    };
    assert_eq!(
        OscBundle::new(parent_tt, vec![OscPacket::Bundle(bad_inner)]),
        Err(OscRouterError::NestedTimetagBeforeParent)
    );
    assert_eq!(
        NtpTimetag::from_raw(0),
        Err(OscRouterError::InvalidTimetagZero)
    );

    let mut deep = OscPacket::Message(m2);
    for _ in 0..9 {
        deep = OscPacket::Bundle(OscBundle {
            timetag: NtpTimetag::immediate(),
            elements: vec![deep],
        });
    }
    assert_eq!(
        encode_osc_packet(&deep),
        Err(OscRouterError::BundleDepthExceeded { max_depth: 8 })
    );

    let bad_header = b"#bundleX\0\0\0\0\0\0\0\x01";
    assert_eq!(
        decode_osc_packet(bad_header),
        Err(OscRouterError::InvalidBundleHeader)
    );
}

#[test]
fn scheduler_handles_immediate_future_reordering_expired_and_capacity() {
    let t100 = match NtpTimetag::from_millis(100_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let t090 = match NtpTimetag::from_millis(90_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let t110 = match NtpTimetag::from_millis(110_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let t120 = match NtpTimetag::from_millis(120_000) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let policy = SchedulerPolicy {
        max_pending_messages: 2,
        max_late_tolerance_ticks: 0,
    };
    let mut sched = match OscBundleScheduler::new(t100, policy) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sched.current_time(), t100);

    let mk_msg = |addr: &str| match OscMessage::new(addr, vec![OscArg::Impulse]) {
        Ok(m) => m,
        Err(_) => OscMessage {
            address: String::from("/fallback"),
            args: Vec::new(),
        },
    };

    let expired_bundle = OscPacket::Bundle(OscBundle {
        timetag: t090,
        elements: vec![OscPacket::Message(mk_msg("/expired"))],
    });
    let r_exp = sched.ingest_packet("c1", expired_bundle, t100);
    assert_eq!(
        r_exp,
        Ok(IngestReport {
            executed_immediately: 0,
            queued_for_future: 0,
            dropped_expired: 1,
        })
    );

    let future_late = OscPacket::Bundle(OscBundle {
        timetag: t120,
        elements: vec![OscPacket::Message(mk_msg("/at120"))],
    });
    let future_early = OscPacket::Bundle(OscBundle {
        timetag: t110,
        elements: vec![OscPacket::Message(mk_msg("/at110"))],
    });
    let future_overflow = OscPacket::Bundle(OscBundle {
        timetag: t120,
        elements: vec![OscPacket::Message(mk_msg("/overflow"))],
    });
    let immediate = OscPacket::Bundle(OscBundle {
        timetag: NtpTimetag::immediate(),
        elements: vec![OscPacket::Message(mk_msg("/now"))],
    });

    assert!(sched.ingest_packet("c1", future_late, t100).is_ok());
    assert!(sched.ingest_packet("c1", future_early, t100).is_ok());
    assert_eq!(
        sched.ingest_packet("c1", future_overflow, t100),
        Err(OscRouterError::SchedulerCapacityExceeded { max_capacity: 2 })
    );
    assert!(sched.ingest_packet("c1", immediate, t100).is_ok());

    let at_100 = match sched.advance_and_drain(t100) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(at_100.len(), 1);
    assert_eq!(at_100[0].message.address, "/now");

    let at_120 = match sched.advance_and_drain(t120) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(at_120.len(), 2);
    assert_eq!(at_120[0].message.address, "/at110");
    assert_eq!(at_120[1].message.address, "/at120");
    assert_eq!(sched.stats().total_dropped_expired, 1);
    assert_eq!(
        sched.advance_and_drain(t110),
        Err(OscRouterError::ClockRegression)
    );
}

#[test]
fn feedback_router_suppresses_source_echo_deadband_and_coalesces_diffs() {
    let mut router = match OscFeedbackRouter::new(FeedbackRouterConfig::standard()) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        router
            .register_route(make_rule(
                "vol",
                &star_seg("/track", "volume"),
                "track.volume"
            ))
            .is_ok()
    );
    let mut subs = BTreeSet::new();
    subs.insert(String::from("vol"));
    assert!(router.register_client("ipad", subs.clone()).is_ok());
    assert!(router.register_client("touchosc", subs).is_ok());

    let msg = match OscMessage::new("/track/1/volume", vec![OscArg::Float32(0.8)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let events = match router.route_inbound("ipad", &msg, 100) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].value, OscArg::Float32(0.8));

    let batches = match router.flush_feedback_bundles(NtpTimetag::immediate(), 100) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].client_id, "touchosc");
    assert_eq!(batches[0].bundles.len(), 1);

    let echo_back = match OscMessage::new("/track/1/volume", vec![OscArg::Float32(0.805)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let echo_events = match router.route_inbound("touchosc", &echo_back, 110) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(echo_events.is_empty());

    assert!(
        router
            .publish_parameter_feedback("vol", "/track/1/volume", OscArg::Float32(0.804), None, 115)
            .is_ok()
    );
    assert!(
        router
            .publish_parameter_feedback("vol", "/track/1/volume", OscArg::Float32(0.5), None, 116)
            .is_ok()
    );
    assert!(
        router
            .publish_parameter_feedback("vol", "/track/1/volume", OscArg::Float32(0.25), None, 117)
            .is_ok()
    );

    let flushed = match router.flush_feedback_bundles(NtpTimetag::immediate(), 120) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(flushed.len(), 2);
    assert_eq!(flushed[0].client_id, "ipad");
    assert_eq!(flushed[1].client_id, "touchosc");
    assert_eq!(
        flushed[1].bundles[0].elements,
        vec![OscPacket::Message(OscMessage {
            address: String::from("/track/1/volume"),
            args: vec![OscArg::Float32(0.25)],
        })]
    );
    let stats = router.stats();
    assert!(stats.suppressed_source_echoes >= 2);
    assert!(stats.suppressed_deadband >= 1);
    assert!(stats.coalesced_overwrites >= 1);
}

#[test]
fn feedback_router_enforces_throttling_chunking_clamping_and_validation() {
    let cfg = FeedbackRouterConfig {
        echo_suppression_ticks: 50,
        max_messages_per_bundle: 2,
    };
    let mut router = match OscFeedbackRouter::new(cfg) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        router
            .register_route(make_rule("pan", &star_seg("/track", "pan"), "track.pan"))
            .is_ok()
    );
    assert_eq!(
        router.register_route(make_rule("pan", &star_seg("/track", "pan"), "track.pan")),
        Err(OscRouterError::DuplicateRouteId {
            route_id: String::from("pan"),
        })
    );

    let mut inbound_only = make_rule("in_only", "/transport/play", "transport.play");
    inbound_only.direction = RouteDirection::InboundOnly;
    assert!(router.register_route(inbound_only).is_ok());

    let mut subs = BTreeSet::new();
    subs.insert(String::from("pan"));
    assert!(router.register_client("ctrl", subs.clone()).is_ok());
    assert_eq!(
        router.register_client("ctrl", subs),
        Err(OscRouterError::DuplicateClientId {
            client_id: String::from("ctrl"),
        })
    );
    assert!(
        router
            .publish_parameter_feedback("in_only", "/transport/play", OscArg::True, None, 100)
            .is_err()
    );

    let clamped_in = match OscMessage::new("/track/1/pan", vec![OscArg::Float32(2.5)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ev = match router.route_inbound("ctrl", &clamped_in, 100) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(ev[0].value, OscArg::Float32(1.0));

    assert!(
        router
            .publish_parameter_feedback("pan", "/track/1/pan", OscArg::Float32(0.2), None, 200)
            .is_ok()
    );
    assert!(
        router
            .publish_parameter_feedback("pan", "/track/2/pan", OscArg::Float32(0.4), None, 200)
            .is_ok()
    );
    assert!(
        router
            .publish_parameter_feedback("pan", "/track/3/pan", OscArg::Float32(0.6), None, 200)
            .is_ok()
    );
    let chunked = match router.flush_feedback_bundles(NtpTimetag::immediate(), 200) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(chunked.len(), 1);
    assert_eq!(chunked[0].bundles.len(), 2);
    assert_eq!(chunked[0].bundles[0].elements.len(), 2);
    assert_eq!(chunked[0].bundles[1].elements.len(), 1);

    assert!(
        router
            .publish_parameter_feedback("pan", "/track/1/pan", OscArg::Float32(0.9), None, 205)
            .is_ok()
    );
    let throttled = match router.flush_feedback_bundles(NtpTimetag::immediate(), 205) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(throttled.is_empty());
    assert_eq!(router.stats().throttled_deferred, 1);

    let released = match router.flush_feedback_bundles(NtpTimetag::immediate(), 210) {
        Ok(b) => b,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(released.len(), 1);

    let unknown_msg = match OscMessage::new("/track/1/pan", vec![OscArg::Float32(0.5)]) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        router.route_inbound("ghost", &unknown_msg, 210),
        Err(OscRouterError::ClientNotRegistered {
            client_id: String::from("ghost"),
        })
    );
    assert_eq!(
        OscRouterError::InvalidTimetagZero.to_string(),
        "NTP 时间戳不能为零"
    );
    assert_eq!(
        OscRouterError::ClockRegression.to_string(),
        "调度器时钟不允许回退"
    );
    assert_eq!(OscRouterError::EmptyAddress.to_string(), "OSC 地址不能为空");
}

#[test]
fn deterministic_execution_produces_identical_wire_bundles_and_stats() {
    let run_once = || -> (Vec<Vec<u8>>, RouterStats) {
        let mut router = match OscFeedbackRouter::new(FeedbackRouterConfig::standard()) {
            Ok(r) => r,
            Err(_) => return (Vec::new(), RouterStats::default()),
        };
        let _ = router.register_route(make_rule("r1", &star_seg("/track", "volume"), "vol"));
        let _ = router.register_route(make_rule("r2", &star_seg("/track", "pan"), "pan"));
        let mut subs = BTreeSet::new();
        subs.insert(String::from("r1"));
        subs.insert(String::from("r2"));
        let _ = router.register_client("b_client", subs.clone());
        let _ = router.register_client("a_client", subs);

        let _ =
            router.publish_parameter_feedback("r2", "/track/2/pan", OscArg::Float32(0.4), None, 10);
        let _ = router.publish_parameter_feedback(
            "r1",
            "/track/1/volume",
            OscArg::Float32(0.75),
            None,
            10,
        );
        let _ = router.publish_parameter_feedback(
            "r1",
            "/track/1/volume",
            OscArg::Float32(0.9),
            None,
            11,
        );

        let batches = match router.flush_feedback_bundles(NtpTimetag::immediate(), 12) {
            Ok(b) => b,
            Err(_) => return (Vec::new(), router.stats()),
        };
        let mut encoded = Vec::new();
        for batch in batches {
            for bundle in batch.bundles {
                if let Ok(bytes) = encode_osc_packet(&OscPacket::Bundle(bundle)) {
                    encoded.push(bytes);
                }
            }
        }
        (encoded, router.stats())
    };

    let (wire_a, stats_a) = run_once();
    let (wire_b, stats_b) = run_once();
    assert!(!wire_a.is_empty());
    assert_eq!(wire_a, wire_b);
    assert_eq!(stats_a, stats_b);
}
