use super::*;

fn default_policy(mode: OverflowDegradationMode) -> OverflowPolicy {
    OverflowPolicy {
        high_watermark_ratio: 0.75,
        critical_watermark_ratio: 0.95,
        steal_fade_out_samples: 64,
        mode,
        fallback_to_mono_on_critical: false,
        max_stolen_per_block: 8,
    }
}

fn mono_param(id: u32) -> ParameterModCapability {
    ParameterModCapability {
        param_id: id,
        name: String::from("主音量"),
        domain: ModulationDomain::MonophonicGlobal,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.8,
        max_mod_depth: 0.5,
        supports_poly_mod: false,
        supports_note_expression: false,
        is_stepped: false,
    }
}

fn poly_param(id: u32) -> ParameterModCapability {
    ParameterModCapability {
        param_id: id,
        name: String::from("滤波截止"),
        domain: ModulationDomain::PolyphonicPerVoice,
        min_value: 20.0,
        max_value: 20_000.0,
        default_value: 1_200.0,
        max_mod_depth: 1.0,
        supports_poly_mod: true,
        supports_note_expression: true,
        is_stepped: false,
    }
}

#[test]
fn voice_info_validation_and_helpers() {
    let valid = ClapVoiceInfo::new(8, 16, ClapVoiceInfoFlag::SupportsOverlappingNotes.bit());
    assert!(valid.is_ok());
    if let Ok(v) = valid {
        assert!(v.is_polyphonic());
        assert!(!v.is_monophonic());
        assert!(v.supports_overlapping_notes());
        assert_eq!(v.headroom_voices(), 8);
        assert!((v.utilization_ratio(4) - 0.25).abs() < 1e-6);
    }

    assert!(matches!(
        ClapVoiceInfo::new(0, 8, 0),
        Err(VoiceInfoSpecError::InvalidVoiceCount { .. })
    ));
    assert!(matches!(
        ClapVoiceInfo::new(16, 8, 0),
        Err(VoiceInfoSpecError::InvalidVoiceCapacity { .. })
    ));
    assert!(matches!(
        ClapVoiceInfo::new(4, 8, 1 << 5),
        Err(VoiceInfoSpecError::InvalidFlags { .. })
    ));
}

#[test]
fn voice_info_update_policies_behave_correctly() {
    let current = match ClapVoiceInfo::new(8, 8, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let next = match ClapVoiceInfo::new(4, 4, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };

    assert!(matches!(
        validate_voice_info_update(
            current,
            next,
            0,
            true,
            VoiceInfoUpdatePolicy::RequireAudioDeactivate
        ),
        Err(VoiceInfoSpecError::VoiceInfoUpdateBlocked { .. })
    ));

    assert!(matches!(
        validate_voice_info_update(
            current,
            next,
            2,
            false,
            VoiceInfoUpdatePolicy::AllowHotSwapWhenIdle
        ),
        Err(VoiceInfoSpecError::VoiceInfoUpdateBlocked { .. })
    ));

    let res = validate_voice_info_update(
        current,
        next,
        6,
        true,
        VoiceInfoUpdatePolicy::DynamicResizeWithDegradation,
    );
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.requires_reclaim_count, 2);
        assert!(r.summary_zh.contains("2"));
    }
}

#[test]
fn mono_poly_modulation_boundaries_are_enforced() {
    let info = match ClapVoiceInfo::new(4, 4, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut coord = match VoicePoolCoordinator::new(
        info,
        default_policy(OverflowDegradationMode::StealOldest),
        ModulationBoundaryRule::default(),
    ) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };

    let mut invalid_mono = mono_param(1);
    invalid_mono.supports_poly_mod = true;
    assert!(matches!(
        coord.register_parameter(invalid_mono),
        Err(VoiceInfoSpecError::MonoParamDeclaredPolyMod { param_id: 1 })
    ));

    assert!(coord.register_parameter(mono_param(10)).is_ok());
    assert!(coord.register_parameter(poly_param(20)).is_ok());
    assert!(
        coord
            .trigger_note_on(100, 0, 0, 60, 0.9, VoicePriorityClass::Normal, 0)
            .is_ok()
    );

    let poly_on_mono = ModulationEvent {
        param_id: 10,
        target: VoiceTarget::NoteId { note_id: 100 },
        amount: 0.2,
        offset_frames: 0,
        is_poly_offset: true,
    };
    assert!(matches!(
        coord.apply_modulation(&poly_on_mono),
        Err(VoiceInfoSpecError::MonoParamPolyModRejected { param_id: 10 })
    ));

    let clamped_global = ModulationEvent {
        param_id: 10,
        target: VoiceTarget::Global,
        amount: 0.9,
        offset_frames: 0,
        is_poly_offset: false,
    };
    let d_global = coord.apply_modulation(&clamped_global);
    assert!(matches!(
        d_global,
        Ok(ModulationBoundaryDecision::ClampAndAcceptGlobal { clamped_amount })
            if (clamped_amount - 0.5).abs() < 1e-6
    ));
    assert_eq!(coord.global_mod_value(10), Some(0.5));

    let poly_ok = ModulationEvent {
        param_id: 20,
        target: VoiceTarget::NoteId { note_id: 100 },
        amount: 0.75,
        offset_frames: 8,
        is_poly_offset: true,
    };
    let d_poly = coord.apply_modulation(&poly_ok);
    assert!(matches!(
        d_poly,
        Ok(ModulationBoundaryDecision::AcceptPerVoice { voice_id: 1, amount })
            if (amount - 0.75).abs() < 1e-6
    ));
    assert!(coord.verify_invariants().is_ok());
}

#[test]
fn overflow_steals_oldest_and_protects_pinned_voices() {
    let info = match ClapVoiceInfo::new(2, 2, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut coord = match VoicePoolCoordinator::new(
        info,
        default_policy(OverflowDegradationMode::StealOldest),
        ModulationBoundaryRule::default(),
    ) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };

    assert!(
        coord
            .trigger_note_on(1, 0, 0, 60, 0.8, VoicePriorityClass::Pinned, 0)
            .is_ok()
    );
    coord.advance_samples(100);
    assert!(
        coord
            .trigger_note_on(2, 0, 0, 64, 0.7, VoicePriorityClass::Normal, 16)
            .is_ok()
    );
    coord.advance_samples(50);

    let stolen = coord.trigger_note_on(3, 0, 0, 67, 0.9, VoicePriorityClass::Normal, 32);
    assert!(matches!(
        stolen,
        Ok(DegradationAction::StolenVoice {
            victim_voice_id: 2,
            new_voice_id: 3,
            fade_out_samples: 64,
            ..
        })
    ));
    assert!(coord.active_voice(1).is_some());
    assert!(coord.active_voice(2).is_none());
    assert!(coord.active_voice(3).is_some());
    assert!(coord.verify_invariants().is_ok());
}

#[test]
fn overflow_soft_fold_mono_fallback_reuses_voice() {
    let info = match ClapVoiceInfo::new(1, 1, 0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut policy = default_policy(OverflowDegradationMode::SoftFoldMonoFallback);
    policy.fallback_to_mono_on_critical = true;
    let mut coord = match VoicePoolCoordinator::new(info, policy, ModulationBoundaryRule::default())
    {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };

    assert!(
        coord
            .trigger_note_on(10, 0, 0, 48, 0.8, VoicePriorityClass::Normal, 0)
            .is_ok()
    );
    assert_eq!(
        coord.current_degradation_level(),
        DegradationLevel::EmergencyMonoFold
    );

    let folded = coord.trigger_note_on(11, 0, 0, 52, 0.9, VoicePriorityClass::Normal, 12);
    assert!(matches!(
        folded,
        Ok(DegradationAction::FoldedToMonophonic {
            target_voice_id: 1,
            ..
        })
    ));
    assert_eq!(coord.active_count(), 1);
    assert_eq!(coord.active_voice(1).map(|v| v.key), Some(52));
    assert!(coord.verify_invariants().is_ok());
}

#[test]
fn overlapping_notes_and_fingerprint_determinism() {
    let info = match ClapVoiceInfo::new(4, 4, ClapVoiceInfoFlag::SupportsOverlappingNotes.bit()) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut coord = match VoicePoolCoordinator::new(
        info,
        default_policy(OverflowDegradationMode::StealQuietest),
        ModulationBoundaryRule::default(),
    ) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };

    assert!(
        coord
            .trigger_note_on(1, 0, 0, 60, 0.8, VoicePriorityClass::Normal, 0)
            .is_ok()
    );
    assert!(
        coord
            .trigger_note_on(2, 0, 0, 60, 0.6, VoicePriorityClass::Normal, 4)
            .is_ok()
    );
    let fp1 = coord.deterministic_fingerprint();
    let fp2 = coord.deterministic_fingerprint();
    assert_eq!(fp1, fp2);
    assert_eq!(
        coord
            .active_voice(1)
            .map(|v| v.overlapping_with.contains(&2)),
        Some(true)
    );
    assert_eq!(
        coord
            .active_voice(2)
            .map(|v| v.overlapping_with.contains(&1)),
        Some(true)
    );
    assert!(coord.retire_voice(1).is_ok());
    assert_eq!(
        coord.active_voice(2).map(|v| v.overlapping_with.is_empty()),
        Some(true)
    );
    assert!(coord.verify_invariants().is_ok());
}

#[test]
fn error_messages_are_simplified_chinese_and_state_transitions_checked() {
    let err = VoiceInfoSpecError::MonoParamPolyModRejected { param_id: 42 };
    let msg = err.to_string();
    assert!(msg.contains("单音参数"));
    assert!(msg.contains("42"));

    assert!(VoiceState::Idle.can_transition_to(VoiceState::Attack));
    assert!(!VoiceState::Idle.can_transition_to(VoiceState::Release));
    assert!(VoiceState::StealingFadeOut.can_transition_to(VoiceState::Retired));
    assert!(!VoiceState::Retired.can_transition_to(VoiceState::Sustain));
}
