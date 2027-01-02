use super::{
    NoteExpressionError, NoteExpressionEvent, NoteExpressionId, NoteExpressionIdPolicy,
    NoteExpressionKind, NoteExpressionRegistry, NoteExpressionTypeFlags, NoteExpressionTypeInfo,
    NoteExpressionValueDesc, TuningMappingSpec, validate_normalized,
};

fn custom_info(id: u32, title: &str, desc: NoteExpressionValueDesc) -> NoteExpressionTypeInfo {
    NoteExpressionTypeInfo {
        id: NoteExpressionId(id),
        title: String::from(title),
        short_title: String::from(title),
        units: String::new(),
        unit_id: 0,
        value_desc: desc,
        associated_parameter_id: Some(id),
        flags: NoteExpressionTypeFlags {
            is_bipolar: false,
            is_one_shot: false,
            is_absolute: false,
            has_associated_parameter: true,
        },
    }
}

#[test]
fn id_classification_covers_standard_custom_and_reserved() {
    assert_eq!(NoteExpressionId(0).kind(), NoteExpressionKind::Volume);
    assert_eq!(NoteExpressionId(1).kind(), NoteExpressionKind::Pan);
    assert_eq!(NoteExpressionId(2).kind(), NoteExpressionKind::Tuning);
    assert!(NoteExpressionId(2).is_tuning());
    assert!(NoteExpressionId(7).is_standard());
    assert!(NoteExpressionId(8).is_reserved());
    assert!(NoteExpressionId(99_999).is_reserved());
    assert!(NoteExpressionId(100_000).is_custom());
    assert!(NoteExpressionId(u32::MAX).is_reserved());
    assert_eq!(NoteExpressionKind::Tuning.label_zh(), "调音");
    assert_eq!(NoteExpressionKind::Tuning.default_normalized(), 0.5);
    assert!(NoteExpressionKind::Pan.default_bipolar());
}

#[test]
fn policy_rejects_reserved_and_out_of_range_ids() {
    let policy = NoteExpressionIdPolicy::default();
    assert!(policy.validate().is_ok());
    assert!(policy.check_id(NoteExpressionId(0)).is_ok());
    assert!(policy.check_id(NoteExpressionId(100_000)).is_ok());
    assert!(matches!(
        policy.check_id(NoteExpressionId(42)),
        Err(NoteExpressionError::ReservedTypeId { id: 42 })
    ));
    assert!(matches!(
        policy.check_id(NoteExpressionId(u32::MAX)),
        Err(NoteExpressionError::CustomIdOutOfRange { .. })
    ));
    let invalid = NoteExpressionIdPolicy {
        custom_id_start: 5,
        ..NoteExpressionIdPolicy::default()
    };
    assert!(matches!(
        invalid.validate(),
        Err(NoteExpressionError::InvalidPolicyBounds { .. })
    ));
}

#[test]
fn value_descriptor_validates_and_quantizes_discrete_steps() {
    let desc = match NoteExpressionValueDesc::new(0.5, 0.0, 1.0, 4) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert_eq!(desc.quantize(0.0), Ok(0.0));
    assert_eq!(desc.quantize(0.24), Ok(0.25));
    assert_eq!(desc.quantize(0.62), Ok(0.5));
    assert_eq!(desc.quantize(0.89), Ok(1.0));
    assert!(matches!(
        desc.normalize_plain(50.0, 0.0, 100.0),
        Ok(v) if (v - 0.5).abs() < 1e-12
    ));
    assert!(matches!(
        NoteExpressionValueDesc::new(0.5, 0.8, 0.2, 0),
        Err(NoteExpressionError::InvalidValueRange { .. })
    ));
    assert!(matches!(
        NoteExpressionValueDesc::new(0.9, 0.0, 0.5, 0),
        Err(NoteExpressionError::DefaultOutOfRange { .. })
    ));
}

#[test]
fn tuning_mapping_round_trips_semitones_cents_and_freq_ratio() {
    let spec = TuningMappingSpec::default();
    assert_eq!(spec.normalized_to_semitones(0.5), Ok(0.0));
    assert_eq!(spec.normalized_to_semitones(0.0), Ok(-120.0));
    assert_eq!(spec.normalized_to_semitones(1.0), Ok(120.0));

    let norm_octave = match spec.semitones_to_normalized(12.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert!((norm_octave - 0.55).abs() < 1e-12);

    let ratio = match spec.normalized_to_freq_ratio(norm_octave) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert!((ratio - 2.0).abs() < 1e-12);

    let hz = match spec.normalized_to_hz(440.0, norm_octave) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert!((hz - 880.0).abs() < 1e-9);

    let back_norm = match spec.freq_ratio_to_normalized(2.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert!((back_norm - norm_octave).abs() < 1e-12);

    let norm_cents = match spec.cents_to_normalized(-1200.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    let back_cents = match spec.normalized_to_cents(norm_cents) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert!((back_cents + 1200.0).abs() < 1e-9);

    assert!(matches!(
        spec.semitones_to_normalized(121.0),
        Err(NoteExpressionError::SemitonesOutOfRange { .. })
    ));
    assert!(matches!(
        spec.freq_ratio_to_normalized(0.0),
        Err(NoteExpressionError::InvalidFrequencyRatio { .. })
    ));
    assert!(matches!(
        spec.normalized_to_hz(-440.0, 0.5),
        Err(NoteExpressionError::InvalidBaseFrequency { .. })
    ));
}

#[test]
fn non_finite_and_out_of_bounds_values_are_rejected() {
    assert_eq!(
        validate_normalized(f64::NAN),
        Err(NoteExpressionError::NonFiniteValue)
    );
    assert_eq!(
        validate_normalized(f64::INFINITY),
        Err(NoteExpressionError::NonFiniteValue)
    );
    assert!(matches!(
        validate_normalized(-0.01),
        Err(NoteExpressionError::NormalizedOutOfBounds { .. })
    ));
    assert!(matches!(
        validate_normalized(1.01),
        Err(NoteExpressionError::NormalizedOutOfBounds { .. })
    ));
}

#[test]
fn registry_validates_events_and_maintains_deterministic_digest() {
    let mut reg_a = NoteExpressionRegistry::with_defaults();
    let mut reg_b = NoteExpressionRegistry::with_defaults();
    let desc = match NoteExpressionValueDesc::continuous_full(0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };

    assert!(
        reg_a
            .register_type(NoteExpressionTypeInfo::standard_tuning())
            .is_ok()
    );
    assert!(
        reg_a
            .register_type(custom_info(100_001, "Formant", desc))
            .is_ok()
    );

    assert!(
        reg_b
            .register_type(custom_info(100_001, "Formant", desc))
            .is_ok()
    );
    assert!(
        reg_b
            .register_type(NoteExpressionTypeInfo::standard_tuning())
            .is_ok()
    );

    assert_eq!(reg_a.digest_hex(), reg_b.digest_hex());
    assert_eq!(
        reg_a.type_ids(),
        vec![NoteExpressionId(2), NoteExpressionId(100_001)]
    );
    assert!(matches!(
        reg_a.register_type(NoteExpressionTypeInfo::standard_tuning()),
        Err(NoteExpressionError::DuplicateTypeId { id: 2 })
    ));

    let events = [
        NoteExpressionEvent {
            sample_offset: 64,
            note_id: 7,
            type_id: NoteExpressionId(2),
            value: 0.55,
        },
        NoteExpressionEvent {
            sample_offset: 128,
            note_id: 7,
            type_id: NoteExpressionId(100_001),
            value: 0.75,
        },
    ];
    let validated = match reg_a.batch_validate_events(&events) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert_eq!(validated.len(), 2);
    assert!(matches!(
        validated[0].tuning_semitones,
        Some(st) if (st - 12.0).abs() < 1e-9
    ));
    assert_eq!(validated[1].tuning_semitones, None);

    assert!(reg_a.remove_type(NoteExpressionId(100_001)).is_some());
    assert!(!reg_a.associated_parameter_ids().contains(&100_001));
    assert_eq!(reg_a.len(), 1);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        NoteExpressionError::ReservedTypeId { id: 9 },
        NoteExpressionError::DuplicateTypeId { id: 2 },
        NoteExpressionError::UnknownTypeId { id: 100_005 },
        NoteExpressionError::EmptyTitle,
        NoteExpressionError::NonFiniteValue,
        NoteExpressionError::InvalidSampleOffset { offset: -1 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
