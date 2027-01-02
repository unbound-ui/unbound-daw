use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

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

const DEFAULT_MAX_OBJECT_BYTES: u64 = 512 * 1024 * 1024;
const DEFAULT_MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const DEFAULT_GRACE_PERIOD_MS: u64 = 300_000;
const DEFAULT_WAVEFORM_GRACE_PERIOD_MS: u64 = 60_000;
const MAX_AUDIO_CHANNELS: u16 = 64;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum DigestAlgorithm {
    Sha256,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ContentDigest([u8; 32]);

impl ContentDigest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn algorithm(&self) -> DigestAlgorithm {
        DigestAlgorithm::Sha256
    }

    pub fn compute(data: &[u8]) -> Self {
        Self(sha256_bytes(data))
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            let hi = hex_nibble(byte >> 4);
            let lo = hex_nibble(byte & 0x0f);
            out.push(hi);
            out.push(lo);
        }
        out
    }

    pub fn short_hex(&self) -> String {
        let mut out = String::with_capacity(12);
        for byte in &self.0[..6] {
            out.push(hex_nibble(byte >> 4));
            out.push(hex_nibble(byte & 0x0f));
        }
        out
    }

    pub fn shard_path(&self) -> String {
        let hex = self.to_hex();
        format!("{}/{}/{}", &hex[0..2], &hex[2..4], hex)
    }

    pub fn from_hex(hex: &str) -> Result<Self, CasStoreError> {
        if hex.len() != 64 {
            return Err(CasStoreError::InvalidDigestHex {
                reason: format!(
                    "摘要十六进制长度必须为 64 个字符，当前为 {} 个字符",
                    hex.len()
                ),
            });
        }
        let bytes = hex.as_bytes();
        let mut out = [0u8; 32];
        for idx in 0..32 {
            let hi = parse_hex_nibble(bytes[idx * 2]).ok_or_else(|| {
                CasStoreError::InvalidDigestHex {
                    reason: format!("摘要第 {} 位包含非法十六进制字符", idx * 2),
                }
            })?;
            let lo = parse_hex_nibble(bytes[idx * 2 + 1]).ok_or_else(|| {
                CasStoreError::InvalidDigestHex {
                    reason: format!("摘要第 {} 位包含非法十六进制字符", idx * 2 + 1),
                }
            })?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn hex_nibble(v: u8) -> char {
    match v {
        0..=9 => (b'0' + v) as char,
        10..=15 => (b'a' + (v - 10)) as char,
        _ => '0',
    }
}

fn parse_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut full_blocks = data.chunks_exact(64);
    for block in &mut full_blocks {
        sha256_compress(&mut state, block);
    }

    let rem = full_blocks.remainder();
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;

    let total_tail_len = if rem.len() < 56 { 64 } else { 128 };
    let len_offset = total_tail_len - 8;
    tail[len_offset..total_tail_len].copy_from_slice(&bit_len.to_be_bytes());

    sha256_compress(&mut state, &tail[..64]);
    if total_tail_len == 128 {
        sha256_compress(&mut state, &tail[64..128]);
    }

    let mut digest = [0u8; 32];
    for (idx, word) in state.iter().enumerate() {
        digest[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

fn sha256_compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for idx in 0..16 {
        let base = idx * 4;
        w[idx] = u32::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
        ]);
    }
    for idx in 16..64 {
        let s0 = w[idx - 15].rotate_right(7) ^ w[idx - 15].rotate_right(18) ^ (w[idx - 15] >> 3);
        let s1 = w[idx - 2].rotate_right(17) ^ w[idx - 2].rotate_right(19) ^ (w[idx - 2] >> 10);
        w[idx] = w[idx - 16]
            .wrapping_add(s0)
            .wrapping_add(w[idx - 7])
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

    for idx in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[idx])
            .wrapping_add(w[idx]);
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

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn new(raw: &str) -> Result<Self, CasStoreError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidIdentifier {
                field: "工程标识".to_string(),
                reason: "不能为空字符串".to_string(),
            });
        }
        if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
            return Err(CasStoreError::InvalidIdentifier {
                field: "工程标识".to_string(),
                reason: "禁止包含路径分隔符或上级目录跳转片段".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LogicalAssetPath(String);

impl LogicalAssetPath {
    pub fn new(raw: &str) -> Result<Self, CasStoreError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidIdentifier {
                field: "资产逻辑路径".to_string(),
                reason: "不能为空字符串".to_string(),
            });
        }
        if trimmed.starts_with('/') || trimmed.ends_with('/') || trimmed.contains('\\') {
            return Err(CasStoreError::InvalidIdentifier {
                field: "资产逻辑路径".to_string(),
                reason: "必须为不含反斜杠且不以斜杠起止的相对路径".to_string(),
            });
        }
        for seg in trimmed.split('/') {
            if seg.is_empty() || seg == "." || seg == ".." {
                return Err(CasStoreError::InvalidIdentifier {
                    field: "资产逻辑路径".to_string(),
                    reason: "路径分段禁止为空或包含相对跳转标记".to_string(),
                });
            }
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LogicalAssetPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AssetKindTag {
    AudioSample,
    ImpulseResponse,
    WaveformCacheChunk,
}

impl AssetKindTag {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::AudioSample => "音频采样",
            Self::ImpulseResponse => "脉冲响应",
            Self::WaveformCacheChunk => "波形缓存块",
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct AudioSampleMeta {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub frame_count: u64,
    pub container_format: String,
}

impl AudioSampleMeta {
    pub fn validate(&self) -> Result<(), CasStoreError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_channels(self.channels)?;
        if !matches!(self.bit_depth, 8 | 16 | 24 | 32 | 64) {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: format!(
                    "音频采样位深 {} 不受支持，仅允许 8/16/24/32/64",
                    self.bit_depth
                ),
            });
        }
        if self.frame_count == 0 {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: "音频采样总帧数必须大于 0".to_string(),
            });
        }
        if self.container_format.trim().is_empty() {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: "音频采样容器格式标识不能为空".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ImpulseResponseMeta {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub tap_count: u64,
    pub peak_millibels: i32,
    pub true_stereo: bool,
}

impl ImpulseResponseMeta {
    pub fn validate(&self) -> Result<(), CasStoreError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_channels(self.channels)?;
        if self.tap_count == 0 {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: "脉冲响应抽头长度必须大于 0".to_string(),
            });
        }
        if self.true_stereo && self.channels < 4 {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: format!(
                    "真立体声脉冲响应至少需要 4 个通道，当前仅配置 {} 个通道",
                    self.channels
                ),
            });
        }
        if !(-14400..=2400).contains(&self.peak_millibels) {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: format!(
                    "脉冲响应峰值电平 {} 毫贝超出合理范围 [-14400, 2400]",
                    self.peak_millibels
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct WaveformCacheChunkMeta {
    pub source_audio_digest: ContentDigest,
    pub samples_per_peak: u32,
    pub chunk_index: u32,
    pub bucket_count: u32,
    pub channels: u16,
}

impl WaveformCacheChunkMeta {
    pub fn validate(&self) -> Result<(), CasStoreError> {
        validate_channels(self.channels)?;
        if self.samples_per_peak == 0 {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: "波形缓存块的每峰值采样数必须大于 0".to_string(),
            });
        }
        if self.bucket_count == 0 {
            return Err(CasStoreError::InvalidAssetMetadata {
                reason: "波形缓存块的峰值桶数量必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AssetKind {
    AudioSample(AudioSampleMeta),
    ImpulseResponse(ImpulseResponseMeta),
    WaveformCacheChunk(WaveformCacheChunkMeta),
}

impl AssetKind {
    pub fn tag(&self) -> AssetKindTag {
        match self {
            Self::AudioSample(_) => AssetKindTag::AudioSample,
            Self::ImpulseResponse(_) => AssetKindTag::ImpulseResponse,
            Self::WaveformCacheChunk(_) => AssetKindTag::WaveformCacheChunk,
        }
    }

    pub fn validate(&self) -> Result<(), CasStoreError> {
        match self {
            Self::AudioSample(meta) => meta.validate(),
            Self::ImpulseResponse(meta) => meta.validate(),
            Self::WaveformCacheChunk(meta) => meta.validate(),
        }
    }

    pub fn source_dependency(&self) -> Option<ContentDigest> {
        match self {
            Self::WaveformCacheChunk(meta) => Some(meta.source_audio_digest),
            Self::AudioSample(_) | Self::ImpulseResponse(_) => None,
        }
    }

    fn write_canonical_bytes(&self, out: &mut Vec<u8>) {
        match self {
            Self::AudioSample(meta) => {
                out.push(1);
                out.extend_from_slice(&meta.sample_rate_hz.to_le_bytes());
                out.extend_from_slice(&meta.channels.to_le_bytes());
                out.extend_from_slice(&meta.bit_depth.to_le_bytes());
                out.extend_from_slice(&meta.frame_count.to_le_bytes());
                let fmt_bytes = meta.container_format.as_bytes();
                out.extend_from_slice(&(fmt_bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(fmt_bytes);
            }
            Self::ImpulseResponse(meta) => {
                out.push(2);
                out.extend_from_slice(&meta.sample_rate_hz.to_le_bytes());
                out.extend_from_slice(&meta.channels.to_le_bytes());
                out.extend_from_slice(&meta.tap_count.to_le_bytes());
                out.extend_from_slice(&meta.peak_millibels.to_le_bytes());
                out.push(u8::from(meta.true_stereo));
            }
            Self::WaveformCacheChunk(meta) => {
                out.push(3);
                out.extend_from_slice(meta.source_audio_digest.as_bytes());
                out.extend_from_slice(&meta.samples_per_peak.to_le_bytes());
                out.extend_from_slice(&meta.chunk_index.to_le_bytes());
                out.extend_from_slice(&meta.bucket_count.to_le_bytes());
                out.extend_from_slice(&meta.channels.to_le_bytes());
            }
        }
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), CasStoreError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CasStoreError::InvalidAssetMetadata {
            reason: format!(
                "采样率 {} Hz 超出允许范围 [{}..={}] Hz",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
        });
    }
    Ok(())
}

fn validate_channels(channels: u16) -> Result<(), CasStoreError> {
    if channels == 0 || channels > MAX_AUDIO_CHANNELS {
        return Err(CasStoreError::InvalidAssetMetadata {
            reason: format!(
                "通道数 {} 超出允许范围 [1..={}]",
                channels, MAX_AUDIO_CHANNELS
            ),
        });
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CasStoreError {
    InvalidDigestHex {
        reason: String,
    },
    InvalidIdentifier {
        field: String,
        reason: String,
    },
    InvalidAssetMetadata {
        reason: String,
    },
    InvalidConfig {
        reason: String,
    },
    EmptyPayload,
    ObjectTooLarge {
        byte_len: u64,
        max_allowed: u64,
    },
    StoreCapacityExceeded {
        requested_bytes: u64,
        used_bytes: u64,
        capacity_bytes: u64,
    },
    DigestKindConflict {
        digest: ContentDigest,
        existing_kind: AssetKindTag,
        incoming_kind: AssetKindTag,
    },
    ObjectNotFound {
        digest: ContentDigest,
    },
    ObjectQuarantined {
        digest: ContentDigest,
    },
    MissingSourceDependency {
        chunk_digest: ContentDigest,
        source_digest: ContentDigest,
    },
    ProjectNotFound {
        project_id: ProjectId,
    },
    HardLinkNotFound {
        project_id: ProjectId,
        logical_path: LogicalAssetPath,
    },
    ManifestIntegrityFailed {
        project_id: ProjectId,
        reason: String,
    },
    RepairDigestMismatch {
        target_digest: ContentDigest,
        actual_digest: ContentDigest,
    },
    ObjectNotQuarantined {
        digest: ContentDigest,
    },
}

impl fmt::Display for CasStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDigestHex { reason } => write!(f, "非法内容摘要格式：{}", reason),
            Self::InvalidIdentifier { field, reason } => write!(f, "{}无效：{}", field, reason),
            Self::InvalidAssetMetadata { reason } => write!(f, "资产元数据校验失败：{}", reason),
            Self::InvalidConfig { reason } => write!(f, "存储配置无效：{}", reason),
            Self::EmptyPayload => write!(f, "禁止写入空字节内容对象"),
            Self::ObjectTooLarge {
                byte_len,
                max_allowed,
            } => write!(
                f,
                "单个对象大小 {} 字节超过上限 {} 字节",
                byte_len, max_allowed
            ),
            Self::StoreCapacityExceeded {
                requested_bytes,
                used_bytes,
                capacity_bytes,
            } => write!(
                f,
                "存储容量不足：请求写入 {} 字节，当前已用 {} 字节，总容量上限 {} 字节",
                requested_bytes, used_bytes, capacity_bytes
            ),
            Self::DigestKindConflict {
                digest,
                existing_kind,
                incoming_kind,
            } => write!(
                f,
                "摘要 {} 已存在且类型为{}，与新写入类型{}冲突",
                digest.short_hex(),
                existing_kind.label_zh(),
                incoming_kind.label_zh()
            ),
            Self::ObjectNotFound { digest } => {
                write!(
                    f,
                    "内容寻址存储中不存在摘要为 {} 的对象",
                    digest.short_hex()
                )
            }
            Self::ObjectQuarantined { digest } => {
                write!(
                    f,
                    "摘要为 {} 的对象已因校验损坏被隔离，无法直接链接或读取",
                    digest.short_hex()
                )
            }
            Self::MissingSourceDependency {
                chunk_digest,
                source_digest,
            } => write!(
                f,
                "波形缓存块 {} 依赖的源音频对象 {} 不存在",
                chunk_digest.short_hex(),
                source_digest.short_hex()
            ),
            Self::ProjectNotFound { project_id } => {
                write!(f, "未找到工程 {} 的资产链接记录", project_id)
            }
            Self::HardLinkNotFound {
                project_id,
                logical_path,
            } => write!(
                f,
                "工程 {} 中不存在逻辑路径为 {} 的硬链接",
                project_id, logical_path
            ),
            Self::ManifestIntegrityFailed { project_id, reason } => {
                write!(
                    f,
                    "工程 {} 的不可变对象清单校验失败：{}",
                    project_id, reason
                )
            }
            Self::RepairDigestMismatch {
                target_digest,
                actual_digest,
            } => write!(
                f,
                "修复负载摘要校验不匹配：目标摘要 {}，实际计算摘要 {}",
                target_digest.short_hex(),
                actual_digest.short_hex()
            ),
            Self::ObjectNotQuarantined { digest } => {
                write!(f, "摘要为 {} 的对象当前不在隔离区中", digest.short_hex())
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasStoreConfig {
    pub max_object_bytes: u64,
    pub max_total_bytes: u64,
    pub enforce_waveform_source_exists: bool,
    pub strict_kind_dedup: bool,
}

impl CasStoreConfig {
    pub fn standard() -> Self {
        Self {
            max_object_bytes: DEFAULT_MAX_OBJECT_BYTES,
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            enforce_waveform_source_exists: true,
            strict_kind_dedup: true,
        }
    }

    pub fn validate(&self) -> Result<(), CasStoreError> {
        if self.max_object_bytes == 0 {
            return Err(CasStoreError::InvalidConfig {
                reason: "单对象最大字节数上限必须大于 0".to_string(),
            });
        }
        if self.max_total_bytes == 0 {
            return Err(CasStoreError::InvalidConfig {
                reason: "存储总容量上限必须大于 0".to_string(),
            });
        }
        if self.max_object_bytes > self.max_total_bytes {
            return Err(CasStoreError::InvalidConfig {
                reason: "单对象最大字节数上限不能大于存储总容量上限".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasObjectRecord {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub byte_len: u64,
    payload: Vec<u8>,
    pub created_at_ms: u64,
    pub last_accessed_at_ms: u64,
    pub last_verified_at_ms: Option<u64>,
    pub orphaned_since_ms: Option<u64>,
    pub pinned_reasons: BTreeSet<String>,
    pub ref_count: usize,
}

impl CasObjectRecord {
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn is_pinned(&self) -> bool {
        !self.pinned_reasons.is_empty()
    }

    pub fn is_orphaned(&self) -> bool {
        self.orphaned_since_ms.is_some()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantineRecord {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub byte_len: u64,
    pub quarantined_at_ms: u64,
    pub reason: String,
    pub affected_projects: BTreeSet<ProjectId>,
    pub ref_count_at_quarantine: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectHardLink {
    pub project_id: ProjectId,
    pub logical_path: LogicalAssetPath,
    pub digest: ContentDigest,
    pub linked_at_ms: u64,
    pub revision: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IngestReceipt {
    pub digest: ContentDigest,
    pub shard_path: String,
    pub byte_len: u64,
    pub deduplicated: bool,
    pub resurrected_from_orphan: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkReceipt {
    pub project_id: ProjectId,
    pub logical_path: LogicalAssetPath,
    pub digest: ContentDigest,
    pub previous_digest: Option<ContentDigest>,
    pub new_ref_count: usize,
    pub revision: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ManifestEntry {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub byte_len: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectAssetManifest {
    pub project_id: ProjectId,
    pub manifest_version: u64,
    pub created_at_ms: u64,
    pub entries: BTreeMap<LogicalAssetPath, ManifestEntry>,
    pub manifest_digest: ContentDigest,
}

impl ProjectAssetManifest {
    pub fn compute_canonical_digest(
        project_id: &ProjectId,
        manifest_version: u64,
        entries: &BTreeMap<LogicalAssetPath, ManifestEntry>,
    ) -> ContentDigest {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"UNBOUND_DAW_CAS_MANIFEST_V1");
        let pid = project_id.as_str().as_bytes();
        buf.extend_from_slice(&(pid.len() as u32).to_le_bytes());
        buf.extend_from_slice(pid);
        buf.extend_from_slice(&manifest_version.to_le_bytes());
        buf.extend_from_slice(&(entries.len() as u64).to_le_bytes());
        for (path, entry) in entries {
            let pbytes = path.as_str().as_bytes();
            buf.extend_from_slice(&(pbytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(pbytes);
            buf.extend_from_slice(entry.digest.as_bytes());
            buf.extend_from_slice(&entry.byte_len.to_le_bytes());
            entry.kind.write_canonical_bytes(&mut buf);
        }
        ContentDigest::compute(&buf)
    }

    pub fn unique_digests(&self) -> BTreeSet<ContentDigest> {
        let mut set = BTreeSet::new();
        for entry in self.entries.values() {
            set.insert(entry.digest);
        }
        set
    }

    pub fn total_logical_bytes(&self) -> u64 {
        let mut sum = 0u64;
        for entry in self.entries.values() {
            sum = sum.saturating_add(entry.byte_len);
        }
        sum
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ManifestDiff {
    pub added: BTreeMap<LogicalAssetPath, ContentDigest>,
    pub removed: BTreeMap<LogicalAssetPath, ContentDigest>,
    pub rebound: BTreeMap<LogicalAssetPath, (ContentDigest, ContentDigest)>,
    pub unchanged: BTreeSet<LogicalAssetPath>,
}

pub fn diff_manifests(older: &ProjectAssetManifest, newer: &ProjectAssetManifest) -> ManifestDiff {
    let mut added = BTreeMap::new();
    let mut removed = BTreeMap::new();
    let mut rebound = BTreeMap::new();
    let mut unchanged = BTreeSet::new();

    for (path, old_entry) in &older.entries {
        match newer.entries.get(path) {
            None => {
                removed.insert(path.clone(), old_entry.digest);
            }
            Some(new_entry) if new_entry.digest == old_entry.digest => {
                unchanged.insert(path.clone());
            }
            Some(new_entry) => {
                rebound.insert(path.clone(), (old_entry.digest, new_entry.digest));
            }
        }
    }
    for (path, new_entry) in &newer.entries {
        if !older.entries.contains_key(path) {
            added.insert(path.clone(), new_entry.digest);
        }
    }

    ManifestDiff {
        added,
        removed,
        rebound,
        unchanged,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcPolicy {
    pub grace_period_ms: u64,
    pub waveform_cache_grace_period_ms: u64,
    pub max_sweep_objects_per_cycle: usize,
    pub max_sweep_bytes_per_cycle: u64,
    pub protect_registered_manifests: bool,
    pub retain_waveform_cache_for_live_audio: bool,
    pub force_bypass_grace: bool,
}

impl GcPolicy {
    pub fn standard() -> Self {
        Self {
            grace_period_ms: DEFAULT_GRACE_PERIOD_MS,
            waveform_cache_grace_period_ms: DEFAULT_WAVEFORM_GRACE_PERIOD_MS,
            max_sweep_objects_per_cycle: 1024,
            max_sweep_bytes_per_cycle: 4 * 1024 * 1024 * 1024,
            protect_registered_manifests: true,
            retain_waveform_cache_for_live_audio: true,
            force_bypass_grace: false,
        }
    }

    pub fn effective_grace_ms(&self, tag: AssetKindTag) -> u64 {
        match tag {
            AssetKindTag::WaveformCacheChunk => self.waveform_cache_grace_period_ms,
            AssetKindTag::AudioSample | AssetKindTag::ImpulseResponse => self.grace_period_ms,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcMarkReport {
    pub reachable_digests: BTreeSet<ContentDigest>,
    pub unreachable_digests: BTreeSet<ContentDigest>,
    pub newly_marked_orphans: BTreeSet<ContentDigest>,
    pub resurrected_objects: BTreeSet<ContentDigest>,
    pub refcount_repaired: BTreeMap<ContentDigest, (usize, usize)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcPlan {
    pub sweep_candidates: Vec<ContentDigest>,
    pub grace_protected: BTreeSet<ContentDigest>,
    pub pinned_protected: BTreeSet<ContentDigest>,
    pub manifest_protected: BTreeSet<ContentDigest>,
    pub deferred_by_budget: BTreeSet<ContentDigest>,
    pub reclaimable_bytes: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcSweepReport {
    pub cycle_id: u64,
    pub executed_at_ms: u64,
    pub mark_report: GcMarkReport,
    pub swept_digests: Vec<ContentDigest>,
    pub reclaimed_bytes: u64,
    pub grace_protected_count: usize,
    pub pinned_protected_count: usize,
    pub deferred_by_budget_count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrubMode {
    Full,
    Incremental { max_objects: usize },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IntegrityIssue {
    PayloadDigestMismatch {
        digest: ContentDigest,
        actual_digest: ContentDigest,
    },
    ByteLengthMismatch {
        digest: ContentDigest,
        recorded_len: u64,
        actual_len: u64,
    },
    RefCountDrift {
        digest: ContentDigest,
        recorded_ref_count: usize,
        actual_ref_count: usize,
    },
    DanglingHardLink {
        project_id: ProjectId,
        logical_path: LogicalAssetPath,
        missing_digest: ContentDigest,
    },
    DanglingWaveformSource {
        chunk_digest: ContentDigest,
        missing_source_digest: ContentDigest,
    },
    DanglingManifestObject {
        project_id: ProjectId,
        manifest_version: u64,
        missing_digest: ContentDigest,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IntegrityReport {
    pub checked_at_ms: u64,
    pub objects_verified: usize,
    pub bytes_verified: u64,
    pub issues: Vec<IntegrityIssue>,
}

impl IntegrityReport {
    pub fn is_healthy(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KindStorageStats {
    pub unique_objects: usize,
    pub physical_bytes: u64,
    pub logical_links: usize,
    pub logical_bytes: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CasStorageStats {
    pub unique_object_count: usize,
    pub total_physical_bytes: u64,
    pub total_logical_links: usize,
    pub total_logical_bytes: u64,
    pub dedup_saved_bytes_current: u64,
    pub cumulative_dedup_hits: u64,
    pub cumulative_dedup_saved_bytes: u64,
    pub pinned_object_count: usize,
    pub orphaned_object_count: usize,
    pub quarantined_object_count: usize,
    pub registered_manifest_count: usize,
    pub per_kind: BTreeMap<AssetKindTag, KindStorageStats>,
}

impl CasStorageStats {
    pub fn dedup_savings_bps(&self) -> u32 {
        if self.total_logical_bytes == 0 {
            return 0;
        }
        let saved = self.dedup_saved_bytes_current as u128;
        let logical = self.total_logical_bytes as u128;
        ((saved * 10_000) / logical) as u32
    }
}

pub struct ProjectAssetCasStore {
    config: CasStoreConfig,
    objects: BTreeMap<ContentDigest, CasObjectRecord>,
    quarantine: BTreeMap<ContentDigest, QuarantineRecord>,
    project_links: BTreeMap<ProjectId, BTreeMap<LogicalAssetPath, ProjectHardLink>>,
    registered_manifests: BTreeMap<(ProjectId, u64), ProjectAssetManifest>,
    project_manifest_versions: BTreeMap<ProjectId, u64>,
    total_physical_bytes: u64,
    cumulative_dedup_hits: u64,
    cumulative_dedup_saved_bytes: u64,
    gc_cycle_counter: u64,
    link_revision_counter: u64,
}

impl ProjectAssetCasStore {
    pub fn new(config: CasStoreConfig) -> Result<Self, CasStoreError> {
        config.validate()?;
        Ok(Self {
            config,
            objects: BTreeMap::new(),
            quarantine: BTreeMap::new(),
            project_links: BTreeMap::new(),
            registered_manifests: BTreeMap::new(),
            project_manifest_versions: BTreeMap::new(),
            total_physical_bytes: 0,
            cumulative_dedup_hits: 0,
            cumulative_dedup_saved_bytes: 0,
            gc_cycle_counter: 0,
            link_revision_counter: 0,
        })
    }

    pub fn config(&self) -> &CasStoreConfig {
        &self.config
    }

    pub fn get_object(&self, digest: &ContentDigest) -> Option<&CasObjectRecord> {
        self.objects.get(digest)
    }

    pub fn get_quarantine(&self, digest: &ContentDigest) -> Option<&QuarantineRecord> {
        self.quarantine.get(digest)
    }

    pub fn ingest_object(
        &mut self,
        kind: AssetKind,
        payload: Vec<u8>,
        now_ms: u64,
    ) -> Result<IngestReceipt, CasStoreError> {
        kind.validate()?;
        if payload.is_empty() {
            return Err(CasStoreError::EmptyPayload);
        }
        let byte_len = payload.len() as u64;
        if byte_len > self.config.max_object_bytes {
            return Err(CasStoreError::ObjectTooLarge {
                byte_len,
                max_allowed: self.config.max_object_bytes,
            });
        }

        let digest = ContentDigest::compute(&payload);
        if self.quarantine.contains_key(&digest) {
            return Err(CasStoreError::ObjectQuarantined { digest });
        }

        if let Some(source_digest) = kind.source_dependency()
            && self.config.enforce_waveform_source_exists
            && !self.objects.contains_key(&source_digest)
        {
            return Err(CasStoreError::MissingSourceDependency {
                chunk_digest: digest,
                source_digest,
            });
        }

        if let Some(existing) = self.objects.get_mut(&digest) {
            if self.config.strict_kind_dedup && existing.kind.tag() != kind.tag() {
                return Err(CasStoreError::DigestKindConflict {
                    digest,
                    existing_kind: existing.kind.tag(),
                    incoming_kind: kind.tag(),
                });
            }
            existing.last_accessed_at_ms = now_ms;
            let resurrected = existing.orphaned_since_ms.take().is_some();
            self.cumulative_dedup_hits = self.cumulative_dedup_hits.saturating_add(1);
            self.cumulative_dedup_saved_bytes =
                self.cumulative_dedup_saved_bytes.saturating_add(byte_len);
            return Ok(IngestReceipt {
                digest,
                shard_path: digest.shard_path(),
                byte_len,
                deduplicated: true,
                resurrected_from_orphan: resurrected,
            });
        }

        let projected_total = self.total_physical_bytes.saturating_add(byte_len);
        if projected_total > self.config.max_total_bytes {
            return Err(CasStoreError::StoreCapacityExceeded {
                requested_bytes: byte_len,
                used_bytes: self.total_physical_bytes,
                capacity_bytes: self.config.max_total_bytes,
            });
        }

        let record = CasObjectRecord {
            digest,
            kind,
            byte_len,
            payload,
            created_at_ms: now_ms,
            last_accessed_at_ms: now_ms,
            last_verified_at_ms: Some(now_ms),
            orphaned_since_ms: Some(now_ms),
            pinned_reasons: BTreeSet::new(),
            ref_count: 0,
        };
        self.objects.insert(digest, record);
        self.total_physical_bytes = projected_total;

        Ok(IngestReceipt {
            digest,
            shard_path: digest.shard_path(),
            byte_len,
            deduplicated: false,
            resurrected_from_orphan: false,
        })
    }

    pub fn pin_object(
        &mut self,
        digest: &ContentDigest,
        reason: &str,
        now_ms: u64,
    ) -> Result<bool, CasStoreError> {
        let trimmed = reason.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidIdentifier {
                field: "固定原因".to_string(),
                reason: "不能为空字符串".to_string(),
            });
        }
        if self.quarantine.contains_key(digest) {
            return Err(CasStoreError::ObjectQuarantined { digest: *digest });
        }
        let record = self
            .objects
            .get_mut(digest)
            .ok_or(CasStoreError::ObjectNotFound { digest: *digest })?;
        record.last_accessed_at_ms = now_ms;
        record.orphaned_since_ms = None;
        Ok(record.pinned_reasons.insert(trimmed.to_string()))
    }

    pub fn unpin_object(
        &mut self,
        digest: &ContentDigest,
        reason: &str,
        now_ms: u64,
    ) -> Result<bool, CasStoreError> {
        let record = self
            .objects
            .get_mut(digest)
            .ok_or(CasStoreError::ObjectNotFound { digest: *digest })?;
        let removed = record.pinned_reasons.remove(reason.trim());
        if record.ref_count == 0 && record.pinned_reasons.is_empty() {
            record.orphaned_since_ms = Some(now_ms);
        }
        Ok(removed)
    }

    pub fn link_project_asset(
        &mut self,
        project_id: ProjectId,
        logical_path: LogicalAssetPath,
        digest: ContentDigest,
        now_ms: u64,
    ) -> Result<LinkReceipt, CasStoreError> {
        if self.quarantine.contains_key(&digest) {
            return Err(CasStoreError::ObjectQuarantined { digest });
        }
        if !self.objects.contains_key(&digest) {
            return Err(CasStoreError::ObjectNotFound { digest });
        }

        let previous_digest = self
            .project_links
            .get(&project_id)
            .and_then(|map| map.get(&logical_path))
            .map(|link| link.digest);

        if previous_digest == Some(digest) {
            let revision = self
                .project_links
                .get(&project_id)
                .and_then(|map| map.get(&logical_path))
                .map(|link| link.revision)
                .map_or(0, |v| v);
            let new_ref_count = if let Some(obj) = self.objects.get_mut(&digest) {
                obj.last_accessed_at_ms = now_ms;
                obj.orphaned_since_ms = None;
                obj.ref_count
            } else {
                0
            };
            return Ok(LinkReceipt {
                project_id,
                logical_path,
                digest,
                previous_digest,
                new_ref_count,
                revision,
            });
        }

        if let Some(old_digest) = previous_digest {
            self.decrement_ref_count(&old_digest, now_ms);
        }

        self.link_revision_counter = self.link_revision_counter.saturating_add(1);
        let revision = self.link_revision_counter;

        let link = ProjectHardLink {
            project_id: project_id.clone(),
            logical_path: logical_path.clone(),
            digest,
            linked_at_ms: now_ms,
            revision,
        };
        self.project_links
            .entry(project_id.clone())
            .or_default()
            .insert(logical_path.clone(), link);

        let new_ref_count = if let Some(obj) = self.objects.get_mut(&digest) {
            obj.ref_count = obj.ref_count.saturating_add(1);
            obj.last_accessed_at_ms = now_ms;
            obj.orphaned_since_ms = None;
            obj.ref_count
        } else {
            0
        };

        Ok(LinkReceipt {
            project_id,
            logical_path,
            digest,
            previous_digest,
            new_ref_count,
            revision,
        })
    }

    pub fn unlink_project_asset(
        &mut self,
        project_id: &ProjectId,
        logical_path: &LogicalAssetPath,
        now_ms: u64,
    ) -> Result<ContentDigest, CasStoreError> {
        let links = self.project_links.get_mut(project_id).ok_or_else(|| {
            CasStoreError::ProjectNotFound {
                project_id: project_id.clone(),
            }
        })?;
        let removed =
            links
                .remove(logical_path)
                .ok_or_else(|| CasStoreError::HardLinkNotFound {
                    project_id: project_id.clone(),
                    logical_path: logical_path.clone(),
                })?;
        if links.is_empty() {
            self.project_links.remove(project_id);
        }
        self.decrement_ref_count(&removed.digest, now_ms);
        Ok(removed.digest)
    }

    pub fn unlink_entire_project(
        &mut self,
        project_id: &ProjectId,
        now_ms: u64,
    ) -> Result<usize, CasStoreError> {
        let removed_map = self.project_links.remove(project_id).ok_or_else(|| {
            CasStoreError::ProjectNotFound {
                project_id: project_id.clone(),
            }
        })?;
        let count = removed_map.len();
        for link in removed_map.values() {
            self.decrement_ref_count(&link.digest, now_ms);
        }
        Ok(count)
    }

    pub fn project_links(
        &self,
        project_id: &ProjectId,
    ) -> Option<&BTreeMap<LogicalAssetPath, ProjectHardLink>> {
        self.project_links.get(project_id)
    }

    pub fn projects_referencing(&self, digest: &ContentDigest) -> BTreeSet<ProjectId> {
        let mut out = BTreeSet::new();
        for (pid, links) in &self.project_links {
            if links.values().any(|link| &link.digest == digest) {
                out.insert(pid.clone());
            }
        }
        out
    }

    pub fn snapshot_project_manifest(
        &mut self,
        project_id: &ProjectId,
        now_ms: u64,
        register_protection: bool,
    ) -> Result<ProjectAssetManifest, CasStoreError> {
        let links =
            self.project_links
                .get(project_id)
                .ok_or_else(|| CasStoreError::ProjectNotFound {
                    project_id: project_id.clone(),
                })?;
        let mut entries = BTreeMap::new();
        for (path, link) in links {
            let obj = self
                .objects
                .get(&link.digest)
                .ok_or(CasStoreError::ObjectNotFound {
                    digest: link.digest,
                })?;
            entries.insert(
                path.clone(),
                ManifestEntry {
                    digest: obj.digest,
                    kind: obj.kind.clone(),
                    byte_len: obj.byte_len,
                },
            );
        }

        let next_version = self
            .project_manifest_versions
            .get(project_id)
            .copied()
            .map_or(0, |v| v)
            .saturating_add(1);
        self.project_manifest_versions
            .insert(project_id.clone(), next_version);

        let manifest_digest =
            ProjectAssetManifest::compute_canonical_digest(project_id, next_version, &entries);
        let manifest = ProjectAssetManifest {
            project_id: project_id.clone(),
            manifest_version: next_version,
            created_at_ms: now_ms,
            entries,
            manifest_digest,
        };

        if register_protection {
            self.registered_manifests
                .insert((project_id.clone(), next_version), manifest.clone());
        }
        Ok(manifest)
    }

    pub fn unregister_manifest(&mut self, project_id: &ProjectId, manifest_version: u64) -> bool {
        self.registered_manifests
            .remove(&(project_id.clone(), manifest_version))
            .is_some()
    }

    pub fn verify_manifest_integrity(
        &self,
        manifest: &ProjectAssetManifest,
    ) -> Result<(), CasStoreError> {
        let recomputed = ProjectAssetManifest::compute_canonical_digest(
            &manifest.project_id,
            manifest.manifest_version,
            &manifest.entries,
        );
        if recomputed != manifest.manifest_digest {
            return Err(CasStoreError::ManifestIntegrityFailed {
                project_id: manifest.project_id.clone(),
                reason: format!(
                    "清单摘要不匹配：记录值 {}，实际计算值 {}",
                    manifest.manifest_digest.short_hex(),
                    recomputed.short_hex()
                ),
            });
        }

        for (path, entry) in &manifest.entries {
            if self.quarantine.contains_key(&entry.digest) {
                return Err(CasStoreError::ManifestIntegrityFailed {
                    project_id: manifest.project_id.clone(),
                    reason: format!(
                        "逻辑路径 {} 指向的对象 {} 处于隔离区",
                        path,
                        entry.digest.short_hex()
                    ),
                });
            }
            let Some(obj) = self.objects.get(&entry.digest) else {
                return Err(CasStoreError::ManifestIntegrityFailed {
                    project_id: manifest.project_id.clone(),
                    reason: format!(
                        "逻辑路径 {} 指向的对象 {} 在存储中缺失",
                        path,
                        entry.digest.short_hex()
                    ),
                });
            };
            if obj.byte_len != entry.byte_len {
                return Err(CasStoreError::ManifestIntegrityFailed {
                    project_id: manifest.project_id.clone(),
                    reason: format!(
                        "逻辑路径 {} 指向的对象 {} 字节长度不一致（清单 {}，存储 {}）",
                        path,
                        entry.digest.short_hex(),
                        entry.byte_len,
                        obj.byte_len
                    ),
                });
            }
            if obj.kind.tag() != entry.kind.tag() {
                return Err(CasStoreError::ManifestIntegrityFailed {
                    project_id: manifest.project_id.clone(),
                    reason: format!(
                        "逻辑路径 {} 指向的对象 {} 类型不一致（清单{}，存储{}）",
                        path,
                        entry.digest.short_hex(),
                        entry.kind.tag().label_zh(),
                        obj.kind.tag().label_zh()
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn restore_project_from_manifest(
        &mut self,
        manifest: &ProjectAssetManifest,
        now_ms: u64,
    ) -> Result<usize, CasStoreError> {
        self.verify_manifest_integrity(manifest)?;
        if self.project_links.contains_key(&manifest.project_id) {
            let _ = self.unlink_entire_project(&manifest.project_id, now_ms)?;
        }
        let mut restored = 0usize;
        for (path, entry) in &manifest.entries {
            let _ = self.link_project_asset(
                manifest.project_id.clone(),
                path.clone(),
                entry.digest,
                now_ms,
            )?;
            restored = restored.saturating_add(1);
        }
        Ok(restored)
    }

    pub fn mark_reachable(&mut self, now_ms: u64, policy: &GcPolicy) -> GcMarkReport {
        let actual_refs = self.compute_actual_ref_counts();
        let mut refcount_repaired = BTreeMap::new();
        for (digest, obj) in &mut self.objects {
            let actual = actual_refs.get(digest).copied().map_or(0, |v| v);
            if obj.ref_count != actual {
                refcount_repaired.insert(*digest, (obj.ref_count, actual));
                obj.ref_count = actual;
            }
        }

        let (reachable_digests, _manifest_protected) = self.compute_reachable_set(policy);
        let mut unreachable_digests = BTreeSet::new();
        let mut newly_marked_orphans = BTreeSet::new();
        let mut resurrected_objects = BTreeSet::new();

        for (digest, obj) in &mut self.objects {
            if reachable_digests.contains(digest) {
                if obj.orphaned_since_ms.take().is_some() {
                    resurrected_objects.insert(*digest);
                }
            } else {
                unreachable_digests.insert(*digest);
                if obj.orphaned_since_ms.is_none() {
                    obj.orphaned_since_ms = Some(now_ms);
                    newly_marked_orphans.insert(*digest);
                }
            }
        }

        GcMarkReport {
            reachable_digests,
            unreachable_digests,
            newly_marked_orphans,
            resurrected_objects,
            refcount_repaired,
        }
    }

    pub fn plan_sweep(&self, now_ms: u64, policy: &GcPolicy) -> GcPlan {
        let (reachable, manifest_protected) = self.compute_reachable_set(policy);
        let mut pinned_protected = BTreeSet::new();
        let mut grace_protected = BTreeSet::new();
        let mut eligible: Vec<(u64, ContentDigest, u64)> = Vec::new();

        for (digest, obj) in &self.objects {
            if obj.is_pinned() {
                pinned_protected.insert(*digest);
                continue;
            }
            if reachable.contains(digest) {
                continue;
            }
            let orphan_ts = obj.orphaned_since_ms.map_or(now_ms, |v| v);
            let effective_grace = policy.effective_grace_ms(obj.kind.tag());
            let protected_by_grace = if policy.force_bypass_grace {
                false
            } else if now_ms < orphan_ts {
                true
            } else {
                now_ms.saturating_sub(orphan_ts) < effective_grace
            };
            if protected_by_grace {
                grace_protected.insert(*digest);
            } else {
                eligible.push((orphan_ts, *digest, obj.byte_len));
            }
        }

        eligible.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut sweep_candidates = Vec::new();
        let mut deferred_by_budget = BTreeSet::new();
        let mut reclaimable_bytes = 0u64;

        for (_ts, digest, byte_len) in eligible {
            let within_count = sweep_candidates.len() < policy.max_sweep_objects_per_cycle;
            let within_bytes =
                reclaimable_bytes.saturating_add(byte_len) <= policy.max_sweep_bytes_per_cycle;
            if within_count && within_bytes {
                sweep_candidates.push(digest);
                reclaimable_bytes = reclaimable_bytes.saturating_add(byte_len);
            } else {
                deferred_by_budget.insert(digest);
            }
        }

        GcPlan {
            sweep_candidates,
            grace_protected,
            pinned_protected,
            manifest_protected,
            deferred_by_budget,
            reclaimable_bytes,
        }
    }

    pub fn execute_sweep(&mut self, now_ms: u64, policy: &GcPolicy) -> GcSweepReport {
        let mark_report = self.mark_reachable(now_ms, policy);
        let plan = self.plan_sweep(now_ms, policy);

        let mut swept_digests = Vec::new();
        let mut reclaimed_bytes = 0u64;

        for digest in &plan.sweep_candidates {
            if let Some(removed) = self.objects.remove(digest) {
                self.total_physical_bytes =
                    self.total_physical_bytes.saturating_sub(removed.byte_len);
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.byte_len);
                swept_digests.push(*digest);
            }
        }

        self.gc_cycle_counter = self.gc_cycle_counter.saturating_add(1);

        GcSweepReport {
            cycle_id: self.gc_cycle_counter,
            executed_at_ms: now_ms,
            mark_report,
            swept_digests,
            reclaimed_bytes,
            grace_protected_count: plan.grace_protected.len(),
            pinned_protected_count: plan.pinned_protected.len(),
            deferred_by_budget_count: plan.deferred_by_budget.len(),
        }
    }

    pub fn verify_object(
        &mut self,
        digest: &ContentDigest,
        now_ms: u64,
    ) -> Result<Vec<IntegrityIssue>, CasStoreError> {
        let actual_refs = self.compute_actual_ref_counts();
        let obj = self
            .objects
            .get_mut(digest)
            .ok_or(CasStoreError::ObjectNotFound { digest: *digest })?;
        let mut issues = Vec::new();

        let actual_len = obj.payload.len() as u64;
        if actual_len != obj.byte_len {
            issues.push(IntegrityIssue::ByteLengthMismatch {
                digest: *digest,
                recorded_len: obj.byte_len,
                actual_len,
            });
        }

        let actual_digest = ContentDigest::compute(&obj.payload);
        if actual_digest != *digest {
            issues.push(IntegrityIssue::PayloadDigestMismatch {
                digest: *digest,
                actual_digest,
            });
        }

        let actual_ref_count = actual_refs.get(digest).copied().map_or(0, |v| v);
        if obj.ref_count != actual_ref_count {
            issues.push(IntegrityIssue::RefCountDrift {
                digest: *digest,
                recorded_ref_count: obj.ref_count,
                actual_ref_count,
            });
        }

        obj.last_verified_at_ms = Some(now_ms);
        Ok(issues)
    }

    pub fn scrub_store(&mut self, mode: ScrubMode, now_ms: u64) -> IntegrityReport {
        let actual_refs = self.compute_actual_ref_counts();
        let mut issues = Vec::new();

        let target_digests: Vec<ContentDigest> = match mode {
            ScrubMode::Full => self.objects.keys().copied().collect(),
            ScrubMode::Incremental { max_objects } => {
                let mut ordered: Vec<(u64, ContentDigest)> = self
                    .objects
                    .iter()
                    .map(|(d, o)| (o.last_verified_at_ms.map_or(0, |v| v), *d))
                    .collect();
                ordered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                ordered
                    .into_iter()
                    .take(max_objects)
                    .map(|(_, d)| d)
                    .collect()
            }
        };

        let existing_keys: BTreeSet<ContentDigest> = self.objects.keys().copied().collect();
        let mut bytes_verified = 0u64;

        for digest in &target_digests {
            if let Some(obj) = self.objects.get_mut(digest) {
                let actual_len = obj.payload.len() as u64;
                bytes_verified = bytes_verified.saturating_add(actual_len);
                if actual_len != obj.byte_len {
                    issues.push(IntegrityIssue::ByteLengthMismatch {
                        digest: *digest,
                        recorded_len: obj.byte_len,
                        actual_len,
                    });
                }
                let actual_digest = ContentDigest::compute(&obj.payload);
                if actual_digest != *digest {
                    issues.push(IntegrityIssue::PayloadDigestMismatch {
                        digest: *digest,
                        actual_digest,
                    });
                }
                let actual_ref_count = actual_refs.get(digest).copied().map_or(0, |v| v);
                if obj.ref_count != actual_ref_count {
                    issues.push(IntegrityIssue::RefCountDrift {
                        digest: *digest,
                        recorded_ref_count: obj.ref_count,
                        actual_ref_count,
                    });
                }
                if let Some(source_digest) = obj.kind.source_dependency()
                    && !existing_keys.contains(&source_digest)
                {
                    issues.push(IntegrityIssue::DanglingWaveformSource {
                        chunk_digest: *digest,
                        missing_source_digest: source_digest,
                    });
                }
                obj.last_verified_at_ms = Some(now_ms);
            }
        }

        if matches!(mode, ScrubMode::Full) {
            for (project_id, links) in &self.project_links {
                for (path, link) in links {
                    if !existing_keys.contains(&link.digest) {
                        issues.push(IntegrityIssue::DanglingHardLink {
                            project_id: project_id.clone(),
                            logical_path: path.clone(),
                            missing_digest: link.digest,
                        });
                    }
                }
            }
            for ((project_id, version), manifest) in &self.registered_manifests {
                for entry in manifest.entries.values() {
                    if !existing_keys.contains(&entry.digest) {
                        issues.push(IntegrityIssue::DanglingManifestObject {
                            project_id: project_id.clone(),
                            manifest_version: *version,
                            missing_digest: entry.digest,
                        });
                    }
                }
            }
        }

        IntegrityReport {
            checked_at_ms: now_ms,
            objects_verified: target_digests.len(),
            bytes_verified,
            issues,
        }
    }

    pub fn quarantine_corrupted_object(
        &mut self,
        digest: &ContentDigest,
        reason: &str,
        now_ms: u64,
    ) -> Result<QuarantineRecord, CasStoreError> {
        let trimmed = reason.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidIdentifier {
                field: "隔离原因".to_string(),
                reason: "不能为空字符串".to_string(),
            });
        }
        let affected_projects = self.projects_referencing(digest);
        let removed = self
            .objects
            .remove(digest)
            .ok_or(CasStoreError::ObjectNotFound { digest: *digest })?;
        self.total_physical_bytes = self.total_physical_bytes.saturating_sub(removed.byte_len);

        let record = QuarantineRecord {
            digest: *digest,
            kind: removed.kind,
            byte_len: removed.byte_len,
            quarantined_at_ms: now_ms,
            reason: trimmed.to_string(),
            affected_projects,
            ref_count_at_quarantine: removed.ref_count,
        };
        self.quarantine.insert(*digest, record.clone());
        Ok(record)
    }

    pub fn repair_quarantined_object(
        &mut self,
        digest: &ContentDigest,
        replacement_payload: Vec<u8>,
        now_ms: u64,
    ) -> Result<(), CasStoreError> {
        let q = self
            .quarantine
            .get(digest)
            .ok_or(CasStoreError::ObjectNotQuarantined { digest: *digest })?;
        let actual_digest = ContentDigest::compute(&replacement_payload);
        if actual_digest != *digest {
            return Err(CasStoreError::RepairDigestMismatch {
                target_digest: *digest,
                actual_digest,
            });
        }
        let byte_len = replacement_payload.len() as u64;
        let projected_total = self.total_physical_bytes.saturating_add(byte_len);
        if projected_total > self.config.max_total_bytes {
            return Err(CasStoreError::StoreCapacityExceeded {
                requested_bytes: byte_len,
                used_bytes: self.total_physical_bytes,
                capacity_bytes: self.config.max_total_bytes,
            });
        }

        let kind = q.kind.clone();
        let actual_refs = self.compute_actual_ref_counts();
        let live_ref_count = actual_refs.get(digest).copied().map_or(0, |v| v);
        let orphaned_since_ms = if live_ref_count == 0 {
            Some(now_ms)
        } else {
            None
        };

        self.quarantine.remove(digest);
        self.objects.insert(
            *digest,
            CasObjectRecord {
                digest: *digest,
                kind,
                byte_len,
                payload: replacement_payload,
                created_at_ms: now_ms,
                last_accessed_at_ms: now_ms,
                last_verified_at_ms: Some(now_ms),
                orphaned_since_ms,
                pinned_reasons: BTreeSet::new(),
                ref_count: live_ref_count,
            },
        );
        self.total_physical_bytes = projected_total;
        Ok(())
    }

    pub fn stats(&self) -> CasStorageStats {
        let mut per_kind: BTreeMap<AssetKindTag, KindStorageStats> = BTreeMap::new();
        let mut pinned_object_count = 0usize;
        let mut orphaned_object_count = 0usize;

        for obj in self.objects.values() {
            if obj.is_pinned() {
                pinned_object_count = pinned_object_count.saturating_add(1);
            }
            if obj.is_orphaned() {
                orphaned_object_count = orphaned_object_count.saturating_add(1);
            }
            let entry = per_kind
                .entry(obj.kind.tag())
                .or_insert_with(|| KindStorageStats {
                    unique_objects: 0,
                    physical_bytes: 0,
                    logical_links: 0,
                    logical_bytes: 0,
                });
            entry.unique_objects = entry.unique_objects.saturating_add(1);
            entry.physical_bytes = entry.physical_bytes.saturating_add(obj.byte_len);
        }

        let mut total_logical_links = 0usize;
        let mut total_logical_bytes = 0u64;
        for links in self.project_links.values() {
            for link in links.values() {
                total_logical_links = total_logical_links.saturating_add(1);
                if let Some(obj) = self.objects.get(&link.digest) {
                    total_logical_bytes = total_logical_bytes.saturating_add(obj.byte_len);
                    let entry =
                        per_kind
                            .entry(obj.kind.tag())
                            .or_insert_with(|| KindStorageStats {
                                unique_objects: 0,
                                physical_bytes: 0,
                                logical_links: 0,
                                logical_bytes: 0,
                            });
                    entry.logical_links = entry.logical_links.saturating_add(1);
                    entry.logical_bytes = entry.logical_bytes.saturating_add(obj.byte_len);
                }
            }
        }

        let dedup_saved_bytes_current =
            total_logical_bytes.saturating_sub(self.total_physical_bytes);

        CasStorageStats {
            unique_object_count: self.objects.len(),
            total_physical_bytes: self.total_physical_bytes,
            total_logical_links,
            total_logical_bytes,
            dedup_saved_bytes_current,
            cumulative_dedup_hits: self.cumulative_dedup_hits,
            cumulative_dedup_saved_bytes: self.cumulative_dedup_saved_bytes,
            pinned_object_count,
            orphaned_object_count,
            quarantined_object_count: self.quarantine.len(),
            registered_manifest_count: self.registered_manifests.len(),
            per_kind,
        }
    }

    pub fn state_fingerprint(&self) -> ContentDigest {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"UNBOUND_DAW_CAS_STATE_V1");
        buf.extend_from_slice(&(self.objects.len() as u64).to_le_bytes());
        for (digest, obj) in &self.objects {
            buf.extend_from_slice(digest.as_bytes());
            buf.extend_from_slice(&obj.byte_len.to_le_bytes());
            buf.extend_from_slice(&(obj.ref_count as u64).to_le_bytes());
            obj.kind.write_canonical_bytes(&mut buf);
        }
        buf.extend_from_slice(&(self.project_links.len() as u64).to_le_bytes());
        for (pid, links) in &self.project_links {
            let pbytes = pid.as_str().as_bytes();
            buf.extend_from_slice(&(pbytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(pbytes);
            buf.extend_from_slice(&(links.len() as u64).to_le_bytes());
            for (path, link) in links {
                let lbytes = path.as_str().as_bytes();
                buf.extend_from_slice(&(lbytes.len() as u32).to_le_bytes());
                buf.extend_from_slice(lbytes);
                buf.extend_from_slice(link.digest.as_bytes());
            }
        }
        ContentDigest::compute(&buf)
    }

    pub fn render_diagnostic_summary_zh(&self) -> String {
        let stats = self.stats();
        let fp = self.state_fingerprint();
        format!(
            "内容寻址存储状态：唯一对象 {} 个，物理占用 {} 字节，逻辑硬链接 {} 条，逻辑总计 {} 字节，当前去重节省 {} 字节（{} bps），固定保护 {} 个，孤儿待回收 {} 个，隔离损坏 {} 个，状态指纹 {}",
            stats.unique_object_count,
            stats.total_physical_bytes,
            stats.total_logical_links,
            stats.total_logical_bytes,
            stats.dedup_saved_bytes_current,
            stats.dedup_savings_bps(),
            stats.pinned_object_count,
            stats.orphaned_object_count,
            stats.quarantined_object_count,
            fp.short_hex()
        )
    }

    fn decrement_ref_count(&mut self, digest: &ContentDigest, now_ms: u64) {
        if let Some(obj) = self.objects.get_mut(digest) {
            obj.ref_count = obj.ref_count.saturating_sub(1);
            if obj.ref_count == 0 && obj.pinned_reasons.is_empty() {
                obj.orphaned_since_ms = Some(now_ms);
            }
        }
    }

    fn compute_actual_ref_counts(&self) -> BTreeMap<ContentDigest, usize> {
        let mut counts = BTreeMap::new();
        for links in self.project_links.values() {
            for link in links.values() {
                let entry = counts.entry(link.digest).or_insert(0usize);
                *entry = entry.saturating_add(1);
            }
        }
        counts
    }

    fn compute_reachable_set(
        &self,
        policy: &GcPolicy,
    ) -> (BTreeSet<ContentDigest>, BTreeSet<ContentDigest>) {
        let mut reachable = BTreeSet::new();
        let mut manifest_protected = BTreeSet::new();

        for links in self.project_links.values() {
            for link in links.values() {
                if self.objects.contains_key(&link.digest) {
                    reachable.insert(link.digest);
                }
            }
        }

        for (digest, obj) in &self.objects {
            if obj.is_pinned() {
                reachable.insert(*digest);
            }
        }

        if policy.protect_registered_manifests {
            for manifest in self.registered_manifests.values() {
                for entry in manifest.entries.values() {
                    if self.objects.contains_key(&entry.digest) {
                        reachable.insert(entry.digest);
                        manifest_protected.insert(entry.digest);
                    }
                }
            }
        }

        let mut frontier: Vec<ContentDigest> = reachable.iter().copied().collect();
        while let Some(current) = frontier.pop() {
            if let Some(obj) = self.objects.get(&current)
                && let Some(source_digest) = obj.kind.source_dependency()
                && self.objects.contains_key(&source_digest)
                && reachable.insert(source_digest)
            {
                frontier.push(source_digest);
            }
        }

        if policy.retain_waveform_cache_for_live_audio {
            let mut derived_chunks = Vec::new();
            for (digest, obj) in &self.objects {
                if let Some(source_digest) = obj.kind.source_dependency()
                    && reachable.contains(&source_digest)
                {
                    derived_chunks.push(*digest);
                }
            }
            for chunk_digest in derived_chunks {
                reachable.insert(chunk_digest);
            }
        }

        (reachable, manifest_protected)
    }

    #[cfg(test)]
    pub(crate) fn corrupt_payload_for_test(&mut self, digest: &ContentDigest, byte_index: usize) {
        if let Some(obj) = self.objects.get_mut(digest)
            && byte_index < obj.payload.len()
        {
            obj.payload[byte_index] ^= 0xff;
        }
    }

    #[cfg(test)]
    pub(crate) fn force_ref_count_drift_for_test(
        &mut self,
        digest: &ContentDigest,
        bad_count: usize,
    ) {
        if let Some(obj) = self.objects.get_mut(digest) {
            obj.ref_count = bad_count;
        }
    }
}
