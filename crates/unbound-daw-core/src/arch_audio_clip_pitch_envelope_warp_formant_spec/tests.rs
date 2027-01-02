use super::{
    AudioClipPitchWarpSpec, ClipQualityTier, ClipSpecRegistry, EnvelopeCurveKind, FormantMode,
    FormantProtectionPolicy, PitchEnvelopeNode, PitchEnvelopeWarpError, PitchQuantizeScale,
    WarpAlgorithm, WarpMarker, WarpQualitySpec, cents_to_ratio, compute_curve_t, quantize_cents,
};

fn build_sample_spec() -> AudioClipPitchWarpSpec {
    let spec = AudioClipPitchWarpSpec::new("vocal_lead_01", 48_000, 96_000);
    assert!(spec.is_ok());
    match spec {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建样例失败：{}", e);
            AudioClipPitchWarpSpec {
                clip_id: String::new(),
                sample_rate: 48_000,
                source_frames: 1,
                base_pitch_cents: 0,
                formant: FormantProtectionPolicy::default(),
                warp_quality: WarpQualitySpec::default(),
                quantize_scale: PitchQuantizeScale::Chromatic,
                quantize_strength_pct: 0,
                custom_scale_mask: 0x0FFF,
                pitch_nodes: std::collections::BTreeMap::new(),
                warp_markers: std::collections::BTreeMap::new(),
            }
        }
    }
}

#[test]
fn test_new_spec_and_defaults_valid() {
    let spec = build_sample_spec();
    assert!(spec.validate().is_ok());
    assert_eq!(spec.warp_markers.len(), 2);
    assert!(spec.estimate_latency_frames() > 0);
}

#[test]
fn test_invalid_constructor_params() {
    assert_eq!(
        AudioClipPitchWarpSpec::new("   ", 48_000, 48_000),
        Err(PitchEnvelopeWarpError::EmptyId("音频片段"))
    );
    assert_eq!(
        AudioClipPitchWarpSpec::new("c1", 4_000, 48_000),
        Err(PitchEnvelopeWarpError::InvalidSampleRate(4_000))
    );
    assert_eq!(
        AudioClipPitchWarpSpec::new("c1", 48_000, 0),
        Err(PitchEnvelopeWarpError::InvalidDuration(0))
    );
}

#[test]
fn test_pitch_node_validation_and_duplicate_guard() {
    let mut spec = build_sample_spec();
    let n1 = PitchEnvelopeNode {
        id: String::from("n1"),
        frame: 0,
        offset_cents: 0,
        formant_offset_cents: 0,
        curve_to_next: EnvelopeCurveKind::SCurve,
        vibrato_depth_cents: 25,
    };
    let n2 = PitchEnvelopeNode {
        id: String::from("n2"),
        frame: 48_000,
        offset_cents: 700,
        formant_offset_cents: -120,
        curve_to_next: EnvelopeCurveKind::Linear,
        vibrato_depth_cents: 0,
    };
    assert!(spec.add_pitch_node(n1).is_ok());
    assert!(spec.add_pitch_node(n2).is_ok());

    let dup = PitchEnvelopeNode {
        id: String::from("n1"),
        frame: 72_000,
        offset_cents: 100,
        formant_offset_cents: 0,
        curve_to_next: EnvelopeCurveKind::EaseIn,
        vibrato_depth_cents: 0,
    };
    assert!(matches!(
        spec.add_pitch_node(dup),
        Err(PitchEnvelopeWarpError::DuplicateNodeId(_))
    ));

    let bad_pitch = PitchEnvelopeNode {
        id: String::from("n_bad"),
        frame: 12_000,
        offset_cents: 9_000,
        formant_offset_cents: 0,
        curve_to_next: EnvelopeCurveKind::Linear,
        vibrato_depth_cents: 0,
    };
    assert!(matches!(
        spec.add_pitch_node(bad_pitch),
        Err(PitchEnvelopeWarpError::InvalidPitchSemitones { .. })
    ));

    let removed = spec.remove_pitch_node(48_000);
    assert!(removed.is_some());
}

#[test]
fn test_warp_marker_monotonic_and_ratio_bounds() {
    let mut spec = build_sample_spec();
    let mid = WarpMarker {
        id: String::from("m_mid"),
        source_frame: 48_000,
        target_frame: 60_000,
        locked: true,
        transient_strength_pct: 80,
    };
    assert!(spec.add_warp_marker(mid).is_ok());

    let non_mono = WarpMarker {
        id: String::from("m_bad"),
        source_frame: 40_000,
        target_frame: 70_000,
        locked: false,
        transient_strength_pct: 10,
    };
    assert!(matches!(
        spec.add_warp_marker(non_mono),
        Err(PitchEnvelopeWarpError::NonMonotonicWarpMarker { .. })
    ));

    let removed = spec.remove_warp_marker(60_000);
    assert!(matches!(removed, Ok(Some(_))));
    assert_eq!(
        spec.remove_warp_marker(0),
        Err(PitchEnvelopeWarpError::InsufficientWarpMarkers)
    );
}

#[test]
fn test_formant_modes_and_tape_varispeed() {
    let mut spec = build_sample_spec();
    spec.base_pitch_cents = 1_200;
    spec.formant = FormantProtectionPolicy {
        mode: FormantMode::AutoPreserve,
        preserve_mix_pct: 100,
        shift_cents: 0,
        envelope_smoothing_ms: 16,
        protect_unvoiced_consonants: true,
        breath_guard_pct: 50,
    };
    let s1 = spec.sample_at_target_frame(24_000);
    assert!(s1.is_ok());
    if let Ok(v) = s1 {
        assert!((v.pitch_offset_cents - 1_200.0).abs() < 1e-6);
        assert!((v.effective_pitch_ratio - 2.0).abs() < 1e-6);
        assert!(v.formant_shift_cents.abs() < 1e-6);
    }

    spec.warp_quality.algorithm = WarpAlgorithm::TapeVarispeed;
    let s2 = spec.sample_at_target_frame(24_000);
    assert!(s2.is_ok());
    if let Ok(v) = s2 {
        assert!((v.formant_shift_cents - 1_200.0).abs() < 1e-6);
    }

    spec.warp_quality.algorithm = WarpAlgorithm::PhaseVocoder;
    spec.formant.mode = FormantMode::LockedShift;
    spec.formant.shift_cents = -200;
    let s3 = spec.sample_at_target_frame(24_000);
    assert!(s3.is_ok());
    if let Ok(v) = s3 {
        assert!((v.formant_shift_cents + 200.0).abs() < 1e-6);
    }

    spec.formant.mode = FormantMode::Bypass;
    let s4 = spec.sample_at_target_frame(24_000);
    assert!(s4.is_ok());
    if let Ok(v) = s4 {
        assert!((v.formant_shift_cents - 1_200.0).abs() < 1e-6);
    }
}

#[test]
fn test_spectral_envelope_and_curve_sampling() {
    let mut spec = build_sample_spec();
    spec.formant.mode = FormantMode::SpectralEnvelope;
    spec.formant.preserve_mix_pct = 100;
    spec.formant.shift_cents = 300;
    spec.warp_quality.algorithm = WarpAlgorithm::ElastiquePro;
    spec.warp_quality.tier = ClipQualityTier::Mastering;
    assert!(
        spec.add_pitch_node(PitchEnvelopeNode {
            id: String::from("p0"),
            frame: 0,
            offset_cents: 0,
            formant_offset_cents: 0,
            curve_to_next: EnvelopeCurveKind::EaseOut,
            vibrato_depth_cents: 10,
        })
        .is_ok()
    );
    assert!(
        spec.add_pitch_node(PitchEnvelopeNode {
            id: String::from("p1"),
            frame: 96_000,
            offset_cents: 400,
            formant_offset_cents: 50,
            curve_to_next: EnvelopeCurveKind::StepHold,
            vibrato_depth_cents: 0,
        })
        .is_ok()
    );
    let curve = spec.build_pitch_curve(24_000);
    assert!(curve.is_ok());
    if let Ok(items) = curve {
        assert_eq!(items.len(), 5);
        assert!(items[4].pitch_offset_cents >= items[0].pitch_offset_cents);
    }
    assert_eq!(
        spec.build_pitch_curve(0),
        Err(PitchEnvelopeWarpError::InvalidStepFrames(0))
    );
}

#[test]
fn test_diagnostic_summary_and_fingerprint() {
    let mut spec = build_sample_spec();
    let fp1 = spec.stable_fingerprint();
    spec.base_pitch_cents = 200;
    let fp2 = spec.stable_fingerprint();
    assert_ne!(fp1, fp2);

    let summary = spec.diagnostic_summary();
    assert!(summary.is_ok());
    if let Ok(sum) = summary {
        assert_eq!(sum.clip_id, "vocal_lead_01");
        assert_eq!(sum.min_pitch_cents, 200);
        assert_eq!(sum.max_pitch_cents, 200);
        assert!(sum.formant_active);
    }
}

#[test]
fn test_registry_lifecycle_and_audit_tags() {
    let mut reg = ClipSpecRegistry::new(2);
    let mut s1 = build_sample_spec();
    assert!(
        s1.add_pitch_node(PitchEnvelopeNode {
            id: String::from("k1"),
            frame: 100,
            offset_cents: 50,
            formant_offset_cents: 0,
            curve_to_next: EnvelopeCurveKind::Linear,
            vibrato_depth_cents: 0,
        })
        .is_ok()
    );
    let s2 = AudioClipPitchWarpSpec::new("vocal_harm_02", 48_000, 48_000);
    assert!(s2.is_ok());
    assert!(reg.register(s1).is_ok());
    if let Ok(c2) = s2 {
        assert!(reg.register(c2).is_ok());
    }
    assert_eq!(reg.list_ids().len(), 2);
    assert_eq!(reg.total_nodes(), 1);
    assert_eq!(reg.total_markers(), 4);
    assert!(reg.get("vocal_lead_01").is_ok());
    assert!(matches!(
        reg.get("missing"),
        Err(PitchEnvelopeWarpError::ClipNotFound(_))
    ));
    assert_eq!(reg.record_audit_tag("baseline_ok"), Ok(true));
    assert_eq!(reg.record_audit_tag("baseline_ok"), Ok(false));
    assert_eq!(reg.audit_tags().len(), 1);
    assert!(reg.remove("vocal_harm_02").is_ok());
    assert_eq!(reg.list_ids().len(), 1);
}

#[test]
fn test_math_helpers_and_curve_kinds() {
    assert!((compute_curve_t(0.5, EnvelopeCurveKind::Linear) - 0.5).abs() < 1e-6);
    assert!((compute_curve_t(0.5, EnvelopeCurveKind::EaseIn) - 0.25).abs() < 1e-6);
    assert!((compute_curve_t(0.5, EnvelopeCurveKind::EaseOut) - 0.75).abs() < 1e-6);
    assert!((compute_curve_t(0.5, EnvelopeCurveKind::SCurve) - 0.5).abs() < 1e-6);
    assert!((compute_curve_t(0.5, EnvelopeCurveKind::StepHold) - 0.0).abs() < 1e-6);
    assert!((compute_curve_t(1.0, EnvelopeCurveKind::StepHold) - 1.0).abs() < 1e-6);

    assert!(cents_to_ratio(f64::NAN).is_err());
    if let Ok(r) = cents_to_ratio(1_200.0) {
        assert!((r - 2.0).abs() < 1e-6);
    }

    assert!(matches!(
        quantize_cents(140.0, PitchQuantizeScale::Major, 100, 0),
        Ok(v) if (v - 200.0).abs() < 1e-6
    ));
    assert!(matches!(
        quantize_cents(310.0, PitchQuantizeScale::Minor, 100, 0),
        Ok(v) if (v - 300.0).abs() < 1e-6
    ));
    assert!(matches!(
        quantize_cents(120.0, PitchQuantizeScale::Pentatonic, 100, 0),
        Ok(v) if (v - 200.0).abs() < 1e-6
    ));
    assert!(matches!(
        quantize_cents(120.0, PitchQuantizeScale::CustomMask, 100, 0b0000_0000_0001),
        Ok(v) if v.abs() < 1e-6
    ));
    assert!(quantize_cents(f64::INFINITY, PitchQuantizeScale::Chromatic, 50, 0).is_err());
}

#[test]
fn test_error_messages_are_chinese_and_non_empty() {
    let err = PitchEnvelopeWarpError::InvalidWindowSize(300);
    let msg = err.to_string();
    assert!(msg.contains("分析窗口大小无效"));
    assert!(WarpAlgorithm::TransientPreserve.supports_formant_lock());
    assert!(!WarpAlgorithm::TapeVarispeed.supports_formant_lock());
    assert_eq!(FormantMode::SpectralEnvelope.as_code(), 3);
}
