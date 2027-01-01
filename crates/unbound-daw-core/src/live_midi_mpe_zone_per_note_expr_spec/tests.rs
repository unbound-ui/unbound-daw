use super::{
    AllocationPolicy, AllocationReason, ChannelRole, ExpressionQuantizeConfig, McmMessage,
    MpeEngineSnapshot, MpeError, MpeLayoutConfig, MpeZoneConfig, MpeZoneKind, MpeZoneStateMachine,
    PerNoteExpressionState, SlidePolarity, StealPolicy, VoiceAllocatorConfig, VoicePhase,
    normalize_pitch_bend_14bit, normalize_slide_cc74, normalize_u7_unipolar,
    verify_snapshot_integrity,
};

fn assert_approx(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "数值偏差超限：实际 {}，期望 {}，容差 {}",
        actual,
        expected,
        eps
    );
}

#[test]
fn zone_config_lower_and_upper_channels_and_mcm_constraints() {
    let lower = match MpeZoneConfig::new(MpeZoneKind::Lower, 6) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建下区失败：{}", e);
            return;
        }
    };
    let upper = match MpeZoneConfig::new(MpeZoneKind::Upper, 4) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建上区失败：{}", e);
            return;
        }
    };
    assert_eq!(lower.member_channels(), vec![2, 3, 4, 5, 6, 7]);
    assert_eq!(upper.member_channels(), vec![15, 14, 13, 12]);
    assert!(lower.contains_member_channel(7));
    assert!(!lower.contains_member_channel(8));
    assert!(upper.contains_member_channel(12));
    assert!(!upper.contains_member_channel(11));

    let mut layout = match MpeLayoutConfig::new(lower, upper) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "创建双区布局失败：{}", e);
            return;
        }
    };
    assert_eq!(
        layout.channel_role(1),
        Ok(ChannelRole::Master(MpeZoneKind::Lower))
    );
    assert_eq!(
        layout.channel_role(7),
        Ok(ChannelRole::Member(MpeZoneKind::Lower))
    );
    assert_eq!(layout.channel_role(9), Ok(ChannelRole::Unassigned));
    assert_eq!(
        layout.channel_role(15),
        Ok(ChannelRole::Member(MpeZoneKind::Upper))
    );
    assert_eq!(
        layout.channel_role(16),
        Ok(ChannelRole::Master(MpeZoneKind::Upper))
    );
    assert_eq!(layout.all_member_channels_set().len(), 10);

    let overlap_err = layout.apply_mcm(McmMessage::new(MpeZoneKind::Upper, 9));
    assert_eq!(
        overlap_err,
        Err(MpeError::ZoneOverlap {
            lower_members: 6,
            upper_members: 9,
        })
    );

    let out_of_range_err = layout.apply_mcm(McmMessage::new(MpeZoneKind::Lower, 15));
    assert_eq!(
        out_of_range_err,
        Err(MpeError::McmMemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            member_count: 15,
        })
    );

    let bad_rpn = layout.apply_mcm(McmMessage {
        channel: 1,
        rpn_msb: 0,
        rpn_lsb: 5,
        data_entry_msb: 4,
    });
    assert_eq!(bad_rpn, Err(MpeError::InvalidMcmRpn { msb: 0, lsb: 5 }));

    let bad_ch = layout.apply_mcm(McmMessage {
        channel: 3,
        rpn_msb: 0,
        rpn_lsb: 6,
        data_entry_msb: 4,
    });
    assert_eq!(
        bad_ch,
        Err(MpeError::InvalidMcmMasterChannel { channel: 3 })
    );

    let disable_upper = match layout.apply_mcm(McmMessage::new(MpeZoneKind::Upper, 0)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "关闭上区失败：{}", e);
            return;
        }
    };
    assert!(!disable_upper.enabled);
    assert_eq!(disable_upper.previous_member_count, 4);
    assert_eq!(disable_upper.new_member_count, 0);
    assert_eq!(layout.channel_role(16), Ok(ChannelRole::Unassigned));

    let expand_lower = match layout.apply_mcm(McmMessage::new(MpeZoneKind::Lower, 14)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "扩展下区至 14 成员失败：{}", e);
            return;
        }
    };
    assert!(expand_lower.enabled);
    assert_eq!(layout.lower.member_channels().len(), 14);
}

#[test]
fn expression_normalization_deadzone_smoothing_and_quantization() {
    assert_approx(
        match normalize_pitch_bend_14bit(8192) {
            Ok(v) => v,
            Err(_) => 99.0,
        },
        0.0,
        1e-9,
    );
    assert_approx(
        match normalize_pitch_bend_14bit(0) {
            Ok(v) => v,
            Err(_) => 99.0,
        },
        -1.0,
        1e-9,
    );
    assert_approx(
        match normalize_pitch_bend_14bit(16383) {
            Ok(v) => v,
            Err(_) => 99.0,
        },
        1.0,
        1e-9,
    );
    assert_eq!(
        normalize_pitch_bend_14bit(16384),
        Err(MpeError::InvalidPitchBendValue { raw: 16384 })
    );
    assert_eq!(
        normalize_u7_unipolar(128),
        Err(MpeError::InvalidControllerValue { value: 128 })
    );
    assert_approx(
        match normalize_slide_cc74(64, SlidePolarity::BipolarCentered) {
            Ok(v) => v,
            Err(_) => 99.0,
        },
        0.0,
        1e-9,
    );
    assert_approx(
        match normalize_slide_cc74(127, SlidePolarity::Unipolar) {
            Ok(v) => v,
            Err(_) => 99.0,
        },
        1.0,
        1e-9,
    );

    let cfg = ExpressionQuantizeConfig {
        pitch_bend_deadzone: 0.05,
        pressure_deadzone: 0.05,
        slide_deadzone: 0.05,
        smoothing_alpha: 0.5,
        quantize_steps: 100,
        slide_polarity: SlidePolarity::BipolarCentered,
    };
    assert!(cfg.validate().is_ok());

    let mut expr = PerNoteExpressionState::neutral(SlidePolarity::BipolarCentered);
    let pb_small = match expr.update_pitch_bend(8300, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(pb_small, 0.0, 1e-9);

    let pb_max_1 = match expr.update_pitch_bend(16383, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(pb_max_1, 0.5, 1e-9);

    let pb_max_2 = match expr.update_pitch_bend(16383, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(pb_max_2, 0.75, 1e-9);

    let pr_small = match expr.update_pressure(4, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(pr_small, 0.0, 1e-9);

    let pr_full = match expr.update_pressure(127, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(pr_full, 0.5, 1e-9);

    let sl_neg = match expr.update_slide_cc74(0, &cfg) {
        Ok(v) => v,
        Err(_) => 99.0,
    };
    assert_approx(sl_neg, -0.5, 1e-9);
}

#[test]
fn per_note_and_master_pitch_bend_effective_pitch_calculation() {
    let lower = match MpeZoneConfig::new(MpeZoneKind::Lower, 3)
        .and_then(|c| c.with_pitch_bend_ranges(2, 48))
    {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化下区配置失败：{}", e);
            return;
        }
    };
    let layout = match MpeLayoutConfig::new(lower, MpeZoneConfig::disabled(MpeZoneKind::Upper)) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "初始化布局失败：{}", e);
            return;
        }
    };
    let expr_cfg = ExpressionQuantizeConfig {
        pitch_bend_deadzone: 0.0,
        pressure_deadzone: 0.0,
        slide_deadzone: 0.0,
        smoothing_alpha: 1.0,
        quantize_steps: 0,
        slide_polarity: SlidePolarity::Unipolar,
    };
    let mut engine =
        match MpeZoneStateMachine::new(layout, expr_cfg, VoiceAllocatorConfig::default_config()) {
            Ok(m) => m,
            Err(e) => {
                assert!(false, "创建状态机失败：{}", e);
                return;
            }
        };

    let alloc = match engine.note_on(MpeZoneKind::Lower, 60, 100, 10) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "音符分配失败：{}", e);
            return;
        }
    };
    assert!(engine.set_pitch_bend(1, 16383).is_ok());
    assert!(engine.set_pitch_bend(alloc.channel, 16383).is_ok());
    assert!(engine.set_channel_pressure(1, 127).is_ok());
    assert!(engine.set_channel_pressure(alloc.channel, 127).is_ok());
    assert!(engine.set_slide_cc74(1, 127).is_ok());
    assert!(engine.set_slide_cc74(alloc.channel, 127).is_ok());

    let eff = match engine.effective_pitch_semitones(alloc.channel) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "计算有效音高失败：{}", e);
            return;
        }
    };
    assert_approx(eff, 110.0, 1e-6);
    assert!(engine.master_expression(MpeZoneKind::Lower).is_some());
    assert_eq!(engine.expression_config().smoothing_alpha, 1.0);
}

#[test]
fn voice_allocator_round_robin_same_pitch_reuse_and_release_protection_stealing() {
    let lower = match MpeZoneConfig::new(MpeZoneKind::Lower, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建下区失败：{}", e);
            return;
        }
    };
    let layout = match MpeLayoutConfig::new(lower, MpeZoneConfig::disabled(MpeZoneKind::Upper)) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "创建布局失败：{}", e);
            return;
        }
    };
    let alloc_cfg = VoiceAllocatorConfig {
        policy: AllocationPolicy::RoundRobin,
        same_pitch_reuse: true,
        release_tail_protection_ticks: 100,
        steal_policy: StealPolicy::ProtectReleaseThenStealActive,
    };
    let mut engine = match MpeZoneStateMachine::new(
        layout,
        ExpressionQuantizeConfig::default_config(),
        alloc_cfg,
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "创建状态机失败：{}", e);
            return;
        }
    };

    let n1 = match engine.note_on(MpeZoneKind::Lower, 60, 90, 10) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "第 1 音符分配失败");
            return;
        }
    };
    assert_eq!(n1.channel, 2);
    assert_eq!(n1.reason, AllocationReason::IdleAllocated);

    let n2 = match engine.note_on(MpeZoneKind::Lower, 64, 90, 20) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "第 2 音符分配失败");
            return;
        }
    };
    assert_eq!(n2.channel, 3);

    let n1_reuse = match engine.note_on(MpeZoneKind::Lower, 60, 110, 30) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "同音高复用失败");
            return;
        }
    };
    assert_eq!(n1_reuse.channel, 2);
    assert_eq!(n1_reuse.reason, AllocationReason::SamePitchReused);

    assert!(engine.note_off(MpeZoneKind::Lower, 2, 60, 40, 40).is_ok());
    if let Some(slot2) = engine.slot(2) {
        assert_eq!(slot2.phase, VoicePhase::Releasing);
    } else {
        assert!(false, "缺少通道 2 槽位");
    }

    let n3_steal_active = match engine.note_on(MpeZoneKind::Lower, 67, 100, 80) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "尾音保护期间应抢占活跃通道");
            return;
        }
    };
    assert_eq!(n3_steal_active.channel, 3);
    assert_eq!(n3_steal_active.reason, AllocationReason::StoleActiveVoice);
    assert_eq!(n3_steal_active.stolen_note, Some(64));

    let n4_steal_expired = match engine.note_on(MpeZoneKind::Lower, 72, 100, 150) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "过保护期后应优先抢占释放中通道");
            return;
        }
    };
    assert_eq!(n4_steal_expired.channel, 2);
    assert_eq!(
        n4_steal_expired.reason,
        AllocationReason::StoleExpiredRelease
    );
    assert_eq!(n4_steal_expired.stolen_note, Some(60));

    let diag = engine.diagnostics();
    assert_eq!(diag.active_voice_count, 2);
    assert_eq!(diag.same_pitch_reuse_count, 1);
    assert_eq!(diag.steal_count, 2);
    assert_eq!(diag.steal_active_count, 1);
    assert_eq!(diag.steal_releasing_count, 1);
}

#[test]
fn lru_policy_reject_if_protected_and_reap_expired_releases() {
    let upper = match MpeZoneConfig::new(MpeZoneKind::Upper, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建上区失败：{}", e);
            return;
        }
    };
    let layout = match MpeLayoutConfig::new(MpeZoneConfig::disabled(MpeZoneKind::Lower), upper) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "创建布局失败：{}", e);
            return;
        }
    };
    let mut engine = match MpeZoneStateMachine::new(
        layout,
        ExpressionQuantizeConfig::default_config(),
        VoiceAllocatorConfig {
            policy: AllocationPolicy::LeastRecentlyUsed,
            same_pitch_reuse: false,
            release_tail_protection_ticks: 50,
            steal_policy: StealPolicy::RejectIfProtected,
        },
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "创建状态机失败：{}", e);
            return;
        }
    };

    let a1 = match engine.note_on(MpeZoneKind::Upper, 60, 80, 10) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "上区音符 1 分配失败");
            return;
        }
    };
    let a2 = match engine.note_on(MpeZoneKind::Upper, 62, 80, 20) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "上区音符 2 分配失败");
            return;
        }
    };
    assert!(engine.finish_release(a1.channel, 30).is_ok());
    assert!(engine.finish_release(a2.channel, 40).is_ok());

    let lru_pick = match engine.note_on(MpeZoneKind::Upper, 65, 80, 50) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "最近最少使用分配失败");
            return;
        }
    };
    assert_eq!(lru_pick.channel, a1.channel);

    let second = match engine.note_on(MpeZoneKind::Upper, 67, 80, 55) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "二次分配失败");
            return;
        }
    };
    assert!(
        engine
            .note_off(MpeZoneKind::Upper, lru_pick.channel, 65, 0, 60)
            .is_ok()
    );
    assert!(
        engine
            .note_off(MpeZoneKind::Upper, second.channel, 67, 0, 65)
            .is_ok()
    );

    let rejected = engine.note_on(MpeZoneKind::Upper, 70, 90, 80);
    assert_eq!(
        rejected,
        Err(MpeError::AllVoicesProtected {
            zone: MpeZoneKind::Upper
        })
    );
    assert_eq!(engine.diagnostics().protected_release_reject_count, 1);

    engine.set_allocator_config(VoiceAllocatorConfig {
        policy: AllocationPolicy::LeastRecentlyUsed,
        same_pitch_reuse: false,
        release_tail_protection_ticks: 50,
        steal_policy: StealPolicy::StealOldestReleasingFallbackActive,
    });
    assert_eq!(engine.allocator_config().release_tail_protection_ticks, 50);

    let stole_prot = match engine.note_on(MpeZoneKind::Upper, 70, 90, 85) {
        Ok(a) => a,
        Err(_) => {
            assert!(false, "切换策略后应允许抢占保护期释放通道");
            return;
        }
    };
    assert_eq!(stole_prot.reason, AllocationReason::StoleProtectedRelease);

    let reaped = engine.reap_expired_releases(200);
    assert_eq!(reaped, 1);
}

#[test]
fn deterministic_snapshot_serialization_checksum_and_diagnostics_errors() {
    let run_scenario = || -> Result<MpeEngineSnapshot, MpeError> {
        let mut engine = MpeZoneStateMachine::new(
            MpeLayoutConfig::default_lower_full(),
            ExpressionQuantizeConfig::default_config(),
            VoiceAllocatorConfig::default_config(),
        )?;
        let _ = engine.apply_mcm(McmMessage::new(MpeZoneKind::Lower, 4))?;
        let _ = engine.apply_mcm(McmMessage::new(MpeZoneKind::Upper, 3))?;
        let _ = engine.apply_mcm(McmMessage::new(MpeZoneKind::Upper, 12));
        let _ = engine.set_pitch_bend(0, 8192);
        let _ = engine.set_pitch_bend(9, 8192);
        let _ = engine.set_channel_pressure(2, 200);
        let _ = engine.set_slide_cc74(16, 200);
        let _ = engine.note_on(MpeZoneKind::Lower, 128, 100, 1);
        let _ = engine.note_on(MpeZoneKind::Lower, 60, 128, 2);

        let a = engine.note_on(MpeZoneKind::Lower, 60, 100, 10)?;
        let _ = engine.set_pitch_bend(a.channel, 12000)?;
        let _ = engine.set_channel_pressure(a.channel, 96)?;
        let _ = engine.set_slide_cc74(a.channel, 100)?;
        let _ = engine.note_on(MpeZoneKind::Lower, 60, 0, 25)?;
        let _ = engine.layout().all_member_channels_set();
        Ok(engine.snapshot())
    };

    let snap1 = match run_scenario() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "场景 1 执行失败：{}", e);
            return;
        }
    };
    let snap2 = match run_scenario() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "场景 2 执行失败：{}", e);
            return;
        }
    };

    assert_eq!(snap1, snap2);
    assert!(verify_snapshot_integrity(&snap1).is_ok());

    let mut tampered = snap1.clone();
    tampered.canonical_payload.push('X');
    assert!(matches!(
        verify_snapshot_integrity(&tampered),
        Err(MpeError::SnapshotChecksumMismatch { .. })
    ));

    let bad_header = MpeEngineSnapshot {
        canonical_payload: String::from("BAD_HEADER\nDIAG:\n"),
        checksum_fnv1a64: 0,
    };
    assert!(matches!(
        verify_snapshot_integrity(&bad_header),
        Err(MpeError::SnapshotFormatInvalid { .. })
    ));

    let bad_no_diag = MpeEngineSnapshot {
        canonical_payload: String::from("MPE_SPEC_V1\nZONE_LOWER:\n"),
        checksum_fnv1a64: 0,
    };
    assert!(matches!(
        verify_snapshot_integrity(&bad_no_diag),
        Err(MpeError::SnapshotFormatInvalid { .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese_and_cover_edge_variants() {
    let errors = vec![
        MpeError::InvalidChannel { channel: 0 },
        MpeError::UnassignedChannel { channel: 9 },
        MpeError::InvalidMcmRpn { msb: 1, lsb: 2 },
        MpeError::InvalidMcmMasterChannel { channel: 5 },
        MpeError::McmMemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            member_count: 15,
        },
        MpeError::InvalidZoneMasterChannel {
            zone: MpeZoneKind::Upper,
            actual: 2,
        },
        MpeError::ZoneOverlap {
            lower_members: 10,
            upper_members: 5,
        },
        MpeError::ZoneDisabled {
            zone: MpeZoneKind::Upper,
        },
        MpeError::PitchBendRangeOutOfRange { semitones: 100 },
        MpeError::InvalidNoteNumber { note: 128 },
        MpeError::InvalidVelocity { velocity: 128 },
        MpeError::InvalidPitchBendValue { raw: 20000 },
        MpeError::InvalidControllerValue { value: 128 },
        MpeError::InvalidExpressionConfig {
            detail: String::from("参数非法"),
        },
        MpeError::ChannelZoneMismatch {
            channel: 2,
            expected: MpeZoneKind::Upper,
        },
        MpeError::VoiceNotActiveOnChannel { channel: 2 },
        MpeError::NoteMismatchOnChannel {
            channel: 2,
            expected_note: 60,
            actual_note: 61,
        },
        MpeError::AllVoicesProtected {
            zone: MpeZoneKind::Lower,
        },
        MpeError::SnapshotChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        MpeError::SnapshotFormatInvalid {
            detail: String::from("格式错误"),
        },
    ];

    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "错误消息必须包含简体中文：{}",
            msg
        );
    }

    let bad_expr_cfg = ExpressionQuantizeConfig {
        pitch_bend_deadzone: 0.6,
        pressure_deadzone: 0.0,
        slide_deadzone: 0.0,
        smoothing_alpha: 0.5,
        quantize_steps: 10,
        slide_polarity: SlidePolarity::Unipolar,
    };
    assert!(bad_expr_cfg.validate().is_err());

    let bad_pb_range =
        MpeZoneConfig::new(MpeZoneKind::Lower, 2).and_then(|c| c.with_pitch_bend_ranges(100, 48));
    assert_eq!(
        bad_pb_range,
        Err(MpeError::PitchBendRangeOutOfRange { semitones: 100 })
    );
}
