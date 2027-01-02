use super::*;

fn sample_request(clip_id: u64, revision: u64, priority: OverviewPriority) -> OverviewRequest {
    OverviewRequest {
        clip_id,
        source_revision: revision,
        start_frame: 0,
        end_frame: 48_000,
        samples_per_pixel: 256,
        total_bins: 188,
        channel_mode: OverviewChannelMode::StereoSplit,
        priority,
    }
}

#[test]
fn config_validation_rejects_invalid_bounds_in_chinese() {
    let bad_workers = WorkerPoolConfig {
        max_workers: 0,
        ..WorkerPoolConfig::default()
    };
    let err = OverviewWorkerPool::new(bad_workers);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("工作线程上限无效"));
    }

    let bad_queue = WorkerPoolConfig {
        max_queue_len: 0,
        ..WorkerPoolConfig::default()
    };
    let err = OverviewWorkerPool::new(bad_queue);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("队列容量无效"));
    }

    let bad_retries = WorkerPoolConfig {
        max_retries: 99,
        ..WorkerPoolConfig::default()
    };
    let err = OverviewWorkerPool::new(bad_retries);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("最大重试次数无效"));
    }

    let bad_budget = WorkerPoolConfig {
        per_tick_bin_budget: 0,
        ..WorkerPoolConfig::default()
    };
    let err = OverviewWorkerPool::new(bad_budget);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("单周期分桶预算无效"));
    }
}

#[test]
fn request_validation_rejects_bad_ranges_and_zero_scales() -> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig::default())?;

    let mut req = sample_request(1, 1, OverviewPriority::VisibleTrack);
    req.start_frame = 100;
    req.end_frame = 100;
    assert_eq!(
        pool.submit(req.clone(), None),
        Err(WaveformWorkerPoolError::InvalidFrameRange {
            start_frame: 100,
            end_frame: 100
        })
    );

    req.start_frame = 0;
    req.end_frame = 48_000;
    req.samples_per_pixel = 0;
    assert_eq!(
        pool.submit(req.clone(), None),
        Err(WaveformWorkerPoolError::InvalidZoomScale {
            samples_per_pixel: 0
        })
    );

    req.samples_per_pixel = 128;
    req.total_bins = 0;
    assert_eq!(
        pool.submit(req, None),
        Err(WaveformWorkerPoolError::ZeroBinsRequested)
    );
    Ok(())
}

#[test]
fn priority_scheduling_orders_highest_weight_first() -> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_workers: 2,
        ..WorkerPoolConfig::default()
    })?;

    let low = pool.submit(
        sample_request(1, 1, OverviewPriority::BackgroundPrefetch),
        None,
    )?;
    let mid = pool.submit(sample_request(2, 1, OverviewPriority::VisibleTrack), None)?;
    let high = pool.submit(sample_request(3, 1, OverviewPriority::ActiveEditing), None)?;
    let playhead = pool.submit(
        sample_request(4, 1, OverviewPriority::PlayheadAdjacent),
        None,
    )?;

    let order = pool.queued_job_ids_sorted();
    assert_eq!(
        order,
        vec![high.job_id, playhead.job_id, mid.job_id, low.job_id]
    );

    let first = pool.dispatch_next();
    let second = pool.dispatch_next();
    assert_eq!(
        first,
        DispatchDecision::Dispatched {
            worker_id: 1,
            job_id: high.job_id
        }
    );
    assert_eq!(
        second,
        DispatchDecision::Dispatched {
            worker_id: 2,
            job_id: playhead.job_id
        }
    );
    assert_eq!(
        pool.dispatch_next(),
        DispatchDecision::AllWorkersBusy { active_workers: 2 }
    );
    Ok(())
}

#[test]
fn aging_and_priority_boost_prevent_starvation() -> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        starvation_aging_ticks: 5,
        ..WorkerPoolConfig::default()
    })?;

    let old_low = pool.submit(
        sample_request(10, 1, OverviewPriority::BackgroundPrefetch),
        None,
    )?;
    pool.advance_tick(60);
    let fresh_visible = pool.submit(sample_request(11, 1, OverviewPriority::VisibleTrack), None)?;

    let order = pool.queued_job_ids_sorted();
    assert_eq!(order[0], old_low.job_id);
    assert_eq!(order[1], fresh_visible.job_id);

    let boosted = pool.boost_priority(fresh_visible.job_id, 10)?;
    assert_eq!(boosted, 10);
    let order_after_boost = pool.queued_job_ids_sorted();
    assert_eq!(order_after_boost[0], fresh_visible.job_id);

    let overflow = pool.boost_priority(fresh_visible.job_id, 95);
    assert!(matches!(
        overflow,
        Err(WaveformWorkerPoolError::InvalidPriorityBoost { .. })
    ));
    Ok(())
}

#[test]
fn deduplication_merges_active_requests_and_upgrades_priority()
-> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig::default())?;

    let first = pool.submit(
        sample_request(7, 2, OverviewPriority::OffscreenTimeline),
        None,
    )?;
    let second = pool.submit(
        sample_request(7, 2, OverviewPriority::PlayheadAdjacent),
        None,
    )?;

    assert!(!first.deduplicated);
    assert!(second.deduplicated);
    assert!(second.upgraded_priority);
    assert_eq!(first.job_id, second.job_id);

    let third = pool.submit(
        sample_request(7, 2, OverviewPriority::BackgroundPrefetch),
        None,
    )?;
    assert!(third.deduplicated);
    assert!(!third.upgraded_priority);

    let metrics = pool.snapshot_metrics();
    assert_eq!(metrics.submitted_total, 1);
    assert_eq!(metrics.deduplicated_total, 2);
    assert_eq!(
        pool.job(first.job_id).map(|j| j.priority),
        Some(OverviewPriority::PlayheadAdjacent)
    );
    Ok(())
}

#[test]
fn hierarchical_cancellation_token_cascades_queued_and_running_jobs()
-> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_workers: 1,
        ..WorkerPoolConfig::default()
    })?;

    let root = pool.create_token(100, None)?;
    let child_a = pool.submit(
        sample_request(100, 1, OverviewPriority::ActiveEditing),
        Some(root),
    )?;
    let child_b = pool.submit(
        sample_request(101, 1, OverviewPriority::VisibleTrack),
        Some(root),
    )?;

    let decision = pool.dispatch_next();
    assert_eq!(
        decision,
        DispatchDecision::Dispatched {
            worker_id: 1,
            job_id: child_a.job_id
        }
    );

    let summary = pool.cancel_token(root, CancellationReason::ClipDeleted)?;
    assert!(summary.cancelled_tokens.contains(&root));
    assert!(summary.cancelled_tokens.contains(&child_a.token_id));
    assert!(summary.cancelled_tokens.contains(&child_b.token_id));
    assert!(summary.cancelled_jobs.contains(&child_b.job_id));
    assert!(summary.marked_cancelling_jobs.contains(&child_a.job_id));
    assert!(pool.is_token_cancelled(child_a.token_id)?);

    assert_eq!(
        pool.job(child_b.job_id).map(|j| j.state),
        Some(JobState::Cancelled)
    );
    assert_eq!(
        pool.job(child_a.job_id).map(|j| j.state),
        Some(JobState::Cancelling)
    );

    let should_abort = pool.report_progress(1, child_a.job_id, 64)?;
    assert!(should_abort);

    pool.acknowledge_cancel(1, child_a.job_id)?;
    assert_eq!(
        pool.job(child_a.job_id).map(|j| j.state),
        Some(JobState::Cancelled)
    );

    let late_child = pool.submit(
        sample_request(102, 1, OverviewPriority::VisibleTrack),
        Some(root),
    )?;
    assert_eq!(
        pool.job(late_child.job_id).map(|j| j.state),
        Some(JobState::Cancelled)
    );
    Ok(())
}

#[test]
fn retry_and_terminal_failure_flow_works_cleanly() -> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_workers: 1,
        max_retries: 1,
        ..WorkerPoolConfig::default()
    })?;

    let sub = pool.submit(sample_request(21, 1, OverviewPriority::VisibleTrack), None)?;
    assert_eq!(
        pool.dispatch_next(),
        DispatchDecision::Dispatched {
            worker_id: 1,
            job_id: sub.job_id
        }
    );

    let after_first_fail = pool.fail_job(1, sub.job_id, "临时解码缓冲区不足", true)?;
    assert_eq!(after_first_fail, JobState::Queued);

    assert_eq!(
        pool.dispatch_next(),
        DispatchDecision::Dispatched {
            worker_id: 2,
            job_id: sub.job_id
        }
    );

    let after_second_fail = pool.fail_job(2, sub.job_id, "采样率元数据损坏", true)?;
    assert_eq!(after_second_fail, JobState::Failed);

    let metrics = pool.snapshot_metrics();
    assert_eq!(metrics.retried_total, 1);
    assert_eq!(metrics.failed_total, 1);
    assert_eq!(metrics.running_count, 0);
    assert_eq!(metrics.queued_count, 0);
    Ok(())
}

#[test]
fn supersede_older_revisions_cancels_stale_and_rejects_old_submits()
-> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_workers: 1,
        ..WorkerPoolConfig::default()
    })?;

    let v1 = pool.submit(
        sample_request(55, 1, OverviewPriority::BackgroundPrefetch),
        None,
    )?;
    let v2 = pool.submit(sample_request(55, 2, OverviewPriority::VisibleTrack), None)?;
    let affected = pool.supersede_older_revisions(55, 3);
    assert!(affected.contains(&v1.job_id));
    assert!(affected.contains(&v2.job_id));

    let rejected = pool.submit(sample_request(55, 2, OverviewPriority::ActiveEditing), None);
    assert_eq!(
        rejected,
        Err(WaveformWorkerPoolError::StaleRevision {
            clip_id: 55,
            latest: 3,
            actual: 2
        })
    );

    let v3 = pool.submit(sample_request(55, 3, OverviewPriority::ActiveEditing), None)?;
    assert_eq!(pool.job(v3.job_id).map(|j| j.state), Some(JobState::Queued));
    Ok(())
}

#[test]
fn preemption_and_completion_update_metrics_and_prune_terminal()
-> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_workers: 1,
        preempt_on_active_edit: true,
        ..WorkerPoolConfig::default()
    })?;

    let bg = pool.submit(
        sample_request(1, 1, OverviewPriority::BackgroundPrefetch),
        None,
    )?;
    assert_eq!(
        pool.dispatch_next(),
        DispatchDecision::Dispatched {
            worker_id: 1,
            job_id: bg.job_id
        }
    );

    let active = pool.submit(sample_request(2, 1, OverviewPriority::ActiveEditing), None)?;
    let preempted = pool.preempt_lowest_if_needed(OverviewPriority::ActiveEditing);
    assert_eq!(preempted, Some((1, bg.job_id)));
    assert_eq!(pool.job(bg.job_id).map(|j| j.state), Some(JobState::Queued));

    let dispatched = pool.dispatch_batch();
    assert_eq!(
        dispatched,
        vec![DispatchDecision::Dispatched {
            worker_id: 2,
            job_id: active.job_id
        }]
    );

    assert!(!pool.report_progress(2, active.job_id, 100)?);
    pool.complete_job(2, active.job_id)?;

    let cancelled = pool.cancel_by_clip(1, CancellationReason::ViewportScrolledOut);
    assert!(cancelled.contains(&bg.job_id));

    let metrics = pool.snapshot_metrics();
    assert_eq!(metrics.preempted_total, 1);
    assert_eq!(metrics.completed_total, 1);
    assert_eq!(metrics.cancelled_total, 1);
    assert_eq!(metrics.completed_bins_total, 188);

    pool.advance_tick(20);
    let pruned = pool.prune_terminal_jobs(10);
    assert_eq!(pruned, 2);
    assert!(pool.job(active.job_id).is_none());
    assert!(pool.job(bg.job_id).is_none());
    Ok(())
}

#[test]
fn queue_capacity_limit_returns_structured_error() -> Result<(), WaveformWorkerPoolError> {
    let mut pool = OverviewWorkerPool::new(WorkerPoolConfig {
        max_queue_len: 2,
        ..WorkerPoolConfig::default()
    })?;

    pool.submit(sample_request(1, 1, OverviewPriority::VisibleTrack), None)?;
    pool.submit(sample_request(2, 1, OverviewPriority::VisibleTrack), None)?;
    let err = pool.submit(sample_request(3, 1, OverviewPriority::VisibleTrack), None);
    assert_eq!(
        err,
        Err(WaveformWorkerPoolError::QueueCapacityExceeded {
            current: 2,
            capacity: 2
        })
    );
    Ok(())
}
