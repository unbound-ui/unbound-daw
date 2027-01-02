use super::*;

fn make_strip(
    id: u64,
    name: &str,
    kind: StripKind,
    order_index: u32,
    parent_folder: Option<u64>,
    owned_folder: Option<u64>,
    owned_vca: Option<u64>,
    dock_zone: DockZone,
) -> StripDescriptor {
    StripDescriptor {
        id: StripId(id),
        name: String::from(name),
        kind,
        order_index,
        parent_folder: parent_folder.map(FolderId),
        owned_folder: owned_folder.map(FolderId),
        owned_vca: owned_vca.map(VcaGroupId),
        dock_zone,
        explicit_hidden: false,
    }
}

fn build_standard_mixer(
    config: SpillConfig,
) -> Result<MixerVcaSpillVisibilityMachine, MixerSpillVisibilityError> {
    let mut machine = MixerVcaSpillVisibilityMachine::new(config)?;
    machine.register_strip(make_strip(
        1,
        "鼓组文件夹",
        StripKind::Folder,
        10,
        None,
        Some(100),
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        2,
        "底鼓",
        StripKind::Audio,
        20,
        Some(100),
        None,
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        3,
        "军鼓",
        StripKind::Audio,
        30,
        Some(100),
        None,
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        4,
        "贝斯",
        StripKind::Instrument,
        40,
        None,
        None,
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        5,
        "人声主轨",
        StripKind::Audio,
        50,
        None,
        None,
        None,
        DockZone::LeftPinned,
    ))?;
    machine.register_strip(make_strip(
        6,
        "鼓组 VCA",
        StripKind::VcaMaster,
        60,
        None,
        None,
        Some(200),
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        7,
        "节奏组总 VCA",
        StripKind::VcaMaster,
        70,
        None,
        None,
        Some(201),
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        8,
        "总输出",
        StripKind::MasterOut,
        80,
        None,
        None,
        None,
        DockZone::RightPinned,
    ))?;

    machine.register_folder(FolderNodeSpec {
        id: FolderId(100),
        header_strip: StripId(1),
        parent_folder: None,
        collapsed: true,
    })?;

    let mut drum_members = BTreeSet::new();
    drum_members.insert(StripId(2));
    drum_members.insert(StripId(3));
    machine.register_vca_group(VcaGroupSpec {
        id: VcaGroupId(200),
        master_strip: StripId(6),
        member_strips: drum_members,
        nested_vcas: BTreeSet::new(),
        spill_priority: 1,
    })?;

    let mut rhythm_members = BTreeSet::new();
    rhythm_members.insert(StripId(4));
    let mut nested = BTreeSet::new();
    nested.insert(VcaGroupId(200));
    machine.register_vca_group(VcaGroupSpec {
        id: VcaGroupId(201),
        master_strip: StripId(7),
        member_strips: rhythm_members,
        nested_vcas: nested,
        spill_priority: 2,
    })?;

    Ok(machine)
}

#[test]
fn test_normal_projection_respects_collapsed_folder_and_dock_zones()
-> Result<(), MixerSpillVisibilityError> {
    let machine = build_standard_mixer(SpillConfig::default())?;
    let projection = machine.project()?;

    assert_eq!(projection.spill_mode, SpillMode::Off);
    assert_eq!(projection.left_pinned_visible, vec![StripId(5)]);
    assert_eq!(
        projection.main_scroll_visible,
        vec![StripId(1), StripId(4), StripId(6), StripId(7)]
    );
    assert_eq!(projection.right_pinned_visible, vec![StripId(8)]);
    assert_eq!(projection.hidden_count, 2);

    let kick = projection
        .entries
        .get(&StripId(2))
        .ok_or(MixerSpillVisibilityError::StripNotFound(StripId(2)))?;
    assert!(!kick.visible);
    assert_eq!(
        kick.hide_reasons,
        vec![HideReason::FolderCollapsed(FolderId(100))]
    );
    assert_eq!(kick.effective_folder_depth, 1);
    Ok(())
}

#[test]
fn test_exclusive_vca_spill_expands_containing_folder_and_restores_snapshot()
-> Result<(), MixerSpillVisibilityError> {
    let mut machine = build_standard_mixer(SpillConfig::default())?;

    let audit_enter =
        machine.apply_action(MixerSpillAction::ToggleVcaSpillExclusive(VcaGroupId(200)))?;
    assert!(audit_enter.snapshot_pushed);
    assert!(!audit_enter.snapshot_restored);
    assert_eq!(machine.snapshot_depth(), 1);

    let spilled = machine.project()?;
    assert_eq!(
        spilled.spill_mode,
        SpillMode::ExclusiveSingle(VcaGroupId(200))
    );
    assert!(
        spilled
            .temporarily_expanded_folders
            .contains(&FolderId(100))
    );
    assert_eq!(spilled.left_pinned_visible, vec![StripId(5)]);
    assert_eq!(
        spilled.main_scroll_visible,
        vec![StripId(1), StripId(2), StripId(3), StripId(6)]
    );
    assert_eq!(spilled.right_pinned_visible, vec![StripId(8)]);

    let bass = spilled
        .entries
        .get(&StripId(4))
        .ok_or(MixerSpillVisibilityError::StripNotFound(StripId(4)))?;
    assert!(!bass.visible);
    assert_eq!(bass.hide_reasons, vec![HideReason::ExcludedByVcaSpill]);

    let audit_exit =
        machine.apply_action(MixerSpillAction::ToggleVcaSpillExclusive(VcaGroupId(200)))?;
    assert!(!audit_exit.snapshot_pushed);
    assert!(audit_exit.snapshot_restored);
    assert_eq!(machine.snapshot_depth(), 0);

    let restored = machine.project()?;
    assert_eq!(restored.spill_mode, SpillMode::Off);
    assert!(restored.temporarily_expanded_folders.is_empty());
    assert_eq!(
        restored.main_scroll_visible,
        vec![StripId(1), StripId(4), StripId(6), StripId(7)]
    );
    Ok(())
}

#[test]
fn test_auto_expand_spilled_members_reveals_members_without_folder_header()
-> Result<(), MixerSpillVisibilityError> {
    let config = SpillConfig {
        folder_rule: FolderVisibilityRule::AutoExpandSpilledMembers,
        ..SpillConfig::default()
    };
    let mut machine = build_standard_mixer(config)?;
    machine.apply_action(MixerSpillAction::ToggleVcaSpillExclusive(VcaGroupId(200)))?;

    let projection = machine.project()?;
    assert!(projection.temporarily_expanded_folders.is_empty());
    assert_eq!(
        projection.main_scroll_visible,
        vec![StripId(2), StripId(3), StripId(6)]
    );

    let kick = projection
        .entries
        .get(&StripId(2))
        .ok_or(MixerSpillVisibilityError::StripNotFound(StripId(2)))?;
    assert!(kick.visible);
    assert!(kick.temporarily_expanded);
    assert_eq!(
        kick.origin,
        Some(VisibilityOrigin::SpillAutoRevealedFromFolder)
    );
    Ok(())
}

#[test]
fn test_recursive_nested_vca_spill_vs_direct_policy() -> Result<(), MixerSpillVisibilityError> {
    let mut recursive_machine = build_standard_mixer(SpillConfig::default())?;
    let recursive_members = recursive_machine.resolve_vca_members(VcaGroupId(201))?;
    assert!(recursive_members.contains(&StripId(4)));
    assert!(recursive_members.contains(&StripId(6)));
    assert!(recursive_members.contains(&StripId(2)));
    assert!(recursive_members.contains(&StripId(3)));

    recursive_machine.apply_action(MixerSpillAction::ToggleVcaSpillExclusive(VcaGroupId(201)))?;
    let rec_proj = recursive_machine.project()?;
    assert_eq!(
        rec_proj.main_scroll_visible,
        vec![
            StripId(1),
            StripId(2),
            StripId(3),
            StripId(4),
            StripId(6),
            StripId(7)
        ]
    );

    let direct_config = SpillConfig {
        member_policy: SpillMemberPolicy::DirectMembersOnly,
        ..SpillConfig::default()
    };
    let direct_machine = build_standard_mixer(direct_config)?;
    let direct_members = direct_machine.resolve_vca_members(VcaGroupId(201))?;
    assert_eq!(direct_members.len(), 1);
    assert!(direct_members.contains(&StripId(4)));
    Ok(())
}

#[test]
fn test_multi_overlay_and_in_place_modes_and_limit_error() -> Result<(), MixerSpillVisibilityError>
{
    let config = SpillConfig {
        max_active_spill_groups: 1,
        ..SpillConfig::default()
    };
    let mut machine = build_standard_mixer(config)?;
    machine.apply_action(MixerSpillAction::EnterVcaSpillOverlay(VcaGroupId(200)))?;
    assert_eq!(machine.spill_mode(), &SpillMode::MultiOverlay);
    assert_eq!(machine.active_vca_groups().len(), 1);

    let err = machine.apply_action(MixerSpillAction::EnterVcaSpillOverlay(VcaGroupId(201)));
    assert_eq!(
        err,
        Err(MixerSpillVisibilityError::ActiveSpillLimitExceeded {
            current: 2,
            limit: 1
        })
    );

    machine.apply_action(MixerSpillAction::ExitVcaSpillOverlay(VcaGroupId(200)))?;
    assert_eq!(machine.spill_mode(), &SpillMode::Off);

    let mut in_place_set = BTreeSet::new();
    in_place_set.insert(VcaGroupId(200));
    machine.apply_action(MixerSpillAction::SetInPlaceVcaSpill(in_place_set))?;
    assert_eq!(machine.spill_mode(), &SpillMode::InPlaceExpand);
    let proj = machine.project()?;
    assert!(proj.main_scroll_visible.contains(&StripId(4)));
    assert!(proj.main_scroll_visible.contains(&StripId(2)));
    assert!(proj.main_scroll_visible.contains(&StripId(3)));
    Ok(())
}

#[test]
fn test_surface_bank_window_navigation_and_bounds() -> Result<(), MixerSpillVisibilityError> {
    let config = SpillConfig {
        max_visible_bank_width: 2,
        ..SpillConfig::default()
    };
    let mut machine = build_standard_mixer(config)?;
    let win0 = machine.project_bank_window()?;
    assert_eq!(win0.bank_offset, 0);
    assert_eq!(win0.mapped_strips, vec![StripId(1), StripId(4)]);
    assert!(!win0.has_prev_bank);
    assert!(win0.has_next_bank);

    machine.apply_action(MixerSpillAction::NudgeBank { delta: 2 })?;
    let win1 = machine.project_bank_window()?;
    assert_eq!(win1.bank_offset, 2);
    assert_eq!(win1.mapped_strips, vec![StripId(6), StripId(7)]);
    assert!(win1.has_prev_bank);
    assert!(!win1.has_next_bank);

    let bad = machine.apply_action(MixerSpillAction::SetBankOffset(99));
    assert_eq!(
        bad,
        Err(MixerSpillVisibilityError::InvalidBankOffset {
            offset: 99,
            total_visible: 4
        })
    );
    Ok(())
}

#[test]
fn test_filter_explicit_hidden_and_dock_zone_mutation() -> Result<(), MixerSpillVisibilityError> {
    let mut machine = build_standard_mixer(SpillConfig::default())?;
    machine.apply_action(MixerSpillAction::SetFolderCollapsed {
        folder_id: FolderId(100),
        collapsed: false,
    })?;
    machine.apply_action(MixerSpillAction::SetStripExplicitHidden {
        strip_id: StripId(4),
        hidden: true,
    })?;
    machine.apply_action(MixerSpillAction::SetStripDockZone {
        strip_id: StripId(2),
        zone: DockZone::LeftPinned,
    })?;

    let mut allowed = BTreeSet::new();
    allowed.insert(StripKind::Audio);
    machine.apply_action(MixerSpillAction::UpdateFilter(VisibilityFilter {
        allowed_kinds: allowed,
        hide_explicitly_hidden: true,
        name_contains: Some(String::from("鼓")),
        preserve_pinned_in_spill: true,
        preserve_master_in_spill: true,
    }))?;

    let proj = machine.project()?;
    assert_eq!(proj.left_pinned_visible, vec![StripId(2)]);
    assert_eq!(proj.main_scroll_visible, vec![StripId(3)]);
    assert!(proj.right_pinned_visible.is_empty());
    let master = proj
        .entries
        .get(&StripId(8))
        .ok_or(MixerSpillVisibilityError::StripNotFound(StripId(8)))?;
    assert!(
        master
            .hide_reasons
            .contains(&HideReason::SearchFilterMismatch)
    );

    let bass = proj
        .entries
        .get(&StripId(4))
        .ok_or(MixerSpillVisibilityError::StripNotFound(StripId(4)))?;
    assert!(bass.hide_reasons.contains(&HideReason::UserExplicitHidden));
    assert!(
        bass.hide_reasons
            .contains(&HideReason::StripKindFiltered(StripKind::Instrument))
    );
    assert!(
        bass.hide_reasons
            .contains(&HideReason::SearchFilterMismatch)
    );
    Ok(())
}

#[test]
fn test_validation_errors_and_chinese_messages() {
    let bad_cfg = SpillConfig {
        max_visible_bank_width: 0,
        ..SpillConfig::default()
    };
    let cfg_err = MixerVcaSpillVisibilityMachine::new(bad_cfg);
    assert!(matches!(
        cfg_err,
        Err(MixerSpillVisibilityError::InvalidConfig { .. })
    ));
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("推子库可见宽度必须大于 0"));
    }

    let machine_res = MixerVcaSpillVisibilityMachine::new(SpillConfig::default());
    assert!(machine_res.is_ok());
    if let Ok(mut machine) = machine_res {
        let empty_name = machine.register_strip(make_strip(
            1,
            "   ",
            StripKind::Audio,
            1,
            None,
            None,
            None,
            DockZone::MainScroll,
        ));
        assert_eq!(
            empty_name,
            Err(MixerSpillVisibilityError::EmptyStripName {
                strip_id: StripId(1)
            })
        );
        if let Err(err) = empty_name {
            assert!(err.to_string().contains("名称不能为空"));
        }

        let clear_err = machine.apply_action(MixerSpillAction::ClearAllSpill {
            restore_snapshot: true,
        });
        assert_eq!(
            clear_err,
            Err(MixerSpillVisibilityError::EmptySnapshotStack)
        );
        if let Err(err) = clear_err {
            assert!(err.to_string().contains("可恢复的可见性快照"));
        }
    }
}

#[test]
fn test_vca_cycle_detection_blocks_registration() -> Result<(), MixerSpillVisibilityError> {
    let mut machine = MixerVcaSpillVisibilityMachine::new(SpillConfig::default())?;
    machine.register_strip(make_strip(
        10,
        "VCA 甲",
        StripKind::VcaMaster,
        10,
        None,
        None,
        Some(1),
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        11,
        "VCA 乙",
        StripKind::VcaMaster,
        11,
        None,
        None,
        Some(2),
        DockZone::MainScroll,
    ))?;

    let mut nested_a = BTreeSet::new();
    nested_a.insert(VcaGroupId(2));
    machine.register_vca_group(VcaGroupSpec {
        id: VcaGroupId(1),
        master_strip: StripId(10),
        member_strips: BTreeSet::new(),
        nested_vcas: nested_a,
        spill_priority: 1,
    })?;

    let mut nested_b = BTreeSet::new();
    nested_b.insert(VcaGroupId(1));
    let cycle_res = machine.register_vca_group(VcaGroupSpec {
        id: VcaGroupId(2),
        master_strip: StripId(11),
        member_strips: BTreeSet::new(),
        nested_vcas: nested_b,
        spill_priority: 2,
    });
    assert!(matches!(
        cycle_res,
        Err(MixerSpillVisibilityError::VcaCycleDetected { .. })
    ));
    if let Err(err) = cycle_res {
        assert!(err.to_string().contains("循环嵌套引用"));
    }
    Ok(())
}

#[test]
fn test_folder_cycle_detection_and_depth_limit() -> Result<(), MixerSpillVisibilityError> {
    let config = SpillConfig {
        max_folder_depth: 1,
        ..SpillConfig::default()
    };
    let mut machine = MixerVcaSpillVisibilityMachine::new(config)?;
    machine.register_strip(make_strip(
        1,
        "父文件夹",
        StripKind::Folder,
        1,
        None,
        Some(1),
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_strip(make_strip(
        2,
        "子文件夹",
        StripKind::Folder,
        2,
        Some(1),
        Some(2),
        None,
        DockZone::MainScroll,
    ))?;
    machine.register_folder(FolderNodeSpec {
        id: FolderId(1),
        header_strip: StripId(1),
        parent_folder: None,
        collapsed: false,
    })?;
    let depth_err = machine.register_folder(FolderNodeSpec {
        id: FolderId(2),
        header_strip: StripId(2),
        parent_folder: Some(FolderId(1)),
        collapsed: false,
    });
    assert!(matches!(
        depth_err,
        Err(MixerSpillVisibilityError::FolderDepthExceeded { .. })
    ));
    if let Err(err) = depth_err {
        assert!(err.to_string().contains("超过上限"));
    }
    Ok(())
}
