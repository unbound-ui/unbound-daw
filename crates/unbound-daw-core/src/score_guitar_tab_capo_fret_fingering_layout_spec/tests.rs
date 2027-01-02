use std::collections::BTreeSet;

use super::{
    CapoDisplayStyle, CapoKind, CapoLayoutConfig, CapoSpec, FingeringPlacement, FretNumberMode,
    GuitarTabCapoFretError, GuitarTuning, GuitarTuningPreset, LeftHandFinger, RightHandFinger,
    TabNoteSpec, build_layout_plan, effective_capo_fret, format_capo_banner_text,
    format_fret_label, roman_numeral_fret, validate_capo, validate_config, verify_zero_collisions,
};

#[test]
fn roman_numeral_and_banner_formatting() {
    assert_eq!(roman_numeral_fret(1), "I");
    assert_eq!(roman_numeral_fret(2), "II");
    assert_eq!(roman_numeral_fret(5), "V");
    assert_eq!(roman_numeral_fret(7), "VII");
    assert_eq!(roman_numeral_fret(12), "XII");

    let full = CapoSpec::full_six_string(2, CapoDisplayStyle::RomanNumeral);
    let (text, range) = format_capo_banner_text(&full);
    assert_eq!(text, "Capo II");
    assert_eq!(range, "第1-6弦");

    let mut covered = BTreeSet::new();
    covered.insert(3);
    covered.insert(4);
    covered.insert(5);
    let partial = CapoSpec {
        kind: CapoKind::PartialTreble,
        fret: 4,
        covered_strings: covered,
        label_style: CapoDisplayStyle::ArabicNumeral,
    };
    let (p_text, p_range) = format_capo_banner_text(&partial);
    assert!(p_text.contains("Capo 4"));
    assert!(p_text.contains("高音部分夹"));
    assert_eq!(p_range, "第3-5弦");

    let compact = CapoSpec::full_six_string(3, CapoDisplayStyle::CompactTag);
    let (c_text, _) = format_capo_banner_text(&compact);
    assert_eq!(c_text, "C3");
}

#[test]
fn fret_label_modes_and_harmonics() {
    let (rel_text, rel_val) = format_fret_label(5, 2, FretNumberMode::RelativeToCapo, false);
    assert_eq!(rel_text, "3");
    assert_eq!(rel_val, Some(3));

    let (abs_text, abs_val) = format_fret_label(5, 2, FretNumberMode::AbsoluteFromNut, false);
    assert_eq!(abs_text, "5");
    assert_eq!(abs_val, Some(3));

    let (dual_text, dual_val) = format_fret_label(5, 2, FretNumberMode::DualAnnotated, false);
    assert_eq!(dual_text, "3(5)");
    assert_eq!(dual_val, Some(3));

    let (harm_text, harm_val) = format_fret_label(14, 2, FretNumberMode::RelativeToCapo, true);
    assert_eq!(harm_text, "<12>");
    assert_eq!(harm_val, Some(12));
}

#[test]
fn config_and_capo_validation_errors_are_chinese() {
    let mut cfg = CapoLayoutConfig::default();
    cfg.staff_space_sp = 0.2;
    let err = validate_config(&cfg);
    assert_eq!(err, Err(GuitarTabCapoFretError::InvalidStaffSpace));
    if let Err(e) = err {
        assert!(e.to_string().contains("谱线间距"));
    }

    let tuning = GuitarTuning::from_preset(GuitarTuningPreset::StandardE);
    let mut partial_full = CapoSpec::full_six_string(2, CapoDisplayStyle::RomanNumeral);
    partial_full.covered_strings.remove(&6);
    let capo_err = validate_capo(&partial_full, &tuning, 24);
    assert_eq!(
        capo_err,
        Err(GuitarTabCapoFretError::IncompleteFullCapoCoverage {
            expected: 6,
            actual: 5
        })
    );
    if let Err(e) = capo_err {
        assert!(e.to_string().contains("全夹变调夹"));
    }
}

#[test]
fn full_capo_chord_layout_and_zero_collisions() -> Result<(), GuitarTabCapoFretError> {
    let config = CapoLayoutConfig {
        fret_number_mode: FretNumberMode::DualAnnotated,
        left_fingering_placement: FingeringPlacement::AboveTab,
        right_fingering_placement: FingeringPlacement::BelowTab,
        ..CapoLayoutConfig::default()
    };
    let tuning = GuitarTuning::from_preset(GuitarTuningPreset::StandardE);
    let capo = CapoSpec::full_six_string(2, CapoDisplayStyle::RomanNumeral);

    let notes = vec![
        TabNoteSpec {
            note_id: 1,
            tick: 0,
            string_index: 5,
            sounding_fret: 5,
            left_finger: Some(LeftHandFinger::Ring),
            right_finger: Some(RightHandFinger::ThumbP),
            is_barre: false,
            is_harmonic: false,
        },
        TabNoteSpec {
            note_id: 2,
            tick: 0,
            string_index: 4,
            sounding_fret: 4,
            left_finger: Some(LeftHandFinger::Middle),
            right_finger: Some(RightHandFinger::IndexI),
            is_barre: false,
            is_harmonic: false,
        },
        TabNoteSpec {
            note_id: 3,
            tick: 0,
            string_index: 3,
            sounding_fret: 2,
            left_finger: Some(LeftHandFinger::Open),
            right_finger: Some(RightHandFinger::MiddleM),
            is_barre: false,
            is_harmonic: false,
        },
        TabNoteSpec {
            note_id: 4,
            tick: 240,
            string_index: 1,
            sounding_fret: 14,
            left_finger: Some(LeftHandFinger::Index),
            right_finger: Some(RightHandFinger::RingA),
            is_barre: true,
            is_harmonic: true,
        },
    ];

    let plan = build_layout_plan(&config, &tuning, Some(&capo), &notes)?;
    assert!(verify_zero_collisions(&plan));
    assert_eq!(plan.fret_glyphs.len(), 4);
    assert_eq!(plan.fingering_tags.len(), 8);
    assert!(plan.capo_banner.is_some());
    assert_eq!(plan.fret_glyphs[0].displayed_text, "0(2)");
    assert_eq!(plan.fret_glyphs[1].displayed_text, "2(4)");
    assert_eq!(plan.fret_glyphs[2].displayed_text, "3(5)");
    assert_eq!(plan.fret_glyphs[3].displayed_text, "<12(14)>");
    assert_eq!(plan.fret_glyphs[0].sounding_midi, 57);
    assert_eq!(plan.fret_glyphs[1].sounding_midi, 54);
    assert_eq!(plan.fret_glyphs[2].sounding_midi, 50);
    assert_eq!(plan.note_count_by_string.get(&5), Some(&1));
    assert_eq!(plan.note_count_by_string.get(&1), Some(&1));
    Ok(())
}

#[test]
fn partial_capo_allows_open_uncovered_strings_and_rejects_behind_capo()
-> Result<(), GuitarTabCapoFretError> {
    let config = CapoLayoutConfig::default();
    let tuning = GuitarTuning::from_preset(GuitarTuningPreset::DropD);
    let mut covered = BTreeSet::new();
    covered.insert(3);
    covered.insert(4);
    covered.insert(5);
    let capo = CapoSpec {
        kind: CapoKind::PartialBass,
        fret: 2,
        covered_strings: covered,
        label_style: CapoDisplayStyle::RomanNumeral,
    };

    assert_eq!(effective_capo_fret(Some(&capo), 6), 0);
    assert_eq!(effective_capo_fret(Some(&capo), 4), 2);

    let valid_notes = vec![TabNoteSpec {
        note_id: 10,
        tick: 0,
        string_index: 6,
        sounding_fret: 0,
        left_finger: Some(LeftHandFinger::Open),
        right_finger: Some(RightHandFinger::ThumbP),
        is_barre: false,
        is_harmonic: false,
    }];
    let plan = build_layout_plan(&config, &tuning, Some(&capo), &valid_notes)?;
    assert_eq!(plan.fret_glyphs[0].sounding_midi, 38);
    assert!(verify_zero_collisions(&plan));

    let invalid_notes = vec![TabNoteSpec {
        note_id: 11,
        tick: 0,
        string_index: 4,
        sounding_fret: 1,
        left_finger: Some(LeftHandFinger::Index),
        right_finger: None,
        is_barre: false,
        is_harmonic: false,
    }];
    let err = build_layout_plan(&config, &tuning, Some(&capo), &invalid_notes);
    assert_eq!(
        err,
        Err(GuitarTabCapoFretError::FretBehindCapo {
            note_id: 11,
            string_index: 4,
            sounding_fret: 1,
            capo_fret: 2,
        })
    );
    Ok(())
}

#[test]
fn span_warning_detected_for_wide_fretting_stretch() -> Result<(), GuitarTabCapoFretError> {
    let config = CapoLayoutConfig::default();
    let tuning = GuitarTuning::from_preset(GuitarTuningPreset::StandardE);
    let notes = vec![
        TabNoteSpec {
            note_id: 21,
            tick: 120,
            string_index: 6,
            sounding_fret: 3,
            left_finger: Some(LeftHandFinger::Index),
            right_finger: None,
            is_barre: false,
            is_harmonic: false,
        },
        TabNoteSpec {
            note_id: 22,
            tick: 120,
            string_index: 1,
            sounding_fret: 9,
            left_finger: Some(LeftHandFinger::Pinky),
            right_finger: None,
            is_barre: false,
            is_harmonic: false,
        },
    ];

    let plan = build_layout_plan(&config, &tuning, None, &notes)?;
    assert_eq!(plan.span_warnings.len(), 1);
    assert_eq!(plan.span_warnings[0].span, 6);
    assert!(plan.span_warnings[0].message.contains("超大幅度指法跨度"));
    assert!(verify_zero_collisions(&plan));
    Ok(())
}

#[test]
fn duplicate_note_id_and_max_fret_are_rejected() {
    let config = CapoLayoutConfig::default();
    let tuning = GuitarTuning::from_preset(GuitarTuningPreset::StandardE);

    let dup_notes = vec![
        TabNoteSpec {
            note_id: 99,
            tick: 0,
            string_index: 1,
            sounding_fret: 3,
            left_finger: None,
            right_finger: None,
            is_barre: false,
            is_harmonic: false,
        },
        TabNoteSpec {
            note_id: 99,
            tick: 120,
            string_index: 2,
            sounding_fret: 3,
            left_finger: None,
            right_finger: None,
            is_barre: false,
            is_harmonic: false,
        },
    ];
    assert_eq!(
        build_layout_plan(&config, &tuning, None, &dup_notes),
        Err(GuitarTabCapoFretError::DuplicateNoteId { note_id: 99 })
    );

    let high_note = vec![TabNoteSpec {
        note_id: 100,
        tick: 0,
        string_index: 1,
        sounding_fret: 25,
        left_finger: None,
        right_finger: None,
        is_barre: false,
        is_harmonic: false,
    }];
    assert_eq!(
        build_layout_plan(&config, &tuning, None, &high_note),
        Err(GuitarTabCapoFretError::FretExceedsInstrumentMax {
            note_id: 100,
            sounding_fret: 25,
            max_fret: 24,
        })
    );
}
