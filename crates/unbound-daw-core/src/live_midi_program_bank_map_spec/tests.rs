use std::collections::BTreeSet;

use super::{
    AuditAction, BankSelectMode, MidiEndpointKey, MidiProgramBankAddress, MidiWireMessage,
    PresetSlotSpec, ProgramBankMapError, ProgramBankMapRegistry, ProgramSwitchStep,
    ProgramSwitchTransaction,
};

fn make_slot(
    slot_id: &str,
    name: &str,
    port: &str,
    channel: u8,
    msb: u8,
    lsb: u8,
    program: u8,
    mode: BankSelectMode,
    settle_ms: u32,
    protected: bool,
) -> PresetSlotSpec {
    let mut tags = BTreeSet::new();
    tags.insert(String::from("演出现场"));
    PresetSlotSpec {
        slot_id: String::from(slot_id),
        display_name: String::from(name),
        address: MidiProgramBankAddress {
            port_id: String::from(port),
            channel,
            bank_msb: msb,
            bank_lsb: lsb,
            program,
            mode,
        },
        min_settle_ms: settle_ms,
        protected,
        tags,
    }
}

fn assert_chinese_error(err: &ProgramBankMapError) {
    let text = err.to_string();
    assert!(!text.is_empty());
    assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
}

#[test]
fn register_slot_validates_midi_bounds_and_bank_modes() {
    let mut reg = ProgramBankMapRegistry::new();

    let bad_channel = make_slot(
        "s-bad-ch",
        "非法通道",
        "synth-a",
        0,
        1,
        2,
        10,
        BankSelectMode::MsbAndLsb,
        20,
        false,
    );
    let err = reg.register_slot(bad_channel, 100);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::InvalidMidiChannel { channel: 0 })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let bad_msb = make_slot(
        "s-bad-msb",
        "高位越界",
        "synth-a",
        1,
        128,
        0,
        10,
        BankSelectMode::MsbAndLsb,
        20,
        false,
    );
    let err = reg.register_slot(bad_msb, 101);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::MidiValueOutOfRange { value: 128, .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let bad_mode = make_slot(
        "s-bad-mode",
        "模式不匹配",
        "synth-a",
        1,
        2,
        3,
        10,
        BankSelectMode::MsbOnly,
        20,
        false,
    );
    let err = reg.register_slot(bad_mode, 102);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::BankModeMismatch {
            mode: BankSelectMode::MsbOnly,
            bank_msb: 2,
            bank_lsb: 3
        })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let bad_settle = make_slot(
        "s-bad-settle",
        "稳定时间超限",
        "synth-a",
        1,
        0,
        0,
        10,
        BankSelectMode::ProgramOnly,
        10_001,
        false,
    );
    let err = reg.register_slot(bad_settle, 103);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::SettleTimeExceeded {
            settle_ms: 10_001,
            ..
        })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }
}

#[test]
fn register_slot_rejects_duplicate_id_and_hardware_address() {
    let mut reg = ProgramBankMapRegistry::new();
    let slot_a = make_slot(
        "lead-01",
        "主奏合成器",
        "nord-stage",
        1,
        4,
        12,
        45,
        BankSelectMode::MsbAndLsb,
        35,
        false,
    );
    assert!(reg.register_slot(slot_a, 100).is_ok());

    let dup_id = make_slot(
        "lead-01",
        "重复编号",
        "nord-stage",
        2,
        0,
        0,
        1,
        BankSelectMode::ProgramOnly,
        10,
        false,
    );
    let err = reg.register_slot(dup_id, 105);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::DuplicateSlotId { .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let dup_hw = make_slot(
        "lead-02",
        "重复地址",
        "nord-stage",
        1,
        4,
        12,
        45,
        BankSelectMode::MsbAndLsb,
        20,
        false,
    );
    let err = reg.register_slot(dup_hw, 110);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::DuplicateHardwareAddress { .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }
}

#[test]
fn commit_emits_cc0_cc32_pc_order_and_updates_active_state() {
    let mut reg = ProgramBankMapRegistry::new();
    assert!(
        reg.register_slot(
            make_slot(
                "piano-grand",
                "三角钢琴",
                "keys-main",
                1,
                8,
                16,
                2,
                BankSelectMode::MsbAndLsb,
                40,
                false
            ),
            1000
        )
        .is_ok()
    );
    assert!(
        reg.register_slot(
            make_slot(
                "pad-warm",
                "温暖铺底",
                "keys-main",
                2,
                0,
                5,
                19,
                BankSelectMode::LsbOnly,
                25,
                false
            ),
            1010
        )
        .is_ok()
    );

    let tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-cue-01"),
        cue_name: String::from("第一幕开场"),
        requested_at_ms: 2000,
        operator: String::from("舞台音响师甲"),
        max_total_latency_ms: 150,
        steps: vec![
            ProgramSwitchStep {
                order_index: 1,
                slot_id: String::from("piano-grand"),
                allow_override_protected: false,
                pre_delay_ms: 10,
            },
            ProgramSwitchStep {
                order_index: 2,
                slot_id: String::from("pad-warm"),
                allow_override_protected: false,
                pre_delay_ms: 15,
            },
        ],
    };

    let receipt = reg.commit_transaction(&tx);
    assert!(receipt.is_ok());
    if let Ok(r) = receipt {
        assert_eq!(r.affected_channels, 2);
        assert_eq!(r.total_estimated_ms, 90);
        assert_eq!(
            r.wire_messages,
            vec![
                MidiWireMessage::ControlChange {
                    port_id: String::from("keys-main"),
                    channel: 1,
                    controller: 0,
                    value: 8,
                },
                MidiWireMessage::ControlChange {
                    port_id: String::from("keys-main"),
                    channel: 1,
                    controller: 32,
                    value: 16,
                },
                MidiWireMessage::ProgramChange {
                    port_id: String::from("keys-main"),
                    channel: 1,
                    program: 2,
                },
                MidiWireMessage::ControlChange {
                    port_id: String::from("keys-main"),
                    channel: 2,
                    controller: 32,
                    value: 5,
                },
                MidiWireMessage::ProgramChange {
                    port_id: String::from("keys-main"),
                    channel: 2,
                    program: 19,
                },
            ]
        );
    }

    let ep1 = MidiEndpointKey::new("keys-main", 1);
    let ep2 = MidiEndpointKey::new("keys-main", 2);
    assert_eq!(
        reg.active_preset(&ep1).map(|p| p.slot_id.as_str()),
        Some("piano-grand")
    );
    assert_eq!(
        reg.active_preset(&ep2).map(|p| p.slot_id.as_str()),
        Some("pad-warm")
    );
    assert!(reg.verify_audit_integrity().is_ok());
}

#[test]
fn transaction_rejects_batch_channel_conflict_and_out_of_order_steps() {
    let mut reg = ProgramBankMapRegistry::new();
    assert!(
        reg.register_slot(
            make_slot(
                "ch1-a",
                "音色甲",
                "rack-1",
                3,
                1,
                0,
                10,
                BankSelectMode::MsbOnly,
                20,
                false
            ),
            100
        )
        .is_ok()
    );
    assert!(
        reg.register_slot(
            make_slot(
                "ch1-b",
                "音色乙",
                "rack-1",
                3,
                1,
                0,
                11,
                BankSelectMode::MsbOnly,
                20,
                false
            ),
            110
        )
        .is_ok()
    );

    let out_of_order = ProgramSwitchTransaction {
        transaction_id: String::from("tx-bad-order"),
        cue_name: String::from("副歌切换"),
        requested_at_ms: 200,
        operator: String::from("音响师"),
        max_total_latency_ms: 200,
        steps: vec![ProgramSwitchStep {
            order_index: 2,
            slot_id: String::from("ch1-a"),
            allow_override_protected: false,
            pre_delay_ms: 0,
        }],
    };
    let err = reg.commit_transaction(&out_of_order);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::InvalidStepOrder {
            required_index: 1,
            actual_index: 2,
            ..
        })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let conflict_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-conflict"),
        cue_name: String::from("副歌切换"),
        requested_at_ms: 210,
        operator: String::from("音响师"),
        max_total_latency_ms: 200,
        steps: vec![
            ProgramSwitchStep {
                order_index: 1,
                slot_id: String::from("ch1-a"),
                allow_override_protected: false,
                pre_delay_ms: 0,
            },
            ProgramSwitchStep {
                order_index: 2,
                slot_id: String::from("ch1-b"),
                allow_override_protected: false,
                pre_delay_ms: 0,
            },
        ],
    };
    let err = reg.commit_transaction(&conflict_tx);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::ChannelConflictInBatch { channel: 3, .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    assert!(
        reg.active_preset(&MidiEndpointKey::new("rack-1", 3))
            .is_none()
    );
    let summary = reg.audit_summary();
    assert_eq!(summary.rejected_count, 2);
    assert_eq!(summary.commit_count, 0);
}

#[test]
fn protected_slot_and_channel_lock_guard_live_switching() {
    let mut reg = ProgramBankMapRegistry::new();
    assert!(
        reg.register_slot(
            make_slot(
                "click-safe",
                "节拍器主音色",
                "click-port",
                10,
                0,
                0,
                0,
                BankSelectMode::ProgramOnly,
                10,
                true
            ),
            100
        )
        .is_ok()
    );
    assert!(
        reg.register_slot(
            make_slot(
                "click-alt",
                "备用打击乐",
                "click-port",
                10,
                0,
                0,
                1,
                BankSelectMode::ProgramOnly,
                10,
                false
            ),
            110
        )
        .is_ok()
    );

    let init_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-init"),
        cue_name: String::from("初始化节拍器"),
        requested_at_ms: 200,
        operator: String::from("导演组"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("click-safe"),
            allow_override_protected: false,
            pre_delay_ms: 0,
        }],
    };
    assert!(reg.commit_transaction(&init_tx).is_ok());

    let blocked_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-override-fail"),
        cue_name: String::from("误触切换"),
        requested_at_ms: 300,
        operator: String::from("助手"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("click-alt"),
            allow_override_protected: false,
            pre_delay_ms: 0,
        }],
    };
    let err = reg.commit_transaction(&blocked_tx);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::ProtectedSlotRequiresOverride { channel: 10, .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let endpoint = MidiEndpointKey::new("click-port", 10);
    assert!(
        reg.lock_channel(endpoint.clone(), "独奏段落锁定", 350)
            .is_ok()
    );

    let locked_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-locked"),
        cue_name: String::from("强制切换尝试"),
        requested_at_ms: 400,
        operator: String::from("助手"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("click-alt"),
            allow_override_protected: true,
            pre_delay_ms: 0,
        }],
    };
    let err = reg.commit_transaction(&locked_tx);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::ChannelLocked { channel: 10, .. })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    assert_eq!(reg.unlock_channel(&endpoint, 450), Ok(true));
    let allowed_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-override-ok"),
        cue_name: String::from("授权切换"),
        requested_at_ms: 500,
        operator: String::from("主控"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("click-alt"),
            allow_override_protected: true,
            pre_delay_ms: 5,
        }],
    };
    assert!(reg.commit_transaction(&allowed_tx).is_ok());
    assert_eq!(
        reg.active_preset(&endpoint).map(|p| p.slot_id.as_str()),
        Some("click-alt")
    );
}

#[test]
fn snapshot_and_one_click_rollback_restores_previous_state_and_audits() {
    let mut reg = ProgramBankMapRegistry::new();
    assert!(
        reg.register_slot(
            make_slot(
                "bass-clean",
                "清音贝斯",
                "bass-rig",
                4,
                2,
                1,
                32,
                BankSelectMode::MsbAndLsb,
                20,
                false
            ),
            100
        )
        .is_ok()
    );
    assert!(
        reg.register_slot(
            make_slot(
                "bass-fuzz",
                "失真贝斯",
                "bass-rig",
                4,
                2,
                2,
                33,
                BankSelectMode::MsbAndLsb,
                25,
                false
            ),
            110
        )
        .is_ok()
    );
    assert!(
        reg.register_slot(
            make_slot(
                "fx-riser",
                "氛围上行音效",
                "fx-rig",
                5,
                0,
                0,
                77,
                BankSelectMode::ProgramOnly,
                15,
                false
            ),
            120
        )
        .is_ok()
    );

    let tx1 = ProgramSwitchTransaction {
        transaction_id: String::from("tx-001"),
        cue_name: String::from("主歌"),
        requested_at_ms: 200,
        operator: String::from("主控"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("bass-clean"),
            allow_override_protected: false,
            pre_delay_ms: 0,
        }],
    };
    let r1 = reg.commit_transaction(&tx1);
    assert!(r1.is_ok());

    let tx2 = ProgramSwitchTransaction {
        transaction_id: String::from("tx-002"),
        cue_name: String::from("高潮"),
        requested_at_ms: 300,
        operator: String::from("主控"),
        max_total_latency_ms: 100,
        steps: vec![
            ProgramSwitchStep {
                order_index: 1,
                slot_id: String::from("bass-fuzz"),
                allow_override_protected: false,
                pre_delay_ms: 5,
            },
            ProgramSwitchStep {
                order_index: 2,
                slot_id: String::from("fx-riser"),
                allow_override_protected: false,
                pre_delay_ms: 5,
            },
        ],
    };
    let r2 = reg.commit_transaction(&tx2);
    assert!(r2.is_ok());

    let bass_ep = MidiEndpointKey::new("bass-rig", 4);
    let fx_ep = MidiEndpointKey::new("fx-rig", 5);
    assert_eq!(
        reg.active_preset(&bass_ep).map(|p| p.slot_id.as_str()),
        Some("bass-fuzz")
    );
    assert_eq!(
        reg.active_preset(&fx_ep).map(|p| p.slot_id.as_str()),
        Some("fx-riser")
    );

    let rb = reg.rollback_last(400, false);
    assert!(rb.is_ok());
    if let Ok(receipt) = rb {
        assert_eq!(receipt.origin_transaction_id, "tx-002");
        assert_eq!(receipt.restored_channels, 1);
        assert_eq!(receipt.cleared_channels, 1);
        assert_eq!(receipt.wire_messages.len(), 3);
        let snap = reg.snapshot(&receipt.snapshot_id);
        assert_eq!(snap.map(|s| s.rolled_back), Some(true));

        let dup_rb = reg.rollback_by_snapshot(&receipt.snapshot_id, 410, false);
        assert!(matches!(
            dup_rb,
            Err(ProgramBankMapError::SnapshotAlreadyRolledBack { .. })
        ));
        if let Err(e) = dup_rb {
            assert_chinese_error(&e);
        }
    }

    assert_eq!(
        reg.active_preset(&bass_ep).map(|p| p.slot_id.as_str()),
        Some("bass-clean")
    );
    assert!(reg.active_preset(&fx_ep).is_none());

    let rb_first = reg.rollback_last(500, false);
    assert!(rb_first.is_ok());
    assert!(reg.active_preset(&bass_ep).is_none());

    let rb_empty = reg.rollback_last(510, false);
    assert!(matches!(
        rb_empty,
        Err(ProgramBankMapError::NoRollbackableSnapshot)
    ));
    if let Err(e) = rb_empty {
        assert_chinese_error(&e);
    }

    let summary = reg.audit_summary();
    assert_eq!(summary.registered_slots, 3);
    assert_eq!(summary.commit_count, 2);
    assert_eq!(summary.rollback_count, 2);
    assert_eq!(summary.active_snapshots, 0);
    assert!(
        reg.audit_log()
            .iter()
            .any(|r| r.action == AuditAction::Rollback)
    );
    assert!(reg.verify_audit_integrity().is_ok());
}

#[test]
fn latency_budget_and_duplicate_transaction_are_enforced() {
    let mut reg = ProgramBankMapRegistry::new();
    assert!(
        reg.register_slot(
            make_slot(
                "organ-01",
                "管风琴",
                "keys-b",
                6,
                0,
                0,
                16,
                BankSelectMode::ProgramOnly,
                80,
                false
            ),
            100
        )
        .is_ok()
    );

    let over_budget = ProgramSwitchTransaction {
        transaction_id: String::from("tx-over"),
        cue_name: String::from("超预算切换"),
        requested_at_ms: 200,
        operator: String::from("音响师"),
        max_total_latency_ms: 50,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("organ-01"),
            allow_override_protected: false,
            pre_delay_ms: 10,
        }],
    };
    let err = reg.plan_transaction(&over_budget);
    assert!(matches!(
        err,
        Err(ProgramBankMapError::LatencyBudgetExceeded {
            estimated_ms: 90,
            budget_ms: 50,
            ..
        })
    ));
    if let Err(e) = err {
        assert_chinese_error(&e);
    }

    let ok_tx = ProgramSwitchTransaction {
        transaction_id: String::from("tx-ok"),
        cue_name: String::from("正常切换"),
        requested_at_ms: 220,
        operator: String::from("音响师"),
        max_total_latency_ms: 100,
        steps: vec![ProgramSwitchStep {
            order_index: 1,
            slot_id: String::from("organ-01"),
            allow_override_protected: false,
            pre_delay_ms: 10,
        }],
    };
    assert!(reg.commit_transaction(&ok_tx).is_ok());

    let dup_err = reg.commit_transaction(&ok_tx);
    assert!(matches!(
        dup_err,
        Err(ProgramBankMapError::DuplicateTransactionId { .. })
    ));
    if let Err(e) = dup_err {
        assert_chinese_error(&e);
    }
    assert!(reg.slot("organ-01").is_some());
    assert!(reg.verify_audit_integrity().is_ok());
}
