use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_RATIO: f64 = 0.05;
const MAX_RATIO: f64 = 32.0;
const MAX_KNEE_WIDTH: f64 = 64.0;
const MAX_CURVE_TENSION: f64 = 1.0;
const MAX_MAKEUP_GAIN: f64 = 127.0;
const MAX_JITTER_AMOUNT: u8 = 63;
const MAX_PRESETS: usize = 32;
const MAX_BATCH_EVENTS: usize = 65_536;
const LOOKUP_SIZE: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityCurveMode {
    Linear,
    Compressor,
    Expander,
    Limiter,
    SoftKnee,
    Gate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityClampPolicy {
    Clamp,
    DropBelowFloor,
    PassThroughNoteOff,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityCurveError {
    InvalidVelocityRange { min_out: u8, max_out: u8 },
    InvalidThreshold { threshold: u8 },
    InvalidRatio { ratio: f64 },
    InvalidKneeWidth { knee_width: f64 },
    InvalidTension { tension: f64 },
    InvalidMakeupGain { makeup_gain: f64 },
    InvalidJitterAmount { jitter_amount: u8 },
    InvalidBatchLimit { count: usize, max: usize },
    PresetNotFound { name: String },
    PresetAlreadyExists { name: String },
    PresetBankFull { max: usize },
    EmptyPresetName,
    NonFiniteParameter { field: &'static str },
}

impl fmt::Display for VelocityCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVelocityRange { min_out, max_out } => {
                write!(
                    f,
                    "力度输出范围无效：下界 {min_out} 与上界 {max_out} 必须位于 1..=127 且下界不大于上界"
                )
            }
            Self::InvalidThreshold { threshold } => {
                write!(f, "阈值无效：{threshold}，有效范围为 1..=127")
            }
            Self::InvalidRatio { ratio } => {
                write!(f, "压缩/扩展比例无效：{ratio}，有效范围为 0.05..=32.0")
            }
            Self::InvalidKneeWidth { knee_width } => {
                write!(f, "软拐点宽度无效：{knee_width}，有效范围为 0.0..=64.0")
            }
            Self::InvalidTension { tension } => {
                write!(f, "曲线张力无效：{tension}，有效范围为 -1.0..=1.0")
            }
            Self::InvalidMakeupGain { makeup_gain } => {
                write!(f, "补偿增益无效：{makeup_gain}，有效范围为 -127.0..=127.0")
            }
            Self::InvalidJitterAmount { jitter_amount } => {
                write!(f, "随机抖动幅度无效：{jitter_amount}，有效范围为 0..=63")
            }
            Self::InvalidBatchLimit { count, max } => {
                write!(f, "批处理事件数量超限：{count} > {max}")
            }
            Self::PresetNotFound { name } => {
                write!(f, "未找到力度曲线预设：{name}")
            }
            Self::PresetAlreadyExists { name } => {
                write!(f, "力度曲线预设已存在：{name}")
            }
            Self::PresetBankFull { max } => {
                write!(f, "力度曲线预设库已满：上限 {max}")
            }
            Self::EmptyPresetName => write!(f, "预设名称不能为空"),
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 必须为有限数值")
            }
        }
    }
}

impl Error for VelocityCurveError {}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveParams {
    pub mode: VelocityCurveMode,
    pub threshold: u8,
    pub ratio: f64,
    pub knee_width: f64,
    pub tension: f64,
    pub makeup_gain: f64,
    pub min_out: u8,
    pub max_out: u8,
    pub jitter_amount: u8,
    pub seed: u64,
    pub rounding: VelocityRoundingMode,
    pub clamp_policy: VelocityClampPolicy,
    pub bypass: bool,
}

impl Default for VelocityCurveParams {
    fn default() -> Self {
        Self::default_neutral()
    }
}

impl VelocityCurveParams {
    pub fn default_neutral() -> Self {
        Self {
            mode: VelocityCurveMode::Linear,
            threshold: 64,
            ratio: 1.0,
            knee_width: 0.0,
            tension: 0.0,
            makeup_gain: 0.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: MAX_MIDI_VELOCITY,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
            bypass: false,
        }
    }

    pub fn default_compressor() -> Self {
        Self {
            mode: VelocityCurveMode::Compressor,
            threshold: 80,
            ratio: 4.0,
            knee_width: 0.0,
            tension: 0.0,
            makeup_gain: 8.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: MAX_MIDI_VELOCITY,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
            bypass: false,
        }
    }

    pub fn default_expander() -> Self {
        Self {
            mode: VelocityCurveMode::Expander,
            threshold: 64,
            ratio: 2.0,
            knee_width: 0.0,
            tension: 0.15,
            makeup_gain: 0.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: MAX_MIDI_VELOCITY,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
            bypass: false,
        }
    }

    pub fn default_limiter() -> Self {
        Self {
            mode: VelocityCurveMode::Limiter,
            threshold: 100,
            ratio: MAX_RATIO,
            knee_width: 0.0,
            tension: 0.0,
            makeup_gain: 0.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: 100,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
            bypass: false,
        }
    }

    pub fn default_soft_knee() -> Self {
        Self {
            mode: VelocityCurveMode::SoftKnee,
            threshold: 76,
            ratio: 3.0,
            knee_width: 24.0,
            tension: 0.0,
            makeup_gain: 4.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: MAX_MIDI_VELOCITY,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
            bypass: false,
        }
    }

    pub fn default_gate() -> Self {
        Self {
            mode: VelocityCurveMode::Gate,
            threshold: 24,
            ratio: 1.0,
            knee_width: 0.0,
            tension: 0.0,
            makeup_gain: 0.0,
            min_out: MIN_MIDI_VELOCITY,
            max_out: MAX_MIDI_VELOCITY,
            jitter_amount: 0,
            seed: 0,
            rounding: VelocityRoundingMode::Nearest,
            clamp_policy: VelocityClampPolicy::DropBelowFloor,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), VelocityCurveError> {
        if self.threshold < MIN_MIDI_VELOCITY || self.threshold > MAX_MIDI_VELOCITY {
            return Err(VelocityCurveError::InvalidThreshold {
                threshold: self.threshold,
            });
        }
        if !self.ratio.is_finite() {
            return Err(VelocityCurveError::NonFiniteParameter { field: "ratio" });
        }
        if self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(VelocityCurveError::InvalidRatio { ratio: self.ratio });
        }
        if !self.knee_width.is_finite() {
            return Err(VelocityCurveError::NonFiniteParameter {
                field: "knee_width",
            });
        }
        if self.knee_width < 0.0 || self.knee_width > MAX_KNEE_WIDTH {
            return Err(VelocityCurveError::InvalidKneeWidth {
                knee_width: self.knee_width,
            });
        }
        if !self.tension.is_finite() {
            return Err(VelocityCurveError::NonFiniteParameter { field: "tension" });
        }
        if self.tension < -MAX_CURVE_TENSION || self.tension > MAX_CURVE_TENSION {
            return Err(VelocityCurveError::InvalidTension {
                tension: self.tension,
            });
        }
        if !self.makeup_gain.is_finite() {
            return Err(VelocityCurveError::NonFiniteParameter {
                field: "makeup_gain",
            });
        }
        if self.makeup_gain < -MAX_MAKEUP_GAIN || self.makeup_gain > MAX_MAKEUP_GAIN {
            return Err(VelocityCurveError::InvalidMakeupGain {
                makeup_gain: self.makeup_gain,
            });
        }
        if self.min_out < MIN_MIDI_VELOCITY
            || self.max_out > MAX_MIDI_VELOCITY
            || self.min_out > self.max_out
        {
            return Err(VelocityCurveError::InvalidVelocityRange {
                min_out: self.min_out,
                max_out: self.max_out,
            });
        }
        if self.jitter_amount > MAX_JITTER_AMOUNT {
            return Err(VelocityCurveError::InvalidJitterAmount {
                jitter_amount: self.jitter_amount,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityNoteEvent {
    pub note_id: u64,
    pub note_number: u8,
    pub velocity: u8,
    pub step_index: u32,
    pub channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityMappingResult {
    pub input_velocity: u8,
    pub output_velocity: u8,
    pub dropped: bool,
    pub clamped_low: bool,
    pub clamped_high: bool,
    pub jitter_delta: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityCurveLut {
    table: [u8; LOOKUP_SIZE],
}

impl VelocityCurveLut {
    pub fn build(params: &VelocityCurveParams) -> Result<Self, VelocityCurveError> {
        params.validate()?;
        let mut table = [0_u8; LOOKUP_SIZE];
        let mut idx = 1_usize;
        while idx < LOOKUP_SIZE {
            let mut det_params = params.clone();
            det_params.jitter_amount = 0;
            let mapped = map_velocity_core(&det_params, idx as u8, 0)?;
            table[idx] = mapped.output_velocity;
            idx += 1;
        }
        Ok(Self { table })
    }

    pub fn lookup(&self, velocity: u8) -> u8 {
        let clamped = velocity.min(MAX_MIDI_VELOCITY);
        self.table[clamped as usize]
    }

    pub fn as_slice(&self) -> &[u8; LOOKUP_SIZE] {
        &self.table
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveStats {
    pub processed_count: usize,
    pub dropped_count: usize,
    pub clamped_low_count: usize,
    pub clamped_high_count: usize,
    pub min_output: u8,
    pub max_output: u8,
    pub mean_output: f64,
    pub total_jitter_abs: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityScaleReport {
    pub results: Vec<VelocityMappingResult>,
    pub stats: VelocityCurveStats,
    pub changed_notes: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurvePresetBank {
    presets: BTreeMap<String, VelocityCurveParams>,
}

impl Default for VelocityCurvePresetBank {
    fn default() -> Self {
        Self::with_factory_presets()
    }
}

impl VelocityCurvePresetBank {
    pub fn with_factory_presets() -> Self {
        let mut presets = BTreeMap::new();
        presets.insert(
            "neutral".to_string(),
            VelocityCurveParams::default_neutral(),
        );
        presets.insert(
            "gentle_compress".to_string(),
            VelocityCurveParams::default_compressor(),
        );
        presets.insert(
            "drum_punch".to_string(),
            VelocityCurveParams {
                mode: VelocityCurveMode::Compressor,
                threshold: 72,
                ratio: 3.5,
                knee_width: 12.0,
                tension: 0.1,
                makeup_gain: 10.0,
                min_out: 16,
                max_out: 125,
                jitter_amount: 4,
                seed: 236,
                rounding: VelocityRoundingMode::Nearest,
                clamp_policy: VelocityClampPolicy::PassThroughNoteOff,
                bypass: false,
            },
        );
        presets.insert(
            "expressive_expand".to_string(),
            VelocityCurveParams::default_expander(),
        );
        presets.insert(
            "hard_limit".to_string(),
            VelocityCurveParams::default_limiter(),
        );
        presets.insert(
            "ghost_gate".to_string(),
            VelocityCurveParams::default_gate(),
        );
        Self { presets }
    }

    pub fn register(
        &mut self,
        name: &str,
        params: VelocityCurveParams,
    ) -> Result<(), VelocityCurveError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(VelocityCurveError::EmptyPresetName);
        }
        params.validate()?;
        if self.presets.contains_key(trimmed) {
            return Err(VelocityCurveError::PresetAlreadyExists {
                name: trimmed.to_string(),
            });
        }
        if self.presets.len() >= MAX_PRESETS {
            return Err(VelocityCurveError::PresetBankFull { max: MAX_PRESETS });
        }
        self.presets.insert(trimmed.to_string(), params);
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Result<VelocityCurveParams, VelocityCurveError> {
        let trimmed = name.trim();
        self.presets
            .remove(trimmed)
            .ok_or_else(|| VelocityCurveError::PresetNotFound {
                name: trimmed.to_string(),
            })
    }

    pub fn get(&self, name: &str) -> Result<&VelocityCurveParams, VelocityCurveError> {
        let trimmed = name.trim();
        self.presets
            .get(trimmed)
            .ok_or_else(|| VelocityCurveError::PresetNotFound {
                name: trimmed.to_string(),
            })
    }

    pub fn list_names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

pub fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub fn compute_deterministic_jitter(
    seed: u64,
    note_id: u64,
    step_index: u32,
    channel: u8,
    amount: u8,
) -> i16 {
    if amount == 0 {
        return 0;
    }
    let clamped_amount = amount.min(MAX_JITTER_AMOUNT);
    let mix1 = splitmix64(seed ^ note_id.rotate_left(13));
    let mix2 = splitmix64(mix1 ^ u64::from(step_index).rotate_left(29) ^ u64::from(channel));
    let span = u64::from(clamped_amount) * 2 + 1;
    let offset = (mix2 % span) as i16;
    offset - i16::from(clamped_amount)
}

pub fn apply_tension(norm: f64, tension: f64) -> f64 {
    let x = norm.clamp(0.0, 1.0);
    let t = tension.clamp(-MAX_CURVE_TENSION, MAX_CURVE_TENSION);
    if t.abs() < 1e-12 {
        return x;
    }
    let exponent = 2.0_f64.powf(t * 2.0);
    x.powf(exponent).clamp(0.0, 1.0)
}

pub fn evaluate_curve_float(
    params: &VelocityCurveParams,
    velocity: u8,
) -> Result<f64, VelocityCurveError> {
    params.validate()?;
    if velocity == 0 {
        return Ok(0.0);
    }
    let clamped_v = velocity.min(MAX_MIDI_VELOCITY);
    if params.bypass {
        return Ok(f64::from(clamped_v));
    }

    let norm =
        f64::from(clamped_v - MIN_MIDI_VELOCITY) / f64::from(MAX_MIDI_VELOCITY - MIN_MIDI_VELOCITY);
    let shaped_norm = apply_tension(norm, params.tension);
    let v = f64::from(MIN_MIDI_VELOCITY)
        + shaped_norm * f64::from(MAX_MIDI_VELOCITY - MIN_MIDI_VELOCITY);
    let threshold = f64::from(params.threshold);

    let curved = match params.mode {
        VelocityCurveMode::Linear => v,
        VelocityCurveMode::Compressor => {
            if v <= threshold {
                v
            } else {
                threshold + (v - threshold) / params.ratio
            }
        }
        VelocityCurveMode::Expander => {
            if v <= threshold {
                threshold - (threshold - v) * params.ratio
            } else {
                v
            }
        }
        VelocityCurveMode::Limiter => v.min(threshold),
        VelocityCurveMode::SoftKnee => {
            let half_knee = params.knee_width * 0.5;
            if half_knee <= 1e-12 || v <= threshold - half_knee {
                v
            } else if v >= threshold + half_knee {
                threshold + (v - threshold) / params.ratio
            } else {
                let delta = v - threshold + half_knee;
                let slope_diff = (1.0 / params.ratio) - 1.0;
                v + slope_diff * (delta * delta) / (2.0 * params.knee_width)
            }
        }
        VelocityCurveMode::Gate => {
            if v < threshold {
                0.0
            } else {
                v
            }
        }
    };

    if matches!(params.mode, VelocityCurveMode::Gate) && v < threshold {
        return Ok(0.0);
    }

    Ok(curved + params.makeup_gain)
}

fn round_velocity(value: f64, rounding: VelocityRoundingMode) -> f64 {
    match rounding {
        VelocityRoundingMode::Nearest => value.round(),
        VelocityRoundingMode::Floor => value.floor(),
        VelocityRoundingMode::Ceil => value.ceil(),
    }
}

fn map_velocity_core(
    params: &VelocityCurveParams,
    velocity: u8,
    jitter_delta: i16,
) -> Result<VelocityMappingResult, VelocityCurveError> {
    if velocity == 0 {
        return Ok(VelocityMappingResult {
            input_velocity: 0,
            output_velocity: 0,
            dropped: matches!(params.clamp_policy, VelocityClampPolicy::DropBelowFloor),
            clamped_low: false,
            clamped_high: false,
            jitter_delta: 0,
        });
    }

    let clamped_input = velocity.min(MAX_MIDI_VELOCITY);
    if params.bypass {
        return Ok(VelocityMappingResult {
            input_velocity: clamped_input,
            output_velocity: clamped_input,
            dropped: false,
            clamped_low: false,
            clamped_high: false,
            jitter_delta: 0,
        });
    }

    let base_float = evaluate_curve_float(params, clamped_input)?;
    if matches!(params.mode, VelocityCurveMode::Gate) && base_float <= 0.0 {
        let should_drop = matches!(params.clamp_policy, VelocityClampPolicy::DropBelowFloor);
        return Ok(VelocityMappingResult {
            input_velocity: clamped_input,
            output_velocity: if should_drop { 0 } else { params.min_out },
            dropped: should_drop,
            clamped_low: !should_drop,
            clamped_high: false,
            jitter_delta: 0,
        });
    }

    let with_jitter = base_float + f64::from(jitter_delta);
    let rounded = round_velocity(with_jitter, params.rounding);
    let min_f = f64::from(params.min_out);
    let max_f = f64::from(params.max_out);

    let mut clamped_low = false;
    let mut clamped_high = false;
    let mut dropped = false;
    let output_velocity = if rounded < min_f {
        clamped_low = true;
        if matches!(params.clamp_policy, VelocityClampPolicy::DropBelowFloor) {
            dropped = true;
            0
        } else {
            params.min_out
        }
    } else if rounded > max_f {
        clamped_high = true;
        params.max_out
    } else {
        rounded as u8
    };

    Ok(VelocityMappingResult {
        input_velocity: clamped_input,
        output_velocity,
        dropped,
        clamped_low,
        clamped_high,
        jitter_delta,
    })
}

pub fn map_velocity(
    params: &VelocityCurveParams,
    velocity: u8,
) -> Result<VelocityMappingResult, VelocityCurveError> {
    params.validate()?;
    let jitter =
        compute_deterministic_jitter(params.seed, u64::from(velocity), 0, 0, params.jitter_amount);
    map_velocity_core(params, velocity, jitter)
}

pub fn map_note_event(
    params: &VelocityCurveParams,
    event: &VelocityNoteEvent,
) -> Result<VelocityMappingResult, VelocityCurveError> {
    params.validate()?;
    let jitter = compute_deterministic_jitter(
        params.seed,
        event.note_id,
        event.step_index,
        event.channel,
        params.jitter_amount,
    );
    map_velocity_core(params, event.velocity, jitter)
}

pub fn map_batch_events(
    params: &VelocityCurveParams,
    events: &[VelocityNoteEvent],
) -> Result<VelocityScaleReport, VelocityCurveError> {
    params.validate()?;
    if events.len() > MAX_BATCH_EVENTS {
        return Err(VelocityCurveError::InvalidBatchLimit {
            count: events.len(),
            max: MAX_BATCH_EVENTS,
        });
    }

    let mut results = Vec::with_capacity(events.len());
    let mut changed_notes = BTreeSet::new();
    let mut dropped_count = 0_usize;
    let mut clamped_low_count = 0_usize;
    let mut clamped_high_count = 0_usize;
    let mut min_output = MAX_MIDI_VELOCITY;
    let mut max_output = 0_u8;
    let mut output_sum = 0_u64;
    let mut active_count = 0_usize;
    let mut total_jitter_abs = 0_u64;

    for event in events {
        let result = map_note_event(params, event)?;
        if result.dropped {
            dropped_count += 1;
        }
        if result.clamped_low {
            clamped_low_count += 1;
        }
        if result.clamped_high {
            clamped_high_count += 1;
        }
        if !result.dropped && result.output_velocity > 0 {
            min_output = min_output.min(result.output_velocity);
            max_output = max_output.max(result.output_velocity);
            output_sum += u64::from(result.output_velocity);
            active_count += 1;
        }
        if result.output_velocity != result.input_velocity || result.dropped {
            changed_notes.insert(event.note_id);
        }
        total_jitter_abs += u64::from(result.jitter_delta.unsigned_abs());
        results.push(result);
    }

    if active_count == 0 {
        min_output = 0;
    }
    let mean_output = if active_count == 0 {
        0.0
    } else {
        (output_sum as f64) / (active_count as f64)
    };

    Ok(VelocityScaleReport {
        results,
        stats: VelocityCurveStats {
            processed_count: events.len(),
            dropped_count,
            clamped_low_count,
            clamped_high_count,
            min_output,
            max_output,
            mean_output,
            total_jitter_abs,
        },
        changed_notes,
    })
}

pub fn is_monotonic_non_decreasing(lut: &VelocityCurveLut) -> bool {
    let slice = lut.as_slice();
    let mut idx = 1_usize;
    while idx < slice.len() {
        if slice[idx] < slice[idx - 1] {
            return false;
        }
        idx += 1;
    }
    true
}

pub fn compute_dynamic_range(lut: &VelocityCurveLut) -> u8 {
    let slice = lut.as_slice();
    let mut min_v = MAX_MIDI_VELOCITY;
    let mut max_v = 0_u8;
    let mut idx = 1_usize;
    while idx < slice.len() {
        let value = slice[idx];
        if value > 0 {
            min_v = min_v.min(value);
            max_v = max_v.max(value);
        }
        idx += 1;
    }
    if max_v == 0 {
        0
    } else {
        max_v.saturating_sub(min_v)
    }
}

#[cfg(test)]
mod tests;
