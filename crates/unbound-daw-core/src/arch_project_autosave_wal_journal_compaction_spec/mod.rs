use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const WAL_FRAME_MAGIC: u32 = 0x5557_414C;
const WAL_FORMAT_VERSION: u16 = 1;
const WAL_FRAME_HEADER_BYTES: usize = 44;
const SNAPSHOT_MAGIC: u32 = 0x5553_4E50;
const SNAPSHOT_HEADER_BYTES: usize = 40;
const MANIFEST_MAGIC: u32 = 0x554D_4E46;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const CRC32_POLY: u32 = 0xEDB8_8320;
const FLAG_CHECKPOINT_BARRIER: u16 = 0x0001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    Crc32,
    Fnv1a64,
    DualCrc32AndFnv1a64,
}

impl ChecksumAlgorithm {
    pub fn to_u8(self) -> u8 {
        match self {
            Self::Crc32 => 1,
            Self::Fnv1a64 => 2,
            Self::DualCrc32AndFnv1a64 => 3,
        }
    }

    pub fn from_u8(raw: u8) -> Result<Self, WalError> {
        match raw {
            1 => Ok(Self::Crc32),
            2 => Ok(Self::Fnv1a64),
            3 => Ok(Self::DualCrc32AndFnv1a64),
            _ => Err(WalError::PayloadDecodeFailed(format!(
                "不支持的校验算法标识：{raw}"
            ))),
        }
    }
}

pub fn compute_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

pub fn compute_fnv1a64(data: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalError {
    InvalidConfig(String),
    ReadOnlyDegraded(String),
    NonMonotonicLsn {
        last_lsn: u64,
        attempted_lsn: u64,
    },
    PayloadEncodeFailed(String),
    PayloadDecodeFailed(String),
    CorruptedFrame {
        segment_id: u64,
        offset: usize,
        detail: String,
    },
    ChecksumMismatch {
        segment_id: u64,
        lsn: u64,
        detail: String,
    },
    ManifestUnavailable(String),
    SnapshotCorrupted(String),
    CompactionStateInvalid(String),
    StorageWriteFailure(String),
}

impl fmt::Display for WalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "预写日志配置无效：{msg}"),
            Self::ReadOnlyDegraded(msg) => write!(f, "引擎已处于只读安全降级模式：{msg}"),
            Self::NonMonotonicLsn {
                last_lsn,
                attempted_lsn,
            } => write!(
                f,
                "日志序列号未严格单调递增：上一个序列号为 {last_lsn}，尝试写入 {attempted_lsn}"
            ),
            Self::PayloadEncodeFailed(msg) => write!(f, "日志载荷编码失败：{msg}"),
            Self::PayloadDecodeFailed(msg) => write!(f, "日志载荷解码失败：{msg}"),
            Self::CorruptedFrame {
                segment_id,
                offset,
                detail,
            } => write!(
                f,
                "日志段 {segment_id} 偏移 {offset} 处帧结构损坏：{detail}"
            ),
            Self::ChecksumMismatch {
                segment_id,
                lsn,
                detail,
            } => write!(
                f,
                "日志段 {segment_id} 序列号 {lsn} 完整性校验失败：{detail}"
            ),
            Self::ManifestUnavailable(msg) => write!(f, "双缓冲清单不可用：{msg}"),
            Self::SnapshotCorrupted(msg) => write!(f, "检查点快照损坏：{msg}"),
            Self::CompactionStateInvalid(msg) => write!(f, "检查点压缩状态非法：{msg}"),
            Self::StorageWriteFailure(msg) => write!(f, "持久化写入失败：{msg}"),
        }
    }
}

impl std::error::Error for WalError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalJournalConfig {
    pub max_segment_bytes: usize,
    pub compaction_frame_threshold: usize,
    pub compaction_byte_threshold: usize,
    pub retained_segment_limit: usize,
    pub max_reclaimable_segments: usize,
    pub checksum_algorithm: ChecksumAlgorithm,
}

impl Default for WalJournalConfig {
    fn default() -> Self {
        Self {
            max_segment_bytes: 4096,
            compaction_frame_threshold: 64,
            compaction_byte_threshold: 16384,
            retained_segment_limit: 1,
            max_reclaimable_segments: 4,
            checksum_algorithm: ChecksumAlgorithm::DualCrc32AndFnv1a64,
        }
    }
}

impl WalJournalConfig {
    pub fn validate(&self) -> Result<(), WalError> {
        if self.max_segment_bytes < WAL_FRAME_HEADER_BYTES + 16 {
            return Err(WalError::InvalidConfig(
                "单段最大字节数过小，至少需容纳完整帧头与有效载荷".to_string(),
            ));
        }
        if self.compaction_frame_threshold == 0 {
            return Err(WalError::InvalidConfig(
                "压缩触发增量帧数阈值必须大于零".to_string(),
            ));
        }
        if self.compaction_byte_threshold == 0 {
            return Err(WalError::InvalidConfig(
                "压缩触发增量字节阈值必须大于零".to_string(),
            ));
        }
        if self.max_reclaimable_segments == 0 {
            return Err(WalError::InvalidConfig(
                "可回收旧段数量阈值必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectClip {
    pub clip_id: u64,
    pub track_id: u32,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub payload_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectMutationOp {
    SetTempoMillibpm { millibpm: u32 },
    SetTrackGainMillidb { track_id: u32, gain_millidb: i32 },
    SetTrackMute { track_id: u32, muted: bool },
    UpsertClip(ProjectClip),
    RemoveClip { clip_id: u64 },
    SetProjectProperty { key: String, value: String },
    CheckpointBarrier { checkpoint_id: u64 },
}

impl ProjectMutationOp {
    pub fn encode_payload(&self) -> Result<Vec<u8>, WalError> {
        let mut buf = Vec::new();
        match self {
            Self::SetTempoMillibpm { millibpm } => {
                buf.push(1);
                buf.extend_from_slice(&millibpm.to_le_bytes());
            }
            Self::SetTrackGainMillidb {
                track_id,
                gain_millidb,
            } => {
                buf.push(2);
                buf.extend_from_slice(&track_id.to_le_bytes());
                buf.extend_from_slice(&gain_millidb.to_le_bytes());
            }
            Self::SetTrackMute { track_id, muted } => {
                buf.push(3);
                buf.extend_from_slice(&track_id.to_le_bytes());
                buf.push(if *muted { 1 } else { 0 });
            }
            Self::UpsertClip(clip) => {
                buf.push(4);
                buf.extend_from_slice(&clip.clip_id.to_le_bytes());
                buf.extend_from_slice(&clip.track_id.to_le_bytes());
                buf.extend_from_slice(&clip.start_tick.to_le_bytes());
                buf.extend_from_slice(&clip.length_ticks.to_le_bytes());
                buf.extend_from_slice(&clip.payload_digest.to_le_bytes());
            }
            Self::RemoveClip { clip_id } => {
                buf.push(5);
                buf.extend_from_slice(&clip_id.to_le_bytes());
            }
            Self::SetProjectProperty { key, value } => {
                let key_bytes = key.as_bytes();
                let val_bytes = value.as_bytes();
                let key_len = u32::try_from(key_bytes.len()).map_err(|_| {
                    WalError::PayloadEncodeFailed("工程属性键长度超出上限".to_string())
                })?;
                let val_len = u32::try_from(val_bytes.len()).map_err(|_| {
                    WalError::PayloadEncodeFailed("工程属性值长度超出上限".to_string())
                })?;
                buf.push(6);
                buf.extend_from_slice(&key_len.to_le_bytes());
                buf.extend_from_slice(key_bytes);
                buf.extend_from_slice(&val_len.to_le_bytes());
                buf.extend_from_slice(val_bytes);
            }
            Self::CheckpointBarrier { checkpoint_id } => {
                buf.push(7);
                buf.extend_from_slice(&checkpoint_id.to_le_bytes());
            }
        }
        Ok(buf)
    }

    pub fn decode_payload(bytes: &[u8]) -> Result<Self, WalError> {
        let mut cursor = ByteCursor::new(bytes);
        let tag = cursor.read_u8()?;
        let op = match tag {
            1 => {
                let millibpm = cursor.read_u32()?;
                Self::SetTempoMillibpm { millibpm }
            }
            2 => {
                let track_id = cursor.read_u32()?;
                let gain_millidb = cursor.read_i32()?;
                Self::SetTrackGainMillidb {
                    track_id,
                    gain_millidb,
                }
            }
            3 => {
                let track_id = cursor.read_u32()?;
                let raw_bool = cursor.read_u8()?;
                let muted = match raw_bool {
                    0 => false,
                    1 => true,
                    _ => {
                        return Err(WalError::PayloadDecodeFailed(format!(
                            "轨道静音布尔标志非法：{raw_bool}"
                        )));
                    }
                };
                Self::SetTrackMute { track_id, muted }
            }
            4 => {
                let clip_id = cursor.read_u64()?;
                let track_id = cursor.read_u32()?;
                let start_tick = cursor.read_u64()?;
                let length_ticks = cursor.read_u64()?;
                let payload_digest = cursor.read_u64()?;
                Self::UpsertClip(ProjectClip {
                    clip_id,
                    track_id,
                    start_tick,
                    length_ticks,
                    payload_digest,
                })
            }
            5 => {
                let clip_id = cursor.read_u64()?;
                Self::RemoveClip { clip_id }
            }
            6 => {
                let key = cursor.read_string()?;
                let value = cursor.read_string()?;
                Self::SetProjectProperty { key, value }
            }
            7 => {
                let checkpoint_id = cursor.read_u64()?;
                Self::CheckpointBarrier { checkpoint_id }
            }
            _ => {
                return Err(WalError::PayloadDecodeFailed(format!(
                    "未知的工程变更操作码：{tag}"
                )));
            }
        };
        if !cursor.is_eof() {
            return Err(WalError::PayloadDecodeFailed(
                "变更载荷末尾存在未解析的冗余字节".to_string(),
            ));
        }
        Ok(op)
    }

    pub fn is_checkpoint_barrier(&self) -> bool {
        matches!(self, Self::CheckpointBarrier { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectState {
    pub tempo_millibpm: u32,
    pub track_gains_millidb: BTreeMap<u32, i32>,
    pub track_mutes: BTreeMap<u32, bool>,
    pub clips: BTreeMap<u64, ProjectClip>,
    pub properties: BTreeMap<String, String>,
    pub applied_lsn: u64,
}

impl Default for ProjectState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectState {
    pub fn new() -> Self {
        Self {
            tempo_millibpm: 120_000,
            track_gains_millidb: BTreeMap::new(),
            track_mutes: BTreeMap::new(),
            clips: BTreeMap::new(),
            properties: BTreeMap::new(),
            applied_lsn: 0,
        }
    }

    pub fn apply_op(&mut self, lsn: u64, op: &ProjectMutationOp) -> Result<(), WalError> {
        if lsn <= self.applied_lsn {
            return Err(WalError::NonMonotonicLsn {
                last_lsn: self.applied_lsn,
                attempted_lsn: lsn,
            });
        }
        match op {
            ProjectMutationOp::SetTempoMillibpm { millibpm } => {
                self.tempo_millibpm = *millibpm;
            }
            ProjectMutationOp::SetTrackGainMillidb {
                track_id,
                gain_millidb,
            } => {
                self.track_gains_millidb.insert(*track_id, *gain_millidb);
            }
            ProjectMutationOp::SetTrackMute { track_id, muted } => {
                self.track_mutes.insert(*track_id, *muted);
            }
            ProjectMutationOp::UpsertClip(clip) => {
                self.clips.insert(clip.clip_id, clip.clone());
            }
            ProjectMutationOp::RemoveClip { clip_id } => {
                self.clips.remove(clip_id);
            }
            ProjectMutationOp::SetProjectProperty { key, value } => {
                self.properties.insert(key.clone(), value.clone());
            }
            ProjectMutationOp::CheckpointBarrier { .. } => {}
        }
        self.applied_lsn = lsn;
        Ok(())
    }

    pub fn encode_snapshot_body(&self) -> Result<Vec<u8>, WalError> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.tempo_millibpm.to_le_bytes());
        buf.extend_from_slice(&self.applied_lsn.to_le_bytes());

        let gain_count = u32::try_from(self.track_gains_millidb.len())
            .map_err(|_| WalError::PayloadEncodeFailed("轨道增益数量超出上限".to_string()))?;
        buf.extend_from_slice(&gain_count.to_le_bytes());
        for (&track_id, &gain) in &self.track_gains_millidb {
            buf.extend_from_slice(&track_id.to_le_bytes());
            buf.extend_from_slice(&gain.to_le_bytes());
        }

        let mute_count = u32::try_from(self.track_mutes.len())
            .map_err(|_| WalError::PayloadEncodeFailed("轨道静音数量超出上限".to_string()))?;
        buf.extend_from_slice(&mute_count.to_le_bytes());
        for (&track_id, &muted) in &self.track_mutes {
            buf.extend_from_slice(&track_id.to_le_bytes());
            buf.push(if muted { 1 } else { 0 });
        }

        let clip_count = u32::try_from(self.clips.len())
            .map_err(|_| WalError::PayloadEncodeFailed("音频片段数量超出上限".to_string()))?;
        buf.extend_from_slice(&clip_count.to_le_bytes());
        for clip in self.clips.values() {
            buf.extend_from_slice(&clip.clip_id.to_le_bytes());
            buf.extend_from_slice(&clip.track_id.to_le_bytes());
            buf.extend_from_slice(&clip.start_tick.to_le_bytes());
            buf.extend_from_slice(&clip.length_ticks.to_le_bytes());
            buf.extend_from_slice(&clip.payload_digest.to_le_bytes());
        }

        let prop_count = u32::try_from(self.properties.len())
            .map_err(|_| WalError::PayloadEncodeFailed("工程属性数量超出上限".to_string()))?;
        buf.extend_from_slice(&prop_count.to_le_bytes());
        for (key, value) in &self.properties {
            let key_bytes = key.as_bytes();
            let val_bytes = value.as_bytes();
            let key_len = u32::try_from(key_bytes.len())
                .map_err(|_| WalError::PayloadEncodeFailed("快照属性键长度超出上限".to_string()))?;
            let val_len = u32::try_from(val_bytes.len())
                .map_err(|_| WalError::PayloadEncodeFailed("快照属性值长度超出上限".to_string()))?;
            buf.extend_from_slice(&key_len.to_le_bytes());
            buf.extend_from_slice(key_bytes);
            buf.extend_from_slice(&val_len.to_le_bytes());
            buf.extend_from_slice(val_bytes);
        }

        Ok(buf)
    }

    pub fn decode_snapshot_body(bytes: &[u8]) -> Result<Self, WalError> {
        let mut cursor = ByteCursor::new(bytes);
        let tempo_millibpm = cursor.read_u32()?;
        let applied_lsn = cursor.read_u64()?;

        let gain_count = cursor.read_u32()? as usize;
        let mut track_gains_millidb = BTreeMap::new();
        for _ in 0..gain_count {
            let track_id = cursor.read_u32()?;
            let gain = cursor.read_i32()?;
            track_gains_millidb.insert(track_id, gain);
        }

        let mute_count = cursor.read_u32()? as usize;
        let mut track_mutes = BTreeMap::new();
        for _ in 0..mute_count {
            let track_id = cursor.read_u32()?;
            let raw_bool = cursor.read_u8()?;
            let muted = match raw_bool {
                0 => false,
                1 => true,
                _ => {
                    return Err(WalError::SnapshotCorrupted(format!(
                        "快照中轨道静音标志非法：{raw_bool}"
                    )));
                }
            };
            track_mutes.insert(track_id, muted);
        }

        let clip_count = cursor.read_u32()? as usize;
        let mut clips = BTreeMap::new();
        for _ in 0..clip_count {
            let clip_id = cursor.read_u64()?;
            let track_id = cursor.read_u32()?;
            let start_tick = cursor.read_u64()?;
            let length_ticks = cursor.read_u64()?;
            let payload_digest = cursor.read_u64()?;
            clips.insert(
                clip_id,
                ProjectClip {
                    clip_id,
                    track_id,
                    start_tick,
                    length_ticks,
                    payload_digest,
                },
            );
        }

        let prop_count = cursor.read_u32()? as usize;
        let mut properties = BTreeMap::new();
        for _ in 0..prop_count {
            let key = cursor.read_string()?;
            let value = cursor.read_string()?;
            properties.insert(key, value);
        }

        if !cursor.is_eof() {
            return Err(WalError::SnapshotCorrupted(
                "快照主体末尾存在未解析的冗余字节".to_string(),
            ));
        }

        Ok(Self {
            tempo_millibpm,
            track_gains_millidb,
            track_mutes,
            clips,
            properties,
            applied_lsn,
        })
    }

    pub fn state_digest(&self) -> Result<u64, WalError> {
        let encoded = self.encode_snapshot_body()?;
        Ok(compute_fnv1a64(&encoded))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrameHeader {
    pub format_version: u16,
    pub flags: u16,
    pub lsn: u64,
    pub segment_id: u64,
    pub timestamp_ms: u64,
    pub checksum_algorithm: ChecksumAlgorithm,
    pub payload_len: u32,
    pub crc32: u32,
    pub fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub header: WalFrameHeader,
    pub payload_bytes: Vec<u8>,
}

impl WalFrame {
    pub fn build(
        lsn: u64,
        segment_id: u64,
        timestamp_ms: u64,
        checksum_algorithm: ChecksumAlgorithm,
        op: &ProjectMutationOp,
    ) -> Result<Self, WalError> {
        let payload_bytes = op.encode_payload()?;
        let payload_len = u32::try_from(payload_bytes.len())
            .map_err(|_| WalError::PayloadEncodeFailed("单帧载荷字节长度超出上限".to_string()))?;
        let flags = if op.is_checkpoint_barrier() {
            FLAG_CHECKPOINT_BARRIER
        } else {
            0
        };
        let mut frame = Self {
            header: WalFrameHeader {
                format_version: WAL_FORMAT_VERSION,
                flags,
                lsn,
                segment_id,
                timestamp_ms,
                checksum_algorithm,
                payload_len,
                crc32: 0,
                fnv1a64: 0,
            },
            payload_bytes,
        };
        let digest_input = frame.build_checksum_input();
        frame.header.crc32 = match checksum_algorithm {
            ChecksumAlgorithm::Crc32 | ChecksumAlgorithm::DualCrc32AndFnv1a64 => {
                compute_crc32(&digest_input)
            }
            ChecksumAlgorithm::Fnv1a64 => 0,
        };
        frame.header.fnv1a64 = match checksum_algorithm {
            ChecksumAlgorithm::Fnv1a64 | ChecksumAlgorithm::DualCrc32AndFnv1a64 => {
                compute_fnv1a64(&digest_input)
            }
            ChecksumAlgorithm::Crc32 => 0,
        };
        Ok(frame)
    }

    fn build_checksum_input(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32 + self.payload_bytes.len());
        buf.extend_from_slice(&WAL_FRAME_MAGIC.to_le_bytes());
        buf.extend_from_slice(&self.header.format_version.to_le_bytes());
        buf.extend_from_slice(&self.header.flags.to_le_bytes());
        buf.extend_from_slice(&self.header.lsn.to_le_bytes());
        buf.extend_from_slice(&self.header.segment_id.to_le_bytes());
        buf.extend_from_slice(&self.header.timestamp_ms.to_le_bytes());
        buf.push(self.header.checksum_algorithm.to_u8());
        buf.extend_from_slice(&self.header.payload_len.to_le_bytes());
        buf.extend_from_slice(&self.payload_bytes);
        buf
    }

    pub fn encode_frame(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(WAL_FRAME_HEADER_BYTES + self.payload_bytes.len());
        buf.extend_from_slice(&WAL_FRAME_MAGIC.to_le_bytes());
        buf.extend_from_slice(&self.header.format_version.to_le_bytes());
        buf.extend_from_slice(&self.header.flags.to_le_bytes());
        buf.extend_from_slice(&self.header.lsn.to_le_bytes());
        buf.extend_from_slice(&self.header.segment_id.to_le_bytes());
        buf.extend_from_slice(&self.header.timestamp_ms.to_le_bytes());
        buf.push(self.header.checksum_algorithm.to_u8());
        buf.extend_from_slice(&[0u8; 3]);
        buf.extend_from_slice(&self.header.payload_len.to_le_bytes());
        buf.extend_from_slice(&self.header.crc32.to_le_bytes());
        buf.extend_from_slice(&self.header.fnv1a64.to_le_bytes());
        buf.extend_from_slice(&self.payload_bytes);
        buf
    }

    pub fn verify_integrity(&self) -> Result<(), WalError> {
        let digest_input = self.build_checksum_input();
        match self.header.checksum_algorithm {
            ChecksumAlgorithm::Crc32 => {
                let actual = compute_crc32(&digest_input);
                if actual != self.header.crc32 {
                    return Err(WalError::ChecksumMismatch {
                        segment_id: self.header.segment_id,
                        lsn: self.header.lsn,
                        detail: format!(
                            "CRC32 校验不匹配：记录值 {:#010X}，计算值 {:#010X}",
                            self.header.crc32, actual
                        ),
                    });
                }
            }
            ChecksumAlgorithm::Fnv1a64 => {
                let actual = compute_fnv1a64(&digest_input);
                if actual != self.header.fnv1a64 {
                    return Err(WalError::ChecksumMismatch {
                        segment_id: self.header.segment_id,
                        lsn: self.header.lsn,
                        detail: format!(
                            "FNV-1a 校验不匹配：记录值 {:#018X}，计算值 {:#018X}",
                            self.header.fnv1a64, actual
                        ),
                    });
                }
            }
            ChecksumAlgorithm::DualCrc32AndFnv1a64 => {
                let actual_crc = compute_crc32(&digest_input);
                if actual_crc != self.header.crc32 {
                    return Err(WalError::ChecksumMismatch {
                        segment_id: self.header.segment_id,
                        lsn: self.header.lsn,
                        detail: format!(
                            "双重校验中 CRC32 不匹配：记录值 {:#010X}，计算值 {:#010X}",
                            self.header.crc32, actual_crc
                        ),
                    });
                }
                let actual_fnv = compute_fnv1a64(&digest_input);
                if actual_fnv != self.header.fnv1a64 {
                    return Err(WalError::ChecksumMismatch {
                        segment_id: self.header.segment_id,
                        lsn: self.header.lsn,
                        detail: format!(
                            "双重校验中 FNV-1a 不匹配：记录值 {:#018X}，计算值 {:#018X}",
                            self.header.fnv1a64, actual_fnv
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn decode_op(&self) -> Result<ProjectMutationOp, WalError> {
        ProjectMutationOp::decode_payload(&self.payload_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameDecodeOutcome {
    Complete {
        frame: WalFrame,
        next_offset: usize,
    },
    TornTail {
        offset: usize,
        required_bytes: usize,
        available_bytes: usize,
        detail: String,
    },
    Corrupted {
        offset: usize,
        detail: String,
    },
}

pub fn decode_frame_at(segment_id: u64, bytes: &[u8], offset: usize) -> FrameDecodeOutcome {
    let available = bytes.len().saturating_sub(offset);
    if available < WAL_FRAME_HEADER_BYTES {
        return FrameDecodeOutcome::TornTail {
            offset,
            required_bytes: WAL_FRAME_HEADER_BYTES,
            available_bytes: available,
            detail: format!(
                "日志段 {segment_id} 尾部帧头不完整：需要 {WAL_FRAME_HEADER_BYTES} 字节，实际仅余 {available} 字节"
            ),
        };
    }

    let slice = &bytes[offset..];
    let magic = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
    if magic != WAL_FRAME_MAGIC {
        return FrameDecodeOutcome::Corrupted {
            offset,
            detail: format!("日志段 {segment_id} 帧魔数异常：{magic:#010X}"),
        };
    }
    let format_version = u16::from_le_bytes([slice[4], slice[5]]);
    if format_version != WAL_FORMAT_VERSION {
        return FrameDecodeOutcome::Corrupted {
            offset,
            detail: format!("日志段 {segment_id} 不支持的帧格式版本：{format_version}"),
        };
    }
    let flags = u16::from_le_bytes([slice[6], slice[7]]);
    let lsn = u64::from_le_bytes([
        slice[8], slice[9], slice[10], slice[11], slice[12], slice[13], slice[14], slice[15],
    ]);
    let frame_segment_id = u64::from_le_bytes([
        slice[16], slice[17], slice[18], slice[19], slice[20], slice[21], slice[22], slice[23],
    ]);
    let timestamp_ms = u64::from_le_bytes([
        slice[24], slice[25], slice[26], slice[27], slice[28], slice[29], slice[30], slice[31],
    ]);
    let checksum_algorithm = match ChecksumAlgorithm::from_u8(slice[32]) {
        Ok(algo) => algo,
        Err(err) => {
            return FrameDecodeOutcome::Corrupted {
                offset,
                detail: err.to_string(),
            };
        }
    };
    let payload_len = u32::from_le_bytes([slice[36], slice[37], slice[38], slice[39]]);
    let crc32 = u32::from_le_bytes([slice[40], slice[41], slice[42], slice[43]]);
    let payload_len_usize = payload_len as usize;

    let total_required = match WAL_FRAME_HEADER_BYTES.checked_add(payload_len_usize) {
        Some(total) => total,
        None => {
            return FrameDecodeOutcome::Corrupted {
                offset,
                detail: "帧长度字段溢出".to_string(),
            };
        }
    };

    if available < total_required {
        return FrameDecodeOutcome::TornTail {
            offset,
            required_bytes: total_required,
            available_bytes: available,
            detail: format!(
                "日志段 {segment_id} 尾帧载荷被截断：需要 {total_required} 字节，实际仅余 {available} 字节"
            ),
        };
    }

    let fnv_offset = WAL_FRAME_HEADER_BYTES;
    if available < total_required + 8 {
        return FrameDecodeOutcome::TornTail {
            offset,
            required_bytes: total_required + 8,
            available_bytes: available,
            detail: format!(
                "日志段 {segment_id} 尾帧含校验尾区不完整：需要 {} 字节，实际仅余 {available} 字节",
                total_required + 8
            ),
        };
    }

    let fnv1a64 = u64::from_le_bytes([
        slice[fnv_offset],
        slice[fnv_offset + 1],
        slice[fnv_offset + 2],
        slice[fnv_offset + 3],
        slice[fnv_offset + 4],
        slice[fnv_offset + 5],
        slice[fnv_offset + 6],
        slice[fnv_offset + 7],
    ]);
    let payload_start = fnv_offset + 8;
    let payload_end = payload_start + payload_len_usize;
    let payload_bytes = slice[payload_start..payload_end].to_vec();

    let frame = WalFrame {
        header: WalFrameHeader {
            format_version,
            flags,
            lsn,
            segment_id: frame_segment_id,
            timestamp_ms,
            checksum_algorithm,
            payload_len,
            crc32,
            fnv1a64,
        },
        payload_bytes,
    };

    if frame_segment_id != segment_id {
        return FrameDecodeOutcome::Corrupted {
            offset,
            detail: format!(
                "帧内段编号与宿主段不一致：帧内为 {frame_segment_id}，宿主为 {segment_id}"
            ),
        };
    }

    if let Err(err) = frame.verify_integrity() {
        return FrameDecodeOutcome::Corrupted {
            offset,
            detail: err.to_string(),
        };
    }

    FrameDecodeOutcome::Complete {
        frame,
        next_offset: offset + payload_end,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalSegment {
    pub segment_id: u64,
    pub first_lsn: u64,
    pub last_lsn: u64,
    pub frame_count: usize,
    pub sealed: bool,
    pub raw_bytes: Vec<u8>,
}

impl WalSegment {
    pub fn new(segment_id: u64) -> Self {
        Self {
            segment_id,
            first_lsn: 0,
            last_lsn: 0,
            frame_count: 0,
            sealed: false,
            raw_bytes: Vec::new(),
        }
    }

    pub fn append_encoded_frame(&mut self, lsn: u64, encoded: &[u8]) {
        if self.frame_count == 0 {
            self.first_lsn = lsn;
        }
        self.last_lsn = lsn;
        self.frame_count += 1;
        self.raw_bytes.extend_from_slice(encoded);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointSnapshot {
    pub checkpoint_id: u64,
    pub last_lsn: u64,
    pub created_at_ms: u64,
    pub body_bytes: Vec<u8>,
    pub crc32: u32,
    pub fnv1a64: u64,
}

impl CheckpointSnapshot {
    pub fn from_state(
        checkpoint_id: u64,
        created_at_ms: u64,
        state: &ProjectState,
    ) -> Result<Self, WalError> {
        let body_bytes = state.encode_snapshot_body()?;
        let mut snap = Self {
            checkpoint_id,
            last_lsn: state.applied_lsn,
            created_at_ms,
            body_bytes,
            crc32: 0,
            fnv1a64: 0,
        };
        let digest_input = snap.build_checksum_input();
        snap.crc32 = compute_crc32(&digest_input);
        snap.fnv1a64 = compute_fnv1a64(&digest_input);
        Ok(snap)
    }

    fn build_checksum_input(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(28 + self.body_bytes.len());
        buf.extend_from_slice(&SNAPSHOT_MAGIC.to_le_bytes());
        buf.extend_from_slice(&self.checkpoint_id.to_le_bytes());
        buf.extend_from_slice(&self.last_lsn.to_le_bytes());
        buf.extend_from_slice(&self.created_at_ms.to_le_bytes());
        buf.extend_from_slice(&self.body_bytes);
        buf
    }

    pub fn encode(&self) -> Result<Vec<u8>, WalError> {
        let body_len = u32::try_from(self.body_bytes.len())
            .map_err(|_| WalError::PayloadEncodeFailed("检查点快照体积超出上限".to_string()))?;
        let mut buf = Vec::with_capacity(SNAPSHOT_HEADER_BYTES + 4 + self.body_bytes.len());
        buf.extend_from_slice(&SNAPSHOT_MAGIC.to_le_bytes());
        buf.extend_from_slice(&self.checkpoint_id.to_le_bytes());
        buf.extend_from_slice(&self.last_lsn.to_le_bytes());
        buf.extend_from_slice(&self.created_at_ms.to_le_bytes());
        buf.extend_from_slice(&self.crc32.to_le_bytes());
        buf.extend_from_slice(&self.fnv1a64.to_le_bytes());
        buf.extend_from_slice(&body_len.to_le_bytes());
        buf.extend_from_slice(&self.body_bytes);
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WalError> {
        if bytes.len() < SNAPSHOT_HEADER_BYTES + 4 {
            return Err(WalError::SnapshotCorrupted(
                "检查点快照字节长度不足，无法解析头部".to_string(),
            ));
        }
        let mut cursor = ByteCursor::new(bytes);
        let magic = cursor.read_u32()?;
        if magic != SNAPSHOT_MAGIC {
            return Err(WalError::SnapshotCorrupted(format!(
                "检查点快照魔数异常：{magic:#010X}"
            )));
        }
        let checkpoint_id = cursor.read_u64()?;
        let last_lsn = cursor.read_u64()?;
        let created_at_ms = cursor.read_u64()?;
        let crc32 = cursor.read_u32()?;
        let fnv1a64 = cursor.read_u64()?;
        let body_len = cursor.read_u32()? as usize;
        let body_bytes = cursor.read_exact_vec(body_len)?;
        if !cursor.is_eof() {
            return Err(WalError::SnapshotCorrupted(
                "检查点快照末尾存在未解析的冗余字节".to_string(),
            ));
        }
        let snap = Self {
            checkpoint_id,
            last_lsn,
            created_at_ms,
            body_bytes,
            crc32,
            fnv1a64,
        };
        snap.verify_integrity()?;
        Ok(snap)
    }

    pub fn verify_integrity(&self) -> Result<(), WalError> {
        let digest_input = self.build_checksum_input();
        let actual_crc = compute_crc32(&digest_input);
        if actual_crc != self.crc32 {
            return Err(WalError::SnapshotCorrupted(format!(
                "检查点 {} CRC32 校验不匹配：记录值 {:#010X}，计算值 {:#010X}",
                self.checkpoint_id, self.crc32, actual_crc
            )));
        }
        let actual_fnv = compute_fnv1a64(&digest_input);
        if actual_fnv != self.fnv1a64 {
            return Err(WalError::SnapshotCorrupted(format!(
                "检查点 {} FNV-1a 校验不匹配：记录值 {:#018X}，计算值 {:#018X}",
                self.checkpoint_id, self.fnv1a64, actual_fnv
            )));
        }
        Ok(())
    }

    pub fn restore_state(&self) -> Result<ProjectState, WalError> {
        self.verify_integrity()?;
        let state = ProjectState::decode_snapshot_body(&self.body_bytes)?;
        if state.applied_lsn != self.last_lsn {
            return Err(WalError::SnapshotCorrupted(format!(
                "检查点 {} 头部序列号 {} 与状态内序列号 {} 不一致",
                self.checkpoint_id, self.last_lsn, state.applied_lsn
            )));
        }
        Ok(state)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManifestSlotId {
    SlotA,
    SlotB,
}

impl ManifestSlotId {
    pub fn opposite(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SlotA => "清单槽位A",
            Self::SlotB => "清单槽位B",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestRecord {
    pub epoch: u64,
    pub active_checkpoint_id: u64,
    pub checkpoint_lsn: u64,
    pub min_retained_lsn: u64,
    pub active_segment_ids: BTreeSet<u64>,
    pub crc32: u32,
    pub fnv1a64: u64,
}

impl ManifestRecord {
    pub fn build(
        epoch: u64,
        active_checkpoint_id: u64,
        checkpoint_lsn: u64,
        min_retained_lsn: u64,
        active_segment_ids: BTreeSet<u64>,
    ) -> Self {
        let mut record = Self {
            epoch,
            active_checkpoint_id,
            checkpoint_lsn,
            min_retained_lsn,
            active_segment_ids,
            crc32: 0,
            fnv1a64: 0,
        };
        let digest_input = record.build_checksum_input();
        record.crc32 = compute_crc32(&digest_input);
        record.fnv1a64 = compute_fnv1a64(&digest_input);
        record
    }

    fn build_checksum_input(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(40 + self.active_segment_ids.len() * 8);
        buf.extend_from_slice(&MANIFEST_MAGIC.to_le_bytes());
        buf.extend_from_slice(&self.epoch.to_le_bytes());
        buf.extend_from_slice(&self.active_checkpoint_id.to_le_bytes());
        buf.extend_from_slice(&self.checkpoint_lsn.to_le_bytes());
        buf.extend_from_slice(&self.min_retained_lsn.to_le_bytes());
        let seg_count = self.active_segment_ids.len() as u32;
        buf.extend_from_slice(&seg_count.to_le_bytes());
        for &seg_id in &self.active_segment_ids {
            buf.extend_from_slice(&seg_id.to_le_bytes());
        }
        buf
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = self.build_checksum_input();
        buf.extend_from_slice(&self.crc32.to_le_bytes());
        buf.extend_from_slice(&self.fnv1a64.to_le_bytes());
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WalError> {
        if bytes.len() < 52 {
            return Err(WalError::ManifestUnavailable(
                "清单记录字节长度不足，疑似写入截断".to_string(),
            ));
        }
        let mut cursor = ByteCursor::new(bytes);
        let magic = cursor.read_u32()?;
        if magic != MANIFEST_MAGIC {
            return Err(WalError::ManifestUnavailable(format!(
                "清单魔数异常：{magic:#010X}"
            )));
        }
        let epoch = cursor.read_u64()?;
        let active_checkpoint_id = cursor.read_u64()?;
        let checkpoint_lsn = cursor.read_u64()?;
        let min_retained_lsn = cursor.read_u64()?;
        let seg_count = cursor.read_u32()? as usize;
        let mut active_segment_ids = BTreeSet::new();
        for _ in 0..seg_count {
            let seg_id = cursor.read_u64()?;
            active_segment_ids.insert(seg_id);
        }
        let crc32 = cursor.read_u32()?;
        let fnv1a64 = cursor.read_u64()?;
        if !cursor.is_eof() {
            return Err(WalError::ManifestUnavailable(
                "清单末尾存在未解析的冗余字节".to_string(),
            ));
        }
        let record = Self {
            epoch,
            active_checkpoint_id,
            checkpoint_lsn,
            min_retained_lsn,
            active_segment_ids,
            crc32,
            fnv1a64,
        };
        record.verify_integrity()?;
        Ok(record)
    }

    pub fn verify_integrity(&self) -> Result<(), WalError> {
        let digest_input = self.build_checksum_input();
        let actual_crc = compute_crc32(&digest_input);
        if actual_crc != self.crc32 {
            return Err(WalError::ManifestUnavailable(format!(
                "清单代际 {} CRC32 校验失败：记录值 {:#010X}，计算值 {:#010X}",
                self.epoch, self.crc32, actual_crc
            )));
        }
        let actual_fnv = compute_fnv1a64(&digest_input);
        if actual_fnv != self.fnv1a64 {
            return Err(WalError::ManifestUnavailable(format!(
                "清单代际 {} FNV-1a 校验失败：记录值 {:#018X}，计算值 {:#018X}",
                self.epoch, self.fnv1a64, actual_fnv
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualBufferManifest {
    pub slot_a_bytes: Option<Vec<u8>>,
    pub slot_b_bytes: Option<Vec<u8>>,
    pub active_slot: Option<ManifestSlotId>,
}

impl Default for DualBufferManifest {
    fn default() -> Self {
        Self::new()
    }
}

impl DualBufferManifest {
    pub fn new() -> Self {
        Self {
            slot_a_bytes: None,
            slot_b_bytes: None,
            active_slot: None,
        }
    }

    pub fn switch_atomic(
        &mut self,
        next_record: ManifestRecord,
    ) -> Result<ManifestSlotId, WalError> {
        next_record.verify_integrity()?;
        let target_slot = match self.active_slot {
            None => ManifestSlotId::SlotA,
            Some(current) => current.opposite(),
        };
        let encoded = next_record.encode();
        let verified = ManifestRecord::decode(&encoded)?;
        if verified.epoch != next_record.epoch {
            return Err(WalError::ManifestUnavailable(
                "清单切换前自检失败：代际不一致".to_string(),
            ));
        }
        match target_slot {
            ManifestSlotId::SlotA => self.slot_a_bytes = Some(encoded),
            ManifestSlotId::SlotB => self.slot_b_bytes = Some(encoded),
        }
        self.active_slot = Some(target_slot);
        Ok(target_slot)
    }

    pub fn load_latest_valid(
        &self,
    ) -> Result<(ManifestSlotId, ManifestRecord, Option<String>), WalError> {
        let parsed_a = match &self.slot_a_bytes {
            Some(bytes) => Some(ManifestRecord::decode(bytes)),
            None => None,
        };
        let parsed_b = match &self.slot_b_bytes {
            Some(bytes) => Some(ManifestRecord::decode(bytes)),
            None => None,
        };

        match (parsed_a, parsed_b) {
            (Some(Ok(rec_a)), Some(Ok(rec_b))) => {
                if rec_b.epoch > rec_a.epoch {
                    Ok((ManifestSlotId::SlotB, rec_b, None))
                } else {
                    Ok((ManifestSlotId::SlotA, rec_a, None))
                }
            }
            (Some(Ok(rec_a)), Some(Err(err_b))) => Ok((
                ManifestSlotId::SlotA,
                rec_a,
                Some(format!(
                    "清单槽位B校验异常，已自动回退至清单槽位A：{}",
                    err_b
                )),
            )),
            (Some(Err(err_a)), Some(Ok(rec_b))) => Ok((
                ManifestSlotId::SlotB,
                rec_b,
                Some(format!(
                    "清单槽位A校验异常，已自动回退至清单槽位B：{}",
                    err_a
                )),
            )),
            (Some(Ok(rec_a)), None) => Ok((ManifestSlotId::SlotA, rec_a, None)),
            (None, Some(Ok(rec_b))) => Ok((ManifestSlotId::SlotB, rec_b, None)),
            (Some(Err(err_a)), Some(Err(err_b))) => Err(WalError::ManifestUnavailable(format!(
                "双缓冲清单两个槽位均已损坏（槽位A：{err_a}；槽位B：{err_b}）"
            ))),
            (Some(Err(err_a)), None) => Err(WalError::ManifestUnavailable(format!(
                "清单槽位A损坏且槽位B为空：{err_a}"
            ))),
            (None, Some(Err(err_b))) => Err(WalError::ManifestUnavailable(format!(
                "清单槽位B损坏且槽位A为空：{err_b}"
            ))),
            (None, None) => Err(WalError::ManifestUnavailable(
                "双缓冲清单两个槽位均为空".to_string(),
            )),
        }
    }

    pub fn corrupt_slot_for_simulation(&mut self, slot: ManifestSlotId, bytes: Vec<u8>) {
        match slot {
            ManifestSlotId::SlotA => self.slot_a_bytes = Some(bytes),
            ManifestSlotId::SlotB => self.slot_b_bytes = Some(bytes),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAccessMode {
    ReadWrite,
    ReadOnlyDegraded {
        reason: String,
        since_timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactionTriggerReason {
    FrameCountThresholdReached,
    DeltaBytesThresholdReached,
    ReclaimableSegmentsThresholdReached,
    ManualRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactionPhase {
    Idle,
    SnapshotPrepared {
        job_id: u64,
        target_lsn: u64,
        checkpoint_id: u64,
        reason: CompactionTriggerReason,
        snapshot: CheckpointSnapshot,
    },
    Completed {
        job_id: u64,
        checkpoint_id: u64,
        target_lsn: u64,
        reclaimed_segment_ids: Vec<u64>,
        reclaimed_bytes: usize,
    },
    Aborted {
        job_id: u64,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionReport {
    pub job_id: u64,
    pub checkpoint_id: u64,
    pub target_lsn: u64,
    pub manifest_epoch: u64,
    pub active_slot: ManifestSlotId,
    pub reclaimed_segment_ids: Vec<u64>,
    pub reclaimed_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPolicy {
    TruncateTornTailAndReplay,
    StrictFailOnAnyCorruption,
    SalvagePrefixAndDegradeReadOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryDiagnostic {
    pub severity: DiagnosticSeverity,
    pub segment_id: Option<u64>,
    pub offset: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub loaded_slot: Option<ManifestSlotId>,
    pub loaded_manifest_epoch: u64,
    pub loaded_checkpoint_id: u64,
    pub baseline_lsn: u64,
    pub recovered_lsn: u64,
    pub replayed_frames: usize,
    pub truncated_segment_id: Option<u64>,
    pub truncated_offset: Option<usize>,
    pub discarded_bytes: usize,
    pub final_mode: EngineAccessMode,
    pub diagnostics: Vec<RecoveryDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct WalAutosaveEngine {
    config: WalJournalConfig,
    state: ProjectState,
    manifest: DualBufferManifest,
    manifest_epoch: u64,
    active_checkpoint_id: u64,
    checkpoint_lsn: u64,
    snapshots: BTreeMap<u64, Vec<u8>>,
    segments: BTreeMap<u64, WalSegment>,
    active_segment_id: u64,
    next_lsn: u64,
    next_segment_id: u64,
    next_checkpoint_id: u64,
    next_compaction_job_id: u64,
    frames_since_checkpoint: usize,
    bytes_since_checkpoint: usize,
    compaction_phase: CompactionPhase,
    access_mode: EngineAccessMode,
    injected_write_failure: Option<String>,
}

impl WalAutosaveEngine {
    pub fn new(config: WalJournalConfig) -> Result<Self, WalError> {
        config.validate()?;
        let state = ProjectState::new();
        let initial_segment = WalSegment::new(1);
        let mut segments = BTreeMap::new();
        segments.insert(1, initial_segment);
        let mut active_segment_ids = BTreeSet::new();
        active_segment_ids.insert(1);

        let mut manifest = DualBufferManifest::new();
        let initial_record = ManifestRecord::build(1, 0, 0, 1, active_segment_ids);
        manifest.switch_atomic(initial_record)?;

        Ok(Self {
            config,
            state,
            manifest,
            manifest_epoch: 1,
            active_checkpoint_id: 0,
            checkpoint_lsn: 0,
            snapshots: BTreeMap::new(),
            segments,
            active_segment_id: 1,
            next_lsn: 1,
            next_segment_id: 2,
            next_checkpoint_id: 1,
            next_compaction_job_id: 1,
            frames_since_checkpoint: 0,
            bytes_since_checkpoint: 0,
            compaction_phase: CompactionPhase::Idle,
            access_mode: EngineAccessMode::ReadWrite,
            injected_write_failure: None,
        })
    }

    pub fn config(&self) -> &WalJournalConfig {
        &self.config
    }

    pub fn access_mode(&self) -> &EngineAccessMode {
        &self.access_mode
    }

    pub fn project_state(&self) -> &ProjectState {
        &self.state
    }

    pub fn manifest(&self) -> &DualBufferManifest {
        &self.manifest
    }

    pub fn manifest_epoch(&self) -> u64 {
        self.manifest_epoch
    }

    pub fn active_checkpoint_id(&self) -> u64 {
        self.active_checkpoint_id
    }

    pub fn checkpoint_lsn(&self) -> u64 {
        self.checkpoint_lsn
    }

    pub fn segments(&self) -> &BTreeMap<u64, WalSegment> {
        &self.segments
    }

    pub fn snapshots(&self) -> &BTreeMap<u64, Vec<u8>> {
        &self.snapshots
    }

    pub fn compaction_phase(&self) -> &CompactionPhase {
        &self.compaction_phase
    }

    pub fn frames_since_checkpoint(&self) -> usize {
        self.frames_since_checkpoint
    }

    pub fn bytes_since_checkpoint(&self) -> usize {
        self.bytes_since_checkpoint
    }

    pub fn inject_next_write_failure(&mut self, reason: &str) {
        self.injected_write_failure = Some(reason.to_string());
    }

    pub fn enter_read_only_degraded(&mut self, reason: String, timestamp_ms: u64) {
        self.access_mode = EngineAccessMode::ReadOnlyDegraded {
            reason,
            since_timestamp_ms: timestamp_ms,
        };
    }

    pub fn exit_read_only_after_repair(&mut self) -> Result<(), WalError> {
        self.manifest.load_latest_valid()?;
        self.access_mode = EngineAccessMode::ReadWrite;
        Ok(())
    }

    fn ensure_writable(&self) -> Result<(), WalError> {
        match &self.access_mode {
            EngineAccessMode::ReadWrite => Ok(()),
            EngineAccessMode::ReadOnlyDegraded { reason, .. } => {
                Err(WalError::ReadOnlyDegraded(reason.clone()))
            }
        }
    }

    fn check_injected_write_failure(&mut self, timestamp_ms: u64) -> Result<(), WalError> {
        if let Some(reason) = self.injected_write_failure.take() {
            self.enter_read_only_degraded(
                format!("持久化写入异常已自动降级为只读保护：{reason}"),
                timestamp_ms,
            );
            return Err(WalError::StorageWriteFailure(reason));
        }
        Ok(())
    }

    fn sync_manifest_segments(&mut self) -> Result<ManifestSlotId, WalError> {
        let active_segment_ids: BTreeSet<u64> = self.segments.keys().copied().collect();
        let min_retained_lsn = self
            .segments
            .values()
            .filter(|seg| seg.frame_count > 0)
            .map(|seg| seg.first_lsn)
            .min()
            .map_or(self.checkpoint_lsn.saturating_add(1), |v| v);
        let next_epoch = self.manifest_epoch.saturating_add(1);
        let record = ManifestRecord::build(
            next_epoch,
            self.active_checkpoint_id,
            self.checkpoint_lsn,
            min_retained_lsn,
            active_segment_ids,
        );
        let slot = self.manifest.switch_atomic(record)?;
        self.manifest_epoch = next_epoch;
        Ok(slot)
    }

    pub fn append_mutation(
        &mut self,
        op: ProjectMutationOp,
        timestamp_ms: u64,
    ) -> Result<WalFrame, WalError> {
        self.ensure_writable()?;
        self.check_injected_write_failure(timestamp_ms)?;

        let lsn = self.next_lsn;
        if lsn <= self.state.applied_lsn {
            return Err(WalError::NonMonotonicLsn {
                last_lsn: self.state.applied_lsn,
                attempted_lsn: lsn,
            });
        }

        let probe_frame = WalFrame::build(
            lsn,
            self.active_segment_id,
            timestamp_ms,
            self.config.checksum_algorithm,
            &op,
        )?;
        let encoded_len = probe_frame.encode_frame().len();

        let need_roll = match self.segments.get(&self.active_segment_id) {
            Some(seg) => {
                seg.frame_count > 0
                    && seg.raw_bytes.len().saturating_add(encoded_len)
                        > self.config.max_segment_bytes
            }
            None => true,
        };

        if need_roll {
            if let Some(current_seg) = self.segments.get_mut(&self.active_segment_id) {
                current_seg.sealed = true;
            }
            let new_seg_id = self.next_segment_id;
            self.next_segment_id = self.next_segment_id.saturating_add(1);
            self.segments
                .insert(new_seg_id, WalSegment::new(new_seg_id));
            self.active_segment_id = new_seg_id;
            self.sync_manifest_segments()?;
        }

        let frame = WalFrame::build(
            lsn,
            self.active_segment_id,
            timestamp_ms,
            self.config.checksum_algorithm,
            &op,
        )?;
        let encoded = frame.encode_frame();

        if let Some(seg) = self.segments.get_mut(&self.active_segment_id) {
            seg.append_encoded_frame(lsn, &encoded);
        } else {
            return Err(WalError::StorageWriteFailure(
                "活跃日志段缺失，无法追加日志帧".to_string(),
            ));
        }

        self.state.apply_op(lsn, &op)?;
        self.next_lsn = lsn.saturating_add(1);
        self.frames_since_checkpoint = self.frames_since_checkpoint.saturating_add(1);
        self.bytes_since_checkpoint = self.bytes_since_checkpoint.saturating_add(encoded.len());

        Ok(frame)
    }

    pub fn check_compaction_trigger(&self) -> Option<CompactionTriggerReason> {
        if matches!(
            self.compaction_phase,
            CompactionPhase::SnapshotPrepared { .. }
        ) {
            return None;
        }
        if self.frames_since_checkpoint >= self.config.compaction_frame_threshold {
            return Some(CompactionTriggerReason::FrameCountThresholdReached);
        }
        if self.bytes_since_checkpoint >= self.config.compaction_byte_threshold {
            return Some(CompactionTriggerReason::DeltaBytesThresholdReached);
        }
        let sealed_count = self.segments.values().filter(|seg| seg.sealed).count();
        if sealed_count >= self.config.max_reclaimable_segments {
            return Some(CompactionTriggerReason::ReclaimableSegmentsThresholdReached);
        }
        None
    }

    pub fn begin_async_compaction(
        &mut self,
        reason: CompactionTriggerReason,
        timestamp_ms: u64,
    ) -> Result<u64, WalError> {
        self.ensure_writable()?;
        if matches!(
            self.compaction_phase,
            CompactionPhase::SnapshotPrepared { .. }
        ) {
            return Err(WalError::CompactionStateInvalid(
                "已有进行中的异步检查点压缩任务，不能重复启动".to_string(),
            ));
        }
        if self.state.applied_lsn <= self.checkpoint_lsn {
            return Err(WalError::CompactionStateInvalid(
                "当前无新增增量日志需要执行检查点压缩".to_string(),
            ));
        }

        let job_id = self.next_compaction_job_id;
        self.next_compaction_job_id = self.next_compaction_job_id.saturating_add(1);
        let checkpoint_id = self.next_checkpoint_id;
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);

        let snapshot = CheckpointSnapshot::from_state(checkpoint_id, timestamp_ms, &self.state)?;
        let target_lsn = snapshot.last_lsn;

        if let Some(current_seg) = self.segments.get_mut(&self.active_segment_id)
            && current_seg.frame_count > 0
        {
            current_seg.sealed = true;
            let next_seg_id = self.next_segment_id;
            self.next_segment_id = self.next_segment_id.saturating_add(1);
            self.segments
                .insert(next_seg_id, WalSegment::new(next_seg_id));
            self.active_segment_id = next_seg_id;
            self.sync_manifest_segments()?;
        }

        self.compaction_phase = CompactionPhase::SnapshotPrepared {
            job_id,
            target_lsn,
            checkpoint_id,
            reason,
            snapshot,
        };
        Ok(job_id)
    }

    pub fn commit_async_compaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<CompactionReport, WalError> {
        self.ensure_writable()?;
        self.check_injected_write_failure(timestamp_ms)?;

        let (job_id, target_lsn, checkpoint_id, snapshot) = match &self.compaction_phase {
            CompactionPhase::SnapshotPrepared {
                job_id,
                target_lsn,
                checkpoint_id,
                snapshot,
                ..
            } => (*job_id, *target_lsn, *checkpoint_id, snapshot.clone()),
            _ => {
                return Err(WalError::CompactionStateInvalid(
                    "当前无待提交的异步检查点快照".to_string(),
                ));
            }
        };

        snapshot.verify_integrity()?;
        let encoded_snapshot = snapshot.encode()?;
        self.snapshots.insert(checkpoint_id, encoded_snapshot);

        let mut candidates: Vec<u64> = self
            .segments
            .values()
            .filter(|seg| {
                seg.segment_id != self.active_segment_id
                    && seg.sealed
                    && seg.frame_count > 0
                    && seg.last_lsn <= target_lsn
            })
            .map(|seg| seg.segment_id)
            .collect();
        candidates.sort_unstable();

        let keep_historical = self.config.retained_segment_limit;
        let reclaim_count = candidates.len().saturating_sub(keep_historical);
        let to_reclaim: Vec<u64> = candidates.into_iter().take(reclaim_count).collect();

        let mut next_active_ids: BTreeSet<u64> = self.segments.keys().copied().collect();
        for &seg_id in &to_reclaim {
            next_active_ids.remove(&seg_id);
        }

        let next_epoch = self.manifest_epoch.saturating_add(1);
        let min_retained_lsn = self
            .segments
            .iter()
            .filter(|(seg_id, seg)| next_active_ids.contains(seg_id) && seg.frame_count > 0)
            .map(|(_, seg)| seg.first_lsn)
            .min()
            .map_or(target_lsn.saturating_add(1), |v| v);

        let next_manifest = ManifestRecord::build(
            next_epoch,
            checkpoint_id,
            target_lsn,
            min_retained_lsn,
            next_active_ids,
        );
        let active_slot = self.manifest.switch_atomic(next_manifest)?;

        let mut reclaimed_bytes = 0usize;
        for &seg_id in &to_reclaim {
            if let Some(removed) = self.segments.remove(&seg_id) {
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.raw_bytes.len());
            }
        }

        self.manifest_epoch = next_epoch;
        self.active_checkpoint_id = checkpoint_id;
        self.checkpoint_lsn = target_lsn;

        let mut remaining_frames = 0usize;
        let mut remaining_bytes = 0usize;
        for seg in self.segments.values() {
            if seg.last_lsn > target_lsn {
                remaining_frames = remaining_frames.saturating_add(seg.frame_count);
                remaining_bytes = remaining_bytes.saturating_add(seg.raw_bytes.len());
            }
        }
        self.frames_since_checkpoint = remaining_frames;
        self.bytes_since_checkpoint = remaining_bytes;

        self.compaction_phase = CompactionPhase::Completed {
            job_id,
            checkpoint_id,
            target_lsn,
            reclaimed_segment_ids: to_reclaim.clone(),
            reclaimed_bytes,
        };

        Ok(CompactionReport {
            job_id,
            checkpoint_id,
            target_lsn,
            manifest_epoch: next_epoch,
            active_slot,
            reclaimed_segment_ids: to_reclaim,
            reclaimed_bytes,
        })
    }

    pub fn abort_async_compaction(&mut self, reason: &str) -> Result<(), WalError> {
        let job_id = match &self.compaction_phase {
            CompactionPhase::SnapshotPrepared { job_id, .. } => *job_id,
            _ => {
                return Err(WalError::CompactionStateInvalid(
                    "当前无进行中的压缩任务可中止".to_string(),
                ));
            }
        };
        self.compaction_phase = CompactionPhase::Aborted {
            job_id,
            reason: reason.to_string(),
        };
        Ok(())
    }

    pub fn simulate_torn_tail_bytes(
        &mut self,
        segment_id: u64,
        partial_bytes: &[u8],
    ) -> Result<(), WalError> {
        let seg = self
            .segments
            .get_mut(&segment_id)
            .ok_or_else(|| WalError::StorageWriteFailure(format!("未找到日志段 {segment_id}")))?;
        seg.raw_bytes.extend_from_slice(partial_bytes);
        Ok(())
    }

    pub fn simulate_truncate_segment_tail(
        &mut self,
        segment_id: u64,
        drop_bytes: usize,
    ) -> Result<(), WalError> {
        let seg = self
            .segments
            .get_mut(&segment_id)
            .ok_or_else(|| WalError::StorageWriteFailure(format!("未找到日志段 {segment_id}")))?;
        let new_len = seg.raw_bytes.len().saturating_sub(drop_bytes);
        seg.raw_bytes.truncate(new_len);
        Ok(())
    }

    pub fn simulate_corrupt_segment_byte(
        &mut self,
        segment_id: u64,
        offset: usize,
    ) -> Result<(), WalError> {
        let seg = self
            .segments
            .get_mut(&segment_id)
            .ok_or_else(|| WalError::StorageWriteFailure(format!("未找到日志段 {segment_id}")))?;
        let byte = seg.raw_bytes.get_mut(offset).ok_or_else(|| {
            WalError::StorageWriteFailure(format!("日志段 {segment_id} 偏移 {offset} 越界"))
        })?;
        *byte ^= 0xFF;
        Ok(())
    }

    pub fn simulate_corrupt_snapshot_byte(
        &mut self,
        checkpoint_id: u64,
        offset: usize,
    ) -> Result<(), WalError> {
        let bytes = self.snapshots.get_mut(&checkpoint_id).ok_or_else(|| {
            WalError::SnapshotCorrupted(format!("未找到检查点快照 {checkpoint_id}"))
        })?;
        let byte = bytes.get_mut(offset).ok_or_else(|| {
            WalError::SnapshotCorrupted(format!("检查点快照 {checkpoint_id} 偏移 {offset} 越界"))
        })?;
        *byte ^= 0xFF;
        Ok(())
    }

    pub fn simulate_corrupt_manifest_slot(&mut self, slot: ManifestSlotId, bytes: Vec<u8>) {
        self.manifest.corrupt_slot_for_simulation(slot, bytes);
    }

    pub fn into_storage_parts(
        self,
    ) -> (
        DualBufferManifest,
        BTreeMap<u64, Vec<u8>>,
        BTreeMap<u64, WalSegment>,
    ) {
        (self.manifest, self.snapshots, self.segments)
    }

    pub fn recover_from_storage(
        config: WalJournalConfig,
        manifest: DualBufferManifest,
        snapshots: BTreeMap<u64, Vec<u8>>,
        mut segments: BTreeMap<u64, WalSegment>,
        policy: RecoveryPolicy,
        now_ms: u64,
    ) -> Result<(Self, RecoveryReport), WalError> {
        config.validate()?;
        let mut diagnostics = Vec::new();

        let (loaded_slot, manifest_record) = match manifest.load_latest_valid() {
            Ok((slot, record, warning)) => {
                if let Some(warn_msg) = warning {
                    diagnostics.push(RecoveryDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        segment_id: None,
                        offset: None,
                        message: warn_msg,
                    });
                }
                (Some(slot), Some(record))
            }
            Err(err) => {
                if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                    return Err(err);
                }
                let degrade_reason = format!("双缓冲清单加载失败，已降级为只读保护模式：{err}");
                diagnostics.push(RecoveryDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    segment_id: None,
                    offset: None,
                    message: degrade_reason.clone(),
                });
                let final_mode = EngineAccessMode::ReadOnlyDegraded {
                    reason: degrade_reason,
                    since_timestamp_ms: now_ms,
                };
                let engine = Self::build_degraded_engine(
                    config,
                    ProjectState::new(),
                    manifest,
                    0,
                    0,
                    0,
                    snapshots,
                    segments,
                    final_mode.clone(),
                );
                let report = RecoveryReport {
                    loaded_slot: None,
                    loaded_manifest_epoch: 0,
                    loaded_checkpoint_id: 0,
                    baseline_lsn: 0,
                    recovered_lsn: 0,
                    replayed_frames: 0,
                    truncated_segment_id: None,
                    truncated_offset: None,
                    discarded_bytes: 0,
                    final_mode,
                    diagnostics,
                };
                return Ok((engine, report));
            }
        };

        let record = match manifest_record {
            Some(r) => r,
            None => {
                return Err(WalError::ManifestUnavailable(
                    "未能解析有效清单记录".to_string(),
                ));
            }
        };

        let mut state = if record.active_checkpoint_id > 0 {
            let snap_bytes = match snapshots.get(&record.active_checkpoint_id) {
                Some(b) => b,
                None => {
                    let msg = format!(
                        "清单指向的检查点快照 {} 不存在",
                        record.active_checkpoint_id
                    );
                    if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                        return Err(WalError::SnapshotCorrupted(msg));
                    }
                    diagnostics.push(RecoveryDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        segment_id: None,
                        offset: None,
                        message: msg.clone(),
                    });
                    let final_mode = EngineAccessMode::ReadOnlyDegraded {
                        reason: format!("检查点快照缺失，已安全降级为只读模式：{msg}"),
                        since_timestamp_ms: now_ms,
                    };
                    let engine = Self::build_degraded_engine(
                        config,
                        ProjectState::new(),
                        manifest,
                        record.epoch,
                        record.active_checkpoint_id,
                        record.checkpoint_lsn,
                        snapshots,
                        segments,
                        final_mode.clone(),
                    );
                    let report = RecoveryReport {
                        loaded_slot,
                        loaded_manifest_epoch: record.epoch,
                        loaded_checkpoint_id: record.active_checkpoint_id,
                        baseline_lsn: 0,
                        recovered_lsn: 0,
                        replayed_frames: 0,
                        truncated_segment_id: None,
                        truncated_offset: None,
                        discarded_bytes: 0,
                        final_mode,
                        diagnostics,
                    };
                    return Ok((engine, report));
                }
            };

            match CheckpointSnapshot::decode(snap_bytes).and_then(|snap| snap.restore_state()) {
                Ok(restored) => {
                    diagnostics.push(RecoveryDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        segment_id: None,
                        offset: None,
                        message: format!(
                            "已从{}加载检查点 {}，基线序列号 {}",
                            loaded_slot.map_or("未知槽位", ManifestSlotId::label_zh),
                            record.active_checkpoint_id,
                            restored.applied_lsn
                        ),
                    });
                    restored
                }
                Err(err) => {
                    if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                        return Err(err);
                    }
                    let msg = format!("检查点快照校验失败，已安全降级为只读模式：{err}");
                    diagnostics.push(RecoveryDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        segment_id: None,
                        offset: None,
                        message: msg.clone(),
                    });
                    let final_mode = EngineAccessMode::ReadOnlyDegraded {
                        reason: msg,
                        since_timestamp_ms: now_ms,
                    };
                    let engine = Self::build_degraded_engine(
                        config,
                        ProjectState::new(),
                        manifest,
                        record.epoch,
                        record.active_checkpoint_id,
                        record.checkpoint_lsn,
                        snapshots,
                        segments,
                        final_mode.clone(),
                    );
                    let report = RecoveryReport {
                        loaded_slot,
                        loaded_manifest_epoch: record.epoch,
                        loaded_checkpoint_id: record.active_checkpoint_id,
                        baseline_lsn: 0,
                        recovered_lsn: 0,
                        replayed_frames: 0,
                        truncated_segment_id: None,
                        truncated_offset: None,
                        discarded_bytes: 0,
                        final_mode,
                        diagnostics,
                    };
                    return Ok((engine, report));
                }
            }
        } else {
            ProjectState::new()
        };

        let baseline_lsn = state.applied_lsn;
        let mut replayed_frames = 0usize;
        let mut truncated_segment_id = None;
        let mut truncated_offset = None;
        let mut discarded_bytes = 0usize;
        let mut final_mode = EngineAccessMode::ReadWrite;

        let ordered_seg_ids: Vec<u64> = record.active_segment_ids.iter().copied().collect();
        let last_seg_id = ordered_seg_ids.last().copied();
        let mut halt_replay = false;

        for seg_id in ordered_seg_ids {
            if halt_replay {
                break;
            }
            let is_last_segment = Some(seg_id) == last_seg_id;
            let seg = match segments.get_mut(&seg_id) {
                Some(s) => s,
                None => {
                    let msg = format!("清单登记的日志段 {seg_id} 在存储中缺失");
                    if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                        return Err(WalError::CorruptedFrame {
                            segment_id: seg_id,
                            offset: 0,
                            detail: msg,
                        });
                    }
                    diagnostics.push(RecoveryDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        segment_id: Some(seg_id),
                        offset: Some(0),
                        message: msg.clone(),
                    });
                    final_mode = EngineAccessMode::ReadOnlyDegraded {
                        reason: format!("日志段缺失，已保留有效前缀并降级只读：{msg}"),
                        since_timestamp_ms: now_ms,
                    };
                    break;
                }
            };

            let mut offset = 0usize;
            let mut valid_frames_in_seg = 0usize;
            let mut seg_first_lsn = 0u64;
            let mut seg_last_lsn = 0u64;

            while offset < seg.raw_bytes.len() {
                match decode_frame_at(seg_id, &seg.raw_bytes, offset) {
                    FrameDecodeOutcome::Complete { frame, next_offset } => {
                        if frame.header.lsn > state.applied_lsn {
                            let op = match frame.decode_op() {
                                Ok(parsed) => parsed,
                                Err(err) => {
                                    if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                                        return Err(err);
                                    }
                                    let msg = format!(
                                        "日志段 {seg_id} 偏移 {offset} 载荷反序列化失败：{err}"
                                    );
                                    diagnostics.push(RecoveryDiagnostic {
                                        severity: DiagnosticSeverity::Error,
                                        segment_id: Some(seg_id),
                                        offset: Some(offset),
                                        message: msg.clone(),
                                    });
                                    final_mode = EngineAccessMode::ReadOnlyDegraded {
                                        reason: msg,
                                        since_timestamp_ms: now_ms,
                                    };
                                    halt_replay = true;
                                    break;
                                }
                            };
                            if let Err(err) = state.apply_op(frame.header.lsn, &op) {
                                if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                                    return Err(err);
                                }
                                let msg = format!(
                                    "重放日志段 {seg_id} 序列号 {} 失败：{err}",
                                    frame.header.lsn
                                );
                                diagnostics.push(RecoveryDiagnostic {
                                    severity: DiagnosticSeverity::Error,
                                    segment_id: Some(seg_id),
                                    offset: Some(offset),
                                    message: msg.clone(),
                                });
                                final_mode = EngineAccessMode::ReadOnlyDegraded {
                                    reason: msg,
                                    since_timestamp_ms: now_ms,
                                };
                                halt_replay = true;
                                break;
                            }
                            replayed_frames = replayed_frames.saturating_add(1);
                        }
                        if valid_frames_in_seg == 0 {
                            seg_first_lsn = frame.header.lsn;
                        }
                        seg_last_lsn = frame.header.lsn;
                        valid_frames_in_seg = valid_frames_in_seg.saturating_add(1);
                        offset = next_offset;
                    }
                    FrameDecodeOutcome::TornTail {
                        offset: torn_off,
                        detail,
                        ..
                    } => {
                        if policy == RecoveryPolicy::StrictFailOnAnyCorruption || !is_last_segment {
                            if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                                return Err(WalError::CorruptedFrame {
                                    segment_id: seg_id,
                                    offset: torn_off,
                                    detail,
                                });
                            }
                            let msg = format!(
                                "非末尾日志段 {seg_id} 出现截断，无法安全回滚，降级只读：{detail}"
                            );
                            diagnostics.push(RecoveryDiagnostic {
                                severity: DiagnosticSeverity::Error,
                                segment_id: Some(seg_id),
                                offset: Some(torn_off),
                                message: msg.clone(),
                            });
                            final_mode = EngineAccessMode::ReadOnlyDegraded {
                                reason: msg,
                                since_timestamp_ms: now_ms,
                            };
                            halt_replay = true;
                            break;
                        }
                        let drop_len = seg.raw_bytes.len().saturating_sub(torn_off);
                        seg.raw_bytes.truncate(torn_off);
                        truncated_segment_id = Some(seg_id);
                        truncated_offset = Some(torn_off);
                        discarded_bytes = discarded_bytes.saturating_add(drop_len);
                        diagnostics.push(RecoveryDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            segment_id: Some(seg_id),
                            offset: Some(torn_off),
                            message: format!(
                                "检测到断电尾帧截断，已安全回滚日志段 {seg_id} 至偏移 {torn_off} 并丢弃 {drop_len} 字节：{detail}"
                            ),
                        });
                        if policy == RecoveryPolicy::SalvagePrefixAndDegradeReadOnly {
                            final_mode = EngineAccessMode::ReadOnlyDegraded {
                                reason: format!(
                                    "按策略保留有效前缀并进入只读保护模式（截断段 {seg_id}）"
                                ),
                                since_timestamp_ms: now_ms,
                            };
                        }
                        break;
                    }
                    FrameDecodeOutcome::Corrupted {
                        offset: bad_off,
                        detail,
                    } => {
                        if policy == RecoveryPolicy::StrictFailOnAnyCorruption {
                            return Err(WalError::CorruptedFrame {
                                segment_id: seg_id,
                                offset: bad_off,
                                detail,
                            });
                        }
                        let drop_len = seg.raw_bytes.len().saturating_sub(bad_off);
                        if is_last_segment && policy == RecoveryPolicy::TruncateTornTailAndReplay {
                            seg.raw_bytes.truncate(bad_off);
                            truncated_segment_id = Some(seg_id);
                            truncated_offset = Some(bad_off);
                            discarded_bytes = discarded_bytes.saturating_add(drop_len);
                            diagnostics.push(RecoveryDiagnostic {
                                severity: DiagnosticSeverity::Warning,
                                segment_id: Some(seg_id),
                                offset: Some(bad_off),
                                message: format!(
                                    "末尾日志段 {seg_id} 偏移 {bad_off} 帧校验损坏，已回滚截断 {drop_len} 字节并保留有效前缀：{detail}"
                                ),
                            });
                            break;
                        }
                        let msg = format!(
                            "日志段 {seg_id} 偏移 {bad_off} 检测到不可自动修复的帧损坏，已停止重放并降级为只读模式：{detail}"
                        );
                        diagnostics.push(RecoveryDiagnostic {
                            severity: DiagnosticSeverity::Error,
                            segment_id: Some(seg_id),
                            offset: Some(bad_off),
                            message: msg.clone(),
                        });
                        final_mode = EngineAccessMode::ReadOnlyDegraded {
                            reason: msg,
                            since_timestamp_ms: now_ms,
                        };
                        halt_replay = true;
                        break;
                    }
                }
            }

            seg.frame_count = valid_frames_in_seg;
            seg.first_lsn = seg_first_lsn;
            seg.last_lsn = seg_last_lsn;
        }

        let recovered_lsn = state.applied_lsn;
        let engine = Self::build_degraded_engine(
            config,
            state,
            manifest,
            record.epoch,
            record.active_checkpoint_id,
            record.checkpoint_lsn,
            snapshots,
            segments,
            final_mode.clone(),
        );

        let report = RecoveryReport {
            loaded_slot,
            loaded_manifest_epoch: record.epoch,
            loaded_checkpoint_id: record.active_checkpoint_id,
            baseline_lsn,
            recovered_lsn,
            replayed_frames,
            truncated_segment_id,
            truncated_offset,
            discarded_bytes,
            final_mode,
            diagnostics,
        };

        Ok((engine, report))
    }

    #[allow(clippy::too_many_arguments)]
    fn build_degraded_engine(
        config: WalJournalConfig,
        state: ProjectState,
        manifest: DualBufferManifest,
        manifest_epoch: u64,
        active_checkpoint_id: u64,
        checkpoint_lsn: u64,
        snapshots: BTreeMap<u64, Vec<u8>>,
        mut segments: BTreeMap<u64, WalSegment>,
        access_mode: EngineAccessMode,
    ) -> Self {
        let active_segment_id = match segments.keys().next_back().copied() {
            Some(id) => id,
            None => {
                segments.insert(1, WalSegment::new(1));
                1
            }
        };
        let next_segment_id = active_segment_id.saturating_add(1);
        let next_lsn = state.applied_lsn.saturating_add(1);
        let next_checkpoint_id = snapshots
            .keys()
            .next_back()
            .copied()
            .map_or(active_checkpoint_id, |v| v)
            .saturating_add(1);

        let mut frames_since_checkpoint = 0usize;
        let mut bytes_since_checkpoint = 0usize;
        for seg in segments.values() {
            if seg.last_lsn > checkpoint_lsn {
                frames_since_checkpoint = frames_since_checkpoint.saturating_add(seg.frame_count);
                bytes_since_checkpoint = bytes_since_checkpoint.saturating_add(seg.raw_bytes.len());
            }
        }

        Self {
            config,
            state,
            manifest,
            manifest_epoch,
            active_checkpoint_id,
            checkpoint_lsn,
            snapshots,
            segments,
            active_segment_id,
            next_lsn,
            next_segment_id,
            next_checkpoint_id,
            next_compaction_job_id: 1,
            frames_since_checkpoint,
            bytes_since_checkpoint,
            compaction_phase: CompactionPhase::Idle,
            access_mode,
            injected_write_failure: None,
        }
    }
}

struct ByteCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn read_exact_slice(&mut self, len: usize) -> Result<&'a [u8], WalError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| WalError::PayloadDecodeFailed("读取偏移计算溢出".to_string()))?;
        if end > self.bytes.len() {
            return Err(WalError::PayloadDecodeFailed(format!(
                "数据长度不足：需要 {len} 字节，剩余 {} 字节",
                self.bytes.len().saturating_sub(self.pos)
            )));
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_exact_vec(&mut self, len: usize) -> Result<Vec<u8>, WalError> {
        Ok(self.read_exact_slice(len)?.to_vec())
    }

    fn read_u8(&mut self) -> Result<u8, WalError> {
        let slice = self.read_exact_slice(1)?;
        Ok(slice[0])
    }

    fn read_u32(&mut self) -> Result<u32, WalError> {
        let slice = self.read_exact_slice(4)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_i32(&mut self) -> Result<i32, WalError> {
        let slice = self.read_exact_slice(4)?;
        Ok(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, WalError> {
        let slice = self.read_exact_slice(8)?;
        Ok(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }

    fn read_string(&mut self) -> Result<String, WalError> {
        let len = self.read_u32()? as usize;
        let bytes = self.read_exact_slice(len)?;
        std::str::from_utf8(bytes)
            .map(ToOwned::to_owned)
            .map_err(|_| WalError::PayloadDecodeFailed("字符串字段包含非法 UTF-8 编码".to_string()))
    }
}

#[cfg(test)]
mod tests;
