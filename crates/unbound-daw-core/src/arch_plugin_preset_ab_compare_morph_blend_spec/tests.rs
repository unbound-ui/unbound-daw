use std::collections::BTreeMap;

use super::{
    AbCompareSession, AbMorphConfig, AbMorphError, CompareSlot, DiffHighlightLevel, DiffSeverity,
    DiscreteSwitchMode, LockBehavior, MorphCurve, ParamKind, ParamSpec, ParamValue, PresetSnapshot,
    interpolate_continuous, interpolate_enum, interpolate_stepped,
};

fn build_sample_specs() -> Vec<ParamSpec> {
    vec![
        ParamSpec {
            id: "cutoff_hz".to_owned(),
            label: "滤波截止频率".to_owned(),
            group: "filter".to_owned(),
            kind: ParamKind::Continuous {
                min: 20.0,
                max: 20_000.0,
                default_value: 1_000.0,
                curve: MorphCurve::Logarithmic,
                unit: "Hz".to_owned(),
                epsilon: 0.1,
            },
            automatable: true,
            morphable: true,
            priority: 1,
        },
        ParamSpec {
            id: "mix".to_owned(),
            label: "干湿比".to_owned(),
            group: "output".to_owned(),
            kind: ParamKind::Continuous {
                min: 0.0,
                max: 1.0,
                default_value: 0.5,
                curve: MorphCurve::Linear,
                unit: "ratio".to_owned(),
                epsilon: 0.001,
            },
            automatable: true,
            morphable: true,
            priority: 2,
        },
        ParamSpec {
            id: "drive_stage".to_owned(),
            label: "驱动档位".to_owned(),
            group: "drive".to_owned(),
            kind: ParamKind::Stepped {
                min: 0.0,
                max: 100.0,
                default_value: 0.0,
                step_count: 5,
                unit: "%".to_owned(),
            },
            automatable: true,
            morphable: true,
            priority: 3,
        },
        ParamSpec {
            id: "filter_mode".to_owned(),
            label: "滤波器类型".to_owned(),
            group: "filter".to_owned(),
            kind: ParamKind::EnumChoice {
                variants: vec![
                    "低通".to_owned(),
                    "高通".to_owned(),
                    "带通".to_owned(),
                    "陷波".to_owned(),
                ],
                default_index: 0,
            },
            automatable: false,
            morphable: true,
            priority: 4,
        },
        ParamSpec {
            id: "output_trim".to_owned(),
            label: "输出微调".to_owned(),
            group: "output".to_owned(),
            kind: ParamKind::Continuous {
                min: -24.0,
                max: 12.0,
                default_value: 0.0,
                curve: MorphCurve::Linear,
                unit: "dB".to_owned(),
                epsilon: 0.05,
            },
            automatable: true,
            morphable: false,
            priority: 5,
        },
    ]
}

fn build_session() -> Result<AbCompareSession, AbMorphError> {
    let mut values_a = BTreeMap::new();
    values_a.insert("cutoff_hz".to_owned(), ParamValue::Continuous(200.0));
    values_a.insert("mix".to_owned(), ParamValue::Continuous(0.25));
    values_a.insert("drive_stage".to_owned(), ParamValue::Stepped(0));
    values_a.insert("filter_mode".to_owned(), ParamValue::EnumIndex(0));
    values_a.insert("output_trim".to_owned(), ParamValue::Continuous(0.0));

    let mut values_b = BTreeMap::new();
    values_b.insert("cutoff_hz".to_owned(), ParamValue::Continuous(800.0));
    values_b.insert("mix".to_owned(), ParamValue::Continuous(0.75));
    values_b.insert("drive_stage".to_owned(), ParamValue::Stepped(4));
    values_b.insert("filter_mode".to_owned(), ParamValue::EnumIndex(2));
    values_b.insert("output_trim".to_owned(), ParamValue::Continuous(-3.0));

    let preset_a = PresetSnapshot::new("p_warm", "温暖人声", "eq_pro", values_a)?;
    let preset_b = PresetSnapshot::new("p_bright", "明亮穿透", "eq_pro", values_b)?;
    AbCompareSession::new(
        "eq_pro",
        build_sample_specs(),
        preset_a,
        preset_b,
        AbMorphConfig::default(),
    )
}

#[test]
fn slot_switch_copy_and_swap_preserve_locks() -> Result<(), AbMorphError> {
    let mut session = build_session()?;
    assert_eq!(session.active_slot(), CompareSlot::SlotA);
    assert_eq!(session.toggle_active_slot(), CompareSlot::SlotB);
    assert!((session.morph_factor() - 1.0).abs() < 1.0e-9);

    session.lock_param("cutoff_hz")?;
    let copied = session.copy_slot(CompareSlot::SlotA, CompareSlot::SlotB, true)?;
    assert_eq!(copied, 4);
    assert_eq!(
        session
            .slot_snapshot(CompareSlot::SlotB)
            .values
            .get("cutoff_hz"),
        Some(&ParamValue::Continuous(800.0))
    );
    assert_eq!(
        session.slot_snapshot(CompareSlot::SlotB).values.get("mix"),
        Some(&ParamValue::Continuous(0.25))
    );

    session.set_param_value(CompareSlot::SlotB, "mix", ParamValue::Continuous(0.9))?;
    let swapped = session.swap_slots(true)?;
    assert_eq!(swapped, 1);
    assert_eq!(
        session.slot_snapshot(CompareSlot::SlotA).values.get("mix"),
        Some(&ParamValue::Continuous(0.9))
    );
    assert_eq!(
        session
            .slot_snapshot(CompareSlot::SlotA)
            .values
            .get("cutoff_hz"),
        Some(&ParamValue::Continuous(200.0))
    );
    assert_eq!(
        session
            .slot_snapshot(CompareSlot::SlotB)
            .values
            .get("cutoff_hz"),
        Some(&ParamValue::Continuous(800.0))
    );
    Ok(())
}

#[test]
fn logarithmic_and_linear_morph_evaluation() -> Result<(), AbMorphError> {
    let session = build_session()?;
    let mid = session.evaluate_morph(0.5)?;
    let cutoff = mid.values.get("cutoff_hz");
    match cutoff {
        Some(ParamValue::Continuous(hz)) => {
            assert!((*hz - 400.0).abs() < 1.0e-6);
        }
        other => {
            return Err(AbMorphError::InvalidConfig {
                detail: format!("预期连续频率值，实际为 {other:?}"),
            });
        }
    }
    let mix = mid.values.get("mix");
    assert_eq!(mix, Some(&ParamValue::Continuous(0.5)));
    assert_eq!(mid.values.get("drive_stage"), Some(&ParamValue::Stepped(4)));
    assert_eq!(
        mid.values.get("filter_mode"),
        Some(&ParamValue::EnumIndex(2))
    );
    assert_eq!(
        mid.values.get("output_trim"),
        Some(&ParamValue::Continuous(0.0))
    );
    assert_eq!(mid.non_morphable_skipped_count, 1);
    assert_eq!(mid.interpolated_count, 2);
    assert!(mid.fingerprint.starts_with("abmorph-v1:"));
    Ok(())
}

#[test]
fn diff_report_classifies_severity_and_octaves() -> Result<(), AbMorphError> {
    let mut session = build_session()?;
    session.lock_param("cutoff_hz")?;
    let report = session.compute_diff();
    assert_eq!(report.total_params, 5);
    assert_eq!(report.changed_count, 5);
    assert_eq!(report.unchanged_count, 0);
    assert_eq!(report.locked_changed_count, 1);
    assert!(report.groups_with_changes.contains("filter"));
    assert!(report.groups_with_changes.contains("drive"));
    assert!(report.groups_with_changes.contains("output"));

    let cutoff_entry = report
        .entries
        .iter()
        .find(|e| e.param_id == "cutoff_hz")
        .ok_or_else(|| AbMorphError::UnknownParamId {
            param_id: "cutoff_hz".to_owned(),
        })?;
    assert!(cutoff_entry.is_locked);
    assert_eq!(cutoff_entry.log_ratio_octaves, Some(2.0));

    let enum_entry = report
        .entries
        .iter()
        .find(|e| e.param_id == "filter_mode")
        .ok_or_else(|| AbMorphError::UnknownParamId {
            param_id: "filter_mode".to_owned(),
        })?;
    assert_eq!(enum_entry.severity, DiffSeverity::Structural);
    assert_eq!(enum_entry.highlight, DiffHighlightLevel::DiscreteChanged);

    let summary = session.format_diff_summary_zh();
    assert!(summary.contains("温暖人声"));
    assert!(summary.contains("明亮穿透"));
    assert!(summary.contains("锁定 1 项"));
    Ok(())
}

#[test]
fn lock_group_behavior_and_commit_morph() -> Result<(), AbMorphError> {
    let mut session = build_session()?;
    let locked = session.lock_group("filter");
    assert_eq!(locked, 2);
    let err = session.set_param_value(
        CompareSlot::SlotA,
        "cutoff_hz",
        ParamValue::Continuous(500.0),
    );
    assert!(matches!(err, Err(AbMorphError::ParamLocked { .. })));

    let updated = session.commit_morph_to_slot(CompareSlot::SlotA, 0.5)?;
    assert_eq!(updated, 2);
    assert_eq!(
        session
            .slot_snapshot(CompareSlot::SlotA)
            .values
            .get("cutoff_hz"),
        Some(&ParamValue::Continuous(200.0))
    );
    assert_eq!(
        session
            .slot_snapshot(CompareSlot::SlotA)
            .values
            .get("filter_mode"),
        Some(&ParamValue::EnumIndex(0))
    );
    assert_eq!(
        session.slot_snapshot(CompareSlot::SlotA).values.get("mix"),
        Some(&ParamValue::Continuous(0.5))
    );
    assert_eq!(session.unlock_all(), 2);
    Ok(())
}

#[test]
fn undo_snapshots_restore_previous_state() -> Result<(), AbMorphError> {
    let mut session = build_session()?;
    session.set_param_value(CompareSlot::SlotA, "mix", ParamValue::Continuous(0.1))?;
    session.toggle_active_slot();
    session.commit_morph_to_slot(CompareSlot::SlotB, 0.5)?;
    assert_eq!(session.undo_depth(), 3);

    let last = session.undo_last()?;
    assert!(last.action_label.contains("固化插值"));
    assert_eq!(session.active_slot(), CompareSlot::SlotB);

    let prev = session.undo_steps(2)?;
    assert!(prev.action_label.contains("修改参数"));
    assert_eq!(session.active_slot(), CompareSlot::SlotA);
    assert_eq!(
        session.slot_snapshot(CompareSlot::SlotA).values.get("mix"),
        Some(&ParamValue::Continuous(0.25))
    );

    let empty = session.undo_last();
    assert_eq!(empty, Err(AbMorphError::UndoHistoryEmpty));
    Ok(())
}

#[test]
fn discrete_and_continuous_interpolation_modes() -> Result<(), AbMorphError> {
    let stepped_q = interpolate_stepped(0, 4, 5, 0.5, DiscreteSwitchMode::StepQuantized)?;
    assert_eq!(stepped_q, 2);
    let stepped_a = interpolate_stepped(0, 4, 5, 0.9, DiscreteSwitchMode::PreferSlotA)?;
    assert_eq!(stepped_a, 0);
    let stepped_b = interpolate_stepped(0, 4, 5, 0.1, DiscreteSwitchMode::PreferSlotB)?;
    assert_eq!(stepped_b, 4);

    let enum_mid = interpolate_enum(0, 3, 4, 0.5, DiscreteSwitchMode::StepQuantized)?;
    assert_eq!(enum_mid, 2);

    let smooth = interpolate_continuous(0.0, 1.0, 0.0, 1.0, 0.25, MorphCurve::SmoothStep, 1.0e-6)?;
    assert!((smooth - 0.15625).abs() < 1.0e-6);

    let eq_pow = interpolate_continuous(0.0, 1.0, 0.0, 1.0, 0.5, MorphCurve::EqualPower, 1.0e-6)?;
    assert!((eq_pow - 0.5).abs() < 1.0e-6);

    let neg_log = interpolate_continuous(
        -10.0,
        10.0,
        -20.0,
        20.0,
        0.5,
        MorphCurve::Logarithmic,
        1.0e-6,
    )?;
    assert!(neg_log.is_finite() && neg_log > -10.0 && neg_log < 10.0);

    let invalid = interpolate_continuous(0.0, 1.0, 0.0, 1.0, 1.2, MorphCurve::Linear, 1.0e-6);
    assert!(matches!(
        invalid,
        Err(AbMorphError::InvalidMorphFactor { .. })
    ));
    Ok(())
}

#[test]
fn lock_behavior_preserve_slot_b_and_chinese_errors() -> Result<(), AbMorphError> {
    let mut cfg = AbMorphConfig::default();
    cfg.lock_behavior = LockBehavior::PreserveSlotB;
    let mut values_a = BTreeMap::new();
    values_a.insert("mix".to_owned(), ParamValue::Continuous(0.1));
    let mut values_b = BTreeMap::new();
    values_b.insert("mix".to_owned(), ParamValue::Continuous(0.8));

    let preset_a = PresetSnapshot::new("a", "A", "demo", values_a)?;
    let preset_b = PresetSnapshot::new("b", "B", "demo", values_b)?;
    let spec = ParamSpec {
        id: "mix".to_owned(),
        label: "混合比".to_owned(),
        group: "main".to_owned(),
        kind: ParamKind::Continuous {
            min: 0.0,
            max: 1.0,
            default_value: 0.5,
            curve: MorphCurve::Linear,
            unit: "ratio".to_owned(),
            epsilon: 0.001,
        },
        automatable: true,
        morphable: true,
        priority: 1,
    };

    let mut session = AbCompareSession::new("demo", vec![spec], preset_a, preset_b, cfg)?;
    session.lock_param("mix")?;
    let evaluated = session.evaluate_morph(0.0)?;
    assert_eq!(
        evaluated.values.get("mix"),
        Some(&ParamValue::Continuous(0.8))
    );

    let err_text = AbMorphError::UndoHistoryEmpty.to_string();
    assert!(err_text.contains("撤销历史为空"));
    let lock_text = AbMorphError::ParamLocked {
        param_id: "mix".to_owned(),
    }
    .to_string();
    assert!(lock_text.contains("已锁定"));
    Ok(())
}
