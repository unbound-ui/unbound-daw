use super::{
    AntiAliasingMode, ContextBudget, ContextPolicyRule, ConversionRatio, DitherRoundingHint,
    ExecutionContext, FallbackReason, FilterCutoffMode, FilterSpec, PhaseResponseMode, ProfileId,
    QualityTierSpec, ResamplerAlgorithm, ResamplerPolicyError, ResamplerPolicyProfile,
    ResamplerSessionTracker, ResolutionRequest, RuleId, SessionId, SrcQualityTier,
    StandardSampleRate, TransitionReason, WindowFunction, calculate_transition_crossfade_samples,
};

type TestOutcome = Result<(), Box<dyn std::error::Error>>;

#[test]
fn test_identifier_validation_and_chinese_errors() -> TestOutcome {
    let ok_profile = ProfileId::new("studio-main")?;
    assert_eq!(ok_profile.as_str(), "studio-main");
    assert_eq!(ok_profile.to_string(), "studio-main");

    let empty_err = ProfileId::new("   ").err();
    assert!(matches!(
        empty_err,
        Some(ResamplerPolicyError::EmptyIdentifier { .. })
    ));
    if let Some(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let long_raw = "a".repeat(65);
    let long_err = RuleId::new(&long_raw).err();
    assert!(matches!(
        long_err,
        Some(ResamplerPolicyError::IdentifierTooLong { .. })
    ));
    if let Some(err) = long_err {
        assert!(err.to_string().contains("长度超出限制"));
    }

    let ctrl_err = RuleId::new("bad\nid").err();
    assert!(matches!(
        ctrl_err,
        Some(ResamplerPolicyError::InvalidThreshold { .. })
    ));

    let zero_session = SessionId::new(0).err();
    assert!(matches!(
        zero_session,
        Some(ResamplerPolicyError::EmptyIdentifier { .. })
    ));
    let valid_session = SessionId::new(42)?;
    assert_eq!(valid_session.value(), 42);
    assert_eq!(valid_session.to_string(), "42");
    Ok(())
}

#[test]
fn test_standard_sample_rate_families_and_bounds() -> TestOutcome {
    let r44 = StandardSampleRate::from_hz(44_100)?;
    let r88 = StandardSampleRate::from_hz(88_200)?;
    let r48 = StandardSampleRate::from_hz(48_000)?;
    let r96 = StandardSampleRate::from_hz(96_000)?;
    let r192 = StandardSampleRate::from_hz(192_000)?;

    assert!(r44.is_base_44k1_family());
    assert!(r88.is_base_44k1_family());
    assert!(!r44.is_high_rate());
    assert!(r88.is_high_rate());
    assert!(r48.is_base_48k_family());
    assert!(r96.is_base_48k_family());
    assert!(r192.is_high_rate());
    assert_eq!(r48.label_zh(), "48000 Hz");

    let custom = StandardSampleRate::from_hz(64_000)?;
    assert_eq!(custom, StandardSampleRate::Custom(64_000));
    assert_eq!(custom.hz(), 64_000);

    let too_low = StandardSampleRate::from_hz(4_000).err();
    assert!(matches!(
        too_low,
        Some(ResamplerPolicyError::InvalidSampleRate { hz: 4_000 })
    ));
    if let Some(err) = too_low {
        assert!(err.to_string().contains("无效采样率"));
    }

    let too_high = StandardSampleRate::from_hz(1_536_000).err();
    assert!(matches!(
        too_high,
        Some(ResamplerPolicyError::InvalidSampleRate { hz: 1_536_000 })
    ));
    Ok(())
}

#[test]
fn test_conversion_ratio_reduction_and_frame_rounding() -> TestOutcome {
    let ratio = ConversionRatio::from_sample_rates(44_100, 48_000)?;
    assert_eq!(ratio.numerator, 160);
    assert_eq!(ratio.denominator, 147);
    assert!(ratio.is_upsampling());
    assert!(!ratio.is_downsampling());
    assert!(!ratio.is_identity());
    assert!(!ratio.is_integer_factor());
    assert!(ratio.is_family_cross_rate());
    assert_eq!(ratio.output_frames_floor(147), 160);
    assert_eq!(ratio.output_frames_ceil(147), 160);
    assert_eq!(ratio.output_frames_floor(100), 108);
    assert_eq!(ratio.output_frames_ceil(100), 109);
    assert_eq!(ratio.input_frames_for_output(160), 147);

    let int_down = ConversionRatio::from_sample_rates(96_000, 48_000)?;
    assert_eq!(int_down.numerator, 1);
    assert_eq!(int_down.denominator, 2);
    assert!(int_down.is_downsampling());
    assert!(int_down.is_integer_factor());
    assert!(!int_down.is_family_cross_rate());
    assert!(int_down.is_within_bounds(0.25, 4.0));
    assert!(!int_down.is_within_bounds(1.0, 4.0));

    let same = ConversionRatio::from_sample_rates(48_000, 48_000)?;
    assert!(same.is_identity());
    assert!(!same.is_family_cross_rate());
    Ok(())
}

#[test]
fn test_filter_spec_validation_and_acoustic_estimates() -> TestOutcome {
    let spec = FilterSpec {
        taps_per_phase: 256,
        polyphase_phases: 2_048,
        passband_ratio: 0.95,
        transition_band_ratio: 0.05,
        stopband_attenuation_db: 144.0,
        passband_ripple_db: 0.002,
        cutoff_mode: FilterCutoffMode::PassbandPreserving,
        window: WindowFunction::Kaiser,
        kaiser_beta: 14.8,
        anti_aliasing: AntiAliasingMode::Brickwall,
    };
    spec.validate()?;
    assert!(spec.is_transparent_for_mastering());

    let ratio = ConversionRatio::from_sample_rates(96_000, 48_000)?;
    let nyquist = spec.nyquist_hz(ratio);
    assert!((nyquist - 24_000.0).abs() < 1e-6);
    assert!(spec.effective_cutoff_hz(ratio) > 22_000.0);

    let zero_delay = spec.estimated_group_delay_samples(PhaseResponseMode::ZeroLatency, ratio);
    let min_delay = spec.estimated_group_delay_samples(PhaseResponseMode::MinimumPhase, ratio);
    let mid_delay = spec.estimated_group_delay_samples(PhaseResponseMode::IntermediatePhase, ratio);
    let lin_delay = spec.estimated_group_delay_samples(PhaseResponseMode::LinearPhase, ratio);
    assert!(zero_delay < min_delay);
    assert!(min_delay < mid_delay);
    assert!(mid_delay < lin_delay);

    assert_eq!(
        spec.estimated_pre_ringing_samples(PhaseResponseMode::ZeroLatency, ratio),
        0
    );
    assert_eq!(
        spec.estimated_pre_ringing_samples(PhaseResponseMode::MinimumPhase, ratio),
        0
    );
    assert!(spec.estimated_pre_ringing_samples(PhaseResponseMode::LinearPhase, ratio) > 0);

    let mut bad = spec.clone();
    bad.taps_per_phase = 0;
    assert!(matches!(
        bad.validate().err(),
        Some(ResamplerPolicyError::InvalidThreshold { .. })
    ));

    let mut bad_band = spec;
    bad_band.passband_ratio = 0.9;
    bad_band.transition_band_ratio = 0.3;
    assert!(matches!(
        bad_band.validate().err(),
        Some(ResamplerPolicyError::InvalidThreshold { .. })
    ));
    Ok(())
}

#[test]
fn test_identity_bypass_and_varispeed_override() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let bypass_req =
        ResolutionRequest::new(ExecutionContext::RealtimeMonitoring, 48_000, 48_000, 2);
    let bypass_res = profile.resolve(&bypass_req)?;
    assert!(bypass_res.bypassed);
    assert_eq!(bypass_res.phase.group_delay_samples, 0);
    assert_eq!(bypass_res.estimated_cpu_per_mille, 0);
    assert!(bypass_res.summary_zh().contains("直通旁路"));

    let mut varispeed_req =
        ResolutionRequest::new(ExecutionContext::RealtimePlayback, 48_000, 48_000, 2);
    varispeed_req.require_varispeed = true;
    let varispeed_res = profile.resolve(&varispeed_req)?;
    assert!(!varispeed_res.bypassed);
    assert!(varispeed_res.phase.is_causal);
    Ok(())
}

#[test]
fn test_realtime_rejects_linear_phase_and_falls_back_to_causal() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let mut req = ResolutionRequest::new(ExecutionContext::RealtimeMonitoring, 44_100, 48_000, 2);
    req.requested_tier = Some(SrcQualityTier::Mastering);
    req.requested_phase = Some(PhaseResponseMode::LinearPhase);

    let decision = profile.resolve(&req)?;
    assert!(!decision.bypassed);
    assert!(decision.downgraded);
    assert!(decision.phase.is_causal);
    assert_eq!(decision.phase.pre_ringing_samples, 0);
    assert_eq!(
        decision.fallback_reason,
        Some(FallbackReason::PhaseNotAllowedInContext)
    );
    assert!(decision.trace.len() >= 2);
    assert!(decision.trace.iter().any(|step| !step.accepted));
    assert!(decision.trace.iter().any(|step| step.accepted));
    Ok(())
}

#[test]
fn test_offline_mastering_selects_linear_phase_brickwall() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let req = ResolutionRequest::new(ExecutionContext::OfflineMastering, 44_100, 96_000, 2);
    let decision = profile.resolve(&req)?;
    assert!(!decision.bypassed);
    assert_eq!(decision.selected_tier, SrcQualityTier::Mastering);
    assert_eq!(
        decision.selected_algorithm,
        ResamplerAlgorithm::FftOverlapSave
    );
    assert_eq!(decision.phase.mode, PhaseResponseMode::LinearPhase);
    assert_eq!(decision.dither_hint, DitherRoundingHint::TriangularDither);
    assert!(!decision.downgraded);
    assert!(decision.summary_zh().contains("母带级"));
    Ok(())
}

#[test]
fn test_cross_family_quality_boost_on_offline_bounce() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let same_family_req =
        ResolutionRequest::new(ExecutionContext::OfflineBounce, 48_000, 96_000, 2);
    let same_family = profile.resolve(&same_family_req)?;
    assert!(!same_family.cross_family_boosted);
    assert_eq!(same_family.selected_tier, SrcQualityTier::Ultra);

    let cross_family_req =
        ResolutionRequest::new(ExecutionContext::OfflineBounce, 44_100, 48_000, 2);
    let cross_family = profile.resolve(&cross_family_req)?;
    assert!(cross_family.cross_family_boosted);
    assert_eq!(cross_family.selected_tier, SrcQualityTier::Mastering);
    Ok(())
}

#[test]
fn test_thermal_throttle_downgrades_realtime_tier() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let mut cool_req =
        ResolutionRequest::new(ExecutionContext::RealtimePlayback, 44_100, 48_000, 2);
    cool_req.current_cpu_load_per_mille = 300;
    let cool = profile.resolve(&cool_req)?;
    assert!(!cool.thermally_throttled);
    assert_eq!(cool.selected_tier, SrcQualityTier::High);

    let mut hot_req = cool_req;
    hot_req.current_cpu_load_per_mille = 820;
    let hot = profile.resolve(&hot_req)?;
    assert!(hot.thermally_throttled);
    assert!(hot.downgraded);
    assert!(hot.selected_tier.rank() < cool.selected_tier.rank());
    assert_eq!(
        hot.fallback_reason,
        Some(FallbackReason::ThermalThrottleActive)
    );
    Ok(())
}

#[test]
fn test_invalid_channels_and_ratio_bounds_return_errors() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;

    let zero_ch = ResolutionRequest::new(ExecutionContext::RealtimePlayback, 44_100, 48_000, 0);
    assert!(matches!(
        profile.resolve(&zero_ch).err(),
        Some(ResamplerPolicyError::InvalidChannelCount { channels: 0 })
    ));

    let too_many_ch =
        ResolutionRequest::new(ExecutionContext::RealtimePlayback, 44_100, 48_000, 96);
    assert!(matches!(
        profile.resolve(&too_many_ch).err(),
        Some(ResamplerPolicyError::InvalidChannelCount { channels: 96 })
    ));

    let extreme_ratio = ResolutionRequest::new(ExecutionContext::OfflineBounce, 8_000, 384_000, 2);
    assert!(matches!(
        profile.resolve(&extreme_ratio).err(),
        Some(ResamplerPolicyError::UnsupportedConversionRatio { .. })
    ));
    Ok(())
}

#[test]
fn test_rule_locking_duplicates_and_audit_report() -> TestOutcome {
    let mut profile = ResamplerPolicyProfile::default_studio_profile()?;
    let report = profile.audit_profile();
    assert!(report.is_healthy());
    assert_eq!(report.total_tiers, 6);
    assert_eq!(report.total_rules, 9);
    assert!(report.missing_contexts.is_empty());

    let fp_before = profile.fingerprint_fnv1a64();
    let rule_id = RuleId::new("rule-offline-bounce")?;
    profile.set_rule_locked(&rule_id, true)?;
    let fp_locked = profile.fingerprint_fnv1a64();
    assert_ne!(fp_before, fp_locked);

    assert!(matches!(
        profile.remove_rule(&rule_id).err(),
        Some(ResamplerPolicyError::RuleLocked { .. })
    ));

    profile.set_rule_locked(&rule_id, false)?;
    let removed = profile.remove_rule(&rule_id)?;
    assert_eq!(removed.id, rule_id);

    let degraded_report = profile.audit_profile();
    assert!(!degraded_report.is_healthy());
    assert!(
        degraded_report
            .missing_contexts
            .contains(&ExecutionContext::OfflineBounce)
    );

    let bad_rule = ContextPolicyRule {
        id: RuleId::new("bad-rt-linear")?,
        context: ExecutionContext::RealtimeMonitoring,
        preferred_tier: SrcQualityTier::Standard,
        preferred_phase: PhaseResponseMode::LinearPhase,
        fallback_tiers: vec![SrcQualityTier::Economy],
        fallback_phases: vec![PhaseResponseMode::ZeroLatency],
        budget: ContextBudget::default_for_context(ExecutionContext::RealtimeMonitoring),
        locked: false,
        priority: 10,
    };
    assert!(matches!(
        profile.register_rule(bad_rule).err(),
        Some(ResamplerPolicyError::IncompatiblePhaseMode { .. })
    ));
    Ok(())
}

#[test]
fn test_low_latency_and_archival_mastering_presets() -> TestOutcome {
    let live = ResamplerPolicyProfile::default_low_latency_profile()?;
    assert!(live.audit_profile().is_healthy());
    let live_req = ResolutionRequest::new(ExecutionContext::RealtimePlayback, 44_100, 48_000, 2);
    let live_dec = live.resolve(&live_req)?;
    assert_eq!(live_dec.selected_tier, SrcQualityTier::Economy);
    assert_eq!(live_dec.phase.mode, PhaseResponseMode::ZeroLatency);

    let master = ResamplerPolicyProfile::default_archival_mastering_profile()?;
    assert!(master.audit_profile().is_healthy());
    let master_req = ResolutionRequest::new(ExecutionContext::OfflineBounce, 48_000, 96_000, 2);
    let master_dec = master.resolve(&master_req)?;
    assert_eq!(master_dec.selected_tier, SrcQualityTier::Mastering);
    assert_eq!(master_dec.phase.mode, PhaseResponseMode::LinearPhase);
    assert_ne!(live.fingerprint_fnv1a64(), master.fingerprint_fnv1a64());
    Ok(())
}

#[test]
fn test_session_tracker_offline_roundtrip_and_crossfade() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;
    let mut tracker = ResamplerSessionTracker::new();
    let sid = SessionId::new(1001)?;

    let rt_req = ResolutionRequest::new(ExecutionContext::RealtimePlayback, 44_100, 48_000, 2);
    let rt_dec = profile.resolve(&rt_req)?;
    tracker.open_session(sid, rt_dec.clone())?;
    assert_eq!(tracker.active_count(), 1);
    assert!(tracker.total_estimated_cpu_per_mille() > 0);
    assert!(tracker.total_estimated_memory_kib() > 0);

    let dup_err = tracker.open_session(sid, rt_dec.clone()).err();
    assert!(matches!(
        dup_err,
        Some(ResamplerPolicyError::DuplicateSessionId { .. })
    ));

    let same_xfade = calculate_transition_crossfade_samples(&rt_dec, &rt_dec);
    assert_eq!(same_xfade, 0);

    let off_req = ResolutionRequest::new(ExecutionContext::OfflineMastering, 44_100, 48_000, 2);
    let off_dec = profile.resolve(&off_req)?;
    let start_rec =
        tracker.apply_transition(sid, off_dec.clone(), TransitionReason::OfflineExportStart)?;
    assert_eq!(start_rec.from_tier, rt_dec.selected_tier);
    assert_eq!(start_rec.to_tier, SrcQualityTier::Mastering);
    assert!(start_rec.group_delay_delta_samples > 0);
    assert!(start_rec.crossfade_samples >= 32);

    let restored_opt = tracker.end_offline_export(sid)?;
    assert!(restored_opt.is_some());
    if let Some(rec) = restored_opt {
        assert_eq!(rec.reason, TransitionReason::OfflineExportComplete);
        assert_eq!(rec.to_tier, rt_dec.selected_tier);
        assert_eq!(rec.to_phase, rt_dec.phase.mode);
        assert!(rec.group_delay_delta_samples < 0);
    }

    let closed = tracker.close_session(sid)?;
    assert_eq!(closed.transition_count, 3);
    assert_eq!(tracker.active_count(), 0);
    assert!(matches!(
        tracker.close_session(sid).err(),
        Some(ResamplerPolicyError::SessionNotFound { .. })
    ));
    Ok(())
}

#[test]
fn test_tier_spec_validation_and_label_coverage() -> TestOutcome {
    let invalid_cpu = QualityTierSpec {
        tier: SrcQualityTier::Draft,
        algorithm: ResamplerAlgorithm::ZeroOrderHold,
        default_phase: PhaseResponseMode::ZeroLatency,
        filter: FilterSpec {
            taps_per_phase: 2,
            polyphase_phases: 1,
            passband_ratio: 0.7,
            transition_band_ratio: 0.3,
            stopband_attenuation_db: 30.0,
            passband_ripple_db: 1.0,
            cutoff_mode: FilterCutoffMode::FixedNyquistRatio,
            window: WindowFunction::Rectangular,
            kaiser_beta: 0.0,
            anti_aliasing: AntiAliasingMode::Disabled,
        },
        cpu_cost_per_mille_stereo_48k: 0,
        memory_kib_per_channel: 4,
        supports_varispeed: true,
        supports_arbitrary_ratio: true,
        dither_hint: DitherRoundingHint::None,
    };
    assert!(matches!(
        invalid_cpu.validate().err(),
        Some(ResamplerPolicyError::InvalidCpuBudget { limit_per_mille: 0 })
    ));

    for ctx in ExecutionContext::all() {
        assert!(!ctx.label_zh().is_empty());
        assert_eq!(ctx.is_realtime(), !ctx.is_offline());
        let budget = ContextBudget::default_for_context(ctx);
        budget.validate()?;
    }
    for tier in SrcQualityTier::all() {
        assert!(!tier.label_zh().is_empty());
    }
    Ok(())
}

#[test]
fn test_budget_exhaustion_when_latency_override_is_zero() -> TestOutcome {
    let profile = ResamplerPolicyProfile::default_studio_profile()?;
    let mut req = ResolutionRequest::new(ExecutionContext::OfflineMastering, 44_100, 96_000, 2);
    req.latency_override_samples = Some(0);
    let err = profile.resolve(&req).err();
    assert!(matches!(
        err,
        Some(ResamplerPolicyError::FallbackChainExhausted { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("所有候选质量档位均未满足约束"));
    }
    Ok(())
}
