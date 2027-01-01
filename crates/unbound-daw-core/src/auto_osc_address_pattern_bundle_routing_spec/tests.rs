use super::*;
use std::collections::BTreeMap;

fn assert_ok<T>(res: Result<T, OscSpecError>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "操作失败：{err}");
            loop {}
        }
    }
}

fn assert_err<T: std::fmt::Debug>(res: Result<T, OscSpecError>) -> OscSpecError {
    match res {
        Ok(val) => {
            assert!(false, "本应返回错误却得到成功值：{val:?}");
            loop {}
        }
        Err(err) => err,
    }
}

fn assert_zh_error(err: &OscSpecError) {
    let msg = err.to_string();
    assert!(!msg.is_empty(), "错误消息不应为空");
    let has_cjk = msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    assert!(has_cjk, "错误消息必须包含简体中文：{msg}");
}

#[test]
fn osc_message_all_type_tags_roundtrip() {
    let msg = assert_ok(OscMessage::new(
        "/track/1/all_types",
        vec![
            OscArg::Int(-42),
            OscArg::Float(0.75),
            OscArg::String("混音轨道".to_string()),
            OscArg::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01]),
            OscArg::True,
            OscArg::False,
            OscArg::Nil,
            OscArg::Impulse,
        ],
    ));
    assert_eq!(msg.type_tag_string(), ",ifsbTFNI");
    let packet = OscPacket::Message(msg.clone());
    let encoded = assert_ok(encode_packet(&packet));
    assert_eq!(encoded.len() % 4, 0);
    let decoded = assert_ok(decode_packet(&encoded));
    assert_eq!(decoded, packet);
}

#[test]
fn osc_nested_bundle_and_immediate_timetag_roundtrip() {
    let inner_msg_a = assert_ok(OscMessage::new(
        "/bus/master/gain",
        vec![OscArg::Float(0.5)],
    ));
    let inner_msg_b = assert_ok(OscMessage::new("/bus/master/mute", vec![OscArg::True]));
    let child_bundle = OscBundle::new(
        NtpTimetag::from_seconds_and_fraction(100, 0x8000_0000),
        vec![OscPacket::Message(inner_msg_b)],
    );
    let root_bundle = OscBundle::new(
        NtpTimetag::immediate(),
        vec![
            OscPacket::Message(inner_msg_a),
            OscPacket::Bundle(child_bundle),
        ],
    );
    assert!(root_bundle.timetag.is_immediate());
    assert_eq!(root_bundle.timetag.raw(), 0x0000_0000_0000_0001);
    let packet = OscPacket::Bundle(root_bundle);
    let encoded = assert_ok(encode_packet(&packet));
    assert_eq!(&encoded[..8], osc_bundle_header_bytes());
    assert_eq!(encoded.len() % 4, 0);
    let decoded = assert_ok(decode_packet(&encoded));
    assert_eq!(decoded, packet);
}

#[test]
fn pattern_matching_exact_single_wildcard_and_double_slash() {
    let limits = default_pattern_limits();
    assert!(assert_ok(match_osc_address_pattern(
        "/track/1/volume",
        "/track/1/volume",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        "/track/1/volume",
        "/track/2/volume",
        limits
    )));
    assert!(assert_ok(match_osc_address_pattern(
        "/track/?/pan",
        "/track/3/pan",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        "/track/?/pan",
        "/track/12/pan",
        limits
    )));
    let star_pat = concat!("/track/", "*", "/volume");
    assert!(assert_ok(match_osc_address_pattern(
        star_pat,
        "/track/drums_bus/volume",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        star_pat,
        "/track/drums/sub/volume",
        limits
    )));
    let double_root = concat!("/", "/volume");
    assert!(assert_ok(match_osc_address_pattern(
        double_root,
        "/volume",
        limits
    )));
    assert!(assert_ok(match_osc_address_pattern(
        double_root,
        "/track/1/fx/volume",
        limits
    )));
    let double_mid = concat!("/track/", "/pan");
    assert!(assert_ok(match_osc_address_pattern(
        double_mid,
        "/track/pan",
        limits
    )));
    assert!(assert_ok(match_osc_address_pattern(
        double_mid,
        "/track/1/insert/2/pan",
        limits
    )));
}

#[test]
fn pattern_matching_char_class_and_brace_alternatives() {
    let limits = default_pattern_limits();
    assert!(assert_ok(match_osc_address_pattern(
        "/track/[1-4]/{vol,pan,mute}",
        "/track/2/pan",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        "/track/[1-4]/{vol,pan,mute}",
        "/track/5/pan",
        limits
    )));
    assert!(assert_ok(match_osc_address_pattern(
        "/ch/[!0-9]/gain",
        "/ch/a/gain",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        "/ch/[!0-9]/gain",
        "/ch/7/gain",
        limits
    )));
    let nested_brace = "/fx/{eq,comp_{fast,slow}}/mix";
    assert!(assert_ok(match_osc_address_pattern(
        nested_brace,
        "/fx/comp_slow/mix",
        limits
    )));
    assert!(!assert_ok(match_osc_address_pattern(
        nested_brace,
        "/fx/reverb/mix",
        limits
    )));
}

#[test]
fn pattern_matching_redos_limits_and_syntax_errors() {
    let tight = PatternMatcherLimits {
        max_recursion_depth: 6,
        max_steps: 25,
        max_pattern_len: 128,
    };
    let evil_pat = concat!("/", "*", "a", "*", "a", "*", "a", "*", "b");
    let err = assert_err(match_osc_address_pattern(
        evil_pat,
        "/aaaaaaaaaaaaaaaaaaaa",
        tight,
    ));
    assert_zh_error(&err);
    assert!(matches!(
        err,
        OscSpecError::PatternStepBudgetExceeded { .. }
            | OscSpecError::PatternRecursionLimitExceeded { .. }
    ));

    let bad_patterns = [
        "",
        "track/1/vol",
        "/track/1/",
        concat!("/", "/", "/vol"),
        "/track/[z-a]/vol",
        "/track/[]/vol",
        "/track/[1-4/vol",
        "/track/{vol,}/gain",
        "/track/{vol,pan/gain",
    ];
    for pat in bad_patterns {
        let e = assert_err(OscAddressPattern::parse(pat, default_pattern_limits()));
        assert_zh_error(&e);
    }
}

#[test]
fn bidirectional_routing_linear_log_enum_and_feedback_guard() {
    let mut table = OscRoutingTable::new(default_pattern_limits());
    let vol_target = DawParamTarget::new("track-1", None, "volume_db");
    let freq_target = DawParamTarget::new("track-1", Some("eq-1".to_string()), "cutoff_hz");
    let mode_target = DawParamTarget::new("track-1", Some("eq-1".to_string()), "filter_mode");

    assert_ok(table.register_rule(OscRouteRule {
        route_id: "r_vol".to_string(),
        address_pattern: "/track/[1-2]/{vol,volume}".to_string(),
        canonical_address: "/track/1/volume".to_string(),
        target: vol_target.clone(),
        direction: RouteDirection::Bidirectional,
        scaling: OscValueScaling::Linear {
            osc_min: 0.0,
            osc_max: 1.0,
            param_min: -60.0,
            param_max: 12.0,
            invert: true,
            clamp: true,
        },
        guard: FeedbackLoopGuardConfig {
            suppression_window_ms: 50,
            min_emit_interval_ms: 15,
            value_epsilon: 0.01,
        },
    }));

    assert_ok(table.register_rule(OscRouteRule {
        route_id: "r_freq".to_string(),
        address_pattern: "/track/1/eq/cutoff".to_string(),
        canonical_address: "/track/1/eq/cutoff".to_string(),
        target: freq_target.clone(),
        direction: RouteDirection::Bidirectional,
        scaling: OscValueScaling::Logarithmic {
            osc_min: 0.0,
            osc_max: 1.0,
            param_min: 20.0,
            param_max: 20_000.0,
            curve: 1.0,
            invert: false,
            clamp: true,
        },
        guard: FeedbackLoopGuardConfig {
            suppression_window_ms: 30,
            min_emit_interval_ms: 10,
            value_epsilon: 0.0,
        },
    }));

    let mut enum_map = BTreeMap::new();
    enum_map.insert(OscEnumKey::Int(0), "LowPass".to_string());
    enum_map.insert(OscEnumKey::Int(1), "HighPass".to_string());
    enum_map.insert(OscEnumKey::String("notch".to_string()), "Notch".to_string());
    assert_ok(table.register_rule(OscRouteRule {
        route_id: "r_mode".to_string(),
        address_pattern: "/track/1/eq/mode".to_string(),
        canonical_address: "/track/1/eq/mode".to_string(),
        target: mode_target.clone(),
        direction: RouteDirection::Bidirectional,
        scaling: OscValueScaling::DiscreteEnum { mappings: enum_map },
        guard: FeedbackLoopGuardConfig {
            suppression_window_ms: 20,
            min_emit_interval_ms: 5,
            value_epsilon: 0.0,
        },
    }));

    let in_vol = assert_ok(OscMessage::new("/track/1/vol", vec![OscArg::Float(0.25)]));
    let out1 = assert_ok(table.route_inbound(&in_vol, 1_000));
    assert_eq!(out1.len(), 1);
    assert_eq!(out1[0].status, RouteOutcomeStatus::Delivered);
    match &out1[0].mapped_value {
        Some(DawParamValue::Float(v)) => assert!((v - (-6.0)).abs() < 1e-6),
        other => assert!(false, "意外的映射值：{other:?}"),
    }

    let fb_suppressed =
        assert_ok(table.route_outbound(&vol_target, &DawParamValue::Float(-6.0), 1_020));
    assert_eq!(fb_suppressed.len(), 1);
    assert_eq!(
        fb_suppressed[0].status,
        RouteOutcomeStatus::SuppressedByFeedbackGuard
    );

    let out_allowed =
        assert_ok(table.route_outbound(&vol_target, &DawParamValue::Float(-6.0), 1_060));
    assert_eq!(out_allowed.len(), 1);
    assert_eq!(out_allowed[0].status, RouteOutcomeStatus::Delivered);
    let emitted = match &out_allowed[0].message {
        Some(m) => m,
        None => {
            assert!(false, "应生成出站消息");
            return;
        }
    };
    assert_eq!(emitted.address, "/track/1/volume");
    match emitted.args.first() {
        Some(OscArg::Float(f)) => assert!((*f - 0.25).abs() < 1e-5),
        other => assert!(false, "出站反向缩放值不符：{other:?}"),
    }

    let throttled_out =
        assert_ok(table.route_outbound(&vol_target, &DawParamValue::Float(-12.0), 1_065));
    assert_eq!(
        throttled_out[0].status,
        RouteOutcomeStatus::ThrottledByRateLimit
    );

    let in_echo = assert_ok(OscMessage::new(
        "/track/1/volume",
        vec![OscArg::Float(0.25)],
    ));
    let in_suppressed = assert_ok(table.route_inbound(&in_echo, 1_080));
    assert_eq!(
        in_suppressed[0].status,
        RouteOutcomeStatus::SuppressedByFeedbackGuard
    );

    let in_freq = assert_ok(OscMessage::new(
        "/track/1/eq/cutoff",
        vec![OscArg::Float(0.5)],
    ));
    let freq_res = assert_ok(table.route_inbound(&in_freq, 2_000));
    match &freq_res[0].mapped_value {
        Some(DawParamValue::Float(hz)) => {
            let want = (20.0_f64 * 20_000.0_f64).sqrt();
            assert!((hz - want).abs() < 1e-3);
        }
        other => assert!(false, "对数映射结果不符：{other:?}"),
    }
    let freq_out = assert_ok(table.route_outbound(
        &freq_target,
        &DawParamValue::Float((20.0_f64 * 20_000.0_f64).sqrt()),
        2_050,
    ));
    assert_eq!(freq_out[0].status, RouteOutcomeStatus::Delivered);
    match freq_out[0].message.as_ref().and_then(|m| m.args.first()) {
        Some(OscArg::Float(f)) => assert!((*f - 0.5).abs() < 1e-5),
        other => assert!(false, "对数反向映射结果不符：{other:?}"),
    }

    let in_mode = assert_ok(OscMessage::new(
        "/track/1/eq/mode",
        vec![OscArg::String("notch".to_string())],
    ));
    let mode_res = assert_ok(table.route_inbound(&in_mode, 3_000));
    assert_eq!(
        mode_res[0].mapped_value,
        Some(DawParamValue::EnumVariant("Notch".to_string()))
    );
    let mode_out = assert_ok(table.route_outbound(
        &mode_target,
        &DawParamValue::EnumVariant("HighPass".to_string()),
        3_050,
    ));
    assert_eq!(
        mode_out[0].message.as_ref().map(|m| m.args.clone()),
        Some(vec![OscArg::Int(1)])
    );

    let digest = table.audit_summary().render_deterministic_digest();
    assert!(digest.contains("入站尝试=4"));
    assert!(digest.contains("路由[r_vol]:"));
    assert!(digest.contains("路由[r_freq]:"));
    assert!(digest.contains("路由[r_mode]:"));
}

#[test]
fn bundle_scheduler_timetag_ordering_and_expiration_policies() {
    let now = NtpTimetag::from_millis(10_000);
    let mut sched = BundleScheduler::new(
        ExpiredBundlePolicy::DropIfOlderThanMs(500),
        CodecLimits::default(),
    );

    let late_msg = assert_ok(OscMessage::new("/track/1/a", vec![OscArg::Int(1)]));
    let ok_expired_msg = assert_ok(OscMessage::new("/track/1/b", vec![OscArg::Int(2)]));
    let immediate_msg = assert_ok(OscMessage::new("/track/1/c", vec![OscArg::Int(3)]));
    let future_early_1 = assert_ok(OscMessage::new("/track/1/d", vec![OscArg::Int(4)]));
    let future_early_2 = assert_ok(OscMessage::new("/track/1/e", vec![OscArg::Int(5)]));
    let future_later = assert_ok(OscMessage::new("/track/1/f", vec![OscArg::Int(6)]));

    let rep_late = assert_ok(sched.enqueue_packet(
        OscPacket::Bundle(OscBundle::new(
            NtpTimetag::from_millis(9_000),
            vec![OscPacket::Message(late_msg)],
        )),
        now,
    ));
    assert_eq!(rep_late.expired_dropped_count, 1);
    assert_eq!(rep_late.enqueued_count, 0);

    let rep_ok_exp = assert_ok(sched.enqueue_packet(
        OscPacket::Bundle(OscBundle::new(
            NtpTimetag::from_millis(9_800),
            vec![OscPacket::Message(ok_expired_msg)],
        )),
        now,
    ));
    assert_eq!(rep_ok_exp.enqueued_count, 1);
    assert_eq!(rep_ok_exp.expired_dropped_count, 0);

    let rep_future = assert_ok(sched.enqueue_packet(
        OscPacket::Bundle(OscBundle::new(
            NtpTimetag::from_millis(10_500),
            vec![
                OscPacket::Message(future_early_1),
                OscPacket::Message(future_early_2),
            ],
        )),
        now,
    ));
    assert_eq!(rep_future.enqueued_count, 2);

    let rep_later = assert_ok(sched.enqueue_packet(
        OscPacket::Bundle(OscBundle::new(
            NtpTimetag::from_millis(11_000),
            vec![OscPacket::Message(future_later)],
        )),
        now,
    ));
    assert_eq!(rep_later.enqueued_count, 1);

    let rep_imm = assert_ok(sched.enqueue_packet(OscPacket::Message(immediate_msg), now));
    assert_eq!(rep_imm.immediate_count, 1);
    assert_eq!(sched.pending_count(), 5);

    let due_now = sched.drain_due(now);
    let addrs_now: Vec<String> = due_now.into_iter().map(|e| e.message.address).collect();
    assert_eq!(addrs_now, vec!["/track/1/c", "/track/1/b"]);

    let due_10500 = sched.drain_due(NtpTimetag::from_millis(10_500));
    let addrs_10500: Vec<String> = due_10500.into_iter().map(|e| e.message.address).collect();
    assert_eq!(addrs_10500, vec!["/track/1/d", "/track/1/e"]);
    assert_eq!(sched.pending_count(), 1);

    let child_earlier = OscPacket::Bundle(OscBundle::new(
        NtpTimetag::from_millis(12_000),
        vec![OscPacket::Bundle(OscBundle::new(
            NtpTimetag::from_millis(11_500),
            vec![OscPacket::Message(assert_ok(OscMessage::new(
                "/track/1/bad",
                vec![],
            )))],
        ))],
    ));
    let err = assert_err(sched.enqueue_packet(child_earlier, now));
    assert_zh_error(&err);
    assert!(matches!(
        err,
        OscSpecError::BundleChildTimetagEarlierThanParent { .. }
    ));
}

#[test]
fn invalid_binary_streams_and_out_of_range_errors_are_simplified_chinese() {
    let e_empty = assert_err(decode_packet(&[]));
    assert_zh_error(&e_empty);
    assert_eq!(e_empty, OscSpecError::EmptyPacket);

    let e_unaligned = assert_err(decode_packet(&[b'/', b'a', 0]));
    assert_zh_error(&e_unaligned);
    assert!(matches!(
        e_unaligned,
        OscSpecError::UnalignedPacketLength { .. }
    ));

    let e_nonzero_pad = assert_err(decode_packet(&[b'/', b'a', 0, 1, b',', 0, 0, 0]));
    assert_zh_error(&e_nonzero_pad);
    assert!(matches!(
        e_nonzero_pad,
        OscSpecError::NonZeroPaddingByte { .. }
    ));

    let e_bad_tag = assert_err(decode_packet(&[b'/', b'a', 0, 0, b',', b'Z', 0, 0]));
    assert_zh_error(&e_bad_tag);
    assert_eq!(e_bad_tag, OscSpecError::UnsupportedTypeTag { tag: 'Z' });

    let e_nan = assert_err(encode_message(&assert_ok(OscMessage::new(
        "/a",
        vec![OscArg::Float(f32::NAN)],
    ))));
    assert_zh_error(&e_nan);
    assert_eq!(e_nan, OscSpecError::NonFiniteFloatValue);

    let mut table = OscRoutingTable::new(default_pattern_limits());
    let e_bad_log = assert_err(table.register_rule(OscRouteRule {
        route_id: "bad_log".to_string(),
        address_pattern: "/a".to_string(),
        canonical_address: "/a".to_string(),
        target: DawParamTarget::new("t1", None, "p1"),
        direction: RouteDirection::InboundOnly,
        scaling: OscValueScaling::Logarithmic {
            osc_min: 0.0,
            osc_max: 1.0,
            param_min: 0.0,
            param_max: 100.0,
            curve: 1.0,
            invert: false,
            clamp: false,
        },
        guard: FeedbackLoopGuardConfig::default(),
    }));
    assert_zh_error(&e_bad_log);
    assert!(matches!(
        e_bad_log,
        OscSpecError::InvalidScalingConfig { .. }
    ));

    assert_ok(table.register_rule(OscRouteRule {
        route_id: "strict_lin".to_string(),
        address_pattern: "/strict".to_string(),
        canonical_address: "/strict".to_string(),
        target: DawParamTarget::new("t1", None, "p2"),
        direction: RouteDirection::InboundOnly,
        scaling: OscValueScaling::Linear {
            osc_min: 0.0,
            osc_max: 1.0,
            param_min: 0.0,
            param_max: 100.0,
            invert: false,
            clamp: false,
        },
        guard: FeedbackLoopGuardConfig::default(),
    }));
    let oob_msg = assert_ok(OscMessage::new("/strict", vec![OscArg::Float(1.5)]));
    let e_oob = assert_err(table.route_inbound(&oob_msg, 100));
    assert_zh_error(&e_oob);
    assert!(matches!(e_oob, OscSpecError::IncompatibleOscValue { .. }));
}
