use super::{
    AudioClipPitchRecord, ClipId, ClipPitchConfig, ClipPitchRegistry, FormantConstraintKind,
    ModeSwitchPolicy, PitchAlgorithmMode, PitchSpecError, TrackId,
};

fn make_record(clip_id: u64, track_id: u64, config: ClipPitchConfig) -> AudioClipPitchRecord {
    AudioClipPitchRecord {
        clip_id: ClipId(clip_id),
        track_id: TrackId(track_id),
        start_tick: 0,
        end_tick: 1920,
        sample_rate_hz: 48_000,
        config,
    }
}

#[test]
fn pitch_ratio_and_formant_ratio_math() {
    let mut cfg = ClipPitchConfig {
        semitones: 12.0,
        cents: 0.0,
        formant_preserve: false,
        formant_shift_semitones: 0.0,
        algorithm: PitchAlgorithmMode::PhaseVocoder,
    };
    assert!((cfg.pitch_ratio() - 2.0).abs() < 1e-12);
    assert!((cfg.formant_ratio() - 2.0).abs() < 1e-12);
    assert_eq!(cfg.formant_constraint(), FormantConstraintKind::Disabled);

    cfg.formant_preserve = true;
    assert!((cfg.formant_ratio() - 1.0).abs() < 1e-12);
    assert_eq!(
        cfg.formant_constraint(),
        FormantConstraintKind::PreserveAuto
    );

    cfg.formant_shift_semitones = -12.0;
    assert!((cfg.formant_ratio() - 0.5).abs() < 1e-12);
    assert_eq!(
        cfg.formant_constraint(),
        FormantConstraintKind::ManualOffset
    );
}

#[test]
fn validate_rejects_invalid_and_non_finite_values() {
    let bad_nan = ClipPitchConfig {
        semitones: f64::NAN,
        ..ClipPitchConfig::default()
    };
    assert_eq!(
        bad_nan.validate(),
        Err(PitchSpecError::NonFiniteParameter("semitones"))
    );

    let bad_inf = ClipPitchConfig {
        cents: f64::INFINITY,
        ..ClipPitchConfig::default()
    };
    assert_eq!(
        bad_inf.validate(),
        Err(PitchSpecError::NonFiniteParameter("cents"))
    );

    let bad_shift_inf = ClipPitchConfig {
        formant_preserve: true,
        formant_shift_semitones: f64::NEG_INFINITY,
        ..ClipPitchConfig::default()
    };
    assert_eq!(
        bad_shift_inf.validate(),
        Err(PitchSpecError::NonFiniteParameter(
            "formant_shift_semitones"
        ))
    );

    let bad_range = ClipPitchConfig {
        semitones: 15.0,
        algorithm: PitchAlgorithmMode::TapeResample,
        ..ClipPitchConfig::default()
    };
    assert!(matches!(
        bad_range.validate(),
        Err(PitchSpecError::SemitoneOutOfRange { .. })
    ));

    let bad_cents = ClipPitchConfig {
        cents: 101.0,
        ..ClipPitchConfig::default()
    };
    assert!(matches!(
        bad_cents.validate(),
        Err(PitchSpecError::CentsOutOfRange { .. })
    ));

    let bad_formant_mode = ClipPitchConfig {
        formant_preserve: true,
        algorithm: PitchAlgorithmMode::GranularTransient,
        ..ClipPitchConfig::default()
    };
    assert!(matches!(
        bad_formant_mode.validate(),
        Err(PitchSpecError::FormantUnsupportedByMode { .. })
    ));

    let bad_shift_when_off = ClipPitchConfig {
        formant_preserve: false,
        formant_shift_semitones: 2.0,
        ..ClipPitchConfig::default()
    };
    assert_eq!(
        bad_shift_when_off.validate(),
        Err(PitchSpecError::FormantShiftDisabled)
    );

    let bad_shift_range = ClipPitchConfig {
        formant_preserve: true,
        formant_shift_semitones: 13.0,
        ..ClipPitchConfig::default()
    };
    assert!(matches!(
        bad_shift_range.validate(),
        Err(PitchSpecError::FormantShiftOutOfRange { .. })
    ));
}

#[test]
fn mode_switch_strict_reject_and_auto_adapt_boundaries() {
    let mut reg = ClipPitchRegistry::new();
    let cfg = ClipPitchConfig {
        semitones: 16.0,
        cents: 25.0,
        formant_preserve: true,
        formant_shift_semitones: -3.5,
        algorithm: PitchAlgorithmMode::HarmonicFormant,
    };
    assert!(reg.register_clip(make_record(1, 10, cfg)).is_ok());
    let rev = reg.revision();

    let strict_err = reg.switch_algorithm(
        ClipId(1),
        PitchAlgorithmMode::TapeResample,
        ModeSwitchPolicy::StrictReject,
        rev,
    );
    assert!(matches!(
        strict_err,
        Err(PitchSpecError::SemitoneOutOfRange { .. })
    ));
    assert_eq!(reg.revision(), rev);
    assert!(reg.audit_log().is_empty());

    let plan_res = reg.switch_algorithm(
        ClipId(1),
        PitchAlgorithmMode::TapeResample,
        ModeSwitchPolicy::AutoAdapt,
        rev,
    );
    let Ok(plan) = plan_res else {
        assert!(plan_res.is_ok());
        return;
    };
    assert!(plan.semitones_clamped);
    assert!(plan.formant_disabled);
    assert!(plan.formant_shift_reset);
    assert_eq!(plan.adapted_config.semitones, 12.0);
    assert!(!plan.adapted_config.formant_preserve);
    assert_eq!(plan.adapted_config.formant_shift_semitones, 0.0);
    assert_eq!(plan.estimated_latency_samples, 0);
    assert_eq!(plan.latency_delta_samples, -768);
    assert_eq!(reg.audit_log().len(), 1);
}

#[test]
fn undo_redo_restores_exact_previous_config() {
    let mut reg = ClipPitchRegistry::new();
    let initial = ClipPitchConfig::default();
    assert!(reg.register_clip(make_record(2, 10, initial)).is_ok());

    let r1 = reg.revision();
    let r2 = reg.set_semitones(ClipId(2), 5.0, -15.0, r1);
    let Ok(r2) = r2 else {
        assert!(r2.is_ok());
        return;
    };

    let r3 = reg.set_formant_preserve(ClipId(2), true, 2.0, r2);
    let Ok(r3) = r3 else {
        assert!(r3.is_ok());
        return;
    };
    assert!(r3 > r2);

    assert!(reg.undo().is_ok());
    let after_first_undo = reg.get_clip(ClipId(2)).map(|c| c.config);
    assert_eq!(
        after_first_undo,
        Some(ClipPitchConfig {
            semitones: 5.0,
            cents: -15.0,
            ..initial
        })
    );

    assert!(reg.undo().is_ok());
    let after_second_undo = reg.get_clip(ClipId(2)).map(|c| c.config);
    assert_eq!(after_second_undo, Some(initial));

    assert_eq!(reg.undo(), Err(PitchSpecError::NothingToUndo));
    assert!(reg.redo().is_ok());
    assert!(reg.redo().is_ok());
    assert_eq!(reg.redo(), Err(PitchSpecError::NothingToRedo));
}

#[test]
fn preview_commit_cancel_and_revision_guards() {
    let mut reg = ClipPitchRegistry::new();
    assert!(
        reg.register_clip(make_record(3, 20, ClipPitchConfig::default()))
            .is_ok()
    );
    let rev = reg.revision();

    assert!(reg.begin_preview(ClipId(3), rev).is_ok());
    assert_eq!(
        reg.set_semitones(ClipId(3), 1.0, 0.0, rev),
        Err(PitchSpecError::TransactionActive)
    );
    assert!(reg.cancel_preview().is_ok());
    assert_eq!(
        reg.cancel_preview(),
        Err(PitchSpecError::NoActiveTransaction)
    );
    assert_eq!(reg.revision(), rev);

    assert!(reg.begin_preview(ClipId(3), rev).is_ok());
    let staged = ClipPitchConfig {
        semitones: -4.0,
        cents: 10.0,
        formant_preserve: true,
        formant_shift_semitones: 1.5,
        algorithm: PitchAlgorithmMode::HarmonicFormant,
    };
    assert!(reg.update_preview(staged).is_ok());
    let next_rev = reg.commit_preview("预览确认变调");
    assert!(next_rev.is_ok());
    assert_eq!(reg.get_clip(ClipId(3)).map(|c| c.config), Some(staged));
    assert_eq!(
        reg.set_semitones(ClipId(3), 2.0, 0.0, rev),
        Err(PitchSpecError::RevisionConflict {
            expected: rev,
            actual: rev + 1,
        })
    );
}

#[test]
fn track_protection_capacity_and_latency_aggregation() {
    let mut reg = ClipPitchRegistry::with_max_clips_per_track(2);
    assert!(
        reg.register_clip(make_record(
            10,
            100,
            ClipPitchConfig {
                algorithm: PitchAlgorithmMode::HarmonicFormant,
                ..ClipPitchConfig::default()
            }
        ))
        .is_ok()
    );
    assert!(
        reg.register_clip(make_record(
            11,
            100,
            ClipPitchConfig {
                algorithm: PitchAlgorithmMode::PhaseVocoder,
                ..ClipPitchConfig::default()
            }
        ))
        .is_ok()
    );
    assert_eq!(
        reg.register_clip(make_record(12, 100, ClipPitchConfig::default())),
        Err(PitchSpecError::MaxClipsPerTrackExceeded {
            track_id: TrackId(100),
            limit: 2,
        })
    );
    assert_eq!(reg.total_latency_samples_for_track(TrackId(100)), 1152);

    assert!(reg.protect_track(TrackId(100)).is_ok());
    assert!(reg.is_track_protected(TrackId(100)));
    assert_eq!(
        reg.set_semitones(ClipId(10), 2.0, 0.0, reg.revision()),
        Err(PitchSpecError::TrackProtected(TrackId(100)))
    );
    assert!(reg.unprotect_track(TrackId(100)).is_ok());
    assert!(!reg.is_track_protected(TrackId(100)));
}

#[test]
fn error_messages_are_simplified_chinese_without_empty_text() {
    let samples = [
        PitchSpecError::InvalidClipId,
        PitchSpecError::InvalidTrackId,
        PitchSpecError::ClipNotFound(ClipId(7)),
        PitchSpecError::DuplicateClipId(ClipId(7)),
        PitchSpecError::TrackProtected(TrackId(3)),
        PitchSpecError::FormantShiftDisabled,
        PitchSpecError::SampleRateInvalid(0),
        PitchSpecError::TransactionActive,
        PitchSpecError::NoActiveTransaction,
        PitchSpecError::NothingToUndo,
        PitchSpecError::NothingToRedo,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
