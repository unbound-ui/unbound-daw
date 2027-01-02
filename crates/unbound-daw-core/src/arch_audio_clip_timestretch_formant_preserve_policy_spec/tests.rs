use super::*;

fn base_vocal_request() -> ClipStretchRequest {
    ClipStretchRequest {
        clip_id: 101,
        material: MaterialCategory::SoloVocal,
        sample_rate_hz: 48_000,
        source_duration_ms: 2_000.0,
        stretch_ratio: 1.25,
        pitch_shift_semitones: 2.0,
        quality_tier: QualityTier::Studio,
        cpu_budget_ms: 10.0,
        formant: FormantPreservePolicy::vocal_default(),
        transient: TransientProtectPolicy::adaptive_default(),
        markers: vec![
            TransientMarker {
                id: 1,
                sample_offset: 12_000,
                strength: 0.8,
                attack_ms: 4.0,
                decay_ms: 12.0,
                locked: true,
            },
            TransientMarker {
                id: 2,
                sample_offset: 36_000,
                strength: 0.3,
                attack_ms: 3.0,
                decay_ms: 10.0,
                locked: false,
            },
            TransientMarker {
                id: 3,
                sample_offset: 60_000,
                strength: 0.9,
                attack_ms: 2.0,
                decay_ms: 8.0,
                locked: false,
            },
        ],
    }
}

#[test]
fn vocal_request_selects_elastique_formant_and_filters_transients() {
    let req = base_vocal_request();
    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.selected_algorithm, StretchAlgorithm::ElastiqueFormant);
        assert_eq!(
            plan.effective_formant_mode,
            FormantPreserveMode::VocalWeighted
        );
        assert!((plan.effective_stretch_ratio - 1.25).abs() < 1e-6);
        assert!((plan.target_duration_ms - 2_500.0).abs() < 1e-6);
        assert_eq!(plan.protected_windows.len(), 2);
        assert!(plan.fallback_reasons.is_empty());
    }
}

#[test]
fn identity_request_bypasses_processing() {
    let mut req = base_vocal_request();
    req.stretch_ratio = 1.0;
    req.pitch_shift_semitones = 0.0;
    req.formant.shift_semitones = 0.0;

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.selected_algorithm, StretchAlgorithm::Bypass);
        assert_eq!(plan.effective_formant_mode, FormantPreserveMode::Disabled);
        assert_eq!(plan.effective_transient_mode, TransientProtectMode::Off);
        assert!(plan.protected_windows.is_empty());
    }
}

#[test]
fn ratio_out_of_safe_range_clamps_and_records_fallback() {
    let mut req = base_vocal_request();
    req.stretch_ratio = 3.2;

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!((plan.effective_stretch_ratio - 2.0).abs() < 1e-6);
        assert!(
            plan.fallback_reasons
                .contains(&FallbackReason::RatioOutOfRange)
        );
    }
}

#[test]
fn short_clip_disables_formant_and_transient_protection() {
    let mut req = base_vocal_request();
    req.source_duration_ms = 12.0;
    req.markers.clear();

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.selected_algorithm, StretchAlgorithm::Wsola);
        assert_eq!(plan.effective_formant_mode, FormantPreserveMode::Disabled);
        assert_eq!(plan.effective_transient_mode, TransientProtectMode::Off);
        assert!(
            plan.fallback_reasons
                .contains(&FallbackReason::ClipTooShort)
        );
    }
}

#[test]
fn cpu_budget_triggers_graceful_downgrade() {
    let mut req = base_vocal_request();
    req.material = MaterialCategory::FullMix;
    req.cpu_budget_ms = 2.0;

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(plan.estimated_cpu_ms <= req.cpu_budget_ms);
        assert!(
            plan.fallback_reasons
                .contains(&FallbackReason::CpuBudgetExceeded)
        );
    }
}

#[test]
fn percussion_strict_lock_downgrades_to_adaptive_shift() {
    let mut req = base_vocal_request();
    req.material = MaterialCategory::Percussion;
    req.formant = FormantPreservePolicy::strict_lock_default();
    req.transient = TransientProtectPolicy::percussion_default();

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.selected_algorithm, StretchAlgorithm::TransientSlice);
        assert_eq!(
            plan.effective_formant_mode,
            FormantPreserveMode::AdaptiveShift
        );
        assert!(
            plan.fallback_reasons
                .contains(&FallbackReason::AlgorithmUnsupported)
        );
    }
}

#[test]
fn pitch_shift_conflict_clamps_formant_shift() {
    let mut req = base_vocal_request();
    req.pitch_shift_semitones = 10.0;
    req.formant.shift_semitones = 6.0;

    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(
            plan.fallback_reasons
                .contains(&FallbackReason::PitchShiftConflict)
        );
        assert!(plan.effective_formant_shift_st <= 2.0 + 1e-6);
    }
}

#[test]
fn close_transient_markers_are_merged_deterministically() {
    let markers = vec![
        TransientMarker {
            id: 10,
            sample_offset: 10_000,
            strength: 0.7,
            attack_ms: 2.0,
            decay_ms: 5.0,
            locked: false,
        },
        TransientMarker {
            id: 11,
            sample_offset: 10_800,
            strength: 0.95,
            attack_ms: 2.0,
            decay_ms: 5.0,
            locked: false,
        },
    ];
    let policy = TransientProtectPolicy::percussion_default();
    let windows = build_protected_windows(&markers, &policy, 48_000, 96_000);
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].merged_count, 2);
    assert!((windows[0].source_strength - 0.95).abs() < 1e-6);
}

#[test]
fn preserve_locked_only_ignores_unlocked_markers() {
    let mut req = base_vocal_request();
    req.transient.preserve_locked_only = true;
    let plan = resolve_stretch_plan(&req);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.protected_windows.len(), 1);
        assert_eq!(plan.protected_windows[0].marker_id, 1);
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_sr = base_vocal_request();
    bad_sr.sample_rate_hz = 4_000;
    let err = resolve_stretch_plan(&bad_sr).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut dup_id = base_vocal_request();
    dup_id.markers[1].id = dup_id.markers[0].id;
    let err = resolve_stretch_plan(&dup_id).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("重复"));
    }

    let mut oob = base_vocal_request();
    oob.markers[0].sample_offset = 999_999;
    let err = resolve_stretch_plan(&oob).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("越界"));
    }

    let mut bad_band = base_vocal_request();
    bad_band
        .formant
        .preserve_bands
        .push(FormantBandSpec::new(2_000.0, 1_500.0, 1.0));
    let err = resolve_stretch_plan(&bad_band).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("共振峰频段"));
    }
}

#[test]
fn registry_stores_queries_removes_and_audits_plans() {
    let mut registry = StretchPolicyRegistry::with_builtin_defaults();
    assert!(
        registry
            .default_profile(MaterialCategory::SoloVocal)
            .is_some()
    );

    let req1 = base_vocal_request();
    let mut req2 = base_vocal_request();
    req2.clip_id = 202;
    req2.material = MaterialCategory::Percussion;
    req2.formant = FormantPreservePolicy::disabled();
    req2.transient = TransientProtectPolicy::percussion_default();

    assert!(registry.resolve_and_store(&req1).is_ok());
    assert!(registry.resolve_and_store(&req2).is_ok());
    assert_eq!(registry.plan_count(), 2);
    assert!(registry.get_plan(101).is_some());

    let report = registry.audit_report();
    assert_eq!(report.total_plans, 2);
    assert_eq!(
        report
            .algorithm_counts
            .get(&StretchAlgorithm::ElastiqueFormant),
        Some(&1)
    );
    assert_eq!(
        report
            .algorithm_counts
            .get(&StretchAlgorithm::TransientSlice),
        Some(&1)
    );

    let removed = registry.remove_plan(101);
    assert!(removed.is_ok());
    assert_eq!(registry.plan_count(), 1);

    let missing = registry.remove_plan(999).err();
    assert!(missing.is_some());
    if let Some(e) = missing {
        assert!(e.to_string().contains("未找到"));
    }
}
