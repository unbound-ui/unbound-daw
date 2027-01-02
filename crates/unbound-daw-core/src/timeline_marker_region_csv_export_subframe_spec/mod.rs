use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExportDelimiter {
    Csv,
    Tsv,
}

impl ExportDelimiter {
    pub fn separator(self) -> char {
        match self {
            Self::Csv => ',',
            Self::Tsv => '\t',
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Tsv => "tsv",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TimelineItemKind {
    Marker,
    Region,
}

impl TimelineItemKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Marker => "标记点",
            Self::Region => "区间",
        }
    }

    pub fn export_code(self) -> &'static str {
        match self {
            Self::Marker => "MARKER",
            Self::Region => "REGION",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TimecodeFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps48,
    Fps50,
    Fps5994Drop,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn rational_fps(self) -> (u128, u128) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SubframePrecision {
    IntegerFrames,
    QuarterSubframes,
    HundredthsSubframes,
}

impl SubframePrecision {
    pub fn subframes_per_frame(self) -> u32 {
        match self {
            Self::IntegerFrames => 1,
            Self::QuarterSubframes => 4,
            Self::HundredthsSubframes => 100,
        }
    }

    pub fn width(self) -> usize {
        match self {
            Self::IntegerFrames => 0,
            Self::QuarterSubframes => 1,
            Self::HundredthsSubframes => 2,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SubframeRoundingMode {
    Truncate,
    NearestHalfUp,
    Ceil,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ConflictResolutionStrategy {
    KeepFirst,
    KeepLatest,
    MergeNotesAndKeepFirst,
    SuffixIndex,
    Reject,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ConflictKeyMode {
    KindAndStartTick,
    KindStartAndEndTick,
    KindStartAndName,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum QuotingPolicy {
    Minimal,
    AlwaysQuote,
    QuoteTextFields,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportConfig {
    pub delimiter: ExportDelimiter,
    pub line_ending: LineEnding,
    pub frame_rate: TimecodeFrameRate,
    pub subframe_precision: SubframePrecision,
    pub rounding_mode: SubframeRoundingMode,
    pub sample_rate_hz: u32,
    pub ppq_ticks_per_beat: u32,
    pub tempo_milli_bpm: u64,
    pub start_hour_offset: u32,
    pub conflict_strategy: ConflictResolutionStrategy,
    pub conflict_key_mode: ConflictKeyMode,
    pub quoting_policy: QuotingPolicy,
    pub include_header: bool,
    pub include_utf8_bom: bool,
    pub neutralize_formula_injection: bool,
    pub sort_output: bool,
    pub max_name_chars: usize,
    pub max_note_chars: usize,
    pub max_records: usize,
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            delimiter: ExportDelimiter::Csv,
            line_ending: LineEnding::Lf,
            frame_rate: TimecodeFrameRate::Fps30,
            subframe_precision: SubframePrecision::HundredthsSubframes,
            rounding_mode: SubframeRoundingMode::NearestHalfUp,
            sample_rate_hz: 48_000,
            ppq_ticks_per_beat: 960,
            tempo_milli_bpm: 120_000,
            start_hour_offset: 0,
            conflict_strategy: ConflictResolutionStrategy::MergeNotesAndKeepFirst,
            conflict_key_mode: ConflictKeyMode::KindAndStartTick,
            quoting_policy: QuotingPolicy::Minimal,
            include_header: true,
            include_utf8_bom: false,
            neutralize_formula_injection: true,
            sort_output: true,
            max_name_chars: 128,
            max_note_chars: 512,
            max_records: 10_000,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TimelineExportError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidPpq {
        value: u32,
    },
    InvalidTempoMilliBpm {
        value: u64,
    },
    InvalidStartHourOffset {
        value: u32,
    },
    TooManyRecords {
        count: usize,
        limit: usize,
    },
    EmptyIdentifier {
        index: usize,
    },
    EmptyName {
        id: String,
    },
    InvalidRegionRange {
        id: String,
        start_tick: u64,
        end_tick: u64,
    },
    MissingRegionEndTick {
        id: String,
    },
    MarkerHasNonZeroDuration {
        id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidColorHex {
        id: String,
        color: String,
    },
    DuplicateConflictRejected {
        key: String,
        existing_id: String,
        incoming_id: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for TimelineExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{} Hz，必须大于 0", value)
            }
            Self::InvalidPpq { value } => {
                write!(f, "每拍分辨率无效：{} PPQ，必须大于 0", value)
            }
            Self::InvalidTempoMilliBpm { value } => {
                write!(
                    f,
                    "速度值无效：{} mBPM，必须介于 1000 与 999000 之间",
                    value
                )
            }
            Self::InvalidStartHourOffset { value } => {
                write!(f, "起始小时偏移无效：{}，必须小于 24", value)
            }
            Self::TooManyRecords { count, limit } => {
                write!(
                    f,
                    "导出条目数量超限：当前 {} 条，最大允许 {} 条",
                    count, limit
                )
            }
            Self::EmptyIdentifier { index } => {
                write!(f, "第 {} 条记录缺少有效标识符", index)
            }
            Self::EmptyName { id } => {
                write!(f, "记录 {} 的名称不能为空", id)
            }
            Self::InvalidRegionRange {
                id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "区间 {} 的时间范围无效：结束刻 {} 必须大于起始刻 {}",
                    id, end_tick, start_tick
                )
            }
            Self::MissingRegionEndTick { id } => {
                write!(f, "区间 {} 缺少结束刻位置", id)
            }
            Self::MarkerHasNonZeroDuration {
                id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "标记点 {} 不能具有非零时长：起始刻 {}，结束刻 {}",
                    id, start_tick, end_tick
                )
            }
            Self::InvalidColorHex { id, color } => {
                write!(f, "记录 {} 的颜色格式无效：{}，须为 #RRGGBB", id, color)
            }
            Self::DuplicateConflictRejected {
                key,
                existing_id,
                incoming_id,
            } => {
                write!(
                    f,
                    "检测到重复冲突键 {}：已有记录 {} 与新记录 {} 冲突，已按策略拒绝导出",
                    key, existing_id, incoming_id
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生算术溢出：{}", context)
            }
        }
    }
}

impl Error for TimelineExportError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineEntry {
    pub id: String,
    pub kind: TimelineItemKind,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: Option<u64>,
    pub color_hex: String,
    pub notes: String,
    pub category: String,
    pub revision: u64,
    pub locked: bool,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SubframeTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub subframes: u32,
    pub is_drop_frame: bool,
}

impl SubframeTimecode {
    pub fn format_with_precision(self, precision: SubframePrecision) -> String {
        let frame_sep = if self.is_drop_frame { ';' } else { ':' };
        match precision {
            SubframePrecision::IntegerFrames => {
                format!(
                    "{:02}:{:02}:{:02}{}{:02}",
                    self.hours, self.minutes, self.seconds, frame_sep, self.frames
                )
            }
            SubframePrecision::QuarterSubframes => {
                format!(
                    "{:02}:{:02}:{:02}{}{:02}.{:01}",
                    self.hours, self.minutes, self.seconds, frame_sep, self.frames, self.subframes
                )
            }
            SubframePrecision::HundredthsSubframes => {
                format!(
                    "{:02}:{:02}:{:02}{}{:02}.{:02}",
                    self.hours, self.minutes, self.seconds, frame_sep, self.frames, self.subframes
                )
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictRecord {
    pub key: String,
    pub kept_id: String,
    pub affected_id: String,
    pub strategy: ConflictResolutionStrategy,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExportSummary {
    pub total_input: usize,
    pub exported_markers: usize,
    pub exported_regions: usize,
    pub skipped_conflicts: usize,
    pub renamed_conflicts: usize,
    pub merged_conflicts: usize,
    pub formula_neutralized_fields: usize,
    pub truncated_fields: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportResult {
    pub content: String,
    pub rows: Vec<Vec<String>>,
    pub conflicts: Vec<ConflictRecord>,
    pub summary: ExportSummary,
}

pub fn validate_config(config: &ExportConfig) -> Result<(), TimelineExportError> {
    if config.sample_rate_hz == 0 {
        return Err(TimelineExportError::InvalidSampleRate {
            value: config.sample_rate_hz,
        });
    }
    if config.ppq_ticks_per_beat == 0 {
        return Err(TimelineExportError::InvalidPpq {
            value: config.ppq_ticks_per_beat,
        });
    }
    if config.tempo_milli_bpm < 1_000 || config.tempo_milli_bpm > 999_000 {
        return Err(TimelineExportError::InvalidTempoMilliBpm {
            value: config.tempo_milli_bpm,
        });
    }
    if config.start_hour_offset >= 24 {
        return Err(TimelineExportError::InvalidStartHourOffset {
            value: config.start_hour_offset,
        });
    }
    Ok(())
}

pub fn validate_color_hex(color: &str) -> bool {
    if color.is_empty() {
        return true;
    }
    let bytes = color.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return false;
    }
    bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_entry(entry: &TimelineEntry, index: usize) -> Result<(), TimelineExportError> {
    if entry.id.trim().is_empty() {
        return Err(TimelineExportError::EmptyIdentifier { index });
    }
    if entry.name.trim().is_empty() {
        return Err(TimelineExportError::EmptyName {
            id: entry.id.clone(),
        });
    }
    match entry.kind {
        TimelineItemKind::Marker => {
            if let Some(end_tick) = entry.end_tick {
                if end_tick != entry.start_tick {
                    return Err(TimelineExportError::MarkerHasNonZeroDuration {
                        id: entry.id.clone(),
                        start_tick: entry.start_tick,
                        end_tick,
                    });
                }
            }
        }
        TimelineItemKind::Region => match entry.end_tick {
            None => {
                return Err(TimelineExportError::MissingRegionEndTick {
                    id: entry.id.clone(),
                });
            }
            Some(end_tick) => {
                if end_tick <= entry.start_tick {
                    return Err(TimelineExportError::InvalidRegionRange {
                        id: entry.id.clone(),
                        start_tick: entry.start_tick,
                        end_tick,
                    });
                }
            }
        },
    }
    if !validate_color_hex(&entry.color_hex) {
        return Err(TimelineExportError::InvalidColorHex {
            id: entry.id.clone(),
            color: entry.color_hex.clone(),
        });
    }
    Ok(())
}

fn div_round_u128(
    numerator: u128,
    denominator: u128,
    rounding: SubframeRoundingMode,
) -> Result<u128, TimelineExportError> {
    if denominator == 0 {
        return Err(TimelineExportError::ArithmeticOverflow {
            context: "除数为零",
        });
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 {
        return Ok(quotient);
    }
    match rounding {
        SubframeRoundingMode::Truncate => Ok(quotient),
        SubframeRoundingMode::Ceil => {
            quotient
                .checked_add(1)
                .ok_or(TimelineExportError::ArithmeticOverflow {
                    context: "向上取整溢出",
                })
        }
        SubframeRoundingMode::NearestHalfUp => {
            let doubled =
                remainder
                    .checked_mul(2)
                    .ok_or(TimelineExportError::ArithmeticOverflow {
                        context: "四舍五入余数翻倍溢出",
                    })?;
            if doubled >= denominator {
                quotient
                    .checked_add(1)
                    .ok_or(TimelineExportError::ArithmeticOverflow {
                        context: "四舍五入进位溢出",
                    })
            } else {
                Ok(quotient)
            }
        }
    }
}

pub fn ticks_to_samples(
    ticks: u64,
    ppq_ticks_per_beat: u32,
    tempo_milli_bpm: u64,
    sample_rate_hz: u32,
    rounding: SubframeRoundingMode,
) -> Result<u64, TimelineExportError> {
    if ppq_ticks_per_beat == 0 {
        return Err(TimelineExportError::InvalidPpq {
            value: ppq_ticks_per_beat,
        });
    }
    if tempo_milli_bpm < 1_000 || tempo_milli_bpm > 999_000 {
        return Err(TimelineExportError::InvalidTempoMilliBpm {
            value: tempo_milli_bpm,
        });
    }
    if sample_rate_hz == 0 {
        return Err(TimelineExportError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    let numerator = (ticks as u128)
        .checked_mul(60_000u128)
        .and_then(|v| v.checked_mul(sample_rate_hz as u128))
        .ok_or(TimelineExportError::ArithmeticOverflow {
            context: "刻转采样分子溢出",
        })?;
    let denominator = (ppq_ticks_per_beat as u128)
        .checked_mul(tempo_milli_bpm as u128)
        .ok_or(TimelineExportError::ArithmeticOverflow {
            context: "刻转采样分母溢出",
        })?;
    let rounded = div_round_u128(numerator, denominator, rounding)?;
    u64::try_from(rounded).map_err(|_| TimelineExportError::ArithmeticOverflow {
        context: "采样位置超出 u64 范围",
    })
}

pub fn samples_to_subframe_timecode(
    samples: u64,
    config: &ExportConfig,
) -> Result<SubframeTimecode, TimelineExportError> {
    validate_config(config)?;
    let (fps_num, fps_den) = config.frame_rate.rational_fps();
    let subframes_per_frame = config.subframe_precision.subframes_per_frame() as u128;
    let numerator = (samples as u128)
        .checked_mul(fps_num)
        .and_then(|v| v.checked_mul(subframes_per_frame))
        .ok_or(TimelineExportError::ArithmeticOverflow {
            context: "采样转子帧分子溢出",
        })?;
    let denominator = (config.sample_rate_hz as u128).checked_mul(fps_den).ok_or(
        TimelineExportError::ArithmeticOverflow {
            context: "采样转子帧分母溢出",
        },
    )?;
    let total_subframes = div_round_u128(numerator, denominator, config.rounding_mode)?;
    let total_frames_raw = total_subframes / subframes_per_frame;
    let subframes = (total_subframes % subframes_per_frame) as u32;

    let nominal = config.frame_rate.nominal_fps() as u128;
    let drop_per_min = config.frame_rate.drop_frames_per_minute() as u128;

    let adjusted_frames = if config.frame_rate.is_drop_frame() {
        let frames_per_min = nominal * 60 - drop_per_min;
        let frames_per_10_min = frames_per_min * 10 + drop_per_min;
        let ten_min_blocks = total_frames_raw / frames_per_10_min;
        let rem_after_10 = total_frames_raw % frames_per_10_min;
        let extra_drops = if rem_after_10 < drop_per_min {
            0
        } else {
            ((rem_after_10 - drop_per_min) / frames_per_min) * drop_per_min
        };
        total_frames_raw
            .checked_add(ten_min_blocks * 9 * drop_per_min)
            .and_then(|v| v.checked_add(extra_drops))
            .ok_or(TimelineExportError::ArithmeticOverflow {
                context: "丢帧时码补偿溢出",
            })?
    } else {
        total_frames_raw
    };

    let frames_per_sec = nominal;
    let frames_per_min = frames_per_sec * 60;
    let frames_per_hour = frames_per_min * 60;

    let base_hours = adjusted_frames / frames_per_hour;
    let hours_u128 = base_hours
        .checked_add(config.start_hour_offset as u128)
        .ok_or(TimelineExportError::ArithmeticOverflow {
            context: "小时偏移溢出",
        })?;
    let rem_h = adjusted_frames % frames_per_hour;
    let minutes = (rem_h / frames_per_min) as u32;
    let rem_m = rem_h % frames_per_min;
    let seconds = (rem_m / frames_per_sec) as u32;
    let frames = (rem_m % frames_per_sec) as u32;
    let hours = u32::try_from(hours_u128).map_err(|_| TimelineExportError::ArithmeticOverflow {
        context: "小时数超出 u32 范围",
    })?;

    Ok(SubframeTimecode {
        hours,
        minutes,
        seconds,
        frames,
        subframes,
        is_drop_frame: config.frame_rate.is_drop_frame(),
    })
}

pub fn build_conflict_key(entry: &TimelineEntry, mode: ConflictKeyMode) -> String {
    match mode {
        ConflictKeyMode::KindAndStartTick => {
            format!("{}:{}", entry.kind.export_code(), entry.start_tick)
        }
        ConflictKeyMode::KindStartAndEndTick => {
            let end_val = entry.end_tick.unwrap_or(entry.start_tick);
            format!(
                "{}:{}:{}",
                entry.kind.export_code(),
                entry.start_tick,
                end_val
            )
        }
        ConflictKeyMode::KindStartAndName => {
            format!(
                "{}:{}:{}",
                entry.kind.export_code(),
                entry.start_tick,
                entry.name.trim().to_ascii_lowercase()
            )
        }
    }
}

fn merge_notes(existing: &str, incoming: &str) -> String {
    let left = existing.trim();
    let right = incoming.trim();
    if left.is_empty() {
        return right.to_string();
    }
    if right.is_empty() || left == right {
        return left.to_string();
    }
    if left.split(" | ").any(|part| part == right) {
        return left.to_string();
    }
    format!("{} | {}", left, right)
}

fn next_unique_name(base: &str, used_names: &mut BTreeSet<String>) -> String {
    let trimmed = base.trim();
    let mut index: usize = 2;
    loop {
        let candidate = format!("{} ({})", trimmed, index);
        if used_names.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

pub fn deduplicate_entries(
    entries: &[TimelineEntry],
    config: &ExportConfig,
) -> Result<(Vec<TimelineEntry>, Vec<ConflictRecord>, ExportSummary), TimelineExportError> {
    validate_config(config)?;
    if config.max_records > 0 && entries.len() > config.max_records {
        return Err(TimelineExportError::TooManyRecords {
            count: entries.len(),
            limit: config.max_records,
        });
    }

    let mut summary = ExportSummary {
        total_input: entries.len(),
        ..ExportSummary::default()
    };
    let mut result: Vec<TimelineEntry> = Vec::with_capacity(entries.len());
    let mut key_to_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut used_names: BTreeSet<String> = BTreeSet::new();
    let mut conflicts: Vec<ConflictRecord> = Vec::new();

    for (idx, raw_entry) in entries.iter().enumerate() {
        validate_entry(raw_entry, idx)?;
        let key = build_conflict_key(raw_entry, config.conflict_key_mode);
        if let Some(&existing_pos) = key_to_index.get(&key) {
            let existing_id = result[existing_pos].id.clone();
            match config.conflict_strategy {
                ConflictResolutionStrategy::KeepFirst => {
                    summary.skipped_conflicts += 1;
                    conflicts.push(ConflictRecord {
                        key,
                        kept_id: existing_id,
                        affected_id: raw_entry.id.clone(),
                        strategy: config.conflict_strategy,
                        detail: "保留先出现记录，跳过后续冲突记录".to_string(),
                    });
                }
                ConflictResolutionStrategy::KeepLatest => {
                    let should_replace = raw_entry.revision >= result[existing_pos].revision;
                    if should_replace {
                        let replaced_id = existing_id;
                        used_names.insert(raw_entry.name.trim().to_string());
                        result[existing_pos] = raw_entry.clone();
                        conflicts.push(ConflictRecord {
                            key,
                            kept_id: raw_entry.id.clone(),
                            affected_id: replaced_id,
                            strategy: config.conflict_strategy,
                            detail: "按较新修订版本替换原有冲突记录".to_string(),
                        });
                    } else {
                        conflicts.push(ConflictRecord {
                            key,
                            kept_id: existing_id,
                            affected_id: raw_entry.id.clone(),
                            strategy: config.conflict_strategy,
                            detail: "已有记录修订版本更高，保留已有记录".to_string(),
                        });
                    }
                    summary.skipped_conflicts += 1;
                }
                ConflictResolutionStrategy::MergeNotesAndKeepFirst => {
                    let merged = merge_notes(&result[existing_pos].notes, &raw_entry.notes);
                    result[existing_pos].notes = merged;
                    if raw_entry.revision > result[existing_pos].revision {
                        result[existing_pos].revision = raw_entry.revision;
                    }
                    if result[existing_pos].color_hex.is_empty() && !raw_entry.color_hex.is_empty()
                    {
                        result[existing_pos].color_hex = raw_entry.color_hex.clone();
                    }
                    if result[existing_pos].category.is_empty() && !raw_entry.category.is_empty() {
                        result[existing_pos].category = raw_entry.category.clone();
                    }
                    summary.merged_conflicts += 1;
                    conflicts.push(ConflictRecord {
                        key,
                        kept_id: existing_id,
                        affected_id: raw_entry.id.clone(),
                        strategy: config.conflict_strategy,
                        detail: "保留首条记录并合并备注与缺失元数据".to_string(),
                    });
                }
                ConflictResolutionStrategy::SuffixIndex => {
                    let mut renamed = raw_entry.clone();
                    let new_name = next_unique_name(&raw_entry.name, &mut used_names);
                    renamed.name = new_name.clone();
                    result.push(renamed);
                    summary.renamed_conflicts += 1;
                    conflicts.push(ConflictRecord {
                        key,
                        kept_id: existing_id,
                        affected_id: raw_entry.id.clone(),
                        strategy: config.conflict_strategy,
                        detail: format!("冲突记录已自动重命名为 {}", new_name),
                    });
                }
                ConflictResolutionStrategy::Reject => {
                    return Err(TimelineExportError::DuplicateConflictRejected {
                        key,
                        existing_id,
                        incoming_id: raw_entry.id.clone(),
                    });
                }
            }
        } else {
            let pos = result.len();
            used_names.insert(raw_entry.name.trim().to_string());
            result.push(raw_entry.clone());
            key_to_index.insert(key, pos);
        }
    }

    if config.sort_output {
        result.sort_by(|a, b| {
            a.start_tick
                .cmp(&b.start_tick)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| {
                    a.end_tick
                        .unwrap_or(a.start_tick)
                        .cmp(&b.end_tick.unwrap_or(b.start_tick))
                })
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    for item in &result {
        match item.kind {
            TimelineItemKind::Marker => summary.exported_markers += 1,
            TimelineItemKind::Region => summary.exported_regions += 1,
        }
    }

    Ok((result, conflicts, summary))
}

pub fn sanitize_and_truncate_field(
    raw: &str,
    max_chars: usize,
    delimiter: ExportDelimiter,
    neutralize_formula: bool,
) -> (String, bool, bool) {
    let mut normalized = match delimiter {
        ExportDelimiter::Csv => raw.to_string(),
        ExportDelimiter::Tsv => raw.replace(['\t', '\r', '\n'], " "),
    };
    let mut truncated = false;
    if max_chars > 0 && normalized.chars().count() > max_chars {
        normalized = normalized.chars().take(max_chars).collect();
        truncated = true;
    }
    let mut neutralized = false;
    if neutralize_formula {
        let starts_dangerous = normalized
            .chars()
            .next()
            .map(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'))
            .unwrap_or(false);
        if starts_dangerous {
            normalized.insert(0, '\'');
            neutralized = true;
        }
    }
    (normalized, neutralized, truncated)
}

pub fn format_delimited_field(
    field: &str,
    delimiter: ExportDelimiter,
    policy: QuotingPolicy,
    is_text: bool,
) -> String {
    let sep = delimiter.separator();
    let needs_quote = match policy {
        QuotingPolicy::AlwaysQuote => true,
        QuotingPolicy::QuoteTextFields => {
            is_text
                || field.contains(sep)
                || field.contains('"')
                || field.contains('\n')
                || field.contains('\r')
        }
        QuotingPolicy::Minimal => {
            field.contains(sep)
                || field.contains('"')
                || field.contains('\n')
                || field.contains('\r')
        }
    };
    if !needs_quote {
        return field.to_string();
    }
    let escaped = field.replace('"', "\"\"");
    format!("\"{}\"", escaped)
}

pub fn export_header_fields() -> Vec<String> {
    vec![
        "类型".to_string(),
        "标识符".to_string(),
        "名称".to_string(),
        "起始刻".to_string(),
        "结束刻".to_string(),
        "时长刻".to_string(),
        "起始采样".to_string(),
        "结束采样".to_string(),
        "起始时码".to_string(),
        "结束时码".to_string(),
        "分类".to_string(),
        "颜色".to_string(),
        "备注".to_string(),
        "锁定".to_string(),
    ]
}

pub fn export_timeline_csv_tsv(
    entries: &[TimelineEntry],
    config: &ExportConfig,
) -> Result<ExportResult, TimelineExportError> {
    let (deduped, conflicts, mut summary) = deduplicate_entries(entries, config)?;
    let mut rows: Vec<Vec<String>> =
        Vec::with_capacity(deduped.len() + usize::from(config.include_header));
    let mut lines: Vec<String> =
        Vec::with_capacity(deduped.len() + usize::from(config.include_header));
    let sep_str = config.delimiter.separator().to_string();

    if config.include_header {
        let header = export_header_fields();
        let line = header
            .iter()
            .map(|h| format_delimited_field(h, config.delimiter, config.quoting_policy, true))
            .collect::<Vec<_>>()
            .join(&sep_str);
        rows.push(header);
        lines.push(line);
    }

    for entry in &deduped {
        let end_tick = entry.end_tick.unwrap_or(entry.start_tick);
        let duration_tick = end_tick.saturating_sub(entry.start_tick);
        let start_sample = ticks_to_samples(
            entry.start_tick,
            config.ppq_ticks_per_beat,
            config.tempo_milli_bpm,
            config.sample_rate_hz,
            config.rounding_mode,
        )?;
        let end_sample = ticks_to_samples(
            end_tick,
            config.ppq_ticks_per_beat,
            config.tempo_milli_bpm,
            config.sample_rate_hz,
            config.rounding_mode,
        )?;
        let start_tc = samples_to_subframe_timecode(start_sample, config)?
            .format_with_precision(config.subframe_precision);
        let end_tc = samples_to_subframe_timecode(end_sample, config)?
            .format_with_precision(config.subframe_precision);

        let (clean_id, id_neut, id_trunc) = sanitize_and_truncate_field(
            &entry.id,
            0,
            config.delimiter,
            config.neutralize_formula_injection,
        );
        let (clean_name, name_neut, name_trunc) = sanitize_and_truncate_field(
            &entry.name,
            config.max_name_chars,
            config.delimiter,
            config.neutralize_formula_injection,
        );
        let (clean_category, cat_neut, cat_trunc) = sanitize_and_truncate_field(
            &entry.category,
            config.max_name_chars,
            config.delimiter,
            config.neutralize_formula_injection,
        );
        let (clean_notes, note_neut, note_trunc) = sanitize_and_truncate_field(
            &entry.notes,
            config.max_note_chars,
            config.delimiter,
            config.neutralize_formula_injection,
        );

        for flag in [id_neut, name_neut, cat_neut, note_neut] {
            if flag {
                summary.formula_neutralized_fields += 1;
            }
        }
        for flag in [id_trunc, name_trunc, cat_trunc, note_trunc] {
            if flag {
                summary.truncated_fields += 1;
            }
        }

        let locked_str = if entry.locked { "是" } else { "否" }.to_string();
        let row_values: Vec<(String, bool)> = vec![
            (entry.kind.label_zh().to_string(), true),
            (clean_id, true),
            (clean_name, true),
            (entry.start_tick.to_string(), false),
            (end_tick.to_string(), false),
            (duration_tick.to_string(), false),
            (start_sample.to_string(), false),
            (end_sample.to_string(), false),
            (start_tc, true),
            (end_tc, true),
            (clean_category, true),
            (entry.color_hex.clone(), true),
            (clean_notes, true),
            (locked_str, true),
        ];

        let line = row_values
            .iter()
            .map(|(val, is_text)| {
                format_delimited_field(val, config.delimiter, config.quoting_policy, *is_text)
            })
            .collect::<Vec<_>>()
            .join(&sep_str);
        rows.push(row_values.into_iter().map(|(val, _)| val).collect());
        lines.push(line);
    }

    let mut content = String::new();
    if config.include_utf8_bom {
        content.push('\u{feff}');
    }
    if !lines.is_empty() {
        content.push_str(&lines.join(config.line_ending.as_str()));
        content.push_str(config.line_ending.as_str());
    }

    Ok(ExportResult {
        content,
        rows,
        conflicts,
        summary,
    })
}

#[cfg(test)]
mod tests;
