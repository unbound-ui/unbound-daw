#[path = "../src/batch_stem_queue_model/mod.rs"]
mod batch_stem_queue_model;

use batch_stem_queue_model::{
    BATCH_STEM_QUEUE_EXTENSION_KEY, BATCH_STEM_QUEUE_SCHEMA_VERSION, BatchQueueStatus,
    BatchStemQueue, BatchStemQueueError, MAX_BATCH_STEM_SLOTS, MAX_DEPENDENCIES_PER_TASK,
    MAX_PROGRESS_BPS, MAX_TASK_ATTEMPTS, SUPPORTED_SAMPLE_RATES_HZ, StemOutputFormat,
    StemPriority, StemTaskSpec, StemTaskStatus,
};

fn make_spec(
    id: u64,
    stem_name: &str,
    format: StemOutputFormat,
    sample_rate_hz: u32,
    duration_frames: u64,
    priority: StemPriority,
    max_attempts: u8,
    dependencies: Vec<u64>,
) -> StemTaskSpec {
    StemTaskSpec {
        id,
        stem_name: stem_name.to_string(),
        output_path: format!("renders/{stem_name}.out"),
        format,
        sample_rate_hz,
        duration_frames,
        priority,
        max_attempts,
        dependencies,
    }
}

fn default_spec(
    id: u64,
    stem_name: &str,
    priority: StemPriority,
    duration_frames: u64,
    dependencies: Vec<u64>,
) -> StemTaskSpec {
    make_spec(
        id,
        stem_name,
        StemOutputFormat::Wav24,
        48_000,
        duration_frames,
        priority,
        3,
        dependencies,
    )
}

fn reference_fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn reference_fnv1a_str(hash: &mut u64, value: &str) {
    reference_fnv1a_bytes(hash, &(value.len() as u64).to_le_bytes());
    reference_fnv1a_bytes(hash, value.as_bytes());
}

#[test]
fn enum_metadata_and_spec_normalization_guards() -> Result<(), BatchStemQueueError> {
    assert_eq!(StemOutputFormat::Wav24.code(), 1);
    assert_eq!(StemOutputFormat::Wav32Float.code(), 2);
    assert_eq!(StemOutputFormat::Flac24.code(), 3);
    assert_eq!(StemOutputFormat::Aiff24.code(), 4);
    assert_eq!(StemOutputFormat::Wav24.label_zh(), "WAV 24 位");
    assert_eq!(StemOutputFormat::Wav32Float.label_zh(), "WAV 32 位浮点");
    assert_eq!(StemOutputFormat::Flac24.label_zh(), "FLAC 24 位");
    assert_eq!(StemOutputFormat::Aiff24.label_zh(), "AIFF 24 位");

    assert_eq!(StemPriority::Critical.rank(), 0);
    assert_eq!(StemPriority::High.rank(), 1);
    assert_eq!(StemPriority::Normal.rank(), 2);
    assert_eq!(StemPriority::Low.rank(), 3);

    assert_eq!(StemTaskStatus::Pending.code(), 1);
    assert_eq!(StemTaskStatus::Running.code(), 2);
    assert_eq!(StemTaskStatus::Completed.code(), 3);
    assert_eq!(StemTaskStatus::Failed.code(), 4);
    assert_eq!(StemTaskStatus::Cancelled.code(), 5);
    assert!(StemTaskStatus::Pending.is_active());
    assert!(StemTaskStatus::Running.is_active());
    assert!(!StemTaskStatus::Completed.is_active());
    assert!(!StemTaskStatus::Failed.is_active());
    assert!(!StemTaskStatus::Cancelled.is_active());
    assert!(!StemTaskStatus::Pending.is_terminal());
    assert!(!StemTaskStatus::Running.is_terminal());
    assert!(StemTaskStatus::Completed.is_terminal());
    assert!(StemTaskStatus::Failed.is_terminal());
    assert!(StemTaskStatus::Cancelled.is_terminal());

    assert_eq!(BatchQueueStatus::Empty.label_zh(), "空队列");
    assert_eq!(BatchQueueStatus::Idle.label_zh(), "待启动");
    assert_eq!(BatchQueueStatus::Running.label_zh(), "执行中");
    assert_eq!(BatchQueueStatus::Completed.label_zh(), "全部完成");
    assert_eq!(
        BatchQueueStatus::CompletedWithErrors.label_zh(),
        "完成但含失败或取消"
    );
    assert_eq!(BatchQueueStatus::Cancelled.label_zh(), "全部取消");

    assert_eq!(
        BatchStemQueue::new("   "),
        Err(BatchStemQueueError::EmptyField { field: "队列名称" })
    );

    let mut queue = BatchStemQueue::new("  规范化测试队列  ")?;
    assert_eq!(queue.queue_name(), "规范化测试队列");
    assert_eq!(queue.schema_version(), BATCH_STEM_QUEUE_SCHEMA_VERSION);
    assert_eq!(queue.slot_capacity(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(queue.slots().len(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(queue.get_slot(0)?, None);
    assert_eq!(
        queue.get_slot(MAX_BATCH_STEM_SLOTS),
        Err(BatchStemQueueError::SlotIndexOutOfBounds {
            slot_index: MAX_BATCH_STEM_SLOTS,
            capacity: MAX_BATCH_STEM_SLOTS,
        })
    );

    for (idx, &rate) in SUPPORTED_SAMPLE_RATES_HZ.iter().enumerate() {
        let id = (idx as u64) + 1;
        let spec = make_spec(
            id,
            &format!("  stem_{id}  "),
            match idx {
                0 => StemOutputFormat::Wav24,
                1 => StemOutputFormat::Wav32Float,
                2 => StemOutputFormat::Flac24,
                _ => StemOutputFormat::Aiff24,
            },
            rate,
            48_000,
            StemPriority::Normal,
            MAX_TASK_ATTEMPTS,
            Vec::new(),
        );
        let slot = queue.enqueue(spec)?;
        assert_eq!(slot, idx);
    }

    let trimmed = queue.get_task(1);
    assert_eq!(trimmed.map(|task| task.spec.stem_name.as_str()), Some("stem_1"));

    let bad_id = make_spec(
        0,
        "zero",
        StemOutputFormat::Wav24,
        48_000,
        1_024,
        StemPriority::Normal,
        1,
        Vec::new(),
    );
    assert_eq!(
        bad_id.validate(),
        Err(BatchStemQueueError::InvalidTaskId { task_id: 0 })
    );

    let bad_name = make_spec(
        10,
        "  ",
        StemOutputFormat::Wav24,
        48_000,
        1_024,
        StemPriority::Normal,
        1,
        Vec::new(),
    );
    assert_eq!(
        bad_name.validate(),
        Err(BatchStemQueueError::EmptyField { field: "分轨名称" })
    );

    let mut bad_path = default_spec(11, "lead", StemPriority::Normal, 1_024, Vec::new());
    bad_path.output_path = "   ".to_string();
    assert_eq!(
        bad_path.validate(),
        Err(BatchStemQueueError::EmptyField { field: "输出路径" })
    );

    let bad_rate = make_spec(
        12,
        "rate",
        StemOutputFormat::Wav24,
        32_000,
        1_024,
        StemPriority::Normal,
        1,
        Vec::new(),
    );
    assert_eq!(
        bad_rate.validate(),
        Err(BatchStemQueueError::InvalidSampleRate {
            task_id: 12,
            sample_rate_hz: 32_000,
        })
    );

    let bad_duration = default_spec(13, "dur", StemPriority::Normal, 0, Vec::new());
    assert_eq!(
        bad_duration.validate(),
        Err(BatchStemQueueError::InvalidDurationFrames { task_id: 13 })
    );

    let zero_attempts = make_spec(
        14,
        "zero_att",
        StemOutputFormat::Wav24,
        48_000,
        1_024,
        StemPriority::Normal,
        0,
        Vec::new(),
    );
    assert_eq!(
        zero_attempts.validate(),
        Err(BatchStemQueueError::InvalidMaxAttempts {
            task_id: 14,
            max_attempts: 0,
            limit: MAX_TASK_ATTEMPTS,
        })
    );

    let dep_zero = default_spec(15, "dep0", StemPriority::Normal, 1_024, vec![0]);
    assert_eq!(
        dep_zero.validate(),
        Err(BatchStemQueueError::InvalidTaskId { task_id: 0 })
    );

    let too_many = default_spec(
        16,
        "many",
        StemPriority::Normal,
        1_024,
        (1..=(MAX_DEPENDENCIES_PER_TASK as u64 + 1)).collect(),
    );
    assert_eq!(
        too_many.validate(),
        Err(BatchStemQueueError::TooManyDependencies {
            task_id: 16,
            found: MAX_DEPENDENCIES_PER_TASK + 1,
            limit: MAX_DEPENDENCIES_PER_TASK,
        })
    );

    let normalized = default_spec(17, "  mix  ", StemPriority::High, 1_024, vec![5, 2, 4])
        .normalized();
    assert_eq!(normalized.stem_name, "mix");
    assert_eq!(normalized.dependencies, vec![2, 4, 5]);

    assert_eq!(
        queue.enqueue_at(0, default_spec(99, "dup_slot", StemPriority::Low, 1_024, Vec::new())),
        Err(BatchStemQueueError::SlotAlreadyOccupied {
            slot_index: 0,
            existing_task_id: 1,
        })
    );
    assert_eq!(
        queue.enqueue(default_spec(1, "dup_id", StemPriority::Low, 1_024, Vec::new())),
        Err(BatchStemQueueError::DuplicateTaskId { task_id: 1 })
    );
    assert_eq!(
        queue.remove_task(777),
        Err(BatchStemQueueError::TaskNotFound { task_id: 777 })
    );

    Ok(())
}

#[test]
fn full_state_transition_matrix_and_invalid_guards() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("状态流转矩阵")?;
    assert_eq!(queue.queue_status(), BatchQueueStatus::Empty);

    queue.enqueue_at(2, default_spec(100, "drums", StemPriority::Normal, 48_000, Vec::new()))?;
    queue.enqueue_at(5, default_spec(200, "bass", StemPriority::High, 48_000, Vec::new()))?;
    queue.enqueue_at(8, default_spec(300, "master", StemPriority::Critical, 144_000, vec![200, 100]))?;
    assert_eq!(queue.queue_status(), BatchQueueStatus::Idle);
    assert_eq!(queue.execution_order()?, vec![200, 100, 300]);
    assert_eq!(queue.next_runnable_task_id()?, Some(200));

    assert_eq!(
        queue.are_dependencies_completed(999),
        Err(BatchStemQueueError::TaskNotFound { task_id: 999 })
    );
    assert!(!queue.are_dependencies_completed(300)?);
    assert!(queue.are_dependencies_completed(200)?);

    assert_eq!(
        queue.update_progress(100, 1_000, 512),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 100,
            from: "等待中",
            to: "渲染中",
        })
    );
    assert_eq!(
        queue.complete_task(100, 512, None),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 100,
            from: "等待中",
            to: "已完成",
        })
    );
    assert_eq!(
        queue.fail_task(100, "尚未启动"),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 100,
            from: "等待中",
            to: "失败",
        })
    );
    assert_eq!(
        queue.retry_task(100),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 100,
            from: "等待中",
            to: "等待中",
        })
    );
    assert_eq!(
        queue.start_task(300),
        Err(BatchStemQueueError::DependencyNotCompleted {
            task_id: 300,
            dependency_id: 100,
            status: "等待中",
        })
    );

    queue.start_task(200)?;
    assert_eq!(queue.queue_status(), BatchQueueStatus::Running);
    assert_eq!(
        queue.start_task(200),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "渲染中",
            to: "渲染中",
        })
    );
    assert_eq!(
        queue.retry_task(200),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "渲染中",
            to: "等待中",
        })
    );
    assert_eq!(
        queue.update_progress(200, MAX_PROGRESS_BPS + 1, 100),
        Err(BatchStemQueueError::InvalidProgressBps {
            task_id: 200,
            progress_bps: MAX_PROGRESS_BPS + 1,
            max_bps: MAX_PROGRESS_BPS,
        })
    );
    assert_eq!(
        queue.fail_task(200, "   "),
        Err(BatchStemQueueError::EmptyField { field: "失败原因" })
    );
    assert_eq!(
        queue.complete_task(200, 1_024, Some("   ".to_string())),
        Err(BatchStemQueueError::EmptyField {
            field: "产物校验摘要",
        })
    );

    queue.update_progress(200, 5_000, 2_048)?;
    assert_eq!(
        queue.start_task(300),
        Err(BatchStemQueueError::DependencyNotCompleted {
            task_id: 300,
            dependency_id: 100,
            status: "等待中",
        })
    );

    queue.complete_task(200, 4_096, Some("  deadbeef01234567  ".to_string()))?;
    assert_eq!(
        queue.get_task(200).and_then(|task| task.completed_digest.as_deref()),
        Some("deadbeef01234567")
    );
    assert_eq!(queue.queue_status(), BatchQueueStatus::Running);
    assert_eq!(queue.next_runnable_task_id()?, Some(100));

    assert_eq!(
        queue.cancel_task(200),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "已取消",
        })
    );
    assert_eq!(
        queue.start_task(200),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "渲染中",
        })
    );
    assert_eq!(
        queue.update_progress(200, 1_000, 4_096),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "渲染中",
        })
    );
    assert_eq!(
        queue.complete_task(200, 4_096, None),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "已完成",
        })
    );
    assert_eq!(
        queue.fail_task(200, "已完成不可失败"),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "失败",
        })
    );
    assert_eq!(
        queue.retry_task(200),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 200,
            from: "已完成",
            to: "等待中",
        })
    );

    queue.start_task(100)?;
    queue.update_progress(100, 2_500, 1_024)?;
    let mid = queue.progress_summary();
    assert_eq!(mid.total_tasks, 3);
    assert_eq!(mid.completed_count, 1);
    assert_eq!(mid.running_count, 1);
    assert_eq!(mid.pending_count, 1);
    assert_eq!(mid.active_slots, 3);
    assert_eq!(mid.free_slots, MAX_BATCH_STEM_SLOTS - 3);
    assert_eq!(mid.overall_progress_bps, 4_166);
    assert!((mid.overall_progress_ratio - 0.4166).abs() < 1e-9);
    assert_eq!(mid.total_duration_frames, 240_000);
    assert_eq!(mid.completed_duration_frames, 48_000);
    assert_eq!(mid.weighted_progress_bps, 2_500);
    assert_eq!(mid.total_rendered_bytes, 5_120);
    assert!(!mid.is_finished);
    assert!(!mid.has_failures);

    queue.fail_task(100, "音频缓冲区溢出")?;
    assert_eq!(
        queue.cancel_task(100),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 100,
            from: "失败",
            to: "已取消",
        })
    );
    assert_eq!(
        queue.start_task(300),
        Err(BatchStemQueueError::DependencyNotCompleted {
            task_id: 300,
            dependency_id: 100,
            status: "失败",
        })
    );

    queue.retry_task(100)?;
    queue.start_task(100)?;
    queue.complete_task(100, 8_192, None)?;
    assert_eq!(queue.next_runnable_task_id()?, Some(300));

    queue.start_task(300)?;
    queue.complete_task(300, 16_384, Some("0011223344556677".to_string()))?;
    assert_eq!(queue.next_runnable_task_id()?, None);
    assert_eq!(queue.queue_status(), BatchQueueStatus::Completed);

    let done = queue.progress_summary();
    assert_eq!(done.overall_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(done.weighted_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(done.completed_duration_frames, 240_000);
    assert_eq!(done.total_rendered_bytes, 28_672);
    assert!(done.is_finished);
    assert!(!done.has_failures);

    Ok(())
}

#[test]
fn cascade_cancel_diamond_dag_and_mixed_terminal_states() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("菱形级联取消")?;
    queue.enqueue(default_spec(1, "root_drums", StemPriority::Critical, 48_000, Vec::new()))?;
    queue.enqueue(default_spec(2, "bus_a", StemPriority::High, 48_000, vec![1]))?;
    queue.enqueue(default_spec(3, "bus_b", StemPriority::High, 48_000, vec![1]))?;
    queue.enqueue(default_spec(4, "master", StemPriority::Normal, 96_000, vec![2, 3]))?;
    queue.enqueue(default_spec(5, "independent", StemPriority::Low, 48_000, Vec::new()))?;

    assert_eq!(
        queue.cancel_task_cascade(404),
        Err(BatchStemQueueError::TaskNotFound { task_id: 404 })
    );

    queue.start_task(1)?;
    let cancelled = queue.cancel_task_cascade(1)?;
    assert_eq!(cancelled, vec![1, 2, 3, 4]);
    assert_eq!(
        queue.get_task(1).and_then(|task| task.last_error.as_deref()),
        Some("任务已由用户或调度器取消")
    );
    assert_eq!(
        queue.get_task(4).and_then(|task| task.last_error.as_deref()),
        Some("前置任务 1 已取消，级联取消")
    );
    assert_eq!(
        queue.get_task(5).map(|task| task.status),
        Some(StemTaskStatus::Pending)
    );
    assert_eq!(
        queue.cancel_task(1),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 1,
            from: "已取消",
            to: "已取消",
        })
    );
    assert_eq!(
        queue.retry_task(2),
        Err(BatchStemQueueError::InvalidStateTransition {
            task_id: 2,
            from: "已取消",
            to: "等待中",
        })
    );

    queue.start_task(5)?;
    queue.complete_task(5, 2_048, Some("aaaabbbbccccdddd".to_string()))?;
    assert_eq!(queue.queue_status(), BatchQueueStatus::CompletedWithErrors);

    let mut mixed = BatchStemQueue::new("混合终态级联")?;
    mixed.enqueue(default_spec(10, "upstream", StemPriority::High, 48_000, Vec::new()))?;
    mixed.enqueue(default_spec(20, "failed_mid", StemPriority::Normal, 48_000, vec![10]))?;
    mixed.enqueue(default_spec(30, "downstream", StemPriority::Low, 48_000, vec![20]))?;
    mixed.enqueue(default_spec(40, "active_sibling", StemPriority::Normal, 48_000, Vec::new()))?;

    mixed.start_task(10)?;
    mixed.complete_task(10, 1_024, None)?;
    mixed.start_task(20)?;
    mixed.fail_task(20, "中间节点失败")?;

    let partial = mixed.cancel_task_cascade(10)?;
    assert_eq!(partial, vec![30]);
    assert_eq!(
        mixed.get_task(10).map(|task| task.status),
        Some(StemTaskStatus::Completed)
    );
    assert_eq!(
        mixed.get_task(20).map(|task| task.status),
        Some(StemTaskStatus::Failed)
    );
    assert_eq!(
        mixed.get_task(30).map(|task| task.status),
        Some(StemTaskStatus::Cancelled)
    );
    assert_eq!(
        mixed.get_task(30).and_then(|task| task.last_error.as_deref()),
        Some("前置任务 10 已取消，级联取消")
    );
    assert_eq!(
        mixed.get_task(40).map(|task| task.status),
        Some(StemTaskStatus::Pending)
    );

    let remaining = mixed.cancel_all_active();
    assert_eq!(remaining, vec![40]);
    assert_eq!(mixed.queue_status(), BatchQueueStatus::CompletedWithErrors);
    assert!(mixed.cancel_all_active().is_empty());

    let mut all_cancel = BatchStemQueue::new("全局取消队列")?;
    all_cancel.enqueue(default_spec(1, "a", StemPriority::Normal, 48_000, Vec::new()))?;
    all_cancel.enqueue(default_spec(2, "b", StemPriority::Normal, 48_000, Vec::new()))?;
    all_cancel.start_task(2)?;
    assert_eq!(all_cancel.cancel_all_active(), vec![1, 2]);
    assert_eq!(all_cancel.queue_status(), BatchQueueStatus::Cancelled);
    Ok(())
}

#[test]
fn retry_budget_reset_and_batch_retry_partitioning() -> Result<(), BatchStemQueueError> {
    let mut queue = BatchStemQueue::new("重试预算测试")?;
    queue.enqueue(make_spec(
        10,
        "single_shot",
        StemOutputFormat::Flac24,
        44_100,
        44_100,
        StemPriority::Critical,
        1,
        Vec::new(),
    ))?;
    queue.enqueue(make_spec(
        20,
        "three_tries",
        StemOutputFormat::Wav32Float,
        96_000,
        96_000,
        StemPriority::High,
        3,
        Vec::new(),
    ))?;
    queue.enqueue(make_spec(
        30,
        "retryable_two",
        StemOutputFormat::Aiff24,
        88_200,
        88_200,
        StemPriority::Normal,
        2,
        Vec::new(),
    ))?;
    queue.enqueue(default_spec(
        40,
        "already_done",
        StemPriority::Low,
        48_000,
        Vec::new(),
    ))?;
    queue.enqueue(default_spec(
        50,
        "waiting_downstream",
        StemPriority::Low,
        48_000,
        vec![20],
    ))?;

    queue.start_task(10)?;
    queue.update_progress(10, 4_000, 1_500)?;
    queue.fail_task(10, "单次预算耗尽")?;
    assert_eq!(
        queue.retry_task(10),
        Err(BatchStemQueueError::RetryBudgetExhausted {
            task_id: 10,
            attempts: 1,
            max_attempts: 1,
        })
    );

    queue.start_task(20)?;
    queue.update_progress(20, 7_500, 9_999)?;
    queue.fail_task(20, "第一次瞬时错误")?;

    queue.start_task(30)?;
    queue.fail_task(30, "首次失败待重试")?;

    queue.start_task(40)?;
    queue.complete_task(40, 2_000, Some("1122334455667788".to_string()))?;

    let (retried, exhausted) = queue.retry_all_failed();
    assert_eq!(retried, vec![20, 30]);
    assert_eq!(exhausted, vec![10]);

    let task_20 = queue.get_task(20);
    assert_eq!(task_20.map(|task| task.status), Some(StemTaskStatus::Pending));
    assert_eq!(task_20.map(|task| task.attempts), Some(1));
    assert_eq!(task_20.map(|task| task.progress_bps), Some(0));
    assert_eq!(task_20.map(|task| task.rendered_bytes), Some(0));
    assert_eq!(task_20.and_then(|task| task.last_error.as_deref()), None);
    assert_eq!(task_20.and_then(|task| task.completed_digest.as_deref()), None);

    queue.start_task(20)?;
    queue.fail_task(20, "第二次瞬时错误")?;
    queue.retry_task(20)?;
    queue.start_task(20)?;
    assert_eq!(queue.get_task(20).map(|task| task.attempts), Some(3));
    queue.complete_task(20, 12_345, Some("ffeeddccbbaa9988".to_string()))?;

    assert_eq!(queue.next_runnable_task_id()?, Some(30));
    queue.start_task(50)?;
    queue.complete_task(50, 4_000, None)?;

    assert_eq!(
        queue.get_task(50).map(|task| task.status),
        Some(StemTaskStatus::Completed)
    );
    Ok(())
}

#[test]
fn fnv1a_digest_determinism_sensitivity_and_reference_match() -> Result<(), BatchStemQueueError> {
    let mut queue_a = BatchStemQueue::new("摘要基准")?;
    let mut queue_b = BatchStemQueue::new("摘要基准")?;

    queue_a.enqueue_at(0, default_spec(10, "drums", StemPriority::High, 48_000, Vec::new()))?;
    queue_a.enqueue_at(1, default_spec(20, "bass", StemPriority::Normal, 48_000, Vec::new()))?;
    queue_a.enqueue_at(2, default_spec(30, "mix", StemPriority::Critical, 96_000, vec![20, 10]))?;

    queue_b.enqueue_at(0, default_spec(10, "drums", StemPriority::High, 48_000, Vec::new()))?;
    queue_b.enqueue_at(1, default_spec(20, "bass", StemPriority::Normal, 48_000, Vec::new()))?;
    queue_b.enqueue_at(2, default_spec(30, "mix", StemPriority::Critical, 96_000, vec![10, 20]))?;

    let digest_a = queue_a.build_digest()?;
    let digest_b = queue_b.build_digest()?;
    assert_eq!(digest_a.fnv1a64, digest_b.fnv1a64);
    assert_eq!(digest_a.checksum_hex, digest_b.checksum_hex);
    assert_eq!(digest_a.checksum_hex, format!("{:016x}", digest_a.fnv1a64));
    assert_eq!(digest_a.execution_order, vec![10, 20, 30]);
    assert_eq!(digest_a.task_digests.len(), 3);
    assert_eq!(digest_a.task_digests[0].task_id, 10);
    assert_eq!(digest_a.task_digests[1].task_id, 20);
    assert_eq!(digest_a.task_digests[2].task_id, 30);
    assert_eq!(digest_a.task_digests[2].dependencies, vec![10, 20]);

    let baseline = queue_a.compute_fnv1a64()?;
    queue_a.start_task(10)?;
    let started = queue_a.compute_fnv1a64()?;
    assert_ne!(baseline, started);

    queue_a.update_progress(10, 3_333, 512)?;
    let progressed = queue_a.compute_fnv1a64()?;
    assert_ne!(started, progressed);

    queue_a.complete_task(10, 1_024, Some("0123456789abcdef".to_string()))?;
    let completed = queue_a.compute_fnv1a64()?;
    assert_ne!(progressed, completed);

    let mut renamed = BatchStemQueue::new("摘要基准变体")?;
    renamed.enqueue_at(0, default_spec(10, "drums", StemPriority::High, 48_000, Vec::new()))?;
    renamed.enqueue_at(1, default_spec(20, "bass", StemPriority::Normal, 48_000, Vec::new()))?;
    renamed.enqueue_at(2, default_spec(30, "mix", StemPriority::Critical, 96_000, vec![10, 20]))?;
    assert_ne!(baseline, renamed.compute_fnv1a64()?);

    let single = BatchStemQueue::new("单任务")?;
    let mut expected = 0xcbf2_9ce4_8422_2325_u64;
    reference_fnv1a_bytes(&mut expected, BATCH_STEM_QUEUE_EXTENSION_KEY.as_bytes());
    reference_fnv1a_bytes(&mut expected, &BATCH_STEM_QUEUE_SCHEMA_VERSION.to_le_bytes());
    reference_fnv1a_str(&mut expected, "单任务");
    reference_fnv1a_bytes(&mut expected, &0_u64.to_le_bytes());
    assert_eq!(single.compute_fnv1a64()?, expected);

    let mut cycle = BatchStemQueue::new("环依赖摘要")?;
    cycle.enqueue(default_spec(1, "a", StemPriority::Normal, 48_000, vec![2]))?;
    cycle.enqueue(default_spec(2, "b", StemPriority::Normal, 48_000, vec![1]))?;
    assert_eq!(
        cycle.compute_fnv1a64(),
        Err(BatchStemQueueError::CyclicDependency {
            cycle_task_ids: vec![1, 2],
        })
    );
    assert_eq!(
        cycle.build_digest(),
        Err(BatchStemQueueError::CyclicDependency {
            cycle_task_ids: vec![1, 2],
        })
    );
    Ok(())
}

#[test]
fn canonical_json_roundtrip_and_integrity_tamper_rejection() -> Result<(), BatchStemQueueError> {
    let empty = BatchStemQueue::new("空队列JSON")?;
    let empty_json = empty.encode_canonical_json()?;
    assert_eq!(BatchStemQueue::decode_json(&empty_json)?, empty);

    let mut first = BatchStemQueue::new("规范往返队列")?;
    let mut second = BatchStemQueue::new("规范往返队列")?;

    first.enqueue_at(0, default_spec(1, "drums", StemPriority::Critical, 48_000, Vec::new()))?;
    first.enqueue_at(1, default_spec(2, "vocal", StemPriority::High, 48_000, Vec::new()))?;
    first.enqueue_at(2, default_spec(3, "synth", StemPriority::Normal, 48_000, Vec::new()))?;
    first.enqueue_at(3, default_spec(4, "guitar", StemPriority::Normal, 48_000, Vec::new()))?;
    first.enqueue_at(4, default_spec(5, "master", StemPriority::Low, 96_000, vec![3, 1]))?;

    second.enqueue_at(0, default_spec(1, "drums", StemPriority::Critical, 48_000, Vec::new()))?;
    second.enqueue_at(1, default_spec(2, "vocal", StemPriority::High, 48_000, Vec::new()))?;
    second.enqueue_at(2, default_spec(3, "synth", StemPriority::Normal, 48_000, Vec::new()))?;
    second.enqueue_at(3, default_spec(4, "guitar", StemPriority::Normal, 48_000, Vec::new()))?;
    second.enqueue_at(4, default_spec(5, "master", StemPriority::Low, 96_000, vec![1, 3]))?;

    for queue in [&mut first, &mut second] {
        queue.start_task(1)?;
        queue.complete_task(1, 4_096, Some("0011aabbccddeeff".to_string()))?;
        queue.start_task(2)?;
        queue.update_progress(2, 6_000, 2_048)?;
        queue.start_task(3)?;
        queue.fail_task(3, "磁盘空间不足")?;
        queue.cancel_task(4)?;
    }

    let json_a = first.encode_canonical_json()?;
    let json_b = second.encode_canonical_json()?;
    assert_eq!(json_a, json_b);

    let ext_pos = json_a.find("\"extension_key\"");
    let name_pos = json_a.find("\"queue_name\"");
    assert!(ext_pos.is_some());
    assert!(name_pos.is_some());
    assert!(ext_pos < name_pos);

    let decoded = BatchStemQueue::decode_json(&json_a)?;
    assert_eq!(decoded, first);
    assert_eq!(decoded.compute_fnv1a64()?, first.compute_fnv1a64()?);
    assert_eq!(decoded.build_digest()?, first.build_digest()?);
    assert_eq!(decoded.queue_status(), BatchQueueStatus::Running);

    assert!(matches!(
        BatchStemQueue::decode_json("{broken"),
        Err(BatchStemQueueError::JsonDeserialize { .. })
    ));

    let bad_version = json_a.replacen("\"schema_version\": 1", "\"schema_version\": 7", 1);
    assert_eq!(
        BatchStemQueue::decode_json(&bad_version),
        Err(BatchStemQueueError::UnsupportedSchemaVersion {
            found: 7,
            required: BATCH_STEM_QUEUE_SCHEMA_VERSION,
        })
    );

    let bad_queue_name = json_a.replacen(
        "\"queue_name\": \"规范往返队列\",\n    \"slots\"",
        "\"queue_name\": \"   \",\n    \"slots\"",
        1,
    );
    assert_eq!(
        BatchStemQueue::decode_json(&bad_queue_name),
        Err(BatchStemQueueError::EmptyField { field: "队列名称" })
    );

    let bad_slot = json_a.replacen("\"slot_index\": 0", "\"slot_index\": 9", 1);
    assert_eq!(
        BatchStemQueue::decode_json(&bad_slot),
        Err(BatchStemQueueError::SlotIndexMismatch {
            slot_index: 0,
            task_id: 1,
            recorded_slot: 9,
        })
    );

    let bad_progress = json_a.replacen(
        "\"progress_bps\": 6000",
        "\"progress_bps\": 10001",
        1,
    );
    assert_eq!(
        BatchStemQueue::decode_json(&bad_progress),
        Err(BatchStemQueueError::InvalidProgressBps {
            task_id: 2,
            progress_bps: 10_001,
            max_bps: MAX_PROGRESS_BPS,
        })
    );

    let bad_attempts = json_a.replacen("\"attempts\": 1", "\"attempts\": 4", 1);
    assert_eq!(
        BatchStemQueue::decode_json(&bad_attempts),
        Err(BatchStemQueueError::AttemptCountOutOfRange {
            task_id: 1,
            attempts: 4,
            max_attempts: 3,
        })
    );

    let bad_completed = json_a.replacen(
        "\"progress_bps\": 10000",
        "\"progress_bps\": 5000",
        1,
    );
    assert_eq!(
        BatchStemQueue::decode_json(&bad_completed),
        Err(BatchStemQueueError::InconsistentTaskState {
            task_id: 1,
            status: "已完成",
            progress_bps: 5_000,
        })
    );

    let bad_pending = json_a.replacen(
        "\"status\": \"Pending\",\n        \"progress_bps\": 0",
        "\"status\": \"Pending\",\n        \"progress_bps\": 120",
        1,
    );
    assert_eq!(
        BatchStemQueue::decode_json(&bad_pending),
        Err(BatchStemQueueError::InconsistentTaskState {
            task_id: 5,
            status: "等待中",
            progress_bps: 120,
        })
    );

    let bad_dep = json_a.replacen(
        "\"dependencies\": [\n            1,\n            3\n          ]",
        "\"dependencies\": [\n            1,\n            999\n          ]",
        1,
    );
    assert_eq!(
        BatchStemQueue::decode_json(&bad_dep),
        Err(BatchStemQueueError::MissingDependency {
            task_id: 5,
            dependency_id: 999,
        })
    );

    Ok(())
}
