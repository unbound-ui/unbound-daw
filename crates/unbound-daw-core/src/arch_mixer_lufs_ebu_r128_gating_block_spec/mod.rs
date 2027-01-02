use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const ABS_GATE_LUFS: f64 = -70.0;
const REL_GATE_OFFSET_LU: f64 = -10.0;
const LUFS_OFFSET: f64 = -0.691;
const DEFAULT_BLOCK_MS: u32 = 400;
const DEFAULT_OVERLAP_PCT: u8 = 75;
const DEFAULT_TARGET_LUFS: f64 = -23.0;
const DEFAULT_TOLERANCE_LU: f64 = 1.0;
const DEFAULT_MAX_BLOCKS: usize = 36000;
const SURROUND_WEIGHT: f64 = 1.41;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl ChannelRole {
    pub fn weight(self) -> f64 {
        match self {
            Self::Lfe => 0.0,
            Self::Left | Self::Right | Self::Center => 1.0,
            Self::LeftSurround
            | Self::RightSurround
            | Self::LeftRear
            | Self::RightRear
            | Self::TopFrontLeft
            | Self::TopFrontRight
            | Self::TopRearLeft
            | Self::TopRearRight => SURROUND_WEIGHT,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前声道",
            Self::Right => "右前声道",
            Self::Center => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::LeftSurround => "左环绕声道",
            Self::RightSurround => "右环绕声道",
            Self::LeftRear => "左后环绕声道",
            Self::RightRear => "右后环绕声道",
            Self::TopFrontLeft => "顶部左前声道",
            Self::TopFrontRight => "顶部右前声道",
            Self::TopRearLeft => "顶部左后声道",
            Self::TopRearRight => "顶部右后声道",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GatingBlockSpec {
    pub sample_rate_hz: u32,
    pub block_duration_ms: u32,
    pub overlap_percent: u8,
    pub absolute_gate_lufs: f64,
    pub relative_gate_offset_lu: f64,
    pub target_integrated_lufs: f64,
    pub tolerance_lu: f64,
    pub max_allowed_blocks: usize,
}

impl Default for GatingBlockSpec {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_duration_ms: DEFAULT_BLOCK_MS,
            overlap_percent: DEFAULT_OVERLAP_PCT,
            absolute_gate_lufs: ABS_GATE_LUFS,
            relative_gate_offset_lu: REL_GATE_OFFSET_LU,
            target_integrated_lufs: DEFAULT_TARGET_LUFS,
            tolerance_lu: DEFAULT_TOLERANCE_LU,
            max_allowed_blocks: DEFAULT_MAX_BLOCKS,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GatingBlock {
    pub block_index: u64,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub channel_energy: BTreeMap<ChannelRole, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GatingBlockAssessment {
    pub block_index: u64,
    pub weighted_energy: f64,
    pub loudness_lufs: Option<f64>,
    pub passed_absolute_gate: bool,
    pub passed_relative_gate: bool,
    pub included_in_integrated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IntegratedLoudnessReport {
    pub total_blocks: usize,
    pub absolute_gated_blocks: usize,
    pub relative_gated_blocks: usize,
    pub relative_threshold_lufs: f64,
    pub ungated_mean_energy: f64,
    pub integrated_lufs: f64,
    pub target_delta_lu: f64,
    pub compliant_with_target: bool,
    pub active_roles: BTreeSet<ChannelRole>,
    pub role_mean_energy: BTreeMap<ChannelRole, f64>,
    pub block_assessments: Vec<GatingBlockAssessment>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GatingAuditError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBlockDuration {
        duration_ms: u32,
    },
    InvalidOverlapPercent {
        overlap_percent: u8,
    },
    InvalidAbsoluteGate {
        value: f64,
    },
    InvalidRelativeOffset {
        value: f64,
    },
    InvalidTargetLoudness {
        value: f64,
    },
    InvalidTolerance {
        value: f64,
    },
    InvalidMaxBlocks {
        max_blocks: usize,
    },
    EmptyBlocks,
    TooManyBlocks {
        count: usize,
        max_allowed: usize,
    },
    NonMonotonicBlockIndex {
        previous: u64,
        current: u64,
    },
    InvalidBlockDurationSamples {
        block_index: u64,
        required: u64,
        actual: u64,
    },
    InvalidBlockStartSample {
        block_index: u64,
        required: u64,
        actual: u64,
    },
    EmptyChannelMap {
        block_index: u64,
    },
    InvalidChannelEnergy {
        block_index: u64,
        role: ChannelRole,
        value: f64,
    },
    NoBlocksAboveAbsoluteGate,
    NoBlocksAboveRelativeGate,
}

impl fmt::Display for GatingAuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率无效：{rate_hz} Hz，必须大于 0 且不超过 384000 Hz")
            }
            Self::InvalidBlockDuration { duration_ms } => {
                write!(f, "门控块时长无效：{duration_ms} ms，必须为 400 ms")
            }
            Self::InvalidOverlapPercent { overlap_percent } => {
                write!(
                    f,
                    "门控块重叠率无效：{overlap_percent}%，必须小于 100% 且可整除块采样数"
                )
            }
            Self::InvalidAbsoluteGate { value } => {
                write!(f, "绝对门限无效：{value}，必须为有限数值且不高于 0 LUFS")
            }
            Self::InvalidRelativeOffset { value } => {
                write!(f, "相对门限偏移无效：{value}，必须为有限负数")
            }
            Self::InvalidTargetLoudness { value } => {
                write!(f, "目标积分响度无效：{value}，必须为有限数值")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "目标响度容差无效：{value}，必须为有限非负数")
            }
            Self::InvalidMaxBlocks { max_blocks } => {
                write!(f, "最大允许门控块数量无效：{max_blocks}，必须大于 0")
            }
            Self::EmptyBlocks => write!(f, "门控块列表为空，无法执行响度积分校验"),
            Self::TooManyBlocks { count, max_allowed } => {
                write!(
                    f,
                    "门控块数量超出上限：收到 {count} 个，最多允许 {max_allowed} 个"
                )
            }
            Self::NonMonotonicBlockIndex { previous, current } => {
                write!(
                    f,
                    "门控块索引未严格递增：前一块 {previous}，当前块 {current}"
                )
            }
            Self::InvalidBlockDurationSamples {
                block_index,
                required,
                actual,
            } => {
                write!(
                    f,
                    "门控块 {block_index} 采样长度不符：要求 {required} 采样，实际 {actual} 采样"
                )
            }
            Self::InvalidBlockStartSample {
                block_index,
                required,
                actual,
            } => {
                write!(
                    f,
                    "门控块 {block_index} 起始采样偏移不符：要求 {required}，实际 {actual}"
                )
            }
            Self::EmptyChannelMap { block_index } => {
                write!(f, "门控块 {block_index} 未包含任何声道能量数据")
            }
            Self::InvalidChannelEnergy {
                block_index,
                role,
                value,
            } => {
                write!(
                    f,
                    "门控块 {block_index} 的{}能量无效：{value}，必须为有限非负数",
                    role.label_zh()
                )
            }
            Self::NoBlocksAboveAbsoluteGate => {
                write!(f, "没有门控块高于绝对门限，无法计算相对门限与积分响度")
            }
            Self::NoBlocksAboveRelativeGate => {
                write!(f, "没有门控块高于相对门限，无法计算积分响度")
            }
        }
    }
}

impl std::error::Error for GatingAuditError {}

pub fn validate_spec(spec: &GatingBlockSpec) -> Result<(), GatingAuditError> {
    if spec.sample_rate_hz == 0 || spec.sample_rate_hz > 384_000 {
        return Err(GatingAuditError::InvalidSampleRate {
            rate_hz: spec.sample_rate_hz,
        });
    }
    if spec.block_duration_ms != DEFAULT_BLOCK_MS {
        return Err(GatingAuditError::InvalidBlockDuration {
            duration_ms: spec.block_duration_ms,
        });
    }
    if spec.overlap_percent >= 100 {
        return Err(GatingAuditError::InvalidOverlapPercent {
            overlap_percent: spec.overlap_percent,
        });
    }
    if !spec.absolute_gate_lufs.is_finite() || spec.absolute_gate_lufs > 0.0 {
        return Err(GatingAuditError::InvalidAbsoluteGate {
            value: spec.absolute_gate_lufs,
        });
    }
    if !spec.relative_gate_offset_lu.is_finite() || spec.relative_gate_offset_lu >= 0.0 {
        return Err(GatingAuditError::InvalidRelativeOffset {
            value: spec.relative_gate_offset_lu,
        });
    }
    if !spec.target_integrated_lufs.is_finite() {
        return Err(GatingAuditError::InvalidTargetLoudness {
            value: spec.target_integrated_lufs,
        });
    }
    if !spec.tolerance_lu.is_finite() || spec.tolerance_lu < 0.0 {
        return Err(GatingAuditError::InvalidTolerance {
            value: spec.tolerance_lu,
        });
    }
    if spec.max_allowed_blocks == 0 {
        return Err(GatingAuditError::InvalidMaxBlocks {
            max_blocks: spec.max_allowed_blocks,
        });
    }
    let _ = block_and_hop_samples(spec)?;
    Ok(())
}

pub fn block_and_hop_samples(spec: &GatingBlockSpec) -> Result<(u64, u64), GatingAuditError> {
    if spec.sample_rate_hz == 0 || spec.sample_rate_hz > 384_000 {
        return Err(GatingAuditError::InvalidSampleRate {
            rate_hz: spec.sample_rate_hz,
        });
    }
    let block_samples =
        (u64::from(spec.sample_rate_hz) * u64::from(spec.block_duration_ms)) / 1_000;
    if block_samples == 0 {
        return Err(GatingAuditError::InvalidBlockDuration {
            duration_ms: spec.block_duration_ms,
        });
    }
    let step_pct = u64::from(100 - spec.overlap_percent);
    if step_pct == 0 || (block_samples * step_pct) % 100 != 0 {
        return Err(GatingAuditError::InvalidOverlapPercent {
            overlap_percent: spec.overlap_percent,
        });
    }
    let hop_samples = (block_samples * step_pct) / 100;
    Ok((block_samples, hop_samples))
}

pub fn energy_to_lufs(weighted_energy: f64) -> Option<f64> {
    if !weighted_energy.is_finite() || weighted_energy <= 0.0 {
        return None;
    }
    Some(LUFS_OFFSET + 10.0 * weighted_energy.log10())
}

pub fn lufs_to_energy(lufs: f64) -> Option<f64> {
    if !lufs.is_finite() {
        return None;
    }
    let energy = 10.0_f64.powf((lufs - LUFS_OFFSET) / 10.0);
    if energy.is_finite() && energy > 0.0 {
        Some(energy)
    } else {
        None
    }
}

pub fn evaluate_block_weighted_energy(block: &GatingBlock) -> Result<f64, GatingAuditError> {
    if block.channel_energy.is_empty() {
        return Err(GatingAuditError::EmptyChannelMap {
            block_index: block.block_index,
        });
    }
    let mut sum = 0.0;
    for (&role, &energy) in &block.channel_energy {
        if !energy.is_finite() || energy < 0.0 {
            return Err(GatingAuditError::InvalidChannelEnergy {
                block_index: block.block_index,
                role,
                value: energy,
            });
        }
        sum += role.weight() * energy;
    }
    Ok(sum)
}

pub fn audit_integrated_loudness(
    spec: &GatingBlockSpec,
    blocks: &[GatingBlock],
) -> Result<IntegratedLoudnessReport, GatingAuditError> {
    validate_spec(spec)?;
    if blocks.is_empty() {
        return Err(GatingAuditError::EmptyBlocks);
    }
    if blocks.len() > spec.max_allowed_blocks {
        return Err(GatingAuditError::TooManyBlocks {
            count: blocks.len(),
            max_allowed: spec.max_allowed_blocks,
        });
    }

    let (block_samples, hop_samples) = block_and_hop_samples(spec)?;
    let mut active_roles = BTreeSet::new();
    let mut role_energy_totals: BTreeMap<ChannelRole, f64> = BTreeMap::new();
    let mut role_counts: BTreeMap<ChannelRole, usize> = BTreeMap::new();
    let mut weighted_energies = Vec::with_capacity(blocks.len());
    let mut loudness_values = Vec::with_capacity(blocks.len());
    let mut abs_passed_flags = Vec::with_capacity(blocks.len());

    let mut previous_index: Option<u64> = None;
    let first_start = blocks[0].start_sample;
    let mut abs_sum = 0.0;
    let mut abs_count = 0_usize;

    for block in blocks {
        if let Some(prev) = previous_index {
            if block.block_index <= prev {
                return Err(GatingAuditError::NonMonotonicBlockIndex {
                    previous: prev,
                    current: block.block_index,
                });
            }
        }
        let target_start = first_start + (block.block_index - blocks[0].block_index) * hop_samples;
        if block.start_sample != target_start {
            return Err(GatingAuditError::InvalidBlockStartSample {
                block_index: block.block_index,
                required: target_start,
                actual: block.start_sample,
            });
        }
        if block.duration_samples != block_samples {
            return Err(GatingAuditError::InvalidBlockDurationSamples {
                block_index: block.block_index,
                required: block_samples,
                actual: block.duration_samples,
            });
        }

        let weighted = evaluate_block_weighted_energy(block)?;
        let loudness = energy_to_lufs(weighted);
        let passed_abs = loudness.is_some_and(|val| val > spec.absolute_gate_lufs);

        if passed_abs {
            abs_sum += weighted;
            abs_count += 1;
        }

        for (&role, &energy) in &block.channel_energy {
            active_roles.insert(role);
            *role_energy_totals.entry(role).or_insert(0.0) += energy;
            *role_counts.entry(role).or_insert(0) += 1;
        }

        weighted_energies.push(weighted);
        loudness_values.push(loudness);
        abs_passed_flags.push(passed_abs);
        previous_index = Some(block.block_index);
    }

    if abs_count == 0 {
        return Err(GatingAuditError::NoBlocksAboveAbsoluteGate);
    }

    let ungated_mean_energy = abs_sum / (abs_count as f64);
    let abs_mean_lufs =
        energy_to_lufs(ungated_mean_energy).ok_or(GatingAuditError::NoBlocksAboveAbsoluteGate)?;
    let relative_threshold_lufs = abs_mean_lufs + spec.relative_gate_offset_lu;

    let mut rel_sum = 0.0;
    let mut rel_count = 0_usize;
    let mut assessments = Vec::with_capacity(blocks.len());

    for idx in 0..blocks.len() {
        let passed_abs = abs_passed_flags[idx];
        let loudness = loudness_values[idx];
        let passed_rel = passed_abs && loudness.is_some_and(|val| val > relative_threshold_lufs);
        if passed_rel {
            rel_sum += weighted_energies[idx];
            rel_count += 1;
        }
        assessments.push(GatingBlockAssessment {
            block_index: blocks[idx].block_index,
            weighted_energy: weighted_energies[idx],
            loudness_lufs: loudness,
            passed_absolute_gate: passed_abs,
            passed_relative_gate: passed_rel,
            included_in_integrated: passed_rel,
        });
    }

    if rel_count == 0 {
        return Err(GatingAuditError::NoBlocksAboveRelativeGate);
    }

    let integrated_energy = rel_sum / (rel_count as f64);
    let integrated_lufs =
        energy_to_lufs(integrated_energy).ok_or(GatingAuditError::NoBlocksAboveRelativeGate)?;
    let target_delta_lu = integrated_lufs - spec.target_integrated_lufs;
    let compliant_with_target = target_delta_lu.abs() <= spec.tolerance_lu;

    let mut role_mean_energy = BTreeMap::new();
    for (role, total) in role_energy_totals {
        let count = match role_counts.get(&role) {
            Some(&value) if value > 0 => value,
            _ => 1,
        };
        role_mean_energy.insert(role, total / (count as f64));
    }

    Ok(IntegratedLoudnessReport {
        total_blocks: blocks.len(),
        absolute_gated_blocks: blocks.len() - abs_count,
        relative_gated_blocks: abs_count - rel_count,
        relative_threshold_lufs,
        ungated_mean_energy,
        integrated_lufs,
        target_delta_lu,
        compliant_with_target,
        active_roles,
        role_mean_energy,
        block_assessments: assessments,
    })
}

#[cfg(test)]
mod tests;
