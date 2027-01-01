use super::{
    AutomationLane, ChannelId, ChannelKind, CoalescePolicy, GainDb, MuteSoloState, SendId,
    SendSlot, SendTapPoint, VcaGroupEngine, VcaSpecError,
};

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn gain_db_validation_clamping_and_linear_conversion() {
    assert!(matches!(
        GainDb::from_db(f64::NAN),
        Err(VcaSpecError::InvalidGainValue { .. })
    ));
    assert!(matches!(
        GainDb::from_db(f64::INFINITY),
        Err(VcaSpecError::InvalidGainValue { .. })
    ));

    let Ok(high) = GainDb::from_db(18.5) else {
        assert!(false, "正值增益构造不应失败");
        return;
    };
    assert!(approx_eq(high.as_db(), 12.0));
    assert!(!high.is_silent());

    let Ok(floor_silent) = GainDb::from_db(-150.0) else {
        assert!(false, "极小负增益应钳位为负无穷");
        return;
    };
    assert!(floor_silent.is_silent());
    assert!(approx_eq(floor_silent.to_linear(), 0.0));

    let unity = GainDb::unity();
    assert!(approx_eq(unity.to_linear(), 1.0));
    let neg_inf = GainDb::neg_inf();
    assert!(neg_inf.is_silent());
}

#[test]
fn channel_registration_and_error_display_are_simplified_chinese() {
    let mut engine = VcaGroupEngine::new();
    let empty_err = engine.add_channel(
        ChannelId(1),
        "   ",
        ChannelKind::AudioTrack,
        GainDb::unity(),
    );
    let Err(err) = empty_err else {
        assert!(false, "空名称应返回错误");
        return;
    };
    assert!(err.to_string().contains("通道名称不能为空"));

    assert!(
        engine
            .add_channel(
                ChannelId(1),
                "底鼓",
                ChannelKind::AudioTrack,
                GainDb::unity()
            )
            .is_ok()
    );

    let dup = engine.add_channel(
        ChannelId(1),
        "底鼓重复",
        ChannelKind::AudioTrack,
        GainDb::unity(),
    );
    let Err(dup_err) = dup else {
        assert!(false, "重复通道应返回错误");
        return;
    };
    assert!(dup_err.to_string().contains("已存在"));

    let missing = engine.channel(ChannelId(99));
    let Err(missing_err) = missing else {
        assert!(false, "不存在通道应返回错误");
        return;
    };
    assert!(missing_err.to_string().contains("未找到"));

    let trim_err = engine.set_trim(ChannelId(1), 30.0, true);
    let Err(t_err) = trim_err else {
        assert!(false, "超范围微调应返回错误");
        return;
    };
    assert!(t_err.to_string().contains("超出允许范围"));

    let not_vca = engine.attach_member(ChannelId(1), ChannelId(1));
    let Err(nv_err) = not_vca else {
        assert!(false, "非主控轨绑定应返回错误");
        return;
    };
    assert!(nv_err.to_string().contains("不是主控编组轨"));
}

#[test]
fn nested_vca_dag_cycle_detection_and_diamond_deduplication() {
    let mut engine = VcaGroupEngine::new();
    let vca_master = ChannelId(100);
    let vca_drums = ChannelId(101);
    let vca_perc = ChannelId(102);
    let track_kick = ChannelId(1);

    assert!(
        engine
            .add_channel(
                vca_master,
                "总控编组",
                ChannelKind::VcaMaster,
                GainDb::clamped(-3.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                vca_drums,
                "鼓组编组",
                ChannelKind::VcaMaster,
                GainDb::clamped(-2.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                vca_perc,
                "打击乐编组",
                ChannelKind::VcaMaster,
                GainDb::clamped(1.5)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track_kick,
                "底鼓轨",
                ChannelKind::AudioTrack,
                GainDb::clamped(-6.0)
            )
            .is_ok()
    );

    let self_err = engine.attach_member(vca_master, vca_master);
    let Err(s_err) = self_err else {
        assert!(false, "自环绑定应失败");
        return;
    };
    assert!(s_err.to_string().contains("自身成员"));

    assert!(engine.attach_member(vca_master, vca_drums).is_ok());
    assert!(engine.attach_member(vca_master, vca_perc).is_ok());
    assert!(engine.attach_member(vca_drums, track_kick).is_ok());
    assert!(engine.attach_member(vca_perc, track_kick).is_ok());

    let cycle_res = engine.attach_member(vca_drums, vca_master);
    let Err(cycle_err) = cycle_res else {
        assert!(false, "环路绑定必须被拒绝");
        return;
    };
    assert!(matches!(cycle_err, VcaSpecError::CycleDetected { .. }));
    assert!(cycle_err.to_string().contains("环路"));
    assert!(engine.validate_acyclic().is_ok());

    assert!(engine.set_trim(track_kick, 0.5, true).is_ok());
    let Ok(breakdown) = engine.resolve_effective_gain(track_kick) else {
        assert!(false, "有效增益解析不应失败");
        return;
    };
    assert_eq!(breakdown.ancestor_vca_contributions.len(), 3);
    assert!(approx_eq(breakdown.total_vca_offset_db, -3.5));
    assert!(approx_eq(breakdown.trim_offset_db, 0.5));
    assert!(approx_eq(breakdown.unclamped_db, -9.0));
    assert!(approx_eq(breakdown.effective_db.as_db(), -9.0));
    assert!(!breakdown.was_clamped_high);
    assert!(!breakdown.was_clamped_silent);

    assert!(engine.set_trim(track_kick, 0.5, false).is_ok());
    let Ok(no_trim) = engine.resolve_effective_gain(track_kick) else {
        assert!(false, "关闭微调后的增益解析不应失败");
        return;
    };
    assert!(approx_eq(no_trim.trim_offset_db, 0.0));
    assert!(approx_eq(no_trim.effective_db.as_db(), -9.5));
}

#[test]
fn gain_clamping_high_ceiling_and_neg_inf_propagation() {
    let mut engine = VcaGroupEngine::new();
    let vca = ChannelId(10);
    let track = ChannelId(1);

    assert!(
        engine
            .add_channel(
                vca,
                "人声主控",
                ChannelKind::VcaMaster,
                GainDb::clamped(10.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track,
                "主唱轨",
                ChannelKind::AudioTrack,
                GainDb::clamped(6.0)
            )
            .is_ok()
    );
    assert!(engine.attach_member(vca, track).is_ok());
    assert!(engine.set_trim(track, 3.0, true).is_ok());

    let Ok(clamped_high) = engine.resolve_effective_gain(track) else {
        assert!(false, "上限钳位解析失败");
        return;
    };
    assert!(clamped_high.was_clamped_high);
    assert!(!clamped_high.was_clamped_silent);
    assert!(approx_eq(clamped_high.unclamped_db, 19.0));
    assert!(approx_eq(clamped_high.effective_db.as_db(), 12.0));

    assert!(engine.set_fader_db(vca, GainDb::neg_inf()).is_ok());
    let Ok(silent_res) = engine.resolve_effective_gain(track) else {
        assert!(false, "负无穷传播解析失败");
        return;
    };
    assert!(silent_res.was_clamped_silent);
    assert!(silent_res.effective_db.is_silent());
}

#[test]
fn post_fader_send_linkage_and_pre_fader_exemption() {
    let mut engine = VcaGroupEngine::new();
    let vca = ChannelId(20);
    let track = ChannelId(2);

    assert!(
        engine
            .add_channel(
                vca,
                "吉他编组",
                ChannelKind::VcaMaster,
                GainDb::clamped(-4.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track,
                "电吉他",
                ChannelKind::AudioTrack,
                GainDb::clamped(-3.0)
            )
            .is_ok()
    );
    assert!(engine.attach_member(vca, track).is_ok());
    assert!(engine.set_trim(track, 1.0, true).is_ok());

    let pre_send = SendSlot::new(SendId(1), SendTapPoint::PreFader, GainDb::clamped(-6.0));
    let post_send = SendSlot::new(SendId(2), SendTapPoint::PostFader, GainDb::clamped(-6.0));
    assert!(engine.add_send(track, pre_send.clone()).is_ok());
    assert!(engine.add_send(track, post_send).is_ok());

    let dup_send = engine.add_send(track, pre_send);
    let Err(ds_err) = dup_send else {
        assert!(false, "重复发送槽应报错");
        return;
    };
    assert!(ds_err.to_string().contains("发送槽"));

    let missing_send = engine.set_send_muted(track, SendId(999), true);
    let Err(ms_err) = missing_send else {
        assert!(false, "不存在发送槽应报错");
        return;
    };
    assert!(ms_err.to_string().contains("未找到发送槽"));

    assert!(
        engine
            .set_mute_solo(
                vca,
                MuteSoloState {
                    muted: true,
                    ..MuteSoloState::default()
                }
            )
            .is_ok()
    );

    let Ok(sends) = engine.resolve_send_levels(track) else {
        assert!(false, "发送电平解析失败");
        return;
    };
    assert_eq!(sends.len(), 2);

    assert_eq!(sends[0].send_id, SendId(1));
    assert_eq!(sends[0].tap_point, SendTapPoint::PreFader);
    assert!(approx_eq(sends[0].vca_applied_offset_db, 0.0));
    assert!(approx_eq(sends[0].effective_level_db.as_db(), -6.0));
    assert!(!sends[0].effectively_muted);

    assert_eq!(sends[1].send_id, SendId(2));
    assert_eq!(sends[1].tap_point, SendTapPoint::PostFader);
    assert!(approx_eq(sends[1].vca_applied_offset_db, -3.0));
    assert!(approx_eq(sends[1].effective_level_db.as_db(), -9.0));
    assert!(sends[1].effectively_muted);

    assert!(engine.set_send_muted(track, SendId(1), true).is_ok());
    let Ok(sends_at) = engine.resolve_send_levels_at(track, 0) else {
        assert!(false, "按时刻解析发送电平失败");
        return;
    };
    assert!(sends_at[0].effectively_muted);
}

#[test]
fn vca_mute_solo_linkage_and_member_independent_overrides() {
    let mut engine = VcaGroupEngine::new();
    let vca = ChannelId(30);
    let track_a = ChannelId(3);
    let track_b = ChannelId(4);
    let track_aux = ChannelId(5);

    assert!(
        engine
            .add_channel(vca, "弦乐编组", ChannelKind::VcaMaster, GainDb::unity())
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track_a,
                "第一小提琴",
                ChannelKind::AudioTrack,
                GainDb::unity()
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(track_b, "大提琴", ChannelKind::AudioTrack, GainDb::unity())
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track_aux,
                "节拍器",
                ChannelKind::AudioTrack,
                GainDb::unity()
            )
            .is_ok()
    );
    assert!(engine.attach_member(vca, track_a).is_ok());
    assert!(engine.attach_member(vca, track_b).is_ok());

    assert!(
        engine
            .set_mute_solo(
                vca,
                MuteSoloState {
                    muted: true,
                    soloed: true,
                    ..MuteSoloState::default()
                }
            )
            .is_ok()
    );
    assert!(
        engine
            .set_mute_solo(
                track_b,
                MuteSoloState {
                    independent_mute_override: true,
                    independent_solo_override: true,
                    ..MuteSoloState::default()
                }
            )
            .is_ok()
    );
    assert!(
        engine
            .set_mute_solo(
                track_aux,
                MuteSoloState {
                    solo_safe: true,
                    ..MuteSoloState::default()
                }
            )
            .is_ok()
    );

    let Ok(ms_a) = engine.resolve_mute_solo(track_a) else {
        assert!(false, "轨道 A 静音独奏解析失败");
        return;
    };
    assert!(ms_a.muted_by_vca);
    assert!(ms_a.soloed_by_vca);
    assert!(ms_a.effectively_soloed);
    assert!(ms_a.effectively_muted);
    assert!(!ms_a.override_applied);

    let Ok(ms_b) = engine.resolve_mute_solo(track_b) else {
        assert!(false, "轨道 B 静音独奏解析失败");
        return;
    };
    assert!(!ms_b.muted_by_vca);
    assert!(!ms_b.soloed_by_vca);
    assert!(!ms_b.effectively_soloed);
    assert!(ms_b.muted_by_other_solo);
    assert!(ms_b.effectively_muted);
    assert!(ms_b.override_applied);

    let Ok(ms_aux) = engine.resolve_mute_solo(track_aux) else {
        assert!(false, "轨道 Aux 静音独奏解析失败");
        return;
    };
    assert!(!ms_aux.muted_by_other_solo);
    assert!(!ms_aux.effectively_muted);
}

#[test]
fn vca_spill_view_and_dynamic_membership_refresh() {
    let mut engine = VcaGroupEngine::new();
    let vca_top = ChannelId(40);
    let vca_sub = ChannelId(41);
    let track_1 = ChannelId(6);
    let track_2 = ChannelId(7);

    assert!(
        engine
            .add_channel(vca_top, "全组编组", ChannelKind::VcaMaster, GainDb::unity())
            .is_ok()
    );
    assert!(
        engine
            .add_channel(vca_sub, "子编组", ChannelKind::VcaMaster, GainDb::unity())
            .is_ok()
    );
    assert!(
        engine
            .add_channel(track_1, "轨道一", ChannelKind::AudioTrack, GainDb::unity())
            .is_ok()
    );
    assert!(
        engine
            .add_channel(track_2, "轨道二", ChannelKind::AudioTrack, GainDb::unity())
            .is_ok()
    );
    assert!(engine.attach_member(vca_top, vca_sub).is_ok());
    assert!(engine.attach_member(vca_sub, track_1).is_ok());

    let Ok(spill_direct) = engine.activate_spill(vca_top, false) else {
        assert!(false, "展开直属成员失败");
        return;
    };
    assert_eq!(spill_direct.visible_channels, vec![vca_top, vca_sub]);

    let Ok(spill_nested) = engine.activate_spill(vca_top, true) else {
        assert!(false, "展开嵌套成员失败");
        return;
    };
    assert_eq!(
        spill_nested.visible_channels,
        vec![vca_top, track_1, vca_sub]
    );

    assert!(engine.attach_member(vca_sub, track_2).is_ok());
    assert_eq!(
        engine.spill_state().visible_channels,
        vec![vca_top, track_1, track_2, vca_sub]
    );

    let Ok(detached) = engine.detach_member(vca_sub, track_2) else {
        assert!(false, "解绑成员失败");
        return;
    };
    assert!(detached);
    assert_eq!(
        engine.spill_state().visible_channels,
        vec![vca_top, track_1, vca_sub]
    );

    engine.clear_spill();
    assert!(engine.spill_state().active_vca.is_none());
    assert!(engine.spill_state().visible_channels.is_empty());
}

#[test]
fn vca_coalesce_preserves_automation_and_static_gain_losslessly() {
    let mut engine = VcaGroupEngine::new();
    let vca = ChannelId(50);
    let track_1 = ChannelId(8);
    let track_2 = ChannelId(9);

    assert!(
        engine
            .add_channel(
                vca,
                "合成器编组",
                ChannelKind::VcaMaster,
                GainDb::clamped(-3.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track_1,
                "主旋律合成器",
                ChannelKind::AudioTrack,
                GainDb::clamped(-4.0)
            )
            .is_ok()
    );
    assert!(
        engine
            .add_channel(
                track_2,
                "铺底合成器",
                ChannelKind::AudioTrack,
                GainDb::clamped(-8.0)
            )
            .is_ok()
    );
    assert!(engine.attach_member(vca, track_1).is_ok());
    assert!(engine.attach_member(vca, track_2).is_ok());

    assert!(engine.set_trim(track_1, 1.5, true).is_ok());
    assert!(
        engine
            .set_automation_point(vca, 0, GainDb::clamped(0.0))
            .is_ok()
    );
    assert!(
        engine
            .set_automation_point(vca, 100, GainDb::clamped(-6.0))
            .is_ok()
    );
    assert!(
        engine
            .set_automation_point(track_1, 0, GainDb::clamped(-2.0))
            .is_ok()
    );
    assert!(
        engine
            .set_automation_point(track_1, 50, GainDb::clamped(-4.0))
            .is_ok()
    );
    assert!(
        engine
            .set_automation_point(track_1, 100, GainDb::clamped(-2.0))
            .is_ok()
    );

    let sample_ticks = [0_u64, 25, 50, 75, 100];
    let mut before_t1 = Vec::new();
    let mut before_t2 = Vec::new();
    for tick in sample_ticks {
        let Ok(g1) = engine.resolve_effective_gain_at(track_1, tick) else {
            assert!(false, "合并前轨道一采样失败");
            return;
        };
        let Ok(g2) = engine.resolve_effective_gain_at(track_2, tick) else {
            assert!(false, "合并前轨道二采样失败");
            return;
        };
        before_t1.push(g1.effective_db.as_db());
        before_t2.push(g2.effective_db.as_db());
    }
    let Ok(before_static_1) = engine.resolve_effective_gain(track_1) else {
        assert!(false, "合并前静态采样失败");
        return;
    };

    let policy = CoalescePolicy {
        detach_members_after_coalesce: true,
        include_nested_vca_members: false,
        absorb_trim_into_fader: true,
    };
    let Ok(report) = engine.coalesce_vca(vca, policy) else {
        assert!(false, "编组合并回写失败");
        return;
    };

    assert_eq!(report.vca_id, vca);
    assert!(approx_eq(report.vca_previous_fader_db.as_db(), -3.0));
    assert_eq!(report.vca_previous_automation_points, 2);
    assert_eq!(report.affected_members.len(), 2);
    assert_eq!(report.affected_members[0].clamped_points, 0);

    let Ok(vca_after) = engine.channel(vca) else {
        assert!(false, "合并后读取主控轨失败");
        return;
    };
    assert!(approx_eq(vca_after.fader_db.as_db(), 0.0));
    assert!(vca_after.automation.is_empty());

    let Ok(after_static_1) = engine.resolve_effective_gain(track_1) else {
        assert!(false, "合并后静态采样失败");
        return;
    };
    assert!(approx_eq(
        before_static_1.effective_db.as_db(),
        after_static_1.effective_db.as_db()
    ));

    for (idx, tick) in sample_ticks.into_iter().enumerate() {
        let Ok(g1) = engine.resolve_effective_gain_at(track_1, tick) else {
            assert!(false, "合并后轨道一采样失败");
            return;
        };
        let Ok(g2) = engine.resolve_effective_gain_at(track_2, tick) else {
            assert!(false, "合并后轨道二采样失败");
            return;
        };
        assert!(approx_eq(before_t1[idx], g1.effective_db.as_db()));
        assert!(approx_eq(before_t2[idx], g2.effective_db.as_db()));
    }

    let Ok(ancestors_after) = engine.ancestors_of(track_1) else {
        assert!(false, "合并后查询祖先失败");
        return;
    };
    assert!(ancestors_after.is_empty());
}

#[test]
fn automation_lane_interpolation_handles_neg_inf_and_boundaries() {
    let mut lane = AutomationLane::new();
    assert!(lane.is_empty());
    assert!(lane.sample_at(10).is_none());

    lane.set_point(10, GainDb::neg_inf());
    lane.set_point(30, GainDb::clamped(0.0));
    assert_eq!(lane.len(), 2);

    let Some(before) = lane.sample_at(0) else {
        assert!(false, "边界前采样不应为空");
        return;
    };
    assert!(before.is_silent());

    let Some(mid) = lane.sample_at(20) else {
        assert!(false, "中点插值不应为空");
        return;
    };
    assert!(approx_eq(mid.as_db(), -72.0));

    let Some(after) = lane.sample_at(50) else {
        assert!(false, "边界后采样不应为空");
        return;
    };
    assert!(approx_eq(after.as_db(), 0.0));
}
