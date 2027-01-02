use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV1A_PRIME: u64 = 1_099_511_628_211;
const DEFAULT_MAX_HISTORY: usize = 64;
const DEFAULT_MAX_EXPANDED_SEGMENTS: usize = 4096;
const DEFAULT_MAX_TOTAL_TICKS: u64 = 100_000_000;
const MAX_REPEAT_COUNT: u32 = 256;
const MAX_JUMP_STEPS: u32 = 64;
const MIN_TRANSPOSE_SEMITONES: i8 = -48;
const MAX_TRANSPOSE_SEMITONES: i8 = 48;
const MIN_GAIN_DB_MILLI: i32 = -60_000;
const MAX_GAIN_DB_MILLI: i32 = 24_000;
const MIN_TEMPO_BPM_MILLI: u32 = 20_000;
const MAX_TEMPO_BPM_MILLI: u32 = 400_000;
const BPS_FULL: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerPlaylistError {
    EmptyIdentifier {
        field: String,
    },
    EmptyName {
        field: String,
    },
    DuplicateSectionId {
        section_id: String,
    },
    DuplicatePlaylistId {
        playlist_id: String,
    },
    DuplicateEntryId {
        entry_id: String,
    },
    SectionNotFound {
        section_id: String,
    },
    PlaylistNotFound {
        playlist_id: String,
    },
    EntryNotFound {
        entry_id: String,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    SectionOverlap {
        left_id: String,
        right_id: String,
        overlap_start: u64,
        overlap_end: u64,
    },
    SectionReferencedByPlaylist {
        section_id: String,
        playlist_id: String,
    },
    SectionLocked {
        section_id: String,
    },
    PlaylistLocked {
        playlist_id: String,
    },
    InvalidRepeatCount {
        repeat_count: u32,
        max_allowed: u32,
    },
    InvalidTranspose {
        semitones: i8,
    },
    InvalidGain {
        gain_db_milli: i32,
    },
    InvalidTempo {
        tempo_bpm_milli: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidCrossfade {
        crossfade_ticks: u64,
        available_ticks: u64,
    },
    InvalidSplitTick {
        section_id: String,
        split_tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    SectionsNotAdjacent {
        left_id: String,
        right_id: String,
    },
    IndexOutOfBounds {
        index: usize,
        len: usize,
    },
    ReorderIdMismatch {
        expected: usize,
        actual: usize,
    },
    JumpTargetNotFound {
        entry_id: String,
        target_id: String,
    },
    JumpCycleDetected {
        entry_id: String,
        max_steps: u32,
    },
    EmptyPlaylist {
        playlist_id: String,
    },
    MaxExpandedSegmentsExceeded {
        limit: usize,
    },
    MaxTotalTicksExceeded {
        total_ticks: u64,
        limit: u64,
    },
    ArithmeticOverflow {
        context: String,
    },
    InvalidFlattenOptions {
        reason: String,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    UndoStackEmpty,
    RedoStackEmpty,
}

impl fmt::Display for ArrangerPlaylistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段“{field}”的标识符不能为空"),
            Self::EmptyName { field } => write!(f, "字段“{field}”的名称不能为空"),
            Self::DuplicateSectionId { section_id } => write!(f, "段落块标识“{section_id}”已存在"),
            Self::DuplicatePlaylistId { playlist_id } => {
                write!(f, "播放顺序链标识“{playlist_id}”已存在")
            }
            Self::DuplicateEntryId { entry_id } => write!(f, "顺序项标识“{entry_id}”已存在"),
            Self::SectionNotFound { section_id } => write!(f, "未找到段落块“{section_id}”"),
            Self::PlaylistNotFound { playlist_id } => {
                write!(f, "未找到播放顺序链“{playlist_id}”")
            }
            Self::EntryNotFound { entry_id } => write!(f, "未找到顺序项“{entry_id}”"),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的刻度范围：起点 {start_tick} 必须小于终点 {end_tick}"
            ),
            Self::SectionOverlap {
                left_id,
                right_id,
                overlap_start,
                overlap_end,
            } => write!(
                f,
                "段落块“{left_id}”与“{right_id}”在刻度区间 [{overlap_start}, {overlap_end}) 存在重叠"
            ),
            Self::SectionReferencedByPlaylist {
                section_id,
                playlist_id,
            } => write!(
                f,
                "段落块“{section_id}”仍被播放顺序链“{playlist_id}”引用，无法删除"
            ),
            Self::SectionLocked { section_id } => {
                write!(f, "段落块“{section_id}”处于锁定状态，禁止修改")
            }
            Self::PlaylistLocked { playlist_id } => {
                write!(f, "播放顺序链“{playlist_id}”处于锁定状态，禁止修改")
            }
            Self::InvalidRepeatCount {
                repeat_count,
                max_allowed,
            } => write!(
                f,
                "重复次数 {repeat_count} 非法，允许范围为 1 至 {max_allowed}"
            ),
            Self::InvalidTranspose { semitones } => {
                write!(
                    f,
                    "移调量 {semitones} 半音超出允许范围 [{MIN_TRANSPOSE_SEMITONES}, {MAX_TRANSPOSE_SEMITONES}]"
                )
            }
            Self::InvalidGain { gain_db_milli } => {
                write!(
                    f,
                    "增益偏移 {gain_db_milli} 毫分贝超出允许范围 [{MIN_GAIN_DB_MILLI}, {MAX_GAIN_DB_MILLI}]"
                )
            }
            Self::InvalidTempo { tempo_bpm_milli } => {
                write!(
                    f,
                    "速度 {tempo_bpm_milli} 毫拍/分超出允许范围 [{MIN_TEMPO_BPM_MILLI}, {MAX_TEMPO_BPM_MILLI}]"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号：{numerator}/{denominator}"),
            Self::InvalidCrossfade {
                crossfade_ticks,
                available_ticks,
            } => write!(
                f,
                "交叉淡变长度 {crossfade_ticks} 超出可用范围 {available_ticks}"
            ),
            Self::InvalidSplitTick {
                section_id,
                split_tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落块“{section_id}”的切分刻度 {split_tick} 必须严格位于区间 ({start_tick}, {end_tick}) 内"
            ),
            Self::SectionsNotAdjacent { left_id, right_id } => {
                write!(f, "段落块“{left_id}”与“{right_id}”不相邻，无法合并")
            }
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "索引 {index} 越界，当前长度为 {len}")
            }
            Self::ReorderIdMismatch { expected, actual } => {
                write!(
                    f,
                    "重排标识集合不匹配：期望 {expected} 项，实际提供 {actual} 项"
                )
            }
            Self::JumpTargetNotFound {
                entry_id,
                target_id,
            } => write!(f, "顺序项“{entry_id}”的跳转目标“{target_id}”不存在"),
            Self::JumpCycleDetected {
                entry_id,
                max_steps,
            } => write!(
                f,
                "顺序项“{entry_id}”触发跳转循环或超过最大跳步上限 {max_steps}"
            ),
            Self::EmptyPlaylist { playlist_id } => {
                write!(f, "播放顺序链“{playlist_id}”为空或没有可展开的有效项")
            }
            Self::MaxExpandedSegmentsExceeded { limit } => {
                write!(f, "展开片段数量超过上限 {limit}")
            }
            Self::MaxTotalTicksExceeded { total_ticks, limit } => {
                write!(f, "展开总刻度 {total_ticks} 超过上限 {limit}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算“{context}”时发生整数溢出")
            }
            Self::InvalidFlattenOptions { reason } => {
                write!(f, "展开选项非法：{reason}")
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突：期望 {expected}，当前为 {actual}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "校验和不匹配：期望 {expected:#018x}，实际为 {actual:#018x}"
                )
            }
            Self::UndoStackEmpty => f.write_str("撤销栈为空，无法继续撤销"),
            Self::RedoStackEmpty => f.write_str("重做栈为空，无法继续重做"),
        }
    }
}

impl std::error::Error for ArrangerPlaylistError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, ArrangerPlaylistError> {
        let range = Self {
            start_tick,
            end_tick,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), ArrangerPlaylistError> {
        if self.start_tick >= self.end_tick {
            return Err(ArrangerPlaylistError::InvalidTickRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }

    pub fn len(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_empty(&self) -> bool {
        self.start_tick >= self.end_tick
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlap_with(&self, other: &Self) -> Option<Self> {
        let start = self.start_tick.max(other.start_tick);
        let end = self.end_tick.min(other.end_tick);
        if start < end {
            Some(Self {
                start_tick: start,
                end_tick: end,
            })
        } else {
            None
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.overlap_with(other).is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    PostChorus,
    Bridge,
    Breakdown,
    Drop,
    Solo,
    Outro,
    Transition,
    Custom,
}

impl SectionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::PostChorus => "副歌尾",
            Self::Bridge => "桥段",
            Self::Breakdown => "分解段",
            Self::Drop => "爆发段",
            Self::Solo => "独奏",
            Self::Outro => "尾奏",
            Self::Transition => "过渡",
            Self::Custom => "自定义",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Intro => 1,
            Self::Verse => 2,
            Self::PreChorus => 3,
            Self::Chorus => 4,
            Self::PostChorus => 5,
            Self::Bridge => 6,
            Self::Breakdown => 7,
            Self::Drop => 8,
            Self::Solo => 9,
            Self::Outro => 10,
            Self::Transition => 11,
            Self::Custom => 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionBlock {
    pub id: String,
    pub name: String,
    pub kind: SectionKind,
    pub range: TickRange,
    pub color_index: u8,
    pub locked: bool,
    pub muted: bool,
    pub bypassed: bool,
    pub lead_in_ticks: u64,
    pub tail_ticks: u64,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub tempo_bpm_milli: u32,
    pub tags: BTreeSet<String>,
}

impl SectionBlock {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: SectionKind,
        range: TickRange,
    ) -> Result<Self, ArrangerPlaylistError> {
        let block = Self {
            id: id.into(),
            name: name.into(),
            kind,
            range,
            color_index: 0,
            locked: false,
            muted: false,
            bypassed: false,
            lead_in_ticks: 0,
            tail_ticks: 0,
            time_signature_num: 4,
            time_signature_den: 4,
            tempo_bpm_milli: 120_000,
            tags: BTreeSet::new(),
        };
        block.validate()?;
        Ok(block)
    }

    pub fn validate(&self) -> Result<(), ArrangerPlaylistError> {
        validate_non_empty(&self.id, "段落块标识", true)?;
        validate_non_empty(&self.name, "段落块名称", false)?;
        self.range.validate()?;
        if self.tempo_bpm_milli < MIN_TEMPO_BPM_MILLI || self.tempo_bpm_milli > MAX_TEMPO_BPM_MILLI
        {
            return Err(ArrangerPlaylistError::InvalidTempo {
                tempo_bpm_milli: self.tempo_bpm_milli,
            });
        }
        if self.time_signature_num == 0
            || !self.time_signature_den.is_power_of_two()
            || self.time_signature_den == 0
        {
            return Err(ArrangerPlaylistError::InvalidTimeSignature {
                numerator: self.time_signature_num,
                denominator: self.time_signature_den,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundaryMode {
    HardCut,
    Crossfade,
    OverlapTail,
    SeamlessPickup,
}

impl BoundaryMode {
    fn code(self) -> u8 {
        match self {
            Self::HardCut => 1,
            Self::Crossfade => 2,
            Self::OverlapTail => 3,
            Self::SeamlessPickup => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub entry_id: String,
    pub section_id: String,
    pub repeat_count: u32,
    pub enabled: bool,
    pub boundary_mode: BoundaryMode,
    pub crossfade_ticks: u64,
    pub transpose_semitones: i8,
    pub gain_db_milli: i32,
    pub entry_override_name: Option<String>,
    pub jump_target_entry_id: Option<String>,
    pub max_jumps: u32,
}

impl PlaylistEntry {
    pub fn new(
        entry_id: impl Into<String>,
        section_id: impl Into<String>,
        repeat_count: u32,
    ) -> Result<Self, ArrangerPlaylistError> {
        let entry = Self {
            entry_id: entry_id.into(),
            section_id: section_id.into(),
            repeat_count,
            enabled: true,
            boundary_mode: BoundaryMode::HardCut,
            crossfade_ticks: 0,
            transpose_semitones: 0,
            gain_db_milli: 0,
            entry_override_name: None,
            jump_target_entry_id: None,
            max_jumps: 1,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), ArrangerPlaylistError> {
        validate_non_empty(&self.entry_id, "顺序项标识", true)?;
        validate_non_empty(&self.section_id, "段落块引用标识", true)?;
        if self.repeat_count == 0 || self.repeat_count > MAX_REPEAT_COUNT {
            return Err(ArrangerPlaylistError::InvalidRepeatCount {
                repeat_count: self.repeat_count,
                max_allowed: MAX_REPEAT_COUNT,
            });
        }
        if self.transpose_semitones < MIN_TRANSPOSE_SEMITONES
            || self.transpose_semitones > MAX_TRANSPOSE_SEMITONES
        {
            return Err(ArrangerPlaylistError::InvalidTranspose {
                semitones: self.transpose_semitones,
            });
        }
        if self.gain_db_milli < MIN_GAIN_DB_MILLI || self.gain_db_milli > MAX_GAIN_DB_MILLI {
            return Err(ArrangerPlaylistError::InvalidGain {
                gain_db_milli: self.gain_db_milli,
            });
        }
        if self.max_jumps > MAX_JUMP_STEPS {
            return Err(ArrangerPlaylistError::JumpCycleDetected {
                entry_id: self.entry_id.clone(),
                max_steps: MAX_JUMP_STEPS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerPlaylist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub entries: Vec<PlaylistEntry>,
    pub locked: bool,
    pub active: bool,
    pub revision: u64,
}

impl ArrangerPlaylist {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<Self, ArrangerPlaylistError> {
        let playlist = Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            entries: Vec::new(),
            locked: false,
            active: false,
            revision: 0,
        };
        validate_non_empty(&playlist.id, "播放顺序链标识", true)?;
        validate_non_empty(&playlist.name, "播放顺序链名称", false)?;
        Ok(playlist)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlattenStrategy {
    LinearPreserveGaps,
    CompactSequential,
    PreserveCrossfadeOverlap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenOptions {
    pub strategy: FlattenStrategy,
    pub max_expanded_segments: usize,
    pub max_total_ticks: u64,
    pub include_disabled_as_skipped: bool,
    pub enforce_section_non_overlap: bool,
    pub default_crossfade_ticks: u64,
    pub sample_rate_hz: u32,
    pub ppq: u32,
}

impl Default for FlattenOptions {
    fn default() -> Self {
        Self {
            strategy: FlattenStrategy::CompactSequential,
            max_expanded_segments: DEFAULT_MAX_EXPANDED_SEGMENTS,
            max_total_ticks: DEFAULT_MAX_TOTAL_TICKS,
            include_disabled_as_skipped: false,
            enforce_section_non_overlap: true,
            default_crossfade_ticks: 0,
            sample_rate_hz: 48_000,
            ppq: 960,
        }
    }
}

impl FlattenOptions {
    pub fn validate(&self) -> Result<(), ArrangerPlaylistError> {
        if self.max_expanded_segments == 0 {
            return Err(ArrangerPlaylistError::InvalidFlattenOptions {
                reason: "最大展开片段数必须大于 0".to_string(),
            });
        }
        if self.max_total_ticks == 0 {
            return Err(ArrangerPlaylistError::InvalidFlattenOptions {
                reason: "最大展开总刻度必须大于 0".to_string(),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(ArrangerPlaylistError::InvalidFlattenOptions {
                reason: "采样率必须大于 0".to_string(),
            });
        }
        if self.ppq == 0 {
            return Err(ArrangerPlaylistError::InvalidFlattenOptions {
                reason: "每四分音符刻度数（PPQ）必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedSegment {
    pub output_index: usize,
    pub entry_id: String,
    pub section_id: String,
    pub display_name: String,
    pub kind: SectionKind,
    pub iteration_index: u32,
    pub total_iterations: u32,
    pub source_range: TickRange,
    pub expanded_range: TickRange,
    pub effective_transpose: i8,
    pub effective_gain_db_milli: i32,
    pub boundary_mode: BoundaryMode,
    pub applied_crossfade_ticks: u64,
    pub muted: bool,
    pub skipped: bool,
    pub tempo_bpm_milli: u32,
    pub sample_start: u64,
    pub sample_end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeRegion {
    pub from_output_index: usize,
    pub to_output_index: usize,
    pub from_section_id: String,
    pub to_section_id: String,
    pub range: TickRange,
    pub clamped_from_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTraceEvent {
    pub step_index: usize,
    pub from_entry_id: String,
    pub to_entry_id: String,
    pub jump_number: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePosition {
    pub output_index: usize,
    pub entry_id: String,
    pub section_id: String,
    pub iteration_index: u32,
    pub source_tick: u64,
    pub local_offset_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedPosition {
    pub output_index: usize,
    pub entry_id: String,
    pub section_id: String,
    pub iteration_index: u32,
    pub expanded_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedTimeline {
    pub playlist_id: String,
    pub playlist_name: String,
    pub strategy: FlattenStrategy,
    pub total_ticks: u64,
    pub total_samples: u64,
    pub segments: Vec<ExpandedSegment>,
    pub crossfades: Vec<CrossfadeRegion>,
    pub jump_trace: Vec<JumpTraceEvent>,
    pub checksum: u64,
}

impl ExpandedTimeline {
    pub fn active_segment_count(&self) -> usize {
        self.segments.iter().filter(|seg| !seg.skipped).count()
    }

    pub fn skipped_segment_count(&self) -> usize {
        self.segments.iter().filter(|seg| seg.skipped).count()
    }

    pub fn find_segment_at_tick(&self, expanded_tick: u64) -> Option<&ExpandedSegment> {
        let active: Vec<&ExpandedSegment> =
            self.segments.iter().filter(|seg| !seg.skipped).collect();
        if active.is_empty() {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = active.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let seg = active[mid];
            if seg.expanded_range.contains_tick(expanded_tick) {
                return Some(seg);
            }
            if expanded_tick < seg.expanded_range.start_tick {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        None
    }

    pub fn map_expanded_tick_to_source(&self, expanded_tick: u64) -> Option<SourcePosition> {
        let seg = self.find_segment_at_tick(expanded_tick)?;
        let local_offset = expanded_tick.saturating_sub(seg.expanded_range.start_tick);
        let source_tick = seg.source_range.start_tick.saturating_add(local_offset);
        Some(SourcePosition {
            output_index: seg.output_index,
            entry_id: seg.entry_id.clone(),
            section_id: seg.section_id.clone(),
            iteration_index: seg.iteration_index,
            source_tick,
            local_offset_ticks: local_offset,
        })
    }

    pub fn map_source_tick_to_expanded(&self, source_tick: u64) -> Vec<ExpandedPosition> {
        let mut result = Vec::new();
        for seg in &self.segments {
            if seg.skipped {
                continue;
            }
            if seg.source_range.contains_tick(source_tick) {
                let offset = source_tick.saturating_sub(seg.source_range.start_tick);
                result.push(ExpandedPosition {
                    output_index: seg.output_index,
                    entry_id: seg.entry_id.clone(),
                    section_id: seg.section_id.clone(),
                    iteration_index: seg.iteration_index,
                    expanded_tick: seg.expanded_range.start_tick.saturating_add(offset),
                });
            }
        }
        result
    }

    pub fn verify_checksum(&self) -> Result<(), ArrangerPlaylistError> {
        let actual = compute_expanded_checksum(self);
        if actual != self.checksum {
            return Err(ArrangerPlaylistError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "播放顺序链“{}”已展开为 {} 个有效片段（跳过 {} 个），总刻度 {}，交叉淡变区 {} 个，跳转 {} 次，校验和 {:#018x}",
            self.playlist_name,
            self.active_segment_count(),
            self.skipped_segment_count(),
            self.total_ticks,
            self.crossfades.len(),
            self.jump_trace.len(),
            self.checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineDiffSummary {
    pub added_segments: usize,
    pub removed_segments: usize,
    pub reordered_segments: usize,
    pub delta_total_ticks: i128,
    pub delta_crossfade_count: i64,
    pub before_checksum: u64,
    pub after_checksum: u64,
}

impl TimelineDiffSummary {
    pub fn is_identical(&self) -> bool {
        self.before_checksum == self.after_checksum
            && self.added_segments == 0
            && self.removed_segments == 0
            && self.reordered_segments == 0
            && self.delta_total_ticks == 0
    }
}

pub fn diff_expanded_timelines(
    before: &ExpandedTimeline,
    after: &ExpandedTimeline,
) -> TimelineDiffSummary {
    let mut before_counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut after_counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let before_seq: Vec<(&str, &str, u32)> = before
        .segments
        .iter()
        .filter(|s| !s.skipped)
        .map(|s| {
            *before_counts
                .entry((s.entry_id.as_str(), s.section_id.as_str()))
                .or_insert(0) += 1;
            (
                s.entry_id.as_str(),
                s.section_id.as_str(),
                s.iteration_index,
            )
        })
        .collect();
    let after_seq: Vec<(&str, &str, u32)> = after
        .segments
        .iter()
        .filter(|s| !s.skipped)
        .map(|s| {
            *after_counts
                .entry((s.entry_id.as_str(), s.section_id.as_str()))
                .or_insert(0) += 1;
            (
                s.entry_id.as_str(),
                s.section_id.as_str(),
                s.iteration_index,
            )
        })
        .collect();

    let mut keys: BTreeSet<(&str, &str)> = BTreeSet::new();
    for k in before_counts.keys() {
        keys.insert(*k);
    }
    for k in after_counts.keys() {
        keys.insert(*k);
    }

    let mut added_segments = 0usize;
    let mut removed_segments = 0usize;
    for key in keys {
        let b = before_counts.get(&key).copied().unwrap_or(0);
        let a = after_counts.get(&key).copied().unwrap_or(0);
        if a > b {
            added_segments += a - b;
        } else {
            removed_segments += b - a;
        }
    }

    let shared_len = before_seq.len().min(after_seq.len());
    let mut reordered_segments = 0usize;
    for idx in 0..shared_len {
        if before_seq[idx] != after_seq[idx] {
            reordered_segments += 1;
        }
    }

    let delta_total_ticks = (after.total_ticks as i128) - (before.total_ticks as i128);
    let delta_crossfade_count = (after.crossfades.len() as i64) - (before.crossfades.len() as i64);

    TimelineDiffSummary {
        added_segments,
        removed_segments,
        reordered_segments,
        delta_total_ticks,
        delta_crossfade_count,
        before_checksum: before.checksum,
        after_checksum: after.checksum,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub revision: u64,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerAuditReport {
    pub section_count: usize,
    pub playlist_count: usize,
    pub total_entry_count: usize,
    pub overlapping_section_pairs: usize,
    pub dangling_section_refs: usize,
    pub dangling_jump_refs: usize,
    pub empty_playlists: usize,
    pub compliance_score_bps: u32,
    pub checksum: u64,
    pub findings_zh: Vec<String>,
}

impl ArrangerAuditReport {
    pub fn is_clean(&self) -> bool {
        self.overlapping_section_pairs == 0
            && self.dangling_section_refs == 0
            && self.dangling_jump_refs == 0
            && self.empty_playlists == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub sections: BTreeMap<String, SectionBlock>,
    pub playlists: BTreeMap<String, ArrangerPlaylist>,
    pub active_playlist_id: Option<String>,
    pub revision: u64,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct ArrangerOrderEngine {
    sections: BTreeMap<String, SectionBlock>,
    playlists: BTreeMap<String, ArrangerPlaylist>,
    active_playlist_id: Option<String>,
    revision: u64,
    undo_stack: Vec<EngineSnapshot>,
    redo_stack: Vec<EngineSnapshot>,
    audit_log: Vec<AuditRecord>,
    max_history: usize,
}

impl Default for ArrangerOrderEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrangerOrderEngine {
    pub fn new() -> Self {
        Self {
            sections: BTreeMap::new(),
            playlists: BTreeMap::new(),
            active_playlist_id: None,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            audit_log: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_playlist_id(&self) -> Option<&str> {
        self.active_playlist_id.as_deref()
    }

    pub fn sections(&self) -> &BTreeMap<String, SectionBlock> {
        &self.sections
    }

    pub fn playlists(&self) -> &BTreeMap<String, ArrangerPlaylist> {
        &self.playlists
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn checksum(&self) -> u64 {
        compute_engine_checksum(
            &self.sections,
            &self.playlists,
            self.active_playlist_id.as_deref(),
            self.revision,
        )
    }

    pub fn export_snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            sections: self.sections.clone(),
            playlists: self.playlists.clone(),
            active_playlist_id: self.active_playlist_id.clone(),
            revision: self.revision,
            checksum: self.checksum(),
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &EngineSnapshot,
        expected_revision: Option<u64>,
    ) -> Result<(), ArrangerPlaylistError> {
        if let Some(expected) = expected_revision
            && self.revision != expected
        {
            return Err(ArrangerPlaylistError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        let actual_checksum = compute_engine_checksum(
            &snapshot.sections,
            &snapshot.playlists,
            snapshot.active_playlist_id.as_deref(),
            snapshot.revision,
        );
        if actual_checksum != snapshot.checksum {
            return Err(ArrangerPlaylistError::ChecksumMismatch {
                expected: snapshot.checksum,
                actual: actual_checksum,
            });
        }
        self.push_undo();
        self.sections = snapshot.sections.clone();
        self.playlists = snapshot.playlists.clone();
        self.active_playlist_id = snapshot.active_playlist_id.clone();
        self.revision = self.revision.saturating_add(1);
        self.record_audit(
            "恢复快照",
            format!("已从修订 {} 恢复状态", snapshot.revision),
        );
        Ok(())
    }

    pub fn undo(&mut self) -> Result<u64, ArrangerPlaylistError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or(ArrangerPlaylistError::UndoStackEmpty)?;
        let current = self.export_snapshot();
        self.redo_stack.push(current);
        self.sections = prev.sections;
        self.playlists = prev.playlists;
        self.active_playlist_id = prev.active_playlist_id;
        self.revision = prev.revision;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, ArrangerPlaylistError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(ArrangerPlaylistError::RedoStackEmpty)?;
        let current = self.export_snapshot();
        self.undo_stack.push(current);
        self.sections = next.sections;
        self.playlists = next.playlists;
        self.active_playlist_id = next.active_playlist_id;
        self.revision = next.revision;
        Ok(self.revision)
    }

    pub fn register_section(&mut self, section: SectionBlock) -> Result<(), ArrangerPlaylistError> {
        section.validate()?;
        if self.sections.contains_key(&section.id) {
            return Err(ArrangerPlaylistError::DuplicateSectionId {
                section_id: section.id,
            });
        }
        for existing in self.sections.values() {
            if let Some(overlap) = existing.range.overlap_with(&section.range) {
                return Err(ArrangerPlaylistError::SectionOverlap {
                    left_id: existing.id.clone(),
                    right_id: section.id,
                    overlap_start: overlap.start_tick,
                    overlap_end: overlap.end_tick,
                });
            }
        }
        let sec_id = section.id.clone();
        self.push_undo();
        self.sections.insert(sec_id.clone(), section);
        self.bump_revision("注册段落块", format!("新增段落块“{sec_id}”"));
        Ok(())
    }

    pub fn update_section(&mut self, section: SectionBlock) -> Result<(), ArrangerPlaylistError> {
        section.validate()?;
        let existing = self.sections.get(&section.id).ok_or_else(|| {
            ArrangerPlaylistError::SectionNotFound {
                section_id: section.id.clone(),
            }
        })?;
        if existing.locked {
            return Err(ArrangerPlaylistError::SectionLocked {
                section_id: section.id,
            });
        }
        for other in self.sections.values() {
            if other.id == section.id {
                continue;
            }
            if let Some(overlap) = other.range.overlap_with(&section.range) {
                return Err(ArrangerPlaylistError::SectionOverlap {
                    left_id: other.id.clone(),
                    right_id: section.id,
                    overlap_start: overlap.start_tick,
                    overlap_end: overlap.end_tick,
                });
            }
        }
        let sec_id = section.id.clone();
        self.push_undo();
        self.sections.insert(sec_id.clone(), section);
        self.bump_revision("更新段落块", format!("更新段落块“{sec_id}”"));
        Ok(())
    }

    pub fn set_section_locked(
        &mut self,
        section_id: &str,
        locked: bool,
    ) -> Result<(), ArrangerPlaylistError> {
        if !self.sections.contains_key(section_id) {
            return Err(ArrangerPlaylistError::SectionNotFound {
                section_id: section_id.to_string(),
            });
        }
        self.push_undo();
        if let Some(sec) = self.sections.get_mut(section_id) {
            sec.locked = locked;
        }
        self.bump_revision(
            "切换段落锁",
            format!(
                "段落块“{section_id}”锁定状态设为 {}",
                if locked { "锁定" } else { "解锁" }
            ),
        );
        Ok(())
    }

    pub fn remove_section(
        &mut self,
        section_id: &str,
    ) -> Result<SectionBlock, ArrangerPlaylistError> {
        let sec = self.sections.get(section_id).ok_or_else(|| {
            ArrangerPlaylistError::SectionNotFound {
                section_id: section_id.to_string(),
            }
        })?;
        if sec.locked {
            return Err(ArrangerPlaylistError::SectionLocked {
                section_id: section_id.to_string(),
            });
        }
        for playlist in self.playlists.values() {
            if playlist.entries.iter().any(|e| e.section_id == section_id) {
                return Err(ArrangerPlaylistError::SectionReferencedByPlaylist {
                    section_id: section_id.to_string(),
                    playlist_id: playlist.id.clone(),
                });
            }
        }
        self.push_undo();
        let removed = self.sections.remove(section_id).ok_or_else(|| {
            ArrangerPlaylistError::SectionNotFound {
                section_id: section_id.to_string(),
            }
        })?;
        self.bump_revision("移除段落块", format!("移除段落块“{section_id}”"));
        Ok(removed)
    }

    pub fn split_section_at_tick(
        &mut self,
        section_id: &str,
        split_tick: u64,
        right_id: impl Into<String>,
        right_name: impl Into<String>,
    ) -> Result<(), ArrangerPlaylistError> {
        let right_id = right_id.into();
        let right_name = right_name.into();
        validate_non_empty(&right_id, "右侧段落块标识", true)?;
        validate_non_empty(&right_name, "右侧段落块名称", false)?;
        if self.sections.contains_key(&right_id) {
            return Err(ArrangerPlaylistError::DuplicateSectionId {
                section_id: right_id,
            });
        }
        let original = self
            .sections
            .get(section_id)
            .ok_or_else(|| ArrangerPlaylistError::SectionNotFound {
                section_id: section_id.to_string(),
            })?
            .clone();
        if original.locked {
            return Err(ArrangerPlaylistError::SectionLocked {
                section_id: section_id.to_string(),
            });
        }
        if split_tick <= original.range.start_tick || split_tick >= original.range.end_tick {
            return Err(ArrangerPlaylistError::InvalidSplitTick {
                section_id: section_id.to_string(),
                split_tick,
                start_tick: original.range.start_tick,
                end_tick: original.range.end_tick,
            });
        }
        let left_range = TickRange::new(original.range.start_tick, split_tick)?;
        let right_range = TickRange::new(split_tick, original.range.end_tick)?;
        let mut left = original.clone();
        left.range = left_range;
        let mut right = original;
        right.id = right_id.clone();
        right.name = right_name;
        right.range = right_range;
        self.push_undo();
        self.sections.insert(section_id.to_string(), left);
        self.sections.insert(right_id.clone(), right);
        self.bump_revision(
            "切分段落块",
            format!("段落块“{section_id}”于刻度 {split_tick} 切分为“{section_id}”与“{right_id}”"),
        );
        Ok(())
    }

    pub fn merge_adjacent_sections(
        &mut self,
        left_id: &str,
        right_id: &str,
    ) -> Result<(), ArrangerPlaylistError> {
        let left = self
            .sections
            .get(left_id)
            .ok_or_else(|| ArrangerPlaylistError::SectionNotFound {
                section_id: left_id.to_string(),
            })?
            .clone();
        let right = self
            .sections
            .get(right_id)
            .ok_or_else(|| ArrangerPlaylistError::SectionNotFound {
                section_id: right_id.to_string(),
            })?
            .clone();
        if left.locked {
            return Err(ArrangerPlaylistError::SectionLocked {
                section_id: left_id.to_string(),
            });
        }
        if right.locked {
            return Err(ArrangerPlaylistError::SectionLocked {
                section_id: right_id.to_string(),
            });
        }
        if left.range.end_tick != right.range.start_tick {
            return Err(ArrangerPlaylistError::SectionsNotAdjacent {
                left_id: left_id.to_string(),
                right_id: right_id.to_string(),
            });
        }
        for playlist in self.playlists.values() {
            if playlist.entries.iter().any(|e| e.section_id == right_id) {
                return Err(ArrangerPlaylistError::SectionReferencedByPlaylist {
                    section_id: right_id.to_string(),
                    playlist_id: playlist.id.clone(),
                });
            }
        }
        let mut merged = left;
        merged.range = TickRange::new(merged.range.start_tick, right.range.end_tick)?;
        merged.tail_ticks = right.tail_ticks;
        for tag in right.tags {
            merged.tags.insert(tag);
        }
        self.push_undo();
        self.sections.remove(right_id);
        self.sections.insert(left_id.to_string(), merged);
        self.bump_revision(
            "合并段落块",
            format!("已将相邻段落块“{left_id}”与“{right_id}”合并"),
        );
        Ok(())
    }

    pub fn create_playlist(
        &mut self,
        playlist_id: impl Into<String>,
        name: impl Into<String>,
        set_active: bool,
    ) -> Result<(), ArrangerPlaylistError> {
        let playlist = ArrangerPlaylist::new(playlist_id, name)?;
        if self.playlists.contains_key(&playlist.id) {
            return Err(ArrangerPlaylistError::DuplicatePlaylistId {
                playlist_id: playlist.id,
            });
        }
        let id = playlist.id.clone();
        self.push_undo();
        if set_active || self.active_playlist_id.is_none() {
            for pl in self.playlists.values_mut() {
                pl.active = false;
            }
            let mut active_pl = playlist;
            active_pl.active = true;
            self.playlists.insert(id.clone(), active_pl);
            self.active_playlist_id = Some(id.clone());
        } else {
            self.playlists.insert(id.clone(), playlist);
        }
        self.bump_revision("新建顺序链", format!("创建播放顺序链“{id}”"));
        Ok(())
    }

    pub fn clone_playlist(
        &mut self,
        source_playlist_id: &str,
        new_playlist_id: impl Into<String>,
        new_name: impl Into<String>,
    ) -> Result<(), ArrangerPlaylistError> {
        let new_id = new_playlist_id.into();
        let new_name = new_name.into();
        validate_non_empty(&new_id, "新播放顺序链标识", true)?;
        validate_non_empty(&new_name, "新播放顺序链名称", false)?;
        if self.playlists.contains_key(&new_id) {
            return Err(ArrangerPlaylistError::DuplicatePlaylistId {
                playlist_id: new_id,
            });
        }
        let mut cloned = self
            .playlists
            .get(source_playlist_id)
            .ok_or_else(|| ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: source_playlist_id.to_string(),
            })?
            .clone();
        cloned.id = new_id.clone();
        cloned.name = new_name;
        cloned.locked = false;
        cloned.active = false;
        cloned.revision = 0;
        self.push_undo();
        self.playlists.insert(new_id.clone(), cloned);
        self.bump_revision(
            "克隆顺序链",
            format!("已从“{source_playlist_id}”克隆新播放顺序链“{new_id}”"),
        );
        Ok(())
    }

    pub fn delete_playlist(
        &mut self,
        playlist_id: &str,
    ) -> Result<ArrangerPlaylist, ArrangerPlaylistError> {
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        self.push_undo();
        let removed = self.playlists.remove(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if self.active_playlist_id.as_deref() == Some(playlist_id) {
            self.active_playlist_id = self.playlists.keys().next().cloned();
            if let Some(new_active) = self.active_playlist_id.clone()
                && let Some(active_pl) = self.playlists.get_mut(&new_active)
            {
                active_pl.active = true;
            }
        }
        self.bump_revision("删除顺序链", format!("已删除播放顺序链“{playlist_id}”"));
        Ok(removed)
    }

    pub fn set_active_playlist(&mut self, playlist_id: &str) -> Result<(), ArrangerPlaylistError> {
        if !self.playlists.contains_key(playlist_id) {
            return Err(ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            });
        }
        self.push_undo();
        for pl in self.playlists.values_mut() {
            pl.active = pl.id == playlist_id;
        }
        self.active_playlist_id = Some(playlist_id.to_string());
        self.bump_revision(
            "切换激活顺序链",
            format!("当前激活播放顺序链切换为“{playlist_id}”"),
        );
        Ok(())
    }

    pub fn set_playlist_locked(
        &mut self,
        playlist_id: &str,
        locked: bool,
    ) -> Result<(), ArrangerPlaylistError> {
        if !self.playlists.contains_key(playlist_id) {
            return Err(ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            });
        }
        self.push_undo();
        if let Some(pl) = self.playlists.get_mut(playlist_id) {
            pl.locked = locked;
            pl.revision = pl.revision.saturating_add(1);
        }
        self.bump_revision(
            "切换顺序链锁",
            format!(
                "播放顺序链“{playlist_id}”锁定状态设为 {}",
                if locked { "锁定" } else { "解锁" }
            ),
        );
        Ok(())
    }

    pub fn append_entry(
        &mut self,
        playlist_id: &str,
        entry: PlaylistEntry,
    ) -> Result<(), ArrangerPlaylistError> {
        let len = self
            .playlists
            .get(playlist_id)
            .ok_or_else(|| ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            })?
            .entries
            .len();
        self.insert_entry(playlist_id, len, entry)
    }

    pub fn insert_entry(
        &mut self,
        playlist_id: &str,
        index: usize,
        entry: PlaylistEntry,
    ) -> Result<(), ArrangerPlaylistError> {
        entry.validate()?;
        if !self.sections.contains_key(&entry.section_id) {
            return Err(ArrangerPlaylistError::SectionNotFound {
                section_id: entry.section_id,
            });
        }
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        if index > pl.entries.len() {
            return Err(ArrangerPlaylistError::IndexOutOfBounds {
                index,
                len: pl.entries.len(),
            });
        }
        if pl.entries.iter().any(|e| e.entry_id == entry.entry_id) {
            return Err(ArrangerPlaylistError::DuplicateEntryId {
                entry_id: entry.entry_id,
            });
        }
        let entry_id = entry.entry_id.clone();
        self.push_undo();
        if let Some(pl_mut) = self.playlists.get_mut(playlist_id) {
            pl_mut.entries.insert(index, entry);
            pl_mut.revision = pl_mut.revision.saturating_add(1);
        }
        self.bump_revision(
            "插入顺序项",
            format!("向顺序链“{playlist_id}”位置 {index} 插入顺序项“{entry_id}”"),
        );
        Ok(())
    }

    pub fn remove_entry(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
    ) -> Result<PlaylistEntry, ArrangerPlaylistError> {
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        let pos = pl
            .entries
            .iter()
            .position(|e| e.entry_id == entry_id)
            .ok_or_else(|| ArrangerPlaylistError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;
        self.push_undo();
        let removed = {
            let pl_mut = self.playlists.get_mut(playlist_id).ok_or_else(|| {
                ArrangerPlaylistError::PlaylistNotFound {
                    playlist_id: playlist_id.to_string(),
                }
            })?;
            let item = pl_mut.entries.remove(pos);
            for other in &mut pl_mut.entries {
                if other.jump_target_entry_id.as_deref() == Some(entry_id) {
                    other.jump_target_entry_id = None;
                }
            }
            pl_mut.revision = pl_mut.revision.saturating_add(1);
            item
        };
        self.bump_revision(
            "移除顺序项",
            format!("从顺序链“{playlist_id}”移除顺序项“{entry_id}”"),
        );
        Ok(removed)
    }

    pub fn move_entry(
        &mut self,
        playlist_id: &str,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), ArrangerPlaylistError> {
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        let len = pl.entries.len();
        if from_index >= len {
            return Err(ArrangerPlaylistError::IndexOutOfBounds {
                index: from_index,
                len,
            });
        }
        if to_index >= len {
            return Err(ArrangerPlaylistError::IndexOutOfBounds {
                index: to_index,
                len,
            });
        }
        if from_index == to_index {
            return Ok(());
        }
        self.push_undo();
        if let Some(pl_mut) = self.playlists.get_mut(playlist_id) {
            let item = pl_mut.entries.remove(from_index);
            pl_mut.entries.insert(to_index, item);
            pl_mut.revision = pl_mut.revision.saturating_add(1);
        }
        self.bump_revision(
            "移动顺序项",
            format!("顺序链“{playlist_id}”中顺序项从位置 {from_index} 移动至 {to_index}"),
        );
        Ok(())
    }

    pub fn reorder_entries_by_ids(
        &mut self,
        playlist_id: &str,
        ordered_entry_ids: &[String],
    ) -> Result<(), ArrangerPlaylistError> {
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        if ordered_entry_ids.len() != pl.entries.len() {
            return Err(ArrangerPlaylistError::ReorderIdMismatch {
                expected: pl.entries.len(),
                actual: ordered_entry_ids.len(),
            });
        }
        let existing_set: BTreeSet<&str> = pl.entries.iter().map(|e| e.entry_id.as_str()).collect();
        let requested_set: BTreeSet<&str> = ordered_entry_ids.iter().map(String::as_str).collect();
        if existing_set != requested_set {
            return Err(ArrangerPlaylistError::ReorderIdMismatch {
                expected: existing_set.len(),
                actual: requested_set.len(),
            });
        }
        let mut by_id: BTreeMap<String, PlaylistEntry> = BTreeMap::new();
        for item in &pl.entries {
            by_id.insert(item.entry_id.clone(), item.clone());
        }
        let mut reordered = Vec::with_capacity(ordered_entry_ids.len());
        for id in ordered_entry_ids {
            if let Some(entry) = by_id.remove(id) {
                reordered.push(entry);
            }
        }
        self.push_undo();
        if let Some(pl_mut) = self.playlists.get_mut(playlist_id) {
            pl_mut.entries = reordered;
            pl_mut.revision = pl_mut.revision.saturating_add(1);
        }
        self.bump_revision("批量重排顺序项", format!("顺序链“{playlist_id}”已完成重排"));
        Ok(())
    }

    pub fn set_entry_repeat(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        repeat_count: u32,
    ) -> Result<(), ArrangerPlaylistError> {
        if repeat_count == 0 || repeat_count > MAX_REPEAT_COUNT {
            return Err(ArrangerPlaylistError::InvalidRepeatCount {
                repeat_count,
                max_allowed: MAX_REPEAT_COUNT,
            });
        }
        self.mutate_entry(playlist_id, entry_id, "设置重复次数", |entry| {
            entry.repeat_count = repeat_count;
            Ok(())
        })
    }

    pub fn set_entry_enabled(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        enabled: bool,
    ) -> Result<(), ArrangerPlaylistError> {
        self.mutate_entry(playlist_id, entry_id, "切换启用状态", |entry| {
            entry.enabled = enabled;
            Ok(())
        })
    }

    pub fn set_entry_boundary(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        boundary_mode: BoundaryMode,
        crossfade_ticks: u64,
    ) -> Result<(), ArrangerPlaylistError> {
        self.mutate_entry(playlist_id, entry_id, "设置边界衔接模式", |entry| {
            entry.boundary_mode = boundary_mode;
            entry.crossfade_ticks = crossfade_ticks;
            Ok(())
        })
    }

    pub fn set_entry_transpose(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        semitones: i8,
    ) -> Result<(), ArrangerPlaylistError> {
        if semitones < MIN_TRANSPOSE_SEMITONES || semitones > MAX_TRANSPOSE_SEMITONES {
            return Err(ArrangerPlaylistError::InvalidTranspose { semitones });
        }
        self.mutate_entry(playlist_id, entry_id, "设置移调量", |entry| {
            entry.transpose_semitones = semitones;
            Ok(())
        })
    }

    pub fn set_entry_gain(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        gain_db_milli: i32,
    ) -> Result<(), ArrangerPlaylistError> {
        if gain_db_milli < MIN_GAIN_DB_MILLI || gain_db_milli > MAX_GAIN_DB_MILLI {
            return Err(ArrangerPlaylistError::InvalidGain { gain_db_milli });
        }
        self.mutate_entry(playlist_id, entry_id, "设置增益偏移", |entry| {
            entry.gain_db_milli = gain_db_milli;
            Ok(())
        })
    }

    pub fn set_entry_jump_target(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        target_entry_id: Option<String>,
        max_jumps: u32,
    ) -> Result<(), ArrangerPlaylistError> {
        if max_jumps > MAX_JUMP_STEPS {
            return Err(ArrangerPlaylistError::JumpCycleDetected {
                entry_id: entry_id.to_string(),
                max_steps: MAX_JUMP_STEPS,
            });
        }
        if let Some(target_id) = target_entry_id.as_deref() {
            let pl = self.playlists.get(playlist_id).ok_or_else(|| {
                ArrangerPlaylistError::PlaylistNotFound {
                    playlist_id: playlist_id.to_string(),
                }
            })?;
            if !pl.entries.iter().any(|e| e.entry_id == target_id) {
                return Err(ArrangerPlaylistError::JumpTargetNotFound {
                    entry_id: entry_id.to_string(),
                    target_id: target_id.to_string(),
                });
            }
        }
        self.mutate_entry(playlist_id, entry_id, "设置跳转目标", |entry| {
            entry.jump_target_entry_id = target_entry_id;
            entry.max_jumps = max_jumps;
            Ok(())
        })
    }

    pub fn flatten_playlist(
        &self,
        playlist_id: &str,
        options: &FlattenOptions,
    ) -> Result<ExpandedTimeline, ArrangerPlaylistError> {
        options.validate()?;
        let playlist = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if playlist.entries.is_empty() {
            return Err(ArrangerPlaylistError::EmptyPlaylist {
                playlist_id: playlist_id.to_string(),
            });
        }

        if options.enforce_section_non_overlap {
            self.check_section_non_overlap()?;
        }

        let mut entry_index_map: BTreeMap<&str, usize> = BTreeMap::new();
        for (idx, entry) in playlist.entries.iter().enumerate() {
            entry_index_map.insert(entry.entry_id.as_str(), idx);
        }

        let mut segments: Vec<ExpandedSegment> = Vec::new();
        let mut crossfades: Vec<CrossfadeRegion> = Vec::new();
        let mut jump_trace: Vec<JumpTraceEvent> = Vec::new();
        let mut jump_counts: BTreeMap<String, u32> = BTreeMap::new();
        let mut cursor_ticks: u64 = 0;
        let mut cursor_samples: u64 = 0;
        let mut prev_active_idx: Option<usize> = None;
        let mut current_pos: usize = 0;
        let mut total_steps: usize = 0;

        while current_pos < playlist.entries.len() {
            total_steps = total_steps.saturating_add(1);
            if total_steps > options.max_expanded_segments.saturating_mul(2) {
                return Err(ArrangerPlaylistError::JumpCycleDetected {
                    entry_id: playlist.entries[current_pos].entry_id.clone(),
                    max_steps: MAX_JUMP_STEPS,
                });
            }

            let entry = &playlist.entries[current_pos];
            let section = self.sections.get(&entry.section_id).ok_or_else(|| {
                ArrangerPlaylistError::SectionNotFound {
                    section_id: entry.section_id.clone(),
                }
            })?;

            if !entry.enabled || section.bypassed {
                if options.include_disabled_as_skipped {
                    if segments.len() >= options.max_expanded_segments {
                        return Err(ArrangerPlaylistError::MaxExpandedSegmentsExceeded {
                            limit: options.max_expanded_segments,
                        });
                    }
                    let placeholder_end = cursor_ticks.saturating_add(1);
                    segments.push(ExpandedSegment {
                        output_index: segments.len(),
                        entry_id: entry.entry_id.clone(),
                        section_id: section.id.clone(),
                        display_name: entry
                            .entry_override_name
                            .clone()
                            .unwrap_or_else(|| section.name.clone()),
                        kind: section.kind,
                        iteration_index: 0,
                        total_iterations: entry.repeat_count,
                        source_range: section.range,
                        expanded_range: TickRange {
                            start_tick: cursor_ticks,
                            end_tick: placeholder_end,
                        },
                        effective_transpose: entry.transpose_semitones,
                        effective_gain_db_milli: entry.gain_db_milli,
                        boundary_mode: entry.boundary_mode,
                        applied_crossfade_ticks: 0,
                        muted: section.muted,
                        skipped: true,
                        tempo_bpm_milli: section.tempo_bpm_milli,
                        sample_start: cursor_samples,
                        sample_end: cursor_samples,
                    });
                }
                current_pos += 1;
                continue;
            }

            for iteration in 0..entry.repeat_count {
                if segments.len() >= options.max_expanded_segments {
                    return Err(ArrangerPlaylistError::MaxExpandedSegmentsExceeded {
                        limit: options.max_expanded_segments,
                    });
                }

                let seg_len = section.range.len();
                let requested_xfade = if entry.boundary_mode == BoundaryMode::Crossfade
                    || entry.boundary_mode == BoundaryMode::OverlapTail
                {
                    if entry.crossfade_ticks > 0 {
                        entry.crossfade_ticks
                    } else {
                        options.default_crossfade_ticks
                    }
                } else {
                    0
                };

                let (start_tick, applied_xfade) = if let Some(prev_idx) = prev_active_idx {
                    let prev_len = segments[prev_idx].expanded_range.len();
                    let max_xfade = prev_len.min(seg_len) / 2;
                    let clamped = requested_xfade.min(max_xfade);
                    match options.strategy {
                        FlattenStrategy::LinearPreserveGaps => {
                            let prev_sec_end = segments[prev_idx].source_range.end_tick;
                            let gap = if section.range.start_tick > prev_sec_end && iteration == 0 {
                                section.range.start_tick - prev_sec_end
                            } else {
                                0
                            };
                            let st = cursor_ticks.checked_add(gap).ok_or_else(|| {
                                ArrangerPlaylistError::ArithmeticOverflow {
                                    context: "展开间隙累加".to_string(),
                                }
                            })?;
                            (st, 0)
                        }
                        FlattenStrategy::CompactSequential => (cursor_ticks, 0),
                        FlattenStrategy::PreserveCrossfadeOverlap => {
                            if clamped > 0 {
                                let st = cursor_ticks.saturating_sub(clamped);
                                (st, clamped)
                            } else {
                                (cursor_ticks, 0)
                            }
                        }
                    }
                } else {
                    (cursor_ticks, 0)
                };

                let end_tick = start_tick.checked_add(seg_len).ok_or_else(|| {
                    ArrangerPlaylistError::ArithmeticOverflow {
                        context: "展开段落终点计算".to_string(),
                    }
                })?;
                if end_tick > options.max_total_ticks {
                    return Err(ArrangerPlaylistError::MaxTotalTicksExceeded {
                        total_ticks: end_tick,
                        limit: options.max_total_ticks,
                    });
                }

                let seg_samples = ticks_to_samples(
                    seg_len,
                    section.tempo_bpm_milli,
                    options.ppq,
                    options.sample_rate_hz,
                )?;
                let sample_start = if applied_xfade > 0 {
                    let xfade_samples = ticks_to_samples(
                        applied_xfade,
                        section.tempo_bpm_milli,
                        options.ppq,
                        options.sample_rate_hz,
                    )?;
                    cursor_samples.saturating_sub(xfade_samples)
                } else {
                    cursor_samples
                };
                let sample_end = sample_start.checked_add(seg_samples).ok_or_else(|| {
                    ArrangerPlaylistError::ArithmeticOverflow {
                        context: "展开采样终点计算".to_string(),
                    }
                })?;

                let out_idx = segments.len();
                if let Some(prev_idx) = prev_active_idx
                    && applied_xfade > 0
                {
                    crossfades.push(CrossfadeRegion {
                        from_output_index: prev_idx,
                        to_output_index: out_idx,
                        from_section_id: segments[prev_idx].section_id.clone(),
                        to_section_id: section.id.clone(),
                        range: TickRange {
                            start_tick,
                            end_tick: start_tick.saturating_add(applied_xfade),
                        },
                        clamped_from_ticks: requested_xfade,
                    });
                }

                let display_name = if let Some(ref custom) = entry.entry_override_name {
                    custom.clone()
                } else if entry.repeat_count > 1 {
                    format!("{} #{}", section.name, iteration + 1)
                } else {
                    section.name.clone()
                };

                segments.push(ExpandedSegment {
                    output_index: out_idx,
                    entry_id: entry.entry_id.clone(),
                    section_id: section.id.clone(),
                    display_name,
                    kind: section.kind,
                    iteration_index: iteration,
                    total_iterations: entry.repeat_count,
                    source_range: section.range,
                    expanded_range: TickRange {
                        start_tick,
                        end_tick,
                    },
                    effective_transpose: entry.transpose_semitones,
                    effective_gain_db_milli: entry.gain_db_milli,
                    boundary_mode: entry.boundary_mode,
                    applied_crossfade_ticks: applied_xfade,
                    muted: section.muted,
                    skipped: false,
                    tempo_bpm_milli: section.tempo_bpm_milli,
                    sample_start,
                    sample_end,
                });

                prev_active_idx = Some(out_idx);
                cursor_ticks = end_tick;
                cursor_samples = sample_end;
            }

            if let Some(target_id) = entry.jump_target_entry_id.as_deref() {
                let target_idx = entry_index_map.get(target_id).copied().ok_or_else(|| {
                    ArrangerPlaylistError::JumpTargetNotFound {
                        entry_id: entry.entry_id.clone(),
                        target_id: target_id.to_string(),
                    }
                })?;
                let taken = jump_counts.entry(entry.entry_id.clone()).or_insert(0);
                if *taken < entry.max_jumps {
                    *taken += 1;
                    jump_trace.push(JumpTraceEvent {
                        step_index: jump_trace.len(),
                        from_entry_id: entry.entry_id.clone(),
                        to_entry_id: target_id.to_string(),
                        jump_number: *taken,
                    });
                    current_pos = target_idx;
                    continue;
                }
            }

            current_pos += 1;
        }

        if !segments.iter().any(|seg| !seg.skipped) {
            return Err(ArrangerPlaylistError::EmptyPlaylist {
                playlist_id: playlist_id.to_string(),
            });
        }

        let mut timeline = ExpandedTimeline {
            playlist_id: playlist.id.clone(),
            playlist_name: playlist.name.clone(),
            strategy: options.strategy,
            total_ticks: cursor_ticks,
            total_samples: cursor_samples,
            segments,
            crossfades,
            jump_trace,
            checksum: 0,
        };
        timeline.checksum = compute_expanded_checksum(&timeline);
        Ok(timeline)
    }

    pub fn audit_engine(&self) -> ArrangerAuditReport {
        let mut findings_zh = Vec::new();
        let mut overlapping_section_pairs = 0usize;
        let ordered_sections: Vec<&SectionBlock> = self.sections.values().collect();
        for i in 0..ordered_sections.len() {
            for j in (i + 1)..ordered_sections.len() {
                if let Some(overlap) = ordered_sections[i]
                    .range
                    .overlap_with(&ordered_sections[j].range)
                {
                    overlapping_section_pairs += 1;
                    findings_zh.push(format!(
                        "段落块“{}”与“{}”在区间 [{}, {}) 重叠",
                        ordered_sections[i].id,
                        ordered_sections[j].id,
                        overlap.start_tick,
                        overlap.end_tick
                    ));
                }
            }
        }

        let mut total_entry_count = 0usize;
        let mut dangling_section_refs = 0usize;
        let mut dangling_jump_refs = 0usize;
        let mut empty_playlists = 0usize;

        for playlist in self.playlists.values() {
            if playlist.entries.is_empty() {
                empty_playlists += 1;
                findings_zh.push(format!("播放顺序链“{}”为空", playlist.id));
            }
            let entry_ids: BTreeSet<&str> = playlist
                .entries
                .iter()
                .map(|e| e.entry_id.as_str())
                .collect();
            for entry in &playlist.entries {
                total_entry_count += 1;
                if !self.sections.contains_key(&entry.section_id) {
                    dangling_section_refs += 1;
                    findings_zh.push(format!(
                        "顺序链“{}”中的项“{}”引用了不存在的段落块“{}”",
                        playlist.id, entry.entry_id, entry.section_id
                    ));
                }
                if let Some(target) = entry.jump_target_entry_id.as_deref()
                    && !entry_ids.contains(target)
                {
                    dangling_jump_refs += 1;
                    findings_zh.push(format!(
                        "顺序链“{}”中的项“{}”跳转目标“{}”不存在",
                        playlist.id, entry.entry_id, target
                    ));
                }
            }
        }

        let penalty = (overlapping_section_pairs * 2000)
            + (dangling_section_refs * 2500)
            + (dangling_jump_refs * 1500)
            + (empty_playlists * 500);
        let compliance_score_bps = BPS_FULL.saturating_sub(penalty.min(BPS_FULL as usize) as u32);

        ArrangerAuditReport {
            section_count: self.sections.len(),
            playlist_count: self.playlists.len(),
            total_entry_count,
            overlapping_section_pairs,
            dangling_section_refs,
            dangling_jump_refs,
            empty_playlists,
            compliance_score_bps,
            checksum: self.checksum(),
            findings_zh,
        }
    }

    fn check_section_non_overlap(&self) -> Result<(), ArrangerPlaylistError> {
        let mut sorted: Vec<&SectionBlock> = self.sections.values().collect();
        sorted.sort_by_key(|s| (s.range.start_tick, s.range.end_tick));
        for pair in sorted.windows(2) {
            if let Some(overlap) = pair[0].range.overlap_with(&pair[1].range) {
                return Err(ArrangerPlaylistError::SectionOverlap {
                    left_id: pair[0].id.clone(),
                    right_id: pair[1].id.clone(),
                    overlap_start: overlap.start_tick,
                    overlap_end: overlap.end_tick,
                });
            }
        }
        Ok(())
    }

    fn mutate_entry<F>(
        &mut self,
        playlist_id: &str,
        entry_id: &str,
        action: &str,
        updater: F,
    ) -> Result<(), ArrangerPlaylistError>
    where
        F: FnOnce(&mut PlaylistEntry) -> Result<(), ArrangerPlaylistError>,
    {
        let pl = self.playlists.get(playlist_id).ok_or_else(|| {
            ArrangerPlaylistError::PlaylistNotFound {
                playlist_id: playlist_id.to_string(),
            }
        })?;
        if pl.locked {
            return Err(ArrangerPlaylistError::PlaylistLocked {
                playlist_id: playlist_id.to_string(),
            });
        }
        let pos = pl
            .entries
            .iter()
            .position(|e| e.entry_id == entry_id)
            .ok_or_else(|| ArrangerPlaylistError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;
        self.push_undo();
        if let Some(pl_mut) = self.playlists.get_mut(playlist_id) {
            updater(&mut pl_mut.entries[pos])?;
            pl_mut.revision = pl_mut.revision.saturating_add(1);
        }
        self.bump_revision(
            action,
            format!("顺序链“{playlist_id}”的顺序项“{entry_id}”已更新"),
        );
        Ok(())
    }

    fn push_undo(&mut self) {
        let snap = self.export_snapshot();
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    fn bump_revision(&mut self, action: &str, detail: String) {
        self.revision = self.revision.saturating_add(1);
        self.record_audit(action, detail);
    }

    fn record_audit(&mut self, action: &str, detail: String) {
        if self.audit_log.len() >= self.max_history {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditRecord {
            revision: self.revision,
            action: action.to_string(),
            detail,
        });
    }
}

fn validate_non_empty(
    value: &str,
    field: &str,
    disallow_whitespace: bool,
) -> Result<(), ArrangerPlaylistError> {
    if value.trim().is_empty() {
        return Err(if disallow_whitespace {
            ArrangerPlaylistError::EmptyIdentifier {
                field: field.to_string(),
            }
        } else {
            ArrangerPlaylistError::EmptyName {
                field: field.to_string(),
            }
        });
    }
    if disallow_whitespace && value.chars().any(char::is_whitespace) {
        return Err(ArrangerPlaylistError::EmptyIdentifier {
            field: format!("{field}（不允许包含空白字符）"),
        });
    }
    Ok(())
}

fn ticks_to_samples(
    ticks: u64,
    tempo_bpm_milli: u32,
    ppq: u32,
    sample_rate_hz: u32,
) -> Result<u64, ArrangerPlaylistError> {
    let numerator = (ticks as u128)
        .checked_mul(60_000u128)
        .and_then(|v| v.checked_mul(sample_rate_hz as u128))
        .ok_or_else(|| ArrangerPlaylistError::ArithmeticOverflow {
            context: "刻度换算采样数分子".to_string(),
        })?;
    let denominator = (tempo_bpm_milli as u128)
        .checked_mul(ppq as u128)
        .ok_or_else(|| ArrangerPlaylistError::ArithmeticOverflow {
            context: "刻度换算采样数分母".to_string(),
        })?;
    if denominator == 0 {
        return Err(ArrangerPlaylistError::InvalidFlattenOptions {
            reason: "速度或 PPQ 为 0，无法换算采样数".to_string(),
        });
    }
    let samples = numerator / denominator;
    u64::try_from(samples).map_err(|_| ArrangerPlaylistError::ArithmeticOverflow {
        context: "刻度换算采样数结果".to_string(),
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_u64(hash: &mut u64, val: u64) {
    fnv1a_update(hash, &val.to_le_bytes());
}

fn fnv1a_u32(hash: &mut u64, val: u32) {
    fnv1a_update(hash, &val.to_le_bytes());
}

fn fnv1a_i32(hash: &mut u64, val: i32) {
    fnv1a_update(hash, &val.to_le_bytes());
}

fn fnv1a_str(hash: &mut u64, s: &str) {
    fnv1a_u64(hash, s.len() as u64);
    fnv1a_update(hash, s.as_bytes());
}

fn compute_engine_checksum(
    sections: &BTreeMap<String, SectionBlock>,
    playlists: &BTreeMap<String, ArrangerPlaylist>,
    active_playlist_id: Option<&str>,
    revision: u64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_u64(&mut hash, revision);
    if let Some(active) = active_playlist_id {
        fnv1a_update(&mut hash, &[1]);
        fnv1a_str(&mut hash, active);
    } else {
        fnv1a_update(&mut hash, &[0]);
    }
    fnv1a_u64(&mut hash, sections.len() as u64);
    for sec in sections.values() {
        fnv1a_str(&mut hash, &sec.id);
        fnv1a_str(&mut hash, &sec.name);
        fnv1a_update(
            &mut hash,
            &[
                sec.kind.code(),
                sec.color_index,
                sec.locked as u8,
                sec.muted as u8,
                sec.bypassed as u8,
            ],
        );
        fnv1a_u64(&mut hash, sec.range.start_tick);
        fnv1a_u64(&mut hash, sec.range.end_tick);
        fnv1a_u32(&mut hash, sec.tempo_bpm_milli);
        fnv1a_u64(&mut hash, sec.tags.len() as u64);
        for tag in &sec.tags {
            fnv1a_str(&mut hash, tag);
        }
    }
    fnv1a_u64(&mut hash, playlists.len() as u64);
    for pl in playlists.values() {
        fnv1a_str(&mut hash, &pl.id);
        fnv1a_str(&mut hash, &pl.name);
        fnv1a_update(&mut hash, &[pl.locked as u8, pl.active as u8]);
        fnv1a_u64(&mut hash, pl.revision);
        fnv1a_u64(&mut hash, pl.entries.len() as u64);
        for entry in &pl.entries {
            fnv1a_str(&mut hash, &entry.entry_id);
            fnv1a_str(&mut hash, &entry.section_id);
            fnv1a_u32(&mut hash, entry.repeat_count);
            fnv1a_update(
                &mut hash,
                &[
                    entry.enabled as u8,
                    entry.boundary_mode.code(),
                    entry.transpose_semitones as u8,
                ],
            );
            fnv1a_u64(&mut hash, entry.crossfade_ticks);
            fnv1a_i32(&mut hash, entry.gain_db_milli);
            fnv1a_u32(&mut hash, entry.max_jumps);
            if let Some(ref target) = entry.jump_target_entry_id {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_str(&mut hash, target);
            } else {
                fnv1a_update(&mut hash, &[0]);
            }
        }
    }
    hash
}

fn compute_expanded_checksum(timeline: &ExpandedTimeline) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_str(&mut hash, &timeline.playlist_id);
    fnv1a_u64(&mut hash, timeline.total_ticks);
    fnv1a_u64(&mut hash, timeline.total_samples);
    fnv1a_u64(&mut hash, timeline.segments.len() as u64);
    for seg in &timeline.segments {
        fnv1a_u64(&mut hash, seg.output_index as u64);
        fnv1a_str(&mut hash, &seg.entry_id);
        fnv1a_str(&mut hash, &seg.section_id);
        fnv1a_u32(&mut hash, seg.iteration_index);
        fnv1a_u64(&mut hash, seg.expanded_range.start_tick);
        fnv1a_u64(&mut hash, seg.expanded_range.end_tick);
        fnv1a_u64(&mut hash, seg.applied_crossfade_ticks);
        fnv1a_update(
            &mut hash,
            &[
                seg.skipped as u8,
                seg.muted as u8,
                seg.effective_transpose as u8,
            ],
        );
        fnv1a_i32(&mut hash, seg.effective_gain_db_milli);
    }
    fnv1a_u64(&mut hash, timeline.crossfades.len() as u64);
    for xf in &timeline.crossfades {
        fnv1a_u64(&mut hash, xf.from_output_index as u64);
        fnv1a_u64(&mut hash, xf.to_output_index as u64);
        fnv1a_u64(&mut hash, xf.range.start_tick);
        fnv1a_u64(&mut hash, xf.range.end_tick);
    }
    hash
}

#[cfg(test)]
mod tests;
