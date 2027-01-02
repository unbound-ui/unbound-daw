use super::{
    ChannelAllocationPolicy, ChannelRole, MpeChannelPool, MpePoolError, MpePoolPolicy,
    MpeZoneConfig, MpeZoneKind, VoiceStage, VoiceStealingPolicy,
};
use std::collections::BTreeSet;

fn assert_ok<T>(res: Result<T, MpePoolError>, context: &str) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert_eq!("预期成功", &format!("{}失败：{}", context, err));
            loop {}
        }
    }
}

fn assert_err<T: core::fmt::Debug>(res: Result<T, MpePoolError>, context: &str) -> MpePoolError {
    match res {
        Ok(val) => {
            assert_eq!("预期失败", &format!("{}意外成功：{:?}", context, val));
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn test_zone_config_validation_and_overlap_rejection() {
    let empty_cfg = MpeZoneConfig::dual_zone(0, 0);
    let err_empty = assert_err(empty_cfg.validate(), "空分区配置校验");
    assert_eq!(err_empty, MpePoolError::NoActiveZone);
    assert!(
        err_empty.to_string().contains("必须至少启用"),
        "空分区错误文案应为简体中文"
    );

    let overlap_cfg = MpeZoneConfig::dual_zone(8, 7);
    let err_overlap = assert_err(overlap_cfg.validate(), "重叠分区校验");
    assert_eq!(
        err_overlap,
        MpePoolError::ZoneChannelOverlap {
            lower_member_count: 8,
            upper_member_count: 7,
        }
    );
    assert!(
        err_overlap.to_string().contains("上下分区通道重叠"),
        "重叠错误文案应包含简体中文诊断"
    );

    let mut bad_bend = MpeZoneConfig::single_lower(4);
    bad_bend.lower_pitch_bend_range_semitones = 97;
    let err_bend = assert_err(bad_bend.validate(), "非法弯音范围校验");
    assert_eq!(
        err_bend,
        MpePoolError::InvalidPitchBendRange {
            semitones: 97,
            maximum: 96,
        }
    );

    let valid_dual = MpeZoneConfig::dual_zone(7, 7);
    assert_ok(valid_dual.validate(), "合法双分区配置校验");
    assert_eq!(
        valid_dual.master_channel(MpeZoneKind::Lower),
        Some(0),
        "下分区主控通道应固定为 0"
    );
    assert_eq!(
        valid_dual.master_channel(MpeZoneKind::Upper),
        Some(15),
        "上分区主控通道应固定为 15"
    );
    let lower_members: BTreeSet<u8> = (1..=7).collect();
    let upper_members: BTreeSet<u8> = (8..=14).collect();
    assert_eq!(
        valid_dual.member_channels(MpeZoneKind::Lower),
        lower_members,
        "下分区成员通道集合应为 1..=7"
    );
    assert_eq!(
        valid_dual.member_channels(MpeZoneKind::Upper),
        upper_members,
        "上分区成员通道集合应为 8..=14"
    );
    assert_eq!(
        valid_dual.resolve_channel_role(0),
        Some(ChannelRole::Master(MpeZoneKind::Lower)),
        "通道 0 应识别为下分区主控通道"
    );
    assert_eq!(
        valid_dual.resolve_channel_role(14),
        Some(ChannelRole::Member(MpeZoneKind::Upper)),
        "通道 14 应识别为上分区成员通道"
    );
    assert_eq!(
        valid_dual.resolve_channel_role(16),
        None,
        "越界通道号应返回无角色"
    );
}

#[test]
fn test_round_robin_member_channel_allocation() {
    let config = MpeZoneConfig::single_lower(3);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::Oldest,
        false,
    );
    let mut pool = assert_ok(MpeChannelPool::new(config, policy), "初始化轮转通道池");
    assert_eq!(pool.config().lower_member_count, 3, "配置成员数应为 3");
    assert_eq!(
        pool.policy().allocation,
        ChannelAllocationPolicy::RoundRobin,
        "策略应为轮转分配"
    );

    let a1 = assert_ok(pool.note_on(MpeZoneKind::Lower, 60, 100, 10), "触发音符 60");
    let a2 = assert_ok(pool.note_on(MpeZoneKind::Lower, 64, 100, 20), "触发音符 64");
    assert_eq!(a1.channel, 1, "首次轮转应分配通道 1");
    assert_eq!(a2.channel, 2, "二次轮转应分配通道 2");

    assert_ok(pool.note_off(MpeZoneKind::Lower, 60, 25), "释放音符 60");
    assert_ok(pool.finish_release(1, 30), "回收通道 1");

    let a3 = assert_ok(pool.note_on(MpeZoneKind::Lower, 67, 100, 40), "触发音符 67");
    assert_eq!(
        a3.channel, 3,
        "轮转指针应继续推进到通道 3，而非立即复用刚回收的通道 1"
    );

    let a4 = assert_ok(pool.note_on(MpeZoneKind::Lower, 72, 100, 50), "触发音符 72");
    assert_eq!(a4.channel, 1, "轮转绕回后应复用已空闲的通道 1");
    assert_eq!(a4.stolen, None, "存在空闲通道时不应发生复音抢占");
}

#[test]
fn test_least_recently_released_allocation() {
    let config = MpeZoneConfig::single_lower(3);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::LeastRecentlyReleased,
        VoiceStealingPolicy::Oldest,
        false,
    );
    let mut pool = assert_ok(
        MpeChannelPool::new(config, policy),
        "初始化最早释放优先通道池",
    );

    assert_ok(pool.note_on(MpeZoneKind::Lower, 60, 90, 1), "占满通道 1");
    assert_ok(pool.note_on(MpeZoneKind::Lower, 62, 90, 2), "占满通道 2");
    assert_ok(pool.note_on(MpeZoneKind::Lower, 64, 90, 3), "占满通道 3");

    assert_ok(pool.note_off(MpeZoneKind::Lower, 64, 10), "先释放音符 64");
    assert_ok(pool.finish_release(3, 15), "通道 3 在时刻 15 回收");

    assert_ok(pool.note_off(MpeZoneKind::Lower, 60, 20), "后释放音符 60");
    assert_ok(pool.finish_release(1, 25), "通道 1 在时刻 25 回收");

    let picked = assert_ok(
        pool.note_on(MpeZoneKind::Lower, 67, 100, 30),
        "重新分配空闲通道",
    );
    assert_eq!(
        picked.channel, 3,
        "最早释放优先策略应优先选中时刻 15 回收的通道 3"
    );
}

#[test]
fn test_per_note_expression_isolation_and_master_combination() {
    let config = MpeZoneConfig::dual_zone(2, 2);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::Oldest,
        false,
    );
    let mut pool = assert_ok(MpeChannelPool::new(config, policy), "初始化双分区表达池");

    let n1 = assert_ok(pool.note_on(MpeZoneKind::Lower, 60, 100, 1), "分配音符 60");
    let n2 = assert_ok(pool.note_on(MpeZoneKind::Lower, 64, 100, 2), "分配音符 64");

    assert_ok(
        pool.update_member_pitch_bend(n1.channel, 8191),
        "设置通道 1 满额上弯音",
    );
    assert_ok(
        pool.update_member_timbre(n1.channel, 110),
        "设置通道 1 音色",
    );
    assert_ok(
        pool.update_member_pressure(n1.channel, 95),
        "设置通道 1 触后压力",
    );

    assert_ok(
        pool.update_member_pitch_bend(n2.channel, -4096),
        "设置通道 2 下弯音",
    );
    assert_ok(pool.update_member_timbre(n2.channel, 20), "设置通道 2 音色");
    assert_ok(
        pool.update_member_pressure(n2.channel, 12),
        "设置通道 2 触后压力",
    );

    assert_ok(
        pool.update_master_pitch_bend(MpeZoneKind::Lower, 8191),
        "设置下分区主控上弯音",
    );
    assert_ok(
        pool.update_master_timbre(MpeZoneKind::Lower, 80),
        "设置下分区主控音色",
    );
    assert_ok(
        pool.update_master_pressure(MpeZoneKind::Lower, 40),
        "设置下分区主控触后压力",
    );

    let e1 = assert_ok(pool.effective_expression(n1.channel), "读取通道 1 合成表达");
    let e2 = assert_ok(pool.effective_expression(n2.channel), "读取通道 2 合成表达");

    assert!(
        (e1.combined_pitch_offset_semitones - 50.0).abs() < 1e-6,
        "通道 1 合成弯音应为成员 +48 与主控 +2 之和即 +50 半音"
    );
    assert!(
        (e2.combined_pitch_offset_semitones - (-22.0)).abs() < 1e-6,
        "通道 2 合成弯音应为成员 -24 与主控 +2 之和即 -22 半音"
    );
    assert_eq!(e1.member_timbre_cc74, 110, "通道 1 音色应独立保持 110");
    assert_eq!(e2.member_timbre_cc74, 20, "通道 2 音色应独立保持 20");
    assert_eq!(e1.member_pressure, 95, "通道 1 触后压力应独立保持 95");
    assert_eq!(e2.member_pressure, 12, "通道 2 触后压力应独立保持 12");
    assert_eq!(e1.master_timbre_cc74, 80, "主控音色应正确透传");
    assert_eq!(e1.master_pressure, 40, "主控压力应正确透传");

    let stolen = assert_ok(
        pool.note_on(MpeZoneKind::Lower, 72, 110, 10),
        "抢占最老通道 1 触发新音符",
    );
    assert_eq!(stolen.channel, n1.channel, "应抢占通道 1");
    let reset_expr = assert_ok(pool.effective_expression(n1.channel), "读取抢占后表达");
    assert_eq!(
        reset_expr.member_pitch_bend, 0,
        "通道被抢占后成员弯音必须复位为 0"
    );
    assert_eq!(
        reset_expr.member_timbre_cc74, 64,
        "通道被抢占后成员音色必须复位为 64"
    );
    assert_eq!(
        reset_expr.member_pressure, 0,
        "通道被抢占后成员触后压力必须复位为 0"
    );
}

#[test]
fn test_voice_stealing_releasing_first_policy() {
    let config = MpeZoneConfig::single_lower(3);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::ReleasingFirst,
        false,
    );
    let mut pool = assert_ok(MpeChannelPool::new(config, policy), "初始化释音优先抢占池");

    assert_ok(
        pool.note_on(MpeZoneKind::Lower, 60, 100, 1),
        "分配音符 60 到通道 1",
    );
    assert_ok(
        pool.note_on(MpeZoneKind::Lower, 64, 100, 2),
        "分配音符 64 到通道 2",
    );
    assert_ok(
        pool.note_on(MpeZoneKind::Lower, 67, 100, 3),
        "分配音符 67 到通道 3",
    );

    assert_ok(
        pool.note_off(MpeZoneKind::Lower, 67, 10),
        "通道 3 转入包络释音态",
    );
    assert_ok(pool.update_voice_level(3, 18), "更新通道 3 衰减电平");

    let outcome = assert_ok(
        pool.note_on(MpeZoneKind::Lower, 72, 110, 20),
        "通道耗尽时触发释音优先抢占",
    );
    assert_eq!(
        outcome.channel, 3,
        "释音优先策略应抢占处于包络释音态的通道 3，而非更老的活跃通道 1"
    );
    let Some(stolen) = outcome.stolen else {
        assert_eq!("存在抢占记录", "未返回抢占记录");
        return;
    };
    assert_eq!(stolen.previous_note, 67, "被抢占的旧音符应为 67");
    assert_eq!(
        stolen.previous_stage_label, "包络释音态",
        "被抢占阶段标签应为简体中文包络释音态"
    );
    assert_eq!(
        stolen.policy_used,
        VoiceStealingPolicy::ReleasingFirst,
        "抢占记录应标注释音优先策略"
    );
}

#[test]
fn test_voice_stealing_quietest_and_oldest_policies() {
    let config = MpeZoneConfig::single_lower(3);
    let quietest_policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::Quietest,
        false,
    );
    let mut quiet_pool = assert_ok(
        MpeChannelPool::new(config.clone(), quietest_policy),
        "初始化最轻音符抢占池",
    );

    assert_ok(
        quiet_pool.note_on(MpeZoneKind::Lower, 60, 110, 1),
        "通道 1 强音",
    );
    assert_ok(
        quiet_pool.note_on(MpeZoneKind::Lower, 64, 40, 2),
        "通道 2 轻音",
    );
    assert_ok(
        quiet_pool.note_on(MpeZoneKind::Lower, 67, 90, 3),
        "通道 3 中音",
    );
    assert_ok(quiet_pool.update_voice_level(3, 15), "通道 3 电平衰减至 15");

    let quiet_steal = assert_ok(
        quiet_pool.note_on(MpeZoneKind::Lower, 72, 100, 10),
        "触发最轻音符抢占",
    );
    assert_eq!(
        quiet_steal.channel, 3,
        "最轻音符策略应选中实时电平最低的通道 3"
    );

    let oldest_policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::Oldest,
        false,
    );
    let mut old_pool = assert_ok(
        MpeChannelPool::new(config, oldest_policy),
        "初始化最老音符抢占池",
    );
    assert_ok(
        old_pool.note_on(MpeZoneKind::Lower, 60, 120, 5),
        "通道 1 时刻 5",
    );
    assert_ok(
        old_pool.note_on(MpeZoneKind::Lower, 64, 10, 8),
        "通道 2 时刻 8",
    );
    assert_ok(
        old_pool.note_on(MpeZoneKind::Lower, 67, 10, 12),
        "通道 3 时刻 12",
    );

    let old_steal = assert_ok(
        old_pool.note_on(MpeZoneKind::Lower, 72, 100, 20),
        "触发最老音符抢占",
    );
    assert_eq!(
        old_steal.channel, 1,
        "最老音符策略应选中分配时刻最早的通道 1"
    );
}

#[test]
fn test_voice_stealing_same_note_retrigger_policy() {
    let config = MpeZoneConfig::single_lower(2);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::SameNoteRetrigger,
        false,
    );
    let mut pool = assert_ok(MpeChannelPool::new(config, policy), "初始化同音重触发池");

    assert_ok(
        pool.note_on(MpeZoneKind::Lower, 60, 100, 1),
        "通道 1 分配音符 60",
    );
    assert_ok(
        pool.note_on(MpeZoneKind::Lower, 64, 100, 2),
        "通道 2 分配音符 64",
    );

    let retrigger = assert_ok(
        pool.note_on(MpeZoneKind::Lower, 64, 120, 10),
        "同音符 64 重触发应优先复用通道 2",
    );
    assert_eq!(
        retrigger.channel, 2,
        "同音重触发策略在池满时必须优先复用同音符所在通道 2"
    );

    assert_ok(
        pool.note_off(MpeZoneKind::Lower, 60, 15),
        "通道 1 转入释音态",
    );
    let fallback = assert_ok(
        pool.note_on(MpeZoneKind::Lower, 71, 100, 20),
        "无同音符时应回退至释音优先抢占通道 1",
    );
    assert_eq!(
        fallback.channel, 1,
        "无同音符匹配时应确定性回退抢占释音态通道 1"
    );
}

#[test]
fn test_sustain_pedal_hold_and_release_reclaim() {
    let config = MpeZoneConfig::dual_zone(2, 2);
    let policy = MpePoolPolicy::new(
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealingPolicy::ReleasingFirst,
        true,
    );
    let mut pool = assert_ok(MpeChannelPool::new(config, policy), "初始化延音测试池");

    assert_ok(
        pool.set_sustain_pedal(MpeZoneKind::Upper, true, 1),
        "踩下上分区延音踏板",
    );
    let u1 = assert_ok(
        pool.note_on(MpeZoneKind::Upper, 72, 100, 2),
        "上分区音符 72",
    );
    let u2 = assert_ok(
        pool.note_on(MpeZoneKind::Upper, 76, 100, 3),
        "上分区音符 76",
    );

    let hold_events = assert_ok(
        pool.note_off(MpeZoneKind::Upper, 72, 10),
        "延音踏板踩下时释放音符 72",
    );
    assert_eq!(hold_events.len(), 1, "应产生 1 条延音保持转换记录");
    assert!(
        hold_events[0].detail.contains("延音踏板保持态"),
        "转换详情应说明进入延音踏板保持态"
    );

    let diag_hold = assert_ok(
        pool.zone_diagnostics(MpeZoneKind::Upper),
        "查询上分区延音诊断",
    );
    assert_eq!(diag_hold.active_count, 1, "上分区活跃数应为 1");
    assert_eq!(diag_hold.sustained_count, 1, "上分区延音保持数应为 1");
    assert!(diag_hold.sustain_pedal_pressed, "延音踏板状态应为踩下");
    assert!(
        diag_hold.summary.contains("上分区通道池状态"),
        "诊断摘要应为简体中文"
    );

    let release_events = assert_ok(
        pool.set_sustain_pedal(MpeZoneKind::Upper, false, 20),
        "抬起上分区延音踏板并自动回收",
    );
    assert_eq!(release_events.len(), 1, "抬起延音踏板应回收 1 个延音复音");
    assert!(
        release_events[0].detail.contains("已直接回收为空闲态"),
        "回收详情应为简体中文"
    );

    let Some(slot_u1) = pool.channel_slot(u1.channel) else {
        assert_eq!("通道存在", "未找到上分区通道槽位");
        return;
    };
    assert!(
        matches!(
            slot_u1.stage,
            VoiceStage::Idle {
                last_released_tick: 20
            }
        ),
        "延音回收后通道应回到空闲态并记录释放时刻 20"
    );

    let Some(slot_u2) = pool.channel_slot(u2.channel) else {
        assert_eq!("通道存在", "未找到上分区通道槽位");
        return;
    };
    assert!(
        matches!(slot_u2.stage, VoiceStage::Active { note: 76, .. }),
        "未松键的音符 76 应不受延音踏板抬起影响"
    );

    let err_not_releasing = assert_err(
        pool.finish_release(u2.channel, 25),
        "对活跃通道执行尾音回收应报错",
    );
    assert_eq!(
        err_not_releasing,
        MpePoolError::ChannelNotReleasing(u2.channel)
    );
}
