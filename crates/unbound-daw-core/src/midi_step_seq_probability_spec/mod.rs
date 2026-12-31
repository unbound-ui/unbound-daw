use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MAX_STEP_COUNT: usize = 256;
const MAX_STEP_DURATION_TICKS: u64 = PPQ * 4;
const MAX_TIMING_OFFSET_TICKS: i64 = (PPQ as i64) / 2;
const MAX_PROBABILITY_PERMILLE: u16 = 1_000;
const MAX_RATCHET_COUNT: u8 = 16;
const MIN_GATE_PERMILLE: u16 = 50;
const MAX_GATE_PERMILLE: u16 = 1_000;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MAX_HUMANIZE_VELOCITY: u8 = 64;
const MAX_MIDI_VALUE: u8 = 127;
const TAG_PROBABILITY: u64 = 0x5052_4f42_0000_0001;
const TAG_HUMANIZE_TIME: u64 = 0x4855_4d54_0000_0002;
const TAG_HUMANIZE_VEL: u64 = 0x4855_4d56_0000_0003;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepSeqProbError {
    InvalidPatternStepCount {
        step_count: usize,
    },
    InvalidStepDurationTicks {
        ticks: u64,
    },
    StepIndexOutOfRange {
        step_index: usize,
        step_count: usize,
    },
    InvalidProbabilityPermille {
        value: u16,
    },
    InvalidTrigRatio {
        hit: u16,
        period: u16,
    },
    InvalidRatchetCount {
        count: u8,
    },
    InvalidGatePermille {
        value: u16,
    },
    InvalidMicroOffsetTicks {
        offset: i64,
        max_abs: i64,
    },
    InvalidSwingPermille {
        value: u16,
    },
    InvalidHumanizeTicks {
        ticks: u32,
        max_ticks: i64,
    },
    InvalidHumanizeVelocity {
        amount: u8,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidMidiVelocity {
        velocity: u8,
    },
    DuplicateStepIndex {
        step_index: usize,
    },
    InvalidLoopCount {
        loop_count: u64,
    },
}

impl fmt::Display for StepSeqProbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPatternStepCount { step_count } => {
                write!(
                    f,
                    "步进总数无效：{step_count}，允许范围为 1 至 {MAX_STEP_COUNT}"
                )
            }
            Self::InvalidStepDurationTicks { ticks } => {
                write!(
                    f,
                    "单步时长无效：{ticks} tick，允许范围为 1 至 {MAX_STEP_DURATION_TICKS} tick"
                )
            }
            Self::StepIndexOutOfRange {
                step_index,
                step_count,
            } => {
                write!(
                    f,
                    "步进索引越界：{step_index}，当前音序长度仅支持 0 至 {}",
                    step_count.saturating_sub(1)
                )
            }
            Self::InvalidProbabilityPermille { value } => {
                write!(
                    f,
                    "触发概率千分比无效：{value}，允许范围为 0 至 {MAX_PROBABILITY_PERMILLE}"
                )
            }
            Self::InvalidTrigRatio { hit, period } => {
                write!(
                    f,
                    "条件触发比例无效：{hit}:{period}，要求 1 <= 命中轮次 <= 周期"
                )
            }
            Self::InvalidRatchetCount { count } => {
                write!(
                    f,
                    "连击次数无效：{count}，允许范围为 1 至 {MAX_RATCHET_COUNT}"
                )
            }
            Self::InvalidGatePermille { value } => {
                write!(
                    f,
                    "连击门限千分比无效：{value}，允许范围为 {MIN_GATE_PERMILLE} 至 {MAX_GATE_PERMILLE}"
                )
            }
            Self::InvalidMicroOffsetTicks { offset, max_abs } => {
                write!(
                    f,
                    "微偏移无效：{offset} tick，允许范围为 -{max_abs} 至 {max_abs} tick"
                )
            }
            Self::InvalidSwingPermille { value } => {
                write!(
                    f,
                    "摇摆千分比无效：{value}，允许范围为 {MIN_SWING_PERMILLE} 至 {MAX_SWING_PERMILLE}"
                )
            }
            Self::InvalidHumanizeTicks { ticks, max_ticks } => {
                write!(
                    f,
                    "人性化时间抖动无效：{ticks} tick，允许范围为 0 至 {max_ticks} tick"
                )
            }
            Self::InvalidHumanizeVelocity { amount } => {
                write!(
                    f,
                    "人性化力度抖动无效：{amount}，允许范围为 0 至 {MAX_HUMANIZE_VELOCITY}"
                )
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(
                    f,
                    "MIDI 音高无效：{pitch}，允许范围为 0 至 {MAX_MIDI_VALUE}"
                )
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(
                    f,
                    "MIDI 力度无效：{velocity}，允许范围为 1 至 {MAX_MIDI_VALUE}"
                )
            }
            Self::DuplicateStepIndex { step_index } => {
                write!(f, "步进索引重复：{step_index}，同一步进仅允许出现一次")
            }
            Self::InvalidLoopCount { loop_count } => {
                write!(f, "循环轮数无效：{loop_count}，必须大于 0")
            }
        }
    }
}

impl Error for StepSeqProbError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrigCondition {
    Always,
    Fill,
    NotFill,
    First,
    NotFirst,
    Ratio { hit: u16, period: u16 },
}

impl TrigCondition {
    pub fn validate(&self) -> Result<(), StepSeqProbError> {
        match *self {
            Self::Ratio { hit, period } => {
                if period == 0 || hit == 0 || hit > period {
                    return Err(StepSeqProbError::InvalidTrigRatio { hit, period });
                }
                Ok(())
            }
            Self::Always | Self::Fill | Self::NotFill | Self::First | Self::NotFirst => Ok(()),
        }
    }

    pub fn matches(&self, loop_index: u64, fill_active: bool) -> Result<bool, StepSeqProbError> {
        self.validate()?;
        let matched = match *self {
            Self::Always => true,
            Self::Fill => fill_active,
            Self::NotFill => !fill_active,
            Self::First => loop_index == 0,
            Self::NotFirst => loop_index > 0,
            Self::Ratio { hit, period } => {
                let cycle_pos = (loop_index % u64::from(period)) + 1;
                cycle_pos == u64::from(hit)
            }
        };
        Ok(matched)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatchetCurve {
    Flat,
    Decay,
    Crescendo,
    AccentFirst,
    AccentLast,
}

impl RatchetCurve {
    pub fn velocity_for(&self, base_velocity: u8, ratchet_index: u8, ratchet_count: u8) -> u8 {
        if ratchet_count <= 1 {
            return base_velocity.clamp(1, MAX_MIDI_VALUE);
        }
        let base = u32::from(base_velocity.clamp(1, MAX_MIDI_VALUE));
        let idx = u32::from(ratchet_index);
        let last = u32::from(ratchet_count - 1);
        let scaled = match self {
            Self::Flat => base,
            Self::Decay => {
                let factor = 1_000 - (550 * idx) / last;
                (base * factor + 500) / 1_000
            }
            Self::Crescendo => {
                let factor = 450 + (550 * idx) / last;
                (base * factor + 500) / 1_000
            }
            Self::AccentFirst => {
                if ratchet_index == 0 {
                    base
                } else {
                    (base * 650 + 500) / 1_000
                }
            }
            Self::AccentLast => {
                if ratchet_index == ratchet_count - 1 {
                    base
                } else {
                    (base * 650 + 500) / 1_000
                }
            }
        };
        scaled.clamp(1, u32::from(MAX_MIDI_VALUE)) as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbabilityStep {
    pub step_index: usize,
    pub enabled: bool,
    pub pitch: u8,
    pub velocity: u8,
    pub probability_permille: u16,
    pub condition: TrigCondition,
    pub ratchet_count: u8,
    pub ratchet_curve: RatchetCurve,
    pub gate_permille: u16,
    pub micro_offset_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternProbSpec {
    pub lane_id: u64,
    pub step_count: usize,
    pub step_duration_ticks: u64,
    pub swing_permille: u16,
    pub humanize_timing_ticks: u32,
    pub humanize_velocity_amount: u8,
    pub seed: u64,
    pub steps: Vec<ProbabilityStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStepEvent {
    pub loop_index: u64,
    pub step_index: usize,
    pub ratchet_index: u8,
    pub ratchet_count: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub applied_micro_offset_ticks: i64,
    pub applied_swing_ticks: i64,
    pub applied_humanize_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationSummary {
    pub loops_evaluated: u64,
    pub candidate_steps: usize,
    pub condition_skipped: usize,
    pub probability_skipped: usize,
    pub triggered_steps: usize,
    pub emitted_events: usize,
    pub clamped_start_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationReport {
    pub events: Vec<ResolvedStepEvent>,
    pub summary: EvaluationSummary,
}

pub fn splitmix64(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn deterministic_step_hash(
    seed: u64,
    lane_id: u64,
    step_index: usize,
    loop_index: u64,
    channel_tag: u64,
) -> u64 {
    let mut acc = splitmix64(seed);
    acc = splitmix64(acc ^ lane_id);
    acc = splitmix64(acc ^ (step_index as u64));
    acc = splitmix64(acc ^ loop_index);
    splitmix64(acc ^ channel_tag)
}

pub fn probability_hits(
    seed: u64,
    lane_id: u64,
    step_index: usize,
    loop_index: u64,
    probability_permille: u16,
) -> Result<bool, StepSeqProbError> {
    if probability_permille > MAX_PROBABILITY_PERMILLE {
        return Err(StepSeqProbError::InvalidProbabilityPermille {
            value: probability_permille,
        });
    }
    if probability_permille == 0 {
        return Ok(false);
    }
    if probability_permille == MAX_PROBABILITY_PERMILLE {
        return Ok(true);
    }
    let roll = deterministic_step_hash(seed, lane_id, step_index, loop_index, TAG_PROBABILITY)
        % u64::from(MAX_PROBABILITY_PERMILLE);
    Ok(roll < u64::from(probability_permille))
}

pub fn compute_swing_ticks(
    step_index: usize,
    step_duration_ticks: u64,
    swing_permille: u16,
) -> Result<i64, StepSeqProbError> {
    if step_duration_ticks == 0 || step_duration_ticks > MAX_STEP_DURATION_TICKS {
        return Err(StepSeqProbError::InvalidStepDurationTicks {
            ticks: step_duration_ticks,
        });
    }
    if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&swing_permille) {
        return Err(StepSeqProbError::InvalidSwingPermille {
            value: swing_permille,
        });
    }
    if step_index % 2 == 0 || swing_permille == MIN_SWING_PERMILLE {
        return Ok(0);
    }
    let delta_permille = i64::from(swing_permille - MIN_SWING_PERMILLE);
    let pair_ticks = (step_duration_ticks as i64) * 2;
    Ok((pair_ticks * delta_permille) / 1_000)
}

pub fn validate_pattern(spec: &PatternProbSpec) -> Result<(), StepSeqProbError> {
    if spec.step_count == 0 || spec.step_count > MAX_STEP_COUNT {
        return Err(StepSeqProbError::InvalidPatternStepCount {
            step_count: spec.step_count,
        });
    }
    if spec.step_duration_ticks == 0 || spec.step_duration_ticks > MAX_STEP_DURATION_TICKS {
        return Err(StepSeqProbError::InvalidStepDurationTicks {
            ticks: spec.step_duration_ticks,
        });
    }
    if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&spec.swing_permille) {
        return Err(StepSeqProbError::InvalidSwingPermille {
            value: spec.swing_permille,
        });
    }
    if i64::from(spec.humanize_timing_ticks) > MAX_TIMING_OFFSET_TICKS {
        return Err(StepSeqProbError::InvalidHumanizeTicks {
            ticks: spec.humanize_timing_ticks,
            max_ticks: MAX_TIMING_OFFSET_TICKS,
        });
    }
    if spec.humanize_velocity_amount > MAX_HUMANIZE_VELOCITY {
        return Err(StepSeqProbError::InvalidHumanizeVelocity {
            amount: spec.humanize_velocity_amount,
        });
    }

    let mut seen = BTreeSet::new();
    for step in &spec.steps {
        if step.step_index >= spec.step_count {
            return Err(StepSeqProbError::StepIndexOutOfRange {
                step_index: step.step_index,
                step_count: spec.step_count,
            });
        }
        if !seen.insert(step.step_index) {
            return Err(StepSeqProbError::DuplicateStepIndex {
                step_index: step.step_index,
            });
        }
        if step.pitch > MAX_MIDI_VALUE {
            return Err(StepSeqProbError::InvalidMidiPitch { pitch: step.pitch });
        }
        if step.velocity == 0 || step.velocity > MAX_MIDI_VALUE {
            return Err(StepSeqProbError::InvalidMidiVelocity {
                velocity: step.velocity,
            });
        }
        if step.probability_permille > MAX_PROBABILITY_PERMILLE {
            return Err(StepSeqProbError::InvalidProbabilityPermille {
                value: step.probability_permille,
            });
        }
        step.condition.validate()?;
        if step.ratchet_count == 0 || step.ratchet_count > MAX_RATCHET_COUNT {
            return Err(StepSeqProbError::InvalidRatchetCount {
                count: step.ratchet_count,
            });
        }
        if !(MIN_GATE_PERMILLE..=MAX_GATE_PERMILLE).contains(&step.gate_permille) {
            return Err(StepSeqProbError::InvalidGatePermille {
                value: step.gate_permille,
            });
        }
        if step.micro_offset_ticks.abs() > MAX_TIMING_OFFSET_TICKS {
            return Err(StepSeqProbError::InvalidMicroOffsetTicks {
                offset: step.micro_offset_ticks,
                max_abs: MAX_TIMING_OFFSET_TICKS,
            });
        }
    }
    Ok(())
}

fn signed_jitter(hash: u64, amplitude: u64) -> i64 {
    if amplitude == 0 {
        return 0;
    }
    let span = amplitude * 2 + 1;
    let bucket = (hash % span) as i64;
    bucket - (amplitude as i64)
}

pub fn evaluate_pattern(
    spec: &PatternProbSpec,
    loop_count: u64,
    fill_active: bool,
) -> Result<EvaluationReport, StepSeqProbError> {
    if loop_count == 0 {
        return Err(StepSeqProbError::InvalidLoopCount { loop_count });
    }
    validate_pattern(spec)?;

    let pattern_len_ticks = (spec.step_count as u64).saturating_mul(spec.step_duration_ticks);
    let mut events = Vec::new();
    let mut candidate_steps = 0usize;
    let mut condition_skipped = 0usize;
    let mut probability_skipped = 0usize;
    let mut triggered_steps = 0usize;
    let mut clamped_start_count = 0usize;

    let mut ordered_steps: Vec<&ProbabilityStep> = spec.steps.iter().collect();
    ordered_steps.sort_by_key(|step| step.step_index);

    for loop_index in 0..loop_count {
        let loop_base_tick = loop_index.saturating_mul(pattern_len_ticks);
        for step in &ordered_steps {
            if !step.enabled {
                continue;
            }
            candidate_steps += 1;

            if !step.condition.matches(loop_index, fill_active)? {
                condition_skipped += 1;
                continue;
            }
            if !probability_hits(
                spec.seed,
                spec.lane_id,
                step.step_index,
                loop_index,
                step.probability_permille,
            )? {
                probability_skipped += 1;
                continue;
            }

            triggered_steps += 1;
            let swing_ticks = compute_swing_ticks(
                step.step_index,
                spec.step_duration_ticks,
                spec.swing_permille,
            )?;
            let humanize_time_hash = deterministic_step_hash(
                spec.seed,
                spec.lane_id,
                step.step_index,
                loop_index,
                TAG_HUMANIZE_TIME,
            );
            let humanize_vel_hash = deterministic_step_hash(
                spec.seed,
                spec.lane_id,
                step.step_index,
                loop_index,
                TAG_HUMANIZE_VEL,
            );
            let humanize_ticks =
                signed_jitter(humanize_time_hash, u64::from(spec.humanize_timing_ticks));
            let humanize_vel =
                signed_jitter(humanize_vel_hash, u64::from(spec.humanize_velocity_amount));
            let shifted_base_velocity =
                (i64::from(step.velocity) + humanize_vel).clamp(1, i64::from(MAX_MIDI_VALUE)) as u8;

            let nominal_start = loop_base_tick
                .saturating_add((step.step_index as u64).saturating_mul(spec.step_duration_ticks));
            let total_offset = step
                .micro_offset_ticks
                .saturating_add(swing_ticks)
                .saturating_add(humanize_ticks);
            let raw_start = (nominal_start as i128) + (total_offset as i128);
            let effective_start = if raw_start < 0 {
                clamped_start_count += 1;
                0u64
            } else {
                raw_start.min(u64::MAX as i128) as u64
            };

            let ratchet_count_u64 = u64::from(step.ratchet_count);
            let base_slot = spec.step_duration_ticks / ratchet_count_u64;
            let remainder = spec.step_duration_ticks % ratchet_count_u64;
            let mut cursor = effective_start;

            for ratchet_index in 0..step.ratchet_count {
                let extra = if u64::from(ratchet_index) < remainder {
                    1
                } else {
                    0
                };
                let slot_ticks = base_slot.saturating_add(extra).max(1);
                let duration_ticks =
                    ((slot_ticks.saturating_mul(u64::from(step.gate_permille))) / 1_000).max(1);
                let velocity = step.ratchet_curve.velocity_for(
                    shifted_base_velocity,
                    ratchet_index,
                    step.ratchet_count,
                );
                events.push(ResolvedStepEvent {
                    loop_index,
                    step_index: step.step_index,
                    ratchet_index,
                    ratchet_count: step.ratchet_count,
                    pitch: step.pitch,
                    velocity,
                    start_tick: cursor,
                    duration_ticks,
                    applied_micro_offset_ticks: step.micro_offset_ticks,
                    applied_swing_ticks: swing_ticks,
                    applied_humanize_ticks: humanize_ticks,
                });
                cursor = cursor.saturating_add(slot_ticks);
            }
        }
    }

    events.sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.step_index, ev.ratchet_index));
    let emitted_events = events.len();
    Ok(EvaluationReport {
        events,
        summary: EvaluationSummary {
            loops_evaluated: loop_count,
            candidate_steps,
            condition_skipped,
            probability_skipped,
            triggered_steps,
            emitted_events,
            clamped_start_count,
        },
    })
}

pub fn summarize_step_trigger_counts(report: &EvaluationReport) -> BTreeMap<usize, usize> {
    let mut counts = BTreeMap::new();
    for event in &report.events {
        if event.ratchet_index == 0 {
            let entry = counts.entry(event.step_index).or_insert(0);
            *entry += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests;
