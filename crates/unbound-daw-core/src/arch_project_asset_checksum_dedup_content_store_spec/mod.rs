#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_STORE_DEFAULT_BYTES: u64 = 512 * 1024 * 1024;
const MAX_OBJECT_DEFAULT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_OBJECT_DEFAULT_COUNT: usize = 100_000;
const DEFAULT_GC_GRACE_TICKS: u64 = 1000;
const DEFAULT_SHARD_DEPTH: usize = 2;
const MAX_SHARD_DEPTH: usize = 4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MANIFEST_HEADER: &str = "CS_MANIFEST_V1";

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HashAlgorithm {
    Sha256,
    Fnv1a64,
}

impl HashAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Fnv1a64 => "fnv1a64",
        }
    }

    pub fn parse(value: &str) -> Result<Self, StoreError> {
        match value {
            "sha256" => Ok(Self::Sha256),
            "fnv1a64" => Ok(Self::Fnv1a64),
            other => Err(StoreError::InvalidDigestFormat {
                reason: format!("不支持的哈希算法标识：{other}"),
            }),
        }
    }

    pub fn digest_len_bytes(&self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Fnv1a64 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentDigest {
    algorithm: HashAlgorithm,
    bytes: [u8; 32],
    byte_len: usize,
}

impl ContentDigest {
    pub fn compute(algorithm: HashAlgorithm, data: &[u8]) -> Self {
        let mut bytes = [0u8; 32];
        let byte_len = algorithm.digest_len_bytes();
        match algorithm {
            HashAlgorithm::Sha256 => {
                bytes = compute_sha256(data);
            }
            HashAlgorithm::Fnv1a64 => {
                let hash = compute_fnv1a64(data);
                let encoded = hash.to_be_bytes();
                bytes[..8].copy_from_slice(&encoded);
            }
        }
        Self {
            algorithm,
            bytes,
            byte_len,
        }
    }

    pub fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    pub fn raw_bytes(&self) -> &[u8] {
        &self.bytes[..self.byte_len]
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(self.byte_len * 2);
        for &b in self.raw_bytes() {
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(nibble_to_hex(hi));
            out.push(nibble_to_hex(lo));
        }
        out
    }

    pub fn to_canonical_key(&self) -> String {
        format!("{}:{}", self.algorithm.as_str(), self.to_hex())
    }

    pub fn parse_canonical_key(key: &str) -> Result<Self, StoreError> {
        let (alg_str, hex_str) =
            key.split_once(':')
                .ok_or_else(|| StoreError::InvalidDigestFormat {
                    reason: "摘要键缺少算法与十六进制分隔符".to_string(),
                })?;
        let algorithm = HashAlgorithm::parse(alg_str)?;
        Self::from_hex(algorithm, hex_str)
    }

    pub fn from_hex(algorithm: HashAlgorithm, hex: &str) -> Result<Self, StoreError> {
        let byte_len = algorithm.digest_len_bytes();
        if hex.len() != byte_len * 2 {
            return Err(StoreError::InvalidDigestFormat {
                reason: format!(
                    "摘要长度非法，预期 {} 个十六进制字符，实际 {} 个",
                    byte_len * 2,
                    hex.len()
                ),
            });
        }
        let mut bytes = [0u8; 32];
        let raw = hex.as_bytes();
        let mut idx = 0;
        while idx < byte_len {
            let hi = hex_to_nibble(raw[idx * 2])?;
            let lo = hex_to_nibble(raw[idx * 2 + 1])?;
            bytes[idx] = (hi << 4) | lo;
            idx += 1;
        }
        Ok(Self {
            algorithm,
            bytes,
            byte_len,
        })
    }

    pub fn shard_path(&self, depth: usize) -> Result<String, StoreError> {
        if depth == 0 || depth > MAX_SHARD_DEPTH {
            return Err(StoreError::InvalidConfig {
                reason: format!("分片深度必须位于 1..={MAX_SHARD_DEPTH}，实际为 {depth}"),
            });
        }
        let hex = self.to_hex();
        let mut path = String::from("objects/");
        path.push_str(self.algorithm.as_str());
        path.push('/');
        let mut level = 0;
        while level < depth {
            let start = level * 2;
            let end = start + 2;
            if end > hex.len() {
                return Err(StoreError::InvalidDigestFormat {
                    reason: "摘要长度不足以支撑指定分片深度".to_string(),
                });
            }
            path.push_str(&hex[start..end]);
            path.push('/');
            level += 1;
        }
        path.push_str(&hex);
        Ok(path)
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algorithm.as_str(), self.to_hex())
    }
}

fn nibble_to_hex(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'a' + (n - 10)) as char,
        _ => '0',
    }
}

fn hex_to_nibble(b: u8) -> Result<u8, StoreError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(StoreError::InvalidDigestFormat {
            reason: "摘要中包含非法十六进制字符".to_string(),
        }),
    }
}

pub fn compute_fnv1a64(data: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn compute_sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0;
    while offset < padded.len() {
        let block = &padded[offset..offset + 64];
        let mut w = [0u32; 64];
        let mut i = 0;
        while i < 16 {
            let base = i * 4;
            w[i] = u32::from_be_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
            ]);
            i += 1;
        }
        while i < 64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        let mut r = 0;
        while r < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[r])
                .wrapping_add(w[r]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
            r += 1;
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);

        offset += 64;
    }

    let mut out = [0u8; 32];
    let mut j = 0;
    while j < 8 {
        let word = h[j].to_be_bytes();
        out[j * 4..j * 4 + 4].copy_from_slice(&word);
        j += 1;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    AudioPcm,
    MidiSequence,
    PluginPreset,
    AutomationCurve,
    WaveformPeak,
    ProjectSnapshot,
    ImpulseResponse,
    GenericBlob,
}

impl AssetKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AudioPcm => "audio_pcm",
            Self::MidiSequence => "midi_sequence",
            Self::PluginPreset => "plugin_preset",
            Self::AutomationCurve => "automation_curve",
            Self::WaveformPeak => "waveform_peak",
            Self::ProjectSnapshot => "project_snapshot",
            Self::ImpulseResponse => "impulse_response",
            Self::GenericBlob => "generic_blob",
        }
    }

    pub fn parse(value: &str) -> Result<Self, StoreError> {
        match value {
            "audio_pcm" => Ok(Self::AudioPcm),
            "midi_sequence" => Ok(Self::MidiSequence),
            "plugin_preset" => Ok(Self::PluginPreset),
            "automation_curve" => Ok(Self::AutomationCurve),
            "waveform_peak" => Ok(Self::WaveformPeak),
            "project_snapshot" => Ok(Self::ProjectSnapshot),
            "impulse_response" => Ok(Self::ImpulseResponse),
            "generic_blob" => Ok(Self::GenericBlob),
            other => Err(StoreError::ManifestInvalid {
                reason: format!("未知的资产类别标识：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrityState {
    Verified,
    Unverified,
    Corrupted,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetRefId(String);

impl AssetRefId {
    pub fn new(value: impl Into<String>) -> Result<Self, StoreError> {
        let s = value.into();
        if s.trim().is_empty() {
            return Err(StoreError::InvalidIdentifier {
                kind: "资产引用标识",
                reason: "不能为空或仅包含空白字符".to_string(),
            });
        }
        if s.contains('\n') || s.contains('\r') || s.contains('|') {
            return Err(StoreError::InvalidIdentifier {
                kind: "资产引用标识",
                reason: "不能包含换行符或竖线分隔符".to_string(),
            });
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RootPinId(String);

impl RootPinId {
    pub fn new(value: impl Into<String>) -> Result<Self, StoreError> {
        let s = value.into();
        if s.trim().is_empty() {
            return Err(StoreError::InvalidIdentifier {
                kind: "根固定标识",
                reason: "不能为空或仅包含空白字符".to_string(),
            });
        }
        if s.contains('\n') || s.contains('\r') || s.contains('|') {
            return Err(StoreError::InvalidIdentifier {
                kind: "根固定标识",
                reason: "不能包含换行符或竖线分隔符".to_string(),
            });
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreConfig {
    pub algorithm: HashAlgorithm,
    pub max_total_bytes: u64,
    pub max_object_count: usize,
    pub max_single_object_bytes: u64,
    pub shard_depth: usize,
    pub auto_verify_on_read: bool,
    pub enable_dedup: bool,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            algorithm: HashAlgorithm::Sha256,
            max_total_bytes: MAX_STORE_DEFAULT_BYTES,
            max_object_count: MAX_OBJECT_DEFAULT_COUNT,
            max_single_object_bytes: MAX_OBJECT_DEFAULT_BYTES,
            shard_depth: DEFAULT_SHARD_DEPTH,
            auto_verify_on_read: true,
            enable_dedup: true,
        }
    }
}

impl StoreConfig {
    pub fn validate(&self) -> Result<(), StoreError> {
        if self.max_total_bytes == 0 {
            return Err(StoreError::InvalidConfig {
                reason: "存储总容量上限必须大于 0 字节".to_string(),
            });
        }
        if self.max_object_count == 0 {
            return Err(StoreError::InvalidConfig {
                reason: "存储对象数量上限必须大于 0".to_string(),
            });
        }
        if self.max_single_object_bytes == 0 || self.max_single_object_bytes > self.max_total_bytes
        {
            return Err(StoreError::InvalidConfig {
                reason: "单对象容量上限必须大于 0 且不超过总容量上限".to_string(),
            });
        }
        if self.shard_depth == 0 || self.shard_depth > MAX_SHARD_DEPTH {
            return Err(StoreError::InvalidConfig {
                reason: format!("分片深度必须位于 1..={MAX_SHARD_DEPTH}"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcPolicy {
    pub grace_ticks: u64,
    pub max_reclaim_objects: Option<usize>,
    pub max_reclaim_bytes: Option<u64>,
    pub reclaim_corrupted_if_unreferenced: bool,
    pub dry_run: bool,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            grace_ticks: DEFAULT_GC_GRACE_TICKS,
            max_reclaim_objects: None,
            max_reclaim_bytes: None,
            reclaim_corrupted_if_unreferenced: true,
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    InvalidConfig {
        reason: String,
    },
    InvalidIdentifier {
        kind: &'static str,
        reason: String,
    },
    InvalidDigestFormat {
        reason: String,
    },
    ObjectNotFound {
        digest_key: String,
    },
    SingleObjectTooLarge {
        size_bytes: u64,
        limit_bytes: u64,
    },
    QuotaExceededBytes {
        current_bytes: u64,
        incoming_bytes: u64,
        limit_bytes: u64,
    },
    QuotaExceededCount {
        current_count: usize,
        limit_count: usize,
    },
    ChecksumMismatch {
        digest_key: String,
        actual_key: String,
    },
    RefNotFound {
        ref_id: String,
    },
    DuplicateCollisionRejected {
        digest_key: String,
    },
    ManifestInvalid {
        reason: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "存储配置非法：{reason}"),
            Self::InvalidIdentifier { kind, reason } => write!(f, "{kind}非法：{reason}"),
            Self::InvalidDigestFormat { reason } => write!(f, "内容摘要格式非法：{reason}"),
            Self::ObjectNotFound { digest_key } => {
                write!(f, "未找到指定内容对象：{digest_key}")
            }
            Self::SingleObjectTooLarge {
                size_bytes,
                limit_bytes,
            } => write!(
                f,
                "单个对象体积超出上限：{size_bytes} 字节 > {limit_bytes} 字节"
            ),
            Self::QuotaExceededBytes {
                current_bytes,
                incoming_bytes,
                limit_bytes,
            } => write!(
                f,
                "存储容量配额不足：当前 {current_bytes} 字节 + 新增 {incoming_bytes} 字节 > 上限 {limit_bytes} 字节"
            ),
            Self::QuotaExceededCount {
                current_count,
                limit_count,
            } => write!(
                f,
                "存储对象数量超出配额：当前 {current_count} 个 >= 上限 {limit_count} 个"
            ),
            Self::ChecksumMismatch {
                digest_key,
                actual_key,
            } => write!(f, "内容校验和不匹配：预期 {digest_key}，实际 {actual_key}"),
            Self::RefNotFound { ref_id } => write!(f, "未找到资产引用：{ref_id}"),
            Self::DuplicateCollisionRejected { digest_key } => {
                write!(f, "禁用去重模式下拒绝重复内容对象：{digest_key}")
            }
            Self::ManifestInvalid { reason } => write!(f, "存储清单校验失败：{reason}"),
        }
    }
}

impl std::error::Error for StoreError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMetadata {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub byte_len: u64,
    pub shard_path: String,
    pub ref_count: usize,
    pub pin_count: usize,
    pub created_tick: u64,
    pub last_access_tick: u64,
    pub last_detached_tick: Option<u64>,
    pub verified_tick: u64,
    pub integrity_state: IntegrityState,
}

#[derive(Debug, Clone)]
struct StoredEntry {
    digest: ContentDigest,
    kind: AssetKind,
    payload: Vec<u8>,
    shard_path: String,
    created_tick: u64,
    last_access_tick: u64,
    last_detached_tick: Option<u64>,
    verified_tick: u64,
    integrity_state: IntegrityState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutOutcome {
    pub digest: ContentDigest,
    pub shard_path: String,
    pub deduplicated: bool,
    pub stored_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubReport {
    pub scanned_objects: usize,
    pub verified_objects: usize,
    pub corrupted_digests: Vec<String>,
    pub total_scanned_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcPlan {
    pub reachable_objects: usize,
    pub grace_protected_objects: usize,
    pub candidate_digests: Vec<String>,
    pub reclaim_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcReport {
    pub dry_run: bool,
    pub reachable_objects: usize,
    pub grace_protected_objects: usize,
    pub reclaimed_objects: usize,
    pub reclaimed_bytes: u64,
    pub reclaimed_digests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreStats {
    pub object_count: usize,
    pub total_physical_bytes: u64,
    pub total_logical_bytes: u64,
    pub dedup_hit_count: u64,
    pub saved_bytes: u64,
    pub dedup_ratio_bps: u32,
    pub ref_count: usize,
    pub pin_count: usize,
    pub corrupted_count: usize,
    pub cumulative_gc_objects: u64,
    pub cumulative_gc_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub healthy: bool,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ContentAddressableStore {
    config: StoreConfig,
    objects: BTreeMap<String, StoredEntry>,
    refs_to_digest: BTreeMap<AssetRefId, String>,
    digest_to_refs: BTreeMap<String, BTreeSet<AssetRefId>>,
    pins_to_digest: BTreeMap<RootPinId, String>,
    digest_to_pins: BTreeMap<String, BTreeSet<RootPinId>>,
    total_physical_bytes: u64,
    total_logical_bytes: u64,
    dedup_hit_count: u64,
    saved_bytes: u64,
    cumulative_gc_objects: u64,
    cumulative_gc_bytes: u64,
}

impl ContentAddressableStore {
    pub fn new(config: StoreConfig) -> Result<Self, StoreError> {
        config.validate()?;
        Ok(Self {
            config,
            objects: BTreeMap::new(),
            refs_to_digest: BTreeMap::new(),
            digest_to_refs: BTreeMap::new(),
            pins_to_digest: BTreeMap::new(),
            digest_to_pins: BTreeMap::new(),
            total_physical_bytes: 0,
            total_logical_bytes: 0,
            dedup_hit_count: 0,
            saved_bytes: 0,
            cumulative_gc_objects: 0,
            cumulative_gc_bytes: 0,
        })
    }

    pub fn config(&self) -> &StoreConfig {
        &self.config
    }

    pub fn put_asset(
        &mut self,
        kind: AssetKind,
        data: &[u8],
        tick: u64,
    ) -> Result<PutOutcome, StoreError> {
        let size_bytes = data.len() as u64;
        if size_bytes > self.config.max_single_object_bytes {
            return Err(StoreError::SingleObjectTooLarge {
                size_bytes,
                limit_bytes: self.config.max_single_object_bytes,
            });
        }
        let digest = ContentDigest::compute(self.config.algorithm, data);
        let key = digest.to_canonical_key();
        if let Some(existing) = self.objects.get_mut(&key) {
            if !self.config.enable_dedup {
                return Err(StoreError::DuplicateCollisionRejected { digest_key: key });
            }
            existing.last_access_tick = tick;
            self.dedup_hit_count = self.dedup_hit_count.saturating_add(1);
            self.saved_bytes = self.saved_bytes.saturating_add(size_bytes);
            self.total_logical_bytes = self.total_logical_bytes.saturating_add(size_bytes);
            return Ok(PutOutcome {
                digest,
                shard_path: existing.shard_path.clone(),
                deduplicated: true,
                stored_bytes: size_bytes,
            });
        }

        if self.objects.len() >= self.config.max_object_count {
            return Err(StoreError::QuotaExceededCount {
                current_count: self.objects.len(),
                limit_count: self.config.max_object_count,
            });
        }
        let next_bytes = self.total_physical_bytes.saturating_add(size_bytes);
        if next_bytes > self.config.max_total_bytes {
            return Err(StoreError::QuotaExceededBytes {
                current_bytes: self.total_physical_bytes,
                incoming_bytes: size_bytes,
                limit_bytes: self.config.max_total_bytes,
            });
        }

        let shard_path = digest.shard_path(self.config.shard_depth)?;
        let entry = StoredEntry {
            digest: digest.clone(),
            kind,
            payload: data.to_vec(),
            shard_path: shard_path.clone(),
            created_tick: tick,
            last_access_tick: tick,
            last_detached_tick: Some(tick),
            verified_tick: tick,
            integrity_state: IntegrityState::Verified,
        };
        self.objects.insert(key, entry);
        self.total_physical_bytes = next_bytes;
        self.total_logical_bytes = self.total_logical_bytes.saturating_add(size_bytes);
        Ok(PutOutcome {
            digest,
            shard_path,
            deduplicated: false,
            stored_bytes: size_bytes,
        })
    }

    pub fn bind_ref(
        &mut self,
        ref_id: AssetRefId,
        digest: &ContentDigest,
        tick: u64,
    ) -> Result<(), StoreError> {
        let key = digest.to_canonical_key();
        if !self.objects.contains_key(&key) {
            return Err(StoreError::ObjectNotFound { digest_key: key });
        }
        if let Some(old_key) = self.refs_to_digest.insert(ref_id.clone(), key.clone()) {
            if old_key != key {
                self.detach_ref_index(&old_key, &ref_id, tick);
            }
        }
        self.digest_to_refs
            .entry(key.clone())
            .or_default()
            .insert(ref_id);
        if let Some(entry) = self.objects.get_mut(&key) {
            entry.last_access_tick = tick;
            entry.last_detached_tick = None;
        }
        Ok(())
    }

    pub fn unbind_ref(&mut self, ref_id: &AssetRefId, tick: u64) -> Result<String, StoreError> {
        let Some(old_key) = self.refs_to_digest.remove(ref_id) else {
            return Err(StoreError::RefNotFound {
                ref_id: ref_id.as_str().to_string(),
            });
        };
        self.detach_ref_index(&old_key, ref_id, tick);
        Ok(old_key)
    }

    pub fn pin_root(
        &mut self,
        pin_id: RootPinId,
        digest: &ContentDigest,
        tick: u64,
    ) -> Result<(), StoreError> {
        let key = digest.to_canonical_key();
        if !self.objects.contains_key(&key) {
            return Err(StoreError::ObjectNotFound { digest_key: key });
        }
        if let Some(old_key) = self.pins_to_digest.insert(pin_id.clone(), key.clone()) {
            if old_key != key {
                self.detach_pin_index(&old_key, &pin_id, tick);
            }
        }
        self.digest_to_pins
            .entry(key.clone())
            .or_default()
            .insert(pin_id);
        if let Some(entry) = self.objects.get_mut(&key) {
            entry.last_access_tick = tick;
            entry.last_detached_tick = None;
        }
        Ok(())
    }

    pub fn unpin_root(&mut self, pin_id: &RootPinId, tick: u64) -> Result<String, StoreError> {
        let Some(old_key) = self.pins_to_digest.remove(pin_id) else {
            return Err(StoreError::RefNotFound {
                ref_id: pin_id.as_str().to_string(),
            });
        };
        self.detach_pin_index(&old_key, pin_id, tick);
        Ok(old_key)
    }

    fn detach_ref_index(&mut self, digest_key: &str, ref_id: &AssetRefId, tick: u64) {
        let mut remove_bucket = false;
        if let Some(set) = self.digest_to_refs.get_mut(digest_key) {
            set.remove(ref_id);
            remove_bucket = set.is_empty();
        }
        if remove_bucket {
            self.digest_to_refs.remove(digest_key);
        }
        self.refresh_detached_tick(digest_key, tick);
    }

    fn detach_pin_index(&mut self, digest_key: &str, pin_id: &RootPinId, tick: u64) {
        let mut remove_bucket = false;
        if let Some(set) = self.digest_to_pins.get_mut(digest_key) {
            set.remove(pin_id);
            remove_bucket = set.is_empty();
        }
        if remove_bucket {
            self.digest_to_pins.remove(digest_key);
        }
        self.refresh_detached_tick(digest_key, tick);
    }

    fn refresh_detached_tick(&mut self, digest_key: &str, tick: u64) {
        let ref_count = self.digest_to_refs.get(digest_key).map_or(0, BTreeSet::len);
        let pin_count = self.digest_to_pins.get(digest_key).map_or(0, BTreeSet::len);
        if ref_count == 0 && pin_count == 0 {
            if let Some(entry) = self.objects.get_mut(digest_key) {
                entry.last_detached_tick = Some(tick);
            }
        }
    }

    pub fn get_bytes(&mut self, digest: &ContentDigest, tick: u64) -> Result<&[u8], StoreError> {
        let key = digest.to_canonical_key();
        let auto_verify = self.config.auto_verify_on_read;
        let entry = self
            .objects
            .get_mut(&key)
            .ok_or_else(|| StoreError::ObjectNotFound {
                digest_key: key.clone(),
            })?;
        entry.last_access_tick = tick;
        if auto_verify {
            let actual = ContentDigest::compute(entry.digest.algorithm(), &entry.payload);
            if actual != entry.digest {
                entry.integrity_state = IntegrityState::Corrupted;
                entry.verified_tick = tick;
                return Err(StoreError::ChecksumMismatch {
                    digest_key: key,
                    actual_key: actual.to_canonical_key(),
                });
            }
            entry.integrity_state = IntegrityState::Verified;
            entry.verified_tick = tick;
        }
        Ok(&entry.payload)
    }

    pub fn exists(&self, digest: &ContentDigest) -> bool {
        self.objects.contains_key(&digest.to_canonical_key())
    }

    pub fn metadata(&self, digest: &ContentDigest) -> Option<ObjectMetadata> {
        let key = digest.to_canonical_key();
        let entry = self.objects.get(&key)?;
        let ref_count = self.digest_to_refs.get(&key).map_or(0, BTreeSet::len);
        let pin_count = self.digest_to_pins.get(&key).map_or(0, BTreeSet::len);
        Some(ObjectMetadata {
            digest: entry.digest.clone(),
            kind: entry.kind,
            byte_len: entry.payload.len() as u64,
            shard_path: entry.shard_path.clone(),
            ref_count,
            pin_count,
            created_tick: entry.created_tick,
            last_access_tick: entry.last_access_tick,
            last_detached_tick: entry.last_detached_tick,
            verified_tick: entry.verified_tick,
            integrity_state: entry.integrity_state,
        })
    }

    pub fn verify_object(
        &mut self,
        digest: &ContentDigest,
        tick: u64,
    ) -> Result<IntegrityState, StoreError> {
        let key = digest.to_canonical_key();
        let entry = self
            .objects
            .get_mut(&key)
            .ok_or_else(|| StoreError::ObjectNotFound {
                digest_key: key.clone(),
            })?;
        let actual = ContentDigest::compute(entry.digest.algorithm(), &entry.payload);
        entry.verified_tick = tick;
        if actual == entry.digest {
            entry.integrity_state = IntegrityState::Verified;
            Ok(IntegrityState::Verified)
        } else {
            entry.integrity_state = IntegrityState::Corrupted;
            Err(StoreError::ChecksumMismatch {
                digest_key: key,
                actual_key: actual.to_canonical_key(),
            })
        }
    }

    pub fn scrub_all(&mut self, tick: u64) -> ScrubReport {
        let mut scanned_objects = 0;
        let mut verified_objects = 0;
        let mut corrupted_digests = Vec::new();
        let mut total_scanned_bytes = 0u64;
        for (key, entry) in &mut self.objects {
            scanned_objects += 1;
            total_scanned_bytes = total_scanned_bytes.saturating_add(entry.payload.len() as u64);
            let actual = ContentDigest::compute(entry.digest.algorithm(), &entry.payload);
            entry.verified_tick = tick;
            if actual == entry.digest {
                entry.integrity_state = IntegrityState::Verified;
                verified_objects += 1;
            } else {
                entry.integrity_state = IntegrityState::Corrupted;
                corrupted_digests.push(key.clone());
            }
        }
        ScrubReport {
            scanned_objects,
            verified_objects,
            corrupted_digests,
            total_scanned_bytes,
        }
    }

    pub fn plan_gc(&self, now_tick: u64, policy: &GcPolicy) -> GcPlan {
        let mut reachable_objects = 0;
        let mut grace_protected_objects = 0;
        let mut ordered_candidates: Vec<(u64, String, u64)> = Vec::new();

        for (key, entry) in &self.objects {
            let ref_count = self.digest_to_refs.get(key).map_or(0, BTreeSet::len);
            let pin_count = self.digest_to_pins.get(key).map_or(0, BTreeSet::len);
            if ref_count > 0 || pin_count > 0 {
                reachable_objects += 1;
                continue;
            }
            let corrupted_fast_reclaim = policy.reclaim_corrupted_if_unreferenced
                && entry.integrity_state == IntegrityState::Corrupted;
            let detached_at = entry.last_detached_tick.unwrap_or(entry.created_tick);
            let age = now_tick.saturating_sub(detached_at);
            if !corrupted_fast_reclaim && age < policy.grace_ticks {
                grace_protected_objects += 1;
                continue;
            }
            ordered_candidates.push((detached_at, key.clone(), entry.payload.len() as u64));
        }

        ordered_candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut candidate_digests = Vec::new();
        let mut reclaim_bytes = 0u64;
        for (_, key, size_bytes) in ordered_candidates {
            if let Some(max_objs) = policy.max_reclaim_objects {
                if candidate_digests.len() >= max_objs {
                    break;
                }
            }
            if let Some(max_bytes) = policy.max_reclaim_bytes {
                if reclaim_bytes.saturating_add(size_bytes) > max_bytes
                    && !candidate_digests.is_empty()
                {
                    break;
                }
                if size_bytes > max_bytes {
                    continue;
                }
            }
            reclaim_bytes = reclaim_bytes.saturating_add(size_bytes);
            candidate_digests.push(key);
        }

        GcPlan {
            reachable_objects,
            grace_protected_objects,
            candidate_digests,
            reclaim_bytes,
        }
    }

    pub fn run_gc(&mut self, now_tick: u64, policy: &GcPolicy) -> GcReport {
        let plan = self.plan_gc(now_tick, policy);
        if policy.dry_run {
            return GcReport {
                dry_run: true,
                reachable_objects: plan.reachable_objects,
                grace_protected_objects: plan.grace_protected_objects,
                reclaimed_objects: 0,
                reclaimed_bytes: 0,
                reclaimed_digests: plan.candidate_digests,
            };
        }

        let mut reclaimed_objects = 0;
        let mut reclaimed_bytes = 0u64;
        let mut reclaimed_digests = Vec::new();
        for key in plan.candidate_digests {
            if let Some(entry) = self.objects.remove(&key) {
                let sz = entry.payload.len() as u64;
                self.total_physical_bytes = self.total_physical_bytes.saturating_sub(sz);
                reclaimed_bytes = reclaimed_bytes.saturating_add(sz);
                reclaimed_objects += 1;
                reclaimed_digests.push(key);
            }
        }
        self.cumulative_gc_objects = self
            .cumulative_gc_objects
            .saturating_add(reclaimed_objects as u64);
        self.cumulative_gc_bytes = self.cumulative_gc_bytes.saturating_add(reclaimed_bytes);

        GcReport {
            dry_run: false,
            reachable_objects: plan.reachable_objects,
            grace_protected_objects: plan.grace_protected_objects,
            reclaimed_objects,
            reclaimed_bytes,
            reclaimed_digests,
        }
    }

    pub fn stats(&self) -> StoreStats {
        let corrupted_count = self
            .objects
            .values()
            .filter(|e| e.integrity_state == IntegrityState::Corrupted)
            .count();
        let dedup_ratio_bps = if self.total_logical_bytes == 0 {
            0
        } else {
            let ratio = (self.saved_bytes as u128).saturating_mul(10_000)
                / (self.total_logical_bytes as u128);
            ratio as u32
        };
        StoreStats {
            object_count: self.objects.len(),
            total_physical_bytes: self.total_physical_bytes,
            total_logical_bytes: self.total_logical_bytes,
            dedup_hit_count: self.dedup_hit_count,
            saved_bytes: self.saved_bytes,
            dedup_ratio_bps,
            ref_count: self.refs_to_digest.len(),
            pin_count: self.pins_to_digest.len(),
            corrupted_count,
            cumulative_gc_objects: self.cumulative_gc_objects,
            cumulative_gc_bytes: self.cumulative_gc_bytes,
        }
    }

    pub fn audit_invariants(&self) -> AuditReport {
        let mut issues = Vec::new();
        let mut computed_bytes = 0u64;
        for (key, entry) in &self.objects {
            computed_bytes = computed_bytes.saturating_add(entry.payload.len() as u64);
            if key != &entry.digest.to_canonical_key() {
                issues.push(format!("对象主键与摘要不一致：{key}"));
            }
            if entry.integrity_state == IntegrityState::Corrupted {
                issues.push(format!("检测到已损坏对象：{key}"));
            }
        }
        if computed_bytes != self.total_physical_bytes {
            issues.push(format!(
                "物理字节记账不一致：实际 {computed_bytes}，记账 {}",
                self.total_physical_bytes
            ));
        }

        for (ref_id, digest_key) in &self.refs_to_digest {
            if !self.objects.contains_key(digest_key) {
                issues.push(format!(
                    "引用悬空：{} 指向不存在的对象 {}",
                    ref_id.as_str(),
                    digest_key
                ));
            }
            let ok = self
                .digest_to_refs
                .get(digest_key)
                .is_some_and(|set| set.contains(ref_id));
            if !ok {
                issues.push(format!(
                    "反向引用索引缺失：{} -> {}",
                    digest_key,
                    ref_id.as_str()
                ));
            }
        }

        for (digest_key, refs) in &self.digest_to_refs {
            if refs.is_empty() {
                issues.push(format!("反向引用桶为空：{digest_key}"));
            }
            for ref_id in refs {
                if self.refs_to_digest.get(ref_id).map(String::as_str) != Some(digest_key.as_str())
                {
                    issues.push(format!(
                        "正向引用索引不一致：{} != {}",
                        ref_id.as_str(),
                        digest_key
                    ));
                }
            }
        }

        for (pin_id, digest_key) in &self.pins_to_digest {
            if !self.objects.contains_key(digest_key) {
                issues.push(format!(
                    "根固定悬空：{} 指向不存在的对象 {}",
                    pin_id.as_str(),
                    digest_key
                ));
            }
            let ok = self
                .digest_to_pins
                .get(digest_key)
                .is_some_and(|set| set.contains(pin_id));
            if !ok {
                issues.push(format!(
                    "反向根固定索引缺失：{} -> {}",
                    digest_key,
                    pin_id.as_str()
                ));
            }
        }

        AuditReport {
            healthy: issues.is_empty(),
            issues,
        }
    }

    pub fn export_manifest(&self) -> String {
        let mut body = String::new();
        body.push_str(MANIFEST_HEADER);
        body.push('\n');
        body.push_str(&format!(
            "META|{}|{}|{}|{}\n",
            self.config.algorithm.as_str(),
            self.objects.len(),
            self.total_physical_bytes,
            self.refs_to_digest.len()
        ));
        for (key, entry) in &self.objects {
            body.push_str(&format!(
                "OBJ|{}|{}|{}|{}|{}\n",
                key,
                entry.kind.as_str(),
                entry.payload.len(),
                entry.created_tick,
                entry.shard_path
            ));
        }
        for (ref_id, key) in &self.refs_to_digest {
            body.push_str(&format!("REF|{}|{}\n", ref_id.as_str(), key));
        }
        for (pin_id, key) in &self.pins_to_digest {
            body.push_str(&format!("PIN|{}|{}\n", pin_id.as_str(), key));
        }
        let checksum = compute_fnv1a64(body.as_bytes());
        body.push_str(&format!("CHECKSUM|{checksum:016x}\n"));
        body
    }

    pub fn verify_manifest_text(text: &str) -> Result<usize, StoreError> {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() < 3 {
            return Err(StoreError::ManifestInvalid {
                reason: "清单行数不足".to_string(),
            });
        }
        if lines[0] != MANIFEST_HEADER {
            return Err(StoreError::ManifestInvalid {
                reason: "清单头标识不匹配".to_string(),
            });
        }
        let last = lines[lines.len() - 1];
        let expected_hex =
            last.strip_prefix("CHECKSUM|")
                .ok_or_else(|| StoreError::ManifestInvalid {
                    reason: "清单末尾缺少校验和行".to_string(),
                })?;
        let body_end = text
            .rfind("CHECKSUM|")
            .ok_or_else(|| StoreError::ManifestInvalid {
                reason: "无法定位清单校验和边界".to_string(),
            })?;
        let actual_checksum = format!("{:016x}", compute_fnv1a64(text[..body_end].as_bytes()));
        if actual_checksum != expected_hex {
            return Err(StoreError::ManifestInvalid {
                reason: format!("清单校验和被篡改：预期 {expected_hex}，实际 {actual_checksum}"),
            });
        }
        let mut obj_count = 0usize;
        for &line in &lines[1..lines.len() - 1] {
            if let Some(rest) = line.strip_prefix("OBJ|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() != 5 {
                    return Err(StoreError::ManifestInvalid {
                        reason: "清单对象记录字段数量非法".to_string(),
                    });
                }
                let _ = ContentDigest::parse_canonical_key(parts[0])?;
                let _ = AssetKind::parse(parts[1])?;
                obj_count += 1;
            }
        }
        Ok(obj_count)
    }

    #[cfg(test)]
    pub(crate) fn corrupt_object_for_test(&mut self, digest: &ContentDigest) {
        let key = digest.to_canonical_key();
        if let Some(entry) = self.objects.get_mut(&key) {
            if let Some(first) = entry.payload.first_mut() {
                *first ^= 0xff;
            } else {
                entry.payload.push(0xaa);
            }
        }
    }
}
