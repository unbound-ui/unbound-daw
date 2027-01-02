use super::*;

#[test]
fn test_wildcard_star_and_question_matching() {
    assert_eq!(
        match_osc_pattern(concat!("/mixer/", "*", "/gain"), "/mixer/ch1/gain"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern(concat!("/mixer/", "*", "/gain"), "/mixer/master/gain"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern(concat!("/mixer/", "*", "/gain"), "/mixer/ch1/sub/gain"),
        Ok(false)
    );
    assert_eq!(
        match_osc_pattern("/track/?/mute", "/track/1/mute"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern("/track/?/mute", "/track/10/mute"),
        Ok(false)
    );
    assert_eq!(
        match_osc_pattern("/fx/rev*/wet", "/fx/reverb/wet"),
        Ok(true)
    );
    assert_eq!(match_osc_pattern("/fx/rev*/wet", "/fx/rev/wet"), Ok(true));
    assert_eq!(
        match_osc_pattern("/fx/rev*/wet", "/fx/delay/wet"),
        Ok(false)
    );
}

#[test]
fn test_char_class_and_negation_matching() {
    assert_eq!(match_osc_pattern("/ch[1-4]/pan", "/ch1/pan"), Ok(true));
    assert_eq!(match_osc_pattern("/ch[1-4]/pan", "/ch4/pan"), Ok(true));
    assert_eq!(match_osc_pattern("/ch[1-4]/pan", "/ch5/pan"), Ok(false));
    assert_eq!(match_osc_pattern("/ch[!1-4]/pan", "/ch5/pan"), Ok(true));
    assert_eq!(match_osc_pattern("/ch[!1-4]/pan", "/ch2/pan"), Ok(false));
    assert_eq!(
        match_osc_pattern("/bus/[a-z]/level", "/bus/m/level"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern("/bus/[a-z]/level", "/bus/M/level"),
        Ok(false)
    );
}

#[test]
fn test_brace_alternatives_matching() {
    assert_eq!(
        match_osc_pattern("/transport/{play,stop,record}", "/transport/play"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern("/transport/{play,stop,record}", "/transport/record"),
        Ok(true)
    );
    assert_eq!(
        match_osc_pattern("/transport/{play,stop,record}", "/transport/pause"),
        Ok(false)
    );
    assert_eq!(
        match_osc_pattern("/strip/{aux,fx}/send", "/strip/aux/send"),
        Ok(true)
    );
}

#[test]
fn test_invalid_addresses_and_patterns_rejected() {
    assert!(validate_concrete_address("").is_err());
    assert!(validate_concrete_address("no_slash").is_err());
    assert!(validate_concrete_address("/trailing/").is_err());
    assert!(validate_concrete_address("/double/ /space").is_err());
    assert!(validate_concrete_address("/bad*char").is_err());
    assert!(validate_address_pattern("/unclosed[abc").is_err());
    assert!(validate_address_pattern("/unclosed{a,b").is_err());
    assert!(validate_address_pattern("/empty{a,}/x").is_err());
    assert!(validate_address_pattern("/nested{a,*}/x").is_err());
}

#[test]
fn test_ntp_timetag_immediate_and_ordering() {
    let imm = NtpTimeTag::immediate();
    let t1 = NtpTimeTag::from_millis(1000);
    let t2 = NtpTimeTag::from_millis(2500);
    assert!(imm.is_immediate());
    assert!(!t1.is_immediate());
    assert!(imm.is_due_at(t1));
    assert!(t1.is_due_at(t2));
    assert!(!t2.is_due_at(t1));
    assert_eq!(NtpTimeTag::from_u64(t2.to_u64()), t2);
    assert_eq!(t1.to_millis_approx(), 1000);
    assert_eq!(t2.to_millis_approx(), 2500);
}

#[test]
fn test_nested_bundle_flattening_and_order_validation() {
    let m1 = OscMessage::new("/a/1", vec![OscValue::Int32(1)]);
    let m2 = OscMessage::new("/a/2", vec![OscValue::Float32(0.5)]);
    assert!(m1.is_ok());
    assert!(m2.is_ok());
    let (Ok(m1), Ok(m2)) = (m1, m2) else {
        return;
    };

    let t_parent = NtpTimeTag::from_millis(5000);
    let t_child_ok = NtpTimeTag::from_millis(6000);
    let t_child_bad = NtpTimeTag::from_millis(4000);

    let valid_bundle = OscBundle::new(
        t_parent,
        vec![
            OscPacket::Message(m1.clone()),
            OscPacket::Bundle(OscBundle::new(
                t_child_ok,
                vec![OscPacket::Message(m2.clone())],
            )),
        ],
    );
    let flat = valid_bundle.flatten();
    assert!(flat.is_ok());
    if let Ok(items) = flat {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0, t_parent);
        assert_eq!(items[1].0, t_child_ok);
    }

    let invalid_bundle = OscBundle::new(
        t_parent,
        vec![OscPacket::Bundle(OscBundle::new(
            t_child_bad,
            vec![OscPacket::Message(m2)],
        ))],
    );
    assert!(matches!(
        invalid_bundle.flatten(),
        Err(OscRouterError::InvalidBundleTimeTagOrder { .. })
    ));
}

#[test]
fn test_scheduler_immediate_and_delayed_fifo_order() {
    let mut sched = OscBundleScheduler::new();
    let now = NtpTimeTag::from_millis(1000);
    let t_late = NtpTimeTag::from_millis(3000);
    let t_mid = NtpTimeTag::from_millis(2000);

    let Ok(m_late) = OscMessage::new("/late", vec![]) else {
        return;
    };
    let Ok(m_mid_1) = OscMessage::new("/mid/1", vec![]) else {
        return;
    };
    let Ok(m_mid_2) = OscMessage::new("/mid/2", vec![]) else {
        return;
    };
    let Ok(m_imm) = OscMessage::new("/imm", vec![]) else {
        return;
    };

    assert_eq!(
        sched.enqueue_packet(
            OscPacket::Bundle(OscBundle::new(t_late, vec![OscPacket::Message(m_late)])),
            now
        ),
        Ok(1)
    );
    assert_eq!(
        sched.enqueue_packet(
            OscPacket::Bundle(OscBundle::new(
                t_mid,
                vec![OscPacket::Message(m_mid_1), OscPacket::Message(m_mid_2)]
            )),
            now
        ),
        Ok(2)
    );
    assert_eq!(sched.enqueue_packet(OscPacket::Message(m_imm), now), Ok(1));
    assert_eq!(sched.pending_count(), 4);

    let due_now = sched.drain_due(now, 10);
    assert_eq!(due_now.len(), 1);
    assert_eq!(due_now[0].message.address, "/imm");

    let due_mid = sched.drain_due(t_mid, 10);
    assert_eq!(due_mid.len(), 2);
    assert_eq!(due_mid[0].message.address, "/mid/1");
    assert_eq!(due_mid[1].message.address, "/mid/2");

    let due_late = sched.drain_due(t_late, 10);
    assert_eq!(due_late.len(), 1);
    assert_eq!(due_late[0].message.address, "/late");
    assert_eq!(sched.pending_count(), 0);
}

#[test]
fn test_type_tag_parsing_and_argument_validation() {
    let tags = parse_type_tag_string(",ifsb[TF]NI");
    assert!(tags.is_ok());
    if let Ok(list) = tags {
        assert_eq!(list.len(), 10);
        assert_eq!(list[0], OscTypeTag::Int32);
        assert_eq!(list[4], OscTypeTag::ArrayStart);
        assert_eq!(list[7], OscTypeTag::ArrayEnd);
    }
    assert!(parse_type_tag_string("ifs").is_err());
    assert!(parse_type_tag_string(",[if").is_err());
    assert!(parse_type_tag_string(",if]").is_err());
    assert!(parse_type_tag_string(",z").is_err());

    let Ok(msg) = OscMessage::new(
        "/mixer/ch1/gain",
        vec![
            OscValue::Float32(0.75),
            OscValue::Int32(2),
            OscValue::String("lead".to_string()),
        ],
    ) else {
        return;
    };
    assert_eq!(msg.type_tag_string(), ",fis");
    let specs = vec![
        OscArgumentSpec::float_range(0.0, 1.0),
        OscArgumentSpec::int_range(1, 8),
        OscArgumentSpec::string_bounded(16),
    ];
    assert_eq!(msg.validate_against(&specs), Ok(()));

    let bad_specs = vec![
        OscArgumentSpec::float_range(0.0, 0.5),
        OscArgumentSpec::int_range(1, 8),
        OscArgumentSpec::string_bounded(16),
    ];
    assert!(matches!(
        msg.validate_against(&bad_specs),
        Err(OscRouterError::ArgumentOutOfRange { index: 0, .. })
    ));
}

#[test]
fn test_router_deterministic_priority_and_disable() {
    let mut router = OscRouter::new();
    assert_eq!(
        router.register_route(
            "r_low",
            concat!("/mixer/", "*", "/gain"),
            10,
            vec![OscArgumentSpec::float_range(0.0, 1.0)]
        ),
        Ok(())
    );
    assert_eq!(
        router.register_route(
            "r_high",
            "/mixer/ch[1-4]/gain",
            100,
            vec![OscArgumentSpec::float_range(0.0, 1.0)]
        ),
        Ok(())
    );
    assert_eq!(
        router.register_route(
            "r_tie_a",
            "/mixer/ch1/gain",
            100,
            vec![OscArgumentSpec::float_range(0.0, 1.0)]
        ),
        Ok(())
    );

    let Ok(msg) = OscMessage::new("/mixer/ch1/gain", vec![OscValue::Float32(0.8)]) else {
        return;
    };
    let hits = router.dispatch_message(&msg);
    assert!(hits.is_ok());
    if let Ok(list) = hits {
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].route_id, "r_high");
        assert_eq!(list[1].route_id, "r_tie_a");
        assert_eq!(list[2].route_id, "r_low");
    }

    assert_eq!(router.set_route_enabled("r_high", false), Ok(()));
    let hits_after = router.dispatch_message(&msg);
    assert!(hits_after.is_ok());
    if let Ok(list) = hits_after {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].route_id, "r_tie_a");
    }
    assert!(router.matched_addresses().contains("/mixer/ch1/gain"));
}

#[test]
fn test_feedback_throttler_debounce_deadband_and_flush() {
    let policy = FeedbackThrottlePolicy {
        min_interval_ms: 20,
        debounce_ms: 30,
        epsilon: 0.01,
        max_pending_targets: 16,
        burst_window_ms: 200,
        burst_limit: 2,
    };
    let mut throttler = FeedbackThrottler::new(policy);

    let Ok(m1) = OscMessage::new("/fader/1", vec![OscValue::Float32(0.5)]) else {
        return;
    };
    let Ok(m2) = OscMessage::new("/fader/1", vec![OscValue::Float32(0.6)]) else {
        return;
    };
    let Ok(m_tiny) = OscMessage::new("/fader/1", vec![OscValue::Float32(0.605)]) else {
        return;
    };

    assert_eq!(
        throttler.offer(m1, 0),
        Ok(FeedbackDecision::SuppressedDebounce)
    );
    let emitted = throttler.flush_ready(35);
    assert_eq!(emitted.len(), 1);

    assert_eq!(
        throttler.offer(m2.clone(), 40),
        Ok(FeedbackDecision::SuppressedRateLimit)
    );
    let emitted2 = throttler.flush_ready(75);
    assert_eq!(emitted2.len(), 1);
    assert_eq!(emitted2[0], m2);

    assert_eq!(
        throttler.offer(m_tiny, 100),
        Ok(FeedbackDecision::SuppressedDeadband)
    );
    assert_eq!(throttler.tracked_targets(), 1);
}

#[test]
fn test_binary_packet_encode_decode_roundtrip() {
    let Ok(msg) = OscMessage::new(
        "/synth/note",
        vec![
            OscValue::Int32(60),
            OscValue::Float32(0.9),
            OscValue::String("piano".to_string()),
            OscValue::Blob(vec![1, 2, 3, 4, 5]),
            OscValue::Int64(-42),
            OscValue::TimeTag(NtpTimeTag::from_millis(1234)),
            OscValue::Float64(3.25),
            OscValue::Char('A'),
            OscValue::RgbaColor([255, 128, 64, 255]),
            OscValue::Bool(true),
            OscValue::Bool(false),
            OscValue::Nil,
            OscValue::Impulse,
            OscValue::Array(vec![OscValue::Int32(7), OscValue::String("ok".to_string())]),
        ],
    ) else {
        return;
    };
    let bundle = OscPacket::Bundle(OscBundle::new(
        NtpTimeTag::from_millis(2000),
        vec![OscPacket::Message(msg)],
    ));
    let encoded = encode_packet(&bundle);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        assert_eq!(bytes.len() % 4, 0);
        let decoded = decode_packet(&bytes);
        assert_eq!(decoded, Ok(bundle));
    }
}
