use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ_BASE: u64 = 960;
const MIN_STEPS: u16 = 1;
const MAX_STEPS: u16 = 256;
const MAX_VOICES: usize = 16;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_CYCLE_COUNT: u16 = 64;
const DEFAULT_NORMAL_VELOCITY: u8 = 84;
const DEFAULT_ACCENT_VELOCITY: u8 = 112;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclidSpecError {
    InvalidSteps { steps: u16, min: u16, max: u16 },
    PulsesExceedSteps { pulses: u16, steps: u16 },
    InvalidSubdivisionTicks { ticks: u64 },
    InvalidGateTicks { ticks: u64 },
    InvalidVelocity { field: &'static str, value: u8 },
    InvalidChannel { channel: u8 },
    InvalidNoteNumber { note: u8 },
    InvalidCycleCount { cycles: u16, max: u16 },
    EmptyVoiceSet,
    TooManyVoices { count: usize, max: usize },
    DuplicateVoiceId { voice_id: u16 },
    InvalidTickWindow { start_tick: u64, end_tick: u64 },
    CycleLengthOverflow { a: u64, b: u64 },
    TickOverflow,
}

impl fmt::Display for EuclidSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSteps { steps, min, max } => {
                write!(f, "欧几里得步数无效：{steps}，允许范围为 {min}..={max}")
            }
            Self::PulsesExceedSteps { pulses, steps } => {
                write!(f, "脉冲数 {pulses} 不能大于总步数 {steps}")
            }
            Self::InvalidSubdivisionTicks { ticks } => {
                write!(f, "步长细分 tick 无效：{ticks}，必须大于 0")
            }
            Self::InvalidGateTicks { ticks } => {
                write!(f, "门限时长 tick 无效：{ticks}，必须大于 0")
            }
            Self::InvalidVelocity { field, value } => {
                write!(f, "力度字段 {field} 无效：{value}，允许范围为 1..=127")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道无效：{channel}，允许范围为 0..=15")
            }
            Self::InvalidNoteNumber { note } => {
                write!(f, "MIDI 音符号无效：{note}，允许范围为 0..=127")
            }
            Self::InvalidCycleCount { cycles, max } => {
                write!(f, "渲染周期数无效：{cycles}，允许范围为 1..={max}")
            }
            Self::EmptyVoiceSet => write!(f, "复节奏声部列表不能为空"),
            Self::TooManyVoices { count, max } => {
                write!(f, "复节奏声部数量超限：{count}，最大允许 {max}")
            }
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "复节奏声部编号重复：{voice_id}")
            }
            Self::InvalidTickWindow {
                start_tick,
                end_tick,
            } => {
                write!(f, "时间窗口无效：起始 {start_tick} 必须小于结束 {end_tick}")
            }
            Self::CycleLengthOverflow { a, b } => {
                write!(f, "周期长度最小公倍数溢出：{a} 与 {b}")
            }
            Self::TickOverflow => write!(f, "tick 时间计算发生整数溢出"),
        }
    }
}

impl Error for EuclidSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuclidParams {
    pub steps: u16,
    pub pulses: u16,
    pub rotation: i32,
}

impl EuclidParams {
    pub fn new(steps: u16, pulses: u16, rotation: i32) -> Result<Self, EuclidSpecError> {
        let params = Self {
            steps,
            pulses,
            rotation,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), EuclidSpecError> {
        if self.steps < MIN_STEPS || self.steps > MAX_STEPS {
            return Err(EuclidSpecError::InvalidSteps {
                steps: self.steps,
                min: MIN_STEPS,
                max: MAX_STEPS,
            });
        }
        if self.pulses > self.steps {
            return Err(EuclidSpecError::PulsesExceedSteps {
                pulses: self.pulses,
                steps: self.steps,
            });
        }
        Ok(())
    }

    pub fn normalized_rotation(&self) -> Result<usize, EuclidSpecError> {
        self.validate()?;
        let modulus = i32::from(self.steps);
        let normalized = self.rotation.rem_euclid(modulus);
        Ok(normalized as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclidPattern {
    pub params: EuclidParams,
    pub slots: Vec<bool>,
}

impl EuclidPattern {
    pub fn from_params(params: EuclidParams) -> Result<Self, EuclidSpecError> {
        params.validate()?;
        let base = bjorklund_steps(params.steps, params.pulses)?;
        let slots = rotate_slots(&base, params.rotation);
        Ok(Self { params, slots })
    }

    pub fn steps(&self) -> usize {
        self.slots.len()
    }

    pub fn pulse_count(&self) -> usize {
        self.slots.iter().filter(|&&hit| hit).count()
    }

    pub fn density_basis_points(&self) -> u16 {
        let total = self.slots.len() as u64;
        if total == 0 {
            return 0;
        }
        let hits = self.pulse_count() as u64;
        ((hits * 10_000 + total / 2) / total) as u16
    }

    pub fn is_hit(&self, step: usize) -> bool {
        if self.slots.is_empty() {
            return false;
        }
        self.slots[step % self.slots.len()]
    }

    pub fn rotated(&self, delta: i32) -> Result<Self, EuclidSpecError> {
        let modulus = i32::from(self.params.steps);
        let next_rotation = self
            .params
            .rotation
            .rem_euclid(modulus)
            .checked_add(delta.rem_euclid(modulus))
            .map(|value| value.rem_euclid(modulus))
            .ok_or(EuclidSpecError::TickOverflow)?;
        let next_params = EuclidParams {
            steps: self.params.steps,
            pulses: self.params.pulses,
            rotation: next_rotation,
        };
        Ok(Self {
            params: next_params,
            slots: rotate_slots(&self.slots, delta),
        })
    }

    pub fn inverted(&self) -> Result<Self, EuclidSpecError> {
        let next_pulses = self.params.steps.saturating_sub(self.params.pulses);
        let next_params = EuclidParams {
            steps: self.params.steps,
            pulses: next_pulses,
            rotation: self.params.rotation,
        };
        let slots = self.slots.iter().map(|&hit| !hit).collect();
        Ok(Self {
            params: next_params,
            slots,
        })
    }

    pub fn inter_onset_intervals(&self) -> Vec<u16> {
        let hit_indices: Vec<usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(idx, &hit)| hit.then_some(idx))
            .collect();
        if hit_indices.is_empty() {
            return Vec::new();
        }
        let total = self.slots.len();
        let mut intervals = Vec::with_capacity(hit_indices.len());
        for pos in 0..hit_indices.len() {
            let current = hit_indices[pos];
            let next = if pos + 1 < hit_indices.len() {
                hit_indices[pos + 1]
            } else {
                hit_indices[0] + total
            };
            intervals.push((next - current) as u16);
        }
        intervals
    }

    pub fn necklace_canonical(&self) -> Vec<bool> {
        let len = self.slots.len();
        if len <= 1 {
            return self.slots.clone();
        }
        let mut best = self.slots.clone();
        for shift in 1..len {
            let candidate = rotate_slots(&self.slots, shift as i32);
            if candidate < best {
                best = candidate;
            }
        }
        best
    }

    pub fn phase_shift_to_downbeat(&self) -> usize {
        match self.slots.iter().position(|&hit| hit) {
            None | Some(0) => 0,
            Some(first) => self.slots.len() - first,
        }
    }

    pub fn to_bit_string(&self) -> String {
        let mut text = String::with_capacity(self.slots.len());
        for &hit in &self.slots {
            text.push(if hit { 'x' } else { '.' });
        }
        text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentMode {
    Uniform,
    DownbeatAccent,
    LongestGapAccent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuclidVoiceSpec {
    pub voice_id: u16,
    pub channel: u8,
    pub midi_note: u8,
    pub params: EuclidParams,
    pub step_ticks: u64,
    pub gate_ticks: u64,
    pub normal_velocity: u8,
    pub accent_velocity: u8,
    pub accent_mode: AccentMode,
}

impl EuclidVoiceSpec {
    pub fn with_defaults(
        voice_id: u16,
        channel: u8,
        midi_note: u8,
        params: EuclidParams,
        step_ticks: u64,
    ) -> Result<Self, EuclidSpecError> {
        let spec = Self {
            voice_id,
            channel,
            midi_note,
            params,
            step_ticks,
            gate_ticks: step_ticks.max(1),
            normal_velocity: DEFAULT_NORMAL_VELOCITY,
            accent_velocity: DEFAULT_ACCENT_VELOCITY,
            accent_mode: AccentMode::DownbeatAccent,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), EuclidSpecError> {
        self.params.validate()?;
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(EuclidSpecError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.midi_note > MAX_MIDI_NOTE {
            return Err(EuclidSpecError::InvalidNoteNumber {
                note: self.midi_note,
            });
        }
        if self.step_ticks == 0 {
            return Err(EuclidSpecError::InvalidSubdivisionTicks {
                ticks: self.step_ticks,
            });
        }
        if self.gate_ticks == 0 {
            return Err(EuclidSpecError::InvalidGateTicks {
                ticks: self.gate_ticks,
            });
        }
        if self.normal_velocity == 0 || self.normal_velocity > MAX_MIDI_VELOCITY {
            return Err(EuclidSpecError::InvalidVelocity {
                field: "normal_velocity",
                value: self.normal_velocity,
            });
        }
        if self.accent_velocity == 0 || self.accent_velocity > MAX_MIDI_VELOCITY {
            return Err(EuclidSpecError::InvalidVelocity {
                field: "accent_velocity",
                value: self.accent_velocity,
            });
        }
        Ok(())
    }

    pub fn cycle_ticks(&self) -> Result<u64, EuclidSpecError> {
        self.validate()?;
        u64::from(self.params.steps)
            .checked_mul(self.step_ticks)
            .ok_or(EuclidSpecError::TickOverflow)
    }

    pub fn render_pattern(&self) -> Result<EuclidPattern, EuclidSpecError> {
        self.validate()?;
        EuclidPattern::from_params(self.params)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledPulse {
    pub voice_id: u16,
    pub channel: u8,
    pub midi_note: u8,
    pub step_index: u16,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmSummary {
    pub voice_count: usize,
    pub master_cycle_ticks: u64,
    pub total_events: usize,
    pub coincident_ticks: Vec<u64>,
    pub per_voice_counts: BTreeMap<u16, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmSchedule {
    pub master_cycle_ticks: u64,
    pub events: Vec<ScheduledPulse>,
    pub summary: PolyrhythmSummary,
}

pub fn default_ppq() -> u64 {
    PPQ_BASE
}

pub fn bjorklund_steps(steps: u16, pulses: u16) -> Result<Vec<bool>, EuclidSpecError> {
    if steps < MIN_STEPS || steps > MAX_STEPS {
        return Err(EuclidSpecError::InvalidSteps {
            steps,
            min: MIN_STEPS,
            max: MAX_STEPS,
        });
    }
    if pulses > steps {
        return Err(EuclidSpecError::PulsesExceedSteps { pulses, steps });
    }
    let total = steps as usize;
    if pulses == 0 {
        return Ok(vec![false; total]);
    }
    if pulses == steps {
        return Ok(vec![true; total]);
    }

    let mut left: Vec<Vec<bool>> = (0..pulses).map(|_| vec![true]).collect();
    let mut right: Vec<Vec<bool>> = (0..(steps - pulses)).map(|_| vec![false]).collect();

    while right.len() > 1 && !left.is_empty() {
        let pair_count = left.len().min(right.len());
        let mut paired = Vec::with_capacity(pair_count);
        for idx in 0..pair_count {
            let mut merged = left[idx].clone();
            merged.extend_from_slice(&right[idx]);
            paired.push(merged);
        }
        let next_right = if left.len() > pair_count {
            left[pair_count..].to_vec()
        } else {
            right[pair_count..].to_vec()
        };
        left = paired;
        right = next_right;
    }

    let mut result = Vec::with_capacity(total);
    for group in left {
        result.extend(group);
    }
    for group in right {
        result.extend(group);
    }
    Ok(result)
}

pub fn rotate_slots(slots: &[bool], rotation: i32) -> Vec<bool> {
    let len = slots.len();
    if len == 0 {
        return Vec::new();
    }
    let shift = rotation.rem_euclid(len as i32) as usize;
    if shift == 0 {
        return slots.to_vec();
    }
    let mut rotated = vec![false; len];
    for (idx, &value) in slots.iter().enumerate() {
        rotated[(idx + shift) % len] = value;
    }
    rotated
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_u64(a: u64, b: u64) -> Result<u64, EuclidSpecError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let divisor = gcd_u64(a, b);
    let scaled = a / divisor;
    scaled
        .checked_mul(b)
        .ok_or(EuclidSpecError::CycleLengthOverflow { a, b })
}

pub fn compute_master_cycle_ticks(voices: &[EuclidVoiceSpec]) -> Result<u64, EuclidSpecError> {
    validate_voices(voices)?;
    let mut master = 1_u64;
    for voice in voices {
        let cycle = voice.cycle_ticks()?;
        master = lcm_u64(master, cycle)?;
    }
    Ok(master)
}

pub fn render_polyrhythm_cycle(
    voices: &[EuclidVoiceSpec],
    cycles: u16,
) -> Result<PolyrhythmSchedule, EuclidSpecError> {
    if cycles == 0 || cycles > MAX_CYCLE_COUNT {
        return Err(EuclidSpecError::InvalidCycleCount {
            cycles,
            max: MAX_CYCLE_COUNT,
        });
    }
    let master_cycle_ticks = compute_master_cycle_ticks(voices)?;
    let total_ticks = master_cycle_ticks
        .checked_mul(u64::from(cycles))
        .ok_or(EuclidSpecError::TickOverflow)?;
    let events = render_polyrhythm_window(voices, 0, total_ticks)?;
    let summary = build_summary(voices, master_cycle_ticks, &events);
    Ok(PolyrhythmSchedule {
        master_cycle_ticks,
        events,
        summary,
    })
}

pub fn render_polyrhythm_window(
    voices: &[EuclidVoiceSpec],
    start_tick: u64,
    end_tick: u64,
) -> Result<Vec<ScheduledPulse>, EuclidSpecError> {
    validate_voices(voices)?;
    if start_tick >= end_tick {
        return Err(EuclidSpecError::InvalidTickWindow {
            start_tick,
            end_tick,
        });
    }
    let mut events = Vec::new();
    for voice in voices {
        let pattern = voice.render_pattern()?;
        let accent_step = select_longest_gap_step(&pattern.slots);
        let cycle = voice.cycle_ticks()?;
        let first_cycle_idx = start_tick / cycle;
        let mut onset_base = first_cycle_idx
            .checked_mul(cycle)
            .ok_or(EuclidSpecError::TickOverflow)?;

        while onset_base < end_tick {
            for (step_idx, &hit) in pattern.slots.iter().enumerate() {
                if !hit {
                    continue;
                }
                let step_offset = (step_idx as u64)
                    .checked_mul(voice.step_ticks)
                    .ok_or(EuclidSpecError::TickOverflow)?;
                let onset_tick = onset_base
                    .checked_add(step_offset)
                    .ok_or(EuclidSpecError::TickOverflow)?;
                if onset_tick < start_tick {
                    continue;
                }
                if onset_tick >= end_tick {
                    break;
                }
                let accented = match voice.accent_mode {
                    AccentMode::Uniform => false,
                    AccentMode::DownbeatAccent => step_idx == 0,
                    AccentMode::LongestGapAccent => accent_step == Some(step_idx),
                };
                let velocity = if accented {
                    voice.accent_velocity
                } else {
                    voice.normal_velocity
                };
                events.push(ScheduledPulse {
                    voice_id: voice.voice_id,
                    channel: voice.channel,
                    midi_note: voice.midi_note,
                    step_index: step_idx as u16,
                    onset_tick,
                    duration_ticks: voice.gate_ticks,
                    velocity,
                    accented,
                });
            }
            onset_base = onset_base
                .checked_add(cycle)
                .ok_or(EuclidSpecError::TickOverflow)?;
        }
    }
    events.sort_by_key(|ev| (ev.onset_tick, ev.voice_id, ev.midi_note, ev.step_index));
    Ok(events)
}

pub fn preset_tresillo() -> EuclidParams {
    EuclidParams {
        steps: 8,
        pulses: 3,
        rotation: 0,
    }
}

pub fn preset_cinquillo() -> EuclidParams {
    EuclidParams {
        steps: 8,
        pulses: 5,
        rotation: 0,
    }
}

pub fn preset_west_african_bell() -> EuclidParams {
    EuclidParams {
        steps: 12,
        pulses: 7,
        rotation: 0,
    }
}

pub fn preset_bossa_nova() -> EuclidParams {
    EuclidParams {
        steps: 16,
        pulses: 5,
        rotation: 0,
    }
}

pub fn preset_samba() -> EuclidParams {
    EuclidParams {
        steps: 16,
        pulses: 7,
        rotation: 0,
    }
}

fn validate_voices(voices: &[EuclidVoiceSpec]) -> Result<(), EuclidSpecError> {
    if voices.is_empty() {
        return Err(EuclidSpecError::EmptyVoiceSet);
    }
    if voices.len() > MAX_VOICES {
        return Err(EuclidSpecError::TooManyVoices {
            count: voices.len(),
            max: MAX_VOICES,
        });
    }
    let mut seen = BTreeSet::new();
    for voice in voices {
        voice.validate()?;
        if !seen.insert(voice.voice_id) {
            return Err(EuclidSpecError::DuplicateVoiceId {
                voice_id: voice.voice_id,
            });
        }
    }
    Ok(())
}

fn select_longest_gap_step(slots: &[bool]) -> Option<usize> {
    let len = slots.len();
    if len == 0 {
        return None;
    }
    let hit_indices: Vec<usize> = slots
        .iter()
        .enumerate()
        .filter_map(|(idx, &hit)| hit.then_some(idx))
        .collect();
    if hit_indices.is_empty() {
        return None;
    }
    let mut best_step = hit_indices[0];
    let mut best_gap = 0_usize;
    for pos in 0..hit_indices.len() {
        let current = hit_indices[pos];
        let prev = if pos == 0 {
            hit_indices[hit_indices.len() - 1]
        } else {
            hit_indices[pos - 1]
        };
        let gap = if current > prev {
            current - prev
        } else {
            current + len - prev
        };
        if gap > best_gap {
            best_gap = gap;
            best_step = current;
        }
    }
    Some(best_step)
}

fn build_summary(
    voices: &[EuclidVoiceSpec],
    master_cycle_ticks: u64,
    events: &[ScheduledPulse],
) -> PolyrhythmSummary {
    let mut per_voice_counts = BTreeMap::new();
    let mut tick_voices: BTreeMap<u64, BTreeSet<u16>> = BTreeMap::new();
    for voice in voices {
        per_voice_counts.insert(voice.voice_id, 0);
    }
    for event in events {
        if let Some(count) = per_voice_counts.get_mut(&event.voice_id) {
            *count += 1;
        }
        tick_voices
            .entry(event.onset_tick)
            .or_default()
            .insert(event.voice_id);
    }
    let coincident_ticks = tick_voices
        .into_iter()
        .filter_map(|(tick, set)| (set.len() >= 2).then_some(tick))
        .collect();
    PolyrhythmSummary {
        voice_count: voices.len(),
        master_cycle_ticks,
        total_events: events.len(),
        coincident_ticks,
        per_voice_counts,
    }
}

#[cfg(test)]
mod tests;
