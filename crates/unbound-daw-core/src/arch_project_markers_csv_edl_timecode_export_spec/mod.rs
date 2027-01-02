use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerExportError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyProjectTitle,
    DuplicateMarkerId {
        marker_id: u64,
    },
    EmptyMarkerName {
        marker_id: u64,
    },
    InvalidMarkerRange {
        marker_id: u64,
        start_sample: u64,
        end_sample: u64,
    },
    MissingRangeEndSample {
        marker_id: u64,
    },
    MarkerNotFound {
        marker_id: u64,
    },
    InvalidTimecodeFormat {
        raw: String,
    },
    TimecodeComponentOutOfRange {
        component: &'static str,
        value: u32,
    },
    DroppedFrameInvalid {
        hours: u32,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    FrameOverflow,
    SampleOverflow,
    InvalidCsvDelimiter,
    EmptyCsvColumns,
    EmptyEdlReelName,
    EdlTitleTooLong {
        length: usize,
        limit: usize,
    },
    EdlReelTooLong {
        length: usize,
        limit: usize,
    },
    EdlEventLimitExceeded {
        count: usize,
        limit: usize,
    },
    InvalidLineEndingInStrictField {
        field: &'static str,
    },
    EmptyExportSet,
}

impl MarkerExportError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率超出允许范围（8000 至 384000 赫兹）：{}",
                    sample_rate_hz
                )
            }
            Self::EmptyProjectTitle => "工程导出标题不能为空".to_string(),
            Self::DuplicateMarkerId { marker_id } => {
                format!("标记点编号重复：{}", marker_id)
            }
            Self::EmptyMarkerName { marker_id } => {
                format!("标记点 {} 的名称不能为空", marker_id)
            }
            Self::InvalidMarkerRange {
                marker_id,
                start_sample,
                end_sample,
            } => {
                format!(
                    "标记点 {} 的结束采样点 {} 早于起始采样点 {}",
                    marker_id, end_sample, start_sample
                )
            }
            Self::MissingRangeEndSample { marker_id } => {
                format!("区间标记点 {} 缺少结束采样点", marker_id)
            }
            Self::MarkerNotFound { marker_id } => {
                format!("未找到标记点编号：{}", marker_id)
            }
            Self::InvalidTimecodeFormat { raw } => {
                format!("时间码格式无效：{}", raw)
            }
            Self::TimecodeComponentOutOfRange { component, value } => {
                format!("时间码分量 {} 超出有效范围：{}", component, value)
            }
            Self::DroppedFrameInvalid {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                format!(
                    "丢帧时间码命中已被跳过的帧号：{:02}:{:02}:{:02};{:02}",
                    hours, minutes, seconds, frames
                )
            }
            Self::FrameOverflow => "帧号换算发生整数溢出".to_string(),
            Self::SampleOverflow => "采样点换算发生整数溢出".to_string(),
            Self::InvalidCsvDelimiter => "CSV 分隔符不能为换行符、回车符或双引号".to_string(),
            Self::EmptyCsvColumns => "CSV 导出列清单不能为空".to_string(),
            Self::EmptyEdlReelName => "EDL 磁带卷名不能为空".to_string(),
            Self::EdlTitleTooLong { length, limit } => {
                format!("EDL 标题长度 {} 超出上限 {}", length, limit)
            }
            Self::EdlReelTooLong { length, limit } => {
                format!("EDL 磁带卷名长度 {} 超出上限 {}", length, limit)
            }
            Self::EdlEventLimitExceeded { count, limit } => {
                format!("EDL 事件数量 {} 超出上限 {}", count, limit)
            }
            Self::InvalidLineEndingInStrictField { field } => {
                format!("严格模式下字段 {} 禁止包含换行符", field)
            }
            Self::EmptyExportSet => "工程标记点集合为空，无法执行严格导出".to_string(),
        }
    }
}

impl fmt::Display for MarkerExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MarkerExportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Ndf,
    Fps29_97Df,
    Fps30,
    Fps48,
    Fps50,
    Fps59_94Ndf,
    Fps59_94Df,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn rational_fps(self) -> (u128, u128) {
        match self {
            Self::Fps23_976 => (24000, 1001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97Ndf | Self::Fps29_97Df => (30000, 1001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps59_94Ndf | Self::Fps59_94Df => (60000, 1001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Ndf | Self::Fps29_97Df | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps59_94Ndf | Self::Fps59_94Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Df | Self::Fps59_94Df)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps29_97Df => 2,
            Self::Fps59_94Df => 4,
            _ => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976 NDF",
            Self::Fps24 => "24 NDF",
            Self::Fps25 => "25 NDF",
            Self::Fps29_97Ndf => "29.97 NDF",
            Self::Fps29_97Df => "29.97 DF",
            Self::Fps30 => "30 NDF",
            Self::Fps48 => "48 NDF",
            Self::Fps50 => "50 NDF",
            Self::Fps59_94Ndf => "59.94 NDF",
            Self::Fps59_94Df => "59.94 DF",
            Self::Fps60 => "60 NDF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRoundingMode {
    Floor,
    NearestHalfUp,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub fn sample_to_frame(
    sample_position: u64,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
    rounding: SampleRoundingMode,
) -> Result<u64, MarkerExportError> {
    if !(8000..=384_000).contains(&sample_rate_hz) {
        return Err(MarkerExportError::InvalidSampleRate { sample_rate_hz });
    }
    let (fps_num, fps_den) = frame_rate.rational_fps();
    let numer = u128::from(sample_position)
        .checked_mul(fps_num)
        .ok_or(MarkerExportError::FrameOverflow)?;
    let denom = u128::from(sample_rate_hz)
        .checked_mul(fps_den)
        .ok_or(MarkerExportError::FrameOverflow)?;
    let quotient = numer / denom;
    let remainder = numer % denom;
    let rounded = match rounding {
        SampleRoundingMode::Floor => quotient,
        SampleRoundingMode::NearestHalfUp => {
            if remainder.saturating_mul(2) >= denom {
                quotient.saturating_add(1)
            } else {
                quotient
            }
        }
        SampleRoundingMode::Ceil => {
            if remainder > 0 {
                quotient.saturating_add(1)
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| MarkerExportError::FrameOverflow)
}

pub fn frame_to_sample(
    frame_position: u64,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
    rounding: SampleRoundingMode,
) -> Result<u64, MarkerExportError> {
    if !(8000..=384_000).contains(&sample_rate_hz) {
        return Err(MarkerExportError::InvalidSampleRate { sample_rate_hz });
    }
    let (fps_num, fps_den) = frame_rate.rational_fps();
    let numer = u128::from(frame_position)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(fps_den))
        .ok_or(MarkerExportError::SampleOverflow)?;
    let denom = fps_num;
    let quotient = numer / denom;
    let remainder = numer % denom;
    let rounded = match rounding {
        SampleRoundingMode::Floor => quotient,
        SampleRoundingMode::NearestHalfUp => {
            if remainder.saturating_mul(2) >= denom {
                quotient.saturating_add(1)
            } else {
                quotient
            }
        }
        SampleRoundingMode::Ceil => {
            if remainder > 0 {
                quotient.saturating_add(1)
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| MarkerExportError::SampleOverflow)
}

pub fn frames_to_timecode(
    total_frames: u64,
    frame_rate: TimecodeFrameRate,
) -> Result<SmpteTimecode, MarkerExportError> {
    let nominal = frame_rate.nominal_fps();
    let drop_count = frame_rate.drop_frames_per_minute();
    if drop_count == 0 {
        let frames_per_hour = nominal
            .checked_mul(3600)
            .ok_or(MarkerExportError::FrameOverflow)?;
        let frames_per_minute = nominal
            .checked_mul(60)
            .ok_or(MarkerExportError::FrameOverflow)?;
        let hours_u64 = total_frames / frames_per_hour;
        let rem_after_hour = total_frames % frames_per_hour;
        let minutes_u64 = rem_after_hour / frames_per_minute;
        let rem_after_min = rem_after_hour % frames_per_minute;
        let seconds_u64 = rem_after_min / nominal;
        let frames_u64 = rem_after_min % nominal;
        let hours = u32::try_from(hours_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
        let minutes = u8::try_from(minutes_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
        let seconds = u8::try_from(seconds_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
        let frames = u8::try_from(frames_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
        return Ok(SmpteTimecode {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: false,
        });
    }
    let frames_per_min = nominal * 60;
    let frames_per_10_min = frames_per_min * 10 - drop_count * 9;
    let frames_per_dropped_min = frames_per_min - drop_count;
    let ten_min_blocks = total_frames / frames_per_10_min;
    let rem_in_10_min = total_frames % frames_per_10_min;
    let adjusted_frames = if rem_in_10_min < drop_count {
        total_frames + drop_count * 9 * ten_min_blocks
    } else {
        let extra_min = (rem_in_10_min - drop_count) / frames_per_dropped_min;
        total_frames + drop_count * 9 * ten_min_blocks + drop_count * extra_min
    };
    let frames_per_hour = nominal * 3600;
    let hours_u64 = adjusted_frames / frames_per_hour;
    let rem_after_hour = adjusted_frames % frames_per_hour;
    let minutes_u64 = rem_after_hour / frames_per_min;
    let rem_after_min = rem_after_hour % frames_per_min;
    let seconds_u64 = rem_after_min / nominal;
    let frames_u64 = rem_after_min % nominal;
    let hours = u32::try_from(hours_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
    let minutes = u8::try_from(minutes_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
    let seconds = u8::try_from(seconds_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
    let frames = u8::try_from(frames_u64).map_err(|_| MarkerExportError::FrameOverflow)?;
    Ok(SmpteTimecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame: true,
    })
}

pub fn timecode_to_frames(
    tc: SmpteTimecode,
    frame_rate: TimecodeFrameRate,
) -> Result<u64, MarkerExportError> {
    let nominal = frame_rate.nominal_fps();
    if tc.minutes >= 60 {
        return Err(MarkerExportError::TimecodeComponentOutOfRange {
            component: "分钟",
            value: u32::from(tc.minutes),
        });
    }
    if tc.seconds >= 60 {
        return Err(MarkerExportError::TimecodeComponentOutOfRange {
            component: "秒",
            value: u32::from(tc.seconds),
        });
    }
    if u64::from(tc.frames) >= nominal {
        return Err(MarkerExportError::TimecodeComponentOutOfRange {
            component: "帧",
            value: u32::from(tc.frames),
        });
    }
    let drop_count = frame_rate.drop_frames_per_minute();
    if drop_count > 0
        && tc.seconds == 0
        && tc.minutes % 10 != 0
        && u64::from(tc.frames) < drop_count
    {
        return Err(MarkerExportError::DroppedFrameInvalid {
            hours: tc.hours,
            minutes: tc.minutes,
            seconds: tc.seconds,
            frames: tc.frames,
        });
    }
    let total_minutes = u64::from(tc.hours)
        .checked_mul(60)
        .and_then(|v| v.checked_add(u64::from(tc.minutes)))
        .ok_or(MarkerExportError::FrameOverflow)?;
    let linear_frames = total_minutes
        .checked_mul(60)
        .and_then(|v| v.checked_add(u64::from(tc.seconds)))
        .and_then(|v| v.checked_mul(nominal))
        .and_then(|v| v.checked_add(u64::from(tc.frames)))
        .ok_or(MarkerExportError::FrameOverflow)?;
    if drop_count == 0 {
        return Ok(linear_frames);
    }
    let dropped_minutes = total_minutes - total_minutes / 10;
    let total_dropped = dropped_minutes
        .checked_mul(drop_count)
        .ok_or(MarkerExportError::FrameOverflow)?;
    linear_frames
        .checked_sub(total_dropped)
        .ok_or(MarkerExportError::FrameOverflow)
}

pub fn parse_timecode(
    raw: &str,
    frame_rate: TimecodeFrameRate,
) -> Result<SmpteTimecode, MarkerExportError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 11 {
        return Err(MarkerExportError::InvalidTimecodeFormat {
            raw: trimmed.to_string(),
        });
    }
    let parts_colon: Vec<&str> = trimmed.split([':', ';']).collect();
    if parts_colon.len() != 4 {
        return Err(MarkerExportError::InvalidTimecodeFormat {
            raw: trimmed.to_string(),
        });
    }
    let hours =
        parts_colon[0]
            .parse::<u32>()
            .map_err(|_| MarkerExportError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            })?;
    let minutes =
        parts_colon[1]
            .parse::<u8>()
            .map_err(|_| MarkerExportError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            })?;
    let seconds =
        parts_colon[2]
            .parse::<u8>()
            .map_err(|_| MarkerExportError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            })?;
    let frames =
        parts_colon[3]
            .parse::<u8>()
            .map_err(|_| MarkerExportError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            })?;
    let drop_frame = frame_rate.is_drop_frame() || trimmed.contains(';');
    let tc = SmpteTimecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame,
    };
    let _ = timecode_to_frames(tc, frame_rate)?;
    Ok(SmpteTimecode {
        drop_frame: frame_rate.is_drop_frame(),
        ..tc
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Locator,
    Range,
    Cue,
    Chapter,
    Lyric,
    TempoSync,
    ReviewNote,
}

impl MarkerKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Locator => "LOCATOR",
            Self::Range => "RANGE",
            Self::Cue => "CUE",
            Self::Chapter => "CHAPTER",
            Self::Lyric => "LYRIC",
            Self::TempoSync => "TEMPO_SYNC",
            Self::ReviewNote => "REVIEW_NOTE",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locator => "定位点",
            Self::Range => "区间",
            Self::Cue => "提示点",
            Self::Chapter => "章节",
            Self::Lyric => "歌词",
            Self::TempoSync => "速度同步",
            Self::ReviewNote => "审阅批注",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerColorTag {
    Blue,
    Green,
    Yellow,
    Red,
    Purple,
    Cyan,
    Orange,
    White,
}

impl MarkerColorTag {
    pub fn edl_resolve_name(self) -> &'static str {
        match self {
            Self::Blue => "ResolveColorBlue",
            Self::Green => "ResolveColorGreen",
            Self::Yellow => "ResolveColorYellow",
            Self::Red => "ResolveColorRed",
            Self::Purple => "ResolveColorPurple",
            Self::Cyan => "ResolveColorCyan",
            Self::Orange => "ResolveColorOrange",
            Self::White => "ResolveColorWhite",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Blue => "蓝色",
            Self::Green => "绿色",
            Self::Yellow => "黄色",
            Self::Red => "红色",
            Self::Purple => "紫色",
            Self::Cyan => "青色",
            Self::Orange => "橙色",
            Self::White => "白色",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMarker {
    pub id: u64,
    pub name: String,
    pub note: String,
    pub kind: MarkerKind,
    pub color: MarkerColorTag,
    pub start_sample: u64,
    pub end_sample: Option<u64>,
    pub track_label: String,
    pub tags: BTreeSet<String>,
}

impl ProjectMarker {
    pub fn point(id: u64, name: &str, start_sample: u64) -> Self {
        Self {
            id,
            name: name.to_string(),
            note: String::new(),
            kind: MarkerKind::Locator,
            color: MarkerColorTag::Blue,
            start_sample,
            end_sample: None,
            track_label: "Master".to_string(),
            tags: BTreeSet::new(),
        }
    }

    pub fn range(id: u64, name: &str, start_sample: u64, end_sample: u64) -> Self {
        Self {
            id,
            name: name.to_string(),
            note: String::new(),
            kind: MarkerKind::Range,
            color: MarkerColorTag::Green,
            start_sample,
            end_sample: Some(end_sample),
            track_label: "Master".to_string(),
            tags: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), MarkerExportError> {
        if self.name.trim().is_empty() {
            return Err(MarkerExportError::EmptyMarkerName { marker_id: self.id });
        }
        if self.kind == MarkerKind::Range && self.end_sample.is_none() {
            return Err(MarkerExportError::MissingRangeEndSample { marker_id: self.id });
        }
        if let Some(end_sample) = self.end_sample
            && end_sample < self.start_sample
        {
            return Err(MarkerExportError::InvalidMarkerRange {
                marker_id: self.id,
                start_sample: self.start_sample,
                end_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerExportSet {
    title: String,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
    session_start_frame: u64,
    rounding: SampleRoundingMode,
    markers: BTreeMap<u64, ProjectMarker>,
}

impl MarkerExportSet {
    pub fn new(
        title: &str,
        sample_rate_hz: u32,
        frame_rate: TimecodeFrameRate,
        session_start_frame: u64,
    ) -> Result<Self, MarkerExportError> {
        if title.trim().is_empty() {
            return Err(MarkerExportError::EmptyProjectTitle);
        }
        if !(8000..=384_000).contains(&sample_rate_hz) {
            return Err(MarkerExportError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            title: title.trim().to_string(),
            sample_rate_hz,
            frame_rate,
            session_start_frame,
            rounding: SampleRoundingMode::NearestHalfUp,
            markers: BTreeMap::new(),
        })
    }

    pub fn with_rounding(mut self, rounding: SampleRoundingMode) -> Self {
        self.rounding = rounding;
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn frame_rate(&self) -> TimecodeFrameRate {
        self.frame_rate
    }

    pub fn session_start_frame(&self) -> u64 {
        self.session_start_frame
    }

    pub fn rounding(&self) -> SampleRoundingMode {
        self.rounding
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn insert_marker(&mut self, marker: ProjectMarker) -> Result<(), MarkerExportError> {
        marker.validate()?;
        if self.markers.contains_key(&marker.id) {
            return Err(MarkerExportError::DuplicateMarkerId {
                marker_id: marker.id,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn remove_marker(&mut self, marker_id: u64) -> Result<ProjectMarker, MarkerExportError> {
        self.markers
            .remove(&marker_id)
            .ok_or(MarkerExportError::MarkerNotFound { marker_id })
    }

    pub fn get_marker(&self, marker_id: u64) -> Option<&ProjectMarker> {
        self.markers.get(&marker_id)
    }

    pub fn resolved_markers(&self) -> Result<Vec<ResolvedMarkerEntry>, MarkerExportError> {
        let mut entries = Vec::with_capacity(self.markers.len());
        for marker in self.markers.values() {
            let start_rel_frame = sample_to_frame(
                marker.start_sample,
                self.sample_rate_hz,
                self.frame_rate,
                self.rounding,
            )?;
            let start_abs_frame = self
                .session_start_frame
                .checked_add(start_rel_frame)
                .ok_or(MarkerExportError::FrameOverflow)?;
            let start_tc = frames_to_timecode(start_abs_frame, self.frame_rate)?;
            let quantized_start_sample = frame_to_sample(
                start_rel_frame,
                self.sample_rate_hz,
                self.frame_rate,
                SampleRoundingMode::NearestHalfUp,
            )?;
            let start_drift_samples = if marker.start_sample >= quantized_start_sample {
                match i64::try_from(marker.start_sample - quantized_start_sample) {
                    Ok(v) => v,
                    Err(_) => i64::MAX,
                }
            } else {
                match i64::try_from(quantized_start_sample - marker.start_sample) {
                    Ok(v) => -v,
                    Err(_) => -i64::MAX,
                }
            };

            let (end_abs_frame, end_tc, duration_frames) =
                if let Some(end_sample) = marker.end_sample {
                    let end_rel_frame = sample_to_frame(
                        end_sample,
                        self.sample_rate_hz,
                        self.frame_rate,
                        self.rounding,
                    )?;
                    let abs_end = self
                        .session_start_frame
                        .checked_add(end_rel_frame)
                        .ok_or(MarkerExportError::FrameOverflow)?;
                    let clamped_end = if abs_end < start_abs_frame {
                        start_abs_frame
                    } else {
                        abs_end
                    };
                    let tc_end = frames_to_timecode(clamped_end, self.frame_rate)?;
                    (
                        Some(clamped_end),
                        Some(tc_end),
                        clamped_end - start_abs_frame,
                    )
                } else {
                    (None, None, 0)
                };

            entries.push(ResolvedMarkerEntry {
                marker: marker.clone(),
                start_abs_frame,
                end_abs_frame,
                duration_frames,
                start_tc,
                end_tc,
                start_drift_samples,
            });
        }
        entries.sort_by(|a, b| {
            a.start_abs_frame
                .cmp(&b.start_abs_frame)
                .then_with(|| a.marker.start_sample.cmp(&b.marker.start_sample))
                .then_with(|| a.marker.id.cmp(&b.marker.id))
        });
        Ok(entries)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMarkerEntry {
    pub marker: ProjectMarker,
    pub start_abs_frame: u64,
    pub end_abs_frame: Option<u64>,
    pub duration_frames: u64,
    pub start_tc: SmpteTimecode,
    pub end_tc: Option<SmpteTimecode>,
    pub start_drift_samples: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvDialect {
    StandardRfc4180,
    ProToolsStyle,
    ReaperStyle,
    DaVinciResolveStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CsvColumn {
    Id,
    Name,
    Kind,
    Color,
    StartTimecode,
    EndTimecode,
    DurationFrames,
    StartFrame,
    EndFrame,
    StartSample,
    EndSample,
    TrackLabel,
    Note,
    Tags,
}

impl CsvColumn {
    pub fn header_for_dialect(self, dialect: CsvDialect) -> &'static str {
        match (dialect, self) {
            (CsvDialect::ProToolsStyle, Self::Id) => "#",
            (CsvDialect::ProToolsStyle, Self::Name) => "NAME",
            (CsvDialect::ProToolsStyle, Self::StartTimecode) => "LOCATION",
            (CsvDialect::ProToolsStyle, Self::EndTimecode) => "END",
            (CsvDialect::ProToolsStyle, Self::Note) => "COMMENTS",
            (CsvDialect::ReaperStyle, Self::Id) => "#",
            (CsvDialect::ReaperStyle, Self::Name) => "Name",
            (CsvDialect::ReaperStyle, Self::StartTimecode) => "Start",
            (CsvDialect::ReaperStyle, Self::EndTimecode) => "End",
            (CsvDialect::ReaperStyle, Self::Color) => "Color",
            (CsvDialect::DaVinciResolveStyle, Self::Id) => "Index",
            (CsvDialect::DaVinciResolveStyle, Self::Name) => "Name",
            (CsvDialect::DaVinciResolveStyle, Self::StartTimecode) => "Timecode In",
            (CsvDialect::DaVinciResolveStyle, Self::EndTimecode) => "Timecode Out",
            (CsvDialect::DaVinciResolveStyle, Self::Color) => "Color",
            (CsvDialect::DaVinciResolveStyle, Self::Note) => "Notes",
            (_, Self::Id) => "id",
            (_, Self::Name) => "name",
            (_, Self::Kind) => "kind",
            (_, Self::Color) => "color",
            (_, Self::StartTimecode) => "start_timecode",
            (_, Self::EndTimecode) => "end_timecode",
            (_, Self::DurationFrames) => "duration_frames",
            (_, Self::StartFrame) => "start_frame",
            (_, Self::EndFrame) => "end_frame",
            (_, Self::StartSample) => "start_sample",
            (_, Self::EndSample) => "end_sample",
            (_, Self::TrackLabel) => "track_label",
            (_, Self::Note) => "note",
            (_, Self::Tags) => "tags",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvExportOptions {
    pub dialect: CsvDialect,
    pub delimiter: char,
    pub line_ending: LineEnding,
    pub include_header: bool,
    pub include_utf8_bom: bool,
    pub quote_all: bool,
    pub sanitize_formulas: bool,
    pub reject_empty: bool,
    pub columns: Vec<CsvColumn>,
}

impl Default for CsvExportOptions {
    fn default() -> Self {
        Self {
            dialect: CsvDialect::StandardRfc4180,
            delimiter: ',',
            line_ending: LineEnding::Lf,
            include_header: true,
            include_utf8_bom: false,
            quote_all: false,
            sanitize_formulas: true,
            reject_empty: false,
            columns: vec![
                CsvColumn::Id,
                CsvColumn::Name,
                CsvColumn::Kind,
                CsvColumn::Color,
                CsvColumn::StartTimecode,
                CsvColumn::EndTimecode,
                CsvColumn::DurationFrames,
                CsvColumn::StartFrame,
                CsvColumn::EndFrame,
                CsvColumn::StartSample,
                CsvColumn::EndSample,
                CsvColumn::TrackLabel,
                CsvColumn::Note,
                CsvColumn::Tags,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlExportOptions {
    pub reel_name: String,
    pub channel_tag: String,
    pub transition_tag: String,
    pub line_ending: LineEnding,
    pub include_locator_comments: bool,
    pub include_note_comments: bool,
    pub include_kind_comments: bool,
    pub strict_cmx_limits: bool,
    pub reject_empty: bool,
    pub max_title_chars: usize,
    pub max_reel_chars: usize,
    pub max_events: usize,
}

impl Default for EdlExportOptions {
    fn default() -> Self {
        Self {
            reel_name: "AX".to_string(),
            channel_tag: "V".to_string(),
            transition_tag: "C".to_string(),
            line_ending: LineEnding::Lf,
            include_locator_comments: true,
            include_note_comments: true,
            include_kind_comments: true,
            strict_cmx_limits: false,
            reject_empty: false,
            max_title_chars: 64,
            max_reel_chars: 8,
            max_events: 999,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportArtifact {
    pub content: String,
    pub record_count: usize,
    pub warning_count: usize,
    pub checksum_fnv1a64: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportAuditReport {
    pub marker_count: usize,
    pub range_count: usize,
    pub frame_collision_count: usize,
    pub max_abs_drift_samples: u64,
    pub frame_collision_groups: BTreeMap<u64, Vec<u64>>,
    pub warnings: Vec<String>,
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn sanitize_csv_formula(input: &str) -> (String, bool) {
    if let Some(first) = input.chars().next()
        && matches!(first, '=' | '+' | '-' | '@' | '\t' | '\r')
    {
        let mut out = String::with_capacity(input.len() + 1);
        out.push('\'');
        out.push_str(input);
        return (out, true);
    }
    (input.to_string(), false)
}

fn format_csv_cell(raw: &str, delimiter: char, quote_all: bool) -> String {
    let needs_quote = quote_all
        || raw.contains(delimiter)
        || raw.contains('"')
        || raw.contains('\n')
        || raw.contains('\r');
    if !needs_quote {
        return raw.to_string();
    }
    let mut escaped = String::with_capacity(raw.len() + 2);
    escaped.push('"');
    for ch in raw.chars() {
        if ch == '"' {
            escaped.push('"');
        }
        escaped.push(ch);
    }
    escaped.push('"');
    escaped
}

fn format_marker_column(entry: &ResolvedMarkerEntry, column: CsvColumn) -> String {
    match column {
        CsvColumn::Id => entry.marker.id.to_string(),
        CsvColumn::Name => entry.marker.name.clone(),
        CsvColumn::Kind => entry.marker.kind.as_code().to_string(),
        CsvColumn::Color => entry.marker.color.edl_resolve_name().to_string(),
        CsvColumn::StartTimecode => entry.start_tc.to_string(),
        CsvColumn::EndTimecode => match entry.end_tc {
            Some(tc) => tc.to_string(),
            None => String::new(),
        },
        CsvColumn::DurationFrames => entry.duration_frames.to_string(),
        CsvColumn::StartFrame => entry.start_abs_frame.to_string(),
        CsvColumn::EndFrame => match entry.end_abs_frame {
            Some(frame) => frame.to_string(),
            None => String::new(),
        },
        CsvColumn::StartSample => entry.marker.start_sample.to_string(),
        CsvColumn::EndSample => match entry.marker.end_sample {
            Some(sample) => sample.to_string(),
            None => String::new(),
        },
        CsvColumn::TrackLabel => entry.marker.track_label.clone(),
        CsvColumn::Note => entry.marker.note.clone(),
        CsvColumn::Tags => {
            let mut joined = String::new();
            for (idx, tag) in entry.marker.tags.iter().enumerate() {
                if idx > 0 {
                    joined.push('|');
                }
                joined.push_str(tag);
            }
            joined
        }
    }
}

pub fn export_markers_csv(
    export_set: &MarkerExportSet,
    options: &CsvExportOptions,
) -> Result<ExportArtifact, MarkerExportError> {
    if matches!(options.delimiter, '\n' | '\r' | '"') {
        return Err(MarkerExportError::InvalidCsvDelimiter);
    }
    if options.columns.is_empty() {
        return Err(MarkerExportError::EmptyCsvColumns);
    }
    if options.reject_empty && export_set.marker_count() == 0 {
        return Err(MarkerExportError::EmptyExportSet);
    }
    let resolved = export_set.resolved_markers()?;
    let mut warnings = Vec::new();
    let mut out = String::new();
    if options.include_utf8_bom {
        out.push('\u{feff}');
    }
    let eol = options.line_ending.as_str();
    if options.include_header {
        for (idx, col) in options.columns.iter().enumerate() {
            if idx > 0 {
                out.push(options.delimiter);
            }
            let header = col.header_for_dialect(options.dialect);
            out.push_str(&format_csv_cell(
                header,
                options.delimiter,
                options.quote_all,
            ));
        }
        out.push_str(eol);
    }
    for entry in &resolved {
        for (idx, col) in options.columns.iter().enumerate() {
            if idx > 0 {
                out.push(options.delimiter);
            }
            let mut value = format_marker_column(entry, *col);
            if options.sanitize_formulas
                && matches!(
                    col,
                    CsvColumn::Name | CsvColumn::TrackLabel | CsvColumn::Note | CsvColumn::Tags
                )
            {
                let (sanitized, modified) = sanitize_csv_formula(&value);
                if modified {
                    warnings.push(format!(
                        "标记点 {} 的 CSV 字段已执行公式注入转义",
                        entry.marker.id
                    ));
                }
                value = sanitized;
            }
            out.push_str(&format_csv_cell(
                &value,
                options.delimiter,
                options.quote_all,
            ));
        }
        out.push_str(eol);
    }
    let checksum_fnv1a64 = fnv1a64(out.as_bytes());
    let warning_count = warnings.len();
    Ok(ExportArtifact {
        content: out,
        record_count: resolved.len(),
        warning_count,
        checksum_fnv1a64,
        warnings,
    })
}

fn strip_control_newlines(raw: &str) -> String {
    raw.chars()
        .map(|ch| {
            if matches!(ch, '\n' | '\r' | '\t') {
                ' '
            } else {
                ch
            }
        })
        .collect()
}

fn truncate_chars(raw: &str, max_chars: usize) -> (String, bool) {
    let total = raw.chars().count();
    if total <= max_chars {
        return (raw.to_string(), false);
    }
    let truncated: String = raw.chars().take(max_chars).collect();
    (truncated, true)
}

pub fn export_markers_edl(
    export_set: &MarkerExportSet,
    options: &EdlExportOptions,
) -> Result<ExportArtifact, MarkerExportError> {
    if options.reel_name.trim().is_empty() {
        return Err(MarkerExportError::EmptyEdlReelName);
    }
    if options.reject_empty && export_set.marker_count() == 0 {
        return Err(MarkerExportError::EmptyExportSet);
    }
    let resolved = export_set.resolved_markers()?;
    if options.strict_cmx_limits && resolved.len() > options.max_events {
        return Err(MarkerExportError::EdlEventLimitExceeded {
            count: resolved.len(),
            limit: options.max_events,
        });
    }
    if options.strict_cmx_limits
        && (export_set.title().contains('\n') || export_set.title().contains('\r'))
    {
        return Err(MarkerExportError::InvalidLineEndingInStrictField { field: "标题" });
    }
    let mut warnings = Vec::new();
    let title_clean = strip_control_newlines(export_set.title());
    let title_len = title_clean.chars().count();
    let title = if title_len > options.max_title_chars {
        if options.strict_cmx_limits {
            return Err(MarkerExportError::EdlTitleTooLong {
                length: title_len,
                limit: options.max_title_chars,
            });
        }
        let (cut, _) = truncate_chars(&title_clean, options.max_title_chars);
        warnings.push(format!(
            "EDL 标题超过 {} 字符，已自动截断",
            options.max_title_chars
        ));
        cut
    } else {
        title_clean
    };

    let reel_clean = strip_control_newlines(options.reel_name.trim());
    let reel_len = reel_clean.chars().count();
    let reel = if reel_len > options.max_reel_chars {
        if options.strict_cmx_limits {
            return Err(MarkerExportError::EdlReelTooLong {
                length: reel_len,
                limit: options.max_reel_chars,
            });
        }
        let (cut, _) = truncate_chars(&reel_clean, options.max_reel_chars);
        warnings.push(format!(
            "EDL 磁带卷名超过 {} 字符，已自动截断",
            options.max_reel_chars
        ));
        cut
    } else {
        reel_clean
    };

    let eol = options.line_ending.as_str();
    let mut out = String::new();
    out.push_str("TITLE: ");
    out.push_str(&title);
    out.push_str(eol);
    out.push_str("FCM: ");
    if export_set.frame_rate().is_drop_frame() {
        out.push_str("DROP FRAME");
    } else {
        out.push_str("NON-DROP FRAME");
    }
    out.push_str(eol);
    out.push_str(eol);

    let event_count = if resolved.len() > options.max_events {
        warnings.push(format!(
            "EDL 事件数量 {} 超出上限 {}，仅导出前 {} 条",
            resolved.len(),
            options.max_events,
            options.max_events
        ));
        options.max_events
    } else {
        resolved.len()
    };

    let channel_padded = format!("{:<5}", options.channel_tag.trim());
    let transition_padded = format!("{:<4}", options.transition_tag.trim());
    let reel_padded = format!("{:<8}", reel);

    for (index, entry) in resolved.iter().take(event_count).enumerate() {
        let event_num = index + 1;
        let event_label = if event_num <= 999 {
            format!("{:03}", event_num)
        } else {
            format!("{:06}", event_num)
        };
        let in_frame = entry.start_abs_frame;
        let out_frame = match entry.end_abs_frame {
            Some(end_frame) if end_frame > in_frame => end_frame,
            _ => in_frame
                .checked_add(1)
                .ok_or(MarkerExportError::FrameOverflow)?,
        };
        let in_tc = frames_to_timecode(in_frame, export_set.frame_rate())?;
        let out_tc = frames_to_timecode(out_frame, export_set.frame_rate())?;
        out.push_str(&format!(
            "{}  {} {} {}     {} {} {} {}{}",
            event_label,
            reel_padded,
            channel_padded,
            transition_padded,
            in_tc,
            out_tc,
            in_tc,
            out_tc,
            eol
        ));
        let clean_name = strip_control_newlines(&entry.marker.name);
        out.push_str(&format!("* FROM CLIP NAME: {}{}", clean_name, eol));
        if options.include_locator_comments {
            out.push_str(&format!(
                "* LOC: {} {} {}{}",
                in_tc,
                entry.marker.color.edl_resolve_name(),
                clean_name,
                eol
            ));
        }
        if options.include_kind_comments {
            out.push_str(&format!("* KIND: {}{}", entry.marker.kind.as_code(), eol));
        }
        if options.include_note_comments && !entry.marker.note.trim().is_empty() {
            let clean_note = strip_control_newlines(entry.marker.note.trim());
            out.push_str(&format!("* NOTE: {}{}", clean_note, eol));
        }
        out.push_str(eol);
    }

    let checksum_fnv1a64 = fnv1a64(out.as_bytes());
    let warning_count = warnings.len();
    Ok(ExportArtifact {
        content: out,
        record_count: event_count,
        warning_count,
        checksum_fnv1a64,
        warnings,
    })
}

pub fn audit_export_set(
    export_set: &MarkerExportSet,
) -> Result<ExportAuditReport, MarkerExportError> {
    let resolved = export_set.resolved_markers()?;
    let mut by_frame: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut range_count = 0usize;
    let mut max_abs_drift_samples = 0u64;
    let mut warnings = Vec::new();
    for entry in &resolved {
        if entry.marker.kind == MarkerKind::Range || entry.end_abs_frame.is_some() {
            range_count += 1;
        }
        let abs_drift = entry.start_drift_samples.unsigned_abs();
        if abs_drift > max_abs_drift_samples {
            max_abs_drift_samples = abs_drift;
        }
        by_frame
            .entry(entry.start_abs_frame)
            .or_default()
            .push(entry.marker.id);
    }
    let mut frame_collision_groups = BTreeMap::new();
    for (frame, ids) in by_frame {
        if ids.len() > 1 {
            warnings.push(format!(
                "帧号 {} 存在 {} 个起始重叠标记点",
                frame,
                ids.len()
            ));
            frame_collision_groups.insert(frame, ids);
        }
    }
    if max_abs_drift_samples > 0 {
        warnings.push(format!(
            "量化至帧边界的最大采样点偏移为 {} 采样",
            max_abs_drift_samples
        ));
    }
    Ok(ExportAuditReport {
        marker_count: resolved.len(),
        range_count,
        frame_collision_count: frame_collision_groups.len(),
        max_abs_drift_samples,
        frame_collision_groups,
        warnings,
    })
}

#[cfg(test)]
mod tests;
