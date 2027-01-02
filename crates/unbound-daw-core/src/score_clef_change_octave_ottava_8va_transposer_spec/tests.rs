use super::{
    ClefChangeEvent, ClefOttavaSpecError, ClefOttavaTimelineSpec, DiatonicStep, MappingDirection,
    OttavaKind, OttavaSegmentPhase, OttavaSpan, OverlapPolicy, ScoreClefType, ScoreNoteQuery,
    SuggestionAction, WrittenPitch,
};
use std::collections::BTreeSet;

fn make_clef(
    id: u64,
    staff: u8,
    tick: u64,
    clef: ScoreClefType,
    cancel_ottava: bool,
) -> ClefChangeEvent {
    ClefChangeEvent {
        id,
        staff_index: staff,
        tick,
        clef,
        is_courtesy: false,
        scale_percent: if tick == 0 { 100 } else { 75 },
        show_before_barline: tick > 0,
        cancel_active_ottava: cancel_ottava,
    }
}

fn make_ottava(
    id: u64,
    staff: u8,
    voice: Option<u8>,
    kind: OttavaKind,
    start_tick: u64,
    end_tick: u64,
    priority: u16,
) -> OttavaSpan {
    OttavaSpan {
        id,
        staff_index: staff,
        voice_index: voice,
        kind,
        start_tick,
        end_tick,
        show_loco_at_end: true,
        priority,
        label_override: None,
    }
}

#[test]
fn test_clef_staff_positions_and_ledger_lines() {
    let c4 = WrittenPitch {
        step: DiatonicStep::C,
        octave: 4,
        alter_semitones: 0,
    };
    let e4 = WrittenPitch {
        step: DiatonicStep::E,
        octave: 4,
        alter_semitones: 0,
    };
    let f3 = WrittenPitch {
        step: DiatonicStep::F,
        octave: 3,
        alter_semitones: 0,
    };
    let a5 = WrittenPitch {
        step: DiatonicStep::A,
        octave: 5,
        alter_semitones: 0,
    };

    assert_eq!(ScoreClefType::Treble.staff_line_position(e4), 0);
    assert_eq!(ScoreClefType::Treble.staff_line_position(c4), -2);
    assert_eq!(ScoreClefType::Treble.ledger_line_count(c4), 1);
    assert_eq!(ScoreClefType::Treble.ledger_line_count(a5), 1);

    assert_eq!(ScoreClefType::Bass.staff_line_position(f3), 6);
    assert_eq!(ScoreClefType::Bass.staff_line_position(c4), 10);
    assert_eq!(ScoreClefType::Bass.ledger_line_count(c4), 1);

    assert_eq!(ScoreClefType::Alto.staff_line_position(c4), 4);
    assert_eq!(ScoreClefType::Alto.ledger_line_count(c4), 0);
    assert_eq!(ScoreClefType::Tenor.staff_line_position(c4), 6);
}

#[test]
fn test_written_and_sounding_roundtrip_with_8va_and_15ma() {
    let mut spec = ClefOttavaTimelineSpec::default();
    assert_eq!(
        spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        spec.insert_ottava_span(make_ottava(
            10,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            960,
            1920,
            1
        )),
        Ok(())
    );
    assert_eq!(
        spec.insert_ottava_span(make_ottava(
            11,
            0,
            None,
            OttavaKind::QuindicesimaAlta15ma,
            1920,
            2880,
            1
        )),
        Ok(())
    );

    let c5 = WrittenPitch {
        step: DiatonicStep::C,
        octave: 5,
        alter_semitones: 0,
    };

    let normal = match spec.map_written_to_sounding(1, 0, None, 0, c5, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(normal.sounding_midi, 72);
    assert_eq!(normal.total_octave_shift, 0);

    let under_8va = match spec.map_written_to_sounding(2, 0, None, 960, c5, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(under_8va.sounding_midi, 84);
    assert_eq!(under_8va.sounding_pitch.octave, 6);
    assert_eq!(under_8va.total_octave_shift, 1);

    let back_to_written =
        match spec.map_sounding_to_written(2, 0, None, 960, under_8va.sounding_pitch, false) {
            Ok(v) => v,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
    assert_eq!(back_to_written.written_pitch, c5);

    let under_15ma = match spec.map_written_to_sounding(3, 0, None, 1920, c5, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(under_15ma.sounding_midi, 96);
    assert_eq!(under_15ma.sounding_pitch.octave, 7);
    assert_eq!(under_15ma.total_octave_shift, 2);

    let after_end = match spec.map_written_to_sounding(4, 0, None, 2880, c5, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(after_end.sounding_midi, 72);
    assert!(after_end.applied_ottava_kinds.is_empty());
}

#[test]
fn test_mid_measure_clef_change_cancels_active_ottava() {
    let mut spec = ClefOttavaTimelineSpec::default();
    assert_eq!(
        spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        spec.insert_ottava_span(make_ottava(
            20,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            0,
            3840,
            1
        )),
        Ok(())
    );
    assert_eq!(
        spec.insert_clef_change(make_clef(2, 0, 1920, ScoreClefType::Bass, true)),
        Ok(())
    );

    let c4 = WrittenPitch {
        step: DiatonicStep::C,
        octave: 4,
        alter_semitones: 0,
    };

    let before = match spec.map_written_to_sounding(1, 0, None, 960, c4, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(before.active_clef, ScoreClefType::Treble);
    assert_eq!(before.sounding_midi, 72);

    let after = match spec.map_written_to_sounding(2, 0, None, 1920, c4, false) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(after.active_clef, ScoreClefType::Bass);
    assert_eq!(after.total_octave_shift, 0);
    assert_eq!(after.sounding_midi, 60);
    assert_eq!(after.written_staff_position, 10);

    let audit = match spec.validate_timeline() {
        Ok(report) => report,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(audit.cancelled_ottava_count, 1);
    assert_eq!(audit.clef_change_count, 2);
}

#[test]
fn test_instrument_transpose_and_clef_octave_combine() {
    let mut spec = ClefOttavaTimelineSpec::default();
    assert_eq!(spec.set_instrument_transpose(0, -2), Ok(()));
    assert_eq!(
        spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble8vb, false)),
        Ok(())
    );
    let c4 = WrittenPitch {
        step: DiatonicStep::C,
        octave: 4,
        alter_semitones: 0,
    };
    let mapped = match spec.map_written_to_sounding(1, 0, None, 0, c4, true) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(mapped.written_midi, 60);
    assert_eq!(mapped.sounding_midi, 46);
    assert_eq!(mapped.total_octave_shift, -1);
    assert_eq!(mapped.instrument_transpose_semitones, -2);
    assert_eq!(mapped.sounding_pitch.step, DiatonicStep::B);
    assert_eq!(mapped.sounding_pitch.alter_semitones, -1);
}

#[test]
fn test_overlap_policies_reject_priority_and_stack() {
    let mut reject_spec = ClefOttavaTimelineSpec::new(OverlapPolicy::RejectOverlap);
    assert_eq!(
        reject_spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        reject_spec.insert_ottava_span(make_ottava(
            1,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            0,
            1920,
            1
        )),
        Ok(())
    );
    let err = reject_spec.insert_ottava_span(make_ottava(
        2,
        0,
        None,
        OttavaKind::OttavaBassa8vb,
        960,
        2880,
        2,
    ));
    assert!(matches!(
        err,
        Err(ClefOttavaSpecError::OverlappingOttavaSpan {
            staff_index: 0,
            existing_id: 1,
            new_id: 2
        })
    ));

    let mut prio_spec = ClefOttavaTimelineSpec::new(OverlapPolicy::HighestPriorityWins);
    assert_eq!(
        prio_spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        prio_spec.insert_ottava_span(make_ottava(
            1,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            0,
            1920,
            1
        )),
        Ok(())
    );
    assert_eq!(
        prio_spec.insert_ottava_span(make_ottava(
            2,
            0,
            None,
            OttavaKind::QuindicesimaAlta15ma,
            960,
            1920,
            10
        )),
        Ok(())
    );
    let (_, _, shift_prio, _) = match prio_spec.effective_octave_shift_at(0, None, 1000) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(shift_prio, 2);

    let mut stack_spec = ClefOttavaTimelineSpec::new(OverlapPolicy::StackAdditive);
    assert_eq!(
        stack_spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        stack_spec.insert_ottava_span(make_ottava(
            1,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            0,
            1920,
            1
        )),
        Ok(())
    );
    assert_eq!(
        stack_spec.insert_ottava_span(make_ottava(
            2,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            960,
            1920,
            2
        )),
        Ok(())
    );
    let (_, _, shift_stack, _) = match stack_spec.effective_octave_shift_at(0, None, 1000) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(shift_stack, 2);
}

#[test]
fn test_system_break_continuations_split_cleanly() {
    let mut spec = ClefOttavaTimelineSpec::default();
    assert_eq!(
        spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Treble, false)),
        Ok(())
    );
    assert_eq!(
        spec.insert_ottava_span(make_ottava(
            99,
            0,
            None,
            OttavaKind::OttavaAlta8va,
            480,
            3840,
            1
        )),
        Ok(())
    );
    let mut breaks = BTreeSet::new();
    breaks.insert(1920);
    breaks.insert(2880);
    let segs = spec.compute_system_break_continuations(0, &breaks);
    assert_eq!(segs.len(), 3);
    assert_eq!(segs[0].phase, OttavaSegmentPhase::Start);
    assert_eq!(segs[0].segment_start_tick, 480);
    assert_eq!(segs[0].segment_end_tick, 1920);
    assert!(!segs[0].show_bracket_hook_end);
    assert_eq!(segs[1].phase, OttavaSegmentPhase::Continue);
    assert_eq!(segs[1].segment_start_tick, 1920);
    assert_eq!(segs[1].segment_end_tick, 2880);
    assert_eq!(segs[2].phase, OttavaSegmentPhase::End);
    assert_eq!(segs[2].segment_start_tick, 2880);
    assert_eq!(segs[2].segment_end_tick, 3840);
    assert!(segs[2].show_bracket_hook_end);
}

#[test]
fn test_batch_map_and_ledger_suggestions_and_chinese_errors() {
    let mut spec = ClefOttavaTimelineSpec::default();
    assert_eq!(
        spec.insert_clef_change(make_clef(1, 0, 0, ScoreClefType::Bass, false)),
        Ok(())
    );
    let high_c5 = WrittenPitch {
        step: DiatonicStep::C,
        octave: 5,
        alter_semitones: 0,
    };
    let notes = vec![
        (0, None, high_c5),
        (480, None, high_c5),
        (960, None, high_c5),
    ];
    let suggestions = match spec.suggest_clef_or_ottava(0, &notes, 2) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(suggestions.len(), 1);
    assert_eq!(
        suggestions[0].action,
        SuggestionAction::SwitchClef(ScoreClefType::Treble)
    );
    assert!(suggestions[0].reason.contains("高音谱号"));

    let batch = match spec.batch_map_notes(&[ScoreNoteQuery {
        note_id: 7,
        staff_index: 0,
        voice_index: None,
        tick: 0,
        pitch: high_c5,
        direction: MappingDirection::WrittenToSounding,
        prefer_flats: false,
    }]) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(batch.len(), 1);
    assert_eq!(batch[0].sounding_midi, 72);

    let err_msg = ClefOttavaSpecError::InvalidOttavaRange {
        span_id: 5,
        start_tick: 1000,
        end_tick: 500,
    }
    .to_string();
    assert!(err_msg.contains("八度记号"));
    assert_eq!(spec.deterministic_digest(), spec.deterministic_digest());
}
