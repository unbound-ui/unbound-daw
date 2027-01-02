use super::*;

fn build_demo_console() -> Result<MixerConsoleEngine, MixerSpillVcaError> {
    let mut engine = MixerConsoleEngine::new();
    engine.register_channel(MixerNodeId(1), "鼓组文件夹", ChannelKind::FolderBus, 10)?;
    engine.register_channel(MixerNodeId(2), "底鼓", ChannelKind::Audio, 11)?;
    engine.register_channel(MixerNodeId(3), "军鼓", ChannelKind::Audio, 12)?;
    engine.register_channel(MixerNodeId(4), "镲片子文件夹", ChannelKind::Folder, 13)?;
    engine.register_channel(MixerNodeId(5), "吊镲左", ChannelKind::Audio, 14)?;
    engine.register_channel(MixerNodeId(6), "吊镲右", ChannelKind::Audio, 15)?;
    engine.register_channel(MixerNodeId(7), "主唱", ChannelKind::Audio, 20)?;
    engine.register_channel(MixerNodeId(100), "鼓组 VCA", ChannelKind::VcaMaster, 80)?;
    engine.register_channel(MixerNodeId(101), "节奏总线 VCA", ChannelKind::VcaMaster, 81)?;
    engine.register_channel(MixerNodeId(102), "全曲乐器 VCA", ChannelKind::VcaMaster, 82)?;
    engine.register_channel(MixerNodeId(200), "主输出", ChannelKind::MasterOut, 99)?;

    engine.attach_to_folder(MixerNodeId(2), MixerNodeId(1))?;
    engine.attach_to_folder(MixerNodeId(3), MixerNodeId(1))?;
    engine.attach_to_folder(MixerNodeId(4), MixerNodeId(1))?;
    engine.attach_to_folder(MixerNodeId(5), MixerNodeId(4))?;
    engine.attach_to_folder(MixerNodeId(6), MixerNodeId(4))?;

    engine.attach_vca_member(MixerNodeId(100), MixerNodeId(2))?;
    engine.attach_vca_member(MixerNodeId(100), MixerNodeId(3))?;
    engine.attach_vca_member(MixerNodeId(101), MixerNodeId(2))?;
    engine.attach_vca_member(MixerNodeId(102), MixerNodeId(100))?;
    engine.attach_vca_member(MixerNodeId(102), MixerNodeId(101))?;
    engine.attach_vca_member(MixerNodeId(102), MixerNodeId(7))?;

    Ok(engine)
}

#[test]
fn test_diamond_vca_cascade_deduplicates_shared_ancestor_gain() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;

    engine.set_channel_gain(MixerNodeId(2), GainDb::from_db(-6.0)?)?;
    engine.set_channel_trim(MixerNodeId(2), GainDb::from_db(1.0)?)?;
    engine.set_channel_gain(MixerNodeId(100), GainDb::from_db(-3.0)?)?;
    engine.set_channel_gain(MixerNodeId(101), GainDb::from_db(-2.0)?)?;
    engine.set_channel_gain(MixerNodeId(102), GainDb::from_db(-4.0)?)?;

    let kick_eval = engine.evaluate_channel(MixerNodeId(2))?;
    assert!((kick_eval.vca_cascade_gain.as_db() - (-9.0)).abs() < 1e-9);
    assert!((kick_eval.effective_gain.as_db() - (-14.0)).abs() < 1e-9);
    assert_eq!(kick_eval.contributing_vcas.len(), 3);
    assert!(kick_eval.is_audible);

    let audit = engine.audit_topology();
    assert!(audit.is_clean);
    assert_eq!(audit.diamond_vca_member_count, 1);
    assert_eq!(audit.max_observed_folder_depth, 2);
    assert_eq!(audit.max_observed_vca_depth, 2);
    assert!(audit.summary_zh.contains("调音台拓扑审计通过"));
    Ok(())
}

#[test]
fn test_cycle_and_depth_guards_return_chinese_errors() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;

    let folder_cycle = engine.attach_to_folder(MixerNodeId(1), MixerNodeId(4));
    assert!(matches!(
        folder_cycle,
        Err(MixerSpillVcaError::FolderCycleDetected { .. })
    ));
    if let Err(err) = folder_cycle {
        assert!(err.to_string().contains("文件夹轨道层级循环"));
    }

    let vca_cycle = engine.attach_vca_member(MixerNodeId(100), MixerNodeId(102));
    assert!(matches!(
        vca_cycle,
        Err(MixerSpillVcaError::VcaCycleDetected { .. })
    ));
    if let Err(err) = vca_cycle {
        assert!(err.to_string().contains("VCA 级联图循环"));
    }

    let master_as_slave = engine.attach_vca_member(MixerNodeId(100), MixerNodeId(200));
    assert!(matches!(
        master_as_slave,
        Err(MixerSpillVcaError::VcaSlaveNotAllowed { .. })
    ));
    if let Err(err) = master_as_slave {
        assert!(err.to_string().contains("不允许作为 VCA 受控成员"));
    }

    let mut depth_engine = MixerConsoleEngine::new();
    let meta = depth_engine.metadata();
    for i in 1..=(meta.max_vca_cascade_depth as u64 + 2) {
        depth_engine.register_channel(
            MixerNodeId(i),
            &format!("级联VCA_{}", i),
            ChannelKind::VcaMaster,
            i as u32,
        )?;
    }
    for i in 1..=(meta.max_vca_cascade_depth as u64) {
        depth_engine.attach_vca_member(MixerNodeId(i), MixerNodeId(i + 1))?;
    }
    let overflow = depth_engine.attach_vca_member(
        MixerNodeId(meta.max_vca_cascade_depth as u64 + 1),
        MixerNodeId(meta.max_vca_cascade_depth as u64 + 2),
    );
    assert!(matches!(
        overflow,
        Err(MixerSpillVcaError::VcaCascadeDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn test_mute_solo_sip_pfl_and_solo_safe_propagation() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;

    engine.set_channel_mute(MixerNodeId(1), true)?;
    let snare_muted = engine.evaluate_channel(MixerNodeId(3))?;
    assert!(snare_muted.is_effectively_muted);
    assert!(
        snare_muted
            .mute_sources
            .contains(&MuteSource::FolderAncestor)
    );
    assert!(!snare_muted.is_audible);

    engine.set_folder_propagation(MixerNodeId(1), false, true)?;
    let snare_unmuted = engine.evaluate_channel(MixerNodeId(3))?;
    assert!(!snare_unmuted.is_effectively_muted);
    assert!(snare_unmuted.is_audible);

    engine.set_channel_solo(MixerNodeId(100), true)?;
    engine.set_channel_solo_safe(MixerNodeId(7), true)?;

    let kick_sip = engine.evaluate_channel(MixerNodeId(2))?;
    let oh_left_sip = engine.evaluate_channel(MixerNodeId(5))?;
    let vocal_sip = engine.evaluate_channel(MixerNodeId(7))?;
    assert!(kick_sip.is_effectively_soloed);
    assert!(kick_sip.is_audible);
    assert!(!oh_left_sip.is_audible);
    assert!(
        oh_left_sip
            .mute_sources
            .contains(&MuteSource::SoloInPlaceDim)
    );
    assert!(vocal_sip.is_audible);

    engine.set_solo_mode(SoloMode::PreFaderListen);
    let oh_left_pfl = engine.evaluate_channel(MixerNodeId(5))?;
    assert!(oh_left_pfl.is_audible);
    assert!(
        !oh_left_pfl
            .mute_sources
            .contains(&MuteSource::SoloInPlaceDim)
    );
    Ok(())
}

#[test]
fn test_vca_coalesce_preserves_effective_channel_gain() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;

    engine.set_channel_gain(MixerNodeId(2), GainDb::from_db(-4.5)?)?;
    engine.set_channel_gain(MixerNodeId(3), GainDb::from_db(-2.0)?)?;
    engine.set_channel_gain(MixerNodeId(100), GainDb::from_db(-5.0)?)?;
    engine.set_channel_trim(MixerNodeId(100), GainDb::from_db(1.5)?)?;
    engine.set_channel_gain(MixerNodeId(102), GainDb::from_db(-1.0)?)?;

    let before_kick = engine.evaluate_channel(MixerNodeId(2))?.effective_gain;
    let before_snare = engine.evaluate_channel(MixerNodeId(3))?.effective_gain;

    let plan = engine.execute_vca_coalesce(MixerNodeId(100))?;
    assert_eq!(plan.entries.len(), 2);
    assert!(!plan.any_clamped);

    let after_kick = engine.evaluate_channel(MixerNodeId(2))?.effective_gain;
    let after_snare = engine.evaluate_channel(MixerNodeId(3))?.effective_gain;
    assert!((before_kick.as_db() - after_kick.as_db()).abs() < 1e-9);
    assert!((before_snare.as_db() - after_snare.as_db()).abs() < 1e-9);

    let vca_after = engine.get_vca_state(MixerNodeId(100));
    assert!(vca_after.is_some());
    if let Some(v) = vca_after {
        assert!((v.cascade_gain.as_db() - 0.0).abs() < 1e-9);
        assert!((v.trim_offset.as_db() - 0.0).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn test_folder_collapse_spill_modes_and_history_rollback() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;

    engine.set_folder_expanded(MixerNodeId(4), false)?;
    let normal_collapsed = engine.resolve_visible_strips()?;
    let visible_ids: Vec<MixerNodeId> = normal_collapsed.strips.iter().map(|s| s.node_id).collect();
    assert!(!visible_ids.contains(&MixerNodeId(5)));
    assert!(!visible_ids.contains(&MixerNodeId(6)));
    assert_eq!(normal_collapsed.hidden_count, 2);

    engine.set_channel_pinned(MixerNodeId(5), true)?;
    let with_pinned_child = engine.resolve_visible_strips()?;
    assert!(
        with_pinned_child
            .strips
            .iter()
            .any(|s| s.node_id == MixerNodeId(5))
    );

    engine.enter_vca_spill(
        MixerNodeId(102),
        SpillMode::ExclusiveVcaSpill,
        SpillZone::Left,
        true,
        true,
    )?;
    let vca_spill = engine.resolve_visible_strips()?;
    assert_eq!(vca_spill.mode, SpillMode::ExclusiveVcaSpill);
    assert_eq!(vca_spill.strips[0].node_id, MixerNodeId(102));
    assert!(vca_spill.strips[0].is_spill_root);
    assert!(
        vca_spill
            .strips
            .iter()
            .any(|s| s.node_id == MixerNodeId(100))
    );
    assert!(vca_spill.strips.iter().any(|s| s.node_id == MixerNodeId(2)));
    assert!(
        vca_spill
            .strips
            .iter()
            .any(|s| s.node_id == MixerNodeId(200))
    );

    engine.enter_folder_spill(
        MixerNodeId(1),
        SpillMode::SplitZoneSpill,
        SpillZone::Right,
        true,
        true,
    )?;
    let split_spill = engine.resolve_visible_strips()?;
    assert_eq!(split_spill.mode, SpillMode::SplitZoneSpill);
    assert!(
        split_spill
            .strips
            .iter()
            .any(|s| s.node_id == MixerNodeId(1) && s.zone == SpillZone::Right && s.is_spill_root)
    );
    assert!(
        split_spill
            .strips
            .iter()
            .any(|s| s.node_id == MixerNodeId(7) && s.zone == SpillZone::Left)
    );

    let prev = engine.exit_spill()?;
    assert_eq!(prev.mode, SpillMode::ExclusiveVcaSpill);
    let back_to_normal = engine.exit_spill()?;
    assert_eq!(back_to_normal.mode, SpillMode::NormalHierarchy);
    assert!(matches!(
        engine.exit_spill(),
        Err(MixerSpillVcaError::SpillHistoryEmpty)
    ));
    Ok(())
}

#[test]
fn test_hardware_fader_bank_mapping_and_focus_follow() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;
    engine.configure_bank(4, 1, BankScrollPolicy::FocusFollowSpill)?;

    engine.scroll_bank_to(5);
    let bank_normal = engine.map_hardware_fader_bank()?;
    assert_eq!(bank_normal.bank_size, 4);
    assert_eq!(bank_normal.assignments.len(), 4);
    assert_eq!(bank_normal.assignments[3].node_id, Some(MixerNodeId(200)));
    assert!(bank_normal.assignments[3].is_reserved_master_slot);

    engine.enter_folder_spill(
        MixerNodeId(4),
        SpillMode::ExclusiveFolderSpill,
        SpillZone::Left,
        true,
        true,
    )?;
    engine.scroll_bank_by(10);
    let bank_spill = engine.map_hardware_fader_bank()?;
    assert_eq!(bank_spill.bank_offset, 0);
    assert_eq!(bank_spill.assignments[0].node_id, Some(MixerNodeId(4)));
    assert_eq!(bank_spill.assignments[3].node_id, Some(MixerNodeId(200)));

    let bad_bank = engine.configure_bank(4, 4, BankScrollPolicy::ClampToBounds);
    assert!(matches!(
        bad_bank,
        Err(MixerSpillVcaError::InvalidBankConfiguration { .. })
    ));
    Ok(())
}

#[test]
fn test_snapshot_fingerprint_determinism_and_tamper_detection() -> Result<(), MixerSpillVcaError> {
    let mut engine = build_demo_console()?;
    engine.set_channel_gain(MixerNodeId(100), GainDb::from_db(-2.5)?)?;
    engine.set_channel_gain(MixerNodeId(3), GainDb::silence())?;

    let snap_a = engine.export_snapshot()?;
    let snap_b = engine.export_snapshot()?;
    assert_eq!(snap_a.fingerprint_hex, snap_b.fingerprint_hex);
    assert_eq!(snap_a.fingerprint_hex.len(), 16);
    assert!(snap_a.summary_zh.contains("ARCH-W321"));
    MixerConsoleEngine::verify_snapshot(&snap_a)?;

    let mut tampered = snap_a.clone();
    tampered
        .effective_gains_millidb
        .insert(MixerNodeId(2), 9999);
    let verify_res = MixerConsoleEngine::verify_snapshot(&tampered);
    assert!(matches!(
        verify_res,
        Err(MixerSpillVcaError::SnapshotVerificationFailed { .. })
    ));
    if let Err(err) = verify_res {
        assert!(err.to_string().contains("完整性校验失败"));
    }

    let mut bad_schema = snap_a;
    bad_schema.schema_version = String::from("INVALID_SCHEMA");
    assert!(matches!(
        MixerConsoleEngine::verify_snapshot(&bad_schema),
        Err(MixerSpillVcaError::SnapshotSchemaMismatch { .. })
    ));
    Ok(())
}
