use super::*;

#[test]
fn codec_roundtrip_v11_all_tags() {
    let limits = OscCodecLimits::default();
    let msg = OscMessage {
        address: "/track/1/gain".to_string(),
        args: vec![
            OscArg::Int32(-42),
            OscArg::Float32(0.75),
            OscArg::String("stereo".to_string()),
            OscArg::Blob(vec![1, 2, 3, 4, 5]),
            OscArg::Int64(9_876_543_210),
            OscArg::Float64(3.125),
            OscArg::True,
            OscArg::False,
            OscArg::Nil,
            OscArg::Impulse,
        ],
    };
    let pkt = OscPacket::Message(msg);
    let encoded = encode_packet(&pkt, OscVersion::V1_1, &limits)
        .ok()
        .unwrap_or_default();
    assert!(!encoded.is_empty());
    assert_eq!(encoded.len() % 4, 0);
    let decoded = decode_packet(&encoded, OscVersion::V1_1, &limits);
    assert_eq!(decoded, Ok(pkt));
}

#[test]
fn codec_v10_rejects_extended_tags() {
    let limits = OscCodecLimits::default();
    let pkt = OscPacket::Message(OscMessage {
        address: "/mute".to_string(),
        args: vec![OscArg::True],
    });
    let err = encode_packet(&pkt, OscVersion::V1_0, &limits);
    assert!(matches!(
        err,
        Err(OscError {
            code: OscErrorCode::UnsupportedTypeTag,
            ..
        })
    ));
}

#[test]
fn codec_nested_bundle_roundtrip() {
    let limits = OscCodecLimits::default();
    let tt = OscTimeTag::from_unix_nanos(1_700_000_000_500_000_000).ok();
    assert!(tt.is_some());
    let tt = tt.unwrap_or_else(OscTimeTag::immediate);
    let inner = OscPacket::Bundle(OscBundle {
        timetag: OscTimeTag::immediate(),
        elements: vec![OscPacket::Message(OscMessage {
            address: "/fx/reverb/wet".to_string(),
            args: vec![OscArg::Float32(0.35)],
        })],
    });
    let outer = OscPacket::Bundle(OscBundle {
        timetag: tt,
        elements: vec![inner],
    });
    let bytes = encode_packet(&outer, OscVersion::V1_1, &limits)
        .ok()
        .unwrap_or_default();
    assert!(!bytes.is_empty());
    let decoded = decode_packet(&bytes, OscVersion::V1_1, &limits);
    assert_eq!(decoded, Ok(outer));
}

#[test]
fn codec_rejects_unaligned_and_nonzero_padding() {
    let limits = OscCodecLimits::default();
    assert!(matches!(
        decode_packet(b"/a\0", OscVersion::V1_1, &limits),
        Err(OscError {
            code: OscErrorCode::InvalidAlignment,
            ..
        })
    ));
    let pkt = OscPacket::Message(OscMessage {
        address: "/a".to_string(),
        args: vec![],
    });
    let mut bytes = encode_packet(&pkt, OscVersion::V1_1, &limits)
        .ok()
        .unwrap_or_default();
    if bytes.len() >= 4 {
        bytes[3] = 0x7f;
    }
    assert!(matches!(
        decode_packet(&bytes, OscVersion::V1_1, &limits),
        Err(OscError {
            code: OscErrorCode::NonZeroPadding,
            ..
        })
    ));
}

#[test]
fn timetag_conversion_and_schedule_order() {
    let imm = OscTimeTag::immediate();
    assert!(imm.is_immediate());
    assert_eq!(imm.to_unix_nanos(), None);

    let t1 = OscTimeTag::from_unix_nanos(1_700_000_000_000_000_000);
    let t2 = OscTimeTag::from_unix_nanos(1_700_000_001_250_000_000);
    assert!(t1.is_ok() && t2.is_ok());
    if let (Ok(a), Ok(b)) = (t1, t2) {
        assert_eq!(imm.cmp_schedule(&a), Ordering::Less);
        assert_eq!(a.cmp_schedule(&b), Ordering::Less);
        assert!(a.is_expired_at(1_700_000_002_000_000_000, 500_000_000));
        assert!(!b.is_expired_at(1_700_000_001_300_000_000, 500_000_000));
    }
}

#[test]
fn wildcard_engine_matches_all_operators() {
    let limits = PatternLimits::default();
    let r1 = match_osc_pattern(
        &format!("/track/{star}/gain", star = '*'),
        "/track/12/gain",
        &limits,
    );
    assert!(matches!(r1, Ok(MatchOutcome { matched: true, .. })));

    let r2 = match_osc_pattern("/ch/?/pan", "/ch/3/pan", &limits);
    assert!(matches!(r2, Ok(MatchOutcome { matched: true, .. })));

    let r3 = match_osc_pattern("/bus/[a-c]/mute", "/bus/b/mute", &limits);
    assert!(matches!(r3, Ok(MatchOutcome { matched: true, .. })));

    let r4 = match_osc_pattern("/bus/[!a-c]/mute", "/bus/b/mute", &limits);
    assert!(matches!(r4, Ok(MatchOutcome { matched: false, .. })));

    let r5 = match_osc_pattern("/bus/[!a-c]/mute", "/bus/z/mute", &limits);
    assert!(matches!(r5, Ok(MatchOutcome { matched: true, .. })));

    let r6 = match_osc_pattern("/mixer/{gain,pan,solo}", "/mixer/pan", &limits);
    assert!(matches!(r6, Ok(MatchOutcome { matched: true, .. })));

    let slash = '/';
    let ds_pattern = format!("{slash}{slash}gain");
    let r7 = match_osc_pattern(&ds_pattern, "/master/bus/1/gain", &limits);
    assert!(matches!(r7, Ok(MatchOutcome { matched: true, .. })));

    let bad_addr = format!("{slash}{slash}gain");
    assert!(matches!(
        validate_osc_address(&bad_addr),
        Err(OscError {
            code: OscErrorCode::InvalidAddress,
            ..
        })
    ));
}

#[test]
fn router_priority_mapping_rate_limit_and_drop_policy() {
    let cfg = RouterConfig::default();
    let routes = RouteTable::new(vec![
        RouteRule {
            route_id: "wild_gain".to_string(),
            pattern: format!("/track/{star}/gain", star = '*'),
            priority: 10,
            target_param: "track.any.gain".to_string(),
            range_map: None,
            rate_limit: None,
            enabled: true,
        },
        RouteRule {
            route_id: "exact_gain".to_string(),
            pattern: "/track/1/gain".to_string(),
            priority: 10,
            target_param: "track.1.gain".to_string(),
            range_map: Some(RangeMapSpec {
                input_min: 0.0,
                input_max: 1.0,
                output_min: -60.0,
                output_max: 6.0,
                clamp: true,
                curve: MappingCurve::Linear,
            }),
            rate_limit: Some(RateLimitSpec {
                max_events: 2,
                window_nanos: 100,
            }),
            enabled: true,
        },
    ]);
    let mut router = OscBundleRouter::new(cfg, routes);
    let summary = router.validate_configuration();
    assert!(matches!(
        summary,
        Ok(ValidationSummary {
            total_rules: 2,
            enabled_rules: 2,
            ..
        })
    ));

    let origin = EndpointId("ctrl-a".to_string());
    let base_ns = 1_700_000_000_000_000_000_u128;

    let p1 = OscPacket::Message(OscMessage {
        address: "/track/1/gain".to_string(),
        args: vec![OscArg::Float32(0.5)],
    });
    let rep1 = router.process_packet(origin.clone(), &p1, base_ns);
    assert!(matches!(
        rep1,
        Ok(RouterReport {
            routed_count: 1,
            suppressed_count: 0,
            ..
        })
    ));
    if let Ok(r) = rep1 {
        assert!(matches!(
            r.decisions.first(),
            Some(RouteDecision::Routed {
                route_id,
                mapped_value: Some(v),
                ..
            }) if route_id == "exact_gain" && (*v - (-27.0)).abs() < 0.01
        ));
    }

    let p2 = OscPacket::Message(OscMessage {
        address: "/track/1/gain".to_string(),
        args: vec![OscArg::Float32(0.75)],
    });
    let rep2 = router.process_packet(origin.clone(), &p2, base_ns + 10);
    assert!(matches!(
        rep2,
        Ok(RouterReport {
            routed_count: 1,
            ..
        })
    ));

    let p3 = OscPacket::Message(OscMessage {
        address: "/track/1/gain".to_string(),
        args: vec![OscArg::Float32(1.0)],
    });
    let rep3 = router.process_packet(origin.clone(), &p3, base_ns + 20);
    assert!(matches!(
        rep3,
        Ok(RouterReport {
            rate_limited_count: 1,
            ..
        })
    ));

    let expired_tt = OscTimeTag::from_unix_nanos(base_ns - 500_000_000)
        .ok()
        .unwrap_or_else(OscTimeTag::immediate);
    let expired_bundle = OscPacket::Bundle(OscBundle {
        timetag: expired_tt,
        elements: vec![p3],
    });
    let rep_exp = router.process_packet(origin, &expired_bundle, base_ns);
    assert!(matches!(
        rep_exp,
        Ok(RouterReport {
            dropped_bundles: 1,
            ..
        })
    ));
}

#[test]
fn echo_suppression_bidirectional_and_origin_block() {
    let mut state = EchoSuppressionState::new(100_000_000, 16);
    let host = EndpointId("daw".to_string());
    let peer = EndpointId("surface-1".to_string());
    let args = vec![OscArg::Float32(0.42)];

    let tok = state.register_outbound(host, "/track/1/fader", &args, 1_000);
    let suppressed = state.should_suppress_inbound(&peer, "/track/1/fader", &args, 2_000);
    assert_eq!(
        suppressed,
        Some(SuppressionReason::OutboundEchoMatch {
            token_id: tok.token_id
        })
    );

    let after_window = state.should_suppress_inbound(&peer, "/track/1/fader", &args, 200_000_000);
    assert_eq!(after_window, None);

    let dup = state.should_suppress_inbound(&peer, "/track/1/fader", &args, 200_000_500);
    assert!(matches!(
        dup,
        Some(SuppressionReason::DuplicateInboundBurst { .. })
    ));

    state.set_origin_blocked(&peer, true);
    let blocked = state.should_suppress_inbound(&peer, "/track/2/fader", &args, 200_001_000);
    assert_eq!(blocked, Some(SuppressionReason::BlockedOrigin));
}
