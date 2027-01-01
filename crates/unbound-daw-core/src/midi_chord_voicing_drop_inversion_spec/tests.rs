use super::{
    ChordQuality, ChordSpec, ChordVoicing, ChordVoicingError, DropVoicingKind, PitchClassMask,
    checksum_voicing_sequence, fnv1a_64, solve_voice_leading, solve_voice_leading_in_range,
    sort_voicings_deterministically,
};

#[test]
fn chord_quality_masks_and_labels() {
    let all = ChordQuality::all();
    assert_eq!(all.len(), 11);
    for quality in all {
        let spec = ChordSpec::from_quality(0, quality);
        assert!(spec.is_ok());
        if let Ok(s) = spec {
            assert_eq!(s.pitch_class_mask().bits(), quality.pitch_class_mask());
            assert_eq!(s.quality(), Some(quality));
            assert!(!quality.label().is_empty());
        }
    }
}

#[test]
fn custom_intervals_and_mask_validation() {
    let custom = ChordSpec::from_custom_intervals(2, &[0, 4, 7, 14]);
    assert!(custom.is_ok());
    if let Ok(spec) = custom {
        assert_eq!(spec.intervals(), &[0, 2, 4, 7]);
        assert_eq!(spec.pitch_class_mask().count(), 4);
    }

    assert_eq!(
        ChordSpec::from_custom_intervals(0, &[]),
        Err(ChordVoicingError::EmptyIntervalSet)
    );
    assert_eq!(
        ChordSpec::from_custom_intervals(0, &[0, 12]),
        Err(ChordVoicingError::DuplicateIntervalPitchClass { pitch_class: 0 })
    );
    assert_eq!(
        PitchClassMask::from_raw(0),
        Err(ChordVoicingError::InvalidPitchClassMask { mask: 0 })
    );
    assert_eq!(
        PitchClassMask::from_raw(0x1001),
        Err(ChordVoicingError::InvalidPitchClassMask { mask: 0x1001 })
    );
    assert_eq!(
        ChordSpec::from_quality(12, ChordQuality::Major),
        Err(ChordVoicingError::InvalidPitchClass { pitch_class: 12 })
    );
}

#[test]
fn root_and_arbitrary_inversions() {
    let spec = match ChordSpec::from_quality(0, ChordQuality::Maj7) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let root = match spec.build_root_voicing(60) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(root.notes(), &[60, 64, 67, 71]);
    assert_eq!(root.inversion_order(), 0);

    let inv1 = match root.apply_inversion_checked(1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(inv1.notes(), &[64, 67, 71, 72]);
    assert_eq!(inv1.inversion_order(), 1);

    let inv2 = match root.apply_inversion_checked(2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(inv2.notes(), &[67, 71, 72, 76]);
    assert_eq!(inv2.inversion_order(), 2);

    let inv3 = match root.apply_inversion_checked(3) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(inv3.notes(), &[71, 72, 76, 79]);
    assert_eq!(inv3.inversion_order(), 3);

    assert_eq!(
        root.apply_inversion_checked(4),
        Err(ChordVoicingError::InvalidInversionOrder {
            order: 4,
            note_count: 4
        })
    );

    let wrapped = match root.apply_inversion(4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(wrapped.notes(), &[72, 76, 79, 83]);
    assert_eq!(wrapped.inversion_order(), 0);
}

#[test]
fn slash_bass_and_midi_range_guards() {
    let spec = match ChordSpec::from_quality(0, ChordQuality::Major) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let slash_spec = match spec.with_slash_bass(55) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let voicing = match slash_spec.build_root_voicing(60) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(voicing.notes()[0], 55);
    assert_eq!(voicing.slash_bass(), Some(55));
    assert_eq!(voicing.notes(), &[55, 60, 64, 67]);

    assert_eq!(
        ChordSpec::from_quality(0, ChordQuality::Major).and_then(|s| s.with_slash_bass(128)),
        Err(ChordVoicingError::SlashBassOutOfRange { note: 128 })
    );
    assert_eq!(
        ChordVoicing::new(vec![128], 0, DropVoicingKind::Close, None),
        Err(ChordVoicingError::MidiPitchOutOfRange { note: 128 })
    );
    assert_eq!(
        ChordSpec::from_quality(0, ChordQuality::Maj7).and_then(|s| s.build_root_voicing(120)),
        Err(ChordVoicingError::MidiPitchOutOfRange { note: 131 })
    );
}

#[test]
fn drop_voicing_transforms_exact_pitches() {
    let c_maj7 = match ChordVoicing::new(vec![60, 64, 67, 71], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let drop2 = match c_maj7.apply_drop(DropVoicingKind::Drop2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(drop2.notes(), &[55, 60, 64, 71]);
    assert_eq!(drop2.drop_kind(), DropVoicingKind::Drop2);

    let drop3 = match c_maj7.apply_drop(DropVoicingKind::Drop3) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(drop3.notes(), &[52, 60, 67, 71]);
    assert_eq!(drop3.drop_kind(), DropVoicingKind::Drop3);

    let drop24 = match c_maj7.apply_drop(DropVoicingKind::Drop2And4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(drop24.notes(), &[48, 55, 64, 71]);
    assert_eq!(drop24.drop_kind(), DropVoicingKind::Drop2And4);

    let spread = match c_maj7.apply_drop(DropVoicingKind::OpenSpread) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(spread.notes(), &[60, 67, 76, 83]);
    assert_eq!(spread.drop_kind(), DropVoicingKind::OpenSpread);

    let closed_again = match drop2.apply_drop(DropVoicingKind::Close) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(closed_again.notes(), &[55, 60, 64, 71]);

    let triad = match ChordVoicing::new(vec![60, 64, 67], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        triad.apply_drop(DropVoicingKind::Drop3),
        Err(ChordVoicingError::VoicingTooFewNotes {
            required: 4,
            actual: 3
        })
    );

    let low_chord = match ChordVoicing::new(vec![4, 8, 11, 15], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        low_chord.apply_drop(DropVoicingKind::Drop2),
        Err(ChordVoicingError::MidiPitchOutOfRange { note: -1 })
    );
}

#[test]
fn voice_leading_minimal_movement_and_range_solver() {
    let c_major = match ChordVoicing::new(vec![60, 64, 67], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let f_major_inv2 = match ChordVoicing::new(vec![60, 65, 69], 2, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let result = match solve_voice_leading(&c_major, &f_major_inv2) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(result.total_distance, 3);
    assert_eq!(result.max_leap, 2);
    assert_eq!(result.warning_count(), 0);

    let f_spec = match ChordSpec::from_quality(5, ChordQuality::Major) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (best_v, best_r) = match solve_voice_leading_in_range(&c_major, &f_spec, 55, 76) {
        Ok(pair) => pair,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(best_v.notes(), &[60, 65, 69]);
    assert_eq!(best_r.total_distance, 3);
    assert_eq!(best_r.max_leap, 2);

    assert_eq!(
        solve_voice_leading_in_range(&c_major, &f_spec, 70, 60),
        Err(ChordVoicingError::InvalidRange { low: 70, high: 60 })
    );
}

#[test]
fn parallel_fifths_and_octaves_detection() {
    let from = match ChordVoicing::new(vec![48, 55, 60], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let to = match ChordVoicing::new(vec![50, 57, 62], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let result = match solve_voice_leading(&from, &to) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(result.parallel_fifths, 1);
    assert_eq!(result.parallel_octaves, 1);
    assert_eq!(result.warning_count(), 2);
}

#[test]
fn deterministic_sorting_and_fnv1a_checksum() {
    let v1 = match ChordVoicing::new(vec![64, 67, 72], 1, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let v2 = match ChordVoicing::new(vec![60, 64, 67], 0, DropVoicingKind::Close, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut seq_a = vec![v1.clone(), v2.clone()];
    let mut seq_b = vec![v2, v1];
    sort_voicings_deterministically(&mut seq_a);
    sort_voicings_deterministically(&mut seq_b);
    assert_eq!(seq_a, seq_b);
    assert_eq!(
        checksum_voicing_sequence(&seq_a),
        checksum_voicing_sequence(&seq_b)
    );
    assert_eq!(fnv1a_64(b"midigroove-w64"), fnv1a_64(b"midigroove-w64"));
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        ChordVoicingError::EmptyIntervalSet,
        ChordVoicingError::InvalidPitchClassMask { mask: 0x1000 },
        ChordVoicingError::InvalidPitchClass { pitch_class: 12 },
        ChordVoicingError::MidiPitchOutOfRange { note: 130 },
        ChordVoicingError::VoicingTooFewNotes {
            required: 4,
            actual: 3,
        },
        ChordVoicingError::EmptyVoicing,
        ChordVoicingError::MismatchedVoiceCount {
            from_count: 3,
            to_count: 4,
        },
        ChordVoicingError::InvalidInversionOrder {
            order: 4,
            note_count: 4,
        },
        ChordVoicingError::SlashBassOutOfRange { note: 128 },
        ChordVoicingError::DuplicateIntervalPitchClass { pitch_class: 0 },
        ChordVoicingError::InvalidRange { low: 72, high: 60 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
