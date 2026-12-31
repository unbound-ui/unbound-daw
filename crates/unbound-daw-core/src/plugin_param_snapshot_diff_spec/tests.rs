use super::{
    AbSlot, AbSnapshotBank, DiffOptions, ParamChangeKind, ParamEntry, ParamSnapshot,
    ParamSnapshotError, ParamValue, RollbackPolicy, apply_rollback_plan, build_rollback_plan,
    default_float_epsilon, diff_snapshots, max_params_per_snapshot, max_rollback_history,
    max_slots_per_bank, snapshot_schema_version,
};

fn build_sample_snapshot(
    plugin_id: &str,
    snapshot_id: &str,
    label: &str,
    gain: f64,
    bypass: bool,
    mode: i64,
) -> Result<ParamSnapshot, ParamSnapshotError> {
    let mut snap = ParamSnapshot::new(plugin_id, "1.0.0", snapshot_id, label, 1_700_000_000)?;
    snap.insert_param(ParamEntry::new(
        "gain",
        "输出增益",
        ParamValue::Normalized(gain),
        false,
    )?)?;
    snap.insert_param(ParamEntry::new(
        "bypass",
        "旁通开关",
        ParamValue::Boolean(bypass),
        false,
    )?)?;
    snap.insert_param(ParamEntry::new(
        "mode",
        "工作模式",
        ParamValue::Stepped(mode),
        false,
    )?)?;
    Ok(snap)
}

#[test]
fn accessors_return_expected_limits() {
    assert_eq!(max_params_per_snapshot(), 256);
    assert_eq!(max_slots_per_bank(), 8);
    assert_eq!(max_rollback_history(), 64);
    assert_eq!(snapshot_schema_version(), 1);
    assert!((default_float_epsilon() - 1e-6).abs() < 1e-12);
}

#[test]
fn validation_rejects_invalid_values() -> Result<(), ParamSnapshotError> {
    assert!(matches!(
        ParamSnapshot::new("", "1.0.0", "s1", "初始", 0),
        Err(ParamSnapshotError::EmptyField { .. })
    ));
    assert!(matches!(
        ParamEntry::new("g", "增益", ParamValue::Normalized(f64::NAN), false),
        Err(ParamSnapshotError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        ParamEntry::new("g", "增益", ParamValue::Normalized(1.5), false),
        Err(ParamSnapshotError::OutOfRangeValue { .. })
    ));
    let mut snap = build_sample_snapshot("eq.pro", "a", "甲", 0.5, false, 1)?;
    let dup = ParamEntry::new("gain", "重复增益", ParamValue::Normalized(0.2), false)?;
    assert!(matches!(
        snap.insert_param(dup),
        Err(ParamSnapshotError::DuplicateParamId { .. })
    ));
    Ok(())
}

#[test]
fn canonical_roundtrip_and_tamper_detection() -> Result<(), ParamSnapshotError> {
    let mut snap = build_sample_snapshot("comp.main", "snap-a", "母带预设甲", 0.725, false, 2)?;
    snap.insert_param(ParamEntry::new(
        "note",
        "备注",
        ParamValue::Text("人声压缩".to_owned()),
        true,
    )?)?;
    let encoded = snap.encode_canonical()?;
    let decoded = ParamSnapshot::decode_canonical(&encoded)?;
    assert_eq!(decoded, snap);
    assert_eq!(decoded.fingerprint_hex(), snap.fingerprint_hex());

    let tampered = encoded.replace("0.725", "0.999");
    assert_eq!(tampered, encoded);
    let fp_tampered = encoded.replace(&snap.fingerprint_hex(), "0000000000000000");
    assert!(matches!(
        ParamSnapshot::decode_canonical(&fp_tampered),
        Err(ParamSnapshotError::ParseError { .. })
    ));
    Ok(())
}

#[test]
fn negative_zero_normalizes_to_same_fingerprint() -> Result<(), ParamSnapshotError> {
    let s1 = build_sample_snapshot("eq.core", "s1", "甲", 0.0, false, 0)?;
    let s2 = build_sample_snapshot("eq.core", "s2", "乙", -0.0, false, 0)?;
    assert_eq!(s1.fingerprint_hex(), s2.fingerprint_hex());
    let report = diff_snapshots(&s1, &s2, &DiffOptions::default())?;
    assert!(report.is_identical());
    Ok(())
}

#[test]
fn diff_detects_all_change_kinds() -> Result<(), ParamSnapshotError> {
    let mut src = build_sample_snapshot("dyn.bus", "a", "方案甲", 0.5, false, 1)?;
    src.insert_param(ParamEntry::new(
        "only_src",
        "旧参数",
        ParamValue::Boolean(true),
        false,
    )?)?;
    src.insert_param(ParamEntry::new(
        "shape",
        "曲线类型",
        ParamValue::Stepped(1),
        false,
    )?)?;

    let mut dst = build_sample_snapshot("dyn.bus", "b", "方案乙", 0.75, false, 3)?;
    dst.insert_param(ParamEntry::new(
        "only_dst",
        "新参数",
        ParamValue::Text("柔和".to_owned()),
        false,
    )?)?;
    dst.insert_param(ParamEntry::new(
        "shape",
        "曲线类型",
        ParamValue::Text("指数".to_owned()),
        false,
    )?)?;

    let report = diff_snapshots(&src, &dst, &DiffOptions::default())?;
    assert!(!report.is_identical());
    assert_eq!(report.added_count, 1);
    assert_eq!(report.removed_count, 1);
    assert_eq!(report.modified_count, 2);
    assert_eq!(report.type_mismatch_count, 1);
    assert_eq!(report.unchanged_count, 1);
    assert_eq!(report.changed_entries().len(), 5);
    assert!(report.summary_zh().contains("新增 1 项"));

    let gain_diff = report
        .entries
        .iter()
        .find(|e| e.param_id == "gain")
        .ok_or(ParamSnapshotError::SnapshotMismatch)?;
    assert_eq!(gain_diff.kind, ParamChangeKind::Modified);
    assert_eq!(gain_diff.numeric_delta, Some(0.25));
    Ok(())
}

#[test]
fn diff_respects_epsilon_and_ignore_locked() -> Result<(), ParamSnapshotError> {
    let mut src = build_sample_snapshot("eq.master", "a", "甲", 0.5, false, 0)?;
    src.insert_param(ParamEntry::new(
        "trim",
        "微调",
        ParamValue::Normalized(0.4),
        true,
    )?)?;
    let mut dst = build_sample_snapshot("eq.master", "b", "乙", 0.500_000_5, false, 0)?;
    dst.insert_param(ParamEntry::new(
        "trim",
        "微调",
        ParamValue::Normalized(0.9),
        true,
    )?)?;

    let opts = DiffOptions {
        epsilon: 1e-6,
        include_unchanged: true,
        ignore_locked: true,
    };
    let report = diff_snapshots(&src, &dst, &opts)?;
    assert!(report.is_identical());
    assert_eq!(report.unchanged_count, 3);
    assert_eq!(report.entries.len(), 3);
    Ok(())
}

#[test]
fn diff_rejects_plugin_mismatch_and_bad_epsilon() -> Result<(), ParamSnapshotError> {
    let src = build_sample_snapshot("eq.one", "a", "甲", 0.5, false, 0)?;
    let dst = build_sample_snapshot("eq.two", "b", "乙", 0.5, false, 0)?;
    assert!(matches!(
        diff_snapshots(&src, &dst, &DiffOptions::default()),
        Err(ParamSnapshotError::PluginMismatch { .. })
    ));
    let bad_opts = DiffOptions {
        epsilon: -0.1,
        include_unchanged: false,
        ignore_locked: false,
    };
    assert!(matches!(
        diff_snapshots(&src, &src, &bad_opts),
        Err(ParamSnapshotError::InvalidEpsilon)
    ));
    Ok(())
}

#[test]
fn rollback_plan_preserves_or_overwrites_locked() -> Result<(), ParamSnapshotError> {
    let mut current = build_sample_snapshot("sat.tape", "cur", "当前", 0.8, true, 2)?;
    current.insert_param(ParamEntry::new(
        "drive",
        "激励",
        ParamValue::Normalized(0.95),
        true,
    )?)?;
    let mut target = build_sample_snapshot("sat.tape", "old", "基线", 0.25, false, 0)?;
    target.insert_param(ParamEntry::new(
        "drive",
        "激励",
        ParamValue::Normalized(0.1),
        false,
    )?)?;

    let preserve_plan = build_rollback_plan(&current, &target, RollbackPolicy::PreserveLocked)?;
    assert!(preserve_plan.skipped_locked_ids.contains("drive"));
    let restored_keep = apply_rollback_plan(&current, &preserve_plan)?;
    let drive_keep = restored_keep
        .params
        .get("drive")
        .ok_or(ParamSnapshotError::SnapshotMismatch)?;
    assert_eq!(drive_keep.value, ParamValue::Normalized(0.95));
    let gain_keep = restored_keep
        .params
        .get("gain")
        .ok_or(ParamSnapshotError::SnapshotMismatch)?;
    assert_eq!(gain_keep.value, ParamValue::Normalized(0.25));

    let overwrite_plan = build_rollback_plan(&current, &target, RollbackPolicy::OverwriteAll)?;
    assert!(overwrite_plan.skipped_locked_ids.is_empty());
    let restored_all = apply_rollback_plan(&current, &overwrite_plan)?;
    let drive_all = restored_all
        .params
        .get("drive")
        .ok_or(ParamSnapshotError::SnapshotMismatch)?;
    assert_eq!(drive_all.value, ParamValue::Normalized(0.1));
    Ok(())
}

#[test]
fn ab_bank_toggle_copy_and_rollback_history() -> Result<(), ParamSnapshotError> {
    let mut bank = AbSnapshotBank::new("reverb.hall")?;
    let snap_a = build_sample_snapshot("reverb.hall", "a", "大厅甲", 0.3, false, 1)?;
    let snap_b = build_sample_snapshot("reverb.hall", "b", "大厅乙", 0.7, true, 2)?;
    let cur = build_sample_snapshot("reverb.hall", "cur", "当前", 0.9, false, 3)?;

    bank.store_slot(AbSlot::A, snap_a.clone())?;
    bank.store_slot(AbSlot::B, snap_b.clone())?;
    assert_eq!(bank.active_slot(), AbSlot::A);

    let (active, slot) = bank.toggle_active()?;
    assert_eq!(slot, AbSlot::B);
    assert_eq!(active.snapshot_id, "b");

    let diff = bank.diff_ab(&DiffOptions::default())?;
    assert_eq!(diff.modified_count, 3);

    bank.record_history(snap_a)?;
    let (rolled, plan) = bank.rollback_to_slot(AbSlot::A, &cur, RollbackPolicy::OverwriteAll)?;
    assert_eq!(plan.target_snapshot_id, "a");
    assert_eq!(
        rolled
            .params
            .get("gain")
            .ok_or(ParamSnapshotError::SnapshotMismatch)?
            .value,
        ParamValue::Normalized(0.3)
    );
    assert_eq!(bank.history_len(), 2);

    let (step_back, _) = bank.rollback_one_step(&rolled, RollbackPolicy::OverwriteAll)?;
    assert_eq!(step_back.snapshot_id, "cur");
    assert_eq!(bank.history_len(), 1);

    bank.copy_a_to_b()?;
    let identical = bank.diff_ab(&DiffOptions::default())?;
    assert!(identical.is_identical());
    Ok(())
}

#[test]
fn ab_bank_enforces_named_slot_and_history_caps() -> Result<(), ParamSnapshotError> {
    let mut bank = AbSnapshotBank::new("delay.stereo")?;
    for idx in 0..max_slots_per_bank() {
        let snap = build_sample_snapshot(
            "delay.stereo",
            &format!("s-{}", idx),
            "命名槽位",
            0.1,
            false,
            idx as i64,
        )?;
        bank.store_named_slot(format!("slot-{}", idx), snap)?;
    }
    let extra = build_sample_snapshot("delay.stereo", "extra", "额外", 0.2, false, 9)?;
    assert!(matches!(
        bank.store_named_slot("slot-overflow", extra),
        Err(ParamSnapshotError::BankFull { .. })
    ));

    for idx in 0..(max_rollback_history() + 5) {
        let snap = build_sample_snapshot(
            "delay.stereo",
            &format!("h-{}", idx),
            "历史",
            0.5,
            false,
            idx as i64,
        )?;
        bank.record_history(snap)?;
    }
    assert_eq!(bank.history_len(), max_rollback_history());
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_without_ascii() {
    let samples = [
        ParamSnapshotError::InvalidSchemaVersion { version: 2 },
        ParamSnapshotError::EmptyField {
            field: "插件标识"
        },
        ParamSnapshotError::FieldTooLong {
            field: "快照标签",
            len: 200,
            max: 128,
        },
        ParamSnapshotError::TooManyParams {
            count: 300,
            max: 256,
        },
        ParamSnapshotError::InvalidEpsilon,
        ParamSnapshotError::EmptyHistory,
        ParamSnapshotError::SnapshotMismatch,
        ParamSnapshotError::BankFull { max: 8 },
    ];
    for err in &samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}
