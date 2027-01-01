use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const POLY_AFTERTOUCH_STATUS_BASE: u8 = 0xA0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum CurveError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidPressure(u8),
    InvalidStatusByte(u8),
    InvalidDataByte(u8),
    NonFiniteValue(&'static str),
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidWindowOrder {
        deadzone: f64,
        ceiling: f64,
    },
    InvalidOutputBounds {
        output_min: f64,
        output_max: f64,
    },
    InvalidExponent(f64),
    InvalidLogBase(f64),
    InvalidSteepness(f64),
    InvalidGamma(f64),
    InsufficientCurvePoints(usize),
    NonMonotonicCurvePoints {
        index: usize,
        prev: f64,
        curr: f64,
    },
    InvalidCurveEndpoints {
        first_input: f64,
        last_input: f64,
    },
    InvalidAlpha {
        field: &'static str,
        value: f64,
    },
    InvalidHysteresisBand(f64),
    InvalidSlewRate(f64),
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道超出范围（0..=15）：{ch}")
            }
            Self::InvalidNote(note) => {
                write!(f, "MIDI 音符号超出范围（0..=127）：{note}")
            }
            Self::InvalidPressure(pressure) => {
                write!(f, "复音触后力度值超出范围（0..=127）：{pressure}")
            }
            Self::InvalidStatusByte(byte) => {
                write!(
                    f,
                    "无效的复音触后状态字节（应为 0xA0..=0xAF）：0x{byte:02X}"
                )
            }
            Self::InvalidDataByte(byte) => {
                write!(f, "无效的 MIDI 数据字节（应为 0..=127）：0x{byte:02X}")
            }
            Self::NonFiniteValue(field) => {
                write!(f, "字段 {field} 必须为有限浮点数")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段 {field} 超出允许范围 [{min}, {max}]：{value}")
            }
            Self::InvalidWindowOrder { deadzone, ceiling } => {
                write!(f, "死区阈值 {deadzone} 必须小于上限阈值 {ceiling}")
            }
            Self::InvalidOutputBounds {
                output_min,
                output_max,
            } => {
                write!(f, "输出下限 {output_min} 不得大于输出上限 {output_max}")
            }
            Self::InvalidExponent(value) => {
                write!(f, "指数曲线参数必须为大于 0 的有限数：{value}")
            }
            Self::InvalidLogBase(value) => {
                write!(f, "对数曲线底数必须为大于 1 的有限数：{value}")
            }
            Self::InvalidSteepness(value) => {
                write!(f, "S 曲线陡度必须为大于 0 的有限数：{value}")
            }
            Self::InvalidGamma(value) => {
                write!(f, "幂曲线伽马参数必须为大于 0 的有限数：{value}")
            }
            Self::InsufficientCurvePoints(count) => {
                write!(f, "分段线性曲线至少需要 2 个控制点，当前仅 {count} 个")
            }
            Self::NonMonotonicCurvePoints { index, prev, curr } => {
                write!(
                    f,
                    "分段线性曲线第 {index} 个控制点输入必须严格递增：前值 {prev}，当前 {curr}"
                )
            }
            Self::InvalidCurveEndpoints {
                first_input,
                last_input,
            } => {
                write!(
                    f,
                    "分段线性曲线首尾控制点输入必须为 0.0 与 1.0：首值 {first_input}，尾值 {last_input}"
                )
            }
            Self::InvalidAlpha { field, value } => {
                write!(f, "平滑系数 {field} 必须位于 (0.0, 1.0] 区间：{value}")
            }
            Self::InvalidHysteresisBand(value) => {
                write!(f, "滞后死带宽度必须位于 [0.0, 1.0) 区间：{value}")
            }
            Self::InvalidSlewRate(value) => {
                write!(f, "最大变化斜率限制必须位于 (0.0, 1.0] 区间：{value}")
            }
        }
    }
}

impl Error for CurveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub input: f64,
    pub output: f64,
}

impl CurvePoint {
    pub fn new(input: f64, output: f64) -> Self {
        Self { input, output }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AftertouchCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { base: f64 },
    SCurve { steepness: f64 },
    Power { gamma: f64 },
    ThresholdGate { threshold: f64 },
    PiecewiseLinear { points: Vec<CurvePoint> },
}

impl AftertouchCurve {
    pub fn validate(&self) -> Result<(), CurveError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || *exponent <= 0.0 {
                    return Err(CurveError::InvalidExponent(*exponent));
                }
                Ok(())
            }
            Self::Logarithmic { base } => {
                if !base.is_finite() || *base <= 1.0 {
                    return Err(CurveError::InvalidLogBase(*base));
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() || *steepness <= 0.0 {
                    return Err(CurveError::InvalidSteepness(*steepness));
                }
                Ok(())
            }
            Self::Power { gamma } => {
                if !gamma.is_finite() || *gamma <= 0.0 {
                    return Err(CurveError::InvalidGamma(*gamma));
                }
                Ok(())
            }
            Self::ThresholdGate { threshold } => ensure_unit_interval("threshold", *threshold),
            Self::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return Err(CurveError::InsufficientCurvePoints(points.len()));
                }
                let first = points[0];
                let last = points[points.len() - 1];
                ensure_unit_interval("points.input", first.input)?;
                ensure_unit_interval("points.output", first.output)?;
                if (first.input - 0.0).abs() > f64::EPSILON
                    || (last.input - 1.0).abs() > f64::EPSILON
                {
                    return Err(CurveError::InvalidCurveEndpoints {
                        first_input: first.input,
                        last_input: last.input,
                    });
                }
                for index in 1..points.len() {
                    let prev = points[index - 1];
                    let curr = points[index];
                    ensure_unit_interval("points.input", curr.input)?;
                    ensure_unit_interval("points.output", curr.output)?;
                    if curr.input <= prev.input {
                        return Err(CurveError::NonMonotonicCurvePoints {
                            index,
                            prev: prev.input,
                            curr: curr.input,
                        });
                    }
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, x: f64) -> Result<f64, CurveError> {
        self.validate()?;
        ensure_unit_interval("x", x)?;
        let y = match self {
            Self::Linear => x,
            Self::Exponential { exponent } => {
                if (exponent - 0.0).abs() <= f64::EPSILON {
                    x
                } else {
                    x.powf(*exponent)
                }
            }
            Self::Logarithmic { base } => {
                let denom = base.ln();
                if denom.abs() <= f64::EPSILON {
                    x
                } else {
                    (1.0 + x * (base - 1.0)).ln() / denom
                }
            }
            Self::SCurve { steepness } => {
                let k = *steepness;
                let low = sigmoid(-0.5 * k);
                let high = sigmoid(0.5 * k);
                let span = high - low;
                if span.abs() <= f64::EPSILON {
                    x
                } else {
                    (sigmoid((x - 0.5) * k) - low) / span
                }
            }
            Self::Power { gamma } => {
                if x <= 0.0 {
                    0.0
                } else if x >= 1.0 {
                    1.0
                } else {
                    x.powf(*gamma)
                }
            }
            Self::ThresholdGate { threshold } => {
                if x < *threshold {
                    0.0
                } else if (1.0 - threshold).abs() <= f64::EPSILON {
                    1.0
                } else {
                    (x - threshold) / (1.0 - threshold)
                }
            }
            Self::PiecewiseLinear { points } => interpolate_piecewise(points, x),
        };
        Ok(y.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveConfig {
    pub curve: AftertouchCurve,
    pub deadzone: f64,
    pub ceiling: f64,
    pub invert: bool,
    pub output_min: f64,
    pub output_max: f64,
}

impl Default for CurveConfig {
    fn default() -> Self {
        Self {
            curve: AftertouchCurve::Linear,
            deadzone: 0.0,
            ceiling: 1.0,
            invert: false,
            output_min: 0.0,
            output_max: 1.0,
        }
    }
}

impl CurveConfig {
    pub fn validate(&self) -> Result<(), CurveError> {
        self.curve.validate()?;
        ensure_unit_interval("deadzone", self.deadzone)?;
        ensure_unit_interval("ceiling", self.ceiling)?;
        if self.deadzone >= self.ceiling {
            return Err(CurveError::InvalidWindowOrder {
                deadzone: self.deadzone,
                ceiling: self.ceiling,
            });
        }
        ensure_unit_interval("output_min", self.output_min)?;
        ensure_unit_interval("output_max", self.output_max)?;
        if self.output_min > self.output_max {
            return Err(CurveError::InvalidOutputBounds {
                output_min: self.output_min,
                output_max: self.output_max,
            });
        }
        Ok(())
    }

    pub fn map_normalized(&self, raw: f64) -> Result<f64, CurveError> {
        self.validate()?;
        ensure_unit_interval("raw", raw)?;
        let windowed = if raw <= self.deadzone {
            0.0
        } else if raw >= self.ceiling {
            1.0
        } else {
            (raw - self.deadzone) / (self.ceiling - self.deadzone)
        };
        let shaped = self.curve.evaluate(windowed)?;
        let directed = if self.invert { 1.0 - shaped } else { shaped };
        let scaled = self.output_min + directed * (self.output_max - self.output_min);
        Ok(scaled.clamp(0.0, 1.0))
    }

    pub fn map_u7(&self, pressure: u8) -> Result<u8, CurveError> {
        if pressure > MAX_MIDI_DATA {
            return Err(CurveError::InvalidPressure(pressure));
        }
        let normalized = f64::from(pressure) / f64::from(MAX_MIDI_DATA);
        let mapped = self.map_normalized(normalized)?;
        Ok(unit_to_u7(mapped))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingConfig {
    pub attack_alpha: f64,
    pub release_alpha: f64,
    pub hysteresis_band: f64,
    pub max_slew_per_step: Option<f64>,
}

impl Default for SmoothingConfig {
    fn default() -> Self {
        Self {
            attack_alpha: 1.0,
            release_alpha: 1.0,
            hysteresis_band: 0.0,
            max_slew_per_step: None,
        }
    }
}

impl SmoothingConfig {
    pub fn validate(&self) -> Result<(), CurveError> {
        if !self.attack_alpha.is_finite() || self.attack_alpha <= 0.0 || self.attack_alpha > 1.0 {
            return Err(CurveError::InvalidAlpha {
                field: "attack_alpha",
                value: self.attack_alpha,
            });
        }
        if !self.release_alpha.is_finite() || self.release_alpha <= 0.0 || self.release_alpha > 1.0
        {
            return Err(CurveError::InvalidAlpha {
                field: "release_alpha",
                value: self.release_alpha,
            });
        }
        if !self.hysteresis_band.is_finite()
            || self.hysteresis_band < 0.0
            || self.hysteresis_band >= 1.0
        {
            return Err(CurveError::InvalidHysteresisBand(self.hysteresis_band));
        }
        if let Some(slew) = self.max_slew_per_step
            && (!slew.is_finite() || slew <= 0.0 || slew > 1.0)
        {
            return Err(CurveError::InvalidSlewRate(slew));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyAftertouchEvent {
    pub channel: u8,
    pub note: u8,
    pub pressure: u8,
}

impl PolyAftertouchEvent {
    pub fn new(channel: u8, note: u8, pressure: u8) -> Result<Self, CurveError> {
        validate_channel(channel)?;
        validate_note(note)?;
        if pressure > MAX_MIDI_DATA {
            return Err(CurveError::InvalidPressure(pressure));
        }
        Ok(Self {
            channel,
            note,
            pressure,
        })
    }

    pub fn to_status_bytes(self) -> Result<[u8; 3], CurveError> {
        validate_channel(self.channel)?;
        validate_note(self.note)?;
        if self.pressure > MAX_MIDI_DATA {
            return Err(CurveError::InvalidPressure(self.pressure));
        }
        Ok([
            POLY_AFTERTOUCH_STATUS_BASE | self.channel,
            self.note,
            self.pressure,
        ])
    }

    pub fn from_status_bytes(bytes: [u8; 3]) -> Result<Self, CurveError> {
        let status = bytes[0];
        if !(POLY_AFTERTOUCH_STATUS_BASE..=(POLY_AFTERTOUCH_STATUS_BASE | MAX_MIDI_CHANNEL))
            .contains(&status)
        {
            return Err(CurveError::InvalidStatusByte(status));
        }
        if bytes[1] > MAX_MIDI_DATA {
            return Err(CurveError::InvalidDataByte(bytes[1]));
        }
        if bytes[2] > MAX_MIDI_DATA {
            return Err(CurveError::InvalidDataByte(bytes[2]));
        }
        Ok(Self {
            channel: status & 0x0F,
            note: bytes[1],
            pressure: bytes[2],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteKey {
    pub channel: u8,
    pub note: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteSmoothState {
    pub raw_pressure: u8,
    pub mapped_target: f64,
    pub smoothed: f64,
    pub last_emitted: f64,
    pub last_emitted_u7: u8,
    pub update_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyAftertouchSample {
    pub channel: u8,
    pub note: u8,
    pub mapped_target: f64,
    pub smoothed: f64,
    pub output_u7: u8,
    pub emitted: bool,
}

#[derive(Debug, Clone)]
pub struct PolyAftertouchProcessor {
    curve: CurveConfig,
    smoothing: SmoothingConfig,
    notes: BTreeMap<NoteKey, NoteSmoothState>,
}

impl PolyAftertouchProcessor {
    pub fn new(curve: CurveConfig, smoothing: SmoothingConfig) -> Result<Self, CurveError> {
        curve.validate()?;
        smoothing.validate()?;
        Ok(Self {
            curve,
            smoothing,
            notes: BTreeMap::new(),
        })
    }

    pub fn curve_config(&self) -> &CurveConfig {
        &self.curve
    }

    pub fn smoothing_config(&self) -> &SmoothingConfig {
        &self.smoothing
    }

    pub fn process_event(
        &mut self,
        event: PolyAftertouchEvent,
    ) -> Result<PolyAftertouchSample, CurveError> {
        validate_channel(event.channel)?;
        validate_note(event.note)?;
        if event.pressure > MAX_MIDI_DATA {
            return Err(CurveError::InvalidPressure(event.pressure));
        }

        let raw_norm = f64::from(event.pressure) / f64::from(MAX_MIDI_DATA);
        let mapped_target = self.curve.map_normalized(raw_norm)?;
        let key = NoteKey {
            channel: event.channel,
            note: event.note,
        };

        let sample = match self.notes.get_mut(&key) {
            None => {
                let output_u7 = unit_to_u7(mapped_target);
                let state = NoteSmoothState {
                    raw_pressure: event.pressure,
                    mapped_target,
                    smoothed: mapped_target,
                    last_emitted: mapped_target,
                    last_emitted_u7: output_u7,
                    update_count: 1,
                };
                self.notes.insert(key, state);
                PolyAftertouchSample {
                    channel: event.channel,
                    note: event.note,
                    mapped_target,
                    smoothed: mapped_target,
                    output_u7,
                    emitted: true,
                }
            }
            Some(state) => {
                let alpha = if mapped_target >= state.smoothed {
                    self.smoothing.attack_alpha
                } else {
                    self.smoothing.release_alpha
                };
                let mut next = state.smoothed + alpha * (mapped_target - state.smoothed);
                if let Some(max_slew) = self.smoothing.max_slew_per_step {
                    let delta = next - state.smoothed;
                    if delta > max_slew {
                        next = state.smoothed + max_slew;
                    } else if delta < -max_slew {
                        next = state.smoothed - max_slew;
                    }
                }
                next = next.clamp(0.0, 1.0);
                let delta_from_emitted = (next - state.last_emitted).abs();
                let is_endpoint = mapped_target <= f64::EPSILON
                    || (mapped_target - 1.0).abs() <= f64::EPSILON
                    || next <= f64::EPSILON
                    || (next - 1.0).abs() <= f64::EPSILON;
                let emitted = delta_from_emitted >= self.smoothing.hysteresis_band
                    || (is_endpoint && unit_to_u7(next) != state.last_emitted_u7);

                let output_u7 = if emitted {
                    let quantized = unit_to_u7(next);
                    state.last_emitted = next;
                    state.last_emitted_u7 = quantized;
                    quantized
                } else {
                    state.last_emitted_u7
                };

                state.raw_pressure = event.pressure;
                state.mapped_target = mapped_target;
                state.smoothed = next;
                state.update_count = state.update_count.saturating_add(1);

                PolyAftertouchSample {
                    channel: event.channel,
                    note: event.note,
                    mapped_target,
                    smoothed: next,
                    output_u7,
                    emitted,
                }
            }
        };

        Ok(sample)
    }

    pub fn process_batch(
        &mut self,
        events: &[PolyAftertouchEvent],
    ) -> Result<Vec<PolyAftertouchSample>, CurveError> {
        let mut results = Vec::with_capacity(events.len());
        for event in events {
            results.push(self.process_event(*event)?);
        }
        Ok(results)
    }

    pub fn note_state(
        &self,
        channel: u8,
        note: u8,
    ) -> Result<Option<&NoteSmoothState>, CurveError> {
        validate_channel(channel)?;
        validate_note(note)?;
        Ok(self.notes.get(&NoteKey { channel, note }))
    }

    pub fn active_note_count(&self) -> usize {
        self.notes.len()
    }

    pub fn reset_note(&mut self, channel: u8, note: u8) -> Result<bool, CurveError> {
        validate_channel(channel)?;
        validate_note(note)?;
        Ok(self.notes.remove(&NoteKey { channel, note }).is_some())
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<usize, CurveError> {
        validate_channel(channel)?;
        let before = self.notes.len();
        self.notes.retain(|key, _| key.channel != channel);
        Ok(before - self.notes.len())
    }

    pub fn reset_all(&mut self) {
        self.notes.clear();
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (key, state) in &self.notes {
            hash = fnv_mix_bytes(hash, &[key.channel, key.note, state.raw_pressure]);
            hash = fnv_mix_bytes(hash, &state.mapped_target.to_bits().to_le_bytes());
            hash = fnv_mix_bytes(hash, &state.smoothed.to_bits().to_le_bytes());
            hash = fnv_mix_bytes(hash, &state.last_emitted.to_bits().to_le_bytes());
            hash = fnv_mix_bytes(hash, &[state.last_emitted_u7]);
            hash = fnv_mix_bytes(hash, &state.update_count.to_le_bytes());
        }
        hash
    }
}

fn ensure_unit_interval(field: &'static str, value: f64) -> Result<(), CurveError> {
    if !value.is_finite() {
        return Err(CurveError::NonFiniteValue(field));
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(CurveError::OutOfRange {
            field,
            value,
            min: 0.0,
            max: 1.0,
        });
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), CurveError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(CurveError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), CurveError> {
    if note > MAX_MIDI_DATA {
        return Err(CurveError::InvalidNote(note));
    }
    Ok(())
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn unit_to_u7(value: f64) -> u8 {
    let clamped = value.clamp(0.0, 1.0);
    (clamped * f64::from(MAX_MIDI_DATA)).round() as u8
}

fn interpolate_piecewise(points: &[CurvePoint], x: f64) -> f64 {
    for index in 1..points.len() {
        let prev = points[index - 1];
        let curr = points[index];
        if x <= curr.input {
            let span = curr.input - prev.input;
            if span <= f64::EPSILON {
                return curr.output;
            }
            let t = (x - prev.input) / span;
            return prev.output + t * (curr.output - prev.output);
        }
    }
    points[points.len() - 1].output
}

fn fnv_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
