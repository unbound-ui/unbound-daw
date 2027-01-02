use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchSpecError {
    EmptyIdentifier(&'static str),
    DuplicateId(&'static str, String),
    NotFound(&'static str, String),
    InvalidState(String),
    QuotaExceeded(&'static str, usize, usize),
    CycleDetected(String),
    ProtectedBranch(String),
    MergeConflict(String, String, String),
    IntegrityViolation(String),
    InvalidParameter(&'static str, String),
    UnsupportedOperation(String),
}

impl fmt::Display for BranchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识符字段不能为空：{}", field),
            Self::DuplicateId(kind, id) => write!(f, "检测到重复的{}标识：{}", kind, id),
            Self::NotFound(kind, id) => write!(f, "未找到指定的{}：{}", kind, id),
            Self::InvalidState(msg) => write!(f, "状态非法：{}", msg),
            Self::QuotaExceeded(res, cur, lim) => {
                write!(f, "超出{}配额上限：当前 {}，上限 {}", res, cur, lim)
            }
            Self::CycleDetected(id) => write!(f, "分支继承关系检测到环路：{}", id),
            Self::ProtectedBranch(id) => write!(f, "分支受保护，禁止执行此操作：{}", id),
            Self::MergeConflict(b, e, d) => {
                write!(f, "合并分支 {} 时实体 {} 发生冲突：{}", b, e, d)
            }
            Self::IntegrityViolation(d) => write!(f, "元数据完整性校验失败：{}", d),
            Self::InvalidParameter(field, d) => write!(f, "参数 {} 非法：{}", field, d),
            Self::UnsupportedOperation(d) => write!(f, "不支持的操作：{}", d),
        }
    }
}

impl Error for BranchSpecError {}

pub type BranchResult<T> = Result<T, BranchSpecError>;

fn check_non_empty(value: &str, field: &'static str) -> BranchResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(BranchSpecError::EmptyIdentifier(field));
    }
    Ok(trimmed.to_string())
}

fn check_id(value: &str, field: &'static str) -> BranchResult<String> {
    let clean = check_non_empty(value, field)?;
    if clean.len() > 128 {
        return Err(BranchSpecError::InvalidParameter(
            field,
            "长度不能超过 128 字节".to_string(),
        ));
    }
    for ch in clean.chars() {
        if !(ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':')) {
            return Err(BranchSpecError::InvalidParameter(
                field,
                format!("包含非法字符 '{}'", ch),
            ));
        }
    }
    Ok(clean)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentHash(pub u64);

impl ContentHash {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3);
        }
        Self(h)
    }

    pub fn from_text(text: &str) -> Self {
        Self::from_bytes(text.as_bytes())
    }

    pub fn combine(self, other: Self) -> Self {
        let mut buf = [0u8; 16];
        buf[..8].copy_from_slice(&self.0.to_le_bytes());
        buf[8..].copy_from_slice(&other.0.to_le_bytes());
        Self::from_bytes(&buf)
    }

    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimeRange {
    pub fn new(start_tick: u64, end_tick: u64) -> BranchResult<Self> {
        if end_tick < start_tick {
            return Err(BranchSpecError::InvalidParameter(
                "time_range",
                format!("结束刻度 {} 小于起始刻度 {}", end_tick, start_tick),
            ));
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_empty(&self) -> bool {
        self.end_tick == self.start_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            start_tick: self.start_tick.min(other.start_tick),
            end_tick: self.end_tick.max(other.end_tick),
        }
    }

    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let s = self.start_tick.max(other.start_tick);
        let e = self.end_tick.min(other.end_tick);
        (s < e).then_some(Self {
            start_tick: s,
            end_tick: e,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoPoint {
    pub tick: u64,
    pub bpm_milli: u32,
    pub numerator: u8,
    pub denominator: u8,
}

impl TempoPoint {
    pub fn new(tick: u64, bpm_milli: u32, numerator: u8, denominator: u8) -> BranchResult<Self> {
        if !(20_000..=400_000).contains(&bpm_milli) {
            return Err(BranchSpecError::InvalidParameter(
                "bpm_milli",
                format!("速度值 {} 超出 20000..=400000 范围", bpm_milli),
            ));
        }
        if numerator == 0 || numerator > 32 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(BranchSpecError::InvalidParameter(
                "meter",
                "拍号分子或分母非法".to_string(),
            ));
        }
        Ok(Self {
            tick,
            bpm_milli,
            numerator,
            denominator,
        })
    }

    pub fn bpm_display(&self) -> String {
        format!("{}.{:03}", self.bpm_milli / 1000, self.bpm_milli % 1000)
    }

    pub fn content_hash(&self) -> ContentHash {
        ContentHash::from_text(&format!(
            "{}:{}:{}:{}",
            self.tick, self.bpm_milli, self.numerator, self.denominator
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShareMode {
    SharedImmutable,
    CopyOnWrite,
    IsolatedFork,
}

impl fmt::Display for ShareMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SharedImmutable => write!(f, "不可变共享"),
            Self::CopyOnWrite => write!(f, "写时复制"),
            Self::IsolatedFork => write!(f, "独立分叉"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchStrategy {
    SafeFlush,
    KeepTransportPosition,
    PreserveMonitorState,
    FastZeroCopy,
}

impl fmt::Display for SwitchStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SafeFlush => write!(f, "安全刷盘切换"),
            Self::KeepTransportPosition => write!(f, "保持播放头位置"),
            Self::PreserveMonitorState => write!(f, "保留监听状态"),
            Self::FastZeroCopy => write!(f, "零拷贝极速切换"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BranchStatus {
    Active,
    Dormant,
    Archived,
    Locked,
}

impl fmt::Display for BranchStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Active => write!(f, "当前激活"),
            Self::Dormant => write!(f, "静默待命"),
            Self::Archived => write!(f, "已归档"),
            Self::Locked => write!(f, "已锁定"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetentionPolicy {
    KeepAll,
    KeepLastN(usize),
    KeepTaggedAndRecent(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchLimits {
    pub max_branches: usize,
    pub max_branch_depth: usize,
    pub max_snapshots_per_branch: usize,
    pub max_delta_chain_len: usize,
    pub max_shared_assets: usize,
    pub max_tags_per_branch: usize,
    pub max_switch_history: usize,
}

impl Default for BranchLimits {
    fn default() -> Self {
        Self {
            max_branches: 128,
            max_branch_depth: 16,
            max_snapshots_per_branch: 256,
            max_delta_chain_len: 32,
            max_shared_assets: 16_384,
            max_tags_per_branch: 32,
            max_switch_history: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchPolicy {
    pub default_share_mode: ShareMode,
    pub default_switch_strategy: SwitchStrategy,
    pub retention_policy: RetentionPolicy,
    pub limits: BranchLimits,
    pub auto_compact_threshold: usize,
    pub require_clean_switch: bool,
    pub protect_root_branch: bool,
}

impl Default for BranchPolicy {
    fn default() -> Self {
        Self {
            default_share_mode: ShareMode::CopyOnWrite,
            default_switch_strategy: SwitchStrategy::KeepTransportPosition,
            retention_policy: RetentionPolicy::KeepTaggedAndRecent(16),
            limits: BranchLimits::default(),
            auto_compact_threshold: 16,
            require_clean_switch: false,
            protect_root_branch: true,
        }
    }
}

impl BranchPolicy {
    pub fn validate(&self) -> BranchResult<()> {
        let l = &self.limits;
        if l.max_branches == 0
            || l.max_branch_depth == 0
            || l.max_snapshots_per_branch == 0
            || l.max_delta_chain_len == 0
            || l.max_shared_assets == 0
            || self.auto_compact_threshold == 0
        {
            return Err(BranchSpecError::InvalidParameter(
                "policy",
                "配额上限与压缩阈值必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    AudioRegion,
    MidiPattern,
    PluginPreset,
    ImpulseResponse,
    WaveformCache,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRecord {
    pub asset_id: String,
    pub kind: AssetKind,
    pub content_hash: ContentHash,
    pub byte_size: u64,
    pub display_name: String,
    pub sample_rate_hz: Option<u32>,
    pub channel_count: Option<u16>,
    pub created_at_ms: u64,
}

impl AssetRecord {
    pub fn new(
        asset_id: impl Into<String>,
        kind: AssetKind,
        content_hash: ContentHash,
        byte_size: u64,
        display_name: impl Into<String>,
        created_at_ms: u64,
    ) -> BranchResult<Self> {
        Ok(Self {
            asset_id: check_id(&asset_id.into(), "asset_id")?,
            kind,
            content_hash,
            byte_size,
            display_name: check_non_empty(&display_name.into(), "display_name")?,
            sample_rate_hz: None,
            channel_count: None,
            created_at_ms,
        })
    }

    pub fn with_audio_format(
        mut self,
        sample_rate_hz: u32,
        channel_count: u16,
    ) -> BranchResult<Self> {
        if sample_rate_hz == 0 || channel_count == 0 || channel_count > 64 {
            return Err(BranchSpecError::InvalidParameter(
                "audio_format",
                "采样率须大于 0 且声道数须在 1..=64 范围内".to_string(),
            ));
        }
        self.sample_rate_hz = Some(sample_rate_hz);
        self.channel_count = Some(channel_count);
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetGcReport {
    pub candidate_ids: Vec<String>,
    pub reclaimed_bytes: u64,
    pub removed_count: usize,
    pub dry_run: bool,
}

#[derive(Debug, Clone)]
pub struct SharedMetadataPool {
    assets: BTreeMap<String, AssetRecord>,
    hash_index: BTreeMap<ContentHash, String>,
    ref_counts: BTreeMap<String, usize>,
    max_assets: usize,
}

impl SharedMetadataPool {
    pub fn new(max_assets: usize) -> BranchResult<Self> {
        if max_assets == 0 {
            return Err(BranchSpecError::InvalidParameter(
                "max_assets",
                "共享资源池容量必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            assets: BTreeMap::new(),
            hash_index: BTreeMap::new(),
            ref_counts: BTreeMap::new(),
            max_assets,
        })
    }

    pub fn register_or_dedup(&mut self, record: AssetRecord) -> BranchResult<(String, bool)> {
        if let Some(existing_id) = self.hash_index.get(&record.content_hash) {
            return Ok((existing_id.clone(), true));
        }
        if self.assets.contains_key(&record.asset_id) {
            return Err(BranchSpecError::DuplicateId("共享资源", record.asset_id));
        }
        if self.assets.len() >= self.max_assets {
            return Err(BranchSpecError::QuotaExceeded(
                "共享资源池",
                self.assets.len(),
                self.max_assets,
            ));
        }
        let id = record.asset_id.clone();
        self.hash_index.insert(record.content_hash, id.clone());
        self.ref_counts.insert(id.clone(), 0);
        self.assets.insert(id.clone(), record);
        Ok((id, false))
    }

    pub fn get(&self, asset_id: &str) -> Option<&AssetRecord> {
        self.assets.get(asset_id)
    }
    pub fn ref_count(&self, asset_id: &str) -> usize {
        self.ref_counts.get(asset_id).copied().unwrap_or(0)
    }
    pub fn len(&self) -> usize {
        self.assets.len()
    }
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
    pub fn total_unique_bytes(&self) -> u64 {
        self.assets.values().map(|a| a.byte_size).sum()
    }

    pub fn logical_referenced_bytes(&self) -> u64 {
        self.assets.iter().fold(0u64, |acc, (id, r)| {
            acc.saturating_add(r.byte_size.saturating_mul(self.ref_count(id) as u64))
        })
    }

    pub fn increment_ref(&mut self, asset_id: &str) -> BranchResult<usize> {
        if !self.assets.contains_key(asset_id) {
            return Err(BranchSpecError::NotFound("共享资源", asset_id.to_string()));
        }
        let e = self.ref_counts.entry(asset_id.to_string()).or_insert(0);
        *e = e.saturating_add(1);
        Ok(*e)
    }

    pub fn decrement_ref(&mut self, asset_id: &str) -> BranchResult<usize> {
        if !self.assets.contains_key(asset_id) {
            return Err(BranchSpecError::NotFound("共享资源", asset_id.to_string()));
        }
        let e = self.ref_counts.entry(asset_id.to_string()).or_insert(0);
        if *e == 0 {
            return Err(BranchSpecError::IntegrityViolation(format!(
                "共享资源 {} 引用计数已为 0，无法继续递减",
                asset_id
            )));
        }
        *e -= 1;
        Ok(*e)
    }

    pub fn collect_unreferenced(&mut self, dry_run: bool) -> AssetGcReport {
        let mut candidate_ids = Vec::new();
        let mut reclaimed_bytes: u64 = 0;
        for (id, count) in &self.ref_counts {
            if *count == 0 {
                candidate_ids.push(id.clone());
                if let Some(rec) = self.assets.get(id) {
                    reclaimed_bytes = reclaimed_bytes.saturating_add(rec.byte_size);
                }
            }
        }
        let mut removed_count = 0;
        if !dry_run {
            for id in &candidate_ids {
                if let Some(rec) = self.assets.remove(id) {
                    self.hash_index.remove(&rec.content_hash);
                    self.ref_counts.remove(id);
                    removed_count += 1;
                }
            }
        }
        AssetGcReport {
            candidate_ids,
            reclaimed_bytes,
            removed_count,
            dry_run,
        }
    }

    pub fn reconcile_ref_counts(&self, actual: &BTreeMap<String, usize>) -> Vec<String> {
        let mut msgs = Vec::new();
        for (id, tracked) in &self.ref_counts {
            let act = actual.get(id).copied().unwrap_or(0);
            if *tracked != act {
                msgs.push(format!(
                    "资源 {} 引用计数不一致：记录 {}，实际 {}",
                    id, tracked, act
                ));
            }
        }
        for id in actual.keys() {
            if !self.assets.contains_key(id) {
                msgs.push(format!("检测到悬空资源引用：{}", id));
            }
        }
        msgs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMetadata {
    pub track_id: String,
    pub name: String,
    pub order_index: u32,
    pub gain_milli_db: i32,
    pub pan_permille: i16,
    pub muted: bool,
    pub solo: bool,
    pub bus_id: String,
    pub share_mode: ShareMode,
}

impl TrackMetadata {
    pub fn new(
        track_id: impl Into<String>,
        name: impl Into<String>,
        order_index: u32,
        bus_id: impl Into<String>,
    ) -> BranchResult<Self> {
        Ok(Self {
            track_id: check_id(&track_id.into(), "track_id")?,
            name: check_non_empty(&name.into(), "track_name")?,
            order_index,
            gain_milli_db: 0,
            pan_permille: 0,
            muted: false,
            solo: false,
            bus_id: check_id(&bus_id.into(), "bus_id")?,
            share_mode: ShareMode::CopyOnWrite,
        })
    }

    pub fn set_gain_milli_db(&mut self, value: i32) -> BranchResult<()> {
        if !(-96_000..=12_000).contains(&value) {
            return Err(BranchSpecError::InvalidParameter(
                "gain_milli_db",
                format!("轨道增益 {} 越界", value),
            ));
        }
        self.gain_milli_db = value;
        Ok(())
    }

    pub fn content_hash(&self) -> ContentHash {
        ContentHash::from_text(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{:?}",
            self.track_id,
            self.name,
            self.order_index,
            self.gain_milli_db,
            self.pan_permille,
            self.muted,
            self.solo,
            self.bus_id,
            self.share_mode
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlacement {
    pub clip_id: String,
    pub track_id: String,
    pub asset_id: String,
    pub range: TimeRange,
    pub pitch_cents: i32,
    pub gain_milli_db: i32,
    pub fade_in_tick: u64,
    pub fade_out_tick: u64,
    pub muted: bool,
}

impl ClipPlacement {
    pub fn new(
        clip_id: impl Into<String>,
        track_id: impl Into<String>,
        asset_id: impl Into<String>,
        range: TimeRange,
    ) -> BranchResult<Self> {
        Ok(Self {
            clip_id: check_id(&clip_id.into(), "clip_id")?,
            track_id: check_id(&track_id.into(), "track_id")?,
            asset_id: check_id(&asset_id.into(), "asset_id")?,
            range,
            pitch_cents: 0,
            gain_milli_db: 0,
            fade_in_tick: 0,
            fade_out_tick: 0,
            muted: false,
        })
    }

    pub fn validate(&self) -> BranchResult<()> {
        if !(-2400..=2400).contains(&self.pitch_cents)
            || !(-96_000..=24_000).contains(&self.gain_milli_db)
        {
            return Err(BranchSpecError::InvalidParameter(
                "clip",
                "片段音分或增益越界".to_string(),
            ));
        }
        if self.fade_in_tick.saturating_add(self.fade_out_tick) > self.range.duration() {
            return Err(BranchSpecError::InvalidParameter(
                "fade",
                "淡入淡出时长之和超过片段总时长".to_string(),
            ));
        }
        Ok(())
    }

    pub fn content_hash(&self) -> ContentHash {
        ContentHash::from_text(&format!(
            "{}|{}|{}|{}..{}|{}|{}|{}|{}|{}",
            self.clip_id,
            self.track_id,
            self.asset_id,
            self.range.start_tick,
            self.range.end_tick,
            self.pitch_cents,
            self.gain_milli_db,
            self.fade_in_tick,
            self.fade_out_tick,
            self.muted
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRecord {
    pub marker_id: String,
    pub tick: u64,
    pub label: String,
    pub loop_end_tick: Option<u64>,
}

impl MarkerRecord {
    pub fn new(
        marker_id: impl Into<String>,
        tick: u64,
        label: impl Into<String>,
    ) -> BranchResult<Self> {
        Ok(Self {
            marker_id: check_id(&marker_id.into(), "marker_id")?,
            tick,
            label: check_non_empty(&label.into(), "marker_label")?,
            loop_end_tick: None,
        })
    }

    pub fn content_hash(&self) -> ContentHash {
        ContentHash::from_text(&format!(
            "{}|{}|{}|{:?}",
            self.marker_id, self.tick, self.label, self.loop_end_tick
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSnapshot {
    pub snapshot_id: String,
    pub branch_id: String,
    pub revision: u64,
    pub parent_snapshot_id: Option<String>,
    pub created_at_ms: u64,
    pub author: String,
    pub message: String,
    pub tracks: BTreeMap<String, TrackMetadata>,
    pub clips: BTreeMap<String, ClipPlacement>,
    pub markers: BTreeMap<String, MarkerRecord>,
    pub tempo_map: Vec<TempoPoint>,
}

impl PlaylistSnapshot {
    pub fn empty(
        snapshot_id: impl Into<String>,
        branch_id: impl Into<String>,
        author: impl Into<String>,
        message: impl Into<String>,
        created_at_ms: u64,
    ) -> BranchResult<Self> {
        Ok(Self {
            snapshot_id: check_id(&snapshot_id.into(), "snapshot_id")?,
            branch_id: check_id(&branch_id.into(), "branch_id")?,
            revision: 1,
            parent_snapshot_id: None,
            created_at_ms,
            author: check_non_empty(&author.into(), "author")?,
            message: check_non_empty(&message.into(), "message")?,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            tempo_map: vec![TempoPoint::new(0, 120_000, 4, 4)?],
        })
    }

    pub fn referenced_asset_ids(&self) -> BTreeSet<String> {
        self.clips.values().map(|c| c.asset_id.clone()).collect()
    }

    pub fn content_hash(&self) -> ContentHash {
        let mut h = ContentHash::from_text("playlist_snapshot_v1");
        for t in self.tracks.values() {
            h = h.combine(t.content_hash());
        }
        for c in self.clips.values() {
            h = h.combine(c.content_hash());
        }
        for m in self.markers.values() {
            h = h.combine(m.content_hash());
        }
        for tp in &self.tempo_map {
            h = h.combine(tp.content_hash());
        }
        h
    }

    pub fn validate_references(&self, pool: &SharedMetadataPool) -> BranchResult<()> {
        for c in self.clips.values() {
            c.validate()?;
            if !self.tracks.contains_key(&c.track_id) || pool.get(&c.asset_id).is_none() {
                return Err(BranchSpecError::IntegrityViolation(format!(
                    "片段 {} 引用缺失：轨道 {} 或资源 {}",
                    c.clip_id, c.track_id, c.asset_id
                )));
            }
        }
        if self.tempo_map.is_empty() {
            return Err(BranchSpecError::IntegrityViolation(
                "速度映射表不能为空".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaOp<T> {
    Upsert(T),
    Remove(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDelta {
    pub delta_id: String,
    pub base_snapshot_id: String,
    pub target_snapshot_id: String,
    pub branch_id: String,
    pub revision: u64,
    pub created_at_ms: u64,
    pub author: String,
    pub summary: String,
    pub track_ops: BTreeMap<String, DeltaOp<TrackMetadata>>,
    pub clip_ops: BTreeMap<String, DeltaOp<ClipPlacement>>,
    pub marker_ops: BTreeMap<String, DeltaOp<MarkerRecord>>,
    pub replace_tempo_map: Option<Vec<TempoPoint>>,
}

fn apply_map_ops<T: Clone>(map: &mut BTreeMap<String, T>, ops: &BTreeMap<String, DeltaOp<T>>) {
    for (id, op) in ops {
        match op {
            DeltaOp::Upsert(v) => {
                map.insert(id.clone(), v.clone());
            }
            DeltaOp::Remove(rm) => {
                map.remove(rm);
            }
        }
    }
}

fn diff_map_ops<T: Clone + PartialEq>(
    base: &BTreeMap<String, T>,
    target: &BTreeMap<String, T>,
) -> BTreeMap<String, DeltaOp<T>> {
    let mut ops = BTreeMap::new();
    for (id, val) in target {
        if base.get(id) != Some(val) {
            ops.insert(id.clone(), DeltaOp::Upsert(val.clone()));
        }
    }
    for id in base.keys() {
        if !target.contains_key(id) {
            ops.insert(id.clone(), DeltaOp::Remove(id.clone()));
        }
    }
    ops
}

impl PlaylistDelta {
    pub fn new(
        delta_id: impl Into<String>,
        base_id: impl Into<String>,
        target_id: impl Into<String>,
        branch_id: impl Into<String>,
        revision: u64,
        created_at_ms: u64,
        author: impl Into<String>,
        summary: impl Into<String>,
    ) -> BranchResult<Self> {
        Ok(Self {
            delta_id: check_id(&delta_id.into(), "delta_id")?,
            base_snapshot_id: check_id(&base_id.into(), "base_snapshot_id")?,
            target_snapshot_id: check_id(&target_id.into(), "target_snapshot_id")?,
            branch_id: check_id(&branch_id.into(), "branch_id")?,
            revision,
            created_at_ms,
            author: check_non_empty(&author.into(), "author")?,
            summary: check_non_empty(&summary.into(), "summary")?,
            track_ops: BTreeMap::new(),
            clip_ops: BTreeMap::new(),
            marker_ops: BTreeMap::new(),
            replace_tempo_map: None,
        })
    }

    pub fn apply_to(&self, base: &PlaylistSnapshot) -> BranchResult<PlaylistSnapshot> {
        if base.snapshot_id != self.base_snapshot_id {
            return Err(BranchSpecError::InvalidState(format!(
                "增量基线不匹配：期望 {}，实际 {}",
                self.base_snapshot_id, base.snapshot_id
            )));
        }
        let mut next = base.clone();
        next.snapshot_id = self.target_snapshot_id.clone();
        next.branch_id = self.branch_id.clone();
        next.revision = self.revision;
        next.parent_snapshot_id = Some(base.snapshot_id.clone());
        next.created_at_ms = self.created_at_ms;
        next.author = self.author.clone();
        next.message = self.summary.clone();
        apply_map_ops(&mut next.tracks, &self.track_ops);
        apply_map_ops(&mut next.clips, &self.clip_ops);
        apply_map_ops(&mut next.markers, &self.marker_ops);
        if let Some(tm) = &self.replace_tempo_map {
            if tm.is_empty() {
                return Err(BranchSpecError::InvalidParameter(
                    "tempo_map",
                    "替换后的速度映射表不能为空".to_string(),
                ));
            }
            next.tempo_map = tm.clone();
        }
        Ok(next)
    }

    pub fn from_snapshots(
        delta_id: impl Into<String>,
        base: &PlaylistSnapshot,
        target: &PlaylistSnapshot,
    ) -> BranchResult<Self> {
        let mut d = Self::new(
            delta_id,
            base.snapshot_id.clone(),
            target.snapshot_id.clone(),
            target.branch_id.clone(),
            target.revision,
            target.created_at_ms,
            target.author.clone(),
            target.message.clone(),
        )?;
        d.track_ops = diff_map_ops(&base.tracks, &target.tracks);
        d.clip_ops = diff_map_ops(&base.clips, &target.clips);
        d.marker_ops = diff_map_ops(&base.markers, &target.markers);
        if base.tempo_map != target.tempo_map {
            d.replace_tempo_map = Some(target.tempo_map.clone());
        }
        Ok(d)
    }
}

pub fn compact_deltas(deltas: &[PlaylistDelta], new_delta_id: &str) -> BranchResult<PlaylistDelta> {
    let first = deltas.first().ok_or_else(|| {
        BranchSpecError::InvalidParameter("deltas", "待压缩的增量序列不能为空".to_string())
    })?;
    let last = deltas.last().ok_or_else(|| {
        BranchSpecError::InvalidParameter("deltas", "待压缩的增量序列不能为空".to_string())
    })?;
    for w in deltas.windows(2) {
        if w[0].target_snapshot_id != w[1].base_snapshot_id {
            return Err(BranchSpecError::IntegrityViolation(format!(
                "增量链断裂：{} 未连接到 {}",
                w[0].target_snapshot_id, w[1].base_snapshot_id
            )));
        }
    }
    let mut merged = PlaylistDelta::new(
        new_delta_id,
        first.base_snapshot_id.clone(),
        last.target_snapshot_id.clone(),
        last.branch_id.clone(),
        last.revision,
        last.created_at_ms,
        last.author.clone(),
        format!("压缩合并 {} 条增量记录", deltas.len()),
    )?;
    for d in deltas {
        merged.track_ops.extend(d.track_ops.clone());
        merged.clip_ops.extend(d.clip_ops.clone());
        merged.marker_ops.extend(d.marker_ops.clone());
        if let Some(tm) = &d.replace_tempo_map {
            merged.replace_tempo_map = Some(tm.clone());
        }
    }
    Ok(merged)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchNode {
    pub branch_id: String,
    pub display_name: String,
    pub description: String,
    pub parent_branch_id: Option<String>,
    pub base_snapshot_id: String,
    pub head_snapshot_id: String,
    pub status: BranchStatus,
    pub share_mode: ShareMode,
    pub protected: bool,
    pub dirty: bool,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub tags: BTreeSet<String>,
    pub switch_count: u64,
    pub snapshot_ids: Vec<String>,
}

impl BranchNode {
    pub fn can_delete(&self) -> BranchResult<()> {
        if self.protected {
            return Err(BranchSpecError::ProtectedBranch(self.branch_id.clone()));
        }
        if self.status == BranchStatus::Active {
            return Err(BranchSpecError::InvalidState(format!(
                "无法删除当前激活的分支 {}",
                self.branch_id
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransportSnapshot {
    pub playhead_tick: u64,
    pub loop_enabled: bool,
    pub loop_range: Option<TimeRange>,
    pub is_playing: bool,
    pub monitored_tracks: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetTransferPlan {
    pub keep_resident: BTreeSet<String>,
    pub to_preload: BTreeSet<String>,
    pub to_evict: BTreeSet<String>,
    pub estimated_preload_bytes: u64,
    pub estimated_reused_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    pub domain: &'static str,
    pub entity_id: String,
    pub kind: DiffKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDiff {
    pub entries: Vec<DiffEntry>,
    pub tempo_changed: bool,
}

fn diff_domain<T: PartialEq>(
    out: &mut Vec<DiffEntry>,
    domain: &'static str,
    base: &BTreeMap<String, T>,
    target: &BTreeMap<String, T>,
) {
    for (id, v) in target {
        match base.get(id) {
            None => out.push(DiffEntry {
                domain,
                entity_id: id.clone(),
                kind: DiffKind::Added,
            }),
            Some(old) if old != v => out.push(DiffEntry {
                domain,
                entity_id: id.clone(),
                kind: DiffKind::Modified,
            }),
            _ => {}
        }
    }
    for id in base.keys() {
        if !target.contains_key(id) {
            out.push(DiffEntry {
                domain,
                entity_id: id.clone(),
                kind: DiffKind::Removed,
            });
        }
    }
}

pub fn diff_snapshots(base: &PlaylistSnapshot, target: &PlaylistSnapshot) -> PlaylistDiff {
    let mut entries = Vec::new();
    diff_domain(&mut entries, "track", &base.tracks, &target.tracks);
    diff_domain(&mut entries, "clip", &base.clips, &target.clips);
    diff_domain(&mut entries, "marker", &base.markers, &target.markers);
    PlaylistDiff {
        entries,
        tempo_changed: base.tempo_map != target.tempo_map,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPlan {
    pub from_branch_id: String,
    pub to_branch_id: String,
    pub strategy: SwitchStrategy,
    pub diff: PlaylistDiff,
    pub transfer_plan: AssetTransferPlan,
    pub adjusted_transport: TransportSnapshot,
    pub cost_score: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRecord {
    pub sequence: u64,
    pub from_branch_id: String,
    pub to_branch_id: String,
    pub strategy: SwitchStrategy,
    pub switched_at_ms: u64,
    pub reused_assets: usize,
    pub preloaded_assets: usize,
    pub evicted_assets: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeResolution {
    KeepOurs,
    KeepTheirs,
    FailOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflictRecord {
    pub domain: &'static str,
    pub entity_id: String,
    pub resolved_with: MergeResolution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub target_branch_id: String,
    pub source_branch_id: String,
    pub ancestor_snapshot_id: String,
    pub new_snapshot_id: String,
    pub applied_changes: usize,
    pub conflicts: Vec<MergeConflictRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageSavingsReport {
    pub branch_count: usize,
    pub snapshot_count: usize,
    pub full_copy_estimated_bytes: u64,
    pub unique_pool_bytes: u64,
    pub saved_bytes: u64,
    pub dedup_ratio_permille: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogAuditReport {
    pub healthy: bool,
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
    pub active_branch_id: Option<String>,
    pub total_branches: usize,
    pub total_snapshots: usize,
    pub total_deltas: usize,
}

fn merge_domain<T: Clone + PartialEq>(
    domain: &'static str,
    target_branch_id: &str,
    ancestor: &BTreeMap<String, T>,
    source: &BTreeMap<String, T>,
    target: &BTreeMap<String, T>,
    merged: &mut BTreeMap<String, T>,
    resolution: MergeResolution,
    conflicts: &mut Vec<MergeConflictRecord>,
) -> BranchResult<usize> {
    let mut applied = 0usize;
    for (id, src_val) in source {
        let anc_val = ancestor.get(id);
        let tgt_val = target.get(id);
        if anc_val == Some(src_val) {
            continue;
        }
        if anc_val == tgt_val || tgt_val == Some(src_val) {
            merged.insert(id.clone(), src_val.clone());
            applied += 1;
        } else {
            match resolution {
                MergeResolution::FailOnConflict => {
                    return Err(BranchSpecError::MergeConflict(
                        target_branch_id.to_string(),
                        id.clone(),
                        format!("{} 双方均已变更", domain),
                    ));
                }
                MergeResolution::KeepOurs => conflicts.push(MergeConflictRecord {
                    domain,
                    entity_id: id.clone(),
                    resolved_with: resolution,
                }),
                MergeResolution::KeepTheirs => {
                    merged.insert(id.clone(), src_val.clone());
                    conflicts.push(MergeConflictRecord {
                        domain,
                        entity_id: id.clone(),
                        resolved_with: resolution,
                    });
                }
            }
        }
    }
    Ok(applied)
}

#[derive(Debug, Clone)]
pub struct ProjectAlternativeManager {
    policy: BranchPolicy,
    pool: SharedMetadataPool,
    branches: BTreeMap<String, BranchNode>,
    snapshots: BTreeMap<String, PlaylistSnapshot>,
    deltas: BTreeMap<String, PlaylistDelta>,
    branch_delta_chains: BTreeMap<String, Vec<String>>,
    active_branch_id: Option<String>,
    transport: TransportSnapshot,
    switch_history: VecDeque<SwitchRecord>,
    next_switch_seq: u64,
    next_revision: u64,
}

impl ProjectAlternativeManager {
    pub fn new(policy: BranchPolicy) -> BranchResult<Self> {
        policy.validate()?;
        let pool = SharedMetadataPool::new(policy.limits.max_shared_assets)?;
        Ok(Self {
            policy,
            pool,
            branches: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            deltas: BTreeMap::new(),
            branch_delta_chains: BTreeMap::new(),
            active_branch_id: None,
            transport: TransportSnapshot::default(),
            switch_history: VecDeque::new(),
            next_switch_seq: 1,
            next_revision: 1,
        })
    }

    pub fn active_branch_id(&self) -> Option<&str> {
        self.active_branch_id.as_deref()
    }
    pub fn transport(&self) -> &TransportSnapshot {
        &self.transport
    }
    pub fn switch_history(&self) -> Vec<SwitchRecord> {
        self.switch_history.iter().cloned().collect()
    }

    pub fn update_transport(&mut self, transport: TransportSnapshot) -> BranchResult<()> {
        if transport.loop_range.is_some_and(|r| r.is_empty()) {
            return Err(BranchSpecError::InvalidParameter(
                "loop_range",
                "循环选区时长必须大于 0".to_string(),
            ));
        }
        self.transport = transport;
        Ok(())
    }

    pub fn register_asset(&mut self, record: AssetRecord) -> BranchResult<(String, bool)> {
        self.pool.register_or_dedup(record)
    }

    pub fn create_root_branch(
        &mut self,
        branch_id: impl Into<String>,
        display_name: impl Into<String>,
        initial_snapshot_id: impl Into<String>,
        author: impl Into<String>,
        created_at_ms: u64,
    ) -> BranchResult<()> {
        if !self.branches.is_empty() {
            return Err(BranchSpecError::InvalidState(
                "根分支已存在，请使用 fork_branch 创建子分支".to_string(),
            ));
        }
        let branch_id = check_id(&branch_id.into(), "branch_id")?;
        let display_name = check_non_empty(&display_name.into(), "display_name")?;
        let snapshot_id = check_id(&initial_snapshot_id.into(), "initial_snapshot_id")?;
        let snap = PlaylistSnapshot::empty(
            snapshot_id.clone(),
            branch_id.clone(),
            author,
            "初始化工程主版本分支",
            created_at_ms,
        )?;
        let node = BranchNode {
            branch_id: branch_id.clone(),
            display_name,
            description: "工程主版本基线".to_string(),
            parent_branch_id: None,
            base_snapshot_id: snapshot_id.clone(),
            head_snapshot_id: snapshot_id.clone(),
            status: BranchStatus::Active,
            share_mode: self.policy.default_share_mode,
            protected: self.policy.protect_root_branch,
            dirty: false,
            created_at_ms,
            updated_at_ms: created_at_ms,
            tags: BTreeSet::new(),
            switch_count: 1,
            snapshot_ids: vec![snapshot_id.clone()],
        };
        self.snapshots.insert(snapshot_id, snap);
        self.branches.insert(branch_id.clone(), node);
        self.branch_delta_chains
            .insert(branch_id.clone(), Vec::new());
        self.active_branch_id = Some(branch_id);
        self.next_revision = 2;
        Ok(())
    }

    pub fn branch(&self, branch_id: &str) -> BranchResult<&BranchNode> {
        self.branches
            .get(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))
    }

    pub fn snapshot(&self, snapshot_id: &str) -> BranchResult<&PlaylistSnapshot> {
        self.snapshots
            .get(snapshot_id)
            .ok_or_else(|| BranchSpecError::NotFound("播放列表快照", snapshot_id.to_string()))
    }

    pub fn head_snapshot(&self, branch_id: &str) -> BranchResult<&PlaylistSnapshot> {
        self.snapshot(&self.branch(branch_id)?.head_snapshot_id)
    }

    pub fn ancestry_chain(&self, branch_id: &str) -> BranchResult<Vec<String>> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cur = Some(branch_id.to_string());
        while let Some(id) = cur {
            if !visited.insert(id.clone()) {
                return Err(BranchSpecError::CycleDetected(id));
            }
            let node = self.branch(&id)?;
            chain.push(id);
            cur = node.parent_branch_id.clone();
        }
        Ok(chain)
    }

    pub fn branch_depth(&self, branch_id: &str) -> BranchResult<usize> {
        Ok(self.ancestry_chain(branch_id)?.len().saturating_sub(1))
    }

    pub fn find_common_ancestor(&self, a: &str, b: &str) -> BranchResult<Option<String>> {
        let set_a: BTreeSet<String> = self.ancestry_chain(a)?.into_iter().collect();
        Ok(self
            .ancestry_chain(b)?
            .into_iter()
            .find(|id| set_a.contains(id)))
    }

    pub fn fork_branch(
        &mut self,
        parent_id: &str,
        new_id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
        share_mode: Option<ShareMode>,
        created_at_ms: u64,
    ) -> BranchResult<String> {
        if self.branches.len() >= self.policy.limits.max_branches {
            return Err(BranchSpecError::QuotaExceeded(
                "版本分支",
                self.branches.len(),
                self.policy.limits.max_branches,
            ));
        }
        let new_id = check_id(&new_id.into(), "new_branch_id")?;
        if self.branches.contains_key(&new_id) {
            return Err(BranchSpecError::DuplicateId("版本分支", new_id));
        }
        let display_name = check_non_empty(&display_name.into(), "display_name")?;
        let depth = self.branch_depth(parent_id)?;
        if depth.saturating_add(1) > self.policy.limits.max_branch_depth {
            return Err(BranchSpecError::QuotaExceeded(
                "分支嵌套深度",
                depth + 1,
                self.policy.limits.max_branch_depth,
            ));
        }
        let parent_head = self.branch(parent_id)?.head_snapshot_id.clone();
        let mut fork_snap = self.snapshot(&parent_head)?.clone();
        let mode = share_mode.unwrap_or(self.policy.default_share_mode);
        let snap_id = format!("{}-base-r{}", new_id, self.next_revision);
        fork_snap.snapshot_id = snap_id.clone();
        fork_snap.branch_id = new_id.clone();
        fork_snap.parent_snapshot_id = Some(parent_head);
        fork_snap.revision = self.next_revision;
        fork_snap.created_at_ms = created_at_ms;
        for aid in fork_snap.referenced_asset_ids() {
            self.pool.increment_ref(&aid)?;
        }
        self.snapshots.insert(snap_id.clone(), fork_snap);
        self.branches.insert(
            new_id.clone(),
            BranchNode {
                branch_id: new_id.clone(),
                display_name,
                description: description.into(),
                parent_branch_id: Some(parent_id.to_string()),
                base_snapshot_id: snap_id.clone(),
                head_snapshot_id: snap_id.clone(),
                status: BranchStatus::Dormant,
                share_mode: mode,
                protected: false,
                dirty: false,
                created_at_ms,
                updated_at_ms: created_at_ms,
                tags: BTreeSet::new(),
                switch_count: 0,
                snapshot_ids: vec![snap_id],
            },
        );
        self.branch_delta_chains.insert(new_id.clone(), Vec::new());
        self.next_revision = self.next_revision.saturating_add(1);
        Ok(new_id)
    }

    pub fn commit_delta(
        &mut self,
        branch_id: &str,
        mut delta: PlaylistDelta,
    ) -> BranchResult<String> {
        let status = self.branch(branch_id)?.status;
        if matches!(status, BranchStatus::Locked | BranchStatus::Archived) {
            return Err(BranchSpecError::InvalidState(format!(
                "分支 {} 状态为{}，禁止提交增量",
                branch_id, status
            )));
        }
        let head_id = self.branch(branch_id)?.head_snapshot_id.clone();
        if delta.branch_id != branch_id || delta.base_snapshot_id != head_id {
            return Err(BranchSpecError::InvalidState(
                "增量目标分支或基线快照不匹配".to_string(),
            ));
        }
        if self.snapshots.contains_key(&delta.target_snapshot_id) {
            return Err(BranchSpecError::DuplicateId(
                "播放列表快照",
                delta.target_snapshot_id,
            ));
        }
        let base_snap = self.snapshot(&head_id)?.clone();
        delta.revision = self.next_revision;
        let next_snap = delta.apply_to(&base_snap)?;
        next_snap.validate_references(&self.pool)?;
        for added in next_snap
            .referenced_asset_ids()
            .difference(&base_snap.referenced_asset_ids())
        {
            self.pool.increment_ref(added)?;
        }
        let target_id = next_snap.snapshot_id.clone();
        let delta_id = delta.delta_id.clone();
        let ts = delta.created_at_ms;
        self.snapshots.insert(target_id.clone(), next_snap);
        self.deltas.insert(delta_id.clone(), delta);
        self.branch_delta_chains
            .entry(branch_id.to_string())
            .or_default()
            .push(delta_id);
        if let Some(node) = self.branches.get_mut(branch_id) {
            node.head_snapshot_id = target_id.clone();
            node.updated_at_ms = ts;
            node.dirty = false;
            node.snapshot_ids.push(target_id.clone());
        }
        self.next_revision = self.next_revision.saturating_add(1);
        Ok(target_id)
    }

    pub fn mark_branch_dirty(&mut self, branch_id: &str, dirty: bool) -> BranchResult<()> {
        self.branches
            .get_mut(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?
            .dirty = dirty;
        Ok(())
    }

    pub fn add_branch_tag(&mut self, branch_id: &str, tag: impl Into<String>) -> BranchResult<()> {
        let tag = check_id(&tag.into(), "tag")?;
        let lim = self.policy.limits.max_tags_per_branch;
        let node = self
            .branches
            .get_mut(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?;
        if !node.tags.contains(&tag) && node.tags.len() >= lim {
            return Err(BranchSpecError::QuotaExceeded(
                "单分支标签",
                node.tags.len(),
                lim,
            ));
        }
        node.tags.insert(tag);
        Ok(())
    }

    pub fn remove_branch_tag(&mut self, branch_id: &str, tag: &str) -> BranchResult<bool> {
        Ok(self
            .branches
            .get_mut(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?
            .tags
            .remove(tag))
    }

    pub fn set_branch_protected(&mut self, branch_id: &str, protected: bool) -> BranchResult<()> {
        self.branches
            .get_mut(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?
            .protected = protected;
        Ok(())
    }

    pub fn rename_branch(
        &mut self,
        branch_id: &str,
        new_name: impl Into<String>,
    ) -> BranchResult<()> {
        let clean = check_non_empty(&new_name.into(), "display_name")?;
        self.branches
            .get_mut(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?
            .display_name = clean;
        Ok(())
    }

    pub fn plan_switch(
        &self,
        target_branch_id: &str,
        strategy: Option<SwitchStrategy>,
    ) -> BranchResult<SwitchPlan> {
        let active_id = self
            .active_branch_id
            .as_deref()
            .ok_or_else(|| BranchSpecError::InvalidState("当前不存在激活分支".to_string()))?;
        if active_id == target_branch_id {
            return Err(BranchSpecError::InvalidState(format!(
                "目标分支 {} 已处于激活状态",
                target_branch_id
            )));
        }
        let active_node = self.branch(active_id)?;
        let target_node = self.branch(target_branch_id)?;
        if target_node.status == BranchStatus::Archived {
            return Err(BranchSpecError::InvalidState(format!(
                "目标分支 {} 已归档，无法直接切换",
                target_branch_id
            )));
        }
        if self.policy.require_clean_switch && active_node.dirty {
            return Err(BranchSpecError::InvalidState(format!(
                "当前分支 {} 存在未提交改动，策略禁止直接切换",
                active_id
            )));
        }
        let chosen = strategy.unwrap_or(self.policy.default_switch_strategy);
        let from_snap = self.head_snapshot(active_id)?;
        let to_snap = self.head_snapshot(target_branch_id)?;
        let diff = diff_snapshots(from_snap, to_snap);
        let fa = from_snap.referenced_asset_ids();
        let ta = to_snap.referenced_asset_ids();
        let keep_resident: BTreeSet<String> = fa.intersection(&ta).cloned().collect();
        let to_preload: BTreeSet<String> = ta.difference(&fa).cloned().collect();
        let to_evict: BTreeSet<String> = fa.difference(&ta).cloned().collect();
        let estimated_preload_bytes: u64 = to_preload
            .iter()
            .filter_map(|id| self.pool.get(id))
            .map(|r| r.byte_size)
            .sum();
        let estimated_reused_bytes: u64 = keep_resident
            .iter()
            .filter_map(|id| self.pool.get(id))
            .map(|r| r.byte_size)
            .sum();
        let mut adjusted = self.transport.clone();
        if chosen == SwitchStrategy::SafeFlush {
            adjusted.is_playing = false;
            adjusted.monitored_tracks.clear();
        } else {
            adjusted
                .monitored_tracks
                .retain(|tid| to_snap.tracks.contains_key(tid));
        }
        let cost_score = (diff.entries.len() as u64) * 10
            + estimated_preload_bytes / 1024
            + to_evict.len() as u64;
        Ok(SwitchPlan {
            from_branch_id: active_id.to_string(),
            to_branch_id: target_branch_id.to_string(),
            strategy: chosen,
            diff,
            transfer_plan: AssetTransferPlan {
                keep_resident,
                to_preload,
                to_evict,
                estimated_preload_bytes,
                estimated_reused_bytes,
            },
            adjusted_transport: adjusted,
            cost_score,
        })
    }

    pub fn switch_to_branch(
        &mut self,
        target_branch_id: &str,
        strategy: Option<SwitchStrategy>,
        switched_at_ms: u64,
    ) -> BranchResult<SwitchRecord> {
        let plan = self.plan_switch(target_branch_id, strategy)?;
        let (from_id, to_id) = (plan.from_branch_id.clone(), plan.to_branch_id.clone());
        if let Some(old) = self.branches.get_mut(&from_id) {
            if old.status == BranchStatus::Active {
                old.status = BranchStatus::Dormant;
            }
        }
        if let Some(new) = self.branches.get_mut(&to_id) {
            new.status = BranchStatus::Active;
            new.switch_count = new.switch_count.saturating_add(1);
            new.updated_at_ms = switched_at_ms;
        }
        self.active_branch_id = Some(to_id.clone());
        self.transport = plan.adjusted_transport;
        let rec = SwitchRecord {
            sequence: self.next_switch_seq,
            from_branch_id: from_id,
            to_branch_id: to_id,
            strategy: plan.strategy,
            switched_at_ms,
            reused_assets: plan.transfer_plan.keep_resident.len(),
            preloaded_assets: plan.transfer_plan.to_preload.len(),
            evicted_assets: plan.transfer_plan.to_evict.len(),
        };
        self.next_switch_seq = self.next_switch_seq.saturating_add(1);
        self.switch_history.push_back(rec.clone());
        while self.switch_history.len() > self.policy.limits.max_switch_history {
            self.switch_history.pop_front();
        }
        Ok(rec)
    }

    pub fn rollback_last_switch(&mut self, rolled_back_at_ms: u64) -> BranchResult<SwitchRecord> {
        let last =
            self.switch_history.back().cloned().ok_or_else(|| {
                BranchSpecError::InvalidState("切换历史为空，无法回滚".to_string())
            })?;
        self.switch_to_branch(&last.from_branch_id, Some(last.strategy), rolled_back_at_ms)
    }

    pub fn delete_branch(&mut self, branch_id: &str) -> BranchResult<AssetGcReport> {
        self.branch(branch_id)?.can_delete()?;
        if self
            .branches
            .values()
            .any(|b| b.parent_branch_id.as_deref() == Some(branch_id))
        {
            return Err(BranchSpecError::InvalidState(format!(
                "分支 {} 仍存在子分支，请先处理子分支",
                branch_id
            )));
        }
        let removed = self
            .branches
            .remove(branch_id)
            .ok_or_else(|| BranchSpecError::NotFound("版本分支", branch_id.to_string()))?;
        if let Some(dids) = self.branch_delta_chains.remove(branch_id) {
            for id in dids {
                self.deltas.remove(&id);
            }
        }
        let mut released = BTreeSet::new();
        for sid in &removed.snapshot_ids {
            if let Some(s) = self.snapshots.remove(sid) {
                released.extend(s.referenced_asset_ids());
            }
        }
        let live = self.collect_live_asset_refs();
        for aid in released {
            let mut cur = self.pool.ref_count(&aid);
            let act = live.get(&aid).copied().unwrap_or(0);
            while cur > act {
                self.pool.decrement_ref(&aid)?;
                cur -= 1;
            }
        }
        Ok(self.pool.collect_unreferenced(true))
    }

    pub fn merge_branch(
        &mut self,
        source_id: &str,
        target_id: &str,
        resolution: MergeResolution,
        new_snap_id: impl Into<String>,
        author: impl Into<String>,
        merged_at_ms: u64,
    ) -> BranchResult<MergeReport> {
        if source_id == target_id {
            return Err(BranchSpecError::InvalidParameter(
                "source_branch_id",
                "源分支与目标分支不能相同".to_string(),
            ));
        }
        let new_snap_id = check_id(&new_snap_id.into(), "new_snapshot_id")?;
        if self.snapshots.contains_key(&new_snap_id) {
            return Err(BranchSpecError::DuplicateId("播放列表快照", new_snap_id));
        }
        let anc_branch = self
            .find_common_ancestor(source_id, target_id)?
            .ok_or_else(|| {
                BranchSpecError::IntegrityViolation("两分支不存在共同祖先".to_string())
            })?;
        let anc_snap_id = self.branch(&anc_branch)?.head_snapshot_id.clone();
        let (anc, src, tgt) = (
            self.snapshot(&anc_snap_id)?.clone(),
            self.head_snapshot(source_id)?.clone(),
            self.head_snapshot(target_id)?.clone(),
        );
        let mut merged = tgt.clone();
        let mut conflicts = Vec::new();
        let mut applied = 0usize;
        applied += merge_domain(
            "track",
            target_id,
            &anc.tracks,
            &src.tracks,
            &tgt.tracks,
            &mut merged.tracks,
            resolution,
            &mut conflicts,
        )?;
        applied += merge_domain(
            "clip",
            target_id,
            &anc.clips,
            &src.clips,
            &tgt.clips,
            &mut merged.clips,
            resolution,
            &mut conflicts,
        )?;
        applied += merge_domain(
            "marker",
            target_id,
            &anc.markers,
            &src.markers,
            &tgt.markers,
            &mut merged.markers,
            resolution,
            &mut conflicts,
        )?;
        merged.snapshot_id = new_snap_id.clone();
        merged.branch_id = target_id.to_string();
        merged.revision = self.next_revision;
        merged.parent_snapshot_id = Some(tgt.snapshot_id.clone());
        merged.created_at_ms = merged_at_ms;
        merged.author = check_non_empty(&author.into(), "author")?;
        merged.message = format!("合并分支 {} 至 {}", source_id, target_id);
        merged.validate_references(&self.pool)?;
        let delta = PlaylistDelta::from_snapshots(
            format!("merge-{}-r{}", target_id, self.next_revision),
            &tgt,
            &merged,
        )?;
        self.commit_delta(target_id, delta)?;
        Ok(MergeReport {
            target_branch_id: target_id.to_string(),
            source_branch_id: source_id.to_string(),
            ancestor_snapshot_id: anc_snap_id,
            new_snapshot_id: new_snap_id,
            applied_changes: applied,
            conflicts,
        })
    }

    pub fn compact_branch_deltas(&mut self, branch_id: &str) -> BranchResult<Option<usize>> {
        let dids = self
            .branch_delta_chains
            .get(branch_id)
            .cloned()
            .unwrap_or_default();
        if dids.len() < self.policy.auto_compact_threshold {
            return Ok(None);
        }
        let chain: Vec<PlaylistDelta> = dids
            .iter()
            .filter_map(|id| self.deltas.get(id).cloned())
            .collect();
        if chain.len() < 2 {
            return Ok(None);
        }
        let new_id = format!("compact-{}-r{}", branch_id, self.next_revision);
        let compacted = compact_deltas(&chain, &new_id)?;
        for id in &dids {
            self.deltas.remove(id);
        }
        self.deltas.insert(new_id.clone(), compacted);
        self.branch_delta_chains
            .insert(branch_id.to_string(), vec![new_id]);
        Ok(Some(dids.len()))
    }

    pub fn storage_savings_report(&self) -> StorageSavingsReport {
        let mut full_bytes: u64 = 0;
        for snap in self.snapshots.values() {
            for aid in snap.referenced_asset_ids() {
                if let Some(rec) = self.pool.get(&aid) {
                    full_bytes = full_bytes.saturating_add(rec.byte_size);
                }
            }
        }
        let unique = self.pool.total_unique_bytes();
        let saved = full_bytes.saturating_sub(unique);
        let ratio = if full_bytes == 0 {
            0
        } else {
            ((saved.saturating_mul(1000)) / full_bytes) as u32
        };
        StorageSavingsReport {
            branch_count: self.branches.len(),
            snapshot_count: self.snapshots.len(),
            full_copy_estimated_bytes: full_bytes,
            unique_pool_bytes: unique,
            saved_bytes: saved,
            dedup_ratio_permille: ratio,
        }
    }

    pub fn audit(&self) -> CatalogAuditReport {
        let mut issues = Vec::new();
        let mut warnings = Vec::new();
        let active_count = self
            .branches
            .values()
            .filter(|b| b.status == BranchStatus::Active)
            .count();
        if !self.branches.is_empty() && active_count != 1 {
            issues.push(format!("激活分支数量异常：期望 1，实际 {}", active_count));
        }
        for b in self.branches.values() {
            if let Err(e) = self.ancestry_chain(&b.branch_id) {
                issues.push(e.to_string());
            }
            if !self.snapshots.contains_key(&b.head_snapshot_id) {
                issues.push(format!(
                    "分支 {} 头快照 {} 缺失",
                    b.branch_id, b.head_snapshot_id
                ));
            }
            if let Some(ch) = self.branch_delta_chains.get(&b.branch_id) {
                if ch.len() > self.policy.limits.max_delta_chain_len {
                    warnings.push(format!("分支 {} 增量链过长", b.branch_id));
                }
            }
        }
        for s in self.snapshots.values() {
            if let Err(e) = s.validate_references(&self.pool) {
                issues.push(format!("快照 {} 校验失败：{}", s.snapshot_id, e));
            }
        }
        warnings.extend(
            self.pool
                .reconcile_ref_counts(&self.collect_live_asset_refs()),
        );
        CatalogAuditReport {
            healthy: issues.is_empty(),
            issues,
            warnings,
            active_branch_id: self.active_branch_id.clone(),
            total_branches: self.branches.len(),
            total_snapshots: self.snapshots.len(),
            total_deltas: self.deltas.len(),
        }
    }

    pub fn export_manifest(&self) -> String {
        let mut lines = vec![
            "manifest_version=1".to_string(),
            format!(
                "active_branch={}",
                self.active_branch_id.as_deref().unwrap_or("none")
            ),
            format!("branches={}", self.branches.len()),
            format!("snapshots={}", self.snapshots.len()),
            format!("assets={}", self.pool.len()),
        ];
        for b in self.branches.values() {
            let hash = self
                .snapshots
                .get(&b.head_snapshot_id)
                .map(|s| s.content_hash().to_hex())
                .unwrap_or_else(|| "missing".to_string());
            lines.push(format!(
                "branch id={} parent={} head={} status={:?} mode={:?} hash={}",
                b.branch_id,
                b.parent_branch_id.as_deref().unwrap_or("-"),
                b.head_snapshot_id,
                b.status,
                b.share_mode,
                hash
            ));
        }
        lines.join("\n")
    }

    fn collect_live_asset_refs(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for s in self.snapshots.values() {
            for aid in s.referenced_asset_ids() {
                *counts.entry(aid).or_insert(0) += 1;
            }
        }
        counts
    }
}
