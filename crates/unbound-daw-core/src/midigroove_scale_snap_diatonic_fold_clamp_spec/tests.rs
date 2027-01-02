use super::{
    MidiNoteEvent, OutOfRangePolicy, PitchBounds, PitchClass, ScaleDefinition, ScaleMode,
    ScaleSnapError, SnapAdjustmentReason, SnapDirection, SnapSpec, TieBreakPolicy,
    build_scale_pitch_set, clamp_note_into_bounds, degree_of_note, fold_note_into_bounds,
    is_note_in_scale, snap_batch, snap_note, transpose_diatonic,
};

#[test]
fn pitch_class_roundtrip_and_distances() -> Result<(), ScaleSnapError> {
    for semitone in 0..12u8 {
        let pc = PitchClass::from_semitone(semitone)?;
        assert_eq!(pc.as_semitone(), semitone);
        assert!(!pc.name_zh().is_empty());
    }
    assert!(PitchClass::from_semitone(12).is_err());
    assert!(PitchClass::from_midi(128).is_err());
    assert_eq!(PitchClass::from_midi(60)?, PitchClass::C);
    assert_eq!(PitchClass::from_midi(69)?, PitchClass::A);
    assert_eq!(PitchClass::C.transpose(-1), PitchClass::B);
    assert_eq!(PitchClass::A.transpose(3), PitchClass::C);
    assert_eq!(PitchClass::C.distance_up(PitchClass::G), 7);
    assert_eq!(PitchClass::C.distance_down(PitchClass::G), 5);
    assert_eq!(PitchClass::C.octave_fold_distance(PitchClass::G), 5);
    assert_eq!(PitchClass::C.octave_fold_distance(PitchClass::Fs), 6);
    Ok(())
}

#[test]
fn scale_mode_interval_tables_and_steps() {
    let modes = [
        (ScaleMode::IonianMajor, 7usize, 12u8),
        (ScaleMode::AeolianMinor, 7usize, 12u8),
        (ScaleMode::HarmonicMinor, 7usize, 12u8),
        (ScaleMode::MelodicMinor, 7usize, 12u8),
        (ScaleMode::Dorian, 7usize, 12u8),
        (ScaleMode::Phrygian, 7usize, 12u8),
        (ScaleMode::Lydian, 7usize, 12u8),
        (ScaleMode::Mixolydian, 7usize, 12u8),
        (ScaleMode::Locrian, 7usize, 12u8),
        (ScaleMode::MajorPentatonic, 5usize, 12u8),
        (ScaleMode::MinorPentatonic, 5usize, 12u8),
        (ScaleMode::Blues, 6usize, 12u8),
        (ScaleMode::WholeTone, 6usize, 12u8),
        (ScaleMode::Chromatic, 12usize, 12u8),
    ];
    for (mode, expected_len, expected_sum) in modes {
        assert_eq!(mode.degree_count(), expected_len);
        assert_eq!(mode.intervals()[0], 0);
        let steps = mode.step_pattern();
        assert_eq!(steps.len(), expected_len);
        let sum: u8 = steps.iter().copied().sum();
        assert_eq!(sum, expected_sum);
        assert!(!mode.name_zh().is_empty());
    }
}

#[test]
fn custom_scale_validation_rules() -> Result<(), ScaleSnapError> {
    assert_eq!(
        ScaleDefinition::from_custom(PitchClass::C, vec![]),
        Err(ScaleSnapError::EmptyCustomIntervals)
    );
    assert_eq!(
        ScaleDefinition::from_custom(PitchClass::C, vec![2, 4, 7]),
        Err(ScaleSnapError::RootIntervalMustBeZero { first: 2 })
    );
    assert_eq!(
        ScaleDefinition::from_custom(PitchClass::C, vec![0, 4, 12]),
        Err(ScaleSnapError::IntervalOutOfRange { value: 12 })
    );
    assert_eq!(
        ScaleDefinition::from_custom(PitchClass::C, vec![0, 4, 4, 7]),
        Err(ScaleSnapError::IntervalsNotStrictlyAscending {
            prev: 4,
            current: 4
        })
    );
    let custom = ScaleDefinition::from_custom(PitchClass::D, vec![0, 2, 5, 7, 9])?;
    assert_eq!(custom.degree_count(), 5);
    assert!(custom.contains_pitch_class(PitchClass::D));
    assert!(custom.contains_pitch_class(PitchClass::G));
    assert!(!custom.contains_pitch_class(PitchClass::Ds));
    Ok(())
}

#[test]
fn snap_nearest_up_down_and_tie_breakers() -> Result<(), ScaleSnapError> {
    let c_major = ScaleDefinition::from_mode(PitchClass::C, ScaleMode::IonianMajor);

    let spec_up = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        PitchBounds::full_midi(),
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;
    let r_tie_up = snap_note(61, &spec_up)?;
    assert_eq!(r_tie_up.snapped_note, 62);
    assert_eq!(r_tie_up.reason, SnapAdjustmentReason::TieBrokeUp);

    let spec_down = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferDown,
        PitchBounds::full_midi(),
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;
    let r_tie_down = snap_note(61, &spec_down)?;
    assert_eq!(r_tie_down.snapped_note, 60);
    assert_eq!(r_tie_down.reason, SnapAdjustmentReason::TieBrokeDown);

    let spec_root = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferRoot,
        PitchBounds::full_midi(),
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;
    let r_tie_root = snap_note(61, &spec_root)?;
    assert_eq!(r_tie_root.snapped_note, 60);
    assert_eq!(r_tie_root.reason, SnapAdjustmentReason::TieBrokeRoot);

    let spec_orig = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreserveOriginal,
        PitchBounds::full_midi(),
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;
    let r_tie_orig = snap_note(61, &spec_orig)?;
    assert_eq!(r_tie_orig.snapped_note, 61);
    assert_eq!(r_tie_orig.reason, SnapAdjustmentReason::TieBrokeOriginal);

    let spec_only_up = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Up,
        TieBreakPolicy::PreferUp,
        PitchBounds::full_midi(),
        OutOfRangePolicy::Clamp,
        1000,
    )?;
    assert_eq!(snap_note(63, &spec_only_up)?.snapped_note, 64);

    let spec_only_down = SnapSpec::new(
        c_major,
        SnapDirection::Down,
        TieBreakPolicy::PreferDown,
        PitchBounds::full_midi(),
        OutOfRangePolicy::Clamp,
        1000,
    )?;
    assert_eq!(snap_note(63, &spec_only_down)?.snapped_note, 62);
    Ok(())
}

#[test]
fn octave_fold_clamp_and_reject_policies() -> Result<(), ScaleSnapError> {
    let bounds = PitchBounds::new(48, 72)?;
    assert_eq!(fold_note_into_bounds(36, bounds)?, (48, 1));
    assert_eq!(fold_note_into_bounds(84, bounds)?, (72, -1));
    assert_eq!(fold_note_into_bounds(60, bounds)?, (60, 0));
    assert_eq!(clamp_note_into_bounds(30, bounds)?, 48);
    assert_eq!(clamp_note_into_bounds(95, bounds)?, 72);

    let a_minor = ScaleDefinition::from_mode(PitchClass::A, ScaleMode::AeolianMinor);
    let fold_spec = SnapSpec::new(
        a_minor.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        bounds,
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;
    let r_fold = snap_note(33, &fold_spec)?;
    assert_eq!(r_fold.snapped_note, 57);
    assert!(r_fold.folded);
    assert_eq!(r_fold.octave_shift, 2);
    assert!(r_fold.in_scale_after);

    let clamp_spec = SnapSpec::new(
        a_minor.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        bounds,
        OutOfRangePolicy::Clamp,
        1000,
    )?;
    let r_clamp = snap_note(30, &clamp_spec)?;
    assert_eq!(r_clamp.snapped_note, 48);
    assert!(r_clamp.clamped);

    let reject_spec = SnapSpec::new(
        a_minor,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        bounds,
        OutOfRangePolicy::Reject,
        1000,
    )?;
    assert_eq!(
        snap_note(30, &reject_spec),
        Err(ScaleSnapError::NoteOutOfBounds {
            note: 30,
            min_note: 48,
            max_note: 72
        })
    );
    Ok(())
}

#[test]
fn strength_blend_and_diatonic_transpose() -> Result<(), ScaleSnapError> {
    let c_major = ScaleDefinition::from_mode(PitchClass::C, ScaleMode::IonianMajor);
    let spec_zero = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Up,
        TieBreakPolicy::PreferUp,
        PitchBounds::full_midi(),
        OutOfRangePolicy::Clamp,
        0,
    )?;
    let r_zero = snap_note(61, &spec_zero)?;
    assert_eq!(r_zero.snapped_note, 61);
    assert_eq!(r_zero.reason, SnapAdjustmentReason::BlendedByStrength);

    let spec_half = SnapSpec::new(
        c_major.clone(),
        SnapDirection::Up,
        TieBreakPolicy::PreferUp,
        PitchBounds::full_midi(),
        OutOfRangePolicy::Clamp,
        500,
    )?;
    let r_half = snap_note(61, &spec_half)?;
    assert_eq!(r_half.snapped_note, 62);

    let bounds = PitchBounds::new(48, 72)?;
    assert_eq!(
        transpose_diatonic(60, 2, &c_major, bounds, OutOfRangePolicy::Clamp)?,
        64
    );
    assert_eq!(
        transpose_diatonic(60, -1, &c_major, bounds, OutOfRangePolicy::Clamp)?,
        59
    );
    assert_eq!(
        transpose_diatonic(71, 2, &c_major, bounds, OutOfRangePolicy::OctaveFold)?,
        62
    );
    Ok(())
}

#[test]
fn batch_snap_statistics_and_error_localization() -> Result<(), ScaleSnapError> {
    let g_major = ScaleDefinition::from_mode(PitchClass::G, ScaleMode::IonianMajor);
    let bounds = PitchBounds::new(55, 79)?;
    let spec = SnapSpec::new(
        g_major.clone(),
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        bounds,
        OutOfRangePolicy::OctaveFold,
        1000,
    )?;

    let pitch_set = build_scale_pitch_set(&g_major, bounds)?;
    assert!(pitch_set.contains(&55));
    assert!(pitch_set.contains(&66));
    assert!(!pitch_set.contains(&65));
    assert!(is_note_in_scale(66, &g_major)?);
    assert_eq!(degree_of_note(66, &g_major)?, Some(6));

    let events = vec![
        MidiNoteEvent {
            event_id: 1,
            tick: 0,
            pitch: 65,
            velocity: 100,
            channel: 0,
        },
        MidiNoteEvent {
            event_id: 2,
            tick: 480,
            pitch: 67,
            velocity: 90,
            channel: 0,
        },
        MidiNoteEvent {
            event_id: 3,
            tick: 960,
            pitch: 43,
            velocity: 80,
            channel: 1,
        },
    ];
    let report = snap_batch(&events, &spec)?;
    assert_eq!(report.events.len(), 3);
    assert_eq!(report.events[0].pitch, 66);
    assert_eq!(report.events[1].pitch, 67);
    assert_eq!(report.events[2].pitch, 55);
    assert_eq!(report.moved_count, 2);
    assert_eq!(report.unchanged_count, 1);
    assert_eq!(report.folded_count, 1);
    assert_eq!(report.max_abs_delta, 12);
    assert_eq!(report.distinct_output_pitches.len(), 3);

    let dup = vec![events[0], events[0]];
    assert_eq!(
        snap_batch(&dup, &spec),
        Err(ScaleSnapError::DuplicateEventId { event_id: 1 })
    );

    let err_msg = format!(
        "{}",
        ScaleSnapError::InvalidStrengthPermille { value: 1200 }
    );
    assert!(err_msg.contains("非法吸附强度千分比"));
    assert!(err_msg.contains("1200"));
    Ok(())
}

#[test]
fn empty_scale_in_narrow_bounds_errors_in_chinese() -> Result<(), ScaleSnapError> {
    let c_major = ScaleDefinition::from_mode(PitchClass::C, ScaleMode::IonianMajor);
    let narrow = PitchBounds::new(61, 61)?;
    let spec = SnapSpec::new(
        c_major,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferUp,
        narrow,
        OutOfRangePolicy::Clamp,
        1000,
    )?;
    let err = snap_note(61, &spec);
    assert_eq!(
        err,
        Err(ScaleSnapError::NoScalePitchInBounds {
            min_note: 61,
            max_note: 61
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不存在任何调内音高"));
    }
    Ok(())
}
