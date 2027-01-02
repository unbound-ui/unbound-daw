use super::*;

fn sample_ii_v_i_track() -> Result<ChordTrack, ChordVoicingError> {
    let mut track = ChordTrack::new(480)?;
    track.insert_event(ChordTrackEvent::new(
        1,
        0,
        960,
        ChordSymbol::new(PitchClass::D, ChordQuality::Minor7),
    ))?;
    track.insert_event(ChordTrackEvent::new(
        2,
        960,
        960,
        ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7),
    ))?;
    track.insert_event(ChordTrackEvent::new(
        3,
        1920,
        1920,
        ChordSymbol::new(PitchClass::C, ChordQuality::Major7),
    ))?;
    Ok(track)
}

fn note_vec(raw: &[u8]) -> Result<Vec<MidiNote>, ChordVoicingError> {
    raw.iter().map(|&v| MidiNote::new(v)).collect()
}

#[test]
fn test_pitch_class_and_midi_note_basics() {
    assert_eq!(PitchClass::from_semitone(0), PitchClass::C);
    assert_eq!(PitchClass::from_semitone(-1), PitchClass::B);
    assert_eq!(PitchClass::from_semitone(14), PitchClass::D);
    assert_eq!(PitchClass::try_from_u8(11), Ok(PitchClass::B));
    assert!(PitchClass::try_from_u8(12).is_err());
    assert_eq!(PitchClass::C.interval_up_to(PitchClass::G), 7);
    assert_eq!(PitchClass::G.interval_up_to(PitchClass::C), 5);
    assert_eq!(PitchClass::E.transpose(1), PitchClass::F);
    assert_eq!(PitchClass::C.transpose(-2), PitchClass::As);
    assert_eq!(PitchClass::Cs.label_sharp(), "C#");
    assert_eq!(PitchClass::Cs.label_flat(), "Db");
    assert!(PitchClass::Fs.is_black_key());
    assert!(!PitchClass::C.is_black_key());
    assert_eq!(format!("{}", PitchClass::Gs), "G#");

    let c4 = MidiNote::from_pitch_class_octave(PitchClass::C, 4);
    assert_eq!(c4.as_ref().map(|n| n.value()), Ok(60));
    assert_eq!(c4.as_ref().map(|n| n.octave()), Ok(4));
    assert_eq!(c4.as_ref().map(|n| n.name()), Ok("C4".to_string()));
    assert_eq!(c4.as_ref().map(|n| format!("{}", n)), Ok("C4".to_string()));
    assert!(MidiNote::new(128).is_err());
    assert!(MidiNote::from_pitch_class_octave(PitchClass::C, 11).is_err());
    assert!(MidiNote::new(127).and_then(|n| n.transpose(1)).is_err());
    assert_eq!(
        MidiNote::new(125).map(|n| n.saturating_transpose(10).value()),
        Ok(127)
    );
    assert_eq!(
        MidiNote::new(60).map(|n| n.abs_distance(MidiNote(67))),
        Ok(7)
    );
    assert_eq!(
        MidiNote::new(67).map(|n| n.signed_delta_to(MidiNote(60))),
        Ok(-7)
    );
}

#[test]
fn test_note_range_validation_and_octave_clamp() {
    assert!(NoteRange::from_raw(72, 60).is_err());
    assert!(NoteRange::from_raw(60, 128).is_err());
    let range = NoteRange::from_raw(48, 72);
    assert!(range.is_ok());
    if let Ok(r) = range {
        assert!(r.validate().is_ok());
        assert_eq!(r.span(), 24);
        assert_eq!(r.center().value(), 60);
        assert!(r.contains(MidiNote(48)));
        assert!(r.contains(MidiNote(60)));
        assert!(r.contains(MidiNote(72)));
        assert!(!r.contains(MidiNote(47)));
        assert!(!r.contains(MidiNote(73)));
        assert_eq!(r.distance_outside(MidiNote(45)), 3);
        assert_eq!(r.distance_outside(MidiNote(76)), 4);
        assert_eq!(r.distance_outside(MidiNote(60)), 0);
        assert_eq!(r.clamp_by_octave(MidiNote(36)).map(MidiNote::value), Ok(48));
        assert_eq!(r.clamp_by_octave(MidiNote(85)).map(MidiNote::value), Ok(61));
    }
    let narrow = NoteRange::from_raw(61, 63);
    if let Ok(r) = narrow {
        assert!(r.clamp_by_octave(MidiNote(60)).is_err());
    }
}

#[test]
fn test_chord_symbol_qualities_and_omit_fifth() {
    let c_maj = ChordSymbol::new(PitchClass::C, ChordQuality::Major);
    assert_eq!(
        c_maj.pitch_classes(),
        vec![PitchClass::C, PitchClass::E, PitchClass::G]
    );
    assert_eq!(c_maj.display_name(), "C");
    assert_eq!(format!("{}", c_maj), "C");

    let c_dim = ChordSymbol::new(PitchClass::C, ChordQuality::Diminished).with_omit_fifth(true);
    assert_eq!(c_dim.pitch_classes(), vec![PitchClass::C, PitchClass::Ds]);
    assert_eq!(c_dim.omitted_pitch_classes(), vec![PitchClass::Fs]);

    let c_aug = ChordSymbol::new(PitchClass::C, ChordQuality::Augmented).with_omit_fifth(true);
    assert_eq!(c_aug.omitted_pitch_classes(), vec![PitchClass::Gs]);

    let c_maj7_no5 = ChordSymbol::new(PitchClass::C, ChordQuality::Major7).with_omit_fifth(true);
    assert_eq!(
        c_maj7_no5.pitch_classes(),
        vec![PitchClass::C, PitchClass::E, PitchClass::B]
    );
    assert_eq!(c_maj7_no5.omitted_pitch_classes(), vec![PitchClass::G]);
    assert!(c_maj7_no5.display_name().contains("no5"));

    let g7sus4 = ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7Sus4);
    assert!(g7sus4.quality.is_suspended());

    let c9 = ChordSymbol::new(PitchClass::C, ChordQuality::Major9);
    assert!(c9.quality.is_extended());
    assert_eq!(c9.pitch_classes().len(), 5);

    let f_slash = ChordSymbol::new(PitchClass::D, ChordQuality::Minor7).with_bass(PitchClass::F);
    assert!(f_slash.is_slash_chord());
    assert_eq!(
        f_slash.identify_inversion_from_bass(PitchClass::F),
        Inversion::First
    );
    assert!(f_slash.display_name().contains("/F"));

    let transposed = f_slash.transpose(2);
    assert_eq!(transposed.root, PitchClass::E);
    assert_eq!(transposed.bass, Some(PitchClass::G));

    let empty = ChordSymbol::new(PitchClass::C, ChordQuality::Power5)
        .with_omit_root(true)
        .with_omit_fifth(true);
    assert!(empty.validate().is_err());
}

#[test]
fn test_chord_qualities_all_variants() {
    let all = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Diminished,
        ChordQuality::Augmented,
        ChordQuality::Power5,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Major6,
        ChordQuality::Minor6,
        ChordQuality::Major7,
        ChordQuality::Minor7,
        ChordQuality::Dominant7,
        ChordQuality::HalfDiminished7,
        ChordQuality::Diminished7,
        ChordQuality::MinorMajor7,
        ChordQuality::Dominant7Sus4,
        ChordQuality::Add9,
        ChordQuality::Major9,
        ChordQuality::Minor9,
        ChordQuality::Dominant9,
        ChordQuality::Dominant7Flat9,
        ChordQuality::Dominant7Sharp9,
        ChordQuality::Major11,
        ChordQuality::Minor11,
        ChordQuality::Dominant11,
        ChordQuality::Major13,
        ChordQuality::Minor13,
        ChordQuality::Dominant13,
    ];
    for q in all {
        assert!(!q.intervals().is_empty());
        let sym = ChordSymbol::new(PitchClass::C, q);
        assert!(sym.validate().is_ok());
        assert!(!sym.display_name().is_empty());
    }
}

#[test]
fn test_inversion_validation_and_labels() {
    assert_eq!(Inversion::from_index(0), Inversion::Root);
    assert_eq!(Inversion::from_index(1), Inversion::First);
    assert_eq!(Inversion::from_index(2), Inversion::Second);
    assert_eq!(Inversion::from_index(3), Inversion::Third);
    assert_eq!(Inversion::from_index(4), Inversion::Fourth);
    assert_eq!(Inversion::from_index(5), Inversion::Custom(5));
    assert_eq!(Inversion::max_for_chord_size(3), 2);
    assert_eq!(Inversion::max_for_chord_size(4), 3);
    assert!(Inversion::Second.validate_for_chord_size(3).is_ok());
    assert!(Inversion::Third.validate_for_chord_size(3).is_err());
    assert!(Inversion::Root.validate_for_chord_size(0).is_err());
    assert_eq!(Inversion::Root.label_zh(), "原位");
    assert_eq!(Inversion::First.label_zh(), "第一转位");
    assert_eq!(Inversion::Second.label_zh(), "第二转位");
    assert_eq!(Inversion::Third.label_zh(), "第三转位");
    assert_eq!(Inversion::Fourth.label_zh(), "第四转位");
}

#[test]
fn test_chord_track_overlap_handling() {
    assert!(ChordTrack::new(0).is_err());

    let mut reject_track = ChordTrack::new(480).map(|t| t.with_trim_overlaps(false));
    if let Ok(ref mut t) = reject_track {
        assert!(t.is_empty());
        assert!(
            t.insert_event(ChordTrackEvent::new(
                1,
                0,
                960,
                ChordSymbol::new(PitchClass::C, ChordQuality::Major)
            ))
            .is_ok()
        );
        assert!(
            t.insert_event(ChordTrackEvent::new(
                1,
                960,
                480,
                ChordSymbol::new(PitchClass::F, ChordQuality::Major)
            ))
            .is_err()
        );
        assert!(
            t.insert_event(ChordTrackEvent::new(
                2,
                480,
                960,
                ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7)
            ))
            .is_err()
        );
        assert!(
            t.insert_event(ChordTrackEvent::new(
                3,
                960,
                0,
                ChordSymbol::new(PitchClass::A, ChordQuality::Minor)
            ))
            .is_err()
        );
        assert!(
            t.insert_event(
                ChordTrackEvent::new(
                    4,
                    960,
                    480,
                    ChordSymbol::new(PitchClass::A, ChordQuality::Minor)
                )
                .with_velocity(0)
            )
            .is_err()
        );
        assert!(t.validate().is_ok());
    }

    let mut trim_track = ChordTrack::new(480);
    if let Ok(ref mut t) = trim_track {
        assert!(
            t.insert_event(ChordTrackEvent::new(
                1,
                0,
                960,
                ChordSymbol::new(PitchClass::C, ChordQuality::Major9)
            ))
            .is_ok()
        );
        assert!(
            t.insert_event(ChordTrackEvent::new(
                2,
                480,
                960,
                ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7Sus4)
                    .with_omit_fifth(true)
                    .with_bass(PitchClass::B)
            ))
            .is_ok()
        );
        assert_eq!(t.len(), 2);
        assert_eq!(t.get_event(1).map(|e| e.duration_ticks), Some(480));
        assert_eq!(t.total_duration_ticks(), 1440);
        t.transpose_all(2);
        assert_eq!(t.get_event(1).map(|e| e.symbol.root), Some(PitchClass::D));
        assert!(t.remove_event(1).is_ok());
        assert!(t.remove_event(99).is_err());
    }
}

#[test]
fn test_close_drop2_drop3_and_open_voicings() {
    let cmaj7 = ChordSymbol::new(PitchClass::C, ChordQuality::Major7);
    let close = build_close_voicing(&cmaj7, Inversion::Root, MidiNote(64));
    assert!(close.is_ok());
    if let Ok(v) = close {
        assert_eq!(v.notes.len(), 4);
        assert_eq!(v.inversion, Inversion::Root);
        assert_eq!(v.style, VoicingStyle::Close);
        let drop2 = apply_drop2(&v.notes);
        let drop3 = apply_drop3(&v.notes);
        let open = apply_open_voicing(&v.notes);
        assert!(drop2.is_ok() && drop3.is_ok() && open.is_ok());
        if let (Ok(d2), Ok(d3), Ok(op)) = (drop2, drop3, open) {
            assert!(d2[d2.len() - 1].value() - d2[0].value() >= v.span_semitones);
            assert!(d3[d3.len() - 1].value() - d3[0].value() >= v.span_semitones);
            assert!(op[op.len() - 1].value() - op[0].value() >= v.span_semitones);
        }
    }

    let c_triad = ChordSymbol::new(PitchClass::C, ChordQuality::Major);
    let close_triad = build_close_voicing(&c_triad, Inversion::First, MidiNote(60));
    if let Ok(v) = close_triad {
        assert_eq!(v.bass_pitch_class, PitchClass::E);
        assert!(apply_drop2(&v.notes).is_ok());
        assert!(apply_drop3(&v.notes).is_err());
        assert!(apply_open_voicing(&v.notes).is_ok());
    }

    let power = ChordSymbol::new(PitchClass::C, ChordQuality::Power5);
    let power_close = build_close_voicing(&power, Inversion::Root, MidiNote(60));
    if let Ok(v) = power_close {
        assert!(apply_drop2(&v.notes).is_err());
        assert!(apply_open_voicing(&v.notes).is_err());
    }
}

#[test]
fn test_build_voicing_by_style_all_variants() {
    let range = NoteRange::chord_default();
    let dm9 = ChordSymbol::new(PitchClass::D, ChordQuality::Minor9);
    for style in [
        VoicingStyle::Close,
        VoicingStyle::Drop2,
        VoicingStyle::Drop3,
        VoicingStyle::Open,
    ] {
        let res = build_voicing_by_style(
            &dm9,
            style,
            Inversion::Root,
            range,
            RegisterPolicy::OctaveShiftFit,
        );
        assert!(res.is_ok());
        if let Ok(v) = res {
            assert_eq!(v.style, style);
            assert!(v.fits_range(range));
            assert!(!v.style.label_zh().is_empty());
        }
    }
}

#[test]
fn test_parallel_fifths_octaves_and_voice_crossing_detection() {
    let c_fifth = note_vec(&[48, 55, 60]);
    let d_fifth = note_vec(&[50, 57, 62]);
    if let (Ok(prev), Ok(next)) = (c_fifth, d_fifth) {
        let issues = detect_parallel_intervals(&prev, &next);
        assert!(issues.iter().any(|x| !x.is_octave));
        assert!(issues.iter().any(|x| x.is_octave));
    }

    let crossed_prev = note_vec(&[60, 67]);
    let crossed_next = note_vec(&[70, 58]);
    if let (Ok(prev), Ok(next)) = (crossed_prev, crossed_next) {
        assert!(detect_voice_crossing(&prev, &next) > 0);
    }

    let (cm_prev, cm_next) = (note_vec(&[60, 64, 67]), note_vec(&[60, 65, 69]));
    if let (Ok(prev), Ok(next)) = (cm_prev, cm_next) {
        assert_eq!(count_common_tones(&prev, &next), 1);
    }

    assert_eq!(classify_motion(0, 2), MotionType::Oblique);
    assert_eq!(classify_motion(2, 2), MotionType::Parallel);
    assert_eq!(classify_motion(1, 3), MotionType::Similar);
    assert_eq!(classify_motion(-1, 2), MotionType::Contrary);
}

#[test]
fn test_register_policy_modes() {
    let range = NoteRange {
        min: MidiNote(48),
        max: MidiNote(72),
    };
    let low_notes = note_vec(&[36, 40, 43]);
    if let Ok(notes) = low_notes {
        assert!(apply_register_policy(&notes, range, RegisterPolicy::RejectOutOfRange).is_err());
        if let Ok(res) = apply_register_policy(&notes, range, RegisterPolicy::OctaveShiftFit) {
            assert!(res.iter().all(|&n| range.contains(n)));
        }
        if let Ok(res) = apply_register_policy(&notes, range, RegisterPolicy::StrictClamp) {
            assert!(res.iter().all(|&n| range.contains(n)));
        }
        if let Ok(res) = apply_register_policy(&notes, range, RegisterPolicy::KeepBassAnchored) {
            assert_eq!(res[0].value(), 36);
            assert!(res[1..].iter().all(|&n| range.contains(n)));
        }
    }
    assert!(apply_register_policy(&[], range, RegisterPolicy::StrictClamp).is_err());
}

#[test]
fn test_dp_solver_ii_v_i_and_presets() {
    let track = sample_ii_v_i_track();
    assert!(track.is_ok());
    if let Ok(t) = track {
        let cfg = VoiceLeadingConfig::default();
        let dp = solve_voice_leading_sequence(&t, &cfg);
        assert!(dp.is_ok());
        if let Ok(res) = dp {
            assert_eq!(res.entries.len(), 3);
            assert!(
                res.entries
                    .iter()
                    .all(|e| e.voicing.fits_range(cfg.target_range))
            );
            assert_eq!(fingerprint_result(&res), fingerprint_result(&res));
            let summary = export_voicing_summary(&res);
            assert!(summary.contains("和弦轨声部进行报告"));
            assert!(summary.contains("Dm7"));
            assert!(summary.contains("G7"));
            assert!(summary.contains("Cmaj7"));
        }

        let satb = VoiceLeadingConfig::classical_satb();
        assert!(satb.validate().is_ok());
        assert!(solve_voice_leading_sequence(&t, &satb).is_ok());

        let jazz = VoiceLeadingConfig::jazz_drop2();
        assert!(jazz.validate().is_ok());
        assert!(solve_voice_leading_sequence(&t, &jazz).is_ok());

        let strict_satb = VoiceLeadingConfig {
            strict_reject_parallels: true,
            ..satb
        };
        assert!(solve_voice_leading_sequence(&t, &strict_satb).is_ok());
    }
}

#[test]
fn test_mixed_overrides_and_error_language() {
    let mut track = ChordTrack::new(480);
    if let Ok(ref mut t) = track {
        let _ = t.insert_event(
            ChordTrackEvent::new(
                1,
                0,
                480,
                ChordSymbol::new(PitchClass::C, ChordQuality::Major),
            )
            .with_voicing_override(VoicingStyle::Close)
            .with_inversion_override(Inversion::Root),
        );
        let _ = t.insert_event(
            ChordTrackEvent::new(
                2,
                480,
                480,
                ChordSymbol::new(PitchClass::F, ChordQuality::Major9),
            )
            .with_voicing_override(VoicingStyle::Drop2)
            .with_register_override(NoteRange {
                min: MidiNote(43),
                max: MidiNote(79),
            }),
        );
        let _ = t.insert_event(ChordTrackEvent::new(
            3,
            960,
            480,
            ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7Sus4).with_omit_fifth(true),
        ));
        let res = solve_voice_leading_sequence(t, &VoiceLeadingConfig::default());
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.entries.len(), 3);
            assert!(r.average_semitone_distance >= 0.0);
        }
    }

    if let Ok(empty) = ChordTrack::new(480) {
        if let Err(e) = solve_voice_leading_sequence(&empty, &VoiceLeadingConfig::default()) {
            assert!(e.to_string().contains("和弦轨为空"));
        }
    }
    if let Err(e) = (VoiceLeadingConfig {
        candidate_octave_radius: 9,
        ..VoiceLeadingConfig::default()
    })
    .validate()
    {
        assert!(e.to_string().contains("八度半径"));
    }
    if let Err(e) = (VoiceLeadingConfig {
        max_candidates_per_chord: 0,
        ..VoiceLeadingConfig::default()
    })
    .validate()
    {
        assert!(e.to_string().contains("候选上限"));
    }
    if let Err(e) = (VoiceLeadingConfig {
        max_voice_leap_semitones: 0,
        ..VoiceLeadingConfig::default()
    })
    .validate()
    {
        assert!(e.to_string().contains("最大单声部跳跃"));
    }
}
