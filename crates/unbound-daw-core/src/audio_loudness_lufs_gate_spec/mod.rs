#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

const BS1770_ABSOLUTE_GATE_LUFS: f64 = -70.0;
const BS1770_RELATIVE_OFFSET_LU: f64 = -10.0;
const EBU_LRA_RELATIVE_OFFSET_LU: f64 = -20.0;
const EBU_LRA_LOW_PERCENTILE: f64 = 0.10;
const EBU_LRA_HIGH_PERCENTILE: f64 = 0.95;
const LUFS_SCALE_OFFSET: f64 = -0.691;
const MIN_ENERGY_FLOOR: f64 = 1e-12;
const FULL_SCALE_DBTP: f64 = 0.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoudnessGateError {
    EmptyBlocks(&'static str),
    NonFiniteInput(&'static str),
    NegativeEnergy(&'static str),
    InvalidThreshold(&'static str),
    InvalidChannelWeight(&'static str),
    ChannelMismatch { weights: usize, channels: usize },
    InvalidPercentile,
    InvalidBlockDuration,
    InvalidOverlapPercent,
    InvalidPeakCeiling,
    InvalidTolerance,
}

impl fmt::Display for LoudnessGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBlocks(field) => write!(f, "字段「{field}」不能为空"),
            Self::NonFiniteInput(field) => write!(f, "字段「{field}」包含非有限数值"),
            Self::NegativeEnergy(field) => write!(f, "字段「{field}」的能量值不能为负数"),
            Self::InvalidThreshold(field) => write!(f, "字段「{field}」的门限设置无效"),
            Self::InvalidChannelWeight(field) => write!(f, "字段「{field}」的声道权重无效"),
            Self::ChannelMismatch { weights, channels } => {
                write!(
                    f,
                    "声道权重数量（{weights}）与输入声道数（{channels}）不一致"
                )
            }
            Self::InvalidPercentile => {
                write!(f, "响度范围分位点必须满足 0.0 < 低分位 < 高分位 < 1.0")
            }
            Self::InvalidBlockDuration => write!(f, "积分块时长必须大于 0 毫秒"),
            Self::InvalidOverlapPercent => write!(f, "积分块重叠率必须在 0% 到 99% 之间"),
            Self::InvalidPeakCeiling => write!(f, "真峰值上限必须为非正的有限 dBTP 值"),
            Self::InvalidTolerance => write!(f, "响度容差必须为非负的有限 LU 值"),
        }
    }
}

impl Error for LoudnessGateError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoudnessChannelKind {
    FrontLeft,
    FrontRight,
    Center,
    LowFrequency,
    SurroundLeft,
    SurroundRight,
    Height,
}

impl LoudnessChannelKind {
    pub fn bs1770_weight(self) -> f64 {
        match self {
            Self::FrontLeft | Self::FrontRight | Self::Center | Self::Height => 1.0,
            Self::SurroundLeft | Self::SurroundRight => 1.41,
            Self::LowFrequency => 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessGateSpec {
    pub absolute_gate_lufs: f64,
    pub integrated_relative_offset_lu: f64,
    pub lra_relative_offset_lu: f64,
    pub lra_low_percentile: f64,
    pub lra_high_percentile: f64,
    pub block_duration_ms: u32,
    pub overlap_percent: u8,
    pub target_integrated_lufs: f64,
    pub target_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub max_lra_lu: f64,
}

impl LoudnessGateSpec {
    pub fn ebu_r128_default() -> Self {
        Self {
            absolute_gate_lufs: BS1770_ABSOLUTE_GATE_LUFS,
            integrated_relative_offset_lu: BS1770_RELATIVE_OFFSET_LU,
            lra_relative_offset_lu: EBU_LRA_RELATIVE_OFFSET_LU,
            lra_low_percentile: EBU_LRA_LOW_PERCENTILE,
            lra_high_percentile: EBU_LRA_HIGH_PERCENTILE,
            block_duration_ms: 400,
            overlap_percent: 75,
            target_integrated_lufs: -23.0,
            target_tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
        }
    }

    pub fn streaming_default() -> Self {
        Self {
            target_integrated_lufs: -14.0,
            max_lra_lu: 14.0,
            ..Self::ebu_r128_default()
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessGateError> {
        if !self.absolute_gate_lufs.is_finite() || self.absolute_gate_lufs > 0.0 {
            return Err(LoudnessGateError::InvalidThreshold("绝对门限"));
        }
        if !self.integrated_relative_offset_lu.is_finite()
            || self.integrated_relative_offset_lu >= 0.0
        {
            return Err(LoudnessGateError::InvalidThreshold("积分相对门限偏移"));
        }
        if !self.lra_relative_offset_lu.is_finite() || self.lra_relative_offset_lu >= 0.0 {
            return Err(LoudnessGateError::InvalidThreshold("LRA相对门限偏移"));
        }
        if !self.lra_low_percentile.is_finite()
            || !self.lra_high_percentile.is_finite()
            || self.lra_low_percentile <= 0.0
            || self.lra_high_percentile >= 1.0
            || self.lra_low_percentile >= self.lra_high_percentile
        {
            return Err(LoudnessGateError::InvalidPercentile);
        }
        if self.block_duration_ms == 0 {
            return Err(LoudnessGateError::InvalidBlockDuration);
        }
        if self.overlap_percent >= 100 {
            return Err(LoudnessGateError::InvalidOverlapPercent);
        }
        if !self.target_integrated_lufs.is_finite() {
            return Err(LoudnessGateError::NonFiniteInput("目标综合响度"));
        }
        if !self.target_tolerance_lu.is_finite() || self.target_tolerance_lu < 0.0 {
            return Err(LoudnessGateError::InvalidTolerance);
        }
        if !self.max_true_peak_dbtp.is_finite() || self.max_true_peak_dbtp > FULL_SCALE_DBTP {
            return Err(LoudnessGateError::InvalidPeakCeiling);
        }
        if !self.max_lra_lu.is_finite() || self.max_lra_lu < 0.0 {
            return Err(LoudnessGateError::InvalidThreshold("最大LRA"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockMeanSquare {
    pub index: usize,
    pub channel_energies: Vec<f64>,
}

impl BlockMeanSquare {
    pub fn new(index: usize, channel_energies: Vec<f64>) -> Result<Self, LoudnessGateError> {
        if channel_energies.is_empty() {
            return Err(LoudnessGateError::EmptyBlocks("声道能量"));
        }
        for &energy in &channel_energies {
            if !energy.is_finite() {
                return Err(LoudnessGateError::NonFiniteInput("声道能量"));
            }
            if energy < 0.0 {
                return Err(LoudnessGateError::NegativeEnergy("声道能量"));
            }
        }
        Ok(Self {
            index,
            channel_energies,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GatedIntegrationReport {
    pub total_blocks: usize,
    pub abs_gated_blocks: usize,
    pub rel_gated_blocks: usize,
    pub ungated_lufs: Option<f64>,
    pub relative_gate_lufs: Option<f64>,
    pub integrated_lufs: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessRangeReport {
    pub short_term_blocks: usize,
    pub abs_gated_blocks: usize,
    pub rel_gated_blocks: usize,
    pub relative_gate_lufs: Option<f64>,
    pub low_lufs: Option<f64>,
    pub high_lufs: Option<f64>,
    pub lra_lu: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TruePeakStatus {
    Compliant,
    ExceedsCeiling {
        peak_dbtp: f64,
        ceiling_dbtp: f64,
        overshoot_db: f64,
    },
    ExceedsFullScale {
        peak_dbtp: f64,
        ceiling_dbtp: f64,
        overshoot_db: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TruePeakReport {
    pub max_linear_peak: f64,
    pub max_peak_dbtp: f64,
    pub ceiling_dbtp: f64,
    pub overshoot_db: f64,
    pub exceeding_sample_count: usize,
    pub status: TruePeakStatus,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComplianceViolation {
    InsufficientActiveAudio,
    IntegratedOutOfRange {
        actual_lufs: f64,
        target_lufs: f64,
        tolerance_lu: f64,
    },
    LraExceeded {
        actual_lu: f64,
        max_lu: f64,
    },
    TruePeakExceeded {
        actual_dbtp: f64,
        ceiling_dbtp: f64,
        overshoot_db: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComplianceVerdict {
    Pass,
    Fail(Vec<ComplianceViolation>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessComplianceReport {
    pub integrated: GatedIntegrationReport,
    pub lra: LoudnessRangeReport,
    pub true_peak: TruePeakReport,
    pub verdict: ComplianceVerdict,
}

pub fn mean_square_to_lufs(mean_square: f64) -> Result<Option<f64>, LoudnessGateError> {
    if !mean_square.is_finite() {
        return Err(LoudnessGateError::NonFiniteInput("均方能量"));
    }
    if mean_square < 0.0 {
        return Err(LoudnessGateError::NegativeEnergy("均方能量"));
    }
    if mean_square <= MIN_ENERGY_FLOOR {
        return Ok(None);
    }
    Ok(Some(LUFS_SCALE_OFFSET + 10.0 * mean_square.log10()))
}

pub fn lufs_to_mean_square(lufs: f64) -> Result<f64, LoudnessGateError> {
    if !lufs.is_finite() {
        return Err(LoudnessGateError::NonFiniteInput("响度LUFS"));
    }
    Ok(10.0_f64.powf((lufs - LUFS_SCALE_OFFSET) / 10.0))
}

pub fn weighted_block_energy(energies: &[f64], weights: &[f64]) -> Result<f64, LoudnessGateError> {
    if energies.is_empty() {
        return Err(LoudnessGateError::EmptyBlocks("声道能量"));
    }
    if weights.len() != energies.len() {
        return Err(LoudnessGateError::ChannelMismatch {
            weights: weights.len(),
            channels: energies.len(),
        });
    }
    let mut sum = 0.0;
    for (&energy, &weight) in energies.iter().zip(weights.iter()) {
        if !energy.is_finite() {
            return Err(LoudnessGateError::NonFiniteInput("声道能量"));
        }
        if energy < 0.0 {
            return Err(LoudnessGateError::NegativeEnergy("声道能量"));
        }
        if !weight.is_finite() || weight < 0.0 {
            return Err(LoudnessGateError::InvalidChannelWeight("声道权重"));
        }
        sum += energy * weight;
    }
    Ok(sum)
}

pub fn integrate_gated_loudness(
    block_lufs: &[f64],
    spec: &LoudnessGateSpec,
) -> Result<GatedIntegrationReport, LoudnessGateError> {
    spec.validate()?;
    if block_lufs.is_empty() {
        return Err(LoudnessGateError::EmptyBlocks("瞬时响度块"));
    }

    let mut abs_passed: Vec<f64> = Vec::new();
    for &value in block_lufs {
        if !value.is_finite() {
            return Err(LoudnessGateError::NonFiniteInput("瞬时响度块"));
        }
        if value >= spec.absolute_gate_lufs {
            abs_passed.push(value);
        }
    }

    if abs_passed.is_empty() {
        return Ok(GatedIntegrationReport {
            total_blocks: block_lufs.len(),
            abs_gated_blocks: 0,
            rel_gated_blocks: 0,
            ungated_lufs: None,
            relative_gate_lufs: None,
            integrated_lufs: None,
        });
    }

    let abs_mean = mean_energy_lufs(&abs_passed)?;
    let relative_gate = abs_mean + spec.integrated_relative_offset_lu;

    let rel_passed: Vec<f64> = abs_passed
        .iter()
        .copied()
        .filter(|&value| value >= relative_gate)
        .collect();

    if rel_passed.is_empty() {
        return Ok(GatedIntegrationReport {
            total_blocks: block_lufs.len(),
            abs_gated_blocks: abs_passed.len(),
            rel_gated_blocks: 0,
            ungated_lufs: Some(abs_mean),
            relative_gate_lufs: Some(relative_gate),
            integrated_lufs: None,
        });
    }

    let integrated = mean_energy_lufs(&rel_passed)?;
    Ok(GatedIntegrationReport {
        total_blocks: block_lufs.len(),
        abs_gated_blocks: abs_passed.len(),
        rel_gated_blocks: rel_passed.len(),
        ungated_lufs: Some(abs_mean),
        relative_gate_lufs: Some(relative_gate),
        integrated_lufs: Some(integrated),
    })
}

pub fn integrate_multichannel_blocks(
    blocks: &[BlockMeanSquare],
    weights: &[f64],
    spec: &LoudnessGateSpec,
) -> Result<GatedIntegrationReport, LoudnessGateError> {
    spec.validate()?;
    if blocks.is_empty() {
        return Err(LoudnessGateError::EmptyBlocks("多声道积分块"));
    }
    let mut block_lufs = Vec::with_capacity(blocks.len());
    for block in blocks {
        let energy = weighted_block_energy(&block.channel_energies, weights)?;
        if let Some(lufs) = mean_square_to_lufs(energy)? {
            block_lufs.push(lufs);
        }
    }
    if block_lufs.is_empty() {
        return Ok(GatedIntegrationReport {
            total_blocks: blocks.len(),
            abs_gated_blocks: 0,
            rel_gated_blocks: 0,
            ungated_lufs: None,
            relative_gate_lufs: None,
            integrated_lufs: None,
        });
    }
    let mut report = integrate_gated_loudness(&block_lufs, spec)?;
    report.total_blocks = blocks.len();
    Ok(report)
}

pub fn compute_loudness_range(
    short_term_lufs: &[f64],
    spec: &LoudnessGateSpec,
) -> Result<LoudnessRangeReport, LoudnessGateError> {
    spec.validate()?;
    if short_term_lufs.is_empty() {
        return Err(LoudnessGateError::EmptyBlocks("短期响度块"));
    }

    let mut abs_passed: Vec<f64> = Vec::new();
    for &value in short_term_lufs {
        if !value.is_finite() {
            return Err(LoudnessGateError::NonFiniteInput("短期响度块"));
        }
        if value >= spec.absolute_gate_lufs {
            abs_passed.push(value);
        }
    }

    if abs_passed.is_empty() {
        return Ok(LoudnessRangeReport {
            short_term_blocks: short_term_lufs.len(),
            abs_gated_blocks: 0,
            rel_gated_blocks: 0,
            relative_gate_lufs: None,
            low_lufs: None,
            high_lufs: None,
            lra_lu: None,
        });
    }

    let abs_mean = mean_energy_lufs(&abs_passed)?;
    let relative_gate = abs_mean + spec.lra_relative_offset_lu;

    let mut rel_passed: Vec<f64> = abs_passed
        .iter()
        .copied()
        .filter(|&value| value >= relative_gate)
        .collect();

    if rel_passed.is_empty() {
        return Ok(LoudnessRangeReport {
            short_term_blocks: short_term_lufs.len(),
            abs_gated_blocks: abs_passed.len(),
            rel_gated_blocks: 0,
            relative_gate_lufs: Some(relative_gate),
            low_lufs: None,
            high_lufs: None,
            lra_lu: None,
        });
    }

    rel_passed.sort_by(|a, b| a.total_cmp(b));
    let low = linear_percentile(&rel_passed, spec.lra_low_percentile);
    let high = linear_percentile(&rel_passed, spec.lra_high_percentile);
    Ok(LoudnessRangeReport {
        short_term_blocks: short_term_lufs.len(),
        abs_gated_blocks: abs_passed.len(),
        rel_gated_blocks: rel_passed.len(),
        relative_gate_lufs: Some(relative_gate),
        low_lufs: Some(low),
        high_lufs: Some(high),
        lra_lu: Some((high - low).max(0.0)),
    })
}

pub fn evaluate_true_peak(
    oversampled_samples: &[f64],
    spec: &LoudnessGateSpec,
) -> Result<TruePeakReport, LoudnessGateError> {
    spec.validate()?;
    if oversampled_samples.is_empty() {
        return Err(LoudnessGateError::EmptyBlocks("过采样真峰值样本"));
    }

    let ceiling_linear = 10.0_f64.powf(spec.max_true_peak_dbtp / 20.0);
    let mut max_linear = 0.0_f64;
    let mut exceeding_count = 0_usize;

    for &sample in oversampled_samples {
        if !sample.is_finite() {
            return Err(LoudnessGateError::NonFiniteInput("过采样真峰值样本"));
        }
        let magnitude = sample.abs();
        if magnitude > max_linear {
            max_linear = magnitude;
        }
        if magnitude > ceiling_linear {
            exceeding_count += 1;
        }
    }

    let max_peak_dbtp = if max_linear <= MIN_ENERGY_FLOOR {
        -240.0
    } else {
        20.0 * max_linear.log10()
    };
    let overshoot_db = (max_peak_dbtp - spec.max_true_peak_dbtp).max(0.0);

    let status = if max_peak_dbtp > FULL_SCALE_DBTP {
        TruePeakStatus::ExceedsFullScale {
            peak_dbtp: max_peak_dbtp,
            ceiling_dbtp: spec.max_true_peak_dbtp,
            overshoot_db,
        }
    } else if exceeding_count > 0 {
        TruePeakStatus::ExceedsCeiling {
            peak_dbtp: max_peak_dbtp,
            ceiling_dbtp: spec.max_true_peak_dbtp,
            overshoot_db,
        }
    } else {
        TruePeakStatus::Compliant
    };

    Ok(TruePeakReport {
        max_linear_peak: max_linear,
        max_peak_dbtp,
        ceiling_dbtp: spec.max_true_peak_dbtp,
        overshoot_db,
        exceeding_sample_count: exceeding_count,
        status,
    })
}

pub fn evaluate_compliance(
    momentary_lufs: &[f64],
    short_term_lufs: &[f64],
    oversampled_samples: &[f64],
    spec: &LoudnessGateSpec,
) -> Result<LoudnessComplianceReport, LoudnessGateError> {
    let integrated = integrate_gated_loudness(momentary_lufs, spec)?;
    let lra = compute_loudness_range(short_term_lufs, spec)?;
    let true_peak = evaluate_true_peak(oversampled_samples, spec)?;

    let mut violations = Vec::new();
    match integrated.integrated_lufs {
        None => violations.push(ComplianceViolation::InsufficientActiveAudio),
        Some(actual_lufs) => {
            if (actual_lufs - spec.target_integrated_lufs).abs() > spec.target_tolerance_lu {
                violations.push(ComplianceViolation::IntegratedOutOfRange {
                    actual_lufs,
                    target_lufs: spec.target_integrated_lufs,
                    tolerance_lu: spec.target_tolerance_lu,
                });
            }
        }
    }

    if let Some(actual_lu) = lra.lra_lu
        && actual_lu > spec.max_lra_lu
    {
        violations.push(ComplianceViolation::LraExceeded {
            actual_lu,
            max_lu: spec.max_lra_lu,
        });
    }

    if true_peak.status != TruePeakStatus::Compliant {
        violations.push(ComplianceViolation::TruePeakExceeded {
            actual_dbtp: true_peak.max_peak_dbtp,
            ceiling_dbtp: true_peak.ceiling_dbtp,
            overshoot_db: true_peak.overshoot_db,
        });
    }

    let verdict = if violations.is_empty() {
        ComplianceVerdict::Pass
    } else {
        ComplianceVerdict::Fail(violations)
    };

    Ok(LoudnessComplianceReport {
        integrated,
        lra,
        true_peak,
        verdict,
    })
}

fn mean_energy_lufs(values: &[f64]) -> Result<f64, LoudnessGateError> {
    let mut sum = 0.0;
    for &value in values {
        sum += lufs_to_mean_square(value)?;
    }
    let mean = sum / values.len() as f64;
    Ok(LUFS_SCALE_OFFSET + 10.0 * mean.log10())
}

fn linear_percentile(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = percentile * (sorted.len() - 1) as f64;
    let lower = pos.floor() as usize;
    let upper = pos.ceil() as usize;
    let frac = pos - lower as f64;
    sorted[lower] + (sorted[upper] - sorted[lower]) * frac
}
