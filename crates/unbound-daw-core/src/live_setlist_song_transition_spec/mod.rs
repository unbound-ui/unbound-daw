use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MAX_PERMILLE: u16 = 1_000;
const MAX_SETLIST_SONGS: usize = 256;
const MAX_CONCURRENT_TAILS_LIMIT: usize = 16;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SongTransitionTrigger {
    Immediate,
    NextBeat,
    NextBar,
    QuantizedBars { bars: u16 },
    EndOfSection,
    EndOfSong,
    ManualArmOnly,
}

impl SongTransitionTrigger {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Immediate => "立即切歌",
            Self::NextBeat => "下一拍对齐",
            Self::NextBar => "下一小节对齐",
            Self::QuantizedBars { .. } => "多小节量化对齐",
            Self::EndOfSection => "段落结束切歌",
            Self::EndOfSong => "曲目结束切歌",
            Self::ManualArmOnly => "仅预备待命",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Immediate => 1,
            Self::NextBeat => 2,
            Self::NextBar => 3,
            Self::QuantizedBars { .. } => 4,
            Self::EndOfSection => 5,
            Self::EndOfSong => 6,
            Self::ManualArmOnly => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailSpilloverMode {
    HardCut,
    FadeOutOnly,
    PreserveFullTail,
    BudgetedSpillover,
}

impl TailSpilloverMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardCut => "硬切截断",
            Self::FadeOutOnly => "仅尾音淡出",
            Self::PreserveFullTail => "完整保留尾音",
            Self::BudgetedSpillover => "预算受限溢出",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::HardCut => 1,
            Self::FadeOutOnly => 2,
            Self::PreserveFullTail => 3,
            Self::BudgetedSpillover => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
}

impl FadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::SCurve => "S形曲线",
            Self::Exponential => "指数衰减",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPower => 2,
            Self::SCurve => 3,
            Self::Exponential => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreloadStatus {
    Cold,
    Loading { progress_permille: u16 },
    WarmReady,
    Active,
    DrainingTail,
    Failed { reason_code: u16 },
}

impl PreloadStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cold => "未预加载",
            Self::Loading { .. } => "正在加载",
            Self::WarmReady => "已预热就绪",
            Self::Active => "当前播放中",
            Self::DrainingTail => "尾音衰减中",
            Self::Failed { .. } => "预加载失败",
        }
    }

    fn is_ready_for_launch(self) -> bool {
        matches!(self, Self::WarmReady | Self::Active | Self::DrainingTail)
    }

    fn consumes_memory(self) -> bool {
        matches!(
            self,
            Self::Loading { .. } | Self::WarmReady | Self::Active | Self::DrainingTail
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureSpec {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SongTransitionError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(SongTransitionError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter_beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SongEntrySpec {
    pub song_id: String,
    pub title: String,
    pub bpm: f64,
    pub time_signature: TimeSignatureSpec,
    pub length_bars: u32,
    pub tail_decay_ms: u32,
    pub preload_memory_kb: u64,
    pub default_trigger: SongTransitionTrigger,
    pub default_tail_mode: TailSpilloverMode,
    pub crossfade_ms: u32,
    pub fade_curve: FadeCurveKind,
    pub tail_voice_count: u32,
}

impl SongEntrySpec {
    pub fn validate(&self) -> Result<(), SongTransitionError> {
        if self.song_id.trim().is_empty() {
            return Err(SongTransitionError::EmptySongId);
        }
        if self.title.trim().is_empty() {
            return Err(SongTransitionError::EmptySongTitle {
                song_id: self.song_id.clone(),
            });
        }
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(SongTransitionError::InvalidBpm {
                song_id: self.song_id.clone(),
                bpm: self.bpm,
            });
        }
        TimeSignatureSpec::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if self.length_bars == 0 {
            return Err(SongTransitionError::InvalidSongLength {
                song_id: self.song_id.clone(),
            });
        }
        if let SongTransitionTrigger::QuantizedBars { bars } = self.default_trigger
            && bars == 0
        {
            return Err(SongTransitionError::InvalidQuantizeBars { bars });
        }
        Ok(())
    }

    pub fn bar_duration_samples(&self, sample_rate_hz: u32) -> Result<u64, SongTransitionError> {
        validate_sample_rate(sample_rate_hz)?;
        let beat_samples = self.beat_duration_samples_f64(sample_rate_hz)?;
        let bar_samples = beat_samples * self.time_signature.quarter_beats_per_bar();
        let rounded = bar_samples.round();
        if !rounded.is_finite() || rounded < 1.0 {
            return Err(SongTransitionError::NumericOverflow {
                context: "小节采样长度",
            });
        }
        Ok(rounded as u64)
    }

    pub fn beat_duration_samples(&self, sample_rate_hz: u32) -> Result<u64, SongTransitionError> {
        validate_sample_rate(sample_rate_hz)?;
        let rounded = self.beat_duration_samples_f64(sample_rate_hz)?.round();
        if !rounded.is_finite() || rounded < 1.0 {
            return Err(SongTransitionError::NumericOverflow {
                context: "拍子采样长度",
            });
        }
        Ok(rounded as u64)
    }

    pub fn total_duration_samples(&self, sample_rate_hz: u32) -> Result<u64, SongTransitionError> {
        let bar_samples = self.bar_duration_samples(sample_rate_hz)?;
        bar_samples.checked_mul(u64::from(self.length_bars)).ok_or(
            SongTransitionError::NumericOverflow {
                context: "曲目总采样长度",
            },
        )
    }

    fn beat_duration_samples_f64(&self, sample_rate_hz: u32) -> Result<f64, SongTransitionError> {
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(SongTransitionError::InvalidBpm {
                song_id: self.song_id.clone(),
                bpm: self.bpm,
            });
        }
        let samples_per_quarter = f64::from(sample_rate_hz) * 60.0 / self.bpm;
        let beat_scale = 4.0 / f64::from(self.time_signature.denominator);
        let beat_samples = samples_per_quarter * beat_scale;
        if !beat_samples.is_finite() || beat_samples < 1.0 {
            return Err(SongTransitionError::NumericOverflow {
                context: "每拍采样数",
            });
        }
        Ok(beat_samples)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpilloverBudgetConfig {
    pub sample_rate_hz: u32,
    pub max_tail_ms: u32,
    pub max_active_tail_voices: u32,
    pub max_preload_memory_kb: u64,
    pub max_crossfade_ms: u32,
    pub max_concurrent_tails: usize,
    pub default_fade_curve: FadeCurveKind,
    pub require_preload_ready: bool,
    pub prevent_retrigger_during_fade: bool,
}

impl SpilloverBudgetConfig {
    pub fn validate(&self) -> Result<(), SongTransitionError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.max_concurrent_tails == 0 || self.max_concurrent_tails > MAX_CONCURRENT_TAILS_LIMIT
        {
            return Err(SongTransitionError::InvalidMaxConcurrentTails {
                value: self.max_concurrent_tails,
            });
        }
        if self.max_preload_memory_kb == 0 {
            return Err(SongTransitionError::InvalidPreloadMemoryBudget {
                value_kb: self.max_preload_memory_kb,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTailSlot {
    pub song_id: String,
    pub started_at_sample: u64,
    pub fade_start_sample: u64,
    pub end_at_sample: u64,
    pub fade_curve: FadeCurveKind,
    pub voice_count: u32,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionPlan {
    pub from_song_id: Option<String>,
    pub to_song_id: String,
    pub requested_at_sample: u64,
    pub trigger_at_sample: u64,
    pub trigger_kind: SongTransitionTrigger,
    pub tail_mode: TailSpilloverMode,
    pub fade_curve: FadeCurveKind,
    pub crossfade_samples: u64,
    pub allowed_tail_samples: u64,
    pub tail_truncated: bool,
    pub reclaimed_slot_ids: Vec<String>,
    pub preload_memory_after_kb: u64,
    pub active_tail_voices_after: u32,
    pub digest_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeGainPair {
    pub outgoing: f64,
    pub incoming: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistTransitionAudit {
    pub song_count: usize,
    pub active_song_id: Option<String>,
    pub armed_song_id: Option<String>,
    pub active_tail_count: usize,
    pub active_tail_voices: u32,
    pub preload_memory_used_kb: u64,
    pub transition_count: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SongTransitionError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidBpm { song_id: String, bpm: f64 },
    InvalidSongLength { song_id: String },
    InvalidQuantizeBars { bars: u16 },
    InvalidMaxConcurrentTails { value: usize },
    InvalidPreloadMemoryBudget { value_kb: u64 },
    InvalidPreloadProgress { progress_permille: u16 },
    InvalidFadeProgress { progress: f64 },
    EmptySongId,
    EmptySongTitle { song_id: String },
    DuplicateSongId { song_id: String },
    SetlistFull { max_songs: usize },
    SongNotFound { song_id: String },
    InvalidReorderIndex { index: usize, len: usize },
    SetlistLocked,
    SongNotPreloaded { song_id: String },
    PreloadMemoryExceeded { used_kb: u64, budget_kb: u64 },
    MissingSectionRemaining,
    ManualArmOnlyTrigger,
    TransitionBlockedDuringFade { active_song_id: String },
    TailVoiceBudgetExceeded { requested: u32, budget: u32 },
    NumericOverflow { context: &'static str },
}

impl SongTransitionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率 {sample_rate_hz} Hz 超出有效范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!("拍号 {numerator}/{denominator} 无效"),
            Self::InvalidBpm { song_id, bpm } => {
                format!("曲目 {song_id} 的速度 {bpm} BPM 超出有效范围 {MIN_BPM}..={MAX_BPM}")
            }
            Self::InvalidSongLength { song_id } => format!("曲目 {song_id} 的小节长度必须大于 0"),
            Self::InvalidQuantizeBars { bars } => format!("量化小节倍数 {bars} 必须大于 0"),
            Self::InvalidMaxConcurrentTails { value } => {
                format!("最大并发尾音槽位数 {value} 超出范围 1..={MAX_CONCURRENT_TAILS_LIMIT}")
            }
            Self::InvalidPreloadMemoryBudget { value_kb } => {
                format!("预加载内存预算 {value_kb} KiB 必须大于 0")
            }
            Self::InvalidPreloadProgress { progress_permille } => {
                format!("预加载进度千分比 {progress_permille} 超出范围 0..={MAX_PERMILLE}")
            }
            Self::InvalidFadeProgress { progress } => {
                format!("淡入淡出进度 {progress} 无效，必须为 0.0..=1.0 内的有限数值")
            }
            Self::EmptySongId => "曲目标识不能为空".to_string(),
            Self::EmptySongTitle { song_id } => format!("曲目 {song_id} 的标题不能为空"),
            Self::DuplicateSongId { song_id } => format!("曲目标识 {song_id} 已存在于曲目表中"),
            Self::SetlistFull { max_songs } => {
                format!("曲目表已达到上限 {max_songs} 首，无法继续添加")
            }
            Self::SongNotFound { song_id } => format!("未找到曲目 {song_id}"),
            Self::InvalidReorderIndex { index, len } => {
                format!("重排目标索引 {index} 越界，当前曲目数为 {len}")
            }
            Self::SetlistLocked => "当前曲目表已开启演出保护锁，禁止修改结构".to_string(),
            Self::SongNotPreloaded { song_id } => {
                format!("目标曲目 {song_id} 尚未预热就绪，禁止执行切歌")
            }
            Self::PreloadMemoryExceeded { used_kb, budget_kb } => {
                format!("预加载内存占用 {used_kb} KiB 超出预算上限 {budget_kb} KiB")
            }
            Self::MissingSectionRemaining => {
                "段落结束切歌模式必须提供当前段落剩余采样数".to_string()
            }
            Self::ManualArmOnlyTrigger => "当前触发策略为仅预备待命，不可自动触发切歌".to_string(),
            Self::TransitionBlockedDuringFade { active_song_id } => {
                format!("曲目 {active_song_id} 正在淡出过渡中，禁止重复触发切歌")
            }
            Self::TailVoiceBudgetExceeded { requested, budget } => {
                format!("尾音复音需求 {requested} 超出预算上限 {budget}")
            }
            Self::NumericOverflow { context } => format!("{context}计算发生数值溢出"),
        }
    }
}

impl fmt::Display for SongTransitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for SongTransitionError {}

pub struct SetlistSongTransitionPlanner {
    budget: SpilloverBudgetConfig,
    songs: Vec<SongEntrySpec>,
    song_positions: BTreeMap<String, usize>,
    preload_states: BTreeMap<String, PreloadStatus>,
    active_tails: Vec<ActiveTailSlot>,
    active_song_id: Option<String>,
    armed_song_id: Option<String>,
    locked: bool,
    transition_count: u64,
    last_transition_end_sample: Option<u64>,
}

impl SetlistSongTransitionPlanner {
    pub fn new(budget: SpilloverBudgetConfig) -> Result<Self, SongTransitionError> {
        budget.validate()?;
        Ok(Self {
            budget,
            songs: Vec::new(),
            song_positions: BTreeMap::new(),
            preload_states: BTreeMap::new(),
            active_tails: Vec::new(),
            active_song_id: None,
            armed_song_id: None,
            locked: false,
            transition_count: 0,
            last_transition_end_sample: None,
        })
    }

    pub fn budget(&self) -> &SpilloverBudgetConfig {
        &self.budget
    }

    pub fn songs(&self) -> &[SongEntrySpec] {
        &self.songs
    }

    pub fn active_song_id(&self) -> Option<&str> {
        self.active_song_id.as_deref()
    }

    pub fn armed_song_id(&self) -> Option<&str> {
        self.armed_song_id.as_deref()
    }

    pub fn active_tails(&self) -> &[ActiveTailSlot] {
        &self.active_tails
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn add_song(&mut self, song: SongEntrySpec) -> Result<(), SongTransitionError> {
        if self.locked {
            return Err(SongTransitionError::SetlistLocked);
        }
        song.validate()?;
        if self.songs.len() >= MAX_SETLIST_SONGS {
            return Err(SongTransitionError::SetlistFull {
                max_songs: MAX_SETLIST_SONGS,
            });
        }
        if self.song_positions.contains_key(&song.song_id) {
            return Err(SongTransitionError::DuplicateSongId {
                song_id: song.song_id,
            });
        }
        let index = self.songs.len();
        let song_id = song.song_id.clone();
        self.songs.push(song);
        self.song_positions.insert(song_id.clone(), index);
        self.preload_states.insert(song_id, PreloadStatus::Cold);
        Ok(())
    }

    pub fn remove_song(&mut self, song_id: &str) -> Result<SongEntrySpec, SongTransitionError> {
        if self.locked {
            return Err(SongTransitionError::SetlistLocked);
        }
        let position = self.song_positions.remove(song_id).ok_or_else(|| {
            SongTransitionError::SongNotFound {
                song_id: song_id.to_string(),
            }
        })?;
        let removed = self.songs.remove(position);
        self.preload_states.remove(song_id);
        self.rebuild_positions();
        if self.active_song_id.as_deref() == Some(song_id) {
            self.active_song_id = None;
        }
        if self.armed_song_id.as_deref() == Some(song_id) {
            self.armed_song_id = None;
        }
        self.active_tails.retain(|slot| slot.song_id != song_id);
        Ok(removed)
    }

    pub fn reorder_song(
        &mut self,
        song_id: &str,
        new_index: usize,
    ) -> Result<(), SongTransitionError> {
        if self.locked {
            return Err(SongTransitionError::SetlistLocked);
        }
        let len = self.songs.len();
        if new_index >= len {
            return Err(SongTransitionError::InvalidReorderIndex {
                index: new_index,
                len,
            });
        }
        let old_index =
            *self
                .song_positions
                .get(song_id)
                .ok_or_else(|| SongTransitionError::SongNotFound {
                    song_id: song_id.to_string(),
                })?;
        if old_index != new_index {
            let entry = self.songs.remove(old_index);
            self.songs.insert(new_index, entry);
            self.rebuild_positions();
        }
        Ok(())
    }

    pub fn preload_status(&self, song_id: &str) -> Option<PreloadStatus> {
        self.preload_states.get(song_id).copied()
    }

    pub fn preload_memory_used_kb(&self) -> u64 {
        let mut total = 0_u64;
        for song in &self.songs {
            if let Some(status) = self.preload_states.get(&song.song_id)
                && status.consumes_memory()
            {
                total = total.saturating_add(song.preload_memory_kb);
            }
        }
        total
    }

    pub fn update_preload_status(
        &mut self,
        song_id: &str,
        status: PreloadStatus,
    ) -> Result<(), SongTransitionError> {
        let position =
            *self
                .song_positions
                .get(song_id)
                .ok_or_else(|| SongTransitionError::SongNotFound {
                    song_id: song_id.to_string(),
                })?;
        if let PreloadStatus::Loading { progress_permille } = status
            && progress_permille > MAX_PERMILLE
        {
            return Err(SongTransitionError::InvalidPreloadProgress { progress_permille });
        }
        let previous = self
            .preload_states
            .get(song_id)
            .copied()
            .unwrap_or(PreloadStatus::Cold);
        if status.consumes_memory() && !previous.consumes_memory() {
            let next_used = self
                .preload_memory_used_kb()
                .checked_add(self.songs[position].preload_memory_kb)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "预加载内存累计",
                })?;
            if next_used > self.budget.max_preload_memory_kb {
                return Err(SongTransitionError::PreloadMemoryExceeded {
                    used_kb: next_used,
                    budget_kb: self.budget.max_preload_memory_kb,
                });
            }
        }
        self.preload_states.insert(song_id.to_string(), status);
        Ok(())
    }

    pub fn set_active_song_initial(&mut self, song_id: &str) -> Result<(), SongTransitionError> {
        let status =
            self.preload_status(song_id)
                .ok_or_else(|| SongTransitionError::SongNotFound {
                    song_id: song_id.to_string(),
                })?;
        if self.budget.require_preload_ready && !status.is_ready_for_launch() {
            return Err(SongTransitionError::SongNotPreloaded {
                song_id: song_id.to_string(),
            });
        }
        if let Some(prev_id) = self.active_song_id.take() {
            self.preload_states
                .insert(prev_id, PreloadStatus::WarmReady);
        }
        self.active_song_id = Some(song_id.to_string());
        self.preload_states
            .insert(song_id.to_string(), PreloadStatus::Active);
        Ok(())
    }

    pub fn arm_song(&mut self, song_id: &str) -> Result<(), SongTransitionError> {
        if !self.song_positions.contains_key(song_id) {
            return Err(SongTransitionError::SongNotFound {
                song_id: song_id.to_string(),
            });
        }
        self.armed_song_id = Some(song_id.to_string());
        Ok(())
    }

    pub fn clear_arm(&mut self) {
        self.armed_song_id = None;
    }

    pub fn plan_transition(
        &self,
        to_song_id: &str,
        now_sample: u64,
        song_elapsed_samples: u64,
        section_remaining_samples: Option<u64>,
        trigger_override: Option<SongTransitionTrigger>,
        tail_override: Option<TailSpilloverMode>,
    ) -> Result<TransitionPlan, SongTransitionError> {
        if self.budget.prevent_retrigger_during_fade
            && let Some(end_sample) = self.last_transition_end_sample
            && now_sample < end_sample
            && let Some(active_id) = &self.active_song_id
        {
            return Err(SongTransitionError::TransitionBlockedDuringFade {
                active_song_id: active_id.clone(),
            });
        }
        let target_song = self.find_song(to_song_id)?;
        let target_status = self
            .preload_states
            .get(to_song_id)
            .copied()
            .unwrap_or(PreloadStatus::Cold);
        if self.budget.require_preload_ready && !target_status.is_ready_for_launch() {
            return Err(SongTransitionError::SongNotPreloaded {
                song_id: to_song_id.to_string(),
            });
        }
        let trigger_kind = trigger_override.unwrap_or(target_song.default_trigger);
        let tail_mode = tail_override.unwrap_or(target_song.default_tail_mode);
        let reference_song = self
            .active_song_id
            .as_deref()
            .and_then(|id| self.song_positions.get(id).copied())
            .map(|idx| &self.songs[idx])
            .unwrap_or(target_song);
        let trigger_at_sample = compute_quantized_trigger_sample(
            now_sample,
            song_elapsed_samples,
            reference_song,
            self.budget.sample_rate_hz,
            trigger_kind,
            section_remaining_samples,
        )?;
        let effective_crossfade_ms = target_song.crossfade_ms.min(self.budget.max_crossfade_ms);
        let crossfade_samples = ms_to_samples(effective_crossfade_ms, self.budget.sample_rate_hz)?;
        let raw_tail_samples =
            ms_to_samples(reference_song.tail_decay_ms, self.budget.sample_rate_hz)?;
        let max_tail_samples = ms_to_samples(self.budget.max_tail_ms, self.budget.sample_rate_hz)?;
        let (allowed_tail_samples, tail_truncated) = match tail_mode {
            TailSpilloverMode::HardCut => (0, raw_tail_samples > 0),
            TailSpilloverMode::FadeOutOnly => {
                let capped = crossfade_samples.min(raw_tail_samples);
                (capped, capped < raw_tail_samples)
            }
            TailSpilloverMode::PreserveFullTail => {
                if raw_tail_samples > max_tail_samples {
                    (max_tail_samples, true)
                } else {
                    (raw_tail_samples, false)
                }
            }
            TailSpilloverMode::BudgetedSpillover => {
                let capped = raw_tail_samples.min(max_tail_samples);
                (capped, capped < raw_tail_samples)
            }
        };
        let outgoing_voices = if self.active_song_id.is_some() && allowed_tail_samples > 0 {
            reference_song.tail_voice_count
        } else {
            0
        };
        if outgoing_voices > self.budget.max_active_tail_voices
            && tail_mode == TailSpilloverMode::PreserveFullTail
        {
            return Err(SongTransitionError::TailVoiceBudgetExceeded {
                requested: outgoing_voices,
                budget: self.budget.max_active_tail_voices,
            });
        }
        let mut live_tails: Vec<&ActiveTailSlot> = self
            .active_tails
            .iter()
            .filter(|slot| slot.end_at_sample > trigger_at_sample)
            .collect();
        live_tails.sort_by_key(|slot| (slot.end_at_sample, slot.started_at_sample));
        let mut reclaimed_set = BTreeSet::new();
        let mut reclaimed_slot_ids = Vec::new();
        let mut voices_sum = live_tails
            .iter()
            .fold(0_u32, |acc, slot| acc.saturating_add(slot.voice_count));
        let incoming_slot_needed = usize::from(outgoing_voices > 0);
        let mut remaining_count = live_tails.len();
        for slot in live_tails {
            let over_count = remaining_count.saturating_add(incoming_slot_needed)
                > self.budget.max_concurrent_tails;
            let over_voices =
                voices_sum.saturating_add(outgoing_voices) > self.budget.max_active_tail_voices;
            if over_count || over_voices {
                if reclaimed_set.insert(slot.song_id.clone()) {
                    reclaimed_slot_ids.push(slot.song_id.clone());
                }
                voices_sum = voices_sum.saturating_sub(slot.voice_count);
                remaining_count = remaining_count.saturating_sub(1);
            }
        }
        let active_tail_voices_after = voices_sum.saturating_add(outgoing_voices);
        let mut preload_memory_after_kb = self.preload_memory_used_kb();
        if !target_status.consumes_memory() {
            preload_memory_after_kb =
                preload_memory_after_kb.saturating_add(target_song.preload_memory_kb);
        }
        let digest = compute_plan_digest(
            self.active_song_id.as_deref(),
            to_song_id,
            requested_digest_seed(now_sample, trigger_at_sample),
            trigger_kind,
            tail_mode,
            target_song.fade_curve,
            crossfade_samples,
            allowed_tail_samples,
            tail_truncated,
            &reclaimed_slot_ids,
            active_tail_voices_after,
        );
        Ok(TransitionPlan {
            from_song_id: self.active_song_id.clone(),
            to_song_id: to_song_id.to_string(),
            requested_at_sample: now_sample,
            trigger_at_sample,
            trigger_kind,
            tail_mode,
            fade_curve: target_song.fade_curve,
            crossfade_samples,
            allowed_tail_samples,
            tail_truncated,
            reclaimed_slot_ids,
            preload_memory_after_kb,
            active_tail_voices_after,
            digest_hex: format!("{digest:016x}"),
        })
    }

    pub fn commit_transition(&mut self, plan: &TransitionPlan) -> Result<(), SongTransitionError> {
        let target_song = self.find_song(&plan.to_song_id)?.clone();
        let target_status = self
            .preload_states
            .get(&plan.to_song_id)
            .copied()
            .unwrap_or(PreloadStatus::Cold);
        if self.budget.require_preload_ready && !target_status.is_ready_for_launch() {
            return Err(SongTransitionError::SongNotPreloaded {
                song_id: plan.to_song_id.clone(),
            });
        }
        self.prune_finished_tails(plan.trigger_at_sample);
        if !plan.reclaimed_slot_ids.is_empty() {
            let reclaimed: BTreeSet<&str> =
                plan.reclaimed_slot_ids.iter().map(String::as_str).collect();
            self.active_tails
                .retain(|slot| !reclaimed.contains(slot.song_id.as_str()));
            for song_id in &plan.reclaimed_slot_ids {
                if self.preload_states.contains_key(song_id) {
                    self.preload_states
                        .insert(song_id.clone(), PreloadStatus::WarmReady);
                }
            }
        }
        if let Some(prev_id) = self.active_song_id.take()
            && prev_id != plan.to_song_id
        {
            if plan.allowed_tail_samples > 0 {
                let prev_voices = self
                    .song_positions
                    .get(&prev_id)
                    .map(|&idx| self.songs[idx].tail_voice_count)
                    .unwrap_or(0);
                let end_at_sample = plan
                    .trigger_at_sample
                    .checked_add(plan.allowed_tail_samples)
                    .ok_or(SongTransitionError::NumericOverflow {
                        context: "尾音结束采样点",
                    })?;
                let fade_len = plan.crossfade_samples.min(plan.allowed_tail_samples);
                let fade_start_sample = end_at_sample.saturating_sub(fade_len);
                self.active_tails.push(ActiveTailSlot {
                    song_id: prev_id.clone(),
                    started_at_sample: plan.trigger_at_sample,
                    fade_start_sample,
                    end_at_sample,
                    fade_curve: plan.fade_curve,
                    voice_count: prev_voices,
                    truncated: plan.tail_truncated,
                });
                self.preload_states
                    .insert(prev_id, PreloadStatus::DrainingTail);
            } else {
                self.preload_states
                    .insert(prev_id, PreloadStatus::WarmReady);
            }
        }
        if !target_status.consumes_memory() {
            let next_used = self
                .preload_memory_used_kb()
                .saturating_add(target_song.preload_memory_kb);
            if next_used > self.budget.max_preload_memory_kb {
                return Err(SongTransitionError::PreloadMemoryExceeded {
                    used_kb: next_used,
                    budget_kb: self.budget.max_preload_memory_kb,
                });
            }
        }
        self.active_song_id = Some(plan.to_song_id.clone());
        self.preload_states
            .insert(plan.to_song_id.clone(), PreloadStatus::Active);
        if self.armed_song_id.as_deref() == Some(plan.to_song_id.as_str()) {
            self.armed_song_id = None;
        }
        self.last_transition_end_sample = Some(
            plan.trigger_at_sample
                .saturating_add(plan.crossfade_samples),
        );
        self.transition_count = self.transition_count.saturating_add(1);
        Ok(())
    }

    pub fn prune_finished_tails(&mut self, now_sample: u64) -> usize {
        let before = self.active_tails.len();
        let mut finished = Vec::new();
        self.active_tails.retain(|slot| {
            if slot.end_at_sample <= now_sample {
                finished.push(slot.song_id.clone());
                false
            } else {
                true
            }
        });
        for song_id in finished {
            if self.active_song_id.as_deref() != Some(song_id.as_str())
                && self.preload_states.contains_key(&song_id)
            {
                self.preload_states
                    .insert(song_id, PreloadStatus::WarmReady);
            }
        }
        before.saturating_sub(self.active_tails.len())
    }

    pub fn audit_snapshot(&self) -> SetlistTransitionAudit {
        let active_tail_voices = self
            .active_tails
            .iter()
            .fold(0_u32, |acc, slot| acc.saturating_add(slot.voice_count));
        let preload_memory_used_kb = self.preload_memory_used_kb();
        let mut hash = FNV_OFFSET_BASIS;
        hash_usize(&mut hash, self.songs.len());
        hash_opt_str(&mut hash, self.active_song_id.as_deref());
        hash_opt_str(&mut hash, self.armed_song_id.as_deref());
        hash_usize(&mut hash, self.active_tails.len());
        hash_u32(&mut hash, active_tail_voices);
        hash_u64(&mut hash, preload_memory_used_kb);
        hash_u64(&mut hash, self.transition_count);
        for song in &self.songs {
            hash_str(&mut hash, &song.song_id);
        }
        for slot in &self.active_tails {
            hash_str(&mut hash, &slot.song_id);
            hash_u64(&mut hash, slot.end_at_sample);
        }
        SetlistTransitionAudit {
            song_count: self.songs.len(),
            active_song_id: self.active_song_id.clone(),
            armed_song_id: self.armed_song_id.clone(),
            active_tail_count: self.active_tails.len(),
            active_tail_voices,
            preload_memory_used_kb,
            transition_count: self.transition_count,
            digest_hex: format!("{hash:016x}"),
        }
    }

    fn find_song(&self, song_id: &str) -> Result<&SongEntrySpec, SongTransitionError> {
        let position =
            *self
                .song_positions
                .get(song_id)
                .ok_or_else(|| SongTransitionError::SongNotFound {
                    song_id: song_id.to_string(),
                })?;
        Ok(&self.songs[position])
    }

    fn rebuild_positions(&mut self) {
        self.song_positions.clear();
        for (index, song) in self.songs.iter().enumerate() {
            self.song_positions.insert(song.song_id.clone(), index);
        }
    }
}

pub fn compute_quantized_trigger_sample(
    now_sample: u64,
    song_elapsed_samples: u64,
    song: &SongEntrySpec,
    sample_rate_hz: u32,
    trigger: SongTransitionTrigger,
    section_remaining_samples: Option<u64>,
) -> Result<u64, SongTransitionError> {
    validate_sample_rate(sample_rate_hz)?;
    match trigger {
        SongTransitionTrigger::Immediate => Ok(now_sample),
        SongTransitionTrigger::ManualArmOnly => Err(SongTransitionError::ManualArmOnlyTrigger),
        SongTransitionTrigger::NextBeat => {
            let beat_samples = song.beat_duration_samples(sample_rate_hz)?;
            let offset = next_grid_offset(song_elapsed_samples, beat_samples);
            now_sample
                .checked_add(offset)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "下一拍触发采样点",
                })
        }
        SongTransitionTrigger::NextBar => {
            let bar_samples = song.bar_duration_samples(sample_rate_hz)?;
            let offset = next_grid_offset(song_elapsed_samples, bar_samples);
            now_sample
                .checked_add(offset)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "下一小节触发采样点",
                })
        }
        SongTransitionTrigger::QuantizedBars { bars } => {
            if bars == 0 {
                return Err(SongTransitionError::InvalidQuantizeBars { bars });
            }
            let bar_samples = song.bar_duration_samples(sample_rate_hz)?;
            let grid_samples = bar_samples.checked_mul(u64::from(bars)).ok_or(
                SongTransitionError::NumericOverflow {
                    context: "多小节量化周期",
                },
            )?;
            let offset = next_grid_offset(song_elapsed_samples, grid_samples);
            now_sample
                .checked_add(offset)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "多小节量化触发采样点",
                })
        }
        SongTransitionTrigger::EndOfSection => {
            let remaining =
                section_remaining_samples.ok_or(SongTransitionError::MissingSectionRemaining)?;
            now_sample
                .checked_add(remaining)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "段落结束触发采样点",
                })
        }
        SongTransitionTrigger::EndOfSong => {
            let total_samples = song.total_duration_samples(sample_rate_hz)?;
            let remaining = total_samples.saturating_sub(song_elapsed_samples);
            now_sample
                .checked_add(remaining)
                .ok_or(SongTransitionError::NumericOverflow {
                    context: "曲目结束触发采样点",
                })
        }
    }
}

pub fn sample_fade_pair(
    curve: FadeCurveKind,
    progress: f64,
) -> Result<FadeGainPair, SongTransitionError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(SongTransitionError::InvalidFadeProgress { progress });
    }
    let pair = match curve {
        FadeCurveKind::Linear => FadeGainPair {
            outgoing: 1.0 - progress,
            incoming: progress,
        },
        FadeCurveKind::EqualPower => {
            let angle = progress * FRAC_PI_2;
            FadeGainPair {
                outgoing: angle.cos(),
                incoming: angle.sin(),
            }
        }
        FadeCurveKind::SCurve => {
            let smooth = progress * progress * (3.0 - 2.0 * progress);
            FadeGainPair {
                outgoing: 1.0 - smooth,
                incoming: smooth,
            }
        }
        FadeCurveKind::Exponential => {
            let k = 4.0_f64;
            let denom = 1.0 - (-k).exp();
            let incoming = (1.0 - (-k * progress).exp()) / denom;
            let outgoing = (1.0 - (-k * (1.0 - progress)).exp()) / denom;
            FadeGainPair { outgoing, incoming }
        }
    };
    Ok(pair)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SongTransitionError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SongTransitionError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn next_grid_offset(elapsed: u64, grid: u64) -> u64 {
    if grid == 0 {
        return 0;
    }
    let remainder = elapsed % grid;
    if remainder == 0 { 0 } else { grid - remainder }
}

fn ms_to_samples(ms: u32, sample_rate_hz: u32) -> Result<u64, SongTransitionError> {
    let numerator = u128::from(ms) * u128::from(sample_rate_hz);
    let rounded = (numerator + 500) / 1_000;
    u64::try_from(rounded).map_err(|_| SongTransitionError::NumericOverflow {
        context: "毫秒转采样数",
    })
}

fn requested_digest_seed(now_sample: u64, trigger_at_sample: u64) -> u64 {
    now_sample ^ trigger_at_sample.rotate_left(17)
}

#[allow(clippy::too_many_arguments)]
fn compute_plan_digest(
    from_song_id: Option<&str>,
    to_song_id: &str,
    timing_seed: u64,
    trigger_kind: SongTransitionTrigger,
    tail_mode: TailSpilloverMode,
    fade_curve: FadeCurveKind,
    crossfade_samples: u64,
    allowed_tail_samples: u64,
    tail_truncated: bool,
    reclaimed_slot_ids: &[String],
    active_tail_voices_after: u32,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash_opt_str(&mut hash, from_song_id);
    hash_str(&mut hash, to_song_id);
    hash_u64(&mut hash, timing_seed);
    hash_bytes(
        &mut hash,
        &[trigger_kind.code(), tail_mode.code(), fade_curve.code()],
    );
    hash_u64(&mut hash, crossfade_samples);
    hash_u64(&mut hash, allowed_tail_samples);
    hash_bytes(&mut hash, &[u8::from(tail_truncated)]);
    hash_u32(&mut hash, active_tail_voices_after);
    for id in reclaimed_slot_ids {
        hash_str(&mut hash, id);
    }
    hash
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_usize(hash, value.len());
    hash_bytes(hash, value.as_bytes());
}

fn hash_opt_str(hash: &mut u64, value: Option<&str>) {
    match value {
        Some(text) => {
            hash_bytes(hash, &[1]);
            hash_str(hash, text);
        }
        None => hash_bytes(hash, &[0]),
    }
}

fn hash_u32(hash: &mut u64, value: u32) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_usize(hash: &mut u64, value: usize) {
    hash_bytes(hash, &(value as u64).to_le_bytes());
}

#[cfg(test)]
mod tests;
