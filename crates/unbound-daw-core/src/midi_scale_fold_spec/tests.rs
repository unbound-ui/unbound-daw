use std::collections::BTreeSet;

use super::{
    Accidental, DEFAULT_PPQ, DiagnosticNoteInput, DiatonicTransposeMode, FoldMode, KeySignature,
    MIDI_MAX_PITCH, MIDI_MIN_PITCH, OutOfScaleSeverity, ScaleFoldError, ScaleFoldMap, ScaleKind,
    SnapDirection, SpellingPolicy, diagnose_out_of_scale_notes, enharmonic_alternatives,
    format_midi_label, snap_notes_batch, snap_pitch_to_scale, spell_midi_pitch, spell_pitch_class,
    transpose_diatonic, transpose_diatonic_batch, validate_ppq,
};

#[test]
fn test_key_signature_validation_and_chinese_errors() -> Result<(), ScaleFoldError> {
    assert_eq!(DEFAULT_PPQ, 960);
    assert_eq!(validate_ppq(960)?, 960);
    let err_ppq = validate_ppq(0).err();
    assert!(matches!(
        err_ppq,
        Some(ScaleFoldError::InvalidPpq { actual: 0 })
    ));
    if let Some(err) = err_ppq {
        assert!(err.to_string().contains("时间精度 PPQ 无效"));
    }

    let err_root = KeySignature::new(12, ScaleKind::Major, None).err();
    assert!(matches!(
        err_root,
        Some(ScaleFoldError::InvalidRootPitchClass { actual: 12 })
    ));
    if let Some(err) = err_root {
        assert!(err.to_string().contains("根音音级无效"));
    }

    let err_empty = ScaleKind::custom_checked(0).err();
    assert!(matches!(
        err_empty,
        Some(ScaleFoldError::EmptyCustomScaleMask)
    ));
    if let Some(err) = err_empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let err_mask = ScaleKind::custom_checked(0x1001).err();
    assert!(matches!(
        err_mask,
        Some(ScaleFoldError::InvalidCustomScaleMask { mask: 0x1001 })
    ));
    if let Some(err) = err_mask {
        assert!(err.to_string().contains("非法"));
    }

    let c_major = KeySignature::new(0, ScaleKind::Major, None)?;
    assert_eq!(c_major.scale.degree_count(), 7);
    assert_eq!(c_major.scale.intervals(), vec![0, 2, 4, 5, 7, 9, 11]);
    assert!(c_major.display_label_zh().contains("自然大调"));
    assert!(!c_major.prefers_flats());

    let f_major = KeySignature::new(5, ScaleKind::Major, None)?;
    assert!(f_major.prefers_flats());
    assert_eq!(f_major.display_label_zh(), "F 自然大调");

    let custom = ScaleKind::custom_checked(0b0000_0001_0001_0001)?;
    assert_eq!(custom.degree_count(), 3);
    assert_eq!(custom.intervals(), vec![0, 4, 8]);
    Ok(())
}

#[test]
fn test_snap_pitch_directions_and_batch() -> Result<(), ScaleFoldError> {
    let c_major = KeySignature::new(0, ScaleKind::Major, None)?;

    let in_scale = snap_pitch_to_scale(&c_major, 60, SnapDirection::NearestPreferDown)?;
    assert!(in_scale.was_in_scale);
    assert_eq!(in_scale.snapped_pitch, 60);
    assert_eq!(in_scale.semitone_delta, 0);
    assert_eq!(in_scale.scale_degree, Some(1));
    assert_eq!(in_scale.octave, 4);

    let down = snap_pitch_to_scale(&c_major, 61, SnapDirection::NearestPreferDown)?;
    assert!(!down.was_in_scale);
    assert_eq!(down.snapped_pitch, 60);
    assert_eq!(down.semitone_delta, -1);

    let up = snap_pitch_to_scale(&c_major, 61, SnapDirection::NearestPreferUp)?;
    assert_eq!(up.snapped_pitch, 62);
    assert_eq!(up.semitone_delta, 1);

    let force_up = snap_pitch_to_scale(&c_major, 63, SnapDirection::Up)?;
    assert_eq!(force_up.snapped_pitch, 64);

    let force_down = snap_pitch_to_scale(&c_major, 63, SnapDirection::Down)?;
    assert_eq!(force_down.snapped_pitch, 62);

    let high_bound = snap_pitch_to_scale(&c_major, MIDI_MAX_PITCH, SnapDirection::Up)?;
    assert_eq!(high_bound.snapped_pitch, 127);

    let batch = snap_notes_batch(&c_major, &[60, 61, 63, 66], SnapDirection::Up)?;
    let snapped: Vec<u8> = batch.iter().map(|r| r.snapped_pitch).collect();
    assert_eq!(snapped, vec![60, 62, 64, 67]);

    let err_pitch = snap_pitch_to_scale(&c_major, 128, SnapDirection::Up).err();
    assert!(matches!(
        err_pitch,
        Some(ScaleFoldError::InvalidMidiPitch { actual: 128 })
    ));
    Ok(())
}

#[test]
fn test_diatonic_transposition_modes_and_bounds() -> Result<(), ScaleFoldError> {
    let c_major = KeySignature::new(0, ScaleKind::Major, None)?;

    let up_third = transpose_diatonic(&c_major, 60, 2, DiatonicTransposeMode::SnapBeforeTranspose)?;
    assert_eq!(up_third.transposed_pitch, 64);
    assert_eq!(up_third.semitone_delta, 4);
    assert!(!up_third.clamped_to_midi_bounds);

    let down_second =
        transpose_diatonic(&c_major, 60, -1, DiatonicTransposeMode::SnapBeforeTranspose)?;
    assert_eq!(down_second.transposed_pitch, 59);
    assert_eq!(down_second.semitone_delta, -1);

    let preserved = transpose_diatonic(
        &c_major,
        61,
        2,
        DiatonicTransposeMode::PreserveChromaticOffset,
    )?;
    assert_eq!(preserved.transposed_pitch, 65);
    assert!(!preserved.original_in_scale);

    let clamped_high =
        transpose_diatonic(&c_major, 125, 7, DiatonicTransposeMode::SnapBeforeTranspose)?;
    assert!(clamped_high.clamped_to_midi_bounds);
    assert!(clamped_high.transposed_pitch <= MIDI_MAX_PITCH);

    let clamped_low = transpose_diatonic(
        &c_major,
        MIDI_MIN_PITCH,
        -3,
        DiatonicTransposeMode::SnapBeforeTranspose,
    )?;
    assert!(clamped_low.clamped_to_midi_bounds);
    assert_eq!(clamped_low.transposed_pitch, 0);

    let triad_up = transpose_diatonic_batch(
        &c_major,
        &[60, 64, 67],
        1,
        DiatonicTransposeMode::SnapBeforeTranspose,
    )?;
    let out: Vec<u8> = triad_up.iter().map(|r| r.transposed_pitch).collect();
    assert_eq!(out, vec![62, 65, 69]);
    Ok(())
}

#[test]
fn test_out_of_scale_diagnostics() -> Result<(), ScaleFoldError> {
    let c_major = KeySignature::new(0, ScaleKind::Major, None)?;
    let notes = [
        DiagnosticNoteInput {
            note_id: 1,
            pitch: 60,
            start_tick: 0,
            velocity: 80,
        },
        DiagnosticNoteInput {
            note_id: 2,
            pitch: 61,
            start_tick: 480,
            velocity: 24,
        },
        DiagnosticNoteInput {
            note_id: 3,
            pitch: 63,
            start_tick: 960,
            velocity: 84,
        },
        DiagnosticNoteInput {
            note_id: 4,
            pitch: 66,
            start_tick: 1440,
            velocity: 112,
        },
    ];
    let report = diagnose_out_of_scale_notes(&c_major, &notes, SnapDirection::NearestPreferDown)?;
    assert_eq!(report.total_notes, 4);
    assert_eq!(report.in_scale_count, 1);
    assert_eq!(report.out_of_scale_count, 3);
    assert_eq!(report.in_scale_ratio_milli, 250);
    assert_eq!(report.findings[0].severity, OutOfScaleSeverity::Info);
    assert_eq!(report.findings[0].recommended_pitch, 60);
    assert_eq!(report.findings[1].severity, OutOfScaleSeverity::Warning);
    assert_eq!(report.findings[2].severity, OutOfScaleSeverity::Critical);
    assert!(report.findings[0].message_zh.contains("不在当前调式"));
    assert!(report.findings[2].message_zh.contains("建议吸附至"));

    let bad_vel = [DiagnosticNoteInput {
        note_id: 9,
        pitch: 60,
        start_tick: 0,
        velocity: 128,
    }];
    let err = diagnose_out_of_scale_notes(&c_major, &bad_vel, SnapDirection::Up).err();
    assert!(matches!(
        err,
        Some(ScaleFoldError::InvalidVelocity { actual: 128 })
    ));
    Ok(())
}

#[test]
fn test_scale_fold_map_modes_and_roundtrip() -> Result<(), ScaleFoldError> {
    let c_major = KeySignature::new(0, ScaleKind::Major, None)?;
    let mut used = BTreeSet::new();
    used.insert(60);
    used.insert(61);
    used.insert(64);

    let all_rows =
        ScaleFoldMap::build(c_major, FoldMode::AllRows, &used, SpellingPolicy::AutoByKey)?;
    assert_eq!(all_rows.row_count(), 128);
    assert!(all_rows.roundtrip_consistent());
    assert_eq!(all_rows.pitch_for_row(0), Some(127));
    assert_eq!(all_rows.pitch_for_row(127), Some(0));

    let in_scale = ScaleFoldMap::build(
        c_major,
        FoldMode::InScaleOnly,
        &used,
        SpellingPolicy::AutoByKey,
    )?;
    assert_eq!(in_scale.row_count(), 75);
    assert!(in_scale.roundtrip_consistent());
    assert!(in_scale.row_for_pitch(61).is_none());
    assert_eq!(in_scale.nearest_visible_pitch(61)?, 60);

    let plus_used = ScaleFoldMap::build(
        c_major,
        FoldMode::InScalePlusUsedNotes,
        &used,
        SpellingPolicy::AutoByKey,
    )?;
    assert_eq!(plus_used.row_count(), 76);
    assert!(plus_used.row_for_pitch(61).is_some());
    assert!(plus_used.roundtrip_consistent());

    let used_only = ScaleFoldMap::build(
        c_major,
        FoldMode::UsedNotesOnly,
        &used,
        SpellingPolicy::AutoByKey,
    )?;
    assert_eq!(used_only.row_count(), 3);
    assert_eq!(used_only.pitch_for_row(0), Some(64));
    assert_eq!(used_only.pitch_for_row(1), Some(61));
    assert_eq!(used_only.pitch_for_row(2), Some(60));
    assert_eq!(used_only.row_checked(0)?.visible_reason_zh, "已使用音高");
    assert!(matches!(
        used_only.row_checked(5).err(),
        Some(ScaleFoldError::RowIndexOutOfBounds {
            index: 5,
            row_count: 3
        })
    ));

    let range_rows = in_scale.visible_pitches_in_range(60, 72)?;
    assert_eq!(range_rows.len(), 8);
    assert!(matches!(
        in_scale.visible_pitches_in_range(72, 60).err(),
        Some(ScaleFoldError::InvalidPitchRange {
            min_pitch: 72,
            max_pitch: 60
        })
    ));

    let empty = BTreeSet::new();
    assert!(matches!(
        ScaleFoldMap::build(
            c_major,
            FoldMode::UsedNotesOnly,
            &empty,
            SpellingPolicy::AutoByKey
        )
        .err(),
        Some(ScaleFoldError::NoVisibleRows)
    ));
    Ok(())
}

#[test]
fn test_enharmonic_spelling_helper() -> Result<(), ScaleFoldError> {
    let f_major = KeySignature::new(5, ScaleKind::Major, None)?;
    let bb = spell_pitch_class(&f_major, 10, SpellingPolicy::AutoByKey)?;
    assert_eq!(bb.letter, 'B');
    assert_eq!(bb.accidental, Accidental::Flat);
    assert_eq!(bb.label, "Bb");
    assert_eq!(bb.accidental.display_name_zh(), "降");

    let g_major = KeySignature::new(7, ScaleKind::Major, None)?;
    let fsharp = spell_midi_pitch(&g_major, 66, SpellingPolicy::AutoByKey)?;
    assert_eq!(fsharp.label_with_octave.as_deref(), Some("F#4"));

    let forced_flat = spell_midi_pitch(&g_major, 66, SpellingPolicy::PreferFlats)?;
    assert_eq!(forced_flat.label_with_octave.as_deref(), Some("Gb4"));

    assert_eq!(format_midi_label(60, false)?, "C4");
    assert_eq!(format_midi_label(61, true)?, "Db4");

    let alts = enharmonic_alternatives(1)?;
    assert!(alts.contains(&("C#", Accidental::Sharp)));
    assert!(alts.contains(&("Db", Accidental::Flat)));
    assert!(alts.contains(&("Bx", Accidental::DoubleSharp)));
    Ok(())
}

#[test]
fn test_all_builtin_scales_have_unique_chinese_names_and_valid_masks() {
    let mut names = BTreeSet::new();
    for scale in ScaleKind::BUILTIN_ALL {
        assert!(scale.validate().is_ok());
        assert!(scale.degree_count() >= 5);
        assert_eq!(scale.bitmask() & 0x0001, 1);
        assert!(names.insert(scale.display_name_zh()));
    }
    assert_eq!(names.len(), ScaleKind::BUILTIN_ALL.len());
}
