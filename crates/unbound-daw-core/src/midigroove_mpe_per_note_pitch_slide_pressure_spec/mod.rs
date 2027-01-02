use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MPE_SPEC_SCHEMA_ID: &str = "unbound_mpe_per_note_pitch_slide_pressure_spec_v1";
const MPE_SPEC_SCHEMA_VERSION: u32 = 1;
const CANONICAL_PPQ: u64 = 960;
const MAX_LEGACY_PPQ: u32 = 9600;
const MIN_CHANNEL: u8 = 0;
const MAX_CHANNEL: u8 = 15;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_MEMBER_CHANNELS: u8 = 15;
const DEFAULT_MASTER_BEND_SEMITONES: f64 = 2.0;
const DEFAULT_MEMBER_BEND_SEMITONES: f64 = 48.0;
const MIN_BEND_RANGE_SEMITONES: f64 = 1.0;
const MAX_BEND_RANGE_SEMITONES: f64 = 96.0;
const DEFAULT_SLIDE_VALUE: f64 = 0.5;
const DEFAULT_PRESSURE_VALUE: f64 = 0.0;
const MAX_KEYFRAMES_PER_LANE: usize = 256;
const COMPILED_MPE_POINTS: usize = 64;
const MAX_EXP_CURVATURE: f64 = 4.0;
const MIN_EXP_CURVATURE: f64 = -4.0;
const PITCH_BEND_14BIT_CENTER: u16 = 8192;
const PITCH_BEND_14BIT_MAX: u16 = 16383;
const CC74_SLIDE_NUMBER: u8 = 74;
const CC_MAX_7BIT: u8 = 127;
const RPN_MSB_CC: u8 = 101;
const RPN_LSB_CC: u8 = 100;
const DATA_ENTRY_MSB_CC: u8 = 6;
const DATA_ENTRY_LSB_CC: u8 = 38;
const ALL_NOTES_OFF_CC: u8 = 123;
const ALL_SOUND_OFF_CC: u8 = 120;
const RESET_ALL_CONTROLLERS_CC: u8 = 121;
const UMP_CENTER_32BIT: u32 = 0x8000_0000;
const UMP_MAX_32BIT: u32 = u32::MAX;
const EPSILON_NORM: f64 = 1e-9;

pub fn spec_schema_id() -> &'static str {
    MPE_SPEC_SCHEMA_ID
}

pub fn spec_schema_version() -> u32 {
    MPE_SPEC_SCHEMA_VERSION
}

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn compiled_mpe_points() -> usize {
    COMPILED_MPE_POINTS
}

pub fn max_keyframes_per_lane() -> usize {
    MAX_KEYFRAMES_PER_LANE
}

pub fn slide_cc_number() -> u8 {
    CC74_SLIDE_NUMBER
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeSpecError {
    InvalidZoneChannelCount {
        zone: MpeZoneKind,
        count: u8,
    },
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    ChannelOutOfRange {
        channel: u8,
    },
    ChannelNotInZone {
        zone: MpeZoneKind,
        channel: u8,
    },
    InvalidPitchBendRange {
        semitones_milli: i64,
    },
    PitchBendValueOutOfRange {
        semitones_milli: i64,
        limit_milli: i64,
    },
    NormalizedValueOutOfRange {
        lane: ExpressionLaneKind,
        value_milli: i64,
    },
    InvalidNormalizedTime {
        time_milli: i64,
    },
    InvalidCurvature {
        curvature_milli: i64,
    },
    InvalidMidi7Bit {
        label: &'static str,
        value: u8,
    },
    InvalidPitchBend14Bit {
        value: u16,
    },
    KeyframeLimitExceeded {
        lane: ExpressionLaneKind,
        limit: usize,
    },
    KeyframeNotFound {
        lane: ExpressionLaneKind,
        time_milli: i64,
    },
    UnsupportedLegacyPpq {
        actual: u32,
    },
    TickOverflow {
        raw_tick: i64,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    NoAvailableMemberChannel {
        zone: MpeZoneKind,
    },
    NoteNotActive {
        note_id: u64,
    },
    DuplicateActiveNote {
        note_id: u64,
    },
    InvalidMidiNote {
        midi_note: u8,
    },
    InvalidCompiledLane {
        reason: &'static str,
    },
}

impl fmt::Display for MpeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidZoneChannelCount { zone, count } => {
                write!(f, "{}成员通道数量无效：{}", zone.label_zh(), count)
            }
            Self::ZoneOverlap {
                lower_members,
                upper_members,
            } => {
                write!(
                    f,
                    "上下分区成员通道重叠：Lower={} Upper={}",
                    lower_members, upper_members
                )
            }
            Self::ZoneDisabled { zone } => write!(f, "{}当前未启用", zone.label_zh()),
            Self::ChannelOutOfRange { channel } => write!(f, "MIDI 通道超出范围：{}", channel),
            Self::ChannelNotInZone { zone, channel } => {
                write!(f, "通道 {} 不属于{}", channel, zone.label_zh())
            }
            Self::InvalidPitchBendRange { semitones_milli } => {
                write!(f, "弯音范围无效：{} 毫半音", semitones_milli)
            }
            Self::PitchBendValueOutOfRange {
                semitones_milli,
                limit_milli,
            } => {
                write!(
                    f,
                    "弯音越界：{} 毫半音（上限 ±{}）",
                    semitones_milli, limit_milli
                )
            }
            Self::NormalizedValueOutOfRange { lane, value_milli } => {
                write!(f, "{}归一化数值越界：{}", lane.label_zh(), value_milli)
            }
            Self::InvalidNormalizedTime { time_milli } => {
                write!(f, "关键帧时间无效：{} 毫值", time_milli)
            }
            Self::InvalidCurvature { curvature_milli } => {
                write!(f, "指数曲率无效：{} 毫值", curvature_milli)
            }
            Self::InvalidMidi7Bit { label, value } => {
                write!(f, "{}数值无效：{}（0..=127）", label, value)
            }
            Self::InvalidPitchBend14Bit { value } => {
                write!(f, "14 位弯音值无效：{}（0..=16383）", value)
            }
            Self::KeyframeLimitExceeded { lane, limit } => {
                write!(f, "{}关键帧数量超出上限：{}", lane.label_zh(), limit)
            }
            Self::KeyframeNotFound { lane, time_milli } => {
                write!(f, "{}未找到时间 {} 毫值关键帧", lane.label_zh(), time_milli)
            }
            Self::UnsupportedLegacyPpq { actual } => write!(f, "不支持的历史 PPQ：{}", actual),
            Self::TickOverflow { raw_tick } => write!(f, "Tick 换算溢出：{}", raw_tick),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "Tick 区间无效：{}..{}", start_tick, end_tick)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} Hz", sample_rate_hz)
            }
            Self::InvalidBpmMilli { bpm_milli } => write!(f, "速度值无效：{} 毫 BPM", bpm_milli),
            Self::NoAvailableMemberChannel { zone } => {
                write!(f, "{}没有可用成员通道且禁止抢占", zone.label_zh())
            }
            Self::NoteNotActive { note_id } => write!(f, "音符 {} 未处于激活状态", note_id),
            Self::DuplicateActiveNote { note_id } => write!(f, "音符 {} 不可重复分配", note_id),
            Self::InvalidMidiNote { midi_note } => write!(f, "MIDI 音高无效：{}", midi_note),
            Self::InvalidCompiledLane { reason } => write!(f, "编译曲线校验失败：{}", reason),
        }
    }
}

impl std::error::Error for MpeSpecError {}

fn to_milli(value: f64) -> i64 {
    if !value.is_finite() {
        return i64::MAX;
    }
    let scaled = value * 1000.0;
    if scaled >= i64::MAX as f64 {
        i64::MAX
    } else if scaled <= i64::MIN as f64 {
        i64::MIN
    } else {
        scaled.round() as i64
    }
}

fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn is_in_range(value: f64, lo: f64, hi: f64) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

fn validate_midi_7bit(label: &'static str, value: u8) -> Result<u8, MpeSpecError> {
    if value > CC_MAX_7BIT {
        Err(MpeSpecError::InvalidMidi7Bit { label, value })
    } else {
        Ok(value)
    }
}

fn validate_channel(channel: u8) -> Result<u8, MpeSpecError> {
    if channel > MAX_CHANNEL {
        Err(MpeSpecError::ChannelOutOfRange { channel })
    } else {
        Ok(channel)
    }
}

fn validate_bend_range(semitones: f64) -> Result<f64, MpeSpecError> {
    if !is_in_range(
        semitones,
        MIN_BEND_RANGE_SEMITONES,
        MAX_BEND_RANGE_SEMITONES,
    ) {
        return Err(MpeSpecError::InvalidPitchBendRange {
            semitones_milli: to_milli(semitones),
        });
    }
    Ok(semitones)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, MpeSpecError> {
        if start_tick > end_tick {
            return Err(MpeSpecError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn normalized_position(self, tick: u64) -> f64 {
        let dur = self.duration();
        if dur == 0 {
            return 0.0;
        }
        (tick.saturating_sub(self.start_tick).min(dur) as f64) / (dur as f64)
    }

    pub fn shifted(self, delta_ticks: i64) -> Self {
        let start = if delta_ticks >= 0 {
            self.start_tick.saturating_add(delta_ticks as u64)
        } else {
            self.start_tick.saturating_sub(delta_ticks.unsigned_abs())
        };
        Self {
            start_tick: start,
            end_tick: start.saturating_add(self.duration()),
        }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, MpeSpecError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(MpeSpecError::UnsupportedLegacyPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(CANONICAL_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if CANONICAL_PPQ % u64::from(source_ppq) == 0 {
        i128::from(raw_tick) * i128::from(CANONICAL_PPQ / u64::from(source_ppq))
    } else if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| MpeSpecError::TickOverflow { raw_tick })
}

pub fn tick_to_sample_frame(
    tick: u64,
    sample_rate_hz: u32,
    bpm_milli: u32,
) -> Result<u64, MpeSpecError> {
    if sample_rate_hz == 0 {
        return Err(MpeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !(20_000..=400_000).contains(&bpm_milli) {
        return Err(MpeSpecError::InvalidBpmMilli { bpm_milli });
    }
    let num = u128::from(tick) * u128::from(sample_rate_hz) * 60_000_u128;
    let den = u128::from(CANONICAL_PPQ) * u128::from(bpm_milli);
    let raw_tick = match i64::try_from(tick) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    u64::try_from((num + den / 2) / den).map_err(|_| MpeSpecError::TickOverflow { raw_tick })
}

pub fn sample_frame_to_tick(
    frame: u64,
    sample_rate_hz: u32,
    bpm_milli: u32,
) -> Result<u64, MpeSpecError> {
    if sample_rate_hz == 0 {
        return Err(MpeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !(20_000..=400_000).contains(&bpm_milli) {
        return Err(MpeSpecError::InvalidBpmMilli { bpm_milli });
    }
    let num = u128::from(frame) * u128::from(CANONICAL_PPQ) * u128::from(bpm_milli);
    let den = u128::from(sample_rate_hz) * 60_000_u128;
    let raw_tick = match i64::try_from(frame) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    u64::try_from((num + den / 2) / den).map_err(|_| MpeSpecError::TickOverflow { raw_tick })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneConfig {
    pub kind: MpeZoneKind,
    pub member_channel_count: u8,
    pub master_pitch_bend_semitones: f64,
    pub member_pitch_bend_semitones: f64,
}

impl MpeZoneConfig {
    pub fn new(
        kind: MpeZoneKind,
        member_channel_count: u8,
        master_pitch_bend_semitones: f64,
        member_pitch_bend_semitones: f64,
    ) -> Result<Self, MpeSpecError> {
        if member_channel_count > MAX_MEMBER_CHANNELS {
            return Err(MpeSpecError::InvalidZoneChannelCount {
                zone: kind,
                count: member_channel_count,
            });
        }
        Ok(Self {
            kind,
            member_channel_count,
            master_pitch_bend_semitones: validate_bend_range(master_pitch_bend_semitones)?,
            member_pitch_bend_semitones: validate_bend_range(member_pitch_bend_semitones)?,
        })
    }

    pub fn default_lower_full() -> Self {
        Self {
            kind: MpeZoneKind::Lower,
            member_channel_count: MAX_MEMBER_CHANNELS,
            master_pitch_bend_semitones: DEFAULT_MASTER_BEND_SEMITONES,
            member_pitch_bend_semitones: DEFAULT_MEMBER_BEND_SEMITONES,
        }
    }

    pub fn default_upper_disabled() -> Self {
        Self {
            kind: MpeZoneKind::Upper,
            member_channel_count: 0,
            master_pitch_bend_semitones: DEFAULT_MASTER_BEND_SEMITONES,
            member_pitch_bend_semitones: DEFAULT_MEMBER_BEND_SEMITONES,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.member_channel_count > 0
    }

    pub fn master_channel(&self) -> u8 {
        self.kind.master_channel()
    }

    pub fn member_channels(&self) -> Vec<u8> {
        let mut channels = Vec::with_capacity(usize::from(self.member_channel_count));
        if self.member_channel_count == 0 {
            return channels;
        }
        match self.kind {
            MpeZoneKind::Lower => {
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.member_channel_count);
                let mut ch = LOWER_MASTER_CHANNEL + 1;
                while ch <= end && ch <= MAX_CHANNEL {
                    channels.push(ch);
                    ch += 1;
                }
            }
            MpeZoneKind::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_channel_count);
                let mut ch = UPPER_MASTER_CHANNEL;
                while ch > start {
                    ch -= 1;
                    channels.push(ch);
                    if ch == MIN_CHANNEL {
                        break;
                    }
                }
            }
        }
        channels
    }

    pub fn member_channel_set(&self) -> BTreeSet<u8> {
        self.member_channels().into_iter().collect()
    }

    pub fn contains_member_channel(&self, channel: u8) -> bool {
        if !self.is_enabled() || channel > MAX_CHANNEL {
            return false;
        }
        match self.kind {
            MpeZoneKind::Lower => channel >= 1 && channel <= self.member_channel_count,
            MpeZoneKind::Upper => {
                let lowest = UPPER_MASTER_CHANNEL.saturating_sub(self.member_channel_count);
                channel < UPPER_MASTER_CHANNEL && channel >= lowest
            }
        }
    }

    pub fn mpe_configuration_rpn(&self) -> MpeRpnFrame {
        MpeRpnFrame {
            channel: self.master_channel(),
            rpn_msb: 0,
            rpn_lsb: 6,
            data_msb: self.member_channel_count,
            data_lsb: 0,
        }
    }

    pub fn master_bend_sensitivity_rpn(&self) -> MpeRpnFrame {
        Self::build_bend_rpn(self.master_channel(), self.master_pitch_bend_semitones)
    }

    pub fn member_bend_sensitivity_rpn(&self, channel: u8) -> Result<MpeRpnFrame, MpeSpecError> {
        validate_channel(channel)?;
        if !self.contains_member_channel(channel) {
            return Err(MpeSpecError::ChannelNotInZone {
                zone: self.kind,
                channel,
            });
        }
        Ok(Self::build_bend_rpn(
            channel,
            self.member_pitch_bend_semitones,
        ))
    }

    fn build_bend_rpn(channel: u8, semitones: f64) -> MpeRpnFrame {
        let clamped = clamp_f64(
            semitones,
            MIN_BEND_RANGE_SEMITONES,
            MAX_BEND_RANGE_SEMITONES,
        );
        let whole = clamped.floor() as u8;
        let cents = ((clamped - f64::from(whole)) * 100.0).round() as u8;
        MpeRpnFrame {
            channel,
            rpn_msb: 0,
            rpn_lsb: 0,
            data_msb: whole.min(CC_MAX_7BIT),
            data_lsb: cents.min(99),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeDualZoneLayout {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeDualZoneLayout {
    pub fn new(lower: MpeZoneConfig, upper: MpeZoneConfig) -> Result<Self, MpeSpecError> {
        if lower.kind != MpeZoneKind::Lower {
            return Err(MpeSpecError::InvalidZoneChannelCount {
                zone: MpeZoneKind::Lower,
                count: lower.member_channel_count,
            });
        }
        if upper.kind != MpeZoneKind::Upper {
            return Err(MpeSpecError::InvalidZoneChannelCount {
                zone: MpeZoneKind::Upper,
                count: upper.member_channel_count,
            });
        }
        if lower.is_enabled()
            && upper.is_enabled()
            && u16::from(lower.member_channel_count) + u16::from(upper.member_channel_count) > 14
        {
            return Err(MpeSpecError::ZoneOverlap {
                lower_members: lower.member_channel_count,
                upper_members: upper.member_channel_count,
            });
        }
        Ok(Self { lower, upper })
    }

    pub fn single_lower_15() -> Self {
        Self {
            lower: MpeZoneConfig::default_lower_full(),
            upper: MpeZoneConfig::default_upper_disabled(),
        }
    }

    pub fn balanced_split() -> Result<Self, MpeSpecError> {
        let lower = MpeZoneConfig::new(MpeZoneKind::Lower, 7, 2.0, 48.0)?;
        let upper = MpeZoneConfig::new(MpeZoneKind::Upper, 7, 2.0, 48.0)?;
        Self::new(lower, upper)
    }

    pub fn zone_for_member_channel(&self, channel: u8) -> Option<MpeZoneKind> {
        if self.lower.contains_member_channel(channel) {
            Some(MpeZoneKind::Lower)
        } else if self.upper.contains_member_channel(channel) {
            Some(MpeZoneKind::Upper)
        } else {
            None
        }
    }

    pub fn total_member_channels(&self) -> u8 {
        self.lower
            .member_channel_count
            .saturating_add(self.upper.member_channel_count)
    }

    pub fn initialization_rpn_frames(&self) -> Vec<MpeRpnFrame> {
        let mut frames = vec![
            self.lower.mpe_configuration_rpn(),
            self.upper.mpe_configuration_rpn(),
        ];
        for zone in [&self.lower, &self.upper] {
            if zone.is_enabled() {
                frames.push(zone.master_bend_sensitivity_rpn());
                if let Some(&first_ch) = zone.member_channels().first()
                    && let Ok(frame) = zone.member_bend_sensitivity_rpn(first_ch)
                {
                    frames.push(frame);
                }
            }
        }
        frames
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeRpnFrame {
    pub channel: u8,
    pub rpn_msb: u8,
    pub rpn_lsb: u8,
    pub data_msb: u8,
    pub data_lsb: u8,
}

impl MpeRpnFrame {
    pub fn to_midi1_messages(self) -> [Midi1Message; 4] {
        [
            Midi1Message::ControlChange {
                channel: self.channel,
                controller: RPN_MSB_CC,
                value: self.rpn_msb,
            },
            Midi1Message::ControlChange {
                channel: self.channel,
                controller: RPN_LSB_CC,
                value: self.rpn_lsb,
            },
            Midi1Message::ControlChange {
                channel: self.channel,
                controller: DATA_ENTRY_MSB_CC,
                value: self.data_msb,
            },
            Midi1Message::ControlChange {
                channel: self.channel,
                controller: DATA_ENTRY_LSB_CC,
                value: self.data_lsb,
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpressionLaneKind {
    PitchBend,
    SlideCc74,
    ChannelPressure,
}

impl ExpressionLaneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PitchBend => "逐音符弯音",
            Self::SlideCc74 => "滑音 CC74",
            Self::ChannelPressure => "逐音符压感",
        }
    }

    pub fn default_value(self) -> f64 {
        match self {
            Self::PitchBend => 0.0,
            Self::SlideCc74 => DEFAULT_SLIDE_VALUE,
            Self::ChannelPressure => DEFAULT_PRESSURE_VALUE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InterpolationMode {
    Linear,
    Exponential { curvature_milli: i32 },
    SCurve,
    Step,
}

impl InterpolationMode {
    pub fn exponential(curvature: f64) -> Result<Self, MpeSpecError> {
        if !is_in_range(curvature, MIN_EXP_CURVATURE, MAX_EXP_CURVATURE) {
            return Err(MpeSpecError::InvalidCurvature {
                curvature_milli: to_milli(curvature),
            });
        }
        Ok(Self::Exponential {
            curvature_milli: (curvature * 1000.0).round() as i32,
        })
    }

    pub fn apply(self, t: f64) -> f64 {
        let clamped = clamp_f64(t, 0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Step => {
                if clamped < 1.0 - EPSILON_NORM {
                    0.0
                } else {
                    1.0
                }
            }
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
            Self::Exponential { curvature_milli } => {
                let k = f64::from(curvature_milli) / 1000.0;
                if k.abs() < 1e-6 {
                    clamped
                } else {
                    let denom = k.exp() - 1.0;
                    if denom.abs() < 1e-12 {
                        clamped
                    } else {
                        ((k * clamped).exp() - 1.0) / denom
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionKeyframe {
    pub time_norm: f64,
    pub value: f64,
    pub interpolation: InterpolationMode,
}

impl ExpressionKeyframe {
    pub fn new(
        lane: ExpressionLaneKind,
        time_norm: f64,
        value: f64,
        interpolation: InterpolationMode,
        bend_range_semitones: f64,
    ) -> Result<Self, MpeSpecError> {
        if !is_in_range(time_norm, 0.0, 1.0) {
            return Err(MpeSpecError::InvalidNormalizedTime {
                time_milli: to_milli(time_norm),
            });
        }
        validate_lane_value(lane, value, bend_range_semitones)?;
        Ok(Self {
            time_norm,
            value,
            interpolation,
        })
    }

    pub fn time_key(&self) -> i64 {
        (self.time_norm * 1_000_000.0).round() as i64
    }
}

pub fn validate_lane_value(
    lane: ExpressionLaneKind,
    value: f64,
    bend_range_semitones: f64,
) -> Result<f64, MpeSpecError> {
    match lane {
        ExpressionLaneKind::PitchBend => {
            let limit = validate_bend_range(bend_range_semitones)?;
            if !is_in_range(value, -limit, limit) {
                return Err(MpeSpecError::PitchBendValueOutOfRange {
                    semitones_milli: to_milli(value),
                    limit_milli: to_milli(limit),
                });
            }
            Ok(value)
        }
        ExpressionLaneKind::SlideCc74 | ExpressionLaneKind::ChannelPressure => {
            if !is_in_range(value, 0.0, 1.0) {
                return Err(MpeSpecError::NormalizedValueOutOfRange {
                    lane,
                    value_milli: to_milli(value),
                });
            }
            Ok(value)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionCurve {
    pub lane: ExpressionLaneKind,
    pub bend_range_semitones: f64,
    keyframes: Vec<ExpressionKeyframe>,
}

impl NoteExpressionCurve {
    pub fn new(lane: ExpressionLaneKind, bend_range_semitones: f64) -> Result<Self, MpeSpecError> {
        Ok(Self {
            lane,
            bend_range_semitones: validate_bend_range(bend_range_semitones)?,
            keyframes: Vec::new(),
        })
    }

    pub fn flat(lane: ExpressionLaneKind, bend_range_semitones: f64) -> Result<Self, MpeSpecError> {
        let mut curve = Self::new(lane, bend_range_semitones)?;
        let default_val = lane.default_value();
        curve.upsert_keyframe(0.0, default_val, InterpolationMode::Linear)?;
        curve.upsert_keyframe(1.0, default_val, InterpolationMode::Linear)?;
        Ok(curve)
    }

    pub fn len(&self) -> usize {
        self.keyframes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keyframes.is_empty()
    }

    pub fn upsert_keyframe(
        &mut self,
        time_norm: f64,
        value: f64,
        interpolation: InterpolationMode,
    ) -> Result<(), MpeSpecError> {
        let kf = ExpressionKeyframe::new(
            self.lane,
            time_norm,
            value,
            interpolation,
            self.bend_range_semitones,
        )?;
        let key = kf.time_key();
        if let Some(existing) = self
            .keyframes
            .iter_mut()
            .find(|item| item.time_key() == key)
        {
            *existing = kf;
            return Ok(());
        }
        if self.keyframes.len() >= MAX_KEYFRAMES_PER_LANE {
            return Err(MpeSpecError::KeyframeLimitExceeded {
                lane: self.lane,
                limit: MAX_KEYFRAMES_PER_LANE,
            });
        }
        let pos = self.keyframes.partition_point(|item| item.time_key() < key);
        self.keyframes.insert(pos, kf);
        Ok(())
    }

    pub fn remove_keyframe_at(
        &mut self,
        time_norm: f64,
    ) -> Result<ExpressionKeyframe, MpeSpecError> {
        if !is_in_range(time_norm, 0.0, 1.0) {
            return Err(MpeSpecError::InvalidNormalizedTime {
                time_milli: to_milli(time_norm),
            });
        }
        let key = (time_norm * 1_000_000.0).round() as i64;
        if let Some(pos) = self
            .keyframes
            .iter()
            .position(|item| item.time_key() == key)
        {
            Ok(self.keyframes.remove(pos))
        } else {
            Err(MpeSpecError::KeyframeNotFound {
                lane: self.lane,
                time_milli: to_milli(time_norm),
            })
        }
    }

    pub fn evaluate_normalized(&self, time_norm: f64) -> f64 {
        let t = clamp_f64(time_norm, 0.0, 1.0);
        if self.keyframes.is_empty() {
            return self.lane.default_value();
        }
        if self.keyframes.len() == 1 || t <= self.keyframes[0].time_norm {
            return self.keyframes[0].value;
        }
        let last_idx = self.keyframes.len() - 1;
        if t >= self.keyframes[last_idx].time_norm {
            return self.keyframes[last_idx].value;
        }
        let right_idx = self.keyframes.partition_point(|item| item.time_norm < t);
        if right_idx == 0 {
            return self.keyframes[0].value;
        }
        let left = &self.keyframes[right_idx - 1];
        let right = &self.keyframes[right_idx];
        let span = right.time_norm - left.time_norm;
        if span <= EPSILON_NORM {
            return right.value;
        }
        let eased = left.interpolation.apply((t - left.time_norm) / span);
        left.value + (right.value - left.value) * eased
    }

    pub fn compile(&self) -> CompiledNoteExpressionLane {
        let default_value = self.lane.default_value() as f32;
        if self.keyframes.is_empty() {
            return CompiledNoteExpressionLane::inactive(self.lane, default_value);
        }
        let mut samples = [default_value; COMPILED_MPE_POINTS];
        let denom = (COMPILED_MPE_POINTS - 1) as f64;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for (idx, slot) in samples.iter_mut().enumerate() {
            let v = self.evaluate_normalized((idx as f64) / denom) as f32;
            *slot = v;
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        CompiledNoteExpressionLane {
            lane: self.lane,
            samples,
            default_value,
            min_value: min_v,
            max_value: max_v,
            active: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledNoteExpressionLane {
    pub lane: ExpressionLaneKind,
    pub samples: [f32; COMPILED_MPE_POINTS],
    pub default_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub active: bool,
}

impl CompiledNoteExpressionLane {
    pub fn inactive(lane: ExpressionLaneKind, default_value: f32) -> Self {
        Self {
            lane,
            samples: [default_value; COMPILED_MPE_POINTS],
            default_value,
            min_value: default_value,
            max_value: default_value,
            active: false,
        }
    }

    pub fn sample_normalized(&self, time_norm: f32) -> f32 {
        if !self.active {
            return self.default_value;
        }
        let clamped = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scaled = clamped * ((COMPILED_MPE_POINTS - 1) as f32);
        let base_idx = scaled as usize;
        let next_idx = (base_idx + 1).min(COMPILED_MPE_POINTS - 1);
        let frac = scaled - (base_idx as f32);
        let a = self.samples[base_idx];
        a + (self.samples[next_idx] - a) * frac
    }

    pub fn validate(&self) -> Result<(), MpeSpecError> {
        if !self.default_value.is_finite() || self.samples.iter().any(|s| !s.is_finite()) {
            return Err(MpeSpecError::InvalidCompiledLane {
                reason: "采样表包含非有限浮点数",
            });
        }
        if self.min_value > self.max_value {
            return Err(MpeSpecError::InvalidCompiledLane {
                reason: "最小值大于最大值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeExpressionSample {
    pub pitch_bend_semitones: f64,
    pub slide_norm: f64,
    pub pressure_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionSet {
    pub pitch_bend: NoteExpressionCurve,
    pub slide_cc74: NoteExpressionCurve,
    pub pressure: NoteExpressionCurve,
}

impl NoteExpressionSet {
    pub fn flat(bend_range_semitones: f64) -> Result<Self, MpeSpecError> {
        Ok(Self {
            pitch_bend: NoteExpressionCurve::flat(
                ExpressionLaneKind::PitchBend,
                bend_range_semitones,
            )?,
            slide_cc74: NoteExpressionCurve::flat(
                ExpressionLaneKind::SlideCc74,
                bend_range_semitones,
            )?,
            pressure: NoteExpressionCurve::flat(
                ExpressionLaneKind::ChannelPressure,
                bend_range_semitones,
            )?,
        })
    }

    pub fn sample_all(&self, time_norm: f64) -> MpeExpressionSample {
        MpeExpressionSample {
            pitch_bend_semitones: self.pitch_bend.evaluate_normalized(time_norm),
            slide_norm: self.slide_cc74.evaluate_normalized(time_norm),
            pressure_norm: self.pressure.evaluate_normalized(time_norm),
        }
    }

    pub fn compile(&self) -> CompiledMpeNoteLanes {
        CompiledMpeNoteLanes {
            pitch_bend: self.pitch_bend.compile(),
            slide_cc74: self.slide_cc74.compile(),
            pressure: self.pressure.compile(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledMpeNoteLanes {
    pub pitch_bend: CompiledNoteExpressionLane,
    pub slide_cc74: CompiledNoteExpressionLane,
    pub pressure: CompiledNoteExpressionLane,
}

impl CompiledMpeNoteLanes {
    pub fn sample_normalized(&self, time_norm: f32) -> MpeExpressionSample {
        MpeExpressionSample {
            pitch_bend_semitones: f64::from(self.pitch_bend.sample_normalized(time_norm)),
            slide_norm: f64::from(self.slide_cc74.sample_normalized(time_norm)),
            pressure_norm: f64::from(self.pressure.sample_normalized(time_norm)),
        }
    }

    pub fn validate(&self) -> Result<(), MpeSpecError> {
        self.pitch_bend.validate()?;
        self.slide_cc74.validate()?;
        self.pressure.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeNoteSpec {
    pub note_id: u64,
    pub midi_note: u8,
    pub range: TickRange,
    pub strike_velocity: u8,
    pub release_velocity: u8,
    pub zone: MpeZoneKind,
    pub groove_offset_ticks: i64,
    pub expressions: NoteExpressionSet,
}

impl MpeNoteSpec {
    pub fn new(
        note_id: u64,
        midi_note: u8,
        range: TickRange,
        strike_velocity: u8,
        release_velocity: u8,
        zone: MpeZoneKind,
        bend_range_semitones: f64,
    ) -> Result<Self, MpeSpecError> {
        if midi_note > CC_MAX_7BIT {
            return Err(MpeSpecError::InvalidMidiNote { midi_note });
        }
        Ok(Self {
            note_id,
            midi_note,
            range,
            strike_velocity: validate_midi_7bit("触发力度", strike_velocity)?,
            release_velocity: validate_midi_7bit("释音力度", release_velocity)?,
            zone,
            groove_offset_ticks: 0,
            expressions: NoteExpressionSet::flat(bend_range_semitones)?,
        })
    }

    pub fn effective_range(&self) -> TickRange {
        self.range.shifted(self.groove_offset_ticks)
    }

    pub fn sample_at_tick(&self, tick: u64) -> MpeExpressionSample {
        let eff = self.effective_range();
        self.expressions.sample_all(eff.normalized_position(tick))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledMpeNote {
    pub note_id: u64,
    pub midi_note: u8,
    pub effective_range: TickRange,
    pub strike_velocity: u8,
    pub release_velocity: u8,
    pub zone: MpeZoneKind,
    pub lanes: CompiledMpeNoteLanes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledMpeSnapshot {
    notes: Vec<CompiledMpeNote>,
    index_by_id: BTreeMap<u64, usize>,
}

impl CompiledMpeSnapshot {
    pub fn compile_from_notes(specs: &[MpeNoteSpec]) -> Result<Self, MpeSpecError> {
        let mut notes = Vec::with_capacity(specs.len());
        for spec in specs {
            let lanes = spec.expressions.compile();
            lanes.validate()?;
            notes.push(CompiledMpeNote {
                note_id: spec.note_id,
                midi_note: spec.midi_note,
                effective_range: spec.effective_range(),
                strike_velocity: spec.strike_velocity,
                release_velocity: spec.release_velocity,
                zone: spec.zone,
                lanes,
            });
        }
        notes.sort_by_key(|n| (n.effective_range.start_tick, n.note_id));
        let mut index_by_id = BTreeMap::new();
        for (idx, note) in notes.iter().enumerate() {
            index_by_id.insert(note.note_id, idx);
        }
        Ok(Self { notes, index_by_id })
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn get_by_id(&self, note_id: u64) -> Option<&CompiledMpeNote> {
        let idx = *self.index_by_id.get(&note_id)?;
        self.notes.get(idx)
    }

    pub fn active_at_tick(&self, tick: u64) -> Vec<&CompiledMpeNote> {
        let mut out = Vec::new();
        for note in &self.notes {
            if note.effective_range.start_tick > tick {
                break;
            }
            if note.effective_range.contains_tick(tick) {
                out.push(note);
            }
        }
        out
    }
}

pub fn encode_pitch_bend_14bit(semitones: f64, range_semitones: f64) -> Result<u16, MpeSpecError> {
    let range = validate_bend_range(range_semitones)?;
    if !is_in_range(semitones, -range, range) {
        return Err(MpeSpecError::PitchBendValueOutOfRange {
            semitones_milli: to_milli(semitones),
            limit_milli: to_milli(range),
        });
    }
    let norm = semitones / range;
    let span = if norm >= 0.0 {
        f64::from(PITCH_BEND_14BIT_MAX - PITCH_BEND_14BIT_CENTER)
    } else {
        f64::from(PITCH_BEND_14BIT_CENTER)
    };
    let raw = f64::from(PITCH_BEND_14BIT_CENTER) + norm * span;
    Ok(clamp_f64(raw.round(), 0.0, f64::from(PITCH_BEND_14BIT_MAX)) as u16)
}

pub fn decode_pitch_bend_14bit(raw: u16, range_semitones: f64) -> Result<f64, MpeSpecError> {
    let range = validate_bend_range(range_semitones)?;
    if raw > PITCH_BEND_14BIT_MAX {
        return Err(MpeSpecError::InvalidPitchBend14Bit { value: raw });
    }
    let norm = if raw >= PITCH_BEND_14BIT_CENTER {
        f64::from(raw - PITCH_BEND_14BIT_CENTER)
            / f64::from(PITCH_BEND_14BIT_MAX - PITCH_BEND_14BIT_CENTER)
    } else {
        -(f64::from(PITCH_BEND_14BIT_CENTER - raw) / f64::from(PITCH_BEND_14BIT_CENTER))
    };
    Ok(norm * range)
}

pub fn encode_slide_cc74(norm: f64) -> Result<u8, MpeSpecError> {
    validate_lane_value(
        ExpressionLaneKind::SlideCc74,
        norm,
        DEFAULT_MEMBER_BEND_SEMITONES,
    )?;
    Ok((norm * f64::from(CC_MAX_7BIT)).round() as u8)
}

pub fn decode_slide_cc74(raw: u8) -> Result<f64, MpeSpecError> {
    validate_midi_7bit("滑音 CC74", raw)?;
    Ok(f64::from(raw) / f64::from(CC_MAX_7BIT))
}

pub fn encode_pressure_7bit(norm: f64) -> Result<u8, MpeSpecError> {
    validate_lane_value(
        ExpressionLaneKind::ChannelPressure,
        norm,
        DEFAULT_MEMBER_BEND_SEMITONES,
    )?;
    Ok((norm * f64::from(CC_MAX_7BIT)).round() as u8)
}

pub fn decode_pressure_7bit(raw: u8) -> Result<f64, MpeSpecError> {
    validate_midi_7bit("逐音符压感", raw)?;
    Ok(f64::from(raw) / f64::from(CC_MAX_7BIT))
}

pub fn encode_per_note_pitch_bend_32bit(
    semitones: f64,
    range_semitones: f64,
) -> Result<u32, MpeSpecError> {
    let range = validate_bend_range(range_semitones)?;
    if !is_in_range(semitones, -range, range) {
        return Err(MpeSpecError::PitchBendValueOutOfRange {
            semitones_milli: to_milli(semitones),
            limit_milli: to_milli(range),
        });
    }
    let norm = semitones / range;
    let span = if norm >= 0.0 {
        f64::from(UMP_MAX_32BIT - UMP_CENTER_32BIT)
    } else {
        f64::from(UMP_CENTER_32BIT)
    };
    let raw = f64::from(UMP_CENTER_32BIT) + norm * span;
    Ok(clamp_f64(raw.round(), 0.0, f64::from(UMP_MAX_32BIT)) as u32)
}

pub fn decode_per_note_pitch_bend_32bit(
    raw: u32,
    range_semitones: f64,
) -> Result<f64, MpeSpecError> {
    let range = validate_bend_range(range_semitones)?;
    let norm = if raw >= UMP_CENTER_32BIT {
        f64::from(raw - UMP_CENTER_32BIT) / f64::from(UMP_MAX_32BIT - UMP_CENTER_32BIT)
    } else {
        -(f64::from(UMP_CENTER_32BIT - raw) / f64::from(UMP_CENTER_32BIT))
    };
    Ok(norm * range)
}

pub fn encode_per_note_controller_32bit(
    lane: ExpressionLaneKind,
    norm: f64,
) -> Result<u32, MpeSpecError> {
    validate_lane_value(lane, norm, DEFAULT_MEMBER_BEND_SEMITONES)?;
    Ok(clamp_f64(
        (norm * f64::from(UMP_MAX_32BIT)).round(),
        0.0,
        f64::from(UMP_MAX_32BIT),
    ) as u32)
}

pub fn decode_per_note_controller_32bit(raw: u32) -> f64 {
    f64::from(raw) / f64::from(UMP_MAX_32BIT)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationPolicy {
    RoundRobin,
    LowestChannel,
    LeastRecentlyUsed,
    NoteNumberSticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealPolicy {
    OldestActive,
    LowestVelocity,
    ReleasedFirst,
    SameNoteFirst,
    RejectNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberChannelState {
    Idle,
    Active,
    Releasing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberChannelSlot {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub state: MemberChannelState,
    pub note_id: Option<u64>,
    pub midi_note: Option<u8>,
    pub strike_velocity: u8,
    pub assigned_seq: u64,
    pub last_released_seq: u64,
    pub last_active_tick: u64,
    pub last_pitch_bend_14bit: u16,
    pub last_slide_cc74: u8,
    pub last_pressure_7bit: u8,
    pub allocation_count: u64,
    pub steal_count: u64,
}

impl MemberChannelSlot {
    fn new(channel: u8, zone: MpeZoneKind) -> Self {
        Self {
            channel,
            zone,
            state: MemberChannelState::Idle,
            note_id: None,
            midi_note: None,
            strike_velocity: 0,
            assigned_seq: 0,
            last_released_seq: 0,
            last_active_tick: 0,
            last_pitch_bend_14bit: PITCH_BEND_14BIT_CENTER,
            last_slide_cc74: (DEFAULT_SLIDE_VALUE * f64::from(CC_MAX_7BIT)).round() as u8,
            last_pressure_7bit: 0,
            allocation_count: 0,
            steal_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelAllocationOutcome {
    Assigned {
        zone: MpeZoneKind,
        channel: u8,
        note_id: u64,
    },
    ReusedSameNote {
        zone: MpeZoneKind,
        channel: u8,
        note_id: u64,
    },
    Stolen {
        zone: MpeZoneKind,
        channel: u8,
        note_id: u64,
        evicted_note_id: u64,
        evicted_midi_note: u8,
        reason: StealPolicy,
    },
}

impl ChannelAllocationOutcome {
    pub fn channel(&self) -> u8 {
        match self {
            Self::Assigned { channel, .. }
            | Self::ReusedSameNote { channel, .. }
            | Self::Stolen { channel, .. } => *channel,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeChannelAllocator {
    zone: MpeZoneConfig,
    allocation_policy: AllocationPolicy,
    steal_policy: StealPolicy,
    ordered_channels: Vec<u8>,
    slots: BTreeMap<u8, MemberChannelSlot>,
    active_by_note_id: BTreeMap<u64, u8>,
    sticky_by_midi_note: BTreeMap<u8, u8>,
    round_robin_cursor: usize,
    seq_counter: u64,
    total_allocations: u64,
    total_steals: u64,
    total_rejections: u64,
    peak_active_voices: usize,
}

impl MpeChannelAllocator {
    pub fn new(
        zone: MpeZoneConfig,
        allocation_policy: AllocationPolicy,
        steal_policy: StealPolicy,
    ) -> Self {
        let ordered_channels = zone.member_channels();
        let mut slots = BTreeMap::new();
        for &ch in &ordered_channels {
            slots.insert(ch, MemberChannelSlot::new(ch, zone.kind));
        }
        Self {
            zone,
            allocation_policy,
            steal_policy,
            ordered_channels,
            slots,
            active_by_note_id: BTreeMap::new(),
            sticky_by_midi_note: BTreeMap::new(),
            round_robin_cursor: 0,
            seq_counter: 0,
            total_allocations: 0,
            total_steals: 0,
            total_rejections: 0,
            peak_active_voices: 0,
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_by_note_id.len()
    }

    pub fn allocate_note(
        &mut self,
        note_id: u64,
        midi_note: u8,
        strike_velocity: u8,
        tick: u64,
    ) -> Result<ChannelAllocationOutcome, MpeSpecError> {
        if !self.zone.is_enabled() || self.ordered_channels.is_empty() {
            return Err(MpeSpecError::ZoneDisabled {
                zone: self.zone.kind,
            });
        }
        if midi_note > CC_MAX_7BIT {
            return Err(MpeSpecError::InvalidMidiNote { midi_note });
        }
        let vel = validate_midi_7bit("触发力度", strike_velocity)?;
        if self.active_by_note_id.contains_key(&note_id) {
            return Err(MpeSpecError::DuplicateActiveNote { note_id });
        }
        if let Some((idx, ch)) = self.pick_idle_channel(midi_note) {
            let reused = self.sticky_by_midi_note.get(&midi_note).copied() == Some(ch);
            self.assign_slot(ch, note_id, midi_note, vel, tick, false);
            self.round_robin_cursor = (idx + 1) % self.ordered_channels.len();
            if reused && self.allocation_policy == AllocationPolicy::NoteNumberSticky {
                return Ok(ChannelAllocationOutcome::ReusedSameNote {
                    zone: self.zone.kind,
                    channel: ch,
                    note_id,
                });
            }
            return Ok(ChannelAllocationOutcome::Assigned {
                zone: self.zone.kind,
                channel: ch,
                note_id,
            });
        }
        if self.steal_policy == StealPolicy::RejectNew {
            self.total_rejections = self.total_rejections.saturating_add(1);
            return Err(MpeSpecError::NoAvailableMemberChannel {
                zone: self.zone.kind,
            });
        }
        let Some((steal_idx, steal_ch, evicted_id, evicted_note)) =
            self.pick_steal_candidate(midi_note)
        else {
            self.total_rejections = self.total_rejections.saturating_add(1);
            return Err(MpeSpecError::NoAvailableMemberChannel {
                zone: self.zone.kind,
            });
        };
        self.active_by_note_id.remove(&evicted_id);
        self.assign_slot(steal_ch, note_id, midi_note, vel, tick, true);
        self.round_robin_cursor = (steal_idx + 1) % self.ordered_channels.len();
        self.total_steals = self.total_steals.saturating_add(1);
        Ok(ChannelAllocationOutcome::Stolen {
            zone: self.zone.kind,
            channel: steal_ch,
            note_id,
            evicted_note_id: evicted_id,
            evicted_midi_note: evicted_note,
            reason: self.steal_policy,
        })
    }

    fn pick_idle_channel(&self, midi_note: u8) -> Option<(usize, u8)> {
        if self.allocation_policy == AllocationPolicy::NoteNumberSticky
            && let Some(&preferred) = self.sticky_by_midi_note.get(&midi_note)
            && let Some(slot) = self.slots.get(&preferred)
            && slot.state == MemberChannelState::Idle
            && let Some(idx) = self.ordered_channels.iter().position(|&c| c == preferred)
        {
            return Some((idx, preferred));
        }
        match self.allocation_policy {
            AllocationPolicy::LowestChannel => self
                .ordered_channels
                .iter()
                .enumerate()
                .filter(|(_, ch)| {
                    self.slots
                        .get(ch)
                        .is_some_and(|s| s.state == MemberChannelState::Idle)
                })
                .min_by_key(|(_, ch)| **ch)
                .map(|(i, &c)| (i, c)),
            AllocationPolicy::LeastRecentlyUsed => self
                .ordered_channels
                .iter()
                .enumerate()
                .filter_map(|(i, &ch)| {
                    let s = self.slots.get(&ch)?;
                    if s.state == MemberChannelState::Idle {
                        Some((s.last_released_seq, i, ch))
                    } else {
                        None
                    }
                })
                .min_by_key(|k| (k.0, k.1, k.2))
                .map(|(_, i, c)| (i, c)),
            AllocationPolicy::RoundRobin | AllocationPolicy::NoteNumberSticky => {
                let len = self.ordered_channels.len();
                for offset in 0..len {
                    let idx = (self.round_robin_cursor + offset) % len;
                    let ch = self.ordered_channels[idx];
                    if self
                        .slots
                        .get(&ch)
                        .is_some_and(|s| s.state == MemberChannelState::Idle)
                    {
                        return Some((idx, ch));
                    }
                }
                None
            }
        }
    }

    fn pick_steal_candidate(&self, incoming_midi_note: u8) -> Option<(usize, u8, u64, u8)> {
        if self.steal_policy == StealPolicy::SameNoteFirst {
            for (idx, &ch) in self.ordered_channels.iter().enumerate() {
                if let Some(s) = self.slots.get(&ch)
                    && s.midi_note == Some(incoming_midi_note)
                    && let (Some(eid), Some(enote)) = (s.note_id, s.midi_note)
                {
                    return Some((idx, ch, eid, enote));
                }
            }
        }
        if self.steal_policy == StealPolicy::ReleasedFirst
            && let Some((_, idx, ch, eid, enote)) = self
                .ordered_channels
                .iter()
                .enumerate()
                .filter_map(|(idx, &ch)| {
                    let s = self.slots.get(&ch)?;
                    if s.state == MemberChannelState::Releasing {
                        Some((s.assigned_seq, idx, ch, s.note_id?, s.midi_note?))
                    } else {
                        None
                    }
                })
                .min_by_key(|k| k.0)
        {
            return Some((idx, ch, eid, enote));
        }
        if self.steal_policy == StealPolicy::LowestVelocity {
            return self
                .ordered_channels
                .iter()
                .enumerate()
                .filter_map(|(idx, &ch)| {
                    let s = self.slots.get(&ch)?;
                    Some((
                        s.strike_velocity,
                        s.assigned_seq,
                        idx,
                        ch,
                        s.note_id?,
                        s.midi_note?,
                    ))
                })
                .min_by_key(|k| (k.0, k.1))
                .map(|(_, _, idx, ch, eid, enote)| (idx, ch, eid, enote));
        }
        self.ordered_channels
            .iter()
            .enumerate()
            .filter_map(|(idx, &ch)| {
                let s = self.slots.get(&ch)?;
                Some((s.assigned_seq, idx, ch, s.note_id?, s.midi_note?))
            })
            .min_by_key(|k| k.0)
            .map(|(_, idx, ch, eid, enote)| (idx, ch, eid, enote))
    }

    fn assign_slot(
        &mut self,
        channel: u8,
        note_id: u64,
        midi_note: u8,
        velocity: u8,
        tick: u64,
        is_steal: bool,
    ) {
        self.seq_counter = self.seq_counter.saturating_add(1);
        self.total_allocations = self.total_allocations.saturating_add(1);
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.state = MemberChannelState::Active;
            slot.note_id = Some(note_id);
            slot.midi_note = Some(midi_note);
            slot.strike_velocity = velocity;
            slot.assigned_seq = self.seq_counter;
            slot.last_active_tick = tick;
            slot.allocation_count = slot.allocation_count.saturating_add(1);
            if is_steal {
                slot.steal_count = slot.steal_count.saturating_add(1);
            }
            slot.last_pitch_bend_14bit = PITCH_BEND_14BIT_CENTER;
            slot.last_slide_cc74 = (DEFAULT_SLIDE_VALUE * f64::from(CC_MAX_7BIT)).round() as u8;
            slot.last_pressure_7bit = 0;
        }
        self.active_by_note_id.insert(note_id, channel);
        self.sticky_by_midi_note.insert(midi_note, channel);
        self.peak_active_voices = self.peak_active_voices.max(self.active_by_note_id.len());
    }

    pub fn mark_releasing(&mut self, note_id: u64, tick: u64) -> Result<u8, MpeSpecError> {
        let Some(&channel) = self.active_by_note_id.get(&note_id) else {
            return Err(MpeSpecError::NoteNotActive { note_id });
        };
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.state = MemberChannelState::Releasing;
            slot.last_active_tick = tick;
        }
        Ok(channel)
    }

    pub fn release_note(&mut self, note_id: u64, tick: u64) -> Result<u8, MpeSpecError> {
        let Some(channel) = self.active_by_note_id.remove(&note_id) else {
            return Err(MpeSpecError::NoteNotActive { note_id });
        };
        self.seq_counter = self.seq_counter.saturating_add(1);
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.state = MemberChannelState::Idle;
            slot.note_id = None;
            slot.midi_note = None;
            slot.strike_velocity = 0;
            slot.last_released_seq = self.seq_counter;
            slot.last_active_tick = tick;
        }
        Ok(channel)
    }

    pub fn update_channel_expression(
        &mut self,
        note_id: u64,
        sample: MpeExpressionSample,
    ) -> Result<u8, MpeSpecError> {
        let Some(&channel) = self.active_by_note_id.get(&note_id) else {
            return Err(MpeSpecError::NoteNotActive { note_id });
        };
        let bend = encode_pitch_bend_14bit(
            sample.pitch_bend_semitones,
            self.zone.member_pitch_bend_semitones,
        )?;
        let slide = encode_slide_cc74(sample.slide_norm)?;
        let pressure = encode_pressure_7bit(sample.pressure_norm)?;
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.last_pitch_bend_14bit = bend;
            slot.last_slide_cc74 = slide;
            slot.last_pressure_7bit = pressure;
        }
        Ok(channel)
    }

    pub fn panic_all_notes_off(&mut self) -> Vec<Midi1Message> {
        let mut msgs = Vec::with_capacity(self.ordered_channels.len() * 3);
        self.seq_counter = self.seq_counter.saturating_add(1);
        for &ch in &self.ordered_channels {
            if let Some(slot) = self.slots.get_mut(&ch) {
                slot.state = MemberChannelState::Idle;
                slot.note_id = None;
                slot.midi_note = None;
                slot.strike_velocity = 0;
                slot.last_released_seq = self.seq_counter;
            }
            for cc in [ALL_NOTES_OFF_CC, ALL_SOUND_OFF_CC, RESET_ALL_CONTROLLERS_CC] {
                msgs.push(Midi1Message::ControlChange {
                    channel: ch,
                    controller: cc,
                    value: 0,
                });
            }
        }
        self.active_by_note_id.clear();
        msgs
    }

    pub fn fairness_report(&self) -> MpeChannelFairnessReport {
        let mut per_channel = BTreeMap::new();
        let mut min_alloc = u64::MAX;
        let mut max_alloc = 0_u64;
        for &ch in &self.ordered_channels {
            let count = match self.slots.get(&ch) {
                Some(s) => s.allocation_count,
                None => 0,
            };
            per_channel.insert(ch, count);
            min_alloc = min_alloc.min(count);
            max_alloc = max_alloc.max(count);
        }
        if self.ordered_channels.is_empty() {
            min_alloc = 0;
        }
        let mean = if self.ordered_channels.is_empty() {
            0.0
        } else {
            (self.total_allocations as f64) / (self.ordered_channels.len() as f64)
        };
        let steal_ratio = if self.total_allocations == 0 {
            0.0
        } else {
            (self.total_steals as f64) / (self.total_allocations as f64)
        };
        MpeChannelFairnessReport {
            zone: self.zone.kind,
            total_allocations: self.total_allocations,
            total_steals: self.total_steals,
            total_rejections: self.total_rejections,
            peak_active_voices: self.peak_active_voices,
            min_allocations: min_alloc,
            max_allocations: max_alloc,
            allocation_spread: max_alloc.saturating_sub(min_alloc),
            mean_allocations: mean,
            steal_ratio,
            per_channel_allocations: per_channel,
        }
    }

    pub fn validate_invariants(&self) -> Vec<MpeDiagnostic> {
        let mut diags = Vec::new();
        for (&note_id, &ch) in &self.active_by_note_id {
            if !self
                .slots
                .get(&ch)
                .is_some_and(|s| s.note_id == Some(note_id) && s.state != MemberChannelState::Idle)
            {
                diags.push(MpeDiagnostic {
                    code: MpeDiagnosticCode::ChannelStateMismatch,
                    severity: MpeDiagnosticSeverity::Error,
                    channel: Some(ch),
                    note_id: Some(note_id),
                    message_zh: "通道槽位状态与活跃音符映射不一致".to_string(),
                });
            }
        }
        for (&ch, slot) in &self.slots {
            if slot.state != MemberChannelState::Idle
                && slot
                    .note_id
                    .is_none_or(|nid| self.active_by_note_id.get(&nid).copied() != Some(ch))
            {
                diags.push(MpeDiagnostic {
                    code: MpeDiagnosticCode::ChannelStateMismatch,
                    severity: MpeDiagnosticSeverity::Error,
                    channel: Some(ch),
                    note_id: slot.note_id,
                    message_zh: "非空闲通道未在活跃映射表中反向登记".to_string(),
                });
            }
        }
        diags
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeChannelFairnessReport {
    pub zone: MpeZoneKind,
    pub total_allocations: u64,
    pub total_steals: u64,
    pub total_rejections: u64,
    pub peak_active_voices: usize,
    pub min_allocations: u64,
    pub max_allocations: u64,
    pub allocation_spread: u64,
    pub mean_allocations: f64,
    pub steal_ratio: f64,
    pub per_channel_allocations: BTreeMap<u8, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Midi1Message {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    PitchBend14 {
        channel: u8,
        value: u16,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
}

impl Midi1Message {
    pub fn channel(self) -> u8 {
        match self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::PitchBend14 { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ChannelPressure { channel, .. } => channel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Midi2UmpMessage {
    PerNotePitchBend {
        group: u8,
        channel: u8,
        note: u8,
        data_32bit: u32,
    },
    PerNoteController {
        group: u8,
        channel: u8,
        note: u8,
        controller_index: u8,
        data_32bit: u32,
    },
}

impl Midi2UmpMessage {
    pub fn to_words(self) -> [u32; 2] {
        match self {
            Self::PerNotePitchBend {
                group,
                channel,
                note,
                data_32bit,
            } => [
                (0x4_u32 << 28)
                    | (u32::from(group & 0x0F) << 24)
                    | (0x6_u32 << 20)
                    | (u32::from(channel & 0x0F) << 16)
                    | (u32::from(note & 0x7F) << 8),
                data_32bit,
            ],
            Self::PerNoteController {
                group,
                channel,
                note,
                controller_index,
                data_32bit,
            } => [
                (0x4_u32 << 28)
                    | (u32::from(group & 0x0F) << 24)
                    | (0x1_u32 << 20)
                    | (u32::from(channel & 0x0F) << 16)
                    | (u32::from(note & 0x7F) << 8)
                    | u32::from(controller_index & 0x7F),
                data_32bit,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeEmitterThresholds {
    pub pitch_bend_deadband_14bit: u16,
    pub slide_deadband_7bit: u8,
    pub pressure_deadband_7bit: u8,
}

impl Default for MpeEmitterThresholds {
    fn default() -> Self {
        Self {
            pitch_bend_deadband_14bit: 1,
            slide_deadband_7bit: 0,
            pressure_deadband_7bit: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EmitterChannelCache {
    bend_14bit: u16,
    slide_cc74: u8,
    pressure_7bit: u8,
    primed: bool,
}

impl EmitterChannelCache {
    fn empty() -> Self {
        Self {
            bend_14bit: PITCH_BEND_14BIT_CENTER,
            slide_cc74: (DEFAULT_SLIDE_VALUE * f64::from(CC_MAX_7BIT)).round() as u8,
            pressure_7bit: 0,
            primed: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeExpressionEmitter {
    bend_range_semitones: f64,
    thresholds: MpeEmitterThresholds,
    caches: BTreeMap<u8, EmitterChannelCache>,
    suppressed_count: u64,
}

impl MpeExpressionEmitter {
    pub fn new(
        bend_range_semitones: f64,
        thresholds: MpeEmitterThresholds,
    ) -> Result<Self, MpeSpecError> {
        Ok(Self {
            bend_range_semitones: validate_bend_range(bend_range_semitones)?,
            thresholds,
            caches: BTreeMap::new(),
            suppressed_count: 0,
        })
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), MpeSpecError> {
        validate_channel(channel)?;
        self.caches.insert(channel, EmitterChannelCache::empty());
        Ok(())
    }

    pub fn emit_sample(
        &mut self,
        channel: u8,
        sample: MpeExpressionSample,
    ) -> Result<Vec<Midi1Message>, MpeSpecError> {
        validate_channel(channel)?;
        let bend = encode_pitch_bend_14bit(sample.pitch_bend_semitones, self.bend_range_semitones)?;
        let slide = encode_slide_cc74(sample.slide_norm)?;
        let pressure = encode_pressure_7bit(sample.pressure_norm)?;
        let entry = self
            .caches
            .entry(channel)
            .or_insert_with(EmitterChannelCache::empty);
        let mut msgs = Vec::with_capacity(3);
        if !entry.primed
            || bend.abs_diff(entry.bend_14bit) > self.thresholds.pitch_bend_deadband_14bit
        {
            entry.bend_14bit = bend;
            msgs.push(Midi1Message::PitchBend14 {
                channel,
                value: bend,
            });
        } else {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
        }
        if !entry.primed || slide.abs_diff(entry.slide_cc74) > self.thresholds.slide_deadband_7bit {
            entry.slide_cc74 = slide;
            msgs.push(Midi1Message::ControlChange {
                channel,
                controller: CC74_SLIDE_NUMBER,
                value: slide,
            });
        } else {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
        }
        if !entry.primed
            || pressure.abs_diff(entry.pressure_7bit) > self.thresholds.pressure_deadband_7bit
        {
            entry.pressure_7bit = pressure;
            msgs.push(Midi1Message::ChannelPressure { channel, pressure });
        } else {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
        }
        entry.primed = true;
        Ok(msgs)
    }

    pub fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledMpeEvent {
    pub tick: u64,
    pub note_id: u64,
    pub message: Midi1Message,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeRenderPlan {
    pub range: TickRange,
    pub events: Vec<ScheduledMpeEvent>,
    pub fairness: MpeChannelFairnessReport,
}

pub fn render_notes_to_mpe_plan(
    zone: MpeZoneConfig,
    allocation_policy: AllocationPolicy,
    steal_policy: StealPolicy,
    notes: &[MpeNoteSpec],
    control_step_ticks: u64,
    thresholds: MpeEmitterThresholds,
) -> Result<MpeRenderPlan, MpeSpecError> {
    let step = control_step_ticks.max(1);
    let mut allocator = MpeChannelAllocator::new(zone.clone(), allocation_policy, steal_policy);
    let mut emitter = MpeExpressionEmitter::new(zone.member_pitch_bend_semitones, thresholds)?;
    let mut ordered_notes: Vec<&MpeNoteSpec> = notes.iter().collect();
    ordered_notes.sort_by_key(|n| (n.effective_range().start_tick, n.note_id));
    let mut min_tick = if ordered_notes.is_empty() {
        0
    } else {
        u64::MAX
    };
    let mut max_tick = 0_u64;
    let mut timeline: Vec<(u64, u8, u64, bool)> = Vec::new();
    let mut spec_by_id: BTreeMap<u64, &MpeNoteSpec> = BTreeMap::new();
    for spec in &ordered_notes {
        let eff = spec.effective_range();
        min_tick = min_tick.min(eff.start_tick);
        max_tick = max_tick.max(eff.end_tick);
        timeline.push((eff.start_tick, 1, spec.note_id, true));
        timeline.push((eff.end_tick, 0, spec.note_id, false));
        spec_by_id.insert(spec.note_id, *spec);
    }
    timeline.sort_by_key(|item| (item.0, item.1, item.2));
    let mut events = Vec::new();
    for (tick, _, note_id, is_note_on) in timeline {
        let Some(spec) = spec_by_id.get(&note_id).copied() else {
            continue;
        };
        if is_note_on {
            let outcome = allocator.allocate_note(
                spec.note_id,
                spec.midi_note,
                spec.strike_velocity,
                tick,
            )?;
            let ch = outcome.channel();
            if let ChannelAllocationOutcome::Stolen {
                evicted_midi_note, ..
            } = outcome
            {
                events.push(ScheduledMpeEvent {
                    tick,
                    note_id,
                    message: Midi1Message::NoteOff {
                        channel: ch,
                        note: evicted_midi_note,
                        velocity: 0,
                    },
                });
            }
            emitter.reset_channel(ch)?;
            for msg in emitter.emit_sample(ch, spec.sample_at_tick(tick))? {
                events.push(ScheduledMpeEvent {
                    tick,
                    note_id,
                    message: msg,
                });
            }
            events.push(ScheduledMpeEvent {
                tick,
                note_id,
                message: Midi1Message::NoteOn {
                    channel: ch,
                    note: spec.midi_note,
                    velocity: spec.strike_velocity,
                },
            });
            let eff = spec.effective_range();
            let mut ctrl_tick = eff.start_tick.saturating_add(step);
            while ctrl_tick < eff.end_tick {
                let sample = spec.sample_at_tick(ctrl_tick);
                allocator.update_channel_expression(spec.note_id, sample)?;
                for msg in emitter.emit_sample(ch, sample)? {
                    events.push(ScheduledMpeEvent {
                        tick: ctrl_tick,
                        note_id,
                        message: msg,
                    });
                }
                ctrl_tick = ctrl_tick.saturating_add(step);
            }
        } else if let Ok(ch) = allocator.release_note(spec.note_id, tick) {
            events.push(ScheduledMpeEvent {
                tick,
                note_id,
                message: Midi1Message::NoteOff {
                    channel: ch,
                    note: spec.midi_note,
                    velocity: spec.release_velocity,
                },
            });
        }
    }
    events.sort_by_key(|e| (e.tick, e.note_id));
    Ok(MpeRenderPlan {
        range: TickRange::new(min_tick, max_tick)?,
        events,
        fairness: allocator.fairness_report(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeDiagnosticSeverity {
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeDiagnosticCode {
    ChannelStateMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeDiagnostic {
    pub code: MpeDiagnosticCode,
    pub severity: MpeDiagnosticSeverity,
    pub channel: Option<u8>,
    pub note_id: Option<u64>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeLaneDiffSummary {
    pub lane: ExpressionLaneKind,
    pub max_abs_delta: f64,
    pub changed: bool,
}

pub fn diff_expression_curves(
    before: &NoteExpressionCurve,
    after: &NoteExpressionCurve,
    probe_points: usize,
) -> MpeLaneDiffSummary {
    let probes = probe_points.max(2);
    let mut max_delta = 0.0_f64;
    let denom = (probes - 1) as f64;
    for i in 0..probes {
        let t = (i as f64) / denom;
        max_delta =
            max_delta.max((before.evaluate_normalized(t) - after.evaluate_normalized(t)).abs());
    }
    let changed = max_delta > EPSILON_NORM || before.len() != after.len();
    MpeLaneDiffSummary {
        lane: before.lane,
        max_abs_delta: max_delta,
        changed,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeCopyEntry {
    pub key: &'static str,
    pub label_zh: &'static str,
}

pub fn ui_copy_catalog() -> [MpeCopyEntry; 10] {
    [
        MpeCopyEntry {
            key: "mpe.lane.pitch_bend",
            label_zh: "逐音符弯音",
        },
        MpeCopyEntry {
            key: "mpe.lane.slide_cc74",
            label_zh: "滑音 CC74",
        },
        MpeCopyEntry {
            key: "mpe.lane.pressure",
            label_zh: "逐音符压感",
        },
        MpeCopyEntry {
            key: "mpe.zone.lower",
            label_zh: "下分区",
        },
        MpeCopyEntry {
            key: "mpe.zone.upper",
            label_zh: "上分区",
        },
        MpeCopyEntry {
            key: "mpe.policy.round_robin",
            label_zh: "轮询分配",
        },
        MpeCopyEntry {
            key: "mpe.policy.lowest_channel",
            label_zh: "最小空闲通道",
        },
        MpeCopyEntry {
            key: "mpe.policy.lru",
            label_zh: "最久未使用",
        },
        MpeCopyEntry {
            key: "mpe.policy.sticky",
            label_zh: "音高粘滞优先",
        },
        MpeCopyEntry {
            key: "mpe.steal.reject",
            label_zh: "拒绝新音符",
        },
    ]
}

#[cfg(test)]
mod tests;
