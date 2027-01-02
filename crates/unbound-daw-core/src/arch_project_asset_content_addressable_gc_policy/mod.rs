use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ContentDigest([u8; 32]);

impl ContentDigest {
    pub fn from_raw_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn from_hex(hex_str: &str) -> Result<Self, CasGcError> {
        let trimmed = hex_str.trim();
        if trimmed.len() != 64 {
            return Err(CasGcError::InvalidDigestFormat(trimmed.len()));
        }
        let mut out = [0u8; 32];
        let raw = trimmed.as_bytes();
        for idx in 0..32 {
            let hi =
                decode_hex_nibble(raw[idx * 2]).ok_or(CasGcError::InvalidDigestHexChar(idx * 2))?;
            let lo = decode_hex_nibble(raw[idx * 2 + 1])
                .ok_or(CasGcError::InvalidDigestHexChar(idx * 2 + 1))?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    pub fn to_hex(&self) -> String {
        let mut buf = String::with_capacity(64);
        let digits = b"0123456789abcdef";
        for &byte in &self.0 {
            buf.push(digits[(byte >> 4) as usize] as char);
            buf.push(digits[(byte & 0x0f) as usize] as char);
        }
        buf
    }

    pub fn short_hex(&self) -> String {
        self.to_hex().chars().take(12).collect()
    }

    pub fn compute_deterministic(kind: AssetKind, payload: &[u8]) -> Self {
        let mut lanes: [u64; 4] = [
            0x6a09e667f3bcc908 ^ (kind.namespace_tag() as u64).wrapping_mul(0x9e3779b97f4a7c15),
            0xbb67ae8584caa73b ^ (payload.len() as u64).wrapping_mul(0xbf58476d1ce4e5b9),
            0x3c6ef372fe94f82b ^ 0x94d049bb133111eb,
            0xa54ff53a5f1d36f1 ^ (kind.eviction_priority() as u64).wrapping_mul(0x517cc1b727220a95),
        ];
        for (pos, chunk) in payload.chunks(8).enumerate() {
            let mut block = 0u64;
            for (offset, &b) in chunk.iter().enumerate() {
                block |= (b as u64) << (offset * 8);
            }
            let target = pos & 3;
            lanes[target] =
                mix_u64(lanes[target] ^ block ^ (pos as u64).wrapping_mul(0x9e3779b97f4a7c15));
            let neighbor = (target + 1) & 3;
            lanes[neighbor] = lanes[neighbor].wrapping_add(lanes[target].rotate_left(17));
        }
        for round in 0..4 {
            lanes[round] = mix_u64(
                lanes[round]
                    ^ lanes[(round + 1) & 3].rotate_left(13)
                    ^ lanes[(round + 2) & 3].wrapping_add(lanes[(round + 3) & 3]),
            );
        }
        let mut bytes = [0u8; 32];
        for (lane_idx, lane) in lanes.iter().enumerate() {
            bytes[lane_idx * 8..lane_idx * 8 + 8].copy_from_slice(&lane.to_le_bytes());
        }
        Self(bytes)
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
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

fn mix_u64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

fn invalid_cfg(detail: impl Into<String>) -> CasGcError {
    CasGcError::InvalidPolicyConfig(detail.into())
}

fn require_non_empty(val: &str, field_zh: &'static str) -> Result<(), CasGcError> {
    if val.trim().is_empty() {
        return Err(CasGcError::EmptyIdentifier(field_zh));
    }
    Ok(())
}

fn revive_record(rec: &mut AssetRecord, now_secs: u64) {
    rec.last_accessed_secs = now_secs;
    if !rec.lifecycle.is_active() {
        rec.lifecycle = AssetLifecycleState::Active;
        rec.resurrection_count = rec.resurrection_count.saturating_add(1);
    }
}

fn bump_defer(map: &mut BTreeMap<SweepDeferralReason, usize>, reason: SweepDeferralReason) {
    *map.entry(reason).or_insert(0) += 1;
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AssetKind {
    WaveformCache,
    ProjectSnapshot,
    MidiSequenceBlob,
    ImpulseResponse,
    AudioSample,
}

impl AssetKind {
    pub fn eviction_priority(&self) -> u8 {
        match self {
            Self::WaveformCache => 1,
            Self::ProjectSnapshot => 2,
            Self::MidiSequenceBlob => 3,
            Self::ImpulseResponse => 4,
            Self::AudioSample => 5,
        }
    }

    pub fn default_grace_period_secs(&self) -> u64 {
        match self {
            Self::WaveformCache => 600,
            Self::ProjectSnapshot => 3600,
            Self::MidiSequenceBlob => 7200,
            Self::ImpulseResponse => 43200,
            Self::AudioSample => 86400,
        }
    }

    pub fn namespace_tag(&self) -> u8 {
        match self {
            Self::WaveformCache => 11,
            Self::ProjectSnapshot => 23,
            Self::MidiSequenceBlob => 37,
            Self::ImpulseResponse => 53,
            Self::AudioSample => 71,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::WaveformCache => "波形峰值缓存",
            Self::ProjectSnapshot => "工程状态快照",
            Self::MidiSequenceBlob => "MIDI 序列数据块",
            Self::ImpulseResponse => "卷积脉冲响应",
            Self::AudioSample => "音频采样资产",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AssetLifecycleState {
    Active,
    MarkedOrphan {
        marked_at_secs: u64,
        mark_epoch: u64,
    },
    Quarantined {
        quarantined_at_secs: u64,
        grace_expires_at_secs: u64,
        mark_epoch: u64,
    },
    Reclaimed {
        reclaimed_at_secs: u64,
        mark_epoch: u64,
    },
}

impl AssetLifecycleState {
    pub fn occupies_storage(&self) -> bool {
        !matches!(self, Self::Reclaimed { .. })
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Active)
    }

    pub fn is_quarantined(&self) -> bool {
        matches!(self, Self::Quarantined { .. })
    }

    pub fn is_reclaimed(&self) -> bool {
        matches!(self, Self::Reclaimed { .. })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetRecord {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub size_bytes: u64,
    pub created_at_secs: u64,
    pub last_accessed_secs: u64,
    pub owner_project: String,
    pub derived_from: Option<ContentDigest>,
    pub dependencies: BTreeSet<ContentDigest>,
    pub lifecycle: AssetLifecycleState,
    pub resurrection_count: u32,
    pub integrity_checks_passed: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetRegistrationInput {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub size_bytes: u64,
    pub owner_project: String,
    pub derived_from: Option<ContentDigest>,
    pub dependencies: BTreeSet<ContentDigest>,
    pub now_secs: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RootKind {
    Strong,
    UndoStack,
    Weak,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcRoot {
    pub root_id: String,
    pub project_id: String,
    pub kind: RootKind,
    pub target_digest: ContentDigest,
    pub registered_at_secs: u64,
    pub undo_depth: Option<u32>,
    pub expires_at_secs: Option<u64>,
}

impl GcRoot {
    pub fn is_expired(&self, now_secs: u64) -> bool {
        self.expires_at_secs.is_some_and(|limit| now_secs >= limit)
    }

    pub fn is_active_under_policy(
        &self,
        now_secs: u64,
        ignore_weak: bool,
        max_undo_depth: Option<u32>,
    ) -> bool {
        if self.is_expired(now_secs) {
            return false;
        }
        match self.kind {
            RootKind::Strong => true,
            RootKind::Weak => !ignore_weak,
            RootKind::UndoStack => match (max_undo_depth, self.undo_depth) {
                (Some(limit), Some(depth)) => depth <= limit,
                (Some(_), None) => false,
                (None, _) => true,
            },
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AssetReferenceSnapshot {
    pub strong_direct: usize,
    pub strong_transitive: usize,
    pub undo_direct: usize,
    pub undo_transitive: usize,
    pub weak_direct: usize,
    pub weak_transitive: usize,
    pub active_pin_count: usize,
    pub referencing_projects: BTreeSet<String>,
    pub pinned_projects: BTreeSet<String>,
}

impl AssetReferenceSnapshot {
    pub fn strong_total(&self) -> usize {
        self.strong_direct + self.strong_transitive
    }

    pub fn undo_total(&self) -> usize {
        self.undo_direct + self.undo_transitive
    }

    pub fn weak_total(&self) -> usize {
        self.weak_direct + self.weak_transitive
    }

    pub fn is_protected(&self) -> bool {
        self.strong_total() > 0
            || self.undo_total() > 0
            || self.weak_total() > 0
            || self.active_pin_count > 0
    }

    pub fn is_cross_project_shared(&self) -> bool {
        let mut union = self.referencing_projects.clone();
        union.extend(self.pinned_projects.iter().cloned());
        union.len() >= 2
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PinScope {
    ProjectShared,
    TemplateLibrary,
    RenderFreezeLock,
    UserExplicit,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetPin {
    pub pin_id: String,
    pub digest: ContentDigest,
    pub scope: PinScope,
    pub project_ids: BTreeSet<String>,
    pub created_at_secs: u64,
    pub expires_at_secs: Option<u64>,
}

impl AssetPin {
    pub fn is_active(&self, now_secs: u64) -> bool {
        !self.project_ids.is_empty() && self.expires_at_secs.is_none_or(|limit| now_secs < limit)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum QuotaPressureLevel {
    Normal,
    Advisory,
    High,
    Critical,
    Emergency,
}

impl QuotaPressureLevel {
    pub fn ignores_weak_roots(&self) -> bool {
        matches!(self, Self::High | Self::Critical | Self::Emergency)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DiskQuotaPolicy {
    pub total_capacity_bytes: u64,
    pub advisory_pct: u8,
    pub high_pct: u8,
    pub critical_pct: u8,
    pub emergency_pct: u8,
    pub per_kind_soft_limits: BTreeMap<AssetKind, u64>,
}

impl Default for DiskQuotaPolicy {
    fn default() -> Self {
        Self {
            total_capacity_bytes: 50 * 1024 * 1024 * 1024,
            advisory_pct: 70,
            high_pct: 82,
            critical_pct: 90,
            emergency_pct: 96,
            per_kind_soft_limits: BTreeMap::from([
                (AssetKind::WaveformCache, 2 * 1024 * 1024 * 1024),
                (AssetKind::ProjectSnapshot, 4 * 1024 * 1024 * 1024),
                (AssetKind::MidiSequenceBlob, 512 * 1024 * 1024),
                (AssetKind::ImpulseResponse, 4 * 1024 * 1024 * 1024),
                (AssetKind::AudioSample, 40 * 1024 * 1024 * 1024),
            ]),
        }
    }
}

impl DiskQuotaPolicy {
    pub fn validate(&self) -> Result<(), CasGcError> {
        if self.total_capacity_bytes == 0 {
            return Err(invalid_cfg("磁盘配额总容量必须大于零"));
        }
        if self.advisory_pct == 0
            || self.advisory_pct >= self.high_pct
            || self.high_pct >= self.critical_pct
            || self.critical_pct >= self.emergency_pct
            || self.emergency_pct > 100
        {
            return Err(invalid_cfg(
                "配额水位阈值必须满足 0 < 预警 < 高压 < 危急 < 紧急 <= 100",
            ));
        }
        for (kind, &limit) in &self.per_kind_soft_limits {
            if limit == 0 || limit > self.total_capacity_bytes {
                return Err(invalid_cfg(format!(
                    "资产类别「{}」的软配额上限必须在 1 字节至总容量之间",
                    kind.label_zh()
                )));
            }
        }
        Ok(())
    }

    pub fn evaluate_pressure(&self, used_bytes: u64) -> QuotaPressureLevel {
        if self.total_capacity_bytes == 0 {
            return QuotaPressureLevel::Emergency;
        }
        let pct = (used_bytes as u128)
            .saturating_mul(100)
            .checked_div(self.total_capacity_bytes as u128)
            .map_or(100, |v| v);
        match pct {
            p if p >= self.emergency_pct as u128 => QuotaPressureLevel::Emergency,
            p if p >= self.critical_pct as u128 => QuotaPressureLevel::Critical,
            p if p >= self.high_pct as u128 => QuotaPressureLevel::High,
            p if p >= self.advisory_pct as u128 => QuotaPressureLevel::Advisory,
            _ => QuotaPressureLevel::Normal,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AudioTransportState {
    Stopped,
    Playing,
    Recording,
    OfflineBouncing,
}

impl AudioTransportState {
    pub fn allows_physical_reclaim(&self) -> bool {
        matches!(self, Self::Stopped | Self::Playing)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcThrottleBudget {
    pub max_assets_per_tick: usize,
    pub max_bytes_reclaim_per_tick: u64,
    pub max_io_budget_us: u64,
    pub estimated_us_per_quarantine: u64,
    pub estimated_us_per_unlink: u64,
    pub estimated_us_per_mib_reclaim: u64,
    pub playing_throttle_pct: u8,
    pub high_pressure_grace_scale_pct: u8,
    pub emergency_grace_scale_pct: u8,
    pub critical_undo_max_depth: u32,
    pub emergency_undo_max_depth: u32,
    pub grace_period_overrides: BTreeMap<AssetKind, u64>,
    pub tombstone_retention_secs: u64,
    pub max_audit_entries: usize,
}

impl Default for GcThrottleBudget {
    fn default() -> Self {
        Self {
            max_assets_per_tick: 64,
            max_bytes_reclaim_per_tick: 512 * 1024 * 1024,
            max_io_budget_us: 20_000,
            estimated_us_per_quarantine: 120,
            estimated_us_per_unlink: 450,
            estimated_us_per_mib_reclaim: 80,
            playing_throttle_pct: 25,
            high_pressure_grace_scale_pct: 50,
            emergency_grace_scale_pct: 10,
            critical_undo_max_depth: 16,
            emergency_undo_max_depth: 4,
            grace_period_overrides: BTreeMap::new(),
            tombstone_retention_secs: 7 * 86400,
            max_audit_entries: 256,
        }
    }
}

impl GcThrottleBudget {
    pub fn validate(&self) -> Result<(), CasGcError> {
        if self.max_assets_per_tick == 0
            || self.max_bytes_reclaim_per_tick == 0
            || self.max_io_budget_us == 0
            || self.max_audit_entries == 0
        {
            return Err(invalid_cfg(
                "增量回收资产数、字节数、I/O 预算与审计容量均须大于零",
            ));
        }
        if self.playing_throttle_pct == 0
            || self.playing_throttle_pct > 100
            || self.high_pressure_grace_scale_pct == 0
            || self.high_pressure_grace_scale_pct > 100
        {
            return Err(invalid_cfg(
                "播放态节流比例与高压态宽限期缩放比例必须在 1 至 100 之间",
            ));
        }
        if self.emergency_grace_scale_pct > self.high_pressure_grace_scale_pct {
            return Err(invalid_cfg("紧急态宽限期缩放比例不得高于高压态缩放比例"));
        }
        if self.emergency_undo_max_depth > self.critical_undo_max_depth {
            return Err(invalid_cfg("紧急态撤销栈保留深度不得大于危急态保留深度"));
        }
        Ok(())
    }

    pub fn effective_grace_secs(&self, kind: AssetKind, pressure: QuotaPressureLevel) -> u64 {
        let base = self
            .grace_period_overrides
            .get(&kind)
            .copied()
            .map_or_else(|| kind.default_grace_period_secs(), |v| v);
        let scale_pct = match pressure {
            QuotaPressureLevel::Normal | QuotaPressureLevel::Advisory => 100u64,
            QuotaPressureLevel::High => self.high_pressure_grace_scale_pct as u64,
            QuotaPressureLevel::Critical | QuotaPressureLevel::Emergency => {
                self.emergency_grace_scale_pct as u64
            }
        };
        if scale_pct == 0 {
            return 0;
        }
        let scaled = (base as u128).saturating_mul(scale_pct as u128) / 100;
        scaled.max(u128::from(base > 0)) as u64
    }

    pub fn effective_tick_limits(
        &self,
        transport: AudioTransportState,
        pressure: QuotaPressureLevel,
    ) -> EffectiveTickBudget {
        if !transport.allows_physical_reclaim() {
            return EffectiveTickBudget {
                max_assets: 0,
                max_bytes: 0,
                max_io_us: 0,
            };
        }
        let scale_pct: u64 = match (transport, pressure) {
            (AudioTransportState::Playing, QuotaPressureLevel::Emergency) => {
                (self.playing_throttle_pct as u64).max(50)
            }
            (AudioTransportState::Playing, _) => self.playing_throttle_pct as u64,
            (AudioTransportState::Stopped, QuotaPressureLevel::Emergency) => 200,
            (AudioTransportState::Stopped, QuotaPressureLevel::Critical) => 150,
            (AudioTransportState::Stopped, _) => 100,
            _ => 0,
        };
        let scale = |val: u64| (((val as u128) * (scale_pct as u128)) / 100).max(1) as u64;
        EffectiveTickBudget {
            max_assets: scale(self.max_assets_per_tick as u64) as usize,
            max_bytes: scale(self.max_bytes_reclaim_per_tick),
            max_io_us: scale(self.max_io_budget_us),
        }
    }

    pub fn estimate_unlink_cost_us(&self, size_bytes: u64) -> u64 {
        let mib = size_bytes.div_ceil(1024 * 1024);
        self.estimated_us_per_unlink
            .saturating_add(mib.saturating_mul(self.estimated_us_per_mib_reclaim))
    }

    pub fn undo_depth_limit(&self, pressure: QuotaPressureLevel) -> Option<u32> {
        match pressure {
            QuotaPressureLevel::Critical => Some(self.critical_undo_max_depth),
            QuotaPressureLevel::Emergency => Some(self.emergency_undo_max_depth),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EffectiveTickBudget {
    pub max_assets: usize,
    pub max_bytes: u64,
    pub max_io_us: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuotaReport {
    pub total_capacity_bytes: u64,
    pub occupied_bytes: u64,
    pub active_bytes: u64,
    pub marked_orphan_bytes: u64,
    pub quarantined_bytes: u64,
    pub usage_permille: u32,
    pub pressure: QuotaPressureLevel,
    pub per_kind_bytes: BTreeMap<AssetKind, u64>,
    pub exceeded_soft_limits: BTreeSet<AssetKind>,
    pub reclaimable_bytes: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SweepDeferralReason {
    TransportRecording,
    TransportOfflineBouncing,
    GracePeriodPending,
    AssetCountBudgetExhausted,
    ByteBudgetExhausted,
    IoTimeBudgetExhausted,
    ProtectedByRootOrPin,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MarkPhaseReport {
    pub mark_epoch: u64,
    pub evaluated_assets: usize,
    pub active_reachable_assets: usize,
    pub newly_marked_orphans: Vec<ContentDigest>,
    pub resurrected_assets: Vec<ContentDigest>,
    pub cross_project_protected_count: usize,
    pub ignored_weak_roots: usize,
    pub truncated_undo_roots: usize,
    pub expired_roots_pruned: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantinePhaseReport {
    pub mark_epoch: u64,
    pub newly_quarantined: Vec<ContentDigest>,
    pub resurrected_before_quarantine: Vec<ContentDigest>,
    pub deferred_by_budget: usize,
    pub estimated_io_us: u64,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SweepPhaseReport {
    pub mark_epoch: u64,
    pub dry_run: bool,
    pub reclaimed_digests: Vec<ContentDigest>,
    pub reclaimed_bytes: u64,
    pub resurrected_before_sweep: Vec<ContentDigest>,
    pub estimated_io_us: u64,
    pub deferred_counts: BTreeMap<SweepDeferralReason, usize>,
    pub tombstones_compacted: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcCycleReport {
    pub mark_epoch: u64,
    pub executed_at_secs: u64,
    pub dry_run: bool,
    pub transport_state: AudioTransportState,
    pub quota_before: QuotaReport,
    pub quota_after: QuotaReport,
    pub mark: MarkPhaseReport,
    pub quarantine: QuarantinePhaseReport,
    pub sweep: SweepPhaseReport,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcAuditEntry {
    pub mark_epoch: u64,
    pub timestamp_secs: u64,
    pub pressure_before: QuotaPressureLevel,
    pub pressure_after: QuotaPressureLevel,
    pub newly_marked: usize,
    pub newly_quarantined: usize,
    pub reclaimed_assets: usize,
    pub reclaimed_bytes: u64,
    pub resurrected_assets: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IntegrityAuditReport {
    pub total_records: usize,
    pub occupied_records: usize,
    pub reclaimed_tombstones: usize,
    pub active_roots: usize,
    pub active_pins: usize,
    pub violations: Vec<String>,
}

impl IntegrityAuditReport {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantinedAssetEntry {
    pub digest: ContentDigest,
    pub kind: AssetKind,
    pub size_bytes: u64,
    pub grace_expires_at_secs: u64,
    pub remaining_grace_secs: u64,
    pub mark_epoch: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CasGcError {
    InvalidDigestFormat(usize),
    InvalidDigestHexChar(usize),
    InvalidPolicyConfig(String),
    EmptyIdentifier(&'static str),
    ZeroSizeAsset(ContentDigest),
    SelfDependencyNotAllowed(ContentDigest),
    MissingDependencyAsset {
        asset: ContentDigest,
        dependency: ContentDigest,
    },
    AssetMetadataConflict {
        digest: ContentDigest,
        detail: String,
    },
    AssetNotFound(ContentDigest),
    AssetAlreadyReclaimed(ContentDigest),
    DuplicateRootId(String),
    RootNotFound(String),
    UndoRootMissingDepth(String),
    DuplicatePinId(String),
    PinNotFound(String),
    CrossProjectPinDetachBlocked {
        pin_id: String,
        remaining_projects: usize,
    },
    TimestampRegression {
        previous_secs: u64,
        provided_secs: u64,
    },
    IntegrityMismatch {
        digest: ContentDigest,
        computed: ContentDigest,
    },
}

impl fmt::Display for CasGcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDigestFormat(len) => {
                write!(
                    f,
                    "内容寻址摘要长度无效：实际为 {} 字符，须为 64 位十六进制",
                    len
                )
            }
            Self::InvalidDigestHexChar(pos) => {
                write!(f, "内容寻址摘要在第 {} 个字符处包含非法十六进制字符", pos)
            }
            Self::InvalidPolicyConfig(detail) => write!(f, "垃圾回收策略配置无效：{}", detail),
            Self::EmptyIdentifier(field) => write!(f, "字段「{}」不能为空或仅含空白字符", field),
            Self::ZeroSizeAsset(d) => write!(f, "资产 {} 的字节大小必须大于零", d.short_hex()),
            Self::SelfDependencyNotAllowed(d) => {
                write!(f, "资产 {} 不允许声明指向自身的循环依赖", d.short_hex())
            }
            Self::MissingDependencyAsset { asset, dependency } => write!(
                f,
                "资产 {} 声明的依赖项 {} 不存在或已被回收",
                asset.short_hex(),
                dependency.short_hex()
            ),
            Self::AssetMetadataConflict { digest, detail } => {
                write!(
                    f,
                    "内容寻址资产 {} 元数据冲突：{}",
                    digest.short_hex(),
                    detail
                )
            }
            Self::AssetNotFound(d) => write!(f, "未找到指定的内容寻址资产 {}", d.short_hex()),
            Self::AssetAlreadyReclaimed(d) => {
                write!(
                    f,
                    "资产 {} 已完成物理回收，无法恢复或挂载引用",
                    d.short_hex()
                )
            }
            Self::DuplicateRootId(id) => write!(f, "引用根标识「{}」已存在", id),
            Self::RootNotFound(id) => write!(f, "未找到指定的引用根「{}」", id),
            Self::UndoRootMissingDepth(id) => {
                write!(f, "撤销栈引用根「{}」必须指定有效的栈深度序号", id)
            }
            Self::DuplicatePinId(id) => write!(f, "跨工程钉选标识「{}」已存在", id),
            Self::PinNotFound(id) => write!(f, "未找到指定的资产钉选记录「{}」", id),
            Self::CrossProjectPinDetachBlocked {
                pin_id,
                remaining_projects,
            } => write!(
                f,
                "钉选记录「{}」仍被 {} 个工程共享保护，禁止非强制移除",
                pin_id, remaining_projects
            ),
            Self::TimestampRegression {
                previous_secs,
                provided_secs,
            } => write!(
                f,
                "逻辑时钟不允许倒退：上次 {} 秒，本次 {} 秒",
                previous_secs, provided_secs
            ),
            Self::IntegrityMismatch { digest, computed } => write!(
                f,
                "资产内容摘要校验失败：登记 {}，实测 {}",
                digest.short_hex(),
                computed.short_hex()
            ),
        }
    }
}

impl std::error::Error for CasGcError {}

#[derive(Clone, Debug)]
pub struct CasGcPolicyEngine {
    quota_policy: DiskQuotaPolicy,
    throttle_budget: GcThrottleBudget,
    assets: BTreeMap<ContentDigest, AssetRecord>,
    roots: BTreeMap<String, GcRoot>,
    pins: BTreeMap<String, AssetPin>,
    mark_epoch: u64,
    last_clock_secs: u64,
    audit_log: VecDeque<GcAuditEntry>,
}

impl CasGcPolicyEngine {
    pub fn new(
        quota_policy: DiskQuotaPolicy,
        throttle_budget: GcThrottleBudget,
    ) -> Result<Self, CasGcError> {
        quota_policy.validate()?;
        throttle_budget.validate()?;
        Ok(Self {
            quota_policy,
            throttle_budget,
            assets: BTreeMap::new(),
            roots: BTreeMap::new(),
            pins: BTreeMap::new(),
            mark_epoch: 0,
            last_clock_secs: 0,
            audit_log: VecDeque::new(),
        })
    }

    pub fn current_epoch(&self) -> u64 {
        self.mark_epoch
    }

    pub fn audit_log(&self) -> &VecDeque<GcAuditEntry> {
        &self.audit_log
    }

    pub fn asset_record(&self, digest: &ContentDigest) -> Option<&AssetRecord> {
        self.assets.get(digest)
    }

    fn advance_clock(&mut self, now_secs: u64) -> Result<(), CasGcError> {
        if now_secs < self.last_clock_secs {
            return Err(CasGcError::TimestampRegression {
                previous_secs: self.last_clock_secs,
                provided_secs: now_secs,
            });
        }
        self.last_clock_secs = now_secs;
        Ok(())
    }

    fn is_live_asset(&self, digest: &ContentDigest) -> bool {
        self.assets
            .get(digest)
            .is_some_and(|rec| rec.lifecycle.occupies_storage())
    }

    fn collect_reachable_subgraph(&self, start: ContentDigest) -> Vec<(ContentDigest, bool)> {
        let (mut visited, mut queue, mut reached) =
            (BTreeSet::new(), VecDeque::from([(start, true)]), Vec::new());
        while let Some((digest, is_direct)) = queue.pop_front() {
            if !visited.insert(digest) {
                continue;
            }
            let Some(rec) = self.assets.get(&digest) else {
                continue;
            };
            if !rec.lifecycle.occupies_storage() {
                continue;
            }
            reached.push((digest, is_direct));
            for dep in rec.dependencies.iter().chain(rec.derived_from.iter()) {
                if !visited.contains(dep) {
                    queue.push_back((*dep, false));
                }
            }
        }
        reached
    }

    pub fn register_asset(&mut self, input: AssetRegistrationInput) -> Result<bool, CasGcError> {
        require_non_empty(&input.owner_project, "所属工程标识")?;
        if input.size_bytes == 0 {
            return Err(CasGcError::ZeroSizeAsset(input.digest));
        }
        if input.derived_from == Some(input.digest) || input.dependencies.contains(&input.digest) {
            return Err(CasGcError::SelfDependencyNotAllowed(input.digest));
        }
        self.advance_clock(input.now_secs)?;

        for dep in input.derived_from.iter().chain(input.dependencies.iter()) {
            if !self.is_live_asset(dep) {
                return Err(CasGcError::MissingDependencyAsset {
                    asset: input.digest,
                    dependency: *dep,
                });
            }
        }

        let prev_resurrections = match self.assets.get_mut(&input.digest) {
            Some(existing) if existing.lifecycle.is_reclaimed() => existing.resurrection_count,
            Some(existing) => {
                if existing.kind != input.kind || existing.size_bytes != input.size_bytes {
                    return Err(CasGcError::AssetMetadataConflict {
                        digest: input.digest,
                        detail: format!(
                            "已登记类型为「{}」({} 字节)，新写入类型为「{}」({} 字节)",
                            existing.kind.label_zh(),
                            existing.size_bytes,
                            input.kind.label_zh(),
                            input.size_bytes
                        ),
                    });
                }
                existing.dependencies.extend(input.dependencies);
                if existing.derived_from.is_none() {
                    existing.derived_from = input.derived_from;
                }
                revive_record(existing, input.now_secs);
                return Ok(false);
            }
            None => 0,
        };

        self.assets.insert(
            input.digest,
            AssetRecord {
                digest: input.digest,
                kind: input.kind,
                size_bytes: input.size_bytes,
                created_at_secs: input.now_secs,
                last_accessed_secs: input.now_secs,
                owner_project: input.owner_project,
                derived_from: input.derived_from,
                dependencies: input.dependencies,
                lifecycle: AssetLifecycleState::Active,
                resurrection_count: prev_resurrections,
                integrity_checks_passed: 0,
            },
        );
        Ok(true)
    }

    pub fn ingest_payload(
        &mut self,
        kind: AssetKind,
        payload: &[u8],
        owner_project: String,
        derived_from: Option<ContentDigest>,
        dependencies: BTreeSet<ContentDigest>,
        now_secs: u64,
    ) -> Result<(ContentDigest, bool), CasGcError> {
        let digest = ContentDigest::compute_deterministic(kind, payload);
        let inserted = self.register_asset(AssetRegistrationInput {
            digest,
            kind,
            size_bytes: payload.len() as u64,
            owner_project,
            derived_from,
            dependencies,
            now_secs,
        })?;
        Ok((digest, inserted))
    }

    pub fn verify_asset_payload(
        &mut self,
        digest: &ContentDigest,
        payload: &[u8],
        now_secs: u64,
    ) -> Result<(), CasGcError> {
        self.advance_clock(now_secs)?;
        let record = self
            .assets
            .get_mut(digest)
            .ok_or(CasGcError::AssetNotFound(*digest))?;
        if record.lifecycle.is_reclaimed() {
            return Err(CasGcError::AssetAlreadyReclaimed(*digest));
        }
        let computed = ContentDigest::compute_deterministic(record.kind, payload);
        if computed != *digest {
            return Err(CasGcError::IntegrityMismatch {
                digest: *digest,
                computed,
            });
        }
        if payload.len() as u64 != record.size_bytes {
            return Err(CasGcError::AssetMetadataConflict {
                digest: *digest,
                detail: format!(
                    "实测载荷长度 {} 字节与登记大小 {} 字节不一致",
                    payload.len(),
                    record.size_bytes
                ),
            });
        }
        record.last_accessed_secs = now_secs;
        record.integrity_checks_passed = record.integrity_checks_passed.saturating_add(1);
        Ok(())
    }

    pub fn register_root(&mut self, root: GcRoot) -> Result<(), CasGcError> {
        require_non_empty(&root.root_id, "引用根标识")?;
        require_non_empty(&root.project_id, "工程标识")?;
        if root.kind == RootKind::UndoStack && root.undo_depth.is_none() {
            return Err(CasGcError::UndoRootMissingDepth(root.root_id));
        }
        if self.roots.contains_key(&root.root_id) {
            return Err(CasGcError::DuplicateRootId(root.root_id));
        }
        self.advance_clock(root.registered_at_secs)?;

        let asset = self
            .assets
            .get_mut(&root.target_digest)
            .ok_or(CasGcError::AssetNotFound(root.target_digest))?;
        if asset.lifecycle.is_reclaimed() {
            return Err(CasGcError::AssetAlreadyReclaimed(root.target_digest));
        }
        revive_record(asset, root.registered_at_secs);
        self.roots.insert(root.root_id.clone(), root);
        Ok(())
    }

    pub fn unregister_root(&mut self, root_id: &str) -> Result<GcRoot, CasGcError> {
        self.roots
            .remove(root_id)
            .ok_or_else(|| CasGcError::RootNotFound(root_id.to_string()))
    }

    pub fn pin_asset(&mut self, pin: AssetPin) -> Result<(), CasGcError> {
        require_non_empty(&pin.pin_id, "钉选标识")?;
        if pin.project_ids.is_empty() || pin.project_ids.iter().any(|p| p.trim().is_empty()) {
            return Err(CasGcError::EmptyIdentifier("钉选关联工程集合"));
        }
        if self.pins.contains_key(&pin.pin_id) {
            return Err(CasGcError::DuplicatePinId(pin.pin_id));
        }
        self.advance_clock(pin.created_at_secs)?;

        let asset = self
            .assets
            .get_mut(&pin.digest)
            .ok_or(CasGcError::AssetNotFound(pin.digest))?;
        if asset.lifecycle.is_reclaimed() {
            return Err(CasGcError::AssetAlreadyReclaimed(pin.digest));
        }
        revive_record(asset, pin.created_at_secs);
        self.pins.insert(pin.pin_id.clone(), pin);
        Ok(())
    }

    pub fn detach_project_from_pin(
        &mut self,
        pin_id: &str,
        project_id: &str,
    ) -> Result<bool, CasGcError> {
        let should_remove = {
            let pin = self
                .pins
                .get_mut(pin_id)
                .ok_or_else(|| CasGcError::PinNotFound(pin_id.to_string()))?;
            pin.project_ids.remove(project_id);
            pin.project_ids.is_empty()
        };
        if should_remove {
            self.pins.remove(pin_id);
        }
        Ok(should_remove)
    }

    pub fn unpin_asset(&mut self, pin_id: &str, force: bool) -> Result<AssetPin, CasGcError> {
        let remaining = self
            .pins
            .get(pin_id)
            .ok_or_else(|| CasGcError::PinNotFound(pin_id.to_string()))?
            .project_ids
            .len();
        if remaining >= 2 && !force {
            return Err(CasGcError::CrossProjectPinDetachBlocked {
                pin_id: pin_id.to_string(),
                remaining_projects: remaining,
            });
        }
        self.pins
            .remove(pin_id)
            .ok_or_else(|| CasGcError::PinNotFound(pin_id.to_string()))
    }

    pub fn expire_stale_pins(&mut self, now_secs: u64) -> Result<Vec<String>, CasGcError> {
        self.advance_clock(now_secs)?;
        let stale_ids: Vec<String> = self
            .pins
            .iter()
            .filter(|(_, pin)| !pin.is_active(now_secs))
            .map(|(id, _)| id.clone())
            .collect();
        self.pins.retain(|_, pin| pin.is_active(now_secs));
        Ok(stale_ids)
    }

    pub fn resurrect_asset(
        &mut self,
        digest: &ContentDigest,
        now_secs: u64,
    ) -> Result<bool, CasGcError> {
        self.advance_clock(now_secs)?;
        let record = self
            .assets
            .get_mut(digest)
            .ok_or(CasGcError::AssetNotFound(*digest))?;
        if record.lifecycle.is_reclaimed() {
            return Err(CasGcError::AssetAlreadyReclaimed(*digest));
        }
        let was_active = record.lifecycle.is_active();
        revive_record(record, now_secs);
        Ok(!was_active)
    }

    pub fn evaluate_quota(&self, now_secs: u64) -> QuotaReport {
        let (mut occupied_bytes, mut active_bytes, mut marked_orphan_bytes) = (0u64, 0u64, 0u64);
        let (mut quarantined_bytes, mut reclaimable_bytes) = (0u64, 0u64);
        let mut per_kind_bytes: BTreeMap<AssetKind, u64> = BTreeMap::new();

        for record in self
            .assets
            .values()
            .filter(|r| r.lifecycle.occupies_storage())
        {
            occupied_bytes = occupied_bytes.saturating_add(record.size_bytes);
            *per_kind_bytes.entry(record.kind).or_insert(0) += record.size_bytes;
            match record.lifecycle {
                AssetLifecycleState::Active => {
                    active_bytes = active_bytes.saturating_add(record.size_bytes);
                }
                AssetLifecycleState::MarkedOrphan { .. } => {
                    marked_orphan_bytes = marked_orphan_bytes.saturating_add(record.size_bytes);
                }
                AssetLifecycleState::Quarantined {
                    grace_expires_at_secs,
                    ..
                } => {
                    quarantined_bytes = quarantined_bytes.saturating_add(record.size_bytes);
                    if grace_expires_at_secs <= now_secs {
                        reclaimable_bytes = reclaimable_bytes.saturating_add(record.size_bytes);
                    }
                }
                AssetLifecycleState::Reclaimed { .. } => {}
            }
        }

        let pressure = self.quota_policy.evaluate_pressure(occupied_bytes);
        let usage_permille = ((occupied_bytes as u128)
            .saturating_mul(1000)
            .checked_div(self.quota_policy.total_capacity_bytes as u128)
            .map_or(1000, |v| v))
        .min(1000) as u32;

        let exceeded_soft_limits = self
            .quota_policy
            .per_kind_soft_limits
            .iter()
            .filter_map(|(k, &limit)| {
                (per_kind_bytes.get(k).copied().map_or(0, |v| v) > limit).then_some(*k)
            })
            .collect();

        QuotaReport {
            total_capacity_bytes: self.quota_policy.total_capacity_bytes,
            occupied_bytes,
            active_bytes,
            marked_orphan_bytes,
            quarantined_bytes,
            usage_permille,
            pressure,
            per_kind_bytes,
            exceeded_soft_limits,
            reclaimable_bytes,
        }
    }

    pub fn compute_reference_map(
        &self,
        now_secs: u64,
        pressure: QuotaPressureLevel,
    ) -> (
        BTreeMap<ContentDigest, AssetReferenceSnapshot>,
        usize,
        usize,
    ) {
        let ignore_weak = pressure.ignores_weak_roots();
        let max_undo_depth = self.throttle_budget.undo_depth_limit(pressure);
        let mut snapshots: BTreeMap<ContentDigest, AssetReferenceSnapshot> = self
            .assets
            .iter()
            .filter(|(_, r)| r.lifecycle.occupies_storage())
            .map(|(d, _)| (*d, AssetReferenceSnapshot::default()))
            .collect();
        let (mut ignored_weak_roots, mut truncated_undo_roots) = (0usize, 0usize);

        for root in self.roots.values() {
            if root.is_expired(now_secs) {
                continue;
            }
            if root.kind == RootKind::Weak && ignore_weak {
                ignored_weak_roots += 1;
                continue;
            }
            if root.kind == RootKind::UndoStack
                && !root.is_active_under_policy(now_secs, ignore_weak, max_undo_depth)
            {
                truncated_undo_roots += 1;
                continue;
            }
            for (digest, is_direct) in self.collect_reachable_subgraph(root.target_digest) {
                if let Some(snap) = snapshots.get_mut(&digest) {
                    match (root.kind, is_direct) {
                        (RootKind::Strong, true) => snap.strong_direct += 1,
                        (RootKind::Strong, false) => snap.strong_transitive += 1,
                        (RootKind::UndoStack, true) => snap.undo_direct += 1,
                        (RootKind::UndoStack, false) => snap.undo_transitive += 1,
                        (RootKind::Weak, true) => snap.weak_direct += 1,
                        (RootKind::Weak, false) => snap.weak_transitive += 1,
                    }
                    snap.referencing_projects.insert(root.project_id.clone());
                }
            }
        }

        for pin in self.pins.values().filter(|p| p.is_active(now_secs)) {
            for (digest, _) in self.collect_reachable_subgraph(pin.digest) {
                if let Some(snap) = snapshots.get_mut(&digest) {
                    snap.active_pin_count += 1;
                    snap.pinned_projects.extend(pin.project_ids.iter().cloned());
                }
            }
        }

        (snapshots, ignored_weak_roots, truncated_undo_roots)
    }

    pub fn run_mark_phase(
        &mut self,
        now_secs: u64,
        dry_run: bool,
    ) -> Result<MarkPhaseReport, CasGcError> {
        self.advance_clock(now_secs)?;
        let quota = self.evaluate_quota(now_secs);
        let next_epoch = self.mark_epoch.saturating_add(1);
        if !dry_run {
            self.mark_epoch = next_epoch;
        }

        let expired_roots_pruned = self
            .roots
            .values()
            .filter(|r| r.is_expired(now_secs))
            .count();
        if !dry_run && expired_roots_pruned > 0 {
            self.roots.retain(|_, r| !r.is_expired(now_secs));
        }

        let (ref_map, ignored_weak_roots, truncated_undo_roots) =
            self.compute_reference_map(now_secs, quota.pressure);

        let (mut evaluated_assets, mut active_reachable_assets, mut cross_project_protected_count) =
            (0usize, 0usize, 0usize);
        let (mut newly_marked_orphans, mut resurrected_assets) = (Vec::new(), Vec::new());

        for (digest, record) in &mut self.assets {
            if !record.lifecycle.occupies_storage() {
                continue;
            }
            evaluated_assets += 1;
            let snap = ref_map.get(digest);
            if snap.is_some_and(AssetReferenceSnapshot::is_cross_project_shared) {
                cross_project_protected_count += 1;
            }
            if snap.is_some_and(AssetReferenceSnapshot::is_protected) {
                active_reachable_assets += 1;
                if !record.lifecycle.is_active() {
                    resurrected_assets.push(*digest);
                    if !dry_run {
                        revive_record(record, now_secs);
                    }
                }
            } else if record.lifecycle.is_active() {
                newly_marked_orphans.push(*digest);
                if !dry_run {
                    record.lifecycle = AssetLifecycleState::MarkedOrphan {
                        marked_at_secs: now_secs,
                        mark_epoch: next_epoch,
                    };
                }
            }
        }

        Ok(MarkPhaseReport {
            mark_epoch: next_epoch,
            evaluated_assets,
            active_reachable_assets,
            newly_marked_orphans,
            resurrected_assets,
            cross_project_protected_count,
            ignored_weak_roots,
            truncated_undo_roots,
            expired_roots_pruned,
        })
    }

    pub fn run_quarantine_phase(
        &mut self,
        now_secs: u64,
        dry_run: bool,
    ) -> Result<QuarantinePhaseReport, CasGcError> {
        self.advance_clock(now_secs)?;
        let quota = self.evaluate_quota(now_secs);
        let (ref_map, _, _) = self.compute_reference_map(now_secs, quota.pressure);

        let mut candidates: Vec<(u8, u64, ContentDigest, AssetKind)> = self
            .assets
            .iter()
            .filter_map(|(digest, rec)| match rec.lifecycle {
                AssetLifecycleState::MarkedOrphan { marked_at_secs, .. } => Some((
                    rec.kind.eviction_priority(),
                    marked_at_secs,
                    *digest,
                    rec.kind,
                )),
                _ => None,
            })
            .collect();
        candidates.sort();

        let (mut newly_quarantined, mut resurrected_before_quarantine) = (Vec::new(), Vec::new());
        let (mut deferred_by_budget, mut estimated_io_us, epoch) = (0usize, 0u64, self.mark_epoch);

        for (_, _, digest, kind) in candidates {
            if ref_map
                .get(&digest)
                .is_some_and(AssetReferenceSnapshot::is_protected)
            {
                resurrected_before_quarantine.push(digest);
                if !dry_run && let Some(rec) = self.assets.get_mut(&digest) {
                    revive_record(rec, now_secs);
                }
                continue;
            }
            let step_cost = self.throttle_budget.estimated_us_per_quarantine;
            if newly_quarantined.len() >= self.throttle_budget.max_assets_per_tick
                || estimated_io_us.saturating_add(step_cost) > self.throttle_budget.max_io_budget_us
            {
                deferred_by_budget += 1;
                continue;
            }
            let grace_secs = self
                .throttle_budget
                .effective_grace_secs(kind, quota.pressure);
            estimated_io_us = estimated_io_us.saturating_add(step_cost);
            newly_quarantined.push(digest);
            if !dry_run && let Some(rec) = self.assets.get_mut(&digest) {
                rec.lifecycle = AssetLifecycleState::Quarantined {
                    quarantined_at_secs: now_secs,
                    grace_expires_at_secs: now_secs.saturating_add(grace_secs),
                    mark_epoch: epoch,
                };
            }
        }

        Ok(QuarantinePhaseReport {
            mark_epoch: epoch,
            newly_quarantined,
            resurrected_before_quarantine,
            deferred_by_budget,
            estimated_io_us,
        })
    }

    pub fn run_sweep_phase(
        &mut self,
        now_secs: u64,
        transport: AudioTransportState,
        dry_run: bool,
    ) -> Result<SweepPhaseReport, CasGcError> {
        self.advance_clock(now_secs)?;
        let quota = self.evaluate_quota(now_secs);
        let (ref_map, _, _) = self.compute_reference_map(now_secs, quota.pressure);
        let mut report = SweepPhaseReport {
            mark_epoch: self.mark_epoch,
            dry_run,
            ..SweepPhaseReport::default()
        };

        if !transport.allows_physical_reclaim() {
            let reason = if transport == AudioTransportState::OfflineBouncing {
                SweepDeferralReason::TransportOfflineBouncing
            } else {
                SweepDeferralReason::TransportRecording
            };
            let pending = self
                .assets
                .values()
                .filter(|r| r.lifecycle.is_quarantined())
                .count();
            if pending > 0 {
                report.deferred_counts.insert(reason, pending);
            }
            return Ok(report);
        }

        let budget = self
            .throttle_budget
            .effective_tick_limits(transport, quota.pressure);
        let mut candidates: Vec<(u8, u64, ContentDigest, u64, u64)> = self
            .assets
            .iter()
            .filter_map(|(digest, rec)| match rec.lifecycle {
                AssetLifecycleState::Quarantined {
                    quarantined_at_secs,
                    grace_expires_at_secs,
                    ..
                } => Some((
                    rec.kind.eviction_priority(),
                    quarantined_at_secs,
                    *digest,
                    rec.size_bytes,
                    grace_expires_at_secs,
                )),
                _ => None,
            })
            .collect();
        candidates.sort();

        for (_, _, digest, size_bytes, grace_expires_at_secs) in candidates {
            if ref_map
                .get(&digest)
                .is_some_and(AssetReferenceSnapshot::is_protected)
            {
                report.resurrected_before_sweep.push(digest);
                bump_defer(
                    &mut report.deferred_counts,
                    SweepDeferralReason::ProtectedByRootOrPin,
                );
                if !dry_run && let Some(rec) = self.assets.get_mut(&digest) {
                    revive_record(rec, now_secs);
                }
                continue;
            }
            let cost_us = self.throttle_budget.estimate_unlink_cost_us(size_bytes);
            let has_reclaimed = !report.reclaimed_digests.is_empty();
            let deferral = if grace_expires_at_secs > now_secs {
                Some(SweepDeferralReason::GracePeriodPending)
            } else if report.reclaimed_digests.len() >= budget.max_assets {
                Some(SweepDeferralReason::AssetCountBudgetExhausted)
            } else if has_reclaimed
                && report.reclaimed_bytes.saturating_add(size_bytes) > budget.max_bytes
            {
                Some(SweepDeferralReason::ByteBudgetExhausted)
            } else if has_reclaimed
                && report.estimated_io_us.saturating_add(cost_us) > budget.max_io_us
            {
                Some(SweepDeferralReason::IoTimeBudgetExhausted)
            } else {
                None
            };
            if let Some(reason) = deferral {
                bump_defer(&mut report.deferred_counts, reason);
                continue;
            }

            report.reclaimed_digests.push(digest);
            report.reclaimed_bytes = report.reclaimed_bytes.saturating_add(size_bytes);
            report.estimated_io_us = report.estimated_io_us.saturating_add(cost_us);
            if !dry_run && let Some(rec) = self.assets.get_mut(&digest) {
                rec.lifecycle = AssetLifecycleState::Reclaimed {
                    reclaimed_at_secs: now_secs,
                    mark_epoch: report.mark_epoch,
                };
            }
        }

        report.tombstones_compacted = self.compact_expired_tombstones(now_secs, dry_run);
        Ok(report)
    }

    fn compact_expired_tombstones(&mut self, now_secs: u64, dry_run: bool) -> usize {
        let retention = self.throttle_budget.tombstone_retention_secs;
        let is_expired = |rec: &AssetRecord| {
            matches!(
                rec.lifecycle,
                AssetLifecycleState::Reclaimed { reclaimed_at_secs, .. }
                if now_secs.saturating_sub(reclaimed_at_secs) >= retention
            )
        };
        let count = self.assets.values().filter(|r| is_expired(r)).count();
        if !dry_run && count > 0 {
            self.assets.retain(|_, r| !is_expired(r));
        }
        count
    }

    pub fn execute_gc_tick(
        &mut self,
        now_secs: u64,
        transport: AudioTransportState,
        dry_run: bool,
    ) -> Result<GcCycleReport, CasGcError> {
        self.advance_clock(now_secs)?;
        if dry_run {
            let mut sandbox = self.clone();
            let mut report = sandbox.execute_gc_tick(now_secs, transport, false)?;
            report.dry_run = true;
            report.sweep.dry_run = true;
            return Ok(report);
        }

        let quota_before = self.evaluate_quota(now_secs);
        let mark = self.run_mark_phase(now_secs, false)?;
        let quarantine = self.run_quarantine_phase(now_secs, false)?;
        let sweep = self.run_sweep_phase(now_secs, transport, false)?;
        let quota_after = self.evaluate_quota(now_secs);

        if self.audit_log.len() >= self.throttle_budget.max_audit_entries {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(GcAuditEntry {
            mark_epoch: mark.mark_epoch,
            timestamp_secs: now_secs,
            pressure_before: quota_before.pressure,
            pressure_after: quota_after.pressure,
            newly_marked: mark.newly_marked_orphans.len(),
            newly_quarantined: quarantine.newly_quarantined.len(),
            reclaimed_assets: sweep.reclaimed_digests.len(),
            reclaimed_bytes: sweep.reclaimed_bytes,
            resurrected_assets: mark.resurrected_assets.len()
                + quarantine.resurrected_before_quarantine.len()
                + sweep.resurrected_before_sweep.len(),
        });

        Ok(GcCycleReport {
            mark_epoch: mark.mark_epoch,
            executed_at_secs: now_secs,
            dry_run: false,
            transport_state: transport,
            quota_before,
            quota_after,
            mark,
            quarantine,
            sweep,
        })
    }

    pub fn list_cross_project_shared_assets(&self, now_secs: u64) -> Vec<ContentDigest> {
        let quota = self.evaluate_quota(now_secs);
        let (ref_map, _, _) = self.compute_reference_map(now_secs, quota.pressure);
        ref_map
            .into_iter()
            .filter_map(|(digest, snap)| snap.is_cross_project_shared().then_some(digest))
            .collect()
    }

    pub fn list_quarantined_manifest(&self, now_secs: u64) -> Vec<QuarantinedAssetEntry> {
        let mut out: Vec<QuarantinedAssetEntry> = self
            .assets
            .iter()
            .filter_map(|(digest, rec)| match rec.lifecycle {
                AssetLifecycleState::Quarantined {
                    grace_expires_at_secs,
                    mark_epoch,
                    ..
                } => Some(QuarantinedAssetEntry {
                    digest: *digest,
                    kind: rec.kind,
                    size_bytes: rec.size_bytes,
                    grace_expires_at_secs,
                    remaining_grace_secs: grace_expires_at_secs.saturating_sub(now_secs),
                    mark_epoch,
                }),
                _ => None,
            })
            .collect();
        out.sort_by_key(|e| (e.remaining_grace_secs, e.kind.eviction_priority(), e.digest));
        out
    }

    pub fn verify_store_invariants(&self, now_secs: u64) -> IntegrityAuditReport {
        let mut violations = Vec::new();
        let quota = self.evaluate_quota(now_secs);
        let (ref_map, _, _) = self.compute_reference_map(now_secs, quota.pressure);
        let (mut occupied_records, mut reclaimed_tombstones, mut sum_bytes) =
            (0usize, 0usize, 0u64);

        for (digest, rec) in &self.assets {
            if rec.size_bytes == 0 {
                violations.push(format!("资产 {} 存在零字节异常记录", digest.short_hex()));
            }
            if !rec.lifecycle.occupies_storage() {
                reclaimed_tombstones += 1;
                continue;
            }
            occupied_records += 1;
            sum_bytes = sum_bytes.saturating_add(rec.size_bytes);
            for dep in rec.derived_from.iter().chain(rec.dependencies.iter()) {
                if !self.is_live_asset(dep) {
                    violations.push(format!(
                        "资产 {} 存在悬空依赖 {}",
                        digest.short_hex(),
                        dep.short_hex()
                    ));
                }
            }
        }
        if sum_bytes != quota.occupied_bytes {
            violations.push(format!(
                "存储占用统计不一致：汇总 {} 字节，配额报告 {} 字节",
                sum_bytes, quota.occupied_bytes
            ));
        }

        let mut active_roots = 0usize;
        for root in self.roots.values().filter(|r| !r.is_expired(now_secs)) {
            active_roots += 1;
            if !self.is_live_asset(&root.target_digest) {
                violations.push(format!(
                    "活跃引用根「{}」指向缺失或已回收资产 {}",
                    root.root_id,
                    root.target_digest.short_hex()
                ));
            }
        }
        let mut active_pins = 0usize;
        for pin in self.pins.values().filter(|p| p.is_active(now_secs)) {
            active_pins += 1;
            let ok = self
                .assets
                .get(&pin.digest)
                .is_some_and(|r| r.lifecycle.occupies_storage() && !r.lifecycle.is_quarantined());
            if !ok {
                violations.push(format!(
                    "活跃钉选「{}」保护的资产 {} 状态异常",
                    pin.pin_id,
                    pin.digest.short_hex()
                ));
            }
        }
        for (digest, snap) in &ref_map {
            if snap.strong_total() > 0
                && self
                    .assets
                    .get(digest)
                    .is_some_and(|r| r.lifecycle.is_quarantined() || r.lifecycle.is_reclaimed())
            {
                violations.push(format!(
                    "受强引用根保护的资产 {} 非法进入隔离或回收态",
                    digest.short_hex()
                ));
            }
        }

        IntegrityAuditReport {
            total_records: self.assets.len(),
            occupied_records,
            reclaimed_tombstones,
            active_roots,
            active_pins,
            violations,
        }
    }
}

#[cfg(test)]
mod tests;
