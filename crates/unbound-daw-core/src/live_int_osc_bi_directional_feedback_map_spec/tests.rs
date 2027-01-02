use super::{
    DeferReason, FeedbackDecision, FeedbackPolarity, OscAddress, OscArgType, OscDirection,
    OscFeedbackError, OscFeedbackMapSpec, OscFeedbackMapping, OscFeedbackRouter, OscValue,
    ParameterRange, SuppressReason, ValueScaleCurve, fader_touch_realtime_policy,
    label_text_debounced_policy, meter_level_throttled_policy, toggle_button_strict_policy,
};

fn make_fader_mapping(
    id: &str,
    address: &str,
    param: &str,
) -> Result<OscFeedbackMapping, OscFeedbackError> {
    let osc_address = OscAddress::parse(address)?;
    Ok(OscFeedbackMapping {
        mapping_id: String::from(id),
        osc_address,
        parameter_id: String::from(param),
        direction: OscDirection::BiDirectional,
        arg_type: OscArgType::Float32,
        range: ParameterRange {
            min: 0.0,
            max: 1.0,
            default_value: 0.75,
            curve: ValueScaleCurve::Linear,
            polarity: FeedbackPolarity::Normal,
            clamp_out_of_range: true,
        },
        sync_policy: fader_touch_realtime_policy(),
        group_name: String::from("mixer"),
        enabled: true,
    })
}

#[test]
fn address_validation_and_curve_roundtrip() {
    assert!(OscAddress::parse("/track/1/volume").is_ok());
    assert!(OscAddress::parse("").is_err());
    assert!(OscAddress::parse("track/1/volume").is_err());
    assert!(OscAddress::parse("/track/1/").is_err());
    assert!(OscAddress::parse("/track/?/volume").is_err());
    assert!(OscAddress::parse("/track/1 volume").is_err());
    assert!(OscAddress::parse("/track/[12]/volume").is_err());

    let inv_range = ParameterRange {
        min: -60.0,
        max: 6.0,
        default_value: 0.0,
        curve: ValueScaleCurve::Decibel {
            min_db: -60.0,
            max_db: 6.0,
        },
        polarity: FeedbackPolarity::Inverted,
        clamp_out_of_range: true,
    };
    let u = inv_range.raw_to_unit(-60.0);
    assert!(matches!(u, Ok(v) if (v - 1.0).abs() < 1.0e-6));
    let r = inv_range.unit_to_raw(1.0);
    assert!(matches!(r, Ok(v) if (v - (-60.0)).abs() < 1.0e-6));

    let log_curve = ValueScaleCurve::Logarithmic { min_positive: 20.0 };
    let u_log = log_curve.normalize_to_unit(200.0, 20.0, 20_000.0);
    assert!(u_log.is_ok());
    if let Ok(u_val) = u_log {
        let back = log_curve.denormalize_from_unit(u_val, 20.0, 20_000.0);
        assert!(matches!(back, Ok(v) if (v - 200.0).abs() < 1.0));
    }
}

#[test]
fn registry_rejects_duplicates_and_validates_presets() {
    assert!(fader_touch_realtime_policy().validate().is_ok());
    assert!(meter_level_throttled_policy().validate().is_ok());
    assert!(label_text_debounced_policy().validate().is_ok());
    assert!(toggle_button_strict_policy().validate().is_ok());

    let Ok(mut spec) = OscFeedbackMapSpec::new("stage-osc", 120, 32) else {
        return;
    };
    let Ok(m1) = make_fader_mapping("f1", "/track/1/vol", "t1.vol") else {
        return;
    };
    let Ok(m_dup_id) = make_fader_mapping("f1", "/track/2/vol", "t2.vol") else {
        return;
    };
    let Ok(m_dup_addr) = make_fader_mapping("f2", "/track/1/vol", "t2.vol") else {
        return;
    };
    let Ok(m_dup_param) = make_fader_mapping("f2", "/track/2/vol", "t1.vol") else {
        return;
    };

    assert!(spec.add_mapping(m1).is_ok());
    assert!(matches!(
        spec.add_mapping(m_dup_id),
        Err(OscFeedbackError::DuplicateMappingId { .. })
    ));
    assert!(matches!(
        spec.add_mapping(m_dup_addr),
        Err(OscFeedbackError::DuplicateOscAddress { .. })
    ));
    assert!(matches!(
        spec.add_mapping(m_dup_param),
        Err(OscFeedbackError::DuplicateTargetParameter { .. })
    ));

    let fp = spec.compute_fingerprint();
    assert!(spec.verify_fingerprint(fp).is_ok());
    assert!(matches!(
        spec.verify_fingerprint(fp ^ 1),
        Err(OscFeedbackError::FingerprintMismatch { .. })
    ));
}

#[test]
fn inbound_routing_and_echo_guard_with_touch_hold() {
    let Ok(mut spec) = OscFeedbackMapSpec::new("touch-test", 100, 16) else {
        return;
    };
    let Ok(m1) = make_fader_mapping("f1", "/track/1/vol", "t1.vol") else {
        return;
    };
    assert!(spec.add_mapping(m1).is_ok());
    let Ok(mut router) = OscFeedbackRouter::new(spec) else {
        return;
    };

    let routed = router.ingest_inbound("/track/1/vol", OscValue::Float(0.6), 1_000_000);
    assert!(routed.is_ok());
    if let Ok(r) = routed {
        assert_eq!(r.parameter_id, "t1.vol");
        assert!((r.raw_parameter_value - 0.6).abs() < 1.0e-6);
        assert_eq!(r.echo_suppressed_until_us, 1_080_000);
    }

    let echo = router.submit_parameter_feedback("t1.vol", 0.65, 1_020_000);
    assert!(matches!(
        echo,
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::EchoGuardActive,
            ..
        })
    ));

    assert!(router.set_touch_state("f1", true, 1_030_000).is_ok());
    let held = router.submit_parameter_feedback("t1.vol", 0.70, 1_200_000);
    assert!(matches!(
        held,
        Ok(FeedbackDecision::Suppressed {
            reason: SuppressReason::EchoGuardNoTrailing
        })
    ));

    assert!(router.set_touch_state("f1", false, 1_300_000).is_ok());
    let release_hold = router.submit_parameter_feedback("t1.vol", 0.72, 1_350_000);
    assert!(matches!(
        release_hold,
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::EchoGuardActive,
            ..
        })
    ));

    let flushed = router.tick(1_450_000);
    assert!(matches!(flushed, Ok(ref v) if v.len() == 1));
}

#[test]
fn deadband_suppresses_jitter_but_snaps_endpoints() {
    let Ok(mut spec) = OscFeedbackMapSpec::new("deadband-test", 100, 16) else {
        return;
    };
    let Ok(mut m) = make_fader_mapping("f1", "/track/1/vol", "t1.vol") else {
        return;
    };
    m.sync_policy.deadband.abs_threshold = 0.01;
    m.sync_policy.throttle.min_interval_us = 0;
    assert!(spec.add_mapping(m).is_ok());

    let Ok(mut router) = OscFeedbackRouter::new(spec) else {
        return;
    };

    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.005, 100),
        Ok(FeedbackDecision::EmitNow(_))
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.009, 200),
        Ok(FeedbackDecision::Suppressed {
            reason: SuppressReason::DeadbandUnchanged
        })
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.0, 300),
        Ok(FeedbackDecision::EmitNow(ref msg)) if msg.value == OscValue::Float(0.0)
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 1.0, 400),
        Ok(FeedbackDecision::EmitNow(ref msg)) if msg.value == OscValue::Float(1.0)
    ));
}

#[test]
fn throttle_coalesces_and_flushes_trailing_edge() {
    let Ok(mut spec) = OscFeedbackMapSpec::new("throttle-test", 100, 16) else {
        return;
    };
    let Ok(m1) = make_fader_mapping("f1", "/track/1/vol", "t1.vol") else {
        return;
    };
    assert!(spec.add_mapping(m1).is_ok());
    let Ok(mut router) = OscFeedbackRouter::new(spec) else {
        return;
    };

    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.2, 10_000),
        Ok(FeedbackDecision::EmitNow(_))
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.3, 15_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::ThrottleInterval,
            ..
        })
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.8, 20_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::ThrottleInterval,
            ..
        })
    ));

    let too_early = router.tick(25_000);
    assert!(matches!(too_early, Ok(ref v) if v.is_empty()));

    let flushed = router.tick(26_000);
    assert!(matches!(
        flushed,
        Ok(ref v) if v.len() == 1 && v[0].value == OscValue::Float(0.8)
    ));
}

#[test]
fn debounce_settle_and_max_hold_for_text_feedback() {
    let Ok(mut spec) = OscFeedbackMapSpec::new("debounce-test", 100, 16) else {
        return;
    };
    let Ok(addr) = OscAddress::parse("/track/1/name") else {
        return;
    };
    let mapping = OscFeedbackMapping {
        mapping_id: String::from("label1"),
        osc_address: addr,
        parameter_id: String::from("t1.name"),
        direction: OscDirection::OutboundFeedbackOnly,
        arg_type: OscArgType::Text,
        range: ParameterRange {
            min: 0.0,
            max: 1.0,
            default_value: 0.0,
            curve: ValueScaleCurve::Linear,
            polarity: FeedbackPolarity::Normal,
            clamp_out_of_range: true,
        },
        sync_policy: label_text_debounced_policy(),
        group_name: String::from("labels"),
        enabled: true,
    };
    assert!(spec.add_mapping(mapping).is_ok());
    let Ok(mut router) = OscFeedbackRouter::new(spec) else {
        return;
    };

    assert!(matches!(
        router.submit_text_feedback("t1.name", String::from("A"), 100_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::DebounceSettle,
            ..
        })
    ));
    assert!(matches!(
        router.submit_text_feedback("t1.name", String::from("AB"), 180_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::DebounceSettle,
            ..
        })
    ));
    assert!(matches!(
        router.submit_text_feedback("t1.name", String::from("ABC"), 260_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::DebounceSettle,
            ..
        })
    ));
    assert!(matches!(
        router.submit_text_feedback("t1.name", String::from("ABCD"), 410_000),
        Ok(FeedbackDecision::EmitNow(ref msg)) if msg.value == OscValue::Text(String::from("ABCD"))
    ));
}

#[test]
fn rate_limit_priority_keepalive_resync_and_audit() {
    let Ok(mut spec) = OscFeedbackMapSpec::new("audit-test", 1, 16) else {
        return;
    };
    let Ok(mut low) = make_fader_mapping("low", "/track/1/vol", "t1.vol") else {
        return;
    };
    low.sync_policy.priority = 10;
    let Ok(mut high) = make_fader_mapping("high", "/track/2/mute", "t2.mute") else {
        return;
    };
    high.sync_policy = toggle_button_strict_policy();
    high.arg_type = OscArgType::Bool;
    high.sync_policy.priority = 240;

    assert!(spec.add_mapping(low).is_ok());
    assert!(spec.add_mapping(high).is_ok());

    let Ok(mut router) = OscFeedbackRouter::new(spec) else {
        return;
    };

    assert!(matches!(
        router.submit_parameter_feedback("t1.vol", 0.5, 100_000),
        Ok(FeedbackDecision::EmitNow(_))
    ));
    assert!(matches!(
        router.submit_parameter_feedback("t2.mute", 1.0, 200_000),
        Ok(FeedbackDecision::Deferred {
            reason: DeferReason::GlobalRateLimit,
            ..
        })
    ));

    let next_sec = router.tick(1_200_000);
    assert!(matches!(
        next_sec,
        Ok(ref v) if v.len() == 1 && v[0].mapping_id == "high"
    ));

    let keepalive = router.tick(2_200_000);
    assert!(matches!(
        keepalive,
        Ok(ref v) if v.len() == 1 && v[0].is_keepalive && v[0].mapping_id == "low"
    ));

    let resynced = router.force_resync_all(2_300_000);
    assert!(matches!(
        resynced,
        Ok(ref v) if v.len() == 2 && v[0].mapping_id == "high" && v[0].is_forced_resync
    ));

    let bad_ts = router.tick(2_000_000);
    assert!(matches!(
        bad_ts,
        Err(OscFeedbackError::NonMonotonicTimestamp { .. })
    ));
    if let Err(err) = bad_ts {
        assert!(err.message_zh().contains("非单调递增"));
    }

    let report = router.audit();
    assert_eq!(report.total_mappings, 2);
    assert_eq!(report.enabled_mappings, 2);
    assert_eq!(report.total_keepalives_emitted, 1);
}
