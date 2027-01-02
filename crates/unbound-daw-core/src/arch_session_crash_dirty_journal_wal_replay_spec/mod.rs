use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const WAL_MAGIC: [u8; 4] = *b"UWJL";
const WAL_FORMAT_VERSION: u16 = 1;
const FRAME_HEADER_LEN: usize = 32;
const DEFAULT_MAX_FRAME_PAYLOAD_BYTES: usize = 1024 * 1024;
const DEFAULT_MAX_FRAMES_PER_REPLAY: usize = 100_000;
const DEFAULT_MAX_QUARANTINE_ITEMS: usize = 4_096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WalFrameKind {
    SessionCheckpoint,
    TrackMutation,
    ClipMutation,
    AutomationPoint,
    MixerParameter,
    CommitBarrier,
}

impl WalFrameKind {
    pub fn to_code(self) -> u16 {
        match self {
            Self::SessionCheckpoint => 1,
            Self::TrackMutation => 2,
            Self::ClipMutation => 3,
            Self::AutomationPoint => 4,
            Self::MixerParameter => 5,
            Self::CommitBarrier => 6,
        }
    }

    pub fn from_code(code: u16) -> Option<Self> {
        match code {
            1 => Some(Self::SessionCheckpoint),
            2 => Some(Self::TrackMutation),
            3 => Some(Self::ClipMutation),
            4 => Some(Self::AutomationPoint),
            5 => Some(Self::MixerParameter),
            6 => Some(Self::CommitBarrier),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SessionCheckpoint => "会话检查点",
            Self::TrackMutation => "轨道变更",
            Self::ClipMutation => "片段变更",
            Self::AutomationPoint => "自动化包络点",
            Self::MixerParameter => "混音器参数",
            Self::CommitBarrier => "提交屏障",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrameHeader {
    pub version: u16,
    pub kind: WalFrameKind,
    pub lsn: u64,
    pub payload_len: u32,
    pub flags: u32,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub header: WalFrameHeader,
    pub payload: Vec<u8>,
}

impl WalFrame {
    pub fn new(
        kind: WalFrameKind,
        lsn: u64,
        flags: u32,
        payload: Vec<u8>,
    ) -> Result<Self, WalReplayError> {
        let payload_len =
            u32::try_from(payload.len()).map_err(|_| WalReplayError::PayloadTooLarge {
                offset: 0,
                declared_len: payload.len(),
                max_len: usize::from(u16::MAX),
            })?;
        let checksum = compute_frame_checksum(
            WAL_FORMAT_VERSION,
            kind.to_code(),
            lsn,
            payload_len,
            flags,
            &payload,
        );
        Ok(Self {
            header: WalFrameHeader {
                version: WAL_FORMAT_VERSION,
                kind,
                lsn,
                payload_len,
                flags,
                checksum,
            },
            payload,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, WalReplayError> {
        let actual_len =
            u32::try_from(self.payload.len()).map_err(|_| WalReplayError::PayloadTooLarge {
                offset: 0,
                declared_len: self.payload.len(),
                max_len: u32::MAX as usize,
            })?;
        if actual_len != self.header.payload_len {
            return Err(WalReplayError::CorruptFrameRejected {
                offset: 0,
                reason: format!(
                    "帧头声明载荷长度 {} 与实际载荷长度 {} 不一致",
                    self.header.payload_len, actual_len
                ),
            });
        }
        let mut buf = Vec::with_capacity(FRAME_HEADER_LEN + self.payload.len());
        buf.extend_from_slice(&WAL_MAGIC);
        buf.extend_from_slice(&self.header.version.to_le_bytes());
        buf.extend_from_slice(&self.header.kind.to_code().to_le_bytes());
        buf.extend_from_slice(&self.header.lsn.to_le_bytes());
        buf.extend_from_slice(&self.header.payload_len.to_le_bytes());
        buf.extend_from_slice(&self.header.flags.to_le_bytes());
        buf.extend_from_slice(&self.header.checksum.to_le_bytes());
        buf.extend_from_slice(&self.payload);
        Ok(buf)
    }

    pub fn idempotent_key(&self) -> u64 {
        let mut state = FNV_OFFSET_BASIS;
        state = fnv1a_update(state, &self.header.lsn.to_le_bytes());
        state = fnv1a_update(state, &self.header.kind.to_code().to_le_bytes());
        state = fnv1a_update(state, &self.header.checksum.to_le_bytes());
        state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalReplayPolicy {
    pub max_frame_payload_bytes: usize,
    pub max_frames_per_replay: usize,
    pub max_quarantine_items: usize,
    pub allow_lsn_gap: bool,
    pub truncate_partial_tail: bool,
    pub quarantine_corrupt_frames: bool,
    pub strict_monotonic_lsn: bool,
}

impl Default for WalReplayPolicy {
    fn default() -> Self {
        Self {
            max_frame_payload_bytes: DEFAULT_MAX_FRAME_PAYLOAD_BYTES,
            max_frames_per_replay: DEFAULT_MAX_FRAMES_PER_REPLAY,
            max_quarantine_items: DEFAULT_MAX_QUARANTINE_ITEMS,
            allow_lsn_gap: true,
            truncate_partial_tail: true,
            quarantine_corrupt_frames: true,
            strict_monotonic_lsn: true,
        }
    }
}

impl WalReplayPolicy {
    pub fn validate(&self) -> Result<(), WalReplayError> {
        if self.max_frame_payload_bytes == 0 {
            return Err(WalReplayError::InvalidPolicy(
                "最大单帧载荷字节数必须大于 0".to_string(),
            ));
        }
        if self.max_frames_per_replay == 0 {
            return Err(WalReplayError::InvalidPolicy(
                "单次重放最大帧数必须大于 0".to_string(),
            ));
        }
        if self.max_quarantine_items == 0 {
            return Err(WalReplayError::InvalidPolicy(
                "最大隔离记录数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalReplayError {
    InvalidPolicy(String),
    FrameLimitExceeded {
        max_frames: usize,
    },
    PayloadTooLarge {
        offset: usize,
        declared_len: usize,
        max_len: usize,
    },
    InvalidMagic {
        offset: usize,
    },
    UnsupportedVersion {
        offset: usize,
        version: u16,
    },
    UnknownFrameKind {
        offset: usize,
        kind_code: u16,
    },
    ChecksumMismatch {
        offset: usize,
        lsn: u64,
        expected: u64,
        actual: u64,
    },
    LsnRegression {
        offset: usize,
        prev_lsn: u64,
        current_lsn: u64,
    },
    LsnDuplicate {
        offset: usize,
        lsn: u64,
    },
    LsnGap {
        offset: usize,
        expected_lsn: u64,
        actual_lsn: u64,
    },
    PartialTailFrame {
        offset: usize,
        remaining_bytes: usize,
        required_bytes: usize,
    },
    QuarantineLimitExceeded {
        max_items: usize,
    },
    CorruptFrameRejected {
        offset: usize,
        reason: String,
    },
}

impl fmt::Display for WalReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(reason) => write!(f, "重放策略无效：{reason}"),
            Self::FrameLimitExceeded { max_frames } => {
                write!(f, "重放帧数超出上限（最大允许 {max_frames} 帧）")
            }
            Self::PayloadTooLarge {
                offset,
                declared_len,
                max_len,
            } => write!(
                f,
                "偏移 {offset} 处帧载荷过大：声明 {declared_len} 字节，超出上限 {max_len} 字节"
            ),
            Self::InvalidMagic { offset } => {
                write!(f, "偏移 {offset} 处帧魔数无效")
            }
            Self::UnsupportedVersion { offset, version } => {
                write!(f, "偏移 {offset} 处帧格式版本 {version} 不受支持")
            }
            Self::UnknownFrameKind { offset, kind_code } => {
                write!(f, "偏移 {offset} 处存在未知帧类型编码 {kind_code}")
            }
            Self::ChecksumMismatch {
                offset,
                lsn,
                expected,
                actual,
            } => write!(
                f,
                "偏移 {offset} 处（序列号 {lsn}）校验和不匹配：期望 {expected:#x}，实际 {actual:#x}"
            ),
            Self::LsnRegression {
                offset,
                prev_lsn,
                current_lsn,
            } => write!(
                f,
                "偏移 {offset} 处日志序列号发生回退：前序 {prev_lsn}，当前 {current_lsn}"
            ),
            Self::LsnDuplicate { offset, lsn } => {
                write!(f, "偏移 {offset} 处检测到重复日志序列号 {lsn}")
            }
            Self::LsnGap {
                offset,
                expected_lsn,
                actual_lsn,
            } => write!(
                f,
                "偏移 {offset} 处日志序列号出现断层：期望 {expected_lsn}，实际 {actual_lsn}"
            ),
            Self::PartialTailFrame {
                offset,
                remaining_bytes,
                required_bytes,
            } => write!(
                f,
                "偏移 {offset} 处存在尾部半写帧：剩余 {remaining_bytes} 字节，需要 {required_bytes} 字节"
            ),
            Self::QuarantineLimitExceeded { max_items } => {
                write!(f, "损坏帧隔离数量超出上限（最大允许 {max_items} 条）")
            }
            Self::CorruptFrameRejected { offset, reason } => {
                write!(f, "偏移 {offset} 处损坏帧被拒绝：{reason}")
            }
        }
    }
}

impl std::error::Error for WalReplayError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineReason {
    InvalidMagic,
    UnsupportedVersion { version: u16 },
    UnknownFrameKind { kind_code: u16 },
    PayloadTooLarge { declared_len: usize, max_len: usize },
    ChecksumMismatch { expected: u64, actual: u64 },
    LsnRegression { prev_lsn: u64, current_lsn: u64 },
    LsnDuplicate { lsn: u64 },
    LsnGap { expected_lsn: u64, actual_lsn: u64 },
}

impl fmt::Display for QuarantineReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "帧魔数校验失败"),
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的帧格式版本 {version}")
            }
            Self::UnknownFrameKind { kind_code } => {
                write!(f, "未知帧类型编码 {kind_code}")
            }
            Self::PayloadTooLarge {
                declared_len,
                max_len,
            } => write!(
                f,
                "帧载荷声明长度 {declared_len} 字节超过上限 {max_len} 字节"
            ),
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "校验和不匹配（期望 {expected:#x}，实际 {actual:#x}）")
            }
            Self::LsnRegression {
                prev_lsn,
                current_lsn,
            } => write!(f, "序列号回退（前序 {prev_lsn}，当前 {current_lsn}）"),
            Self::LsnDuplicate { lsn } => write!(f, "序列号重复（{lsn}）"),
            Self::LsnGap {
                expected_lsn,
                actual_lsn,
            } => write!(f, "序列号断层（期望 {expected_lsn}，实际 {actual_lsn}）"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedFrame {
    pub byte_offset: usize,
    pub frame_len: usize,
    pub lsn_hint: Option<u64>,
    pub reason: QuarantineReason,
    pub raw_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedWalRecord {
    pub byte_offset: usize,
    pub lsn: u64,
    pub kind: WalFrameKind,
    pub payload_len: usize,
    pub checksum: u64,
    pub idempotent_key: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailTruncationInfo {
    pub truncate_at_offset: usize,
    pub discarded_bytes: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryHealthStatus {
    Clean,
    RecoveredWithTailTruncation,
    RecoveredWithQuarantine,
    RecoveredDegraded,
}

impl fmt::Display for RecoveryHealthStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clean => write!(f, "完整洁净恢复"),
            Self::RecoveredWithTailTruncation => write!(f, "已安全截断尾部半写帧并完成恢复"),
            Self::RecoveredWithQuarantine => write!(f, "已隔离损坏帧并完成恢复"),
            Self::RecoveredDegraded => write!(f, "已同时截断尾部半写帧并隔离损坏帧（降级恢复）"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecoveryReport {
    pub base_committed_lsn: u64,
    pub final_committed_lsn: u64,
    pub total_input_bytes: usize,
    pub scanned_frames: usize,
    pub applied_records: Vec<AppliedWalRecord>,
    pub skipped_idempotent_lsns: Vec<u64>,
    pub quarantined_frames: Vec<QuarantinedFrame>,
    pub tail_truncation: Option<TailTruncationInfo>,
    pub health_status: RecoveryHealthStatus,
    pub kind_counts: BTreeMap<u16, usize>,
}

impl WalRecoveryReport {
    pub fn summary_line(&self) -> String {
        format!(
            "恢复状态：{}；基线序列号={}；最终序列号={}；扫描帧数={}；应用={}；幂等跳过={}；隔离={}；尾部截断={}字节",
            self.health_status,
            self.base_committed_lsn,
            self.final_committed_lsn,
            self.scanned_frames,
            self.applied_records.len(),
            self.skipped_idempotent_lsns.len(),
            self.quarantined_frames.len(),
            self.tail_truncation
                .as_ref()
                .map_or(0, |info| info.discarded_bytes)
        )
    }
}

pub struct WalReplayEngine {
    committed_lsn: u64,
    seen_lsns: BTreeSet<u64>,
    policy: WalReplayPolicy,
}

impl WalReplayEngine {
    pub fn new(base_committed_lsn: u64, policy: WalReplayPolicy) -> Result<Self, WalReplayError> {
        policy.validate()?;
        Ok(Self {
            committed_lsn: base_committed_lsn,
            seen_lsns: BTreeSet::new(),
            policy,
        })
    }

    pub fn committed_lsn(&self) -> u64 {
        self.committed_lsn
    }

    pub fn has_seen_lsn(&self, lsn: u64) -> bool {
        self.seen_lsns.contains(&lsn)
    }

    pub fn reset_to_watermark(&mut self, watermark: u64) {
        self.committed_lsn = watermark;
        self.seen_lsns.clear();
    }

    pub fn replay_bytes(&mut self, bytes: &[u8]) -> Result<WalRecoveryReport, WalReplayError> {
        let base_committed_lsn = self.committed_lsn;
        let mut applied_records = Vec::new();
        let mut skipped_idempotent_lsns = Vec::new();
        let mut quarantined_frames = Vec::new();
        let mut kind_counts: BTreeMap<u16, usize> = BTreeMap::new();
        let mut tail_truncation: Option<TailTruncationInfo> = None;
        let mut scanned_frames: usize = 0;
        let mut offset: usize = 0;
        let mut prev_valid_lsn: Option<u64> = if base_committed_lsn > 0 {
            Some(base_committed_lsn)
        } else {
            None
        };

        while offset < bytes.len() {
            if scanned_frames >= self.policy.max_frames_per_replay {
                return Err(WalReplayError::FrameLimitExceeded {
                    max_frames: self.policy.max_frames_per_replay,
                });
            }

            let remaining = bytes.len() - offset;
            if remaining < FRAME_HEADER_LEN {
                if self.policy.truncate_partial_tail {
                    tail_truncation = Some(TailTruncationInfo {
                        truncate_at_offset: offset,
                        discarded_bytes: remaining,
                        reason: format!(
                            "尾部剩余 {remaining} 字节不足以构成完整帧头（需要 {FRAME_HEADER_LEN} 字节）"
                        ),
                    });
                    break;
                }
                return Err(WalReplayError::PartialTailFrame {
                    offset,
                    remaining_bytes: remaining,
                    required_bytes: FRAME_HEADER_LEN,
                });
            }

            let magic = &bytes[offset..offset + 4];
            if magic != WAL_MAGIC {
                if !self.policy.quarantine_corrupt_frames {
                    return Err(WalReplayError::InvalidMagic { offset });
                }
                let next_offset = resync_to_next_magic(bytes, offset + 1).unwrap_or(bytes.len());
                let span = &bytes[offset..next_offset];
                push_quarantine(
                    &mut quarantined_frames,
                    self.policy.max_quarantine_items,
                    QuarantinedFrame {
                        byte_offset: offset,
                        frame_len: span.len(),
                        lsn_hint: None,
                        reason: QuarantineReason::InvalidMagic,
                        raw_digest: fnv1a_hash(span),
                    },
                )?;
                offset = next_offset;
                scanned_frames += 1;
                continue;
            }

            let version = read_u16_le(bytes, offset + 4);
            let kind_code = read_u16_le(bytes, offset + 6);
            let lsn = read_u64_le(bytes, offset + 8);
            let payload_len_u32 = read_u32_le(bytes, offset + 16);
            let flags = read_u32_le(bytes, offset + 20);
            let stored_checksum = read_u64_le(bytes, offset + 24);
            let payload_len = payload_len_u32 as usize;

            if version != WAL_FORMAT_VERSION {
                if !self.policy.quarantine_corrupt_frames {
                    return Err(WalReplayError::UnsupportedVersion { offset, version });
                }
                let skip_end = compute_quarantine_end(
                    bytes,
                    offset,
                    payload_len,
                    self.policy.max_frame_payload_bytes,
                );
                let span = &bytes[offset..skip_end];
                push_quarantine(
                    &mut quarantined_frames,
                    self.policy.max_quarantine_items,
                    QuarantinedFrame {
                        byte_offset: offset,
                        frame_len: span.len(),
                        lsn_hint: Some(lsn),
                        reason: QuarantineReason::UnsupportedVersion { version },
                        raw_digest: fnv1a_hash(span),
                    },
                )?;
                offset = skip_end;
                scanned_frames += 1;
                continue;
            }

            if payload_len > self.policy.max_frame_payload_bytes {
                if !self.policy.quarantine_corrupt_frames {
                    return Err(WalReplayError::PayloadTooLarge {
                        offset,
                        declared_len: payload_len,
                        max_len: self.policy.max_frame_payload_bytes,
                    });
                }
                let next_offset = resync_to_next_magic(bytes, offset + 1).unwrap_or(bytes.len());
                let span = &bytes[offset..next_offset];
                push_quarantine(
                    &mut quarantined_frames,
                    self.policy.max_quarantine_items,
                    QuarantinedFrame {
                        byte_offset: offset,
                        frame_len: span.len(),
                        lsn_hint: Some(lsn),
                        reason: QuarantineReason::PayloadTooLarge {
                            declared_len: payload_len,
                            max_len: self.policy.max_frame_payload_bytes,
                        },
                        raw_digest: fnv1a_hash(span),
                    },
                )?;
                offset = next_offset;
                scanned_frames += 1;
                continue;
            }

            let total_frame_len = FRAME_HEADER_LEN.saturating_add(payload_len);
            if remaining < total_frame_len {
                if self.policy.truncate_partial_tail {
                    tail_truncation = Some(TailTruncationInfo {
                        truncate_at_offset: offset,
                        discarded_bytes: remaining,
                        reason: format!(
                            "尾部帧载荷不完整：剩余 {remaining} 字节，完整帧需要 {total_frame_len} 字节"
                        ),
                    });
                    break;
                }
                return Err(WalReplayError::PartialTailFrame {
                    offset,
                    remaining_bytes: remaining,
                    required_bytes: total_frame_len,
                });
            }

            let payload = &bytes[offset + FRAME_HEADER_LEN..offset + total_frame_len];
            let frame_slice = &bytes[offset..offset + total_frame_len];
            scanned_frames += 1;

            let Some(kind) = WalFrameKind::from_code(kind_code) else {
                if !self.policy.quarantine_corrupt_frames {
                    return Err(WalReplayError::UnknownFrameKind { offset, kind_code });
                }
                push_quarantine(
                    &mut quarantined_frames,
                    self.policy.max_quarantine_items,
                    QuarantinedFrame {
                        byte_offset: offset,
                        frame_len: total_frame_len,
                        lsn_hint: Some(lsn),
                        reason: QuarantineReason::UnknownFrameKind { kind_code },
                        raw_digest: fnv1a_hash(frame_slice),
                    },
                )?;
                offset += total_frame_len;
                continue;
            };

            let computed_checksum =
                compute_frame_checksum(version, kind_code, lsn, payload_len_u32, flags, payload);
            if computed_checksum != stored_checksum {
                if !self.policy.quarantine_corrupt_frames {
                    return Err(WalReplayError::ChecksumMismatch {
                        offset,
                        lsn,
                        expected: stored_checksum,
                        actual: computed_checksum,
                    });
                }
                push_quarantine(
                    &mut quarantined_frames,
                    self.policy.max_quarantine_items,
                    QuarantinedFrame {
                        byte_offset: offset,
                        frame_len: total_frame_len,
                        lsn_hint: Some(lsn),
                        reason: QuarantineReason::ChecksumMismatch {
                            expected: stored_checksum,
                            actual: computed_checksum,
                        },
                        raw_digest: fnv1a_hash(frame_slice),
                    },
                )?;
                offset += total_frame_len;
                continue;
            }

            if lsn <= base_committed_lsn || self.seen_lsns.contains(&lsn) {
                if let Some(prev) = prev_valid_lsn {
                    if lsn < prev && self.policy.strict_monotonic_lsn && lsn > base_committed_lsn {
                        if !self.policy.quarantine_corrupt_frames {
                            return Err(WalReplayError::LsnRegression {
                                offset,
                                prev_lsn: prev,
                                current_lsn: lsn,
                            });
                        }
                        push_quarantine(
                            &mut quarantined_frames,
                            self.policy.max_quarantine_items,
                            QuarantinedFrame {
                                byte_offset: offset,
                                frame_len: total_frame_len,
                                lsn_hint: Some(lsn),
                                reason: QuarantineReason::LsnRegression {
                                    prev_lsn: prev,
                                    current_lsn: lsn,
                                },
                                raw_digest: fnv1a_hash(frame_slice),
                            },
                        )?;
                        offset += total_frame_len;
                        continue;
                    }
                }
                skipped_idempotent_lsns.push(lsn);
                offset += total_frame_len;
                continue;
            }

            if let Some(prev) = prev_valid_lsn {
                if lsn == prev {
                    if !self.policy.quarantine_corrupt_frames {
                        return Err(WalReplayError::LsnDuplicate { offset, lsn });
                    }
                    push_quarantine(
                        &mut quarantined_frames,
                        self.policy.max_quarantine_items,
                        QuarantinedFrame {
                            byte_offset: offset,
                            frame_len: total_frame_len,
                            lsn_hint: Some(lsn),
                            reason: QuarantineReason::LsnDuplicate { lsn },
                            raw_digest: fnv1a_hash(frame_slice),
                        },
                    )?;
                    offset += total_frame_len;
                    continue;
                }
                if lsn < prev && self.policy.strict_monotonic_lsn {
                    if !self.policy.quarantine_corrupt_frames {
                        return Err(WalReplayError::LsnRegression {
                            offset,
                            prev_lsn: prev,
                            current_lsn: lsn,
                        });
                    }
                    push_quarantine(
                        &mut quarantined_frames,
                        self.policy.max_quarantine_items,
                        QuarantinedFrame {
                            byte_offset: offset,
                            frame_len: total_frame_len,
                            lsn_hint: Some(lsn),
                            reason: QuarantineReason::LsnRegression {
                                prev_lsn: prev,
                                current_lsn: lsn,
                            },
                            raw_digest: fnv1a_hash(frame_slice),
                        },
                    )?;
                    offset += total_frame_len;
                    continue;
                }
                if !self.policy.allow_lsn_gap && lsn > prev.saturating_add(1) {
                    let expected_lsn = prev.saturating_add(1);
                    if !self.policy.quarantine_corrupt_frames {
                        return Err(WalReplayError::LsnGap {
                            offset,
                            expected_lsn,
                            actual_lsn: lsn,
                        });
                    }
                    push_quarantine(
                        &mut quarantined_frames,
                        self.policy.max_quarantine_items,
                        QuarantinedFrame {
                            byte_offset: offset,
                            frame_len: total_frame_len,
                            lsn_hint: Some(lsn),
                            reason: QuarantineReason::LsnGap {
                                expected_lsn,
                                actual_lsn: lsn,
                            },
                            raw_digest: fnv1a_hash(frame_slice),
                        },
                    )?;
                    offset += total_frame_len;
                    continue;
                }
            }

            let idempotent_key = {
                let mut state = FNV_OFFSET_BASIS;
                state = fnv1a_update(state, &lsn.to_le_bytes());
                state = fnv1a_update(state, &kind_code.to_le_bytes());
                state = fnv1a_update(state, &stored_checksum.to_le_bytes());
                state
            };

            self.seen_lsns.insert(lsn);
            if lsn > self.committed_lsn {
                self.committed_lsn = lsn;
            }
            prev_valid_lsn = Some(lsn);
            *kind_counts.entry(kind_code).or_insert(0) += 1;

            applied_records.push(AppliedWalRecord {
                byte_offset: offset,
                lsn,
                kind,
                payload_len,
                checksum: stored_checksum,
                idempotent_key,
            });
            offset += total_frame_len;
        }

        let health_status = match (tail_truncation.is_some(), !quarantined_frames.is_empty()) {
            (false, false) => RecoveryHealthStatus::Clean,
            (true, false) => RecoveryHealthStatus::RecoveredWithTailTruncation,
            (false, true) => RecoveryHealthStatus::RecoveredWithQuarantine,
            (true, true) => RecoveryHealthStatus::RecoveredDegraded,
        };

        Ok(WalRecoveryReport {
            base_committed_lsn,
            final_committed_lsn: self.committed_lsn,
            total_input_bytes: bytes.len(),
            scanned_frames,
            applied_records,
            skipped_idempotent_lsns,
            quarantined_frames,
            tail_truncation,
            health_status,
            kind_counts,
        })
    }

    pub fn replay_frames(
        &mut self,
        frames: &[WalFrame],
    ) -> Result<WalRecoveryReport, WalReplayError> {
        let encoded = encode_journal(frames)?;
        self.replay_bytes(&encoded)
    }
}

pub fn encode_journal(frames: &[WalFrame]) -> Result<Vec<u8>, WalReplayError> {
    let mut output = Vec::new();
    for frame in frames {
        let encoded = frame.encode()?;
        output.extend_from_slice(&encoded);
    }
    Ok(output)
}

pub fn compute_frame_checksum(
    version: u16,
    kind_code: u16,
    lsn: u64,
    payload_len: u32,
    flags: u32,
    payload: &[u8],
) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    state = fnv1a_update(state, &WAL_MAGIC);
    state = fnv1a_update(state, &version.to_le_bytes());
    state = fnv1a_update(state, &kind_code.to_le_bytes());
    state = fnv1a_update(state, &lsn.to_le_bytes());
    state = fnv1a_update(state, &payload_len.to_le_bytes());
    state = fnv1a_update(state, &flags.to_le_bytes());
    fnv1a_update(state, payload)
}

pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, bytes)
}

fn fnv1a_update(mut state: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        state ^= u64::from(byte);
        state = state.wrapping_mul(FNV_PRIME);
    }
    state
}

fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

fn resync_to_next_magic(bytes: &[u8], start: usize) -> Option<usize> {
    if start + 4 > bytes.len() {
        return None;
    }
    for idx in start..=bytes.len() - 4 {
        if &bytes[idx..idx + 4] == WAL_MAGIC {
            return Some(idx);
        }
    }
    None
}

fn compute_quarantine_end(
    bytes: &[u8],
    offset: usize,
    declared_payload_len: usize,
    max_payload_len: usize,
) -> usize {
    if declared_payload_len <= max_payload_len {
        let candidate = offset
            .saturating_add(FRAME_HEADER_LEN)
            .saturating_add(declared_payload_len);
        if candidate <= bytes.len() {
            return candidate;
        }
    }
    resync_to_next_magic(bytes, offset + 1).unwrap_or(bytes.len())
}

fn push_quarantine(
    list: &mut Vec<QuarantinedFrame>,
    max_items: usize,
    item: QuarantinedFrame,
) -> Result<(), WalReplayError> {
    if list.len() >= max_items {
        return Err(WalReplayError::QuarantineLimitExceeded { max_items });
    }
    list.push(item);
    Ok(())
}

#[cfg(test)]
mod tests;
