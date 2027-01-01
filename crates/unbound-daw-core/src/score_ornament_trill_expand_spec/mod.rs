use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_TRILL_SUBDIVISION_TICKS: u64 = 120;
const DEFAULT_MORDENT_UNIT_TICKS: u64 = 60;
const DEFAULT_ACCIACCATURA_UNIT_TICKS: u64 = 40;
const DEFAULT_MAX_EXPANDED_NOTES: usize = 128;
const DEFAULT_VELOCITY_ACCENT_PERMILLE: u16 = 1080;
const DEFAULT_VELOCITY_AUX_PERMILLE: u16 = 880;
const DEFAULT_GATE_PERMILLE: u16 = 960;
const DEFAULT_MIN_NOTE_TICKS: u64 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const PERMILLE_BASE: u16 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentError {
    InvalidPpq(u32),
    InvalidDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    InvalidPitch {
        midi_pitch: u8,
    },
    InvalidIntervalSemitones(i8),
    InvalidVelocityRatio(u16),
    InvalidStealRatio(u16),
    InvalidGateRatio(u16),
    InvalidCountLimit(usize),
    InvalidSubdivisionTicks(u64),
    PitchOutOfRange {
        base_pitch: u8,
        semitone_offset: i8,
    },
    DurationTooShort {
        available_ticks: u64,
        required_ticks: u64,
    },
    DuplicateNoteId(u64),
    EmptyScaleIntervals,
    ScaleIntervalOutOfRange(u8),
    EmptyGraceSequence,
}

impl fmt::Display for OrnamentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => write!(f, "无效的每四分音符分辨率 PPQ：{ppq}，必须大于 0"),
            Self::InvalidDuration {
                note_id,
                duration_ticks,
            } => write!(
                f,
                "音符 {note_id} 的时值无效：{duration_ticks} tick，必须大于 0"
            ),
            Self::InvalidPitch { midi_pitch } => {
                write!(f, "无效的 MIDI 音高：{midi_pitch}，有效范围为 0..=127")
            }
            Self::InvalidIntervalSemitones(shift) => {
                write!(f, "无效的辅助音半音偏移：{shift}，有效范围为 -12..=12")
            }
            Self::InvalidVelocityRatio(ratio) => {
                write!(f, "无效的力度比例（千分比）：{ratio}，有效范围为 1..=2000")
            }
            Self::InvalidStealRatio(ratio) => {
                write!(
                    f,
                    "无效的倚音借用时值比例（千分比）：{ratio}，有效范围为 1..=900"
                )
            }
            Self::InvalidGateRatio(ratio) => {
                write!(f, "无效的门限比例（千分比）：{ratio}，有效范围为 1..=1000")
            }
            Self::InvalidCountLimit(limit) => {
                write!(f, "无效的最大展开音符数上限：{limit}，必须大于 0")
            }
            Self::InvalidSubdivisionTicks(ticks) => {
                write!(f, "无效的切分步长：{ticks} tick，必须大于 0")
            }
            Self::PitchOutOfRange {
                base_pitch,
                semitone_offset,
            } => write!(
                f,
                "装饰音音高越界：基准音高 {base_pitch} 偏移 {semitone_offset} 半音超出 0..=127"
            ),
            Self::DurationTooShort {
                available_ticks,
                required_ticks,
            } => write!(
                f,
                "可用时值不足：当前仅 {available_ticks} tick，至少需要 {required_ticks} tick"
            ),
            Self::DuplicateNoteId(note_id) => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::EmptyScaleIntervals => write!(f, "自定义音阶音级集合不能为空"),
            Self::ScaleIntervalOutOfRange(pc) => {
                write!(f, "自定义音阶音级超出范围：{pc}，有效范围为 0..=11")
            }
            Self::EmptyGraceSequence => write!(f, "倚音音高序列不能为空"),
        }
    }
}

impl Error for OrnamentError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMode {
    Chromatic,
    Major,
    NaturalMinor,
    HarmonicMinor,
    Dorian,
    Mixolydian,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentKind {
    Trill {
        upper_semitone_shift: i8,
        start_on_upper: bool,
        include_termination: bool,
    },
    UpperMordent {
        upper_semitone_shift: i8,
        inverted_double: bool,
    },
    LowerMordent {
        lower_semitone_shift: i8,
        inverted_double: bool,
    },
    Turn {
        inverted: bool,
        delayed_after_beat: bool,
        upper_shift: i8,
        lower_shift: i8,
    },
    Appoggiatura {
        grace_pitches: Vec<u8>,
        steal_ratio_permille: u16,
    },
    Acciaccatura {
        grace_pitches: Vec<u8>,
        on_beat: bool,
        steal_from_previous: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpandedNoteRole {
    Principal,
    UpperAuxiliary,
    LowerAuxiliary,
    Termination,
    Grace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentConfig {
    pub ppq: u32,
    pub trill_subdivision_ticks: u64,
    pub mordent_unit_ticks: u64,
    pub acciaccatura_unit_ticks: u64,
    pub max_expanded_notes: usize,
    pub velocity_accent_permille: u16,
    pub velocity_aux_permille: u16,
    pub gate_permille: u16,
    pub min_note_ticks: u64,
    pub scale_mode: ScaleMode,
    pub scale_root_pc: u8,
    pub custom_scale_pcs: BTreeSet<u8>,
}

impl Default for OrnamentConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            trill_subdivision_ticks: DEFAULT_TRILL_SUBDIVISION_TICKS,
            mordent_unit_ticks: DEFAULT_MORDENT_UNIT_TICKS,
            acciaccatura_unit_ticks: DEFAULT_ACCIACCATURA_UNIT_TICKS,
            max_expanded_notes: DEFAULT_MAX_EXPANDED_NOTES,
            velocity_accent_permille: DEFAULT_VELOCITY_ACCENT_PERMILLE,
            velocity_aux_permille: DEFAULT_VELOCITY_AUX_PERMILLE,
            gate_permille: DEFAULT_GATE_PERMILLE,
            min_note_ticks: DEFAULT_MIN_NOTE_TICKS,
            scale_mode: ScaleMode::Major,
            scale_root_pc: 0,
            custom_scale_pcs: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNoteInput {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub previous_gap_ticks: Option<u64>,
    pub ornament: Option<OrnamentKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedNoteEvent {
    pub source_note_id: u64,
    pub segment_index: usize,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub gate_ticks: u64,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub role: ExpandedNoteRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentExpansionSummary {
    pub source_note_count: usize,
    pub ornamented_note_count: usize,
    pub expanded_event_count: usize,
    pub total_source_ticks: u64,
    pub total_expanded_ticks: u64,
    pub grace_stolen_from_prev_ticks: u64,
    pub by_role_counts: BTreeMap<ExpandedNoteRole, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentExpansionResult {
    pub events: Vec<ExpandedNoteEvent>,
    pub summary: OrnamentExpansionSummary,
}

pub fn validate_config(config: &OrnamentConfig) -> Result<(), OrnamentError> {
    if config.ppq == 0 {
        return Err(OrnamentError::InvalidPpq(config.ppq));
    }
    if config.trill_subdivision_ticks == 0 {
        return Err(OrnamentError::InvalidSubdivisionTicks(
            config.trill_subdivision_ticks,
        ));
    }
    if config.mordent_unit_ticks == 0 {
        return Err(OrnamentError::InvalidSubdivisionTicks(
            config.mordent_unit_ticks,
        ));
    }
    if config.acciaccatura_unit_ticks == 0 {
        return Err(OrnamentError::InvalidSubdivisionTicks(
            config.acciaccatura_unit_ticks,
        ));
    }
    if config.min_note_ticks == 0 {
        return Err(OrnamentError::InvalidSubdivisionTicks(
            config.min_note_ticks,
        ));
    }
    if config.max_expanded_notes == 0 {
        return Err(OrnamentError::InvalidCountLimit(config.max_expanded_notes));
    }
    if config.velocity_accent_permille == 0 || config.velocity_accent_permille > 2000 {
        return Err(OrnamentError::InvalidVelocityRatio(
            config.velocity_accent_permille,
        ));
    }
    if config.velocity_aux_permille == 0 || config.velocity_aux_permille > 2000 {
        return Err(OrnamentError::InvalidVelocityRatio(
            config.velocity_aux_permille,
        ));
    }
    if config.gate_permille == 0 || config.gate_permille > PERMILLE_BASE {
        return Err(OrnamentError::InvalidGateRatio(config.gate_permille));
    }
    if config.scale_mode == ScaleMode::Custom {
        if config.custom_scale_pcs.is_empty() {
            return Err(OrnamentError::EmptyScaleIntervals);
        }
        for &pc in &config.custom_scale_pcs {
            if pc >= 12 {
                return Err(OrnamentError::ScaleIntervalOutOfRange(pc));
            }
        }
    }
    Ok(())
}

pub fn subdivide_duration_exact(total_ticks: u64, count: usize) -> Result<Vec<u64>, OrnamentError> {
    if count == 0 {
        return Err(OrnamentError::InvalidCountLimit(0));
    }
    let count_u64 = count as u64;
    if total_ticks < count_u64 {
        return Err(OrnamentError::DurationTooShort {
            available_ticks: total_ticks,
            required_ticks: count_u64,
        });
    }
    let base = total_ticks / count_u64;
    let remainder = (total_ticks % count_u64) as usize;
    let mut parts = Vec::with_capacity(count);
    for idx in 0..count {
        let extra = u64::from(idx < remainder);
        parts.push(base + extra);
    }
    Ok(parts)
}

fn scale_pitch_classes(config: &OrnamentConfig) -> Result<BTreeSet<u8>, OrnamentError> {
    let intervals: &[u8] = match config.scale_mode {
        ScaleMode::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        ScaleMode::Major => &[0, 2, 4, 5, 7, 9, 11],
        ScaleMode::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
        ScaleMode::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
        ScaleMode::Dorian => &[0, 2, 3, 5, 7, 9, 10],
        ScaleMode::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
        ScaleMode::Custom => {
            if config.custom_scale_pcs.is_empty() {
                return Err(OrnamentError::EmptyScaleIntervals);
            }
            for &pc in &config.custom_scale_pcs {
                if pc >= 12 {
                    return Err(OrnamentError::ScaleIntervalOutOfRange(pc));
                }
            }
            return Ok(config.custom_scale_pcs.clone());
        }
    };
    let root = config.scale_root_pc % 12;
    let mut pcs = BTreeSet::new();
    for &step in intervals {
        pcs.insert((root + step) % 12);
    }
    Ok(pcs)
}

fn offset_pitch(base_pitch: u8, semitone_offset: i8) -> Result<u8, OrnamentError> {
    let candidate = i16::from(base_pitch) + i16::from(semitone_offset);
    if !(0..=i16::from(MAX_MIDI_PITCH)).contains(&candidate) {
        return Err(OrnamentError::PitchOutOfRange {
            base_pitch,
            semitone_offset,
        });
    }
    Ok(candidate as u8)
}

fn resolve_neighbor_pitch(
    base_pitch: u8,
    step_direction: i8,
    semitone_shift: i8,
    config: &OrnamentConfig,
) -> Result<u8, OrnamentError> {
    if !(-12..=12).contains(&semitone_shift) {
        return Err(OrnamentError::InvalidIntervalSemitones(semitone_shift));
    }
    let pcs = scale_pitch_classes(config)?;
    let base_diatonic_offset = if config.scale_mode == ScaleMode::Chromatic {
        step_direction
    } else {
        let mut found = step_direction * 2;
        for delta in 1..=12_i8 {
            let signed = delta * step_direction;
            let raw_pc = (i16::from(base_pitch % 12) + i16::from(signed)).rem_euclid(12) as u8;
            if pcs.contains(&raw_pc) {
                found = signed;
                break;
            }
        }
        found
    };
    let total_offset = base_diatonic_offset.saturating_add(semitone_shift);
    if !(-12..=12).contains(&total_offset) {
        return Err(OrnamentError::InvalidIntervalSemitones(total_offset));
    }
    offset_pitch(base_pitch, total_offset)
}

fn scale_velocity(base_velocity: u8, ratio_permille: u16) -> u8 {
    let clamped_base = u32::from(base_velocity.clamp(1, MAX_MIDI_VELOCITY));
    let scaled = (clamped_base * u32::from(ratio_permille) + 500) / u32::from(PERMILLE_BASE);
    scaled.clamp(1, u32::from(MAX_MIDI_VELOCITY)) as u8
}

fn compute_gate_ticks(duration_ticks: u64, gate_permille: u16) -> u64 {
    let raw =
        (u128::from(duration_ticks) * u128::from(gate_permille) + 500) / u128::from(PERMILLE_BASE);
    (raw as u64).clamp(1, duration_ticks)
}

fn build_event(
    note: &ScoreNoteInput,
    segment_index: usize,
    start_tick: u64,
    duration_ticks: u64,
    midi_pitch: u8,
    velocity: u8,
    role: ExpandedNoteRole,
    config: &OrnamentConfig,
) -> ExpandedNoteEvent {
    ExpandedNoteEvent {
        source_note_id: note.note_id,
        segment_index,
        start_tick,
        duration_ticks,
        gate_ticks: compute_gate_ticks(duration_ticks, config.gate_permille),
        midi_pitch,
        velocity: velocity.clamp(1, MAX_MIDI_VELOCITY),
        channel: note.channel,
        role,
    }
}

fn validate_note_input(note: &ScoreNoteInput) -> Result<(), OrnamentError> {
    if note.duration_ticks == 0 {
        return Err(OrnamentError::InvalidDuration {
            note_id: note.note_id,
            duration_ticks: note.duration_ticks,
        });
    }
    if note.midi_pitch > MAX_MIDI_PITCH {
        return Err(OrnamentError::InvalidPitch {
            midi_pitch: note.midi_pitch,
        });
    }
    Ok(())
}

fn expand_trill(
    note: &ScoreNoteInput,
    upper_semitone_shift: i8,
    start_on_upper: bool,
    include_termination: bool,
    config: &OrnamentConfig,
) -> Result<Vec<ExpandedNoteEvent>, OrnamentError> {
    let upper_pitch = resolve_neighbor_pitch(note.midi_pitch, 1, upper_semitone_shift, config)?;
    let lower_pitch = resolve_neighbor_pitch(note.midi_pitch, -1, 0, config)?;

    let desired_count = (note.duration_ticks / config.trill_subdivision_ticks).max(2) as usize;
    let max_by_min_ticks = (note.duration_ticks / config.min_note_ticks).max(1) as usize;
    let min_required = if include_termination { 4 } else { 2 };
    let count = desired_count
        .min(max_by_min_ticks)
        .min(config.max_expanded_notes)
        .max(1);
    if count < min_required && note.duration_ticks < min_required as u64 {
        return Err(OrnamentError::DurationTooShort {
            available_ticks: note.duration_ticks,
            required_ticks: min_required as u64,
        });
    }
    let effective_count = count.max(min_required.min(note.duration_ticks as usize));
    let durations = subdivide_duration_exact(note.duration_ticks, effective_count)?;

    let mut events = Vec::with_capacity(effective_count);
    let mut cursor = note.start_tick;
    for (idx, dur) in durations.into_iter().enumerate() {
        let (pitch, role, ratio) = if include_termination && idx + 2 == effective_count {
            (
                lower_pitch,
                ExpandedNoteRole::Termination,
                config.velocity_aux_permille,
            )
        } else if include_termination && idx + 1 == effective_count {
            (
                note.midi_pitch,
                ExpandedNoteRole::Termination,
                config.velocity_accent_permille,
            )
        } else {
            let is_upper = if start_on_upper {
                idx.is_multiple_of(2)
            } else {
                !idx.is_multiple_of(2)
            };
            if is_upper {
                let vel = if idx == 0 {
                    config.velocity_accent_permille
                } else {
                    config.velocity_aux_permille
                };
                (upper_pitch, ExpandedNoteRole::UpperAuxiliary, vel)
            } else {
                let vel = if idx == 0 {
                    config.velocity_accent_permille
                } else {
                    PERMILLE_BASE
                };
                (note.midi_pitch, ExpandedNoteRole::Principal, vel)
            }
        };
        let velocity = scale_velocity(note.velocity, ratio);
        events.push(build_event(
            note, idx, cursor, dur, pitch, velocity, role, config,
        ));
        cursor += dur;
    }
    Ok(events)
}

fn expand_mordent(
    note: &ScoreNoteInput,
    step_direction: i8,
    semitone_shift: i8,
    inverted_double: bool,
    config: &OrnamentConfig,
) -> Result<Vec<ExpandedNoteEvent>, OrnamentError> {
    let aux_pitch =
        resolve_neighbor_pitch(note.midi_pitch, step_direction, semitone_shift, config)?;
    let aux_role = if step_direction >= 0 {
        ExpandedNoteRole::UpperAuxiliary
    } else {
        ExpandedNoteRole::LowerAuxiliary
    };
    let grace_steps = if inverted_double { 4_usize } else { 2_usize };
    let total_parts = grace_steps + 1;
    if note.duration_ticks < total_parts as u64 {
        return Err(OrnamentError::DurationTooShort {
            available_ticks: note.duration_ticks,
            required_ticks: total_parts as u64,
        });
    }

    let max_ornament_ticks = note.duration_ticks / 2;
    let raw_unit = config.mordent_unit_ticks.max(1);
    let ornament_total = (raw_unit * grace_steps as u64)
        .min(max_ornament_ticks)
        .max(grace_steps as u64);
    let grace_durations = subdivide_duration_exact(ornament_total, grace_steps)?;
    let principal_duration = note.duration_ticks - ornament_total;

    let mut events = Vec::with_capacity(total_parts);
    let mut cursor = note.start_tick;
    for (idx, dur) in grace_durations.into_iter().enumerate() {
        let (pitch, role, ratio) = if idx.is_multiple_of(2) {
            (
                note.midi_pitch,
                ExpandedNoteRole::Principal,
                config.velocity_accent_permille,
            )
        } else {
            (aux_pitch, aux_role, config.velocity_aux_permille)
        };
        let velocity = scale_velocity(note.velocity, ratio);
        events.push(build_event(
            note, idx, cursor, dur, pitch, velocity, role, config,
        ));
        cursor += dur;
    }
    let principal_velocity = scale_velocity(note.velocity, PERMILLE_BASE);
    events.push(build_event(
        note,
        grace_steps,
        cursor,
        principal_duration,
        note.midi_pitch,
        principal_velocity,
        ExpandedNoteRole::Principal,
        config,
    ));
    Ok(events)
}

fn expand_turn(
    note: &ScoreNoteInput,
    inverted: bool,
    delayed_after_beat: bool,
    upper_shift: i8,
    lower_shift: i8,
    config: &OrnamentConfig,
) -> Result<Vec<ExpandedNoteEvent>, OrnamentError> {
    let upper_pitch = resolve_neighbor_pitch(note.midi_pitch, 1, upper_shift, config)?;
    let lower_pitch = resolve_neighbor_pitch(note.midi_pitch, -1, lower_shift, config)?;

    let (first_pitch, first_role, third_pitch, third_role) = if inverted {
        (
            lower_pitch,
            ExpandedNoteRole::LowerAuxiliary,
            upper_pitch,
            ExpandedNoteRole::UpperAuxiliary,
        )
    } else {
        (
            upper_pitch,
            ExpandedNoteRole::UpperAuxiliary,
            lower_pitch,
            ExpandedNoteRole::LowerAuxiliary,
        )
    };

    if delayed_after_beat {
        if note.duration_ticks < 5 {
            return Err(OrnamentError::DurationTooShort {
                available_ticks: note.duration_ticks,
                required_ticks: 5,
            });
        }
        let turn_total = (note.duration_ticks / 2).max(4);
        let head_duration = note.duration_ticks - turn_total;
        let turn_durations = subdivide_duration_exact(turn_total, 4)?;
        let sequence = [
            (
                note.midi_pitch,
                ExpandedNoteRole::Principal,
                config.velocity_accent_permille,
                head_duration,
            ),
            (
                first_pitch,
                first_role,
                config.velocity_aux_permille,
                turn_durations[0],
            ),
            (
                note.midi_pitch,
                ExpandedNoteRole::Principal,
                PERMILLE_BASE,
                turn_durations[1],
            ),
            (
                third_pitch,
                third_role,
                config.velocity_aux_permille,
                turn_durations[2],
            ),
            (
                note.midi_pitch,
                ExpandedNoteRole::Principal,
                PERMILLE_BASE,
                turn_durations[3],
            ),
        ];
        let mut events = Vec::with_capacity(sequence.len());
        let mut cursor = note.start_tick;
        for (idx, (pitch, role, ratio, dur)) in sequence.into_iter().enumerate() {
            let velocity = scale_velocity(note.velocity, ratio);
            events.push(build_event(
                note, idx, cursor, dur, pitch, velocity, role, config,
            ));
            cursor += dur;
        }
        return Ok(events);
    }

    let durations = subdivide_duration_exact(note.duration_ticks, 4)?;
    let sequence = [
        (first_pitch, first_role, config.velocity_accent_permille),
        (note.midi_pitch, ExpandedNoteRole::Principal, PERMILLE_BASE),
        (third_pitch, third_role, config.velocity_aux_permille),
        (note.midi_pitch, ExpandedNoteRole::Principal, PERMILLE_BASE),
    ];
    let mut events = Vec::with_capacity(4);
    let mut cursor = note.start_tick;
    for (idx, ((pitch, role, ratio), dur)) in
        sequence.into_iter().zip(durations.into_iter()).enumerate()
    {
        let velocity = scale_velocity(note.velocity, ratio);
        events.push(build_event(
            note, idx, cursor, dur, pitch, velocity, role, config,
        ));
        cursor += dur;
    }
    Ok(events)
}

fn expand_appoggiatura(
    note: &ScoreNoteInput,
    grace_pitches: &[u8],
    steal_ratio_permille: u16,
    config: &OrnamentConfig,
) -> Result<Vec<ExpandedNoteEvent>, OrnamentError> {
    if grace_pitches.is_empty() {
        return Err(OrnamentError::EmptyGraceSequence);
    }
    if steal_ratio_permille == 0 || steal_ratio_permille > 900 {
        return Err(OrnamentError::InvalidStealRatio(steal_ratio_permille));
    }
    for &pitch in grace_pitches {
        if pitch > MAX_MIDI_PITCH {
            return Err(OrnamentError::InvalidPitch { midi_pitch: pitch });
        }
    }
    let total_parts = grace_pitches.len() + 1;
    if note.duration_ticks < total_parts as u64 {
        return Err(OrnamentError::DurationTooShort {
            available_ticks: note.duration_ticks,
            required_ticks: total_parts as u64,
        });
    }
    let raw_grace_total = (u128::from(note.duration_ticks) * u128::from(steal_ratio_permille)
        + 500)
        / u128::from(PERMILLE_BASE);
    let grace_total = (raw_grace_total as u64)
        .max(grace_pitches.len() as u64)
        .min(note.duration_ticks - 1);
    let grace_durations = subdivide_duration_exact(grace_total, grace_pitches.len())?;
    let principal_duration = note.duration_ticks - grace_total;

    let mut events = Vec::with_capacity(total_parts);
    let mut cursor = note.start_tick;
    for (idx, (&pitch, dur)) in grace_pitches
        .iter()
        .zip(grace_durations.into_iter())
        .enumerate()
    {
        let ratio = if idx == 0 {
            config.velocity_accent_permille
        } else {
            config.velocity_aux_permille
        };
        let velocity = scale_velocity(note.velocity, ratio);
        events.push(build_event(
            note,
            idx,
            cursor,
            dur,
            pitch,
            velocity,
            ExpandedNoteRole::Grace,
            config,
        ));
        cursor += dur;
    }
    let principal_velocity = scale_velocity(note.velocity, PERMILLE_BASE);
    events.push(build_event(
        note,
        grace_pitches.len(),
        cursor,
        principal_duration,
        note.midi_pitch,
        principal_velocity,
        ExpandedNoteRole::Principal,
        config,
    ));
    Ok(events)
}

fn expand_acciaccatura(
    note: &ScoreNoteInput,
    grace_pitches: &[u8],
    on_beat: bool,
    steal_from_previous: bool,
    config: &OrnamentConfig,
) -> Result<(Vec<ExpandedNoteEvent>, u64), OrnamentError> {
    if grace_pitches.is_empty() {
        return Err(OrnamentError::EmptyGraceSequence);
    }
    for &pitch in grace_pitches {
        if pitch > MAX_MIDI_PITCH {
            return Err(OrnamentError::InvalidPitch { midi_pitch: pitch });
        }
    }
    let grace_count = grace_pitches.len();
    let desired_grace_total = config.acciaccatura_unit_ticks * grace_count as u64;

    if !on_beat && steal_from_previous {
        let max_prev_room = note
            .previous_gap_ticks
            .map_or(note.start_tick, |gap| gap.min(note.start_tick));
        if max_prev_room >= grace_count as u64 {
            let stolen = desired_grace_total.min(max_prev_room);
            let grace_durations = subdivide_duration_exact(stolen, grace_count)?;
            let mut events = Vec::with_capacity(grace_count + 1);
            let mut cursor = note.start_tick - stolen;
            for (idx, (&pitch, dur)) in grace_pitches
                .iter()
                .zip(grace_durations.into_iter())
                .enumerate()
            {
                let velocity = scale_velocity(note.velocity, config.velocity_aux_permille);
                events.push(build_event(
                    note,
                    idx,
                    cursor,
                    dur,
                    pitch,
                    velocity,
                    ExpandedNoteRole::Grace,
                    config,
                ));
                cursor += dur;
            }
            let principal_velocity = scale_velocity(note.velocity, config.velocity_accent_permille);
            events.push(build_event(
                note,
                grace_count,
                note.start_tick,
                note.duration_ticks,
                note.midi_pitch,
                principal_velocity,
                ExpandedNoteRole::Principal,
                config,
            ));
            return Ok((events, stolen));
        }
    }

    let total_parts = grace_count + 1;
    if note.duration_ticks < total_parts as u64 {
        return Err(OrnamentError::DurationTooShort {
            available_ticks: note.duration_ticks,
            required_ticks: total_parts as u64,
        });
    }
    let grace_total = desired_grace_total
        .min(note.duration_ticks / 3)
        .max(grace_count as u64)
        .min(note.duration_ticks - 1);
    let grace_durations = subdivide_duration_exact(grace_total, grace_count)?;
    let principal_duration = note.duration_ticks - grace_total;

    let mut events = Vec::with_capacity(total_parts);
    let mut cursor = note.start_tick;
    for (idx, (&pitch, dur)) in grace_pitches
        .iter()
        .zip(grace_durations.into_iter())
        .enumerate()
    {
        let velocity = scale_velocity(note.velocity, config.velocity_aux_permille);
        events.push(build_event(
            note,
            idx,
            cursor,
            dur,
            pitch,
            velocity,
            ExpandedNoteRole::Grace,
            config,
        ));
        cursor += dur;
    }
    let principal_velocity = scale_velocity(note.velocity, config.velocity_accent_permille);
    events.push(build_event(
        note,
        grace_count,
        cursor,
        principal_duration,
        note.midi_pitch,
        principal_velocity,
        ExpandedNoteRole::Principal,
        config,
    ));
    Ok((events, 0))
}

pub fn expand_note_ornament(
    note: &ScoreNoteInput,
    config: &OrnamentConfig,
) -> Result<(Vec<ExpandedNoteEvent>, u64), OrnamentError> {
    validate_config(config)?;
    validate_note_input(note)?;
    let Some(ornament) = &note.ornament else {
        return Ok((
            vec![build_event(
                note,
                0,
                note.start_tick,
                note.duration_ticks,
                note.midi_pitch,
                note.velocity,
                ExpandedNoteRole::Principal,
                config,
            )],
            0,
        ));
    };

    match ornament {
        OrnamentKind::Trill {
            upper_semitone_shift,
            start_on_upper,
            include_termination,
        } => Ok((
            expand_trill(
                note,
                *upper_semitone_shift,
                *start_on_upper,
                *include_termination,
                config,
            )?,
            0,
        )),
        OrnamentKind::UpperMordent {
            upper_semitone_shift,
            inverted_double,
        } => Ok((
            expand_mordent(note, 1, *upper_semitone_shift, *inverted_double, config)?,
            0,
        )),
        OrnamentKind::LowerMordent {
            lower_semitone_shift,
            inverted_double,
        } => Ok((
            expand_mordent(note, -1, *lower_semitone_shift, *inverted_double, config)?,
            0,
        )),
        OrnamentKind::Turn {
            inverted,
            delayed_after_beat,
            upper_shift,
            lower_shift,
        } => Ok((
            expand_turn(
                note,
                *inverted,
                *delayed_after_beat,
                *upper_shift,
                *lower_shift,
                config,
            )?,
            0,
        )),
        OrnamentKind::Appoggiatura {
            grace_pitches,
            steal_ratio_permille,
        } => Ok((
            expand_appoggiatura(note, grace_pitches, *steal_ratio_permille, config)?,
            0,
        )),
        OrnamentKind::Acciaccatura {
            grace_pitches,
            on_beat,
            steal_from_previous,
        } => expand_acciaccatura(note, grace_pitches, *on_beat, *steal_from_previous, config),
    }
}

pub fn expand_score_ornaments(
    notes: &[ScoreNoteInput],
    config: &OrnamentConfig,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    validate_config(config)?;
    let mut seen_ids = BTreeSet::new();
    let mut all_events = Vec::new();
    let mut ornamented_note_count = 0_usize;
    let mut total_source_ticks = 0_u64;
    let mut total_expanded_ticks = 0_u64;
    let mut grace_stolen_from_prev_ticks = 0_u64;
    let mut by_role_counts = BTreeMap::new();

    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(OrnamentError::DuplicateNoteId(note.note_id));
        }
        if note.ornament.is_some() {
            ornamented_note_count += 1;
        }
        total_source_ticks += note.duration_ticks;
        let (expanded, stolen) = expand_note_ornament(note, config)?;
        grace_stolen_from_prev_ticks += stolen;
        for event in expanded {
            total_expanded_ticks += event.duration_ticks;
            *by_role_counts.entry(event.role).or_insert(0) += 1;
            all_events.push(event);
        }
    }

    all_events.sort_by_key(|event| (event.start_tick, event.source_note_id, event.segment_index));

    let summary = OrnamentExpansionSummary {
        source_note_count: notes.len(),
        ornamented_note_count,
        expanded_event_count: all_events.len(),
        total_source_ticks,
        total_expanded_ticks,
        grace_stolen_from_prev_ticks,
        by_role_counts,
    };

    Ok(OrnamentExpansionResult {
        events: all_events,
        summary,
    })
}

#[cfg(test)]
mod tests;
