use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityCurveError {
    InvalidInputVelocity { actual: u8 },
    InvalidNormalizedInput { value_bits: u64 },
    InvalidGamma { gamma_bits: u64 },
    InvalidCompanderThreshold { threshold_bits: u64 },
    InvalidCompanderRatio { ratio_bits: u64 },
    InvalidKneeWidth { knee_bits: u64 },
    InvalidMakeupGain { gain_bits: u64 },
    InvalidRangeOrder { low: u8, high: u8 },
    InvalidGateOrder { low_gate: u8, high_gate: u8 },
    InvalidBiasOffset { offset: i16 },
    InvalidMixWeight { weight_bits: u64 },
    InvalidPresetName { name: String },
    PresetNotFound { name: String },
    EmptyBatchInput,
    InvalidSampleCount { actual: usize },
    InvalidAnchorPoints,
}

impl fmt::Display for VelocityCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInputVelocity { actual } => {
                write!(f, "输入 MIDI 力度超出有效范围 0..=127: {actual}")
            }
            Self::InvalidNormalizedInput { value_bits } => {
                write!(
                    f,
                    "归一化力度输入必须是位于 0.0..=1.0 的有限数值: 0x{value_bits:016x}"
                )
            }
            Self::InvalidGamma { gamma_bits } => {
                write!(
                    f,
                    "Gamma 幂次参数必须是位于 0.1..=10.0 的有限数值: 0x{gamma_bits:016x}"
                )
            }
            Self::InvalidCompanderThreshold { threshold_bits } => {
                write!(
                    f,
                    "压缩扩张门限必须是位于 0.0..=1.0 的有限数值: 0x{threshold_bits:016x}"
                )
            }
            Self::InvalidCompanderRatio { ratio_bits } => {
                write!(
                    f,
                    "压缩扩张比必须是位于 0.1..=20.0 的有限数值: 0x{ratio_bits:016x}"
                )
            }
            Self::InvalidKneeWidth { knee_bits } => {
                write!(
                    f,
                    "软拐点宽度必须是位于 0.0..=0.5 的有限数值: 0x{knee_bits:016x}"
                )
            }
            Self::InvalidMakeupGain { gain_bits } => {
                write!(
                    f,
                    "补偿增益必须是位于 0.1..=4.0 的有限数值: 0x{gain_bits:016x}"
                )
            }
            Self::InvalidRangeOrder { low, high } => {
                write!(
                    f,
                    "输出力度范围非法（要求 0 <= 下限 <= 上限 <= 127）: {low}..={high}"
                )
            }
            Self::InvalidGateOrder {
                low_gate,
                high_gate,
            } => {
                write!(
                    f,
                    "输入门限范围非法（要求 0 <= 下限 <= 上限 <= 127）: {low_gate}..={high_gate}"
                )
            }
            Self::InvalidBiasOffset { offset } => {
                write!(f, "力度偏置超出有效范围 -127..=127: {offset}")
            }
            Self::InvalidMixWeight { weight_bits } => {
                write!(
                    f,
                    "干湿混合权重必须是位于 0.0..=1.0 的有限数值: 0x{weight_bits:016x}"
                )
            }
            Self::InvalidPresetName { name } => {
                write!(f, "力度曲线预设名称非法（不能为空或超过 64 字节）: {name}")
            }
            Self::PresetNotFound { name } => {
                write!(f, "未找到指定的力度曲线预设: {name}")
            }
            Self::EmptyBatchInput => write!(f, "批量力度映射输入列表不能为空"),
            Self::InvalidSampleCount { actual } => {
                write!(f, "曲线采样点数超出有效范围 2..=1024: {actual}")
            }
            Self::InvalidAnchorPoints => {
                write!(f, "分段锚点必须至少包含 2 个单调递增且位于 0.0..=1.0 的点")
            }
        }
    }
}

impl Error for VelocityCurveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZeroVelocityPolicy {
    PreserveNoteOff,
    ClampToOutputLow,
    DropToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompanderMode {
    Bypass,
    Compress,
    Expand,
    SymmetricalSCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurvePresetKind {
    Linear,
    SoftTouch,
    HardAccent,
    HeavyCompressor,
    DynamicExpander,
    FixedFull,
    DrumPunch,
    OrchestralPianissimo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GammaStageSpec {
    pub gamma: f64,
    pub invert: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompanderStageSpec {
    pub mode: CompanderMode,
    pub threshold: f64,
    pub ratio: f64,
    pub knee_width: f64,
    pub makeup_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeClampSpec {
    pub input_low_gate: u8,
    pub input_high_gate: u8,
    pub output_low: u8,
    pub output_high: u8,
    pub zero_policy: ZeroVelocityPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityCurveSpec {
    pub gamma_stage: GammaStageSpec,
    pub compander_stage: CompanderStageSpec,
    pub range_stage: RangeClampSpec,
    pub bias_offset: i16,
    pub wet_mix: f64,
    pub rounding_mode: VelocityRoundingMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityMapPoint {
    pub input: u8,
    pub normalized_pre_range: f64,
    pub output: u8,
    pub delta: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityCurveSummary {
    pub min_mapped: u8,
    pub max_mapped: u8,
    pub midpoint_mapped: u8,
    pub monotonic_non_decreasing: bool,
    pub note_off_preserved: bool,
    pub active_count: usize,
    pub histogram: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityLut {
    pub table: [u8; 128],
}

impl VelocityLut {
    pub fn lookup(&self, velocity: u8) -> Result<u8, VelocityCurveError> {
        self.table
            .get(usize::from(velocity))
            .copied()
            .ok_or(VelocityCurveError::InvalidInputVelocity { actual: velocity })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurvePresetLibrary {
    pub presets: BTreeMap<String, VelocityCurveSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityNoteEvent {
    pub note_id: u64,
    pub velocity: u8,
    pub channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedVelocityNoteEvent {
    pub note_id: u64,
    pub original_velocity: u8,
    pub mapped_velocity: u8,
    pub channel: u8,
    pub suppressed_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveComparisonReport {
    pub max_abs_diff: u8,
    pub mean_abs_diff: f64,
    pub differing_velocities: BTreeSet<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityAnchorPoint {
    pub input_norm: f64,
    pub output_norm: f64,
}

fn validate_unit_f64(value: f64) -> Result<(), VelocityCurveError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(VelocityCurveError::InvalidNormalizedInput {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

pub fn validate_velocity_curve_spec(spec: &VelocityCurveSpec) -> Result<(), VelocityCurveError> {
    if !spec.gamma_stage.gamma.is_finite() || !(0.1..=10.0).contains(&spec.gamma_stage.gamma) {
        return Err(VelocityCurveError::InvalidGamma {
            gamma_bits: spec.gamma_stage.gamma.to_bits(),
        });
    }
    if !spec.compander_stage.threshold.is_finite()
        || !(0.0..=1.0).contains(&spec.compander_stage.threshold)
    {
        return Err(VelocityCurveError::InvalidCompanderThreshold {
            threshold_bits: spec.compander_stage.threshold.to_bits(),
        });
    }
    if !spec.compander_stage.ratio.is_finite()
        || !(0.1..=20.0).contains(&spec.compander_stage.ratio)
    {
        return Err(VelocityCurveError::InvalidCompanderRatio {
            ratio_bits: spec.compander_stage.ratio.to_bits(),
        });
    }
    if !spec.compander_stage.knee_width.is_finite()
        || !(0.0..=0.5).contains(&spec.compander_stage.knee_width)
    {
        return Err(VelocityCurveError::InvalidKneeWidth {
            knee_bits: spec.compander_stage.knee_width.to_bits(),
        });
    }
    if !spec.compander_stage.makeup_gain.is_finite()
        || !(0.1..=4.0).contains(&spec.compander_stage.makeup_gain)
    {
        return Err(VelocityCurveError::InvalidMakeupGain {
            gain_bits: spec.compander_stage.makeup_gain.to_bits(),
        });
    }
    if spec.range_stage.input_low_gate > spec.range_stage.input_high_gate
        || spec.range_stage.input_high_gate > 127
    {
        return Err(VelocityCurveError::InvalidGateOrder {
            low_gate: spec.range_stage.input_low_gate,
            high_gate: spec.range_stage.input_high_gate,
        });
    }
    if spec.range_stage.output_low > spec.range_stage.output_high
        || spec.range_stage.output_high > 127
    {
        return Err(VelocityCurveError::InvalidRangeOrder {
            low: spec.range_stage.output_low,
            high: spec.range_stage.output_high,
        });
    }
    if !(-127..=127).contains(&spec.bias_offset) {
        return Err(VelocityCurveError::InvalidBiasOffset {
            offset: spec.bias_offset,
        });
    }
    if !spec.wet_mix.is_finite() || !(0.0..=1.0).contains(&spec.wet_mix) {
        return Err(VelocityCurveError::InvalidMixWeight {
            weight_bits: spec.wet_mix.to_bits(),
        });
    }
    Ok(())
}

pub fn evaluate_gamma_normalized(
    x: f64,
    stage: &GammaStageSpec,
) -> Result<f64, VelocityCurveError> {
    validate_unit_f64(x)?;
    if !stage.gamma.is_finite() || !(0.1..=10.0).contains(&stage.gamma) {
        return Err(VelocityCurveError::InvalidGamma {
            gamma_bits: stage.gamma.to_bits(),
        });
    }
    let powered = x.powf(stage.gamma).clamp(0.0, 1.0);
    if stage.invert {
        Ok((1.0 - powered).clamp(0.0, 1.0))
    } else {
        Ok(powered)
    }
}

fn soft_knee_offset(excess: f64, knee: f64) -> f64 {
    if knee <= 0.0 {
        return excess.max(0.0);
    }
    let half_knee = knee * 0.5;
    if excess <= -half_knee {
        0.0
    } else if excess >= half_knee {
        excess
    } else {
        let shifted = excess + half_knee;
        (shifted * shifted) / (2.0 * knee)
    }
}

pub fn evaluate_compander_normalized(
    x: f64,
    stage: &CompanderStageSpec,
) -> Result<f64, VelocityCurveError> {
    validate_unit_f64(x)?;
    if !stage.threshold.is_finite() || !(0.0..=1.0).contains(&stage.threshold) {
        return Err(VelocityCurveError::InvalidCompanderThreshold {
            threshold_bits: stage.threshold.to_bits(),
        });
    }
    if !stage.ratio.is_finite() || !(0.1..=20.0).contains(&stage.ratio) {
        return Err(VelocityCurveError::InvalidCompanderRatio {
            ratio_bits: stage.ratio.to_bits(),
        });
    }
    if !stage.knee_width.is_finite() || !(0.0..=0.5).contains(&stage.knee_width) {
        return Err(VelocityCurveError::InvalidKneeWidth {
            knee_bits: stage.knee_width.to_bits(),
        });
    }
    if !stage.makeup_gain.is_finite() || !(0.1..=4.0).contains(&stage.makeup_gain) {
        return Err(VelocityCurveError::InvalidMakeupGain {
            gain_bits: stage.makeup_gain.to_bits(),
        });
    }

    let raw = match stage.mode {
        CompanderMode::Bypass => x,
        CompanderMode::Compress => {
            let excess = x - stage.threshold;
            let k = soft_knee_offset(excess, stage.knee_width);
            x - k * (1.0 - 1.0 / stage.ratio)
        }
        CompanderMode::Expand => {
            let deficit = stage.threshold - x;
            let k = soft_knee_offset(deficit, stage.knee_width);
            x - k * (1.0 - 1.0 / stage.ratio)
        }
        CompanderMode::SymmetricalSCurve => {
            let centered = x * 2.0 - 1.0;
            let shaped = centered.signum() * centered.abs().powf(1.0 / stage.ratio);
            (shaped + 1.0) * 0.5
        }
    };
    Ok((raw * stage.makeup_gain).clamp(0.0, 1.0))
}

pub fn quantize_normalized_to_u8(
    x: f64,
    mode: VelocityRoundingMode,
) -> Result<u8, VelocityCurveError> {
    validate_unit_f64(x)?;
    let scaled = x * 127.0;
    let rounded = match mode {
        VelocityRoundingMode::Nearest => scaled.round(),
        VelocityRoundingMode::Floor => scaled.floor(),
        VelocityRoundingMode::Ceil => scaled.ceil(),
    };
    let clamped = rounded.clamp(0.0, 127.0) as i32;
    Ok(clamped as u8)
}

fn evaluate_normalized_pipeline(
    velocity: u8,
    spec: &VelocityCurveSpec,
) -> Result<f64, VelocityCurveError> {
    let gate_low = spec.range_stage.input_low_gate;
    let gate_high = spec.range_stage.input_high_gate;
    let gated_norm = if gate_high == gate_low {
        if velocity < gate_low { 0.0 } else { 1.0 }
    } else if velocity <= gate_low {
        0.0
    } else if velocity >= gate_high {
        1.0
    } else {
        f64::from(velocity - gate_low) / f64::from(gate_high - gate_low)
    };
    let dry_norm = f64::from(velocity) / 127.0;
    let after_gamma = evaluate_gamma_normalized(gated_norm, &spec.gamma_stage)?;
    let after_compander = evaluate_compander_normalized(after_gamma, &spec.compander_stage)?;
    let mixed = dry_norm * (1.0 - spec.wet_mix) + after_compander * spec.wet_mix;
    Ok(mixed.clamp(0.0, 1.0))
}

pub fn map_velocity_detailed(
    velocity: u8,
    spec: &VelocityCurveSpec,
) -> Result<VelocityMapPoint, VelocityCurveError> {
    if velocity > 127 {
        return Err(VelocityCurveError::InvalidInputVelocity { actual: velocity });
    }
    validate_velocity_curve_spec(spec)?;
    if velocity == 0 {
        return match spec.range_stage.zero_policy {
            ZeroVelocityPolicy::PreserveNoteOff | ZeroVelocityPolicy::DropToZero => {
                Ok(VelocityMapPoint {
                    input: 0,
                    normalized_pre_range: 0.0,
                    output: 0,
                    delta: 0,
                })
            }
            ZeroVelocityPolicy::ClampToOutputLow => {
                let out = spec.range_stage.output_low;
                Ok(VelocityMapPoint {
                    input: 0,
                    normalized_pre_range: f64::from(out) / 127.0,
                    output: out,
                    delta: i16::from(out),
                })
            }
        };
    }

    let normalized_pre_range = evaluate_normalized_pipeline(velocity, spec)?;
    let mapped_u8 = quantize_normalized_to_u8(normalized_pre_range, spec.rounding_mode)?;
    let biased = (i16::from(mapped_u8) + spec.bias_offset).clamp(0, 127) as u8;
    let final_output =
        if biased == 0 && spec.range_stage.zero_policy == ZeroVelocityPolicy::DropToZero {
            0
        } else {
            let low = f64::from(spec.range_stage.output_low);
            let high = f64::from(spec.range_stage.output_high);
            let range_norm = f64::from(biased) / 127.0;
            let scaled = low + range_norm * (high - low);
            let rounded = match spec.rounding_mode {
                VelocityRoundingMode::Nearest => scaled.round(),
                VelocityRoundingMode::Floor => scaled.floor(),
                VelocityRoundingMode::Ceil => scaled.ceil(),
            };
            rounded.clamp(low, high) as u8
        };
    Ok(VelocityMapPoint {
        input: velocity,
        normalized_pre_range,
        output: final_output,
        delta: i16::from(final_output) - i16::from(velocity),
    })
}

pub fn map_velocity(velocity: u8, spec: &VelocityCurveSpec) -> Result<u8, VelocityCurveError> {
    map_velocity_detailed(velocity, spec).map(|point| point.output)
}

pub fn build_velocity_lut(spec: &VelocityCurveSpec) -> Result<VelocityLut, VelocityCurveError> {
    validate_velocity_curve_spec(spec)?;
    let mut table = [0_u8; 128];
    for (idx, slot) in table.iter_mut().enumerate() {
        *slot = map_velocity(idx as u8, spec)?;
    }
    Ok(VelocityLut { table })
}

pub fn map_velocity_batch(
    velocities: &[u8],
    spec: &VelocityCurveSpec,
) -> Result<Vec<u8>, VelocityCurveError> {
    if velocities.is_empty() {
        return Err(VelocityCurveError::EmptyBatchInput);
    }
    let lut = build_velocity_lut(spec)?;
    let mut out = Vec::with_capacity(velocities.len());
    for &vel in velocities {
        out.push(lut.lookup(vel)?);
    }
    Ok(out)
}

pub fn map_note_events(
    events: &[VelocityNoteEvent],
    spec: &VelocityCurveSpec,
) -> Result<Vec<MappedVelocityNoteEvent>, VelocityCurveError> {
    if events.is_empty() {
        return Err(VelocityCurveError::EmptyBatchInput);
    }
    let lut = build_velocity_lut(spec)?;
    let mut out = Vec::with_capacity(events.len());
    for event in events {
        let mapped_velocity = lut.lookup(event.velocity)?;
        out.push(MappedVelocityNoteEvent {
            note_id: event.note_id,
            original_velocity: event.velocity,
            mapped_velocity,
            channel: event.channel,
            suppressed_to_zero: event.velocity > 0 && mapped_velocity == 0,
        });
    }
    Ok(out)
}

pub fn summarize_velocity_curve(
    spec: &VelocityCurveSpec,
) -> Result<VelocityCurveSummary, VelocityCurveError> {
    let lut = build_velocity_lut(spec)?;
    let mut min_mapped = 127_u8;
    let mut max_mapped = 0_u8;
    let mut monotonic_non_decreasing = true;
    let mut active_count = 0_usize;
    let mut histogram: BTreeMap<u8, usize> = BTreeMap::new();
    let mut prev = 0_u8;
    for vel in 0_u8..=127_u8 {
        let mapped = lut.table[usize::from(vel)];
        if vel > 0 {
            if mapped < min_mapped {
                min_mapped = mapped;
            }
            if mapped > max_mapped {
                max_mapped = mapped;
            }
            if mapped < prev {
                monotonic_non_decreasing = false;
            }
            if mapped > 0 {
                active_count += 1;
            }
        }
        *histogram.entry(mapped).or_insert(0) += 1;
        prev = mapped;
    }
    Ok(VelocityCurveSummary {
        min_mapped,
        max_mapped,
        midpoint_mapped: lut.table[64],
        monotonic_non_decreasing,
        note_off_preserved: lut.table[0] == 0,
        active_count,
        histogram,
    })
}

pub fn compare_velocity_curves(
    a: &VelocityCurveSpec,
    b: &VelocityCurveSpec,
) -> Result<CurveComparisonReport, VelocityCurveError> {
    let lut_a = build_velocity_lut(a)?;
    let lut_b = build_velocity_lut(b)?;
    let mut max_abs_diff = 0_u8;
    let mut total_diff = 0_u64;
    let mut differing_velocities = BTreeSet::new();
    for vel in 0_u8..=127_u8 {
        let va = lut_a.table[usize::from(vel)];
        let vb = lut_b.table[usize::from(vel)];
        let diff = va.abs_diff(vb);
        if diff > 0 {
            differing_velocities.insert(vel);
        }
        if diff > max_abs_diff {
            max_abs_diff = diff;
        }
        total_diff += u64::from(diff);
    }
    Ok(CurveComparisonReport {
        max_abs_diff,
        mean_abs_diff: (total_diff as f64) / 128.0,
        differing_velocities,
    })
}

pub fn preset_curve_spec(kind: CurvePresetKind) -> VelocityCurveSpec {
    let default_range = RangeClampSpec {
        input_low_gate: 0,
        input_high_gate: 127,
        output_low: 0,
        output_high: 127,
        zero_policy: ZeroVelocityPolicy::PreserveNoteOff,
    };
    let bypass_comp = CompanderStageSpec {
        mode: CompanderMode::Bypass,
        threshold: 0.5,
        ratio: 1.0,
        knee_width: 0.1,
        makeup_gain: 1.0,
    };
    match kind {
        CurvePresetKind::Linear => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 1.0,
                invert: false,
            },
            compander_stage: bypass_comp,
            range_stage: default_range,
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::SoftTouch => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 0.65,
                invert: false,
            },
            compander_stage: bypass_comp,
            range_stage: default_range,
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::HardAccent => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 1.65,
                invert: false,
            },
            compander_stage: bypass_comp,
            range_stage: default_range,
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::HeavyCompressor => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 1.0,
                invert: false,
            },
            compander_stage: CompanderStageSpec {
                mode: CompanderMode::Compress,
                threshold: 0.4,
                ratio: 4.0,
                knee_width: 0.15,
                makeup_gain: 1.15,
            },
            range_stage: RangeClampSpec {
                output_low: 24,
                output_high: 112,
                ..default_range
            },
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::DynamicExpander => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 1.1,
                invert: false,
            },
            compander_stage: CompanderStageSpec {
                mode: CompanderMode::Expand,
                threshold: 0.55,
                ratio: 2.5,
                knee_width: 0.1,
                makeup_gain: 1.0,
            },
            range_stage: default_range,
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::FixedFull => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 1.0,
                invert: false,
            },
            compander_stage: bypass_comp,
            range_stage: RangeClampSpec {
                output_low: 127,
                output_high: 127,
                ..default_range
            },
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::DrumPunch => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 0.8,
                invert: false,
            },
            compander_stage: CompanderStageSpec {
                mode: CompanderMode::SymmetricalSCurve,
                threshold: 0.5,
                ratio: 1.8,
                knee_width: 0.05,
                makeup_gain: 1.05,
            },
            range_stage: RangeClampSpec {
                input_low_gate: 8,
                input_high_gate: 120,
                output_low: 32,
                output_high: 127,
                zero_policy: ZeroVelocityPolicy::PreserveNoteOff,
            },
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
        CurvePresetKind::OrchestralPianissimo => VelocityCurveSpec {
            gamma_stage: GammaStageSpec {
                gamma: 2.2,
                invert: false,
            },
            compander_stage: bypass_comp,
            range_stage: RangeClampSpec {
                output_low: 8,
                output_high: 108,
                ..default_range
            },
            bias_offset: 0,
            wet_mix: 1.0,
            rounding_mode: VelocityRoundingMode::Nearest,
        },
    }
}

pub fn build_default_preset_library() -> VelocityCurvePresetLibrary {
    let mut presets = BTreeMap::new();
    presets.insert(
        "线性直通".to_string(),
        preset_curve_spec(CurvePresetKind::Linear),
    );
    presets.insert(
        "轻触灵敏".to_string(),
        preset_curve_spec(CurvePresetKind::SoftTouch),
    );
    presets.insert(
        "重音强化".to_string(),
        preset_curve_spec(CurvePresetKind::HardAccent),
    );
    presets.insert(
        "重度压缩".to_string(),
        preset_curve_spec(CurvePresetKind::HeavyCompressor),
    );
    presets.insert(
        "动态扩张".to_string(),
        preset_curve_spec(CurvePresetKind::DynamicExpander),
    );
    presets.insert(
        "固定满力度".to_string(),
        preset_curve_spec(CurvePresetKind::FixedFull),
    );
    presets.insert(
        "鼓组冲击".to_string(),
        preset_curve_spec(CurvePresetKind::DrumPunch),
    );
    presets.insert(
        "管弦极弱".to_string(),
        preset_curve_spec(CurvePresetKind::OrchestralPianissimo),
    );
    VelocityCurvePresetLibrary { presets }
}

pub fn lookup_preset<'a>(
    library: &'a VelocityCurvePresetLibrary,
    name: &str,
) -> Result<&'a VelocityCurveSpec, VelocityCurveError> {
    if name.trim().is_empty() || name.len() > 64 {
        return Err(VelocityCurveError::InvalidPresetName {
            name: name.to_string(),
        });
    }
    library
        .presets
        .get(name)
        .ok_or_else(|| VelocityCurveError::PresetNotFound {
            name: name.to_string(),
        })
}

pub fn evaluate_piecewise_anchors(
    x: f64,
    anchors: &[VelocityAnchorPoint],
) -> Result<f64, VelocityCurveError> {
    validate_unit_f64(x)?;
    if anchors.len() < 2 {
        return Err(VelocityCurveError::InvalidAnchorPoints);
    }
    let mut prev_x = -1.0_f64;
    for anchor in anchors {
        if !anchor.input_norm.is_finite()
            || !anchor.output_norm.is_finite()
            || !(0.0..=1.0).contains(&anchor.input_norm)
            || !(0.0..=1.0).contains(&anchor.output_norm)
            || anchor.input_norm <= prev_x
        {
            return Err(VelocityCurveError::InvalidAnchorPoints);
        }
        prev_x = anchor.input_norm;
    }
    if x <= anchors[0].input_norm {
        return Ok(anchors[0].output_norm);
    }
    let last_idx = anchors.len() - 1;
    if x >= anchors[last_idx].input_norm {
        return Ok(anchors[last_idx].output_norm);
    }
    for pair in anchors.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if x >= left.input_norm && x <= right.input_norm {
            let span = right.input_norm - left.input_norm;
            let t = (x - left.input_norm) / span;
            return Ok(
                (left.output_norm + t * (right.output_norm - left.output_norm)).clamp(0.0, 1.0),
            );
        }
    }
    Ok(anchors[last_idx].output_norm)
}

pub fn sample_curve_table(
    spec: &VelocityCurveSpec,
    points: usize,
) -> Result<Vec<f64>, VelocityCurveError> {
    if !(2..=1024).contains(&points) {
        return Err(VelocityCurveError::InvalidSampleCount { actual: points });
    }
    validate_velocity_curve_spec(spec)?;
    let mut samples = Vec::with_capacity(points);
    let denom = (points - 1) as f64;
    for idx in 0..points {
        let x = (idx as f64) / denom;
        let dry = x;
        let after_gamma = evaluate_gamma_normalized(x, &spec.gamma_stage)?;
        let after_comp = evaluate_compander_normalized(after_gamma, &spec.compander_stage)?;
        let mixed = dry * (1.0 - spec.wet_mix) + after_comp * spec.wet_mix;
        samples.push(mixed.clamp(0.0, 1.0));
    }
    Ok(samples)
}

#[cfg(test)]
mod tests;
