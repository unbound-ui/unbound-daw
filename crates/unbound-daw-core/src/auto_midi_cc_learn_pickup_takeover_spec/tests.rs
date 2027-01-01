use super::*;

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| format!("操作失败：{}", err))
}

fn must_some<T>(opt: Option<T>, msg: &str) -> Result<T, String> {
    match opt {
        Some(v) => Ok(v),
        None => Err(msg.to_string()),
    }
}

fn assert_close(actual: f64, target: f64, eps: f64) -> Result<(), String> {
    if (actual - target).abs() <= eps {
        Ok(())
    } else {
        Err(format!(
            "浮点数值不匹配：实际 {}，目标 {}，容差 {}",
            actual, target, eps
        ))
    }
}

fn sample_target(index: u32, label: &str) -> Result<TargetParamId, String> {
    must_ok(TargetParamId::new(1, 0, index, label))
}

#[test]
fn test_channel_filter_and_controller_validation() -> Result<(), String> {
    let omni = ChannelFilter::Omni;
    assert!(omni.matches(1));
    assert!(omni.matches(16));
    assert!(!omni.matches(0));
    assert!(!omni.matches(17));

    let ch3 = must_ok(ChannelFilter::single(3))?;
    assert!(ch3.matches(3));
    assert!(!ch3.matches(4));

    assert_eq!(
        ChannelFilter::single(0),
        Err(MidiMappingError::InvalidChannel(0))
    );
    assert_eq!(
        ChannelFilter::single(17),
        Err(MidiMappingError::InvalidChannel(17))
    );

    let cc7 = must_ok(ControllerKind::cc_7bit(74))?;
    assert!(cc7.validate().is_ok());
    assert_eq!(
        ControllerKind::cc_7bit(128),
        Err(MidiMappingError::InvalidCcNumber(128))
    );

    let cc14 = must_ok(ControllerKind::cc_14bit(1))?;
    assert_eq!(
        cc14,
        ControllerKind::Cc14Bit {
            msb_cc: 1,
            lsb_cc: 33
        }
    );
    assert!(ControllerKind::cc_14bit(32).is_err());

    let bad_pair = ControllerKind::Cc14Bit {
        msb_cc: 1,
        lsb_cc: 34,
    };
    assert!(bad_pair.validate().is_err());

    let nrpn = must_ok(ControllerKind::nrpn_14bit(16383))?;
    assert!(nrpn.validate().is_ok());
    assert!(ControllerKind::nrpn_14bit(16384).is_err());

    let rel = must_ok(ControllerKind::relative_cc(16, RelativeEncoding::SignBit))?;
    assert!(rel.validate().is_ok());
    Ok(())
}

#[test]
fn test_relative_encodings_decode() -> Result<(), String> {
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(1))?,
        1
    );
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(5))?,
        5
    );
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(127))?,
        -1
    );
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(124))?,
        -4
    );
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(0))?,
        0
    );
    assert_eq!(
        must_ok(RelativeEncoding::TwosComplement.decode_delta(64))?,
        0
    );

    assert_eq!(must_ok(RelativeEncoding::SignBit.decode_delta(3))?, 3);
    assert_eq!(must_ok(RelativeEncoding::SignBit.decode_delta(67))?, -3);
    assert_eq!(must_ok(RelativeEncoding::SignBit.decode_delta(64))?, 0);

    assert_eq!(must_ok(RelativeEncoding::BinaryOffset.decode_delta(64))?, 0);
    assert_eq!(must_ok(RelativeEncoding::BinaryOffset.decode_delta(69))?, 5);
    assert_eq!(
        must_ok(RelativeEncoding::BinaryOffset.decode_delta(60))?,
        -4
    );

    assert!(RelativeEncoding::BinaryOffset.decode_delta(128).is_err());
    Ok(())
}

#[test]
fn test_cc14_and_nrpn_assemblers() -> Result<(), String> {
    let mut cc14 = Cc14BitAssembler::new();
    assert_eq!(must_ok(cc14.feed_cc(0, 1, 7, 64))?, None);
    let combined = must_some(must_ok(cc14.feed_cc(0, 1, 39, 32))?, "未产出 14 位值")?;
    assert_eq!(combined, (7, (64u16 << 7) | 32));
    cc14.clear();
    assert_eq!(must_ok(cc14.feed_cc(0, 1, 39, 32))?, None);

    let mut nrpn = NrpnAssembler::new();
    assert_eq!(must_ok(nrpn.feed_cc(2, 5, 99, 2, 100))?, None);
    assert_eq!(must_ok(nrpn.feed_cc(2, 5, 98, 10, 101))?, None);
    assert_eq!(must_ok(nrpn.feed_cc(2, 5, 6, 100, 102))?, None);
    let frame = must_some(must_ok(nrpn.feed_cc(2, 5, 38, 25, 103))?, "未产出 NRPN 帧")?;
    assert_eq!(
        frame,
        HardwareMidiEvent::NrpnFrame {
            port_id: 2,
            channel: 5,
            parameter: (2u16 << 7) | 10,
            value_14bit: (100u16 << 7) | 25,
            timestamp_ms: 103,
        }
    );
    Ok(())
}

#[test]
fn test_parameter_mapping_curves_and_quantization() -> Result<(), String> {
    let linear_spec = ParameterMapSpec {
        curve: CurveShape::Linear,
        invert: true,
        output_min: 0.2,
        output_max: 0.8,
        quantize_steps: None,
    };
    assert_close(must_ok(linear_spec.map_normalized(0.0))?, 0.8, 1e-9)?;
    assert_close(must_ok(linear_spec.map_normalized(1.0))?, 0.2, 1e-9)?;
    assert_close(must_ok(linear_spec.map_normalized(0.25))?, 0.65, 1e-9)?;
    assert_close(must_ok(linear_spec.inverse_normalized(0.65))?, 0.25, 1e-9)?;

    let log_spec = ParameterMapSpec {
        curve: CurveShape::Logarithmic { slope: 9.0 },
        invert: false,
        output_min: 0.0,
        output_max: 1.0,
        quantize_steps: None,
    };
    let mid = must_ok(log_spec.map_normalized(0.5))?;
    assert!(mid > 0.5 && mid < 1.0);
    let inv_mid = must_ok(log_spec.inverse_normalized(mid))?;
    assert_close(inv_mid, 0.5, 1e-9)?;

    let quant_spec = ParameterMapSpec {
        curve: CurveShape::Linear,
        invert: false,
        output_min: 0.0,
        output_max: 1.0,
        quantize_steps: Some(5),
    };
    assert_close(must_ok(quant_spec.map_normalized(0.11))?, 0.0, 1e-9)?;
    assert_close(must_ok(quant_spec.map_normalized(0.13))?, 0.25, 1e-9)?;
    assert_close(must_ok(quant_spec.map_normalized(0.62))?, 0.5, 1e-9)?;
    assert_close(must_ok(quant_spec.map_normalized(0.89))?, 1.0, 1e-9)?;

    let bad_range = ParameterMapSpec {
        output_min: 0.9,
        output_max: 0.1,
        ..ParameterMapSpec::default()
    };
    assert!(bad_range.validate().is_err());

    let bad_quant = ParameterMapSpec {
        quantize_steps: Some(1),
        ..ParameterMapSpec::default()
    };
    assert!(bad_quant.validate().is_err());

    let bad_log = ParameterMapSpec {
        curve: CurveShape::Logarithmic { slope: 0.0 },
        ..ParameterMapSpec::default()
    };
    assert!(bad_log.validate().is_err());
    Ok(())
}

#[test]
fn test_deadband_hysteresis_and_soft_unlock() -> Result<(), String> {
    let cfg = must_ok(DeadbandHysteresisConfig::new(0.05, 0.02, 0.08))?;
    let mut filter = must_ok(DeadbandFilter::new(cfg))?;
    must_ok(filter.reset(0.5))?;
    assert!(filter.is_locked());

    assert_eq!(
        must_ok(filter.evaluate(0.52))?,
        DeadbandDecision::Suppressed
    );
    assert_eq!(
        must_ok(filter.evaluate(0.49))?,
        DeadbandDecision::Suppressed
    );
    assert_eq!(filter.suppressed_count(), 2);

    let unlocked = must_ok(filter.evaluate(0.525))?;
    assert_eq!(
        unlocked,
        DeadbandDecision::Passed {
            value: 0.525,
            soft_unlocked: true,
        }
    );
    assert!(!filter.is_locked());
    assert_eq!(filter.soft_unlock_count(), 1);

    let follow = must_ok(filter.evaluate(0.56))?;
    assert_eq!(
        follow,
        DeadbandDecision::Passed {
            value: 0.56,
            soft_unlocked: false,
        }
    );

    let relocked = must_ok(filter.evaluate(0.57))?;
    assert_eq!(relocked, DeadbandDecision::Suppressed);
    assert!(filter.is_locked());

    assert!(DeadbandHysteresisConfig::new(0.03, 0.05, 0.0).is_err());
    assert!(DeadbandHysteresisConfig::new(0.6, 0.01, 0.0).is_err());
    Ok(())
}

#[test]
fn test_takeover_modes_pickup_scaling_immediate_relative() -> Result<(), String> {
    let mut imm = must_ok(TakeoverStateMachine::new(TakeoverMode::Immediate))?;
    assert_eq!(imm.mode(), TakeoverMode::Immediate);
    let r = must_ok(imm.apply_absolute(0.9, 0.2))?;
    assert_eq!(
        r,
        TakeoverStepOutcome::Updated {
            value: 0.9,
            phase: TakeoverPhase::Locked,
            just_locked: false,
        }
    );

    let mut pickup = must_ok(TakeoverStateMachine::new(TakeoverMode::Pickup {
        tolerance: 0.02,
    }))?;
    assert_eq!(pickup.phase(), TakeoverPhase::Disengaged);
    let step1 = must_ok(pickup.apply_absolute(0.1, 0.5))?;
    assert!(matches!(
        step1,
        TakeoverStepOutcome::Ignored {
            phase: TakeoverPhase::Approaching {
                side: ApproachSide::Below,
                ..
            }
        }
    ));
    let step2 = must_ok(pickup.apply_absolute(0.3, 0.5))?;
    assert!(matches!(step2, TakeoverStepOutcome::Ignored { .. }));
    let step3 = must_ok(pickup.apply_absolute(0.55, 0.5))?;
    assert_eq!(
        step3,
        TakeoverStepOutcome::Updated {
            value: 0.55,
            phase: TakeoverPhase::Locked,
            just_locked: true,
        }
    );
    must_ok(pickup.notify_host_changed(0.1))?;
    assert!(matches!(
        pickup.phase(),
        TakeoverPhase::Approaching {
            side: ApproachSide::Above,
            ..
        }
    ));

    let mut scaling = must_ok(TakeoverStateMachine::new(TakeoverMode::ValueScaling {
        convergence_epsilon: 0.01,
    }))?;
    let s0 = must_ok(scaling.apply_absolute(0.1, 0.7))?;
    assert!(matches!(
        s0,
        TakeoverStepOutcome::Ignored {
            phase: TakeoverPhase::Scaling { .. }
        }
    ));
    let s1 = must_ok(scaling.apply_absolute(0.55, 0.7))?;
    match s1 {
        TakeoverStepOutcome::Updated {
            value,
            phase: TakeoverPhase::Scaling { .. },
            just_locked: false,
        } => {
            assert!(value > 0.7 && value < 1.0);
            let s2 = must_ok(scaling.apply_absolute(1.0, value))?;
            assert_eq!(
                s2,
                TakeoverStepOutcome::Updated {
                    value: 1.0,
                    phase: TakeoverPhase::Locked,
                    just_locked: true,
                }
            );
        }
        other => return Err(format!("比例缩放结果不符合预期：{:?}", other)),
    }

    let mut rel = must_ok(TakeoverStateMachine::new(TakeoverMode::Relative {
        base_step: 0.01,
        acceleration: 0.5,
        max_step: 0.1,
    }))?;
    let r1 = must_ok(rel.apply_relative(1, 0.5, false, 0.0, 1.0))?;
    match r1 {
        TakeoverStepOutcome::Updated { value, .. } => assert_close(value, 0.51, 1e-9)?,
        _ => return Err("相对步进未更新".to_string()),
    }
    let r2 = must_ok(rel.apply_relative(4, 0.5, false, 0.0, 1.0))?;
    match r2 {
        TakeoverStepOutcome::Updated { value, .. } => assert_close(value, 0.6, 1e-9)?,
        _ => return Err("相对加速步进未更新".to_string()),
    }
    let r3 = must_ok(rel.apply_relative(2, 0.5, true, 0.2, 0.8))?;
    match r3 {
        TakeoverStepOutcome::Updated { value, .. } => assert!(value < 0.5 && value >= 0.2),
        _ => return Err("相对反相步进未更新".to_string()),
    }
    Ok(())
}

#[test]
fn test_conflict_policies_and_one_to_many_dispatch() -> Result<(), String> {
    let mut router = must_ok(AutomationControllerRouter::new(
        ConflictPolicy::AllowOneToMany,
        MidiLearnConfig::default(),
    ))?;
    assert_eq!(router.conflict_policy(), ConflictPolicy::AllowOneToMany);

    let source = must_ok(ControllerAddress::new(
        0,
        must_ok(ChannelFilter::single(1))?,
        must_ok(ControllerKind::cc_7bit(74))?,
    ))?;
    let t1 = sample_target(1, "滤波器截止频率")?;
    let t2 = sample_target(2, "滤波器共鸣")?;

    let b1 = ControllerBinding {
        id: 10,
        source,
        target: t1.clone(),
        map_spec: ParameterMapSpec::default(),
        takeover_mode: TakeoverMode::Immediate,
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    };
    let b2 = ControllerBinding {
        id: 11,
        source,
        target: t2.clone(),
        map_spec: ParameterMapSpec {
            invert: true,
            ..ParameterMapSpec::default()
        },
        takeover_mode: TakeoverMode::Immediate,
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    };
    assert!(
        must_ok(router.register_binding(b1))?
            .preempted_ids
            .is_empty()
    );
    assert!(
        must_ok(router.register_binding(b2))?
            .preempted_ids
            .is_empty()
    );
    assert_eq!(router.binding_count(), 2);

    let dispatches = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 74,
        value: 127,
        timestamp_ms: 10,
    }))?;
    assert_eq!(dispatches.len(), 2);
    assert_close(router.host_param_value(&t1), 1.0, 1e-9)?;
    assert_close(router.host_param_value(&t2), 0.0, 1e-9)?;

    router.set_conflict_policy(ConflictPolicy::RejectOnConflict);
    let b3 = ControllerBinding {
        id: 12,
        source: must_ok(ControllerAddress::new(
            0,
            ChannelFilter::Omni,
            must_ok(ControllerKind::cc_7bit(74))?,
        ))?,
        target: sample_target(3, "声像")?,
        map_spec: ParameterMapSpec::default(),
        takeover_mode: TakeoverMode::Immediate,
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    };
    assert!(matches!(
        router.register_binding(b3.clone()),
        Err(MidiMappingError::BindingConflict { .. })
    ));

    router.set_conflict_policy(ConflictPolicy::ExclusivePreempt);
    let outcome = must_ok(router.register_binding(b3))?;
    assert_eq!(outcome.preempted_ids, vec![10, 11]);
    assert_eq!(router.binding_count(), 1);

    must_ok(router.set_binding_enabled(12, false))?;
    let empty_dispatches = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 2,
        cc: 74,
        value: 64,
        timestamp_ms: 20,
    }))?;
    assert!(empty_dispatches.is_empty());

    let removed = must_ok(router.remove_binding(12))?;
    assert_eq!(removed.id, 12);
    assert!(matches!(
        router.remove_binding(999),
        Err(MidiMappingError::BindingNotFound(999))
    ));
    Ok(())
}

#[test]
fn test_midi_learn_auto_detection_all_formats() -> Result<(), String> {
    let cfg = MidiLearnConfig {
        timeout_ms: 5_000,
        jitter_min_delta: 3,
        min_samples_to_confirm: 3,
        high_res_pair_window_ms: 50,
        nrpn_confirm_frames: 1,
    };
    let mut learn = must_ok(MidiLearnStateMachine::new(cfg))?;
    let target = sample_target(10, "主推子音量")?;

    must_ok(learn.arm(target.clone(), 1_000, None))?;
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 2,
            cc: 74,
            value: 40,
            timestamp_ms: 1_010,
        }))?,
        None
    );
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 2,
            cc: 74,
            value: 41,
            timestamp_ms: 1_020,
        }))?,
        None
    );
    assert_eq!(learn.jitter_filtered_count(), 1);
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 2,
            cc: 74,
            value: 50,
            timestamp_ms: 1_030,
        }))?,
        None
    );
    let cap7 = must_some(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 2,
            cc: 74,
            value: 62,
            timestamp_ms: 1_040,
        }))?,
        "应捕获 7 位控制器",
    )?;
    assert_eq!(cap7.detected_source.kind, ControllerKind::Cc7Bit { cc: 74 });

    must_ok(learn.arm(target.clone(), 2_000, None))?;
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 1,
            cc: 7,
            value: 50,
            timestamp_ms: 2_010,
        }))?,
        None
    );
    let cap14 = must_some(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 1,
            channel: 1,
            cc: 39,
            value: 88,
            timestamp_ms: 2_025,
        }))?,
        "应捕获 14 位高精度控制器",
    )?;
    assert_eq!(
        cap14.detected_source.kind,
        ControllerKind::Cc14Bit {
            msb_cc: 7,
            lsb_cc: 39
        }
    );

    must_ok(learn.arm(target.clone(), 3_000, None))?;
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 4,
            cc: 99,
            value: 1,
            timestamp_ms: 3_010,
        }))?,
        None
    );
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 4,
            cc: 98,
            value: 20,
            timestamp_ms: 3_011,
        }))?,
        None
    );
    assert_eq!(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 4,
            cc: 6,
            value: 64,
            timestamp_ms: 3_012,
        }))?,
        None
    );
    let cap_nrpn = must_some(
        must_ok(learn.feed_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 4,
            cc: 38,
            value: 0,
            timestamp_ms: 3_013,
        }))?,
        "应捕获 NRPN 控制器",
    )?;
    assert_eq!(
        cap_nrpn.detected_source.kind,
        ControllerKind::Nrpn14Bit {
            parameter: (1u16 << 7) | 20
        }
    );

    let relative_cases = [
        ([1u8, 127, 2], RelativeEncoding::TwosComplement),
        ([1u8, 65, 2], RelativeEncoding::SignBit),
        ([65u8, 63, 66], RelativeEncoding::BinaryOffset),
    ];
    for (idx, (samples, want_enc)) in relative_cases.iter().enumerate() {
        let base_ts = 4_000 + (idx as u64) * 1_000;
        must_ok(learn.arm(target.clone(), base_ts, None))?;
        let mut captured = None;
        for (s_idx, &val) in samples.iter().enumerate() {
            captured = must_ok(learn.feed_event(HardwareMidiEvent::Cc {
                port_id: 0,
                channel: 1,
                cc: 21,
                value: val,
                timestamp_ms: base_ts + (s_idx as u64) * 10,
            }))?;
        }
        let cap_rel = must_some(captured, "应捕获相对编码器")?;
        assert_eq!(
            cap_rel.detected_source.kind,
            ControllerKind::RelativeCc {
                cc: 21,
                encoding: *want_enc
            }
        );
    }

    must_ok(learn.arm(target, 10_000, Some(ChannelFilter::Single(9))))?;
    assert!(learn.poll_timeout(15_000));
    assert!(matches!(learn.state(), MidiLearnState::TimedOut { .. }));
    assert_eq!(learn.timeout_count(), 1);
    assert_eq!(learn.capture_count(), 6);
    Ok(())
}

#[test]
fn test_router_end_to_end_learn_commit_pickup_and_diagnostics() -> Result<(), String> {
    let mut router = must_ok(AutomationControllerRouter::new(
        ConflictPolicy::ExclusivePreempt,
        MidiLearnConfig {
            timeout_ms: 10_000,
            jitter_min_delta: 2,
            min_samples_to_confirm: 2,
            high_res_pair_window_ms: 60,
            nrpn_confirm_frames: 1,
        },
    ))?;
    let target = sample_target(7, "混响干湿比")?;
    must_ok(router.set_host_param_value(&target, 0.5))?;

    must_ok(router.arm_learn(target.clone(), 100, Some(ChannelFilter::Omni)))?;
    assert!(
        must_ok(router.process_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 3,
            cc: 10,
            value: 10,
            timestamp_ms: 110,
        }))?
        .is_empty()
    );
    assert!(
        must_ok(router.process_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 3,
            cc: 10,
            value: 20,
            timestamp_ms: 120,
        }))?
        .is_empty()
    );
    assert!(matches!(router.learn_state(), MidiLearnState::Captured(_)));

    let reg = must_ok(router.commit_learned_binding(
        ParameterMapSpec::default(),
        TakeoverMode::Pickup { tolerance: 0.02 },
        must_ok(DeadbandHysteresisConfig::new(0.03, 0.01, 0.05))?,
    ))?;
    assert_eq!(reg.binding_id, 1);
    assert_eq!(router.bindings_for_target(&target).len(), 1);
    assert!(!router.poll_learn_timeout(500));

    let d1 = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 8,
        cc: 10,
        value: 20,
        timestamp_ms: 200,
    }))?;
    assert!(d1.is_empty());

    let d2 = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 8,
        cc: 10,
        value: 64,
        timestamp_ms: 210,
    }))?;
    assert_eq!(d2.len(), 1);
    assert!(d2[0].just_locked);
    assert_eq!(d2[0].takeover_phase, TakeoverPhase::Locked);

    let d3 = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 8,
        cc: 10,
        value: 65,
        timestamp_ms: 220,
    }))?;
    assert!(d3.is_empty());

    let diag = router.diagnostics();
    assert_eq!(diag.total_events_processed, 5);
    assert_eq!(diag.total_dispatches, 1);
    assert_eq!(diag.pickup_ignored_count, 1);
    assert_eq!(diag.deadband_suppressed_count, 1);
    assert_eq!(diag.learn_captures, 1);
    assert_eq!(diag.binding_snapshots.len(), 1);
    assert_eq!(diag.binding_snapshots[0].binding_id, 1);
    assert!(diag.binding_snapshots[0].last_hardware_value.is_some());

    router.cancel_learn();
    assert_eq!(router.learn_state(), &MidiLearnState::Idle);
    Ok(())
}

#[test]
fn test_router_14bit_nrpn_and_relative_dispatch() -> Result<(), String> {
    let mut router = must_ok(AutomationControllerRouter::new(
        ConflictPolicy::AllowOneToMany,
        MidiLearnConfig::default(),
    ))?;

    let t_cc14 = sample_target(20, "高精度滤波")?;
    let t_nrpn = sample_target(21, "合成器波形位置")?;
    let t_rel = sample_target(22, "精细音高微调")?;

    must_ok(router.register_binding(ControllerBinding {
        id: 1,
        source: must_ok(ControllerAddress::new(
            0,
            ChannelFilter::Single(1),
            must_ok(ControllerKind::cc_14bit(1))?,
        ))?,
        target: t_cc14.clone(),
        map_spec: ParameterMapSpec::default(),
        takeover_mode: TakeoverMode::Immediate,
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    }))?;
    must_ok(router.register_binding(ControllerBinding {
        id: 2,
        source: must_ok(ControllerAddress::new(
            0,
            ChannelFilter::Single(1),
            must_ok(ControllerKind::nrpn_14bit(300))?,
        ))?,
        target: t_nrpn.clone(),
        map_spec: ParameterMapSpec::default(),
        takeover_mode: TakeoverMode::Immediate,
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    }))?;
    must_ok(router.register_binding(ControllerBinding {
        id: 3,
        source: must_ok(ControllerAddress::new(
            0,
            ChannelFilter::Single(1),
            must_ok(ControllerKind::relative_cc(
                16,
                RelativeEncoding::TwosComplement,
            ))?,
        ))?,
        target: t_rel.clone(),
        map_spec: ParameterMapSpec::default(),
        takeover_mode: TakeoverMode::Relative {
            base_step: 0.02,
            acceleration: 0.5,
            max_step: 0.2,
        },
        deadband: DeadbandHysteresisConfig::default(),
        enabled: true,
    }))?;
    must_ok(router.set_host_param_value(&t_rel, 0.5))?;

    assert!(
        must_ok(router.process_event(HardwareMidiEvent::Cc {
            port_id: 0,
            channel: 1,
            cc: 1,
            value: 127,
            timestamp_ms: 1,
        }))?
        .is_empty()
    );
    let out14 = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 33,
        value: 127,
        timestamp_ms: 2,
    }))?;
    assert_eq!(out14.len(), 1);
    assert_close(router.host_param_value(&t_cc14), 1.0, 1e-9)?;

    let p_msb = (300u16 >> 7) as u8;
    let p_lsb = (300u16 & 0x7F) as u8;
    let _ = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 99,
        value: p_msb,
        timestamp_ms: 10,
    }))?;
    let _ = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 98,
        value: p_lsb,
        timestamp_ms: 11,
    }))?;
    let _ = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 6,
        value: 64,
        timestamp_ms: 12,
    }))?;
    let out_nrpn = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 38,
        value: 0,
        timestamp_ms: 13,
    }))?;
    assert_eq!(out_nrpn.len(), 1);
    assert_close(router.host_param_value(&t_nrpn), 8192.0 / 16383.0, 1e-6)?;

    let out_rel = must_ok(router.process_event(HardwareMidiEvent::Cc {
        port_id: 0,
        channel: 1,
        cc: 16,
        value: 127,
        timestamp_ms: 20,
    }))?;
    assert_eq!(out_rel.len(), 1);
    assert_close(router.host_param_value(&t_rel), 0.48, 1e-9)?;
    Ok(())
}

#[test]
fn test_all_error_messages_are_chinese() -> Result<(), String> {
    let errors = [
        MidiMappingError::InvalidChannel(0),
        MidiMappingError::InvalidCcNumber(200),
        MidiMappingError::InvalidHighResCcPair { msb: 1, lsb: 2 },
        MidiMappingError::InvalidNrpnParameter(20000),
        MidiMappingError::InvalidRawValue {
            value: 200,
            max: 127,
        },
        MidiMappingError::InvalidNormalizedValue(1.5),
        MidiMappingError::InvalidOutputRange { min: 0.8, max: 0.2 },
        MidiMappingError::InvalidLogSlope(-1.0),
        MidiMappingError::InvalidQuantizeSteps(1),
        MidiMappingError::InvalidDeadband {
            deadband: 0.1,
            hysteresis: 0.2,
        },
        MidiMappingError::InvalidSoftUnlockDelta(-0.1),
        MidiMappingError::InvalidTakeoverTolerance(0.9),
        MidiMappingError::InvalidRelativeStep {
            base_step: 0.0,
            acceleration: -1.0,
            max_step: 2.0,
        },
        MidiMappingError::InvalidLearnConfig("参数非法".to_string()),
        MidiMappingError::BindingNotFound(42),
        MidiMappingError::DuplicateBindingId(7),
        MidiMappingError::BindingConflict {
            existing_ids: vec![1, 2],
        },
        MidiMappingError::LearnNotArmed,
        MidiMappingError::LearnNoCaptureReady,
        MidiMappingError::EmptyTargetLabel,
    ];
    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
