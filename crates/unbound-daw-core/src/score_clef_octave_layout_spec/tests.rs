use super::*;

#[test]
fn clef_specs_match_standard_music_theory_positions() {
    let treble = ClefKind::Treble.spec();
    assert_eq!(treble.anchor_line, 2);
    assert_eq!(treble.anchor_diatonic_step, 32);
    assert_eq!(treble.middle_line_diatonic_step, 34);
    assert_eq!(treble.code, "G2");

    let bass = ClefKind::Bass.spec();
    assert_eq!(bass.anchor_line, 4);
    assert_eq!(bass.anchor_diatonic_step, 24);
    assert_eq!(bass.middle_line_diatonic_step, 22);
    assert_eq!(bass.code, "F4");

    let alto = ClefKind::Alto.spec();
    assert_eq!(alto.anchor_line, 3);
    assert_eq!(alto.middle_line_diatonic_step, 28);

    let tenor = ClefKind::Tenor.spec();
    assert_eq!(tenor.anchor_line, 4);
    assert_eq!(tenor.middle_line_diatonic_step, 26);

    let soprano = ClefKind::Soprano.spec();
    assert_eq!(soprano.anchor_line, 1);
    assert_eq!(soprano.middle_line_diatonic_step, 32);

    let mezzo = ClefKind::MezzoSoprano.spec();
    assert_eq!(mezzo.anchor_line, 2);
    assert_eq!(mezzo.middle_line_diatonic_step, 30);

    let baritone = ClefKind::BaritoneC.spec();
    assert_eq!(baritone.anchor_line, 5);
    assert_eq!(baritone.middle_line_diatonic_step, 24);
}

#[test]
fn all_twelve_clefs_have_valid_widths_and_chinese_labels() {
    let all = ClefKind::all();
    assert_eq!(all.len(), 12);
    for clef in all {
        let spec = clef.spec();
        assert!(spec.glyph_width_sp > 0.0);
        assert!(spec.right_padding_sp > 0.0);
        assert!(!spec.display_label_zh.is_empty());
        assert!(spec.default_min_midi < spec.default_max_midi);
    }
}

#[test]
fn midi_to_diatonic_pitch_respects_spelling_preference() {
    let c4 = match midi_to_diatonic_pitch(60, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(c4.octave, 4);
    assert_eq!(c4.letter_index, 0);
    assert_eq!(c4.diatonic_step, 28);
    assert_eq!(c4.alter, 0);

    let c_sharp = match midi_to_diatonic_pitch(61, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(c_sharp.letter_index, 0);
    assert_eq!(c_sharp.alter, 1);

    let d_flat = match midi_to_diatonic_pitch(61, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(d_flat.letter_index, 1);
    assert_eq!(d_flat.alter, -1);

    assert_eq!(
        midi_to_diatonic_pitch(128, false),
        Err(ClefOctaveLayoutError::InvalidMidiPitch(128))
    );
}

#[test]
fn resolve_note_layout_calculates_staff_position_and_ledger_lines() {
    let c4_treble = match resolve_note_layout(60, ClefKind::Treble, OttavaKind::Loco, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(c4_treble.staff_position, -6);
    assert_eq!(c4_treble.ledger_lines_below, 1);
    assert_eq!(c4_treble.ledger_lines_above, 0);
    assert!(c4_treble.recommended_stem_up);
    assert!((c4_treble.y_offset_sp - 3.0).abs() < 1e-9);

    let a5_treble = match resolve_note_layout(81, ClefKind::Treble, OttavaKind::Loco, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(a5_treble.staff_position, 6);
    assert_eq!(a5_treble.ledger_lines_above, 1);
    assert!(!a5_treble.recommended_stem_up);

    let a5_8va = match resolve_note_layout(81, ClefKind::Treble, OttavaKind::OttavaAlta, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(a5_8va.staff_position, -1);
    assert_eq!(a5_8va.ledger_lines_above, 0);
    assert_eq!(a5_8va.ledger_lines_below, 0);

    let c4_alto = match resolve_note_layout(60, ClefKind::Alto, OttavaKind::Loco, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(c4_alto.staff_position, 0);
    assert_eq!(c4_alto.ledger_lines_above, 0);
    assert_eq!(c4_alto.ledger_lines_below, 0);

    let d3_bass = match resolve_note_layout(50, ClefKind::Bass, OttavaKind::Loco, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(d3_bass.staff_position, 0);

    let perc = match resolve_note_layout(36, ClefKind::Percussion, OttavaKind::Loco, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(perc.staff_position, 0);
    assert_eq!(perc.accidental_alter, 0);
}

#[test]
fn ottava_kinds_have_symmetric_shifts_and_placements() {
    assert_eq!(OttavaKind::Loco.semitone_shift(), 0);
    assert_eq!(OttavaKind::OttavaAlta.semitone_shift(), 12);
    assert_eq!(OttavaKind::OttavaAlta.written_diatonic_shift(), -7);
    assert_eq!(OttavaKind::OttavaAlta.placement(), OttavaPlacement::Above);
    assert_eq!(OttavaKind::OttavaBassa.semitone_shift(), -12);
    assert_eq!(OttavaKind::OttavaBassa.written_diatonic_shift(), 7);
    assert_eq!(OttavaKind::OttavaBassa.placement(), OttavaPlacement::Below);
    assert_eq!(OttavaKind::QuindicesimaAlta.semitone_shift(), 24);
    assert_eq!(OttavaKind::QuindicesimaAlta.written_diatonic_shift(), -14);
    assert_eq!(OttavaKind::QuindicesimaBassa.semitone_shift(), -24);
    assert_eq!(OttavaKind::QuindicesimaBassa.written_diatonic_shift(), 14);
    for kind in OttavaKind::all() {
        assert!(!kind.label().is_empty());
        assert!(!kind.display_label_zh().is_empty());
    }
}

#[test]
fn timeline_resolves_clef_switches_and_rejects_invalid_events() {
    let mut tl = ClefOctaveTimeline::new();
    tl.set_default_clef(0, ClefKind::Bass);

    let change = ClefChangeEvent {
        staff_index: 0,
        position: ScorePosition::new(4, 0),
        clef: ClefKind::Tenor,
        is_courtesy: false,
        is_mid_measure: false,
    };
    assert!(tl.add_clef_change(change).is_ok());

    let dup = ClefChangeEvent {
        staff_index: 0,
        position: ScorePosition::new(4, 0),
        clef: ClefKind::Treble,
        is_courtesy: false,
        is_mid_measure: true,
    };
    assert!(matches!(
        tl.add_clef_change(dup),
        Err(ClefOctaveLayoutError::DuplicateClefChange { .. })
    ));

    let earlier = ClefChangeEvent {
        staff_index: 0,
        position: ScorePosition::new(2, 0),
        clef: ClefKind::Treble,
        is_courtesy: false,
        is_mid_measure: true,
    };
    assert!(matches!(
        tl.add_clef_change(earlier),
        Err(ClefOctaveLayoutError::UnsortedClefChanges { .. })
    ));

    assert_eq!(
        tl.active_clef(0, ScorePosition::new(3, 480)),
        ClefKind::Bass
    );
    assert_eq!(tl.active_clef(0, ScorePosition::new(4, 0)), ClefKind::Tenor);

    let invalid_span = OttavaSpan {
        staff_index: 0,
        start: ScorePosition::new(5, 0),
        end: ScorePosition::new(5, 0),
        kind: OttavaKind::OttavaAlta,
    };
    assert!(matches!(
        tl.add_ottava_span(invalid_span),
        Err(ClefOctaveLayoutError::InvalidOttavaSpan { .. })
    ));

    let valid_span = OttavaSpan {
        staff_index: 0,
        start: ScorePosition::new(4, 0),
        end: ScorePosition::new(6, 0),
        kind: OttavaKind::OttavaAlta,
    };
    assert!(tl.add_ottava_span(valid_span).is_ok());

    let overlap_span = OttavaSpan {
        staff_index: 0,
        start: ScorePosition::new(5, 0),
        end: ScorePosition::new(7, 0),
        kind: OttavaKind::OttavaBassa,
    };
    assert!(matches!(
        tl.add_ottava_span(overlap_span),
        Err(ClefOctaveLayoutError::OverlappingOttavaSpan { .. })
    ));

    assert_eq!(
        tl.active_ottava(0, ScorePosition::new(4, 240)),
        OttavaKind::OttavaAlta
    );
    assert_eq!(
        tl.active_ottava(0, ScorePosition::new(6, 0)),
        OttavaKind::Loco
    );

    let resolved = match resolve_note_in_timeline(&tl, 0, ScorePosition::new(4, 0), 72, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(resolved.active_clef, ClefKind::Tenor);
    assert_eq!(resolved.active_ottava, OttavaKind::OttavaAlta);
    assert_eq!(tl.clef_changes_for_staff(0).len(), 1);
    assert_eq!(tl.ottava_spans_for_staff(0).len(), 1);
}

#[test]
fn clef_change_layout_widths_scale_for_mid_measure_and_courtesy() {
    let normal = ClefChangeEvent {
        staff_index: 0,
        position: ScorePosition::new(1, 0),
        clef: ClefKind::Treble,
        is_courtesy: false,
        is_mid_measure: false,
    };
    let mid = ClefChangeEvent {
        is_mid_measure: true,
        ..normal
    };
    let courtesy = ClefChangeEvent {
        is_courtesy: true,
        ..normal
    };
    assert!((normal.layout_width_sp() - 3.8).abs() < 1e-9);
    assert!((mid.layout_width_sp() - 3.8 * 0.66).abs() < 1e-9);
    assert!((courtesy.layout_width_sp() - 3.8 * 0.66).abs() < 1e-9);
}

#[test]
fn recommend_clef_or_ottava_picks_sensible_notation() {
    let policy = ClefRecommendationPolicy::default();

    let high_flute = [84, 86, 88, 89, 91, 93];
    let rec_high = match recommend_clef_or_ottava(&high_flute, ClefKind::Treble, &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(rec_high.clef, ClefKind::Treble);
    assert_eq!(rec_high.ottava, OttavaKind::OttavaAlta);
    assert!(rec_high.summary_zh.contains("高八度记号"));

    let bass_line = [40, 43, 45, 47, 48, 52];
    let no_ottava_policy = ClefRecommendationPolicy {
        allow_ottava: false,
        ..ClefRecommendationPolicy::default()
    };
    let rec_low = match recommend_clef_or_ottava(&bass_line, ClefKind::Treble, &no_ottava_policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(rec_low.clef, ClefKind::Bass);
    assert_eq!(rec_low.ottava, OttavaKind::Loco);

    assert_eq!(
        recommend_clef_or_ottava(&[], ClefKind::Treble, &policy),
        Err(ClefOctaveLayoutError::EmptyMidiNotes)
    );

    let empty_policy = ClefRecommendationPolicy {
        candidate_clefs: Vec::new(),
        ..ClefRecommendationPolicy::default()
    };
    assert_eq!(
        recommend_clef_or_ottava(&[60], ClefKind::Treble, &empty_policy),
        Err(ClefOctaveLayoutError::EmptyCandidateClefs)
    );
}

#[test]
fn layout_and_split_ottava_brackets_avoid_collision() {
    let loco = match layout_ottava_bracket(0, OttavaKind::Loco, 10.0, 20.0, -2.0) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert!(loco.is_none());

    let above = match layout_ottava_bracket(0, OttavaKind::OttavaAlta, 10.0, 40.0, -4.5) {
        Ok(Some(b)) => b,
        Ok(None) => {
            assert!(false);
            return;
        }
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(above.label, "8va");
    assert!(above.hook_direction_down);
    assert!((above.y_offset_sp - (-5.75)).abs() < 1e-9);

    let (first, second) = match split_ottava_for_system_break(above, 24.0, 26.0) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert!(first.has_leading_label);
    assert!(!first.has_trailing_hook);
    assert!((first.end_x_sp - 24.0).abs() < 1e-9);
    assert!(second.has_leading_label);
    assert!(second.has_trailing_hook);
    assert!((second.start_x_sp - 26.0).abs() < 1e-9);

    let below = match layout_ottava_bracket(0, OttavaKind::OttavaBassa, 5.0, 15.0, 4.0) {
        Ok(Some(b)) => b,
        Ok(None) => {
            assert!(false);
            return;
        }
        Err(err) => {
            assert!(err.to_string().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(below.label, "8vb");
    assert!(!below.hook_direction_down);
    assert!((below.y_offset_sp - 5.25).abs() < 1e-9);
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        ClefOctaveLayoutError::InvalidMidiPitch(200),
        ClefOctaveLayoutError::InvalidOttavaSpan {
            staff_index: 0,
            start_measure: 2,
            start_tick: 0,
            end_measure: 1,
            end_tick: 0,
        },
        ClefOctaveLayoutError::OverlappingOttavaSpan {
            staff_index: 0,
            measure: 3,
            tick: 240,
        },
        ClefOctaveLayoutError::DuplicateClefChange {
            staff_index: 1,
            measure: 4,
            tick: 0,
        },
        ClefOctaveLayoutError::UnsortedClefChanges { staff_index: 1 },
        ClefOctaveLayoutError::EmptyMidiNotes,
        ClefOctaveLayoutError::EmptyCandidateClefs,
        ClefOctaveLayoutError::InvalidLayoutCoordinate("x_sp"),
        ClefOctaveLayoutError::InvalidSystemBreakRange,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
