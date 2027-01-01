use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_COMPRESSION_RATIO_PERMILLE: u16 = 100;
const MAX_PERMILLE: u16 = 1000;
const MIN_CURVATURE: f64 = 1.0;
const MAX_CURVATURE: f64 = 8.0;
const MIN_VELOCITY_RAMP_DELTA: i16 = -64;
const MAX_VELOCITY_RAMP_DELTA: i16 = 64;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioDirection {
    Upward,
    Downward,
    BidirectionalOutward,
    BidirectionalInward,
    UpThenDown,
    DownThenUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossStaffScope {
    PerStaffIndependent,
    CrossStaffUnified,
    CrossStaffBidirectional {
        lower_direction: ArpeggioDirection,
        upper_direction: ArpeggioDirection,
        split_staff_index: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatAlignmentPolicy {
    OnBeat,
    BeforeBeat,
    CenteredOnBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreBeatBoundaryPolicy {
    CompressPreBeatSpan,
    ShiftToTimelineZero,
    RejectUnderflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DurationEndPolicy {
    PreserveWrittenEnd,
    PreserveWrittenDuration,
    ScaleByCompressionRatio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpreadCurve {
    Linear,
    Accelerando { curvature: f64 },
    Ritardando { curvature: f64 },
    EaseInOut { curvature: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadTimingMode {
    TotalSpreadTicks(u64),
    PerStepNominalTicks(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurationCompressionPolicy {
    pub end_policy: DurationEndPolicy,
    pub compression_ratio_permille: u16,
    pub max_spread_ratio_permille: u16,
    pub min_note_duration_ticks: u64,
    pub extend_pre_beat_to_written_end: bool,
}

impl Default for DurationCompressionPolicy {
    fn default() -> Self {
        Self {
            end_policy: DurationEndPolicy::PreserveWrittenEnd,
            compression_ratio_permille: MAX_PERMILLE,
            max_spread_ratio_permille: 750,
            min_note_duration_ticks: 15,
            extend_pre_beat_to_written_end: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioRollSpec {
    pub direction: ArpeggioDirection,
    pub cross_staff: CrossStaffScope,
    pub alignment: BeatAlignmentPolicy,
    pub pre_beat_boundary: PreBeatBoundaryPolicy,
    pub timing_mode: SpreadTimingMode,
    pub curve: SpreadCurve,
    pub duration_policy: DurationCompressionPolicy,
    pub velocity_ramp_delta: i16,
    pub skip_tied_continuations: bool,
}

impl Default for ArpeggioRollSpec {
    fn default() -> Self {
        Self {
            direction: ArpeggioDirection::Upward,
            cross_staff: CrossStaffScope::CrossStaffUnified,
            alignment: BeatAlignmentPolicy::OnBeat,
            pre_beat_boundary: PreBeatBoundaryPolicy::CompressPreBeatSpan,
            timing_mode: SpreadTimingMode::TotalSpreadTicks(60),
            curve: SpreadCurve::Linear,
            duration_policy: DurationCompressionPolicy::default(),
            velocity_ramp_delta: 0,
            skip_tied_continuations: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordNoteInput {
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub written_start_tick: u64,
    pub written_duration_ticks: u64,
    pub tied_continuation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpeggioChordInput {
    pub chord_id: u64,
    pub notes: Vec<ChordNoteInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedArpeggioNote {
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub roll_order_index: usize,
    pub staff_group_index: u8,
    pub written_start_tick: u64,
    pub written_duration_ticks: u64,
    pub performed_start_tick: u64,
    pub performed_duration_ticks: u64,
    pub onset_offset_ticks: i64,
    pub duration_clamped_to_min: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupRollAudit {
    pub staff_group_index: u8,
    pub note_count: usize,
    pub requested_spread_ticks: u64,
    pub effective_spread_ticks: u64,
    pub spread_compressed_by_duration: bool,
    pub spread_adjusted_by_zero_boundary: bool,
    pub min_duration_guard_hits: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpeggioExpansionResult {
    pub chord_id: u64,
    pub notes: Vec<ExpandedArpeggioNote>,
    pub group_audits: Vec<GroupRollAudit>,
    pub skipped_tied_note_ids: Vec<u64>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScheduledEventKind {
    NoteOff,
    NoteOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledNoteEvent {
    pub tick: u64,
    pub kind: ScheduledEventKind,
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub midi_pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpeggioRollError {
    EmptyChord {
        chord_id: u64,
    },
    DuplicateNoteId {
        chord_id: u64,
        note_id: u64,
    },
    InvalidMidiPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidMidiVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroWrittenDuration {
        note_id: u64,
    },
    MismatchedWrittenStart {
        chord_id: u64,
        expected_tick: u64,
        actual_tick: u64,
        note_id: u64,
    },
    InvalidCurvature {
        curvature_bits: u64,
    },
    InvalidCompressionRatio {
        ratio_permille: u16,
    },
    InvalidMaxSpreadRatio {
        ratio_permille: u16,
    },
    ZeroMinNoteDuration,
    InvalidVelocityRamp {
        delta: i16,
    },
    PreBeatUnderflow {
        chord_id: u64,
        written_start_tick: u64,
        required_pre_beat_ticks: u64,
    },
    TickOverflow {
        chord_id: u64,
        note_id: u64,
    },
}

impl ArpeggioRollError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyChord { chord_id } => {
                format!("和弦编号 {chord_id} 不包含任何音符，无法展开琶音")
            }
            Self::DuplicateNoteId { chord_id, note_id } => {
                format!("和弦编号 {chord_id} 存在重复音符编号 {note_id}")
            }
            Self::InvalidMidiPitch { note_id, pitch } => {
                format!("音符编号 {note_id} 的音高 {pitch} 超出有效范围 0..=127")
            }
            Self::InvalidMidiVelocity { note_id, velocity } => {
                format!("音符编号 {note_id} 的力度 {velocity} 超出有效范围 1..=127")
            }
            Self::ZeroWrittenDuration { note_id } => {
                format!("音符编号 {note_id} 的记谱时值必须大于 0")
            }
            Self::MismatchedWrittenStart {
                chord_id,
                expected_tick,
                actual_tick,
                note_id,
            } => {
                format!(
                    "和弦编号 {chord_id} 中音符 {note_id} 的记谱起音 {actual_tick} 与基准起音 {expected_tick} 不一致"
                )
            }
            Self::InvalidCurvature { curvature_bits } => {
                let value = f64::from_bits(*curvature_bits);
                format!("展音曲线曲率 {value} 非法，必须为有限实数且位于 1.0..=8.0")
            }
            Self::InvalidCompressionRatio { ratio_permille } => {
                format!("时值压缩比例千分比 {ratio_permille} 非法，有效范围为 100..=1000")
            }
            Self::InvalidMaxSpreadRatio { ratio_permille } => {
                format!("最大展音占比千分比 {ratio_permille} 非法，有效范围为 1..=1000")
            }
            Self::ZeroMinNoteDuration => String::from("最短音符保护阈值必须大于 0"),
            Self::InvalidVelocityRamp { delta } => {
                format!("琶音力度渐变增量 {delta} 超出有效范围 -64..=64")
            }
            Self::PreBeatUnderflow {
                chord_id,
                written_start_tick,
                required_pre_beat_ticks,
            } => {
                format!(
                    "和弦编号 {chord_id} 拍前起音需要提前 {required_pre_beat_ticks} 滴答，超出记谱起音 {written_start_tick} 的时间轴起点下界"
                )
            }
            Self::TickOverflow { chord_id, note_id } => {
                format!("和弦编号 {chord_id} 中音符 {note_id} 的时间轴计算发生整数溢出")
            }
        }
    }
}

impl fmt::Display for ArpeggioRollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ArpeggioRollError {}

pub fn validate_roll_spec(spec: &ArpeggioRollSpec) -> Result<(), ArpeggioRollError> {
    validate_curve(spec.curve)?;
    let dp = spec.duration_policy;
    if dp.compression_ratio_permille < MIN_COMPRESSION_RATIO_PERMILLE
        || dp.compression_ratio_permille > MAX_PERMILLE
    {
        return Err(ArpeggioRollError::InvalidCompressionRatio {
            ratio_permille: dp.compression_ratio_permille,
        });
    }
    if dp.max_spread_ratio_permille == 0 || dp.max_spread_ratio_permille > MAX_PERMILLE {
        return Err(ArpeggioRollError::InvalidMaxSpreadRatio {
            ratio_permille: dp.max_spread_ratio_permille,
        });
    }
    if dp.min_note_duration_ticks == 0 {
        return Err(ArpeggioRollError::ZeroMinNoteDuration);
    }
    if spec.velocity_ramp_delta < MIN_VELOCITY_RAMP_DELTA
        || spec.velocity_ramp_delta > MAX_VELOCITY_RAMP_DELTA
    {
        return Err(ArpeggioRollError::InvalidVelocityRamp {
            delta: spec.velocity_ramp_delta,
        });
    }
    Ok(())
}

pub fn evaluate_spread_curve(
    curve: SpreadCurve,
    normalized_position: f64,
) -> Result<f64, ArpeggioRollError> {
    validate_curve(curve)?;
    let t = normalized_position.clamp(0.0, 1.0);
    let value = match curve {
        SpreadCurve::Linear => t,
        SpreadCurve::Accelerando { curvature } => 1.0 - (1.0 - t).powf(curvature),
        SpreadCurve::Ritardando { curvature } => t.powf(curvature),
        SpreadCurve::EaseInOut { curvature } => {
            if t < 0.5 {
                0.5 * (2.0 * t).powf(curvature)
            } else {
                1.0 - 0.5 * (2.0 * (1.0 - t)).powf(curvature)
            }
        }
    };
    Ok(value.clamp(0.0, 1.0))
}

pub fn expand_arpeggio_roll(
    chord: &ArpeggioChordInput,
    spec: &ArpeggioRollSpec,
) -> Result<ArpeggioExpansionResult, ArpeggioRollError> {
    validate_roll_spec(spec)?;
    let written_start_tick = validate_chord_input(chord)?;

    let mut active_notes = Vec::with_capacity(chord.notes.len());
    let mut skipped_tied_note_ids = Vec::new();
    for note in &chord.notes {
        if spec.skip_tied_continuations && note.tied_continuation {
            skipped_tied_note_ids.push(note.note_id);
        } else {
            active_notes.push(*note);
        }
    }
    skipped_tied_note_ids.sort_unstable();

    let groups = partition_staff_groups(&active_notes, spec);
    let mut expanded_notes = Vec::new();
    let mut group_audits = Vec::with_capacity(groups.len());

    for (group_index, direction, group_notes) in groups {
        let ordered = order_group_notes(&group_notes, direction);
        let (mut notes_out, audit) = expand_single_group(
            chord.chord_id,
            group_index,
            written_start_tick,
            &ordered,
            spec,
        )?;
        expanded_notes.append(&mut notes_out);
        group_audits.push(audit);
    }

    expanded_notes.sort_by_key(|item| {
        (
            item.performed_start_tick,
            item.staff_group_index,
            item.roll_order_index,
            item.staff_index,
            item.voice_index,
            item.midi_pitch,
            item.note_id,
        )
    });

    let mut result = ArpeggioExpansionResult {
        chord_id: chord.chord_id,
        notes: expanded_notes,
        group_audits,
        skipped_tied_note_ids,
        digest_fnv1a64: 0,
    };
    result.digest_fnv1a64 = compute_expansion_digest_fnv1a64(&result);
    Ok(result)
}

pub fn expand_score_arpeggio_batch(
    chords: &[ArpeggioChordInput],
    spec: &ArpeggioRollSpec,
) -> Result<Vec<ArpeggioExpansionResult>, ArpeggioRollError> {
    validate_roll_spec(spec)?;
    let mut results = Vec::with_capacity(chords.len());
    for chord in chords {
        results.push(expand_arpeggio_roll(chord, spec)?);
    }
    Ok(results)
}

pub fn flatten_midi_events(
    result: &ArpeggioExpansionResult,
) -> Result<Vec<ScheduledNoteEvent>, ArpeggioRollError> {
    let mut events = Vec::with_capacity(result.notes.len().saturating_mul(2));
    for note in &result.notes {
        let end_tick = note
            .performed_start_tick
            .checked_add(note.performed_duration_ticks)
            .ok_or(ArpeggioRollError::TickOverflow {
                chord_id: result.chord_id,
                note_id: note.note_id,
            })?;
        events.push(ScheduledNoteEvent {
            tick: note.performed_start_tick,
            kind: ScheduledEventKind::NoteOn,
            note_id: note.note_id,
            staff_index: note.staff_index,
            voice_index: note.voice_index,
            midi_pitch: note.midi_pitch,
            velocity: note.velocity,
        });
        events.push(ScheduledNoteEvent {
            tick: end_tick,
            kind: ScheduledEventKind::NoteOff,
            note_id: note.note_id,
            staff_index: note.staff_index,
            voice_index: note.voice_index,
            midi_pitch: note.midi_pitch,
            velocity: 0,
        });
    }
    events.sort_by_key(|ev| {
        (
            ev.tick,
            ev.kind,
            ev.staff_index,
            ev.voice_index,
            ev.midi_pitch,
            ev.note_id,
        )
    });
    Ok(events)
}

pub fn compute_expansion_digest_fnv1a64(result: &ArpeggioExpansionResult) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    hash = fnv1a_u64(hash, result.chord_id);
    hash = fnv1a_u64(hash, result.notes.len() as u64);
    for note in &result.notes {
        hash = fnv1a_u64(hash, note.note_id);
        hash = fnv1a_u8(hash, note.staff_index);
        hash = fnv1a_u8(hash, note.voice_index);
        hash = fnv1a_u8(hash, note.midi_pitch);
        hash = fnv1a_u8(hash, note.velocity);
        hash = fnv1a_u64(hash, note.roll_order_index as u64);
        hash = fnv1a_u8(hash, note.staff_group_index);
        hash = fnv1a_u64(hash, note.performed_start_tick);
        hash = fnv1a_u64(hash, note.performed_duration_ticks);
        hash = fnv1a_u64(hash, note.onset_offset_ticks as u64);
        hash = fnv1a_u8(hash, u8::from(note.duration_clamped_to_min));
    }
    hash = fnv1a_u64(hash, result.skipped_tied_note_ids.len() as u64);
    for id in &result.skipped_tied_note_ids {
        hash = fnv1a_u64(hash, *id);
    }
    hash
}

fn validate_curve(curve: SpreadCurve) -> Result<(), ArpeggioRollError> {
    let curvature = match curve {
        SpreadCurve::Linear => return Ok(()),
        SpreadCurve::Accelerando { curvature }
        | SpreadCurve::Ritardando { curvature }
        | SpreadCurve::EaseInOut { curvature } => curvature,
    };
    if !curvature.is_finite() || curvature < MIN_CURVATURE || curvature > MAX_CURVATURE {
        return Err(ArpeggioRollError::InvalidCurvature {
            curvature_bits: curvature.to_bits(),
        });
    }
    Ok(())
}

fn validate_chord_input(chord: &ArpeggioChordInput) -> Result<u64, ArpeggioRollError> {
    let Some(first) = chord.notes.first() else {
        return Err(ArpeggioRollError::EmptyChord {
            chord_id: chord.chord_id,
        });
    };
    let expected_tick = first.written_start_tick;
    let mut seen_ids = BTreeSet::new();
    for note in &chord.notes {
        if !seen_ids.insert(note.note_id) {
            return Err(ArpeggioRollError::DuplicateNoteId {
                chord_id: chord.chord_id,
                note_id: note.note_id,
            });
        }
        if note.midi_pitch > MAX_MIDI_PITCH {
            return Err(ArpeggioRollError::InvalidMidiPitch {
                note_id: note.note_id,
                pitch: note.midi_pitch,
            });
        }
        if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
            return Err(ArpeggioRollError::InvalidMidiVelocity {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.written_duration_ticks == 0 {
            return Err(ArpeggioRollError::ZeroWrittenDuration {
                note_id: note.note_id,
            });
        }
        if note.written_start_tick != expected_tick {
            return Err(ArpeggioRollError::MismatchedWrittenStart {
                chord_id: chord.chord_id,
                expected_tick,
                actual_tick: note.written_start_tick,
                note_id: note.note_id,
            });
        }
        if note
            .written_start_tick
            .checked_add(note.written_duration_ticks)
            .is_none()
        {
            return Err(ArpeggioRollError::TickOverflow {
                chord_id: chord.chord_id,
                note_id: note.note_id,
            });
        }
    }
    Ok(expected_tick)
}

fn partition_staff_groups(
    notes: &[ChordNoteInput],
    spec: &ArpeggioRollSpec,
) -> Vec<(u8, ArpeggioDirection, Vec<ChordNoteInput>)> {
    if notes.is_empty() {
        return Vec::new();
    }
    match spec.cross_staff {
        CrossStaffScope::CrossStaffUnified => {
            vec![(0, spec.direction, notes.to_vec())]
        }
        CrossStaffScope::PerStaffIndependent => {
            let mut by_staff: BTreeMap<u8, Vec<ChordNoteInput>> = BTreeMap::new();
            for note in notes {
                by_staff.entry(note.staff_index).or_default().push(*note);
            }
            by_staff
                .into_iter()
                .map(|(staff, list)| (staff, spec.direction, list))
                .collect()
        }
        CrossStaffScope::CrossStaffBidirectional {
            lower_direction,
            upper_direction,
            split_staff_index,
        } => {
            let mut upper = Vec::new();
            let mut lower = Vec::new();
            for note in notes {
                if note.staff_index < split_staff_index {
                    upper.push(*note);
                } else {
                    lower.push(*note);
                }
            }
            let mut groups = Vec::new();
            if !upper.is_empty() {
                groups.push((0, upper_direction, upper));
            }
            if !lower.is_empty() {
                groups.push((1, lower_direction, lower));
            }
            groups
        }
    }
}

fn order_group_notes(
    notes: &[ChordNoteInput],
    direction: ArpeggioDirection,
) -> Vec<ChordNoteInput> {
    let mut asc = notes.to_vec();
    asc.sort_by_key(|n| {
        (
            n.midi_pitch,
            Reverse(n.staff_index),
            n.voice_index,
            n.note_id,
        )
    });

    match direction {
        ArpeggioDirection::Upward => asc,
        ArpeggioDirection::Downward => {
            let mut desc = notes.to_vec();
            desc.sort_by_key(|n| {
                (
                    Reverse(n.midi_pitch),
                    n.staff_index,
                    n.voice_index,
                    n.note_id,
                )
            });
            desc
        }
        ArpeggioDirection::BidirectionalOutward => {
            let len = asc.len();
            if len <= 2 {
                return asc;
            }
            let mut out = Vec::with_capacity(len);
            let center = (len - 1) / 2;
            out.push(asc[center]);
            let mut step = 1usize;
            while out.len() < len {
                if center + step < len {
                    out.push(asc[center + step]);
                }
                if step <= center {
                    out.push(asc[center - step]);
                }
                step += 1;
            }
            out
        }
        ArpeggioDirection::BidirectionalInward => {
            let len = asc.len();
            if len <= 2 {
                return asc;
            }
            let mut out = Vec::with_capacity(len);
            let mut left = 0usize;
            let mut right = len - 1;
            while left <= right {
                out.push(asc[left]);
                if left < right {
                    out.push(asc[right]);
                }
                left += 1;
                if right == 0 {
                    break;
                }
                right -= 1;
            }
            out
        }
        ArpeggioDirection::UpThenDown => {
            let len = asc.len();
            if len <= 1 {
                return asc;
            }
            let mut out = Vec::with_capacity(len * 2 - 1);
            out.extend_from_slice(&asc);
            for idx in (0..len - 1).rev() {
                out.push(asc[idx]);
            }
            out
        }
        ArpeggioDirection::DownThenUp => {
            let mut desc = notes.to_vec();
            desc.sort_by_key(|n| {
                (
                    Reverse(n.midi_pitch),
                    n.staff_index,
                    n.voice_index,
                    n.note_id,
                )
            });
            let len = desc.len();
            if len <= 1 {
                return desc;
            }
            let mut out = Vec::with_capacity(len * 2 - 1);
            out.extend_from_slice(&desc);
            for idx in (0..len - 1).rev() {
                out.push(desc[idx]);
            }
            out
        }
    }
}

fn expand_single_group(
    chord_id: u64,
    group_index: u8,
    written_start_tick: u64,
    ordered: &[ChordNoteInput],
    spec: &ArpeggioRollSpec,
) -> Result<(Vec<ExpandedArpeggioNote>, GroupRollAudit), ArpeggioRollError> {
    let count = ordered.len();
    if count == 0 {
        return Ok((
            Vec::new(),
            GroupRollAudit {
                staff_group_index: group_index,
                note_count: 0,
                requested_spread_ticks: 0,
                effective_spread_ticks: 0,
                spread_compressed_by_duration: false,
                spread_adjusted_by_zero_boundary: false,
                min_duration_guard_hits: 0,
            },
        ));
    }

    let requested_spread_ticks = if count <= 1 {
        0
    } else {
        match spec.timing_mode {
            SpreadTimingMode::TotalSpreadTicks(total) => total,
            SpreadTimingMode::PerStepNominalTicks(step) => step.saturating_mul((count - 1) as u64),
        }
    };

    let min_written_duration = ordered
        .iter()
        .map(|n| n.written_duration_ticks)
        .min()
        .unwrap_or(0);

    let dp = spec.duration_policy;
    let ratio_cap = ((min_written_duration as u128)
        .saturating_mul(dp.max_spread_ratio_permille as u128)
        / u128::from(MAX_PERMILLE)) as u64;

    let mut effective_spread = requested_spread_ticks.min(ratio_cap);
    if count > 1 && dp.end_policy == DurationEndPolicy::PreserveWrittenEnd {
        let max_post_beat_delay = min_written_duration.saturating_sub(dp.min_note_duration_ticks);
        let post_beat_cap = match spec.alignment {
            BeatAlignmentPolicy::OnBeat => max_post_beat_delay,
            BeatAlignmentPolicy::BeforeBeat => effective_spread,
            BeatAlignmentPolicy::CenteredOnBeat => max_post_beat_delay.saturating_mul(2),
        };
        effective_spread = effective_spread.min(post_beat_cap);
    }

    let spread_compressed_by_duration = effective_spread < requested_spread_ticks;

    let required_pre_beat = match spec.alignment {
        BeatAlignmentPolicy::OnBeat => 0,
        BeatAlignmentPolicy::BeforeBeat => effective_spread,
        BeatAlignmentPolicy::CenteredOnBeat => effective_spread / 2,
    };

    let mut spread_adjusted_by_zero_boundary = false;
    let group_start_tick = if required_pre_beat <= written_start_tick {
        written_start_tick - required_pre_beat
    } else {
        match spec.pre_beat_boundary {
            PreBeatBoundaryPolicy::RejectUnderflow => {
                return Err(ArpeggioRollError::PreBeatUnderflow {
                    chord_id,
                    written_start_tick,
                    required_pre_beat_ticks: required_pre_beat,
                });
            }
            PreBeatBoundaryPolicy::CompressPreBeatSpan => {
                spread_adjusted_by_zero_boundary = true;
                match spec.alignment {
                    BeatAlignmentPolicy::OnBeat => written_start_tick,
                    BeatAlignmentPolicy::BeforeBeat => {
                        effective_spread = written_start_tick;
                        0
                    }
                    BeatAlignmentPolicy::CenteredOnBeat => {
                        effective_spread = written_start_tick.saturating_mul(2);
                        0
                    }
                }
            }
            PreBeatBoundaryPolicy::ShiftToTimelineZero => {
                spread_adjusted_by_zero_boundary = true;
                0
            }
        }
    };

    let mut expanded = Vec::with_capacity(count);
    let mut prev_rel_offset = 0u64;
    let mut min_duration_guard_hits = 0usize;

    for (idx, note) in ordered.iter().enumerate() {
        let rel_offset = if count <= 1 || effective_spread == 0 {
            0
        } else {
            let norm = idx as f64 / (count - 1) as f64;
            let curved = evaluate_spread_curve(spec.curve, norm)?;
            let scaled = (curved * effective_spread as f64).round();
            let candidate = if scaled <= 0.0 {
                0
            } else {
                (scaled as u64).min(effective_spread)
            };
            let monotonic = candidate.max(prev_rel_offset);
            prev_rel_offset = monotonic;
            monotonic
        };

        let performed_start_tick =
            group_start_tick
                .checked_add(rel_offset)
                .ok_or(ArpeggioRollError::TickOverflow {
                    chord_id,
                    note_id: note.note_id,
                })?;

        let onset_offset_ticks = compute_signed_offset(
            chord_id,
            note.note_id,
            performed_start_tick,
            note.written_start_tick,
        )?;

        let written_end = note
            .written_start_tick
            .checked_add(note.written_duration_ticks)
            .ok_or(ArpeggioRollError::TickOverflow {
                chord_id,
                note_id: note.note_id,
            })?;

        let raw_duration = match dp.end_policy {
            DurationEndPolicy::PreserveWrittenEnd => {
                if performed_start_tick < note.written_start_tick
                    && !dp.extend_pre_beat_to_written_end
                {
                    note.written_duration_ticks
                } else {
                    written_end.saturating_sub(performed_start_tick)
                }
            }
            DurationEndPolicy::PreserveWrittenDuration => note.written_duration_ticks,
            DurationEndPolicy::ScaleByCompressionRatio => {
                ((note.written_duration_ticks as u128)
                    .saturating_mul(dp.compression_ratio_permille as u128)
                    / u128::from(MAX_PERMILLE)) as u64
            }
        };

        let (performed_duration_ticks, duration_clamped_to_min) =
            if raw_duration < dp.min_note_duration_ticks {
                min_duration_guard_hits += 1;
                (dp.min_note_duration_ticks, true)
            } else {
                (raw_duration, false)
            };

        if performed_start_tick
            .checked_add(performed_duration_ticks)
            .is_none()
        {
            return Err(ArpeggioRollError::TickOverflow {
                chord_id,
                note_id: note.note_id,
            });
        }

        let velocity = apply_velocity_ramp(note.velocity, idx, count, spec.velocity_ramp_delta);

        expanded.push(ExpandedArpeggioNote {
            note_id: note.note_id,
            staff_index: note.staff_index,
            voice_index: note.voice_index,
            midi_pitch: note.midi_pitch,
            velocity,
            roll_order_index: idx,
            staff_group_index: group_index,
            written_start_tick: note.written_start_tick,
            written_duration_ticks: note.written_duration_ticks,
            performed_start_tick,
            performed_duration_ticks,
            onset_offset_ticks,
            duration_clamped_to_min,
        });
    }

    let audit = GroupRollAudit {
        staff_group_index: group_index,
        note_count: count,
        requested_spread_ticks,
        effective_spread_ticks: effective_spread,
        spread_compressed_by_duration,
        spread_adjusted_by_zero_boundary,
        min_duration_guard_hits,
    };

    Ok((expanded, audit))
}

fn compute_signed_offset(
    chord_id: u64,
    note_id: u64,
    performed_start: u64,
    written_start: u64,
) -> Result<i64, ArpeggioRollError> {
    if performed_start >= written_start {
        let diff = performed_start - written_start;
        i64::try_from(diff).map_err(|_| ArpeggioRollError::TickOverflow { chord_id, note_id })
    } else {
        let diff = written_start - performed_start;
        let positive = i64::try_from(diff)
            .map_err(|_| ArpeggioRollError::TickOverflow { chord_id, note_id })?;
        positive
            .checked_neg()
            .ok_or(ArpeggioRollError::TickOverflow { chord_id, note_id })
    }
}

fn apply_velocity_ramp(base_velocity: u8, index: usize, count: usize, delta: i16) -> u8 {
    if count <= 1 || delta == 0 {
        return base_velocity;
    }
    let numerator = i64::from(delta) * (index as i64);
    let denom = (count - 1) as i64;
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    let adjusted = i64::from(base_velocity) + rounded;
    adjusted.clamp(i64::from(MIN_MIDI_VELOCITY), i64::from(MAX_MIDI_VELOCITY)) as u8
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME_64)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_u8(hash, byte);
    }
    hash
}

#[cfg(test)]
mod tests;
