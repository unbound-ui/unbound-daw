use super::*;

#[test]
fn parse_major_and_minor_slash_chords() {
    let c_maj = parse_chord_symbol("Cmaj7/E").ok();
    assert!(c_maj.is_some());
    if let Some(chord) = c_maj {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.bass_pc, 4);
        assert_eq!(chord.quality, ChordQuality::Major7);
        assert!(pitch_class_in_chord(&chord, 60));
        assert!(pitch_class_in_chord(&chord, 64));
        assert!(pitch_class_in_chord(&chord, 67));
        assert!(pitch_class_in_chord(&chord, 71));
        assert!(!pitch_class_in_chord(&chord, 61));
        assert_eq!(format_pitch_class(chord.root_pc), "C");
        assert_eq!(format_pitch_class(chord.bass_pc), "E");
    }

    let dm7 = parse_chord_symbol("Dm7").ok();
    assert!(dm7.is_some());
    if let Some(chord) = dm7 {
        assert_eq!(chord.root_pc, 2);
        assert_eq!(chord.bass_pc, 2);
        assert_eq!(chord.quality, ChordQuality::Minor7);
    }
}

#[test]
fn parse_rejects_invalid_symbols_with_chinese_errors() {
    assert_eq!(
        parse_chord_symbol("   "),
        Err(ChordVoicingSpecError::EmptySymbol)
    );
    assert!(parse_chord_symbol("H7").is_err());
    assert!(parse_chord_symbol("Cxyz").is_err());
    assert!(parse_chord_symbol("C/").is_err());
    assert!(parse_chord_symbol("C/Z").is_err());
    let err = ChordVoicingSpecError::EmptySymbol.to_string();
    assert!(err.contains("不能为空"));
}

#[test]
fn build_and_invert_voicing_invariants() {
    let parsed = parse_chord_symbol("Cmaj7").ok();
    assert!(parsed.is_some());
    if let Some(sym) = parsed {
        let root_pos = build_voicing(&sym, 3, 0, VoicingLayout::Close).ok();
        assert!(root_pos.is_some());
        if let Some(v) = root_pos {
            assert_eq!(v.notes, vec![48, 52, 55, 59]);
            assert_eq!(v.bass_note, 48);
            assert_eq!(v.top_note, 59);
            assert_eq!(v.span_semitones, 11);
        }

        let first_inv = build_voicing(&sym, 3, 1, VoicingLayout::Close).ok();
        assert!(first_inv.is_some());
        if let Some(v) = first_inv {
            assert_eq!(v.notes, vec![52, 55, 59, 60]);
            assert_eq!(v.bass_note, 52);
        }

        let drop2 = build_voicing(&sym, 4, 0, VoicingLayout::Drop2).ok();
        assert!(drop2.is_some());
        if let Some(v) = drop2 {
            assert_eq!(v.notes, vec![55, 60, 64, 71]);
            assert!(validate_voicing(&v).is_ok());
        }
    }
}

#[test]
fn invert_voicing_checks_bounds() {
    let err = invert_voicing(&[60, 64], 0);
    assert!(matches!(
        err,
        Err(ChordVoicingSpecError::InvalidVoicingSize { .. })
    ));
    let err_inv = invert_voicing(&[60, 64, 67], 9);
    assert!(matches!(
        err_inv,
        Err(ChordVoicingSpecError::InversionOutOfRange { .. })
    ));
}

#[test]
fn evaluate_voice_leading_detects_smooth_and_leap() {
    let c = parse_chord_symbol("Cmaj7").ok();
    let f = parse_chord_symbol("Fmaj7").ok();
    let limits = default_voice_leading_limits();
    assert!(c.is_some() && f.is_some());
    if let (Some(cs), Some(fs)) = (c, f) {
        let vc = build_voicing(&cs, 3, 0, VoicingLayout::Close).ok();
        let vf_far = build_voicing(&fs, 5, 0, VoicingLayout::Close).ok();
        assert!(vc.is_some() && vf_far.is_some());
        if let (Some(v1), Some(v2)) = (vc, vf_far) {
            let report = evaluate_voice_leading(&v1, &v2, &limits).ok();
            assert!(report.is_some());
            if let Some(r) = report {
                assert!(!r.smooth);
                assert!(r.bass_span_semitones > limits.max_bass_span_semitones);
            }
            let best = find_smoothest_inversion(&v1, &fs, 3, VoicingLayout::Close, &limits).ok();
            assert!(best.is_some());
            if let Some((_, best_report)) = best {
                assert!(best_report.bass_span_semitones <= limits.max_bass_span_semitones);
                assert!(best_report.common_tone_count >= 1);
            }
        }
    }
}

#[test]
fn validate_progression_and_lookup_segment() {
    let limits = default_voice_leading_limits();
    let c_sym = parse_chord_symbol("Cmaj7").ok();
    let g_sym = parse_chord_symbol("G7").ok();
    assert!(c_sym.is_some() && g_sym.is_some());
    if let (Some(cs), Some(gs)) = (c_sym, g_sym) {
        let vc = build_voicing(&cs, 3, 0, VoicingLayout::Close).ok();
        let vg = build_voicing(&gs, 2, 1, VoicingLayout::Close).ok();
        assert!(vc.is_some() && vg.is_some());
        if let (Some(v1), Some(v2)) = (vc, vg) {
            let segments = vec![
                ChordTrackSegmentSpec {
                    segment_id: 1,
                    start_tick: 0,
                    end_tick: chord_track_ppq() * 4,
                    symbol: cs,
                    voicing: v1,
                },
                ChordTrackSegmentSpec {
                    segment_id: 2,
                    start_tick: chord_track_ppq() * 4,
                    end_tick: chord_track_ppq() * 8,
                    symbol: gs,
                    voicing: v2,
                },
            ];
            let summary = validate_chord_track_segments(&segments, &limits).ok();
            assert!(summary.is_some());
            if let Some(s) = summary {
                assert_eq!(s.segment_count, 2);
                assert_eq!(s.transition_count, 1);
                assert_eq!(s.root_pitch_classes.len(), 2);
                assert_eq!(s.quality_histogram.get("maj7"), Some(&1));
                assert_eq!(s.quality_histogram.get("7"), Some(&1));
            }
            assert_eq!(
                lookup_segment_at_tick(&segments, 0).map(|s| s.segment_id),
                Some(1)
            );
            assert_eq!(
                lookup_segment_at_tick(&segments, chord_track_ppq() * 4).map(|s| s.segment_id),
                Some(2)
            );
            assert!(lookup_segment_at_tick(&segments, chord_track_ppq() * 8).is_none());
            assert_eq!(default_max_bass_span(), 12);
        }
    }
}
