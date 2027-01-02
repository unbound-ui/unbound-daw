use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIDI_CHANNEL_COUNT: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_MEMBER_COUNT: u8 = 15;
const DUAL_ZONE_MAX_MEMBERS: u8 = 14;
const MIDI_DATA_MAX: u8 = 127;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DEFAULT_MEMBER_BEND_RANGE: u8 = 48;
const DEFAULT_MASTER_BEND_RANGE: u8 = 2;
const MAX_BEND_RANGE_SEMITONES: u8 = 96;
const DEFAULT_TIMBRE_CC74: u8 = 64;
const PEDAL_ON_THRESHOLD: u8 = 64;
const DEFAULT_MAX_CURVE_SAMPLES: usize = 256;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_SUSTAIN: u8 = 64;
const CC_SOSTENUTO: u8 = 66;
const CC_TIMBRE: u8 = 74;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_ALL_NOTES_OFF: u8 = 123;
const RPN_PITCH_BEND_SENSITIVITY_MSB: u8 = 0;
const RPN_PITCH_BEND_SENSITIVITY_LSB: u8 = 0;
const RPN_MCM_MSB: u8 = 0;
const RPN_MCM_LSB: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneId {
    Lower,
    Upper,
}

impl MpeZoneId {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }
}

impl fmt::Display for MpeZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lower => write!(f, "下区"),
            Self::Upper => write!(f, "上区"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeSpecError {
    InvalidChannel(u8),
    InvalidMemberCount { zone: MpeZoneId, count: u8 },
    ZoneOverlap { lower_end: u8, upper_start: u8 },
    ZoneDisabled(MpeZoneId),
    InvalidBendRange { semitones: u8 },
    InvalidPitchBendValue(u16),
    InvalidMidiDataValue { field_name: &'static str, value: u8 },
    InvalidZeroVelocity,
    InvalidMcmChannel(u8),
    NoAvailableChannel { zone: MpeZoneId },
    ChannelNotInZone { zone: MpeZoneId, channel: u8 },
    UnassignedMemberChannel(u8),
    NoActiveNoteOnChannel { channel: u8 },
    InvalidTimestampOrder { previous: u64, current: u64 },
    InvalidCurveCapacity,
}

impl fmt::Display for MpeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "通道编号 {} 无效，合法范围为 0 至 15", ch)
            }
            Self::InvalidMemberCount { zone, count } => {
                write!(f, "{}成员通道数量 {} 超出合法范围（0 至 15）", zone, count)
            }
            Self::ZoneOverlap {
                lower_end,
                upper_start,
            } => {
                write!(
                    f,
                    "下区结束通道 {} 与上区起始通道 {} 存在重叠冲突",
                    lower_end, upper_start
                )
            }
            Self::ZoneDisabled(zone) => write!(f, "{}当前未启用", zone),
            Self::InvalidBendRange { semitones } => {
                write!(f, "弯音范围 {} 半音无效，合法范围为 1 至 96", semitones)
            }
            Self::InvalidPitchBendValue(raw) => {
                write!(f, "十四位弯音值 {} 超出合法范围（0 至 16383）", raw)
            }
            Self::InvalidMidiDataValue { field_name, value } => {
                write!(
                    f,
                    "{}数值 {} 超出七位合法范围（0 至 127）",
                    field_name, value
                )
            }
            Self::InvalidZeroVelocity => {
                write!(f, "音符触发力度不能为 0，合法范围为 1 至 127")
            }
            Self::InvalidMcmChannel(ch) => {
                write!(f, "区域配置消息目标通道 {} 无效，仅允许主通道 0 或 15", ch)
            }
            Self::NoAvailableChannel { zone } => {
                write!(f, "{}无可用成员通道且当前策略禁止抢占", zone)
            }
            Self::ChannelNotInZone { zone, channel } => {
                write!(f, "通道 {} 不属于{}的成员通道区间", channel, zone)
            }
            Self::UnassignedMemberChannel(channel) => {
                write!(f, "通道 {} 未归属任何已启用的成员区域", channel)
            }
            Self::NoActiveNoteOnChannel { channel } => {
                write!(f, "通道 {} 当前没有已绑定的音符", channel)
            }
            Self::InvalidTimestampOrder { previous, current } => {
                write!(
                    f,
                    "表情曲线时间戳 {} 早于上一采样点时间戳 {}",
                    current, previous
                )
            }
            Self::InvalidCurveCapacity => {
                write!(f, "表情曲线最大采样点容量必须大于 0")
            }
        }
    }
}

impl Error for MpeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMessage {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeConfigurationMessage {
    pub target_zone: MpeZoneId,
    pub member_count: u8,
}

impl MpeConfigurationMessage {
    pub fn from_master_channel(channel: u8, member_count: u8) -> Result<Self, MpeSpecError> {
        let target_zone = match channel {
            LOWER_MASTER_CHANNEL => MpeZoneId::Lower,
            UPPER_MASTER_CHANNEL => MpeZoneId::Upper,
            _ => return Err(MpeSpecError::InvalidMcmChannel(channel)),
        };
        if member_count > MAX_MEMBER_COUNT {
            return Err(MpeSpecError::InvalidMemberCount {
                zone: target_zone,
                count: member_count,
            });
        }
        Ok(Self {
            target_zone,
            member_count,
        })
    }

    pub fn to_cc_sequence(self) -> [MidiCcMessage; 4] {
        let ch = self.target_zone.master_channel();
        [
            MidiCcMessage {
                channel: ch,
                controller: CC_RPN_MSB,
                value: RPN_MCM_MSB,
            },
            MidiCcMessage {
                channel: ch,
                controller: CC_RPN_LSB,
                value: RPN_MCM_LSB,
            },
            MidiCcMessage {
                channel: ch,
                controller: CC_DATA_ENTRY_MSB,
                value: self.member_count,
            },
            MidiCcMessage {
                channel: ch,
                controller: CC_DATA_ENTRY_LSB,
                value: 0,
            },
        ]
    }
}

#[derive(Debug, Clone, Default)]
pub struct McmRpnParser {
    rpn_msb: BTreeMap<u8, u8>,
    rpn_lsb: BTreeMap<u8, u8>,
}

impl McmRpnParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_cc(
        &mut self,
        msg: MidiCcMessage,
    ) -> Result<Option<MpeConfigurationMessage>, MpeSpecError> {
        if msg.channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(msg.channel));
        }
        if msg.controller > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "控制器编号",
                value: msg.controller,
            });
        }
        if msg.value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "控制器",
                value: msg.value,
            });
        }
        match msg.controller {
            CC_RPN_MSB => {
                self.rpn_msb.insert(msg.channel, msg.value);
                Ok(None)
            }
            CC_RPN_LSB => {
                self.rpn_lsb.insert(msg.channel, msg.value);
                Ok(None)
            }
            CC_DATA_ENTRY_MSB => {
                let msb = self.rpn_msb.get(&msg.channel).copied();
                let lsb = self.rpn_lsb.get(&msg.channel).copied();
                if msb == Some(RPN_MCM_MSB) && lsb == Some(RPN_MCM_LSB) {
                    let mcm = MpeConfigurationMessage::from_master_channel(msg.channel, msg.value)?;
                    Ok(Some(mcm))
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneSpec {
    pub zone: MpeZoneId,
    pub master_channel: u8,
    pub member_count: u8,
    pub member_bend_range: u8,
    pub master_bend_range: u8,
}

impl MpeZoneSpec {
    pub fn new(
        zone: MpeZoneId,
        member_count: u8,
        member_bend_range: u8,
        master_bend_range: u8,
    ) -> Result<Self, MpeSpecError> {
        if member_count > MAX_MEMBER_COUNT {
            return Err(MpeSpecError::InvalidMemberCount {
                zone,
                count: member_count,
            });
        }
        validate_bend_range(member_bend_range)?;
        validate_bend_range(master_bend_range)?;
        Ok(Self {
            zone,
            master_channel: zone.master_channel(),
            member_count,
            member_bend_range,
            master_bend_range,
        })
    }

    pub fn disabled(zone: MpeZoneId) -> Self {
        Self {
            zone,
            master_channel: zone.master_channel(),
            member_count: 0,
            member_bend_range: DEFAULT_MEMBER_BEND_RANGE,
            master_bend_range: DEFAULT_MASTER_BEND_RANGE,
        }
    }

    pub fn is_enabled(self) -> bool {
        self.member_count > 0
    }

    pub fn member_range(self) -> Option<(u8, u8)> {
        if self.member_count == 0 {
            return None;
        }
        match self.zone {
            MpeZoneId::Lower => Some((1, self.member_count)),
            MpeZoneId::Upper => Some((UPPER_MASTER_CHANNEL - self.member_count, 14)),
        }
    }

    pub fn member_channels(self) -> Vec<u8> {
        match self.member_range() {
            Some((start, end)) => (start..=end).collect(),
            None => Vec::new(),
        }
    }

    pub fn contains_member(self, channel: u8) -> bool {
        match self.member_range() {
            Some((start, end)) => channel >= start && channel <= end,
            None => false,
        }
    }

    pub fn is_master(self, channel: u8) -> bool {
        self.is_enabled() && channel == self.master_channel
    }

    pub fn to_mcm(self) -> MpeConfigurationMessage {
        MpeConfigurationMessage {
            target_zone: self.zone,
            member_count: self.member_count,
        }
    }

    pub fn to_bend_range_rpn_messages(self) -> Vec<MidiCcMessage> {
        let mut out = Vec::new();
        if !self.is_enabled() {
            return out;
        }
        out.extend_from_slice(&bend_range_rpn_for_channel(
            self.master_channel,
            self.master_bend_range,
        ));
        for ch in self.member_channels() {
            out.extend_from_slice(&bend_range_rpn_for_channel(ch, self.member_bend_range));
        }
        out
    }
}

fn validate_bend_range(semitones: u8) -> Result<(), MpeSpecError> {
    if semitones == 0 || semitones > MAX_BEND_RANGE_SEMITONES {
        return Err(MpeSpecError::InvalidBendRange { semitones });
    }
    Ok(())
}

fn bend_range_rpn_for_channel(channel: u8, semitones: u8) -> [MidiCcMessage; 4] {
    [
        MidiCcMessage {
            channel,
            controller: CC_RPN_MSB,
            value: RPN_PITCH_BEND_SENSITIVITY_MSB,
        },
        MidiCcMessage {
            channel,
            controller: CC_RPN_LSB,
            value: RPN_PITCH_BEND_SENSITIVITY_LSB,
        },
        MidiCcMessage {
            channel,
            controller: CC_DATA_ENTRY_MSB,
            value: semitones,
        },
        MidiCcMessage {
            channel,
            controller: CC_DATA_ENTRY_LSB,
            value: 0,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmApplyOutcome {
    pub applied_zone: MpeZoneId,
    pub new_member_count: u8,
    pub opposite_zone_adjusted: Option<(MpeZoneId, u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower: MpeZoneSpec,
    pub upper: MpeZoneSpec,
}

impl MpeZoneLayout {
    pub fn new(lower: MpeZoneSpec, upper: MpeZoneSpec) -> Result<Self, MpeSpecError> {
        if lower.zone != MpeZoneId::Lower {
            return Err(MpeSpecError::InvalidChannel(lower.master_channel));
        }
        if upper.zone != MpeZoneId::Upper {
            return Err(MpeSpecError::InvalidChannel(upper.master_channel));
        }
        if let (Some((_, lower_end)), Some((upper_start, _))) =
            (lower.member_range(), upper.member_range())
        {
            if lower_end >= upper_start {
                return Err(MpeSpecError::ZoneOverlap {
                    lower_end,
                    upper_start,
                });
            }
            if lower_end >= UPPER_MASTER_CHANNEL {
                return Err(MpeSpecError::ZoneOverlap {
                    lower_end,
                    upper_start: UPPER_MASTER_CHANNEL,
                });
            }
            if upper_start <= LOWER_MASTER_CHANNEL {
                return Err(MpeSpecError::ZoneOverlap {
                    lower_end: LOWER_MASTER_CHANNEL,
                    upper_start,
                });
            }
        }
        Ok(Self { lower, upper })
    }

    pub fn default_lower_full() -> Self {
        Self {
            lower: MpeZoneSpec {
                zone: MpeZoneId::Lower,
                master_channel: LOWER_MASTER_CHANNEL,
                member_count: MAX_MEMBER_COUNT,
                member_bend_range: DEFAULT_MEMBER_BEND_RANGE,
                master_bend_range: DEFAULT_MASTER_BEND_RANGE,
            },
            upper: MpeZoneSpec::disabled(MpeZoneId::Upper),
        }
    }

    pub fn default_split(lower_members: u8, upper_members: u8) -> Result<Self, MpeSpecError> {
        let lower = MpeZoneSpec::new(
            MpeZoneId::Lower,
            lower_members,
            DEFAULT_MEMBER_BEND_RANGE,
            DEFAULT_MASTER_BEND_RANGE,
        )?;
        let upper = MpeZoneSpec::new(
            MpeZoneId::Upper,
            upper_members,
            DEFAULT_MEMBER_BEND_RANGE,
            DEFAULT_MASTER_BEND_RANGE,
        )?;
        Self::new(lower, upper)
    }

    pub fn zone(&self, id: MpeZoneId) -> MpeZoneSpec {
        match id {
            MpeZoneId::Lower => self.lower,
            MpeZoneId::Upper => self.upper,
        }
    }

    pub fn apply_mcm(&mut self, mcm: MpeConfigurationMessage) -> McmApplyOutcome {
        let mut opposite_zone_adjusted = None;
        let opposite_id = mcm.target_zone.opposite();
        match mcm.target_zone {
            MpeZoneId::Lower => {
                self.lower.member_count = mcm.member_count;
                if mcm.member_count == MAX_MEMBER_COUNT {
                    if self.upper.member_count > 0 {
                        let prev = self.upper.member_count;
                        self.upper.member_count = 0;
                        opposite_zone_adjusted = Some((opposite_id, prev, 0));
                    }
                } else if mcm.member_count > 0
                    && self.upper.member_count > 0
                    && mcm.member_count + self.upper.member_count > DUAL_ZONE_MAX_MEMBERS
                {
                    let prev = self.upper.member_count;
                    let next = DUAL_ZONE_MAX_MEMBERS.saturating_sub(mcm.member_count);
                    self.upper.member_count = next;
                    opposite_zone_adjusted = Some((opposite_id, prev, next));
                }
            }
            MpeZoneId::Upper => {
                self.upper.member_count = mcm.member_count;
                if mcm.member_count == MAX_MEMBER_COUNT {
                    if self.lower.member_count > 0 {
                        let prev = self.lower.member_count;
                        self.lower.member_count = 0;
                        opposite_zone_adjusted = Some((opposite_id, prev, 0));
                    }
                } else if mcm.member_count > 0
                    && self.lower.member_count > 0
                    && mcm.member_count + self.lower.member_count > DUAL_ZONE_MAX_MEMBERS
                {
                    let prev = self.lower.member_count;
                    let next = DUAL_ZONE_MAX_MEMBERS.saturating_sub(mcm.member_count);
                    self.lower.member_count = next;
                    opposite_zone_adjusted = Some((opposite_id, prev, next));
                }
            }
        }
        McmApplyOutcome {
            applied_zone: mcm.target_zone,
            new_member_count: mcm.member_count,
            opposite_zone_adjusted,
        }
    }

    pub fn zone_for_member(&self, channel: u8) -> Option<MpeZoneId> {
        if self.lower.contains_member(channel) {
            Some(MpeZoneId::Lower)
        } else if self.upper.contains_member(channel) {
            Some(MpeZoneId::Upper)
        } else {
            None
        }
    }

    pub fn zone_for_master(&self, channel: u8) -> Option<MpeZoneId> {
        if self.lower.is_master(channel) {
            Some(MpeZoneId::Lower)
        } else if self.upper.is_master(channel) {
            Some(MpeZoneId::Upper)
        } else {
            None
        }
    }

    pub fn unassigned_channels(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for ch in 0..MIDI_CHANNEL_COUNT {
            if self.zone_for_member(ch).is_none() && self.zone_for_master(ch).is_none() {
                set.insert(ch);
            }
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpePitchBend {
    raw: u16,
}

impl MpePitchBend {
    pub fn new(raw: u16) -> Result<Self, MpeSpecError> {
        if raw > PITCH_BEND_MAX {
            return Err(MpeSpecError::InvalidPitchBendValue(raw));
        }
        Ok(Self { raw })
    }

    pub fn center() -> Self {
        Self {
            raw: PITCH_BEND_CENTER,
        }
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn from_normalized(norm: f64) -> Self {
        let clamped = norm.clamp(-1.0, 1.0);
        let raw = if clamped >= 0.0 {
            let delta = (clamped * f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)).round();
            PITCH_BEND_CENTER.saturating_add(delta as u16)
        } else {
            let delta = ((-clamped) * f64::from(PITCH_BEND_CENTER)).round();
            PITCH_BEND_CENTER.saturating_sub(delta as u16)
        };
        Self {
            raw: raw.min(PITCH_BEND_MAX),
        }
    }

    pub fn from_semitones(semitones: f64, range_semitones: u8) -> Result<Self, MpeSpecError> {
        validate_bend_range(range_semitones)?;
        let norm = semitones / f64::from(range_semitones);
        Ok(Self::from_normalized(norm))
    }

    pub fn normalized(self) -> f64 {
        if self.raw >= PITCH_BEND_CENTER {
            f64::from(self.raw - PITCH_BEND_CENTER) / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        } else {
            -f64::from(PITCH_BEND_CENTER - self.raw) / f64::from(PITCH_BEND_CENTER)
        }
    }

    pub fn semitones(self, range_semitones: u8) -> f64 {
        self.normalized() * f64::from(range_semitones)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeExpressionSample {
    pub tick: u64,
    pub pitch_bend: MpePitchBend,
    pub timbre_cc74: u8,
    pub channel_pressure: u8,
}

impl MpeExpressionSample {
    pub fn timbre_normalized(self) -> f64 {
        f64::from(self.timbre_cc74) / f64::from(MIDI_DATA_MAX)
    }

    pub fn timbre_bipolar(self) -> f64 {
        if self.timbre_cc74 >= DEFAULT_TIMBRE_CC74 {
            f64::from(self.timbre_cc74 - DEFAULT_TIMBRE_CC74)
                / f64::from(MIDI_DATA_MAX - DEFAULT_TIMBRE_CC74)
        } else {
            -f64::from(DEFAULT_TIMBRE_CC74 - self.timbre_cc74) / f64::from(DEFAULT_TIMBRE_CC74)
        }
    }

    pub fn pressure_normalized(self) -> f64 {
        f64::from(self.channel_pressure) / f64::from(MIDI_DATA_MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeInterpolatedExpression {
    pub tick: u64,
    pub pitch_offset_semitones: f64,
    pub timbre_normalized: f64,
    pub pressure_normalized: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeExpressionCurve {
    samples: Vec<MpeExpressionSample>,
    max_samples: usize,
}

impl MpeExpressionCurve {
    pub fn new(initial: MpeExpressionSample, max_samples: usize) -> Result<Self, MpeSpecError> {
        if max_samples == 0 {
            return Err(MpeSpecError::InvalidCurveCapacity);
        }
        Ok(Self {
            samples: vec![initial],
            max_samples,
        })
    }

    pub fn push(&mut self, sample: MpeExpressionSample) -> Result<(), MpeSpecError> {
        if let Some(last) = self.samples.last_mut() {
            if sample.tick < last.tick {
                return Err(MpeSpecError::InvalidTimestampOrder {
                    previous: last.tick,
                    current: sample.tick,
                });
            }
            if sample.tick == last.tick {
                *last = sample;
                return Ok(());
            }
        }
        self.samples.push(sample);
        if self.samples.len() > self.max_samples {
            let overflow = self.samples.len() - self.max_samples;
            self.samples.drain(0..overflow);
        }
        Ok(())
    }

    pub fn latest(&self) -> Option<&MpeExpressionSample> {
        self.samples.last()
    }

    pub fn samples(&self) -> &[MpeExpressionSample] {
        &self.samples
    }

    pub fn sample_at(&self, tick: u64, member_bend_range: u8) -> Option<MpeInterpolatedExpression> {
        let first = self.samples.first()?;
        if tick <= first.tick {
            return Some(MpeInterpolatedExpression {
                tick,
                pitch_offset_semitones: first.pitch_bend.semitones(member_bend_range),
                timbre_normalized: first.timbre_normalized(),
                pressure_normalized: first.pressure_normalized(),
            });
        }
        let last = self.samples.last()?;
        if tick >= last.tick {
            return Some(MpeInterpolatedExpression {
                tick,
                pitch_offset_semitones: last.pitch_bend.semitones(member_bend_range),
                timbre_normalized: last.timbre_normalized(),
                pressure_normalized: last.pressure_normalized(),
            });
        }
        for pair in self.samples.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if tick >= a.tick && tick <= b.tick {
                let span = (b.tick - a.tick) as f64;
                let ratio = if span == 0.0 {
                    1.0
                } else {
                    (tick - a.tick) as f64 / span
                };
                let p0 = a.pitch_bend.semitones(member_bend_range);
                let p1 = b.pitch_bend.semitones(member_bend_range);
                let t0 = a.timbre_normalized();
                let t1 = b.timbre_normalized();
                let r0 = a.pressure_normalized();
                let r1 = b.pressure_normalized();
                return Some(MpeInterpolatedExpression {
                    tick,
                    pitch_offset_semitones: p0 + (p1 - p0) * ratio,
                    timbre_normalized: t0 + (t1 - t0) * ratio,
                    pressure_normalized: r0 + (r1 - r0) * ratio,
                });
            }
        }
        None
    }

    pub fn pitch_extrema_semitones(&self, member_bend_range: u8) -> Option<(f64, f64)> {
        let first = self.samples.first()?;
        let mut min_v = first.pitch_bend.semitones(member_bend_range);
        let mut max_v = min_v;
        for s in &self.samples[1..] {
            let v = s.pitch_bend.semitones(member_bend_range);
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
        }
        Some((min_v, max_v))
    }

    pub fn peak_pressure(&self) -> u8 {
        let mut peak = 0;
        for s in &self.samples {
            if s.channel_pressure > peak {
                peak = s.channel_pressure;
            }
        }
        peak
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeMasterExpression {
    pub pitch_bend: MpePitchBend,
    pub timbre_cc74: u8,
    pub channel_pressure: u8,
    pub sustain_down: bool,
    pub sostenuto_down: bool,
}

impl MpeMasterExpression {
    pub fn default_state() -> Self {
        Self {
            pitch_bend: MpePitchBend::center(),
            timbre_cc74: DEFAULT_TIMBRE_CC74,
            channel_pressure: 0,
            sustain_down: false,
            sostenuto_down: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeChannelState {
    Free,
    Active,
    SustainedByDamper,
    SustainedBySostenuto,
    SustainedByBoth,
    Releasing,
}

impl MpeChannelState {
    pub fn is_sustained(self) -> bool {
        matches!(
            self,
            Self::SustainedByDamper | Self::SustainedBySostenuto | Self::SustainedByBoth
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeStealPolicy {
    OldestActive,
    LowestVelocity,
    OldestSustainedFirst,
    RejectWhenFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeAllocationConfig {
    pub reuse_same_note: bool,
    pub prefer_lru_free: bool,
    pub steal_policy: MpeStealPolicy,
    pub default_timbre_cc74: u8,
    pub max_curve_samples: usize,
}

impl MpeAllocationConfig {
    pub fn default_config() -> Self {
        Self {
            reuse_same_note: true,
            prefer_lru_free: true,
            steal_policy: MpeStealPolicy::OldestSustainedFirst,
            default_timbre_cc74: DEFAULT_TIMBRE_CC74,
            max_curve_samples: DEFAULT_MAX_CURVE_SAMPLES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeVoiceSlot {
    pub channel: u8,
    pub zone: MpeZoneId,
    pub state: MpeChannelState,
    pub note: Option<u8>,
    pub velocity: u8,
    pub note_on_tick: u64,
    pub release_tick: Option<u64>,
    pub last_used_seq: u64,
    pub sostenuto_latched: bool,
    pub curve: Option<MpeExpressionCurve>,
}

impl MpeVoiceSlot {
    fn free_slot(channel: u8, zone: MpeZoneId) -> Self {
        Self {
            channel,
            zone,
            state: MpeChannelState::Free,
            note: None,
            velocity: 0,
            note_on_tick: 0,
            release_tick: None,
            last_used_seq: 0,
            sostenuto_latched: false,
            curve: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeAllocationDecision {
    pub channel: u8,
    pub reused_same_note: bool,
    pub stolen_note: Option<u8>,
    pub reclaimed_from_state: MpeChannelState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeNoteOffOutcome {
    pub channel: u8,
    pub note: u8,
    pub new_state: MpeChannelState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpePedalEventOutcome {
    pub released_channels: Vec<u8>,
    pub transitioned_channels: Vec<(u8, MpeChannelState)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneSnapshot {
    pub zone: MpeZoneId,
    pub free_channels: BTreeSet<u8>,
    pub active_channels: BTreeSet<u8>,
    pub sustained_channels: BTreeSet<u8>,
    pub releasing_channels: BTreeSet<u8>,
}

#[derive(Debug, Clone)]
pub struct MpeRouter {
    layout: MpeZoneLayout,
    config: MpeAllocationConfig,
    slots: BTreeMap<u8, MpeVoiceSlot>,
    masters: BTreeMap<MpeZoneId, MpeMasterExpression>,
    rr_cursors: BTreeMap<MpeZoneId, usize>,
    usage_seq: u64,
}

impl MpeRouter {
    pub fn new(layout: MpeZoneLayout, config: MpeAllocationConfig) -> Result<Self, MpeSpecError> {
        if config.default_timbre_cc74 > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "默认音色滑音",
                value: config.default_timbre_cc74,
            });
        }
        if config.max_curve_samples == 0 {
            return Err(MpeSpecError::InvalidCurveCapacity);
        }
        let mut slots = BTreeMap::new();
        for ch in layout.lower.member_channels() {
            slots.insert(ch, MpeVoiceSlot::free_slot(ch, MpeZoneId::Lower));
        }
        for ch in layout.upper.member_channels() {
            slots.insert(ch, MpeVoiceSlot::free_slot(ch, MpeZoneId::Upper));
        }
        let mut masters = BTreeMap::new();
        masters.insert(MpeZoneId::Lower, MpeMasterExpression::default_state());
        masters.insert(MpeZoneId::Upper, MpeMasterExpression::default_state());
        let mut rr_cursors = BTreeMap::new();
        rr_cursors.insert(MpeZoneId::Lower, 0);
        rr_cursors.insert(MpeZoneId::Upper, 0);
        Ok(Self {
            layout,
            config,
            slots,
            masters,
            rr_cursors,
            usage_seq: 0,
        })
    }

    pub fn layout(&self) -> MpeZoneLayout {
        self.layout
    }

    pub fn master_expression(&self, zone: MpeZoneId) -> Result<MpeMasterExpression, MpeSpecError> {
        if !self.layout.zone(zone).is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        match self.masters.get(&zone) {
            Some(expr) => Ok(*expr),
            None => Ok(MpeMasterExpression::default_state()),
        }
    }

    pub fn slot(&self, channel: u8) -> Result<&MpeVoiceSlot, MpeSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        match self.slots.get(&channel) {
            Some(slot) => Ok(slot),
            None => Err(MpeSpecError::UnassignedMemberChannel(channel)),
        }
    }

    pub fn apply_mcm(&mut self, mcm: MpeConfigurationMessage) -> McmApplyOutcome {
        let outcome = self.layout.apply_mcm(mcm);
        let mut desired: BTreeMap<u8, MpeZoneId> = BTreeMap::new();
        for ch in self.layout.lower.member_channels() {
            desired.insert(ch, MpeZoneId::Lower);
        }
        for ch in self.layout.upper.member_channels() {
            desired.insert(ch, MpeZoneId::Upper);
        }
        let existing_keys: Vec<u8> = self.slots.keys().copied().collect();
        for ch in existing_keys {
            let keep = match (self.slots.get(&ch), desired.get(&ch)) {
                (Some(slot), Some(zone)) => slot.zone == *zone,
                _ => false,
            };
            if !keep {
                self.slots.remove(&ch);
            }
        }
        for (ch, zone) in desired {
            self.slots
                .entry(ch)
                .or_insert_with(|| MpeVoiceSlot::free_slot(ch, zone));
        }
        if !self.layout.lower.is_enabled() {
            self.masters
                .insert(MpeZoneId::Lower, MpeMasterExpression::default_state());
            self.rr_cursors.insert(MpeZoneId::Lower, 0);
        }
        if !self.layout.upper.is_enabled() {
            self.masters
                .insert(MpeZoneId::Upper, MpeMasterExpression::default_state());
            self.rr_cursors.insert(MpeZoneId::Upper, 0);
        }
        outcome
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneId,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<MpeAllocationDecision, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if note > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "音符编号",
                value: note,
            });
        }
        if velocity == 0 {
            return Err(MpeSpecError::InvalidZeroVelocity);
        }
        if velocity > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "音符力度",
                value: velocity,
            });
        }

        let members = spec.member_channels();
        let (chosen_ch, reused_same_note, stolen_note, reclaimed_from_state) =
            self.select_channel_for_note(zone, &members, note)?;

        self.usage_seq = self.usage_seq.saturating_add(1);
        let initial = MpeExpressionSample {
            tick,
            pitch_bend: MpePitchBend::center(),
            timbre_cc74: self.config.default_timbre_cc74,
            channel_pressure: 0,
        };
        let curve = MpeExpressionCurve::new(initial, self.config.max_curve_samples)?;
        if let Some(slot) = self.slots.get_mut(&chosen_ch) {
            slot.state = MpeChannelState::Active;
            slot.note = Some(note);
            slot.velocity = velocity;
            slot.note_on_tick = tick;
            slot.release_tick = None;
            slot.last_used_seq = self.usage_seq;
            slot.sostenuto_latched = false;
            slot.curve = Some(curve);
        }

        Ok(MpeAllocationDecision {
            channel: chosen_ch,
            reused_same_note,
            stolen_note,
            reclaimed_from_state,
        })
    }

    fn select_channel_for_note(
        &mut self,
        zone: MpeZoneId,
        members: &[u8],
        note: u8,
    ) -> Result<(u8, bool, Option<u8>, MpeChannelState), MpeSpecError> {
        if self.config.reuse_same_note {
            for &ch in members {
                if let Some(slot) = self.slots.get(&ch)
                    && slot.state != MpeChannelState::Free
                    && slot.note == Some(note)
                {
                    return Ok((ch, true, None, slot.state));
                }
            }
        }

        let mut free_candidates: Vec<(u64, usize, u8)> = Vec::new();
        for (idx, &ch) in members.iter().enumerate() {
            if let Some(slot) = self.slots.get(&ch)
                && slot.state == MpeChannelState::Free
            {
                free_candidates.push((slot.last_used_seq, idx, ch));
            }
        }
        if !free_candidates.is_empty() {
            if self.config.prefer_lru_free {
                free_candidates.sort_by_key(|&(seq, idx, _)| (seq, idx));
                let chosen = free_candidates[0].2;
                return Ok((chosen, false, None, MpeChannelState::Free));
            }
            let cursor = match self.rr_cursors.get(&zone) {
                Some(&c) => c,
                None => 0,
            };
            let len = members.len();
            for offset in 0..len {
                let idx = (cursor + offset) % len;
                let ch = members[idx];
                if let Some(slot) = self.slots.get(&ch)
                    && slot.state == MpeChannelState::Free
                {
                    self.rr_cursors.insert(zone, (idx + 1) % len);
                    return Ok((ch, false, None, MpeChannelState::Free));
                }
            }
        }

        let mut releasing_candidates: Vec<(u64, u64, u8)> = Vec::new();
        for &ch in members {
            if let Some(slot) = self.slots.get(&ch)
                && slot.state == MpeChannelState::Releasing
            {
                let rel_tick = match slot.release_tick {
                    Some(t) => t,
                    None => slot.note_on_tick,
                };
                releasing_candidates.push((rel_tick, slot.last_used_seq, ch));
            }
        }
        if !releasing_candidates.is_empty() {
            releasing_candidates.sort();
            let chosen = releasing_candidates[0].2;
            let stolen = self.slots.get(&chosen).and_then(|s| s.note);
            return Ok((chosen, false, stolen, MpeChannelState::Releasing));
        }

        match self.config.steal_policy {
            MpeStealPolicy::RejectWhenFull => Err(MpeSpecError::NoAvailableChannel { zone }),
            MpeStealPolicy::OldestActive => {
                let mut candidates: Vec<(u64, u64, u8)> = Vec::new();
                for &ch in members {
                    if let Some(slot) = self.slots.get(&ch) {
                        candidates.push((slot.note_on_tick, slot.last_used_seq, ch));
                    }
                }
                candidates.sort();
                let chosen = match candidates.first() {
                    Some(item) => item.2,
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                let (stolen, prev_state) = match self.slots.get(&chosen) {
                    Some(s) => (s.note, s.state),
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                Ok((chosen, false, stolen, prev_state))
            }
            MpeStealPolicy::LowestVelocity => {
                let mut candidates: Vec<(u8, u64, u64, u8)> = Vec::new();
                for &ch in members {
                    if let Some(slot) = self.slots.get(&ch) {
                        candidates.push((slot.velocity, slot.note_on_tick, slot.last_used_seq, ch));
                    }
                }
                candidates.sort();
                let chosen = match candidates.first() {
                    Some(item) => item.3,
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                let (stolen, prev_state) = match self.slots.get(&chosen) {
                    Some(s) => (s.note, s.state),
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                Ok((chosen, false, stolen, prev_state))
            }
            MpeStealPolicy::OldestSustainedFirst => {
                let mut candidates: Vec<(u8, u64, u64, u8)> = Vec::new();
                for &ch in members {
                    if let Some(slot) = self.slots.get(&ch) {
                        let tier = if slot.state.is_sustained() { 0 } else { 1 };
                        candidates.push((tier, slot.note_on_tick, slot.last_used_seq, ch));
                    }
                }
                candidates.sort();
                let chosen = match candidates.first() {
                    Some(item) => item.3,
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                let (stolen, prev_state) = match self.slots.get(&chosen) {
                    Some(s) => (s.note, s.state),
                    None => return Err(MpeSpecError::NoAvailableChannel { zone }),
                };
                Ok((chosen, false, stolen, prev_state))
            }
        }
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        tick: u64,
    ) -> Result<MpeNoteOffOutcome, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        if !spec.contains_member(channel) {
            return Err(MpeSpecError::ChannelNotInZone { zone, channel });
        }
        let sustain_down = match self.masters.get(&zone) {
            Some(m) => m.sustain_down,
            None => false,
        };
        let slot = match self.slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(MpeSpecError::ChannelNotInZone { zone, channel }),
        };
        let note = match slot.note {
            Some(n) if slot.state == MpeChannelState::Active => n,
            _ => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let new_state = match (sustain_down, slot.sostenuto_latched) {
            (true, true) => MpeChannelState::SustainedByBoth,
            (true, false) => MpeChannelState::SustainedByDamper,
            (false, true) => MpeChannelState::SustainedBySostenuto,
            (false, false) => {
                slot.release_tick = Some(tick);
                MpeChannelState::Releasing
            }
        };
        slot.state = new_state;
        Ok(MpeNoteOffOutcome {
            channel,
            note,
            new_state,
        })
    }

    pub fn set_member_pitch_bend(
        &mut self,
        channel: u8,
        raw_14bit: u16,
        tick: u64,
    ) -> Result<f64, MpeSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        let bend = MpePitchBend::new(raw_14bit)?;
        let zone = match self.layout.zone_for_member(channel) {
            Some(z) => z,
            None => return Err(MpeSpecError::UnassignedMemberChannel(channel)),
        };
        let spec = self.layout.zone(zone);
        let master = self.master_expression(zone)?;
        let slot = match self.slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(MpeSpecError::UnassignedMemberChannel(channel)),
        };
        let note = match slot.note {
            Some(n) if slot.state != MpeChannelState::Free => n,
            _ => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let curve = match slot.curve.as_mut() {
            Some(c) => c,
            None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let prev = match curve.latest() {
            Some(s) => *s,
            None => MpeExpressionSample {
                tick,
                pitch_bend: MpePitchBend::center(),
                timbre_cc74: self.config.default_timbre_cc74,
                channel_pressure: 0,
            },
        };
        curve.push(MpeExpressionSample {
            tick,
            pitch_bend: bend,
            timbre_cc74: prev.timbre_cc74,
            channel_pressure: prev.channel_pressure,
        })?;
        Ok(f64::from(note)
            + master.pitch_bend.semitones(spec.master_bend_range)
            + bend.semitones(spec.member_bend_range))
    }

    pub fn set_member_timbre_cc74(
        &mut self,
        channel: u8,
        value: u8,
        tick: u64,
    ) -> Result<f64, MpeSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        if value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "音色滑音",
                value,
            });
        }
        if self.layout.zone_for_member(channel).is_none() {
            return Err(MpeSpecError::UnassignedMemberChannel(channel));
        }
        let slot = match self.slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(MpeSpecError::UnassignedMemberChannel(channel)),
        };
        if slot.state == MpeChannelState::Free || slot.note.is_none() {
            return Err(MpeSpecError::NoActiveNoteOnChannel { channel });
        }
        let curve = match slot.curve.as_mut() {
            Some(c) => c,
            None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let prev = match curve.latest() {
            Some(s) => *s,
            None => MpeExpressionSample {
                tick,
                pitch_bend: MpePitchBend::center(),
                timbre_cc74: self.config.default_timbre_cc74,
                channel_pressure: 0,
            },
        };
        let next = MpeExpressionSample {
            tick,
            pitch_bend: prev.pitch_bend,
            timbre_cc74: value,
            channel_pressure: prev.channel_pressure,
        };
        curve.push(next)?;
        Ok(next.timbre_normalized())
    }

    pub fn set_member_channel_pressure(
        &mut self,
        channel: u8,
        value: u8,
        tick: u64,
    ) -> Result<f64, MpeSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        if value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "通道压力",
                value,
            });
        }
        if self.layout.zone_for_member(channel).is_none() {
            return Err(MpeSpecError::UnassignedMemberChannel(channel));
        }
        let slot = match self.slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(MpeSpecError::UnassignedMemberChannel(channel)),
        };
        if slot.state == MpeChannelState::Free || slot.note.is_none() {
            return Err(MpeSpecError::NoActiveNoteOnChannel { channel });
        }
        let curve = match slot.curve.as_mut() {
            Some(c) => c,
            None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let prev = match curve.latest() {
            Some(s) => *s,
            None => MpeExpressionSample {
                tick,
                pitch_bend: MpePitchBend::center(),
                timbre_cc74: self.config.default_timbre_cc74,
                channel_pressure: 0,
            },
        };
        let next = MpeExpressionSample {
            tick,
            pitch_bend: prev.pitch_bend,
            timbre_cc74: prev.timbre_cc74,
            channel_pressure: value,
        };
        curve.push(next)?;
        Ok(next.pressure_normalized())
    }

    pub fn set_master_pitch_bend(
        &mut self,
        zone: MpeZoneId,
        raw_14bit: u16,
    ) -> Result<f64, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        let bend = MpePitchBend::new(raw_14bit)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.pitch_bend = bend;
        }
        Ok(bend.semitones(spec.master_bend_range))
    }

    pub fn set_master_timbre_cc74(
        &mut self,
        zone: MpeZoneId,
        value: u8,
    ) -> Result<f64, MpeSpecError> {
        if !self.layout.zone(zone).is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "主通道音色滑音",
                value,
            });
        }
        if let Some(master) = self.masters.get_mut(&zone) {
            master.timbre_cc74 = value;
        }
        Ok(f64::from(value) / f64::from(MIDI_DATA_MAX))
    }

    pub fn set_master_channel_pressure(
        &mut self,
        zone: MpeZoneId,
        value: u8,
    ) -> Result<f64, MpeSpecError> {
        if !self.layout.zone(zone).is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "主通道压力",
                value,
            });
        }
        if let Some(master) = self.masters.get_mut(&zone) {
            master.channel_pressure = value;
        }
        Ok(f64::from(value) / f64::from(MIDI_DATA_MAX))
    }

    pub fn set_sustain_pedal(
        &mut self,
        zone: MpeZoneId,
        cc_value: u8,
        tick: u64,
    ) -> Result<MpePedalEventOutcome, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if cc_value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "延音踏板",
                value: cc_value,
            });
        }
        let down = cc_value >= PEDAL_ON_THRESHOLD;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.sustain_down = down;
        }
        let mut released_channels = Vec::new();
        let mut transitioned_channels = Vec::new();
        if !down {
            for ch in spec.member_channels() {
                if let Some(slot) = self.slots.get_mut(&ch) {
                    match slot.state {
                        MpeChannelState::SustainedByDamper => {
                            slot.state = MpeChannelState::Releasing;
                            slot.release_tick = Some(tick);
                            released_channels.push(ch);
                        }
                        MpeChannelState::SustainedByBoth => {
                            slot.state = MpeChannelState::SustainedBySostenuto;
                            transitioned_channels.push((ch, MpeChannelState::SustainedBySostenuto));
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(MpePedalEventOutcome {
            released_channels,
            transitioned_channels,
        })
    }

    pub fn set_sostenuto_pedal(
        &mut self,
        zone: MpeZoneId,
        cc_value: u8,
        tick: u64,
    ) -> Result<MpePedalEventOutcome, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if cc_value > MIDI_DATA_MAX {
            return Err(MpeSpecError::InvalidMidiDataValue {
                field_name: "选择延音踏板",
                value: cc_value,
            });
        }
        let down = cc_value >= PEDAL_ON_THRESHOLD;
        let was_down = match self.masters.get(&zone) {
            Some(m) => m.sostenuto_down,
            None => false,
        };
        if let Some(master) = self.masters.get_mut(&zone) {
            master.sostenuto_down = down;
        }
        let mut released_channels = Vec::new();
        let mut transitioned_channels = Vec::new();
        if down && !was_down {
            for ch in spec.member_channels() {
                if let Some(slot) = self.slots.get_mut(&ch)
                    && slot.state == MpeChannelState::Active
                {
                    slot.sostenuto_latched = true;
                }
            }
        } else if !down && was_down {
            for ch in spec.member_channels() {
                if let Some(slot) = self.slots.get_mut(&ch) {
                    slot.sostenuto_latched = false;
                    match slot.state {
                        MpeChannelState::SustainedBySostenuto => {
                            slot.state = MpeChannelState::Releasing;
                            slot.release_tick = Some(tick);
                            released_channels.push(ch);
                        }
                        MpeChannelState::SustainedByBoth => {
                            slot.state = MpeChannelState::SustainedByDamper;
                            transitioned_channels.push((ch, MpeChannelState::SustainedByDamper));
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(MpePedalEventOutcome {
            released_channels,
            transitioned_channels,
        })
    }

    pub fn dispatch_master_cc(
        &mut self,
        msg: MidiCcMessage,
        tick: u64,
    ) -> Result<Option<MpePedalEventOutcome>, MpeSpecError> {
        if msg.channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(msg.channel));
        }
        let zone = match self.layout.zone_for_master(msg.channel) {
            Some(z) => z,
            None => return Err(MpeSpecError::InvalidMcmChannel(msg.channel)),
        };
        match msg.controller {
            CC_SUSTAIN => self.set_sustain_pedal(zone, msg.value, tick).map(Some),
            CC_SOSTENUTO => self.set_sostenuto_pedal(zone, msg.value, tick).map(Some),
            CC_TIMBRE => {
                self.set_master_timbre_cc74(zone, msg.value)?;
                Ok(None)
            }
            CC_ALL_NOTES_OFF => {
                let released_channels = self.all_notes_off(zone, tick)?;
                Ok(Some(MpePedalEventOutcome {
                    released_channels,
                    transitioned_channels: Vec::new(),
                }))
            }
            CC_ALL_SOUND_OFF => {
                let released_channels = self.all_sound_off(zone)?;
                Ok(Some(MpePedalEventOutcome {
                    released_channels,
                    transitioned_channels: Vec::new(),
                }))
            }
            _ => Ok(None),
        }
    }

    pub fn reclaim_channel(&mut self, channel: u8) -> Result<(), MpeSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(MpeSpecError::InvalidChannel(channel));
        }
        let slot = match self.slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(MpeSpecError::UnassignedMemberChannel(channel)),
        };
        slot.state = MpeChannelState::Free;
        slot.note = None;
        slot.velocity = 0;
        slot.note_on_tick = 0;
        slot.release_tick = None;
        slot.sostenuto_latched = false;
        slot.curve = None;
        Ok(())
    }

    pub fn reclaim_all_releasing(&mut self, zone: MpeZoneId) -> Result<Vec<u8>, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        let mut reclaimed = Vec::new();
        for ch in spec.member_channels() {
            let is_releasing = match self.slots.get(&ch) {
                Some(s) => s.state == MpeChannelState::Releasing,
                None => false,
            };
            if is_releasing {
                self.reclaim_channel(ch)?;
                reclaimed.push(ch);
            }
        }
        Ok(reclaimed)
    }

    pub fn all_notes_off(&mut self, zone: MpeZoneId, tick: u64) -> Result<Vec<u8>, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        let mut released = Vec::new();
        for ch in spec.member_channels() {
            if let Some(slot) = self.slots.get_mut(&ch) {
                slot.sostenuto_latched = false;
                if slot.state != MpeChannelState::Free && slot.state != MpeChannelState::Releasing {
                    slot.state = MpeChannelState::Releasing;
                    slot.release_tick = Some(tick);
                    released.push(ch);
                }
            }
        }
        Ok(released)
    }

    pub fn all_sound_off(&mut self, zone: MpeZoneId) -> Result<Vec<u8>, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        if let Some(master) = self.masters.get_mut(&zone) {
            *master = MpeMasterExpression::default_state();
        }
        let mut cleared = Vec::new();
        for ch in spec.member_channels() {
            let active = match self.slots.get(&ch) {
                Some(s) => s.state != MpeChannelState::Free,
                None => false,
            };
            if active {
                self.reclaim_channel(ch)?;
                cleared.push(ch);
            }
        }
        Ok(cleared)
    }

    pub fn effective_pitch_semitones(&self, channel: u8) -> Result<f64, MpeSpecError> {
        let slot = self.slot(channel)?;
        let note = match slot.note {
            Some(n) if slot.state != MpeChannelState::Free => n,
            _ => return Err(MpeSpecError::NoActiveNoteOnChannel { channel }),
        };
        let spec = self.layout.zone(slot.zone);
        let master = self.master_expression(slot.zone)?;
        let member_bend = match slot.curve.as_ref().and_then(|c| c.latest()) {
            Some(s) => s.pitch_bend,
            None => MpePitchBend::center(),
        };
        Ok(f64::from(note)
            + master.pitch_bend.semitones(spec.master_bend_range)
            + member_bend.semitones(spec.member_bend_range))
    }

    pub fn zone_snapshot(&self, zone: MpeZoneId) -> Result<MpeZoneSnapshot, MpeSpecError> {
        let spec = self.layout.zone(zone);
        if !spec.is_enabled() {
            return Err(MpeSpecError::ZoneDisabled(zone));
        }
        let mut free_channels = BTreeSet::new();
        let mut active_channels = BTreeSet::new();
        let mut sustained_channels = BTreeSet::new();
        let mut releasing_channels = BTreeSet::new();
        for ch in spec.member_channels() {
            if let Some(slot) = self.slots.get(&ch) {
                match slot.state {
                    MpeChannelState::Free => {
                        free_channels.insert(ch);
                    }
                    MpeChannelState::Active => {
                        active_channels.insert(ch);
                    }
                    MpeChannelState::SustainedByDamper
                    | MpeChannelState::SustainedBySostenuto
                    | MpeChannelState::SustainedByBoth => {
                        sustained_channels.insert(ch);
                    }
                    MpeChannelState::Releasing => {
                        releasing_channels.insert(ch);
                    }
                }
            }
        }
        Ok(MpeZoneSnapshot {
            zone,
            free_channels,
            active_channels,
            sustained_channels,
            releasing_channels,
        })
    }
}
