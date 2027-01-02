use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_DATA_7BIT_MAX: u8 = 127;
const RPN_PB_SENSITIVITY_MSB: u8 = 0;
const RPN_PB_SENSITIVITY_LSB: u8 = 0;
const RPN_NULL_MSB: u8 = 127;
const RPN_NULL_LSB: u8 = 127;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const PITCH_BEND_14BIT_MAX: u16 = 16_383;
const PITCH_BEND_14BIT_CENTER: u16 = 8_192;
const PITCH_BEND_POS_DENOM: f64 = 8_191.0;
const PITCH_BEND_NEG_DENOM: f64 = 8_192.0;
const CENTS_PER_SEMITONE: u32 = 100;
const DEFAULT_SEMITONES: u8 = 2;
const DEFAULT_CENTS: u8 = 0;
const MPE_MEMBER_DEFAULT_SEMITONES: u8 = 48;
const MPE_MAX_SEMITONES: u8 = 96;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PbRpnError {
    InvalidChannel {
        channel: u8,
    },
    InvalidDataByte {
        label: &'static str,
        value: u8,
    },
    InvalidCents {
        cents: u8,
    },
    InvalidPitchBendRaw {
        raw: u16,
    },
    SemitonesOutOfRange {
        semitones: u8,
        max_semitones: u8,
    },
    NoActiveRpn {
        channel: u8,
    },
    UnsupportedRpn {
        channel: u8,
        msb: u8,
        lsb: u8,
    },
    UnsupportedController {
        cc: u8,
    },
    ZeroRangeConversion,
    PrecisionThresholdInvalid {
        max_error_cents: String,
    },
    PrecisionExceeded {
        channel: u8,
        step_cents_x1000: u64,
        limit_cents_x1000: u64,
    },
    NonFiniteInput,
    ArithmeticOverflow,
}

impl fmt::Display for PbRpnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号：{channel}，允许范围为 0..=15")
            }
            Self::InvalidDataByte { label, value } => {
                write!(
                    f,
                    "{label}超出 7 位 MIDI 数据范围：{value}，允许范围为 0..=127"
                )
            }
            Self::InvalidCents { cents } => {
                write!(
                    f,
                    "RPN 00/00 音分值超出标准范围：{cents}，允许范围为 0..=100"
                )
            }
            Self::InvalidPitchBendRaw { raw } => {
                write!(f, "14 位弯音轮原始值越界：{raw}，允许范围为 0..=16383")
            }
            Self::SemitonesOutOfRange {
                semitones,
                max_semitones,
            } => {
                write!(
                    f,
                    "弯音范围半音数越界：{semitones}，当前规范允许上限为 {max_semitones}"
                )
            }
            Self::NoActiveRpn { channel } => {
                write!(f, "通道 {channel} 当前未选中有效 RPN，无法应用数据输入消息")
            }
            Self::UnsupportedRpn { channel, msb, lsb } => {
                write!(
                    f,
                    "通道 {channel} 选中的 RPN ({msb:02X}/{lsb:02X}) 不是弯音轮范围参数 00/00"
                )
            }
            Self::UnsupportedController { cc } => {
                write!(f, "不支持的 RPN 相关控制器编号：CC {cc}")
            }
            Self::ZeroRangeConversion => {
                write!(
                    f,
                    "弯音轮范围为 0 音分，无法将目标音高偏移反向编码为 14 位弯音值"
                )
            }
            Self::PrecisionThresholdInvalid { max_error_cents } => {
                write!(f, "精度门禁阈值无效：{max_error_cents}，必须为有限非负数值")
            }
            Self::PrecisionExceeded {
                channel,
                step_cents_x1000,
                limit_cents_x1000,
            } => {
                write!(
                    f,
                    "通道 {channel} 弯音轮量化步长超限：{} 音分 > 允许上限 {} 音分",
                    (*step_cents_x1000 as f64) / 1000.0,
                    (*limit_cents_x1000 as f64) / 1000.0
                )
            }
            Self::NonFiniteInput => write!(f, "输入数值不是有限浮点数"),
            Self::ArithmeticOverflow => write!(f, "整数定点数运算溢出"),
        }
    }
}

impl std::error::Error for PbRpnError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitchBendMappingMode {
    AsymmetricStandard,
    SymmetricCenterScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchBendRange {
    semitones: u8,
    cents: u8,
}

impl PitchBendRange {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, PbRpnError> {
        if semitones > MIDI_DATA_7BIT_MAX {
            return Err(PbRpnError::InvalidDataByte {
                label: "RPN 00/00 半音值",
                value: semitones,
            });
        }
        if cents > CENTS_PER_SEMITONE as u8 {
            return Err(PbRpnError::InvalidCents { cents });
        }
        Ok(Self { semitones, cents })
    }

    pub fn new_mpe_bounded(semitones: u8, cents: u8) -> Result<Self, PbRpnError> {
        if semitones > MPE_MAX_SEMITONES {
            return Err(PbRpnError::SemitonesOutOfRange {
                semitones,
                max_semitones: MPE_MAX_SEMITONES,
            });
        }
        Self::new(semitones, cents)
    }

    pub fn standard_default() -> Self {
        Self {
            semitones: DEFAULT_SEMITONES,
            cents: DEFAULT_CENTS,
        }
    }

    pub fn mpe_member_default() -> Self {
        Self {
            semitones: MPE_MEMBER_DEFAULT_SEMITONES,
            cents: DEFAULT_CENTS,
        }
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_cents(self) -> u32 {
        u32::from(self.semitones) * CENTS_PER_SEMITONE + u32::from(self.cents)
    }

    pub fn total_semitones_f64(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / f64::from(CENTS_PER_SEMITONE)
    }

    pub fn positive_step_cents(self) -> f64 {
        f64::from(self.total_cents()) / PITCH_BEND_POS_DENOM
    }

    pub fn negative_step_cents(self) -> f64 {
        f64::from(self.total_cents()) / PITCH_BEND_NEG_DENOM
    }

    pub fn worst_case_step_cents(self) -> f64 {
        self.positive_step_cents().max(self.negative_step_cents())
    }

    pub fn max_quantization_error_cents(self) -> f64 {
        self.worst_case_step_cents() * 0.5
    }

    pub fn increment_by_cent(self, delta: u32) -> Result<Self, PbRpnError> {
        let total = self
            .total_cents()
            .checked_add(delta)
            .ok_or(PbRpnError::ArithmeticOverflow)?;
        let max_total = u32::from(MIDI_DATA_7BIT_MAX) * CENTS_PER_SEMITONE + CENTS_PER_SEMITONE;
        let clamped = total.min(max_total);
        let new_semi = (clamped / CENTS_PER_SEMITONE) as u8;
        let new_cents = (clamped % CENTS_PER_SEMITONE) as u8;
        Self::new(new_semi, new_cents)
    }

    pub fn decrement_by_cent(self, delta: u32) -> Self {
        let clamped = self.total_cents().saturating_sub(delta);
        let new_semi = (clamped / CENTS_PER_SEMITONE) as u8;
        let new_cents = (clamped % CENTS_PER_SEMITONE) as u8;
        Self {
            semitones: new_semi,
            cents: new_cents,
        }
    }

    pub fn to_rpn_cc_sequence(self, channel: u8) -> Result<Vec<RpnCcEvent>, PbRpnError> {
        validate_channel(channel)?;
        Ok(vec![
            RpnCcEvent {
                channel,
                cc: CC_RPN_MSB,
                value: RPN_PB_SENSITIVITY_MSB,
            },
            RpnCcEvent {
                channel,
                cc: CC_RPN_LSB,
                value: RPN_PB_SENSITIVITY_LSB,
            },
            RpnCcEvent {
                channel,
                cc: CC_DATA_ENTRY_MSB,
                value: self.semitones,
            },
            RpnCcEvent {
                channel,
                cc: CC_DATA_ENTRY_LSB,
                value: self.cents,
            },
            RpnCcEvent {
                channel,
                cc: CC_RPN_MSB,
                value: RPN_NULL_MSB,
            },
            RpnCcEvent {
                channel,
                cc: CC_RPN_LSB,
                value: RPN_NULL_LSB,
            },
        ])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RpnCcEvent {
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchBend14Bit {
    raw: u16,
}

impl PitchBend14Bit {
    pub fn from_raw(raw: u16) -> Result<Self, PbRpnError> {
        if raw > PITCH_BEND_14BIT_MAX {
            return Err(PbRpnError::InvalidPitchBendRaw { raw });
        }
        Ok(Self { raw })
    }

    pub fn from_bytes(lsb: u8, msb: u8) -> Result<Self, PbRpnError> {
        if lsb > MIDI_DATA_7BIT_MAX {
            return Err(PbRpnError::InvalidDataByte {
                label: "弯音轮 LSB",
                value: lsb,
            });
        }
        if msb > MIDI_DATA_7BIT_MAX {
            return Err(PbRpnError::InvalidDataByte {
                label: "弯音轮 MSB",
                value: msb,
            });
        }
        let raw = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self { raw })
    }

    pub fn center() -> Self {
        Self {
            raw: PITCH_BEND_14BIT_CENTER,
        }
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn lsb(self) -> u8 {
        (self.raw & 0x7F) as u8
    }

    pub fn msb(self) -> u8 {
        ((self.raw >> 7) & 0x7F) as u8
    }

    pub fn signed_offset(self) -> i16 {
        (i32::from(self.raw) - i32::from(PITCH_BEND_14BIT_CENTER)) as i16
    }

    pub fn normalized_ratio(self, mode: PitchBendMappingMode) -> f64 {
        let signed = f64::from(self.signed_offset());
        match mode {
            PitchBendMappingMode::AsymmetricStandard => {
                if signed >= 0.0 {
                    signed / PITCH_BEND_POS_DENOM
                } else {
                    signed / PITCH_BEND_NEG_DENOM
                }
            }
            PitchBendMappingMode::SymmetricCenterScale => {
                (signed / PITCH_BEND_NEG_DENOM).clamp(-1.0, 1.0)
            }
        }
    }

    pub fn to_cents_offset(self, range: PitchBendRange, mode: PitchBendMappingMode) -> f64 {
        self.normalized_ratio(mode) * f64::from(range.total_cents())
    }

    pub fn to_semitones_offset(self, range: PitchBendRange, mode: PitchBendMappingMode) -> f64 {
        self.normalized_ratio(mode) * range.total_semitones_f64()
    }

    pub fn from_cents_offset(
        cents_offset: f64,
        range: PitchBendRange,
        mode: PitchBendMappingMode,
    ) -> Result<Self, PbRpnError> {
        if !cents_offset.is_finite() {
            return Err(PbRpnError::NonFiniteInput);
        }
        let total_cents = f64::from(range.total_cents());
        if total_cents <= 0.0 {
            return Err(PbRpnError::ZeroRangeConversion);
        }
        let ratio = (cents_offset / total_cents).clamp(-1.0, 1.0);
        let scaled = match mode {
            PitchBendMappingMode::AsymmetricStandard => {
                if ratio >= 0.0 {
                    ratio * PITCH_BEND_POS_DENOM
                } else {
                    ratio * PITCH_BEND_NEG_DENOM
                }
            }
            PitchBendMappingMode::SymmetricCenterScale => ratio * PITCH_BEND_NEG_DENOM,
        };
        let rounded = scaled.round() as i32;
        let raw = (i32::from(PITCH_BEND_14BIT_CENTER) + rounded)
            .clamp(0, i32::from(PITCH_BEND_14BIT_MAX)) as u16;
        Ok(Self { raw })
    }

    pub fn from_semitones_offset(
        semitones_offset: f64,
        range: PitchBendRange,
        mode: PitchBendMappingMode,
    ) -> Result<Self, PbRpnError> {
        if !semitones_offset.is_finite() {
            return Err(PbRpnError::NonFiniteInput);
        }
        Self::from_cents_offset(
            semitones_offset * f64::from(CENTS_PER_SEMITONE),
            range,
            mode,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelRpnState {
    selected_msb: Option<u8>,
    selected_lsb: Option<u8>,
    range: PitchBendRange,
    committed_updates: u64,
}

impl ChannelRpnState {
    pub fn with_default_range(range: PitchBendRange) -> Self {
        Self {
            selected_msb: None,
            selected_lsb: None,
            range,
            committed_updates: 0,
        }
    }

    pub fn active_rpn(&self) -> Option<(u8, u8)> {
        match (self.selected_msb, self.selected_lsb) {
            (Some(msb), Some(lsb)) if msb != RPN_NULL_MSB || lsb != RPN_NULL_LSB => {
                Some((msb, lsb))
            }
            _ => None,
        }
    }

    pub fn current_range(&self) -> PitchBendRange {
        self.range
    }

    pub fn committed_updates(&self) -> u64 {
        self.committed_updates
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecisionAuditEntry {
    pub channel: u8,
    pub range: PitchBendRange,
    pub worst_step_cents_x1000: u64,
    pub max_error_cents_x1000: u64,
    pub within_limit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecisionAuditReport {
    pub limit_cents_x1000: u64,
    pub active_channels: BTreeSet<u8>,
    pub entries: BTreeMap<u8, PrecisionAuditEntry>,
    pub all_passed: bool,
}

#[derive(Clone, Debug)]
pub struct PitchBendRangeRegistry {
    channels: BTreeMap<u8, ChannelRpnState>,
    strict_null_reset_ignored: bool,
}

impl Default for PitchBendRangeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchBendRangeRegistry {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
            strict_null_reset_ignored: true,
        }
    }

    pub fn with_mpe_lower_zone(member_channels: u8) -> Result<Self, PbRpnError> {
        if member_channels > MIDI_CHANNEL_MAX {
            return Err(PbRpnError::InvalidChannel {
                channel: member_channels,
            });
        }
        let mut registry = Self::new();
        registry.channels.insert(
            0,
            ChannelRpnState::with_default_range(PitchBendRange::standard_default()),
        );
        for ch in 1..=member_channels {
            registry.channels.insert(
                ch,
                ChannelRpnState::with_default_range(PitchBendRange::mpe_member_default()),
            );
        }
        Ok(registry)
    }

    pub fn channel_range(&self, channel: u8) -> Result<PitchBendRange, PbRpnError> {
        validate_channel(channel)?;
        Ok(match self.channels.get(&channel) {
            Some(state) => state.range,
            None => PitchBendRange::standard_default(),
        })
    }

    pub fn channel_state(&self, channel: u8) -> Result<Option<ChannelRpnState>, PbRpnError> {
        validate_channel(channel)?;
        Ok(self.channels.get(&channel).copied())
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn apply_cc(&mut self, event: RpnCcEvent) -> Result<Option<PitchBendRange>, PbRpnError> {
        validate_channel(event.channel)?;
        if event.value > MIDI_DATA_7BIT_MAX {
            return Err(PbRpnError::InvalidDataByte {
                label: "CC 数据值",
                value: event.value,
            });
        }

        let state = self.channels.entry(event.channel).or_insert_with(|| {
            ChannelRpnState::with_default_range(PitchBendRange::standard_default())
        });

        match event.cc {
            CC_RPN_MSB => {
                state.selected_msb = Some(event.value);
                if event.value == RPN_NULL_MSB && state.selected_lsb == Some(RPN_NULL_LSB) {
                    state.selected_msb = None;
                    state.selected_lsb = None;
                }
                Ok(None)
            }
            CC_RPN_LSB => {
                state.selected_lsb = Some(event.value);
                if state.selected_msb == Some(RPN_NULL_MSB) && event.value == RPN_NULL_LSB {
                    state.selected_msb = None;
                    state.selected_lsb = None;
                }
                Ok(None)
            }
            CC_DATA_ENTRY_MSB => {
                Self::ensure_pb_rpn_selected(event.channel, state, self.strict_null_reset_ignored)?;
                let updated = PitchBendRange::new(event.value, state.range.cents)?;
                state.range = updated;
                state.committed_updates = state.committed_updates.saturating_add(1);
                Ok(Some(updated))
            }
            CC_DATA_ENTRY_LSB => {
                Self::ensure_pb_rpn_selected(event.channel, state, self.strict_null_reset_ignored)?;
                let updated = PitchBendRange::new(state.range.semitones, event.value)?;
                state.range = updated;
                state.committed_updates = state.committed_updates.saturating_add(1);
                Ok(Some(updated))
            }
            CC_DATA_INCREMENT => {
                Self::ensure_pb_rpn_selected(event.channel, state, self.strict_null_reset_ignored)?;
                let updated = state.range.increment_by_cent(1)?;
                state.range = updated;
                state.committed_updates = state.committed_updates.saturating_add(1);
                Ok(Some(updated))
            }
            CC_DATA_DECREMENT => {
                Self::ensure_pb_rpn_selected(event.channel, state, self.strict_null_reset_ignored)?;
                let updated = state.range.decrement_by_cent(1);
                state.range = updated;
                state.committed_updates = state.committed_updates.saturating_add(1);
                Ok(Some(updated))
            }
            other => Err(PbRpnError::UnsupportedController { cc: other }),
        }
    }

    pub fn apply_sequence(
        &mut self,
        events: &[RpnCcEvent],
    ) -> Result<BTreeMap<u8, PitchBendRange>, PbRpnError> {
        let mut updates = BTreeMap::new();
        for event in events {
            if let Some(range) = self.apply_cc(*event)? {
                updates.insert(event.channel, range);
            }
        }
        Ok(updates)
    }

    pub fn audit_precision(
        &self,
        max_error_cents: f64,
    ) -> Result<PrecisionAuditReport, PbRpnError> {
        if !max_error_cents.is_finite() || max_error_cents < 0.0 {
            return Err(PbRpnError::PrecisionThresholdInvalid {
                max_error_cents: format!("{max_error_cents}"),
            });
        }
        let limit_x1000 = (max_error_cents * 1000.0).round() as u64;
        let mut entries = BTreeMap::new();
        let mut active_channels = BTreeSet::new();
        let mut all_passed = true;

        for (&ch, state) in &self.channels {
            active_channels.insert(ch);
            let worst_step_x1000 = (state.range.worst_case_step_cents() * 1000.0).round() as u64;
            let max_err_x1000 =
                (state.range.max_quantization_error_cents() * 1000.0).round() as u64;
            let within = max_err_x1000 <= limit_x1000;
            if !within {
                all_passed = false;
            }
            entries.insert(
                ch,
                PrecisionAuditEntry {
                    channel: ch,
                    range: state.range,
                    worst_step_cents_x1000: worst_step_x1000,
                    max_error_cents_x1000: max_err_x1000,
                    within_limit: within,
                },
            );
        }

        Ok(PrecisionAuditReport {
            limit_cents_x1000: limit_x1000,
            active_channels,
            entries,
            all_passed,
        })
    }

    pub fn verify_channel_precision(
        &self,
        channel: u8,
        max_error_cents: f64,
    ) -> Result<(), PbRpnError> {
        let range = self.channel_range(channel)?;
        if !max_error_cents.is_finite() || max_error_cents < 0.0 {
            return Err(PbRpnError::PrecisionThresholdInvalid {
                max_error_cents: format!("{max_error_cents}"),
            });
        }
        let limit_x1000 = (max_error_cents * 1000.0).round() as u64;
        let step_x1000 = (range.worst_case_step_cents() * 1000.0).round() as u64;
        let err_x1000 = (range.max_quantization_error_cents() * 1000.0).round() as u64;
        if err_x1000 > limit_x1000 {
            return Err(PbRpnError::PrecisionExceeded {
                channel,
                step_cents_x1000: step_x1000,
                limit_cents_x1000: limit_x1000,
            });
        }
        Ok(())
    }

    fn ensure_pb_rpn_selected(
        channel: u8,
        state: &ChannelRpnState,
        _strict_null: bool,
    ) -> Result<(), PbRpnError> {
        match state.active_rpn() {
            Some((RPN_PB_SENSITIVITY_MSB, RPN_PB_SENSITIVITY_LSB)) => Ok(()),
            Some((msb, lsb)) => Err(PbRpnError::UnsupportedRpn { channel, msb, lsb }),
            None => Err(PbRpnError::NoActiveRpn { channel }),
        }
    }
}

pub fn validate_channel(channel: u8) -> Result<(), PbRpnError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(PbRpnError::InvalidChannel { channel });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
