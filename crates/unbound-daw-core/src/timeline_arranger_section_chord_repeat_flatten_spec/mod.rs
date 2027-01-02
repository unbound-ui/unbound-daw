use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const INTERNAL_PPQ: u64 = 960;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordEventId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    pub fn validate(self) -> Result<(), FlattenError> {
        if self.numerator == 0 || self.numerator > 64 {
            return Err(FlattenError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let valid_den =
            self.denominator.is_power_of_two() && self.denominator >= 1 && self.denominator <= 32;
        if !valid_den {
            return Err(FlattenError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_beat(self) -> Result<u64, FlattenError> {
        self.validate()?;
        let beat_ticks = (INTERNAL_PPQ as u128)
            .checked_mul(4)
            .ok_or(FlattenError::TickOverflow)?
            / (self.denominator as u128);
        u64::try_from(beat_ticks).map_err(|_| FlattenError::TickOverflow)
    }

    pub fn ticks_per_bar(self) -> Result<u64, FlattenError> {
        let per_beat = self.ticks_per_beat()?;
        per_beat
            .checked_mul(self.numerator as u64)
            .ok_or(FlattenError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u16,
    pub tick: u16,
}

pub fn scale_tick_to_ppq960(tick: u64, source_ppq: u32) -> Result<u64, FlattenError> {
    if source_ppq == 0 || source_ppq > 192000 {
        return Err(FlattenError::InvalidSourcePpq { source_ppq });
    }
    if source_ppq as u64 == INTERNAL_PPQ {
        return Ok(tick);
    }
    let numerator = (tick as u128)
        .checked_mul(INTERNAL_PPQ as u128)
        .ok_or(FlattenError::TickOverflow)?;
    let denominator = source_ppq as u128;
    let rounded = numerator
        .checked_add(denominator / 2)
        .ok_or(FlattenError::TickOverflow)?
        / denominator;
    u64::try_from(rounded).map_err(|_| FlattenError::TickOverflow)
}

pub fn tick_to_bar_beat_tick(
    tick: u64,
    signature: TimeSignature,
) -> Result<BarBeatTick, FlattenError> {
    let per_beat = signature.ticks_per_beat()?;
    let per_bar = signature.ticks_per_bar()?;
    let bar = tick / per_bar + 1;
    let rem_bar = tick % per_bar;
    let beat = u16::try_from(rem_bar / per_beat + 1).map_err(|_| FlattenError::TickOverflow)?;
    let sub = u16::try_from(rem_bar % per_beat).map_err(|_| FlattenError::TickOverflow)?;
    Ok(BarBeatTick {
        bar,
        beat,
        tick: sub,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub fn from_semitone(semitone: i16) -> Self {
        let normalized = semitone.rem_euclid(12);
        match normalized {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn to_semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub fn transpose(self, semitones: i16) -> Self {
        Self::from_semitone(self.to_semitone() as i16 + semitones)
    }

    pub fn symbol_name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "G#",
            Self::A => "A",
            Self::As => "A#",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Sus2,
    Sus4,
    Add9,
    Sixth,
    Minor6,
    Power5,
    Dominant9,
    Major9,
    Minor9,
}

impl ChordQuality {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Add9 => "add9",
            Self::Sixth => "6",
            Self::Minor6 => "m6",
            Self::Power5 => "5",
            Self::Dominant9 => "9",
            Self::Major9 => "maj9",
            Self::Minor9 => "m9",
        }
    }

    pub fn intervals(self) -> &'static [i16] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Add9 => &[0, 4, 7, 14],
            Self::Sixth => &[0, 4, 7, 9],
            Self::Minor6 => &[0, 3, 7, 9],
            Self::Power5 => &[0, 7],
            Self::Dominant9 => &[0, 4, 7, 10, 14],
            Self::Major9 => &[0, 4, 7, 11, 14],
            Self::Minor9 => &[0, 3, 7, 10, 14],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub tensions: BTreeSet<i8>,
}

impl ChordSymbol {
    pub fn simple(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass: None,
            tensions: BTreeSet::new(),
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass = Some(bass);
        self
    }

    pub fn transpose(&self, semitones: i16) -> Self {
        Self {
            root: self.root.transpose(semitones),
            quality: self.quality,
            bass: self.bass.map(|b| b.transpose(semitones)),
            tensions: self.tensions.clone(),
        }
    }

    pub fn is_slash_chord(&self) -> bool {
        matches!(self.bass, Some(b) if b != self.root)
    }

    pub fn pitch_classes(&self) -> BTreeSet<PitchClass> {
        let mut set = BTreeSet::new();
        for interval in self.quality.intervals() {
            set.insert(self.root.transpose(*interval));
        }
        if let Some(bass) = self.bass {
            set.insert(bass);
        }
        for tension in &self.tensions {
            set.insert(self.root.transpose(*tension as i16));
        }
        set
    }

    pub fn symbol_text(&self) -> String {
        let mut text = String::new();
        text.push_str(self.root.symbol_name());
        text.push_str(self.quality.suffix());
        if !self.tensions.is_empty() {
            text.push('(');
            for (idx, tension) in self.tensions.iter().enumerate() {
                if idx > 0 {
                    text.push(',');
                }
                text.push_str(&tension.to_string());
            }
            text.push(')');
        }
        if let Some(bass) = self.bass {
            if bass != self.root {
                text.push('/');
                text.push_str(bass.symbol_name());
            }
        }
        text
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordEvent {
    pub id: ChordEventId,
    pub local_start_tick: u64,
    pub duration_tick: u64,
    pub chord: ChordSymbol,
    pub label: String,
    pub voicing_hint_octaves: Vec<i8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectionRole {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    PostChorus,
    Bridge,
    Solo,
    Breakdown,
    Drop,
    Outro,
    Custom,
}

impl SectionRole {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::PostChorus => "副歌后段",
            Self::Bridge => "桥段",
            Self::Solo => "独奏",
            Self::Breakdown => "分解段",
            Self::Drop => "爆发段",
            Self::Outro => "尾奏",
            Self::Custom => "自定义段落",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatTailPolicy {
    CarryOver,
    TruncateAtBoundary,
    RejectOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionVariationKind {
    Original,
    TransposeOnly,
    HalfTime,
    DoubleTime,
    ReverseOrder,
    MuteHarmony,
}

impl SectionVariationKind {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Original => "原样",
            Self::TransposeOnly => "仅移调",
            Self::HalfTime => "半速展开",
            Self::DoubleTime => "倍速紧缩",
            Self::ReverseOrder => "倒序排列",
            Self::MuteHarmony => "静音和声",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRef {
    pub id: ClipId,
    pub track_id: TrackId,
    pub local_start_tick: u64,
    pub duration_tick: u64,
    pub is_midi: bool,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name: String,
    pub role: SectionRole,
    pub length_tick: u64,
    pub time_signature: TimeSignature,
    pub color_index: u8,
    pub chord_events: Vec<ChordEvent>,
    pub clips: Vec<ClipRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionChainEntry {
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_count: u32,
    pub transpose_semitones: i16,
    pub variation: SectionVariationKind,
    pub muted: bool,
    pub label_override: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenPolicy {
    pub tail_policy: RepeatTailPolicy,
    pub max_total_expanded_entries: usize,
    pub max_total_chord_events: usize,
    pub max_repeat_per_entry: u32,
    pub max_timeline_tick: u64,
    pub skip_muted_entries: bool,
    pub merge_adjacent_identical_chords: bool,
    pub emit_section_markers: bool,
    pub preserve_original_clip_order: bool,
    pub transpose_min: i16,
    pub transpose_max: i16,
    pub source_ppq: u32,
    pub drop_zero_duration_events: bool,
}

pub fn default_flatten_policy() -> FlattenPolicy {
    FlattenPolicy {
        tail_policy: RepeatTailPolicy::TruncateAtBoundary,
        max_total_expanded_entries: 1024,
        max_total_chord_events: 65536,
        max_repeat_per_entry: 128,
        max_timeline_tick: 960 * 4 * 4096,
        skip_muted_entries: true,
        merge_adjacent_identical_chords: false,
        emit_section_markers: true,
        preserve_original_clip_order: true,
        transpose_min: -24,
        transpose_max: 24,
        source_ppq: 960,
        drop_zero_duration_events: true,
    }
}

pub fn strict_boundary_policy() -> FlattenPolicy {
    let mut policy = default_flatten_policy();
    policy.tail_policy = RepeatTailPolicy::RejectOverflow;
    policy.drop_zero_duration_events = false;
    policy.merge_adjacent_identical_chords = false;
    policy
}

pub fn live_performance_policy() -> FlattenPolicy {
    let mut policy = default_flatten_policy();
    policy.tail_policy = RepeatTailPolicy::CarryOver;
    policy.merge_adjacent_identical_chords = true;
    policy.max_repeat_per_entry = 256;
    policy
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlattenError {
    InvalidSourcePpq {
        source_ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPolicyLimit {
        field: &'static str,
    },
    InvalidTransposeBounds {
        min: i16,
        max: i16,
    },
    EmptySectionName {
        section_id: SectionId,
    },
    ZeroSectionLength {
        section_id: SectionId,
    },
    DuplicateSectionId {
        section_id: SectionId,
    },
    DuplicateChainEntryId {
        entry_id: ChainEntryId,
    },
    DuplicateChordEventId {
        section_id: SectionId,
        chord_id: ChordEventId,
    },
    DuplicateClipId {
        section_id: SectionId,
        clip_id: ClipId,
    },
    MissingSection {
        entry_id: ChainEntryId,
        section_id: SectionId,
    },
    InvalidRepeatCount {
        entry_id: ChainEntryId,
        repeat_count: u32,
        max_allowed: u32,
    },
    TransposeOutOfBounds {
        entry_id: ChainEntryId,
        semitones: i16,
        min: i16,
        max: i16,
    },
    ChordZeroDuration {
        section_id: SectionId,
        chord_id: ChordEventId,
    },
    ClipZeroDuration {
        section_id: SectionId,
        clip_id: ClipId,
    },
    ChordBoundaryOverflow {
        section_id: SectionId,
        chord_id: ChordEventId,
        event_end_tick: u64,
        section_length_tick: u64,
    },
    ClipBoundaryOverflow {
        section_id: SectionId,
        clip_id: ClipId,
        event_end_tick: u64,
        section_length_tick: u64,
    },
    ExpandedEntryLimitExceeded {
        current: usize,
        limit: usize,
    },
    ExpandedChordLimitExceeded {
        current: usize,
        limit: usize,
    },
    TimelineTickLimitExceeded {
        tick: u64,
        limit: u64,
    },
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTensionInterval {
        section_id: SectionId,
        chord_id: ChordEventId,
        tension: i8,
    },
    TickOverflow,
}

impl FlattenError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSourcePpq { source_ppq } => {
                format!("源时间分辨率无效：{source_ppq}（允许范围为 1..=192000）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号无效：{numerator}/{denominator}（分子须为 1..=64，分母须为 1..=32 的 2 的幂次）"
                )
            }
            Self::InvalidPolicyLimit { field } => {
                format!("压平策略上限字段无效：{field} 必须大于 0")
            }
            Self::InvalidTransposeBounds { min, max } => {
                format!("移调边界无效：下限 {min} 不能大于上限 {max}")
            }
            Self::EmptySectionName { section_id } => {
                format!("段落 {} 的名称不能为空", section_id.0)
            }
            Self::ZeroSectionLength { section_id } => {
                format!("段落 {} 的长度必须大于 0 tick", section_id.0)
            }
            Self::DuplicateSectionId { section_id } => {
                format!("检测到重复的段落编号：{}", section_id.0)
            }
            Self::DuplicateChainEntryId { entry_id } => {
                format!("检测到重复的编曲链条目编号：{}", entry_id.0)
            }
            Self::DuplicateChordEventId {
                section_id,
                chord_id,
            } => {
                format!(
                    "段落 {} 中存在重复的和弦事件编号：{}",
                    section_id.0, chord_id.0
                )
            }
            Self::DuplicateClipId {
                section_id,
                clip_id,
            } => {
                format!("段落 {} 中存在重复的片段编号：{}", section_id.0, clip_id.0)
            }
            Self::MissingSection {
                entry_id,
                section_id,
            } => {
                format!(
                    "编曲链条目 {} 引用的段落 {} 不存在",
                    entry_id.0, section_id.0
                )
            }
            Self::InvalidRepeatCount {
                entry_id,
                repeat_count,
                max_allowed,
            } => {
                format!(
                    "编曲链条目 {} 的重复次数无效：{repeat_count}（允许范围为 1..={max_allowed}）",
                    entry_id.0
                )
            }
            Self::TransposeOutOfBounds {
                entry_id,
                semitones,
                min,
                max,
            } => {
                format!(
                    "编曲链条目 {} 的移调量 {semitones} 半音超出允许范围 {min}..={max}",
                    entry_id.0
                )
            }
            Self::ChordZeroDuration {
                section_id,
                chord_id,
            } => {
                format!(
                    "段落 {} 中的和弦事件 {} 时长为 0，严格模式下禁止通过",
                    section_id.0, chord_id.0
                )
            }
            Self::ClipZeroDuration {
                section_id,
                clip_id,
            } => {
                format!(
                    "段落 {} 中的片段 {} 时长为 0，严格模式下禁止通过",
                    section_id.0, clip_id.0
                )
            }
            Self::ChordBoundaryOverflow {
                section_id,
                chord_id,
                event_end_tick,
                section_length_tick,
            } => {
                format!(
                    "段落 {} 中的和弦事件 {} 结束位置 {event_end_tick} 超出段落长度 {section_length_tick}",
                    section_id.0, chord_id.0
                )
            }
            Self::ClipBoundaryOverflow {
                section_id,
                clip_id,
                event_end_tick,
                section_length_tick,
            } => {
                format!(
                    "段落 {} 中的片段 {} 结束位置 {event_end_tick} 超出段落长度 {section_length_tick}",
                    section_id.0, clip_id.0
                )
            }
            Self::ExpandedEntryLimitExceeded { current, limit } => {
                format!("展开后的段落实例数量 {current} 超出上限 {limit}")
            }
            Self::ExpandedChordLimitExceeded { current, limit } => {
                format!("展开后的和弦事件数量 {current} 超出上限 {limit}")
            }
            Self::TimelineTickLimitExceeded { tick, limit } => {
                format!("展开后的时间轴位置 {tick} 超出最大上限 {limit}")
            }
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => {
                format!("查询区间无效：起点 {start_tick} 大于终点 {end_tick}")
            }
            Self::InvalidTensionInterval {
                section_id,
                chord_id,
                tension,
            } => {
                format!(
                    "段落 {} 中的和弦事件 {} 含无效延伸音半音值：{tension}（允许范围为 -24..=36）",
                    section_id.0, chord_id.0
                )
            }
            Self::TickOverflow => "时间轴 tick 计算发生整数溢出".to_string(),
        }
    }
}

impl fmt::Display for FlattenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for FlattenError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlattenWarning {
    EntrySkippedMuted {
        entry_id: ChainEntryId,
        section_id: SectionId,
    },
    ChordTruncatedAtBoundary {
        instance_index: u64,
        chord_id: ChordEventId,
        original_end_tick: u64,
        clipped_end_tick: u64,
    },
    ClipTruncatedAtBoundary {
        instance_index: u64,
        clip_id: ClipId,
        original_end_tick: u64,
        clipped_end_tick: u64,
    },
    ChordsMerged {
        instance_index: u64,
        merged_from_chord_id: ChordEventId,
        merged_into_global_id: u64,
    },
    ZeroDurationSkipped {
        section_id: SectionId,
        is_chord: bool,
        event_id: u64,
    },
    HarmonyMutedByVariation {
        entry_id: ChainEntryId,
        section_id: SectionId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedSectionInstance {
    pub instance_index: u64,
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub repeat_total: u32,
    pub global_start_tick: u64,
    pub global_end_tick: u64,
    pub time_signature: TimeSignature,
    pub effective_transpose: i16,
    pub variation: SectionVariationKind,
    pub name: String,
    pub role: SectionRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedChordEvent {
    pub global_id: u64,
    pub source_chord_id: ChordEventId,
    pub source_section_id: SectionId,
    pub instance_index: u64,
    pub global_start_tick: u64,
    pub global_end_tick: u64,
    pub duration_tick: u64,
    pub chord: ChordSymbol,
    pub was_truncated: bool,
    pub merged_count: u32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedClipInstance {
    pub global_id: u64,
    pub source_clip_id: ClipId,
    pub track_id: TrackId,
    pub source_section_id: SectionId,
    pub instance_index: u64,
    pub global_start_tick: u64,
    pub global_end_tick: u64,
    pub duration_tick: u64,
    pub is_midi: bool,
    pub was_truncated: bool,
    pub transpose_semitones: i16,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub role: SectionRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenSummary {
    pub total_sections_emitted: u64,
    pub total_chord_events_emitted: u64,
    pub total_clips_emitted: u64,
    pub total_markers_emitted: u64,
    pub total_duration_tick: u64,
    pub truncated_event_count: u64,
    pub merged_chord_count: u64,
    pub muted_entries_skipped: u64,
    pub unique_sections_used: u64,
    pub role_counts: BTreeMap<SectionRole, u64>,
    pub pitch_class_histogram: BTreeMap<PitchClass, u64>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedArrangement {
    pub instances: Vec<FlattenedSectionInstance>,
    pub chords: Vec<FlattenedChordEvent>,
    pub clips: Vec<FlattenedClipInstance>,
    pub markers: Vec<SectionMarker>,
    pub warnings: Vec<FlattenWarning>,
    pub summary: FlattenSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTickMapping {
    pub instance_index: u64,
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub local_tick: u64,
    pub effective_transpose: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenAuditReport {
    pub is_valid: bool,
    pub issues_zh: Vec<String>,
    pub checked_instances: usize,
    pub checked_chords: usize,
    pub checked_clips: usize,
    pub checked_markers: usize,
    pub fingerprint_matches: bool,
}

pub fn validate_policy(policy: &FlattenPolicy) -> Result<(), FlattenError> {
    if policy.source_ppq == 0 || policy.source_ppq > 192000 {
        return Err(FlattenError::InvalidSourcePpq {
            source_ppq: policy.source_ppq,
        });
    }
    if policy.max_total_expanded_entries == 0 {
        return Err(FlattenError::InvalidPolicyLimit {
            field: "max_total_expanded_entries",
        });
    }
    if policy.max_total_chord_events == 0 {
        return Err(FlattenError::InvalidPolicyLimit {
            field: "max_total_chord_events",
        });
    }
    if policy.max_repeat_per_entry == 0 {
        return Err(FlattenError::InvalidPolicyLimit {
            field: "max_repeat_per_entry",
        });
    }
    if policy.max_timeline_tick == 0 {
        return Err(FlattenError::InvalidPolicyLimit {
            field: "max_timeline_tick",
        });
    }
    if policy.transpose_min > policy.transpose_max {
        return Err(FlattenError::InvalidTransposeBounds {
            min: policy.transpose_min,
            max: policy.transpose_max,
        });
    }
    Ok(())
}

pub fn validate_section(
    section: &ArrangerSection,
    policy: &FlattenPolicy,
) -> Result<(), FlattenError> {
    if section.name.trim().is_empty() {
        return Err(FlattenError::EmptySectionName {
            section_id: section.id,
        });
    }
    section.time_signature.validate()?;
    if section.length_tick == 0 {
        return Err(FlattenError::ZeroSectionLength {
            section_id: section.id,
        });
    }
    let mut chord_ids = BTreeSet::new();
    for ev in &section.chord_events {
        if !chord_ids.insert(ev.id) {
            return Err(FlattenError::DuplicateChordEventId {
                section_id: section.id,
                chord_id: ev.id,
            });
        }
        if ev.duration_tick == 0 && !policy.drop_zero_duration_events {
            return Err(FlattenError::ChordZeroDuration {
                section_id: section.id,
                chord_id: ev.id,
            });
        }
        for tension in &ev.chord.tensions {
            if *tension < -24 || *tension > 36 {
                return Err(FlattenError::InvalidTensionInterval {
                    section_id: section.id,
                    chord_id: ev.id,
                    tension: *tension,
                });
            }
        }
    }
    let mut clip_ids = BTreeSet::new();
    for clip in &section.clips {
        if !clip_ids.insert(clip.id) {
            return Err(FlattenError::DuplicateClipId {
                section_id: section.id,
                clip_id: clip.id,
            });
        }
        if clip.duration_tick == 0 && !policy.drop_zero_duration_events {
            return Err(FlattenError::ClipZeroDuration {
                section_id: section.id,
                clip_id: clip.id,
            });
        }
    }
    Ok(())
}

pub fn validate_chain(
    sections: &BTreeMap<SectionId, ArrangerSection>,
    chain: &[SectionChainEntry],
    policy: &FlattenPolicy,
) -> Result<(), FlattenError> {
    let mut entry_ids = BTreeSet::new();
    for entry in chain {
        if !entry_ids.insert(entry.entry_id) {
            return Err(FlattenError::DuplicateChainEntryId {
                entry_id: entry.entry_id,
            });
        }
        if !sections.contains_key(&entry.section_id) {
            return Err(FlattenError::MissingSection {
                entry_id: entry.entry_id,
                section_id: entry.section_id,
            });
        }
        if entry.repeat_count == 0 || entry.repeat_count > policy.max_repeat_per_entry {
            return Err(FlattenError::InvalidRepeatCount {
                entry_id: entry.entry_id,
                repeat_count: entry.repeat_count,
                max_allowed: policy.max_repeat_per_entry,
            });
        }
        if entry.transpose_semitones < policy.transpose_min
            || entry.transpose_semitones > policy.transpose_max
        {
            return Err(FlattenError::TransposeOutOfBounds {
                entry_id: entry.entry_id,
                semitones: entry.transpose_semitones,
                min: policy.transpose_min,
                max: policy.transpose_max,
            });
        }
    }
    Ok(())
}

fn scale_duration_for_variation(
    base_len: u64,
    variation: SectionVariationKind,
) -> Result<u64, FlattenError> {
    match variation {
        SectionVariationKind::HalfTime => base_len.checked_mul(2).ok_or(FlattenError::TickOverflow),
        SectionVariationKind::DoubleTime => Ok((base_len / 2).max(1)),
        SectionVariationKind::Original
        | SectionVariationKind::TransposeOnly
        | SectionVariationKind::ReverseOrder
        | SectionVariationKind::MuteHarmony => Ok(base_len),
    }
}

fn transform_event_window(
    local_start: u64,
    duration: u64,
    base_section_len: u64,
    variation: SectionVariationKind,
) -> Result<(u64, u64), FlattenError> {
    match variation {
        SectionVariationKind::HalfTime => {
            let start = local_start
                .checked_mul(2)
                .ok_or(FlattenError::TickOverflow)?;
            let dur = duration.checked_mul(2).ok_or(FlattenError::TickOverflow)?;
            Ok((start, dur))
        }
        SectionVariationKind::DoubleTime => {
            let start = local_start / 2;
            let dur = (duration / 2).max(1);
            Ok((start, dur))
        }
        SectionVariationKind::ReverseOrder => {
            let end = local_start
                .checked_add(duration)
                .ok_or(FlattenError::TickOverflow)?;
            if end <= base_section_len {
                Ok((base_section_len - end, duration))
            } else {
                Ok((0, duration))
            }
        }
        SectionVariationKind::Original
        | SectionVariationKind::TransposeOnly
        | SectionVariationKind::MuteHarmony => Ok((local_start, duration)),
    }
}

pub fn flatten_arranger_chain(
    sections: &BTreeMap<SectionId, ArrangerSection>,
    chain: &[SectionChainEntry],
    policy: &FlattenPolicy,
) -> Result<FlattenedArrangement, FlattenError> {
    validate_policy(policy)?;
    for section in sections.values() {
        validate_section(section, policy)?;
    }
    validate_chain(sections, chain, policy)?;

    let mut instances = Vec::new();
    let mut chords: Vec<FlattenedChordEvent> = Vec::new();
    let mut clips = Vec::new();
    let mut markers = Vec::new();
    let mut warnings = Vec::new();
    let mut role_counts: BTreeMap<SectionRole, u64> = BTreeMap::new();
    let mut pitch_class_histogram: BTreeMap<PitchClass, u64> = BTreeMap::new();
    let mut unique_sections = BTreeSet::new();

    let mut cursor_tick: u64 = 0;
    let mut next_instance_idx: u64 = 0;
    let mut next_chord_gid: u64 = 1;
    let mut next_clip_gid: u64 = 1;
    let mut next_marker_id: u64 = 1;
    let mut truncated_count: u64 = 0;
    let mut merged_count: u64 = 0;
    let mut muted_skipped: u64 = 0;

    for entry in chain {
        if entry.muted && policy.skip_muted_entries {
            muted_skipped += 1;
            warnings.push(FlattenWarning::EntrySkippedMuted {
                entry_id: entry.entry_id,
                section_id: entry.section_id,
            });
            continue;
        }
        let section = sections
            .get(&entry.section_id)
            .ok_or(FlattenError::MissingSection {
                entry_id: entry.entry_id,
                section_id: entry.section_id,
            })?;
        let base_len = scale_tick_to_ppq960(section.length_tick, policy.source_ppq)?;
        let effective_len = scale_duration_for_variation(base_len, entry.variation)?;
        if effective_len == 0 {
            return Err(FlattenError::ZeroSectionLength {
                section_id: section.id,
            });
        }
        unique_sections.insert(section.id);

        if entry.variation == SectionVariationKind::MuteHarmony && !section.chord_events.is_empty()
        {
            warnings.push(FlattenWarning::HarmonyMutedByVariation {
                entry_id: entry.entry_id,
                section_id: section.id,
            });
        }

        for repeat_index in 0..entry.repeat_count {
            if instances.len() >= policy.max_total_expanded_entries {
                return Err(FlattenError::ExpandedEntryLimitExceeded {
                    current: instances.len() + 1,
                    limit: policy.max_total_expanded_entries,
                });
            }
            let global_start = cursor_tick;
            let global_end = global_start
                .checked_add(effective_len)
                .ok_or(FlattenError::TickOverflow)?;
            if global_end > policy.max_timeline_tick {
                return Err(FlattenError::TimelineTickLimitExceeded {
                    tick: global_end,
                    limit: policy.max_timeline_tick,
                });
            }

            let base_name = entry.label_override.as_deref().unwrap_or(&section.name);
            let instance_name = if entry.repeat_count > 1 {
                format!("{base_name} #{}", repeat_index + 1)
            } else {
                base_name.to_string()
            };

            let inst_idx = next_instance_idx;
            next_instance_idx += 1;
            *role_counts.entry(section.role).or_insert(0) += 1;

            if policy.emit_section_markers {
                markers.push(SectionMarker {
                    id: MarkerId(next_marker_id),
                    tick: global_start,
                    label: instance_name.clone(),
                    section_id: section.id,
                    repeat_index,
                    role: section.role,
                });
                next_marker_id += 1;
            }

            instances.push(FlattenedSectionInstance {
                instance_index: inst_idx,
                entry_id: entry.entry_id,
                section_id: section.id,
                repeat_index,
                repeat_total: entry.repeat_count,
                global_start_tick: global_start,
                global_end_tick: global_end,
                time_signature: section.time_signature,
                effective_transpose: entry.transpose_semitones,
                variation: entry.variation,
                name: instance_name,
                role: section.role,
            });

            if entry.variation != SectionVariationKind::MuteHarmony {
                let mut local_chords = section.chord_events.clone();
                local_chords.sort_by_key(|ev| (ev.local_start_tick, ev.id));

                let mut instance_chords: Vec<FlattenedChordEvent> = Vec::new();
                for ev in &local_chords {
                    let scaled_start =
                        scale_tick_to_ppq960(ev.local_start_tick, policy.source_ppq)?;
                    let scaled_dur = scale_tick_to_ppq960(ev.duration_tick, policy.source_ppq)?;
                    if scaled_dur == 0 {
                        if policy.drop_zero_duration_events {
                            warnings.push(FlattenWarning::ZeroDurationSkipped {
                                section_id: section.id,
                                is_chord: true,
                                event_id: ev.id.0,
                            });
                            continue;
                        }
                        return Err(FlattenError::ChordZeroDuration {
                            section_id: section.id,
                            chord_id: ev.id,
                        });
                    }

                    let (tx_start, tx_dur) = transform_event_window(
                        scaled_start,
                        scaled_dur,
                        base_len,
                        entry.variation,
                    )?;
                    let local_end = tx_start
                        .checked_add(tx_dur)
                        .ok_or(FlattenError::TickOverflow)?;

                    let mut clipped_local_end = local_end;
                    let mut was_truncated = false;
                    if local_end > effective_len {
                        match policy.tail_policy {
                            RepeatTailPolicy::RejectOverflow => {
                                return Err(FlattenError::ChordBoundaryOverflow {
                                    section_id: section.id,
                                    chord_id: ev.id,
                                    event_end_tick: local_end,
                                    section_length_tick: effective_len,
                                });
                            }
                            RepeatTailPolicy::TruncateAtBoundary => {
                                if tx_start >= effective_len {
                                    warnings.push(FlattenWarning::ChordTruncatedAtBoundary {
                                        instance_index: inst_idx,
                                        chord_id: ev.id,
                                        original_end_tick: local_end,
                                        clipped_end_tick: effective_len,
                                    });
                                    truncated_count += 1;
                                    continue;
                                }
                                clipped_local_end = effective_len;
                                was_truncated = true;
                                truncated_count += 1;
                                warnings.push(FlattenWarning::ChordTruncatedAtBoundary {
                                    instance_index: inst_idx,
                                    chord_id: ev.id,
                                    original_end_tick: local_end,
                                    clipped_end_tick: effective_len,
                                });
                            }
                            RepeatTailPolicy::CarryOver => {}
                        }
                    }

                    let g_start = global_start
                        .checked_add(tx_start)
                        .ok_or(FlattenError::TickOverflow)?;
                    let g_end = global_start
                        .checked_add(clipped_local_end)
                        .ok_or(FlattenError::TickOverflow)?;
                    let g_dur = g_end.saturating_sub(g_start);
                    if g_dur == 0 {
                        continue;
                    }
                    let transposed_chord = ev.chord.transpose(entry.transpose_semitones);
                    instance_chords.push(FlattenedChordEvent {
                        global_id: 0,
                        source_chord_id: ev.id,
                        source_section_id: section.id,
                        instance_index: inst_idx,
                        global_start_tick: g_start,
                        global_end_tick: g_end,
                        duration_tick: g_dur,
                        chord: transposed_chord,
                        was_truncated,
                        merged_count: 1,
                        label: ev.label.clone(),
                    });
                }

                instance_chords.sort_by_key(|ev| (ev.global_start_tick, ev.source_chord_id));
                for mut ev in instance_chords {
                    if policy.merge_adjacent_identical_chords {
                        if let Some(prev) = chords.last_mut() {
                            if prev.chord == ev.chord
                                && prev.global_end_tick == ev.global_start_tick
                            {
                                prev.global_end_tick = ev.global_end_tick;
                                prev.duration_tick = prev
                                    .duration_tick
                                    .checked_add(ev.duration_tick)
                                    .ok_or(FlattenError::TickOverflow)?;
                                prev.merged_count = prev.merged_count.saturating_add(1);
                                prev.was_truncated = prev.was_truncated || ev.was_truncated;
                                merged_count += 1;
                                warnings.push(FlattenWarning::ChordsMerged {
                                    instance_index: inst_idx,
                                    merged_from_chord_id: ev.source_chord_id,
                                    merged_into_global_id: prev.global_id,
                                });
                                continue;
                            }
                        }
                    }

                    if chords.len() >= policy.max_total_chord_events {
                        return Err(FlattenError::ExpandedChordLimitExceeded {
                            current: chords.len() + 1,
                            limit: policy.max_total_chord_events,
                        });
                    }
                    ev.global_id = next_chord_gid;
                    next_chord_gid += 1;
                    *pitch_class_histogram.entry(ev.chord.root).or_insert(0) += 1;
                    chords.push(ev);
                }
            }

            let mut local_clips = section.clips.clone();
            if !policy.preserve_original_clip_order {
                local_clips.sort_by_key(|c| (c.local_start_tick, c.track_id, c.id));
            }
            for clip in &local_clips {
                let scaled_start = scale_tick_to_ppq960(clip.local_start_tick, policy.source_ppq)?;
                let scaled_dur = scale_tick_to_ppq960(clip.duration_tick, policy.source_ppq)?;
                if scaled_dur == 0 {
                    if policy.drop_zero_duration_events {
                        warnings.push(FlattenWarning::ZeroDurationSkipped {
                            section_id: section.id,
                            is_chord: false,
                            event_id: clip.id.0,
                        });
                        continue;
                    }
                    return Err(FlattenError::ClipZeroDuration {
                        section_id: section.id,
                        clip_id: clip.id,
                    });
                }

                let (tx_start, tx_dur) =
                    transform_event_window(scaled_start, scaled_dur, base_len, entry.variation)?;
                let local_end = tx_start
                    .checked_add(tx_dur)
                    .ok_or(FlattenError::TickOverflow)?;

                let mut clipped_local_end = local_end;
                let mut was_truncated = false;
                if local_end > effective_len {
                    match policy.tail_policy {
                        RepeatTailPolicy::RejectOverflow => {
                            return Err(FlattenError::ClipBoundaryOverflow {
                                section_id: section.id,
                                clip_id: clip.id,
                                event_end_tick: local_end,
                                section_length_tick: effective_len,
                            });
                        }
                        RepeatTailPolicy::TruncateAtBoundary => {
                            if tx_start >= effective_len {
                                warnings.push(FlattenWarning::ClipTruncatedAtBoundary {
                                    instance_index: inst_idx,
                                    clip_id: clip.id,
                                    original_end_tick: local_end,
                                    clipped_end_tick: effective_len,
                                });
                                truncated_count += 1;
                                continue;
                            }
                            clipped_local_end = effective_len;
                            was_truncated = true;
                            truncated_count += 1;
                            warnings.push(FlattenWarning::ClipTruncatedAtBoundary {
                                instance_index: inst_idx,
                                clip_id: clip.id,
                                original_end_tick: local_end,
                                clipped_end_tick: effective_len,
                            });
                        }
                        RepeatTailPolicy::CarryOver => {}
                    }
                }

                let g_start = global_start
                    .checked_add(tx_start)
                    .ok_or(FlattenError::TickOverflow)?;
                let g_end = global_start
                    .checked_add(clipped_local_end)
                    .ok_or(FlattenError::TickOverflow)?;
                let g_dur = g_end.saturating_sub(g_start);
                if g_dur == 0 {
                    continue;
                }

                let clip_transpose = if clip.is_midi {
                    entry.transpose_semitones
                } else {
                    0
                };
                clips.push(FlattenedClipInstance {
                    global_id: next_clip_gid,
                    source_clip_id: clip.id,
                    track_id: clip.track_id,
                    source_section_id: section.id,
                    instance_index: inst_idx,
                    global_start_tick: g_start,
                    global_end_tick: g_end,
                    duration_tick: g_dur,
                    is_midi: clip.is_midi,
                    was_truncated,
                    transpose_semitones: clip_transpose,
                    name: clip.name.clone(),
                });
                next_clip_gid += 1;
            }

            cursor_tick = global_end;
        }
    }

    let summary_base = FlattenSummary {
        total_sections_emitted: instances.len() as u64,
        total_chord_events_emitted: chords.len() as u64,
        total_clips_emitted: clips.len() as u64,
        total_markers_emitted: markers.len() as u64,
        total_duration_tick: cursor_tick,
        truncated_event_count: truncated_count,
        merged_chord_count: merged_count,
        muted_entries_skipped: muted_skipped,
        unique_sections_used: unique_sections.len() as u64,
        role_counts,
        pitch_class_histogram,
        fingerprint_fnv1a64: 0,
    };

    let mut plan = FlattenedArrangement {
        instances,
        chords,
        clips,
        markers,
        warnings,
        summary: summary_base,
    };
    plan.summary.fingerprint_fnv1a64 = compute_flatten_fingerprint(&plan);
    Ok(plan)
}

pub fn remap_global_tick_to_source(
    plan: &FlattenedArrangement,
    global_tick: u64,
) -> Option<SourceTickMapping> {
    for inst in &plan.instances {
        if global_tick >= inst.global_start_tick && global_tick < inst.global_end_tick {
            return Some(SourceTickMapping {
                instance_index: inst.instance_index,
                entry_id: inst.entry_id,
                section_id: inst.section_id,
                repeat_index: inst.repeat_index,
                local_tick: global_tick - inst.global_start_tick,
                effective_transpose: inst.effective_transpose,
            });
        }
    }
    None
}

pub fn slice_chords_in_range(
    plan: &FlattenedArrangement,
    start_tick: u64,
    end_tick: u64,
) -> Result<Vec<FlattenedChordEvent>, FlattenError> {
    if start_tick > end_tick {
        return Err(FlattenError::InvalidRange {
            start_tick,
            end_tick,
        });
    }
    let mut sliced = Vec::new();
    for ev in &plan.chords {
        if ev.global_end_tick <= start_tick || ev.global_start_tick >= end_tick {
            continue;
        }
        let s = ev.global_start_tick.max(start_tick);
        let e = ev.global_end_tick.min(end_tick);
        if e <= s {
            continue;
        }
        let mut copy = ev.clone();
        copy.global_start_tick = s;
        copy.global_end_tick = e;
        copy.duration_tick = e - s;
        copy.was_truncated =
            copy.was_truncated || s > ev.global_start_tick || e < ev.global_end_tick;
        sliced.push(copy);
    }
    Ok(sliced)
}

pub fn build_chord_timeline_map(chords: &[FlattenedChordEvent]) -> BTreeMap<u64, Vec<usize>> {
    let mut map: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (idx, ev) in chords.iter().enumerate() {
        map.entry(ev.global_start_tick).or_default().push(idx);
    }
    map
}

fn fnv1a_feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn compute_flatten_fingerprint(plan: &FlattenedArrangement) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, plan.instances.len() as u64);
    for inst in &plan.instances {
        fnv1a_feed_u64(&mut hash, inst.instance_index);
        fnv1a_feed_u64(&mut hash, inst.entry_id.0);
        fnv1a_feed_u64(&mut hash, inst.section_id.0);
        fnv1a_feed_u64(&mut hash, inst.repeat_index as u64);
        fnv1a_feed_u64(&mut hash, inst.global_start_tick);
        fnv1a_feed_u64(&mut hash, inst.global_end_tick);
        fnv1a_feed_u64(&mut hash, inst.effective_transpose as i64 as u64);
    }
    fnv1a_feed_u64(&mut hash, plan.chords.len() as u64);
    for ev in &plan.chords {
        fnv1a_feed_u64(&mut hash, ev.global_id);
        fnv1a_feed_u64(&mut hash, ev.global_start_tick);
        fnv1a_feed_u64(&mut hash, ev.global_end_tick);
        fnv1a_feed_u64(&mut hash, ev.chord.root.to_semitone() as u64);
        fnv1a_feed_bytes(&mut hash, ev.chord.symbol_text().as_bytes());
        fnv1a_feed_u64(&mut hash, ev.merged_count as u64);
    }
    fnv1a_feed_u64(&mut hash, plan.clips.len() as u64);
    for clip in &plan.clips {
        fnv1a_feed_u64(&mut hash, clip.global_id);
        fnv1a_feed_u64(&mut hash, clip.track_id.0);
        fnv1a_feed_u64(&mut hash, clip.global_start_tick);
        fnv1a_feed_u64(&mut hash, clip.global_end_tick);
        fnv1a_feed_u64(&mut hash, clip.transpose_semitones as i64 as u64);
    }
    hash
}

pub fn audit_flattened_arrangement(
    plan: &FlattenedArrangement,
    policy: &FlattenPolicy,
) -> FlattenAuditReport {
    let mut issues_zh = Vec::new();
    let mut prev_end = 0u64;
    for (idx, inst) in plan.instances.iter().enumerate() {
        if inst.instance_index != idx as u64 {
            issues_zh.push(format!(
                "段落实例序号不连续：期望 {idx}，实际 {}",
                inst.instance_index
            ));
        }
        if inst.global_start_tick != prev_end {
            issues_zh.push(format!(
                "段落实例 {} 存在时间轴缝隙或重叠：期望起点 {prev_end}，实际 {}",
                inst.instance_index, inst.global_start_tick
            ));
        }
        if inst.global_end_tick <= inst.global_start_tick {
            issues_zh.push(format!(
                "段落实例 {} 长度非正：起点 {}，终点 {}",
                inst.instance_index, inst.global_start_tick, inst.global_end_tick
            ));
        }
        prev_end = inst.global_end_tick;
    }

    if plan.summary.total_duration_tick != prev_end {
        issues_zh.push(format!(
            "汇总总时长不一致：统计值 {}，实际末尾 {}",
            plan.summary.total_duration_tick, prev_end
        ));
    }

    for ev in &plan.chords {
        if ev.global_end_tick <= ev.global_start_tick {
            issues_zh.push(format!("和弦事件 {} 结束位置不大于起点", ev.global_id));
        }
        if ev.duration_tick != ev.global_end_tick.saturating_sub(ev.global_start_tick) {
            issues_zh.push(format!(
                "和弦事件 {} 时长字段与起止差值不一致",
                ev.global_id
            ));
        }
        if policy.tail_policy != RepeatTailPolicy::CarryOver && ev.global_end_tick > prev_end {
            issues_zh.push(format!(
                "和弦事件 {} 结束位置 {} 超出时间轴总长度 {prev_end}",
                ev.global_id, ev.global_end_tick
            ));
        }
    }

    for clip in &plan.clips {
        if clip.global_end_tick <= clip.global_start_tick {
            issues_zh.push(format!("片段实例 {} 结束位置不大于起点", clip.global_id));
        }
        if clip.duration_tick != clip.global_end_tick.saturating_sub(clip.global_start_tick) {
            issues_zh.push(format!(
                "片段实例 {} 时长字段与起止差值不一致",
                clip.global_id
            ));
        }
    }

    let mut last_marker_tick = 0u64;
    for (idx, marker) in plan.markers.iter().enumerate() {
        if idx > 0 && marker.tick < last_marker_tick {
            issues_zh.push(format!(
                "段落标记 {} 时间轴未按单调不减排序：{}",
                marker.id.0, marker.tick
            ));
        }
        last_marker_tick = marker.tick;
    }

    let expected_fp = compute_flatten_fingerprint(plan);
    let fingerprint_matches = expected_fp == plan.summary.fingerprint_fnv1a64;
    if !fingerprint_matches {
        issues_zh.push(format!(
            "指纹校验失败：期望 0x{expected_fp:016x}，实际 0x{:016x}",
            plan.summary.fingerprint_fnv1a64
        ));
    }

    FlattenAuditReport {
        is_valid: issues_zh.is_empty(),
        issues_zh,
        checked_instances: plan.instances.len(),
        checked_chords: plan.chords.len(),
        checked_clips: plan.clips.len(),
        checked_markers: plan.markers.len(),
        fingerprint_matches,
    }
}

pub fn export_chord_progression_summary(plan: &FlattenedArrangement) -> String {
    let mut out = String::new();
    let by_inst = {
        let mut map: BTreeMap<u64, Vec<&FlattenedChordEvent>> = BTreeMap::new();
        for ev in &plan.chords {
            map.entry(ev.instance_index).or_default().push(ev);
        }
        map
    };

    for inst in &plan.instances {
        out.push_str(&format!(
            "[{}] {}（{}，{}..{} tick，移调 {:+}）: ",
            inst.instance_index + 1,
            inst.name,
            inst.role.name_zh(),
            inst.global_start_tick,
            inst.global_end_tick,
            inst.effective_transpose
        ));
        if let Some(list) = by_inst.get(&inst.instance_index) {
            for (idx, ev) in list.iter().enumerate() {
                if idx > 0 {
                    out.push_str(" -> ");
                }
                out.push_str(&ev.chord.symbol_text());
            }
        } else {
            out.push_str("（无和弦）");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
