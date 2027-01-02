use super::*;

fn sample_note(midi_pitch: u8, staff_step: i8, subdivision: u8) -> GraceNoteEntry {
    GraceNoteEntry {
        midi_pitch,
        staff_step,
        subdivision,
        accidental_width_sp: 0.0,
    }
}

fn sample_acciaccatura_group(notes: Vec<GraceNoteEntry>) -> GraceGroupInput {
    GraceGroupInput {
        group_id: String::from("g-acc-1"),
        voice_id: 1,
        kind: GraceNoteKind::Acciaccatura,
        timing_mode: GraceTimingMode::PreBeat,
        stem_direction: GraceStemDirection::Up,
        notes,
        principal_onset_tick: 480,
        principal_duration_ticks: 480,
        principal_is_dotted: false,
        previous_note_duration_ticks: Some(480),
        principal_accidental_width_sp: 0.0,
        adjacent_barline: None,
    }
}

#[test]
fn scale_profile_distinguishes_acciaccatura_and_appoggiatura() {
    let config = GraceNoteSpacingConfig::default();
    let acc = compute_scale_profile(GraceNoteKind::Acciaccatura, &config);
    let app = compute_scale_profile(GraceNoteKind::Appoggiatura, &config);

    assert!(acc.is_ok());
    assert!(app.is_ok());
    if let (Ok(acc_p), Ok(app_p)) = (acc, app) {
        assert!((acc_p.scale_ratio - 0.65).abs() < 1e-6);
        assert!((app_p.scale_ratio - 0.72).abs() < 1e-6);
        assert!(app_p.notehead_width_sp > acc_p.notehead_width_sp);
        assert!(app_p.font_size_mm > acc_p.font_size_mm);
    }
}

#[test]
fn single_acciaccatura_has_flag_slash_and_no_beam() {
    let config = GraceNoteSpacingConfig::default();
    let input = sample_acciaccatura_group(vec![sample_note(72, 2, 8)]);
    let result = evaluate_grace_group_spec(&input, &config);

    assert!(result.is_ok());
    if let Ok(spec) = result {
        assert!(!spec.beam_and_slash.is_beamed);
        assert!(spec.beam_and_slash.has_slash);
        assert!(spec.beam_and_slash.beam_geometry.is_none());
        assert!(spec.beam_and_slash.slash_geometry.is_some());
        if let Some(slash) = spec.beam_and_slash.slash_geometry {
            assert!(slash.crosses_flag);
            assert!(!slash.crosses_beam);
            assert!((slash.angle_deg - 38.0).abs() < 1e-6);
            assert!(slash.end_x_sp > slash.start_x_sp);
            assert!(slash.end_y_sp > slash.start_y_sp);
        }
    }
}

#[test]
fn single_acciaccatura_stem_down_inverts_slash_angle() {
    let config = GraceNoteSpacingConfig::default();
    let mut input = sample_acciaccatura_group(vec![sample_note(60, -4, 8)]);
    input.stem_direction = GraceStemDirection::Down;
    let result = evaluate_grace_group_spec(&input, &config);

    assert!(result.is_ok());
    if let Ok(spec) = result {
        if let Some(slash) = spec.beam_and_slash.slash_geometry {
            assert!((slash.angle_deg + 38.0).abs() < 1e-6);
            assert!(slash.end_y_sp < slash.start_y_sp);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn multi_note_acciaccatura_uses_beam_and_crosses_beam_with_slash() {
    let config = GraceNoteSpacingConfig::default();
    let input = sample_acciaccatura_group(vec![
        sample_note(67, -1, 16),
        sample_note(69, 0, 16),
        sample_note(71, 1, 32),
        sample_note(72, 2, 16),
    ]);
    let result = evaluate_grace_group_spec(&input, &config);

    assert!(result.is_ok());
    if let Ok(spec) = result {
        assert!(spec.beam_and_slash.is_beamed);
        assert!(spec.beam_and_slash.has_slash);
        assert!(spec.horizontal.compression_ratio < 1.0);
        if let Some(beam) = &spec.beam_and_slash.beam_geometry {
            assert_eq!(beam.beam_count, 3);
            assert!(beam.slope.abs() <= config.max_beam_slope + 1e-9);
            assert!(beam.end_x_sp > beam.start_x_sp);
            assert!(
                beam.secondary_beam_segments
                    .iter()
                    .any(|seg| seg.level == 3 && seg.is_partial_hook)
            );
        } else {
            assert!(false);
        }
        if let Some(slash) = &spec.beam_and_slash.slash_geometry {
            assert!(!slash.crosses_flag);
            assert!(slash.crosses_beam);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn grace_note_accidentals_expand_width_and_record_positions() {
    let config = GraceNoteSpacingConfig::default();
    let plain = sample_acciaccatura_group(vec![sample_note(68, 0, 16), sample_note(70, 1, 16)]);
    let mut with_acc = plain.clone();
    with_acc.notes[0].accidental_width_sp = 0.95;

    let res_plain = evaluate_grace_group_spec(&plain, &config);
    let res_acc = evaluate_grace_group_spec(&with_acc, &config);
    assert!(res_plain.is_ok() && res_acc.is_ok());
    if let (Ok(p), Ok(a)) = (res_plain, res_acc) {
        assert!(a.horizontal.total_width_sp > p.horizontal.total_width_sp);
        assert!(a.horizontal.note_positions[0].accidental_x_sp.is_some());
        assert!(a.horizontal.note_positions[1].accidental_x_sp.is_none());
    }
}

#[test]
fn appoggiatura_has_no_slash_and_borrows_on_beat_from_principal() {
    let config = GraceNoteSpacingConfig::default();
    let input = GraceGroupInput {
        group_id: String::from("g-app-1"),
        voice_id: 1,
        kind: GraceNoteKind::Appoggiatura,
        timing_mode: GraceTimingMode::OnBeat,
        stem_direction: GraceStemDirection::Up,
        notes: vec![sample_note(74, 3, 8)],
        principal_onset_tick: 960,
        principal_duration_ticks: 480,
        principal_is_dotted: false,
        previous_note_duration_ticks: Some(480),
        principal_accidental_width_sp: 0.95,
        adjacent_barline: None,
    };
    let result = evaluate_grace_group_spec(&input, &config);

    assert!(result.is_ok());
    if let Ok(spec) = result {
        assert!(!spec.beam_and_slash.has_slash);
        assert!(spec.beam_and_slash.slash_geometry.is_none());
        assert_eq!(spec.midi_timing.borrowed_from_principal_ticks, 240);
        assert_eq!(spec.midi_timing.borrowed_from_previous_ticks, 0);
        assert_eq!(spec.midi_timing.adjusted_principal_onset_tick, 1200);
        assert_eq!(spec.midi_timing.adjusted_principal_duration_ticks, 240);
        assert_eq!(spec.midi_timing.grace_events.len(), 1);
        assert_eq!(spec.midi_timing.grace_events[0].onset_tick, 960);
        assert_eq!(spec.midi_timing.grace_events[0].duration_ticks, 240);
        assert!(spec.horizontal.principal_clearance_sp > config.principal_gap_sp);
    }
}

#[test]
fn dotted_appoggiatura_borrows_two_thirds_of_principal_duration() {
    let config = GraceNoteSpacingConfig::default();
    let input = GraceGroupInput {
        group_id: String::from("g-app-dotted"),
        voice_id: 1,
        kind: GraceNoteKind::Appoggiatura,
        timing_mode: GraceTimingMode::OnBeat,
        stem_direction: GraceStemDirection::Up,
        notes: vec![sample_note(76, 4, 8)],
        principal_onset_tick: 0,
        principal_duration_ticks: 720,
        principal_is_dotted: true,
        previous_note_duration_ticks: None,
        principal_accidental_width_sp: 0.0,
        adjacent_barline: None,
    };
    let result = allocate_grace_midi_timing(&input, &config);

    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.borrowed_total_ticks, 480);
        assert_eq!(plan.adjusted_principal_onset_tick, 480);
        assert_eq!(plan.adjusted_principal_duration_ticks, 240);
    }
}

#[test]
fn pre_beat_acciaccatura_borrows_from_previous_note_and_keeps_principal_onset() {
    let config = GraceNoteSpacingConfig::default();
    let input = sample_acciaccatura_group(vec![
        sample_note(67, -1, 16),
        sample_note(69, 0, 16),
        sample_note(71, 1, 16),
    ]);
    let result = allocate_grace_midi_timing(&input, &config);

    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.borrowed_total_ticks, 90);
        assert_eq!(plan.borrowed_from_previous_ticks, 90);
        assert_eq!(plan.borrowed_from_principal_ticks, 0);
        assert_eq!(plan.adjusted_previous_duration_ticks, Some(390));
        assert_eq!(plan.adjusted_principal_onset_tick, 480);
        assert_eq!(plan.adjusted_principal_duration_ticks, 480);
        assert_eq!(plan.grace_events.len(), 3);
        assert_eq!(plan.grace_events[0].onset_tick, 390);
        let last = &plan.grace_events[2];
        assert_eq!(last.onset_tick + u64::from(last.duration_ticks), 480);
    }
}

#[test]
fn on_beat_acciaccatura_caps_borrowed_ticks_by_ratio() {
    let config = GraceNoteSpacingConfig::default();
    let mut input = sample_acciaccatura_group(vec![
        sample_note(67, -1, 16),
        sample_note(69, 0, 16),
        sample_note(71, 1, 16),
        sample_note(72, 2, 16),
    ]);
    input.timing_mode = GraceTimingMode::OnBeat;
    input.principal_duration_ticks = 240;

    let result = allocate_grace_midi_timing(&input, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.borrowed_total_ticks, 60);
        assert_eq!(plan.borrowed_from_principal_ticks, 60);
        assert_eq!(plan.adjusted_principal_onset_tick, 540);
        assert_eq!(plan.adjusted_principal_duration_ticks, 180);
        let total_grace: u32 = plan.grace_events.iter().map(|e| e.duration_ticks).sum();
        assert_eq!(total_grace, 60);
    }
}

#[test]
fn compression_ratio_monotonically_decreases_and_respects_floor() {
    let config = GraceNoteSpacingConfig::default();
    let r1 = compute_group_compression_ratio(1, &config);
    let r2 = compute_group_compression_ratio(2, &config);
    let r4 = compute_group_compression_ratio(4, &config);
    let r12 = compute_group_compression_ratio(12, &config);

    assert!(r1.is_ok() && r2.is_ok() && r4.is_ok() && r12.is_ok());
    if let (Ok(v1), Ok(v2), Ok(v4), Ok(v12)) = (r1, r2, r4, r12) {
        assert!((v1 - 1.0).abs() < 1e-9);
        assert!((v2 - 1.0).abs() < 1e-9);
        assert!(v4 < v2);
        assert!(v12 <= v4);
        assert!((v12 - 0.58).abs() < 1e-9);
    }
}

#[test]
fn barline_avoidance_shifts_principal_right_when_after_barline_crowded() {
    let config = GraceNoteSpacingConfig::default();
    let barline = BarlineContext {
        barline_kind: BarlineKind::RepeatStart,
        barline_x_sp: 10.0,
        principal_x_sp: 12.5,
        policy: BarlinePlacementPolicy::AfterBarline,
    };
    let report = resolve_barline_avoidance(2.4, 0.75, &barline, &config);

    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert!(rep.collision_resolved);
        assert!(rep.principal_shift_right_sp > 0.0);
        assert!((rep.group_shifted_left_sp - 0.0).abs() < 1e-9);
        assert!((rep.actual_barline_gap_sp - config.barline_clearance_sp).abs() < 1e-9);
    }
}

#[test]
fn barline_avoidance_shifts_group_left_when_before_barline() {
    let config = GraceNoteSpacingConfig::default();
    let mut input = sample_acciaccatura_group(vec![sample_note(69, 0, 8), sample_note(71, 1, 8)]);
    input.adjacent_barline = Some(BarlineContext {
        barline_kind: BarlineKind::Single,
        barline_x_sp: 10.0,
        principal_x_sp: 11.5,
        policy: BarlinePlacementPolicy::BeforeBarline,
    });
    let result = evaluate_grace_group_spec(&input, &config);

    assert!(result.is_ok());
    if let Ok(spec) = result {
        assert!(spec.barline_avoidance.is_some());
        if let Some(rep) = spec.barline_avoidance {
            assert!(rep.collision_resolved);
            assert!(rep.group_shifted_left_sp > 0.0);
            assert!((rep.principal_shift_right_sp - 0.0).abs() < 1e-9);
            assert!((rep.actual_barline_gap_sp - config.barline_clearance_sp).abs() < 1e-9);
        }
    }
}

#[test]
fn multi_voice_alignment_right_aligns_and_detects_vertical_collision() {
    let config = GraceNoteSpacingConfig::default();
    let voice1 = GraceGroupInput {
        group_id: String::from("v1"),
        voice_id: 1,
        kind: GraceNoteKind::Acciaccatura,
        timing_mode: GraceTimingMode::PreBeat,
        stem_direction: GraceStemDirection::Up,
        notes: vec![
            sample_note(69, 0, 16),
            sample_note(71, 1, 16),
            sample_note(72, 2, 16),
        ],
        principal_onset_tick: 480,
        principal_duration_ticks: 480,
        principal_is_dotted: false,
        previous_note_duration_ticks: Some(480),
        principal_accidental_width_sp: 0.0,
        adjacent_barline: None,
    };
    let voice2 = GraceGroupInput {
        group_id: String::from("v2"),
        voice_id: 2,
        kind: GraceNoteKind::Acciaccatura,
        timing_mode: GraceTimingMode::PreBeat,
        stem_direction: GraceStemDirection::Up,
        notes: vec![sample_note(71, 1, 8)],
        principal_onset_tick: 480,
        principal_duration_ticks: 480,
        principal_is_dotted: false,
        previous_note_duration_ticks: Some(480),
        principal_accidental_width_sp: 0.0,
        adjacent_barline: None,
    };

    let aligned = align_multi_voice_grace_groups(
        &[voice1, voice2],
        GraceAlignmentAnchor::RightAlignedToPrincipal,
        &config,
    );

    assert!(aligned.is_ok());
    if let Ok(plan) = aligned {
        assert_eq!(plan.max_grace_count, 3);
        assert_eq!(
            plan.recommended_voice_stem_directions.get(&1),
            Some(&GraceStemDirection::Up)
        );
        assert_eq!(
            plan.recommended_voice_stem_directions.get(&2),
            Some(&GraceStemDirection::Down)
        );
        assert!(plan.vertical_collision_pairs.contains(&(1, 2)));
        if let (Some(l1), Some(l2)) = (plan.voice_layouts.get(&1), plan.voice_layouts.get(&2)) {
            assert!((l1.aligned_right_x_sp - l2.aligned_right_x_sp).abs() < 1e-9);
            assert_eq!(l2.column_slots, vec![2]);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn multi_voice_alignment_supports_left_and_proportional_anchors() {
    let config = GraceNoteSpacingConfig::default();
    let voice1 = sample_acciaccatura_group(vec![
        sample_note(76, 4, 16),
        sample_note(77, 5, 16),
        sample_note(79, 6, 16),
    ]);
    let mut voice2 = sample_acciaccatura_group(vec![sample_note(55, -8, 8)]);
    voice2.group_id = String::from("v2-low");
    voice2.voice_id = 2;

    let left_plan = align_multi_voice_grace_groups(
        &[voice1.clone(), voice2.clone()],
        GraceAlignmentAnchor::LeftAlignedToEarliestVoice,
        &config,
    );
    assert!(left_plan.is_ok());
    if let Ok(plan) = left_plan {
        assert!(plan.vertical_collision_pairs.is_empty());
        if let (Some(l1), Some(l2)) = (plan.voice_layouts.get(&1), plan.voice_layouts.get(&2)) {
            assert!((l1.aligned_left_x_sp - l2.aligned_left_x_sp).abs() < 1e-9);
            assert_eq!(l2.column_slots, vec![0]);
        } else {
            assert!(false);
        }
    }

    let prop_plan = align_multi_voice_grace_groups(
        &[voice1, voice2],
        GraceAlignmentAnchor::ProportionalCompressed,
        &config,
    );
    assert!(prop_plan.is_ok());
    if let Ok(plan) = prop_plan {
        if let (Some(l1), Some(l2)) = (plan.voice_layouts.get(&1), plan.voice_layouts.get(&2)) {
            assert!(l2.aligned_left_x_sp > l1.aligned_left_x_sp);
            assert!(l2.aligned_right_x_sp < l1.aligned_right_x_sp);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let config = GraceNoteSpacingConfig::default();

    let empty_group = sample_acciaccatura_group(Vec::new());
    let err_empty = evaluate_grace_group_spec(&empty_group, &config);
    assert!(matches!(
        err_empty,
        Err(GraceNoteSpecError::EmptyGraceGroup { .. })
    ));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("倚音组"));
    }

    let mut bad_sub = sample_acciaccatura_group(vec![sample_note(60, 0, 12)]);
    let err_sub = evaluate_grace_group_spec(&bad_sub, &config);
    assert!(matches!(
        err_sub,
        Err(GraceNoteSpecError::InvalidNoteSubdivision {
            subdivision: 12,
            ..
        })
    ));
    if let Err(err) = err_sub {
        assert!(err.to_string().contains("时值分母无效"));
    }

    bad_sub.notes = vec![sample_note(60, 0, 8)];
    bad_sub.principal_onset_tick = 0;
    bad_sub.previous_note_duration_ticks = None;
    let err_budget = allocate_grace_midi_timing(&bad_sub, &config);
    assert!(matches!(
        err_budget,
        Err(GraceNoteSpecError::InsufficientBorrowBudget { .. })
    ));
    if let Err(err) = err_budget {
        assert!(err.to_string().contains("可借用演奏时长不足"));
    }

    let dup_a = sample_acciaccatura_group(vec![sample_note(64, -2, 8)]);
    let dup_b = sample_acciaccatura_group(vec![sample_note(67, -1, 8)]);
    let err_dup = align_multi_voice_grace_groups(
        &[dup_a, dup_b],
        GraceAlignmentAnchor::LeftAlignedToEarliestVoice,
        &config,
    );
    assert!(matches!(
        err_dup,
        Err(GraceNoteSpecError::DuplicateVoiceId { voice_id: 1 })
    ));
    if let Err(err) = err_dup {
        assert!(err.to_string().contains("重复声部编号"));
    }

    let mut bad_cfg = GraceNoteSpacingConfig::default();
    bad_cfg.single_flag_slash_angle_mdeg = 5_000;
    let err_angle = validate_config(&bad_cfg);
    assert!(matches!(
        err_angle,
        Err(GraceNoteSpecError::InvalidSlashAngle { angle_mdeg: 5_000 })
    ));
    if let Err(err) = err_angle {
        assert!(err.to_string().contains("倚音斜线角度超出允许范围"));
    }
}
