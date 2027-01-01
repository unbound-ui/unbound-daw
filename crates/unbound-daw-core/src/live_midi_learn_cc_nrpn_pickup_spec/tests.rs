use std::collections::{BTreeMap, BTreeSet};

use super::{
    ActiveRuntimeContext, ConflictKind, ControlResolution, MappingScope, MidiCcMessage,
    MidiControlAddress, MidiControlKind, MidiControlParser, MidiLearnRegistry, MidiLearnSession,
    MidiLearnSpecError, MidiMappingEntry, MidiParseOutcome, NrpnParserConfig, ParameterRange,
    PickupMode, ResponseCurve, TakeoverEngine, audit_mapping_coverage, build_feedback_plan,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn sample_entry(
    mapping_id: u64,
    channel: u8,
    kind: MidiControlKind,
    target_param_id: &str,
    scope: MappingScope,
    priority: u16,
    pickup_mode: PickupMode,
) -> MidiMappingEntry {
    MidiMappingEntry {
        mapping_id,
        address: MidiControlAddress { channel, kind },
        target_param_id: target_param_id.to_string(),
        scope,
        priority,
        pickup_mode,
        hysteresis_deadzone: 0.02,
        range: ParameterRange::unit_linear(),
        feedback_enabled: true,
    }
}

#[test]
fn parses_7bit_cc_and_validates_bounds() {
    let mut parser = match MidiControlParser::new(NrpnParserConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化解析器失败: {}", err);
            return;
        }
    };

    let res = parser.feed(MidiCcMessage {
        channel: 2,
        controller: 74,
        value: 64,
        timestamp_ms: 100,
    });
    match res {
        Ok(MidiParseOutcome::Emitted(ev)) => {
            assert_eq!(ev.address.channel, 2);
            assert_eq!(ev.address.kind, MidiControlKind::Cc7Bit { controller: 74 });
            assert_eq!(ev.raw_value, 64);
            assert_eq!(ev.max_raw, 127);
            assert_eq!(ev.resolution, ControlResolution::Bit7);
            assert!(approx_eq(ev.normalized, 64.0 / 127.0, 1e-6));
        }
        other => assert!(false, "未得到 7-bit CC 解析事件: {:?}", other),
    }

    let bad_ch = parser.feed(MidiCcMessage {
        channel: 16,
        controller: 1,
        value: 10,
        timestamp_ms: 110,
    });
    assert_eq!(bad_ch, Err(MidiLearnSpecError::InvalidChannel(16)));
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("无效的 MIDI 通道号"));
    }

    let bad_val = parser.feed(MidiCcMessage {
        channel: 0,
        controller: 1,
        value: 128,
        timestamp_ms: 120,
    });
    assert_eq!(bad_val, Err(MidiLearnSpecError::InvalidDataByte(128)));
}

#[test]
fn parses_14bit_cc_pair_and_respects_timeout() {
    let mut cc14_msb_set = BTreeSet::new();
    cc14_msb_set.insert(1);
    let cfg = NrpnParserConfig {
        cc14_msb_set,
        partial_timeout_ms: 200,
        emit_on_msb_only: false,
        require_rpn_null_reset: true,
    };
    let mut parser = match MidiControlParser::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化解析器失败: {}", err);
            return;
        }
    };

    let msb_out = parser.feed(MidiCcMessage {
        channel: 0,
        controller: 1,
        value: 64,
        timestamp_ms: 1000,
    });
    assert_eq!(msb_out, Ok(MidiParseOutcome::Pending));

    let lsb_out = parser.feed(MidiCcMessage {
        channel: 0,
        controller: 33,
        value: 32,
        timestamp_ms: 1050,
    });
    match lsb_out {
        Ok(MidiParseOutcome::Emitted(ev)) => {
            assert_eq!(
                ev.address.kind,
                MidiControlKind::Cc14Bit {
                    msb_cc: 1,
                    lsb_cc: 33
                }
            );
            assert_eq!(ev.raw_value, (64u16 << 7) | 32u16);
            assert_eq!(ev.resolution, ControlResolution::Bit14);
            assert!(approx_eq(ev.normalized, 8224.0 / 16383.0, 1e-6));
        }
        other => assert!(false, "未得到 14-bit CC 事件: {:?}", other),
    }

    let stale_lsb = parser.feed(MidiCcMessage {
        channel: 0,
        controller: 33,
        value: 10,
        timestamp_ms: 1500,
    });
    assert_eq!(stale_lsb, Ok(MidiParseOutcome::Pending));
}

#[test]
fn parses_nrpn_full_sequence_and_rpn_null_reset_audit() {
    let mut parser = match MidiControlParser::new(NrpnParserConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化解析器失败: {}", err);
            return;
        }
    };

    let stray = parser.feed(MidiCcMessage {
        channel: 3,
        controller: 6,
        value: 50,
        timestamp_ms: 10,
    });
    assert_eq!(
        stray,
        Ok(MidiParseOutcome::IgnoredStrayDataEntry {
            channel: 3,
            controller: 6,
            value: 50,
        })
    );

    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 3,
            controller: 99,
            value: 2,
            timestamp_ms: 20,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 3,
            controller: 98,
            value: 5,
            timestamp_ms: 25,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 3,
            controller: 6,
            value: 100,
            timestamp_ms: 30,
        }),
        Ok(MidiParseOutcome::Pending)
    );

    let emitted = parser.feed(MidiCcMessage {
        channel: 3,
        controller: 38,
        value: 27,
        timestamp_ms: 35,
    });
    match emitted {
        Ok(MidiParseOutcome::Emitted(ev)) => {
            assert_eq!(
                ev.address.kind,
                MidiControlKind::Nrpn {
                    parameter: (2u16 << 7) | 5u16
                }
            );
            assert_eq!(ev.raw_value, (100u16 << 7) | 27u16);
            assert_eq!(ev.resolution, ControlResolution::Bit14);
        }
        other => assert!(false, "未得到 NRPN 14-bit 事件: {:?}", other),
    }

    assert_eq!(parser.is_rpn_null_compliant(3), Ok(false));

    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 3,
            controller: 101,
            value: 127,
            timestamp_ms: 40,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 3,
            controller: 100,
            value: 127,
            timestamp_ms: 45,
        }),
        Ok(MidiParseOutcome::RpnNullReset {
            channel: 3,
            timestamp_ms: 45,
        })
    );
    assert_eq!(parser.is_rpn_null_compliant(3), Ok(true));

    let after_reset_stray = parser.feed(MidiCcMessage {
        channel: 3,
        controller: 6,
        value: 12,
        timestamp_ms: 50,
    });
    assert_eq!(
        after_reset_stray,
        Ok(MidiParseOutcome::IgnoredStrayDataEntry {
            channel: 3,
            controller: 6,
            value: 12,
        })
    );

    if let Ok(audit) = parser.audit_rpn_null_state(3) {
        assert!(!audit.has_open_nrpn);
        assert_eq!(audit.rpn_null_reset_count, 1);
        assert_eq!(audit.stray_data_entry_count, 2);
        assert_eq!(audit.last_rpn_null_ms, Some(45));
    } else {
        assert!(false, "RPN Null 审计状态查询失败");
    }
}

#[test]
fn detects_scope_priority_shadowing_and_cc14_overlap_conflicts() {
    let mut reg = MidiLearnRegistry::new();
    let cc7 = MidiControlKind::Cc7Bit { controller: 7 };

    assert!(
        reg.register(sample_entry(
            10,
            0,
            cc7,
            "master.volume",
            MappingScope::Global,
            10,
            PickupMode::Pickup,
        ))
        .is_ok()
    );
    assert!(
        reg.register(sample_entry(
            11,
            0,
            cc7,
            "track1.volume",
            MappingScope::Track { track_id: 1 },
            5,
            PickupMode::Pickup,
        ))
        .is_ok()
    );
    assert!(
        reg.register(sample_entry(
            12,
            0,
            cc7,
            "focus.cutoff",
            MappingScope::Focus { device_id: 99 },
            1,
            PickupMode::ValueScaling,
        ))
        .is_ok()
    );
    assert!(
        reg.register(sample_entry(
            13,
            0,
            cc7,
            "master.volume.dup",
            MappingScope::Global,
            20,
            PickupMode::Jump,
        ))
        .is_ok()
    );

    assert!(
        reg.register(sample_entry(
            20,
            1,
            MidiControlKind::Cc14Bit {
                msb_cc: 1,
                lsb_cc: 33,
            },
            "synth.modwheel",
            MappingScope::Global,
            10,
            PickupMode::Pickup,
        ))
        .is_ok()
    );
    assert!(
        reg.register(sample_entry(
            21,
            1,
            MidiControlKind::Cc7Bit { controller: 33 },
            "synth.lsb_clash",
            MappingScope::Global,
            10,
            PickupMode::Jump,
        ))
        .is_ok()
    );

    let addr = MidiControlAddress {
        channel: 0,
        kind: cc7,
    };

    let ctx_global = ActiveRuntimeContext::default();
    assert_eq!(
        reg.resolve_active(addr, &ctx_global).map(|e| e.mapping_id),
        Some(13)
    );

    let ctx_track = ActiveRuntimeContext {
        active_track_id: Some(1),
        focused_device_id: None,
    };
    assert_eq!(
        reg.resolve_active(addr, &ctx_track).map(|e| e.mapping_id),
        Some(11)
    );

    let ctx_focus = ActiveRuntimeContext {
        active_track_id: Some(1),
        focused_device_id: Some(99),
    };
    assert_eq!(
        reg.resolve_active(addr, &ctx_focus).map(|e| e.mapping_id),
        Some(12)
    );

    let report = reg.detect_conflicts();
    assert_eq!(report.hard_conflict_count, 2);
    assert_eq!(report.shadow_conflict_count, 1);
    assert!(report.conflicts.iter().any(|c| c.conflict_kind
        == ConflictKind::DuplicateExactAddressAndScope
        && c.winner_mapping_id == 13
        && c.loser_mapping_ids == vec![10]));
    assert!(report.conflicts.iter().any(|c| c.conflict_kind
        == ConflictKind::ShadowedByHigherScope
        && c.winner_mapping_id == 12));
    assert!(
        report
            .conflicts
            .iter()
            .any(|c| c.conflict_kind == ConflictKind::Cc14BitOverlapWith7Bit
                && c.winner_mapping_id == 20
                && c.loser_mapping_ids == vec![21])
    );
}

#[test]
fn takeover_modes_jump_pickup_and_value_scaling_behave_deterministically() {
    let mut engine = TakeoverEngine::new();

    let jump_entry = sample_entry(
        1,
        0,
        MidiControlKind::Cc7Bit { controller: 10 },
        "pan",
        MappingScope::Global,
        10,
        PickupMode::Jump,
    );
    let d_jump = engine.process_hardware_input(&jump_entry, 0.8, 0.2);
    match d_jump {
        Ok(d) => {
            assert!(d.applied);
            assert!(d.caught);
            assert!(approx_eq(d.output_normalized, 0.8, 1e-6));
        }
        Err(err) => assert!(false, "Jump 接管失败: {}", err),
    }

    let pickup_entry = sample_entry(
        2,
        0,
        MidiControlKind::Cc7Bit { controller: 11 },
        "cutoff",
        MappingScope::Global,
        10,
        PickupMode::Pickup,
    );
    let p1 = engine.process_hardware_input(&pickup_entry, 0.1, 0.5);
    match p1 {
        Ok(d) => {
            assert!(!d.applied);
            assert!(!d.caught);
            assert!(approx_eq(d.output_normalized, 0.5, 1e-6));
        }
        Err(err) => assert!(false, "Pickup 初次输入失败: {}", err),
    }
    let p2 = engine.process_hardware_input(&pickup_entry, 0.49, 0.5);
    match p2 {
        Ok(d) => {
            assert!(d.applied);
            assert!(d.caught);
            assert!(approx_eq(d.output_normalized, 0.49, 1e-6));
        }
        Err(err) => assert!(false, "Pickup 进入死区接管失败: {}", err),
    }
    assert!(engine.notify_software_change(2, 0.9).is_ok());
    if let Some(st) = engine.state(2) {
        assert!(!st.caught);
    } else {
        assert!(false, "应存在接管状态");
    }

    let scale_entry = sample_entry(
        3,
        0,
        MidiControlKind::Cc7Bit { controller: 12 },
        "resonance",
        MappingScope::Global,
        10,
        PickupMode::ValueScaling,
    );
    let s1 = engine.process_hardware_input(&scale_entry, 0.2, 0.6);
    match s1 {
        Ok(d) => {
            assert!(!d.applied);
            assert!(!d.caught);
            assert!(approx_eq(d.output_normalized, 0.6, 1e-6));
        }
        Err(err) => assert!(false, "ValueScaling 初始输入失败: {}", err),
    }
    let s2 = engine.process_hardware_input(&scale_entry, 0.6, 0.6);
    match s2 {
        Ok(d) => {
            assert!(d.applied);
            assert!(d.caught);
            assert!(approx_eq(d.output_normalized, 0.6, 1e-6));
        }
        Err(err) => assert!(false, "ValueScaling 缩放收敛失败: {}", err),
    }

    let scale_entry_2 = sample_entry(
        4,
        0,
        MidiControlKind::Cc7Bit { controller: 13 },
        "drive",
        MappingScope::Global,
        10,
        PickupMode::ValueScaling,
    );
    assert!(
        engine
            .process_hardware_input(&scale_entry_2, 0.0, 0.5)
            .is_ok()
    );
    let s3 = engine.process_hardware_input(&scale_entry_2, 0.25, 0.5);
    match s3 {
        Ok(d) => {
            assert!(d.applied);
            assert!(!d.caught);
            assert!(approx_eq(d.output_normalized, 0.625, 1e-6));
        }
        Err(err) => assert!(false, "ValueScaling 中间平滑缩放失败: {}", err),
    }
}

#[test]
fn builds_deterministic_feedback_plan_and_coverage_audit() {
    let mut reg = MidiLearnRegistry::new();
    let mut nrpn_entry = sample_entry(
        101,
        2,
        MidiControlKind::Nrpn { parameter: 300 },
        "filter.freq",
        MappingScope::Global,
        10,
        PickupMode::Pickup,
    );
    nrpn_entry.range = ParameterRange {
        min_value: 20.0,
        max_value: 20000.0,
        curve: ResponseCurve::Linear,
        inverted: false,
    };

    let cc14_entry = sample_entry(
        100,
        0,
        MidiControlKind::Cc14Bit {
            msb_cc: 1,
            lsb_cc: 33,
        },
        "amp.gain",
        MappingScope::Global,
        10,
        PickupMode::ValueScaling,
    );

    let mut disabled_entry = sample_entry(
        102,
        0,
        MidiControlKind::Cc7Bit { controller: 74 },
        "fx.mix",
        MappingScope::Global,
        10,
        PickupMode::Jump,
    );
    disabled_entry.feedback_enabled = false;

    assert!(reg.register(nrpn_entry).is_ok());
    assert!(reg.register(cc14_entry).is_ok());
    assert!(reg.register(disabled_entry).is_ok());

    let mut sw = BTreeMap::new();
    sw.insert("amp.gain".to_string(), 0.5);
    sw.insert("filter.freq".to_string(), 10010.0);
    sw.insert("fx.mix".to_string(), 0.75);

    let mut last_sent = BTreeMap::new();
    let ctx = ActiveRuntimeContext::default();

    let plan1 = match build_feedback_plan(&reg, &ctx, &sw, &mut last_sent, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成反馈计划失败: {}", err);
            return;
        }
    };
    assert_eq!(plan1.skipped_disabled, 1);
    assert_eq!(plan1.skipped_unchanged, 0);
    assert!(plan1.rpn_null_appended);
    assert_eq!(plan1.frames.len(), 8);
    assert_eq!(plan1.frames[0].channel, 0);
    assert_eq!(plan1.frames[0].controller, 1);
    assert_eq!(plan1.frames[1].controller, 33);
    assert_eq!(plan1.frames[2].channel, 2);
    assert_eq!(plan1.frames[2].controller, 99);
    assert_eq!(plan1.frames[3].controller, 98);
    assert_eq!(plan1.frames[4].controller, 6);
    assert_eq!(plan1.frames[5].controller, 38);
    assert_eq!(plan1.frames[6].controller, 101);
    assert_eq!(plan1.frames[6].value, 127);
    assert_eq!(plan1.frames[7].controller, 100);
    assert_eq!(plan1.frames[7].value, 127);

    let plan2 = match build_feedback_plan(&reg, &ctx, &sw, &mut last_sent, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "二次生成反馈计划失败: {}", err);
            return;
        }
    };
    assert!(plan2.frames.is_empty());
    assert_eq!(plan2.skipped_unchanged, 2);

    let mut catalog = BTreeSet::new();
    catalog.insert("amp.gain".to_string());
    catalog.insert("filter.freq".to_string());
    catalog.insert("fx.mix".to_string());
    catalog.insert("reverb.decay".to_string());

    let audit = match audit_mapping_coverage(&reg, &catalog, 0.75) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "覆盖率审计失败: {}", err);
            return;
        }
    };
    assert_eq!(audit.total_catalog_params, 4);
    assert_eq!(audit.mapped_catalog_params, 3);
    assert_eq!(audit.unmapped_params, vec!["reverb.decay".to_string()]);
    assert!(audit.orphan_mapping_ids.is_empty());
    assert!(approx_eq(audit.coverage_ratio, 0.75, 1e-6));
    assert_eq!(audit.feedback_enabled_count, 2);
    assert_eq!(audit.hard_conflict_count, 0);
    assert!(audit.audit_passed);
}

#[test]
fn midi_learn_session_captures_event_and_resets_to_idle() {
    let mut session = MidiLearnSession::new();
    let mut parser = match MidiControlParser::new(NrpnParserConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化解析器失败: {}", err);
            return;
        }
    };

    let ev = match parser.feed(MidiCcMessage {
        channel: 4,
        controller: 21,
        value: 90,
        timestamp_ms: 500,
    }) {
        Ok(MidiParseOutcome::Emitted(e)) => e,
        other => {
            assert!(false, "未捕获 CC 事件: {:?}", other);
            return;
        }
    };

    assert_eq!(
        session.capture_event(&ev),
        Err(MidiLearnSpecError::LearnSessionNotArmed)
    );

    assert!(
        session
            .arm(
                77,
                "send.delay".to_string(),
                MappingScope::Track { track_id: 5 },
                50,
                PickupMode::Pickup,
                0.03,
                ParameterRange {
                    min_value: 0.0,
                    max_value: 100.0,
                    curve: ResponseCurve::Stepped { steps: 11 },
                    inverted: false,
                },
                true,
            )
            .is_ok()
    );

    let captured = match session.capture_event(&ev) {
        Ok(entry) => entry,
        Err(err) => {
            assert!(false, "捕获 Learn 映射失败: {}", err);
            return;
        }
    };
    assert_eq!(captured.mapping_id, 77);
    assert_eq!(captured.target_param_id, "send.delay");
    assert_eq!(captured.address.channel, 4);
    assert!(approx_eq(captured.range.apply(0.49), 50.0, 1e-6));
    assert_eq!(
        session.capture_event(&ev),
        Err(MidiLearnSpecError::LearnSessionNotArmed)
    );
}

#[test]
fn nrpn_null_via_cc99_cc98_and_emit_on_msb_only() {
    let mut cc14_msb_set = BTreeSet::new();
    cc14_msb_set.insert(2);
    let cfg = NrpnParserConfig {
        cc14_msb_set,
        partial_timeout_ms: 300,
        emit_on_msb_only: true,
        require_rpn_null_reset: true,
    };
    let mut parser = match MidiControlParser::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化解析器失败: {}", err);
            return;
        }
    };

    match parser.feed(MidiCcMessage {
        channel: 1,
        controller: 2,
        value: 32,
        timestamp_ms: 100,
    }) {
        Ok(MidiParseOutcome::Emitted(ev)) => {
            assert_eq!(ev.raw_value, 32u16 << 7);
            assert_eq!(ev.resolution, ControlResolution::Bit14);
        }
        other => assert!(false, "MSB 立即发射模式失败: {:?}", other),
    }

    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 1,
            controller: 99,
            value: 1,
            timestamp_ms: 110,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 1,
            controller: 98,
            value: 2,
            timestamp_ms: 115,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    match parser.feed(MidiCcMessage {
        channel: 1,
        controller: 6,
        value: 64,
        timestamp_ms: 120,
    }) {
        Ok(MidiParseOutcome::Emitted(ev)) => {
            assert_eq!(ev.raw_value, 64u16 << 7);
        }
        other => assert!(false, "NRPN MSB 立即发射失败: {:?}", other),
    }

    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 1,
            controller: 99,
            value: 127,
            timestamp_ms: 130,
        }),
        Ok(MidiParseOutcome::Pending)
    );
    assert_eq!(
        parser.feed(MidiCcMessage {
            channel: 1,
            controller: 98,
            value: 127,
            timestamp_ms: 135,
        }),
        Ok(MidiParseOutcome::RpnNullReset {
            channel: 1,
            timestamp_ms: 135,
        })
    );
    assert_eq!(parser.is_rpn_null_compliant(1), Ok(true));
}

#[test]
fn parameter_range_curves_roundtrip_and_chinese_errors() {
    let curves = [
        ResponseCurve::Linear,
        ResponseCurve::Logarithmic,
        ResponseCurve::Exponential,
    ];
    for curve in curves {
        for inverted in [false, true] {
            let range = ParameterRange {
                min_value: -24.0,
                max_value: 12.0,
                curve,
                inverted,
            };
            assert!(range.validate().is_ok());
            let mapped = range.apply(0.36);
            let back = range.invert_to_normalized(mapped);
            assert!(approx_eq(back, 0.36, 1e-6));
        }
    }

    let bad_range = ParameterRange {
        min_value: 10.0,
        max_value: 5.0,
        curve: ResponseCurve::Linear,
        inverted: false,
    };
    if let Err(err) = bad_range.validate() {
        assert!(err.to_string().contains("无效的参数范围"));
    } else {
        assert!(false, "应拒绝最小值大于最大值的范围");
    }

    let bad_stepped = ParameterRange {
        min_value: 0.0,
        max_value: 1.0,
        curve: ResponseCurve::Stepped { steps: 1 },
        inverted: false,
    };
    if let Err(err) = bad_stepped.validate() {
        assert!(err.to_string().contains("步进响应曲线"));
    } else {
        assert!(false, "应拒绝步数小于 2 的步进曲线");
    }
}

#[test]
fn pickup_fast_cross_value_scaling_downward_and_orphan_audit() {
    let mut engine = TakeoverEngine::new();
    let pickup_entry = sample_entry(
        50,
        0,
        MidiControlKind::Cc7Bit { controller: 71 },
        "filter.res",
        MappingScope::Global,
        10,
        PickupMode::Pickup,
    );
    assert!(
        engine
            .process_hardware_input(&pickup_entry, 0.2, 0.5)
            .is_ok()
    );
    match engine.process_hardware_input(&pickup_entry, 0.8, 0.5) {
        Ok(d) => {
            assert!(d.applied);
            assert!(d.caught);
            assert!(approx_eq(d.output_normalized, 0.8, 1e-6));
        }
        Err(err) => assert!(false, "快速穿越接管失败: {}", err),
    }

    let scale_down = sample_entry(
        51,
        0,
        MidiControlKind::Cc7Bit { controller: 72 },
        "amp.release",
        MappingScope::Global,
        10,
        PickupMode::ValueScaling,
    );
    assert!(engine.process_hardware_input(&scale_down, 1.0, 0.5).is_ok());
    match engine.process_hardware_input(&scale_down, 0.5, 0.5) {
        Ok(d) => {
            assert!(d.applied);
            assert!(d.caught);
            assert!(approx_eq(d.output_normalized, 0.5, 1e-6));
        }
        Err(err) => assert!(false, "向下缩放收敛失败: {}", err),
    }

    let mut reg = MidiLearnRegistry::new();
    assert!(reg.register(pickup_entry).is_ok());
    let mut catalog = BTreeSet::new();
    catalog.insert("other.param".to_string());
    match audit_mapping_coverage(&reg, &catalog, 0.5) {
        Ok(audit) => {
            assert!(!audit.audit_passed);
            assert_eq!(audit.orphan_mapping_ids, vec![50]);
            assert_eq!(audit.unmapped_params, vec!["other.param".to_string()]);
        }
        Err(err) => assert!(false, "孤立映射审计失败: {}", err),
    }
}
