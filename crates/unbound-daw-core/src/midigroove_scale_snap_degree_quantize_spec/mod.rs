use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MIDI_NOTE_MAX: u8 = 127;
const SEMITONES_PER_OCTAVE: u8 = 12;
const MAX_PITCH_CLASS: u8 = 11;
const MAX_CUSTOM_MASK: u16 = 0x0FFF;

const MAJOR_INTERVALS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARMONIC_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];
const MELODIC_MINOR_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 9, 11];
const DORIAN_INTERVALS: [u8; 7] = [0, 2, 3, 5, 7, 9, 10];
const PHRYGIAN_INTERVALS: [u8; 7] = [0, 1, 3, 5, 7, 8, 10];
const LYDIAN_INTERVALS: [u8; 7] = [0, 2, 4, 6, 7, 9, 11];
const MIXOLYDIAN_INTERVALS: [u8; 7] = [0, 2, 4, 5, 7, 9, 10];
const LOCRIAN_INTERVALS: [u8; 7] = [0, 1, 3, 5, 6, 8, 10];
const PENTATONIC_MAJOR_INTERVALS: [u8; 5] = [0, 2, 4, 7, 9];
const PENTATONIC_MINOR_INTERVALS: [u8; 5] = [0, 3, 5, 7, 10];
const BLUES_INTERVALS: [u8; 6] = [0, 3, 5, 6, 7, 10];
const WHOLE_TONE_INTERVALS: [u8; 6] = [0, 2, 4, 6, 8, 10];
const CHROMATIC_INTERVALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleSnapError {
    InvalidMidiNote {
        note: u8,
    },
    InvalidPitchClass {
        pitch_class: u8,
    },
    EmptyScaleMask,
    InvalidScaleMask {
        mask: u16,
    },
    InvalidChordMask {
        mask: u16,
    },
    DegreeOutOfRange {
        degree: i32,
        degree_count: usize,
    },
    InvalidNoteRange {
        min_note: u8,
        max_note: u8,
    },
    NoAllowedPitchInRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidAvoidDistance {
        semitones: u8,
    },
    UnsortedSegments {
        index: usize,
    },
    InvalidSegmentSpan {
        index: usize,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSegmentMask {
        index: usize,
        mask: u16,
    },
}

impl Display for ScaleSnapError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高超出合法范围 0..=127：{}", note)
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音级超出合法范围 0..=11：{}", pitch_class)
            }
            Self::EmptyScaleMask => write!(f, "音阶掩码不能为空"),
            Self::InvalidScaleMask { mask } => {
                write!(f, "音阶掩码超出 12 位范围 0x001..=0xFFF：{:#X}", mask)
            }
            Self::InvalidChordMask { mask } => {
                write!(f, "和弦掩码超出 12 位范围 0x001..=0xFFF：{:#X}", mask)
            }
            Self::DegreeOutOfRange {
                degree,
                degree_count,
            } => write!(
                f,
                "调式度数 {} 超出当前音阶可用度数范围（共 {} 级）",
                degree, degree_count
            ),
            Self::InvalidNoteRange { min_note, max_note } => {
                write!(f, "音高范围无效：下界 {} 大于上界 {}", min_note, max_note)
            }
            Self::NoAllowedPitchInRange { min_note, max_note } => {
                write!(f, "音高范围 {}..={} 内不存在合法音阶音", min_note, max_note)
            }
            Self::InvalidAvoidDistance { semitones } => {
                write!(f, "和弦避让最大半音偏移 {} 超过允许上限 6", semitones)
            }
            Self::UnsortedSegments { index } => {
                write!(f, "和弦轨分段在索引 {} 处未按时间升序排列或存在重叠", index)
            }
            Self::InvalidSegmentSpan {
                index,
                start_tick,
                end_tick,
            } => write!(
                f,
                "和弦轨分段索引 {} 时间跨度无效：起始 {} 不小于结束 {}",
                index, start_tick, end_tick
            ),
            Self::InvalidSegmentMask { index, mask } => {
                write!(f, "和弦轨分段索引 {} 掩码非法：{:#X}", index, mask)
            }
        }
    }
}

impl Error for ScaleSnapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    WholeTone,
    Chromatic,
    Custom(u16),
}

impl ScaleMode {
    pub fn relative_intervals(self) -> Result<Vec<u8>, ScaleSnapError> {
        let intervals = match self {
            Self::Major => MAJOR_INTERVALS.to_vec(),
            Self::NaturalMinor => NATURAL_MINOR_INTERVALS.to_vec(),
            Self::HarmonicMinor => HARMONIC_MINOR_INTERVALS.to_vec(),
            Self::MelodicMinor => MELODIC_MINOR_INTERVALS.to_vec(),
            Self::Dorian => DORIAN_INTERVALS.to_vec(),
            Self::Phrygian => PHRYGIAN_INTERVALS.to_vec(),
            Self::Lydian => LYDIAN_INTERVALS.to_vec(),
            Self::Mixolydian => MIXOLYDIAN_INTERVALS.to_vec(),
            Self::Locrian => LOCRIAN_INTERVALS.to_vec(),
            Self::PentatonicMajor => PENTATONIC_MAJOR_INTERVALS.to_vec(),
            Self::PentatonicMinor => PENTATONIC_MINOR_INTERVALS.to_vec(),
            Self::Blues => BLUES_INTERVALS.to_vec(),
            Self::WholeTone => WHOLE_TONE_INTERVALS.to_vec(),
            Self::Chromatic => CHROMATIC_INTERVALS.to_vec(),
            Self::Custom(mask) => {
                if mask == 0 {
                    return Err(ScaleSnapError::EmptyScaleMask);
                }
                if mask > MAX_CUSTOM_MASK {
                    return Err(ScaleSnapError::InvalidScaleMask { mask });
                }
                let mut result = Vec::new();
                let mut pc = 0_u8;
                while pc < SEMITONES_PER_OCTAVE {
                    if (mask & (1_u16 << pc)) != 0 {
                        result.push(pc);
                    }
                    pc += 1;
                }
                result
            }
        };
        Ok(intervals)
    }

    pub fn pitch_class_mask(self, root_pc: u8) -> Result<u16, ScaleSnapError> {
        validate_pitch_class(root_pc)?;
        let intervals = self.relative_intervals()?;
        let mut mask = 0_u16;
        for interval in intervals {
            let pc = (root_pc + interval) % SEMITONES_PER_OCTAVE;
            mask |= 1_u16 << pc;
        }
        Ok(mask)
    }

    pub fn degree_count(self) -> Result<usize, ScaleSnapError> {
        Ok(self.relative_intervals()?.len())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::Chromatic => "半音音阶",
            Self::Custom(_) => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemitoneWrapPolicy {
    Clamp,
    FoldOctave,
    Reflect,
    NearestInRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieBreaker {
    PreferLower,
    PreferHigher,
    PreferRootCloser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    Nearest,
    Up,
    Down,
    FoldInScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordAvoidPolicy {
    pub enabled: bool,
    pub avoid_minor_second: bool,
    pub avoid_major_seventh: bool,
    pub prefer_chord_tones: bool,
    pub max_avoid_shift: u8,
}

impl Default for ChordAvoidPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            avoid_minor_second: true,
            avoid_major_seventh: true,
            prefer_chord_tones: false,
            max_avoid_shift: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapConfig {
    pub root_pc: u8,
    pub mode: ScaleMode,
    pub wrap_policy: SemitoneWrapPolicy,
    pub tie_breaker: TieBreaker,
    pub min_note: u8,
    pub max_note: u8,
    pub avoid_policy: ChordAvoidPolicy,
}

impl ScaleSnapConfig {
    pub fn validate(&self) -> Result<u16, ScaleSnapError> {
        validate_pitch_class(self.root_pc)?;
        validate_note_range(self.min_note, self.max_note)?;
        if self.avoid_policy.max_avoid_shift > 6 {
            return Err(ScaleSnapError::InvalidAvoidDistance {
                semitones: self.avoid_policy.max_avoid_shift,
            });
        }
        self.mode.pitch_class_mask(self.root_pc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DegreeMappingResult {
    pub midi_note: u8,
    pub degree_index: u8,
    pub octave: i8,
    pub pitch_class: u8,
    pub accidental_semitones: i8,
    pub in_scale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapDecision {
    pub original_note: u8,
    pub snapped_note: u8,
    pub shift_semitones: i8,
    pub wrapped: bool,
    pub avoided_clash: bool,
    pub reason_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordAvoidEvaluation {
    pub candidate_note: u8,
    pub clashes_with_chord: bool,
    pub clash_interval: Option<u8>,
    pub is_chord_tone: bool,
    pub penalty: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordScaleSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub mode: ScaleMode,
    pub chord_mask: u16,
    pub bass_pc: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEventSpec {
    pub note_id: u64,
    pub start_tick: u64,
    pub midi_note: u8,
    pub preserve_sustained: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchQuantizeReport {
    pub decisions: BTreeMap<u64, SnapDecision>,
    pub moved_count: usize,
    pub wrapped_count: usize,
    pub avoided_count: usize,
    pub untouched_count: usize,
    pub max_abs_shift: u8,
}

fn validate_midi_note(note: u8) -> Result<(), ScaleSnapError> {
    if note > MIDI_NOTE_MAX {
        return Err(ScaleSnapError::InvalidMidiNote { note });
    }
    Ok(())
}

fn validate_pitch_class(pitch_class: u8) -> Result<(), ScaleSnapError> {
    if pitch_class > MAX_PITCH_CLASS {
        return Err(ScaleSnapError::InvalidPitchClass { pitch_class });
    }
    Ok(())
}

fn validate_note_range(min_note: u8, max_note: u8) -> Result<(), ScaleSnapError> {
    validate_midi_note(min_note)?;
    validate_midi_note(max_note)?;
    if min_note > max_note {
        return Err(ScaleSnapError::InvalidNoteRange { min_note, max_note });
    }
    Ok(())
}

fn validate_chord_mask(mask: u16) -> Result<(), ScaleSnapError> {
    if mask == 0 || mask > MAX_CUSTOM_MASK {
        return Err(ScaleSnapError::InvalidChordMask { mask });
    }
    Ok(())
}

fn circular_pc_distance(a: u8, b: u8) -> u8 {
    let diff = a.abs_diff(b);
    diff.min(SEMITONES_PER_OCTAVE - diff)
}

fn find_nearest_interval_index(
    rel_pc: u8,
    intervals: &[u8],
    tie_breaker: TieBreaker,
    root_pc: u8,
) -> (usize, i8) {
    let mut best_idx = 0_usize;
    let mut best_dist = SEMITONES_PER_OCTAVE;
    let mut best_diff = 0_i8;
    let mut best_root_dist = SEMITONES_PER_OCTAVE;

    for (idx, interval) in intervals.iter().enumerate() {
        let diff_signed = i16::from(rel_pc) - i16::from(*interval);
        let wrapped_diff = if diff_signed > 6 {
            diff_signed - 12
        } else if diff_signed < -6 {
            diff_signed + 12
        } else {
            diff_signed
        };
        let dist = wrapped_diff.unsigned_abs() as u8;
        let candidate_pc = (root_pc + *interval) % SEMITONES_PER_OCTAVE;
        let root_dist = circular_pc_distance(candidate_pc, root_pc);

        let replace = if dist < best_dist {
            true
        } else if dist == best_dist {
            match tie_breaker {
                TieBreaker::PreferLower => wrapped_diff > i16::from(best_diff),
                TieBreaker::PreferHigher => wrapped_diff < i16::from(best_diff),
                TieBreaker::PreferRootCloser => root_dist < best_root_dist,
            }
        } else {
            false
        };

        if replace {
            best_idx = idx;
            best_dist = dist;
            best_diff = wrapped_diff as i8;
            best_root_dist = root_dist;
        }
    }

    (best_idx, best_diff)
}

pub fn map_note_to_degree(
    note: u8,
    root_pc: u8,
    mode: ScaleMode,
) -> Result<DegreeMappingResult, ScaleSnapError> {
    validate_midi_note(note)?;
    validate_pitch_class(root_pc)?;
    let intervals = mode.relative_intervals()?;
    let pc = note % SEMITONES_PER_OCTAVE;
    let rel_pc = (pc + SEMITONES_PER_OCTAVE - root_pc) % SEMITONES_PER_OCTAVE;
    let octave = (note / SEMITONES_PER_OCTAVE) as i8 - 1;

    if let Some((idx, _)) = intervals.iter().enumerate().find(|(_, v)| **v == rel_pc) {
        return Ok(DegreeMappingResult {
            midi_note: note,
            degree_index: idx as u8,
            octave,
            pitch_class: pc,
            accidental_semitones: 0,
            in_scale: true,
        });
    }

    let (idx, accidental) =
        find_nearest_interval_index(rel_pc, &intervals, TieBreaker::PreferLower, root_pc);
    Ok(DegreeMappingResult {
        midi_note: note,
        degree_index: idx as u8,
        octave,
        pitch_class: pc,
        accidental_semitones: accidental,
        in_scale: false,
    })
}

pub fn degree_to_midi_note(
    root_pc: u8,
    mode: ScaleMode,
    base_octave: i8,
    degree: i32,
) -> Result<u8, ScaleSnapError> {
    validate_pitch_class(root_pc)?;
    let intervals = mode.relative_intervals()?;
    let degree_count = intervals.len() as i32;
    if degree_count == 0 {
        return Err(ScaleSnapError::EmptyScaleMask);
    }
    let octave_shift = degree.div_euclid(degree_count);
    let degree_idx = degree.rem_euclid(degree_count) as usize;
    let interval = i32::from(intervals[degree_idx]);
    let raw_midi = (i32::from(base_octave) + 1 + octave_shift) * i32::from(SEMITONES_PER_OCTAVE)
        + i32::from(root_pc)
        + interval;

    if raw_midi < 0 || raw_midi > i32::from(MIDI_NOTE_MAX) {
        return Err(ScaleSnapError::DegreeOutOfRange {
            degree,
            degree_count: intervals.len(),
        });
    }
    Ok(raw_midi as u8)
}

pub fn build_degree_lookup_table(
    root_pc: u8,
    mode: ScaleMode,
) -> Result<BTreeMap<u8, u8>, ScaleSnapError> {
    validate_pitch_class(root_pc)?;
    let intervals = mode.relative_intervals()?;
    let mut table = BTreeMap::new();
    let mut pc = 0_u8;
    while pc < SEMITONES_PER_OCTAVE {
        let rel_pc = (pc + SEMITONES_PER_OCTAVE - root_pc) % SEMITONES_PER_OCTAVE;
        let (idx, _) =
            find_nearest_interval_index(rel_pc, &intervals, TieBreaker::PreferLower, root_pc);
        table.insert(pc, idx as u8);
        pc += 1;
    }
    Ok(table)
}

pub fn apply_semitone_wrap(
    raw_note: i32,
    policy: SemitoneWrapPolicy,
    min_note: u8,
    max_note: u8,
) -> Result<(u8, bool), ScaleSnapError> {
    validate_note_range(min_note, max_note)?;
    let lo = i32::from(min_note);
    let hi = i32::from(max_note);
    if raw_note >= lo && raw_note <= hi {
        return Ok((raw_note as u8, false));
    }

    let wrapped = match policy {
        SemitoneWrapPolicy::Clamp => raw_note.clamp(lo, hi),
        SemitoneWrapPolicy::FoldOctave => {
            let mut val = raw_note;
            while val < lo {
                val += i32::from(SEMITONES_PER_OCTAVE);
            }
            while val > hi {
                val -= i32::from(SEMITONES_PER_OCTAVE);
            }
            val.clamp(lo, hi)
        }
        SemitoneWrapPolicy::Reflect => {
            let span = hi - lo;
            if span == 0 {
                lo
            } else {
                let period = span * 2;
                let offset = (raw_note - lo).rem_euclid(period);
                if offset <= span {
                    lo + offset
                } else {
                    hi - (offset - span)
                }
            }
        }
        SemitoneWrapPolicy::NearestInRange => {
            if raw_note < lo {
                lo
            } else {
                hi
            }
        }
    };

    Ok((wrapped as u8, true))
}

pub fn transpose_by_degree(
    note: u8,
    root_pc: u8,
    mode: ScaleMode,
    delta_degrees: i32,
    wrap: SemitoneWrapPolicy,
    min_note: u8,
    max_note: u8,
) -> Result<u8, ScaleSnapError> {
    validate_note_range(min_note, max_note)?;
    let mapping = map_note_to_degree(note, root_pc, mode)?;
    let intervals = mode.relative_intervals()?;
    let degree_count = intervals.len() as i32;
    let abs_degree =
        (i32::from(mapping.octave) + 1) * degree_count + i32::from(mapping.degree_index);
    let target_degree = abs_degree + delta_degrees;
    let target_oct_shift = target_degree.div_euclid(degree_count);
    let target_idx = target_degree.rem_euclid(degree_count) as usize;
    let raw_midi = target_oct_shift * i32::from(SEMITONES_PER_OCTAVE)
        + i32::from(root_pc)
        + i32::from(intervals[target_idx]);
    let (wrapped, _) = apply_semitone_wrap(raw_midi, wrap, min_note, max_note)?;
    Ok(wrapped)
}

pub fn extract_pitch_class_set(notes: &[u8]) -> Result<BTreeSet<u8>, ScaleSnapError> {
    let mut set = BTreeSet::new();
    for note in notes {
        validate_midi_note(*note)?;
        set.insert(*note % SEMITONES_PER_OCTAVE);
    }
    Ok(set)
}

pub fn notes_to_pitch_class_mask(notes: &[u8]) -> Result<u16, ScaleSnapError> {
    let set = extract_pitch_class_set(notes)?;
    let mut mask = 0_u16;
    for pc in set {
        mask |= 1_u16 << pc;
    }
    Ok(mask)
}

pub fn evaluate_chord_avoidance(
    note: u8,
    chord_mask: u16,
    policy: &ChordAvoidPolicy,
) -> Result<ChordAvoidEvaluation, ScaleSnapError> {
    validate_midi_note(note)?;
    validate_chord_mask(chord_mask)?;
    let pc = note % SEMITONES_PER_OCTAVE;
    let is_chord_tone = (chord_mask & (1_u16 << pc)) != 0;

    if !policy.enabled || is_chord_tone {
        return Ok(ChordAvoidEvaluation {
            candidate_note: note,
            clashes_with_chord: false,
            clash_interval: None,
            is_chord_tone,
            penalty: if policy.prefer_chord_tones && !is_chord_tone {
                10
            } else {
                0
            },
        });
    }

    let mut clash_interval = None;
    let mut penalty = 0_u32;
    let mut chord_pc = 0_u8;
    while chord_pc < SEMITONES_PER_OCTAVE {
        if (chord_mask & (1_u16 << chord_pc)) != 0 {
            let interval_up = (pc + SEMITONES_PER_OCTAVE - chord_pc) % SEMITONES_PER_OCTAVE;
            if policy.avoid_minor_second && interval_up == 1 {
                clash_interval = Some(1);
                penalty += 100;
            } else if policy.avoid_major_seventh && interval_up == 11 {
                if clash_interval.is_none() {
                    clash_interval = Some(11);
                }
                penalty += 60;
            }
        }
        chord_pc += 1;
    }

    if policy.prefer_chord_tones {
        penalty += 10;
    }

    Ok(ChordAvoidEvaluation {
        candidate_note: note,
        clashes_with_chord: clash_interval.is_some(),
        clash_interval,
        is_chord_tone,
        penalty,
    })
}

fn collect_allowed_notes(
    scale_mask: u16,
    min_note: u8,
    max_note: u8,
) -> Result<Vec<u8>, ScaleSnapError> {
    let mut allowed = Vec::new();
    let mut note = min_note;
    loop {
        let pc = note % SEMITONES_PER_OCTAVE;
        if (scale_mask & (1_u16 << pc)) != 0 {
            allowed.push(note);
        }
        if note == max_note {
            break;
        }
        note += 1;
    }
    if allowed.is_empty() {
        return Err(ScaleSnapError::NoAllowedPitchInRange { min_note, max_note });
    }
    Ok(allowed)
}

fn pick_best_candidate(
    origin: u8,
    root_pc: u8,
    allowed: &[u8],
    direction: SnapDirection,
    tie_breaker: TieBreaker,
    chord_mask: Option<u16>,
    avoid_policy: &ChordAvoidPolicy,
) -> Result<(u8, bool, &'static str), ScaleSnapError> {
    let mut filtered = Vec::new();
    match direction {
        SnapDirection::Nearest | SnapDirection::FoldInScale => {
            for note in allowed {
                filtered.push(*note);
            }
        }
        SnapDirection::Up => {
            for note in allowed {
                if *note >= origin {
                    filtered.push(*note);
                }
            }
            if filtered.is_empty() {
                filtered.push(allowed[allowed.len() - 1]);
            }
        }
        SnapDirection::Down => {
            for note in allowed {
                if *note <= origin {
                    filtered.push(*note);
                }
            }
            if filtered.is_empty() {
                filtered.push(allowed[0]);
            }
        }
    }

    let mut best_note = filtered[0];
    let mut best_score = u32::MAX;
    let mut best_dist = u8::MAX;
    let mut best_root_dist = SEMITONES_PER_OCTAVE;
    let mut avoided = false;

    for candidate in &filtered {
        let dist = candidate.abs_diff(origin);
        let cand_pc = *candidate % SEMITONES_PER_OCTAVE;
        let root_dist = circular_pc_distance(cand_pc, root_pc);
        let avoid_penalty = match chord_mask {
            Some(mask)
                if avoid_policy.enabled
                    && dist <= avoid_policy.max_avoid_shift.saturating_add(2) =>
            {
                let eval = evaluate_chord_avoidance(*candidate, mask, avoid_policy)?;
                eval.penalty
            }
            _ => 0,
        };
        let score = u32::from(dist) * 10 + avoid_penalty;

        let replace = if score < best_score {
            true
        } else if score == best_score {
            if dist < best_dist {
                true
            } else if dist == best_dist {
                match tie_breaker {
                    TieBreaker::PreferLower => *candidate < best_note,
                    TieBreaker::PreferHigher => *candidate > best_note,
                    TieBreaker::PreferRootCloser => root_dist < best_root_dist,
                }
            } else {
                false
            }
        } else {
            false
        };

        if replace {
            best_note = *candidate;
            best_score = score;
            best_dist = dist;
            best_root_dist = root_dist;
        }
    }

    let reason = if let Some(mask) = chord_mask {
        if avoid_policy.enabled {
            let origin_eval = evaluate_chord_avoidance(origin, mask, avoid_policy)?;
            if origin_eval.clashes_with_chord && best_note != origin {
                avoided = true;
                "触发和弦冲突避让并吸附至安全音阶音"
            } else if best_note == origin {
                "已在音阶内且无和弦冲突"
            } else {
                "按音阶吸附策略对齐最近合法音高"
            }
        } else if best_note == origin {
            "已在音阶内保持不变"
        } else {
            "按音阶吸附策略对齐最近合法音高"
        }
    } else if best_note == origin {
        "已在音阶内保持不变"
    } else {
        "按音阶吸附策略对齐最近合法音高"
    };

    Ok((best_note, avoided, reason))
}

pub fn snap_note_to_scale(
    note: u8,
    config: &ScaleSnapConfig,
    direction: SnapDirection,
    chord_mask: Option<u16>,
) -> Result<SnapDecision, ScaleSnapError> {
    validate_midi_note(note)?;
    let scale_mask = config.validate()?;
    if let Some(mask) = chord_mask {
        validate_chord_mask(mask)?;
    }

    let (ranged_note, wrapped) = match direction {
        SnapDirection::FoldInScale => apply_semitone_wrap(
            i32::from(note),
            SemitoneWrapPolicy::FoldOctave,
            config.min_note,
            config.max_note,
        )?,
        _ => apply_semitone_wrap(
            i32::from(note),
            config.wrap_policy,
            config.min_note,
            config.max_note,
        )?,
    };

    let allowed = collect_allowed_notes(scale_mask, config.min_note, config.max_note)?;
    let (snapped_note, avoided_clash, reason_zh) = pick_best_candidate(
        ranged_note,
        config.root_pc,
        &allowed,
        direction,
        config.tie_breaker,
        chord_mask,
        &config.avoid_policy,
    )?;

    let shift_semitones = (i16::from(snapped_note) - i16::from(note)) as i8;
    let final_reason = if wrapped && !avoided_clash {
        "超出目标音域触发半音折返并吸附至音阶"
    } else {
        reason_zh
    };

    Ok(SnapDecision {
        original_note: note,
        snapped_note,
        shift_semitones,
        wrapped,
        avoided_clash,
        reason_zh: final_reason,
    })
}

pub fn validate_segments(segments: &[ChordScaleSegment]) -> Result<(), ScaleSnapError> {
    let mut prev_end = 0_u64;
    for (idx, seg) in segments.iter().enumerate() {
        if seg.start_tick >= seg.end_tick {
            return Err(ScaleSnapError::InvalidSegmentSpan {
                index: idx,
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        if idx > 0 && seg.start_tick < prev_end {
            return Err(ScaleSnapError::UnsortedSegments { index: idx });
        }
        validate_pitch_class(seg.root_pc)?;
        validate_pitch_class(seg.bass_pc)?;
        seg.mode.pitch_class_mask(seg.root_pc)?;
        if seg.chord_mask == 0 || seg.chord_mask > MAX_CUSTOM_MASK {
            return Err(ScaleSnapError::InvalidSegmentMask {
                index: idx,
                mask: seg.chord_mask,
            });
        }
        prev_end = seg.end_tick;
    }
    Ok(())
}

pub fn lookup_segment_at_tick(
    segments: &[ChordScaleSegment],
    tick: u64,
) -> Option<&ChordScaleSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn quantize_notes_against_segments(
    notes: &[NoteEventSpec],
    segments: &[ChordScaleSegment],
    wrap_policy: SemitoneWrapPolicy,
    tie_breaker: TieBreaker,
    direction: SnapDirection,
    avoid_policy: &ChordAvoidPolicy,
    min_note: u8,
    max_note: u8,
) -> Result<BatchQuantizeReport, ScaleSnapError> {
    validate_note_range(min_note, max_note)?;
    validate_segments(segments)?;
    if avoid_policy.max_avoid_shift > 6 {
        return Err(ScaleSnapError::InvalidAvoidDistance {
            semitones: avoid_policy.max_avoid_shift,
        });
    }

    let mut decisions = BTreeMap::new();
    let mut moved_count = 0_usize;
    let mut wrapped_count = 0_usize;
    let mut avoided_count = 0_usize;
    let mut untouched_count = 0_usize;
    let mut max_abs_shift = 0_u8;

    for ev in notes {
        validate_midi_note(ev.midi_note)?;
        let decision = match lookup_segment_at_tick(segments, ev.start_tick) {
            Some(seg) => {
                if ev.preserve_sustained && ev.start_tick > seg.start_tick {
                    let scale_mask = seg.mode.pitch_class_mask(seg.root_pc)?;
                    let pc = ev.midi_note % SEMITONES_PER_OCTAVE;
                    if (scale_mask & (1_u16 << pc)) != 0 {
                        SnapDecision {
                            original_note: ev.midi_note,
                            snapped_note: ev.midi_note,
                            shift_semitones: 0,
                            wrapped: false,
                            avoided_clash: false,
                            reason_zh: "跨段延音已在当前音阶内保持不变",
                        }
                    } else {
                        let cfg = ScaleSnapConfig {
                            root_pc: seg.root_pc,
                            mode: seg.mode,
                            wrap_policy,
                            tie_breaker,
                            min_note,
                            max_note,
                            avoid_policy: *avoid_policy,
                        };
                        snap_note_to_scale(ev.midi_note, &cfg, direction, Some(seg.chord_mask))?
                    }
                } else {
                    let cfg = ScaleSnapConfig {
                        root_pc: seg.root_pc,
                        mode: seg.mode,
                        wrap_policy,
                        tie_breaker,
                        min_note,
                        max_note,
                        avoid_policy: *avoid_policy,
                    };
                    snap_note_to_scale(ev.midi_note, &cfg, direction, Some(seg.chord_mask))?
                }
            }
            None => SnapDecision {
                original_note: ev.midi_note,
                snapped_note: ev.midi_note,
                shift_semitones: 0,
                wrapped: false,
                avoided_clash: false,
                reason_zh: "当前时间点无和弦轨分段，保持原音高",
            },
        };

        if decision.shift_semitones != 0 {
            moved_count += 1;
            let abs_shift = decision.shift_semitones.unsigned_abs();
            if abs_shift > max_abs_shift {
                max_abs_shift = abs_shift;
            }
        } else {
            untouched_count += 1;
        }
        if decision.wrapped {
            wrapped_count += 1;
        }
        if decision.avoided_clash {
            avoided_count += 1;
        }
        decisions.insert(ev.note_id, decision);
    }

    Ok(BatchQuantizeReport {
        decisions,
        moved_count,
        wrapped_count,
        avoided_count,
        untouched_count,
        max_abs_shift,
    })
}

#[cfg(test)]
mod tests;
