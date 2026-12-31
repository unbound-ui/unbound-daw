use super::{
    MotionType, PitchRange, VoiceLeadingConfig, VoiceLeadingSpecError, VoiceViolationKind,
    build_movement_cost_matrix, clamp_chord_to_range, clamp_pitch_to_range, classify_motion,
    detect_voice_leading_violations, recommend_chord_inversions, solve_min_cost_assignment,
    validate_chord, validate_pitch, validate_pitch_classes,
};

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        VoiceLeadingSpecError::EmptyChord,
        VoiceLeadingSpecError::TooManyVoices,
        VoiceLeadingSpecError::PitchOutOfRange,
        VoiceLeadingSpecError::PitchClassOutOfRange,
        VoiceLeadingSpecError::DuplicatePitchClass,
        VoiceLeadingSpecError::InvalidPitchRange,
        VoiceLeadingSpecError::RangeTooNarrow,
        VoiceLeadingSpecError::VoiceCountMismatch,
        VoiceLeadingSpecError::InvalidConfig,
        VoiceLeadingSpecError::UnsatisfiableVoicing,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}

#[test]
fn validates_pitches_ranges_and_pitch_classes() {
    assert_eq!(validate_pitch(0), Ok(0));
    assert_eq!(validate_pitch(127), Ok(127));
    assert_eq!(
        validate_pitch(128),
        Err(VoiceLeadingSpecError::PitchOutOfRange)
    );
    assert_eq!(validate_chord(&[]), Err(VoiceLeadingSpecError::EmptyChord));
    assert_eq!(
        validate_chord(&[60, 62, 64, 65, 67, 69, 71, 72, 74]),
        Err(VoiceLeadingSpecError::TooManyVoices)
    );
    assert_eq!(
        PitchRange::new(72, 60),
        Err(VoiceLeadingSpecError::InvalidPitchRange)
    );
    assert_eq!(
        validate_pitch_classes(&[0, 4, 12]),
        Err(VoiceLeadingSpecError::PitchClassOutOfRange)
    );
    assert_eq!(
        validate_pitch_classes(&[0, 4, 0]),
        Err(VoiceLeadingSpecError::DuplicatePitchClass)
    );
}

#[test]
fn clamps_pitches_preserving_pitch_class_when_possible() {
    let range = match PitchRange::new(48, 72) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(Ok(PitchRange { min: 48, max: 72 }), Err(err));
            return;
        }
    };
    assert_eq!(clamp_pitch_to_range(60, range), Ok(60));
    assert_eq!(clamp_pitch_to_range(36, range), Ok(48));
    assert_eq!(clamp_pitch_to_range(84, range), Ok(72));
    assert_eq!(clamp_pitch_to_range(79, range), Ok(67));
    assert_eq!(
        clamp_chord_to_range(&[36, 40, 43], range),
        Ok(vec![48, 52, 55])
    );

    let narrow = match PitchRange::new(60, 61) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(Ok(PitchRange { min: 60, max: 61 }), Err(err));
            return;
        }
    };
    assert_eq!(clamp_pitch_to_range(65, narrow), Ok(61));
    assert_eq!(clamp_pitch_to_range(55, narrow), Ok(60));
}

#[test]
fn builds_cost_matrix_and_solves_minimum_assignment() {
    let config = VoiceLeadingConfig::default();
    let matrix = match build_movement_cost_matrix(&[60, 64, 67], &[64, 67, 60], &config) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(matrix.rows, 3);
    assert_eq!(matrix.cols, 3);
    assert_eq!(matrix.cells[0][2], 0);
    assert_eq!(matrix.cells[1][0], 0);
    assert_eq!(matrix.cells[2][1], 0);

    let (indices, cost) = match solve_min_cost_assignment(&matrix) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(indices, vec![2, 0, 1]);
    assert_eq!(cost, 0);
}

#[test]
fn detects_voice_crossing_and_parallel_fifths_octaves() {
    assert_eq!(classify_motion(60, 67, 62, 69), Ok(MotionType::Parallel));
    assert_eq!(classify_motion(60, 67, 62, 65), Ok(MotionType::Contrary));
    assert_eq!(classify_motion(60, 67, 60, 69), Ok(MotionType::Oblique));
    assert_eq!(classify_motion(60, 67, 60, 67), Ok(MotionType::Static));

    let parallel_fifth = match detect_voice_leading_violations(&[48, 55], &[50, 57], None) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(parallel_fifth.len(), 1);
    assert_eq!(parallel_fifth[0].kind, VoiceViolationKind::ParallelFifth);

    let parallel_octave = match detect_voice_leading_violations(&[48, 60], &[50, 62], None) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(parallel_octave.len(), 1);
    assert_eq!(parallel_octave[0].kind, VoiceViolationKind::ParallelOctave);

    let crossing = match detect_voice_leading_violations(&[60, 64], &[65, 62], None) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(
        crossing
            .iter()
            .any(|v| v.kind == VoiceViolationKind::VoiceCrossing)
    );

    let range = match PitchRange::new(50, 70) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let out_of_range = match detect_voice_leading_violations(&[55, 62], &[48, 64], Some(range)) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(
        out_of_range
            .iter()
            .any(|v| v.kind == VoiceViolationKind::OutOfRange)
    );
}

#[test]
fn recommends_deterministic_smooth_inversion_for_c_to_f_major() {
    let range = match PitchRange::new(52, 76) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let config = VoiceLeadingConfig::default();
    let first = match recommend_chord_inversions(&[60, 64, 67], &[5, 9, 0], range, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let second = match recommend_chord_inversions(&[60, 64, 67], &[5, 9, 0], range, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(first, second);
    assert_eq!(first.best.pitches, vec![60, 65, 69]);
    assert_eq!(first.best.bass_pitch_class, 0);
    assert_eq!(first.best.assignment.target_pitches, vec![60, 65, 69]);
    assert_eq!(first.best.assignment.semitone_deltas, vec![0, 1, 2]);
    assert!(first.best.violations.is_empty());
    assert!(!first.alternatives.is_empty());
}

#[test]
fn rejects_invalid_config_and_mismatched_voices() {
    let range = match PitchRange::new(48, 72) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bad_config = VoiceLeadingConfig::default();
    bad_config.movement_weight = 0;
    assert_eq!(
        recommend_chord_inversions(&[60, 64, 67], &[0, 4, 7], range, &bad_config),
        Err(VoiceLeadingSpecError::InvalidConfig)
    );

    let config = VoiceLeadingConfig::default();
    assert_eq!(
        recommend_chord_inversions(&[60, 64, 67], &[0, 4], range, &config),
        Err(VoiceLeadingSpecError::VoiceCountMismatch)
    );

    let tiny = match PitchRange::new(60, 61) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        recommend_chord_inversions(&[60, 64, 67], &[0, 4, 7], tiny, &config),
        Err(VoiceLeadingSpecError::RangeTooNarrow)
    );
}
