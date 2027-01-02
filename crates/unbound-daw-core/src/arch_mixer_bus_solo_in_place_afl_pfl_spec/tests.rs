use super::*;

fn build_standard_studio_graph(config: SoloConsoleConfig) -> MixerSoloGraph {
    let mut graph = MixerSoloGraph::new(config);

    let channels = [
        ChannelNode::new(ChannelId(100), "主母带", ChannelKind::MasterBus, None),
        ChannelNode::new(
            ChannelId(101),
            "控制室监听",
            ChannelKind::ControlRoomMonitor,
            None,
        ),
        ChannelNode::new(
            ChannelId(20),
            "总混音编组",
            ChannelKind::GroupBus,
            Some(ChannelId(100)),
        ),
        ChannelNode::new(
            ChannelId(10),
            "鼓组子编组",
            ChannelKind::GroupBus,
            Some(ChannelId(20)),
        ),
        ChannelNode::new(
            ChannelId(11),
            "贝斯子编组",
            ChannelKind::GroupBus,
            Some(ChannelId(20)),
        ),
        ChannelNode::new(
            ChannelId(30),
            "大厅混响返回",
            ChannelKind::AuxReturn,
            Some(ChannelId(20)),
        ),
        ChannelNode::new(
            ChannelId(31),
            "耳机监听母线",
            ChannelKind::AuxReturn,
            Some(ChannelId(100)),
        ),
        ChannelNode::new(
            ChannelId(1),
            "底鼓",
            ChannelKind::AudioTrack,
            Some(ChannelId(10)),
        ),
        ChannelNode::new(
            ChannelId(2),
            "军鼓",
            ChannelKind::AudioTrack,
            Some(ChannelId(10)),
        ),
        ChannelNode::new(
            ChannelId(3),
            "电贝斯",
            ChannelKind::InstrumentTrack,
            Some(ChannelId(11)),
        ),
    ];

    for mut ch in channels {
        if ch.id == ChannelId(1) {
            ch.fader_db = -3.0;
        }
        if ch.id == ChannelId(2) {
            ch.fader_db = -4.5;
        }
        if ch.id == ChannelId(3) {
            ch.fader_db = -6.0;
        }
        let add_res = graph.add_channel(ch);
        assert!(add_res.is_ok());
    }

    let sends = [
        SendRoute::new(
            SendId(1),
            ChannelId(2),
            ChannelId(30),
            SendTapPoint::PostFader,
        ),
        SendRoute::new(
            SendId(2),
            ChannelId(3),
            ChannelId(30),
            SendTapPoint::PostFader,
        ),
        SendRoute::new(
            SendId(3),
            ChannelId(3),
            ChannelId(31),
            SendTapPoint::PreFader,
        ),
        SendRoute::new(
            SendId(4),
            ChannelId(1),
            ChannelId(31),
            SendTapPoint::PreMutePreFader,
        ),
    ];

    for send in sends {
        let add_res = graph.add_send(send);
        assert!(add_res.is_ok());
    }

    graph
}

#[test]
fn sip_multi_level_group_and_aux_auto_solo_safe_resolution() {
    let mut graph = build_standard_studio_graph(SoloConsoleConfig::default());
    let toggle = graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(2),
        activate: true,
        override_policy: None,
    });
    assert!(toggle.is_ok());

    let res = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算不应失败：{}", err);
            return;
        }
    };

    assert_eq!(res.listen_mode, SoloListenMode::SoloInPlace);
    assert!(res.monitor_bus.main_mix_affected_by_solo);
    assert_eq!(
        res.monitor_bus.feed_source,
        MonitorFeedSource::MainMasterMix
    );

    let snare = res.channels.get(&ChannelId(2));
    assert!(snare.is_some_and(|s| s.main_mix_audible && s.is_soloed));

    let kick = res.channels.get(&ChannelId(1));
    assert!(kick.is_some_and(|s| {
        !s.main_mix_audible && s.main_mix_mute_reason == ChannelMuteReason::SipMutedByOtherSolo
    }));

    let bass = res.channels.get(&ChannelId(3));
    assert!(bass.is_some_and(|s| {
        !s.main_mix_audible && s.main_mix_mute_reason == ChannelMuteReason::SipMutedByOtherSolo
    }));

    let drum_bus = res.channels.get(&ChannelId(10));
    assert!(drum_bus.is_some_and(|s| {
        s.main_mix_audible
            && s.is_solo_safe
            && s.solo_safe_origins
                .contains(&SoloSafeOrigin::AutoUpstreamAncestor)
    }));

    let mix_bus = res.channels.get(&ChannelId(20));
    assert!(mix_bus.is_some_and(|s| s.main_mix_audible && s.is_solo_safe));

    let master = res.channels.get(&ChannelId(100));
    assert!(master.is_some_and(|s| {
        s.main_mix_audible
            && s.is_solo_safe
            && s.solo_safe_origins
                .contains(&SoloSafeOrigin::AutoMasterProtection)
    }));

    let reverb = res.channels.get(&ChannelId(30));
    assert!(reverb.is_some_and(|s| {
        s.main_mix_audible
            && s.is_solo_safe
            && s.solo_safe_origins
                .contains(&SoloSafeOrigin::AutoDownstreamReturn)
    }));

    let snare_reverb_send = res.sends.get(&SendId(1));
    assert!(
        snare_reverb_send
            .is_some_and(|s| { s.send_passes_signal && s.verdict == SendMuteVerdict::Active })
    );

    let bass_reverb_send = res.sends.get(&SendId(2));
    assert!(bass_reverb_send.is_some_and(|s| {
        !s.send_passes_signal && s.verdict == SendMuteVerdict::MutedBySourceSipCut
    }));
}

#[test]
fn sip_soloing_group_bus_preserves_upstream_contributors() {
    let mut graph = build_standard_studio_graph(SoloConsoleConfig::default());
    let toggle = graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(10),
        activate: true,
        override_policy: None,
    });
    assert!(toggle.is_ok());

    let res = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算编组独奏失败：{}", err);
            return;
        }
    };

    assert!(res.solo_contributors.contains(&ChannelId(1)));
    assert!(res.solo_contributors.contains(&ChannelId(2)));
    assert!(!res.solo_contributors.contains(&ChannelId(3)));

    assert!(
        res.channels
            .get(&ChannelId(1))
            .is_some_and(|s| s.main_mix_audible && s.is_solo_contributor)
    );
    assert!(
        res.channels
            .get(&ChannelId(2))
            .is_some_and(|s| s.main_mix_audible && s.is_solo_contributor)
    );
    assert!(
        res.channels
            .get(&ChannelId(3))
            .is_some_and(|s| !s.main_mix_audible)
    );
}

#[test]
fn afl_and_pfl_modes_are_non_destructive_to_main_mix() {
    let mut cfg = SoloConsoleConfig::default();
    cfg.listen_mode = SoloListenMode::AfterFaderListen;
    let mut graph = build_standard_studio_graph(cfg);

    assert!(
        graph
            .apply_solo_toggle(SoloToggleEvent {
                channel: ChannelId(1),
                activate: true,
                override_policy: None,
            })
            .is_ok()
    );

    let afl_res = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "AFL 解算失败：{}", err);
            return;
        }
    };

    assert!(!afl_res.monitor_bus.main_mix_affected_by_solo);
    assert_eq!(
        afl_res.monitor_bus.feed_source,
        MonitorFeedSource::AflSoloBus
    );
    assert!(
        afl_res
            .monitor_bus
            .solo_bus_active_channels
            .contains(&ChannelId(1))
    );
    assert!(
        afl_res
            .channels
            .get(&ChannelId(3))
            .is_some_and(|s| s.main_mix_audible)
    );
    assert!(afl_res.channels.get(&ChannelId(1)).is_some_and(|s| {
        s.solo_bus_tap == Some(SoloBusTapKind::PostFaderStereo)
            && s.effective_solo_bus_gain_db == Some(-3.0)
    }));

    assert!(graph.set_user_mute(ChannelId(1), true).is_ok());
    let afl_muted = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "AFL 静音解算失败：{}", err);
            return;
        }
    };
    assert!(
        !afl_muted
            .monitor_bus
            .solo_bus_active_channels
            .contains(&ChannelId(1))
    );

    let switch = graph.switch_listen_mode(SoloListenMode::PreFaderListen);
    assert!(!switch.main_mix_muting_changed);

    let pfl_res = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "PFL 解算失败：{}", err);
            return;
        }
    };

    assert!(!pfl_res.monitor_bus.main_mix_affected_by_solo);
    assert_eq!(
        pfl_res.monitor_bus.feed_source,
        MonitorFeedSource::PflSoloBus
    );
    assert!(
        pfl_res
            .monitor_bus
            .solo_bus_active_channels
            .contains(&ChannelId(1))
    );
    assert!(pfl_res.channels.get(&ChannelId(1)).is_some_and(|s| {
        s.solo_bus_tap == Some(SoloBusTapKind::PreFaderMonoSum)
            && s.effective_solo_bus_gain_db == Some(0.0)
            && !s.main_mix_audible
    }));
}

#[test]
fn exclusive_and_additive_policy_switching_and_overrides() {
    let mut cfg = SoloConsoleConfig::default();
    cfg.selection_policy = SoloSelectionPolicy::Exclusive;
    let mut graph = build_standard_studio_graph(cfg);

    let t1 = graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(1),
        activate: true,
        override_policy: None,
    });
    assert!(t1.is_ok());
    assert_eq!(graph.active_solos(), BTreeSet::from([ChannelId(1)]));

    let t2 = match graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(2),
        activate: true,
        override_policy: None,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "互斥切换失败：{}", err);
            return;
        }
    };
    assert_eq!(t2.current_soloed, BTreeSet::from([ChannelId(2)]));
    assert_eq!(t2.cleared_solos, BTreeSet::from([ChannelId(1)]));

    let t3 = match graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(3),
        activate: true,
        override_policy: Some(SoloSelectionPolicy::Additive),
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "临时叠加覆盖失败：{}", err);
            return;
        }
    };
    assert_eq!(
        t3.current_soloed,
        BTreeSet::from([ChannelId(2), ChannelId(3)])
    );

    let sw_add = graph.switch_selection_policy(SoloSelectionPolicy::Additive, None);
    assert!(sw_add.is_ok());
    assert_eq!(
        graph.active_solos(),
        BTreeSet::from([ChannelId(2), ChannelId(3)])
    );

    let sw_excl =
        match graph.switch_selection_policy(SoloSelectionPolicy::Exclusive, Some(ChannelId(3))) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "切换回互斥模式失败：{}", err);
                return;
            }
        };
    assert_eq!(sw_excl.current_soloed, BTreeSet::from([ChannelId(3)]));
    assert_eq!(sw_excl.cleared_solos, BTreeSet::from([ChannelId(2)]));

    let cleared = graph.clear_all_solos();
    assert!(cleared.current_soloed.is_empty());
    assert_eq!(cleared.cleared_solos, BTreeSet::from([ChannelId(3)]));
}

#[test]
fn solo_safe_explicit_propagation_and_pre_fader_send_policies() {
    let mut graph = build_standard_studio_graph(SoloConsoleConfig::default());
    assert!(graph.set_explicit_solo_safe(ChannelId(31), true).is_ok());
    assert!(
        graph
            .apply_solo_toggle(SoloToggleEvent {
                channel: ChannelId(2),
                activate: true,
                override_policy: None,
            })
            .is_ok()
    );

    let res_keep = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算推子前保留策略失败：{}", err);
            return;
        }
    };
    let send3_keep = res_keep.sends.get(&SendId(3));
    assert!(send3_keep.is_some_and(|s| {
        s.send_passes_signal && s.verdict == SendMuteVerdict::PreservedPreFaderPolicy
    }));

    graph.set_pre_fader_send_sip_policy(PreFaderSendSipPolicy::MuteOnSipCut);
    let res_cut = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算推子前切断策略失败：{}", err);
            return;
        }
    };
    let send3_cut = res_cut.sends.get(&SendId(3));
    assert!(send3_cut.is_some_and(|s| {
        !s.send_passes_signal && s.verdict == SendMuteVerdict::MutedBySourceSipCut
    }));

    graph.set_pre_fader_send_sip_policy(PreFaderSendSipPolicy::AlwaysPreserveOnSip);
    assert!(graph.set_explicit_solo_safe(ChannelId(31), false).is_ok());
    let res_always = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算推子前始终保留策略失败：{}", err);
            return;
        }
    };
    let send3_always = res_always.sends.get(&SendId(3));
    assert!(send3_always.is_some_and(|s| {
        !s.send_passes_signal && s.verdict == SendMuteVerdict::MutedByDestinationCut
    }));
}

#[test]
fn pre_mute_pre_fader_send_ignores_source_user_mute() {
    let mut graph = build_standard_studio_graph(SoloConsoleConfig::default());
    assert!(graph.set_user_mute(ChannelId(1), true).is_ok());

    let res = match graph.resolve() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解算静音前发送失败：{}", err);
            return;
        }
    };

    let send4 = res.sends.get(&SendId(4));
    assert!(send4.is_some_and(|s| {
        s.send_passes_signal && s.verdict == SendMuteVerdict::PreservedPreMute
    }));
}

#[test]
fn topology_validation_rejects_cycles_missing_master_and_invalid_targets() {
    let empty = MixerSoloGraph::new(SoloConsoleConfig::default());
    assert_eq!(empty.validate(), Err(SoloTopologyError::EmptyTopology));

    let mut cycle_graph = MixerSoloGraph::new(SoloConsoleConfig::default());
    assert!(
        cycle_graph
            .add_channel(ChannelNode::new(
                ChannelId(100),
                "母带",
                ChannelKind::MasterBus,
                None,
            ))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_channel(ChannelNode::new(
                ChannelId(10),
                "编组甲",
                ChannelKind::GroupBus,
                Some(ChannelId(11)),
            ))
            .is_ok()
    );
    assert!(
        cycle_graph
            .add_channel(ChannelNode::new(
                ChannelId(11),
                "编组乙",
                ChannelKind::GroupBus,
                Some(ChannelId(10)),
            ))
            .is_ok()
    );

    let err = cycle_graph.validate();
    assert!(matches!(
        err,
        Err(SoloTopologyError::RoutingCycleDetected { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("检测到非法总线或发送路由闭环"));
    }

    let mut bad_send_graph = build_standard_studio_graph(SoloConsoleConfig::default());
    assert!(
        bad_send_graph
            .add_send(SendRoute::new(
                SendId(99),
                ChannelId(1),
                ChannelId(2),
                SendTapPoint::PostFader,
            ))
            .is_ok()
    );
    assert!(matches!(
        bad_send_graph.validate(),
        Err(SoloTopologyError::InvalidSendTarget { .. })
    ));

    let mut master_solo_graph = build_standard_studio_graph(SoloConsoleConfig::default());
    let disallowed = master_solo_graph.apply_solo_toggle(SoloToggleEvent {
        channel: ChannelId(100),
        activate: true,
        override_policy: None,
    });
    assert!(matches!(
        disallowed,
        Err(SoloTopologyError::SoloOperationDisallowed { .. })
    ));
}

#[test]
fn exhaustive_send_mute_truth_table_audit_passes_all_invariants() {
    let (rows, summary) = audit_send_mute_truth_table();
    assert_eq!(rows.len(), 3 * 3 * 3 * 2 * 2 * 2 * 2 * 2 * 2);
    assert_eq!(summary.total_rows, rows.len());
    assert_eq!(
        summary.audible_rows + summary.muted_rows,
        summary.total_rows
    );
    assert!(summary.invariants_passed);
    assert!(summary.violations_zh.is_empty());
}

#[test]
fn audit_report_detects_solo_with_mute_and_blocked_downstream_bus() {
    let mut cfg = SoloConsoleConfig::default();
    cfg.auto_solo_safe_ancestors = false;
    let mut graph = build_standard_studio_graph(cfg);

    assert!(
        graph
            .apply_solo_toggle(SoloToggleEvent {
                channel: ChannelId(2),
                activate: true,
                override_policy: None,
            })
            .is_ok()
    );
    assert!(graph.set_user_mute(ChannelId(30), true).is_ok());

    let report = match graph.audit() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "审计报告生成失败：{}", err);
            return;
        }
    };

    assert!(report.truth_table_summary.invariants_passed);
    assert!(report.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Error
            && d.channel == Some(ChannelId(2))
            && d.message_zh.contains("被下游总线阻断")
    }));
    assert!(report.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Warning
            && d.send == Some(SendId(1))
            && d.message_zh.contains("目标总线当前未出声")
    }));

    let switch = graph.switch_listen_mode(SoloListenMode::AfterFaderListen);
    assert!(switch.main_mix_muting_changed);
    let report_afl = match graph.audit() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "AFL 审计报告生成失败：{}", err);
            return;
        }
    };
    assert!(report_afl.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Info && d.message_zh.contains("非破坏性监听模式")
    }));
}
