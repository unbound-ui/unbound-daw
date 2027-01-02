use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const CD_SAMPLE_RATE_HZ: u32 = 44_100;
const CD_FRAMES_PER_SECOND: u64 = 75;
const CD_SAMPLES_PER_FRAME: u64 = 588;
const MIN_RED_BOOK_TRACK_FRAMES: u64 = 300;
const MAX_RED_BOOK_TRACKS: usize = 99;
const MAX_RED_BOOK_INDICES: usize = 99;
const MAX_RED_BOOK_TOTAL_FRAMES: u64 = 99 * 60 * 75 + 59 * 75 + 74;
const STANDARD_CD_WARNING_FRAMES: u64 = 80 * 60 * 75;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedCdSampleRate {
        sample_rate_hz: u32,
    },
    EmptyTimelineDuration,
    DuplicateMarkerId {
        marker_id: u32,
    },
    DuplicateRegionId {
        region_id: u32,
    },
    EmptyLabel {
        entity_kind: &'static str,
        entity_id: u32,
    },
    ZeroLengthRegion {
        region_id: u32,
        position_samples: u64,
    },
    InvertedRegion {
        region_id: u32,
        start_samples: u64,
        end_samples: u64,
    },
    OverlappingRegions {
        first_region_id: u32,
        second_region_id: u32,
        overlap_start_samples: u64,
        overlap_end_samples: u64,
    },
    PositionOutOfBounds {
        entity_kind: &'static str,
        entity_id: u32,
        position_samples: u64,
        total_samples: u64,
    },
    InvalidRegionIndexPoint {
        region_id: u32,
        position_samples: u64,
        reason: String,
    },
    TooManyTracks {
        track_count: usize,
        max_tracks: usize,
    },
    TooManyIndices {
        region_id: u32,
        index_count: usize,
        max_indices: usize,
    },
    SectorBoundaryMisaligned {
        region_id: u32,
        position_samples: u64,
        remainder_samples: u64,
    },
    TrackShorterThanRedBookMinimum {
        track_number: u8,
        region_id: u32,
        actual_frames: u64,
        min_frames: u64,
    },
    TotalDiscDurationExceeded {
        actual_frames: u64,
        max_frames: u64,
    },
    InvalidTimecodeComponent {
        minutes: u32,
        seconds: u8,
        frames: u8,
    },
    InvalidTimecodeText {
        raw: String,
    },
    InvalidIsrc {
        raw: String,
        reason: String,
    },
    InvalidUpc {
        raw: String,
        reason: String,
    },
    InvalidTextField {
        field_name: &'static str,
        reason: String,
    },
    CueSheetParseError {
        line_number: usize,
        reason: String,
    },
    BwfSampleOffsetOverflow {
        entity_id: u32,
        sample_value: u64,
    },
    BwfChunkParseError {
        byte_offset: usize,
        reason: String,
    },
    RoundTripMismatch {
        format_name: &'static str,
        reason: String,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} Hz，必须大于 0", sample_rate_hz)
            }
            Self::UnsupportedCdSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "红皮书 CD 导出要求采样率为 44100 Hz，当前为 {} Hz",
                    sample_rate_hz
                )
            }
            Self::EmptyTimelineDuration => {
                write!(f, "时间轴总采样长度不能为 0")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "检测到重复的标记编号：{}", marker_id)
            }
            Self::DuplicateRegionId { region_id } => {
                write!(f, "检测到重复的区间编号：{}", region_id)
            }
            Self::EmptyLabel {
                entity_kind,
                entity_id,
            } => {
                write!(f, "{}（编号 {}）的名称不能为空", entity_kind, entity_id)
            }
            Self::ZeroLengthRegion {
                region_id,
                position_samples,
            } => {
                write!(
                    f,
                    "区间（编号 {}）在采样位置 {} 处长度为零",
                    region_id, position_samples
                )
            }
            Self::InvertedRegion {
                region_id,
                start_samples,
                end_samples,
            } => {
                write!(
                    f,
                    "区间（编号 {}）起止位置倒置：起点 {} 大于终点 {}",
                    region_id, start_samples, end_samples
                )
            }
            Self::OverlappingRegions {
                first_region_id,
                second_region_id,
                overlap_start_samples,
                overlap_end_samples,
            } => {
                write!(
                    f,
                    "区间 {} 与区间 {} 存在重叠，重叠采样范围：[{}..{}]",
                    first_region_id, second_region_id, overlap_start_samples, overlap_end_samples
                )
            }
            Self::PositionOutOfBounds {
                entity_kind,
                entity_id,
                position_samples,
                total_samples,
            } => {
                write!(
                    f,
                    "{}（编号 {}）采样位置 {} 超出时间轴总长度 {}",
                    entity_kind, entity_id, position_samples, total_samples
                )
            }
            Self::InvalidRegionIndexPoint {
                region_id,
                position_samples,
                reason,
            } => {
                write!(
                    f,
                    "区间（编号 {}）子索引位置 {} 无效：{}",
                    region_id, position_samples, reason
                )
            }
            Self::TooManyTracks {
                track_count,
                max_tracks,
            } => {
                write!(
                    f,
                    "音轨数量 {} 超出红皮书 CD 上限 {}",
                    track_count, max_tracks
                )
            }
            Self::TooManyIndices {
                region_id,
                index_count,
                max_indices,
            } => {
                write!(
                    f,
                    "区间（编号 {}）索引数量 {} 超出红皮书上限 {}",
                    region_id, index_count, max_indices
                )
            }
            Self::SectorBoundaryMisaligned {
                region_id,
                position_samples,
                remainder_samples,
            } => {
                write!(
                    f,
                    "区间（编号 {}）在采样位置 {} 未对齐 75fps CD 扇区边界（余数 {} 采样）",
                    region_id, position_samples, remainder_samples
                )
            }
            Self::TrackShorterThanRedBookMinimum {
                track_number,
                region_id,
                actual_frames,
                min_frames,
            } => {
                write!(
                    f,
                    "音轨 {:02}（区间 {}）时长为 {} 帧，低于红皮书最小 4 秒（{} 帧）要求",
                    track_number, region_id, actual_frames, min_frames
                )
            }
            Self::TotalDiscDurationExceeded {
                actual_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "光盘总时长 {} 帧超出最大允许上限 {} 帧",
                    actual_frames, max_frames
                )
            }
            Self::InvalidTimecodeComponent {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "时间码分量越界：{:02}:{:02}:{:02}（秒须小于 60，帧须小于 75）",
                    minutes, seconds, frames
                )
            }
            Self::InvalidTimecodeText { raw } => {
                write!(f, "时间码文本格式无效（需为 MM:SS:FF）：{}", raw)
            }
            Self::InvalidIsrc { raw, reason } => {
                write!(f, "ISRC 编码「{}」格式无效：{}", raw, reason)
            }
            Self::InvalidUpc { raw, reason } => {
                write!(f, "UPC/EAN 编码「{}」格式无效：{}", raw, reason)
            }
            Self::InvalidTextField { field_name, reason } => {
                write!(f, "文本字段「{}」非法：{}", field_name, reason)
            }
            Self::CueSheetParseError {
                line_number,
                reason,
            } => {
                write!(f, "CUE Sheet 第 {} 行解析失败：{}", line_number, reason)
            }
            Self::BwfSampleOffsetOverflow {
                entity_id,
                sample_value,
            } => {
                write!(
                    f,
                    "BWF 块条目（编号 {}）采样值 {} 超出 32 位无符号整数上限",
                    entity_id, sample_value
                )
            }
            Self::BwfChunkParseError {
                byte_offset,
                reason,
            } => {
                write!(
                    f,
                    "BWF 元数据块在字节偏移 {} 处解析失败：{}",
                    byte_offset, reason
                )
            }
            Self::RoundTripMismatch {
                format_name,
                reason,
            } => {
                write!(f, "{} 回读一致性校验失败：{}", format_name, reason)
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectorAlignmentPolicy {
    StrictExact,
    NearestSector,
    FloorSector,
    CeilSector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RedBookTimecode {
    pub minutes: u32,
    pub seconds: u8,
    pub frames: u8,
}

impl RedBookTimecode {
    pub fn new(minutes: u32, seconds: u8, frames: u8) -> Result<Self, SpecError> {
        if seconds >= 60 || frames >= CD_FRAMES_PER_SECOND as u8 {
            return Err(SpecError::InvalidTimecodeComponent {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn from_cd_frames(total_frames: u64) -> Result<Self, SpecError> {
        if total_frames > MAX_RED_BOOK_TOTAL_FRAMES {
            return Err(SpecError::TotalDiscDurationExceeded {
                actual_frames: total_frames,
                max_frames: MAX_RED_BOOK_TOTAL_FRAMES,
            });
        }
        let frames = (total_frames % CD_FRAMES_PER_SECOND) as u8;
        let total_seconds = total_frames / CD_FRAMES_PER_SECOND;
        let seconds = (total_seconds % 60) as u8;
        let minutes = (total_seconds / 60) as u32;
        Self::new(minutes, seconds, frames)
    }

    pub fn to_cd_frames(self) -> u64 {
        (u64::from(self.minutes) * 60 + u64::from(self.seconds)) * CD_FRAMES_PER_SECOND
            + u64::from(self.frames)
    }

    pub fn format_mm_ss_ff(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn parse_mm_ss_ff(raw: &str) -> Result<Self, SpecError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3
            || parts[0].len() < 2
            || parts[1].len() != 2
            || parts[2].len() != 2
            || !parts
                .iter()
                .all(|part| part.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(SpecError::InvalidTimecodeText {
                raw: raw.to_string(),
            });
        }
        let minutes = parts[0]
            .parse::<u32>()
            .map_err(|_| SpecError::InvalidTimecodeText {
                raw: raw.to_string(),
            })?;
        let seconds = parts[1]
            .parse::<u8>()
            .map_err(|_| SpecError::InvalidTimecodeText {
                raw: raw.to_string(),
            })?;
        let frames = parts[2]
            .parse::<u8>()
            .map_err(|_| SpecError::InvalidTimecodeText {
                raw: raw.to_string(),
            })?;
        Self::new(minutes, seconds, frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectorAlignmentOutcome {
    pub original_samples: u64,
    pub aligned_samples: u64,
    pub cd_frames: u64,
    pub delta_samples: i64,
}

pub fn align_samples_to_cd_sector(
    region_id: u32,
    samples: u64,
    policy: SectorAlignmentPolicy,
) -> Result<SectorAlignmentOutcome, SpecError> {
    let remainder = samples % CD_SAMPLES_PER_FRAME;
    let cd_frames = match policy {
        SectorAlignmentPolicy::StrictExact => {
            if remainder != 0 {
                return Err(SpecError::SectorBoundaryMisaligned {
                    region_id,
                    position_samples: samples,
                    remainder_samples: remainder,
                });
            }
            samples / CD_SAMPLES_PER_FRAME
        }
        SectorAlignmentPolicy::FloorSector => samples / CD_SAMPLES_PER_FRAME,
        SectorAlignmentPolicy::CeilSector => {
            if remainder == 0 {
                samples / CD_SAMPLES_PER_FRAME
            } else {
                (samples / CD_SAMPLES_PER_FRAME).saturating_add(1)
            }
        }
        SectorAlignmentPolicy::NearestSector => {
            if remainder * 2 >= CD_SAMPLES_PER_FRAME {
                (samples / CD_SAMPLES_PER_FRAME).saturating_add(1)
            } else {
                samples / CD_SAMPLES_PER_FRAME
            }
        }
    };
    let aligned_samples = cd_frames.saturating_mul(CD_SAMPLES_PER_FRAME);
    let delta_samples = if aligned_samples >= samples {
        (aligned_samples - samples) as i64
    } else {
        -((samples - aligned_samples) as i64)
    };
    Ok(SectorAlignmentOutcome {
        original_samples: samples,
        aligned_samples,
        cd_frames,
        delta_samples,
    })
}

pub fn validate_and_normalize_isrc(raw: &str) -> Result<String, SpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "ISRC 编码不能为空".to_string(),
        });
    }
    let normalized: String = trimmed
        .chars()
        .filter(|ch| *ch != '-')
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    if normalized.len() != 12 {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: format!(
                "去除连字符后长度必须为 12 位，当前为 {} 位",
                normalized.len()
            ),
        });
    }
    let bytes = normalized.as_bytes();
    if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "前 2 位国家或地区码必须为 ASCII 大写字母".to_string(),
        });
    }
    if !bytes[2..5]
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "第 3 至 5 位注册者码必须为 ASCII 字母或数字".to_string(),
        });
    }
    if !bytes[5..7].iter().all(|b| b.is_ascii_digit()) {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "第 6 至 7 位年份码必须为 2 位数字".to_string(),
        });
    }
    if !bytes[7..12].iter().all(|b| b.is_ascii_digit()) {
        return Err(SpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "第 8 至 12 位指定码必须为 5 位数字".to_string(),
        });
    }
    Ok(normalized)
}

pub fn validate_upc_ean13(raw: &str) -> Result<String, SpecError> {
    let trimmed = raw.trim();
    if trimmed.len() != 13 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SpecError::InvalidUpc {
            raw: raw.to_string(),
            reason: "CATALOG 条码必须为恰好 13 位纯数字".to_string(),
        });
    }
    let digits: Vec<u32> = trimmed.bytes().map(|b| u32::from(b - b'0')).collect();
    let mut weighted_sum = 0u32;
    for (idx, digit) in digits.iter().take(12).enumerate() {
        let weight = if idx % 2 == 0 { 1 } else { 3 };
        weighted_sum += digit * weight;
    }
    let expected_check_digit = (10 - (weighted_sum % 10)) % 10;
    if digits[12] != expected_check_digit {
        return Err(SpecError::InvalidUpc {
            raw: raw.to_string(),
            reason: format!(
                "校验位不匹配：期望 {}，实际为 {}",
                expected_check_digit, digits[12]
            ),
        });
    }
    Ok(trimmed.to_string())
}

fn validate_single_line_text(field_name: &'static str, value: &str) -> Result<(), SpecError> {
    if value.contains('\n') || value.contains('\r') || value.contains('\0') {
        return Err(SpecError::InvalidTextField {
            field_name,
            reason: "不能包含换行符或空字符".to_string(),
        });
    }
    if value.contains('"') {
        return Err(SpecError::InvalidTextField {
            field_name,
            reason: "CUE Sheet 字段不能包含双引号字符".to_string(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Chapter,
    IndexPoint,
    CuePoint,
    PreGap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: u32,
    pub name: String,
    pub position_samples: u64,
    pub kind: MarkerKind,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: u32,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub isrc: Option<String>,
    pub start_samples: u64,
    pub end_samples: u64,
    pub pre_gap_samples: u64,
    pub index_points_samples: Vec<u64>,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineIndex {
    pub markers_by_position: BTreeMap<u64, Vec<TimelineMarker>>,
    pub regions_ordered: Vec<TimelineRegion>,
    pub marker_ids: BTreeSet<u32>,
    pub region_ids: BTreeSet<u32>,
}

pub fn build_timeline_index(
    markers: &[TimelineMarker],
    regions: &[TimelineRegion],
    total_samples: u64,
    allow_region_overlap: bool,
) -> Result<TimelineIndex, SpecError> {
    if total_samples == 0 {
        return Err(SpecError::EmptyTimelineDuration);
    }

    let mut marker_ids = BTreeSet::new();
    let mut markers_by_position: BTreeMap<u64, Vec<TimelineMarker>> = BTreeMap::new();
    for marker in markers {
        if !marker_ids.insert(marker.id) {
            return Err(SpecError::DuplicateMarkerId {
                marker_id: marker.id,
            });
        }
        if marker.name.trim().is_empty() {
            return Err(SpecError::EmptyLabel {
                entity_kind: "标记",
                entity_id: marker.id,
            });
        }
        if marker.position_samples > total_samples {
            return Err(SpecError::PositionOutOfBounds {
                entity_kind: "标记",
                entity_id: marker.id,
                position_samples: marker.position_samples,
                total_samples,
            });
        }
        markers_by_position
            .entry(marker.position_samples)
            .or_default()
            .push(marker.clone());
    }
    for bucket in markers_by_position.values_mut() {
        bucket.sort_by_key(|m| m.id);
    }

    let mut region_ids = BTreeSet::new();
    let mut regions_ordered = Vec::with_capacity(regions.len());
    for region in regions {
        if !region_ids.insert(region.id) {
            return Err(SpecError::DuplicateRegionId {
                region_id: region.id,
            });
        }
        if region.title.trim().is_empty() {
            return Err(SpecError::EmptyLabel {
                entity_kind: "区间",
                entity_id: region.id,
            });
        }
        if region.end_samples == region.start_samples {
            return Err(SpecError::ZeroLengthRegion {
                region_id: region.id,
                position_samples: region.start_samples,
            });
        }
        if region.end_samples < region.start_samples {
            return Err(SpecError::InvertedRegion {
                region_id: region.id,
                start_samples: region.start_samples,
                end_samples: region.end_samples,
            });
        }
        if region.end_samples > total_samples {
            return Err(SpecError::PositionOutOfBounds {
                entity_kind: "区间",
                entity_id: region.id,
                position_samples: region.end_samples,
                total_samples,
            });
        }
        let mut prev_sub: Option<u64> = None;
        for &sub_pos in &region.index_points_samples {
            if sub_pos <= region.start_samples || sub_pos >= region.end_samples {
                return Err(SpecError::InvalidRegionIndexPoint {
                    region_id: region.id,
                    position_samples: sub_pos,
                    reason: "必须严格位于区间起点与终点之间".to_string(),
                });
            }
            if let Some(prev) = prev_sub
                && sub_pos <= prev
            {
                return Err(SpecError::InvalidRegionIndexPoint {
                    region_id: region.id,
                    position_samples: sub_pos,
                    reason: "子索引位置必须严格递增且不可重复".to_string(),
                });
            }
            prev_sub = Some(sub_pos);
        }
        let total_index_count = 1 + region.index_points_samples.len();
        if total_index_count > MAX_RED_BOOK_INDICES {
            return Err(SpecError::TooManyIndices {
                region_id: region.id,
                index_count: total_index_count,
                max_indices: MAX_RED_BOOK_INDICES,
            });
        }
        let normalized_isrc = match &region.isrc {
            Some(raw) => Some(validate_and_normalize_isrc(raw)?),
            None => None,
        };
        let mut cloned = region.clone();
        cloned.isrc = normalized_isrc;
        regions_ordered.push(cloned);
    }

    regions_ordered.sort_by_key(|r| (r.start_samples, r.end_samples, r.id));

    if !allow_region_overlap {
        for pair in regions_ordered.windows(2) {
            let first = &pair[0];
            let second = &pair[1];
            if first.end_samples > second.start_samples {
                return Err(SpecError::OverlappingRegions {
                    first_region_id: first.id,
                    second_region_id: second.id,
                    overlap_start_samples: second.start_samples,
                    overlap_end_samples: first.end_samples.min(second.end_samples),
                });
            }
        }
    }

    Ok(TimelineIndex {
        markers_by_position,
        regions_ordered,
        marker_ids,
        region_ids,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueAudioFileType {
    Wave,
    Binary,
    Mp3,
    Aiff,
}

impl CueAudioFileType {
    pub fn as_cue_keyword(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Binary => "BINARY",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
        }
    }

    pub fn from_cue_keyword(raw: &str) -> Option<Self> {
        match raw {
            "WAVE" => Some(Self::Wave),
            "BINARY" => Some(Self::Binary),
            "MP3" => Some(Self::Mp3),
            "AIFF" => Some(Self::Aiff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetAlbumMetadata {
    pub catalog_upc: Option<String>,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub audio_file_name: String,
    pub audio_file_type: CueAudioFileType,
    pub rem_entries: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrackEntry {
    pub track_number: u8,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub isrc: Option<String>,
    pub pre_gap: Option<RedBookTimecode>,
    pub index_00: Option<RedBookTimecode>,
    pub index_01: RedBookTimecode,
    pub sub_indices: BTreeMap<u8, RedBookTimecode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetDocument {
    pub album: CueSheetAlbumMetadata,
    pub tracks: Vec<CueTrackEntry>,
}

pub fn serialize_cue_sheet(doc: &CueSheetDocument) -> Result<String, SpecError> {
    if doc.tracks.len() > MAX_RED_BOOK_TRACKS {
        return Err(SpecError::TooManyTracks {
            track_count: doc.tracks.len(),
            max_tracks: MAX_RED_BOOK_TRACKS,
        });
    }
    validate_single_line_text("专辑标题", &doc.album.title)?;
    validate_single_line_text("专辑演出者", &doc.album.performer)?;
    validate_single_line_text("专辑词曲作者", &doc.album.songwriter)?;
    validate_single_line_text("音频文件名", &doc.album.audio_file_name)?;
    if doc.album.audio_file_name.trim().is_empty() {
        return Err(SpecError::InvalidTextField {
            field_name: "音频文件名",
            reason: "不能为空".to_string(),
        });
    }

    let mut lines: Vec<String> = Vec::new();
    for (key, value) in &doc.album.rem_entries {
        if key.trim().is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(SpecError::InvalidTextField {
                field_name: "REM 键名",
                reason: "仅允许非空大写字母、数字或下划线".to_string(),
            });
        }
        validate_single_line_text("REM 值", value)?;
        if value.contains(' ') {
            lines.push(format!("REM {} \"{}\"", key, value));
        } else {
            lines.push(format!("REM {} {}", key, value));
        }
    }

    if let Some(catalog) = &doc.album.catalog_upc {
        let valid_upc = validate_upc_ean13(catalog)?;
        lines.push(format!("CATALOG {}", valid_upc));
    }
    if !doc.album.performer.is_empty() {
        lines.push(format!("PERFORMER \"{}\"", doc.album.performer));
    }
    if !doc.album.title.is_empty() {
        lines.push(format!("TITLE \"{}\"", doc.album.title));
    }
    if !doc.album.songwriter.is_empty() {
        lines.push(format!("SONGWRITER \"{}\"", doc.album.songwriter));
    }
    lines.push(format!(
        "FILE \"{}\" {}",
        doc.album.audio_file_name,
        doc.album.audio_file_type.as_cue_keyword()
    ));

    let mut sorted_tracks = doc.tracks.clone();
    sorted_tracks.sort_by_key(|t| t.track_number);

    for track in &sorted_tracks {
        validate_single_line_text("音轨标题", &track.title)?;
        validate_single_line_text("音轨演出者", &track.performer)?;
        validate_single_line_text("音轨词曲作者", &track.songwriter)?;
        lines.push(format!("  TRACK {:02} AUDIO", track.track_number));
        if !track.title.is_empty() {
            lines.push(format!("    TITLE \"{}\"", track.title));
        }
        if !track.performer.is_empty() {
            lines.push(format!("    PERFORMER \"{}\"", track.performer));
        }
        if !track.songwriter.is_empty() {
            lines.push(format!("    SONGWRITER \"{}\"", track.songwriter));
        }
        if let Some(isrc) = &track.isrc {
            let valid_isrc = validate_and_normalize_isrc(isrc)?;
            lines.push(format!("    ISRC {}", valid_isrc));
        }
        if let Some(pre_gap) = track.pre_gap {
            lines.push(format!("    PREGAP {}", pre_gap.format_mm_ss_ff()));
        }
        if let Some(idx00) = track.index_00 {
            lines.push(format!("    INDEX 00 {}", idx00.format_mm_ss_ff()));
        }
        lines.push(format!("    INDEX 01 {}", track.index_01.format_mm_ss_ff()));
        for (&sub_idx, &tc) in &track.sub_indices {
            lines.push(format!("    INDEX {:02} {}", sub_idx, tc.format_mm_ss_ff()));
        }
    }

    let mut output = lines.join("\n");
    output.push('\n');
    Ok(output)
}

fn parse_quoted_value(rest: &str, line_number: usize) -> Result<String, SpecError> {
    let trimmed = rest.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Ok(inner.to_string())
    } else if !trimmed.is_empty() && !trimmed.contains('"') {
        Ok(trimmed.to_string())
    } else {
        Err(SpecError::CueSheetParseError {
            line_number,
            reason: "引号字符串格式不完整".to_string(),
        })
    }
}

pub fn parse_cue_sheet(text: &str) -> Result<CueSheetDocument, SpecError> {
    let mut album = CueSheetAlbumMetadata {
        catalog_upc: None,
        title: String::new(),
        performer: String::new(),
        songwriter: String::new(),
        audio_file_name: String::new(),
        audio_file_type: CueAudioFileType::Wave,
        rem_entries: BTreeMap::new(),
    };
    let mut tracks: Vec<CueTrackEntry> = Vec::new();
    let mut current_track: Option<CueTrackEntry> = None;
    let mut current_has_index_01 = false;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_number = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let (keyword, rest) = match line.split_once(char::is_whitespace) {
            Some((k, r)) => (k, r.trim()),
            None => {
                return Err(SpecError::CueSheetParseError {
                    line_number,
                    reason: format!("指令「{}」缺少参数", line),
                });
            }
        };

        match keyword {
            "REM" => {
                let Some((rem_key, rem_val_raw)) = rest.split_once(char::is_whitespace) else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "REM 指令缺少键值".to_string(),
                    });
                };
                let rem_val = parse_quoted_value(rem_val_raw, line_number)?;
                album.rem_entries.insert(rem_key.to_string(), rem_val);
            }
            "CATALOG" => {
                let valid = validate_upc_ean13(rest)?;
                album.catalog_upc = Some(valid);
            }
            "FILE" => {
                let Some(stripped) = rest.strip_prefix('"') else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "FILE 指令文件名缺少起始双引号".to_string(),
                    });
                };
                let Some((file_name, after_quote)) = stripped.split_once('"') else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "FILE 指令文件名缺少结束双引号".to_string(),
                    });
                };
                let file_type_str = after_quote.trim();
                let Some(file_type) = CueAudioFileType::from_cue_keyword(file_type_str) else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: format!("不支持的音频文件类型：{}", file_type_str),
                    });
                };
                album.audio_file_name = file_name.to_string();
                album.audio_file_type = file_type;
            }
            "TRACK" => {
                if let Some(prev) = current_track.take() {
                    if !current_has_index_01 {
                        return Err(SpecError::CueSheetParseError {
                            line_number,
                            reason: format!("音轨 {:02} 缺少必需的 INDEX 01", prev.track_number),
                        });
                    }
                    tracks.push(prev);
                }
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() != 2 || parts[1] != "AUDIO" {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "TRACK 指令仅支持「TRACK NN AUDIO」格式".to_string(),
                    });
                }
                let track_number =
                    parts[0]
                        .parse::<u8>()
                        .map_err(|_| SpecError::CueSheetParseError {
                            line_number,
                            reason: format!("音轨编号无效：{}", parts[0]),
                        })?;
                if track_number == 0 || usize::from(track_number) > MAX_RED_BOOK_TRACKS {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: format!("音轨编号超出范围（01..=99）：{}", track_number),
                    });
                }
                current_has_index_01 = false;
                current_track = Some(CueTrackEntry {
                    track_number,
                    title: String::new(),
                    performer: String::new(),
                    songwriter: String::new(),
                    isrc: None,
                    pre_gap: None,
                    index_00: None,
                    index_01: RedBookTimecode {
                        minutes: 0,
                        seconds: 0,
                        frames: 0,
                    },
                    sub_indices: BTreeMap::new(),
                });
            }
            "TITLE" => {
                let value = parse_quoted_value(rest, line_number)?;
                if let Some(track) = current_track.as_mut() {
                    track.title = value;
                } else {
                    album.title = value;
                }
            }
            "PERFORMER" => {
                let value = parse_quoted_value(rest, line_number)?;
                if let Some(track) = current_track.as_mut() {
                    track.performer = value;
                } else {
                    album.performer = value;
                }
            }
            "SONGWRITER" => {
                let value = parse_quoted_value(rest, line_number)?;
                if let Some(track) = current_track.as_mut() {
                    track.songwriter = value;
                } else {
                    album.songwriter = value;
                }
            }
            "ISRC" => {
                let Some(track) = current_track.as_mut() else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "ISRC 指令必须出现在 TRACK 段内".to_string(),
                    });
                };
                track.isrc = Some(validate_and_normalize_isrc(rest)?);
            }
            "PREGAP" => {
                let Some(track) = current_track.as_mut() else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "PREGAP 指令必须出现在 TRACK 段内".to_string(),
                    });
                };
                track.pre_gap = Some(RedBookTimecode::parse_mm_ss_ff(rest)?);
            }
            "INDEX" => {
                let Some(track) = current_track.as_mut() else {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "INDEX 指令必须出现在 TRACK 段内".to_string(),
                    });
                };
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() != 2 {
                    return Err(SpecError::CueSheetParseError {
                        line_number,
                        reason: "INDEX 指令必须包含索引编号与 MM:SS:FF 时间码".to_string(),
                    });
                }
                let index_num =
                    parts[0]
                        .parse::<u8>()
                        .map_err(|_| SpecError::CueSheetParseError {
                            line_number,
                            reason: format!("INDEX 编号无效：{}", parts[0]),
                        })?;
                let timecode = RedBookTimecode::parse_mm_ss_ff(parts[1])?;
                match index_num {
                    0 => track.index_00 = Some(timecode),
                    1 => {
                        track.index_01 = timecode;
                        current_has_index_01 = true;
                    }
                    2..=99 => {
                        track.sub_indices.insert(index_num, timecode);
                    }
                    _ => {
                        return Err(SpecError::CueSheetParseError {
                            line_number,
                            reason: format!("INDEX 编号超出范围（00..=99）：{}", index_num),
                        });
                    }
                }
            }
            other => {
                return Err(SpecError::CueSheetParseError {
                    line_number,
                    reason: format!("未识别的 CUE 指令：{}", other),
                });
            }
        }
    }

    if let Some(last) = current_track.take() {
        if !current_has_index_01 {
            return Err(SpecError::CueSheetParseError {
                line_number: text.lines().count(),
                reason: format!("音轨 {:02} 缺少必需的 INDEX 01", last.track_number),
            });
        }
        tracks.push(last);
    }

    if album.audio_file_name.is_empty() {
        return Err(SpecError::CueSheetParseError {
            line_number: 1,
            reason: "CUE Sheet 缺少必需的 FILE 指令".to_string(),
        });
    }

    Ok(CueSheetDocument { album, tracks })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfCuePoint {
    pub cue_point_id: u32,
    pub position_samples: u32,
    pub sample_length: Option<u32>,
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfCueChunkMetadata {
    pub cue_points: Vec<BwfCuePoint>,
}

fn push_riff_subchunk(out: &mut Vec<u8>, fourcc: [u8; 4], payload: &[u8]) {
    out.extend_from_slice(&fourcc);
    let size = payload.len() as u32;
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0u8);
    }
}

pub fn serialize_bwf_cue_and_adtl(metadata: &BwfCueChunkMetadata) -> Result<Vec<u8>, SpecError> {
    let mut ordered = metadata.cue_points.clone();
    ordered.sort_by_key(|p| (p.position_samples, p.cue_point_id));

    let mut cue_payload = Vec::with_capacity(4 + ordered.len() * 24);
    cue_payload.extend_from_slice(&(ordered.len() as u32).to_le_bytes());
    for pt in &ordered {
        cue_payload.extend_from_slice(&pt.cue_point_id.to_le_bytes());
        cue_payload.extend_from_slice(&pt.position_samples.to_le_bytes());
        cue_payload.extend_from_slice(b"data");
        cue_payload.extend_from_slice(&0u32.to_le_bytes());
        cue_payload.extend_from_slice(&0u32.to_le_bytes());
        cue_payload.extend_from_slice(&pt.position_samples.to_le_bytes());
    }

    let mut adtl_payload = Vec::new();
    adtl_payload.extend_from_slice(b"adtl");

    for pt in &ordered {
        if !pt.label.is_empty() {
            let mut labl = Vec::with_capacity(4 + pt.label.len() + 1);
            labl.extend_from_slice(&pt.cue_point_id.to_le_bytes());
            labl.extend_from_slice(pt.label.as_bytes());
            labl.push(0u8);
            push_riff_subchunk(&mut adtl_payload, *b"labl", &labl);
        }
        if !pt.note.is_empty() {
            let mut note = Vec::with_capacity(4 + pt.note.len() + 1);
            note.extend_from_slice(&pt.cue_point_id.to_le_bytes());
            note.extend_from_slice(pt.note.as_bytes());
            note.push(0u8);
            push_riff_subchunk(&mut adtl_payload, *b"note", &note);
        }
        if let Some(sample_len) = pt.sample_length {
            let mut ltxt = Vec::with_capacity(20);
            ltxt.extend_from_slice(&pt.cue_point_id.to_le_bytes());
            ltxt.extend_from_slice(&sample_len.to_le_bytes());
            ltxt.extend_from_slice(b"rgn ");
            ltxt.extend_from_slice(&0u16.to_le_bytes());
            ltxt.extend_from_slice(&0u16.to_le_bytes());
            ltxt.extend_from_slice(&0u16.to_le_bytes());
            ltxt.extend_from_slice(&0u16.to_le_bytes());
            push_riff_subchunk(&mut adtl_payload, *b"ltxt", &ltxt);
        }
    }

    let mut out = Vec::new();
    push_riff_subchunk(&mut out, *b"cue ", &cue_payload);
    if adtl_payload.len() > 4 {
        push_riff_subchunk(&mut out, *b"LIST", &adtl_payload);
    }
    Ok(out)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, SpecError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(SpecError::BwfChunkParseError {
            byte_offset: offset,
            reason: "数据被意外截断，无法读取 32 位整数".to_string(),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_c_string(slice: &[u8], offset: usize) -> Result<String, SpecError> {
    let trimmed = match slice.iter().position(|&b| b == 0) {
        Some(pos) => &slice[..pos],
        None => slice,
    };
    String::from_utf8(trimmed.to_vec()).map_err(|_| SpecError::BwfChunkParseError {
        byte_offset: offset,
        reason: "文本字段包含非法 UTF-8 字节序列".to_string(),
    })
}

pub fn parse_bwf_cue_and_adtl(bytes: &[u8]) -> Result<BwfCueChunkMetadata, SpecError> {
    let mut offset = 0usize;
    let mut points_map: BTreeMap<u32, BwfCuePoint> = BTreeMap::new();
    let mut found_cue_chunk = false;

    while offset < bytes.len() {
        if offset + 8 > bytes.len() {
            return Err(SpecError::BwfChunkParseError {
                byte_offset: offset,
                reason: "RIFF 块头不足 8 字节".to_string(),
            });
        }
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = read_u32_le(bytes, offset + 4)? as usize;
        let payload_start = offset + 8;
        let payload_end =
            payload_start
                .checked_add(chunk_size)
                .ok_or(SpecError::BwfChunkParseError {
                    byte_offset: offset,
                    reason: "RIFF 块长度发生整数溢出".to_string(),
                })?;
        if payload_end > bytes.len() {
            return Err(SpecError::BwfChunkParseError {
                byte_offset: offset,
                reason: "RIFF 块声明长度超出缓冲区边界".to_string(),
            });
        }
        let payload = &bytes[payload_start..payload_end];

        if chunk_id == b"cue " {
            found_cue_chunk = true;
            if payload.len() < 4 {
                return Err(SpecError::BwfChunkParseError {
                    byte_offset: payload_start,
                    reason: "cue 块长度不足 4 字节".to_string(),
                });
            }
            let count = read_u32_le(payload, 0)? as usize;
            let expected_len = 4 + count * 24;
            if payload.len() != expected_len {
                return Err(SpecError::BwfChunkParseError {
                    byte_offset: payload_start,
                    reason: format!(
                        "cue 块体长度 {} 与提示点数 {} 期望长度 {} 不一致",
                        payload.len(),
                        count,
                        expected_len
                    ),
                });
            }
            for i in 0..count {
                let base = 4 + i * 24;
                let cue_point_id = read_u32_le(payload, base)?;
                let position_samples = read_u32_le(payload, base + 4)?;
                let sample_offset = read_u32_le(payload, base + 20)?;
                if position_samples != sample_offset {
                    return Err(SpecError::BwfChunkParseError {
                        byte_offset: payload_start + base,
                        reason: "cue 点 position 与 sample_offset 不一致".to_string(),
                    });
                }
                points_map.insert(
                    cue_point_id,
                    BwfCuePoint {
                        cue_point_id,
                        position_samples,
                        sample_length: None,
                        label: String::new(),
                        note: String::new(),
                    },
                );
            }
        } else if chunk_id == b"LIST" {
            if payload.len() < 4 || &payload[0..4] != b"adtl" {
                return Err(SpecError::BwfChunkParseError {
                    byte_offset: payload_start,
                    reason: "LIST 块类型必须为 adtl".to_string(),
                });
            }
            let mut sub_off = 4usize;
            while sub_off < payload.len() {
                if sub_off + 8 > payload.len() {
                    return Err(SpecError::BwfChunkParseError {
                        byte_offset: payload_start + sub_off,
                        reason: "adtl 子块头不足 8 字节".to_string(),
                    });
                }
                let sub_id = &payload[sub_off..sub_off + 4];
                let sub_size = read_u32_le(payload, sub_off + 4)? as usize;
                let sub_start = sub_off + 8;
                let sub_end = sub_start + sub_size;
                if sub_end > payload.len() {
                    return Err(SpecError::BwfChunkParseError {
                        byte_offset: payload_start + sub_off,
                        reason: "adtl 子块长度超出 LIST 边界".to_string(),
                    });
                }
                let sub_payload = &payload[sub_start..sub_end];
                if sub_payload.len() < 4 {
                    return Err(SpecError::BwfChunkParseError {
                        byte_offset: payload_start + sub_start,
                        reason: "adtl 子块缺少 4 字节 cue 点编号".to_string(),
                    });
                }
                let cue_id = read_u32_le(sub_payload, 0)?;
                let Some(entry) = points_map.get_mut(&cue_id) else {
                    return Err(SpecError::BwfChunkParseError {
                        byte_offset: payload_start + sub_start,
                        reason: format!("adtl 子块引用了不存在的 cue 点编号 {}", cue_id),
                    });
                };
                if sub_id == b"labl" {
                    entry.label = parse_c_string(&sub_payload[4..], payload_start + sub_start + 4)?;
                } else if sub_id == b"note" {
                    entry.note = parse_c_string(&sub_payload[4..], payload_start + sub_start + 4)?;
                } else if sub_id == b"ltxt" {
                    if sub_payload.len() < 20 {
                        return Err(SpecError::BwfChunkParseError {
                            byte_offset: payload_start + sub_start,
                            reason: "ltxt 子块长度不足 20 字节".to_string(),
                        });
                    }
                    entry.sample_length = Some(read_u32_le(sub_payload, 4)?);
                }
                sub_off = sub_end + (sub_size % 2);
            }
        }

        offset = payload_end + (chunk_size % 2);
    }

    if !found_cue_chunk {
        return Err(SpecError::BwfChunkParseError {
            byte_offset: 0,
            reason: "未在二进制流中找到必需的 cue 块".to_string(),
        });
    }

    let mut cue_points: Vec<BwfCuePoint> = points_map.into_values().collect();
    cue_points.sort_by_key(|p| (p.position_samples, p.cue_point_id));
    Ok(BwfCueChunkMetadata { cue_points })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTripReport {
    pub format_name: &'static str,
    pub serialized_bytes_len: usize,
    pub verified_item_count: usize,
}

pub fn verify_cue_sheet_roundtrip(doc: &CueSheetDocument) -> Result<RoundTripReport, SpecError> {
    let first_text = serialize_cue_sheet(doc)?;
    let parsed = parse_cue_sheet(&first_text)?;
    let second_text = serialize_cue_sheet(&parsed)?;
    if first_text != second_text {
        return Err(SpecError::RoundTripMismatch {
            format_name: "CUE Sheet",
            reason: "二次序列化文本与初次序列化不一致".to_string(),
        });
    }
    let mut normalized_doc = doc.clone();
    normalized_doc.tracks.sort_by_key(|t| t.track_number);
    for track in &mut normalized_doc.tracks {
        if let Some(raw_isrc) = &track.isrc {
            track.isrc = Some(validate_and_normalize_isrc(raw_isrc)?);
        }
    }
    if parsed != normalized_doc {
        return Err(SpecError::RoundTripMismatch {
            format_name: "CUE Sheet",
            reason: "回读解析后的文档模型与源模型不一致".to_string(),
        });
    }
    Ok(RoundTripReport {
        format_name: "CUE Sheet",
        serialized_bytes_len: first_text.len(),
        verified_item_count: parsed.tracks.len(),
    })
}

pub fn verify_bwf_roundtrip(metadata: &BwfCueChunkMetadata) -> Result<RoundTripReport, SpecError> {
    let first_bytes = serialize_bwf_cue_and_adtl(metadata)?;
    let parsed = parse_bwf_cue_and_adtl(&first_bytes)?;
    let second_bytes = serialize_bwf_cue_and_adtl(&parsed)?;
    if first_bytes != second_bytes {
        return Err(SpecError::RoundTripMismatch {
            format_name: "BWF cue 块",
            reason: "二次序列化字节流与初次序列化不一致".to_string(),
        });
    }
    let mut normalized = metadata.clone();
    normalized
        .cue_points
        .sort_by_key(|p| (p.position_samples, p.cue_point_id));
    if parsed != normalized {
        return Err(SpecError::RoundTripMismatch {
            format_name: "BWF cue 块",
            reason: "回读解析后的提示点元数据与源模型不一致".to_string(),
        });
    }
    Ok(RoundTripReport {
        format_name: "BWF cue 块",
        serialized_bytes_len: first_bytes.len(),
        verified_item_count: parsed.cue_points.len(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSpecConfig {
    pub sample_rate_hz: u32,
    pub total_samples: u64,
    pub alignment_policy: SectorAlignmentPolicy,
    pub enforce_red_book_min_track_duration: bool,
    pub allow_region_overlap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineExportSpecInput {
    pub album: CueSheetAlbumMetadata,
    pub markers: Vec<TimelineMarker>,
    pub regions: Vec<TimelineRegion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineExportSpecBundle {
    pub index: TimelineIndex,
    pub cue_sheet: CueSheetDocument,
    pub cue_sheet_text: String,
    pub cue_sheet_roundtrip: RoundTripReport,
    pub bwf_metadata: BwfCueChunkMetadata,
    pub bwf_chunks_bytes: Vec<u8>,
    pub bwf_roundtrip: RoundTripReport,
    pub diagnostics: Vec<ExportDiagnostic>,
}

fn to_bwf_u32(entity_id: u32, value: u64) -> Result<u32, SpecError> {
    u32::try_from(value).map_err(|_| SpecError::BwfSampleOffsetOverflow {
        entity_id,
        sample_value: value,
    })
}

pub fn build_and_verify_export_spec(
    input: &TimelineExportSpecInput,
    config: &ExportSpecConfig,
) -> Result<TimelineExportSpecBundle, SpecError> {
    if config.sample_rate_hz == 0 {
        return Err(SpecError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if config.sample_rate_hz != CD_SAMPLE_RATE_HZ {
        return Err(SpecError::UnsupportedCdSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }

    let index = build_timeline_index(
        &input.markers,
        &input.regions,
        config.total_samples,
        config.allow_region_overlap,
    )?;

    if index.regions_ordered.len() > MAX_RED_BOOK_TRACKS {
        return Err(SpecError::TooManyTracks {
            track_count: index.regions_ordered.len(),
            max_tracks: MAX_RED_BOOK_TRACKS,
        });
    }

    let mut diagnostics = Vec::new();
    let mut tracks = Vec::with_capacity(index.regions_ordered.len());

    let mut album = input.album.clone();
    if let Some(raw_upc) = &album.catalog_upc {
        album.catalog_upc = Some(validate_upc_ean13(raw_upc)?);
    }

    for (idx, region) in index.regions_ordered.iter().enumerate() {
        let track_number = (idx + 1) as u8;
        let start_align =
            align_samples_to_cd_sector(region.id, region.start_samples, config.alignment_policy)?;
        let end_align =
            align_samples_to_cd_sector(region.id, region.end_samples, config.alignment_policy)?;

        if start_align.delta_samples != 0 {
            diagnostics.push(ExportDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "SECTOR_START_SNAPPED",
                message: format!(
                    "音轨 {:02}（区间 {}）起点已对齐至 75fps 扇区边界，偏移 {} 采样",
                    track_number, region.id, start_align.delta_samples
                ),
            });
        }
        if end_align.delta_samples != 0 {
            diagnostics.push(ExportDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "SECTOR_END_SNAPPED",
                message: format!(
                    "音轨 {:02}（区间 {}）终点已对齐至 75fps 扇区边界，偏移 {} 采样",
                    track_number, region.id, end_align.delta_samples
                ),
            });
        }

        let track_frames = end_align.cd_frames.saturating_sub(start_align.cd_frames);
        if config.enforce_red_book_min_track_duration && track_frames < MIN_RED_BOOK_TRACK_FRAMES {
            return Err(SpecError::TrackShorterThanRedBookMinimum {
                track_number,
                region_id: region.id,
                actual_frames: track_frames,
                min_frames: MIN_RED_BOOK_TRACK_FRAMES,
            });
        }

        let index_01 = RedBookTimecode::from_cd_frames(start_align.cd_frames)?;
        let (pre_gap, index_00) = if region.pre_gap_samples > 0 {
            let pre_align = align_samples_to_cd_sector(
                region.id,
                region.pre_gap_samples,
                config.alignment_policy,
            )?;
            let pre_tc = RedBookTimecode::from_cd_frames(pre_align.cd_frames)?;
            if start_align.cd_frames >= pre_align.cd_frames && track_number > 1 {
                let idx00_tc =
                    RedBookTimecode::from_cd_frames(start_align.cd_frames - pre_align.cd_frames)?;
                (None, Some(idx00_tc))
            } else {
                (Some(pre_tc), None)
            }
        } else {
            (None, None)
        };

        let mut sub_indices = BTreeMap::new();
        for (sub_i, &sub_sample) in region.index_points_samples.iter().enumerate() {
            let sub_align =
                align_samples_to_cd_sector(region.id, sub_sample, config.alignment_policy)?;
            let sub_num = (sub_i + 2) as u8;
            sub_indices.insert(
                sub_num,
                RedBookTimecode::from_cd_frames(sub_align.cd_frames)?,
            );
        }

        tracks.push(CueTrackEntry {
            track_number,
            title: region.title.clone(),
            performer: region.performer.clone(),
            songwriter: region.songwriter.clone(),
            isrc: region.isrc.clone(),
            pre_gap,
            index_00,
            index_01,
            sub_indices,
        });
    }

    let total_frames = config.total_samples / CD_SAMPLES_PER_FRAME;
    if total_frames > MAX_RED_BOOK_TOTAL_FRAMES {
        return Err(SpecError::TotalDiscDurationExceeded {
            actual_frames: total_frames,
            max_frames: MAX_RED_BOOK_TOTAL_FRAMES,
        });
    }
    if total_frames > STANDARD_CD_WARNING_FRAMES {
        diagnostics.push(ExportDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "DISC_OVER_80_MINUTES",
            message: format!(
                "总时长为 {} 帧，已超过标准 80 分钟 CD 容量（{} 帧）",
                total_frames, STANDARD_CD_WARNING_FRAMES
            ),
        });
    }

    let cue_sheet = CueSheetDocument { album, tracks };
    let cue_sheet_text = serialize_cue_sheet(&cue_sheet)?;
    let cue_sheet_roundtrip = verify_cue_sheet_roundtrip(&cue_sheet)?;

    let mut bwf_points = Vec::new();
    let mut next_bwf_id = 1u32;

    for bucket in index.markers_by_position.values() {
        for marker in bucket {
            let pos_u32 = to_bwf_u32(marker.id, marker.position_samples)?;
            bwf_points.push(BwfCuePoint {
                cue_point_id: next_bwf_id,
                position_samples: pos_u32,
                sample_length: None,
                label: marker.name.clone(),
                note: marker.comment.clone(),
            });
            next_bwf_id = next_bwf_id.saturating_add(1);
        }
    }

    for region in &index.regions_ordered {
        let start_u32 = to_bwf_u32(region.id, region.start_samples)?;
        let len_u32 = to_bwf_u32(region.id, region.end_samples - region.start_samples)?;
        bwf_points.push(BwfCuePoint {
            cue_point_id: next_bwf_id,
            position_samples: start_u32,
            sample_length: Some(len_u32),
            label: region.title.clone(),
            note: region.comment.clone(),
        });
        next_bwf_id = next_bwf_id.saturating_add(1);
    }

    let bwf_metadata = BwfCueChunkMetadata {
        cue_points: bwf_points,
    };
    let bwf_chunks_bytes = serialize_bwf_cue_and_adtl(&bwf_metadata)?;
    let bwf_roundtrip = verify_bwf_roundtrip(&bwf_metadata)?;

    diagnostics.push(ExportDiagnostic {
        severity: DiagnosticSeverity::Info,
        code: "EXPORT_SPEC_VERIFIED",
        message: format!(
            "已完成 {} 条音轨与 {} 个 BWF 提示点的规范导出及回读校验",
            cue_sheet.tracks.len(),
            bwf_metadata.cue_points.len()
        ),
    });

    Ok(TimelineExportSpecBundle {
        index,
        cue_sheet,
        cue_sheet_text,
        cue_sheet_roundtrip,
        bwf_metadata,
        bwf_chunks_bytes,
        bwf_roundtrip,
        diagnostics,
    })
}
