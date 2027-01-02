use super::*;

fn sample_spec(
    id: &str,
    visibility: WindowVisibilityState,
    priority: TimerPriority,
    interval_us: u64,
) -> PluginGuiTimerSpec {
    PluginGuiTimerSpec {
        plugin_id: id.to_string(),
        requested_interval_us: interval_us,
        priority,
        visibility,
        phase_hint_us: 0,
        allow_coalesce: true,
    }
}

#[test]
fn policy_validation_rejects_invalid_thresholds() {
    let mut policy = CoalescePolicy::default_spec();
    policy.slot_quantum_us = 0;
    assert!(matches!(
        IdleTimerBudgetScheduler::new(policy),
        Err(IdleTimerError::InvalidPolicy(_))
    ));

    let mut bad_tier = CoalescePolicy::default_spec();
    bad_tier.occluded_interval_us = 10_000;
    assert!(matches!(
        IdleTimerBudgetScheduler::new(bad_tier),
        Err(IdleTimerError::InvalidPolicy(_))
    ));

    let mut bad_soft = CoalescePolicy::default_spec();
    bad_soft.per_plugin_soft_limit_us = bad_soft.frame_budget_us + 1;
    assert!(matches!(
        IdleTimerBudgetScheduler::new(bad_soft),
        Err(IdleTimerError::InvalidPolicy(_))
    ));

    let mut bad_strike = CoalescePolicy::default_spec();
    bad_strike.suspend_strike_threshold = bad_strike.overrun_strike_threshold - 1;
    assert!(matches!(
        IdleTimerBudgetScheduler::new(bad_strike),
        Err(IdleTimerError::InvalidPolicy(_))
    ));
}

#[test]
fn visibility_tiers_throttle_intervals_correctly() {
    let policy = CoalescePolicy::default_spec();
    let mut sched = match IdleTimerBudgetScheduler::new(policy.clone()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(
        sched
            .register_plugin(
                sample_spec(
                    "eq",
                    WindowVisibilityState::Visible,
                    TimerPriority::High,
                    8_000
                ),
                1_000
            )
            .is_ok()
    );

    let rec = match sched.plugin_record("eq") {
        Some(r) => r,
        None => {
            assert!(false, "missing eq");
            return;
        }
    };
    assert_eq!(rec.effective_tier, ThrottleTier::Interactive);
    assert_eq!(rec.effective_interval_us, policy.visible_interval_us);

    assert_eq!(
        sched.update_visibility("eq", WindowVisibilityState::Occluded, 2_000),
        Ok(ThrottleTier::ThrottledOccluded)
    );
    assert_eq!(
        sched.plugin_record("eq").map(|r| r.effective_interval_us),
        Some(policy.occluded_interval_us)
    );

    assert_eq!(
        sched.update_visibility("eq", WindowVisibilityState::Minimized, 3_000),
        Ok(ThrottleTier::DormantMinimized)
    );
    assert_eq!(
        sched.plugin_record("eq").map(|r| r.effective_interval_us),
        Some(policy.minimized_interval_us)
    );

    assert_eq!(
        sched.update_visibility("eq", WindowVisibilityState::Detached, 4_000),
        Ok(ThrottleTier::Suspended)
    );
    let plan = match sched.plan_frame(50_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(plan.active_slots.is_empty());
    assert_eq!(plan.deferred_slots.len(), 1);
    assert_eq!(
        plan.deferred_slots[0].defer_reason,
        Some(DeferReason::WindowSuspended)
    );
}

#[test]
fn phase_stagger_spreads_same_tier_plugins() {
    let policy = CoalescePolicy::default_spec();
    let mut sched = match IdleTimerBudgetScheduler::new(policy.clone()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for id in ["alpha", "beta", "gamma"] {
        assert!(
            sched
                .register_plugin(
                    sample_spec(
                        id,
                        WindowVisibilityState::Visible,
                        TimerPriority::Normal,
                        16_000
                    ),
                    0
                )
                .is_ok()
        );
    }

    let p_a = sched.plugin_record("alpha").map(|r| r.phase_offset_us);
    let p_b = sched.plugin_record("beta").map(|r| r.phase_offset_us);
    let p_c = sched.plugin_record("gamma").map(|r| r.phase_offset_us);

    assert_eq!(p_a, Some(0));
    assert_eq!(p_b, Some(policy.stagger_step_us));
    assert_eq!(p_c, Some(policy.stagger_step_us * 2));
}

#[test]
fn single_frame_budget_circuit_breaker_defers_excess_plugins() {
    let mut policy = CoalescePolicy::default_spec();
    policy.frame_budget_us = 1_000;
    policy.per_plugin_soft_limit_us = 800;

    let mut sched = match IdleTimerBudgetScheduler::new(policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for (id, prio) in [
        ("p_high", TimerPriority::High),
        ("p_norm", TimerPriority::Normal),
        ("p_low", TimerPriority::Low),
        ("p_extra", TimerPriority::Low),
    ] {
        assert!(
            sched
                .register_plugin(
                    sample_spec(id, WindowVisibilityState::Visible, prio, 16_000),
                    0
                )
                .is_ok()
        );
    }

    let plan = match sched.plan_frame(5_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(plan.circuit_tripped);
    assert_eq!(plan.active_slots.len(), 2);
    assert_eq!(plan.deferred_slots.len(), 2);
    assert_eq!(plan.active_slots[0].plugin_id, "p_high");
    assert_eq!(plan.active_slots[1].plugin_id, "p_norm");
    assert_eq!(
        plan.deferred_slots[0].defer_reason,
        Some(DeferReason::EstimatedCostExceedsRemaining)
    );
    assert_eq!(
        plan.deferred_slots[1].defer_reason,
        Some(DeferReason::BudgetCircuitOpen)
    );

    let snap = sched.snapshot();
    assert_eq!(snap.total_circuit_trips, 1);
}

#[test]
fn overrun_hysteresis_penalizes_suspends_and_recovers() {
    let mut policy = CoalescePolicy::default_spec();
    policy.overrun_strike_threshold = 2;
    policy.suspend_strike_threshold = 4;
    policy.recovery_clean_ticks = 2;
    policy.cooldown_us = 50_000;
    policy.frame_budget_us = 4_000;
    policy.per_plugin_soft_limit_us = 800;

    let mut sched = match IdleTimerBudgetScheduler::new(policy.clone()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(
        sched
            .register_plugin(
                sample_spec(
                    "synth",
                    WindowVisibilityState::Visible,
                    TimerPriority::High,
                    16_667
                ),
                0
            )
            .is_ok()
    );

    let mut now = 10_000;
    for expected_state in [
        PenaltyState::Warned,
        PenaltyState::Penalized,
        PenaltyState::Penalized,
        PenaltyState::Suspended,
    ] {
        let plan = match sched.plan_frame(now) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert_eq!(plan.active_slots.len(), 1);
        let summary = match sched.commit_frame(&plan, &[("synth".to_string(), 1_500)], now) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert_eq!(summary.outcomes[0].penalty_state_after, expected_state);
        now = summary.outcomes[0].next_due_us;
    }

    let during_cooldown = match sched.plan_frame(now.saturating_sub(1_000)) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(during_cooldown.active_slots.is_empty());
    assert_eq!(
        during_cooldown.deferred_slots[0].defer_reason,
        Some(DeferReason::PenaltyCooldown)
    );

    let after_cooldown = now.saturating_add(1_000);
    let mut current = after_cooldown;
    for _ in 0..8 {
        let plan = match sched.plan_frame(current) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        if plan.active_slots.is_empty() {
            current = sched.next_wakeup_us().unwrap_or(current + 10_000);
            continue;
        }
        let summary = match sched.commit_frame(&plan, &[("synth".to_string(), 100)], current) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        current = summary.outcomes[0].next_due_us;
        if summary.outcomes[0].penalty_state_after == PenaltyState::Healthy {
            break;
        }
    }

    assert_eq!(
        sched.plugin_record("synth").map(|r| r.penalty_state),
        Some(PenaltyState::Healthy)
    );
    assert_eq!(
        sched.plugin_record("synth").map(|r| r.penalty_multiplier),
        Some(1)
    );
}

#[test]
fn error_messages_are_chinese_and_clock_regression_is_rejected() {
    let policy = CoalescePolicy::default_spec();
    let mut sched = match IdleTimerBudgetScheduler::new(policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let empty_err = sched.register_plugin(
        sample_spec(
            "  ",
            WindowVisibilityState::Visible,
            TimerPriority::Normal,
            10_000,
        ),
        0,
    );
    assert!(matches!(empty_err, Err(IdleTimerError::EmptyPluginId)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("插件标识不能为空"));
    }

    assert!(sched.plan_frame(20_000).is_ok());
    let reg_err = sched.plan_frame(19_999);
    assert!(matches!(
        reg_err,
        Err(IdleTimerError::ClockRegression {
            previous_us: 20_000,
            current_us: 19_999
        })
    ));
    if let Err(err) = reg_err {
        assert!(err.to_string().contains("回退"));
    }
}

#[test]
fn coalescing_groups_nearby_plugins_and_records_skips() {
    let policy = CoalescePolicy::default_spec();
    let mut sched = match IdleTimerBudgetScheduler::new(policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut a = sample_spec(
        "a",
        WindowVisibilityState::Visible,
        TimerPriority::Normal,
        16_000,
    );
    a.phase_hint_us = 0;
    let mut b = sample_spec(
        "b",
        WindowVisibilityState::Visible,
        TimerPriority::Normal,
        16_000,
    );
    b.phase_hint_us = 500;

    assert!(sched.register_plugin(a, 1_000).is_ok());
    assert!(sched.register_plugin(b, 1_000).is_ok());

    let plan = match sched.plan_frame(1_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan.active_slots.len(), 2);
    assert_eq!(plan.coalesced_groups.len(), 2);
    let snap = sched.snapshot();
    assert!(snap.total_coalesced_ticks >= 1);
}
