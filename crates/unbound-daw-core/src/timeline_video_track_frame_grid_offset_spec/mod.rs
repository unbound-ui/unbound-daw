use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994NonDrop,
    Fps5994Drop,
    Fps60,
}

impl VideoFrameRate {
    pub fn fps_rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994NonDrop | Self::Fps5994Drop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994NonDrop | Self::Fps5994Drop | Self::Fps60 => 60,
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
            | Self::Fps5994NonDrop
            | Self::Fps60 => 0,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976fps",
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997NonDrop => "29.97fps-NDF",
            Self::Fps2997Drop => "29.97fps-DF",
            Self::Fps30 => "30fps",
            Self::Fps50 => "50fps",
            Self::Fps5994NonDrop => "59.94fps-NDF",
            Self::Fps5994Drop => "59.94fps-DF",
            Self::Fps60 => "60fps",
        }
    }

    pub fn frames_per_hour(self) -> u64 {
        let nominal = u64::from(self.nominal_fps());
        if self.is_drop_frame() {
            let drop_per_min = u64::from(self.drop_frames_per_minute());
            let ten_min = nominal * SECONDS_PER_MINUTE * 10 - drop_per_min * 9;
            ten_min * 6
        } else {
            nominal * SECONDS_PER_MINUTE * MINUTES_PER_HOUR
        }
    }

    pub fn max_total_frames(self) -> u64 {
        self.frames_per_hour() * HOURS_PER_DAY
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframeScale {
    QuarterFrame,
    EightyPerFrame,
    HundredPerFrame,
    ThousandPerFrame,
}

impl SubframeScale {
    pub fn subframes_per_frame(self) -> u32 {
        match self {
            Self::QuarterFrame => 4,
            Self::EightyPerFrame => 80,
            Self::HundredPerFrame => 100,
            Self::ThousandPerFrame => 1_000,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::QuarterFrame => "4子帧/帧",
            Self::EightyPerFrame => "80子帧/帧",
            Self::HundredPerFrame => "100子帧/帧",
            Self::ThousandPerFrame => "1000子帧/帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u16,
}

impl Timecode {
    pub fn new(hours: u8, minutes: u8, seconds: u8, frames: u8, subframes: u16) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
        }
    }

    pub fn zero() -> Self {
        Self::new(0, 0, 0, 0, 0)
    }

    pub fn hour_one() -> Self {
        Self::new(1, 0, 0, 0, 0)
    }

    pub fn validate(
        self,
        rate: VideoFrameRate,
        scale: SubframeScale,
    ) -> Result<(), FrameGridError> {
        if self.hours > MAX_HOURS {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "小时",
                value: u32::from(self.hours),
                max: u32::from(MAX_HOURS),
            });
        }
        if self.minutes > MAX_MINUTES {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "分钟",
                value: u32::from(self.minutes),
                max: u32::from(MAX_MINUTES),
            });
        }
        if self.seconds > MAX_SECONDS {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "秒",
                value: u32::from(self.seconds),
                max: u32::from(MAX_SECONDS),
            });
        }
        let nominal = rate.nominal_fps();
        if u32::from(self.frames) >= nominal {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "帧",
                value: u32::from(self.frames),
                max: nominal.saturating_sub(1),
            });
        }
        let spf = scale.subframes_per_frame();
        if u32::from(self.subframes) >= spf {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "子帧",
                value: u32::from(self.subframes),
                max: spf.saturating_sub(1),
            });
        }
        if rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
            && u32::from(self.frames) < rate.drop_frames_per_minute()
        {
            return Err(FrameGridError::DropFrameSkipped {
                rate_label: rate.display_label(),
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(
        self,
        rate: VideoFrameRate,
        scale: SubframeScale,
    ) -> Result<u64, FrameGridError> {
        self.validate(rate, scale)?;
        let nominal = u64::from(rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * MINUTES_PER_HOUR + u64::from(self.minutes);
        let raw_frames = total_minutes * SECONDS_PER_MINUTE * nominal
            + u64::from(self.seconds) * nominal
            + u64::from(self.frames);
        if rate.is_drop_frame() {
            let drop_per_min = u64::from(rate.drop_frames_per_minute());
            let dropped = drop_per_min * (total_minutes - total_minutes / 10);
            raw_frames
                .checked_sub(dropped)
                .ok_or(FrameGridError::ArithmeticOverflow {
                    context: "丢帧时间码折算总帧数",
                })
        } else {
            Ok(raw_frames)
        }
    }

    pub fn to_total_subframes(
        self,
        rate: VideoFrameRate,
        scale: SubframeScale,
    ) -> Result<u64, FrameGridError> {
        let frames = self.to_total_frames(rate, scale)?;
        let spf = u64::from(scale.subframes_per_frame());
        frames
            .checked_mul(spf)
            .and_then(|base| base.checked_add(u64::from(self.subframes)))
            .ok_or(FrameGridError::ArithmeticOverflow {
                context: "时间码折算总子帧数",
            })
    }

    pub fn from_total_frames(
        total_frames: u64,
        rate: VideoFrameRate,
        subframes: u16,
        scale: SubframeScale,
    ) -> Result<Self, FrameGridError> {
        let spf = scale.subframes_per_frame();
        if u32::from(subframes) >= spf {
            return Err(FrameGridError::InvalidTimecodeField {
                field: "子帧",
                value: u32::from(subframes),
                max: spf.saturating_sub(1),
            });
        }
        let max_frames = rate.max_total_frames();
        if total_frames >= max_frames {
            return Err(FrameGridError::PositionOutOfRange {
                position: total_frames,
                max_exclusive: max_frames,
                unit: "帧",
            });
        }
        let nominal = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let drop_per_min = u64::from(rate.drop_frames_per_minute());
            let frames_per_min = nominal * SECONDS_PER_MINUTE - drop_per_min;
            let frames_per_ten_min = nominal * SECONDS_PER_MINUTE * 10 - drop_per_min * 9;
            let ten_min_blocks = total_frames / frames_per_ten_min;
            let rem = total_frames % frames_per_ten_min;
            if rem < drop_per_min {
                total_frames + drop_per_min * 9 * ten_min_blocks
            } else {
                let extra_mins = (rem - drop_per_min) / frames_per_min;
                total_frames + drop_per_min * 9 * ten_min_blocks + drop_per_min * extra_mins
            }
        } else {
            total_frames
        };

        let frames = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hours = (total_minutes / MINUTES_PER_HOUR) as u8;

        let tc = Self::new(hours, minutes, seconds, frames, subframes);
        tc.validate(rate, scale)?;
        Ok(tc)
    }

    pub fn from_total_subframes(
        total_subframes: u64,
        rate: VideoFrameRate,
        scale: SubframeScale,
    ) -> Result<Self, FrameGridError> {
        let spf = u64::from(scale.subframes_per_frame());
        let max_subframes =
            rate.max_total_frames()
                .checked_mul(spf)
                .ok_or(FrameGridError::ArithmeticOverflow {
                    context: "计算最大子帧范围",
                })?;
        if total_subframes >= max_subframes {
            return Err(FrameGridError::PositionOutOfRange {
                position: total_subframes,
                max_exclusive: max_subframes,
                unit: "子帧",
            });
        }
        let total_frames = total_subframes / spf;
        let rem_subframes = (total_subframes % spf) as u16;
        Self::from_total_frames(total_frames, rate, rem_subframes, scale)
    }

    pub fn format_smpte(self, rate: VideoFrameRate) -> String {
        let sep = if rate.is_drop_frame() { ";" } else { ":" };
        format!(
            "{:02}:{:02}:{:02}{}{:02}.{:03}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapMode {
    Disabled,
    FrameBoundary,
    HalfFrame,
    QuarterFrame,
    SubframeStep { step_subframes: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundingDirection {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapGridPolicy {
    pub mode: SnapMode,
    pub rounding: RoundingDirection,
    pub magnet_threshold_subframes: u64,
    pub max_offset_frames: i64,
    pub max_subframe_nudge: i32,
}

impl SnapGridPolicy {
    pub fn default_frame_snap() -> Self {
        Self {
            mode: SnapMode::FrameBoundary,
            rounding: RoundingDirection::Nearest,
            magnet_threshold_subframes: 50,
            max_offset_frames: 86_400,
            max_subframe_nudge: 500,
        }
    }

    pub fn validate(self, scale: SubframeScale) -> Result<(), FrameGridError> {
        let spf = scale.subframes_per_frame();
        match self.mode {
            SnapMode::Disabled | SnapMode::FrameBoundary => {}
            SnapMode::HalfFrame => {
                if spf < 2 || spf % 2 != 0 {
                    return Err(FrameGridError::IncompatibleSnapMode {
                        mode_label: "半帧吸附",
                        subframes_per_frame: spf,
                    });
                }
            }
            SnapMode::QuarterFrame => {
                if spf < 4 || spf % 4 != 0 {
                    return Err(FrameGridError::IncompatibleSnapMode {
                        mode_label: "四分之一帧吸附",
                        subframes_per_frame: spf,
                    });
                }
            }
            SnapMode::SubframeStep { step_subframes } => {
                if step_subframes == 0 || step_subframes > spf {
                    return Err(FrameGridError::InvalidSnapStep {
                        step_subframes,
                        subframes_per_frame: spf,
                    });
                }
            }
        }
        if self.max_offset_frames < 0 {
            return Err(FrameGridError::InvalidOffsetLimit {
                max_offset_frames: self.max_offset_frames,
            });
        }
        if self.max_subframe_nudge <= 0 {
            return Err(FrameGridError::InvalidNudgeLimit {
                max_subframe_nudge: self.max_subframe_nudge,
            });
        }
        Ok(())
    }

    pub fn grid_step_subframes(self, scale: SubframeScale) -> Result<Option<u64>, FrameGridError> {
        self.validate(scale)?;
        let spf = u64::from(scale.subframes_per_frame());
        let step = match self.mode {
            SnapMode::Disabled => return Ok(None),
            SnapMode::FrameBoundary => spf,
            SnapMode::HalfFrame => spf / 2,
            SnapMode::QuarterFrame => spf / 4,
            SnapMode::SubframeStep { step_subframes } => u64::from(step_subframes),
        };
        Ok(Some(step))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTimecodeOffset {
    pub base_timecode: Timecode,
    pub signed_frame_shift: i64,
    pub signed_subframe_nudge: i32,
}

impl StartTimecodeOffset {
    pub fn new(
        base_timecode: Timecode,
        signed_frame_shift: i64,
        signed_subframe_nudge: i32,
    ) -> Self {
        Self {
            base_timecode,
            signed_frame_shift,
            signed_subframe_nudge,
        }
    }

    pub fn zero() -> Self {
        Self::new(Timecode::zero(), 0, 0)
    }

    pub fn resolve_start_subframes(
        self,
        rate: VideoFrameRate,
        scale: SubframeScale,
        policy: SnapGridPolicy,
    ) -> Result<u64, FrameGridError> {
        policy.validate(scale)?;
        let base_subframes = self.base_timecode.to_total_subframes(rate, scale)?;
        let abs_shift = self.signed_frame_shift.unsigned_abs();
        if abs_shift > policy.max_offset_frames as u64 {
            return Err(FrameGridError::FrameShiftOutOfBounds {
                signed_frame_shift: self.signed_frame_shift,
                max_offset_frames: policy.max_offset_frames,
            });
        }
        let abs_nudge = self.signed_subframe_nudge.unsigned_abs();
        if abs_nudge > policy.max_subframe_nudge as u32 {
            return Err(FrameGridError::SubframeNudgeOutOfBounds {
                nudge_subframes: self.signed_subframe_nudge,
                max_subframe_nudge: policy.max_subframe_nudge,
            });
        }
        let spf = i128::from(scale.subframes_per_frame());
        let resolved = i128::from(base_subframes)
            .checked_add(i128::from(self.signed_frame_shift) * spf)
            .and_then(|v| v.checked_add(i128::from(self.signed_subframe_nudge)))
            .ok_or(FrameGridError::ArithmeticOverflow {
                context: "计算起始时间码偏移",
            })?;
        let max_subframes = i128::from(rate.max_total_frames()) * spf;
        if resolved < 0 || resolved >= max_subframes {
            return Err(FrameGridError::StartOffsetOutOfRange {
                resolved_subframes: resolved,
                max_exclusive: max_subframes,
            });
        }
        Ok(resolved as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapResult {
    pub original_subframes: u64,
    pub snapped_subframes: u64,
    pub delta_subframes: i64,
    pub did_snap: bool,
    pub timecode: Timecode,
    pub sample_position: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoTrackGridSpec {
    pub track_id: String,
    pub frame_rate: VideoFrameRate,
    pub sample_rate_hz: u32,
    pub subframe_scale: SubframeScale,
    pub start_offset: StartTimecodeOffset,
    pub snap_policy: SnapGridPolicy,
    pub locked: bool,
    pub audio_follow_grid: bool,
}

impl VideoTrackGridSpec {
    pub fn validate(&self) -> Result<(), FrameGridError> {
        if self.track_id.trim().is_empty() {
            return Err(FrameGridError::EmptyTrackId);
        }
        if !SUPPORTED_SAMPLE_RATES.contains(&self.sample_rate_hz) {
            return Err(FrameGridError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.snap_policy.validate(self.subframe_scale)?;
        let _ = self.start_offset.resolve_start_subframes(
            self.frame_rate,
            self.subframe_scale,
            self.snap_policy,
        )?;
        Ok(())
    }

    pub fn max_total_subframes(&self) -> Result<u64, FrameGridError> {
        let spf = u64::from(self.subframe_scale.subframes_per_frame());
        self.frame_rate.max_total_frames().checked_mul(spf).ok_or(
            FrameGridError::ArithmeticOverflow {
                context: "计算轨道最大子帧数",
            },
        )
    }

    pub fn subframes_to_samples(&self, total_subframes: u64) -> Result<u64, FrameGridError> {
        let (fps_num, fps_den) = self.frame_rate.fps_rational();
        let spf = u128::from(self.subframe_scale.subframes_per_frame());
        let denom =
            u128::from(fps_num)
                .checked_mul(spf)
                .ok_or(FrameGridError::ArithmeticOverflow {
                    context: "子帧换算采样点分母",
                })?;
        let numer = u128::from(total_subframes)
            .checked_mul(u128::from(self.sample_rate_hz))
            .and_then(|v| v.checked_mul(u128::from(fps_den)))
            .ok_or(FrameGridError::ArithmeticOverflow {
                context: "子帧换算采样点分子",
            })?;
        let rounded = (numer + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| FrameGridError::ArithmeticOverflow {
            context: "采样点超出范围",
        })
    }

    pub fn samples_to_subframes(&self, sample_position: u64) -> Result<u64, FrameGridError> {
        let (fps_num, fps_den) = self.frame_rate.fps_rational();
        let spf = u128::from(self.subframe_scale.subframes_per_frame());
        let denom = u128::from(self.sample_rate_hz)
            .checked_mul(u128::from(fps_den))
            .ok_or(FrameGridError::ArithmeticOverflow {
                context: "采样点换算子帧分母",
            })?;
        let numer = u128::from(sample_position)
            .checked_mul(u128::from(fps_num))
            .and_then(|v| v.checked_mul(spf))
            .ok_or(FrameGridError::ArithmeticOverflow {
                context: "采样点换算子帧分子",
            })?;
        let rounded = (numer + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| FrameGridError::ArithmeticOverflow {
            context: "子帧超出范围",
        })
    }

    pub fn snap_subframe_position(
        &self,
        position_subframes: u64,
    ) -> Result<SnapResult, FrameGridError> {
        self.validate()?;
        let max_subframes = self.max_total_subframes()?;
        if position_subframes >= max_subframes {
            return Err(FrameGridError::PositionOutOfRange {
                position: position_subframes,
                max_exclusive: max_subframes,
                unit: "子帧",
            });
        }
        let origin_subframes = self.start_offset.resolve_start_subframes(
            self.frame_rate,
            self.subframe_scale,
            self.snap_policy,
        )?;
        let maybe_step = self.snap_policy.grid_step_subframes(self.subframe_scale)?;
        let snapped = match maybe_step {
            None => position_subframes,
            Some(step) => {
                let relative = position_subframes as i128 - origin_subframes as i128;
                let step_i = i128::from(step);
                let quotient = relative.div_euclid(step_i);
                let rem = relative.rem_euclid(step_i);
                let candidate_rel = match self.snap_policy.rounding {
                    RoundingDirection::Floor => quotient * step_i,
                    RoundingDirection::Ceil => {
                        if rem == 0 {
                            relative
                        } else {
                            (quotient + 1) * step_i
                        }
                    }
                    RoundingDirection::Nearest => {
                        if rem * 2 >= step_i {
                            (quotient + 1) * step_i
                        } else {
                            quotient * step_i
                        }
                    }
                };
                let candidate_abs = origin_subframes as i128 + candidate_rel;
                let clamped = if candidate_abs < 0 {
                    0_u64
                } else if candidate_abs >= i128::from(max_subframes) {
                    max_subframes - 1
                } else {
                    candidate_abs as u64
                };
                let distance = clamped.abs_diff(position_subframes);
                if self.snap_policy.magnet_threshold_subframes > 0
                    && distance > self.snap_policy.magnet_threshold_subframes
                {
                    position_subframes
                } else {
                    clamped
                }
            }
        };
        let delta = i64::try_from(snapped as i128 - position_subframes as i128).map_err(|_| {
            FrameGridError::ArithmeticOverflow {
                context: "吸附偏移量超出范围",
            }
        })?;
        let timecode =
            Timecode::from_total_subframes(snapped, self.frame_rate, self.subframe_scale)?;
        let sample_position = self.subframes_to_samples(snapped)?;
        Ok(SnapResult {
            original_subframes: position_subframes,
            snapped_subframes: snapped,
            delta_subframes: delta,
            did_snap: snapped != position_subframes,
            timecode,
            sample_position,
        })
    }

    pub fn snap_sample_position(&self, sample_position: u64) -> Result<SnapResult, FrameGridError> {
        let subframes = self.samples_to_subframes(sample_position)?;
        self.snap_subframe_position(subframes)
    }

    pub fn apply_subframe_nudge(
        &self,
        position_subframes: u64,
        nudge_subframes: i32,
    ) -> Result<u64, FrameGridError> {
        self.validate()?;
        if self.locked {
            return Err(FrameGridError::TrackLocked {
                track_id: self.track_id.clone(),
            });
        }
        let abs_nudge = nudge_subframes.unsigned_abs();
        if abs_nudge > self.snap_policy.max_subframe_nudge as u32 {
            return Err(FrameGridError::SubframeNudgeOutOfBounds {
                nudge_subframes,
                max_subframe_nudge: self.snap_policy.max_subframe_nudge,
            });
        }
        let max_subframes = self.max_total_subframes()?;
        let next = i128::from(position_subframes) + i128::from(nudge_subframes);
        if next < 0 || next >= i128::from(max_subframes) {
            return Err(FrameGridError::StartOffsetOutOfRange {
                resolved_subframes: next,
                max_exclusive: i128::from(max_subframes),
            });
        }
        Ok(next as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditReport {
    pub total_tracks: usize,
    pub frame_rates: BTreeSet<VideoFrameRate>,
    pub sample_rates: BTreeSet<u32>,
    pub locked_tracks: BTreeSet<String>,
    pub is_uniform_clock: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VideoTrackGridRegistry {
    tracks: BTreeMap<String, VideoTrackGridSpec>,
    locked_ids: BTreeSet<String>,
}

impl VideoTrackGridRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: VideoTrackGridSpec) -> Result<(), FrameGridError> {
        spec.validate()?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(FrameGridError::DuplicateTrackId {
                track_id: spec.track_id,
            });
        }
        let id = spec.track_id.clone();
        if spec.locked {
            self.locked_ids.insert(id.clone());
        }
        self.tracks.insert(id, spec);
        Ok(())
    }

    pub fn remove(&mut self, track_id: &str) -> Result<VideoTrackGridSpec, FrameGridError> {
        self.locked_ids.remove(track_id);
        self.tracks
            .remove(track_id)
            .ok_or_else(|| FrameGridError::TrackNotFound {
                track_id: track_id.to_string(),
            })
    }

    pub fn get(&self, track_id: &str) -> Option<&VideoTrackGridSpec> {
        self.tracks.get(track_id)
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn snap_all_audio_follow(
        &self,
        position_subframes: u64,
    ) -> Result<BTreeMap<String, SnapResult>, FrameGridError> {
        let mut results = BTreeMap::new();
        for (id, spec) in &self.tracks {
            if spec.audio_follow_grid {
                let res = spec.snap_subframe_position(position_subframes)?;
                results.insert(id.clone(), res);
            }
        }
        Ok(results)
    }

    pub fn audit_sync_consistency(&self) -> SyncAuditReport {
        let mut frame_rates = BTreeSet::new();
        let mut sample_rates = BTreeSet::new();
        for spec in self.tracks.values() {
            frame_rates.insert(spec.frame_rate);
            sample_rates.insert(spec.sample_rate_hz);
        }
        let is_uniform_clock = frame_rates.len() <= 1 && sample_rates.len() <= 1;
        SyncAuditReport {
            total_tracks: self.tracks.len(),
            frame_rates,
            sample_rates,
            locked_tracks: self.locked_ids.clone(),
            is_uniform_clock,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameGridError {
    EmptyTrackId,
    DuplicateTrackId {
        track_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    TrackLocked {
        track_id: String,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u32,
        max: u32,
    },
    DropFrameSkipped {
        rate_label: &'static str,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    IncompatibleSnapMode {
        mode_label: &'static str,
        subframes_per_frame: u32,
    },
    InvalidSnapStep {
        step_subframes: u32,
        subframes_per_frame: u32,
    },
    InvalidOffsetLimit {
        max_offset_frames: i64,
    },
    InvalidNudgeLimit {
        max_subframe_nudge: i32,
    },
    FrameShiftOutOfBounds {
        signed_frame_shift: i64,
        max_offset_frames: i64,
    },
    SubframeNudgeOutOfBounds {
        nudge_subframes: i32,
        max_subframe_nudge: i32,
    },
    StartOffsetOutOfRange {
        resolved_subframes: i128,
        max_exclusive: i128,
    },
    PositionOutOfRange {
        position: u64,
        max_exclusive: u64,
        unit: &'static str,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for FrameGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "视频伴音轨标识不能为空"),
            Self::DuplicateTrackId { track_id } => write!(f, "视频伴音轨标识已存在: {track_id}"),
            Self::TrackNotFound { track_id } => write!(f, "未找到视频伴音轨: {track_id}"),
            Self::TrackLocked { track_id } => write!(f, "视频伴音轨已锁定，禁止微调: {track_id}"),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的音频采样率: {sample_rate_hz} Hz")
            }
            Self::InvalidTimecodeField { field, value, max } => {
                write!(
                    f,
                    "时间码字段「{field}」越界: 当前值为 {value}，允许最大值为 {max}"
                )
            }
            Self::DropFrameSkipped {
                rate_label,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "丢帧制式 {rate_label} 不允许时间码 {minutes:02}:{seconds:02};{frames:02}"
            ),
            Self::IncompatibleSnapMode {
                mode_label,
                subframes_per_frame,
            } => write!(
                f,
                "吸附模式「{mode_label}」与当前分辨率 {subframes_per_frame} 子帧/帧不兼容"
            ),
            Self::InvalidSnapStep {
                step_subframes,
                subframes_per_frame,
            } => write!(
                f,
                "自定义吸附步长 {step_subframes} 无效，须介于 1 与 {subframes_per_frame} 之间"
            ),
            Self::InvalidOffsetLimit { max_offset_frames } => {
                write!(f, "起始帧偏移上限不能为负数: {max_offset_frames}")
            }
            Self::InvalidNudgeLimit { max_subframe_nudge } => {
                write!(f, "子帧微调上限必须大于零: {max_subframe_nudge}")
            }
            Self::FrameShiftOutOfBounds {
                signed_frame_shift,
                max_offset_frames,
            } => write!(
                f,
                "起始帧偏移 {signed_frame_shift} 超出允许范围 ±{max_offset_frames}"
            ),
            Self::SubframeNudgeOutOfBounds {
                nudge_subframes,
                max_subframe_nudge,
            } => write!(
                f,
                "子帧微调量 {nudge_subframes} 超出允许范围 ±{max_subframe_nudge}"
            ),
            Self::StartOffsetOutOfRange {
                resolved_subframes,
                max_exclusive,
            } => write!(
                f,
                "计算后的时间位置 {resolved_subframes} 超出 24 小时子帧区间 [0, {max_exclusive})"
            ),
            Self::PositionOutOfRange {
                position,
                max_exclusive,
                unit,
            } => write!(
                f,
                "位置 {position} ({unit}) 超出合法范围 [0, {max_exclusive})"
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间码数值计算溢出: {context}")
            }
        }
    }
}

impl Error for FrameGridError {}

#[cfg(test)]
mod tests;
