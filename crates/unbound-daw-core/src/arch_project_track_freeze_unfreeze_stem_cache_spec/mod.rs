use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BYTES_PER_F32_SAMPLE: u64 = 4;
const BYTES_PER_F64_SAMPLE: u64 = 8;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_SAMPLE_RATE: u32 = 8_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    TrackAlreadyExists(String),
    TrackNotFound(String),
    InvalidSampleRate(u32),
    InvalidFrameCount(u64),
    InvalidCutoffSlot(u32),
    NoSlotsToFreeze(String),
    InvalidStateTransition {
        track_id: String,
        from: FreezeState,
        to: FreezeState,
    },
    InvalidTailPolicy(String),
    CacheAlreadyExists(String),
    CacheBudgetExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
    CacheNotFound(String),
    EditBlockedWhileFrozen {
        track_id: String,
        reason: String,
    },
    PluginSnapshotCorrupted {
        track_id: String,
        slot_index: u32,
    },
    InvalidInput(String),
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackAlreadyExists(id) => write!(f, "轨道已存在：{}", id),
            Self::TrackNotFound(id) => write!(f, "未找到轨道：{}", id),
            Self::InvalidSampleRate(sr) => write!(f, "采样率超出有效范围：{}", sr),
            Self::InvalidFrameCount(frames) => write!(f, "无效的音频帧数：{}", frames),
            Self::InvalidCutoffSlot(slot) => write!(f, "截断插槽索引无效：{}", slot),
            Self::NoSlotsToFreeze(id) => write!(f, "轨道无可冻结插槽：{}", id),
            Self::InvalidStateTransition { track_id, from, to } => {
                write!(f, "轨道 {} 不允许从 {:?} 切换至 {:?}", track_id, from, to)
            }
            Self::InvalidTailPolicy(msg) => write!(f, "尾音缓冲策略无效：{}", msg),
            Self::CacheAlreadyExists(id) => write!(f, "分轨缓存标识已存在：{}", id),
            Self::CacheBudgetExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "分轨缓存空间不足：需要 {} 字节，当前可用 {} 字节",
                required_bytes, available_bytes
            ),
            Self::CacheNotFound(id) => write!(f, "未找到分轨缓存：{}", id),
            Self::EditBlockedWhileFrozen { track_id, reason } => {
                write!(f, "轨道 {} 处于冻结只读状态：{}", track_id, reason)
            }
            Self::PluginSnapshotCorrupted {
                track_id,
                slot_index,
            } => write!(
                f,
                "轨道 {} 插槽 {} 的插件状态快照校验失败",
                track_id, slot_index
            ),
            Self::InvalidInput(msg) => write!(f, "输入参数无效：{}", msg),
        }
    }
}

impl Error for FreezeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeState {
    Live,
    Rendering,
    Frozen,
    Stale,
    Unfreezing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeScope {
    FullTrack,
    UpToSlot(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginKind {
    Instrument,
    InsertEffect,
    SendEffect,
    Metering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    TempoBpm,
    TimeSignature,
    SampleRate,
    MidiOrAudioClip,
    PreCutoffPluginState,
    PreCutoffAutomation,
    SidechainSource,
    UpstreamBus,
}

impl DependencyKind {
    fn label_zh(self) -> &'static str {
        match self {
            Self::TempoBpm => "速度变化",
            Self::TimeSignature => "拍号变化",
            Self::SampleRate => "采样率变化",
            Self::MidiOrAudioClip => "片段内容变化",
            Self::PreCutoffPluginState => "截断点前插件状态变化",
            Self::PreCutoffAutomation => "截断点前自动化包络变化",
            Self::SidechainSource => "侧链输入源变化",
            Self::UpstreamBus => "上游总线路由变化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditAction {
    ModifyClips,
    ModifyMidiNotes,
    EditPreCutoffPlugin,
    EditPreCutoffAutomation,
    ReorderSlotsCrossingCutoff,
    ChangeRoutingUpstream,
    EditPostCutoffPlugin,
    EditPostCutoffAutomation,
    AdjustFaderPanMuteSolo,
    RenameTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheEvictionPolicy {
    KeepUntilUnfreeze,
    ReleaseOnUnfreeze,
    PinForArchive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemFormat {
    F32Stereo,
    F64Stereo,
    F32Mono,
}

impl StemFormat {
    pub fn bytes_per_frame(self) -> u64 {
        match self {
            Self::F32Stereo => BYTES_PER_F32_SAMPLE * 2,
            Self::F64Stereo => BYTES_PER_F64_SAMPLE * 2,
            Self::F32Mono => BYTES_PER_F32_SAMPLE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginSlotSnapshot {
    pub slot_index: u32,
    pub plugin_id: String,
    pub kind: PluginKind,
    pub bypassed: bool,
    pub state_digest: u64,
    pub saved_digest_before_hibernate: Option<u64>,
    pub tail_seconds: f64,
    pub cpu_weight_percent: f64,
    pub hibernated: bool,
}

impl PluginSlotSnapshot {
    pub fn new(
        slot_index: u32,
        plugin_id: impl Into<String>,
        kind: PluginKind,
        bypassed: bool,
        state_digest: u64,
        tail_seconds: f64,
        cpu_weight_percent: f64,
    ) -> Result<Self, FreezeSpecError> {
        let plugin_id = plugin_id.into();
        if plugin_id.trim().is_empty() {
            return Err(FreezeSpecError::InvalidInput(
                "插件标识不能为空".to_string(),
            ));
        }
        if !tail_seconds.is_finite() || tail_seconds < 0.0 {
            return Err(FreezeSpecError::InvalidInput(
                "插件尾音时长必须为非负有限值".to_string(),
            ));
        }
        if !cpu_weight_percent.is_finite() || cpu_weight_percent < 0.0 {
            return Err(FreezeSpecError::InvalidInput(
                "插件算力占比必须为非负有限值".to_string(),
            ));
        }
        Ok(Self {
            slot_index,
            plugin_id,
            kind,
            bypassed,
            state_digest,
            saved_digest_before_hibernate: None,
            tail_seconds,
            cpu_weight_percent,
            hibernated: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyFingerprint {
    pub kind: DependencyKind,
    pub source_id: String,
    pub revision: u64,
    pub digest: u64,
}

impl DependencyFingerprint {
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind.label_zh(), self.source_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailPolicy {
    pub extra_safety_seconds: f64,
    pub min_tail_seconds: f64,
    pub max_tail_seconds: f64,
    pub silence_threshold_db: f64,
    pub include_instrument_release: bool,
    pub include_effect_tails: bool,
}

impl Default for TailPolicy {
    fn default() -> Self {
        Self {
            extra_safety_seconds: 0.25,
            min_tail_seconds: 0.5,
            max_tail_seconds: 12.0,
            silence_threshold_db: -96.0,
            include_instrument_release: true,
            include_effect_tails: true,
        }
    }
}

impl TailPolicy {
    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if !self.extra_safety_seconds.is_finite() || self.extra_safety_seconds < 0.0 {
            return Err(FreezeSpecError::InvalidTailPolicy(
                "安全缓冲秒数必须为非负有限值".to_string(),
            ));
        }
        if !self.min_tail_seconds.is_finite() || self.min_tail_seconds < 0.0 {
            return Err(FreezeSpecError::InvalidTailPolicy(
                "最小尾音秒数必须为非负有限值".to_string(),
            ));
        }
        if !self.max_tail_seconds.is_finite() || self.max_tail_seconds < self.min_tail_seconds {
            return Err(FreezeSpecError::InvalidTailPolicy(
                "最大尾音秒数不得小于最小尾音秒数".to_string(),
            ));
        }
        if !self.silence_threshold_db.is_finite() || self.silence_threshold_db > 0.0 {
            return Err(FreezeSpecError::InvalidTailPolicy(
                "静音检测阈值必须小于等于零分贝".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailComputation {
    pub base_content_frames: u64,
    pub raw_tail_seconds: f64,
    pub clamped_tail_seconds: f64,
    pub tail_frames: u64,
    pub total_render_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemCacheEntry {
    pub cache_id: String,
    pub track_id: String,
    pub format: StemFormat,
    pub sample_rate: u32,
    pub cutoff_slot: Option<u32>,
    pub start_frame: u64,
    pub content_frames: u64,
    pub tail_frames: u64,
    pub total_frames: u64,
    pub size_bytes: u64,
    pub audio_digest: u64,
    pub policy: CacheEvictionPolicy,
    pub revision: u64,
    pub dependency_snapshot: BTreeMap<String, DependencyFingerprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeJournalEntry {
    pub sequence: u64,
    pub track_id: String,
    pub from_state: FreezeState,
    pub to_state: FreezeState,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGuardDecision {
    pub allowed: bool,
    pub requires_unfreeze: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnfreezeReport {
    pub track_id: String,
    pub restored_plugins: usize,
    pub released_cache_id: Option<String>,
    pub preserved_post_cutoff_slots: usize,
    pub cpu_restored_percent: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackFreezeRecord {
    pub track_id: String,
    pub sample_rate: u32,
    pub start_frame: u64,
    pub content_frames: u64,
    pub state: FreezeState,
    pub scope: Option<FreezeScope>,
    pub active_cache_id: Option<String>,
    pub slots: BTreeMap<u32, PluginSlotSnapshot>,
    pub dependencies: BTreeMap<String, DependencyFingerprint>,
    pub stale_reasons: BTreeSet<String>,
    pub post_cutoff_edit_count: u64,
    pub revision: u64,
}

pub struct FreezeStemCacheCoordinator {
    tracks: BTreeMap<String, TrackFreezeRecord>,
    caches: BTreeMap<String, StemCacheEntry>,
    dependency_index: BTreeMap<String, BTreeSet<String>>,
    journal: Vec<FreezeJournalEntry>,
    cache_budget_bytes: u64,
    next_sequence: u64,
}

impl FreezeStemCacheCoordinator {
    pub fn new(cache_budget_bytes: u64) -> Self {
        Self {
            tracks: BTreeMap::new(),
            caches: BTreeMap::new(),
            dependency_index: BTreeMap::new(),
            journal: Vec::new(),
            cache_budget_bytes,
            next_sequence: 1,
        }
    }

    pub fn register_track(
        &mut self,
        track_id: impl Into<String>,
        sample_rate: u32,
        start_frame: u64,
        content_frames: u64,
    ) -> Result<(), FreezeSpecError> {
        let track_id = track_id.into();
        if track_id.trim().is_empty() {
            return Err(FreezeSpecError::InvalidInput(
                "轨道标识不能为空".to_string(),
            ));
        }
        if self.tracks.contains_key(&track_id) {
            return Err(FreezeSpecError::TrackAlreadyExists(track_id));
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(FreezeSpecError::InvalidSampleRate(sample_rate));
        }
        if content_frames == 0 {
            return Err(FreezeSpecError::InvalidFrameCount(content_frames));
        }
        self.tracks.insert(
            track_id.clone(),
            TrackFreezeRecord {
                track_id,
                sample_rate,
                start_frame,
                content_frames,
                state: FreezeState::Live,
                scope: None,
                active_cache_id: None,
                slots: BTreeMap::new(),
                dependencies: BTreeMap::new(),
                stale_reasons: BTreeSet::new(),
                post_cutoff_edit_count: 0,
                revision: 1,
            },
        );
        Ok(())
    }

    pub fn upsert_plugin_slot(
        &mut self,
        track_id: &str,
        snapshot: PluginSlotSnapshot,
    ) -> Result<(), FreezeSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if matches!(track.state, FreezeState::Frozen | FreezeState::Rendering) {
            return Err(FreezeSpecError::EditBlockedWhileFrozen {
                track_id: track_id.to_string(),
                reason: "冻结或预渲染期间不允许直接替换插件槽位".to_string(),
            });
        }
        track.slots.insert(snapshot.slot_index, snapshot);
        track.revision = track.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_dependency(
        &mut self,
        track_id: &str,
        dependency: DependencyFingerprint,
    ) -> Result<(), FreezeSpecError> {
        if dependency.source_id.trim().is_empty() {
            return Err(FreezeSpecError::InvalidInput(
                "依赖源标识不能为空".to_string(),
            ));
        }
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        let key = dependency.key();
        track.dependencies.insert(key.clone(), dependency);
        self.dependency_index
            .entry(key)
            .or_default()
            .insert(track_id.to_string());
        Ok(())
    }

    pub fn set_content_frames(
        &mut self,
        track_id: &str,
        content_frames: u64,
    ) -> Result<(), FreezeSpecError> {
        if content_frames == 0 {
            return Err(FreezeSpecError::InvalidFrameCount(content_frames));
        }
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if matches!(track.state, FreezeState::Frozen | FreezeState::Rendering) {
            return Err(FreezeSpecError::EditBlockedWhileFrozen {
                track_id: track_id.to_string(),
                reason: "冻结或预渲染期间不允许更改轨道内容长度".to_string(),
            });
        }
        track.content_frames = content_frames;
        track.revision = track.revision.saturating_add(1);
        Ok(())
    }

    pub fn compute_tail_extension(
        &self,
        track_id: &str,
        scope: FreezeScope,
        policy: &TailPolicy,
    ) -> Result<TailComputation, FreezeSpecError> {
        policy.validate()?;
        let track = self
            .tracks
            .get(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        let cutoff = resolve_cutoff(track, scope)?;
        let mut raw_tail_seconds = 0.0_f64;
        for (slot_idx, slot) in &track.slots {
            if let Some(limit) = cutoff
                && *slot_idx > limit
            {
                continue;
            }
            if slot.bypassed {
                continue;
            }
            let include = match slot.kind {
                PluginKind::Instrument => policy.include_instrument_release,
                PluginKind::InsertEffect | PluginKind::SendEffect => policy.include_effect_tails,
                PluginKind::Metering => false,
            };
            if include && slot.tail_seconds > raw_tail_seconds {
                raw_tail_seconds = slot.tail_seconds;
            }
        }
        let with_safety = raw_tail_seconds + policy.extra_safety_seconds;
        let clamped_tail_seconds = with_safety
            .max(policy.min_tail_seconds)
            .min(policy.max_tail_seconds);
        let tail_frames = (clamped_tail_seconds * f64::from(track.sample_rate)).ceil() as u64;
        let total_render_frames = track.content_frames.saturating_add(tail_frames);
        Ok(TailComputation {
            base_content_frames: track.content_frames,
            raw_tail_seconds,
            clamped_tail_seconds,
            tail_frames,
            total_render_frames,
        })
    }

    pub fn begin_freeze(
        &mut self,
        track_id: &str,
        scope: FreezeScope,
        format: StemFormat,
        cache_id: impl Into<String>,
        tail_policy: &TailPolicy,
        cache_policy: CacheEvictionPolicy,
    ) -> Result<StemCacheEntry, FreezeSpecError> {
        let cache_id = cache_id.into();
        if cache_id.trim().is_empty() {
            return Err(FreezeSpecError::InvalidInput(
                "分轨缓存标识不能为空".to_string(),
            ));
        }
        if self.caches.contains_key(&cache_id) {
            return Err(FreezeSpecError::CacheAlreadyExists(cache_id));
        }
        let tail = self.compute_tail_extension(track_id, scope, tail_policy)?;
        let required_bytes = tail
            .total_render_frames
            .saturating_mul(format.bytes_per_frame());
        let used_bytes = self.total_cache_bytes();
        let available_bytes = self.cache_budget_bytes.saturating_sub(used_bytes);
        if required_bytes > available_bytes {
            return Err(FreezeSpecError::CacheBudgetExceeded {
                required_bytes,
                available_bytes,
            });
        }
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if !matches!(track.state, FreezeState::Live | FreezeState::Stale) {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.to_string(),
                from: track.state,
                to: FreezeState::Rendering,
            });
        }
        let cutoff = resolve_cutoff(track, scope)?;
        let prev_state = track.state;
        let old_cache_id = track.active_cache_id.take();
        if let Some(old_id) = old_cache_id
            && let Some(old_entry) = self.caches.get(&old_id)
            && old_entry.policy != CacheEvictionPolicy::PinForArchive
        {
            self.caches.remove(&old_id);
        }
        for (slot_idx, slot) in &mut track.slots {
            let in_scope = match cutoff {
                Some(limit) => *slot_idx <= limit,
                None => true,
            };
            if in_scope && slot.kind != PluginKind::Metering && !slot.hibernated {
                slot.saved_digest_before_hibernate = Some(slot.state_digest);
                slot.hibernated = true;
            }
        }
        track.state = FreezeState::Rendering;
        track.scope = Some(scope);
        track.active_cache_id = Some(cache_id.clone());
        track.revision = track.revision.saturating_add(1);
        let entry = StemCacheEntry {
            cache_id: cache_id.clone(),
            track_id: track_id.to_string(),
            format,
            sample_rate: track.sample_rate,
            cutoff_slot: cutoff,
            start_frame: track.start_frame,
            content_frames: tail.base_content_frames,
            tail_frames: tail.tail_frames,
            total_frames: tail.total_render_frames,
            size_bytes: required_bytes,
            audio_digest: 0,
            policy: cache_policy,
            revision: track.revision,
            dependency_snapshot: track.dependencies.clone(),
        };
        self.caches.insert(cache_id, entry.clone());
        self.record_journal(
            track_id,
            prev_state,
            FreezeState::Rendering,
            "开始离线预渲染分轨缓存并休眠冻结区插件",
        );
        Ok(entry)
    }

    pub fn commit_freeze(
        &mut self,
        track_id: &str,
        audio_digest: u64,
    ) -> Result<(), FreezeSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if track.state != FreezeState::Rendering {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.to_string(),
                from: track.state,
                to: FreezeState::Frozen,
            });
        }
        let cache_id = track
            .active_cache_id
            .clone()
            .ok_or_else(|| FreezeSpecError::CacheNotFound(track_id.to_string()))?;
        let cache = self
            .caches
            .get_mut(&cache_id)
            .ok_or(FreezeSpecError::CacheNotFound(cache_id))?;
        cache.audio_digest = audio_digest;
        track.state = FreezeState::Frozen;
        track.stale_reasons.clear();
        let dep_keys: Vec<String> = track.dependencies.keys().cloned().collect();
        for key in dep_keys {
            self.dependency_index
                .entry(key)
                .or_default()
                .insert(track_id.to_string());
        }
        self.record_journal(
            track_id,
            FreezeState::Rendering,
            FreezeState::Frozen,
            "预渲染完成并启用冻结只读护栏",
        );
        Ok(())
    }

    pub fn abort_freeze(&mut self, track_id: &str, reason: &str) -> Result<(), FreezeSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if track.state != FreezeState::Rendering {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.to_string(),
                from: track.state,
                to: FreezeState::Live,
            });
        }
        for slot in track.slots.values_mut() {
            if slot.hibernated {
                slot.hibernated = false;
                slot.saved_digest_before_hibernate = None;
            }
        }
        if let Some(cache_id) = track.active_cache_id.take() {
            self.caches.remove(&cache_id);
        }
        track.state = FreezeState::Live;
        track.scope = None;
        self.record_journal(
            track_id,
            FreezeState::Rendering,
            FreezeState::Live,
            &format!("中止冻结并回滚至实时态：{}", reason),
        );
        Ok(())
    }

    pub fn evaluate_edit_guard(
        &self,
        track_id: &str,
        action: EditAction,
        target_slot: Option<u32>,
    ) -> Result<EditGuardDecision, FreezeSpecError> {
        let track = self
            .tracks
            .get(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if !matches!(
            track.state,
            FreezeState::Frozen | FreezeState::Rendering | FreezeState::Stale
        ) {
            return Ok(EditGuardDecision {
                allowed: true,
                requires_unfreeze: false,
                reason: "轨道处于实时状态，允许直接编辑".to_string(),
            });
        }
        if track.state == FreezeState::Rendering {
            return Ok(EditGuardDecision {
                allowed: false,
                requires_unfreeze: false,
                reason: "正在离线预渲染分轨缓存，请等待完成或中止后再编辑".to_string(),
            });
        }
        let cutoff = match track.scope {
            Some(FreezeScope::UpToSlot(limit)) => Some(limit),
            Some(FreezeScope::FullTrack) | None => None,
        };
        let decision = match action {
            EditAction::AdjustFaderPanMuteSolo | EditAction::RenameTrack => EditGuardDecision {
                allowed: true,
                requires_unfreeze: false,
                reason: "允许在冻结期间调整混音台电平、声像、静音独奏或轨道名称".to_string(),
            },
            EditAction::EditPostCutoffPlugin | EditAction::EditPostCutoffAutomation => {
                match (cutoff, target_slot) {
                    (Some(limit), Some(slot)) if slot > limit => EditGuardDecision {
                        allowed: true,
                        requires_unfreeze: false,
                        reason: "目标插槽位于冻结截断点之后，允许实时编辑".to_string(),
                    },
                    _ => EditGuardDecision {
                        allowed: false,
                        requires_unfreeze: true,
                        reason: "目标插槽位于冻结区或未指定有效后级插槽，请先解冻".to_string(),
                    },
                }
            }
            EditAction::ModifyClips => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "冻结期间禁止直接修改音频或 MIDI 片段，请先解冻".to_string(),
            },
            EditAction::ModifyMidiNotes => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "冻结期间禁止直接编辑 MIDI 音符，请先解冻".to_string(),
            },
            EditAction::EditPreCutoffPlugin => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "截断点前插件已休眠冻结，请先解冻后再调整参数".to_string(),
            },
            EditAction::EditPreCutoffAutomation => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "截断点前自动化包络已固化至分轨缓存，请先解冻".to_string(),
            },
            EditAction::ReorderSlotsCrossingCutoff => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "禁止跨越冻结截断点拖拽重排插件插槽，请先解冻".to_string(),
            },
            EditAction::ChangeRoutingUpstream => EditGuardDecision {
                allowed: false,
                requires_unfreeze: true,
                reason: "冻结期间禁止改动上游路由或侧链连接，请先解冻".to_string(),
            },
        };
        Ok(decision)
    }

    pub fn apply_edit_checked(
        &mut self,
        track_id: &str,
        action: EditAction,
        target_slot: Option<u32>,
    ) -> Result<(), FreezeSpecError> {
        let decision = self.evaluate_edit_guard(track_id, action, target_slot)?;
        if !decision.allowed {
            return Err(FreezeSpecError::EditBlockedWhileFrozen {
                track_id: track_id.to_string(),
                reason: decision.reason,
            });
        }
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if matches!(
            action,
            EditAction::EditPostCutoffPlugin | EditAction::EditPostCutoffAutomation
        ) && matches!(track.state, FreezeState::Frozen | FreezeState::Stale)
        {
            track.post_cutoff_edit_count = track.post_cutoff_edit_count.saturating_add(1);
        }
        track.revision = track.revision.saturating_add(1);
        Ok(())
    }

    pub fn notify_dependency_changed(
        &mut self,
        kind: DependencyKind,
        source_id: &str,
        new_revision: u64,
        new_digest: u64,
    ) -> Vec<String> {
        let key = format!("{}:{}", kind.label_zh(), source_id);
        let subscribers: Vec<String> = self
            .dependency_index
            .get(&key)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        let mut invalidated = Vec::new();
        for track_id in subscribers {
            let mut transition_to_stale = false;
            if let Some(track) = self.tracks.get_mut(&track_id)
                && let Some(dep) = track.dependencies.get_mut(&key)
                && (dep.revision != new_revision || dep.digest != new_digest)
            {
                dep.revision = new_revision;
                dep.digest = new_digest;
                if matches!(track.state, FreezeState::Frozen | FreezeState::Stale) {
                    let reason = format!(
                        "{}（源：{}，新版本：{}）",
                        kind.label_zh(),
                        source_id,
                        new_revision
                    );
                    track.stale_reasons.insert(reason);
                    if track.state == FreezeState::Frozen {
                        track.state = FreezeState::Stale;
                        transition_to_stale = true;
                    }
                    invalidated.push(track_id.clone());
                }
            }
            if transition_to_stale {
                self.record_journal(
                    &track_id,
                    FreezeState::Frozen,
                    FreezeState::Stale,
                    &format!("上游依赖失效标脏：{}", key),
                );
            }
        }
        invalidated
    }

    pub fn unfreeze_track(&mut self, track_id: &str) -> Result<UnfreezeReport, FreezeSpecError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| FreezeSpecError::TrackNotFound(track_id.to_string()))?;
        if !matches!(track.state, FreezeState::Frozen | FreezeState::Stale) {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.to_string(),
                from: track.state,
                to: FreezeState::Unfreezing,
            });
        }
        let prev_state = track.state;
        let cutoff = match track.scope {
            Some(FreezeScope::UpToSlot(limit)) => Some(limit),
            Some(FreezeScope::FullTrack) | None => None,
        };
        for slot in track.slots.values() {
            if slot.hibernated {
                let expected = slot.saved_digest_before_hibernate.ok_or(
                    FreezeSpecError::PluginSnapshotCorrupted {
                        track_id: track_id.to_string(),
                        slot_index: slot.slot_index,
                    },
                )?;
                if expected != slot.state_digest {
                    return Err(FreezeSpecError::PluginSnapshotCorrupted {
                        track_id: track_id.to_string(),
                        slot_index: slot.slot_index,
                    });
                }
            }
        }
        track.state = FreezeState::Unfreezing;
        let mut restored_plugins = 0_usize;
        let mut preserved_post_cutoff_slots = 0_usize;
        let mut cpu_restored_percent = 0.0_f64;
        for (slot_idx, slot) in &mut track.slots {
            if slot.hibernated {
                slot.hibernated = false;
                slot.saved_digest_before_hibernate = None;
                restored_plugins += 1;
                cpu_restored_percent += slot.cpu_weight_percent;
            } else if let Some(limit) = cutoff
                && *slot_idx > limit
            {
                preserved_post_cutoff_slots += 1;
            }
        }
        let mut released_cache_id = None;
        if let Some(cache_id) = track.active_cache_id.take() {
            if let Some(entry) = self.caches.get(&cache_id)
                && entry.policy != CacheEvictionPolicy::PinForArchive
            {
                self.caches.remove(&cache_id);
                released_cache_id = Some(cache_id);
            }
        }
        track.state = FreezeState::Live;
        track.scope = None;
        track.stale_reasons.clear();
        track.revision = track.revision.saturating_add(1);
        self.record_journal(
            track_id,
            prev_state,
            FreezeState::Live,
            "一键无损解冻并唤醒休眠插件",
        );
        Ok(UnfreezeReport {
            track_id: track_id.to_string(),
            restored_plugins,
            released_cache_id,
            preserved_post_cutoff_slots,
            cpu_restored_percent,
        })
    }

    pub fn refreeze_stale_tracks(
        &mut self,
        format: StemFormat,
        tail_policy: &TailPolicy,
        cache_policy: CacheEvictionPolicy,
    ) -> Result<Vec<String>, FreezeSpecError> {
        let stale_ids: Vec<(String, FreezeScope, u64)> = self
            .tracks
            .values()
            .filter(|t| t.state == FreezeState::Stale)
            .map(|t| {
                (
                    t.track_id.clone(),
                    t.scope.unwrap_or(FreezeScope::FullTrack),
                    t.revision,
                )
            })
            .collect();
        let mut refrozen = Vec::new();
        for (track_id, scope, rev) in stale_ids {
            let new_cache_id = format!("stem_{}_r{}", track_id, rev.saturating_add(1));
            self.begin_freeze(
                &track_id,
                scope,
                format,
                new_cache_id,
                tail_policy,
                cache_policy,
            )?;
            self.commit_freeze(&track_id, rev.wrapping_mul(2_654_435_761))?;
            refrozen.push(track_id);
        }
        Ok(refrozen)
    }

    pub fn evict_unreferenced_caches(&mut self) -> usize {
        let active_ids: BTreeSet<String> = self
            .tracks
            .values()
            .filter_map(|t| t.active_cache_id.clone())
            .collect();
        let removable: Vec<String> = self
            .caches
            .values()
            .filter(|c| {
                !active_ids.contains(&c.cache_id) && c.policy != CacheEvictionPolicy::PinForArchive
            })
            .map(|c| c.cache_id.clone())
            .collect();
        let count = removable.len();
        for id in removable {
            self.caches.remove(&id);
        }
        count
    }

    pub fn total_cache_bytes(&self) -> u64 {
        self.caches.values().map(|c| c.size_bytes).sum()
    }

    pub fn total_saved_cpu_percent(&self) -> f64 {
        self.tracks
            .values()
            .flat_map(|t| t.slots.values())
            .filter(|s| s.hibernated)
            .map(|s| s.cpu_weight_percent)
            .sum()
    }

    pub fn track(&self, track_id: &str) -> Option<&TrackFreezeRecord> {
        self.tracks.get(track_id)
    }

    pub fn cache(&self, cache_id: &str) -> Option<&StemCacheEntry> {
        self.caches.get(cache_id)
    }

    pub fn track_state(&self, track_id: &str) -> Option<FreezeState> {
        self.tracks.get(track_id).map(|t| t.state)
    }

    pub fn stale_reasons(&self, track_id: &str) -> BTreeSet<String> {
        self.tracks
            .get(track_id)
            .map(|t| t.stale_reasons.clone())
            .unwrap_or_default()
    }

    pub fn journal(&self) -> &[FreezeJournalEntry] {
        &self.journal
    }

    fn record_journal(
        &mut self,
        track_id: &str,
        from_state: FreezeState,
        to_state: FreezeState,
        reason: &str,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.journal.push(FreezeJournalEntry {
            sequence,
            track_id: track_id.to_string(),
            from_state,
            to_state,
            reason: reason.to_string(),
        });
    }
}

fn resolve_cutoff(
    track: &TrackFreezeRecord,
    scope: FreezeScope,
) -> Result<Option<u32>, FreezeSpecError> {
    if track.slots.is_empty() {
        return Err(FreezeSpecError::NoSlotsToFreeze(track.track_id.clone()));
    }
    match scope {
        FreezeScope::FullTrack => Ok(None),
        FreezeScope::UpToSlot(slot) => {
            if !track.slots.contains_key(&slot) {
                return Err(FreezeSpecError::InvalidCutoffSlot(slot));
            }
            Ok(Some(slot))
        }
    }
}

#[cfg(test)]
mod tests;
