use super::{
    Drop3VoicingConfig, Drop3VoicingError, MudRiskLevel, RegisterFoldPolicy, VoicingAuditLedger,
    VoicingSpreadMode, apply_drop_transform, classify_mud_risk, compute_mud_score_permille,
    compute_voicing_metrics, default_low_interval_rules, diagnose_bass_muddiness,
    fold_note_into_register, required_min_interval, transform_chord_progression,
    transform_chord_voicing, validate_midi_notes, voice_leading_distance,
};

#[test]
fn test_drop3_basic_cmaj7_voicing() {
    let config = Drop3VoicingConfig::default();
    let res = transform_chord_voicing(&[60, 64, 67, 71], &config);
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.mode, VoicingSpreadMode::Drop3);
        assert_eq!(result.dropped_voice_indices, vec![1]);
        assert_eq!(result.output_notes.len(), 4);
        assert!(result.output_notes.iter().all(|&n| n >= 36 && n <= 84));
        assert!(result.is_mud_free);
        assert_eq!(result.mud_score_permille, 0);
    }
}

#[test]
fn test_drop2_and_drop24_transforms() {
    let drop2 = apply_drop_transform(&[60, 64, 67, 71], VoicingSpreadMode::Drop2);
    assert!(drop2.is_ok());
    if let Ok((notes, dropped)) = drop2 {
        assert_eq!(dropped, vec![2]);
        assert_eq!(notes, vec![55, 60, 64, 71]);
    }
    let drop24 = apply_drop_transform(&[60, 64, 67, 71], VoicingSpreadMode::Drop2And4);
    assert!(drop24.is_ok());
    if let Ok((notes, dropped)) = drop24 {
        assert_eq!(dropped, vec![0, 2]);
        assert_eq!(notes, vec![48, 55, 64, 71]);
    }
}

#[test]
fn test_too_few_voices_rejected_in_drop3() {
    let config = Drop3VoicingConfig::default();
    let res = transform_chord_voicing(&[60, 64, 67], &config);
    assert_eq!(
        res,
        Err(Drop3VoicingError::TooFewVoicesForDrop3 {
            actual: 3,
            required: 4
        })
    );
}

#[test]
fn test_empty_and_out_of_range_errors_are_chinese() {
    let err_empty = Drop3VoicingError::EmptyChordNotes;
    assert!(err_empty.to_string().contains("和弦音符列表"));

    let res = validate_midi_notes(&[60, 128], 8, true);
    assert_eq!(
        res,
        Err(Drop3VoicingError::NoteOutOfMidiRange { note: 128 })
    );
    if let Err(err) = res {
        assert!(err.to_string().contains("MIDI 音符编号 128"));
    }
}

#[test]
fn test_duplicate_pitch_handling() {
    let dedup = validate_midi_notes(&[60, 64, 60, 67], 8, true);
    assert_eq!(dedup, Ok(vec![60, 64, 67]));

    let strict = validate_midi_notes(&[60, 64, 60, 67], 8, false);
    assert_eq!(
        strict,
        Err(Drop3VoicingError::DuplicateVoicePitch { note: 60 })
    );
}

#[test]
fn test_bass_muddiness_diagnosis_and_resolution() {
    let config = Drop3VoicingConfig::default();
    let rules = default_low_interval_rules();
    let muddy = diagnose_bass_muddiness(&[36, 40, 43], &config, &rules);
    assert!(!muddy.is_empty());
    assert_eq!(muddy[0].risk_level, MudRiskLevel::Severe);
    assert!(compute_mud_score_permille(&muddy) > 0);

    let req = required_min_interval(34, &config, &rules);
    assert_eq!(req, 12);

    let resolved = transform_chord_voicing(&[36, 40, 43, 47], &config);
    assert!(resolved.is_ok());
    if let Ok(result) = resolved {
        assert!(
            result
                .output_notes
                .iter()
                .all(|&n| n >= config.register_low)
        );
        assert!(
            result
                .output_notes
                .iter()
                .all(|&n| n <= config.register_high)
        );
    }
}

#[test]
fn test_fold_register_policies() {
    let config = Drop3VoicingConfig {
        register_low: 48,
        register_high: 72,
        fold_policy: RegisterFoldPolicy::ClampOctave,
        ..Drop3VoicingConfig::default()
    };
    let low_adj = fold_note_into_register(24, &config);
    assert!(low_adj.is_ok());
    if let Ok(adj) = low_adj {
        assert_eq!(adj.folded_note, 48);
        assert_eq!(adj.octave_shift, 2);
    }

    let strict_cfg = Drop3VoicingConfig {
        fold_policy: RegisterFoldPolicy::StrictReject,
        ..config
    };
    let rejected = fold_note_into_register(24, &strict_cfg);
    assert_eq!(
        rejected,
        Err(Drop3VoicingError::FoldUnresolvable {
            note: 24,
            low: 48,
            high: 72
        })
    );
}

#[test]
fn test_open_spread_and_quality_metrics() {
    let config = Drop3VoicingConfig {
        mode: VoicingSpreadMode::OpenSpread,
        spread_factor_permille: 1500,
        ..Drop3VoicingConfig::default()
    };
    let res = transform_chord_voicing(&[48, 52, 55, 59], &config);
    assert!(res.is_ok());
    if let Ok(result) = res {
        let metrics = compute_voicing_metrics(&result.output_notes, &config, &result.muddy_pairs);
        assert_eq!(metrics.span_semitones, result.total_span_semitones);
        assert!(metrics.unique_pitch_classes.len() >= 3);
    }
}

#[test]
fn test_config_validation_guards() {
    let bad_bounds = Drop3VoicingConfig {
        register_low: 80,
        register_high: 40,
        ..Drop3VoicingConfig::default()
    };
    assert_eq!(
        bad_bounds.validate(),
        Err(Drop3VoicingError::InvalidRegisterBounds { low: 80, high: 40 })
    );

    let bad_spread = Drop3VoicingConfig {
        spread_factor_permille: 2500,
        ..Drop3VoicingConfig::default()
    };
    assert_eq!(
        bad_spread.validate(),
        Err(Drop3VoicingError::InvalidSpreadFactor {
            factor_permille: 2500
        })
    );
}

#[test]
fn test_progression_ledger_and_revision_monotonicity() {
    let config = Drop3VoicingConfig::default();
    let chords = vec![
        vec![60, 64, 67, 71],
        vec![62, 65, 69, 72],
        vec![55, 59, 62, 65],
    ];
    let ledger = transform_chord_progression(&chords, &config, 10);
    assert!(ledger.is_ok());
    if let Ok(mut audit) = ledger {
        assert_eq!(audit.entry_count(), 3);
        assert_eq!(
            audit.advance_revision(9),
            Err(Drop3VoicingError::SnapshotRevisionRegression {
                previous: 10,
                current: 9
            })
        );
        assert_eq!(audit.advance_revision(11), Ok(()));
    }

    let empty = transform_chord_progression(&[], &config, 1);
    assert_eq!(empty, Err(Drop3VoicingError::EmptyBatch));
}

#[test]
fn test_ledger_overwrite_keeps_counters_consistent() {
    let config = Drop3VoicingConfig::default();
    let mut ledger = VoicingAuditLedger::new(1);
    if let (Ok(first), Ok(second)) = (
        transform_chord_voicing(&[60, 64, 67, 71], &config),
        transform_chord_voicing(&[57, 60, 64, 67], &config),
    ) {
        ledger.record(0, first);
        ledger.record(0, second);
        assert_eq!(ledger.entry_count(), 1);
        assert!(ledger.mud_free_count <= 1);
    }
}

#[test]
fn test_voice_leading_distance_and_mud_classification() {
    assert_eq!(
        voice_leading_distance(&[48, 52, 55, 59], &[50, 53, 57, 60]),
        Ok(6)
    );
    assert_eq!(
        voice_leading_distance(&[48, 52, 55], &[50, 53]),
        Err(Drop3VoicingError::VoiceCountMismatch {
            expected: 3,
            actual: 2
        })
    );
    assert_eq!(classify_mud_risk(0), MudRiskLevel::Clean);
    assert_eq!(classify_mud_risk(2), MudRiskLevel::Mild);
    assert_eq!(classify_mud_risk(4), MudRiskLevel::Moderate);
    assert_eq!(classify_mud_risk(7), MudRiskLevel::Severe);
}
