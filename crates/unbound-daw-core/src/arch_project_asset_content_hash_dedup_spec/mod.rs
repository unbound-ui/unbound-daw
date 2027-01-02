use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SAMPLE_WINDOW_BYTES: usize = 64;
const MAX_AUDIO_CHANNELS: u16 = 64;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const SHA256_INIT_STATE: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
const SHA256_ROUND_KEYS: [u32; 64] = [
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct ContentDigest([u8; 32]);

impl ContentDigest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn from_hex(hex: &str) -> Result<Self, AssetDedupError> {
        let raw = hex.as_bytes();
        if raw.len() != 64 {
            return Err(AssetDedupError::InvalidDigestHex {
                input: hex.to_string(),
            });
        }
        let mut out = [0u8; 32];
        for idx in 0..32 {
            let hi = decode_hex_nibble(raw[idx * 2]).ok_or_else(|| {
                AssetDedupError::InvalidDigestHex {
                    input: hex.to_string(),
                }
            })?;
            let lo = decode_hex_nibble(raw[idx * 2 + 1]).ok_or_else(|| {
                AssetDedupError::InvalidDigestHex {
                    input: hex.to_string(),
                }
            })?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    pub fn to_hex(&self) -> String {
        const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";
        let mut buf = String::with_capacity(64);
        for byte in self.0 {
            buf.push(HEX_CHARS[(byte >> 4) as usize] as char);
            buf.push(HEX_CHARS[(byte & 0x0f) as usize] as char);
        }
        buf
    }

    pub fn short_hex(&self) -> String {
        let full = self.to_hex();
        full.chars().take(12).collect()
    }

    pub fn compute_sha256(data: &[u8]) -> Self {
        let mut hasher = Sha256State::new();
        hasher.update(data);
        Self(hasher.finalize())
    }

    pub fn compute_audio_fingerprint(payload: &[u8], format: &AudioAssetFormat) -> Self {
        let mut hasher = Sha256State::new();
        hasher.update(b"unbound-daw-audio-asset-v1\0");
        hasher.update(&format.sample_rate_hz.to_le_bytes());
        hasher.update(&format.channels.to_le_bytes());
        hasher.update(&format.bit_depth.to_le_bytes());
        hasher.update(&format.frame_count.to_le_bytes());
        hasher.update(&[format.encoding.tag_byte()]);
        hasher.update(&(payload.len() as u64).to_le_bytes());
        hasher.update(payload);
        Self(hasher.finalize())
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

struct Sha256State {
    state: [u32; 8],
    block: [u8; 64],
    block_len: usize,
    total_bytes: u64,
}

impl Sha256State {
    fn new() -> Self {
        Self {
            state: SHA256_INIT_STATE,
            block: [0u8; 64],
            block_len: 0,
            total_bytes: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.total_bytes = self.total_bytes.saturating_add(data.len() as u64);
        let mut offset = 0usize;
        if self.block_len > 0 {
            let need = 64 - self.block_len;
            let take = need.min(data.len());
            self.block[self.block_len..self.block_len + take].copy_from_slice(&data[..take]);
            self.block_len += take;
            offset += take;
            if self.block_len == 64 {
                let block_copy = self.block;
                self.compress(&block_copy);
                self.block_len = 0;
            }
        }
        while offset + 64 <= data.len() {
            let mut chunk = [0u8; 64];
            chunk.copy_from_slice(&data[offset..offset + 64]);
            self.compress(&chunk);
            offset += 64;
        }
        if offset < data.len() {
            let rem = data.len() - offset;
            self.block[..rem].copy_from_slice(&data[offset..]);
            self.block_len = rem;
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.block[self.block_len] = 0x80;
        self.block_len += 1;
        if self.block_len > 56 {
            for b in &mut self.block[self.block_len..64] {
                *b = 0;
            }
            let block_copy = self.block;
            self.compress(&block_copy);
            self.block = [0u8; 64];
            self.block_len = 0;
        }
        for b in &mut self.block[self.block_len..56] {
            *b = 0;
        }
        self.block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let final_block = self.block;
        self.compress(&final_block);

        let mut out = [0u8; 32];
        for (idx, word) in self.state.iter().enumerate() {
            out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, chunk: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_ROUND_KEYS[i])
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

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn extract_sample_windows(payload: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let head_len = payload.len().min(SAMPLE_WINDOW_BYTES);
    let head = payload[..head_len].to_vec();
    let tail_start = payload.len().saturating_sub(SAMPLE_WINDOW_BYTES);
    let tail = payload[tail_start..].to_vec();
    (head, tail)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AudioSampleEncoding {
    Pcm16Le,
    Pcm24Le,
    Float32Le,
    FlacLossless,
    OggVorbis,
}

impl AudioSampleEncoding {
    pub fn tag_byte(self) -> u8 {
        match self {
            Self::Pcm16Le => 1,
            Self::Pcm24Le => 2,
            Self::Float32Le => 3,
            Self::FlacLossless => 4,
            Self::OggVorbis => 5,
        }
    }

    pub fn display_label_zh(self) -> &'static str {
        match self {
            Self::Pcm16Le => "16位线性PCM",
            Self::Pcm24Le => "24位线性PCM",
            Self::Float32Le => "32位浮点PCM",
            Self::FlacLossless => "FLAC无损压缩",
            Self::OggVorbis => "OggVorbis有损压缩",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AudioAssetFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub frame_count: u64,
    pub encoding: AudioSampleEncoding,
}

impl AudioAssetFormat {
    pub fn validate(&self) -> Result<(), AssetDedupError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(AssetDedupError::InvalidAudioFormat {
                reason: format!(
                    "采样率 {} Hz 超出允许范围（1 至 {} Hz）",
                    self.sample_rate_hz, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        if self.channels == 0 || self.channels > MAX_AUDIO_CHANNELS {
            return Err(AssetDedupError::InvalidAudioFormat {
                reason: format!(
                    "声道数 {} 超出允许范围（1 至 {} 声道）",
                    self.channels, MAX_AUDIO_CHANNELS
                ),
            });
        }
        let valid_depth = matches!(self.bit_depth, 8 | 16 | 24 | 32 | 64);
        if !valid_depth {
            return Err(AssetDedupError::InvalidAudioFormat {
                reason: format!("位深 {} 不受支持，仅支持 8/16/24/32/64 位", self.bit_depth),
            });
        }
        if self.frame_count == 0 {
            return Err(AssetDedupError::InvalidAudioFormat {
                reason: "音频总帧数不能为 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CollisionCheckPolicy {
    DigestOnly,
    SizeAndFormatMatch,
    StrictByteSampleMatch,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoredAssetBlob {
    pub digest: ContentDigest,
    pub byte_size: u64,
    pub format: AudioAssetFormat,
    pub head_sample_bytes: Vec<u8>,
    pub tail_sample_bytes: Vec<u8>,
    pub registered_epoch: u64,
    pub last_referenced_epoch: u64,
    pub logical_aliases: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssetIngestOutcome {
    InsertedNew {
        digest: ContentDigest,
        byte_size: u64,
    },
    DeduplicatedExisting {
        digest: ContentDigest,
        saved_bytes: u64,
        alias_count: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CollisionAuditReport {
    pub digest: ContentDigest,
    pub passed: bool,
    pub policy_used: CollisionCheckPolicy,
    pub diagnostic_zh: String,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ClipRefId(pub String);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct SnapshotPinId(pub String);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClipReference {
    pub clip_id: ClipRefId,
    pub track_id: String,
    pub digest: ContentDigest,
    pub start_frame: u64,
    pub length_frames: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SnapshotPin {
    pub pin_id: SnapshotPinId,
    pub label: String,
    pub pinned_digests: BTreeSet<ContentDigest>,
    pub created_epoch: u64,
    pub expires_at_epoch: Option<u64>,
}

impl SnapshotPin {
    pub fn is_active_at(&self, current_epoch: u64) -> bool {
        match self.expires_at_epoch {
            None => true,
            Some(limit) => current_epoch < limit,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssetRetentionState {
    ActiveReferenced {
        clip_ref_count: usize,
        active_pin_count: usize,
    },
    PinnedOnly {
        active_pin_count: usize,
    },
    GracePeriodProtected {
        unreferenced_since_epoch: u64,
        remaining_epochs: u64,
    },
    ReclaimableOrphan {
        unreferenced_since_epoch: u64,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcPolicy {
    pub grace_period_epochs: u64,
    pub respect_active_pins: bool,
    pub max_reclaim_bytes_per_pass: Option<u64>,
    pub max_reclaim_objects_per_pass: Option<usize>,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            grace_period_epochs: 3,
            respect_active_pins: true,
            max_reclaim_bytes_per_pass: None,
            max_reclaim_objects_per_pass: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcMarkPhaseReport {
    pub mark_epoch: u64,
    pub store_revision: u64,
    pub marked_live: BTreeSet<ContentDigest>,
    pub marked_grace: BTreeSet<ContentDigest>,
    pub marked_reclaimable: BTreeSet<ContentDigest>,
    pub expired_pins_detected: BTreeSet<SnapshotPinId>,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcSweepPlan {
    pub plan_epoch: u64,
    pub plan_revision: u64,
    pub planned_removals: Vec<ContentDigest>,
    pub deferred_removals: Vec<ContentDigest>,
    pub estimated_reclaim_bytes: u64,
    pub summary_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcSweepExecutionReport {
    pub removed_digests: Vec<ContentDigest>,
    pub reclaimed_bytes: u64,
    pub remaining_asset_count: usize,
    pub new_store_revision: u64,
    pub summary_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetDedupEntryStats {
    pub digest: ContentDigest,
    pub byte_size: u64,
    pub clip_ref_count: usize,
    pub saved_bytes: u64,
    pub encoding_label_zh: &'static str,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PackageDedupAssessment {
    pub logical_clip_count: usize,
    pub logical_total_bytes: u64,
    pub unique_referenced_asset_count: usize,
    pub unique_referenced_bytes: u64,
    pub total_stored_asset_count: usize,
    pub total_stored_bytes: u64,
    pub unreferenced_stored_bytes: u64,
    pub saved_bytes: u64,
    pub dedup_savings_bps: u32,
    pub dedup_ratio_permille: u32,
    pub top_shared_assets: Vec<AssetDedupEntryStats>,
    pub summary_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssetDedupError {
    InvalidDigestHex {
        input: String,
    },
    InvalidAudioFormat {
        reason: String,
    },
    EmptyLogicalPath,
    EmptyIdentifier {
        field: String,
    },
    HashCollisionDetected {
        digest: ContentDigest,
        detail: String,
    },
    AssetNotFound {
        digest: ContentDigest,
    },
    ClipAlreadyBound {
        clip_id: ClipRefId,
    },
    ClipNotFound {
        clip_id: ClipRefId,
    },
    SnapshotPinAlreadyExists {
        pin_id: SnapshotPinId,
    },
    SnapshotPinNotFound {
        pin_id: SnapshotPinId,
    },
    StaleGcMarkRevision {
        expected_revision: u64,
        actual_revision: u64,
    },
    UnsafeSweepTarget {
        digest: ContentDigest,
        reason: String,
    },
}

impl fmt::Display for AssetDedupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDigestHex { input } => {
                write!(
                    f,
                    "无效的 SHA-256 十六进制摘要（需为64位十六进制字符）：{}",
                    input
                )
            }
            Self::InvalidAudioFormat { reason } => {
                write!(f, "音频素材格式校验失败：{}", reason)
            }
            Self::EmptyLogicalPath => {
                write!(f, "音频素材逻辑路径不能为空")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "必填标识符字段不能为空：{}", field)
            }
            Self::HashCollisionDetected { digest, detail } => {
                write!(
                    f,
                    "检测到内容摘要哈希碰撞（摘要 {}）：{}",
                    digest.short_hex(),
                    detail
                )
            }
            Self::AssetNotFound { digest } => {
                write!(f, "内容寻址存储中不存在目标素材：{}", digest.short_hex())
            }
            Self::ClipAlreadyBound { clip_id } => {
                write!(f, "音频片段引用已存在，禁止重复绑定：{}", clip_id.0)
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到指定的音频片段引用：{}", clip_id.0)
            }
            Self::SnapshotPinAlreadyExists { pin_id } => {
                write!(f, "快照固定记录已存在，禁止重复创建：{}", pin_id.0)
            }
            Self::SnapshotPinNotFound { pin_id } => {
                write!(f, "未找到指定的快照固定记录：{}", pin_id.0)
            }
            Self::StaleGcMarkRevision {
                expected_revision,
                actual_revision,
            } => {
                write!(
                    f,
                    "垃圾回收标记代次已过期（期望代次 {}，当前存储代次 {}），请重新执行标记阶段",
                    expected_revision, actual_revision
                )
            }
            Self::UnsafeSweepTarget { digest, reason } => {
                write!(
                    f,
                    "清扫阶段安全复核拦截了素材 {} 的删除请求：{}",
                    digest.short_hex(),
                    reason
                )
            }
        }
    }
}

impl Error for AssetDedupError {}

#[derive(Clone, Debug)]
pub struct ContentAddressedAssetStore {
    blobs: BTreeMap<ContentDigest, StoredAssetBlob>,
    clips: BTreeMap<ClipRefId, ClipReference>,
    digest_to_clips: BTreeMap<ContentDigest, BTreeSet<ClipRefId>>,
    pins: BTreeMap<SnapshotPinId, SnapshotPin>,
    digest_to_pins: BTreeMap<ContentDigest, BTreeSet<SnapshotPinId>>,
    collision_policy: CollisionCheckPolicy,
    mutation_revision: u64,
}

impl ContentAddressedAssetStore {
    pub fn new(collision_policy: CollisionCheckPolicy) -> Self {
        Self {
            blobs: BTreeMap::new(),
            clips: BTreeMap::new(),
            digest_to_clips: BTreeMap::new(),
            pins: BTreeMap::new(),
            digest_to_pins: BTreeMap::new(),
            collision_policy,
            mutation_revision: 0,
        }
    }

    pub fn collision_policy(&self) -> CollisionCheckPolicy {
        self.collision_policy
    }

    pub fn mutation_revision(&self) -> u64 {
        self.mutation_revision
    }

    pub fn get_blob(&self, digest: &ContentDigest) -> Option<&StoredAssetBlob> {
        self.blobs.get(digest)
    }

    pub fn asset_count(&self) -> usize {
        self.blobs.len()
    }

    pub fn ingest_audio_asset(
        &mut self,
        logical_path: &str,
        payload: &[u8],
        format: AudioAssetFormat,
        current_epoch: u64,
    ) -> Result<AssetIngestOutcome, AssetDedupError> {
        format.validate()?;
        let digest = ContentDigest::compute_audio_fingerprint(payload, &format);
        self.ingest_with_explicit_digest(digest, logical_path, payload, format, current_epoch)
    }

    pub fn ingest_with_explicit_digest(
        &mut self,
        digest: ContentDigest,
        logical_path: &str,
        payload: &[u8],
        format: AudioAssetFormat,
        current_epoch: u64,
    ) -> Result<AssetIngestOutcome, AssetDedupError> {
        let trimmed_path = logical_path.trim();
        if trimmed_path.is_empty() {
            return Err(AssetDedupError::EmptyLogicalPath);
        }
        format.validate()?;
        let byte_size = payload.len() as u64;
        let (head_sample_bytes, tail_sample_bytes) = extract_sample_windows(payload);

        if let Some(existing) = self.blobs.get_mut(&digest) {
            let audit = evaluate_collision(
                existing,
                byte_size,
                &format,
                &head_sample_bytes,
                &tail_sample_bytes,
                self.collision_policy,
            );
            if !audit.passed {
                return Err(AssetDedupError::HashCollisionDetected {
                    digest,
                    detail: audit.diagnostic_zh,
                });
            }
            existing.logical_aliases.insert(trimmed_path.to_string());
            if current_epoch > existing.last_referenced_epoch {
                existing.last_referenced_epoch = current_epoch;
            }
            let alias_count = existing.logical_aliases.len();
            self.mutation_revision = self.mutation_revision.saturating_add(1);
            return Ok(AssetIngestOutcome::DeduplicatedExisting {
                digest,
                saved_bytes: byte_size,
                alias_count,
            });
        }

        let mut aliases = BTreeSet::new();
        aliases.insert(trimmed_path.to_string());
        let blob = StoredAssetBlob {
            digest,
            byte_size,
            format,
            head_sample_bytes,
            tail_sample_bytes,
            registered_epoch: current_epoch,
            last_referenced_epoch: current_epoch,
            logical_aliases: aliases,
        };
        self.blobs.insert(digest, blob);
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        Ok(AssetIngestOutcome::InsertedNew { digest, byte_size })
    }

    pub fn verify_collision_integrity(
        &self,
        digest: &ContentDigest,
        payload: &[u8],
        format: &AudioAssetFormat,
    ) -> Result<CollisionAuditReport, AssetDedupError> {
        format.validate()?;
        let Some(existing) = self.blobs.get(digest) else {
            return Err(AssetDedupError::AssetNotFound { digest: *digest });
        };
        let (head, tail) = extract_sample_windows(payload);
        Ok(evaluate_collision(
            existing,
            payload.len() as u64,
            format,
            &head,
            &tail,
            self.collision_policy,
        ))
    }

    pub fn bind_clip_reference(
        &mut self,
        clip_ref: ClipReference,
        current_epoch: u64,
    ) -> Result<usize, AssetDedupError> {
        if clip_ref.clip_id.0.trim().is_empty() {
            return Err(AssetDedupError::EmptyIdentifier {
                field: "clip_id".to_string(),
            });
        }
        if clip_ref.track_id.trim().is_empty() {
            return Err(AssetDedupError::EmptyIdentifier {
                field: "track_id".to_string(),
            });
        }
        if self.clips.contains_key(&clip_ref.clip_id) {
            return Err(AssetDedupError::ClipAlreadyBound {
                clip_id: clip_ref.clip_id,
            });
        }
        let Some(blob) = self.blobs.get_mut(&clip_ref.digest) else {
            return Err(AssetDedupError::AssetNotFound {
                digest: clip_ref.digest,
            });
        };
        if current_epoch > blob.last_referenced_epoch {
            blob.last_referenced_epoch = current_epoch;
        }
        let digest = clip_ref.digest;
        let clip_id = clip_ref.clip_id.clone();
        self.clips.insert(clip_id.clone(), clip_ref);
        let ref_set = self.digest_to_clips.entry(digest).or_default();
        ref_set.insert(clip_id);
        let count = ref_set.len();
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        Ok(count)
    }

    pub fn unbind_clip_reference(
        &mut self,
        clip_id: &ClipRefId,
        current_epoch: u64,
    ) -> Result<usize, AssetDedupError> {
        let Some(removed) = self.clips.remove(clip_id) else {
            return Err(AssetDedupError::ClipNotFound {
                clip_id: clip_id.clone(),
            });
        };
        let remaining = if let Some(ref_set) = self.digest_to_clips.get_mut(&removed.digest) {
            ref_set.remove(clip_id);
            let len = ref_set.len();
            if len == 0 {
                self.digest_to_clips.remove(&removed.digest);
            }
            len
        } else {
            0
        };
        if let Some(blob) = self.blobs.get_mut(&removed.digest) {
            blob.last_referenced_epoch = current_epoch;
        }
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        Ok(remaining)
    }

    pub fn create_snapshot_pin(&mut self, pin: SnapshotPin) -> Result<(), AssetDedupError> {
        if pin.pin_id.0.trim().is_empty() {
            return Err(AssetDedupError::EmptyIdentifier {
                field: "pin_id".to_string(),
            });
        }
        if pin.label.trim().is_empty() {
            return Err(AssetDedupError::EmptyIdentifier {
                field: "label".to_string(),
            });
        }
        if self.pins.contains_key(&pin.pin_id) {
            return Err(AssetDedupError::SnapshotPinAlreadyExists { pin_id: pin.pin_id });
        }
        for digest in &pin.pinned_digests {
            if !self.blobs.contains_key(digest) {
                return Err(AssetDedupError::AssetNotFound { digest: *digest });
            }
        }
        let pin_id = pin.pin_id.clone();
        for digest in &pin.pinned_digests {
            self.digest_to_pins
                .entry(*digest)
                .or_default()
                .insert(pin_id.clone());
        }
        self.pins.insert(pin_id, pin);
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        Ok(())
    }

    pub fn release_snapshot_pin(
        &mut self,
        pin_id: &SnapshotPinId,
        current_epoch: u64,
    ) -> Result<(), AssetDedupError> {
        let Some(removed) = self.pins.remove(pin_id) else {
            return Err(AssetDedupError::SnapshotPinNotFound {
                pin_id: pin_id.clone(),
            });
        };
        for digest in &removed.pinned_digests {
            if let Some(pin_set) = self.digest_to_pins.get_mut(digest) {
                pin_set.remove(pin_id);
                if pin_set.is_empty() {
                    self.digest_to_pins.remove(digest);
                }
            }
            let has_clips = self
                .digest_to_clips
                .get(digest)
                .is_some_and(|s| !s.is_empty());
            if !has_clips {
                if let Some(blob) = self.blobs.get_mut(digest) {
                    blob.last_referenced_epoch = current_epoch;
                }
            }
        }
        self.mutation_revision = self.mutation_revision.saturating_add(1);
        Ok(())
    }

    pub fn purge_expired_pins(&mut self, current_epoch: u64) -> Vec<SnapshotPinId> {
        let expired: Vec<SnapshotPinId> = self
            .pins
            .values()
            .filter(|pin| !pin.is_active_at(current_epoch))
            .map(|pin| pin.pin_id.clone())
            .collect();
        for pin_id in &expired {
            let _ = self.release_snapshot_pin(pin_id, current_epoch);
        }
        expired
    }

    pub fn clip_ref_count(&self, digest: &ContentDigest) -> usize {
        self.digest_to_clips.get(digest).map_or(0, BTreeSet::len)
    }

    pub fn active_pin_count(&self, digest: &ContentDigest, current_epoch: u64) -> usize {
        let Some(pin_ids) = self.digest_to_pins.get(digest) else {
            return 0;
        };
        pin_ids
            .iter()
            .filter(|id| {
                self.pins
                    .get(*id)
                    .is_some_and(|pin| pin.is_active_at(current_epoch))
            })
            .count()
    }

    pub fn retention_state(
        &self,
        digest: &ContentDigest,
        current_epoch: u64,
        grace_period_epochs: u64,
    ) -> Option<AssetRetentionState> {
        let blob = self.blobs.get(digest)?;
        let clip_ref_count = self.clip_ref_count(digest);
        let active_pin_count = self.active_pin_count(digest, current_epoch);
        if clip_ref_count > 0 {
            return Some(AssetRetentionState::ActiveReferenced {
                clip_ref_count,
                active_pin_count,
            });
        }
        if active_pin_count > 0 {
            return Some(AssetRetentionState::PinnedOnly { active_pin_count });
        }
        let elapsed = current_epoch.saturating_sub(blob.last_referenced_epoch);
        if elapsed < grace_period_epochs {
            return Some(AssetRetentionState::GracePeriodProtected {
                unreferenced_since_epoch: blob.last_referenced_epoch,
                remaining_epochs: grace_period_epochs.saturating_sub(elapsed),
            });
        }
        Some(AssetRetentionState::ReclaimableOrphan {
            unreferenced_since_epoch: blob.last_referenced_epoch,
        })
    }

    pub fn build_mark_report(&self, current_epoch: u64, policy: &GcPolicy) -> GcMarkPhaseReport {
        let mut marked_live = BTreeSet::new();
        let mut marked_grace = BTreeSet::new();
        let mut marked_reclaimable = BTreeSet::new();
        let mut diagnostics_zh = Vec::new();

        let expired_pins_detected: BTreeSet<SnapshotPinId> = self
            .pins
            .values()
            .filter(|pin| !pin.is_active_at(current_epoch))
            .map(|pin| pin.pin_id.clone())
            .collect();

        if !expired_pins_detected.is_empty() {
            diagnostics_zh.push(format!(
                "检测到 {} 个已过期的快照固定记录，已不再阻止孤立素材回收",
                expired_pins_detected.len()
            ));
        }

        for (digest, blob) in &self.blobs {
            let clip_refs = self.clip_ref_count(digest);
            let active_pins = if policy.respect_active_pins {
                self.active_pin_count(digest, current_epoch)
            } else {
                0
            };

            if clip_refs > 0 || active_pins > 0 {
                marked_live.insert(*digest);
                continue;
            }

            let elapsed = current_epoch.saturating_sub(blob.last_referenced_epoch);
            if elapsed < policy.grace_period_epochs {
                marked_grace.insert(*digest);
                diagnostics_zh.push(format!(
                    "素材 {} 处于回收宽限期内（剩余 {} 个纪元），本轮暂缓回收",
                    digest.short_hex(),
                    policy.grace_period_epochs.saturating_sub(elapsed)
                ));
            } else {
                marked_reclaimable.insert(*digest);
            }
        }

        diagnostics_zh.push(format!(
            "标记阶段完成：存活 {} 项、宽限保护 {} 项、可回收孤立素材 {} 项",
            marked_live.len(),
            marked_grace.len(),
            marked_reclaimable.len()
        ));

        GcMarkPhaseReport {
            mark_epoch: current_epoch,
            store_revision: self.mutation_revision,
            marked_live,
            marked_grace,
            marked_reclaimable,
            expired_pins_detected,
            diagnostics_zh,
        }
    }

    pub fn plan_sweep(
        &self,
        mark_report: &GcMarkPhaseReport,
        policy: &GcPolicy,
    ) -> Result<GcSweepPlan, AssetDedupError> {
        if mark_report.store_revision != self.mutation_revision {
            return Err(AssetDedupError::StaleGcMarkRevision {
                expected_revision: mark_report.store_revision,
                actual_revision: self.mutation_revision,
            });
        }

        let mut candidates: Vec<(u64, ContentDigest, u64)> = Vec::new();
        for digest in &mark_report.marked_reclaimable {
            if let Some(blob) = self.blobs.get(digest) {
                candidates.push((blob.last_referenced_epoch, *digest, blob.byte_size));
            }
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut planned_removals = Vec::new();
        let mut deferred_removals = Vec::new();
        let mut estimated_reclaim_bytes = 0u64;

        for (_, digest, byte_size) in candidates {
            let over_object_limit = policy
                .max_reclaim_objects_per_pass
                .is_some_and(|limit| planned_removals.len() >= limit);
            let over_byte_limit = policy.max_reclaim_bytes_per_pass.is_some_and(|limit| {
                !planned_removals.is_empty()
                    && estimated_reclaim_bytes.saturating_add(byte_size) > limit
            });

            if over_object_limit || over_byte_limit {
                deferred_removals.push(digest);
            } else {
                planned_removals.push(digest);
                estimated_reclaim_bytes = estimated_reclaim_bytes.saturating_add(byte_size);
            }
        }

        let summary_zh = format!(
            "清扫计划已生成（纪元 {}）：拟回收 {} 项素材，预计释放 {} 字节，延期至下轮 {} 项",
            mark_report.mark_epoch,
            planned_removals.len(),
            estimated_reclaim_bytes,
            deferred_removals.len()
        );

        Ok(GcSweepPlan {
            plan_epoch: mark_report.mark_epoch,
            plan_revision: self.mutation_revision,
            planned_removals,
            deferred_removals,
            estimated_reclaim_bytes,
            summary_zh,
        })
    }

    pub fn execute_sweep(
        &mut self,
        plan: &GcSweepPlan,
    ) -> Result<GcSweepExecutionReport, AssetDedupError> {
        if plan.plan_revision != self.mutation_revision {
            return Err(AssetDedupError::StaleGcMarkRevision {
                expected_revision: plan.plan_revision,
                actual_revision: self.mutation_revision,
            });
        }

        for digest in &plan.planned_removals {
            if !self.blobs.contains_key(digest) {
                return Err(AssetDedupError::UnsafeSweepTarget {
                    digest: *digest,
                    reason: "目标素材在清扫前已不存在".to_string(),
                });
            }
            let clips = self.clip_ref_count(digest);
            if clips > 0 {
                return Err(AssetDedupError::UnsafeSweepTarget {
                    digest: *digest,
                    reason: format!("目标素材仍存在 {} 个活跃片段引用", clips),
                });
            }
            let active_pins = self.active_pin_count(digest, plan.plan_epoch);
            if active_pins > 0 {
                return Err(AssetDedupError::UnsafeSweepTarget {
                    digest: *digest,
                    reason: format!("目标素材仍受 {} 个有效快照固定保护", active_pins),
                });
            }
        }

        let mut removed_digests = Vec::with_capacity(plan.planned_removals.len());
        let mut reclaimed_bytes = 0u64;

        for digest in &plan.planned_removals {
            if let Some(blob) = self.blobs.remove(digest) {
                reclaimed_bytes = reclaimed_bytes.saturating_add(blob.byte_size);
                removed_digests.push(*digest);
            }
            self.digest_to_clips.remove(digest);
            self.digest_to_pins.remove(digest);
        }

        self.mutation_revision = self.mutation_revision.saturating_add(1);
        let remaining_asset_count = self.blobs.len();
        let summary_zh = format!(
            "清扫阶段执行完成：实际回收 {} 项孤立素材，释放 {} 字节，存储池剩余 {} 项",
            removed_digests.len(),
            reclaimed_bytes,
            remaining_asset_count
        );

        Ok(GcSweepExecutionReport {
            removed_digests,
            reclaimed_bytes,
            remaining_asset_count,
            new_store_revision: self.mutation_revision,
            summary_zh,
        })
    }

    pub fn assess_project_package_dedup(&self) -> PackageDedupAssessment {
        let mut logical_clip_count = 0usize;
        let mut logical_total_bytes = 0u64;
        let mut unique_referenced_asset_count = 0usize;
        let mut unique_referenced_bytes = 0u64;
        let mut total_stored_bytes = 0u64;
        let mut top_shared_assets = Vec::new();

        for (digest, blob) in &self.blobs {
            total_stored_bytes = total_stored_bytes.saturating_add(blob.byte_size);
            let refs = self.clip_ref_count(digest);
            if refs > 0 {
                unique_referenced_asset_count += 1;
                unique_referenced_bytes = unique_referenced_bytes.saturating_add(blob.byte_size);
                logical_clip_count += refs;
                let logical_bytes_for_blob = blob.byte_size.saturating_mul(refs as u64);
                logical_total_bytes = logical_total_bytes.saturating_add(logical_bytes_for_blob);
                let saved_for_blob = logical_bytes_for_blob.saturating_sub(blob.byte_size);
                if refs > 1 {
                    top_shared_assets.push(AssetDedupEntryStats {
                        digest: *digest,
                        byte_size: blob.byte_size,
                        clip_ref_count: refs,
                        saved_bytes: saved_for_blob,
                        encoding_label_zh: blob.format.encoding.display_label_zh(),
                    });
                }
            }
        }

        top_shared_assets.sort_by(|a, b| {
            b.saved_bytes
                .cmp(&a.saved_bytes)
                .then_with(|| a.digest.cmp(&b.digest))
        });

        let saved_bytes = logical_total_bytes.saturating_sub(unique_referenced_bytes);
        let unreferenced_stored_bytes = total_stored_bytes.saturating_sub(unique_referenced_bytes);

        let dedup_savings_bps = if logical_total_bytes == 0 {
            0
        } else {
            ((u128::from(saved_bytes) * 10_000u128) / u128::from(logical_total_bytes)) as u32
        };

        let dedup_ratio_permille = if logical_total_bytes == 0 {
            1000
        } else {
            ((u128::from(unique_referenced_bytes) * 1000u128) / u128::from(logical_total_bytes))
                as u32
        };

        let summary_zh = format!(
            "工程打包去重评估：逻辑片段 {} 个（原始总计 {} 字节），去重后唯一素材 {} 项（{} 字节），节省 {} 字节（去重节省率 {}.{:02}%），未引用冗余存储 {} 字节",
            logical_clip_count,
            logical_total_bytes,
            unique_referenced_asset_count,
            unique_referenced_bytes,
            saved_bytes,
            dedup_savings_bps / 100,
            dedup_savings_bps % 100,
            unreferenced_stored_bytes
        );

        PackageDedupAssessment {
            logical_clip_count,
            logical_total_bytes,
            unique_referenced_asset_count,
            unique_referenced_bytes,
            total_stored_asset_count: self.blobs.len(),
            total_stored_bytes,
            unreferenced_stored_bytes,
            saved_bytes,
            dedup_savings_bps,
            dedup_ratio_permille,
            top_shared_assets,
            summary_zh,
        }
    }
}

fn evaluate_collision(
    existing: &StoredAssetBlob,
    incoming_size: u64,
    incoming_format: &AudioAssetFormat,
    incoming_head: &[u8],
    incoming_tail: &[u8],
    policy: CollisionCheckPolicy,
) -> CollisionAuditReport {
    match policy {
        CollisionCheckPolicy::DigestOnly => CollisionAuditReport {
            digest: existing.digest,
            passed: true,
            policy_used: policy,
            diagnostic_zh: "已按仅摘要匹配策略通过校验".to_string(),
        },
        CollisionCheckPolicy::SizeAndFormatMatch => {
            if existing.byte_size != incoming_size {
                return CollisionAuditReport {
                    digest: existing.digest,
                    passed: false,
                    policy_used: policy,
                    diagnostic_zh: format!(
                        "字节长度不一致：已存储 {} 字节，新传入 {} 字节",
                        existing.byte_size, incoming_size
                    ),
                };
            }
            if &existing.format != incoming_format {
                return CollisionAuditReport {
                    digest: existing.digest,
                    passed: false,
                    policy_used: policy,
                    diagnostic_zh: format!(
                        "音频格式元数据不一致：已存储 {}Hz/{}声道/{}位，新传入 {}Hz/{}声道/{}位",
                        existing.format.sample_rate_hz,
                        existing.format.channels,
                        existing.format.bit_depth,
                        incoming_format.sample_rate_hz,
                        incoming_format.channels,
                        incoming_format.bit_depth
                    ),
                };
            }
            CollisionAuditReport {
                digest: existing.digest,
                passed: true,
                policy_used: policy,
                diagnostic_zh: "已通过字节长度与音频格式一致性校验".to_string(),
            }
        }
        CollisionCheckPolicy::StrictByteSampleMatch => {
            if existing.byte_size != incoming_size {
                return CollisionAuditReport {
                    digest: existing.digest,
                    passed: false,
                    policy_used: policy,
                    diagnostic_zh: format!(
                        "严格校验失败：字节长度不一致（已存储 {} 字节，新传入 {} 字节）",
                        existing.byte_size, incoming_size
                    ),
                };
            }
            if &existing.format != incoming_format {
                return CollisionAuditReport {
                    digest: existing.digest,
                    passed: false,
                    policy_used: policy,
                    diagnostic_zh: "严格校验失败：音频采样格式元数据不一致".to_string(),
                };
            }
            if existing.head_sample_bytes.as_slice() != incoming_head
                || existing.tail_sample_bytes.as_slice() != incoming_tail
            {
                return CollisionAuditReport {
                    digest: existing.digest,
                    passed: false,
                    policy_used: policy,
                    diagnostic_zh: "严格校验失败：首尾字节样本窗口内容不匹配，疑似发生哈希碰撞"
                        .to_string(),
                };
            }
            CollisionAuditReport {
                digest: existing.digest,
                passed: true,
                policy_used: policy,
                diagnostic_zh: "已通过严格字节长度、音频格式及首尾样本一致性校验".to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
