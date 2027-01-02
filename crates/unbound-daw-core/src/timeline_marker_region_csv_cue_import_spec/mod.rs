use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CUE_FRAMES_PER_SECOND: u64 = 75;
const MS_PER_SECOND: u64 = 1000;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const MS_PER_MINUTE: u64 = SECONDS_PER_MINUTE * MS_PER_SECOND;
const MS_PER_HOUR: u64 = MINUTES_PER_HOUR * MS_PER_MINUTE;
const DEFAULT_MAX_ROWS: usize = 50_000;
const DEFAULT_MAX_TRACKS: usize = 99;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportExportError {
    InvalidTimecode(String),
    TimecodeOverflow,
    InvalidSampleRate(u32),
    InvalidFrameRate(u32),
    EmptyName,
    InvalidRegionRange {
        start_ms: u64,
        end_ms: u64,
    },
    InvalidCsvHeader(String),
    InvalidCsvRow {
        line: usize,
        reason: String,
    },
    InvalidCueLine {
        line: usize,
        reason: String,
    },
    InvalidCueIndex {
        line: usize,
        index: String,
    },
    UnsupportedCueCommand {
        line: usize,
        command: String,
    },
    DuplicateEntryRejected {
        name: String,
        position_ms: u64,
    },
    InvalidColorHex(String),
    LimitExceeded {
        kind: &'static str,
        max: usize,
        actual: usize,
    },
}

impl fmt::Display for ImportExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecode(raw) => write!(f, "无效时间码格式：{raw}"),
            Self::TimecodeOverflow => write!(f, "时间码数值超出可表示范围"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率必须大于零，当前为 {rate}"),
            Self::InvalidFrameRate(fps) => write!(f, "帧率必须大于零，当前为 {fps}"),
            Self::EmptyName => write!(f, "标记点或区间名称不能为空"),
            Self::InvalidRegionRange { start_ms, end_ms } => {
                write!(
                    f,
                    "区间结束时间（{end_ms} 毫秒）必须大于起始时间（{start_ms} 毫秒）"
                )
            }
            Self::InvalidCsvHeader(header) => write!(f, "CSV 表头无效：{header}"),
            Self::InvalidCsvRow { line, reason } => {
                write!(f, "CSV 第 {line} 行解析失败：{reason}")
            }
            Self::InvalidCueLine { line, reason } => {
                write!(f, "CUE 第 {line} 行解析失败：{reason}")
            }
            Self::InvalidCueIndex { line, index } => {
                write!(f, "CUE 第 {line} 行索引格式无效：{index}")
            }
            Self::UnsupportedCueCommand { line, command } => {
                write!(f, "CUE 第 {line} 行指令不受支持：{command}")
            }
            Self::DuplicateEntryRejected { name, position_ms } => {
                write!(
                    f,
                    "检测到重复条目「{name}」（位置 {position_ms} 毫秒），当前策略拒绝导入"
                )
            }
            Self::InvalidColorHex(hex) => write!(f, "无效的颜色十六进制编码：{hex}"),
            Self::LimitExceeded { kind, max, actual } => {
                write!(f, "{kind}数量超出上限：最多允许 {max}，实际为 {actual}")
            }
        }
    }
}

impl Error for ImportExportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFormat {
    Milliseconds,
    CueFrames,
    Smpte { fps: u32, drop_frame: bool },
    Samples { sample_rate: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub sub_unit: u32,
}

impl Timecode {
    pub fn from_ms(ms: u64, format: TimecodeFormat) -> Result<Self, ImportExportError> {
        match format {
            TimecodeFormat::Milliseconds => {
                let hours = u32::try_from(ms / MS_PER_HOUR)
                    .map_err(|_| ImportExportError::TimecodeOverflow)?;
                let rem_after_hours = ms % MS_PER_HOUR;
                let minutes = (rem_after_hours / MS_PER_MINUTE) as u8;
                let rem_after_minutes = rem_after_hours % MS_PER_MINUTE;
                let seconds = (rem_after_minutes / MS_PER_SECOND) as u8;
                let sub_unit = (rem_after_minutes % MS_PER_SECOND) as u32;
                Ok(Self {
                    hours,
                    minutes,
                    seconds,
                    sub_unit,
                })
            }
            TimecodeFormat::CueFrames => {
                let total_frames = ms_to_frames_rounded(ms, CUE_FRAMES_PER_SECOND)?;
                let frames_per_minute = CUE_FRAMES_PER_SECOND * SECONDS_PER_MINUTE;
                let total_minutes = total_frames / frames_per_minute;
                let rem_frames = total_frames % frames_per_minute;
                let seconds = (rem_frames / CUE_FRAMES_PER_SECOND) as u8;
                let frames = (rem_frames % CUE_FRAMES_PER_SECOND) as u32;
                let hours = u32::try_from(total_minutes / MINUTES_PER_HOUR)
                    .map_err(|_| ImportExportError::TimecodeOverflow)?;
                let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
                Ok(Self {
                    hours,
                    minutes,
                    seconds,
                    sub_unit: frames,
                })
            }
            TimecodeFormat::Smpte { fps, .. } => {
                if fps == 0 {
                    return Err(ImportExportError::InvalidFrameRate(fps));
                }
                let fps_u64 = u64::from(fps);
                let total_frames = ms_to_frames_rounded(ms, fps_u64)?;
                let total_seconds = total_frames / fps_u64;
                let frames = (total_frames % fps_u64) as u32;
                let total_minutes = total_seconds / SECONDS_PER_MINUTE;
                let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
                let hours = u32::try_from(total_minutes / MINUTES_PER_HOUR)
                    .map_err(|_| ImportExportError::TimecodeOverflow)?;
                let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
                Ok(Self {
                    hours,
                    minutes,
                    seconds,
                    sub_unit: frames,
                })
            }
            TimecodeFormat::Samples { sample_rate } => {
                if sample_rate == 0 {
                    return Err(ImportExportError::InvalidSampleRate(sample_rate));
                }
                let sr = u64::from(sample_rate);
                let samples = ms_to_frames_rounded(ms, sr)?;
                let sub_unit =
                    u32::try_from(samples % sr).map_err(|_| ImportExportError::TimecodeOverflow)?;
                let total_seconds = samples / sr;
                let total_minutes = total_seconds / SECONDS_PER_MINUTE;
                let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
                let hours = u32::try_from(total_minutes / MINUTES_PER_HOUR)
                    .map_err(|_| ImportExportError::TimecodeOverflow)?;
                let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
                Ok(Self {
                    hours,
                    minutes,
                    seconds,
                    sub_unit,
                })
            }
        }
    }

    pub fn format_ms(ms: u64, format: TimecodeFormat) -> Result<String, ImportExportError> {
        match format {
            TimecodeFormat::Milliseconds => {
                let tc = Self::from_ms(ms, format)?;
                Ok(format!(
                    "{:02}:{:02}:{:02}.{:03}",
                    tc.hours, tc.minutes, tc.seconds, tc.sub_unit
                ))
            }
            TimecodeFormat::CueFrames => {
                let total_frames = ms_to_frames_rounded(ms, CUE_FRAMES_PER_SECOND)?;
                let frames_per_minute = CUE_FRAMES_PER_SECOND * SECONDS_PER_MINUTE;
                let minutes = total_frames / frames_per_minute;
                let rem_frames = total_frames % frames_per_minute;
                let seconds = rem_frames / CUE_FRAMES_PER_SECOND;
                let frames = rem_frames % CUE_FRAMES_PER_SECOND;
                Ok(format!("{minutes:02}:{seconds:02}:{frames:02}"))
            }
            TimecodeFormat::Smpte { fps, drop_frame } => {
                let tc = Self::from_ms(ms, format)?;
                let sep = if drop_frame { ';' } else { ':' };
                let width = if fps >= 100 { 3 } else { 2 };
                Ok(format!(
                    "{:02}:{:02}:{:02}{sep}{:0width$}",
                    tc.hours, tc.minutes, tc.seconds, tc.sub_unit
                ))
            }
            TimecodeFormat::Samples { sample_rate } => {
                if sample_rate == 0 {
                    return Err(ImportExportError::InvalidSampleRate(sample_rate));
                }
                let samples = ms_to_frames_rounded(ms, u64::from(sample_rate))?;
                Ok(samples.to_string())
            }
        }
    }

    pub fn parse_to_ms(raw: &str, format: TimecodeFormat) -> Result<u64, ImportExportError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ImportExportError::InvalidTimecode(raw.to_string()));
        }
        match format {
            TimecodeFormat::Milliseconds => parse_milliseconds_str(trimmed),
            TimecodeFormat::CueFrames => parse_cue_frames_str(trimmed),
            TimecodeFormat::Smpte { fps, .. } => {
                if fps == 0 {
                    return Err(ImportExportError::InvalidFrameRate(fps));
                }
                parse_smpte_str(trimmed, fps)
            }
            TimecodeFormat::Samples { sample_rate } => {
                if sample_rate == 0 {
                    return Err(ImportExportError::InvalidSampleRate(sample_rate));
                }
                let samples = trimmed
                    .parse::<u64>()
                    .map_err(|_| ImportExportError::InvalidTimecode(raw.to_string()))?;
                frames_to_ms_rounded(samples, u64::from(sample_rate))
            }
        }
    }
}

fn ms_to_frames_rounded(ms: u64, rate_per_sec: u64) -> Result<u64, ImportExportError> {
    let numerator = u128::from(ms)
        .checked_mul(u128::from(rate_per_sec))
        .ok_or(ImportExportError::TimecodeOverflow)?;
    let half = u128::from(MS_PER_SECOND) / 2;
    let rounded = numerator
        .checked_add(half)
        .ok_or(ImportExportError::TimecodeOverflow)?
        / u128::from(MS_PER_SECOND);
    u64::try_from(rounded).map_err(|_| ImportExportError::TimecodeOverflow)
}

fn frames_to_ms_rounded(frames: u64, rate_per_sec: u64) -> Result<u64, ImportExportError> {
    if rate_per_sec == 0 {
        return Err(ImportExportError::InvalidFrameRate(0));
    }
    let numerator = u128::from(frames)
        .checked_mul(u128::from(MS_PER_SECOND))
        .ok_or(ImportExportError::TimecodeOverflow)?;
    let half = u128::from(rate_per_sec) / 2;
    let rounded = numerator
        .checked_add(half)
        .ok_or(ImportExportError::TimecodeOverflow)?
        / u128::from(rate_per_sec);
    u64::try_from(rounded).map_err(|_| ImportExportError::TimecodeOverflow)
}

fn parse_milliseconds_str(raw: &str) -> Result<u64, ImportExportError> {
    let (main_part, frac_ms) = match raw.split_once('.') {
        Some((left, right)) => {
            if right.is_empty() || !right.bytes().all(|b| b.is_ascii_digit()) {
                return Err(ImportExportError::InvalidTimecode(raw.to_string()));
            }
            let ms = match right.len() {
                1 => {
                    right
                        .parse::<u64>()
                        .map_err(|_| ImportExportError::InvalidTimecode(raw.to_string()))?
                        * 100
                }
                2 => {
                    right
                        .parse::<u64>()
                        .map_err(|_| ImportExportError::InvalidTimecode(raw.to_string()))?
                        * 10
                }
                3 => right
                    .parse::<u64>()
                    .map_err(|_| ImportExportError::InvalidTimecode(raw.to_string()))?,
                _ => right[..3]
                    .parse::<u64>()
                    .map_err(|_| ImportExportError::InvalidTimecode(raw.to_string()))?,
            };
            (left, ms)
        }
        None => (raw, 0),
    };
    let parts: Vec<&str> = main_part.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [s] => (0u64, 0u64, parse_u64_strict(s, raw)?),
        [m, s] => (0u64, parse_u64_strict(m, raw)?, parse_u64_strict(s, raw)?),
        [h, m, s] => (
            parse_u64_strict(h, raw)?,
            parse_u64_strict(m, raw)?,
            parse_u64_strict(s, raw)?,
        ),
        _ => return Err(ImportExportError::InvalidTimecode(raw.to_string())),
    };
    if parts.len() >= 2 && seconds >= SECONDS_PER_MINUTE {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    }
    if parts.len() == 3 && minutes >= MINUTES_PER_HOUR {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    }
    hours
        .checked_mul(MS_PER_HOUR)
        .and_then(|v| {
            minutes
                .checked_mul(MS_PER_MINUTE)
                .and_then(|m| v.checked_add(m))
        })
        .and_then(|v| {
            seconds
                .checked_mul(MS_PER_SECOND)
                .and_then(|s| v.checked_add(s))
        })
        .and_then(|v| v.checked_add(frac_ms))
        .ok_or(ImportExportError::TimecodeOverflow)
}

fn parse_cue_frames_str(raw: &str) -> Result<u64, ImportExportError> {
    let parts: Vec<&str> = raw.split(':').collect();
    let [m, s, f] = parts.as_slice() else {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    };
    let minutes = parse_u64_strict(m, raw)?;
    let seconds = parse_u64_strict(s, raw)?;
    let frames = parse_u64_strict(f, raw)?;
    if seconds >= SECONDS_PER_MINUTE || frames >= CUE_FRAMES_PER_SECOND {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    }
    let total_frames = minutes
        .checked_mul(SECONDS_PER_MINUTE)
        .and_then(|v| v.checked_add(seconds))
        .and_then(|v| v.checked_mul(CUE_FRAMES_PER_SECOND))
        .and_then(|v| v.checked_add(frames))
        .ok_or(ImportExportError::TimecodeOverflow)?;
    frames_to_ms_rounded(total_frames, CUE_FRAMES_PER_SECOND)
}

fn parse_smpte_str(raw: &str, fps: u32) -> Result<u64, ImportExportError> {
    let normalized = raw.replace(';', ":");
    let parts: Vec<&str> = normalized.split(':').collect();
    let [h, m, s, f] = parts.as_slice() else {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    };
    let hours = parse_u64_strict(h, raw)?;
    let minutes = parse_u64_strict(m, raw)?;
    let seconds = parse_u64_strict(s, raw)?;
    let frames = parse_u64_strict(f, raw)?;
    let fps_u64 = u64::from(fps);
    if minutes >= MINUTES_PER_HOUR || seconds >= SECONDS_PER_MINUTE || frames >= fps_u64 {
        return Err(ImportExportError::InvalidTimecode(raw.to_string()));
    }
    let total_seconds = hours
        .checked_mul(MINUTES_PER_HOUR)
        .and_then(|v| v.checked_add(minutes))
        .and_then(|v| v.checked_mul(SECONDS_PER_MINUTE))
        .and_then(|v| v.checked_add(seconds))
        .ok_or(ImportExportError::TimecodeOverflow)?;
    let total_frames = total_seconds
        .checked_mul(fps_u64)
        .and_then(|v| v.checked_add(frames))
        .ok_or(ImportExportError::TimecodeOverflow)?;
    frames_to_ms_rounded(total_frames, fps_u64)
}

fn parse_u64_strict(part: &str, full: &str) -> Result<u64, ImportExportError> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ImportExportError::InvalidTimecode(full.to_string()));
    }
    part.parse::<u64>()
        .map_err(|_| ImportExportError::InvalidTimecode(full.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    Marker,
    Region,
}

impl EntryKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Marker => "marker",
            Self::Region => "region",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "marker" | "m" | "cue" | "point" | "标记" | "标记点" => Some(Self::Marker),
            "region" | "r" | "range" | "section" | "区间" => Some(Self::Region),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    pub id: u64,
    pub kind: EntryKind,
    pub name: String,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub color_hex: Option<String>,
    pub notes: String,
    pub tags: BTreeSet<String>,
    pub performer: Option<String>,
}

impl TimelineEntry {
    pub fn marker(id: u64, name: &str, start_ms: u64) -> Result<Self, ImportExportError> {
        let entry = Self {
            id,
            kind: EntryKind::Marker,
            name: name.trim().to_string(),
            start_ms,
            end_ms: None,
            color_hex: None,
            notes: String::new(),
            tags: BTreeSet::new(),
            performer: None,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn region(
        id: u64,
        name: &str,
        start_ms: u64,
        end_ms: u64,
    ) -> Result<Self, ImportExportError> {
        let entry = Self {
            id,
            kind: EntryKind::Region,
            name: name.trim().to_string(),
            start_ms,
            end_ms: Some(end_ms),
            color_hex: None,
            notes: String::new(),
            tags: BTreeSet::new(),
            performer: None,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), ImportExportError> {
        if self.name.trim().is_empty() {
            return Err(ImportExportError::EmptyName);
        }
        if let Some(end_ms) = self.end_ms {
            if self.kind == EntryKind::Region && end_ms <= self.start_ms {
                return Err(ImportExportError::InvalidRegionRange {
                    start_ms: self.start_ms,
                    end_ms,
                });
            }
        } else if self.kind == EntryKind::Region {
            return Err(ImportExportError::InvalidRegionRange {
                start_ms: self.start_ms,
                end_ms: self.start_ms,
            });
        }
        if let Some(color) = &self.color_hex {
            normalize_color_hex(color)?;
        }
        Ok(())
    }

    pub fn duration_ms(&self) -> u64 {
        match self.end_ms {
            Some(end_ms) if end_ms > self.start_ms => end_ms - self.start_ms,
            _ => 0,
        }
    }

    pub fn is_region(&self) -> bool {
        self.kind == EntryKind::Region
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let a_end = match self.end_ms {
            Some(end) => end,
            None => self.start_ms,
        };
        let b_end = match other.end_ms {
            Some(end) => end,
            None => other.start_ms,
        };
        match (self.kind, other.kind) {
            (EntryKind::Marker, EntryKind::Marker) => self.start_ms == other.start_ms,
            (EntryKind::Region, EntryKind::Region) => {
                self.start_ms < b_end && other.start_ms < a_end
            }
            (EntryKind::Marker, EntryKind::Region) => {
                self.start_ms >= other.start_ms && self.start_ms < b_end
            }
            (EntryKind::Region, EntryKind::Marker) => {
                other.start_ms >= self.start_ms && other.start_ms < a_end
            }
        }
    }
}

pub fn normalize_color_hex(raw: &str) -> Result<String, ImportExportError> {
    let trimmed = raw.trim();
    let stripped = match trimmed.strip_prefix('#') {
        Some(rest) => rest,
        None => trimmed,
    };
    if stripped.len() != 6 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ImportExportError::InvalidColorHex(raw.to_string()));
    }
    Ok(format!("#{}", stripped.to_ascii_uppercase()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeduplicatePolicy {
    KeepFirst,
    KeepLast,
    RenameWithSuffix,
    MergeByTime,
    RejectDuplicates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeduplicateScope {
    ByName,
    ByPosition,
    ByNameAndPosition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeduplicateConfig {
    pub policy: DeduplicatePolicy,
    pub scope: DeduplicateScope,
    pub case_sensitive: bool,
    pub tolerance_ms: u64,
}

impl Default for DeduplicateConfig {
    fn default() -> Self {
        Self {
            policy: DeduplicatePolicy::RenameWithSuffix,
            scope: DeduplicateScope::ByName,
            case_sensitive: false,
            tolerance_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeduplicateReport {
    pub entries: Vec<TimelineEntry>,
    pub removed_count: usize,
    pub renamed_count: usize,
    pub merged_count: usize,
    pub rename_map: BTreeMap<String, Vec<String>>,
}

fn canonical_name(name: &str, case_sensitive: bool) -> String {
    let trimmed = name.trim();
    if case_sensitive {
        trimmed.to_string()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

fn is_duplicate(a: &TimelineEntry, b: &TimelineEntry, config: &DeduplicateConfig) -> bool {
    let name_match = canonical_name(&a.name, config.case_sensitive)
        == canonical_name(&b.name, config.case_sensitive);
    let pos_diff = a.start_ms.abs_diff(b.start_ms);
    let pos_match = pos_diff <= config.tolerance_ms && a.kind == b.kind;
    match config.scope {
        DeduplicateScope::ByName => name_match,
        DeduplicateScope::ByPosition => pos_match,
        DeduplicateScope::ByNameAndPosition => name_match && pos_match,
    }
}

pub fn sort_entries(entries: &mut [TimelineEntry]) {
    entries.sort_by(|a, b| {
        a.start_ms
            .cmp(&b.start_ms)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn merge_entry_into(target: &mut TimelineEntry, incoming: &TimelineEntry) {
    if let (Some(target_end), Some(inc_end)) = (target.end_ms, incoming.end_ms) {
        if inc_end > target_end {
            target.end_ms = Some(inc_end);
        }
    } else if target.end_ms.is_none() && incoming.end_ms.is_some() {
        target.end_ms = incoming.end_ms;
        target.kind = incoming.kind;
    }
    if target.color_hex.is_none() && incoming.color_hex.is_some() {
        target.color_hex = incoming.color_hex.clone();
    }
    if target.performer.is_none() && incoming.performer.is_some() {
        target.performer = incoming.performer.clone();
    }
    for tag in &incoming.tags {
        target.tags.insert(tag.clone());
    }
    let inc_notes = incoming.notes.trim();
    if !inc_notes.is_empty() && !target.notes.contains(inc_notes) {
        if target.notes.trim().is_empty() {
            target.notes = inc_notes.to_string();
        } else {
            target.notes.push_str("; ");
            target.notes.push_str(inc_notes);
        }
    }
}

pub fn deduplicate_entries(
    entries: &[TimelineEntry],
    config: &DeduplicateConfig,
) -> Result<DeduplicateReport, ImportExportError> {
    let mut sorted = entries.to_vec();
    sort_entries(&mut sorted);

    let mut result: Vec<TimelineEntry> = Vec::with_capacity(sorted.len());
    let mut removed_count = 0usize;
    let mut renamed_count = 0usize;
    let mut merged_count = 0usize;
    let mut rename_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut used_names: BTreeSet<String> = BTreeSet::new();
    let mut next_suffix: BTreeMap<String, usize> = BTreeMap::new();

    for mut item in sorted {
        item.validate()?;
        let dup_idx = result
            .iter()
            .position(|existing| is_duplicate(existing, &item, config));

        if let Some(idx) = dup_idx {
            match config.policy {
                DeduplicatePolicy::KeepFirst => removed_count += 1,
                DeduplicatePolicy::KeepLast => {
                    result[idx] = item;
                    removed_count += 1;
                }
                DeduplicatePolicy::MergeByTime => {
                    merge_entry_into(&mut result[idx], &item);
                    merged_count += 1;
                }
                DeduplicatePolicy::RejectDuplicates => {
                    return Err(ImportExportError::DuplicateEntryRejected {
                        name: item.name,
                        position_ms: item.start_ms,
                    });
                }
                DeduplicatePolicy::RenameWithSuffix => {
                    let original_name = item.name.clone();
                    let base_key = canonical_name(&original_name, config.case_sensitive);
                    let mut suffix = match next_suffix.get(&base_key) {
                        Some(&val) => val,
                        None => 2,
                    };
                    let assigned = loop {
                        let candidate = format!("{original_name} ({suffix})");
                        let candidate_key = canonical_name(&candidate, config.case_sensitive);
                        suffix += 1;
                        if !used_names.contains(&candidate_key) {
                            next_suffix.insert(base_key.clone(), suffix);
                            used_names.insert(candidate_key);
                            break candidate;
                        }
                    };
                    item.name = assigned.clone();
                    renamed_count += 1;
                    rename_map.entry(original_name).or_default().push(assigned);
                    result.push(item);
                }
            }
        } else {
            let key = canonical_name(&item.name, config.case_sensitive);
            used_names.insert(key);
            result.push(item);
        }
    }

    sort_entries(&mut result);

    Ok(DeduplicateReport {
        entries: result,
        removed_count,
        renamed_count,
        merged_count,
        rename_map,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvDelimiter {
    Comma,
    Semicolon,
    Tab,
}

impl CsvDelimiter {
    pub fn as_char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Semicolon => ';',
            Self::Tab => '\t',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvConfig {
    pub delimiter: CsvDelimiter,
    pub timecode_format: TimecodeFormat,
    pub include_header: bool,
    pub include_metadata: bool,
    pub max_rows: usize,
    pub deduplicate: Option<DeduplicateConfig>,
}

impl Default for CsvConfig {
    fn default() -> Self {
        Self {
            delimiter: CsvDelimiter::Comma,
            timecode_format: TimecodeFormat::Milliseconds,
            include_header: true,
            include_metadata: true,
            max_rows: DEFAULT_MAX_ROWS,
            deduplicate: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvImportResult {
    pub entries: Vec<TimelineEntry>,
    pub dedup_report: Option<DeduplicateReport>,
    pub skipped_empty_lines: usize,
}

fn escape_csv_field(value: &str, delimiter: char) -> String {
    let needs_quote = value.contains(delimiter)
        || value.contains('"')
        || value.contains('\n')
        || value.contains('\r');
    if !needs_quote {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

fn parse_csv_line(line: &str, delimiter: char) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if let Some(&'"') = chars.peek() {
                    let _ = chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            if !current.is_empty() {
                return Err("非引号字段内部出现双引号".to_string());
            }
            in_quotes = true;
        } else if ch == delimiter {
            fields.push(current);
            current = String::new();
        } else {
            current.push(ch);
        }
    }

    if in_quotes {
        return Err("引号未正确闭合".to_string());
    }
    fields.push(current);
    Ok(fields)
}

pub fn export_csv(
    entries: &[TimelineEntry],
    config: &CsvConfig,
) -> Result<String, ImportExportError> {
    let prepared = match &config.deduplicate {
        Some(dedup_cfg) => deduplicate_entries(entries, dedup_cfg)?.entries,
        None => {
            let mut copy = entries.to_vec();
            for item in &copy {
                item.validate()?;
            }
            sort_entries(&mut copy);
            copy
        }
    };

    if prepared.len() > config.max_rows {
        return Err(ImportExportError::LimitExceeded {
            kind: "CSV 条目",
            max: config.max_rows,
            actual: prepared.len(),
        });
    }

    let delim = config.delimiter.as_char();
    let delim_str = delim.to_string();
    let mut lines = Vec::with_capacity(prepared.len() + usize::from(config.include_header));

    if config.include_header {
        if config.include_metadata {
            lines.push(
                [
                    "id",
                    "kind",
                    "name",
                    "start",
                    "end",
                    "duration",
                    "color",
                    "notes",
                    "tags",
                    "performer",
                ]
                .join(&delim_str),
            );
        } else {
            lines.push(["id", "kind", "name", "start", "end"].join(&delim_str));
        }
    }

    for entry in &prepared {
        let start_str = Timecode::format_ms(entry.start_ms, config.timecode_format)?;
        let end_str = match entry.end_ms {
            Some(end_ms) => Timecode::format_ms(end_ms, config.timecode_format)?,
            None => String::new(),
        };
        let mut cols = vec![
            entry.id.to_string(),
            entry.kind.as_str().to_string(),
            escape_csv_field(&entry.name, delim),
            escape_csv_field(&start_str, delim),
            escape_csv_field(&end_str, delim),
        ];
        if config.include_metadata {
            let dur_str = if entry.is_region() {
                Timecode::format_ms(entry.duration_ms(), config.timecode_format)?
            } else {
                String::new()
            };
            let color_str = match &entry.color_hex {
                Some(color) => color.clone(),
                None => String::new(),
            };
            let tags_str = entry.tags.iter().cloned().collect::<Vec<_>>().join("|");
            let performer_str = match &entry.performer {
                Some(p) => p.clone(),
                None => String::new(),
            };
            cols.push(escape_csv_field(&dur_str, delim));
            cols.push(escape_csv_field(&color_str, delim));
            cols.push(escape_csv_field(&entry.notes, delim));
            cols.push(escape_csv_field(&tags_str, delim));
            cols.push(escape_csv_field(&performer_str, delim));
        }
        lines.push(cols.join(&delim_str));
    }

    Ok(lines.join("\n"))
}

#[derive(Default)]
struct CsvColumnMap {
    id: Option<usize>,
    kind: Option<usize>,
    name: Option<usize>,
    start: Option<usize>,
    end: Option<usize>,
    color: Option<usize>,
    notes: Option<usize>,
    tags: Option<usize>,
    performer: Option<usize>,
}

fn map_csv_header(fields: &[String]) -> Result<CsvColumnMap, ImportExportError> {
    let mut map = CsvColumnMap::default();
    for (idx, field) in fields.iter().enumerate() {
        let key = field.trim().to_ascii_lowercase();
        match key.as_str() {
            "id" | "#" | "index" => map.id = Some(idx),
            "kind" | "type" | "类型" => map.kind = Some(idx),
            "name" | "title" | "label" | "名称" => map.name = Some(idx),
            "start" | "start_time" | "position" | "起始" | "开始" => map.start = Some(idx),
            "end" | "end_time" | "结束" => map.end = Some(idx),
            "color" | "colour" | "颜色" => map.color = Some(idx),
            "notes" | "comment" | "remarks" | "备注" => map.notes = Some(idx),
            "tags" | "tag" | "标签" => map.tags = Some(idx),
            "performer" | "artist" | "演奏者" => map.performer = Some(idx),
            _ => {}
        }
    }
    if map.name.is_none() || map.start.is_none() {
        return Err(ImportExportError::InvalidCsvHeader(
            "缺少必需列 name 或 start".to_string(),
        ));
    }
    Ok(map)
}

fn field_at(fields: &[String], index: Option<usize>) -> &str {
    match index {
        Some(idx) => match fields.get(idx) {
            Some(val) => val.trim(),
            None => "",
        },
        None => "",
    }
}

pub fn import_csv(input: &str, config: &CsvConfig) -> Result<CsvImportResult, ImportExportError> {
    let delim = config.delimiter.as_char();
    let mut entries = Vec::new();
    let mut skipped_empty_lines = 0usize;
    let mut column_map: Option<CsvColumnMap> = None;
    let mut auto_id = 1u64;

    for (zero_idx, raw_line) in input.lines().enumerate() {
        let line_no = zero_idx + 1;
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            skipped_empty_lines += 1;
            continue;
        }
        let fields =
            parse_csv_line(line, delim).map_err(|reason| ImportExportError::InvalidCsvRow {
                line: line_no,
                reason,
            })?;

        if config.include_header && column_map.is_none() {
            column_map = Some(map_csv_header(&fields)?);
            continue;
        }

        if entries.len() >= config.max_rows {
            return Err(ImportExportError::LimitExceeded {
                kind: "CSV 条目",
                max: config.max_rows,
                actual: entries.len() + 1,
            });
        }

        let map = match &column_map {
            Some(m) => m,
            None => {
                column_map = Some(CsvColumnMap {
                    id: Some(0),
                    kind: Some(1),
                    name: Some(2),
                    start: Some(3),
                    end: Some(4),
                    color: Some(6),
                    notes: Some(7),
                    tags: Some(8),
                    performer: Some(9),
                });
                match &column_map {
                    Some(created) => created,
                    None => {
                        return Err(ImportExportError::InvalidCsvHeader(
                            "无法初始化默认列映射".to_string(),
                        ));
                    }
                }
            }
        };

        let id_str = field_at(&fields, map.id);
        let id = if id_str.is_empty() {
            let assigned = auto_id;
            auto_id += 1;
            assigned
        } else {
            let parsed = id_str
                .parse::<u64>()
                .map_err(|_| ImportExportError::InvalidCsvRow {
                    line: line_no,
                    reason: format!("编号无效：{id_str}"),
                })?;
            if parsed >= auto_id {
                auto_id = parsed + 1;
            }
            parsed
        };

        let name = field_at(&fields, map.name);
        if name.is_empty() {
            return Err(ImportExportError::InvalidCsvRow {
                line: line_no,
                reason: "名称不能为空".to_string(),
            });
        }

        let start_str = field_at(&fields, map.start);
        let start_ms = Timecode::parse_to_ms(start_str, config.timecode_format).map_err(|err| {
            ImportExportError::InvalidCsvRow {
                line: line_no,
                reason: err.to_string(),
            }
        })?;

        let end_str = field_at(&fields, map.end);
        let end_ms = if end_str.is_empty() {
            None
        } else {
            Some(
                Timecode::parse_to_ms(end_str, config.timecode_format).map_err(|err| {
                    ImportExportError::InvalidCsvRow {
                        line: line_no,
                        reason: err.to_string(),
                    }
                })?,
            )
        };

        let kind_str = field_at(&fields, map.kind);
        let kind = if kind_str.is_empty() {
            if end_ms.is_some() {
                EntryKind::Region
            } else {
                EntryKind::Marker
            }
        } else {
            match EntryKind::parse(kind_str) {
                Some(k) => k,
                None => {
                    return Err(ImportExportError::InvalidCsvRow {
                        line: line_no,
                        reason: format!("未知类型：{kind_str}"),
                    });
                }
            }
        };

        let color_str = field_at(&fields, map.color);
        let color_hex = if color_str.is_empty() {
            None
        } else {
            Some(normalize_color_hex(color_str)?)
        };

        let notes = field_at(&fields, map.notes).to_string();
        let tags_str = field_at(&fields, map.tags);
        let mut tags = BTreeSet::new();
        if !tags_str.is_empty() {
            for tag in tags_str.split('|') {
                let clean = tag.trim();
                if !clean.is_empty() {
                    tags.insert(clean.to_string());
                }
            }
        }

        let performer_str = field_at(&fields, map.performer);
        let performer = if performer_str.is_empty() {
            None
        } else {
            Some(performer_str.to_string())
        };

        let entry = TimelineEntry {
            id,
            kind,
            name: name.to_string(),
            start_ms,
            end_ms,
            color_hex,
            notes,
            tags,
            performer,
        };
        entry.validate()?;
        entries.push(entry);
    }

    let (final_entries, dedup_report) = match &config.deduplicate {
        Some(dedup_cfg) => {
            let report = deduplicate_entries(&entries, dedup_cfg)?;
            let out = report.entries.clone();
            (out, Some(report))
        }
        None => {
            sort_entries(&mut entries);
            (entries, None)
        }
    };

    Ok(CsvImportResult {
        entries: final_entries,
        dedup_report,
        skipped_empty_lines,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetMeta {
    pub title: Option<String>,
    pub performer: Option<String>,
    pub file_name: Option<String>,
    pub file_type: String,
}

impl Default for CueSheetMeta {
    fn default() -> Self {
        Self {
            title: None,
            performer: None,
            file_name: Some("session.wav".to_string()),
            file_type: "WAVE".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueConfig {
    pub sheet_meta: CueSheetMeta,
    pub deduplicate: Option<DeduplicateConfig>,
    pub max_tracks: usize,
    pub strict_commands: bool,
}

impl Default for CueConfig {
    fn default() -> Self {
        Self {
            sheet_meta: CueSheetMeta::default(),
            deduplicate: None,
            max_tracks: DEFAULT_MAX_TRACKS,
            strict_commands: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueImportResult {
    pub sheet_meta: CueSheetMeta,
    pub entries: Vec<TimelineEntry>,
    pub dedup_report: Option<DeduplicateReport>,
}

fn unquote_cue(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn export_cue(
    entries: &[TimelineEntry],
    config: &CueConfig,
) -> Result<String, ImportExportError> {
    let prepared = match &config.deduplicate {
        Some(dedup_cfg) => deduplicate_entries(entries, dedup_cfg)?.entries,
        None => {
            let mut copy = entries.to_vec();
            for item in &copy {
                item.validate()?;
            }
            sort_entries(&mut copy);
            copy
        }
    };

    if prepared.len() > config.max_tracks {
        return Err(ImportExportError::LimitExceeded {
            kind: "CUE 音轨",
            max: config.max_tracks,
            actual: prepared.len(),
        });
    }

    let mut lines = Vec::new();
    if let Some(performer) = &config.sheet_meta.performer {
        lines.push(format!("PERFORMER \"{performer}\""));
    }
    if let Some(title) = &config.sheet_meta.title {
        lines.push(format!("TITLE \"{title}\""));
    }
    if let Some(file_name) = &config.sheet_meta.file_name {
        lines.push(format!(
            "FILE \"{file_name}\" {}",
            config.sheet_meta.file_type
        ));
    }

    for (idx, entry) in prepared.iter().enumerate() {
        let track_no = idx + 1;
        let tc = Timecode::format_ms(entry.start_ms, TimecodeFormat::CueFrames)?;
        lines.push(format!("  TRACK {track_no:02} AUDIO"));
        lines.push(format!("    TITLE \"{}\"", entry.name.replace('"', "'")));
        if let Some(performer) = &entry.performer {
            lines.push(format!("    PERFORMER \"{}\"", performer.replace('"', "'")));
        }
        lines.push(format!("    REM KIND {}", entry.kind.as_str()));
        lines.push(format!("    REM ID {}", entry.id));
        if let Some(end_ms) = entry.end_ms {
            lines.push(format!("    REM END_MS {end_ms}"));
        }
        if let Some(color) = &entry.color_hex {
            lines.push(format!("    REM COLOR {color}"));
        }
        if !entry.tags.is_empty() {
            let joined = entry.tags.iter().cloned().collect::<Vec<_>>().join("|");
            lines.push(format!("    REM TAGS {joined}"));
        }
        if !entry.notes.trim().is_empty() {
            let clean_notes = entry.notes.replace('\n', " ").replace('\r', "");
            lines.push(format!("    REM NOTES {clean_notes}"));
        }
        lines.push(format!("    INDEX 01 {tc}"));
    }

    Ok(lines.join("\n"))
}

struct PendingCueTrack {
    id: u64,
    kind: Option<EntryKind>,
    title: Option<String>,
    performer: Option<String>,
    start_ms: Option<u64>,
    end_ms: Option<u64>,
    color_hex: Option<String>,
    notes: String,
    tags: BTreeSet<String>,
}

impl PendingCueTrack {
    fn new(id: u64) -> Self {
        Self {
            id,
            kind: None,
            title: None,
            performer: None,
            start_ms: None,
            end_ms: None,
            color_hex: None,
            notes: String::new(),
            tags: BTreeSet::new(),
        }
    }

    fn finalize(self) -> Result<TimelineEntry, ImportExportError> {
        let name = match self.title {
            Some(t) if !t.trim().is_empty() => t,
            _ => format!("Track {:02}", self.id),
        };
        let start_ms = match self.start_ms {
            Some(ms) => ms,
            None => 0,
        };
        let kind = match self.kind {
            Some(k) => k,
            None => {
                if self.end_ms.is_some() {
                    EntryKind::Region
                } else {
                    EntryKind::Marker
                }
            }
        };
        let entry = TimelineEntry {
            id: self.id,
            kind,
            name,
            start_ms,
            end_ms: self.end_ms,
            color_hex: self.color_hex,
            notes: self.notes,
            tags: self.tags,
            performer: self.performer,
        };
        entry.validate()?;
        Ok(entry)
    }
}

pub fn import_cue(input: &str, config: &CueConfig) -> Result<CueImportResult, ImportExportError> {
    let mut sheet_meta = CueSheetMeta {
        file_name: None,
        ..CueSheetMeta::default()
    };
    let mut entries = Vec::new();
    let mut current_track: Option<PendingCueTrack> = None;
    let mut next_id = 1u64;

    for (zero_idx, raw_line) in input.lines().enumerate() {
        let line_no = zero_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let (cmd, rest) = match line.split_once(char::is_whitespace) {
            Some((c, r)) => (c.to_ascii_uppercase(), r.trim()),
            None => (line.to_ascii_uppercase(), ""),
        };

        match cmd.as_str() {
            "TRACK" => {
                if let Some(pending) = current_track.take() {
                    entries.push(pending.finalize()?);
                }
                if entries.len() >= config.max_tracks {
                    return Err(ImportExportError::LimitExceeded {
                        kind: "CUE 音轨",
                        max: config.max_tracks,
                        actual: entries.len() + 1,
                    });
                }
                let track_id = next_id;
                next_id += 1;
                current_track = Some(PendingCueTrack::new(track_id));
            }
            "TITLE" => {
                let value = unquote_cue(rest);
                if let Some(track) = current_track.as_mut() {
                    track.title = Some(value);
                } else {
                    sheet_meta.title = Some(value);
                }
            }
            "PERFORMER" => {
                let value = unquote_cue(rest);
                if let Some(track) = current_track.as_mut() {
                    track.performer = Some(value);
                } else {
                    sheet_meta.performer = Some(value);
                }
            }
            "FILE" => {
                if let Some(stripped) = rest.strip_prefix('"') {
                    if let Some((name, after)) = stripped.split_once('"') {
                        sheet_meta.file_name = Some(name.to_string());
                        let ft = after.trim();
                        if !ft.is_empty() {
                            sheet_meta.file_type = ft.to_string();
                        }
                    } else {
                        return Err(ImportExportError::InvalidCueLine {
                            line: line_no,
                            reason: "FILE 引号未闭合".to_string(),
                        });
                    }
                } else {
                    let mut parts = rest.split_whitespace();
                    if let Some(name) = parts.next() {
                        sheet_meta.file_name = Some(name.to_string());
                    }
                    if let Some(ft) = parts.next() {
                        sheet_meta.file_type = ft.to_string();
                    }
                }
            }
            "INDEX" => {
                let mut parts = rest.split_whitespace();
                let (Some(index_no), Some(tc_str)) = (parts.next(), parts.next()) else {
                    return Err(ImportExportError::InvalidCueIndex {
                        line: line_no,
                        index: rest.to_string(),
                    });
                };
                let ms =
                    Timecode::parse_to_ms(tc_str, TimecodeFormat::CueFrames).map_err(|_| {
                        ImportExportError::InvalidCueIndex {
                            line: line_no,
                            index: tc_str.to_string(),
                        }
                    })?;
                if index_no == "01" {
                    let track = match current_track.as_mut() {
                        Some(t) => t,
                        None => {
                            return Err(ImportExportError::InvalidCueLine {
                                line: line_no,
                                reason: "INDEX 01 出现在 TRACK 声明之前".to_string(),
                            });
                        }
                    };
                    track.start_ms = Some(ms);
                }
            }
            "REM" => {
                if let Some(track) = current_track.as_mut() {
                    let (rem_key, rem_val) = match rest.split_once(char::is_whitespace) {
                        Some((k, v)) => (k.to_ascii_uppercase(), v.trim()),
                        None => (rest.to_ascii_uppercase(), ""),
                    };
                    match rem_key.as_str() {
                        "KIND" => {
                            if let Some(k) = EntryKind::parse(rem_val) {
                                track.kind = Some(k);
                            }
                        }
                        "ID" => {
                            if let Ok(parsed) = rem_val.parse::<u64>() {
                                track.id = parsed;
                                if parsed >= next_id {
                                    next_id = parsed + 1;
                                }
                            }
                        }
                        "END_MS" => {
                            let parsed = rem_val.parse::<u64>().map_err(|_| {
                                ImportExportError::InvalidCueLine {
                                    line: line_no,
                                    reason: format!("REM END_MS 数值无效：{rem_val}"),
                                }
                            })?;
                            track.end_ms = Some(parsed);
                        }
                        "COLOR" => {
                            track.color_hex = Some(normalize_color_hex(rem_val)?);
                        }
                        "TAGS" => {
                            for tag in rem_val.split('|') {
                                let clean = tag.trim();
                                if !clean.is_empty() {
                                    track.tags.insert(clean.to_string());
                                }
                            }
                        }
                        "NOTES" => {
                            track.notes = rem_val.to_string();
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                if config.strict_commands {
                    return Err(ImportExportError::UnsupportedCueCommand {
                        line: line_no,
                        command: cmd,
                    });
                }
            }
        }
    }

    if let Some(pending) = current_track.take() {
        entries.push(pending.finalize()?);
    }

    let (final_entries, dedup_report) = match &config.deduplicate {
        Some(dedup_cfg) => {
            let report = deduplicate_entries(&entries, dedup_cfg)?;
            let out = report.entries.clone();
            (out, Some(report))
        }
        None => {
            sort_entries(&mut entries);
            (entries, None)
        }
    };

    Ok(CueImportResult {
        sheet_meta,
        entries: final_entries,
        dedup_report,
    })
}

pub fn convert_csv_to_cue(
    csv_input: &str,
    csv_config: &CsvConfig,
    cue_config: &CueConfig,
) -> Result<String, ImportExportError> {
    let imported = import_csv(csv_input, csv_config)?;
    export_cue(&imported.entries, cue_config)
}

pub fn convert_cue_to_csv(
    cue_input: &str,
    cue_config: &CueConfig,
    csv_config: &CsvConfig,
) -> Result<String, ImportExportError> {
    let imported = import_cue(cue_input, cue_config)?;
    export_csv(&imported.entries, csv_config)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTripReport {
    pub entry_count_match: bool,
    pub names_match: bool,
    pub kinds_match: bool,
    pub max_start_delta_ms: u64,
    pub max_end_delta_ms: u64,
}

pub fn verify_round_trip(
    original: &[TimelineEntry],
    restored: &[TimelineEntry],
) -> RoundTripReport {
    let mut a = original.to_vec();
    let mut b = restored.to_vec();
    sort_entries(&mut a);
    sort_entries(&mut b);

    let entry_count_match = a.len() == b.len();
    let mut names_match = entry_count_match;
    let mut kinds_match = entry_count_match;
    let mut max_start_delta_ms = 0u64;
    let mut max_end_delta_ms = 0u64;

    for (left, right) in a.iter().zip(b.iter()) {
        if left.name != right.name {
            names_match = false;
        }
        if left.kind != right.kind {
            kinds_match = false;
        }
        let start_delta = left.start_ms.abs_diff(right.start_ms);
        if start_delta > max_start_delta_ms {
            max_start_delta_ms = start_delta;
        }
        if let (Some(le), Some(re)) = (left.end_ms, right.end_ms) {
            let end_delta = le.abs_diff(re);
            if end_delta > max_end_delta_ms {
                max_end_delta_ms = end_delta;
            }
        }
    }

    RoundTripReport {
        entry_count_match,
        names_match,
        kinds_match,
        max_start_delta_ms,
        max_end_delta_ms,
    }
}

#[cfg(test)]
mod tests;
