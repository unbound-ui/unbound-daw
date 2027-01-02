use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PITCH_BEND_MIN: u16 = 0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DATA_BYTE_MAX: u8 = 127;
const CHANNEL_MAX: u8 = 15;
const RPN_NULL_VALUE: u8 = 127;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const DEFAULT_DEADZONE_RADIUS: u16 = 64;
const MAX_DEADZONE_RADIUS: u16 = 2048;
const DEFAULT_SEMITONES: u8 = 2;
const MAX_SEMITONES: u8 = 96;
const MAX_CENTS: u8 = 99;
const MAX_GLIDE_STEPS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchBendSpecError {
    InvalidDataByte { field: &'static str, value: u8 },
    InvalidRawValue { value: u16 },
    InvalidChannel { channel: u8 },
    InvalidDeadzoneRadius { radius: u16, max: u16 },
    InvalidHysteresis { hysteresis: u16, radius: u16 },
    InvalidSemitones { semitones: u8, max: u8 },
    InvalidCents { cents: u8, max: u8 },
    InvalidGlideSteps { steps: usize, max: usize },
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    InvalidStepRateLimit { max_step_delta: u16 },
    UnsupportedController { controller: u8 },
}

impl fmt::Display for PitchBendSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDataByte { field, value } => {
                write!(
                    f,
                    "MIDI 弯音数据字节越界：{field}={value}，合法范围为 0..=127"
                )
            }
            Self::InvalidRawValue { value } => {
                write!(
                    f,
                    "MIDI 14-bit 弯音原始值越界：{value}，合法范围为 0..=16383"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道索引越界：{channel}，合法范围为 0..=15")
            }
            Self::InvalidDeadzoneRadius { radius, max } => {
                write!(f, "中心死区半径越界：{radius}，合法范围为 0..={max}")
            }
            Self::InvalidHysteresis { hysteresis, radius } => {
                write!(
                    f,
                    "死区迟滞宽度越界：{hysteresis}，不得大于死区半径 {radius}"
                )
            }
            Self::InvalidSemitones { semitones, max } => {
                write!(
                    f,
                    "RPN 0,0 半音灵敏度越界：{semitones}，合法范围为 0..={max}"
                )
            }
            Self::InvalidCents { cents, max } => {
                write!(f, "RPN 0,0 音分微调越界：{cents}，合法范围为 0..={max}")
            }
            Self::InvalidGlideSteps { steps, max } => {
                write!(f, "滑音插值步数无效：{steps}，合法范围为 1..={max}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "滑音起止节拍无效：start_tick={start_tick} 不得大于 end_tick={end_tick}"
                )
            }
            Self::InvalidStepRateLimit { max_step_delta } => {
                write!(f, "滑音单步最大跳变限制无效：{max_step_delta}，必须大于 0")
            }
            Self::UnsupportedController { controller } => {
                write!(f, "不支持的 RPN 控制器编号：CC{controller}")
            }
        }
    }
}

impl std::error::Error for PitchBendSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBendRaw {
    value: u16,
}

impl PitchBendRaw {
    pub fn from_u16(value: u16) -> Result<Self, PitchBendSpecError> {
        if value > PITCH_BEND_MAX {
            return Err(PitchBendSpecError::InvalidRawValue { value });
        }
        Ok(Self { value })
    }

    pub fn from_data_bytes(lsb: u8, msb: u8) -> Result<Self, PitchBendSpecError> {
        if lsb > DATA_BYTE_MAX {
            return Err(PitchBendSpecError::InvalidDataByte {
                field: "LSB",
                value: lsb,
            });
        }
        if msb > DATA_BYTE_MAX {
            return Err(PitchBendSpecError::InvalidDataByte {
                field: "MSB",
                value: msb,
            });
        }
        let value = (u16::from(msb) << 7) | u16::from(lsb);
        Ok(Self { value })
    }

    pub fn from_signed_offset(offset: i16) -> Result<Self, PitchBendSpecError> {
        let min_offset = -(PITCH_BEND_CENTER as i16);
        let max_offset = (PITCH_BEND_MAX - PITCH_BEND_CENTER) as i16;
        if offset < min_offset || offset > max_offset {
            let clamped = i32::from(offset) + i32::from(PITCH_BEND_CENTER);
            let value = clamped.clamp(0, i32::from(u16::MAX)) as u16;
            return Err(PitchBendSpecError::InvalidRawValue { value });
        }
        let value = (i32::from(offset) + i32::from(PITCH_BEND_CENTER)) as u16;
        Ok(Self { value })
    }

    pub fn center() -> Self {
        Self {
            value: PITCH_BEND_CENTER,
        }
    }

    pub fn min() -> Self {
        Self {
            value: PITCH_BEND_MIN,
        }
    }

    pub fn max() -> Self {
        Self {
            value: PITCH_BEND_MAX,
        }
    }

    pub fn value(self) -> u16 {
        self.value
    }

    pub fn lsb(self) -> u8 {
        (self.value & 0x7F) as u8
    }

    pub fn msb(self) -> u8 {
        ((self.value >> 7) & 0x7F) as u8
    }

    pub fn signed_offset(self) -> i16 {
        self.value as i16 - PITCH_BEND_CENTER as i16
    }

    pub fn is_center(self) -> bool {
        self.value == PITCH_BEND_CENTER
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CenterDeadzoneSpec {
    radius: u16,
    hysteresis: u16,
}

impl Default for CenterDeadzoneSpec {
    fn default() -> Self {
        Self {
            radius: DEFAULT_DEADZONE_RADIUS,
            hysteresis: 0,
        }
    }
}

impl CenterDeadzoneSpec {
    pub fn new(radius: u16, hysteresis: u16) -> Result<Self, PitchBendSpecError> {
        if radius > MAX_DEADZONE_RADIUS {
            return Err(PitchBendSpecError::InvalidDeadzoneRadius {
                radius,
                max: MAX_DEADZONE_RADIUS,
            });
        }
        if hysteresis > radius {
            return Err(PitchBendSpecError::InvalidHysteresis { hysteresis, radius });
        }
        Ok(Self { radius, hysteresis })
    }

    pub fn radius(self) -> u16 {
        self.radius
    }

    pub fn hysteresis(self) -> u16 {
        self.hysteresis
    }

    pub fn lower_bound(self) -> u16 {
        PITCH_BEND_CENTER.saturating_sub(self.radius)
    }

    pub fn upper_bound(self) -> u16 {
        PITCH_BEND_CENTER.saturating_add(self.radius)
    }

    pub fn is_inside(self, raw: PitchBendRaw) -> bool {
        let v = raw.value();
        v >= self.lower_bound() && v <= self.upper_bound()
    }

    pub fn normalize(self, raw: PitchBendRaw) -> DeadzoneNormalization {
        let v = raw.value();
        let lower = self.lower_bound();
        let upper = self.upper_bound();
        if v >= lower && v <= upper {
            return DeadzoneNormalization {
                raw,
                snapped_raw: PitchBendRaw::center(),
                normalized: 0.0,
                in_deadzone: true,
            };
        }
        let normalized = if v > upper {
            let span = f64::from(PITCH_BEND_MAX - upper);
            if span <= 0.0 {
                1.0
            } else {
                (f64::from(v - upper) / span).clamp(0.0, 1.0)
            }
        } else {
            let span = f64::from(lower - PITCH_BEND_MIN);
            if span <= 0.0 {
                -1.0
            } else {
                -(f64::from(lower - v) / span).clamp(0.0, 1.0)
            }
        };
        DeadzoneNormalization {
            raw,
            snapped_raw: raw,
            normalized,
            in_deadzone: false,
        }
    }

    pub fn normalize_with_hysteresis(
        self,
        raw: PitchBendRaw,
        previously_in_deadzone: bool,
    ) -> DeadzoneNormalization {
        let effective_radius = if previously_in_deadzone {
            self.radius
        } else {
            self.radius.saturating_sub(self.hysteresis)
        };
        let effective = Self {
            radius: effective_radius,
            hysteresis: 0,
        };
        effective.normalize(raw)
    }

    pub fn denormalize(self, normalized: f64) -> PitchBendRaw {
        let clamped = normalized.clamp(-1.0, 1.0);
        if clamped == 0.0 {
            return PitchBendRaw::center();
        }
        let value = if clamped > 0.0 {
            let upper = self.upper_bound();
            let span = f64::from(PITCH_BEND_MAX - upper);
            (f64::from(upper) + clamped * span).round() as u16
        } else {
            let lower = self.lower_bound();
            let span = f64::from(lower - PITCH_BEND_MIN);
            (f64::from(lower) + clamped * span).round() as u16
        };
        PitchBendRaw {
            value: value.clamp(PITCH_BEND_MIN, PITCH_BEND_MAX),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneNormalization {
    pub raw: PitchBendRaw,
    pub snapped_raw: PitchBendRaw,
    pub normalized: f64,
    pub in_deadzone: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rpn00Range {
    semitones: u8,
    cents: u8,
}

impl Default for Rpn00Range {
    fn default() -> Self {
        Self {
            semitones: DEFAULT_SEMITONES,
            cents: 0,
        }
    }
}

impl Rpn00Range {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, PitchBendSpecError> {
        if semitones > MAX_SEMITONES {
            return Err(PitchBendSpecError::InvalidSemitones {
                semitones,
                max: MAX_SEMITONES,
            });
        }
        if cents > MAX_CENTS {
            return Err(PitchBendSpecError::InvalidCents {
                cents,
                max: MAX_CENTS,
            });
        }
        Ok(Self { semitones, cents })
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn pitch_offset_semitones(self, normalized: f64) -> f64 {
        normalized.clamp(-1.0, 1.0) * self.total_semitones()
    }

    pub fn pitch_offset_cents(self, normalized: f64) -> f64 {
        self.pitch_offset_semitones(normalized) * 100.0
    }

    pub fn frequency_ratio(self, normalized: f64) -> f64 {
        let semis = self.pitch_offset_semitones(normalized);
        2.0_f64.powf(semis / 12.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpnCcOutcome {
    ParameterSelected { msb: u8, lsb: u8 },
    ParameterClosed,
    RangeUpdated(Rpn00Range),
    IgnoredInactiveRpn,
    IgnoredOtherParameter { msb: u8, lsb: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpnDecoderState {
    selected_msb: Option<u8>,
    selected_lsb: Option<u8>,
    range: Rpn00Range,
}

impl Default for RpnDecoderState {
    fn default() -> Self {
        Self {
            selected_msb: None,
            selected_lsb: None,
            range: Rpn00Range::default(),
        }
    }
}

impl RpnDecoderState {
    pub fn active_parameter(&self) -> Option<(u8, u8)> {
        match (self.selected_msb, self.selected_lsb) {
            (Some(msb), Some(lsb)) if !(msb == RPN_NULL_VALUE && lsb == RPN_NULL_VALUE) => {
                Some((msb, lsb))
            }
            _ => None,
        }
    }

    pub fn range(&self) -> Rpn00Range {
        self.range
    }

    pub fn apply_cc(
        &mut self,
        controller: u8,
        value: u8,
    ) -> Result<RpnCcOutcome, PitchBendSpecError> {
        if value > DATA_BYTE_MAX {
            return Err(PitchBendSpecError::InvalidDataByte {
                field: "CC值",
                value,
            });
        }
        match controller {
            CC_RPN_MSB => {
                self.selected_msb = Some(value);
                if self.selected_msb == Some(RPN_NULL_VALUE)
                    && self.selected_lsb == Some(RPN_NULL_VALUE)
                {
                    Ok(RpnCcOutcome::ParameterClosed)
                } else {
                    Ok(RpnCcOutcome::ParameterSelected {
                        msb: value,
                        lsb: self.selected_lsb.unwrap_or(RPN_NULL_VALUE),
                    })
                }
            }
            CC_RPN_LSB => {
                self.selected_lsb = Some(value);
                if self.selected_msb == Some(RPN_NULL_VALUE)
                    && self.selected_lsb == Some(RPN_NULL_VALUE)
                {
                    Ok(RpnCcOutcome::ParameterClosed)
                } else {
                    Ok(RpnCcOutcome::ParameterSelected {
                        msb: self.selected_msb.unwrap_or(RPN_NULL_VALUE),
                        lsb: value,
                    })
                }
            }
            CC_DATA_ENTRY_MSB => match self.active_parameter() {
                None => Ok(RpnCcOutcome::IgnoredInactiveRpn),
                Some((0, 0)) => {
                    let updated = Rpn00Range::new(value, self.range.cents())?;
                    self.range = updated;
                    Ok(RpnCcOutcome::RangeUpdated(updated))
                }
                Some((msb, lsb)) => Ok(RpnCcOutcome::IgnoredOtherParameter { msb, lsb }),
            },
            CC_DATA_ENTRY_LSB => match self.active_parameter() {
                None => Ok(RpnCcOutcome::IgnoredInactiveRpn),
                Some((0, 0)) => {
                    let updated = Rpn00Range::new(self.range.semitones(), value)?;
                    self.range = updated;
                    Ok(RpnCcOutcome::RangeUpdated(updated))
                }
                Some((msb, lsb)) => Ok(RpnCcOutcome::IgnoredOtherParameter { msb, lsb }),
            },
            CC_DATA_INCREMENT => match self.active_parameter() {
                None => Ok(RpnCcOutcome::IgnoredInactiveRpn),
                Some((0, 0)) => {
                    let next = self.range.semitones().saturating_add(1).min(MAX_SEMITONES);
                    let updated = Rpn00Range::new(next, self.range.cents())?;
                    self.range = updated;
                    Ok(RpnCcOutcome::RangeUpdated(updated))
                }
                Some((msb, lsb)) => Ok(RpnCcOutcome::IgnoredOtherParameter { msb, lsb }),
            },
            CC_DATA_DECREMENT => match self.active_parameter() {
                None => Ok(RpnCcOutcome::IgnoredInactiveRpn),
                Some((0, 0)) => {
                    let next = self.range.semitones().saturating_sub(1);
                    let updated = Rpn00Range::new(next, self.range.cents())?;
                    self.range = updated;
                    Ok(RpnCcOutcome::RangeUpdated(updated))
                }
                Some((msb, lsb)) => Ok(RpnCcOutcome::IgnoredOtherParameter { msb, lsb }),
            },
            other => Err(PitchBendSpecError::UnsupportedController { controller: other }),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChannelRpnRegistry {
    channels: BTreeMap<u8, RpnDecoderState>,
    customized_channels: BTreeSet<u8>,
}

impl ChannelRpnRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn validate_channel(channel: u8) -> Result<(), PitchBendSpecError> {
        if channel > CHANNEL_MAX {
            return Err(PitchBendSpecError::InvalidChannel { channel });
        }
        Ok(())
    }

    pub fn apply_cc(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<RpnCcOutcome, PitchBendSpecError> {
        Self::validate_channel(channel)?;
        let state = self.channels.entry(channel).or_default();
        let outcome = state.apply_cc(controller, value)?;
        if matches!(outcome, RpnCcOutcome::RangeUpdated(_)) {
            self.customized_channels.insert(channel);
        }
        Ok(outcome)
    }

    pub fn range_for(&self, channel: u8) -> Result<Rpn00Range, PitchBendSpecError> {
        Self::validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .map_or_else(Rpn00Range::default, RpnDecoderState::range))
    }

    pub fn customized_channels(&self) -> &BTreeSet<u8> {
        &self.customized_channels
    }

    pub fn summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(
            "customized_count".to_string(),
            self.customized_channels.len().to_string(),
        );
        for &ch in &self.customized_channels {
            let range = self
                .channels
                .get(&ch)
                .map_or_else(Rpn00Range::default, RpnDecoderState::range);
            map.insert(
                format!("ch_{ch:02}"),
                format!("{}.{:02}st", range.semitones(), range.cents()),
            );
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideCurve {
    Linear,
    SCurve,
    ExponentialEaseOut,
    LogarithmicEaseIn,
}

impl GlideCurve {
    pub fn evaluate(self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::SCurve => x * x * (3.0 - 2.0 * x),
            Self::ExponentialEaseOut => 1.0 - (1.0 - x) * (1.0 - x),
            Self::LogarithmicEaseIn => x * x,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlidePlan {
    pub start_raw: PitchBendRaw,
    pub end_raw: PitchBendRaw,
    pub start_tick: u64,
    pub end_tick: u64,
    pub steps: usize,
    pub curve: GlideCurve,
    pub max_step_delta: Option<u16>,
    pub deduplicate_raw: bool,
}

impl GlidePlan {
    pub fn validate(&self) -> Result<(), PitchBendSpecError> {
        if self.steps == 0 || self.steps > MAX_GLIDE_STEPS {
            return Err(PitchBendSpecError::InvalidGlideSteps {
                steps: self.steps,
                max: MAX_GLIDE_STEPS,
            });
        }
        if self.start_tick > self.end_tick {
            return Err(PitchBendSpecError::InvalidTickRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if let Some(limit) = self.max_step_delta
            && limit == 0
        {
            return Err(PitchBendSpecError::InvalidStepRateLimit {
                max_step_delta: limit,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideStep {
    pub step_index: usize,
    pub tick: u64,
    pub raw: PitchBendRaw,
    pub lsb: u8,
    pub msb: u8,
    pub normalized: f64,
    pub semitones_offset: f64,
}

pub fn interpolate_glide(
    plan: &GlidePlan,
    deadzone: CenterDeadzoneSpec,
    range: Rpn00Range,
) -> Result<Vec<GlideStep>, PitchBendSpecError> {
    plan.validate()?;
    let start_val = f64::from(plan.start_raw.value());
    let end_val = f64::from(plan.end_raw.value());
    let tick_span = plan.end_tick - plan.start_tick;
    let mut output = Vec::with_capacity(plan.steps + 1);
    let mut prev_raw = plan.start_raw.value();

    for idx in 0..=plan.steps {
        let t = idx as f64 / plan.steps as f64;
        let eased = plan.curve.evaluate(t);
        let mut target_val = (start_val + (end_val - start_val) * eased)
            .round()
            .clamp(f64::from(PITCH_BEND_MIN), f64::from(PITCH_BEND_MAX))
            as u16;

        if idx > 0
            && let Some(limit) = plan.max_step_delta
        {
            let delta = i32::from(target_val) - i32::from(prev_raw);
            let lim = i32::from(limit);
            if delta > lim {
                target_val = prev_raw.saturating_add(limit).min(PITCH_BEND_MAX);
            } else if delta < -lim {
                target_val = prev_raw.saturating_sub(limit);
            }
        }

        if idx == plan.steps && plan.max_step_delta.is_none() {
            target_val = plan.end_raw.value();
        }

        if plan.deduplicate_raw && idx > 0 && target_val == prev_raw {
            continue;
        }
        prev_raw = target_val;

        let raw = PitchBendRaw::from_u16(target_val)?;
        let norm = deadzone.normalize(raw);
        let tick = plan.start_tick + ((tick_span as f64) * t).round() as u64;
        output.push(GlideStep {
            step_index: idx,
            tick,
            raw,
            lsb: raw.lsb(),
            msb: raw.msb(),
            normalized: norm.normalized,
            semitones_offset: range.pitch_offset_semitones(norm.normalized),
        });
    }

    Ok(output)
}

#[cfg(test)]
mod tests;
