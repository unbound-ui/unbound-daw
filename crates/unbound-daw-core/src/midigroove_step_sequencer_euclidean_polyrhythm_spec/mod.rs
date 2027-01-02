use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclideanPolyrhythmError {
    ZeroSteps {
        lane_id: String,
    },
    StepsOutOfRange {
        lane_id: String,
        steps: usize,
        max_steps: usize,
    },
    PulsesExceedSteps {
        lane_id: String,
        pulses: usize,
        steps: usize,
    },
    DuplicateLaneId {
        lane_id: String,
    },
    EmptySequencer,
    CycleLengthOverflow {
        left: u64,
        right: u64,
    },
    CycleLengthExceedsLimit {
        cycle_steps: u64,
        max_cycle_steps: u64,
    },
    InvalidAccentVelocity {
        lane_id: String,
        velocity: u8,
    },
    InvalidGhostVelocity {
        lane_id: String,
        velocity: u8,
    },
    VelocityOrderInvalid {
        lane_id: String,
        accent: u8,
        ghost: u8,
    },
    InvalidNoteNumber {
        lane_id: String,
        note_number: u8,
    },
    RotationOffsetOutOfPolicy {
        lane_id: String,
        rotation: i32,
        steps: usize,
    },
    InvalidMeterDenominator {
        denominator: u16,
    },
    ZeroMeterNumerator,
    ZeroMaxStepsLimit,
    ZeroMaxCycleLimit,
}

impl fmt::Display for EuclideanPolyrhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSteps { lane_id } => {
                write!(f, "轨道 {lane_id} 的步数必须大于零")
            }
            Self::StepsOutOfRange {
                lane_id,
                steps,
                max_steps,
            } => {
                write!(f, "轨道 {lane_id} 的步数 {steps} 超过允许上限 {max_steps}")
            }
            Self::PulsesExceedSteps {
                lane_id,
                pulses,
                steps,
            } => {
                write!(f, "轨道 {lane_id} 的脉冲数 {pulses} 不能超过总步数 {steps}")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "存在重复的复节奏轨道标识 {lane_id}")
            }
            Self::EmptySequencer => {
                write!(f, "步进音序器至少需要包含一条轨道")
            }
            Self::CycleLengthOverflow { left, right } => {
                write!(
                    f,
                    "计算步长 {left} 与 {right} 的复节奏最小公倍数时发生整数溢出"
                )
            }
            Self::CycleLengthExceedsLimit {
                cycle_steps,
                max_cycle_steps,
            } => {
                write!(
                    f,
                    "复节奏总循环长度 {cycle_steps} 超过允许上限 {max_cycle_steps}"
                )
            }
            Self::InvalidAccentVelocity { lane_id, velocity } => {
                write!(
                    f,
                    "轨道 {lane_id} 的重音力度 {velocity} 非法，必须位于 1 到 127 之间"
                )
            }
            Self::InvalidGhostVelocity { lane_id, velocity } => {
                write!(
                    f,
                    "轨道 {lane_id} 的弱音力度 {velocity} 非法，必须位于 1 到 127 之间"
                )
            }
            Self::VelocityOrderInvalid {
                lane_id,
                accent,
                ghost,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 的重音力度 {accent} 不能低于弱音力度 {ghost}"
                )
            }
            Self::InvalidNoteNumber {
                lane_id,
                note_number,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 的音高编号 {note_number} 非法，必须位于 0 到 127 之间"
                )
            }
            Self::RotationOffsetOutOfPolicy {
                lane_id,
                rotation,
                steps,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 的旋转偏移 {rotation} 超出步数 {steps} 对应的严格范围"
                )
            }
            Self::InvalidMeterDenominator { denominator } => {
                write!(
                    f,
                    "拍号分母 {denominator} 非法，必须为 1 到 64 之间的 2 的幂次"
                )
            }
            Self::ZeroMeterNumerator => {
                write!(f, "拍号分子必须大于零")
            }
            Self::ZeroMaxStepsLimit => {
                write!(f, "单轨最大步数上限必须大于零")
            }
            Self::ZeroMaxCycleLimit => {
                write!(f, "复节奏最大循环步数上限必须大于零")
            }
        }
    }
}

impl std::error::Error for EuclideanPolyrhythmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationPolicy {
    WrapModulo,
    StrictSignedRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanLaneSpec {
    pub lane_id: String,
    pub steps: usize,
    pub pulses: usize,
    pub rotation: i32,
    pub accent_velocity: u8,
    pub ghost_velocity: u8,
    pub note_number: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPattern {
    pub lane_id: String,
    pub steps: usize,
    pub pulses: usize,
    pub normalized_rotation: usize,
    pub pattern: Vec<bool>,
    pub velocities: Vec<u8>,
    pub note_number: u8,
}

impl EuclideanPattern {
    pub fn active_step_indices(&self) -> Vec<usize> {
        self.pattern
            .iter()
            .enumerate()
            .filter_map(|(idx, active)| if *active { Some(idx) } else { None })
            .collect()
    }

    pub fn trigger_at(&self, global_step: u64) -> Option<u8> {
        if self.steps == 0 {
            return None;
        }
        let local_index = (global_step % self.steps as u64) as usize;
        if self.pattern.get(local_index).copied().unwrap_or(false) {
            self.velocities.get(local_index).copied()
        } else {
            None
        }
    }

    pub fn inter_onset_intervals(&self) -> Vec<usize> {
        let indices = self.active_step_indices();
        if indices.is_empty() {
            return Vec::new();
        }
        let mut intervals = Vec::with_capacity(indices.len());
        for i in 0..indices.len() {
            let current = indices[i];
            let next = if i + 1 < indices.len() {
                indices[i + 1]
            } else {
                indices[0] + self.steps
            };
            intervals.push(next - current);
        }
        intervals
    }

    pub fn density_basis_points(&self) -> u32 {
        if self.steps == 0 {
            return 0;
        }
        let numerator = (self.pulses as u64).saturating_mul(10_000);
        (numerator / self.steps as u64) as u32
    }

    pub fn complement_pattern(&self) -> Vec<bool> {
        self.pattern.iter().map(|active| !*active).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmSequencerSpec {
    pub lanes: Vec<EuclideanLaneSpec>,
    pub max_steps_per_lane: usize,
    pub max_cycle_steps: u64,
    pub rotation_policy: RotationPolicy,
    pub meter_numerator: u16,
    pub meter_denominator: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmValidationReport {
    pub patterns: BTreeMap<String, EuclideanPattern>,
    pub cycle_steps: u64,
    pub per_lane_repetitions: BTreeMap<String, u64>,
    pub pairwise_lcm_steps: BTreeMap<(String, String), u64>,
    pub simultaneous_accent_steps: BTreeSet<u64>,
    pub polymetric_bar_count: Option<u64>,
    pub active_triggers_per_cycle: u64,
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_checked_u64(a: u64, b: u64) -> Result<u64, EuclideanPolyrhythmError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let divisor = gcd_u64(a, b);
    let scaled = a / divisor;
    scaled
        .checked_mul(b)
        .ok_or(EuclideanPolyrhythmError::CycleLengthOverflow { left: a, right: b })
}

pub fn bjorklund_pattern(
    steps: usize,
    pulses: usize,
) -> Result<Vec<bool>, EuclideanPolyrhythmError> {
    if steps == 0 {
        return Err(EuclideanPolyrhythmError::ZeroSteps {
            lane_id: String::from("匿名轨道"),
        });
    }
    if pulses > steps {
        return Err(EuclideanPolyrhythmError::PulsesExceedSteps {
            lane_id: String::from("匿名轨道"),
            pulses,
            steps,
        });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut groups: Vec<Vec<bool>> = Vec::with_capacity(steps);
    for _ in 0..pulses {
        groups.push(vec![true]);
    }
    for _ in 0..(steps - pulses) {
        groups.push(vec![false]);
    }

    let mut head_count = pulses;
    let mut tail_count = steps - pulses;

    while tail_count > 1 {
        let pairs = head_count.min(tail_count);
        for i in 0..pairs {
            if let Some(tail) = groups.pop() {
                groups[i].extend(tail);
            }
        }
        let next_tail = head_count.abs_diff(tail_count);
        head_count = pairs;
        tail_count = next_tail;
    }

    let mut flattened = Vec::with_capacity(steps);
    for group in groups {
        flattened.extend(group);
    }
    Ok(flattened)
}

pub fn normalize_rotation(
    steps: usize,
    rotation: i32,
    policy: RotationPolicy,
    lane_id: &str,
) -> Result<usize, EuclideanPolyrhythmError> {
    if steps == 0 {
        return Err(EuclideanPolyrhythmError::ZeroSteps {
            lane_id: lane_id.to_owned(),
        });
    }
    let steps_i128 = steps as i128;
    let rotation_i128 = i128::from(rotation);

    if policy == RotationPolicy::StrictSignedRange {
        let max_abs = steps_i128 - 1;
        if rotation_i128 < -max_abs || rotation_i128 > max_abs {
            return Err(EuclideanPolyrhythmError::RotationOffsetOutOfPolicy {
                lane_id: lane_id.to_owned(),
                rotation,
                steps,
            });
        }
    }

    Ok(rotation_i128.rem_euclid(steps_i128) as usize)
}

pub fn rotate_pattern_right(pattern: &[bool], shift: usize) -> Vec<bool> {
    let len = pattern.len();
    if len == 0 {
        return Vec::new();
    }
    let normalized = shift % len;
    if normalized == 0 {
        return pattern.to_vec();
    }
    let mut rotated = vec![false; len];
    for (idx, value) in pattern.iter().enumerate() {
        let target = (idx + normalized) % len;
        rotated[target] = *value;
    }
    rotated
}

pub fn build_lane_pattern(
    lane: &EuclideanLaneSpec,
    max_steps: usize,
    policy: RotationPolicy,
) -> Result<EuclideanPattern, EuclideanPolyrhythmError> {
    if lane.steps == 0 {
        return Err(EuclideanPolyrhythmError::ZeroSteps {
            lane_id: lane.lane_id.clone(),
        });
    }
    if lane.steps > max_steps {
        return Err(EuclideanPolyrhythmError::StepsOutOfRange {
            lane_id: lane.lane_id.clone(),
            steps: lane.steps,
            max_steps,
        });
    }
    if lane.pulses > lane.steps {
        return Err(EuclideanPolyrhythmError::PulsesExceedSteps {
            lane_id: lane.lane_id.clone(),
            pulses: lane.pulses,
            steps: lane.steps,
        });
    }
    if lane.accent_velocity == 0 || lane.accent_velocity > 127 {
        return Err(EuclideanPolyrhythmError::InvalidAccentVelocity {
            lane_id: lane.lane_id.clone(),
            velocity: lane.accent_velocity,
        });
    }
    if lane.ghost_velocity == 0 || lane.ghost_velocity > 127 {
        return Err(EuclideanPolyrhythmError::InvalidGhostVelocity {
            lane_id: lane.lane_id.clone(),
            velocity: lane.ghost_velocity,
        });
    }
    if lane.accent_velocity < lane.ghost_velocity {
        return Err(EuclideanPolyrhythmError::VelocityOrderInvalid {
            lane_id: lane.lane_id.clone(),
            accent: lane.accent_velocity,
            ghost: lane.ghost_velocity,
        });
    }
    if lane.note_number > 127 {
        return Err(EuclideanPolyrhythmError::InvalidNoteNumber {
            lane_id: lane.lane_id.clone(),
            note_number: lane.note_number,
        });
    }

    let normalized_rotation = normalize_rotation(lane.steps, lane.rotation, policy, &lane.lane_id)?;
    let base_pattern = bjorklund_pattern(lane.steps, lane.pulses)?;
    let rotated = rotate_pattern_right(&base_pattern, normalized_rotation);

    let mut velocities = Vec::with_capacity(lane.steps);
    let mut seen_first_pulse = false;
    for active in &rotated {
        if *active {
            if !seen_first_pulse {
                velocities.push(lane.accent_velocity);
                seen_first_pulse = true;
            } else {
                velocities.push(lane.ghost_velocity);
            }
        } else {
            velocities.push(0);
        }
    }

    Ok(EuclideanPattern {
        lane_id: lane.lane_id.clone(),
        steps: lane.steps,
        pulses: lane.pulses,
        normalized_rotation,
        pattern: rotated,
        velocities,
        note_number: lane.note_number,
    })
}

pub fn validate_polyrhythm_sequencer(
    spec: &PolyrhythmSequencerSpec,
) -> Result<PolyrhythmValidationReport, EuclideanPolyrhythmError> {
    if spec.max_steps_per_lane == 0 {
        return Err(EuclideanPolyrhythmError::ZeroMaxStepsLimit);
    }
    if spec.max_cycle_steps == 0 {
        return Err(EuclideanPolyrhythmError::ZeroMaxCycleLimit);
    }
    if spec.meter_numerator == 0 {
        return Err(EuclideanPolyrhythmError::ZeroMeterNumerator);
    }
    let valid_denominator = spec.meter_denominator >= 1
        && spec.meter_denominator <= 64
        && spec.meter_denominator.is_power_of_two();
    if !valid_denominator {
        return Err(EuclideanPolyrhythmError::InvalidMeterDenominator {
            denominator: spec.meter_denominator,
        });
    }
    if spec.lanes.is_empty() {
        return Err(EuclideanPolyrhythmError::EmptySequencer);
    }

    let mut patterns: BTreeMap<String, EuclideanPattern> = BTreeMap::new();
    let mut cycle_steps: u64 = 1;

    for lane in &spec.lanes {
        if patterns.contains_key(&lane.lane_id) {
            return Err(EuclideanPolyrhythmError::DuplicateLaneId {
                lane_id: lane.lane_id.clone(),
            });
        }
        let built = build_lane_pattern(lane, spec.max_steps_per_lane, spec.rotation_policy)?;
        cycle_steps = lcm_checked_u64(cycle_steps, built.steps as u64)?;
        if cycle_steps > spec.max_cycle_steps {
            return Err(EuclideanPolyrhythmError::CycleLengthExceedsLimit {
                cycle_steps,
                max_cycle_steps: spec.max_cycle_steps,
            });
        }
        patterns.insert(built.lane_id.clone(), built);
    }

    let mut per_lane_repetitions: BTreeMap<String, u64> = BTreeMap::new();
    let mut active_triggers_per_cycle: u64 = 0;

    for (id, pat) in &patterns {
        let reps = cycle_steps / pat.steps as u64;
        per_lane_repetitions.insert(id.clone(), reps);
        active_triggers_per_cycle =
            active_triggers_per_cycle.saturating_add(reps.saturating_mul(pat.pulses as u64));
    }

    let lane_ids: Vec<String> = patterns.keys().cloned().collect();
    let mut pairwise_lcm_steps: BTreeMap<(String, String), u64> = BTreeMap::new();
    for i in 0..lane_ids.len() {
        for j in (i + 1)..lane_ids.len() {
            let left_id = &lane_ids[i];
            let right_id = &lane_ids[j];
            let left_steps = patterns[left_id].steps as u64;
            let right_steps = patterns[right_id].steps as u64;
            let pair_lcm = lcm_checked_u64(left_steps, right_steps)?;
            pairwise_lcm_steps.insert((left_id.clone(), right_id.clone()), pair_lcm);
        }
    }

    let mut simultaneous_accent_steps: BTreeSet<u64> = BTreeSet::new();
    if patterns.len() >= 2 {
        for step in 0..cycle_steps {
            let mut hit_count: usize = 0;
            for pat in patterns.values() {
                if pat.trigger_at(step).is_some() {
                    hit_count += 1;
                }
            }
            if hit_count >= 2 {
                simultaneous_accent_steps.insert(step);
            }
        }
    }

    let bar_len = u64::from(spec.meter_numerator);
    let polymetric_bar_count = if cycle_steps % bar_len == 0 {
        Some(cycle_steps / bar_len)
    } else {
        None
    };

    Ok(PolyrhythmValidationReport {
        patterns,
        cycle_steps,
        per_lane_repetitions,
        pairwise_lcm_steps,
        simultaneous_accent_steps,
        polymetric_bar_count,
        active_triggers_per_cycle,
    })
}

pub fn collect_cycle_events(
    report: &PolyrhythmValidationReport,
    max_events: usize,
) -> Vec<(u64, BTreeMap<String, u8>)> {
    let mut timeline = Vec::new();
    for step in 0..report.cycle_steps {
        if timeline.len() >= max_events {
            break;
        }
        let mut step_map: BTreeMap<String, u8> = BTreeMap::new();
        for (lane_id, pat) in &report.patterns {
            if let Some(velocity) = pat.trigger_at(step) {
                step_map.insert(lane_id.clone(), velocity);
            }
        }
        if !step_map.is_empty() {
            timeline.push((step, step_map));
        }
    }
    timeline
}

#[cfg(test)]
mod tests;
