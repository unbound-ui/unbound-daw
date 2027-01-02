use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const WIRE_MAGIC: [u8; 4] = [b'U', b'D', b'A', b'W'];
const WIRE_COMMIT_SENTINEL: [u8; 2] = [0xA5, 0x5A];
const CHECKPOINT_MAGIC: [u8; 4] = [b'U', b'C', b'K', b'P'];
const WIRE_HEADER_BYTES: usize = 36;
const WIRE_TRAILER_BYTES: usize = 14;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01B3;
const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    Crc32Ieee,
    Fnv1a64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FrameChecksum {
    pub crc32: u32,
    pub fnv64: u64,
}

impl FrameChecksum {
    pub fn compute(payload: &[u8]) -> Self {
        Self {
            crc32: compute_crc32_ieee(payload),
            fnv64: compute_fnv1a_64(payload),
        }
    }

    pub fn verify(&self, payload: &[u8]) -> bool {
        self.crc32 == compute_crc32_ieee(payload) && self.fnv64 == compute_fnv1a_64(payload)
    }

    pub fn verify_with(&self, payload: &[u8], algorithm: ChecksumAlgorithm) -> bool {
        match algorithm {
            ChecksumAlgorithm::Crc32Ieee => self.crc32 == compute_crc32_ieee(payload),
            ChecksumAlgorithm::Fnv1a64 => self.fnv64 == compute_fnv1a_64(payload),
        }
    }
}

pub fn compute_crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (CRC32_IEEE_POLY & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV1A_OFFSET_BASIS, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME)
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveJournalError {
    InvalidPolicy(String),
    EmptyProjectId,
    NonMonotonicSequence(u64, u64),
    TimestampRegression(u64, u64),
    ChecksumMismatch(usize, u64),
    TruncatedFrame(usize, String),
    CorruptWireFormat(usize, String),
    CheckpointIntegrityFailed(u64, String),
    WriteBudgetExceeded(u64, String),
    OversizeFrameRejected(u32, u32),
    CompactionSkipped(String),
    RollbackUnavailable(String),
    ReplayDivergence(u64, u64),
}

impl fmt::Display for AutosaveJournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(m) => write!(f, "策略参数无效：{m}"),
            Self::EmptyProjectId => write!(f, "工程标识符不能为空"),
            Self::NonMonotonicSequence(a, b) => write!(f, "序列号未递增：{a} -> {b}"),
            Self::TimestampRegression(a, b) => write!(f, "时间戳回退：{a} -> {b}"),
            Self::ChecksumMismatch(o, s) => write!(f, "校验和不匹配：偏移 {o} 序列 {s}"),
            Self::TruncatedFrame(o, d) => write!(f, "尾部截断（偏移 {o}）：{d}"),
            Self::CorruptWireFormat(o, d) => write!(f, "日志格式损坏（偏移 {o}）：{d}"),
            Self::CheckpointIntegrityFailed(i, r) => write!(f, "检查点 #{i} 校验失败：{r}"),
            Self::WriteBudgetExceeded(m, r) => write!(f, "写入预算耗尽，{m}ms 后重试：{r}"),
            Self::OversizeFrameRejected(s, l) => write!(f, "单帧超限：{s}/{l} 字节"),
            Self::CompactionSkipped(r) => write!(f, "未执行压缩：{r}"),
            Self::RollbackUnavailable(d) => write!(f, "无法回溯：{d}"),
            Self::ReplayDivergence(a, b) => write!(f, "重放摘要不一致：{a:#X}/{b:#X}"),
        }
    }
}

impl Error for AutosaveJournalError {}

pub type JournalResult<T> = Result<T, AutosaveJournalError>;

use AutosaveJournalError as E;

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_tag_u64(out: &mut Vec<u8>, tag: u8, v: u64) {
    out.push(tag);
    put_u64(out, v);
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

struct WireReader<'a> {
    buf: &'a [u8],
    cur: usize,
    off: usize,
}

impl<'a> WireReader<'a> {
    fn new(buf: &'a [u8], cur: usize, off: usize) -> Self {
        Self { buf, cur, off }
    }

    fn take(&mut self, n: usize, label: &str) -> JournalResult<&'a [u8]> {
        let end = self.cur.saturating_add(n);
        let Some(s) = self.buf.get(self.cur..end) else {
            return Err(E::CorruptWireFormat(
                self.off,
                format!("读取{label}越界截断"),
            ));
        };
        self.cur = end;
        Ok(s)
    }

    fn u8(&mut self) -> JournalResult<u8> {
        Ok(self.take(1, "字节")?[0])
    }

    fn u32(&mut self) -> JournalResult<u32> {
        let s = self.take(4, "u32")?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn u64(&mut self) -> JournalResult<u64> {
        let (lo, hi) = (self.u32()?, self.u32()?);
        Ok(u64::from(lo) | (u64::from(hi) << 32))
    }

    fn str(&mut self) -> JournalResult<String> {
        let len = self.u32()? as usize;
        let s = self.take(len, "字符串")?;
        String::from_utf8(s.to_vec())
            .map_err(|_| E::CorruptWireFormat(self.off, "非法 UTF-8 序列".into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectEntityKey {
    Track(u64),
    Clip(u64),
    PluginParam(u64, u32),
    ProjectMeta(String),
}

impl ProjectEntityKey {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Track(id) => put_tag_u64(out, 1, *id),
            Self::Clip(id) => put_tag_u64(out, 2, *id),
            Self::PluginParam(tid, pid) => {
                put_tag_u64(out, 3, *tid);
                put_u32(out, *pid);
            }
            Self::ProjectMeta(name) => {
                out.push(4);
                put_str(out, name);
            }
        }
    }

    fn decode(r: &mut WireReader<'_>) -> JournalResult<Self> {
        match r.u8()? {
            1 => Ok(Self::Track(r.u64()?)),
            2 => Ok(Self::Clip(r.u64()?)),
            3 => Ok(Self::PluginParam(r.u64()?, r.u32()?)),
            4 => Ok(Self::ProjectMeta(r.str()?)),
            t => Err(E::CorruptWireFormat(r.off, format!("未知实体键标签 {t}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectEntityValue {
    ScalarMilli(i64),
    Text(String),
    Flag(bool),
    RangeTick(u64, u64),
}

impl ProjectEntityValue {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::ScalarMilli(v) => put_tag_u64(out, 1, *v as u64),
            Self::Text(s) => {
                out.push(2);
                put_str(out, s);
            }
            Self::Flag(b) => out.extend_from_slice(&[3, u8::from(*b)]),
            Self::RangeTick(a, b) => {
                put_tag_u64(out, 4, *a);
                put_u64(out, *b);
            }
        }
    }

    fn decode(r: &mut WireReader<'_>) -> JournalResult<Self> {
        match r.u8()? {
            1 => Ok(Self::ScalarMilli(r.u64()? as i64)),
            2 => Ok(Self::Text(r.str()?)),
            3 => match r.u8()? {
                0 => Ok(Self::Flag(false)),
                1 => Ok(Self::Flag(true)),
                raw => Err(E::CorruptWireFormat(r.off, format!("布尔字节非法 {raw}"))),
            },
            4 => Ok(Self::RangeTick(r.u64()?, r.u64()?)),
            t => Err(E::CorruptWireFormat(r.off, format!("未知实体值标签 {t}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectStateSnapshot {
    pub project_id: String,
    pub schema_version: u32,
    pub state_revision: u64,
    pub tempo_bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub entries: BTreeMap<ProjectEntityKey, ProjectEntityValue>,
}

impl ProjectStateSnapshot {
    pub fn new(project_id: String, schema_version: u32) -> JournalResult<Self> {
        if project_id.trim().is_empty() {
            return Err(E::EmptyProjectId);
        }
        Ok(Self {
            project_id,
            schema_version,
            state_revision: 0,
            tempo_bpm_milli: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            entries: BTreeMap::new(),
        })
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        put_str(&mut out, &self.project_id);
        put_u32(&mut out, self.schema_version);
        put_u64(&mut out, self.state_revision);
        put_u32(&mut out, self.tempo_bpm_milli);
        out.extend_from_slice(&[self.time_sig_num, self.time_sig_den]);
        put_u32(&mut out, self.entries.len() as u32);
        for (k, v) in &self.entries {
            k.encode(&mut out);
            v.encode(&mut out);
        }
        out
    }

    pub fn state_digest_fnv64(&self) -> u64 {
        compute_fnv1a_64(&self.canonical_bytes())
    }

    pub fn apply_operation(&mut self, op: &DeltaOperationKind, next_revision: u64) {
        match op {
            DeltaOperationKind::UpsertEntity(k, v) => {
                self.entries.insert(k.clone(), v.clone());
            }
            DeltaOperationKind::DeleteEntity(k) => {
                self.entries.remove(k);
            }
            DeltaOperationKind::BatchPatch(mutations) => {
                for (k, v) in mutations {
                    if let Some(val) = v {
                        self.entries.insert(k.clone(), val.clone());
                    } else {
                        self.entries.remove(k);
                    }
                }
            }
            DeltaOperationKind::TempoMapChange(bpm, num, den) => {
                self.tempo_bpm_milli = *bpm;
                self.time_sig_num = *num;
                self.time_sig_den = *den;
            }
        }
        self.state_revision = next_revision;
    }

    pub fn diff_keys_against(&self, other: &Self) -> BTreeSet<ProjectEntityKey> {
        self.entries
            .keys()
            .chain(other.entries.keys())
            .filter(|k| self.entries.get(*k) != other.entries.get(*k))
            .cloned()
            .collect()
    }

    fn decode_canonical(r: &mut WireReader<'_>) -> JournalResult<Self> {
        let mut s = Self {
            project_id: r.str()?,
            schema_version: r.u32()?,
            state_revision: r.u64()?,
            tempo_bpm_milli: r.u32()?,
            time_sig_num: r.u8()?,
            time_sig_den: r.u8()?,
            entries: BTreeMap::new(),
        };
        for _ in 0..(r.u32()? as usize) {
            s.entries
                .insert(ProjectEntityKey::decode(r)?, ProjectEntityValue::decode(r)?);
        }
        Ok(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineCheckpoint {
    pub checkpoint_id: u64,
    pub base_sequence: u64,
    pub created_at_ms: u64,
    pub compaction_epoch: u64,
    pub snapshot: ProjectStateSnapshot,
    pub checksum: FrameChecksum,
}

impl BaselineCheckpoint {
    pub fn seal(
        checkpoint_id: u64,
        base_sequence: u64,
        created_at_ms: u64,
        compaction_epoch: u64,
        snapshot: ProjectStateSnapshot,
    ) -> Self {
        let mut cp = Self {
            checkpoint_id,
            base_sequence,
            created_at_ms,
            compaction_epoch,
            snapshot,
            checksum: FrameChecksum { crc32: 0, fnv64: 0 },
        };
        cp.checksum = FrameChecksum::compute(&cp.signed_payload());
        cp
    }

    fn signed_payload(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&CHECKPOINT_MAGIC);
        for v in [
            self.checkpoint_id,
            self.base_sequence,
            self.created_at_ms,
            self.compaction_epoch,
        ] {
            put_u64(&mut out, v);
        }
        out.extend_from_slice(&self.snapshot.canonical_bytes());
        out
    }

    pub fn verify_integrity(&self) -> JournalResult<()> {
        if self.snapshot.project_id.trim().is_empty()
            || !self.checksum.verify(&self.signed_payload())
        {
            return Err(E::CheckpointIntegrityFailed(
                self.checkpoint_id,
                "工程标识无效或校验和不匹配".into(),
            ));
        }
        Ok(())
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        let payload = self.signed_payload();
        let mut out = Vec::with_capacity(payload.len() + 18);
        put_u32(&mut out, payload.len() as u32);
        out.extend_from_slice(&payload);
        put_u32(&mut out, self.checksum.crc32);
        put_u64(&mut out, self.checksum.fnv64);
        out.extend_from_slice(&WIRE_COMMIT_SENTINEL);
        out
    }

    pub fn decode_bytes(raw: &[u8]) -> JournalResult<Self> {
        let bad = |m: &str| E::CheckpointIntegrityFailed(0, m.into());
        if raw.len() < 18 {
            return Err(bad("检查点二进制流长度不足"));
        }
        let mut r = WireReader::new(raw, 0, 0);
        let len = r.u32()? as usize;
        if raw.len() < len.saturating_add(18) {
            return Err(bad("检查点二进制流尾部截断"));
        }
        let payload = r.take(len, "检查点载荷")?;
        let checksum = FrameChecksum {
            crc32: r.u32()?,
            fnv64: r.u64()?,
        };
        if [r.u8()?, r.u8()?] != WIRE_COMMIT_SENTINEL || !checksum.verify(payload) {
            return Err(bad("检查点尾标缺失或校验和不匹配"));
        }
        if payload.get(0..4) != Some(&CHECKPOINT_MAGIC) {
            return Err(bad("检查点魔数头不匹配"));
        }
        let mut pr = WireReader::new(payload, 4, 0);
        Ok(Self {
            checkpoint_id: pr.u64()?,
            base_sequence: pr.u64()?,
            created_at_ms: pr.u64()?,
            compaction_epoch: pr.u64()?,
            snapshot: ProjectStateSnapshot::decode_canonical(&mut pr)?,
            checksum,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaOperationKind {
    UpsertEntity(ProjectEntityKey, ProjectEntityValue),
    DeleteEntity(ProjectEntityKey),
    BatchPatch(BTreeMap<ProjectEntityKey, Option<ProjectEntityValue>>),
    TempoMapChange(u32, u8, u8),
}

impl DeltaOperationKind {
    pub fn touched_keys(&self) -> BTreeSet<ProjectEntityKey> {
        match self {
            Self::UpsertEntity(k, _) | Self::DeleteEntity(k) => BTreeSet::from([k.clone()]),
            Self::BatchPatch(m) => m.keys().cloned().collect(),
            Self::TempoMapChange(_, _, _) => BTreeSet::new(),
        }
    }

    pub fn mutation_slots(&self) -> usize {
        match self {
            Self::BatchPatch(m) => m.len().max(1),
            _ => 1,
        }
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32);
        match self {
            Self::UpsertEntity(k, v) => {
                out.push(1);
                k.encode(&mut out);
                v.encode(&mut out);
            }
            Self::DeleteEntity(k) => {
                out.push(2);
                k.encode(&mut out);
            }
            Self::BatchPatch(m) => {
                out.push(3);
                put_u32(&mut out, m.len() as u32);
                for (k, mv) in m {
                    k.encode(&mut out);
                    if let Some(v) = mv {
                        out.push(1);
                        v.encode(&mut out);
                    } else {
                        out.push(0);
                    }
                }
            }
            Self::TempoMapChange(bpm, num, den) => {
                out.push(4);
                put_u32(&mut out, *bpm);
                out.extend_from_slice(&[*num, *den]);
            }
        }
        out
    }

    fn decode(r: &mut WireReader<'_>) -> JournalResult<Self> {
        match r.u8()? {
            1 => Ok(Self::UpsertEntity(
                ProjectEntityKey::decode(r)?,
                ProjectEntityValue::decode(r)?,
            )),
            2 => Ok(Self::DeleteEntity(ProjectEntityKey::decode(r)?)),
            3 => {
                let mut m = BTreeMap::new();
                for _ in 0..(r.u32()? as usize) {
                    let k = ProjectEntityKey::decode(r)?;
                    let v = match r.u8()? {
                        0 => None,
                        1 => Some(ProjectEntityValue::decode(r)?),
                        raw => {
                            return Err(E::CorruptWireFormat(r.off, format!("补丁标记非法 {raw}")));
                        }
                    };
                    m.insert(k, v);
                }
                Ok(Self::BatchPatch(m))
            }
            4 => Ok(Self::TempoMapChange(r.u32()?, r.u8()?, r.u8()?)),
            t => Err(E::CorruptWireFormat(r.off, format!("未知操作标签 {t}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaFrame {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub session_epoch: u64,
    pub operation: DeltaOperationKind,
    pub payload_bytes: u32,
    pub checksum: FrameChecksum,
}

impl DeltaFrame {
    pub fn create(seq: u64, ts_ms: u64, epoch: u64, operation: DeltaOperationKind) -> Self {
        let op = operation.to_bytes();
        let checksum = FrameChecksum::compute(&Self::signed_slice(seq, ts_ms, epoch, &op));
        Self {
            sequence: seq,
            timestamp_ms: ts_ms,
            session_epoch: epoch,
            operation,
            payload_bytes: op.len() as u32,
            checksum,
        }
    }

    fn signed_slice(seq: u64, ts_ms: u64, epoch: u64, op: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(28 + op.len());
        for v in [seq, ts_ms, epoch] {
            put_u64(&mut out, v);
        }
        put_u32(&mut out, op.len() as u32);
        out.extend_from_slice(op);
        out
    }

    pub fn verify_checksum(&self) -> JournalResult<()> {
        let op = self.operation.to_bytes();
        let signed = Self::signed_slice(self.sequence, self.timestamp_ms, self.session_epoch, &op);
        if op.len() as u32 != self.payload_bytes || !self.checksum.verify(&signed) {
            return Err(E::ChecksumMismatch(0, self.sequence));
        }
        Ok(())
    }

    pub fn wire_byte_len(&self) -> u32 {
        (WIRE_HEADER_BYTES + WIRE_TRAILER_BYTES) as u32 + self.payload_bytes
    }

    pub fn encode_wire_record(&self) -> Vec<u8> {
        let op = self.operation.to_bytes();
        let total = (WIRE_HEADER_BYTES + op.len() + WIRE_TRAILER_BYTES) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&WIRE_MAGIC);
        put_u32(&mut out, total);
        out.extend_from_slice(&Self::signed_slice(
            self.sequence,
            self.timestamp_ms,
            self.session_epoch,
            &op,
        ));
        put_u32(&mut out, self.checksum.crc32);
        put_u64(&mut out, self.checksum.fnv64);
        out.extend_from_slice(&WIRE_COMMIT_SENTINEL);
        out
    }

    pub fn decode_wire_record(buf: &[u8], off: usize) -> JournalResult<(Self, usize)> {
        let bad = |m: String| E::CorruptWireFormat(off, m);
        let trunc = |m: String| E::TruncatedFrame(off, m);
        let rem = buf.len().saturating_sub(off);
        if rem < WIRE_HEADER_BYTES {
            return Err(trunc(format!("头部仅剩 {rem} 字节")));
        }
        if buf[off..off + 4] != WIRE_MAGIC {
            return Err(bad("帧魔数头不匹配".into()));
        }
        let mut r = WireReader::new(buf, off + 4, off);
        let total = r.u32()? as usize;
        if total < WIRE_HEADER_BYTES + WIRE_TRAILER_BYTES {
            return Err(bad(format!("帧总长 {total} 非法")));
        }
        if rem < total {
            return Err(trunc(format!("声明 {total} 字节，仅剩 {rem} 字节")));
        }
        let (seq, ts, epoch, plen) = (r.u64()?, r.u64()?, r.u64()?, r.u32()? as usize);
        if WIRE_HEADER_BYTES + plen + WIRE_TRAILER_BYTES != total {
            return Err(bad("帧总长与载荷长度不一致".into()));
        }
        let op_slice = r.take(plen, "载荷")?;
        let checksum = FrameChecksum {
            crc32: r.u32()?,
            fnv64: r.u64()?,
        };
        if [r.u8()?, r.u8()?] != WIRE_COMMIT_SENTINEL {
            return Err(trunc(format!("序列 {seq} 缺少提交尾标")));
        }
        if !checksum.verify(&Self::signed_slice(seq, ts, epoch, op_slice)) {
            return Err(E::ChecksumMismatch(off, seq));
        }
        let mut op_r = WireReader::new(op_slice, 0, off);
        let operation = DeltaOperationKind::decode(&mut op_r)?;
        if op_r.cur != op_slice.len() {
            return Err(bad("操作载荷存在尾字节".into()));
        }
        Ok((
            Self {
                sequence: seq,
                timestamp_ms: ts,
                session_epoch: epoch,
                operation,
                payload_bytes: plen as u32,
                checksum,
            },
            off + total,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskWriteBudgetPolicy {
    pub window_duration_ms: u64,
    pub max_bytes_per_window: u64,
    pub max_frames_per_window: u32,
    pub max_single_frame_bytes: u32,
    pub compaction_reserve_bytes: u64,
    pub min_flush_interval_ms: u64,
}

impl DiskWriteBudgetPolicy {
    pub fn standard_studio_default() -> Self {
        Self {
            window_duration_ms: 10_000,
            max_bytes_per_window: 2 * 1024 * 1024,
            max_frames_per_window: 512,
            max_single_frame_bytes: 256 * 1024,
            compaction_reserve_bytes: 512 * 1024,
            min_flush_interval_ms: 0,
        }
    }

    pub fn validate(&self) -> JournalResult<()> {
        if self.window_duration_ms == 0
            || self.max_bytes_per_window == 0
            || self.max_frames_per_window == 0
        {
            return Err(E::InvalidPolicy("限流窗口参数必须大于 0".into()));
        }
        if self.max_single_frame_bytes < (WIRE_HEADER_BYTES + WIRE_TRAILER_BYTES) as u32 {
            return Err(E::InvalidPolicy("单帧上限小于协议开销".into()));
        }
        if self.compaction_reserve_bytes >= self.max_bytes_per_window {
            return Err(E::InvalidPolicy("压缩预留必须小于窗口上限".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskWriteBudgetLedger {
    policy: DiskWriteBudgetPolicy,
    charges: Vec<(u64, u64, bool)>,
    last_write_ms: Option<u64>,
    total_bytes_written: u64,
    total_frames_written: u64,
    throttled_count: u64,
}

impl DiskWriteBudgetLedger {
    pub fn new(policy: DiskWriteBudgetPolicy) -> JournalResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            charges: Vec::new(),
            last_write_ms: None,
            total_bytes_written: 0,
            total_frames_written: 0,
            throttled_count: 0,
        })
    }

    fn window_stats(&self, now_ms: u64) -> (u64, u32, u64) {
        let win = self.policy.window_duration_ms;
        let cutoff = now_ms.saturating_sub(win);
        let (mut b, mut f, mut min_ts) = (0_u64, 0_u32, u64::MAX);
        for e in self.charges.iter().filter(|e| e.0 > cutoff) {
            b = b.saturating_add(e.1);
            f = f.saturating_add(1);
            min_ts = min_ts.min(e.0);
        }
        let wait = if min_ts == u64::MAX {
            1
        } else {
            min_ts.saturating_add(win).saturating_sub(now_ms).max(1)
        };
        (b, f, wait)
    }

    pub fn charge(
        &mut self,
        now_ms: u64,
        bytes: u64,
        is_compaction: bool,
    ) -> JournalResult<(u64, u32)> {
        let p = self.policy.clone();
        self.charges
            .retain(|e| e.0 > now_ms.saturating_sub(p.window_duration_ms));
        if !is_compaction && bytes > u64::from(p.max_single_frame_bytes) {
            self.throttled_count += 1;
            return Err(E::OversizeFrameRejected(
                bytes.min(u64::from(u32::MAX)) as u32,
                p.max_single_frame_bytes,
            ));
        }
        if !is_compaction && p.min_flush_interval_ms > 0 {
            if let Some(el) = self
                .last_write_ms
                .map(|prev| now_ms.saturating_sub(prev))
                .filter(|&el| el < p.min_flush_interval_ms)
            {
                self.throttled_count += 1;
                return Err(E::WriteBudgetExceeded(
                    p.min_flush_interval_ms - el,
                    "触发最小刷盘间隔保护".into(),
                ));
            }
        }
        let (ub, uf, wait) = self.window_stats(now_ms);
        let ceil = if is_compaction {
            p.max_bytes_per_window
        } else {
            p.max_bytes_per_window
                .saturating_sub(p.compaction_reserve_bytes)
        };
        if ub.saturating_add(bytes) > ceil {
            self.throttled_count += 1;
            return Err(E::WriteBudgetExceeded(
                wait,
                format!("窗口字节触顶（{ub}+{bytes}>{ceil}）"),
            ));
        }
        if !is_compaction && uf.saturating_add(1) > p.max_frames_per_window {
            self.throttled_count += 1;
            return Err(E::WriteBudgetExceeded(
                wait,
                format!("窗口帧数触顶（{uf}/{}）", p.max_frames_per_window),
            ));
        }
        self.charges.push((now_ms, bytes, is_compaction));
        if !is_compaction {
            self.last_write_ms = Some(now_ms);
        }
        self.total_bytes_written = self.total_bytes_written.saturating_add(bytes);
        self.total_frames_written = self.total_frames_written.saturating_add(1);
        Ok((
            ceil.saturating_sub(ub.saturating_add(bytes)),
            p.max_frames_per_window.saturating_sub(uf.saturating_add(1)),
        ))
    }

    pub fn utilization_permille(&self, now_ms: u64) -> u32 {
        let (used, _, _) = self.window_stats(now_ms);
        ((used.saturating_mul(1000)) / self.policy.max_bytes_per_window.max(1)).min(1000) as u32
    }

    pub fn total_bytes_written(&self) -> u64 {
        self.total_bytes_written
    }

    pub fn total_frames_written(&self) -> u64 {
        self.total_frames_written
    }

    pub fn throttled_count(&self) -> u64 {
        self.throttled_count
    }

    pub fn compaction_charge_count(&self) -> usize {
        self.charges.iter().filter(|e| e.2).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionPolicy {
    pub max_delta_frames_before_compact: usize,
    pub max_journal_bytes_before_compact: u64,
    pub max_elapsed_ms_before_compact: u64,
    pub min_redundant_ratio_permille: u32,
    pub retained_checkpoint_history: usize,
}

impl CompactionPolicy {
    pub fn standard_studio_default() -> Self {
        Self {
            max_delta_frames_before_compact: 128,
            max_journal_bytes_before_compact: 512 * 1024,
            max_elapsed_ms_before_compact: 120_000,
            min_redundant_ratio_permille: 400,
            retained_checkpoint_history: 6,
        }
    }

    pub fn validate(&self) -> JournalResult<()> {
        if self.max_delta_frames_before_compact == 0
            || self.max_journal_bytes_before_compact == 0
            || self.max_elapsed_ms_before_compact == 0
        {
            return Err(E::InvalidPolicy(
                "压缩帧数、日志体积与周期阈值必须大于 0".into(),
            ));
        }
        if self.min_redundant_ratio_permille > 1000 {
            return Err(E::InvalidPolicy(
                "冗余率阈值必须在 0 至 1000 千分比内".into(),
            ));
        }
        if self.retained_checkpoint_history == 0 {
            return Err(E::InvalidPolicy("至少需要保留 1 个历史基线检查点".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactionTriggerReason {
    NotNeeded,
    FrameCountExceeded(usize, usize),
    ByteSizeExceeded(u64, u64),
    ElapsedTimeExceeded(u64, u64),
    RedundancyRatioExceeded(u32, u32),
    ManualForced,
}

impl CompactionTriggerReason {
    pub fn should_compact(&self) -> bool {
        !matches!(self, Self::NotNeeded)
    }

    pub fn describe_zh(&self) -> String {
        match self {
            Self::NotNeeded => String::from("增量日志健康，无需压缩"),
            Self::FrameCountExceeded(c, t) => format!("增量帧数达阈值（{c}/{t} 帧）"),
            Self::ByteSizeExceeded(c, t) => format!("增量日志体积达阈值（{c}/{t} 字节）"),
            Self::ElapsedTimeExceeded(e, t) => format!("距上次压缩超时（{e}/{t} 毫秒）"),
            Self::RedundancyRatioExceeded(r, t) => format!("同键覆盖冗余率超标（{r}‰/{t}‰）"),
            Self::ManualForced => String::from("人工强制压缩请求"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionOutcome {
    pub new_checkpoint_id: u64,
    pub compaction_epoch: u64,
    pub compacted_frame_count: usize,
    pub reclaimed_journal_bytes: u64,
    pub new_checkpoint_bytes: u64,
    pub pruned_history_checkpoints: usize,
    pub trigger_reason: CompactionTriggerReason,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TornWriteDisposition {
    CleanStream,
    TruncatedTailDiscarded(usize, usize, u64),
    CorruptMidFrameQuarantined(usize, Option<u64>, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryAuditSummary {
    pub project_id: String,
    pub baseline_checkpoint_id: u64,
    pub baseline_sequence: u64,
    pub replayed_frame_count: usize,
    pub skipped_duplicate_frames: usize,
    pub final_sequence: u64,
    pub final_state_digest_fnv64: u64,
    pub torn_write_disposition: TornWriteDisposition,
    pub warnings: Vec<String>,
    pub diagnostic_summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionRollbackTarget {
    CheckpointId(u64),
    SequenceNumber(u64),
    TimestampAtOrBeforeMs(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppendReceipt {
    pub sequence: u64,
    pub frame_wire_bytes: u32,
    pub remaining_window_bytes: u64,
    pub remaining_window_frames: u32,
    pub recommended_compaction: CompactionTriggerReason,
}

#[derive(Debug, Clone)]
pub struct AutosaveDeltaJournalEngine {
    compaction_policy: CompactionPolicy,
    budget_ledger: DiskWriteBudgetLedger,
    active_checkpoint: BaselineCheckpoint,
    checkpoint_history: BTreeMap<u64, BaselineCheckpoint>,
    archived_frames: BTreeMap<u64, DeltaFrame>,
    delta_frames: Vec<DeltaFrame>,
    raw_journal_log: Vec<u8>,
    live_state: ProjectStateSnapshot,
    next_sequence: u64,
    last_timestamp_ms: u64,
    last_compaction_ms: u64,
    session_epoch: u64,
    compaction_count: u64,
}

impl AutosaveDeltaJournalEngine {
    pub fn initialize(
        project_id: String,
        schema_version: u32,
        initial_entries: BTreeMap<ProjectEntityKey, ProjectEntityValue>,
        now_ms: u64,
        compaction_policy: CompactionPolicy,
        budget_policy: DiskWriteBudgetPolicy,
    ) -> JournalResult<Self> {
        compaction_policy.validate()?;
        let budget_ledger = DiskWriteBudgetLedger::new(budget_policy)?;
        let mut live_state = ProjectStateSnapshot::new(project_id, schema_version)?;
        live_state.entries = initial_entries;
        let active_checkpoint = BaselineCheckpoint::seal(1, 0, now_ms, 0, live_state.clone());
        let checkpoint_history = BTreeMap::from([(1, active_checkpoint.clone())]);
        Ok(Self {
            compaction_policy,
            budget_ledger,
            active_checkpoint,
            checkpoint_history,
            archived_frames: BTreeMap::new(),
            delta_frames: Vec::new(),
            raw_journal_log: Vec::new(),
            live_state,
            next_sequence: 1,
            last_timestamp_ms: now_ms,
            last_compaction_ms: now_ms,
            session_epoch: 1,
            compaction_count: 0,
        })
    }

    pub fn active_checkpoint(&self) -> &BaselineCheckpoint {
        &self.active_checkpoint
    }

    pub fn checkpoint_history(&self) -> &BTreeMap<u64, BaselineCheckpoint> {
        &self.checkpoint_history
    }

    pub fn live_snapshot(&self) -> &ProjectStateSnapshot {
        &self.live_state
    }

    pub fn budget_ledger(&self) -> &DiskWriteBudgetLedger {
        &self.budget_ledger
    }

    pub fn pending_delta_frames(&self) -> &[DeltaFrame] {
        &self.delta_frames
    }

    pub fn export_raw_journal_bytes(&self) -> &[u8] {
        &self.raw_journal_log
    }

    pub fn compaction_count(&self) -> u64 {
        self.compaction_count
    }

    pub fn advance_session_epoch(&mut self) -> u64 {
        self.session_epoch = self.session_epoch.saturating_add(1);
        self.session_epoch
    }

    pub fn redundancy_ratio_permille(&self) -> u32 {
        let mut total = 0_usize;
        let mut keys = BTreeSet::new();
        for f in &self.delta_frames {
            total = total.saturating_add(f.operation.mutation_slots());
            keys.extend(f.operation.touched_keys());
        }
        let unique = keys.len().max(1);
        if total <= 1 || total <= unique {
            0
        } else {
            (((total - unique) * 1000) / total).min(1000) as u32
        }
    }

    pub fn evaluate_compaction_need(&self, now_ms: u64) -> CompactionTriggerReason {
        let p = &self.compaction_policy;
        let n = self.delta_frames.len();
        let bytes = self.raw_journal_log.len() as u64;
        let elapsed = now_ms.saturating_sub(self.last_compaction_ms);
        let ratio = self.redundancy_ratio_permille();
        if n >= p.max_delta_frames_before_compact {
            CompactionTriggerReason::FrameCountExceeded(n, p.max_delta_frames_before_compact)
        } else if bytes >= p.max_journal_bytes_before_compact {
            CompactionTriggerReason::ByteSizeExceeded(bytes, p.max_journal_bytes_before_compact)
        } else if n > 0 && elapsed >= p.max_elapsed_ms_before_compact {
            CompactionTriggerReason::ElapsedTimeExceeded(elapsed, p.max_elapsed_ms_before_compact)
        } else if n >= 2 && ratio >= p.min_redundant_ratio_permille {
            CompactionTriggerReason::RedundancyRatioExceeded(ratio, p.min_redundant_ratio_permille)
        } else {
            CompactionTriggerReason::NotNeeded
        }
    }

    pub fn append_operation(
        &mut self,
        operation: DeltaOperationKind,
        now_ms: u64,
    ) -> JournalResult<AppendReceipt> {
        if now_ms < self.last_timestamp_ms {
            return Err(E::TimestampRegression(self.last_timestamp_ms, now_ms));
        }
        let seq = self.next_sequence;
        let frame = DeltaFrame::create(seq, now_ms, self.session_epoch, operation);
        frame.verify_checksum()?;
        let wire = frame.encode_wire_record();
        let frame_wire_bytes = wire.len() as u32;
        let (remaining_window_bytes, remaining_window_frames) =
            self.budget_ledger
                .charge(now_ms, u64::from(frame_wire_bytes), false)?;
        self.live_state.apply_operation(&frame.operation, seq);
        self.raw_journal_log.extend_from_slice(&wire);
        self.archived_frames.insert(seq, frame.clone());
        self.delta_frames.push(frame);
        self.next_sequence = seq.saturating_add(1);
        self.last_timestamp_ms = now_ms;
        Ok(AppendReceipt {
            sequence: seq,
            frame_wire_bytes,
            remaining_window_bytes,
            remaining_window_frames,
            recommended_compaction: self.evaluate_compaction_need(now_ms),
        })
    }

    pub fn run_compaction(&mut self, now_ms: u64, force: bool) -> JournalResult<CompactionOutcome> {
        let trigger = if force {
            CompactionTriggerReason::ManualForced
        } else {
            self.evaluate_compaction_need(now_ms)
        };
        if !trigger.should_compact() {
            return Err(E::CompactionSkipped(trigger.describe_zh()));
        }
        if self.delta_frames.is_empty() {
            return Err(E::CompactionSkipped("当前没有待合并的增量日志帧".into()));
        }
        let cid = self.active_checkpoint.checkpoint_id + 1;
        let epoch = self.active_checkpoint.compaction_epoch + 1;
        let cp = BaselineCheckpoint::seal(
            cid,
            self.next_sequence.saturating_sub(1),
            now_ms,
            epoch,
            self.live_state.clone(),
        );
        cp.verify_integrity()?;
        let cp_bytes = cp.encode_bytes().len() as u64;
        self.budget_ledger.charge(now_ms, cp_bytes, true)?;
        let (count, reclaimed) = (self.delta_frames.len(), self.raw_journal_log.len() as u64);
        self.active_checkpoint = cp.clone();
        self.checkpoint_history.insert(cid, cp);
        self.delta_frames.clear();
        self.raw_journal_log.clear();
        self.last_compaction_ms = now_ms;
        self.compaction_count += 1;
        let mut pruned = 0_usize;
        while self.checkpoint_history.len() > self.compaction_policy.retained_checkpoint_history {
            if self.checkpoint_history.pop_first().is_none() {
                break;
            }
            pruned += 1;
        }
        let summary_zh = format!(
            "压缩完成：检查点 #{cid}（代次 {epoch}），合并 {count} 帧，回收 {reclaimed} 字节，原因：{}",
            trigger.describe_zh()
        );
        Ok(CompactionOutcome {
            new_checkpoint_id: cid,
            compaction_epoch: epoch,
            compacted_frame_count: count,
            reclaimed_journal_bytes: reclaimed,
            new_checkpoint_bytes: cp_bytes,
            pruned_history_checkpoints: pruned,
            trigger_reason: trigger,
            summary_zh,
        })
    }

    pub fn replay_from_raw_stream(
        cp: &BaselineCheckpoint,
        raw: &[u8],
    ) -> JournalResult<(ProjectStateSnapshot, RecoveryAuditSummary)> {
        cp.verify_integrity()?;
        let mut state = cp.snapshot.clone();
        let (mut off, mut last_seq, mut replayed, mut skipped) =
            (0_usize, cp.base_sequence, 0_usize, 0_usize);
        let (mut warnings, mut disp) = (Vec::new(), TornWriteDisposition::CleanStream);
        while off < raw.len() {
            match DeltaFrame::decode_wire_record(raw, off) {
                Ok((frame, next_off)) => {
                    if frame.sequence <= cp.base_sequence {
                        skipped += 1;
                    } else if frame.sequence <= last_seq {
                        return Err(E::NonMonotonicSequence(last_seq, frame.sequence));
                    } else {
                        state.apply_operation(&frame.operation, frame.sequence);
                        last_seq = frame.sequence;
                        replayed += 1;
                    }
                    off = next_off;
                }
                Err(E::TruncatedFrame(_, _)) => {
                    let drop_n = raw.len().saturating_sub(off);
                    warnings.push(format!(
                        "尾部截断，安全丢弃 {drop_n} 字节，保留至序列 {last_seq}"
                    ));
                    disp = TornWriteDisposition::TruncatedTailDiscarded(off, drop_n, last_seq);
                    break;
                }
                Err(err) => {
                    let (co, seq, msg) = match err {
                        E::ChecksumMismatch(eo, s) => (
                            eo,
                            Some(s),
                            format!("偏移 {eo} 序列 {s} 校验和不匹配，已隔离"),
                        ),
                        other => (off, None, format!("偏移 {off} 日志帧损坏：{other}")),
                    };
                    warnings.push(msg.clone());
                    disp = TornWriteDisposition::CorruptMidFrameQuarantined(co, seq, msg);
                    break;
                }
            }
        }
        let d = state.state_digest_fnv64();
        let diag = format!(
            "工程「{}」恢复完成：检查点 #{}（序列 {}），重放 {replayed} 帧，跳过 {skipped} 帧，最终序列 {last_seq}，摘要 {d:#018X}",
            state.project_id, cp.checkpoint_id, cp.base_sequence
        );
        Ok((
            state,
            Self::build_audit(cp, (replayed, skipped, last_seq, d), disp, warnings, diag),
        ))
    }

    pub fn verify_crash_replay_equivalence(&self) -> JournalResult<RecoveryAuditSummary> {
        let (replayed, audit) =
            Self::replay_from_raw_stream(&self.active_checkpoint, &self.raw_journal_log)?;
        let (ld, rd) = (
            self.live_state.state_digest_fnv64(),
            replayed.state_digest_fnv64(),
        );
        if ld != rd || replayed != self.live_state {
            return Err(E::ReplayDivergence(ld, rd));
        }
        Ok(audit)
    }

    pub fn rollback_to(
        &self,
        target: VersionRollbackTarget,
    ) -> JournalResult<(ProjectStateSnapshot, RecoveryAuditSummary)> {
        let (cp, max_seq, max_ts) = match target {
            VersionRollbackTarget::CheckpointId(id) => {
                let c = self
                    .checkpoint_history
                    .get(&id)
                    .ok_or_else(|| E::RollbackUnavailable(format!("未找到历史检查点 #{id}")))?;
                (c, c.base_sequence, u64::MAX)
            }
            VersionRollbackTarget::SequenceNumber(seq) => {
                let latest = self.next_sequence.saturating_sub(1);
                if seq > latest {
                    return Err(E::RollbackUnavailable(format!(
                        "目标序列 {seq} 超出最大序列 {latest}"
                    )));
                }
                let c = self
                    .checkpoint_history
                    .values()
                    .filter(|c| c.base_sequence <= seq)
                    .max_by_key(|c| c.base_sequence)
                    .ok_or_else(|| E::RollbackUnavailable("历史基线检查点已被裁剪".into()))?;
                (c, seq, u64::MAX)
            }
            VersionRollbackTarget::TimestampAtOrBeforeMs(ts) => {
                let c = self
                    .checkpoint_history
                    .values()
                    .filter(|c| c.created_at_ms <= ts)
                    .max_by_key(|c| c.base_sequence)
                    .ok_or_else(|| E::RollbackUnavailable("历史基线检查点已被裁剪".into()))?;
                (c, u64::MAX, ts)
            }
        };
        cp.verify_integrity()?;
        let mut state = cp.snapshot.clone();
        let (mut replayed, mut last_seq) = (0_usize, cp.base_sequence);
        for (&seq, frame) in self.archived_frames.range((cp.base_sequence + 1)..) {
            if seq > max_seq || frame.timestamp_ms > max_ts {
                break;
            }
            frame.verify_checksum()?;
            if seq != last_seq + 1 {
                return Err(E::RollbackUnavailable(format!(
                    "历史日志序列空洞：需 {}，遇 {seq}",
                    last_seq + 1
                )));
            }
            state.apply_operation(&frame.operation, seq);
            last_seq = seq;
            replayed += 1;
        }
        let d = state.state_digest_fnv64();
        let diag = format!(
            "版本回溯完成：检查点 #{}（序列 {}）重放 {replayed} 帧至序列 {last_seq}，摘要 {d:#018X}",
            cp.checkpoint_id, cp.base_sequence
        );
        Ok((
            state,
            Self::build_audit(
                cp,
                (replayed, 0, last_seq, d),
                TornWriteDisposition::CleanStream,
                Vec::new(),
                diag,
            ),
        ))
    }

    fn build_audit(
        cp: &BaselineCheckpoint,
        s: (usize, usize, u64, u64),
        disp: TornWriteDisposition,
        warnings: Vec<String>,
        diag: String,
    ) -> RecoveryAuditSummary {
        RecoveryAuditSummary {
            project_id: cp.snapshot.project_id.clone(),
            baseline_checkpoint_id: cp.checkpoint_id,
            baseline_sequence: cp.base_sequence,
            replayed_frame_count: s.0,
            skipped_duplicate_frames: s.1,
            final_sequence: s.2,
            final_state_digest_fnv64: s.3,
            torn_write_disposition: disp,
            warnings,
            diagnostic_summary: diag,
        }
    }
}

#[cfg(test)]
mod tests;
