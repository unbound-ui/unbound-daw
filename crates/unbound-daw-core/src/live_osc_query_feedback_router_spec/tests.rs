use super::*;

fn sample_host() -> OscHostInfo {
    OscHostInfo {
        host_name: "演出现场主控".to_string(),
        osc_port: 9000,
        osc_transport: "UDP".to_string(),
        max_routes: 64,
        supports_extended_type: true,
        supports_listen: true,
        supports_ignore: true,
    }
}

fn sample_fader_param(param_id: &str, address: &str, default_value: f64) -> OscParamDescriptor {
    let mut tags = BTreeSet::new();
    tags.insert("调音台".to_string());
    tags.insert("推子".to_string());
    OscParamDescriptor {
        address: address.to_string(),
        param_id: param_id.to_string(),
        description_zh: "主轨道推子增益".to_string(),
        param_type: OscParamType::Float32,
        access: OscAccessMode::ReadWrite,
        clip_mode: OscClipMode::Both,
        unit_zh: "归一化".to_string(),
        min_value: 0.0,
        max_value: 1.0,
        default_value,
        tags,
    }
}

fn default_policy() -> FeedbackPolicy {
    FeedbackPolicy {
        curve: FeedbackCurve::Linear,
        invert: false,
        deadband: 0.0,
        echo_suppress_ms: 50,
        min_interval_ms: 0,
        pickup_enabled: false,
        pickup_tolerance: 0.05,
    }
}

fn join_path(segments: &[&str]) -> String {
    let mut out = String::new();
    for seg in segments {
        out.push('/');
        out.push_str(seg);
    }
    out
}

#[test]
fn test_enum_labels_are_chinese() {
    assert_eq!(OscParamType::Float32.label_zh(), "单精度浮点");
    assert_eq!(OscAccessMode::ReadWrite.label_zh(), "双向读写");
    assert_eq!(OscClipMode::Both.label_zh(), "双边钳位");
    assert_eq!(FeedbackCurve::Decibel.label_zh(), "分贝映射");
    assert_eq!(FeedbackRouteDirection::Bidirectional.label_zh(), "双向同步");
    assert_eq!(
        RouteOutcomeKind::SuppressedEcho.label_zh(),
        "已抑制回声环路"
    );
}

#[test]
fn test_osc_address_and_pattern_validation() {
    assert!(validate_osc_address("/mixer/ch1/volume").is_ok());
    assert!(validate_osc_address("mixer/ch1").is_err());
    let empty_seg = join_path(&["mixer", "", "ch1"]);
    assert!(validate_osc_address(&empty_seg).is_err());
    assert!(validate_osc_address("/mixer/ch1/").is_err());
    let star_addr = join_path(&["mixer", "*"]);
    assert!(validate_osc_address(&star_addr).is_err());

    assert!(validate_osc_pattern("/mixer/ch[1-8]/volume").is_ok());
    assert!(validate_osc_pattern("/mixer/{ch1,ch2}/mute").is_ok());
    assert!(validate_osc_pattern("/mixer/ch[1-8/volume").is_err());
    assert!(validate_osc_pattern("/mixer/ch{1,2/mute").is_err());
}

#[test]
fn test_osc_pattern_matching_wildcards() {
    let mixer_any_gain = join_path(&["mixer", "*", "gain"]);
    assert_eq!(
        osc_pattern_matches(&mixer_any_gain, "/mixer/ch1/gain"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/mixer/ch?/gain", "/mixer/ch2/gain"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/mixer/ch?/gain", "/mixer/ch10/gain"),
        Ok(false)
    );
    assert_eq!(
        osc_pattern_matches("/mixer/ch[1-4]/pan", "/mixer/ch3/pan"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/mixer/ch[!1-4]/pan", "/mixer/ch3/pan"),
        Ok(false)
    );
    assert_eq!(
        osc_pattern_matches("/fx/{reverb,delay}/mix", "/fx/delay/mix"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/fx/{reverb,delay}/mix", "/fx/chorus/mix"),
        Ok(false)
    );
}

#[test]
fn test_osc_query_node_and_subtree() {
    let mut router = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        router
            .register_param(sample_fader_param("ch1.vol", "/mixer/ch1/volume", 0.7))
            .is_ok()
    );
    assert!(
        router
            .register_param(sample_fader_param("ch2.vol", "/mixer/ch2/volume", 0.5))
            .is_ok()
    );
    assert!(
        router
            .register_param(sample_fader_param("fx.mix", "/fx/reverb/mix", 0.2))
            .is_ok()
    );

    let node = router.query_node("/mixer/ch1/volume");
    assert!(node.is_ok());
    if let Ok(snap) = node {
        assert_eq!(snap.param_id, "ch1.vol");
        assert!((snap.current_value - 0.7).abs() < 1e-6);
    }

    let subtree = router.query_subtree("/mixer");
    assert!(subtree.is_ok());
    if let Ok(items) = subtree {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].address, "/mixer/ch1/volume");
        assert_eq!(items[1].address, "/mixer/ch2/volume");
    }

    let wildcard = router.query_subtree("/mixer/ch*/volume");
    assert!(wildcard.is_ok());
    if let Ok(items) = wildcard {
        assert_eq!(items.len(), 2);
    }
}

#[test]
fn test_bidirectional_feedback_and_echo_suppression() {
    let mut router = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        router
            .register_param(sample_fader_param("ch1.vol", "/mixer/ch1/volume", 0.5))
            .is_ok()
    );
    assert!(
        router
            .register_route(FeedbackRouteRule {
                route_id: "r_surface_a".to_string(),
                endpoint_id: "ipad_a".to_string(),
                osc_pattern: "/mixer/ch1/volume".to_string(),
                param_id: "ch1.vol".to_string(),
                direction: FeedbackRouteDirection::Bidirectional,
                endpoint_min: 0.0,
                endpoint_max: 1.0,
                policy: default_policy(),
            })
            .is_ok()
    );
    assert!(
        router
            .register_route(FeedbackRouteRule {
                route_id: "r_surface_b".to_string(),
                endpoint_id: "fader_b".to_string(),
                osc_pattern: "/mixer/ch1/volume".to_string(),
                param_id: "ch1.vol".to_string(),
                direction: FeedbackRouteDirection::Bidirectional,
                endpoint_min: 0.0,
                endpoint_max: 100.0,
                policy: default_policy(),
            })
            .is_ok()
    );
    let mixer_sub = join_path(&["mixer", "*", "*"]);
    assert!(router.subscribe_endpoint("ipad_a", &mixer_sub).is_ok());
    assert!(router.subscribe_endpoint("fader_b", &mixer_sub).is_ok());

    let inbound = router.route_inbound("ipad_a", "/mixer/ch1/volume", OscValue::Float(0.8), 1_000);
    assert!(inbound.is_ok());
    if let Ok(res) = inbound {
        assert_eq!(res.outcome, RouteOutcomeKind::Applied);
        assert_eq!(res.emitted_feedback.len(), 1);
        assert_eq!(res.emitted_feedback[0].endpoint_id, "fader_b");
        assert!((res.emitted_feedback[0].value - 80.0).abs() < 1e-6);
    }

    let audit = router.audit_snapshot();
    assert_eq!(audit.inbound_applied_count, 1);
    assert_eq!(audit.outbound_sent_count, 1);
    assert_eq!(audit.echo_suppressed_count, 1);
}

#[test]
fn test_deadband_and_rate_limit_throttling() {
    let mut router = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        router
            .register_param(sample_fader_param("master", "/master/gain", 0.5))
            .is_ok()
    );
    let mut policy = default_policy();
    policy.deadband = 0.05;
    policy.min_interval_ms = 100;
    assert!(
        router
            .register_route(FeedbackRouteRule {
                route_id: "r_master".to_string(),
                endpoint_id: "console".to_string(),
                osc_pattern: "/master/gain".to_string(),
                param_id: "master".to_string(),
                direction: FeedbackRouteDirection::OutboundOnly,
                endpoint_min: 0.0,
                endpoint_max: 1.0,
                policy,
            })
            .is_ok()
    );
    let master_sub = join_path(&["master", "*"]);
    assert!(router.subscribe_endpoint("console", &master_sub).is_ok());

    let first = router.route_outbound("master", 0.5, 1_000);
    assert!(first.is_ok());
    if let Ok(r) = first {
        assert_eq!(r.emitted_packets.len(), 1);
    }

    let tiny = router.route_outbound("master", 0.52, 1_200);
    assert!(tiny.is_ok());
    if let Ok(r) = tiny {
        assert_eq!(r.emitted_packets.len(), 0);
        assert_eq!(r.suppressed_deadband_count, 1);
    }

    let too_fast = router.route_outbound("master", 0.9, 1_050);
    assert!(too_fast.is_ok());
    if let Ok(r) = too_fast {
        assert_eq!(r.emitted_packets.len(), 0);
        assert_eq!(r.suppressed_rate_limit_count, 1);
    }

    let valid = router.route_outbound("master", 0.9, 1_200);
    assert!(valid.is_ok());
    if let Ok(r) = valid {
        assert_eq!(r.emitted_packets.len(), 1);
    }
}

#[test]
fn test_soft_takeover_pickup_protection() {
    let mut router = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        router
            .register_param(sample_fader_param("lead", "/vocal/lead", 0.6))
            .is_ok()
    );
    let mut policy = default_policy();
    policy.pickup_enabled = true;
    policy.pickup_tolerance = 0.05;
    assert!(
        router
            .register_route(FeedbackRouteRule {
                route_id: "r_lead".to_string(),
                endpoint_id: "knob1".to_string(),
                osc_pattern: "/vocal/lead".to_string(),
                param_id: "lead".to_string(),
                direction: FeedbackRouteDirection::InboundOnly,
                endpoint_min: 0.0,
                endpoint_max: 1.0,
                policy,
            })
            .is_ok()
    );

    let pending = router.route_inbound("knob1", "/vocal/lead", OscValue::Float(0.2), 100);
    assert!(pending.is_ok());
    if let Ok(res) = pending {
        assert_eq!(res.outcome, RouteOutcomeKind::PickupPending);
    }
    assert_eq!(router.param_value("lead"), Some(0.6));

    let caught = router.route_inbound("knob1", "/vocal/lead", OscValue::Float(0.62), 120);
    assert!(caught.is_ok());
    if let Ok(res) = caught {
        assert_eq!(res.outcome, RouteOutcomeKind::Applied);
    }

    let free_move = router.route_inbound("knob1", "/vocal/lead", OscValue::Float(0.15), 140);
    assert!(free_move.is_ok());
    if let Ok(res) = free_move {
        assert_eq!(res.outcome, RouteOutcomeKind::Applied);
    }
    assert_eq!(router.param_value("lead"), Some(0.15));
}

#[test]
fn test_read_only_access_blocks_inbound_write() {
    let mut router = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut desc = sample_fader_param("meter.peak", "/meter/peak", 0.1);
    desc.access = OscAccessMode::ReadOnly;
    assert!(router.register_param(desc).is_ok());
    assert!(
        router
            .register_route(FeedbackRouteRule {
                route_id: "r_meter".to_string(),
                endpoint_id: "ctrl".to_string(),
                osc_pattern: "/meter/peak".to_string(),
                param_id: "meter.peak".to_string(),
                direction: FeedbackRouteDirection::Bidirectional,
                endpoint_min: 0.0,
                endpoint_max: 1.0,
                policy: default_policy(),
            })
            .is_ok()
    );

    let res = router.route_inbound("ctrl", "/meter/peak", OscValue::Float(0.9), 200);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(out.outcome, RouteOutcomeKind::BlockedAccess);
    }
    assert_eq!(router.param_value("meter.peak"), Some(0.1));
}

#[test]
fn test_curve_round_trip_and_audit_digest_determinism() {
    for curve in [
        FeedbackCurve::Linear,
        FeedbackCurve::Logarithmic,
        FeedbackCurve::Exponential,
        FeedbackCurve::Decibel,
    ] {
        let forward = apply_curve(0.5, curve, false);
        let back = inverse_curve(forward, curve, false);
        assert!((back - 0.5).abs() < 1e-4);
    }

    let mut r1 = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut r2 = match OscQueryFeedbackRouter::new(sample_host()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        r1.register_param(sample_fader_param("a", "/a/1", 0.4))
            .is_ok()
    );
    assert!(
        r2.register_param(sample_fader_param("a", "/a/1", 0.4))
            .is_ok()
    );
    assert_eq!(
        r1.audit_snapshot().digest_hex,
        r2.audit_snapshot().digest_hex
    );
}
