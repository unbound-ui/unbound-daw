use super::*;

#[test]
fn triad_and_seventh_inversion_enumeration() {
    let c_major = ChordSpec::new(0, ChordQuality::MajorTriad).ok();
    assert!(c_major.is_some());
    let Some(c_major) = c_major else { return };
    let triad_invs = c_major.enumerate_inversions(4).ok();
    assert!(triad_invs.is_some());
    let Some(triad_invs) = triad_invs else { return };
    assert_eq!(triad_invs.len(), 3);
    assert_eq!(triad_invs[0].inversion, Inversion::Root);
    assert_eq!(triad_invs[0].pitches, vec![48, 52, 55]);
    assert_eq!(triad_invs[1].inversion, Inversion::First);
    assert_eq!(triad_invs[1].pitches, vec![52, 55, 60]);
    assert_eq!(triad_invs[2].inversion, Inversion::Second);
    assert_eq!(triad_invs[2].pitches, vec![55, 60, 64]);

    let g7 = ChordSpec::new(7, ChordQuality::DominantSeventh).ok();
    assert!(g7.is_some());
    let Some(g7) = g7 else { return };
    let seventh_invs = g7.enumerate_inversions(4).ok();
    assert!(seventh_invs.is_some());
    let Some(seventh_invs) = seventh_invs else {
        return;
    };
    assert_eq!(seventh_invs.len(), 4);
    assert_eq!(seventh_invs[0].bass_pc, 7);
    assert_eq!(seventh_invs[1].bass_pc, 11);
    assert_eq!(seventh_invs[2].bass_pc, 2);
    assert_eq!(seventh_invs[3].bass_pc, 5);
}

#[test]
fn invalid_inversion_and_pitch_errors_are_chinese() {
    let c_major = ChordSpec::new(0, ChordQuality::MajorTriad);
    assert!(c_major.is_ok());
    if let Ok(chord) = c_major {
        let err = chord.build_inversion_voicing(Inversion::Third, 4);
        assert!(matches!(
            err,
            Err(ChordVoiceError::UnsupportedInversion {
                inversion: 3,
                max: 2
            })
        ));
        if let Err(e) = err {
            let msg = e.to_string();
            assert!(msg.contains("不支持的转位阶数"));
        }
    }
    let bad_pitch = PitchRange::new(90, 48);
    assert!(matches!(
        bad_pitch,
        Err(ChordVoiceError::InvalidPitchRange { min: 90, max: 48 })
    ));
    if let Err(e) = bad_pitch {
        assert!(e.message_zh().contains("音域上下界非法"));
    }
    let bad_pc = ChordSpec::new(12, ChordQuality::MinorTriad);
    assert!(matches!(
        bad_pc,
        Err(ChordVoiceError::InvalidPitchClass(12))
    ));
}

#[test]
fn pitch_range_clamping_and_folding() {
    let range = PitchRange::new(48, 72);
    assert!(range.is_ok());
    let Ok(range) = range else { return };
    assert_eq!(range.clamp_pitch(30), 48);
    assert_eq!(range.clamp_pitch(60), 60);
    assert_eq!(range.clamp_pitch(95), 72);
    assert_eq!(range.fold_pitch(36), 48);
    assert_eq!(range.fold_pitch(84), 72);
    let clamped = range.clamp_voicing(&[36, 60, 88]);
    assert_eq!(clamped, Ok(vec![48, 60, 72]));
}

#[test]
fn parallel_fifth_and_octave_detection() {
    let fifths = detect_parallel_fifths_octaves(&[48, 55], &[50, 57]);
    assert!(fifths.is_ok());
    if let Ok(list) = fifths {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].kind, ParallelViolationKind::ParallelFifth);
        assert_eq!(list[0].kind.label_zh(), "平行五度");
    }

    let octaves = detect_parallel_fifths_octaves(&[48, 60], &[50, 62]);
    assert!(octaves.is_ok());
    if let Ok(list) = octaves {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].kind, ParallelViolationKind::ParallelOctave);
        assert_eq!(list[0].kind.label_zh(), "平行八度");
    }

    let contrary = detect_parallel_fifths_octaves(&[48, 55], &[50, 50]);
    assert_eq!(contrary, Ok(vec![]));
}

#[test]
fn smooth_voice_leading_solver_prefers_minimal_motion() {
    let policy = VoiceLeadingPolicy::default_balanced();
    let f_major = ChordSpec::new(5, ChordQuality::MajorTriad);
    let Ok(f_major) = f_major else { return };
    let eval = solve_smooth_voice_leading(&[60, 64, 67], &f_major, &policy);
    assert!(eval.is_ok());
    let Ok(eval) = eval else { return };
    assert!(eval.total_distance <= 4);
    assert!(eval.common_tones >= 1);
    assert!(eval.score > 50.0);
    for &p in &eval.next_voicing {
        assert!(policy.range.contains(p));
    }
    let eval_repeat = solve_smooth_voice_leading(&[60, 64, 67], &f_major, &policy);
    assert!(eval_repeat.is_ok());
    if let Ok(repeat) = eval_repeat {
        assert_eq!(eval.digest, repeat.digest);
        assert_eq!(eval.next_voicing, repeat.next_voicing);
    }
}

#[test]
fn solve_progression_keeps_voices_in_range_and_deterministic() {
    let policy = VoiceLeadingPolicy::default_balanced();
    let c = ChordSpec::new(0, ChordQuality::MajorTriad);
    let a = ChordSpec::new(9, ChordQuality::MinorTriad);
    let f = ChordSpec::new(5, ChordQuality::MajorTriad);
    let g = ChordSpec::new(7, ChordQuality::MajorTriad);
    let (Ok(c), Ok(a), Ok(f), Ok(g)) = (c, a, f, g) else {
        return;
    };
    let prog = [c, a, f, g, c];
    let solved = solve_progression(&prog, Inversion::Root, &policy);
    assert!(solved.is_ok());
    let Ok(steps) = solved else { return };
    assert_eq!(steps.len(), 4);
    for step in &steps {
        for &p in &step.next_voicing {
            assert!(policy.range.contains(p));
        }
        assert!(step.score >= 0.0 && step.score <= 100.0);
    }
}

#[test]
fn mismatched_voice_count_and_empty_progression_rejected() {
    let policy = VoiceLeadingPolicy::default_balanced();
    let g7 = ChordSpec::new(7, ChordQuality::DominantSeventh);
    if let Ok(g7) = g7 {
        let err = solve_smooth_voice_leading(&[60, 64, 67], &g7, &policy);
        assert!(matches!(
            err,
            Err(ChordVoiceError::VoiceCountMismatch {
                prev_len: 3,
                next_len: 4
            })
        ));
    }
    let empty_err = solve_progression(&[], Inversion::Root, &policy);
    assert!(matches!(empty_err, Err(ChordVoiceError::EmptyProgression)));
    if let Err(e) = empty_err {
        assert_eq!(e.message_zh(), "和弦进行列表不能为空");
    }
}

#[test]
fn all_qualities_labels_and_range_enumeration() {
    let qualities = [
        ChordQuality::MajorTriad,
        ChordQuality::MinorTriad,
        ChordQuality::DiminishedTriad,
        ChordQuality::AugmentedTriad,
        ChordQuality::Sus2Triad,
        ChordQuality::Sus4Triad,
        ChordQuality::MajorSeventh,
        ChordQuality::MinorSeventh,
        ChordQuality::DominantSeventh,
        ChordQuality::HalfDiminishedSeventh,
        ChordQuality::DiminishedSeventh,
        ChordQuality::MinorMajorSeventh,
    ];
    let range = PitchRange::new(48, 72);
    let Ok(range) = range else { return };
    for q in qualities {
        assert!(!q.label_zh().is_empty());
        let chord = ChordSpec::new(2, q);
        let Ok(chord) = chord else { return };
        let pcs = chord.pitch_classes();
        assert_eq!(pcs.len(), q.voice_count());
        let invs = chord.enumerate_inversions_in_range(range);
        let Ok(invs) = invs else { return };
        assert_eq!(invs.len(), usize::from(q.max_inversion()) + 1);
        for item in invs {
            assert!(!item.inversion.label_zh().is_empty());
            for &p in &item.pitches {
                assert!(range.contains(p));
            }
        }
    }
}
