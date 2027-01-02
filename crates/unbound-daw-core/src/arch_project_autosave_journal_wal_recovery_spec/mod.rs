#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FRAME_MAGIC: [u8; 4] = *b"UDAW";
const FORMAT_VERSION: u16 = 1;
const HEADER_SIZE: usize = 36;
const DEFAULT_MAX_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_CHECKPOINT_INTERVAL_FRAMES: usize = 64;
const DEFAULT_MAX_RETAINED_CHECKPOINTS: usize = 4;
const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;
const FLAG_NONE: u8 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalRecoveryError {
    InvalidConfig(String),
    InvalidMagic {
        offset: usize,
        found: [u8; 4],
    },
    UnsupportedVersion {
        offset: usize,
        version: u16,
    },
    HeaderCrcMismatch {
        offset: usize,
        expected: u32,
        actual: u32,
    },
    PayloadCrcMismatch {
        lsn: u64,
        offset: usize,
        expected: u32,
        actual: u32,
    },
    PayloadTooLarge {
        offset: usize,
        len: usize,
        limit: usize,
    },
    SequenceRegression {
        previous: u64,
        found: u64,
    },
    TxNotActive {
        tx_id: u64,
        lsn: u64,
    },
    DuplicateTxBegin {
        tx_id: u64,
        lsn: u64,
    },
    TruncatedFrame {
        offset: usize,
        expected_len: usize,
        available: usize,
    },
    NoValidRecoveryPoint,
    CheckpointIntegrityFailed {
        checkpoint_lsn: u64,
        reason: String,
    },
    InvalidOperation(String),
}

impl fmt::Display for WalRecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "预写日志配置无效：{msg}"),
            Self::InvalidMagic { offset, found } => {
                write!(f, "偏移量 {offset} 处帧魔数无效：{found:?}")
            }
            Self::UnsupportedVersion { offset, version } => {
                write!(f, "偏移量 {offset} 处帧版本不受支持：{version}")
            }
            Self::HeaderCrcMismatch {
                offset,
                expected,
                actual,
            } => write!(
                f,
                "偏移量 {offset} 处帧头校验和不一致：期望 {expected:#010x}，实际 {actual:#010x}"
            ),
            Self::PayloadCrcMismatch {
                lsn,
                offset,
                expected,
                actual,
            } => write!(
                f,
                "日志序号 {lsn}（偏移量 {offset}）处载荷校验和不一致：期望 {expected:#010x}，实际 {actual:#010x}"
            ),
            Self::PayloadTooLarge { offset, len, limit } => {
                write!(f, "偏移量 {offset} 处载荷长度 {len} 超过上限 {limit}")
            }
            Self::SequenceRegression { previous, found } => {
                write!(f, "日志序号发生回退：上一帧 {previous}，当前帧 {found}")
            }
            Self::TxNotActive { tx_id, lsn } => {
                write!(f, "日志序号 {lsn} 引用了未激活的事务 {tx_id}")
            }
            Self::DuplicateTxBegin { tx_id, lsn } => {
                write!(f, "日志序号 {lsn} 重复开启了事务 {tx_id}")
            }
            Self::TruncatedFrame {
                offset,
                expected_len,
                available,
            } => write!(
                f,
                "偏移量 {offset} 处日志帧不完整：需要 {expected_len} 字节，仅剩 {available} 字节"
            ),
            Self::NoValidRecoveryPoint => write!(f, "未找到可用的崩溃恢复点"),
            Self::CheckpointIntegrityFailed {
                checkpoint_lsn,
                reason,
            } => write!(f, "检查点 {checkpoint_lsn} 完整性核验失败：{reason}"),
            Self::InvalidOperation(msg) => write!(f, "预写日志操作无效：{msg}"),
        }
    }
}

impl std::error::Error for WalRecoveryError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecoveryConfig {
    pub max_payload_bytes: usize,
    pub strict_sequence: bool,
    pub allow_tail_partial_frame: bool,
    pub require_checkpoint_hash_match: bool,
    pub checkpoint_interval_frames: usize,
    pub max_retained_checkpoints: usize,
}

impl Default for WalRecoveryConfig {
    fn default() -> Self {
        Self {
            max_payload_bytes: DEFAULT_MAX_PAYLOAD_BYTES,
            strict_sequence: true,
            allow_tail_partial_frame: true,
            require_checkpoint_hash_match: true,
            checkpoint_interval_frames: DEFAULT_CHECKPOINT_INTERVAL_FRAMES,
            max_retained_checkpoints: DEFAULT_MAX_RETAINED_CHECKPOINTS,
        }
    }
}

impl WalRecoveryConfig {
    pub fn validate(&self) -> Result<(), WalRecoveryError> {
        if self.max_payload_bytes == 0 {
            return Err(WalRecoveryError::InvalidConfig(
                "最大载荷字节数必须大于 0".to_string(),
            ));
        }
        if self.checkpoint_interval_frames == 0 {
            return Err(WalRecoveryError::InvalidConfig(
                "检查点间隔帧数必须大于 0".to_string(),
            ));
        }
        if self.max_retained_checkpoints == 0 {
            return Err(WalRecoveryError::InvalidConfig(
                "检查点保留数量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPolicy {
    LatestConsistent,
    LatestCheckpointOnly,
    UpToLsn(u64),
    UpToTimestampMs(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WalFrameKind {
    TxBegin = 1,
    TxWrite = 2,
    TxCommit = 3,
    TxAbort = 4,
    Checkpoint = 5,
    SnapshotBarrier = 6,
}

impl WalFrameKind {
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::TxBegin),
            2 => Some(Self::TxWrite),
            3 => Some(Self::TxCommit),
            4 => Some(Self::TxAbort),
            5 => Some(Self::Checkpoint),
            6 => Some(Self::SnapshotBarrier),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub lsn: u64,
    pub tx_id: u64,
    pub kind: WalFrameKind,
    pub flags: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointMeta {
    pub checkpoint_lsn: u64,
    pub timestamp_ms: u64,
    pub entry_count: u64,
    pub state_digest: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanStopReason {
    CleanEof,
    PartialTailFrame {
        offset: usize,
        expected_len: usize,
        available: usize,
    },
    CorruptedTailFrame {
        offset: usize,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalScanReport {
    pub valid_frames: Vec<WalFrame>,
    pub valid_byte_end: usize,
    pub discarded_tail_bytes: usize,
    pub stop_reason: ScanStopReason,
    pub last_valid_lsn: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPoint {
    pub target_lsn: u64,
    pub checkpoint_lsn: Option<u64>,
    pub committed_tx_count: usize,
    pub rolled_back_tx_ids: BTreeSet<u64>,
    pub state_digest: u32,
    pub policy_used: RecoveryPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub state: BTreeMap<String, Vec<u8>>,
    pub recovery_point: RecoveryPoint,
    pub applied_ops: usize,
    pub committed_txs: BTreeSet<u64>,
    pub rolled_back_txs: BTreeSet<u64>,
    pub discarded_tail_bytes: usize,
    pub valid_byte_end: usize,
    pub stop_reason: ScanStopReason,
    pub integrity_verified: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncationPlan {
    pub truncate_before_lsn: u64,
    pub retained_checkpoint_lsn: u64,
    pub dropped_frame_count: usize,
    pub retained_frame_count: usize,
    pub dropped_bytes: usize,
    pub retained_bytes: usize,
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_IEEE_POLY;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    !crc32_update(0xFFFF_FFFF, bytes)
}

pub fn compute_state_digest(state: &BTreeMap<String, Vec<u8>>) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for (key, value) in state {
        let key_bytes = key.as_bytes();
        let key_len = (key_bytes.len() as u32).to_le_bytes();
        let val_len = (value.len() as u32).to_le_bytes();
        crc = crc32_update(crc, &key_len);
        crc = crc32_update(crc, key_bytes);
        crc = crc32_update(crc, &val_len);
        crc = crc32_update(crc, value);
    }
    !crc
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset + 8)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

pub fn encode_timestamp_payload(timestamp_ms: u64) -> Vec<u8> {
    timestamp_ms.to_le_bytes().to_vec()
}

pub fn decode_timestamp_payload(payload: &[u8]) -> Option<u64> {
    if payload.len() < 8 {
        return None;
    }
    read_u64_le(payload, 0)
}

pub fn encode_tx_write_payload(key: &str, value: &[u8]) -> Result<Vec<u8>, WalRecoveryError> {
    if key.is_empty() {
        return Err(WalRecoveryError::InvalidOperation(
            "事务写入键名不能为空".to_string(),
        ));
    }
    let key_bytes = key.as_bytes();
    let key_len = u32::try_from(key_bytes.len())
        .map_err(|_| WalRecoveryError::InvalidOperation("事务写入键名长度溢出".to_string()))?;
    let val_len = u32::try_from(value.len())
        .map_err(|_| WalRecoveryError::InvalidOperation("事务写入值长度溢出".to_string()))?;
    let mut out = Vec::with_capacity(8 + key_bytes.len() + value.len());
    out.extend_from_slice(&key_len.to_le_bytes());
    out.extend_from_slice(&val_len.to_le_bytes());
    out.extend_from_slice(key_bytes);
    out.extend_from_slice(value);
    Ok(out)
}

pub fn decode_tx_write_payload(payload: &[u8]) -> Result<(String, Vec<u8>), WalRecoveryError> {
    if payload.len() < 8 {
        return Err(WalRecoveryError::InvalidOperation(
            "事务写入载荷长度不足 8 字节".to_string(),
        ));
    }
    let key_len = read_u32_le(payload, 0)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取键名长度".to_string()))?
        as usize;
    let val_len = read_u32_le(payload, 4)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取值长度".to_string()))?
        as usize;
    let expected = 8_usize
        .checked_add(key_len)
        .and_then(|v| v.checked_add(val_len))
        .ok_or_else(|| WalRecoveryError::InvalidOperation("事务写入载荷长度溢出".to_string()))?;
    if payload.len() != expected {
        return Err(WalRecoveryError::InvalidOperation(format!(
            "事务写入载荷长度不匹配：期望 {expected} 字节，实际 {} 字节",
            payload.len()
        )));
    }
    let key_slice = payload
        .get(8..8 + key_len)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法切片读取键名".to_string()))?;
    let key = String::from_utf8(key_slice.to_vec()).map_err(|_| {
        WalRecoveryError::InvalidOperation("事务写入键名不是有效 UTF-8".to_string())
    })?;
    let val_slice = payload
        .get(8 + key_len..expected)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法切片读取值".to_string()))?;
    Ok((key, val_slice.to_vec()))
}

pub fn encode_checkpoint_payload(meta: &CheckpointMeta) -> Result<Vec<u8>, WalRecoveryError> {
    let mut out = Vec::with_capacity(28);
    out.extend_from_slice(&meta.checkpoint_lsn.to_le_bytes());
    out.extend_from_slice(&meta.timestamp_ms.to_le_bytes());
    out.extend_from_slice(&meta.entry_count.to_le_bytes());
    out.extend_from_slice(&meta.state_digest.to_le_bytes());
    Ok(out)
}

pub fn decode_checkpoint_payload(payload: &[u8]) -> Result<CheckpointMeta, WalRecoveryError> {
    if payload.len() != 28 {
        return Err(WalRecoveryError::InvalidOperation(format!(
            "检查点载荷长度无效：期望 28 字节，实际 {} 字节",
            payload.len()
        )));
    }
    let checkpoint_lsn = read_u64_le(payload, 0)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取检查点序号".to_string()))?;
    let timestamp_ms = read_u64_le(payload, 8)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取检查点时间戳".to_string()))?;
    let entry_count = read_u64_le(payload, 16)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取检查点条目数".to_string()))?;
    let state_digest = read_u32_le(payload, 24)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取检查点状态摘要".to_string()))?;
    Ok(CheckpointMeta {
        checkpoint_lsn,
        timestamp_ms,
        entry_count,
        state_digest,
    })
}

pub fn encode_frame(
    frame: &WalFrame,
    config: &WalRecoveryConfig,
) -> Result<Vec<u8>, WalRecoveryError> {
    config.validate()?;
    if frame.payload.len() > config.max_payload_bytes {
        return Err(WalRecoveryError::PayloadTooLarge {
            offset: 0,
            len: frame.payload.len(),
            limit: config.max_payload_bytes,
        });
    }
    let payload_len = u32::try_from(frame.payload.len()).map_err(|_| {
        WalRecoveryError::InvalidOperation("日志帧载荷长度超出 u32 上限".to_string())
    })?;
    let payload_crc = crc32_ieee(&frame.payload);

    let mut header_prefix = Vec::with_capacity(28);
    header_prefix.extend_from_slice(&FRAME_MAGIC);
    header_prefix.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    header_prefix.push(frame.kind as u8);
    header_prefix.push(frame.flags);
    header_prefix.extend_from_slice(&frame.lsn.to_le_bytes());
    header_prefix.extend_from_slice(&frame.tx_id.to_le_bytes());
    header_prefix.extend_from_slice(&payload_len.to_le_bytes());
    let header_crc = crc32_ieee(&header_prefix);

    let mut out = Vec::with_capacity(HEADER_SIZE + frame.payload.len());
    out.extend_from_slice(&header_prefix);
    out.extend_from_slice(&header_crc.to_le_bytes());
    out.extend_from_slice(&payload_crc.to_le_bytes());
    out.extend_from_slice(&frame.payload);
    Ok(out)
}

pub fn decode_frame(
    bytes: &[u8],
    offset: usize,
    config: &WalRecoveryConfig,
) -> Result<(WalFrame, usize), WalRecoveryError> {
    config.validate()?;
    let remaining = bytes.len().saturating_sub(offset);
    if remaining < HEADER_SIZE {
        return Err(WalRecoveryError::TruncatedFrame {
            offset,
            expected_len: HEADER_SIZE,
            available: remaining,
        });
    }
    let header = &bytes[offset..offset + HEADER_SIZE];
    let magic = [header[0], header[1], header[2], header[3]];
    if magic != FRAME_MAGIC {
        return Err(WalRecoveryError::InvalidMagic {
            offset,
            found: magic,
        });
    }
    let version = read_u16_le(header, 4)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取帧版本".to_string()))?;
    if version != FORMAT_VERSION {
        return Err(WalRecoveryError::UnsupportedVersion { offset, version });
    }
    let kind_byte = header[6];
    let kind = WalFrameKind::from_byte(kind_byte).ok_or_else(|| {
        WalRecoveryError::InvalidOperation(format!("偏移量 {offset} 处帧类型未知：{kind_byte}"))
    })?;
    let flags = header[7];
    let lsn = read_u64_le(header, 8)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取日志序号".to_string()))?;
    let tx_id = read_u64_le(header, 16)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取事务编号".to_string()))?;
    let payload_len = read_u32_le(header, 24)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取载荷长度".to_string()))?
        as usize;
    if payload_len > config.max_payload_bytes {
        return Err(WalRecoveryError::PayloadTooLarge {
            offset,
            len: payload_len,
            limit: config.max_payload_bytes,
        });
    }
    let expected_header_crc = read_u32_le(header, 28)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取帧头校验和".to_string()))?;
    let actual_header_crc = crc32_ieee(&header[..28]);
    if expected_header_crc != actual_header_crc {
        return Err(WalRecoveryError::HeaderCrcMismatch {
            offset,
            expected: expected_header_crc,
            actual: actual_header_crc,
        });
    }
    let expected_payload_crc = read_u32_le(header, 32)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("无法读取载荷校验和".to_string()))?;

    let frame_total_len = HEADER_SIZE
        .checked_add(payload_len)
        .ok_or_else(|| WalRecoveryError::InvalidOperation("帧总长度溢出".to_string()))?;
    if remaining < frame_total_len {
        return Err(WalRecoveryError::TruncatedFrame {
            offset,
            expected_len: frame_total_len,
            available: remaining,
        });
    }

    let payload_start = offset + HEADER_SIZE;
    let payload_end = payload_start + payload_len;
    let payload = &bytes[payload_start..payload_end];
    let actual_payload_crc = crc32_ieee(payload);
    if expected_payload_crc != actual_payload_crc {
        return Err(WalRecoveryError::PayloadCrcMismatch {
            lsn,
            offset,
            expected: expected_payload_crc,
            actual: actual_payload_crc,
        });
    }

    Ok((
        WalFrame {
            lsn,
            tx_id,
            kind,
            flags,
            payload: payload.to_vec(),
        },
        frame_total_len,
    ))
}

pub fn scan_wal_stream(
    stream: &[u8],
    config: &WalRecoveryConfig,
) -> Result<WalScanReport, WalRecoveryError> {
    config.validate()?;
    let mut valid_frames = Vec::new();
    let mut offset = 0_usize;
    let mut last_valid_lsn: Option<u64> = None;

    while offset < stream.len() {
        match decode_frame(stream, offset, config) {
            Ok((frame, consumed)) => {
                if config.strict_sequence
                    && let Some(prev_lsn) = last_valid_lsn
                    && frame.lsn <= prev_lsn
                {
                    return Err(WalRecoveryError::SequenceRegression {
                        previous: prev_lsn,
                        found: frame.lsn,
                    });
                }
                last_valid_lsn = Some(frame.lsn);
                valid_frames.push(frame);
                offset += consumed;
            }
            Err(WalRecoveryError::TruncatedFrame {
                offset: err_offset,
                expected_len,
                available,
            }) => {
                if config.allow_tail_partial_frame {
                    return Ok(WalScanReport {
                        valid_frames,
                        valid_byte_end: err_offset,
                        discarded_tail_bytes: stream.len().saturating_sub(err_offset),
                        stop_reason: ScanStopReason::PartialTailFrame {
                            offset: err_offset,
                            expected_len,
                            available,
                        },
                        last_valid_lsn,
                    });
                }
                return Err(WalRecoveryError::TruncatedFrame {
                    offset: err_offset,
                    expected_len,
                    available,
                });
            }
            Err(err) => {
                if config.allow_tail_partial_frame {
                    return Ok(WalScanReport {
                        valid_frames,
                        valid_byte_end: offset,
                        discarded_tail_bytes: stream.len().saturating_sub(offset),
                        stop_reason: ScanStopReason::CorruptedTailFrame {
                            offset,
                            reason: err.to_string(),
                        },
                        last_valid_lsn,
                    });
                }
                return Err(err);
            }
        }
    }

    Ok(WalScanReport {
        valid_frames,
        valid_byte_end: offset,
        discarded_tail_bytes: 0,
        stop_reason: ScanStopReason::CleanEof,
        last_valid_lsn,
    })
}

pub fn select_recovery_point(
    frames: &[WalFrame],
    policy: RecoveryPolicy,
    config: &WalRecoveryConfig,
) -> Result<u64, WalRecoveryError> {
    config.validate()?;
    if frames.is_empty() {
        return Err(WalRecoveryError::NoValidRecoveryPoint);
    }
    match policy {
        RecoveryPolicy::LatestConsistent => frames
            .last()
            .map(|f| f.lsn)
            .ok_or(WalRecoveryError::NoValidRecoveryPoint),
        RecoveryPolicy::LatestCheckpointOnly => frames
            .iter()
            .rev()
            .find(|f| f.kind == WalFrameKind::Checkpoint)
            .map(|f| f.lsn)
            .ok_or(WalRecoveryError::NoValidRecoveryPoint),
        RecoveryPolicy::UpToLsn(limit_lsn) => frames
            .iter()
            .rev()
            .find(|f| f.lsn <= limit_lsn)
            .map(|f| f.lsn)
            .ok_or(WalRecoveryError::NoValidRecoveryPoint),
        RecoveryPolicy::UpToTimestampMs(limit_ts) => {
            let mut best_lsn: Option<u64> = None;
            for frame in frames {
                let frame_ts = match frame.kind {
                    WalFrameKind::Checkpoint => decode_checkpoint_payload(&frame.payload)
                        .ok()
                        .map(|meta| meta.timestamp_ms),
                    WalFrameKind::TxCommit | WalFrameKind::SnapshotBarrier => {
                        decode_timestamp_payload(&frame.payload)
                    }
                    _ => None,
                };
                if let Some(ts) = frame_ts
                    && ts <= limit_ts
                {
                    best_lsn = Some(frame.lsn);
                }
            }
            best_lsn.ok_or(WalRecoveryError::NoValidRecoveryPoint)
        }
    }
}

#[derive(Debug, Clone)]
struct PendingTx {
    ops: Vec<(String, Vec<u8>)>,
}

pub fn recover_wal(
    stream: &[u8],
    base_state: &BTreeMap<String, Vec<u8>>,
    policy: RecoveryPolicy,
    config: &WalRecoveryConfig,
) -> Result<RecoveryOutcome, WalRecoveryError> {
    config.validate()?;
    let scan = scan_wal_stream(stream, config)?;
    let target_lsn = select_recovery_point(&scan.valid_frames, policy, config)?;

    let mut state = base_state.clone();
    let mut active_txs: BTreeMap<u64, PendingTx> = BTreeMap::new();
    let mut committed_txs: BTreeSet<u64> = BTreeSet::new();
    let mut rolled_back_txs: BTreeSet<u64> = BTreeSet::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut applied_ops = 0_usize;
    let mut last_checkpoint_lsn: Option<u64> = None;
    let mut integrity_verified = true;

    match &scan.stop_reason {
        ScanStopReason::CleanEof => {}
        ScanStopReason::PartialTailFrame {
            offset,
            expected_len,
            available,
        } => {
            warnings.push(format!(
                "检测到断电半写帧（偏移量 {offset}，需要 {expected_len} 字节，仅剩 {available} 字节），已截断丢弃"
            ));
        }
        ScanStopReason::CorruptedTailFrame { offset, reason } => {
            warnings.push(format!(
                "检测到尾部损坏帧（偏移量 {offset}）：{reason}，已回退至上一有效帧"
            ));
        }
    }

    for frame in &scan.valid_frames {
        if frame.lsn > target_lsn {
            break;
        }
        match frame.kind {
            WalFrameKind::TxBegin => {
                if active_txs.contains_key(&frame.tx_id) {
                    return Err(WalRecoveryError::DuplicateTxBegin {
                        tx_id: frame.tx_id,
                        lsn: frame.lsn,
                    });
                }
                active_txs.insert(frame.tx_id, PendingTx { ops: Vec::new() });
            }
            WalFrameKind::TxWrite => {
                let (key, value) = decode_tx_write_payload(&frame.payload)?;
                let pending =
                    active_txs
                        .get_mut(&frame.tx_id)
                        .ok_or(WalRecoveryError::TxNotActive {
                            tx_id: frame.tx_id,
                            lsn: frame.lsn,
                        })?;
                pending.ops.push((key, value));
            }
            WalFrameKind::TxCommit => {
                let pending =
                    active_txs
                        .remove(&frame.tx_id)
                        .ok_or(WalRecoveryError::TxNotActive {
                            tx_id: frame.tx_id,
                            lsn: frame.lsn,
                        })?;
                for (key, value) in pending.ops {
                    state.insert(key, value);
                    applied_ops += 1;
                }
                committed_txs.insert(frame.tx_id);
            }
            WalFrameKind::TxAbort => {
                if active_txs.remove(&frame.tx_id).is_none() {
                    return Err(WalRecoveryError::TxNotActive {
                        tx_id: frame.tx_id,
                        lsn: frame.lsn,
                    });
                }
                rolled_back_txs.insert(frame.tx_id);
            }
            WalFrameKind::Checkpoint => {
                let meta = decode_checkpoint_payload(&frame.payload)?;
                let actual_digest = compute_state_digest(&state);
                let actual_count = state.len() as u64;
                if actual_digest != meta.state_digest || actual_count != meta.entry_count {
                    integrity_verified = false;
                    if config.require_checkpoint_hash_match {
                        return Err(WalRecoveryError::CheckpointIntegrityFailed {
                            checkpoint_lsn: meta.checkpoint_lsn,
                            reason: format!(
                                "状态摘要或条目数不一致：期望摘要 {:#010x}/{} 条，实际 {:#010x}/{} 条",
                                meta.state_digest, meta.entry_count, actual_digest, actual_count
                            ),
                        });
                    }
                    warnings.push(format!(
                        "检查点 {} 状态摘要不匹配，已按非严格配置继续恢复",
                        meta.checkpoint_lsn
                    ));
                }
                last_checkpoint_lsn = Some(meta.checkpoint_lsn);
            }
            WalFrameKind::SnapshotBarrier => {}
        }
    }

    for tx_id in active_txs.keys() {
        rolled_back_txs.insert(*tx_id);
        warnings.push(format!("未提交事务 {tx_id} 已在崩溃恢复时回滚"));
    }

    let final_digest = compute_state_digest(&state);
    let recovery_point = RecoveryPoint {
        target_lsn,
        checkpoint_lsn: last_checkpoint_lsn,
        committed_tx_count: committed_txs.len(),
        rolled_back_tx_ids: rolled_back_txs.clone(),
        state_digest: final_digest,
        policy_used: policy,
    };

    Ok(RecoveryOutcome {
        state,
        recovery_point,
        applied_ops,
        committed_txs,
        rolled_back_txs,
        discarded_tail_bytes: scan.discarded_tail_bytes,
        valid_byte_end: scan.valid_byte_end,
        stop_reason: scan.stop_reason,
        integrity_verified,
        warnings,
    })
}

pub fn plan_checkpoint_truncation(
    stream: &[u8],
    config: &WalRecoveryConfig,
) -> Result<Option<TruncationPlan>, WalRecoveryError> {
    config.validate()?;
    let scan = scan_wal_stream(stream, config)?;
    let mut checkpoints: Vec<u64> = Vec::new();
    let mut frame_spans: Vec<(u64, usize)> = Vec::new();
    let mut active_tx_begin_lsn: BTreeMap<u64, u64> = BTreeMap::new();

    let mut offset = 0_usize;
    for frame in &scan.valid_frames {
        let frame_len = HEADER_SIZE + frame.payload.len();
        frame_spans.push((frame.lsn, frame_len));
        match frame.kind {
            WalFrameKind::TxBegin => {
                active_tx_begin_lsn.insert(frame.tx_id, frame.lsn);
            }
            WalFrameKind::TxCommit | WalFrameKind::TxAbort => {
                active_tx_begin_lsn.remove(&frame.tx_id);
            }
            WalFrameKind::Checkpoint => {
                checkpoints.push(frame.lsn);
            }
            _ => {}
        }
        offset += frame_len;
    }

    if checkpoints.is_empty() {
        return Ok(None);
    }

    let retain_idx = checkpoints
        .len()
        .saturating_sub(config.max_retained_checkpoints);
    let retained_checkpoint_lsn = checkpoints[retain_idx];
    let earliest_active_lsn = active_tx_begin_lsn.values().copied().min();
    let truncate_before_lsn = match earliest_active_lsn {
        Some(active_lsn) if active_lsn < retained_checkpoint_lsn => active_lsn,
        _ => retained_checkpoint_lsn,
    };

    let mut dropped_frame_count = 0_usize;
    let mut retained_frame_count = 0_usize;
    let mut dropped_bytes = 0_usize;
    let mut retained_bytes = 0_usize;

    for (lsn, len) in frame_spans {
        if lsn < truncate_before_lsn {
            dropped_frame_count += 1;
            dropped_bytes += len;
        } else {
            retained_frame_count += 1;
            retained_bytes += len;
        }
    }

    let _ = offset;
    Ok(Some(TruncationPlan {
        truncate_before_lsn,
        retained_checkpoint_lsn,
        dropped_frame_count,
        retained_frame_count,
        dropped_bytes,
        retained_bytes,
    }))
}

pub fn truncate_wal_before_lsn(
    stream: &[u8],
    min_keep_lsn: u64,
    config: &WalRecoveryConfig,
) -> Result<(Vec<u8>, TruncationPlan), WalRecoveryError> {
    config.validate()?;
    let scan = scan_wal_stream(stream, config)?;
    let mut kept = Vec::new();
    let mut dropped_frame_count = 0_usize;
    let mut retained_frame_count = 0_usize;
    let mut dropped_bytes = 0_usize;
    let mut retained_bytes = 0_usize;
    let mut retained_checkpoint_lsn = 0_u64;

    for frame in &scan.valid_frames {
        let encoded = encode_frame(frame, config)?;
        if frame.lsn < min_keep_lsn {
            dropped_frame_count += 1;
            dropped_bytes += encoded.len();
        } else {
            if frame.kind == WalFrameKind::Checkpoint && retained_checkpoint_lsn == 0 {
                retained_checkpoint_lsn = frame.lsn;
            }
            retained_frame_count += 1;
            retained_bytes += encoded.len();
            kept.extend_from_slice(&encoded);
        }
    }

    Ok((
        kept,
        TruncationPlan {
            truncate_before_lsn: min_keep_lsn,
            retained_checkpoint_lsn,
            dropped_frame_count,
            retained_frame_count,
            dropped_bytes,
            retained_bytes,
        },
    ))
}

#[derive(Debug, Clone)]
pub struct WalJournalWriter {
    config: WalRecoveryConfig,
    buffer: Vec<u8>,
    next_lsn: u64,
    next_tx_id: u64,
    active_txs: BTreeMap<u64, PendingTx>,
    state: BTreeMap<String, Vec<u8>>,
    frame_count: usize,
}

impl WalJournalWriter {
    pub fn new(
        base_state: BTreeMap<String, Vec<u8>>,
        config: WalRecoveryConfig,
    ) -> Result<Self, WalRecoveryError> {
        config.validate()?;
        Ok(Self {
            config,
            buffer: Vec::new(),
            next_lsn: 1,
            next_tx_id: 1,
            active_txs: BTreeMap::new(),
            state: base_state,
            frame_count: 0,
        })
    }

    pub fn begin_tx(&mut self) -> Result<u64, WalRecoveryError> {
        let tx_id = self.next_tx_id;
        let lsn = self.next_lsn;
        let frame = WalFrame {
            lsn,
            tx_id,
            kind: WalFrameKind::TxBegin,
            flags: FLAG_NONE,
            payload: Vec::new(),
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        self.active_txs.insert(tx_id, PendingTx { ops: Vec::new() });
        self.next_tx_id += 1;
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(tx_id)
    }

    pub fn write_kv(
        &mut self,
        tx_id: u64,
        key: &str,
        value: &[u8],
    ) -> Result<u64, WalRecoveryError> {
        if !self.active_txs.contains_key(&tx_id) {
            return Err(WalRecoveryError::TxNotActive {
                tx_id,
                lsn: self.next_lsn,
            });
        }
        let payload = encode_tx_write_payload(key, value)?;
        let lsn = self.next_lsn;
        let frame = WalFrame {
            lsn,
            tx_id,
            kind: WalFrameKind::TxWrite,
            flags: FLAG_NONE,
            payload,
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        if let Some(pending) = self.active_txs.get_mut(&tx_id) {
            pending.ops.push((key.to_string(), value.to_vec()));
        }
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(lsn)
    }

    pub fn commit_tx(&mut self, tx_id: u64, timestamp_ms: u64) -> Result<u64, WalRecoveryError> {
        let pending = self
            .active_txs
            .remove(&tx_id)
            .ok_or(WalRecoveryError::TxNotActive {
                tx_id,
                lsn: self.next_lsn,
            })?;
        let lsn = self.next_lsn;
        let frame = WalFrame {
            lsn,
            tx_id,
            kind: WalFrameKind::TxCommit,
            flags: FLAG_NONE,
            payload: encode_timestamp_payload(timestamp_ms),
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        for (key, value) in pending.ops {
            self.state.insert(key, value);
        }
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(lsn)
    }

    pub fn abort_tx(&mut self, tx_id: u64) -> Result<u64, WalRecoveryError> {
        if self.active_txs.remove(&tx_id).is_none() {
            return Err(WalRecoveryError::TxNotActive {
                tx_id,
                lsn: self.next_lsn,
            });
        }
        let lsn = self.next_lsn;
        let frame = WalFrame {
            lsn,
            tx_id,
            kind: WalFrameKind::TxAbort,
            flags: FLAG_NONE,
            payload: Vec::new(),
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(lsn)
    }

    pub fn record_checkpoint(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<CheckpointMeta, WalRecoveryError> {
        let lsn = self.next_lsn;
        let meta = CheckpointMeta {
            checkpoint_lsn: lsn,
            timestamp_ms,
            entry_count: self.state.len() as u64,
            state_digest: compute_state_digest(&self.state),
        };
        let frame = WalFrame {
            lsn,
            tx_id: 0,
            kind: WalFrameKind::Checkpoint,
            flags: FLAG_NONE,
            payload: encode_checkpoint_payload(&meta)?,
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(meta)
    }

    pub fn append_snapshot_barrier(&mut self, timestamp_ms: u64) -> Result<u64, WalRecoveryError> {
        let lsn = self.next_lsn;
        let frame = WalFrame {
            lsn,
            tx_id: 0,
            kind: WalFrameKind::SnapshotBarrier,
            flags: FLAG_NONE,
            payload: encode_timestamp_payload(timestamp_ms),
        };
        let encoded = encode_frame(&frame, &self.config)?;
        self.buffer.extend_from_slice(&encoded);
        self.next_lsn += 1;
        self.frame_count += 1;
        Ok(lsn)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }

    pub fn next_lsn(&self) -> u64 {
        self.next_lsn
    }

    pub fn active_tx_count(&self) -> usize {
        self.active_txs.len()
    }

    pub fn frame_count(&self) -> usize {
        self.frame_count
    }

    pub fn state(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.state
    }
}
