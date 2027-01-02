use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    Quadratic,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundRobinMode {
    Sequential,
    NoImmediateRepeat,
    FixedCycle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityZoneSpec {
    pub zone_id: String,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub fade_in_low: u8,
    pub fade_out_high: u8,
    pub round_robin_group: Option<String>,
    pub round_robin_index: u16,
    pub gain_linear: f64,
    pub curve: CrossfadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundRobinGroupSpec {
    pub group_id: String,
    pub mode: RoundRobinMode,
    pub cycle_length: u16,
    pub reset_after_ms: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocitySplitMapSpec {
    pub map_id: String,
    pub zones: Vec<VelocityZoneSpec>,
    pub round_robin_groups: BTreeMap<String, RoundRobinGroupSpec>,
    pub require_full_coverage: bool,
    pub max_overlap_zones: usize,
    pub weight_tolerance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneWeightSample {
    pub zone_id: String,
    pub raw_weight: f64,
    pub normalized_weight: f64,
    pub scaled_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityAuditReport {
    pub covered_velocities: usize,
    pub uncovered_velocities: Vec<u8>,
    pub max_observed_overlap: usize,
    pub overlap_velocities: Vec<u8>,
    pub max_weight_deviation: f64,
    pub round_robin_group_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundRobinSequenceReport {
    pub group_id: String,
    pub triggered_indices: Vec<u16>,
    pub repeat_count: usize,
    pub unused_indices: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocitySplitError {
    EmptyMapId,
    EmptyZoneList,
    InvalidTolerance(f64),
    InvalidMaxOverlap(usize),
    EmptyZoneId(usize),
    DuplicateZoneId(String),
    InvalidVelocityRange {
        zone_id: String,
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidFadeWidth {
        zone_id: String,
        fade_in_low: u8,
        fade_out_high: u8,
        zone_span: u8,
    },
    InvalidGain {
        zone_id: String,
        gain_linear: f64,
    },
    EmptyGroupId,
    InvalidCycleLength {
        group_id: String,
        cycle_length: u16,
    },
    UnknownRoundRobinGroup {
        zone_id: String,
        group_id: String,
    },
    RoundRobinIndexOutOfRange {
        zone_id: String,
        group_id: String,
        index: u16,
        cycle_length: u16,
    },
    MissingRoundRobinIndex {
        group_id: String,
        index: u16,
    },
    UncoveredVelocities {
        count: usize,
        first_velocity: u8,
    },
    OverlapLimitExceeded {
        velocity: u8,
        observed: usize,
        limit: usize,
    },
    WeightSumOutOfTolerance {
        velocity: u8,
        weight_sum: f64,
        deviation: f64,
        tolerance: f64,
    },
    VelocityOutOfRange(u8),
    ZeroTotalWeight,
    SequenceImmediateRepeat {
        group_id: String,
        position: usize,
        index: u16,
    },
    SequenceCycleMismatch {
        group_id: String,
        position: usize,
        expected: u16,
        actual: u16,
    },
}

impl fmt::Display for VelocitySplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMapId => write!(f, "力度分层映射标识不能为空"),
            Self::EmptyZoneList => write!(f, "力度分层区域列表不能为空"),
            Self::InvalidTolerance(val) => {
                write!(f, "交叉淡化权重容差非法：{}（必须为有限正数）", val)
            }
            Self::InvalidMaxOverlap(val) => {
                write!(f, "最大重叠层数非法：{}（至少为 1）", val)
            }
            Self::EmptyZoneId(idx) => write!(f, "第 {} 个力度区域的标识不能为空", idx),
            Self::DuplicateZoneId(id) => write!(f, "力度区域标识重复：{}", id),
            Self::InvalidVelocityRange {
                zone_id,
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "区域 {} 的力度区间非法：[{}, {}]（需满足 1 <= 下限 <= 上限 <= 127）",
                zone_id, min_velocity, max_velocity
            ),
            Self::InvalidFadeWidth {
                zone_id,
                fade_in_low,
                fade_out_high,
                zone_span,
            } => write!(
                f,
                "区域 {} 的淡入淡出宽度非法：淡入 {} + 淡出 {} 超过区间跨度 {}",
                zone_id, fade_in_low, fade_out_high, zone_span
            ),
            Self::InvalidGain {
                zone_id,
                gain_linear,
            } => write!(
                f,
                "区域 {} 的线性增益非法：{}（必须为有限正数）",
                zone_id, gain_linear
            ),
            Self::EmptyGroupId => write!(f, "轮询触发组标识不能为空"),
            Self::InvalidCycleLength {
                group_id,
                cycle_length,
            } => write!(
                f,
                "轮询组 {} 的周期长度非法：{}（至少为 1）",
                group_id, cycle_length
            ),
            Self::UnknownRoundRobinGroup { zone_id, group_id } => {
                write!(f, "区域 {} 引用了未注册的轮询组：{}", zone_id, group_id)
            }
            Self::RoundRobinIndexOutOfRange {
                zone_id,
                group_id,
                index,
                cycle_length,
            } => write!(
                f,
                "区域 {} 在轮询组 {} 中的索引 {} 越界（周期长度 {}）",
                zone_id, group_id, index, cycle_length
            ),
            Self::MissingRoundRobinIndex { group_id, index } => {
                write!(f, "轮询组 {} 缺少必需的轮询槽位索引：{}", group_id, index)
            }
            Self::UncoveredVelocities {
                count,
                first_velocity,
            } => write!(
                f,
                "力度区间覆盖不完整：共缺失 {} 个力度点，首个未覆盖力度为 {}",
                count, first_velocity
            ),
            Self::OverlapLimitExceeded {
                velocity,
                observed,
                limit,
            } => write!(
                f,
                "力度 {} 处重叠区域数为 {}，超过上限 {}",
                velocity, observed, limit
            ),
            Self::WeightSumOutOfTolerance {
                velocity,
                weight_sum,
                deviation,
                tolerance,
            } => write!(
                f,
                "力度 {} 处交叉淡化权重和为 {:.6}，偏差 {:.6} 超过容差 {:.6}",
                velocity, weight_sum, deviation, tolerance
            ),
            Self::VelocityOutOfRange(vel) => {
                write!(f, "采样力度 {} 越界（有效范围 1..=127）", vel)
            }
            Self::ZeroTotalWeight => write!(f, "活跃区域原始权重总和为零，无法执行归一化"),
            Self::SequenceImmediateRepeat {
                group_id,
                position,
                index,
            } => write!(
                f,
                "轮询组 {} 在位置 {} 出现连续重复索引：{}",
                group_id, position, index
            ),
            Self::SequenceCycleMismatch {
                group_id,
                position,
                expected,
                actual,
            } => write!(
                f,
                "轮询组 {} 在位置 {} 索引不匹配：期望 {}，实际 {}",
                group_id, position, expected, actual
            ),
        }
    }
}

impl std::error::Error for VelocitySplitError {}

fn shape_curve(progress: f64, curve: CrossfadeCurve) -> f64 {
    let clamped = progress.clamp(0.0, 1.0);
    match curve {
        CrossfadeCurve::Linear => clamped,
        CrossfadeCurve::EqualPower => (clamped * core::f64::consts::FRAC_PI_2).sin(),
        CrossfadeCurve::Quadratic => clamped * clamped,
        CrossfadeCurve::Exponential => {
            let base = 4.0_f64;
            (base.powf(clamped) - 1.0) / (base - 1.0)
        }
    }
}

fn zone_weight_at(zone: &VelocityZoneSpec, velocity: u8) -> f64 {
    if velocity < zone.min_velocity || velocity > zone.max_velocity {
        return 0.0;
    }
    let fade_in_end = zone.min_velocity.saturating_add(zone.fade_in_low);
    if zone.fade_in_low > 0 && velocity < fade_in_end {
        let ratio = f64::from(velocity - zone.min_velocity) / f64::from(zone.fade_in_low);
        return shape_curve(ratio, zone.curve);
    }
    let fade_out_start = zone.max_velocity.saturating_sub(zone.fade_out_high);
    if zone.fade_out_high > 0 && velocity > fade_out_start {
        let ratio = f64::from(zone.max_velocity - velocity) / f64::from(zone.fade_out_high);
        return shape_curve(ratio, zone.curve);
    }
    1.0
}

pub fn compute_coverage_gaps(zones: &[VelocityZoneSpec]) -> Vec<(u8, u8)> {
    let mut covered = [false; 128];
    for zone in zones {
        let start = zone.min_velocity.max(1);
        let end = zone.max_velocity.min(127);
        if start <= end {
            for vel in start..=end {
                covered[usize::from(vel)] = true;
            }
        }
    }
    let mut gaps = Vec::new();
    let mut current_start: Option<u8> = None;
    for vel in 1_u8..=127_u8 {
        if !covered[usize::from(vel)] {
            if current_start.is_none() {
                current_start = Some(vel);
            }
        } else if let Some(start) = current_start.take() {
            gaps.push((start, vel - 1));
        }
    }
    if let Some(start) = current_start {
        gaps.push((start, 127));
    }
    gaps
}

pub fn normalize_zone_weights(samples: &mut [ZoneWeightSample]) -> Result<f64, VelocitySplitError> {
    let total: f64 = samples.iter().map(|s| s.raw_weight).sum();
    if !total.is_finite() || total <= 0.0 {
        return Err(VelocitySplitError::ZeroTotalWeight);
    }
    for sample in samples.iter_mut() {
        sample.normalized_weight = sample.raw_weight / total;
    }
    Ok(total)
}

pub fn evaluate_velocity_weights(
    spec: &VelocitySplitMapSpec,
    velocity: u8,
) -> Result<Vec<ZoneWeightSample>, VelocitySplitError> {
    if !(1..=127).contains(&velocity) {
        return Err(VelocitySplitError::VelocityOutOfRange(velocity));
    }
    let mut samples = Vec::new();
    for zone in &spec.zones {
        let raw_weight = zone_weight_at(zone, velocity);
        if raw_weight > 0.0 {
            samples.push(ZoneWeightSample {
                zone_id: zone.zone_id.clone(),
                raw_weight,
                normalized_weight: 0.0,
                scaled_gain: raw_weight * zone.gain_linear,
            });
        }
    }
    if !samples.is_empty() {
        normalize_zone_weights(&mut samples)?;
    }
    Ok(samples)
}

pub fn validate_velocity_split_map(
    spec: &VelocitySplitMapSpec,
) -> Result<VelocityAuditReport, Vec<VelocitySplitError>> {
    let mut errors = Vec::new();

    if spec.map_id.trim().is_empty() {
        errors.push(VelocitySplitError::EmptyMapId);
    }
    if spec.zones.is_empty() {
        errors.push(VelocitySplitError::EmptyZoneList);
    }
    if !spec.weight_tolerance.is_finite() || spec.weight_tolerance < 0.0 {
        errors.push(VelocitySplitError::InvalidTolerance(spec.weight_tolerance));
    }
    if spec.max_overlap_zones == 0 {
        errors.push(VelocitySplitError::InvalidMaxOverlap(
            spec.max_overlap_zones,
        ));
    }

    for (key, group) in &spec.round_robin_groups {
        if key.trim().is_empty() || group.group_id.trim().is_empty() {
            errors.push(VelocitySplitError::EmptyGroupId);
        }
        if group.cycle_length == 0 {
            errors.push(VelocitySplitError::InvalidCycleLength {
                group_id: group.group_id.clone(),
                cycle_length: group.cycle_length,
            });
        }
    }

    let mut seen_zone_ids = BTreeSet::new();
    let mut group_indices: BTreeMap<String, BTreeSet<u16>> = BTreeMap::new();
    let mut round_robin_group_counts: BTreeMap<String, usize> = BTreeMap::new();

    for (idx, zone) in spec.zones.iter().enumerate() {
        if zone.zone_id.trim().is_empty() {
            errors.push(VelocitySplitError::EmptyZoneId(idx));
        } else if !seen_zone_ids.insert(zone.zone_id.clone()) {
            errors.push(VelocitySplitError::DuplicateZoneId(zone.zone_id.clone()));
        }

        if zone.min_velocity == 0
            || zone.max_velocity > 127
            || zone.min_velocity > zone.max_velocity
        {
            errors.push(VelocitySplitError::InvalidVelocityRange {
                zone_id: zone.zone_id.clone(),
                min_velocity: zone.min_velocity,
                max_velocity: zone.max_velocity,
            });
        } else {
            let span = zone.max_velocity - zone.min_velocity;
            let fade_sum = u16::from(zone.fade_in_low) + u16::from(zone.fade_out_high);
            if fade_sum > u16::from(span) {
                errors.push(VelocitySplitError::InvalidFadeWidth {
                    zone_id: zone.zone_id.clone(),
                    fade_in_low: zone.fade_in_low,
                    fade_out_high: zone.fade_out_high,
                    zone_span: span,
                });
            }
        }

        if !zone.gain_linear.is_finite() || zone.gain_linear <= 0.0 {
            errors.push(VelocitySplitError::InvalidGain {
                zone_id: zone.zone_id.clone(),
                gain_linear: zone.gain_linear,
            });
        }

        if let Some(group_id) = &zone.round_robin_group {
            match spec.round_robin_groups.get(group_id) {
                Some(group) => {
                    if zone.round_robin_index >= group.cycle_length {
                        errors.push(VelocitySplitError::RoundRobinIndexOutOfRange {
                            zone_id: zone.zone_id.clone(),
                            group_id: group_id.clone(),
                            index: zone.round_robin_index,
                            cycle_length: group.cycle_length,
                        });
                    } else {
                        group_indices
                            .entry(group_id.clone())
                            .or_default()
                            .insert(zone.round_robin_index);
                        *round_robin_group_counts
                            .entry(group_id.clone())
                            .or_insert(0) += 1;
                    }
                }
                None => {
                    errors.push(VelocitySplitError::UnknownRoundRobinGroup {
                        zone_id: zone.zone_id.clone(),
                        group_id: group_id.clone(),
                    });
                }
            }
        }
    }

    for (group_id, group) in &spec.round_robin_groups {
        let present = group_indices.get(group_id);
        for slot in 0..group.cycle_length {
            let exists = present.map(|set| set.contains(&slot)).unwrap_or(false);
            if !exists {
                errors.push(VelocitySplitError::MissingRoundRobinIndex {
                    group_id: group_id.clone(),
                    index: slot,
                });
            }
        }
    }

    let mut uncovered_velocities = Vec::new();
    let mut overlap_velocities = Vec::new();
    let mut max_observed_overlap = 0_usize;
    let mut max_weight_deviation = 0.0_f64;

    if !spec.zones.is_empty() && spec.weight_tolerance.is_finite() && spec.weight_tolerance >= 0.0 {
        for vel in 1_u8..=127_u8 {
            let mut active_count = 0_usize;
            let mut active_linear_sum = 0.0_f64;
            let mut active_power_sum = 0.0_f64;
            let mut all_equal_power = true;
            let mut has_round_robin_group = false;

            for zone in &spec.zones {
                if vel >= zone.min_velocity && vel <= zone.max_velocity {
                    active_count += 1;
                    let weight = zone_weight_at(zone, vel);
                    active_linear_sum += weight;
                    active_power_sum += weight * weight;
                    if zone.curve != CrossfadeCurve::EqualPower {
                        all_equal_power = false;
                    }
                    if zone.round_robin_group.is_some() {
                        has_round_robin_group = true;
                    }
                }
            }

            if active_count == 0 {
                uncovered_velocities.push(vel);
                continue;
            }

            if active_count > max_observed_overlap {
                max_observed_overlap = active_count;
            }
            if active_count > 1 {
                overlap_velocities.push(vel);
            }
            if spec.max_overlap_zones > 0 && active_count > spec.max_overlap_zones {
                errors.push(VelocitySplitError::OverlapLimitExceeded {
                    velocity: vel,
                    observed: active_count,
                    limit: spec.max_overlap_zones,
                });
            }

            if !has_round_robin_group {
                let effective_sum = if all_equal_power {
                    active_power_sum
                } else {
                    active_linear_sum
                };
                let deviation = (effective_sum - 1.0).abs();
                if deviation > max_weight_deviation {
                    max_weight_deviation = deviation;
                }
                if deviation > spec.weight_tolerance {
                    errors.push(VelocitySplitError::WeightSumOutOfTolerance {
                        velocity: vel,
                        weight_sum: effective_sum,
                        deviation,
                        tolerance: spec.weight_tolerance,
                    });
                }
            }
        }
    }

    if spec.require_full_coverage && !uncovered_velocities.is_empty() {
        errors.push(VelocitySplitError::UncoveredVelocities {
            count: uncovered_velocities.len(),
            first_velocity: uncovered_velocities[0],
        });
    }

    if errors.is_empty() {
        Ok(VelocityAuditReport {
            covered_velocities: 127_usize.saturating_sub(uncovered_velocities.len()),
            uncovered_velocities,
            max_observed_overlap,
            overlap_velocities,
            max_weight_deviation,
            round_robin_group_counts,
        })
    } else {
        Err(errors)
    }
}

pub fn plan_round_robin_sequence(
    group: &RoundRobinGroupSpec,
    triggers: usize,
    seed: u64,
) -> Result<RoundRobinSequenceReport, VelocitySplitError> {
    if group.group_id.trim().is_empty() {
        return Err(VelocitySplitError::EmptyGroupId);
    }
    if group.cycle_length == 0 {
        return Err(VelocitySplitError::InvalidCycleLength {
            group_id: group.group_id.clone(),
            cycle_length: group.cycle_length,
        });
    }
    let cycle = u64::from(group.cycle_length);
    let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut triggered_indices = Vec::with_capacity(triggers);
    let mut seen = BTreeSet::new();
    let mut repeat_count = 0_usize;

    for step in 0..triggers {
        let next_idx = match group.mode {
            RoundRobinMode::Sequential | RoundRobinMode::FixedCycle => (step as u64 % cycle) as u16,
            RoundRobinMode::NoImmediateRepeat => {
                if group.cycle_length == 1 {
                    0
                } else {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let mut candidate = ((state >> 32) % cycle) as u16;
                    if let Some(&prev) = triggered_indices.last()
                        && candidate == prev
                    {
                        candidate = ((u64::from(candidate) + 1) % cycle) as u16;
                    }
                    candidate
                }
            }
        };
        if let Some(&prev) = triggered_indices.last()
            && prev == next_idx
        {
            repeat_count += 1;
        }
        seen.insert(next_idx);
        triggered_indices.push(next_idx);
    }

    let mut unused_indices = Vec::new();
    for slot in 0..group.cycle_length {
        if !seen.contains(&slot) {
            unused_indices.push(slot);
        }
    }

    Ok(RoundRobinSequenceReport {
        group_id: group.group_id.clone(),
        triggered_indices,
        repeat_count,
        unused_indices,
    })
}

pub fn validate_round_robin_sequence(
    group: &RoundRobinGroupSpec,
    sequence: &[u16],
) -> Result<(), VelocitySplitError> {
    if group.group_id.trim().is_empty() {
        return Err(VelocitySplitError::EmptyGroupId);
    }
    if group.cycle_length == 0 {
        return Err(VelocitySplitError::InvalidCycleLength {
            group_id: group.group_id.clone(),
            cycle_length: group.cycle_length,
        });
    }

    for (pos, &idx) in sequence.iter().enumerate() {
        if idx >= group.cycle_length {
            return Err(VelocitySplitError::RoundRobinIndexOutOfRange {
                zone_id: String::from("序列"),
                group_id: group.group_id.clone(),
                index: idx,
                cycle_length: group.cycle_length,
            });
        }
        match group.mode {
            RoundRobinMode::Sequential | RoundRobinMode::FixedCycle => {
                let expected = (pos as u64 % u64::from(group.cycle_length)) as u16;
                if idx != expected {
                    return Err(VelocitySplitError::SequenceCycleMismatch {
                        group_id: group.group_id.clone(),
                        position: pos,
                        expected,
                        actual: idx,
                    });
                }
            }
            RoundRobinMode::NoImmediateRepeat => {
                if pos > 0 && group.cycle_length > 1 && sequence[pos - 1] == idx {
                    return Err(VelocitySplitError::SequenceImmediateRepeat {
                        group_id: group.group_id.clone(),
                        position: pos,
                        index: idx,
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
