use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const PPQ_BASE: u64 = 960;
const MIN_MIDI_NOTE: u8 = 0;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_CHORD_NOTES: usize = 2;
const MAX_CHORD_NOTES: usize = 12;
const SEMITONES_PER_OCTAVE: u8 = 12;
const SEMITONES_PER_OCTAVE_I16: i16 = 12;
const PERFECT_FIFTH_SEMITONES: i16 = 7;
const MAX_VELOCITY: u8 = 127;
const MAX_CHANNEL: u8 = 15;
const MAX_VELOCITY_SCALE_PERCENT: u16 = 150;
const DEFAULT_BASS_VELOCITY_RATIO: u16 = 90;
const DEFAULT_MIN_BASS_NOTE: u8 = 24;
const DEFAULT_LOW_NOTE_LIMIT: u8 = 24;
const DEFAULT_HIGH_NOTE_LIMIT: u8 = 108;

pub fn ppq_base() -> u64 {
    PPQ_BASE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordTriggerSpecError {
    EmptyInputChord,
    TooFewNotesForOperation {
        operation: &'static str,
        required: usize,
        actual: usize,
    },
    TooManyNotes {
        max: usize,
        actual: usize,
    },
    MidiNoteOutOfRange {
        note: u8,
    },
    DuplicateTriggerKey {
        trigger_note: u8,
    },
    MissingTriggerMapping {
        trigger_note: u8,
    },
    InvalidInversionRange {
        min_note: u8,
        max_note: u8,
    },
    NoteOverflowAfterVoicing {
        note: i16,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidDurationTicks {
        duration_ticks: u64,
    },
    InvalidVelocityScale {
        scale_percent: u16,
    },
    RegisterTooNarrow {
        min_note: u8,
        max_note: u8,
    },
    TriggerIdEmpty,
}

impl fmt::Display for ChordTriggerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInputChord => write!(f, "输入和弦音符列表不能为空"),
            Self::TooFewNotesForOperation {
                operation,
                required,
                actual,
            } => write!(
                f,
                "操作「{}」至少需要 {} 个音符，当前仅有 {} 个",
                operation, required, actual
            ),
            Self::TooManyNotes { max, actual } => {
                write!(f, "和弦音符数量超过上限 {}，当前为 {}", max, actual)
            }
            Self::MidiNoteOutOfRange { note } => {
                write!(f, "MIDI 音高 {} 超出有效范围 0..=127", note)
            }
            Self::DuplicateTriggerKey { trigger_note } => {
                write!(f, "触发键 {} 已存在重复的和弦映射", trigger_note)
            }
            Self::MissingTriggerMapping { trigger_note } => {
                write!(f, "未找到触发键 {} 对应的和弦映射", trigger_note)
            }
            Self::InvalidInversionRange { min_note, max_note } => {
                write!(f, "音域范围非法：下界 {} 大于上界 {}", min_note, max_note)
            }
            Self::NoteOverflowAfterVoicing { note } => {
                write!(f, "转位或声部排列后音高 {} 超出 MIDI 范围 0..=127", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {} 超出有效范围 1..=127", velocity)
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道 {} 超出有效范围 0..=15", channel)
            }
            Self::InvalidDurationTicks { duration_ticks } => {
                write!(f, "音符时值 {} ticks 必须大于 0", duration_ticks)
            }
            Self::InvalidVelocityScale { scale_percent } => {
                write!(f, "力度缩放百分比 {} 超出有效范围 1..=150", scale_percent)
            }
            Self::RegisterTooNarrow { min_note, max_note } => {
                write!(
                    f,
                    "指定音域 {}..={} 过窄，无法完成八度折叠",
                    min_note, max_note
                )
            }
            Self::TriggerIdEmpty => write!(f, "和弦触发器映射或音色库标识不能为空"),
        }
    }
}

impl Error for ChordTriggerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingArrangement {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    Spread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BassDoublingMode {
    None,
    OctaveBelow,
    TwoOctavesBelow,
    RootOctaveBelow,
    OctaveAndFifthBelow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegisterOverflowPolicy {
    FoldOctave,
    ClampToRange,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceRole {
    BassDoubled,
    BassLowest,
    Inner,
    SopranoHighest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BassDoublingConfig {
    pub mode: BassDoublingMode,
    pub velocity_ratio_percent: u16,
    pub min_bass_note: u8,
    pub avoid_duplicate_unison: bool,
}

impl Default for BassDoublingConfig {
    fn default() -> Self {
        Self {
            mode: BassDoublingMode::None,
            velocity_ratio_percent: DEFAULT_BASS_VELOCITY_RATIO,
            min_bass_note: DEFAULT_MIN_BASS_NOTE,
            avoid_duplicate_unison: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingTransformSpec {
    pub inversion_steps: i8,
    pub arrangement: VoicingArrangement,
    pub bass_doubling: BassDoublingConfig,
    pub min_note: u8,
    pub max_note: u8,
    pub overflow_policy: RegisterOverflowPolicy,
    pub transpose_semitones: i8,
    pub strum_ticks_per_voice: u64,
}

impl Default for VoicingTransformSpec {
    fn default() -> Self {
        Self {
            inversion_steps: 0,
            arrangement: VoicingArrangement::Close,
            bass_doubling: BassDoublingConfig::default(),
            min_note: DEFAULT_LOW_NOTE_LIMIT,
            max_note: DEFAULT_HIGH_NOTE_LIMIT,
            overflow_policy: RegisterOverflowPolicy::FoldOctave,
            transpose_semitones: 0,
            strum_ticks_per_voice: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerNoteEvent {
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub role: VoiceRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingResult {
    pub root_pitch_class: u8,
    pub applied_inversion: i32,
    pub arrangement: VoicingArrangement,
    pub notes: Vec<u8>,
    pub events: Vec<TriggerNoteEvent>,
    pub pitch_class_mask: u16,
    pub span_semitones: u8,
    pub voice_roles: Vec<VoiceRole>,
    pub dropped_indices: Vec<usize>,
    pub bass_doubled_notes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingDiffReport {
    pub common_pitch_classes: BTreeSet<u8>,
    pub added_pitch_classes: BTreeSet<u8>,
    pub removed_pitch_classes: BTreeSet<u8>,
    pub voice_leading_cost_semitones: u32,
    pub bass_moved_semitones: i16,
    pub soprano_moved_semitones: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTriggerMapping {
    pub trigger_note: u8,
    pub label: String,
    pub root_pitch_class: u8,
    pub source_notes: Vec<u8>,
    pub spec: VoicingTransformSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTriggerBank {
    pub bank_id: String,
    pub ppq: u64,
    pub mappings: BTreeMap<u8, ChordTriggerMapping>,
}

pub fn validate_midi_note(note: u8) -> Result<u8, ChordTriggerSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ChordTriggerSpecError::MidiNoteOutOfRange { note });
    }
    Ok(note)
}

pub fn normalize_sorted_notes(notes: &[u8]) -> Result<Vec<u8>, ChordTriggerSpecError> {
    if notes.is_empty() {
        return Err(ChordTriggerSpecError::EmptyInputChord);
    }
    if notes.len() > MAX_CHORD_NOTES {
        return Err(ChordTriggerSpecError::TooManyNotes {
            max: MAX_CHORD_NOTES,
            actual: notes.len(),
        });
    }
    let mut set = BTreeSet::new();
    for &note in notes {
        validate_midi_note(note)?;
        set.insert(note);
    }
    Ok(set.into_iter().collect())
}

pub fn compute_pitch_class_mask(notes: &[u8]) -> Result<u16, ChordTriggerSpecError> {
    if notes.is_empty() {
        return Err(ChordTriggerSpecError::EmptyInputChord);
    }
    let mut mask = 0_u16;
    for &note in notes {
        validate_midi_note(note)?;
        let pc = note % SEMITONES_PER_OCTAVE;
        mask |= 1_u16 << pc;
    }
    Ok(mask)
}

pub fn compute_effective_inversion_steps(total_voices: usize, raw_steps: i8) -> i32 {
    if total_voices == 0 {
        return 0;
    }
    let voices = total_voices as i32;
    let steps = i32::from(raw_steps);
    steps % voices
}

pub fn scale_velocity(base_velocity: u8, scale_percent: u16) -> Result<u8, ChordTriggerSpecError> {
    if base_velocity == 0 || base_velocity > MAX_VELOCITY {
        return Err(ChordTriggerSpecError::InvalidVelocity {
            velocity: base_velocity,
        });
    }
    if scale_percent == 0 || scale_percent > MAX_VELOCITY_SCALE_PERCENT {
        return Err(ChordTriggerSpecError::InvalidVelocityScale { scale_percent });
    }
    let scaled = (u32::from(base_velocity) * u32::from(scale_percent) + 50) / 100;
    let clamped = scaled.clamp(1, u32::from(MAX_VELOCITY));
    Ok(clamped as u8)
}

fn checked_note(raw: i16) -> Result<u8, ChordTriggerSpecError> {
    if !(i16::from(MIN_MIDI_NOTE)..=i16::from(MAX_MIDI_NOTE)).contains(&raw) {
        return Err(ChordTriggerSpecError::NoteOverflowAfterVoicing { note: raw });
    }
    Ok(raw as u8)
}

pub fn rotate_inversion(notes: &[u8], steps: i8) -> Result<Vec<u8>, ChordTriggerSpecError> {
    let mut voiced = normalize_sorted_notes(notes)?;
    if voiced.len() < MIN_CHORD_NOTES || steps == 0 {
        return Ok(voiced);
    }
    if steps > 0 {
        for _ in 0..steps {
            let lowest = voiced.remove(0);
            let raised = checked_note(i16::from(lowest) + SEMITONES_PER_OCTAVE_I16)?;
            voiced.push(raised);
            voiced.sort_unstable();
        }
    } else {
        let count = i16::from(steps).unsigned_abs() as usize;
        for _ in 0..count {
            if let Some(highest) = voiced.pop() {
                let lowered = checked_note(i16::from(highest) - SEMITONES_PER_OCTAVE_I16)?;
                voiced.insert(0, lowered);
                voiced.sort_unstable();
            }
        }
    }
    Ok(voiced)
}

pub fn apply_voicing_arrangement(
    notes: &[u8],
    arrangement: VoicingArrangement,
) -> Result<(Vec<u8>, Vec<usize>), ChordTriggerSpecError> {
    let sorted = normalize_sorted_notes(notes)?;
    let len = sorted.len();
    match arrangement {
        VoicingArrangement::Close => {
            let base = sorted[0];
            let mut closed = BTreeSet::new();
            closed.insert(base);
            for &note in &sorted[1..] {
                let mut current = i16::from(note);
                let base_i16 = i16::from(base);
                while current - base_i16 >= SEMITONES_PER_OCTAVE_I16 {
                    current -= SEMITONES_PER_OCTAVE_I16;
                }
                while current < base_i16 {
                    current += SEMITONES_PER_OCTAVE_I16;
                }
                closed.insert(checked_note(current)?);
            }
            Ok((closed.into_iter().collect(), Vec::new()))
        }
        VoicingArrangement::Drop2 => {
            if len < 3 {
                return Err(ChordTriggerSpecError::TooFewNotesForOperation {
                    operation: "Drop-2 排列",
                    required: 3,
                    actual: len,
                });
            }
            let drop_idx = len - 2;
            let mut result = sorted;
            let lowered = checked_note(i16::from(result[drop_idx]) - SEMITONES_PER_OCTAVE_I16)?;
            result[drop_idx] = lowered;
            result.sort_unstable();
            Ok((result, vec![drop_idx]))
        }
        VoicingArrangement::Drop3 => {
            if len < 4 {
                return Err(ChordTriggerSpecError::TooFewNotesForOperation {
                    operation: "Drop-3 排列",
                    required: 4,
                    actual: len,
                });
            }
            let drop_idx = len - 3;
            let mut result = sorted;
            let lowered = checked_note(i16::from(result[drop_idx]) - SEMITONES_PER_OCTAVE_I16)?;
            result[drop_idx] = lowered;
            result.sort_unstable();
            Ok((result, vec![drop_idx]))
        }
        VoicingArrangement::Drop2And4 => {
            if len < 4 {
                return Err(ChordTriggerSpecError::TooFewNotesForOperation {
                    operation: "Drop-2&4 排列",
                    required: 4,
                    actual: len,
                });
            }
            let idx_drop2 = len - 2;
            let idx_drop4 = len - 4;
            let mut result = sorted;
            result[idx_drop2] =
                checked_note(i16::from(result[idx_drop2]) - SEMITONES_PER_OCTAVE_I16)?;
            result[idx_drop4] =
                checked_note(i16::from(result[idx_drop4]) - SEMITONES_PER_OCTAVE_I16)?;
            result.sort_unstable();
            Ok((result, vec![idx_drop4, idx_drop2]))
        }
        VoicingArrangement::Spread => {
            if len < 3 {
                return Err(ChordTriggerSpecError::TooFewNotesForOperation {
                    operation: "宽广排列",
                    required: 3,
                    actual: len,
                });
            }
            let mut result = sorted;
            let mut lifted = Vec::new();
            for (idx, item) in result.iter_mut().enumerate().take(len - 1).skip(1) {
                if idx % 2 == 1 {
                    let raised = i16::from(*item) + SEMITONES_PER_OCTAVE_I16;
                    if raised <= i16::from(MAX_MIDI_NOTE) {
                        *item = raised as u8;
                        lifted.push(idx);
                    }
                }
            }
            result.sort_unstable();
            Ok((result, lifted))
        }
    }
}

pub fn apply_bass_doubling(
    notes: &[u8],
    root_pitch_class: u8,
    config: &BassDoublingConfig,
) -> Result<Vec<u8>, ChordTriggerSpecError> {
    let sorted = normalize_sorted_notes(notes)?;
    validate_midi_note(config.min_bass_note)?;
    let _ = scale_velocity(
        DEFAULT_BASS_VELOCITY_RATIO.min(127) as u8,
        config.velocity_ratio_percent,
    )?;
    let lowest = sorted[0];
    let existing: BTreeSet<u8> = sorted.iter().copied().collect();
    let mut doubled = BTreeSet::new();

    let push_candidate = |raw: i16, out: &mut BTreeSet<u8>| {
        if raw < i16::from(MIN_MIDI_NOTE) || raw > i16::from(MAX_MIDI_NOTE) {
            return;
        }
        let note = raw as u8;
        if note < config.min_bass_note {
            return;
        }
        if config.avoid_duplicate_unison && existing.contains(&note) {
            return;
        }
        out.insert(note);
    };

    match config.mode {
        BassDoublingMode::None => {}
        BassDoublingMode::OctaveBelow => {
            push_candidate(i16::from(lowest) - SEMITONES_PER_OCTAVE_I16, &mut doubled);
        }
        BassDoublingMode::TwoOctavesBelow => {
            push_candidate(i16::from(lowest) - SEMITONES_PER_OCTAVE_I16, &mut doubled);
            push_candidate(
                i16::from(lowest) - SEMITONES_PER_OCTAVE_I16 * 2,
                &mut doubled,
            );
        }
        BassDoublingMode::RootOctaveBelow => {
            let root_pc = root_pitch_class % SEMITONES_PER_OCTAVE;
            let lowest_pc = lowest % SEMITONES_PER_OCTAVE;
            let delta = if root_pc <= lowest_pc {
                i16::from(lowest_pc - root_pc)
            } else {
                i16::from(lowest_pc + SEMITONES_PER_OCTAVE - root_pc)
            };
            let mut candidate = i16::from(lowest) - delta;
            if candidate >= i16::from(lowest) {
                candidate -= SEMITONES_PER_OCTAVE_I16;
            }
            push_candidate(candidate, &mut doubled);
        }
        BassDoublingMode::OctaveAndFifthBelow => {
            let octave_below = i16::from(lowest) - SEMITONES_PER_OCTAVE_I16;
            push_candidate(octave_below, &mut doubled);
            push_candidate(octave_below + PERFECT_FIFTH_SEMITONES, &mut doubled);
        }
    }

    Ok(doubled.into_iter().collect())
}

pub fn fold_into_register(
    notes: &[u8],
    min_note: u8,
    max_note: u8,
    policy: RegisterOverflowPolicy,
) -> Result<Vec<u8>, ChordTriggerSpecError> {
    validate_midi_note(min_note)?;
    validate_midi_note(max_note)?;
    if min_note > max_note {
        return Err(ChordTriggerSpecError::InvalidInversionRange { min_note, max_note });
    }
    let sorted = normalize_sorted_notes(notes)?;
    if matches!(policy, RegisterOverflowPolicy::FoldOctave)
        && max_note - min_note < SEMITONES_PER_OCTAVE
    {
        return Err(ChordTriggerSpecError::RegisterTooNarrow { min_note, max_note });
    }
    let mut out = BTreeSet::new();
    for note in sorted {
        match policy {
            RegisterOverflowPolicy::FoldOctave => {
                let mut current = i16::from(note);
                let min_i = i16::from(min_note);
                let max_i = i16::from(max_note);
                while current < min_i {
                    current += SEMITONES_PER_OCTAVE_I16;
                }
                while current > max_i {
                    current -= SEMITONES_PER_OCTAVE_I16;
                }
                out.insert(checked_note(current)?);
            }
            RegisterOverflowPolicy::ClampToRange => {
                out.insert(note.clamp(min_note, max_note));
            }
            RegisterOverflowPolicy::Reject => {
                if note < min_note || note > max_note {
                    return Err(ChordTriggerSpecError::NoteOverflowAfterVoicing {
                        note: i16::from(note),
                    });
                }
                out.insert(note);
            }
        }
    }
    Ok(out.into_iter().collect())
}

pub fn compute_voice_roles(main_notes: &[u8], doubled_notes: &[u8]) -> BTreeMap<u8, VoiceRole> {
    let mut roles = BTreeMap::new();
    for &note in doubled_notes {
        roles.insert(note, VoiceRole::BassDoubled);
    }
    if let (Some(&lowest), Some(&highest)) = (main_notes.first(), main_notes.last()) {
        for &note in main_notes {
            let role = if note == lowest {
                VoiceRole::BassLowest
            } else if note == highest {
                VoiceRole::SopranoHighest
            } else {
                VoiceRole::Inner
            };
            roles.insert(note, role);
        }
    }
    roles
}

pub fn transform_chord_trigger(
    notes: &[u8],
    root_pitch_class: u8,
    spec: &VoicingTransformSpec,
    start_tick: u64,
    duration_ticks: u64,
    base_velocity: u8,
    channel: u8,
) -> Result<VoicingResult, ChordTriggerSpecError> {
    if duration_ticks == 0 {
        return Err(ChordTriggerSpecError::InvalidDurationTicks { duration_ticks });
    }
    if base_velocity == 0 || base_velocity > MAX_VELOCITY {
        return Err(ChordTriggerSpecError::InvalidVelocity {
            velocity: base_velocity,
        });
    }
    if channel > MAX_CHANNEL {
        return Err(ChordTriggerSpecError::InvalidChannel { channel });
    }
    if spec.min_note > spec.max_note {
        return Err(ChordTriggerSpecError::InvalidInversionRange {
            min_note: spec.min_note,
            max_note: spec.max_note,
        });
    }

    let normalized = normalize_sorted_notes(notes)?;
    let transposed: Result<Vec<u8>, ChordTriggerSpecError> = normalized
        .iter()
        .map(|&n| checked_note(i16::from(n) + i16::from(spec.transpose_semitones)))
        .collect();
    let transposed = transposed?;
    let inverted = rotate_inversion(&transposed, spec.inversion_steps)?;
    let (arranged, dropped_indices) = apply_voicing_arrangement(&inverted, spec.arrangement)?;
    let ranged = fold_into_register(
        &arranged,
        spec.min_note,
        spec.max_note,
        spec.overflow_policy,
    )?;
    let effective_root =
        (root_pitch_class as i16 + i16::from(spec.transpose_semitones)).rem_euclid(12) as u8;
    let doubled = apply_bass_doubling(&ranged, effective_root, &spec.bass_doubling)?;

    let role_map = compute_voice_roles(&ranged, &doubled);
    let mut combined_set = BTreeSet::new();
    for &n in &ranged {
        combined_set.insert(n);
    }
    for &n in &doubled {
        combined_set.insert(n);
    }
    let final_notes: Vec<u8> = combined_set.into_iter().collect();
    let doubled_set: BTreeSet<u8> = doubled.iter().copied().collect();
    let bass_velocity = scale_velocity(base_velocity, spec.bass_doubling.velocity_ratio_percent)?;

    let mut events = Vec::with_capacity(final_notes.len());
    let mut voice_roles = Vec::with_capacity(final_notes.len());
    for (idx, &note) in final_notes.iter().enumerate() {
        let role = match role_map.get(&note) {
            Some(&found) => found,
            None => VoiceRole::Inner,
        };
        let velocity = if doubled_set.contains(&note) {
            bass_velocity
        } else {
            base_velocity
        };
        let event_start =
            start_tick.saturating_add(spec.strum_ticks_per_voice.saturating_mul(idx as u64));
        events.push(TriggerNoteEvent {
            note,
            velocity,
            channel,
            start_tick: event_start,
            duration_ticks,
            role,
        });
        voice_roles.push(role);
    }

    let pitch_class_mask = compute_pitch_class_mask(&final_notes)?;
    let span_semitones = match (final_notes.first(), final_notes.last()) {
        (Some(&low), Some(&high)) => high - low,
        _ => 0,
    };

    Ok(VoicingResult {
        root_pitch_class: effective_root,
        applied_inversion: compute_effective_inversion_steps(
            normalized.len(),
            spec.inversion_steps,
        ),
        arrangement: spec.arrangement,
        notes: final_notes,
        events,
        pitch_class_mask,
        span_semitones,
        voice_roles,
        dropped_indices,
        bass_doubled_notes: doubled,
    })
}

pub fn analyze_voicing_diff(
    from_notes: &[u8],
    to_notes: &[u8],
) -> Result<VoicingDiffReport, ChordTriggerSpecError> {
    let from_sorted = normalize_sorted_notes(from_notes)?;
    let to_sorted = normalize_sorted_notes(to_notes)?;

    let from_pcs: BTreeSet<u8> = from_sorted
        .iter()
        .map(|n| n % SEMITONES_PER_OCTAVE)
        .collect();
    let to_pcs: BTreeSet<u8> = to_sorted.iter().map(|n| n % SEMITONES_PER_OCTAVE).collect();

    let common_pitch_classes: BTreeSet<u8> = from_pcs.intersection(&to_pcs).copied().collect();
    let added_pitch_classes: BTreeSet<u8> = to_pcs.difference(&from_pcs).copied().collect();
    let removed_pitch_classes: BTreeSet<u8> = from_pcs.difference(&to_pcs).copied().collect();

    let mut cost = 0_u32;
    for &target in &to_sorted {
        let nearest = match from_sorted
            .iter()
            .map(|&src| (i16::from(target) - i16::from(src)).unsigned_abs())
            .min()
        {
            Some(dist) => dist,
            None => 0,
        };
        cost = cost.saturating_add(u32::from(nearest));
    }

    let bass_moved_semitones = match (from_sorted.first(), to_sorted.first()) {
        (Some(&a), Some(&b)) => i16::from(b) - i16::from(a),
        _ => 0,
    };
    let soprano_moved_semitones = match (from_sorted.last(), to_sorted.last()) {
        (Some(&a), Some(&b)) => i16::from(b) - i16::from(a),
        _ => 0,
    };

    Ok(VoicingDiffReport {
        common_pitch_classes,
        added_pitch_classes,
        removed_pitch_classes,
        voice_leading_cost_semitones: cost,
        bass_moved_semitones,
        soprano_moved_semitones,
    })
}

pub fn build_default_drop2_spec(min_note: u8, max_note: u8) -> VoicingTransformSpec {
    VoicingTransformSpec {
        inversion_steps: 0,
        arrangement: VoicingArrangement::Drop2,
        bass_doubling: BassDoublingConfig {
            mode: BassDoublingMode::RootOctaveBelow,
            velocity_ratio_percent: DEFAULT_BASS_VELOCITY_RATIO,
            min_bass_note: min_note,
            avoid_duplicate_unison: true,
        },
        min_note,
        max_note,
        overflow_policy: RegisterOverflowPolicy::FoldOctave,
        transpose_semitones: 0,
        strum_ticks_per_voice: 0,
    }
}

pub fn build_default_drop3_spec(min_note: u8, max_note: u8) -> VoicingTransformSpec {
    VoicingTransformSpec {
        inversion_steps: 0,
        arrangement: VoicingArrangement::Drop3,
        bass_doubling: BassDoublingConfig {
            mode: BassDoublingMode::OctaveBelow,
            velocity_ratio_percent: 85,
            min_bass_note: min_note,
            avoid_duplicate_unison: true,
        },
        min_note,
        max_note,
        overflow_policy: RegisterOverflowPolicy::FoldOctave,
        transpose_semitones: 0,
        strum_ticks_per_voice: 0,
    }
}

impl ChordTriggerBank {
    pub fn new(bank_id: impl Into<String>) -> Result<Self, ChordTriggerSpecError> {
        let id = bank_id.into();
        if id.trim().is_empty() {
            return Err(ChordTriggerSpecError::TriggerIdEmpty);
        }
        Ok(Self {
            bank_id: id,
            ppq: PPQ_BASE,
            mappings: BTreeMap::new(),
        })
    }

    pub fn register_mapping(
        &mut self,
        mapping: ChordTriggerMapping,
    ) -> Result<(), ChordTriggerSpecError> {
        validate_midi_note(mapping.trigger_note)?;
        if mapping.label.trim().is_empty() {
            return Err(ChordTriggerSpecError::TriggerIdEmpty);
        }
        normalize_sorted_notes(&mapping.source_notes)?;
        if self.mappings.contains_key(&mapping.trigger_note) {
            return Err(ChordTriggerSpecError::DuplicateTriggerKey {
                trigger_note: mapping.trigger_note,
            });
        }
        self.mappings.insert(mapping.trigger_note, mapping);
        Ok(())
    }

    pub fn remove_mapping(&mut self, trigger_note: u8) -> Option<ChordTriggerMapping> {
        self.mappings.remove(&trigger_note)
    }

    pub fn get_mapping(&self, trigger_note: u8) -> Option<&ChordTriggerMapping> {
        self.mappings.get(&trigger_note)
    }

    pub fn trigger(
        &self,
        trigger_note: u8,
        start_tick: u64,
        duration_ticks: u64,
        base_velocity: u8,
        channel: u8,
    ) -> Result<VoicingResult, ChordTriggerSpecError> {
        let mapping = self
            .mappings
            .get(&trigger_note)
            .ok_or(ChordTriggerSpecError::MissingTriggerMapping { trigger_note })?;
        transform_chord_trigger(
            &mapping.source_notes,
            mapping.root_pitch_class,
            &mapping.spec,
            start_tick,
            duration_ticks,
            base_velocity,
            channel,
        )
    }

    pub fn mapping_count(&self) -> usize {
        self.mappings.len()
    }

    pub fn trigger_keys(&self) -> BTreeSet<u8> {
        self.mappings.keys().copied().collect()
    }

    pub fn export_pitch_class_index(&self) -> BTreeMap<u8, BTreeSet<u8>> {
        let mut index: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        for (&trigger_key, mapping) in &self.mappings {
            let root_pc = mapping.root_pitch_class % SEMITONES_PER_OCTAVE;
            index.entry(root_pc).or_default().insert(trigger_key);
        }
        index
    }

    pub fn validate_all(&self) -> Result<(), ChordTriggerSpecError> {
        for (&key, mapping) in &self.mappings {
            if key != mapping.trigger_note {
                return Err(ChordTriggerSpecError::DuplicateTriggerKey { trigger_note: key });
            }
            validate_midi_note(key)?;
            normalize_sorted_notes(&mapping.source_notes)?;
            if mapping.spec.min_note > mapping.spec.max_note {
                return Err(ChordTriggerSpecError::InvalidInversionRange {
                    min_note: mapping.spec.min_note,
                    max_note: mapping.spec.max_note,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
