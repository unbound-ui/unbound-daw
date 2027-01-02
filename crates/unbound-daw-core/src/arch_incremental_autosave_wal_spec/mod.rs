use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const WAL_MAGIC: [u8; 4] = *b"UDWL";
const WAL_FORMAT_VERSION: u16 = 1;
const FRAME_HEADER_LEN: usize = 4 + 2 + 8 + 8 + 8 + 8 + 4 + 4 + 8 + 4;
const FRAME_TRAILER_MAGIC: [u8; 4] = *b"LDWU";
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const CRC32_POLY: u32 = 0xedb8_8320;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChunkDomain {
    ProjectMeta = 1,
    TrackGraph = 2,
    ClipTimeline = 3,
    MidiPattern = 4,
    AutomationLane = 5,
    MixerRouting = 6,
    PluginState = 7,
    MarkerTempoMap = 8,
}

impl ChunkDomain {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(raw: u8) -> Result<Self, AutosaveWalError> {
        match raw {
            1 => Ok(Self::ProjectMeta),
            2 => Ok(Self::TrackGraph),
            3 => Ok(Self::ClipTimeline),
            4 => Ok(Self::MidiPattern),
            5 => Ok(Self::AutomationLane),
            6 => Ok(Self::MixerRouting),
            7 => Ok(Self::PluginState),
            8 => Ok(Self::MarkerTempoMap),
            _ => Err(AutosaveWalError::UnknownDomainTag { raw }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ProjectMeta => "工程元数据",
            Self::TrackGraph => "轨道拓扑图",
            Self::ClipTimeline => "片段时间线",
            Self::MidiPattern => "MIDI音型",
            Self::AutomationLane => "自动化包络轨",
            Self::MixerRouting => "混音路由矩阵",
            Self::PluginState => "插件状态块",
            Self::MarkerTempoMap => "标记与速度映射",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TornWriteReason {
    TruncatedHeader,
    InvalidMagic,
    TruncatedPayload,
    ChecksumMismatch,
    FrameLengthOutOfBounds,
    InvalidTrailer,
}

impl TornWriteReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::TruncatedHeader => "尾部帧头截断",
            Self::InvalidMagic => "尾部帧魔数损坏",
            Self::TruncatedPayload => "尾部载荷数据不完整",
            Self::ChecksumMismatch => "尾部校验和不匹配",
            Self::FrameLengthOutOfBounds => "尾部帧长度越界",
            Self::InvalidTrailer => "尾部帧结束哨兵损坏",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutosaveWalError {
    InvalidPolicy {
        detail: String,
    },
    NonMonotonicLsn {
        previous_lsn: u64,
        received_lsn: u64,
    },
    PrevLsnMismatch {
        required_prev_lsn: u64,
        received_prev_lsn: u64,
    },
    EpochRegression {
        current_epoch: u64,
        received_epoch: u64,
    },
    TimestampRegression {
        previous_ms: u64,
        received_ms: u64,
    },
    ChecksumMismatch {
        lsn: u64,
        recorded_crc32: u32,
        computed_crc32: u32,
    },
    ChainHashMismatch {
        lsn: u64,
        recorded_hash: u64,
        computed_hash: u64,
    },
    InvalidFrameFormat {
        offset: usize,
        detail: String,
    },
    PayloadTooLarge {
        size: usize,
        limit: usize,
    },
    VersionConflict {
        chunk_id: u64,
        current_version: u64,
        base_version: u64,
    },
    TransactionStateError {
        tx_id: u64,
        detail: String,
    },
    CheckpointConsistencyError {
        detail: String,
    },
    MidStreamCorruption {
        offset: usize,
        reason: TornWriteReason,
    },
    UnknownDomainTag {
        raw: u8,
    },
}

impl AutosaveWalError {
    pub fn error_code(&self) -> u16 {
        match self {
            Self::InvalidPolicy { .. } => 6001,
            Self::NonMonotonicLsn { .. } => 6002,
            Self::PrevLsnMismatch { .. } => 6003,
            Self::EpochRegression { .. } => 6004,
            Self::TimestampRegression { .. } => 6005,
            Self::ChecksumMismatch { .. } => 6006,
            Self::ChainHashMismatch { .. } => 6007,
            Self::InvalidFrameFormat { .. } => 6008,
            Self::PayloadTooLarge { .. } => 6009,
            Self::VersionConflict { .. } => 6010,
            Self::TransactionStateError { .. } => 6011,
            Self::CheckpointConsistencyError { .. } => 6012,
            Self::MidStreamCorruption { .. } => 6013,
            Self::UnknownDomainTag { .. } => 6014,
        }
    }
}

impl fmt::Display for AutosaveWalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { detail } => write!(f, "自动保存节流策略参数非法：{}", detail),
            Self::NonMonotonicLsn {
                previous_lsn,
                received_lsn,
            } => write!(
                f,
                "预写日志序列号非严格单调递增：上一条为 {}，当前收到 {}",
                previous_lsn, received_lsn
            ),
            Self::PrevLsnMismatch {
                required_prev_lsn,
                received_prev_lsn,
            } => write!(
                f,
                "预写日志前驱序列号不匹配：应为 {}，实际收到 {}",
                required_prev_lsn, received_prev_lsn
            ),
            Self::EpochRegression {
                current_epoch,
                received_epoch,
            } => write!(
                f,
                "预写日志纪元号发生回退：当前纪元为 {}，收到纪元 {}",
                current_epoch, received_epoch
            ),
            Self::TimestampRegression {
                previous_ms,
                received_ms,
            } => write!(
                f,
                "时间戳发生回退：上一时刻为 {} 毫秒，当前收到 {} 毫秒",
                previous_ms, received_ms
            ),
            Self::ChecksumMismatch {
                lsn,
                recorded_crc32,
                computed_crc32,
            } => write!(
                f,
                "日志记录 LSN={} 的校验和校验失败：记录值 0x{:08X}，计算值 0x{:08X}",
                lsn, recorded_crc32, computed_crc32
            ),
            Self::ChainHashMismatch {
                lsn,
                recorded_hash,
                computed_hash,
            } => write!(
                f,
                "日志记录 LSN={} 的链式哈希校验失败：记录值 0x{:016X}，计算值 0x{:016X}",
                lsn, recorded_hash, computed_hash
            ),
            Self::InvalidFrameFormat { offset, detail } => {
                write!(f, "偏移量 {} 处预写日志帧格式错误：{}", offset, detail)
            }
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "预写日志载荷大小 {} 字节超出上限 {} 字节", size, limit)
            }
            Self::VersionConflict {
                chunk_id,
                current_version,
                base_version,
            } => write!(
                f,
                "数据块 {} 版本冲突：当前版本为 {}，操作基线版本为 {}",
                chunk_id, current_version, base_version
            ),
            Self::TransactionStateError { tx_id, detail } => {
                write!(f, "事务 {} 状态异常：{}", tx_id, detail)
            }
            Self::CheckpointConsistencyError { detail } => {
                write!(f, "检查点一致性校验失败：{}", detail)
            }
            Self::MidStreamCorruption { offset, reason } => write!(
                f,
                "预写日志流偏移量 {} 处发生不可恢复损坏：{}",
                offset,
                reason.label()
            ),
            Self::UnknownDomainTag { raw } => {
                write!(f, "未知的数据块所属领域标识：{}", raw)
            }
        }
    }
}

impl Error for AutosaveWalError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkRecord {
    pub chunk_id: u64,
    pub domain: ChunkDomain,
    pub version: u64,
    pub last_lsn: u64,
    pub content_hash: u64,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirtyChunkEntry {
    pub chunk_id: u64,
    pub domain: ChunkDomain,
    pub dirty_since_ms: u64,
    pub last_modified_ms: u64,
    pub mutation_count: u32,
    pub pending_delete: bool,
    pub base_version: u64,
    pub staged_version: u64,
    pub staged_payload: Vec<u8>,
    pub staged_hash: u64,
    pub byte_delta: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalOperation {
    WriteChunk {
        chunk_id: u64,
        domain: ChunkDomain,
        base_version: u64,
        new_version: u64,
        tx_id: u64,
        payload: Vec<u8>,
    },
    DeleteChunk {
        chunk_id: u64,
        domain: ChunkDomain,
        base_version: u64,
        tx_id: u64,
    },
    TxBegin {
        tx_id: u64,
    },
    TxCommit {
        tx_id: u64,
        affected_chunks: BTreeSet<u64>,
    },
    TxAbort {
        tx_id: u64,
    },
    CheckpointMarker {
        checkpoint_id: u64,
        base_snapshot_lsn: u64,
        state_digest: u64,
        retained_chunk_count: u64,
    },
}

impl WalOperation {
    fn encode_body(&self) -> Result<Vec<u8>, AutosaveWalError> {
        let mut out = Vec::new();
        match self {
            Self::WriteChunk {
                chunk_id,
                domain,
                base_version,
                new_version,
                tx_id,
                payload,
            } => {
                out.push(1);
                out.extend_from_slice(&chunk_id.to_le_bytes());
                out.push(domain.as_u8());
                out.extend_from_slice(&base_version.to_le_bytes());
                out.extend_from_slice(&new_version.to_le_bytes());
                out.extend_from_slice(&tx_id.to_le_bytes());
                let len = u32::try_from(payload.len()).map_err(|_| {
                    AutosaveWalError::PayloadTooLarge {
                        size: payload.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(payload);
            }
            Self::DeleteChunk {
                chunk_id,
                domain,
                base_version,
                tx_id,
            } => {
                out.push(2);
                out.extend_from_slice(&chunk_id.to_le_bytes());
                out.push(domain.as_u8());
                out.extend_from_slice(&base_version.to_le_bytes());
                out.extend_from_slice(&tx_id.to_le_bytes());
            }
            Self::TxBegin { tx_id } => {
                out.push(3);
                out.extend_from_slice(&tx_id.to_le_bytes());
            }
            Self::TxCommit {
                tx_id,
                affected_chunks,
            } => {
                out.push(4);
                out.extend_from_slice(&tx_id.to_le_bytes());
                let count = u32::try_from(affected_chunks.len()).map_err(|_| {
                    AutosaveWalError::PayloadTooLarge {
                        size: affected_chunks.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                out.extend_from_slice(&count.to_le_bytes());
                for chunk_id in affected_chunks {
                    out.extend_from_slice(&chunk_id.to_le_bytes());
                }
            }
            Self::TxAbort { tx_id } => {
                out.push(5);
                out.extend_from_slice(&tx_id.to_le_bytes());
            }
            Self::CheckpointMarker {
                checkpoint_id,
                base_snapshot_lsn,
                state_digest,
                retained_chunk_count,
            } => {
                out.push(6);
                out.extend_from_slice(&checkpoint_id.to_le_bytes());
                out.extend_from_slice(&base_snapshot_lsn.to_le_bytes());
                out.extend_from_slice(&state_digest.to_le_bytes());
                out.extend_from_slice(&retained_chunk_count.to_le_bytes());
            }
        }
        Ok(out)
    }

    fn decode_body(bytes: &[u8], frame_offset: usize) -> Result<Self, AutosaveWalError> {
        let mut cursor = 0usize;
        let tag = read_u8(bytes, &mut cursor, frame_offset)?;
        let op = match tag {
            1 => {
                let chunk_id = read_u64(bytes, &mut cursor, frame_offset)?;
                let domain_raw = read_u8(bytes, &mut cursor, frame_offset)?;
                let domain = ChunkDomain::from_u8(domain_raw)?;
                let base_version = read_u64(bytes, &mut cursor, frame_offset)?;
                let new_version = read_u64(bytes, &mut cursor, frame_offset)?;
                let tx_id = read_u64(bytes, &mut cursor, frame_offset)?;
                let payload_len = read_u32(bytes, &mut cursor, frame_offset)? as usize;
                let end = cursor.checked_add(payload_len).ok_or_else(|| {
                    AutosaveWalError::InvalidFrameFormat {
                        offset: frame_offset,
                        detail: "写块操作载荷长度溢出".to_string(),
                    }
                })?;
                if end > bytes.len() {
                    return Err(AutosaveWalError::InvalidFrameFormat {
                        offset: frame_offset,
                        detail: "写块操作载荷字节不足".to_string(),
                    });
                }
                let payload = bytes[cursor..end].to_vec();
                cursor = end;
                Self::WriteChunk {
                    chunk_id,
                    domain,
                    base_version,
                    new_version,
                    tx_id,
                    payload,
                }
            }
            2 => {
                let chunk_id = read_u64(bytes, &mut cursor, frame_offset)?;
                let domain_raw = read_u8(bytes, &mut cursor, frame_offset)?;
                let domain = ChunkDomain::from_u8(domain_raw)?;
                let base_version = read_u64(bytes, &mut cursor, frame_offset)?;
                let tx_id = read_u64(bytes, &mut cursor, frame_offset)?;
                Self::DeleteChunk {
                    chunk_id,
                    domain,
                    base_version,
                    tx_id,
                }
            }
            3 => {
                let tx_id = read_u64(bytes, &mut cursor, frame_offset)?;
                Self::TxBegin { tx_id }
            }
            4 => {
                let tx_id = read_u64(bytes, &mut cursor, frame_offset)?;
                let count = read_u32(bytes, &mut cursor, frame_offset)? as usize;
                let mut affected_chunks = BTreeSet::new();
                for _ in 0..count {
                    let cid = read_u64(bytes, &mut cursor, frame_offset)?;
                    affected_chunks.insert(cid);
                }
                Self::TxCommit {
                    tx_id,
                    affected_chunks,
                }
            }
            5 => {
                let tx_id = read_u64(bytes, &mut cursor, frame_offset)?;
                Self::TxAbort { tx_id }
            }
            6 => {
                let checkpoint_id = read_u64(bytes, &mut cursor, frame_offset)?;
                let base_snapshot_lsn = read_u64(bytes, &mut cursor, frame_offset)?;
                let state_digest = read_u64(bytes, &mut cursor, frame_offset)?;
                let retained_chunk_count = read_u64(bytes, &mut cursor, frame_offset)?;
                Self::CheckpointMarker {
                    checkpoint_id,
                    base_snapshot_lsn,
                    state_digest,
                    retained_chunk_count,
                }
            }
            other => {
                return Err(AutosaveWalError::InvalidFrameFormat {
                    offset: frame_offset,
                    detail: format!("不支持的预写日志操作类型标识 {}", other),
                });
            }
        };
        if cursor != bytes.len() {
            return Err(AutosaveWalError::InvalidFrameFormat {
                offset: frame_offset,
                detail: format!(
                    "预写日志载荷存在未消费尾部字节：已读 {}，总长 {}",
                    cursor,
                    bytes.len()
                ),
            });
        }
        Ok(op)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalRecordEnvelope {
    pub format_version: u16,
    pub lsn: u64,
    pub prev_lsn: u64,
    pub epoch: u64,
    pub timestamp_ms: u64,
    pub operation: WalOperation,
    pub payload_len: u32,
    pub crc32: u32,
    pub chain_hash: u64,
}

impl WalRecordEnvelope {
    pub fn build(
        lsn: u64,
        prev_lsn: u64,
        epoch: u64,
        timestamp_ms: u64,
        prev_chain_hash: u64,
        operation: WalOperation,
        max_payload_bytes: usize,
    ) -> Result<Self, AutosaveWalError> {
        if lsn == 0 {
            return Err(AutosaveWalError::NonMonotonicLsn {
                previous_lsn: 0,
                received_lsn: 0,
            });
        }
        let body = operation.encode_body()?;
        if body.len() > max_payload_bytes {
            return Err(AutosaveWalError::PayloadTooLarge {
                size: body.len(),
                limit: max_payload_bytes,
            });
        }
        let payload_len =
            u32::try_from(body.len()).map_err(|_| AutosaveWalError::PayloadTooLarge {
                size: body.len(),
                limit: u32::MAX as usize,
            })?;
        let crc32 = compute_record_crc32(
            WAL_FORMAT_VERSION,
            lsn,
            prev_lsn,
            epoch,
            timestamp_ms,
            payload_len,
            &body,
        );
        let chain_hash = compute_chain_hash(
            prev_chain_hash,
            WAL_FORMAT_VERSION,
            lsn,
            prev_lsn,
            epoch,
            timestamp_ms,
            payload_len,
            crc32,
        );
        Ok(Self {
            format_version: WAL_FORMAT_VERSION,
            lsn,
            prev_lsn,
            epoch,
            timestamp_ms,
            operation,
            payload_len,
            crc32,
            chain_hash,
        })
    }

    pub fn verify_integrity(&self, prev_chain_hash: u64) -> Result<(), AutosaveWalError> {
        if self.format_version != WAL_FORMAT_VERSION {
            return Err(AutosaveWalError::InvalidFrameFormat {
                offset: 0,
                detail: format!("不支持的日志帧格式版本 {}", self.format_version),
            });
        }
        let body = self.operation.encode_body()?;
        let computed_len =
            u32::try_from(body.len()).map_err(|_| AutosaveWalError::PayloadTooLarge {
                size: body.len(),
                limit: u32::MAX as usize,
            })?;
        if computed_len != self.payload_len {
            return Err(AutosaveWalError::InvalidFrameFormat {
                offset: 0,
                detail: format!(
                    "日志记录载荷长度不一致：声明 {}，实际 {}",
                    self.payload_len, computed_len
                ),
            });
        }
        let computed_crc32 = compute_record_crc32(
            self.format_version,
            self.lsn,
            self.prev_lsn,
            self.epoch,
            self.timestamp_ms,
            self.payload_len,
            &body,
        );
        if computed_crc32 != self.crc32 {
            return Err(AutosaveWalError::ChecksumMismatch {
                lsn: self.lsn,
                recorded_crc32: self.crc32,
                computed_crc32,
            });
        }
        let computed_chain = compute_chain_hash(
            prev_chain_hash,
            self.format_version,
            self.lsn,
            self.prev_lsn,
            self.epoch,
            self.timestamp_ms,
            self.payload_len,
            self.crc32,
        );
        if computed_chain != self.chain_hash {
            return Err(AutosaveWalError::ChainHashMismatch {
                lsn: self.lsn,
                recorded_hash: self.chain_hash,
                computed_hash: computed_chain,
            });
        }
        Ok(())
    }

    pub fn encode_frame(&self) -> Result<Vec<u8>, AutosaveWalError> {
        let body = self.operation.encode_body()?;
        let body_len =
            u32::try_from(body.len()).map_err(|_| AutosaveWalError::PayloadTooLarge {
                size: body.len(),
                limit: u32::MAX as usize,
            })?;
        let mut frame = Vec::with_capacity(FRAME_HEADER_LEN + body.len());
        frame.extend_from_slice(&WAL_MAGIC);
        frame.extend_from_slice(&self.format_version.to_le_bytes());
        frame.extend_from_slice(&self.lsn.to_le_bytes());
        frame.extend_from_slice(&self.prev_lsn.to_le_bytes());
        frame.extend_from_slice(&self.epoch.to_le_bytes());
        frame.extend_from_slice(&self.timestamp_ms.to_le_bytes());
        frame.extend_from_slice(&body_len.to_le_bytes());
        frame.extend_from_slice(&self.crc32.to_le_bytes());
        frame.extend_from_slice(&self.chain_hash.to_le_bytes());
        frame.extend_from_slice(&body);
        frame.extend_from_slice(&FRAME_TRAILER_MAGIC);
        Ok(frame)
    }

    pub fn decode_frame(
        bytes: &[u8],
        max_payload_bytes: usize,
    ) -> Result<(Self, usize), AutosaveWalError> {
        match decode_frame_at(bytes, 0, max_payload_bytes) {
            FrameStep::Valid(env, consumed) => Ok((env, consumed)),
            FrameStep::Torn(reason) => {
                Err(AutosaveWalError::MidStreamCorruption { offset: 0, reason })
            }
            FrameStep::Fatal(err) => Err(err),
        }
    }
}

enum FrameStep {
    Valid(WalRecordEnvelope, usize),
    Torn(TornWriteReason),
    Fatal(AutosaveWalError),
}

fn decode_frame_at(bytes: &[u8], offset: usize, max_payload_bytes: usize) -> FrameStep {
    let remaining = &bytes[offset..];
    if remaining.len() < FRAME_HEADER_LEN {
        return FrameStep::Torn(TornWriteReason::TruncatedHeader);
    }
    if remaining[0..4] != WAL_MAGIC {
        return FrameStep::Torn(TornWriteReason::InvalidMagic);
    }
    let format_version = u16::from_le_bytes([remaining[4], remaining[5]]);
    if format_version != WAL_FORMAT_VERSION {
        return FrameStep::Fatal(AutosaveWalError::InvalidFrameFormat {
            offset,
            detail: format!("不支持的日志帧版本 {}", format_version),
        });
    }
    let lsn = read_le_u64(&remaining[6..14]);
    let prev_lsn = read_le_u64(&remaining[14..22]);
    let epoch = read_le_u64(&remaining[22..30]);
    let timestamp_ms = read_le_u64(&remaining[30..38]);
    let payload_len = read_le_u32(&remaining[38..42]);
    let recorded_crc32 = read_le_u32(&remaining[42..46]);
    let chain_hash = read_le_u64(&remaining[46..54]);

    let payload_len_usize = payload_len as usize;
    if payload_len_usize > max_payload_bytes {
        return FrameStep::Torn(TornWriteReason::FrameLengthOutOfBounds);
    }
    let body_start = 54usize;
    let body_end = match body_start.checked_add(payload_len_usize) {
        Some(v) => v,
        None => return FrameStep::Torn(TornWriteReason::FrameLengthOutOfBounds),
    };
    let frame_end = match body_end.checked_add(4) {
        Some(v) => v,
        None => return FrameStep::Torn(TornWriteReason::FrameLengthOutOfBounds),
    };
    if frame_end > remaining.len() {
        return FrameStep::Torn(TornWriteReason::TruncatedPayload);
    }
    let body = &remaining[body_start..body_end];
    let trailer = &remaining[body_end..frame_end];
    if trailer != FRAME_TRAILER_MAGIC {
        return FrameStep::Torn(TornWriteReason::InvalidTrailer);
    }
    let computed_crc32 = compute_record_crc32(
        format_version,
        lsn,
        prev_lsn,
        epoch,
        timestamp_ms,
        payload_len,
        body,
    );
    if computed_crc32 != recorded_crc32 {
        return FrameStep::Torn(TornWriteReason::ChecksumMismatch);
    }
    let operation = match WalOperation::decode_body(body, offset) {
        Ok(op) => op,
        Err(err) => return FrameStep::Fatal(err),
    };
    FrameStep::Valid(
        WalRecordEnvelope {
            format_version,
            lsn,
            prev_lsn,
            epoch,
            timestamp_ms,
            operation,
            payload_len,
            crc32: recorded_crc32,
            chain_hash,
        },
        frame_end,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameDecodeOutcome {
    CleanStream,
    TornTailRolledBack {
        valid_byte_offset: usize,
        discarded_tail_bytes: usize,
        reason: TornWriteReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamScanResult {
    pub records: Vec<WalRecordEnvelope>,
    pub outcome: FrameDecodeOutcome,
    pub valid_byte_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointSnapshot {
    pub checkpoint_id: u64,
    pub snapshot_lsn: u64,
    pub epoch: u64,
    pub created_at_ms: u64,
    pub chunks: BTreeMap<u64, ChunkRecord>,
    pub state_digest: u64,
}

impl CheckpointSnapshot {
    pub fn empty(epoch: u64, created_at_ms: u64) -> Self {
        let chunks = BTreeMap::new();
        let state_digest = compute_state_digest(&chunks);
        Self {
            checkpoint_id: 0,
            snapshot_lsn: 0,
            epoch,
            created_at_ms,
            chunks,
            state_digest,
        }
    }

    pub fn verify_digest(&self) -> Result<(), AutosaveWalError> {
        let computed = compute_state_digest(&self.chunks);
        if computed != self.state_digest {
            return Err(AutosaveWalError::CheckpointConsistencyError {
                detail: format!(
                    "检查点 {} 摘要不一致：记录值 0x{:016X}，计算值 0x{:016X}",
                    self.checkpoint_id, self.state_digest, computed
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TruncationReport {
    pub checkpoint_id: u64,
    pub truncated_up_to_lsn: u64,
    pub removed_record_count: usize,
    pub retained_record_count: usize,
    pub reclaimed_bytes: usize,
    pub remaining_wal_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlushBatchReport {
    pub tx_id: u64,
    pub first_lsn: u64,
    pub last_lsn: u64,
    pub flushed_chunk_ids: BTreeSet<u64>,
    pub written_records: usize,
    pub written_bytes: usize,
    pub state_digest: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub allow_torn_tail_rollback: bool,
    pub strict_chain_hash: bool,
    pub max_frame_payload_bytes: usize,
}

impl RecoveryPolicy {
    pub fn resilient() -> Self {
        Self {
            allow_torn_tail_rollback: true,
            strict_chain_hash: true,
            max_frame_payload_bytes: 4 * 1024 * 1024,
        }
    }

    pub fn strict() -> Self {
        Self {
            allow_torn_tail_rollback: false,
            strict_chain_hash: true,
            max_frame_payload_bytes: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryReport {
    pub base_checkpoint_lsn: u64,
    pub recovered_lsn: u64,
    pub recovered_epoch: u64,
    pub replayed_records: usize,
    pub skipped_idempotent_records: usize,
    pub committed_tx_ids: BTreeSet<u64>,
    pub rolled_back_tx_ids: BTreeSet<u64>,
    pub torn_write_outcome: FrameDecodeOutcome,
    pub recovered_chunks: BTreeMap<u64, ChunkRecord>,
    pub recovered_state_digest: u64,
    pub chain_tip_hash: u64,
    pub summary_zh: String,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TransportActivity {
    Idle,
    Playing,
    Recording,
    Rendering,
}

impl TransportActivity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Playing => "实时播放中",
            Self::Recording => "实时录音中",
            Self::Rendering => "离线并轨渲染中",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TriggerReason {
    QuietDebounceElapsed,
    MaxWaitExceeded,
    DirtyChunkThresholdReached,
    DirtyBytesThresholdReached,
    ManualForce,
    WalSizeCompactionThreshold,
    FlushCountCompactionThreshold,
}

impl TriggerReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::QuietDebounceElapsed => "编辑静默防抖窗口已满",
            Self::MaxWaitExceeded => "达到最长未保存强制兜底时限",
            Self::DirtyChunkThresholdReached => "脏数据块数量达到阈值",
            Self::DirtyBytesThresholdReached => "脏数据字节量达到阈值",
            Self::ManualForce => "用户手动强制触发保存",
            Self::WalSizeCompactionThreshold => "预写日志体积达到检查点截断阈值",
            Self::FlushCountCompactionThreshold => "增量刷盘次数达到检查点合并阈值",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutosaveDecision {
    SkipClean,
    DeferredByCooldown {
        remaining_ms: u64,
    },
    DeferredByDebounce {
        remaining_ms: u64,
    },
    DeferredByBackoff {
        remaining_ms: u64,
        consecutive_failures: u32,
    },
    DeferredByTransport {
        activity: TransportActivity,
    },
    TriggerIncrementalFlush {
        reason: TriggerReason,
    },
    TriggerCheckpointCompaction {
        reason: TriggerReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutosaveThrottlePolicy {
    pub min_interval_ms: u64,
    pub debounce_quiet_ms: u64,
    pub max_wait_ms: u64,
    pub dirty_chunk_threshold: usize,
    pub dirty_bytes_threshold: usize,
    pub defer_during_playback: bool,
    pub defer_during_recording: bool,
    pub checkpoint_every_n_flushes: u32,
    pub wal_checkpoint_bytes_threshold: usize,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub max_frame_payload_bytes: usize,
}

impl AutosaveThrottlePolicy {
    pub fn default_daw_policy() -> Self {
        Self {
            min_interval_ms: 5_000,
            debounce_quiet_ms: 1_500,
            max_wait_ms: 30_000,
            dirty_chunk_threshold: 16,
            dirty_bytes_threshold: 256 * 1024,
            defer_during_playback: true,
            defer_during_recording: true,
            checkpoint_every_n_flushes: 8,
            wal_checkpoint_bytes_threshold: 512 * 1024,
            initial_backoff_ms: 2_000,
            max_backoff_ms: 60_000,
            max_frame_payload_bytes: 4 * 1024 * 1024,
        }
    }

    pub fn validate(&self) -> Result<(), AutosaveWalError> {
        if self.min_interval_ms == 0 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "最小自动保存间隔 min_interval_ms 必须大于 0".to_string(),
            });
        }
        if self.max_wait_ms < self.min_interval_ms {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "最长等待时限 max_wait_ms 不能小于最小保存间隔 min_interval_ms".to_string(),
            });
        }
        if self.debounce_quiet_ms > self.max_wait_ms {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "静默防抖窗口 debounce_quiet_ms 不能大于最长等待时限 max_wait_ms"
                    .to_string(),
            });
        }
        if self.dirty_chunk_threshold == 0 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "脏块数量阈值 dirty_chunk_threshold 必须大于 0".to_string(),
            });
        }
        if self.dirty_bytes_threshold == 0 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "脏字节阈值 dirty_bytes_threshold 必须大于 0".to_string(),
            });
        }
        if self.checkpoint_every_n_flushes == 0 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "检查点合并频次 checkpoint_every_n_flushes 必须大于 0".to_string(),
            });
        }
        if self.wal_checkpoint_bytes_threshold == 0 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "预写日志检查点体积阈值必须大于 0".to_string(),
            });
        }
        if self.initial_backoff_ms == 0 || self.max_backoff_ms < self.initial_backoff_ms {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "失败退避参数非法：初始退避必须大于 0 且最大退避不小于初始退避".to_string(),
            });
        }
        if self.max_frame_payload_bytes < 64 {
            return Err(AutosaveWalError::InvalidPolicy {
                detail: "单帧最大载荷上限 max_frame_payload_bytes 不得小于 64 字节".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutosaveScheduler {
    policy: AutosaveThrottlePolicy,
    last_autosave_ms: u64,
    consecutive_failures: u32,
    next_retry_at_ms: u64,
    flushes_since_checkpoint: u32,
    total_flushes: u64,
    total_checkpoints: u64,
}

impl AutosaveScheduler {
    pub fn new(
        policy: AutosaveThrottlePolicy,
        started_at_ms: u64,
    ) -> Result<Self, AutosaveWalError> {
        policy.validate()?;
        Ok(Self {
            policy,
            last_autosave_ms: started_at_ms,
            consecutive_failures: 0,
            next_retry_at_ms: started_at_ms,
            flushes_since_checkpoint: 0,
            total_flushes: 0,
            total_checkpoints: 0,
        })
    }

    pub fn policy(&self) -> &AutosaveThrottlePolicy {
        &self.policy
    }

    pub fn stats(&self) -> (u32, u64, u64, u32) {
        (
            self.flushes_since_checkpoint,
            self.total_flushes,
            self.total_checkpoints,
            self.consecutive_failures,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &self,
        now_ms: u64,
        dirty_chunk_count: usize,
        dirty_bytes: usize,
        earliest_dirty_ms: Option<u64>,
        latest_dirty_ms: Option<u64>,
        wal_bytes: usize,
        activity: TransportActivity,
        force_manual: bool,
    ) -> Result<AutosaveDecision, AutosaveWalError> {
        if now_ms < self.last_autosave_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_autosave_ms,
                received_ms: now_ms,
            });
        }
        if force_manual {
            if dirty_chunk_count > 0 {
                return Ok(AutosaveDecision::TriggerIncrementalFlush {
                    reason: TriggerReason::ManualForce,
                });
            }
            if wal_bytes > 0 {
                return Ok(AutosaveDecision::TriggerCheckpointCompaction {
                    reason: TriggerReason::ManualForce,
                });
            }
            return Ok(AutosaveDecision::SkipClean);
        }

        if self.consecutive_failures > 0 && now_ms < self.next_retry_at_ms {
            return Ok(AutosaveDecision::DeferredByBackoff {
                remaining_ms: self.next_retry_at_ms.saturating_sub(now_ms),
                consecutive_failures: self.consecutive_failures,
            });
        }

        if dirty_chunk_count == 0 {
            if wal_bytes >= self.policy.wal_checkpoint_bytes_threshold {
                return Ok(AutosaveDecision::TriggerCheckpointCompaction {
                    reason: TriggerReason::WalSizeCompactionThreshold,
                });
            }
            if self.flushes_since_checkpoint >= self.policy.checkpoint_every_n_flushes
                && wal_bytes > 0
            {
                return Ok(AutosaveDecision::TriggerCheckpointCompaction {
                    reason: TriggerReason::FlushCountCompactionThreshold,
                });
            }
            return Ok(AutosaveDecision::SkipClean);
        }

        let oldest_ms = match earliest_dirty_ms {
            Some(v) => v,
            None => now_ms,
        };
        let newest_ms = match latest_dirty_ms {
            Some(v) => v,
            None => now_ms,
        };
        if now_ms < oldest_ms || now_ms < newest_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: oldest_ms.max(newest_ms),
                received_ms: now_ms,
            });
        }

        let dirty_age_ms = now_ms.saturating_sub(oldest_ms);
        let max_wait_hit = dirty_age_ms >= self.policy.max_wait_ms;

        let transport_blocked = match activity {
            TransportActivity::Playing => self.policy.defer_during_playback,
            TransportActivity::Recording => self.policy.defer_during_recording,
            TransportActivity::Idle | TransportActivity::Rendering => false,
        };
        if transport_blocked && !max_wait_hit {
            return Ok(AutosaveDecision::DeferredByTransport { activity });
        }

        let since_last_save = now_ms.saturating_sub(self.last_autosave_ms);
        if since_last_save < self.policy.min_interval_ms && !max_wait_hit {
            return Ok(AutosaveDecision::DeferredByCooldown {
                remaining_ms: self.policy.min_interval_ms.saturating_sub(since_last_save),
            });
        }

        if max_wait_hit {
            return Ok(AutosaveDecision::TriggerIncrementalFlush {
                reason: TriggerReason::MaxWaitExceeded,
            });
        }
        if dirty_bytes >= self.policy.dirty_bytes_threshold {
            return Ok(AutosaveDecision::TriggerIncrementalFlush {
                reason: TriggerReason::DirtyBytesThresholdReached,
            });
        }
        if dirty_chunk_count >= self.policy.dirty_chunk_threshold {
            return Ok(AutosaveDecision::TriggerIncrementalFlush {
                reason: TriggerReason::DirtyChunkThresholdReached,
            });
        }

        let quiet_ms = now_ms.saturating_sub(newest_ms);
        if quiet_ms < self.policy.debounce_quiet_ms {
            return Ok(AutosaveDecision::DeferredByDebounce {
                remaining_ms: self.policy.debounce_quiet_ms.saturating_sub(quiet_ms),
            });
        }

        Ok(AutosaveDecision::TriggerIncrementalFlush {
            reason: TriggerReason::QuietDebounceElapsed,
        })
    }

    pub fn record_flush_success(&mut self, now_ms: u64) {
        self.last_autosave_ms = now_ms;
        self.consecutive_failures = 0;
        self.next_retry_at_ms = now_ms;
        self.flushes_since_checkpoint = self.flushes_since_checkpoint.saturating_add(1);
        self.total_flushes = self.total_flushes.saturating_add(1);
    }

    pub fn record_checkpoint_success(&mut self, now_ms: u64) {
        self.last_autosave_ms = now_ms;
        self.consecutive_failures = 0;
        self.next_retry_at_ms = now_ms;
        self.flushes_since_checkpoint = 0;
        self.total_checkpoints = self.total_checkpoints.saturating_add(1);
    }

    pub fn record_failure(&mut self, now_ms: u64) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let shift = self.consecutive_failures.saturating_sub(1).min(16);
        let factor = 1u64 << shift;
        let backoff = self
            .policy
            .initial_backoff_ms
            .saturating_mul(factor)
            .min(self.policy.max_backoff_ms);
        self.next_retry_at_ms = now_ms.saturating_add(backoff);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub wal_record_count: usize,
    pub wal_total_bytes: usize,
    pub committed_chunk_count: usize,
    pub dirty_chunk_count: usize,
    pub last_lsn: u64,
    pub last_checkpoint_lsn: u64,
    pub state_digest: u64,
    pub chain_tip_hash: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug)]
pub struct AutosaveWalEngine {
    scheduler: AutosaveScheduler,
    epoch: u64,
    last_lsn: u64,
    last_timestamp_ms: u64,
    chain_tip_hash: u64,
    next_tx_id: u64,
    next_checkpoint_id: u64,
    committed_chunks: BTreeMap<u64, ChunkRecord>,
    dirty_chunks: BTreeMap<u64, DirtyChunkEntry>,
    wal_records: Vec<WalRecordEnvelope>,
    wal_bytes: Vec<u8>,
    latest_checkpoint: CheckpointSnapshot,
}

impl AutosaveWalEngine {
    pub fn new(
        policy: AutosaveThrottlePolicy,
        epoch: u64,
        started_at_ms: u64,
    ) -> Result<Self, AutosaveWalError> {
        let scheduler = AutosaveScheduler::new(policy, started_at_ms)?;
        let latest_checkpoint = CheckpointSnapshot::empty(epoch, started_at_ms);
        Ok(Self {
            scheduler,
            epoch,
            last_lsn: 0,
            last_timestamp_ms: started_at_ms,
            chain_tip_hash: FNV_OFFSET_BASIS,
            next_tx_id: 1,
            next_checkpoint_id: 1,
            committed_chunks: BTreeMap::new(),
            dirty_chunks: BTreeMap::new(),
            wal_records: Vec::new(),
            wal_bytes: Vec::new(),
            latest_checkpoint,
        })
    }

    pub fn from_recovery(
        policy: AutosaveThrottlePolicy,
        report: &RecoveryReport,
        now_ms: u64,
    ) -> Result<Self, AutosaveWalError> {
        let scheduler = AutosaveScheduler::new(policy, now_ms)?;
        let mut max_tx = 0u64;
        for tx_id in &report.committed_tx_ids {
            if *tx_id > max_tx {
                max_tx = *tx_id;
            }
        }
        for tx_id in &report.rolled_back_tx_ids {
            if *tx_id > max_tx {
                max_tx = *tx_id;
            }
        }
        let checkpoint = CheckpointSnapshot {
            checkpoint_id: 1,
            snapshot_lsn: report.recovered_lsn,
            epoch: report.recovered_epoch.saturating_add(1),
            created_at_ms: now_ms,
            chunks: report.recovered_chunks.clone(),
            state_digest: report.recovered_state_digest,
        };
        checkpoint.verify_digest()?;
        Ok(Self {
            scheduler,
            epoch: report.recovered_epoch.saturating_add(1),
            last_lsn: report.recovered_lsn,
            last_timestamp_ms: now_ms,
            chain_tip_hash: report.chain_tip_hash,
            next_tx_id: max_tx.saturating_add(1),
            next_checkpoint_id: 2,
            committed_chunks: report.recovered_chunks.clone(),
            dirty_chunks: BTreeMap::new(),
            wal_records: Vec::new(),
            wal_bytes: Vec::new(),
            latest_checkpoint: checkpoint,
        })
    }

    pub fn scheduler(&self) -> &AutosaveScheduler {
        &self.scheduler
    }

    pub fn raw_wal_bytes(&self) -> &[u8] {
        &self.wal_bytes
    }

    pub fn latest_checkpoint(&self) -> &CheckpointSnapshot {
        &self.latest_checkpoint
    }

    pub fn committed_chunks(&self) -> &BTreeMap<u64, ChunkRecord> {
        &self.committed_chunks
    }

    pub fn dirty_chunks(&self) -> &BTreeMap<u64, DirtyChunkEntry> {
        &self.dirty_chunks
    }

    pub fn wal_records(&self) -> &[WalRecordEnvelope] {
        &self.wal_records
    }

    pub fn mark_chunk_write(
        &mut self,
        chunk_id: u64,
        domain: ChunkDomain,
        payload: Vec<u8>,
        now_ms: u64,
    ) -> Result<bool, AutosaveWalError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                received_ms: now_ms,
            });
        }
        let max_payload = self.scheduler.policy().max_frame_payload_bytes;
        if payload.len() > max_payload {
            return Err(AutosaveWalError::PayloadTooLarge {
                size: payload.len(),
                limit: max_payload,
            });
        }
        let new_hash = compute_fnv1a64(&payload);
        if let Some(committed) = self.committed_chunks.get(&chunk_id) {
            if committed.domain == domain
                && committed.content_hash == new_hash
                && committed.payload == payload
            {
                self.dirty_chunks.remove(&chunk_id);
                return Ok(false);
            }
        }
        let base_version = match self.committed_chunks.get(&chunk_id) {
            Some(c) => c.version,
            None => 0,
        };
        let staged_version = base_version.saturating_add(1);
        let byte_delta = payload.len();
        if let Some(existing) = self.dirty_chunks.get_mut(&chunk_id) {
            existing.domain = domain;
            existing.last_modified_ms = now_ms;
            existing.mutation_count = existing.mutation_count.saturating_add(1);
            existing.pending_delete = false;
            existing.base_version = base_version;
            existing.staged_version = staged_version;
            existing.staged_payload = payload;
            existing.staged_hash = new_hash;
            existing.byte_delta = byte_delta;
        } else {
            self.dirty_chunks.insert(
                chunk_id,
                DirtyChunkEntry {
                    chunk_id,
                    domain,
                    dirty_since_ms: now_ms,
                    last_modified_ms: now_ms,
                    mutation_count: 1,
                    pending_delete: false,
                    base_version,
                    staged_version,
                    staged_payload: payload,
                    staged_hash: new_hash,
                    byte_delta,
                },
            );
        }
        Ok(true)
    }

    pub fn mark_chunk_delete(
        &mut self,
        chunk_id: u64,
        now_ms: u64,
    ) -> Result<bool, AutosaveWalError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                received_ms: now_ms,
            });
        }
        let committed = match self.committed_chunks.get(&chunk_id) {
            Some(c) => c.clone(),
            None => {
                let removed = self.dirty_chunks.remove(&chunk_id).is_some();
                return Ok(removed);
            }
        };
        if let Some(existing) = self.dirty_chunks.get_mut(&chunk_id) {
            existing.last_modified_ms = now_ms;
            existing.mutation_count = existing.mutation_count.saturating_add(1);
            existing.pending_delete = true;
            existing.staged_payload.clear();
            existing.staged_hash = FNV_OFFSET_BASIS;
            existing.byte_delta = committed.payload.len().max(1);
        } else {
            self.dirty_chunks.insert(
                chunk_id,
                DirtyChunkEntry {
                    chunk_id,
                    domain: committed.domain,
                    dirty_since_ms: now_ms,
                    last_modified_ms: now_ms,
                    mutation_count: 1,
                    pending_delete: true,
                    base_version: committed.version,
                    staged_version: committed.version,
                    staged_payload: Vec::new(),
                    staged_hash: FNV_OFFSET_BASIS,
                    byte_delta: committed.payload.len().max(1),
                },
            );
        }
        Ok(true)
    }

    pub fn dirty_summary(&self) -> (usize, usize, Option<u64>, Option<u64>) {
        let mut total_bytes = 0usize;
        let mut earliest: Option<u64> = None;
        let mut latest: Option<u64> = None;
        for entry in self.dirty_chunks.values() {
            total_bytes = total_bytes.saturating_add(entry.byte_delta);
            earliest = match earliest {
                Some(v) => Some(v.min(entry.dirty_since_ms)),
                None => Some(entry.dirty_since_ms),
            };
            latest = match latest {
                Some(v) => Some(v.max(entry.last_modified_ms)),
                None => Some(entry.last_modified_ms),
            };
        }
        (self.dirty_chunks.len(), total_bytes, earliest, latest)
    }

    pub fn evaluate_autosave(
        &self,
        now_ms: u64,
        activity: TransportActivity,
        force_manual: bool,
    ) -> Result<AutosaveDecision, AutosaveWalError> {
        let (count, bytes, earliest, latest) = self.dirty_summary();
        self.scheduler.evaluate(
            now_ms,
            count,
            bytes,
            earliest,
            latest,
            self.wal_bytes.len(),
            activity,
            force_manual,
        )
    }

    pub fn record_io_failure(&mut self, now_ms: u64) {
        self.scheduler.record_failure(now_ms);
    }

    pub fn flush_dirty_incremental(
        &mut self,
        now_ms: u64,
    ) -> Result<FlushBatchReport, AutosaveWalError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                received_ms: now_ms,
            });
        }
        if self.dirty_chunks.is_empty() {
            return Err(AutosaveWalError::TransactionStateError {
                tx_id: self.next_tx_id,
                detail: "当前无待刷盘的脏数据块".to_string(),
            });
        }

        let tx_id = self.next_tx_id;
        let mut affected_chunks = BTreeSet::new();
        let mut pending_ops = Vec::with_capacity(self.dirty_chunks.len() + 2);
        pending_ops.push(WalOperation::TxBegin { tx_id });

        for entry in self.dirty_chunks.values() {
            let current_ver = match self.committed_chunks.get(&entry.chunk_id) {
                Some(c) => c.version,
                None => 0,
            };
            if current_ver != entry.base_version {
                return Err(AutosaveWalError::VersionConflict {
                    chunk_id: entry.chunk_id,
                    current_version: current_ver,
                    base_version: entry.base_version,
                });
            }
            affected_chunks.insert(entry.chunk_id);
            if entry.pending_delete {
                pending_ops.push(WalOperation::DeleteChunk {
                    chunk_id: entry.chunk_id,
                    domain: entry.domain,
                    base_version: entry.base_version,
                    tx_id,
                });
            } else {
                pending_ops.push(WalOperation::WriteChunk {
                    chunk_id: entry.chunk_id,
                    domain: entry.domain,
                    base_version: entry.base_version,
                    new_version: entry.staged_version,
                    tx_id,
                    payload: entry.staged_payload.clone(),
                });
            }
        }
        pending_ops.push(WalOperation::TxCommit {
            tx_id,
            affected_chunks: affected_chunks.clone(),
        });

        let mut built_envelopes = Vec::with_capacity(pending_ops.len());
        let mut encoded_batch = Vec::new();
        let mut sim_lsn = self.last_lsn;
        let mut sim_chain = self.chain_tip_hash;
        let max_payload = self.scheduler.policy().max_frame_payload_bytes;

        for op in pending_ops {
            let next_lsn = sim_lsn.saturating_add(1);
            let env = WalRecordEnvelope::build(
                next_lsn,
                sim_lsn,
                self.epoch,
                now_ms,
                sim_chain,
                op,
                max_payload,
            )?;
            let frame = env.encode_frame()?;
            encoded_batch.extend_from_slice(&frame);
            sim_lsn = next_lsn;
            sim_chain = env.chain_hash;
            built_envelopes.push(env);
        }

        let first_lsn = self.last_lsn.saturating_add(1);
        let written_records = built_envelopes.len();
        let written_bytes = encoded_batch.len();

        for env in &built_envelopes {
            match &env.operation {
                WalOperation::WriteChunk {
                    chunk_id,
                    domain,
                    new_version,
                    payload,
                    ..
                } => {
                    self.committed_chunks.insert(
                        *chunk_id,
                        ChunkRecord {
                            chunk_id: *chunk_id,
                            domain: *domain,
                            version: *new_version,
                            last_lsn: env.lsn,
                            content_hash: compute_fnv1a64(payload),
                            payload: payload.clone(),
                        },
                    );
                }
                WalOperation::DeleteChunk { chunk_id, .. } => {
                    self.committed_chunks.remove(chunk_id);
                }
                WalOperation::TxBegin { .. }
                | WalOperation::TxCommit { .. }
                | WalOperation::TxAbort { .. }
                | WalOperation::CheckpointMarker { .. } => {}
            }
        }

        self.wal_records.extend(built_envelopes);
        self.wal_bytes.extend_from_slice(&encoded_batch);
        self.last_lsn = sim_lsn;
        self.last_timestamp_ms = now_ms;
        self.chain_tip_hash = sim_chain;
        self.next_tx_id = tx_id.saturating_add(1);
        self.dirty_chunks.clear();
        self.scheduler.record_flush_success(now_ms);

        let state_digest = compute_state_digest(&self.committed_chunks);
        Ok(FlushBatchReport {
            tx_id,
            first_lsn,
            last_lsn: self.last_lsn,
            flushed_chunk_ids: affected_chunks,
            written_records,
            written_bytes,
            state_digest,
        })
    }

    pub fn create_checkpoint_and_truncate(
        &mut self,
        now_ms: u64,
    ) -> Result<TruncationReport, AutosaveWalError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                received_ms: now_ms,
            });
        }
        if !self.dirty_chunks.is_empty() {
            return Err(AutosaveWalError::CheckpointConsistencyError {
                detail: format!(
                    "仍有 {} 个未刷盘的脏数据块，请先执行增量刷盘再创建检查点",
                    self.dirty_chunks.len()
                ),
            });
        }

        let checkpoint_id = self.next_checkpoint_id;
        let state_digest = compute_state_digest(&self.committed_chunks);
        let retained_chunk_count = self.committed_chunks.len() as u64;
        let next_lsn = self.last_lsn.saturating_add(1);
        let marker = WalOperation::CheckpointMarker {
            checkpoint_id,
            base_snapshot_lsn: self.last_lsn,
            state_digest,
            retained_chunk_count,
        };
        let env = WalRecordEnvelope::build(
            next_lsn,
            self.last_lsn,
            self.epoch,
            now_ms,
            self.chain_tip_hash,
            marker,
            self.scheduler.policy().max_frame_payload_bytes,
        )?;
        let marker_frame = env.encode_frame()?;

        let old_record_count = self.wal_records.len();
        let old_bytes_len = self.wal_bytes.len();

        let snapshot = CheckpointSnapshot {
            checkpoint_id,
            snapshot_lsn: next_lsn,
            epoch: self.epoch,
            created_at_ms: now_ms,
            chunks: self.committed_chunks.clone(),
            state_digest,
        };
        snapshot.verify_digest()?;

        self.latest_checkpoint = snapshot;
        self.wal_records.clear();
        self.wal_records.push(env.clone());
        self.wal_bytes.clear();
        self.wal_bytes.extend_from_slice(&marker_frame);
        self.last_lsn = next_lsn;
        self.last_timestamp_ms = now_ms;
        self.chain_tip_hash = env.chain_hash;
        self.next_checkpoint_id = checkpoint_id.saturating_add(1);
        self.scheduler.record_checkpoint_success(now_ms);

        let remaining_wal_bytes = self.wal_bytes.len();
        let reclaimed_bytes = old_bytes_len
            .saturating_add(marker_frame.len())
            .saturating_sub(remaining_wal_bytes);

        Ok(TruncationReport {
            checkpoint_id,
            truncated_up_to_lsn: next_lsn.saturating_sub(1),
            removed_record_count: old_record_count,
            retained_record_count: self.wal_records.len(),
            reclaimed_bytes,
            remaining_wal_bytes,
        })
    }

    pub fn append_external_envelope(
        &mut self,
        envelope: WalRecordEnvelope,
    ) -> Result<(), AutosaveWalError> {
        if envelope.lsn != self.last_lsn.saturating_add(1) {
            return Err(AutosaveWalError::NonMonotonicLsn {
                previous_lsn: self.last_lsn,
                received_lsn: envelope.lsn,
            });
        }
        if envelope.prev_lsn != self.last_lsn {
            return Err(AutosaveWalError::PrevLsnMismatch {
                required_prev_lsn: self.last_lsn,
                received_prev_lsn: envelope.prev_lsn,
            });
        }
        if envelope.epoch < self.epoch {
            return Err(AutosaveWalError::EpochRegression {
                current_epoch: self.epoch,
                received_epoch: envelope.epoch,
            });
        }
        if envelope.timestamp_ms < self.last_timestamp_ms {
            return Err(AutosaveWalError::TimestampRegression {
                previous_ms: self.last_timestamp_ms,
                received_ms: envelope.timestamp_ms,
            });
        }
        envelope.verify_integrity(self.chain_tip_hash)?;
        let frame = envelope.encode_frame()?;
        self.last_lsn = envelope.lsn;
        self.epoch = envelope.epoch;
        self.last_timestamp_ms = envelope.timestamp_ms;
        self.chain_tip_hash = envelope.chain_hash;
        self.wal_records.push(envelope);
        self.wal_bytes.extend_from_slice(&frame);
        Ok(())
    }

    pub fn audit_integrity(&self) -> Result<IntegrityAuditReport, AutosaveWalError> {
        self.latest_checkpoint.verify_digest()?;
        let policy = RecoveryPolicy {
            allow_torn_tail_rollback: false,
            strict_chain_hash: false,
            max_frame_payload_bytes: self.scheduler.policy().max_frame_payload_bytes,
        };
        let scanned = scan_wal_stream(&self.wal_bytes, &policy)?;
        if scanned.records.len() != self.wal_records.len() {
            return Err(AutosaveWalError::CheckpointConsistencyError {
                detail: format!(
                    "内存日志记录数 {} 与字节流解码记录数 {} 不一致",
                    self.wal_records.len(),
                    scanned.records.len()
                ),
            });
        }
        let mut prev_lsn_opt: Option<u64> = None;
        for rec in &scanned.records {
            if let Some(prev) = prev_lsn_opt {
                if rec.lsn != prev.saturating_add(1) {
                    return Err(AutosaveWalError::NonMonotonicLsn {
                        previous_lsn: prev,
                        received_lsn: rec.lsn,
                    });
                }
            }
            prev_lsn_opt = Some(rec.lsn);
        }
        let state_digest = compute_state_digest(&self.committed_chunks);
        let summary_zh = format!(
            "完整性审计通过：已提交块 {} 个，待刷盘脏块 {} 个，预写日志 {} 条（{} 字节），最新 LSN={}，检查点 LSN={}，状态摘要 0x{:016X}",
            self.committed_chunks.len(),
            self.dirty_chunks.len(),
            self.wal_records.len(),
            self.wal_bytes.len(),
            self.last_lsn,
            self.latest_checkpoint.snapshot_lsn,
            state_digest
        );
        Ok(IntegrityAuditReport {
            wal_record_count: self.wal_records.len(),
            wal_total_bytes: self.wal_bytes.len(),
            committed_chunk_count: self.committed_chunks.len(),
            dirty_chunk_count: self.dirty_chunks.len(),
            last_lsn: self.last_lsn,
            last_checkpoint_lsn: self.latest_checkpoint.snapshot_lsn,
            state_digest,
            chain_tip_hash: self.chain_tip_hash,
            summary_zh,
        })
    }
}

pub fn scan_wal_stream(
    bytes: &[u8],
    policy: &RecoveryPolicy,
) -> Result<StreamScanResult, AutosaveWalError> {
    let mut records = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        match decode_frame_at(bytes, offset, policy.max_frame_payload_bytes) {
            FrameStep::Valid(env, consumed) => {
                offset = offset.saturating_add(consumed);
                records.push(env);
            }
            FrameStep::Torn(reason) => {
                if !policy.allow_torn_tail_rollback {
                    return Err(AutosaveWalError::MidStreamCorruption { offset, reason });
                }
                if has_valid_frame_after(
                    bytes,
                    offset.saturating_add(1),
                    policy.max_frame_payload_bytes,
                ) {
                    return Err(AutosaveWalError::MidStreamCorruption { offset, reason });
                }
                let discarded_tail_bytes = bytes.len().saturating_sub(offset);
                return Ok(StreamScanResult {
                    records,
                    outcome: FrameDecodeOutcome::TornTailRolledBack {
                        valid_byte_offset: offset,
                        discarded_tail_bytes,
                        reason,
                    },
                    valid_byte_offset: offset,
                });
            }
            FrameStep::Fatal(err) => return Err(err),
        }
    }
    Ok(StreamScanResult {
        records,
        outcome: FrameDecodeOutcome::CleanStream,
        valid_byte_offset: offset,
    })
}

fn has_valid_frame_after(bytes: &[u8], start_search: usize, max_payload_bytes: usize) -> bool {
    if start_search >= bytes.len() {
        return false;
    }
    let mut pos = start_search;
    while pos.saturating_add(FRAME_HEADER_LEN) <= bytes.len() {
        if bytes[pos..pos + 4] == WAL_MAGIC {
            if let FrameStep::Valid(_, _) = decode_frame_at(bytes, pos, max_payload_bytes) {
                return true;
            }
        }
        pos = pos.saturating_add(1);
    }
    false
}

pub fn recover_from_wal(
    checkpoint: Option<&CheckpointSnapshot>,
    raw_wal: &[u8],
    policy: &RecoveryPolicy,
) -> Result<RecoveryReport, AutosaveWalError> {
    let base = match checkpoint {
        Some(cp) => {
            cp.verify_digest()?;
            cp.clone()
        }
        None => CheckpointSnapshot::empty(1, 0),
    };
    let scanned = scan_wal_stream(raw_wal, policy)?;
    replay_records_onto(
        base.snapshot_lsn,
        base.snapshot_lsn,
        base.epoch,
        FNV_OFFSET_BASIS,
        base.chunks,
        &scanned.records,
        scanned.outcome,
        policy.strict_chain_hash,
    )
}

pub fn replay_idempotently(
    existing: &RecoveryReport,
    raw_wal: &[u8],
    policy: &RecoveryPolicy,
) -> Result<RecoveryReport, AutosaveWalError> {
    let scanned = scan_wal_stream(raw_wal, policy)?;
    let mut report = replay_records_onto(
        existing.base_checkpoint_lsn,
        existing.recovered_lsn,
        existing.recovered_epoch,
        existing.chain_tip_hash,
        existing.recovered_chunks.clone(),
        &scanned.records,
        scanned.outcome,
        policy.strict_chain_hash,
    )?;
    for tx_id in &existing.committed_tx_ids {
        report.committed_tx_ids.insert(*tx_id);
    }
    for tx_id in &existing.rolled_back_tx_ids {
        report.rolled_back_tx_ids.insert(*tx_id);
    }
    Ok(report)
}

enum StagedMutation {
    Write(ChunkRecord),
    Delete(u64),
}

#[allow(clippy::too_many_arguments)]
fn replay_records_onto(
    base_checkpoint_lsn: u64,
    already_applied_lsn: u64,
    initial_epoch: u64,
    initial_chain_hash: u64,
    mut chunks: BTreeMap<u64, ChunkRecord>,
    records: &[WalRecordEnvelope],
    torn_write_outcome: FrameDecodeOutcome,
    strict_chain_hash: bool,
) -> Result<RecoveryReport, AutosaveWalError> {
    let mut last_seen_lsn: Option<u64> = None;
    let mut last_seen_chain: Option<u64> = None;
    let mut recovered_lsn = already_applied_lsn;
    let mut recovered_epoch = initial_epoch;
    let mut chain_tip_hash = initial_chain_hash;
    let mut replayed_records = 0usize;
    let mut skipped_idempotent_records = 0usize;
    let mut committed_tx_ids = BTreeSet::new();
    let mut rolled_back_tx_ids = BTreeSet::new();
    let mut active_tx_ops: BTreeMap<u64, Vec<StagedMutation>> = BTreeMap::new();

    for rec in records {
        if let Some(prev_lsn) = last_seen_lsn {
            if rec.lsn != prev_lsn.saturating_add(1) {
                return Err(AutosaveWalError::NonMonotonicLsn {
                    previous_lsn: prev_lsn,
                    received_lsn: rec.lsn,
                });
            }
            if rec.prev_lsn != prev_lsn {
                return Err(AutosaveWalError::PrevLsnMismatch {
                    required_prev_lsn: prev_lsn,
                    received_prev_lsn: rec.prev_lsn,
                });
            }
        }
        if let Some(prev_chain) = last_seen_chain {
            if strict_chain_hash {
                rec.verify_integrity(prev_chain)?;
            }
        } else if strict_chain_hash && rec.lsn == 1 {
            rec.verify_integrity(FNV_OFFSET_BASIS)?;
        }
        if rec.epoch < recovered_epoch && rec.lsn > already_applied_lsn {
            return Err(AutosaveWalError::EpochRegression {
                current_epoch: recovered_epoch,
                received_epoch: rec.epoch,
            });
        }
        last_seen_lsn = Some(rec.lsn);
        last_seen_chain = Some(rec.chain_hash);

        if rec.lsn <= already_applied_lsn {
            skipped_idempotent_records = skipped_idempotent_records.saturating_add(1);
            chain_tip_hash = rec.chain_hash;
            continue;
        }

        replayed_records = replayed_records.saturating_add(1);
        recovered_lsn = rec.lsn;
        if rec.epoch > recovered_epoch {
            recovered_epoch = rec.epoch;
        }
        chain_tip_hash = rec.chain_hash;

        match &rec.operation {
            WalOperation::TxBegin { tx_id } => {
                if active_tx_ops.contains_key(tx_id) {
                    return Err(AutosaveWalError::TransactionStateError {
                        tx_id: *tx_id,
                        detail: "检测到重复开启的事务标识".to_string(),
                    });
                }
                active_tx_ops.insert(*tx_id, Vec::new());
            }
            WalOperation::WriteChunk {
                chunk_id,
                domain,
                base_version,
                new_version,
                tx_id,
                payload,
            } => {
                let record = ChunkRecord {
                    chunk_id: *chunk_id,
                    domain: *domain,
                    version: *new_version,
                    last_lsn: rec.lsn,
                    content_hash: compute_fnv1a64(payload),
                    payload: payload.clone(),
                };
                if *tx_id == 0 {
                    apply_direct_write(&mut chunks, *base_version, record)?;
                } else {
                    let staged = active_tx_ops.get_mut(tx_id).ok_or_else(|| {
                        AutosaveWalError::TransactionStateError {
                            tx_id: *tx_id,
                            detail: "写块操作引用了未开启的事务".to_string(),
                        }
                    })?;
                    staged.push(StagedMutation::Write(record));
                }
            }
            WalOperation::DeleteChunk {
                chunk_id,
                base_version,
                tx_id,
                ..
            } => {
                if *tx_id == 0 {
                    apply_direct_delete(&mut chunks, *chunk_id, *base_version)?;
                } else {
                    let staged = active_tx_ops.get_mut(tx_id).ok_or_else(|| {
                        AutosaveWalError::TransactionStateError {
                            tx_id: *tx_id,
                            detail: "删块操作引用了未开启的事务".to_string(),
                        }
                    })?;
                    staged.push(StagedMutation::Delete(*chunk_id));
                }
            }
            WalOperation::TxCommit { tx_id, .. } => {
                let mutations = active_tx_ops.remove(tx_id).ok_or_else(|| {
                    AutosaveWalError::TransactionStateError {
                        tx_id: *tx_id,
                        detail: "提交操作引用了未开启或已结束的事务".to_string(),
                    }
                })?;
                for mutation in mutations {
                    match mutation {
                        StagedMutation::Write(record) => {
                            let skip = match chunks.get(&record.chunk_id) {
                                Some(existing) => existing.last_lsn >= record.last_lsn,
                                None => false,
                            };
                            if !skip {
                                chunks.insert(record.chunk_id, record);
                            }
                        }
                        StagedMutation::Delete(cid) => {
                            chunks.remove(&cid);
                        }
                    }
                }
                committed_tx_ids.insert(*tx_id);
            }
            WalOperation::TxAbort { tx_id } => {
                active_tx_ops.remove(tx_id);
                rolled_back_tx_ids.insert(*tx_id);
            }
            WalOperation::CheckpointMarker {
                checkpoint_id,
                state_digest,
                ..
            } => {
                let current_digest = compute_state_digest(&chunks);
                if active_tx_ops.is_empty() && current_digest != *state_digest {
                    return Err(AutosaveWalError::CheckpointConsistencyError {
                        detail: format!(
                            "重放至检查点 {} 时状态摘要不一致：期望 0x{:016X}，实际 0x{:016X}",
                            checkpoint_id, state_digest, current_digest
                        ),
                    });
                }
            }
        }
    }

    for (uncommitted_tx_id, _) in active_tx_ops {
        rolled_back_tx_ids.insert(uncommitted_tx_id);
    }

    let recovered_state_digest = compute_state_digest(&chunks);
    let torn_desc = match &torn_write_outcome {
        FrameDecodeOutcome::CleanStream => "日志流完整无撕裂帧".to_string(),
        FrameDecodeOutcome::TornTailRolledBack {
            valid_byte_offset,
            discarded_tail_bytes,
            reason,
        } => format!(
            "检测到尾部撕裂帧（{}），已回滚至偏移量 {} 并丢弃 {} 字节",
            reason.label(),
            valid_byte_offset,
            discarded_tail_bytes
        ),
    };
    let summary_zh = format!(
        "崩溃恢复完成：基线检查点 LSN={}，恢复至 LSN={}（纪元 {}），重放 {} 条，幂等跳过 {} 条，提交事务 {} 个，回滚未提交事务 {} 个，{}，恢复块数 {}，摘要 0x{:016X}",
        base_checkpoint_lsn,
        recovered_lsn,
        recovered_epoch,
        replayed_records,
        skipped_idempotent_records,
        committed_tx_ids.len(),
        rolled_back_tx_ids.len(),
        torn_desc,
        chunks.len(),
        recovered_state_digest
    );

    Ok(RecoveryReport {
        base_checkpoint_lsn,
        recovered_lsn,
        recovered_epoch,
        replayed_records,
        skipped_idempotent_records,
        committed_tx_ids,
        rolled_back_tx_ids,
        torn_write_outcome,
        recovered_chunks: chunks,
        recovered_state_digest,
        chain_tip_hash,
        summary_zh,
    })
}

fn apply_direct_write(
    chunks: &mut BTreeMap<u64, ChunkRecord>,
    base_version: u64,
    record: ChunkRecord,
) -> Result<(), AutosaveWalError> {
    if let Some(existing) = chunks.get(&record.chunk_id) {
        if existing.last_lsn >= record.last_lsn {
            return Ok(());
        }
        if existing.version != base_version {
            return Err(AutosaveWalError::VersionConflict {
                chunk_id: record.chunk_id,
                current_version: existing.version,
                base_version,
            });
        }
    } else if base_version != 0 {
        return Err(AutosaveWalError::VersionConflict {
            chunk_id: record.chunk_id,
            current_version: 0,
            base_version,
        });
    }
    chunks.insert(record.chunk_id, record);
    Ok(())
}

fn apply_direct_delete(
    chunks: &mut BTreeMap<u64, ChunkRecord>,
    chunk_id: u64,
    base_version: u64,
) -> Result<(), AutosaveWalError> {
    if let Some(existing) = chunks.get(&chunk_id) {
        if existing.version != base_version {
            return Err(AutosaveWalError::VersionConflict {
                chunk_id,
                current_version: existing.version,
                base_version,
            });
        }
        chunks.remove(&chunk_id);
    }
    Ok(())
}

pub fn compute_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn compute_fnv1a64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn compute_state_digest(chunks: &BTreeMap<u64, ChunkRecord>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for (chunk_id, rec) in chunks {
        hash = fnv_mix_bytes(hash, &chunk_id.to_le_bytes());
        hash = fnv_mix_bytes(hash, &[rec.domain.as_u8()]);
        hash = fnv_mix_bytes(hash, &rec.version.to_le_bytes());
        hash = fnv_mix_bytes(hash, &rec.content_hash.to_le_bytes());
        let len_u64 = rec.payload.len() as u64;
        hash = fnv_mix_bytes(hash, &len_u64.to_le_bytes());
    }
    hash
}

fn fnv_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_record_crc32(
    format_version: u16,
    lsn: u64,
    prev_lsn: u64,
    epoch: u64,
    timestamp_ms: u64,
    payload_len: u32,
    body: &[u8],
) -> u32 {
    let mut buf = Vec::with_capacity(38 + body.len());
    buf.extend_from_slice(&format_version.to_le_bytes());
    buf.extend_from_slice(&lsn.to_le_bytes());
    buf.extend_from_slice(&prev_lsn.to_le_bytes());
    buf.extend_from_slice(&epoch.to_le_bytes());
    buf.extend_from_slice(&timestamp_ms.to_le_bytes());
    buf.extend_from_slice(&payload_len.to_le_bytes());
    buf.extend_from_slice(body);
    compute_crc32(&buf)
}

#[allow(clippy::too_many_arguments)]
fn compute_chain_hash(
    prev_chain_hash: u64,
    format_version: u16,
    lsn: u64,
    prev_lsn: u64,
    epoch: u64,
    timestamp_ms: u64,
    payload_len: u32,
    crc32: u32,
) -> u64 {
    let mut hash = prev_chain_hash;
    hash = fnv_mix_bytes(hash, &format_version.to_le_bytes());
    hash = fnv_mix_bytes(hash, &lsn.to_le_bytes());
    hash = fnv_mix_bytes(hash, &prev_lsn.to_le_bytes());
    hash = fnv_mix_bytes(hash, &epoch.to_le_bytes());
    hash = fnv_mix_bytes(hash, &timestamp_ms.to_le_bytes());
    hash = fnv_mix_bytes(hash, &payload_len.to_le_bytes());
    hash = fnv_mix_bytes(hash, &crc32.to_le_bytes());
    hash
}

fn read_le_u32(slice: &[u8]) -> u32 {
    u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

fn read_le_u64(slice: &[u8]) -> u64 {
    u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ])
}

fn read_u8(bytes: &[u8], cursor: &mut usize, frame_offset: usize) -> Result<u8, AutosaveWalError> {
    if *cursor >= bytes.len() {
        return Err(AutosaveWalError::InvalidFrameFormat {
            offset: frame_offset,
            detail: "日志载荷字节提前结束".to_string(),
        });
    }
    let val = bytes[*cursor];
    *cursor = cursor.saturating_add(1);
    Ok(val)
}

fn read_u32(
    bytes: &[u8],
    cursor: &mut usize,
    frame_offset: usize,
) -> Result<u32, AutosaveWalError> {
    let end = cursor.saturating_add(4);
    if end > bytes.len() {
        return Err(AutosaveWalError::InvalidFrameFormat {
            offset: frame_offset,
            detail: "日志载荷缺少 4 字节整数".to_string(),
        });
    }
    let val = read_le_u32(&bytes[*cursor..end]);
    *cursor = end;
    Ok(val)
}

fn read_u64(
    bytes: &[u8],
    cursor: &mut usize,
    frame_offset: usize,
) -> Result<u64, AutosaveWalError> {
    let end = cursor.saturating_add(8);
    if end > bytes.len() {
        return Err(AutosaveWalError::InvalidFrameFormat {
            offset: frame_offset,
            detail: "日志载荷缺少 8 字节整数".to_string(),
        });
    }
    let val = read_le_u64(&bytes[*cursor..end]);
    *cursor = end;
    Ok(val)
}

#[cfg(test)]
mod tests;
