use super::*;

fn setup_dock_pager() -> Result<EuconSoftkeyPager, EuconSoftkeyError> {
    let profile = SoftkeySurfaceProfile::preset(SurfaceModel::AvidDock);
    let mut pager = EuconSoftkeyPager::new(profile)?;
    let mut main_bank = SoftkeyBank::new("transport", "走带控制", "基础控制");
    main_bank.paging_mode = PagingMode::WrapAround;
    pager.register_bank(main_bank)?;
    pager.add_page("transport", 1, "编辑工具")?;
    pager.add_page("transport", 2, "混音辅助")?;
    Ok(pager)
}

#[test]
fn profile_validation_rejects_invalid_limits() {
    let mut profile = SoftkeySurfaceProfile::preset(SurfaceModel::AvidS1);
    profile.keys_per_page = 0;
    let err = EuconSoftkeyPager::new(profile);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("每页软键数"));
    }

    let mut no_primary = SoftkeySurfaceProfile::preset(SurfaceModel::AvidS3);
    no_primary.supported_layers.clear();
    no_primary.supported_layers.insert(ModifierLayer::Shift);
    let err2 = EuconSoftkeyPager::new(no_primary);
    assert!(err2.is_err());
    if let Err(e) = err2 {
        assert!(e.message_zh().contains("主层"));
    }
}

#[test]
fn paging_modes_wrap_clamp_and_skip_empty() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    assert_eq!(pager.step_page("transport", -1)?, 2);
    assert_eq!(pager.step_page("transport", 1)?, 0);

    let mut clamped_bank = SoftkeyBank::new("mix", "混音库", "混音");
    clamped_bank.paging_mode = PagingMode::Clamped;
    pager.register_bank(clamped_bank)?;
    pager.add_page("mix", 1, "总线")?;
    assert_eq!(pager.step_page("mix", -2)?, 0);
    assert_eq!(pager.step_page("mix", 5)?, 1);

    let mut sticky_bank = SoftkeyBank::new("edit", "剪辑库", "剪辑");
    sticky_bank.paging_mode = PagingMode::StickyLastNonEmpty;
    pager.register_bank(sticky_bank)?;
    pager.add_page("edit", 1, "空白页")?;
    pager.add_page("edit", 2, "工具页")?;
    pager.bind_softkey(
        "edit",
        0,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.cut", "剪切", SoftkeyActionKind::Momentary),
    )?;
    pager.bind_softkey(
        "edit",
        2,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.paste", "粘贴", SoftkeyActionKind::Momentary),
    )?;
    assert_eq!(pager.step_page("edit", 1)?, 2);
    assert_eq!(pager.step_page("edit", 1)?, 2);
    assert_eq!(pager.step_page("edit", -1)?, 0);
    Ok(())
}

#[test]
fn radio_group_toggle_latch_and_macro_actions() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    let mut tool_a = SoftkeyBinding::new("tool.select", "选择", SoftkeyActionKind::RadioGroup);
    tool_a.radio_group_id = Some("edit_tools".to_string());
    let mut tool_b = SoftkeyBinding::new("tool.trim", "裁剪", SoftkeyActionKind::RadioGroup);
    tool_b.radio_group_id = Some("edit_tools".to_string());
    let mut macro_key =
        SoftkeyBinding::new("macro.bounce", "快速并轨", SoftkeyActionKind::MacroSequence);
    macro_key.macro_steps = vec!["cmd.select_all".to_string(), "cmd.export_wav".to_string()];

    pager.bind_softkey("transport", 0, ModifierLayer::Primary, 0, tool_a)?;
    pager.bind_softkey("transport", 0, ModifierLayer::Primary, 1, tool_b)?;
    pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        2,
        SoftkeyBinding::new("cmd.loop", "循环播放", SoftkeyActionKind::Toggle),
    )?;
    pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        3,
        SoftkeyBinding::new("cmd.record", "录音", SoftkeyActionKind::Latch),
    )?;
    pager.bind_softkey("transport", 0, ModifierLayer::Primary, 4, macro_key)?;

    let out_a = pager.handle_key_event(&SurfaceKeyPressEvent {
        surface_id: "dock-1".to_string(),
        bank_id: "transport".to_string(),
        page_index: 0,
        layer: ModifierLayer::Primary,
        slot: 0,
        pressed: true,
        surface_revision: 10,
        timestamp_ms: 100,
    })?;
    assert!(out_a.new_active_state);
    assert!(out_a.cleared_radio_slots.is_empty());

    let out_b = pager.handle_key_event(&SurfaceKeyPressEvent {
        surface_id: "dock-1".to_string(),
        bank_id: "transport".to_string(),
        page_index: 0,
        layer: ModifierLayer::Primary,
        slot: 1,
        pressed: true,
        surface_revision: 11,
        timestamp_ms: 200,
    })?;
    assert!(out_b.new_active_state);
    assert_eq!(out_b.cleared_radio_slots, vec![0]);

    let out_toggle_on = pager.handle_key_event(&SurfaceKeyPressEvent {
        surface_id: "dock-1".to_string(),
        bank_id: "transport".to_string(),
        page_index: 0,
        layer: ModifierLayer::Primary,
        slot: 2,
        pressed: true,
        surface_revision: 12,
        timestamp_ms: 300,
    })?;
    assert!(out_toggle_on.new_active_state);
    let out_toggle_off = pager.handle_key_event(&SurfaceKeyPressEvent {
        surface_id: "dock-1".to_string(),
        bank_id: "transport".to_string(),
        page_index: 0,
        layer: ModifierLayer::Primary,
        slot: 2,
        pressed: true,
        surface_revision: 13,
        timestamp_ms: 350,
    })?;
    assert!(!out_toggle_off.new_active_state);

    let out_macro = pager.handle_key_event(&SurfaceKeyPressEvent {
        surface_id: "dock-1".to_string(),
        bank_id: "transport".to_string(),
        page_index: 0,
        layer: ModifierLayer::Primary,
        slot: 4,
        pressed: true,
        surface_revision: 14,
        timestamp_ms: 400,
    })?;
    assert_eq!(
        out_macro.executed_commands,
        vec!["cmd.select_all".to_string(), "cmd.export_wav".to_string()]
    );
    Ok(())
}

#[test]
fn render_snapshot_truncates_utf8_labels_and_verifies_checksum() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    let long_label = "这是一个非常非常长的控台软键名称用于测试截断";
    pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.long", long_label, SoftkeyActionKind::Toggle),
    )?;
    let snap = pager.render_active_page()?;
    assert_eq!(snap.cells.len(), 12);
    assert_eq!(
        snap.cells[0].label.chars().count(),
        pager.profile().label_max_chars
    );
    snap.verify_checksum()?;

    let mut tampered = snap.clone();
    tampered.cells[0].active = true;
    assert!(tampered.verify_checksum().is_err());
    Ok(())
}

#[test]
fn locked_slots_and_banks_reject_mutations() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.save", "保存工程", SoftkeyActionKind::Momentary),
    )?;
    pager.set_slot_locked("transport", 0, ModifierLayer::Primary, 0, true)?;
    let res = pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.overwrite", "覆盖", SoftkeyActionKind::Momentary),
    );
    assert!(matches!(res, Err(EuconSoftkeyError::SlotLocked { .. })));

    pager.set_bank_locked("transport", true)?;
    let rm_res = pager.remove_bank("transport");
    assert!(matches!(rm_res, Err(EuconSoftkeyError::BankLocked { .. })));
    Ok(())
}

#[test]
fn sync_reconciliation_handles_conflict_strategies() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    pager.bind_softkey(
        "transport",
        0,
        ModifierLayer::Primary,
        0,
        SoftkeyBinding::new("cmd.mute_all", "全局静音", SoftkeyActionKind::Toggle),
    )?;
    pager.set_conflict_strategy(ConflictStrategy::SurfaceWins);
    let report = pager.reconcile_surface_state(
        &[(
            "transport".to_string(),
            0,
            ModifierLayer::Primary,
            0,
            true,
            999,
        )],
        500,
    )?;
    assert_eq!(report.applied_count, 1);
    assert_eq!(report.conflicts.len(), 1);
    assert_eq!(report.state, SyncState::Degraded);
    assert!(report.summary_zh.contains("同步对账完成"));

    pager.set_conflict_strategy(ConflictStrategy::RejectOnConflict);
    let rejected = pager.reconcile_surface_state(
        &[(
            "transport".to_string(),
            0,
            ModifierLayer::Primary,
            0,
            false,
            1000,
        )],
        600,
    );
    assert!(matches!(
        rejected,
        Err(EuconSoftkeyError::SyncConflictRejected { .. })
    ));

    pager.set_connected(false);
    assert_eq!(pager.sync_state(), SyncState::Offline);
    assert!(matches!(
        pager.reconcile_surface_state(&[], 700),
        Err(EuconSoftkeyError::SurfaceOffline)
    ));
    Ok(())
}

#[test]
fn audit_detects_broken_jumps_empty_pages_and_long_labels() -> Result<(), EuconSoftkeyError> {
    let mut pager = setup_dock_pager()?;
    let mut jump = SoftkeyBinding::new(
        "nav.bad",
        "跳往不存在的页码位置超过显示长度",
        SoftkeyActionKind::PageJump,
    );
    jump.target_page = Some(9);
    pager.bind_softkey("transport", 0, ModifierLayer::Primary, 0, jump)?;

    let report = pager.audit_all_banks();
    assert_eq!(report.total_banks, 1);
    assert_eq!(report.total_pages, 3);
    assert_eq!(report.total_bindings, 1);
    assert!(report.score_bps < 10_000);
    assert!(report.summary_zh.contains("审计完成"));
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.severity == AuditSeverity::Error
                && i.message_zh.contains("页码跳转目标不存在"))
    );
    Ok(())
}

#[test]
fn bank_cycle_and_monochrome_surface_fallback() -> Result<(), EuconSoftkeyError> {
    let profile = SoftkeySurfaceProfile::preset(SurfaceModel::ArtistControl);
    let mut pager = EuconSoftkeyPager::new(profile)?;
    pager.register_bank(SoftkeyBank::new("b1", "库一", "分类"))?;
    pager.register_bank(SoftkeyBank::new("b2", "库二", "分类"))?;
    let mut binding = SoftkeyBinding::new("cmd.red", "红灯键", SoftkeyActionKind::Toggle);
    binding.color = SoftkeyColor::Red;
    pager.bind_softkey("b1", 0, ModifierLayer::Primary, 0, binding)?;

    let snap = pager.render_active_page()?;
    assert_eq!(snap.cells[0].color, SoftkeyColor::White);
    assert_eq!(pager.cycle_bank(true)?, "b2");
    assert_eq!(pager.cycle_bank(true)?, "b1");
    assert_eq!(pager.cycle_bank(false)?, "b2");
    Ok(())
}
