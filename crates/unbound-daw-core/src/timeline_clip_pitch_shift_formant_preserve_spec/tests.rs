use super::*;

fn make_vocal_clip(clip_id: u64) -> ClipPitchMetadata {
    let mut meta = ClipPitchMetadata::new(clip_id, "主唱人声轨", 0, 3840, 48_000);
    meta.is_vocal = true;
    meta.algorithm = PitchShiftAlgorithm::MonophonicVocal;
    meta.apply_formant_preset(FormantRegionPreset::NaturalVocal);
    meta.lock_rule = PitchLockRule {
        mode: PitchLockMode::FollowProjectKey,
        source_key: KeySignature::new(KeySignatureRoot::C, ScaleMode::Major),
        target_key: KeySignature::new(KeySignatureRoot::C, ScaleMode::Major),
        max_transpose_semitones: 6,
        prefer_nearest_direction: true,
        preserve_bass_weight: false,
        ignore_percussive_clips: true,
        snap_strategy: SnapStrategy::Nearest,
    };
    meta.tags.insert("vocal".to_string());
    meta
}

fn make_drum_clip(clip_id: u64) -> ClipPitchMetadata {
    let mut meta = ClipPitchMetadata::new(clip_id, "军鼓采样", 960, 1920, 48_000);
    meta.is_percussive = true;
    meta.algorithm = PitchShiftAlgorithm::TransientAware;
    meta.formant.mode = FormantPreserveMode::Off;
    meta.lock_rule.mode = PitchLockMode::FollowProjectKey;
    meta.lock_rule.ignore_percussive_clips = true;
    meta.tags.insert("drums".to_string());
    meta
}

#[test]
fn algorithm_variants_and_profiles_are_consistent() {
    let variants = PitchShiftAlgorithm::all_variants();
    assert_eq!(variants.len(), 8);
    for algo in variants {
        let profile = algo.profile();
        assert_eq!(profile.algorithm, algo);
        assert!(profile.min_semitones < profile.max_semitones);
        assert!(profile.latency_ms > 0.0);
        assert!(profile.cpu_cost_score > 0);
        assert!(!algo.display_name().is_empty());
        assert!(!profile.quality_tier.display_name().is_empty());
    }
    assert_eq!(
        PitchShiftAlgorithm::PolyphonicHarmonic.fallback_for_realtime(),
        PitchShiftAlgorithm::ElastiquePro
    );
    assert_eq!(
        PitchShiftAlgorithm::recommended_for_clip(true, false),
        PitchShiftAlgorithm::MonophonicVocal
    );
    assert_eq!(
        PitchShiftAlgorithm::recommended_for_clip(false, true),
        PitchShiftAlgorithm::TransientAware
    );
    assert_eq!(
        PitchShiftAlgorithm::recommended_for_clip(false, false),
        PitchShiftAlgorithm::ElastiquePro
    );
}

#[test]
fn quality_tier_rank_orders_strictly() {
    assert!(PitchShiftQualityTier::Draft.rank() < PitchShiftQualityTier::Standard.rank());
    assert!(PitchShiftQualityTier::Standard.rank() < PitchShiftQualityTier::High.rank());
    assert!(PitchShiftQualityTier::High.rank() < PitchShiftQualityTier::Mastering.rank());
}

#[test]
fn latency_samples_computation_matches_sample_rate() {
    let profile = PitchShiftAlgorithm::ElastiquePro.profile();
    let samples = profile.latency_samples(48_000);
    assert_eq!(samples, 2208);
    assert!(profile.covers_shift(12.0));
    assert!(profile.covers_shift(-36.0));
    assert!(!profile.covers_shift(40.0));
}

#[test]
fn formant_presets_all_validate_cleanly() {
    let presets = [
        FormantRegionPreset::NaturalVocal,
        FormantRegionPreset::WarmBaritone,
        FormantRegionPreset::BrightSoprano,
        FormantRegionPreset::ChipmunkEffect,
        FormantRegionPreset::DeepMonster,
        FormantRegionPreset::SubtleTighten,
        FormantRegionPreset::InstrumentNeutral,
    ];
    for preset in presets {
        assert!(!preset.display_name().is_empty());
        let cfg = preset.to_config();
        assert!(cfg.validate().is_ok());
        assert!(!cfg.mode.display_name().is_empty());
        assert!(!cfg.method.display_name().is_empty());
    }
}

#[test]
fn formant_effective_cents_respects_mode_and_clamps() {
    let mut cfg = FormantShiftConfig {
        mode: FormantPreserveMode::Off,
        ..FormantShiftConfig::default()
    };
    assert!((cfg.effective_formant_cents(500.0, 200.0) - 500.0).abs() < 1e-6);

    cfg.mode = FormantPreserveMode::Preserve;
    cfg.preserve_strength = 1.0;
    cfg.gender_factor = 0.0;
    assert!((cfg.effective_formant_cents(500.0, 0.0)).abs() < 1e-6);

    cfg.mode = FormantPreserveMode::IndependentShift;
    cfg.shift_semitones = 8.0;
    cfg.fine_cents = 0.0;
    cfg.anti_chipmunk_clamp = true;
    assert!((cfg.effective_formant_cents(0.0, 0.0) - 600.0).abs() < 1e-6);

    cfg.anti_chipmunk_clamp = false;
    assert!((cfg.effective_formant_cents(0.0, 0.0) - 800.0).abs() < 1e-6);

    cfg.shift_semitones = -9.0;
    cfg.anti_monster_clamp = true;
    assert!((cfg.effective_formant_cents(0.0, 0.0) - (-600.0)).abs() < 1e-6);

    cfg.mode = FormantPreserveMode::AdaptiveByRegister;
    cfg.shift_semitones = 2.0;
    cfg.tracking_ratio = 0.5;
    cfg.preserve_strength = 0.8;
    let adaptive = cfg.effective_formant_cents(1200.0, 50.0);
    assert!(adaptive > 100.0 && adaptive < 500.0);
}

#[test]
fn formant_validation_rejects_invalid_parameters() {
    let mut cfg = FormantShiftConfig::default();
    cfg.shift_semitones = 30.0;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_FORMANT_RANGE")
    );

    cfg = FormantShiftConfig::default();
    cfg.fine_cents = 150.0;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_FINE_CENTS_RANGE")
    );

    cfg = FormantShiftConfig::default();
    cfg.preserve_strength = 1.2;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_UNIT_RANGE")
    );

    cfg = FormantShiftConfig::default();
    cfg.tracking_ratio = 2.5;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_TRACKING_RATIO")
    );

    cfg = FormantShiftConfig::default();
    cfg.low_freq_protect_hz = 10.0;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_FREQ_BOUND")
    );

    cfg = FormantShiftConfig::default();
    cfg.high_freq_rolloff_hz = 500.0;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_FREQ_BOUND")
    );

    cfg = FormantShiftConfig::default();
    cfg.spectral_smoothing = -0.1;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_UNIT_RANGE")
    );

    cfg = FormantShiftConfig::default();
    cfg.gender_factor = 1.5;
    assert_eq!(
        cfg.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_GENDER_FACTOR")
    );
}

#[test]
fn key_signature_root_and_scale_snapping() {
    assert_eq!(
        KeySignatureRoot::C.shortest_delta_to(KeySignatureRoot::G),
        -5
    );
    assert_eq!(
        KeySignatureRoot::C.shortest_delta_to(KeySignatureRoot::E),
        4
    );
    assert_eq!(KeySignatureRoot::DSharp.name(true), "Eb");
    assert_eq!(KeySignatureRoot::DSharp.name(false), "D#");
    assert_eq!(KeySignatureRoot::from_pitch_class(14), KeySignatureRoot::D);

    let c_major = KeySignature::new(KeySignatureRoot::C, ScaleMode::Major);
    assert_eq!(c_major.scale_pitch_classes(), vec![0, 2, 4, 5, 7, 9, 11]);
    assert!(c_major.contains_pitch_class(4));
    assert!(!c_major.contains_pitch_class(1));
    assert_eq!(c_major.snap_pitch_class(1, SnapStrategy::RoundDown), 0);
    assert_eq!(c_major.snap_pitch_class(1, SnapStrategy::RoundUp), 2);
    assert_eq!(c_major.snap_pitch_class(1, SnapStrategy::KeepOffset), 1);
    assert_eq!(c_major.display_label(), "C 自然大调");
}

#[test]
fn chord_quality_and_snap_strategy_labels_non_empty() {
    let chords = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Diminished,
        ChordQuality::Augmented,
        ChordQuality::DominantSeventh,
        ChordQuality::MajorSeventh,
        ChordQuality::MinorSeventh,
        ChordQuality::SuspendedSecond,
        ChordQuality::SuspendedFourth,
        ChordQuality::Power,
    ];
    for chord in chords {
        assert!(!chord.display_name().is_empty());
    }
    let strategies = [
        SnapStrategy::Nearest,
        SnapStrategy::RoundDown,
        SnapStrategy::RoundUp,
        SnapStrategy::KeepOffset,
    ];
    for st in strategies {
        assert!(!st.display_name().is_empty());
    }
}

#[test]
fn pitch_lock_rule_follows_key_changes_with_constraints() {
    let mut rule = PitchLockRule {
        mode: PitchLockMode::FollowProjectKey,
        source_key: KeySignature::new(KeySignatureRoot::C, ScaleMode::Major),
        target_key: KeySignature::new(KeySignatureRoot::C, ScaleMode::Major),
        max_transpose_semitones: 4,
        prefer_nearest_direction: true,
        preserve_bass_weight: false,
        ignore_percussive_clips: true,
        snap_strategy: SnapStrategy::Nearest,
    };
    let d_major = KeySignature::new(KeySignatureRoot::D, ScaleMode::Major);
    assert_eq!(rule.compute_key_shift(false, d_major), 2);
    assert_eq!(rule.compute_key_shift(true, d_major), 0);

    let g_major = KeySignature::new(KeySignatureRoot::G, ScaleMode::Major);
    assert_eq!(rule.compute_key_shift(false, g_major), -4);

    rule.prefer_nearest_direction = false;
    rule.max_transpose_semitones = 12;
    rule.preserve_bass_weight = true;
    assert_eq!(rule.compute_key_shift(false, g_major), -5);

    rule.mode = PitchLockMode::BypassTranspose;
    assert_eq!(rule.compute_key_shift(false, d_major), 0);
}

#[test]
fn envelope_curves_sampling_and_segment_metrics() {
    let curves = [
        PitchEnvelopeCurve::Hold,
        PitchEnvelopeCurve::Linear,
        PitchEnvelopeCurve::EaseIn,
        PitchEnvelopeCurve::EaseOut,
        PitchEnvelopeCurve::SmoothStep,
        PitchEnvelopeCurve::Exponential,
        PitchEnvelopeCurve::SCurve,
    ];
    for curve in curves {
        assert!(!curve.display_name().is_empty());
        assert!((curve.shape_factor(0.0, 0.0)).abs() < 1e-6);
        assert!((curve.shape_factor(1.0, 0.0) - 1.0).abs() < 1e-6);
    }
    assert!((PitchEnvelopeCurve::Hold.shape_factor(0.5, 0.0)).abs() < 1e-6);
    assert!((PitchEnvelopeCurve::Linear.shape_factor(0.5, 0.0) - 0.5).abs() < 1e-6);

    let p1 = PitchEnvelopePoint {
        point_id: 1,
        tick: 0,
        semitones: 0,
        fine_cents: 0.0,
        formant_cents: 0.0,
        curve_to_next: PitchEnvelopeCurve::Linear,
        tension: 0.0,
        locked: false,
    };
    let p2 = PitchEnvelopePoint {
        point_id: 2,
        tick: 960,
        semitones: 4,
        fine_cents: 0.0,
        formant_cents: 200.0,
        curve_to_next: PitchEnvelopeCurve::Linear,
        tension: 0.0,
        locked: false,
    };
    let seg = PitchEnvelopeSegment { start: p1, end: p2 };
    assert_eq!(seg.duration_ticks(), 960);
    assert!((seg.sample_pitch_cents(480) - 200.0).abs() < 1e-6);
    assert!((seg.sample_formant_cents(480) - 100.0).abs() < 1e-6);
    assert!((seg.cents_per_beat(480) - 200.0).abs() < 1e-6);
}

#[test]
fn envelope_upsert_split_simplify_transpose_and_reverse() {
    let mut env = PitchEnvelope::new(true);
    let _ = env.upsert_point(PitchEnvelopePoint {
        point_id: 1,
        tick: 0,
        semitones: 0,
        fine_cents: 0.0,
        formant_cents: 0.0,
        curve_to_next: PitchEnvelopeCurve::Linear,
        tension: 0.0,
        locked: false,
    });
    let _ = env.upsert_point(PitchEnvelopePoint {
        point_id: 2,
        tick: 480,
        semitones: 2,
        fine_cents: 0.0,
        formant_cents: 100.0,
        curve_to_next: PitchEnvelopeCurve::Linear,
        tension: 0.0,
        locked: false,
    });
    let _ = env.upsert_point(PitchEnvelopePoint {
        point_id: 3,
        tick: 960,
        semitones: 4,
        fine_cents: 0.0,
        formant_cents: 200.0,
        curve_to_next: PitchEnvelopeCurve::Linear,
        tension: 0.0,
        locked: true,
    });
    assert!(env.validate(1920).is_ok());
    assert_eq!(env.segments().len(), 2);

    let removed = env.simplify_redundant(1.0);
    assert_eq!(removed, 1);
    assert_eq!(env.points.len(), 2);

    let _ = env.split_at_tick(480, 10);
    assert_eq!(env.points.len(), 3);
    assert!((env.sample_at(480).0 - 200.0).abs() < 1e-6);

    env.transpose_unlocked(3);
    assert_eq!(env.points[0].semitones, 3);
    assert_eq!(env.points[1].semitones, 5);
    assert_eq!(env.points[2].semitones, 4);

    env.reverse_in_span(960);
    assert_eq!(env.points[0].tick, 0);
    assert_eq!(env.points[2].tick, 960);
    assert!(env.remove_point(10).is_some());
    assert!(env.remove_point(999).is_none());
}

#[test]
fn envelope_validation_catches_unsorted_and_out_of_bounds() {
    let env = PitchEnvelope {
        enabled: true,
        points: vec![
            PitchEnvelopePoint {
                point_id: 1,
                tick: 500,
                semitones: 0,
                fine_cents: 0.0,
                formant_cents: 0.0,
                curve_to_next: PitchEnvelopeCurve::Linear,
                tension: 0.0,
                locked: false,
            },
            PitchEnvelopePoint {
                point_id: 2,
                tick: 200,
                semitones: 1,
                fine_cents: 0.0,
                formant_cents: 0.0,
                curve_to_next: PitchEnvelopeCurve::Linear,
                tension: 0.0,
                locked: false,
            },
        ],
    };
    assert_eq!(
        env.validate(1000).err().map(|e| e.error_code()),
        Some("E_PITCH_ENV_UNSORTED")
    );
    let env_oob = PitchEnvelope {
        enabled: true,
        points: vec![PitchEnvelopePoint {
            point_id: 1,
            tick: 1500,
            semitones: 0,
            fine_cents: 0.0,
            formant_cents: 0.0,
            curve_to_next: PitchEnvelopeCurve::Linear,
            tension: 0.0,
            locked: false,
        }],
    };
    assert_eq!(
        env_oob.validate(1000).err().map(|e| e.error_code()),
        Some("E_PITCH_ENV_TICK_BOUNDS")
    );
}

#[test]
fn algorithm_switch_policy_handles_fallback_and_offline_boost() {
    let policy = AlgorithmSwitchPolicy {
        target_algorithm: PitchShiftAlgorithm::PolyphonicHarmonic,
        crossfade_ms: 15.0,
        reset_envelope_on_switch: false,
        preserve_formant_on_switch: true,
        latency_budget_ms: 50.0,
        require_realtime_capable: true,
        offline_quality_boost: false,
        fallback_algorithm: Some(PitchShiftAlgorithm::ElastiqueEfficient),
    };
    assert!(policy.validate().is_ok());
    assert_eq!(
        policy.resolve_algorithm(),
        PitchShiftAlgorithm::ElastiqueEfficient
    );

    let offline_policy = AlgorithmSwitchPolicy {
        target_algorithm: PitchShiftAlgorithm::ElastiquePro,
        latency_budget_ms: 120.0,
        require_realtime_capable: false,
        offline_quality_boost: true,
        ..AlgorithmSwitchPolicy::default()
    };
    assert_eq!(
        offline_policy.resolve_algorithm(),
        PitchShiftAlgorithm::ComplexPro
    );
}

#[test]
fn clip_switch_algorithm_disables_formant_when_unsupported() {
    let mut vocal = make_vocal_clip(1);
    let policy = AlgorithmSwitchPolicy {
        target_algorithm: PitchShiftAlgorithm::PhaseVocoder,
        crossfade_ms: 10.0,
        reset_envelope_on_switch: false,
        preserve_formant_on_switch: true,
        latency_budget_ms: 80.0,
        require_realtime_capable: true,
        offline_quality_boost: false,
        fallback_algorithm: None,
    };
    let resolved = vocal.switch_algorithm(&policy, 240, 100, "实时性能优化");
    assert_eq!(resolved, Ok(PitchShiftAlgorithm::PhaseVocoder));
    assert_eq!(vocal.formant.mode, FormantPreserveMode::Off);
    assert_eq!(vocal.switch_history.len(), 1);
    assert_eq!(vocal.revision, 3);
}

#[test]
fn clip_evaluation_and_snapshot_diff_tracking() {
    let mut vocal = make_vocal_clip(10);
    let before = vocal.snapshot();
    assert!(vocal.set_base_shift_from_total_cents(325.0).is_ok());
    assert_eq!(vocal.base_semitones, 3);
    assert!((vocal.fine_cents - 25.0).abs() < 1e-6);

    let eval = vocal.evaluate_at(0);
    assert!((eval.total_shift_cents - 325.0).abs() < 1e-6);
    assert!(eval.frequency_ratio > 1.2);
    assert!(eval.effective_formant_cents.abs() < 100.0);

    let after = vocal.snapshot();
    let diff = before.diff(&after);
    assert!(!PitchMetadataSnapshot::is_noop_diff(&diff));
    assert!((diff.pitch_delta_cents - 325.0).abs() < 1e-6);
    assert!(PitchMetadataSnapshot::is_noop_diff(&after.diff(&after)));
}

#[test]
fn pitch_ratio_helper_round_trips_and_midi_conversion() {
    let ratio = PitchRatioHelper::cents_to_ratio(1200.0);
    assert!((ratio - 2.0).abs() < 1e-9);
    let cents = PitchRatioHelper::ratio_to_cents(2.0);
    assert!(cents.is_ok());
    if let Ok(val) = cents {
        assert!((val - 1200.0).abs() < 1e-6);
    }
    assert_eq!(
        PitchRatioHelper::ratio_to_cents(0.0)
            .err()
            .map(|e| e.error_code()),
        Some("E_PITCH_FREQ_RATIO")
    );

    let hz = PitchRatioHelper::midi_note_to_hz(69.0, 440.0);
    assert!((hz - 440.0).abs() < 1e-6);
    let transposed = PitchRatioHelper::transpose_hz(440.0, 1200.0);
    if let Ok(val) = transposed {
        assert!((val - 880.0).abs() < 1e-6);
    }
    let midi = PitchRatioHelper::hz_to_midi_note(880.0, 440.0);
    if let Ok(val) = midi {
        assert!((val - 81.0).abs() < 1e-6);
    }
    assert!((PitchRatioHelper::quantize_cents_to_step(137.0, 50.0) - 150.0).abs() < 1e-6);
    assert_eq!(PitchRatioHelper::fold_semitones_octave(11), -1);
    assert_eq!(PitchRatioHelper::fold_semitones_octave(-11), 1);
}

#[test]
fn catalog_key_change_propagation_and_summary_report() {
    let mut catalog =
        ClipPitchCatalog::new(KeySignature::new(KeySignatureRoot::C, ScaleMode::Major));
    assert!(catalog.register_clip(make_vocal_clip(1)).is_ok());
    assert!(catalog.register_clip(make_drum_clip(2)).is_ok());
    assert_eq!(
        catalog
            .register_clip(make_vocal_clip(1))
            .err()
            .map(|e| e.error_code()),
        Some("E_PITCH_DUPLICATE_CLIP")
    );

    let directive = KeyChangeDirective {
        directive_id: 1,
        effective_tick: 1920,
        previous_key: KeySignature::new(KeySignatureRoot::C, ScaleMode::Major),
        new_key: KeySignature::new(KeySignatureRoot::D, ScaleMode::Major),
        transpose_override_semitones: None,
        smooth_glide_ticks: 240,
        locked_clips_only: true,
        label: "副歌升全音".to_string(),
    };
    let deltas = catalog.apply_key_change_all(directive);
    assert!(deltas.is_ok());
    if let Ok(map) = deltas {
        assert_eq!(map.get(&1), Some(&2));
        assert_eq!(map.get(&2), Some(&0));
    }
    assert_eq!(catalog.active_key_at_tick(1920).root, KeySignatureRoot::D);

    let in_range = catalog.clips_in_tick_range(1000, 1500);
    assert_eq!(in_range.len(), 2);

    let switched = catalog.batch_switch_algorithm(
        &AlgorithmSwitchPolicy {
            target_algorithm: PitchShiftAlgorithm::ComplexPro,
            latency_budget_ms: 100.0,
            ..AlgorithmSwitchPolicy::default()
        },
        1920,
        50,
        "母带导出统一",
        Some("vocal"),
    );
    assert!(switched.is_ok());
    if let Ok(map) = switched {
        assert_eq!(map.len(), 1);
        assert_eq!(map.get(&1), Some(&PitchShiftAlgorithm::ComplexPro));
    }

    let report = catalog.build_summary_report();
    assert_eq!(report.total_clips, 2);
    assert_eq!(report.vocal_clips, 1);
    assert_eq!(report.percussive_clips, 1);
    assert_eq!(report.key_locked_clips, 2);
    assert!(report.max_latency_samples >= report.min_latency_samples);

    let digest = catalog.format_deterministic_digest();
    assert!(digest.contains("工程调号=D 自然大调"));
    assert!(digest.contains("片段总数=2"));
}

#[test]
fn audit_reports_chinese_messages_for_conflicts() {
    let mut meta = make_vocal_clip(42);
    meta.algorithm = PitchShiftAlgorithm::PhaseVocoder;
    meta.formant.mode = FormantPreserveMode::IndependentShift;
    meta.base_semitones = 4;
    let issues = meta.audit();
    assert!(issues.iter().any(|i| i.code == "E_FORMANT_UNSUPPORTED"));
    assert!(
        issues
            .iter()
            .any(|i| i.code == "W_INDEPENDENT_FORMANT_DOWNGRADE")
    );
    for issue in issues {
        assert!(!issue.severity.display_name().is_empty());
        assert!(issue.message.contains("片段 42"));
    }

    let mut drum = make_drum_clip(7);
    drum.lock_rule.ignore_percussive_clips = false;
    assert!(
        drum.audit()
            .iter()
            .any(|i| i.code == "W_PERCUSSIVE_FOLLOWS_KEY")
    );

    let mut bad = make_vocal_clip(0);
    assert_eq!(
        bad.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_INVALID_ID")
    );
    bad.clip_id = 9;
    bad.clip_name = "   ".to_string();
    assert_eq!(
        bad.validate().err().map(|e| e.error_code()),
        Some("E_PITCH_EMPTY_CLIP_NAME")
    );
    bad.clip_name = "人声".to_string();
    bad.sample_rate_hz = 1000;
    let msg = match bad.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(msg.contains("采样率"));
}
