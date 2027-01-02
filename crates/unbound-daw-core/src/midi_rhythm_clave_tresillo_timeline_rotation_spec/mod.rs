use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineRhythmError {
    ZeroStepCount,
    ZeroOnsets,
    EmptyPattern,
    InvalidStepIndex { index: usize, steps: usize },
    InvalidTempoBpm,
    InvalidTicksPerQuarter,
    InvalidStepsPerQuarter,
    InvalidVelocity { value: u8 },
    InvalidMidiNote { value: u8 },
    InvalidMidiChannel { value: u8 },
    InvalidGateRatio,
    InvalidSwingRatio,
    InvalidCycleCount,
    InvalidMetricGrouping { steps: usize, group_count: usize },
    InvalidOnsetSelection { index: usize, onset_count: usize },
    IncompatiblePatternLengths { first: usize, second: usize },
    InvalidBinarySymbol { ch: char },
    TimestampOverflow,
}

impl fmt::Display for TimelineRhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroStepCount => write!(f, "时间线步数必须大于零"),
            Self::ZeroOnsets => write!(f, "节拍型至少需要一个有效起音脉冲"),
            Self::EmptyPattern => write!(f, "节拍型二进制描述为空"),
            Self::InvalidStepIndex { index, steps } => {
                write!(f, "步索引 {index} 超出时间线长度 {steps}")
            }
            Self::InvalidTempoBpm => write!(f, "速度 BPM 必须为有限正数"),
            Self::InvalidTicksPerQuarter => write!(f, "每四分音符 Tick 数必须大于零"),
            Self::InvalidStepsPerQuarter => write!(f, "每四分音符步进细分必须大于零"),
            Self::InvalidVelocity { value } => {
                write!(f, "MIDI 力度 {value} 非法，必须在 1 到 127 之间")
            }
            Self::InvalidMidiNote { value } => {
                write!(f, "MIDI 音高 {value} 非法，必须在 0 到 127 之间")
            }
            Self::InvalidMidiChannel { value } => {
                write!(f, "MIDI 通道 {value} 非法，必须在 0 到 15 之间")
            }
            Self::InvalidGateRatio => write!(f, "门限时长比例必须在 (0.0, 1.0] 范围内"),
            Self::InvalidSwingRatio => write!(f, "摇摆偏移比例必须在 [-0.25, 0.25] 范围内"),
            Self::InvalidCycleCount => write!(f, "循环周期数必须大于零"),
            Self::InvalidMetricGrouping { steps, group_count } => {
                write!(
                    f,
                    "强拍分组数 {group_count} 必须大于零且能整除时间线步数 {steps}"
                )
            }
            Self::InvalidOnsetSelection { index, onset_count } => {
                write!(f, "起音序号 {index} 超出起音总数 {onset_count}")
            }
            Self::IncompatiblePatternLengths { first, second } => {
                write!(f, "时间线长度不一致：{first} 与 {second} 无法直接对比")
            }
            Self::InvalidBinarySymbol { ch } => {
                write!(f, "二进制节拍字符串包含非法字符 '{ch}'")
            }
            Self::TimestampOverflow => write!(f, "MIDI 脉冲时间戳计算发生溢出"),
        }
    }
}

impl Error for TimelineRhythmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimelineFamily {
    Tresillo,
    Cinquillo,
    SonClave32,
    SonClave23,
    RumbaClave32,
    RumbaClave23,
    BossaNovaClave,
    BembeStandard,
    BembeReverse,
    Custom,
}

impl TimelineFamily {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Tresillo => "Tresillo（3-3-2 三拍切分）",
            Self::Cinquillo => "Cinquillo（2-1-2-1-2 五击）",
            Self::SonClave32 => "Son Clave 3-2",
            Self::SonClave23 => "Son Clave 2-3",
            Self::RumbaClave32 => "Rumba Clave 3-2",
            Self::RumbaClave23 => "Rumba Clave 2-3",
            Self::BossaNovaClave => "Bossa Nova Clave",
            Self::BembeStandard => "Bembé 标准 12/8 钟型",
            Self::BembeReverse => "Bembé 反向旋转 12/8 钟型",
            Self::Custom => "自定义时间线",
        }
    }

    pub fn default_group_count(self) -> usize {
        match self {
            Self::Tresillo | Self::Cinquillo => 2,
            Self::SonClave32
            | Self::SonClave23
            | Self::RumbaClave32
            | Self::RumbaClave23
            | Self::BossaNovaClave => 4,
            Self::BembeStandard | Self::BembeReverse => 4,
            Self::Custom => 4,
        }
    }

    pub fn preset_spec(self) -> Option<(usize, &'static [usize])> {
        match self {
            Self::Tresillo => Some((8, &[0, 3, 6])),
            Self::Cinquillo => Some((8, &[0, 2, 3, 5, 6])),
            Self::SonClave32 => Some((16, &[0, 3, 6, 10, 12])),
            Self::SonClave23 => Some((16, &[2, 4, 8, 11, 14])),
            Self::RumbaClave32 => Some((16, &[0, 3, 7, 10, 12])),
            Self::RumbaClave23 => Some((16, &[2, 4, 8, 11, 15])),
            Self::BossaNovaClave => Some((16, &[0, 3, 6, 10, 13])),
            Self::BembeStandard => Some((12, &[0, 2, 4, 5, 7, 9, 11])),
            Self::BembeReverse => Some((12, &[0, 2, 3, 5, 7, 8, 10])),
            Self::Custom => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelinePattern {
    pub family: TimelineFamily,
    pub name: String,
    pub steps: usize,
    pub onsets: Vec<usize>,
    pub rotation: i64,
}

impl TimelinePattern {
    pub fn from_family(family: TimelineFamily) -> Result<Self, TimelineRhythmError> {
        let Some((steps, raw_onsets)) = family.preset_spec() else {
            return Err(TimelineRhythmError::ZeroOnsets);
        };
        Ok(Self {
            family,
            name: family.display_name().to_string(),
            steps,
            onsets: raw_onsets.to_vec(),
            rotation: 0,
        })
    }

    pub fn new(
        name: impl Into<String>,
        steps: usize,
        onsets: Vec<usize>,
    ) -> Result<Self, TimelineRhythmError> {
        if steps == 0 {
            return Err(TimelineRhythmError::ZeroStepCount);
        }
        let mut unique = BTreeSet::new();
        for index in onsets {
            if index >= steps {
                return Err(TimelineRhythmError::InvalidStepIndex { index, steps });
            }
            unique.insert(index);
        }
        if unique.is_empty() {
            return Err(TimelineRhythmError::ZeroOnsets);
        }
        Ok(Self {
            family: TimelineFamily::Custom,
            name: name.into(),
            steps,
            onsets: unique.into_iter().collect(),
            rotation: 0,
        })
    }

    pub fn from_binary_string(
        name: impl Into<String>,
        bits: &str,
    ) -> Result<Self, TimelineRhythmError> {
        let mut step_index = 0usize;
        let mut onsets = Vec::new();
        for ch in bits.chars() {
            match ch {
                ' ' | '\t' | '|' | '_' => {}
                'x' | 'X' | '1' => {
                    onsets.push(step_index);
                    step_index += 1;
                }
                '.' | '-' | '0' => {
                    step_index += 1;
                }
                other => return Err(TimelineRhythmError::InvalidBinarySymbol { ch: other }),
            }
        }
        if step_index == 0 {
            return Err(TimelineRhythmError::EmptyPattern);
        }
        Self::new(name, step_index, onsets)
    }

    pub fn to_binary_string(&self) -> String {
        let mask = self.to_step_mask();
        mask.into_iter()
            .map(|hit| if hit { 'x' } else { '.' })
            .collect()
    }

    pub fn to_step_mask(&self) -> Vec<bool> {
        let mut mask = vec![false; self.steps];
        for &onset in &self.onsets {
            if onset < self.steps {
                mask[onset] = true;
            }
        }
        mask
    }

    pub fn rotate_left(&self, amount: usize) -> Self {
        let shift = amount % self.steps;
        let delta = match i64::try_from(shift) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let mut rotated: Vec<usize> = self
            .onsets
            .iter()
            .map(|&idx| (idx + self.steps - shift) % self.steps)
            .collect();
        rotated.sort_unstable();
        Self {
            family: self.family,
            name: self.name.clone(),
            steps: self.steps,
            onsets: rotated,
            rotation: self.rotation - delta,
        }
    }

    pub fn rotate_right(&self, amount: usize) -> Self {
        let shift = amount % self.steps;
        let delta = match i64::try_from(shift) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let mut rotated: Vec<usize> = self
            .onsets
            .iter()
            .map(|&idx| (idx + shift) % self.steps)
            .collect();
        rotated.sort_unstable();
        Self {
            family: self.family,
            name: self.name.clone(),
            steps: self.steps,
            onsets: rotated,
            rotation: self.rotation + delta,
        }
    }

    pub fn rotate_signed(&self, delta: i64) -> Self {
        let steps_i64 = match i64::try_from(self.steps) {
            Ok(v) => v,
            Err(_) => 1,
        };
        let rem = delta.rem_euclid(steps_i64);
        let shift = match usize::try_from(rem) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let mut next = self.rotate_right(shift);
        next.rotation = self.rotation + delta;
        next
    }

    pub fn shift_to_anchor(
        &self,
        onset_order: usize,
        target_anchor: usize,
    ) -> Result<Self, TimelineRhythmError> {
        if onset_order >= self.onsets.len() {
            return Err(TimelineRhythmError::InvalidOnsetSelection {
                index: onset_order,
                onset_count: self.onsets.len(),
            });
        }
        if target_anchor >= self.steps {
            return Err(TimelineRhythmError::InvalidStepIndex {
                index: target_anchor,
                steps: self.steps,
            });
        }
        let source_step = self.onsets[onset_order];
        let delta = (target_anchor + self.steps - source_step) % self.steps;
        Ok(self.rotate_right(delta))
    }

    pub fn toggle_step(&self, step: usize) -> Result<Self, TimelineRhythmError> {
        if step >= self.steps {
            return Err(TimelineRhythmError::InvalidStepIndex {
                index: step,
                steps: self.steps,
            });
        }
        let mut set: BTreeSet<usize> = self.onsets.iter().copied().collect();
        if set.contains(&step) {
            set.remove(&step);
        } else {
            set.insert(step);
        }
        if set.is_empty() {
            return Err(TimelineRhythmError::ZeroOnsets);
        }
        Ok(Self {
            family: TimelineFamily::Custom,
            name: self.name.clone(),
            steps: self.steps,
            onsets: set.into_iter().collect(),
            rotation: self.rotation,
        })
    }

    pub fn invert_complement(&self) -> Result<Self, TimelineRhythmError> {
        let existing: BTreeSet<usize> = self.onsets.iter().copied().collect();
        let complement: Vec<usize> = (0..self.steps)
            .filter(|idx| !existing.contains(idx))
            .collect();
        if complement.is_empty() {
            return Err(TimelineRhythmError::ZeroOnsets);
        }
        Ok(Self {
            family: TimelineFamily::Custom,
            name: format!("{}（反演）", self.name),
            steps: self.steps,
            onsets: complement,
            rotation: 0,
        })
    }

    pub fn inter_onset_intervals(&self) -> Vec<usize> {
        let count = self.onsets.len();
        if count == 0 {
            return Vec::new();
        }
        let mut intervals = Vec::with_capacity(count);
        for i in 0..count {
            let current = self.onsets[i];
            let next = if i + 1 < count {
                self.onsets[i + 1]
            } else {
                self.onsets[0] + self.steps
            };
            intervals.push(next - current);
        }
        intervals
    }

    pub fn necklace_canonical(&self) -> (Self, usize) {
        let mut best_pattern = self.clone();
        let mut best_shift = 0usize;
        for shift in 1..self.steps {
            let candidate = self.rotate_left(shift);
            if candidate.onsets < best_pattern.onsets {
                best_pattern = candidate;
                best_shift = shift;
            }
        }
        (best_pattern, best_shift)
    }

    pub fn is_rotational_equivalent(&self, other: &Self) -> Option<usize> {
        if self.steps != other.steps || self.onsets.len() != other.onsets.len() {
            return None;
        }
        for shift in 0..self.steps {
            if self.rotate_right(shift).onsets == other.onsets {
                return Some(shift);
            }
        }
        None
    }

    pub fn enumerate_rotations(
        &self,
        group_count: usize,
    ) -> Result<Vec<RotationMatch>, TimelineRhythmError> {
        let _ = compute_metric_weights(self.steps, group_count)?;
        let mut results = Vec::with_capacity(self.steps);
        for shift in 0..self.steps {
            let rotated = self.rotate_right(shift);
            let syncopation = analyze_syncopation(&rotated, group_count)?;
            let anchor_aligned = rotated.onsets.first().copied() == Some(0);
            results.push(RotationMatch {
                rotation_steps: shift,
                pattern: rotated,
                syncopation,
                anchor_aligned,
            });
        }
        Ok(results)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncopationMetrics {
    pub step_count: usize,
    pub onset_count: usize,
    pub offbeat_count: usize,
    pub density: f64,
    pub inter_onset_intervals: Vec<usize>,
    pub is_asymmetric: bool,
    pub is_maximally_even: bool,
    pub has_odd_cardinality: bool,
    pub metric_strong_steps: Vec<usize>,
    pub mean_syncopation_distance: f64,
    pub max_syncopation_distance: usize,
    pub lhl_syncopation_score: u32,
    pub hamming_to_even_grid: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationMatch {
    pub rotation_steps: usize,
    pub pattern: TimelinePattern,
    pub syncopation: SyncopationMetrics,
    pub anchor_aligned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PatternComparison {
    pub steps: usize,
    pub hamming_distance: usize,
    pub circular_min_hamming: usize,
    pub best_rotation_offset: usize,
    pub shared_onsets: Vec<usize>,
    pub only_in_first: Vec<usize>,
    pub only_in_second: Vec<usize>,
    pub jaccard_similarity: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiPulseConfig {
    pub channel: u8,
    pub note: u8,
    pub accent_note: Option<u8>,
    pub tempo_bpm: f64,
    pub ticks_per_quarter: u32,
    pub steps_per_quarter: u32,
    pub cycles: u32,
    pub base_velocity: u8,
    pub accent_velocity: u8,
    pub ghost_velocity: u8,
    pub gate_ratio: f64,
    pub swing_offset_ratio: f64,
    pub humanize_tick_jitter: BTreeMap<usize, i64>,
}

impl Default for MidiPulseConfig {
    fn default() -> Self {
        Self {
            channel: 9,
            note: 75,
            accent_note: Some(76),
            tempo_bpm: 120.0,
            ticks_per_quarter: 480,
            steps_per_quarter: 4,
            cycles: 2,
            base_velocity: 92,
            accent_velocity: 118,
            ghost_velocity: 68,
            gate_ratio: 0.45,
            swing_offset_ratio: 0.0,
            humanize_tick_jitter: BTreeMap::new(),
        }
    }
}

impl MidiPulseConfig {
    pub fn validate(&self) -> Result<(), TimelineRhythmError> {
        if self.channel > 15 {
            return Err(TimelineRhythmError::InvalidMidiChannel {
                value: self.channel,
            });
        }
        if self.note > 127 {
            return Err(TimelineRhythmError::InvalidMidiNote { value: self.note });
        }
        if let Some(accent) = self.accent_note
            && accent > 127
        {
            return Err(TimelineRhythmError::InvalidMidiNote { value: accent });
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(TimelineRhythmError::InvalidTempoBpm);
        }
        if self.ticks_per_quarter == 0 {
            return Err(TimelineRhythmError::InvalidTicksPerQuarter);
        }
        if self.steps_per_quarter == 0 {
            return Err(TimelineRhythmError::InvalidStepsPerQuarter);
        }
        if self.cycles == 0 {
            return Err(TimelineRhythmError::InvalidCycleCount);
        }
        for value in [
            self.base_velocity,
            self.accent_velocity,
            self.ghost_velocity,
        ] {
            if value == 0 || value > 127 {
                return Err(TimelineRhythmError::InvalidVelocity { value });
            }
        }
        if !self.gate_ratio.is_finite() || self.gate_ratio <= 0.0 || self.gate_ratio > 1.0 {
            return Err(TimelineRhythmError::InvalidGateRatio);
        }
        if !self.swing_offset_ratio.is_finite()
            || self.swing_offset_ratio < -0.25
            || self.swing_offset_ratio > 0.25
        {
            return Err(TimelineRhythmError::InvalidSwingRatio);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiPulseEvent {
    pub cycle_index: u32,
    pub step_index: usize,
    pub onset_order: usize,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub end_tick: u64,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub is_downbeat_anchor: bool,
    pub is_syncopated: bool,
    pub distance_to_strong_beat: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiPulseReport {
    pub events: Vec<MidiPulseEvent>,
    pub total_ticks: u64,
    pub total_duration_ms: f64,
    pub events_per_cycle: usize,
    pub accented_event_count: usize,
    pub velocity_histogram: BTreeMap<u8, usize>,
}

pub fn circular_distance(a: usize, b: usize, steps: usize) -> usize {
    if steps == 0 {
        return 0;
    }
    let lhs = a % steps;
    let rhs = b % steps;
    let forward = (lhs + steps - rhs) % steps;
    let backward = (rhs + steps - lhs) % steps;
    forward.min(backward)
}

pub fn compute_metric_weights(
    steps: usize,
    group_count: usize,
) -> Result<Vec<i32>, TimelineRhythmError> {
    if steps == 0 {
        return Err(TimelineRhythmError::ZeroStepCount);
    }
    if group_count == 0 || !steps.is_multiple_of(group_count) {
        return Err(TimelineRhythmError::InvalidMetricGrouping { steps, group_count });
    }
    let group_size = steps / group_count;
    let mut weights = Vec::with_capacity(steps);
    for idx in 0..steps {
        let weight = if idx == 0 {
            3
        } else if group_count.is_multiple_of(2) && idx == steps / 2 {
            2
        } else if idx % group_size == 0 {
            1
        } else if group_size.is_multiple_of(2) && (idx % group_size) == (group_size / 2) {
            0
        } else {
            -1
        };
        weights.push(weight);
    }
    Ok(weights)
}

fn check_maximally_even(onsets: &[usize], steps: usize) -> bool {
    let k = onsets.len();
    if k <= 1 || k >= steps {
        return true;
    }
    for span in 1..k {
        let mut min_dist = usize::MAX;
        let mut max_dist = 0usize;
        for i in 0..k {
            let a = onsets[i];
            let b = onsets[(i + span) % k];
            let dist = if b >= a { b - a } else { b + steps - a };
            min_dist = min_dist.min(dist);
            max_dist = max_dist.max(dist);
        }
        if max_dist - min_dist > 1 {
            return false;
        }
    }
    true
}

pub fn analyze_syncopation(
    pattern: &TimelinePattern,
    group_count: usize,
) -> Result<SyncopationMetrics, TimelineRhythmError> {
    let weights = compute_metric_weights(pattern.steps, group_count)?;
    let strong_steps: Vec<usize> = weights
        .iter()
        .enumerate()
        .filter_map(|(idx, &w)| if w >= 1 { Some(idx) } else { None })
        .collect();
    let strong_set: BTreeSet<usize> = strong_steps.iter().copied().collect();
    let mask = pattern.to_step_mask();

    let mut offbeat_count = 0usize;
    let mut distance_sum = 0usize;
    let mut max_distance = 0usize;
    let mut lhl_score = 0u32;

    for &onset in &pattern.onsets {
        let dist = match strong_steps
            .iter()
            .map(|&anchor| circular_distance(onset, anchor, pattern.steps))
            .min()
        {
            Some(v) => v,
            None => 0,
        };
        distance_sum += dist;
        max_distance = max_distance.max(dist);
        if !strong_set.contains(&onset) {
            offbeat_count += 1;
        }
        let next_step = (onset + 1) % pattern.steps;
        if !mask[next_step] && weights[next_step] > weights[onset] {
            let diff = weights[next_step] - weights[onset];
            if let Ok(v) = u32::try_from(diff) {
                lhl_score += v;
            }
        }
    }

    let intervals = pattern.inter_onset_intervals();
    let first_ioi = match intervals.first().copied() {
        Some(v) => v,
        None => 0,
    };
    let is_asymmetric = intervals.iter().any(|&gap| gap != first_ioi);
    let is_maximally_even = check_maximally_even(&pattern.onsets, pattern.steps);
    let has_odd_cardinality = pattern.onsets.len() % 2 == 1;

    let even_set: BTreeSet<usize> = (0..pattern.onsets.len())
        .map(|i| (i * pattern.steps) / pattern.onsets.len())
        .collect();
    let mut hamming_to_even_grid = 0usize;
    for idx in 0..pattern.steps {
        if mask[idx] != even_set.contains(&idx) {
            hamming_to_even_grid += 1;
        }
    }

    let onset_count = pattern.onsets.len();
    let density = onset_count as f64 / pattern.steps as f64;
    let mean_syncopation_distance = distance_sum as f64 / onset_count as f64;

    Ok(SyncopationMetrics {
        step_count: pattern.steps,
        onset_count,
        offbeat_count,
        density,
        inter_onset_intervals: intervals,
        is_asymmetric,
        is_maximally_even,
        has_odd_cardinality,
        metric_strong_steps: strong_steps,
        mean_syncopation_distance,
        max_syncopation_distance: max_distance,
        lhl_syncopation_score: lhl_score,
        hamming_to_even_grid,
    })
}

pub fn compare_patterns(
    first: &TimelinePattern,
    second: &TimelinePattern,
) -> Result<PatternComparison, TimelineRhythmError> {
    if first.steps != second.steps {
        return Err(TimelineRhythmError::IncompatiblePatternLengths {
            first: first.steps,
            second: second.steps,
        });
    }
    let set_a: BTreeSet<usize> = first.onsets.iter().copied().collect();
    let set_b: BTreeSet<usize> = second.onsets.iter().copied().collect();

    let shared_onsets: Vec<usize> = set_a.intersection(&set_b).copied().collect();
    let only_in_first: Vec<usize> = set_a.difference(&set_b).copied().collect();
    let only_in_second: Vec<usize> = set_b.difference(&set_a).copied().collect();
    let union_count = set_a.union(&set_b).count();
    let hamming_distance = only_in_first.len() + only_in_second.len();

    let mut circular_min_hamming = hamming_distance;
    let mut best_rotation_offset = 0usize;
    let mask_b = second.to_step_mask();

    for shift in 0..first.steps {
        let rotated = first.rotate_right(shift);
        let mask_a = rotated.to_step_mask();
        let diff = mask_a
            .iter()
            .zip(mask_b.iter())
            .filter(|(a, b)| a != b)
            .count();
        if diff < circular_min_hamming {
            circular_min_hamming = diff;
            best_rotation_offset = shift;
        }
    }

    let jaccard_similarity = if union_count == 0 {
        1.0
    } else {
        shared_onsets.len() as f64 / union_count as f64
    };

    Ok(PatternComparison {
        steps: first.steps,
        hamming_distance,
        circular_min_hamming,
        best_rotation_offset,
        shared_onsets,
        only_in_first,
        only_in_second,
        jaccard_similarity,
    })
}

pub fn emit_midi_pulses(
    pattern: &TimelinePattern,
    config: &MidiPulseConfig,
    group_count: usize,
) -> Result<MidiPulseReport, TimelineRhythmError> {
    config.validate()?;
    let weights = compute_metric_weights(pattern.steps, group_count)?;
    let strong_steps: Vec<usize> = weights
        .iter()
        .enumerate()
        .filter_map(|(idx, &w)| if w >= 1 { Some(idx) } else { None })
        .collect();

    let step_ticks = (f64::from(config.ticks_per_quarter) / f64::from(config.steps_per_quarter))
        .round()
        .max(1.0) as u64;
    let duration_ticks = ((step_ticks as f64) * config.gate_ratio).round().max(1.0) as u64;
    let cycle_ticks = step_ticks
        .checked_mul(match u64::try_from(pattern.steps) {
            Ok(v) => v,
            Err(_) => 0,
        })
        .ok_or(TimelineRhythmError::TimestampOverflow)?;
    let total_ticks = cycle_ticks
        .checked_mul(u64::from(config.cycles))
        .ok_or(TimelineRhythmError::TimestampOverflow)?;
    let ms_per_tick = 60_000.0 / (config.tempo_bpm * f64::from(config.ticks_per_quarter));
    let total_duration_ms = total_ticks as f64 * ms_per_tick;

    let mut events = Vec::with_capacity(pattern.onsets.len() * config.cycles as usize);
    let mut accented_event_count = 0usize;
    let mut velocity_histogram: BTreeMap<u8, usize> = BTreeMap::new();

    for cycle_index in 0..config.cycles {
        let cycle_offset = cycle_ticks
            .checked_mul(u64::from(cycle_index))
            .ok_or(TimelineRhythmError::TimestampOverflow)?;
        for (onset_order, &step_index) in pattern.onsets.iter().enumerate() {
            let base_tick = cycle_offset
                .checked_add(
                    step_ticks
                        * match u64::try_from(step_index) {
                            Ok(v) => v,
                            Err(_) => 0,
                        },
                )
                .ok_or(TimelineRhythmError::TimestampOverflow)?;
            let swing_ticks = if step_index % 2 == 1 {
                ((step_ticks as f64) * config.swing_offset_ratio).round() as i64
            } else {
                0
            };
            let jitter_ticks = match config.humanize_tick_jitter.get(&step_index).copied() {
                Some(v) => v,
                None => 0,
            };
            let shifted =
                i128::from(base_tick) + i128::from(swing_ticks) + i128::from(jitter_ticks);
            let start_tick = if shifted < 0 {
                0u64
            } else {
                u64::try_from(shifted).map_err(|_| TimelineRhythmError::TimestampOverflow)?
            };
            let end_tick = start_tick
                .checked_add(duration_ticks)
                .ok_or(TimelineRhythmError::TimestampOverflow)?;

            let metric_weight = weights[step_index];
            let distance_to_strong_beat = match strong_steps
                .iter()
                .map(|&anchor| circular_distance(step_index, anchor, pattern.steps))
                .min()
            {
                Some(v) => v,
                None => 0,
            };
            let is_downbeat_anchor = step_index == 0;
            let is_syncopated = metric_weight <= 0;

            let (velocity, note) = if metric_weight >= 2 || is_downbeat_anchor {
                accented_event_count += 1;
                (
                    config.accent_velocity,
                    match config.accent_note {
                        Some(n) => n,
                        None => config.note,
                    },
                )
            } else if metric_weight >= 0 {
                (config.base_velocity, config.note)
            } else {
                (config.ghost_velocity, config.note)
            };

            *velocity_histogram.entry(velocity).or_insert(0) += 1;

            events.push(MidiPulseEvent {
                cycle_index,
                step_index,
                onset_order,
                channel: config.channel,
                note,
                velocity,
                start_tick,
                duration_ticks,
                end_tick,
                start_ms: start_tick as f64 * ms_per_tick,
                duration_ms: duration_ticks as f64 * ms_per_tick,
                is_downbeat_anchor,
                is_syncopated,
                distance_to_strong_beat,
            });
        }
    }

    Ok(MidiPulseReport {
        events,
        total_ticks,
        total_duration_ms,
        events_per_cycle: pattern.onsets.len(),
        accented_event_count,
        velocity_histogram,
    })
}

pub fn timeline_summary_map(
    pattern: &TimelinePattern,
    group_count: usize,
) -> Result<BTreeMap<String, String>, TimelineRhythmError> {
    let metrics = analyze_syncopation(pattern, group_count)?;
    let (canonical, shift) = pattern.necklace_canonical();
    let mut map = BTreeMap::new();
    map.insert("name".to_string(), pattern.name.clone());
    map.insert(
        "family".to_string(),
        pattern.family.display_name().to_string(),
    );
    map.insert("steps".to_string(), pattern.steps.to_string());
    map.insert("onsets".to_string(), metrics.onset_count.to_string());
    map.insert("binary".to_string(), pattern.to_binary_string());
    map.insert(
        "ioi".to_string(),
        metrics
            .inter_onset_intervals
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("-"),
    );
    map.insert("canonical_binary".to_string(), canonical.to_binary_string());
    map.insert("canonical_shift".to_string(), shift.to_string());
    map.insert(
        "lhl_syncopation_score".to_string(),
        metrics.lhl_syncopation_score.to_string(),
    );
    map.insert(
        "is_maximally_even".to_string(),
        metrics.is_maximally_even.to_string(),
    );
    Ok(map)
}
