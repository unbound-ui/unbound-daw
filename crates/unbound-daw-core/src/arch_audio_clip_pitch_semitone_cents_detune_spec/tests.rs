use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_pitch_offset_basic_and_normalization() {
    let zero = PitchOffset::zero();
    assert!(zero.is_zero());
    assert!(!zero.is_octave_multiple());
    assert!(approx_eq(zero.pitch_ratio(), 1.0, 1e-12));

    let octave_up = match PitchOffset::new(12, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(octave_up.is_octave_multiple());
    assert_eq!(octave_up.total_cents(), 1200);
    assert!(approx_eq(octave_up.pitch_ratio(), 2.0, 1e-9));

    let freq = match octave_up.frequency_hz(440.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(freq, 880.0, 1e-9));

    let unnorm = match PitchOffset::new(1, 100) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let norm = unnorm.normalized();
    assert_eq!(norm.semitones, 2);
    assert_eq!(norm.cents, 0);

    let from_total = match PitchOffset::from_total_cents(-350) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(from_total.semitones, -3);
    assert_eq!(from_total.cents, -50);
    assert_eq!(from_total.negated().total_cents(), 350);
}

#[test]
fn test_pitch_offset_validation_errors() {
    assert!(matches!(
        PitchOffset::new(49, 0),
        Err(PitchSpecError::InvalidSemitones(49))
    ));
    assert!(matches!(
        PitchOffset::new(-49, 0),
        Err(PitchSpecError::InvalidSemitones(-49))
    ));
    assert!(matches!(
        PitchOffset::new(0, 101),
        Err(PitchSpecError::InvalidCents(101))
    ));
    assert!(matches!(
        PitchOffset::new(0, -101),
        Err(PitchSpecError::InvalidCents(-101))
    ));
    assert!(matches!(
        PitchOffset::new(48, 50),
        Err(PitchSpecError::TotalShiftOutOfRange(4850))
    ));
    assert!(matches!(
        PitchOffset::from_total_cents(-4801),
        Err(PitchSpecError::TotalShiftOutOfRange(-4801))
    ));
    assert!(PitchOffset::new(0, 0).err().is_none());
}

#[test]
fn test_formant_policy_validation_and_ratios() {
    let disabled = FormantPolicy::disabled();
    assert!(disabled.validate(PitchAlgorithm::Resample).is_ok());
    assert!(approx_eq(disabled.effective_formant_ratio(1200), 2.0, 1e-9));

    let preserve = FormantPolicy::preserve_default();
    assert!(preserve.validate(PitchAlgorithm::Resample).is_err());
    assert!(preserve.validate(PitchAlgorithm::SpectralEnvelope).is_ok());
    assert!(approx_eq(preserve.effective_formant_ratio(1200), 1.0, 1e-9));

    let indep = match FormantPolicy::independent(1200, 10_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(indep.effective_formant_ratio(0), 2.0, 1e-9));

    let bad_disabled = FormantPolicy {
        mode: FormantPreservationMode::Disabled,
        shift_cents: 100,
        strength_bps: 0,
        preserve_transients: true,
        low_freq_protect_hz: 0,
    };
    assert!(matches!(
        bad_disabled.validate(PitchAlgorithm::PhaseVocoder),
        Err(PitchSpecError::InvalidPolicyCombination(_))
    ));

    let bad_strength = FormantPolicy {
        mode: FormantPreservationMode::Auto,
        shift_cents: 0,
        strength_bps: 10_001,
        preserve_transients: true,
        low_freq_protect_hz: 100,
    };
    assert!(matches!(
        bad_strength.validate(PitchAlgorithm::PhaseVocoder),
        Err(PitchSpecError::InvalidFormantStrengthBps(10_001))
    ));

    let bad_low_freq = FormantPolicy {
        mode: FormantPreservationMode::Auto,
        shift_cents: 0,
        strength_bps: 5_000,
        preserve_transients: true,
        low_freq_protect_hz: 1_500,
    };
    assert!(matches!(
        bad_low_freq.validate(PitchAlgorithm::PhaseVocoder),
        Err(PitchSpecError::InvalidLowFreqProtectHz(1_500))
    ));
}

#[test]
fn test_clip_pitch_range_and_metadata() {
    let range = match ClipPitchRange::new(0, 48_000, 48_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(range.frame_count(), 48_000);
    assert!(approx_eq(range.duration_seconds(), 1.0, 1e-12));

    assert!(matches!(
        ClipPitchRange::new(100, 100, 48_000),
        Err(PitchSpecError::InvalidFrameRange)
    ));
    assert!(matches!(
        ClipPitchRange::new(0, 100, 1_000),
        Err(PitchSpecError::InvalidSampleRateHz(1_000))
    ));

    let offset = match PitchOffset::new(3, 50) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut meta = match AudioClipPitchMetadata::new(
        "vocal_lead_01",
        offset,
        PitchAlgorithm::ElastiquePro,
        FormantPolicy::preserve_default(),
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(meta.add_tag("vocal").is_ok());
    assert!(meta.add_tag("   ").is_err());
    assert!(meta.remove_tag("vocal"));
    assert!(approx_eq(meta.effective_formant_ratio(), 1.0, 1e-9));
    assert!(meta.effective_pitch_ratio() > 1.2);

    let meta = match meta.with_range(range) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(meta.range.is_some());
    assert!(meta.with_reference_pitch_hz(f64::NAN).is_err());
}

#[test]
fn test_registry_lifecycle_audit_and_tag_transpose() {
    let mut registry = AudioClipPitchRegistry::new();
    let base_offset = match PitchOffset::new(2, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut vocal = match AudioClipPitchMetadata::new(
        "clip_vocal",
        base_offset,
        PitchAlgorithm::SpectralEnvelope,
        FormantPolicy::preserve_default(),
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(vocal.add_tag("lead").is_ok());

    let mut locked_bass = match AudioClipPitchMetadata::new(
        "clip_bass",
        PitchOffset::zero(),
        PitchAlgorithm::PhaseVocoder,
        FormantPolicy::auto_default(),
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(locked_bass.add_tag("lead").is_ok());
    locked_bass = locked_bass.with_locked(true);

    assert!(registry.register(vocal.clone()).is_ok());
    assert!(matches!(
        registry.register(vocal),
        Err(PitchSpecError::DuplicateClipId(_))
    ));
    assert!(registry.register(locked_bass).is_ok());
    assert_eq!(registry.total_count(), 2);
    assert_eq!(registry.active_modified_count(), 1);

    let delta = match PitchOffset::new(-1, -25) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let count = match registry.transpose_by_tag("lead", delta, "副歌降调微调") {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(count, 1);

    let updated = match registry.get("clip_vocal") {
        Some(v) => v,
        None => return assert!(false, "未找到 clip_vocal"),
    };
    assert_eq!(updated.offset.total_cents(), 75);
    assert_eq!(updated.revision, 2);

    assert!(matches!(
        registry.update_offset("clip_bass", delta, "尝试修改锁定片段"),
        Err(PitchSpecError::ClipLocked(_))
    ));
    assert!(matches!(
        registry.update_algorithm("clip_vocal", PitchAlgorithm::Resample, "切换算法"),
        Err(PitchSpecError::InvalidPolicyCombination(_))
    ));

    assert!(
        registry
            .update_formant_policy("clip_vocal", FormantPolicy::disabled(), "先禁用共振峰保持")
            .is_ok()
    );
    assert!(
        registry
            .update_algorithm("clip_vocal", PitchAlgorithm::Resample, "切换为重采样")
            .is_ok()
    );

    assert!(registry.reset_clip_pitch("clip_vocal", "归零音高").is_ok());
    assert_eq!(registry.active_modified_count(), 0);
    assert_eq!(registry.audit_entries().len(), 6);
    assert_eq!(
        registry.clips_by_algorithm(PitchAlgorithm::Resample).len(),
        1
    );
    assert_eq!(
        registry
            .clips_by_formant_mode(FormantPreservationMode::Auto)
            .len(),
        1
    );
    assert_eq!(registry.clips_with_tag("lead").len(), 2);

    assert!(registry.remove("clip_bass").is_ok());
    assert_eq!(registry.total_count(), 1);
}

#[test]
fn test_snapshot_export_import_and_helpers() {
    let mut registry = match AudioClipPitchRegistry::with_reference_pitch(442.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let meta = match AudioClipPitchMetadata::new(
        "synth_pad",
        PitchOffset::zero(),
        PitchAlgorithm::Granular,
        FormantPolicy::auto_default(),
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(registry.register(meta).is_ok());

    let snapshot = registry.export_snapshot();
    assert_eq!(snapshot.version, 1);
    assert!(approx_eq(snapshot.default_reference_pitch_hz, 442.0, 1e-12));

    let mut target = AudioClipPitchRegistry::new();
    let imported = match target.import_snapshot(snapshot.clone()) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(imported, 1);
    assert!(approx_eq(target.default_reference_pitch_hz(), 442.0, 1e-12));

    let mut bad_snapshot = snapshot;
    bad_snapshot.version = 99;
    assert!(matches!(
        target.import_snapshot(bad_snapshot),
        Err(PitchSpecError::InvalidSnapshotVersion(99))
    ));

    let ratio = match semitones_cents_to_ratio(7, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let cents = match ratio_to_total_cents(ratio) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(cents, 700);
    assert!(ratio_to_total_cents(0.0).is_err());
    assert!(ratio_to_total_cents(-1.0).is_err());

    let dev = match hz_to_cents_deviation(440.0 * 2.0_f64.powf(0.25), 440.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(dev, 300.0, 1e-6));
    assert!(approx_eq(default_reference_pitch_hz(), 440.0, 1e-12));

    assert_eq!(recommend_algorithm(0, true), PitchAlgorithm::Resample);
    assert_eq!(
        recommend_algorithm(300, true),
        PitchAlgorithm::SpectralEnvelope
    );
    assert_eq!(
        recommend_algorithm(-1200, true),
        PitchAlgorithm::ElastiquePro
    );
    assert_eq!(recommend_algorithm(50, false), PitchAlgorithm::PhaseVocoder);
    assert_eq!(
        recommend_formant_policy(0, false).mode,
        FormantPreservationMode::Disabled
    );
    assert_eq!(
        recommend_formant_policy(150, false).mode,
        FormantPreservationMode::Auto
    );
    assert_eq!(
        recommend_formant_policy(500, true).mode,
        FormantPreservationMode::Preserve
    );

    let err_msg = PitchSpecError::EmptyClipId.to_string();
    assert!(err_msg.contains("音频片段"));
}
