use std::collections::BTreeMap;

use super::bandwidth::{BandwidthBudget, refill_and_consume_tokens};
use super::checksum::{
    ChunkCrc32c, ChunkSha256, constant_time_eq_bytes, crc32c, sha256_hex, verify_chunk_integrity,
};
use super::codec::{
    RESUMABLE_QUEUE_EXT_KEY, TRANSFER_QUEUE_SCHEMA_VERSION, decode_queue_snapshot,
    encode_queue_snapshot,
};
use super::error::TransferError;
use super::queue::{
    MAX_QUEUE_TASKS, ResumableTransferQueue, TransferChunkProgress, TransferDirection,
    TransferPriority, TransferQueueTask, TransferTaskState, advance_chunk_progress,
    build_transfer_plan, cancel_task, enqueue_task, mark_chunk_verified, pause_task,
    record_task_failure, resume_task, select_next_runnable_task, summarize_queue,
    transition_task_state,
};
use super::retry::{RetryBackoffPolicy, schedule_retry_backoff};

fn make_queue() -> ResumableTransferQueue {
    ResumableTransferQueue {
        schema_version: TRANSFER_QUEUE_SCHEMA_VERSION,
        tasks: BTreeMap::new(),
        bandwidth: BandwidthBudget::new(1000, 2000, 1000),
    }
}

fn make_task(
    id: &str,
    idem: &str,
    priority: TransferPriority,
    chunk_sizes: &[u32],
    updated_ms: u64,
) -> TransferQueueTask {
    let mut chunks = BTreeMap::new();
    for (idx, &size) in chunk_sizes.iter().enumerate() {
        chunks.insert(
            idx as u32,
            TransferChunkProgress {
                chunk_index: idx as u32,
                bytes_total: size,
                bytes_transferred: 0,
                verified: false,
                attempts: 0,
            },
        );
    }
    TransferQueueTask {
        task_id: id.to_string(),
        manifest_id: "manifest-001".to_string(),
        direction: TransferDirection::Upload,
        priority,
        state: TransferTaskState::Pending,
        idempotency_key: idem.to_string(),
        retry_policy: RetryBackoffPolicy {
            base_delay_ms: 100,
            max_delay_ms: 500,
            max_attempts: 3,
            jitter_seed: 0,
        },
        next_retry_unix_ms: 0,
        chunks,
        last_error_code: None,
        updated_at_unix_ms: updated_ms,
    }
}

#[test]
fn crc32c_matches_standard_vector_and_streaming() {
    let data = b"123456789";
    assert_eq!(crc32c(data), 0xE306_9283);

    let mut hasher = ChunkCrc32c::new();
    hasher.update(&data[..3]);
    hasher.update(&data[3..7]);
    hasher.update(&data[7..]);
    assert_eq!(hasher.finalize(), 0xE306_9283);
}

#[test]
fn sha256_matches_nist_vectors_and_streaming() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let payload: Vec<u8> = (0u8..=200).collect();
    let expected = sha256_hex(&payload);
    for step in [1usize, 7, 16, 63, 64, 65] {
        let mut hasher = ChunkSha256::new();
        for piece in payload.chunks(step) {
            hasher.update(piece);
        }
        assert_eq!(hasher.finalize_hex(), expected);
    }
}

#[test]
fn verify_chunk_integrity_accepts_valid_and_rejects_tampering() {
    let data = b"unbound-daw-cloud-stem-chunk";
    let expected_crc = crc32c(data);
    let expected_hex = sha256_hex(data);
    assert!(verify_chunk_integrity(0, data, expected_crc, &expected_hex).is_ok());

    let err_crc = verify_chunk_integrity(0, data, expected_crc ^ 1, &expected_hex);
    assert!(matches!(
        err_crc,
        Err(TransferError::ChecksumMismatch { .. })
    ));

    let mut tampered = data.to_vec();
    tampered[0] ^= 0xFF;
    let err_digest = verify_chunk_integrity(2, &tampered, crc32c(&tampered), &expected_hex);
    assert!(matches!(
        err_digest,
        Err(TransferError::DigestMismatch { chunk_index: 2, .. })
    ));

    let err_hex = verify_chunk_integrity(0, data, expected_crc, "INVALID");
    assert!(matches!(err_hex, Err(TransferError::InvalidDigestHex(_))));
    assert!(constant_time_eq_bytes(b"abcd", b"abcd"));
    assert!(!constant_time_eq_bytes(b"abcd", b"abce"));
    assert!(!constant_time_eq_bytes(b"abc", b"abcd"));
}

#[test]
fn retry_backoff_is_monotonic_bounded_and_terminates() {
    let policy = RetryBackoffPolicy {
        base_delay_ms: 100,
        max_delay_ms: 350,
        max_attempts: 4,
        jitter_seed: 0,
    };
    assert_eq!(schedule_retry_backoff(&policy, 0, 1000), Some(1100));
    assert_eq!(schedule_retry_backoff(&policy, 1, 1000), Some(1200));
    assert_eq!(schedule_retry_backoff(&policy, 2, 1000), Some(1350));
    assert_eq!(schedule_retry_backoff(&policy, 3, 1000), Some(1350));
    assert_eq!(schedule_retry_backoff(&policy, 4, 1000), None);
}

#[test]
fn retry_backoff_jitter_is_deterministic_and_capped() {
    let policy = RetryBackoffPolicy {
        base_delay_ms: 200,
        max_delay_ms: 1000,
        max_attempts: 5,
        jitter_seed: 42,
    };
    let a = schedule_retry_backoff(&policy, 2, 5000);
    let b = schedule_retry_backoff(&policy, 2, 5000);
    assert_eq!(a, b);
    assert!(match a {
        Some(ts) => (5800..=6000).contains(&ts),
        None => false,
    });
}

#[test]
fn bandwidth_token_bucket_refills_and_caps_at_burst() {
    let mut budget = BandwidthBudget::new(1000, 1500, 100);
    assert_eq!(refill_and_consume_tokens(&mut budget, 1200, 100), 1200);
    assert_eq!(budget.available_tokens, 300);

    assert_eq!(refill_and_consume_tokens(&mut budget, 500, 100), 300);
    assert_eq!(budget.available_tokens, 0);

    assert_eq!(refill_and_consume_tokens(&mut budget, 500, 600), 500);
    assert_eq!(budget.available_tokens, 0);

    assert_eq!(refill_and_consume_tokens(&mut budget, 400, 10_600), 400);
    assert_eq!(budget.available_tokens, 1100);

    assert_eq!(refill_and_consume_tokens(&mut budget, 100, 5000), 100);
    assert_eq!(budget.available_tokens, 1000);
    assert_eq!(budget.last_refill_unix_ms, 10_600);
}

#[test]
fn enqueue_rejects_duplicate_idempotency_key_and_empty_fields() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "idem-1", TransferPriority::Normal, &[100], 1)
        )
        .is_ok()
    );

    let dup_idem = enqueue_task(
        &mut queue,
        make_task("t2", "idem-1", TransferPriority::Normal, &[100], 2),
    );
    assert!(matches!(
        dup_idem,
        Err(TransferError::DuplicateIdempotencyKey(_))
    ));

    let dup_id = enqueue_task(
        &mut queue,
        make_task("t1", "idem-2", TransferPriority::Normal, &[100], 3),
    );
    assert!(matches!(dup_id, Err(TransferError::DuplicateTaskId(_))));

    let empty_id = enqueue_task(
        &mut queue,
        make_task("  ", "idem-3", TransferPriority::Normal, &[100], 4),
    );
    assert!(matches!(empty_id, Err(TransferError::InvalidField(_))));
}

#[test]
fn queue_capacity_limit_enforced_at_512() {
    let mut queue = make_queue();
    for i in 0..MAX_QUEUE_TASKS {
        let id = format!("task-{i}");
        let idem = format!("idem-{i}");
        let task = make_task(&id, &idem, TransferPriority::Background, &[64], i as u64);
        assert!(enqueue_task(&mut queue, task).is_ok());
    }
    let overflow = enqueue_task(
        &mut queue,
        make_task(
            "task-overflow",
            "idem-overflow",
            TransferPriority::Critical,
            &[64],
            999,
        ),
    );
    assert_eq!(overflow, Err(TransferError::QueueFull(MAX_QUEUE_TASKS)));
}

#[test]
fn chunk_resume_progress_and_verification_complete_task() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "idem-1", TransferPriority::High, &[100, 50], 10)
        )
        .is_ok()
    );

    assert_eq!(
        advance_chunk_progress(&mut queue, "t1", 0, 40, 11),
        Ok(false)
    );
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::InFlight);
    assert_eq!(
        advance_chunk_progress(&mut queue, "t1", 0, 999, 12),
        Ok(true)
    );
    assert_eq!(queue.tasks["t1"].chunks[&0].bytes_transferred, 100);

    assert!(mark_chunk_verified(&mut queue, "t1", 1, 13).is_err());

    assert_eq!(
        advance_chunk_progress(&mut queue, "t1", 1, 50, 14),
        Ok(true)
    );
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Verifying);

    assert_eq!(mark_chunk_verified(&mut queue, "t1", 0, 15), Ok(false));
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Verifying);
    assert_eq!(mark_chunk_verified(&mut queue, "t1", 1, 16), Ok(true));
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Completed);
}

#[test]
fn failure_schedules_retry_then_marks_failed_permanent() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "idem-1", TransferPriority::Normal, &[100], 0)
        )
        .is_ok()
    );
    assert!(transition_task_state(&mut queue, "t1", TransferTaskState::InFlight, 1).is_ok());

    assert_eq!(
        record_task_failure(&mut queue, "t1", Some(0), "NET_TIMEOUT".to_string(), 1000),
        Ok(TransferTaskState::RetryScheduled)
    );
    assert_eq!(queue.tasks["t1"].next_retry_unix_ms, 1100);
    assert!(select_next_runnable_task(&queue, 1099).is_none());
    assert_eq!(
        select_next_runnable_task(&queue, 1100),
        Some("t1".to_string())
    );
    assert!(transition_task_state(&mut queue, "t1", TransferTaskState::InFlight, 1100).is_ok());

    assert_eq!(
        record_task_failure(&mut queue, "t1", Some(0), "NET_TIMEOUT".to_string(), 1100),
        Ok(TransferTaskState::RetryScheduled)
    );
    assert_eq!(queue.tasks["t1"].next_retry_unix_ms, 1300);
    assert!(transition_task_state(&mut queue, "t1", TransferTaskState::InFlight, 1300).is_ok());

    assert_eq!(
        record_task_failure(&mut queue, "t1", Some(0), "NET_TIMEOUT".to_string(), 1300),
        Ok(TransferTaskState::RetryScheduled)
    );
    assert_eq!(queue.tasks["t1"].next_retry_unix_ms, 1700);
    assert!(transition_task_state(&mut queue, "t1", TransferTaskState::InFlight, 1700).is_ok());

    assert_eq!(
        record_task_failure(&mut queue, "t1", Some(0), "NET_TIMEOUT".to_string(), 1700),
        Ok(TransferTaskState::FailedPermanent)
    );
}

#[test]
fn pause_resume_cancel_and_invalid_transitions() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "idem-1", TransferPriority::Normal, &[100], 0)
        )
        .is_ok()
    );

    assert!(pause_task(&mut queue, "t1", 10).is_ok());
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Paused);
    assert!(resume_task(&mut queue, "t1", 20).is_ok());
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Pending);
    assert!(cancel_task(&mut queue, "t1", 30).is_ok());
    assert_eq!(queue.tasks["t1"].state, TransferTaskState::Cancelled);

    let bad = transition_task_state(&mut queue, "t1", TransferTaskState::InFlight, 40);
    assert!(matches!(bad, Err(TransferError::InvalidTransition { .. })));
}

#[test]
fn priority_scheduler_selects_deterministically() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-bg", "i1", TransferPriority::Background, &[10], 1)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-norm", "i2", TransferPriority::Normal, &[10], 1)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-crit-b", "i3", TransferPriority::Critical, &[10], 2)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-crit-a", "i4", TransferPriority::Critical, &[10], 2)
        )
        .is_ok()
    );

    assert_eq!(
        select_next_runnable_task(&queue, 100),
        Some("t-crit-a".to_string())
    );
    assert!(cancel_task(&mut queue, "t-crit-a", 101).is_ok());
    assert_eq!(
        select_next_runnable_task(&queue, 101),
        Some("t-crit-b".to_string())
    );
    assert!(cancel_task(&mut queue, "t-crit-b", 102).is_ok());
    assert_eq!(
        select_next_runnable_task(&queue, 102),
        Some("t-norm".to_string())
    );
}

#[test]
fn snapshot_codec_round_trips_special_characters() {
    assert_eq!(RESUMABLE_QUEUE_EXT_KEY, "resumable_transfer_queue_v1");
    let mut queue = make_queue();
    let mut task = make_task(
        "task|a\\b",
        "idem\n1\r2",
        TransferPriority::High,
        &[256, 128],
        555,
    );
    task.last_error_code = Some("ERR|网络中断\\超时".to_string());
    task.direction = TransferDirection::Download;
    assert!(enqueue_task(&mut queue, task).is_ok());
    assert_eq!(
        advance_chunk_progress(&mut queue, "task|a\\b", 0, 256, 556),
        Ok(true)
    );
    assert_eq!(
        mark_chunk_verified(&mut queue, "task|a\\b", 0, 557),
        Ok(false)
    );

    let encoded = match encode_queue_snapshot(&queue) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let decoded = match decode_queue_snapshot(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(decoded, queue);
}

#[test]
fn snapshot_codec_rejects_tamper_truncation_and_trailing_data() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "idem-1", TransferPriority::Normal, &[100], 1)
        )
        .is_ok()
    );
    let encoded = match encode_queue_snapshot(&queue) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let tampered = encoded.replacen("100", "101", 1);
    assert_eq!(
        decode_queue_snapshot(&tampered),
        Err(TransferError::IntegrityCorrupted)
    );

    let truncated = &encoded[..encoded.len() / 2];
    assert!(matches!(
        decode_queue_snapshot(truncated),
        Err(TransferError::CodecError(_))
    ));

    let with_trailing = format!("{encoded}extra\n");
    assert!(matches!(
        decode_queue_snapshot(&with_trailing),
        Err(TransferError::IntegrityCorrupted | TransferError::CodecError(_))
    ));
}

#[test]
fn summarize_queue_counts_states_and_bytes_accurately() {
    let mut queue = make_queue();
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t1", "i1", TransferPriority::Normal, &[100, 50], 1)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t2", "i2", TransferPriority::High, &[200], 2)
        )
        .is_ok()
    );
    assert_eq!(
        advance_chunk_progress(&mut queue, "t1", 0, 100, 3),
        Ok(true)
    );
    assert_eq!(mark_chunk_verified(&mut queue, "t1", 0, 4), Ok(false));
    assert_eq!(
        advance_chunk_progress(&mut queue, "t2", 0, 200, 5),
        Ok(true)
    );
    assert_eq!(mark_chunk_verified(&mut queue, "t2", 0, 6), Ok(true));

    let summary = summarize_queue(&queue);
    assert_eq!(summary.total_tasks, 2);
    assert_eq!(summary.in_flight_tasks, 1);
    assert_eq!(summary.completed_tasks, 1);
    assert_eq!(summary.total_chunks, 3);
    assert_eq!(summary.verified_chunks, 2);
    assert_eq!(summary.total_bytes, 350);
    assert_eq!(summary.transferred_bytes, 300);
}

#[test]
fn build_transfer_plan_splits_exact_uneven_and_zero_payloads() {
    assert_eq!(build_transfer_plan(0, 64), Ok(Vec::new()));
    assert_eq!(
        build_transfer_plan(100, 0),
        Err(TransferError::InvalidChunkSize(0))
    );

    let plan = match build_transfer_plan(250, 100) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.len(), 3);
    assert_eq!(plan[0].byte_offset, 0);
    assert_eq!(plan[0].bytes_total, 100);
    assert_eq!(plan[1].byte_offset, 100);
    assert_eq!(plan[1].bytes_total, 100);
    assert_eq!(plan[2].byte_offset, 200);
    assert_eq!(plan[2].bytes_total, 50);
}

#[test]
fn error_display_messages_are_chinese_and_non_empty() {
    let errors = [
        TransferError::QueueFull(512),
        TransferError::TaskNotFound("t1".to_string()),
        TransferError::DuplicateIdempotencyKey("k1".to_string()),
        TransferError::InvalidTransition {
            from: TransferTaskState::Completed,
            to: TransferTaskState::Pending,
        },
        TransferError::IntegrityCorrupted,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
