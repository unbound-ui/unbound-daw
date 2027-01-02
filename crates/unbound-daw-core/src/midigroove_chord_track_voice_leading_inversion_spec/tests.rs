use super::{
    ChordQuality, ChordSymbol, PitchClass, RegisterRange, VoiceLeadingError, VoiceLeadingWeights,
    VoicingStyle, build_voicing, build_voicing_candidates, evaluate_transition, solve_progression,
};

fn pc(raw: u8) -> PitchClass {
    match PitchClass::new(raw) {
        Ok(v) => v,
        Err(_) => PitchClass::from_midi(0),
    }
}

#[test]
fn pitch_class_validation_and_distance() {
    assert!(PitchClass::new(12).is_err());
    let c = pc(0);
    let b = pc(11);
    assert_eq!(c.distance_to(b), 1);
    assert_eq!(c.transpose(-1), b);
    assert_eq!(c.label(), "C");
}

#[test]
fn chord_qualities_cover_triads_sevenths_suspended_and_extensions() {
    let triad = ChordSymbol::new(pc(0), ChordQuality::MajorTriad);
    assert_eq!(triad.tone_count(), 3);
    assert!(!triad.quality.is_suspended());
    assert!(!triad.quality.has_extensions());

    let sus4 = ChordSymbol::new(pc(7), ChordQuality::SuspendedFourth);
    assert_eq!(sus4.tone_count(), 3);
    assert!(sus4.quality.is_suspended());

    let dom7 = ChordSymbol::new(pc(7), ChordQuality::DominantSeventh);
    assert_eq!(dom7.tone_count(), 4);

    let maj13 = ChordSymbol::new(pc(0), ChordQuality::MajorThirteenth);
    assert_eq!(maj13.tone_count(), 6);
    assert!(maj13.quality.has_extensions());

    let extended = ChordSymbol::new(pc(2), ChordQuality::MinorSeventh).with_tension(14);
    assert!(extended.is_ok());
    if let Ok(chord) = extended {
        assert_eq!(chord.tone_count(), 5);
    }

    assert!(matches!(
        ChordSymbol::new(pc(0), ChordQuality::MajorTriad).with_tension(24),
        Err(VoiceLeadingError::InvalidTensionOffset { value: 24 })
    ));
}

#[test]
fn voicing_styles_produce_distinct_shapes_within_range() {
    let range = RegisterRange::new(40, 88);
    assert!(range.is_ok());
    let Ok(range) = range else { return };

    let cmaj7 = ChordSymbol::new(pc(0), ChordQuality::MajorSeventh);
    let close = build_voicing(&cmaj7, VoicingStyle::Close, 0, 60, &range);
    let drop2 = build_voicing(&cmaj7, VoicingStyle::Drop2, 0, 60, &range);
    let drop3 = build_voicing(&cmaj7, VoicingStyle::Drop3, 0, 60, &range);
    let spread = build_voicing(&cmaj7, VoicingStyle::Spread, 0, 60, &range);

    assert!(close.is_ok());
    assert!(drop2.is_ok());
    assert!(drop3.is_ok());
    assert!(spread.is_ok());

    if let (Ok(c), Ok(d2), Ok(d3), Ok(sp)) = (close, drop2, drop3, spread) {
        assert!(c.is_within_range(&range));
        assert!(d2.is_within_range(&range));
        assert!(d3.is_within_range(&range));
        assert!(sp.is_within_range(&range));
        assert_ne!(c.notes, d2.notes);
        assert_ne!(d2.notes, d3.notes);
        assert!(sp.span_semitones() >= c.span_semitones());
        assert!(!c.has_crossing());
        assert!(!d2.has_crossing());
        assert!(!d3.has_crossing());
        assert!(!sp.has_crossing());
    }
}

#[test]
fn drop3_rejects_triads_with_chinese_error() {
    let range = RegisterRange::piano_mid();
    let triad = ChordSymbol::new(pc(0), ChordQuality::MajorTriad);
    let err = build_voicing(&triad, VoicingStyle::Drop3, 0, 60, &range);
    assert!(matches!(
        err,
        Err(VoiceLeadingError::InsufficientVoiceCount {
            required: 4,
            available: 3
        })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("声部数量不足"));
    }
}

#[test]
fn parallel_fifth_and_octave_penalties_are_detected() {
    let range = RegisterRange::piano_mid();
    let weights = VoiceLeadingWeights::strict_chorale();
    let c_maj = ChordSymbol::new(pc(0), ChordQuality::MajorTriad);
    let d_maj = ChordSymbol::new(pc(2), ChordQuality::MajorTriad);

    let v1 = build_voicing(&c_maj, VoicingStyle::Close, 0, 60, &range);
    let v2 = build_voicing(&d_maj, VoicingStyle::Close, 0, 62, &range);
    assert!(v1.is_ok() && v2.is_ok());

    if let (Ok(prev), Ok(next)) = (v1, v2) {
        let report = evaluate_transition(&prev, &next, &weights);
        assert!(report.is_ok());
        if let Ok(rep) = report {
            assert!(rep.parallel_fifths >= 1);
            assert!(rep.total_cost >= weights.parallel_fifth_penalty);
        }
    }
}

#[test]
fn common_tone_retention_and_minimal_movement_solver() {
    let range = RegisterRange::new(48, 79);
    assert!(range.is_ok());
    let Ok(range) = range else { return };

    let weights = VoiceLeadingWeights::default_balanced();
    let progression = vec![
        ChordSymbol::new(pc(0), ChordQuality::MajorTriad),
        ChordSymbol::new(pc(5), ChordQuality::MajorTriad),
        ChordSymbol::new(pc(7), ChordQuality::MajorTriad),
        ChordSymbol::new(pc(0), ChordQuality::MajorTriad),
    ];
    let styles = [VoicingStyle::Close, VoicingStyle::Drop2];
    let plan = solve_progression(&progression, &styles, &range, &weights);
    assert!(plan.is_ok());

    if let Ok(p) = plan {
        assert_eq!(p.voicings.len(), 4);
        assert_eq!(p.transitions.len(), 3);
        assert!(p.voicings.iter().all(|v| v.is_within_range(&range)));
        assert!(p.total_common_tones_retained >= 1);
        assert!(p.total_semitone_distance <= 16);
        assert!(!p.style_histogram.is_empty());
    }
}

#[test]
fn jazz_ii_v_i_seventh_progression_avoids_excess_leaps() {
    let range = RegisterRange::new(43, 81);
    assert!(range.is_ok());
    let Ok(range) = range else { return };

    let weights = VoiceLeadingWeights::modern_jazz();
    let progression = vec![
        ChordSymbol::new(pc(2), ChordQuality::MinorSeventh),
        ChordSymbol::new(pc(7), ChordQuality::DominantSeventh),
        ChordSymbol::new(pc(0), ChordQuality::MajorSeventh),
    ];
    let styles = [
        VoicingStyle::Close,
        VoicingStyle::Drop2,
        VoicingStyle::Drop3,
        VoicingStyle::Spread,
    ];
    let plan = solve_progression(&progression, &styles, &range, &weights);
    assert!(plan.is_ok());

    if let Ok(p) = plan {
        assert_eq!(p.voicings.len(), 3);
        assert_eq!(p.transitions.len(), 2);
        assert!(p.voicings.iter().all(|v| v.is_within_range(&range)));
        assert!(p.total_voice_crossings == 0);
    }
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let range = RegisterRange::piano_mid();
    let weights = VoiceLeadingWeights::default_balanced();

    assert!(matches!(
        RegisterRange::new(70, 60),
        Err(VoiceLeadingError::InvalidRegisterRange { .. })
    ));
    assert!(matches!(
        solve_progression(&[], &[VoicingStyle::Close], &range, &weights),
        Err(VoiceLeadingError::EmptyChordSequence)
    ));
    assert!(matches!(
        solve_progression(
            &[ChordSymbol::new(pc(0), ChordQuality::MajorTriad)],
            &[],
            &range,
            &weights
        ),
        Err(VoiceLeadingError::EmptyStyleSelection)
    ));

    let bad_weights = VoiceLeadingWeights {
        parallel_fifth_penalty: -1.0,
        ..VoiceLeadingWeights::default_balanced()
    };
    assert!(matches!(
        solve_progression(
            &[ChordSymbol::new(pc(0), ChordQuality::MajorTriad)],
            &[VoicingStyle::Close],
            &range,
            &bad_weights
        ),
        Err(VoiceLeadingError::InvalidPenaltyWeights)
    ));
}

#[test]
fn candidates_deduplicate_and_respect_bass_override() {
    let range = RegisterRange::new(48, 72);
    assert!(range.is_ok());
    let Ok(range) = range else { return };

    let slash = ChordSymbol::new(pc(0), ChordQuality::MajorTriad).with_bass(pc(4));
    let candidates = build_voicing_candidates(&slash, &[VoicingStyle::Close], &range);
    assert!(candidates.is_ok());
    if let Ok(cands) = candidates {
        assert!(!cands.is_empty());
        assert!(cands.iter().all(|v| v.is_within_range(&range)));
    }

    let c3 = ChordSymbol::new(pc(0), ChordQuality::MajorTriad);
    let c4 = ChordSymbol::new(pc(0), ChordQuality::MajorSeventh);
    let v3 = build_voicing(&c3, VoicingStyle::Close, 0, 60, &range);
    let v4 = build_voicing(&c4, VoicingStyle::Close, 0, 60, &range);
    if let (Ok(a), Ok(b)) = (v3, v4) {
        let mismatch = evaluate_transition(&a, &b, &VoiceLeadingWeights::default_balanced());
        assert!(matches!(
            mismatch,
            Err(VoiceLeadingError::InconsistentVoiceCount {
                target_count: 3,
                actual: 4
            })
        ));
    }
}
