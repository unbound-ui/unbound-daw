use super::{
    ArpeggioDirection, ArpeggioGlyphKind, ArpeggioRollError, CrossStaffSpanMode, NotePitchEntry,
    OffsetTimingAnchor, default_arpeggio_roll_spec, plan_arpeggio_batch, plan_arpeggio_roll,
    resolve_glyph_kind, validate_arpeggio_spec,
};

fn sample_note(
    note_id: u32,
    staff_index: u16,
    midi_pitch: u8,
    staff_y_sp: f64,
    notehead_left_x_sp: f64,
    beat_pos: f64,
    base_duration_beats: f64,
) -> NotePitchEntry {
    NotePitchEntry {
        note_id,
        staff_index,
        voice_index: 1,
        midi_pitch,
        diatonic_step: i16::from(midi_pitch),
        staff_y_sp,
        notehead_left_x_sp,
        beat_pos,
        base_duration_beats,
    }
}

#[test]
fn test_default_spec_is_valid() {
    let spec = default_arpeggio_roll_spec(1);
    assert!(validate_arpeggio_spec(&spec).is_ok());
}

#[test]
fn test_invalid_spec_parameters_rejected() {
    let mut spec = default_arpeggio_roll_spec(2);
    spec.total_spread_beats = 0.0;
    assert!(matches!(
        validate_arpeggio_spec(&spec),
        Err(ArpeggioRollError::InvalidSpecParameter {
            field: "total_spread_beats",
            ..
        })
    ));

    let mut spec_ratio = default_arpeggio_roll_spec(3);
    spec_ratio.max_spread_ratio = 0.99;
    assert!(matches!(
        validate_arpeggio_spec(&spec_ratio),
        Err(ArpeggioRollError::InvalidSpecParameter {
            field: "max_spread_ratio",
            ..
        })
    ));

    let mut spec_nan = default_arpeggio_roll_spec(4);
    spec_nan.wavy_amplitude_sp = f64::NAN;
    assert!(matches!(
        validate_arpeggio_spec(&spec_nan),
        Err(ArpeggioRollError::InvalidSpecParameter {
            field: "wavy_amplitude_sp",
            ..
        })
    ));
}

#[test]
fn test_resolve_glyph_kind_rules() {
    assert_eq!(
        resolve_glyph_kind(ArpeggioDirection::Upward, false),
        ArpeggioGlyphKind::WavyLinePlain
    );
    assert_eq!(
        resolve_glyph_kind(ArpeggioDirection::Upward, true),
        ArpeggioGlyphKind::WavyLineUpArrow
    );
    assert_eq!(
        resolve_glyph_kind(ArpeggioDirection::Downward, false),
        ArpeggioGlyphKind::WavyLineDownArrow
    );
    assert_eq!(
        resolve_glyph_kind(ArpeggioDirection::NonArpeggiated, true),
        ArpeggioGlyphKind::SquareBracket
    );
}

#[test]
fn test_upward_roll_on_beat_offsets() {
    let spec = default_arpeggio_roll_spec(10);
    let notes = vec![
        sample_note(101, 0, 72, 1.0, 12.0, 1.0, 2.0),
        sample_note(102, 0, 60, 4.0, 11.5, 1.0, 2.0),
        sample_note(103, 0, 67, 2.5, 12.0, 1.0, 2.0),
    ];
    let plan = match plan_arpeggio_roll(&spec, &notes, true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(plan.glyph, ArpeggioGlyphKind::WavyLineUpArrow);
    assert_eq!(plan.wavy_segments.len(), 1);
    assert!(plan.wavy_segments[0].arrow_at_top);
    assert!(!plan.wavy_segments[0].arrow_at_bottom);
    assert!((plan.anchor_x_sp - (11.5 - spec.left_clearance_sp)).abs() < 1e-6);
    assert_eq!(plan.note_offsets[0].midi_pitch, 60);
    assert_eq!(plan.note_offsets[1].midi_pitch, 67);
    assert_eq!(plan.note_offsets[2].midi_pitch, 72);
    assert!((plan.note_offsets[0].onset_offset_beats - 0.0).abs() < 1e-6);
    assert!((plan.note_offsets[1].onset_offset_beats - 0.125).abs() < 1e-6);
    assert!((plan.note_offsets[2].onset_offset_beats - 0.25).abs() < 1e-6);
}

#[test]
fn test_downward_roll_before_beat_offsets() {
    let mut spec = default_arpeggio_roll_spec(11);
    spec.direction = ArpeggioDirection::Downward;
    spec.timing_anchor = OffsetTimingAnchor::BeforeBeatFinishOnBeat;
    let notes = vec![
        sample_note(201, 0, 60, 4.0, 10.0, 2.0, 1.0),
        sample_note(202, 0, 64, 3.0, 10.0, 2.0, 1.0),
        sample_note(203, 0, 72, 1.0, 10.0, 2.0, 1.0),
    ];
    let plan = match plan_arpeggio_roll(&spec, &notes, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(plan.glyph, ArpeggioGlyphKind::WavyLineDownArrow);
    assert!(!plan.wavy_segments[0].arrow_at_top);
    assert!(plan.wavy_segments[0].arrow_at_bottom);
    assert_eq!(plan.note_offsets[0].midi_pitch, 72);
    assert_eq!(plan.note_offsets[2].midi_pitch, 60);
    assert!((plan.note_offsets[0].onset_offset_beats - (-0.25)).abs() < 1e-6);
    assert!((plan.note_offsets[2].onset_offset_beats - 0.0).abs() < 1e-6);
    assert!((plan.note_offsets[0].playback_onset_beats - 1.75).abs() < 1e-6);
}

#[test]
fn test_centered_timing_anchor_and_non_arpeggiated_bracket() {
    let mut spec = default_arpeggio_roll_spec(12);
    spec.timing_anchor = OffsetTimingAnchor::CenteredAroundBeat;
    let notes = vec![
        sample_note(301, 0, 60, 4.0, 8.0, 4.0, 1.0),
        sample_note(302, 0, 67, 2.0, 8.0, 4.0, 1.0),
    ];
    let centered = match plan_arpeggio_roll(&spec, &notes, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!((centered.note_offsets[0].onset_offset_beats - (-0.125)).abs() < 1e-6);
    assert!((centered.note_offsets[1].onset_offset_beats - 0.125).abs() < 1e-6);

    spec.direction = ArpeggioDirection::NonArpeggiated;
    let bracket = match plan_arpeggio_roll(&spec, &notes, true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(bracket.glyph, ArpeggioGlyphKind::SquareBracket);
    assert!(bracket.wavy_segments[0].is_bracket);
    assert_eq!(bracket.wavy_segments[0].cycle_count, 0);
    assert!((bracket.wavy_segments[0].bracket_hook_len_sp - spec.bracket_hook_len_sp).abs() < 1e-6);
    assert!((bracket.effective_spread_beats - 0.0).abs() < 1e-6);
    assert!((bracket.note_offsets[0].onset_offset_beats - 0.0).abs() < 1e-6);
    assert!((bracket.note_offsets[1].onset_offset_beats - 0.0).abs() < 1e-6);
}

#[test]
fn test_cross_staff_continuous_and_split_modes() {
    let mut spec = default_arpeggio_roll_spec(13);
    spec.cross_staff_mode = CrossStaffSpanMode::CrossStaffContinuous;
    let notes = vec![
        sample_note(401, 0, 72, 1.0, 15.0, 1.0, 2.0),
        sample_note(402, 1, 48, 9.0, 14.5, 1.0, 2.0),
    ];
    let continuous = match plan_arpeggio_roll(&spec, &notes, true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(continuous.wavy_segments.len(), 1);
    assert!(continuous.wavy_segments[0].arrow_at_top);
    assert!((continuous.top_y_sp - 0.5).abs() < 1e-6);
    assert!((continuous.bottom_y_sp - 9.5).abs() < 1e-6);
    assert_eq!(continuous.staff_indices.len(), 2);

    spec.cross_staff_mode = CrossStaffSpanMode::CrossStaffSplit;
    spec.direction = ArpeggioDirection::Downward;
    let split = match plan_arpeggio_roll(&spec, &notes, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(split.wavy_segments.len(), 2);
    assert!(!split.wavy_segments[0].arrow_at_bottom);
    assert!(split.wavy_segments[1].arrow_at_bottom);
}

#[test]
fn test_cross_staff_gap_and_single_staff_rejections() {
    let mut spec = default_arpeggio_roll_spec(14);
    spec.cross_staff_mode = CrossStaffSpanMode::CrossStaffContinuous;
    let gapped_notes = vec![
        sample_note(501, 0, 72, 1.0, 15.0, 1.0, 2.0),
        sample_note(502, 2, 36, 12.0, 15.0, 1.0, 2.0),
    ];
    assert!(matches!(
        plan_arpeggio_roll(&spec, &gapped_notes, false),
        Err(ArpeggioRollError::NonContinuousCrossStaffGap {
            from_staff: 0,
            to_staff: 2
        })
    ));

    spec.cross_staff_mode = CrossStaffSpanMode::SingleStaff;
    let multi_notes = vec![
        sample_note(503, 0, 72, 1.0, 15.0, 1.0, 2.0),
        sample_note(504, 1, 48, 8.0, 15.0, 1.0, 2.0),
    ];
    assert!(matches!(
        plan_arpeggio_roll(&spec, &multi_notes, false),
        Err(ArpeggioRollError::SingleStaffModeWithMultipleStaves { staff_count: 2 })
    ));
}

#[test]
fn test_note_validation_errors() {
    let spec = default_arpeggio_roll_spec(15);
    assert!(matches!(
        plan_arpeggio_roll(&spec, &[], false),
        Err(ArpeggioRollError::EmptyNoteList)
    ));

    let dup = vec![
        sample_note(601, 0, 60, 4.0, 10.0, 1.0, 1.0),
        sample_note(601, 0, 64, 3.0, 10.0, 1.0, 1.0),
    ];
    assert!(matches!(
        plan_arpeggio_roll(&spec, &dup, false),
        Err(ArpeggioRollError::DuplicateNoteId { note_id: 601 })
    ));

    let bad_pitch = vec![sample_note(602, 0, 128, 4.0, 10.0, 1.0, 1.0)];
    assert!(matches!(
        plan_arpeggio_roll(&spec, &bad_pitch, false),
        Err(ArpeggioRollError::PitchOutOfRange {
            note_id: 602,
            midi_pitch: 128
        })
    ));

    let beat_mismatch = vec![
        sample_note(603, 0, 60, 4.0, 10.0, 1.0, 1.0),
        sample_note(604, 0, 64, 3.0, 10.0, 1.5, 1.0),
    ];
    assert!(matches!(
        plan_arpeggio_roll(&spec, &beat_mismatch, false),
        Err(ArpeggioRollError::BeatMismatch { note_id: 604, .. })
    ));
}

#[test]
fn test_batch_planning_and_error_display_chinese() {
    let s1 = default_arpeggio_roll_spec(20);
    let mut s2 = default_arpeggio_roll_spec(21);
    s2.cross_staff_mode = CrossStaffSpanMode::CrossStaffContinuous;

    let batch = match plan_arpeggio_batch(&[
        (
            s1.clone(),
            vec![
                sample_note(701, 0, 60, 4.0, 10.0, 1.0, 1.0),
                sample_note(702, 0, 64, 3.0, 10.0, 1.0, 1.0),
            ],
            false,
        ),
        (
            s2,
            vec![
                sample_note(703, 0, 72, 1.0, 14.0, 2.0, 1.0),
                sample_note(704, 1, 48, 8.0, 14.0, 2.0, 1.0),
            ],
            true,
        ),
    ]) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(batch.plans.len(), 2);
    assert_eq!(batch.roll_count_by_staff.get(&0), Some(&2));
    assert_eq!(batch.roll_count_by_staff.get(&1), Some(&1));

    let overlap = plan_arpeggio_batch(&[
        (
            s1.clone(),
            vec![sample_note(801, 0, 60, 4.0, 10.0, 1.0, 1.0)],
            false,
        ),
        (
            default_arpeggio_roll_spec(22),
            vec![sample_note(801, 0, 60, 4.0, 10.0, 1.0, 1.0)],
            false,
        ),
    ]);
    assert!(matches!(
        overlap,
        Err(ArpeggioRollError::OverlappingNoteMembership {
            note_id: 801,
            first_roll_id: 20,
            second_roll_id: 22
        })
    ));

    let err_msg = ArpeggioRollError::EmptyNoteList.to_string();
    assert!(err_msg.contains("不能为空"));
    assert!(!err_msg.is_empty());
}
