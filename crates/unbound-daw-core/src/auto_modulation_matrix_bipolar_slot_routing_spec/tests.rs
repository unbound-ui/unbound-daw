use std::collections::BTreeMap;

use super::{
    ConflictMergeStrategy, MappingCurve, ModulationEvalInput, ModulationMatrix,
    ModulationMatrixError, ModulationPolarity, ModulationSlot, ModulationSource,
    ModulationTargetDescriptor,
};

fn build_target(
    id: &str,
    display_name: &str,
    min_value: f64,
    max_value: f64,
    default_value: f64,
    max_total_offset: f64,
    conflict_strategy: ConflictMergeStrategy,
    feedback_source: Option<ModulationSource>,
) -> ModulationTargetDescriptor {
    ModulationTargetDescriptor {
        id: String::from(id),
        display_name: String::from(display_name),
        min_value,
        max_value,
        default_value,
        max_total_offset,
        conflict_strategy,
        feedback_source,
    }
}

fn build_slot(
    slot_id: u32,
    source: ModulationSource,
    destination: &str,
    via: Option<ModulationSource>,
    amount: f64,
    polarity: ModulationPolarity,
    curve: MappingCurve,
) -> ModulationSlot {
    ModulationSlot {
        slot_id,
        source,
        destination: String::from(destination),
        via,
        amount,
        polarity,
        curve,
        bypass: false,
        smoothing_ms: 0.0,
    }
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "实际值 {} 与期望值 {} 的偏差超出容差 {}",
        actual,
        expected,
        tolerance
    );
}

fn slot_amount_or_zero(matrix: &ModulationMatrix, slot_id: u32) -> f64 {
    match matrix.get_slot(slot_id) {
        Some(slot) => slot.amount,
        None => 0.0,
    }
}

fn slot_bypass_or_false(matrix: &ModulationMatrix, slot_id: u32) -> bool {
    match matrix.get_slot(slot_id) {
        Some(slot) => slot.bypass,
        None => false,
    }
}

#[test]
fn test_all_source_variants_have_chinese_labels() {
    let sources = [
        ModulationSource::Lfo(1),
        ModulationSource::Envelope(2),
        ModulationSource::Macro(3),
        ModulationSource::Velocity,
        ModulationSource::Aftertouch,
        ModulationSource::KeyTrack,
        ModulationSource::Random(4),
        ModulationSource::Sidechain(5),
    ];
    for source in sources {
        let label = source.chinese_label();
        assert!(!label.is_empty());
        assert!(label.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn test_mapping_curves_unipolar_and_bipolar() -> Result<(), ModulationMatrixError> {
    assert_near(
        MappingCurve::Linear.apply(0.5, ModulationPolarity::Unipolar)?,
        0.5,
        1e-9,
    );
    assert_near(
        MappingCurve::Linear.apply(-0.5, ModulationPolarity::Unipolar)?,
        0.0,
        1e-9,
    );
    assert_near(
        MappingCurve::Linear.apply(-0.75, ModulationPolarity::Bipolar)?,
        -0.75,
        1e-9,
    );

    let exp_curve = MappingCurve::Exponential { exponent: 2.0 };
    assert_near(
        exp_curve.apply(0.5, ModulationPolarity::Unipolar)?,
        0.25,
        1e-9,
    );
    assert_near(
        exp_curve.apply(-0.5, ModulationPolarity::Bipolar)?,
        -0.25,
        1e-9,
    );
    assert_near(
        exp_curve.apply(0.0, ModulationPolarity::Bipolar)?,
        0.0,
        1e-9,
    );

    let s_curve = MappingCurve::SCurve { steepness: 4.0 };
    assert_near(s_curve.apply(0.0, ModulationPolarity::Unipolar)?, 0.0, 1e-9);
    assert_near(s_curve.apply(0.5, ModulationPolarity::Unipolar)?, 0.5, 1e-9);
    assert_near(s_curve.apply(1.0, ModulationPolarity::Unipolar)?, 1.0, 1e-9);
    assert_near(
        s_curve.apply(-1.0, ModulationPolarity::Bipolar)?,
        -1.0,
        1e-9,
    );
    assert_near(s_curve.apply(0.0, ModulationPolarity::Bipolar)?, 0.0, 1e-9);
    assert_near(s_curve.apply(1.0, ModulationPolarity::Bipolar)?, 1.0, 1e-9);

    let quant = MappingCurve::Quantized { steps: 5 };
    assert_near(quant.apply(0.36, ModulationPolarity::Unipolar)?, 0.25, 1e-9);
    assert_near(quant.apply(0.38, ModulationPolarity::Unipolar)?, 0.5, 1e-9);
    assert_near(quant.apply(-0.6, ModulationPolarity::Bipolar)?, -0.5, 1e-9);
    assert_near(quant.apply(0.95, ModulationPolarity::Bipolar)?, 1.0, 1e-9);
    Ok(())
}

#[test]
fn test_slot_crud_bypass_and_queries() -> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "filter_cutoff",
        "滤波器截止频率",
        0.0,
        100.0,
        50.0,
        80.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;
    assert!(matrix.get_target("filter_cutoff").is_some());
    assert_eq!(matrix.targets().len(), 1);

    let slot1 = build_slot(
        10,
        ModulationSource::Lfo(1),
        "filter_cutoff",
        Some(ModulationSource::Velocity),
        0.6,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    );
    matrix.add_slot(slot1)?;
    assert_eq!(matrix.slots().len(), 1);
    assert_eq!(matrix.slots_for_destination("filter_cutoff").len(), 1);
    assert_eq!(matrix.slots_for_source(ModulationSource::Lfo(1)).len(), 1);
    assert_eq!(matrix.slots_for_source(ModulationSource::Velocity).len(), 1);

    let mut updated = match matrix.get_slot(10) {
        Some(existing) => existing.clone(),
        None => return Err(ModulationMatrixError::SlotNotFound { slot_id: 10 }),
    };
    updated.amount = -0.4;
    matrix.update_slot(updated)?;
    assert_near(slot_amount_or_zero(&matrix, 10), -0.4, 1e-9);

    matrix.set_slot_bypass(10, true)?;
    assert!(slot_bypass_or_false(&matrix, 10));

    let mut source_values = BTreeMap::new();
    source_values.insert(ModulationSource::Lfo(1), 1.0);
    source_values.insert(ModulationSource::Velocity, 1.0);
    let report = matrix.evaluate(&ModulationEvalInput {
        source_values,
        ..ModulationEvalInput::default()
    })?;
    assert!(report.slot_contributions.is_empty());
    let Some(cutoff_res) = report.target_results.get("filter_cutoff") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert_eq!(cutoff_res.active_slot_count, 0);
    assert_near(cutoff_res.final_value, 50.0, 1e-9);

    let in_use_err = matrix.remove_target("filter_cutoff");
    assert_eq!(
        in_use_err,
        Err(ModulationMatrixError::TargetInUseBySlots { slot_count: 1 })
    );

    let removed_slot = matrix.remove_slot(10)?;
    assert_eq!(removed_slot.slot_id, 10);
    let removed_target = matrix.remove_target("filter_cutoff")?;
    assert_eq!(removed_target.id, "filter_cutoff");
    Ok(())
}

#[test]
fn test_depth_trimming_all_and_destination() -> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "cutoff",
        "截止频率",
        0.0,
        100.0,
        50.0,
        100.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;
    matrix.register_target(build_target(
        "resonance",
        "谐振峰",
        0.0,
        100.0,
        20.0,
        100.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;

    matrix.add_slot(build_slot(
        1,
        ModulationSource::Lfo(1),
        "cutoff",
        None,
        0.9,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;
    matrix.add_slot(build_slot(
        2,
        ModulationSource::Envelope(1),
        "cutoff",
        None,
        -0.8,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;
    matrix.add_slot(build_slot(
        3,
        ModulationSource::Macro(1),
        "resonance",
        None,
        0.85,
        ModulationPolarity::Unipolar,
        MappingCurve::Linear,
    ))?;

    let dest_trimmed = matrix.trim_destination_slot_depths("cutoff", 0.5)?;
    assert_eq!(dest_trimmed.len(), 2);
    assert_near(dest_trimmed[0].trimmed_amount, 0.5, 1e-9);
    assert_near(dest_trimmed[1].trimmed_amount, -0.5, 1e-9);
    assert_near(slot_amount_or_zero(&matrix, 3), 0.85, 1e-9);

    let all_trimmed = matrix.trim_all_slot_depths(0.4)?;
    assert_eq!(all_trimmed.len(), 3);
    assert_near(slot_amount_or_zero(&matrix, 1), 0.4, 1e-9);
    assert_near(slot_amount_or_zero(&matrix, 2), -0.4, 1e-9);
    assert_near(slot_amount_or_zero(&matrix, 3), 0.4, 1e-9);
    Ok(())
}

#[test]
fn test_conflict_merge_strategies_and_offset_clamping() -> Result<(), ModulationMatrixError> {
    let strategies = [
        (ConflictMergeStrategy::Sum, 60.0, 50.0, true),
        (ConflictMergeStrategy::Average, 30.0, 30.0, false),
        (ConflictMergeStrategy::MaxAbs, 40.0, 40.0, false),
        (ConflictMergeStrategy::LastWins, 20.0, 20.0, false),
        (ConflictMergeStrategy::Product, 68.0, 50.0, true),
    ];

    for (strategy, expected_raw, expected_clamped, expected_offset_clamped) in strategies {
        let mut matrix = ModulationMatrix::new();
        matrix.register_target(build_target(
            "gain", "增益", 0.0, 100.0, 40.0, 50.0, strategy, None,
        ))?;
        matrix.add_slot(build_slot(
            1,
            ModulationSource::Lfo(1),
            "gain",
            None,
            0.4,
            ModulationPolarity::Unipolar,
            MappingCurve::Linear,
        ))?;
        matrix.add_slot(build_slot(
            2,
            ModulationSource::Envelope(1),
            "gain",
            None,
            0.2,
            ModulationPolarity::Unipolar,
            MappingCurve::Linear,
        ))?;

        let mut source_values = BTreeMap::new();
        source_values.insert(ModulationSource::Lfo(1), 1.0);
        source_values.insert(ModulationSource::Envelope(1), 1.0);
        let input = ModulationEvalInput {
            source_values,
            ..ModulationEvalInput::default()
        };
        let report = matrix.evaluate(&input)?;
        let Some(res) = report.target_results.get("gain") else {
            return Err(ModulationMatrixError::TargetNotFound);
        };
        assert_near(res.raw_merged_offset, expected_raw, 1e-9);
        assert_near(res.clamped_offset, expected_clamped, 1e-9);
        assert_eq!(res.was_offset_clamped, expected_offset_clamped);
        assert_near(res.final_value, 40.0 + expected_clamped, 1e-9);
        assert_eq!(res.active_slot_count, 2);
    }
    Ok(())
}

#[test]
fn test_via_multiplier_negative_clamp_and_smoothing() -> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "pitch",
        "音高偏移",
        -12.0,
        12.0,
        0.0,
        12.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;

    let mut slot = build_slot(
        1,
        ModulationSource::Lfo(1),
        "pitch",
        Some(ModulationSource::Aftertouch),
        0.5,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    );
    slot.smoothing_ms = 20.0;
    matrix.add_slot(slot)?;

    let mut source_values = BTreeMap::new();
    source_values.insert(ModulationSource::Lfo(1), 1.0);
    source_values.insert(ModulationSource::Aftertouch, 0.5);
    let mut previous_smoothed_slots = BTreeMap::new();
    previous_smoothed_slots.insert(1, 0.0);

    let input = ModulationEvalInput {
        source_values,
        base_target_values: BTreeMap::new(),
        previous_smoothed_slots,
        delta_time_ms: 20.0,
    };

    let report = matrix.evaluate(&input)?;
    let target_raw_offset = 1.0 * 0.5 * 0.5 * 24.0;
    let alpha = 1.0 - (-1.0_f64).exp();
    let expected = target_raw_offset * alpha;
    let contrib = match report.slot_contributions.get(&1) {
        Some(&v) => v,
        None => return Err(ModulationMatrixError::SlotNotFound { slot_id: 1 }),
    };
    assert_near(contrib, expected, 1e-9);
    let Some(pitch_res) = report.target_results.get("pitch") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert_near(pitch_res.final_value, expected, 1e-9);

    let mut neg_via_sources = BTreeMap::new();
    neg_via_sources.insert(ModulationSource::Lfo(1), 1.0);
    neg_via_sources.insert(ModulationSource::Aftertouch, -0.8);
    let neg_report = matrix.evaluate(&ModulationEvalInput {
        source_values: neg_via_sources,
        ..ModulationEvalInput::default()
    })?;
    let Some(neg_pitch) = neg_report.target_results.get("pitch") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert_near(neg_pitch.final_value, 0.0, 1e-9);
    Ok(())
}

#[test]
fn test_target_value_clamping_flag() -> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "level",
        "输出电平",
        0.0,
        10.0,
        8.0,
        10.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;
    matrix.add_slot(build_slot(
        1,
        ModulationSource::Envelope(1),
        "level",
        None,
        0.5,
        ModulationPolarity::Unipolar,
        MappingCurve::Linear,
    ))?;

    let mut source_values = BTreeMap::new();
    source_values.insert(ModulationSource::Envelope(1), 1.0);
    let report = matrix.evaluate(&ModulationEvalInput {
        source_values,
        ..ModulationEvalInput::default()
    })?;
    let Some(res) = report.target_results.get("level") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert!(!res.was_offset_clamped);
    assert!(res.was_value_clamped);
    assert_near(res.final_value, 10.0, 1e-9);
    Ok(())
}

#[test]
fn test_deterministic_dag_cascade_evaluation() -> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "z_stage_one",
        "一级宏目标",
        0.0,
        100.0,
        50.0,
        100.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(1)),
    ))?;
    matrix.register_target(build_target(
        "a_stage_two",
        "二级滤波器目标",
        0.0,
        100.0,
        50.0,
        100.0,
        ConflictMergeStrategy::Sum,
        None,
    ))?;

    matrix.add_slot(build_slot(
        1,
        ModulationSource::Lfo(1),
        "z_stage_one",
        None,
        0.5,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;
    matrix.add_slot(build_slot(
        2,
        ModulationSource::Macro(1),
        "a_stage_two",
        None,
        0.25,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;

    let order = matrix.topological_order()?;
    assert_eq!(
        order,
        vec![String::from("z_stage_one"), String::from("a_stage_two")]
    );

    let mut source_values = BTreeMap::new();
    source_values.insert(ModulationSource::Lfo(1), 0.5);
    let input = ModulationEvalInput {
        source_values,
        ..ModulationEvalInput::default()
    };
    let report = matrix.evaluate(&input)?;
    let repeat_report = matrix.evaluate(&input)?;
    assert_eq!(report, repeat_report);

    let Some(stage_one) = report.target_results.get("z_stage_one") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert_near(stage_one.final_value, 75.0, 1e-9);

    let macro_val = match report.resolved_sources.get(&ModulationSource::Macro(1)) {
        Some(&v) => v,
        None => return Err(ModulationMatrixError::TargetNotFound),
    };
    assert_near(macro_val, 0.5, 1e-9);

    let Some(stage_two) = report.target_results.get("a_stage_two") else {
        return Err(ModulationMatrixError::TargetNotFound);
    };
    assert_near(stage_two.final_value, 62.5, 1e-9);
    Ok(())
}

#[test]
fn test_cycle_and_self_feedback_interception_preserves_state() -> Result<(), ModulationMatrixError>
{
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "node_a",
        "节点甲",
        0.0,
        10.0,
        5.0,
        10.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(1)),
    ))?;
    matrix.register_target(build_target(
        "node_b",
        "节点乙",
        0.0,
        10.0,
        5.0,
        10.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(2)),
    ))?;
    matrix.register_target(build_target(
        "node_c",
        "节点丙",
        0.0,
        10.0,
        5.0,
        10.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(3)),
    ))?;

    let self_err = matrix.add_slot(build_slot(
        1,
        ModulationSource::Macro(1),
        "node_a",
        None,
        0.3,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ));
    assert_eq!(
        self_err,
        Err(ModulationMatrixError::SelfFeedbackDetected {
            source: ModulationSource::Macro(1),
        })
    );

    let via_self_err = matrix.add_slot(build_slot(
        2,
        ModulationSource::Lfo(1),
        "node_a",
        Some(ModulationSource::Macro(1)),
        0.3,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ));
    assert_eq!(
        via_self_err,
        Err(ModulationMatrixError::SelfFeedbackDetected {
            source: ModulationSource::Macro(1),
        })
    );

    matrix.add_slot(build_slot(
        10,
        ModulationSource::Macro(1),
        "node_b",
        None,
        0.4,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;
    matrix.add_slot(build_slot(
        11,
        ModulationSource::Macro(2),
        "node_c",
        None,
        0.4,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ))?;

    let cycle_err = matrix.add_slot(build_slot(
        12,
        ModulationSource::Macro(3),
        "node_a",
        None,
        0.4,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ));
    assert_eq!(
        cycle_err,
        Err(ModulationMatrixError::CyclicDependencyDetected {
            involved_target_count: 3,
        })
    );
    assert!(matrix.get_slot(12).is_none());

    let via_cycle_err = matrix.add_slot(build_slot(
        13,
        ModulationSource::KeyTrack,
        "node_a",
        Some(ModulationSource::Macro(3)),
        0.4,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ));
    assert_eq!(
        via_cycle_err,
        Err(ModulationMatrixError::CyclicDependencyDetected {
            involved_target_count: 3,
        })
    );

    let update_cycle_err = matrix.update_slot(build_slot(
        11,
        ModulationSource::Macro(2),
        "node_a",
        None,
        0.4,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    ));
    assert_eq!(
        update_cycle_err,
        Err(ModulationMatrixError::CyclicDependencyDetected {
            involved_target_count: 2,
        })
    );
    assert_eq!(
        matrix.get_slot(11).map(|s| s.destination.as_str()),
        Some("node_c")
    );
    Ok(())
}

#[test]
fn test_non_finite_and_boundary_rejections_have_chinese_messages()
-> Result<(), ModulationMatrixError> {
    let mut matrix = ModulationMatrix::new();
    matrix.register_target(build_target(
        "pan",
        "声像",
        -1.0,
        1.0,
        0.0,
        1.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(9)),
    ))?;

    let mut invalid_cases: Vec<ModulationMatrixError> = Vec::new();

    if let Err(err) = matrix.register_target(build_target(
        "pan",
        "重复声像",
        -1.0,
        1.0,
        0.0,
        1.0,
        ConflictMergeStrategy::Sum,
        None,
    )) {
        invalid_cases.push(err);
    }
    if let Err(err) = matrix.register_target(build_target(
        "dup_fb",
        "重复反馈源目标",
        -1.0,
        1.0,
        0.0,
        1.0,
        ConflictMergeStrategy::Sum,
        Some(ModulationSource::Macro(9)),
    )) {
        invalid_cases.push(err);
    }
    if let Err(err) = matrix.add_slot(build_slot(
        1,
        ModulationSource::Random(1),
        "pan",
        None,
        f64::NAN,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    )) {
        invalid_cases.push(err);
    }
    if let Err(err) = matrix.add_slot(build_slot(
        2,
        ModulationSource::Sidechain(1),
        "pan",
        None,
        1.5,
        ModulationPolarity::Bipolar,
        MappingCurve::Linear,
    )) {
        invalid_cases.push(err);
    }
    if let Err(err) = (MappingCurve::Exponential {
        exponent: f64::INFINITY,
    })
    .validate()
    {
        invalid_cases.push(err);
    }
    if let Err(err) = (MappingCurve::SCurve { steepness: -1.0 }).validate() {
        invalid_cases.push(err);
    }
    if let Err(err) = (MappingCurve::Quantized { steps: 1 }).validate() {
        invalid_cases.push(err);
    }
    if let Err(err) = matrix.trim_all_slot_depths(1.2) {
        invalid_cases.push(err);
    }

    let mut bad_sources = BTreeMap::new();
    bad_sources.insert(ModulationSource::Lfo(1), f64::NEG_INFINITY);
    if let Err(err) = matrix.evaluate(&ModulationEvalInput {
        source_values: bad_sources,
        ..ModulationEvalInput::default()
    }) {
        invalid_cases.push(err);
    }

    if let Err(err) = matrix.evaluate(&ModulationEvalInput {
        delta_time_ms: -5.0,
        ..ModulationEvalInput::default()
    }) {
        invalid_cases.push(err);
    }

    let mut bad_base = BTreeMap::new();
    bad_base.insert(String::from("pan"), 2.0);
    if let Err(err) = matrix.evaluate(&ModulationEvalInput {
        base_target_values: bad_base,
        ..ModulationEvalInput::default()
    }) {
        invalid_cases.push(err);
    }

    assert_eq!(invalid_cases.len(), 11);
    for err in &invalid_cases {
        let message = err.to_string();
        assert!(!message.is_empty());
        assert!(
            message.chars().all(|ch| !ch.is_ascii_alphabetic()),
            "错误文案不应包含英文字母: {}",
            message
        );
    }
    Ok(())
}
