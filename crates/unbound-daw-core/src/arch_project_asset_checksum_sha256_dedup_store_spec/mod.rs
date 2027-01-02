use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SNAPSHOT_MAGIC: &str = "UNDAW-SHA256-DEDUP";
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MAX_PATH_BYTES: usize = 512;
const MAX_SHARD_DEPTH: usize = 4;
const DEFAULT_GRACE_PERIOD_TICKS: u64 = 1000;
const DEFAULT_VERIFY_INTERVAL_TICKS: u64 = 5000;
const DEFAULT_MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const DEFAULT_MAX_SINGLE_ASSET_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DEFAULT_MAX_REFS_PER_BLOB: u64 = 100_000;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct AssetId(pub u64);

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "asset-{}", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ProjectId(pub u64);

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "proj-{}", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct StoreEpoch(pub u64);

impl fmt::Display for StoreEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "epoch-{}", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        let digits = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for &byte in &self.0 {
            out.push(digits[(byte >> 4) as usize] as char);
            out.push(digits[(byte & 0x0f) as usize] as char);
        }
        out
    }

    pub fn from_hex(hex: &str) -> Result<Self, DedupStoreError> {
        let trimmed = hex.trim();
        if trimmed.len() != 64 {
            return Err(DedupStoreError::InvalidHexDigest(format!(
                "摘要长度必须为 64 个十六进制字符，实际为 {}",
                trimmed.len()
            )));
        }
        let raw = trimmed.as_bytes();
        let mut bytes = [0u8; 32];
        for i in 0..32 {
            let hi = decode_hex_nibble(raw[i * 2])?;
            let lo = decode_hex_nibble(raw[i * 2 + 1])?;
            bytes[i] = (hi << 4) | lo;
        }
        Ok(Self(bytes))
    }

    pub fn prefix_hex(&self, len: usize) -> String {
        let full = self.to_hex();
        let clamped = len.min(full.len());
        full[..clamped].to_string()
    }

    pub fn shard_path(&self, depth: usize) -> String {
        let full = self.to_hex();
        let capped = depth.min(MAX_SHARD_DEPTH);
        if capped == 0 {
            return full;
        }
        let mut parts = Vec::with_capacity(capped + 1);
        for i in 0..capped {
            let start = i * 2;
            parts.push(&full[start..start + 2]);
        }
        parts.push(&full);
        parts.join("/")
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

fn decode_hex_nibble(b: u8) -> Result<u8, DedupStoreError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(DedupStoreError::InvalidHexDigest(format!(
            "摘要包含非法字符: {}",
            b as char
        ))),
    }
}

#[derive(Clone, Debug)]
pub struct Sha256Hasher {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            state: SHA256_INIT,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        let mut offset = 0usize;
        if self.buffer_len > 0 {
            let need = 64 - self.buffer_len;
            let take = need.min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            offset += take;
            if self.buffer_len == 64 {
                let block = self.buffer;
                sha256_compress(&mut self.state, &block);
                self.buffer_len = 0;
            }
        }
        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            sha256_compress(&mut self.state, &block);
            offset += 64;
        }
        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buffer_len = rem;
        }
    }

    pub fn finalize(mut self) -> Sha256Digest {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            for b in &mut self.buffer[self.buffer_len..64] {
                *b = 0;
            }
            let block = self.buffer;
            sha256_compress(&mut self.state, &block);
            self.buffer = [0u8; 64];
            self.buffer_len = 0;
        }
        for b in &mut self.buffer[self.buffer_len..56] {
            *b = 0;
        }
        let len_bytes = bit_len.to_be_bytes();
        self.buffer[56..64].copy_from_slice(&len_bytes);
        let final_block = self.buffer;
        sha256_compress(&mut self.state, &final_block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        Sha256Digest(out)
    }
}

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (i, word) in w.iter_mut().take(16).enumerate() {
        let j = i * 4;
        *word = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    let mut f = state[5];
    let mut g = state[6];
    let mut h = state[7];

    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub fn sha256_digest(data: &[u8]) -> Sha256Digest {
    let mut hasher = Sha256Hasher::new();
    hasher.update(data);
    hasher.finalize()
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256_digest(data).to_hex()
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DedupStoreError {
    InvalidConfig(String),
    InvalidHexDigest(String),
    InvalidPath(String),
    AssetNotFound(String),
    DigestNotFound(String),
    DuplicateAsset(String),
    ChecksumMismatch {
        expected: String,
        actual: String,
        label: String,
    },
    SizeMismatch {
        expected: u64,
        actual: u64,
        label: String,
    },
    CapacityExceeded {
        current: u64,
        incoming: u64,
        limit: u64,
    },
    SingleAssetTooLarge {
        size: u64,
        limit: u64,
    },
    RefLimitExceeded {
        digest: String,
        limit: u64,
    },
    AssetPinned(String),
    ActiveReferenceExists {
        digest: String,
        ref_count: u64,
    },
    SnapshotCorrupted(String),
    SchemaVersionMismatch {
        expected: u32,
        actual: u32,
    },
    ConflictDetected(String),
}

impl fmt::Display for DedupStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "存储索引配置无效: {msg}"),
            Self::InvalidHexDigest(msg) => write!(f, "SHA-256 摘要格式无效: {msg}"),
            Self::InvalidPath(msg) => write!(f, "素材路径不合法: {msg}"),
            Self::AssetNotFound(id) => write!(f, "未找到指定逻辑素材: {id}"),
            Self::DigestNotFound(d) => write!(f, "未找到指定内容摘要对象: {d}"),
            Self::DuplicateAsset(id) => write!(f, "逻辑素材重复注册: {id}"),
            Self::ChecksumMismatch {
                expected,
                actual,
                label,
            } => write!(
                f,
                "素材校验和不匹配（{label}）：期望 {expected}，实际 {actual}"
            ),
            Self::SizeMismatch {
                expected,
                actual,
                label,
            } => write!(
                f,
                "素材字节长度不匹配（{label}）：期望 {expected}，实际 {actual}"
            ),
            Self::CapacityExceeded {
                current,
                incoming,
                limit,
            } => write!(
                f,
                "去重存储容量超限：当前 {current} 字节，新增 {incoming} 字节，上限 {limit} 字节"
            ),
            Self::SingleAssetTooLarge { size, limit } => {
                write!(f, "单个素材体积超限：实际 {size} 字节，上限 {limit} 字节")
            }
            Self::RefLimitExceeded { digest, limit } => {
                write!(f, "内容对象 {digest} 引用计数达到上限 {limit}")
            }
            Self::AssetPinned(id) => write!(f, "对象已被置顶保护，禁止执行该操作: {id}"),
            Self::ActiveReferenceExists { digest, ref_count } => {
                write!(
                    f,
                    "内容对象 {digest} 仍存在 {ref_count} 个活跃引用，禁止物理回收"
                )
            }
            Self::SnapshotCorrupted(msg) => write!(f, "索引快照已损坏或格式无效: {msg}"),
            Self::SchemaVersionMismatch { expected, actual } => {
                write!(f, "索引快照版本不兼容：期望 v{expected}，实际 v{actual}")
            }
            Self::ConflictDetected(msg) => write!(f, "检测到索引状态冲突: {msg}"),
        }
    }
}

impl Error for DedupStoreError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AssetKind {
    AudioWav,
    AudioFlac,
    MidiSequence,
    PeakCache,
    FreezeStem,
    PluginPreset,
    ImpulseResponse,
    ProjectMetadata,
}

impl AssetKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::AudioWav => "audio_wav",
            Self::AudioFlac => "audio_flac",
            Self::MidiSequence => "midi_seq",
            Self::PeakCache => "peak_cache",
            Self::FreezeStem => "freeze_stem",
            Self::PluginPreset => "plugin_preset",
            Self::ImpulseResponse => "impulse_resp",
            Self::ProjectMetadata => "project_meta",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "audio_wav" => Some(Self::AudioWav),
            "audio_flac" => Some(Self::AudioFlac),
            "midi_seq" => Some(Self::MidiSequence),
            "peak_cache" => Some(Self::PeakCache),
            "freeze_stem" => Some(Self::FreezeStem),
            "plugin_preset" => Some(Self::PluginPreset),
            "impulse_resp" => Some(Self::ImpulseResponse),
            "project_meta" => Some(Self::ProjectMetadata),
            _ => None,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::AudioWav => "WAV 音频",
            Self::AudioFlac => "FLAC 音频",
            Self::MidiSequence => "MIDI 序列",
            Self::PeakCache => "峰值波形缓存",
            Self::FreezeStem => "冻结轨干声",
            Self::PluginPreset => "插件预设",
            Self::ImpulseResponse => "脉冲响应",
            Self::ProjectMetadata => "工程元数据",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StorageTier {
    HotLocal,
    WarmPool,
    ColdArchive,
    Quarantine,
}

impl StorageTier {
    pub fn code(&self) -> &'static str {
        match self {
            Self::HotLocal => "hot_local",
            Self::WarmPool => "warm_pool",
            Self::ColdArchive => "cold_archive",
            Self::Quarantine => "quarantine",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "hot_local" => Some(Self::HotLocal),
            "warm_pool" => Some(Self::WarmPool),
            "cold_archive" => Some(Self::ColdArchive),
            "quarantine" => Some(Self::Quarantine),
            _ => None,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::HotLocal => "本地热层",
            Self::WarmPool => "温备共享池",
            Self::ColdArchive => "冷归档层",
            Self::Quarantine => "隔离观察区",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EvictionPolicy {
    UnreferencedOldestFirst,
    LargestUnreferencedFirst,
    ColdTierFirst,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerificationMode {
    FullByteHash,
    SizeOnlyQuick,
    PeriodicScheduled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DedupStoreConfig {
    pub shard_depth: usize,
    pub max_total_bytes: u64,
    pub max_single_asset_bytes: u64,
    pub max_refs_per_blob: u64,
    pub grace_period_ticks: u64,
    pub verify_interval_ticks: u64,
    pub eviction_policy: EvictionPolicy,
    pub default_tier: StorageTier,
    pub case_sensitive_paths: bool,
}

impl Default for DedupStoreConfig {
    fn default() -> Self {
        Self {
            shard_depth: 2,
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            max_single_asset_bytes: DEFAULT_MAX_SINGLE_ASSET_BYTES,
            max_refs_per_blob: DEFAULT_MAX_REFS_PER_BLOB,
            grace_period_ticks: DEFAULT_GRACE_PERIOD_TICKS,
            verify_interval_ticks: DEFAULT_VERIFY_INTERVAL_TICKS,
            eviction_policy: EvictionPolicy::UnreferencedOldestFirst,
            default_tier: StorageTier::HotLocal,
            case_sensitive_paths: false,
        }
    }
}

impl DedupStoreConfig {
    pub fn validate(&self) -> Result<(), DedupStoreError> {
        if self.shard_depth > MAX_SHARD_DEPTH {
            return Err(DedupStoreError::InvalidConfig(format!(
                "分片层级不能超过 {MAX_SHARD_DEPTH}，实际为 {}",
                self.shard_depth
            )));
        }
        if self.max_total_bytes == 0 {
            return Err(DedupStoreError::InvalidConfig(
                "存储总容量上限必须大于 0".to_string(),
            ));
        }
        if self.max_single_asset_bytes == 0 || self.max_single_asset_bytes > self.max_total_bytes {
            return Err(DedupStoreError::InvalidConfig(
                "单素材体积上限必须大于 0 且不超过总容量上限".to_string(),
            ));
        }
        if self.max_refs_per_blob == 0 {
            return Err(DedupStoreError::InvalidConfig(
                "单个内容对象最大引用计数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

pub fn normalize_asset_path(raw: &str, case_sensitive: bool) -> Result<String, DedupStoreError> {
    let replaced = raw.replace('\\', "/");
    let trimmed = replaced.trim();
    if trimmed.is_empty() {
        return Err(DedupStoreError::InvalidPath("路径不能为空".to_string()));
    }
    if trimmed.len() > MAX_PATH_BYTES {
        return Err(DedupStoreError::InvalidPath(format!(
            "路径长度超过 {MAX_PATH_BYTES} 字节上限"
        )));
    }
    if trimmed.bytes().any(|b| b == 0 || b < 0x20 || b == 0x7f) {
        return Err(DedupStoreError::InvalidPath(
            "路径包含非法控制字符或空字节".to_string(),
        ));
    }
    if trimmed.starts_with('/') {
        return Err(DedupStoreError::InvalidPath(
            "不允许使用绝对路径".to_string(),
        ));
    }
    if trimmed.len() >= 2
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':'
    {
        return Err(DedupStoreError::InvalidPath(
            "不允许包含 Windows 盘符前缀".to_string(),
        ));
    }

    let mut segments = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(DedupStoreError::InvalidPath(
                "不允许包含上级目录穿越片段".to_string(),
            ));
        }
        if seg.ends_with('.') || seg.ends_with(' ') {
            return Err(DedupStoreError::InvalidPath(
                "路径片段不能以空格或句点结尾".to_string(),
            ));
        }
        if case_sensitive {
            segments.push(seg.to_string());
        } else {
            segments.push(seg.to_ascii_lowercase());
        }
    }
    if segments.is_empty() {
        return Err(DedupStoreError::InvalidPath("规范化后路径为空".to_string()));
    }
    Ok(segments.join("/"))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ContentBlobEntry {
    pub digest: Sha256Digest,
    pub byte_size: u64,
    pub kind: AssetKind,
    pub tier: StorageTier,
    pub shard_key: String,
    pub ref_count: u64,
    pub created_at_tick: u64,
    pub last_verified_tick: u64,
    pub last_accessed_tick: u64,
    pub verify_failures: u32,
    pub pinned: bool,
    pub corrupted: bool,
    pub orphaned_since_tick: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LogicalAssetRecord {
    pub asset_id: AssetId,
    pub project_id: ProjectId,
    pub normalized_path: String,
    pub original_path: String,
    pub digest: Sha256Digest,
    pub byte_size: u64,
    pub kind: AssetKind,
    pub registered_at_tick: u64,
    pub last_verified_tick: u64,
    pub pinned: bool,
    pub tags: BTreeSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IngestOutcome {
    StoredNew,
    DeduplicatedExisting,
    AlreadyRegisteredSameDigest,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IngestReceipt {
    pub asset_id: AssetId,
    pub digest: Sha256Digest,
    pub outcome: IngestOutcome,
    pub physical_bytes_added: u64,
    pub logical_bytes_saved: u64,
    pub shard_key: String,
    pub ref_count_after: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerificationStatus {
    Healthy,
    ChecksumMismatch,
    SizeMismatch,
    Missing,
    Skipped,
}

impl VerificationStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Healthy => "校验通过",
            Self::ChecksumMismatch => "校验和异常",
            Self::SizeMismatch => "字节长度异常",
            Self::Missing => "对象缺失",
            Self::Skipped => "本次跳过",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlobVerificationResult {
    pub digest: Sha256Digest,
    pub expected_size: u64,
    pub actual_size: Option<u64>,
    pub status: VerificationStatus,
    pub checked_at_tick: u64,
    pub detail: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BatchVerificationReport {
    pub checked_count: usize,
    pub healthy_count: usize,
    pub mismatch_count: usize,
    pub size_drift_count: usize,
    pub missing_count: usize,
    pub skipped_count: usize,
    pub results: Vec<BlobVerificationResult>,
}

impl BatchVerificationReport {
    pub fn all_healthy(&self) -> bool {
        self.mismatch_count == 0 && self.size_drift_count == 0 && self.missing_count == 0
    }

    pub fn render_summary_zh(&self) -> String {
        format!(
            "校验完成：共检查 {} 项，健康 {} 项，校验和异常 {} 项，长度异常 {} 项，缺失 {} 项，跳过 {} 项",
            self.checked_count,
            self.healthy_count,
            self.mismatch_count,
            self.size_drift_count,
            self.missing_count,
            self.skipped_count
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcCandidate {
    pub digest: Sha256Digest,
    pub byte_size: u64,
    pub tier: StorageTier,
    pub orphaned_since_tick: u64,
    pub last_accessed_tick: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcPlan {
    pub evaluated_at_tick: u64,
    pub candidates: Vec<GcCandidate>,
    pub total_reclaimable_bytes: u64,
    pub skipped_pinned: usize,
    pub skipped_grace_period: usize,
    pub skipped_referenced: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcExecutionReport {
    pub reclaimed_blobs: usize,
    pub reclaimed_bytes: u64,
    pub skipped_pinned: usize,
    pub skipped_grace_period: usize,
    pub skipped_referenced: usize,
    pub remaining_physical_bytes: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DedupSavingsStats {
    pub unique_blobs: usize,
    pub total_logical_assets: usize,
    pub physical_bytes: u64,
    pub logical_bytes: u64,
    pub saved_bytes: u64,
    pub dedup_ratio_bps: u32,
    pub space_saving_bps: u32,
    pub pinned_blobs: usize,
    pub orphan_blobs: usize,
    pub corrupted_blobs: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoreAuditReport {
    pub epoch: StoreEpoch,
    pub health_score_bps: u32,
    pub findings: Vec<AuditFinding>,
}

impl StoreAuditReport {
    pub fn is_clean(&self) -> bool {
        self.findings
            .iter()
            .all(|f| f.severity != AuditSeverity::Critical)
    }

    pub fn render_summary_zh(&self) -> String {
        let critical = self
            .findings
            .iter()
            .filter(|f| f.severity == AuditSeverity::Critical)
            .count();
        let warning = self
            .findings
            .iter()
            .filter(|f| f.severity == AuditSeverity::Warning)
            .count();
        format!(
            "索引审计（{}）：健康评分 {} bps，严重 {} 项，警告 {} 项，总记录 {} 项",
            self.epoch,
            self.health_score_bps,
            critical,
            warning,
            self.findings.len()
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoreSnapshot {
    pub schema_version: u32,
    pub epoch: StoreEpoch,
    pub config: DedupStoreConfig,
    pub blobs: Vec<ContentBlobEntry>,
    pub assets: Vec<LogicalAssetRecord>,
    pub checksum: Sha256Digest,
}

#[derive(Clone, Debug)]
pub struct AssetDedupStoreIndex {
    config: DedupStoreConfig,
    epoch: StoreEpoch,
    blobs: BTreeMap<Sha256Digest, ContentBlobEntry>,
    assets: BTreeMap<AssetId, LogicalAssetRecord>,
    project_path_index: BTreeMap<(ProjectId, String), AssetId>,
    digest_to_assets: BTreeMap<Sha256Digest, BTreeSet<AssetId>>,
    project_to_assets: BTreeMap<ProjectId, BTreeSet<AssetId>>,
    physical_bytes: u64,
    logical_bytes: u64,
}

impl AssetDedupStoreIndex {
    pub fn new(config: DedupStoreConfig) -> Result<Self, DedupStoreError> {
        config.validate()?;
        Ok(Self {
            config,
            epoch: StoreEpoch(0),
            blobs: BTreeMap::new(),
            assets: BTreeMap::new(),
            project_path_index: BTreeMap::new(),
            digest_to_assets: BTreeMap::new(),
            project_to_assets: BTreeMap::new(),
            physical_bytes: 0,
            logical_bytes: 0,
        })
    }

    pub fn config(&self) -> &DedupStoreConfig {
        &self.config
    }

    pub fn epoch(&self) -> StoreEpoch {
        self.epoch
    }

    pub fn ingest_bytes(
        &mut self,
        asset_id: AssetId,
        project_id: ProjectId,
        raw_path: &str,
        kind: AssetKind,
        data: &[u8],
        tags: BTreeSet<String>,
        now_tick: u64,
    ) -> Result<IngestReceipt, DedupStoreError> {
        let digest = sha256_digest(data);
        let byte_size = data.len() as u64;
        self.ingest_prehashed(
            asset_id, project_id, raw_path, kind, digest, byte_size, tags, now_tick,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ingest_prehashed(
        &mut self,
        asset_id: AssetId,
        project_id: ProjectId,
        raw_path: &str,
        kind: AssetKind,
        digest: Sha256Digest,
        byte_size: u64,
        tags: BTreeSet<String>,
        now_tick: u64,
    ) -> Result<IngestReceipt, DedupStoreError> {
        if byte_size > self.config.max_single_asset_bytes {
            return Err(DedupStoreError::SingleAssetTooLarge {
                size: byte_size,
                limit: self.config.max_single_asset_bytes,
            });
        }
        let normalized_path = normalize_asset_path(raw_path, self.config.case_sensitive_paths)?;
        if let Some(existing) = self.assets.get(&asset_id) {
            if existing.digest == digest && existing.project_id == project_id {
                let ref_count_after = self.blobs.get(&digest).map(|b| b.ref_count).unwrap_or(0);
                let shard_key = digest.shard_path(self.config.shard_depth);
                return Ok(IngestReceipt {
                    asset_id,
                    digest,
                    outcome: IngestOutcome::AlreadyRegisteredSameDigest,
                    physical_bytes_added: 0,
                    logical_bytes_saved: 0,
                    shard_key,
                    ref_count_after,
                });
            }
            return Err(DedupStoreError::DuplicateAsset(asset_id.to_string()));
        }
        let path_key = (project_id, normalized_path.clone());
        if let Some(owner_id) = self.project_path_index.get(&path_key) {
            return Err(DedupStoreError::ConflictDetected(format!(
                "工程 {project_id} 下路径 {normalized_path} 已被 {owner_id} 占用"
            )));
        }

        let shard_key = digest.shard_path(self.config.shard_depth);
        let (outcome, physical_bytes_added, logical_bytes_saved, ref_count_after) =
            if let Some(blob) = self.blobs.get_mut(&digest) {
                if blob.byte_size != byte_size {
                    return Err(DedupStoreError::SizeMismatch {
                        expected: blob.byte_size,
                        actual: byte_size,
                        label: digest.prefix_hex(12),
                    });
                }
                if blob.ref_count >= self.config.max_refs_per_blob {
                    return Err(DedupStoreError::RefLimitExceeded {
                        digest: digest.prefix_hex(12),
                        limit: self.config.max_refs_per_blob,
                    });
                }
                blob.ref_count = blob.ref_count.saturating_add(1);
                blob.last_accessed_tick = now_tick;
                blob.orphaned_since_tick = None;
                (
                    IngestOutcome::DeduplicatedExisting,
                    0,
                    byte_size,
                    blob.ref_count,
                )
            } else {
                let next_total = self.physical_bytes.checked_add(byte_size).ok_or(
                    DedupStoreError::CapacityExceeded {
                        current: self.physical_bytes,
                        incoming: byte_size,
                        limit: self.config.max_total_bytes,
                    },
                )?;
                if next_total > self.config.max_total_bytes {
                    return Err(DedupStoreError::CapacityExceeded {
                        current: self.physical_bytes,
                        incoming: byte_size,
                        limit: self.config.max_total_bytes,
                    });
                }
                let entry = ContentBlobEntry {
                    digest,
                    byte_size,
                    kind,
                    tier: self.config.default_tier,
                    shard_key: shard_key.clone(),
                    ref_count: 1,
                    created_at_tick: now_tick,
                    last_verified_tick: now_tick,
                    last_accessed_tick: now_tick,
                    verify_failures: 0,
                    pinned: false,
                    corrupted: false,
                    orphaned_since_tick: None,
                };
                self.blobs.insert(digest, entry);
                self.physical_bytes = next_total;
                (IngestOutcome::StoredNew, byte_size, 0, 1)
            };

        let record = LogicalAssetRecord {
            asset_id,
            project_id,
            normalized_path: normalized_path.clone(),
            original_path: raw_path.to_string(),
            digest,
            byte_size,
            kind,
            registered_at_tick: now_tick,
            last_verified_tick: now_tick,
            pinned: false,
            tags,
        };
        self.assets.insert(asset_id, record);
        self.project_path_index.insert(path_key, asset_id);
        self.digest_to_assets
            .entry(digest)
            .or_default()
            .insert(asset_id);
        self.project_to_assets
            .entry(project_id)
            .or_default()
            .insert(asset_id);
        self.logical_bytes = self.logical_bytes.saturating_add(byte_size);
        self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));

        Ok(IngestReceipt {
            asset_id,
            digest,
            outcome,
            physical_bytes_added,
            logical_bytes_saved,
            shard_key,
            ref_count_after,
        })
    }

    pub fn lookup_asset(&self, asset_id: AssetId) -> Option<&LogicalAssetRecord> {
        self.assets.get(&asset_id)
    }

    pub fn lookup_blob(&self, digest: Sha256Digest) -> Option<&ContentBlobEntry> {
        self.blobs.get(&digest)
    }

    pub fn assets_for_digest(&self, digest: Sha256Digest) -> Vec<AssetId> {
        self.digest_to_assets
            .get(&digest)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn assets_for_project(&self, project_id: ProjectId) -> Vec<AssetId> {
        self.project_to_assets
            .get(&project_id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn set_asset_pinned(
        &mut self,
        asset_id: AssetId,
        pinned: bool,
    ) -> Result<(), DedupStoreError> {
        let record = self
            .assets
            .get_mut(&asset_id)
            .ok_or_else(|| DedupStoreError::AssetNotFound(asset_id.to_string()))?;
        record.pinned = pinned;
        self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        Ok(())
    }

    pub fn set_blob_pinned(
        &mut self,
        digest: Sha256Digest,
        pinned: bool,
    ) -> Result<(), DedupStoreError> {
        let blob = self
            .blobs
            .get_mut(&digest)
            .ok_or_else(|| DedupStoreError::DigestNotFound(digest.prefix_hex(12)))?;
        blob.pinned = pinned;
        self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        Ok(())
    }

    pub fn set_blob_tier(
        &mut self,
        digest: Sha256Digest,
        tier: StorageTier,
        now_tick: u64,
    ) -> Result<(), DedupStoreError> {
        let blob = self
            .blobs
            .get_mut(&digest)
            .ok_or_else(|| DedupStoreError::DigestNotFound(digest.prefix_hex(12)))?;
        blob.tier = tier;
        blob.last_accessed_tick = now_tick;
        self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        Ok(())
    }

    pub fn remove_asset(
        &mut self,
        asset_id: AssetId,
        now_tick: u64,
    ) -> Result<LogicalAssetRecord, DedupStoreError> {
        let is_pinned = self
            .assets
            .get(&asset_id)
            .ok_or_else(|| DedupStoreError::AssetNotFound(asset_id.to_string()))?
            .pinned;
        if is_pinned {
            return Err(DedupStoreError::AssetPinned(asset_id.to_string()));
        }
        let record = self
            .assets
            .remove(&asset_id)
            .ok_or_else(|| DedupStoreError::AssetNotFound(asset_id.to_string()))?;
        self.project_path_index
            .remove(&(record.project_id, record.normalized_path.clone()));
        if let Some(set) = self.digest_to_assets.get_mut(&record.digest) {
            set.remove(&asset_id);
            if set.is_empty() {
                self.digest_to_assets.remove(&record.digest);
            }
        }
        if let Some(set) = self.project_to_assets.get_mut(&record.project_id) {
            set.remove(&asset_id);
            if set.is_empty() {
                self.project_to_assets.remove(&record.project_id);
            }
        }
        if let Some(blob) = self.blobs.get_mut(&record.digest) {
            blob.ref_count = blob.ref_count.saturating_sub(1);
            blob.last_accessed_tick = now_tick;
            if blob.ref_count == 0 {
                blob.orphaned_since_tick = Some(now_tick);
            }
        }
        self.logical_bytes = self.logical_bytes.saturating_sub(record.byte_size);
        self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        Ok(record)
    }

    pub fn verify_blob_bytes(
        &mut self,
        digest: Sha256Digest,
        payload: &[u8],
        now_tick: u64,
    ) -> Result<BlobVerificationResult, DedupStoreError> {
        let blob = self
            .blobs
            .get_mut(&digest)
            .ok_or_else(|| DedupStoreError::DigestNotFound(digest.prefix_hex(12)))?;
        let actual_size = payload.len() as u64;
        if actual_size != blob.byte_size {
            blob.verify_failures = blob.verify_failures.saturating_add(1);
            blob.corrupted = true;
            blob.last_verified_tick = now_tick;
            let expected_size = blob.byte_size;
            return Ok(BlobVerificationResult {
                digest,
                expected_size,
                actual_size: Some(actual_size),
                status: VerificationStatus::SizeMismatch,
                checked_at_tick: now_tick,
                detail: format!("长度不匹配：期望 {expected_size} 字节，实际 {actual_size} 字节"),
            });
        }
        let actual_digest = sha256_digest(payload);
        blob.last_verified_tick = now_tick;
        blob.last_accessed_tick = now_tick;
        if actual_digest == digest {
            blob.corrupted = false;
            if let Some(ids) = self.digest_to_assets.get(&digest) {
                for id in ids {
                    if let Some(asset) = self.assets.get_mut(id) {
                        asset.last_verified_tick = now_tick;
                    }
                }
            }
            Ok(BlobVerificationResult {
                digest,
                expected_size: blob.byte_size,
                actual_size: Some(actual_size),
                status: VerificationStatus::Healthy,
                checked_at_tick: now_tick,
                detail: "SHA-256 与字节长度完全一致".to_string(),
            })
        } else {
            blob.verify_failures = blob.verify_failures.saturating_add(1);
            blob.corrupted = true;
            Ok(BlobVerificationResult {
                digest,
                expected_size: blob.byte_size,
                actual_size: Some(actual_size),
                status: VerificationStatus::ChecksumMismatch,
                checked_at_tick: now_tick,
                detail: format!(
                    "摘要不一致：期望 {}，实际 {}",
                    digest.prefix_hex(12),
                    actual_digest.prefix_hex(12)
                ),
            })
        }
    }

    pub fn verify_batch(
        &mut self,
        payloads: &BTreeMap<Sha256Digest, Vec<u8>>,
        mode: VerificationMode,
        now_tick: u64,
    ) -> BatchVerificationReport {
        let digests: Vec<Sha256Digest> = self.blobs.keys().copied().collect();
        let mut results = Vec::new();
        let mut healthy_count = 0usize;
        let mut mismatch_count = 0usize;
        let mut size_drift_count = 0usize;
        let mut missing_count = 0usize;
        let mut skipped_count = 0usize;

        for digest in digests {
            let (expected_size, last_verified) = match self.blobs.get(&digest) {
                Some(b) => (b.byte_size, b.last_verified_tick),
                None => continue,
            };
            if mode == VerificationMode::PeriodicScheduled
                && now_tick.saturating_sub(last_verified) < self.config.verify_interval_ticks
            {
                skipped_count += 1;
                results.push(BlobVerificationResult {
                    digest,
                    expected_size,
                    actual_size: None,
                    status: VerificationStatus::Skipped,
                    checked_at_tick: now_tick,
                    detail: "未达到周期性校验间隔".to_string(),
                });
                continue;
            }
            let Some(data) = payloads.get(&digest) else {
                missing_count += 1;
                if let Some(blob) = self.blobs.get_mut(&digest) {
                    blob.verify_failures = blob.verify_failures.saturating_add(1);
                    blob.corrupted = true;
                    blob.last_verified_tick = now_tick;
                }
                results.push(BlobVerificationResult {
                    digest,
                    expected_size,
                    actual_size: None,
                    status: VerificationStatus::Missing,
                    checked_at_tick: now_tick,
                    detail: "底层物理存储中未找到对应分片数据".to_string(),
                });
                continue;
            };
            if mode == VerificationMode::SizeOnlyQuick {
                let actual_size = data.len() as u64;
                if let Some(blob) = self.blobs.get_mut(&digest) {
                    blob.last_verified_tick = now_tick;
                    if actual_size == expected_size {
                        healthy_count += 1;
                        results.push(BlobVerificationResult {
                            digest,
                            expected_size,
                            actual_size: Some(actual_size),
                            status: VerificationStatus::Healthy,
                            checked_at_tick: now_tick,
                            detail: "快速长度校验通过".to_string(),
                        });
                    } else {
                        blob.verify_failures = blob.verify_failures.saturating_add(1);
                        blob.corrupted = true;
                        size_drift_count += 1;
                        results.push(BlobVerificationResult {
                            digest,
                            expected_size,
                            actual_size: Some(actual_size),
                            status: VerificationStatus::SizeMismatch,
                            checked_at_tick: now_tick,
                            detail: format!(
                                "快速长度异常：期望 {expected_size} 字节，实际 {actual_size} 字节"
                            ),
                        });
                    }
                }
                continue;
            }
            if let Ok(res) = self.verify_blob_bytes(digest, data, now_tick) {
                match res.status {
                    VerificationStatus::Healthy => healthy_count += 1,
                    VerificationStatus::ChecksumMismatch => mismatch_count += 1,
                    VerificationStatus::SizeMismatch => size_drift_count += 1,
                    VerificationStatus::Missing => missing_count += 1,
                    VerificationStatus::Skipped => skipped_count += 1,
                }
                results.push(res);
            }
        }

        BatchVerificationReport {
            checked_count: results.len().saturating_sub(skipped_count),
            healthy_count,
            mismatch_count,
            size_drift_count,
            missing_count,
            skipped_count,
            results,
        }
    }

    pub fn plan_gc(&self, now_tick: u64) -> GcPlan {
        let mut candidates = Vec::new();
        let mut skipped_pinned = 0usize;
        let mut skipped_grace_period = 0usize;
        let mut skipped_referenced = 0usize;

        for blob in self.blobs.values() {
            if blob.ref_count > 0 {
                skipped_referenced += 1;
                continue;
            }
            if blob.pinned {
                skipped_pinned += 1;
                continue;
            }
            let orphaned_since = blob.orphaned_since_tick.unwrap_or(blob.last_accessed_tick);
            if now_tick.saturating_sub(orphaned_since) < self.config.grace_period_ticks {
                skipped_grace_period += 1;
                continue;
            }
            candidates.push(GcCandidate {
                digest: blob.digest,
                byte_size: blob.byte_size,
                tier: blob.tier,
                orphaned_since_tick: orphaned_since,
                last_accessed_tick: blob.last_accessed_tick,
            });
        }

        match self.config.eviction_policy {
            EvictionPolicy::UnreferencedOldestFirst => {
                candidates.sort_by_key(|c| (c.orphaned_since_tick, c.last_accessed_tick, c.digest));
            }
            EvictionPolicy::LargestUnreferencedFirst => {
                candidates.sort_by(|a, b| {
                    b.byte_size
                        .cmp(&a.byte_size)
                        .then_with(|| a.orphaned_since_tick.cmp(&b.orphaned_since_tick))
                        .then_with(|| a.digest.cmp(&b.digest))
                });
            }
            EvictionPolicy::ColdTierFirst => {
                candidates.sort_by_key(|c| {
                    let rank = match c.tier {
                        StorageTier::Quarantine => 0u8,
                        StorageTier::ColdArchive => 1u8,
                        StorageTier::WarmPool => 2u8,
                        StorageTier::HotLocal => 3u8,
                    };
                    (rank, c.orphaned_since_tick, c.digest)
                });
            }
        }

        let total_reclaimable_bytes = candidates
            .iter()
            .fold(0u64, |acc, c| acc.saturating_add(c.byte_size));

        GcPlan {
            evaluated_at_tick: now_tick,
            candidates,
            total_reclaimable_bytes,
            skipped_pinned,
            skipped_grace_period,
            skipped_referenced,
        }
    }

    pub fn execute_gc(&mut self, plan: &GcPlan) -> Result<GcExecutionReport, DedupStoreError> {
        let mut reclaimed_blobs = 0usize;
        let mut reclaimed_bytes = 0u64;
        let mut skipped_pinned = plan.skipped_pinned;
        let mut skipped_referenced = plan.skipped_referenced;

        for candidate in &plan.candidates {
            let Some(blob) = self.blobs.get(&candidate.digest) else {
                continue;
            };
            if blob.ref_count > 0 {
                skipped_referenced += 1;
                continue;
            }
            if blob.pinned {
                skipped_pinned += 1;
                continue;
            }
            let size = blob.byte_size;
            self.blobs.remove(&candidate.digest);
            self.physical_bytes = self.physical_bytes.saturating_sub(size);
            reclaimed_blobs += 1;
            reclaimed_bytes = reclaimed_bytes.saturating_add(size);
        }
        if reclaimed_blobs > 0 {
            self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        }

        Ok(GcExecutionReport {
            reclaimed_blobs,
            reclaimed_bytes,
            skipped_pinned,
            skipped_grace_period: plan.skipped_grace_period,
            skipped_referenced,
            remaining_physical_bytes: self.physical_bytes,
        })
    }

    pub fn reconcile_refcounts(&mut self, now_tick: u64) -> usize {
        let mut actual_counts: BTreeMap<Sha256Digest, u64> = BTreeMap::new();
        for asset in self.assets.values() {
            let entry = actual_counts.entry(asset.digest).or_insert(0);
            *entry = entry.saturating_add(1);
        }
        let mut fixed = 0usize;
        for (digest, blob) in &mut self.blobs {
            let actual = actual_counts.get(digest).copied().unwrap_or(0);
            if blob.ref_count != actual {
                blob.ref_count = actual;
                if actual == 0 {
                    if blob.orphaned_since_tick.is_none() {
                        blob.orphaned_since_tick = Some(now_tick);
                    }
                } else {
                    blob.orphaned_since_tick = None;
                }
                fixed += 1;
            }
        }
        if fixed > 0 {
            self.epoch = StoreEpoch(self.epoch.0.saturating_add(1));
        }
        fixed
    }

    pub fn savings_stats(&self) -> DedupSavingsStats {
        let saved_bytes = self.logical_bytes.saturating_sub(self.physical_bytes);
        let dedup_ratio_bps = if self.physical_bytes == 0 {
            10_000
        } else {
            ((self.logical_bytes as u128).saturating_mul(10_000) / (self.physical_bytes as u128))
                .min(u32::MAX as u128) as u32
        };
        let space_saving_bps = if self.logical_bytes == 0 {
            0
        } else {
            ((saved_bytes as u128).saturating_mul(10_000) / (self.logical_bytes as u128))
                .min(10_000) as u32
        };
        let pinned_blobs = self.blobs.values().filter(|b| b.pinned).count();
        let orphan_blobs = self.blobs.values().filter(|b| b.ref_count == 0).count();
        let corrupted_blobs = self.blobs.values().filter(|b| b.corrupted).count();

        DedupSavingsStats {
            unique_blobs: self.blobs.len(),
            total_logical_assets: self.assets.len(),
            physical_bytes: self.physical_bytes,
            logical_bytes: self.logical_bytes,
            saved_bytes,
            dedup_ratio_bps,
            space_saving_bps,
            pinned_blobs,
            orphan_blobs,
            corrupted_blobs,
        }
    }

    pub fn snapshot(&self) -> StoreSnapshot {
        let blobs: Vec<ContentBlobEntry> = self.blobs.values().cloned().collect();
        let assets: Vec<LogicalAssetRecord> = self.assets.values().cloned().collect();
        let checksum = compute_snapshot_checksum(self.epoch, &self.config, &blobs, &assets);
        StoreSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            epoch: self.epoch,
            config: self.config.clone(),
            blobs,
            assets,
            checksum,
        }
    }

    pub fn restore_from_snapshot(snapshot: &StoreSnapshot) -> Result<Self, DedupStoreError> {
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(DedupStoreError::SchemaVersionMismatch {
                expected: SNAPSHOT_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        snapshot.config.validate()?;
        let expected = compute_snapshot_checksum(
            snapshot.epoch,
            &snapshot.config,
            &snapshot.blobs,
            &snapshot.assets,
        );
        if expected != snapshot.checksum {
            return Err(DedupStoreError::ChecksumMismatch {
                expected: snapshot.checksum.prefix_hex(12),
                actual: expected.prefix_hex(12),
                label: "快照清单".to_string(),
            });
        }
        let mut store = Self::new(snapshot.config.clone())?;
        store.epoch = snapshot.epoch;
        for blob in &snapshot.blobs {
            if store.blobs.contains_key(&blob.digest) {
                return Err(DedupStoreError::SnapshotCorrupted(format!(
                    "快照包含重复内容对象: {}",
                    blob.digest.prefix_hex(12)
                )));
            }
            store.physical_bytes = store.physical_bytes.saturating_add(blob.byte_size);
            store.blobs.insert(blob.digest, blob.clone());
        }
        for asset in &snapshot.assets {
            if store.assets.contains_key(&asset.asset_id) {
                return Err(DedupStoreError::SnapshotCorrupted(format!(
                    "快照包含重复逻辑素材: {}",
                    asset.asset_id
                )));
            }
            if !store.blobs.contains_key(&asset.digest) {
                return Err(DedupStoreError::SnapshotCorrupted(format!(
                    "快照素材 {} 引用了缺失的内容对象 {}",
                    asset.asset_id,
                    asset.digest.prefix_hex(12)
                )));
            }
            store.project_path_index.insert(
                (asset.project_id, asset.normalized_path.clone()),
                asset.asset_id,
            );
            store
                .digest_to_assets
                .entry(asset.digest)
                .or_default()
                .insert(asset.asset_id);
            store
                .project_to_assets
                .entry(asset.project_id)
                .or_default()
                .insert(asset.asset_id);
            store.logical_bytes = store.logical_bytes.saturating_add(asset.byte_size);
            store.assets.insert(asset.asset_id, asset.clone());
        }
        Ok(store)
    }

    pub fn audit_invariants(&self) -> StoreAuditReport {
        let mut findings = Vec::new();
        let mut penalty = 0u32;

        let mut recomputed_refs: BTreeMap<Sha256Digest, u64> = BTreeMap::new();
        let mut recomputed_logical = 0u64;
        for asset in self.assets.values() {
            recomputed_logical = recomputed_logical.saturating_add(asset.byte_size);
            if !self.blobs.contains_key(&asset.digest) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "MISSING_BLOB".to_string(),
                    message: format!(
                        "逻辑素材 {} 指向缺失的内容对象 {}",
                        asset.asset_id,
                        asset.digest.prefix_hex(12)
                    ),
                });
                penalty = penalty.saturating_add(2500);
            }
            let entry = recomputed_refs.entry(asset.digest).or_insert(0);
            *entry = entry.saturating_add(1);
        }

        let mut recomputed_physical = 0u64;
        for blob in self.blobs.values() {
            recomputed_physical = recomputed_physical.saturating_add(blob.byte_size);
            let actual_refs = recomputed_refs.get(&blob.digest).copied().unwrap_or(0);
            if blob.ref_count != actual_refs {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "REFCOUNT_DRIFT".to_string(),
                    message: format!(
                        "内容对象 {} 引用计数漂移：记录 {}，实际 {}",
                        blob.digest.prefix_hex(12),
                        blob.ref_count,
                        actual_refs
                    ),
                });
                penalty = penalty.saturating_add(2000);
            }
            let expected_shard = blob.digest.shard_path(self.config.shard_depth);
            if blob.shard_key != expected_shard {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "SHARD_KEY_MISMATCH".to_string(),
                    message: format!(
                        "内容对象 {} 分片键不一致：记录 {}，期望 {}",
                        blob.digest.prefix_hex(12),
                        blob.shard_key,
                        expected_shard
                    ),
                });
                penalty = penalty.saturating_add(500);
            }
            if blob.corrupted {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "BLOB_CORRUPTED".to_string(),
                    message: format!("内容对象 {} 被标记为已损坏", blob.digest.prefix_hex(12)),
                });
                penalty = penalty.saturating_add(3000);
            }
            if blob.ref_count == 0 && blob.orphaned_since_tick.is_none() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "ORPHAN_MISSING_TICK".to_string(),
                    message: format!(
                        "孤立内容对象 {} 缺少孤立起始时间戳",
                        blob.digest.prefix_hex(12)
                    ),
                });
                penalty = penalty.saturating_add(300);
            }
        }

        if recomputed_physical != self.physical_bytes {
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                code: "PHYSICAL_BYTES_DRIFT".to_string(),
                message: format!(
                    "物理字节账本漂移：记录 {}，实际 {}",
                    self.physical_bytes, recomputed_physical
                ),
            });
            penalty = penalty.saturating_add(2000);
        }
        if recomputed_logical != self.logical_bytes {
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                code: "LOGICAL_BYTES_DRIFT".to_string(),
                message: format!(
                    "逻辑字节账本漂移：记录 {}，实际 {}",
                    self.logical_bytes, recomputed_logical
                ),
            });
            penalty = penalty.saturating_add(2000);
        }

        let health_score_bps = 10_000u32.saturating_sub(penalty.min(10_000));
        StoreAuditReport {
            epoch: self.epoch,
            health_score_bps,
            findings,
        }
    }

    pub fn render_dashboard_zh(&self) -> String {
        let stats = self.savings_stats();
        format!(
            "去重存储索引总览（{}）| 唯一对象: {} | 逻辑素材: {} | 物理容量: {} B | 逻辑容量: {} B | 节省空间: {} B ({} bps) | 置顶对象: {} | 孤立对象: {} | 损坏对象: {}",
            self.epoch,
            stats.unique_blobs,
            stats.total_logical_assets,
            stats.physical_bytes,
            stats.logical_bytes,
            stats.saved_bytes,
            stats.space_saving_bps,
            stats.pinned_blobs,
            stats.orphan_blobs,
            stats.corrupted_blobs
        )
    }
}

fn compute_snapshot_checksum(
    epoch: StoreEpoch,
    config: &DedupStoreConfig,
    blobs: &[ContentBlobEntry],
    assets: &[LogicalAssetRecord],
) -> Sha256Digest {
    let mut hasher = Sha256Hasher::new();
    hasher.update(SNAPSHOT_MAGIC.as_bytes());
    hasher.update(&SNAPSHOT_SCHEMA_VERSION.to_be_bytes());
    hasher.update(&epoch.0.to_be_bytes());
    hasher.update(&(config.shard_depth as u64).to_be_bytes());
    hasher.update(&config.max_total_bytes.to_be_bytes());
    hasher.update(&config.max_single_asset_bytes.to_be_bytes());
    hasher.update(&config.max_refs_per_blob.to_be_bytes());
    hasher.update(&config.grace_period_ticks.to_be_bytes());
    hasher.update(&config.verify_interval_ticks.to_be_bytes());
    hasher.update(&(blobs.len() as u64).to_be_bytes());
    for blob in blobs {
        hasher.update(blob.digest.as_bytes());
        hasher.update(&blob.byte_size.to_be_bytes());
        hasher.update(blob.kind.code().as_bytes());
        hasher.update(blob.tier.code().as_bytes());
        hasher.update(&blob.ref_count.to_be_bytes());
        hasher.update(&blob.created_at_tick.to_be_bytes());
        hasher.update(&blob.last_verified_tick.to_be_bytes());
        hasher.update(&[u8::from(blob.pinned), u8::from(blob.corrupted)]);
        hasher.update(&blob.orphaned_since_tick.unwrap_or(u64::MAX).to_be_bytes());
    }
    hasher.update(&(assets.len() as u64).to_be_bytes());
    for asset in assets {
        hasher.update(&asset.asset_id.0.to_be_bytes());
        hasher.update(&asset.project_id.0.to_be_bytes());
        hasher.update(asset.normalized_path.as_bytes());
        hasher.update(asset.original_path.as_bytes());
        hasher.update(asset.digest.as_bytes());
        hasher.update(&asset.byte_size.to_be_bytes());
        hasher.update(asset.kind.code().as_bytes());
        hasher.update(&[u8::from(asset.pinned)]);
        for tag in &asset.tags {
            hasher.update(tag.as_bytes());
            hasher.update(&[0]);
        }
    }
    hasher.finalize()
}

pub fn serialize_snapshot(snapshot: &StoreSnapshot) -> String {
    let mut lines = Vec::new();
    lines.push(format!("{SNAPSHOT_MAGIC}|v{}", snapshot.schema_version));
    lines.push(format!(
        "epoch={}|shard_depth={}|max_total={}|max_single={}|max_refs={}|grace={}|verify_interval={}|case_sensitive={}|checksum={}",
        snapshot.epoch.0,
        snapshot.config.shard_depth,
        snapshot.config.max_total_bytes,
        snapshot.config.max_single_asset_bytes,
        snapshot.config.max_refs_per_blob,
        snapshot.config.grace_period_ticks,
        snapshot.config.verify_interval_ticks,
        snapshot.config.case_sensitive_paths,
        snapshot.checksum.to_hex()
    ));
    for blob in &snapshot.blobs {
        let orphan_text = blob
            .orphaned_since_tick
            .map(|t| t.to_string())
            .unwrap_or_else(|| "none".to_string());
        lines.push(format!(
            "B|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            blob.digest.to_hex(),
            blob.byte_size,
            blob.kind.code(),
            blob.tier.code(),
            blob.shard_key,
            blob.ref_count,
            blob.created_at_tick,
            blob.last_verified_tick,
            blob.last_accessed_tick,
            blob.verify_failures,
            blob.pinned,
            blob.corrupted,
            orphan_text
        ));
    }
    for asset in &snapshot.assets {
        let tag_list: Vec<&str> = asset.tags.iter().map(|s| s.as_str()).collect();
        lines.push(format!(
            "A|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            asset.asset_id.0,
            asset.project_id.0,
            asset.normalized_path,
            asset.original_path,
            asset.digest.to_hex(),
            asset.byte_size,
            asset.kind.code(),
            asset.registered_at_tick,
            asset.last_verified_tick,
            asset.pinned,
            tag_list.join(",")
        ));
    }
    lines.join("\n")
}

pub fn deserialize_snapshot(text: &str) -> Result<StoreSnapshot, DedupStoreError> {
    let mut lines = text.lines();
    let header = lines
        .next()
        .ok_or_else(|| DedupStoreError::SnapshotCorrupted("快照文本为空".to_string()))?;
    let expected_prefix = format!("{SNAPSHOT_MAGIC}|v");
    let ver_str = header
        .strip_prefix(&expected_prefix)
        .ok_or_else(|| DedupStoreError::SnapshotCorrupted("缺少合法快照魔数头部".to_string()))?;
    let schema_version: u32 = ver_str
        .parse()
        .map_err(|_| DedupStoreError::SnapshotCorrupted("版本号解析失败".to_string()))?;
    if schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(DedupStoreError::SchemaVersionMismatch {
            expected: SNAPSHOT_SCHEMA_VERSION,
            actual: schema_version,
        });
    }

    let meta_line = lines
        .next()
        .ok_or_else(|| DedupStoreError::SnapshotCorrupted("缺少快照元数据行".to_string()))?;
    let mut meta: BTreeMap<&str, &str> = BTreeMap::new();
    for part in meta_line.split('|') {
        if let Some((k, v)) = part.split_once('=') {
            meta.insert(k, v);
        }
    }
    let parse_u64 = |key: &str| -> Result<u64, DedupStoreError> {
        meta.get(key)
            .ok_or_else(|| DedupStoreError::SnapshotCorrupted(format!("缺少元数据字段 {key}")))?
            .parse::<u64>()
            .map_err(|_| DedupStoreError::SnapshotCorrupted(format!("字段 {key} 整数解析失败")))
    };
    let epoch = StoreEpoch(parse_u64("epoch")?);
    let config = DedupStoreConfig {
        shard_depth: parse_u64("shard_depth")? as usize,
        max_total_bytes: parse_u64("max_total")?,
        max_single_asset_bytes: parse_u64("max_single")?,
        max_refs_per_blob: parse_u64("max_refs")?,
        grace_period_ticks: parse_u64("grace")?,
        verify_interval_ticks: parse_u64("verify_interval")?,
        eviction_policy: EvictionPolicy::UnreferencedOldestFirst,
        default_tier: StorageTier::HotLocal,
        case_sensitive_paths: meta.get("case_sensitive").copied().unwrap_or("false") == "true",
    };
    let checksum_hex = meta
        .get("checksum")
        .ok_or_else(|| DedupStoreError::SnapshotCorrupted("缺少快照校验和字段".to_string()))?;
    let checksum = Sha256Digest::from_hex(checksum_hex)?;

    let mut blobs = Vec::new();
    let mut assets = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        match parts.first().copied() {
            Some("B") => {
                if parts.len() != 14 {
                    return Err(DedupStoreError::SnapshotCorrupted(
                        "内容对象行字段数量不正确".to_string(),
                    ));
                }
                let digest = Sha256Digest::from_hex(parts[1])?;
                let byte_size = parts[2].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("对象字节数解析失败".to_string())
                })?;
                let kind = AssetKind::from_code(parts[3]).ok_or_else(|| {
                    DedupStoreError::SnapshotCorrupted("未知素材类型编码".to_string())
                })?;
                let tier = StorageTier::from_code(parts[4]).ok_or_else(|| {
                    DedupStoreError::SnapshotCorrupted("未知存储分层编码".to_string())
                })?;
                let shard_key = parts[5].to_string();
                let ref_count = parts[6].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("引用计数解析失败".to_string())
                })?;
                let created_at_tick = parts[7].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("创建时间戳解析失败".to_string())
                })?;
                let last_verified_tick = parts[8].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("校验时间戳解析失败".to_string())
                })?;
                let last_accessed_tick = parts[9].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("访问时间戳解析失败".to_string())
                })?;
                let verify_failures = parts[10].parse::<u32>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("校验失败次数解析失败".to_string())
                })?;
                let pinned = parts[11] == "true";
                let corrupted = parts[12] == "true";
                let orphaned_since_tick = if parts[13] == "none" {
                    None
                } else {
                    Some(parts[13].parse::<u64>().map_err(|_| {
                        DedupStoreError::SnapshotCorrupted("孤立时间戳解析失败".to_string())
                    })?)
                };
                blobs.push(ContentBlobEntry {
                    digest,
                    byte_size,
                    kind,
                    tier,
                    shard_key,
                    ref_count,
                    created_at_tick,
                    last_verified_tick,
                    last_accessed_tick,
                    verify_failures,
                    pinned,
                    corrupted,
                    orphaned_since_tick,
                });
            }
            Some("A") => {
                if parts.len() != 12 {
                    return Err(DedupStoreError::SnapshotCorrupted(
                        "逻辑素材行字段数量不正确".to_string(),
                    ));
                }
                let asset_id = AssetId(parts[1].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("素材编号解析失败".to_string())
                })?);
                let project_id = ProjectId(parts[2].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("工程编号解析失败".to_string())
                })?);
                let normalized_path = parts[3].to_string();
                let original_path = parts[4].to_string();
                let digest = Sha256Digest::from_hex(parts[5])?;
                let byte_size = parts[6].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("素材字节数解析失败".to_string())
                })?;
                let kind = AssetKind::from_code(parts[7]).ok_or_else(|| {
                    DedupStoreError::SnapshotCorrupted("未知素材类型编码".to_string())
                })?;
                let registered_at_tick = parts[8].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("注册时间戳解析失败".to_string())
                })?;
                let last_verified_tick = parts[9].parse::<u64>().map_err(|_| {
                    DedupStoreError::SnapshotCorrupted("校验时间戳解析失败".to_string())
                })?;
                let pinned = parts[10] == "true";
                let mut tags = BTreeSet::new();
                if !parts[11].is_empty() {
                    for t in parts[11].split(',') {
                        if !t.is_empty() {
                            tags.insert(t.to_string());
                        }
                    }
                }
                assets.push(LogicalAssetRecord {
                    asset_id,
                    project_id,
                    normalized_path,
                    original_path,
                    digest,
                    byte_size,
                    kind,
                    registered_at_tick,
                    last_verified_tick,
                    pinned,
                    tags,
                });
            }
            _ => {
                return Err(DedupStoreError::SnapshotCorrupted(
                    "存在无法识别的快照记录前缀".to_string(),
                ));
            }
        }
    }

    Ok(StoreSnapshot {
        schema_version,
        epoch,
        config,
        blobs,
        assets,
        checksum,
    })
}

#[cfg(test)]
mod tests;
