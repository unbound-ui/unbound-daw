use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_EUCLID_STEPS: usize = 256;
const MAX_VOICES: usize = 16;
const MAX_ALIGNMENT_STEPS: usize = 65_536;
const MAX_ALIGNMENT_TICKS: u64 = 983_040;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn max_euclid_steps() -> usize {
    MAX_EUCLID_STEPS
}

pub fn max_voices() -> usize {
    MAX_VOICES
}

pub fn max_alignment_steps() -> usize {
    MAX_ALIGNMENT_STEPS
}

pub fn max_alignment_ticks() -> u64 {
    MAX_ALIGNMENT_TICKS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclidBjorkError {
    EmptySteps,
    StepsOutOfRange { steps: usize, max_steps: usize },
    PulsesExceedSteps { pulses: usize, steps: usize },
    InvalidStepTicks { step_ticks: u64 },
    InvalidVelocity { velocity: u8 },
    EmptyVoices,
    TooManyVoices { count: usize, max_voices: usize },
    DuplicateVoiceId { voice_id: u16 },
    ArithmeticOverflow { context: &'static str },
    AlignmentStepLimitExceeded { total_steps: u64, limit: usize },
    AlignmentTickLimitExceeded { total_ticks: u64, limit: u64 },
}

impl fmt::Display for EuclidBjorkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySteps => write!(f, "欧几里得步数必须大于 0"),
            Self::StepsOutOfRange { steps, max_steps } => {
                write!(f, "欧几里得步数 {steps} 超出上限 {max_steps}")
            }
            Self::PulsesExceedSteps { pulses, steps } => {
                write!(f, "脉冲数 {pulses} 不能大于步数 {steps}")
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "单步时值 tick 数无效：{step_ticks}，必须大于 0")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值无效：{velocity}，合法范围为 1..=127")
            }
            Self::EmptyVoices => write!(f, "多声部对齐声部列表不能为空"),
            Self::TooManyVoices { count, max_voices } => {
                write!(f, "声部数量 {count} 超出上限 {max_voices}")
            }
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "声部编号重复：{voice_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数算术溢出：{context}")
            }
            Self::AlignmentStepLimitExceeded { total_steps, limit } => {
                write!(f, "多声部最小公倍步数 {total_steps} 超出上限 {limit}")
            }
            Self::AlignmentTickLimitExceeded { total_ticks, limit } => {
                write!(f, "多声部最小公倍周期 {total_ticks} tick 超出上限 {limit}")
            }
        }
    }
}

impl std::error::Error for EuclidBjorkError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclidParams {
    pub pulses: usize,
    pub steps: usize,
    pub rotation: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclidPattern {
    pub pulses: usize,
    pub steps: usize,
    pub rotation: i32,
    pub normalized_rotation: usize,
    pub hits: Vec<bool>,
    pub hit_indices: Vec<usize>,
    pub inter_onset_intervals: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceConfig {
    pub voice_id: u16,
    pub pulses: usize,
    pub steps: usize,
    pub rotation: i32,
    pub step_ticks: u64,
    pub velocity: u8,
    pub accent_downbeat_velocity: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceAlignedEvent {
    pub voice_id: u16,
    pub tick: u64,
    pub cycle_index: u64,
    pub step_in_cycle: usize,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmAlignment {
    pub cycle_ticks: u64,
    pub step_lcm: u64,
    pub voice_cycles: BTreeMap<u16, u64>,
    pub voice_patterns: BTreeMap<u16, EuclidPattern>,
    pub tick_events: BTreeMap<u64, Vec<VoiceAlignedEvent>>,
    pub unison_ticks: BTreeSet<u64>,
    pub all_voice_convergence_ticks: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDescriptor {
    pub name: &'static str,
    pub pulses: usize,
    pub steps: usize,
    pub rotation: i32,
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u64(a: u64, b: u64) -> Result<u64, EuclidBjorkError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u64(a, b);
    let reduced = a / g;
    reduced
        .checked_mul(b)
        .ok_or(EuclidBjorkError::ArithmeticOverflow {
            context: "最小公倍数计算",
        })
}

pub fn normalize_rotation(rotation: i32, steps: usize) -> Result<usize, EuclidBjorkError> {
    if steps == 0 {
        return Err(EuclidBjorkError::EmptySteps);
    }
    let modulus = i64::try_from(steps).map_err(|_| EuclidBjorkError::ArithmeticOverflow {
        context: "步数转有符号整数",
    })?;
    let rem = i64::from(rotation).rem_euclid(modulus);
    usize::try_from(rem).map_err(|_| EuclidBjorkError::ArithmeticOverflow {
        context: "相位旋转取模结果转换",
    })
}

pub fn bjorklund_steps(pulses: usize, steps: usize) -> Result<Vec<bool>, EuclidBjorkError> {
    if steps == 0 {
        return Err(EuclidBjorkError::EmptySteps);
    }
    if steps > MAX_EUCLID_STEPS {
        return Err(EuclidBjorkError::StepsOutOfRange {
            steps,
            max_steps: MAX_EUCLID_STEPS,
        });
    }
    if pulses > steps {
        return Err(EuclidBjorkError::PulsesExceedSteps { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut head: Vec<Vec<bool>> = (0..pulses).map(|_| vec![true]).collect();
    let mut tail: Vec<Vec<bool>> = (0..(steps - pulses)).map(|_| vec![false]).collect();

    while tail.len() > 1 {
        let take = head.len().min(tail.len());
        let mut next_head = Vec::with_capacity(take);
        let mut head_iter = head.into_iter();
        let mut tail_iter = tail.into_iter();

        for _ in 0..take {
            if let Some(mut merged) = head_iter.next() {
                if let Some(extra) = tail_iter.next() {
                    merged.extend(extra);
                }
                next_head.push(merged);
            }
        }

        let rem_head: Vec<Vec<bool>> = head_iter.collect();
        let rem_tail: Vec<Vec<bool>> = tail_iter.collect();
        head = next_head;
        tail = if !rem_head.is_empty() {
            rem_head
        } else {
            rem_tail
        };
    }

    let mut out = Vec::with_capacity(steps);
    for group in head {
        out.extend(group);
    }
    for group in tail {
        out.extend(group);
    }
    Ok(out)
}

pub fn rotate_hits(hits: &[bool], rotation: i32) -> Result<Vec<bool>, EuclidBjorkError> {
    let steps = hits.len();
    let shift = normalize_rotation(rotation, steps)?;
    if shift == 0 {
        return Ok(hits.to_vec());
    }
    let mut rotated = vec![false; steps];
    for (idx, value) in hits.iter().copied().enumerate() {
        let target = (idx + shift) % steps;
        rotated[target] = value;
    }
    Ok(rotated)
}

pub fn compute_hit_indices(hits: &[bool]) -> Vec<usize> {
    let mut indices = Vec::new();
    for (idx, hit) in hits.iter().copied().enumerate() {
        if hit {
            indices.push(idx);
        }
    }
    indices
}

pub fn compute_inter_onset_intervals(hits: &[bool]) -> Vec<usize> {
    let indices = compute_hit_indices(hits);
    if indices.is_empty() {
        return Vec::new();
    }
    let steps = hits.len();
    if indices.len() == 1 {
        return vec![steps];
    }
    let mut intervals = Vec::with_capacity(indices.len());
    for pair in indices.windows(2) {
        intervals.push(pair[1] - pair[0]);
    }
    if let (Some(&first), Some(&last)) = (indices.first(), indices.last()) {
        intervals.push(steps - last + first);
    }
    intervals
}

pub fn build_euclid_pattern(params: &EuclidParams) -> Result<EuclidPattern, EuclidBjorkError> {
    let base_hits = bjorklund_steps(params.pulses, params.steps)?;
    let normalized_rotation = normalize_rotation(params.rotation, params.steps)?;
    let hits = rotate_hits(&base_hits, params.rotation)?;
    let hit_indices = compute_hit_indices(&hits);
    let inter_onset_intervals = compute_inter_onset_intervals(&hits);
    Ok(EuclidPattern {
        pulses: params.pulses,
        steps: params.steps,
        rotation: params.rotation,
        normalized_rotation,
        hits,
        hit_indices,
        inter_onset_intervals,
    })
}

pub fn phase_distance(a: &[bool], b: &[bool]) -> Option<usize> {
    if a.is_empty() || a.len() != b.len() {
        return None;
    }
    let len = a.len();
    let mut best = len;
    for shift in 0..len {
        let mut diff = 0usize;
        for idx in 0..len {
            if a[idx] != b[(idx + len - shift) % len] {
                diff += 1;
            }
        }
        if diff < best {
            best = diff;
        }
    }
    Some(best)
}

pub fn are_rotationally_equivalent(a: &[bool], b: &[bool]) -> bool {
    phase_distance(a, b) == Some(0)
}

pub fn canonical_rotation(hits: &[bool]) -> Vec<bool> {
    let len = hits.len();
    if len <= 1 {
        return hits.to_vec();
    }
    let mut best = hits.to_vec();
    for shift in 1..len {
        let mut candidate = Vec::with_capacity(len);
        for idx in 0..len {
            candidate.push(hits[(idx + shift) % len]);
        }
        if candidate > best {
            best = candidate;
        }
    }
    best
}

fn validate_velocity(velocity: u8) -> Result<(), EuclidBjorkError> {
    if velocity < MIN_VELOCITY || velocity > MAX_VELOCITY {
        return Err(EuclidBjorkError::InvalidVelocity { velocity });
    }
    Ok(())
}

pub fn align_polyrhythm(voices: &[VoiceConfig]) -> Result<PolyrhythmAlignment, EuclidBjorkError> {
    if voices.is_empty() {
        return Err(EuclidBjorkError::EmptyVoices);
    }
    if voices.len() > MAX_VOICES {
        return Err(EuclidBjorkError::TooManyVoices {
            count: voices.len(),
            max_voices: MAX_VOICES,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut voice_patterns = BTreeMap::new();
    let mut period_ticks_map = BTreeMap::new();
    let mut step_lcm = 1u64;
    let mut cycle_ticks = 1u64;

    for voice in voices {
        if !seen_ids.insert(voice.voice_id) {
            return Err(EuclidBjorkError::DuplicateVoiceId {
                voice_id: voice.voice_id,
            });
        }
        if voice.step_ticks == 0 {
            return Err(EuclidBjorkError::InvalidStepTicks {
                step_ticks: voice.step_ticks,
            });
        }
        validate_velocity(voice.velocity)?;
        if let Some(accent) = voice.accent_downbeat_velocity {
            validate_velocity(accent)?;
        }

        let pattern = build_euclid_pattern(&EuclidParams {
            pulses: voice.pulses,
            steps: voice.steps,
            rotation: voice.rotation,
        })?;
        let steps_u64 =
            u64::try_from(voice.steps).map_err(|_| EuclidBjorkError::ArithmeticOverflow {
                context: "声部步数转换",
            })?;
        let period_ticks = steps_u64.checked_mul(voice.step_ticks).ok_or(
            EuclidBjorkError::ArithmeticOverflow {
                context: "声部周期 tick 数计算",
            },
        )?;

        step_lcm = lcm_u64(step_lcm, steps_u64)?;
        if step_lcm > (MAX_ALIGNMENT_STEPS as u64) {
            return Err(EuclidBjorkError::AlignmentStepLimitExceeded {
                total_steps: step_lcm,
                limit: MAX_ALIGNMENT_STEPS,
            });
        }

        cycle_ticks = lcm_u64(cycle_ticks, period_ticks)?;
        if cycle_ticks > MAX_ALIGNMENT_TICKS {
            return Err(EuclidBjorkError::AlignmentTickLimitExceeded {
                total_ticks: cycle_ticks,
                limit: MAX_ALIGNMENT_TICKS,
            });
        }

        period_ticks_map.insert(voice.voice_id, period_ticks);
        voice_patterns.insert(voice.voice_id, pattern);
    }

    let mut voice_configs = BTreeMap::new();
    for voice in voices {
        voice_configs.insert(voice.voice_id, voice);
    }

    let mut voice_cycles = BTreeMap::new();
    let mut tick_events: BTreeMap<u64, Vec<VoiceAlignedEvent>> = BTreeMap::new();

    for (voice_id, voice) in &voice_configs {
        let Some(&period_ticks) = period_ticks_map.get(voice_id) else {
            continue;
        };
        let Some(pattern) = voice_patterns.get(voice_id) else {
            continue;
        };
        let repeat_count = cycle_ticks / period_ticks;
        voice_cycles.insert(*voice_id, repeat_count);

        for cycle_index in 0..repeat_count {
            let base_tick = cycle_index.checked_mul(period_ticks).ok_or(
                EuclidBjorkError::ArithmeticOverflow {
                    context: "周期起始 tick 计算",
                },
            )?;
            for &step_idx in &pattern.hit_indices {
                let step_u64 =
                    u64::try_from(step_idx).map_err(|_| EuclidBjorkError::ArithmeticOverflow {
                        context: "命中步索引转换",
                    })?;
                let offset = step_u64.checked_mul(voice.step_ticks).ok_or(
                    EuclidBjorkError::ArithmeticOverflow {
                        context: "步偏移 tick 计算",
                    },
                )?;
                let tick =
                    base_tick
                        .checked_add(offset)
                        .ok_or(EuclidBjorkError::ArithmeticOverflow {
                            context: "事件绝对 tick 计算",
                        })?;
                let velocity = if step_idx == 0 {
                    match voice.accent_downbeat_velocity {
                        Some(accent) => accent,
                        None => voice.velocity,
                    }
                } else {
                    voice.velocity
                };
                let entry = tick_events.entry(tick).or_default();
                entry.push(VoiceAlignedEvent {
                    voice_id: *voice_id,
                    tick,
                    cycle_index,
                    step_in_cycle: step_idx,
                    velocity,
                });
            }
        }
    }

    let voice_count = voices.len();
    let mut unison_ticks = BTreeSet::new();
    let mut all_voice_convergence_ticks = BTreeSet::new();

    for (&tick, events) in &tick_events {
        let mut distinct = BTreeSet::new();
        for ev in events {
            distinct.insert(ev.voice_id);
        }
        if distinct.len() >= 2 {
            unison_ticks.insert(tick);
        }
        if distinct.len() == voice_count && voice_count >= 2 {
            all_voice_convergence_ticks.insert(tick);
        }
    }

    Ok(PolyrhythmAlignment {
        cycle_ticks,
        step_lcm,
        voice_cycles,
        voice_patterns,
        tick_events,
        unison_ticks,
        all_voice_convergence_ticks,
    })
}

pub fn common_presets() -> Vec<PresetDescriptor> {
    vec![
        PresetDescriptor {
            name: "khafif_3_5",
            pulses: 3,
            steps: 5,
            rotation: 0,
        },
        PresetDescriptor {
            name: "tresillo_3_8",
            pulses: 3,
            steps: 8,
            rotation: 0,
        },
        PresetDescriptor {
            name: "cinquillo_5_8",
            pulses: 5,
            steps: 8,
            rotation: 0,
        },
        PresetDescriptor {
            name: "aksak_4_9",
            pulses: 4,
            steps: 9,
            rotation: 0,
        },
        PresetDescriptor {
            name: "bossa_5_16",
            pulses: 5,
            steps: 16,
            rotation: 0,
        },
        PresetDescriptor {
            name: "west_african_bell_7_12",
            pulses: 7,
            steps: 12,
            rotation: 0,
        },
    ]
}

pub fn is_tick_within_alignment(tick: u64, alignment: &PolyrhythmAlignment) -> bool {
    tick < alignment.cycle_ticks
}

#[cfg(test)]
mod tests;
