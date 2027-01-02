use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET: u64 = 14_695_981_039_346_656_037;
const FNV1A_PRIME: u64 = 1_099_511_628_211;
const BPS_SCALE: u64 = 10_000;

const SHA256_IV: [u32; 8] = [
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DigestAlgorithm {
    Fnv1a64,
    Sha256,
    DualHybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fnv1a64Digest(pub u64);

impl Fnv1a64Digest {
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }
    pub fn from_hex(s: &str) -> Result<Self, VaultError> {
        if s.len() != 16 {
            return Err(VaultError::InvalidDigest("FNV-1a 长度应为 16".into()));
        }
        u64::from_str_radix(s, 16)
            .map(Self)
            .map_err(|_| VaultError::InvalidDigest("FNV-1a 非法十六进制".into()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sha256Digest(pub [u8; 32]);

impl Sha256Digest {
    pub fn to_hex(self) -> String {
        let mut out = String::with_capacity(64);
        for b in self.0 {
            for n in [b >> 4, b & 15] {
                out.push(if n < 10 {
                    (b'0' + n) as char
                } else {
                    (b'a' + n - 10) as char
                });
            }
        }
        out
    }

    pub fn from_hex(s: &str) -> Result<Self, VaultError> {
        if s.len() != 64 {
            return Err(VaultError::InvalidDigest("SHA-256 长度应为 64".into()));
        }
        let raw = s.as_bytes();
        let mut out = [0u8; 32];
        for i in 0..32 {
            out[i] = (hex_nibble(raw[i * 2])? << 4) | hex_nibble(raw[i * 2 + 1])?;
        }
        Ok(Self(out))
    }
}

fn hex_nibble(b: u8) -> Result<u8, VaultError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VaultError::InvalidDigest("SHA-256 非法十六进制".into())),
    }
}

pub fn compute_fnv1a64(data: &[u8]) -> Fnv1a64Digest {
    Fnv1a64Digest(data.iter().fold(FNV1A_OFFSET, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME)
    }))
}

pub fn compute_sha256(data: &[u8]) -> Sha256Digest {
    let mut s = SHA256_IV;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut buf = Vec::with_capacity(data.len() + 72);
    buf.extend_from_slice(data);
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in buf.chunks_exact(64) {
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
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = s;
        for r in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add((e & f) ^ ((!e) & g))
                .wrapping_add(SHA256_K[r])
                .wrapping_add(w[r]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, val) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(val);
        }
    }
    let mut out = [0u8; 32];
    for (i, val) in s.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    Sha256Digest(out)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentAddress {
    pub algorithm: DigestAlgorithm,
    pub fnv1a64: Fnv1a64Digest,
    pub sha256: Sha256Digest,
    pub byte_len: u64,
}

impl ContentAddress {
    pub fn key(&self) -> String {
        match self.algorithm {
            DigestAlgorithm::Fnv1a64 => {
                format!("fnv1a64:{}:{}", self.fnv1a64.to_hex(), self.byte_len)
            }
            DigestAlgorithm::Sha256 => format!("sha256:{}", self.sha256.to_hex()),
            DigestAlgorithm::DualHybrid => {
                format!("dual:{}:{}", self.fnv1a64.to_hex(), self.sha256.to_hex())
            }
        }
    }

    pub fn storage_rel_path(&self) -> String {
        let h = self.sha256.to_hex();
        format!("cas/{}/{}/{}", &h[0..2], &h[2..4], h)
    }
}

pub fn compute_content_address(data: &[u8], algorithm: DigestAlgorithm) -> ContentAddress {
    ContentAddress {
        algorithm,
        fnv1a64: compute_fnv1a64(data),
        sha256: compute_sha256(data),
        byte_len: data.len() as u64,
    }
}

pub fn verify_content_address(addr: &ContentAddress, data: &[u8]) -> Result<(), VaultError> {
    if data.len() as u64 != addr.byte_len {
        return Err(VaultError::BitRot(
            addr.key(),
            format!("长度异常：{} != {}", data.len(), addr.byte_len),
        ));
    }
    if compute_fnv1a64(data) != addr.fnv1a64 || compute_sha256(data) != addr.sha256 {
        return Err(VaultError::BitRot(addr.key(), "校验和不匹配".into()));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultError {
    InvalidPolicy(String),
    InvalidDigest(String),
    InvalidInput(String),
    QuotaExceeded(u64, u64),
    NotFound(String),
    Conflict(String),
    Locked(String),
    GuardBlocked(String),
    TxError(String),
    SweepBarrier(String),
    BitRot(String, String),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(m) => write!(f, "策略配置无效：{}", m),
            Self::InvalidDigest(m) => write!(f, "摘要格式无效：{}", m),
            Self::InvalidInput(m) => write!(f, "输入参数无效：{}", m),
            Self::QuotaExceeded(r, a) => write!(f, "存储配额不足：需 {}，剩 {}", r, a),
            Self::NotFound(m) => write!(f, "目标不存在：{}", m),
            Self::Conflict(m) => write!(f, "资源冲突：{}", m),
            Self::Locked(m) => write!(f, "快照钉扎已锁定：{}", m),
            Self::GuardBlocked(m) => write!(f, "误删保护拦截：{}", m),
            Self::TxError(m) => write!(f, "去重事务错误：{}", m),
            Self::SweepBarrier(m) => write!(f, "误删保护屏障触发：{}", m),
            Self::BitRot(k, m) => write!(f, "静默损坏 {}：{}", k, m),
        }
    }
}

impl Error for VaultError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
    pub timestamp_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioAssetKind {
    WavPcm,
    FlacLossless,
    AiffPcm,
    OggVorbis,
    ImpulseResponse,
    MidiClip,
    PeakCache,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkMode {
    HardLink,
    VirtualRef,
    CopyOnWriteRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetLifecycleState {
    Active,
    MarkedOrphan,
    InGracePeriod,
    Quarantined,
    Corrupted,
    Swept,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetEntry {
    pub address: ContentAddress,
    pub kind: AudioAssetKind,
    pub display_name: String,
    pub size_bytes: u64,
    pub ref_count: u64,
    pub pin_count: u64,
    pub lifecycle: AssetLifecycleState,
    pub grace_until_ms: Option<u64>,
    pub tags: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalAssetLink {
    pub project_id: String,
    pub address_key: String,
    pub mode: LinkMode,
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotPin {
    pub pin_id: String,
    pub expires_at_ms: Option<u64>,
    pub pinned_keys: BTreeSet<String>,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultPolicy {
    pub algorithm: DigestAlgorithm,
    pub max_total_physical_bytes: u64,
    pub max_asset_count: usize,
    pub max_single_asset_bytes: u64,
    pub grace_period_ms: u64,
    pub max_sweep_batch_size: usize,
    pub max_sweep_ratio_bps: u64,
    pub require_pin_check: bool,
    pub allow_zero_byte_assets: bool,
    pub auto_quarantine_corrupted: bool,
    pub min_free_bytes_reserve: u64,
}

impl VaultPolicy {
    pub fn default_studio() -> Self {
        Self {
            algorithm: DigestAlgorithm::DualHybrid,
            max_total_physical_bytes: 16 * 1024 * 1024 * 1024,
            max_asset_count: 100_000,
            max_single_asset_bytes: 2 * 1024 * 1024 * 1024,
            grace_period_ms: 7 * 24 * 60 * 60 * 1000,
            max_sweep_batch_size: 256,
            max_sweep_ratio_bps: 5_000,
            require_pin_check: true,
            allow_zero_byte_assets: false,
            auto_quarantine_corrupted: true,
            min_free_bytes_reserve: 256 * 1024 * 1024,
        }
    }

    pub fn validate(&self) -> Result<(), VaultError> {
        if self.max_total_physical_bytes == 0
            || self.max_asset_count == 0
            || self.max_sweep_batch_size == 0
        {
            return Err(VaultError::InvalidPolicy("配额与批量上限必须大于 0".into()));
        }
        if self.max_single_asset_bytes == 0
            || self.max_single_asset_bytes > self.max_total_physical_bytes
        {
            return Err(VaultError::InvalidPolicy("单素材上限无效".into()));
        }
        if self.max_sweep_ratio_bps == 0
            || self.max_sweep_ratio_bps > BPS_SCALE
            || self.min_free_bytes_reserve >= self.max_total_physical_bytes
        {
            return Err(VaultError::InvalidPolicy("比例阈值或预留空间无效".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DedupTxState {
    Open,
    Committed,
    RolledBack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DedupTransaction {
    pub tx_id: String,
    pub state: DedupTxState,
    pub physical_bytes_saved: u64,
    pub touched_keys: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitRotKind {
    DigestMismatch,
    LengthMismatch,
    MissingPayload,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitRotAuditReport {
    pub healthy_count: usize,
    pub corrupted_count: usize,
    pub missing_count: usize,
    pub quarantined_keys: Vec<String>,
    pub findings: Vec<(String, BitRotKind, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GcReason {
    ActiveLinks,
    SnapshotPin,
    GracePeriod,
    Quarantined,
    ActiveTx,
    BatchLimit,
    RatioBarrier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcSweepPlan {
    pub sweep_candidate_keys: Vec<String>,
    pub blocked_entries: Vec<(String, GcReason)>,
    pub barrier_triggered: bool,
    pub barrier_message_zh: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcSweepReport {
    pub marked_count: usize,
    pub swept_keys: Vec<String>,
    pub reclaimed_bytes: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaStats {
    pub physical_bytes_used: u64,
    pub logical_bytes_referenced: u64,
    pub dedup_saved_bytes: u64,
    pub dedup_ratio_bps: u64,
    pub space_saving_bps: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultAuditSnapshot {
    pub name: String,
    pub items: BTreeMap<String, (u64, u64)>,
    pub total_physical_bytes: u64,
    pub total_logical_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultDiffReport {
    pub added_keys: Vec<String>,
    pub removed_keys: Vec<String>,
    pub ref_count_changed: Vec<(String, u64, u64)>,
    pub pin_count_changed: Vec<(String, u64, u64)>,
    pub physical_bytes_delta: i128,
    pub logical_bytes_delta: i128,
    pub summary_zh: String,
}

#[derive(Clone)]
struct Checkpoint {
    assets: BTreeMap<String, AssetEntry>,
    links: BTreeMap<String, LogicalAssetLink>,
    payloads: BTreeMap<String, Vec<u8>>,
}

pub struct ProjectAssetDedupVault {
    policy: VaultPolicy,
    assets: BTreeMap<String, AssetEntry>,
    links: BTreeMap<String, LogicalAssetLink>,
    pins: BTreeMap<String, SnapshotPin>,
    payloads: BTreeMap<String, Vec<u8>>,
    active_tx: Option<DedupTransaction>,
    checkpoint: Option<Checkpoint>,
    tx_history: Vec<DedupTransaction>,
    diagnostics: Vec<VaultDiagnostic>,
    next_tx_seq: u64,
}

impl ProjectAssetDedupVault {
    pub fn new(policy: VaultPolicy) -> Result<Self, VaultError> {
        policy.validate()?;
        Ok(Self {
            policy,
            assets: BTreeMap::new(),
            links: BTreeMap::new(),
            pins: BTreeMap::new(),
            payloads: BTreeMap::new(),
            active_tx: None,
            checkpoint: None,
            tx_history: Vec::new(),
            diagnostics: Vec::new(),
            next_tx_seq: 1,
        })
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }
    pub fn link_count(&self) -> usize {
        self.links.len()
    }
    pub fn pin_count(&self) -> usize {
        self.pins.len()
    }
    pub fn diagnostics(&self) -> &[VaultDiagnostic] {
        &self.diagnostics
    }
    pub fn get_asset(&self, key: &str) -> Option<&AssetEntry> {
        self.assets.get(key)
    }
    pub fn get_link(&self, path: &str) -> Option<&LogicalAssetLink> {
        self.links.get(path)
    }
    pub fn tx_history(&self) -> &[DedupTransaction] {
        &self.tx_history
    }

    fn diag(&mut self, code: &str, severity: DiagnosticSeverity, msg: String, ts: u64) {
        self.diagnostics.push(VaultDiagnostic {
            code: code.into(),
            severity,
            message_zh: msg,
            timestamp_ms: ts,
        });
    }

    fn physical_bytes(&self) -> u64 {
        self.assets
            .values()
            .filter(|e| e.lifecycle != AssetLifecycleState::Swept)
            .fold(0u64, |a, e| a.saturating_add(e.size_bytes))
    }

    fn logical_bytes(&self) -> u64 {
        self.links
            .values()
            .filter_map(|l| self.assets.get(&l.address_key))
            .fold(0u64, |a, e| a.saturating_add(e.size_bytes))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ingest_asset(
        &mut self,
        project_id: &str,
        logical_path: &str,
        display_name: &str,
        kind: AudioAssetKind,
        mode: LinkMode,
        data: &[u8],
        now_ms: u64,
    ) -> Result<(ContentAddress, bool), VaultError> {
        if project_id.trim().is_empty() || logical_path.trim().is_empty() {
            return Err(VaultError::InvalidInput("工程标识或路径为空".into()));
        }
        if self.links.contains_key(logical_path) {
            return Err(VaultError::Conflict(logical_path.into()));
        }
        let size = data.len() as u64;
        if size == 0 && !self.policy.allow_zero_byte_assets {
            return Err(VaultError::InvalidInput("禁止零字节素材".into()));
        }
        if size > self.policy.max_single_asset_bytes {
            return Err(VaultError::QuotaExceeded(
                size,
                self.policy.max_single_asset_bytes,
            ));
        }
        let addr = compute_content_address(data, self.policy.algorithm);
        let key = addr.key();
        let dedup = self.assets.contains_key(&key);
        if dedup {
            if self
                .payloads
                .get(&key)
                .is_some_and(|p| p.as_slice() != data)
            {
                return Err(VaultError::Conflict("哈希碰撞".into()));
            }
            if let Some(e) = self.assets.get_mut(&key) {
                e.ref_count = e.ref_count.saturating_add(1);
                e.lifecycle = AssetLifecycleState::Active;
                e.grace_until_ms = None;
            }
            self.diag(
                "DEDUP_HIT",
                DiagnosticSeverity::Info,
                format!("去重命中 {} 省 {} 字节", logical_path, size),
                now_ms,
            );
        } else {
            if self.assets.len() >= self.policy.max_asset_count {
                return Err(VaultError::QuotaExceeded(1, 0));
            }
            let cap = self
                .policy
                .max_total_physical_bytes
                .saturating_sub(self.policy.min_free_bytes_reserve);
            let used = self.physical_bytes();
            if used.saturating_add(size) > cap {
                return Err(VaultError::QuotaExceeded(size, cap.saturating_sub(used)));
            }
            self.assets.insert(
                key.clone(),
                AssetEntry {
                    address: addr.clone(),
                    kind,
                    display_name: display_name.into(),
                    size_bytes: size,
                    ref_count: 1,
                    pin_count: 0,
                    lifecycle: AssetLifecycleState::Active,
                    grace_until_ms: None,
                    tags: BTreeSet::new(),
                },
            );
            self.payloads.insert(key.clone(), data.to_vec());
            self.diag(
                "INGEST",
                DiagnosticSeverity::Info,
                format!("入库 {}", display_name),
                now_ms,
            );
        }
        self.links.insert(
            logical_path.into(),
            LogicalAssetLink {
                project_id: project_id.into(),
                address_key: key.clone(),
                mode,
                verified: true,
            },
        );
        if let Some(tx) = self.active_tx.as_mut() {
            tx.touched_keys.insert(key);
            if dedup {
                tx.physical_bytes_saved = tx.physical_bytes_saved.saturating_add(size);
            }
        }
        Ok((addr, dedup))
    }

    pub fn add_asset_tag(&mut self, key: &str, tag: &str) -> Result<(), VaultError> {
        self.assets
            .get_mut(key)
            .ok_or_else(|| VaultError::NotFound(key.into()))?
            .tags
            .insert(tag.into());
        Ok(())
    }

    pub fn relink_logical_path(
        &mut self,
        logical_path: &str,
        new_key: &str,
        new_mode: LinkMode,
        now_ms: u64,
    ) -> Result<(), VaultError> {
        if !self.assets.contains_key(new_key) {
            return Err(VaultError::NotFound(new_key.into()));
        }
        let old_key = self
            .links
            .get(logical_path)
            .map(|l| l.address_key.clone())
            .ok_or_else(|| VaultError::NotFound(logical_path.into()))?;
        if old_key != new_key {
            if let Some(o) = self.assets.get_mut(&old_key) {
                o.ref_count = o.ref_count.saturating_sub(1);
            }
            if let Some(n) = self.assets.get_mut(new_key) {
                n.ref_count = n.ref_count.saturating_add(1);
                n.lifecycle = AssetLifecycleState::Active;
                n.grace_until_ms = None;
            }
        }
        if let Some(l) = self.links.get_mut(logical_path) {
            l.address_key = new_key.into();
            l.mode = new_mode;
            l.verified = true;
        }
        self.diag(
            "RELINK",
            DiagnosticSeverity::Info,
            format!("重链接 {}", logical_path),
            now_ms,
        );
        Ok(())
    }

    pub fn unlink_asset(&mut self, logical_path: &str, now_ms: u64) -> Result<String, VaultError> {
        let link = self
            .links
            .remove(logical_path)
            .ok_or_else(|| VaultError::NotFound(logical_path.into()))?;
        if let Some(e) = self.assets.get_mut(&link.address_key) {
            e.ref_count = e.ref_count.saturating_sub(1);
        }
        self.diag(
            "UNLINK",
            DiagnosticSeverity::Info,
            format!("解除引用 {}", logical_path),
            now_ms,
        );
        Ok(link.address_key)
    }

    pub fn pin_project_snapshot(
        &mut self,
        pin_id: &str,
        project_id: &str,
        expires_at_ms: Option<u64>,
        locked: bool,
        now_ms: u64,
    ) -> Result<SnapshotPin, VaultError> {
        if self.pins.contains_key(pin_id) {
            return Err(VaultError::Conflict(pin_id.into()));
        }
        let pinned_keys: BTreeSet<String> = self
            .links
            .values()
            .filter(|l| l.project_id == project_id)
            .map(|l| l.address_key.clone())
            .collect();
        for k in &pinned_keys {
            if let Some(e) = self.assets.get_mut(k) {
                e.pin_count = e.pin_count.saturating_add(1);
                e.lifecycle = AssetLifecycleState::Active;
                e.grace_until_ms = None;
            }
        }
        let pin = SnapshotPin {
            pin_id: pin_id.into(),
            expires_at_ms,
            pinned_keys,
            locked,
        };
        self.pins.insert(pin_id.into(), pin.clone());
        self.diag(
            "PIN",
            DiagnosticSeverity::Info,
            format!("钉扎 {}", pin_id),
            now_ms,
        );
        Ok(pin)
    }

    pub fn release_snapshot_pin(
        &mut self,
        pin_id: &str,
        force: bool,
        now_ms: u64,
    ) -> Result<SnapshotPin, VaultError> {
        if self.pins.get(pin_id).is_some_and(|p| p.locked && !force) {
            return Err(VaultError::Locked(pin_id.into()));
        }
        let pin = self
            .pins
            .remove(pin_id)
            .ok_or_else(|| VaultError::NotFound(pin_id.into()))?;
        for k in &pin.pinned_keys {
            if let Some(e) = self.assets.get_mut(k) {
                e.pin_count = e.pin_count.saturating_sub(1);
            }
        }
        self.diag(
            "UNPIN",
            DiagnosticSeverity::Info,
            format!("释放钉扎 {}", pin_id),
            now_ms,
        );
        Ok(pin)
    }

    pub fn expire_due_pins(&mut self, now_ms: u64) -> Vec<String> {
        let due: Vec<String> = self
            .pins
            .iter()
            .filter(|(_, p)| !p.locked && p.expires_at_ms.is_some_and(|t| now_ms >= t))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &due {
            let _ = self.release_snapshot_pin(id, false, now_ms);
        }
        due
    }

    pub fn begin_dedup_tx(&mut self) -> Result<String, VaultError> {
        if let Some(t) = &self.active_tx {
            return Err(VaultError::TxError(t.tx_id.clone()));
        }
        let tx_id = format!("tx-w78-{:06}", self.next_tx_seq);
        self.next_tx_seq += 1;
        self.checkpoint = Some(Checkpoint {
            assets: self.assets.clone(),
            links: self.links.clone(),
            payloads: self.payloads.clone(),
        });
        self.active_tx = Some(DedupTransaction {
            tx_id: tx_id.clone(),
            state: DedupTxState::Open,
            physical_bytes_saved: 0,
            touched_keys: BTreeSet::new(),
        });
        Ok(tx_id)
    }

    pub fn finish_dedup_tx(
        &mut self,
        tx_id: &str,
        commit: bool,
        now_ms: u64,
    ) -> Result<DedupTransaction, VaultError> {
        let mut tx = match self.active_tx.take() {
            Some(t) if t.tx_id == tx_id => t,
            other => {
                self.active_tx = other;
                return Err(VaultError::TxError(tx_id.into()));
            }
        };
        if commit {
            tx.state = DedupTxState::Committed;
            self.checkpoint = None;
            self.diag(
                "TX_COMMIT",
                DiagnosticSeverity::Info,
                format!("提交 {}", tx.tx_id),
                now_ms,
            );
        } else {
            if let Some(cp) = self.checkpoint.take() {
                self.assets = cp.assets;
                self.links = cp.links;
                self.payloads = cp.payloads;
            }
            tx.state = DedupTxState::RolledBack;
            self.diag(
                "TX_ROLLBACK",
                DiagnosticSeverity::Warning,
                format!("回滚 {}", tx.tx_id),
                now_ms,
            );
        }
        self.tx_history.push(tx.clone());
        Ok(tx)
    }

    pub fn set_raw_payload_unchecked(
        &mut self,
        key: &str,
        data: Option<Vec<u8>>,
    ) -> Result<(), VaultError> {
        if !self.assets.contains_key(key) {
            return Err(VaultError::NotFound(key.into()));
        }
        match data {
            Some(b) => {
                self.payloads.insert(key.into(), b);
            }
            None => {
                self.payloads.remove(key);
            }
        }
        Ok(())
    }

    pub fn run_bit_rot_audit(&mut self, now_ms: u64) -> BitRotAuditReport {
        let (mut healthy, mut corrupted, mut missing, mut findings, mut quarantined) =
            (0usize, 0usize, 0usize, Vec::new(), Vec::new());
        let keys: Vec<String> = self.assets.keys().cloned().collect();
        for key in keys {
            let entry = match self.assets.get(&key) {
                Some(e) if e.lifecycle != AssetLifecycleState::Swept => e.clone(),
                _ => continue,
            };
            let res = match self.payloads.get(&key) {
                None => Some((BitRotKind::MissingPayload, format!("缺失：{}", key))),
                Some(b) if b.len() as u64 != entry.size_bytes => {
                    Some((BitRotKind::LengthMismatch, format!("长度异常：{}", key)))
                }
                Some(b)
                    if compute_fnv1a64(b) != entry.address.fnv1a64
                        || compute_sha256(b) != entry.address.sha256 =>
                {
                    Some((BitRotKind::DigestMismatch, format!("校验异常：{}", key)))
                }
                Some(_) => None,
            };
            match res {
                None => healthy += 1,
                Some((kind, msg)) => {
                    if kind == BitRotKind::MissingPayload {
                        missing += 1;
                    } else {
                        corrupted += 1;
                    }
                    findings.push((key.clone(), kind, msg.clone()));
                    if let Some(t) = self.assets.get_mut(&key) {
                        t.lifecycle = if self.policy.auto_quarantine_corrupted {
                            quarantined.push(key.clone());
                            AssetLifecycleState::Quarantined
                        } else {
                            AssetLifecycleState::Corrupted
                        };
                    }
                    for l in self.links.values_mut() {
                        if l.address_key == key {
                            l.verified = false;
                        }
                    }
                    self.diag("BIT_ROT", DiagnosticSeverity::Critical, msg, now_ms);
                }
            }
        }
        BitRotAuditReport {
            healthy_count: healthy,
            corrupted_count: corrupted,
            missing_count: missing,
            quarantined_keys: quarantined,
            findings,
        }
    }

    pub fn repair_corrupted_asset(&mut self, key: &str, replica: &[u8]) -> Result<(), VaultError> {
        let addr = self
            .assets
            .get(key)
            .map(|e| e.address.clone())
            .ok_or_else(|| VaultError::NotFound(key.into()))?;
        verify_content_address(&addr, replica)?;
        self.payloads.insert(key.into(), replica.to_vec());
        if let Some(e) = self.assets.get_mut(key) {
            e.lifecycle = if e.ref_count > 0 || e.pin_count > 0 {
                AssetLifecycleState::Active
            } else {
                AssetLifecycleState::MarkedOrphan
            };
        }
        for l in self.links.values_mut() {
            if l.address_key == key {
                l.verified = true;
            }
        }
        Ok(())
    }

    pub fn mark_orphans(&mut self, now_ms: u64) -> Vec<String> {
        let touched = self
            .active_tx
            .as_ref()
            .map(|t| t.touched_keys.clone())
            .unwrap_or_default();
        let mut marked = Vec::new();
        for (k, e) in &mut self.assets {
            if !touched.contains(k)
                && e.lifecycle == AssetLifecycleState::Active
                && e.ref_count == 0
                && (!self.policy.require_pin_check || e.pin_count == 0)
            {
                e.lifecycle = AssetLifecycleState::MarkedOrphan;
                e.grace_until_ms = None;
                marked.push(k.clone());
            }
        }
        for k in &marked {
            self.diag(
                "GC_MARK",
                DiagnosticSeverity::Info,
                format!("标记孤儿 {}", k),
                now_ms,
            );
        }
        marked
    }

    pub fn advance_grace_period(&mut self, now_ms: u64) -> Vec<String> {
        let mut entered = Vec::new();
        for (k, e) in &mut self.assets {
            if e.lifecycle == AssetLifecycleState::MarkedOrphan
                && e.ref_count == 0
                && (!self.policy.require_pin_check || e.pin_count == 0)
            {
                e.lifecycle = AssetLifecycleState::InGracePeriod;
                e.grace_until_ms = Some(now_ms.saturating_add(self.policy.grace_period_ms));
                entered.push(k.clone());
            }
        }
        entered
    }

    pub fn restore_marked_orphan(&mut self, key: &str) -> Result<(), VaultError> {
        let e = self
            .assets
            .get_mut(key)
            .ok_or_else(|| VaultError::NotFound(key.into()))?;
        if !matches!(
            e.lifecycle,
            AssetLifecycleState::MarkedOrphan | AssetLifecycleState::InGracePeriod
        ) {
            return Err(VaultError::InvalidInput("状态不可恢复".into()));
        }
        e.lifecycle = AssetLifecycleState::Active;
        e.grace_until_ms = None;
        Ok(())
    }

    pub fn plan_gc_sweep(&self, now_ms: u64) -> GcSweepPlan {
        let touched = self
            .active_tx
            .as_ref()
            .map(|t| t.touched_keys.clone())
            .unwrap_or_default();
        let (mut candidates, mut blocked) = (Vec::new(), Vec::new());
        for (k, e) in &self.assets {
            if touched.contains(k) {
                blocked.push((k.clone(), GcReason::ActiveTx));
                continue;
            }
            if matches!(
                e.lifecycle,
                AssetLifecycleState::Quarantined | AssetLifecycleState::Corrupted
            ) {
                blocked.push((k.clone(), GcReason::Quarantined));
                continue;
            }
            if e.ref_count > 0 {
                if e.lifecycle != AssetLifecycleState::Active {
                    blocked.push((k.clone(), GcReason::ActiveLinks));
                }
                continue;
            }
            if self.policy.require_pin_check && e.pin_count > 0 {
                blocked.push((k.clone(), GcReason::SnapshotPin));
                continue;
            }
            if e.lifecycle == AssetLifecycleState::InGracePeriod {
                if now_ms >= e.grace_until_ms.unwrap_or(u64::MAX) {
                    candidates.push(k.clone());
                } else {
                    blocked.push((k.clone(), GcReason::GracePeriod));
                }
            }
        }
        let total = self.assets.len();
        let (mut barrier_triggered, mut barrier_message_zh, mut sweep_candidate_keys) =
            (false, None, Vec::new());
        if total > 0 && !candidates.is_empty() {
            let ratio = (candidates.len() as u64)
                .saturating_mul(BPS_SCALE)
                .saturating_div(total as u64);
            if ratio > self.policy.max_sweep_ratio_bps {
                barrier_triggered = true;
                barrier_message_zh = Some(format!(
                    "清扫比例 {} > {}",
                    ratio, self.policy.max_sweep_ratio_bps
                ));
                for k in &candidates {
                    blocked.push((k.clone(), GcReason::RatioBarrier));
                }
            }
        }
        if !barrier_triggered {
            for (i, k) in candidates.into_iter().enumerate() {
                if i < self.policy.max_sweep_batch_size {
                    sweep_candidate_keys.push(k);
                } else {
                    blocked.push((k, GcReason::BatchLimit));
                }
            }
        }
        GcSweepPlan {
            sweep_candidate_keys,
            blocked_entries: blocked,
            barrier_triggered,
            barrier_message_zh,
        }
    }

    pub fn execute_gc_sweep(
        &mut self,
        now_ms: u64,
        override_barrier: bool,
    ) -> Result<GcSweepReport, VaultError> {
        let marked = self.mark_orphans(now_ms);
        let _ = self.advance_grace_period(now_ms);
        let plan = self.plan_gc_sweep(now_ms);
        let mut sweep_keys = plan.sweep_candidate_keys;
        if plan.barrier_triggered {
            if !override_barrier {
                return Err(VaultError::SweepBarrier(
                    plan.barrier_message_zh
                        .unwrap_or_else(|| "超出安全比例".into()),
                ));
            }
            sweep_keys = plan
                .blocked_entries
                .iter()
                .filter(|(_, r)| *r == GcReason::RatioBarrier)
                .take(self.policy.max_sweep_batch_size)
                .map(|(k, _)| k.clone())
                .collect();
        }
        let (mut swept_keys, mut reclaimed_bytes) = (Vec::new(), 0u64);
        for key in sweep_keys {
            if let Some(e) = self.assets.get(&key) {
                if e.ref_count > 0
                    || (self.policy.require_pin_check && e.pin_count > 0)
                    || e.grace_until_ms.is_some_and(|u| now_ms < u)
                {
                    return Err(VaultError::GuardBlocked(key));
                }
                reclaimed_bytes = reclaimed_bytes.saturating_add(e.size_bytes);
            }
            self.payloads.remove(&key);
            self.assets.remove(&key);
            self.diag(
                "GC_SWEPT",
                DiagnosticSeverity::Info,
                format!("清扫 {}", key),
                now_ms,
            );
            swept_keys.push(key);
        }
        Ok(GcSweepReport {
            marked_count: marked.len(),
            summary_zh: format!(
                "清扫 {} 个，释放 {} 字节",
                swept_keys.len(),
                reclaimed_bytes
            ),
            swept_keys,
            reclaimed_bytes,
        })
    }

    pub fn compute_quota_stats(&self) -> QuotaStats {
        let (physical, logical) = (self.physical_bytes(), self.logical_bytes());
        let saved = logical.saturating_sub(physical);
        QuotaStats {
            physical_bytes_used: physical,
            logical_bytes_referenced: logical,
            dedup_saved_bytes: saved,
            dedup_ratio_bps: if physical == 0 {
                BPS_SCALE
            } else {
                logical.saturating_mul(BPS_SCALE).saturating_div(physical)
            },
            space_saving_bps: if logical == 0 {
                0
            } else {
                saved.saturating_mul(BPS_SCALE).saturating_div(logical)
            },
        }
    }

    pub fn capture_snapshot(&self, name: &str) -> VaultAuditSnapshot {
        let items = self
            .assets
            .iter()
            .map(|(k, e)| (k.clone(), (e.ref_count, e.pin_count)))
            .collect();
        VaultAuditSnapshot {
            name: name.into(),
            items,
            total_physical_bytes: self.physical_bytes(),
            total_logical_bytes: self.logical_bytes(),
        }
    }

    pub fn diff_snapshots(
        base: &VaultAuditSnapshot,
        target: &VaultAuditSnapshot,
    ) -> VaultDiffReport {
        let (mut added, mut removed, mut ref_chg, mut pin_chg) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (k, (tr, tp)) in &target.items {
            match base.items.get(k) {
                None => added.push(k.clone()),
                Some((br, bp)) => {
                    if br != tr {
                        ref_chg.push((k.clone(), *br, *tr));
                    }
                    if bp != tp {
                        pin_chg.push((k.clone(), *bp, *tp));
                    }
                }
            }
        }
        for k in base.items.keys() {
            if !target.items.contains_key(k) {
                removed.push(k.clone());
            }
        }
        let p_delta =
            i128::from(target.total_physical_bytes) - i128::from(base.total_physical_bytes);
        let l_delta = i128::from(target.total_logical_bytes) - i128::from(base.total_logical_bytes);
        VaultDiffReport {
            summary_zh: format!(
                "快照差异：新增 {}，移除 {}，物理差值 {}",
                added.len(),
                removed.len(),
                p_delta
            ),
            added_keys: added,
            removed_keys: removed,
            ref_count_changed: ref_chg,
            pin_count_changed: pin_chg,
            physical_bytes_delta: p_delta,
            logical_bytes_delta: l_delta,
        }
    }
}

#[cfg(test)]
mod tests;
