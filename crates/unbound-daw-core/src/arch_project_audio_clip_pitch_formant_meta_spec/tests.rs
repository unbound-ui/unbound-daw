use super::*;

fn sample_meta(clip_id: &str, source_id: &str) -> AudioClipPitchFormantMeta {
    AudioClipPitchFormantMeta::new(clip_id, source_id)
}

#[test]
fn test_default_meta_validation_and_ratio() {
    let mut meta = sample_meta("clip_vocal_01", "asset_take_01");
    assert_eq!(meta.validate(), Ok(()));
    assert!((meta.total_shift_semitones() - 0.0).abs() < 1e-9);
    assert!((meta.pitch_ratio() - 1.0).abs() < 1e-9);

    meta.transpose_semitones = 12;
    assert!((meta.pitch_ratio() - 2.0).abs() < 1e-9);

    meta.transpose_semitones = -12;
    meta.fine_tune_cents = 0;
    assert!((meta.pitch_ratio() - 0.5).abs() < 1e-9);

    meta.enabled = false;
    assert!((meta.total_shift_semitones() - 0.0).abs() < 1e-9);
}

#[test]
fn test_validation_rejects_out_of_range_and_varispeed_formant() {
    let mut meta = sample_meta("", "asset_1");
    assert_eq!(meta.validate(), Err(ClipPitchValidationError::EmptyClipId));

    meta.clip_id = "clip_1".to_owned();
    meta.source_asset_id = "  ".to_owned();
    assert_eq!(
        meta.validate(),
        Err(ClipPitchValidationError::EmptySourceId)
    );

    meta.source_asset_id = "asset_1".to_owned();
    meta.transpose_semitones = 60;
    assert_eq!(
        meta.validate(),
        Err(ClipPitchValidationError::SemitonesOutOfRange { semitones: 60 })
    );

    meta.transpose_semitones = 5;
    meta.fine_tune_cents = 150;
    assert_eq!(
        meta.validate(),
        Err(ClipPitchValidationError::FineTuneCentsOutOfRange { cents: 150 })
    );

    meta.fine_tune_cents = 0;
    meta.engine.algorithm = PitchShiftAlgorithm::ResampleVarispeed;
    assert_eq!(
        meta.validate(),
        Err(ClipPitchValidationError::VarispeedDisallowsFormantPreservation)
    );

    meta.formant = FormantProfile::default_disabled();
    assert_eq!(meta.validate(), Ok(()));

    meta.formant.shift_semitones = 2.5;
    assert_eq!(
        meta.validate(),
        Err(ClipPitchValidationError::FormantDisabledWithManualShift)
    );
}

#[test]
fn test_engine_config_validation_and_latency() {
    let mut cfg = PitchEngineConfig::recommended_for_vocal(48000);
    assert_eq!(cfg.validate(), Ok(()));
    assert!(cfg.estimated_latency_ms() > 0.0);

    cfg.algorithm = PitchShiftAlgorithm::ResampleVarispeed;
    assert!((cfg.estimated_latency_ms() - 0.0).abs() < 1e-9);

    cfg.window_size_samples = 1500;
    assert_eq!(
        cfg.validate(),
        Err(ClipPitchValidationError::InvalidWindowSize {
            window_samples: 1500
        })
    );

    cfg.window_size_samples = 2048;
    cfg.overlap_factor = 3;
    assert_eq!(
        cfg.validate(),
        Err(ClipPitchValidationError::InvalidOverlapFactor { overlap_factor: 3 })
    );

    cfg.overlap_factor = 4;
    cfg.sample_rate_hz = 4000;
    assert_eq!(
        cfg.validate(),
        Err(ClipPitchValidationError::InvalidSampleRate {
            sample_rate_hz: 4000
        })
    );
}

#[test]
fn test_formant_effective_shift_modes() {
    let mut profile = FormantProfile::default_preserve();
    profile.shift_semitones = 1.5;
    assert!((profile.effective_shift_semitones(7.0) - 1.5).abs() < 1e-9);

    profile.mode = FormantPreservationMode::AdaptiveVocal;
    profile.preserve_ratio = 0.75;
    profile.shift_semitones = 0.0;
    assert!((profile.effective_shift_semitones(8.0) - 2.0).abs() < 1e-9);

    profile.mode = FormantPreservationMode::Disabled;
    profile.preserve_ratio = 0.0;
    assert!((profile.effective_shift_semitones(5.0) - 5.0).abs() < 1e-9);
    assert!(!profile.is_protected());
}

#[test]
fn test_envelope_interpolation_and_step() {
    let mut meta = sample_meta("clip_env_01", "asset_env");
    meta.transpose_semitones = 2;
    meta.envelope.enabled = true;
    assert_eq!(
        meta.envelope
            .upsert_point(PitchEnvelopePoint::new(100, 0.0, 0.0, true)),
        Ok(None)
    );
    assert_eq!(
        meta.envelope
            .upsert_point(PitchEnvelopePoint::new(300, 4.0, -2.0, true)),
        Ok(None)
    );
    assert_eq!(
        meta.envelope
            .upsert_point(PitchEnvelopePoint::new(500, 1.0, 1.0, false)),
        Ok(None)
    );

    assert!((meta.effective_pitch_shift_at_tick(0) - 2.0).abs() < 1e-9);
    assert!((meta.effective_pitch_shift_at_tick(200) - 4.0).abs() < 1e-9);
    assert!((meta.effective_formant_shift_at_tick(200) - (-1.0)).abs() < 1e-9);
    assert!((meta.effective_pitch_shift_at_tick(600) - 3.0).abs() < 1e-9);

    assert_eq!(
        meta.envelope
            .upsert_point(PitchEnvelopePoint::new(700, 99.0, 0.0, true)),
        Err(ClipPitchValidationError::InvalidEnvelopeShift { semitones: 99.0 })
    );
}

#[test]
fn test_registry_lifecycle_revision_and_audit() {
    let mut reg = PitchFormantMetaRegistry::new();
    assert!(reg.is_empty());

    let mut m1 = sample_meta("clip_a", "src_1");
    assert_eq!(m1.add_tag("vocal"), Ok(true));
    assert_eq!(m1.add_tag("lead"), Ok(true));
    assert_eq!(m1.add_tag("vocal"), Ok(false));
    assert_eq!(m1.add_tag("   "), Err(ClipPitchValidationError::EmptyTag));

    let mut m2 = sample_meta("clip_b", "src_1");
    m2.transpose_semitones = -4;
    m2.engine.algorithm = PitchShiftAlgorithm::RubberBand;
    m2.envelope.enabled = true;
    assert_eq!(
        m2.envelope
            .upsert_point(PitchEnvelopePoint::new(0, 1.0, 0.0, true)),
        Ok(None)
    );

    assert_eq!(reg.register(m1.clone()), Ok(()));
    assert_eq!(
        reg.register(m1),
        Err(ClipPitchValidationError::DuplicateClipId {
            clip_id: "clip_a".to_owned()
        })
    );
    assert_eq!(reg.register(m2), Ok(()));
    assert_eq!(reg.len(), 2);

    assert_eq!(reg.apply_transpose_delta("clip_a", 1, 5, 1000), Ok(5));
    assert_eq!(
        reg.apply_transpose_delta("clip_a", 1, 2, 1001),
        Err(ClipPitchValidationError::InvalidRevision {
            expected: 1,
            actual: 2
        })
    );

    let info = DetectedPitchInfo {
        root_midi_note: 69,
        fundamental_hz: 440.0,
        confidence: 0.94,
        key_label: "A minor".to_owned(),
        is_monophonic: true,
        analyzed_at_epoch_ms: 1010,
    };
    assert_eq!(reg.record_analysis_result("clip_a", info, 1010), Ok(()));

    let tags = reg.clips_by_tag("vocal");
    assert_eq!(tags.len(), 1);
    assert!(tags.contains("clip_a"));

    let report = reg.audit_report();
    assert_eq!(report.total_clips, 2);
    assert_eq!(report.enabled_clips, 2);
    assert_eq!(report.formant_protected_clips, 2);
    assert_eq!(report.analyzed_clips, 1);
    assert_eq!(report.stale_clips, 0);
    assert_eq!(report.envelope_active_clips, 1);
    assert!((report.max_abs_shift_semitones - 5.0).abs() < 1e-9);
    assert_eq!(
        report
            .algorithm_counts
            .get(&PitchShiftAlgorithm::ElasticPro),
        Some(&1)
    );
    assert_eq!(
        report
            .algorithm_counts
            .get(&PitchShiftAlgorithm::RubberBand),
        Some(&1)
    );

    let marked = reg.mark_source_stale("src_1", 2000);
    assert_eq!(marked, 2);
    assert_eq!(reg.clips_requiring_analysis().len(), 2);

    assert!(reg.remove("clip_b").is_ok());
    assert_eq!(
        reg.remove("clip_b"),
        Err(ClipPitchValidationError::ClipNotFound {
            clip_id: "clip_b".to_owned()
        })
    );
}

#[test]
fn test_error_messages_are_chinese() {
    let err = ClipPitchValidationError::VarispeedDisallowsFormantPreservation;
    let msg = err.to_string();
    assert!(msg.contains("变速重采样"));
    assert!(msg.contains("共振峰保护"));

    let err2 = ClipPitchValidationError::SemitonesOutOfRange { semitones: 72 };
    assert!(err2.to_string().contains("移调半音数"));
}
