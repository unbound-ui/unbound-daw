use super::{
    DispatchDecision, ExecBatchState, ExecCallPhase, FallbackReason, LockDomain, PluginInstanceId,
    PoolHealthSnapshot, PoolLifecycle, ProcessBlockSeq, TaskOutcome, ThreadPoolExecGuard,
    ThreadPoolGuardError, ThreadPoolRequest, ThreadRole, WorkerThreadId, balanced_studio_policy,
    high_core_throughput_policy, realtime_strict_policy, single_thread_safe_policy,
    verify_policy_fingerprint,
};

fn healthy_pool(total_workers: u32) -> PoolHealthSnapshot {
    PoolHealthSnapshot {
        lifecycle: PoolLifecycle::Active,
        total_workers,
        busy_workers: 0,
        blocked_workers: 0,
        queued_tasks: 0,
    }
}

fn base_request(
    plugin_id: PluginInstanceId,
    block_seq: u64,
    timestamp_us: u64,
) -> ThreadPoolRequest {
    ThreadPoolRequest {
        plugin_id,
        block_seq: ProcessBlockSeq(block_seq),
        caller_role: ThreadRole::AudioMain,
        phase: ExecCallPhase::ProcessCallback,
        num_tasks: 4,
        buffer_frames: 256,
        timestamp_us,
        current_reentrancy_depth: 0,
        preferred_worker: None,
    }
}

#[test]
fn policy_presets_validate_and_fingerprint_stable() {
    let presets = [
        realtime_strict_policy(),
        balanced_studio_policy(),
        high_core_throughput_policy(),
        single_thread_safe_policy(),
    ];
    for policy in &presets {
        assert!(policy.validate().is_ok());
        let fp = policy.fingerprint();
        assert!(verify_policy_fingerprint(policy, fp).is_ok());
        assert!(matches!(
            verify_policy_fingerprint(policy, fp.wrapping_add(1)),
            Err(ThreadPoolGuardError::FingerprintMismatch { .. })
        ));
    }

    let mut invalid = realtime_strict_policy();
    invalid.worker_task_timeout_us = invalid.block_deadline_us + 1;
    let err = invalid.validate().err();
    assert!(matches!(
        err,
        Some(ThreadPoolGuardError::InvalidPolicyConfig { .. })
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("单任务超时时间"));
    }
}

#[test]
fn parallel_dispatch_round_robin_and_completion() {
    let mut guard = match ThreadPoolExecGuard::new(balanced_studio_policy()) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let plugin = PluginInstanceId(101);
    guard.register_plugin(plugin, "CLAP 多核混响");

    let req = base_request(plugin, 1, 1000);
    let decision = guard.evaluate_and_dispatch(&req, &healthy_pool(4));
    let (batch_id, assignments) = match decision {
        Ok(DispatchDecision::ParallelDispatch {
            batch_id,
            assignments,
            ..
        }) => (batch_id, assignments),
        other => {
            assert!(false, "预期并行派发，实际 {:?}", other);
            return;
        }
    };
    assert_eq!(assignments.len(), 4);
    assert_eq!(assignments[0].worker_id, WorkerThreadId(0));
    assert_eq!(assignments[3].worker_id, WorkerThreadId(3));

    for idx in 0..3 {
        let state = guard.record_task_completion(
            batch_id,
            idx,
            TaskOutcome::Succeeded,
            1100 + u64::from(idx),
        );
        assert_eq!(state, Ok(ExecBatchState::Running));
    }
    assert!(matches!(
        guard.finalize_batch(batch_id),
        Err(ThreadPoolGuardError::IncompleteBatchFinalization { .. })
    ));
    assert!(matches!(
        guard.record_task_completion(batch_id, 0, TaskOutcome::Succeeded, 1150),
        Err(ThreadPoolGuardError::DuplicateTaskCompletion { .. })
    ));
    assert!(matches!(
        guard.record_task_completion(batch_id, 9, TaskOutcome::Succeeded, 1150),
        Err(ThreadPoolGuardError::TaskIndexOutOfRange { .. })
    ));

    let final_state = guard.record_task_completion(batch_id, 3, TaskOutcome::Succeeded, 1200);
    assert_eq!(final_state, Ok(ExecBatchState::Completed));
    let report = guard.build_audit_report();
    assert_eq!(report.parallel_dispatches, 1);
    assert_eq!(report.completed_batches, 1);
    assert_eq!(report.max_batch_elapsed_us, 200);
}

#[test]
fn guards_reject_unauthorized_role_phase_and_reentrancy() {
    let mut guard = match ThreadPoolExecGuard::new(realtime_strict_policy()) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let plugin = PluginInstanceId(7);
    guard.register_plugin(plugin, "CLAP 合成器");
    let pool = healthy_pool(4);

    let mut bad_role = base_request(plugin, 1, 100);
    bad_role.caller_role = ThreadRole::AudioWorker;
    assert!(matches!(
        guard.evaluate_and_dispatch(&bad_role, &pool),
        Err(ThreadPoolGuardError::UnauthorizedThreadRole { .. })
    ));

    let mut bad_phase = base_request(plugin, 1, 100);
    bad_phase.phase = ExecCallPhase::GuiEvent;
    assert!(matches!(
        guard.evaluate_and_dispatch(&bad_phase, &pool),
        Err(ThreadPoolGuardError::DisallowedPhase { .. })
    ));

    let mut reentrant = base_request(plugin, 1, 100);
    reentrant.current_reentrancy_depth = 1;
    assert!(matches!(
        guard.evaluate_and_dispatch(&reentrant, &pool),
        Err(ThreadPoolGuardError::ReentrantRequestForbidden { .. })
    ));

    assert!(matches!(
        guard.guard_wait_for_non_realtime(ThreadRole::AudioMain, "磁盘加载任务"),
        Err(ThreadPoolGuardError::WaitForNonRealtimeForbidden { .. })
    ));
    assert!(
        guard
            .guard_wait_for_non_realtime(ThreadRole::GuiMain, "磁盘加载任务")
            .is_ok()
    );

    let report = guard.build_audit_report();
    assert_eq!(report.rejected_requests, 3);
    assert_eq!(report.deadlock_cycles_blocked, 2);
}

#[test]
fn lock_order_and_wait_for_cycle_detection() {
    let mut guard = match ThreadPoolExecGuard::new(realtime_strict_policy()) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    assert!(
        guard
            .acquire_lock("worker-0", LockDomain::AudioGraph)
            .is_ok()
    );
    assert!(
        guard
            .acquire_lock("worker-0", LockDomain::PluginInstanceState)
            .is_ok()
    );
    assert!(matches!(
        guard.acquire_lock("worker-0", LockDomain::ThreadPoolDispatch),
        Err(ThreadPoolGuardError::LockOrderViolation { .. })
    ));
    assert!(
        guard
            .release_lock("worker-0", LockDomain::PluginInstanceState)
            .is_ok()
    );
    assert!(
        guard
            .release_lock("worker-0", LockDomain::AudioGraph)
            .is_ok()
    );

    assert!(guard.register_wait_edge("plugin-A", "plugin-B").is_ok());
    assert!(guard.register_wait_edge("plugin-B", "plugin-C").is_ok());
    let cycle_err = guard.register_wait_edge("plugin-C", "plugin-A");
    assert!(matches!(
        cycle_err,
        Err(ThreadPoolGuardError::DeadlockCycleDetected { .. })
    ));
    if let Err(err) = cycle_err {
        assert!(err.message_zh().contains("环路"));
    }

    let report = guard.build_audit_report();
    assert_eq!(report.lock_order_violations, 1);
    assert_eq!(report.deadlock_cycles_blocked, 1);
}

#[test]
fn timeout_sweep_triggers_cooldown_and_inline_fallback() {
    let mut policy = realtime_strict_policy();
    policy.max_consecutive_timeouts = 2;
    policy.timeout_cooldown_blocks = 3;
    policy.block_deadline_us = 1000;
    policy.worker_task_timeout_us = 800;

    let mut guard = match ThreadPoolExecGuard::new(policy) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let plugin = PluginInstanceId(42);
    guard.register_plugin(plugin, "CLAP 母带限幅器");
    let pool = healthy_pool(4);

    let r1 = base_request(plugin, 10, 1000);
    assert!(matches!(
        guard.evaluate_and_dispatch(&r1, &pool),
        Ok(DispatchDecision::ParallelDispatch { .. })
    ));
    let t1 = guard.sweep_timeouts(2500);
    assert_eq!(t1.map(|v| v.len()), Ok(1));
    assert!(!guard.is_plugin_in_cooldown(plugin));

    let r2 = base_request(plugin, 11, 3000);
    assert!(matches!(
        guard.evaluate_and_dispatch(&r2, &pool),
        Ok(DispatchDecision::ParallelDispatch { .. })
    ));
    let t2 = guard.sweep_timeouts(4500);
    assert_eq!(t2.map(|v| v.len()), Ok(1));
    assert!(guard.is_plugin_in_cooldown(plugin));

    let r3 = base_request(plugin, 12, 5000);
    assert!(matches!(
        guard.evaluate_and_dispatch(&r3, &pool),
        Ok(DispatchDecision::InlineFallback {
            reason: FallbackReason::PluginCooldownActive,
            ..
        })
    ));

    guard.advance_block(ProcessBlockSeq(13));
    guard.advance_block(ProcessBlockSeq(14));
    guard.advance_block(ProcessBlockSeq(15));
    assert!(!guard.is_plugin_in_cooldown(plugin));
}

#[test]
fn inline_fallback_for_small_buffer_saturation_and_single_thread() {
    let mut guard = match ThreadPoolExecGuard::new(realtime_strict_policy()) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let plugin = PluginInstanceId(9);
    guard.register_plugin(plugin, "CLAP 均衡器");

    let mut small = base_request(plugin, 1, 100);
    small.buffer_frames = 32;
    assert!(matches!(
        guard.evaluate_and_dispatch(&small, &healthy_pool(4)),
        Ok(DispatchDecision::InlineFallback {
            reason: FallbackReason::BufferTooSmallForParallel,
            ..
        })
    ));

    let saturated = PoolHealthSnapshot {
        lifecycle: PoolLifecycle::Active,
        total_workers: 4,
        busy_workers: 4,
        blocked_workers: 0,
        queued_tasks: 12,
    };
    let normal = base_request(plugin, 2, 200);
    assert!(matches!(
        guard.evaluate_and_dispatch(&normal, &saturated),
        Ok(DispatchDecision::InlineFallback {
            reason: FallbackReason::PoolSaturated,
            ..
        })
    ));

    let mut single_guard = match ThreadPoolExecGuard::new(single_thread_safe_policy()) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    single_guard.register_plugin(plugin, "CLAP 均衡器");
    assert!(matches!(
        single_guard.evaluate_and_dispatch(&normal, &healthy_pool(4)),
        Ok(DispatchDecision::InlineFallback {
            reason: FallbackReason::PoolDisabledByPolicy,
            ..
        })
    ));
}
