use super::*;

fn make_port(id: &str) -> MidiPortId {
    match MidiPortId::new(id) {
        Ok(port) => port,
        Err(err) => {
            assert!(err.to_string().is_empty(), "构造端口失败: {}", err);
            MidiPortId("fallback".to_string())
        }
    }
}

fn make_target(owner_id: u64, param_index: u32, name: &str) -> TargetParamId {
    match TargetParamId::new(owner_id, param_index, name) {
        Ok(t) => t,
        Err(err) => {
            assert!(err.to_string().is_empty(), "构造参数失败: {}", err);
            TargetParamId {
                owner_id,
                param_index,
                param_name: "fallback".to_string(),
            }
        }
    }
}

fn cc7_key(port: &str, channel: u8, controller: u8) -> MidiSourceKey {
    match MidiSourceKey::new(
        Some(make_port(port)),
        MidiChannelFilter::Exact(channel),
        MidiSourceKind::ControlChange7Bit { controller },
    ) {
        Ok(k) => k,
        Err(err) => {
            assert!(err.to_string().is_empty(), "构造 CC7 源键失败: {}", err);
            MidiSourceKey {
                port_id: None,
                channel: MidiChannelFilter::Omni,
                kind: MidiSourceKind::PitchBend,
            }
        }
    }
}

fn make_table(policy: ConflictPolicy) -> MidiLearnBindingTable {
    let cfg = MidiLearnTableConfig {
        conflict_policy: policy,
        ..MidiLearnTableConfig::default()
    };
    let mut table = match MidiLearnBindingTable::new(cfg) {
        Ok(t) => t,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建绑定表失败: {}", err);
            MidiLearnBindingTable {
                config: MidiLearnTableConfig::default(),
                ports: BTreeMap::new(),
                bindings: BTreeMap::new(),
                next_binding_id: 1,
                assembler: MidiMessageAssembler::default(),
                learn_session: MidiLearnSession::default(),
            }
        }
    };
    let mut port_a = match MidiPortDescriptor::new(make_port("usb-ctrl-a"), "主控台 A") {
        Ok(p) => p,
        Err(_) => return table,
    };
    port_a.default_encoder_mode = Some(RelativeEncoderMode::TwosComplement);
    let mut port_b = match MidiPortDescriptor::new(make_port("usb-ctrl-b"), "副控台 B") {
        Ok(p) => p,
        Err(_) => return table,
    };
    port_b.supports_14bit_cc = false;
    port_b.default_encoder_mode = Some(RelativeEncoderMode::SignBit64);
    assert!(table.register_port(port_a).is_ok());
    assert!(table.register_port(port_b).is_ok());
    table
}

fn abs_req(
    source_key: MidiSourceKey,
    scope: BindingScope,
    target: TargetParamId,
    mode: TakeoverMode,
    label: &str,
) -> BindingRegistrationRequest {
    BindingRegistrationRequest {
        source_key,
        scope,
        target,
        input_mode: ControlInputMode::Absolute,
        value_mapping: ValueRangeMapping::default(),
        takeover_config: TakeoverConfig {
            mode,
            ..TakeoverConfig::default()
        },
        label: label.to_string(),
    }
}

fn cc_msg(port: &str, channel: u8, controller: u8, value: u8, ts: u64) -> RawMidiMessage {
    RawMidiMessage::ControlChange {
        port_id: make_port(port),
        channel,
        controller,
        value,
        timestamp_ms: ts,
    }
}

#[test]
fn source_key_validation_and_cross_resolution_detection() {
    assert!(MidiSourceKind::cc_7bit(128).is_err());
    assert!(MidiSourceKind::cc_14bit(32, 64).is_err());
    assert!(MidiSourceKind::cc_14bit(1, 34).is_err());
    assert!(MidiSourceKind::cc_14bit(6, 38).is_err());
    assert!(MidiSourceKind::nrpn(128, 0, true).is_err());

    if let (Ok(a), Ok(b), Ok(c)) = (
        MidiSourceKind::cc_7bit(1),
        MidiSourceKind::cc_7bit(33),
        MidiSourceKind::cc_14bit(1, 33),
    ) {
        assert!(a.has_cross_resolution_collision(&c));
        assert!(b.has_cross_resolution_collision(&c));
        assert!(!a.has_cross_resolution_collision(&b));
        assert_eq!(c.max_raw_value(), 16383);
    } else {
        assert!(false, "合法 CC 源构造失败");
    }

    if let (Ok(lo), Ok(hi)) = (
        MidiSourceKind::nrpn(10, 20, false),
        MidiSourceKind::nrpn(10, 20, true),
    ) {
        assert!(lo.has_cross_resolution_collision(&hi));
        assert_eq!(hi.nrpn_index(), Some((10 << 7) | 20));
    } else {
        assert!(false, "合法 NRPN 源构造失败");
    }
}

#[test]
fn conflict_policy_overwrite_same_scope_vs_coexist_and_reject() {
    let mut table = make_table(ConflictPolicy::OverwriteSameScope);
    let key = cc7_key("usb-ctrl-a", 0, 7);

    let id1 = match table.register_binding(abs_req(
        key.clone(),
        BindingScope::Global,
        make_target(1, 0, "主音量"),
        TakeoverMode::Pickup,
        "全局音量",
    )) {
        Ok(o) => o.inserted_binding_id,
        Err(_) => return,
    };

    let r2 = table.register_binding(abs_req(
        key.clone(),
        BindingScope::FocusedTrack,
        make_target(2, 0, "焦点轨道音量"),
        TakeoverMode::Pickup,
        "焦点音量",
    ));
    assert!(
        matches!(r2, Ok(ref o) if o.replaced_binding_ids.is_empty() && o.coexisting_binding_ids == vec![id1])
    );

    let r3 = table.register_binding(abs_req(
        key.clone(),
        BindingScope::Global,
        make_target(3, 0, "新全局音量"),
        TakeoverMode::Pickup,
        "覆盖全局音量",
    ));
    assert!(matches!(r3, Ok(ref o) if o.replaced_binding_ids == vec![id1]));
    assert_eq!(table.binding_count(), 2);

    table.config.conflict_policy = ConflictPolicy::RejectOnConflict;
    let r4 = table.register_binding(abs_req(
        key,
        BindingScope::Global,
        make_target(4, 0, "冲突音量"),
        TakeoverMode::Pickup,
        "拒绝冲突",
    ));
    assert!(matches!(r4, Err(MidiLearnError::BindingConflict(_))));
}

#[test]
fn conflict_policy_fanout_and_steal_oldest_in_scope() {
    let mut table = make_table(ConflictPolicy::CoexistFanOut);
    table.config.max_fanout_per_source = 2;
    let key = cc7_key("usb-ctrl-a", 1, 74);

    let b1 = table.register_binding(abs_req(
        key.clone(),
        BindingScope::Global,
        make_target(10, 1, "滤波 A"),
        TakeoverMode::Immediate,
        "宏 1",
    ));
    let b2 = table.register_binding(abs_req(
        key.clone(),
        BindingScope::Global,
        make_target(11, 1, "滤波 B"),
        TakeoverMode::Immediate,
        "宏 2",
    ));
    assert!(b1.is_ok() && b2.is_ok());

    let b3_err = table.register_binding(abs_req(
        key.clone(),
        BindingScope::Global,
        make_target(12, 1, "滤波 C"),
        TakeoverMode::Immediate,
        "超限宏",
    ));
    assert!(matches!(
        b3_err,
        Err(MidiLearnError::FanoutLimitExceeded(2, 2))
    ));

    table.config.conflict_policy = ConflictPolicy::StealOldestInScope;
    let b3_ok = table.register_binding(abs_req(
        key,
        BindingScope::Global,
        make_target(12, 1, "滤波 C"),
        TakeoverMode::Immediate,
        "顶替最旧",
    ));
    if let (Ok(first), Ok(third)) = (b1, b3_ok) {
        assert_eq!(third.replaced_binding_ids, vec![first.inserted_binding_id]);
    } else {
        assert!(false, "顶替最旧策略注册失败");
    }
    assert_eq!(table.binding_count(), 2);
}

#[test]
fn scope_priority_highest_scope_wins_over_global() {
    let mut table = make_table(ConflictPolicy::OverwriteSameScope);
    let key = cc7_key("usb-ctrl-a", 0, 10);
    let global_target = make_target(100, 0, "全局声像");
    let focus_target = make_target(200, 0, "焦点轨道声像");
    let plugin_target = make_target(300, 0, "焦点插件声像");

    for (scope, target, label) in [
        (BindingScope::Global, global_target.clone(), "全局"),
        (BindingScope::FocusedTrack, focus_target.clone(), "焦点轨道"),
        (
            BindingScope::FocusedPluginParam {
                plugin_class_id: 77,
            },
            plugin_target.clone(),
            "焦点插件",
        ),
    ] {
        assert!(
            table
                .register_binding(abs_req(
                    key.clone(),
                    scope,
                    target,
                    TakeoverMode::Immediate,
                    label
                ))
                .is_ok()
        );
    }

    let msg = cc_msg("usb-ctrl-a", 0, 10, 64, 100);
    let ev1 = table.process_raw_message(msg.clone(), &ScopeFocusContext::default(), false, |_| 0.5);
    assert!(matches!(ev1, Ok(ref v) if v.len() == 1 && v[0].target == global_target));

    let focus_track = ScopeFocusContext {
        focused_track_id: Some(5),
        ..ScopeFocusContext::default()
    };
    let ev2 = table.process_raw_message(msg.clone(), &focus_track, false, |_| 0.5);
    assert!(matches!(ev2, Ok(ref v) if v.len() == 1 && v[0].target == focus_target));

    let focus_plugin = ScopeFocusContext {
        focused_track_id: Some(5),
        focused_plugin_class_id: Some(77),
        ..ScopeFocusContext::default()
    };
    let ev3 = table.process_raw_message(msg, &focus_plugin, false, |_| 0.5);
    assert!(matches!(ev3, Ok(ref v) if v.len() == 1 && v[0].target == plugin_target));
}

#[test]
fn relative_encoder_decoding_and_acceleration_modes() {
    let twos = RelativeEncoderConfig::standard(RelativeEncoderMode::TwosComplement);
    assert_eq!(twos.decode_signed_steps(1), Ok(1));
    assert_eq!(twos.decode_signed_steps(127), Ok(-1));
    assert_eq!(twos.decode_signed_steps(125), Ok(-3));
    assert_eq!(twos.decode_signed_steps(64), Ok(0));

    let sign64 = RelativeEncoderConfig::standard(RelativeEncoderMode::SignBit64);
    assert_eq!(sign64.decode_signed_steps(2), Ok(2));
    assert_eq!(sign64.decode_signed_steps(66), Ok(-2));

    let sign_inv = RelativeEncoderConfig::standard(RelativeEncoderMode::SignBitInverted);
    assert_eq!(sign_inv.decode_signed_steps(67), Ok(3));
    assert_eq!(sign_inv.decode_signed_steps(3), Ok(-3));

    let offset64 = RelativeEncoderConfig::standard(RelativeEncoderMode::BinaryOffset64);
    assert_eq!(offset64.decode_signed_steps(64), Ok(0));
    assert_eq!(offset64.decode_signed_steps(66), Ok(2));
    assert_eq!(offset64.decode_signed_steps(62), Ok(-2));

    let mut accel_cfg = RelativeEncoderConfig::standard(RelativeEncoderMode::TwosComplement);
    accel_cfg.base_step = 0.01;
    accel_cfg.acceleration = EncoderAccelerationCurve::Quadratic { gain: 1.0 };
    accel_cfg.fine_divisor = 4.0;
    if let (Ok(coarse), Ok(fine)) = (
        accel_cfg.compute_normalized_delta(3, false),
        accel_cfg.compute_normalized_delta(3, true),
    ) {
        assert!((coarse - 0.09).abs() < 1e-9);
        assert!((fine - 0.0225).abs() < 1e-9);
    } else {
        assert!(false, "加速曲线增量计算失败");
    }
}

#[test]
fn soft_takeover_pickup_and_external_detach() {
    let mut machine = match SoftTakeoverMachine::new(TakeoverConfig {
        mode: TakeoverMode::Pickup,
        pickup_tolerance: 0.02,
        detach_threshold: 0.05,
        scale_lock_epsilon: 0.01,
    }) {
        Ok(m) => m,
        Err(_) => return,
    };

    assert_eq!(machine.evaluate(0.10, 0.50).applied_value, None);
    assert_eq!(machine.evaluate(0.30, 0.50).applied_value, None);
    let e3 = machine.evaluate(0.55, 0.50);
    assert_eq!(e3.applied_value, Some(0.55));
    assert!(e3.engaged_this_step);
    assert_eq!(e3.state_after, TakeoverState::Latched);

    machine.notify_external_param_change(0.20);
    assert!(matches!(
        machine.state,
        TakeoverState::WaitingForPickup { .. }
    ));
    assert_eq!(machine.evaluate(0.60, 0.20).applied_value, None);
}

#[test]
fn soft_takeover_value_scaling_smooth_convergence_and_lock() {
    let mut machine = match SoftTakeoverMachine::new(TakeoverConfig {
        mode: TakeoverMode::ValueScaling,
        pickup_tolerance: 0.02,
        detach_threshold: 0.05,
        scale_lock_epsilon: 0.01,
    }) {
        Ok(m) => m,
        Err(_) => return,
    };

    let s1 = machine.evaluate(0.20, 0.60);
    assert_eq!(s1.applied_value, Some(0.60));
    assert!(matches!(s1.state_after, TakeoverState::Scaling { .. }));

    let s2 = machine.evaluate(0.50, 0.60);
    assert!(
        s2.applied_value
            .is_some_and(|val| (val - 0.75).abs() < 1e-6)
    );

    let s3 = machine.evaluate(1.0, 0.75);
    assert_eq!(s3.applied_value, Some(1.0));
    assert!(s3.engaged_this_step);
    assert_eq!(s3.state_after, TakeoverState::Latched);
}

#[test]
fn assembler_14bit_cc_nrpn_and_pitch_bend_pipeline() {
    let mut table = make_table(ConflictPolicy::OverwriteSameScope);
    let port_a = make_port("usb-ctrl-a");
    let target_14 = make_target(50, 1, "高精度推子");
    let target_nrpn = make_target(50, 2, "合成器波表位置");
    let target_pb = make_target(50, 3, "弯音调制");

    for (kind, target, label) in [
        (
            MidiSourceKind::ControlChange14Bit {
                msb_controller: 1,
                lsb_controller: 33,
            },
            target_14.clone(),
            "14位",
        ),
        (
            MidiSourceKind::Nrpn {
                parameter_msb: 2,
                parameter_lsb: 5,
                high_resolution: true,
            },
            target_nrpn.clone(),
            "NRPN",
        ),
        (MidiSourceKind::PitchBend, target_pb.clone(), "弯音"),
    ] {
        if let Ok(key) = MidiSourceKey::new(Some(port_a.clone()), MidiChannelFilter::Exact(0), kind)
        {
            assert!(
                table
                    .register_binding(abs_req(
                        key,
                        BindingScope::Global,
                        target,
                        TakeoverMode::Immediate,
                        label
                    ))
                    .is_ok()
            );
        } else {
            assert!(false, "源键构造失败");
        }
    }

    let focus = ScopeFocusContext::default();
    assert!(
        matches!(table.process_raw_message(cc_msg("usb-ctrl-a", 0, 1, 64, 1000), &focus, false, |_| 0.0), Ok(ref v) if v.is_empty())
    );
    let p2 =
        table.process_raw_message(cc_msg("usb-ctrl-a", 0, 33, 0, 1010), &focus, false, |_| 0.0);
    assert!(
        matches!(p2, Ok(ref ev) if ev.len() == 1 && ev[0].target == target_14 && ev[0].next_value.is_some_and(|v| (v - 8192.0 / 16383.0).abs() < 1e-6))
    );

    for (cc, val, ts) in [(99, 2, 2000), (98, 5, 2005), (6, 127, 2010)] {
        assert!(
            matches!(table.process_raw_message(cc_msg("usb-ctrl-a", 0, cc, val, ts), &focus, false, |_| 0.0), Ok(ref v) if v.is_empty())
        );
    }
    let nrpn_done = table.process_raw_message(
        cc_msg("usb-ctrl-a", 0, 38, 127, 2015),
        &focus,
        false,
        |_| 0.0,
    );
    assert!(
        matches!(nrpn_done, Ok(ref v) if v.len() == 1 && v[0].target == target_nrpn && v[0].next_value == Some(1.0))
    );

    let pb_done = table.process_raw_message(
        RawMidiMessage::PitchBend {
            port_id: port_a,
            channel: 0,
            lsb: 0,
            msb: 64,
            timestamp_ms: 2020,
        },
        &focus,
        false,
        |_| 0.0,
    );
    assert!(
        matches!(pb_done, Ok(ref ev) if ev.len() == 1 && ev[0].target == target_pb && ev[0].next_value.is_some_and(|v| (v - MidiMessageAssembler::pitch_bend_center_normalized()).abs() < 1e-9))
    );
}

#[test]
fn learn_session_relative_inference_and_port_lifecycle_audit() {
    let mut table = make_table(ConflictPolicy::OverwriteSameScope);
    let port_a = make_port("usb-ctrl-a");
    let port_b = make_port("usb-ctrl-b");
    let target = make_target(88, 4, "发送电平");

    assert!(
        table
            .learn_session
            .arm(target, BindingScope::FocusedTrack, Some(port_a.clone()), 3)
            .is_ok()
    );
    let focus = ScopeFocusContext {
        focused_track_id: Some(1),
        ..ScopeFocusContext::default()
    };
    for (val, ts) in [(1u8, 10u64), (127u8, 20u64), (2u8, 30u64)] {
        assert!(
            matches!(table.process_raw_message(cc_msg("usb-ctrl-a", 2, 16, val, ts), &focus, false, |_| 0.5), Ok(ref v) if v.is_empty())
        );
    }
    assert!(matches!(
        table.learn_session.state,
        MidiLearnSessionState::Captured {
            inferred_relative_mode: Some(RelativeEncoderMode::TwosComplement),
            ..
        }
    ));
    assert!(
        table
            .commit_learn_session(
                ControlInputMode::Relative(RelativeEncoderConfig::standard(
                    RelativeEncoderMode::TwosComplement
                )),
                ValueRangeMapping::default(),
                TakeoverConfig::default(),
                "学习编码器",
            )
            .is_ok()
    );

    assert!(table.set_port_online(&port_a, false).is_ok());
    assert_eq!(table.audit_health().offline_port_bindings, 1);
    assert_eq!(table.remap_port(&port_a, &port_b), Ok(1));
    assert_eq!(table.audit_health().offline_port_bindings, 0);
}

#[test]
fn unsupported_port_capability_and_chinese_error_messages() {
    let mut table = make_table(ConflictPolicy::OverwriteSameScope);
    let key_14 = match MidiSourceKey::new(
        Some(make_port("usb-ctrl-b")),
        MidiChannelFilter::Exact(0),
        MidiSourceKind::ControlChange14Bit {
            msb_controller: 2,
            lsb_controller: 34,
        },
    ) {
        Ok(k) => k,
        Err(_) => return,
    };
    let err = table.register_binding(abs_req(
        key_14,
        BindingScope::Global,
        make_target(1, 0, "不支持端口"),
        TakeoverMode::Pickup,
        "能力检查",
    ));
    assert!(matches!(
        err,
        Err(MidiLearnError::UnsupportedPortCapability(_, _))
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不支持能力") && msg.contains("14 位高精度 CC"));
    }
}
