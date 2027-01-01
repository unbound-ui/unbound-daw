use std::collections::BTreeSet;

use super::*;

#[test]
fn grid_divisions_cover_8th_16th_32nd_and_triplets_at_canonical_ppq() -> Result<(), String> {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(max_template_steps(), 64);
    assert_eq!(max_timing_offset_ticks(), 480);
    assert_eq!(max_humanize_timing_ticks(), 120);
    assert_eq!(max_humanize_velocity_delta(), 40);

    let all = QuantizeGridDivision::all();
    assert_eq!(all.len(), 6);

    let expected_ticks = [
        (QuantizeGridDivision::Eighth, 480_u64, false, 8_usize),
        (QuantizeGridDivision::EighthTriplet, 320_u64, true, 12_usize),
        (QuantizeGridDivision::Sixteenth, 240_u64, false, 16_usize),
        (
            QuantizeGridDivision::SixteenthTriplet,
            160_u64,
            true,
            24_usize,
        ),
        (QuantizeGridDivision::ThirtySecond, 120_u64, false, 32_usize),
        (
            QuantizeGridDivision::ThirtySecondTriplet,
            80_u64,
            true,
            48_usize,
        ),
    ];

    for (division, ticks, is_triplet, default_steps) in expected_ticks {
        let actual_ticks = division
            .step_ticks(canonical_ppq())
            .map_err(|e| format!("{e}"))?;
        assert_eq!(actual_ticks, ticks);
        assert_eq!(division.is_triplet(), is_triplet);
        assert_eq!(division.default_cycle_steps(), default_steps);
        assert!(!division.label_zh().is_empty());
    }
    Ok(())
}

#[test]
fn legacy_ppq_normalization_roundtrip_is_exact() -> Result<(), String> {
    let scaled_up = normalize_tick_to_ppq(240, 480, 960).map_err(|e| format!("{e}"))?;
    assert_eq!(scaled_up, 480);

    let scaled_neg = normalize_tick_to_ppq(-120, 480, 960).map_err(|e| format!("{e}"))?;
    assert_eq!(scaled_neg, -240);

    let same = normalize_tick_to_ppq(777, 960, 960).map_err(|e| format!("{e}"))?;
    assert_eq!(same, 777);

    let invalid = normalize_tick_to_ppq(100, 0, 960);
    assert!(matches!(
        invalid,
        Err(GrooveQuantizeSpecError::InvalidPpq { ppq: 0 })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("不支持的四分音符刻度基准"));
    }
    Ok(())
}

#[test]
fn swing_percentage_offset_matches_straight_triplet_and_dotted_ratios() -> Result<(), String> {
    let straight =
        SwingOffsetSpec::new(QuantizeGridDivision::Sixteenth, 50.0).map_err(|e| format!("{e}"))?;
    assert_eq!(
        straight
            .offset_ticks_for_step(0, 960)
            .map_err(|e| format!("{e}"))?,
        0
    );
    assert_eq!(
        straight
            .offset_ticks_for_step(1, 960)
            .map_err(|e| format!("{e}"))?,
        0
    );

    let triplet_swing = SwingOffsetSpec::new(QuantizeGridDivision::Sixteenth, 200.0 / 3.0)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(
        triplet_swing
            .offset_ticks_for_step(0, 960)
            .map_err(|e| format!("{e}"))?,
        0
    );
    assert_eq!(
        triplet_swing
            .offset_ticks_for_step(1, 960)
            .map_err(|e| format!("{e}"))?,
        80
    );

    let dotted_swing =
        SwingOffsetSpec::new(QuantizeGridDivision::Eighth, 75.0).map_err(|e| format!("{e}"))?;
    assert_eq!(
        dotted_swing
            .offset_ticks_for_step(1, 960)
            .map_err(|e| format!("{e}"))?,
        240
    );

    let reverse_swing = SwingOffsetSpec::new(QuantizeGridDivision::ThirtySecond, 25.0)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(
        reverse_swing
            .offset_ticks_for_step(1, 960)
            .map_err(|e| format!("{e}"))?,
        -60
    );
    Ok(())
}

#[test]
fn strength_blending_interpolates_from_zero_to_full_snap() -> Result<(), String> {
    let template = GrooveQuantizeTemplate::straight_16th().map_err(|e| format!("{e}"))?;
    let note = MidiNoteEvent {
        note_id: 101,
        pitch: 60,
        start_tick: 280,
        duration_ticks: 200,
        velocity: 100,
    };

    let mut params_zero = GrooveQuantizeParams::full_snap(7);
    params_zero.strength = 0.0;
    let q_zero = quantize_note(&note, &template, &params_zero).map_err(|e| format!("{e}"))?;
    assert_eq!(q_zero.quantized_start_tick, 280);
    assert_eq!(q_zero.applied_timing_delta_ticks, 0);

    let mut params_half = GrooveQuantizeParams::full_snap(7);
    params_half.strength = 0.5;
    let q_half = quantize_note(&note, &template, &params_half).map_err(|e| format!("{e}"))?;
    assert_eq!(q_half.quantized_start_tick, 260);
    assert_eq!(q_half.applied_timing_delta_ticks, -20);

    let params_full = GrooveQuantizeParams::full_snap(7);
    let q_full = quantize_note(&note, &template, &params_full).map_err(|e| format!("{e}"))?;
    assert_eq!(q_full.quantized_start_tick, 240);
    assert_eq!(q_full.applied_timing_delta_ticks, -40);
    assert_eq!(q_full.matched_grid_step, 1);
    assert_eq!(q_full.matched_template_step, 1);
    Ok(())
}

#[test]
fn custom_groove_step_template_applies_timing_velocity_accent_and_duration() -> Result<(), String> {
    let step_downbeat =
        GrooveStep::with_timing_and_velocity(12, 1.2, 5, 1.1, 1.0).map_err(|e| format!("{e}"))?;
    let step_offbeat = GrooveStep::with_timing_and_velocity(-10, 0.75, -5, 0.8, 0.5)
        .map_err(|e| format!("{e}"))?;

    let mut tags = BTreeSet::new();
    tags.insert(String::from("自定义"));
    let template = GrooveQuantizeTemplate::new(
        "custom_two_step",
        "自定义两步律动",
        QuantizeGridDivision::Sixteenth,
        960,
        50.0,
        vec![step_downbeat, step_offbeat],
        tags,
    )
    .map_err(|e| format!("{e}"))?;

    let notes = [
        MidiNoteEvent {
            note_id: 1,
            pitch: 36,
            start_tick: 10,
            duration_ticks: 200,
            velocity: 90,
        },
        MidiNoteEvent {
            note_id: 2,
            pitch: 42,
            start_tick: 250,
            duration_ticks: 200,
            velocity: 100,
        },
    ];

    let mut params = GrooveQuantizeParams::full_snap(42);
    params.velocity_weight = 1.0;
    params.duration_weight = 1.0;

    let report = quantize_notes_batch(&notes, &template, &params).map_err(|e| format!("{e}"))?;
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.affected_note_count, 2);

    let first = report
        .notes
        .first()
        .ok_or_else(|| String::from("缺少第 1 个结果"))?;
    assert_eq!(first.quantized_start_tick, 12);
    assert_eq!(first.quantized_duration_ticks, 220);
    assert_eq!(first.quantized_velocity, 113);

    let second = report
        .notes
        .get(1)
        .ok_or_else(|| String::from("缺少第 2 个结果"))?;
    assert_eq!(second.quantized_start_tick, 230);
    assert_eq!(second.quantized_duration_ticks, 160);
    assert_eq!(second.quantized_velocity, 85);

    assert_eq!(report.step_distribution.get(&0), Some(&1));
    assert_eq!(report.step_distribution.get(&1), Some(&1));
    assert_eq!(report.max_abs_timing_delta_ticks, 20);
    assert!((report.mean_abs_timing_delta_ticks - 11.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn deterministic_humanize_stays_within_bounds_and_repeats_identically() -> Result<(), String> {
    let template = GrooveQuantizeTemplate::classic_swing_16th(58.0).map_err(|e| format!("{e}"))?;
    let mut notes = Vec::new();
    for idx in 0..32_u64 {
        notes.push(MidiNoteEvent {
            note_id: 1000 + idx,
            pitch: 60,
            start_tick: idx * 240,
            duration_ticks: 180,
            velocity: 80,
        });
    }

    let params = GrooveQuantizeParams {
        strength: 1.0,
        timing_weight: 1.0,
        velocity_weight: 0.0,
        duration_weight: 0.0,
        humanize_timing_max_ticks: 35,
        humanize_velocity_max_delta: 18,
        seed: 2026_0519,
    };

    let run_a = quantize_notes_batch(&notes, &template, &params).map_err(|e| format!("{e}"))?;
    let run_b = quantize_notes_batch(&notes, &template, &params).map_err(|e| format!("{e}"))?;
    assert_eq!(run_a, run_b);

    let baseline_params = GrooveQuantizeParams {
        humanize_timing_max_ticks: 0,
        humanize_velocity_max_delta: 0,
        ..params
    };
    let baseline =
        quantize_notes_batch(&notes, &template, &baseline_params).map_err(|e| format!("{e}"))?;

    let mut any_timing_diff = false;
    let mut any_vel_diff = false;
    for (hum, base) in run_a.notes.iter().zip(baseline.notes.iter()) {
        let timing_diff =
            (i128::from(hum.quantized_start_tick) - i128::from(base.quantized_start_tick)).abs();
        assert!(timing_diff <= 35);
        if timing_diff > 0 {
            any_timing_diff = true;
        }
        let vel_diff =
            (i16::from(hum.quantized_velocity) - i16::from(base.quantized_velocity)).abs();
        assert!(vel_diff <= 18);
        if vel_diff > 0 {
            any_vel_diff = true;
        }
    }
    assert!(any_timing_diff);
    assert!(any_vel_diff);
    Ok(())
}

#[test]
fn registry_presets_lookup_filter_and_upsert_work() -> Result<(), String> {
    let mut registry =
        GrooveTemplateRegistry::with_builtin_presets().map_err(|e| format!("{e}"))?;
    assert!(!registry.is_empty());
    assert_eq!(registry.len(), 6);

    let ids = registry.list_ids();
    assert_eq!(ids.len(), 6);

    let sixteenth_templates = registry.filter_by_grid(QuantizeGridDivision::Sixteenth);
    assert_eq!(sixteenth_templates.len(), 4);

    let thirty_second_templates = registry.filter_by_grid(QuantizeGridDivision::ThirtySecond);
    assert_eq!(thirty_second_templates.len(), 1);

    let swing_tagged = registry.filter_by_tag("摇摆");
    assert_eq!(swing_tagged.len(), 3);

    let duplicate =
        registry.register(GrooveQuantizeTemplate::straight_16th().map_err(|e| format!("{e}"))?);
    assert!(matches!(
        duplicate,
        Err(GrooveQuantizeSpecError::DuplicateTemplateId { .. })
    ));

    let notes = [MidiNoteEvent {
        note_id: 9,
        pitch: 48,
        start_tick: 130,
        duration_ticks: 100,
        velocity: 90,
    }];
    let report = registry
        .quantize_with_template(
            "builtin_tight_32nd_hihat",
            &notes,
            &GrooveQuantizeParams::full_snap(1),
        )
        .map_err(|e| format!("{e}"))?;
    assert_eq!(report.grid, QuantizeGridDivision::ThirtySecond);
    assert_eq!(report.notes.len(), 1);

    let mut updated = GrooveQuantizeTemplate::straight_16th().map_err(|e| format!("{e}"))?;
    updated.name = String::from("标准十六分直拍更新版");
    registry.upsert(updated).map_err(|e| format!("{e}"))?;
    let fetched = registry
        .get("builtin_straight_16th")
        .ok_or_else(|| String::from("未读取到更新后的模板"))?;
    assert_eq!(fetched.name, "标准十六分直拍更新版");

    let removed = registry
        .remove("builtin_straight_16th")
        .map_err(|e| format!("{e}"))?;
    assert_eq!(removed.id, "builtin_straight_16th");
    assert_eq!(registry.len(), 5);

    let missing = registry.remove("nonexistent_tpl");
    assert!(matches!(
        missing,
        Err(GrooveQuantizeSpecError::TemplateNotFound { .. })
    ));
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_simplified_chinese_messages() -> Result<(), String> {
    let mut bad_strength = GrooveQuantizeParams::full_snap(0);
    bad_strength.strength = 1.25;
    let err_strength = bad_strength.validate();
    assert!(matches!(
        err_strength,
        Err(GrooveQuantizeSpecError::ParameterOutOfRange {
            field: "吸附强度",
            ..
        })
    ));
    if let Err(err) = err_strength {
        assert!(err.to_string().contains("超出允许范围"));
    }

    let mut nan_weight = GrooveQuantizeParams::full_snap(0);
    nan_weight.velocity_weight = f64::NAN;
    let err_nan = nan_weight.validate();
    assert!(matches!(
        err_nan,
        Err(GrooveQuantizeSpecError::NonFiniteParameter {
            field: "力度加权系数"
        })
    ));
    if let Err(err) = err_nan {
        assert!(err.to_string().contains("必须为有限数值"));
    }

    let mut bad_humanize_timing = GrooveQuantizeParams::full_snap(0);
    bad_humanize_timing.humanize_timing_max_ticks = 121;
    assert!(matches!(
        bad_humanize_timing.validate(),
        Err(GrooveQuantizeSpecError::ParameterOutOfRange {
            field: "随机人性化时序上限",
            ..
        })
    ));

    let mut bad_humanize_vel = GrooveQuantizeParams::full_snap(0);
    bad_humanize_vel.humanize_velocity_max_delta = 41;
    assert!(matches!(
        bad_humanize_vel.validate(),
        Err(GrooveQuantizeSpecError::ParameterOutOfRange {
            field: "随机人性化力度上限",
            ..
        })
    ));

    let empty_id = GrooveQuantizeTemplate::new(
        "   ",
        "名称",
        QuantizeGridDivision::Sixteenth,
        960,
        50.0,
        vec![GrooveStep::neutral()],
        BTreeSet::new(),
    );
    assert!(matches!(
        empty_id,
        Err(GrooveQuantizeSpecError::EmptyTemplateId)
    ));

    let empty_name = GrooveQuantizeTemplate::new(
        "valid_id",
        "",
        QuantizeGridDivision::Sixteenth,
        960,
        50.0,
        vec![GrooveStep::neutral()],
        BTreeSet::new(),
    );
    assert!(matches!(
        empty_name,
        Err(GrooveQuantizeSpecError::EmptyTemplateName)
    ));

    let empty_steps = GrooveQuantizeTemplate::new(
        "valid_id",
        "空步进模板",
        QuantizeGridDivision::Sixteenth,
        960,
        50.0,
        Vec::new(),
        BTreeSet::new(),
    );
    assert!(matches!(
        empty_steps,
        Err(GrooveQuantizeSpecError::InvalidStepCount { count: 0, max: 64 })
    ));

    let bad_offset = GrooveStep::with_timing_and_velocity(481, 1.0, 0, 1.0, 1.0);
    assert!(matches!(
        bad_offset,
        Err(GrooveQuantizeSpecError::StepTimingOffsetOutOfRange {
            offset_ticks: 481,
            limit_ticks: 480,
            ..
        })
    ));

    let bad_note = MidiNoteEvent {
        note_id: 77,
        pitch: 128,
        start_tick: 0,
        duration_ticks: 100,
        velocity: 100,
    };
    let err_note = bad_note.validate();
    assert!(matches!(
        err_note,
        Err(GrooveQuantizeSpecError::InvalidMidiNote { note_id: 77, .. })
    ));
    if let Err(err) = err_note {
        assert!(err.to_string().contains("音符 77 参数无效"));
    }

    let overflow_err = GrooveQuantizeSpecError::TickOverflow {
        context: "测试边界",
    };
    assert!(overflow_err.to_string().contains("时间刻度计算发生溢出"));
    Ok(())
}
