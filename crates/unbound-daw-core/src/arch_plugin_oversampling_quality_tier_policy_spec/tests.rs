use super::*;

fn full_factors() -> BTreeSet<OversamplingFactor> {
    OversamplingFactor::all_ordered().into_iter().collect()
}

fn full_phases() -> BTreeSet<FilterPhaseMode> {
    let mut set = BTreeSet::new();
    set.insert(FilterPhaseMode::MinimumPhase);
    set.insert(FilterPhaseMode::HybridHalfBand);
    set.insert(FilterPhaseMode::LinearPhase);
    set
}

fn sample_engine() -> OversamplingPolicyEngine {
    let mut engine = OversamplingPolicyEngine::new(DualTrackPolicy::new(
        QualityTier::Eco,
        QualityTier::Standard,
        false,
    ));
    let caps = vec![
        PluginCapability {
            plugin_id: "eq-main".to_string(),
            display_name: "主均衡器".to_string(),
            category: PluginCategory::Eq,
            supported_factors: full_factors(),
            supported_phase_modes: full_phases(),
            base_latency_samples: 0,
            base_cpu_cost_bps: 300,
            aliasing_risk_score: 25,
        },
        PluginCapability {
            plugin_id: "sat-warm".to_string(),
            display_name: "电子管饱和器".to_string(),
            category: PluginCategory::Saturation,
            supported_factors: full_factors(),
            supported_phase_modes: full_phases(),
            base_latency_samples: 4,
            base_cpu_cost_bps: 900,
            aliasing_risk_score: 92,
        },
        PluginCapability {
            plugin_id: "lim-master".to_string(),
            display_name: "母带限制器".to_string(),
            category: PluginCategory::Limiter,
            supported_factors: full_factors(),
            supported_phase_modes: full_phases(),
            base_latency_samples: 16,
            base_cpu_cost_bps: 1100,
            aliasing_risk_score: 88,
        },
    ];
    for cap in caps {
        assert!(engine.register_capability(cap).is_ok());
    }
    engine
}

#[test]
fn preset_validation_and_chinese_errors() {
    for track in [
        ExecutionTrack::RealtimeMonitor,
        ExecutionTrack::OfflineBounce,
    ] {
        for tier in [
            QualityTier::Bypass,
            QualityTier::Eco,
            QualityTier::Standard,
            QualityTier::High,
            QualityTier::Ultra,
            QualityTier::Mastering,
        ] {
            let spec = QualityTierSpec::preset(tier, track);
            assert!(spec.validate().is_ok());
        }
    }

    let mut bad_budget = SessionBudget::default_studio(48_000, 128);
    bad_budget.sample_rate_hz = 1000;
    let err = bad_budget.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_filter = FilterDesignSpec {
        phase_mode: FilterPhaseMode::LinearPhase,
        stopband_attenuation_db: 12.0,
        passband_ripple_db: 0.05,
        transition_band_ratio: 0.10,
        fir_taps_per_stage: 63,
        iir_order_per_stage: 6,
    };
    let ferr = bad_filter.validate().err();
    assert!(ferr.is_some());
    if let Some(e) = ferr {
        assert!(e.to_string().contains("阻带衰减"));
    }
}

#[test]
fn resolution_precedence_and_offline_parity() {
    let mut engine = sample_engine();
    let budget = SessionBudget::default_studio(48_000, 256);

    let default_eq = engine.resolve_for_plugin(
        "eq-main",
        "track-a",
        ExecutionTrack::RealtimeMonitor,
        &budget,
    );
    assert!(default_eq.is_ok());
    if let Ok(cfg) = default_eq {
        assert_eq!(cfg.applied_scope, PolicyScope::GlobalDefault);
        assert_eq!(cfg.tier, QualityTier::Eco);
    }

    let sat_cat = engine.resolve_for_plugin(
        "sat-warm",
        "track-a",
        ExecutionTrack::OfflineBounce,
        &budget,
    );
    assert!(sat_cat.is_ok());
    if let Ok(cfg) = sat_cat {
        assert_eq!(cfg.applied_scope, PolicyScope::CategoryDefault);
        assert_eq!(cfg.tier, QualityTier::High);
    }

    assert!(
        engine
            .set_track_policy(
                "track-a",
                DualTrackPolicy::new(QualityTier::High, QualityTier::Standard, false),
            )
            .is_ok()
    );
    let upgraded_offline =
        engine.resolve_for_plugin("eq-main", "track-a", ExecutionTrack::OfflineBounce, &budget);
    assert!(upgraded_offline.is_ok());
    if let Ok(cfg) = upgraded_offline {
        assert_eq!(cfg.applied_scope, PolicyScope::TrackInstance);
        assert_eq!(cfg.tier, QualityTier::High);
        assert_eq!(cfg.fallback, FallbackAction::UpgradedOfflineForParity);
    }

    assert!(
        engine
            .set_plugin_override(
                "eq-main",
                DualTrackPolicy::new(QualityTier::Ultra, QualityTier::Eco, true),
            )
            .is_ok()
    );
    let locked_err =
        engine.resolve_for_plugin("eq-main", "track-a", ExecutionTrack::OfflineBounce, &budget);
    assert!(locked_err.is_err());
    if let Err(e) = locked_err {
        assert!(e.to_string().contains("双轨一致性约束"));
    }
}

#[test]
fn low_latency_tracking_switches_phase_and_downgrades() {
    let engine = sample_engine();
    let budget = SessionBudget::low_latency_tracking(48_000, 64);

    let cfg = engine.resolve_for_plugin(
        "lim-master",
        "vocal-rec",
        ExecutionTrack::RealtimeMonitor,
        &budget,
    );
    assert!(cfg.is_ok());
    if let Ok(resolved) = cfg {
        assert_ne!(resolved.phase_mode, FilterPhaseMode::LinearPhase);
        assert!(resolved.estimate.latency_samples <= budget.max_realtime_plugin_latency_samples);
    }
}

#[test]
fn capability_clamping_for_limited_plugin() {
    let mut engine = sample_engine();
    let mut limited_factors = BTreeSet::new();
    limited_factors.insert(OversamplingFactor::X1);
    limited_factors.insert(OversamplingFactor::X2);
    let mut limited_phases = BTreeSet::new();
    limited_phases.insert(FilterPhaseMode::MinimumPhase);

    let cap = PluginCapability {
        plugin_id: "vintage-tape".to_string(),
        display_name: "复古磁带机".to_string(),
        category: PluginCategory::Saturation,
        supported_factors: limited_factors,
        supported_phase_modes: limited_phases,
        base_latency_samples: 0,
        base_cpu_cost_bps: 400,
        aliasing_risk_score: 80,
    };
    assert!(engine.register_capability(cap).is_ok());

    let budget = SessionBudget::default_studio(48_000, 256);
    let resolved = engine.resolve_for_plugin(
        "vintage-tape",
        "bus-drums",
        ExecutionTrack::OfflineBounce,
        &budget,
    );
    assert!(resolved.is_ok());
    if let Ok(cfg) = resolved {
        assert_eq!(cfg.factor, OversamplingFactor::X2);
        assert_eq!(cfg.phase_mode, FilterPhaseMode::MinimumPhase);
        assert_eq!(cfg.fallback, FallbackAction::DowngradedFactor);
    }
}

#[test]
fn session_chain_cpu_throttling_and_aliasing_warning() {
    let mut engine = sample_engine();
    assert!(
        engine
            .set_plugin_override(
                "lim-master",
                DualTrackPolicy::new(QualityTier::High, QualityTier::Ultra, true),
            )
            .is_ok()
    );
    let mut tight = SessionBudget::default_studio(48_000, 256);
    tight.max_realtime_cpu_bps = 4000;
    let plan = engine.plan_session(
        &["eq-main", "sat-warm", "lim-master"],
        "mix-bus",
        ExecutionTrack::RealtimeMonitor,
        &tight,
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.items.len(), 3);
        let summary = p.render_summary_zh();
        assert!(summary.contains("过采样策略决议"));
        assert!(summary.contains("mix-bus"));
    }
}

#[test]
fn snapshot_integrity_and_diff_tracking() {
    let mut engine = sample_engine();
    let budget = SessionBudget::default_studio(48_000, 256);
    let snap1 = engine.capture_snapshot("基线快照", &["eq-main", "sat-warm"], "master", &budget);
    assert!(snap1.is_ok());
    let Ok(s1) = snap1 else {
        return;
    };
    assert!(s1.verify_integrity().is_ok());

    let mut tampered = s1.clone();
    tampered.integrity_checksum ^= 0xff;
    let tamper_err = tampered.verify_integrity();
    assert!(tamper_err.is_err());
    if let Err(e) = tamper_err {
        assert!(e.to_string().contains("校验和不匹配"));
    }

    assert!(
        engine
            .set_plugin_override(
                "eq-main",
                DualTrackPolicy::new(QualityTier::High, QualityTier::Mastering, false),
            )
            .is_ok()
    );
    let snap2 = engine.capture_snapshot(
        "升级均衡器后",
        &["eq-main", "sat-warm", "lim-master"],
        "master",
        &budget,
    );
    assert!(snap2.is_ok());
    if let Ok(s2) = snap2 {
        assert!(s2.verify_integrity().is_ok());
        let diff = diff_snapshots(&s1, &s2);
        assert!(diff.added_plugins.contains("lim-master"));
        assert!(!diff.changed_entries.is_empty());
    }
}
