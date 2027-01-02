use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_HOURS: u8 = 23;
const MAX_MIN_SEC: u8 = 59;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
    Fps50,
    Fps5994Ndf,
    Fps5994Df,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Ndf | Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            _ => 0,
        }
    }

    pub fn exact_rate_num_den(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Ndf | Self::Fps5994Df => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn frames_per_day(self) -> u64 {
        let nominal = u64::from(self.nominal_fps());
        let drop_per_min = u64::from(self.drop_frames_per_minute());
        let raw_day = nominal * 86_400;
        let dropped_day = drop_per_min * (24 * 60 - 24 * 6);
        raw_day - dropped_day
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 NDF",
            Self::Fps24 => "24 NDF",
            Self::Fps25 => "25 NDF",
            Self::Fps2997Ndf => "29.97 NDF",
            Self::Fps2997Df => "29.97 DF",
            Self::Fps30 => "30 NDF",
            Self::Fps50 => "50 NDF",
            Self::Fps5994Ndf => "59.94 NDF",
            Self::Fps5994Df => "59.94 DF",
            Self::Fps60 => "60 NDF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapRounding {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotSyncAnchorKind {
    ClipStart,
    ClipEnd,
    UserTimestamp,
    OriginalTimestamp,
    CustomSyncPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotCollisionPolicy {
    AllowOverlap,
    RejectOverlap,
    PushLater,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpotModeError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidSubFrameResolution {
        resolution: u32,
    },
    InvalidSubFrameValue {
        sub_frame: u32,
        resolution: u32,
    },
    InvalidSampleBounds {
        min_sample: u64,
        max_sample: u64,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
        max: u8,
    },
    DroppedFrameAddress {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate_label: &'static str,
    },
    TimecodeOutOfDayRange {
        total_frames: u64,
        max_frames: u64,
    },
    TimecodeParseFailed {
        input: String,
        reason: &'static str,
    },
    TimecodeRateMismatch {
        expected: &'static str,
        actual: &'static str,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    EmptyIdentifier {
        kind: &'static str,
    },
    DuplicateClip {
        clip_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    ClipLocked {
        clip_id: String,
    },
    InvalidSyncOffset {
        sync_offset: u64,
        length: u64,
    },
    MissingTimestamp {
        clip_id: String,
        kind: &'static str,
    },
    TargetOutOfBounds {
        target_sample: u64,
        min_sample: u64,
        max_sample: u64,
    },
    ClipStartUnderflow {
        target_sample: u64,
        offset_samples: u64,
    },
    ClipOverlapDetected {
        clip_id: String,
        other_clip_id: String,
    },
}

impl fmt::Display for SpotModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "采样率 {sample_rate} 超出允许范围 [{MIN_SAMPLE_RATE}, {MAX_SAMPLE_RATE}]"
                )
            }
            Self::InvalidSubFrameResolution { resolution } => {
                write!(f, "子帧分辨率 {resolution} 必须大于零")
            }
            Self::InvalidSubFrameValue {
                sub_frame,
                resolution,
            } => {
                write!(f, "子帧偏移 {sub_frame} 必须小于分辨率 {resolution}")
            }
            Self::InvalidSampleBounds {
                min_sample,
                max_sample,
            } => {
                write!(
                    f,
                    "样本边界无效：最小样本 {min_sample} 大于最大样本 {max_sample}"
                )
            }
            Self::InvalidTimecodeField { field, value, max } => {
                write!(f, "时间码字段 {field} 值 {value} 超出上限 {max}")
            }
            Self::DroppedFrameAddress {
                hours,
                minutes,
                seconds,
                frames,
                rate_label,
            } => {
                write!(
                    f,
                    "帧率 {rate_label} 下时间码 {hours:02}:{minutes:02}:{seconds:02};{frames:02} 属于丢帧地址"
                )
            }
            Self::TimecodeOutOfDayRange {
                total_frames,
                max_frames,
            } => {
                write!(f, "累计帧数 {total_frames} 超出单日上限 {max_frames}")
            }
            Self::TimecodeParseFailed { input, reason } => {
                write!(f, "无法解析时间码 '{input}'：{reason}")
            }
            Self::TimecodeRateMismatch { expected, actual } => {
                write!(f, "时间码帧率不匹配：期望 {expected}，实际为 {actual}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::EmptyIdentifier { kind } => {
                write!(f, "{kind} 标识符不能为空")
            }
            Self::DuplicateClip { clip_id } => {
                write!(f, "片段 '{clip_id}' 已存在，禁止重复注册")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到片段 '{clip_id}'")
            }
            Self::ClipLocked { clip_id } => {
                write!(f, "片段 '{clip_id}' 已锁定，无法执行吸附移动")
            }
            Self::InvalidSyncOffset {
                sync_offset,
                length,
            } => {
                write!(f, "同步点偏移 {sync_offset} 超过片段长度 {length}")
            }
            Self::MissingTimestamp { clip_id, kind } => {
                write!(f, "片段 '{clip_id}' 缺少 {kind}")
            }
            Self::TargetOutOfBounds {
                target_sample,
                min_sample,
                max_sample,
            } => {
                write!(
                    f,
                    "目标样本位置 {target_sample} 超出时间线范围 [{min_sample}, {max_sample}]"
                )
            }
            Self::ClipStartUnderflow {
                target_sample,
                offset_samples,
            } => {
                write!(
                    f,
                    "吸附起点下溢：目标位置 {target_sample} 小于锚点偏移 {offset_samples}"
                )
            }
            Self::ClipOverlapDetected {
                clip_id,
                other_clip_id,
            } => {
                write!(f, "片段 '{clip_id}' 与片段 '{other_clip_id}' 存在时间重叠")
            }
        }
    }
}

impl std::error::Error for SpotModeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubFrameOffset {
    pub sub_frames: u32,
    pub resolution: u32,
}

impl SubFrameOffset {
    pub fn new(sub_frames: u32, resolution: u32) -> Result<Self, SpotModeError> {
        if resolution == 0 {
            return Err(SpotModeError::InvalidSubFrameResolution { resolution });
        }
        if sub_frames >= resolution {
            return Err(SpotModeError::InvalidSubFrameValue {
                sub_frame: sub_frames,
                resolution,
            });
        }
        Ok(Self {
            sub_frames,
            resolution,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, SpotModeError> {
        if hours > MAX_HOURS {
            return Err(SpotModeError::InvalidTimecodeField {
                field: "小时",
                value: hours,
                max: MAX_HOURS,
            });
        }
        if minutes > MAX_MIN_SEC {
            return Err(SpotModeError::InvalidTimecodeField {
                field: "分钟",
                value: minutes,
                max: MAX_MIN_SEC,
            });
        }
        if seconds > MAX_MIN_SEC {
            return Err(SpotModeError::InvalidTimecodeField {
                field: "秒",
                value: seconds,
                max: MAX_MIN_SEC,
            });
        }
        let max_frame = u8::try_from(rate.nominal_fps().saturating_sub(1)).map_err(|_| {
            SpotModeError::ArithmeticOverflow {
                context: "名义帧率上限转换",
            }
        })?;
        if frames > max_frame {
            return Err(SpotModeError::InvalidTimecodeField {
                field: "帧",
                value: frames,
                max: max_frame,
            });
        }
        let drop_per_min = u8::try_from(rate.drop_frames_per_minute()).map_err(|_| {
            SpotModeError::ArithmeticOverflow {
                context: "丢帧数量转换",
            }
        })?;
        if rate.is_drop_frame() && minutes % 10 != 0 && seconds == 0 && frames < drop_per_min {
            return Err(SpotModeError::DroppedFrameAddress {
                hours,
                minutes,
                seconds,
                frames,
                rate_label: rate.label(),
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn to_total_frames(self) -> Result<u64, SpotModeError> {
        let nominal = u64::from(self.rate.nominal_fps());
        let hh = u64::from(self.hours);
        let mm = u64::from(self.minutes);
        let ss = u64::from(self.seconds);
        let ff = u64::from(self.frames);

        let total_seconds = hh * 3_600 + mm * 60 + ss;
        let raw_frames = total_seconds
            .checked_mul(nominal)
            .and_then(|v| v.checked_add(ff))
            .ok_or(SpotModeError::ArithmeticOverflow {
                context: "时间码转总帧数",
            })?;

        if !self.rate.is_drop_frame() {
            return Ok(raw_frames);
        }

        let total_minutes = hh * 60 + mm;
        let drop_per_min = u64::from(self.rate.drop_frames_per_minute());
        let dropped = drop_per_min * (total_minutes - total_minutes / 10);
        raw_frames
            .checked_sub(dropped)
            .ok_or(SpotModeError::ArithmeticOverflow {
                context: "丢帧修正计算",
            })
    }

    pub fn from_total_frames(
        total_frames: u64,
        rate: SmpteFrameRate,
    ) -> Result<Self, SpotModeError> {
        let max_frames = rate.frames_per_day();
        if total_frames >= max_frames {
            return Err(SpotModeError::TimecodeOutOfDayRange {
                total_frames,
                max_frames,
            });
        }

        let nominal = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let drop_per_min = u64::from(rate.drop_frames_per_minute());
            let frames_per_10min = nominal * 600 - drop_per_min * 9;
            let frames_per_min_non_zero = nominal * 60 - drop_per_min;
            let d = total_frames / frames_per_10min;
            let m = total_frames % frames_per_10min;
            if m < drop_per_min {
                total_frames + drop_per_min * 9 * d
            } else {
                total_frames
                    + drop_per_min * 9 * d
                    + drop_per_min * ((m - drop_per_min) / frames_per_min_non_zero)
            }
        } else {
            total_frames
        };

        let frames =
            u8::try_from(adjusted % nominal).map_err(|_| SpotModeError::ArithmeticOverflow {
                context: "帧字段转换",
            })?;
        let rem_seconds = adjusted / nominal;
        let seconds =
            u8::try_from(rem_seconds % 60).map_err(|_| SpotModeError::ArithmeticOverflow {
                context: "秒字段转换",
            })?;
        let rem_minutes = rem_seconds / 60;
        let minutes =
            u8::try_from(rem_minutes % 60).map_err(|_| SpotModeError::ArithmeticOverflow {
                context: "分字段转换",
            })?;
        let hours =
            u8::try_from(rem_minutes / 60).map_err(|_| SpotModeError::ArithmeticOverflow {
                context: "时字段转换",
            })?;

        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn to_samples(self, sample_rate: u32) -> Result<u64, SpotModeError> {
        validate_sample_rate(sample_rate)?;
        let total_frames = self.to_total_frames()?;
        frames_to_samples(total_frames, sample_rate, self.rate)
    }

    pub fn from_samples(
        samples: u64,
        sample_rate: u32,
        rate: SmpteFrameRate,
        rounding: SnapRounding,
    ) -> Result<Self, SpotModeError> {
        validate_sample_rate(sample_rate)?;
        let total_frames = samples_to_frames(samples, sample_rate, rate, rounding)?;
        Self::from_total_frames(total_frames, rate)
    }

    pub fn format_display(self) -> String {
        let sep = self.rate.separator();
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn parse_display(text: &str, rate: SmpteFrameRate) -> Result<Self, SpotModeError> {
        let trimmed = text.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 11 {
            return Err(SpotModeError::TimecodeParseFailed {
                input: text.to_string(),
                reason: "长度必须为 11 个字符",
            });
        }
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(SpotModeError::TimecodeParseFailed {
                input: text.to_string(),
                reason: "时分秒分隔符必须为冒号",
            });
        }
        let expected_sep = rate.separator() as u8;
        if bytes[8] != expected_sep {
            return Err(SpotModeError::TimecodeParseFailed {
                input: text.to_string(),
                reason: if rate.is_drop_frame() {
                    "丢帧时间码秒与帧之间必须使用分号"
                } else {
                    "非丢帧时间码秒与帧之间必须使用冒号"
                },
            });
        }
        let hours = parse_two_digits(&trimmed[0..2], text)?;
        let minutes = parse_two_digits(&trimmed[3..5], text)?;
        let seconds = parse_two_digits(&trimmed[6..8], text)?;
        let frames = parse_two_digits(&trimmed[9..11], text)?;
        Self::new(hours, minutes, seconds, frames, rate)
    }
}

fn parse_two_digits(slice: &str, full: &str) -> Result<u8, SpotModeError> {
    if !slice.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SpotModeError::TimecodeParseFailed {
            input: full.to_string(),
            reason: "字段必须为两位十进制数字",
        });
    }
    slice
        .parse::<u8>()
        .map_err(|_| SpotModeError::TimecodeParseFailed {
            input: full.to_string(),
            reason: "数字解析失败",
        })
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), SpotModeError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(SpotModeError::InvalidSampleRate { sample_rate });
    }
    Ok(())
}

fn frames_to_samples(
    total_frames: u64,
    sample_rate: u32,
    rate: SmpteFrameRate,
) -> Result<u64, SpotModeError> {
    let (num, den) = rate.exact_rate_num_den();
    let numerator = u128::from(total_frames) * u128::from(sample_rate) * u128::from(den);
    let denominator = u128::from(num);
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).map_err(|_| SpotModeError::ArithmeticOverflow {
        context: "帧数转样本数",
    })
}

fn samples_to_frames(
    samples: u64,
    sample_rate: u32,
    rate: SmpteFrameRate,
    rounding: SnapRounding,
) -> Result<u64, SpotModeError> {
    let (num, den) = rate.exact_rate_num_den();
    let numerator = u128::from(samples) * u128::from(num);
    let denominator = u128::from(sample_rate) * u128::from(den);
    let frames = match rounding {
        SnapRounding::Floor => numerator / denominator,
        SnapRounding::Ceil => numerator.div_ceil(denominator),
        SnapRounding::Nearest => (numerator + denominator / 2) / denominator,
    };
    u64::try_from(frames).map_err(|_| SpotModeError::ArithmeticOverflow {
        context: "样本数转帧数",
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotClipRecord {
    pub clip_id: String,
    pub start_sample: u64,
    pub length_samples: u64,
    pub sync_offset_samples: u64,
    pub original_timestamp_samples: Option<u64>,
    pub user_timestamp_samples: Option<u64>,
    pub locked: bool,
}

impl SpotClipRecord {
    pub fn end_sample(&self) -> Result<u64, SpotModeError> {
        self.start_sample.checked_add(self.length_samples).ok_or(
            SpotModeError::ArithmeticOverflow {
                context: "片段终点样本计算",
            },
        )
    }

    pub fn validate(&self) -> Result<(), SpotModeError> {
        if self.clip_id.trim().is_empty() {
            return Err(SpotModeError::EmptyIdentifier { kind: "片段" });
        }
        if self.sync_offset_samples > self.length_samples {
            return Err(SpotModeError::InvalidSyncOffset {
                sync_offset: self.sync_offset_samples,
                length: self.length_samples,
            });
        }
        let _ = self.end_sample()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotTargetSpec {
    Timecode(SmpteTimecode),
    Samples(u64),
    UseOriginalTimestamp,
    UseUserTimestamp,
    AutoSyncMarker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpotGridConfig {
    pub sample_rate: u32,
    pub frame_rate: SmpteFrameRate,
    pub session_start_offset_frames: u64,
    pub sub_frame_resolution: u32,
    pub snap_to_frame: bool,
    pub rounding: SnapRounding,
    pub tolerance_samples: u64,
    pub min_sample: u64,
    pub max_sample: u64,
}

impl SpotGridConfig {
    pub fn validate(&self) -> Result<(), SpotModeError> {
        validate_sample_rate(self.sample_rate)?;
        if self.sub_frame_resolution == 0 {
            return Err(SpotModeError::InvalidSubFrameResolution {
                resolution: self.sub_frame_resolution,
            });
        }
        if self.min_sample > self.max_sample {
            return Err(SpotModeError::InvalidSampleBounds {
                min_sample: self.min_sample,
                max_sample: self.max_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotPlacementResult {
    pub clip_id: String,
    pub anchor_kind: SpotSyncAnchorKind,
    pub requested_target_sample: u64,
    pub snapped_target_sample: u64,
    pub resolved_clip_start_sample: u64,
    pub resolved_clip_end_sample: u64,
    pub delta_samples: i128,
    pub resolved_timecode: SmpteTimecode,
    pub sub_frame: SubFrameOffset,
    pub was_snapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpotBatchPlan {
    pub placements: BTreeMap<String, SpotPlacementResult>,
    pub skipped_locked: BTreeSet<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SpotModeEngine {
    pub config: SpotGridConfig,
    pub clips: BTreeMap<String, SpotClipRecord>,
    pub bookmarks: BTreeMap<String, SmpteTimecode>,
}

impl SpotModeEngine {
    pub fn new(config: SpotGridConfig) -> Result<Self, SpotModeError> {
        config.validate()?;
        Ok(Self {
            config,
            clips: BTreeMap::new(),
            bookmarks: BTreeMap::new(),
        })
    }

    pub fn register_clip(&mut self, clip: SpotClipRecord) -> Result<(), SpotModeError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SpotModeError::DuplicateClip {
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id.clone(), clip);
        Ok(())
    }

    pub fn set_user_timestamp(
        &mut self,
        clip_id: &str,
        tc: SmpteTimecode,
    ) -> Result<u64, SpotModeError> {
        if tc.rate != self.config.frame_rate {
            return Err(SpotModeError::TimecodeRateMismatch {
                expected: self.config.frame_rate.label(),
                actual: tc.rate.label(),
            });
        }
        let sample = self.timecode_to_sample(&tc)?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| SpotModeError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        clip.user_timestamp_samples = Some(sample);
        Ok(sample)
    }

    pub fn add_bookmark(&mut self, name: &str, tc: SmpteTimecode) -> Result<(), SpotModeError> {
        if name.trim().is_empty() {
            return Err(SpotModeError::EmptyIdentifier { kind: "书签" });
        }
        if tc.rate != self.config.frame_rate {
            return Err(SpotModeError::TimecodeRateMismatch {
                expected: self.config.frame_rate.label(),
                actual: tc.rate.label(),
            });
        }
        self.bookmarks.insert(name.to_string(), tc);
        Ok(())
    }

    pub fn timecode_to_sample(&self, tc: &SmpteTimecode) -> Result<u64, SpotModeError> {
        if tc.rate != self.config.frame_rate {
            return Err(SpotModeError::TimecodeRateMismatch {
                expected: self.config.frame_rate.label(),
                actual: tc.rate.label(),
            });
        }
        let abs_frames = tc.to_total_frames()?;
        let rel_frames = abs_frames
            .checked_sub(self.config.session_start_offset_frames)
            .ok_or(SpotModeError::ClipStartUnderflow {
                target_sample: abs_frames,
                offset_samples: self.config.session_start_offset_frames,
            })?;
        frames_to_samples(rel_frames, self.config.sample_rate, self.config.frame_rate)
    }

    pub fn sample_to_timecode(
        &self,
        sample: u64,
    ) -> Result<(SmpteTimecode, SubFrameOffset), SpotModeError> {
        let (num, den) = self.config.frame_rate.exact_rate_num_den();
        let numerator = u128::from(sample) * u128::from(num);
        let denominator = u128::from(self.config.sample_rate) * u128::from(den);
        let rel_frames_128 = numerator / denominator;
        let remainder = numerator % denominator;
        let sub_val = (remainder * u128::from(self.config.sub_frame_resolution)) / denominator;

        let rel_frames =
            u64::try_from(rel_frames_128).map_err(|_| SpotModeError::ArithmeticOverflow {
                context: "样本转相对帧数",
            })?;
        let abs_frames = rel_frames
            .checked_add(self.config.session_start_offset_frames)
            .ok_or(SpotModeError::ArithmeticOverflow {
                context: "叠加工程起始帧偏移",
            })?;
        let tc = SmpteTimecode::from_total_frames(abs_frames, self.config.frame_rate)?;
        let sub_u32 = u32::try_from(sub_val).map_err(|_| SpotModeError::ArithmeticOverflow {
            context: "子帧值转换",
        })?;
        let sub = SubFrameOffset::new(sub_u32, self.config.sub_frame_resolution)?;
        Ok((tc, sub))
    }

    pub fn snap_sample_to_frame(
        &self,
        sample: u64,
        rounding: SnapRounding,
    ) -> Result<u64, SpotModeError> {
        let frames = samples_to_frames(
            sample,
            self.config.sample_rate,
            self.config.frame_rate,
            rounding,
        )?;
        frames_to_samples(frames, self.config.sample_rate, self.config.frame_rate)
    }

    pub fn convert_timecode_rate(
        &self,
        tc: &SmpteTimecode,
        target_rate: SmpteFrameRate,
    ) -> Result<SmpteTimecode, SpotModeError> {
        let samples = tc.to_samples(self.config.sample_rate)?;
        SmpteTimecode::from_samples(
            samples,
            self.config.sample_rate,
            target_rate,
            SnapRounding::Nearest,
        )
    }

    pub fn verify_df_ndf_drift(&self, minutes: u64) -> Result<i64, SpotModeError> {
        let total_frames_ndf =
            minutes
                .checked_mul(30 * 60)
                .ok_or(SpotModeError::ArithmeticOverflow {
                    context: "非丢帧分钟帧数计算",
                })?;
        let ndf_samples = frames_to_samples(
            total_frames_ndf,
            self.config.sample_rate,
            SmpteFrameRate::Fps2997Ndf,
        )?;
        let dropped = 2 * (minutes - minutes / 10);
        let df_labeled_frames =
            total_frames_ndf
                .checked_sub(dropped)
                .ok_or(SpotModeError::ArithmeticOverflow {
                    context: "丢帧标签计算",
                })?;
        let df_real_samples = frames_to_samples(
            df_labeled_frames,
            self.config.sample_rate,
            SmpteFrameRate::Fps2997Df,
        )?;
        let diff = i128::from(ndf_samples) - i128::from(df_real_samples);
        i64::try_from(diff).map_err(|_| SpotModeError::ArithmeticOverflow {
            context: "漂移样本差转换",
        })
    }

    fn resolve_target_sample(
        &self,
        clip: &SpotClipRecord,
        target: SpotTargetSpec,
    ) -> Result<u64, SpotModeError> {
        match target {
            SpotTargetSpec::Timecode(tc) => self.timecode_to_sample(&tc),
            SpotTargetSpec::Samples(s) => Ok(s),
            SpotTargetSpec::UseOriginalTimestamp => {
                clip.original_timestamp_samples
                    .ok_or_else(|| SpotModeError::MissingTimestamp {
                        clip_id: clip.clip_id.clone(),
                        kind: "原始时间戳",
                    })
            }
            SpotTargetSpec::UseUserTimestamp => {
                clip.user_timestamp_samples
                    .ok_or_else(|| SpotModeError::MissingTimestamp {
                        clip_id: clip.clip_id.clone(),
                        kind: "用户时间戳",
                    })
            }
            SpotTargetSpec::AutoSyncMarker => clip
                .user_timestamp_samples
                .or(clip.original_timestamp_samples)
                .ok_or_else(|| SpotModeError::MissingTimestamp {
                    clip_id: clip.clip_id.clone(),
                    kind: "用户时间戳或原始时间戳",
                }),
        }
    }

    fn find_overlapping_clip(
        &self,
        exclude_clip_id: &str,
        start: u64,
        end: u64,
    ) -> Result<Option<(String, u64)>, SpotModeError> {
        let mut best: Option<(String, u64)> = None;
        for (id, other) in &self.clips {
            if id == exclude_clip_id {
                continue;
            }
            let other_end = other.end_sample()?;
            if start < other_end && end > other.start_sample {
                match &best {
                    None => best = Some((id.clone(), other_end)),
                    Some((_, current_end)) if other_end > *current_end => {
                        best = Some((id.clone(), other_end));
                    }
                    _ => {}
                }
            }
        }
        Ok(best)
    }

    pub fn spot_clip(
        &mut self,
        clip_id: &str,
        target: SpotTargetSpec,
        anchor: SpotSyncAnchorKind,
        collision: SpotCollisionPolicy,
    ) -> Result<SpotPlacementResult, SpotModeError> {
        let clip_snapshot =
            self.clips
                .get(clip_id)
                .cloned()
                .ok_or_else(|| SpotModeError::ClipNotFound {
                    clip_id: clip_id.to_string(),
                })?;
        if clip_snapshot.locked {
            return Err(SpotModeError::ClipLocked {
                clip_id: clip_id.to_string(),
            });
        }

        let requested_target = self.resolve_target_sample(&clip_snapshot, target)?;
        let (snapped_target, was_snapped) = if self.config.snap_to_frame {
            let candidate = self.snap_sample_to_frame(requested_target, self.config.rounding)?;
            let diff = requested_target.abs_diff(candidate);
            if self.config.tolerance_samples == 0 || diff <= self.config.tolerance_samples {
                (candidate, candidate != requested_target)
            } else {
                (requested_target, false)
            }
        } else {
            (requested_target, false)
        };

        if snapped_target < self.config.min_sample || snapped_target > self.config.max_sample {
            return Err(SpotModeError::TargetOutOfBounds {
                target_sample: snapped_target,
                min_sample: self.config.min_sample,
                max_sample: self.config.max_sample,
            });
        }

        let anchor_offset = match anchor {
            SpotSyncAnchorKind::ClipStart => 0,
            SpotSyncAnchorKind::ClipEnd => clip_snapshot.length_samples,
            SpotSyncAnchorKind::UserTimestamp
            | SpotSyncAnchorKind::OriginalTimestamp
            | SpotSyncAnchorKind::CustomSyncPoint => clip_snapshot.sync_offset_samples,
        };

        let mut resolved_start =
            snapped_target
                .checked_sub(anchor_offset)
                .ok_or(SpotModeError::ClipStartUnderflow {
                    target_sample: snapped_target,
                    offset_samples: anchor_offset,
                })?;
        let mut resolved_end = resolved_start
            .checked_add(clip_snapshot.length_samples)
            .ok_or(SpotModeError::ArithmeticOverflow {
                context: "片段落点终点计算",
            })?;

        match collision {
            SpotCollisionPolicy::AllowOverlap => {}
            SpotCollisionPolicy::RejectOverlap => {
                if let Some((other_id, _)) =
                    self.find_overlapping_clip(clip_id, resolved_start, resolved_end)?
                {
                    return Err(SpotModeError::ClipOverlapDetected {
                        clip_id: clip_id.to_string(),
                        other_clip_id: other_id,
                    });
                }
            }
            SpotCollisionPolicy::PushLater => {
                let mut guard_steps = 0usize;
                while let Some((_, other_end)) =
                    self.find_overlapping_clip(clip_id, resolved_start, resolved_end)?
                {
                    guard_steps += 1;
                    if guard_steps > self.clips.len() + 1 {
                        return Err(SpotModeError::ArithmeticOverflow {
                            context: "顺延避让迭代上限",
                        });
                    }
                    resolved_start = other_end;
                    resolved_end = resolved_start
                        .checked_add(clip_snapshot.length_samples)
                        .ok_or(SpotModeError::ArithmeticOverflow {
                            context: "顺延终点计算",
                        })?;
                }
            }
        }

        if resolved_end > self.config.max_sample {
            return Err(SpotModeError::TargetOutOfBounds {
                target_sample: resolved_end,
                min_sample: self.config.min_sample,
                max_sample: self.config.max_sample,
            });
        }

        let delta_samples = i128::from(resolved_start) - i128::from(clip_snapshot.start_sample);
        let (resolved_timecode, sub_frame) =
            self.sample_to_timecode(resolved_start.saturating_add(anchor_offset))?;

        if let Some(record) = self.clips.get_mut(clip_id) {
            record.start_sample = resolved_start;
        }

        Ok(SpotPlacementResult {
            clip_id: clip_id.to_string(),
            anchor_kind: anchor,
            requested_target_sample: requested_target,
            snapped_target_sample: snapped_target,
            resolved_clip_start_sample: resolved_start,
            resolved_clip_end_sample: resolved_end,
            delta_samples,
            resolved_timecode,
            sub_frame,
            was_snapped,
        })
    }

    pub fn spot_batch(
        &mut self,
        requests: &[(String, SpotTargetSpec, SpotSyncAnchorKind)],
        collision: SpotCollisionPolicy,
    ) -> Result<SpotBatchPlan, SpotModeError> {
        let mut placements = BTreeMap::new();
        let mut skipped_locked = BTreeSet::new();
        let mut warnings = Vec::new();

        for (clip_id, target, anchor) in requests {
            let is_locked = self
                .clips
                .get(clip_id)
                .ok_or_else(|| SpotModeError::ClipNotFound {
                    clip_id: clip_id.clone(),
                })?
                .locked;
            if is_locked {
                skipped_locked.insert(clip_id.clone());
                warnings.push(format!("已跳过锁定片段 '{clip_id}'"));
                continue;
            }
            let result = self.spot_clip(clip_id, *target, *anchor, collision)?;
            placements.insert(clip_id.clone(), result);
        }

        Ok(SpotBatchPlan {
            placements,
            skipped_locked,
            warnings,
        })
    }
}

#[cfg(test)]
mod tests;
