use super::{
    FeedbackDecision, OscBindingSpec, OscCurveKind, OscDirection, OscFeedbackMap,
    OscFeedbackRouter, OscFeedbackSpecError, OscMessage, OscValue, OscValueKind,
    TouchOscWidgetKind, build_default_mixer_map, build_page_summaries, validate_osc_address,
};
use std::collections::BTreeMap;

fn make_fader_spec(binding_id: &str, target_id: &str, address: &str) -> OscBindingSpec {
    OscBindingSpec {
        binding_id: binding_id.to_string(),
        target_id: target_id.to_string(),
        osc_address: address.to_string(),
        direction: OscDirection::Bidirectional,
        value_kind: OscValueKind::FloatNormalized,
        curve: OscCurveKind::Linear,
        widget_kind: TouchOscWidgetKind::FaderV,
        host_min: 0.0,
        host_max: 100.0,
        osc_min: 0.0,
        osc_max: 1.0,
        feedback_epsilon: 0.005,
        throttle_interval_ms: 25,
        echo_suppression_ms: 150,
        color_tag: "blue".to_string(),
        page_name: "mixer".to_string(),
    }
}

#[test]
fn validate_address_rules() {
    assert!(validate_osc_address("/mixer/track/1/fader").is_ok());
    assert_eq!(
        validate_osc_address(""),
        Err(OscFeedbackSpecError::EmptyAddress)
    );
    assert!(matches!(
        validate_osc_address("mixer/1"),
        Err(OscFeedbackSpecError::InvalidAddressPrefix { .. })
    ));
    assert!(matches!(
        validate_osc_address("/mixer/track 1"),
        Err(OscFeedbackSpecError::AddressContainsWhitespace { .. })
    ));
    let too_long = format!("/{}", "a".repeat(130));
    assert!(matches!(
        validate_osc_address(&too_long),
        Err(OscFeedbackSpecError::AddressTooLong { .. })
    ));
}

#[test]
fn map_prevents_duplicates_and_enforces_capacity() {
    let mut map = OscFeedbackMap::new(2).unwrap_or_else(|_| unreachable_fallback());
    let first = make_fader_spec("b1", "t1", "/a/1");
    assert!(map.insert(first).is_ok());
    assert!(matches!(
        map.insert(make_fader_spec("b1", "t2", "/a/2")),
        Err(OscFeedbackSpecError::DuplicateBindingId { .. })
    ));
    assert!(matches!(
        map.insert(make_fader_spec("b2", "t1", "/a/2")),
        Err(OscFeedbackSpecError::DuplicateTargetId { .. })
    ));
    assert!(matches!(
        map.insert(make_fader_spec("b2", "t2", "/a/1")),
        Err(OscFeedbackSpecError::DuplicateOscAddress { .. })
    ));
    assert!(map.insert(make_fader_spec("b2", "t2", "/a/2")).is_ok());
    assert!(matches!(
        map.insert(make_fader_spec("b3", "t3", "/a/3")),
        Err(OscFeedbackSpecError::CapacityExceeded { .. })
    ));
    assert_eq!(map.len(), 2);
    assert!(map.remove_by_id("b1").is_ok());
    assert_eq!(map.len(), 1);
    assert!(map.get_by_address("/a/1").is_none());
}

fn unreachable_fallback() -> OscFeedbackMap {
    match OscFeedbackMap::new(1) {
        Ok(m) => m,
        Err(_) => loop {},
    }
}

#[test]
fn curve_roundtrip_linear_log_exp_and_stepped() {
    let mut spec = make_fader_spec("b1", "t1", "/t/1");
    spec.curve = OscCurveKind::Linear;
    let h = spec.osc_to_host(0.4).ok().unwrap_or(0.0);
    let o = spec.host_to_osc(h).ok().unwrap_or(0.0);
    assert!((o - 0.4).abs() < 1e-9);

    spec.curve = OscCurveKind::Logarithmic;
    let h_log = spec.osc_to_host(0.6).ok().unwrap_or(0.0);
    let o_log = spec.host_to_osc(h_log).ok().unwrap_or(0.0);
    assert!((o_log - 0.6).abs() < 1e-9);

    spec.curve = OscCurveKind::Exponential;
    let h_exp = spec.osc_to_host(0.75).ok().unwrap_or(0.0);
    let o_exp = spec.host_to_osc(h_exp).ok().unwrap_or(0.0);
    assert!((o_exp - 0.75).abs() < 1e-9);

    spec.curve = OscCurveKind::Stepped { steps: 5 };
    let h_step = spec.osc_to_host(0.51).ok().unwrap_or(0.0);
    assert!((h_step - 50.0).abs() < 1e-9);
}

#[test]
fn echo_suppression_blocks_loopback_within_window() {
    let Ok(mut map) = OscFeedbackMap::new(4) else {
        return;
    };
    assert!(map.insert(make_fader_spec("b1", "t1", "/fader/1")).is_ok());
    let Ok(mut router) = OscFeedbackRouter::new(map, 150, 100) else {
        return;
    };

    let inbound = OscMessage {
        address: "/fader/1".to_string(),
        value: OscValue::Float(0.5),
        source_id: "ipad_touchosc".to_string(),
        timestamp_ms: 1000,
    };
    let res_in = router.process_inbound(&inbound);
    assert!(matches!(
        res_in,
        Ok((FeedbackDecision::Dispatch, Some(v))) if (v - 50.0).abs() < 1e-9
    ));

    let res_echo = router.process_host_change("t1", 50.2, 1080);
    assert!(matches!(
        res_echo,
        Ok((FeedbackDecision::SuppressedEcho, None))
    ));

    let res_after = router.process_host_change("t1", 80.0, 1200);
    assert!(matches!(
        res_after,
        Ok((FeedbackDecision::Dispatch, Some(_)))
    ));

    let diag = router.diagnostics();
    assert_eq!(diag.dispatched_inbound_total, 1);
    assert_eq!(diag.suppressed_echo_total, 1);
    assert_eq!(diag.dispatched_outbound_total, 1);
}

#[test]
fn throttle_coalesces_and_flushes_latest_value() {
    let Ok(mut map) = OscFeedbackMap::new(4) else {
        return;
    };
    assert!(map.insert(make_fader_spec("b1", "t1", "/fader/1")).is_ok());
    let Ok(mut router) = OscFeedbackRouter::new(map, 100, 100) else {
        return;
    };

    let first = router.process_host_change("t1", 10.0, 1000);
    assert!(matches!(first, Ok((FeedbackDecision::Dispatch, Some(_)))));

    let second = router.process_host_change("t1", 30.0, 1010);
    assert!(matches!(
        second,
        Ok((FeedbackDecision::SuppressedThrottled, None))
    ));

    let third = router.process_host_change("t1", 70.0, 1015);
    assert!(matches!(
        third,
        Ok((FeedbackDecision::SuppressedThrottled, None))
    ));
    assert_eq!(router.diagnostics().pending_outbound_count, 1);

    let early_flush = router.flush_pending(1020);
    assert!(early_flush.is_empty());

    let flushed = router.flush_pending(1030);
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].address, "/fader/1");
    assert_eq!(flushed[0].value, OscValue::Float(0.7));
    assert_eq!(router.diagnostics().pending_outbound_count, 0);
}

#[test]
fn direction_and_deadband_are_enforced() {
    let Ok(mut map) = OscFeedbackMap::new(4) else {
        return;
    };
    let mut meter = make_fader_spec("m1", "meter1", "/meter/1");
    meter.direction = OscDirection::OutboundOnly;
    assert!(map.insert(meter).is_ok());

    let mut trigger = make_fader_spec("tr1", "trig1", "/trig/1");
    trigger.direction = OscDirection::InboundOnly;
    assert!(map.insert(trigger).is_ok());

    let Ok(mut router) = OscFeedbackRouter::new(map, 100, 100) else {
        return;
    };

    let inbound_to_meter = OscMessage {
        address: "/meter/1".to_string(),
        value: OscValue::Float(0.5),
        source_id: "surface".to_string(),
        timestamp_ms: 100,
    };
    assert!(matches!(
        router.process_inbound(&inbound_to_meter),
        Ok((FeedbackDecision::SuppressedDirection, None))
    ));
    assert!(matches!(
        router.process_host_change("trig1", 50.0, 100),
        Ok((FeedbackDecision::SuppressedDirection, None))
    ));

    assert!(matches!(
        router.process_host_change("meter1", 50.0, 200),
        Ok((FeedbackDecision::Dispatch, Some(_)))
    ));
    assert!(matches!(
        router.process_host_change("meter1", 50.2, 300),
        Ok((FeedbackDecision::SuppressedDeadband, None))
    ));
}

#[test]
fn global_rate_limit_and_snapshot_sync() {
    let Ok(map) = build_default_mixer_map(2) else {
        return;
    };
    let Ok(mut router) = OscFeedbackRouter::new(map, 100, 2) else {
        return;
    };
    let mut host_values = BTreeMap::new();
    host_values.insert("track.1.volume_db".to_string(), -6.0);
    host_values.insert("track.1.pan".to_string(), 0.25);
    host_values.insert("track.2.volume_db".to_string(), -12.0);
    let synced = router.sync_all_snapshot(&host_values, 5000);
    assert!(matches!(synced, Ok(ref list) if list.len() == 2));
    assert_eq!(router.diagnostics().suppressed_rate_limit_total, 1);
    assert_eq!(router.diagnostics().pending_outbound_count, 1);

    let after_window = router.flush_pending(6100);
    assert_eq!(after_window.len(), 1);
    assert_eq!(router.diagnostics().pending_outbound_count, 0);
}

#[test]
fn default_mixer_map_and_page_summaries() {
    let Ok(map) = build_default_mixer_map(4) else {
        return;
    };
    assert_eq!(map.len(), 16);
    let summaries = build_page_summaries(&map);
    assert_eq!(summaries.len(), 2);
    let mixer = summaries.get("mixer");
    assert!(matches!(mixer, Some(s) if s.binding_count == 12 && s.bidirectional_count == 12));
    let meters = summaries.get("meters");
    assert!(matches!(meters, Some(s) if s.binding_count == 4 && s.outbound_only_count == 4));
    assert!(matches!(
        build_default_mixer_map(0),
        Err(OscFeedbackSpecError::InvalidTouchOscLayout { .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let msg = OscFeedbackSpecError::EmptyAddress.to_string();
    assert!(msg.contains("OSC 地址"));
    let msg2 = OscFeedbackSpecError::BindingNotFound {
        key: "/x".to_string(),
    }
    .to_string();
    assert!(msg2.contains("未找到"));
}
