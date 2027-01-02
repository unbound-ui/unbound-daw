use super::{
    ClipStretchAlgorithmEngine, ClipStretchError, ClipStretchState, FormantConfig,
    FormantPreservationMode, MaterialHint, ModeSwitchRequest, ModeSwitchWarning,
    RatioOutOfBoundsPolicy, StretchAlgorithmMode, StretchParameters, TransientConfig,
    TransientProtectionMode,
};

fn make_clip(clip_id: u64, hint: MaterialHint, base_duration: u64) -> ClipStretchState {
    ClipStretchState {
        clip_id,
        track_id: 1,
        label: format!("片段-{clip_id}"),
        material_hint: hint,
        base_duration_samples: base_duration,
        sample_rate_hz: 48_000,
        locked: false,
        active_params: StretchParameters::bypass(),
        effective_duration_samples: base_duration,
        revision: 0,
    }
}

#[test]
fn engine_validates_sample_rate_and_registration() {
    let err = ClipStretchAlgorithmEngine::new(4_000);
    assert!(matches!(
        err,
        Err(ClipStretchError::InvalidSampleRate { .. })
    ));

    let mut engine = match ClipStretchAlgorithmEngine::new(48_000) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        engine
            .register_clip(make_clip(10, MaterialHint::DrumsPercussion, 48_000))
            .is_ok()
    );
    let dup = engine.register_clip(make_clip(10, MaterialHint::Bass, 48_000));
    assert!(matches!(
        dup,
        Err(ClipStretchError::DuplicateClipId { clip_id: 10 })
    ));

    let zero_dur = engine.register_clip(make_clip(11, MaterialHint::LeadVocal, 0));
    assert!(matches!(
        zero_dur,
        Err(ClipStretchError::InvalidBaseDuration {
            clip_id: 11,
            samples: 0
        })
    ));
}

#[test]
fn recommends_modes_by_material_and_ratio() {
    assert_eq!(
        ClipStretchAlgorithmEngine::recommend_mode_for_material(MaterialHint::DrumsPercussion, 1.0),
        StretchAlgorithmMode::Bypass
    );
    assert_eq!(
        ClipStretchAlgorithmEngine::recommend_mode_for_material(
            MaterialHint::DrumsPercussion,
            1.25
        ),
        StretchAlgorithmMode::TransientPercussion
    );
    assert_eq!(
        ClipStretchAlgorithmEngine::recommend_mode_for_material(MaterialHint::LeadVocal, 1.3),
        StretchAlgorithmMode::FormantPreserving
    );
    assert_eq!(
        ClipStretchAlgorithmEngine::recommend_mode_for_material(MaterialHint::BackingHarmony, 1.5),
        StretchAlgorithmMode::PolyphonicHarmony
    );
    assert_eq!(
        ClipStretchAlgorithmEngine::recommend_mode_for_material(MaterialHint::AmbientPad, 6.0),
        StretchAlgorithmMode::GranularTexture
    );
}

#[test]
fn ratio_out_of_bounds_policies_behave_deterministically() {
    let mut engine = match ClipStretchAlgorithmEngine::new(48_000) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let _ = engine.register_clip(make_clip(1, MaterialHint::DrumsPercussion, 48_000));

    let reject_req = ModeSwitchRequest {
        clip_id: 1,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::TransientPercussion,
            ratio: 6.0,
            out_of_bounds_policy: RatioOutOfBoundsPolicy::Reject,
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: false,
        reason: "测试拒绝越界".to_string(),
    };
    let reject_res = engine.switch_clip_mode(&reject_req);
    assert!(matches!(
        reject_res,
        Err(ClipStretchError::RatioAboveMaximum { .. })
    ));

    let clamp_req = ModeSwitchRequest {
        clip_id: 1,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::TransientPercussion,
            ratio: 6.0,
            out_of_bounds_policy: RatioOutOfBoundsPolicy::ClampToBounds,
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: true,
        reason: "测试钳制边界".to_string(),
    };
    let clamp_res = match engine.switch_clip_mode(&clamp_req) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(clamp_res.applied_params.ratio, 4.0);
    assert_eq!(clamp_res.effective_duration_samples, 192_000);
    assert!(
        clamp_res
            .warnings
            .contains(&ModeSwitchWarning::RatioClampedToSafeBound)
    );

    let fallback_req = ModeSwitchRequest {
        clip_id: 1,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::TransientPercussion,
            ratio: 6.0,
            out_of_bounds_policy: RatioOutOfBoundsPolicy::FallbackAlgorithm,
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: true,
        reason: "测试回退兼容算法".to_string(),
    };
    let fallback_res = match engine.switch_clip_mode(&fallback_req) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        fallback_res.applied_params.mode,
        StretchAlgorithmMode::ComplexPro
    );
    assert!(
        fallback_res
            .warnings
            .contains(&ModeSwitchWarning::FallbackAlgorithmApplied)
    );

    let bypass_req = ModeSwitchRequest {
        clip_id: 1,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::FormantPreserving,
            ratio: 0.1,
            out_of_bounds_policy: RatioOutOfBoundsPolicy::SplitToBypass,
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: true,
        reason: "测试超限旁通".to_string(),
    };
    let bypass_res = match engine.switch_clip_mode(&bypass_req) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(bypass_res.applied_params.mode, StretchAlgorithmMode::Bypass);
    assert_eq!(bypass_res.applied_params.ratio, 1.0);
    assert!(
        bypass_res
            .warnings
            .contains(&ModeSwitchWarning::BypassForcedForExtremeRatio)
    );
}

#[test]
fn formant_and_transient_compatibility_rules_enforced() {
    let mut engine = match ClipStretchAlgorithmEngine::new(96_000) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let mut clip = make_clip(2, MaterialHint::LeadVocal, 96_000);
    clip.sample_rate_hz = 96_000;
    let _ = engine.register_clip(clip);

    let bad_formant = ModeSwitchRequest {
        clip_id: 2,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::TransientPercussion,
            ratio: 1.2,
            formant: FormantConfig::auto_preserved(),
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: false,
        reason: "测试不支持共振峰".to_string(),
    };
    assert!(matches!(
        engine.switch_clip_mode(&bad_formant),
        Err(ClipStretchError::UnsupportedFormantMode { .. })
    ));

    let fallback_formant = ModeSwitchRequest {
        allow_fallback_on_conflict: true,
        ..bad_formant
    };
    let decided = match engine.switch_clip_mode(&fallback_formant) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        decided.applied_params.formant.mode,
        FormantPreservationMode::Disabled
    );
    assert!(
        decided
            .warnings
            .contains(&ModeSwitchWarning::FormantAutoDisabledForMode)
    );
    assert_eq!(decided.lookahead_samples, 512);

    let shift_ok = ModeSwitchRequest {
        clip_id: 2,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::FormantPreserving,
            ratio: 1.25,
            formant: FormantConfig {
                mode: FormantPreservationMode::ShiftSemitones,
                shift_semitones: 3.5,
                envelope_resolution_bins: 256,
                preserve_spectral_tilt: true,
                blend_factor: 0.9,
            },
            transient: TransientConfig::soft_harmonic(),
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: false,
        reason: "切换至共振峰保留".to_string(),
    };
    let ok_res = match engine.switch_clip_mode(&shift_ok) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(ok_res.lookahead_samples, 3_072);
    assert_eq!(
        ok_res.applied_params.transient.mode,
        TransientProtectionMode::SoftPreserve
    );

    let shift_oob = ModeSwitchRequest {
        clip_id: 2,
        target_params: StretchParameters {
            mode: StretchAlgorithmMode::FormantPreserving,
            ratio: 1.25,
            formant: FormantConfig {
                mode: FormantPreservationMode::ShiftSemitones,
                shift_semitones: 30.0,
                envelope_resolution_bins: 256,
                preserve_spectral_tilt: true,
                blend_factor: 1.0,
            },
            ..StretchParameters::bypass()
        },
        allow_fallback_on_conflict: true,
        reason: "共振峰偏移越界".to_string(),
    };
    assert!(matches!(
        engine.switch_clip_mode(&shift_oob),
        Err(ClipStretchError::FormantShiftOutOfBounds { .. })
    ));
}

#[test]
fn tape_varispeed_couples_pitch_with_ratio() {
    let pitch = ClipStretchAlgorithmEngine::compute_effective_pitch_semitones(
        StretchAlgorithmMode::TapeVarispeed,
        2.0,
        0.0,
    );
    let val = match pitch {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!((val - (-12.0)).abs() < 1e-6);

    let half_speed = ClipStretchAlgorithmEngine::compute_effective_pitch_semitones(
        StretchAlgorithmMode::TapeVarispeed,
        0.5,
        2.0,
    );
    let half_val = match half_speed {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!((half_val - 14.0).abs() < 1e-6);
}

#[test]
fn batch_atomic_rollback_and_snapshot_restore() {
    let mut engine = match ClipStretchAlgorithmEngine::new(48_000) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let _ = engine.register_clip(make_clip(1, MaterialHint::BackingHarmony, 48_000));
    let _ = engine.register_clip(make_clip(2, MaterialHint::DrumsPercussion, 48_000));
    let _ = engine.set_clip_locked(2, true);
    let _ = engine.create_snapshot(100);

    let before_fp = engine.audit_report().fingerprint_fnv1a64;

    let atomic_fail = vec![
        ModeSwitchRequest {
            clip_id: 1,
            target_params: StretchParameters {
                mode: StretchAlgorithmMode::PolyphonicHarmony,
                ratio: 1.5,
                ..StretchParameters::bypass()
            },
            allow_fallback_on_conflict: true,
            reason: "合法切换".to_string(),
        },
        ModeSwitchRequest {
            clip_id: 999,
            target_params: StretchParameters::bypass(),
            allow_fallback_on_conflict: false,
            reason: "缺失片段".to_string(),
        },
    ];
    assert!(matches!(
        engine.batch_switch_modes(&atomic_fail, true),
        Err(ClipStretchError::ClipNotFound { clip_id: 999 })
    ));
    assert_eq!(engine.audit_report().fingerprint_fnv1a64, before_fp);

    let non_atomic = vec![
        ModeSwitchRequest {
            clip_id: 1,
            target_params: StretchParameters {
                mode: StretchAlgorithmMode::PolyphonicHarmony,
                ratio: 1.5,
                ..StretchParameters::bypass()
            },
            allow_fallback_on_conflict: true,
            reason: "复音切换".to_string(),
        },
        ModeSwitchRequest {
            clip_id: 2,
            target_params: StretchParameters::bypass(),
            allow_fallback_on_conflict: true,
            reason: "锁定跳过".to_string(),
        },
    ];
    let report = match engine.batch_switch_modes(&non_atomic, false) {
        Ok(val) => val,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.succeeded.len(), 1);
    assert!(report.skipped_locked.contains(&2));
    assert!(report.failed.is_empty());

    assert!(engine.restore_snapshot(100).is_ok());
    assert_eq!(engine.audit_report().fingerprint_fnv1a64, before_fp);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let sample_errors = [
        ClipStretchError::InvalidSampleRate { rate_hz: 100 },
        ClipStretchError::RatioBelowMinimum {
            mode: StretchAlgorithmMode::FormantPreserving,
            requested: 0.1,
            min_allowed: 0.4,
        },
        ClipStretchError::UnsupportedFormantMode {
            mode: StretchAlgorithmMode::TapeVarispeed,
        },
        ClipStretchError::ClipLocked { clip_id: 42 },
        ClipStretchError::EmptyBatch,
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
