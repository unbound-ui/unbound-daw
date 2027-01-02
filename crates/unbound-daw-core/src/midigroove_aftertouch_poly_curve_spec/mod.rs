use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_HYSTERESIS: u8 = 32;
const MAX_MIN_EMIT_DELTA: u8 = 32;
const MIN_EXPONENT: f64 = 0.1;
const MAX_EXPONENT: f64 = 10.0;
const MIN_SENSITIVITY: f64 = 0.1;
const MAX_SENSITIVITY: f64 = 4.0;
const EPSILON: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub enum AftertouchCurveError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidPressure { pressure: u8 },
    InvalidDeadZone { lower: u8, upper: u8 },
    InvalidExponent { value: f64 },
    InvalidSteps { steps: u8 },
    InvalidSmoothingAlpha { value: f64 },
    InvalidHysteresis { value: u8 },
    InvalidSensitivity { value: f64 },
    InvalidOutputRange { min_out: u8, max_out: u8 },
    EmptyControlPoints,
    ControlPointsNotMonotonic,
    ControlPointOutOfRange { input: u8, output: u8 },
    InvalidMinEmitDelta { delta: u8 },
    InvalidMinEmitIntervalTicks { ticks: u64 },
}

impl fmt::Display for AftertouchCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出范围（0..=15）：{channel}")
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音符超出范围（0..=127）：{note}")
            }
            Self::InvalidPressure { pressure } => {
                write!(f, "触后压力值超出范围（0..=127）：{pressure}")
            }
            Self::InvalidDeadZone { lower, upper } => {
                write!(
                    f,
                    "死区阈值无效：下限 {lower} 必须小于上限 {upper} 且上限不超过 127"
                )
            }
            Self::InvalidExponent { value } => {
                write!(
                    f,
                    "曲线指数无效：必须为有限正数且在 0.1..=10.0 范围内，实际为 {value}"
                )
            }
            Self::InvalidSteps { steps } => {
                write!(f, "阶梯数量无效：必须在 2..=128 范围内，实际为 {steps}")
            }
            Self::InvalidSmoothingAlpha { value } => {
                write!(
                    f,
                    "平滑系数无效：必须为有限数值且在 0.0..=1.0 范围内，实际为 {value}"
                )
            }
            Self::InvalidHysteresis { value } => {
                write!(f, "迟滞阈值无效：必须不超过 32，实际为 {value}")
            }
            Self::InvalidSensitivity { value } => {
                write!(
                    f,
                    "灵敏度增益无效：必须为有限正数且在 0.1..=4.0 范围内，实际为 {value}"
                )
            }
            Self::InvalidOutputRange { min_out, max_out } => {
                write!(
                    f,
                    "输出范围无效：最小值 {min_out} 必须小于等于最大值 {max_out} 且最大值不超过 127"
                )
            }
            Self::EmptyControlPoints => write!(f, "分段曲线控制点不能为空"),
            Self::ControlPointsNotMonotonic => {
                write!(f, "分段曲线控制点输入值必须严格递增")
            }
            Self::ControlPointOutOfRange { input, output } => {
                write!(f, "分段曲线控制点超出范围（0..=127）：({input}, {output})")
            }
            Self::InvalidMinEmitDelta { delta } => {
                write!(f, "最小发送变化量无效：必须不超过 32，实际为 {delta}")
            }
            Self::InvalidMinEmitIntervalTicks { ticks } => {
                write!(f, "最小发送间隔无效：必须大于 0，实际为 {ticks}")
            }
        }
    }
}

impl Error for AftertouchCurveError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CurveShape {
    Linear,
    Exponential(f64),
    Logarithmic(f64),
    SCurve(f64),
    Stepped(u8),
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), AftertouchCurveError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential(exp) | Self::Logarithmic(exp) | Self::SCurve(exp) => {
                if !exp.is_finite() || !(MIN_EXPONENT..=MAX_EXPONENT).contains(&exp) {
                    return Err(AftertouchCurveError::InvalidExponent { value: exp });
                }
                Ok(())
            }
            Self::Stepped(steps) => {
                if !(2..=128).contains(&steps) {
                    return Err(AftertouchCurveError::InvalidSteps { steps });
                }
                Ok(())
            }
        }
    }

    pub fn apply(&self, x: f64) -> Result<f64, AftertouchCurveError> {
        self.validate()?;
        let t = x.clamp(0.0, 1.0);
        let y = match *self {
            Self::Linear => t,
            Self::Exponential(exp) => t.powf(exp),
            Self::Logarithmic(exp) => 1.0 - (1.0 - t).powf(exp),
            Self::SCurve(exp) => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let a = t.powf(exp);
                    let b = (1.0 - t).powf(exp);
                    a / (a + b)
                }
            }
            Self::Stepped(steps) => {
                let levels = f64::from(steps.saturating_sub(1));
                ((t * levels).round() / levels).clamp(0.0, 1.0)
            }
        };
        Ok(y.clamp(0.0, 1.0))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ControlPoint {
    pub input: u8,
    pub output: u8,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct DeadZoneConfig {
    pub lower: u8,
    pub upper: u8,
    pub hysteresis: u8,
}

impl DeadZoneConfig {
    pub fn full_range() -> Self {
        Self {
            lower: 0,
            upper: MAX_MIDI_VALUE,
            hysteresis: 0,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchCurveError> {
        if self.lower >= self.upper || self.upper > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidDeadZone {
                lower: self.lower,
                upper: self.upper,
            });
        }
        if self.hysteresis > MAX_HYSTERESIS {
            return Err(AftertouchCurveError::InvalidHysteresis {
                value: self.hysteresis,
            });
        }
        Ok(())
    }

    pub fn remap_normalized(&self, raw_pressure: u8) -> Result<f64, AftertouchCurveError> {
        self.validate()?;
        if raw_pressure > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidPressure {
                pressure: raw_pressure,
            });
        }
        if raw_pressure <= self.lower {
            return Ok(0.0);
        }
        if raw_pressure >= self.upper {
            return Ok(1.0);
        }
        let span = f64::from(self.upper.saturating_sub(self.lower));
        Ok((f64::from(raw_pressure.saturating_sub(self.lower)) / span).clamp(0.0, 1.0))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct OutputRange {
    pub min_out: u8,
    pub max_out: u8,
}

impl OutputRange {
    pub fn full_range() -> Self {
        Self {
            min_out: 0,
            max_out: MAX_MIDI_VALUE,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchCurveError> {
        if self.min_out > self.max_out || self.max_out > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidOutputRange {
                min_out: self.min_out,
                max_out: self.max_out,
            });
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CurveProfile {
    pub shape: CurveShape,
    pub dead_zone: DeadZoneConfig,
    pub output_range: OutputRange,
    pub sensitivity: f64,
    pub invert: bool,
    pub clamp_below_lower_to_zero: bool,
}

impl CurveProfile {
    pub fn default_linear() -> Self {
        Self {
            shape: CurveShape::Linear,
            dead_zone: DeadZoneConfig::full_range(),
            output_range: OutputRange::full_range(),
            sensitivity: 1.0,
            invert: false,
            clamp_below_lower_to_zero: true,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchCurveError> {
        self.shape.validate()?;
        self.dead_zone.validate()?;
        self.output_range.validate()?;
        if !self.sensitivity.is_finite()
            || !(MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&self.sensitivity)
        {
            return Err(AftertouchCurveError::InvalidSensitivity {
                value: self.sensitivity,
            });
        }
        Ok(())
    }

    pub fn evaluate_normalized(&self, raw_pressure: u8) -> Result<f64, AftertouchCurveError> {
        self.validate()?;
        if raw_pressure > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidPressure {
                pressure: raw_pressure,
            });
        }
        let remapped = self.dead_zone.remap_normalized(raw_pressure)?;
        let gained = (remapped * self.sensitivity).clamp(0.0, 1.0);
        let shaped = self.shape.apply(gained)?;
        let final_norm = if self.invert { 1.0 - shaped } else { shaped };
        Ok(final_norm.clamp(0.0, 1.0))
    }

    pub fn evaluate_u7(&self, raw_pressure: u8) -> Result<u8, AftertouchCurveError> {
        self.validate()?;
        if raw_pressure > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidPressure {
                pressure: raw_pressure,
            });
        }
        if self.clamp_below_lower_to_zero && !self.invert && raw_pressure <= self.dead_zone.lower {
            return Ok(0);
        }
        let norm = self.evaluate_normalized(raw_pressure)?;
        let min_f = f64::from(self.output_range.min_out);
        let span = f64::from(
            self.output_range
                .max_out
                .saturating_sub(self.output_range.min_out),
        );
        let scaled = (min_f + norm * span)
            .round()
            .clamp(0.0, f64::from(MAX_MIDI_VALUE));
        Ok(scaled as u8)
    }

    pub fn build_lut(&self) -> Result<[u8; 128], AftertouchCurveError> {
        self.validate()?;
        let mut lut = [0u8; 128];
        for (i, slot) in lut.iter_mut().enumerate() {
            *slot = self.evaluate_u7(i as u8)?;
        }
        Ok(lut)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PiecewiseCurve {
    points: Vec<ControlPoint>,
}

impl PiecewiseCurve {
    pub fn new(points: Vec<ControlPoint>) -> Result<Self, AftertouchCurveError> {
        if points.is_empty() {
            return Err(AftertouchCurveError::EmptyControlPoints);
        }
        let mut prev_input: Option<u8> = None;
        for pt in &points {
            if pt.input > MAX_MIDI_VALUE || pt.output > MAX_MIDI_VALUE {
                return Err(AftertouchCurveError::ControlPointOutOfRange {
                    input: pt.input,
                    output: pt.output,
                });
            }
            if let Some(prev) = prev_input
                && pt.input <= prev
            {
                return Err(AftertouchCurveError::ControlPointsNotMonotonic);
            }
            prev_input = Some(pt.input);
        }
        Ok(Self { points })
    }

    pub fn points(&self) -> &[ControlPoint] {
        &self.points
    }

    pub fn evaluate_normalized(&self, raw_pressure: u8) -> Result<f64, AftertouchCurveError> {
        let value = self.evaluate_u7(raw_pressure)?;
        Ok((f64::from(value) / f64::from(MAX_MIDI_VALUE)).clamp(0.0, 1.0))
    }

    pub fn evaluate_u7(&self, raw_pressure: u8) -> Result<u8, AftertouchCurveError> {
        if raw_pressure > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidPressure {
                pressure: raw_pressure,
            });
        }
        let first = match self.points.first() {
            Some(pt) => *pt,
            None => return Err(AftertouchCurveError::EmptyControlPoints),
        };
        if raw_pressure <= first.input {
            return Ok(first.output);
        }
        let last = match self.points.last() {
            Some(pt) => *pt,
            None => return Err(AftertouchCurveError::EmptyControlPoints),
        };
        if raw_pressure >= last.input {
            return Ok(last.output);
        }
        for pair in self.points.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if raw_pressure >= left.input && raw_pressure <= right.input {
                let dx = f64::from(right.input.saturating_sub(left.input));
                if dx <= EPSILON {
                    return Ok(right.output);
                }
                let t = f64::from(raw_pressure.saturating_sub(left.input)) / dx;
                let ly = f64::from(left.output);
                let ry = f64::from(right.output);
                let interpolated = (ly + t * (ry - ly))
                    .round()
                    .clamp(0.0, f64::from(MAX_MIDI_VALUE));
                return Ok(interpolated as u8);
            }
        }
        Ok(last.output)
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct NoteKey {
    pub channel: u8,
    pub note: u8,
}

impl NoteKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, AftertouchCurveError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(AftertouchCurveError::InvalidChannel { channel });
        }
        if note > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidNote { note });
        }
        Ok(Self { channel, note })
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PolyAftertouchSample {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub raw_pressure: u8,
}

impl PolyAftertouchSample {
    pub fn validate(&self) -> Result<NoteKey, AftertouchCurveError> {
        let key = NoteKey::new(self.channel, self.note)?;
        if self.raw_pressure > MAX_MIDI_VALUE {
            return Err(AftertouchCurveError::InvalidPressure {
                pressure: self.raw_pressure,
            });
        }
        Ok(key)
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct FilteredEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub mapped_pressure: u8,
    pub suppressed_by_dead_zone: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct VoiceFilterState {
    pub last_raw: u8,
    pub last_emitted: u8,
    pub smoothed: f64,
    pub last_emit_tick: Option<u64>,
    pub in_dead_zone: bool,
    pub emitted_count: u64,
    pub suppressed_count: u64,
}

impl VoiceFilterState {
    fn initial() -> Self {
        Self {
            last_raw: 0,
            last_emitted: 0,
            smoothed: 0.0,
            last_emit_tick: None,
            in_dead_zone: true,
            emitted_count: 0,
            suppressed_count: 0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FilterConfig {
    pub smoothing_alpha: f64,
    pub min_emit_delta: u8,
    pub min_emit_interval_ticks: u64,
    pub enable_hysteresis: bool,
}

impl FilterConfig {
    pub fn transparent() -> Self {
        Self {
            smoothing_alpha: 1.0,
            min_emit_delta: 0,
            min_emit_interval_ticks: 1,
            enable_hysteresis: false,
        }
    }

    pub fn validate(&self) -> Result<(), AftertouchCurveError> {
        if !self.smoothing_alpha.is_finite() || !(0.0..=1.0).contains(&self.smoothing_alpha) {
            return Err(AftertouchCurveError::InvalidSmoothingAlpha {
                value: self.smoothing_alpha,
            });
        }
        if self.min_emit_delta > MAX_MIN_EMIT_DELTA {
            return Err(AftertouchCurveError::InvalidMinEmitDelta {
                delta: self.min_emit_delta,
            });
        }
        if self.min_emit_interval_ticks == 0 {
            return Err(AftertouchCurveError::InvalidMinEmitIntervalTicks {
                ticks: self.min_emit_interval_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct PolyAftertouchFilterBank {
    default_profile: CurveProfile,
    filter_config: FilterConfig,
    note_profiles: BTreeMap<NoteKey, CurveProfile>,
    states: BTreeMap<NoteKey, VoiceFilterState>,
    active_notes: BTreeSet<NoteKey>,
    total_emitted: u64,
    total_suppressed: u64,
}

impl PolyAftertouchFilterBank {
    pub fn new(
        default_profile: CurveProfile,
        filter_config: FilterConfig,
    ) -> Result<Self, AftertouchCurveError> {
        default_profile.validate()?;
        filter_config.validate()?;
        Ok(Self {
            default_profile,
            filter_config,
            note_profiles: BTreeMap::new(),
            states: BTreeMap::new(),
            active_notes: BTreeSet::new(),
            total_emitted: 0,
            total_suppressed: 0,
        })
    }

    pub fn set_note_profile(
        &mut self,
        key: NoteKey,
        profile: CurveProfile,
    ) -> Result<(), AftertouchCurveError> {
        let valid_key = NoteKey::new(key.channel, key.note)?;
        profile.validate()?;
        self.note_profiles.insert(valid_key, profile);
        Ok(())
    }

    pub fn clear_note_profile(&mut self, key: NoteKey) {
        self.note_profiles.remove(&key);
    }

    pub fn reset_note(&mut self, key: NoteKey) {
        self.states.remove(&key);
        self.active_notes.remove(&key);
    }

    pub fn reset_all(&mut self) {
        self.states.clear();
        self.active_notes.clear();
        self.total_emitted = 0;
        self.total_suppressed = 0;
    }

    pub fn active_notes(&self) -> &BTreeSet<NoteKey> {
        &self.active_notes
    }

    pub fn voice_state(&self, key: NoteKey) -> Option<&VoiceFilterState> {
        self.states.get(&key)
    }

    pub fn total_emitted(&self) -> u64 {
        self.total_emitted
    }

    pub fn total_suppressed(&self) -> u64 {
        self.total_suppressed
    }

    pub fn process_sample(
        &mut self,
        sample: PolyAftertouchSample,
    ) -> Result<Option<FilteredEvent>, AftertouchCurveError> {
        let key = sample.validate()?;
        let profile = self
            .note_profiles
            .get(&key)
            .copied()
            .unwrap_or(self.default_profile);
        let mapped = profile.evaluate_u7(sample.raw_pressure)?;
        let state = self
            .states
            .entry(key)
            .or_insert_with(VoiceFilterState::initial);

        let enter_threshold = profile.dead_zone.lower;
        let exit_threshold = if self.filter_config.enable_hysteresis {
            profile
                .dead_zone
                .lower
                .saturating_add(profile.dead_zone.hysteresis)
                .min(profile.dead_zone.upper)
        } else {
            enter_threshold
        };

        let in_dead_zone = if state.in_dead_zone {
            sample.raw_pressure <= exit_threshold
        } else {
            sample.raw_pressure <= enter_threshold
        };

        state.last_raw = sample.raw_pressure;
        state.in_dead_zone = in_dead_zone;

        let target_value = if in_dead_zone && profile.clamp_below_lower_to_zero && !profile.invert {
            0.0
        } else {
            f64::from(mapped)
        };

        let alpha = self.filter_config.smoothing_alpha;
        let next_smoothed = if state.last_emit_tick.is_none() {
            target_value
        } else {
            alpha * target_value + (1.0 - alpha) * state.smoothed
        };
        state.smoothed = next_smoothed;
        let rounded_pressure = next_smoothed.round().clamp(0.0, f64::from(MAX_MIDI_VALUE)) as u8;

        if let Some(last_tick) = state.last_emit_tick {
            let elapsed = sample.tick.saturating_sub(last_tick);
            if elapsed < self.filter_config.min_emit_interval_ticks {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.total_suppressed = self.total_suppressed.saturating_add(1);
                return Ok(None);
            }
            let delta = rounded_pressure.abs_diff(state.last_emitted);
            if delta < self.filter_config.min_emit_delta
                && !(in_dead_zone && state.last_emitted != 0)
            {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.total_suppressed = self.total_suppressed.saturating_add(1);
                return Ok(None);
            }
        }

        if in_dead_zone && rounded_pressure == 0 {
            if state.last_emitted == 0 && state.last_emit_tick.is_some() {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                self.total_suppressed = self.total_suppressed.saturating_add(1);
                return Ok(None);
            }
            self.active_notes.remove(&key);
        } else {
            self.active_notes.insert(key);
        }

        state.last_emitted = rounded_pressure;
        state.last_emit_tick = Some(sample.tick);
        state.emitted_count = state.emitted_count.saturating_add(1);
        self.total_emitted = self.total_emitted.saturating_add(1);

        Ok(Some(FilteredEvent {
            tick: sample.tick,
            channel: key.channel,
            note: key.note,
            mapped_pressure: rounded_pressure,
            suppressed_by_dead_zone: in_dead_zone && rounded_pressure == 0,
        }))
    }

    pub fn process_batch(
        &mut self,
        samples: &[PolyAftertouchSample],
    ) -> Result<Vec<FilteredEvent>, AftertouchCurveError> {
        let mut events = Vec::new();
        for sample in samples {
            if let Some(event) = self.process_sample(*sample)? {
                events.push(event);
            }
        }
        Ok(events)
    }

    pub fn release_note(
        &mut self,
        key: NoteKey,
        tick: u64,
    ) -> Result<Option<FilteredEvent>, AftertouchCurveError> {
        let valid_key = NoteKey::new(key.channel, key.note)?;
        let had_active = self.active_notes.remove(&valid_key);
        let state = self
            .states
            .entry(valid_key)
            .or_insert_with(VoiceFilterState::initial);
        state.last_raw = 0;
        state.smoothed = 0.0;
        state.in_dead_zone = true;
        if !had_active && state.last_emitted == 0 {
            return Ok(None);
        }
        state.last_emitted = 0;
        state.last_emit_tick = Some(tick);
        state.emitted_count = state.emitted_count.saturating_add(1);
        self.total_emitted = self.total_emitted.saturating_add(1);
        Ok(Some(FilteredEvent {
            tick,
            channel: valid_key.channel,
            note: valid_key.note,
            mapped_pressure: 0,
            suppressed_by_dead_zone: true,
        }))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct CurveDiagnostics {
    pub min_output: u8,
    pub max_output: u8,
    pub zero_region_end: u8,
    pub saturation_start: u8,
    pub monotonic: bool,
}

pub fn analyze_profile(profile: &CurveProfile) -> Result<CurveDiagnostics, AftertouchCurveError> {
    let lut = profile.build_lut()?;
    let mut min_output = MAX_MIDI_VALUE;
    let mut max_output = 0u8;
    let mut monotonic = true;
    for i in 0..lut.len() {
        let val = lut[i];
        if val < min_output {
            min_output = val;
        }
        if val > max_output {
            max_output = val;
        }
        if i > 0 && val < lut[i - 1] {
            monotonic = false;
        }
    }
    let mut zero_region_end = 0u8;
    for (i, &val) in lut.iter().enumerate() {
        if val == 0 {
            zero_region_end = i as u8;
        } else {
            break;
        }
    }
    let mut saturation_start = MAX_MIDI_VALUE;
    for (i, &val) in lut.iter().enumerate() {
        if val >= max_output {
            saturation_start = i as u8;
            break;
        }
    }
    Ok(CurveDiagnostics {
        min_output,
        max_output,
        zero_region_end,
        saturation_start,
        monotonic,
    })
}

#[cfg(test)]
mod tests;
