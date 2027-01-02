use super::{
    AuV2BankKind, AuV2FactoryPresetCatalog, AuV2FactoryPresetEntry, AuV2FallbackReason,
    AuV2MissingPresetFallbackPolicy, AuV2PresetBank, AuV2PresetBankConfig, AuV2PresetError,
    AuV2PresetSyncController, AuV2PresetSyncMode, AuV2PresetSyncState,
};

fn build_sample_catalog(config: AuV2PresetBankConfig) -> AuV2FactoryPresetCatalog {
    let mut catalog = match AuV2FactoryPresetCatalog::new(config) {
        Ok(c) => c,
        Err(err) => std::panic::panic_any(err),
    };
    let _ = catalog.register_bank(AuV2PresetBank {
        bank_id: 0,
        name: "核心音色".to_string(),
        kind: AuV2BankKind::Factory,
        vendor_tag: Some("UBD".to_string()),
    });
    let _ = catalog.register_bank(AuV2PresetBank {
        bank_id: 1,
        name: "氛围扩展".to_string(),
        kind: AuV2BankKind::Expansion,
        vendor_tag: Some("UBD".to_string()),
    });
    let _ = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 2,
        name: "温暖垫音".to_string(),
        bank_id: 1,
        category: Some("Pad".to_string()),
        is_default: false,
        version: 1,
        checksum: 1002,
    });
    let _ = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 0,
        name: "初始化音色".to_string(),
        bank_id: 0,
        category: Some("Init".to_string()),
        is_default: false,
        version: 1,
        checksum: 1000,
    });
    let _ = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 1,
        name: "明亮主奏".to_string(),
        bank_id: 0,
        category: Some("Lead".to_string()),
        is_default: true,
        version: 1,
        checksum: 1001,
    });
    catalog
}

#[test]
fn enum_returns_sorted_factory_presets_and_filters() {
    let catalog = build_sample_catalog(AuV2PresetBankConfig::default());
    assert_eq!(catalog.validate(), Ok(()));
    assert_eq!(catalog.bank_count(), 2);
    assert_eq!(catalog.preset_count(), 3);

    let all: Vec<i32> = catalog
        .enumerate_all()
        .iter()
        .map(|entry| entry.preset_number)
        .collect();
    assert_eq!(all, vec![0, 1, 2]);

    let bank0 = catalog.enumerate_by_bank(0);
    assert!(bank0.is_ok());
    if let Ok(entries) = bank0 {
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].preset_number, 0);
        assert_eq!(entries[1].preset_number, 1);
    }

    let pads = catalog.enumerate_by_category("pad");
    assert_eq!(pads.len(), 1);
    assert_eq!(pads[0].preset_number, 2);

    assert_eq!(catalog.index_of_number(1), Some(1));
    assert_eq!(catalog.number_at_index(2), Ok(2));
    assert!(matches!(
        catalog.number_at_index(9),
        Err(AuV2PresetError::SnapshotOutOfRange { index: 9, total: 3 })
    ));
}

#[test]
fn register_rejects_invalid_and_duplicate_entries() {
    let mut catalog = build_sample_catalog(AuV2PresetBankConfig::default());

    let negative_res = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: -2,
        name: "非法".to_string(),
        bank_id: 0,
        category: None,
        is_default: false,
        version: 1,
        checksum: 0,
    });
    assert!(matches!(
        negative_res,
        Err(AuV2PresetError::InvalidFactoryPresetNumber { number: -2 })
    ));
    if let Err(err) = negative_res {
        assert!(err.to_string().contains("非负整数"));
    }

    let dup_res = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 1,
        name: "重复编号".to_string(),
        bank_id: 0,
        category: None,
        is_default: false,
        version: 1,
        checksum: 0,
    });
    assert!(matches!(
        dup_res,
        Err(AuV2PresetError::DuplicatePresetNumber { number: 1 })
    ));

    let dup_default = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 3,
        name: "第二个默认".to_string(),
        bank_id: 0,
        category: None,
        is_default: true,
        version: 1,
        checksum: 0,
    });
    assert!(matches!(
        dup_default,
        Err(AuV2PresetError::MultipleDefaultPresets {
            first: 1,
            second: 3
        })
    ));

    let unknown_bank = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 4,
        name: "未知库".to_string(),
        bank_id: 99,
        category: None,
        is_default: false,
        version: 1,
        checksum: 0,
    });
    assert!(matches!(
        unknown_bank,
        Err(AuV2PresetError::UnknownBankId { bank_id: 99 })
    ));
}

#[test]
fn contiguous_check_detects_gaps() {
    let config = AuV2PresetBankConfig {
        require_contiguous_indices: true,
        ..AuV2PresetBankConfig::default()
    };
    let mut catalog = build_sample_catalog(config);
    let _ = catalog.register_preset(AuV2FactoryPresetEntry {
        preset_number: 5,
        name: "跳号预设".to_string(),
        bank_id: 0,
        category: None,
        is_default: false,
        version: 1,
        checksum: 1005,
    });
    assert!(matches!(
        catalog.validate(),
        Err(AuV2PresetError::NonContiguousPresetNumber {
            expected: 3,
            actual: 5
        })
    ));
}

#[test]
fn host_and_plugin_sync_with_fallback_policies() {
    let catalog = build_sample_catalog(AuV2PresetBankConfig::default());
    let mut controller = AuV2PresetSyncController::new(&catalog);
    assert_eq!(controller.effective_preset_number(), 1);
    assert_eq!(controller.sync_state(), AuV2PresetSyncState::Synchronized);

    let ok_outcome = controller.sync_from_host(&catalog, 2, 1);
    assert!(ok_outcome.is_ok());
    if let Ok(outcome) = ok_outcome {
        assert_eq!(outcome.effective_number, 2);
        assert!(!outcome.degraded);
    }

    let missing_outcome = controller.sync_from_host(&catalog, 42, 2);
    assert!(missing_outcome.is_ok());
    if let Ok(outcome) = missing_outcome {
        assert_eq!(outcome.effective_number, 1);
        assert!(outcome.degraded);
        assert_eq!(outcome.state, AuV2PresetSyncState::FallbackApplied);
        assert_eq!(
            outcome.reason,
            Some(AuV2FallbackReason::MissingPresetNumber)
        );
    }
    assert_eq!(controller.fallback_count(), 1);

    let report = controller.build_report(&catalog);
    assert_eq!(report.total_presets, 3);
    assert_eq!(report.effective_preset_number, 1);
    assert_eq!(report.fallback_count, 1);
}

#[test]
fn specific_fallback_and_keep_untitled_policies() {
    let specific_cfg = AuV2PresetBankConfig {
        fallback_policy: AuV2MissingPresetFallbackPolicy::SpecificPreset(0),
        ..AuV2PresetBankConfig::default()
    };
    let catalog = build_sample_catalog(specific_cfg);
    let mut controller = AuV2PresetSyncController::new(&catalog);
    let res = controller.sync_from_plugin(&catalog, 99, 1);
    assert!(res.is_ok());
    if let Ok(outcome) = res {
        assert_eq!(outcome.effective_number, 0);
        assert!(outcome.degraded);
    }

    let bad_cfg = AuV2PresetBankConfig {
        fallback_policy: AuV2MissingPresetFallbackPolicy::SpecificPreset(77),
        ..AuV2PresetBankConfig::default()
    };
    let bad_catalog = build_sample_catalog(bad_cfg);
    let mut bad_ctrl = AuV2PresetSyncController::new(&bad_catalog);
    let err = bad_ctrl.sync_from_host(&bad_catalog, 99, 1);
    assert!(matches!(
        err,
        Err(AuV2PresetError::FallbackPresetUnavailable {
            requested: 99,
            fallback: 77
        })
    ));

    let untitled_cfg = AuV2PresetBankConfig {
        fallback_policy: AuV2MissingPresetFallbackPolicy::KeepUntitledState,
        ..AuV2PresetBankConfig::default()
    };
    let untitled_catalog = build_sample_catalog(untitled_cfg);
    let mut untitled_ctrl = AuV2PresetSyncController::new(&untitled_catalog);
    let untitled_res = untitled_ctrl.sync_from_host(&untitled_catalog, 88, 1);
    assert!(untitled_res.is_ok());
    if let Ok(outcome) = untitled_res {
        assert_eq!(outcome.effective_number, -1);
        assert!(outcome.degraded);
        assert_eq!(outcome.effective_name, "未命名预设");
    }
}

#[test]
fn reconcile_strict_match_and_last_writer_wins() {
    let strict_cfg = AuV2PresetBankConfig {
        sync_mode: AuV2PresetSyncMode::StrictMatch,
        ..AuV2PresetBankConfig::default()
    };
    let catalog = build_sample_catalog(strict_cfg);
    let mut ctrl = AuV2PresetSyncController::new(&catalog);
    let _ = ctrl.sync_from_host(&catalog, 0, 1);
    assert!(ctrl.reconcile(&catalog).is_ok());

    let lww_cfg = AuV2PresetBankConfig {
        sync_mode: AuV2PresetSyncMode::LastWriterWins,
        ..AuV2PresetBankConfig::default()
    };
    let lww_catalog = build_sample_catalog(lww_cfg);
    let mut lww_ctrl = AuV2PresetSyncController::new(&lww_catalog);
    let _ = lww_ctrl.sync_from_host(&lww_catalog, 0, 10);
    let _ = lww_ctrl.sync_from_plugin(&lww_catalog, 2, 20);
    let outcome = lww_ctrl.reconcile(&lww_catalog);
    assert!(outcome.is_ok());
    if let Ok(res) = outcome {
        assert_eq!(res.effective_number, 2);
    }
}

#[test]
fn catalog_update_diff_and_step_cycling() {
    let old_catalog = build_sample_catalog(AuV2PresetBankConfig::default());
    let mut ctrl = AuV2PresetSyncController::new(&old_catalog);
    let _ = ctrl.sync_from_host(&old_catalog, 2, 1);
    assert_eq!(ctrl.effective_preset_number(), 2);

    let mut new_catalog = AuV2FactoryPresetCatalog::new(AuV2PresetBankConfig {
        fallback_policy: AuV2MissingPresetFallbackPolicy::LowestPresetNumber,
        ..AuV2PresetBankConfig::default()
    })
    .ok();
    if let Some(ref mut nc) = new_catalog {
        let _ = nc.register_bank(AuV2PresetBank {
            bank_id: 0,
            name: "核心音色".to_string(),
            kind: AuV2BankKind::Factory,
            vendor_tag: Some("UBD".to_string()),
        });
        let _ = nc.register_preset(AuV2FactoryPresetEntry {
            preset_number: 0,
            name: "初始化音色".to_string(),
            bank_id: 0,
            category: Some("Init".to_string()),
            is_default: false,
            version: 2,
            checksum: 2000,
        });
        let _ = nc.register_preset(AuV2FactoryPresetEntry {
            preset_number: 1,
            name: "明亮主奏 v2".to_string(),
            bank_id: 0,
            category: Some("Lead".to_string()),
            is_default: true,
            version: 2,
            checksum: 2001,
        });
        let _ = nc.register_preset(AuV2FactoryPresetEntry {
            preset_number: 3,
            name: "新增贝斯".to_string(),
            bank_id: 0,
            category: Some("Bass".to_string()),
            is_default: false,
            version: 1,
            checksum: 2003,
        });

        let diff = old_catalog.diff(nc);
        assert_eq!(diff.added, vec![3]);
        assert_eq!(diff.removed, vec![2]);
        assert_eq!(diff.renamed.len(), 1);
        assert_eq!(diff.version_bumped.len(), 2);

        let update_outcome = ctrl.apply_catalog_update(nc);
        assert!(update_outcome.is_ok());
        if let Ok(outcome) = update_outcome {
            assert_eq!(outcome.effective_number, 0);
            assert!(outcome.degraded);
            assert_eq!(
                outcome.reason,
                Some(AuV2FallbackReason::RemovedDuringCatalogUpdate)
            );
        }

        let stepped = ctrl.step_preset(nc, -1, true);
        assert!(stepped.is_ok());
        if let Ok(outcome) = stepped {
            assert_eq!(outcome.effective_number, 3);
        }
    }
}

#[test]
fn user_modified_marks_untitled_and_remembers_last_valid() {
    let catalog = build_sample_catalog(AuV2PresetBankConfig {
        fallback_policy: AuV2MissingPresetFallbackPolicy::LastKnownValid,
        ..AuV2PresetBankConfig::default()
    });
    let mut ctrl = AuV2PresetSyncController::new(&catalog);
    let _ = ctrl.sync_from_host(&catalog, 2, 1);
    ctrl.mark_user_modified(Some("自定义垫音"));
    assert!(ctrl.is_user_dirty());
    assert_eq!(ctrl.effective_preset_number(), -1);
    assert_eq!(ctrl.effective_name(), "自定义垫音");
    assert_eq!(ctrl.last_valid_factory_number(), Some(2));
    assert_eq!(ctrl.sync_state(), AuV2PresetSyncState::UntitledModified);

    let fallback = ctrl.sync_from_host(&catalog, 999, 2);
    assert!(fallback.is_ok());
    if let Ok(outcome) = fallback {
        assert_eq!(outcome.effective_number, 2);
        assert!(outcome.degraded);
    }
}
