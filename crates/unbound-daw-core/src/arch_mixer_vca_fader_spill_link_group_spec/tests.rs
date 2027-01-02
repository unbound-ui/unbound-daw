use super::*;

#[test]
fn test_gain_conversion_roundtrip_and_errors() {
    let lin = match db_to_linear(-6.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((lin - 0.5011872336).abs() < 1e-6);

    let db = match linear_to_db(lin) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((db - (-6.0)).abs() < 1e-6);

    assert_eq!(db_to_linear(-144.0), Ok(0.0));
    assert_eq!(linear_to_db(0.0), Ok(-144.0));
    assert!(db_to_linear(f64::NAN).is_err());
    assert!(linear_to_db(-0.1).is_err());
    assert!(clamp_gain_db(f64::INFINITY).is_err());
    assert!(clamp_pan(f64::NEG_INFINITY).is_err());
}

#[test]
fn test_vca_nested_gain_stacking_and_flags() {
    let mut engine = VcaMixerEngine::new();
    let ch1 = ChannelId(1);
    let ch2 = ChannelId(2);
    let g_drums = VcaGroupId(10);
    let g_band = VcaGroupId(20);

    assert!(
        engine
            .register_channel(
                ch1,
                VcaFaderState::with_gain_db(-3.0).unwrap_or_else(|_| VcaFaderState::unity())
            )
            .is_ok()
    );
    assert!(engine.register_channel(ch2, VcaFaderState::unity()).is_ok());

    let drums = match VcaGroup::new(g_drums, "鼓组".to_string(), LinkFlags::volume_and_mute(), 1)
    {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "创建鼓组失败: {e}");
            return;
        }
    };
    let band = match VcaGroup::new(g_band, "乐队总组".to_string(), LinkFlags::full_console(), 0)
    {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "创建乐队总组失败: {e}");
            return;
        }
    };

    assert!(engine.create_group(drums).is_ok());
    assert!(engine.create_group(band).is_ok());
    assert!(engine.attach_child_group(g_band, g_drums).is_ok());
    assert!(engine.add_channel_member(g_drums, ch1).is_ok());
    assert!(engine.apply_group_delta_db(g_drums, -2.0).is_ok());
    assert!(engine.apply_group_delta_db(g_band, 1.5).is_ok());

    let eff = match engine.effective_channel_state(ch1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "计算有效状态失败: {e}");
            return;
        }
    };
    assert!((eff.vca_offset_db - (-0.5)).abs() < 1e-6);
    assert!((eff.total_gain_db - (-3.5)).abs() < 1e-6);
    assert_eq!(eff.contributing_groups, vec![g_drums, g_band]);

    let mut band_muted = VcaFaderState::unity();
    band_muted.gain_db = 1.5;
    band_muted.muted = true;
    band_muted.soloed = true;
    band_muted.record_armed = true;
    assert!(engine.set_group_state(g_band, band_muted).is_ok());

    let eff_muted = match engine.effective_channel_state(ch1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "计算静音有效状态失败: {e}");
            return;
        }
    };
    assert!(eff_muted.effective_muted);
    assert_eq!(eff_muted.effective_linear, 0.0);
    assert!(eff_muted.effective_soloed);
    assert!(eff_muted.effective_record_armed);

    let all = match engine.all_effective_states() {
        Ok(list) => list,
        Err(e) => {
            assert!(false, "汇总所有状态失败: {e}");
            return;
        }
    };
    assert_eq!(all.len(), 2);
}

#[test]
fn test_cycle_and_nesting_depth_validation() {
    let mut engine = VcaMixerEngine::new();
    for id in 1..=10 {
        if let Ok(g) = VcaGroup::new(
            VcaGroupId(id),
            format!("组{}", id),
            LinkFlags::volume_and_mute(),
            id as u32,
        ) {
            assert!(engine.create_group(g).is_ok());
        }
    }

    assert!(matches!(
        engine.attach_child_group(VcaGroupId(1), VcaGroupId(1)),
        Err(VcaError::SelfMembership(VcaGroupId(1)))
    ));

    assert!(
        engine
            .attach_child_group(VcaGroupId(1), VcaGroupId(2))
            .is_ok()
    );
    assert!(
        engine
            .attach_child_group(VcaGroupId(2), VcaGroupId(3))
            .is_ok()
    );
    assert!(matches!(
        engine.attach_child_group(VcaGroupId(3), VcaGroupId(1)),
        Err(VcaError::CycleDetected { .. })
    ));

    for id in 3..9 {
        assert!(
            engine
                .attach_child_group(VcaGroupId(id), VcaGroupId(id + 1))
                .is_ok()
        );
    }
    assert!(matches!(
        engine.attach_child_group(VcaGroupId(9), VcaGroupId(10)),
        Err(VcaError::MaxNestingExceeded { max_depth: 8 })
    ));
}

#[test]
fn test_spill_expand_collapse_and_exclusive_solo() {
    let mut engine = VcaMixerEngine::new();
    let ch1 = ChannelId(1);
    let ch2 = ChannelId(2);
    let ch3 = ChannelId(3);
    assert!(engine.register_channel(ch1, VcaFaderState::unity()).is_ok());
    assert!(engine.register_channel(ch2, VcaFaderState::unity()).is_ok());
    assert!(engine.register_channel(ch3, VcaFaderState::unity()).is_ok());

    let g1 = VcaGroupId(100);
    let g2 = VcaGroupId(200);
    if let Ok(g) = VcaGroup::new(g1, "人声".to_string(), LinkFlags::volume_and_mute(), 0) {
        assert!(engine.create_group(g).is_ok());
    }
    if let Ok(g) = VcaGroup::new(g2, "吉他".to_string(), LinkFlags::volume_and_mute(), 1) {
        assert!(engine.create_group(g).is_ok());
    }
    assert!(engine.add_channel_member(g1, ch1).is_ok());
    assert!(engine.add_channel_member(g2, ch2).is_ok());

    let collapsed = engine.spill_snapshot(&[ch1, ch2, ch3]);
    assert_eq!(
        collapsed.entries,
        vec![
            SpillEntry::VcaHeader {
                group_id: g1,
                depth: 0,
                expanded: false,
            },
            SpillEntry::VcaHeader {
                group_id: g2,
                depth: 0,
                expanded: false,
            },
            SpillEntry::ChannelStrip {
                channel_id: ch1,
                owner_group: None,
                depth: 0,
            },
            SpillEntry::ChannelStrip {
                channel_id: ch2,
                owner_group: None,
                depth: 0,
            },
            SpillEntry::ChannelStrip {
                channel_id: ch3,
                owner_group: None,
                depth: 0,
            },
        ]
    );

    assert!(engine.set_spill_mode(g1, SpillMode::Expanded).is_ok());
    assert!(engine.set_spill_mode(g2, SpillMode::ExclusiveSolo).is_ok());
    assert_eq!(
        engine.group(g1).map(|g| g.spill_mode),
        Some(SpillMode::Collapsed)
    );
    assert_eq!(
        engine.group(g2).map(|g| g.spill_mode),
        Some(SpillMode::ExclusiveSolo)
    );

    let exclusive = engine.spill_snapshot(&[ch1, ch2, ch3]);
    assert!(exclusive.entries.contains(&SpillEntry::ChannelStrip {
        channel_id: ch2,
        owner_group: Some(g2),
        depth: 1,
    }));
}

#[test]
fn test_coalesce_group_into_members() {
    let mut engine = VcaMixerEngine::new();
    let ch1 = ChannelId(1);
    assert!(
        engine
            .register_channel(
                ch1,
                VcaFaderState::with_gain_db(-2.0).unwrap_or_else(|_| VcaFaderState::unity())
            )
            .is_ok()
    );
    let g1 = VcaGroupId(10);
    if let Ok(g) = VcaGroup::new(g1, "弦乐".to_string(), LinkFlags::volume_and_mute(), 0) {
        assert!(engine.create_group(g).is_ok());
    }
    assert!(engine.add_channel_member(g1, ch1).is_ok());
    assert!(engine.apply_group_delta_db(g1, -4.0).is_ok());

    let affected = match engine.coalesce_group_into_members(g1) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "合并增益失败: {e}");
            return;
        }
    };
    assert_eq!(affected, 1);
    assert_eq!(engine.group(g1).map(|g| g.state.gain_db), Some(0.0));
    let eff = match engine.effective_channel_state(ch1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "读取合并后状态失败: {e}");
            return;
        }
    };
    assert!((eff.base_gain_db - (-6.0)).abs() < 1e-6);
    assert!((eff.total_gain_db - (-6.0)).abs() < 1e-6);
}

#[test]
fn test_automation_merge_modes_and_coalesce() {
    let ch_lane = match AutomationLane::new(vec![
        AutomationPoint {
            tick: 0,
            value_db: 0.0,
        },
        AutomationPoint {
            tick: 100,
            value_db: -6.0,
        },
        AutomationPoint {
            tick: 200,
            value_db: -6.0,
        },
    ]) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "构建通道自动化失败: {e}");
            return;
        }
    };
    let vca_lane = match AutomationLane::new(vec![
        AutomationPoint {
            tick: 0,
            value_db: 2.0,
        },
        AutomationPoint {
            tick: 50,
            value_db: 2.0,
        },
        AutomationPoint {
            tick: 200,
            value_db: 4.0,
        },
    ]) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "构建 VCA 自动化失败: {e}");
            return;
        }
    };

    let additive = match merge_automation(&ch_lane, &[&vca_lane], AutomationMergeMode::AdditiveDb) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "AdditiveDb 合并失败: {e}");
            return;
        }
    };
    assert!((additive.sample_at(0) - 2.0).abs() < 1e-6);
    assert!((additive.sample_at(100) - (-4.0 + 2.0 / 3.0)).abs() < 1e-6);
    assert!((additive.sample_at(200) - (-2.0)).abs() < 1e-6);

    let clamped = match merge_automation(&ch_lane, &[&vca_lane], AutomationMergeMode::ClampToUnity)
    {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "ClampToUnity 合并失败: {e}");
            return;
        }
    };
    assert!(clamped.sample_at(0) <= 0.0);

    let mult = match merge_automation(&ch_lane, &[&vca_lane], AutomationMergeMode::MultiplyLinear) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "MultiplyLinear 合并失败: {e}");
            return;
        }
    };
    assert!((mult.sample_at(200) - (-2.0)).abs() < 1e-5);

    let replaced =
        match merge_automation(&ch_lane, &[&vca_lane], AutomationMergeMode::ReplaceWithVca) {
            Ok(l) => l,
            Err(e) => {
                assert!(false, "ReplaceWithVca 合并失败: {e}");
                return;
            }
        };
    assert!((replaced.sample_at(200) - 4.0).abs() < 1e-6);

    let invalid = AutomationLane::new(vec![
        AutomationPoint {
            tick: 100,
            value_db: 0.0,
        },
        AutomationPoint {
            tick: 50,
            value_db: 0.0,
        },
    ]);
    assert!(matches!(
        invalid,
        Err(VcaError::InvalidTimestamp {
            prev_tick: 100,
            next_tick: 50
        })
    ));
}

#[test]
fn test_engine_merge_channel_automation_and_chinese_errors() {
    let mut engine = VcaMixerEngine::new();
    let ch1 = ChannelId(1);
    let g1 = VcaGroupId(10);
    assert!(engine.register_channel(ch1, VcaFaderState::unity()).is_ok());
    if let Ok(g) = VcaGroup::new(g1, "铜管".to_string(), LinkFlags::volume_and_mute(), 0) {
        assert!(engine.create_group(g).is_ok());
    }
    assert!(engine.add_channel_member(g1, ch1).is_ok());
    if let Ok(lane) = AutomationLane::new(vec![
        AutomationPoint {
            tick: 0,
            value_db: 0.0,
        },
        AutomationPoint {
            tick: 100,
            value_db: -3.0,
        },
    ]) {
        assert!(engine.set_channel_automation(ch1, lane).is_ok());
    }
    if let Ok(lane) = AutomationLane::new(vec![
        AutomationPoint {
            tick: 0,
            value_db: -2.0,
        },
        AutomationPoint {
            tick: 100,
            value_db: -2.0,
        },
    ]) {
        assert!(engine.set_group_automation(g1, lane).is_ok());
    }
    let merged = match engine.merge_channel_automation(ch1, AutomationMergeMode::AdditiveDb) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "引擎自动化合并失败: {e}");
            return;
        }
    };
    assert!((merged.sample_at(0) - (-2.0)).abs() < 1e-6);
    assert!((merged.sample_at(100) - (-5.0)).abs() < 1e-6);

    let msg = format!("{}", VcaError::EmptyGroupName);
    assert!(msg.contains("不能为空"));
    let empty_err = VcaGroup::new(
        VcaGroupId(999),
        "   ".to_string(),
        LinkFlags::volume_and_mute(),
        0,
    );
    assert_eq!(empty_err, Err(VcaError::EmptyGroupName));
}
