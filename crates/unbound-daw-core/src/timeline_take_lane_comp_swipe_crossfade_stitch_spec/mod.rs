use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MANIFEST_HEADER: &str = "TAKE_COMP_SWIPE_MANIFEST_V1";
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_CHANNELS: u16 = 64;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_MAX_LANES: usize = 128;
const DEFAULT_MAX_CLIPS_PER_LANE: usize = 2048;
const DEFAULT_MAX_SWIPE_REGIONS: usize = 4096;
const DEFAULT_MAX_VERSIONS: usize = 256;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;
const DEFAULT_MIN_SWIPE_SAMPLES: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompStitchErrorKind {
    InvalidConfig,
    InvalidId,
    EmptyName,
    DuplicateId,
    NotFound,
    InvalidRange,
    OutOfBounds,
    OverlapConflict,
    SampleRateMismatch,
    ChannelCountMismatch,
    InsufficientHandle,
    FrozenSession,
    UndoStackEmpty,
    RedoStackEmpty,
    ChecksumMismatch,
    CorruptedSnapshot,
    InvariantViolation,
    LimitExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompStitchError {
    pub kind: CompStitchErrorKind,
    pub message: String,
}

impl CompStitchError {
    pub fn new(kind: CompStitchErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn kind(&self) -> CompStitchErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for CompStitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for CompStitchError {}

pub type CompResult<T> = Result<T, CompStitchError>;

fn err(kind: CompStitchErrorKind, message: impl Into<String>) -> CompStitchError {
    CompStitchError::new(kind, message)
}

fn validate_non_empty_name(raw: &str, label: &str) -> CompResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(err(
            CompStitchErrorKind::EmptyName,
            format!("{label}不能为空"),
        ));
    }
    if trimmed.chars().count() > 160 {
        return Err(err(
            CompStitchErrorKind::InvalidConfig,
            format!("{label}长度不能超过 160 个字符"),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_gain_db(gain_db: f64, label: &str) -> CompResult<f64> {
    if !gain_db.is_finite() {
        return Err(err(
            CompStitchErrorKind::InvalidConfig,
            format!("{label}必须为有限数值"),
        ));
    }
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(err(
            CompStitchErrorKind::InvalidConfig,
            format!(
                "{label}超出允许范围 [{MIN_GAIN_DB} dB, {MAX_GAIN_DB} dB]，当前值 {gain_db:.2} dB"
            ),
        ));
    }
    Ok(gain_db)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SwipeRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompVersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CrossfadeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FlattenReceiptId(pub u64);

fn ensure_nonzero_id(value: u64, label: &str) -> CompResult<u64> {
    if value == 0 {
        return Err(err(
            CompStitchErrorKind::InvalidId,
            format!("{label}不能为 0"),
        ));
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SamplePos(pub u64);

impl SamplePos {
    pub fn value(self) -> u64 {
        self.0
    }

    pub fn saturating_add(self, delta: u64) -> Self {
        Self(self.0.saturating_add(delta))
    }

    pub fn saturating_sub(self, delta: u64) -> Self {
        Self(self.0.saturating_sub(delta))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRange {
    pub start: SamplePos,
    pub end: SamplePos,
}

impl SampleRange {
    pub fn new(start: u64, end: u64) -> CompResult<Self> {
        if end <= start {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                format!("采样区间无效：结束位置 {end} 必须大于起始位置 {start}"),
            ));
        }
        Ok(Self {
            start: SamplePos(start),
            end: SamplePos(end),
        })
    }

    pub fn from_pos(start: SamplePos, end: SamplePos) -> CompResult<Self> {
        Self::new(start.0, end.0)
    }

    pub fn len(self) -> u64 {
        self.end.0.saturating_sub(self.start.0)
    }

    pub fn is_empty(self) -> bool {
        self.end.0 <= self.start.0
    }

    pub fn contains(self, pos: SamplePos) -> bool {
        pos.0 >= self.start.0 && pos.0 < self.end.0
    }

    pub fn contains_range(self, other: Self) -> bool {
        other.start.0 >= self.start.0 && other.end.0 <= self.end.0
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end.0 && other.start.0 < self.end.0
    }

    pub fn touches(self, other: Self) -> bool {
        self.end.0 == other.start.0 || other.end.0 == self.start.0
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let s = self.start.0.max(other.start.0);
        let e = self.end.0.min(other.end.0);
        if e > s {
            Some(Self {
                start: SamplePos(s),
                end: SamplePos(e),
            })
        } else {
            None
        }
    }

    pub fn union_span(self, other: Self) -> Self {
        Self {
            start: SamplePos(self.start.0.min(other.start.0)),
            end: SamplePos(self.end.0.max(other.end.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeBaseConfig {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bpm: f64,
    pub ppq: u32,
}

impl Default for TimeBaseConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            channel_count: 1,
            bpm: 120.0,
            ppq: 960,
        }
    }
}

impl TimeBaseConfig {
    pub fn validate(&self) -> CompResult<()> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "采样率超出允许范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz，当前值 {} Hz",
                    self.sample_rate_hz
                ),
            ));
        }
        if self.channel_count == 0 || self.channel_count > MAX_CHANNELS {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "声道数超出允许范围 [1, {MAX_CHANNELS}]，当前值 {}",
                    self.channel_count
                ),
            ));
        }
        if !self.bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&self.bpm) {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "速度 BPM 超出允许范围 [{MIN_BPM}, {MAX_BPM}]，当前值 {}",
                    self.bpm
                ),
            ));
        }
        if self.ppq == 0 || self.ppq > 15_360 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!("PPQ 分辨率无效，当前值 {}", self.ppq),
            ));
        }
        Ok(())
    }

    pub fn ms_to_samples(&self, ms: f64) -> CompResult<u64> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!("毫秒时长必须为非负有限数值，当前值 {ms}"),
            ));
        }
        let samples = (ms * self.sample_rate_hz as f64 / 1000.0).round();
        if !samples.is_finite() || samples < 0.0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "毫秒转采样点计算结果溢出",
            ));
        }
        Ok(samples as u64)
    }

    pub fn samples_to_ms(&self, samples: u64) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        samples as f64 * 1000.0 / self.sample_rate_hz as f64
    }

    pub fn ticks_to_samples(&self, ticks: u64) -> u64 {
        if self.ppq == 0 || self.bpm <= 0.0 {
            return 0;
        }
        let beats = ticks as f64 / self.ppq as f64;
        let seconds = beats * 60.0 / self.bpm;
        (seconds * self.sample_rate_hz as f64).round().max(0.0) as u64
    }

    pub fn samples_to_ticks(&self, samples: u64) -> u64 {
        if self.sample_rate_hz == 0 || self.bpm <= 0.0 {
            return 0;
        }
        let seconds = samples as f64 / self.sample_rate_hz as f64;
        let beats = seconds * self.bpm / 60.0;
        (beats * self.ppq as f64).round().max(0.0) as u64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSourceAsset {
    pub id: AudioSourceId,
    pub name: String,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub peak_db: f64,
    pub content_hash_fnv64: u64,
}

impl AudioSourceAsset {
    pub fn new(
        id: AudioSourceId,
        name: impl Into<String>,
        total_frames: u64,
        sample_rate_hz: u32,
        channel_count: u16,
        peak_db: f64,
        content_hash_fnv64: u64,
    ) -> CompResult<Self> {
        ensure_nonzero_id(id.0, "音频素材标识")?;
        let name = validate_non_empty_name(&name.into(), "音频素材名称")?;
        if total_frames == 0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "音频素材总帧数必须大于 0",
            ));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!("音频素材采样率无效：{sample_rate_hz} Hz"),
            ));
        }
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!("音频素材声道数无效：{channel_count}"),
            ));
        }
        if !peak_db.is_finite() {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "音频素材峰值电平必须为有限数值",
            ));
        }
        Ok(Self {
            id,
            name,
            total_frames,
            sample_rate_hz,
            channel_count,
            peak_db,
            content_hash_fnv64,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClip {
    pub id: TakeClipId,
    pub lane_id: TakeLaneId,
    pub source_id: AudioSourceId,
    pub timeline_range: SampleRange,
    pub source_offset_frames: u64,
    pub gain_db: f64,
    pub invert_phase: bool,
    pub muted: bool,
    pub locked: bool,
}

impl TakeClip {
    pub fn validate_against_source(&self, source: &AudioSourceAsset) -> CompResult<()> {
        ensure_nonzero_id(self.id.0, "录音片段标识")?;
        ensure_nonzero_id(self.lane_id.0, "录轨标识")?;
        if self.source_id != source.id {
            return Err(err(
                CompStitchErrorKind::NotFound,
                format!(
                    "录音片段 {} 引用的素材 {} 与传入素材 {} 不匹配",
                    self.id.0, self.source_id.0, source.id.0
                ),
            ));
        }
        validate_gain_db(self.gain_db, "片段增益")?;
        if self.timeline_range.is_empty() {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                format!("录音片段 {} 的时间轴区间为空", self.id.0),
            ));
        }
        let required_end = self
            .source_offset_frames
            .checked_add(self.timeline_range.len())
            .ok_or_else(|| {
                err(
                    CompStitchErrorKind::OutOfBounds,
                    format!("录音片段 {} 的素材读取范围发生溢出", self.id.0),
                )
            })?;
        if required_end > source.total_frames {
            return Err(err(
                CompStitchErrorKind::OutOfBounds,
                format!(
                    "录音片段 {} 读取越界：需求结束帧 {required_end} 超过素材总帧数 {}",
                    self.id.0, source.total_frames
                ),
            ));
        }
        Ok(())
    }

    pub fn pre_handle_frames_at(&self, pos: SamplePos) -> u64 {
        let clamped_pos = pos
            .0
            .clamp(self.timeline_range.start.0, self.timeline_range.end.0);
        let delta_from_clip_start = clamped_pos.saturating_sub(self.timeline_range.start.0);
        self.source_offset_frames
            .saturating_add(delta_from_clip_start)
    }

    pub fn post_handle_frames_at(&self, pos: SamplePos, source_total_frames: u64) -> u64 {
        let clamped_pos = pos
            .0
            .clamp(self.timeline_range.start.0, self.timeline_range.end.0);
        let delta_from_clip_start = clamped_pos.saturating_sub(self.timeline_range.start.0);
        let source_pos = self
            .source_offset_frames
            .saturating_add(delta_from_clip_start);
        source_total_frames.saturating_sub(source_pos)
    }

    pub fn source_frame_at(&self, pos: SamplePos) -> Option<u64> {
        if !self.timeline_range.contains(pos) {
            return None;
        }
        let rel = pos.0 - self.timeline_range.start.0;
        self.source_offset_frames.checked_add(rel)
    }

    pub fn source_frame_extended(&self, pos: SamplePos, source_total_frames: u64) -> Option<u64> {
        let signed_rel = pos.0 as i128 - self.timeline_range.start.0 as i128;
        let source_pos = self.source_offset_frames as i128 + signed_rel;
        if source_pos < 0 || source_pos >= source_total_frames as i128 {
            return None;
        }
        Some(source_pos as u64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLane {
    pub id: TakeLaneId,
    pub name: String,
    pub order_index: u32,
    pub color_tag: u32,
    pub muted: bool,
    pub solo: bool,
    pub visible: bool,
    pub clips: BTreeMap<TakeClipId, TakeClip>,
}

impl TakeLane {
    pub fn new(
        id: TakeLaneId,
        name: impl Into<String>,
        order_index: u32,
        color_tag: u32,
    ) -> CompResult<Self> {
        ensure_nonzero_id(id.0, "录轨标识")?;
        let name = validate_non_empty_name(&name.into(), "录轨名称")?;
        Ok(Self {
            id,
            name,
            order_index,
            color_tag,
            muted: false,
            solo: false,
            visible: true,
            clips: BTreeMap::new(),
        })
    }

    pub fn insert_clip(&mut self, clip: TakeClip, source: &AudioSourceAsset) -> CompResult<()> {
        if clip.lane_id != self.id {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "录音片段 {} 属于录轨 {}，无法插入录轨 {}",
                    clip.id.0, clip.lane_id.0, self.id.0
                ),
            ));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(err(
                CompStitchErrorKind::DuplicateId,
                format!("录轨 {} 已存在标识为 {} 的录音片段", self.id.0, clip.id.0),
            ));
        }
        clip.validate_against_source(source)?;
        for existing in self.clips.values() {
            if existing.timeline_range.overlaps(clip.timeline_range) {
                return Err(err(
                    CompStitchErrorKind::OverlapConflict,
                    format!(
                        "录音片段 {} 与同轨现有片段 {} 时间范围重叠",
                        clip.id.0, existing.id.0
                    ),
                ));
            }
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn clip_at(&self, pos: SamplePos) -> Option<&TakeClip> {
        self.clips.values().find(|c| c.timeline_range.contains(pos))
    }

    pub fn clip_covering_boundary_left(&self, boundary: SamplePos) -> Option<&TakeClip> {
        if boundary.0 == 0 {
            return None;
        }
        let probe = SamplePos(boundary.0 - 1);
        self.clip_at(probe)
    }

    pub fn clip_covering_boundary_right(&self, boundary: SamplePos) -> Option<&TakeClip> {
        self.clip_at(boundary)
    }

    pub fn clips_in_range(&self, range: SampleRange) -> Vec<&TakeClip> {
        let mut out: Vec<&TakeClip> = self
            .clips
            .values()
            .filter(|c| c.timeline_range.overlaps(range))
            .collect();
        out.sort_by_key(|c| (c.timeline_range.start.0, c.id.0));
        out
    }

    pub fn has_overlapping_clips(&self) -> bool {
        let mut sorted: Vec<SampleRange> = self.clips.values().map(|c| c.timeline_range).collect();
        sorted.sort_by_key(|r| (r.start.0, r.end.0));
        for pair in sorted.windows(2) {
            if pair[0].end.0 > pair[1].start.0 {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwipeRegion {
    pub id: SwipeRegionId,
    pub lane_id: TakeLaneId,
    pub range: SampleRange,
    pub gain_trim_db: f64,
    pub label: String,
    pub locked: bool,
}

impl SwipeRegion {
    pub fn new(
        id: SwipeRegionId,
        lane_id: TakeLaneId,
        range: SampleRange,
        gain_trim_db: f64,
        label: impl Into<String>,
        locked: bool,
    ) -> CompResult<Self> {
        ensure_nonzero_id(id.0, "划选区间标识")?;
        ensure_nonzero_id(lane_id.0, "录轨标识")?;
        if range.is_empty() {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                "划选区间长度必须大于 0",
            ));
        }
        validate_gain_db(gain_trim_db, "划选区间电平微调")?;
        let label_str = label.into().trim().to_string();
        if label_str.chars().count() > 120 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "划选区间标签长度不能超过 120 个字符",
            ));
        }
        Ok(Self {
            id,
            lane_id,
            range,
            gain_trim_db,
            label: label_str,
            locked,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeBoundarySnapMode {
    FreeSample,
    GridTick { subdivision_ticks: u64 },
    ZeroCrossing { search_window_samples: u64 },
    TransientHint { max_offset_samples: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeGapPolicy {
    AllowSilence,
    ExtendLeft,
    ExtendRight,
    FillFromLane(TakeLaneId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerSinCos,
    EqualGain,
    SCurveHann,
    Logarithmic,
    Exponential,
    ConstantPowerPoly,
}

impl CrossfadeCurve {
    pub fn eval_gains(self, t_raw: f64) -> (f64, f64) {
        let t = t_raw.clamp(0.0, 1.0);
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPowerSinCos => {
                let angle = t * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::EqualGain => {
                let fade_out = (1.0 - t).powf(0.5);
                let fade_in = t.powf(0.5);
                (fade_out, fade_in)
            }
            Self::SCurveHann => {
                let fade_in = 0.5 * (1.0 - (std::f64::consts::PI * t).cos());
                (1.0 - fade_in, fade_in)
            }
            Self::Logarithmic => {
                let k = 9.0;
                let fade_in = (1.0 + k * t).ln() / (1.0 + k).ln();
                let fade_out = (1.0 + k * (1.0 - t)).ln() / (1.0 + k).ln();
                (fade_out, fade_in)
            }
            Self::Exponential => {
                let fade_out = (1.0 - t) * (1.0 - t);
                let fade_in = t * t;
                (fade_out, fade_in)
            }
            Self::ConstantPowerPoly => {
                let s = t * t * (3.0 - 2.0 * t);
                ((1.0 - s).sqrt(), s.sqrt())
            }
        }
    }

    pub fn eval_fade_in(self, t_raw: f64) -> f64 {
        self.eval_gains(t_raw).1
    }

    pub fn eval_fade_out(self, t_raw: f64) -> f64 {
        self.eval_gains(t_raw).0
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::EqualPowerSinCos => "equal_power_sin_cos",
            Self::EqualGain => "equal_gain",
            Self::SCurveHann => "s_curve_hann",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::ConstantPowerPoly => "constant_power_poly",
        }
    }

    pub fn from_code(code: &str) -> CompResult<Self> {
        match code {
            "linear" => Ok(Self::Linear),
            "equal_power_sin_cos" => Ok(Self::EqualPowerSinCos),
            "equal_gain" => Ok(Self::EqualGain),
            "s_curve_hann" => Ok(Self::SCurveHann),
            "logarithmic" => Ok(Self::Logarithmic),
            "exponential" => Ok(Self::Exponential),
            "constant_power_poly" => Ok(Self::ConstantPowerPoly),
            _ => Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                format!("无法识别交叉淡变曲线编码：{code}"),
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPowerSinCos => "等功率正余弦",
            Self::EqualGain => "等增益平方根",
            Self::SCurveHann => "汉宁 S 曲线",
            Self::Logarithmic => "对数曲线",
            Self::Exponential => "指数曲线",
            Self::ConstantPowerPoly => "多项式等功率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadePlacement {
    CenteredOnBoundary,
    PreBoundaryOnly,
    PostBoundaryOnly,
    AdaptiveByHandle,
}

impl CrossfadePlacement {
    pub fn code(self) -> &'static str {
        match self {
            Self::CenteredOnBoundary => "centered",
            Self::PreBoundaryOnly => "pre_boundary",
            Self::PostBoundaryOnly => "post_boundary",
            Self::AdaptiveByHandle => "adaptive_by_handle",
        }
    }

    pub fn from_code(code: &str) -> CompResult<Self> {
        match code {
            "centered" => Ok(Self::CenteredOnBoundary),
            "pre_boundary" => Ok(Self::PreBoundaryOnly),
            "post_boundary" => Ok(Self::PostBoundaryOnly),
            "adaptive_by_handle" => Ok(Self::AdaptiveByHandle),
            _ => Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                format!("无法识别交叉淡变对齐模式：{code}"),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortBoundaryPolicy {
    ClampToAvailable,
    ShrinkToHalfRegion,
    SkipCrossfade,
    FailStrict,
}

impl ShortBoundaryPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::ClampToAvailable => "clamp_to_available",
            Self::ShrinkToHalfRegion => "shrink_to_half_region",
            Self::SkipCrossfade => "skip_crossfade",
            Self::FailStrict => "fail_strict",
        }
    }

    pub fn from_code(code: &str) -> CompResult<Self> {
        match code {
            "clamp_to_available" => Ok(Self::ClampToAvailable),
            "shrink_to_half_region" => Ok(Self::ShrinkToHalfRegion),
            "skip_crossfade" => Ok(Self::SkipCrossfade),
            "fail_strict" => Ok(Self::FailStrict),
            _ => Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                format!("无法识别短边界处理策略：{code}"),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeConfig {
    pub default_length_ms: f64,
    pub min_length_samples: u64,
    pub max_length_samples: u64,
    pub curve: CrossfadeCurve,
    pub placement: CrossfadePlacement,
    pub short_policy: ShortBoundaryPolicy,
    pub snap_window_samples: u64,
    pub phase_mismatch_warning: bool,
}

impl Default for CrossfadeConfig {
    fn default() -> Self {
        Self {
            default_length_ms: 10.0,
            min_length_samples: 4,
            max_length_samples: 48_000,
            curve: CrossfadeCurve::EqualPowerSinCos,
            placement: CrossfadePlacement::CenteredOnBoundary,
            short_policy: ShortBoundaryPolicy::ClampToAvailable,
            snap_window_samples: 64,
            phase_mismatch_warning: true,
        }
    }
}

impl CrossfadeConfig {
    pub fn validate(&self) -> CompResult<()> {
        if !self.default_length_ms.is_finite()
            || self.default_length_ms <= 0.0
            || self.default_length_ms > 5_000.0
        {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "默认交叉淡变时长必须在 (0, 5000] ms 范围内，当前值 {}",
                    self.default_length_ms
                ),
            ));
        }
        if self.min_length_samples > self.max_length_samples {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                format!(
                    "交叉淡变最小长度 {} 大于最大长度 {}",
                    self.min_length_samples, self.max_length_samples
                ),
            ));
        }
        if self.max_length_samples == 0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "交叉淡变最大长度必须大于 0",
            ));
        }
        Ok(())
    }

    pub fn target_samples(&self, time_base: &TimeBaseConfig) -> CompResult<u64> {
        let raw = time_base.ms_to_samples(self.default_length_ms)?;
        Ok(raw.clamp(self.min_length_samples, self.max_length_samples))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeSpec {
    pub id: CrossfadeId,
    pub left_region_id: SwipeRegionId,
    pub right_region_id: SwipeRegionId,
    pub left_lane_id: TakeLaneId,
    pub right_lane_id: TakeLaneId,
    pub left_clip_id: TakeClipId,
    pub right_clip_id: TakeClipId,
    pub boundary_pos: SamplePos,
    pub range: SampleRange,
    pub curve: CrossfadeCurve,
    pub placement: CrossfadePlacement,
    pub left_post_handle_used: u64,
    pub right_pre_handle_used: u64,
    pub clamped_by_handle: bool,
    pub clamped_by_region: bool,
    pub phase_warning: bool,
}

impl CrossfadeSpec {
    pub fn gains_at(&self, pos: SamplePos) -> Option<(f64, f64)> {
        if !self.range.contains(pos) {
            return None;
        }
        let len = self.range.len();
        if len <= 1 {
            return Some((0.5, 0.5));
        }
        let rel = pos.0 - self.range.start.0;
        let t = rel as f64 / (len - 1) as f64;
        Some(self.curve.eval_gains(t))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePlan {
    pub crossfades: Vec<CrossfadeSpec>,
    pub skipped_boundaries: Vec<SamplePos>,
    pub total_clamped_by_handle: usize,
    pub total_clamped_by_region: usize,
    pub phase_warning_count: usize,
}

pub fn find_nearest_zero_crossing(samples: &[f32], target: usize, search_window: usize) -> usize {
    if samples.len() < 2 {
        return target.min(samples.len().saturating_sub(1));
    }
    let clamped_target = target.min(samples.len() - 1);
    let start = clamped_target.saturating_sub(search_window);
    let end = clamped_target
        .saturating_add(search_window)
        .min(samples.len() - 1);
    let mut best_idx = clamped_target;
    let mut best_dist = usize::MAX;
    let mut best_amp = f32::INFINITY;
    for i in start..end {
        let a = samples[i];
        let b = samples[i + 1];
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let crosses = (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0);
        if crosses {
            let candidate = if a.abs() <= b.abs() { i } else { i + 1 };
            let dist = candidate.abs_diff(clamped_target);
            let amp = samples[candidate].abs();
            if dist < best_dist || (dist == best_dist && amp < best_amp) {
                best_dist = dist;
                best_amp = amp;
                best_idx = candidate;
            }
        }
    }
    best_idx
}

pub fn build_crossfade_plan(
    sources: &BTreeMap<AudioSourceId, AudioSourceAsset>,
    lanes: &BTreeMap<TakeLaneId, TakeLane>,
    regions: &[SwipeRegion],
    time_base: &TimeBaseConfig,
    config: &CrossfadeConfig,
) -> CompResult<CrossfadePlan> {
    time_base.validate()?;
    config.validate()?;
    let target_len = config.target_samples(time_base)?;
    let mut sorted: Vec<&SwipeRegion> = regions.iter().collect();
    sorted.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));

    let mut crossfades = Vec::new();
    let mut skipped_boundaries = Vec::new();
    let mut total_clamped_by_handle = 0usize;
    let mut total_clamped_by_region = 0usize;
    let mut phase_warning_count = 0usize;
    let mut next_xfade_id = 1u64;

    for pair in sorted.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if left.range.end.0 > right.range.start.0 {
            return Err(err(
                CompStitchErrorKind::OverlapConflict,
                format!(
                    "划选区间 {} 与 {} 重叠，无法规划边界交叉淡变",
                    left.id.0, right.id.0
                ),
            ));
        }
        if left.range.end.0 != right.range.start.0 {
            continue;
        }
        if left.lane_id == right.lane_id {
            continue;
        }
        let boundary = left.range.end;
        let left_lane = lanes.get(&left.lane_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("找不到左侧录轨 {}", left.lane_id.0),
            )
        })?;
        let right_lane = lanes.get(&right.lane_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("找不到右侧录轨 {}", right.lane_id.0),
            )
        })?;
        let left_clip = match left_lane.clip_covering_boundary_left(boundary) {
            Some(c) if !c.muted => c,
            _ => {
                skipped_boundaries.push(boundary);
                continue;
            }
        };
        let right_clip = match right_lane.clip_covering_boundary_right(boundary) {
            Some(c) if !c.muted => c,
            _ => {
                skipped_boundaries.push(boundary);
                continue;
            }
        };
        let left_src = sources.get(&left_clip.source_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("找不到左侧素材 {}", left_clip.source_id.0),
            )
        })?;
        let _right_src = sources.get(&right_clip.source_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("找不到右侧素材 {}", right_clip.source_id.0),
            )
        })?;

        let left_post_handle = left_clip.post_handle_frames_at(boundary, left_src.total_frames);
        let right_pre_handle = right_clip.pre_handle_frames_at(boundary);
        let max_by_left_region = left.range.len() / 2;
        let max_by_right_region = right.range.len() / 2;

        let (mut pre_len, mut post_len) = match config.placement {
            CrossfadePlacement::CenteredOnBoundary => {
                let half = target_len / 2;
                (half, target_len.saturating_sub(half))
            }
            CrossfadePlacement::PreBoundaryOnly => (target_len, 0),
            CrossfadePlacement::PostBoundaryOnly => (0, target_len),
            CrossfadePlacement::AdaptiveByHandle => {
                let avail_total = right_pre_handle.saturating_add(left_post_handle);
                if avail_total == 0 {
                    (0, 0)
                } else {
                    let half = target_len / 2;
                    let ideal_post = target_len.saturating_sub(half);
                    let mut p = half.min(right_pre_handle);
                    let mut q = ideal_post.min(left_post_handle);
                    let deficit = target_len.saturating_sub(p + q);
                    if deficit > 0 {
                        let extra_pre = right_pre_handle.saturating_sub(p).min(deficit);
                        p += extra_pre;
                        let rem = deficit - extra_pre;
                        let extra_post = left_post_handle.saturating_sub(q).min(rem);
                        q += extra_post;
                    }
                    (p, q)
                }
            }
        };

        let mut clamped_by_handle = false;
        let mut clamped_by_region = false;

        if pre_len > right_pre_handle || post_len > left_post_handle {
            clamped_by_handle = true;
            match config.short_policy {
                ShortBoundaryPolicy::FailStrict => {
                    return Err(err(
                        CompStitchErrorKind::InsufficientHandle,
                        format!(
                            "边界 {} 处音频余量不足：需要前余量 {pre_len} 帧/后余量 {post_len} 帧，实际可用 {right_pre_handle}/{left_post_handle} 帧",
                            boundary.0
                        ),
                    ));
                }
                ShortBoundaryPolicy::SkipCrossfade => {
                    skipped_boundaries.push(boundary);
                    continue;
                }
                ShortBoundaryPolicy::ClampToAvailable | ShortBoundaryPolicy::ShrinkToHalfRegion => {
                    pre_len = pre_len.min(right_pre_handle);
                    post_len = post_len.min(left_post_handle);
                }
            }
        }

        if config.short_policy == ShortBoundaryPolicy::ShrinkToHalfRegion
            || config.short_policy == ShortBoundaryPolicy::ClampToAvailable
        {
            if pre_len > max_by_left_region {
                pre_len = max_by_left_region;
                clamped_by_region = true;
            }
            if post_len > max_by_right_region {
                post_len = max_by_right_region;
                clamped_by_region = true;
            }
        } else {
            if pre_len > left.range.len() {
                pre_len = left.range.len();
                clamped_by_region = true;
            }
            if post_len > right.range.len() {
                post_len = right.range.len();
                clamped_by_region = true;
            }
        }

        let start = boundary.0.saturating_sub(pre_len);
        let end = boundary.0.saturating_add(post_len);
        if end <= start {
            if config.short_policy == ShortBoundaryPolicy::FailStrict {
                return Err(err(
                    CompStitchErrorKind::InsufficientHandle,
                    format!("边界 {} 处无法生成非空交叉淡变", boundary.0),
                ));
            }
            skipped_boundaries.push(boundary);
            continue;
        }

        if clamped_by_handle {
            total_clamped_by_handle += 1;
        }
        if clamped_by_region {
            total_clamped_by_region += 1;
        }
        let phase_warning =
            config.phase_mismatch_warning && left_clip.invert_phase != right_clip.invert_phase;
        if phase_warning {
            phase_warning_count += 1;
        }

        crossfades.push(CrossfadeSpec {
            id: CrossfadeId(next_xfade_id),
            left_region_id: left.id,
            right_region_id: right.id,
            left_lane_id: left.lane_id,
            right_lane_id: right.lane_id,
            left_clip_id: left_clip.id,
            right_clip_id: right_clip.id,
            boundary_pos: boundary,
            range: SampleRange::new(start, end)?,
            curve: config.curve,
            placement: config.placement,
            left_post_handle_used: post_len,
            right_pre_handle_used: pre_len,
            clamped_by_handle,
            clamped_by_region,
            phase_warning,
        });
        next_xfade_id += 1;
    }

    Ok(CrossfadePlan {
        crossfades,
        skipped_boundaries,
        total_clamped_by_handle,
        total_clamped_by_region,
        phase_warning_count,
    })
}

pub fn render_comp_mono_buffer(
    session: &CompSession,
    source_pcm: &BTreeMap<AudioSourceId, Vec<f32>>,
    render_range: SampleRange,
) -> CompResult<Vec<f32>> {
    let plan = session.build_crossfade_plan()?;
    let total_len = render_range.len() as usize;
    let mut output = vec![0.0_f32; total_len];

    let sample_from_clip = |clip: &TakeClip, pos: SamplePos| -> f32 {
        let Some(src_asset) = session.sources.get(&clip.source_id) else {
            return 0.0;
        };
        let Some(pcm) = source_pcm.get(&clip.source_id) else {
            return 0.0;
        };
        let Some(frame) = clip.source_frame_extended(pos, src_asset.total_frames) else {
            return 0.0;
        };
        let idx = frame as usize;
        if idx >= pcm.len() {
            return 0.0;
        }
        let s = pcm[idx];
        if !s.is_finite() {
            return 0.0;
        }
        let sign = if clip.invert_phase { -1.0 } else { 1.0 };
        (s as f64 * db_to_linear(clip.gain_db) * sign) as f32
    };

    let mut xfade_idx = 0usize;
    let mut region_idx = 0usize;

    for offset in 0..total_len {
        let pos = SamplePos(render_range.start.0 + offset as u64);

        while xfade_idx < plan.crossfades.len() && plan.crossfades[xfade_idx].range.end.0 <= pos.0 {
            xfade_idx += 1;
        }
        if xfade_idx < plan.crossfades.len() && plan.crossfades[xfade_idx].range.contains(pos) {
            let xf = &plan.crossfades[xfade_idx];
            if let (Some((g_out, g_in)), Some(l_lane), Some(r_lane)) = (
                xf.gains_at(pos),
                session.lanes.get(&xf.left_lane_id),
                session.lanes.get(&xf.right_lane_id),
            ) {
                let l_sample = match l_lane
                    .clips
                    .get(&xf.left_clip_id)
                    .filter(|c| !c.muted && !l_lane.muted)
                {
                    Some(c) => sample_from_clip(c, pos),
                    None => 0.0,
                };
                let r_sample = match r_lane
                    .clips
                    .get(&xf.right_clip_id)
                    .filter(|c| !c.muted && !r_lane.muted)
                {
                    Some(c) => sample_from_clip(c, pos),
                    None => 0.0,
                };
                let l_trim = match session
                    .swipe_regions
                    .iter()
                    .find(|r| r.id == xf.left_region_id)
                {
                    Some(r) => db_to_linear(r.gain_trim_db),
                    None => 1.0,
                };
                let r_trim = match session
                    .swipe_regions
                    .iter()
                    .find(|r| r.id == xf.right_region_id)
                {
                    Some(r) => db_to_linear(r.gain_trim_db),
                    None => 1.0,
                };
                output[offset] =
                    (l_sample as f64 * l_trim * g_out + r_sample as f64 * r_trim * g_in) as f32;
                continue;
            }
        }

        while region_idx < session.swipe_regions.len()
            && session.swipe_regions[region_idx].range.end.0 <= pos.0
        {
            region_idx += 1;
        }
        if region_idx < session.swipe_regions.len()
            && session.swipe_regions[region_idx].range.contains(pos)
        {
            let region = &session.swipe_regions[region_idx];
            if let Some(lane) = session.lanes.get(&region.lane_id) {
                if !lane.muted {
                    if let Some(clip) = lane.clip_at(pos) {
                        if !clip.muted {
                            let s = sample_from_clip(clip, pos);
                            output[offset] = (s as f64 * db_to_linear(region.gain_trim_db)) as f32;
                        }
                    }
                }
            }
        }
    }

    Ok(output)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompVersionSnapshot {
    pub id: CompVersionId,
    pub name: String,
    pub swipe_regions: Vec<SwipeRegion>,
    pub crossfade_config: CrossfadeConfig,
    pub checksum_fnv64: u64,
    pub created_seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlattenMode {
    NonDestructivePreserveLanes,
    ConsolidateWithBackupSnapshot,
    PromoteAndHideLanes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedClipSegment {
    pub segment_index: usize,
    pub timeline_range: SampleRange,
    pub source_id: AudioSourceId,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub gain_db: f64,
    pub invert_phase: bool,
    pub fade_in_samples: u64,
    pub fade_in_curve: CrossfadeCurve,
    pub fade_out_samples: u64,
    pub fade_out_curve: CrossfadeCurve,
    pub origin_lane_id: TakeLaneId,
    pub origin_clip_id: TakeClipId,
    pub origin_region_id: SwipeRegionId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenReceipt {
    pub id: FlattenReceiptId,
    pub mode: FlattenMode,
    pub source_version_id: Option<CompVersionId>,
    pub backup_version_id: Option<CompVersionId>,
    pub segments: Vec<FlattenedClipSegment>,
    pub crossfades: Vec<CrossfadeSpec>,
    pub lane_visibility_before: BTreeMap<TakeLaneId, bool>,
    pub checksum_before: u64,
    pub checksum_after: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompSessionPolicy {
    pub max_lanes: usize,
    pub max_clips_per_lane: usize,
    pub max_swipe_regions: usize,
    pub max_versions: usize,
    pub max_undo_depth: usize,
    pub min_swipe_region_samples: u64,
}

impl Default for CompSessionPolicy {
    fn default() -> Self {
        Self {
            max_lanes: DEFAULT_MAX_LANES,
            max_clips_per_lane: DEFAULT_MAX_CLIPS_PER_LANE,
            max_swipe_regions: DEFAULT_MAX_SWIPE_REGIONS,
            max_versions: DEFAULT_MAX_VERSIONS,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            min_swipe_region_samples: DEFAULT_MIN_SWIPE_SAMPLES,
        }
    }
}

impl CompSessionPolicy {
    pub fn validate(&self) -> CompResult<()> {
        if self.max_lanes == 0 || self.max_clips_per_lane == 0 || self.max_swipe_regions == 0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "会话容量上限配置项必须大于 0",
            ));
        }
        if self.max_versions == 0 || self.max_undo_depth == 0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "版本数量与撤销栈深度上限必须大于 0",
            ));
        }
        if self.min_swipe_region_samples == 0 {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "最小划选区间采样长度必须大于 0",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct UndoFrame {
    swipe_regions: Vec<SwipeRegion>,
    crossfade_config: CrossfadeConfig,
    active_version_id: Option<CompVersionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompAuditReport {
    pub findings: Vec<AuditFinding>,
    pub lane_count: usize,
    pub clip_count: usize,
    pub swipe_region_count: usize,
    pub crossfade_count: usize,
    pub gap_count: usize,
    pub checksum_fnv64: u64,
}

impl CompAuditReport {
    pub fn has_errors(&self) -> bool {
        self.findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Error)
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == AuditSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSession {
    pub session_name: String,
    pub time_base: TimeBaseConfig,
    pub policy: CompSessionPolicy,
    pub sources: BTreeMap<AudioSourceId, AudioSourceAsset>,
    pub lanes: BTreeMap<TakeLaneId, TakeLane>,
    pub swipe_regions: Vec<SwipeRegion>,
    pub crossfade_config: CrossfadeConfig,
    pub versions: BTreeMap<CompVersionId, CompVersionSnapshot>,
    pub active_version_id: Option<CompVersionId>,
    pub flattened_receipts: Vec<FlattenReceipt>,
    pub frozen: bool,
    next_swipe_id: u64,
    next_version_id: u64,
    next_receipt_id: u64,
    version_seq: u64,
    undo_stack: Vec<UndoFrame>,
    redo_stack: Vec<UndoFrame>,
}

impl CompSession {
    pub fn new(
        session_name: impl Into<String>,
        time_base: TimeBaseConfig,
        policy: CompSessionPolicy,
    ) -> CompResult<Self> {
        let session_name = validate_non_empty_name(&session_name.into(), "拼轨会话名称")?;
        time_base.validate()?;
        policy.validate()?;
        Ok(Self {
            session_name,
            time_base,
            policy,
            sources: BTreeMap::new(),
            lanes: BTreeMap::new(),
            swipe_regions: Vec::new(),
            crossfade_config: CrossfadeConfig::default(),
            versions: BTreeMap::new(),
            active_version_id: None,
            flattened_receipts: Vec::new(),
            frozen: false,
            next_swipe_id: 1,
            next_version_id: 1,
            next_receipt_id: 1,
            version_seq: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    fn ensure_not_frozen(&self) -> CompResult<()> {
        if self.frozen {
            return Err(err(
                CompStitchErrorKind::FrozenSession,
                "当前拼轨会话已冻结，禁止修改划选或淡变配置",
            ));
        }
        Ok(())
    }

    fn push_undo_frame(&mut self) {
        let frame = UndoFrame {
            swipe_regions: self.swipe_regions.clone(),
            crossfade_config: self.crossfade_config.clone(),
            active_version_id: self.active_version_id,
        };
        if self.undo_stack.len() >= self.policy.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(frame);
        self.redo_stack.clear();
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn undo(&mut self) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let frame = self.undo_stack.pop().ok_or_else(|| {
            err(
                CompStitchErrorKind::UndoStackEmpty,
                "撤销栈为空，无法继续撤销",
            )
        })?;
        let current = UndoFrame {
            swipe_regions: self.swipe_regions.clone(),
            crossfade_config: self.crossfade_config.clone(),
            active_version_id: self.active_version_id,
        };
        self.redo_stack.push(current);
        self.swipe_regions = frame.swipe_regions;
        self.crossfade_config = frame.crossfade_config;
        self.active_version_id = frame.active_version_id;
        Ok(())
    }

    pub fn redo(&mut self) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let frame = self.redo_stack.pop().ok_or_else(|| {
            err(
                CompStitchErrorKind::RedoStackEmpty,
                "重做栈为空，无法继续重做",
            )
        })?;
        let current = UndoFrame {
            swipe_regions: self.swipe_regions.clone(),
            crossfade_config: self.crossfade_config.clone(),
            active_version_id: self.active_version_id,
        };
        self.undo_stack.push(current);
        self.swipe_regions = frame.swipe_regions;
        self.crossfade_config = frame.crossfade_config;
        self.active_version_id = frame.active_version_id;
        Ok(())
    }

    pub fn register_source(&mut self, asset: AudioSourceAsset) -> CompResult<()> {
        self.ensure_not_frozen()?;
        if asset.sample_rate_hz != self.time_base.sample_rate_hz {
            return Err(err(
                CompStitchErrorKind::SampleRateMismatch,
                format!(
                    "素材 {} 采样率 {} Hz 与会话基准 {} Hz 不一致",
                    asset.id.0, asset.sample_rate_hz, self.time_base.sample_rate_hz
                ),
            ));
        }
        if asset.channel_count != self.time_base.channel_count {
            return Err(err(
                CompStitchErrorKind::ChannelCountMismatch,
                format!(
                    "素材 {} 声道数 {} 与会话基准 {} 不一致",
                    asset.id.0, asset.channel_count, self.time_base.channel_count
                ),
            ));
        }
        if self.sources.contains_key(&asset.id) {
            return Err(err(
                CompStitchErrorKind::DuplicateId,
                format!("音频素材标识 {} 已存在", asset.id.0),
            ));
        }
        self.sources.insert(asset.id, asset);
        Ok(())
    }

    pub fn add_lane(&mut self, lane: TakeLane) -> CompResult<()> {
        self.ensure_not_frozen()?;
        if self.lanes.len() >= self.policy.max_lanes {
            return Err(err(
                CompStitchErrorKind::LimitExceeded,
                format!("录轨数量已达上限 {}", self.policy.max_lanes),
            ));
        }
        if self.lanes.contains_key(&lane.id) {
            return Err(err(
                CompStitchErrorKind::DuplicateId,
                format!("录轨标识 {} 已存在", lane.id.0),
            ));
        }
        self.lanes.insert(lane.id, lane);
        Ok(())
    }

    pub fn add_clip_to_lane(&mut self, clip: TakeClip) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let source = self.sources.get(&clip.source_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("未找到音频素材 {}", clip.source_id.0),
            )
        })?;
        let lane = self.lanes.get_mut(&clip.lane_id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("未找到录轨 {}", clip.lane_id.0),
            )
        })?;
        if lane.clips.len() >= self.policy.max_clips_per_lane {
            return Err(err(
                CompStitchErrorKind::LimitExceeded,
                format!(
                    "录轨 {} 的片段数量已达上限 {}",
                    lane.id.0, self.policy.max_clips_per_lane
                ),
            ));
        }
        lane.insert_clip(clip, source)
    }

    pub fn set_crossfade_config(&mut self, config: CrossfadeConfig) -> CompResult<()> {
        self.ensure_not_frozen()?;
        config.validate()?;
        self.push_undo_frame();
        self.crossfade_config = config;
        Ok(())
    }

    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }

    pub fn paint_swipe_region(
        &mut self,
        lane_id: TakeLaneId,
        range: SampleRange,
        gain_trim_db: f64,
        label: impl Into<String>,
    ) -> CompResult<SwipeRegionId> {
        self.ensure_not_frozen()?;
        if !self.lanes.contains_key(&lane_id) {
            return Err(err(
                CompStitchErrorKind::NotFound,
                format!("未找到录轨 {}", lane_id.0),
            ));
        }
        if range.len() < self.policy.min_swipe_region_samples {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                format!(
                    "划选区间长度 {} 帧低于最小允许长度 {} 帧",
                    range.len(),
                    self.policy.min_swipe_region_samples
                ),
            ));
        }
        validate_gain_db(gain_trim_db, "划选区间电平微调")?;
        for existing in &self.swipe_regions {
            if existing.locked && existing.range.overlaps(range) {
                return Err(err(
                    CompStitchErrorKind::OverlapConflict,
                    format!("划选区间 {} 已锁定，禁止覆盖编辑", existing.id.0),
                ));
            }
        }

        let label_str = label.into();
        let new_id = SwipeRegionId(self.next_swipe_id);
        let new_region = SwipeRegion::new(new_id, lane_id, range, gain_trim_db, label_str, false)?;

        let mut next_regions: Vec<SwipeRegion> = Vec::with_capacity(self.swipe_regions.len() + 2);
        let mut alloc_id = self.next_swipe_id + 1;

        for existing in &self.swipe_regions {
            if !existing.range.overlaps(range) {
                next_regions.push(existing.clone());
                continue;
            }
            if existing.range.start.0 < range.start.0 {
                let left_range = SampleRange::new(existing.range.start.0, range.start.0)?;
                if left_range.len() >= self.policy.min_swipe_region_samples {
                    next_regions.push(SwipeRegion {
                        id: existing.id,
                        lane_id: existing.lane_id,
                        range: left_range,
                        gain_trim_db: existing.gain_trim_db,
                        label: existing.label.clone(),
                        locked: existing.locked,
                    });
                }
            }
            if existing.range.end.0 > range.end.0 {
                let right_range = SampleRange::new(range.end.0, existing.range.end.0)?;
                if right_range.len() >= self.policy.min_swipe_region_samples {
                    let right_id = if existing.range.start.0 < range.start.0 {
                        let id = SwipeRegionId(alloc_id);
                        alloc_id += 1;
                        id
                    } else {
                        existing.id
                    };
                    next_regions.push(SwipeRegion {
                        id: right_id,
                        lane_id: existing.lane_id,
                        range: right_range,
                        gain_trim_db: existing.gain_trim_db,
                        label: existing.label.clone(),
                        locked: existing.locked,
                    });
                }
            }
        }

        next_regions.push(new_region);
        next_regions.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));
        if next_regions.len() > self.policy.max_swipe_regions {
            return Err(err(
                CompStitchErrorKind::LimitExceeded,
                format!("划选区间数量超过上限 {}", self.policy.max_swipe_regions),
            ));
        }

        self.push_undo_frame();
        self.swipe_regions = next_regions;
        self.next_swipe_id = alloc_id;
        Ok(new_id)
    }

    pub fn move_shared_boundary(
        &mut self,
        left_id: SwipeRegionId,
        right_id: SwipeRegionId,
        new_boundary: SamplePos,
    ) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let left_idx = self
            .swipe_regions
            .iter()
            .position(|r| r.id == left_id)
            .ok_or_else(|| {
                err(
                    CompStitchErrorKind::NotFound,
                    format!("未找到左侧划选区间 {}", left_id.0),
                )
            })?;
        let right_idx = self
            .swipe_regions
            .iter()
            .position(|r| r.id == right_id)
            .ok_or_else(|| {
                err(
                    CompStitchErrorKind::NotFound,
                    format!("未找到右侧划选区间 {}", right_id.0),
                )
            })?;
        if left_idx + 1 != right_idx {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                "目标划选区间不相邻，无法拖动共享边界",
            ));
        }
        let left = &self.swipe_regions[left_idx];
        let right = &self.swipe_regions[right_idx];
        if left.locked || right.locked {
            return Err(err(
                CompStitchErrorKind::OverlapConflict,
                "相邻划选区间存在锁定项，禁止移动共享边界",
            ));
        }
        if left.range.end.0 != right.range.start.0 {
            return Err(err(
                CompStitchErrorKind::InvalidRange,
                "目标划选区间之间存在空隙，不存在共享边界",
            ));
        }
        let min_b = left
            .range
            .start
            .0
            .saturating_add(self.policy.min_swipe_region_samples);
        let max_b = right
            .range
            .end
            .0
            .saturating_sub(self.policy.min_swipe_region_samples);
        if new_boundary.0 < min_b || new_boundary.0 > max_b {
            return Err(err(
                CompStitchErrorKind::OutOfBounds,
                format!(
                    "新边界位置 {} 超出可拖动范围 [{min_b}, {max_b}]",
                    new_boundary.0
                ),
            ));
        }
        self.push_undo_frame();
        self.swipe_regions[left_idx].range.end = new_boundary;
        self.swipe_regions[right_idx].range.start = new_boundary;
        Ok(())
    }

    pub fn clear_swipe_range(&mut self, range: SampleRange) -> CompResult<usize> {
        self.ensure_not_frozen()?;
        for existing in &self.swipe_regions {
            if existing.locked && existing.range.overlaps(range) {
                return Err(err(
                    CompStitchErrorKind::OverlapConflict,
                    format!("划选区间 {} 已锁定，禁止清除", existing.id.0),
                ));
            }
        }
        let mut removed = 0usize;
        let mut next_regions = Vec::with_capacity(self.swipe_regions.len());
        let mut alloc_id = self.next_swipe_id;
        for existing in &self.swipe_regions {
            if !existing.range.overlaps(range) {
                next_regions.push(existing.clone());
                continue;
            }
            removed += 1;
            if existing.range.start.0 < range.start.0 {
                let lr = SampleRange::new(existing.range.start.0, range.start.0)?;
                if lr.len() >= self.policy.min_swipe_region_samples {
                    next_regions.push(SwipeRegion {
                        id: existing.id,
                        lane_id: existing.lane_id,
                        range: lr,
                        gain_trim_db: existing.gain_trim_db,
                        label: existing.label.clone(),
                        locked: existing.locked,
                    });
                }
            }
            if existing.range.end.0 > range.end.0 {
                let rr = SampleRange::new(range.end.0, existing.range.end.0)?;
                if rr.len() >= self.policy.min_swipe_region_samples {
                    let rid = if existing.range.start.0 < range.start.0 {
                        let id = SwipeRegionId(alloc_id);
                        alloc_id += 1;
                        id
                    } else {
                        existing.id
                    };
                    next_regions.push(SwipeRegion {
                        id: rid,
                        lane_id: existing.lane_id,
                        range: rr,
                        gain_trim_db: existing.gain_trim_db,
                        label: existing.label.clone(),
                        locked: existing.locked,
                    });
                }
            }
        }
        if removed > 0 {
            self.push_undo_frame();
            next_regions.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));
            self.swipe_regions = next_regions;
            self.next_swipe_id = alloc_id;
        }
        Ok(removed)
    }

    pub fn set_region_locked(&mut self, id: SwipeRegionId, locked: bool) -> CompResult<()> {
        self.ensure_not_frozen()?;
        if !self.swipe_regions.iter().any(|r| r.id == id) {
            return Err(err(
                CompStitchErrorKind::NotFound,
                format!("未找到划选区间 {}", id.0),
            ));
        }
        self.push_undo_frame();
        if let Some(target) = self.swipe_regions.iter_mut().find(|r| r.id == id) {
            target.locked = locked;
        }
        Ok(())
    }

    pub fn build_crossfade_plan(&self) -> CompResult<CrossfadePlan> {
        build_crossfade_plan(
            &self.sources,
            &self.lanes,
            &self.swipe_regions,
            &self.time_base,
            &self.crossfade_config,
        )
    }

    pub fn save_version(&mut self, name: impl Into<String>) -> CompResult<CompVersionId> {
        let name = validate_non_empty_name(&name.into(), "拼轨版本名称")?;
        if self.versions.len() >= self.policy.max_versions {
            return Err(err(
                CompStitchErrorKind::LimitExceeded,
                format!("拼轨版本数量已达上限 {}", self.policy.max_versions),
            ));
        }
        let id = CompVersionId(self.next_version_id);
        self.next_version_id += 1;
        self.version_seq += 1;
        let checksum = compute_comp_state_checksum(&self.swipe_regions, &self.crossfade_config);
        let snap = CompVersionSnapshot {
            id,
            name,
            swipe_regions: self.swipe_regions.clone(),
            crossfade_config: self.crossfade_config.clone(),
            checksum_fnv64: checksum,
            created_seq: self.version_seq,
        };
        self.versions.insert(id, snap);
        self.active_version_id = Some(id);
        Ok(id)
    }

    pub fn switch_version(&mut self, id: CompVersionId) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let snap = self.versions.get(&id).ok_or_else(|| {
            err(
                CompStitchErrorKind::NotFound,
                format!("未找到拼轨版本 {}", id.0),
            )
        })?;
        let actual = compute_comp_state_checksum(&snap.swipe_regions, &snap.crossfade_config);
        if actual != snap.checksum_fnv64 {
            return Err(err(
                CompStitchErrorKind::ChecksumMismatch,
                format!("拼轨版本 {} 校验和不匹配，可能已损坏", id.0),
            ));
        }
        let regions = snap.swipe_regions.clone();
        let config = snap.crossfade_config.clone();
        self.push_undo_frame();
        self.swipe_regions = regions;
        self.crossfade_config = config;
        self.active_version_id = Some(id);
        Ok(())
    }

    pub fn flatten_comp(&mut self, mode: FlattenMode) -> CompResult<FlattenReceipt> {
        self.ensure_not_frozen()?;
        if self.swipe_regions.is_empty() {
            return Err(err(
                CompStitchErrorKind::InvalidConfig,
                "当前没有任何划选区间，无法执行展平",
            ));
        }
        let plan = self.build_crossfade_plan()?;
        let checksum_before = self.checksum_fnv64();
        let lane_visibility_before: BTreeMap<TakeLaneId, bool> =
            self.lanes.iter().map(|(id, l)| (*id, l.visible)).collect();

        let backup_version_id = match mode {
            FlattenMode::ConsolidateWithBackupSnapshot => {
                let bname = format!("展平前自动备份 #{}", self.next_receipt_id);
                Some(self.save_version(bname)?)
            }
            FlattenMode::NonDestructivePreserveLanes | FlattenMode::PromoteAndHideLanes => None,
        };

        let mut sorted_regions: Vec<&SwipeRegion> = self.swipe_regions.iter().collect();
        sorted_regions.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));

        let mut segments = Vec::new();
        for (idx, region) in sorted_regions.iter().enumerate() {
            let lane = self.lanes.get(&region.lane_id).ok_or_else(|| {
                err(
                    CompStitchErrorKind::NotFound,
                    format!("展平失败：未找到录轨 {}", region.lane_id.0),
                )
            })?;
            let clips = lane.clips_in_range(region.range);
            for clip in clips {
                let Some(seg_range) = clip.timeline_range.intersection(region.range) else {
                    continue;
                };
                let source = self.sources.get(&clip.source_id).ok_or_else(|| {
                    err(
                        CompStitchErrorKind::NotFound,
                        format!("展平失败：未找到素材 {}", clip.source_id.0),
                    )
                })?;
                let src_offset = clip.source_frame_at(seg_range.start).ok_or_else(|| {
                    err(
                        CompStitchErrorKind::OutOfBounds,
                        format!("展平失败：片段 {} 起始帧越界", clip.id.0),
                    )
                })?;
                let pre_handle = clip.pre_handle_frames_at(seg_range.start);
                let post_handle = clip.post_handle_frames_at(seg_range.end, source.total_frames);

                let fade_in = match plan
                    .crossfades
                    .iter()
                    .find(|xf| xf.right_region_id == region.id && xf.right_clip_id == clip.id)
                {
                    Some(xf) => (xf.range.len(), xf.curve),
                    None => (0, self.crossfade_config.curve),
                };
                let fade_out = match plan
                    .crossfades
                    .iter()
                    .find(|xf| xf.left_region_id == region.id && xf.left_clip_id == clip.id)
                {
                    Some(xf) => (xf.range.len(), xf.curve),
                    None => (0, self.crossfade_config.curve),
                };

                segments.push(FlattenedClipSegment {
                    segment_index: idx,
                    timeline_range: seg_range,
                    source_id: clip.source_id,
                    source_offset_frames: src_offset,
                    pre_handle_frames: pre_handle,
                    post_handle_frames: post_handle,
                    gain_db: (clip.gain_db + region.gain_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB),
                    invert_phase: clip.invert_phase,
                    fade_in_samples: fade_in.0,
                    fade_in_curve: fade_in.1,
                    fade_out_samples: fade_out.0,
                    fade_out_curve: fade_out.1,
                    origin_lane_id: lane.id,
                    origin_clip_id: clip.id,
                    origin_region_id: region.id,
                });
            }
        }

        if mode == FlattenMode::PromoteAndHideLanes {
            for lane in self.lanes.values_mut() {
                lane.visible = false;
            }
        }

        let receipt_id = FlattenReceiptId(self.next_receipt_id);
        self.next_receipt_id += 1;
        let checksum_after = self.checksum_fnv64();

        let receipt = FlattenReceipt {
            id: receipt_id,
            mode,
            source_version_id: self.active_version_id,
            backup_version_id,
            segments,
            crossfades: plan.crossfades,
            lane_visibility_before,
            checksum_before,
            checksum_after,
        };
        self.flattened_receipts.push(receipt.clone());
        Ok(receipt)
    }

    pub fn unflatten_restore(&mut self, receipt_id: FlattenReceiptId) -> CompResult<()> {
        self.ensure_not_frozen()?;
        let receipt = self
            .flattened_receipts
            .iter()
            .find(|r| r.id == receipt_id)
            .cloned()
            .ok_or_else(|| {
                err(
                    CompStitchErrorKind::NotFound,
                    format!("未找到展平回执 {}", receipt_id.0),
                )
            })?;
        for (lane_id, vis) in &receipt.lane_visibility_before {
            if let Some(lane) = self.lanes.get_mut(lane_id) {
                lane.visible = *vis;
            }
        }
        if let Some(backup_id) = receipt.backup_version_id {
            self.switch_version(backup_id)?;
        }
        Ok(())
    }

    pub fn audit(&self) -> CompAuditReport {
        let mut findings = Vec::new();
        let mut clip_count = 0usize;
        let mut gap_count = 0usize;
        let mut crossfade_count = 0usize;

        for lane in self.lanes.values() {
            clip_count += lane.clips.len();
            if lane.has_overlapping_clips() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "CLIP_OVERLAP".to_string(),
                    message: format!("录轨 {} 存在相互重叠的录音片段", lane.id.0),
                });
            }
            for clip in lane.clips.values() {
                match self.sources.get(&clip.source_id) {
                    None => findings.push(AuditFinding {
                        severity: AuditSeverity::Error,
                        code: "MISSING_SOURCE".to_string(),
                        message: format!(
                            "录音片段 {} 引用的素材 {} 不存在",
                            clip.id.0, clip.source_id.0
                        ),
                    }),
                    Some(src) => {
                        if let Err(e) = clip.validate_against_source(src) {
                            findings.push(AuditFinding {
                                severity: AuditSeverity::Error,
                                code: "CLIP_INVALID".to_string(),
                                message: e.message,
                            });
                        }
                    }
                }
            }
        }

        let mut sorted: Vec<&SwipeRegion> = self.swipe_regions.iter().collect();
        sorted.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));
        for pair in sorted.windows(2) {
            if pair[0].range.end.0 > pair[1].range.start.0 {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "SWIPE_OVERLAP".to_string(),
                    message: format!("划选区间 {} 与 {} 发生重叠", pair[0].id.0, pair[1].id.0),
                });
            } else if pair[0].range.end.0 < pair[1].range.start.0 {
                gap_count += 1;
                findings.push(AuditFinding {
                    severity: AuditSeverity::Info,
                    code: "SWIPE_GAP".to_string(),
                    message: format!(
                        "划选区间 {} 与 {} 之间存在 {} 帧空隙",
                        pair[0].id.0,
                        pair[1].id.0,
                        pair[1].range.start.0 - pair[0].range.end.0
                    ),
                });
            }
        }

        match self.build_crossfade_plan() {
            Ok(plan) => {
                crossfade_count = plan.crossfades.len();
                if plan.total_clamped_by_handle > 0 {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Warning,
                        code: "HANDLE_CLAMP".to_string(),
                        message: format!(
                            "有 {} 处交叉淡变因素材余量不足被自动缩短",
                            plan.total_clamped_by_handle
                        ),
                    });
                }
                if plan.phase_warning_count > 0 {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Warning,
                        code: "PHASE_MISMATCH".to_string(),
                        message: format!(
                            "有 {} 处边界两侧片段反相状态不一致，可能出现抵消",
                            plan.phase_warning_count
                        ),
                    });
                }
            }
            Err(e) => findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "XFADE_PLAN_FAIL".to_string(),
                message: e.message,
            }),
        }

        let mut seen_versions = BTreeSet::new();
        for (vid, snap) in &self.versions {
            seen_versions.insert(*vid);
            let actual = compute_comp_state_checksum(&snap.swipe_regions, &snap.crossfade_config);
            if actual != snap.checksum_fnv64 {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "VERSION_CHECKSUM".to_string(),
                    message: format!("版本 {} 快照校验和不匹配", vid.0),
                });
            }
        }
        if let Some(active) = self.active_version_id {
            if !seen_versions.contains(&active) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "DANGLING_ACTIVE_VERSION".to_string(),
                    message: format!("当前激活版本 {} 不存在于版本库中", active.0),
                });
            }
        }

        CompAuditReport {
            findings,
            lane_count: self.lanes.len(),
            clip_count,
            swipe_region_count: self.swipe_regions.len(),
            crossfade_count,
            gap_count,
            checksum_fnv64: self.checksum_fnv64(),
        }
    }

    pub fn checksum_fnv64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_feed_str(&mut h, &self.session_name);
        fnv_feed_u32(&mut h, self.time_base.sample_rate_hz);
        fnv_feed_u16(&mut h, self.time_base.channel_count);
        fnv_feed_u64(&mut h, self.time_base.bpm.to_bits());
        fnv_feed_u32(&mut h, self.time_base.ppq);
        for (sid, src) in &self.sources {
            fnv_feed_u64(&mut h, sid.0);
            fnv_feed_str(&mut h, &src.name);
            fnv_feed_u64(&mut h, src.total_frames);
            fnv_feed_u64(&mut h, src.content_hash_fnv64);
        }
        for (lid, lane) in &self.lanes {
            fnv_feed_u64(&mut h, lid.0);
            fnv_feed_str(&mut h, &lane.name);
            fnv_feed_u32(&mut h, lane.order_index);
            fnv_feed_u8(&mut h, u8::from(lane.visible));
            fnv_feed_u8(&mut h, u8::from(lane.muted));
            for (cid, clip) in &lane.clips {
                fnv_feed_u64(&mut h, cid.0);
                fnv_feed_u64(&mut h, clip.source_id.0);
                fnv_feed_u64(&mut h, clip.timeline_range.start.0);
                fnv_feed_u64(&mut h, clip.timeline_range.end.0);
                fnv_feed_u64(&mut h, clip.source_offset_frames);
                fnv_feed_u64(&mut h, clip.gain_db.to_bits());
                fnv_feed_u8(&mut h, u8::from(clip.invert_phase));
            }
        }
        let state_h = compute_comp_state_checksum(&self.swipe_regions, &self.crossfade_config);
        fnv_feed_u64(&mut h, state_h);
        h
    }

    pub fn format_summary_zh(&self) -> String {
        let audit = self.audit();
        format!(
            "拼轨会话「{}」| 采样率 {} Hz | {} 声道 | 录轨 {} 条 | 片段 {} 个 | 划选区间 {} 段 | 自动交叉淡变 {} 处 | 空隙 {} 处 | 校验和 {:016x}",
            self.session_name,
            self.time_base.sample_rate_hz,
            self.time_base.channel_count,
            audit.lane_count,
            audit.clip_count,
            audit.swipe_region_count,
            audit.crossfade_count,
            audit.gap_count,
            audit.checksum_fnv64
        )
    }

    pub fn encode_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(MANIFEST_HEADER.to_string());
        lines.push(format!("SESSION\t{}", escape_field(&self.session_name)));
        lines.push(format!(
            "TIMEBASE\t{}\t{}\t{}\t{}",
            self.time_base.sample_rate_hz,
            self.time_base.channel_count,
            self.time_base.bpm.to_bits(),
            self.time_base.ppq
        ));
        lines.push(format!(
            "XFADE\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.crossfade_config.default_length_ms.to_bits(),
            self.crossfade_config.min_length_samples,
            self.crossfade_config.max_length_samples,
            self.crossfade_config.curve.code(),
            self.crossfade_config.placement.code(),
            self.crossfade_config.short_policy.code(),
            self.crossfade_config.snap_window_samples,
            u8::from(self.crossfade_config.phase_mismatch_warning)
        ));
        for src in self.sources.values() {
            lines.push(format!(
                "SRC\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                src.id.0,
                escape_field(&src.name),
                src.total_frames,
                src.sample_rate_hz,
                src.channel_count,
                src.peak_db.to_bits(),
                src.content_hash_fnv64
            ));
        }
        for lane in self.lanes.values() {
            lines.push(format!(
                "LANE\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                lane.id.0,
                escape_field(&lane.name),
                lane.order_index,
                lane.color_tag,
                u8::from(lane.muted),
                u8::from(lane.solo),
                u8::from(lane.visible)
            ));
            for clip in lane.clips.values() {
                lines.push(format!(
                    "CLIP\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    clip.id.0,
                    clip.lane_id.0,
                    clip.source_id.0,
                    clip.timeline_range.start.0,
                    clip.timeline_range.end.0,
                    clip.source_offset_frames,
                    clip.gain_db.to_bits(),
                    u8::from(clip.invert_phase),
                    u8::from(clip.muted),
                    u8::from(clip.locked)
                ));
            }
        }
        for reg in &self.swipe_regions {
            lines.push(format!(
                "SWIPE\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                reg.id.0,
                reg.lane_id.0,
                reg.range.start.0,
                reg.range.end.0,
                reg.gain_trim_db.to_bits(),
                escape_field(&reg.label),
                u8::from(reg.locked)
            ));
        }
        let body = lines.join("\n");
        let sum = fnv64_bytes(body.as_bytes());
        format!("{body}\nCHECKSUM\t{sum:016x}")
    }

    pub fn decode_manifest(text: &str) -> CompResult<Self> {
        let mut all_lines: Vec<&str> = text.lines().collect();
        if all_lines.len() < 4 {
            return Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                "清单内容过短，无法解析",
            ));
        }
        let checksum_line = all_lines
            .pop()
            .ok_or_else(|| err(CompStitchErrorKind::CorruptedSnapshot, "清单缺少校验和尾行"))?;
        let mut cs_parts = checksum_line.split('\t');
        if cs_parts.next() != Some("CHECKSUM") {
            return Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                "清单尾行不是 CHECKSUM 记录",
            ));
        }
        let target_hex = cs_parts
            .next()
            .ok_or_else(|| err(CompStitchErrorKind::CorruptedSnapshot, "校验和字段缺失"))?;
        let target_sum = u64::from_str_radix(target_hex, 16)
            .map_err(|_| err(CompStitchErrorKind::CorruptedSnapshot, "校验和字段格式非法"))?;
        let body = all_lines.join("\n");
        let actual_sum = fnv64_bytes(body.as_bytes());
        if actual_sum != target_sum {
            return Err(err(
                CompStitchErrorKind::ChecksumMismatch,
                format!("清单校验和不一致：期望 {target_sum:016x}，实际 {actual_sum:016x}"),
            ));
        }
        if all_lines[0] != MANIFEST_HEADER {
            return Err(err(
                CompStitchErrorKind::CorruptedSnapshot,
                format!("清单头标识错误：{}", all_lines[0]),
            ));
        }

        let mut session_name = String::new();
        let mut time_base = TimeBaseConfig::default();
        let mut xfade_cfg = CrossfadeConfig::default();
        let mut sources = Vec::new();
        let mut lanes = Vec::new();
        let mut clips = Vec::new();
        let mut swipes = Vec::new();

        for line in &all_lines[1..] {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.is_empty() {
                continue;
            }
            match parts[0] {
                "SESSION" if parts.len() == 2 => {
                    session_name = unescape_field(parts[1])?;
                }
                "TIMEBASE" if parts.len() == 5 => {
                    time_base = TimeBaseConfig {
                        sample_rate_hz: parse_u32(parts[1], "采样率")?,
                        channel_count: parse_u16(parts[2], "声道数")?,
                        bpm: f64::from_bits(parse_u64(parts[3], "速度")?),
                        ppq: parse_u32(parts[4], "PPQ")?,
                    };
                }
                "XFADE" if parts.len() == 9 => {
                    xfade_cfg = CrossfadeConfig {
                        default_length_ms: f64::from_bits(parse_u64(parts[1], "淡变时长")?),
                        min_length_samples: parse_u64(parts[2], "最小淡变帧")?,
                        max_length_samples: parse_u64(parts[3], "最大淡变帧")?,
                        curve: CrossfadeCurve::from_code(parts[4])?,
                        placement: CrossfadePlacement::from_code(parts[5])?,
                        short_policy: ShortBoundaryPolicy::from_code(parts[6])?,
                        snap_window_samples: parse_u64(parts[7], "吸附窗口")?,
                        phase_mismatch_warning: parse_bool(parts[8], "相位警告")?,
                    };
                }
                "SRC" if parts.len() == 8 => {
                    sources.push(AudioSourceAsset::new(
                        AudioSourceId(parse_u64(parts[1], "素材标识")?),
                        unescape_field(parts[2])?,
                        parse_u64(parts[3], "素材总帧数")?,
                        parse_u32(parts[4], "素材采样率")?,
                        parse_u16(parts[5], "素材声道数")?,
                        f64::from_bits(parse_u64(parts[6], "峰值电平")?),
                        parse_u64(parts[7], "内容哈希")?,
                    )?);
                }
                "LANE" if parts.len() == 8 => {
                    let mut lane = TakeLane::new(
                        TakeLaneId(parse_u64(parts[1], "录轨标识")?),
                        unescape_field(parts[2])?,
                        parse_u32(parts[3], "排序索引")?,
                        parse_u32(parts[4], "颜色标签")?,
                    )?;
                    lane.muted = parse_bool(parts[5], "静音标记")?;
                    lane.solo = parse_bool(parts[6], "独奏标记")?;
                    lane.visible = parse_bool(parts[7], "可见标记")?;
                    lanes.push(lane);
                }
                "CLIP" if parts.len() == 11 => {
                    clips.push(TakeClip {
                        id: TakeClipId(parse_u64(parts[1], "片段标识")?),
                        lane_id: TakeLaneId(parse_u64(parts[2], "片段录轨标识")?),
                        source_id: AudioSourceId(parse_u64(parts[3], "片段素材标识")?),
                        timeline_range: SampleRange::new(
                            parse_u64(parts[4], "片段起点")?,
                            parse_u64(parts[5], "片段终点")?,
                        )?,
                        source_offset_frames: parse_u64(parts[6], "素材偏移")?,
                        gain_db: f64::from_bits(parse_u64(parts[7], "片段增益")?),
                        invert_phase: parse_bool(parts[8], "反相标记")?,
                        muted: parse_bool(parts[9], "片段静音")?,
                        locked: parse_bool(parts[10], "片段锁定")?,
                    });
                }
                "SWIPE" if parts.len() == 8 => {
                    swipes.push(SwipeRegion::new(
                        SwipeRegionId(parse_u64(parts[1], "划选标识")?),
                        TakeLaneId(parse_u64(parts[2], "划选录轨")?),
                        SampleRange::new(
                            parse_u64(parts[3], "划选起点")?,
                            parse_u64(parts[4], "划选终点")?,
                        )?,
                        f64::from_bits(parse_u64(parts[5], "划选微调")?),
                        unescape_field(parts[6])?,
                        parse_bool(parts[7], "划选锁定")?,
                    )?);
                }
                other => {
                    return Err(err(
                        CompStitchErrorKind::CorruptedSnapshot,
                        format!("清单包含未知或字段数量异常的记录：{other}"),
                    ));
                }
            }
        }

        let mut session = CompSession::new(session_name, time_base, CompSessionPolicy::default())?;
        session.crossfade_config = xfade_cfg;
        for src in sources {
            session.register_source(src)?;
        }
        for lane in lanes {
            session.add_lane(lane)?;
        }
        for clip in clips {
            session.add_clip_to_lane(clip)?;
        }
        let max_swipe = match swipes.iter().map(|s| s.id.0).max() {
            Some(v) => v,
            None => 0,
        };
        swipes.sort_by_key(|r| (r.range.start.0, r.range.end.0, r.id.0));
        session.swipe_regions = swipes;
        session.next_swipe_id = max_swipe + 1;
        Ok(session)
    }
}

fn compute_comp_state_checksum(regions: &[SwipeRegion], cfg: &CrossfadeConfig) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_feed_u64(&mut h, cfg.default_length_ms.to_bits());
    fnv_feed_u64(&mut h, cfg.min_length_samples);
    fnv_feed_u64(&mut h, cfg.max_length_samples);
    fnv_feed_str(&mut h, cfg.curve.code());
    fnv_feed_str(&mut h, cfg.placement.code());
    fnv_feed_str(&mut h, cfg.short_policy.code());
    fnv_feed_u64(&mut h, cfg.snap_window_samples);
    fnv_feed_u8(&mut h, u8::from(cfg.phase_mismatch_warning));
    for r in regions {
        fnv_feed_u64(&mut h, r.id.0);
        fnv_feed_u64(&mut h, r.lane_id.0);
        fnv_feed_u64(&mut h, r.range.start.0);
        fnv_feed_u64(&mut h, r.range.end.0);
        fnv_feed_u64(&mut h, r.gain_trim_db.to_bits());
        fnv_feed_str(&mut h, &r.label);
        fnv_feed_u8(&mut h, u8::from(r.locked));
    }
    h
}

fn fnv_feed_u8(h: &mut u64, b: u8) {
    *h ^= b as u64;
    *h = h.wrapping_mul(FNV_PRIME);
}

fn fnv_feed_u16(h: &mut u64, v: u16) {
    for b in v.to_le_bytes() {
        fnv_feed_u8(h, b);
    }
}

fn fnv_feed_u32(h: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        fnv_feed_u8(h, b);
    }
}

fn fnv_feed_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        fnv_feed_u8(h, b);
    }
}

fn fnv_feed_str(h: &mut u64, s: &str) {
    fnv_feed_u64(h, s.len() as u64);
    for b in s.bytes() {
        fnv_feed_u8(h, b);
    }
}

fn fnv64_bytes(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for &b in bytes {
        fnv_feed_u8(&mut h, b);
    }
    h
}

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(escaped: &str) -> CompResult<String> {
    let mut out = String::with_capacity(escaped.len());
    let mut chars = escaped.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                _ => {
                    return Err(err(
                        CompStitchErrorKind::CorruptedSnapshot,
                        "清单转义字符非法",
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_u64(s: &str, label: &str) -> CompResult<u64> {
    s.parse::<u64>().map_err(|_| {
        err(
            CompStitchErrorKind::CorruptedSnapshot,
            format!("清单字段「{label}」不是合法的 u64：{s}"),
        )
    })
}

fn parse_u32(s: &str, label: &str) -> CompResult<u32> {
    s.parse::<u32>().map_err(|_| {
        err(
            CompStitchErrorKind::CorruptedSnapshot,
            format!("清单字段「{label}」不是合法的 u32：{s}"),
        )
    })
}

fn parse_u16(s: &str, label: &str) -> CompResult<u16> {
    s.parse::<u16>().map_err(|_| {
        err(
            CompStitchErrorKind::CorruptedSnapshot,
            format!("清单字段「{label}」不是合法的 u16：{s}"),
        )
    })
}

fn parse_bool(s: &str, label: &str) -> CompResult<bool> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(err(
            CompStitchErrorKind::CorruptedSnapshot,
            format!("清单字段「{label}」不是合法布尔值：{s}"),
        )),
    }
}
