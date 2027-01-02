use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const SEMITONES_PER_OCTAVE: u8 = 12;
const MIN_GATE_RATIO_BPS: u32 = 100;
const MAX_GATE_RATIO_BPS: u32 = 40_000;
const FULL_GATE_RATIO_BPS: u32 = 10_000;
const STACCATO_UPPER_BPS: u32 = 4_999;
const STANDARD_UPPER_BPS: u32 = 9_500;
const LEGATO_UPPER_BPS: u32 = 10_500;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MIN_REPEATS_PER_NOTE: u8 = 1;
const MAX_REPEATS_PER_NOTE: u8 = 8;
const MAX_HELD_NOTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpError {
    EmptyHeldNotes,
    TooManyHeldNotes { count: usize, max: usize },
    InvalidNotePitch { pitch: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidOctaveSpan { octaves: u8 },
    InvalidGateRatio { ratio_bps: u32 },
    InvalidStepDuration { ticks: u64 },
    InvalidStepCount { steps: usize },
    InvalidRepeatCount { repeats: u8 },
    ZeroRandomSeed,
    PitchOverflowAfterOctave { base_pitch: u8, octave_offset: u8 },
    AllNotesSkippedByOverflow,
}

impl fmt::Display for ArpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHeldNotes => write!(f, "保持音符列表为空，无法构建琶音序列"),
            Self::TooManyHeldNotes { count, max } => {
                write!(f, "保持音符数量 {count} 超过上限 {max}")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "MIDI 音高 {pitch} 超出有效范围 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {velocity} 超出有效范围 1..=127")
            }
            Self::InvalidOctaveSpan { octaves } => {
                write!(f, "八度跨度 {octaves} 超出有效范围 1..=4")
            }
            Self::InvalidGateRatio { ratio_bps } => {
                write!(
                    f,
                    "门长比率 {ratio_bps} bps 超出有效范围 {MIN_GATE_RATIO_BPS}..={MAX_GATE_RATIO_BPS}"
                )
            }
            Self::InvalidStepDuration { ticks } => {
                write!(f, "步进时长 {ticks} ticks 无效，必须大于 0")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "目标步数 {steps} 无效，必须大于 0")
            }
            Self::InvalidRepeatCount { repeats } => {
                write!(f, "单音重复次数 {repeats} 超出有效范围 1..=8")
            }
            Self::ZeroRandomSeed => write!(f, "随机模式种子不能为 0"),
            Self::PitchOverflowAfterOctave {
                base_pitch,
                octave_offset,
            } => {
                write!(
                    f,
                    "基础音高 {base_pitch} 叠加 {octave_offset} 个八度后超出 MIDI 上限 127"
                )
            }
            Self::AllNotesSkippedByOverflow => {
                write!(f, "所有音符在八度扩展后均因越界被跳过，无法构建琶音序列")
            }
        }
    }
}

impl std::error::Error for ArpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArpDirection {
    Up,
    Down,
    UpDownExclusive,
    UpDownInclusive,
    DownUpExclusive,
    DownUpInclusive,
    PlayedOrder,
    Random,
    Converge,
    Diverge,
}

impl ArpDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDownExclusive => "上下折返（不含重复端点）",
            Self::UpDownInclusive => "上下折返（含重复端点）",
            Self::DownUpExclusive => "下上折返（不含重复端点）",
            Self::DownUpInclusive => "下上折返（含重复端点）",
            Self::PlayedOrder => "演奏先后序",
            Self::Random => "随机",
            Self::Converge => "两端向中心收敛",
            Self::Diverge => "中心向两端发散",
        }
    }

    pub fn is_bidirectional(self) -> bool {
        matches!(
            self,
            Self::UpDownExclusive
                | Self::UpDownInclusive
                | Self::DownUpExclusive
                | Self::DownUpInclusive
        )
    }

    pub fn uses_rng(self) -> bool {
        matches!(self, Self::Random)
    }

    pub fn preserves_input_order(self) -> bool {
        matches!(self, Self::PlayedOrder)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveOverflowPolicy {
    Error,
    FoldDown,
    Clamp,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OctaveSpan {
    pub octaves: u8,
    pub alternate_octave_order: bool,
    pub overflow_policy: OctaveOverflowPolicy,
}

impl OctaveSpan {
    pub fn new(
        octaves: u8,
        alternate_octave_order: bool,
        overflow_policy: OctaveOverflowPolicy,
    ) -> Result<Self, ArpError> {
        if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&octaves) {
            return Err(ArpError::InvalidOctaveSpan { octaves });
        }
        Ok(Self {
            octaves,
            alternate_octave_order,
            overflow_policy,
        })
    }

    pub fn validate(&self) -> Result<(), ArpError> {
        if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&self.octaves) {
            return Err(ArpError::InvalidOctaveSpan {
                octaves: self.octaves,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateClass {
    Staccato,
    Standard,
    Legato,
    Overlap,
}

impl GateClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Staccato => "断奏",
            Self::Standard => "标准",
            Self::Legato => "连奏",
            Self::Overlap => "重叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSpec {
    pub ratio_bps: u32,
    pub min_gate_ticks: u64,
    pub retrigger_gap_ticks: u64,
}

impl GateSpec {
    pub fn new(
        ratio_bps: u32,
        min_gate_ticks: u64,
        retrigger_gap_ticks: u64,
    ) -> Result<Self, ArpError> {
        let spec = Self {
            ratio_bps,
            min_gate_ticks,
            retrigger_gap_ticks,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ArpError> {
        if !(MIN_GATE_RATIO_BPS..=MAX_GATE_RATIO_BPS).contains(&self.ratio_bps) {
            return Err(ArpError::InvalidGateRatio {
                ratio_bps: self.ratio_bps,
            });
        }
        Ok(())
    }

    pub fn classify(self) -> GateClass {
        if self.ratio_bps <= STACCATO_UPPER_BPS {
            GateClass::Staccato
        } else if self.ratio_bps <= STANDARD_UPPER_BPS {
            GateClass::Standard
        } else if self.ratio_bps <= LEGATO_UPPER_BPS {
            GateClass::Legato
        } else {
            GateClass::Overlap
        }
    }

    pub fn compute_gate_ratio_f64(self) -> f64 {
        f64::from(self.ratio_bps) / f64::from(FULL_GATE_RATIO_BPS)
    }

    pub fn compute_gate_ticks(self, step_duration_ticks: u64) -> Result<u64, ArpError> {
        self.validate()?;
        if step_duration_ticks == 0 {
            return Err(ArpError::InvalidStepDuration {
                ticks: step_duration_ticks,
            });
        }
        let numerator = u128::from(step_duration_ticks) * u128::from(self.ratio_bps);
        let scaled =
            (numerator + u128::from(FULL_GATE_RATIO_BPS / 2)) / u128::from(FULL_GATE_RATIO_BPS);
        let mut ticks = if scaled > u128::from(u64::MAX) {
            u64::MAX
        } else {
            scaled as u64
        };
        if self.ratio_bps <= FULL_GATE_RATIO_BPS && self.retrigger_gap_ticks > 0 {
            let max_without_overlap = step_duration_ticks.saturating_sub(self.retrigger_gap_ticks);
            if max_without_overlap > 0 && ticks > max_without_overlap {
                ticks = max_without_overlap;
            }
        }
        let floor = if self.min_gate_ticks == 0 {
            1
        } else {
            self.min_gate_ticks
        };
        if ticks < floor {
            ticks = floor;
        }
        Ok(ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNote {
    pub pitch: u8,
    pub velocity: u8,
    pub press_seq: u64,
}

impl HeldNote {
    pub fn new(pitch: u8, velocity: u8, press_seq: u64) -> Result<Self, ArpError> {
        if pitch > MAX_MIDI_PITCH {
            return Err(ArpError::InvalidNotePitch { pitch });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&velocity) {
            return Err(ArpError::InvalidVelocity { velocity });
        }
        Ok(Self {
            pitch,
            velocity,
            press_seq,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpConfig {
    pub direction: ArpDirection,
    pub octave_span: OctaveSpan,
    pub gate: GateSpec,
    pub step_duration_ticks: u64,
    pub repeats_per_note: u8,
    pub random_seed: u64,
    pub avoid_immediate_repeat_in_random: bool,
    pub deduplicate_pitches: bool,
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpError> {
        self.octave_span.validate()?;
        self.gate.validate()?;
        if self.step_duration_ticks == 0 {
            return Err(ArpError::InvalidStepDuration {
                ticks: self.step_duration_ticks,
            });
        }
        if !(MIN_REPEATS_PER_NOTE..=MAX_REPEATS_PER_NOTE).contains(&self.repeats_per_note) {
            return Err(ArpError::InvalidRepeatCount {
                repeats: self.repeats_per_note,
            });
        }
        if self.direction.uses_rng() && self.random_seed == 0 {
            return Err(ArpError::ZeroRandomSeed);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolEntry {
    pub source_note: HeldNote,
    pub pitch: u8,
    pub octave_offset: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStepEvent {
    pub step_index: usize,
    pub note_pitch: u8,
    pub source_pitch: u8,
    pub octave_offset: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub gate_ticks: u64,
    pub end_tick: u64,
    pub gate_class: GateClass,
    pub cycle_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpCycleSummary {
    pub cycle_length: usize,
    pub total_steps: usize,
    pub unique_pitches: BTreeSet<u8>,
    pub pitch_histogram: BTreeMap<u8, usize>,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub total_duration_ticks: u64,
    pub total_gate_ticks: u64,
    pub skipped_overflow_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    fn new(seed: u64) -> Result<Self, ArpError> {
        if seed == 0 {
            return Err(ArpError::ZeroRandomSeed);
        }
        Ok(Self { state: seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_index(&mut self, len: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        (self.next_u64() as usize) % len
    }
}

pub fn normalize_held_notes(
    notes: &[HeldNote],
    deduplicate_pitches: bool,
) -> Result<Vec<HeldNote>, ArpError> {
    if notes.is_empty() {
        return Err(ArpError::EmptyHeldNotes);
    }
    if notes.len() > MAX_HELD_NOTES {
        return Err(ArpError::TooManyHeldNotes {
            count: notes.len(),
            max: MAX_HELD_NOTES,
        });
    }
    for note in notes {
        if note.pitch > MAX_MIDI_PITCH {
            return Err(ArpError::InvalidNotePitch { pitch: note.pitch });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.velocity) {
            return Err(ArpError::InvalidVelocity {
                velocity: note.velocity,
            });
        }
    }
    if !deduplicate_pitches {
        return Ok(notes.to_vec());
    }
    let mut by_pitch: BTreeMap<u8, HeldNote> = BTreeMap::new();
    for note in notes {
        match by_pitch.get(&note.pitch).copied() {
            Some(existing) => {
                if note.press_seq > existing.press_seq
                    || (note.press_seq == existing.press_seq && note.velocity > existing.velocity)
                {
                    by_pitch.insert(note.pitch, *note);
                }
            }
            None => {
                by_pitch.insert(note.pitch, *note);
            }
        }
    }
    Ok(by_pitch.into_values().collect())
}

fn resolve_octave_pitch(
    base_pitch: u8,
    octave_offset: u8,
    policy: OctaveOverflowPolicy,
) -> Result<Option<u8>, ArpError> {
    let shift = u16::from(octave_offset) * u16::from(SEMITONES_PER_OCTAVE);
    let raw = u16::from(base_pitch) + shift;
    if raw <= u16::from(MAX_MIDI_PITCH) {
        return Ok(Some(raw as u8));
    }
    match policy {
        OctaveOverflowPolicy::Error => Err(ArpError::PitchOverflowAfterOctave {
            base_pitch,
            octave_offset,
        }),
        OctaveOverflowPolicy::Clamp => Ok(Some(MAX_MIDI_PITCH)),
        OctaveOverflowPolicy::Skip => Ok(None),
        OctaveOverflowPolicy::FoldDown => {
            let mut folded = raw;
            while folded > u16::from(MAX_MIDI_PITCH) {
                folded = folded.saturating_sub(u16::from(SEMITONES_PER_OCTAVE));
            }
            Ok(Some(folded as u8))
        }
    }
}

pub fn expand_octave_pool(
    notes: &[HeldNote],
    span: OctaveSpan,
) -> Result<(Vec<PoolEntry>, usize), ArpError> {
    span.validate()?;
    if notes.is_empty() {
        return Err(ArpError::EmptyHeldNotes);
    }
    let mut entries = Vec::with_capacity(notes.len() * usize::from(span.octaves));
    let mut skipped_count: usize = 0;
    if span.alternate_octave_order {
        for note in notes {
            for octave_offset in 0..span.octaves {
                match resolve_octave_pitch(note.pitch, octave_offset, span.overflow_policy)? {
                    Some(pitch) => entries.push(PoolEntry {
                        source_note: *note,
                        pitch,
                        octave_offset,
                    }),
                    None => {
                        skipped_count = skipped_count.saturating_add(1);
                    }
                }
            }
        }
    } else {
        for octave_offset in 0..span.octaves {
            for note in notes {
                match resolve_octave_pitch(note.pitch, octave_offset, span.overflow_policy)? {
                    Some(pitch) => entries.push(PoolEntry {
                        source_note: *note,
                        pitch,
                        octave_offset,
                    }),
                    None => {
                        skipped_count = skipped_count.saturating_add(1);
                    }
                }
            }
        }
    }
    if entries.is_empty() {
        return Err(ArpError::AllNotesSkippedByOverflow);
    }
    Ok((entries, skipped_count))
}

fn sort_entries_ascending(entries: &mut [PoolEntry]) {
    entries.sort_by(|a, b| {
        a.pitch
            .cmp(&b.pitch)
            .then_with(|| a.octave_offset.cmp(&b.octave_offset))
            .then_with(|| a.source_note.press_seq.cmp(&b.source_note.press_seq))
    });
}

fn build_converge_order(sorted: &[PoolEntry]) -> Vec<PoolEntry> {
    let mut out = Vec::with_capacity(sorted.len());
    if sorted.is_empty() {
        return out;
    }
    let mut left = 0usize;
    let mut right = sorted.len() - 1;
    while left <= right {
        out.push(sorted[left]);
        if left != right {
            out.push(sorted[right]);
        }
        if right == 0 {
            break;
        }
        left += 1;
        right -= 1;
    }
    out
}

fn build_diverge_order(sorted: &[PoolEntry]) -> Vec<PoolEntry> {
    let mut out = build_converge_order(sorted);
    out.reverse();
    out
}

fn build_bounce_order(primary: &[PoolEntry], inclusive: bool) -> Vec<PoolEntry> {
    if primary.len() <= 1 {
        return primary.to_vec();
    }
    let mut out = Vec::with_capacity(primary.len() * 2);
    out.extend_from_slice(primary);
    if inclusive {
        for item in primary.iter().rev() {
            out.push(*item);
        }
    } else if primary.len() >= 3 {
        for item in primary[1..primary.len() - 1].iter().rev() {
            out.push(*item);
        }
    }
    out
}

pub fn build_base_cycle(
    notes: &[HeldNote],
    direction: ArpDirection,
    span: OctaveSpan,
    deduplicate_pitches: bool,
) -> Result<(Vec<PoolEntry>, usize), ArpError> {
    let normalized = normalize_held_notes(notes, deduplicate_pitches)?;
    let ordered_input = if direction.preserves_input_order() {
        let mut by_press = normalized;
        by_press.sort_by(|a, b| {
            a.press_seq
                .cmp(&b.press_seq)
                .then_with(|| a.pitch.cmp(&b.pitch))
        });
        by_press
    } else {
        normalized
    };
    let (mut pool, skipped) = expand_octave_pool(&ordered_input, span)?;
    if direction == ArpDirection::PlayedOrder {
        return Ok((pool, skipped));
    }
    sort_entries_ascending(&mut pool);
    let cycle = match direction {
        ArpDirection::Up | ArpDirection::Random => pool,
        ArpDirection::Down => {
            pool.reverse();
            pool
        }
        ArpDirection::UpDownExclusive => build_bounce_order(&pool, false),
        ArpDirection::UpDownInclusive => build_bounce_order(&pool, true),
        ArpDirection::DownUpExclusive => {
            pool.reverse();
            build_bounce_order(&pool, false)
        }
        ArpDirection::DownUpInclusive => {
            pool.reverse();
            build_bounce_order(&pool, true)
        }
        ArpDirection::Converge => build_converge_order(&pool),
        ArpDirection::Diverge => build_diverge_order(&pool),
        ArpDirection::PlayedOrder => pool,
    };
    Ok((cycle, skipped))
}

pub fn compute_gate_ticks_for_ratio(
    step_duration_ticks: u64,
    ratio_bps: u32,
) -> Result<u64, ArpError> {
    let spec = GateSpec::new(ratio_bps, 1, 0)?;
    spec.compute_gate_ticks(step_duration_ticks)
}

pub fn emit_arp_sequence(
    notes: &[HeldNote],
    config: &ArpConfig,
    total_steps: usize,
) -> Result<(Vec<ArpStepEvent>, ArpCycleSummary), ArpError> {
    config.validate()?;
    if total_steps == 0 {
        return Err(ArpError::InvalidStepCount { steps: total_steps });
    }
    let (cycle, skipped_overflow_count) = build_base_cycle(
        notes,
        config.direction,
        config.octave_span,
        config.deduplicate_pitches,
    )?;
    let cycle_length = cycle.len();
    let gate_ticks = config.gate.compute_gate_ticks(config.step_duration_ticks)?;
    let gate_class = config.gate.classify();
    let repeats = usize::from(config.repeats_per_note);
    let effective_cycle_steps = cycle_length.saturating_mul(repeats);

    let mut rng = if config.direction.uses_rng() {
        Some(Xorshift64::new(config.random_seed)?)
    } else {
        None
    };

    let mut events = Vec::with_capacity(total_steps);
    let mut unique_pitches: BTreeSet<u8> = BTreeSet::new();
    let mut pitch_histogram: BTreeMap<u8, usize> = BTreeMap::new();
    let mut min_pitch: u8 = MAX_MIDI_PITCH;
    let mut max_pitch: u8 = 0;
    let mut total_gate_ticks: u64 = 0;
    let mut last_random_index: Option<usize> = None;

    let mut step_index = 0usize;
    while step_index < total_steps {
        let base_slot = step_index / repeats;
        let selected_index = match rng.as_mut() {
            Some(generator) => {
                if step_index % repeats == 0 {
                    let mut candidate = generator.next_index(cycle_length);
                    if config.avoid_immediate_repeat_in_random && cycle_length > 1 {
                        if let Some(prev) = last_random_index {
                            if candidate == prev {
                                candidate = (candidate + 1) % cycle_length;
                            }
                        }
                    }
                    last_random_index = Some(candidate);
                    candidate
                } else {
                    match last_random_index {
                        Some(prev) => prev,
                        None => 0,
                    }
                }
            }
            None => base_slot % cycle_length,
        };
        let entry = cycle[selected_index];
        let start_tick = (step_index as u64).saturating_mul(config.step_duration_ticks);
        let end_tick = start_tick.saturating_add(gate_ticks);
        let cycle_index = if effective_cycle_steps > 0 {
            step_index / effective_cycle_steps
        } else {
            0
        };
        events.push(ArpStepEvent {
            step_index,
            note_pitch: entry.pitch,
            source_pitch: entry.source_note.pitch,
            octave_offset: entry.octave_offset,
            velocity: entry.source_note.velocity,
            start_tick,
            gate_ticks,
            end_tick,
            gate_class,
            cycle_index,
        });
        unique_pitches.insert(entry.pitch);
        match pitch_histogram.get_mut(&entry.pitch) {
            Some(count) => *count += 1,
            None => {
                pitch_histogram.insert(entry.pitch, 1);
            }
        }
        if entry.pitch < min_pitch {
            min_pitch = entry.pitch;
        }
        if entry.pitch > max_pitch {
            max_pitch = entry.pitch;
        }
        total_gate_ticks = total_gate_ticks.saturating_add(gate_ticks);
        step_index += 1;
    }

    let summary = ArpCycleSummary {
        cycle_length,
        total_steps,
        unique_pitches,
        pitch_histogram,
        min_pitch,
        max_pitch,
        total_duration_ticks: (total_steps as u64).saturating_mul(config.step_duration_ticks),
        total_gate_ticks,
        skipped_overflow_count,
    };
    Ok((events, summary))
}

pub fn audit_overlap_pairs(events: &[ArpStepEvent]) -> Vec<(usize, usize)> {
    let mut overlaps = Vec::new();
    for i in 0..events.len() {
        for j in (i + 1)..events.len() {
            if events[i].end_tick > events[j].start_tick {
                overlaps.push((events[i].step_index, events[j].step_index));
            } else {
                break;
            }
        }
    }
    overlaps
}

pub fn summarize_direction_cycle_lengths(
    notes: &[HeldNote],
    span: OctaveSpan,
) -> Result<BTreeMap<ArpDirection, usize>, ArpError> {
    let directions = [
        ArpDirection::Up,
        ArpDirection::Down,
        ArpDirection::UpDownExclusive,
        ArpDirection::UpDownInclusive,
        ArpDirection::DownUpExclusive,
        ArpDirection::DownUpInclusive,
        ArpDirection::PlayedOrder,
        ArpDirection::Random,
        ArpDirection::Converge,
        ArpDirection::Diverge,
    ];
    let mut result = BTreeMap::new();
    for dir in directions {
        let (cycle, _) = build_base_cycle(notes, dir, span, true)?;
        result.insert(dir, cycle.len());
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
