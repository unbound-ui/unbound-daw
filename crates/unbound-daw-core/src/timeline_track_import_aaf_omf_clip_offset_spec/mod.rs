use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_GAIN_DB_MILLI: i32 = 24_000;
const MIN_GAIN_DB_MILLI: i32 = -144_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_SAMPLE_RATE: u32 = 8_000;
const BASIS_POINTS_MAX: u16 = 10_000;
const BASIS_POINTS_MAX_U128: u128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExchangeFormat {
    Aaf,
    Omf2,
}

impl ExchangeFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aaf => "AAF",
            Self::Omf2 => "OMF 2.0",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994Drop,
    Fps60,
}

impl TimecodeRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            Self::Fps23976
            | Self::Fps24
            | Self::Fps25
            | Self::Fps2997NonDrop
            | Self::Fps30
            | Self::Fps50
            | Self::Fps60 => 0,
        }
    }

    pub fn fps_rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn samples_per_frame_rational(
        self,
        sample_rate: u32,
    ) -> Result<(u64, u64), ClipOffsetSpecError> {
        validate_sample_rate(sample_rate)?;
        let (fps_num, fps_den) = self.fps_rational();
        let raw_num = u128::from(sample_rate)
            .checked_mul(u128::from(fps_den))
            .ok_or_else(|| {
                ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::ArithmeticOverflow,
                    "计算每帧采样数分子时发生溢出",
                )
            })?;
        let raw_den = u128::from(fps_num);
        let divisor = gcd_u128(raw_num, raw_den);
        let num = u64::try_from(raw_num / divisor).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                "每帧采样数分子超出 64 位整数范围",
            )
        })?;
        let den = u64::try_from(raw_den / divisor).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                "每帧采样数分母超出 64 位整数范围",
            )
        })?;
        Ok((num, den))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: TimecodeRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: TimecodeRate,
    ) -> Result<Self, ClipOffsetSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), ClipOffsetSpecError> {
        if self.hours >= 24 {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                format!("小时值超出有效范围 0..23：{}", self.hours),
            ));
        }
        if self.minutes >= 60 {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                format!("分钟值超出有效范围 0..59：{}", self.minutes),
            ));
        }
        if self.seconds >= 60 {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                format!("秒值超出有效范围 0..59：{}", self.seconds),
            ));
        }
        let nominal = self.rate.nominal_fps();
        if u32::from(self.frames) >= nominal {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                format!("帧号超出标称帧率上限 0..{}：{}", nominal - 1, self.frames),
            ));
        }
        let drop_count = self.rate.drop_frames_per_minute();
        if drop_count > 0 && self.seconds == 0 && !self.minutes.is_multiple_of(10) {
            if u32::from(self.frames) < drop_count {
                return Err(ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::InvalidDropFrame,
                    format!(
                        "丢帧时间码在 {:02}:{:02}:00:{:02} 处非法，非整十分钟必须跳过前 {} 帧",
                        self.hours, self.minutes, self.frames, drop_count
                    ),
                ));
            }
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, ClipOffsetSpecError> {
        self.validate()?;
        let nominal = u64::from(self.rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let base_frames = ((u64::from(self.hours) * 3600
            + u64::from(self.minutes) * 60
            + u64::from(self.seconds))
            * nominal)
            + u64::from(self.frames);
        let drop_count = u64::from(self.rate.drop_frames_per_minute());
        if drop_count == 0 {
            return Ok(base_frames);
        }
        let dropped = drop_count * (total_minutes - total_minutes / 10);
        base_frames.checked_sub(dropped).ok_or_else(|| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidDropFrame,
                "丢帧时间码换算总帧索引时出现下溢",
            )
        })
    }

    pub fn from_frame_index(
        frame_index: u64,
        rate: TimecodeRate,
    ) -> Result<Self, ClipOffsetSpecError> {
        let nominal = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let drop_count = u64::from(rate.drop_frames_per_minute());
            let frames_per_min = nominal * 60 - drop_count;
            let frames_per_10_min = nominal * 600 - drop_count * 9;
            let ten_min_blocks = frame_index / frames_per_10_min;
            let rem = frame_index % frames_per_10_min;
            let extra_drop = if rem < drop_count {
                0
            } else {
                drop_count * ((rem - drop_count) / frames_per_min)
            };
            frame_index
                .checked_add(drop_count * 9 * ten_min_blocks + extra_drop)
                .ok_or_else(|| {
                    ClipOffsetSpecError::new(
                        ClipOffsetErrorKind::ArithmeticOverflow,
                        "丢帧时间码还原帧索引时发生溢出",
                    )
                })?
        } else {
            frame_index
        };
        let frames = u8::try_from(adjusted % nominal).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                "还原后的帧号超出 8 位整数范围",
            )
        })?;
        let total_seconds = adjusted / nominal;
        let seconds = u8::try_from(total_seconds % 60).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                "还原后的秒数超出 8 位整数范围",
            )
        })?;
        let total_minutes = total_seconds / 60;
        let minutes = u8::try_from(total_minutes % 60).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                "还原后的分钟数超出 8 位整数范围",
            )
        })?;
        let hours = total_minutes / 60;
        if hours >= 24 {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                format!("帧索引还原后的小时值超出 24 小时范围：{}", hours),
            ));
        }
        let hours_u8 = u8::try_from(hours).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidTimecode,
                "还原后的小时值超出 8 位整数范围",
            )
        })?;
        Self::new(hours_u8, minutes, seconds, frames, rate)
    }

    pub fn to_samples_with_exactness(
        &self,
        sample_rate: u32,
        rounding: SampleRoundingMode,
    ) -> Result<(u64, bool), ClipOffsetSpecError> {
        let frame_index = self.to_frame_index()?;
        let (num_per_frame, den_per_frame) = self.rate.samples_per_frame_rational(sample_rate)?;
        let numerator = u128::from(frame_index)
            .checked_mul(u128::from(num_per_frame))
            .ok_or_else(|| {
                ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::ArithmeticOverflow,
                    "时间码换算采样点时发生溢出",
                )
            })?;
        let denominator = u128::from(den_per_frame);
        let remainder = numerator % denominator;
        let rounded = divide_round_u128(numerator, denominator, rounding)?;
        let samples = u64::try_from(rounded).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                "换算后的采样点位置超出 64 位整数范围",
            )
        })?;
        Ok((samples, remainder != 0))
    }

    pub fn to_samples(
        &self,
        sample_rate: u32,
        rounding: SampleRoundingMode,
    ) -> Result<u64, ClipOffsetSpecError> {
        let (samples, _) = self.to_samples_with_exactness(sample_rate, rounding)?;
        Ok(samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRoundingMode {
    Floor,
    NearestHalfUp,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceTrimBoundaryPolicy {
    StrictReject,
    ClampToSourceMedia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeOverflowPolicy {
    StrictReject,
    ProportionalScale,
    ClampFadeOutFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
    CustomBezier { control_in: u16, control_out: u16 },
}

impl FadeCurveShape {
    pub fn validate(self) -> Result<(), ClipOffsetSpecError> {
        if let Self::CustomBezier {
            control_in,
            control_out,
        } = self
        {
            if control_in > BASIS_POINTS_MAX || control_out > BASIS_POINTS_MAX {
                return Err(ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::InvalidFadeCurve,
                    format!(
                        "自定义贝塞尔控制点超出万分比范围 0..={}：({}, {})",
                        BASIS_POINTS_MAX, control_in, control_out
                    ),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipFadeSpec {
    pub duration_samples: u64,
    pub curve: FadeCurveShape,
}

impl ClipFadeSpec {
    pub fn new(duration_samples: u64, curve: FadeCurveShape) -> Result<Self, ClipOffsetSpecError> {
        curve.validate()?;
        Ok(Self {
            duration_samples,
            curve,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipOffsetErrorKind {
    InvalidSampleRate,
    InvalidTimecode,
    InvalidDropFrame,
    RateMismatch,
    EmptyIdentifier,
    DuplicateClipId,
    InvalidDuration,
    NegativeTimelineStart,
    SourceTrimOutOfBounds,
    FadeDurationOverflow,
    FadeBelowMinimum,
    InvalidFadeCurve,
    GainOutOfRange,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipOffsetSpecError {
    pub kind: ClipOffsetErrorKind,
    pub message: String,
}

impl ClipOffsetSpecError {
    pub fn new(kind: ClipOffsetErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ClipOffsetSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for ClipOffsetSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MappingWarningCode {
    SubFrameRounded,
    SourceTailClamped,
    HandleExceededAvailableMedia,
    FadeDurationScaled,
    FadeOutClamped,
    FadeInClamped,
    CrossfadeOverlappedPrevious,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingWarning {
    pub clip_id: String,
    pub code: MappingWarningCode,
    pub message: String,
}

impl MappingWarning {
    pub fn new(
        clip_id: impl Into<String>,
        code: MappingWarningCode,
        message: impl Into<String>,
    ) -> Self {
        Self {
            clip_id: clip_id.into(),
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawAafOmfClip {
    pub clip_id: String,
    pub track_name: String,
    pub media_ref_id: String,
    pub record_start_tc: SmpteTimecode,
    pub source_start_samples: u64,
    pub source_duration_samples: u64,
    pub source_total_media_samples: u64,
    pub source_head_handle_samples: u64,
    pub source_tail_handle_samples: u64,
    pub fade_in: Option<ClipFadeSpec>,
    pub fade_out: Option<ClipFadeSpec>,
    pub gain_db_milli: i32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipImportSpecConfig {
    pub format: ExchangeFormat,
    pub session_sample_rate: u32,
    pub session_start_tc: SmpteTimecode,
    pub timeline_offset_samples: i64,
    pub rounding_mode: SampleRoundingMode,
    pub trim_policy: SourceTrimBoundaryPolicy,
    pub fade_policy: FadeOverflowPolicy,
    pub allow_negative_timeline_start: bool,
    pub min_fade_samples: u64,
    pub max_clip_duration_samples: u64,
}

impl ClipImportSpecConfig {
    pub fn validate(&self) -> Result<(), ClipOffsetSpecError> {
        validate_sample_rate(self.session_sample_rate)?;
        self.session_start_tc.validate()?;
        if self.max_clip_duration_samples == 0 {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::InvalidDuration,
                "片段最大允许时长必须大于 0 个采样点",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedTimelineClip {
    pub clip_id: String,
    pub track_name: String,
    pub media_ref_id: String,
    pub timeline_start_samples: u64,
    pub timeline_end_samples: u64,
    pub duration_samples: u64,
    pub source_in_samples: u64,
    pub source_out_samples: u64,
    pub head_handle_available_samples: u64,
    pub tail_handle_available_samples: u64,
    pub fade_in: Option<ClipFadeSpec>,
    pub fade_out: Option<ClipFadeSpec>,
    pub gain_db_milli: i32,
    pub muted: bool,
    pub warnings: Vec<MappingWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackImportReport {
    pub format: ExchangeFormat,
    pub session_sample_rate: u32,
    pub tracks: BTreeMap<String, Vec<MappedTimelineClip>>,
    pub warnings: Vec<MappingWarning>,
    pub total_clips: usize,
    pub total_warnings: usize,
    pub unique_media_refs: BTreeSet<String>,
    pub earliest_start_samples: Option<u64>,
    pub latest_end_samples: Option<u64>,
}

pub fn map_single_clip(
    clip: &RawAafOmfClip,
    config: &ClipImportSpecConfig,
) -> Result<MappedTimelineClip, ClipOffsetSpecError> {
    config.validate()?;
    validate_non_empty(&clip.clip_id, "片段标识")?;
    validate_non_empty(&clip.track_name, "音轨名称")?;
    validate_non_empty(&clip.media_ref_id, "源媒体引用标识")?;

    if clip.record_start_tc.rate != config.session_start_tc.rate {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::RateMismatch,
            format!("片段 {} 的时间码帧率与工程起始帧率不一致", clip.clip_id),
        ));
    }
    if clip.gain_db_milli < MIN_GAIN_DB_MILLI || clip.gain_db_milli > MAX_GAIN_DB_MILLI {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::GainOutOfRange,
            format!(
                "片段 {} 的增益值 {} mB 超出有效范围 {}..={} mB",
                clip.clip_id, clip.gain_db_milli, MIN_GAIN_DB_MILLI, MAX_GAIN_DB_MILLI
            ),
        ));
    }
    if clip.source_duration_samples == 0 {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::InvalidDuration,
            format!("片段 {} 的源时长必须大于 0 个采样点", clip.clip_id),
        ));
    }
    if clip.source_duration_samples > config.max_clip_duration_samples {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::InvalidDuration,
            format!(
                "片段 {} 的源时长 {} 超过配置上限 {}",
                clip.clip_id, clip.source_duration_samples, config.max_clip_duration_samples
            ),
        ));
    }

    let mut warnings = Vec::new();
    let (record_samples, record_inexact) = clip
        .record_start_tc
        .to_samples_with_exactness(config.session_sample_rate, config.rounding_mode)?;
    let (session_samples, session_inexact) = config
        .session_start_tc
        .to_samples_with_exactness(config.session_sample_rate, config.rounding_mode)?;
    if record_inexact || session_inexact {
        warnings.push(MappingWarning::new(
            clip.clip_id.clone(),
            MappingWarningCode::SubFrameRounded,
            format!("片段 {} 的时间码换算存在亚帧取整", clip.clip_id),
        ));
    }

    let relative_samples = i128::from(record_samples) - i128::from(session_samples);
    let shifted_start = relative_samples
        .checked_add(i128::from(config.timeline_offset_samples))
        .ok_or_else(|| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                format!("片段 {} 计算时间线起始偏移时发生溢出", clip.clip_id),
            )
        })?;
    let timeline_start_samples = if shifted_start < 0 {
        if config.allow_negative_timeline_start {
            0
        } else {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::NegativeTimelineStart,
                format!(
                    "片段 {} 映射后的时间线起始位置为负值（{} 采样点）",
                    clip.clip_id, shifted_start
                ),
            ));
        }
    } else {
        u64::try_from(shifted_start).map_err(|_| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                format!("片段 {} 的时间线起始位置超出 64 位整数范围", clip.clip_id),
            )
        })?
    };

    let (source_in_samples, source_out_samples, duration_samples, tail_clamped) =
        resolve_source_trim(clip, config.trim_policy)?;
    if tail_clamped {
        warnings.push(MappingWarning::new(
            clip.clip_id.clone(),
            MappingWarningCode::SourceTailClamped,
            format!(
                "片段 {} 的源裁剪结束点超出源媒体总长度，已裁剪至 {} 采样点",
                clip.clip_id, source_out_samples
            ),
        ));
    }

    let (head_handle_available_samples, tail_handle_available_samples, handle_clamped) =
        compute_effective_handle_limits(
            source_in_samples,
            source_out_samples,
            clip.source_total_media_samples,
            clip.source_head_handle_samples,
            clip.source_tail_handle_samples,
        );
    if handle_clamped {
        warnings.push(MappingWarning::new(
            clip.clip_id.clone(),
            MappingWarningCode::HandleExceededAvailableMedia,
            format!(
                "片段 {} 的前后句柄长度超出可用源媒体余量，已收敛至 ({}, {})",
                clip.clip_id, head_handle_available_samples, tail_handle_available_samples
            ),
        ));
    }

    let (fade_in, fade_out, mut fade_warnings) = resolve_fades(clip, duration_samples, config)?;
    warnings.append(&mut fade_warnings);

    let timeline_end_samples = timeline_start_samples
        .checked_add(duration_samples)
        .ok_or_else(|| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                format!("片段 {} 计算时间线结束位置时发生溢出", clip.clip_id),
            )
        })?;

    Ok(MappedTimelineClip {
        clip_id: clip.clip_id.clone(),
        track_name: clip.track_name.clone(),
        media_ref_id: clip.media_ref_id.clone(),
        timeline_start_samples,
        timeline_end_samples,
        duration_samples,
        source_in_samples,
        source_out_samples,
        head_handle_available_samples,
        tail_handle_available_samples,
        fade_in,
        fade_out,
        gain_db_milli: clip.gain_db_milli,
        muted: clip.muted,
        warnings,
    })
}

pub fn map_track_import_batch(
    clips: &[RawAafOmfClip],
    config: &ClipImportSpecConfig,
) -> Result<TrackImportReport, ClipOffsetSpecError> {
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut tracks: BTreeMap<String, Vec<MappedTimelineClip>> = BTreeMap::new();
    let mut unique_media_refs = BTreeSet::new();
    let mut all_warnings = Vec::new();
    let mut earliest_start_samples: Option<u64> = None;
    let mut latest_end_samples: Option<u64> = None;

    for raw in clips {
        if !seen_ids.insert(raw.clip_id.clone()) {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::DuplicateClipId,
                format!("批次中存在重复的片段标识：{}", raw.clip_id),
            ));
        }
        let mapped = map_single_clip(raw, config)?;
        unique_media_refs.insert(mapped.media_ref_id.clone());
        earliest_start_samples = Some(match earliest_start_samples {
            Some(prev) => prev.min(mapped.timeline_start_samples),
            None => mapped.timeline_start_samples,
        });
        latest_end_samples = Some(match latest_end_samples {
            Some(prev) => prev.max(mapped.timeline_end_samples),
            None => mapped.timeline_end_samples,
        });
        all_warnings.extend(mapped.warnings.iter().cloned());
        tracks
            .entry(mapped.track_name.clone())
            .or_default()
            .push(mapped);
    }

    for track_clips in tracks.values_mut() {
        track_clips.sort_by(|a, b| {
            (a.timeline_start_samples, a.timeline_end_samples, &a.clip_id).cmp(&(
                b.timeline_start_samples,
                b.timeline_end_samples,
                &b.clip_id,
            ))
        });
        let mut prev_end: Option<u64> = None;
        for clip in track_clips.iter_mut() {
            if let Some(end) = prev_end {
                if clip.timeline_start_samples < end {
                    let warning = MappingWarning::new(
                        clip.clip_id.clone(),
                        MappingWarningCode::CrossfadeOverlappedPrevious,
                        format!(
                            "片段 {} 与同轨前一片段存在 {} 个采样点的重叠",
                            clip.clip_id,
                            end - clip.timeline_start_samples
                        ),
                    );
                    all_warnings.push(warning.clone());
                    clip.warnings.push(warning);
                }
            }
            prev_end = Some(match prev_end {
                Some(end) => end.max(clip.timeline_end_samples),
                None => clip.timeline_end_samples,
            });
        }
    }

    let total_warnings = all_warnings.len();
    Ok(TrackImportReport {
        format: config.format,
        session_sample_rate: config.session_sample_rate,
        tracks,
        warnings: all_warnings,
        total_clips: clips.len(),
        total_warnings,
        unique_media_refs,
        earliest_start_samples,
        latest_end_samples,
    })
}

pub fn compute_effective_handle_limits(
    source_in: u64,
    source_out: u64,
    total_media: u64,
    requested_head: u64,
    requested_tail: u64,
) -> (u64, u64, bool) {
    let available_head = source_in.min(requested_head);
    let max_tail = total_media.saturating_sub(source_out);
    let available_tail = max_tail.min(requested_tail);
    let clamped = available_head < requested_head || available_tail < requested_tail;
    (available_head, available_tail, clamped)
}

pub fn evaluate_fade_gain_bp(
    curve: FadeCurveShape,
    position_bp: u16,
    is_fade_out: bool,
) -> Result<u16, ClipOffsetSpecError> {
    curve.validate()?;
    if position_bp > BASIS_POINTS_MAX {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::InvalidFadeCurve,
            format!(
                "淡入淡出采样位置超出万分比范围 0..={}：{}",
                BASIS_POINTS_MAX, position_bp
            ),
        ));
    }
    let t = if is_fade_out {
        BASIS_POINTS_MAX - position_bp
    } else {
        position_bp
    };
    let t_u128 = u128::from(t);
    let gain_u128 = match curve {
        FadeCurveShape::Linear => t_u128,
        FadeCurveShape::EqualPower => isqrt_u128(t_u128 * BASIS_POINTS_MAX_U128),
        FadeCurveShape::SCurve => {
            let t2 = t_u128 * t_u128;
            let numerator = t2 * (3 * BASIS_POINTS_MAX_U128 - 2 * t_u128);
            numerator / (BASIS_POINTS_MAX_U128 * BASIS_POINTS_MAX_U128)
        }
        FadeCurveShape::Exponential => (t_u128 * t_u128) / BASIS_POINTS_MAX_U128,
        FadeCurveShape::Logarithmic => {
            let inv = BASIS_POINTS_MAX_U128 - t_u128;
            BASIS_POINTS_MAX_U128 - (inv * inv) / BASIS_POINTS_MAX_U128
        }
        FadeCurveShape::CustomBezier {
            control_in,
            control_out,
        } => {
            let p1 = u128::from(control_in);
            let p2 = u128::from(control_out);
            let inv = BASIS_POINTS_MAX_U128 - t_u128;
            let denom = BASIS_POINTS_MAX_U128 * BASIS_POINTS_MAX_U128 * BASIS_POINTS_MAX_U128;
            let term1 = 3 * inv * inv * t_u128 * p1;
            let term2 = 3 * inv * t_u128 * t_u128 * p2;
            let term3 = t_u128 * t_u128 * t_u128 * BASIS_POINTS_MAX_U128;
            (term1 + term2 + term3) / denom
        }
    };
    let clamped = gain_u128.min(BASIS_POINTS_MAX_U128);
    u16::try_from(clamped).map_err(|_| {
        ClipOffsetSpecError::new(
            ClipOffsetErrorKind::InvalidFadeCurve,
            "淡入淡出增益值超出万分比范围",
        )
    })
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), ClipOffsetSpecError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::InvalidSampleRate,
            format!(
                "采样率超出有效范围 {}..={} Hz：{}",
                MIN_SAMPLE_RATE, MAX_SAMPLE_RATE, sample_rate
            ),
        ));
    }
    Ok(())
}

fn validate_non_empty(value: &str, label: &str) -> Result<(), ClipOffsetSpecError> {
    if value.trim().is_empty() {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::EmptyIdentifier,
            format!("{}不能为空", label),
        ));
    }
    Ok(())
}

fn resolve_source_trim(
    clip: &RawAafOmfClip,
    policy: SourceTrimBoundaryPolicy,
) -> Result<(u64, u64, u64, bool), ClipOffsetSpecError> {
    if clip.source_start_samples >= clip.source_total_media_samples {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::SourceTrimOutOfBounds,
            format!(
                "片段 {} 的源入点 {} 超出或等于源媒体总长度 {}",
                clip.clip_id, clip.source_start_samples, clip.source_total_media_samples
            ),
        ));
    }
    let raw_end = clip
        .source_start_samples
        .checked_add(clip.source_duration_samples)
        .ok_or_else(|| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                format!("片段 {} 计算源出点时发生溢出", clip.clip_id),
            )
        })?;
    if raw_end <= clip.source_total_media_samples {
        return Ok((
            clip.source_start_samples,
            raw_end,
            clip.source_duration_samples,
            false,
        ));
    }
    match policy {
        SourceTrimBoundaryPolicy::StrictReject => Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::SourceTrimOutOfBounds,
            format!(
                "片段 {} 的源出点 {} 超出源媒体总长度 {}",
                clip.clip_id, raw_end, clip.source_total_media_samples
            ),
        )),
        SourceTrimBoundaryPolicy::ClampToSourceMedia => {
            let clamped_end = clip.source_total_media_samples;
            let clamped_dur = clamped_end - clip.source_start_samples;
            if clamped_dur == 0 {
                return Err(ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::InvalidDuration,
                    format!("片段 {} 裁剪后的有效时长为 0", clip.clip_id),
                ));
            }
            Ok((clip.source_start_samples, clamped_end, clamped_dur, true))
        }
    }
}

fn resolve_fades(
    clip: &RawAafOmfClip,
    duration_samples: u64,
    config: &ClipImportSpecConfig,
) -> Result<
    (
        Option<ClipFadeSpec>,
        Option<ClipFadeSpec>,
        Vec<MappingWarning>,
    ),
    ClipOffsetSpecError,
> {
    let mut warnings = Vec::new();
    let mut fade_in = clip.fade_in;
    let mut fade_out = clip.fade_out;

    if let Some(fi) = fade_in {
        fi.curve.validate()?;
        if fi.duration_samples < config.min_fade_samples {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::FadeBelowMinimum,
                format!(
                    "片段 {} 的淡入时长 {} 小于最小允许值 {}",
                    clip.clip_id, fi.duration_samples, config.min_fade_samples
                ),
            ));
        }
    }
    if let Some(fo) = fade_out {
        fo.curve.validate()?;
        if fo.duration_samples < config.min_fade_samples {
            return Err(ClipOffsetSpecError::new(
                ClipOffsetErrorKind::FadeBelowMinimum,
                format!(
                    "片段 {} 的淡出时长 {} 小于最小允许值 {}",
                    clip.clip_id, fo.duration_samples, config.min_fade_samples
                ),
            ));
        }
    }

    let in_len = fade_in.map_or(0, |f| f.duration_samples);
    let out_len = fade_out.map_or(0, |f| f.duration_samples);
    let total_fade = in_len.checked_add(out_len).ok_or_else(|| {
        ClipOffsetSpecError::new(
            ClipOffsetErrorKind::ArithmeticOverflow,
            format!("片段 {} 计算淡入淡出总时长时发生溢出", clip.clip_id),
        )
    })?;

    if total_fade > duration_samples {
        match config.fade_policy {
            FadeOverflowPolicy::StrictReject => {
                return Err(ClipOffsetSpecError::new(
                    ClipOffsetErrorKind::FadeDurationOverflow,
                    format!(
                        "片段 {} 的淡入淡出总时长 {} 超过片段有效时长 {}",
                        clip.clip_id, total_fade, duration_samples
                    ),
                ));
            }
            FadeOverflowPolicy::ProportionalScale => {
                let scaled_in = u64::try_from(
                    (u128::from(in_len) * u128::from(duration_samples)) / u128::from(total_fade),
                )
                .map_err(|_| {
                    ClipOffsetSpecError::new(
                        ClipOffsetErrorKind::ArithmeticOverflow,
                        "等比例缩放淡入时长时发生溢出",
                    )
                })?;
                let scaled_out = if fade_out.is_some() {
                    duration_samples.saturating_sub(scaled_in)
                } else {
                    0
                };
                if let Some(fi) = fade_in.as_mut() {
                    fi.duration_samples = scaled_in;
                }
                if let Some(fo) = fade_out.as_mut() {
                    fo.duration_samples = scaled_out;
                }
                warnings.push(MappingWarning::new(
                    clip.clip_id.clone(),
                    MappingWarningCode::FadeDurationScaled,
                    format!(
                        "片段 {} 的淡入淡出已按比例缩放至 ({}, {}) 采样点",
                        clip.clip_id, scaled_in, scaled_out
                    ),
                ));
            }
            FadeOverflowPolicy::ClampFadeOutFirst => {
                let mut remaining = duration_samples;
                if let Some(fi) = fade_in.as_mut() {
                    if fi.duration_samples > remaining {
                        fi.duration_samples = remaining;
                        warnings.push(MappingWarning::new(
                            clip.clip_id.clone(),
                            MappingWarningCode::FadeInClamped,
                            format!(
                                "片段 {} 的淡入时长已截断为 {} 采样点",
                                clip.clip_id, fi.duration_samples
                            ),
                        ));
                    }
                    remaining = remaining.saturating_sub(fi.duration_samples);
                }
                if let Some(fo) = fade_out.as_mut() {
                    if fo.duration_samples > remaining {
                        fo.duration_samples = remaining;
                        warnings.push(MappingWarning::new(
                            clip.clip_id.clone(),
                            MappingWarningCode::FadeOutClamped,
                            format!(
                                "片段 {} 的淡出时长已截断为 {} 采样点",
                                clip.clip_id, fo.duration_samples
                            ),
                        ));
                    }
                }
            }
        }
    }

    Ok((fade_in, fade_out, warnings))
}

fn divide_round_u128(
    numerator: u128,
    denominator: u128,
    rounding: SampleRoundingMode,
) -> Result<u128, ClipOffsetSpecError> {
    if denominator == 0 {
        return Err(ClipOffsetSpecError::new(
            ClipOffsetErrorKind::ArithmeticOverflow,
            "整除运算出现零分母",
        ));
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 {
        return Ok(quotient);
    }
    match rounding {
        SampleRoundingMode::Floor => Ok(quotient),
        SampleRoundingMode::Ceil => quotient.checked_add(1).ok_or_else(|| {
            ClipOffsetSpecError::new(
                ClipOffsetErrorKind::ArithmeticOverflow,
                "向上取整时发生溢出",
            )
        }),
        SampleRoundingMode::NearestHalfUp => {
            if remainder.saturating_mul(2) >= denominator {
                quotient.checked_add(1).ok_or_else(|| {
                    ClipOffsetSpecError::new(
                        ClipOffsetErrorKind::ArithmeticOverflow,
                        "四舍五入取整时发生溢出",
                    )
                })
            } else {
                Ok(quotient)
            }
        }
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let temp = a % b;
        a = b;
        b = temp;
    }
    if a == 0 { 1 } else { a }
}

fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x0 = n / 2;
    let mut x1 = (x0 + n / x0) / 2;
    while x1 < x0 {
        x0 = x1;
        x1 = (x0 + n / x0) / 2;
    }
    x0
}

#[cfg(test)]
mod tests;
