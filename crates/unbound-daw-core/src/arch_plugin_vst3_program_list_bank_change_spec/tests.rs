use super::*;

fn sample_entry(
    index: usize,
    name: &str,
    category: &str,
    msb: u8,
    lsb: u8,
    program_number: u8,
    flags: ProgramFlags,
) -> ProgramEntry {
    ProgramEntry {
        index,
        name: String::from(name),
        category: String::from(category),
        bank: BankAddress { msb, lsb },
        program_number,
        flags,
        custom_attributes: BTreeMap::new(),
    }
}

fn sample_list() -> ProgramListInfo {
    let entries = vec![
        sample_entry(0, "暖钢琴", "Keys", 0, 0, 0, ProgramFlags::default()),
        sample_entry(
            1,
            "内部调试音色",
            "Keys",
            0,
            0,
            1,
            ProgramFlags {
                is_hidden: true,
                is_deprecated: false,
                is_read_only: true,
            },
        ),
        sample_entry(
            2,
            "旧版合成贝斯",
            "Bass",
            0,
            0,
            2,
            ProgramFlags {
                is_hidden: false,
                is_deprecated: true,
                is_read_only: false,
            },
        ),
        sample_entry(3, "   ", "Pad", 0, 0, 3, ProgramFlags::default()),
        sample_entry(4, "Init", "Lead", 0, 0, 4, ProgramFlags::default()),
        sample_entry(5, "宽弦乐组", "Strings", 1, 2, 0, ProgramFlags::default()),
        sample_entry(6, "明亮铜管", "Brass", 1, 2, 1, ProgramFlags::default()),
        sample_entry(7, "内部测试槽", "Misc", 2, 0, 0, ProgramFlags::default()),
    ];
    ProgramListInfo {
        id: 1,
        name: String::from("主音色库"),
        program_count: entries.len(),
        max_programs_per_bank: 128,
        entries,
    }
}

#[test]
fn bank_address_round_trip_and_bounds() {
    let bank = BankAddress::new(3, 45).ok();
    assert_eq!(bank, Some(BankAddress { msb: 3, lsb: 45 }));
    let combined = BankAddress { msb: 3, lsb: 45 }.combined();
    assert_eq!(
        BankAddress::from_combined(combined),
        Ok(BankAddress { msb: 3, lsb: 45 })
    );
    assert_eq!(format!("{}", BankAddress { msb: 3, lsb: 45 }), "3:45");
    assert!(matches!(
        BankAddress::new(128, 0),
        Err(ProgramListError::InvalidMidiByte { .. })
    ));
    assert!(matches!(
        BankAddress::new(0, 200),
        Err(ProgramListError::InvalidMidiByte { .. })
    ));
    assert!(matches!(
        BankAddress::from_combined(16384),
        Err(ProgramListError::InvalidCombinedBank { value: 16384 })
    ));
}

#[test]
fn register_and_validate_program_list() {
    let mut registry = ProgramListBankRegistry::new(HiddenFilterPolicy::default_strict(), 8).ok();
    assert!(registry.is_some());
    if let Some(ref mut reg) = registry {
        let mut bad_count = sample_list();
        bad_count.program_count = 1;
        assert!(matches!(
            reg.register_list(bad_count),
            Err(ProgramListError::InvalidProgramCount { .. })
        ));

        let mut dup_idx = sample_list();
        dup_idx.entries[1].index = 0;
        assert!(matches!(
            reg.register_list(dup_idx),
            Err(ProgramListError::DuplicateProgramIndex { .. })
        ));

        let mut dup_bank_prog = sample_list();
        dup_bank_prog.entries[1].program_number = 0;
        assert!(matches!(
            reg.register_list(dup_bank_prog),
            Err(ProgramListError::DuplicateBankProgram { .. })
        ));

        assert!(reg.register_list(sample_list()).is_ok());
        assert!(matches!(
            reg.register_list(sample_list()),
            Err(ProgramListError::ListAlreadyExists { list_id: 1 })
        ));
    }
}

#[test]
fn hidden_filter_classifies_all_reasons() {
    let mut policy = HiddenFilterPolicy::default_strict();
    policy.blocked_banks.insert(BankAddress { msb: 2, lsb: 0 });
    let mut reg = match ProgramListBankRegistry::new(policy, 16) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(reg.register_list(sample_list()).is_ok());
    assert!(
        reg.bind_unit(0, String::from("主单元"), 1, BankAddress::root())
            .is_ok()
    );

    let view = match reg.visible_programs_for_bank(0, BankAddress::root()) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].display_label(), "000 暖钢琴");
    assert_eq!(
        view.hidden_counts.get(&ProgramVisibility::HiddenByFlag),
        Some(&1)
    );
    assert_eq!(
        view.hidden_counts
            .get(&ProgramVisibility::HiddenByDeprecated),
        Some(&1)
    );
    assert_eq!(
        view.hidden_counts
            .get(&ProgramVisibility::HiddenByEmptyName),
        Some(&1)
    );
    assert_eq!(
        view.hidden_counts
            .get(&ProgramVisibility::HiddenByPlaceholder),
        Some(&1)
    );

    let summary = match reg.audit_hidden_summary(1) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(summary.get(&ProgramVisibility::Visible), Some(&3));
    assert_eq!(
        summary.get(&ProgramVisibility::HiddenByBankPolicy),
        Some(&1)
    );

    let banks = match reg.available_banks(0) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(banks.contains(&BankAddress { msb: 0, lsb: 0 }));
    assert!(banks.contains(&BankAddress { msb: 1, lsb: 2 }));
    assert!(!banks.contains(&BankAddress { msb: 2, lsb: 0 }));
}

#[test]
fn immediate_and_deferred_bank_switch_flow() {
    let mut reg = match ProgramListBankRegistry::new(HiddenFilterPolicy::default_strict(), 2) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(reg.register_list(sample_list()).is_ok());
    assert!(
        reg.bind_unit(0, String::from("根单元"), 1, BankAddress::root())
            .is_ok()
    );
    assert!(
        reg.bind_unit(1, String::from("子单元"), 1, BankAddress::root())
            .is_ok()
    );

    let no_change = reg.switch_bank(BankSwitchRequest {
        unit_id: 0,
        list_id: 1,
        target_bank: BankAddress::root(),
        target_program: None,
        mode: BankSwitchMode::Immediate,
    });
    assert_eq!(
        no_change,
        Ok(BankSwitchOutcome::NoChange {
            unit_id: 0,
            list_id: 1,
            bank: BankAddress::root(),
        })
    );

    let switched = reg.switch_bank(BankSwitchRequest {
        unit_id: 0,
        list_id: 1,
        target_bank: BankAddress { msb: 1, lsb: 2 },
        target_program: Some(1),
        mode: BankSwitchMode::Immediate,
    });
    assert_eq!(
        switched,
        Ok(BankSwitchOutcome::Switched {
            unit_id: 0,
            list_id: 1,
            previous_bank: BankAddress::root(),
            new_bank: BankAddress { msb: 1, lsb: 2 },
            active_program: Some(6),
            visible_count: 2,
        })
    );

    let followed = reg.switch_bank(BankSwitchRequest {
        unit_id: 1,
        list_id: 1,
        target_bank: BankAddress::root(),
        target_program: None,
        mode: BankSwitchMode::FollowUnitRoot,
    });
    assert_eq!(
        followed,
        Ok(BankSwitchOutcome::Switched {
            unit_id: 1,
            list_id: 1,
            previous_bank: BankAddress::root(),
            new_bank: BankAddress { msb: 1, lsb: 2 },
            active_program: Some(5),
            visible_count: 2,
        })
    );

    let deferred = reg.switch_bank(BankSwitchRequest {
        unit_id: 0,
        list_id: 1,
        target_bank: BankAddress::root(),
        target_program: None,
        mode: BankSwitchMode::DeferredOnProgramChange,
    });
    assert!(matches!(deferred, Ok(BankSwitchOutcome::Deferred { .. })));

    let selected = reg.select_program(0, 0);
    assert!(matches!(selected, Ok(entry) if entry.name == "暖钢琴"));
    assert_eq!(reg.history().len(), 2);
}

#[test]
fn select_hidden_program_and_policy_update_errors() {
    let mut reg = match ProgramListBankRegistry::new(HiddenFilterPolicy::default_strict(), 4) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(reg.register_list(sample_list()).is_ok());
    assert!(
        reg.bind_unit(0, String::from("主单元"), 1, BankAddress::root())
            .is_ok()
    );

    let hidden_err = reg.select_program(0, 1);
    assert!(matches!(
        hidden_err,
        Err(ProgramListError::ProgramHidden {
            reason: ProgramVisibility::HiddenByFlag,
            ..
        })
    ));

    let msg = format!(
        "{}",
        ProgramListError::ProgramHidden {
            list_id: 1,
            bank: BankAddress::root(),
            program_number: 1,
            reason: ProgramVisibility::HiddenByFlag,
        }
    );
    assert!(msg.contains("已被隐藏"));

    reg.set_filter_policy(HiddenFilterPolicy::allow_all());
    let now_visible = reg.select_program(0, 1);
    assert!(matches!(now_visible, Ok(entry) if entry.index == 1));
    assert!(reg.unbind_unit(0).is_ok());
    assert!(matches!(
        reg.active_binding(0),
        Err(ProgramListError::UnitNotBound { unit_id: 0 })
    ));
}
