use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_STEPS_LIMIT: usize = 1024;
const MAX_VOICES_LIMIT: usize = 64;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_SWING_RATIO: f64 = 0.5;
const MAX_SWING_RATIO: f64 = 0.75;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum EuclidRhythmError {
    ZeroSteps,
    StepsExceedLimit { actual: usize, limit: usize },
    PulsesExceedSteps { pulses: usize, steps: usize },
    EmptyAccentWeights,
    InvalidAccentWeight { index: usize, value: f64 },
    InvalidAccentPeriod { period: usize },
    ZeroPpq,
    ZeroStepSubdivision,
    StepDurationZero { ppq: u32, subdivision: u32 },
    InvalidChannel { channel: u8 },
    InvalidPitch { pitch: u8 },
    InvalidVelocity { velocity: u8 },
    VelocityRangeInverted { min: u8, max: u8 },
    InvalidGateRatio { ratio: f64 },
    InvalidSwingRatio { ratio: f64 },
    EmptyVoices,
    TooManyVoices { actual: usize, limit: usize },
    DuplicateVoiceId { voice_id: u32 },
    ZeroCycles,
    CycleLengthOverflow,
    TickOverflow,
}

impl EuclidRhythmError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroSteps => "步数必须大于 0".to_string(),
            Self::StepsExceedLimit { actual, limit } => {
                format!("步数 {actual} 超出允许上限 {limit}")
            }
            Self::PulsesExceedSteps { pulses, steps } => {
                format!("脉冲数 {pulses} 不能大于总步数 {steps}")
            }
            Self::EmptyAccentWeights => "自定义重音权重序列不能为空".to_string(),
            Self::InvalidAccentWeight { index, value } => {
                format!("第 {index} 项重音权重非法（值：{value}），必须为非负有限数")
            }
            Self::InvalidAccentPeriod { period } => {
                format!("强弱拍重音周期 {period} 非法，必须大于 0")
            }
            Self::ZeroPpq => "每四分音符脉冲数 PPQ 必须大于 0".to_string(),
            Self::ZeroStepSubdivision => "每拍步数细分必须大于 0".to_string(),
            Self::StepDurationZero { ppq, subdivision } => {
                format!("PPQ {ppq} 无法被每拍细分 {subdivision} 整除出有效步长")
            }
            Self::InvalidChannel { channel } => {
                format!("MIDI 通道 {channel} 非法，允许范围为 0 到 15")
            }
            Self::InvalidPitch { pitch } => {
                format!("MIDI 音高 {pitch} 非法，允许范围为 0 到 127")
            }
            Self::InvalidVelocity { velocity } => {
                format!("MIDI 力度 {velocity} 非法，允许范围为 1 到 127")
            }
            Self::VelocityRangeInverted { min, max } => {
                format!("最小力度 {min} 不能大于最大力度 {max}")
            }
            Self::InvalidGateRatio { ratio } => {
                format!("门限比例 {ratio} 非法，必须在 (0.0, 1.0] 范围内")
            }
            Self::InvalidSwingRatio { ratio } => {
                format!("摇摆比例 {ratio} 非法，必须在 [0.5, 0.75] 范围内")
            }
            Self::EmptyVoices => "声部列表不能为空".to_string(),
            Self::TooManyVoices { actual, limit } => {
                format!("声部数量 {actual} 超出允许上限 {limit}")
            }
            Self::DuplicateVoiceId { voice_id } => {
                format!("检测到重复的声部编号 {voice_id}")
            }
            Self::ZeroCycles => "导出循环周期数必须大于 0".to_string(),
            Self::CycleLengthOverflow => "多声部复节奏最小公倍数周期溢出".to_string(),
            Self::TickOverflow => "MIDI 事件时间戳 tick 计算溢出".to_string(),
        }
    }
}

impl fmt::Display for EuclidRhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for EuclidRhythmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuclidPatternSpec {
    pub steps: usize,
    pub pulses: usize,
    pub rotation: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclidPattern {
    steps: usize,
    pulses: usize,
    rotation: i64,
    canonical_hits: Vec<bool>,
    hits: Vec<bool>,
}

impl EuclidPattern {
    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn pulses(&self) -> usize {
        self.pulses
    }

    pub fn rotation(&self) -> i64 {
        self.rotation
    }

    pub fn canonical_hits(&self) -> &[bool] {
        &self.canonical_hits
    }

    pub fn hits(&self) -> &[bool] {
        &self.hits
    }

    pub fn is_hit(&self, step: usize) -> bool {
        self.hits.get(step).copied().unwrap_or(false)
    }

    pub fn hit_indices(&self) -> Vec<usize> {
        let mut indices = Vec::with_capacity(self.pulses);
        for (idx, active) in self.hits.iter().enumerate() {
            if *active {
                indices.push(idx);
            }
        }
        indices
    }

    pub fn density(&self) -> f64 {
        self.pulses as f64 / self.steps as f64
    }

    pub fn inter_onset_intervals(&self) -> Vec<usize> {
        let indices = self.hit_indices();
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

    pub fn complement(&self) -> Vec<bool> {
        self.hits.iter().map(|active| !active).collect()
    }
}

pub fn bjorklund(steps: usize, pulses: usize) -> Result<Vec<bool>, EuclidRhythmError> {
    if steps == 0 {
        return Err(EuclidRhythmError::ZeroSteps);
    }
    if steps > MAX_STEPS_LIMIT {
        return Err(EuclidRhythmError::StepsExceedLimit {
            actual: steps,
            limit: MAX_STEPS_LIMIT,
        });
    }
    if pulses > steps {
        return Err(EuclidRhythmError::PulsesExceedSteps { pulses, steps });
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
        let pair_count = head.len().min(tail.len());
        let mut next_head = Vec::with_capacity(pair_count);
        for _ in 0..pair_count {
            let mut left = head.remove(0);
            let right = tail.remove(0);
            left.extend(right);
            next_head.push(left);
        }
        if !head.is_empty() {
            tail.extend(head);
        }
        head = next_head;
    }

    let mut result = Vec::with_capacity(steps);
    for seq in head {
        result.extend(seq);
    }
    for seq in tail {
        result.extend(seq);
    }
    Ok(result)
}

pub fn rotate_steps(pattern: &[bool], rotation: i64) -> Vec<bool> {
    let len = pattern.len();
    if len == 0 {
        return Vec::new();
    }
    let shift = rotation.rem_euclid(len as i64) as usize;
    let mut rotated = vec![false; len];
    for (idx, active) in pattern.iter().enumerate() {
        rotated[(idx + shift) % len] = *active;
    }
    rotated
}

pub fn build_euclid_pattern(spec: EuclidPatternSpec) -> Result<EuclidPattern, EuclidRhythmError> {
    let canonical_hits = bjorklund(spec.steps, spec.pulses)?;
    let hits = rotate_steps(&canonical_hits, spec.rotation);
    Ok(EuclidPattern {
        steps: spec.steps,
        pulses: spec.pulses,
        rotation: spec.rotation,
        canonical_hits,
        hits,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum AccentWeightMode {
    Uniform,
    DownbeatBoost {
        boost: f64,
    },
    StrongWeak {
        strong: f64,
        weak: f64,
        period: usize,
    },
    GapProportional,
    Custom(Vec<f64>),
}

fn validate_weight(index: usize, value: f64) -> Result<f64, EuclidRhythmError> {
    if !value.is_finite() || value < 0.0 {
        return Err(EuclidRhythmError::InvalidAccentWeight { index, value });
    }
    Ok(value)
}

pub fn compute_accent_weights(
    hits: &[bool],
    mode: &AccentWeightMode,
) -> Result<Vec<f64>, EuclidRhythmError> {
    if hits.is_empty() {
        return Err(EuclidRhythmError::ZeroSteps);
    }
    let len = hits.len();
    let mut weights = vec![0.0; len];
    match mode {
        AccentWeightMode::Uniform => {
            for (idx, active) in hits.iter().enumerate() {
                if *active {
                    weights[idx] = 1.0;
                }
            }
        }
        AccentWeightMode::DownbeatBoost { boost } => {
            let valid_boost = validate_weight(0, *boost)?;
            let peak = 1.0_f64.max(valid_boost);
            for (idx, active) in hits.iter().enumerate() {
                if *active {
                    weights[idx] = if idx == 0 {
                        valid_boost / peak
                    } else {
                        1.0 / peak
                    };
                }
            }
        }
        AccentWeightMode::StrongWeak {
            strong,
            weak,
            period,
        } => {
            if *period == 0 {
                return Err(EuclidRhythmError::InvalidAccentPeriod { period: *period });
            }
            let valid_strong = validate_weight(0, *strong)?;
            let valid_weak = validate_weight(1, *weak)?;
            let peak = valid_strong.max(valid_weak).max(1.0);
            for (idx, active) in hits.iter().enumerate() {
                if *active {
                    weights[idx] = if idx % *period == 0 {
                        valid_strong / peak
                    } else {
                        valid_weak / peak
                    };
                }
            }
        }
        AccentWeightMode::GapProportional => {
            let hit_positions: Vec<usize> = hits
                .iter()
                .enumerate()
                .filter_map(|(idx, active)| if *active { Some(idx) } else { None })
                .collect();
            if !hit_positions.is_empty() {
                let mut gaps = Vec::with_capacity(hit_positions.len());
                let mut max_gap = 1_usize;
                for i in 0..hit_positions.len() {
                    let current = hit_positions[i];
                    let next = if i + 1 < hit_positions.len() {
                        hit_positions[i + 1]
                    } else {
                        hit_positions[0] + len
                    };
                    let gap = next - current;
                    if gap > max_gap {
                        max_gap = gap;
                    }
                    gaps.push((current, gap));
                }
                for (pos, gap) in gaps {
                    weights[pos] = gap as f64 / max_gap as f64;
                }
            }
        }
        AccentWeightMode::Custom(values) => {
            if values.is_empty() {
                return Err(EuclidRhythmError::EmptyAccentWeights);
            }
            let mut max_val = 0.0_f64;
            for (idx, val) in values.iter().enumerate() {
                let valid = validate_weight(idx, *val)?;
                if valid > max_val {
                    max_val = valid;
                }
            }
            let norm = if max_val > 1.0 { max_val } else { 1.0 };
            for (idx, active) in hits.iter().enumerate() {
                if *active {
                    weights[idx] = values[idx % values.len()] / norm;
                }
            }
        }
    }
    Ok(weights)
}

pub fn map_weight_to_velocity(
    weight: f64,
    min_velocity: u8,
    max_velocity: u8,
) -> Result<u8, EuclidRhythmError> {
    if min_velocity == 0 || min_velocity > MAX_MIDI_VALUE {
        return Err(EuclidRhythmError::InvalidVelocity {
            velocity: min_velocity,
        });
    }
    if max_velocity == 0 || max_velocity > MAX_MIDI_VALUE {
        return Err(EuclidRhythmError::InvalidVelocity {
            velocity: max_velocity,
        });
    }
    if min_velocity > max_velocity {
        return Err(EuclidRhythmError::VelocityRangeInverted {
            min: min_velocity,
            max: max_velocity,
        });
    }
    let valid_weight = validate_weight(0, weight)?;
    let clamped = valid_weight.clamp(0.0, 1.0);
    let span = f64::from(max_velocity - min_velocity);
    let value = f64::from(min_velocity) + span * clamped;
    Ok(value
        .round()
        .clamp(f64::from(min_velocity), f64::from(max_velocity)) as u8)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclidVoiceSpec {
    pub voice_id: u32,
    pub pattern: EuclidPatternSpec,
    pub accent_mode: AccentWeightMode,
    pub channel: u8,
    pub pitch: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub gate_ratio: f64,
    pub step_subdivision: u32,
    pub swing_ratio: f64,
}

fn validate_voice(voice: &EuclidVoiceSpec, ppq: u32) -> Result<u64, EuclidRhythmError> {
    if ppq == 0 {
        return Err(EuclidRhythmError::ZeroPpq);
    }
    if voice.step_subdivision == 0 {
        return Err(EuclidRhythmError::ZeroStepSubdivision);
    }
    let step_ticks = u64::from(ppq / voice.step_subdivision);
    if step_ticks == 0 {
        return Err(EuclidRhythmError::StepDurationZero {
            ppq,
            subdivision: voice.step_subdivision,
        });
    }
    if voice.channel > MAX_MIDI_CHANNEL {
        return Err(EuclidRhythmError::InvalidChannel {
            channel: voice.channel,
        });
    }
    if voice.pitch > MAX_MIDI_VALUE {
        return Err(EuclidRhythmError::InvalidPitch { pitch: voice.pitch });
    }
    if voice.min_velocity == 0 || voice.min_velocity > MAX_MIDI_VALUE {
        return Err(EuclidRhythmError::InvalidVelocity {
            velocity: voice.min_velocity,
        });
    }
    if voice.max_velocity == 0 || voice.max_velocity > MAX_MIDI_VALUE {
        return Err(EuclidRhythmError::InvalidVelocity {
            velocity: voice.max_velocity,
        });
    }
    if voice.min_velocity > voice.max_velocity {
        return Err(EuclidRhythmError::VelocityRangeInverted {
            min: voice.min_velocity,
            max: voice.max_velocity,
        });
    }
    if !voice.gate_ratio.is_finite() || voice.gate_ratio <= 0.0 || voice.gate_ratio > 1.0 {
        return Err(EuclidRhythmError::InvalidGateRatio {
            ratio: voice.gate_ratio,
        });
    }
    if !voice.swing_ratio.is_finite()
        || voice.swing_ratio < MIN_SWING_RATIO
        || voice.swing_ratio > MAX_SWING_RATIO
    {
        return Err(EuclidRhythmError::InvalidSwingRatio {
            ratio: voice.swing_ratio,
        });
    }
    Ok(step_ticks)
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_u64_checked(a: u64, b: u64) -> Result<u64, EuclidRhythmError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let divisor = gcd_u64(a, b);
    (a / divisor)
        .checked_mul(b)
        .ok_or(EuclidRhythmError::CycleLengthOverflow)
}

pub fn compute_polymetric_cycle_ticks(
    voices: &[EuclidVoiceSpec],
    ppq: u32,
) -> Result<u64, EuclidRhythmError> {
    if voices.is_empty() {
        return Err(EuclidRhythmError::EmptyVoices);
    }
    if voices.len() > MAX_VOICES_LIMIT {
        return Err(EuclidRhythmError::TooManyVoices {
            actual: voices.len(),
            limit: MAX_VOICES_LIMIT,
        });
    }
    if ppq == 0 {
        return Err(EuclidRhythmError::ZeroPpq);
    }
    let mut cycle = 1_u64;
    let mut seen_ids = BTreeSet::new();
    for voice in voices {
        if !seen_ids.insert(voice.voice_id) {
            return Err(EuclidRhythmError::DuplicateVoiceId {
                voice_id: voice.voice_id,
            });
        }
        let step_ticks = validate_voice(voice, ppq)?;
        let _ = build_euclid_pattern(voice.pattern)?;
        let voice_cycle = (voice.pattern.steps as u64)
            .checked_mul(step_ticks)
            .ok_or(EuclidRhythmError::CycleLengthOverflow)?;
        cycle = lcm_u64_checked(cycle, voice_cycle)?;
    }
    Ok(cycle)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
}

impl MidiEventKind {
    fn sort_order(self) -> u8 {
        match self {
            Self::NoteOff { .. } => 0,
            Self::NoteOn { .. } => 1,
        }
    }

    fn channel(self) -> u8 {
        match self {
            Self::NoteOn { channel, .. } | Self::NoteOff { channel, .. } => channel,
        }
    }

    fn pitch(self) -> u8 {
        match self {
            Self::NoteOn { pitch, .. } | Self::NoteOff { pitch, .. } => pitch,
        }
    }

    fn velocity(self) -> u8 {
        match self {
            Self::NoteOn { velocity, .. } | Self::NoteOff { velocity, .. } => velocity,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub tick: u64,
    pub voice_id: u32,
    pub step_index: usize,
    pub kind: MidiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiExportResult {
    pub ppq: u32,
    pub cycle_ticks: u64,
    pub total_ticks: u64,
    pub events: Vec<MidiNoteEvent>,
    pub digest_fnv1a64: u64,
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_events_digest(
    ppq: u32,
    cycle_ticks: u64,
    total_ticks: u64,
    events: &[MidiNoteEvent],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, u64::from(ppq));
    fnv1a_update_u64(&mut hash, cycle_ticks);
    fnv1a_update_u64(&mut hash, total_ticks);
    fnv1a_update_u64(&mut hash, events.len() as u64);
    for event in events {
        fnv1a_update_u64(&mut hash, event.tick);
        fnv1a_update_u64(&mut hash, u64::from(event.voice_id));
        fnv1a_update_u64(&mut hash, event.step_index as u64);
        fnv1a_update_u64(&mut hash, u64::from(event.kind.sort_order()));
        fnv1a_update_u64(&mut hash, u64::from(event.kind.channel()));
        fnv1a_update_u64(&mut hash, u64::from(event.kind.pitch()));
        fnv1a_update_u64(&mut hash, u64::from(event.kind.velocity()));
    }
    hash
}

fn compute_step_onset_tick(
    step_index: u64,
    step_ticks: u64,
    swing_ratio: f64,
) -> Result<u64, EuclidRhythmError> {
    let base_tick = step_index
        .checked_mul(step_ticks)
        .ok_or(EuclidRhythmError::TickOverflow)?;
    if step_index % 2 == 1 {
        let swing_offset = ((swing_ratio - 0.5) * 2.0 * step_ticks as f64).round() as u64;
        base_tick
            .checked_add(swing_offset)
            .ok_or(EuclidRhythmError::TickOverflow)
    } else {
        Ok(base_tick)
    }
}

pub fn export_midi_events(
    voices: &[EuclidVoiceSpec],
    ppq: u32,
    cycles: u64,
) -> Result<MidiExportResult, EuclidRhythmError> {
    if cycles == 0 {
        return Err(EuclidRhythmError::ZeroCycles);
    }
    let cycle_ticks = compute_polymetric_cycle_ticks(voices, ppq)?;
    let total_ticks = cycle_ticks
        .checked_mul(cycles)
        .ok_or(EuclidRhythmError::TickOverflow)?;
    let mut events = Vec::new();

    for voice in voices {
        let step_ticks = validate_voice(voice, ppq)?;
        let pattern = build_euclid_pattern(voice.pattern)?;
        let weights = compute_accent_weights(pattern.hits(), &voice.accent_mode)?;
        let voice_cycle_ticks = (voice.pattern.steps as u64)
            .checked_mul(step_ticks)
            .ok_or(EuclidRhythmError::TickOverflow)?;
        let repetitions = total_ticks / voice_cycle_ticks;
        let gate_ticks = ((step_ticks as f64) * voice.gate_ratio)
            .round()
            .max(1.0)
            .min(step_ticks as f64) as u64;

        for rep in 0..repetitions {
            let rep_offset = rep
                .checked_mul(voice_cycle_ticks)
                .ok_or(EuclidRhythmError::TickOverflow)?;
            for (step_idx, active) in pattern.hits().iter().enumerate() {
                if !*active {
                    continue;
                }
                let local_onset =
                    compute_step_onset_tick(step_idx as u64, step_ticks, voice.swing_ratio)?;
                let note_on_tick = rep_offset
                    .checked_add(local_onset)
                    .ok_or(EuclidRhythmError::TickOverflow)?;
                if note_on_tick >= total_ticks {
                    continue;
                }
                let note_off_tick = note_on_tick
                    .checked_add(gate_ticks)
                    .ok_or(EuclidRhythmError::TickOverflow)?
                    .min(total_ticks);
                let velocity = map_weight_to_velocity(
                    weights[step_idx],
                    voice.min_velocity,
                    voice.max_velocity,
                )?;
                events.push(MidiNoteEvent {
                    tick: note_on_tick,
                    voice_id: voice.voice_id,
                    step_index: step_idx,
                    kind: MidiEventKind::NoteOn {
                        channel: voice.channel,
                        pitch: voice.pitch,
                        velocity,
                    },
                });
                events.push(MidiNoteEvent {
                    tick: note_off_tick,
                    voice_id: voice.voice_id,
                    step_index: step_idx,
                    kind: MidiEventKind::NoteOff {
                        channel: voice.channel,
                        pitch: voice.pitch,
                        velocity: 0,
                    },
                });
            }
        }
    }

    events.sort_by_key(|event| {
        (
            event.tick,
            event.kind.sort_order(),
            event.kind.channel(),
            event.kind.pitch(),
            event.voice_id,
            event.step_index,
        )
    });

    let digest_fnv1a64 = compute_events_digest(ppq, cycle_ticks, total_ticks, &events);
    Ok(MidiExportResult {
        ppq,
        cycle_ticks,
        total_ticks,
        events,
        digest_fnv1a64,
    })
}

pub fn summarize_coincident_hits(result: &MidiExportResult) -> BTreeMap<u64, Vec<u32>> {
    let mut map: BTreeMap<u64, BTreeSet<u32>> = BTreeMap::new();
    for event in &result.events {
        if matches!(event.kind, MidiEventKind::NoteOn { .. }) {
            map.entry(event.tick).or_default().insert(event.voice_id);
        }
    }
    let mut output = BTreeMap::new();
    for (tick, voice_set) in map {
        if voice_set.len() > 1 {
            output.insert(tick, voice_set.into_iter().collect());
        }
    }
    output
}

#[cfg(test)]
mod tests;
