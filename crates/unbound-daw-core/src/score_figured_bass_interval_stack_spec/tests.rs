use std::collections::{BTreeMap, BTreeSet};

use super::{
    FiguredAccidental, FiguredBassError, FiguredBassSpecCatalog, FiguredBassStack, IntervalDegree,
    InversionKind,
};

#[test]
fn parses_standard_inversions_and_labels() {
    let cases = [
        ("6/4", InversionKind::SecondInversionTriad, "6/4"),
        ("6/5", InversionKind::FirstInversionSeventh, "6/5"),
        ("4/3", InversionKind::SecondInversionSeventh, "4/3"),
        ("4/2", InversionKind::ThirdInversionSeventh, "4/2"),
        ("2", InversionKind::ThirdInversionSeventh, "2"),
        ("6", InversionKind::FirstInversionTriad, "6"),
        ("7", InversionKind::RootPositionSeventh, "7"),
    ];

    for (raw, expected_inv, expected_canon) in cases {
        let parsed = FiguredBassStack::parse(raw);
        assert!(parsed.is_ok(), "解析失败: {}", raw);
        if let Ok(stack) = parsed {
            assert_eq!(stack.inversion, expected_inv);
            assert_eq!(stack.format_canonical(), expected_canon);
        }
    }
}

#[test]
fn sorts_out_of_order_figures_descending() {
    let parsed = FiguredBassStack::parse("3 4 6");
    assert!(parsed.is_ok());
    if let Ok(stack) = parsed {
        assert_eq!(stack.inversion, InversionKind::SecondInversionSeventh);
        assert_eq!(stack.format_canonical(), "6/4/3");
    }
}

#[test]
fn parses_accidentals_and_standalone_third() {
    let sharp_third = FiguredBassStack::parse("#");
    assert!(sharp_third.is_ok());
    if let Ok(stack) = sharp_third {
        assert_eq!(stack.inversion, InversionKind::RootPositionTriad);
        let expanded = stack.with_implied_intervals();
        assert_eq!(expanded.get(&3), Some(&Some(FiguredAccidental::Sharp)));
        assert_eq!(expanded.get(&5), Some(&None));
    }

    let double_flat = FiguredBassStack::parse("bb6/4");
    assert!(double_flat.is_ok());
    if let Ok(stack) = double_flat {
        assert_eq!(
            stack.normalized_degrees.get(&6).and_then(|e| e.accidental),
            Some(FiguredAccidental::DoubleFlat)
        );
    }

    let suffix_sharp = FiguredBassStack::parse("6#/5");
    assert!(suffix_sharp.is_ok());
    if let Ok(stack) = suffix_sharp {
        assert_eq!(stack.inversion, InversionKind::FirstInversionSeventh);
        assert_eq!(stack.format_canonical(), "#6/5");
    }
}

#[test]
fn resolves_midi_pitches_for_6_4_6_5_4_3_4_2() {
    let key = BTreeMap::new();

    let s64 = FiguredBassStack::parse_with_bass("6/4", 60);
    assert!(s64.is_ok());
    if let Ok(stack) = s64 {
        assert_eq!(stack.bass_pitch_class, Some(0));
        assert_eq!(stack.resolve_midi_stack(60, &key), Ok(vec![60, 65, 69]));
    }

    let s65 = FiguredBassStack::parse_with_bass("6/5", 48);
    assert!(s65.is_ok());
    if let Ok(stack) = s65 {
        assert_eq!(stack.resolve_midi_stack(48, &key), Ok(vec![48, 52, 55, 57]));
    }

    let s43 = FiguredBassStack::parse_with_bass("4/3", 48);
    assert!(s43.is_ok());
    if let Ok(stack) = s43 {
        assert_eq!(stack.resolve_midi_stack(48, &key), Ok(vec![48, 52, 53, 57]));
    }

    let s42 = FiguredBassStack::parse_with_bass("4/2", 48);
    assert!(s42.is_ok());
    if let Ok(stack) = s42 {
        assert_eq!(stack.resolve_midi_stack(48, &key), Ok(vec![48, 50, 53, 57]));
    }
}

#[test]
fn handles_slashed_figures_and_key_offsets() {
    let parsed = FiguredBassStack::parse("6+/4");
    assert!(parsed.is_ok());
    if let Ok(stack) = parsed {
        let mut key = BTreeMap::new();
        key.insert(4, -1);
        assert_eq!(stack.resolve_midi_stack(60, &key), Ok(vec![60, 64, 70]));
        assert_eq!(stack.summary_degrees(), BTreeSet::from([4, 6]));
    }
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    assert_eq!(
        FiguredBassStack::parse("  "),
        Err(FiguredBassError::EmptyInput)
    );
    assert_eq!(
        FiguredBassStack::parse("6/6"),
        Err(FiguredBassError::DuplicateDegree { degree: 6 })
    );
    assert_eq!(
        FiguredBassStack::parse("16"),
        Err(FiguredBassError::DegreeOutOfRange { degree: 16 })
    );
    assert_eq!(
        FiguredBassStack::parse("#6+"),
        Err(FiguredBassError::ConflictingAlteration { degree: 6 })
    );
    assert_eq!(
        FiguredBassStack::parse_with_bass("6/4", 128),
        Err(FiguredBassError::InvalidPitchClass { midi: 128 })
    );

    let msg = FiguredBassError::EmptyInput.to_string();
    assert!(msg.contains("数字低音"));
}

#[test]
fn interval_degree_and_catalog_behave_consistently() {
    let ninth = IntervalDegree::new(9);
    assert!(ninth.is_ok());
    if let Ok(deg) = ninth {
        assert_eq!(deg.simple_degree(), 2);
        assert_eq!(deg.base_diatonic_semitones(), 14);
    }

    let catalog = FiguredBassSpecCatalog::standard_patterns();
    assert_eq!(
        catalog.get("6/4"),
        Some(&InversionKind::SecondInversionTriad)
    );
    assert_eq!(
        catalog.get("6/5"),
        Some(&InversionKind::FirstInversionSeventh)
    );
    assert_eq!(
        catalog.get("4/3"),
        Some(&InversionKind::SecondInversionSeventh)
    );
    assert_eq!(
        catalog.get("4/2"),
        Some(&InversionKind::ThirdInversionSeventh)
    );

    assert_eq!(
        FiguredBassSpecCatalog::normalize_signature("3, 4, 6"),
        Ok(String::from("6/4/3"))
    );
}
