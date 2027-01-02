use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclideanError {
    InvalidSteps,
    PulsesExceedSteps { pulses: usize, steps: usize },
    InvalidVelocity { velocity: u8 },
    InvalidMidiNote { note: u8 },
    InvalidChannel { channel: u8 },
    InvalidTicksPerStep,
    InvalidGateTicks,
    InvalidCycleRepeats,
    EmptyVoices,
    DuplicateVoiceId { voice_id: u32 },
    CycleOverflow,
    TickOverflow,
    InvalidAccentInterval,
    GhostVelocityTooHigh { ghost: u8, accent: u8 },
    EmptyPattern,
    UnsortedEvents { index: usize },
}

impl fmt::Display for EuclideanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSteps => write!(f, "步数必须大于零"),
            Self::PulsesExceedSteps { pulses, steps } => {
                write!(f, "脉冲数 {} 不能超过步数 {}", pulses, steps)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {} 超出 MIDI 有效范围 0..=127", velocity)
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "音高编号 {} 超出 MIDI 有效范围 0..=127", note)
            }
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号 {} 超出 MIDI 有效范围 0..=15", channel)
            }
            Self::InvalidTicksPerStep => write!(f, "每步 Tick 数必须大于零"),
            Self::InvalidGateTicks => write!(f, "音符门限长度必须大于零"),
            Self::InvalidCycleRepeats => write!(f, "循环重复次数必须大于零"),
            Self::EmptyVoices => write!(f, "声部列表不能为空"),
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "声部编号 {} 重复", voice_id)
            }
            Self::CycleOverflow => write!(f, "多声部最小公倍数周期计算溢出"),
            Self::TickOverflow => write!(f, "时间轴 Tick 计算溢出"),
            Self::InvalidAccentInterval => write!(f, "重音周期必须大于零"),
            Self::GhostVelocityTooHigh { ghost, accent } => {
                write!(f, "鬼音力度 {} 不能大于重音力度 {}", ghost, accent)
            }
            Self::EmptyPattern => write!(f, "节奏模式不能为空"),
            Self::UnsortedEvents { index } => {
                write!(f, "事件流在第 {} 项未按确定性顺序排列", index)
            }
        }
    }
}

impl Error for EuclideanError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitAccent {
    Accent,
    Regular,
    Ghost,
}

impl HitAccent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Accent => "重音",
            Self::Regular => "常规",
            Self::Ghost => "鬼音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityMap {
    accent_velocity: u8,
    regular_velocity: u8,
    ghost_velocity: u8,
    accent_every: usize,
    ghost_every_hit: usize,
}

impl VelocityMap {
    pub fn new(
        accent_velocity: u8,
        regular_velocity: u8,
        ghost_velocity: u8,
        accent_every: usize,
        ghost_every_hit: usize,
    ) -> Result<Self, EuclideanError> {
        if accent_velocity > 127 {
            return Err(EuclideanError::InvalidVelocity {
                velocity: accent_velocity,
            });
        }
        if regular_velocity > 127 {
            return Err(EuclideanError::InvalidVelocity {
                velocity: regular_velocity,
            });
        }
        if ghost_velocity > 127 {
            return Err(EuclideanError::InvalidVelocity {
                velocity: ghost_velocity,
            });
        }
        if accent_every == 0 {
            return Err(EuclideanError::InvalidAccentInterval);
        }
        if ghost_velocity > accent_velocity {
            return Err(EuclideanError::GhostVelocityTooHigh {
                ghost: ghost_velocity,
                accent: accent_velocity,
            });
        }
        Ok(Self {
            accent_velocity,
            regular_velocity,
            ghost_velocity,
            accent_every,
            ghost_every_hit,
        })
    }

    pub fn standard(
        accent_velocity: u8,
        regular_velocity: u8,
        ghost_velocity: u8,
    ) -> Result<Self, EuclideanError> {
        Self::new(accent_velocity, regular_velocity, ghost_velocity, 4, 2)
    }

    pub fn accent_velocity(&self) -> u8 {
        self.accent_velocity
    }

    pub fn regular_velocity(&self) -> u8 {
        self.regular_velocity
    }

    pub fn ghost_velocity(&self) -> u8 {
        self.ghost_velocity
    }

    pub fn classify_hit(&self, step_index: usize, hit_ordinal: usize) -> HitAccent {
        if step_index % self.accent_every == 0 {
            HitAccent::Accent
        } else if self.ghost_every_hit > 0 && hit_ordinal % self.ghost_every_hit == 1 {
            HitAccent::Ghost
        } else {
            HitAccent::Regular
        }
    }

    pub fn velocity_for(&self, accent: HitAccent) -> u8 {
        match accent {
            HitAccent::Accent => self.accent_velocity,
            HitAccent::Regular => self.regular_velocity,
            HitAccent::Ghost => self.ghost_velocity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPattern {
    steps: usize,
    pulses: usize,
    rotation: i64,
    pattern: Vec<bool>,
}

impl EuclideanPattern {
    pub fn new(pulses: usize, steps: usize, rotation: i64) -> Result<Self, EuclideanError> {
        let base = build_bjorklund_distribution(pulses, steps)?;
        let rotated = apply_circular_rotation(&base, rotation)?;
        Ok(Self {
            steps,
            pulses,
            rotation,
            pattern: rotated,
        })
    }

    pub fn bjorklund(pulses: usize, steps: usize) -> Result<Vec<bool>, EuclideanError> {
        build_bjorklund_distribution(pulses, steps)
    }

    pub fn rotate_pattern(source: &[bool], offset: i64) -> Result<Vec<bool>, EuclideanError> {
        apply_circular_rotation(source, offset)
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn pulses(&self) -> usize {
        self.pulses
    }

    pub fn rotation(&self) -> i64 {
        self.rotation
    }

    pub fn normalized_rotation(&self) -> usize {
        normalize_offset(self.rotation, self.steps)
    }

    pub fn as_slice(&self) -> &[bool] {
        &self.pattern
    }

    pub fn is_hit(&self, step: usize) -> bool {
        if self.steps == 0 {
            return false;
        }
        self.pattern[step % self.steps]
    }

    pub fn hit_indices(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.pulses);
        for (idx, active) in self.pattern.iter().enumerate() {
            if *active {
                out.push(idx);
            }
        }
        out
    }

    pub fn rotated(&self, extra_offset: i64) -> Result<Self, EuclideanError> {
        let next_rotation = self
            .rotation
            .checked_add(extra_offset)
            .ok_or(EuclideanError::CycleOverflow)?;
        let next_pattern = apply_circular_rotation(&self.pattern, extra_offset)?;
        Ok(Self {
            steps: self.steps,
            pulses: self.pulses,
            rotation: next_rotation,
            pattern: next_pattern,
        })
    }

    pub fn to_bit_string(&self) -> String {
        let mut out = String::with_capacity(self.steps);
        for active in &self.pattern {
            if *active {
                out.push('1');
            } else {
                out.push('0');
            }
        }
        out
    }

    pub fn inter_onset_gaps(&self) -> Vec<usize> {
        let hits = self.hit_indices();
        if hits.is_empty() {
            return Vec::new();
        }
        let mut gaps = Vec::with_capacity(hits.len());
        for i in 0..hits.len() {
            let current = hits[i];
            let next = if i + 1 < hits.len() {
                hits[i + 1]
            } else {
                hits[0] + self.steps
            };
            gaps.push(next - current);
        }
        gaps
    }

    pub fn min_gap(&self) -> usize {
        match self.inter_onset_gaps().into_iter().min() {
            Some(v) => v,
            None => 0,
        }
    }

    pub fn max_gap(&self) -> usize {
        match self.inter_onset_gaps().into_iter().max() {
            Some(v) => v,
            None => 0,
        }
    }

    pub fn is_maximally_even(&self) -> bool {
        if self.pulses <= 1 {
            return true;
        }
        self.max_gap().saturating_sub(self.min_gap()) <= 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanVoice {
    voice_id: u32,
    name: String,
    channel: u8,
    note: u8,
    pattern: EuclideanPattern,
    velocity_map: VelocityMap,
    gate_ticks: u64,
}

impl EuclideanVoice {
    pub fn new(
        voice_id: u32,
        name: String,
        channel: u8,
        note: u8,
        pattern: EuclideanPattern,
        velocity_map: VelocityMap,
        gate_ticks: u64,
    ) -> Result<Self, EuclideanError> {
        if channel > 15 {
            return Err(EuclideanError::InvalidChannel { channel });
        }
        if note > 127 {
            return Err(EuclideanError::InvalidMidiNote { note });
        }
        if gate_ticks == 0 {
            return Err(EuclideanError::InvalidGateTicks);
        }
        Ok(Self {
            voice_id,
            name,
            channel,
            note,
            pattern,
            velocity_map,
            gate_ticks,
        })
    }

    pub fn voice_id(&self) -> u32 {
        self.voice_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn note(&self) -> u8 {
        self.note
    }

    pub fn pattern(&self) -> &EuclideanPattern {
        &self.pattern
    }

    pub fn velocity_map(&self) -> &VelocityMap {
        &self.velocity_map
    }

    pub fn gate_ticks(&self) -> u64 {
        self.gate_ticks
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiNoteEvent {
    pub tick: u64,
    pub note: u8,
    pub voice_id: u32,
    pub channel: u8,
    pub step_index: usize,
    pub end_tick: u64,
    pub velocity: u8,
    pub accent: HitAccent,
    pub cycle_step: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolymetricSummary {
    pub lcm_steps: usize,
    pub total_steps: usize,
    pub total_ticks: u64,
    pub total_events: usize,
    pub events_per_voice: BTreeMap<u32, usize>,
    pub accent_counts: BTreeMap<String, usize>,
    pub active_steps: BTreeSet<usize>,
    pub density_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymetricConfig {
    ticks_per_step: u64,
    cycle_repeats: usize,
    voices: Vec<EuclideanVoice>,
}

impl PolymetricConfig {
    pub fn new(
        ticks_per_step: u64,
        cycle_repeats: usize,
        voices: Vec<EuclideanVoice>,
    ) -> Result<Self, EuclideanError> {
        if ticks_per_step == 0 {
            return Err(EuclideanError::InvalidTicksPerStep);
        }
        if cycle_repeats == 0 {
            return Err(EuclideanError::InvalidCycleRepeats);
        }
        if voices.is_empty() {
            return Err(EuclideanError::EmptyVoices);
        }
        let mut seen = BTreeSet::new();
        for voice in &voices {
            if !seen.insert(voice.voice_id) {
                return Err(EuclideanError::DuplicateVoiceId {
                    voice_id: voice.voice_id,
                });
            }
        }
        Ok(Self {
            ticks_per_step,
            cycle_repeats,
            voices,
        })
    }

    pub fn ticks_per_step(&self) -> u64 {
        self.ticks_per_step
    }

    pub fn cycle_repeats(&self) -> usize {
        self.cycle_repeats
    }

    pub fn voices(&self) -> &[EuclideanVoice] {
        &self.voices
    }

    pub fn lcm_cycle_steps(&self) -> Result<usize, EuclideanError> {
        let mut acc = 1usize;
        for voice in &self.voices {
            acc = lcm_usize(acc, voice.pattern.steps())?;
        }
        Ok(acc)
    }

    pub fn total_steps(&self) -> Result<usize, EuclideanError> {
        self.lcm_cycle_steps()?
            .checked_mul(self.cycle_repeats)
            .ok_or(EuclideanError::CycleOverflow)
    }

    pub fn total_ticks(&self) -> Result<u64, EuclideanError> {
        let total_steps =
            u64::try_from(self.total_steps()?).map_err(|_| EuclideanError::TickOverflow)?;
        total_steps
            .checked_mul(self.ticks_per_step)
            .ok_or(EuclideanError::TickOverflow)
    }

    pub fn build_events(&self) -> Result<Vec<MidiNoteEvent>, EuclideanError> {
        let total_steps = self.total_steps()?;
        let mut events = Vec::new();
        let mut sorted_voices: Vec<&EuclideanVoice> = self.voices.iter().collect();
        sorted_voices.sort_by_key(|v| v.voice_id);

        for voice in sorted_voices {
            let mut hit_ordinal = 0usize;
            for global_step in 0..total_steps {
                let local_step = global_step % voice.pattern.steps();
                if !voice.pattern.is_hit(local_step) {
                    continue;
                }
                let global_step_u64 =
                    u64::try_from(global_step).map_err(|_| EuclideanError::TickOverflow)?;
                let tick = global_step_u64
                    .checked_mul(self.ticks_per_step)
                    .ok_or(EuclideanError::TickOverflow)?;
                let end_tick = tick
                    .checked_add(voice.gate_ticks)
                    .ok_or(EuclideanError::TickOverflow)?;
                let accent = voice.velocity_map.classify_hit(global_step, hit_ordinal);
                let velocity = voice.velocity_map.velocity_for(accent);
                hit_ordinal += 1;

                events.push(MidiNoteEvent {
                    tick,
                    note: voice.note,
                    voice_id: voice.voice_id,
                    channel: voice.channel,
                    step_index: local_step,
                    end_tick,
                    velocity,
                    accent,
                    cycle_step: global_step,
                });
            }
        }

        events.sort();
        validate_euclidean_stream(&events)?;
        Ok(events)
    }

    pub fn summarize(&self) -> Result<PolymetricSummary, EuclideanError> {
        let lcm_steps = self.lcm_cycle_steps()?;
        let total_steps = self.total_steps()?;
        let total_ticks = self.total_ticks()?;
        let events = self.build_events()?;
        let mut events_per_voice = BTreeMap::new();
        let mut accent_counts = BTreeMap::new();
        let mut active_steps = BTreeSet::new();

        for voice in &self.voices {
            events_per_voice.insert(voice.voice_id, 0usize);
        }
        accent_counts.insert(HitAccent::Accent.label().to_string(), 0usize);
        accent_counts.insert(HitAccent::Regular.label().to_string(), 0usize);
        accent_counts.insert(HitAccent::Ghost.label().to_string(), 0usize);

        for ev in &events {
            if let Some(count) = events_per_voice.get_mut(&ev.voice_id) {
                *count += 1;
            }
            let key = ev.accent.label().to_string();
            if let Some(count) = accent_counts.get_mut(&key) {
                *count += 1;
            }
            active_steps.insert(ev.cycle_step);
        }

        let density_ratio = if total_steps == 0 {
            0.0
        } else {
            active_steps.len() as f64 / total_steps as f64
        };

        Ok(PolymetricSummary {
            lcm_steps,
            total_steps,
            total_ticks,
            total_events: events.len(),
            events_per_voice,
            accent_counts,
            active_steps,
            density_ratio,
        })
    }
}

pub fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_usize(a: usize, b: usize) -> Result<usize, EuclideanError> {
    if a == 0 || b == 0 {
        return Err(EuclideanError::InvalidSteps);
    }
    let g = gcd_usize(a, b);
    (a / g).checked_mul(b).ok_or(EuclideanError::CycleOverflow)
}

pub fn build_bjorklund_distribution(
    pulses: usize,
    steps: usize,
) -> Result<Vec<bool>, EuclideanError> {
    if steps == 0 {
        return Err(EuclideanError::InvalidSteps);
    }
    if pulses > steps {
        return Err(EuclideanError::PulsesExceedSteps { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut head: Vec<Vec<bool>> = Vec::with_capacity(pulses);
    for _ in 0..pulses {
        head.push(vec![true]);
    }
    let mut tail: Vec<Vec<bool>> = Vec::with_capacity(steps - pulses);
    for _ in 0..(steps - pulses) {
        tail.push(vec![false]);
    }

    while tail.len() > 1 {
        let pair_count = head.len().min(tail.len());
        let mut next_head = Vec::with_capacity(pair_count);
        for _ in 0..pair_count {
            let mut merged = head.remove(0);
            let mut back = tail.remove(0);
            merged.append(&mut back);
            next_head.push(merged);
        }
        if !head.is_empty() {
            tail = head;
        }
        head = next_head;
    }

    let mut result = Vec::with_capacity(steps);
    for mut group in head {
        result.append(&mut group);
    }
    for mut group in tail {
        result.append(&mut group);
    }
    Ok(result)
}

fn normalize_offset(offset: i64, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let m = i128::from(offset).rem_euclid(len as i128);
    m as usize
}

pub fn apply_circular_rotation(source: &[bool], offset: i64) -> Result<Vec<bool>, EuclideanError> {
    if source.is_empty() {
        return Err(EuclideanError::EmptyPattern);
    }
    let len = source.len();
    let shift = normalize_offset(offset, len);
    let mut out = vec![false; len];
    for (idx, val) in source.iter().enumerate() {
        let dest = (idx + shift) % len;
        out[dest] = *val;
    }
    Ok(out)
}

pub fn validate_euclidean_stream(events: &[MidiNoteEvent]) -> Result<(), EuclideanError> {
    for idx in 1..events.len() {
        if events[idx - 1] > events[idx] {
            return Err(EuclideanError::UnsortedEvents { index: idx });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
