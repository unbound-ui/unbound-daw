use super::{
    AnchorKind, CompactionBudgetPolicy, CompactionError, EditDomain, EditRecordRequest, EntryId,
    GroupId, OperationKind, StorageKind, UndoCompactionEngine, WatermarkState,
};

fn make_req(
    id: u64,
    timestamp_ms: u64,
    domain: EditDomain,
    operation: OperationKind,
    target_key: &str,
    payload_bytes: u64,
) -> EditRecordRequest {
    EditRecordRequest {
        id: EntryId(id),
        group_id: Some(GroupId(1)),
        timestamp_ms,
        domain,
        operation,
        target_key: String::from(target_key),
        payload_bytes,
        content_hash: id.wrapping_mul(31).wrapping_add(timestamp_ms),
        force_full_snapshot: false,
    }
}

#[test]
fn policy_presets_and_validation_rules() {
    assert!(CompactionBudgetPolicy::studio_default().validate().is_ok());
    assert!(
        CompactionBudgetPolicy::low_memory_mobile()
            .validate()
            .is_ok()
    );
    assert!(
        CompactionBudgetPolicy::large_orchestral()
            .validate()
            .is_ok()
    );
    assert!(CompactionBudgetPolicy::strict_audit().validate().is_ok());

    let mut invalid = CompactionBudgetPolicy::studio_default();
    invalid.hard_budget_bytes = invalid.soft_budget_bytes.saturating_sub(1);
    let err = invalid.validate().err();
    assert!(matches!(err, Some(CompactionError::InvalidConfig { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("硬水位"));
    }
}

#[test]
fn coalescing_window_merges_high_frequency_micro_ops() {
    let mut policy = CompactionBudgetPolicy::studio_default();
    policy.coalesce_window_ms = 300;
    policy.coalesce_max_span_ms = 1_000;
    policy.coalesce_max_ops = 4;

    let mut engine = match UndoCompactionEngine::new(policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let r0 = engine.record_edit(make_req(
        1,
        100,
        EditDomain::TrackLayout,
        OperationKind::Insert,
        "track:1",
        512,
    ));
    assert!(r0.is_ok());

    let r1 = engine.record_edit(make_req(
        2,
        200,
        EditDomain::MixerParam,
        OperationKind::GainAdjust,
        "track:1:fader",
        256,
    ));
    assert!(matches!(r1, Ok(ref out) if !out.coalesced));

    let r2 = engine.record_edit(make_req(
        3,
        350,
        EditDomain::MixerParam,
        OperationKind::GainAdjust,
        "track:1:fader",
        260,
    ));
    assert!(matches!(r2, Ok(ref out) if out.coalesced && out.active_entry_id == EntryId(2)));

    let r3 = engine.record_edit(make_req(
        4,
        550,
        EditDomain::MixerParam,
        OperationKind::GainAdjust,
        "track:1:fader",
        250,
    ));
    assert!(matches!(r3, Ok(ref out) if out.coalesced && out.active_entry_id == EntryId(2)));

    let r4 = engine.record_edit(make_req(
        5,
        1_100,
        EditDomain::MixerParam,
        OperationKind::GainAdjust,
        "track:1:fader",
        250,
    ));
    assert!(matches!(r4, Ok(ref out) if !out.coalesced && out.active_entry_id == EntryId(5)));

    let entry = engine.entry_by_id(EntryId(2));
    assert!(entry.is_some());
    if let Some(e) = entry {
        assert_eq!(e.merged_op_count, 3);
        assert_eq!(e.storage, StorageKind::CoalescedDelta);
        assert_eq!(e.payload_bytes, 260);
        assert_eq!(e.original_bytes, 766);
    }
    assert!(engine.audit_invariants().ok);
}

#[test]
fn pinned_save_checkpoint_prevents_coalescing_and_eviction() {
    let mut policy = CompactionBudgetPolicy::studio_default();
    policy.soft_budget_bytes = 2_000;
    policy.hard_budget_bytes = 3_000;
    policy.critical_budget_bytes = 4_000;
    policy.protect_recent_entries = 2;
    policy.segment_size = 2;
    policy.max_deltas_between_checkpoints = 20;

    let mut engine = match UndoCompactionEngine::new(policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    for i in 1..=3 {
        let res = engine.record_edit(make_req(
            i,
            i * 100,
            EditDomain::MixerParam,
            OperationKind::GainAdjust,
            "bus:master",
            600,
        ));
        assert!(res.is_ok());
    }

    let cp = engine.pin_checkpoint(
        EntryId(2),
        AnchorKind::ManualSave,
        String::from("混音定稿保存"),
    );
    assert!(cp.is_ok());

    let after_pin = engine.record_edit(make_req(
        10,
        1_000,
        EditDomain::AudioClip,
        OperationKind::Insert,
        "clip:1",
        900,
    ));
    assert!(after_pin.is_ok());

    let after_pin_2 = engine.record_edit(make_req(
        11,
        2_000,
        EditDomain::AudioClip,
        OperationKind::Insert,
        "clip:2",
        900,
    ));
    assert!(after_pin_2.is_ok());

    let after_pin_3 = engine.record_edit(make_req(
        12,
        3_000,
        EditDomain::AudioClip,
        OperationKind::Insert,
        "clip:3",
        900,
    ));
    assert!(after_pin_3.is_ok());

    assert!(engine.entry_by_id(EntryId(2)).is_some());
    assert!(engine.stats().total_entries_evicted > 0);
    assert!(engine.audit_invariants().ok);
}

#[test]
fn watermark_compaction_and_hard_budget_trimming() {
    let mut policy = CompactionBudgetPolicy::studio_default();
    policy.soft_budget_bytes = 2_400;
    policy.hard_budget_bytes = 3_600;
    policy.critical_budget_bytes = 5_000;
    policy.target_after_trim_ratio_bps = 7_500;
    policy.protect_recent_entries = 2;
    policy.segment_size = 2;
    policy.min_segments_before_compact = 2;
    policy.compaction_savings_ratio_bps = 5_000;
    policy.coalesce_window_ms = 0;
    policy.coalesce_max_ops = 1;
    policy.max_deltas_between_checkpoints = 32;

    let mut engine = match UndoCompactionEngine::new(policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    for i in 1..=8 {
        let res = engine.record_edit(make_req(
            i,
            i * 500,
            EditDomain::MidiNote,
            OperationKind::Insert,
            "track:piano",
            600,
        ));
        assert!(res.is_ok());
    }

    assert!(engine.stats().total_segments_compacted > 0);
    assert!(engine.stats().total_bytes_reclaimed > 0);
    assert!(engine.total_bytes() <= 3_600);
    assert_ne!(engine.watermark_state(), WatermarkState::CriticalEmergency);
    assert!(engine.audit_invariants().ok);
}

#[test]
fn undo_redo_and_manifest_roundtrip_with_tamper_detection() {
    let policy = CompactionBudgetPolicy::studio_default();
    let mut engine = match UndoCompactionEngine::new(policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(
        engine
            .record_edit(make_req(
                1,
                100,
                EditDomain::TrackLayout,
                OperationKind::Insert,
                "track|a:b",
                500,
            ))
            .is_ok()
    );
    assert!(
        engine
            .record_edit(make_req(
                2,
                200,
                EditDomain::PluginState,
                OperationKind::PluginChunk,
                "fx:eq",
                800,
            ))
            .is_ok()
    );
    assert!(
        engine
            .pin_checkpoint(
                EntryId(2),
                AnchorKind::ExportMilestone,
                String::from("导出:V1")
            )
            .is_ok()
    );

    assert_eq!(engine.undo(), Some(EntryId(2)));
    assert_eq!(engine.redo(), Some(EntryId(2)));

    let encoded = engine.encode_manifest();
    let restored = UndoCompactionEngine::restore_from_manifest(&encoded);
    assert!(restored.is_ok());
    if let Ok(restored_engine) = restored {
        assert_eq!(engine.fingerprint(), restored_engine.fingerprint());
        assert!(restored_engine.audit_invariants().ok);
        assert_eq!(
            restored_engine
                .entry_by_id(EntryId(1))
                .map(|e| e.target_key.as_str()),
            Some("track|a:b")
        );
    }

    let tampered = encoded.replace("fx\\ceq", "fx\\ccomp");
    let tamper_err = UndoCompactionEngine::decode_manifest(&tampered).err();
    assert!(matches!(
        tamper_err,
        Some(CompactionError::ChecksumMismatch { .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese_and_guard_invalid_inputs() {
    let policy = CompactionBudgetPolicy::studio_default();
    let mut engine = match UndoCompactionEngine::new(policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let zero_err = engine
        .record_edit(make_req(
            1,
            100,
            EditDomain::AudioClip,
            OperationKind::Insert,
            "clip:0",
            0,
        ))
        .err();
    assert!(matches!(
        zero_err,
        Some(CompactionError::InvalidPayloadBytes { .. })
    ));
    if let Some(e) = zero_err {
        assert!(e.to_string().contains("载荷字节数非法"));
    }

    assert!(
        engine
            .record_edit(make_req(
                10,
                500,
                EditDomain::AudioClip,
                OperationKind::Insert,
                "clip:1",
                128,
            ))
            .is_ok()
    );

    let dup_err = engine
        .record_edit(make_req(
            10,
            600,
            EditDomain::AudioClip,
            OperationKind::Insert,
            "clip:1",
            128,
        ))
        .err();
    assert!(matches!(
        dup_err,
        Some(CompactionError::DuplicateEntryId { .. })
    ));

    let ts_err = engine
        .record_edit(make_req(
            11,
            400,
            EditDomain::AudioClip,
            OperationKind::Insert,
            "clip:2",
            128,
        ))
        .err();
    assert!(matches!(
        ts_err,
        Some(CompactionError::InvalidTimestamp { .. })
    ));

    let missing_err = engine
        .pin_checkpoint(EntryId(999), AnchorKind::ManualSave, String::from("缺失"))
        .err();
    assert!(matches!(
        missing_err,
        Some(CompactionError::EntryNotFound { .. })
    ));
}
