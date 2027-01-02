use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SPEC_VERSION: u32 = 1;
const SPEC_KEY: &str = "timeline_video_sync_smpte_dropframe_spec_v1";
const FRAMES_PER_SECOND: u64 = 30;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;
const FRAMES_PER_MINUTE_NDF: u64 = 1_800;
const DROPPED_FRAMES_PER_MINUTE: u64 = 2;
const FRAMES_PER_MINUTE_DF: u64 = 1_798;
const FRAMES_PER_TEN_MINUTES_DF: u64 = 17_982;
const DROPPED_FRAMES_PER_TEN_MINUTES: u64 = 18;
const FRAMES_PER_HOUR_DF: u64 = 107_892;
const FRAMES_PER_DAY_DF: u64 = 2_589_408;
const FRAMES_PER_DAY_NDF: u64 = 2_592_000;
const NTSC_NUMERATOR: u128 = 30_000;
const NTSC_DENOMINATOR: u128 = 1_001;
const MS_PER_SECOND: u128 = 1_000;

pub fn spec_version() -> u32 {
    SPEC_VERSION
}

pub fn spec_key() -> &'static str {
    SPEC_KEY
}

pub fn frames_per_day_df() -> u64 {
    FRAMES_PER_DAY_DF
}

pub fn frames_per_day_ndf() -> u64 {
    FRAMES_PER_DAY_NDF
}

pub fn frames_per_hour_df() -> u64 {
    FRAMES_PER_HOUR_DF
}

pub fn frames_per_ten_minutes_df() -> u64 {
    FRAMES_PER_TEN_MINUTES_DF
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum DropFrameMode {
    #[default]
    DropFrame2997,
    NonDropFrame30,
}

impl DropFrameMode {
    pub fn separator(self) -> char {
        match self {
            Self::DropFrame2997 => ';',
            Self::NonDropFrame30 => ':',
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DropFrame2997 => "29.97 丢帧",
            Self::NonDropFrame30 => "30 非丢帧",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropFrameError {
    FieldOutOfRange {
        field_zh: &'static str,
        value: u64,
        max_inclusive: u64,
    },
    DroppedTimecodeLabel {
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
    },
    FrameIndexOutOfRange {
        frame_index: u64,
        max_exclusive: u64,
    },
    InvalidTimecodeFormat {
        input: String,
    },
    SeparatorModeMismatch {
        expected: char,
        actual: char,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ArithmeticOverflow,
    ArithmeticUnderflow,
    DuplicateMarkerId {
        marker_id: u64,
    },
    MarkerNotFound {
        marker_id: u64,
    },
}

impl fmt::Display for DropFrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FieldOutOfRange {
                field_zh,
                value,
                max_inclusive,
            } => write!(
                f,
                "时间码字段“{field_zh}”数值 {value} 超出有效范围（0 至 {max_inclusive}）"
            ),
            Self::DroppedTimecodeLabel {
                hour,
                minute,
                second,
                frame,
            } => write!(
                f,
                "非法丢帧时间码标签 {hour:02}:{minute:02}:{second:02};{frame:02}，非整十分钟的 ;00 与 ;01 帧号已被跳过"
            ),
            Self::FrameIndexOutOfRange {
                frame_index,
                max_exclusive,
            } => write!(
                f,
                "帧序号 {frame_index} 超出 24 小时有效范围（上限不含 {max_exclusive}）"
            ),
            Self::InvalidTimecodeFormat { input } => {
                write!(
                    f,
                    "时间码格式无效：“{input}”，应为 HH:MM:SS;FF 或 HH:MM:SS:FF"
                )
            }
            Self::SeparatorModeMismatch { expected, actual } => {
                write!(
                    f,
                    "时间码分隔符与模式不匹配：期望“{expected}”，实际“{actual}”"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于零")
            }
            Self::ArithmeticOverflow => write!(f, "时间码或采样位置计算发生正向溢出"),
            Self::ArithmeticUnderflow => write!(f, "时间码或采样位置计算发生负向溢出"),
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "同步标记编号 {marker_id} 已存在，不能重复注册")
            }
            Self::MarkerNotFound { marker_id } => {
                write!(f, "未找到指定的同步标记编号：{marker_id}")
            }
        }
    }
}

impl std::error::Error for DropFrameError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
    pub mode: DropFrameMode,
}

impl SmpteTimecode {
    pub fn new_df(hour: u8, minute: u8, second: u8, frame: u8) -> Result<Self, DropFrameError> {
        let tc = Self {
            hour,
            minute,
            second,
            frame,
            mode: DropFrameMode::DropFrame2997,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn new_ndf(hour: u8, minute: u8, second: u8, frame: u8) -> Result<Self, DropFrameError> {
        let tc = Self {
            hour,
            minute,
            second,
            frame,
            mode: DropFrameMode::NonDropFrame30,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn is_dropped_label(hour: u8, minute: u8, second: u8, frame: u8) -> bool {
        hour < HOURS_PER_DAY as u8
            && minute < MINUTES_PER_HOUR as u8
            && second == 0
            && (minute % 10 != 0)
            && frame < DROPPED_FRAMES_PER_MINUTE as u8
    }

    pub fn validate(&self) -> Result<(), DropFrameError> {
        if u64::from(self.hour) >= HOURS_PER_DAY {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "小时",
                value: u64::from(self.hour),
                max_inclusive: HOURS_PER_DAY - 1,
            });
        }
        if u64::from(self.minute) >= MINUTES_PER_HOUR {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "分钟",
                value: u64::from(self.minute),
                max_inclusive: MINUTES_PER_HOUR - 1,
            });
        }
        if u64::from(self.second) >= SECONDS_PER_MINUTE {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "秒",
                value: u64::from(self.second),
                max_inclusive: SECONDS_PER_MINUTE - 1,
            });
        }
        if u64::from(self.frame) >= FRAMES_PER_SECOND {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "帧",
                value: u64::from(self.frame),
                max_inclusive: FRAMES_PER_SECOND - 1,
            });
        }
        if self.mode == DropFrameMode::DropFrame2997
            && Self::is_dropped_label(self.hour, self.minute, self.second, self.frame)
        {
            return Err(DropFrameError::DroppedTimecodeLabel {
                hour: self.hour,
                minute: self.minute,
                second: self.second,
                frame: self.frame,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, DropFrameError> {
        self.validate()?;
        let total_minutes = u64::from(self.hour) * MINUTES_PER_HOUR + u64::from(self.minute);
        let base_frames = total_minutes * FRAMES_PER_MINUTE_NDF
            + u64::from(self.second) * FRAMES_PER_SECOND
            + u64::from(self.frame);
        match self.mode {
            DropFrameMode::DropFrame2997 => {
                let dropped = DROPPED_FRAMES_PER_MINUTE * (total_minutes - total_minutes / 10);
                base_frames
                    .checked_sub(dropped)
                    .ok_or(DropFrameError::ArithmeticUnderflow)
            }
            DropFrameMode::NonDropFrame30 => Ok(base_frames),
        }
    }

    pub fn from_frame_index(frame_index: u64, mode: DropFrameMode) -> Result<Self, DropFrameError> {
        match mode {
            DropFrameMode::DropFrame2997 => Self::from_frame_index_df(frame_index),
            DropFrameMode::NonDropFrame30 => Self::from_frame_index_ndf(frame_index),
        }
    }

    pub fn from_frame_index_df(frame_index: u64) -> Result<Self, DropFrameError> {
        if frame_index >= FRAMES_PER_DAY_DF {
            return Err(DropFrameError::FrameIndexOutOfRange {
                frame_index,
                max_exclusive: FRAMES_PER_DAY_DF,
            });
        }
        let ten_minute_blocks = frame_index / FRAMES_PER_TEN_MINUTES_DF;
        let remainder = frame_index % FRAMES_PER_TEN_MINUTES_DF;
        let extra_drops = if remainder < DROPPED_FRAMES_PER_MINUTE {
            0
        } else {
            DROPPED_FRAMES_PER_MINUTE
                * ((remainder - DROPPED_FRAMES_PER_MINUTE) / FRAMES_PER_MINUTE_DF)
        };
        let adjusted = frame_index
            .checked_add(DROPPED_FRAMES_PER_TEN_MINUTES * ten_minute_blocks)
            .and_then(|v| v.checked_add(extra_drops))
            .ok_or(DropFrameError::ArithmeticOverflow)?;
        let frame = (adjusted % FRAMES_PER_SECOND) as u8;
        let total_seconds = adjusted / FRAMES_PER_SECOND;
        let second = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minute = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hour = (total_minutes / MINUTES_PER_HOUR) as u8;
        Self::new_df(hour, minute, second, frame)
    }

    pub fn from_frame_index_ndf(frame_index: u64) -> Result<Self, DropFrameError> {
        if frame_index >= FRAMES_PER_DAY_NDF {
            return Err(DropFrameError::FrameIndexOutOfRange {
                frame_index,
                max_exclusive: FRAMES_PER_DAY_NDF,
            });
        }
        let frame = (frame_index % FRAMES_PER_SECOND) as u8;
        let total_seconds = frame_index / FRAMES_PER_SECOND;
        let second = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minute = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hour = (total_minutes / MINUTES_PER_HOUR) as u8;
        Self::new_ndf(hour, minute, second, frame)
    }

    pub fn format_canonical(&self) -> String {
        let sep = self.mode.separator();
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hour, self.minute, self.second, self.frame
        )
    }

    pub fn parse_strict(input: &str) -> Result<Self, DropFrameError> {
        let bytes = input.as_bytes();
        if bytes.len() != 11 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(DropFrameError::InvalidTimecodeFormat {
                input: input.to_owned(),
            });
        }
        let mode = match bytes[8] {
            b';' => DropFrameMode::DropFrame2997,
            b':' => DropFrameMode::NonDropFrame30,
            _ => {
                return Err(DropFrameError::InvalidTimecodeFormat {
                    input: input.to_owned(),
                });
            }
        };
        let hour = parse_two_digits(bytes[0], bytes[1], input)?;
        let minute = parse_two_digits(bytes[3], bytes[4], input)?;
        let second = parse_two_digits(bytes[6], bytes[7], input)?;
        let frame = parse_two_digits(bytes[9], bytes[10], input)?;
        let tc = Self {
            hour,
            minute,
            second,
            frame,
            mode,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn parse_with_mode(
        input: &str,
        expected_mode: DropFrameMode,
    ) -> Result<Self, DropFrameError> {
        let tc = Self::parse_strict(input)?;
        if tc.mode != expected_mode {
            return Err(DropFrameError::SeparatorModeMismatch {
                expected: expected_mode.separator(),
                actual: tc.mode.separator(),
            });
        }
        Ok(tc)
    }

    pub fn convert_mode(&self, target_mode: DropFrameMode) -> Result<Self, DropFrameError> {
        let frame_index = self.to_frame_index()?;
        Self::from_frame_index(frame_index, target_mode)
    }

    pub fn advance_frames(&self, delta: i64) -> Result<Self, DropFrameError> {
        let current = i128::from(self.to_frame_index()?);
        let next = current
            .checked_add(i128::from(delta))
            .ok_or(DropFrameError::ArithmeticOverflow)?;
        if next < 0 {
            return Err(DropFrameError::ArithmeticUnderflow);
        }
        let next_u64 = u64::try_from(next).map_err(|_| DropFrameError::ArithmeticOverflow)?;
        Self::from_frame_index(next_u64, self.mode)
    }

    pub fn diff_frames(&self, other: &Self) -> Result<i64, DropFrameError> {
        let lhs = i128::from(self.to_frame_index()?);
        let rhs = i128::from(other.to_frame_index()?);
        i64::try_from(lhs - rhs).map_err(|_| DropFrameError::ArithmeticOverflow)
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_canonical())
    }
}

fn parse_two_digits(hi: u8, lo: u8, input: &str) -> Result<u8, DropFrameError> {
    if !hi.is_ascii_digit() || !lo.is_ascii_digit() {
        return Err(DropFrameError::InvalidTimecodeFormat {
            input: input.to_owned(),
        });
    }
    Ok((hi - b'0') * 10 + (lo - b'0'))
}

pub fn dropped_frames_through_minute(total_minutes: u64) -> Result<u64, DropFrameError> {
    let non_tenth_minutes = total_minutes
        .checked_sub(total_minutes / 10)
        .ok_or(DropFrameError::ArithmeticUnderflow)?;
    non_tenth_minutes
        .checked_mul(DROPPED_FRAMES_PER_MINUTE)
        .ok_or(DropFrameError::ArithmeticOverflow)
}

pub fn frame_index_to_sample_floor(
    frame_index: u64,
    sample_rate_hz: u32,
) -> Result<u64, DropFrameError> {
    validate_sample_rate(sample_rate_hz)?;
    let numer = u128::from(frame_index)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(NTSC_DENOMINATOR))
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    u64::try_from(numer / NTSC_NUMERATOR).map_err(|_| DropFrameError::ArithmeticOverflow)
}

pub fn frame_index_to_sample_round(
    frame_index: u64,
    sample_rate_hz: u32,
) -> Result<u64, DropFrameError> {
    validate_sample_rate(sample_rate_hz)?;
    let numer = u128::from(frame_index)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(NTSC_DENOMINATOR))
        .and_then(|v| v.checked_add(NTSC_NUMERATOR / 2))
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    u64::try_from(numer / NTSC_NUMERATOR).map_err(|_| DropFrameError::ArithmeticOverflow)
}

pub fn sample_to_frame_index_floor(
    sample_position: u64,
    sample_rate_hz: u32,
) -> Result<u64, DropFrameError> {
    validate_sample_rate(sample_rate_hz)?;
    let numer = u128::from(sample_position)
        .checked_mul(NTSC_NUMERATOR)
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    let denom = u128::from(sample_rate_hz)
        .checked_mul(NTSC_DENOMINATOR)
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    u64::try_from(numer / denom).map_err(|_| DropFrameError::ArithmeticOverflow)
}

pub fn sample_to_frame_index_round(
    sample_position: u64,
    sample_rate_hz: u32,
) -> Result<u64, DropFrameError> {
    validate_sample_rate(sample_rate_hz)?;
    let denom = u128::from(sample_rate_hz)
        .checked_mul(NTSC_DENOMINATOR)
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    let numer = u128::from(sample_position)
        .checked_mul(NTSC_NUMERATOR)
        .and_then(|v| v.checked_add(denom / 2))
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    u64::try_from(numer / denom).map_err(|_| DropFrameError::ArithmeticOverflow)
}

pub fn real_duration_ms(frame_index: u64) -> Result<u64, DropFrameError> {
    let numer = u128::from(frame_index)
        .checked_mul(MS_PER_SECOND)
        .and_then(|v| v.checked_mul(NTSC_DENOMINATOR))
        .and_then(|v| v.checked_add(NTSC_NUMERATOR / 2))
        .ok_or(DropFrameError::ArithmeticOverflow)?;
    u64::try_from(numer / NTSC_NUMERATOR).map_err(|_| DropFrameError::ArithmeticOverflow)
}

pub fn ndf_vs_df_drift_ms(frame_index: u64) -> Result<i64, DropFrameError> {
    let real_ms = i128::from(real_duration_ms(frame_index)?);
    let nominal_ms = (i128::from(frame_index) * 1_000_i128 + 15) / i128::from(FRAMES_PER_SECOND);
    i64::try_from(real_ms - nominal_ms).map_err(|_| DropFrameError::ArithmeticOverflow)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), DropFrameError> {
    if sample_rate_hz == 0 {
        return Err(DropFrameError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncMarkerRecord {
    pub marker_id: u64,
    pub label: String,
    pub timecode: SmpteTimecode,
    pub audio_sample: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncMarkerAuditIssue {
    pub marker_id: u64,
    pub expected_sample: u64,
    pub actual_sample: u64,
    pub delta_samples: i64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncValidationReport {
    pub checked_count: usize,
    pub aligned_count: usize,
    pub out_of_tolerance_ids: BTreeSet<u64>,
    pub issues: BTreeMap<u64, SyncMarkerAuditIssue>,
    pub max_abs_drift_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropFrameSyncValidator {
    sample_rate_hz: u32,
    max_drift_samples: u64,
    start_offset_frames: u64,
    markers: BTreeMap<u64, SyncMarkerRecord>,
    verified_minutes: BTreeSet<u16>,
}

impl DropFrameSyncValidator {
    pub fn new(
        sample_rate_hz: u32,
        max_drift_samples: u64,
        start_offset_frames: u64,
    ) -> Result<Self, DropFrameError> {
        validate_sample_rate(sample_rate_hz)?;
        if start_offset_frames >= FRAMES_PER_DAY_DF {
            return Err(DropFrameError::FrameIndexOutOfRange {
                frame_index: start_offset_frames,
                max_exclusive: FRAMES_PER_DAY_DF,
            });
        }
        Ok(Self {
            sample_rate_hz,
            max_drift_samples,
            start_offset_frames,
            markers: BTreeMap::new(),
            verified_minutes: BTreeSet::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn max_drift_samples(&self) -> u64 {
        self.max_drift_samples
    }

    pub fn start_offset_frames(&self) -> u64 {
        self.start_offset_frames
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn register_marker(&mut self, record: SyncMarkerRecord) -> Result<(), DropFrameError> {
        record.timecode.validate()?;
        if self.markers.contains_key(&record.marker_id) {
            return Err(DropFrameError::DuplicateMarkerId {
                marker_id: record.marker_id,
            });
        }
        let minute_index = u16::from(record.timecode.hour) * 60 + u16::from(record.timecode.minute);
        self.verified_minutes.insert(minute_index);
        self.markers.insert(record.marker_id, record);
        Ok(())
    }

    pub fn remove_marker(&mut self, marker_id: u64) -> Result<SyncMarkerRecord, DropFrameError> {
        self.markers
            .remove(&marker_id)
            .ok_or(DropFrameError::MarkerNotFound { marker_id })
    }

    pub fn expected_sample_for(&self, timecode: &SmpteTimecode) -> Result<u64, DropFrameError> {
        let abs_frame = timecode.to_frame_index()?;
        let rel_frame = abs_frame
            .checked_sub(self.start_offset_frames)
            .ok_or(DropFrameError::ArithmeticUnderflow)?;
        frame_index_to_sample_round(rel_frame, self.sample_rate_hz)
    }

    pub fn audit_all(&self) -> Result<SyncValidationReport, DropFrameError> {
        let mut aligned_count = 0usize;
        let mut out_of_tolerance_ids = BTreeSet::new();
        let mut issues = BTreeMap::new();
        let mut max_abs_drift_samples = 0u64;

        for (marker_id, record) in &self.markers {
            let expected_sample = self.expected_sample_for(&record.timecode)?;
            let delta = i128::from(record.audio_sample) - i128::from(expected_sample);
            let delta_samples =
                i64::try_from(delta).map_err(|_| DropFrameError::ArithmeticOverflow)?;
            let abs_drift = delta.unsigned_abs();
            let abs_drift_u64 =
                u64::try_from(abs_drift).map_err(|_| DropFrameError::ArithmeticOverflow)?;
            if abs_drift_u64 > max_abs_drift_samples {
                max_abs_drift_samples = abs_drift_u64;
            }
            let within_tolerance = abs_drift_u64 <= self.max_drift_samples;
            if within_tolerance {
                aligned_count += 1;
            } else {
                out_of_tolerance_ids.insert(*marker_id);
                issues.insert(
                    *marker_id,
                    SyncMarkerAuditIssue {
                        marker_id: *marker_id,
                        expected_sample,
                        actual_sample: record.audio_sample,
                        delta_samples,
                        within_tolerance: false,
                    },
                );
            }
        }

        Ok(SyncValidationReport {
            checked_count: self.markers.len(),
            aligned_count,
            out_of_tolerance_ids,
            issues,
            max_abs_drift_samples,
        })
    }

    pub fn verify_minute_boundary_skip(
        &self,
        hour: u8,
        minute: u8,
    ) -> Result<bool, DropFrameError> {
        if u64::from(hour) >= HOURS_PER_DAY {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "小时",
                value: u64::from(hour),
                max_inclusive: HOURS_PER_DAY - 1,
            });
        }
        if u64::from(minute) >= MINUTES_PER_HOUR {
            return Err(DropFrameError::FieldOutOfRange {
                field_zh: "分钟",
                value: u64::from(minute),
                max_inclusive: MINUTES_PER_HOUR - 1,
            });
        }
        let expect_skip = minute % 10 != 0;
        let dropped_0 = SmpteTimecode::is_dropped_label(hour, minute, 0, 0);
        let dropped_1 = SmpteTimecode::is_dropped_label(hour, minute, 0, 1);
        Ok(dropped_0 == expect_skip && dropped_1 == expect_skip)
    }

    pub fn verified_minutes(&self) -> &BTreeSet<u16> {
        &self.verified_minutes
    }

    pub fn remap_to_sample_rate(&self, target_sample_rate_hz: u32) -> Result<Self, DropFrameError> {
        let mut next = Self::new(
            target_sample_rate_hz,
            self.max_drift_samples,
            self.start_offset_frames,
        )?;
        for record in self.markers.values() {
            let expected = next.expected_sample_for(&record.timecode)?;
            next.register_marker(SyncMarkerRecord {
                marker_id: record.marker_id,
                label: record.label.clone(),
                timecode: record.timecode,
                audio_sample: expected,
            })?;
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests;
