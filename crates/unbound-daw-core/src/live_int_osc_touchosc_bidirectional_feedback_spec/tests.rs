use super::*;

fn sample_fader_binding(id: &str, address: &str) -> TouchOscBindingSpec {
    TouchOscBindingSpec {
        binding_id: id.to_string(),
        control_kind: TouchOscControlKind::Fader,
        osc_address: address.to_string(),
        value_tag: OscTypeTag::Float,
        value_min: 0.0,
        value_max: 1.0,
        deadband: 0.002,
        invert: false,
        feedback_enabled: true,
        echo_suppress_ms: 120,
        priority: FeedbackPriority::High,
        label_zh: "主推子".to_string(),
        color_token: TouchOscColorToken::Accent,
        throttle_policy_id: "control_default".to_string(),
        bidirectional: true,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn test_spec_accessors_consistent() {
    assert_eq!(spec_schema_version(), 1);
    assert!(max_osc_address_len() >= 128);
    assert!(max_bundle_depth() >= 4);
    assert_eq!(default_udp_mtu_payload_bytes(), 1472);
    assert!(max_feedback_endpoints() >= 8);
    assert!(max_subscriptions_per_endpoint() >= 64);
    assert!(max_audit_log_events() >= 64);
    assert!(default_echo_suppress_ms() >= 50);
    assert!(default_float_deadband() > 0.0);
    assert!(default_max_bytes_per_sec() >= 16_384);
}

#[test]
fn test_osc_address_validation_rules() {
    assert!(validate_osc_address("/mixer/1/fader").is_ok());
    assert!(validate_osc_address("/transport/play").is_ok());
    assert!(validate_osc_address("/").is_ok());

    let double_slash = ["/mixer/", "/fader"].concat();
    let invalid_cases = [
        "",
        "mixer/1/fader",
        "/mixer/1/fader/",
        double_slash.as_str(),
        "/mixer/1 fader",
        "/mixer/1#bad",
        "/mixer/1,bad",
        "/mixer/{a}",
    ];
    for case in invalid_cases {
        let res = validate_osc_address(case);
        assert!(res.is_err());
        if let Err(e) = res {
            assert!(contains_cjk(&e.to_string()));
        }
    }

    let too_long = format!("/{}", "a".repeat(MAX_OSC_ADDRESS_LEN));
    assert!(validate_osc_address(&too_long).is_err());
}

#[test]
fn test_osc_pattern_matching() {
    assert!(match_osc_pattern(
        &["/mixer/", "*"].concat(),
        "/mixer/1/fader"
    ));
    assert!(match_osc_pattern(
        &["/mixer/", "*/fader"].concat(),
        "/mixer/12/fader"
    ));
    assert!(match_osc_pattern("/ch/?/mute", "/ch/1/mute"));
    assert!(!match_osc_pattern("/ch/?/mute", "/ch/12/mute"));
    assert!(!match_osc_pattern(
        &["/transport/", "*"].concat(),
        "/setlist/next"
    ));
    assert!(match_osc_pattern(&["/", "*"].concat(), "/sys/ping"));
}

#[test]
fn test_osc_namespace_classification() {
    assert_eq!(
        OscNamespace::from_address("/transport/stop"),
        OscNamespace::Transport
    );
    assert_eq!(
        OscNamespace::from_address("/setlist/song/3"),
        OscNamespace::Setlist
    );
    assert_eq!(
        OscNamespace::from_address("/mixer/master/vol"),
        OscNamespace::Mixer
    );
    assert_eq!(
        OscNamespace::from_address("/ch/4/pan"),
        OscNamespace::Channel
    );
    assert_eq!(
        OscNamespace::from_address("/meter/1/l"),
        OscNamespace::Meter
    );
    assert_eq!(
        OscNamespace::from_address("/fx/reverb/mix"),
        OscNamespace::PluginParam
    );
    assert_eq!(
        OscNamespace::from_address("/redundancy/failover"),
        OscNamespace::Redundancy
    );
    assert_eq!(
        OscNamespace::from_address("/sys/heartbeat"),
        OscNamespace::System
    );
    assert_eq!(
        OscNamespace::from_address("/custom/cue"),
        OscNamespace::Custom
    );
}

#[test]
fn test_osc_value_validation_deadband_and_sanitize() {
    assert!(OscValue::Float(0.5).is_valid());
    assert!(!OscValue::Float(f32::NAN).is_valid());
    assert!(!OscValue::Float(f32::INFINITY).is_valid());
    assert_eq!(
        OscValue::Float(f32::NAN).sanitize_non_finite(),
        OscValue::Float(0.0)
    );
    assert!(OscValue::Float(0.500).within_deadband(&OscValue::Float(0.501), 0.002));
    assert!(!OscValue::Float(0.500).within_deadband(&OscValue::Float(0.510), 0.002));
    assert!(!OscValue::Impulse.within_deadband(&OscValue::Impulse, 1.0));
}

#[test]
fn test_osc_bundle_depth_and_size_validation() {
    let m1 = OscMessage::new("/mixer/1/fader", vec![OscValue::Float(0.75)], 1000);
    let m2 = OscMessage::new("/mixer/2/mute", vec![OscValue::Bool(true)], 1000);
    let bundle = OscBundle::new(
        1000,
        vec![OscBundleElement::Message(m1), OscBundleElement::Message(m2)],
    );
    assert!(bundle.validate(DEFAULT_UDP_MTU_PAYLOAD_BYTES).is_ok());
    assert_eq!(bundle.flatten_messages().len(), 2);

    let mut nested = OscBundle::new(1000, Vec::new());
    for _ in 0..=MAX_BUNDLE_DEPTH {
        nested = OscBundle::new(1000, vec![OscBundleElement::Bundle(nested)]);
    }
    assert!(matches!(
        nested.validate(DEFAULT_UDP_MTU_PAYLOAD_BYTES),
        Err(OscFeedbackError::BundleDepthExceeded { .. })
    ));
}

#[test]
fn test_touchosc_binding_registry_and_normalization() {
    let mut registry = TouchOscBindingRegistry::new();
    let mut binding = sample_fader_binding("b_master", "/mixer/master/fader");
    binding.value_min = -60.0;
    binding.value_max = 6.0;
    binding.invert = true;

    let norm = binding.normalize_to_unit(-60.0);
    assert!(norm.is_ok());
    if let Ok(v) = norm {
        assert!((v - 1.0).abs() < 1e-5);
    }

    let denorm = binding.denormalize_from_unit(0.0);
    assert!(denorm.is_ok());
    if let Ok(v) = denorm {
        assert!((v - 6.0).abs() < 1e-5);
    }

    assert!(registry.register(binding.clone()).is_ok());
    assert!(registry.register(binding).is_err());
    assert_eq!(registry.len(), 1);
    assert!(registry.get_by_address("/mixer/master/fader").is_some());
    assert_eq!(registry.list_by_namespace(OscNamespace::Mixer).len(), 1);

    let mut readonly_bad = sample_fader_binding("b_meter", "/meter/1/peak");
    readonly_bad.control_kind = TouchOscControlKind::MeterBar;
    readonly_bad.bidirectional = true;
    assert!(registry.register(readonly_bad).is_err());

    assert!(registry.unregister("b_master").is_ok());
    assert!(registry.is_empty());
}

#[test]
fn test_token_bucket_refill_and_exhaustion() {
    let mut bucket = TokenBucketState::new(3, 10, 1_000_000);
    assert_eq!(bucket.available_tokens(), 3);
    assert!(bucket.try_consume(1000, 1_000_000));
    assert!(bucket.try_consume(1000, 1_000_000));
    assert!(bucket.try_consume(1000, 1_000_000));
    assert!(!bucket.try_consume(1000, 1_000_000));

    assert!(bucket.try_consume(1000, 1_100_000));
    assert!(!bucket.try_consume(1000, 1_100_000));
}

#[test]
fn test_throttle_coalescing_and_drain() {
    let mut engine = FeedbackThrottleEngine::new(100, 10, 0);
    let d1 = engine.evaluate_outbound(
        "/meter/1/vu",
        &OscValue::Float(0.2),
        FeedbackPriority::Low,
        Some("meter_default"),
        None,
        1,
        1,
        10_000,
    );
    assert_eq!(d1, RateLimitDecision::EmitNow);

    let d2 = engine.evaluate_outbound(
        "/meter/1/vu",
        &OscValue::Float(0.8),
        FeedbackPriority::Low,
        Some("meter_default"),
        None,
        2,
        2,
        15_000,
    );
    assert_eq!(d2, RateLimitDecision::Coalesced);

    let d3 = engine.evaluate_outbound(
        "/meter/1/vu",
        &OscValue::Float(0.4),
        FeedbackPriority::Low,
        Some("meter_default"),
        None,
        3,
        3,
        20_000,
    );
    assert_eq!(d3, RateLimitDecision::Coalesced);
    assert_eq!(engine.pending_count(), 1);

    let too_early = engine.drain_ready(25_000, DEFAULT_UDP_MTU_PAYLOAD_BYTES);
    assert!(too_early.is_empty());

    let ready = engine.drain_ready(50_000, DEFAULT_UDP_MTU_PAYLOAD_BYTES);
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].args[0], OscValue::Float(0.8));
}

#[test]
fn test_deadband_suppression_in_throttle_engine() {
    let mut engine = FeedbackThrottleEngine::new(100, 10, 0);
    assert_eq!(
        engine.evaluate_outbound(
            "/mixer/1/fader",
            &OscValue::Float(0.5000),
            FeedbackPriority::High,
            None,
            Some(0.005),
            1,
            1,
            1_000,
        ),
        RateLimitDecision::EmitNow
    );
    assert_eq!(
        engine.evaluate_outbound(
            "/mixer/1/fader",
            &OscValue::Float(0.5030),
            FeedbackPriority::High,
            None,
            Some(0.005),
            2,
            2,
            50_000,
        ),
        RateLimitDecision::SuppressedByDeadband
    );
    assert_eq!(
        engine.evaluate_outbound(
            "/mixer/1/fader",
            &OscValue::Float(0.6000),
            FeedbackPriority::High,
            None,
            Some(0.005),
            3,
            3,
            50_000,
        ),
        RateLimitDecision::EmitNow
    );
}

#[test]
fn test_echo_suppression_same_vs_other_endpoint_and_divergence() {
    let mut guard = EchoSuppressionGuard::new();
    guard.record_inbound(
        "/mixer/1/fader",
        "ipad_foh",
        &OscValue::Float(0.70),
        1_000_000,
        120,
        1,
    );

    assert!(guard.should_suppress_echo(
        "/mixer/1/fader",
        "ipad_foh",
        &OscValue::Float(0.71),
        1_050_000,
        0.002,
    ));
    assert!(!guard.should_suppress_echo(
        "/mixer/1/fader",
        "phone_stage",
        &OscValue::Float(0.71),
        1_050_000,
        0.002,
    ));
    assert!(!guard.should_suppress_echo(
        "/mixer/1/fader",
        "ipad_foh",
        &OscValue::Float(0.90),
        1_050_000,
        0.002,
    ));
    assert!(!guard.should_suppress_echo(
        "/mixer/1/fader",
        "ipad_foh",
        &OscValue::Float(0.71),
        1_200_000,
        0.002,
    ));
    assert_eq!(guard.evict_expired(1_200_000), 1);
    assert!(guard.is_empty());
}

#[test]
fn test_coordinator_bidirectional_echo_and_stale_sequence() {
    let mut coord = BidirectionalFeedbackCoordinator::new();
    assert!(
        coord
            .register_endpoint(
                FeedbackEndpointSpec::touchosc_default("ipad_foh", "前场 iPad"),
                1_000_000
            )
            .is_ok()
    );
    assert!(
        coord
            .register_endpoint(
                FeedbackEndpointSpec::touchosc_default("phone_stage", "舞台手机"),
                1_000_000
            )
            .is_ok()
    );
    assert!(
        coord
            .register_binding(sample_fader_binding("b_fader_1", "/mixer/1/fader"))
            .is_ok()
    );

    let msg = OscMessage::new("/mixer/1/fader", vec![OscValue::Float(0.65)], 1_010_000)
        .with_sequence(10)
        .with_source("ipad_foh");
    let res = coord.ingest_inbound("ipad_foh", &msg, 1_010_000);
    assert!(res.is_ok());

    if let Ok(InboundOutcome::Accepted { forwarded, .. }) = res {
        let ipad_decision = forwarded
            .iter()
            .find(|o| o.endpoint_id == "ipad_foh")
            .map(|o| o.decision);
        let phone_decision = forwarded
            .iter()
            .find(|o| o.endpoint_id == "phone_stage")
            .map(|o| o.decision);
        assert_eq!(ipad_decision, Some(RateLimitDecision::SuppressedByEcho));
        assert_eq!(phone_decision, Some(RateLimitDecision::EmitNow));
    }

    let stale = OscMessage::new("/mixer/1/fader", vec![OscValue::Float(0.2)], 1_020_000)
        .with_sequence(9)
        .with_source("ipad_foh");
    let stale_res = coord.ingest_inbound("ipad_foh", &stale, 1_020_000);
    assert!(matches!(
        stale_res,
        Ok(InboundOutcome::DroppedStaleSequence {
            incoming: 9,
            last_seen: 10,
            ..
        })
    ));

    let bad_type = OscMessage::new(
        "/mixer/1/fader",
        vec![OscValue::String("oops".to_string())],
        1_030_000,
    );
    assert!(matches!(
        coord.ingest_inbound("ipad_foh", &bad_type, 1_030_000),
        Err(OscFeedbackError::TypeMismatch { .. })
    ));
}

#[test]
fn test_subscriptions_and_state_sync_pagination() {
    let mut coord = BidirectionalFeedbackCoordinator::new();
    let mut spec = FeedbackEndpointSpec::touchosc_default("monitor_tablet", "监听平板");
    spec.max_udp_payload_bytes = 256;
    assert!(coord.register_endpoint(spec, 0).is_ok());
    assert!(
        coord
            .subscribe(
                "monitor_tablet",
                SubscriptionFilter {
                    filter_id: "only_mixer".to_string(),
                    address_pattern: ["/mixer/", "*"].concat(),
                    namespace_filter: Some(OscNamespace::Mixer),
                    min_priority: FeedbackPriority::Normal,
                    enabled: true,
                },
            )
            .is_ok()
    );

    for i in 1..=20 {
        let addr = format!("/mixer/{}/fader", i);
        assert!(
            coord
                .publish_daw_state(&addr, OscValue::Float(0.5), None, 1000)
                .is_ok()
        );
    }
    assert!(
        coord
            .publish_daw_state("/meter/1/vu", OscValue::Float(0.9), None, 1000)
            .is_ok()
    );

    let batch = coord.plan_state_sync("monitor_tablet", SyncSnapshotMode::Full, 256, 2000);
    assert!(batch.is_ok());
    if let Ok(plan) = batch {
        assert!(!plan.messages.is_empty());
        assert!(plan.estimated_bytes <= 256);
        assert!(plan.has_more);
        assert!(plan.remaining_count > 0);
        assert!(
            plan.messages
                .iter()
                .all(|m| m.address.starts_with("/mixer/"))
        );
    }
}

#[test]
fn test_heartbeat_timeout_recovery_and_status_transitions() {
    let mut coord = BidirectionalFeedbackCoordinator::new();
    let mut spec = FeedbackEndpointSpec::touchosc_default("ep_a", "终端 A");
    spec.heartbeat_interval_us = 1_000_000;
    spec.heartbeat_timeout_us = 3_000_000;
    assert!(coord.register_endpoint(spec, 0).is_ok());

    let missed = coord.evaluate_heartbeats(3_500_000);
    assert_eq!(missed, vec!["ep_a".to_string()]);
    assert_eq!(
        coord.endpoint("ep_a").map(|s| s.status),
        Some(EndpointStatus::HeartbeatMissed)
    );

    assert!(coord.record_heartbeat("ep_a", 4_000_000).is_ok());
    assert_eq!(
        coord.endpoint("ep_a").map(|s| s.status),
        Some(EndpointStatus::Active)
    );
    assert_eq!(
        coord.endpoint("ep_a").map(|s| s.metrics.reconnect_count),
        Some(1)
    );
}

#[test]
fn test_canonical_report_roundtrip_and_budget_audit() {
    let mut coord = BidirectionalFeedbackCoordinator::new();
    assert!(
        coord
            .register_endpoint(FeedbackEndpointSpec::touchosc_default("ep_1", "终端 1"), 0)
            .is_ok()
    );
    assert!(
        coord
            .register_endpoint(FeedbackEndpointSpec::touchosc_default("ep_2", "终端 2"), 0)
            .is_ok()
    );
    assert!(
        coord
            .publish_daw_state("/transport/play", OscValue::Bool(true), None, 100)
            .is_ok()
    );

    let encoded = coord.encode_canonical_report();
    let decoded = decode_canonical_summary(&encoded);
    assert!(decoded.is_ok());
    if let Ok(summary) = decoded {
        assert_eq!(summary.schema_version, 1);
        assert_eq!(summary.endpoint_count, 2);
        assert_eq!(summary.tracked_state_count, 1);
        assert!(summary.endpoint_ids.contains("ep_1"));
        assert!(summary.endpoint_ids.contains("ep_2"));
    }

    let bad_ver = encoded.replace("schema_version=1", "schema_version=99");
    assert!(matches!(
        decode_canonical_summary(&bad_ver),
        Err(OscFeedbackError::CodecError(_))
    ));

    let snap = coord.build_telemetry_snapshot(500);
    let report = evaluate_budget_compliance(&snap, &FeedbackBudgetLimits::default());
    assert!(report.compliant);
    assert!(report.violations_zh.is_empty());

    let tight = FeedbackBudgetLimits {
        max_endpoints: 1,
        max_pending_queue_depth: 10,
        max_drop_ratio_permille: 0,
        max_outbound_bytes_total: 100,
    };
    let fail_report = evaluate_budget_compliance(&snap, &tight);
    assert!(!fail_report.compliant);
    assert!(!fail_report.violations_zh.is_empty());
}

#[test]
fn test_flush_tick_bundle_emission_and_end_to_end_live_show() {
    let mut coord = BidirectionalFeedbackCoordinator::new();
    let mut spec = FeedbackEndpointSpec::touchosc_default("foh_ipad", "FOH 主控");
    spec.max_messages_per_sec = 40;
    spec.burst_capacity = 2;
    spec.bundle_enabled = true;
    assert!(coord.register_endpoint(spec, 0).is_ok());

    for i in 1..=6 {
        let addr = format!("/meter/{}/vu", i);
        assert!(
            coord
                .publish_daw_state(&addr, OscValue::Float(0.1 * i as f32), None, 1_000)
                .is_ok()
        );
    }

    let plans = coord.flush_tick(200_000, DEFAULT_UDP_MTU_PAYLOAD_BYTES);
    assert_eq!(plans.len(), 1);
    assert!(plans[0].messages.len() >= 2);
    assert!(plans[0].bundle.is_some());

    let snap = coord.build_telemetry_snapshot(200_000);
    assert!(snap.total_outbound_emitted >= 2);
    assert!(snap.total_outbound_bytes > 0);
}
