use super::{
    AffinityPolicy, BarrierState, ClapThreadPoolSpec, CycleId, ExecRequest, ExecutionMode,
    FallbackReason, PluginId, PluginQuota, PoolSpecError, TaskKind, ThreadPoolConfig, ThreadRole,
    WorkerId,
};
use std::collections::{BTreeMap, BTreeSet};

fn default_config(worker_count: u32) -> ThreadPoolConfig {
    let mut worker_ids = BTreeSet::new();
    for id in 0..worker_count {
        worker_ids.insert(WorkerId(id));
    }
    ThreadPoolConfig {
        worker_ids,
        max_tasks_per_request: 256,
        min_batch_size: 1,
        max_batch_size: 32,
        cycle_budget_ns: 2_000_000,
        fallback_margin_ns: 200_000,
        allow_audio_thread_assist: true,
        max_concurrent_plugins: 4,
        enabled: true,
    }
}

fn default_quota(max_workers: usize) -> PluginQuota {
    PluginQuota {
        weight: 10,
        min_guaranteed_workers: 1,
        max_workers,
        affinity: AffinityPolicy::AudioPreferred,
        priority: 1,
    }
}

#[test]
fn partition_tasks_covers_full_range_and_respects_bounds() -> Result<(), PoolSpecError> {
    let ranges = ClapThreadPoolSpec::partition_tasks(17, 4, 2, 5)?;
    assert!(!ranges.is_empty());
    let mut expected_start = 0u32;
    for r in &ranges {
        assert_eq!(r.start, expected_start);
        assert!(r.len() >= 1 && r.len() <= 5);
        expected_start = r.end;
    }
    assert_eq!(expected_start, 17);
    Ok(())
}

#[test]
fn request_exec_parallel_dispatch_and_barrier_release() -> Result<(), PoolSpecError> {
    let mut spec = ClapThreadPoolSpec::new(default_config(3))?;
    spec.register_plugin(PluginId(1), default_quota(3))?;
    spec.begin_cycle(CycleId(10))?;

    let plan = spec.request_exec(ExecRequest {
        plugin_id: PluginId(1),
        cycle_id: CycleId(10),
        caller: ThreadRole::AudioThread,
        num_tasks: 8,
        task_kind: TaskKind::VoiceBatch,
        estimated_task_ns: 10_000,
        elapsed_cycle_ns: 100_000,
    })?;

    assert_eq!(plan.mode, ExecutionMode::Parallel);
    assert_eq!(plan.fallback_reason, None);
    assert!(plan.uses_audio_thread);
    assert!(!plan.expected_participants.is_empty());

    assert_eq!(
        spec.finish_exec(PluginId(1), CycleId(10)),
        Err(PoolSpecError::BarrierIncomplete {
            arrived: 0,
            expected: plan.expected_participants.len(),
        })
    );

    for task_idx in 0..8 {
        spec.complete_task(PluginId(1), CycleId(10), task_idx)?;
    }

    let mut last_state = BarrierState::Waiting;
    for wid in &plan.expected_participants {
        last_state = spec.arrive_barrier(PluginId(1), CycleId(10), *wid)?;
    }
    assert_eq!(last_state, BarrierState::Released);

    spec.finish_exec(PluginId(1), CycleId(10))?;
    let snap = spec.snapshot();
    assert_eq!(snap.active_plugins, 0);
    assert!(snap.busy_workers.is_empty());
    Ok(())
}

#[test]
fn rejects_reentry_and_nested_worker_calls() -> Result<(), PoolSpecError> {
    let mut spec = ClapThreadPoolSpec::new(default_config(2))?;
    spec.register_plugin(PluginId(7), default_quota(2))?;
    spec.begin_cycle(CycleId(1))?;

    let _plan = spec.request_exec(ExecRequest {
        plugin_id: PluginId(7),
        cycle_id: CycleId(1),
        caller: ThreadRole::AudioThread,
        num_tasks: 4,
        task_kind: TaskKind::ChannelBatch,
        estimated_task_ns: 5_000,
        elapsed_cycle_ns: 0,
    })?;

    let reentry = spec.request_exec(ExecRequest {
        plugin_id: PluginId(7),
        cycle_id: CycleId(1),
        caller: ThreadRole::AudioThread,
        num_tasks: 2,
        task_kind: TaskKind::ChannelBatch,
        estimated_task_ns: 5_000,
        elapsed_cycle_ns: 0,
    });
    assert_eq!(
        reentry,
        Err(PoolSpecError::ReentryDetected {
            plugin_id: PluginId(7),
            cycle_id: CycleId(1),
        })
    );

    let nested = spec.request_exec(ExecRequest {
        plugin_id: PluginId(7),
        cycle_id: CycleId(1),
        caller: ThreadRole::PoolWorker(WorkerId(0)),
        num_tasks: 2,
        task_kind: TaskKind::VoiceBatch,
        estimated_task_ns: 5_000,
        elapsed_cycle_ns: 0,
    });
    assert_eq!(
        nested,
        Err(PoolSpecError::NestedRequestDetected {
            plugin_id: PluginId(7),
            worker_id: WorkerId(0),
        })
    );

    let main_call = spec.request_exec(ExecRequest {
        plugin_id: PluginId(7),
        cycle_id: CycleId(1),
        caller: ThreadRole::MainThread,
        num_tasks: 2,
        task_kind: TaskKind::Standard,
        estimated_task_ns: 5_000,
        elapsed_cycle_ns: 0,
    });
    assert_eq!(
        main_call,
        Err(PoolSpecError::InvalidThreadCaller {
            role: ThreadRole::MainThread,
        })
    );

    let state = spec.plugin_state(PluginId(7));
    assert_eq!(state.map(|s| s.reentry_rejections), Some(2));
    Ok(())
}

#[test]
fn budget_exceeded_falls_back_to_single_thread() -> Result<(), PoolSpecError> {
    let mut spec = ClapThreadPoolSpec::new(default_config(4))?;
    spec.register_plugin(PluginId(2), default_quota(4))?;
    spec.begin_cycle(CycleId(5))?;

    let plan = spec.request_exec(ExecRequest {
        plugin_id: PluginId(2),
        cycle_id: CycleId(5),
        caller: ThreadRole::AudioThread,
        num_tasks: 12,
        task_kind: TaskKind::SpectralBand,
        estimated_task_ns: 50_000,
        elapsed_cycle_ns: 1_900_000,
    })?;

    assert_eq!(plan.mode, ExecutionMode::SingleThreadFallback);
    assert_eq!(plan.fallback_reason, Some(FallbackReason::BudgetExceeded));
    assert!(plan.expected_participants.is_empty());
    assert_eq!(plan.batches.len(), 1);
    assert!(plan.batches[0].run_on_audio_thread);

    for task_idx in 0..12 {
        spec.complete_task(PluginId(2), CycleId(5), task_idx)?;
    }
    spec.finish_exec(PluginId(2), CycleId(5))?;
    assert_eq!(spec.snapshot().total_fallback_dispatches, 1);
    Ok(())
}

#[test]
fn pinned_affinity_and_fair_quota_scheduling() -> Result<(), PoolSpecError> {
    let mut spec = ClapThreadPoolSpec::new(default_config(4))?;
    spec.register_plugin(
        PluginId(1),
        PluginQuota {
            weight: 10,
            min_guaranteed_workers: 1,
            max_workers: 2,
            affinity: AffinityPolicy::Pinned(WorkerId(2)),
            priority: 2,
        },
    )?;
    spec.register_plugin(
        PluginId(2),
        PluginQuota {
            weight: 20,
            min_guaranteed_workers: 1,
            max_workers: 3,
            affinity: AffinityPolicy::DedicatedWorkerPool,
            priority: 1,
        },
    )?;
    spec.begin_cycle(CycleId(2))?;

    let invalid = spec.register_plugin(
        PluginId(99),
        PluginQuota {
            weight: 1,
            min_guaranteed_workers: 1,
            max_workers: 1,
            affinity: AffinityPolicy::Pinned(WorkerId(99)),
            priority: 0,
        },
    );
    assert_eq!(
        invalid,
        Err(PoolSpecError::InvalidAffinityWorker {
            worker_id: WorkerId(99),
        })
    );

    let mut pending = BTreeMap::new();
    pending.insert(PluginId(1), 6u32);
    pending.insert(PluginId(2), 6u32);
    let quotas = spec.allocate_fair_quotas(&pending)?;
    assert_eq!(quotas.get(&PluginId(1)).copied(), Some(2));
    assert_eq!(quotas.get(&PluginId(2)).copied(), Some(2));

    let plan1 = spec.request_exec(ExecRequest {
        plugin_id: PluginId(1),
        cycle_id: CycleId(2),
        caller: ThreadRole::AudioThread,
        num_tasks: 4,
        task_kind: TaskKind::VoiceBatch,
        estimated_task_ns: 1_000,
        elapsed_cycle_ns: 0,
    })?;
    assert!(plan1.expected_participants.contains(&WorkerId(2)));
    assert_eq!(plan1.expected_participants.len(), 1);

    let plan2 = spec.request_exec(ExecRequest {
        plugin_id: PluginId(2),
        cycle_id: CycleId(2),
        caller: ThreadRole::AudioThread,
        num_tasks: 4,
        task_kind: TaskKind::ChannelBatch,
        estimated_task_ns: 1_000,
        elapsed_cycle_ns: 0,
    })?;
    assert!(!plan2.uses_audio_thread);
    assert!(!plan2.expected_participants.contains(&WorkerId(2)));

    spec.abort_exec(PluginId(1), CycleId(2))?;
    spec.abort_exec(PluginId(2), CycleId(2))?;
    assert_eq!(spec.snapshot().active_plugins, 0);
    Ok(())
}

#[test]
fn barrier_rejects_duplicate_and_unexpected_participants() -> Result<(), PoolSpecError> {
    let mut spec = ClapThreadPoolSpec::new(default_config(2))?;
    spec.register_plugin(
        PluginId(3),
        PluginQuota {
            weight: 10,
            min_guaranteed_workers: 1,
            max_workers: 2,
            affinity: AffinityPolicy::DedicatedWorkerPool,
            priority: 1,
        },
    )?;
    spec.begin_cycle(CycleId(8))?;

    let plan = spec.request_exec(ExecRequest {
        plugin_id: PluginId(3),
        cycle_id: CycleId(8),
        caller: ThreadRole::AudioThread,
        num_tasks: 4,
        task_kind: TaskKind::VoiceBatch,
        estimated_task_ns: 2_000,
        elapsed_cycle_ns: 0,
    })?;

    assert_eq!(
        spec.arrive_barrier(PluginId(3), CycleId(8), WorkerId(9)),
        Err(PoolSpecError::UnexpectedBarrierParticipant {
            worker_id: WorkerId(9),
        })
    );

    if let Some(first) = plan.expected_participants.iter().copied().next() {
        let _state = spec.arrive_barrier(PluginId(3), CycleId(8), first)?;
        assert_eq!(
            spec.arrive_barrier(PluginId(3), CycleId(8), first),
            Err(PoolSpecError::DuplicateBarrierParticipant { worker_id: first })
        );
    }

    assert_eq!(
        spec.complete_task(PluginId(3), CycleId(8), 4),
        Err(PoolSpecError::TaskIndexOutOfRange {
            task_index: 4,
            num_tasks: 4,
        })
    );
    spec.complete_task(PluginId(3), CycleId(8), 0)?;
    assert_eq!(
        spec.complete_task(PluginId(3), CycleId(8), 0),
        Err(PoolSpecError::TaskAlreadyCompleted { task_index: 0 })
    );
    Ok(())
}
