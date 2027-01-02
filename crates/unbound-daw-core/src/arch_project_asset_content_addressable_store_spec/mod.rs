use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn sha256_k() -> [u32; 64] {
    [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ]
}

fn sha256_bytes(input: &[u8]) -> [u8; 32] {
    let k = sha256_k();
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut data = Vec::with_capacity(input.len() + 72);
    data.extend_from_slice(input);
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    for block in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let base = i * 4;
            *slot = u32::from_be_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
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

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[i])
                .wrapping_add(w[i]);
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
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let base = i * 4;
        out[base] = bytes[0];
        out[base + 1] = bytes[1];
        out[base + 2] = bytes[2];
        out[base + 3] = bytes[3];
    }
    out
}

fn hex_nibble(byte: u8) -> Result<u8, CasError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(CasError::InvalidDigestHex(
            "摘要十六进制字符串包含非法字符".to_string(),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ContentDigest([u8; 32]);

impl ContentDigest {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(sha256_bytes(bytes))
    }

    pub fn from_chunk_digests(chunks: &[ContentDigest]) -> Self {
        let mut buf = Vec::with_capacity(chunks.len() * 32 + 8);
        buf.extend_from_slice(&(chunks.len() as u64).to_be_bytes());
        for chunk in chunks {
            buf.extend_from_slice(&chunk.0);
        }
        Self::from_bytes(&buf)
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

    pub fn from_hex(text: &str) -> Result<Self, CasError> {
        let bytes = text.as_bytes();
        if bytes.len() != 64 {
            return Err(CasError::InvalidDigestHex(
                "摘要十六进制字符串长度必须为 64 个字符".to_string(),
            ));
        }
        let mut out = [0u8; 32];
        for i in 0..32 {
            let hi = hex_nibble(bytes[i * 2])?;
            let lo = hex_nibble(bytes[i * 2 + 1])?;
            out[i] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    pub fn short_prefix(&self) -> String {
        let hex = self.to_hex();
        hex[..12].to_string()
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AssetObjectKind {
    AudioPcm,
    WaveformPeak,
    MidiSequence,
    AutomationCurve,
    ImpulseResponse,
    PluginPreset,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum CompressionCodec {
    None,
    RunLength,
    CompactAudioArchive,
}

impl CompressionCodec {
    pub fn estimate_size(self, payload: &[u8]) -> u64 {
        match self {
            Self::None => payload.len() as u64,
            Self::RunLength => rle_encoded_len(payload),
            Self::CompactAudioArchive => {
                let rle = rle_encoded_len(payload);
                let baseline = (payload.len() as u64).saturating_mul(75) / 100;
                rle.min(baseline.max(1).min(payload.len() as u64))
            }
        }
    }
}

fn rle_encoded_len(payload: &[u8]) -> u64 {
    if payload.is_empty() {
        return 0;
    }
    let mut runs = 0u64;
    let mut idx = 0usize;
    while idx < payload.len() {
        let current = payload[idx];
        let mut count = 1usize;
        while idx + count < payload.len() && payload[idx + count] == current && count < 255 {
            count += 1;
        }
        runs = runs.saturating_add(2);
        idx += count;
    }
    runs
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkingPolicy {
    pub min_chunk_bytes: usize,
    pub target_chunk_bytes: usize,
    pub max_chunk_bytes: usize,
}

impl Default for ChunkingPolicy {
    fn default() -> Self {
        Self {
            min_chunk_bytes: 16,
            target_chunk_bytes: 64,
            max_chunk_bytes: 256,
        }
    }
}

impl ChunkingPolicy {
    pub fn validate(&self) -> Result<(), CasError> {
        if self.min_chunk_bytes == 0
            || self.target_chunk_bytes < self.min_chunk_bytes
            || self.max_chunk_bytes < self.target_chunk_bytes
        {
            return Err(CasError::InvalidPolicy(
                "分块策略参数非法：必须满足 0 < min <= target <= max".to_string(),
            ));
        }
        Ok(())
    }

    pub fn split_slice<'a>(&self, payload: &'a [u8]) -> Result<Vec<&'a [u8]>, CasError> {
        self.validate()?;
        if payload.is_empty() {
            return Ok(Vec::new());
        }
        let mut chunks = Vec::new();
        let mut start = 0usize;
        while start < payload.len() {
            let remaining = payload.len() - start;
            if remaining <= self.max_chunk_bytes {
                chunks.push(&payload[start..]);
                break;
            }
            let min_end = start + self.min_chunk_bytes;
            let max_end = start + self.max_chunk_bytes;
            let mut rolling = 0u64;
            let mut cut = start + self.target_chunk_bytes;
            let mask = (self.target_chunk_bytes.next_power_of_two() as u64).saturating_sub(1);
            for (pos, &byte) in payload[start..max_end].iter().enumerate() {
                let abs_pos = start + pos;
                rolling = rolling
                    .wrapping_mul(131)
                    .wrapping_add(u64::from(byte))
                    .wrapping_add(0x9e3779b9);
                if abs_pos + 1 >= min_end && (rolling & mask) == 0 {
                    cut = abs_pos + 1;
                    break;
                }
            }
            chunks.push(&payload[start..cut]);
            start = cut;
        }
        Ok(chunks)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkRecord {
    pub digest: ContentDigest,
    pub byte_len: u64,
    pub payload: Vec<u8>,
    pub stored_at_tick: u64,
    pub ref_count: usize,
    pub compressed_len: u64,
    pub codec: CompressionCodec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetManifest {
    pub asset_id: String,
    pub digest: ContentDigest,
    pub kind: AssetObjectKind,
    pub total_bytes: u64,
    pub chunk_digests: Vec<ContentDigest>,
    pub created_at_tick: u64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefSource {
    ProjectSnapshot {
        project_id: String,
        snapshot_id: String,
    },
    UndoHistory {
        project_id: String,
        step_index: u64,
    },
    AudioClip {
        project_id: String,
        track_id: String,
        clip_id: String,
    },
    PinnedArchive {
        label: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcLock {
    pub lock_id: String,
    pub reason: String,
    pub acquired_at_tick: u64,
    pub expires_at_tick: Option<u64>,
    pub protected_assets: BTreeSet<String>,
}

impl GcLock {
    pub fn is_active_at(&self, now_tick: u64) -> bool {
        match self.expires_at_tick {
            Some(expiry) => now_tick < expiry,
            None => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcPolicy {
    pub grace_period_ticks: u64,
    pub max_reclaim_bytes_per_run: Option<u64>,
    pub block_when_corrupted: bool,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            grace_period_ticks: 600,
            max_reclaim_bytes_per_run: None,
            block_when_corrupted: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcMarkEntry {
    pub marked_at_tick: u64,
    pub eligible_at_tick: u64,
    pub byte_len: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcMarkReport {
    pub now_tick: u64,
    pub newly_marked_assets: usize,
    pub newly_marked_chunks: usize,
    pub unmarked_revived_assets: usize,
    pub unmarked_revived_chunks: usize,
    pub protected_skipped_assets: usize,
    pub total_marked_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcSweepReport {
    pub now_tick: u64,
    pub reclaimed_assets: Vec<String>,
    pub reclaimed_chunks: Vec<ContentDigest>,
    pub reclaimed_bytes: u64,
    pub retained_in_grace: usize,
    pub retained_by_lock: usize,
    pub retained_by_budget: usize,
    pub blocked_by_integrity: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrityIssueKind {
    DigestMismatch,
    MissingChunk,
    ByteLengthMismatch,
    ManifestDigestMismatch,
    RefCountDrift,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrityIssue {
    pub target_id: String,
    pub kind: IntegrityIssueKind,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrityReport {
    pub scanned_chunks: usize,
    pub scanned_assets: usize,
    pub healthy_chunks: usize,
    pub healthy_assets: usize,
    pub issues: Vec<IntegrityIssue>,
}

impl IntegrityReport {
    pub fn is_healthy(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaPolicy {
    pub soft_limit_bytes: u64,
    pub hard_limit_bytes: u64,
    pub max_chunk_count: Option<usize>,
    pub max_asset_count: Option<usize>,
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            soft_limit_bytes: 64 * 1024 * 1024,
            hard_limit_bytes: 128 * 1024 * 1024,
            max_chunk_count: None,
            max_asset_count: None,
        }
    }
}

impl QuotaPolicy {
    pub fn validate(&self) -> Result<(), CasError> {
        if self.hard_limit_bytes < self.soft_limit_bytes {
            return Err(CasError::InvalidPolicy(
                "配额策略参数非法：硬上限不能低于软上限".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaStatus {
    Normal,
    SoftLimitExceeded,
    HardLimitExceeded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StorageStats {
    pub logical_bytes: u64,
    pub physical_bytes: u64,
    pub dedup_saved_bytes: u64,
    pub dedup_ratio: f64,
    pub estimated_compressed_bytes: u64,
    pub chunk_count: usize,
    pub asset_count: usize,
    pub orphan_marked_assets: usize,
    pub orphan_marked_chunks: usize,
    pub quota_status: QuotaStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleEntry {
    pub digest: ContentDigest,
    pub codec: CompressionCodec,
    pub raw_len: u64,
    pub compressed_len: u64,
    pub offset_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleManifest {
    pub bundle_id: String,
    pub created_at_tick: u64,
    pub entries: Vec<BundleEntry>,
    pub total_raw_bytes: u64,
    pub total_compressed_bytes: u64,
    pub manifest_digest: ContentDigest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreConfig {
    pub chunking: ChunkingPolicy,
    pub gc: GcPolicy,
    pub quota: QuotaPolicy,
    pub default_codec: CompressionCodec,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            chunking: ChunkingPolicy::default(),
            gc: GcPolicy::default(),
            quota: QuotaPolicy::default(),
            default_codec: CompressionCodec::RunLength,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CasError {
    InvalidDigestHex(String),
    InvalidPolicy(String),
    EmptyIdentifier(String),
    AssetNotFound(String),
    ChunkNotFound(String),
    LockNotFound(String),
    QuotaExceeded(String),
    DuplicateLock(String),
    IntegrityViolation(String),
}

impl fmt::Display for CasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDigestHex(msg)
            | Self::InvalidPolicy(msg)
            | Self::EmptyIdentifier(msg)
            | Self::AssetNotFound(msg)
            | Self::ChunkNotFound(msg)
            | Self::LockNotFound(msg)
            | Self::QuotaExceeded(msg)
            | Self::DuplicateLock(msg)
            | Self::IntegrityViolation(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for CasError {}

pub struct ContentAddressableStore {
    config: StoreConfig,
    chunks: BTreeMap<ContentDigest, ChunkRecord>,
    assets: BTreeMap<String, AssetManifest>,
    refs_by_asset: BTreeMap<String, BTreeSet<RefSource>>,
    assets_by_ref: BTreeMap<RefSource, BTreeSet<String>>,
    locks: BTreeMap<String, GcLock>,
    marked_assets: BTreeMap<String, GcMarkEntry>,
    marked_chunks: BTreeMap<ContentDigest, GcMarkEntry>,
}

impl ContentAddressableStore {
    pub fn new(config: StoreConfig) -> Result<Self, CasError> {
        config.chunking.validate()?;
        config.quota.validate()?;
        Ok(Self {
            config,
            chunks: BTreeMap::new(),
            assets: BTreeMap::new(),
            refs_by_asset: BTreeMap::new(),
            assets_by_ref: BTreeMap::new(),
            locks: BTreeMap::new(),
            marked_assets: BTreeMap::new(),
            marked_chunks: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &StoreConfig {
        &self.config
    }

    pub fn ingest_asset(
        &mut self,
        asset_id: &str,
        label: &str,
        kind: AssetObjectKind,
        payload: &[u8],
        initial_ref: RefSource,
        now_tick: u64,
    ) -> Result<AssetManifest, CasError> {
        if asset_id.trim().is_empty() {
            return Err(CasError::EmptyIdentifier("资产编号不能为空".to_string()));
        }
        if label.trim().is_empty() {
            return Err(CasError::EmptyIdentifier("资产名称不能为空".to_string()));
        }
        let slices = self.config.chunking.split_slice(payload)?;
        let mut new_chunk_bytes = 0u64;
        let mut new_chunk_count = 0usize;
        let mut seen_new = BTreeSet::new();
        let mut prepared = Vec::with_capacity(slices.len());

        for slice in slices {
            let digest = ContentDigest::from_bytes(slice);
            if !self.chunks.contains_key(&digest) && seen_new.insert(digest) {
                new_chunk_bytes = new_chunk_bytes.saturating_add(slice.len() as u64);
                new_chunk_count += 1;
            }
            prepared.push((digest, slice));
        }

        let current_physical = self.physical_bytes();
        let projected_physical = current_physical.saturating_add(new_chunk_bytes);
        if projected_physical > self.config.quota.hard_limit_bytes {
            return Err(CasError::QuotaExceeded(format!(
                "写入后物理存储占用 {} 字节将超过硬上限 {} 字节",
                projected_physical, self.config.quota.hard_limit_bytes
            )));
        }
        if let Some(max_chunks) = self.config.quota.max_chunk_count
            && self.chunks.len().saturating_add(new_chunk_count) > max_chunks
        {
            return Err(CasError::QuotaExceeded(format!(
                "写入后块数量将超过上限 {max_chunks}"
            )));
        }
        let is_new_asset = !self.assets.contains_key(asset_id);
        if let Some(max_assets) = self.config.quota.max_asset_count
            && is_new_asset
            && self.assets.len().saturating_add(1) > max_assets
        {
            return Err(CasError::QuotaExceeded(format!(
                "写入后资产数量将超过上限 {max_assets}"
            )));
        }

        if let Some(old_manifest) = self.assets.remove(asset_id) {
            for old_digest in &old_manifest.chunk_digests {
                if let Some(chunk) = self.chunks.get_mut(old_digest) {
                    chunk.ref_count = chunk.ref_count.saturating_sub(1);
                }
            }
        }

        let mut chunk_digests = Vec::with_capacity(prepared.len());
        for (digest, slice) in prepared {
            if let Some(existing) = self.chunks.get_mut(&digest) {
                existing.ref_count = existing.ref_count.saturating_add(1);
            } else {
                let compressed_len = self.config.default_codec.estimate_size(slice);
                self.chunks.insert(
                    digest,
                    ChunkRecord {
                        digest,
                        byte_len: slice.len() as u64,
                        payload: slice.to_vec(),
                        stored_at_tick: now_tick,
                        ref_count: 1,
                        compressed_len,
                        codec: self.config.default_codec,
                    },
                );
            }
            self.marked_chunks.remove(&digest);
            chunk_digests.push(digest);
        }

        let manifest = AssetManifest {
            asset_id: asset_id.to_string(),
            digest: ContentDigest::from_chunk_digests(&chunk_digests),
            kind,
            total_bytes: payload.len() as u64,
            chunk_digests,
            created_at_tick: now_tick,
            label: label.to_string(),
        };

        self.assets.insert(asset_id.to_string(), manifest.clone());
        self.marked_assets.remove(asset_id);
        self.add_ref(asset_id, initial_ref)?;
        Ok(manifest)
    }

    pub fn reconstruct_asset(&self, asset_id: &str) -> Result<Vec<u8>, CasError> {
        let manifest = self
            .assets
            .get(asset_id)
            .ok_or_else(|| CasError::AssetNotFound(format!("未找到指定资产：{asset_id}")))?;
        let mut out = Vec::with_capacity(manifest.total_bytes as usize);
        for digest in &manifest.chunk_digests {
            let chunk = self
                .chunks
                .get(digest)
                .ok_or_else(|| CasError::ChunkNotFound(format!("缺失数据块：{digest}")))?;
            out.extend_from_slice(&chunk.payload);
        }
        Ok(out)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&AssetManifest> {
        self.assets.get(asset_id)
    }

    pub fn get_chunk(&self, digest: &ContentDigest) -> Option<&ChunkRecord> {
        self.chunks.get(digest)
    }

    pub fn add_ref(&mut self, asset_id: &str, source: RefSource) -> Result<(), CasError> {
        if !self.assets.contains_key(asset_id) {
            return Err(CasError::AssetNotFound(format!(
                "无法添加引用，未找到资产：{asset_id}"
            )));
        }
        self.refs_by_asset
            .entry(asset_id.to_string())
            .or_default()
            .insert(source.clone());
        self.assets_by_ref
            .entry(source)
            .or_default()
            .insert(asset_id.to_string());
        self.marked_assets.remove(asset_id);
        if let Some(manifest) = self.assets.get(asset_id) {
            for digest in &manifest.chunk_digests {
                self.marked_chunks.remove(digest);
            }
        }
        Ok(())
    }

    pub fn release_ref(&mut self, asset_id: &str, source: &RefSource) -> bool {
        let mut removed = false;
        if let Some(sources) = self.refs_by_asset.get_mut(asset_id) {
            removed = sources.remove(source);
            if sources.is_empty() {
                self.refs_by_asset.remove(asset_id);
            }
        }
        if let Some(assets) = self.assets_by_ref.get_mut(source) {
            assets.remove(asset_id);
            if assets.is_empty() {
                self.assets_by_ref.remove(source);
            }
        }
        removed
    }

    pub fn release_all_for_source(&mut self, source: &RefSource) -> usize {
        let Some(asset_ids) = self.assets_by_ref.remove(source) else {
            return 0;
        };
        let count = asset_ids.len();
        for asset_id in asset_ids {
            if let Some(sources) = self.refs_by_asset.get_mut(&asset_id) {
                sources.remove(source);
                if sources.is_empty() {
                    self.refs_by_asset.remove(&asset_id);
                }
            }
        }
        count
    }

    pub fn clone_snapshot_refs(&mut self, from: &RefSource, to: RefSource) -> usize {
        let asset_ids: Vec<String> = self
            .assets_by_ref
            .get(from)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default();
        let mut added = 0usize;
        for asset_id in asset_ids {
            if self.add_ref(&asset_id, to.clone()).is_ok() {
                added += 1;
            }
        }
        added
    }

    pub fn asset_ref_count(&self, asset_id: &str) -> usize {
        self.refs_by_asset.get(asset_id).map_or(0, BTreeSet::len)
    }

    pub fn chunk_ref_count(&self, digest: &ContentDigest) -> usize {
        self.chunks.get(digest).map_or(0, |chunk| chunk.ref_count)
    }

    pub fn list_ref_sources(&self, asset_id: &str) -> Vec<RefSource> {
        self.refs_by_asset
            .get(asset_id)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn acquire_lock(&mut self, lock: GcLock) -> Result<(), CasError> {
        if lock.lock_id.trim().is_empty() {
            return Err(CasError::EmptyIdentifier("保护锁编号不能为空".to_string()));
        }
        if self.locks.contains_key(&lock.lock_id) {
            return Err(CasError::DuplicateLock(format!(
                "保护锁编号已存在：{}",
                lock.lock_id
            )));
        }
        self.locks.insert(lock.lock_id.clone(), lock);
        Ok(())
    }

    pub fn release_lock(&mut self, lock_id: &str) -> Result<GcLock, CasError> {
        self.locks
            .remove(lock_id)
            .ok_or_else(|| CasError::LockNotFound(format!("未找到保护锁：{lock_id}")))
    }

    pub fn is_asset_locked(&self, asset_id: &str, now_tick: u64) -> bool {
        self.locks
            .values()
            .any(|lock| lock.is_active_at(now_tick) && lock.protected_assets.contains(asset_id))
    }

    pub fn is_chunk_locked(&self, digest: &ContentDigest, now_tick: u64) -> bool {
        self.assets.values().any(|manifest| {
            self.is_asset_locked(&manifest.asset_id, now_tick)
                && manifest.chunk_digests.contains(digest)
        })
    }

    pub fn scan_integrity(&self) -> IntegrityReport {
        let mut issues = Vec::new();
        let mut healthy_chunks = 0usize;
        let mut expected_chunk_refs: BTreeMap<ContentDigest, usize> = BTreeMap::new();

        for manifest in self.assets.values() {
            for digest in &manifest.chunk_digests {
                *expected_chunk_refs.entry(*digest).or_insert(0) += 1;
            }
        }

        for (digest, chunk) in &self.chunks {
            let mut chunk_ok = true;
            let recomputed = ContentDigest::from_bytes(&chunk.payload);
            if recomputed != *digest || chunk.digest != *digest {
                chunk_ok = false;
                issues.push(IntegrityIssue {
                    target_id: digest.to_hex(),
                    kind: IntegrityIssueKind::DigestMismatch,
                    detail: format!("数据块摘要不匹配：预期 {digest}，实际 {recomputed}"),
                });
            }
            if chunk.payload.len() as u64 != chunk.byte_len {
                chunk_ok = false;
                issues.push(IntegrityIssue {
                    target_id: digest.to_hex(),
                    kind: IntegrityIssueKind::ByteLengthMismatch,
                    detail: format!(
                        "数据块长度不匹配：记录 {} 字节，实际 {} 字节",
                        chunk.byte_len,
                        chunk.payload.len()
                    ),
                });
            }
            let expected_ref = expected_chunk_refs.get(digest).copied().unwrap_or(0);
            if chunk.ref_count != expected_ref {
                chunk_ok = false;
                issues.push(IntegrityIssue {
                    target_id: digest.to_hex(),
                    kind: IntegrityIssueKind::RefCountDrift,
                    detail: format!(
                        "数据块引用计数漂移：记录 {}，实际 {expected_ref}",
                        chunk.ref_count
                    ),
                });
            }
            if chunk_ok {
                healthy_chunks += 1;
            }
        }

        let mut healthy_assets = 0usize;
        for manifest in self.assets.values() {
            let mut asset_ok = true;
            let mut total = 0u64;
            for digest in &manifest.chunk_digests {
                match self.chunks.get(digest) {
                    Some(chunk) => total = total.saturating_add(chunk.byte_len),
                    None => {
                        asset_ok = false;
                        issues.push(IntegrityIssue {
                            target_id: manifest.asset_id.clone(),
                            kind: IntegrityIssueKind::MissingChunk,
                            detail: format!("资产引用了缺失的数据块：{digest}"),
                        });
                    }
                }
            }
            if total != manifest.total_bytes {
                asset_ok = false;
                issues.push(IntegrityIssue {
                    target_id: manifest.asset_id.clone(),
                    kind: IntegrityIssueKind::ByteLengthMismatch,
                    detail: format!(
                        "资产总长度不匹配：记录 {} 字节，分块累计 {total} 字节",
                        manifest.total_bytes
                    ),
                });
            }
            let recomputed_manifest = ContentDigest::from_chunk_digests(&manifest.chunk_digests);
            if recomputed_manifest != manifest.digest {
                asset_ok = false;
                issues.push(IntegrityIssue {
                    target_id: manifest.asset_id.clone(),
                    kind: IntegrityIssueKind::ManifestDigestMismatch,
                    detail: format!(
                        "资产清单摘要不匹配：记录 {}，实际 {recomputed_manifest}",
                        manifest.digest
                    ),
                });
            }
            if asset_ok {
                healthy_assets += 1;
            }
        }

        IntegrityReport {
            scanned_chunks: self.chunks.len(),
            scanned_assets: self.assets.len(),
            healthy_chunks,
            healthy_assets,
            issues,
        }
    }

    pub fn repair_chunk_from_bytes(
        &mut self,
        digest: &ContentDigest,
        replacement: &[u8],
    ) -> Result<(), CasError> {
        let recomputed = ContentDigest::from_bytes(replacement);
        if recomputed != *digest {
            return Err(CasError::IntegrityViolation(format!(
                "修复数据摘要不匹配：预期 {digest}，实际 {recomputed}"
            )));
        }
        let chunk = self
            .chunks
            .get_mut(digest)
            .ok_or_else(|| CasError::ChunkNotFound(format!("未找到待修复数据块：{digest}")))?;
        chunk.payload = replacement.to_vec();
        chunk.byte_len = replacement.len() as u64;
        chunk.compressed_len = chunk.codec.estimate_size(replacement);
        Ok(())
    }

    pub fn mark_orphans(&mut self, now_tick: u64) -> GcMarkReport {
        self.locks.retain(|_, lock| lock.is_active_at(now_tick));

        let mut newly_marked_assets = 0usize;
        let mut unmarked_revived_assets = 0usize;
        let mut protected_skipped_assets = 0usize;

        let asset_ids: Vec<String> = self.assets.keys().cloned().collect();
        for asset_id in asset_ids {
            let refs = self.asset_ref_count(&asset_id);
            let locked = self.is_asset_locked(&asset_id, now_tick);
            if refs > 0 || locked {
                if self.marked_assets.remove(&asset_id).is_some() {
                    unmarked_revived_assets += 1;
                }
                if refs == 0 && locked {
                    protected_skipped_assets += 1;
                }
                continue;
            }
            if !self.marked_assets.contains_key(&asset_id) {
                let byte_len = self
                    .assets
                    .get(&asset_id)
                    .map_or(0, |manifest| manifest.total_bytes);
                self.marked_assets.insert(
                    asset_id,
                    GcMarkEntry {
                        marked_at_tick: now_tick,
                        eligible_at_tick: now_tick
                            .saturating_add(self.config.gc.grace_period_ticks),
                        byte_len,
                    },
                );
                newly_marked_assets += 1;
            }
        }

        let mut newly_marked_chunks = 0usize;
        let mut unmarked_revived_chunks = 0usize;
        let digests: Vec<ContentDigest> = self.chunks.keys().copied().collect();
        for digest in digests {
            let ref_count = self.chunk_ref_count(&digest);
            let locked = self.is_chunk_locked(&digest, now_tick);
            if ref_count > 0 || locked {
                if self.marked_chunks.remove(&digest).is_some() {
                    unmarked_revived_chunks += 1;
                }
                continue;
            }
            if !self.marked_chunks.contains_key(&digest) {
                let byte_len = self.chunks.get(&digest).map_or(0, |chunk| chunk.byte_len);
                self.marked_chunks.insert(
                    digest,
                    GcMarkEntry {
                        marked_at_tick: now_tick,
                        eligible_at_tick: now_tick
                            .saturating_add(self.config.gc.grace_period_ticks),
                        byte_len,
                    },
                );
                newly_marked_chunks += 1;
            }
        }

        let total_marked_bytes = self
            .marked_assets
            .values()
            .fold(0u64, |acc, entry| acc.saturating_add(entry.byte_len))
            .saturating_add(
                self.marked_chunks
                    .values()
                    .fold(0u64, |acc, entry| acc.saturating_add(entry.byte_len)),
            );

        GcMarkReport {
            now_tick,
            newly_marked_assets,
            newly_marked_chunks,
            unmarked_revived_assets,
            unmarked_revived_chunks,
            protected_skipped_assets,
            total_marked_bytes,
        }
    }

    pub fn sweep_expired(&mut self, now_tick: u64) -> GcSweepReport {
        self.locks.retain(|_, lock| lock.is_active_at(now_tick));

        if self.config.gc.block_when_corrupted && !self.scan_integrity().is_healthy() {
            return GcSweepReport {
                now_tick,
                reclaimed_assets: Vec::new(),
                reclaimed_chunks: Vec::new(),
                reclaimed_bytes: 0,
                retained_in_grace: self.marked_assets.len() + self.marked_chunks.len(),
                retained_by_lock: 0,
                retained_by_budget: 0,
                blocked_by_integrity: true,
            };
        }

        let mut reclaimed_assets = Vec::new();
        let mut reclaimed_chunks = Vec::new();
        let mut reclaimed_bytes = 0u64;
        let mut retained_in_grace = 0usize;
        let mut retained_by_lock = 0usize;
        let mut retained_by_budget = 0usize;

        let marked_asset_ids: Vec<String> = self.marked_assets.keys().cloned().collect();
        for asset_id in marked_asset_ids {
            if self.asset_ref_count(&asset_id) > 0 {
                self.marked_assets.remove(&asset_id);
                continue;
            }
            if self.is_asset_locked(&asset_id, now_tick) {
                self.marked_assets.remove(&asset_id);
                retained_by_lock += 1;
                continue;
            }
            let Some(entry) = self.marked_assets.get(&asset_id).cloned() else {
                continue;
            };
            if now_tick < entry.eligible_at_tick {
                retained_in_grace += 1;
                continue;
            }
            if let Some(budget) = self.config.gc.max_reclaim_bytes_per_run
                && reclaimed_bytes.saturating_add(entry.byte_len) > budget
                && !reclaimed_assets.is_empty()
            {
                retained_by_budget += 1;
                continue;
            }

            self.marked_assets.remove(&asset_id);
            if let Some(manifest) = self.assets.remove(&asset_id) {
                reclaimed_assets.push(asset_id);
                for digest in manifest.chunk_digests {
                    if let Some(chunk) = self.chunks.get_mut(&digest) {
                        chunk.ref_count = chunk.ref_count.saturating_sub(1);
                        if chunk.ref_count == 0 {
                            let chunk_bytes = chunk.byte_len;
                            self.chunks.remove(&digest);
                            self.marked_chunks.remove(&digest);
                            reclaimed_chunks.push(digest);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(chunk_bytes);
                        }
                    }
                }
            }
        }

        let marked_chunk_ids: Vec<ContentDigest> = self.marked_chunks.keys().copied().collect();
        for digest in marked_chunk_ids {
            if self.chunk_ref_count(&digest) > 0 {
                self.marked_chunks.remove(&digest);
                continue;
            }
            if self.is_chunk_locked(&digest, now_tick) {
                self.marked_chunks.remove(&digest);
                retained_by_lock += 1;
                continue;
            }
            let Some(entry) = self.marked_chunks.get(&digest).cloned() else {
                continue;
            };
            if now_tick < entry.eligible_at_tick {
                retained_in_grace += 1;
                continue;
            }
            if let Some(budget) = self.config.gc.max_reclaim_bytes_per_run
                && reclaimed_bytes.saturating_add(entry.byte_len) > budget
                && !reclaimed_chunks.is_empty()
            {
                retained_by_budget += 1;
                continue;
            }
            self.marked_chunks.remove(&digest);
            if let Some(chunk) = self.chunks.remove(&digest) {
                reclaimed_chunks.push(digest);
                reclaimed_bytes = reclaimed_bytes.saturating_add(chunk.byte_len);
            }
        }

        GcSweepReport {
            now_tick,
            reclaimed_assets,
            reclaimed_chunks,
            reclaimed_bytes,
            retained_in_grace,
            retained_by_lock,
            retained_by_budget,
            blocked_by_integrity: false,
        }
    }

    pub fn physical_bytes(&self) -> u64 {
        self.chunks
            .values()
            .fold(0u64, |acc, chunk| acc.saturating_add(chunk.byte_len))
    }

    pub fn logical_bytes(&self) -> u64 {
        self.assets.values().fold(0u64, |acc, manifest| {
            acc.saturating_add(manifest.total_bytes)
        })
    }

    pub fn storage_stats(&self) -> StorageStats {
        let logical_bytes = self.logical_bytes();
        let physical_bytes = self.physical_bytes();
        let dedup_saved_bytes = logical_bytes.saturating_sub(physical_bytes);
        let dedup_ratio = if physical_bytes == 0 {
            1.0
        } else {
            logical_bytes as f64 / physical_bytes as f64
        };
        let estimated_compressed_bytes = self
            .chunks
            .values()
            .fold(0u64, |acc, chunk| acc.saturating_add(chunk.compressed_len));
        let quota_status = if physical_bytes > self.config.quota.hard_limit_bytes {
            QuotaStatus::HardLimitExceeded
        } else if physical_bytes > self.config.quota.soft_limit_bytes {
            QuotaStatus::SoftLimitExceeded
        } else {
            QuotaStatus::Normal
        };

        StorageStats {
            logical_bytes,
            physical_bytes,
            dedup_saved_bytes,
            dedup_ratio,
            estimated_compressed_bytes,
            chunk_count: self.chunks.len(),
            asset_count: self.assets.len(),
            orphan_marked_assets: self.marked_assets.len(),
            orphan_marked_chunks: self.marked_chunks.len(),
            quota_status,
        }
    }

    pub fn build_bundle_manifest(
        &self,
        bundle_id: &str,
        now_tick: u64,
        asset_ids: &[String],
        codec: CompressionCodec,
    ) -> Result<BundleManifest, CasError> {
        if bundle_id.trim().is_empty() {
            return Err(CasError::EmptyIdentifier(
                "打包清单编号不能为空".to_string(),
            ));
        }
        let mut unique_digests = BTreeSet::new();
        for asset_id in asset_ids {
            let manifest = self.assets.get(asset_id).ok_or_else(|| {
                CasError::AssetNotFound(format!("无法打包，未找到资产：{asset_id}"))
            })?;
            for digest in &manifest.chunk_digests {
                unique_digests.insert(*digest);
            }
        }

        let mut entries = Vec::with_capacity(unique_digests.len());
        let mut digest_list = Vec::with_capacity(unique_digests.len());
        let mut offset = 0u64;
        let mut total_raw_bytes = 0u64;
        let mut total_compressed_bytes = 0u64;

        for digest in unique_digests {
            let chunk = self
                .chunks
                .get(&digest)
                .ok_or_else(|| CasError::ChunkNotFound(format!("打包缺失数据块：{digest}")))?;
            let raw_len = chunk.byte_len;
            let compressed_len = codec.estimate_size(&chunk.payload);
            entries.push(BundleEntry {
                digest,
                codec,
                raw_len,
                compressed_len,
                offset_bytes: offset,
            });
            digest_list.push(digest);
            offset = offset.saturating_add(compressed_len);
            total_raw_bytes = total_raw_bytes.saturating_add(raw_len);
            total_compressed_bytes = total_compressed_bytes.saturating_add(compressed_len);
        }

        Ok(BundleManifest {
            bundle_id: bundle_id.to_string(),
            created_at_tick: now_tick,
            entries,
            total_raw_bytes,
            total_compressed_bytes,
            manifest_digest: ContentDigest::from_chunk_digests(&digest_list),
        })
    }
}

#[cfg(test)]
mod tests;
