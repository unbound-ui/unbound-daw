use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM_CENTI: u32 = 2_000;
const MAX_BPM_CENTI: u32 = 40_000;
const MAX_PITCH_CLASS: u8 = 11;
const MIN_SEMITONE_LIMIT: i8 = 0;
const MAX_SEMITONE_LIMIT: i8 = 12;
const MIN_AUDITION_GAIN_MB: i32 = -6_000;
const MAX_AUDITION_GAIN_MB: i32 = 600;
const MIN_QUEUE_CAPACITY: usize = 1;
const MAX_QUEUE_CAPACITY: usize = 512;
const MIN_STRETCH_MILLI_FLOOR: u32 = 250;
const MAX_STRETCH_MILLI_CEIL: u32 = 4_000;
const MAX_CROSSFADE_MS: u32 = 5_000;
const DEFAULT_MIN_STRETCH_MILLI: u32 = 500;
const DEFAULT_MAX_STRETCH_MILLI: u32 = 2_000;
const DEFAULT_MAX_SEMITONE_SHIFT: i8 = 6;
const DEFAULT_MAX_QUEUE_LEN: usize = 64;
const DEFAULT_CROSSFADE_MS: u32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicalKey {
    root_pitch_class: u8,
    mode: KeyMode,
}

impl MusicalKey {
    pub fn new(root_pitch_class: u8, mode: KeyMode) -> Result<Self, AuditionError> {
        if root_pitch_class > MAX_PITCH_CLASS {
            return Err(AuditionError::InvalidPitchClass {
                value: root_pitch_class,
            });
        }
        Ok(Self {
            root_pitch_class,
            mode,
        })
    }

    pub fn root_pitch_class(self) -> u8 {
        self.root_pitch_class
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn relative_major_root(self) -> u8 {
        match self.mode {
            KeyMode::Major => self.root_pitch_class,
            KeyMode::Minor => (self.root_pitch_class + 3) % 12,
        }
    }

    pub fn transpose(self, semitones: i8) -> Result<Self, AuditionError> {
        if !(-12..=12).contains(&semitones) {
            return Err(AuditionError::InvalidSemitoneShift { value: semitones });
        }
        let shifted = (i16::from(self.root_pitch_class) + i16::from(semitones)).rem_euclid(12);
        let root_pitch_class =
            u8::try_from(shifted).map_err(|_| AuditionError::InvalidPitchClass {
                value: self.root_pitch_class,
            })?;
        Ok(Self {
            root_pitch_class,
            mode: self.mode,
        })
    }

    pub fn shortest_semitone_shift_to(self, target: Self) -> i8 {
        let diff =
            (i16::from(target.root_pitch_class) - i16::from(self.root_pitch_class)).rem_euclid(12);
        let signed = if diff > 6 { diff - 12 } else { diff };
        signed as i8
    }

    pub fn harmonic_shift_to(self, target: Self) -> i8 {
        let diff = (i16::from(target.relative_major_root())
            - i16::from(self.relative_major_root()))
        .rem_euclid(12);
        let signed = if diff > 6 { diff - 12 } else { diff };
        signed as i8
    }

    pub fn label_zh(self) -> String {
        let note_name = match self.root_pitch_class {
            0 => "C",
            1 => "C#",
            2 => "D",
            3 => "D#",
            4 => "E",
            5 => "F",
            6 => "F#",
            7 => "G",
            8 => "G#",
            9 => "A",
            10 => "A#",
            _ => "B",
        };
        format!("{}{}", note_name, self.mode.display_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoSyncMode {
    Original,
    MatchProject,
    HalfOrDoubleSmart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMatchMode {
    Original,
    ForceExactKey,
    RelativeCompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantize {
    Immediate,
    Beat,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoMultiplier {
    None,
    Half,
    Normal,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionItemState {
    Queued,
    Scheduled,
    Playing,
    Completed,
    Skipped,
    Cancelled,
}

impl AuditionItemState {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Queued => "排队中",
            Self::Scheduled => "已排程",
            Self::Playing => "试听中",
            Self::Completed => "已完成",
            Self::Skipped => "已跳过",
            Self::Cancelled => "已取消",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Skipped | Self::Cancelled)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::Queued => matches!(
                next,
                Self::Scheduled | Self::Playing | Self::Skipped | Self::Cancelled
            ),
            Self::Scheduled => matches!(next, Self::Playing | Self::Skipped | Self::Cancelled),
            Self::Playing => matches!(next, Self::Completed | Self::Skipped | Self::Cancelled),
            Self::Completed | Self::Skipped | Self::Cancelled => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditionError {
    EmptyId {
        field: &'static str,
    },
    InvalidBpm {
        field: &'static str,
        value_centi: u32,
    },
    InvalidPitchClass {
        value: u8,
    },
    InvalidSemitoneShift {
        value: i8,
    },
    InvalidGainMb {
        value: i32,
    },
    InvalidQueueLimit {
        value: usize,
    },
    InvalidCrossfadeMs {
        value: u32,
    },
    InvalidBeatQuantum {
        beats_per_bar: u8,
        ticks_per_beat: u32,
    },
    InvalidDurationMs {
        value: u64,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidStretchBounds {
        min_milli: u32,
        max_milli: u32,
    },
    StretchRatioOutOfBounds {
        ratio_milli: u32,
        min_milli: u32,
        max_milli: u32,
    },
    QueueFull {
        capacity: usize,
    },
    DuplicateEntry {
        id: String,
    },
    EntryNotFound {
        id: String,
    },
    InvalidStateTransition {
        from: AuditionItemState,
        to: AuditionItemState,
    },
}

impl fmt::Display for AuditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "字段「{}」不能为空", field),
            Self::InvalidBpm { field, value_centi } => write!(
                f,
                "字段「{}」的速度值 {}（百分之一拍每分）超出允许范围 {}..={}",
                field, value_centi, MIN_BPM_CENTI, MAX_BPM_CENTI
            ),
            Self::InvalidPitchClass { value } => {
                write!(f, "音级编号 {} 超出允许范围 0..={}", value, MAX_PITCH_CLASS)
            }
            Self::InvalidSemitoneShift { value } => {
                write!(f, "移调半音数 {} 超出允许范围 -12..=12", value)
            }
            Self::InvalidGainMb { value } => write!(
                f,
                "试听增益 {} 毫分贝超出允许范围 {}..={}",
                value, MIN_AUDITION_GAIN_MB, MAX_AUDITION_GAIN_MB
            ),
            Self::InvalidQueueLimit { value } => write!(
                f,
                "试听队列容量 {} 超出允许范围 {}..={}",
                value, MIN_QUEUE_CAPACITY, MAX_QUEUE_CAPACITY
            ),
            Self::InvalidCrossfadeMs { value } => {
                write!(
                    f,
                    "交叉淡化时长 {} 毫秒超出允许范围 0..={}",
                    value, MAX_CROSSFADE_MS
                )
            }
            Self::InvalidBeatQuantum {
                beats_per_bar,
                ticks_per_beat,
            } => write!(
                f,
                "节拍网格无效：每小节 {} 拍、每拍 {} 刻度",
                beats_per_bar, ticks_per_beat
            ),
            Self::InvalidDurationMs { value } => {
                write!(f, "素材时长 {} 毫秒无效，必须大于 0", value)
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率 {} 赫兹无效，必须大于 0", value)
            }
            Self::InvalidStretchBounds {
                min_milli,
                max_milli,
            } => write!(
                f,
                "时间拉伸范围无效：最小值 {} ‰、最大值 {} ‰（允许 {}..={}）",
                min_milli, max_milli, MIN_STRETCH_MILLI_FLOOR, MAX_STRETCH_MILLI_CEIL
            ),
            Self::StretchRatioOutOfBounds {
                ratio_milli,
                min_milli,
                max_milli,
            } => write!(
                f,
                "计算得到的时间拉伸比例 {} ‰ 超出策略允许范围 {}..={}",
                ratio_milli, min_milli, max_milli
            ),
            Self::QueueFull { capacity } => {
                write!(f, "试听队列已满，当前上限为 {} 条", capacity)
            }
            Self::DuplicateEntry { id } => write!(f, "试听队列中已存在素材「{}」", id),
            Self::EntryNotFound { id } => write!(f, "试听队列中未找到素材「{}」", id),
            Self::InvalidStateTransition { from, to } => write!(
                f,
                "非法试听状态转换：无法从「{}」切换为「{}」",
                from.display_zh(),
                to.display_zh()
            ),
        }
    }
}

impl Error for AuditionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetMetadata {
    pub asset_id: String,
    pub title: String,
    pub category: String,
    pub source_bpm_centi: Option<u32>,
    pub source_key: Option<MusicalKey>,
    pub duration_ms: u64,
    pub loopable: bool,
    pub sample_rate_hz: u32,
}

impl AssetMetadata {
    pub fn validate(&self) -> Result<(), AuditionError> {
        if self.asset_id.trim().is_empty() {
            return Err(AuditionError::EmptyId {
                field: "素材标识"
            });
        }
        if self.title.trim().is_empty() {
            return Err(AuditionError::EmptyId {
                field: "素材标题"
            });
        }
        if let Some(bpm_centi) = self.source_bpm_centi {
            validate_bpm("素材速度", bpm_centi)?;
        }
        if self.duration_ms == 0 {
            return Err(AuditionError::InvalidDurationMs {
                value: self.duration_ms,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(AuditionError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectTransportContext {
    pub project_bpm_centi: u32,
    pub project_key: MusicalKey,
    pub beats_per_bar: u8,
    pub ticks_per_beat: u32,
    pub playhead_tick: u64,
    pub playing: bool,
}

impl ProjectTransportContext {
    pub fn validate(&self) -> Result<(), AuditionError> {
        validate_bpm("工程速度", self.project_bpm_centi)?;
        if self.beats_per_bar == 0 || self.ticks_per_beat == 0 {
            return Err(AuditionError::InvalidBeatQuantum {
                beats_per_bar: self.beats_per_bar,
                ticks_per_beat: self.ticks_per_beat,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(&self) -> u64 {
        u64::from(self.beats_per_bar).saturating_mul(u64::from(self.ticks_per_beat))
    }

    pub fn compute_launch_tick(&self, quantize: LaunchQuantize) -> u64 {
        if !self.playing || matches!(quantize, LaunchQuantize::Immediate) {
            return self.playhead_tick;
        }
        let quantum = match quantize {
            LaunchQuantize::Immediate => return self.playhead_tick,
            LaunchQuantize::Beat => u64::from(self.ticks_per_beat),
            LaunchQuantize::Bar => self.ticks_per_bar(),
        };
        if quantum == 0 {
            return self.playhead_tick;
        }
        let rem = self.playhead_tick % quantum;
        if rem == 0 {
            self.playhead_tick
        } else {
            self.playhead_tick.saturating_add(quantum - rem)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditionPolicy {
    pub tempo_mode: TempoSyncMode,
    pub key_mode: KeyMatchMode,
    pub launch_quantize: LaunchQuantize,
    pub auto_advance: bool,
    pub crossfade_ms: u32,
    pub audition_gain_mb: i32,
    pub min_stretch_milli: u32,
    pub max_stretch_milli: u32,
    pub max_semitone_shift: i8,
    pub max_queue_len: usize,
    pub allow_harmonic_fallback: bool,
}

impl Default for AuditionPolicy {
    fn default() -> Self {
        Self {
            tempo_mode: TempoSyncMode::HalfOrDoubleSmart,
            key_mode: KeyMatchMode::RelativeCompatible,
            launch_quantize: LaunchQuantize::Beat,
            auto_advance: true,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            audition_gain_mb: 0,
            min_stretch_milli: DEFAULT_MIN_STRETCH_MILLI,
            max_stretch_milli: DEFAULT_MAX_STRETCH_MILLI,
            max_semitone_shift: DEFAULT_MAX_SEMITONE_SHIFT,
            max_queue_len: DEFAULT_MAX_QUEUE_LEN,
            allow_harmonic_fallback: true,
        }
    }
}

impl AuditionPolicy {
    pub fn validate(&self) -> Result<(), AuditionError> {
        if self.crossfade_ms > MAX_CROSSFADE_MS {
            return Err(AuditionError::InvalidCrossfadeMs {
                value: self.crossfade_ms,
            });
        }
        if !(MIN_AUDITION_GAIN_MB..=MAX_AUDITION_GAIN_MB).contains(&self.audition_gain_mb) {
            return Err(AuditionError::InvalidGainMb {
                value: self.audition_gain_mb,
            });
        }
        if self.min_stretch_milli < MIN_STRETCH_MILLI_FLOOR
            || self.max_stretch_milli > MAX_STRETCH_MILLI_CEIL
            || self.min_stretch_milli > self.max_stretch_milli
        {
            return Err(AuditionError::InvalidStretchBounds {
                min_milli: self.min_stretch_milli,
                max_milli: self.max_stretch_milli,
            });
        }
        if !(MIN_SEMITONE_LIMIT..=MAX_SEMITONE_LIMIT).contains(&self.max_semitone_shift) {
            return Err(AuditionError::InvalidSemitoneShift {
                value: self.max_semitone_shift,
            });
        }
        if !(MIN_QUEUE_CAPACITY..=MAX_QUEUE_CAPACITY).contains(&self.max_queue_len) {
            return Err(AuditionError::InvalidQueueLimit {
                value: self.max_queue_len,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAuditionPlan {
    pub asset_id: String,
    pub effective_bpm_centi: u32,
    pub stretch_ratio_milli: u32,
    pub tempo_multiplier: TempoMultiplier,
    pub semitone_shift: i8,
    pub target_key: Option<MusicalKey>,
    pub key_matched: bool,
    pub tempo_matched: bool,
    pub launch_tick: u64,
    pub effective_duration_ms: u64,
    pub audition_gain_mb: i32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditionQueueEntry {
    pub sequence: u64,
    pub asset: AssetMetadata,
    pub state: AuditionItemState,
    pub plan: ResolvedAuditionPlan,
    pub requested_at_tick: u64,
    pub started_at_tick: Option<u64>,
    pub ended_at_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditionQueueSummary {
    pub total: usize,
    pub queued: usize,
    pub scheduled: usize,
    pub playing: usize,
    pub completed: usize,
    pub skipped: usize,
    pub cancelled: usize,
    pub tempo_matched_count: usize,
    pub key_matched_count: usize,
    pub pinned_count: usize,
    pub active_asset_id: Option<String>,
    pub next_asset_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuditionQueue {
    policy: AuditionPolicy,
    context: ProjectTransportContext,
    entries: BTreeMap<String, AuditionQueueEntry>,
    order: BTreeMap<u64, String>,
    pinned: BTreeSet<String>,
    next_sequence: u64,
    active_asset_id: Option<String>,
}

impl AuditionQueue {
    pub fn new(
        policy: AuditionPolicy,
        context: ProjectTransportContext,
    ) -> Result<Self, AuditionError> {
        policy.validate()?;
        context.validate()?;
        Ok(Self {
            policy,
            context,
            entries: BTreeMap::new(),
            order: BTreeMap::new(),
            pinned: BTreeSet::new(),
            next_sequence: 1,
            active_asset_id: None,
        })
    }

    pub fn policy(&self) -> AuditionPolicy {
        self.policy
    }

    pub fn context(&self) -> ProjectTransportContext {
        self.context
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn active_asset_id(&self) -> Option<&str> {
        self.active_asset_id.as_deref()
    }

    pub fn is_pinned(&self, asset_id: &str) -> bool {
        self.pinned.contains(asset_id)
    }

    pub fn toggle_pin(&mut self, asset_id: &str) -> Result<bool, AuditionError> {
        if !self.entries.contains_key(asset_id) {
            return Err(AuditionError::EntryNotFound {
                id: asset_id.to_owned(),
            });
        }
        if self.pinned.remove(asset_id) {
            Ok(false)
        } else {
            self.pinned.insert(asset_id.to_owned());
            Ok(true)
        }
    }

    pub fn resolve_plan(
        &self,
        asset: &AssetMetadata,
    ) -> Result<ResolvedAuditionPlan, AuditionError> {
        asset.validate()?;
        let mut warnings = Vec::new();
        let (effective_bpm_centi, stretch_ratio_milli, tempo_multiplier, tempo_matched) =
            resolve_tempo(
                asset.source_bpm_centi,
                self.context.project_bpm_centi,
                self.policy,
                &mut warnings,
            )?;

        let (semitone_shift, target_key, key_matched) = resolve_key(
            asset.source_key,
            self.context.project_key,
            self.policy,
            &mut warnings,
        )?;

        let effective_duration_ms = scale_duration_ms(asset.duration_ms, stretch_ratio_milli);
        let launch_tick = self
            .context
            .compute_launch_tick(self.policy.launch_quantize);

        Ok(ResolvedAuditionPlan {
            asset_id: asset.asset_id.clone(),
            effective_bpm_centi,
            stretch_ratio_milli,
            tempo_multiplier,
            semitone_shift,
            target_key,
            key_matched,
            tempo_matched,
            launch_tick,
            effective_duration_ms,
            audition_gain_mb: self.policy.audition_gain_mb,
            warnings,
        })
    }

    pub fn enqueue(&mut self, asset: AssetMetadata) -> Result<ResolvedAuditionPlan, AuditionError> {
        asset.validate()?;
        if self.entries.contains_key(&asset.asset_id) {
            return Err(AuditionError::DuplicateEntry { id: asset.asset_id });
        }
        if self.entries.len() >= self.policy.max_queue_len {
            return Err(AuditionError::QueueFull {
                capacity: self.policy.max_queue_len,
            });
        }
        let plan = self.resolve_plan(&asset)?;
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let asset_id = asset.asset_id.clone();
        let entry = AuditionQueueEntry {
            sequence: seq,
            asset,
            state: AuditionItemState::Queued,
            plan: plan.clone(),
            requested_at_tick: self.context.playhead_tick,
            started_at_tick: None,
            ended_at_tick: None,
        };
        self.order.insert(seq, asset_id.clone());
        self.entries.insert(asset_id, entry);
        Ok(plan)
    }

    pub fn enqueue_batch(
        &mut self,
        assets: Vec<AssetMetadata>,
    ) -> Result<Vec<ResolvedAuditionPlan>, AuditionError> {
        if self.entries.len().saturating_add(assets.len()) > self.policy.max_queue_len {
            return Err(AuditionError::QueueFull {
                capacity: self.policy.max_queue_len,
            });
        }
        let mut seen = BTreeSet::new();
        let mut planned = Vec::with_capacity(assets.len());
        for asset in &assets {
            asset.validate()?;
            if self.entries.contains_key(&asset.asset_id) || !seen.insert(asset.asset_id.clone()) {
                return Err(AuditionError::DuplicateEntry {
                    id: asset.asset_id.clone(),
                });
            }
            planned.push(self.resolve_plan(asset)?);
        }
        for (asset, plan) in assets.into_iter().zip(planned.iter()) {
            let seq = self.next_sequence;
            self.next_sequence = self.next_sequence.saturating_add(1);
            let asset_id = asset.asset_id.clone();
            let entry = AuditionQueueEntry {
                sequence: seq,
                asset,
                state: AuditionItemState::Queued,
                plan: plan.clone(),
                requested_at_tick: self.context.playhead_tick,
                started_at_tick: None,
                ended_at_tick: None,
            };
            self.order.insert(seq, asset_id.clone());
            self.entries.insert(asset_id, entry);
        }
        Ok(planned)
    }

    pub fn remove(&mut self, asset_id: &str) -> Result<AuditionQueueEntry, AuditionError> {
        let entry = self
            .entries
            .remove(asset_id)
            .ok_or_else(|| AuditionError::EntryNotFound {
                id: asset_id.to_owned(),
            })?;
        self.order.remove(&entry.sequence);
        self.pinned.remove(asset_id);
        if self.active_asset_id.as_deref() == Some(asset_id) {
            self.active_asset_id = None;
        }
        Ok(entry)
    }

    pub fn update_context(
        &mut self,
        context: ProjectTransportContext,
    ) -> Result<usize, AuditionError> {
        context.validate()?;
        let old_context = self.context;
        self.context = context;
        match self.recompute_pending_plans() {
            Ok(updated) => Ok(updated),
            Err(err) => {
                self.context = old_context;
                Err(err)
            }
        }
    }

    pub fn update_policy(&mut self, policy: AuditionPolicy) -> Result<usize, AuditionError> {
        policy.validate()?;
        let old_policy = self.policy;
        self.policy = policy;
        match self.recompute_pending_plans() {
            Ok(updated) => Ok(updated),
            Err(err) => {
                self.policy = old_policy;
                Err(err)
            }
        }
    }

    pub fn schedule_next(&mut self) -> Result<Option<ResolvedAuditionPlan>, AuditionError> {
        let Some(next_id) = self.pick_next_queued_id() else {
            return Ok(None);
        };
        let entry = self
            .entries
            .get_mut(&next_id)
            .ok_or_else(|| AuditionError::EntryNotFound {
                id: next_id.clone(),
            })?;
        transition_state(entry.state, AuditionItemState::Scheduled)?;
        entry.state = AuditionItemState::Scheduled;
        Ok(Some(entry.plan.clone()))
    }

    pub fn start_playing(
        &mut self,
        asset_id: &str,
        now_tick: u64,
    ) -> Result<ResolvedAuditionPlan, AuditionError> {
        let target_state = self
            .entries
            .get(asset_id)
            .ok_or_else(|| AuditionError::EntryNotFound {
                id: asset_id.to_owned(),
            })?
            .state;
        transition_state(target_state, AuditionItemState::Playing)?;

        if let Some(prev_id) = self.active_asset_id.take()
            && prev_id != asset_id
            && let Some(prev_entry) = self.entries.get_mut(&prev_id)
            && prev_entry.state == AuditionItemState::Playing
        {
            prev_entry.state = AuditionItemState::Completed;
            prev_entry.ended_at_tick = Some(now_tick);
        }

        let entry = self
            .entries
            .get_mut(asset_id)
            .ok_or_else(|| AuditionError::EntryNotFound {
                id: asset_id.to_owned(),
            })?;
        entry.state = AuditionItemState::Playing;
        entry.started_at_tick = Some(now_tick);
        let plan = entry.plan.clone();
        self.active_asset_id = Some(asset_id.to_owned());
        Ok(plan)
    }

    pub fn complete_current(&mut self, now_tick: u64) -> Result<Option<String>, AuditionError> {
        let Some(active_id) = self.active_asset_id.take() else {
            return Ok(None);
        };
        let entry = self
            .entries
            .get_mut(&active_id)
            .ok_or_else(|| AuditionError::EntryNotFound { id: active_id })?;
        transition_state(entry.state, AuditionItemState::Completed)?;
        entry.state = AuditionItemState::Completed;
        entry.ended_at_tick = Some(now_tick);

        if self.policy.auto_advance {
            let next_id = self.pick_next_scheduled_or_queued_id();
            if let Some(ref id) = next_id
                && let Some(next_entry) = self.entries.get_mut(id)
                && next_entry.state == AuditionItemState::Queued
            {
                next_entry.state = AuditionItemState::Scheduled;
            }
            return Ok(next_id);
        }
        Ok(None)
    }

    pub fn skip_entry(&mut self, asset_id: &str, now_tick: u64) -> Result<(), AuditionError> {
        self.finish_entry(asset_id, AuditionItemState::Skipped, now_tick)
    }

    pub fn cancel_entry(&mut self, asset_id: &str, now_tick: u64) -> Result<(), AuditionError> {
        self.finish_entry(asset_id, AuditionItemState::Cancelled, now_tick)
    }

    pub fn clear_finished(&mut self) -> usize {
        let to_remove: Vec<(u64, String)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.state.is_terminal())
            .map(|(id, entry)| (entry.sequence, id.clone()))
            .collect();
        let removed_count = to_remove.len();
        for (seq, id) in to_remove {
            self.order.remove(&seq);
            self.pinned.remove(&id);
            self.entries.remove(&id);
        }
        removed_count
    }

    pub fn get(&self, asset_id: &str) -> Option<&AuditionQueueEntry> {
        self.entries.get(asset_id)
    }

    pub fn ordered_entries(&self) -> Vec<&AuditionQueueEntry> {
        self.order
            .values()
            .filter_map(|id| self.entries.get(id))
            .collect()
    }

    pub fn summary(&self) -> AuditionQueueSummary {
        let mut queued = 0usize;
        let mut scheduled = 0usize;
        let mut playing = 0usize;
        let mut completed = 0usize;
        let mut skipped = 0usize;
        let mut cancelled = 0usize;
        let mut tempo_matched_count = 0usize;
        let mut key_matched_count = 0usize;

        for entry in self.entries.values() {
            match entry.state {
                AuditionItemState::Queued => queued += 1,
                AuditionItemState::Scheduled => scheduled += 1,
                AuditionItemState::Playing => playing += 1,
                AuditionItemState::Completed => completed += 1,
                AuditionItemState::Skipped => skipped += 1,
                AuditionItemState::Cancelled => cancelled += 1,
            }
            if entry.plan.tempo_matched {
                tempo_matched_count += 1;
            }
            if entry.plan.key_matched {
                key_matched_count += 1;
            }
        }

        AuditionQueueSummary {
            total: self.entries.len(),
            queued,
            scheduled,
            playing,
            completed,
            skipped,
            cancelled,
            tempo_matched_count,
            key_matched_count,
            pinned_count: self.pinned.len(),
            active_asset_id: self.active_asset_id.clone(),
            next_asset_id: self.pick_next_scheduled_or_queued_id(),
        }
    }

    fn finish_entry(
        &mut self,
        asset_id: &str,
        target: AuditionItemState,
        now_tick: u64,
    ) -> Result<(), AuditionError> {
        let entry = self
            .entries
            .get_mut(asset_id)
            .ok_or_else(|| AuditionError::EntryNotFound {
                id: asset_id.to_owned(),
            })?;
        transition_state(entry.state, target)?;
        entry.state = target;
        entry.ended_at_tick = Some(now_tick);
        if self.active_asset_id.as_deref() == Some(asset_id) {
            self.active_asset_id = None;
        }
        Ok(())
    }

    fn recompute_pending_plans(&mut self) -> Result<usize, AuditionError> {
        let mut new_plans = BTreeMap::new();
        for (id, entry) in &self.entries {
            if matches!(
                entry.state,
                AuditionItemState::Queued | AuditionItemState::Scheduled
            ) {
                let plan = self.resolve_plan(&entry.asset)?;
                new_plans.insert(id.clone(), plan);
            }
        }
        let updated = new_plans.len();
        for (id, plan) in new_plans {
            if let Some(entry) = self.entries.get_mut(&id) {
                entry.plan = plan;
            }
        }
        Ok(updated)
    }

    fn pick_next_queued_id(&self) -> Option<String> {
        for id in self.order.values() {
            if self.pinned.contains(id)
                && let Some(entry) = self.entries.get(id)
                && entry.state == AuditionItemState::Queued
            {
                return Some(id.clone());
            }
        }
        for id in self.order.values() {
            if let Some(entry) = self.entries.get(id)
                && entry.state == AuditionItemState::Queued
            {
                return Some(id.clone());
            }
        }
        None
    }

    fn pick_next_scheduled_or_queued_id(&self) -> Option<String> {
        for id in self.order.values() {
            if self.pinned.contains(id)
                && let Some(entry) = self.entries.get(id)
                && entry.state == AuditionItemState::Scheduled
            {
                return Some(id.clone());
            }
        }
        for id in self.order.values() {
            if let Some(entry) = self.entries.get(id)
                && entry.state == AuditionItemState::Scheduled
            {
                return Some(id.clone());
            }
        }
        self.pick_next_queued_id()
    }
}

fn validate_bpm(field: &'static str, value_centi: u32) -> Result<(), AuditionError> {
    if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&value_centi) {
        return Err(AuditionError::InvalidBpm { field, value_centi });
    }
    Ok(())
}

fn transition_state(from: AuditionItemState, to: AuditionItemState) -> Result<(), AuditionError> {
    if !from.can_transition_to(to) {
        return Err(AuditionError::InvalidStateTransition { from, to });
    }
    Ok(())
}

fn resolve_tempo(
    source_bpm_opt: Option<u32>,
    project_bpm_centi: u32,
    policy: AuditionPolicy,
    warnings: &mut Vec<String>,
) -> Result<(u32, u32, TempoMultiplier, bool), AuditionError> {
    if matches!(policy.tempo_mode, TempoSyncMode::Original) {
        let bpm = match source_bpm_opt {
            Some(v) => v,
            None => project_bpm_centi,
        };
        return Ok((bpm, 1_000, TempoMultiplier::None, false));
    }

    let Some(source_bpm_centi) = source_bpm_opt else {
        warnings.push("素材缺少速度元数据，按原速试听".to_owned());
        return Ok((project_bpm_centi, 1_000, TempoMultiplier::None, false));
    };

    let (adjusted_source, multiplier) = match policy.tempo_mode {
        TempoSyncMode::Original => (source_bpm_centi, TempoMultiplier::None),
        TempoSyncMode::MatchProject => (source_bpm_centi, TempoMultiplier::Normal),
        TempoSyncMode::HalfOrDoubleSmart => {
            pick_smart_multiplier(source_bpm_centi, project_bpm_centi)
        }
    };

    let ratio_milli = compute_stretch_ratio_milli(project_bpm_centi, adjusted_source);
    if !(policy.min_stretch_milli..=policy.max_stretch_milli).contains(&ratio_milli) {
        return Err(AuditionError::StretchRatioOutOfBounds {
            ratio_milli,
            min_milli: policy.min_stretch_milli,
            max_milli: policy.max_stretch_milli,
        });
    }

    Ok((project_bpm_centi, ratio_milli, multiplier, true))
}

fn pick_smart_multiplier(source_bpm_centi: u32, project_bpm_centi: u32) -> (u32, TempoMultiplier) {
    let candidates = [
        (source_bpm_centi / 2, TempoMultiplier::Half),
        (source_bpm_centi, TempoMultiplier::Normal),
        (source_bpm_centi.saturating_mul(2), TempoMultiplier::Double),
    ];

    let mut best = (source_bpm_centi, TempoMultiplier::Normal);
    let mut best_distance = u32::MAX;

    for (candidate_bpm, multiplier) in candidates {
        if candidate_bpm == 0 {
            continue;
        }
        let ratio_milli = compute_stretch_ratio_milli(project_bpm_centi, candidate_bpm);
        let distance = ratio_milli.abs_diff(1_000);
        if distance < best_distance {
            best_distance = distance;
            best = (candidate_bpm, multiplier);
        }
    }

    best
}

fn compute_stretch_ratio_milli(target_bpm_centi: u32, source_bpm_centi: u32) -> u32 {
    if source_bpm_centi == 0 {
        return 1_000;
    }
    let numerator = u128::from(target_bpm_centi).saturating_mul(1_000);
    let denominator = u128::from(source_bpm_centi);
    let rounded = (numerator + denominator / 2) / denominator;
    match u32::try_from(rounded) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

fn resolve_key(
    source_key_opt: Option<MusicalKey>,
    project_key: MusicalKey,
    policy: AuditionPolicy,
    warnings: &mut Vec<String>,
) -> Result<(i8, Option<MusicalKey>, bool), AuditionError> {
    if matches!(policy.key_mode, KeyMatchMode::Original) {
        return Ok((0, source_key_opt, false));
    }

    let Some(source_key) = source_key_opt else {
        warnings.push("素材缺少调性元数据，按原调试听".to_owned());
        return Ok((0, None, false));
    };

    let raw_shift = match policy.key_mode {
        KeyMatchMode::Original => 0,
        KeyMatchMode::ForceExactKey => source_key.shortest_semitone_shift_to(project_key),
        KeyMatchMode::RelativeCompatible => source_key.harmonic_shift_to(project_key),
    };

    if raw_shift.unsigned_abs() <= policy.max_semitone_shift.unsigned_abs() {
        let shifted = source_key.transpose(raw_shift)?;
        return Ok((raw_shift, Some(shifted), true));
    }

    if policy.allow_harmonic_fallback && matches!(policy.key_mode, KeyMatchMode::ForceExactKey) {
        let fallback_shift = source_key.harmonic_shift_to(project_key);
        if fallback_shift.unsigned_abs() <= policy.max_semitone_shift.unsigned_abs() {
            let shifted = source_key.transpose(fallback_shift)?;
            warnings.push(format!(
                "同调移调 {} 半音超出上限，已回退为关系调移调 {} 半音",
                raw_shift, fallback_shift
            ));
            return Ok((fallback_shift, Some(shifted), true));
        }
    }

    warnings.push(format!(
        "移调幅度 {} 半音超出允许上限 ±{} 半音，保持原调试听",
        raw_shift, policy.max_semitone_shift
    ));
    Ok((0, Some(source_key), false))
}

fn scale_duration_ms(source_duration_ms: u64, stretch_ratio_milli: u32) -> u64 {
    if stretch_ratio_milli == 0 {
        return source_duration_ms;
    }
    let numerator = u128::from(source_duration_ms).saturating_mul(1_000);
    let denominator = u128::from(stretch_ratio_milli);
    let scaled = (numerator + denominator / 2) / denominator;
    match u64::try_from(scaled) {
        Ok(v) => v,
        Err(_) => u64::MAX,
    }
}

#[cfg(test)]
mod tests;
