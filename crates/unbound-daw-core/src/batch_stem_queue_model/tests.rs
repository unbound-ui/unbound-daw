use super::{
    BATCH_STEM_QUEUE_SCHEMA_VERSION, BatchQueueStatus, BatchStemQueue, BatchStemQueueError,
    MAX_BATCH_STEM_SLOTS, MAX_DEPENDENCIES_PER_TASK, MAX_PROGRESS_BPS, MAX_TASK_ATTEMPTS,
    StemOutputFormat, StemPriority, StemTaskSpec, StemTaskStatus,
};

fn sample_spec(
    id: u64,
    name: &str,
    priority: StemPriority,
    duration_frames: u64,
    dependencies: Vec<u64>,
) -> StemTaskSpec {
    StemTaskSpec {
        id,
        stem_name: name.to_string(),
        output_path: format!("renders/{name}.wav"),
        format: StemOutputFormat::Wav24,
        sample_rate_hz: 48_000,
        duration_frames,
        priority,
        max_attempts: 3,
        dependencies,
    }
}

#[test]
fn fixed_slot_allocation_and_capacity_enforcement() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("母带分轨批量渲染")?;
    assert_eq!(queue.schema_version(), BATCH_STEM_QUEUE_SCHEMA_VERSION);
    assert_eq!(queue.slot_capacity(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(queue.free_slot_count(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(queue.queue_status(), BatchQueueStatus::Empty);

    for index in 0..MAX_BATCH_STEM_SLOTS {
        let task_id = (index as u64) + 1;
        let slot = queue.enqueue(sample_spec(
            task_id,
            &format!("stem_{task_id}"),
            StemPriority::Normal,
            48_000,
            Vec::new(),
        ))?;
        assert_eq!(slot, index);
    }

    assert_eq!(queue.task_count(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(queue.free_slot_count(), 0);
    let overflow = queue.enqueue(sample_spec(999, "overflow", StemPriority::Low, 48_000, Vec::new()));
    assert_eq!(
        overflow,
        Err(BatchStemQueueError::QueueFull {
            capacity: MAX_BATCH_STEM_SLOTS
        })
    );

    let oob = queue.enqueue_at(
        MAX_BATCH_STEM_SLOTS,
        sample_spec(1000, "oob", StemPriority::Low, 48_000, Vec::new()),
    );
    assert_eq!(
        oob,
        Err(BatchStemQueueError::SlotIndexOutOfBounds {
            slot_index: MAX_BATCH_STEM_SLOTS,
            capacity: MAX_BATCH_STEM_SLOTS
        })
    );
    Ok(())
}

#[test]
fn dependency_validation_rejects_self_duplicate_missing_and_cycles() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("依赖校验队列")?;

    let self_dep = queue.enqueue(sample_spec(1, "self", StemPriority::Normal, 48_000, vec![1]));
    assert_eq!(self_dep, Err(BatchStemQueueError::SelfDependency { task_id: 1 }));

    let dup_dep = queue.enqueue(sample_spec(
        2,
        "dup",
        StemPriority::Normal,
        48_000,
        vec![1, 1],
    ));
    assert_eq!(
        dup_dep,
        Err(BatchStemQueueError::DuplicateDependency {
            task_id: 2,
            dependency_id: 1
        })
    );

    let too_many_deps: Vec<u64> = (10..=(10 + MAX_DEPENDENCIES_PER_TASK as u64)).collect();
    let too_many = queue.enqueue(sample_spec(
        3,
        "too_many",
        StemPriority::Normal,
        48_000,
        too_many_deps,
    ));
    assert_eq!(
        too_many,
        Err(BatchStemQueueError::TooManyDependencies {
            task_id: 3,
            found: MAX_DEPENDENCIES_PER_TASK + 1,
            limit: MAX_DEPENDENCIES_PER_TASK
        })
    );

    let _ = queue.enqueue(sample_spec(10, "bus", StemPriority::High, 48_000, vec![99]))?;
    assert_eq!(
        queue.validate_dependencies(),
        Err(BatchStemQueueError::MissingDependency {
            task_id: 10,
            dependency_id: 99
        })
    );

    let mut cycle_queue = BatchStemQueue::new("循环依赖队列")?;
    let _ = cycle_queue.enqueue(sample_spec(1, "a", StemPriority::Normal, 48_000, vec![2]))?;
    let _ = cycle_queue.enqueue(sample_spec(2, "b", StemPriority::Normal, 48_000, vec![3]))?;
    let _ = cycle_queue.enqueue(sample_spec(3, "c", StemPriority::Normal, 48_000, vec![1]))?;
    assert_eq!(
        cycle_queue.validate_dependencies(),
        Err(BatchStemQueueError::CyclicDependency {
            cycle_task_ids: vec![1, 2, 3]
        })
    );
    Ok(())
}

#[test]
fn deterministic_topological_order_and_runtime_guards() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("顺序执行队列")?;
    let _ = queue.enqueue(sample_spec(
        30,
        "master",
        StemPriority::Critical,
        96_000,
        vec![10, 20],
    ))?;
    let _ = queue.enqueue(sample_spec(
        20,
        "bass",
        StemPriority::Normal,
        48_000,
        Vec::new(),
    ))?;
    let _ = queue.enqueue(sample_spec(
        10,
        "drums",
        StemPriority::High,
        48_000,
        Vec::new(),
    ))?;

    let order = queue.execution_order()?;
    assert_eq!(order, vec![10, 20, 30]);
    assert_eq!(queue.next_runnable_task_id()?, Some(10));

    let premature = queue.start_task(30);
    assert_eq!(
        premature,
        Err(BatchStemQueueError::DependencyNotCompleted {
            task_id: 30,
            dependency_id: 10,
            status: "等待中"
        })
    );

    queue.start_task(10)?;
    queue.update_progress(10, 5_000, 1_024)?;
    let mid = queue.progress_summary();
    assert_eq!(mid.running_count, 1);
    assert_eq!(mid.pending_count, 2);
    assert_eq!(mid.weighted_progress_bps, 1_250);

    queue.complete_task(10, 2_048, Some("abcdef1234567890".to_string()))?;
    assert_eq!(queue.next_runnable_task_id()?, Some(20));
    queue.start_task(20)?;
    queue.complete_task(20, 4_096, None)?;
    assert_eq!(queue.next_runnable_task_id()?, Some(30));
    queue.start_task(30)?;
    queue.complete_task(30, 8_192, Some("0123456789abcdef".to_string()))?;

    let summary = queue.progress_summary();
    assert_eq!(summary.completed_count, 3);
    assert_eq!(summary.overall_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(summary.weighted_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(summary.total_rendered_bytes, 14_336);
    assert!(summary.is_finished);
    assert!(!summary.has_failures);
    assert_eq!(queue.queue_status(), BatchQueueStatus::Completed);
    Ok(())
}

#[test]
fn retry_and_exhaustion_flow() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("重试流程队列")?;
    let mut spec = sample_spec(1, "vocal", StemPriority::High, 48_000, Vec::new());
    spec.max_attempts = 2;
    let _ = queue.enqueue(spec)?;

    queue.start_task(1)?;
    queue.fail_task(1, "磁盘写入超时")?;
    assert_eq!(
        queue.get_task(1).map(|task| task.status),
        Some(StemTaskStatus::Failed)
    );
    assert!(queue.progress_summary().has_failures);

    queue.retry_task(1)?;
    assert_eq!(
        queue.get_task(1).map(|task| task.status),
        Some(StemTaskStatus::Pending)
    );

    queue.start_task(1)?;
    queue.fail_task(1, "编码器初始化失败")?;
    let (retried, exhausted) = queue.retry_all_failed();
    assert!(retried.is_empty());
    assert_eq!(exhausted, vec![1]);
    assert_eq!(
        queue.retry_task(1),
        Err(BatchStemQueueError::RetryBudgetExhausted {
            task_id: 1,
            attempts: 2,
            max_attempts: 2
        })
    );

    let mut invalid_attempts = sample_spec(2, "bad", StemPriority::Low, 48_000, Vec::new());
    invalid_attempts.max_attempts = MAX_TASK_ATTEMPTS + 1;
    assert_eq!(
        queue.enqueue(invalid_attempts),
        Err(BatchStemQueueError::InvalidMaxAttempts {
            task_id: 2,
            max_attempts: MAX_TASK_ATTEMPTS + 1,
            limit: MAX_TASK_ATTEMPTS
        })
    );
    Ok(())
}

#[test]
fn cancel_cascade_and_cancel_all_active() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("取消级联队列")?;
    let _ = queue.enqueue(sample_spec(1, "drums", StemPriority::High, 48_000, Vec::new()))?;
    let _ = queue.enqueue(sample_spec(2, "drum_bus", StemPriority::Normal, 48_000, vec![1]))?;
    let _ = queue.enqueue(sample_spec(3, "master", StemPriority::Low, 48_000, vec![2]))?;
    let _ = queue.enqueue(sample_spec(4, "fx", StemPriority::Normal, 48_000, Vec::new()))?;

    queue.start_task(1)?;
    let cancelled = queue.cancel_task_cascade(1)?;
    assert_eq!(cancelled, vec![1, 2, 3]);
    assert_eq!(
        queue.get_task(4).map(|task| task.status),
        Some(StemTaskStatus::Pending)
    );

    let rest = queue.cancel_all_active();
    assert_eq!(rest, vec![4]);
    assert_eq!(queue.queue_status(), BatchQueueStatus::Cancelled);
    Ok(())
}

#[test]
fn deterministic_digest_and_canonical_json_roundtrip() -> Result<(), BatchStemQueueError> {
    let mut first = BatchStemQueue::new("确定性摘要队列")?;
    let mut second = BatchStemQueue::new("确定性摘要队列")?;

    let spec_a = sample_spec(10, "drums", StemPriority::High, 48_000, Vec::new());
    let spec_b = sample_spec(20, "master", StemPriority::Critical, 96_000, vec![10]);

    first.enqueue_at(0, spec_a.clone())?;
    first.enqueue_at(1, spec_b.clone())?;
    second.enqueue_at(0, spec_a)?;
    second.enqueue_at(1, spec_b)?;

    let digest_a = first.build_digest()?;
    let digest_b = second.build_digest()?;
    assert_eq!(digest_a.fnv1a64, digest_b.fnv1a64);
    assert_eq!(digest_a.checksum_hex, digest_b.checksum_hex);
    assert_eq!(digest_a.checksum_hex.len(), 16);

    let encoded = first.encode_canonical_json()?;
    let decoded = BatchStemQueue::decode_json(&encoded)?;
    assert_eq!(first, decoded);
    assert_eq!(first.compute_fnv1a64()?, decoded.compute_fnv1a64()?);

    decoded_tamper_check(&encoded)?;
    Ok(())
}

fn decoded_tamper_check(encoded: &str) -> Result<(), BatchStemQueueError> {
    let tampered = encoded.replace("\"schema_version\": 1", "\"schema_version\": 99");
    assert_eq!(
        BatchStemQueue::decode_json(&tampered),
        Err(BatchStemQueueError::UnsupportedSchemaVersion {
            found: 99,
            required: BATCH_STEM_QUEUE_SCHEMA_VERSION
        })
    );
    Ok(())
}

#[test]
fn remove_task_rejects_running_or_referenced_tasks() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("移除校验队列")?;
    let _ = queue.enqueue(sample_spec(1, "lead", StemPriority::High, 48_000, Vec::new()))?;
    let _ = queue.enqueue(sample_spec(2, "bus", StemPriority::Normal, 48_000, vec![1]))?;

    assert_eq!(
        queue.remove_task(1),
        Err(BatchStemQueueError::TaskHasDependents {
            task_id: 1,
            dependent_id: 2
        })
    );

    queue.start_task(1)?;
    assert_eq!(
        queue.remove_task(1),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 1,
            from: "渲染中",
            to: "已移除"
        })
    );

    let removed = queue.remove_task(2)?;
    assert_eq!(removed.spec.id, 2);
    assert_eq!(queue.task_count(), 1);
    Ok(())
}
