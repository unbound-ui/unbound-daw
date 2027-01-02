use super::{
    DiagnosticSeverity, GainDb, GainTreeConfig, GainTreeError, MuteState, NodeId, NodeKind,
    SoloMode, SpillLayoutMode, SpillScope, SpillState, TrackNodeSpec, VcaCoalescePolicy,
    VcaFolderGainTreeSpec, VcaGroupId, VcaMasterSpec,
};

fn build_demo_session() -> Result<VcaFolderGainTreeSpec, GainTreeError> {
    let mut tree = VcaFolderGainTreeSpec::with_default_config();

    let mut vca_drums = VcaMasterSpec::new(VcaGroupId(1), "鼓组 VCA");
    vca_drums.fader_db = GainDb::new(-3.0)?;
    vca_drums.automation_trim_db = GainDb::new(-1.0)?;
    vca_drums.spill_priority = 10;
    tree.register_vca(vca_drums)?;

    let mut vca_all = VcaMasterSpec::new(VcaGroupId(2), "全乐队 VCA");
    vca_all.fader_db = GainDb::new(2.0)?;
    vca_all.link_post_fader_sends = false;
    vca_all.spill_priority = 20;
    tree.register_vca(vca_all)?;

    let mut master = TrackNodeSpec::new(NodeId(1), "主输出总线", NodeKind::MasterBus);
    master.fader_db = GainDb::new(-1.5)?;
    tree.register_node(master)?;

    let mut drum_folder = TrackNodeSpec::new(NodeId(2), "鼓组文件夹总线", NodeKind::FolderBus);
    drum_folder.audio_bus_target = Some(NodeId(1));
    drum_folder.fader_db = GainDb::new(-2.0)?;
    drum_folder.folder_expanded = false;
    tree.register_node(drum_folder)?;

    let mut reverb_aux = TrackNodeSpec::new(NodeId(3), "混响辅助总线", NodeKind::AuxBus);
    reverb_aux.audio_bus_target = Some(NodeId(1));
    reverb_aux.solo_mode = SoloMode::SoloSafe;
    tree.register_node(reverb_aux)?;

    let mut kick = TrackNodeSpec::new(NodeId(10), "底鼓", NodeKind::AudioTrack);
    kick.parent_folder = Some(NodeId(2));
    kick.audio_bus_target = Some(NodeId(2));
    kick.fader_db = GainDb::new(-6.0)?;
    kick.trim_db = GainDb::new(1.0)?;
    kick.post_fader_send_db
        .insert(NodeId(3), GainDb::new(-12.0)?);
    tree.register_node(kick)?;

    let mut snare = TrackNodeSpec::new(NodeId(11), "军鼓", NodeKind::AudioTrack);
    snare.parent_folder = Some(NodeId(2));
    snare.audio_bus_target = Some(NodeId(2));
    snare.fader_db = GainDb::new(-4.0)?;
    tree.register_node(snare)?;

    let mut vocal = TrackNodeSpec::new(NodeId(20), "主唱", NodeKind::AudioTrack);
    vocal.audio_bus_target = Some(NodeId(1));
    vocal.fader_db = GainDb::new(-3.0)?;
    tree.register_node(vocal)?;

    tree.assign_vca(NodeId(10), VcaGroupId(1))?;
    tree.assign_vca(NodeId(10), VcaGroupId(2))?;
    tree.assign_vca(NodeId(11), VcaGroupId(1))?;
    tree.assign_vca(NodeId(20), VcaGroupId(2))?;

    Ok(tree)
}

#[test]
fn test_multi_vca_and_folder_bus_gain_accumulation() -> Result<(), GainTreeError> {
    let tree = build_demo_session()?;
    let report = tree.evaluate_gain_tree()?;

    assert_eq!(report.total_nodes, 6);
    assert_eq!(report.total_vcas, 2);
    assert_eq!(report.active_solo_count, 0);

    let Some(kick) = report.effective_gains.get(&NodeId(10)) else {
        return Err(GainTreeError::UnknownNode(NodeId(10)));
    };
    assert!((kick.local_fader_db - (-6.0)).abs() < 1e-9);
    assert!((kick.local_trim_db - 1.0).abs() < 1e-9);
    assert!((kick.vca_offset_db - (-2.0)).abs() < 1e-9);
    assert!((kick.effective_fader_db - (-7.0)).abs() < 1e-9);
    assert!((kick.bus_chain_gain_db - (-3.5)).abs() < 1e-9);
    assert!((kick.cumulative_output_db - (-10.5)).abs() < 1e-9);
    assert_eq!(kick.folder_depth, 1);
    assert_eq!(kick.bus_depth, 2);
    assert_eq!(kick.mute_state, MuteState::Active);

    let Some(send_val) = kick.effective_post_fader_sends_db.get(&NodeId(3)) else {
        return Err(GainTreeError::MissingSendTarget {
            node: NodeId(10),
            target: NodeId(3),
        });
    };
    assert!((*send_val - (-16.0)).abs() < 1e-9);

    let multi_vca_info = report.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Info
            && d.node_id == Some(NodeId(10))
            && d.message.contains("叠加联动")
    });
    assert!(multi_vca_info);
    Ok(())
}

#[test]
fn test_vca_spill_focused_zone_auto_unfolds_collapsed_folders() -> Result<(), GainTreeError> {
    let tree = build_demo_session()?;

    let normal_plan = tree.compute_spill_plan(&SpillState::default())?;
    assert_eq!(normal_plan.visible_count, 4);
    assert_eq!(normal_plan.hidden_count, 2);

    let spill_state = SpillState {
        active_vca: Some(VcaGroupId(1)),
        scope: SpillScope::MembersWithFolderAncestors,
        layout_mode: SpillLayoutMode::FocusedZone,
        show_vca_master_pinned: true,
        auto_unfold_hidden_folders: true,
    };
    let plan = tree.compute_spill_plan(&spill_state)?;
    assert_eq!(plan.active_vca, Some(VcaGroupId(1)));
    assert_eq!(plan.pinned_vca_master, Some(VcaGroupId(1)));
    assert!(plan.auto_unfolded_folders.contains(&NodeId(2)));
    assert_eq!(plan.visible_count, 3);
    assert_eq!(plan.hidden_count, 3);

    let visible_ids: Vec<NodeId> = plan
        .entries
        .iter()
        .filter(|e| e.visible)
        .map(|e| e.node_id)
        .collect();
    assert_eq!(visible_ids, vec![NodeId(2), NodeId(10), NodeId(11)]);
    Ok(())
}

#[test]
fn test_vca_spill_inline_expand_and_subtree_scope() -> Result<(), GainTreeError> {
    let mut tree = build_demo_session()?;
    tree.assign_vca(NodeId(2), VcaGroupId(2))?;

    let state = SpillState {
        active_vca: Some(VcaGroupId(2)),
        scope: SpillScope::MembersWithSubtree,
        layout_mode: SpillLayoutMode::InlineExpand,
        show_vca_master_pinned: false,
        auto_unfold_hidden_folders: true,
    };
    let plan = tree.compute_spill_plan(&state)?;
    assert_eq!(plan.pinned_vca_master, None);
    assert_eq!(plan.visible_count, 6);
    assert_eq!(plan.hidden_count, 0);

    let snare_entry = plan.entries.iter().find(|e| e.node_id == NodeId(11));
    assert!(snare_entry.is_some_and(|e| e.is_subtree_descendant && e.visible));
    Ok(())
}

#[test]
fn test_vca_solo_keeps_bus_carriers_and_solo_safe_active() -> Result<(), GainTreeError> {
    let mut tree = build_demo_session()?;
    tree.set_vca_solo(VcaGroupId(1), true)?;

    let report = tree.evaluate_gain_tree()?;
    assert_eq!(report.active_solo_count, 2);

    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(10))
            .map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(11))
            .map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    assert_eq!(
        report.effective_gains.get(&NodeId(2)).map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    assert_eq!(
        report.effective_gains.get(&NodeId(1)).map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    assert_eq!(
        report.effective_gains.get(&NodeId(3)).map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(20))
            .map(|g| g.mute_state),
        Some(MuteState::ImplicitMuted)
    );
    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(20))
            .map(|g| g.linear_gain),
        Some(0.0)
    );
    Ok(())
}

#[test]
fn test_vca_mute_and_folder_mute_inheritance() -> Result<(), GainTreeError> {
    let mut tree = build_demo_session()?;
    tree.set_vca_mute(VcaGroupId(1), true)?;
    let report = tree.evaluate_gain_tree()?;

    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(10))
            .map(|g| g.mute_state),
        Some(MuteState::ImplicitMuted)
    );
    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(11))
            .map(|g| g.mute_state),
        Some(MuteState::ImplicitMuted)
    );
    assert_eq!(
        report
            .effective_gains
            .get(&NodeId(20))
            .map(|g| g.mute_state),
        Some(MuteState::Active)
    );
    Ok(())
}

#[test]
fn test_coalesce_vca_preserve_member_ceiling_keeps_relative_balance() -> Result<(), GainTreeError> {
    let mut tree = VcaFolderGainTreeSpec::with_default_config();
    let mut vca = VcaMasterSpec::new(VcaGroupId(1), "吉他编组");
    vca.fader_db = GainDb::new(10.0)?;
    tree.register_vca(vca)?;

    let mut gtr_a = TrackNodeSpec::new(NodeId(1), "主音吉他", NodeKind::AudioTrack);
    gtr_a.fader_db = GainDb::new(20.0)?;
    tree.register_node(gtr_a)?;

    let mut gtr_b = TrackNodeSpec::new(NodeId(2), "节奏吉他", NodeKind::AudioTrack);
    gtr_b.fader_db = GainDb::new(12.0)?;
    tree.register_node(gtr_b)?;

    tree.assign_vca(NodeId(1), VcaGroupId(1))?;
    tree.assign_vca(NodeId(2), VcaGroupId(1))?;

    let res =
        tree.coalesce_vca_into_members(VcaGroupId(1), VcaCoalescePolicy::PreserveMemberCeiling)?;

    assert!(res.clamped_tracks.is_empty());
    assert!((res.residual_vca_db - 6.0).abs() < 1e-9);
    assert_eq!(res.updated_tracks.get(&NodeId(1)), Some(&24.0));
    assert_eq!(res.updated_tracks.get(&NodeId(2)), Some(&16.0));

    let vca_after = tree.vcas().get(&VcaGroupId(1));
    assert!(vca_after.is_some_and(|v| (v.fader_db.as_f64() - 6.0).abs() < 1e-9));
    Ok(())
}

#[test]
fn test_coalesce_vca_additive_trim_clamps_and_zeroes_vca() -> Result<(), GainTreeError> {
    let mut tree = VcaFolderGainTreeSpec::with_default_config();
    let mut vca = VcaMasterSpec::new(VcaGroupId(1), "人声编组");
    vca.fader_db = GainDb::new(8.0)?;
    vca.automation_trim_db = GainDb::new(2.0)?;
    tree.register_vca(vca)?;

    let mut lead = TrackNodeSpec::new(NodeId(1), "领唱", NodeKind::AudioTrack);
    lead.fader_db = GainDb::new(20.0)?;
    tree.register_node(lead)?;

    tree.assign_vca(NodeId(1), VcaGroupId(1))?;
    let res = tree.coalesce_vca_into_members(VcaGroupId(1), VcaCoalescePolicy::AdditiveTrim)?;

    assert!(res.clamped_tracks.contains(&NodeId(1)));
    assert_eq!(res.updated_tracks.get(&NodeId(1)), Some(&24.0));
    assert!((res.residual_vca_db - 0.0).abs() < 1e-9);
    assert!(
        tree.vcas()
            .get(&VcaGroupId(1))
            .is_some_and(|v| v.total_offset_db().abs() < 1e-9)
    );
    Ok(())
}

#[test]
fn test_detects_folder_cycle_and_bus_cycle_with_chinese_errors() -> Result<(), GainTreeError> {
    let mut folder_cycle = VcaFolderGainTreeSpec::with_default_config();
    let mut f1 = TrackNodeSpec::new(NodeId(1), "文件夹甲", NodeKind::FolderTrack);
    f1.parent_folder = Some(NodeId(2));
    let mut f2 = TrackNodeSpec::new(NodeId(2), "文件夹乙", NodeKind::FolderTrack);
    f2.parent_folder = Some(NodeId(1));
    folder_cycle.register_node(f1)?;
    folder_cycle.register_node(f2)?;

    let err_folder = folder_cycle.validate();
    assert!(matches!(
        err_folder,
        Err(GainTreeError::FolderHierarchyCycle { .. })
    ));
    if let Err(err) = err_folder {
        assert!(err.to_string().contains("循环引用"));
    }

    let mut bus_cycle = VcaFolderGainTreeSpec::with_default_config();
    let mut b1 = TrackNodeSpec::new(NodeId(1), "总线甲", NodeKind::AuxBus);
    b1.audio_bus_target = Some(NodeId(2));
    let mut b2 = TrackNodeSpec::new(NodeId(2), "总线乙", NodeKind::FolderBus);
    b2.audio_bus_target = Some(NodeId(1));
    bus_cycle.register_node(b1)?;
    bus_cycle.register_node(b2)?;

    let err_bus = bus_cycle.validate();
    assert!(matches!(err_bus, Err(GainTreeError::AudioBusCycle { .. })));
    if let Err(err) = err_bus {
        assert!(err.to_string().contains("路由环路"));
    }
    Ok(())
}

#[test]
fn test_rejects_invalid_parent_kind_and_bus_target_kind() -> Result<(), GainTreeError> {
    let mut tree = VcaFolderGainTreeSpec::with_default_config();
    let audio = TrackNodeSpec::new(NodeId(1), "普通音频轨", NodeKind::AudioTrack);
    let mut child = TrackNodeSpec::new(NodeId(2), "子轨道", NodeKind::InstrumentTrack);
    child.parent_folder = Some(NodeId(1));
    tree.register_node(audio)?;
    tree.register_node(child)?;

    let err = tree.validate();
    assert!(matches!(
        err,
        Err(GainTreeError::InvalidParentFolderKind { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能作为文件夹容器"));
    }

    let mut tree2 = VcaFolderGainTreeSpec::with_default_config();
    let pure_folder = TrackNodeSpec::new(NodeId(1), "纯收纳文件夹", NodeKind::FolderTrack);
    let mut trk = TrackNodeSpec::new(NodeId(2), "合成器", NodeKind::InstrumentTrack);
    trk.audio_bus_target = Some(NodeId(1));
    tree2.register_node(pure_folder)?;
    tree2.register_node(trk)?;

    let err2 = tree2.validate();
    assert!(matches!(
        err2,
        Err(GainTreeError::InvalidBusTargetKind { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("不能接收总线汇流"));
    }
    Ok(())
}

#[test]
fn test_topological_order_places_sources_before_buses() -> Result<(), GainTreeError> {
    let tree = build_demo_session()?;
    let report = tree.evaluate_gain_tree()?;
    let pos_kick = report
        .topological_order
        .iter()
        .position(|id| *id == NodeId(10));
    let pos_drum_bus = report
        .topological_order
        .iter()
        .position(|id| *id == NodeId(2));
    let pos_master = report
        .topological_order
        .iter()
        .position(|id| *id == NodeId(1));

    assert!(pos_kick < pos_drum_bus);
    assert!(pos_drum_bus < pos_master);
    Ok(())
}

#[test]
fn test_headroom_warning_and_empty_vca_diagnostic() -> Result<(), GainTreeError> {
    let mut tree = VcaFolderGainTreeSpec::new(GainTreeConfig {
        headroom_warn_db: 3.0,
        ..GainTreeConfig::default()
    })?;
    tree.register_vca(VcaMasterSpec::new(VcaGroupId(9), "空闲编组"))?;

    let mut hot = TrackNodeSpec::new(NodeId(1), "过载主音", NodeKind::AudioTrack);
    hot.fader_db = GainDb::new(6.0)?;
    tree.register_node(hot)?;

    let report = tree.evaluate_gain_tree()?;
    let has_headroom_warn = report.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Warning
            && d.node_id == Some(NodeId(1))
            && d.message.contains("净空警戒线")
    });
    let has_empty_vca_warn = report.diagnostics.iter().any(|d| {
        d.severity == DiagnosticSeverity::Warning
            && d.vca_id == Some(VcaGroupId(9))
            && d.message.contains("未绑定任何成员轨道")
    });
    assert!(has_headroom_warn);
    assert!(has_empty_vca_warn);
    Ok(())
}

#[test]
fn test_gain_validation_and_mutation_guards() -> Result<(), GainTreeError> {
    assert!(matches!(
        GainDb::new(f64::NAN),
        Err(GainTreeError::InvalidGainValue { .. })
    ));
    assert!(matches!(
        GainDb::new(30.0),
        Err(GainTreeError::GainOutOfRange { .. })
    ));
    assert_eq!(GainDb::silence().to_linear(), 0.0);
    assert!((GainDb::unity().to_linear() - 1.0).abs() < 1e-12);

    let mut tree = build_demo_session()?;
    assert_eq!(tree.config().max_folder_depth, 16);
    assert_eq!(tree.nodes().len(), 6);
    tree.set_vca_fader(VcaGroupId(1), GainDb::new(0.0)?)?;
    tree.unassign_vca(NodeId(11), VcaGroupId(1))?;
    tree.set_folder_expanded(NodeId(2), true)?;

    let bad_expand = tree.set_folder_expanded(NodeId(10), true);
    assert!(matches!(
        bad_expand,
        Err(GainTreeError::NotAFolderNode { .. })
    ));
    Ok(())
}
