use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const FRAME_MAGIC: [u8; 4] = *b"UDJR";
const FRAME_VERSION: u8 = 1;
const FRAME_HEADER_LEN: usize = 54;
const FRAME_TAIL_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalError {
    EmptyIdentifier(String),
    InvalidLimit(String),
    TransactionNotFound(u64),
    TransactionNotOpen(u64),
    DuplicateRecordSequence(u64),
    SequenceGap {
        expected: u64,
        actual: u64,
    },
    RecordLimitExceeded {
        max: usize,
    },
    PayloadTooLarge {
        size: usize,
        max: usize,
    },
    ChecksumMismatch {
        seq: u64,
        expected: u64,
        actual: u64,
    },
    HashChainBroken {
        seq: u64,
        expected: u64,
        actual: u64,
    },
    MissingCommitMarker(u64),
    TransactionAborted(u64),
    DuplicateCheckpoint(u64),
    InvalidCheckpointSequence {
        checkpoint_seq: u64,
        last_seq: u64,
    },
    TruncatedFrame {
        seq: Option<u64>,
        actual_len: usize,
        expected_len: usize,
    },
    InvalidFrameHeader(String),
    ReplayInvariantViolation(String),
    JournalCorrupted(String),
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{field}"),
            Self::InvalidLimit(detail) => write!(f, "上限参数非法：{detail}"),
            Self::TransactionNotFound(tx_id) => write!(f, "未找到事务：{tx_id}"),
            Self::TransactionNotOpen(tx_id) => write!(f, "事务未处于开启状态：{tx_id}"),
            Self::DuplicateRecordSequence(seq) => write!(f, "日志序列号重复：{seq}"),
            Self::SequenceGap { expected, actual } => {
                write!(f, "日志序列号不连续：期望 {expected}，实际 {actual}")
            }
            Self::RecordLimitExceeded { max } => {
                write!(f, "单事务记录数超过上限：{max}")
            }
            Self::PayloadTooLarge { size, max } => {
                write!(f, "负载字节数超过上限：实际 {size}，上限 {max}")
            }
            Self::ChecksumMismatch {
                seq,
                expected,
                actual,
            } => write!(
                f,
                "日志校验和不匹配（序列号 {seq}）：期望 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::HashChainBroken {
                seq,
                expected,
                actual,
            } => write!(
                f,
                "日志哈希链断裂（序列号 {seq}）：期望 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::MissingCommitMarker(tx_id) => write!(f, "事务缺少提交标记：{tx_id}"),
            Self::TransactionAborted(tx_id) => write!(f, "事务已中止：{tx_id}"),
            Self::DuplicateCheckpoint(seq) => write!(f, "检查点序列号重复：{seq}"),
            Self::InvalidCheckpointSequence {
                checkpoint_seq,
                last_seq,
            } => write!(
                f,
                "检查点序列号越界：检查点 {checkpoint_seq}，当前最大序列号 {last_seq}"
            ),
            Self::TruncatedFrame {
                seq,
                actual_len,
                expected_len,
            } => match seq {
                Some(id) => write!(
                    f,
                    "日志帧截断（序列号 {id}）：实际 {actual_len} 字节，期望 {expected_len} 字节"
                ),
                None => write!(
                    f,
                    "日志帧截断：实际 {actual_len} 字节，期望至少 {expected_len} 字节"
                ),
            },
            Self::InvalidFrameHeader(detail) => write!(f, "日志帧头非法：{detail}"),
            Self::ReplayInvariantViolation(detail) => write!(f, "重放不变量违例：{detail}"),
            Self::JournalCorrupted(detail) => write!(f, "预写日志结构损坏：{detail}"),
        }
    }
}

impl Error for JournalError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalConfig {
    pub session_id: String,
    pub max_records_per_tx: usize,
    pub max_payload_bytes: usize,
    pub fsync_every_records: usize,
    pub checkpoint_interval: usize,
    pub strict_hash_chain: bool,
}

impl JournalConfig {
    pub fn new(
        session_id: String,
        max_records_per_tx: usize,
        max_payload_bytes: usize,
        fsync_every_records: usize,
        checkpoint_interval: usize,
        strict_hash_chain: bool,
    ) -> Result<Self, JournalError> {
        let cfg = Self {
            session_id,
            max_records_per_tx,
            max_payload_bytes,
            fsync_every_records,
            checkpoint_interval,
            strict_hash_chain,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_safe(session_id: String) -> Result<Self, JournalError> {
        Self::new(session_id, 256, 65_536, 16, 64, true)
    }

    pub fn validate(&self) -> Result<(), JournalError> {
        if self.session_id.trim().is_empty() {
            return Err(JournalError::EmptyIdentifier("session_id".to_string()));
        }
        if self.max_records_per_tx == 0 {
            return Err(JournalError::InvalidLimit(
                "单事务最大记录数必须大于 0".to_string(),
            ));
        }
        if self.max_payload_bytes == 0 {
            return Err(JournalError::InvalidLimit(
                "单条记录最大负载字节数必须大于 0".to_string(),
            ));
        }
        if self.fsync_every_records == 0 {
            return Err(JournalError::InvalidLimit(
                "刷盘间隔记录数必须大于 0".to_string(),
            ));
        }
        if self.checkpoint_interval == 0 {
            return Err(JournalError::InvalidLimit(
                "检查点间隔记录数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommitPhase {
    Preparing,
    Prepared,
    Committed,
    Aborted,
}

impl CommitPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Preparing => "准备中",
            Self::Prepared => "已预备",
            Self::Committed => "已提交",
            Self::Aborted => "已中止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalOpKind {
    TrackUpsert,
    TrackRemove,
    ClipInsert,
    ClipMove,
    ClipTrim,
    ClipRemove,
    AutomationPointSet,
    MixerParamSet,
    MarkerSet,
    ProjectMetadataSet,
    CommitMarker,
    AbortMarker,
    CheckpointMarker,
}

impl JournalOpKind {
    pub fn code(self) -> u8 {
        match self {
            Self::TrackUpsert => 1,
            Self::TrackRemove => 2,
            Self::ClipInsert => 3,
            Self::ClipMove => 4,
            Self::ClipTrim => 5,
            Self::ClipRemove => 6,
            Self::AutomationPointSet => 7,
            Self::MixerParamSet => 8,
            Self::MarkerSet => 9,
            Self::ProjectMetadataSet => 10,
            Self::CommitMarker => 20,
            Self::AbortMarker => 21,
            Self::CheckpointMarker => 22,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, JournalError> {
        match code {
            1 => Ok(Self::TrackUpsert),
            2 => Ok(Self::TrackRemove),
            3 => Ok(Self::ClipInsert),
            4 => Ok(Self::ClipMove),
            5 => Ok(Self::ClipTrim),
            6 => Ok(Self::ClipRemove),
            7 => Ok(Self::AutomationPointSet),
            8 => Ok(Self::MixerParamSet),
            9 => Ok(Self::MarkerSet),
            10 => Ok(Self::ProjectMetadataSet),
            20 => Ok(Self::CommitMarker),
            21 => Ok(Self::AbortMarker),
            22 => Ok(Self::CheckpointMarker),
            _ => Err(JournalError::InvalidFrameHeader(format!(
                "未知操作码：{code}"
            ))),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TrackUpsert => "更新轨道",
            Self::TrackRemove => "移除轨道",
            Self::ClipInsert => "插入片段",
            Self::ClipMove => "移动片段",
            Self::ClipTrim => "裁剪片段",
            Self::ClipRemove => "移除片段",
            Self::AutomationPointSet => "设置自动化点",
            Self::MixerParamSet => "设置混音器参数",
            Self::MarkerSet => "设置标记",
            Self::ProjectMetadataSet => "设置工程元数据",
            Self::CommitMarker => "提交标记",
            Self::AbortMarker => "中止标记",
            Self::CheckpointMarker => "检查点标记",
        }
    }

    pub fn is_delete_op(self) -> bool {
        matches!(self, Self::TrackRemove | Self::ClipRemove)
    }

    pub fn is_control_op(self) -> bool {
        matches!(
            self,
            Self::CommitMarker | Self::AbortMarker | Self::CheckpointMarker
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub seq: u64,
    pub tx_id: u64,
    pub timestamp_ms: u64,
    pub op_kind: JournalOpKind,
    pub target_key: String,
    pub payload: Vec<u8>,
    pub prev_hash: u64,
    pub payload_checksum: u64,
    pub entry_hash: u64,
}

impl JournalEntry {
    pub fn verify_checksum(&self) -> Result<(), JournalError> {
        let actual = compute_payload_checksum(&self.payload);
        if actual != self.payload_checksum {
            return Err(JournalError::ChecksumMismatch {
                seq: self.seq,
                expected: self.payload_checksum,
                actual,
            });
        }
        let expected_entry_hash = compute_entry_hash(
            self.seq,
            self.tx_id,
            self.timestamp_ms,
            self.op_kind,
            &self.target_key,
            self.prev_hash,
            self.payload_checksum,
        );
        if expected_entry_hash != self.entry_hash {
            return Err(JournalError::ChecksumMismatch {
                seq: self.seq,
                expected: self.entry_hash,
                actual: expected_entry_hash,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalTransaction {
    pub tx_id: u64,
    pub phase: CommitPhase,
    pub start_seq: Option<u64>,
    pub end_seq: Option<u64>,
    pub commit_seq: Option<u64>,
    pub entry_seqs: Vec<u64>,
    pub payload_bytes: usize,
    pub commit_digest: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub checkpoint_id: u64,
    pub through_seq: u64,
    pub state_digest: u64,
    pub applied_entry_count: usize,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayStatus {
    Clean,
    Recovered,
    TruncatedTail,
    Corrupted,
}

impl ReplayStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "干净一致",
            Self::Recovered => "已自动恢复",
            Self::TruncatedTail => "尾部截断已丢弃",
            Self::Corrupted => "日志已损坏",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayAnomaly {
    pub seq: u64,
    pub tx_id: Option<u64>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    pub status: ReplayStatus,
    pub base_checkpoint_seq: u64,
    pub last_valid_seq: u64,
    pub replayed_tx_ids: Vec<u64>,
    pub rolled_back_tx_ids: Vec<u64>,
    pub applied_entries: usize,
    pub skipped_entries: usize,
    pub truncated_tail_count: usize,
    pub final_state_digest: u64,
    pub anomalies: Vec<ReplayAnomaly>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalSnapshot {
    pub latest_checkpoint: Option<CheckpointRecord>,
    pub materialized_state: BTreeMap<String, Vec<u8>>,
    pub state_digest: u64,
}

#[derive(Debug, Clone)]
pub struct CrashRecoveryJournal {
    config: JournalConfig,
    next_seq: u64,
    next_tx_id: u64,
    next_checkpoint_id: u64,
    chain_head_hash: u64,
    entries: BTreeMap<u64, JournalEntry>,
    transactions: BTreeMap<u64, JournalTransaction>,
    checkpoints: BTreeMap<u64, CheckpointRecord>,
    fsync_pending_count: usize,
    total_fsync_count: u64,
    materialized_state: BTreeMap<String, Vec<u8>>,
    compacted_before_seq: u64,
}

impl CrashRecoveryJournal {
    pub fn new(config: JournalConfig) -> Result<Self, JournalError> {
        config.validate()?;
        Ok(Self {
            config,
            next_seq: 1,
            next_tx_id: 1,
            next_checkpoint_id: 1,
            chain_head_hash: FNV_OFFSET_BASIS,
            entries: BTreeMap::new(),
            transactions: BTreeMap::new(),
            checkpoints: BTreeMap::new(),
            fsync_pending_count: 0,
            total_fsync_count: 0,
            materialized_state: BTreeMap::new(),
            compacted_before_seq: 0,
        })
    }

    pub fn config(&self) -> &JournalConfig {
        &self.config
    }

    pub fn last_seq(&self) -> u64 {
        self.next_seq.saturating_sub(1)
    }

    pub fn chain_head_hash(&self) -> u64 {
        self.chain_head_hash
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }

    pub fn total_fsync_count(&self) -> u64 {
        self.total_fsync_count
    }

    pub fn fsync_pending_count(&self) -> usize {
        self.fsync_pending_count
    }

    pub fn committed_tx_count(&self) -> usize {
        self.transactions
            .values()
            .filter(|tx| tx.phase == CommitPhase::Committed)
            .count()
    }

    pub fn aborted_tx_count(&self) -> usize {
        self.transactions
            .values()
            .filter(|tx| tx.phase == CommitPhase::Aborted)
            .count()
    }

    pub fn pending_tx_ids(&self) -> Vec<u64> {
        self.transactions
            .values()
            .filter(|tx| matches!(tx.phase, CommitPhase::Preparing | CommitPhase::Prepared))
            .map(|tx| tx.tx_id)
            .collect()
    }

    pub fn transaction(&self, tx_id: u64) -> Option<&JournalTransaction> {
        self.transactions.get(&tx_id)
    }

    pub fn entry(&self, seq: u64) -> Option<&JournalEntry> {
        self.entries.get(&seq)
    }

    pub fn latest_checkpoint(&self) -> Option<&CheckpointRecord> {
        self.checkpoints.values().last()
    }

    pub fn begin_tx(&mut self) -> u64 {
        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.transactions.insert(
            tx_id,
            JournalTransaction {
                tx_id,
                phase: CommitPhase::Preparing,
                start_seq: None,
                end_seq: None,
                commit_seq: None,
                entry_seqs: Vec::new(),
                payload_bytes: 0,
                commit_digest: None,
            },
        );
        tx_id
    }

    pub fn append_op(
        &mut self,
        tx_id: u64,
        timestamp_ms: u64,
        op_kind: JournalOpKind,
        target_key: String,
        payload: Vec<u8>,
    ) -> Result<u64, JournalError> {
        if op_kind.is_control_op() {
            return Err(JournalError::InvalidLimit(
                "控制标记操作必须通过提交、中止或检查点接口写入".to_string(),
            ));
        }
        if target_key.trim().is_empty() {
            return Err(JournalError::EmptyIdentifier("target_key".to_string()));
        }
        if payload.len() > self.config.max_payload_bytes {
            return Err(JournalError::PayloadTooLarge {
                size: payload.len(),
                max: self.config.max_payload_bytes,
            });
        }

        let tx_entry_count = match self.transactions.get(&tx_id) {
            Some(tx) => {
                if tx.phase == CommitPhase::Aborted {
                    return Err(JournalError::TransactionAborted(tx_id));
                }
                if tx.phase != CommitPhase::Preparing {
                    return Err(JournalError::TransactionNotOpen(tx_id));
                }
                tx.entry_seqs.len()
            }
            None => return Err(JournalError::TransactionNotFound(tx_id)),
        };

        if tx_entry_count >= self.config.max_records_per_tx {
            return Err(JournalError::RecordLimitExceeded {
                max: self.config.max_records_per_tx,
            });
        }

        let payload_len = payload.len();
        let seq = self.push_entry(tx_id, timestamp_ms, op_kind, target_key, payload)?;
        if let Some(tx) = self.transactions.get_mut(&tx_id) {
            if tx.start_seq.is_none() {
                tx.start_seq = Some(seq);
            }
            tx.end_seq = Some(seq);
            tx.entry_seqs.push(seq);
            tx.payload_bytes = tx.payload_bytes.saturating_add(payload_len);
        }
        Ok(seq)
    }

    pub fn prepare_tx(&mut self, tx_id: u64) -> Result<u64, JournalError> {
        let entry_seqs = match self.transactions.get(&tx_id) {
            Some(tx) => {
                if tx.phase == CommitPhase::Aborted {
                    return Err(JournalError::TransactionAborted(tx_id));
                }
                if tx.phase != CommitPhase::Preparing {
                    return Err(JournalError::TransactionNotOpen(tx_id));
                }
                tx.entry_seqs.clone()
            }
            None => return Err(JournalError::TransactionNotFound(tx_id)),
        };

        let mut digest = FNV_OFFSET_BASIS;
        for seq in &entry_seqs {
            if let Some(entry) = self.entries.get(seq) {
                digest = update_fnv1a64(digest, &entry.entry_hash.to_le_bytes());
            } else {
                return Err(JournalError::JournalCorrupted(format!(
                    "事务 {tx_id} 引用了缺失的序列号 {seq}"
                )));
            }
        }

        if let Some(tx) = self.transactions.get_mut(&tx_id) {
            tx.phase = CommitPhase::Prepared;
            tx.commit_digest = Some(digest);
        }
        Ok(digest)
    }

    pub fn commit_tx(&mut self, tx_id: u64, timestamp_ms: u64) -> Result<u64, JournalError> {
        let digest = match self.transactions.get(&tx_id) {
            Some(tx) => match tx.phase {
                CommitPhase::Preparing => self.prepare_tx(tx_id)?,
                CommitPhase::Prepared => match tx.commit_digest {
                    Some(d) => d,
                    None => self.prepare_tx(tx_id)?,
                },
                CommitPhase::Aborted => return Err(JournalError::TransactionAborted(tx_id)),
                CommitPhase::Committed => return Err(JournalError::TransactionNotOpen(tx_id)),
            },
            None => return Err(JournalError::TransactionNotFound(tx_id)),
        };

        let commit_payload = digest.to_le_bytes().to_vec();
        let commit_seq = self.push_entry(
            tx_id,
            timestamp_ms,
            JournalOpKind::CommitMarker,
            format!("__tx_commit__/{tx_id}"),
            commit_payload,
        )?;

        let entry_seqs = match self.transactions.get(&tx_id) {
            Some(tx) => tx.entry_seqs.clone(),
            None => return Err(JournalError::TransactionNotFound(tx_id)),
        };

        for seq in entry_seqs {
            if let Some(entry) = self.entries.get(&seq) {
                apply_entry_to_state(&mut self.materialized_state, entry);
            }
        }

        if let Some(tx) = self.transactions.get_mut(&tx_id) {
            tx.phase = CommitPhase::Committed;
            tx.commit_seq = Some(commit_seq);
            tx.commit_digest = Some(digest);
        }
        self.flush_fsync();
        Ok(commit_seq)
    }

    pub fn abort_tx(&mut self, tx_id: u64, timestamp_ms: u64) -> Result<(), JournalError> {
        let phase = match self.transactions.get(&tx_id) {
            Some(tx) => tx.phase,
            None => return Err(JournalError::TransactionNotFound(tx_id)),
        };
        if phase == CommitPhase::Committed {
            return Err(JournalError::TransactionNotOpen(tx_id));
        }
        if phase == CommitPhase::Aborted {
            return Err(JournalError::TransactionAborted(tx_id));
        }

        let _abort_seq = self.push_entry(
            tx_id,
            timestamp_ms,
            JournalOpKind::AbortMarker,
            format!("__tx_abort__/{tx_id}"),
            tx_id.to_le_bytes().to_vec(),
        )?;

        if let Some(tx) = self.transactions.get_mut(&tx_id) {
            tx.phase = CommitPhase::Aborted;
        }
        self.flush_fsync();
        Ok(())
    }

    pub fn flush_fsync(&mut self) -> u64 {
        if self.fsync_pending_count > 0 {
            self.fsync_pending_count = 0;
            self.total_fsync_count = self.total_fsync_count.saturating_add(1);
        }
        self.total_fsync_count
    }

    pub fn create_checkpoint(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<CheckpointRecord, JournalError> {
        let pending = self.pending_tx_ids();
        if !pending.is_empty() {
            return Err(JournalError::ReplayInvariantViolation(
                "存在未完成事务，无法创建一致性检查点".to_string(),
            ));
        }
        let last_seq = self.last_seq();
        if self.checkpoints.contains_key(&last_seq) {
            return Err(JournalError::DuplicateCheckpoint(last_seq));
        }

        let checkpoint_id = self.next_checkpoint_id;
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);
        let state_digest = compute_state_digest(&self.materialized_state);
        let applied_entry_count = self.materialized_state.len();

        let cp_seq = self.push_entry(
            0,
            timestamp_ms,
            JournalOpKind::CheckpointMarker,
            format!("__checkpoint__/{checkpoint_id}"),
            state_digest.to_le_bytes().to_vec(),
        )?;

        if cp_seq < last_seq {
            return Err(JournalError::InvalidCheckpointSequence {
                checkpoint_seq: cp_seq,
                last_seq,
            });
        }

        let record = CheckpointRecord {
            checkpoint_id,
            through_seq: cp_seq,
            state_digest,
            applied_entry_count,
            created_at_ms: timestamp_ms,
        };
        self.checkpoints.insert(cp_seq, record.clone());
        self.flush_fsync();
        Ok(record)
    }

    pub fn snapshot(&self) -> JournalSnapshot {
        let state_digest = compute_state_digest(&self.materialized_state);
        JournalSnapshot {
            latest_checkpoint: self.latest_checkpoint().cloned(),
            materialized_state: self.materialized_state.clone(),
            state_digest,
        }
    }

    pub fn compact_before_checkpoint(
        &mut self,
        checkpoint_seq: u64,
    ) -> Result<usize, JournalError> {
        if !self.checkpoints.contains_key(&checkpoint_seq) {
            return Err(JournalError::InvalidCheckpointSequence {
                checkpoint_seq,
                last_seq: self.last_seq(),
            });
        }
        let remove_keys: Vec<u64> = self
            .entries
            .keys()
            .copied()
            .filter(|seq| *seq < checkpoint_seq)
            .collect();
        let removed_count = remove_keys.len();
        for key in remove_keys {
            self.entries.remove(&key);
        }
        if checkpoint_seq > self.compacted_before_seq {
            self.compacted_before_seq = checkpoint_seq;
        }
        Ok(removed_count)
    }

    pub fn truncate_after(&mut self, seq: u64) -> usize {
        let remove_keys: Vec<u64> = self.entries.keys().copied().filter(|k| *k > seq).collect();
        let removed = remove_keys.len();
        for k in remove_keys {
            self.entries.remove(&k);
        }
        self.next_seq = seq.saturating_add(1);
        if let Some(last) = self.entries.values().last() {
            self.chain_head_hash = last.entry_hash;
        } else {
            self.chain_head_hash = FNV_OFFSET_BASIS;
        }
        removed
    }

    pub fn verify_integrity(&self) -> Result<(), JournalError> {
        let mut expected_seq = if self.compacted_before_seq > 0 {
            self.compacted_before_seq
        } else {
            1
        };
        let mut prev_hash: Option<u64> = if self.compacted_before_seq > 0 {
            None
        } else {
            Some(FNV_OFFSET_BASIS)
        };

        for (seq, entry) in &self.entries {
            if *seq != entry.seq {
                return Err(JournalError::JournalCorrupted(format!(
                    "索引序列号 {seq} 与记录内部序列号 {} 不一致",
                    entry.seq
                )));
            }
            if *seq != expected_seq {
                return Err(JournalError::SequenceGap {
                    expected: expected_seq,
                    actual: *seq,
                });
            }
            entry.verify_checksum()?;
            if self.config.strict_hash_chain {
                if let Some(expected_prev) = prev_hash {
                    if entry.prev_hash != expected_prev {
                        return Err(JournalError::HashChainBroken {
                            seq: *seq,
                            expected: expected_prev,
                            actual: entry.prev_hash,
                        });
                    }
                }
            }
            prev_hash = Some(entry.entry_hash);
            expected_seq = expected_seq.saturating_add(1);
        }

        for tx in self.transactions.values() {
            if tx.phase == CommitPhase::Committed {
                match tx.commit_seq {
                    Some(cseq) => {
                        if cseq >= self.compacted_before_seq && !self.entries.contains_key(&cseq) {
                            return Err(JournalError::MissingCommitMarker(tx.tx_id));
                        }
                    }
                    None => return Err(JournalError::MissingCommitMarker(tx.tx_id)),
                }
            }
        }
        Ok(())
    }

    pub fn replay_incremental(
        &self,
        snapshot: Option<&JournalSnapshot>,
    ) -> Result<(BTreeMap<String, Vec<u8>>, ReplayReport), JournalError> {
        let mut state = match snapshot {
            Some(snap) => {
                let actual_digest = compute_state_digest(&snap.materialized_state);
                if actual_digest != snap.state_digest {
                    return Err(JournalError::ReplayInvariantViolation(
                        "快照摘要校验失败，拒绝基于损坏快照增量重放".to_string(),
                    ));
                }
                snap.materialized_state.clone()
            }
            None => BTreeMap::new(),
        };

        let base_checkpoint_seq = snapshot
            .and_then(|s| s.latest_checkpoint.as_ref())
            .map(|c| c.through_seq)
            .unwrap_or(0);

        let mut anomalies: Vec<ReplayAnomaly> = Vec::new();
        let mut tx_ops: BTreeMap<u64, Vec<&JournalEntry>> = BTreeMap::new();
        let mut committed_txs: BTreeSet<u64> = BTreeSet::new();
        let mut aborted_txs: BTreeSet<u64> = BTreeSet::new();
        let mut commit_digests: BTreeMap<u64, u64> = BTreeMap::new();
        let mut replayed_tx_ids: Vec<u64> = Vec::new();
        let mut rolled_back_tx_ids: Vec<u64> = Vec::new();
        let mut applied_entries: usize = 0;
        let mut skipped_entries: usize = 0;
        let mut truncated_tail_count: usize = 0;
        let mut last_valid_seq = base_checkpoint_seq;
        let mut prev_hash: Option<u64> = None;
        let mut expected_seq: Option<u64> = None;
        let mut status = ReplayStatus::Clean;

        for (seq, entry) in &self.entries {
            if *seq <= base_checkpoint_seq {
                skipped_entries = skipped_entries.saturating_add(1);
                prev_hash = Some(entry.entry_hash);
                expected_seq = Some(seq.saturating_add(1));
                continue;
            }

            if let Some(exp) = expected_seq {
                if *seq != exp {
                    anomalies.push(ReplayAnomaly {
                        seq: *seq,
                        tx_id: Some(entry.tx_id),
                        reason: format!("序列号不连续：期望 {exp}，实际 {seq}"),
                    });
                    status = ReplayStatus::Corrupted;
                    break;
                }
            }

            if let Err(err) = entry.verify_checksum() {
                anomalies.push(ReplayAnomaly {
                    seq: *seq,
                    tx_id: Some(entry.tx_id),
                    reason: err.to_string(),
                });
                status = ReplayStatus::Corrupted;
                break;
            }

            if self.config.strict_hash_chain {
                if let Some(exp_prev) = prev_hash {
                    if entry.prev_hash != exp_prev {
                        anomalies.push(ReplayAnomaly {
                            seq: *seq,
                            tx_id: Some(entry.tx_id),
                            reason: format!(
                                "哈希链断裂：期望 {exp_prev:#018x}，实际 {:#018x}",
                                entry.prev_hash
                            ),
                        });
                        status = ReplayStatus::Corrupted;
                        break;
                    }
                }
            }

            prev_hash = Some(entry.entry_hash);
            expected_seq = Some(seq.saturating_add(1));
            last_valid_seq = *seq;

            match entry.op_kind {
                JournalOpKind::CommitMarker => {
                    if entry.payload.len() == 8 {
                        let mut buf = [0u8; 8];
                        buf.copy_from_slice(&entry.payload);
                        let expected_digest = u64::from_le_bytes(buf);
                        commit_digests.insert(entry.tx_id, expected_digest);
                    }
                    committed_txs.insert(entry.tx_id);
                }
                JournalOpKind::AbortMarker => {
                    aborted_txs.insert(entry.tx_id);
                }
                JournalOpKind::CheckpointMarker => {
                    skipped_entries = skipped_entries.saturating_add(1);
                }
                _ => {
                    tx_ops.entry(entry.tx_id).or_default().push(entry);
                }
            }
        }

        for tx_id in &committed_txs {
            if aborted_txs.contains(tx_id) {
                anomalies.push(ReplayAnomaly {
                    seq: last_valid_seq,
                    tx_id: Some(*tx_id),
                    reason: "事务同时存在提交标记与中止标记".to_string(),
                });
                status = ReplayStatus::Corrupted;
                continue;
            }
            if let Some(ops) = tx_ops.get(tx_id) {
                let mut computed_digest = FNV_OFFSET_BASIS;
                for op in ops {
                    computed_digest = update_fnv1a64(computed_digest, &op.entry_hash.to_le_bytes());
                }
                if let Some(expected_digest) = commit_digests.get(tx_id) {
                    if *expected_digest != computed_digest {
                        anomalies.push(ReplayAnomaly {
                            seq: last_valid_seq,
                            tx_id: Some(*tx_id),
                            reason: format!(
                                "事务提交摘要不一致：期望 {expected_digest:#018x}，实际 {computed_digest:#018x}"
                            ),
                        });
                        status = ReplayStatus::Corrupted;
                        continue;
                    }
                }
                for op in ops {
                    apply_entry_to_state(&mut state, op);
                    applied_entries = applied_entries.saturating_add(1);
                }
                replayed_tx_ids.push(*tx_id);
            }
        }

        for (tx_id, ops) in &tx_ops {
            if !committed_txs.contains(tx_id) {
                rolled_back_tx_ids.push(*tx_id);
                if aborted_txs.contains(tx_id) {
                    skipped_entries = skipped_entries.saturating_add(ops.len());
                } else {
                    truncated_tail_count = truncated_tail_count.saturating_add(ops.len());
                    anomalies.push(ReplayAnomaly {
                        seq: ops.last().map(|e| e.seq).unwrap_or(last_valid_seq),
                        tx_id: Some(*tx_id),
                        reason: "未提交事务已回滚丢弃".to_string(),
                    });
                    if status == ReplayStatus::Clean {
                        status = ReplayStatus::TruncatedTail;
                    }
                }
            }
        }

        if status == ReplayStatus::Clean && !rolled_back_tx_ids.is_empty() {
            status = ReplayStatus::Recovered;
        }

        let final_state_digest = compute_state_digest(&state);
        Ok((
            state,
            ReplayReport {
                status,
                base_checkpoint_seq,
                last_valid_seq,
                replayed_tx_ids,
                rolled_back_tx_ids,
                applied_entries,
                skipped_entries,
                truncated_tail_count,
                final_state_digest,
                anomalies,
            },
        ))
    }

    fn push_entry(
        &mut self,
        tx_id: u64,
        timestamp_ms: u64,
        op_kind: JournalOpKind,
        target_key: String,
        payload: Vec<u8>,
    ) -> Result<u64, JournalError> {
        let seq = self.next_seq;
        if self.entries.contains_key(&seq) {
            return Err(JournalError::DuplicateRecordSequence(seq));
        }
        let prev_hash = self.chain_head_hash;
        let payload_checksum = compute_payload_checksum(&payload);
        let entry_hash = compute_entry_hash(
            seq,
            tx_id,
            timestamp_ms,
            op_kind,
            &target_key,
            prev_hash,
            payload_checksum,
        );
        let entry = JournalEntry {
            seq,
            tx_id,
            timestamp_ms,
            op_kind,
            target_key,
            payload,
            prev_hash,
            payload_checksum,
            entry_hash,
        };
        self.entries.insert(seq, entry);
        self.next_seq = seq.saturating_add(1);
        self.chain_head_hash = entry_hash;
        self.fsync_pending_count = self.fsync_pending_count.saturating_add(1);
        if self.fsync_pending_count >= self.config.fsync_every_records {
            self.flush_fsync();
        }
        Ok(seq)
    }
}

pub fn encode_entry_frame(entry: &JournalEntry) -> Vec<u8> {
    let key_bytes = entry.target_key.as_bytes();
    let total_len = FRAME_HEADER_LEN + key_bytes.len() + entry.payload.len() + FRAME_TAIL_LEN;
    let mut buf = Vec::with_capacity(total_len);
    buf.extend_from_slice(&FRAME_MAGIC);
    buf.push(FRAME_VERSION);
    buf.push(entry.op_kind.code());
    buf.extend_from_slice(&entry.seq.to_le_bytes());
    buf.extend_from_slice(&entry.tx_id.to_le_bytes());
    buf.extend_from_slice(&entry.timestamp_ms.to_le_bytes());
    buf.extend_from_slice(&entry.prev_hash.to_le_bytes());
    buf.extend_from_slice(&entry.payload_checksum.to_le_bytes());
    buf.extend_from_slice(&(key_bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(entry.payload.len() as u32).to_le_bytes());
    buf.extend_from_slice(key_bytes);
    buf.extend_from_slice(&entry.payload);
    buf.extend_from_slice(&entry.entry_hash.to_le_bytes());
    let frame_crc = compute_payload_checksum(&buf);
    buf.extend_from_slice(&frame_crc.to_le_bytes());
    buf
}

pub fn decode_entry_frame(bytes: &[u8]) -> Result<JournalEntry, JournalError> {
    let min_len = FRAME_HEADER_LEN + FRAME_TAIL_LEN;
    if bytes.len() < min_len {
        return Err(JournalError::TruncatedFrame {
            seq: None,
            actual_len: bytes.len(),
            expected_len: min_len,
        });
    }
    if bytes[0..4] != FRAME_MAGIC {
        return Err(JournalError::InvalidFrameHeader("魔数不匹配".to_string()));
    }
    if bytes[4] != FRAME_VERSION {
        return Err(JournalError::InvalidFrameHeader(format!(
            "不支持的帧版本：{}",
            bytes[4]
        )));
    }
    let op_kind = JournalOpKind::from_code(bytes[5])?;
    let seq = read_u64_le(bytes, 6)?;
    let tx_id = read_u64_le(bytes, 14)?;
    let timestamp_ms = read_u64_le(bytes, 22)?;
    let prev_hash = read_u64_le(bytes, 30)?;
    let payload_checksum = read_u64_le(bytes, 38)?;
    let key_len = read_u32_le(bytes, 46)? as usize;
    let payload_len = read_u32_le(bytes, 50)? as usize;

    let expected_len = FRAME_HEADER_LEN
        .checked_add(key_len)
        .and_then(|v| v.checked_add(payload_len))
        .and_then(|v| v.checked_add(FRAME_TAIL_LEN))
        .ok_or_else(|| JournalError::InvalidFrameHeader("帧长度溢出".to_string()))?;

    if bytes.len() < expected_len {
        return Err(JournalError::TruncatedFrame {
            seq: Some(seq),
            actual_len: bytes.len(),
            expected_len,
        });
    }

    let frame_body = &bytes[..expected_len - 8];
    let stored_frame_crc = read_u64_le(bytes, expected_len - 8)?;
    let computed_frame_crc = compute_payload_checksum(frame_body);
    if stored_frame_crc != computed_frame_crc {
        return Err(JournalError::ChecksumMismatch {
            seq,
            expected: stored_frame_crc,
            actual: computed_frame_crc,
        });
    }

    let key_start = FRAME_HEADER_LEN;
    let key_end = key_start + key_len;
    let target_key = std::str::from_utf8(&bytes[key_start..key_end])
        .map_err(|_| JournalError::InvalidFrameHeader("目标键不是合法 UTF-8".to_string()))?
        .to_string();
    let payload_end = key_end + payload_len;
    let payload = bytes[key_end..payload_end].to_vec();
    let entry_hash = read_u64_le(bytes, payload_end)?;

    let entry = JournalEntry {
        seq,
        tx_id,
        timestamp_ms,
        op_kind,
        target_key,
        payload,
        prev_hash,
        payload_checksum,
        entry_hash,
    };
    entry.verify_checksum()?;
    Ok(entry)
}

pub fn compute_payload_checksum(payload: &[u8]) -> u64 {
    fnv1a64(payload)
}

pub fn compute_entry_hash(
    seq: u64,
    tx_id: u64,
    timestamp_ms: u64,
    op_kind: JournalOpKind,
    target_key: &str,
    prev_hash: u64,
    payload_checksum: u64,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = update_fnv1a64(h, &seq.to_le_bytes());
    h = update_fnv1a64(h, &tx_id.to_le_bytes());
    h = update_fnv1a64(h, &timestamp_ms.to_le_bytes());
    h = update_fnv1a64(h, &[op_kind.code()]);
    h = update_fnv1a64(h, &(target_key.len() as u64).to_le_bytes());
    h = update_fnv1a64(h, target_key.as_bytes());
    h = update_fnv1a64(h, &prev_hash.to_le_bytes());
    h = update_fnv1a64(h, &payload_checksum.to_le_bytes());
    h
}

pub fn compute_state_digest(state: &BTreeMap<String, Vec<u8>>) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for (k, v) in state {
        h = update_fnv1a64(h, &(k.len() as u64).to_le_bytes());
        h = update_fnv1a64(h, k.as_bytes());
        h = update_fnv1a64(h, &(v.len() as u64).to_le_bytes());
        h = update_fnv1a64(h, v);
    }
    h
}

fn apply_entry_to_state(state: &mut BTreeMap<String, Vec<u8>>, entry: &JournalEntry) {
    if entry.op_kind.is_control_op() {
        return;
    }
    if entry.op_kind.is_delete_op() {
        state.remove(&entry.target_key);
    } else {
        state.insert(entry.target_key.clone(), entry.payload.clone());
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    update_fnv1a64(FNV_OFFSET_BASIS, bytes)
}

fn update_fnv1a64(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(FNV_PRIME);
    }
    state
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, JournalError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| JournalError::InvalidFrameHeader("字段偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| JournalError::InvalidFrameHeader("读取 64 位整数字段越界".to_string()))?;
    let mut buf = [0u8; 8];
    buf.copy_from_slice(slice);
    Ok(u64::from_le_bytes(buf))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, JournalError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| JournalError::InvalidFrameHeader("字段偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| JournalError::InvalidFrameHeader("读取 32 位整数字段越界".to_string()))?;
    let mut buf = [0u8; 4];
    buf.copy_from_slice(slice);
    Ok(u32::from_le_bytes(buf))
}

#[cfg(test)]
mod tests;
