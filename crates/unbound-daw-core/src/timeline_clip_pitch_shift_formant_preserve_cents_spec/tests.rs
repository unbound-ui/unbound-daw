use super::*;

#[test]
fn default_spec_is_valid_identity() {
    let spec = PitchShiftSpec::default();
    assert!(spec.validate().is_ok());
    assert!(spec.is_identity());
    assert!((spec.total_cents() - 0.0).abs() < 1e-9);
    assert!((spec.pitch_ratio() - 1.0).abs() < 1e-9);
    assert!((spec.effective_formant_ratio() - 1.0).abs() < 1e-9);
    assert_eq!(spec.algorithmic_latency_samples(48_000), Ok(0));
    assert_eq!(spec.compute_smear_risk().level, SmearRiskLevel::Low);
}

#[test]
fn ratio_conversion_and_cents_normalization_roundtrip() {
    let ratio = 2.0_f64.powf(735.0 / 1200.0);
    let spec = PitchShiftSpec::from_ratio(ratio, PitchShiftAlgorithm::ElastiquePro);
    assert!(spec.is_ok());
    if let Ok(parsed) = spec {
        assert_eq!(parsed.semitones, 7);
        assert!((parsed.cents_fine - 35.0).abs() < 1e-6);
        assert!((parsed.pitch_ratio() - ratio).abs() < 1e-9);
    }

    let unnormalized = PitchShiftSpec {
        semitones: 2,
        cents_fine: 85.0,
        ..PitchShiftSpec::default()
    };
    let normalized = unnormalized.normalized_cents();
    assert!(normalized.is_ok());
    if let Ok(n) = normalized {
        assert_eq!(n.semitones, 3);
        assert!((n.cents_fine - (-15.0)).abs() < 1e-9);
        assert!((n.total_cents() - 285.0).abs() < 1e-9);
    }
}

#[test]
fn validation_rejects_out_of_range_and_non_finite_parameters() {
    let nan_spec = PitchShiftSpec {
        cents_fine: f64::NAN,
        ..PitchShiftSpec::default()
    };
    assert!(nan_spec.validate().is_err());

    let bad_total = PitchShiftSpec {
        semitones: 36,
        cents_fine: 10.0,
        ..PitchShiftSpec::default()
    };
    let err = bad_total.validate();
    assert!(matches!(
        err,
        Err(PitchShiftSpecError::TotalShiftOutOfRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("音分"));
    }

    let bad_formant = PitchShiftSpec {
        formant_preserve_coeff: 1.2,
        ..PitchShiftSpec::default()
    };
    assert!(matches!(
        bad_formant.validate(),
        Err(PitchShiftSpecError::FormantPreserveOutOfRange { .. })
    ));

    let bad_fft = PitchShiftSpec {
        fft_size: 1500,
        ..PitchShiftSpec::default()
    };
    assert!(matches!(
        bad_fft.validate(),
        Err(PitchShiftSpecError::FftSizeUnsupported { size: 1500 })
    ));

    assert!(matches!(
        PitchShiftSpec::from_ratio(16.0, PitchShiftAlgorithm::PhaseVocoder),
        Err(PitchShiftSpecError::PitchRatioOutOfRange { .. })
    ));
}

#[test]
fn formant_preserve_coeff_controls_envelope_ratio() {
    let preserved = PitchShiftSpec {
        semitones: 12,
        algorithm: PitchShiftAlgorithm::ElastiquePro,
        formant_preserve_coeff: 1.0,
        ..PitchShiftSpec::default()
    };
    assert!((preserved.effective_formant_ratio() - 1.0).abs() < 1e-9);

    let unpreserved = PitchShiftSpec {
        semitones: 12,
        algorithm: PitchShiftAlgorithm::ElastiquePro,
        formant_preserve_coeff: 0.0,
        ..PitchShiftSpec::default()
    };
    assert!((unpreserved.effective_formant_ratio() - 2.0).abs() < 1e-9);

    let unsupported = PitchShiftSpec {
        semitones: 12,
        algorithm: PitchShiftAlgorithm::PhaseVocoder,
        formant_preserve_coeff: 1.0,
        ..PitchShiftSpec::default()
    };
    assert!((unsupported.effective_formant_ratio() - 2.0).abs() < 1e-9);
    let warnings = unsupported.detect_warnings(48_000);
    assert!(warnings.contains(&PitchShiftWarning::FormantPreserveUnsupported));
}

#[test]
fn transient_guard_reduces_estimated_smear() {
    let unguarded = PitchShiftSpec {
        semitones: 7,
        transient_mode: TransientProtectMode::Off,
        fft_size: 4096,
        ..PitchShiftSpec::default()
    };
    let guarded = PitchShiftSpec {
        semitones: 7,
        transient_mode: TransientProtectMode::HybridBypass,
        transient_sensitivity: 0.9,
        transient_bypass_smear_guard: true,
        fft_size: 4096,
        ..PitchShiftSpec::default()
    };

    let plan_off = unguarded.evaluate_transient_plan(48_000);
    let plan_on = guarded.evaluate_transient_plan(48_000);
    assert!(plan_off.is_ok() && plan_on.is_ok());
    if let (Ok(off), Ok(on)) = (plan_off, plan_on) {
        assert!(on.estimated_smear_ms < off.estimated_smear_ms);
        assert!(on.reset_phase_on_peak);
        assert!(!off.reset_phase_on_peak);
    }

    assert!(guarded.compute_smear_risk().score < unguarded.compute_smear_risk().score);
    let warnings = unguarded.detect_warnings(48_000);
    assert!(warnings.contains(&PitchShiftWarning::TransientGuardDisabledOnShift));
}

#[test]
fn latency_computation_respects_sample_rate_and_algorithm() {
    let vocal = PitchShiftSpec {
        semitones: 3,
        ..PitchShiftPreset::NaturalVocal.to_spec()
    };
    let mono = PitchShiftSpec {
        semitones: -12,
        ..PitchShiftPreset::SubOctaveBass.to_spec()
    };

    let vocal_ms = vocal.algorithmic_latency_ms(48_000);
    let mono_ms = mono.algorithmic_latency_ms(48_000);
    assert!(vocal_ms.is_ok() && mono_ms.is_ok());
    if let (Ok(v), Ok(m)) = (vocal_ms, mono_ms) {
        assert!(v > m);
    }
    assert!(matches!(
        vocal.algorithmic_latency_ms(4000),
        Err(PitchShiftSpecError::SampleRateInvalid { .. })
    ));
}

#[test]
fn all_presets_pass_validation_and_have_zh_labels() {
    let presets = [
        PitchShiftPreset::NaturalVocal,
        PitchShiftPreset::TightPercussion,
        PitchShiftPreset::HarmonicPad,
        PitchShiftPreset::FormantCharacterUp,
        PitchShiftPreset::SubOctaveBass,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        let spec = preset.to_spec();
        assert!(spec.validate().is_ok());
        assert!(!spec.algorithm.label_zh().is_empty());
        assert!(!spec.formant_method.label_zh().is_empty());
        assert!(!spec.transient_mode.label_zh().is_empty());
        assert!(!spec.phase_lock_mode.label_zh().is_empty());
    }
}

#[test]
fn registry_batch_transpose_is_atomic_and_audits_deterministically() {
    let mut registry = ClipPitchSpecRegistry::new();
    assert!(registry.is_empty());

    let e1 = ClipPitchEntry {
        clip_id: 10,
        track_id: 1,
        start_tick: 0,
        end_tick: 1920,
        spec: PitchShiftSpec::default(),
    };
    let e2 = ClipPitchEntry {
        clip_id: 20,
        track_id: 2,
        start_tick: 1920,
        end_tick: 3840,
        spec: PitchShiftSpec {
            semitones: 24,
            transient_mode: TransientProtectMode::Off,
            phase_lock_mode: PhaseLockMode::None,
            formant_preserve_coeff: 0.0,
            fft_size: 8192,
            ..PitchShiftSpec::default()
        },
    };
    assert!(registry.insert(e1).is_ok());
    assert!(registry.insert(e2).is_ok());
    assert_eq!(registry.len(), 2);

    let failed = registry.batch_transpose_cents(&[10, 20], 1300.0);
    assert!(matches!(
        failed,
        Err(PitchShiftSpecError::TotalShiftOutOfRange { .. })
    ));
    if let Some(c10) = registry.get(10) {
        assert!((c10.spec.total_cents() - 0.0).abs() < 1e-9);
    }

    let ok = registry.batch_transpose_cents(&[10, 20], 50.0);
    assert_eq!(ok, Ok(2));
    if let Some(c10) = registry.get(10) {
        assert!((c10.spec.total_cents() - 50.0).abs() < 1e-9);
    }

    let audit = registry.audit_all(48_000);
    assert!(audit.is_ok());
    if let Ok(report) = audit {
        assert_eq!(report.clip_count, 2);
        assert_eq!(report.active_shift_count, 2);
        assert_eq!(report.identity_count, 0);
        assert!(report.max_abs_cents >= 2450.0);
        assert!(report.high_risk_clips.contains(&20));
    }

    registry.reset_all();
    let after_reset = registry.audit_all(48_000);
    assert!(after_reset.is_ok());
    if let Ok(report) = after_reset {
        assert_eq!(report.identity_count, 2);
        assert_eq!(report.active_shift_count, 0);
        assert!(report.high_risk_clips.is_empty());
    }
}

#[test]
fn registry_rejects_invalid_range_duplicates_and_empty_batch() {
    let mut registry = ClipPitchSpecRegistry::new();
    let bad_range = ClipPitchEntry {
        clip_id: 1,
        track_id: 1,
        start_tick: 100,
        end_tick: 100,
        spec: PitchShiftSpec::default(),
    };
    assert!(matches!(
        registry.insert(bad_range),
        Err(PitchShiftSpecError::ClipRangeInvalid { .. })
    ));

    let valid = ClipPitchEntry {
        clip_id: 1,
        track_id: 1,
        start_tick: 0,
        end_tick: 960,
        spec: PitchShiftSpec::default(),
    };
    assert!(registry.insert(valid.clone()).is_ok());
    assert!(matches!(
        registry.insert(valid),
        Err(PitchShiftSpecError::DuplicateClipId { clip_id: 1 })
    ));
    assert!(matches!(
        registry.batch_transpose_cents(&[], 10.0),
        Err(PitchShiftSpecError::EmptyBatch)
    ));
    assert!(matches!(
        registry.set_spec(999, PitchShiftSpec::default()),
        Err(PitchShiftSpecError::ClipNotFound { clip_id: 999 })
    ));
}
