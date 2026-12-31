use super::{
    AudioBlockSpec, ExemptionPolicy, MAX_PLUGIN_ID_LEN, MAX_TRACKED_PLUGINS, MAX_WINDOW_CAPACITY,
    PER_MILLION_SCALE, PluginPriority, PluginThrottleUnit, SlidingWindowStats, ThrottleConfig,
    ThrottleCoordinator, ThrottleError, ThrottleState, TransitionReason, compute_ratio_ppm,
    validate_plugin_id,
};

fn base_config() -> ThrottleConfig {
    ThrottleConfig {
        window_capacity: 8,
        soft_degrade_ratio_ppm: 750_000,
        mute_ratio_ppm: 1_000_000,
        bypass_ratio_ppm: 1_250_000,
        recover_ratio_ppm: 600_000,
        soft_degrade_streak: 2,
        mute_streak: 2,
        bypass_streak: 2,
        recover_streak: 3,
        recover_cooldown_blocks: 2,
        max_total_budget_share_ppm: 800_000,
        exemption: ExemptionPolicy::default(),
    }
}

#[test]
fn config_validation_rejects_invalid_bounds() {
    let mut cfg = base_config();
    cfg.window_capacity = 0;
    assert_eq!(cfg.validate(), Err(ThrottleError::InvalidWindowCapacity));

    cfg = base_config();
    cfg.window_capacity = MAX_WINDOW_CAPACITY + 1;
    assert_eq!(cfg.validate(), Err(ThrottleError::InvalidWindowCapacity));

    cfg = base_config();
    cfg.recover_ratio_ppm = cfg.soft_degrade_ratio_ppm;
    assert_eq!(cfg.validate(), Err(ThrottleError::InvalidThresholdOrder));

    cfg = base_config();
    cfg.soft_degrade_streak = 0;
    assert_eq!(cfg.validate(), Err(ThrottleError::InvalidConsecutiveCount));

    cfg = base_config();
    cfg.max_total_budget_share_ppm = PER_MILLION_SCALE + 1;
    assert_eq!(cfg.validate(), Err(ThrottleError::InvalidTotalBudgetShare));
}

#[test]
fn audio_block_budget_calculation_is_exact() -> Result<(), ThrottleError> {
    let spec = AudioBlockSpec::new(48_000, 256);
    let budget_ns = spec.budget_ns()?;
    assert_eq!(budget_ns, 5_333_333);

    let invalid = AudioBlockSpec::new(0, 256);
    assert_eq!(
        invalid.budget_ns(),
        Err(ThrottleError::InvalidAudioBlockSpec)
    );
    Ok(())
}

#[test]
fn sliding_window_tracks_mean_peak_eviction_and_percentiles() -> Result<(), ThrottleError> {
    let mut stats = SlidingWindowStats::new(4)?;
    assert_eq!(stats.capacity(), 4);
    stats.record(1_000);
    stats.record(5_000);
    stats.record(2_000);
    stats.record(4_000);
    assert_eq!(stats.count(), 4);
    assert_eq!(stats.mean_ns(), 3_000);
    assert_eq!(stats.peak_ns(), 5_000);
    assert_eq!(stats.min_ns(), 1_000);
    assert_eq!(stats.latest_ns(), 4_000);
    assert_eq!(stats.percentile_ns(500), 2_000);
    assert_eq!(stats.percentile_ns(1_000), 5_000);

    stats.record(1_000);
    stats.record(1_000);
    assert_eq!(stats.peak_ns(), 4_000);
    assert_eq!(stats.total_recorded(), 6);

    let snapshot = stats.snapshot(4_000);
    assert_eq!(snapshot.peak_ratio_ppm, PER_MILLION_SCALE);
    Ok(())
}

#[test]
fn state_machine_escalates_and_recovers_with_hysteresis() -> Result<(), ThrottleError> {
    let cfg = base_config();
    let budget_ns = 1_000_000;
    let mut unit = PluginThrottleUnit::new(
        "eq.master".to_owned(),
        PluginPriority::StandardMix,
        15,
        false,
        budget_ns,
        cfg.window_capacity,
    )?;
    assert_eq!(unit.plugin_id(), "eq.master");
    assert_eq!(unit.priority(), PluginPriority::StandardMix);
    assert_eq!(unit.weight(), 15);
    unit.set_allocated_budget_ns(1_000_000)?;
    assert!(!unit.state().is_throttled());
    assert!(!unit.state().is_bypassed());

    assert_eq!(unit.observe_block(800_000, &cfg), None);
    let soft = unit.observe_block(800_000, &cfg);
    assert_eq!(
        soft.as_ref().map(|t| t.to),
        Some(ThrottleState::SoftDegraded)
    );
    assert_eq!(
        soft.as_ref().map(|t| t.reason),
        Some(TransitionReason::ConsecutiveSoftOverrun)
    );
    assert!(unit.state().is_throttled());

    assert_eq!(unit.observe_block(680_000, &cfg), None);
    assert_eq!(unit.observe_block(680_000, &cfg), None);
    assert_eq!(unit.state(), ThrottleState::SoftDegraded);

    assert_eq!(unit.observe_block(1_300_000, &cfg), None);
    let bypassed = unit.observe_block(1_300_000, &cfg);
    assert_eq!(
        bypassed.as_ref().map(|t| t.to),
        Some(ThrottleState::Bypassed)
    );
    assert_eq!(
        bypassed.as_ref().map(|t| t.reason),
        Some(TransitionReason::ConsecutiveBypassOverrun)
    );
    assert!(unit.state().is_bypassed());

    assert_eq!(unit.observe_block(300_000, &cfg), None);
    assert_eq!(unit.observe_block(300_000, &cfg), None);
    let to_muted = unit.observe_block(300_000, &cfg);
    assert_eq!(to_muted.as_ref().map(|t| t.to), Some(ThrottleState::Muted));
    assert_eq!(
        to_muted.as_ref().map(|t| t.reason),
        Some(TransitionReason::HysteresisRecovered)
    );

    assert_eq!(unit.observe_block(300_000, &cfg), None);
    assert_eq!(unit.observe_block(300_000, &cfg), None);
    let to_soft = unit.observe_block(300_000, &cfg);
    assert_eq!(
        to_soft.as_ref().map(|t| t.to),
        Some(ThrottleState::SoftDegraded)
    );

    assert_eq!(unit.observe_block(300_000, &cfg), None);
    assert_eq!(unit.observe_block(300_000, &cfg), None);
    let to_normal = unit.observe_block(300_000, &cfg);
    assert_eq!(
        to_normal.as_ref().map(|t| t.to),
        Some(ThrottleState::Normal)
    );
    assert_eq!(unit.total_transitions(), 5);
    Ok(())
}

#[test]
fn exempt_plugin_blocks_automatic_bypass() -> Result<(), ThrottleError> {
    let cfg = base_config();
    let mut unit = PluginThrottleUnit::new(
        "limiter.master".to_owned(),
        PluginPriority::MasterCritical,
        40,
        false,
        1_000_000,
        cfg.window_capacity,
    )?;

    assert!(unit.is_exempt());
    assert_eq!(unit.observe_block(1_500_000, &cfg), None);
    let clamped = unit.observe_block(1_500_000, &cfg);
    assert_eq!(
        clamped.as_ref().map(|t| t.to),
        Some(ThrottleState::SoftDegraded)
    );
    assert_eq!(
        clamped.as_ref().map(|t| t.reason),
        Some(TransitionReason::ExemptFromBypass)
    );
    assert_eq!(unit.state(), ThrottleState::SoftDegraded);
    assert!(unit.exemption_blocks() >= 1);
    Ok(())
}

#[test]
fn coordinator_allocates_budgets_and_enforces_global_pressure() -> Result<(), ThrottleError> {
    let cfg = base_config();
    let mut coordinator =
        ThrottleCoordinator::for_audio_block(cfg, AudioBlockSpec::new(48_000, 480))?;
    assert_eq!(coordinator.total_block_budget_ns(), 10_000_000);
    assert_eq!(coordinator.config().window_capacity, 8);
    coordinator.register_plugin("master.lim", PluginPriority::MasterCritical, 40, false)?;
    coordinator.register_plugin("monitor.eq", PluginPriority::RealtimeEssential, 20, false)?;
    coordinator.register_plugin("mix.comp", PluginPriority::StandardMix, 10, false)?;
    coordinator.register_plugin("aux.reverb", PluginPriority::BackgroundAuxiliary, 10, false)?;

    let summary = coordinator.summary();
    assert_eq!(summary.usable_budget_ns, 8_000_000);
    assert_eq!(summary.allocated_budget_ns, 8_000_000);
    assert_eq!(coordinator.plugin_budget_ns("master.lim")?, 4_000_000);
    assert_eq!(coordinator.plugin_budget_ns("monitor.eq")?, 2_000_000);
    assert_eq!(coordinator.plugin_budget_ns("mix.comp")?, 1_000_000);
    assert_eq!(coordinator.plugin_budget_ns("aux.reverb")?, 1_000_000);

    let transitions = coordinator.enforce_global_budget(9_500_000);
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].plugin_id, "aux.reverb");
    assert_eq!(transitions[0].to, ThrottleState::SoftDegraded);
    assert_eq!(
        transitions[0].reason,
        TransitionReason::GlobalBudgetPressure
    );
    assert_eq!(
        coordinator.plugin_state("master.lim")?,
        ThrottleState::Normal
    );

    coordinator.unregister_plugin("monitor.eq")?;
    assert_eq!(
        coordinator.plugin_state("monitor.eq"),
        Err(ThrottleError::PluginNotFound)
    );
    Ok(())
}

#[test]
fn validation_and_labels_are_simplified_chinese() {
    assert_eq!(validate_plugin_id(""), Err(ThrottleError::InvalidPluginId));
    assert_eq!(
        validate_plugin_id("bad\nid"),
        Err(ThrottleError::InvalidPluginId)
    );
    let too_long = "a".repeat(MAX_PLUGIN_ID_LEN + 1);
    assert_eq!(
        validate_plugin_id(&too_long),
        Err(ThrottleError::InvalidPluginId)
    );
    assert_eq!(compute_ratio_ppm(500, 1_000), 500_000);
    assert_eq!(compute_ratio_ppm(500, 0), u32::MAX);

    let all_errors = [
        ThrottleError::InvalidWindowCapacity,
        ThrottleError::InvalidBudget,
        ThrottleError::InvalidThresholdOrder,
        ThrottleError::InvalidConsecutiveCount,
        ThrottleError::InvalidPluginId,
        ThrottleError::InvalidPriorityWeight,
        ThrottleError::InvalidElapsedTime,
        ThrottleError::PluginCapacityExceeded,
        ThrottleError::PluginAlreadyRegistered,
        ThrottleError::PluginNotFound,
        ThrottleError::InvalidAudioBlockSpec,
        ThrottleError::InvalidTotalBudgetShare,
        ThrottleError::ExemptCapacityExceeded,
    ];
    for err in all_errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }

    let states = [
        ThrottleState::Normal,
        ThrottleState::SoftDegraded,
        ThrottleState::Muted,
        ThrottleState::Bypassed,
    ];
    for state in states {
        assert!(!state.label_zh().is_empty());
        assert!(!state.label_zh().is_ascii());
    }

    let priorities = [
        PluginPriority::MasterCritical,
        PluginPriority::RealtimeEssential,
        PluginPriority::StandardMix,
        PluginPriority::BackgroundAuxiliary,
    ];
    for priority in priorities {
        assert!(!priority.label_zh().is_empty());
        assert!(priority.default_weight() > 0);
    }

    let reasons = [
        TransitionReason::ConsecutiveSoftOverrun,
        TransitionReason::ConsecutiveMuteOverrun,
        TransitionReason::ConsecutiveBypassOverrun,
        TransitionReason::HysteresisRecovered,
        TransitionReason::ExemptFromBypass,
        TransitionReason::ManualReset,
        TransitionReason::GlobalBudgetPressure,
    ];
    for reason in reasons {
        assert!(!reason.label_zh().is_empty());
        assert!(!reason.label_zh().is_ascii());
    }
    assert!(MAX_TRACKED_PLUGINS >= 128);
}

#[test]
fn manual_reset_restores_normal_state_and_clears_window() -> Result<(), ThrottleError> {
    let cfg = base_config();
    let mut coordinator = ThrottleCoordinator::new(cfg, 4_000_000)?;
    coordinator.register_plugin("fx.delay", PluginPriority::StandardMix, 10, false)?;
    let budget = coordinator.plugin_budget_ns("fx.delay")?;
    let _ = coordinator.record_plugin_block("fx.delay", budget * 2)?;
    let _ = coordinator.record_plugin_block("fx.delay", budget * 2)?;
    assert_eq!(
        coordinator.plugin_state("fx.delay")?,
        ThrottleState::Bypassed
    );

    let reset_ev = coordinator.reset_plugin("fx.delay")?;
    assert_eq!(reset_ev.as_ref().map(|t| t.to), Some(ThrottleState::Normal));
    assert_eq!(
        reset_ev.as_ref().map(|t| t.reason),
        Some(TransitionReason::ManualReset)
    );
    assert_eq!(coordinator.plugin_snapshot("fx.delay")?.sample_count, 0);
    Ok(())
}
