use std::collections::{BTreeMap, BTreeSet};

use super::{
    AlgorithmFamily, CapabilityFlag, ClipNegotiationRequest, DiagnosticSeverity, EngineDescriptor,
    ExecutionContext, MaterialProfile, NegotiationPolicy, PitchStretchEngineRegistry, QualityTier,
    QualityTierProfile, RegistryError, TierSwitchTrigger,
};

fn build_registry() -> PitchStretchEngineRegistry {
    match PitchStretchEngineRegistry::with_builtin_engines() {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化内置引擎注册表失败：{}", err);
            PitchStretchEngineRegistry::new()
        }
    }
}

fn base_request(clip_id: &str, context: ExecutionContext) -> ClipNegotiationRequest {
    ClipNegotiationRequest {
        clip_id: clip_id.to_string(),
        context,
        material: MaterialProfile::PolyphonicMix,
        sample_rate_hz: 48_000,
        channel_count: 2,
        stretch_ratio_ppm: 1_250_000,
        pitch_shift_cents: 200,
        requested_tier: QualityTier::Studio,
        preferred_engine_id: None,
        required_capabilities: BTreeSet::from([CapabilityFlag::PhaseCoherentStereo]),
        preferred_capabilities: BTreeSet::from([CapabilityFlag::TransientPreservation]),
        max_latency_samples: None,
        max_cpu_cost_permille: None,
        policy: NegotiationPolicy::GracefulFallback,
    }
}

#[test]
fn builtin_registry_loads_and_exposes_capability_matrix() {
    let reg = build_registry();
    assert_eq!(reg.list_engines().len(), 3);
    assert!(reg.get_engine("unbound.hps.polyphonic").is_some());
    assert!(reg.get_engine("unbound.wsola.transient").is_some());
    assert!(reg.get_engine("unbound.spectral.formant").is_some());

    let matrix = reg.capability_matrix();
    assert_eq!(matrix.len(), 3);
    let hps_caps = matrix.get("unbound.hps.polyphonic");
    assert!(hps_caps.is_some());
    if let Some(per_tier) = hps_caps {
        assert!(per_tier.contains_key(&QualityTier::Mastering));
        if let Some(mastering_caps) = per_tier.get(&QualityTier::Mastering) {
            assert!(mastering_caps.contains(&CapabilityFlag::OfflineLookaheadLinearPhase));
        }
    }
}

#[test]
fn register_duplicate_or_invalid_engine_returns_chinese_error() {
    let mut reg = build_registry();
    let existing = reg.get_engine("unbound.wsola.transient").cloned();
    assert!(existing.is_some());
    if let Some(dup) = existing {
        let err = reg.register_engine(dup);
        assert!(matches!(err, Err(RegistryError::DuplicateEngineId(_))));
        if let Err(e) = err {
            assert!(e.to_string().contains("引擎标识已存在"));
        }
    }

    let invalid = EngineDescriptor {
        engine_id: "   ".to_string(),
        display_name: "测试引擎".to_string(),
        version: (1, 0, 0),
        family: AlgorithmFamily::PhaseVocoder,
        supported_sample_rates_hz: BTreeSet::from([48_000]),
        max_channels: 2,
        preferred_materials: BTreeSet::new(),
        tier_profiles: BTreeMap::new(),
        realtime_default_tier: QualityTier::Draft,
        offline_default_tier: QualityTier::Draft,
        priority_weight: 10,
        enabled: true,
    };
    let empty_id_err = reg.register_engine(invalid);
    assert!(matches!(empty_id_err, Err(RegistryError::EmptyEngineId)));
    if let Err(e) = empty_id_err {
        assert_eq!(e.to_string(), "引擎标识不能为空");
    }
}

#[test]
fn vocal_material_prefers_spectral_formant_engine_in_realtime() {
    let reg = build_registry();
    let mut req = base_request("clip_vocal_01", ExecutionContext::RealtimePlayback);
    req.material = MaterialProfile::MonophonicVocal;
    req.requested_tier = QualityTier::Balanced;
    req.required_capabilities = BTreeSet::from([CapabilityFlag::FormantPreservation]);
    req.preferred_capabilities = BTreeSet::from([CapabilityFlag::SubSemitoneMicrotuning]);

    let result = reg.negotiate(&req);
    assert!(result.is_ok());
    if let Ok(decision) = result {
        assert_eq!(decision.selected_engine_id, "unbound.spectral.formant");
        assert_eq!(decision.selected_tier, QualityTier::Balanced);
        assert_eq!(decision.effective_latency_samples, 768);
        assert_eq!(decision.effective_lookahead_samples, 384);
        assert!(decision.downgraded_from_tier.is_none());
        assert!(decision.missing_preferred_capabilities.is_empty());
    }
}

#[test]
fn realtime_mastering_request_gracefully_downgrades_to_studio() {
    let reg = build_registry();
    let mut req = base_request("clip_mix_02", ExecutionContext::RealtimePlayback);
    req.requested_tier = QualityTier::Mastering;
    req.preferred_engine_id = Some("unbound.hps.polyphonic".to_string());
    req.policy = NegotiationPolicy::GracefulFallback;

    let result = reg.negotiate(&req);
    assert!(result.is_ok());
    if let Ok(decision) = result {
        assert_eq!(decision.selected_engine_id, "unbound.hps.polyphonic");
        assert_eq!(decision.selected_tier, QualityTier::Studio);
        assert_eq!(decision.downgraded_from_tier, Some(QualityTier::Mastering));
        assert!(decision.diagnostics.iter().any(|d| {
            d.severity == DiagnosticSeverity::Warning && d.message_zh.contains("平滑降档")
        }));
    }
}

#[test]
fn strict_policy_rejects_unavailable_preferred_engine_or_tier() {
    let reg = build_registry();
    let mut req = base_request("clip_strict_03", ExecutionContext::RealtimePlayback);
    req.requested_tier = QualityTier::Mastering;
    req.preferred_engine_id = Some("unbound.hps.polyphonic".to_string());
    req.policy = NegotiationPolicy::Strict;

    let result = reg.negotiate(&req);
    assert!(matches!(
        result,
        Err(RegistryError::NoEligibleEngine { .. })
    ));
    if let Err(RegistryError::NoEligibleEngine {
        clip_id,
        diagnostics,
    }) = result
    {
        assert_eq!(clip_id, "clip_strict_03");
        assert!(
            diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Rejection
                    && d.message_zh.contains("不支持实时回放上下文"))
        );
    }
}

#[test]
fn low_latency_policy_selects_wsola_within_cpu_and_latency_budget() {
    let reg = build_registry();
    let mut req = base_request("clip_drums_04", ExecutionContext::RealtimePlayback);
    req.material = MaterialProfile::PercussiveTransient;
    req.requested_tier = QualityTier::Balanced;
    req.required_capabilities = BTreeSet::from([CapabilityFlag::TransientPreservation]);
    req.preferred_capabilities = BTreeSet::from([CapabilityFlag::ZeroLatencyMonitor]);
    req.max_latency_samples = Some(200);
    req.max_cpu_cost_permille = Some(100);
    req.policy = NegotiationPolicy::PreferLowLatency;

    let result = reg.negotiate(&req);
    assert!(result.is_ok());
    if let Ok(decision) = result {
        assert_eq!(decision.selected_engine_id, "unbound.wsola.transient");
        assert_eq!(decision.selected_tier, QualityTier::Draft);
        assert_eq!(decision.effective_latency_samples, 128);
        assert_eq!(decision.effective_cpu_cost_permille, 80);
        assert_eq!(decision.downgraded_from_tier, Some(QualityTier::Balanced));
    }
}

#[test]
fn disabled_preferred_engine_triggers_fallback_with_warning() {
    let mut reg = build_registry();
    let disable_res = reg.set_engine_enabled("unbound.spectral.formant", false);
    assert!(disable_res.is_ok());

    let mut req = base_request("clip_vocal_fb_05", ExecutionContext::RealtimePlayback);
    req.material = MaterialProfile::MonophonicVocal;
    req.requested_tier = QualityTier::Studio;
    req.preferred_engine_id = Some("unbound.spectral.formant".to_string());
    req.required_capabilities = BTreeSet::from([CapabilityFlag::FormantPreservation]);
    req.policy = NegotiationPolicy::GracefulFallback;

    let result = reg.negotiate(&req);
    assert!(result.is_ok());
    if let Ok(decision) = result {
        assert_eq!(decision.selected_engine_id, "unbound.hps.polyphonic");
        assert_eq!(
            decision.fallback_from_engine_id,
            Some("unbound.spectral.formant".to_string())
        );
        assert!(decision.diagnostics.iter().any(|d| {
            d.severity == DiagnosticSeverity::Warning && d.message_zh.contains("已回退至")
        }));
    }
}

#[test]
fn bind_and_switch_realtime_to_offline_updates_pdc_and_counters() {
    let mut reg = build_registry();

    let mut rt_req = base_request("clip_master_06", ExecutionContext::RealtimePlayback);
    rt_req.requested_tier = QualityTier::Balanced;
    rt_req.policy = NegotiationPolicy::PreferLowLatency;

    let mut off_req = base_request("clip_master_06", ExecutionContext::OfflineRender);
    off_req.requested_tier = QualityTier::Mastering;
    off_req.required_capabilities = BTreeSet::from([
        CapabilityFlag::PhaseCoherentStereo,
        CapabilityFlag::OfflineLookaheadLinearPhase,
    ]);
    off_req.policy = NegotiationPolicy::PreferQuality;

    let bind_res = reg.bind_clip(&rt_req, &off_req);
    assert!(bind_res.is_ok());
    if let Ok(binding) = bind_res {
        assert_eq!(binding.active_context, ExecutionContext::RealtimePlayback);
        assert_eq!(binding.offline_tier, QualityTier::Mastering);
        assert_eq!(binding.offline_latency_samples, 8192);
        assert_eq!(binding.switch_count, 0);
    }

    let to_offline = reg.switch_clip_context(
        "clip_master_06",
        ExecutionContext::OfflineRender,
        TierSwitchTrigger::TransportBounceToOffline,
    );
    assert!(to_offline.is_ok());
    if let Ok(tr) = to_offline {
        assert_eq!(tr.from_context, ExecutionContext::RealtimePlayback);
        assert_eq!(tr.to_context, ExecutionContext::OfflineRender);
        assert_eq!(tr.to_tier, QualityTier::Mastering);
        assert!(tr.latency_delta_samples > 0);
        assert!(tr.requires_buffer_flush);
        assert!(tr.requires_pdc_recompute);
        assert!(tr.reason_zh.contains("离线并轨自动升档"));
    }

    assert_eq!(reg.total_active_latency_samples(), 8192);

    let back_rt = reg.switch_clip_context(
        "clip_master_06",
        ExecutionContext::RealtimePlayback,
        TierSwitchTrigger::ReturnToRealtimePlayback,
    );
    assert!(back_rt.is_ok());
    if let Ok(tr) = back_rt {
        assert!(tr.latency_delta_samples < 0);
        assert!(tr.requires_pdc_recompute);
        assert!(tr.reason_zh.contains("恢复实时回放档位"));
    }

    if let Some(binding) = reg.get_binding("clip_master_06") {
        assert_eq!(binding.switch_count, 2);
        assert_eq!(binding.active_context, ExecutionContext::RealtimePlayback);
    } else {
        assert!(false, "应当存在音频片段绑定记录");
    }
}

#[test]
fn batch_switch_all_clips_and_custom_granular_engine_registration() {
    let mut reg = build_registry();

    let mut granular_tiers = BTreeMap::new();
    granular_tiers.insert(
        QualityTier::Studio,
        QualityTierProfile {
            tier: QualityTier::Studio,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 256,
            latency_samples: 512,
            cpu_cost_permille: 300,
            memory_kib: 1024,
            min_stretch_ratio_ppm: 100_000,
            max_stretch_ratio_ppm: 10_000_000,
            min_pitch_cents: -4800,
            max_pitch_cents: 4800,
            capabilities: BTreeSet::from([
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::TransientPreservation,
                CapabilityFlag::AutomationRateStretch,
            ]),
            fidelity_score: 940,
        },
    );

    let custom_engine = EngineDescriptor {
        engine_id: "thirdparty.granular.cloud".to_string(),
        display_name: "第三方颗粒云拉伸引擎".to_string(),
        version: (1, 0, 1),
        family: AlgorithmFamily::GranularTransient,
        supported_sample_rates_hz: BTreeSet::from([48_000, 96_000]),
        max_channels: 4,
        preferred_materials: BTreeSet::from([MaterialProfile::AmbientTexture]),
        tier_profiles: granular_tiers,
        realtime_default_tier: QualityTier::Studio,
        offline_default_tier: QualityTier::Studio,
        priority_weight: 95,
        enabled: true,
    };
    assert!(reg.register_engine(custom_engine).is_ok());

    let mut rt_a = base_request("clip_ambient_a", ExecutionContext::RealtimePlayback);
    rt_a.material = MaterialProfile::AmbientTexture;
    rt_a.stretch_ratio_ppm = 8_000_000;
    let mut off_a = rt_a.clone();
    off_a.context = ExecutionContext::OfflineRender;

    let mut rt_b = base_request("clip_mix_b", ExecutionContext::RealtimePlayback);
    rt_b.requested_tier = QualityTier::Balanced;
    let mut off_b = base_request("clip_mix_b", ExecutionContext::OfflineRender);
    off_b.requested_tier = QualityTier::Mastering;
    off_b.policy = NegotiationPolicy::PreferQuality;

    assert!(reg.bind_clip(&rt_a, &off_a).is_ok());
    assert!(reg.bind_clip(&rt_b, &off_b).is_ok());

    let batch = reg.switch_all_clips_context(
        ExecutionContext::OfflineRender,
        TierSwitchTrigger::TransportBounceToOffline,
    );
    assert!(batch.is_ok());
    if let Ok(transitions) = batch {
        assert_eq!(transitions.len(), 2);
        assert_eq!(transitions[0].clip_id, "clip_ambient_a");
        assert_eq!(transitions[0].to_engine_id, "thirdparty.granular.cloud");
        assert_eq!(transitions[1].clip_id, "clip_mix_b");
        assert_eq!(transitions[1].to_tier, QualityTier::Mastering);
    }

    let removed = reg.unregister_engine("thirdparty.granular.cloud");
    assert!(removed.is_ok());
    assert!(reg.get_engine("thirdparty.granular.cloud").is_none());
}

#[test]
fn invalid_requests_and_missing_bindings_return_explicit_chinese_errors() {
    let mut reg = build_registry();

    let mut bad_req = base_request("clip_bad_07", ExecutionContext::RealtimePlayback);
    bad_req.sample_rate_hz = 0;
    let res = reg.negotiate(&bad_req);
    assert!(matches!(res, Err(RegistryError::InvalidRequest { .. })));
    if let Err(e) = res {
        assert!(e.to_string().contains("采样率必须大于 0"));
    }

    let switch_missing = reg.switch_clip_context(
        "nonexistent_clip",
        ExecutionContext::OfflineRender,
        TierSwitchTrigger::ManualOverride,
    );
    assert!(matches!(
        switch_missing,
        Err(RegistryError::ClipBindingNotFound(_))
    ));
    if let Err(e) = switch_missing {
        assert!(e.to_string().contains("未找到音频片段的引擎绑定记录"));
    }

    let throttle = TierSwitchTrigger::CpuPressureThrottle;
    let reconfig = TierSwitchTrigger::SampleRateReconfigure;
    assert_eq!(throttle.label_zh(), "实时负载保护降档");
    assert_eq!(reconfig.label_zh(), "采样率重配置切换");
}
