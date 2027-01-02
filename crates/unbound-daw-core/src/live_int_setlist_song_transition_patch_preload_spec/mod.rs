use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionErrorCode {
    InvalidIdentifier,
    EmptyName,
    InvalidRange,
    InvalidTempo,
    InvalidSampleRate,
    SetlistEmpty,
    SongNotFound,
    DuplicateSong,
    DuplicatePatch,
    DuplicateSample,
    DuplicatePedal,
    PatchNotFound,
    SampleNotFound,
    PedalNotFound,
    BusNotFound,
    BudgetExceeded,
    NoEvictableSlot,
    SlotNotReady,
    SlotBusy,
    InvalidStateTransition,
    TimestampRegression,
    TransitionLocked,
    TailCapacityExceeded,
    EmergencyTargetInvalid,
    PreloadRetryExhausted,
    ChecksumMismatch,
    PanicActive,
    InvalidConfiguration,
    IndexOutOfBounds,
    FallbackUnavailable,
}

impl TransitionErrorCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidIdentifier => "无效标识符",
            Self::EmptyName => "名称为空",
            Self::InvalidRange => "数值超出合法范围",
            Self::InvalidTempo => "速度设置无效",
            Self::InvalidSampleRate => "采样率无效",
            Self::SetlistEmpty => "歌单为空",
            Self::SongNotFound => "未找到指定曲目",
            Self::DuplicateSong => "曲目标识重复",
            Self::DuplicatePatch => "音色标识重复",
            Self::DuplicateSample => "采样标识重复",
            Self::DuplicatePedal => "踏板标识重复",
            Self::PatchNotFound => "未找到指定音色",
            Self::SampleNotFound => "未找到指定采样",
            Self::PedalNotFound => "未找到指定踏板",
            Self::BusNotFound => "未找到指定总线",
            Self::BudgetExceeded => "预加载内存预算不足",
            Self::NoEvictableSlot => "没有可驱逐的缓存槽位",
            Self::SlotNotReady => "音色槽位尚未就绪",
            Self::SlotBusy => "音色槽位正在使用中",
            Self::InvalidStateTransition => "非法状态转换",
            Self::TimestampRegression => "时间戳出现倒退",
            Self::TransitionLocked => "切歌保护锁生效中",
            Self::TailCapacityExceeded => "尾音保持通道已达上限",
            Self::EmergencyTargetInvalid => "紧急跳曲目标无效",
            Self::PreloadRetryExhausted => "预加载重试次数已耗尽",
            Self::ChecksumMismatch => "采样校验和不匹配",
            Self::PanicActive => "当前处于紧急静音状态",
            Self::InvalidConfiguration => "模块配置无效",
            Self::IndexOutOfBounds => "歌单索引越界",
            Self::FallbackUnavailable => "安全兜底音色不可用",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionError {
    pub code: TransitionErrorCode,
    pub message: String,
    pub recoverable: bool,
}

impl TransitionError {
    pub fn new(code: TransitionErrorCode, message: impl Into<String>, recoverable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            recoverable,
        }
    }

    pub fn fatal(code: TransitionErrorCode, message: impl Into<String>) -> Self {
        Self::new(code, message, false)
    }

    pub fn recoverable(code: TransitionErrorCode, message: impl Into<String>) -> Self {
        Self::new(code, message, true)
    }
}

impl fmt::Display for TransitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.label_zh(), self.message)
    }
}

impl std::error::Error for TransitionError {}

pub type TransitionResult<T> = Result<T, TransitionError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetlistId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SongId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatchId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PedalId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransitionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotId(pub u32);

impl SetlistId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "歌单标识不能为零",
            ));
        }
        Ok(self)
    }
}

impl SongId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "曲目标识不能为零",
            ));
        }
        Ok(self)
    }
}

impl PatchId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "音色标识不能为零",
            ));
        }
        Ok(self)
    }
}

impl SampleId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "采样标识不能为零",
            ));
        }
        Ok(self)
    }
}

impl BusId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "总线标识不能为零",
            ));
        }
        Ok(self)
    }
}

impl PedalId {
    pub fn validate(self) -> TransitionResult<Self> {
        if self.0 == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidIdentifier,
                "踏板标识不能为零",
            ));
        }
        Ok(self)
    }
}

pub fn validate_non_empty_name(value: &str, field_zh: &str) -> TransitionResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(TransitionError::fatal(
            TransitionErrorCode::EmptyName,
            format!("{field_zh}不能为空"),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_unit_ratio(value: f64, field_zh: &str) -> TransitionResult<f64> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(TransitionError::fatal(
            TransitionErrorCode::InvalidRange,
            format!("{field_zh}必须在 0.0 到 1.0 之间"),
        ));
    }
    Ok(value)
}

pub fn validate_tempo_bpm(bpm: f64) -> TransitionResult<f64> {
    if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
        return Err(TransitionError::fatal(
            TransitionErrorCode::InvalidTempo,
            "曲目速度必须在 20 到 400 BPM 之间",
        ));
    }
    Ok(bpm)
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> TransitionResult<u32> {
    match sample_rate_hz {
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => Ok(sample_rate_hz),
        _ => Err(TransitionError::fatal(
            TransitionErrorCode::InvalidSampleRate,
            format!("不支持的采样率：{sample_rate_hz} Hz"),
        )),
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-6 {
        return -120.0;
    }
    20.0 * linear.log10()
}

pub fn compute_ms_to_frames(duration_ms: u64, sample_rate_hz: u32) -> u64 {
    duration_ms.saturating_mul(u64::from(sample_rate_hz)) / 1000
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionMode {
    ImmediateCut,
    PatchRemain,
    Crossfade,
    BeatQuantized,
    HoldUntilTrigger,
}

impl TransitionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ImmediateCut => "立即硬切",
            Self::PatchRemain => "尾音保持切歌",
            Self::Crossfade => "交叉淡入淡出",
            Self::BeatQuantized => "拍点对齐切歌",
            Self::HoldUntilTrigger => "待触发保持",
        }
    }

    pub fn keeps_tail(self) -> bool {
        matches!(
            self,
            Self::PatchRemain | Self::Crossfade | Self::BeatQuantized
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecayCurve {
    Linear,
    Exponential,
    Logarithmic,
    SmoothStep,
}

impl DecayCurve {
    pub fn evaluate(self, progress: f64) -> f64 {
        let p = if !progress.is_finite() {
            1.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        let remaining = 1.0 - p;
        match self {
            Self::Linear => remaining,
            Self::Exponential => remaining * remaining * remaining,
            Self::Logarithmic => (1.0 - (1.0 + 9.0 * p).log10()).clamp(0.0, 1.0),
            Self::SmoothStep => remaining * remaining * (3.0 - 2.0 * remaining),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TailProfile {
    pub reverb_tail_ms: u64,
    pub delay_tail_ms: u64,
    pub max_total_tail_ms: u64,
    pub floor_db: f64,
    pub curve: DecayCurve,
    pub isolate_wet_bus: bool,
}

impl TailProfile {
    pub fn default_live() -> Self {
        Self {
            reverb_tail_ms: 2_800,
            delay_tail_ms: 1_900,
            max_total_tail_ms: 6_000,
            floor_db: -60.0,
            curve: DecayCurve::Exponential,
            isolate_wet_bus: true,
        }
    }

    pub fn validate(&self) -> TransitionResult<()> {
        if self.max_total_tail_ms == 0 || self.max_total_tail_ms > 60_000 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "最大尾音保持时长必须在 1 到 60000 毫秒之间",
            ));
        }
        if !self.floor_db.is_finite() || !(-120.0..=-12.0).contains(&self.floor_db) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "尾音截断阈值必须在 -120 到 -12 dB 之间",
            ));
        }
        Ok(())
    }

    pub fn effective_duration_ms(&self) -> u64 {
        self.reverb_tail_ms
            .max(self.delay_tail_ms)
            .min(self.max_total_tail_ms)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SongSection {
    pub index: u32,
    pub name: String,
    pub start_bar: u32,
    pub length_bars: u32,
    pub patch_id: PatchId,
}

impl SongSection {
    pub fn new(
        index: u32,
        name: impl Into<String>,
        start_bar: u32,
        length_bars: u32,
        patch_id: PatchId,
    ) -> TransitionResult<Self> {
        let checked_name = validate_non_empty_name(&name.into(), "段落名称")?;
        patch_id.validate()?;
        if length_bars == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "段落小节数必须大于零",
            ));
        }
        Ok(Self {
            index,
            name: checked_name,
            start_bar,
            length_bars,
            patch_id,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SongEntry {
    pub id: SongId,
    pub title: String,
    pub tempo_bpm: f64,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: String,
    pub primary_patch_id: PatchId,
    pub secondary_patch_ids: BTreeSet<PatchId>,
    pub sample_ids: BTreeSet<SampleId>,
    pub transition_mode: TransitionMode,
    pub crossfade_ms: u64,
    pub preload_lead_ms: u64,
    pub tail_profile: TailProfile,
    pub sections: Vec<SongSection>,
    pub is_encore: bool,
    pub skip_protected: bool,
    pub notes: String,
}

impl SongEntry {
    pub fn new(
        id: SongId,
        title: impl Into<String>,
        tempo_bpm: f64,
        primary_patch_id: PatchId,
    ) -> TransitionResult<Self> {
        id.validate()?;
        primary_patch_id.validate()?;
        let checked_title = validate_non_empty_name(&title.into(), "曲目标题")?;
        let checked_bpm = validate_tempo_bpm(tempo_bpm)?;
        Ok(Self {
            id,
            title: checked_title,
            tempo_bpm: checked_bpm,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            musical_key: String::from("C"),
            primary_patch_id,
            secondary_patch_ids: BTreeSet::new(),
            sample_ids: BTreeSet::new(),
            transition_mode: TransitionMode::PatchRemain,
            crossfade_ms: 120,
            preload_lead_ms: 4_000,
            tail_profile: TailProfile::default_live(),
            sections: Vec::new(),
            is_encore: false,
            skip_protected: false,
            notes: String::new(),
        })
    }

    pub fn validate(&self) -> TransitionResult<()> {
        self.id.validate()?;
        self.primary_patch_id.validate()?;
        let _ = validate_non_empty_name(&self.title, "曲目标题")?;
        let _ = validate_tempo_bpm(self.tempo_bpm)?;
        if self.time_sig_numerator == 0
            || !matches!(self.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32)
        {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "拍号设置无效",
            ));
        }
        self.tail_profile.validate()?;
        if self.crossfade_ms > 30_000 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "交叉淡化时长不能超过 30000 毫秒",
            ));
        }
        for patch_id in &self.secondary_patch_ids {
            patch_id.validate()?;
        }
        for sample_id in &self.sample_ids {
            sample_id.validate()?;
        }
        Ok(())
    }

    pub fn all_patch_ids(&self) -> BTreeSet<PatchId> {
        let mut out = self.secondary_patch_ids.clone();
        out.insert(self.primary_patch_id);
        out
    }

    pub fn beat_duration_ms(&self) -> u64 {
        let ms = 60_000.0 / self.tempo_bpm;
        ms.round().max(1.0) as u64
    }

    pub fn bar_duration_ms(&self) -> u64 {
        let scale = 4.0 / f64::from(self.time_sig_denominator);
        let beat_ms = (60_000.0 / self.tempo_bpm) * scale;
        (beat_ms * f64::from(self.time_sig_numerator))
            .round()
            .max(1.0) as u64
    }

    pub fn add_section(&mut self, section: SongSection) -> TransitionResult<()> {
        section.patch_id.validate()?;
        self.secondary_patch_ids.insert(section.patch_id);
        self.sections.push(section);
        self.sections.sort_by_key(|s| (s.start_bar, s.index));
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetlistCatalog {
    pub id: SetlistId,
    pub name: String,
    order: Vec<SongId>,
    songs: BTreeMap<SongId, SongEntry>,
    fallback_patch_id: Option<PatchId>,
}

impl SetlistCatalog {
    pub fn new(id: SetlistId, name: impl Into<String>) -> TransitionResult<Self> {
        id.validate()?;
        let checked_name = validate_non_empty_name(&name.into(), "歌单名称")?;
        Ok(Self {
            id,
            name: checked_name,
            order: Vec::new(),
            songs: BTreeMap::new(),
            fallback_patch_id: None,
        })
    }

    pub fn set_fallback_patch(&mut self, patch_id: PatchId) -> TransitionResult<()> {
        patch_id.validate()?;
        self.fallback_patch_id = Some(patch_id);
        Ok(())
    }

    pub fn fallback_patch(&self) -> Option<PatchId> {
        self.fallback_patch_id
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn push_song(&mut self, entry: SongEntry) -> TransitionResult<()> {
        entry.validate()?;
        if self.songs.contains_key(&entry.id) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::DuplicateSong,
                format!("曲目 {} 已存在于歌单中", entry.id.0),
            ));
        }
        let song_id = entry.id;
        self.songs.insert(song_id, entry);
        self.order.push(song_id);
        Ok(())
    }

    pub fn insert_song_at(&mut self, index: usize, entry: SongEntry) -> TransitionResult<()> {
        entry.validate()?;
        if index > self.order.len() {
            return Err(TransitionError::fatal(
                TransitionErrorCode::IndexOutOfBounds,
                format!("插入索引 {} 超出歌单长度 {}", index, self.order.len()),
            ));
        }
        if self.songs.contains_key(&entry.id) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::DuplicateSong,
                format!("曲目 {} 已存在于歌单中", entry.id.0),
            ));
        }
        let song_id = entry.id;
        self.songs.insert(song_id, entry);
        self.order.insert(index, song_id);
        Ok(())
    }

    pub fn remove_song(&mut self, song_id: SongId) -> TransitionResult<SongEntry> {
        let Some(entry) = self.songs.remove(&song_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::SongNotFound,
                format!("未找到曲目 {}", song_id.0),
            ));
        };
        self.order.retain(|id| *id != song_id);
        Ok(entry)
    }

    pub fn move_song(&mut self, song_id: SongId, target_index: usize) -> TransitionResult<()> {
        let Some(current_index) = self.order.iter().position(|id| *id == song_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::SongNotFound,
                format!("未找到曲目 {}", song_id.0),
            ));
        };
        if target_index >= self.order.len() {
            return Err(TransitionError::fatal(
                TransitionErrorCode::IndexOutOfBounds,
                format!("目标索引 {} 超出范围", target_index),
            ));
        }
        let moved = self.order.remove(current_index);
        self.order.insert(target_index, moved);
        Ok(())
    }

    pub fn song(&self, song_id: SongId) -> Option<&SongEntry> {
        self.songs.get(&song_id)
    }

    pub fn song_at(&self, index: usize) -> Option<&SongEntry> {
        let id = self.order.get(index)?;
        self.songs.get(id)
    }

    pub fn index_of(&self, song_id: SongId) -> Option<usize> {
        self.order.iter().position(|id| *id == song_id)
    }

    pub fn order(&self) -> &[SongId] {
        &self.order
    }

    pub fn next_song_after(&self, current_index: usize) -> Option<&SongEntry> {
        self.song_at(current_index.checked_add(1)?)
    }

    pub fn prev_song_before(&self, current_index: usize) -> Option<&SongEntry> {
        self.song_at(current_index.checked_sub(1)?)
    }

    pub fn lookahead_songs(&self, current_index: usize, depth: usize) -> Vec<&SongEntry> {
        let mut list = Vec::new();
        for offset in 1..=depth {
            if let Some(song) = current_index
                .checked_add(offset)
                .and_then(|idx| self.song_at(idx))
            {
                list.push(song);
            }
        }
        list
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleAssetSpec {
    pub id: SampleId,
    pub name: String,
    pub size_bytes: u64,
    pub checksum: u64,
    pub stream_preload_bytes: u64,
    pub pinned: bool,
}

impl SampleAssetSpec {
    pub fn new(
        id: SampleId,
        name: impl Into<String>,
        size_bytes: u64,
        checksum: u64,
    ) -> TransitionResult<Self> {
        id.validate()?;
        let checked_name = validate_non_empty_name(&name.into(), "采样名称")?;
        if size_bytes == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "采样字节大小必须大于零",
            ));
        }
        let preload_bytes = (size_bytes / 4).max(1).min(size_bytes);
        Ok(Self {
            id,
            name: checked_name,
            size_bytes,
            checksum,
            stream_preload_bytes: preload_bytes,
            pinned: false,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchSpec {
    pub id: PatchId,
    pub name: String,
    pub dsp_memory_bytes: u64,
    pub warmup_steps: u32,
    pub required_samples: BTreeSet<SampleId>,
    pub has_reverb_send: bool,
    pub has_delay_send: bool,
    pub pinned: bool,
}

impl PatchSpec {
    pub fn new(
        id: PatchId,
        name: impl Into<String>,
        dsp_memory_bytes: u64,
        warmup_steps: u32,
    ) -> TransitionResult<Self> {
        id.validate()?;
        let checked_name = validate_non_empty_name(&name.into(), "音色名称")?;
        if dsp_memory_bytes == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidRange,
                "音色 DSP 内存占用必须大于零",
            ));
        }
        Ok(Self {
            id,
            name: checked_name,
            dsp_memory_bytes,
            warmup_steps: warmup_steps.max(1),
            required_samples: BTreeSet::new(),
            has_reverb_send: true,
            has_delay_send: true,
            pinned: false,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreloadPriority {
    CriticalActive = 0,
    NextSong = 1,
    LookaheadSong = 2,
    EmergencyFastTrack = 3,
    FallbackPinned = 4,
    BackgroundWarm = 5,
}

impl PreloadPriority {
    pub fn sort_rank(self) -> u8 {
        match self {
            Self::EmergencyFastTrack => 0,
            Self::CriticalActive => 1,
            Self::NextSong => 2,
            Self::FallbackPinned => 3,
            Self::LookaheadSong => 4,
            Self::BackgroundWarm => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreloadSlotState {
    Unloaded,
    Queued,
    LoadingSamples,
    WarmingDsp,
    Ready,
    Active,
    DrainingTail,
    Evicting,
    Failed,
}

impl PreloadSlotState {
    pub fn is_swappable(self) -> bool {
        matches!(self, Self::Ready | Self::Active)
    }

    pub fn is_evictable(self) -> bool {
        matches!(self, Self::Ready | Self::Failed | Self::Unloaded)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unloaded => "未加载",
            Self::Queued => "排队等待",
            Self::LoadingSamples => "加载采样中",
            Self::WarmingDsp => "DSP 预热中",
            Self::Ready => "已就绪",
            Self::Active => "当前激活",
            Self::DrainingTail => "尾音排空中",
            Self::Evicting => "正在驱逐",
            Self::Failed => "加载失败",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryBudget {
    pub hard_limit_bytes: u64,
    pub soft_watermark_bytes: u64,
    pub reserved_tail_bytes: u64,
    pub max_concurrent_loads: usize,
}

impl MemoryBudget {
    pub fn new(
        hard_limit_bytes: u64,
        soft_watermark_bytes: u64,
        reserved_tail_bytes: u64,
        max_concurrent_loads: usize,
    ) -> TransitionResult<Self> {
        if hard_limit_bytes == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "内存硬上限必须大于零",
            ));
        }
        if soft_watermark_bytes > hard_limit_bytes {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "软水位不能高于内存硬上限",
            ));
        }
        if reserved_tail_bytes >= hard_limit_bytes {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "尾音保留内存不能大于或等于总硬上限",
            ));
        }
        if max_concurrent_loads == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "并发预加载通道数必须大于零",
            ));
        }
        Ok(Self {
            hard_limit_bytes,
            soft_watermark_bytes,
            reserved_tail_bytes,
            max_concurrent_loads,
        })
    }

    pub fn effective_preload_limit(&self) -> u64 {
        self.hard_limit_bytes
            .saturating_sub(self.reserved_tail_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreloadSlot {
    pub slot_id: SlotId,
    pub patch_id: PatchId,
    pub state: PreloadSlotState,
    pub priority: PreloadPriority,
    pub bytes_loaded: u64,
    pub bytes_total: u64,
    pub warmup_done: u32,
    pub warmup_total: u32,
    pub retries_used: u32,
    pub last_touched_ms: u64,
    pub pinned: bool,
    pub last_error: Option<String>,
}

impl PreloadSlot {
    pub fn progress_percent(&self) -> u8 {
        if matches!(
            self.state,
            PreloadSlotState::Ready | PreloadSlotState::Active
        ) {
            return 100;
        }
        let sample_ratio = if self.bytes_total == 0 {
            1.0
        } else {
            (self.bytes_loaded as f64 / self.bytes_total as f64).clamp(0.0, 1.0)
        };
        let dsp_ratio = if self.warmup_total == 0 {
            1.0
        } else {
            (self.warmup_done as f64 / self.warmup_total as f64).clamp(0.0, 1.0)
        };
        let combined = sample_ratio * 0.7 + dsp_ratio * 0.3;
        (combined * 100.0).round().clamp(0.0, 99.0) as u8
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreloadEngineStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub evictions: u64,
    pub completed_loads: u64,
    pub failed_loads: u64,
    pub retries_triggered: u64,
}

impl PreloadEngineStats {
    pub fn new() -> Self {
        Self {
            cache_hits: 0,
            cache_misses: 0,
            evictions: 0,
            completed_loads: 0,
            failed_loads: 0,
            retries_triggered: 0,
        }
    }

    pub fn hit_rate_percent(&self) -> f64 {
        let total = self.cache_hits.saturating_add(self.cache_misses);
        if total == 0 {
            return 100.0;
        }
        (self.cache_hits as f64 / total as f64) * 100.0
    }
}

impl Default for PreloadEngineStats {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct PreloadEngine {
    budget: MemoryBudget,
    max_retries: u32,
    next_slot_id: u32,
    patches: BTreeMap<PatchId, PatchSpec>,
    samples: BTreeMap<SampleId, SampleAssetSpec>,
    slots_by_patch: BTreeMap<PatchId, PreloadSlot>,
    queue: Vec<(u8, u64, PatchId)>,
    used_bytes: u64,
    stats: PreloadEngineStats,
}

impl PreloadEngine {
    pub fn new(budget: MemoryBudget, max_retries: u32) -> Self {
        Self {
            budget,
            max_retries,
            next_slot_id: 1,
            patches: BTreeMap::new(),
            samples: BTreeMap::new(),
            slots_by_patch: BTreeMap::new(),
            queue: Vec::new(),
            used_bytes: 0,
            stats: PreloadEngineStats::new(),
        }
    }

    pub fn register_sample(&mut self, spec: SampleAssetSpec) -> TransitionResult<()> {
        spec.id.validate()?;
        if self.samples.contains_key(&spec.id) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::DuplicateSample,
                format!("采样 {} 已注册", spec.id.0),
            ));
        }
        self.samples.insert(spec.id, spec);
        Ok(())
    }

    pub fn register_patch(&mut self, spec: PatchSpec) -> TransitionResult<()> {
        spec.id.validate()?;
        if self.patches.contains_key(&spec.id) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::DuplicatePatch,
                format!("音色 {} 已注册", spec.id.0),
            ));
        }
        for sample_id in &spec.required_samples {
            if !self.samples.contains_key(sample_id) {
                return Err(TransitionError::fatal(
                    TransitionErrorCode::SampleNotFound,
                    format!("音色 {} 依赖的采样 {} 未注册", spec.id.0, sample_id.0),
                ));
            }
        }
        self.patches.insert(spec.id, spec);
        Ok(())
    }

    pub fn patch_footprint_bytes(&self, patch_id: PatchId) -> TransitionResult<u64> {
        let Some(patch) = self.patches.get(&patch_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::PatchNotFound,
                format!("未找到音色 {}", patch_id.0),
            ));
        };
        let mut total = patch.dsp_memory_bytes;
        for sample_id in &patch.required_samples {
            if let Some(sample) = self.samples.get(sample_id) {
                total = total.saturating_add(sample.stream_preload_bytes);
            }
        }
        Ok(total)
    }

    pub fn verify_sample_checksum(
        &self,
        sample_id: SampleId,
        actual_checksum: u64,
    ) -> TransitionResult<()> {
        let Some(sample) = self.samples.get(&sample_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::SampleNotFound,
                format!("未找到采样 {}", sample_id.0),
            ));
        };
        if sample.checksum != actual_checksum {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::ChecksumMismatch,
                format!(
                    "采样 {} 校验和不一致：预期 {}，实际 {}",
                    sample_id.0, sample.checksum, actual_checksum
                ),
            ));
        }
        Ok(())
    }

    pub fn budget(&self) -> &MemoryBudget {
        &self.budget
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn available_bytes(&self) -> u64 {
        self.budget
            .effective_preload_limit()
            .saturating_sub(self.used_bytes)
    }

    pub fn is_over_soft_watermark(&self) -> bool {
        self.used_bytes >= self.budget.soft_watermark_bytes
    }

    pub fn stats(&self) -> &PreloadEngineStats {
        &self.stats
    }

    pub fn slot(&self, patch_id: PatchId) -> Option<&PreloadSlot> {
        self.slots_by_patch.get(&patch_id)
    }

    pub fn slot_count(&self) -> usize {
        self.slots_by_patch.len()
    }

    pub fn is_patch_ready(&self, patch_id: PatchId) -> bool {
        self.slots_by_patch
            .get(&patch_id)
            .is_some_and(|s| s.state.is_swappable())
    }

    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    pub fn active_loading_count(&self) -> usize {
        self.slots_by_patch
            .values()
            .filter(|s| {
                matches!(
                    s.state,
                    PreloadSlotState::LoadingSamples | PreloadSlotState::WarmingDsp
                )
            })
            .count()
    }

    pub fn request_preload(
        &mut self,
        patch_id: PatchId,
        priority: PreloadPriority,
        now_ms: u64,
    ) -> TransitionResult<PreloadSlotState> {
        let Some(patch) = self.patches.get(&patch_id).cloned() else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::PatchNotFound,
                format!("未找到音色 {}", patch_id.0),
            ));
        };
        if let Some(existing) = self.slots_by_patch.get_mut(&patch_id) {
            existing.last_touched_ms = now_ms;
            if priority.sort_rank() < existing.priority.sort_rank() {
                existing.priority = priority;
            }
            if existing.state.is_swappable() {
                self.stats.cache_hits = self.stats.cache_hits.saturating_add(1);
                return Ok(existing.state);
            }
            if matches!(
                existing.state,
                PreloadSlotState::Queued
                    | PreloadSlotState::LoadingSamples
                    | PreloadSlotState::WarmingDsp
            ) {
                let current_state = existing.state;
                self.resort_queue();
                return Ok(current_state);
            }
        }

        self.stats.cache_misses = self.stats.cache_misses.saturating_add(1);
        let footprint = self.patch_footprint_bytes(patch_id)?;
        let limit = self.budget.effective_preload_limit();
        if footprint > limit {
            return Err(TransitionError::fatal(
                TransitionErrorCode::BudgetExceeded,
                format!(
                    "音色 {} 需要 {} 字节，超过可用上限 {} 字节",
                    patch_id.0, footprint, limit
                ),
            ));
        }

        let mut needed = self
            .used_bytes
            .saturating_add(footprint)
            .saturating_sub(limit);
        while needed > 0 {
            let freed = self.evict_one_lru(Some(patch_id))?;
            needed = needed.saturating_sub(freed);
        }

        let slot_id = SlotId(self.next_slot_id);
        self.next_slot_id = self.next_slot_id.saturating_add(1);
        let slot = PreloadSlot {
            slot_id,
            patch_id,
            state: PreloadSlotState::Queued,
            priority,
            bytes_loaded: 0,
            bytes_total: footprint,
            warmup_done: 0,
            warmup_total: patch.warmup_steps,
            retries_used: 0,
            last_touched_ms: now_ms,
            pinned: patch.pinned || matches!(priority, PreloadPriority::FallbackPinned),
            last_error: None,
        };
        self.used_bytes = self.used_bytes.saturating_add(footprint);
        self.slots_by_patch.insert(patch_id, slot);
        self.queue.retain(|(_, _, id)| *id != patch_id);
        self.queue.push((priority.sort_rank(), now_ms, patch_id));
        self.resort_queue();
        Ok(PreloadSlotState::Queued)
    }

    fn resort_queue(&mut self) {
        let slots = &self.slots_by_patch;
        self.queue.sort_by_key(|(_, ts, patch_id)| {
            let rank = slots
                .get(patch_id)
                .map_or(255u8, |slot| slot.priority.sort_rank());
            (rank, *ts, patch_id.0)
        });
    }

    pub fn evict_one_lru(&mut self, protect_patch: Option<PatchId>) -> TransitionResult<u64> {
        let candidate = self
            .slots_by_patch
            .values()
            .filter(|slot| {
                !slot.pinned && slot.state.is_evictable() && Some(slot.patch_id) != protect_patch
            })
            .min_by_key(|slot| (slot.last_touched_ms, slot.patch_id.0))
            .map(|slot| slot.patch_id);
        let Some(evict_id) = candidate else {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::NoEvictableSlot,
                "没有满足条件的可驱逐音色槽位",
            ));
        };
        if let Some(removed) = self.slots_by_patch.remove(&evict_id) {
            self.queue.retain(|(_, _, id)| *id != evict_id);
            self.used_bytes = self.used_bytes.saturating_sub(removed.bytes_total);
            self.stats.evictions = self.stats.evictions.saturating_add(1);
            return Ok(removed.bytes_total);
        }
        Err(TransitionError::recoverable(
            TransitionErrorCode::NoEvictableSlot,
            "驱逐槽位时未找到目标记录",
        ))
    }

    pub fn advance_loads(
        &mut self,
        bytes_budget_per_tick: u64,
        warmup_steps_per_tick: u32,
        now_ms: u64,
    ) -> Vec<PatchId> {
        let mut completed = Vec::new();
        let mut active_count = self.active_loading_count();
        while active_count < self.budget.max_concurrent_loads && !self.queue.is_empty() {
            let (_, _, next_id) = self.queue.remove(0);
            if let Some(slot) = self.slots_by_patch.get_mut(&next_id)
                && slot.state == PreloadSlotState::Queued
            {
                slot.state = PreloadSlotState::LoadingSamples;
                slot.last_touched_ms = now_ms;
                active_count = active_count.saturating_add(1);
            }
        }

        let ids: Vec<PatchId> = self.slots_by_patch.keys().copied().collect();
        for patch_id in ids {
            let Some(slot) = self.slots_by_patch.get_mut(&patch_id) else {
                continue;
            };
            match slot.state {
                PreloadSlotState::LoadingSamples => {
                    let step = bytes_budget_per_tick.max(1);
                    slot.bytes_loaded =
                        slot.bytes_loaded.saturating_add(step).min(slot.bytes_total);
                    slot.last_touched_ms = now_ms;
                    if slot.bytes_loaded >= slot.bytes_total {
                        slot.state = PreloadSlotState::WarmingDsp;
                    }
                }
                PreloadSlotState::WarmingDsp => {
                    let step = warmup_steps_per_tick.max(1);
                    slot.warmup_done = slot.warmup_done.saturating_add(step).min(slot.warmup_total);
                    slot.last_touched_ms = now_ms;
                    if slot.warmup_done >= slot.warmup_total {
                        slot.state = PreloadSlotState::Ready;
                        slot.last_error = None;
                        self.stats.completed_loads = self.stats.completed_loads.saturating_add(1);
                        completed.push(patch_id);
                    }
                }
                _ => {}
            }
        }
        completed
    }

    pub fn report_load_failure(
        &mut self,
        patch_id: PatchId,
        reason: impl Into<String>,
        now_ms: u64,
    ) -> TransitionResult<PreloadSlotState> {
        let Some(slot) = self.slots_by_patch.get_mut(&patch_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::PatchNotFound,
                format!("未找到音色槽位 {}", patch_id.0),
            ));
        };
        let reason_text = reason.into();
        slot.last_touched_ms = now_ms;
        slot.last_error = Some(reason_text.clone());
        if slot.retries_used < self.max_retries {
            slot.retries_used = slot.retries_used.saturating_add(1);
            slot.state = PreloadSlotState::Queued;
            slot.bytes_loaded = 0;
            slot.warmup_done = 0;
            self.stats.retries_triggered = self.stats.retries_triggered.saturating_add(1);
            self.queue.retain(|(_, _, id)| *id != patch_id);
            self.queue
                .push((slot.priority.sort_rank(), now_ms, patch_id));
            self.resort_queue();
            return Ok(PreloadSlotState::Queued);
        }
        slot.state = PreloadSlotState::Failed;
        self.stats.failed_loads = self.stats.failed_loads.saturating_add(1);
        Err(TransitionError::recoverable(
            TransitionErrorCode::PreloadRetryExhausted,
            format!("音色 {} 预加载失败且重试耗尽：{reason_text}", patch_id.0),
        ))
    }

    pub fn mark_active(
        &mut self,
        patch_id: PatchId,
        now_ms: u64,
    ) -> TransitionResult<Option<PatchId>> {
        let Some(target_slot) = self.slots_by_patch.get(&patch_id) else {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::SlotNotReady,
                format!("音色 {} 尚未预加载", patch_id.0),
            ));
        };
        if !target_slot.state.is_swappable() {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::SlotNotReady,
                format!(
                    "音色 {} 当前状态为 {}，不可切换",
                    patch_id.0,
                    target_slot.state.label_zh()
                ),
            ));
        }

        let mut previous_active = None;
        for slot in self.slots_by_patch.values_mut() {
            if slot.state == PreloadSlotState::Active && slot.patch_id != patch_id {
                previous_active = Some(slot.patch_id);
                slot.state = PreloadSlotState::DrainingTail;
                slot.last_touched_ms = now_ms;
            }
        }
        if let Some(target_mut) = self.slots_by_patch.get_mut(&patch_id) {
            target_mut.state = PreloadSlotState::Active;
            target_mut.priority = PreloadPriority::CriticalActive;
            target_mut.last_touched_ms = now_ms;
        }
        Ok(previous_active)
    }

    pub fn release_tail_drain(&mut self, patch_id: PatchId, now_ms: u64) -> TransitionResult<()> {
        let Some(slot) = self.slots_by_patch.get_mut(&patch_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::PatchNotFound,
                format!("未找到音色槽位 {}", patch_id.0),
            ));
        };
        if slot.state == PreloadSlotState::DrainingTail {
            slot.state = PreloadSlotState::Ready;
            slot.priority = PreloadPriority::BackgroundWarm;
            slot.last_touched_ms = now_ms;
        }
        Ok(())
    }

    pub fn ready_patch_ids(&self) -> BTreeSet<PatchId> {
        self.slots_by_patch
            .values()
            .filter(|s| s.state.is_swappable())
            .map(|s| s.patch_id)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailState {
    Draining,
    PanicFading,
    Finished,
}

impl TailState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draining => "自然衰减中",
            Self::PanicFading => "紧急淡出中",
            Self::Finished => "已结束",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TailChannel {
    pub bus_id: BusId,
    pub song_id: SongId,
    pub patch_id: PatchId,
    pub state: TailState,
    pub started_at_ms: u64,
    pub duration_ms: u64,
    pub panic_fade_ms: u64,
    pub panic_started_at_ms: Option<u64>,
    pub initial_gain: f64,
    pub current_gain: f64,
    pub floor_linear: f64,
    pub curve: DecayCurve,
    pub wet_bus_isolated: bool,
}

impl TailChannel {
    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        if self.state == TailState::Finished {
            return 0;
        }
        if self.state == TailState::PanicFading
            && let Some(p_start) = self.panic_started_at_ms
        {
            let elapsed = now_ms.saturating_sub(p_start);
            return self.panic_fade_ms.saturating_sub(elapsed);
        }
        let elapsed = now_ms.saturating_sub(self.started_at_ms);
        self.duration_ms.saturating_sub(elapsed)
    }

    pub fn current_db(&self) -> f64 {
        linear_to_db(self.current_gain)
    }
}

#[derive(Clone, Debug)]
pub struct TailRemainEngine {
    max_active_tails: usize,
    next_bus_id: u32,
    panic_fade_ms: u64,
    active_tails: BTreeMap<BusId, TailChannel>,
    total_started: u64,
    total_stolen: u64,
    total_panic_killed: u64,
}

impl TailRemainEngine {
    pub fn new(max_active_tails: usize, panic_fade_ms: u64) -> TransitionResult<Self> {
        if max_active_tails == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "最大并发尾音通道数必须大于零",
            ));
        }
        if panic_fade_ms == 0 || panic_fade_ms > 5_000 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "紧急淡出时长必须在 1 到 5000 毫秒之间",
            ));
        }
        Ok(Self {
            max_active_tails,
            next_bus_id: 1,
            panic_fade_ms,
            active_tails: BTreeMap::new(),
            total_started: 0,
            total_stolen: 0,
            total_panic_killed: 0,
        })
    }

    pub fn active_count(&self) -> usize {
        self.active_tails.len()
    }

    pub fn total_started(&self) -> u64 {
        self.total_started
    }

    pub fn total_stolen(&self) -> u64 {
        self.total_stolen
    }

    pub fn total_panic_killed(&self) -> u64 {
        self.total_panic_killed
    }

    pub fn active_tails(&self) -> &BTreeMap<BusId, TailChannel> {
        &self.active_tails
    }

    pub fn start_tail(
        &mut self,
        song_id: SongId,
        patch_id: PatchId,
        profile: &TailProfile,
        initial_gain: f64,
        now_ms: u64,
    ) -> TransitionResult<BusId> {
        song_id.validate()?;
        patch_id.validate()?;
        profile.validate()?;
        let checked_gain = validate_unit_ratio(initial_gain, "尾音初始增益")?;

        while self.active_tails.len() >= self.max_active_tails {
            self.steal_quietest_or_oldest()?;
        }

        let bus_id = BusId(self.next_bus_id);
        self.next_bus_id = self.next_bus_id.saturating_add(1);
        let channel = TailChannel {
            bus_id,
            song_id,
            patch_id,
            state: TailState::Draining,
            started_at_ms: now_ms,
            duration_ms: profile.effective_duration_ms().max(1),
            panic_fade_ms: self.panic_fade_ms,
            panic_started_at_ms: None,
            initial_gain: checked_gain,
            current_gain: checked_gain,
            floor_linear: db_to_linear(profile.floor_db),
            curve: profile.curve,
            wet_bus_isolated: profile.isolate_wet_bus,
        };
        self.active_tails.insert(bus_id, channel);
        self.total_started = self.total_started.saturating_add(1);
        Ok(bus_id)
    }

    fn steal_quietest_or_oldest(&mut self) -> TransitionResult<BusId> {
        let victim = self
            .active_tails
            .values()
            .min_by(|a, b| {
                a.current_gain
                    .total_cmp(&b.current_gain)
                    .then_with(|| a.started_at_ms.cmp(&b.started_at_ms))
                    .then_with(|| a.bus_id.cmp(&b.bus_id))
            })
            .map(|c| c.bus_id);
        let Some(victim_id) = victim else {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::TailCapacityExceeded,
                "尾音通道已满且无法回收旧通道",
            ));
        };
        self.active_tails.remove(&victim_id);
        self.total_stolen = self.total_stolen.saturating_add(1);
        Ok(victim_id)
    }

    pub fn update(&mut self, now_ms: u64) -> Vec<PatchId> {
        let mut finished_patches = Vec::new();
        let mut to_remove = Vec::new();
        for (bus_id, channel) in &mut self.active_tails {
            if channel.state == TailState::PanicFading {
                let p_start = match channel.panic_started_at_ms {
                    Some(ts) => ts,
                    None => now_ms,
                };
                let elapsed = now_ms.saturating_sub(p_start);
                let progress =
                    (elapsed as f64 / channel.panic_fade_ms.max(1) as f64).clamp(0.0, 1.0);
                channel.current_gain = channel.initial_gain * (1.0 - progress);
                if progress >= 1.0 || channel.current_gain <= channel.floor_linear {
                    channel.current_gain = 0.0;
                    channel.state = TailState::Finished;
                    to_remove.push(*bus_id);
                    finished_patches.push(channel.patch_id);
                }
            } else {
                let elapsed = now_ms.saturating_sub(channel.started_at_ms);
                let progress = (elapsed as f64 / channel.duration_ms.max(1) as f64).clamp(0.0, 1.0);
                let env = channel.curve.evaluate(progress);
                channel.current_gain = channel.initial_gain * env;
                if progress >= 1.0 || channel.current_gain <= channel.floor_linear {
                    channel.current_gain = 0.0;
                    channel.state = TailState::Finished;
                    to_remove.push(*bus_id);
                    finished_patches.push(channel.patch_id);
                }
            }
        }
        for bus_id in to_remove {
            self.active_tails.remove(&bus_id);
        }
        finished_patches
    }

    pub fn trigger_panic_fade_all(&mut self, now_ms: u64) -> usize {
        let mut count = 0usize;
        for channel in self.active_tails.values_mut() {
            if channel.state != TailState::Finished {
                channel.initial_gain = channel.current_gain;
                channel.state = TailState::PanicFading;
                channel.panic_started_at_ms = Some(now_ms);
                count = count.saturating_add(1);
            }
        }
        self.total_panic_killed = self.total_panic_killed.saturating_add(count as u64);
        count
    }

    pub fn has_isolated_bus_conflict(&self, incoming_patch: PatchId) -> bool {
        self.active_tails
            .values()
            .any(|t| t.patch_id == incoming_patch && !t.wet_bus_isolated)
    }

    pub fn peak_gain(&self) -> f64 {
        self.active_tails
            .values()
            .map(|c| c.current_gain)
            .fold(0.0, f64::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalRole {
    NextSong,
    PrevSong,
    EmergencySkip,
    PanicTailKill,
    ConfirmJump,
    CancelPending,
}

impl PedalRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NextSong => "下一曲",
            Self::PrevSong => "上一曲",
            Self::EmergencySkip => "紧急跳曲",
            Self::PanicTailKill => "紧急消音",
            Self::ConfirmJump => "确认跳转",
            Self::CancelPending => "取消待切",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedalConfig {
    pub pedal_id: PedalId,
    pub role: PedalRole,
    pub debounce_ms: u64,
    pub double_tap_guard_ms: u64,
    pub long_press_ms: u64,
    pub require_long_press_for_emergency: bool,
}

impl PedalConfig {
    pub fn standard(pedal_id: PedalId, role: PedalRole) -> TransitionResult<Self> {
        pedal_id.validate()?;
        let require_long = matches!(role, PedalRole::PanicTailKill);
        Ok(Self {
            pedal_id,
            role,
            debounce_ms: 45,
            double_tap_guard_ms: 280,
            long_press_ms: 650,
            require_long_press_for_emergency: require_long,
        })
    }

    pub fn validate(&self) -> TransitionResult<()> {
        self.pedal_id.validate()?;
        if self.debounce_ms > 1_000 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "踏板去抖窗口不能超过 1000 毫秒",
            ));
        }
        if self.long_press_ms < self.debounce_ms {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "长按判定阈值不能小于去抖窗口",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedalRawEventKind {
    Press,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PedalRawEvent {
    pub pedal_id: PedalId,
    pub kind: PedalRawEventKind,
    pub timestamp_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedalRejectReason {
    DebounceBounce,
    DoubleTapSuppressed,
    PostTransitionLockout,
    ShortPressIgnored,
    DuplicateState,
}

impl PedalRejectReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DebounceBounce => "机械抖动被抑制",
            Self::DoubleTapSuppressed => "误触双击被过滤",
            Self::PostTransitionLockout => "切歌保护锁拦截",
            Self::ShortPressIgnored => "紧急踏板短按忽略",
            Self::DuplicateState => "重复电平状态忽略",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedalEvalOutcome {
    Accepted(PedalRole),
    PendingHold,
    Released,
    Rejected(PedalRejectReason),
}

#[derive(Clone, Debug)]
struct PedalRuntime {
    config: PedalConfig,
    is_pressed: bool,
    last_edge_ms: Option<u64>,
    last_accepted_press_ms: Option<u64>,
    pressed_since_ms: Option<u64>,
    long_press_fired: bool,
}

#[derive(Clone, Debug)]
pub struct PedalGuard {
    pedals: BTreeMap<PedalId, PedalRuntime>,
    post_transition_lockout_ms: u64,
    lockout_until_ms: u64,
    last_event_timestamp_ms: Option<u64>,
    accepted_count: u64,
    rejected_count: u64,
}

impl PedalGuard {
    pub fn new(post_transition_lockout_ms: u64) -> Self {
        Self {
            pedals: BTreeMap::new(),
            post_transition_lockout_ms,
            lockout_until_ms: 0,
            last_event_timestamp_ms: None,
            accepted_count: 0,
            rejected_count: 0,
        }
    }

    pub fn register_pedal(&mut self, config: PedalConfig) -> TransitionResult<()> {
        config.validate()?;
        if self.pedals.contains_key(&config.pedal_id) {
            return Err(TransitionError::fatal(
                TransitionErrorCode::DuplicatePedal,
                format!("踏板 {} 已注册", config.pedal_id.0),
            ));
        }
        let id = config.pedal_id;
        self.pedals.insert(
            id,
            PedalRuntime {
                config,
                is_pressed: false,
                last_edge_ms: None,
                last_accepted_press_ms: None,
                pressed_since_ms: None,
                long_press_fired: false,
            },
        );
        Ok(())
    }

    pub fn arm_post_transition_lockout(&mut self, committed_at_ms: u64) {
        self.lockout_until_ms = committed_at_ms.saturating_add(self.post_transition_lockout_ms);
    }

    pub fn is_locked_out(&self, now_ms: u64) -> bool {
        now_ms < self.lockout_until_ms
    }

    pub fn accepted_count(&self) -> u64 {
        self.accepted_count
    }

    pub fn rejected_count(&self) -> u64 {
        self.rejected_count
    }

    pub fn process_event(&mut self, event: PedalRawEvent) -> TransitionResult<PedalEvalOutcome> {
        if let Some(prev_ts) = self.last_event_timestamp_ms
            && event.timestamp_ms < prev_ts
        {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::TimestampRegression,
                format!("踏板事件时间戳倒退：{} < {}", event.timestamp_ms, prev_ts),
            ));
        }
        self.last_event_timestamp_ms = Some(event.timestamp_ms);

        let lockout_active = event.timestamp_ms < self.lockout_until_ms;
        let Some(rt) = self.pedals.get_mut(&event.pedal_id) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::PedalNotFound,
                format!("未找到踏板 {}", event.pedal_id.0),
            ));
        };

        if let Some(last_edge) = rt.last_edge_ms
            && event.timestamp_ms.saturating_sub(last_edge) < rt.config.debounce_ms
        {
            self.rejected_count = self.rejected_count.saturating_add(1);
            return Ok(PedalEvalOutcome::Rejected(
                PedalRejectReason::DebounceBounce,
            ));
        }

        match event.kind {
            PedalRawEventKind::Press => {
                if rt.is_pressed {
                    self.rejected_count = self.rejected_count.saturating_add(1);
                    return Ok(PedalEvalOutcome::Rejected(
                        PedalRejectReason::DuplicateState,
                    ));
                }
                rt.is_pressed = true;
                rt.last_edge_ms = Some(event.timestamp_ms);
                rt.pressed_since_ms = Some(event.timestamp_ms);
                rt.long_press_fired = false;

                if lockout_active && rt.config.role != PedalRole::PanicTailKill {
                    self.rejected_count = self.rejected_count.saturating_add(1);
                    return Ok(PedalEvalOutcome::Rejected(
                        PedalRejectReason::PostTransitionLockout,
                    ));
                }
                if let Some(last_ok) = rt.last_accepted_press_ms
                    && event.timestamp_ms.saturating_sub(last_ok) < rt.config.double_tap_guard_ms
                    && rt.config.role != PedalRole::PanicTailKill
                {
                    self.rejected_count = self.rejected_count.saturating_add(1);
                    return Ok(PedalEvalOutcome::Rejected(
                        PedalRejectReason::DoubleTapSuppressed,
                    ));
                }
                if rt.config.require_long_press_for_emergency {
                    return Ok(PedalEvalOutcome::PendingHold);
                }
                rt.last_accepted_press_ms = Some(event.timestamp_ms);
                self.accepted_count = self.accepted_count.saturating_add(1);
                Ok(PedalEvalOutcome::Accepted(rt.config.role))
            }
            PedalRawEventKind::Release => {
                if !rt.is_pressed {
                    self.rejected_count = self.rejected_count.saturating_add(1);
                    return Ok(PedalEvalOutcome::Rejected(
                        PedalRejectReason::DuplicateState,
                    ));
                }
                let held_ms = rt
                    .pressed_since_ms
                    .map_or(0, |start| event.timestamp_ms.saturating_sub(start));
                let was_fired = rt.long_press_fired;
                rt.is_pressed = false;
                rt.last_edge_ms = Some(event.timestamp_ms);
                rt.pressed_since_ms = None;
                rt.long_press_fired = false;
                if rt.config.require_long_press_for_emergency && !was_fired {
                    if held_ms >= rt.config.long_press_ms {
                        rt.last_accepted_press_ms = Some(event.timestamp_ms);
                        self.accepted_count = self.accepted_count.saturating_add(1);
                        return Ok(PedalEvalOutcome::Accepted(rt.config.role));
                    }
                    self.rejected_count = self.rejected_count.saturating_add(1);
                    return Ok(PedalEvalOutcome::Rejected(
                        PedalRejectReason::ShortPressIgnored,
                    ));
                }
                Ok(PedalEvalOutcome::Released)
            }
        }
    }

    pub fn poll_long_press(&mut self, now_ms: u64) -> Vec<PedalRole> {
        let mut fired = Vec::new();
        for rt in self.pedals.values_mut() {
            if rt.is_pressed
                && rt.config.require_long_press_for_emergency
                && !rt.long_press_fired
                && let Some(start) = rt.pressed_since_ms
                && now_ms.saturating_sub(start) >= rt.config.long_press_ms
            {
                rt.long_press_fired = true;
                rt.last_accepted_press_ms = Some(now_ms);
                self.accepted_count = self.accepted_count.saturating_add(1);
                fired.push(rt.config.role);
            }
        }
        fired
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoordinatorState {
    Idle,
    PreloadingNext,
    ArmedForTransition,
    Transitioning,
    TailDraining,
    EmergencyJumping,
    SafeFallback,
    PanicMuted,
}

impl CoordinatorState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "就绪演出中",
            Self::PreloadingNext => "预加载下一曲中",
            Self::ArmedForTransition => "已武装待切歌",
            Self::Transitioning => "切歌执行中",
            Self::TailDraining => "尾音排空中",
            Self::EmergencyJumping => "紧急跳曲执行中",
            Self::SafeFallback => "安全兜底运行中",
            Self::PanicMuted => "紧急静音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionOutcomeKind {
    Committed,
    EmergencyFallback,
    Cancelled,
    PanicKilled,
}

impl TransitionOutcomeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Committed => "正常完成",
            Self::EmergencyFallback => "紧急兜底切换",
            Self::Cancelled => "已取消",
            Self::PanicKilled => "紧急消音中断",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionRecord {
    pub transition_id: TransitionId,
    pub from_song_id: Option<SongId>,
    pub to_song_id: SongId,
    pub mode: TransitionMode,
    pub outcome: TransitionOutcomeKind,
    pub started_at_ms: u64,
    pub finished_at_ms: u64,
    pub kept_tail: bool,
    pub emergency: bool,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoordinatorConfig {
    pub sample_rate_hz: u32,
    pub lookahead_depth: usize,
    pub preload_bytes_per_tick: u64,
    pub warmup_steps_per_tick: u32,
    pub history_limit: usize,
    pub allow_fallback_on_emergency: bool,
}

impl CoordinatorConfig {
    pub fn default_live() -> Self {
        Self {
            sample_rate_hz: 48_000,
            lookahead_depth: 2,
            preload_bytes_per_tick: 1_048_576,
            warmup_steps_per_tick: 2,
            history_limit: 64,
            allow_fallback_on_emergency: true,
        }
    }

    pub fn validate(&self) -> TransitionResult<()> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.lookahead_depth == 0 || self.lookahead_depth > 8 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "预加载前瞻曲目深度必须在 1 到 8 之间",
            ));
        }
        if self.history_limit == 0 {
            return Err(TransitionError::fatal(
                TransitionErrorCode::InvalidConfiguration,
                "切歌历史记录上限必须大于零",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HealthReport {
    pub state: CoordinatorState,
    pub current_song_index: usize,
    pub active_patch_id: PatchId,
    pub next_song_ready: bool,
    pub active_tail_count: usize,
    pub memory_used_bytes: u64,
    pub memory_limit_bytes: u64,
    pub preload_hit_rate_percent: f64,
    pub pedal_rejected_count: u64,
    pub underrun_risk_score: u8,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TransitionCoordinator {
    config: CoordinatorConfig,
    setlist: SetlistCatalog,
    preload: PreloadEngine,
    tails: TailRemainEngine,
    pedals: PedalGuard,
    state: CoordinatorState,
    current_index: usize,
    active_patch_id: PatchId,
    armed_target_index: Option<usize>,
    armed_trigger_at_ms: Option<u64>,
    next_transition_id: u64,
    history: Vec<TransitionRecord>,
    last_tick_ms: u64,
}

impl TransitionCoordinator {
    pub fn bootstrap(
        config: CoordinatorConfig,
        setlist: SetlistCatalog,
        preload: PreloadEngine,
        tails: TailRemainEngine,
        pedals: PedalGuard,
        now_ms: u64,
    ) -> TransitionResult<Self> {
        config.validate()?;
        if setlist.is_empty() {
            return Err(TransitionError::fatal(
                TransitionErrorCode::SetlistEmpty,
                "启动演出现场协调器时歌单不能为空",
            ));
        }
        let Some(first_song) = setlist.song_at(0) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::SetlistEmpty,
                "无法读取歌单首曲",
            ));
        };
        let initial_patch = first_song.primary_patch_id;
        let mut coord = Self {
            config,
            setlist,
            preload,
            tails,
            pedals,
            state: CoordinatorState::Idle,
            current_index: 0,
            active_patch_id: initial_patch,
            armed_target_index: None,
            armed_trigger_at_ms: None,
            next_transition_id: 1,
            history: Vec::new(),
            last_tick_ms: now_ms,
        };
        coord.preload_initial_and_lookahead(now_ms)?;
        Ok(coord)
    }

    fn preload_initial_and_lookahead(&mut self, now_ms: u64) -> TransitionResult<()> {
        if let Some(fallback_id) = self.setlist.fallback_patch() {
            let _ =
                self.preload
                    .request_preload(fallback_id, PreloadPriority::FallbackPinned, now_ms);
        }
        self.preload.request_preload(
            self.active_patch_id,
            PreloadPriority::CriticalActive,
            now_ms,
        )?;
        let mut guard = 0usize;
        while !self.preload.is_patch_ready(self.active_patch_id) && guard < 128 {
            let _ = self.preload.advance_loads(
                self.config.preload_bytes_per_tick,
                self.config.warmup_steps_per_tick,
                now_ms,
            );
            guard = guard.saturating_add(1);
        }
        self.preload.mark_active(self.active_patch_id, now_ms)?;
        self.schedule_lookahead(now_ms);
        Ok(())
    }

    pub fn schedule_lookahead(&mut self, now_ms: u64) {
        let songs: Vec<(usize, Vec<PatchId>)> = self
            .setlist
            .lookahead_songs(self.current_index, self.config.lookahead_depth)
            .into_iter()
            .enumerate()
            .map(|(offset, song)| (offset, song.all_patch_ids().into_iter().collect()))
            .collect();
        let mut queued_any = false;
        for (offset, patch_ids) in songs {
            let priority = if offset == 0 {
                PreloadPriority::NextSong
            } else {
                PreloadPriority::LookaheadSong
            };
            for patch_id in patch_ids {
                if let Ok(state) = self.preload.request_preload(patch_id, priority, now_ms)
                    && !state.is_swappable()
                {
                    queued_any = true;
                }
            }
        }
        if queued_any && self.state == CoordinatorState::Idle {
            self.state = CoordinatorState::PreloadingNext;
        }
    }

    pub fn state(&self) -> CoordinatorState {
        self.state
    }

    pub fn current_index(&self) -> usize {
        self.current_index
    }

    pub fn active_patch_id(&self) -> PatchId {
        self.active_patch_id
    }

    pub fn current_song(&self) -> Option<&SongEntry> {
        self.setlist.song_at(self.current_index)
    }

    pub fn next_song(&self) -> Option<&SongEntry> {
        self.setlist.next_song_after(self.current_index)
    }

    pub fn setlist(&self) -> &SetlistCatalog {
        &self.setlist
    }

    pub fn preload_engine(&self) -> &PreloadEngine {
        &self.preload
    }

    pub fn tail_engine(&self) -> &TailRemainEngine {
        &self.tails
    }

    pub fn pedal_guard(&self) -> &PedalGuard {
        &self.pedals
    }

    pub fn history(&self) -> &[TransitionRecord] {
        &self.history
    }

    pub fn register_pedal(&mut self, config: PedalConfig) -> TransitionResult<()> {
        self.pedals.register_pedal(config)
    }

    pub fn is_next_song_ready(&self) -> bool {
        let Some(next_song) = self.setlist.next_song_after(self.current_index) else {
            return false;
        };
        next_song
            .all_patch_ids()
            .into_iter()
            .all(|pid| self.preload.is_patch_ready(pid))
    }

    pub fn tick(&mut self, now_ms: u64) -> TransitionResult<Vec<PedalRole>> {
        if now_ms < self.last_tick_ms {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::TimestampRegression,
                format!("协调器时钟倒退：{} < {}", now_ms, self.last_tick_ms),
            ));
        }
        self.last_tick_ms = now_ms;

        let _ = self.preload.advance_loads(
            self.config.preload_bytes_per_tick,
            self.config.warmup_steps_per_tick,
            now_ms,
        );

        let finished_patches = self.tails.update(now_ms);
        for patch_id in finished_patches {
            let _ = self.preload.release_tail_drain(patch_id, now_ms);
        }

        let long_press_roles = self.pedals.poll_long_press(now_ms);
        for role in &long_press_roles {
            if *role == PedalRole::PanicTailKill {
                self.trigger_panic_mute(now_ms);
            }
        }

        if let (Some(target_idx), Some(trigger_at)) =
            (self.armed_target_index, self.armed_trigger_at_ms)
            && now_ms >= trigger_at
        {
            self.armed_target_index = None;
            self.armed_trigger_at_ms = None;
            let _ = self.commit_transition_to(target_idx, false, now_ms)?;
        }

        if self.state == CoordinatorState::PreloadingNext && self.is_next_song_ready() {
            self.state = CoordinatorState::Idle;
        }
        if self.state == CoordinatorState::TailDraining && self.tails.active_count() == 0 {
            self.state = CoordinatorState::Idle;
        }
        if self.state == CoordinatorState::PanicMuted && self.tails.active_count() == 0 {
            self.state = CoordinatorState::Idle;
        }

        Ok(long_press_roles)
    }

    pub fn handle_pedal_event(
        &mut self,
        event: PedalRawEvent,
    ) -> TransitionResult<PedalEvalOutcome> {
        let outcome = self.pedals.process_event(event)?;
        if let PedalEvalOutcome::Accepted(role) = outcome {
            match role {
                PedalRole::NextSong => {
                    if self.current_index.saturating_add(1) < self.setlist.len() {
                        let _ = self.transition_next(event.timestamp_ms)?;
                    }
                }
                PedalRole::PrevSong => {
                    if self.current_index > 0 {
                        let _ = self.commit_transition_to(
                            self.current_index - 1,
                            false,
                            event.timestamp_ms,
                        )?;
                    }
                }
                PedalRole::EmergencySkip => {
                    if self.current_index.saturating_add(1) < self.setlist.len() {
                        let _ =
                            self.emergency_jump_to(self.current_index + 1, event.timestamp_ms)?;
                    }
                }
                PedalRole::PanicTailKill => {
                    self.trigger_panic_mute(event.timestamp_ms);
                }
                PedalRole::ConfirmJump => {
                    if let Some(target_idx) = self.armed_target_index.take() {
                        self.armed_trigger_at_ms = None;
                        let _ = self.commit_transition_to(target_idx, false, event.timestamp_ms)?;
                    }
                }
                PedalRole::CancelPending => {
                    self.cancel_armed_transition(event.timestamp_ms);
                }
            }
        }
        Ok(outcome)
    }

    pub fn arm_transition_to(
        &mut self,
        target_index: usize,
        trigger_at_ms: u64,
        now_ms: u64,
    ) -> TransitionResult<()> {
        let Some(target_song) = self.setlist.song_at(target_index) else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::IndexOutOfBounds,
                format!("待切歌目标索引 {} 越界", target_index),
            ));
        };
        if target_index == self.current_index {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::InvalidStateTransition,
                "不能武装切换到当前正在演奏的曲目",
            ));
        }
        let target_patch = target_song.primary_patch_id;
        let _ = self
            .preload
            .request_preload(target_patch, PreloadPriority::NextSong, now_ms)?;
        self.armed_target_index = Some(target_index);
        self.armed_trigger_at_ms = Some(trigger_at_ms);
        self.state = CoordinatorState::ArmedForTransition;
        Ok(())
    }

    pub fn cancel_armed_transition(&mut self, now_ms: u64) -> bool {
        let Some(target_idx) = self.armed_target_index.take() else {
            return false;
        };
        self.armed_trigger_at_ms = None;
        if let Some(song) = self.setlist.song_at(target_idx) {
            let from_id = self.setlist.song_at(self.current_index).map(|s| s.id);
            let to_id = song.id;
            let mode = song.transition_mode;
            let tx_id = self.allocate_transition_id();
            self.push_record(TransitionRecord {
                transition_id: tx_id,
                from_song_id: from_id,
                to_song_id: to_id,
                mode,
                outcome: TransitionOutcomeKind::Cancelled,
                started_at_ms: now_ms,
                finished_at_ms: now_ms,
                kept_tail: false,
                emergency: false,
                note: String::from("已取消待执行切歌"),
            });
        }
        self.state = CoordinatorState::Idle;
        true
    }

    pub fn transition_next(&mut self, now_ms: u64) -> TransitionResult<TransitionRecord> {
        let target = self.current_index.saturating_add(1);
        if target >= self.setlist.len() {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::IndexOutOfBounds,
                "已到达歌单末尾，无下一曲可切换",
            ));
        }
        self.commit_transition_to(target, false, now_ms)
    }

    pub fn emergency_jump_to(
        &mut self,
        target_index: usize,
        now_ms: u64,
    ) -> TransitionResult<TransitionRecord> {
        if target_index >= self.setlist.len() {
            return Err(TransitionError::fatal(
                TransitionErrorCode::EmergencyTargetInvalid,
                format!("紧急跳曲目标索引 {} 超出歌单范围", target_index),
            ));
        }
        self.state = CoordinatorState::EmergencyJumping;
        self.commit_transition_to(target_index, true, now_ms)
    }

    pub fn commit_transition_to(
        &mut self,
        target_index: usize,
        emergency: bool,
        now_ms: u64,
    ) -> TransitionResult<TransitionRecord> {
        if self.state == CoordinatorState::PanicMuted && !emergency {
            return Err(TransitionError::recoverable(
                TransitionErrorCode::PanicActive,
                "紧急静音尚未解除，禁止普通切歌",
            ));
        }
        let Some(target_song) = self.setlist.song_at(target_index).cloned() else {
            return Err(TransitionError::fatal(
                TransitionErrorCode::IndexOutOfBounds,
                format!("目标曲目索引 {} 越界", target_index),
            ));
        };
        let current_song = self.setlist.song_at(self.current_index).cloned();
        let target_patch = target_song.primary_patch_id;

        let mut outcome_kind = TransitionOutcomeKind::Committed;
        let mut chosen_patch = target_patch;
        let mut note = String::from("无缝切歌完成");

        if !self.preload.is_patch_ready(target_patch) {
            if emergency {
                let _ = self.preload.request_preload(
                    target_patch,
                    PreloadPriority::EmergencyFastTrack,
                    now_ms,
                );
                if self.config.allow_fallback_on_emergency
                    && let Some(fallback_id) = self.setlist.fallback_patch()
                    && self.preload.is_patch_ready(fallback_id)
                {
                    chosen_patch = fallback_id;
                    outcome_kind = TransitionOutcomeKind::EmergencyFallback;
                    note = String::from("目标音色未就绪，已切换至安全兜底音色");
                } else {
                    return Err(TransitionError::recoverable(
                        TransitionErrorCode::FallbackUnavailable,
                        "目标音色未就绪且无可用安全兜底音色",
                    ));
                }
            } else {
                return Err(TransitionError::recoverable(
                    TransitionErrorCode::SlotNotReady,
                    format!("目标曲目《{}》主音色尚未预热就绪", target_song.title),
                ));
            }
        }

        let keep_tail = current_song
            .as_ref()
            .is_some_and(|s| s.transition_mode.keeps_tail())
            && !emergency;
        let mut kept_tail = false;
        if keep_tail && let Some(outgoing) = &current_song {
            let _ = self.tails.start_tail(
                outgoing.id,
                self.active_patch_id,
                &outgoing.tail_profile,
                1.0,
                now_ms,
            )?;
            kept_tail = true;
        }

        self.preload.mark_active(chosen_patch, now_ms)?;
        self.active_patch_id = chosen_patch;
        self.current_index = target_index;
        self.armed_target_index = None;
        self.armed_trigger_at_ms = None;
        self.pedals.arm_post_transition_lockout(now_ms);
        self.state = if outcome_kind == TransitionOutcomeKind::EmergencyFallback {
            CoordinatorState::SafeFallback
        } else if kept_tail {
            CoordinatorState::TailDraining
        } else {
            CoordinatorState::Idle
        };

        self.schedule_lookahead(now_ms);

        let record = TransitionRecord {
            transition_id: self.allocate_transition_id(),
            from_song_id: current_song.map(|s| s.id),
            to_song_id: target_song.id,
            mode: if emergency {
                TransitionMode::ImmediateCut
            } else {
                target_song.transition_mode
            },
            outcome: outcome_kind,
            started_at_ms: now_ms,
            finished_at_ms: now_ms,
            kept_tail,
            emergency,
            note,
        };
        self.push_record(record.clone());
        Ok(record)
    }

    pub fn trigger_panic_mute(&mut self, now_ms: u64) -> usize {
        self.armed_target_index = None;
        self.armed_trigger_at_ms = None;
        let killed = self.tails.trigger_panic_fade_all(now_ms);
        self.state = CoordinatorState::PanicMuted;
        if let Some(song_id) = self.setlist.song_at(self.current_index).map(|s| s.id) {
            let tx_id = self.allocate_transition_id();
            self.push_record(TransitionRecord {
                transition_id: tx_id,
                from_song_id: Some(song_id),
                to_song_id: song_id,
                mode: TransitionMode::ImmediateCut,
                outcome: TransitionOutcomeKind::PanicKilled,
                started_at_ms: now_ms,
                finished_at_ms: now_ms,
                kept_tail: false,
                emergency: true,
                note: format!("紧急消音触发，淡出 {killed} 条尾音总线"),
            });
        }
        killed
    }

    pub fn health_report(&self) -> HealthReport {
        let mut diagnostics_zh = Vec::new();
        let next_ready = self.is_next_song_ready();
        let mut risk: u8 = 0;

        if self.setlist.next_song_after(self.current_index).is_some() && !next_ready {
            risk = risk.saturating_add(40);
            diagnostics_zh.push(String::from("下一曲音色尚未全部预加载就绪"));
        }
        if self.preload.is_over_soft_watermark() {
            risk = risk.saturating_add(25);
            diagnostics_zh.push(String::from("预加载内存已超过软水位，建议注意冗余音色"));
        }
        if self.tails.active_count() >= 3 {
            risk = risk.saturating_add(15);
            diagnostics_zh.push(String::from("当前并行衰减的尾音总线较多"));
        }
        if self.state == CoordinatorState::SafeFallback {
            risk = risk.saturating_add(30);
            diagnostics_zh.push(String::from("系统正运行于安全兜底音色"));
        }
        if self.state == CoordinatorState::PanicMuted {
            diagnostics_zh.push(String::from("当前处于紧急静音保护状态"));
        }
        if diagnostics_zh.is_empty() {
            diagnostics_zh.push(String::from("演出切歌与尾音保持链路健康"));
        }

        HealthReport {
            state: self.state,
            current_song_index: self.current_index,
            active_patch_id: self.active_patch_id,
            next_song_ready: next_ready,
            active_tail_count: self.tails.active_count(),
            memory_used_bytes: self.preload.used_bytes(),
            memory_limit_bytes: self.preload.budget().effective_preload_limit(),
            preload_hit_rate_percent: self.preload.stats().hit_rate_percent(),
            pedal_rejected_count: self.pedals.rejected_count(),
            underrun_risk_score: risk.min(100),
            diagnostics_zh,
        }
    }

    pub fn build_telemetry_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(String::from("state"), String::from(self.state.label_zh()));
        map.insert(
            String::from("current_index"),
            self.current_index.to_string(),
        );
        map.insert(String::from("setlist_len"), self.setlist.len().to_string());
        map.insert(
            String::from("active_patch_id"),
            self.active_patch_id.0.to_string(),
        );
        map.insert(
            String::from("next_ready"),
            self.is_next_song_ready().to_string(),
        );
        map.insert(
            String::from("active_tails"),
            self.tails.active_count().to_string(),
        );
        map.insert(
            String::from("memory_used_bytes"),
            self.preload.used_bytes().to_string(),
        );
        map.insert(
            String::from("memory_limit_bytes"),
            self.preload.budget().effective_preload_limit().to_string(),
        );
        map.insert(
            String::from("preload_cache_hits"),
            self.preload.stats().cache_hits.to_string(),
        );
        map.insert(
            String::from("preload_cache_misses"),
            self.preload.stats().cache_misses.to_string(),
        );
        map.insert(
            String::from("pedal_accepted"),
            self.pedals.accepted_count().to_string(),
        );
        map.insert(
            String::from("pedal_rejected"),
            self.pedals.rejected_count().to_string(),
        );
        map.insert(
            String::from("history_count"),
            self.history.len().to_string(),
        );
        map
    }

    fn allocate_transition_id(&mut self) -> TransitionId {
        let id = TransitionId(self.next_transition_id);
        self.next_transition_id = self.next_transition_id.saturating_add(1);
        id
    }

    fn push_record(&mut self, record: TransitionRecord) {
        self.history.push(record);
        if self.history.len() > self.config.history_limit {
            let overflow = self.history.len() - self.config.history_limit;
            self.history.drain(0..overflow);
        }
    }
}

pub fn export_summary_lines(report: &HealthReport) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("状态：{}", report.state.label_zh()));
    lines.push(format!("当前曲目索引：{}", report.current_song_index));
    lines.push(format!("当前激活音色：{}", report.active_patch_id.0));
    lines.push(format!(
        "下一曲预加载就绪：{}",
        if report.next_song_ready { "是" } else { "否" }
    ));
    lines.push(format!("活跃尾音通道：{}", report.active_tail_count));
    lines.push(format!(
        "预加载内存：{}/{} 字节",
        report.memory_used_bytes, report.memory_limit_bytes
    ));
    lines.push(format!(
        "预加载命中率：{:.1}%",
        report.preload_hit_rate_percent
    ));
    lines.push(format!("踏板误触拦截次数：{}", report.pedal_rejected_count));
    lines.push(format!("断音风险评分：{}/100", report.underrun_risk_score));
    for diag in &report.diagnostics_zh {
        lines.push(format!("诊断：{diag}"));
    }
    lines
}

#[cfg(test)]
mod tests;
