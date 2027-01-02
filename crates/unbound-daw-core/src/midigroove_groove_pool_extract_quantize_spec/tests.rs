use super::*;

fn sample_note(
    note_id: u64,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) -> SourceMidiNote {
    SourceMidiNote {
        note_id,
        pitch,
        start_tick,
        duration_ticks,
        velocity,
    }
}

#[test]
fn grid_definitions_cover_ten_modes_at_ppq_960() {
    let grids = QuantizeGrid::all();
    assert_eq!(grids.len(), 10);
    assert_eq!(QuantizeGrid::Quarter.step_ticks(), 960);
    assert_eq!(QuantizeGrid::Eighth.step_ticks(), 480);
    assert_eq!(QuantizeGrid::Sixteenth.step_ticks(), 240);
    assert_eq!(QuantizeGrid::ThirtySecond.step_ticks(), 120);
    assert_eq!(QuantizeGrid::SixtyFourth.step_ticks(), 60);
    assert_eq!(QuantizeGrid::QuarterTriplet.step_ticks(), 640);
    assert_eq!(QuantizeGrid::EighthTriplet.step_ticks(), 320);
    assert_eq!(QuantizeGrid::SixteenthTriplet.step_ticks(), 160);
    assert_eq!(QuantizeGrid::ThirtySecondTriplet.step_ticks(), 80);
    assert_eq!(QuantizeGrid::SixtyFourthTriplet.step_ticks(), 40);
    assert!(!QuantizeGrid::Sixteenth.is_triplet());
    assert!(QuantizeGrid::SixteenthTriplet.is_triplet());
    assert_eq!(QuantizeGrid::Sixteenth.label_zh(), "十六分音符");
}

#[test]
fn legacy_ppq_480_normalizes_losslessly_to_960() -> Result<(), GrooveExtractQuantizeError> {
    assert_eq!(normalize_legacy_tick(120, 480)?, 240);
    assert_eq!(normalize_legacy_tick(-15, 480)?, -30);
    assert_eq!(normalize_legacy_unsigned_tick(480, 480)?, 960);
    assert_eq!(normalize_legacy_tick(100, 960)?, 100);
    assert_eq!(
        normalize_legacy_tick(100, 0),
        Err(GrooveExtractQuantizeError::UnsupportedPpq { actual: 0 })
    );
    assert_eq!(
        normalize_legacy_unsigned_tick(100, 9601),
        Err(GrooveExtractQuantizeError::UnsupportedPpq { actual: 9601 })
    );
    Ok(())
}

#[test]
fn extract_groove_captures_micro_timing_and_velocity_weights()
-> Result<(), GrooveExtractQuantizeError> {
    let notes = vec![
        sample_note(1, 36, 0, 240, 100),
        sample_note(2, 42, 260, 240, 80),
        sample_note(3, 38, 480, 240, 120),
        sample_note(4, 42, 748, 240, 60),
    ];
    let mut cfg =
        GrooveExtractionConfig::default_16th("mpc_pocket".to_string(), "MPC 松弛律动".to_string());
    cfg.reference_velocity = Some(100);
    let tpl = extract_groove_template(&notes, &cfg)?;
    assert_eq!(tpl.ppq, 960);
    assert_eq!(tpl.steps.len(), 16);
    assert_eq!(tpl.populated_step_count(), 4);
    assert_eq!(tpl.extracted_note_count, 4);
    assert_eq!(tpl.steps[0].timing_offset_ticks, 0);
    assert_eq!(tpl.steps[0].velocity_weight_bps, 10_000);
    assert_eq!(tpl.steps[1].timing_offset_ticks, 20);
    assert_eq!(tpl.steps[1].velocity_weight_bps, 8_000);
    assert_eq!(tpl.steps[2].velocity_weight_bps, 12_000);
    assert_eq!(tpl.steps[3].timing_offset_ticks, 28);
    assert_eq!(tpl.steps[3].velocity_weight_bps, 6_000);
    assert_eq!(tpl.cycle_ticks()?, 3840);
    Ok(())
}

#[test]
fn extract_groove_handles_legacy_480_source_ppq() -> Result<(), GrooveExtractQuantizeError> {
    let notes = vec![
        sample_note(10, 36, 0, 120, 100),
        sample_note(11, 42, 132, 120, 90),
    ];
    let mut cfg = GrooveExtractionConfig::default_16th(
        "legacy_480".to_string(),
        "历史 480 提取模板".to_string(),
    );
    cfg.source_ppq = 480;
    cfg.reference_velocity = Some(100);
    let tpl = extract_groove_template(&notes, &cfg)?;
    assert_eq!(tpl.steps[1].timing_offset_ticks, 24);
    assert_eq!(tpl.steps[1].velocity_weight_bps, 9_000);
    Ok(())
}

#[test]
fn build_swing_template_and_blend_strength_scaling() -> Result<(), GrooveExtractQuantizeError> {
    let swing = build_swing_template(
        "swing_60".to_string(),
        "六十摇摆".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        6_000,
    )?;
    assert_eq!(swing.steps[1].timing_offset_ticks, 48);

    let notes = vec![
        sample_note(1, 36, 10, 240, 100),
        sample_note(2, 42, 240, 240, 100),
    ];
    let half_blend = GrooveBlendParams {
        quantize_strength_bps: 5_000,
        timing_strength_bps: 5_000,
        velocity_strength_bps: 5_000,
        duration_strength_bps: 0,
        humanize_timing_ticks: 0,
        humanize_velocity: 0,
        seed: 42,
        clamp_negative_to_zero: true,
    };
    let report = apply_groove_to_notes(&swing, &notes, &half_blend, 0)?;
    assert_eq!(report.applied_notes[0].applied_start_tick, 5);
    assert_eq!(report.applied_notes[1].applied_start_tick, 264);
    assert_eq!(report.applied_notes[1].applied_velocity, 96);
    assert_eq!(report.velocity_changed_count, 1);

    let committed = commit_applied_notes(&report);
    assert_eq!(committed[1].start_tick, 264);
    assert_eq!(committed[1].velocity, 96);
    Ok(())
}

#[test]
fn deterministic_humanize_is_bit_exact_for_same_seed() -> Result<(), GrooveExtractQuantizeError> {
    let swing = build_swing_template(
        "swing_58".to_string(),
        "五八摇摆".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        5_800,
    )?;
    let notes = vec![
        sample_note(1, 36, 0, 240, 100),
        sample_note(2, 42, 240, 240, 90),
        sample_note(3, 38, 480, 240, 110),
    ];
    let blend = GrooveBlendParams {
        quantize_strength_bps: 10_000,
        timing_strength_bps: 10_000,
        velocity_strength_bps: 10_000,
        duration_strength_bps: 10_000,
        humanize_timing_ticks: 24,
        humanize_velocity: 12,
        seed: 2027_0102,
        clamp_negative_to_zero: true,
    };
    let first = apply_groove_to_notes(&swing, &notes, &blend, 0)?;
    let second = apply_groove_to_notes(&swing, &notes, &blend, 0)?;
    assert_eq!(first, second);
    for note in &first.applied_notes {
        assert!(note.humanize_timing_delta.abs() <= 24);
        assert!(note.humanize_velocity_delta.abs() <= 12);
        assert!(note.applied_velocity >= 1 && note.applied_velocity <= 127);
    }
    Ok(())
}

#[test]
fn pool_binding_phase_offset_and_bypass_behave_cleanly() -> Result<(), GrooveExtractQuantizeError> {
    let mut pool = GroovePoolSpec::new();
    let tpl = build_swing_template(
        "swing_62".to_string(),
        "六二摇摆".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        6_200,
    )?;
    pool.insert_template(tpl)?;
    assert_eq!(pool.template_ids(), vec!["swing_62".to_string()]);

    pool.bind_clip(ClipGrooveBinding {
        clip_id: 7,
        template_id: "swing_62".to_string(),
        blend: GrooveBlendParams::full_groove(99),
        enabled: true,
        phase_offset_steps: 1,
    })?;
    assert!(pool.bound_clips_for_template("swing_62").contains(&7));

    let notes = vec![sample_note(1, 36, 0, 240, 100)];
    let active = pool.commit_clip_notes(7, &notes)?;
    assert_eq!(active[0].start_tick, 58);

    pool.bind_clip(ClipGrooveBinding {
        clip_id: 7,
        template_id: "swing_62".to_string(),
        blend: GrooveBlendParams::full_groove(99),
        enabled: false,
        phase_offset_steps: 1,
    })?;
    let bypassed = pool.commit_clip_notes(7, &notes)?;
    assert_eq!(bypassed[0].start_tick, 0);
    assert_eq!(bypassed[0].velocity, 100);

    pool.remove_template("swing_62");
    assert!(pool.get_binding(7).is_none());
    Ok(())
}

#[test]
fn template_diff_and_error_messages_are_chinese() -> Result<(), GrooveExtractQuantizeError> {
    let straight = build_swing_template(
        "straight".to_string(),
        "直拍".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        5_000,
    )?;
    let swung = build_swing_template(
        "swung".to_string(),
        "摇摆".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        6_667,
    )?;
    let diff = diff_templates_summary(&straight, &swung)?;
    assert_eq!(diff.step_count, 16);
    assert_eq!(diff.max_abs_timing_diff_ticks, 80);
    assert_eq!(diff.changed_step_indices.len(), 8);

    let err = GrooveExtractQuantizeError::EmptySourceNotes;
    assert_eq!(err.to_string(), "源音符列表为空，无法提取律动模板");
    let err_strength = GrooveExtractQuantizeError::StrengthOutOfRange {
        field: "时值偏移",
        value_bps: 12_000,
    };
    assert!(err_strength.to_string().contains("混合强度超出允许范围"));
    Ok(())
}

#[test]
fn negative_start_clamps_to_zero_when_enabled() -> Result<(), GrooveExtractQuantizeError> {
    let mut tpl = build_swing_template(
        "early_push".to_string(),
        "抢拍模板".to_string(),
        QuantizeGrid::Sixteenth,
        4,
        5_000,
    )?;
    tpl.steps[0].timing_offset_ticks = -40;
    let notes = vec![sample_note(1, 36, 10, 240, 100)];
    let blend = GrooveBlendParams::full_groove(7);
    let report = apply_groove_to_notes(&tpl, &notes, &blend, 0)?;
    assert_eq!(report.applied_notes[0].applied_start_tick, 0);
    assert_eq!(report.clamped_start_count, 1);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs() {
    let bad_swing = build_swing_template(
        "bad".to_string(),
        "无效".to_string(),
        QuantizeGrid::Sixteenth,
        16,
        8_000,
    );
    assert_eq!(
        bad_swing,
        Err(GrooveExtractQuantizeError::InvalidSwingPercent { percent_bps: 8_000 })
    );

    let dup_notes = vec![
        sample_note(5, 60, 0, 240, 100),
        sample_note(5, 64, 240, 240, 90),
    ];
    let cfg = GrooveExtractionConfig::default_16th("dup".to_string(), "重复".to_string());
    assert_eq!(
        extract_groove_template(&dup_notes, &cfg),
        Err(GrooveExtractQuantizeError::DuplicateNoteId { note_id: 5 })
    );

    let bad_blend = GrooveBlendParams {
        quantize_strength_bps: 10_001,
        ..GrooveBlendParams::neutral()
    };
    assert_eq!(
        bad_blend.validate(),
        Err(GrooveExtractQuantizeError::StrengthOutOfRange {
            field: "量化",
            value_bps: 10_001,
        })
    );
}
