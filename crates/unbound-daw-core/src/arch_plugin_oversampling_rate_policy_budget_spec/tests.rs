use super::*;

fn sample_ctx(track: ExecutionTrack) -> SessionRuntimeContext {
    SessionRuntimeContext {
        sample_rate_hz: 48_000,
        block_size_samples: 256,
        channel_count: 2,
        active_track: track,
        system_cpu_load_bps: 2_500,
        existing_daw_cpu_bps: 1_500,
        current_total_latency_samples: 32,
        max_session_latency_samples: 4_096,
        available_memory_bytes: 512 * 1024 * 1024,
        thermal_state: ThermalState::Nominal,
        is_transport_playing: false,
        is_low_latency_monitoring_active: false,
        active_linear_phase_instances: 0,
        sequence_tick: 10,
    }
}

fn new_engine_with_plugins() -> OversamplingPolicyEngine {
    let mut engine = OversamplingPolicyEngine::with_default_config();
    let sat = build_default_plugin_capability(
        "fx.sat.tape",
        "磁带谐波饱和",
        PluginCategory::Saturation,
        120,
    );
    let lim = build_default_plugin_capability(
        "fx.lim.truepeak",
        "真峰值母带限制器",
        PluginCategory::Limiter,
        140,
    );
    let eq = build_default_plugin_capability(
        "fx.eq.surgical",
        "精准参量均衡",
        PluginCategory::Equalizer,
        80,
    );
    let rev =
        build_default_plugin_capability("fx.rev.hall", "大厅混响", PluginCategory::Reverb, 100);
    assert!(engine.register_plugin(sat).is_ok());
    assert!(engine.register_plugin(lim).is_ok());
    assert!(engine.register_plugin(eq).is_ok());
    assert!(engine.register_plugin(rev).is_ok());
    engine
}

#[test]
fn factor_conversions_and_ordering() {
    assert_eq!(OversamplingFactor::X1.multiplier(), 1);
    assert_eq!(OversamplingFactor::X2.multiplier(), 2);
    assert_eq!(OversamplingFactor::X4.multiplier(), 4);
    assert_eq!(OversamplingFactor::X8.multiplier(), 8);
    assert_eq!(OversamplingFactor::X16.multiplier(), 16);
    assert_eq!(OversamplingFactor::X32.multiplier(), 32);

    assert_eq!(OversamplingFactor::X1.stage_count(), 0);
    assert_eq!(OversamplingFactor::X32.stage_count(), 5);
    assert_eq!(OversamplingFactor::X4.label(), "4x");
    assert_eq!(OversamplingFactor::X4.effective_rate_hz(48_000), 192_000);
    assert_eq!(OversamplingFactor::X8.step_down(), OversamplingFactor::X4);
    assert_eq!(OversamplingFactor::X1.step_down(), OversamplingFactor::X1);
    assert_eq!(OversamplingFactor::X8.step_up(), OversamplingFactor::X16);
    assert_eq!(OversamplingFactor::X32.step_up(), OversamplingFactor::X32);

    assert_eq!(
        OversamplingFactor::from_multiplier(16),
        Ok(OversamplingFactor::X16)
    );
    assert!(matches!(
        OversamplingFactor::from_multiplier(6),
        Err(OversamplingSpecError::InvalidFactorMultiplier(6))
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let e1 = OversamplingSpecError::EmptyPluginId.to_string();
    assert!(e1.contains("插件标识"));
    let e2 = OversamplingSpecError::InvalidSampleRate(1_000).to_string();
    assert!(e2.contains("采样率"));
    let e3 = OversamplingSpecError::AuditCapacityZero.to_string();
    assert!(e3.contains("审计日志"));
    let e4 = OversamplingSpecError::PluginNotRegistered("abc".to_string()).to_string();
    assert!(e4.contains("尚未"));
}

#[test]
fn default_config_is_valid_and_complete() {
    let cfg = default_policy_config();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.factor_profiles.len(), 6);
    assert_eq!(cfg.track_envelopes.len(), 4);
    assert_eq!(cfg.thermal_factor_caps.len(), 4);
    assert_eq!(cfg.category_default_tiers.len(), 10);

    let x32 = cfg.factor_profiles.get(&OversamplingFactor::X32);
    assert!(x32.is_some());
    if let Some(profile) = x32 {
        assert!(!profile.supports_track(ExecutionTrack::Realtime));
        assert!(profile.supports_track(ExecutionTrack::OfflineBounce));
        assert!(profile.supports_track(ExecutionTrack::FreezeTrack));
    }
}

#[test]
fn config_validation_rejects_bad_values() {
    let mut cfg = default_policy_config();
    cfg.max_audit_events = 0;
    assert_eq!(
        cfg.validate(),
        Err(OversamplingSpecError::AuditCapacityZero)
    );

    let mut cfg2 = default_policy_config();
    cfg2.cpu_headroom_reserve_bps = 12_000;
    assert!(matches!(
        cfg2.validate(),
        Err(OversamplingSpecError::InvalidBudgetBasisPoints { .. })
    ));

    let mut cfg3 = default_policy_config();
    if let Some(env) = cfg3.track_envelopes.get_mut(&ExecutionTrack::Realtime) {
        env.default_factor = OversamplingFactor::X16;
        env.hard_cap_factor = OversamplingFactor::X4;
    }
    assert!(matches!(
        cfg3.validate(),
        Err(OversamplingSpecError::InvalidEnvelopeFactorOrder { .. })
    ));
}

#[test]
fn plugin_registration_and_validation() {
    let mut engine = OversamplingPolicyEngine::with_default_config();
    let valid =
        build_default_plugin_capability("fx.comp.bus", "总线压缩器", PluginCategory::Dynamics, 100);
    assert!(engine.register_plugin(valid.clone()).is_ok());
    assert_eq!(
        engine.register_plugin(valid.clone()),
        Err(OversamplingSpecError::DuplicatePluginId(
            "fx.comp.bus".to_string()
        ))
    );
    assert!(engine.upsert_plugin(valid).is_ok());
    assert_eq!(
        engine.registered_plugin_ids(),
        vec!["fx.comp.bus".to_string()]
    );
    assert!(engine.unregister_plugin("fx.comp.bus"));
    assert!(!engine.unregister_plugin("fx.comp.bus"));

    let mut bad = build_default_plugin_capability("", "空标识", PluginCategory::Utility, 20);
    assert_eq!(
        engine.register_plugin(bad.clone()),
        Err(OversamplingSpecError::EmptyPluginId)
    );
    bad.plugin_id = "fx.bad".to_string();
    bad.display_name = "  ".to_string();
    assert_eq!(
        engine.register_plugin(bad),
        Err(OversamplingSpecError::EmptyDisplayName)
    );
}

#[test]
fn cost_estimation_scales_with_factor_phase_and_channels() {
    let engine = new_engine_with_plugins();
    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    let est_1x_res = engine.estimate_cost(
        "fx.sat.tape",
        OversamplingFactor::X1,
        FilterPhaseMode::ZeroLatencyIir,
        &ctx,
    );
    let est_4x_res = engine.estimate_cost(
        "fx.sat.tape",
        OversamplingFactor::X4,
        FilterPhaseMode::LinearPhase,
        &ctx,
    );
    assert!(est_1x_res.is_ok());
    assert!(est_4x_res.is_ok());
    if let (Ok(e1), Ok(e4)) = (est_1x_res, est_4x_res) {
        assert_eq!(e1.added_latency_samples, 0);
        assert!(e4.added_latency_samples > 0);
        assert!(e4.estimated_cpu_us_per_block > e1.estimated_cpu_us_per_block);
        assert!(e4.estimated_memory_bytes > e1.estimated_memory_bytes);
        assert!(e4.alias_suppression_db > e1.alias_suppression_db);
    }

    ctx.channel_count = 4;
    let est_4ch = engine.estimate_cost(
        "fx.sat.tape",
        OversamplingFactor::X4,
        FilterPhaseMode::LinearPhase,
        &ctx,
    );
    ctx.channel_count = 2;
    let est_2ch = engine.estimate_cost(
        "fx.sat.tape",
        OversamplingFactor::X4,
        FilterPhaseMode::LinearPhase,
        &ctx,
    );
    if let (Ok(e4c), Ok(e2c)) = (est_4ch, est_2ch) {
        assert!(e4c.estimated_cpu_us_per_block > e2c.estimated_cpu_us_per_block);
        assert!(e4c.estimated_memory_bytes > e2c.estimated_memory_bytes);
    }
}

#[test]
fn dual_track_prefers_higher_quality_offline() {
    let engine = new_engine_with_plugins();
    let rt_ctx = sample_ctx(ExecutionTrack::Realtime);
    let off_ctx = sample_ctx(ExecutionTrack::OfflineBounce);
    let diff = engine.compare_dual_track_plans("fx.sat.tape", &rt_ctx, &off_ctx);
    assert!(diff.is_ok());
    if let Ok(d) = diff {
        assert!(d.offline_factor > d.realtime_factor);
        assert_eq!(d.offline_phase, FilterPhaseMode::LinearPhase);
        assert!(d.factor_ratio_num >= 2);
        assert!(d.latency_delta_samples > 0);
    }
}

#[test]
fn thermal_state_caps_realtime_factor_but_not_offline() {
    let engine = new_engine_with_plugins();
    let mut rt_ctx = sample_ctx(ExecutionTrack::Realtime);
    rt_ctx.thermal_state = ThermalState::Throttled;
    let rt_dec = engine.evaluate_plugin("fx.sat.tape", &rt_ctx);
    assert!(rt_dec.is_ok());
    if let Ok(d) = rt_dec {
        assert!(d.selected_factor <= OversamplingFactor::X2);
        assert_eq!(d.decision_kind, PolicyDecisionKind::DowngradedForThermal);
    }

    rt_ctx.thermal_state = ThermalState::Critical;
    let crit_dec = engine.evaluate_plugin("fx.sat.tape", &rt_ctx);
    if let Ok(d) = crit_dec {
        assert_eq!(d.selected_factor, OversamplingFactor::X1);
    }

    let mut off_ctx = sample_ctx(ExecutionTrack::OfflineBounce);
    off_ctx.thermal_state = ThermalState::Critical;
    let off_dec = engine.evaluate_plugin("fx.sat.tape", &off_ctx);
    if let Ok(d) = off_dec {
        assert!(d.selected_factor >= OversamplingFactor::X8);
    }
}

#[test]
fn cpu_pressure_downgrades_and_suggests_bypass_for_non_critical() {
    let mut engine = new_engine_with_plugins();
    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    ctx.existing_daw_cpu_bps = 6_400;
    let dec = engine.evaluate_plugin("fx.eq.surgical", &ctx);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert!(d.selected_factor <= OversamplingFactor::X1);
        assert!(matches!(
            d.decision_kind,
            PolicyDecisionKind::DowngradedForCpu | PolicyDecisionKind::RejectedByConstraint
        ));
    }

    let heavy = build_default_plugin_capability(
        "fx.heavy.util",
        "重负载工具",
        PluginCategory::Utility,
        4_500,
    );
    assert!(engine.register_plugin(heavy).is_ok());
    let heavy_dec = engine.evaluate_plugin("fx.heavy.util", &ctx);
    if let Ok(d) = heavy_dec {
        assert_eq!(d.decision_kind, PolicyDecisionKind::RejectedByConstraint);
        assert_eq!(d.fallback_strategy, FallbackStrategy::BypassSuggested);
    }
}

#[test]
fn low_latency_monitoring_constrains_added_latency() {
    let mut engine = new_engine_with_plugins();
    let ov = UserPolicyOverride {
        plugin_id: "fx.sat.tape".to_string(),
        pinned_realtime_factor: Some(OversamplingFactor::X8),
        pinned_offline_factor: None,
        preferred_phase: Some(FilterPhaseMode::LinearPhase),
        lock_quality_even_over_budget: false,
        max_latency_override_samples: None,
    };
    assert!(engine.set_user_override(ov).is_ok());

    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    ctx.is_low_latency_monitoring_active = true;
    let dec = engine.evaluate_plugin("fx.sat.tape", &ctx);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert!(d.estimate.added_latency_samples <= 32);
        assert!(!d.selected_phase_mode.is_linear());
    }
}

#[test]
fn user_locked_override_bypasses_auto_downgrade() {
    let mut engine = new_engine_with_plugins();
    let ov = UserPolicyOverride {
        plugin_id: "fx.lim.truepeak".to_string(),
        pinned_realtime_factor: Some(OversamplingFactor::X8),
        pinned_offline_factor: Some(OversamplingFactor::X16),
        preferred_phase: Some(FilterPhaseMode::LinearPhase),
        lock_quality_even_over_budget: true,
        max_latency_override_samples: None,
    };
    assert!(engine.set_user_override(ov).is_ok());

    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    ctx.existing_daw_cpu_bps = 6_000;
    ctx.thermal_state = ThermalState::Critical;
    let dec = engine.evaluate_plugin("fx.lim.truepeak", &ctx);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert_eq!(d.decision_kind, PolicyDecisionKind::PinnedByUser);
        assert_eq!(d.selected_factor, OversamplingFactor::X8);
        assert!(!d.degraded_from_preferred);
    }

    assert!(engine.clear_user_override("fx.lim.truepeak"));
    assert!(engine.user_override("fx.lim.truepeak").is_none());
}

#[test]
fn linear_phase_instance_cap_switches_to_minimum_phase() {
    let mut engine = new_engine_with_plugins();
    let ov = UserPolicyOverride {
        plugin_id: "fx.eq.surgical".to_string(),
        pinned_realtime_factor: Some(OversamplingFactor::X2),
        pinned_offline_factor: None,
        preferred_phase: Some(FilterPhaseMode::LinearPhase),
        lock_quality_even_over_budget: false,
        max_latency_override_samples: None,
    };
    assert!(engine.set_user_override(ov).is_ok());

    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    ctx.active_linear_phase_instances = 4;
    let dec = engine.evaluate_plugin("fx.eq.surgical", &ctx);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert_eq!(d.selected_phase_mode, FilterPhaseMode::MinimumPhase);
        assert_eq!(d.decision_kind, PolicyDecisionKind::DowngradedForLinearCap);
    }
}

#[test]
fn runtime_state_transitions_and_audit_ring_limit() {
    let mut cfg = default_policy_config();
    cfg.max_audit_events = 3;
    let mut engine = match OversamplingPolicyEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let sat =
        build_default_plugin_capability("fx.sat.tape", "磁带饱和", PluginCategory::Saturation, 100);
    assert!(engine.register_plugin(sat).is_ok());

    let mut ctx = sample_ctx(ExecutionTrack::Realtime);
    ctx.is_transport_playing = true;
    ctx.sequence_tick = 1;
    let d1 = engine.evaluate_plugin("fx.sat.tape", &ctx);
    if let Ok(dec) = d1 {
        assert_eq!(dec.transition_mode, TransitionMode::Immediate);
        engine.apply_decision(&dec, 1);
    }

    ctx.thermal_state = ThermalState::Critical;
    ctx.sequence_tick = 2;
    let d2 = engine.evaluate_plugin("fx.sat.tape", &ctx);
    if let Ok(dec) = d2 {
        assert_eq!(dec.transition_mode, TransitionMode::Crossfade);
        engine.apply_decision(&dec, 2);
    }

    ctx.thermal_state = ThermalState::Nominal;
    ctx.sequence_tick = 10;
    let d3 = engine.evaluate_plugin("fx.sat.tape", &ctx);
    if let Ok(dec) = d3 {
        engine.apply_decision(&dec, 10);
    }

    ctx.sequence_tick = 11;
    let d4 = engine.evaluate_plugin("fx.sat.tape", &ctx);
    if let Ok(dec) = d4 {
        assert_eq!(dec.transition_mode, TransitionMode::NoChange);
        engine.apply_decision(&dec, 11);
    }

    assert_eq!(engine.audit_log().len(), 3);
    let snap = engine.summary_snapshot();
    assert_eq!(snap.total_active_instances, 1);
    assert!(snap.total_switches >= 2);
    assert!(snap.total_downgrades >= 1);
    assert!(snap.total_upgrades >= 1);
}

#[test]
fn runtime_observation_triggers_fallback_after_three_overages() {
    let mut engine = new_engine_with_plugins();
    let ctx = sample_ctx(ExecutionTrack::Realtime);
    let dec = engine.evaluate_plugin("fx.sat.tape", &ctx);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        engine.apply_decision(&d, 1);
    }

    assert_eq!(
        engine.record_runtime_observation("fx.sat.tape", 2_500, ExecutionTrack::Realtime),
        Ok(FallbackStrategy::NoneNeeded)
    );
    assert_eq!(
        engine.record_runtime_observation("fx.sat.tape", 2_600, ExecutionTrack::Realtime),
        Ok(FallbackStrategy::NoneNeeded)
    );
    assert_eq!(
        engine.record_runtime_observation("fx.sat.tape", 2_700, ExecutionTrack::Realtime),
        Ok(FallbackStrategy::StepDownOne)
    );
    assert_eq!(
        engine.record_runtime_observation("fx.sat.tape", 800, ExecutionTrack::Realtime),
        Ok(FallbackStrategy::NoneNeeded)
    );
}

#[test]
fn session_budget_arbitration_downgrades_lowest_priority_first() {
    let mut cfg = default_policy_config();
    if let Some(env) = cfg.track_envelopes.get_mut(&ExecutionTrack::Realtime) {
        env.max_total_cpu_share_bps = 3_200;
        env.max_plugin_cpu_share_bps = 3_000;
    }
    cfg.cpu_headroom_reserve_bps = 200;
    let mut engine = match OversamplingPolicyEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let lim = build_default_plugin_capability(
        "fx.lim.master",
        "母带限制器",
        PluginCategory::Limiter,
        300,
    );
    let sat =
        build_default_plugin_capability("fx.sat.bus", "总线饱和", PluginCategory::Saturation, 280);
    let mut eq =
        build_default_plugin_capability("fx.eq.track", "轨道均衡", PluginCategory::Equalizer, 260);
    eq.recommended_realtime_factor = OversamplingFactor::X4;
    assert!(engine.register_plugin(lim).is_ok());
    assert!(engine.register_plugin(sat).is_ok());
    assert!(engine.register_plugin(eq).is_ok());

    let ctx = sample_ctx(ExecutionTrack::Realtime);
    let ids = vec![
        "fx.lim.master".to_string(),
        "fx.sat.bus".to_string(),
        "fx.eq.track".to_string(),
    ];
    let report = engine.plan_session_budget(&ids, &ctx);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.entries.len(), 3);
        assert!(r.downgraded_plugin_count >= 1);
        let lines = engine.export_policy_report_lines(&r);
        assert!(lines.len() >= 5);
        assert!(lines[0].contains("双轨过采样预算报告"));
    }
}

#[test]
fn latency_compensation_and_block_duration_helpers() {
    assert_eq!(estimate_block_duration_us(48_000, 480), 10_000);
    assert_eq!(estimate_block_duration_us(0, 256), 0);
    assert_eq!(compute_latency_compensation_delta_samples(32, 96), 64);
    assert_eq!(compute_latency_compensation_delta_samples(96, 32), -64);
}
