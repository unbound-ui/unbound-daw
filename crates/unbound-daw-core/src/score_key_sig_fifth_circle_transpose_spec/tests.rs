use super::{
    AccidentalKind, KeyMode, KeySigValidationError, KeySignature, TransposeSpec, are_enharmonic,
    build_circle_of_fifths_map, distinct_pitch_classes, key_signature_for_pitch_class,
    list_enharmonic_pairs, transpose_key_signature, validate_accidental_order,
    validate_enharmonic_pair, validate_fifths, validate_semitone_delta, validate_transpose_spec,
};

#[test]
fn fifths_range_accepts_bounds_and_rejects_outside() {
    for fifths in -7..=7 {
        assert!(validate_fifths(fifths).is_ok());
    }
    assert!(matches!(
        validate_fifths(-8),
        Err(KeySigValidationError::FifthsOutOfRange {
            fifths: -8,
            min: -7,
            max: 7
        })
    ));
    assert!(matches!(
        validate_fifths(8),
        Err(KeySigValidationError::FifthsOutOfRange {
            fifths: 8,
            min: -7,
            max: 7
        })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err_fifths = KeySigValidationError::FifthsOutOfRange {
        fifths: 9,
        min: -7,
        max: 7,
    };
    assert!(err_fifths.to_string().contains("调号五度圈升降号计数"));

    let err_delta = KeySigValidationError::SemitoneDeltaOutOfRange {
        delta: 15,
        min: -12,
        max: 12,
    };
    assert!(err_delta.to_string().contains("移调半音偏移"));

    let err_mismatch = KeySigValidationError::TransposeMismatch {
        expected_pitch_class: 2,
        actual_pitch_class: 3,
        delta: 2,
    };
    assert!(err_mismatch.to_string().contains("移调结果音级不匹配"));

    let err_pair = KeySigValidationError::NonEnharmonicPair {
        left_fifths: 0,
        right_fifths: 1,
        mode: KeyMode::Major,
    };
    assert!(err_pair.to_string().contains("不构成等音调关系"));
}

#[test]
fn key_signature_metadata_and_tonic_labels() {
    let c_major = KeySignature::new(0, KeyMode::Major);
    assert!(c_major.is_ok());
    if let Ok(ks) = c_major {
        assert_eq!(ks.accidental_kind(), AccidentalKind::Natural);
        assert_eq!(ks.accidental_count(), 0);
        assert_eq!(ks.tonic_pitch_class(), 0);
        assert_eq!(ks.tonic_label(), "C");
        assert!(ks.affected_letters().is_empty());
        assert_eq!(ks.enharmonic_equivalent(), None);
    }

    let f_sharp_major = KeySignature::new(6, KeyMode::Major);
    assert!(f_sharp_major.is_ok());
    if let Ok(ks) = f_sharp_major {
        assert_eq!(ks.accidental_kind(), AccidentalKind::Sharp);
        assert_eq!(ks.accidental_count(), 6);
        assert_eq!(ks.tonic_pitch_class(), 6);
        assert_eq!(ks.tonic_label(), "F#");
        assert_eq!(ks.affected_letters(), vec!['F', 'C', 'G', 'D', 'A', 'E']);
    }

    let c_flat_major = KeySignature::new(-7, KeyMode::Major);
    assert!(c_flat_major.is_ok());
    if let Ok(ks) = c_flat_major {
        assert_eq!(ks.accidental_kind(), AccidentalKind::Flat);
        assert_eq!(ks.accidental_count(), 7);
        assert_eq!(ks.tonic_pitch_class(), 11);
        assert_eq!(ks.tonic_label(), "Cb");
        assert_eq!(
            ks.affected_letters(),
            vec!['B', 'E', 'A', 'D', 'G', 'C', 'F']
        );
    }

    let a_minor = KeySignature::new(0, KeyMode::Minor);
    assert!(a_minor.is_ok());
    if let Ok(ks) = a_minor {
        assert_eq!(ks.tonic_pitch_class(), 9);
        assert_eq!(ks.tonic_label(), "Am");
    }
}

#[test]
fn circle_of_fifths_covers_all_twelve_pitch_classes() {
    for mode in [KeyMode::Major, KeyMode::Minor] {
        let map = build_circle_of_fifths_map(mode);
        assert_eq!(map.len(), 15);
        let pcs = distinct_pitch_classes(mode);
        assert_eq!(pcs.len(), 12);
    }
}

#[test]
fn enharmonic_pairs_and_simplification() {
    let pairs = list_enharmonic_pairs(KeyMode::Major);
    assert_eq!(pairs.len(), 3);
    assert_eq!(pairs[0].sharp_fifths, 5);
    assert_eq!(pairs[0].flat_fifths, -7);
    assert_eq!(pairs[1].sharp_fifths, 6);
    assert_eq!(pairs[1].flat_fifths, -6);
    assert_eq!(pairs[2].sharp_fifths, 7);
    assert_eq!(pairs[2].flat_fifths, -5);

    if let (Ok(c_sharp), Ok(d_flat)) = (
        KeySignature::new(7, KeyMode::Major),
        KeySignature::new(-5, KeyMode::Major),
    ) {
        assert!(are_enharmonic(c_sharp, d_flat));
        assert!(validate_enharmonic_pair(c_sharp, d_flat).is_ok());
        assert_eq!(c_sharp.canonical_simplest(), d_flat);
        assert_eq!(d_flat.canonical_simplest(), d_flat);
    }

    if let (Ok(f_sharp), Ok(g_flat)) = (
        KeySignature::new(6, KeyMode::Major),
        KeySignature::new(-6, KeyMode::Major),
    ) {
        assert!(are_enharmonic(f_sharp, g_flat));
        assert_eq!(f_sharp.canonical_simplest(), f_sharp);
        assert_eq!(g_flat.canonical_simplest(), g_flat);
    }

    if let (Ok(c_major), Ok(g_major)) = (
        KeySignature::new(0, KeyMode::Major),
        KeySignature::new(1, KeyMode::Major),
    ) {
        assert!(!are_enharmonic(c_major, g_major));
        assert!(matches!(
            validate_enharmonic_pair(c_major, g_major),
            Err(KeySigValidationError::NonEnharmonicPair { .. })
        ));
    }
}

#[test]
fn accidental_order_validation() {
    assert!(validate_accidental_order(0, &[]).is_ok());
    assert!(validate_accidental_order(2, &['F', 'C']).is_ok());
    assert!(validate_accidental_order(-3, &['B', 'E', 'A']).is_ok());
    assert!(matches!(
        validate_accidental_order(2, &['C', 'F']),
        Err(KeySigValidationError::InvalidAccidentalOrder { .. })
    ));
}

#[test]
fn transpose_key_signature_and_spec_validation() {
    assert!(validate_semitone_delta(-12).is_ok());
    assert!(validate_semitone_delta(12).is_ok());
    assert!(validate_semitone_delta(13).is_err());

    if let Ok(c_major) = KeySignature::new(0, KeyMode::Major) {
        let up_one = transpose_key_signature(c_major, 1, true);
        assert!(up_one.is_ok());
        if let Ok(ks) = up_one {
            assert_eq!(ks.fifths(), -5);
            assert_eq!(ks.tonic_label(), "Db");
        }

        let up_tritone_sharp = transpose_key_signature(c_major, 6, false);
        assert!(up_tritone_sharp.is_ok());
        if let Ok(ks) = up_tritone_sharp {
            assert_eq!(ks.fifths(), 6);
            assert_eq!(ks.tonic_label(), "F#");
        }

        let up_tritone_flat = transpose_key_signature(c_major, 6, true);
        assert!(up_tritone_flat.is_ok());
        if let Ok(ks) = up_tritone_flat {
            assert_eq!(ks.fifths(), -6);
            assert_eq!(ks.tonic_label(), "Gb");
        }
    }

    if let (Ok(source), Ok(target)) = (
        KeySignature::new(0, KeyMode::Major),
        KeySignature::new(7, KeyMode::Major),
    ) {
        let spec = TransposeSpec {
            source,
            target,
            semitone_delta: 1,
            prefer_enharmonic_simplification: true,
        };
        let plan = validate_transpose_spec(&spec);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert!(p.enharmonic_applied);
            assert_eq!(p.resolved_target.fifths(), -5);
            assert_eq!(p.accidental_count, 5);
            assert_eq!(p.fifths_delta, -5);
        }

        let bad_spec = TransposeSpec {
            source,
            target,
            semitone_delta: 2,
            prefer_enharmonic_simplification: false,
        };
        assert!(matches!(
            validate_transpose_spec(&bad_spec),
            Err(KeySigValidationError::TransposeMismatch {
                expected_pitch_class: 2,
                actual_pitch_class: 1,
                delta: 2,
            })
        ));
    }

    assert!(matches!(
        key_signature_for_pitch_class(12, KeyMode::Major, false),
        Err(KeySigValidationError::UnsupportedPitchClass { pitch_class: 12 })
    ));
}
