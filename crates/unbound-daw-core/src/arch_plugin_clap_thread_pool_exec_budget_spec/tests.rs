use std::collections::BTreeSet;

use super::{
    BudgetTier, ClapThreadPoolScheduler, FallbackPolicy, PluginPoolProfile, PoolConfig, TaskStatus,
    ThreadPoolError, WorkerPriority,
};

fn default_config() -> PoolConfig {
    PoolConfig {
        max_workers: 4,
        block_duration_micros: 5_000,
        budget_ratio_permille: 800,
        reserve_micros: 500,
        min_parallel_tasks: 2,
        max_tasks_per_request: 16,
        default_fallback: FallbackPolicy::SerialInline,
    }
}

fn sample_plugin(
    id: &str,
    preferred_workers: u32,
    allow_serial_fallback: bool,
) -> PluginPoolProfile {
    let mut optional_task_indices = BTreeSet::new();
    optional_task_indices.insert(3);
    PluginPoolProfile {
        plugin_id: id.to_owned(),
        display_name: format!("插件 {}", id),
        preferred_workers,
        max_tasks: 8,
        priority: WorkerPriority::ElevatedDsp,
        allow_serial_fallback,
        optional_task_indices,
    }
}

#[test]
fn config_budget_and_tier_calculation() {
    let cfg = default_config();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.effective_budget_micros(), 3_600);
    assert_eq!(cfg.budget_tier(), BudgetTier::Standard);

    let tight = PoolConfig {
        block_duration_micros: 1_200,
        reserve_micros: 200,
        ..default_config()
    };
    assert_eq!(tight.budget_tier(), BudgetTier::HardRealtime);
    assert_eq!(tight.effective_budget_micros(), 800);

    let wide = PoolConfig {
        block_duration_micros: 10_000,
        reserve_micros: 1_000,
        ..default_config()
    };
    assert_eq!(wide.budget_tier(), BudgetTier::SafeMargin);
    assert_eq!(wide.effective_budget_micros(), 7_200);
}

#[test]
fn invalid_config_rejected_with_chinese_error() {
    let bad_workers = PoolConfig {
        max_workers: 0,
        ..default_config()
    };
    assert_eq!(
        bad_workers.validate(),
        Err(ThreadPoolError::InvalidWorkerCount(0))
    );
    let message = ThreadPoolError::InvalidWorkerCount(0).to_string();
    assert!(message.contains("工作线程数量无效"));

    let bad_reserve = PoolConfig {
        reserve_micros: 5_000,
        ..default_config()
    };
    assert!(matches!(
        bad_reserve.validate(),
        Err(ThreadPoolError::ReserveExceedsBlock { .. })
    ));

    let bad_ratio = PoolConfig {
        budget_ratio_permille: 1_200,
        ..default_config()
    };
    assert_eq!(
        bad_ratio.validate(),
        Err(ThreadPoolError::InvalidDeadlineRatio(1_200))
    );
}

#[test]
fn parallel_dispatch_and_normal_finalize() {
    let mut scheduler = match ClapThreadPoolScheduler::new(default_config()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化调度器失败：{}", err);
            return;
        }
    };
    assert!(
        scheduler
            .register_plugin(sample_plugin("synth.alpha", 3, true))
            .is_ok()
    );

    let batch_id = match scheduler.request_exec("synth.alpha", 10, &[400, 500, 600, 300]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "派发失败：{}", err);
            return;
        }
    };
    assert_eq!(scheduler.available_worker_count(), 1);
    for idx in 0..4u32 {
        let status = scheduler.record_task_completion(batch_id, idx, 1_200 + u64::from(idx) * 100);
        assert_eq!(status, Ok(TaskStatus::Completed));
    }
    assert_eq!(scheduler.finalize_batch(batch_id, 2_000), Ok(true));
    assert_eq!(scheduler.available_worker_count(), 4);

    let snap = scheduler.snapshot();
    assert_eq!(snap.registered_plugins, 1);
    assert_eq!(snap.active_batches, 0);
    assert_eq!(snap.total_dispatched_tasks, 4);
    assert_eq!(snap.total_completed_tasks, 4);
    assert_eq!(snap.total_timed_out_tasks, 0);
    assert_eq!(snap.total_fallback_events, 0);
}

#[test]
fn small_batch_triggers_serial_inline_fallback() {
    let mut scheduler = match ClapThreadPoolScheduler::new(default_config()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化调度器失败：{}", err);
            return;
        }
    };
    assert!(
        scheduler
            .register_plugin(sample_plugin("fx.eq", 2, true))
            .is_ok()
    );

    let batch_id = match scheduler.request_exec("fx.eq", 1, &[200]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "派发失败：{}", err);
            return;
        }
    };
    let Some(batch) = scheduler.batch(batch_id) else {
        assert!(false, "未找到已创建批次");
        return;
    };
    assert_eq!(batch.fallback_used, Some(FallbackPolicy::SerialInline));
    assert_eq!(batch.assigned_workers.len(), 0);
    assert_eq!(scheduler.available_worker_count(), 4);
    assert_eq!(scheduler.fallback_history().len(), 1);
    assert_eq!(scheduler.finalize_batch(batch_id, 300), Ok(true));
}

#[test]
fn pool_exhaustion_respects_fallback_permission() {
    let cfg = PoolConfig {
        max_workers: 2,
        default_fallback: FallbackPolicy::SkipOptionalAndSerial,
        ..default_config()
    };
    let mut scheduler = match ClapThreadPoolScheduler::new(cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化调度器失败：{}", err);
            return;
        }
    };
    assert!(
        scheduler
            .register_plugin(sample_plugin("p1", 2, true))
            .is_ok()
    );
    assert!(
        scheduler
            .register_plugin(sample_plugin("p2", 2, false))
            .is_ok()
    );
    assert!(
        scheduler
            .register_plugin(sample_plugin("p3", 2, true))
            .is_ok()
    );

    let b1 = scheduler.request_exec("p1", 1, &[300, 300]);
    assert!(b1.is_ok());
    assert_eq!(scheduler.available_worker_count(), 0);

    let denied = scheduler.request_exec("p2", 1, &[300, 300]);
    assert_eq!(
        denied,
        Err(ThreadPoolError::PoolExhausted {
            requested: 2,
            available: 0,
        })
    );

    let fallback_id = match scheduler.request_exec("p3", 1, &[100, 100, 100, 100]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "回退派发失败：{}", err);
            return;
        }
    };
    let Some(batch) = scheduler.batch(fallback_id) else {
        assert!(false, "未找到回退批次");
        return;
    };
    assert_eq!(
        batch.fallback_used,
        Some(FallbackPolicy::SkipOptionalAndSerial)
    );
    assert_eq!(
        batch.tasks.get(&3).map(|task| task.status),
        Some(TaskStatus::Cancelled)
    );
    assert_eq!(
        batch.tasks.get(&0).map(|task| task.status),
        Some(TaskStatus::FallenBack)
    );
}

#[test]
fn deadline_enforcement_releases_workers_and_logs_overrun() {
    let mut scheduler = match ClapThreadPoolScheduler::new(default_config()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化调度器失败：{}", err);
            return;
        }
    };
    assert!(
        scheduler
            .register_plugin(sample_plugin("fx.reverb", 4, true))
            .is_ok()
    );

    let batch_id = match scheduler.request_exec("fx.reverb", 42, &[900, 900, 900, 900]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "派发失败：{}", err);
            return;
        }
    };
    assert_eq!(scheduler.is_over_budget(batch_id, 3_600), Ok(false));
    assert_eq!(scheduler.is_over_budget(batch_id, 3_601), Ok(true));
    assert_eq!(
        scheduler.record_task_completion(batch_id, 0, 1_000),
        Ok(TaskStatus::Completed)
    );
    assert_eq!(
        scheduler.enforce_deadline(batch_id, 3_000, None),
        Ok(Vec::new())
    );
    let affected =
        scheduler.enforce_deadline(batch_id, 4_200, Some(FallbackPolicy::SkipOptionalAndSerial));
    assert_eq!(affected, Ok(vec![1, 2, 3]));
    assert_eq!(scheduler.available_worker_count(), 4);
    assert_eq!(scheduler.finalize_batch(batch_id, 4_250), Ok(false));

    let Some(batch) = scheduler.batch(batch_id) else {
        assert!(false, "未找到批次");
        return;
    };
    assert!(batch.overrun);
    assert_eq!(
        batch.tasks.get(&1).map(|task| task.status),
        Some(TaskStatus::FallenBack)
    );
    assert_eq!(
        batch.tasks.get(&3).map(|task| task.status),
        Some(TaskStatus::Cancelled)
    );
    assert_eq!(scheduler.fallback_history().len(), 1);
}

#[test]
fn cancel_batch_and_unregister_plugin() {
    let mut scheduler = match ClapThreadPoolScheduler::new(default_config()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化调度器失败：{}", err);
            return;
        }
    };
    assert!(
        scheduler
            .register_plugin(sample_plugin("fx.delay", 2, true))
            .is_ok()
    );
    assert_eq!(
        scheduler.register_plugin(sample_plugin("fx.delay", 2, true)),
        Err(ThreadPoolError::DuplicatePluginId(String::from("fx.delay")))
    );

    let batch_id = match scheduler.request_exec("fx.delay", 7, &[500, 500]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "派发失败：{}", err);
            return;
        }
    };
    assert_eq!(scheduler.cancel_batch(batch_id), Ok(2));
    assert_eq!(scheduler.available_worker_count(), 4);
    assert_eq!(scheduler.finalize_batch(batch_id, 600), Ok(true));
    assert!(scheduler.unregister_plugin("fx.delay").is_ok());
    assert!(scheduler.plugin_profile("fx.delay").is_none());
}
