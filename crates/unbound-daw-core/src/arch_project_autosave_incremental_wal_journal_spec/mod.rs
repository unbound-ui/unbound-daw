use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

fn wal_magic() -> [u8; 4] {
    [b'U', b'W', b'A', b'L']
}

fn wal_header_len() -> usize {
    48
}

fn wal_schema_v1() -> u16 {
    1
}

fn crc32c_poly() -> u32 {
    0x82F6_3B78
}

fn crc32c_update(seed: u32, data: &[u8]) -> u32 {
    let mut crc = !seed;
    let poly = crc32c_poly();
    for &byte in data {
        crc ^= u32::from(byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ poly;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

fn crc32c_bytes(data: &[u8]) -> u32 {
    crc32c_update(0, data)
}

fn content_hash64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    hash
}

fn combine_hash64(left: u64, right: u64) -> u64 {
    let mixed = left ^ right.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed.rotate_left(17).wrapping_mul(0xBF58_476D_1CE4_E5B9)
}

fn write_u16_le(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u32_le(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u64_le(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u16_le(src: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = src.get(offset..end)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(src: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = src.get(offset..end)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(src: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let slice = src.get(offset..end)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn encode_varint_u64(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn decode_varint_u64(src: &[u8], offset: &mut usize) -> Option<u64> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    loop {
        let &byte = src.get(*offset)?;
        *offset += 1;
        let low = u64::from(byte & 0x7F);
        result |= low.checked_shl(shift)?;
        if (byte & 0x80) == 0 {
            return Some(result);
        }
        shift = shift.checked_add(7)?;
        if shift >= 64 {
            return None;
        }
    }
}

fn rle_compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < input.len() {
        let byte = input[idx];
        let mut run = 1usize;
        while idx + run < input.len() && input[idx + run] == byte && run < 255 {
            run += 1;
        }
        out.push(run as u8);
        out.push(byte);
        idx += run;
    }
    out
}

fn rle_decompress(input: &[u8]) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < input.len() {
        let run = usize::from(input[idx]);
        let byte = input[idx + 1];
        if run == 0 {
            return None;
        }
        if out.len().saturating_add(run) > 16 * 1024 * 1024 {
            return None;
        }
        out.resize(out.len() + run, byte);
        idx += 2;
    }
    Some(out)
}

fn delta_varint_compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_varint_u64(&mut out, input.len() as u64);
    let mut prev: i16 = 0;
    for &byte in input {
        let cur = i16::from(byte);
        let diff = cur - prev;
        let zigzag = ((diff << 1) ^ (diff >> 15)) as u16;
        encode_varint_u64(&mut out, u64::from(zigzag));
        prev = cur;
    }
    out
}

fn delta_varint_decompress(input: &[u8]) -> Option<Vec<u8>> {
    let mut offset = 0usize;
    let count = decode_varint_u64(input, &mut offset)?;
    if count > 16 * 1024 * 1024 {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    let mut prev: i16 = 0;
    let mut idx = 0u64;
    while idx < count {
        let raw = decode_varint_u64(input, &mut offset)?;
        if raw > u64::from(u16::MAX) {
            return None;
        }
        let zz = raw as u16;
        let half = (zz >> 1) as i16;
        let diff = if (zz & 1) == 0 { half } else { !half };
        let cur = prev + diff;
        if !(0..=255).contains(&cur) {
            return None;
        }
        out.push(cur as u8);
        prev = cur;
        idx += 1;
    }
    if offset != input.len() {
        return None;
    }
    Some(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WalErrorKind {
    InvalidConfig,
    InvalidStateTransition,
    ChecksumMismatch,
    CorruptedFrameHeader,
    CorruptedFramePayload,
    TruncatedFrame,
    SequenceGap,
    EpochRegression,
    SegmentSealed,
    SegmentNotFound,
    SegmentOverflow,
    SnapshotNotFound,
    DeltaTargetMissing,
    DuplicateRecordId,
    WriteBufferFull,
    JournalLocked,
    FlushPolicyViolation,
    RecoveryAborted,
    TornTailDetected,
    CapacityExceeded,
    UnsupportedSchemaVersion,
    TransactionNotFound,
    TransactionStateInvalid,
    CompressionFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalError {
    kind: WalErrorKind,
    message: String,
    lsn: Option<u64>,
    segment_id: Option<u64>,
}

impl WalError {
    pub fn new(kind: WalErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            lsn: None,
            segment_id: None,
        }
    }

    pub fn with_lsn(mut self, lsn: u64) -> Self {
        self.lsn = Some(lsn);
        self
    }

    pub fn with_segment(mut self, segment_id: u64) -> Self {
        self.segment_id = Some(segment_id);
        self
    }

    pub fn kind(&self) -> WalErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn lsn(&self) -> Option<u64> {
        self.lsn
    }

    pub fn segment_id(&self) -> Option<u64> {
        self.segment_id
    }
}

impl fmt::Display for WalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[预写日志错误] {}", self.message)?;
        if let Some(lsn) = self.lsn {
            write!(f, "（日志序号={}）", lsn)?;
        }
        if let Some(seg) = self.segment_id {
            write!(f, "（分片编号={}）", seg)?;
        }
        Ok(())
    }
}

impl std::error::Error for WalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lsn(pub u64);

impl Lsn {
    pub fn value(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Result<Self, WalError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or_else(|| WalError::new(WalErrorKind::CapacityExceeded, "日志序号已达到上限"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Epoch(pub u64);

impl Epoch {
    pub fn value(self) -> u64 {
        self.0
    }

    pub fn advance(self) -> Result<Self, WalError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or_else(|| WalError::new(WalErrorKind::CapacityExceeded, "纪元编号已达到上限"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SegmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntityId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WalOperationKind {
    BeginTx,
    CommitTx,
    AbortTx,
    PutEntity,
    PatchEntity,
    DeleteEntity,
    PutTrackParam,
    PutClipRange,
    PutAutomationPoint,
    PutPluginChunk,
    CheckpointMarker,
    SnapshotSeal,
    SaveBarrier,
    TombstoneGc,
}

impl WalOperationKind {
    pub fn to_code(self) -> u8 {
        match self {
            Self::BeginTx => 1,
            Self::CommitTx => 2,
            Self::AbortTx => 3,
            Self::PutEntity => 4,
            Self::PatchEntity => 5,
            Self::DeleteEntity => 6,
            Self::PutTrackParam => 7,
            Self::PutClipRange => 8,
            Self::PutAutomationPoint => 9,
            Self::PutPluginChunk => 10,
            Self::CheckpointMarker => 11,
            Self::SnapshotSeal => 12,
            Self::SaveBarrier => 13,
            Self::TombstoneGc => 14,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, WalError> {
        match code {
            1 => Ok(Self::BeginTx),
            2 => Ok(Self::CommitTx),
            3 => Ok(Self::AbortTx),
            4 => Ok(Self::PutEntity),
            5 => Ok(Self::PatchEntity),
            6 => Ok(Self::DeleteEntity),
            7 => Ok(Self::PutTrackParam),
            8 => Ok(Self::PutClipRange),
            9 => Ok(Self::PutAutomationPoint),
            10 => Ok(Self::PutPluginChunk),
            11 => Ok(Self::CheckpointMarker),
            12 => Ok(Self::SnapshotSeal),
            13 => Ok(Self::SaveBarrier),
            14 => Ok(Self::TombstoneGc),
            _ => Err(WalError::new(
                WalErrorKind::CorruptedFrameHeader,
                format!("无法识别的操作类型编码：{}", code),
            )),
        }
    }

    pub fn is_data_mutation(self) -> bool {
        matches!(
            self,
            Self::PutEntity
                | Self::PatchEntity
                | Self::DeleteEntity
                | Self::PutTrackParam
                | Self::PutClipRange
                | Self::PutAutomationPoint
                | Self::PutPluginChunk
        )
    }

    pub fn is_control_record(self) -> bool {
        matches!(
            self,
            Self::CheckpointMarker | Self::SnapshotSeal | Self::SaveBarrier | Self::TombstoneGc
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeginTx => "事务开始",
            Self::CommitTx => "事务提交",
            Self::AbortTx => "事务中止",
            Self::PutEntity => "写入实体",
            Self::PatchEntity => "增量更新实体",
            Self::DeleteEntity => "删除实体",
            Self::PutTrackParam => "更新轨道参数",
            Self::PutClipRange => "更新片段区间",
            Self::PutAutomationPoint => "更新自动化节点",
            Self::PutPluginChunk => "更新插件状态块",
            Self::CheckpointMarker => "检查点标记",
            Self::SnapshotSeal => "快照封存",
            Self::SaveBarrier => "保存屏障",
            Self::TombstoneGc => "墓碑回收",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionKind {
    None,
    RunLengthBytes,
    DeltaVarint,
}

impl CompressionKind {
    pub fn to_code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::RunLengthBytes => 1,
            Self::DeltaVarint => 2,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, WalError> {
        match code {
            0 => Ok(Self::None),
            1 => Ok(Self::RunLengthBytes),
            2 => Ok(Self::DeltaVarint),
            _ => Err(WalError::new(
                WalErrorKind::CorruptedFrameHeader,
                format!("无法识别的压缩算法编码：{}", code),
            )),
        }
    }

    pub fn compress(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::None => data.to_vec(),
            Self::RunLengthBytes => rle_compress(data),
            Self::DeltaVarint => delta_varint_compress(data),
        }
    }

    pub fn decompress(self, data: &[u8]) -> Result<Vec<u8>, WalError> {
        match self {
            Self::None => Ok(data.to_vec()),
            Self::RunLengthBytes => rle_decompress(data)
                .ok_or_else(|| WalError::new(WalErrorKind::CompressionFailed, "游程解压数据损坏")),
            Self::DeltaVarint => delta_varint_decompress(data).ok_or_else(|| {
                WalError::new(WalErrorKind::CompressionFailed, "差分变长解压数据损坏")
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurabilityMode {
    StrictFsyncEveryCommit,
    GroupCommitWindow,
    AdaptiveIdleFlush,
    BackgroundCoalesced,
}

impl DurabilityMode {
    pub fn requires_immediate_sync(self) -> bool {
        matches!(self, Self::StrictFsyncEveryCommit)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictFsyncEveryCommit => "每次提交严格同步刷盘",
            Self::GroupCommitWindow => "时间窗口成组提交",
            Self::AdaptiveIdleFlush => "空闲自适应刷盘",
            Self::BackgroundCoalesced => "后台合并刷盘",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalLifecycleState {
    Uninitialized,
    Active,
    Flushing,
    Checkpointing,
    Compacting,
    Recovering,
    ReadOnlyDegraded,
    Closed,
}

impl JournalLifecycleState {
    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        match self {
            Self::Uninitialized => matches!(target, Self::Active | Self::Recovering | Self::Closed),
            Self::Active => matches!(
                target,
                Self::Flushing
                    | Self::Checkpointing
                    | Self::Compacting
                    | Self::Recovering
                    | Self::ReadOnlyDegraded
                    | Self::Closed
            ),
            Self::Flushing => matches!(
                target,
                Self::Active | Self::Checkpointing | Self::ReadOnlyDegraded | Self::Closed
            ),
            Self::Checkpointing => matches!(
                target,
                Self::Active | Self::Compacting | Self::ReadOnlyDegraded | Self::Closed
            ),
            Self::Compacting => {
                matches!(target, Self::Active | Self::ReadOnlyDegraded | Self::Closed)
            }
            Self::Recovering => {
                matches!(target, Self::Active | Self::ReadOnlyDegraded | Self::Closed)
            }
            Self::ReadOnlyDegraded => matches!(target, Self::Recovering | Self::Closed),
            Self::Closed => false,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uninitialized => "未初始化",
            Self::Active => "活跃写入",
            Self::Flushing => "正在刷盘",
            Self::Checkpointing => "正在检查点封存",
            Self::Compacting => "正在压缩回收",
            Self::Recovering => "正在崩溃恢复",
            Self::ReadOnlyDegraded => "只读降级",
            Self::Closed => "已关闭",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentState {
    Open,
    Sealed,
    Archived,
    Compacted,
    Reclaimable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStrategy {
    ZeroLossForwardReplay,
    RollbackToLastCleanCommit,
    RepairTornTailAndContinue,
    FallbackToLatestSnapshot,
}

impl RecoveryStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ZeroLossForwardReplay => "零丢失前向重放",
            Self::RollbackToLastCleanCommit => "回滚至最后完整提交",
            Self::RepairTornTailAndContinue => "修复撕裂尾部并续写",
            Self::FallbackToLatestSnapshot => "回退至最新已验证快照",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashFaultKind {
    TornWriteTail,
    BitFlipHeader,
    BitFlipPayload,
    MissingCommitMarker,
    OrphanAbortTx,
    OutOfOrderLsn,
    MissingSegmentGap,
    StaleEpochRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalSpecConfig {
    pub schema_version: u16,
    pub max_segment_bytes: usize,
    pub max_records_per_segment: usize,
    pub max_pending_frames: usize,
    pub max_open_transactions: usize,
    pub group_commit_window_ms: u64,
    pub autosave_interval_ms: u64,
    pub checkpoint_record_threshold: usize,
    pub checkpoint_dirty_bytes_threshold: usize,
    pub retention_snapshot_count: usize,
    pub retention_sealed_segments: usize,
    pub durability_mode: DurabilityMode,
    pub default_compression: CompressionKind,
    pub allow_torn_tail_repair: bool,
    pub enforce_monotonic_epoch: bool,
}

impl WalSpecConfig {
    pub fn default_realtime_daw() -> Self {
        Self {
            schema_version: wal_schema_v1(),
            max_segment_bytes: 2 * 1024 * 1024,
            max_records_per_segment: 4096,
            max_pending_frames: 512,
            max_open_transactions: 32,
            group_commit_window_ms: 40,
            autosave_interval_ms: 1000,
            checkpoint_record_threshold: 256,
            checkpoint_dirty_bytes_threshold: 512 * 1024,
            retention_snapshot_count: 4,
            retention_sealed_segments: 4,
            durability_mode: DurabilityMode::GroupCommitWindow,
            default_compression: CompressionKind::None,
            allow_torn_tail_repair: true,
            enforce_monotonic_epoch: true,
        }
    }

    pub fn default_studio_strict() -> Self {
        Self {
            schema_version: wal_schema_v1(),
            max_segment_bytes: 1024 * 1024,
            max_records_per_segment: 2048,
            max_pending_frames: 256,
            max_open_transactions: 16,
            group_commit_window_ms: 0,
            autosave_interval_ms: 500,
            checkpoint_record_threshold: 128,
            checkpoint_dirty_bytes_threshold: 256 * 1024,
            retention_snapshot_count: 8,
            retention_sealed_segments: 8,
            durability_mode: DurabilityMode::StrictFsyncEveryCommit,
            default_compression: CompressionKind::RunLengthBytes,
            allow_torn_tail_repair: true,
            enforce_monotonic_epoch: true,
        }
    }

    pub fn validate(&self) -> Result<(), WalError> {
        if self.schema_version != wal_schema_v1() {
            return Err(WalError::new(
                WalErrorKind::UnsupportedSchemaVersion,
                format!("不支持的日志格式版本：{}", self.schema_version),
            ));
        }
        if self.max_segment_bytes < wal_header_len() * 2 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "单个日志分片字节上限过小，至少需容纳两个帧头",
            ));
        }
        if self.max_records_per_segment == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "单个日志分片记录数上限必须大于零",
            ));
        }
        if self.max_pending_frames == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "待刷盘帧队列上限必须大于零",
            ));
        }
        if self.max_open_transactions == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "并发打开事务上限必须大于零",
            ));
        }
        if self.autosave_interval_ms == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "自动保存触发间隔必须大于零毫秒",
            ));
        }
        if self.checkpoint_record_threshold == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "检查点记录数阈值必须大于零",
            ));
        }
        if self.checkpoint_dirty_bytes_threshold == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "检查点脏字节阈值必须大于零",
            ));
        }
        if self.retention_snapshot_count == 0 {
            return Err(WalError::new(
                WalErrorKind::InvalidConfig,
                "快照保留数量至少为一份",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrameHeader {
    pub schema_version: u16,
    pub flags: u16,
    pub op_kind: WalOperationKind,
    pub compression: CompressionKind,
    pub epoch: Epoch,
    pub lsn: Lsn,
    pub tx_id: TransactionId,
    pub payload_len: u32,
    pub payload_crc32c: u32,
}

impl WalFrameHeader {
    fn encode_without_crc(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(wal_header_len());
        buf.extend_from_slice(&wal_magic());
        write_u16_le(&mut buf, self.schema_version);
        write_u16_le(&mut buf, self.flags);
        buf.push(self.op_kind.to_code());
        buf.push(self.compression.to_code());
        write_u16_le(&mut buf, 0);
        write_u64_le(&mut buf, self.epoch.value());
        write_u64_le(&mut buf, self.lsn.value());
        write_u64_le(&mut buf, self.tx_id.0);
        write_u32_le(&mut buf, self.payload_len);
        write_u32_le(&mut buf, self.payload_crc32c);
        buf
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = self.encode_without_crc();
        let header_crc = crc32c_bytes(&buf);
        write_u32_le(&mut buf, header_crc);
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WalError> {
        if bytes.len() < wal_header_len() {
            return Err(WalError::new(
                WalErrorKind::TruncatedFrame,
                "帧头字节长度不足，存在截断写入",
            ));
        }
        let header_slice = &bytes[..wal_header_len()];
        if header_slice[0..4] != wal_magic() {
            return Err(WalError::new(
                WalErrorKind::CorruptedFrameHeader,
                "帧头魔数校验失败，文件可能已损坏",
            ));
        }
        let saved_crc = read_u32_le(header_slice, 44).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取帧头校验和")
        })?;
        let computed_crc = crc32c_bytes(&header_slice[..44]);
        if saved_crc != computed_crc {
            return Err(WalError::new(
                WalErrorKind::ChecksumMismatch,
                "帧头循环冗余校验失败",
            ));
        }
        let schema_version = read_u16_le(header_slice, 4).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取格式版本号")
        })?;
        if schema_version != wal_schema_v1() {
            return Err(WalError::new(
                WalErrorKind::UnsupportedSchemaVersion,
                format!("帧格式版本不受支持：{}", schema_version),
            ));
        }
        let flags = read_u16_le(header_slice, 6)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取帧标志位"))?;
        let op_kind = WalOperationKind::from_code(header_slice[8])?;
        let compression = CompressionKind::from_code(header_slice[9])?;
        let epoch_raw = read_u64_le(header_slice, 12)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取纪元编号"))?;
        let lsn_raw = read_u64_le(header_slice, 20)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取日志序号"))?;
        let tx_raw = read_u64_le(header_slice, 28)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取事务编号"))?;
        let payload_len = read_u32_le(header_slice, 36)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取载荷长度"))?;
        let payload_crc32c = read_u32_le(header_slice, 40).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFrameHeader, "无法读取载荷校验和")
        })?;
        Ok(Self {
            schema_version,
            flags,
            op_kind,
            compression,
            epoch: Epoch(epoch_raw),
            lsn: Lsn(lsn_raw),
            tx_id: TransactionId(tx_raw),
            payload_len,
            payload_crc32c,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub header: WalFrameHeader,
    pub payload: Vec<u8>,
}

impl WalFrame {
    pub fn build(
        op_kind: WalOperationKind,
        epoch: Epoch,
        lsn: Lsn,
        tx_id: TransactionId,
        compression: CompressionKind,
        raw_payload: &[u8],
    ) -> Result<Self, WalError> {
        let compressed = compression.compress(raw_payload);
        let payload_len = u32::try_from(compressed.len()).map_err(|_| {
            WalError::new(WalErrorKind::CapacityExceeded, "单帧载荷超过四字节长度上限")
        })?;
        let payload_crc32c = crc32c_bytes(&compressed);
        let header = WalFrameHeader {
            schema_version: wal_schema_v1(),
            flags: 0,
            op_kind,
            compression,
            epoch,
            lsn,
            tx_id,
            payload_len,
            payload_crc32c,
        };
        Ok(Self {
            header,
            payload: compressed,
        })
    }

    pub fn encoded_len(&self) -> usize {
        wal_header_len() + self.payload.len()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.encoded_len());
        out.extend_from_slice(&self.header.encode());
        out.extend_from_slice(&self.payload);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<(Self, usize), WalError> {
        let header = WalFrameHeader::decode(bytes)?;
        let payload_len = header.payload_len as usize;
        let total_len = wal_header_len()
            .checked_add(payload_len)
            .ok_or_else(|| WalError::new(WalErrorKind::CorruptedFrameHeader, "帧总长度发生溢出"))?;
        if bytes.len() < total_len {
            return Err(WalError::new(
                WalErrorKind::TruncatedFrame,
                "帧载荷字节不完整，疑似崩溃导致撕裂写入",
            )
            .with_lsn(header.lsn.value()));
        }
        let payload = &bytes[wal_header_len()..total_len];
        let computed_crc = crc32c_bytes(payload);
        if computed_crc != header.payload_crc32c {
            return Err(WalError::new(
                WalErrorKind::CorruptedFramePayload,
                "帧载荷循环冗余校验失败",
            )
            .with_lsn(header.lsn.value()));
        }
        Ok((
            Self {
                header,
                payload: payload.to_vec(),
            },
            total_len,
        ))
    }

    pub fn raw_payload(&self) -> Result<Vec<u8>, WalError> {
        self.header.compression.decompress(&self.payload)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamDecodeReport {
    pub frames: Vec<WalFrame>,
    pub valid_bytes: usize,
    pub truncated_tail_bytes: usize,
    pub first_error: Option<WalError>,
}

pub fn decode_stream(bytes: &[u8], allow_torn_tail: bool) -> StreamDecodeReport {
    let mut offset = 0usize;
    let mut frames = Vec::new();
    let mut truncated_tail_bytes = 0usize;
    let mut first_error = None;
    while offset < bytes.len() {
        match WalFrame::decode(&bytes[offset..]) {
            Ok((frame, consumed)) => {
                offset += consumed;
                frames.push(frame);
            }
            Err(err) => {
                if err.kind() == WalErrorKind::TruncatedFrame && allow_torn_tail {
                    truncated_tail_bytes = bytes.len() - offset;
                    first_error = Some(err);
                    break;
                }
                first_error = Some(err);
                break;
            }
        }
    }
    StreamDecodeReport {
        frames,
        valid_bytes: offset,
        truncated_tail_bytes,
        first_error,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityKind {
    Track,
    AudioClip,
    MidiClip,
    AutomationLane,
    PluginInstance,
    MixerBus,
    SendRoute,
    Marker,
    TempoEvent,
    ProjectMeta,
}

impl EntityKind {
    pub fn to_code(self) -> u8 {
        match self {
            Self::Track => 1,
            Self::AudioClip => 2,
            Self::MidiClip => 3,
            Self::AutomationLane => 4,
            Self::PluginInstance => 5,
            Self::MixerBus => 6,
            Self::SendRoute => 7,
            Self::Marker => 8,
            Self::TempoEvent => 9,
            Self::ProjectMeta => 10,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, WalError> {
        match code {
            1 => Ok(Self::Track),
            2 => Ok(Self::AudioClip),
            3 => Ok(Self::MidiClip),
            4 => Ok(Self::AutomationLane),
            5 => Ok(Self::PluginInstance),
            6 => Ok(Self::MixerBus),
            7 => Ok(Self::SendRoute),
            8 => Ok(Self::Marker),
            9 => Ok(Self::TempoEvent),
            10 => Ok(Self::ProjectMeta),
            _ => Err(WalError::new(
                WalErrorKind::CorruptedFramePayload,
                format!("无法识别的工程实体类型编码：{}", code),
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::AudioClip => "音频片段",
            Self::MidiClip => "音符片段",
            Self::AutomationLane => "自动化曲线",
            Self::PluginInstance => "插件实例",
            Self::MixerBus => "混音总线",
            Self::SendRoute => "发送路由",
            Self::Marker => "时间轴标记",
            Self::TempoEvent => "速度事件",
            Self::ProjectMeta => "工程元信息",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityRecord {
    pub entity_id: EntityId,
    pub kind: EntityKind,
    pub version: u64,
    pub revision_lsn: Lsn,
    pub deleted: bool,
    pub properties: BTreeMap<String, Vec<u8>>,
}

impl EntityRecord {
    pub fn new(entity_id: EntityId, kind: EntityKind, lsn: Lsn) -> Self {
        Self {
            entity_id,
            kind,
            version: 1,
            revision_lsn: lsn,
            deleted: false,
            properties: BTreeMap::new(),
        }
    }

    pub fn with_property(mut self, key: impl Into<String>, value: Vec<u8>) -> Self {
        self.properties.insert(key.into(), value);
        self
    }

    pub fn digest(&self) -> u64 {
        let mut h = content_hash64(&self.entity_id.0.to_le_bytes());
        h = combine_hash64(h, u64::from(self.kind.to_code()));
        h = combine_hash64(h, self.version);
        h = combine_hash64(h, u64::from(self.deleted));
        for (k, v) in &self.properties {
            h = combine_hash64(h, content_hash64(k.as_bytes()));
            h = combine_hash64(h, content_hash64(v));
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaFieldChange {
    pub entity_id: EntityId,
    pub kind: EntityKind,
    pub key: String,
    pub value: Option<Vec<u8>>,
}

impl DeltaFieldChange {
    pub fn encode(&self) -> Result<Vec<u8>, WalError> {
        let key_bytes = self.key.as_bytes();
        let key_len = u16::try_from(key_bytes.len())
            .map_err(|_| WalError::new(WalErrorKind::CapacityExceeded, "属性键名长度超出上限"))?;
        let mut out = Vec::new();
        write_u64_le(&mut out, self.entity_id.0);
        out.push(self.kind.to_code());
        write_u16_le(&mut out, key_len);
        out.extend_from_slice(key_bytes);
        match &self.value {
            Some(val) => {
                let val_len = u32::try_from(val.len()).map_err(|_| {
                    WalError::new(WalErrorKind::CapacityExceeded, "属性值长度超出上限")
                })?;
                out.push(1);
                write_u32_le(&mut out, val_len);
                out.extend_from_slice(val);
            }
            None => {
                out.push(0);
            }
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WalError> {
        let entity_raw = read_u64_le(bytes, 0).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录缺少实体编号")
        })?;
        let kind_code = *bytes.get(8).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录缺少实体类型")
        })?;
        let kind = EntityKind::from_code(kind_code)?;
        let key_len = read_u16_le(bytes, 9).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录缺少键名长度")
        })? as usize;
        let key_end = 11usize.checked_add(key_len).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录键名长度溢出")
        })?;
        let key_slice = bytes.get(11..key_end).ok_or_else(|| {
            WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录键名被截断")
        })?;
        let key = String::from_utf8(key_slice.to_vec()).map_err(|_| {
            WalError::new(
                WalErrorKind::CorruptedFramePayload,
                "增量记录键名不是合法文本",
            )
        })?;
        let flag = *bytes.get(key_end).ok_or_else(|| {
            WalError::new(
                WalErrorKind::CorruptedFramePayload,
                "增量记录缺少值存在标记",
            )
        })?;
        let value = match flag {
            0 => None,
            1 => {
                let len_off = key_end + 1;
                let val_len = read_u32_le(bytes, len_off).ok_or_else(|| {
                    WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录缺少值长度")
                })? as usize;
                let val_start = len_off + 4;
                let val_end = val_start.checked_add(val_len).ok_or_else(|| {
                    WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录值长度溢出")
                })?;
                let slice = bytes.get(val_start..val_end).ok_or_else(|| {
                    WalError::new(WalErrorKind::CorruptedFramePayload, "增量记录值内容被截断")
                })?;
                Some(slice.to_vec())
            }
            _ => {
                return Err(WalError::new(
                    WalErrorKind::CorruptedFramePayload,
                    format!("增量记录值标记非法：{}", flag),
                ));
            }
        };
        Ok(Self {
            entity_id: EntityId(entity_raw),
            kind,
            key,
            value,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectStateSnapshot {
    pub entities: BTreeMap<u64, EntityRecord>,
    pub applied_lsn: Lsn,
    pub epoch: Epoch,
}

impl ProjectStateSnapshot {
    pub fn empty() -> Self {
        Self {
            entities: BTreeMap::new(),
            applied_lsn: Lsn(0),
            epoch: Epoch(1),
        }
    }

    pub fn apply_delta(&mut self, change: &DeltaFieldChange, lsn: Lsn) {
        let entry = self
            .entities
            .entry(change.entity_id.0)
            .or_insert_with(|| EntityRecord::new(change.entity_id, change.kind, lsn));
        entry.kind = change.kind;
        entry.deleted = false;
        entry.revision_lsn = lsn;
        entry.version = entry.version.saturating_add(1);
        match &change.value {
            Some(val) => {
                entry.properties.insert(change.key.clone(), val.clone());
            }
            None => {
                entry.properties.remove(&change.key);
            }
        }
        if lsn > self.applied_lsn {
            self.applied_lsn = lsn;
        }
    }

    pub fn mark_deleted(&mut self, entity_id: EntityId, lsn: Lsn) -> Result<(), WalError> {
        let entry = self.entities.get_mut(&entity_id.0).ok_or_else(|| {
            WalError::new(
                WalErrorKind::DeltaTargetMissing,
                format!("尝试删除不存在的实体：{}", entity_id.0),
            )
            .with_lsn(lsn.value())
        })?;
        entry.deleted = true;
        entry.revision_lsn = lsn;
        entry.version = entry.version.saturating_add(1);
        if lsn > self.applied_lsn {
            self.applied_lsn = lsn;
        }
        Ok(())
    }

    pub fn gc_tombstones(&mut self, min_keep_lsn: Lsn) -> usize {
        let to_remove: Vec<u64> = self
            .entities
            .iter()
            .filter(|(_, rec)| rec.deleted && rec.revision_lsn < min_keep_lsn)
            .map(|(id, _)| *id)
            .collect();
        let count = to_remove.len();
        for id in to_remove {
            self.entities.remove(&id);
        }
        count
    }

    pub fn live_entity_count(&self) -> usize {
        self.entities.values().filter(|r| !r.deleted).count()
    }

    pub fn tombstone_count(&self) -> usize {
        self.entities.values().filter(|r| r.deleted).count()
    }

    pub fn state_hash(&self) -> u64 {
        let mut h = content_hash64(&self.epoch.value().to_le_bytes());
        h = combine_hash64(h, self.applied_lsn.value());
        for rec in self.entities.values() {
            if !rec.deleted {
                h = combine_hash64(h, rec.digest());
            }
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedMutation {
    pub op_kind: WalOperationKind,
    pub entity_id: Option<EntityId>,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTransaction {
    pub tx_id: TransactionId,
    pub epoch: Epoch,
    pub start_lsn: Lsn,
    pub mutations: Vec<StagedMutation>,
    pub staged_bytes: usize,
    pub committed: bool,
    pub aborted: bool,
}

impl ActiveTransaction {
    pub fn new(tx_id: TransactionId, epoch: Epoch, start_lsn: Lsn) -> Self {
        Self {
            tx_id,
            epoch,
            start_lsn,
            mutations: Vec::new(),
            staged_bytes: 0,
            committed: false,
            aborted: false,
        }
    }

    pub fn stage(&mut self, mutation: StagedMutation) {
        self.staged_bytes += mutation.payload.len();
        self.mutations.push(mutation);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteCoalesceBuffer {
    pending: BTreeMap<(u64, String), DeltaFieldChange>,
    raw_writes: u64,
    coalesced_writes: u64,
    bytes_saved: usize,
}

impl WriteCoalesceBuffer {
    pub fn new() -> Self {
        Self {
            pending: BTreeMap::new(),
            raw_writes: 0,
            coalesced_writes: 0,
            bytes_saved: 0,
        }
    }

    pub fn push(&mut self, change: DeltaFieldChange) {
        self.raw_writes += 1;
        let key = (change.entity_id.0, change.key.clone());
        let new_size = change.value.as_ref().map_or(0, Vec::len);
        if let Some(prev) = self.pending.insert(key, change) {
            let old_size = prev.value.as_ref().map_or(0, Vec::len);
            self.coalesced_writes += 1;
            self.bytes_saved += old_size.min(new_size);
        }
    }

    pub fn drain_sorted(&mut self) -> Vec<DeltaFieldChange> {
        let keys: Vec<(u64, String)> = self.pending.keys().cloned().collect();
        let mut out = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(val) = self.pending.remove(&key) {
                out.push(val);
            }
        }
        out
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn raw_writes(&self) -> u64 {
        self.raw_writes
    }

    pub fn coalesced_writes(&self) -> u64 {
        self.coalesced_writes
    }

    pub fn bytes_saved(&self) -> usize {
        self.bytes_saved
    }
}

impl Default for WriteCoalesceBuffer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalSegmentMeta {
    pub segment_id: SegmentId,
    pub first_lsn: Lsn,
    pub last_lsn: Lsn,
    pub first_epoch: Epoch,
    pub last_epoch: Epoch,
    pub record_count: usize,
    pub byte_size: usize,
    pub state: SegmentState,
    pub sealed_checksum: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalSegment {
    pub meta: WalSegmentMeta,
    pub data: Vec<u8>,
}

impl WalSegment {
    pub fn open(segment_id: SegmentId, epoch: Epoch, start_lsn: Lsn) -> Self {
        Self {
            meta: WalSegmentMeta {
                segment_id,
                first_lsn: start_lsn,
                last_lsn: start_lsn,
                first_epoch: epoch,
                last_epoch: epoch,
                record_count: 0,
                byte_size: 0,
                state: SegmentState::Open,
                sealed_checksum: None,
            },
            data: Vec::new(),
        }
    }

    pub fn append(&mut self, frame: &WalFrame, config: &WalSpecConfig) -> Result<(), WalError> {
        if self.meta.state != SegmentState::Open {
            return Err(WalError::new(
                WalErrorKind::SegmentSealed,
                "日志分片已封存，禁止继续追加写入",
            )
            .with_segment(self.meta.segment_id.0));
        }
        let encoded = frame.encode();
        if self.meta.byte_size + encoded.len() > config.max_segment_bytes
            && self.meta.record_count > 0
        {
            return Err(WalError::new(
                WalErrorKind::SegmentOverflow,
                "当前日志分片字节数已达上限，需要轮转",
            )
            .with_segment(self.meta.segment_id.0));
        }
        if self.meta.record_count >= config.max_records_per_segment {
            return Err(WalError::new(
                WalErrorKind::SegmentOverflow,
                "当前日志分片记录数已达上限，需要轮转",
            )
            .with_segment(self.meta.segment_id.0));
        }
        if self.meta.record_count == 0 {
            self.meta.first_lsn = frame.header.lsn;
            self.meta.first_epoch = frame.header.epoch;
        }
        self.meta.last_lsn = frame.header.lsn;
        self.meta.last_epoch = frame.header.epoch;
        self.meta.record_count += 1;
        self.meta.byte_size += encoded.len();
        self.data.extend_from_slice(&encoded);
        Ok(())
    }

    pub fn seal(&mut self) -> u32 {
        let checksum = crc32c_bytes(&self.data);
        self.meta.state = SegmentState::Sealed;
        self.meta.sealed_checksum = Some(checksum);
        checksum
    }

    pub fn verify_integrity(&self) -> Result<(), WalError> {
        if let Some(saved) = self.meta.sealed_checksum {
            let actual = crc32c_bytes(&self.data);
            if actual != saved {
                return Err(WalError::new(
                    WalErrorKind::ChecksumMismatch,
                    "已封存日志分片完整性校验失败",
                )
                .with_segment(self.meta.segment_id.0));
            }
        }
        let report = decode_stream(&self.data, false);
        if let Some(err) = report.first_error {
            return Err(err.with_segment(self.meta.segment_id.0));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutosaveTriggerReason {
    IntervalElapsed,
    DirtyBytesThreshold,
    RecordCountThreshold,
    TransportIdleHint,
    ExplicitSaveCommand,
    ManualCheckpoint,
}

impl AutosaveTriggerReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IntervalElapsed => "到达自动保存时间间隔",
            Self::DirtyBytesThreshold => "脏字节超过检查点阈值",
            Self::RecordCountThreshold => "增量记录数超过检查点阈值",
            Self::TransportIdleHint => "走带空闲窗口触发刷盘",
            Self::ExplicitSaveCommand => "用户显式执行保存",
            Self::ManualCheckpoint => "手动触发检查点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveScheduler {
    last_autosave_ms: u64,
    dirty_bytes_since_checkpoint: usize,
    records_since_checkpoint: usize,
    total_flushes: u64,
    total_syncs: u64,
    total_checkpoints: u64,
}

impl AutosaveScheduler {
    pub fn new(start_ms: u64) -> Self {
        Self {
            last_autosave_ms: start_ms,
            dirty_bytes_since_checkpoint: 0,
            records_since_checkpoint: 0,
            total_flushes: 0,
            total_syncs: 0,
            total_checkpoints: 0,
        }
    }

    pub fn record_write(&mut self, bytes: usize, records: usize) {
        self.dirty_bytes_since_checkpoint = self.dirty_bytes_since_checkpoint.saturating_add(bytes);
        self.records_since_checkpoint = self.records_since_checkpoint.saturating_add(records);
    }

    pub fn should_checkpoint(
        &self,
        now_ms: u64,
        config: &WalSpecConfig,
    ) -> Option<AutosaveTriggerReason> {
        if self.records_since_checkpoint >= config.checkpoint_record_threshold {
            return Some(AutosaveTriggerReason::RecordCountThreshold);
        }
        if self.dirty_bytes_since_checkpoint >= config.checkpoint_dirty_bytes_threshold {
            return Some(AutosaveTriggerReason::DirtyBytesThreshold);
        }
        if self.records_since_checkpoint > 0
            && now_ms.saturating_sub(self.last_autosave_ms) >= config.autosave_interval_ms
        {
            return Some(AutosaveTriggerReason::IntervalElapsed);
        }
        None
    }

    pub fn mark_flushed(&mut self, now_ms: u64, synced: bool) {
        self.last_autosave_ms = now_ms;
        self.total_flushes += 1;
        if synced {
            self.total_syncs += 1;
        }
    }

    pub fn mark_checkpointed(&mut self, now_ms: u64) {
        self.last_autosave_ms = now_ms;
        self.dirty_bytes_since_checkpoint = 0;
        self.records_since_checkpoint = 0;
        self.total_checkpoints += 1;
    }

    pub fn dirty_bytes(&self) -> usize {
        self.dirty_bytes_since_checkpoint
    }

    pub fn pending_records(&self) -> usize {
        self.records_since_checkpoint
    }

    pub fn total_flushes(&self) -> u64 {
        self.total_flushes
    }

    pub fn total_syncs(&self) -> u64 {
        self.total_syncs
    }

    pub fn total_checkpoints(&self) -> u64 {
        self.total_checkpoints
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotManifest {
    pub snapshot_id: SnapshotId,
    pub parent_snapshot_id: Option<SnapshotId>,
    pub checkpoint_lsn: Lsn,
    pub epoch: Epoch,
    pub entity_count: usize,
    pub state_hash: u64,
    pub state: ProjectStateSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionPlan {
    pub reclaimable_segments: Vec<SegmentId>,
    pub retained_segments: Vec<SegmentId>,
    pub reclaimable_bytes: usize,
    pub retained_snapshots: usize,
    pub dropped_snapshots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryIssue {
    pub fault_kind: CrashFaultKind,
    pub segment_id: Option<SegmentId>,
    pub lsn: Option<Lsn>,
    pub description: String,
    pub repaired: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub strategy_used: RecoveryStrategy,
    pub base_snapshot_id: Option<SnapshotId>,
    pub recovered_lsn: Lsn,
    pub recovered_epoch: Epoch,
    pub replayed_records: usize,
    pub committed_tx_applied: usize,
    pub uncommitted_tx_rolled_back: usize,
    pub torn_tail_bytes_truncated: usize,
    pub corrupted_frames_skipped: usize,
    pub zero_loss_verified: bool,
    pub issues: Vec<RecoveryIssue>,
}

impl RecoveryReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "恢复策略={}，恢复至序号={}，重放记录={}，提交事务={}，回滚未提交事务={}，截断撕裂字节={}，零丢失校验={}",
            self.strategy_used.label_zh(),
            self.recovered_lsn.value(),
            self.replayed_records,
            self.committed_tx_applied,
            self.uncommitted_tx_rolled_back,
            self.torn_tail_bytes_truncated,
            if self.zero_loss_verified {
                "通过"
            } else {
                "存在异常"
            }
        )
    }
}

pub struct FaultInjector;

impl FaultInjector {
    pub fn truncate_tail(segment: &mut WalSegment, bytes_to_drop: usize) {
        let keep = segment.data.len().saturating_sub(bytes_to_drop);
        segment.data.truncate(keep);
        segment.meta.byte_size = keep;
        segment.meta.sealed_checksum = None;
    }

    pub fn flip_header_byte(segment: &mut WalSegment, byte_offset: usize) -> bool {
        if byte_offset < wal_header_len() && byte_offset < segment.data.len() {
            segment.data[byte_offset] ^= 0x5A;
            true
        } else {
            false
        }
    }

    pub fn flip_payload_byte(segment: &mut WalSegment, relative_offset: usize) -> bool {
        let target = wal_header_len().saturating_add(relative_offset);
        if target < segment.data.len() {
            segment.data[target] ^= 0xA5;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalTelemetrySnapshot {
    pub lifecycle_state: JournalLifecycleState,
    pub current_epoch: Epoch,
    pub current_lsn: Lsn,
    pub live_entities: usize,
    pub tombstone_entities: usize,
    pub segment_count: usize,
    pub snapshot_count: usize,
    pub open_transactions: usize,
    pub pending_coalesced_updates: usize,
    pub raw_coalesced_inputs: u64,
    pub coalesced_merges: u64,
    pub bytes_saved_by_coalescing: usize,
    pub total_flushes: u64,
    pub total_syncs: u64,
    pub total_checkpoints: u64,
    pub total_bytes_written: usize,
}

impl WalTelemetrySnapshot {
    pub fn diagnostic_summary_zh(&self) -> String {
        format!(
            "状态={}，纪元={}，最新序号={}，存活实体={}，分片数={}，快照数={}，未结事务={}，刷盘={}，检查点={}，合并节省字节={}",
            self.lifecycle_state.label_zh(),
            self.current_epoch.value(),
            self.current_lsn.value(),
            self.live_entities,
            self.segment_count,
            self.snapshot_count,
            self.open_transactions,
            self.total_flushes,
            self.total_checkpoints,
            self.bytes_saved_by_coalescing
        )
    }
}

#[derive(Debug, Clone)]
pub struct WalJournalEngine {
    config: WalSpecConfig,
    state: JournalLifecycleState,
    epoch: Epoch,
    next_lsn: Lsn,
    next_tx_id: u64,
    next_segment_id: u64,
    next_snapshot_id: u64,
    project: ProjectStateSnapshot,
    active_txs: BTreeMap<u64, ActiveTransaction>,
    coalesce: WriteCoalesceBuffer,
    segments: BTreeMap<u64, WalSegment>,
    active_segment_id: u64,
    snapshots: BTreeMap<u64, SnapshotManifest>,
    scheduler: AutosaveScheduler,
    total_bytes_written: usize,
    last_recovery: Option<RecoveryReport>,
}

impl WalJournalEngine {
    pub fn new(config: WalSpecConfig, start_ms: u64) -> Result<Self, WalError> {
        config.validate()?;
        let initial_seg_id = SegmentId(1);
        let initial_epoch = Epoch(1);
        let mut segments = BTreeMap::new();
        segments.insert(
            initial_seg_id.0,
            WalSegment::open(initial_seg_id, initial_epoch, Lsn(1)),
        );
        Ok(Self {
            config,
            state: JournalLifecycleState::Active,
            epoch: initial_epoch,
            next_lsn: Lsn(1),
            next_tx_id: 1,
            next_segment_id: 2,
            next_snapshot_id: 1,
            project: ProjectStateSnapshot::empty(),
            active_txs: BTreeMap::new(),
            coalesce: WriteCoalesceBuffer::new(),
            segments,
            active_segment_id: initial_seg_id.0,
            snapshots: BTreeMap::new(),
            scheduler: AutosaveScheduler::new(start_ms),
            total_bytes_written: 0,
            last_recovery: None,
        })
    }

    pub fn config(&self) -> &WalSpecConfig {
        &self.config
    }

    pub fn lifecycle_state(&self) -> JournalLifecycleState {
        self.state
    }

    pub fn current_epoch(&self) -> Epoch {
        self.epoch
    }

    pub fn current_lsn(&self) -> Lsn {
        Lsn(self.next_lsn.value().saturating_sub(1))
    }

    pub fn project_state(&self) -> &ProjectStateSnapshot {
        &self.project
    }

    pub fn last_recovery_report(&self) -> Option<&RecoveryReport> {
        self.last_recovery.as_ref()
    }

    pub fn transition_state(&mut self, target: JournalLifecycleState) -> Result<(), WalError> {
        if !self.state.can_transition_to(target) {
            return Err(WalError::new(
                WalErrorKind::InvalidStateTransition,
                format!(
                    "不允许从状态「{}」切换至「{}」",
                    self.state.label_zh(),
                    target.label_zh()
                ),
            ));
        }
        self.state = target;
        Ok(())
    }

    fn ensure_writable(&self) -> Result<(), WalError> {
        if self.state != JournalLifecycleState::Active {
            return Err(WalError::new(
                WalErrorKind::InvalidStateTransition,
                format!("当前状态「{}」不允许写入增量日志", self.state.label_zh()),
            ));
        }
        Ok(())
    }

    fn allocate_lsn(&mut self) -> Result<Lsn, WalError> {
        let allocated = self.next_lsn;
        self.next_lsn = allocated.next()?;
        Ok(allocated)
    }

    fn append_frame(&mut self, frame: &WalFrame) -> Result<(), WalError> {
        let seg_id = self.active_segment_id;
        let encoded_len = frame.encoded_len();
        let needs_rotate = match self.segments.get_mut(&seg_id) {
            Some(seg) => match seg.append(frame, &self.config) {
                Ok(()) => false,
                Err(err) if err.kind() == WalErrorKind::SegmentOverflow => true,
                Err(err) => return Err(err),
            },
            None => {
                return Err(
                    WalError::new(WalErrorKind::SegmentNotFound, "找不到当前活跃日志分片")
                        .with_segment(seg_id),
                );
            }
        };
        if needs_rotate {
            if let Some(old_seg) = self.segments.get_mut(&seg_id) {
                old_seg.seal();
            }
            let new_seg_id = SegmentId(self.next_segment_id);
            self.next_segment_id = self.next_segment_id.saturating_add(1);
            let mut new_seg = WalSegment::open(new_seg_id, self.epoch, frame.header.lsn);
            new_seg.append(frame, &self.config)?;
            self.segments.insert(new_seg_id.0, new_seg);
            self.active_segment_id = new_seg_id.0;
        }
        self.total_bytes_written = self.total_bytes_written.saturating_add(encoded_len);
        self.scheduler.record_write(encoded_len, 1);
        Ok(())
    }

    pub fn begin_transaction(&mut self) -> Result<TransactionId, WalError> {
        self.ensure_writable()?;
        if self.active_txs.len() >= self.config.max_open_transactions {
            return Err(WalError::new(
                WalErrorKind::WriteBufferFull,
                "并发打开的事务数量已达到配置上限",
            ));
        }
        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let lsn = self.allocate_lsn()?;
        let frame = WalFrame::build(
            WalOperationKind::BeginTx,
            self.epoch,
            lsn,
            tx_id,
            self.config.default_compression,
            &[],
        )?;
        self.append_frame(&frame)?;
        let tx = ActiveTransaction::new(tx_id, self.epoch, lsn);
        self.active_txs.insert(tx_id.0, tx);
        Ok(tx_id)
    }

    pub fn stage_delta(
        &mut self,
        tx_id: TransactionId,
        op_kind: WalOperationKind,
        change: DeltaFieldChange,
    ) -> Result<(), WalError> {
        self.ensure_writable()?;
        if !op_kind.is_data_mutation() {
            return Err(WalError::new(
                WalErrorKind::TransactionStateInvalid,
                "该操作类型不属于数据变更类记录",
            ));
        }
        let payload = change.encode()?;
        let tx = self.active_txs.get_mut(&tx_id.0).ok_or_else(|| {
            WalError::new(
                WalErrorKind::TransactionNotFound,
                format!("找不到事务编号：{}", tx_id.0),
            )
        })?;
        if tx.committed || tx.aborted {
            return Err(WalError::new(
                WalErrorKind::TransactionStateInvalid,
                "事务已结束，禁止继续暂存变更",
            ));
        }
        tx.stage(StagedMutation {
            op_kind,
            entity_id: Some(change.entity_id),
            payload,
        });
        Ok(())
    }

    pub fn stage_delete(
        &mut self,
        tx_id: TransactionId,
        entity_id: EntityId,
    ) -> Result<(), WalError> {
        self.ensure_writable()?;
        let payload = entity_id.0.to_le_bytes().to_vec();
        let tx = self.active_txs.get_mut(&tx_id.0).ok_or_else(|| {
            WalError::new(
                WalErrorKind::TransactionNotFound,
                format!("找不到事务编号：{}", tx_id.0),
            )
        })?;
        if tx.committed || tx.aborted {
            return Err(WalError::new(
                WalErrorKind::TransactionStateInvalid,
                "事务已结束，禁止继续暂存删除",
            ));
        }
        tx.stage(StagedMutation {
            op_kind: WalOperationKind::DeleteEntity,
            entity_id: Some(entity_id),
            payload,
        });
        Ok(())
    }

    pub fn commit_transaction(
        &mut self,
        tx_id: TransactionId,
        now_ms: u64,
    ) -> Result<Lsn, WalError> {
        self.ensure_writable()?;
        let mut tx = self.active_txs.remove(&tx_id.0).ok_or_else(|| {
            WalError::new(
                WalErrorKind::TransactionNotFound,
                format!("找不到待提交事务：{}", tx_id.0),
            )
        })?;
        if tx.aborted {
            return Err(WalError::new(
                WalErrorKind::TransactionStateInvalid,
                "事务已中止，无法提交",
            ));
        }
        for mutation in &tx.mutations {
            let lsn = self.allocate_lsn()?;
            let frame = WalFrame::build(
                mutation.op_kind,
                self.epoch,
                lsn,
                tx_id,
                self.config.default_compression,
                &mutation.payload,
            )?;
            self.append_frame(&frame)?;
            match mutation.op_kind {
                WalOperationKind::DeleteEntity => {
                    if let Some(eid) = mutation.entity_id {
                        self.project.mark_deleted(eid, lsn)?;
                    }
                }
                _ => {
                    let delta = DeltaFieldChange::decode(&mutation.payload)?;
                    self.project.apply_delta(&delta, lsn);
                }
            }
        }
        let commit_lsn = self.allocate_lsn()?;
        let commit_frame = WalFrame::build(
            WalOperationKind::CommitTx,
            self.epoch,
            commit_lsn,
            tx_id,
            CompressionKind::None,
            &tx.mutations.len().to_le_bytes(),
        )?;
        self.append_frame(&commit_frame)?;
        tx.committed = true;
        let synced = self.config.durability_mode.requires_immediate_sync();
        self.scheduler.mark_flushed(now_ms, synced);
        Ok(commit_lsn)
    }

    pub fn abort_transaction(&mut self, tx_id: TransactionId) -> Result<Lsn, WalError> {
        self.ensure_writable()?;
        let mut tx = self.active_txs.remove(&tx_id.0).ok_or_else(|| {
            WalError::new(
                WalErrorKind::TransactionNotFound,
                format!("找不到待中止事务：{}", tx_id.0),
            )
        })?;
        tx.aborted = true;
        let lsn = self.allocate_lsn()?;
        let frame = WalFrame::build(
            WalOperationKind::AbortTx,
            self.epoch,
            lsn,
            tx_id,
            CompressionKind::None,
            &[],
        )?;
        self.append_frame(&frame)?;
        Ok(lsn)
    }

    pub fn queue_coalesced_delta(&mut self, change: DeltaFieldChange) -> Result<(), WalError> {
        self.ensure_writable()?;
        if self.coalesce.pending_count() >= self.config.max_pending_frames {
            return Err(WalError::new(
                WalErrorKind::WriteBufferFull,
                "写合并缓冲区已满，请先触发刷盘",
            ));
        }
        self.coalesce.push(change);
        Ok(())
    }

    pub fn flush_coalesced(&mut self, now_ms: u64) -> Result<Option<Lsn>, WalError> {
        self.ensure_writable()?;
        let drained = self.coalesce.drain_sorted();
        if drained.is_empty() {
            return Ok(None);
        }
        self.transition_state(JournalLifecycleState::Flushing)?;
        self.state = JournalLifecycleState::Active;
        let tx_id = self.begin_transaction()?;
        for change in drained {
            self.stage_delta(tx_id, WalOperationKind::PatchEntity, change)?;
        }
        let commit_lsn = self.commit_transaction(tx_id, now_ms)?;
        Ok(Some(commit_lsn))
    }

    pub fn write_save_barrier(&mut self, now_ms: u64) -> Result<Lsn, WalError> {
        self.ensure_writable()?;
        let _ = self.flush_coalesced(now_ms)?;
        let lsn = self.allocate_lsn()?;
        let frame = WalFrame::build(
            WalOperationKind::SaveBarrier,
            self.epoch,
            lsn,
            TransactionId(0),
            CompressionKind::None,
            &now_ms.to_le_bytes(),
        )?;
        self.append_frame(&frame)?;
        self.scheduler.mark_flushed(now_ms, true);
        Ok(lsn)
    }

    pub fn create_checkpoint(
        &mut self,
        now_ms: u64,
        _reason: AutosaveTriggerReason,
    ) -> Result<SnapshotManifest, WalError> {
        self.ensure_writable()?;
        let _ = self.flush_coalesced(now_ms)?;
        self.transition_state(JournalLifecycleState::Checkpointing)?;
        let lsn = self.allocate_lsn()?;
        self.project.applied_lsn = lsn;
        self.project.epoch = self.epoch;
        let snapshot_id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let parent_snapshot_id = self.snapshots.keys().next_back().map(|id| SnapshotId(*id));
        let state_hash = self.project.state_hash();
        let manifest = SnapshotManifest {
            snapshot_id,
            parent_snapshot_id,
            checkpoint_lsn: lsn,
            epoch: self.epoch,
            entity_count: self.project.live_entity_count(),
            state_hash,
            state: self.project.clone(),
        };
        let frame = WalFrame::build(
            WalOperationKind::CheckpointMarker,
            self.epoch,
            lsn,
            TransactionId(0),
            CompressionKind::None,
            &state_hash.to_le_bytes(),
        )?;
        let result = self.append_frame(&frame);
        if let Err(err) = result {
            self.state = JournalLifecycleState::ReadOnlyDegraded;
            return Err(err);
        }
        let seal_lsn = self.allocate_lsn()?;
        let seal_frame = WalFrame::build(
            WalOperationKind::SnapshotSeal,
            self.epoch,
            seal_lsn,
            TransactionId(0),
            CompressionKind::None,
            &snapshot_id.0.to_le_bytes(),
        )?;
        self.append_frame(&seal_frame)?;
        self.snapshots.insert(snapshot_id.0, manifest.clone());
        self.scheduler.mark_checkpointed(now_ms);
        self.transition_state(JournalLifecycleState::Active)?;
        Ok(manifest)
    }

    pub fn plan_compaction(&self) -> CompactionPlan {
        let latest_ckpt_lsn = self
            .snapshots
            .values()
            .next_back()
            .map_or(Lsn(0), |s| s.checkpoint_lsn);
        let mut reclaimable_segments = Vec::new();
        let mut retained_segments = Vec::new();
        let mut reclaimable_bytes = 0usize;
        let sealed_ids: Vec<u64> = self
            .segments
            .iter()
            .filter(|(_, s)| s.meta.state == SegmentState::Sealed)
            .map(|(id, _)| *id)
            .collect();
        let keep_sealed = self.config.retention_sealed_segments;
        let sealed_excess = sealed_ids.len().saturating_sub(keep_sealed);
        for (idx, seg_id) in sealed_ids.iter().enumerate() {
            if let Some(seg) = self.segments.get(seg_id) {
                if idx < sealed_excess && seg.meta.last_lsn < latest_ckpt_lsn {
                    reclaimable_segments.push(SegmentId(*seg_id));
                    reclaimable_bytes += seg.meta.byte_size;
                } else {
                    retained_segments.push(SegmentId(*seg_id));
                }
            }
        }
        if self.segments.contains_key(&self.active_segment_id) {
            retained_segments.push(SegmentId(self.active_segment_id));
        }
        let dropped_snapshots = self
            .snapshots
            .len()
            .saturating_sub(self.config.retention_snapshot_count);
        let retained_snapshots = self.snapshots.len().saturating_sub(dropped_snapshots);
        CompactionPlan {
            reclaimable_segments,
            retained_segments,
            reclaimable_bytes,
            retained_snapshots,
            dropped_snapshots,
        }
    }

    pub fn execute_compaction(&mut self) -> Result<CompactionPlan, WalError> {
        self.ensure_writable()?;
        self.transition_state(JournalLifecycleState::Compacting)?;
        let plan = self.plan_compaction();
        for seg_id in &plan.reclaimable_segments {
            self.segments.remove(&seg_id.0);
        }
        while self.snapshots.len() > self.config.retention_snapshot_count {
            if let Some((oldest_key, _)) = self.snapshots.iter().next() {
                let key = *oldest_key;
                self.snapshots.remove(&key);
            }
        }
        if let Some(latest) = self.snapshots.values().next_back() {
            let min_keep = latest.checkpoint_lsn;
            let _ = self.project.gc_tombstones(min_keep);
        }
        self.transition_state(JournalLifecycleState::Active)?;
        Ok(plan)
    }

    pub fn maybe_autosave_checkpoint(
        &mut self,
        now_ms: u64,
    ) -> Result<Option<SnapshotManifest>, WalError> {
        if let Some(reason) = self.scheduler.should_checkpoint(now_ms, &self.config) {
            let manifest = self.create_checkpoint(now_ms, reason)?;
            Ok(Some(manifest))
        } else {
            Ok(None)
        }
    }

    pub fn active_segment_mut(&mut self) -> Option<&mut WalSegment> {
        self.segments.get_mut(&self.active_segment_id)
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn close(&mut self) -> Result<(), WalError> {
        self.transition_state(JournalLifecycleState::Closed)
    }

    pub fn recover_from_crash(&mut self) -> Result<RecoveryReport, WalError> {
        self.transition_state(JournalLifecycleState::Recovering)?;
        let mut issues = Vec::new();
        let mut strategy_used = RecoveryStrategy::ZeroLossForwardReplay;
        let base_manifest = self.snapshots.values().next_back().cloned();
        let mut recovered_state = match &base_manifest {
            Some(m) => m.state.clone(),
            None => ProjectStateSnapshot::empty(),
        };
        let base_lsn = base_manifest.as_ref().map_or(Lsn(0), |m| m.checkpoint_lsn);
        let mut max_lsn = base_lsn;
        let mut max_epoch = base_manifest.as_ref().map_or(Epoch(1), |m| m.epoch);
        let mut replayed_records = 0usize;
        let mut committed_tx_applied = 0usize;
        let mut torn_tail_bytes_truncated = 0usize;
        let mut corrupted_frames_skipped = 0usize;
        let mut pending_tx_mutations: BTreeMap<u64, Vec<WalFrame>> = BTreeMap::new();
        let mut aborted_txs: BTreeSet<u64> = BTreeSet::new();
        let mut committed_txs: BTreeSet<u64> = BTreeSet::new();
        let mut expected_prev_lsn: Option<u64> = None;

        let seg_ids: Vec<u64> = self.segments.keys().copied().collect();
        for seg_id in seg_ids {
            let seg = match self.segments.get(&seg_id) {
                Some(s) => s,
                None => continue,
            };
            let decoded = decode_stream(&seg.data, self.config.allow_torn_tail_repair);
            if decoded.truncated_tail_bytes > 0 {
                torn_tail_bytes_truncated += decoded.truncated_tail_bytes;
                strategy_used = RecoveryStrategy::RepairTornTailAndContinue;
                issues.push(RecoveryIssue {
                    fault_kind: CrashFaultKind::TornWriteTail,
                    segment_id: Some(SegmentId(seg_id)),
                    lsn: None,
                    description: format!(
                        "检测到分片 {} 尾部撕裂写入，已截断 {} 字节",
                        seg_id, decoded.truncated_tail_bytes
                    ),
                    repaired: true,
                });
            } else if let Some(err) = decoded.first_error {
                corrupted_frames_skipped += 1;
                let fault_kind = match err.kind() {
                    WalErrorKind::CorruptedFramePayload => CrashFaultKind::BitFlipPayload,
                    _ => CrashFaultKind::BitFlipHeader,
                };
                strategy_used = RecoveryStrategy::RollbackToLastCleanCommit;
                issues.push(RecoveryIssue {
                    fault_kind,
                    segment_id: Some(SegmentId(seg_id)),
                    lsn: err.lsn().map(Lsn),
                    description: err.message().to_string(),
                    repaired: false,
                });
            }
            for frame in decoded.frames {
                let lsn_val = frame.header.lsn.value();
                if let Some(prev) = expected_prev_lsn
                    && lsn_val != prev + 1
                {
                    issues.push(RecoveryIssue {
                        fault_kind: CrashFaultKind::OutOfOrderLsn,
                        segment_id: Some(SegmentId(seg_id)),
                        lsn: Some(frame.header.lsn),
                        description: format!(
                            "检测到序号跳跃：上一序号={}，当前序号={}",
                            prev, lsn_val
                        ),
                        repaired: false,
                    });
                }
                expected_prev_lsn = Some(lsn_val);
                if frame.header.epoch < max_epoch && self.config.enforce_monotonic_epoch {
                    issues.push(RecoveryIssue {
                        fault_kind: CrashFaultKind::StaleEpochRecord,
                        segment_id: Some(SegmentId(seg_id)),
                        lsn: Some(frame.header.lsn),
                        description: "检测到过期纪元记录，已跳过重放".to_string(),
                        repaired: true,
                    });
                    continue;
                }
                if frame.header.epoch > max_epoch {
                    max_epoch = frame.header.epoch;
                }
                if frame.header.lsn <= base_lsn {
                    continue;
                }
                replayed_records += 1;
                if frame.header.lsn > max_lsn {
                    max_lsn = frame.header.lsn;
                }
                let tx_id = frame.header.tx_id.0;
                match frame.header.op_kind {
                    WalOperationKind::BeginTx => {
                        pending_tx_mutations.entry(tx_id).or_default();
                    }
                    WalOperationKind::AbortTx => {
                        if pending_tx_mutations.remove(&tx_id).is_none() {
                            issues.push(RecoveryIssue {
                                fault_kind: CrashFaultKind::OrphanAbortTx,
                                segment_id: Some(SegmentId(seg_id)),
                                lsn: Some(frame.header.lsn),
                                description: format!("检测到孤立中止事务标记：{}", tx_id),
                                repaired: true,
                            });
                        }
                        aborted_txs.insert(tx_id);
                    }
                    WalOperationKind::CommitTx => {
                        if let Some(frames) = pending_tx_mutations.remove(&tx_id) {
                            for mf in frames {
                                let raw = mf.raw_payload()?;
                                match mf.header.op_kind {
                                    WalOperationKind::DeleteEntity => {
                                        if let Some(id_val) = read_u64_le(&raw, 0) {
                                            let _ = recovered_state
                                                .mark_deleted(EntityId(id_val), mf.header.lsn);
                                        }
                                    }
                                    _ => {
                                        let delta = DeltaFieldChange::decode(&raw)?;
                                        recovered_state.apply_delta(&delta, mf.header.lsn);
                                    }
                                }
                            }
                            committed_txs.insert(tx_id);
                            committed_tx_applied += 1;
                        }
                    }
                    op if op.is_data_mutation() => {
                        if !aborted_txs.contains(&tx_id) && !committed_txs.contains(&tx_id) {
                            pending_tx_mutations.entry(tx_id).or_default().push(frame);
                        }
                    }
                    _ => {}
                }
            }
        }

        let uncommitted_tx_rolled_back = pending_tx_mutations.len();
        if uncommitted_tx_rolled_back > 0 {
            if strategy_used == RecoveryStrategy::ZeroLossForwardReplay {
                strategy_used = RecoveryStrategy::RollbackToLastCleanCommit;
            }
            for tx_id in pending_tx_mutations.keys() {
                issues.push(RecoveryIssue {
                    fault_kind: CrashFaultKind::MissingCommitMarker,
                    segment_id: None,
                    lsn: None,
                    description: format!("未提交事务 {} 已安全回滚，避免脏状态污染", tx_id),
                    repaired: true,
                });
            }
        }

        let next_epoch = max_epoch.advance()?;
        self.epoch = next_epoch;
        recovered_state.epoch = next_epoch;
        self.project = recovered_state;
        self.active_txs.clear();
        self.next_lsn = max_lsn.next()?;
        let zero_loss_verified = corrupted_frames_skipped == 0;
        let report = RecoveryReport {
            strategy_used,
            base_snapshot_id: base_manifest.map(|m| m.snapshot_id),
            recovered_lsn: max_lsn,
            recovered_epoch: next_epoch,
            replayed_records,
            committed_tx_applied,
            uncommitted_tx_rolled_back,
            torn_tail_bytes_truncated,
            corrupted_frames_skipped,
            zero_loss_verified,
            issues,
        };
        self.last_recovery = Some(report.clone());
        self.transition_state(JournalLifecycleState::Active)?;
        Ok(report)
    }

    pub fn telemetry(&self) -> WalTelemetrySnapshot {
        WalTelemetrySnapshot {
            lifecycle_state: self.state,
            current_epoch: self.epoch,
            current_lsn: self.current_lsn(),
            live_entities: self.project.live_entity_count(),
            tombstone_entities: self.project.tombstone_count(),
            segment_count: self.segments.len(),
            snapshot_count: self.snapshots.len(),
            open_transactions: self.active_txs.len(),
            pending_coalesced_updates: self.coalesce.pending_count(),
            raw_coalesced_inputs: self.coalesce.raw_writes(),
            coalesced_merges: self.coalesce.coalesced_writes(),
            bytes_saved_by_coalescing: self.coalesce.bytes_saved(),
            total_flushes: self.scheduler.total_flushes(),
            total_syncs: self.scheduler.total_syncs(),
            total_checkpoints: self.scheduler.total_checkpoints(),
            total_bytes_written: self.total_bytes_written,
        }
    }
}

#[cfg(test)]
mod tests;
