use super::{
    ClefTransposeContext, LocoTermination, MeasureSlice, OttavaKind, OttavaSpan, OttavaSpanEngine,
    OttavaSpanError, ScorePosition, StaffPlacement,
};

fn pos(measure: u32, tick: u32) -> ScorePosition {
    match ScorePosition::new(measure, tick) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(format!("{err}"), "");
            ScorePosition {
                measure: 1,
                tick: 0,
            }
        }
    }
}

fn slice(measure: u32, system_index: u32, ticks_per_measure: u32) -> MeasureSlice {
    match MeasureSlice::new(measure, system_index, ticks_per_measure) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(format!("{err}"), "");
            MeasureSlice {
                measure: 1,
                system_index: 0,
                ticks_per_measure: 480,
            }
        }
    }
}

#[test]
fn ottava_kind_offsets_and_placements() {
    assert_eq!(OttavaKind::OttavaAlta.semitone_offset(), 12);
    assert_eq!(OttavaKind::OttavaAlta.diatonic_step_offset(), 7);
    assert_eq!(OttavaKind::OttavaAlta.octave_shift(), 1);
    assert_eq!(OttavaKind::OttavaAlta.symbol(), "8va");
    assert_eq!(
        OttavaKind::OttavaAlta.default_placement(),
        StaffPlacement::Above
    );

    assert_eq!(OttavaKind::OttavaBassa.semitone_offset(), -12);
    assert_eq!(OttavaKind::OttavaBassa.diatonic_step_offset(), -7);
    assert_eq!(OttavaKind::OttavaBassa.octave_shift(), -1);
    assert_eq!(OttavaKind::OttavaBassa.symbol(), "8vb");
    assert_eq!(
        OttavaKind::OttavaBassa.default_placement(),
        StaffPlacement::Below
    );

    assert_eq!(OttavaKind::QuindicesimaAlta.semitone_offset(), 24);
    assert_eq!(OttavaKind::QuindicesimaAlta.diatonic_step_offset(), 14);
    assert_eq!(OttavaKind::QuindicesimaAlta.octave_shift(), 2);
    assert_eq!(OttavaKind::QuindicesimaAlta.symbol(), "15ma");
    assert!(OttavaKind::QuindicesimaAlta.is_above_staff());

    assert_eq!(OttavaKind::QuindicesimaBassa.semitone_offset(), -24);
    assert_eq!(OttavaKind::QuindicesimaBassa.diatonic_step_offset(), -14);
    assert_eq!(OttavaKind::QuindicesimaBassa.octave_shift(), -2);
    assert_eq!(OttavaKind::QuindicesimaBassa.symbol(), "15mb");
    assert!(!OttavaKind::QuindicesimaBassa.is_above_staff());
}

#[test]
fn span_validation_and_chinese_error_messages() {
    assert_eq!(
        ScorePosition::new(0, 0),
        Err(OttavaSpanError::InvalidMeasureNumber)
    );
    let err_range = OttavaSpan::new(1, 0, 0, OttavaKind::OttavaAlta, pos(2, 100), pos(2, 100));
    assert!(matches!(
        err_range,
        Err(OttavaSpanError::InvalidSpanRange { .. })
    ));
    if let Err(err) = err_range {
        assert!(err.to_string().contains("八度记号区间非法"));
    }

    let ok_span = OttavaSpan::new(10, 0, 1, OttavaKind::OttavaAlta, pos(1, 0), pos(3, 0));
    assert!(ok_span.is_ok());
    if let Ok(span) = ok_span {
        assert!(span.contains_position(pos(1, 0)));
        assert!(span.contains_position(pos(2, 479)));
        assert!(!span.contains_position(pos(3, 0)));
        assert!(span.crosses_measure_boundary());
        let measures: Vec<u32> = span.spanned_measures().into_iter().collect();
        assert_eq!(measures, vec![1, 2]);
        assert_eq!(span.display_label(false), "8va");
        assert_eq!(span.display_label(true), "(8va)");
    }
}

#[test]
fn engine_rejects_overlap_and_duplicate_id() {
    let mut engine = OttavaSpanEngine::new();
    let s1 = OttavaSpan::new(1, 0, 0, OttavaKind::OttavaAlta, pos(1, 0), pos(3, 0));
    let s1_dup = OttavaSpan::new(1, 0, 0, OttavaKind::OttavaBassa, pos(4, 0), pos(5, 0));
    let s2 = OttavaSpan::new(2, 0, 0, OttavaKind::QuindicesimaAlta, pos(2, 0), pos(4, 0));
    let s3 = OttavaSpan::new(3, 0, 1, OttavaKind::OttavaBassa, pos(2, 0), pos(4, 0));

    assert!(s1.is_ok() && s1_dup.is_ok() && s2.is_ok() && s3.is_ok());
    if let (Ok(s1), Ok(s1_dup), Ok(s2), Ok(s3)) = (s1, s1_dup, s2, s3) {
        assert_eq!(engine.insert_span(s1), Ok(()));
        assert_eq!(
            engine.insert_span(s1_dup),
            Err(OttavaSpanError::DuplicateSpanId { id: 1 })
        );
        assert!(matches!(
            engine.insert_span(s2),
            Err(OttavaSpanError::OverlappingActiveSpan {
                existing_id: 1,
                new_id: 2,
                ..
            })
        ));
        assert_eq!(engine.insert_span(s3), Ok(()));
        assert_eq!(engine.total_spans(), 2);
    }
}

#[test]
fn insert_with_cancel_truncates_previous_span() {
    let mut engine = OttavaSpanEngine::new();
    let s1 = OttavaSpan::new(1, 0, 0, OttavaKind::OttavaAlta, pos(1, 0), pos(5, 0));
    let s2 = OttavaSpan::new(
        2,
        0,
        0,
        OttavaKind::QuindicesimaAlta,
        pos(3, 120),
        pos(6, 0),
    );

    if let (Ok(s1), Ok(s2)) = (s1, s2) {
        assert_eq!(engine.insert_span(s1), Ok(()));
        let affected = engine.insert_with_cancel(s2);
        assert_eq!(affected, Ok(vec![1]));
        let updated = engine.get_span(1);
        assert!(updated.is_some());
        if let Some(u) = updated {
            assert_eq!(u.end, pos(3, 120));
            assert_eq!(u.termination, LocoTermination::CancelledByNewOttava);
            assert!(!u.show_end_hook);
        }
        let resolved_before = engine.resolve_pitch(0, 0, pos(2, 0), 60, None);
        assert!(resolved_before.is_ok());
        if let Ok(r) = resolved_before {
            assert_eq!(r.sounding_midi, 72);
            assert_eq!(r.active_span_id, Some(1));
        }
        let resolved_after = engine.resolve_pitch(0, 0, pos(3, 120), 60, None);
        assert!(resolved_after.is_ok());
        if let Ok(r) = resolved_after {
            assert_eq!(r.sounding_midi, 84);
            assert_eq!(r.active_span_id, Some(2));
        }
    }
}

#[test]
fn split_span_across_multiple_systems() {
    let mut engine = OttavaSpanEngine::new();
    let span = OttavaSpan::new(42, 1, 0, OttavaKind::OttavaBassa, pos(1, 240), pos(5, 360));
    let measures = [
        slice(1, 0, 480),
        slice(2, 0, 480),
        slice(3, 1, 480),
        slice(4, 1, 480),
        slice(5, 2, 480),
    ];

    if let Ok(mut s) = span {
        s.termination = LocoTermination::ExplicitLoco;
        assert_eq!(engine.insert_span(s), Ok(()));
        let segs = engine.split_span_into_segments(42, &measures);
        assert!(segs.is_ok());
        if let Ok(segs) = segs {
            assert_eq!(segs.len(), 3);
            assert_eq!(segs[0].system_index, 0);
            assert_eq!(segs[0].start_measure, 1);
            assert_eq!(segs[0].end_measure, 2);
            assert_eq!(segs[0].start_tick, 240);
            assert_eq!(segs[0].end_tick, 480);
            assert!(segs[0].is_first_segment);
            assert!(!segs[0].is_last_segment);
            assert_eq!(segs[0].label, "8vb");
            assert!(segs[0].draw_left_bracket);
            assert!(!segs[0].draw_end_hook);
            assert_eq!(segs[0].termination, None);

            assert_eq!(segs[1].system_index, 1);
            assert_eq!(segs[1].start_measure, 3);
            assert_eq!(segs[1].end_measure, 4);
            assert_eq!(segs[1].start_tick, 0);
            assert_eq!(segs[1].end_tick, 480);
            assert_eq!(segs[1].label, "(8vb)");
            assert!(segs[1].parenthesized_label);
            assert!(!segs[1].draw_left_bracket);
            assert!(!segs[1].draw_end_hook);

            assert_eq!(segs[2].system_index, 2);
            assert_eq!(segs[2].start_measure, 5);
            assert_eq!(segs[2].end_measure, 5);
            assert_eq!(segs[2].start_tick, 0);
            assert_eq!(segs[2].end_tick, 360);
            assert!(segs[2].is_last_segment);
            assert!(segs[2].draw_end_hook);
            assert_eq!(segs[2].termination, Some(LocoTermination::ExplicitLoco));
        }

        let sys1 = engine.collect_system_segments(1, 0, 1, &measures);
        assert!(sys1.is_ok());
        if let Ok(sys1) = sys1 {
            assert_eq!(sys1.len(), 1);
            assert_eq!(sys1[0].span_id, 42);
            assert_eq!(sys1[0].start_measure, 3);
        }
    }
}

#[test]
fn clef_transpose_and_midi_bounds() {
    let mut engine = OttavaSpanEngine::new();
    let span = OttavaSpan::new(7, 2, 0, OttavaKind::OttavaAlta, pos(1, 0), pos(2, 0));
    let clef_ctx = ClefTransposeContext::new(2, -1, -2);

    if let Ok(s) = span {
        assert_eq!(engine.insert_span(s), Ok(()));
        let resolved = engine.resolve_pitch(2, 0, pos(1, 100), 60, Some(&clef_ctx));
        assert!(resolved.is_ok());
        if let Ok(r) = resolved {
            assert_eq!(r.ottava_offset, 12);
            assert_eq!(r.clef_octave_offset, -12);
            assert_eq!(r.instrument_transpose_offset, -2);
            assert_eq!(r.sounding_midi, 58);
        }
        let roundtrip = clef_ctx.written_midi_from_sounding(58, 12);
        assert_eq!(roundtrip, Ok(60));
    }

    let high_span = OttavaSpan::new(8, 3, 0, OttavaKind::QuindicesimaAlta, pos(1, 0), pos(2, 0));
    if let Ok(s) = high_span {
        assert_eq!(engine.insert_span(s.clone()), Ok(()));
        let overflow = engine.resolve_pitch(3, 0, pos(1, 0), 115, None);
        assert!(matches!(
            overflow,
            Err(OttavaSpanError::InvalidPitchResult { .. })
        ));
        assert_eq!(s.apply_diatonic_step(35), 49);
    }
}

#[test]
fn remove_span_and_non_monotonic_measure_error() {
    let mut engine = OttavaSpanEngine::new();
    let span = OttavaSpan::new(9, 0, 0, OttavaKind::OttavaAlta, pos(1, 0), pos(3, 0));
    if let Ok(s) = span {
        assert_eq!(engine.insert_span(s), Ok(()));
        let bad_measures = [slice(2, 0, 480), slice(1, 0, 480)];
        assert!(matches!(
            engine.split_span_into_segments(9, &bad_measures),
            Err(OttavaSpanError::NonMonotonicMeasures { .. })
        ));
        let removed = engine.remove_span(9);
        assert!(removed.is_ok());
        assert_eq!(engine.total_spans(), 0);
        assert_eq!(
            engine.remove_span(9),
            Err(OttavaSpanError::SpanNotFound { id: 9 })
        );
    }
}
