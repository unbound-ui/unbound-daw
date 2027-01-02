use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_GAIN_DB: f64 = -144.0;
const EPSILON_LINEAR: f64 = 1.0e-12;
const EPSILON_F64: f64 = 1.0e-9;
const AAF_DEFAULT_DENOMINATOR: u64 = 1_000_000;
const OMF_SIGNED_SCALE_MAX: f64 = 32_767.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterchangeFormat {
    Omf,
    Aaf,
    Cmx3600Edl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps48,
    Fps50,
    Fps5994Drop,
    Fps5994NonDrop,
    Fps60,
}

impl TimecodeRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps5994NonDrop | Self::Fps60 => 60,
        }
    }

    pub fn exact_rate_rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop | Self::Fps5994NonDrop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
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

    pub fn frames_to_samples(
        self,
        frame_index: u64,
        sample_rate_hz: u64,
    ) -> Result<u64, EdlSpecError> {
        if sample_rate_hz == 0 {
            return Err(EdlSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let (num, den) = self.exact_rate_rational();
        let numerator = (frame_index as u128) * (sample_rate_hz as u128) * (den as u128);
        let denom = num as u128;
        let rounded = (numerator + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| EdlSpecError::NumericOverflow {
            context: String::from("帧索引换算为采样点"),
        })
    }

    pub fn samples_to_frames(
        self,
        sample_index: u64,
        sample_rate_hz: u64,
    ) -> Result<u64, EdlSpecError> {
        if sample_rate_hz == 0 {
            return Err(EdlSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let (num, den) = self.exact_rate_rational();
        let numerator = (sample_index as u128) * (num as u128);
        let denom = (sample_rate_hz as u128) * (den as u128);
        let rounded = (numerator + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| EdlSpecError::NumericOverflow {
            context: String::from("采样点换算为帧索引"),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: TimecodeRate,
}

impl SmpteTimecode {
    pub fn validate(self) -> Result<(), EdlSpecError> {
        if self.hours >= 24 || self.minutes >= 60 || self.seconds >= 60 {
            return Err(EdlSpecError::InvalidTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
                reason: String::from("时分秒超出合法范围"),
            });
        }
        let nominal = self.rate.nominal_fps();
        if u32::from(self.frames) >= nominal {
            return Err(EdlSpecError::InvalidTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
                reason: String::from("帧号超出帧率上限"),
            });
        }
        let drop = self.rate.drop_frames_per_minute();
        if drop > 0
            && self.seconds == 0
            && (self.minutes % 10) != 0
            && u64::from(self.frames) < drop
        {
            return Err(EdlSpecError::InvalidTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
                reason: String::from("丢帧时间码在非十分整分钟的零秒处不能使用被丢弃的帧号"),
            });
        }
        Ok(())
    }

    pub fn to_frame_index(self) -> Result<u64, EdlSpecError> {
        self.validate()?;
        let nominal = u64::from(self.rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let linear_frames = ((u64::from(self.hours) * 3600)
            + (u64::from(self.minutes) * 60)
            + u64::from(self.seconds))
            * nominal
            + u64::from(self.frames);
        let drop = self.rate.drop_frames_per_minute();
        if drop == 0 {
            return Ok(linear_frames);
        }
        let dropped = drop * (total_minutes - (total_minutes / 10));
        linear_frames
            .checked_sub(dropped)
            .ok_or_else(|| EdlSpecError::NumericOverflow {
                context: String::from("丢帧时间码转帧索引下溢"),
            })
    }

    pub fn from_frame_index(frame_index: u64, rate: TimecodeRate) -> Result<Self, EdlSpecError> {
        let nominal = u64::from(rate.nominal_fps());
        let drop = rate.drop_frames_per_minute();
        let adjusted = if drop == 0 {
            frame_index
        } else {
            let frames_per_hour = nominal * 3600 - drop * 54;
            let frames_per_24h = frames_per_hour * 24;
            let wrapped = frame_index % frames_per_24h;
            let frames_per_10min = nominal * 600 - drop * 9;
            let frames_per_min = nominal * 60 - drop;
            let d = wrapped / frames_per_10min;
            let m = wrapped % frames_per_10min;
            if m < drop {
                wrapped + drop * 9 * d
            } else {
                wrapped + drop * 9 * d + drop * ((m - drop) / frames_per_min)
            }
        };
        let frames_per_day = nominal * 86_400;
        let clamped = adjusted % frames_per_day;
        let f = (clamped % nominal) as u8;
        let total_seconds = clamped / nominal;
        let s = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let min = (total_minutes % 60) as u8;
        let h = ((total_minutes / 60) % 24) as u8;
        let tc = Self {
            hours: h,
            minutes: min,
            seconds: s,
            frames: f,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn offset_by_frames(self, delta_frames: i64) -> Result<Self, EdlSpecError> {
        let base = self.to_frame_index()? as i128;
        let shifted = base + i128::from(delta_frames);
        if shifted < 0 {
            return Err(EdlSpecError::NegativeTimecodeOffset {
                frame_offset: shifted,
            });
        }
        let target = u64::try_from(shifted).map_err(|_| EdlSpecError::NumericOverflow {
            context: String::from("时间码帧偏移"),
        })?;
        Self::from_frame_index(target, self.rate)
    }

    pub fn to_samples(self, sample_rate_hz: u64) -> Result<u64, EdlSpecError> {
        let idx = self.to_frame_index()?;
        self.rate.frames_to_samples(idx, sample_rate_hz)
    }

    pub fn format_canonical(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullMode {
    None,
    PullUp01Pct,
    PullDown01Pct,
    PalSpeedUp,
    PalSlowDown,
}

impl PullMode {
    pub fn ratio_rational(self) -> (u128, u128) {
        match self {
            Self::None => (1, 1),
            Self::PullUp01Pct => (1_001, 1_000),
            Self::PullDown01Pct => (1_000, 1_001),
            Self::PalSpeedUp => (25, 24),
            Self::PalSlowDown => (24, 25),
        }
    }

    pub fn apply_to_samples(self, samples: u64) -> Result<u64, EdlSpecError> {
        let (num, den) = self.ratio_rational();
        let numerator = u128::from(samples) * num;
        let rounded = (numerator + den / 2) / den;
        u64::try_from(rounded).map_err(|_| EdlSpecError::NumericOverflow {
            context: String::from("上拉下拉变速采样点换算"),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimecodeOffsetPolicy {
    pub source_origin: SmpteTimecode,
    pub target_origin: SmpteTimecode,
    pub sample_rate_hz: u64,
    pub pull_mode: PullMode,
    pub subframe_rounding_samples: u64,
}

impl TimecodeOffsetPolicy {
    pub fn validate(&self) -> Result<(), EdlSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(EdlSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.source_origin.validate()?;
        self.target_origin.validate()?;
        Ok(())
    }

    pub fn convert_timeline_sample(&self, source_sample: u64) -> Result<i128, EdlSpecError> {
        self.validate()?;
        let source_origin_samples = self.source_origin.to_samples(self.sample_rate_hz)?;
        let target_origin_samples = self.target_origin.to_samples(self.sample_rate_hz)?;
        let rel = i128::from(source_sample) - i128::from(source_origin_samples);
        let (num, den) = self.pull_mode.ratio_rational();
        let scaled = if rel >= 0 {
            ((rel as u128) * num + den / 2) / den
        } else {
            let abs_rel = rel.unsigned_abs();
            let mag = (abs_rel * num + den / 2) / den;
            return Ok(i128::from(target_origin_samples) - (mag as i128));
        };
        let mut target = i128::from(target_origin_samples) + (scaled as i128);
        if self.subframe_rounding_samples > 1 {
            let step = i128::from(self.subframe_rounding_samples);
            let half = step / 2;
            target = ((target + half) / step) * step;
        }
        Ok(target)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainRepresentation {
    Linear,
    Decibels,
    AafRational,
    OmfSignedScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeShape {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
    FastStart,
    SlowStart,
}

impl FadeShape {
    pub fn evaluate_normalized(self, position: f64) -> Result<f64, EdlSpecError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(EdlSpecError::InvalidFadePosition { position });
        }
        let val = match self {
            Self::Linear => position,
            Self::EqualPower => (position * core::f64::consts::FRAC_PI_2).sin(),
            Self::SCurve => position * position * (3.0 - 2.0 * position),
            Self::Exponential => {
                if position <= EPSILON_F64 {
                    0.0
                } else {
                    position.powf(2.5)
                }
            }
            Self::Logarithmic => {
                if position >= 1.0 - EPSILON_F64 {
                    1.0
                } else {
                    (1.0 + 9.0 * position).log10()
                }
            }
            Self::FastStart => position.sqrt(),
            Self::SlowStart => position * position,
        };
        Ok(val.clamp(0.0, 1.0))
    }

    pub fn map_for_format(self, target_format: InterchangeFormat) -> (Self, bool) {
        match target_format {
            InterchangeFormat::Aaf => (self, false),
            InterchangeFormat::Omf => match self {
                Self::Linear | Self::EqualPower | Self::SCurve => (self, false),
                Self::Exponential | Self::SlowStart => (Self::SCurve, true),
                Self::Logarithmic | Self::FastStart => (Self::EqualPower, true),
            },
            InterchangeFormat::Cmx3600Edl => match self {
                Self::Linear => (Self::Linear, false),
                _ => (Self::Linear, true),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeSpec {
    pub shape: FadeShape,
    pub duration_samples: u64,
    pub curve_tension: f64,
}

impl FadeSpec {
    pub fn validate(&self) -> Result<(), EdlSpecError> {
        if !self.curve_tension.is_finite() || !(0.0..=1.0).contains(&self.curve_tension) {
            return Err(EdlSpecError::InvalidCurveTension {
                tension: self.curve_tension,
            });
        }
        Ok(())
    }

    pub fn gain_at_sample(
        &self,
        offset_samples: u64,
        is_fade_in: bool,
    ) -> Result<f64, EdlSpecError> {
        self.validate()?;
        if self.duration_samples == 0 {
            return Ok(1.0);
        }
        let clamped_offset = offset_samples.min(self.duration_samples);
        let raw_pos = (clamped_offset as f64) / (self.duration_samples as f64);
        let shaped = self.shape.evaluate_normalized(raw_pos)?;
        let blended = raw_pos * (1.0 - self.curve_tension) + shaped * self.curve_tension;
        if is_fade_in {
            Ok(blended.clamp(0.0, 1.0))
        } else {
            Ok((1.0 - blended).clamp(0.0, 1.0))
        }
    }
}

pub fn linear_to_db(linear: f64) -> Result<f64, EdlSpecError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(EdlSpecError::InvalidGainValue {
            value: linear,
            reason: String::from("线性增益必须为非负有限实数"),
        });
    }
    if linear <= EPSILON_LINEAR {
        return Ok(MIN_GAIN_DB);
    }
    Ok((20.0 * linear.log10()).max(MIN_GAIN_DB))
}

pub fn db_to_linear(db: f64) -> Result<f64, EdlSpecError> {
    if !db.is_finite() {
        return Err(EdlSpecError::InvalidGainValue {
            value: db,
            reason: String::from("分贝增益必须为有限实数"),
        });
    }
    if db <= MIN_GAIN_DB {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn to_linear_gain(repr: GainRepresentation, value: f64) -> Result<f64, EdlSpecError> {
    if !value.is_finite() {
        return Err(EdlSpecError::InvalidGainValue {
            value,
            reason: String::from("增益数值必须为有限实数"),
        });
    }
    match repr {
        GainRepresentation::Linear => {
            if value < 0.0 {
                return Err(EdlSpecError::InvalidGainValue {
                    value,
                    reason: String::from("线性增益不能为负数"),
                });
            }
            Ok(value)
        }
        GainRepresentation::Decibels => db_to_linear(value),
        GainRepresentation::AafRational => {
            if value < 0.0 {
                return Err(EdlSpecError::InvalidGainValue {
                    value,
                    reason: String::from("AAF 有理增益不能为负数"),
                });
            }
            Ok(value)
        }
        GainRepresentation::OmfSignedScale => {
            if value < 0.0 {
                return Err(EdlSpecError::InvalidGainValue {
                    value,
                    reason: String::from("OMF 缩放增益不能为负数"),
                });
            }
            Ok(value / OMF_SIGNED_SCALE_MAX)
        }
    }
}

pub fn from_linear_gain(repr: GainRepresentation, linear: f64) -> Result<f64, EdlSpecError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(EdlSpecError::InvalidGainValue {
            value: linear,
            reason: String::from("线性增益必须为非负有限实数"),
        });
    }
    match repr {
        GainRepresentation::Linear => Ok(linear),
        GainRepresentation::Decibels => linear_to_db(linear),
        GainRepresentation::AafRational => {
            let scaled = (linear * (AAF_DEFAULT_DENOMINATOR as f64)).round();
            Ok(scaled / (AAF_DEFAULT_DENOMINATOR as f64))
        }
        GainRepresentation::OmfSignedScale => {
            let scaled = (linear * OMF_SIGNED_SCALE_MAX).round();
            Ok(scaled.clamp(0.0, OMF_SIGNED_SCALE_MAX))
        }
    }
}

pub fn convert_gain(
    value: f64,
    from: GainRepresentation,
    to: GainRepresentation,
) -> Result<f64, EdlSpecError> {
    let linear = to_linear_gain(from, value)?;
    from_linear_gain(to, linear)
}

pub fn effective_gain_db(
    clip_gain_db: f64,
    automation_gain_db: f64,
    master_trim_db: f64,
    max_safe_gain_db: f64,
) -> Result<f64, EdlSpecError> {
    if !clip_gain_db.is_finite()
        || !automation_gain_db.is_finite()
        || !master_trim_db.is_finite()
        || !max_safe_gain_db.is_finite()
    {
        return Err(EdlSpecError::InvalidGainValue {
            value: clip_gain_db,
            reason: String::from("叠加增益参数存在非有限值"),
        });
    }
    let combined = (clip_gain_db + automation_gain_db + master_trim_db).max(MIN_GAIN_DB);
    if combined > max_safe_gain_db {
        return Err(EdlSpecError::GainExceedsSafetyCeiling {
            computed_db: combined,
            ceiling_db: max_safe_gain_db,
        });
    }
    Ok(combined)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Mono,
    Stereo,
    Surround51,
    Bus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdlClipEvent {
    pub event_id: String,
    pub track_id: String,
    pub source_reel: String,
    pub source_in_sample: u64,
    pub source_out_sample: u64,
    pub record_in_sample: u64,
    pub record_out_sample: u64,
    pub gain_db: f64,
    pub phase_inverted: bool,
    pub fade_in: Option<FadeSpec>,
    pub fade_out: Option<FadeSpec>,
    pub handles_head_samples: u64,
    pub handles_tail_samples: u64,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdlConversionWarning {
    pub event_id: String,
    pub code: String,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdlProjectDocument {
    pub project_name: String,
    pub source_format: InterchangeFormat,
    pub sample_rate_hz: u64,
    pub timecode_rate: TimecodeRate,
    pub origin: SmpteTimecode,
    pub track_kinds: BTreeMap<String, TrackKind>,
    pub events: Vec<EdlClipEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdlConversionPlan {
    pub target_format: InterchangeFormat,
    pub offset_policy: TimecodeOffsetPolicy,
    pub target_gain_repr: GainRepresentation,
    pub max_safe_gain_db: f64,
    pub clamp_negative_timeline: bool,
    pub preserve_handles: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConvertedClipEvent {
    pub event_id: String,
    pub track_id: String,
    pub source_reel: String,
    pub target_record_in_sample: u64,
    pub target_record_out_sample: u64,
    pub target_record_in_tc: SmpteTimecode,
    pub target_record_out_tc: SmpteTimecode,
    pub target_gain_value: f64,
    pub target_gain_db: f64,
    pub target_fade_in: Option<FadeSpec>,
    pub target_fade_out: Option<FadeSpec>,
    pub phase_inverted: bool,
    pub retained_head_handle_samples: u64,
    pub retained_tail_handle_samples: u64,
    pub lossy_fade_mapped: bool,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdlConversionReport {
    pub project_name: String,
    pub source_format: InterchangeFormat,
    pub target_format: InterchangeFormat,
    pub converted_events: Vec<ConvertedClipEvent>,
    pub warnings: Vec<EdlConversionWarning>,
    pub touched_tracks: BTreeSet<String>,
    pub max_applied_gain_db: f64,
    pub total_timeline_span_samples: u64,
    pub lossy_event_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EdlSpecError {
    EmptyProjectName,
    InvalidSampleRate {
        sample_rate_hz: u64,
    },
    InvalidTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        reason: String,
    },
    NegativeTimecodeOffset {
        frame_offset: i128,
    },
    NegativeTimelinePosition {
        event_id: String,
        target_sample: i128,
    },
    InvalidClipWindow {
        event_id: String,
        start_sample: u64,
        end_sample: u64,
    },
    InvalidFadePosition {
        position: f64,
    },
    InvalidCurveTension {
        tension: f64,
    },
    FadeExceedsClipLength {
        event_id: String,
        fade_total_samples: u64,
        clip_samples: u64,
    },
    InvalidGainValue {
        value: f64,
        reason: String,
    },
    GainExceedsSafetyCeiling {
        computed_db: f64,
        ceiling_db: f64,
    },
    DuplicateEventId {
        event_id: String,
    },
    UnknownTrackId {
        event_id: String,
        track_id: String,
    },
    NumericOverflow {
        context: String,
    },
}

impl fmt::Display for EdlSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{} Hz", sample_rate_hz)
            }
            Self::InvalidTimecode {
                hours,
                minutes,
                seconds,
                frames,
                reason,
            } => write!(
                f,
                "无效的时间码 {:02}:{:02}:{:02}:{:02}：{}",
                hours, minutes, seconds, frames, reason
            ),
            Self::NegativeTimecodeOffset { frame_offset } => {
                write!(f, "时间码偏移后出现负帧号：{}", frame_offset)
            }
            Self::NegativeTimelinePosition {
                event_id,
                target_sample,
            } => write!(
                f,
                "剪辑事件 {} 转换后的时间轴位置为负采样点：{}",
                event_id, target_sample
            ),
            Self::InvalidClipWindow {
                event_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "剪辑事件 {} 的区间非法：起点 {} 不小于终点 {}",
                event_id, start_sample, end_sample
            ),
            Self::InvalidFadePosition { position } => {
                write!(f, "淡化归一化位置越界：{}，须位于 [0.0, 1.0]", position)
            }
            Self::InvalidCurveTension { tension } => {
                write!(f, "淡化曲线张力越界：{}，须位于 [0.0, 1.0]", tension)
            }
            Self::FadeExceedsClipLength {
                event_id,
                fade_total_samples,
                clip_samples,
            } => write!(
                f,
                "剪辑事件 {} 的淡入淡出总长度 {} 超过片段长度 {}",
                event_id, fade_total_samples, clip_samples
            ),
            Self::InvalidGainValue { value, reason } => {
                write!(f, "无效的增益值 {}：{}", value, reason)
            }
            Self::GainExceedsSafetyCeiling {
                computed_db,
                ceiling_db,
            } => write!(
                f,
                "合成增益 {:.2} dB 超过安全上限 {:.2} dB",
                computed_db, ceiling_db
            ),
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的剪辑事件编号：{}", event_id)
            }
            Self::UnknownTrackId { event_id, track_id } => {
                write!(
                    f,
                    "剪辑事件 {} 引用了未声明的轨道编号：{}",
                    event_id, track_id
                )
            }
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{}", context)
            }
        }
    }
}

impl Error for EdlSpecError {}

pub fn convert_edl_document(
    doc: &EdlProjectDocument,
    plan: &EdlConversionPlan,
) -> Result<EdlConversionReport, EdlSpecError> {
    if doc.project_name.trim().is_empty() {
        return Err(EdlSpecError::EmptyProjectName);
    }
    if doc.sample_rate_hz == 0 {
        return Err(EdlSpecError::InvalidSampleRate {
            sample_rate_hz: doc.sample_rate_hz,
        });
    }
    doc.origin.validate()?;
    plan.offset_policy.validate()?;
    if !plan.max_safe_gain_db.is_finite() {
        return Err(EdlSpecError::InvalidGainValue {
            value: plan.max_safe_gain_db,
            reason: String::from("安全增益上限必须为有限实数"),
        });
    }

    let mut seen_event_ids = BTreeSet::new();
    let mut touched_tracks = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut converted_events = Vec::with_capacity(doc.events.len());
    let mut max_applied_gain_db = MIN_GAIN_DB;
    let mut total_timeline_span_samples = 0_u64;
    let mut lossy_event_count = 0_usize;

    for event in &doc.events {
        if !seen_event_ids.insert(event.event_id.clone()) {
            return Err(EdlSpecError::DuplicateEventId {
                event_id: event.event_id.clone(),
            });
        }
        if !doc.track_kinds.contains_key(&event.track_id) {
            return Err(EdlSpecError::UnknownTrackId {
                event_id: event.event_id.clone(),
                track_id: event.track_id.clone(),
            });
        }
        if event.source_out_sample <= event.source_in_sample {
            return Err(EdlSpecError::InvalidClipWindow {
                event_id: event.event_id.clone(),
                start_sample: event.source_in_sample,
                end_sample: event.source_out_sample,
            });
        }
        if event.record_out_sample <= event.record_in_sample {
            return Err(EdlSpecError::InvalidClipWindow {
                event_id: event.event_id.clone(),
                start_sample: event.record_in_sample,
                end_sample: event.record_out_sample,
            });
        }

        let clip_len = event.record_out_sample - event.record_in_sample;
        let fade_in_len = event.fade_in.map_or(0, |f| f.duration_samples);
        let fade_out_len = event.fade_out.map_or(0, |f| f.duration_samples);
        let fade_total = fade_in_len.saturating_add(fade_out_len);
        if fade_total > clip_len {
            return Err(EdlSpecError::FadeExceedsClipLength {
                event_id: event.event_id.clone(),
                fade_total_samples: fade_total,
                clip_samples: clip_len,
            });
        }

        let raw_in = plan
            .offset_policy
            .convert_timeline_sample(event.record_in_sample)?;
        let raw_out = plan
            .offset_policy
            .convert_timeline_sample(event.record_out_sample)?;

        let (target_in, target_out) = if raw_in < 0 {
            if !plan.clamp_negative_timeline {
                return Err(EdlSpecError::NegativeTimelinePosition {
                    event_id: event.event_id.clone(),
                    target_sample: raw_in,
                });
            }
            warnings.push(EdlConversionWarning {
                event_id: event.event_id.clone(),
                code: String::from("TIMELINE_CLAMPED_TO_ZERO"),
                message_zh: String::from("转换后时间轴起点小于零，已裁剪对齐至零采样点"),
            });
            let clamped_out = raw_out.max(1);
            (
                0_u64,
                u64::try_from(clamped_out).map_err(|_| EdlSpecError::NumericOverflow {
                    context: String::from("裁剪后终点转换"),
                })?,
            )
        } else {
            let start = u64::try_from(raw_in).map_err(|_| EdlSpecError::NumericOverflow {
                context: String::from("目标时间轴起点转换"),
            })?;
            let end = u64::try_from(raw_out).map_err(|_| EdlSpecError::NumericOverflow {
                context: String::from("目标时间轴终点转换"),
            })?;
            if end <= start {
                return Err(EdlSpecError::InvalidClipWindow {
                    event_id: event.event_id.clone(),
                    start_sample: start,
                    end_sample: end,
                });
            }
            (start, end)
        };

        let target_gain_db = effective_gain_db(event.gain_db, 0.0, 0.0, plan.max_safe_gain_db)?;
        let target_gain_value = convert_gain(
            target_gain_db,
            GainRepresentation::Decibels,
            plan.target_gain_repr,
        )?;
        if target_gain_db > max_applied_gain_db {
            max_applied_gain_db = target_gain_db;
        }

        let mut lossy_fade_mapped = false;
        let target_fade_in = match event.fade_in {
            Some(spec) => {
                spec.validate()?;
                let (mapped_shape, lossy) = spec.shape.map_for_format(plan.target_format);
                let scaled_dur = plan
                    .offset_policy
                    .pull_mode
                    .apply_to_samples(spec.duration_samples)?;
                if lossy {
                    lossy_fade_mapped = true;
                    warnings.push(EdlConversionWarning {
                        event_id: event.event_id.clone(),
                        code: String::from("FADE_IN_SHAPE_FALLBACK"),
                        message_zh: String::from("淡入曲线在目标格式下已降级映射为最接近曲线"),
                    });
                }
                Some(FadeSpec {
                    shape: mapped_shape,
                    duration_samples: scaled_dur.min(target_out - target_in),
                    curve_tension: spec.curve_tension,
                })
            }
            None => None,
        };

        let target_fade_out = match event.fade_out {
            Some(spec) => {
                spec.validate()?;
                let (mapped_shape, lossy) = spec.shape.map_for_format(plan.target_format);
                let scaled_dur = plan
                    .offset_policy
                    .pull_mode
                    .apply_to_samples(spec.duration_samples)?;
                if lossy {
                    lossy_fade_mapped = true;
                    warnings.push(EdlConversionWarning {
                        event_id: event.event_id.clone(),
                        code: String::from("FADE_OUT_SHAPE_FALLBACK"),
                        message_zh: String::from("淡出曲线在目标格式下已降级映射为最接近曲线"),
                    });
                }
                Some(FadeSpec {
                    shape: mapped_shape,
                    duration_samples: scaled_dur.min(target_out - target_in),
                    curve_tension: spec.curve_tension,
                })
            }
            None => None,
        };

        if lossy_fade_mapped {
            lossy_event_count += 1;
        }

        let in_frame = plan
            .offset_policy
            .target_origin
            .rate
            .samples_to_frames(target_in, plan.offset_policy.sample_rate_hz)?;
        let out_frame = plan
            .offset_policy
            .target_origin
            .rate
            .samples_to_frames(target_out, plan.offset_policy.sample_rate_hz)?;
        let target_record_in_tc =
            SmpteTimecode::from_frame_index(in_frame, plan.offset_policy.target_origin.rate)?;
        let target_record_out_tc =
            SmpteTimecode::from_frame_index(out_frame, plan.offset_policy.target_origin.rate)?;

        let retained_head = if plan.preserve_handles {
            event.handles_head_samples
        } else {
            0
        };
        let retained_tail = if plan.preserve_handles {
            event.handles_tail_samples
        } else {
            0
        };

        touched_tracks.insert(event.track_id.clone());
        if target_out > total_timeline_span_samples {
            total_timeline_span_samples = target_out;
        }

        converted_events.push(ConvertedClipEvent {
            event_id: event.event_id.clone(),
            track_id: event.track_id.clone(),
            source_reel: event.source_reel.clone(),
            target_record_in_sample: target_in,
            target_record_out_sample: target_out,
            target_record_in_tc,
            target_record_out_tc,
            target_gain_value,
            target_gain_db,
            target_fade_in,
            target_fade_out,
            phase_inverted: event.phase_inverted,
            retained_head_handle_samples: retained_head,
            retained_tail_handle_samples: retained_tail,
            lossy_fade_mapped,
            metadata: event.metadata.clone(),
        });
    }

    Ok(EdlConversionReport {
        project_name: doc.project_name.clone(),
        source_format: doc.source_format,
        target_format: plan.target_format,
        converted_events,
        warnings,
        touched_tracks,
        max_applied_gain_db,
        total_timeline_span_samples,
        lossy_event_count,
    })
}

pub fn detect_track_overlaps(
    events: &[ConvertedClipEvent],
) -> BTreeMap<String, Vec<(String, String)>> {
    let mut by_track: BTreeMap<String, Vec<&ConvertedClipEvent>> = BTreeMap::new();
    for event in events {
        by_track
            .entry(event.track_id.clone())
            .or_default()
            .push(event);
    }
    let mut overlaps = BTreeMap::new();
    for (track_id, mut list) in by_track {
        list.sort_by_key(|ev| (ev.target_record_in_sample, ev.target_record_out_sample));
        let mut pairs = Vec::new();
        for idx in 0..list.len() {
            let current = list[idx];
            for other in list.iter().skip(idx + 1) {
                if other.target_record_in_sample < current.target_record_out_sample {
                    pairs.push((current.event_id.clone(), other.event_id.clone()));
                } else {
                    break;
                }
            }
        }
        if !pairs.is_empty() {
            overlaps.insert(track_id, pairs);
        }
    }
    overlaps
}

#[cfg(test)]
mod tests;
