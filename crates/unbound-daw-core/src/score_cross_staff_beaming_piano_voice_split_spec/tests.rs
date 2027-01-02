use super::*;

fn make_note(id: u64, tick: u64, dur: u64, pitch: u8) -> PianoNoteEvent {
    PianoNoteEvent::new(id, tick, dur, pitch)
}

fn make_beamed_note(
    id: u64,
    tick: u64,
    dur: u64,
    pitch: u8,
    group_id: u64,
    x_sp: f64,
    levels: u8,
) -> PianoNoteEvent {
    PianoNoteEvent::new(id, tick, dur, pitch).with_beam_group(group_id, x_sp, levels)
}

#[test]
fn config_default_passes_validation() {
    let config = PianoSplitConfig::default();
    assert!(config.validate().is_ok());
    let geometry = PianoGrandStaffGeometry::default();
    assert!(geometry.validate().is_ok());
    assert_eq!(geometry.single_staff_height_sp(), 4.0);
    assert_eq!(geometry.treble_bottom_y_sp(), 4.0);
    assert_eq!(geometry.bass_top_y_sp(), 10.5);
    assert_eq!(geometry.bass_bottom_y_sp(), 14.5);
    assert_eq!(geometry.center_between_staves_y_sp(), 7.25);
    assert_eq!(geometry.total_height_sp(), 14.5);
}

#[test]
fn config_invalid_bounds_return_chinese_errors() {
    let mut cfg = PianoSplitConfig::default();
    cfg.min_split_pitch = 70;
    let err = cfg.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("切分点音高边界非法"));
    }

    let mut cfg2 = PianoSplitConfig::default();
    cfg2.max_comfortable_hand_span_semitones = 18;
    cfg2.hard_hand_span_limit_semitones = 12;
    if let Err(e) = cfg2.validate() {
        assert!(e.to_string().contains("手距跨度边界非法"));
    } else {
        assert!(false);
    }

    let mut cfg3 = PianoSplitConfig::default();
    cfg3.slope_clamp_min = 0.1;
    if let Err(e) = cfg3.validate() {
        assert!(e.to_string().contains("符杠斜率钳位边界非法"));
    } else {
        assert!(false);
    }

    let mut cfg4 = PianoSplitConfig::default();
    cfg4.min_stem_length_sp = 9.0;
    cfg4.max_stem_length_sp = 4.0;
    if let Err(e) = cfg4.validate() {
        assert!(e.to_string().contains("符干长度边界非法"));
    } else {
        assert!(false);
    }
}

#[test]
fn geometry_validation_and_diatonic_mapping() {
    let mut geo = PianoGrandStaffGeometry::default();
    geo.staff_space_mm = 0.4;
    if let Err(e) = geo.validate() {
        assert!(e.to_string().contains("五线谱线距"));
    } else {
        assert!(false);
    }

    let mut geo2 = PianoGrandStaffGeometry::default();
    geo2.staff_lines = 4;
    if let Err(e) = geo2.validate() {
        assert!(e.to_string().contains("谱线数量必须为 5"));
    } else {
        assert!(false);
    }

    let mut geo3 = PianoGrandStaffGeometry::default();
    geo3.inter_staff_gap_sp = 2.0;
    if let Err(e) = geo3.validate() {
        assert!(e.to_string().contains("谱表间距"));
    } else {
        assert!(false);
    }

    let valid = PianoGrandStaffGeometry::default();
    assert_eq!(midi_to_diatonic_from_c4(60), 0);
    assert_eq!(midi_to_diatonic_from_c4(64), 2);
    assert_eq!(midi_to_diatonic_from_c4(77), 10);
    assert_eq!(midi_to_diatonic_from_c4(57), -2);
    assert_eq!(valid.note_y_sp_on_staff(77, StaffSide::Treble), 0.0);
    assert_eq!(valid.note_y_sp_on_staff(64, StaffSide::Treble), 4.0);
    assert_eq!(valid.note_y_sp_on_staff(57, StaffSide::Bass), 10.5);
    assert_eq!(valid.note_y_sp_on_staff(43, StaffSide::Bass), 14.5);
    assert!(valid.is_within_staff(67, StaffSide::Treble));
    assert!(!valid.is_within_staff(48, StaffSide::Treble));
    assert!(valid.is_within_staff(50, StaffSide::Bass));
    assert_eq!(valid.ledger_line_count(60, StaffSide::Treble), 1);
    assert_eq!(valid.ledger_line_count(60, StaffSide::Bass), 1);
    assert_eq!(valid.ledger_line_count(72, StaffSide::Treble), 0);
    assert_eq!(midi_pitch_name_cn(60), "C4");
    assert_eq!(midi_pitch_name_cn(69), "A4");
    assert_eq!(midi_pitch_name_cn(36), "C2");
}

#[test]
fn note_validation_rejects_empty_duplicate_and_bad_values() {
    let engine = PianoCrossStaffEngine::default();
    if let Err(e) = engine.split_voices(&[]) {
        assert!(e.to_string().contains("为空"));
    } else {
        assert!(false);
    }

    let dup_notes = vec![make_note(1, 0, 480, 60), make_note(1, 480, 480, 64)];
    if let Err(e) = engine.split_voices(&dup_notes) {
        assert!(e.to_string().contains("重复音符标识"));
    } else {
        assert!(false);
    }

    let bad_pitch = vec![make_note(2, 0, 480, 130)];
    if let Err(e) = engine.split_voices(&bad_pitch) {
        assert!(e.to_string().contains("超出合法范围"));
    } else {
        assert!(false);
    }

    let zero_dur = vec![make_note(3, 0, 0, 60)];
    if let Err(e) = engine.split_voices(&zero_dur) {
        assert!(e.to_string().contains("必须大于 0"));
    } else {
        assert!(false);
    }

    let nan_x = vec![PianoNoteEvent::new(4, 0, 480, 60).with_beam_group(1, f64::NAN, 1)];
    if let Err(e) = engine.split_voices(&nan_x) {
        assert!(e.to_string().contains("NaN"));
    } else {
        assert!(false);
    }
}

#[test]
fn dynamic_pivot_curve_tracks_register_shifts_and_clamps() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_note(1, 0, 480, 36),
        make_note(2, 0, 480, 48),
        make_note(3, 480, 480, 40),
        make_note(4, 480, 480, 52),
        make_note(5, 3840, 480, 64),
        make_note(6, 3840, 480, 84),
        make_note(7, 4320, 480, 68),
        make_note(8, 4320, 480, 88),
    ];

    let curve_res = engine.compute_dynamic_pivot_curve(&notes);
    assert!(curve_res.is_ok());
    if let Ok(curve) = curve_res {
        assert!(!curve.samples.is_empty());
        assert!(curve.min_pivot >= engine.config.min_split_pitch);
        assert!(curve.max_pivot <= engine.config.max_split_pitch);
        let early = curve.pivot_at_tick(0, 60);
        let late = curve.pivot_at_tick(4320, 60);
        assert!(late > early);
        assert!(curve.pivot_drift_semitones() >= 4);
    }
}

#[test]
fn constant_pivot_when_dynamic_disabled() {
    let mut cfg = PianoSplitConfig::default();
    cfg.allow_dynamic_pivot = false;
    cfg.base_split_pitch = 62;
    let engine_res = PianoCrossStaffEngine::new(cfg, PianoGrandStaffGeometry::default());
    assert!(engine_res.is_ok());
    if let Ok(engine) = engine_res {
        let notes = vec![make_note(1, 0, 480, 36), make_note(2, 0, 480, 84)];
        let curve_res = engine.compute_dynamic_pivot_curve(&notes);
        assert!(curve_res.is_ok());
        if let Ok(curve) = curve_res {
            assert_eq!(curve.min_pivot, 62);
            assert_eq!(curve.max_pivot, 62);
            assert_eq!(curve.pivot_at_tick(0, engine.config.base_split_pitch), 62);
        }
    }
}

#[test]
fn hand_span_penalty_evaluates_comfortable_and_hard_limits() {
    let engine = PianoCrossStaffEngine::default();
    let octave = engine.evaluate_hand_span(&[60, 64, 67, 72]);
    assert!(octave.is_some());
    if let Some(m) = octave {
        assert_eq!(m.semitone_span, 12);
        assert!(!m.exceeds_comfortable);
        assert!(!m.exceeds_hard_limit);
        assert_eq!(m.penalty_score, 0.0);
    }

    let tenth = engine.evaluate_hand_span(&[48, 63]);
    assert!(tenth.is_some());
    if let Some(m) = tenth {
        assert_eq!(m.semitone_span, 15);
        assert!(m.exceeds_comfortable);
        assert!(!m.exceeds_hard_limit);
        assert!(m.penalty_score > 0.0);
    }

    let wide = engine.evaluate_hand_span(&[40, 60]);
    assert!(wide.is_some());
    if let Some(m) = wide {
        assert_eq!(m.semitone_span, 20);
        assert!(m.exceeds_comfortable);
        assert!(m.exceeds_hard_limit);
        assert!(m.penalty_score > 30.0);
    }
}

#[test]
fn wide_chord_splits_across_hands_to_minimize_span_penalty() {
    let engine = PianoCrossStaffEngine::default();
    let chord = vec![
        make_note(10, 0, 960, 48).with_chord_group(1),
        make_note(11, 0, 960, 55).with_chord_group(1),
        make_note(12, 0, 960, 64).with_chord_group(1),
        make_note(13, 0, 960, 72).with_chord_group(1),
        make_note(14, 0, 960, 76).with_chord_group(1),
    ];

    let res = engine.split_voices(&chord);
    assert!(res.is_ok());
    if let Ok(split) = res {
        assert_eq!(split.chord_decisions.len(), 1);
        let decision = &split.chord_decisions[0];
        assert!(decision.was_split_across_hands);
        assert!(!decision.left_hand_notes.is_empty());
        assert!(!decision.right_hand_notes.is_empty());
        if let Some(lh) = decision.left_span {
            assert!(lh.semitone_span <= 12);
        }
        if let Some(rh) = decision.right_span {
            assert!(rh.semitone_span <= 12);
        }
        assert_eq!(decision.total_penalty, 0.0);
    }
}

#[test]
fn forced_override_table_controls_hand_staff_stem_and_ties() {
    let mut table = ForcedOverrideTable::new();
    let ov1 = ForcedAssignmentOverride::for_hand(1, HandAssignment::LeftHand)
        .with_staff(StaffSide::Bass)
        .with_stem(StemDirection::Up)
        .with_voice(3)
        .with_tie_lock(true);
    assert!(table.insert(ov1).is_ok());

    let ov2 = ForcedAssignmentOverride::for_staff(3, StaffSide::Treble)
        .with_source(OverrideSource::ScoreAnnotation);
    assert!(table.insert(ov2).is_ok());

    let invalid = ForcedAssignmentOverride {
        note_id: 99,
        forced_hand: None,
        forced_staff: None,
        forced_stem: None,
        forced_voice: None,
        source: OverrideSource::None,
        lock_across_ties: false,
    };
    if let Err(e) = table.insert(invalid) {
        assert!(e.to_string().contains("至少需要指定"));
    } else {
        assert!(false);
    }

    let engine = PianoCrossStaffEngine::default().with_overrides(table);
    let notes = vec![
        make_note(1, 0, 480, 72),
        make_note(2, 480, 480, 72).with_tie_from(1),
        make_note(3, 960, 480, 45),
    ];

    let res = engine.split_voices(&notes);
    assert!(res.is_ok());
    if let Ok(split) = res {
        assert_eq!(split.override_hits, 3);
        if let Some(n1) = split.find_note(1) {
            assert_eq!(n1.hand, HandAssignment::LeftHand);
            assert_eq!(n1.staff, StaffSide::Bass);
            assert_eq!(n1.stem_direction, StemDirection::Up);
            assert_eq!(n1.voice_index, 3);
            assert_eq!(n1.reason, SplitRuleReason::UserForcedOverride);
        } else {
            assert!(false);
        }
        if let Some(n2) = split.find_note(2) {
            assert_eq!(n2.hand, HandAssignment::LeftHand);
            assert_eq!(n2.staff, StaffSide::Bass);
            assert!(n2.override_applied);
        } else {
            assert!(false);
        }
        if let Some(n3) = split.find_note(3) {
            assert_eq!(n3.staff, StaffSide::Treble);
            assert_eq!(n3.override_source, OverrideSource::ScoreAnnotation);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn hysteresis_keeps_repeated_borderline_pitch_on_previous_hand() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_note(1, 0, 240, 48),
        make_note(2, 240, 240, 55),
        make_note(3, 480, 240, 60),
        make_note(4, 720, 240, 60),
    ];
    let res = engine.split_voices(&notes);
    assert!(res.is_ok());
    if let Ok(split) = res {
        let n3 = split.find_note(3);
        let n4 = split.find_note(4);
        assert!(n3.is_some());
        assert!(n4.is_some());
        if let (Some(a), Some(b)) = (n3, n4) {
            assert_eq!(a.hand, b.hand);
            assert_eq!(b.reason, SplitRuleReason::HysteresisPreserved);
        }
    }
}

#[test]
fn cross_staff_beam_centers_between_staves_with_opposite_stems() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_beamed_note(1, 0, 240, 48, 10, 0.0, 1),
        make_beamed_note(2, 240, 240, 55, 10, 3.0, 1),
        make_beamed_note(3, 480, 240, 67, 10, 6.0, 1),
        make_beamed_note(4, 720, 240, 74, 10, 9.0, 1),
    ];
    let res = engine.analyze_full_score(&notes);
    assert!(res.is_ok());
    if let Ok((_, beams, report)) = res {
        assert_eq!(beams.len(), 1);
        let beam = &beams[0];
        assert!(beam.is_cross_staff);
        assert_eq!(beam.anchor_side, BeamAnchorSide::CenterBetweenStaves);
        assert!(beam.has_opposite_stems);
        assert!(beam.stem_count_up() >= 1);
        assert!(beam.stem_count_down() >= 1);
        assert!(beam.clamped_slope >= engine.config.slope_clamp_min - 1e-6);
        assert!(beam.clamped_slope <= engine.config.slope_clamp_max + 1e-6);
        assert!(beam.beam_center_y_sp >= engine.geometry.treble_bottom_y_sp());
        assert!(beam.beam_center_y_sp <= engine.geometry.bass_top_y_sp());
        assert_eq!(report.cross_staff_beam_groups, 1);
    }
}

#[test]
fn beam_slope_clamps_steep_contour_and_flattens_zigzag() {
    let slope_steep = fit_least_squares_slope(&[(0.0, 10.0), (2.0, 6.0), (4.0, 2.0)]);
    assert!(slope_steep < -1.0);
    assert!(is_zigzag_or_flat_contour(&[4.0, 4.0, 4.0]));
    assert!(is_zigzag_or_flat_contour(&[2.0, 6.0, 1.0, 7.0]));
    assert!(!is_zigzag_or_flat_contour(&[1.0, 2.5, 4.0, 5.5]));

    let engine = PianoCrossStaffEngine::default();
    let steep_notes = vec![
        make_beamed_note(1, 0, 240, 60, 20, 0.0, 1),
        make_beamed_note(2, 240, 240, 72, 20, 2.0, 1),
        make_beamed_note(3, 480, 240, 84, 20, 4.0, 1),
    ];
    let res1 = engine.analyze_full_score(&steep_notes);
    assert!(res1.is_ok());
    if let Ok((_, beams, _)) = res1 {
        assert_eq!(beams.len(), 1);
        assert!(beams[0].slope_was_clamped);
        assert!(beams[0].clamped_slope.abs() <= engine.config.slope_clamp_max + 1e-6);
    }

    let zigzag_notes = vec![
        make_beamed_note(11, 0, 240, 64, 21, 0.0, 1),
        make_beamed_note(12, 240, 240, 76, 21, 2.5, 1),
        make_beamed_note(13, 480, 240, 62, 21, 5.0, 1),
        make_beamed_note(14, 720, 240, 77, 21, 7.5, 1),
    ];
    let res2 = engine.analyze_full_score(&zigzag_notes);
    assert!(res2.is_ok());
    if let Ok((_, beams, _)) = res2 {
        assert_eq!(beams.len(), 1);
        assert!(beams[0].flattened_for_contour);
        assert!((beams[0].clamped_slope).abs() < 1e-6);
    }
}

#[test]
fn secondary_beam_segments_and_fractional_hooks_generate_properly() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_beamed_note(1, 0, 240, 64, 30, 0.0, 1),
        make_beamed_note(2, 240, 120, 67, 30, 2.5, 2),
        make_beamed_note(3, 360, 120, 71, 30, 4.5, 2),
        make_beamed_note(4, 480, 240, 72, 30, 7.0, 1),
        make_beamed_note(5, 720, 120, 74, 30, 9.5, 2),
    ];
    let res = engine.analyze_full_score(&notes);
    assert!(res.is_ok());
    if let Ok((_, beams, _)) = res {
        assert_eq!(beams.len(), 1);
        let beam = &beams[0];
        let primary_count = beam
            .segments
            .iter()
            .filter(|s| s.level == BeamLevel::Primary)
            .count();
        let secondary_count = beam
            .segments
            .iter()
            .filter(|s| s.level == BeamLevel::Secondary)
            .count();
        assert_eq!(primary_count, 1);
        assert_eq!(secondary_count, 1);
        assert_eq!(beam.hooks.len(), 1);
        assert_eq!(beam.hooks[0].note_id, 5);
        assert_eq!(beam.hooks[0].level, BeamLevel::Secondary);
        assert!(!beam.hooks[0].points_right);
        assert!(beam.segments[0].length_sp() > 0.0);
    }
}

#[test]
fn same_staff_beam_respects_minimum_stem_length() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_beamed_note(1, 0, 240, 67, 40, 0.0, 1),
        make_beamed_note(2, 240, 240, 69, 40, 2.5, 1),
        make_beamed_note(3, 480, 240, 71, 40, 5.0, 1),
    ];
    let res = engine.analyze_full_score(&notes);
    assert!(res.is_ok());
    if let Ok((_, beams, _)) = res {
        assert_eq!(beams.len(), 1);
        let beam = &beams[0];
        assert!(!beam.is_cross_staff);
        assert!(beam.min_stem_length_sp + 1e-6 >= engine.config.min_stem_length_sp);
    }
}

#[test]
fn deterministic_output_and_report_summary_content() {
    let engine = PianoCrossStaffEngine::default();
    let notes = vec![
        make_beamed_note(4, 720, 240, 76, 50, 9.0, 1),
        make_beamed_note(1, 0, 240, 43, 50, 0.0, 1),
        make_beamed_note(3, 480, 240, 64, 50, 6.0, 1),
        make_beamed_note(2, 240, 240, 52, 50, 3.0, 1),
        make_note(5, 960, 960, 48).with_chord_group(9),
        make_note(6, 960, 960, 67).with_chord_group(9),
    ];
    let rev: Vec<PianoNoteEvent> = notes.iter().cloned().rev().collect();

    let r1 = engine.analyze_full_score(&notes);
    let r2 = engine.analyze_full_score(&rev);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok((s1, b1, rep1)), Ok((s2, b2, rep2))) = (r1, r2) {
        assert_eq!(s1.assigned_notes, s2.assigned_notes);
        assert_eq!(b1, b2);
        assert_eq!(rep1.summary_cn, rep2.summary_cn);
        assert!(rep1.summary_cn.contains("共分析 6 个音符"));
        assert!(rep1.summary_cn.contains("跨谱表符杠组"));
        assert_eq!(rep1.error_count, 0);
        assert_eq!(rep1.total_notes, 6);
        assert_eq!(rep1.right_hand_notes + rep1.left_hand_notes, 6);
    }
}

#[test]
fn override_table_merge_remove_and_validate_missing_ref() {
    let mut t1 = ForcedOverrideTable::new();
    assert!(
        t1.insert(ForcedAssignmentOverride::for_hand(
            1,
            HandAssignment::RightHand
        ))
        .is_ok()
    );
    let mut t2 = ForcedOverrideTable::new();
    assert!(
        t2.insert(ForcedAssignmentOverride::for_staff(2, StaffSide::Bass))
            .is_ok()
    );
    assert_eq!(t1.merge_from(&t2), Ok(1));
    assert_eq!(t1.len(), 2);

    let notes = vec![make_note(1, 0, 480, 60)];
    if let Err(e) = t1.validate_against_notes(&notes) {
        assert!(e.to_string().contains("不存在于当前乐谱集合中"));
    } else {
        assert!(false);
    }

    assert!(t1.remove(2).is_some());
    assert!(t1.validate_against_notes(&notes).is_ok());
    t1.clear();
    assert!(t1.is_empty());
}

#[test]
fn beam_level_and_label_helpers_cover_all_variants() {
    assert_eq!(BeamLevel::from_index(1), Some(BeamLevel::Primary));
    assert_eq!(BeamLevel::from_index(2), Some(BeamLevel::Secondary));
    assert_eq!(BeamLevel::from_index(3), Some(BeamLevel::Tertiary));
    assert_eq!(BeamLevel::from_index(4), Some(BeamLevel::Quaternary));
    assert_eq!(BeamLevel::from_index(5), None);
    assert_eq!(StaffSide::Treble.opposite(), StaffSide::Bass);
    assert_eq!(
        HandAssignment::RightHand.opposite(),
        HandAssignment::LeftHand
    );
    assert_eq!(StemDirection::Up.opposite(), StemDirection::Down);
    assert_eq!(StaffSide::Treble.label_cn(), "高音谱表");
    assert_eq!(HandAssignment::LeftHand.label_cn(), "左手");
    assert_eq!(StemDirection::Down.label_cn(), "朝下");
    assert_eq!(BeamAnchorSide::CenterBetweenStaves.label_cn(), "大谱表中央");
    assert_eq!(
        SplitRuleReason::UserForcedOverride.label_cn(),
        "用户强制归属覆盖"
    );
    assert_eq!(ValidationSeverity::Warning.label_cn(), "警告");
}
