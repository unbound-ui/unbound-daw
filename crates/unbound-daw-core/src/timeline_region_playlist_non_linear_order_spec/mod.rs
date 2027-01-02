use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SUPPORTED_SAMPLE_RATE: u32 = 384_000;
const MIN_SUPPORTED_SAMPLE_RATE: u32 = 8_000;
const MAX_REPEAT_COUNT: u32 = 1_024;
const MAX_NESTING_DEPTH: usize = 32;
const MAX_TOTAL_SEGMENTS: usize = 16_384;
const MAX_TOTAL_JUMPS: usize = 4_096;
const MAX_TAIL_DECAY_SAMPLES: u64 = 48_000 * 60;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistItemId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransitionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RegionColor {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Solo,
    Breakdown,
    Interlude,
    Outro,
    Tag,
    Vamp,
    Custom,
}

impl RegionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Solo => "独奏",
            Self::Breakdown => "分解段",
            Self::Interlude => "间奏",
            Self::Outro => "尾奏",
            Self::Tag => "尾声反复",
            Self::Vamp => "即兴循环段",
            Self::Custom => "自定义段落",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SamplePos(pub u64);

impl SamplePos {
    pub fn saturating_add(self, delta: u64) -> Self {
        Self(self.0.saturating_add(delta))
    }

    pub fn saturating_sub(self, delta: u64) -> Self {
        Self(self.0.saturating_sub(delta))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleRange {
    pub start: SamplePos,
    pub end: SamplePos,
}

impl SampleRange {
    pub fn try_new(start: u64, end: u64) -> Result<Self, PlaylistError> {
        if end <= start {
            return Err(PlaylistError::InvalidSampleRange { start, end });
        }
        Ok(Self {
            start: SamplePos(start),
            end: SamplePos(end),
        })
    }

    pub fn len_samples(self) -> u64 {
        self.end.0.saturating_sub(self.start.0)
    }

    pub fn contains(self, pos: SamplePos) -> bool {
        pos.0 >= self.start.0 && pos.0 < self.end.0
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end.0 && other.start.0 < self.end.0
    }

    pub fn intersection_samples(self, other: Self) -> u64 {
        let s = self.start.0.max(other.start.0);
        let e = self.end.0.min(other.end.0);
        e.saturating_sub(s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(self) -> Result<(), PlaylistError> {
        if self.numerator == 0 || self.numerator > 64 {
            return Err(PlaylistError::InvalidTimeBase(format!(
                "拍号分子超出合法范围（1..=64）：{}",
                self.numerator
            )));
        }
        let valid_den = self.denominator.is_power_of_two() && (1..=64).contains(&self.denominator);
        if !valid_den {
            return Err(PlaylistError::InvalidTimeBase(format!(
                "拍号分母必须为 1..=64 的 2 的幂：{}",
                self.denominator
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeBase {
    pub sample_rate: u32,
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
}

impl TimeBase {
    pub fn try_new(
        sample_rate: u32,
        tempo_bpm: f64,
        time_signature: TimeSignature,
    ) -> Result<Self, PlaylistError> {
        let base = Self {
            sample_rate,
            tempo_bpm,
            time_signature,
        };
        base.validate()?;
        Ok(base)
    }

    pub fn standard_48k_120bpm() -> Self {
        Self {
            sample_rate: 48_000,
            tempo_bpm: 120.0,
            time_signature: TimeSignature::four_four(),
        }
    }

    pub fn validate(self) -> Result<(), PlaylistError> {
        if !(MIN_SUPPORTED_SAMPLE_RATE..=MAX_SUPPORTED_SAMPLE_RATE).contains(&self.sample_rate) {
            return Err(PlaylistError::InvalidTimeBase(format!(
                "采样率超出支持范围（{}..={} Hz）：{}",
                MIN_SUPPORTED_SAMPLE_RATE, MAX_SUPPORTED_SAMPLE_RATE, self.sample_rate
            )));
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm < 20.0 || self.tempo_bpm > 400.0 {
            return Err(PlaylistError::InvalidTimeBase(format!(
                "速度 BPM 必须为有限数值且位于 20.0..=400.0 之间：{}",
                self.tempo_bpm
            )));
        }
        self.time_signature.validate()
    }

    pub fn samples_per_beat(self) -> Result<u64, PlaylistError> {
        self.validate()?;
        let beat_seconds = 60.0 / self.tempo_bpm;
        let quarter_scale = 4.0 / f64::from(self.time_signature.denominator);
        let samples = (beat_seconds * quarter_scale * f64::from(self.sample_rate)).round();
        if !samples.is_finite() || samples < 1.0 {
            return Err(PlaylistError::InvalidTimeBase(
                "每拍采样数计算结果无效".to_string(),
            ));
        }
        Ok(samples as u64)
    }

    pub fn samples_per_bar(self) -> Result<u64, PlaylistError> {
        let spb = self.samples_per_beat()?;
        Ok(spb.saturating_mul(u64::from(self.time_signature.numerator)))
    }

    pub fn ms_to_samples(self, ms: f64) -> Result<u64, PlaylistError> {
        self.validate()?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(PlaylistError::InvalidTimeBase(format!(
                "毫秒时长必须为非负有限数值：{}",
                ms
            )));
        }
        Ok(((ms / 1_000.0) * f64::from(self.sample_rate)).round() as u64)
    }

    pub fn samples_to_ms(self, samples: u64) -> Result<f64, PlaylistError> {
        self.validate()?;
        Ok((samples as f64 / f64::from(self.sample_rate)) * 1_000.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaylistError {
    InvalidTimeBase(String),
    InvalidSampleRange {
        start: u64,
        end: u64,
    },
    EmptyName {
        entity: &'static str,
    },
    DuplicateRegionId(RegionId),
    DuplicatePlaylistId(PlaylistId),
    DuplicateEntryId {
        playlist_id: PlaylistId,
        item_id: PlaylistItemId,
    },
    MissingRegion {
        playlist_id: PlaylistId,
        item_id: PlaylistItemId,
        region_id: RegionId,
    },
    MissingSubPlaylist {
        playlist_id: PlaylistId,
        item_id: PlaylistItemId,
        target_playlist_id: PlaylistId,
    },
    MissingRootPlaylist(PlaylistId),
    MissingJumpTarget {
        playlist_id: PlaylistId,
        item_id: PlaylistItemId,
        target_item_id: PlaylistItemId,
    },
    InvalidRepeatCount {
        item_id: PlaylistItemId,
        count: u32,
        reason: &'static str,
    },
    InvalidTailDecay {
        region_id: RegionId,
        tail_samples: u64,
    },
    InvalidGainDb {
        item_id: PlaylistItemId,
        gain_db_milli: i32,
    },
    InvalidCrossfadeWindow {
        seam_index: usize,
        reason: String,
    },
    AdjacentSeamCollision {
        first_seam: usize,
        second_seam: usize,
        segment_index: usize,
        segment_len: u64,
        required_samples: u64,
    },
    CircularPlaylistDependency {
        cycle_path: Vec<PlaylistId>,
        cycle_labels: Vec<String>,
    },
    NestingDepthExceeded {
        playlist_id: PlaylistId,
        depth: usize,
        max_depth: usize,
    },
    SegmentLimitExceeded {
        limit: usize,
    },
    JumpLimitExceeded {
        limit: usize,
    },
    EmptyFlattenedTimeline {
        playlist_id: PlaylistId,
    },
    InvalidJumpConfiguration {
        item_id: PlaylistItemId,
        reason: &'static str,
    },
    EmptyDocumentOperation(String),
}

impl fmt::Display for PlaylistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeBase(msg) => write!(f, "时间基配置无效：{}", msg),
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样区间无效：结束点 {} 必须大于起始点 {}", end, start)
            }
            Self::EmptyName { entity } => write!(f, "{}名称不能为空", entity),
            Self::DuplicateRegionId(id) => write!(f, "存在重复的段落区域标识：{}", id.0),
            Self::DuplicatePlaylistId(id) => write!(f, "存在重复的播放列表标识：{}", id.0),
            Self::DuplicateEntryId {
                playlist_id,
                item_id,
            } => write!(
                f,
                "播放列表 {} 中存在重复的条目标识：{}",
                playlist_id.0, item_id.0
            ),
            Self::MissingRegion {
                playlist_id,
                item_id,
                region_id,
            } => write!(
                f,
                "播放列表 {} 条目 {} 引用的段落区域 {} 不存在",
                playlist_id.0, item_id.0, region_id.0
            ),
            Self::MissingSubPlaylist {
                playlist_id,
                item_id,
                target_playlist_id,
            } => write!(
                f,
                "播放列表 {} 条目 {} 引用的子播放列表 {} 不存在",
                playlist_id.0, item_id.0, target_playlist_id.0
            ),
            Self::MissingRootPlaylist(id) => write!(f, "指定的根播放列表 {} 不存在", id.0),
            Self::MissingJumpTarget {
                playlist_id,
                item_id,
                target_item_id,
            } => write!(
                f,
                "播放列表 {} 条目 {} 的跳转目标条目 {} 不存在",
                playlist_id.0, item_id.0, target_item_id.0
            ),
            Self::InvalidRepeatCount {
                item_id,
                count,
                reason,
            } => write!(f, "条目 {} 重复次数 {} 无效：{}", item_id.0, count, reason),
            Self::InvalidTailDecay {
                region_id,
                tail_samples,
            } => write!(
                f,
                "段落区域 {} 尾音衰减长度 {} 超过上限 {}",
                region_id.0, tail_samples, MAX_TAIL_DECAY_SAMPLES
            ),
            Self::InvalidGainDb {
                item_id,
                gain_db_milli,
            } => write!(
                f,
                "条目 {} 增益毫分贝 {} 超出允许范围（-60000..=12000）",
                item_id.0, gain_db_milli
            ),
            Self::InvalidCrossfadeWindow { seam_index, reason } => {
                write!(f, "接缝 {} 交叉淡化窗口校验失败：{}", seam_index, reason)
            }
            Self::AdjacentSeamCollision {
                first_seam,
                second_seam,
                segment_index,
                segment_len,
                required_samples,
            } => write!(
                f,
                "相邻接缝 {} 与 {} 在分段 {} 处发生窗口重叠冲突（分段长度 {}，需要至少 {}）",
                first_seam, second_seam, segment_index, segment_len, required_samples
            ),
            Self::CircularPlaylistDependency { cycle_labels, .. } => {
                write!(
                    f,
                    "检测到嵌套子播放列表循环依赖：{}",
                    cycle_labels.join(" -> ")
                )
            }
            Self::NestingDepthExceeded {
                playlist_id,
                depth,
                max_depth,
            } => write!(
                f,
                "播放列表 {} 嵌套深度 {} 超过上限 {}",
                playlist_id.0, depth, max_depth
            ),
            Self::SegmentLimitExceeded { limit } => {
                write!(f, "展平后的线性分段数量超过上限 {}", limit)
            }
            Self::JumpLimitExceeded { limit } => {
                write!(f, "非线性跳转执行次数超过上限 {}，已拦截潜在死循环", limit)
            }
            Self::EmptyFlattenedTimeline { playlist_id } => {
                write!(f, "播放列表 {} 展平后没有任何可播放分段", playlist_id.0)
            }
            Self::InvalidJumpConfiguration { item_id, reason } => {
                write!(f, "条目 {} 跳转配置无效：{}", item_id.0, reason)
            }
            Self::EmptyDocumentOperation(msg) => write!(f, "编排操作无效：{}", msg),
        }
    }
}

impl Error for PlaylistError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionDefinition {
    pub id: RegionId,
    pub name: String,
    pub kind: RegionKind,
    pub range: SampleRange,
    pub tail_decay_samples: u64,
    pub lead_in_samples: u64,
    pub default_crossfade_samples: u64,
    pub color: RegionColor,
    pub tags: BTreeSet<String>,
    pub locked: bool,
}

impl RegionDefinition {
    pub fn try_new(
        id: RegionId,
        name: impl Into<String>,
        kind: RegionKind,
        range: SampleRange,
    ) -> Result<Self, PlaylistError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(PlaylistError::EmptyName {
                entity: "段落区域"
            });
        }
        Ok(Self {
            id,
            name,
            kind,
            range,
            tail_decay_samples: 0,
            lead_in_samples: 0,
            default_crossfade_samples: 0,
            color: RegionColor::from_rgb(76, 148, 224),
            tags: BTreeSet::new(),
            locked: false,
        })
    }

    pub fn with_tail_decay(mut self, tail_samples: u64) -> Result<Self, PlaylistError> {
        if tail_samples > MAX_TAIL_DECAY_SAMPLES {
            return Err(PlaylistError::InvalidTailDecay {
                region_id: self.id,
                tail_samples,
            });
        }
        self.tail_decay_samples = tail_samples;
        Ok(self)
    }

    pub fn with_lead_in(mut self, lead_in_samples: u64) -> Self {
        self.lead_in_samples = lead_in_samples;
        self
    }

    pub fn with_default_crossfade(mut self, fade_samples: u64) -> Self {
        self.default_crossfade_samples = fade_samples;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        let t = tag.into();
        if !t.trim().is_empty() {
            self.tags.insert(t);
        }
        self
    }

    pub fn with_color(mut self, color: RegionColor) -> Self {
        self.color = color;
        self
    }

    pub fn duration_samples(&self) -> u64 {
        self.range.len_samples()
    }

    pub fn validate(&self) -> Result<(), PlaylistError> {
        if self.name.trim().is_empty() {
            return Err(PlaylistError::EmptyName {
                entity: "段落区域"
            });
        }
        if self.range.end.0 <= self.range.start.0 {
            return Err(PlaylistError::InvalidSampleRange {
                start: self.range.start.0,
                end: self.range.end.0,
            });
        }
        if self.tail_decay_samples > MAX_TAIL_DECAY_SAMPLES {
            return Err(PlaylistError::InvalidTailDecay {
                region_id: self.id,
                tail_samples: self.tail_decay_samples,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatSpec {
    Once,
    Count(u32),
    LoopUntilCue { min_loops: u32, max_loops: u32 },
}

impl RepeatSpec {
    pub fn validate(self, item_id: PlaylistItemId) -> Result<(), PlaylistError> {
        match self {
            Self::Once => Ok(()),
            Self::Count(n) => {
                if n == 0 {
                    return Err(PlaylistError::InvalidRepeatCount {
                        item_id,
                        count: n,
                        reason: "重复次数不能为 0",
                    });
                }
                if n > MAX_REPEAT_COUNT {
                    return Err(PlaylistError::InvalidRepeatCount {
                        item_id,
                        count: n,
                        reason: "重复次数超过最大允许上限",
                    });
                }
                Ok(())
            }
            Self::LoopUntilCue {
                min_loops,
                max_loops,
            } => {
                if min_loops == 0 || max_loops == 0 {
                    return Err(PlaylistError::InvalidRepeatCount {
                        item_id,
                        count: max_loops,
                        reason: "循环最小与最大次数均不能为 0",
                    });
                }
                if min_loops > max_loops {
                    return Err(PlaylistError::InvalidRepeatCount {
                        item_id,
                        count: max_loops,
                        reason: "最小循环次数不能大于最大循环次数",
                    });
                }
                if max_loops > MAX_REPEAT_COUNT {
                    return Err(PlaylistError::InvalidRepeatCount {
                        item_id,
                        count: max_loops,
                        reason: "最大循环次数超过允许上限",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn resolve_passes(self, item_id: PlaylistItemId, ctx: &EvaluationContext) -> u32 {
        match self {
            Self::Once => 1,
            Self::Count(n) => n,
            Self::LoopUntilCue {
                min_loops,
                max_loops,
            } => {
                if let Some(override_loops) = ctx.cue_loop_overrides.get(&item_id) {
                    (*override_loops).clamp(min_loops, max_loops)
                } else {
                    min_loops
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConditionRule {
    Always,
    Skip,
    MuteAudio,
    PlayOnlyOnPass(u32),
    SkipOnPass(u32),
    SkipOnFinalPass,
    MuteOnFinalPass,
    PlayIfFlagSet(String),
    SkipIfFlagSet(String),
    MuteIfFlagSet(String),
    PlayIfCounterAtLeast { key: String, min_value: u64 },
    SkipIfCounterExceeds { key: String, max_value: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionAction {
    Play,
    PlayMuted,
    Skip,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvaluationContext {
    pub flags: BTreeSet<String>,
    pub counters: BTreeMap<String, u64>,
    pub cue_loop_overrides: BTreeMap<PlaylistItemId, u32>,
    pub global_skip_tags: BTreeSet<String>,
    pub global_mute_tags: BTreeSet<String>,
    pub bypass_conditions: bool,
}

impl EvaluationContext {
    pub fn with_flag(mut self, flag: impl Into<String>) -> Self {
        self.flags.insert(flag.into());
        self
    }

    pub fn with_counter(mut self, key: impl Into<String>, value: u64) -> Self {
        self.counters.insert(key.into(), value);
        self
    }

    pub fn with_cue_loops(mut self, item_id: PlaylistItemId, loops: u32) -> Self {
        self.cue_loop_overrides.insert(item_id, loops);
        self
    }

    pub fn with_skip_tag(mut self, tag: impl Into<String>) -> Self {
        self.global_skip_tags.insert(tag.into());
        self
    }

    pub fn with_mute_tag(mut self, tag: impl Into<String>) -> Self {
        self.global_mute_tags.insert(tag.into());
        self
    }
}

pub fn evaluate_entry_action(
    entry: &PlaylistEntry,
    region_tags: Option<&BTreeSet<String>>,
    pass_index: u32,
    total_passes: u32,
    ctx: &EvaluationContext,
) -> ExecutionAction {
    if entry.skip_override {
        return ExecutionAction::Skip;
    }
    if let Some(tags) = region_tags {
        if tags.iter().any(|t| ctx.global_skip_tags.contains(t)) {
            return ExecutionAction::Skip;
        }
    }
    if entry.tags.iter().any(|t| ctx.global_skip_tags.contains(t)) {
        return ExecutionAction::Skip;
    }

    let mut muted = entry.mute_override;
    if let Some(tags) = region_tags {
        if tags.iter().any(|t| ctx.global_mute_tags.contains(t)) {
            muted = true;
        }
    }
    if entry.tags.iter().any(|t| ctx.global_mute_tags.contains(t)) {
        muted = true;
    }

    if ctx.bypass_conditions {
        return if muted {
            ExecutionAction::PlayMuted
        } else {
            ExecutionAction::Play
        };
    }

    match &entry.condition {
        ConditionRule::Always => {}
        ConditionRule::Skip => return ExecutionAction::Skip,
        ConditionRule::MuteAudio => muted = true,
        ConditionRule::PlayOnlyOnPass(target) => {
            if pass_index != *target {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::SkipOnPass(target) => {
            if pass_index == *target {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::SkipOnFinalPass => {
            if pass_index == total_passes {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::MuteOnFinalPass => {
            if pass_index == total_passes {
                muted = true;
            }
        }
        ConditionRule::PlayIfFlagSet(flag) => {
            if !ctx.flags.contains(flag) {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::SkipIfFlagSet(flag) => {
            if ctx.flags.contains(flag) {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::MuteIfFlagSet(flag) => {
            if ctx.flags.contains(flag) {
                muted = true;
            }
        }
        ConditionRule::PlayIfCounterAtLeast { key, min_value } => {
            let current = match ctx.counters.get(key) {
                Some(v) => *v,
                None => 0,
            };
            if current < *min_value {
                return ExecutionAction::Skip;
            }
        }
        ConditionRule::SkipIfCounterExceeds { key, max_value } => {
            let current = match ctx.counters.get(key) {
                Some(v) => *v,
                None => 0,
            };
            if current > *max_value {
                return ExecutionAction::Skip;
            }
        }
    }

    if muted {
        ExecutionAction::PlayMuted
    } else {
        ExecutionAction::Play
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
    ConstantGainDip,
}

impl CrossfadeCurve {
    pub fn evaluate_gains(self, normalized_t: f64) -> CrossfadeGainPair {
        let t = if normalized_t.is_finite() {
            normalized_t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (fade_out, fade_in) = match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                (1.0 - smooth, smooth)
            }
            Self::Exponential => {
                let in_g = t * t;
                let out_g = (1.0 - t) * (1.0 - t);
                (out_g, in_g)
            }
            Self::Logarithmic => {
                let in_g = t.sqrt();
                let out_g = (1.0 - t).sqrt();
                (out_g, in_g)
            }
            Self::ConstantGainDip => {
                let in_g = if t <= 0.5 { 0.0 } else { (t - 0.5) * 2.0 };
                let out_g = if t >= 0.5 { 0.0 } else { (0.5 - t) * 2.0 };
                (out_g, in_g)
            }
        };
        CrossfadeGainPair {
            t,
            fade_out,
            fade_in,
            power_sum: fade_out * fade_out + fade_in * fade_in,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfadeGainPair {
    pub t: f64,
    pub fade_out: f64,
    pub fade_in: f64,
    pub power_sum: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    Centered,
    PreRoll,
    PostRoll,
    EndAligned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadePolicy {
    StrictError,
    ClampToHalfSegment,
    ClampToAdjacentSeam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionMode {
    HardCut,
    QuantizedBarBoundary,
    QuantizedBeatBoundary,
    ZeroCrossingAligned,
    CrossfadeOverlap {
        fade_samples: u64,
        curve: CrossfadeCurve,
        alignment: CrossfadeAlignment,
    },
}

impl TransitionMode {
    pub fn crossfade(fade_samples: u64, curve: CrossfadeCurve) -> Self {
        Self::CrossfadeOverlap {
            fade_samples,
            curve,
            alignment: CrossfadeAlignment::Centered,
        }
    }

    pub fn is_crossfade(self) -> bool {
        matches!(self, Self::CrossfadeOverlap { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JumpTrigger {
    Unconditional,
    AfterPass(u32),
    IfFlagSet(String),
    IfCounterAtLeast { key: String, min_value: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaylistEntryKind {
    RegionRef {
        region_id: RegionId,
    },
    SubPlaylistRef {
        playlist_id: PlaylistId,
    },
    JumpToEntry {
        target_item_id: PlaylistItemId,
        trigger: JumpTrigger,
        max_jumps: u32,
    },
    StopMarker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub id: PlaylistItemId,
    pub label: String,
    pub kind: PlaylistEntryKind,
    pub repeat: RepeatSpec,
    pub condition: ConditionRule,
    pub transition_to_next: TransitionMode,
    pub gain_db_milli: i32,
    pub mute_override: bool,
    pub skip_override: bool,
    pub tags: BTreeSet<String>,
}

impl PlaylistEntry {
    pub fn region(id: PlaylistItemId, label: impl Into<String>, region_id: RegionId) -> Self {
        Self {
            id,
            label: label.into(),
            kind: PlaylistEntryKind::RegionRef { region_id },
            repeat: RepeatSpec::Once,
            condition: ConditionRule::Always,
            transition_to_next: TransitionMode::HardCut,
            gain_db_milli: 0,
            mute_override: false,
            skip_override: false,
            tags: BTreeSet::new(),
        }
    }

    pub fn sub_playlist(
        id: PlaylistItemId,
        label: impl Into<String>,
        playlist_id: PlaylistId,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            kind: PlaylistEntryKind::SubPlaylistRef { playlist_id },
            repeat: RepeatSpec::Once,
            condition: ConditionRule::Always,
            transition_to_next: TransitionMode::HardCut,
            gain_db_milli: 0,
            mute_override: false,
            skip_override: false,
            tags: BTreeSet::new(),
        }
    }

    pub fn jump(
        id: PlaylistItemId,
        label: impl Into<String>,
        target_item_id: PlaylistItemId,
        trigger: JumpTrigger,
        max_jumps: u32,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            kind: PlaylistEntryKind::JumpToEntry {
                target_item_id,
                trigger,
                max_jumps,
            },
            repeat: RepeatSpec::Once,
            condition: ConditionRule::Always,
            transition_to_next: TransitionMode::HardCut,
            gain_db_milli: 0,
            mute_override: false,
            skip_override: false,
            tags: BTreeSet::new(),
        }
    }

    pub fn stop_marker(id: PlaylistItemId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            kind: PlaylistEntryKind::StopMarker,
            repeat: RepeatSpec::Once,
            condition: ConditionRule::Always,
            transition_to_next: TransitionMode::HardCut,
            gain_db_milli: 0,
            mute_override: false,
            skip_override: false,
            tags: BTreeSet::new(),
        }
    }

    pub fn with_repeat(mut self, repeat: RepeatSpec) -> Self {
        self.repeat = repeat;
        self
    }

    pub fn with_condition(mut self, condition: ConditionRule) -> Self {
        self.condition = condition;
        self
    }

    pub fn with_transition(mut self, transition: TransitionMode) -> Self {
        self.transition_to_next = transition;
        self
    }

    pub fn with_gain_db_milli(mut self, gain_db_milli: i32) -> Self {
        self.gain_db_milli = gain_db_milli;
        self
    }

    pub fn with_mute(mut self, mute: bool) -> Self {
        self.mute_override = mute;
        self
    }

    pub fn with_skip(mut self, skip: bool) -> Self {
        self.skip_override = skip;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        let t = tag.into();
        if !t.trim().is_empty() {
            self.tags.insert(t);
        }
        self
    }

    pub fn validate(&self) -> Result<(), PlaylistError> {
        if self.label.trim().is_empty() {
            return Err(PlaylistError::EmptyName {
                entity: "播放列表条目",
            });
        }
        self.repeat.validate(self.id)?;
        if self.gain_db_milli < -60_000 || self.gain_db_milli > 12_000 {
            return Err(PlaylistError::InvalidGainDb {
                item_id: self.id,
                gain_db_milli: self.gain_db_milli,
            });
        }
        if let PlaylistEntryKind::JumpToEntry {
            target_item_id,
            max_jumps,
            ..
        } = self.kind
        {
            if max_jumps == 0 || max_jumps > MAX_REPEAT_COUNT {
                return Err(PlaylistError::InvalidJumpConfiguration {
                    item_id: self.id,
                    reason: "单条跳转最大触发次数必须在 1..=1024 之间",
                });
            }
            if target_item_id == self.id {
                return Err(PlaylistError::InvalidJumpConfiguration {
                    item_id: self.id,
                    reason: "跳转条目不能指向自身",
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionPlaylist {
    pub id: PlaylistId,
    pub name: String,
    pub entries: Vec<PlaylistEntry>,
}

impl RegionPlaylist {
    pub fn try_new(id: PlaylistId, name: impl Into<String>) -> Result<Self, PlaylistError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(PlaylistError::EmptyName {
                entity: "播放列表"
            });
        }
        Ok(Self {
            id,
            name,
            entries: Vec::new(),
        })
    }

    pub fn push_entry(&mut self, entry: PlaylistEntry) -> Result<(), PlaylistError> {
        entry.validate()?;
        if self.entries.iter().any(|e| e.id == entry.id) {
            return Err(PlaylistError::DuplicateEntryId {
                playlist_id: self.id,
                item_id: entry.id,
            });
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn move_entry(&mut self, from_index: usize, to_index: usize) -> Result<(), PlaylistError> {
        if from_index >= self.entries.len() || to_index >= self.entries.len() {
            return Err(PlaylistError::EmptyDocumentOperation(
                "移动条目索引越界".to_string(),
            ));
        }
        let item = self.entries.remove(from_index);
        self.entries.insert(to_index, item);
        Ok(())
    }

    pub fn remove_entry(
        &mut self,
        item_id: PlaylistItemId,
    ) -> Result<PlaylistEntry, PlaylistError> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == item_id) {
            Ok(self.entries.remove(pos))
        } else {
            Err(PlaylistError::EmptyDocumentOperation(format!(
                "待移除的条目 {} 不存在",
                item_id.0
            )))
        }
    }

    pub fn sub_playlist_deps(&self) -> BTreeSet<PlaylistId> {
        let mut deps = BTreeSet::new();
        for entry in &self.entries {
            if let PlaylistEntryKind::SubPlaylistRef { playlist_id } = entry.kind {
                deps.insert(playlist_id);
            }
        }
        deps
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistDocument {
    pub time_base: TimeBase,
    pub regions: BTreeMap<RegionId, RegionDefinition>,
    pub playlists: BTreeMap<PlaylistId, RegionPlaylist>,
    pub crossfade_policy: CrossfadePolicy,
    pub max_nesting_depth: usize,
    pub max_total_segments: usize,
    pub max_total_jumps: usize,
}

impl PlaylistDocument {
    pub fn new(time_base: TimeBase) -> Result<Self, PlaylistError> {
        time_base.validate()?;
        Ok(Self {
            time_base,
            regions: BTreeMap::new(),
            playlists: BTreeMap::new(),
            crossfade_policy: CrossfadePolicy::StrictError,
            max_nesting_depth: MAX_NESTING_DEPTH,
            max_total_segments: MAX_TOTAL_SEGMENTS,
            max_total_jumps: MAX_TOTAL_JUMPS,
        })
    }

    pub fn add_region(&mut self, region: RegionDefinition) -> Result<(), PlaylistError> {
        region.validate()?;
        if self.regions.contains_key(&region.id) {
            return Err(PlaylistError::DuplicateRegionId(region.id));
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn add_playlist(&mut self, playlist: RegionPlaylist) -> Result<(), PlaylistError> {
        if playlist.name.trim().is_empty() {
            return Err(PlaylistError::EmptyName {
                entity: "播放列表"
            });
        }
        if self.playlists.contains_key(&playlist.id) {
            return Err(PlaylistError::DuplicatePlaylistId(playlist.id));
        }
        let mut seen = BTreeSet::new();
        for entry in &playlist.entries {
            entry.validate()?;
            if !seen.insert(entry.id) {
                return Err(PlaylistError::DuplicateEntryId {
                    playlist_id: playlist.id,
                    item_id: entry.id,
                });
            }
        }
        self.playlists.insert(playlist.id, playlist);
        Ok(())
    }

    pub fn audit_graph(&self) -> Result<PlaylistGraphAudit, PlaylistError> {
        self.time_base.validate()?;
        for region in self.regions.values() {
            region.validate()?;
        }

        for playlist in self.playlists.values() {
            let mut local_ids = BTreeSet::new();
            for entry in &playlist.entries {
                entry.validate()?;
                if !local_ids.insert(entry.id) {
                    return Err(PlaylistError::DuplicateEntryId {
                        playlist_id: playlist.id,
                        item_id: entry.id,
                    });
                }
            }
            for entry in &playlist.entries {
                match &entry.kind {
                    PlaylistEntryKind::RegionRef { region_id } => {
                        if !self.regions.contains_key(region_id) {
                            return Err(PlaylistError::MissingRegion {
                                playlist_id: playlist.id,
                                item_id: entry.id,
                                region_id: *region_id,
                            });
                        }
                    }
                    PlaylistEntryKind::SubPlaylistRef {
                        playlist_id: target_pid,
                    } => {
                        if !self.playlists.contains_key(target_pid) {
                            return Err(PlaylistError::MissingSubPlaylist {
                                playlist_id: playlist.id,
                                item_id: entry.id,
                                target_playlist_id: *target_pid,
                            });
                        }
                    }
                    PlaylistEntryKind::JumpToEntry { target_item_id, .. } => {
                        if !local_ids.contains(target_item_id) {
                            return Err(PlaylistError::MissingJumpTarget {
                                playlist_id: playlist.id,
                                item_id: entry.id,
                                target_item_id: *target_item_id,
                            });
                        }
                    }
                    PlaylistEntryKind::StopMarker => {}
                }
            }
        }

        let mut color: BTreeMap<PlaylistId, u8> = BTreeMap::new();
        let mut stack: Vec<PlaylistId> = Vec::new();
        let mut topo_order: Vec<PlaylistId> = Vec::new();
        let mut max_depth_observed = 0usize;

        let all_ids: Vec<PlaylistId> = self.playlists.keys().copied().collect();
        for &pid in &all_ids {
            if match color.get(&pid) {
                Some(v) => *v,
                None => 0,
            } == 0
            {
                self.dfs_detect_cycle(
                    pid,
                    &mut color,
                    &mut stack,
                    &mut topo_order,
                    &mut max_depth_observed,
                )?;
            }
        }

        let mut depth_memo: BTreeMap<PlaylistId, usize> = BTreeMap::new();
        for pid in &all_ids {
            let d = self.compute_dag_depth(*pid, &mut depth_memo);
            if d > max_depth_observed {
                max_depth_observed = d;
            }
        }

        let mut total_entries = 0usize;
        let mut total_sub_refs = 0usize;
        let mut total_jumps = 0usize;
        for pl in self.playlists.values() {
            total_entries += pl.entries.len();
            for e in &pl.entries {
                match e.kind {
                    PlaylistEntryKind::SubPlaylistRef { .. } => total_sub_refs += 1,
                    PlaylistEntryKind::JumpToEntry { .. } => total_jumps += 1,
                    _ => {}
                }
            }
        }

        Ok(PlaylistGraphAudit {
            region_count: self.regions.len(),
            playlist_count: self.playlists.len(),
            total_entries,
            total_sub_refs,
            total_jumps,
            max_depth_observed,
            topological_order: topo_order,
        })
    }

    fn compute_dag_depth(&self, pid: PlaylistId, memo: &mut BTreeMap<PlaylistId, usize>) -> usize {
        if let Some(cached) = memo.get(&pid) {
            return *cached;
        }
        let mut max_child = 0usize;
        if let Some(playlist) = self.playlists.get(&pid) {
            for dep in playlist.sub_playlist_deps() {
                let d = self.compute_dag_depth(dep, memo);
                if d > max_child {
                    max_child = d;
                }
            }
        }
        let depth = 1 + max_child;
        memo.insert(pid, depth);
        depth
    }

    fn dfs_detect_cycle(
        &self,
        pid: PlaylistId,
        color: &mut BTreeMap<PlaylistId, u8>,
        stack: &mut Vec<PlaylistId>,
        topo_order: &mut Vec<PlaylistId>,
        max_depth_observed: &mut usize,
    ) -> Result<(), PlaylistError> {
        color.insert(pid, 1);
        stack.push(pid);
        if stack.len() > *max_depth_observed {
            *max_depth_observed = stack.len();
        }
        if stack.len() > self.max_nesting_depth {
            return Err(PlaylistError::NestingDepthExceeded {
                playlist_id: pid,
                depth: stack.len(),
                max_depth: self.max_nesting_depth,
            });
        }

        if let Some(playlist) = self.playlists.get(&pid) {
            for dep in playlist.sub_playlist_deps() {
                let dep_color = match color.get(&dep) {
                    Some(v) => *v,
                    None => 0,
                };
                if dep_color == 1 {
                    let start_idx = match stack.iter().position(|id| *id == dep) {
                        Some(v) => v,
                        None => 0,
                    };
                    let mut cycle_path: Vec<PlaylistId> = stack[start_idx..].to_vec();
                    cycle_path.push(dep);
                    let cycle_labels: Vec<String> = cycle_path
                        .iter()
                        .map(|cid| {
                            let name = match self.playlists.get(cid) {
                                Some(p) => p.name.as_str(),
                                None => "未知列表",
                            };
                            format!("{}({})", name, cid.0)
                        })
                        .collect();
                    return Err(PlaylistError::CircularPlaylistDependency {
                        cycle_path,
                        cycle_labels,
                    });
                }
                if dep_color == 0 {
                    self.dfs_detect_cycle(dep, color, stack, topo_order, max_depth_observed)?;
                }
            }
        }

        stack.pop();
        color.insert(pid, 2);
        topo_order.push(pid);
        Ok(())
    }

    pub fn flatten(
        &self,
        root_playlist_id: PlaylistId,
        ctx: &EvaluationContext,
    ) -> Result<LinearTimelinePlan, PlaylistError> {
        self.audit_graph()?;
        if !self.playlists.contains_key(&root_playlist_id) {
            return Err(PlaylistError::MissingRootPlaylist(root_playlist_id));
        }

        let mut raw_segments: Vec<RawSegment> = Vec::new();
        let mut playlist_stack: Vec<PlaylistId> = Vec::new();
        let mut skipped_entry_count = 0usize;
        let mut jump_count = 0usize;
        let mut stop_requested = false;

        self.flatten_playlist(
            root_playlist_id,
            None,
            &mut playlist_stack,
            ctx,
            &mut raw_segments,
            &mut skipped_entry_count,
            &mut jump_count,
            &mut stop_requested,
        )?;

        if raw_segments.is_empty() {
            return Err(PlaylistError::EmptyFlattenedTimeline {
                playlist_id: root_playlist_id,
            });
        }

        let (segments, seams) = self.build_linear_segments_and_seams(&raw_segments)?;
        let total_duration_samples = match segments.last() {
            Some(s) => s.linear_range.end.0,
            None => 0,
        };
        let mut audible_duration_samples = 0u64;
        let mut muted_duration_samples = 0u64;
        for seg in &segments {
            let len = seg.linear_range.len_samples();
            if seg.muted {
                muted_duration_samples = muted_duration_samples.saturating_add(len);
            } else {
                audible_duration_samples = audible_duration_samples.saturating_add(len);
            }
        }

        let checksum_fnv64 = compute_plan_checksum(
            root_playlist_id,
            self.time_base.sample_rate,
            &segments,
            &seams,
        );

        Ok(LinearTimelinePlan {
            root_playlist_id,
            sample_rate: self.time_base.sample_rate,
            segments,
            seams,
            total_duration_samples,
            audible_duration_samples,
            muted_duration_samples,
            skipped_entry_count,
            jump_count,
            checksum_fnv64,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn flatten_playlist(
        &self,
        playlist_id: PlaylistId,
        incoming_jump_from: Option<PlaylistItemId>,
        playlist_stack: &mut Vec<PlaylistId>,
        ctx: &EvaluationContext,
        raw_segments: &mut Vec<RawSegment>,
        skipped_entry_count: &mut usize,
        jump_count: &mut usize,
        stop_requested: &mut bool,
    ) -> Result<(), PlaylistError> {
        if playlist_stack.len() >= self.max_nesting_depth {
            return Err(PlaylistError::NestingDepthExceeded {
                playlist_id,
                depth: playlist_stack.len() + 1,
                max_depth: self.max_nesting_depth,
            });
        }
        playlist_stack.push(playlist_id);
        let playlist = match self.playlists.get(&playlist_id) {
            Some(pl) => pl,
            None => {
                playlist_stack.pop();
                return Err(PlaylistError::MissingRootPlaylist(playlist_id));
            }
        };

        let mut jump_counts: BTreeMap<PlaylistItemId, u32> = BTreeMap::new();
        let mut cursor = 0usize;
        let mut pending_jump_from = incoming_jump_from;

        while cursor < playlist.entries.len() {
            if *stop_requested {
                break;
            }
            let entry = &playlist.entries[cursor];
            let total_passes = entry.repeat.resolve_passes(entry.id, ctx);

            match &entry.kind {
                PlaylistEntryKind::RegionRef { region_id } => {
                    let region = match self.regions.get(region_id) {
                        Some(r) => r,
                        None => {
                            playlist_stack.pop();
                            return Err(PlaylistError::MissingRegion {
                                playlist_id,
                                item_id: entry.id,
                                region_id: *region_id,
                            });
                        }
                    };
                    let mut executed_any = false;
                    for pass in 1..=total_passes {
                        let action = evaluate_entry_action(
                            entry,
                            Some(&region.tags),
                            pass,
                            total_passes,
                            ctx,
                        );
                        match action {
                            ExecutionAction::Skip => {
                                *skipped_entry_count += 1;
                            }
                            ExecutionAction::Play | ExecutionAction::PlayMuted => {
                                if raw_segments.len() >= self.max_total_segments {
                                    playlist_stack.pop();
                                    return Err(PlaylistError::SegmentLimitExceeded {
                                        limit: self.max_total_segments,
                                    });
                                }
                                let is_last_pass = pass == total_passes;
                                let transition = if is_last_pass {
                                    entry.transition_to_next
                                } else if region.default_crossfade_samples > 0 {
                                    TransitionMode::crossfade(
                                        region.default_crossfade_samples,
                                        CrossfadeCurve::EqualPower,
                                    )
                                } else {
                                    entry.transition_to_next
                                };
                                raw_segments.push(RawSegment {
                                    source_playlist_stack: playlist_stack.clone(),
                                    source_entry_id: entry.id,
                                    region_id: region.id,
                                    region_name: region.name.clone(),
                                    region_kind: region.kind,
                                    pass_index: pass,
                                    total_passes,
                                    muted: action == ExecutionAction::PlayMuted,
                                    source_range: region.range,
                                    tail_carryover_samples: region.tail_decay_samples,
                                    gain_db_milli: entry.gain_db_milli,
                                    transition_to_next: transition,
                                    jump_from_entry_id: pending_jump_from.take(),
                                });
                                executed_any = true;
                            }
                        }
                    }
                    if !executed_any {
                        pending_jump_from = None;
                    }
                    cursor += 1;
                }
                PlaylistEntryKind::SubPlaylistRef {
                    playlist_id: child_pid,
                } => {
                    for pass in 1..=total_passes {
                        let action = evaluate_entry_action(entry, None, pass, total_passes, ctx);
                        match action {
                            ExecutionAction::Skip => {
                                *skipped_entry_count += 1;
                            }
                            ExecutionAction::Play | ExecutionAction::PlayMuted => {
                                let before_len = raw_segments.len();
                                self.flatten_playlist(
                                    *child_pid,
                                    pending_jump_from.take(),
                                    playlist_stack,
                                    ctx,
                                    raw_segments,
                                    skipped_entry_count,
                                    jump_count,
                                    stop_requested,
                                )?;
                                if action == ExecutionAction::PlayMuted {
                                    for seg in &mut raw_segments[before_len..] {
                                        seg.muted = true;
                                    }
                                }
                                if entry.gain_db_milli != 0 {
                                    for seg in &mut raw_segments[before_len..] {
                                        seg.gain_db_milli =
                                            seg.gain_db_milli.saturating_add(entry.gain_db_milli);
                                    }
                                }
                                if *stop_requested {
                                    break;
                                }
                            }
                        }
                    }
                    cursor += 1;
                }
                PlaylistEntryKind::JumpToEntry {
                    target_item_id,
                    trigger,
                    max_jumps,
                } => {
                    let used = match jump_counts.get(&entry.id) {
                        Some(v) => *v,
                        None => 0,
                    };
                    let action = evaluate_entry_action(entry, None, 1, 1, ctx);
                    let condition_ok = action != ExecutionAction::Skip
                        && match trigger {
                            JumpTrigger::Unconditional => true,
                            JumpTrigger::AfterPass(target_pass) => used + 1 >= *target_pass,
                            JumpTrigger::IfFlagSet(flag) => ctx.flags.contains(flag),
                            JumpTrigger::IfCounterAtLeast { key, min_value } => {
                                (match ctx.counters.get(key) {
                                    Some(v) => *v,
                                    None => 0,
                                }) >= *min_value
                            }
                        };

                    if condition_ok && used < *max_jumps {
                        if *jump_count >= self.max_total_jumps {
                            playlist_stack.pop();
                            return Err(PlaylistError::JumpLimitExceeded {
                                limit: self.max_total_jumps,
                            });
                        }
                        if let Some(target_idx) = playlist
                            .entries
                            .iter()
                            .position(|e| e.id == *target_item_id)
                        {
                            jump_counts.insert(entry.id, used + 1);
                            *jump_count += 1;
                            pending_jump_from = Some(entry.id);
                            if entry.transition_to_next.is_crossfade() {
                                if let Some(last) = raw_segments.last_mut() {
                                    last.transition_to_next = entry.transition_to_next;
                                }
                            }
                            cursor = target_idx;
                        } else {
                            playlist_stack.pop();
                            return Err(PlaylistError::MissingJumpTarget {
                                playlist_id,
                                item_id: entry.id,
                                target_item_id: *target_item_id,
                            });
                        }
                    } else {
                        if action == ExecutionAction::Skip {
                            *skipped_entry_count += 1;
                        }
                        cursor += 1;
                    }
                }
                PlaylistEntryKind::StopMarker => {
                    let action = evaluate_entry_action(entry, None, 1, 1, ctx);
                    if action != ExecutionAction::Skip {
                        *stop_requested = true;
                        break;
                    }
                    *skipped_entry_count += 1;
                    cursor += 1;
                }
            }
        }

        playlist_stack.pop();
        Ok(())
    }

    fn build_linear_segments_and_seams(
        &self,
        raw_segments: &[RawSegment],
    ) -> Result<(Vec<FlattenedSegment>, Vec<SeamCrossfadePlan>), PlaylistError> {
        let mut linear_starts: Vec<u64> = Vec::with_capacity(raw_segments.len());
        let mut linear_ends: Vec<u64> = Vec::with_capacity(raw_segments.len());
        let mut seams: Vec<SeamCrossfadePlan> = Vec::new();
        let mut adjusted_seam_flags: Vec<Option<u64>> = vec![None; raw_segments.len()];
        let mut requested_overlaps: Vec<u64> = vec![0; raw_segments.len().saturating_sub(1)];

        for i in 0..raw_segments.len().saturating_sub(1) {
            let from_raw = &raw_segments[i];
            let to_raw = &raw_segments[i + 1];
            let from_len = from_raw.source_range.len_samples();
            let to_len = to_raw.source_range.len_samples();
            let mut overlap = match from_raw.transition_to_next {
                TransitionMode::CrossfadeOverlap { fade_samples, .. } => fade_samples,
                _ => 0,
            };

            if let TransitionMode::CrossfadeOverlap { fade_samples, .. } =
                from_raw.transition_to_next
            {
                if fade_samples == 0 {
                    return Err(PlaylistError::InvalidCrossfadeWindow {
                        seam_index: i,
                        reason: "交叉淡化重叠采样数必须大于 0".to_string(),
                    });
                }
                let min_seg = from_len.min(to_len);
                if fade_samples > min_seg {
                    match self.crossfade_policy {
                        CrossfadePolicy::StrictError => {
                            return Err(PlaylistError::InvalidCrossfadeWindow {
                                seam_index: i,
                                reason: format!(
                                    "请求淡化长度 {} 超过相邻最短分段长度 {}",
                                    fade_samples, min_seg
                                ),
                            });
                        }
                        CrossfadePolicy::ClampToHalfSegment => {
                            overlap = (min_seg / 2).max(1);
                        }
                        CrossfadePolicy::ClampToAdjacentSeam => {
                            overlap = min_seg;
                        }
                    }
                }
            }
            requested_overlaps[i] = overlap;
        }

        for seg_idx in 1..raw_segments.len().saturating_sub(1) {
            let left = requested_overlaps[seg_idx - 1];
            let right = requested_overlaps[seg_idx];
            let seg_len = raw_segments[seg_idx].source_range.len_samples();
            let sum = left.saturating_add(right);
            if sum > seg_len {
                match self.crossfade_policy {
                    CrossfadePolicy::StrictError => {
                        return Err(PlaylistError::AdjacentSeamCollision {
                            first_seam: seg_idx - 1,
                            second_seam: seg_idx,
                            segment_index: seg_idx,
                            segment_len: seg_len,
                            required_samples: sum,
                        });
                    }
                    CrossfadePolicy::ClampToHalfSegment | CrossfadePolicy::ClampToAdjacentSeam => {
                        let half = seg_len / 2;
                        if left > half {
                            requested_overlaps[seg_idx - 1] = half;
                        }
                        if right > seg_len.saturating_sub(requested_overlaps[seg_idx - 1]) {
                            requested_overlaps[seg_idx] =
                                seg_len.saturating_sub(requested_overlaps[seg_idx - 1]);
                        }
                    }
                }
            }
        }

        let mut cursor = 0u64;
        for (i, raw) in raw_segments.iter().enumerate() {
            let len = raw.source_range.len_samples();
            let start = if i == 0 {
                0
            } else {
                let overlap = requested_overlaps[i - 1];
                let prev_end = linear_ends[i - 1];
                let candidate_start = prev_end.saturating_sub(overlap);
                let orig_fade = match raw_segments[i - 1].transition_to_next {
                    TransitionMode::CrossfadeOverlap { fade_samples, .. } => fade_samples,
                    _ => 0,
                };
                if overlap > 0 {
                    let (curve, alignment) = match raw_segments[i - 1].transition_to_next {
                        TransitionMode::CrossfadeOverlap {
                            curve, alignment, ..
                        } => (curve, alignment),
                        _ => (CrossfadeCurve::Linear, CrossfadeAlignment::Centered),
                    };
                    let boundary_sample = match alignment {
                        CrossfadeAlignment::Centered => candidate_start + overlap / 2,
                        CrossfadeAlignment::PreRoll => prev_end,
                        CrossfadeAlignment::PostRoll => candidate_start,
                        CrossfadeAlignment::EndAligned => prev_end,
                    };
                    let window = SampleRange {
                        start: SamplePos(candidate_start),
                        end: SamplePos(prev_end),
                    };
                    let adjusted = overlap != orig_fade;
                    if adjusted {
                        adjusted_seam_flags[i - 1] = Some(overlap);
                    }
                    seams.push(SeamCrossfadePlan {
                        seam_index: i - 1,
                        from_segment_index: i - 1,
                        to_segment_index: i,
                        boundary_linear_sample: boundary_sample,
                        fade_out_window: window,
                        fade_in_window: window,
                        overlap_samples: overlap,
                        curve,
                        alignment,
                        mode: raw_segments[i - 1].transition_to_next,
                        adjusted_from_requested: adjusted,
                        diagnostic_note: if adjusted {
                            format!("已按策略收敛交叉淡化长度：{} -> {}", orig_fade, overlap)
                        } else {
                            "交叉淡化窗口校验通过".to_string()
                        },
                    });
                } else {
                    seams.push(SeamCrossfadePlan {
                        seam_index: i - 1,
                        from_segment_index: i - 1,
                        to_segment_index: i,
                        boundary_linear_sample: prev_end,
                        fade_out_window: SampleRange {
                            start: SamplePos(prev_end),
                            end: SamplePos(prev_end),
                        },
                        fade_in_window: SampleRange {
                            start: SamplePos(prev_end),
                            end: SamplePos(prev_end),
                        },
                        overlap_samples: 0,
                        curve: CrossfadeCurve::Linear,
                        alignment: CrossfadeAlignment::Centered,
                        mode: raw_segments[i - 1].transition_to_next,
                        adjusted_from_requested: false,
                        diagnostic_note: "无重叠硬切接缝".to_string(),
                    });
                }
                candidate_start
            };
            let end = start.saturating_add(len);
            linear_starts.push(start);
            linear_ends.push(end);
            cursor = cursor.max(end);
        }

        let mut segments = Vec::with_capacity(raw_segments.len());
        for (i, raw) in raw_segments.iter().enumerate() {
            let entry_fade_samples = if i == 0 { 0 } else { requested_overlaps[i - 1] };
            let exit_fade_samples = if i + 1 < raw_segments.len() {
                requested_overlaps[i]
            } else {
                0
            };
            segments.push(FlattenedSegment {
                segment_index: i,
                source_playlist_stack: raw.source_playlist_stack.clone(),
                source_entry_id: raw.source_entry_id,
                region_id: raw.region_id,
                region_name: raw.region_name.clone(),
                region_kind: raw.region_kind,
                pass_index: raw.pass_index,
                total_passes: raw.total_passes,
                muted: raw.muted,
                source_range: raw.source_range,
                linear_range: SampleRange {
                    start: SamplePos(linear_starts[i]),
                    end: SamplePos(linear_ends[i]),
                },
                tail_carryover_samples: raw.tail_carryover_samples,
                entry_fade_samples,
                exit_fade_samples,
                gain_db_milli: raw.gain_db_milli,
                jump_from_entry_id: raw.jump_from_entry_id,
                transition_out: raw.transition_to_next,
            });
        }

        Ok((segments, seams))
    }
}

struct RawSegment {
    source_playlist_stack: Vec<PlaylistId>,
    source_entry_id: PlaylistItemId,
    region_id: RegionId,
    region_name: String,
    region_kind: RegionKind,
    pass_index: u32,
    total_passes: u32,
    muted: bool,
    source_range: SampleRange,
    tail_carryover_samples: u64,
    gain_db_milli: i32,
    transition_to_next: TransitionMode,
    jump_from_entry_id: Option<PlaylistItemId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistGraphAudit {
    pub region_count: usize,
    pub playlist_count: usize,
    pub total_entries: usize,
    pub total_sub_refs: usize,
    pub total_jumps: usize,
    pub max_depth_observed: usize,
    pub topological_order: Vec<PlaylistId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedSegment {
    pub segment_index: usize,
    pub source_playlist_stack: Vec<PlaylistId>,
    pub source_entry_id: PlaylistItemId,
    pub region_id: RegionId,
    pub region_name: String,
    pub region_kind: RegionKind,
    pub pass_index: u32,
    pub total_passes: u32,
    pub muted: bool,
    pub source_range: SampleRange,
    pub linear_range: SampleRange,
    pub tail_carryover_samples: u64,
    pub entry_fade_samples: u64,
    pub exit_fade_samples: u64,
    pub gain_db_milli: i32,
    pub jump_from_entry_id: Option<PlaylistItemId>,
    pub transition_out: TransitionMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeamCrossfadePlan {
    pub seam_index: usize,
    pub from_segment_index: usize,
    pub to_segment_index: usize,
    pub boundary_linear_sample: u64,
    pub fade_out_window: SampleRange,
    pub fade_in_window: SampleRange,
    pub overlap_samples: u64,
    pub curve: CrossfadeCurve,
    pub alignment: CrossfadeAlignment,
    pub mode: TransitionMode,
    pub adjusted_from_requested: bool,
    pub diagnostic_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceHit {
    pub segment_index: usize,
    pub region_id: RegionId,
    pub source_sample: SamplePos,
    pub muted: bool,
    pub gain_db_milli: i32,
    pub fade_weight_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearTimelinePlan {
    pub root_playlist_id: PlaylistId,
    pub sample_rate: u32,
    pub segments: Vec<FlattenedSegment>,
    pub seams: Vec<SeamCrossfadePlan>,
    pub total_duration_samples: u64,
    pub audible_duration_samples: u64,
    pub muted_duration_samples: u64,
    pub skipped_entry_count: usize,
    pub jump_count: usize,
    pub checksum_fnv64: u64,
}

impl LinearTimelinePlan {
    pub fn verify_checksum(&self) -> bool {
        let computed = compute_plan_checksum(
            self.root_playlist_id,
            self.sample_rate,
            &self.segments,
            &self.seams,
        );
        computed == self.checksum_fnv64
    }

    pub fn map_linear_pos_to_sources(&self, pos: SamplePos) -> Vec<SourceHit> {
        let mut hits = Vec::new();
        for seg in &self.segments {
            if !seg.linear_range.contains(pos) {
                continue;
            }
            let local_offset = pos.0.saturating_sub(seg.linear_range.start.0);
            let source_sample = seg.source_range.start.saturating_add(local_offset);
            let mut fade_weight = 1.0_f64;

            if seg.entry_fade_samples > 0 && local_offset < seg.entry_fade_samples {
                let seam_opt = self
                    .seams
                    .iter()
                    .find(|s| s.to_segment_index == seg.segment_index && s.overlap_samples > 0);
                let curve = match seam_opt {
                    Some(s) => s.curve,
                    None => CrossfadeCurve::Linear,
                };
                let t = local_offset as f64 / seg.entry_fade_samples as f64;
                fade_weight *= curve.evaluate_gains(t).fade_in;
            }

            let remaining = seg.linear_range.end.0.saturating_sub(pos.0);
            if seg.exit_fade_samples > 0 && remaining <= seg.exit_fade_samples {
                let seam_opt = self
                    .seams
                    .iter()
                    .find(|s| s.from_segment_index == seg.segment_index && s.overlap_samples > 0);
                let curve = match seam_opt {
                    Some(s) => s.curve,
                    None => CrossfadeCurve::Linear,
                };
                let elapsed_in_fade = seg.exit_fade_samples.saturating_sub(remaining);
                let t = elapsed_in_fade as f64 / seg.exit_fade_samples as f64;
                fade_weight *= curve.evaluate_gains(t).fade_out;
            }

            let fade_weight_bps = (fade_weight.clamp(0.0, 1.0) * 10_000.0).round() as u32;
            hits.push(SourceHit {
                segment_index: seg.segment_index,
                region_id: seg.region_id,
                source_sample,
                muted: seg.muted,
                gain_db_milli: seg.gain_db_milli,
                fade_weight_bps,
            });
        }
        hits
    }

    pub fn region_occurrences(&self, region_id: RegionId) -> Vec<SampleRange> {
        self.segments
            .iter()
            .filter(|s| s.region_id == region_id)
            .map(|s| s.linear_range)
            .collect()
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "播放列表 {} 线性计划：{} 个分段，{} 处接缝，总时长 {} 采样（可闻 {}，静音 {}），跳过 {} 次，跳转 {} 次，校验和 {:016x}",
            self.root_playlist_id.0,
            self.segments.len(),
            self.seams.len(),
            self.total_duration_samples,
            self.audible_duration_samples,
            self.muted_duration_samples,
            self.skipped_entry_count,
            self.jump_count,
            self.checksum_fnv64
        )
    }
}

pub fn quantize_sample_to_grid(pos: SamplePos, grid_step_samples: u64) -> SamplePos {
    if grid_step_samples == 0 {
        return pos;
    }
    let rem = pos.0 % grid_step_samples;
    if rem * 2 >= grid_step_samples {
        SamplePos(pos.0.saturating_add(grid_step_samples - rem))
    } else {
        SamplePos(pos.0 - rem)
    }
}

pub fn milli_db_to_linear_gain(gain_db_milli: i32) -> f64 {
    let db = f64::from(gain_db_milli) / 1_000.0;
    10.0_f64.powf(db / 20.0)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_plan_checksum(
    root_playlist_id: PlaylistId,
    sample_rate: u32,
    segments: &[FlattenedSegment],
    seams: &[SeamCrossfadePlan],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, &root_playlist_id.0.to_le_bytes());
    h = fnv1a_update(h, &sample_rate.to_le_bytes());
    h = fnv1a_update(h, &(segments.len() as u64).to_le_bytes());
    for seg in segments {
        h = fnv1a_update(h, &(seg.segment_index as u64).to_le_bytes());
        h = fnv1a_update(h, &seg.region_id.0.to_le_bytes());
        h = fnv1a_update(h, &seg.pass_index.to_le_bytes());
        h = fnv1a_update(h, &[u8::from(seg.muted)]);
        h = fnv1a_update(h, &seg.source_range.start.0.to_le_bytes());
        h = fnv1a_update(h, &seg.source_range.end.0.to_le_bytes());
        h = fnv1a_update(h, &seg.linear_range.start.0.to_le_bytes());
        h = fnv1a_update(h, &seg.linear_range.end.0.to_le_bytes());
        h = fnv1a_update(h, &seg.gain_db_milli.to_le_bytes());
    }
    h = fnv1a_update(h, &(seams.len() as u64).to_le_bytes());
    for seam in seams {
        h = fnv1a_update(h, &(seam.seam_index as u64).to_le_bytes());
        h = fnv1a_update(h, &seam.boundary_linear_sample.to_le_bytes());
        h = fnv1a_update(h, &seam.overlap_samples.to_le_bytes());
    }
    h
}

#[cfg(test)]
mod tests;
