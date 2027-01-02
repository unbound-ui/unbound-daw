use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const RLE_MARKER: u8 = 0xff;
const LZ_LITERAL_TAG: u8 = 0x00;
const LZ_MATCH_TAG: u8 = 0x01;
const LZ_WINDOW_SIZE: usize = 255;
const LZ_MIN_MATCH: usize = 4;
const LZ_MAX_MATCH: usize = 255;
const SNAPSHOT_MAGIC: [u8; 4] = *b"UHS1";
const DELTA_MAGIC: [u8; 4] = *b"UHD1";
const NODE_STRUCT_OVERHEAD_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BranchId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckpointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditDomain {
    Timeline,
    Mixer,
    Midi,
    Automation,
    PluginState,
    Routing,
    TempoMarker,
    ProjectMeta,
}

impl EditDomain {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Timeline => "时间轴编排",
            Self::Mixer => "混音台参数",
            Self::Midi => "MIDI音符编辑",
            Self::Automation => "自动化包络",
            Self::PluginState => "插件状态块",
            Self::Routing => "信号路由",
            Self::TempoMarker => "速度与拍号标记",
            Self::ProjectMeta => "工程元信息",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionPolicy {
    LruNonActiveBranchFirst,
    OldestLeafFirst,
    LargestPayloadFirst,
    StrictDepthBeforeBranch,
}

impl EvictionPolicy {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::LruNonActiveBranchFirst => "非活跃分支优先LRU修剪",
            Self::OldestLeafFirst => "最旧叶节点优先修剪",
            Self::LargestPayloadFirst => "最大负载叶节点优先修剪",
            Self::StrictDepthBeforeBranch => "最深叶节点优先修剪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionCodec {
    None,
    Rle,
    Lz77Window,
}

impl CompressionCodec {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::None => "未压缩原始编码",
            Self::Rle => "游程编码",
            Self::Lz77Window => "滑动窗口字典压缩",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistorySpecError {
    InvalidConfig {
        field: String,
        detail: String,
    },
    EmptyIdentifier {
        kind: String,
    },
    TransactionAlreadyOpen {
        active_id: TransactionId,
    },
    NoActiveTransaction,
    EmptyTransaction,
    NodeNotFound {
        node_id: NodeId,
    },
    BranchNotFound {
        branch_id: BranchId,
    },
    CheckpointNotFound {
        checkpoint_id: CheckpointId,
    },
    BranchLimitReached {
        max_branches: usize,
    },
    CannotUndoAtRoot,
    CannotRedoAtLeaf {
        node_id: NodeId,
    },
    InvalidChildTransition {
        parent_id: NodeId,
        child_id: NodeId,
    },
    CannotRemoveRoot,
    NonMonotonicTimestamp {
        previous_ms: u64,
        provided_ms: u64,
    },
    StatePreconditionMismatch {
        key: String,
        detail: String,
    },
    CodecCorrupted {
        codec: CompressionCodec,
        detail: String,
    },
    ChecksumMismatch {
        node_id: NodeId,
        expected: u64,
        actual: u64,
    },
    SerializationCorrupted {
        detail: String,
    },
    IntegrityViolation {
        detail: String,
    },
}

impl fmt::Display for HistorySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "配置项「{field}」无效：{detail}")
            }
            Self::EmptyIdentifier { kind } => {
                write!(f, "标识字段「{kind}」不能为空白字符串")
            }
            Self::TransactionAlreadyOpen { active_id } => {
                write!(
                    f,
                    "已存在未提交事务（编号 {}），禁止嵌套开启新事务",
                    active_id.0
                )
            }
            Self::NoActiveTransaction => {
                write!(f, "当前没有进行中的编辑事务，无法执行提交或回滚")
            }
            Self::EmptyTransaction => {
                write!(f, "事务未产生任何有效状态变更，拒绝写入空历史节点")
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "历史节点 {} 不存在或已被内存修剪", node_id.0)
            }
            Self::BranchNotFound { branch_id } => {
                write!(f, "历史分支 {} 不存在或已被归并清理", branch_id.0)
            }
            Self::CheckpointNotFound { checkpoint_id } => {
                write!(f, "检查点 {} 不存在", checkpoint_id.0)
            }
            Self::BranchLimitReached { max_branches } => {
                write!(
                    f,
                    "分支数量已达上限（{}），无法创建新分叉分支",
                    max_branches
                )
            }
            Self::CannotUndoAtRoot => {
                write!(f, "当前已位于历史根节点，无法继续撤销")
            }
            Self::CannotRedoAtLeaf { node_id } => {
                write!(f, "当前节点 {} 已处于分支末端，无法继续重做", node_id.0)
            }
            Self::InvalidChildTransition {
                parent_id,
                child_id,
            } => {
                write!(
                    f,
                    "节点 {} 不是节点 {} 的直接子节点，无法定向重做",
                    child_id.0, parent_id.0
                )
            }
            Self::CannotRemoveRoot => {
                write!(f, "禁止删除或修剪历史根节点")
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                provided_ms,
            } => {
                write!(
                    f,
                    "时间戳必须单调非递减：上次为 {} 毫秒，本次提供 {} 毫秒",
                    previous_ms, provided_ms
                )
            }
            Self::StatePreconditionMismatch { key, detail } => {
                write!(f, "状态键「{key}」回放前置校验失败：{detail}")
            }
            Self::CodecCorrupted { codec, detail } => {
                write!(f, "{}解码失败：{detail}", codec.display_zh())
            }
            Self::ChecksumMismatch {
                node_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "节点 {} 确定性回放校验和不匹配：期望 {:016x}，实际 {:016x}",
                    node_id.0, expected, actual
                )
            }
            Self::SerializationCorrupted { detail } => {
                write!(f, "历史载荷反序列化失败：{detail}")
            }
            Self::IntegrityViolation { detail } => {
                write!(f, "历史分支树完整性校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for HistorySpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryBudgetConfig {
    pub memory_cap_bytes: usize,
    pub soft_watermark_bps: u16,
    pub max_nodes: usize,
    pub max_branches: usize,
    pub max_delta_chain_depth: usize,
    pub coalesce_window_ms: u64,
    pub max_coalesce_ops: usize,
    pub min_compression_gain_bytes: usize,
    pub eviction_policy: EvictionPolicy,
}

impl HistoryBudgetConfig {
    pub fn standard_desktop() -> Self {
        Self {
            memory_cap_bytes: 64 * 1024 * 1024,
            soft_watermark_bps: 8000,
            max_nodes: 4096,
            max_branches: 64,
            max_delta_chain_depth: 32,
            coalesce_window_ms: 800,
            max_coalesce_ops: 64,
            min_compression_gain_bytes: 16,
            eviction_policy: EvictionPolicy::LruNonActiveBranchFirst,
        }
    }

    pub fn validate(&self) -> Result<(), HistorySpecError> {
        if self.memory_cap_bytes < NODE_STRUCT_OVERHEAD_BYTES * 2 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("memory_cap_bytes"),
                detail: format!(
                    "内存上限至少为 {} 字节以容纳根节点与基础元数据",
                    NODE_STRUCT_OVERHEAD_BYTES * 2
                ),
            });
        }
        if self.soft_watermark_bps < 1000 || self.soft_watermark_bps > 10000 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("soft_watermark_bps"),
                detail: String::from("软水位阈值必须在 1000 至 10000 基点之间"),
            });
        }
        if self.max_nodes < 2 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("max_nodes"),
                detail: String::from("最大节点数不得小于 2"),
            });
        }
        if self.max_branches < 1 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("max_branches"),
                detail: String::from("最大分支数不得小于 1"),
            });
        }
        if self.max_delta_chain_depth < 1 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("max_delta_chain_depth"),
                detail: String::from("最大差分链深度不得小于 1"),
            });
        }
        if self.max_coalesce_ops < 1 {
            return Err(HistorySpecError::InvalidConfig {
                field: String::from("max_coalesce_ops"),
                detail: String::from("单节点最大合并操作数不得小于 1"),
            });
        }
        Ok(())
    }

    pub fn soft_watermark_bytes(&self) -> usize {
        ((self.memory_cap_bytes as u128 * self.soft_watermark_bps as u128) / 10_000) as usize
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn compute_state_checksum(state: &BTreeMap<String, Vec<u8>>) -> u64 {
    let encoded = encode_state_snapshot(state);
    fnv1a_64(&encoded)
}

pub fn encode_state_snapshot(state: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SNAPSHOT_MAGIC);
    out.extend_from_slice(&(state.len() as u32).to_le_bytes());
    for (k, v) in state {
        let kb = k.as_bytes();
        out.extend_from_slice(&(kb.len() as u32).to_le_bytes());
        out.extend_from_slice(kb);
        out.extend_from_slice(&(v.len() as u32).to_le_bytes());
        out.extend_from_slice(v);
    }
    out
}

pub fn decode_state_snapshot(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, HistorySpecError> {
    if bytes.len() < 8 || bytes[0..4] != SNAPSHOT_MAGIC {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("快照头部魔数无效或长度不足"),
        });
    }
    let mut cursor = 4;
    let count = read_u32_le(bytes, &mut cursor)? as usize;
    let mut state = BTreeMap::new();
    for _ in 0..count {
        let key_bytes = read_len_prefixed(bytes, &mut cursor)?;
        let key =
            String::from_utf8(key_bytes).map_err(|_| HistorySpecError::SerializationCorrupted {
                detail: String::from("快照状态键包含非法 UTF-8 字节序列"),
            })?;
        let value = read_len_prefixed(bytes, &mut cursor)?;
        if state.insert(key, value).is_some() {
            return Err(HistorySpecError::SerializationCorrupted {
                detail: String::from("快照中存在重复状态键"),
            });
        }
    }
    if cursor != bytes.len() {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("快照尾部存在未消费冗余字节"),
        });
    }
    Ok(state)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateOp {
    Set {
        key: String,
        before: Option<Vec<u8>>,
        after: Vec<u8>,
    },
    Remove {
        key: String,
        before: Vec<u8>,
    },
}

impl StateOp {
    pub fn key(&self) -> &str {
        match self {
            Self::Set { key, .. } | Self::Remove { key, .. } => key.as_str(),
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        match self {
            Self::Set { key, before, after } => {
                key.len() + before.as_ref().map_or(0, Vec::len) + after.len() + 24
            }
            Self::Remove { key, before } => key.len() + before.len() + 24,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDelta {
    pub ops: Vec<StateOp>,
}

impl StateDelta {
    pub fn new(ops: Vec<StateOp>) -> Self {
        Self { ops }
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    pub fn raw_byte_size(&self) -> usize {
        self.ops.iter().map(StateOp::estimated_bytes).sum()
    }

    pub fn apply_forward(
        &self,
        state: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<(), HistorySpecError> {
        let mut staged = state.clone();
        for op in &self.ops {
            match op {
                StateOp::Set { key, before, after } => {
                    let current = staged.get(key);
                    let expected = before.as_ref();
                    if current != expected {
                        return Err(HistorySpecError::StatePreconditionMismatch {
                            key: key.clone(),
                            detail: String::from("正向应用差分时当前值与前置期望值不一致"),
                        });
                    }
                    staged.insert(key.clone(), after.clone());
                }
                StateOp::Remove { key, before } => {
                    let current = staged.get(key);
                    if current != Some(before) {
                        return Err(HistorySpecError::StatePreconditionMismatch {
                            key: key.clone(),
                            detail: String::from("正向删除键时当前值与前置快照不一致"),
                        });
                    }
                    staged.remove(key);
                }
            }
        }
        *state = staged;
        Ok(())
    }

    pub fn apply_backward(
        &self,
        state: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<(), HistorySpecError> {
        let mut staged = state.clone();
        for op in self.ops.iter().rev() {
            match op {
                StateOp::Set { key, before, after } => {
                    if staged.get(key) != Some(after) {
                        return Err(HistorySpecError::StatePreconditionMismatch {
                            key: key.clone(),
                            detail: String::from("反向撤销差分时当前值与期望后置值不一致"),
                        });
                    }
                    match before {
                        Some(prev) => {
                            staged.insert(key.clone(), prev.clone());
                        }
                        None => {
                            staged.remove(key);
                        }
                    }
                }
                StateOp::Remove { key, before } => {
                    if staged.contains_key(key) {
                        return Err(HistorySpecError::StatePreconditionMismatch {
                            key: key.clone(),
                            detail: String::from("反向恢复已删除键时目标键已存在"),
                        });
                    }
                    staged.insert(key.clone(), before.clone());
                }
            }
        }
        *state = staged;
        Ok(())
    }

    pub fn coalesce_with(&self, next: &StateDelta) -> Result<StateDelta, HistorySpecError> {
        let mut merged: BTreeMap<String, (Option<Vec<u8>>, Option<Vec<u8>>)> = BTreeMap::new();
        for op in &self.ops {
            let (k, before, after) = match op {
                StateOp::Set { key, before, after } => {
                    (key.clone(), before.clone(), Some(after.clone()))
                }
                StateOp::Remove { key, before } => (key.clone(), Some(before.clone()), None),
            };
            merged.insert(k, (before, after));
        }
        for op in &next.ops {
            let (k, next_before, next_after) = match op {
                StateOp::Set { key, before, after } => {
                    (key.clone(), before.clone(), Some(after.clone()))
                }
                StateOp::Remove { key, before } => (key.clone(), Some(before.clone()), None),
            };
            if let Some((orig_before, prev_after)) = merged.get_mut(&k) {
                if *prev_after != next_before {
                    return Err(HistorySpecError::StatePreconditionMismatch {
                        key: k,
                        detail: String::from("合并相邻事务差分时中间状态不连续"),
                    });
                }
                *prev_after = next_after;
                if *orig_before == *prev_after {
                    merged.remove(&k);
                }
            } else if next_before != next_after {
                merged.insert(k, (next_before, next_after));
            }
        }
        let mut ops = Vec::with_capacity(merged.len());
        for (key, (before, after)) in merged {
            match (before, after) {
                (b, Some(a)) => {
                    if b.as_ref() != Some(&a) {
                        ops.push(StateOp::Set {
                            key,
                            before: b,
                            after: a,
                        });
                    }
                }
                (Some(b), None) => {
                    ops.push(StateOp::Remove { key, before: b });
                }
                (None, None) => {}
            }
        }
        Ok(StateDelta { ops })
    }
}

pub fn encode_state_delta(delta: &StateDelta) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&DELTA_MAGIC);
    out.extend_from_slice(&(delta.ops.len() as u32).to_le_bytes());
    for op in &delta.ops {
        match op {
            StateOp::Set { key, before, after } => {
                out.push(1);
                write_len_prefixed(&mut out, key.as_bytes());
                match before {
                    Some(prev) => {
                        out.push(1);
                        write_len_prefixed(&mut out, prev);
                    }
                    None => {
                        out.push(0);
                    }
                }
                write_len_prefixed(&mut out, after);
            }
            StateOp::Remove { key, before } => {
                out.push(2);
                write_len_prefixed(&mut out, key.as_bytes());
                write_len_prefixed(&mut out, before);
            }
        }
    }
    out
}

pub fn decode_state_delta(bytes: &[u8]) -> Result<StateDelta, HistorySpecError> {
    if bytes.len() < 8 || bytes[0..4] != DELTA_MAGIC {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("差分载荷头部魔数无效或长度不足"),
        });
    }
    let mut cursor = 4;
    let count = read_u32_le(bytes, &mut cursor)? as usize;
    let mut ops = Vec::with_capacity(count);
    for _ in 0..count {
        let tag = read_u8(bytes, &mut cursor)?;
        let key_bytes = read_len_prefixed(bytes, &mut cursor)?;
        let key =
            String::from_utf8(key_bytes).map_err(|_| HistorySpecError::SerializationCorrupted {
                detail: String::from("差分状态键包含非法 UTF-8 字节序列"),
            })?;
        match tag {
            1 => {
                let has_before = read_u8(bytes, &mut cursor)?;
                let before = match has_before {
                    0 => None,
                    1 => Some(read_len_prefixed(bytes, &mut cursor)?),
                    _ => {
                        return Err(HistorySpecError::SerializationCorrupted {
                            detail: String::from("差分前置标记字节非法"),
                        });
                    }
                };
                let after = read_len_prefixed(bytes, &mut cursor)?;
                ops.push(StateOp::Set { key, before, after });
            }
            2 => {
                let before = read_len_prefixed(bytes, &mut cursor)?;
                ops.push(StateOp::Remove { key, before });
            }
            _ => {
                return Err(HistorySpecError::SerializationCorrupted {
                    detail: String::from("差分操作类型标记非法"),
                });
            }
        }
    }
    if cursor != bytes.len() {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("差分载荷尾部存在未消费冗余字节"),
        });
    }
    Ok(StateDelta { ops })
}

pub fn compress_bytes(codec: CompressionCodec, data: &[u8]) -> Vec<u8> {
    match codec {
        CompressionCodec::None => data.to_vec(),
        CompressionCodec::Rle => compress_rle(data),
        CompressionCodec::Lz77Window => compress_lz77(data),
    }
}

pub fn decompress_bytes(
    codec: CompressionCodec,
    data: &[u8],
    expected_len: usize,
) -> Result<Vec<u8>, HistorySpecError> {
    let out = match codec {
        CompressionCodec::None => data.to_vec(),
        CompressionCodec::Rle => decompress_rle(data, expected_len)?,
        CompressionCodec::Lz77Window => decompress_lz77(data, expected_len)?,
    };
    if out.len() != expected_len {
        return Err(HistorySpecError::CodecCorrupted {
            codec,
            detail: format!(
                "解压后字节长度与元数据不一致：期望 {} 字节，实际 {} 字节",
                expected_len,
                out.len()
            ),
        });
    }
    Ok(out)
}

pub fn select_best_codec(data: &[u8], min_gain_bytes: usize) -> (CompressionCodec, Vec<u8>) {
    let rle = compress_rle(data);
    let lz = compress_lz77(data);
    let mut best_codec = CompressionCodec::None;
    let mut best_len = data.len();
    let mut best_bytes: Option<Vec<u8>> = None;

    if rle.len().saturating_add(min_gain_bytes) <= data.len() && rle.len() < best_len {
        best_len = rle.len();
        best_codec = CompressionCodec::Rle;
        best_bytes = Some(rle);
    }
    if lz.len().saturating_add(min_gain_bytes) <= data.len() && lz.len() < best_len {
        best_codec = CompressionCodec::Lz77Window;
        best_bytes = Some(lz);
    }

    match best_bytes {
        Some(bytes) => (best_codec, bytes),
        None => (CompressionCodec::None, data.to_vec()),
    }
}

fn compress_rle(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let byte = data[i];
        let mut run = 1usize;
        while i + run < data.len() && data[i + run] == byte && run < 255 {
            run += 1;
        }
        if run >= 4 || byte == RLE_MARKER {
            out.push(RLE_MARKER);
            out.push(run as u8);
            out.push(byte);
        } else {
            for _ in 0..run {
                out.push(byte);
            }
        }
        i += run;
    }
    out
}

fn decompress_rle(data: &[u8], expected_len: usize) -> Result<Vec<u8>, HistorySpecError> {
    let mut out = Vec::with_capacity(expected_len);
    let mut i = 0;
    while i < data.len() {
        if data[i] == RLE_MARKER {
            if i + 2 >= data.len() {
                return Err(HistorySpecError::CodecCorrupted {
                    codec: CompressionCodec::Rle,
                    detail: String::from("游程转义序列被意外截断"),
                });
            }
            let count = usize::from(data[i + 1]);
            if count == 0 {
                return Err(HistorySpecError::CodecCorrupted {
                    codec: CompressionCodec::Rle,
                    detail: String::from("游程重复计数不能为零"),
                });
            }
            let value = data[i + 2];
            if out.len().saturating_add(count) > expected_len {
                return Err(HistorySpecError::CodecCorrupted {
                    codec: CompressionCodec::Rle,
                    detail: String::from("游程展开长度超出声明上限"),
                });
            }
            out.resize(out.len() + count, value);
            i += 3;
        } else {
            if out.len() >= expected_len {
                return Err(HistorySpecError::CodecCorrupted {
                    codec: CompressionCodec::Rle,
                    detail: String::from("游程字面字节超出声明上限"),
                });
            }
            out.push(data[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn compress_lz77(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut literal_buf = Vec::new();

    while pos < data.len() {
        let search_start = pos.saturating_sub(LZ_WINDOW_SIZE);
        let mut best_dist = 0usize;
        let mut best_len = 0usize;

        for cand in search_start..pos {
            let max_len = (data.len() - pos).min(LZ_MAX_MATCH);
            let mut matched = 0usize;
            while matched < max_len && data[cand + matched] == data[pos + matched] {
                matched += 1;
            }
            if matched >= LZ_MIN_MATCH && matched > best_len {
                best_len = matched;
                best_dist = pos - cand;
                if best_len == LZ_MAX_MATCH {
                    break;
                }
            }
        }

        if best_len >= LZ_MIN_MATCH {
            flush_lz_literals(&mut out, &mut literal_buf);
            out.push(LZ_MATCH_TAG);
            out.push(best_dist as u8);
            out.push(best_len as u8);
            pos += best_len;
        } else {
            literal_buf.push(data[pos]);
            if literal_buf.len() == 255 {
                flush_lz_literals(&mut out, &mut literal_buf);
            }
            pos += 1;
        }
    }
    flush_lz_literals(&mut out, &mut literal_buf);
    out
}

fn flush_lz_literals(out: &mut Vec<u8>, literal_buf: &mut Vec<u8>) {
    if !literal_buf.is_empty() {
        out.push(LZ_LITERAL_TAG);
        out.push(literal_buf.len() as u8);
        out.extend_from_slice(literal_buf);
        literal_buf.clear();
    }
}

fn decompress_lz77(data: &[u8], expected_len: usize) -> Result<Vec<u8>, HistorySpecError> {
    let mut out = Vec::with_capacity(expected_len);
    let mut i = 0usize;
    while i < data.len() {
        let tag = data[i];
        i += 1;
        match tag {
            LZ_LITERAL_TAG => {
                if i >= data.len() {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("字面段缺少长度字节"),
                    });
                }
                let len = usize::from(data[i]);
                i += 1;
                if len == 0 || i + len > data.len() {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("字面段长度越界或为零"),
                    });
                }
                if out.len().saturating_add(len) > expected_len {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("字面段展开长度超出声明上限"),
                    });
                }
                out.extend_from_slice(&data[i..i + len]);
                i += len;
            }
            LZ_MATCH_TAG => {
                if i + 1 >= data.len() {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("回溯匹配指令被截断"),
                    });
                }
                let dist = usize::from(data[i]);
                let len = usize::from(data[i + 1]);
                i += 2;
                if dist == 0 || dist > out.len() || len == 0 {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("回溯偏移或匹配长度非法"),
                    });
                }
                if out.len().saturating_add(len) > expected_len {
                    return Err(HistorySpecError::CodecCorrupted {
                        codec: CompressionCodec::Lz77Window,
                        detail: String::from("回溯匹配展开长度超出声明上限"),
                    });
                }
                for _ in 0..len {
                    let src_idx = out.len() - dist;
                    let b = out[src_idx];
                    out.push(b);
                }
            }
            _ => {
                return Err(HistorySpecError::CodecCorrupted {
                    codec: CompressionCodec::Lz77Window,
                    detail: String::from("未知字典压缩指令标记"),
                });
            }
        }
    }
    Ok(out)
}

fn write_len_prefixed(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn read_u8(bytes: &[u8], cursor: &mut usize) -> Result<u8, HistorySpecError> {
    if *cursor >= bytes.len() {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("字节流提前结束，无法读取标记字节"),
        });
    }
    let val = bytes[*cursor];
    *cursor += 1;
    Ok(val)
}

fn read_u32_le(bytes: &[u8], cursor: &mut usize) -> Result<u32, HistorySpecError> {
    if cursor.saturating_add(4) > bytes.len() {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("字节流提前结束，无法读取无符号32位长度"),
        });
    }
    let arr = [
        bytes[*cursor],
        bytes[*cursor + 1],
        bytes[*cursor + 2],
        bytes[*cursor + 3],
    ];
    *cursor += 4;
    Ok(u32::from_le_bytes(arr))
}

fn read_len_prefixed(bytes: &[u8], cursor: &mut usize) -> Result<Vec<u8>, HistorySpecError> {
    let len = read_u32_le(bytes, cursor)? as usize;
    if cursor.saturating_add(len) > bytes.len() {
        return Err(HistorySpecError::SerializationCorrupted {
            detail: String::from("长度前缀声明超出载荷剩余字节"),
        });
    }
    let slice = bytes[*cursor..*cursor + len].to_vec();
    *cursor += len;
    Ok(slice)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodePayload {
    FullSnapshot {
        encoded_bytes: Vec<u8>,
        codec: CompressionCodec,
        uncompressed_len: usize,
        payload_checksum: u64,
    },
    DeltaPatch {
        encoded_bytes: Vec<u8>,
        codec: CompressionCodec,
        uncompressed_len: usize,
        op_count: usize,
        payload_checksum: u64,
    },
}

impl NodePayload {
    pub fn from_snapshot(
        state: &BTreeMap<String, Vec<u8>>,
        compress_immediately: bool,
        min_gain_bytes: usize,
    ) -> Self {
        let raw = encode_state_snapshot(state);
        let checksum = fnv1a_64(&raw);
        let uncompressed_len = raw.len();
        let (codec, encoded_bytes) = if compress_immediately {
            select_best_codec(&raw, min_gain_bytes)
        } else {
            (CompressionCodec::None, raw)
        };
        Self::FullSnapshot {
            encoded_bytes,
            codec,
            uncompressed_len,
            payload_checksum: checksum,
        }
    }

    pub fn from_delta(
        delta: &StateDelta,
        compress_immediately: bool,
        min_gain_bytes: usize,
    ) -> Self {
        let raw = encode_state_delta(delta);
        let checksum = fnv1a_64(&raw);
        let uncompressed_len = raw.len();
        let (codec, encoded_bytes) = if compress_immediately {
            select_best_codec(&raw, min_gain_bytes)
        } else {
            (CompressionCodec::None, raw)
        };
        Self::DeltaPatch {
            encoded_bytes,
            codec,
            uncompressed_len,
            op_count: delta.ops.len(),
            payload_checksum: checksum,
        }
    }

    pub fn is_keyframe(&self) -> bool {
        matches!(self, Self::FullSnapshot { .. })
    }

    pub fn codec(&self) -> CompressionCodec {
        match self {
            Self::FullSnapshot { codec, .. } | Self::DeltaPatch { codec, .. } => *codec,
        }
    }

    pub fn stored_bytes(&self) -> usize {
        match self {
            Self::FullSnapshot { encoded_bytes, .. } | Self::DeltaPatch { encoded_bytes, .. } => {
                encoded_bytes.len()
            }
        }
    }

    pub fn uncompressed_bytes(&self) -> usize {
        match self {
            Self::FullSnapshot {
                uncompressed_len, ..
            }
            | Self::DeltaPatch {
                uncompressed_len, ..
            } => *uncompressed_len,
        }
    }

    pub fn try_compress(&mut self, min_gain_bytes: usize) -> usize {
        match self {
            Self::FullSnapshot {
                encoded_bytes,
                codec,
                ..
            }
            | Self::DeltaPatch {
                encoded_bytes,
                codec,
                ..
            } => {
                if *codec != CompressionCodec::None {
                    return 0;
                }
                let before = encoded_bytes.len();
                let (chosen, compressed) = select_best_codec(encoded_bytes, min_gain_bytes);
                if chosen != CompressionCodec::None && compressed.len() < before {
                    let saved = before - compressed.len();
                    *codec = chosen;
                    *encoded_bytes = compressed;
                    saved
                } else {
                    0
                }
            }
        }
    }

    pub fn decode_snapshot(
        &self,
        node_id: NodeId,
    ) -> Result<BTreeMap<String, Vec<u8>>, HistorySpecError> {
        match self {
            Self::FullSnapshot {
                encoded_bytes,
                codec,
                uncompressed_len,
                payload_checksum,
            } => {
                let raw = decompress_bytes(*codec, encoded_bytes, *uncompressed_len)?;
                let actual = fnv1a_64(&raw);
                if actual != *payload_checksum {
                    return Err(HistorySpecError::ChecksumMismatch {
                        node_id,
                        expected: *payload_checksum,
                        actual,
                    });
                }
                decode_state_snapshot(&raw)
            }
            Self::DeltaPatch { .. } => Err(HistorySpecError::IntegrityViolation {
                detail: format!("节点 {} 为差分节点，无法直接按全量快照解码", node_id.0),
            }),
        }
    }

    pub fn decode_delta(&self, node_id: NodeId) -> Result<StateDelta, HistorySpecError> {
        match self {
            Self::DeltaPatch {
                encoded_bytes,
                codec,
                uncompressed_len,
                payload_checksum,
                ..
            } => {
                let raw = decompress_bytes(*codec, encoded_bytes, *uncompressed_len)?;
                let actual = fnv1a_64(&raw);
                if actual != *payload_checksum {
                    return Err(HistorySpecError::ChecksumMismatch {
                        node_id,
                        expected: *payload_checksum,
                        actual,
                    });
                }
                decode_state_delta(&raw)
            }
            Self::FullSnapshot { .. } => Err(HistorySpecError::IntegrityViolation {
                detail: format!("节点 {} 为全量快照节点，无法按差分补丁解码", node_id.0),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNode {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub children: BTreeSet<NodeId>,
    pub branch_id: BranchId,
    pub label: String,
    pub domain: EditDomain,
    pub coalesce_group: Option<String>,
    pub created_at_ms: u64,
    pub last_accessed_seq: u64,
    pub payload: NodePayload,
    pub memory_bytes: usize,
    pub state_checksum: u64,
    pub delta_depth_from_keyframe: usize,
    pub coalesced_count: usize,
    pub pinned_checkpoints: BTreeSet<CheckpointId>,
}

impl HistoryNode {
    pub fn compute_memory_bytes(
        label: &str,
        coalesce_group: Option<&str>,
        payload: &NodePayload,
    ) -> usize {
        NODE_STRUCT_OVERHEAD_BYTES
            + label.len()
            + coalesce_group.map_or(0, str::len)
            + payload.stored_bytes()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchMeta {
    pub id: BranchId,
    pub name: String,
    pub fork_node: NodeId,
    pub head_node: NodeId,
    pub created_at_ms: u64,
    pub last_active_seq: u64,
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub id: CheckpointId,
    pub node_id: NodeId,
    pub name: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTransaction {
    pub id: TransactionId,
    pub label: String,
    pub domain: EditDomain,
    pub coalesce_group: Option<String>,
    pub started_at_ms: u64,
    pub staged_changes: BTreeMap<String, Option<Vec<u8>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    pub compressed_nodes: usize,
    pub bytes_saved_by_compression: usize,
    pub evicted_nodes: usize,
    pub evicted_node_ids: Vec<NodeId>,
    pub removed_branches: Vec<BranchId>,
    pub bytes_freed_by_eviction: usize,
    pub remaining_memory_bytes: usize,
    pub budget_satisfied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitOutcome {
    pub node_id: NodeId,
    pub branch_id: BranchId,
    pub coalesced: bool,
    pub created_new_branch: bool,
    pub promoted_to_keyframe: bool,
    pub prune_report: PruneReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationResult {
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub active_branch: BranchId,
    pub steps_traversed: usize,
    pub replayed_from_keyframe: bool,
    pub verified_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryStats {
    pub total_memory_bytes: usize,
    pub memory_cap_bytes: usize,
    pub utilization_bps: u16,
    pub total_uncompressed_payload_bytes: usize,
    pub total_stored_payload_bytes: usize,
    pub compression_ratio_bps: u16,
    pub node_count: usize,
    pub branch_count: usize,
    pub checkpoint_count: usize,
    pub keyframe_count: usize,
    pub delta_count: usize,
    pub max_tree_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    pub verified_nodes: usize,
    pub verified_branches: usize,
    pub verified_checkpoints: usize,
    pub tracked_memory_bytes: usize,
    pub budget_satisfied: bool,
    pub tree_digest: u64,
}

#[derive(Debug, Clone)]
pub struct UndoHistoryTree {
    config: HistoryBudgetConfig,
    nodes: BTreeMap<NodeId, HistoryNode>,
    branches: BTreeMap<BranchId, BranchMeta>,
    checkpoints: BTreeMap<CheckpointId, Checkpoint>,
    live_state: BTreeMap<String, Vec<u8>>,
    current_node: NodeId,
    active_branch: BranchId,
    preferred_child: BTreeMap<NodeId, NodeId>,
    active_tx: Option<ActiveTransaction>,
    next_node_id: u64,
    next_branch_id: u64,
    next_checkpoint_id: u64,
    next_tx_id: u64,
    access_seq: u64,
    last_timestamp_ms: u64,
    total_memory_bytes: usize,
}

impl UndoHistoryTree {
    pub fn new(
        config: HistoryBudgetConfig,
        initial_state: BTreeMap<String, Vec<u8>>,
        created_at_ms: u64,
    ) -> Result<Self, HistorySpecError> {
        config.validate()?;
        for key in initial_state.keys() {
            if key.trim().is_empty() {
                return Err(HistorySpecError::EmptyIdentifier {
                    kind: String::from("初始状态键"),
                });
            }
        }
        let root_id = NodeId(0);
        let main_branch_id = BranchId(0);
        let state_checksum = compute_state_checksum(&initial_state);
        let payload =
            NodePayload::from_snapshot(&initial_state, false, config.min_compression_gain_bytes);
        let root_label = String::from("初始工程快照");
        let memory_bytes = HistoryNode::compute_memory_bytes(&root_label, None, &payload);
        let root_node = HistoryNode {
            id: root_id,
            parent: None,
            children: BTreeSet::new(),
            branch_id: main_branch_id,
            label: root_label,
            domain: EditDomain::ProjectMeta,
            coalesce_group: None,
            created_at_ms,
            last_accessed_seq: 1,
            payload,
            memory_bytes,
            state_checksum,
            delta_depth_from_keyframe: 0,
            coalesced_count: 1,
            pinned_checkpoints: BTreeSet::new(),
        };
        let main_branch = BranchMeta {
            id: main_branch_id,
            name: String::from("主历史分支"),
            fork_node: root_id,
            head_node: root_id,
            created_at_ms,
            last_active_seq: 1,
            protected: true,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root_node);
        let mut branches = BTreeMap::new();
        branches.insert(main_branch_id, main_branch);
        Ok(Self {
            config,
            nodes,
            branches,
            checkpoints: BTreeMap::new(),
            live_state: initial_state,
            current_node: root_id,
            active_branch: main_branch_id,
            preferred_child: BTreeMap::new(),
            active_tx: None,
            next_node_id: 1,
            next_branch_id: 1,
            next_checkpoint_id: 1,
            next_tx_id: 1,
            access_seq: 1,
            last_timestamp_ms: created_at_ms,
            total_memory_bytes: memory_bytes,
        })
    }

    pub fn config(&self) -> &HistoryBudgetConfig {
        &self.config
    }

    pub fn current_node_id(&self) -> NodeId {
        self.current_node
    }

    pub fn active_branch_id(&self) -> BranchId {
        self.active_branch
    }

    pub fn live_state(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.live_state
    }

    pub fn node(&self, node_id: NodeId) -> Option<&HistoryNode> {
        self.nodes.get(&node_id)
    }

    pub fn branch(&self, branch_id: BranchId) -> Option<&BranchMeta> {
        self.branches.get(&branch_id)
    }

    pub fn checkpoint(&self, checkpoint_id: CheckpointId) -> Option<&Checkpoint> {
        self.checkpoints.get(&checkpoint_id)
    }

    pub fn all_nodes(&self) -> &BTreeMap<NodeId, HistoryNode> {
        &self.nodes
    }

    pub fn all_branches(&self) -> &BTreeMap<BranchId, BranchMeta> {
        &self.branches
    }

    pub fn all_checkpoints(&self) -> &BTreeMap<CheckpointId, Checkpoint> {
        &self.checkpoints
    }

    pub fn begin_transaction(
        &mut self,
        label: impl Into<String>,
        domain: EditDomain,
        coalesce_group: Option<String>,
        timestamp_ms: u64,
    ) -> Result<TransactionId, HistorySpecError> {
        if let Some(existing) = &self.active_tx {
            return Err(HistorySpecError::TransactionAlreadyOpen {
                active_id: existing.id,
            });
        }
        self.check_monotonic_timestamp(timestamp_ms)?;
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(HistorySpecError::EmptyIdentifier {
                kind: String::from("事务标签"),
            });
        }
        if let Some(ref group) = coalesce_group
            && group.trim().is_empty()
        {
            return Err(HistorySpecError::EmptyIdentifier {
                kind: String::from("合并分组标识"),
            });
        }
        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id += 1;
        self.active_tx = Some(ActiveTransaction {
            id: tx_id,
            label: label_str,
            domain,
            coalesce_group,
            started_at_ms: timestamp_ms,
            staged_changes: BTreeMap::new(),
        });
        Ok(tx_id)
    }

    pub fn stage_set(
        &mut self,
        key: impl Into<String>,
        value: Vec<u8>,
    ) -> Result<(), HistorySpecError> {
        let tx = self
            .active_tx
            .as_mut()
            .ok_or(HistorySpecError::NoActiveTransaction)?;
        let key_str = key.into();
        if key_str.trim().is_empty() {
            return Err(HistorySpecError::EmptyIdentifier {
                kind: String::from("状态键"),
            });
        }
        tx.staged_changes.insert(key_str, Some(value));
        Ok(())
    }

    pub fn stage_remove(&mut self, key: impl Into<String>) -> Result<(), HistorySpecError> {
        let tx = self
            .active_tx
            .as_mut()
            .ok_or(HistorySpecError::NoActiveTransaction)?;
        let key_str = key.into();
        if key_str.trim().is_empty() {
            return Err(HistorySpecError::EmptyIdentifier {
                kind: String::from("状态键"),
            });
        }
        tx.staged_changes.insert(key_str, None);
        Ok(())
    }

    pub fn rollback_transaction(&mut self) -> Result<(), HistorySpecError> {
        if self.active_tx.is_none() {
            return Err(HistorySpecError::NoActiveTransaction);
        }
        self.active_tx = None;
        Ok(())
    }

    pub fn commit_transaction(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<CommitOutcome, HistorySpecError> {
        self.check_monotonic_timestamp(timestamp_ms)?;
        let tx = self
            .active_tx
            .take()
            .ok_or(HistorySpecError::NoActiveTransaction)?;
        if timestamp_ms < tx.started_at_ms {
            self.active_tx = Some(tx);
            return Err(HistorySpecError::NonMonotonicTimestamp {
                previous_ms: self.last_timestamp_ms,
                provided_ms: timestamp_ms,
            });
        }

        let mut ops = Vec::new();
        for (key, maybe_after) in &tx.staged_changes {
            let before = self.live_state.get(key).cloned();
            match (before, maybe_after) {
                (b, Some(a)) => {
                    if b.as_ref() != Some(a) {
                        ops.push(StateOp::Set {
                            key: key.clone(),
                            before: b,
                            after: a.clone(),
                        });
                    }
                }
                (Some(b), None) => {
                    ops.push(StateOp::Remove {
                        key: key.clone(),
                        before: b,
                    });
                }
                (None, None) => {}
            }
        }

        if ops.is_empty() {
            return Err(HistorySpecError::EmptyTransaction);
        }

        let delta = StateDelta::new(ops);
        let mut next_state = self.live_state.clone();
        delta.apply_forward(&mut next_state)?;
        let next_checksum = compute_state_checksum(&next_state);

        self.last_timestamp_ms = timestamp_ms;
        let seq = self.bump_access_seq();

        let can_coalesce = self.can_coalesce_into_current(&tx, timestamp_ms);
        if can_coalesce {
            let current_id = self.current_node;
            let (old_mem, new_mem) = {
                let current_node =
                    self.nodes
                        .get_mut(&current_id)
                        .ok_or(HistorySpecError::NodeNotFound {
                            node_id: current_id,
                        })?;
                let old_mem = current_node.memory_bytes;
                let new_payload = match &current_node.payload {
                    NodePayload::DeltaPatch { .. } => {
                        let prev_delta = current_node.payload.decode_delta(current_id)?;
                        let merged = prev_delta.coalesce_with(&delta)?;
                        NodePayload::from_delta(
                            &merged,
                            false,
                            self.config.min_compression_gain_bytes,
                        )
                    }
                    NodePayload::FullSnapshot { .. } => NodePayload::from_snapshot(
                        &next_state,
                        false,
                        self.config.min_compression_gain_bytes,
                    ),
                };
                current_node.label = tx.label;
                current_node.created_at_ms = timestamp_ms;
                current_node.last_accessed_seq = seq;
                current_node.coalesced_count += 1;
                current_node.state_checksum = next_checksum;
                current_node.payload = new_payload;
                let new_mem = HistoryNode::compute_memory_bytes(
                    &current_node.label,
                    current_node.coalesce_group.as_deref(),
                    &current_node.payload,
                );
                current_node.memory_bytes = new_mem;
                (old_mem, new_mem)
            };
            self.total_memory_bytes = self
                .total_memory_bytes
                .saturating_sub(old_mem)
                .saturating_add(new_mem);
            self.live_state = next_state;
            if let Some(br) = self.branches.get_mut(&self.active_branch) {
                br.last_active_seq = seq;
            }
            let prune_report = self.enforce_memory_budget()?;
            return Ok(CommitOutcome {
                node_id: current_id,
                branch_id: self.active_branch,
                coalesced: true,
                created_new_branch: false,
                promoted_to_keyframe: false,
                prune_report,
            });
        }

        let current_has_children = self
            .nodes
            .get(&self.current_node)
            .map(|n| !n.children.is_empty())
            .unwrap_or(false);

        let (target_branch_id, created_new_branch) = if current_has_children {
            if self.branches.len() >= self.config.max_branches {
                return Err(HistorySpecError::BranchLimitReached {
                    max_branches: self.config.max_branches,
                });
            }
            let new_branch_id = BranchId(self.next_branch_id);
            self.next_branch_id += 1;
            let branch_name = format!("分叉分支-{}", new_branch_id.0);
            self.branches.insert(
                new_branch_id,
                BranchMeta {
                    id: new_branch_id,
                    name: branch_name,
                    fork_node: self.current_node,
                    head_node: self.current_node,
                    created_at_ms: timestamp_ms,
                    last_active_seq: seq,
                    protected: false,
                },
            );
            (new_branch_id, true)
        } else {
            (self.active_branch, false)
        };

        let parent_id = self.current_node;
        let parent_delta_depth = self
            .nodes
            .get(&parent_id)
            .ok_or(HistorySpecError::NodeNotFound { node_id: parent_id })?
            .delta_depth_from_keyframe;

        let promote_keyframe = parent_delta_depth + 1 >= self.config.max_delta_chain_depth;
        let payload = if promote_keyframe {
            NodePayload::from_snapshot(&next_state, false, self.config.min_compression_gain_bytes)
        } else {
            NodePayload::from_delta(&delta, false, self.config.min_compression_gain_bytes)
        };

        let new_node_id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        let memory_bytes =
            HistoryNode::compute_memory_bytes(&tx.label, tx.coalesce_group.as_deref(), &payload);

        let new_node = HistoryNode {
            id: new_node_id,
            parent: Some(parent_id),
            children: BTreeSet::new(),
            branch_id: target_branch_id,
            label: tx.label,
            domain: tx.domain,
            coalesce_group: tx.coalesce_group,
            created_at_ms: timestamp_ms,
            last_accessed_seq: seq,
            payload,
            memory_bytes,
            state_checksum: next_checksum,
            delta_depth_from_keyframe: if promote_keyframe {
                0
            } else {
                parent_delta_depth + 1
            },
            coalesced_count: 1,
            pinned_checkpoints: BTreeSet::new(),
        };

        if let Some(parent_node) = self.nodes.get_mut(&parent_id) {
            parent_node.children.insert(new_node_id);
            parent_node.last_accessed_seq = seq;
        }
        self.nodes.insert(new_node_id, new_node);
        self.preferred_child.insert(parent_id, new_node_id);
        self.total_memory_bytes = self.total_memory_bytes.saturating_add(memory_bytes);
        self.current_node = new_node_id;
        self.active_branch = target_branch_id;
        self.live_state = next_state;

        if let Some(br) = self.branches.get_mut(&target_branch_id) {
            br.head_node = new_node_id;
            br.last_active_seq = seq;
        }

        let prune_report = self.enforce_memory_budget()?;

        Ok(CommitOutcome {
            node_id: new_node_id,
            branch_id: target_branch_id,
            coalesced: false,
            created_new_branch,
            promoted_to_keyframe: promote_keyframe,
            prune_report,
        })
    }

    pub fn undo(&mut self, steps: usize) -> Result<NavigationResult, HistorySpecError> {
        if steps == 0 {
            let checksum = self.current_checksum()?;
            return Ok(NavigationResult {
                from_node: self.current_node,
                to_node: self.current_node,
                active_branch: self.active_branch,
                steps_traversed: 0,
                replayed_from_keyframe: false,
                verified_checksum: checksum,
            });
        }
        let from_node = self.current_node;
        let mut cursor = from_node;
        let mut traversed = 0usize;
        for _ in 0..steps {
            let parent = self
                .nodes
                .get(&cursor)
                .ok_or(HistorySpecError::NodeNotFound { node_id: cursor })?
                .parent;
            match parent {
                Some(p) => {
                    cursor = p;
                    traversed += 1;
                }
                None => {
                    if traversed == 0 {
                        return Err(HistorySpecError::CannotUndoAtRoot);
                    }
                    break;
                }
            }
        }
        self.checkout_node(cursor)
    }

    pub fn redo(&mut self, steps: usize) -> Result<NavigationResult, HistorySpecError> {
        if steps == 0 {
            let checksum = self.current_checksum()?;
            return Ok(NavigationResult {
                from_node: self.current_node,
                to_node: self.current_node,
                active_branch: self.active_branch,
                steps_traversed: 0,
                replayed_from_keyframe: false,
                verified_checksum: checksum,
            });
        }
        let from_node = self.current_node;
        let mut cursor = from_node;
        let mut traversed = 0usize;
        for _ in 0..steps {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(HistorySpecError::NodeNotFound { node_id: cursor })?;
            if node.children.is_empty() {
                if traversed == 0 {
                    return Err(HistorySpecError::CannotRedoAtLeaf { node_id: cursor });
                }
                break;
            }
            let next_child = if let Some(&pref) = self.preferred_child.get(&cursor)
                && node.children.contains(&pref)
            {
                pref
            } else if let Some(&same_branch) = node.children.iter().find(|cid| {
                self.nodes
                    .get(cid)
                    .map(|n| n.branch_id == self.active_branch)
                    .unwrap_or(false)
            }) {
                same_branch
            } else {
                *node
                    .children
                    .iter()
                    .next_back()
                    .ok_or(HistorySpecError::CannotRedoAtLeaf { node_id: cursor })?
            };
            cursor = next_child;
            traversed += 1;
        }
        self.checkout_node(cursor)
    }

    pub fn redo_via_child(
        &mut self,
        child_id: NodeId,
    ) -> Result<NavigationResult, HistorySpecError> {
        let parent_id = self.current_node;
        let is_child = self
            .nodes
            .get(&parent_id)
            .ok_or(HistorySpecError::NodeNotFound { node_id: parent_id })?
            .children
            .contains(&child_id);
        if !is_child {
            return Err(HistorySpecError::InvalidChildTransition {
                parent_id,
                child_id,
            });
        }
        self.preferred_child.insert(parent_id, child_id);
        self.checkout_node(child_id)
    }

    pub fn switch_branch(
        &mut self,
        branch_id: BranchId,
    ) -> Result<NavigationResult, HistorySpecError> {
        let head = self
            .branches
            .get(&branch_id)
            .ok_or(HistorySpecError::BranchNotFound { branch_id })?
            .head_node;
        let mut res = self.checkout_node(head)?;
        self.active_branch = branch_id;
        res.active_branch = branch_id;
        let seq = self.bump_access_seq();
        if let Some(br) = self.branches.get_mut(&branch_id) {
            br.last_active_seq = seq;
        }
        Ok(res)
    }

    pub fn set_branch_protected(
        &mut self,
        branch_id: BranchId,
        protected: bool,
    ) -> Result<(), HistorySpecError> {
        let br = self
            .branches
            .get_mut(&branch_id)
            .ok_or(HistorySpecError::BranchNotFound { branch_id })?;
        br.protected = protected;
        Ok(())
    }

    pub fn find_lca(&self, a: NodeId, b: NodeId) -> Result<NodeId, HistorySpecError> {
        if !self.nodes.contains_key(&a) {
            return Err(HistorySpecError::NodeNotFound { node_id: a });
        }
        if !self.nodes.contains_key(&b) {
            return Err(HistorySpecError::NodeNotFound { node_id: b });
        }
        let mut ancestors_a = BTreeSet::new();
        let mut cur = Some(a);
        while let Some(id) = cur {
            ancestors_a.insert(id);
            cur = self.nodes.get(&id).and_then(|n| n.parent);
        }
        let mut cur_b = Some(b);
        while let Some(id) = cur_b {
            if ancestors_a.contains(&id) {
                return Ok(id);
            }
            cur_b = self.nodes.get(&id).and_then(|n| n.parent);
        }
        Err(HistorySpecError::IntegrityViolation {
            detail: format!("节点 {} 与节点 {} 缺少公共祖先", a.0, b.0),
        })
    }

    pub fn checkout_node(&mut self, target: NodeId) -> Result<NavigationResult, HistorySpecError> {
        if !self.nodes.contains_key(&target) {
            return Err(HistorySpecError::NodeNotFound { node_id: target });
        }
        let from_node = self.current_node;
        if from_node == target {
            let checksum = self.current_checksum()?;
            return Ok(NavigationResult {
                from_node,
                to_node: target,
                active_branch: self.active_branch,
                steps_traversed: 0,
                replayed_from_keyframe: false,
                verified_checksum: checksum,
            });
        }

        let lca = self.find_lca(from_node, target)?;
        let up_path = self.collect_path_up_to(from_node, lca)?;
        let down_path = self.collect_path_down_from(lca, target)?;
        let total_lca_steps = up_path.len() + down_path.len();

        let can_walk_deltas = up_path.iter().all(|id| {
            self.nodes
                .get(id)
                .map(|n| !n.payload.is_keyframe())
                .unwrap_or(false)
        }) && down_path.iter().all(|id| {
            self.nodes
                .get(id)
                .map(|n| !n.payload.is_keyframe())
                .unwrap_or(false)
        });

        let (new_state, replayed_from_keyframe, steps_traversed) =
            if can_walk_deltas && total_lca_steps <= self.config.max_delta_chain_depth {
                let mut state = self.live_state.clone();
                for &id in &up_path {
                    let delta = self
                        .nodes
                        .get(&id)
                        .ok_or(HistorySpecError::NodeNotFound { node_id: id })?
                        .payload
                        .decode_delta(id)?;
                    delta.apply_backward(&mut state)?;
                }
                for &id in &down_path {
                    let delta = self
                        .nodes
                        .get(&id)
                        .ok_or(HistorySpecError::NodeNotFound { node_id: id })?
                        .payload
                        .decode_delta(id)?;
                    delta.apply_forward(&mut state)?;
                }
                (state, false, total_lca_steps)
            } else {
                let (state, replay_steps) = self.materialize_state_with_steps(target)?;
                (state, true, replay_steps)
            };

        let expected_checksum = self
            .nodes
            .get(&target)
            .ok_or(HistorySpecError::NodeNotFound { node_id: target })?
            .state_checksum;
        let actual_checksum = compute_state_checksum(&new_state);
        if actual_checksum != expected_checksum {
            return Err(HistorySpecError::ChecksumMismatch {
                node_id: target,
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }

        let seq = self.bump_access_seq();
        let target_branch = self
            .nodes
            .get(&target)
            .ok_or(HistorySpecError::NodeNotFound { node_id: target })?
            .branch_id;
        if let Some(node) = self.nodes.get_mut(&target) {
            node.last_accessed_seq = seq;
        }
        for pair in down_path.windows(2) {
            self.preferred_child.insert(pair[0], pair[1]);
        }
        if let Some(&first_down) = down_path.first() {
            self.preferred_child.insert(lca, first_down);
        }

        self.live_state = new_state;
        self.current_node = target;
        self.active_branch = target_branch;
        if let Some(br) = self.branches.get_mut(&target_branch) {
            br.last_active_seq = seq;
        }

        Ok(NavigationResult {
            from_node,
            to_node: target,
            active_branch: target_branch,
            steps_traversed,
            replayed_from_keyframe,
            verified_checksum: actual_checksum,
        })
    }

    pub fn materialize_state(
        &self,
        node_id: NodeId,
    ) -> Result<BTreeMap<String, Vec<u8>>, HistorySpecError> {
        let (state, _) = self.materialize_state_with_steps(node_id)?;
        let expected = self
            .nodes
            .get(&node_id)
            .ok_or(HistorySpecError::NodeNotFound { node_id })?
            .state_checksum;
        let actual = compute_state_checksum(&state);
        if actual != expected {
            return Err(HistorySpecError::ChecksumMismatch {
                node_id,
                expected,
                actual,
            });
        }
        Ok(state)
    }

    pub fn pin_checkpoint(
        &mut self,
        node_id: NodeId,
        name: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<CheckpointId, HistorySpecError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(HistorySpecError::NodeNotFound { node_id });
        }
        self.check_monotonic_timestamp(timestamp_ms)?;
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(HistorySpecError::EmptyIdentifier {
                kind: String::from("检查点名称"),
            });
        }
        self.last_timestamp_ms = timestamp_ms;
        let cp_id = CheckpointId(self.next_checkpoint_id);
        self.next_checkpoint_id += 1;
        let seq = self.bump_access_seq();
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.pinned_checkpoints.insert(cp_id);
            node.last_accessed_seq = seq;
        }
        self.checkpoints.insert(
            cp_id,
            Checkpoint {
                id: cp_id,
                node_id,
                name: name_str,
                created_at_ms: timestamp_ms,
            },
        );
        Ok(cp_id)
    }

    pub fn unpin_checkpoint(
        &mut self,
        checkpoint_id: CheckpointId,
    ) -> Result<PruneReport, HistorySpecError> {
        let cp = self
            .checkpoints
            .remove(&checkpoint_id)
            .ok_or(HistorySpecError::CheckpointNotFound { checkpoint_id })?;
        if let Some(node) = self.nodes.get_mut(&cp.node_id) {
            node.pinned_checkpoints.remove(&checkpoint_id);
        }
        self.enforce_memory_budget()
    }

    pub fn promote_node_to_keyframe(&mut self, node_id: NodeId) -> Result<bool, HistorySpecError> {
        let is_already = self
            .nodes
            .get(&node_id)
            .ok_or(HistorySpecError::NodeNotFound { node_id })?
            .payload
            .is_keyframe();
        if is_already {
            return Ok(false);
        }
        let state = self.materialize_state(node_id)?;
        let new_payload =
            NodePayload::from_snapshot(&state, true, self.config.min_compression_gain_bytes);
        let (old_mem, new_mem) = {
            let node = self
                .nodes
                .get_mut(&node_id)
                .ok_or(HistorySpecError::NodeNotFound { node_id })?;
            let old_mem = node.memory_bytes;
            node.payload = new_payload;
            node.delta_depth_from_keyframe = 0;
            let new_mem = HistoryNode::compute_memory_bytes(
                &node.label,
                node.coalesce_group.as_deref(),
                &node.payload,
            );
            node.memory_bytes = new_mem;
            (old_mem, new_mem)
        };
        self.total_memory_bytes = self
            .total_memory_bytes
            .saturating_sub(old_mem)
            .saturating_add(new_mem);
        self.recompute_descendant_delta_depths(node_id);
        Ok(true)
    }

    pub fn enforce_memory_budget(&mut self) -> Result<PruneReport, HistorySpecError> {
        let mut compressed_nodes = 0usize;
        let mut bytes_saved_by_compression = 0usize;
        let soft_limit = self.config.soft_watermark_bytes();

        if self.total_memory_bytes > soft_limit {
            let mut candidates: Vec<(u64, NodeId)> = self
                .nodes
                .values()
                .filter(|n| n.payload.codec() == CompressionCodec::None)
                .map(|n| (n.last_accessed_seq, n.id))
                .collect();
            candidates.sort();

            for (_, id) in candidates {
                if self.total_memory_bytes <= soft_limit {
                    break;
                }
                if let Some(node) = self.nodes.get_mut(&id) {
                    let saved = node
                        .payload
                        .try_compress(self.config.min_compression_gain_bytes);
                    if saved > 0 {
                        node.memory_bytes = node.memory_bytes.saturating_sub(saved);
                        self.total_memory_bytes = self.total_memory_bytes.saturating_sub(saved);
                        compressed_nodes += 1;
                        bytes_saved_by_compression += saved;
                    }
                }
            }
        }

        let mut evicted_node_ids = Vec::new();
        let mut removed_branches = Vec::new();
        let mut bytes_freed_by_eviction = 0usize;

        while self.total_memory_bytes > self.config.memory_cap_bytes
            || self.nodes.len() > self.config.max_nodes
        {
            let protected_nodes = self.compute_protected_nodes();
            let Some(victim_id) = self.select_eviction_victim(&protected_nodes) else {
                break;
            };
            let (freed, pruned_branch) = self.evict_leaf_node(victim_id)?;
            bytes_freed_by_eviction += freed;
            evicted_node_ids.push(victim_id);
            if let Some(bid) = pruned_branch {
                removed_branches.push(bid);
            }
        }

        let budget_satisfied = self.total_memory_bytes <= self.config.memory_cap_bytes
            && self.nodes.len() <= self.config.max_nodes;

        Ok(PruneReport {
            compressed_nodes,
            bytes_saved_by_compression,
            evicted_nodes: evicted_node_ids.len(),
            evicted_node_ids,
            removed_branches,
            bytes_freed_by_eviction,
            remaining_memory_bytes: self.total_memory_bytes,
            budget_satisfied,
        })
    }

    pub fn memory_stats(&self) -> MemoryStats {
        let mut total_uncompressed = 0usize;
        let mut total_stored = 0usize;
        let mut keyframe_count = 0usize;
        let mut delta_count = 0usize;
        for node in self.nodes.values() {
            total_uncompressed += node.payload.uncompressed_bytes();
            total_stored += node.payload.stored_bytes();
            if node.payload.is_keyframe() {
                keyframe_count += 1;
            } else {
                delta_count += 1;
            }
        }
        let utilization_bps = if self.config.memory_cap_bytes == 0 {
            0
        } else {
            ((self.total_memory_bytes as u128 * 10_000) / self.config.memory_cap_bytes as u128)
                .min(u128::from(u16::MAX)) as u16
        };
        let compression_ratio_bps = if total_uncompressed == 0 {
            10_000
        } else {
            ((total_stored as u128 * 10_000) / total_uncompressed as u128).min(u128::from(u16::MAX))
                as u16
        };
        let max_tree_depth = self.compute_max_tree_depth();
        MemoryStats {
            total_memory_bytes: self.total_memory_bytes,
            memory_cap_bytes: self.config.memory_cap_bytes,
            utilization_bps,
            total_uncompressed_payload_bytes: total_uncompressed,
            total_stored_payload_bytes: total_stored,
            compression_ratio_bps,
            node_count: self.nodes.len(),
            branch_count: self.branches.len(),
            checkpoint_count: self.checkpoints.len(),
            keyframe_count,
            delta_count,
            max_tree_depth,
        }
    }

    pub fn verify_tree_integrity(&self) -> Result<IntegrityReport, HistorySpecError> {
        let root_id = NodeId(0);
        if !self.nodes.contains_key(&root_id) {
            return Err(HistorySpecError::IntegrityViolation {
                detail: String::from("缺少根节点 0"),
            });
        }
        if !self.nodes.contains_key(&self.current_node) {
            return Err(HistorySpecError::IntegrityViolation {
                detail: format!("当前游标节点 {} 不存在", self.current_node.0),
            });
        }

        let mut visited = BTreeSet::new();
        let mut stack = vec![root_id];
        let mut recomputed_memory = 0usize;

        while let Some(id) = stack.pop() {
            if !visited.insert(id) {
                return Err(HistorySpecError::IntegrityViolation {
                    detail: format!("检测到历史图存在环路或重复引用，节点 {}", id.0),
                });
            }
            let node = self
                .nodes
                .get(&id)
                .ok_or(HistorySpecError::NodeNotFound { node_id: id })?;
            let expected_mem = HistoryNode::compute_memory_bytes(
                &node.label,
                node.coalesce_group.as_deref(),
                &node.payload,
            );
            if node.memory_bytes != expected_mem {
                return Err(HistorySpecError::IntegrityViolation {
                    detail: format!(
                        "节点 {} 内存记账不一致：记录 {} 字节，实际 {} 字节",
                        id.0, node.memory_bytes, expected_mem
                    ),
                });
            }
            recomputed_memory += expected_mem;
            let _ = self.materialize_state(id)?;

            for &child_id in &node.children {
                let child =
                    self.nodes
                        .get(&child_id)
                        .ok_or(HistorySpecError::IntegrityViolation {
                            detail: format!("节点 {} 引用了不存在的子节点 {}", id.0, child_id.0),
                        })?;
                if child.parent != Some(id) {
                    return Err(HistorySpecError::IntegrityViolation {
                        detail: format!("节点 {} 与子节点 {} 的父子指针不对称", id.0, child_id.0),
                    });
                }
                stack.push(child_id);
            }
        }

        if visited.len() != self.nodes.len() {
            return Err(HistorySpecError::IntegrityViolation {
                detail: format!(
                    "存在孤立不可达节点：总节点 {}，从根可达 {}",
                    self.nodes.len(),
                    visited.len()
                ),
            });
        }
        if recomputed_memory != self.total_memory_bytes {
            return Err(HistorySpecError::IntegrityViolation {
                detail: format!(
                    "总内存统计不一致：记账 {} 字节，汇总 {} 字节",
                    self.total_memory_bytes, recomputed_memory
                ),
            });
        }

        for (bid, br) in &self.branches {
            if !self.nodes.contains_key(&br.head_node) {
                return Err(HistorySpecError::IntegrityViolation {
                    detail: format!("分支 {} 指向不存在的末端节点 {}", bid.0, br.head_node.0),
                });
            }
            if !self.nodes.contains_key(&br.fork_node) {
                return Err(HistorySpecError::IntegrityViolation {
                    detail: format!("分支 {} 指向不存在的分叉节点 {}", bid.0, br.fork_node.0),
                });
            }
        }

        for (cid, cp) in &self.checkpoints {
            let node = self
                .nodes
                .get(&cp.node_id)
                .ok_or(HistorySpecError::IntegrityViolation {
                    detail: format!("检查点 {} 指向不存在的节点 {}", cid.0, cp.node_id.0),
                })?;
            if !node.pinned_checkpoints.contains(cid) {
                return Err(HistorySpecError::IntegrityViolation {
                    detail: format!(
                        "检查点 {} 未在目标节点 {} 的固定集合中登记",
                        cid.0, cp.node_id.0
                    ),
                });
            }
        }

        let live_checksum = compute_state_checksum(&self.live_state);
        let current_expected = self
            .nodes
            .get(&self.current_node)
            .ok_or(HistorySpecError::NodeNotFound {
                node_id: self.current_node,
            })?
            .state_checksum;
        if live_checksum != current_expected {
            return Err(HistorySpecError::ChecksumMismatch {
                node_id: self.current_node,
                expected: current_expected,
                actual: live_checksum,
            });
        }

        let mut digest_buf = Vec::new();
        for node in self.nodes.values() {
            digest_buf.extend_from_slice(&node.id.0.to_le_bytes());
            digest_buf.extend_from_slice(&node.state_checksum.to_le_bytes());
            digest_buf.extend_from_slice(&(node.memory_bytes as u64).to_le_bytes());
        }
        let tree_digest = fnv1a_64(&digest_buf);

        Ok(IntegrityReport {
            verified_nodes: self.nodes.len(),
            verified_branches: self.branches.len(),
            verified_checkpoints: self.checkpoints.len(),
            tracked_memory_bytes: self.total_memory_bytes,
            budget_satisfied: self.total_memory_bytes <= self.config.memory_cap_bytes
                && self.nodes.len() <= self.config.max_nodes,
            tree_digest,
        })
    }

    pub fn to_canonical_report(&self) -> String {
        let stats = self.memory_stats();
        let mut lines = Vec::new();
        lines.push(String::from("【撤销重做历史分支树与内存配额报告】"));
        lines.push(format!(
            "当前节点：#{} | 活跃分支：#{} | 修剪策略：{}",
            self.current_node.0,
            self.active_branch.0,
            self.config.eviction_policy.display_zh()
        ));
        lines.push(format!(
            "内存占用：{}/{} 字节（利用率 {} bps）| 载荷压缩比：{} bps",
            stats.total_memory_bytes,
            stats.memory_cap_bytes,
            stats.utilization_bps,
            stats.compression_ratio_bps
        ));
        lines.push(format!(
            "拓扑统计：节点 {}（关键帧 {}，差分 {}）| 分支 {} | 固定检查点 {} | 最大深度 {}",
            stats.node_count,
            stats.keyframe_count,
            stats.delta_count,
            stats.branch_count,
            stats.checkpoint_count,
            stats.max_tree_depth
        ));
        lines.push(String::from("分支列表："));
        for br in self.branches.values() {
            let protect_tag = if br.protected {
                "受保护"
            } else {
                "可修剪"
            };
            lines.push(format!(
                "- 分支 #{}「{}」：分叉自 #{}，末端 #{}，状态：{}",
                br.id.0, br.name, br.fork_node.0, br.head_node.0, protect_tag
            ));
        }
        if !self.checkpoints.is_empty() {
            lines.push(String::from("固定检查点："));
            for cp in self.checkpoints.values() {
                lines.push(format!(
                    "- 检查点 #{}「{}」：绑定节点 #{}（时间戳 {} 毫秒）",
                    cp.id.0, cp.name, cp.node_id.0, cp.created_at_ms
                ));
            }
        }
        lines.join("\n")
    }

    fn check_monotonic_timestamp(&self, timestamp_ms: u64) -> Result<(), HistorySpecError> {
        if timestamp_ms < self.last_timestamp_ms {
            return Err(HistorySpecError::NonMonotonicTimestamp {
                previous_ms: self.last_timestamp_ms,
                provided_ms: timestamp_ms,
            });
        }
        Ok(())
    }

    fn bump_access_seq(&mut self) -> u64 {
        self.access_seq += 1;
        self.access_seq
    }

    fn current_checksum(&self) -> Result<u64, HistorySpecError> {
        self.nodes
            .get(&self.current_node)
            .map(|n| n.state_checksum)
            .ok_or(HistorySpecError::NodeNotFound {
                node_id: self.current_node,
            })
    }

    fn can_coalesce_into_current(&self, tx: &ActiveTransaction, timestamp_ms: u64) -> bool {
        if self.current_node == NodeId(0) {
            return false;
        }
        let Some(ref tx_group) = tx.coalesce_group else {
            return false;
        };
        let Some(node) = self.nodes.get(&self.current_node) else {
            return false;
        };
        if !node.children.is_empty() || !node.pinned_checkpoints.is_empty() {
            return false;
        }
        if node.domain != tx.domain {
            return false;
        }
        if node.coalesce_group.as_deref() != Some(tx_group.as_str()) {
            return false;
        }
        if node.coalesced_count >= self.config.max_coalesce_ops {
            return false;
        }
        timestamp_ms.saturating_sub(node.created_at_ms) <= self.config.coalesce_window_ms
    }

    fn collect_path_up_to(
        &self,
        start: NodeId,
        ancestor: NodeId,
    ) -> Result<Vec<NodeId>, HistorySpecError> {
        let mut path = Vec::new();
        let mut cur = start;
        while cur != ancestor {
            path.push(cur);
            cur = self
                .nodes
                .get(&cur)
                .ok_or(HistorySpecError::NodeNotFound { node_id: cur })?
                .parent
                .ok_or(HistorySpecError::IntegrityViolation {
                    detail: format!("节点 {} 无法回溯至公共祖先 {}", start.0, ancestor.0),
                })?;
        }
        Ok(path)
    }

    fn collect_path_down_from(
        &self,
        ancestor: NodeId,
        target: NodeId,
    ) -> Result<Vec<NodeId>, HistorySpecError> {
        let mut rev_path = self.collect_path_up_to(target, ancestor)?;
        rev_path.reverse();
        Ok(rev_path)
    }

    fn materialize_state_with_steps(
        &self,
        node_id: NodeId,
    ) -> Result<(BTreeMap<String, Vec<u8>>, usize), HistorySpecError> {
        let mut delta_chain = Vec::new();
        let mut cursor = node_id;
        let keyframe_id = loop {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(HistorySpecError::NodeNotFound { node_id: cursor })?;
            if node.payload.is_keyframe() {
                break cursor;
            }
            delta_chain.push(cursor);
            cursor = node.parent.ok_or(HistorySpecError::IntegrityViolation {
                detail: format!("节点 {} 向上回溯未找到关键帧快照", node_id.0),
            })?;
        };
        let mut state = self
            .nodes
            .get(&keyframe_id)
            .ok_or(HistorySpecError::NodeNotFound {
                node_id: keyframe_id,
            })?
            .payload
            .decode_snapshot(keyframe_id)?;
        delta_chain.reverse();
        let steps = delta_chain.len();
        for id in delta_chain {
            let delta = self
                .nodes
                .get(&id)
                .ok_or(HistorySpecError::NodeNotFound { node_id: id })?
                .payload
                .decode_delta(id)?;
            delta.apply_forward(&mut state)?;
        }
        Ok((state, steps))
    }

    fn recompute_descendant_delta_depths(&mut self, start_id: NodeId) {
        let mut stack = Vec::new();
        if let Some(start) = self.nodes.get(&start_id) {
            for &child in &start.children {
                stack.push((child, start.delta_depth_from_keyframe));
            }
        }
        while let Some((id, parent_depth)) = stack.pop() {
            let (new_depth, children) = if let Some(node) = self.nodes.get_mut(&id) {
                if node.payload.is_keyframe() {
                    node.delta_depth_from_keyframe = 0;
                } else {
                    node.delta_depth_from_keyframe = parent_depth + 1;
                }
                (
                    node.delta_depth_from_keyframe,
                    node.children.iter().copied().collect::<Vec<_>>(),
                )
            } else {
                continue;
            };
            for child in children {
                stack.push((child, new_depth));
            }
        }
    }

    fn compute_protected_nodes(&self) -> BTreeSet<NodeId> {
        let mut protected = BTreeSet::new();
        protected.insert(NodeId(0));
        self.mark_ancestors(self.current_node, &mut protected);
        for cp in self.checkpoints.values() {
            self.mark_ancestors(cp.node_id, &mut protected);
        }
        protected
    }

    fn mark_ancestors(&self, start: NodeId, set: &mut BTreeSet<NodeId>) {
        let mut cur = Some(start);
        while let Some(id) = cur {
            if !set.insert(id) {
                break;
            }
            cur = self.nodes.get(&id).and_then(|n| n.parent);
        }
    }

    fn select_eviction_victim(&self, protected_nodes: &BTreeSet<NodeId>) -> Option<NodeId> {
        let unprotected_branch_leaves: Vec<&HistoryNode> = self
            .nodes
            .values()
            .filter(|n| {
                n.children.is_empty()
                    && !protected_nodes.contains(&n.id)
                    && !self
                        .branches
                        .get(&n.branch_id)
                        .map(|b| b.protected)
                        .unwrap_or(false)
            })
            .collect();

        let all_evictable_leaves: Vec<&HistoryNode> = if !unprotected_branch_leaves.is_empty() {
            unprotected_branch_leaves
        } else {
            self.nodes
                .values()
                .filter(|n| n.children.is_empty() && !protected_nodes.contains(&n.id))
                .collect()
        };

        if all_evictable_leaves.is_empty() {
            return None;
        }

        match self.config.eviction_policy {
            EvictionPolicy::LruNonActiveBranchFirst => all_evictable_leaves
                .into_iter()
                .min_by_key(|n| {
                    let is_active_branch = u8::from(n.branch_id == self.active_branch);
                    (is_active_branch, n.last_accessed_seq, n.id)
                })
                .map(|n| n.id),
            EvictionPolicy::OldestLeafFirst => all_evictable_leaves
                .into_iter()
                .min_by_key(|n| (n.created_at_ms, n.id))
                .map(|n| n.id),
            EvictionPolicy::LargestPayloadFirst => all_evictable_leaves
                .into_iter()
                .min_by_key(|n| {
                    (
                        core::cmp::Reverse(n.memory_bytes),
                        n.last_accessed_seq,
                        n.id,
                    )
                })
                .map(|n| n.id),
            EvictionPolicy::StrictDepthBeforeBranch => all_evictable_leaves
                .into_iter()
                .min_by_key(|n| {
                    let depth = self.node_depth(n.id);
                    (core::cmp::Reverse(depth), n.last_accessed_seq, n.id)
                })
                .map(|n| n.id),
        }
    }

    fn evict_leaf_node(
        &mut self,
        victim_id: NodeId,
    ) -> Result<(usize, Option<BranchId>), HistorySpecError> {
        if victim_id == NodeId(0) {
            return Err(HistorySpecError::CannotRemoveRoot);
        }
        let victim = self
            .nodes
            .remove(&victim_id)
            .ok_or(HistorySpecError::NodeNotFound { node_id: victim_id })?;
        self.total_memory_bytes = self.total_memory_bytes.saturating_sub(victim.memory_bytes);
        self.preferred_child.remove(&victim_id);

        if let Some(parent_id) = victim.parent {
            if let Some(parent_node) = self.nodes.get_mut(&parent_id) {
                parent_node.children.remove(&victim_id);
            }
            if self.preferred_child.get(&parent_id) == Some(&victim_id) {
                self.preferred_child.remove(&parent_id);
            }
        }

        let mut removed_branch = None;
        if let Some(br) = self.branches.get_mut(&victim.branch_id)
            && br.head_node == victim_id
        {
            if let Some(parent_id) = victim.parent {
                br.head_node = parent_id;
                if br.id != BranchId(0) && br.head_node == br.fork_node {
                    let has_remaining_nodes =
                        self.nodes.values().any(|n| n.branch_id == victim.branch_id);
                    if !has_remaining_nodes {
                        self.branches.remove(&victim.branch_id);
                        removed_branch = Some(victim.branch_id);
                    }
                }
            }
        }

        Ok((victim.memory_bytes, removed_branch))
    }

    fn node_depth(&self, node_id: NodeId) -> usize {
        let mut depth = 0usize;
        let mut cur = self.nodes.get(&node_id).and_then(|n| n.parent);
        while let Some(id) = cur {
            depth += 1;
            cur = self.nodes.get(&id).and_then(|n| n.parent);
        }
        depth
    }

    fn compute_max_tree_depth(&self) -> usize {
        self.nodes
            .keys()
            .map(|&id| self.node_depth(id))
            .max()
            .unwrap_or(0)
    }
}
