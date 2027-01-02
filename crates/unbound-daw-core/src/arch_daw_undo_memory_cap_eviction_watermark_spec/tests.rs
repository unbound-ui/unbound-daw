use super::{
    BranchId, EvictionActionKind, EvictionStrategy, PayloadStorageTier, ProtectionReason,
    UndoEntryId, UndoEntryPushSpec, UndoGroupId, UndoMemoryCapPolicy, UndoPayloadKind,
    UndoStackMemoryGovernor, UndoWatermarkError, WatermarkBand,
};
use std::collections::BTreeMap;

fn base_test_policy(hard_cap_bytes: u64, strategy: EvictionStrategy) -> UndoMemoryCapPolicy {
    UndoMemoryCapPolicy {
        hard_cap_bytes,
        target_low_watermark_bps: 6_000,
        warning_watermark_bps: 7_000,
        high_watermark_bps: 8_000,
        critical_watermark_bps: 9_500,
        min_retained_undo_steps: 2,
        max_entry_count: 64,
        max_single_entry_bytes: hard_cap_bytes / 2,
        metadata_stub_bytes: 64,
        protect_savepoint: true,
        protect_redo_stack: false,
        allow_disk_spill: true,
        allow_in_memory_compression: true,
        compression_ratio_bps: 5_000,
        eviction_strategy: strategy,
        hysteresis_cooldown_ticks: 0,
        category_budgets_bytes: BTreeMap::new(),
    }
}

fn make_spec(
    id: u64,
    kind: UndoPayloadKind,
    raw_payload_bytes: u64,
    compressible: bool,
) -> UndoEntryPushSpec {
    UndoEntryPushSpec {
        entry_id: UndoEntryId(id),
        label: format!("操作步骤{}", id),
        kind,
        raw_payload_bytes,
        branch_id: BranchId(1),
        structural_anchor: false,
        compressible,
    }
}

#[test]
fn policy_validation_rejects_invalid_thresholds_in_zh() {
    let mut bad_cap = UndoMemoryCapPolicy::desktop_default();
    bad_cap.hard_cap_bytes = 0;
    let err = bad_cap.validate();
    assert_eq!(
        err,
        Err(UndoWatermarkError::InvalidHardCapBytes { hard_cap_bytes: 0 })
    );
    if let Err(e) = err {
        assert!(e.message_zh().contains("硬上限无效"));
    }

    let mut bad_order = UndoMemoryCapPolicy::desktop_default();
    bad_order.target_low_watermark_bps = 8_000;
    bad_order.warning_watermark_bps = 7_500;
    let order_err = bad_order.validate();
    assert!(matches!(
        order_err,
        Err(UndoWatermarkError::InvalidWatermarkOrder { .. })
    ));
    if let Err(e) = order_err {
        assert!(e.message_zh().contains("水位阈值顺序无效"));
    }

    let mut bad_ratio = UndoMemoryCapPolicy::desktop_default();
    bad_ratio.compression_ratio_bps = 9_900;
    assert!(matches!(
        bad_ratio.validate(),
        Err(UndoWatermarkError::InvalidCompressionRatioBps { .. })
    ));

    let mut bad_cat = UndoMemoryCapPolicy::desktop_default();
    bad_cat
        .category_budgets_bytes
        .insert(UndoPayloadKind::MidiEventDelta, bad_cat.hard_cap_bytes + 1);
    assert!(matches!(
        bad_cat.validate(),
        Err(UndoWatermarkError::InvalidCategoryBudget { .. })
    ));
}

#[test]
fn fifo_watermark_hysteresis_drains_from_high_to_low() -> Result<(), String> {
    let mut policy = base_test_policy(10_000, EvictionStrategy::FifoOldestFirst);
    policy.allow_disk_spill = false;
    policy.allow_in_memory_compression = false;
    policy.min_retained_undo_steps = 1;

    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(1, UndoPayloadKind::MidiEventDelta, 3_000, false))
        .map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(2, UndoPayloadKind::MidiEventDelta, 3_000, false))
        .map_err(|e| e.message_zh())?;
    assert_eq!(gov.evaluate_watermark().band, WatermarkBand::Normal);

    let out3 = gov
        .push_entry(make_spec(3, UndoPayloadKind::MidiEventDelta, 1_500, false))
        .map_err(|e| e.message_zh())?;
    assert_eq!(out3.watermark.band, WatermarkBand::Warning);
    assert_eq!(out3.eviction_report.dropped_count, 0);

    let out4 = gov
        .push_entry(make_spec(4, UndoPayloadKind::MidiEventDelta, 1_500, false))
        .map_err(|e| e.message_zh())?;
    assert_eq!(
        out4.eviction_report.band_before,
        WatermarkBand::HighEvicting
    );
    assert_eq!(out4.eviction_report.band_after, WatermarkBand::Normal);
    assert_eq!(out4.eviction_report.dropped_count, 1);
    assert_eq!(out4.watermark.total_ram_bytes, 6_000);
    assert!(gov.entry(UndoEntryId(1)).is_none());
    assert!(gov.entry(UndoEntryId(4)).is_some());

    let audit = gov.audit_invariants();
    assert!(audit.passed);
    assert_eq!(audit.verified_ram_bytes, 6_000);
    Ok(())
}

#[test]
fn spill_before_drop_compresses_and_spills_before_dropping() -> Result<(), String> {
    let mut policy = base_test_policy(10_000, EvictionStrategy::SpillBeforeDrop);
    policy.min_retained_undo_steps = 1;
    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;

    gov.push_entry(make_spec(
        1,
        UndoPayloadKind::AudioWaveformBuffer,
        4_000,
        true,
    ))
    .map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(
        2,
        UndoPayloadKind::PluginStateChunk,
        3_500,
        false,
    ))
    .map_err(|e| e.message_zh())?;
    let out3 = gov
        .push_entry(make_spec(
            3,
            UndoPayloadKind::ParameterAutomation,
            2_000,
            false,
        ))
        .map_err(|e| e.message_zh())?;

    assert_eq!(out3.eviction_report.dropped_count, 0);
    assert!(out3.eviction_report.compressed_count > 0 || out3.eviction_report.spilled_count > 0);
    assert!(out3.watermark.total_ram_bytes <= 6_000);
    assert!(gov.entry(UndoEntryId(1)).is_some());
    assert!(gov.entry(UndoEntryId(2)).is_some());
    assert!(gov.entry(UndoEntryId(3)).is_some());

    let audit = gov.audit_invariants();
    assert!(audit.passed);
    Ok(())
}

#[test]
fn savepoint_pin_and_open_transaction_protect_entries() -> Result<(), String> {
    let mut policy = base_test_policy(10_000, EvictionStrategy::FifoOldestFirst);
    policy.allow_disk_spill = false;
    policy.allow_in_memory_compression = false;
    policy.min_retained_undo_steps = 1;

    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(1, UndoPayloadKind::MidiEventDelta, 3_000, false))
        .map_err(|e| e.message_zh())?;
    gov.mark_savepoint(UndoEntryId(1))
        .map_err(|e| e.message_zh())?;

    gov.push_entry(make_spec(2, UndoPayloadKind::MidiEventDelta, 3_000, false))
        .map_err(|e| e.message_zh())?;
    gov.pin_entry(UndoEntryId(2)).map_err(|e| e.message_zh())?;

    gov.begin_transaction(UndoGroupId(77))
        .map_err(|e| e.message_zh())?;
    let out3 = gov
        .push_entry(make_spec(3, UndoPayloadKind::MidiEventDelta, 3_000, false))
        .map_err(|e| e.message_zh())?;

    assert!(out3.eviction_report.blocked_by_protection);
    assert_eq!(out3.eviction_report.dropped_count, 0);
    assert!(
        gov.entry_protections(UndoEntryId(1))
            .contains(&ProtectionReason::SavedCheckpoint)
    );
    assert!(
        gov.entry_protections(UndoEntryId(2))
            .contains(&ProtectionReason::UserPinned)
    );
    assert!(
        gov.entry_protections(UndoEntryId(3))
            .contains(&ProtectionReason::OpenTransaction)
    );

    gov.unpin_entry(UndoEntryId(2))
        .map_err(|e| e.message_zh())?;
    let commit_report = gov.commit_transaction().map_err(|e| e.message_zh())?;
    assert_eq!(commit_report.dropped_count, 1);
    assert!(gov.entry(UndoEntryId(2)).is_none());
    assert!(gov.entry(UndoEntryId(1)).is_some());
    assert!(gov.entry(UndoEntryId(3)).is_some());
    assert!(gov.audit_invariants().passed);
    Ok(())
}

#[test]
fn inactive_branch_entries_evicted_before_active_lineage() -> Result<(), String> {
    let mut policy = base_test_policy(10_000, EvictionStrategy::InactiveBranchThenOldest);
    policy.target_low_watermark_bps = 7_500;
    policy.warning_watermark_bps = 8_000;
    policy.high_watermark_bps = 8_500;
    policy.allow_disk_spill = false;
    policy.allow_in_memory_compression = false;
    policy.min_retained_undo_steps = 1;

    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(1, UndoPayloadKind::MidiEventDelta, 2_500, false))
        .map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(2, UndoPayloadKind::MidiEventDelta, 2_500, false))
        .map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(3, UndoPayloadKind::MidiEventDelta, 2_500, false))
        .map_err(|e| e.message_zh())?;

    let undone = gov.undo_step().map_err(|e| e.message_zh())?;
    assert_eq!(undone, UndoEntryId(3));

    let out4 = gov
        .push_entry(make_spec(4, UndoPayloadKind::MidiEventDelta, 2_500, false))
        .map_err(|e| e.message_zh())?;
    assert_eq!(out4.archived_redo_count, 1);
    assert!(gov.entry(UndoEntryId(3)).is_none());
    assert!(gov.entry(UndoEntryId(1)).is_some());
    assert!(gov.entry(UndoEntryId(2)).is_some());
    assert!(gov.entry(UndoEntryId(4)).is_some());
    assert!(gov.audit_invariants().passed);
    Ok(())
}

#[test]
fn oversized_single_entry_auto_spills_and_rehydrates_cleanly() -> Result<(), String> {
    let mut policy = base_test_policy(12_000, EvictionStrategy::SpillBeforeDrop);
    policy.max_single_entry_bytes = 5_000;
    policy.min_retained_undo_steps = 1;

    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;
    let out1 = gov
        .push_entry(make_spec(
            1,
            UndoPayloadKind::AudioWaveformBuffer,
            8_000,
            false,
        ))
        .map_err(|e| e.message_zh())?;
    assert_eq!(out1.initial_storage_tier, PayloadStorageTier::SpilledToDisk);
    assert_eq!(out1.watermark.total_ram_bytes, 64);
    assert_eq!(out1.watermark.total_spilled_disk_bytes, 8_000);

    let bad = gov.push_entry(make_spec(2, UndoPayloadKind::MidiEventDelta, 8_000, false));
    assert!(matches!(
        bad,
        Err(UndoWatermarkError::EntryExceedsSingleCap { .. })
    ));

    let rehydrate_report = gov
        .rehydrate_spilled_entry(UndoEntryId(1))
        .map_err(|e| e.message_zh())?;
    assert_eq!(rehydrate_report.dropped_count, 0);
    if let Some(rec) = gov.entry(UndoEntryId(1)) {
        assert_eq!(rec.storage_tier, PayloadStorageTier::InMemoryHot);
        assert_eq!(rec.resident_ram_bytes, 8_000);
    } else {
        return Err(String::from("回载后未找到条目"));
    }
    assert!(gov.audit_invariants().passed);
    Ok(())
}

#[test]
fn category_sub_budget_evicts_overbudget_category_without_global_breach() -> Result<(), String> {
    let mut policy = base_test_policy(20_000, EvictionStrategy::SpillBeforeDrop);
    policy.min_retained_undo_steps = 1;
    policy
        .category_budgets_bytes
        .insert(UndoPayloadKind::PluginStateChunk, 5_000);

    let mut gov = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;
    gov.push_entry(make_spec(
        1,
        UndoPayloadKind::PluginStateChunk,
        3_500,
        false,
    ))
    .map_err(|e| e.message_zh())?;
    let out2 = gov
        .push_entry(make_spec(
            2,
            UndoPayloadKind::PluginStateChunk,
            3_500,
            false,
        ))
        .map_err(|e| e.message_zh())?;

    assert!(out2.eviction_report.spilled_count >= 1);
    assert!(out2.watermark.over_budget_categories.is_empty());
    assert!(
        out2.eviction_report
            .actions
            .iter()
            .any(|a| a.action == EvictionActionKind::SpillToDisk)
    );
    assert!(gov.audit_invariants().passed);
    Ok(())
}

#[test]
fn deterministic_fingerprint_and_summary_render_zh() -> Result<(), String> {
    let policy = base_test_policy(16_000, EvictionStrategy::WeightedCostBenefit);
    let mut gov_a = UndoStackMemoryGovernor::new(policy.clone()).map_err(|e| e.message_zh())?;
    let mut gov_b = UndoStackMemoryGovernor::new(policy).map_err(|e| e.message_zh())?;

    for id in 1..=5 {
        let spec = make_spec(id, UndoPayloadKind::ClipArrangement, 2_000, true);
        gov_a.push_entry(spec.clone()).map_err(|e| e.message_zh())?;
        gov_b.push_entry(spec).map_err(|e| e.message_zh())?;
    }

    assert_eq!(gov_a.state_fingerprint(), gov_b.state_fingerprint());
    let summary = gov_a.render_summary_zh();
    assert!(summary.contains("撤销栈内存水位摘要"));
    assert!(summary.contains("指纹=0x"));
    assert!(gov_a.audit_invariants().passed);
    Ok(())
}
