use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DIGEST_LEN: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const SNAPSHOT_MAGIC: &str = "CAS_STORE_SPEC_V1";

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentDigest([u8; DIGEST_LEN]);

impl ContentDigest {
    pub fn from_bytes(bytes: [u8; DIGEST_LEN]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; DIGEST_LEN] {
        &self.0
    }

    pub fn compute(payload: &[u8]) -> Self {
        Self(sha256_bytes(payload))
    }

    pub fn compute_with_domain(domain: &str, payload: &[u8]) -> Self {
        let mut framed = Vec::with_capacity(domain.len() + 1 + payload.len());
        framed.extend_from_slice(domain.as_bytes());
        framed.push(0u8);
        framed.extend_from_slice(payload);
        Self(sha256_bytes(&framed))
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(DIGEST_LEN * 2);
        for byte in &self.0 {
            out.push(nibble_to_hex(byte >> 4));
            out.push(nibble_to_hex(byte & 0x0f));
        }
        out
    }

    pub fn from_hex(input: &str) -> Result<Self, CasStoreError> {
        let trimmed = input.trim();
        if trimmed.len() != DIGEST_LEN * 2 {
            return Err(CasStoreError::InvalidDigestFormat {
                reason: format!(
                    "十六进制摘要长度必须为 {}，实际为 {}",
                    DIGEST_LEN * 2,
                    trimmed.len()
                ),
            });
        }
        let raw = trimmed.as_bytes();
        let mut out = [0u8; DIGEST_LEN];
        for i in 0..DIGEST_LEN {
            let hi = hex_to_nibble(raw[i * 2])?;
            let lo = hex_to_nibble(raw[i * 2 + 1])?;
            out[i] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    pub fn shard_path(&self, depth: u8) -> Result<String, CasStoreError> {
        if depth == 0 || depth > 4 {
            return Err(CasStoreError::InvalidConfig {
                field: String::from("shard_depth"),
                reason: format!("分片深度必须在 1 到 4 之间，实际为 {}", depth),
            });
        }
        let hex = self.to_hex();
        let mut path = String::with_capacity(hex.len() + usize::from(depth));
        for level in 0..usize::from(depth) {
            let start = level * 2;
            path.push_str(&hex[start..start + 2]);
            path.push('/');
        }
        path.push_str(&hex);
        Ok(path)
    }

    pub fn short_hex(&self) -> String {
        let full = self.to_hex();
        full[..12].to_string()
    }
}

impl fmt::Debug for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentDigest({})", self.short_hex())
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CasStoreError {
    InvalidConfig {
        field: String,
        reason: String,
    },
    InvalidDigestFormat {
        reason: String,
    },
    InvalidOwnerId {
        reason: String,
    },
    ObjectNotFound {
        digest: String,
    },
    ObjectTooLarge {
        size_bytes: usize,
        limit_bytes: usize,
    },
    CapacityExceeded {
        current_count: usize,
        limit_count: usize,
    },
    StorageQuotaExceeded {
        requested_bytes: u64,
        used_bytes: u64,
        quota_bytes: u64,
    },
    DigestMismatch {
        expected: String,
        actual: String,
    },
    DuplicateReference {
        owner: String,
        digest: String,
    },
    ReferenceNotFound {
        owner: String,
        digest: String,
    },
    ObjectQuarantined {
        digest: String,
        reason: String,
    },
    ObjectStillReferenced {
        digest: String,
        ref_count: usize,
    },
    ObjectPinned {
        digest: String,
        pin_count: usize,
    },
    PinNotFound {
        digest: String,
        token: String,
    },
    DuplicatePin {
        digest: String,
        token: String,
    },
    ClockRegression {
        current_tick: u64,
        provided_tick: u64,
    },
    SnapshotCorrupted {
        reason: String,
    },
}

impl fmt::Display for CasStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, reason } => {
                write!(f, "存储配置项「{}」无效：{}", field, reason)
            }
            Self::InvalidDigestFormat { reason } => {
                write!(f, "内容摘要格式无效：{}", reason)
            }
            Self::InvalidOwnerId { reason } => {
                write!(f, "引用持有者标识无效：{}", reason)
            }
            Self::ObjectNotFound { digest } => {
                write!(f, "未找到摘要对应的存储对象：{}", digest)
            }
            Self::ObjectTooLarge {
                size_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "对象体积 {} 字节超出单对象上限 {} 字节",
                    size_bytes, limit_bytes
                )
            }
            Self::CapacityExceeded {
                current_count,
                limit_count,
            } => {
                write!(
                    f,
                    "对象总数 {} 已达到仓库上限 {}，无法继续写入",
                    current_count, limit_count
                )
            }
            Self::StorageQuotaExceeded {
                requested_bytes,
                used_bytes,
                quota_bytes,
            } => {
                write!(
                    f,
                    "存储空间配额不足：请求写入 {} 字节，当前已用 {} 字节，总配额 {} 字节",
                    requested_bytes, used_bytes, quota_bytes
                )
            }
            Self::DigestMismatch { expected, actual } => {
                write!(
                    f,
                    "内容摘要校验失败：期望 {}，实际计算为 {}",
                    expected, actual
                )
            }
            Self::DuplicateReference { owner, digest } => {
                write!(f, "引用持有者「{}」已重复绑定对象 {}", owner, digest)
            }
            Self::ReferenceNotFound { owner, digest } => {
                write!(
                    f,
                    "未找到引用持有者「{}」对对象 {} 的绑定记录",
                    owner, digest
                )
            }
            Self::ObjectQuarantined { digest, reason } => {
                write!(f, "对象 {} 已被隔离保护，禁止读取：{}", digest, reason)
            }
            Self::ObjectStillReferenced { digest, ref_count } => {
                write!(
                    f,
                    "对象 {} 仍存在 {} 条活跃引用，禁止回收",
                    digest, ref_count
                )
            }
            Self::ObjectPinned { digest, pin_count } => {
                write!(
                    f,
                    "对象 {} 仍存在 {} 条固定保护标记，禁止回收",
                    digest, pin_count
                )
            }
            Self::PinNotFound { digest, token } => {
                write!(f, "对象 {} 未找到固定保护令牌「{}」", digest, token)
            }
            Self::DuplicatePin { digest, token } => {
                write!(f, "对象 {} 已存在相同固定保护令牌「{}」", digest, token)
            }
            Self::ClockRegression {
                current_tick,
                provided_tick,
            } => {
                write!(
                    f,
                    "逻辑时钟发生回退：当前时刻 {}，传入时刻 {}",
                    current_tick, provided_tick
                )
            }
            Self::SnapshotCorrupted { reason } => {
                write!(f, "存储快照数据损坏或校验未通过：{}", reason)
            }
        }
    }
}

impl Error for CasStoreError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetKind {
    AudioPcm,
    AudioEncoded,
    MidiClip,
    PeakCache,
    PresetBlob,
    ImpulseResponse,
    StemBounce,
    ProjectMeta,
}

impl AssetKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AudioPcm => "audio_pcm",
            Self::AudioEncoded => "audio_encoded",
            Self::MidiClip => "midi_clip",
            Self::PeakCache => "peak_cache",
            Self::PresetBlob => "preset_blob",
            Self::ImpulseResponse => "impulse_response",
            Self::StemBounce => "stem_bounce",
            Self::ProjectMeta => "project_meta",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, CasStoreError> {
        match tag.trim() {
            "audio_pcm" => Ok(Self::AudioPcm),
            "audio_encoded" => Ok(Self::AudioEncoded),
            "midi_clip" => Ok(Self::MidiClip),
            "peak_cache" => Ok(Self::PeakCache),
            "preset_blob" => Ok(Self::PresetBlob),
            "impulse_response" => Ok(Self::ImpulseResponse),
            "stem_bounce" => Ok(Self::StemBounce),
            "project_meta" => Ok(Self::ProjectMeta),
            other => Err(CasStoreError::SnapshotCorrupted {
                reason: format!("未知素材类型标记：{}", other),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkKind {
    HardLink,
    VirtualProjectRef,
    SnapshotRef,
    UndoHistoryRef,
}

impl LinkKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HardLink => "hard_link",
            Self::VirtualProjectRef => "virtual_project_ref",
            Self::SnapshotRef => "snapshot_ref",
            Self::UndoHistoryRef => "undo_history_ref",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, CasStoreError> {
        match tag.trim() {
            "hard_link" => Ok(Self::HardLink),
            "virtual_project_ref" => Ok(Self::VirtualProjectRef),
            "snapshot_ref" => Ok(Self::SnapshotRef),
            "undo_history_ref" => Ok(Self::UndoHistoryRef),
            other => Err(CasStoreError::SnapshotCorrupted {
                reason: format!("未知引用链接类型：{}", other),
            }),
        }
    }

    pub fn is_physical_hard_link(&self) -> bool {
        matches!(self, Self::HardLink)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReferenceKey {
    pub kind: LinkKind,
    pub owner_id: String,
}

impl ReferenceKey {
    pub fn new(kind: LinkKind, owner_id: &str) -> Result<Self, CasStoreError> {
        let trimmed = owner_id.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidOwnerId {
                reason: String::from("持有者标识不能为空"),
            });
        }
        if trimmed.contains('|') || trimmed.contains('\n') || trimmed.contains('\r') {
            return Err(CasStoreError::InvalidOwnerId {
                reason: String::from("持有者标识包含保留分隔字符"),
            });
        }
        Ok(Self {
            kind,
            owner_id: trimmed.to_string(),
        })
    }

    pub fn display_label(&self) -> String {
        format!("{}:{}", self.kind.as_str(), self.owner_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PinReason {
    ActiveRenderSession,
    ExportFreeze,
    RecoveryCheckpoint,
    UserLocked,
    CrossProjectShared,
}

impl PinReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ActiveRenderSession => "active_render_session",
            Self::ExportFreeze => "export_freeze",
            Self::RecoveryCheckpoint => "recovery_checkpoint",
            Self::UserLocked => "user_locked",
            Self::CrossProjectShared => "cross_project_shared",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, CasStoreError> {
        match tag.trim() {
            "active_render_session" => Ok(Self::ActiveRenderSession),
            "export_freeze" => Ok(Self::ExportFreeze),
            "recovery_checkpoint" => Ok(Self::RecoveryCheckpoint),
            "user_locked" => Ok(Self::UserLocked),
            "cross_project_shared" => Ok(Self::CrossProjectShared),
            other => Err(CasStoreError::SnapshotCorrupted {
                reason: format!("未知固定保护原因：{}", other),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinRecord {
    pub token: String,
    pub reason: PinReason,
    pub pinned_at_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectHealth {
    Healthy,
    Quarantined,
}

impl ObjectHealth {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Quarantined => "quarantined",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineRecord {
    pub digest: ContentDigest,
    pub expected_digest: ContentDigest,
    pub observed_digest: ContentDigest,
    pub quarantined_at_tick: u64,
    pub reason: String,
    pub raw_byte_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CasObjectMeta {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub size_bytes: usize,
    pub created_at_tick: u64,
    pub last_access_tick: u64,
    pub orphan_since_tick: Option<u64>,
    pub hard_link_count: usize,
    pub virtual_ref_count: usize,
    pub pin_count: usize,
    pub health: ObjectHealth,
    pub shard_path: String,
    pub dedup_hit_count: u64,
}

impl CasObjectMeta {
    pub fn total_ref_count(&self) -> usize {
        self.hard_link_count.saturating_add(self.virtual_ref_count)
    }

    pub fn is_protected(&self) -> bool {
        self.pin_count > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePolicy {
    pub max_object_bytes: usize,
    pub max_total_bytes: u64,
    pub max_objects: usize,
    pub shard_depth: u8,
    pub default_grace_ticks: u64,
    pub allow_read_quarantined_metadata: bool,
}

impl StoragePolicy {
    pub fn standard_studio() -> Self {
        Self {
            max_object_bytes: 256 * 1024 * 1024,
            max_total_bytes: 16 * 1024 * 1024 * 1024,
            max_objects: 200_000,
            shard_depth: 2,
            default_grace_ticks: 600,
            allow_read_quarantined_metadata: true,
        }
    }

    pub fn validate(&self) -> Result<(), CasStoreError> {
        if self.max_object_bytes == 0 {
            return Err(CasStoreError::InvalidConfig {
                field: String::from("max_object_bytes"),
                reason: String::from("单对象体积上限必须大于 0"),
            });
        }
        if self.max_total_bytes < self.max_object_bytes as u64 {
            return Err(CasStoreError::InvalidConfig {
                field: String::from("max_total_bytes"),
                reason: String::from("总容量配额不能小于单对象体积上限"),
            });
        }
        if self.max_objects == 0 {
            return Err(CasStoreError::InvalidConfig {
                field: String::from("max_objects"),
                reason: String::from("对象数量上限必须大于 0"),
            });
        }
        if self.shard_depth == 0 || self.shard_depth > 4 {
            return Err(CasStoreError::InvalidConfig {
                field: String::from("shard_depth"),
                reason: String::from("分片深度必须在 1 到 4 之间"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcPolicy {
    pub grace_period_ticks: u64,
    pub max_reclaim_per_pass: usize,
    pub skip_quarantined: bool,
    pub protect_pinned: bool,
}

impl GcPolicy {
    pub fn standard(grace_period_ticks: u64) -> Self {
        Self {
            grace_period_ticks,
            max_reclaim_per_pass: 1024,
            skip_quarantined: true,
            protect_pinned: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutOutcome {
    pub digest: ContentDigest,
    pub shard_path: String,
    pub deduplicated: bool,
    pub bytes_written: usize,
    pub bytes_saved: usize,
    pub total_ref_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcCandidate {
    pub digest: ContentDigest,
    pub size_bytes: usize,
    pub orphan_since_tick: u64,
    pub age_ticks: u64,
    pub eligible: bool,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcReport {
    pub evaluated_at_tick: u64,
    pub dry_run: bool,
    pub scanned_orphans: usize,
    pub reclaimed_digests: Vec<ContentDigest>,
    pub reclaimed_bytes: u64,
    pub deferred_in_grace: usize,
    pub protected_by_pin: usize,
    pub skipped_quarantined: usize,
    pub capped_by_batch_limit: usize,
    pub candidates: Vec<GcCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreMetrics {
    pub unique_objects: usize,
    pub healthy_objects: usize,
    pub quarantined_objects: usize,
    pub orphan_objects: usize,
    pub pinned_objects: usize,
    pub total_hard_links: usize,
    pub total_virtual_refs: usize,
    pub physical_bytes_used: u64,
    pub logical_bytes_referenced: u64,
    pub dedup_bytes_saved: u64,
    pub total_dedup_hits: u64,
    pub total_gc_reclaimed_objects: u64,
    pub total_gc_reclaimed_bytes: u64,
    pub current_tick: u64,
}

impl StoreMetrics {
    pub fn dedup_ratio_bps(&self) -> u32 {
        if self.logical_bytes_referenced == 0 {
            return 0;
        }
        let saved = self
            .logical_bytes_referenced
            .saturating_sub(self.physical_bytes_used);
        let ratio =
            (saved as u128).saturating_mul(10_000u128) / (self.logical_bytes_referenced as u128);
        ratio.min(10_000u128) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreAuditReport {
    pub healthy: bool,
    pub issues: Vec<String>,
    pub checked_objects: usize,
    pub checked_quarantined: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
struct CasEntry {
    digest: ContentDigest,
    kind: AssetKind,
    payload: Vec<u8>,
    created_at_tick: u64,
    last_access_tick: u64,
    orphan_since_tick: Option<u64>,
    references: BTreeSet<ReferenceKey>,
    pins: BTreeMap<String, PinRecord>,
    health: ObjectHealth,
    shard_path: String,
    dedup_hit_count: u64,
}

impl CasEntry {
    fn hard_link_count(&self) -> usize {
        self.references
            .iter()
            .filter(|k| k.kind.is_physical_hard_link())
            .count()
    }

    fn virtual_ref_count(&self) -> usize {
        self.references
            .iter()
            .filter(|k| !k.kind.is_physical_hard_link())
            .count()
    }

    fn total_ref_count(&self) -> usize {
        self.references.len()
    }

    fn to_meta(&self) -> CasObjectMeta {
        CasObjectMeta {
            digest: self.digest,
            kind: self.kind,
            size_bytes: self.payload.len(),
            created_at_tick: self.created_at_tick,
            last_access_tick: self.last_access_tick,
            orphan_since_tick: self.orphan_since_tick,
            hard_link_count: self.hard_link_count(),
            virtual_ref_count: self.virtual_ref_count(),
            pin_count: self.pins.len(),
            health: self.health,
            shard_path: self.shard_path.clone(),
            dedup_hit_count: self.dedup_hit_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContentDedupCasStore {
    policy: StoragePolicy,
    entries: BTreeMap<ContentDigest, CasEntry>,
    quarantine: BTreeMap<ContentDigest, QuarantineRecord>,
    owner_index: BTreeMap<ReferenceKey, BTreeSet<ContentDigest>>,
    physical_bytes_used: u64,
    dedup_bytes_saved: u64,
    total_dedup_hits: u64,
    total_gc_reclaimed_objects: u64,
    total_gc_reclaimed_bytes: u64,
    current_tick: u64,
}

impl ContentDedupCasStore {
    pub fn new(policy: StoragePolicy) -> Result<Self, CasStoreError> {
        policy.validate()?;
        Ok(Self {
            policy,
            entries: BTreeMap::new(),
            quarantine: BTreeMap::new(),
            owner_index: BTreeMap::new(),
            physical_bytes_used: 0,
            dedup_bytes_saved: 0,
            total_dedup_hits: 0,
            total_gc_reclaimed_objects: 0,
            total_gc_reclaimed_bytes: 0,
            current_tick: 0,
        })
    }

    pub fn policy(&self) -> &StoragePolicy {
        &self.policy
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn advance_tick(&mut self, next_tick: u64) -> Result<(), CasStoreError> {
        if next_tick < self.current_tick {
            return Err(CasStoreError::ClockRegression {
                current_tick: self.current_tick,
                provided_tick: next_tick,
            });
        }
        self.current_tick = next_tick;
        Ok(())
    }

    pub fn put_object(
        &mut self,
        kind: AssetKind,
        payload: &[u8],
        owner: ReferenceKey,
        expected_digest: Option<ContentDigest>,
    ) -> Result<PutOutcome, CasStoreError> {
        if payload.len() > self.policy.max_object_bytes {
            return Err(CasStoreError::ObjectTooLarge {
                size_bytes: payload.len(),
                limit_bytes: self.policy.max_object_bytes,
            });
        }
        let digest = ContentDigest::compute(payload);
        if let Some(expected) = expected_digest
            && expected != digest
        {
            return Err(CasStoreError::DigestMismatch {
                expected: expected.to_hex(),
                actual: digest.to_hex(),
            });
        }
        if let Some(record) = self.quarantine.get(&digest) {
            return Err(CasStoreError::ObjectQuarantined {
                digest: digest.to_hex(),
                reason: record.reason.clone(),
            });
        }

        if let Some(existing) = self.entries.get_mut(&digest) {
            if existing.health == ObjectHealth::Quarantined {
                return Err(CasStoreError::ObjectQuarantined {
                    digest: digest.to_hex(),
                    reason: String::from("对象已处于隔离状态"),
                });
            }
            if existing.references.contains(&owner) {
                return Err(CasStoreError::DuplicateReference {
                    owner: owner.display_label(),
                    digest: digest.to_hex(),
                });
            }
            existing.references.insert(owner.clone());
            existing.orphan_since_tick = None;
            existing.last_access_tick = self.current_tick;
            existing.dedup_hit_count = existing.dedup_hit_count.saturating_add(1);
            let total_ref_count = existing.total_ref_count();
            let shard_path = existing.shard_path.clone();
            let bytes_saved = payload.len();
            self.dedup_bytes_saved = self.dedup_bytes_saved.saturating_add(bytes_saved as u64);
            self.total_dedup_hits = self.total_dedup_hits.saturating_add(1);
            self.owner_index.entry(owner).or_default().insert(digest);
            return Ok(PutOutcome {
                digest,
                shard_path,
                deduplicated: true,
                bytes_written: 0,
                bytes_saved,
                total_ref_count,
            });
        }

        if self.entries.len() >= self.policy.max_objects {
            return Err(CasStoreError::CapacityExceeded {
                current_count: self.entries.len(),
                limit_count: self.policy.max_objects,
            });
        }
        let requested = payload.len() as u64;
        if self.physical_bytes_used.saturating_add(requested) > self.policy.max_total_bytes {
            return Err(CasStoreError::StorageQuotaExceeded {
                requested_bytes: requested,
                used_bytes: self.physical_bytes_used,
                quota_bytes: self.policy.max_total_bytes,
            });
        }

        let shard_path = digest.shard_path(self.policy.shard_depth)?;
        let mut references = BTreeSet::new();
        references.insert(owner.clone());
        let entry = CasEntry {
            digest,
            kind,
            payload: payload.to_vec(),
            created_at_tick: self.current_tick,
            last_access_tick: self.current_tick,
            orphan_since_tick: None,
            references,
            pins: BTreeMap::new(),
            health: ObjectHealth::Healthy,
            shard_path: shard_path.clone(),
            dedup_hit_count: 0,
        };
        self.entries.insert(digest, entry);
        self.owner_index.entry(owner).or_default().insert(digest);
        self.physical_bytes_used = self.physical_bytes_used.saturating_add(requested);
        Ok(PutOutcome {
            digest,
            shard_path,
            deduplicated: false,
            bytes_written: payload.len(),
            bytes_saved: 0,
            total_ref_count: 1,
        })
    }

    pub fn attach_ref(
        &mut self,
        digest: ContentDigest,
        owner: ReferenceKey,
    ) -> Result<usize, CasStoreError> {
        if let Some(record) = self.quarantine.get(&digest) {
            return Err(CasStoreError::ObjectQuarantined {
                digest: digest.to_hex(),
                reason: record.reason.clone(),
            });
        }
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if entry.references.contains(&owner) {
            return Err(CasStoreError::DuplicateReference {
                owner: owner.display_label(),
                digest: digest.to_hex(),
            });
        }
        let was_orphan = entry.orphan_since_tick.is_some();
        entry.references.insert(owner.clone());
        entry.orphan_since_tick = None;
        entry.last_access_tick = self.current_tick;
        let new_count = entry.total_ref_count();
        if was_orphan || new_count > 1 {
            entry.dedup_hit_count = entry.dedup_hit_count.saturating_add(1);
            self.total_dedup_hits = self.total_dedup_hits.saturating_add(1);
        }
        self.owner_index.entry(owner).or_default().insert(digest);
        Ok(new_count)
    }

    pub fn detach_ref(
        &mut self,
        digest: ContentDigest,
        owner: &ReferenceKey,
    ) -> Result<usize, CasStoreError> {
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if !entry.references.remove(owner) {
            return Err(CasStoreError::ReferenceNotFound {
                owner: owner.display_label(),
                digest: digest.to_hex(),
            });
        }
        let remaining = entry.total_ref_count();
        if remaining == 0 && entry.orphan_since_tick.is_none() {
            entry.orphan_since_tick = Some(self.current_tick);
        }
        if let Some(set) = self.owner_index.get_mut(owner) {
            set.remove(&digest);
            if set.is_empty() {
                self.owner_index.remove(owner);
            }
        }
        Ok(remaining)
    }

    pub fn detach_all_for_owner(&mut self, owner: &ReferenceKey) -> usize {
        let digests = self.owner_index.remove(owner).unwrap_or_default();
        let mut detached = 0usize;
        for digest in digests {
            if let Some(entry) = self.entries.get_mut(&digest)
                && entry.references.remove(owner)
            {
                detached = detached.saturating_add(1);
                if entry.references.is_empty() && entry.orphan_since_tick.is_none() {
                    entry.orphan_since_tick = Some(self.current_tick);
                }
            }
        }
        detached
    }

    pub fn pin_object(
        &mut self,
        digest: ContentDigest,
        token: &str,
        reason: PinReason,
    ) -> Result<usize, CasStoreError> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(CasStoreError::InvalidOwnerId {
                reason: String::from("固定保护令牌不能为空"),
            });
        }
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if entry.pins.contains_key(trimmed) {
            return Err(CasStoreError::DuplicatePin {
                digest: digest.to_hex(),
                token: trimmed.to_string(),
            });
        }
        entry.pins.insert(
            trimmed.to_string(),
            PinRecord {
                token: trimmed.to_string(),
                reason,
                pinned_at_tick: self.current_tick,
            },
        );
        Ok(entry.pins.len())
    }

    pub fn unpin_object(
        &mut self,
        digest: ContentDigest,
        token: &str,
    ) -> Result<usize, CasStoreError> {
        let trimmed = token.trim();
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if entry.pins.remove(trimmed).is_none() {
            return Err(CasStoreError::PinNotFound {
                digest: digest.to_hex(),
                token: trimmed.to_string(),
            });
        }
        Ok(entry.pins.len())
    }

    pub fn get_payload(&mut self, digest: ContentDigest) -> Result<&[u8], CasStoreError> {
        if let Some(record) = self.quarantine.get(&digest) {
            return Err(CasStoreError::ObjectQuarantined {
                digest: digest.to_hex(),
                reason: record.reason.clone(),
            });
        }
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if entry.health == ObjectHealth::Quarantined {
            return Err(CasStoreError::ObjectQuarantined {
                digest: digest.to_hex(),
                reason: String::from("对象已处于隔离状态"),
            });
        }
        let computed = ContentDigest::compute(&entry.payload);
        if computed != entry.digest {
            return Err(CasStoreError::DigestMismatch {
                expected: entry.digest.to_hex(),
                actual: computed.to_hex(),
            });
        }
        entry.last_access_tick = self.current_tick;
        Ok(&entry.payload)
    }

    pub fn get_meta(&self, digest: ContentDigest) -> Result<CasObjectMeta, CasStoreError> {
        let entry = self
            .entries
            .get(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if entry.health == ObjectHealth::Quarantined && !self.policy.allow_read_quarantined_metadata
        {
            return Err(CasStoreError::ObjectQuarantined {
                digest: digest.to_hex(),
                reason: String::from("当前策略禁止读取隔离对象元数据"),
            });
        }
        Ok(entry.to_meta())
    }

    pub fn list_owners(&self, digest: ContentDigest) -> Result<Vec<ReferenceKey>, CasStoreError> {
        let entry = self
            .entries
            .get(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        Ok(entry.references.iter().cloned().collect())
    }

    pub fn list_pins(&self, digest: ContentDigest) -> Result<Vec<PinRecord>, CasStoreError> {
        let entry = self
            .entries
            .get(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        Ok(entry.pins.values().cloned().collect())
    }

    pub fn simulate_bitrot_for_test(&mut self, digest: ContentDigest, byte_index: usize) -> bool {
        if let Some(entry) = self.entries.get_mut(&digest)
            && let Some(slot) = entry.payload.get_mut(byte_index)
        {
            *slot ^= 0xff;
            return true;
        }
        false
    }

    pub fn verify_object_integrity(
        &mut self,
        digest: ContentDigest,
    ) -> Result<bool, CasStoreError> {
        let (expected, observed, raw_len) = {
            let entry = self
                .entries
                .get(&digest)
                .ok_or_else(|| CasStoreError::ObjectNotFound {
                    digest: digest.to_hex(),
                })?;
            let actual = ContentDigest::compute(&entry.payload);
            (entry.digest, actual, entry.payload.len())
        };
        if observed == expected {
            return Ok(true);
        }
        self.isolate_corrupted_entry(
            digest,
            expected,
            observed,
            raw_len,
            String::from("完整性校验发现数据块摘要不匹配"),
        );
        Ok(false)
    }

    pub fn quarantine_all_corrupted(&mut self) -> Vec<QuarantineRecord> {
        let mut damaged = Vec::new();
        for (digest, entry) in &self.entries {
            if entry.health == ObjectHealth::Quarantined {
                continue;
            }
            let actual = ContentDigest::compute(&entry.payload);
            if actual != entry.digest {
                damaged.push((*digest, entry.digest, actual, entry.payload.len()));
            }
        }
        let mut records = Vec::with_capacity(damaged.len());
        for (digest, expected, observed, raw_len) in damaged {
            let rec = self.isolate_corrupted_entry(
                digest,
                expected,
                observed,
                raw_len,
                String::from("全库巡检发现损坏数据块"),
            );
            records.push(rec);
        }
        records
    }

    fn isolate_corrupted_entry(
        &mut self,
        digest: ContentDigest,
        expected: ContentDigest,
        observed: ContentDigest,
        raw_len: usize,
        reason: String,
    ) -> QuarantineRecord {
        if let Some(entry) = self.entries.get_mut(&digest) {
            entry.health = ObjectHealth::Quarantined;
        }
        let record = QuarantineRecord {
            digest,
            expected_digest: expected,
            observed_digest: observed,
            quarantined_at_tick: self.current_tick,
            reason,
            raw_byte_len: raw_len,
        };
        self.quarantine.insert(digest, record.clone());
        record
    }

    pub fn repair_quarantined_object(
        &mut self,
        digest: ContentDigest,
        replacement_payload: &[u8],
    ) -> Result<(), CasStoreError> {
        if !self.quarantine.contains_key(&digest) {
            return Err(CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            });
        }
        let computed = ContentDigest::compute(replacement_payload);
        if computed != digest {
            return Err(CasStoreError::DigestMismatch {
                expected: digest.to_hex(),
                actual: computed.to_hex(),
            });
        }
        let entry = self
            .entries
            .get_mut(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        let old_len = entry.payload.len() as u64;
        let new_len = replacement_payload.len() as u64;
        entry.payload = replacement_payload.to_vec();
        entry.health = ObjectHealth::Healthy;
        entry.last_access_tick = self.current_tick;
        self.quarantine.remove(&digest);
        self.physical_bytes_used = self
            .physical_bytes_used
            .saturating_sub(old_len)
            .saturating_add(new_len);
        Ok(())
    }

    pub fn list_quarantined(&self) -> Vec<QuarantineRecord> {
        self.quarantine.values().cloned().collect()
    }

    pub fn dry_run_gc(&self, gc_policy: &GcPolicy) -> GcReport {
        let mut scanned_orphans = 0usize;
        let mut reclaimed_digests = Vec::new();
        let mut reclaimed_bytes = 0u64;
        let mut deferred_in_grace = 0usize;
        let mut protected_by_pin = 0usize;
        let mut skipped_quarantined = 0usize;
        let mut capped_by_batch_limit = 0usize;
        let mut candidates = Vec::new();

        for entry in self.entries.values() {
            if !entry.references.is_empty() {
                continue;
            }
            scanned_orphans = scanned_orphans.saturating_add(1);
            let orphan_since = entry.orphan_since_tick.unwrap_or(entry.created_at_tick);
            let age_ticks = self.current_tick.saturating_sub(orphan_since);

            let skip_reason = if gc_policy.skip_quarantined
                && (entry.health == ObjectHealth::Quarantined
                    || self.quarantine.contains_key(&entry.digest))
            {
                skipped_quarantined = skipped_quarantined.saturating_add(1);
                Some(String::from("对象处于隔离区，跳过回收"))
            } else if gc_policy.protect_pinned && !entry.pins.is_empty() {
                protected_by_pin = protected_by_pin.saturating_add(1);
                Some(String::from("对象受固定保护标记保护，跳过回收"))
            } else if age_ticks < gc_policy.grace_period_ticks {
                deferred_in_grace = deferred_in_grace.saturating_add(1);
                Some(String::from("孤儿对象尚未超过宽限期，暂缓回收"))
            } else if reclaimed_digests.len() >= gc_policy.max_reclaim_per_pass {
                capped_by_batch_limit = capped_by_batch_limit.saturating_add(1);
                Some(String::from("本轮回收数量已达批次上限，留待下轮处理"))
            } else {
                None
            };

            let eligible = skip_reason.is_none();
            if eligible {
                reclaimed_digests.push(entry.digest);
                reclaimed_bytes = reclaimed_bytes.saturating_add(entry.payload.len() as u64);
            }
            candidates.push(GcCandidate {
                digest: entry.digest,
                size_bytes: entry.payload.len(),
                orphan_since_tick: orphan_since,
                age_ticks,
                eligible,
                skip_reason,
            });
        }

        GcReport {
            evaluated_at_tick: self.current_tick,
            dry_run: true,
            scanned_orphans,
            reclaimed_digests,
            reclaimed_bytes,
            deferred_in_grace,
            protected_by_pin,
            skipped_quarantined,
            capped_by_batch_limit,
            candidates,
        }
    }

    pub fn sweep_expired_orphans(&mut self, gc_policy: &GcPolicy) -> GcReport {
        let mut report = self.dry_run_gc(gc_policy);
        report.dry_run = false;
        let to_remove = report.reclaimed_digests.clone();
        for digest in to_remove {
            if let Some(removed) = self.entries.remove(&digest) {
                let sz = removed.payload.len() as u64;
                self.physical_bytes_used = self.physical_bytes_used.saturating_sub(sz);
                self.quarantine.remove(&digest);
                self.total_gc_reclaimed_objects = self.total_gc_reclaimed_objects.saturating_add(1);
                self.total_gc_reclaimed_bytes = self.total_gc_reclaimed_bytes.saturating_add(sz);
            }
        }
        report
    }

    pub fn remove_unreferenced_immediate(
        &mut self,
        digest: ContentDigest,
    ) -> Result<usize, CasStoreError> {
        let entry = self
            .entries
            .get(&digest)
            .ok_or_else(|| CasStoreError::ObjectNotFound {
                digest: digest.to_hex(),
            })?;
        if !entry.references.is_empty() {
            return Err(CasStoreError::ObjectStillReferenced {
                digest: digest.to_hex(),
                ref_count: entry.references.len(),
            });
        }
        if !entry.pins.is_empty() {
            return Err(CasStoreError::ObjectPinned {
                digest: digest.to_hex(),
                pin_count: entry.pins.len(),
            });
        }
        let removed =
            self.entries
                .remove(&digest)
                .ok_or_else(|| CasStoreError::ObjectNotFound {
                    digest: digest.to_hex(),
                })?;
        let sz = removed.payload.len();
        self.physical_bytes_used = self.physical_bytes_used.saturating_sub(sz as u64);
        self.quarantine.remove(&digest);
        self.total_gc_reclaimed_objects = self.total_gc_reclaimed_objects.saturating_add(1);
        self.total_gc_reclaimed_bytes = self.total_gc_reclaimed_bytes.saturating_add(sz as u64);
        Ok(sz)
    }

    pub fn metrics(&self) -> StoreMetrics {
        let mut healthy_objects = 0usize;
        let mut quarantined_objects = 0usize;
        let mut orphan_objects = 0usize;
        let mut pinned_objects = 0usize;
        let mut total_hard_links = 0usize;
        let mut total_virtual_refs = 0usize;
        let mut logical_bytes_referenced = 0u64;

        for entry in self.entries.values() {
            match entry.health {
                ObjectHealth::Healthy => healthy_objects = healthy_objects.saturating_add(1),
                ObjectHealth::Quarantined => {
                    quarantined_objects = quarantined_objects.saturating_add(1)
                }
            }
            if entry.references.is_empty() {
                orphan_objects = orphan_objects.saturating_add(1);
            }
            if !entry.pins.is_empty() {
                pinned_objects = pinned_objects.saturating_add(1);
            }
            let hl = entry.hard_link_count();
            let vr = entry.virtual_ref_count();
            total_hard_links = total_hard_links.saturating_add(hl);
            total_virtual_refs = total_virtual_refs.saturating_add(vr);
            let refs = hl.saturating_add(vr) as u64;
            logical_bytes_referenced = logical_bytes_referenced
                .saturating_add(refs.saturating_mul(entry.payload.len() as u64));
        }

        StoreMetrics {
            unique_objects: self.entries.len(),
            healthy_objects,
            quarantined_objects,
            orphan_objects,
            pinned_objects,
            total_hard_links,
            total_virtual_refs,
            physical_bytes_used: self.physical_bytes_used,
            logical_bytes_referenced,
            dedup_bytes_saved: self.dedup_bytes_saved,
            total_dedup_hits: self.total_dedup_hits,
            total_gc_reclaimed_objects: self.total_gc_reclaimed_objects,
            total_gc_reclaimed_bytes: self.total_gc_reclaimed_bytes,
            current_tick: self.current_tick,
        }
    }

    pub fn audit_invariants(&self) -> StoreAuditReport {
        let mut issues = Vec::new();
        let mut computed_bytes = 0u64;

        for (digest, entry) in &self.entries {
            computed_bytes = computed_bytes.saturating_add(entry.payload.len() as u64);
            if *digest != entry.digest {
                issues.push(format!(
                    "对象索引键与内部摘要不一致：{}",
                    digest.short_hex()
                ));
            }
            if entry.references.is_empty() && entry.orphan_since_tick.is_none() {
                issues.push(format!(
                    "零引用对象缺少孤儿标记时间：{}",
                    digest.short_hex()
                ));
            }
            if !entry.references.is_empty() && entry.orphan_since_tick.is_some() {
                issues.push(format!(
                    "活跃引用对象残留孤儿标记时间：{}",
                    digest.short_hex()
                ));
            }
            if entry.health == ObjectHealth::Quarantined && !self.quarantine.contains_key(digest) {
                issues.push(format!("隔离态对象缺少隔离记录：{}", digest.short_hex()));
            }
            for owner in &entry.references {
                let indexed = self
                    .owner_index
                    .get(owner)
                    .map(|set| set.contains(digest))
                    .unwrap_or(false);
                if !indexed {
                    issues.push(format!(
                        "持有者反向索引缺失：{} -> {}",
                        owner.display_label(),
                        digest.short_hex()
                    ));
                }
            }
        }

        if computed_bytes != self.physical_bytes_used {
            issues.push(format!(
                "物理字节计数不一致：统计 {}，记录 {}",
                computed_bytes, self.physical_bytes_used
            ));
        }

        for (owner, digests) in &self.owner_index {
            if digests.is_empty() {
                issues.push(format!(
                    "持有者反向索引存在空集合：{}",
                    owner.display_label()
                ));
            }
            for digest in digests {
                let back_ok = self
                    .entries
                    .get(digest)
                    .map(|e| e.references.contains(owner))
                    .unwrap_or(false);
                if !back_ok {
                    issues.push(format!(
                        "持有者反向索引存在悬空引用：{} -> {}",
                        owner.display_label(),
                        digest.short_hex()
                    ));
                }
            }
        }

        let healthy = issues.is_empty();
        StoreAuditReport {
            healthy,
            issues,
            checked_objects: self.entries.len(),
            checked_quarantined: self.quarantine.len(),
            checksum: self.compute_manifest_checksum(),
        }
    }

    pub fn compute_manifest_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_update_u64(h, self.current_tick);
        h = fnv_update_u64(h, self.physical_bytes_used);
        h = fnv_update_u64(h, self.entries.len() as u64);
        for (digest, entry) in &self.entries {
            h = fnv_update_bytes(h, digest.as_bytes());
            h = fnv_update_bytes(h, entry.kind.as_str().as_bytes());
            h = fnv_update_u64(h, entry.payload.len() as u64);
            h = fnv_update_u64(h, entry.created_at_tick);
            h = fnv_update_u64(h, entry.orphan_since_tick.unwrap_or(u64::MAX));
            h = fnv_update_bytes(h, entry.health.as_str().as_bytes());
            for owner in &entry.references {
                h = fnv_update_bytes(h, owner.kind.as_str().as_bytes());
                h = fnv_update_bytes(h, owner.owner_id.as_bytes());
            }
            for pin in entry.pins.values() {
                h = fnv_update_bytes(h, pin.token.as_bytes());
                h = fnv_update_bytes(h, pin.reason.as_str().as_bytes());
                h = fnv_update_u64(h, pin.pinned_at_tick);
            }
        }
        h
    }

    pub fn encode_snapshot(&self) -> String {
        let mut lines = Vec::new();
        lines.push(SNAPSHOT_MAGIC.to_string());
        lines.push(format!("TICK|{}", self.current_tick));
        lines.push(format!(
            "POLICY|{}|{}|{}|{}|{}|{}",
            self.policy.max_object_bytes,
            self.policy.max_total_bytes,
            self.policy.max_objects,
            self.policy.shard_depth,
            self.policy.default_grace_ticks,
            if self.policy.allow_read_quarantined_metadata {
                1
            } else {
                0
            }
        ));
        for entry in self.entries.values() {
            lines.push(format!(
                "OBJ|{}|{}|{}|{}|{}|{}|{}",
                entry.digest.to_hex(),
                entry.kind.as_str(),
                entry.payload.len(),
                entry.created_at_tick,
                entry.last_access_tick,
                entry
                    .orphan_since_tick
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| String::from("none")),
                entry.health.as_str()
            ));
            for owner in &entry.references {
                lines.push(format!(
                    "REF|{}|{}|{}",
                    entry.digest.to_hex(),
                    owner.kind.as_str(),
                    owner.owner_id
                ));
            }
            for pin in entry.pins.values() {
                lines.push(format!(
                    "PIN|{}|{}|{}|{}",
                    entry.digest.to_hex(),
                    pin.token,
                    pin.reason.as_str(),
                    pin.pinned_at_tick
                ));
            }
        }
        let body = lines.join("\n");
        let checksum = fnv_update_bytes(FNV_OFFSET_BASIS, body.as_bytes());
        format!("{}\nCHECKSUM|{:016x}", body, checksum)
    }

    pub fn verify_snapshot_checksum(encoded: &str) -> Result<u64, CasStoreError> {
        let mut parts: Vec<&str> = encoded.lines().collect();
        if parts.len() < 3 {
            return Err(CasStoreError::SnapshotCorrupted {
                reason: String::from("快照行数不足"),
            });
        }
        let last = parts
            .pop()
            .ok_or_else(|| CasStoreError::SnapshotCorrupted {
                reason: String::from("缺少快照校验行"),
            })?;
        let expected_hex =
            last.strip_prefix("CHECKSUM|")
                .ok_or_else(|| CasStoreError::SnapshotCorrupted {
                    reason: String::from("快照校验行前缀无效"),
                })?;
        let expected = u64::from_str_radix(expected_hex, 16).map_err(|_| {
            CasStoreError::SnapshotCorrupted {
                reason: String::from("快照校验和无法解析为十六进制"),
            }
        })?;
        if parts[0] != SNAPSHOT_MAGIC {
            return Err(CasStoreError::SnapshotCorrupted {
                reason: format!("快照魔数不匹配：{}", parts[0]),
            });
        }
        let body = parts.join("\n");
        let actual = fnv_update_bytes(FNV_OFFSET_BASIS, body.as_bytes());
        if actual != expected {
            return Err(CasStoreError::SnapshotCorrupted {
                reason: format!(
                    "快照校验和不匹配：期望 {:016x}，实际 {:016x}",
                    expected, actual
                ),
            });
        }
        Ok(actual)
    }
}

fn sha256_bytes(input: &[u8]) -> [u8; DIGEST_LEN] {
    let mut state = SHA256_INIT;
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            let offset = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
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

    let mut out = [0u8; DIGEST_LEN];
    for (idx, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let off = idx * 4;
        out[off..off + 4].copy_from_slice(&bytes);
    }
    out
}

fn nibble_to_hex(n: u8) -> char {
    match n & 0x0f {
        0 => '0',
        1 => '1',
        2 => '2',
        3 => '3',
        4 => '4',
        5 => '5',
        6 => '6',
        7 => '7',
        8 => '8',
        9 => '9',
        10 => 'a',
        11 => 'b',
        12 => 'c',
        13 => 'd',
        14 => 'e',
        _ => 'f',
    }
}

fn hex_to_nibble(b: u8) -> Result<u8, CasStoreError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(CasStoreError::InvalidDigestFormat {
            reason: format!("检测到非法十六进制字符：0x{:02x}", b),
        }),
    }
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
