#[path = "../src/resumable_chunk_transfer/bandwidth.rs"]
mod bandwidth;
#[path = "../src/resumable_chunk_transfer/checksum.rs"]
mod checksum;
#[path = "../src/resumable_chunk_transfer/codec.rs"]
mod codec;
#[path = "../src/resumable_chunk_transfer/error.rs"]
mod error;
#[path = "../src/resumable_chunk_transfer/queue.rs"]
mod queue;
#[path = "../src/resumable_chunk_transfer/retry.rs"]
mod retry;

use std::collections::BTreeMap;

use bandwidth::{BandwidthBudget, refill_and_consume_tokens};
use checksum::{
    ChunkCrc32c, ChunkSha256, SHA256_HEX_LEN, constant_time_eq_bytes, crc32c, hex_encode_lower,
    sha256_digest, sha256_hex, validate_sha256_hex, verify_chunk_integrity,
};
use codec::{
    RESUMABLE_QUEUE_EXT_KEY, SNAPSHOT_MAGIC, TRANSFER_QUEUE_SCHEMA_VERSION, decode_queue_snapshot,
    encode_queue_snapshot,
};
use error::TransferError;
use queue::{
    MAX_CHUNKS_PER_TASK, MAX_QUEUE_TASKS, ResumableTransferQueue, TransferChunkProgress,
    TransferDirection, TransferPriority, TransferQueueTask, TransferTaskState,
    advance_chunk_progress, build_transfer_plan, cancel_task, enqueue_task, mark_chunk_verified,
    pause_task, record_task_failure, resume_task, select_next_runnable_task, summarize_queue,
    transition_task_state,
};
use retry::{RetryBackoffPolicy, schedule_retry_backoff};

fn make_queue(max_bps: u64, burst: u64, now_ms: u64) -> ResumableTransferQueue {
    ResumableTransferQueue {
        schema_version: TRANSFER_QUEUE_SCHEMA_VERSION,
        tasks: BTreeMap::new(),
        bandwidth: BandwidthBudget::new(max_bps, burst, now_ms),
    }
}

fn make_task(
    task_id: &str,
    idem_key: &str,
    priority: TransferPriority,
    chunk_sizes: &[u32],
    updated_ms: u64,
    max_attempts: u8,
) -> TransferQueueTask {
    let mut chunks = BTreeMap::new();
    for (idx, &bytes_total) in chunk_sizes.iter().enumerate() {
        chunks.insert(
            idx as u32,
            TransferChunkProgress {
                chunk_index: idx as u32,
                bytes_total,
                bytes_transferred: 0,
                verified: false,
                attempts: 0,
            },
        );
    }
    TransferQueueTask {
        task_id: task_id.to_string(),
        manifest_id: "manifest-cloudstem-w2".to_string(),
        direction: TransferDirection::Upload,
        priority,
        state: TransferTaskState::Pending,
        idempotency_key: idem_key.to_string(),
        retry_policy: RetryBackoffPolicy {
            base_delay_ms: 100,
            max_delay_ms: 800,
            max_attempts,
            jitter_seed: 0,
        },
        next_retry_unix_ms: 0,
        chunks,
        last_error_code: None,
        updated_at_unix_ms: updated_ms,
    }
}

fn sign_raw_body(body: &str) -> String {
    let digest = sha256_hex(body.as_bytes());
    format!("{body}S|{digest}\n")
}

#[test]
fn resumable_plan_handles_zero_single_byte_exact_and_max_chunks() {
    assert_eq!(build_transfer_plan(0, 1), Ok(Vec::new()));
    assert_eq!(
        build_transfer_plan(10, 0),
        Err(TransferError::InvalidChunkSize(0))
    );

    let single = build_transfer_plan(1, 1);
    assert!(
        matches!(single, Ok(ref v) if v.len() == 1 && v[0].byte_offset == 0 && v[0].bytes_total == 1)
    );

    let wide = build_transfer_plan(5, u32::MAX);
    assert!(matches!(wide, Ok(ref v) if v.len() == 1 && v[0].bytes_total == 5));

    let max_total = u64::from(MAX_CHUNKS_PER_TASK as u32) * 1024;
    let max_plan = build_transfer_plan(max_total, 1024);
    assert!(match max_plan {
        Ok(ref items) => {
            items.len() == MAX_CHUNKS_PER_TASK
                && items[MAX_CHUNKS_PER_TASK - 1].byte_offset == max_total - 1024
                && items[MAX_CHUNKS_PER_TASK - 1].bytes_total == 1024
        }
        Err(_) => false,
    });

    assert_eq!(
        build_transfer_plan(max_total + 1, 1024),
        Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK))
    );
    assert_eq!(
        build_transfer_plan(u64::MAX, 1),
        Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK))
    );
}

#[test]
fn chunk_limit_enforced_on_enqueue_and_codec_round_trip() {
    let mut queue = make_queue(4096, 8192, 100);
    let mut chunks = BTreeMap::new();
    for idx in 0..MAX_CHUNKS_PER_TASK {
        chunks.insert(
            idx as u32,
            TransferChunkProgress {
                chunk_index: idx as u32,
                bytes_total: 16,
                bytes_transferred: 0,
                verified: false,
                attempts: 0,
            },
        );
    }
    let mut max_task = make_task(
        "max-chunks",
        "idem-max",
        TransferPriority::Normal,
        &[],
        10,
        2,
    );
    max_task.chunks = chunks.clone();
    assert!(enqueue_task(&mut queue, max_task).is_ok());

    let encoded = encode_queue_snapshot(&queue);
    assert!(encoded.is_ok());
    if let Ok(raw) = encoded {
        let decoded = decode_queue_snapshot(&raw);
        assert_eq!(decoded, Ok(queue.clone()));
    }

    chunks.insert(
        MAX_CHUNKS_PER_TASK as u32,
        TransferChunkProgress {
            chunk_index: MAX_CHUNKS_PER_TASK as u32,
            bytes_total: 16,
            bytes_transferred: 0,
            verified: false,
            attempts: 0,
        },
    );
    let mut over_task = make_task(
        "over-chunks",
        "idem-over",
        TransferPriority::Normal,
        &[],
        11,
        2,
    );
    over_task.chunks = chunks;
    assert_eq!(
        enqueue_task(&mut queue, over_task),
        Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK))
    );
}

#[test]
fn resumable_upload_survives_pause_snapshot_restore_and_retry() {
    assert_eq!(RESUMABLE_QUEUE_EXT_KEY, "resumable_transfer_queue_v1");
    assert_eq!(SNAPSHOT_MAGIC, "URTQ1");

    let mut queue = make_queue(1000, 2000, 1000);
    let task = make_task(
        "stem-upload-1",
        "idem-stem-1",
        TransferPriority::High,
        &[128, 128, 64],
        1000,
        3,
    );
    assert!(enqueue_task(&mut queue, task).is_ok());
    assert_eq!(
        advance_chunk_progress(&mut queue, "stem-upload-1", 0, 50, 1010),
        Ok(false)
    );
    assert!(pause_task(&mut queue, "stem-upload-1", 1020).is_ok());

    let raw = match encode_queue_snapshot(&queue) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut restored = match decode_queue_snapshot(&raw) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(restored, queue);

    assert!(resume_task(&mut restored, "stem-upload-1", 1030).is_ok());
    assert_eq!(
        advance_chunk_progress(&mut restored, "stem-upload-1", 0, 78, 1040),
        Ok(true)
    );
    assert_eq!(
        mark_chunk_verified(&mut restored, "stem-upload-1", 0, 1041),
        Ok(false)
    );
    assert_eq!(
        advance_chunk_progress(&mut restored, "stem-upload-1", 1, 128, 1050),
        Ok(true)
    );
    assert_eq!(
        mark_chunk_verified(&mut restored, "stem-upload-1", 1, 1051),
        Ok(false)
    );

    assert_eq!(
        record_task_failure(
            &mut restored,
            "stem-upload-1",
            Some(2),
            "TRANSIENT_EOF".to_string(),
            2000,
        ),
        Ok(TransferTaskState::RetryScheduled)
    );
    assert_eq!(select_next_runnable_task(&restored, 2099), None);
    assert_eq!(
        select_next_runnable_task(&restored, 2100),
        Some("stem-upload-1".to_string())
    );

    assert_eq!(
        advance_chunk_progress(&mut restored, "stem-upload-1", 2, 64, 2110),
        Ok(true)
    );
    assert_eq!(
        restored.tasks["stem-upload-1"].state,
        TransferTaskState::Verifying
    );
    assert_eq!(
        mark_chunk_verified(&mut restored, "stem-upload-1", 2, 2120),
        Ok(true)
    );
    assert_eq!(
        restored.tasks["stem-upload-1"].state,
        TransferTaskState::Completed
    );
    assert_eq!(restored.tasks["stem-upload-1"].last_error_code, None);

    let summary = summarize_queue(&restored);
    assert_eq!(summary.completed_tasks, 1);
    assert_eq!(summary.verified_chunks, 3);
    assert_eq!(summary.total_bytes, 320);
    assert_eq!(summary.transferred_bytes, 320);
}

#[test]
fn resumable_progress_clamps_overflow_and_rejects_premature_verify() {
    let mut queue = make_queue(100, 100, 0);
    let task = make_task(
        "t-clamp",
        "idem-clamp",
        TransferPriority::Normal,
        &[0, 64],
        1,
        2,
    );
    assert!(enqueue_task(&mut queue, task).is_ok());

    assert_eq!(
        advance_chunk_progress(&mut queue, "t-clamp", 0, 0, 2),
        Ok(true)
    );
    assert_eq!(mark_chunk_verified(&mut queue, "t-clamp", 0, 3), Ok(false));

    assert!(matches!(
        mark_chunk_verified(&mut queue, "t-clamp", 1, 4),
        Err(TransferError::InvalidField(_))
    ));
    assert_eq!(
        advance_chunk_progress(&mut queue, "t-clamp", 1, u32::MAX, 5),
        Ok(true)
    );
    assert_eq!(queue.tasks["t-clamp"].chunks[&1].bytes_transferred, 64);
    assert_eq!(
        advance_chunk_progress(&mut queue, "t-clamp", 1, 999, 6),
        Ok(true)
    );
    assert_eq!(queue.tasks["t-clamp"].chunks[&1].bytes_transferred, 64);

    assert_eq!(
        advance_chunk_progress(&mut queue, "missing-task", 0, 1, 7),
        Err(TransferError::TaskNotFound("missing-task".to_string()))
    );
    assert_eq!(
        advance_chunk_progress(&mut queue, "t-clamp", 99, 1, 7),
        Err(TransferError::ChunkNotFound(99))
    );
    assert_eq!(
        mark_chunk_verified(&mut queue, "missing-task", 0, 7),
        Err(TransferError::TaskNotFound("missing-task".to_string()))
    );
    assert_eq!(
        mark_chunk_verified(&mut queue, "t-clamp", 99, 7),
        Err(TransferError::ChunkNotFound(99))
    );
}

#[test]
fn sha256_block_padding_boundaries_and_nist_two_block_vector() {
    let nist_two_block = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        sha256_hex(nist_two_block),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    assert_eq!(
        hex_encode_lower(&sha256_digest(nist_two_block)).len(),
        SHA256_HEX_LEN
    );

    for len in [0usize, 1, 55, 56, 63, 64, 65, 119, 120, 128] {
        let payload: Vec<u8> = (0..len).map(|i| ((i * 37) % 251) as u8).collect();
        let one_shot = sha256_hex(&payload);
        for step in [1usize, 7, 31] {
            let mut hasher = ChunkSha256::new();
            for slice in payload.chunks(step) {
                hasher.update(slice);
            }
            assert_eq!(hasher.finalize_hex(), one_shot);
        }
    }
}

#[test]
fn sha256_and_crc32c_detect_single_bit_flips_and_invalid_hex() {
    let data = b"cloudstem-w2-audio-frame-payload-0123456789";
    let base_crc = crc32c(data);
    let base_hex = sha256_hex(data);
    assert!(verify_chunk_integrity(4, data, base_crc, &base_hex).is_ok());

    let mut crc_stream = ChunkCrc32c::new();
    for b in data {
        crc_stream.update(&[*b]);
    }
    assert_eq!(crc_stream.finalize(), base_crc);

    for flip_pos in [0usize, data.len() / 2, data.len() - 1] {
        let mut tampered = data.to_vec();
        tampered[flip_pos] ^= 0x01;
        assert!(matches!(
            verify_chunk_integrity(4, &tampered, base_crc, &base_hex),
            Err(TransferError::ChecksumMismatch { chunk_index: 4, .. })
        ));
        let tampered_crc = crc32c(&tampered);
        assert!(matches!(
            verify_chunk_integrity(4, &tampered, tampered_crc, &base_hex),
            Err(TransferError::DigestMismatch { chunk_index: 4, .. })
        ));
    }

    let upper_hex = base_hex.to_ascii_uppercase();
    let short_hex = &base_hex[..SHA256_HEX_LEN - 1];
    let long_hex = format!("{base_hex}0");
    let non_hex = format!("g{}", &base_hex[1..]);
    for bad in [
        "",
        upper_hex.as_str(),
        short_hex,
        long_hex.as_str(),
        non_hex.as_str(),
    ] {
        assert!(matches!(
            validate_sha256_hex(bad),
            Err(TransferError::InvalidDigestHex(_))
        ));
    }

    assert!(constant_time_eq_bytes(b"", b""));
    assert!(constant_time_eq_bytes(b"xyz", b"xyz"));
    assert!(!constant_time_eq_bytes(b"xyz", b"xy{"));
    assert!(!constant_time_eq_bytes(b"xy", b"xyz"));
}

#[test]
fn snapshot_codec_blocks_tampering_truncation_and_forged_headers() {
    let empty_queue = make_queue(500, 1000, 42);
    let empty_raw = match encode_queue_snapshot(&empty_queue) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(decode_queue_snapshot(&empty_raw), Ok(empty_queue));
    assert!(matches!(
        decode_queue_snapshot(""),
        Err(TransferError::CodecError(_))
    ));
    assert!(matches!(
        decode_queue_snapshot("H|URTQ1|1|500|1000|1000|42|0\n"),
        Err(TransferError::CodecError(_))
    ));

    let bad_magic = sign_raw_body("H|URTQ2|1|500|1000|1000|42|0\n");
    assert!(matches!(
        decode_queue_snapshot(&bad_magic),
        Err(TransferError::CodecError(_))
    ));

    let bad_ver = sign_raw_body("H|URTQ1|2|500|1000|1000|42|0\n");
    assert!(matches!(
        decode_queue_snapshot(&bad_ver),
        Err(TransferError::CodecError(_))
    ));

    let trailing_line = sign_raw_body("H|URTQ1|1|500|1000|1000|42|0\nZ|extra\n");
    assert!(matches!(
        decode_queue_snapshot(&trailing_line),
        Err(TransferError::CodecError(_))
    ));

    let bad_escape = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|a\\xb|m|upload|normal|pending|k|100|200|3|0|0|0||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&bad_escape),
        Err(TransferError::CodecError(_))
    ));

    let lone_slash = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|abc\\|m|upload|normal|pending|k|100|200|3|0|0|0||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&lone_slash),
        Err(TransferError::CodecError(_))
    ));

    let dup_task = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|2\nT|dup|m|upload|normal|pending|k1|100|200|3|0|0|0||1|0\nT|dup|m|upload|normal|pending|k2|100|200|3|0|0|0||1|0\n",
    );
    assert_eq!(
        decode_queue_snapshot(&dup_task),
        Err(TransferError::DuplicateTaskId("dup".to_string()))
    );

    let dup_chunk = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|t1|m|upload|normal|pending|k1|100|200|3|0|0|0||1|2\nC|0|10|0|0|0\nC|0|10|0|0|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&dup_chunk),
        Err(TransferError::CodecError(_))
    ));

    let bad_bool = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|t1|m|upload|normal|pending|k1|100|200|3|0|0|2||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&bad_bool),
        Err(TransferError::CodecError(_))
    ));

    let bad_dir = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|t1|m|sideways|normal|pending|k1|100|200|3|0|0|0||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&bad_dir),
        Err(TransferError::CodecError(_))
    ));

    let bad_prio = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|t1|m|upload|urgent|pending|k1|100|200|3|0|0|0||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&bad_prio),
        Err(TransferError::CodecError(_))
    ));

    let bad_state = sign_raw_body(
        "H|URTQ1|1|500|1000|1000|42|1\nT|t1|m|upload|normal|lost|k1|100|200|3|0|0|0||1|0\n",
    );
    assert!(matches!(
        decode_queue_snapshot(&bad_state),
        Err(TransferError::CodecError(_))
    ));

    let mut queue = make_queue(500, 1000, 42);
    let mut special = make_task(
        "id|1\\2\n3\r4",
        "idem|k\\v",
        TransferPriority::Critical,
        &[32],
        42,
        2,
    );
    special.direction = TransferDirection::Download;
    special.last_error_code = Some("ERR|中文\\中断\n行".to_string());
    assert!(enqueue_task(&mut queue, special).is_ok());

    let encoded = match encode_queue_snapshot(&queue) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(decode_queue_snapshot(&encoded), Ok(queue));

    let mut flipped_body = encoded.clone().into_bytes();
    flipped_body[2] ^= 0x01;
    let flipped_str = String::from_utf8_lossy(&flipped_body);
    assert_eq!(
        decode_queue_snapshot(&flipped_str),
        Err(TransferError::IntegrityCorrupted)
    );

    let mut flipped_digest = encoded.into_bytes();
    let tail_idx = flipped_digest.len() - 2;
    flipped_digest[tail_idx] = if flipped_digest[tail_idx] == b'0' {
        b'1'
    } else {
        b'0'
    };
    let flipped_digest_str = String::from_utf8_lossy(&flipped_digest);
    assert_eq!(
        decode_queue_snapshot(&flipped_digest_str),
        Err(TransferError::IntegrityCorrupted)
    );
}

#[test]
fn retry_backoff_extreme_attempts_and_saturation_boundaries() {
    let zero_attempts = RetryBackoffPolicy {
        base_delay_ms: 100,
        max_delay_ms: 1000,
        max_attempts: 0,
        jitter_seed: 7,
    };
    assert_eq!(schedule_retry_backoff(&zero_attempts, 0, 500), None);

    let inverted_cap = RetryBackoffPolicy {
        base_delay_ms: 500,
        max_delay_ms: 100,
        max_attempts: 3,
        jitter_seed: 123,
    };
    assert_eq!(schedule_retry_backoff(&inverted_cap, 0, 1000), Some(1500));
    assert_eq!(schedule_retry_backoff(&inverted_cap, 2, 1000), Some(1500));

    let saturating = RetryBackoffPolicy {
        base_delay_ms: u64::MAX / 2,
        max_delay_ms: u64::MAX,
        max_attempts: 100,
        jitter_seed: 99,
    };
    assert_eq!(
        schedule_retry_backoff(&saturating, 63, u64::MAX - 10),
        Some(u64::MAX)
    );
    assert_eq!(
        schedule_retry_backoff(&saturating, 99, u64::MAX),
        Some(u64::MAX)
    );
    assert_eq!(schedule_retry_backoff(&saturating, 100, u64::MAX), None);
}

#[test]
fn bandwidth_budget_extreme_zero_overflow_and_rollback() {
    let mut zero_rate = BandwidthBudget::new(0, 500, 100);
    assert_eq!(refill_and_consume_tokens(&mut zero_rate, 500, 100), 500);
    assert_eq!(refill_and_consume_tokens(&mut zero_rate, 100, 100_000), 0);

    let mut zero_burst = BandwidthBudget::new(1000, 0, 100);
    assert_eq!(refill_and_consume_tokens(&mut zero_burst, 100, 10_000), 0);

    let mut huge = BandwidthBudget::new(u64::MAX, 4096, 0);
    assert_eq!(refill_and_consume_tokens(&mut huge, 4096, 0), 4096);
    assert_eq!(refill_and_consume_tokens(&mut huge, 1024, u64::MAX), 1024);
    assert_eq!(huge.available_tokens, 3072);

    assert_eq!(refill_and_consume_tokens(&mut huge, 500, 1234), 500);
    assert_eq!(huge.available_tokens, 2572);
    assert_eq!(huge.last_refill_unix_ms, u64::MAX);
}

#[test]
fn state_machine_exhausts_terminal_states_and_validation_errors() {
    let all_states = [
        TransferTaskState::Pending,
        TransferTaskState::InFlight,
        TransferTaskState::Paused,
        TransferTaskState::RetryScheduled,
        TransferTaskState::Verifying,
        TransferTaskState::Completed,
        TransferTaskState::FailedPermanent,
        TransferTaskState::Cancelled,
    ];
    for terminal in [
        TransferTaskState::Completed,
        TransferTaskState::FailedPermanent,
        TransferTaskState::Cancelled,
    ] {
        for target in all_states {
            assert!(!terminal.can_transition_to(target));
        }
    }

    let mut queue = make_queue(100, 100, 0);
    let mut bad_manifest = make_task("tm", "im", TransferPriority::Normal, &[10], 0, 1);
    bad_manifest.manifest_id = "   ".to_string();
    assert!(matches!(
        enqueue_task(&mut queue, bad_manifest),
        Err(TransferError::InvalidField(_))
    ));

    let bad_idem = make_task("ti", "\t\n", TransferPriority::Normal, &[10], 0, 1);
    assert!(matches!(
        enqueue_task(&mut queue, bad_idem),
        Err(TransferError::InvalidField(_))
    ));

    let empty_chunks_task = make_task("te", "ie", TransferPriority::Normal, &[], 0, 0);
    assert!(enqueue_task(&mut queue, empty_chunks_task).is_ok());
    assert!(transition_task_state(&mut queue, "te", TransferTaskState::InFlight, 1).is_ok());
    assert_eq!(
        record_task_failure(&mut queue, "te", None, "FATAL".to_string(), 2),
        Ok(TransferTaskState::FailedPermanent)
    );

    let paused_task = make_task("tp", "ip", TransferPriority::Normal, &[10], 0, 2);
    assert!(enqueue_task(&mut queue, paused_task).is_ok());
    assert!(pause_task(&mut queue, "tp", 1).is_ok());
    assert!(matches!(
        record_task_failure(&mut queue, "tp", Some(0), "ERR".to_string(), 2),
        Err(TransferError::InvalidTransition {
            from: TransferTaskState::Paused,
            to: TransferTaskState::RetryScheduled,
        })
    ));
}

#[test]
fn scheduler_skips_paused_verifying_terminal_and_future_retries() {
    let mut queue = make_queue(100, 100, 0);
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-paused", "i1", TransferPriority::Critical, &[10], 1, 2)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-verify", "i2", TransferPriority::Critical, &[10], 1, 2)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-cancel", "i3", TransferPriority::Critical, &[10], 1, 2)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-retry", "i4", TransferPriority::High, &[10], 1, 2)
        )
        .is_ok()
    );
    assert!(
        enqueue_task(
            &mut queue,
            make_task("t-back", "i5", TransferPriority::Background, &[10], 1, 2)
        )
        .is_ok()
    );

    assert!(pause_task(&mut queue, "t-paused", 2).is_ok());
    assert_eq!(
        advance_chunk_progress(&mut queue, "t-verify", 0, 10, 2),
        Ok(true)
    );
    assert!(cancel_task(&mut queue, "t-cancel", 2).is_ok());
    assert!(transition_task_state(&mut queue, "t-retry", TransferTaskState::InFlight, 2).is_ok());
    assert_eq!(
        record_task_failure(&mut queue, "t-retry", Some(0), "RETRY".to_string(), 100),
        Ok(TransferTaskState::RetryScheduled)
    );

    assert_eq!(
        select_next_runnable_task(&queue, 199),
        Some("t-back".to_string())
    );
    assert_eq!(
        select_next_runnable_task(&queue, 200),
        Some("t-retry".to_string())
    );
}

#[test]
fn queue_capacity_512_round_trips_and_rejects_513th() {
    let mut queue = make_queue(10_000, 20_000, 500);
    for i in 0..MAX_QUEUE_TASKS {
        let id = format!("task-{i:03}");
        let idem = format!("idem-{i:03}");
        assert!(
            enqueue_task(
                &mut queue,
                make_task(&id, &idem, TransferPriority::Normal, &[32], i as u64, 1)
            )
            .is_ok()
        );
    }
    assert_eq!(
        enqueue_task(
            &mut queue,
            make_task(
                "task-512",
                "idem-512",
                TransferPriority::Critical,
                &[32],
                999,
                1
            ),
        ),
        Err(TransferError::QueueFull(MAX_QUEUE_TASKS))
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
    assert_eq!(summarize_queue(&decoded).total_tasks, MAX_QUEUE_TASKS);
}

#[test]
fn direction_and_priority_labels_are_non_empty_chinese() {
    for dir in [TransferDirection::Upload, TransferDirection::Download] {
        let label = dir.label_zh();
        assert!(!label.is_empty());
        assert!(
            label
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
    for prio in [
        TransferPriority::Critical,
        TransferPriority::High,
        TransferPriority::Normal,
        TransferPriority::Background,
    ] {
        let label = prio.label_zh();
        assert!(!label.is_empty());
        assert!(
            label
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
