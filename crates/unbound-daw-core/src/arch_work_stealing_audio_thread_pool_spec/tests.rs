use std::collections::BTreeSet;

use super::{
    AffinityRequirement, AudioPoolSpecError, AudioQuantumSpec, AudioTask, ChaseLevDeque,
    CoreAffinityMask, CoreKind, CoreTopology, PoolHealthStatus, PriorityBudget,
    RealTimePriorityClass, StealDecision, StealOutcome, StealPolicy, TaskPriorityClass,
    WorkStealingAudioThreadPoolSpec, WorkerState,
};

fn core_set(ids: &[u32]) -> BTreeSet<u32> {
    ids.iter().copied().collect()
}

fn default_topology() -> Result<CoreTopology, AudioPoolSpecError> {
    CoreTopology::new(
        8,
        core_set(&[0, 1, 2, 3]),
        core_set(&[4, 5, 6, 7]),
        core_set(&[0, 1]),
    )
}

fn default_quantum() -> Result<AudioQuantumSpec, AudioPoolSpecError> {
    AudioQuantumSpec::new(48_000, 128)
}

fn default_policy() -> StealPolicy {
    StealPolicy {
        min_victim_depth: 2,
        min_load_delta_us: 200,
        imbalance_ratio_bps: 15_000,
        max_steal_batch: 2,
        max_steal_attempts_per_quantum: 3,
        allow_efficiency_steal_from_performance: true,
        victim_cooldown_rounds: 1,
        starvation_age_threshold_quanta: 2,
    }
}

fn build_pool_with_three_workers() -> Result<WorkStealingAudioThreadPoolSpec, AudioPoolSpecError> {
    let topology = default_topology()?;
    let quantum = default_quantum()?;
    let policy = default_policy();
    let mut pool = WorkStealingAudioThreadPoolSpec::new(topology, quantum, policy)?;

    let p0_mask = CoreAffinityMask::from_cores(1, &core_set(&[0, 1]), 8)?;
    let p1_mask = CoreAffinityMask::from_cores(2, &core_set(&[2, 3]), 8)?;
    let e0_mask = CoreAffinityMask::from_cores(3, &core_set(&[4, 5]), 8)?;

    let p0_budget = PriorityBudget::new(RealTimePriorityClass::AudioCritical, quantum, 2_400, 200)?;
    let p1_budget = PriorityBudget::new(RealTimePriorityClass::AudioStandard, quantum, 2_400, 200)?;
    let e0_budget = PriorityBudget::new(RealTimePriorityClass::AuxiliaryDsp, quantum, 2_000, 200)?;

    pool.register_worker(1, p0_mask, p0_budget, 8)?;
    pool.register_worker(2, p1_mask, p1_budget, 8)?;
    pool.register_worker(3, e0_mask, e0_budget, 8)?;
    Ok(pool)
}

#[test]
fn topology_and_affinity_mask_validation() {
    let Ok(topology) = default_topology() else {
        assert!(false);
        return;
    };
    assert_eq!(topology.total_cores(), 8);
    assert_eq!(topology.performance_cores().len(), 4);
    assert_eq!(topology.efficiency_cores().len(), 4);
    assert_eq!(topology.isolated_audio_cores().len(), 2);
    assert_eq!(topology.core_kind(0), Some(CoreKind::Performance));
    assert_eq!(topology.core_kind(5), Some(CoreKind::Efficiency));
    assert_eq!(topology.core_kind(9), None);

    let Ok(p_mask) = CoreAffinityMask::from_cores(1, &core_set(&[0, 1]), 8) else {
        assert!(false);
        return;
    };
    let Ok(e_mask) = CoreAffinityMask::from_cores(2, &core_set(&[4, 5]), 8) else {
        assert!(false);
        return;
    };
    assert_eq!(p_mask.raw_bits(), 0b11);
    assert_eq!(p_mask.core_count(), 2);
    assert!(p_mask.contains_core(1));
    assert!(!p_mask.contains_core(64));
    assert!(!p_mask.intersects(&e_mask));
    assert_eq!(topology.classify_mask(p_mask), Some(CoreKind::Performance));
    assert_eq!(topology.classify_mask(e_mask), Some(CoreKind::Efficiency));
    assert!(topology.is_isolated_mask(p_mask));
    assert!(!topology.is_isolated_mask(e_mask));

    let empty_err = CoreAffinityMask::from_cores(7, &BTreeSet::new(), 8);
    assert_eq!(
        empty_err,
        Err(AudioPoolSpecError::EmptyCoreMask { worker_id: 7 })
    );

    let range_err = CoreAffinityMask::from_cores(7, &core_set(&[8]), 8);
    assert_eq!(
        range_err,
        Err(AudioPoolSpecError::CoreIdOutOfRange {
            core_id: 8,
            max_cores: 8,
        })
    );

    let conflict_err = CoreTopology::new(8, core_set(&[0, 1]), core_set(&[1, 2]), BTreeSet::new());
    assert_eq!(
        conflict_err,
        Err(AudioPoolSpecError::CoreKindConflict { core_id: 1 })
    );

    let no_pcore_err = CoreTopology::new(4, BTreeSet::new(), core_set(&[0, 1]), BTreeSet::new());
    assert_eq!(
        no_pcore_err,
        Err(AudioPoolSpecError::NoPerformanceCoreAvailable)
    );
}

#[test]
fn quantum_and_priority_budget_accounting() {
    let invalid_q = AudioQuantumSpec::new(0, 128);
    assert_eq!(
        invalid_q,
        Err(AudioPoolSpecError::InvalidAudioQuantum {
            sample_rate_hz: 0,
            buffer_frames: 128,
        })
    );

    let Ok(quantum) = default_quantum() else {
        assert!(false);
        return;
    };
    assert_eq!(quantum.sample_rate_hz(), 48_000);
    assert_eq!(quantum.buffer_frames(), 128);
    assert_eq!(quantum.quantum_duration_us(), 2_666);

    let over_budget =
        PriorityBudget::new(RealTimePriorityClass::AudioCritical, quantum, 3_000, 100);
    assert_eq!(
        over_budget,
        Err(AudioPoolSpecError::InvalidPriorityBudget {
            budget_us: 3_000,
            quantum_us: 2_666,
        })
    );

    let Ok(mut budget) =
        PriorityBudget::new(RealTimePriorityClass::AudioCritical, quantum, 2_200, 200)
    else {
        assert!(false);
        return;
    };
    assert_eq!(
        budget.priority_class(),
        RealTimePriorityClass::AudioCritical
    );
    assert_eq!(budget.priority_class().os_priority_level(), 90);
    assert_eq!(RealTimePriorityClass::AudioStandard.os_priority_level(), 70);
    assert_eq!(RealTimePriorityClass::AuxiliaryDsp.os_priority_level(), 40);
    assert_eq!(budget.effective_limit_us(), 2_000);
    assert_eq!(budget.remaining_us(), 2_000);
    assert!(budget.reserve(1_000));
    assert_eq!(budget.used_us(), 1_000);
    assert_eq!(budget.utilization_bps(), 5_000);
    assert!(!budget.reserve(1_200));
    budget.release(400);
    assert_eq!(budget.used_us(), 600);
    budget.reset_quantum();
    assert_eq!(budget.used_us(), 0);
}

#[test]
fn chase_lev_deque_lifo_owner_and_fifo_thief_semantics() {
    let invalid = ChaseLevDeque::<u64>::new(3);
    assert!(matches!(
        invalid,
        Err(AudioPoolSpecError::InvalidDequeCapacity { capacity: 3 })
    ));

    let Ok(mut deque) = ChaseLevDeque::<u64>::new(4) else {
        assert!(false);
        return;
    };
    assert!(deque.is_empty());
    assert_eq!(deque.steal_top(false), StealOutcome::Empty);
    assert_eq!(deque.pop_bottom(), None);

    assert!(deque.push_bottom(1, 10).is_ok());
    assert!(deque.push_bottom(1, 20).is_ok());
    assert!(deque.push_bottom(1, 30).is_ok());
    assert!(deque.push_bottom(1, 40).is_ok());
    assert_eq!(
        deque.push_bottom(1, 50),
        Err(AudioPoolSpecError::DequeOverflow {
            worker_id: 1,
            capacity: 4,
        })
    );

    assert_eq!(deque.peek_top(), Some(&10));
    assert_eq!(deque.steal_top(true), StealOutcome::Aborted);
    assert_eq!(deque.steal_top(false), StealOutcome::Success(10));
    assert_eq!(deque.pop_bottom(), Some(40));
    assert_eq!(deque.pop_bottom(), Some(30));
    assert_eq!(deque.steal_top(false), StealOutcome::Success(20));
    assert!(deque.is_empty());

    let stats = deque.stats();
    assert_eq!(stats.capacity, 4);
    assert_eq!(stats.len, 0);
    assert_eq!(stats.top, 2);
    assert_eq!(stats.bottom, 2);
    assert_eq!(stats.owner_pop_count, 2);
    assert_eq!(stats.steal_success_count, 2);
    assert_eq!(stats.steal_abort_count, 1);
}

#[test]
fn critical_path_dispatch_and_priority_inheritance() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };
    assert_eq!(pool.topology().total_cores(), 8);
    assert_eq!(pool.quantum().buffer_frames(), 128);
    assert_eq!(pool.steal_policy().min_victim_depth, 2);

    let t1 = AudioTask::new(
        1,
        400,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::AnyCore,
    );
    let t2 = AudioTask::new(
        2,
        600,
        TaskPriorityClass::CriticalPath,
        AffinityRequirement::PerformanceOnly,
    )
    .with_dependencies(BTreeSet::from([1]))
    .with_preferred_worker(1);
    let t3 = AudioTask::new(
        3,
        250,
        TaskPriorityClass::BackgroundAux,
        AffinityRequirement::EfficiencyOnly,
    );

    let Ok(report) = pool.dispatch_batch(vec![t1, t2, t3]) else {
        assert!(false);
        return;
    };
    assert_eq!(report.topological_order, vec![1, 2, 3]);
    assert_eq!(report.critical_path_duration_us, 1_000);
    assert!(report.critical_path_tasks.contains(&1));
    assert!(report.critical_path_tasks.contains(&2));
    assert!(!report.critical_path_tasks.contains(&3));

    let Some(w1) = pool.worker(1) else {
        assert!(false);
        return;
    };
    let Some(w2) = pool.worker(2) else {
        assert!(false);
        return;
    };
    let Some(w3) = pool.worker(3) else {
        assert!(false);
        return;
    };
    assert_eq!(w1.worker_id(), 1);
    assert_eq!(w1.core_kind(), CoreKind::Performance);
    assert!(w1.is_isolated());
    assert_eq!(w1.affinity_mask().core_count(), 2);
    assert_eq!(w3.core_kind(), CoreKind::Efficiency);
    assert_eq!(w3.queue_depth(), 1);
    assert_eq!(w1.queue_depth() + w2.queue_depth(), 2);
    assert_eq!(pool.workers().len(), 3);
    assert_eq!(pool.telemetry().total_dispatched, 3);

    let t4 = AudioTask::new(
        4,
        200,
        TaskPriorityClass::BackgroundAux,
        AffinityRequirement::AnyCore,
    );
    let t5 = AudioTask::new(
        5,
        300,
        TaskPriorityClass::HighRealtime,
        AffinityRequirement::PreferPerformance,
    )
    .with_dependencies(BTreeSet::from([4]));
    let Ok(report2) = pool.dispatch_batch(vec![t4, t5]) else {
        assert!(false);
        return;
    };
    assert!(
        report2.promoted_dependencies.is_empty()
            || pool.telemetry().total_priority_inheritances >= 1
    );
}

#[test]
fn priority_inheritance_promotes_non_critical_upstream_dependency() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };

    let long_a = AudioTask::new(
        10,
        900,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::AnyCore,
    );
    let side_low = AudioTask::new(
        11,
        100,
        TaskPriorityClass::BackgroundAux,
        AffinityRequirement::AnyCore,
    );
    let side_rt = AudioTask::new(
        12,
        150,
        TaskPriorityClass::HighRealtime,
        AffinityRequirement::PreferPerformance,
    )
    .with_dependencies(BTreeSet::from([11]));

    let Ok(report) = pool.dispatch_batch(vec![long_a, side_low, side_rt]) else {
        assert!(false);
        return;
    };
    assert!(report.critical_path_tasks.contains(&10));
    assert!(report.promoted_dependencies.contains(&11));
    assert_eq!(pool.telemetry().total_priority_inheritances, 1);
}

#[test]
fn load_imbalance_stealing_and_pcore_pinning_protection() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };

    let tasks = vec![
        AudioTask::new(
            101,
            500,
            TaskPriorityClass::CriticalPath,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            102,
            400,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PreferPerformance,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            103,
            400,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PreferPerformance,
        )
        .with_preferred_worker(1),
    ];

    assert!(pool.dispatch_batch(tasks).is_ok());

    let self_steal = pool.attempt_steal(1, 1, false);
    assert_eq!(
        self_steal,
        Err(AudioPoolSpecError::SelfStealForbidden { worker_id: 1 })
    );

    let Ok(pin_guard) = pool.attempt_steal(3, 1, false) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        pin_guard.decision,
        StealDecision::PinnedTaskSkipped | StealDecision::ThresholdNotMet
    ));

    let Ok(aborted) = pool.attempt_steal(2, 1, true) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        aborted.decision,
        StealDecision::ContentionAborted | StealDecision::ThresholdNotMet
    ));

    let mut heavy_pool = match build_pool_with_three_workers() {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let batch = vec![
        AudioTask::new(
            201,
            350,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            202,
            350,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            203,
            350,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
    ];
    assert!(heavy_pool.dispatch_batch(batch).is_ok());
    let Some(w1_before) = heavy_pool.worker(1) else {
        assert!(false);
        return;
    };
    assert!(w1_before.queue_depth() >= 1);

    let rebalance_records = heavy_pool.rebalance_round();
    assert!(rebalance_records.len() <= heavy_pool.audit_log().len());
}

#[test]
fn deadlock_cycle_detection_and_livelock_park_guard() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };

    let c1 = AudioTask::new(
        1,
        200,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::AnyCore,
    )
    .with_dependencies(BTreeSet::from([2]));
    let c2 = AudioTask::new(
        2,
        200,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::AnyCore,
    )
    .with_dependencies(BTreeSet::from([1]));
    let cycle_res = pool.dispatch_batch(vec![c1, c2]);
    assert!(matches!(
        cycle_res,
        Err(AudioPoolSpecError::DependencyCycleDetected { .. })
    ));

    let missing_dep = AudioTask::new(
        3,
        200,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::AnyCore,
    )
    .with_dependencies(BTreeSet::from([999]));
    assert_eq!(
        pool.dispatch_batch(vec![missing_dep]),
        Err(AudioPoolSpecError::MissingDependency {
            task_id: 3,
            dependency_id: 999,
        })
    );

    for _ in 0..3 {
        let Ok(rec) = pool.attempt_steal(2, 1, false) else {
            assert!(false);
            return;
        };
        assert_eq!(rec.decision, StealDecision::ThresholdNotMet);
    }
    let Ok(parked_rec) = pool.attempt_steal(2, 1, false) else {
        assert!(false);
        return;
    };
    assert_eq!(parked_rec.decision, StealDecision::ThiefParkedByGuard);
    assert_eq!(pool.worker(2).map(|w| w.state()), Some(WorkerState::Parked));
    assert_eq!(pool.telemetry().parked_workers, 1);

    pool.reset_quantum();
    assert_eq!(pool.worker(2).map(|w| w.state()), Some(WorkerState::Active));
    assert_eq!(pool.telemetry().parked_workers, 0);
}

#[test]
fn starvation_aging_execution_and_health_transitions() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };

    let t1 = AudioTask::new(
        501,
        300,
        TaskPriorityClass::BackgroundAux,
        AffinityRequirement::EfficiencyOnly,
    );
    let t2 = AudioTask::new(
        502,
        300,
        TaskPriorityClass::StandardDsp,
        AffinityRequirement::EfficiencyOnly,
    );
    assert!(pool.dispatch_batch(vec![t1, t2]).is_ok());

    let p1 = pool.apply_starvation_aging();
    assert_eq!(p1, 0);
    let p2 = pool.apply_starvation_aging();
    assert_eq!(p2, 2);
    assert_eq!(pool.telemetry().total_aging_promotions, 2);
    assert_eq!(pool.evaluate_health(), PoolHealthStatus::StarvationWarning);

    let Ok(Some(exec1)) = pool.execute_next_on_worker(3) else {
        assert!(false);
        return;
    };
    let Ok(Some(exec2)) = pool.execute_next_on_worker(3) else {
        assert!(false);
        return;
    };
    assert_eq!(pool.execute_next_on_worker(3), Ok(None));
    assert!(pool.completed_tasks().contains(&exec1));
    assert!(pool.completed_tasks().contains(&exec2));
    assert_eq!(pool.telemetry().total_executed, 2);
    assert_eq!(pool.worker(3).map(|w| w.executed_tasks().len()), Some(2));
    assert_eq!(
        pool.worker(3).map(|w| w.deque_stats().owner_pop_count),
        Some(2)
    );
    assert_eq!(pool.worker(3).map(|w| w.budget().used_us()), Some(600));
    assert_eq!(pool.evaluate_health(), PoolHealthStatus::Healthy);
}

#[test]
fn steal_policy_and_chinese_error_diagnostics() {
    let mut bad_policy = default_policy();
    bad_policy.min_victim_depth = 1;
    let err = bad_policy.validate();
    assert!(matches!(
        err,
        Err(AudioPoolSpecError::InvalidStealThreshold { .. })
    ));

    let samples = [
        AudioPoolSpecError::EmptyCoreMask { worker_id: 1 },
        AudioPoolSpecError::CoreIdOutOfRange {
            core_id: 9,
            max_cores: 8,
        },
        AudioPoolSpecError::CoreKindConflict { core_id: 2 },
        AudioPoolSpecError::NoPerformanceCoreAvailable,
        AudioPoolSpecError::DuplicateWorkerId { worker_id: 1 },
        AudioPoolSpecError::WorkerNotFound { worker_id: 9 },
        AudioPoolSpecError::InvalidAudioQuantum {
            sample_rate_hz: 0,
            buffer_frames: 64,
        },
        AudioPoolSpecError::InvalidPriorityBudget {
            budget_us: 5_000,
            quantum_us: 2_666,
        },
        AudioPoolSpecError::InvalidDequeCapacity { capacity: 3 },
        AudioPoolSpecError::DequeOverflow {
            worker_id: 1,
            capacity: 4,
        },
        AudioPoolSpecError::DuplicateTaskId { task_id: 7 },
        AudioPoolSpecError::MissingDependency {
            task_id: 8,
            dependency_id: 9,
        },
        AudioPoolSpecError::DependencyCycleDetected {
            involved_tasks: vec![1, 2],
        },
        AudioPoolSpecError::SelfStealForbidden { worker_id: 1 },
        AudioPoolSpecError::AffinityMismatch {
            task_id: 1,
            worker_id: 2,
        },
        AudioPoolSpecError::NoEligibleWorker { task_id: 5 },
        AudioPoolSpecError::InvalidStealThreshold {
            reason: String::from("阈值越界"),
        },
    ];

    for item in &samples {
        let text = item.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn explicit_steal_success_budget_insufficient_and_overrun_risk() {
    let Ok(mut pool) = build_pool_with_three_workers() else {
        assert!(false);
        return;
    };

    let tasks = vec![
        AudioTask::new(
            701,
            500,
            TaskPriorityClass::CriticalPath,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            702,
            500,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            703,
            500,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
    ];
    assert!(pool.dispatch_batch(tasks).is_ok());
    assert_eq!(pool.evaluate_health(), PoolHealthStatus::Imbalanced);

    let Ok(pin_skip) = pool.attempt_steal(3, 1, false) else {
        assert!(false);
        return;
    };
    assert_eq!(pin_skip.decision, StealDecision::PinnedTaskSkipped);
    assert_eq!(pool.telemetry().total_pinned_skips, 1);

    let Ok(aborted) = pool.attempt_steal(2, 1, true) else {
        assert!(false);
        return;
    };
    assert_eq!(aborted.decision, StealDecision::ContentionAborted);
    assert_eq!(pool.telemetry().total_steals_aborted, 1);

    let Ok(stolen) = pool.attempt_steal(2, 1, false) else {
        assert!(false);
        return;
    };
    assert_eq!(stolen.decision, StealDecision::Stolen);
    assert_eq!(stolen.stolen_task_id, Some(701));
    assert_eq!(pool.telemetry().total_steals_succeeded, 1);
    assert_eq!(pool.worker(1).map(|w| w.queue_depth()), Some(2));
    assert_eq!(pool.worker(2).map(|w| w.queue_depth()), Some(1));

    let Ok(cooldown_block) = pool.attempt_steal(2, 1, false) else {
        assert!(false);
        return;
    };
    assert_eq!(cooldown_block.decision, StealDecision::ThresholdNotMet);

    let Ok(mut tight_pool) = WorkStealingAudioThreadPoolSpec::new(
        match default_topology() {
            Ok(t) => t,
            Err(_) => {
                assert!(false);
                return;
            }
        },
        match default_quantum() {
            Ok(q) => q,
            Err(_) => {
                assert!(false);
                return;
            }
        },
        default_policy(),
    ) else {
        assert!(false);
        return;
    };
    let Ok(q) = default_quantum() else {
        assert!(false);
        return;
    };
    let Ok(m1) = CoreAffinityMask::from_cores(1, &core_set(&[0]), 8) else {
        assert!(false);
        return;
    };
    let Ok(m2) = CoreAffinityMask::from_cores(2, &core_set(&[1]), 8) else {
        assert!(false);
        return;
    };
    let Ok(b1) = PriorityBudget::new(RealTimePriorityClass::AudioCritical, q, 2_200, 200) else {
        assert!(false);
        return;
    };
    let Ok(b2) = PriorityBudget::new(RealTimePriorityClass::AudioStandard, q, 600, 200) else {
        assert!(false);
        return;
    };
    assert!(tight_pool.register_worker(1, m1, b1, 8).is_ok());
    assert!(tight_pool.register_worker(2, m2, b2, 8).is_ok());

    let heavy = vec![
        AudioTask::new(
            801,
            950,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
        AudioTask::new(
            802,
            950,
            TaskPriorityClass::StandardDsp,
            AffinityRequirement::PerformanceOnly,
        )
        .with_preferred_worker(1),
    ];
    assert!(tight_pool.dispatch_batch(heavy).is_ok());
    assert_eq!(
        tight_pool.evaluate_health(),
        PoolHealthStatus::BudgetOverrunRisk
    );

    let Ok(budget_rej) = tight_pool.attempt_steal(2, 1, false) else {
        assert!(false);
        return;
    };
    assert_eq!(budget_rej.decision, StealDecision::BudgetInsufficient);
}
