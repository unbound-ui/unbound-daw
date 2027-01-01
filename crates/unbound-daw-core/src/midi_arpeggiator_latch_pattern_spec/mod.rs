use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIDI_PITCH_MIN: u8 = 0;
const MIDI_PITCH_MAX: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const MIN_GATE_RATIO: f64 = 0.05;
const MAX_GATE_RATIO: f64 = 2.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum ArpSpecError {
    InvalidPitch { pitch: u8 },
    InvalidOctaveSpan { octaves: u8 },
    InvalidGateRatio { ratio: f64 },
    InvalidStepDuration { duration_ms: f64 },
    InvalidTicksPerStep { ticks: u32 },
    EmptyInputNotes,
    InvalidStepIndex { index: usize, len: usize },
}

impl ArpSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPitch { pitch } => {
                format!("MIDI 音高超出合法范围 0..=127：{pitch}")
            }
            Self::InvalidOctaveSpan { octaves } => {
                format!("跨八度数量必须位于 1..=4：{octaves}")
            }
            Self::InvalidGateRatio { ratio } => {
                format!("门控时长比例必须为有限数值且位于 0.05..=2.0：{ratio}")
            }
            Self::InvalidStepDuration { duration_ms } => {
                format!("单步时长必须为有限正数（毫秒）：{duration_ms}")
            }
            Self::InvalidTicksPerStep { ticks } => {
                format!("单步 tick 数必须大于 0：{ticks}")
            }
            Self::EmptyInputNotes => "输入音符集合为空，无法构建琶音步进序列".to_string(),
            Self::InvalidStepIndex { index, len } => {
                format!("步进索引越界：index={index}，len={len}")
            }
        }
    }
}

impl fmt::Display for ArpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for ArpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpDirection {
    Up,
    Down,
    UpDown,
    AsPlayed,
    Random,
}

impl ArpDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDown => "往返",
            Self::AsPlayed => "按序",
            Self::Random => "随机",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Up => 1,
            Self::Down => 2,
            Self::UpDown => 3,
            Self::AsPlayed => 4,
            Self::Random => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchMode {
    Off,
    On,
}

impl LatchMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }

    pub fn is_enabled(self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OctaveSpan {
    span: u8,
}

impl OctaveSpan {
    pub fn new(span: u8) -> Result<Self, ArpSpecError> {
        if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&span) {
            return Err(ArpSpecError::InvalidOctaveSpan { octaves: span });
        }
        Ok(Self { span })
    }

    pub fn value(self) -> u8 {
        self.span
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateSpec {
    ratio: f64,
}

impl GateSpec {
    pub fn new(ratio: f64) -> Result<Self, ArpSpecError> {
        if !ratio.is_finite() || !(MIN_GATE_RATIO..=MAX_GATE_RATIO).contains(&ratio) {
            return Err(ArpSpecError::InvalidGateRatio { ratio });
        }
        Ok(Self { ratio })
    }

    pub fn ratio(self) -> f64 {
        self.ratio
    }

    pub fn is_legato(self) -> bool {
        self.ratio > 1.0
    }

    pub fn compute_duration_ms(self, step_duration_ms: f64) -> Result<f64, ArpSpecError> {
        if !step_duration_ms.is_finite() || step_duration_ms <= 0.0 {
            return Err(ArpSpecError::InvalidStepDuration {
                duration_ms: step_duration_ms,
            });
        }
        Ok(step_duration_ms * self.ratio)
    }

    pub fn compute_duration_ticks(self, ticks_per_step: u32) -> Result<u32, ArpSpecError> {
        if ticks_per_step == 0 {
            return Err(ArpSpecError::InvalidTicksPerStep {
                ticks: ticks_per_step,
            });
        }
        let raw = (f64::from(ticks_per_step) * self.ratio).round();
        let clamped = raw.max(1.0).min(f64::from(u32::MAX));
        Ok(clamped as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStep {
    pub step_index: usize,
    pub base_pitch: u8,
    pub octave_offset: u8,
    pub pitch: u8,
    pub clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpPatternConfig {
    pub direction: ArpDirection,
    pub octave_span: u8,
    pub gate_ratio: f64,
    pub seed: u64,
    pub include_turnaround_endpoints: bool,
}

impl ArpPatternConfig {
    pub fn validate(&self) -> Result<(OctaveSpan, GateSpec), ArpSpecError> {
        let span = OctaveSpan::new(self.octave_span)?;
        let gate = GateSpec::new(self.gate_ratio)?;
        Ok((span, gate))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpPatternReport {
    pub direction: ArpDirection,
    pub octave_span: u8,
    pub gate_ratio: f64,
    pub steps: Vec<ArpStep>,
    pub clamped_count: usize,
    pub digest: u64,
}

impl ArpPatternReport {
    pub fn step_at(&self, index: usize) -> Result<ArpStep, ArpSpecError> {
        self.steps
            .get(index)
            .copied()
            .ok_or(ArpSpecError::InvalidStepIndex {
                index,
                len: self.steps.len(),
            })
    }

    pub fn pitches(&self) -> Vec<u8> {
        self.steps.iter().map(|s| s.pitch).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchTransition {
    pub active_notes: Vec<u8>,
    pub held_notes: Vec<u8>,
    pub replaced_previous_latch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatchState {
    mode: LatchMode,
    physical_notes: BTreeSet<u8>,
    ordered_notes: Vec<u8>,
    awaiting_fresh_chord: bool,
}

impl LatchState {
    pub fn new(mode: LatchMode) -> Self {
        Self {
            mode,
            physical_notes: BTreeSet::new(),
            ordered_notes: Vec::new(),
            awaiting_fresh_chord: false,
        }
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn is_holding(&self) -> bool {
        !self.ordered_notes.is_empty() && self.physical_notes.is_empty() && self.mode.is_enabled()
    }

    pub fn physical_count(&self) -> usize {
        self.physical_notes.len()
    }

    pub fn current_notes(&self) -> &[u8] {
        &self.ordered_notes
    }

    pub fn set_mode(&mut self, mode: LatchMode) -> Vec<u8> {
        self.mode = mode;
        if !self.mode.is_enabled() {
            self.ordered_notes
                .retain(|pitch| self.physical_notes.contains(pitch));
            self.awaiting_fresh_chord = false;
        } else if self.physical_notes.is_empty() && !self.ordered_notes.is_empty() {
            self.awaiting_fresh_chord = true;
        }
        self.ordered_notes.clone()
    }

    pub fn toggle_mode(&mut self) -> (LatchMode, Vec<u8>) {
        let next = self.mode.toggle();
        let notes = self.set_mode(next);
        (next, notes)
    }

    pub fn note_on(&mut self, pitch: u8) -> Result<LatchTransition, ArpSpecError> {
        validate_pitch(pitch)?;
        let mut replaced_previous_latch = false;
        if self.mode.is_enabled() && self.awaiting_fresh_chord && self.physical_notes.is_empty() {
            self.ordered_notes.clear();
            self.awaiting_fresh_chord = false;
            replaced_previous_latch = true;
        }
        self.physical_notes.insert(pitch);
        if !self.ordered_notes.contains(&pitch) {
            self.ordered_notes.push(pitch);
        }
        Ok(self.snapshot(replaced_previous_latch))
    }

    pub fn note_off(&mut self, pitch: u8) -> Result<LatchTransition, ArpSpecError> {
        validate_pitch(pitch)?;
        self.physical_notes.remove(&pitch);
        if self.mode.is_enabled() {
            if self.physical_notes.is_empty() && !self.ordered_notes.is_empty() {
                self.awaiting_fresh_chord = true;
            }
        } else {
            self.ordered_notes.retain(|n| *n != pitch);
        }
        Ok(self.snapshot(false))
    }

    pub fn clear_latched(&mut self) -> Vec<u8> {
        if self.physical_notes.is_empty() {
            self.ordered_notes.clear();
        } else {
            self.ordered_notes
                .retain(|pitch| self.physical_notes.contains(pitch));
        }
        self.awaiting_fresh_chord = false;
        self.ordered_notes.clone()
    }

    fn snapshot(&self, replaced_previous_latch: bool) -> LatchTransition {
        LatchTransition {
            active_notes: self.physical_notes.iter().copied().collect(),
            held_notes: self.ordered_notes.clone(),
            replaced_previous_latch,
        }
    }
}

pub fn validate_pitch(pitch: u8) -> Result<u8, ArpSpecError> {
    if pitch > MIDI_PITCH_MAX {
        return Err(ArpSpecError::InvalidPitch { pitch });
    }
    Ok(pitch)
}

pub fn expand_pitch_with_clamp(base_pitch: u8, octave_offset: u8) -> (u8, bool) {
    let raw = u16::from(base_pitch) + u16::from(octave_offset) * 12;
    if raw > u16::from(MIDI_PITCH_MAX) {
        (MIDI_PITCH_MAX, true)
    } else if raw < u16::from(MIDI_PITCH_MIN) {
        (MIDI_PITCH_MIN, true)
    } else {
        (raw as u8, false)
    }
}

fn dedup_preserve_order(notes: &[u8]) -> Result<Vec<u8>, ArpSpecError> {
    if notes.is_empty() {
        return Err(ArpSpecError::EmptyInputNotes);
    }
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::with_capacity(notes.len());
    for &pitch in notes {
        validate_pitch(pitch)?;
        if seen.insert(pitch) {
            ordered.push(pitch);
        }
    }
    Ok(ordered)
}

fn dedup_sorted(notes: &[u8]) -> Result<Vec<u8>, ArpSpecError> {
    if notes.is_empty() {
        return Err(ArpSpecError::EmptyInputNotes);
    }
    let mut seen = BTreeSet::new();
    for &pitch in notes {
        validate_pitch(pitch)?;
        seen.insert(pitch);
    }
    Ok(seen.into_iter().collect())
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn shuffle_deterministic<T>(items: &mut [T], seed: u64) {
    if items.len() <= 1 {
        return;
    }
    let mut state = seed;
    for i in (1..items.len()).rev() {
        let pick = (splitmix64_next(&mut state) as usize) % (i + 1);
        items.swap(i, pick);
    }
}

pub fn build_base_order(
    notes: &[u8],
    direction: ArpDirection,
    seed: u64,
) -> Result<Vec<u8>, ArpSpecError> {
    match direction {
        ArpDirection::Up | ArpDirection::UpDown => dedup_sorted(notes),
        ArpDirection::Down => {
            let mut sorted = dedup_sorted(notes)?;
            sorted.reverse();
            Ok(sorted)
        }
        ArpDirection::AsPlayed => dedup_preserve_order(notes),
        ArpDirection::Random => {
            let mut items = dedup_sorted(notes)?;
            shuffle_deterministic(&mut items, seed);
            Ok(items)
        }
    }
}

fn expand_octaves_linear(base_order: &[u8], octave_span: u8) -> Vec<(u8, u8, u8, bool)> {
    let mut expanded = Vec::with_capacity(base_order.len() * usize::from(octave_span));
    for oct in 0..octave_span {
        for &base_pitch in base_order {
            let (pitch, clamped) = expand_pitch_with_clamp(base_pitch, oct);
            expanded.push((base_pitch, oct, pitch, clamped));
        }
    }
    expanded
}

fn expand_octaves_down(base_order: &[u8], octave_span: u8) -> Vec<(u8, u8, u8, bool)> {
    let mut expanded = Vec::with_capacity(base_order.len() * usize::from(octave_span));
    for oct in (0..octave_span).rev() {
        for &base_pitch in base_order {
            let (pitch, clamped) = expand_pitch_with_clamp(base_pitch, oct);
            expanded.push((base_pitch, oct, pitch, clamped));
        }
    }
    expanded
}

fn build_ping_pong(
    ascending: &[(u8, u8, u8, bool)],
    include_turnaround_endpoints: bool,
) -> Vec<(u8, u8, u8, bool)> {
    if ascending.len() <= 1 {
        return ascending.to_vec();
    }
    let mut seq = Vec::with_capacity(ascending.len() * 2);
    seq.extend_from_slice(ascending);
    if include_turnaround_endpoints {
        for &entry in ascending.iter().rev() {
            seq.push(entry);
        }
    } else {
        for &entry in ascending[1..ascending.len() - 1].iter().rev() {
            seq.push(entry);
        }
    }
    seq
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_pattern_digest(
    steps: &[ArpStep],
    direction: ArpDirection,
    octave_span: u8,
    gate_ratio: f64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &[direction.code(), octave_span]);
    fnv1a_update(&mut hash, &gate_ratio.to_bits().to_le_bytes());
    for step in steps {
        fnv1a_update(
            &mut hash,
            &[
                step.base_pitch,
                step.octave_offset,
                step.pitch,
                u8::from(step.clamped),
            ],
        );
    }
    hash
}

pub fn build_arp_sequence(
    notes: &[u8],
    config: &ArpPatternConfig,
) -> Result<ArpPatternReport, ArpSpecError> {
    let (span, gate) = config.validate()?;
    let base_order = build_base_order(notes, config.direction, config.seed)?;
    let raw_steps = match config.direction {
        ArpDirection::Up | ArpDirection::AsPlayed => {
            expand_octaves_linear(&base_order, span.value())
        }
        ArpDirection::Down => expand_octaves_down(&base_order, span.value()),
        ArpDirection::UpDown => {
            let ascending = expand_octaves_linear(&base_order, span.value());
            build_ping_pong(&ascending, config.include_turnaround_endpoints)
        }
        ArpDirection::Random => {
            let mut expanded = expand_octaves_linear(&base_order, span.value());
            shuffle_deterministic(&mut expanded, config.seed ^ 0x517c_c1b7_2722_0a95);
            expanded
        }
    };

    let mut clamped_count = 0usize;
    let steps: Vec<ArpStep> = raw_steps
        .into_iter()
        .enumerate()
        .map(
            |(step_index, (base_pitch, octave_offset, pitch, clamped))| {
                if clamped {
                    clamped_count += 1;
                }
                ArpStep {
                    step_index,
                    base_pitch,
                    octave_offset,
                    pitch,
                    clamped,
                }
            },
        )
        .collect();

    let digest = compute_pattern_digest(&steps, config.direction, span.value(), gate.ratio());
    Ok(ArpPatternReport {
        direction: config.direction,
        octave_span: span.value(),
        gate_ratio: gate.ratio(),
        steps,
        clamped_count,
        digest,
    })
}
