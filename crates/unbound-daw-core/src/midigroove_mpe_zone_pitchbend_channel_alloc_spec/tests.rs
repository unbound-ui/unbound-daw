use super::{
    AllocationReason, ChannelOccupancyState, MidiChannel, MpeRpnConfigMessage, MpeSpecError,
    MpeZoneKind, MpeZonePitchBendAllocator, PitchBendRange, SamePitchRetriggerPolicy,
    VoiceStealPolicy, normalize_pitch_bend_14bit,
};

#[test]
fn rpn_mcm_configuration_and_overlap_validation() {
    let ch1 = match MidiChannel::new(1) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建通道 1 不应失败: {}", err);
            return;
        }
    };
    let ch16 = match MidiChannel::new(16) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建通道 16 不应失败: {}", err);
            return;
        }
    };
    let ch5 = match MidiChannel::new(5) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建通道 5 不应失败: {}", err);
            return;
        }
    };

    assert!(matches!(
        MpeRpnConfigMessage::new(ch5, 4),
        Err(MpeSpecError::InvalidMasterChannel { channel: 5 })
    ));
    assert!(matches!(
        MpeRpnConfigMessage::from_rpn_bytes(ch1, 0, 5, 4),
        Err(MpeSpecError::UnsupportedRpnParameter { msb: 0, lsb: 5 })
    ));
    assert!(matches!(
        MpeRpnConfigMessage::new(ch1, 16),
        Err(MpeSpecError::InvalidMemberChannelCount {
            count: 16,
            max_allowed: 15
        })
    ));

    let mut allocator = MpeZonePitchBendAllocator::new();
    let lower_msg = match MpeRpnConfigMessage::from_rpn_bytes(ch1, 0, 6, 8) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "下分区 RPN 00 06 构造失败: {}", err);
            return;
        }
    };
    let lower_res = match allocator.apply_rpn_mcm_strict(lower_msg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "应用下分区配置失败: {}", err);
            return;
        }
    };
    assert_eq!(lower_res.layout.lower_member_count, 8);
    assert_eq!(lower_res.layout.lower_members.len(), 8);
    assert_eq!(lower_res.layout.lower_members[0].one_based(), 2);
    assert_eq!(lower_res.layout.lower_members[7].one_based(), 9);

    let upper_conflict = match MpeRpnConfigMessage::from_rpn_bytes(ch16, 0, 6, 7) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "上分区 RPN 00 06 构造失败: {}", err);
            return;
        }
    };
    let conflict_err = allocator.apply_rpn_mcm_strict(upper_conflict);
    assert!(matches!(
        conflict_err,
        Err(MpeSpecError::ZoneChannelOverlap {
            lower_members: 8,
            upper_members: 7,
            ..
        })
    ));

    let auto_res = match allocator.apply_rpn_mcm_auto_resolve(upper_conflict) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "自动消解冲突不应失败: {}", err);
            return;
        }
    };
    assert_eq!(auto_res.layout.upper_member_count, 7);
    assert_eq!(auto_res.layout.lower_member_count, 7);
    assert_eq!(
        auto_res.trimmed_opposite_zone,
        Some((MpeZoneKind::Lower, 8, 7))
    );
    assert!(auto_res.diagnostic_zh.contains("自动将下分区"));
    assert_eq!(auto_res.layout.upper_members[0].one_based(), 15);
    assert_eq!(auto_res.layout.upper_members[6].one_based(), 9);

    let full_lower = match MpeRpnConfigMessage::for_zone(MpeZoneKind::Lower, 15) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "单分区 15 通道构造失败: {}", err);
            return;
        }
    };
    let single_zone = match allocator.apply_rpn_mcm_auto_resolve(full_lower) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "单分区 15 通道应用失败: {}", err);
            return;
        }
    };
    assert_eq!(single_zone.layout.lower_member_count, 15);
    assert_eq!(single_zone.layout.upper_member_count, 0);
}

#[test]
fn idle_channel_round_robin_and_lru_release_priority() {
    let mut allocator = match MpeZonePitchBendAllocator::with_zones(3, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化 3 成员通道下分区失败: {}", err);
            return;
        }
    };

    let d1 = match allocator.note_on(MpeZoneKind::Lower, 60, 100, 10) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "音符 60 分配失败: {}", err);
            return;
        }
    };
    let d2 = match allocator.note_on(MpeZoneKind::Lower, 64, 100, 20) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "音符 64 分配失败: {}", err);
            return;
        }
    };
    let d3 = match allocator.note_on(MpeZoneKind::Lower, 67, 100, 30) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "音符 67 分配失败: {}", err);
            return;
        }
    };

    assert_eq!(d1.channel.one_based(), 2);
    assert_eq!(d2.channel.one_based(), 3);
    assert_eq!(d3.channel.one_based(), 4);
    assert_eq!(d1.reason, AllocationReason::NeverUsedIdle);
    assert_eq!(d2.reason, AllocationReason::NeverUsedIdle);
    assert_eq!(d3.reason, AllocationReason::NeverUsedIdle);

    assert!(
        allocator
            .note_off(MpeZoneKind::Lower, Some(d2.channel), 64)
            .is_ok()
    );
    assert!(
        allocator
            .note_off(MpeZoneKind::Lower, Some(d1.channel), 60)
            .is_ok()
    );
    assert!(
        allocator
            .note_off(MpeZoneKind::Lower, Some(d3.channel), 67)
            .is_ok()
    );

    let reuse1 = match allocator.note_on(MpeZoneKind::Lower, 72, 95, 40) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "第一次 LRU 复用失败: {}", err);
            return;
        }
    };
    let reuse2 = match allocator.note_on(MpeZoneKind::Lower, 74, 95, 50) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "第二次 LRU 复用失败: {}", err);
            return;
        }
    };
    let reuse3 = match allocator.note_on(MpeZoneKind::Lower, 76, 95, 60) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "第三次 LRU 复用失败: {}", err);
            return;
        }
    };

    assert_eq!(reuse1.channel.one_based(), 3);
    assert_eq!(reuse1.reason, AllocationReason::LruReleasedIdle);
    assert_eq!(reuse2.channel.one_based(), 2);
    assert_eq!(reuse2.reason, AllocationReason::LruReleasedIdle);
    assert_eq!(reuse3.channel.one_based(), 4);
    assert_eq!(reuse3.reason, AllocationReason::LruReleasedIdle);
}

#[test]
fn same_pitch_retrigger_and_voice_stealing_policies() {
    let mut allocator = match MpeZonePitchBendAllocator::with_zones(2, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化 2 通道下分区失败: {}", err);
            return;
        }
    };

    let n1 = match allocator.note_on(MpeZoneKind::Lower, 60, 80, 100) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "首次分配音符 60 失败: {}", err);
            return;
        }
    };
    let retrigger = match allocator.note_on(MpeZoneKind::Lower, 60, 110, 120) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "同音高重触发失败: {}", err);
            return;
        }
    };
    assert_eq!(retrigger.channel, n1.channel);
    assert_eq!(retrigger.reason, AllocationReason::SamePitchRetrigger);
    assert!(retrigger.stolen.is_none());

    let n2 = match allocator.note_on(MpeZoneKind::Lower, 64, 50, 130) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "分配音符 64 失败: {}", err);
            return;
        }
    };
    assert_ne!(n2.channel, n1.channel);

    allocator.set_steal_policy(MpeZoneKind::Lower, VoiceStealPolicy::RejectWhenFull);
    let reject_res = allocator.note_on(MpeZoneKind::Lower, 67, 100, 140);
    assert!(matches!(
        reject_res,
        Err(MpeSpecError::NoAvailableMemberChannel {
            zone: MpeZoneKind::Lower,
            active_voices: 2,
            sustained_voices: 0
        })
    ));

    allocator.set_steal_policy(MpeZoneKind::Lower, VoiceStealPolicy::LowestVelocity);
    let stolen_low_vel = match allocator.note_on(MpeZoneKind::Lower, 67, 105, 150) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "最低力度窃取失败: {}", err);
            return;
        }
    };
    assert_eq!(stolen_low_vel.channel, n2.channel);
    assert_eq!(stolen_low_vel.reason, AllocationReason::StolenActiveVoice);
    let stolen_info = match stolen_low_vel.stolen {
        Some(info) => info,
        None => {
            assert!(false, "预期存在被窃取记录");
            return;
        }
    };
    assert_eq!(stolen_info.stolen_note, 64);
    assert_eq!(stolen_info.stolen_velocity, 50);

    allocator.set_retrigger_policy(
        MpeZoneKind::Lower,
        SamePitchRetriggerPolicy::AllocateFreshChannel,
    );
    allocator.set_steal_policy(MpeZoneKind::Lower, VoiceStealPolicy::OldestNote);
    assert!(
        allocator
            .set_master_sustain_pedal(MpeZoneKind::Lower, 127)
            .is_ok()
    );
    let held_out = match allocator.note_off(MpeZoneKind::Lower, Some(stolen_low_vel.channel), 67) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "延音状态下抬起音符失败: {}", err);
            return;
        }
    };
    assert!(held_out.held_by_sustain);
    if let Some(slot) = allocator.slot(stolen_low_vel.channel) {
        assert_eq!(slot.occupancy_state(), ChannelOccupancyState::Sustained);
    } else {
        assert!(false, "成员通道槽位缺失");
        return;
    }

    let steal_sustained = match allocator.note_on(MpeZoneKind::Lower, 71, 90, 180) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "优先窃取延音通道失败: {}", err);
            return;
        }
    };
    assert_eq!(steal_sustained.channel, stolen_low_vel.channel);
    assert_eq!(
        steal_sustained.reason,
        AllocationReason::StolenSustainedVoice
    );

    let diag = allocator.diagnostics(MpeZoneKind::Lower);
    assert_eq!(diag.total_retriggers, 1);
    assert_eq!(diag.total_steals, 2);
    assert!(diag.summary_zh.contains("MPE 下分区"));
}

#[test]
fn master_and_member_pitch_bend_synthesis_and_cc74_pressure_tracking() {
    let mut allocator = match MpeZonePitchBendAllocator::with_zones(4, 2) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化双分区失败: {}", err);
            return;
        }
    };

    assert!(
        allocator
            .set_zone_member_pitch_bend_range(
                MpeZoneKind::Lower,
                PitchBendRange::default_member_48()
            )
            .is_ok()
    );
    assert!(
        allocator
            .set_zone_member_pitch_bend_range(MpeZoneKind::Upper, PitchBendRange::member_24())
            .is_ok()
    );

    let lower_note = match allocator.note_on(MpeZoneKind::Lower, 60, 100, 10) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "下分区音符分配失败: {}", err);
            return;
        }
    };
    let upper_note = match allocator.note_on(MpeZoneKind::Upper, 72, 100, 20) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "上分区音符分配失败: {}", err);
            return;
        }
    };

    assert!(
        allocator
            .set_master_pitch_bend(MpeZoneKind::Lower, 16383)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_pitch_bend(lower_note.channel, 16383)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_timbre_cc74(lower_note.channel, 127)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_channel_pressure(lower_note.channel, 96)
            .is_ok()
    );

    let lower_expr = match allocator.effective_expression(lower_note.channel) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "读取下分区表达快照失败: {}", err);
            return;
        }
    };
    assert!((lower_expr.master_bend_semitones - 2.0).abs() < 1e-6);
    assert!((lower_expr.member_bend_semitones - 48.0).abs() < 1e-6);
    assert!((lower_expr.combined_bend_semitones - 50.0).abs() < 1e-6);
    assert_eq!(lower_expr.active_note, Some(60));
    if let Some(pitch) = lower_expr.effective_pitch_semitones {
        assert!((pitch - 110.0).abs() < 1e-6);
    } else {
        assert!(false, "预期存在合成有效音高");
        return;
    }
    assert_eq!(lower_expr.member_timbre_cc74, 127);
    assert!((lower_expr.member_timbre_normalized - 1.0).abs() < 1e-6);
    assert_eq!(lower_expr.member_channel_pressure, 96);

    assert!(
        allocator
            .set_master_pitch_bend(MpeZoneKind::Upper, 0)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_pitch_bend(upper_note.channel, 0)
            .is_ok()
    );
    assert!(
        allocator
            .set_master_timbre_cc74(MpeZoneKind::Upper, 32)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_timbre_cc74(upper_note.channel, 100)
            .is_ok()
    );
    assert!(
        allocator
            .set_master_channel_pressure(MpeZoneKind::Upper, 20)
            .is_ok()
    );
    assert!(
        allocator
            .set_member_channel_pressure(upper_note.channel, 110)
            .is_ok()
    );

    let upper_expr = match allocator.effective_expression(upper_note.channel) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "读取上分区表达快照失败: {}", err);
            return;
        }
    };
    assert!((upper_expr.master_bend_semitones + 2.0).abs() < 1e-6);
    assert!((upper_expr.member_bend_semitones + 24.0).abs() < 1e-6);
    assert!((upper_expr.combined_bend_semitones + 26.0).abs() < 1e-6);
    if let Some(pitch) = upper_expr.effective_pitch_semitones {
        assert!((pitch - 46.0).abs() < 1e-6);
    } else {
        assert!(false, "预期存在上分区合成有效音高");
        return;
    }
    assert_eq!(upper_expr.master_timbre_cc74, 32);
    assert_eq!(upper_expr.member_timbre_cc74, 100);
    assert_eq!(upper_expr.master_channel_pressure, 20);
    assert_eq!(upper_expr.member_channel_pressure, 110);

    assert_eq!(normalize_pitch_bend_14bit(8192), 0.0);
    assert!((normalize_pitch_bend_14bit(16383) - 1.0).abs() < 1e-9);
    assert!((normalize_pitch_bend_14bit(0) + 1.0).abs() < 1e-9);
}

#[test]
fn sustain_pedal_release_and_error_messages_are_chinese() {
    let mut allocator = match MpeZonePitchBendAllocator::with_zones(2, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    assert!(
        allocator
            .set_master_sustain_pedal(MpeZoneKind::Lower, 127)
            .is_ok()
    );
    let d1 = match allocator.note_on(MpeZoneKind::Lower, 62, 90, 1) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "音符 62 分配失败: {}", err);
            return;
        }
    };
    assert!(
        allocator
            .note_off(MpeZoneKind::Lower, Some(d1.channel), 62)
            .is_ok()
    );

    let released = match allocator.set_master_sustain_pedal(MpeZoneKind::Lower, 0) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "抬起延音踏板失败: {}", err);
            return;
        }
    };
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].note, 62);
    assert!(!released[0].held_by_sustain);
    assert!(released[0].diagnostic_zh.contains("延音踏板抬起"));

    let disabled_err = allocator.note_on(MpeZoneKind::Upper, 60, 100, 5);
    match disabled_err {
        Err(err) => assert!(err.to_string().contains("未启用")),
        Ok(_) => assert!(false, "未启用上分区不应允许分配"),
    }

    let invalid_bend = allocator.set_member_pitch_bend(d1.channel, 20000);
    match invalid_bend {
        Err(err) => assert!(err.to_string().contains("14 位弯音原始值")),
        Ok(_) => assert!(false, "越界弯音值应返回错误"),
    }
}
