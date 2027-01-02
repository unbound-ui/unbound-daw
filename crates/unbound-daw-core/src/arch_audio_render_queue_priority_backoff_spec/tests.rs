use super::*;
use std::collections::BTreeSet;

fn make_request(
    job_id: &str,
    priority: RenderPriority,
    enqueued_at_ms: u64,
    deadline_ms: Option<u64>,
) -> RenderJobRequest {
    RenderJobRequest {
        job_id: job_id.to_owned(),
        project_id: "proj-001".to_owned(),
        priority,
        estimated_duration_ms: 1_500,
        sample_rate_hz: 48_000,
        channel_count: 2,
        enqueued_at_ms,
        deadline_ms,
        max_attempts_override: None,
        tags: BTreeSet::new(),
    }
}

#[test]
fn test_backoff_policy_validation_rejects_invalid_values() {
    let mut policy = BackoffPolicy::default_policy();
    policy.base_delay_ms = 0;
    assert!(matches!(
        policy.validate(),
        Err(QueueSpecError::InvalidPolicy(_))
    ));

    let mut policy = BackoffPolicy::default_policy();
    policy.max_delay_ms = 100;
    assert!(matches!(
        policy.validate(),
        Err(QueueSpecError::InvalidPolicy(_))
    ));

    let mut policy = BackoffPolicy::default_policy();
    policy.multiplier_bps = 9_999;
    assert!(matches!(
        policy.validate(),
        Err(QueueSpecError::InvalidPolicy(_))
    ));

    let mut policy = BackoffPolicy::default_policy();
    policy.max_jitter_bps = 6_000;
    assert!(matches!(
        policy.validate(),
        Err(QueueSpecError::InvalidPolicy(_))
    ));
}

#[test]
fn test_backoff_strategies_are_deterministic_and_bounded() -> Result<(), QueueSpecError> {
    let fixed = BackoffPolicy {
        strategy: BackoffStrategy::Fixed,
        base_delay_ms: 300,
        max_delay_ms: 5_000,
        multiplier_bps: 10_000,
        max_jitter_bps: 0,
        max_attempts: 4,
    };
    assert_eq!(fixed.compute_delay_ms(1, 7)?, 300);
    assert_eq!(fixed.compute_delay_ms(3, 7)?, 300);

    let linear = BackoffPolicy {
        strategy: BackoffStrategy::Linear,
        base_delay_ms: 500,
        max_delay_ms: 1_200,
        multiplier_bps: 10_000,
        max_jitter_bps: 0,
        max_attempts: 4,
    };
    assert_eq!(linear.compute_delay_ms(1, 1)?, 500);
    assert_eq!(linear.compute_delay_ms(2, 1)?, 1_000);
    assert_eq!(linear.compute_delay_ms(3, 1)?, 1_200);

    let exp = BackoffPolicy {
        strategy: BackoffStrategy::Exponential,
        base_delay_ms: 200,
        max_delay_ms: 1_000,
        multiplier_bps: 20_000,
        max_jitter_bps: 0,
        max_attempts: 5,
    };
    assert_eq!(exp.compute_delay_ms(1, 0)?, 200);
    assert_eq!(exp.compute_delay_ms(2, 0)?, 400);
    assert_eq!(exp.compute_delay_ms(3, 0)?, 800);
    assert_eq!(exp.compute_delay_ms(4, 0)?, 1_000);

    let jitter = BackoffPolicy::default_policy();
    let d1 = jitter.compute_delay_ms(2, 42)?;
    let d2 = jitter.compute_delay_ms(2, 42)?;
    assert_eq!(d1, d2);
    assert!((500..=600).contains(&d1));
    Ok(())
}

#[test]
fn test_priority_dispatch_and_reserved_high_slots() -> Result<(), QueueSpecError> {
    let mut policy = RenderQueuePolicy::default_policy();
    policy.max_concurrent_jobs = 2;
    policy.reserved_high_slots = 1;
    let mut scheduler = RenderQueueScheduler::new(policy)?;

    scheduler.enqueue(make_request("low-1", RenderPriority::Low, 100, None))?;
    scheduler.enqueue(make_request("norm-1", RenderPriority::Normal, 100, None))?;
    scheduler.enqueue(make_request("high-1", RenderPriority::High, 200, None))?;

    let first = scheduler.dispatch_next(200)?;
    assert_eq!(first.as_deref(), Some("high-1"));

    let second = scheduler.dispatch_next(200)?;
    assert_eq!(second.as_deref(), Some("norm-1"));

    let third = scheduler.dispatch_next(200)?;
    assert_eq!(third, None);

    scheduler.complete_job("high-1", 500)?;
    scheduler.complete_job("norm-1", 550)?;

    scheduler.enqueue(make_request("norm-2", RenderPriority::Normal, 600, None))?;
    let next_norm = scheduler.dispatch_next(600)?;
    assert_eq!(next_norm.as_deref(), Some("norm-2"));

    let blocked_by_reserved = scheduler.dispatch_next(600)?;
    assert_eq!(blocked_by_reserved, None);

    scheduler.enqueue(make_request("crit-1", RenderPriority::Critical, 610, None))?;
    let uses_reserved = scheduler.dispatch_next(610)?;
    assert_eq!(uses_reserved.as_deref(), Some("crit-1"));
    Ok(())
}

#[test]
fn test_aging_prevents_starvation_and_deadline_boosts_score() -> Result<(), QueueSpecError> {
    let mut policy = RenderQueuePolicy::default_policy();
    policy.aging_interval_ms = 1_000;
    policy.aging_step = 10;
    let mut scheduler = RenderQueueScheduler::new(policy)?;

    scheduler.enqueue(make_request("low-old", RenderPriority::Low, 0, None))?;
    scheduler.enqueue(make_request("high-new", RenderPriority::High, 8_000, None))?;

    let candidate = scheduler.preview_next_candidate(8_000);
    assert_eq!(
        candidate.as_ref().map(|c| c.job_id.as_str()),
        Some("low-old")
    );
    assert_eq!(candidate.as_ref().map(|c| c.effective_score), Some(90));

    scheduler.enqueue(make_request(
        "norm-urgent",
        RenderPriority::Normal,
        8_000,
        Some(12_000),
    ))?;
    let urgent = scheduler.preview_next_candidate(8_000);
    assert_eq!(urgent.as_ref().map(|c| c.job_id.as_str()), Some("low-old"));

    scheduler.enqueue(make_request(
        "high-urgent",
        RenderPriority::High,
        8_000,
        Some(12_000),
    ))?;
    let top = scheduler.preview_next_candidate(8_000);
    assert_eq!(top.as_ref().map(|c| c.job_id.as_str()), Some("high-urgent"));
    assert_eq!(top.as_ref().map(|c| c.deadline_urgent), Some(true));
    Ok(())
}

#[test]
fn test_retry_backoff_dead_letter_and_requeue() -> Result<(), QueueSpecError> {
    let mut policy = RenderQueuePolicy::default_policy();
    policy.backoff = BackoffPolicy {
        strategy: BackoffStrategy::Exponential,
        base_delay_ms: 100,
        max_delay_ms: 1_000,
        multiplier_bps: 20_000,
        max_jitter_bps: 0,
        max_attempts: 3,
    };
    let mut scheduler = RenderQueueScheduler::new(policy)?;
    scheduler.enqueue(make_request("job-retry", RenderPriority::Normal, 0, None))?;

    assert_eq!(scheduler.dispatch_next(0)?.as_deref(), Some("job-retry"));
    let state1 = scheduler.fail_job(
        "job-retry",
        RenderFailureKind::TransientIo,
        "临时读写抖动".to_owned(),
        50,
        1,
    )?;
    assert_eq!(state1, RenderJobState::RetryWait);
    assert_eq!(scheduler.dispatch_next(100)?, None);

    assert_eq!(scheduler.dispatch_next(150)?.as_deref(), Some("job-retry"));
    let state2 = scheduler.fail_job(
        "job-retry",
        RenderFailureKind::PluginTimeout,
        "插件超时".to_owned(),
        200,
        2,
    )?;
    assert_eq!(state2, RenderJobState::RetryWait);

    assert_eq!(scheduler.dispatch_next(400)?.as_deref(), Some("job-retry"));
    let state3 = scheduler.fail_job(
        "job-retry",
        RenderFailureKind::WorkerCrash,
        "进程崩溃".to_owned(),
        450,
        3,
    )?;
    assert_eq!(state3, RenderJobState::DeadLetter);

    let record = scheduler.get_job("job-retry");
    assert_eq!(record.map(|r| r.total_backoff_ms), Some(300));
    assert_eq!(record.map(|r| r.history.len()), Some(3));

    scheduler.requeue_dead_letter("job-retry", 500, true)?;
    assert_eq!(
        scheduler.get_job("job-retry").map(|r| r.state),
        Some(RenderJobState::Pending)
    );
    assert_eq!(
        scheduler.get_job("job-retry").map(|r| r.attempt_count),
        Some(0)
    );
    Ok(())
}

#[test]
fn test_non_retryable_failure_moves_directly_to_dead_letter() -> Result<(), QueueSpecError> {
    let mut scheduler = RenderQueueScheduler::new(RenderQueuePolicy::default_policy())?;
    scheduler.enqueue(make_request("bad-graph", RenderPriority::High, 0, None))?;
    assert_eq!(scheduler.dispatch_next(0)?.as_deref(), Some("bad-graph"));

    let state = scheduler.fail_job(
        "bad-graph",
        RenderFailureKind::InvalidGraph,
        "路由图存在环路".to_owned(),
        20,
        9,
    )?;
    assert_eq!(state, RenderJobState::DeadLetter);
    let snapshot = scheduler.telemetry_snapshot(25);
    assert_eq!(snapshot.dead_letter_count, 1);
    assert_eq!(snapshot.retry_wait_count, 0);
    Ok(())
}

#[test]
fn test_cancel_and_error_messages_are_chinese() -> Result<(), QueueSpecError> {
    let mut scheduler = RenderQueueScheduler::new(RenderQueuePolicy::default_policy())?;
    scheduler.enqueue(make_request("job-c", RenderPriority::Normal, 10, None))?;
    scheduler.cancel_job("job-c", 20, "用户中止渲染".to_owned())?;

    let err = scheduler.cancel_job("job-c", 30, "重复取消".to_owned());
    assert!(matches!(
        err,
        Err(QueueSpecError::InvalidStateTransition { .. })
    ));
    if let Err(e) = err {
        let text = e.to_string();
        assert!(text.contains("渲染任务状态流转非法"));
        assert!(text.contains("已取消"));
    }

    let dup_err = scheduler.enqueue(make_request("job-c", RenderPriority::Normal, 40, None));
    assert!(matches!(dup_err, Err(QueueSpecError::DuplicateJobId(_))));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("渲染任务编号重复"));
    }
    Ok(())
}
