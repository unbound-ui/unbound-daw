use std::collections::BTreeMap;

use crate::bandwidth::BandwidthBudget;
use crate::checksum::{constant_time_eq_bytes, sha256_hex};
use crate::error::TransferError;
use crate::queue::{
    MAX_CHUNKS_PER_TASK, MAX_QUEUE_TASKS, ResumableTransferQueue, TransferChunkProgress,
    TransferDirection, TransferPriority, TransferQueueTask, TransferTaskState,
};
use crate::retry::RetryBackoffPolicy;

pub const RESUMABLE_QUEUE_EXT_KEY: &str = "resumable_transfer_queue_v1";
pub const SNAPSHOT_MAGIC: &str = "URTQ1";
pub const TRANSFER_QUEUE_SCHEMA_VERSION: u32 = 1;

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(raw: &str) -> Result<String, TransferError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    return Err(TransferError::CodecError(format!(
                        "非法转义序列：\\{other}"
                    )));
                }
                None => {
                    return Err(TransferError::CodecError(
                        "字段末尾存在孤立反斜杠".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_u64(raw: &str, name: &str) -> Result<u64, TransferError> {
    raw.parse::<u64>()
        .map_err(|_| TransferError::CodecError(format!("无效整数 {name}：{raw}")))
}

fn parse_u32(raw: &str, name: &str) -> Result<u32, TransferError> {
    raw.parse::<u32>()
        .map_err(|_| TransferError::CodecError(format!("无效整数 {name}：{raw}")))
}

fn parse_u8(raw: &str, name: &str) -> Result<u8, TransferError> {
    raw.parse::<u8>()
        .map_err(|_| TransferError::CodecError(format!("无效整数 {name}：{raw}")))
}

fn parse_bool(raw: &str, name: &str) -> Result<bool, TransferError> {
    match raw {
        "1" => Ok(true),
        "0" => Ok(false),
        other => Err(TransferError::CodecError(format!(
            "无效布尔值 {name}：{other}"
        ))),
    }
}

pub fn encode_queue_snapshot(queue: &ResumableTransferQueue) -> Result<String, TransferError> {
    if queue.tasks.len() > MAX_QUEUE_TASKS {
        return Err(TransferError::QueueFull(MAX_QUEUE_TASKS));
    }
    let mut payload = String::new();
    payload.push_str(&format!(
        "H|{SNAPSHOT_MAGIC}|{}|{}|{}|{}|{}|{}\n",
        queue.schema_version,
        queue.bandwidth.max_bytes_per_sec,
        queue.bandwidth.burst_bytes,
        queue.bandwidth.available_tokens,
        queue.bandwidth.last_refill_unix_ms,
        queue.tasks.len()
    ));
    for task in queue.tasks.values() {
        if task.chunks.len() > MAX_CHUNKS_PER_TASK {
            return Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK));
        }
        let err_flag = if task.last_error_code.is_some() {
            "1"
        } else {
            "0"
        };
        let err_val = task.last_error_code.as_deref().unwrap_or("");
        payload.push_str(&format!(
            "T|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            escape_field(&task.task_id),
            escape_field(&task.manifest_id),
            task.direction.code(),
            task.priority.code(),
            task.state.code(),
            escape_field(&task.idempotency_key),
            task.retry_policy.base_delay_ms,
            task.retry_policy.max_delay_ms,
            task.retry_policy.max_attempts,
            task.retry_policy.jitter_seed,
            task.next_retry_unix_ms,
            err_flag,
            escape_field(err_val),
            task.updated_at_unix_ms,
            task.chunks.len()
        ));
        for chunk in task.chunks.values() {
            payload.push_str(&format!(
                "C|{}|{}|{}|{}|{}\n",
                chunk.chunk_index,
                chunk.bytes_total,
                chunk.bytes_transferred,
                if chunk.verified { "1" } else { "0" },
                chunk.attempts
            ));
        }
    }
    let digest = sha256_hex(payload.as_bytes());
    payload.push_str(&format!("S|{digest}\n"));
    Ok(payload)
}

pub fn decode_queue_snapshot(raw: &str) -> Result<ResumableTransferQueue, TransferError> {
    if raw.is_empty() {
        return Err(TransferError::CodecError("快照内容为空".to_string()));
    }
    let marker = "\nS|";
    let pos = raw
        .rfind(marker)
        .ok_or_else(|| TransferError::CodecError("缺少快照完整性摘要尾".to_string()))?;
    let body = &raw[..pos + 1];
    let trailer_rest = &raw[pos + marker.len()..];
    let expected_digest = trailer_rest
        .strip_suffix('\n')
        .ok_or_else(|| TransferError::CodecError("快照摘要尾格式非法".to_string()))?;
    let actual_digest = sha256_hex(body.as_bytes());
    if !constant_time_eq_bytes(actual_digest.as_bytes(), expected_digest.as_bytes()) {
        return Err(TransferError::IntegrityCorrupted);
    }

    let mut lines = body.lines();
    let header_line = lines
        .next()
        .ok_or_else(|| TransferError::CodecError("缺少快照头行".to_string()))?;
    let h_parts: Vec<&str> = header_line.split('|').collect();
    if h_parts.len() != 8 || h_parts[0] != "H" {
        return Err(TransferError::CodecError("快照头字段数量错误".to_string()));
    }
    if h_parts[1] != SNAPSHOT_MAGIC {
        return Err(TransferError::CodecError(format!(
            "未知快照魔数：{}",
            h_parts[1]
        )));
    }
    let schema_version = parse_u32(h_parts[2], "schema_version")?;
    if schema_version != TRANSFER_QUEUE_SCHEMA_VERSION {
        return Err(TransferError::CodecError(format!(
            "不支持的快照版本：{schema_version}"
        )));
    }
    let max_bytes_per_sec = parse_u64(h_parts[3], "max_bytes_per_sec")?;
    let burst_bytes = parse_u64(h_parts[4], "burst_bytes")?;
    let available_tokens = parse_u64(h_parts[5], "available_tokens")?;
    let last_refill_unix_ms = parse_u64(h_parts[6], "last_refill_unix_ms")?;
    let expected_tasks = parse_u32(h_parts[7], "task_count")? as usize;
    if expected_tasks > MAX_QUEUE_TASKS {
        return Err(TransferError::QueueFull(MAX_QUEUE_TASKS));
    }

    let mut tasks = BTreeMap::new();
    for _ in 0..expected_tasks {
        let task_line = lines
            .next()
            .ok_or_else(|| TransferError::CodecError("任务记录意外截断".to_string()))?;
        let t_parts: Vec<&str> = task_line.split('|').collect();
        if t_parts.len() != 16 || t_parts[0] != "T" {
            return Err(TransferError::CodecError(
                "任务记录字段数量错误".to_string(),
            ));
        }
        let task_id = unescape_field(t_parts[1])?;
        let manifest_id = unescape_field(t_parts[2])?;
        let direction = TransferDirection::from_code(t_parts[3])?;
        let priority = TransferPriority::from_code(t_parts[4])?;
        let state = TransferTaskState::from_code(t_parts[5])?;
        let idempotency_key = unescape_field(t_parts[6])?;
        let base_delay_ms = parse_u64(t_parts[7], "base_delay_ms")?;
        let max_delay_ms = parse_u64(t_parts[8], "max_delay_ms")?;
        let max_attempts = parse_u8(t_parts[9], "max_attempts")?;
        let jitter_seed = parse_u64(t_parts[10], "jitter_seed")?;
        let next_retry_unix_ms = parse_u64(t_parts[11], "next_retry_unix_ms")?;
        let has_err = parse_bool(t_parts[12], "has_error")?;
        let err_text = unescape_field(t_parts[13])?;
        let last_error_code = if has_err { Some(err_text) } else { None };
        let updated_at_unix_ms = parse_u64(t_parts[14], "updated_at_unix_ms")?;
        let chunk_count = parse_u32(t_parts[15], "chunk_count")? as usize;
        if chunk_count > MAX_CHUNKS_PER_TASK {
            return Err(TransferError::ChunkLimitExceeded(MAX_CHUNKS_PER_TASK));
        }

        let mut chunks = BTreeMap::new();
        for _ in 0..chunk_count {
            let chunk_line = lines
                .next()
                .ok_or_else(|| TransferError::CodecError("分片记录意外截断".to_string()))?;
            let c_parts: Vec<&str> = chunk_line.split('|').collect();
            if c_parts.len() != 6 || c_parts[0] != "C" {
                return Err(TransferError::CodecError(
                    "分片记录字段数量错误".to_string(),
                ));
            }
            let chunk_index = parse_u32(c_parts[1], "chunk_index")?;
            let bytes_total = parse_u32(c_parts[2], "bytes_total")?;
            let bytes_transferred = parse_u32(c_parts[3], "bytes_transferred")?;
            let verified = parse_bool(c_parts[4], "verified")?;
            let attempts = parse_u8(c_parts[5], "attempts")?;
            if chunks.contains_key(&chunk_index) {
                return Err(TransferError::CodecError(format!(
                    "分片索引重复：{chunk_index}"
                )));
            }
            chunks.insert(
                chunk_index,
                TransferChunkProgress {
                    chunk_index,
                    bytes_total,
                    bytes_transferred,
                    verified,
                    attempts,
                },
            );
        }

        if tasks.contains_key(&task_id) {
            return Err(TransferError::DuplicateTaskId(task_id));
        }
        tasks.insert(
            task_id.clone(),
            TransferQueueTask {
                task_id,
                manifest_id,
                direction,
                priority,
                state,
                idempotency_key,
                retry_policy: RetryBackoffPolicy {
                    base_delay_ms,
                    max_delay_ms,
                    max_attempts,
                    jitter_seed,
                },
                next_retry_unix_ms,
                chunks,
                last_error_code,
                updated_at_unix_ms,
            },
        );
    }

    if lines.next().is_some() {
        return Err(TransferError::CodecError(
            "快照存在多余尾随数据".to_string(),
        ));
    }

    Ok(ResumableTransferQueue {
        schema_version,
        tasks,
        bandwidth: BandwidthBudget {
            max_bytes_per_sec,
            burst_bytes,
            available_tokens,
            last_refill_unix_ms,
        },
    })
}
