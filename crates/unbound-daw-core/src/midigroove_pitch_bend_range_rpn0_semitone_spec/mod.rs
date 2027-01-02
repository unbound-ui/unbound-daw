use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_DATA_BYTE: u8 = 127;
const MAX_CENTS_PART: u8 = 99;
const MAX_PITCH_BEND_RAW: u16 = 16383;
const PITCH_BEND_CENTER: u16 = 8192;
const DEFAULT_SEMITONES: u8 = 2;
const DEFAULT_CENTS: u8 = 0;
const MAX_TOTAL_CENTS: u32 = 12799;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const RPN_PITCH_BEND_MSB: u8 = 0;
const RPN_PITCH_BEND_LSB: u8 = 0;
const RPN_NULL_BYTE: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchBendRpn0Error {
    ChannelOutOfRange { channel: u8 },
    CcNumberOutOfRange { cc_number: u8 },
    CcValueOutOfRange { value: u8 },
    SemitonesOutOfRange { semitones: u8 },
    CentsOutOfRange { cents: u8 },
    PitchBendRawOutOfRange { raw: u16 },
    InvalidBaseFrequency { base_hz_bits: u64 },
}

impl fmt::Display for PitchBendRpn0Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道超出范围（期望 0..=15，实际 {channel}）")
            }
            Self::CcNumberOutOfRange { cc_number } => {
                write!(
                    f,
                    "MIDI 控制器编号超出范围（期望 0..=127，实际 {cc_number}）"
                )
            }
            Self::CcValueOutOfRange { value } => {
                write!(f, "MIDI 控制器数值超出范围（期望 0..=127，实际 {value}）")
            }
            Self::SemitonesOutOfRange { semitones } => {
                write!(
                    f,
                    "弯音半音范围超出允许值（期望 0..=127，实际 {semitones}）"
                )
            }
            Self::CentsOutOfRange { cents } => {
                write!(f, "弯音音分细调超出允许值（期望 0..=99，实际 {cents}）")
            }
            Self::PitchBendRawOutOfRange { raw } => {
                write!(f, "14 位弯音原始值超出范围（期望 0..=16383，实际 {raw}）")
            }
            Self::InvalidBaseFrequency { .. } => {
                write!(f, "基准频率必须为有限正数")
            }
        }
    }
}

impl std::error::Error for PitchBendRpn0Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchBendRange {
    semitones: u8,
    cents: u8,
}

impl Default for PitchBendRange {
    fn default() -> Self {
        Self {
            semitones: DEFAULT_SEMITONES,
            cents: DEFAULT_CENTS,
        }
    }
}

impl PitchBendRange {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, PitchBendRpn0Error> {
        if semitones > MAX_DATA_BYTE {
            return Err(PitchBendRpn0Error::SemitonesOutOfRange { semitones });
        }
        if cents > MAX_CENTS_PART {
            return Err(PitchBendRpn0Error::CentsOutOfRange { cents });
        }
        Ok(Self { semitones, cents })
    }

    pub fn from_total_cents(total_cents: u32) -> Result<Self, PitchBendRpn0Error> {
        if total_cents > MAX_TOTAL_CENTS {
            let overflow_semi = (total_cents / 100).min(u32::from(u8::MAX)) as u8;
            return Err(PitchBendRpn0Error::SemitonesOutOfRange {
                semitones: overflow_semi,
            });
        }
        let semitones = (total_cents / 100) as u8;
        let cents = (total_cents % 100) as u8;
        Ok(Self { semitones, cents })
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_cents(self) -> u32 {
        u32::from(self.semitones) * 100 + u32::from(self.cents)
    }

    pub fn as_semitones_f64(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn adjusted_by_cents(self, delta: i32) -> Self {
        let base = i64::from(self.total_cents());
        let next = base
            .saturating_add(i64::from(delta))
            .clamp(0, i64::from(MAX_TOTAL_CENTS));
        let next_u32 = next as u32;
        Self {
            semitones: (next_u32 / 100) as u8,
            cents: (next_u32 % 100) as u8,
        }
    }

    pub fn to_cc_sequence(
        self,
        channel: u8,
        append_null: bool,
    ) -> Result<Vec<MidiCcMessage>, PitchBendRpn0Error> {
        validate_channel(channel)?;
        let mut messages = Vec::with_capacity(if append_null { 6 } else { 4 });
        messages.push(MidiCcMessage::new(channel, CC_RPN_MSB, RPN_PITCH_BEND_MSB)?);
        messages.push(MidiCcMessage::new(channel, CC_RPN_LSB, RPN_PITCH_BEND_LSB)?);
        messages.push(MidiCcMessage::new(
            channel,
            CC_DATA_ENTRY_MSB,
            self.semitones,
        )?);
        messages.push(MidiCcMessage::new(channel, CC_DATA_ENTRY_LSB, self.cents)?);
        if append_null {
            messages.push(MidiCcMessage::new(channel, CC_RPN_MSB, RPN_NULL_BYTE)?);
            messages.push(MidiCcMessage::new(channel, CC_RPN_LSB, RPN_NULL_BYTE)?);
        }
        Ok(messages)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMessage {
    channel: u8,
    cc_number: u8,
    value: u8,
}

impl MidiCcMessage {
    pub fn new(channel: u8, cc_number: u8, value: u8) -> Result<Self, PitchBendRpn0Error> {
        validate_channel(channel)?;
        if cc_number > MAX_DATA_BYTE {
            return Err(PitchBendRpn0Error::CcNumberOutOfRange { cc_number });
        }
        if value > MAX_DATA_BYTE {
            return Err(PitchBendRpn0Error::CcValueOutOfRange { value });
        }
        Ok(Self {
            channel,
            cc_number,
            value,
        })
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn cc_number(self) -> u8 {
        self.cc_number
    }

    pub fn value(self) -> u8 {
        self.value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveParameter {
    None,
    Rpn { msb: u8, lsb: u8 },
    Nrpn { msb: u8, lsb: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataEntryMsbPolicy {
    PreserveCents,
    ResetCentsToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcApplyOutcome {
    ParameterSelected(ActiveParameter),
    ParameterDeselected,
    RangeUpdated {
        channel: u8,
        range: PitchBendRange,
        revision: u64,
    },
    IgnoredNonRpn0,
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MappedPitchBend {
    pub channel: u8,
    pub raw: u16,
    pub normalized: f64,
    pub offset_semitones: f64,
    pub offset_cents: f64,
    pub frequency_ratio: f64,
}

impl MappedPitchBend {
    pub fn apply_to_hz(self, base_hz: f64) -> Result<f64, PitchBendRpn0Error> {
        if !base_hz.is_finite() || base_hz <= 0.0 {
            return Err(PitchBendRpn0Error::InvalidBaseFrequency {
                base_hz_bits: base_hz.to_bits(),
            });
        }
        Ok(base_hz * self.frequency_ratio)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRpn0State {
    channel: u8,
    rpn_msb: Option<u8>,
    rpn_lsb: Option<u8>,
    nrpn_msb: Option<u8>,
    nrpn_lsb: Option<u8>,
    active: ActiveParameter,
    range: PitchBendRange,
    revision: u64,
}

impl ChannelRpn0State {
    pub fn new(channel: u8) -> Result<Self, PitchBendRpn0Error> {
        validate_channel(channel)?;
        Ok(Self {
            channel,
            rpn_msb: None,
            rpn_lsb: None,
            nrpn_msb: None,
            nrpn_lsb: None,
            active: ActiveParameter::None,
            range: PitchBendRange::default(),
            revision: 0,
        })
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn active_parameter(&self) -> ActiveParameter {
        self.active
    }

    pub fn range(&self) -> PitchBendRange {
        self.range
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_range(&mut self, range: PitchBendRange) {
        if self.range != range {
            self.range = range;
            self.revision = self.revision.saturating_add(1);
        }
    }

    fn is_rpn0_selected(&self) -> bool {
        matches!(
            self.active,
            ActiveParameter::Rpn {
                msb: RPN_PITCH_BEND_MSB,
                lsb: RPN_PITCH_BEND_LSB
            }
        )
    }

    fn update_rpn_selection(&mut self) -> CcApplyOutcome {
        if let (Some(msb), Some(lsb)) = (self.rpn_msb, self.rpn_lsb) {
            if msb == RPN_NULL_BYTE && lsb == RPN_NULL_BYTE {
                self.active = ActiveParameter::None;
                return CcApplyOutcome::ParameterDeselected;
            }
            let selected = ActiveParameter::Rpn { msb, lsb };
            self.active = selected;
            CcApplyOutcome::ParameterSelected(selected)
        } else {
            CcApplyOutcome::Ignored
        }
    }

    fn update_nrpn_selection(&mut self) -> CcApplyOutcome {
        if let (Some(msb), Some(lsb)) = (self.nrpn_msb, self.nrpn_lsb) {
            if msb == RPN_NULL_BYTE && lsb == RPN_NULL_BYTE {
                self.active = ActiveParameter::None;
                return CcApplyOutcome::ParameterDeselected;
            }
            let selected = ActiveParameter::Nrpn { msb, lsb };
            self.active = selected;
            CcApplyOutcome::ParameterSelected(selected)
        } else {
            self.active = ActiveParameter::None;
            CcApplyOutcome::Ignored
        }
    }

    pub fn apply_cc(
        &mut self,
        cc_number: u8,
        value: u8,
        policy: DataEntryMsbPolicy,
    ) -> Result<CcApplyOutcome, PitchBendRpn0Error> {
        let message = MidiCcMessage::new(self.channel, cc_number, value)?;
        match message.cc_number() {
            CC_RPN_MSB => {
                self.rpn_msb = Some(message.value());
                self.nrpn_msb = None;
                self.nrpn_lsb = None;
                Ok(self.update_rpn_selection())
            }
            CC_RPN_LSB => {
                self.rpn_lsb = Some(message.value());
                self.nrpn_msb = None;
                self.nrpn_lsb = None;
                Ok(self.update_rpn_selection())
            }
            CC_NRPN_MSB => {
                self.nrpn_msb = Some(message.value());
                self.rpn_msb = None;
                self.rpn_lsb = None;
                Ok(self.update_nrpn_selection())
            }
            CC_NRPN_LSB => {
                self.nrpn_lsb = Some(message.value());
                self.rpn_msb = None;
                self.rpn_lsb = None;
                Ok(self.update_nrpn_selection())
            }
            CC_DATA_ENTRY_MSB => {
                if !self.is_rpn0_selected() {
                    return Ok(CcApplyOutcome::IgnoredNonRpn0);
                }
                let next_cents = match policy {
                    DataEntryMsbPolicy::PreserveCents => self.range.cents(),
                    DataEntryMsbPolicy::ResetCentsToZero => 0,
                };
                let next_range = PitchBendRange::new(message.value(), next_cents)?;
                self.set_range(next_range);
                Ok(CcApplyOutcome::RangeUpdated {
                    channel: self.channel,
                    range: self.range,
                    revision: self.revision,
                })
            }
            CC_DATA_ENTRY_LSB => {
                if !self.is_rpn0_selected() {
                    return Ok(CcApplyOutcome::IgnoredNonRpn0);
                }
                let next_range = PitchBendRange::new(self.range.semitones(), message.value())?;
                self.set_range(next_range);
                Ok(CcApplyOutcome::RangeUpdated {
                    channel: self.channel,
                    range: self.range,
                    revision: self.revision,
                })
            }
            CC_DATA_INCREMENT => {
                if !self.is_rpn0_selected() {
                    return Ok(CcApplyOutcome::IgnoredNonRpn0);
                }
                let next_range = self.range.adjusted_by_cents(1);
                self.set_range(next_range);
                Ok(CcApplyOutcome::RangeUpdated {
                    channel: self.channel,
                    range: self.range,
                    revision: self.revision,
                })
            }
            CC_DATA_DECREMENT => {
                if !self.is_rpn0_selected() {
                    return Ok(CcApplyOutcome::IgnoredNonRpn0);
                }
                let next_range = self.range.adjusted_by_cents(-1);
                self.set_range(next_range);
                Ok(CcApplyOutcome::RangeUpdated {
                    channel: self.channel,
                    range: self.range,
                    revision: self.revision,
                })
            }
            _ => Ok(CcApplyOutcome::Ignored),
        }
    }

    pub fn map_pitch_bend(&self, raw: u16) -> Result<MappedPitchBend, PitchBendRpn0Error> {
        map_raw_pitch_bend(self.channel, raw, self.range)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rpn0ChannelMap {
    channels: BTreeMap<u8, ChannelRpn0State>,
    default_range: PitchBendRange,
    msb_policy: DataEntryMsbPolicy,
}

impl Default for Rpn0ChannelMap {
    fn default() -> Self {
        Self::new(PitchBendRange::default(), DataEntryMsbPolicy::PreserveCents)
    }
}

impl Rpn0ChannelMap {
    pub fn new(default_range: PitchBendRange, msb_policy: DataEntryMsbPolicy) -> Self {
        Self {
            channels: BTreeMap::new(),
            default_range,
            msb_policy,
        }
    }

    pub fn msb_policy(&self) -> DataEntryMsbPolicy {
        self.msb_policy
    }

    pub fn default_range(&self) -> PitchBendRange {
        self.default_range
    }

    pub fn range_for_channel(&self, channel: u8) -> Result<PitchBendRange, PitchBendRpn0Error> {
        validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .map_or(self.default_range, ChannelRpn0State::range))
    }

    pub fn state_for_channel(
        &self,
        channel: u8,
    ) -> Result<Option<&ChannelRpn0State>, PitchBendRpn0Error> {
        validate_channel(channel)?;
        Ok(self.channels.get(&channel))
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn apply_message(
        &mut self,
        message: MidiCcMessage,
    ) -> Result<CcApplyOutcome, PitchBendRpn0Error> {
        let default_range = self.default_range;
        let policy = self.msb_policy;
        let channel = message.channel();
        let state = self
            .channels
            .entry(channel)
            .or_insert_with(|| ChannelRpn0State {
                channel,
                rpn_msb: None,
                rpn_lsb: None,
                nrpn_msb: None,
                nrpn_lsb: None,
                active: ActiveParameter::None,
                range: default_range,
                revision: 0,
            });
        state.apply_cc(message.cc_number(), message.value(), policy)
    }

    pub fn apply_messages(
        &mut self,
        messages: &[MidiCcMessage],
    ) -> Result<Vec<CcApplyOutcome>, PitchBendRpn0Error> {
        let mut outcomes = Vec::with_capacity(messages.len());
        for message in messages {
            outcomes.push(self.apply_message(*message)?);
        }
        Ok(outcomes)
    }

    pub fn set_channel_range(
        &mut self,
        channel: u8,
        range: PitchBendRange,
    ) -> Result<u64, PitchBendRpn0Error> {
        validate_channel(channel)?;
        let default_range = self.default_range;
        let state = self
            .channels
            .entry(channel)
            .or_insert_with(|| ChannelRpn0State {
                channel,
                rpn_msb: None,
                rpn_lsb: None,
                nrpn_msb: None,
                nrpn_lsb: None,
                active: ActiveParameter::None,
                range: default_range,
                revision: 0,
            });
        state.set_range(range);
        Ok(state.revision())
    }

    pub fn map_pitch_bend(
        &self,
        channel: u8,
        raw: u16,
    ) -> Result<MappedPitchBend, PitchBendRpn0Error> {
        let range = self.range_for_channel(channel)?;
        map_raw_pitch_bend(channel, raw, range)
    }

    pub fn snapshot_ranges(&self) -> BTreeMap<u8, PitchBendRange> {
        let mut snapshot = BTreeMap::new();
        for (&ch, state) in &self.channels {
            snapshot.insert(ch, state.range());
        }
        snapshot
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), PitchBendRpn0Error> {
        validate_channel(channel)?;
        self.channels.remove(&channel);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        self.channels.clear();
    }
}

pub fn normalize_pitch_bend_raw(raw: u16) -> Result<f64, PitchBendRpn0Error> {
    if raw > MAX_PITCH_BEND_RAW {
        return Err(PitchBendRpn0Error::PitchBendRawOutOfRange { raw });
    }
    if raw == PITCH_BEND_CENTER {
        return Ok(0.0);
    }
    if raw < PITCH_BEND_CENTER {
        Ok((f64::from(raw) - f64::from(PITCH_BEND_CENTER)) / f64::from(PITCH_BEND_CENTER))
    } else {
        let span = f64::from(MAX_PITCH_BEND_RAW - PITCH_BEND_CENTER);
        Ok((f64::from(raw) - f64::from(PITCH_BEND_CENTER)) / span)
    }
}

pub fn map_raw_pitch_bend(
    channel: u8,
    raw: u16,
    range: PitchBendRange,
) -> Result<MappedPitchBend, PitchBendRpn0Error> {
    validate_channel(channel)?;
    let normalized = normalize_pitch_bend_raw(raw)?;
    let offset_semitones = normalized * range.as_semitones_f64();
    let offset_cents = offset_semitones * 100.0;
    let frequency_ratio = 2.0_f64.powf(offset_semitones / 12.0);
    Ok(MappedPitchBend {
        channel,
        raw,
        normalized,
        offset_semitones,
        offset_cents,
        frequency_ratio,
    })
}

fn validate_channel(channel: u8) -> Result<(), PitchBendRpn0Error> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(PitchBendRpn0Error::ChannelOutOfRange { channel });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
