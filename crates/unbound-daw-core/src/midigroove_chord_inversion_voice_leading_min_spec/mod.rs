use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_NOTE: u8 = 0;
const MAX_MIDI_NOTE: u8 = 127;
const PITCH_CLASS_COUNT: u8 = 12;
const MIN_VOICES: usize = 2;
const MAX_VOICES: usize = 8;
const MAX_PROGRESSION_LEN: usize = 64;
const MAX_OCTAVES_PER_VOICE_PC: usize = 3;
const MAX_CANDIDATES_PER_INVERSION: usize = 64;
const MAX_DP_FRONTIER: usize = 24;
const DEFAULT_PARALLEL_FIFTH_PENALTY: u32 = 4;
const DEFAULT_PARALLEL_OCTAVE_PENALTY: u32 = 6;
const DEFAULT_VOICE_CROSSING_PENALTY: u32 = 8;
const DEFAULT_MAX_LEAP_SEMITONES: u32 = 12;
const DEFAULT_LARGE_LEAP_PENALTY: u32 = 3;
const DEFAULT_OUT_OF_RANGE_PENALTY: u32 = 20;
const DEFAULT_TRITONE_PENALTY: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceLeadingError {
    EmptyVoiceSet,
    TooFewVoices { count: usize, min: usize },
    TooManyVoices { count: usize, max: usize },
    VoiceCountMismatch { from_count: usize, to_count: usize },
    InvalidMidiNote { note: u8 },
    InvalidPitchClass { pc: u8 },
    EmptyPitchClassSet,
    InvalidRange { low: u8, high: u8 },
    InvalidBassPitchClass { bass_pc: u8 },
    UnsortedSourceChord,
    InvalidInversionIndex { inversion: usize, chord_size: usize },
    EmptyProgression,
    ProgressionTooLong { count: usize, max: usize },
    InconsistentRangeCount { required: usize, actual: usize },
    NoFeasibleVoicing,
}

impl fmt::Display for VoiceLeadingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVoiceSet => write!(f, "声部列表不能为空"),
            Self::TooFewVoices { count, min } => {
                write!(f, "声部数量过少：{count}，至少需要 {min} 个声部")
            }
            Self::TooManyVoices { count, max } => {
                write!(f, "声部数量过多：{count}，最多允许 {max} 个声部")
            }
            Self::VoiceCountMismatch {
                from_count,
                to_count,
            } => write!(
                f,
                "前后和弦声部数量不一致：源和弦 {from_count}，目标和弦 {to_count}"
            ),
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高超出合法范围 0..=127：{note}")
            }
            Self::InvalidPitchClass { pc } => {
                write!(f, "音级超出合法范围 0..=11：{pc}")
            }
            Self::EmptyPitchClassSet => write!(f, "目标和弦音级集合不能为空"),
            Self::InvalidRange { low, high } => {
                write!(f, "音域下界 {low} 高于上界 {high}")
            }
            Self::InvalidBassPitchClass { bass_pc } => {
                write!(f, "指定低音音级 {bass_pc} 不在目标和弦音级集合中")
            }
            Self::UnsortedSourceChord => write!(f, "源和弦音高必须按非降序排列"),
            Self::InvalidInversionIndex {
                inversion,
                chord_size,
            } => write!(f, "转位索引 {inversion} 超出和弦音级数量 {chord_size}"),
            Self::EmptyProgression => write!(f, "和弦进行序列不能为空"),
            Self::ProgressionTooLong { count, max } => {
                write!(f, "和弦进行长度 {count} 超出上限 {max}")
            }
            Self::InconsistentRangeCount { required, actual } => {
                write!(f, "声部音域约束数量 {actual} 与声部数量 {required} 不一致")
            }
            Self::NoFeasibleVoicing => {
                write!(f, "在当前音域与转位约束下无可行声部配置")
            }
        }
    }
}

impl Error for VoiceLeadingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceMetric {
    L1Semitone,
    L2SquaredSemitone,
    LInfMaxLeap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotionKind {
    Static,
    Stepwise,
    Skip,
    Leap,
}

impl MotionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Static => "保持",
            Self::Stepwise => "级进",
            Self::Skip => "小跳",
            Self::Leap => "大跳",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceRange {
    pub low: u8,
    pub high: u8,
}

impl VoiceRange {
    pub fn new(low: u8, high: u8) -> Result<Self, VoiceLeadingError> {
        if low > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote { note: low });
        }
        if high > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote { note: high });
        }
        if low > high {
            return Err(VoiceLeadingError::InvalidRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        let _ = Self::new(self.low, self.high)?;
        Ok(())
    }

    pub fn contains(&self, note: u8) -> bool {
        note >= self.low && note <= self.high
    }

    pub fn default_satb(voice_count: usize) -> Result<Vec<Self>, VoiceLeadingError> {
        validate_voice_count(voice_count)?;
        let ranges = match voice_count {
            2 => vec![Self { low: 40, high: 64 }, Self { low: 60, high: 84 }],
            3 => vec![
                Self { low: 40, high: 62 },
                Self { low: 52, high: 74 },
                Self { low: 60, high: 84 },
            ],
            4 => vec![
                Self { low: 40, high: 60 },
                Self { low: 48, high: 69 },
                Self { low: 55, high: 74 },
                Self { low: 60, high: 81 },
            ],
            _ => {
                let mut out = Vec::with_capacity(voice_count);
                let span = 48_u8;
                let step = span / (voice_count as u8);
                for idx in 0..voice_count {
                    let base = 36_u8.saturating_add((idx as u8).saturating_mul(step));
                    let low = base.min(MAX_MIDI_NOTE.saturating_sub(24));
                    let high = low.saturating_add(24).min(MAX_MIDI_NOTE);
                    out.push(Self { low, high });
                }
                out
            }
        };
        Ok(ranges)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpec {
    pub root_pc: u8,
    pub pitch_classes: BTreeSet<u8>,
    pub bass_pc: Option<u8>,
}

impl ChordSpec {
    pub fn new(
        root_pc: u8,
        pitch_classes: &[u8],
        bass_pc: Option<u8>,
    ) -> Result<Self, VoiceLeadingError> {
        if root_pc >= PITCH_CLASS_COUNT {
            return Err(VoiceLeadingError::InvalidPitchClass { pc: root_pc });
        }
        if pitch_classes.is_empty() {
            return Err(VoiceLeadingError::EmptyPitchClassSet);
        }
        let mut set = BTreeSet::new();
        for &pc in pitch_classes {
            if pc >= PITCH_CLASS_COUNT {
                return Err(VoiceLeadingError::InvalidPitchClass { pc });
            }
            set.insert(pc);
        }
        if let Some(bass) = bass_pc {
            if bass >= PITCH_CLASS_COUNT {
                return Err(VoiceLeadingError::InvalidPitchClass { pc: bass });
            }
            if !set.contains(&bass) {
                return Err(VoiceLeadingError::InvalidBassPitchClass { bass_pc: bass });
            }
        }
        Ok(Self {
            root_pc,
            pitch_classes: set,
            bass_pc,
        })
    }

    pub fn triad(root_pc: u8, intervals: [u8; 3]) -> Result<Self, VoiceLeadingError> {
        if root_pc >= PITCH_CLASS_COUNT {
            return Err(VoiceLeadingError::InvalidPitchClass { pc: root_pc });
        }
        let pcs = [
            (root_pc + intervals[0] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
            (root_pc + intervals[1] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
            (root_pc + intervals[2] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
        ];
        Self::new(root_pc, &pcs, None)
    }

    pub fn seventh(root_pc: u8, intervals: [u8; 4]) -> Result<Self, VoiceLeadingError> {
        if root_pc >= PITCH_CLASS_COUNT {
            return Err(VoiceLeadingError::InvalidPitchClass { pc: root_pc });
        }
        let pcs = [
            (root_pc + intervals[0] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
            (root_pc + intervals[1] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
            (root_pc + intervals[2] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
            (root_pc + intervals[3] % PITCH_CLASS_COUNT) % PITCH_CLASS_COUNT,
        ];
        Self::new(root_pc, &pcs, None)
    }

    pub fn ordered_pitch_classes_from_root(&self) -> Vec<u8> {
        let mut items: Vec<u8> = self.pitch_classes.iter().copied().collect();
        items.sort_by_key(|&pc| (pc + PITCH_CLASS_COUNT - self.root_pc) % PITCH_CLASS_COUNT);
        items
    }

    pub fn inversion_bass_pc(&self, inversion: usize) -> Result<u8, VoiceLeadingError> {
        let ordered = self.ordered_pitch_classes_from_root();
        ordered
            .get(inversion)
            .copied()
            .ok_or(VoiceLeadingError::InvalidInversionIndex {
                inversion,
                chord_size: ordered.len(),
            })
    }

    pub fn with_inversion(mut self, inversion: usize) -> Result<Self, VoiceLeadingError> {
        let bass = self.inversion_bass_pc(inversion)?;
        self.bass_pc = Some(bass);
        Ok(self)
    }

    pub fn inversion_index_of_bass(&self, bass_note: u8) -> Result<usize, VoiceLeadingError> {
        let pc = bass_note % PITCH_CLASS_COUNT;
        let ordered = self.ordered_pitch_classes_from_root();
        ordered
            .iter()
            .position(|&item| item == pc)
            .ok_or(VoiceLeadingError::InvalidBassPitchClass { bass_pc: pc })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingWeights {
    pub metric: DistanceMetric,
    pub parallel_fifth_penalty: u32,
    pub parallel_octave_penalty: u32,
    pub voice_crossing_penalty: u32,
    pub max_leap_semitones: u32,
    pub large_leap_penalty: u32,
    pub out_of_range_penalty: u32,
    pub tritone_penalty: u32,
    pub forbid_voice_crossing: bool,
    pub require_all_pitch_classes: bool,
    pub lock_bass_to_inversion: bool,
}

impl Default for VoiceLeadingWeights {
    fn default() -> Self {
        Self {
            metric: DistanceMetric::L1Semitone,
            parallel_fifth_penalty: DEFAULT_PARALLEL_FIFTH_PENALTY,
            parallel_octave_penalty: DEFAULT_PARALLEL_OCTAVE_PENALTY,
            voice_crossing_penalty: DEFAULT_VOICE_CROSSING_PENALTY,
            max_leap_semitones: DEFAULT_MAX_LEAP_SEMITONES,
            large_leap_penalty: DEFAULT_LARGE_LEAP_PENALTY,
            out_of_range_penalty: DEFAULT_OUT_OF_RANGE_PENALTY,
            tritone_penalty: DEFAULT_TRITONE_PENALTY,
            forbid_voice_crossing: true,
            require_all_pitch_classes: true,
            lock_bass_to_inversion: true,
        }
    }
}

impl VoiceLeadingWeights {
    pub fn strict_classical() -> Self {
        Self {
            metric: DistanceMetric::L1Semitone,
            parallel_fifth_penalty: 12,
            parallel_octave_penalty: 16,
            voice_crossing_penalty: 24,
            max_leap_semitones: 7,
            large_leap_penalty: 6,
            out_of_range_penalty: 40,
            tritone_penalty: 8,
            forbid_voice_crossing: true,
            require_all_pitch_classes: true,
            lock_bass_to_inversion: true,
        }
    }

    pub fn smooth_pop() -> Self {
        Self {
            metric: DistanceMetric::L2SquaredSemitone,
            parallel_fifth_penalty: 0,
            parallel_octave_penalty: 2,
            voice_crossing_penalty: 6,
            max_leap_semitones: 12,
            large_leap_penalty: 2,
            out_of_range_penalty: 16,
            tritone_penalty: 0,
            forbid_voice_crossing: true,
            require_all_pitch_classes: true,
            lock_bass_to_inversion: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMovement {
    pub voice_index: usize,
    pub from_note: u8,
    pub to_note: u8,
    pub delta: i16,
    pub abs_distance: u32,
    pub motion_kind: MotionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenaltyBreakdown {
    pub movement_cost: u32,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
    pub voice_crossings: usize,
    pub large_leaps: usize,
    pub out_of_range_voices: usize,
    pub tritone_leaps: usize,
    pub total_penalty: u32,
    pub total_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingSolution {
    pub from_voicing: Vec<u8>,
    pub to_voicing: Vec<u8>,
    pub inversion_index: usize,
    pub bass_pc: u8,
    pub total_l1_distance: u32,
    pub max_voice_leap: u32,
    pub common_tones: usize,
    pub movements: Vec<VoiceMovement>,
    pub penalties: PenaltyBreakdown,
    pub total_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InversionCandidateSummary {
    pub inversion_index: usize,
    pub bass_pc: u8,
    pub best_cost: u32,
    pub total_l1_distance: u32,
    pub common_tones: usize,
    pub voicing: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionSolution {
    pub steps: Vec<VoiceLeadingSolution>,
    pub total_l1_distance: u32,
    pub total_cost: u32,
    pub total_common_tones: usize,
    pub max_single_leap: u32,
}

pub fn validate_voice_count(count: usize) -> Result<(), VoiceLeadingError> {
    if count == 0 {
        return Err(VoiceLeadingError::EmptyVoiceSet);
    }
    if count < MIN_VOICES {
        return Err(VoiceLeadingError::TooFewVoices {
            count,
            min: MIN_VOICES,
        });
    }
    if count > MAX_VOICES {
        return Err(VoiceLeadingError::TooManyVoices {
            count,
            max: MAX_VOICES,
        });
    }
    Ok(())
}

pub fn validate_voicing(voicing: &[u8], require_sorted: bool) -> Result<(), VoiceLeadingError> {
    validate_voice_count(voicing.len())?;
    for (idx, &note) in voicing.iter().enumerate() {
        if note > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote { note });
        }
        if require_sorted && idx > 0 && note < voicing[idx - 1] {
            return Err(VoiceLeadingError::UnsortedSourceChord);
        }
    }
    Ok(())
}

pub fn validate_ranges(ranges: &[VoiceRange], voice_count: usize) -> Result<(), VoiceLeadingError> {
    if ranges.len() != voice_count {
        return Err(VoiceLeadingError::InconsistentRangeCount {
            required: voice_count,
            actual: ranges.len(),
        });
    }
    for range in ranges {
        range.validate()?;
    }
    Ok(())
}

pub fn classify_motion(abs_distance: u32) -> MotionKind {
    match abs_distance {
        0 => MotionKind::Static,
        1..=2 => MotionKind::Stepwise,
        3..=4 => MotionKind::Skip,
        _ => MotionKind::Leap,
    }
}

pub fn total_l1_distance(from: &[u8], to: &[u8]) -> Result<u32, VoiceLeadingError> {
    if from.len() != to.len() {
        return Err(VoiceLeadingError::VoiceCountMismatch {
            from_count: from.len(),
            to_count: to.len(),
        });
    }
    let mut sum = 0_u32;
    for (&a, &b) in from.iter().zip(to.iter()) {
        sum = sum.saturating_add(u32::from(a.abs_diff(b)));
    }
    Ok(sum)
}

pub fn evaluate_movement_cost(
    from: &[u8],
    to: &[u8],
    metric: DistanceMetric,
) -> Result<u32, VoiceLeadingError> {
    if from.len() != to.len() {
        return Err(VoiceLeadingError::VoiceCountMismatch {
            from_count: from.len(),
            to_count: to.len(),
        });
    }
    match metric {
        DistanceMetric::L1Semitone => total_l1_distance(from, to),
        DistanceMetric::L2SquaredSemitone => {
            let mut sum = 0_u32;
            for (&a, &b) in from.iter().zip(to.iter()) {
                let d = u32::from(a.abs_diff(b));
                sum = sum.saturating_add(d.saturating_mul(d));
            }
            Ok(sum)
        }
        DistanceMetric::LInfMaxLeap => {
            let mut max_d = 0_u32;
            for (&a, &b) in from.iter().zip(to.iter()) {
                let d = u32::from(a.abs_diff(b));
                if d > max_d {
                    max_d = d;
                }
            }
            Ok(max_d)
        }
    }
}

pub fn count_common_tones(from: &[u8], to: &[u8]) -> usize {
    let from_pcs: BTreeSet<u8> = from.iter().map(|&n| n % PITCH_CLASS_COUNT).collect();
    let to_pcs: BTreeSet<u8> = to.iter().map(|&n| n % PITCH_CLASS_COUNT).collect();
    from_pcs.intersection(&to_pcs).count()
}

pub fn detect_parallel_fifths(from: &[u8], to: &[u8]) -> usize {
    let n = from.len().min(to.len());
    let mut count = 0_usize;
    for i in 0..n {
        for j in (i + 1)..n {
            let moved_i = from[i] != to[i];
            let moved_j = from[j] != to[j];
            if !moved_i && !moved_j {
                continue;
            }
            let same_dir = (i16::from(to[i]) - i16::from(from[i])).signum()
                == (i16::from(to[j]) - i16::from(from[j])).signum();
            if !same_dir {
                continue;
            }
            let int_from = from[j].abs_diff(from[i]) % PITCH_CLASS_COUNT;
            let int_to = to[j].abs_diff(to[i]) % PITCH_CLASS_COUNT;
            if int_from == 7 && int_to == 7 {
                count += 1;
            }
        }
    }
    count
}

pub fn detect_parallel_octaves(from: &[u8], to: &[u8]) -> usize {
    let n = from.len().min(to.len());
    let mut count = 0_usize;
    for i in 0..n {
        for j in (i + 1)..n {
            let moved_i = from[i] != to[i];
            let moved_j = from[j] != to[j];
            if !moved_i && !moved_j {
                continue;
            }
            let same_dir = (i16::from(to[i]) - i16::from(from[i])).signum()
                == (i16::from(to[j]) - i16::from(from[j])).signum();
            if !same_dir {
                continue;
            }
            let int_from = from[j].abs_diff(from[i]) % PITCH_CLASS_COUNT;
            let int_to = to[j].abs_diff(to[i]) % PITCH_CLASS_COUNT;
            if int_from == 0 && int_to == 0 {
                count += 1;
            }
        }
    }
    count
}

pub fn detect_voice_crossings(voicing: &[u8]) -> usize {
    let mut count = 0_usize;
    for pair in voicing.windows(2) {
        if pair[1] < pair[0] {
            count += 1;
        }
    }
    count
}

pub fn detect_tritone_leaps(from: &[u8], to: &[u8]) -> usize {
    from.iter()
        .zip(to.iter())
        .filter(|(a, b)| a.abs_diff(**b) == 6)
        .count()
}

pub fn detect_large_leaps(from: &[u8], to: &[u8], max_leap: u32) -> usize {
    from.iter()
        .zip(to.iter())
        .filter(|(a, b)| u32::from(a.abs_diff(**b)) > max_leap)
        .count()
}

pub fn evaluate_transition(
    from: &[u8],
    to: &[u8],
    ranges: Option<&[VoiceRange]>,
    weights: &VoiceLeadingWeights,
) -> Result<PenaltyBreakdown, VoiceLeadingError> {
    let movement_cost = evaluate_movement_cost(from, to, weights.metric)?;
    let parallel_fifths = detect_parallel_fifths(from, to);
    let parallel_octaves = detect_parallel_octaves(from, to);
    let voice_crossings = detect_voice_crossings(to);
    let large_leaps = detect_large_leaps(from, to, weights.max_leap_semitones);
    let tritone_leaps = detect_tritone_leaps(from, to);
    let out_of_range_voices = match ranges {
        Some(rs) => {
            validate_ranges(rs, to.len())?;
            to.iter()
                .zip(rs.iter())
                .filter(|(n, r)| !r.contains(**n))
                .count()
        }
        None => 0,
    };
    let mut total_penalty = 0_u32;
    total_penalty = total_penalty
        .saturating_add((parallel_fifths as u32).saturating_mul(weights.parallel_fifth_penalty));
    total_penalty = total_penalty
        .saturating_add((parallel_octaves as u32).saturating_mul(weights.parallel_octave_penalty));
    total_penalty = total_penalty
        .saturating_add((voice_crossings as u32).saturating_mul(weights.voice_crossing_penalty));
    total_penalty = total_penalty
        .saturating_add((large_leaps as u32).saturating_mul(weights.large_leap_penalty));
    total_penalty = total_penalty
        .saturating_add((out_of_range_voices as u32).saturating_mul(weights.out_of_range_penalty));
    total_penalty = total_penalty
        .saturating_add((tritone_leaps as u32).saturating_mul(weights.tritone_penalty));
    let total_cost = movement_cost.saturating_add(total_penalty);
    Ok(PenaltyBreakdown {
        movement_cost,
        parallel_fifths,
        parallel_octaves,
        voice_crossings,
        large_leaps,
        out_of_range_voices,
        tritone_leaps,
        total_penalty,
        total_cost,
    })
}

pub fn pitches_for_pc_in_range(pc: u8, range: VoiceRange) -> Vec<u8> {
    if pc >= PITCH_CLASS_COUNT {
        return Vec::new();
    }
    let mut out = Vec::new();
    let start = range.low.max(MIN_MIDI_NOTE);
    let end = range.high.min(MAX_MIDI_NOTE);
    let rem = start % PITCH_CLASS_COUNT;
    let offset = (pc + PITCH_CLASS_COUNT - rem) % PITCH_CLASS_COUNT;
    let Some(mut cur) = start.checked_add(offset) else {
        return out;
    };
    while cur <= end {
        out.push(cur);
        match cur.checked_add(PITCH_CLASS_COUNT) {
            Some(next) => cur = next,
            None => break,
        }
    }
    out
}

pub fn nearest_pitches_for_chord(
    source_note: u8,
    allowed_pcs: &BTreeSet<u8>,
    range: VoiceRange,
    limit: usize,
) -> Vec<u8> {
    let mut candidates = Vec::new();
    for &pc in allowed_pcs {
        let mut pitches = pitches_for_pc_in_range(pc, range);
        pitches.sort_by_key(|&n| (n.abs_diff(source_note), n));
        for p in pitches.into_iter().take(MAX_OCTAVES_PER_VOICE_PC) {
            candidates.push(p);
        }
    }
    candidates.sort_by_key(|&n| (n.abs_diff(source_note), n));
    candidates.dedup();
    if candidates.len() > limit {
        candidates.truncate(limit);
    }
    candidates
}

fn build_solution(
    from_voicing: &[u8],
    to_voicing: &[u8],
    chord: &ChordSpec,
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
) -> Result<VoiceLeadingSolution, VoiceLeadingError> {
    let penalties = evaluate_transition(from_voicing, to_voicing, Some(ranges), weights)?;
    let l1 = total_l1_distance(from_voicing, to_voicing)?;
    let common_tones = count_common_tones(from_voicing, to_voicing);
    let mut max_voice_leap = 0_u32;
    let mut movements = Vec::with_capacity(from_voicing.len());
    for (idx, (&a, &b)) in from_voicing.iter().zip(to_voicing.iter()).enumerate() {
        let dist = u32::from(a.abs_diff(b));
        if dist > max_voice_leap {
            max_voice_leap = dist;
        }
        movements.push(VoiceMovement {
            voice_index: idx,
            from_note: a,
            to_note: b,
            delta: i16::from(b) - i16::from(a),
            abs_distance: dist,
            motion_kind: classify_motion(dist),
        });
    }
    let bass_note = to_voicing[0];
    let bass_pc = bass_note % PITCH_CLASS_COUNT;
    let inversion_index = chord.inversion_index_of_bass(bass_note)?;
    let total_cost = penalties.total_cost;
    Ok(VoiceLeadingSolution {
        from_voicing: from_voicing.to_vec(),
        to_voicing: to_voicing.to_vec(),
        inversion_index,
        bass_pc,
        total_l1_distance: l1,
        max_voice_leap,
        common_tones,
        movements,
        penalties,
        total_cost,
    })
}

fn covers_all_pitch_classes(voicing: &[u8], required: &BTreeSet<u8>) -> bool {
    let present: BTreeSet<u8> = voicing.iter().map(|&n| n % PITCH_CLASS_COUNT).collect();
    required.is_subset(&present)
}

#[derive(Clone)]
struct SearchState<'a> {
    from_voicing: &'a [u8],
    chord: &'a ChordSpec,
    ranges: &'a [VoiceRange],
    weights: &'a VoiceLeadingWeights,
    per_voice_candidates: &'a [Vec<u8>],
    max_results: usize,
}

fn search_voicings_dfs(
    state: &SearchState<'_>,
    voice_idx: usize,
    current: &mut Vec<u8>,
    results: &mut Vec<(u32, u32, Vec<u8>)>,
) {
    if results.len() >= state.max_results {
        return;
    }
    let n = state.from_voicing.len();
    if voice_idx == n {
        if state.weights.require_all_pitch_classes
            && n >= state.chord.pitch_classes.len()
            && !covers_all_pitch_classes(current, &state.chord.pitch_classes)
        {
            return;
        }
        if let Ok(breakdown) = evaluate_transition(
            state.from_voicing,
            current,
            Some(state.ranges),
            state.weights,
        ) {
            let l1 = match total_l1_distance(state.from_voicing, current) {
                Ok(v) => v,
                Err(_) => return,
            };
            results.push((breakdown.total_cost, l1, current.clone()));
        }
        return;
    }
    let cands = &state.per_voice_candidates[voice_idx];
    for &note in cands {
        if state.weights.forbid_voice_crossing && voice_idx > 0 && note < current[voice_idx - 1] {
            continue;
        }
        current.push(note);
        search_voicings_dfs(state, voice_idx + 1, current, results);
        current.pop();
        if results.len() >= state.max_results {
            break;
        }
    }
}

pub fn enumerate_inversion_candidates(
    from_voicing: &[u8],
    target: &ChordSpec,
    inversion_bass_pc: Option<u8>,
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
    limit: usize,
) -> Result<Vec<Vec<u8>>, VoiceLeadingError> {
    validate_voicing(from_voicing, true)?;
    validate_ranges(ranges, from_voicing.len())?;
    let n = from_voicing.len();
    let per_voice_limit = if n <= 4 { 6 } else { 4 };
    let mut per_voice_candidates = Vec::with_capacity(n);
    for (idx, (&src, &range)) in from_voicing.iter().zip(ranges.iter()).enumerate() {
        let mut allowed = target.pitch_classes.clone();
        if idx == 0 && weights.lock_bass_to_inversion {
            if let Some(bass) = inversion_bass_pc {
                if !target.pitch_classes.contains(&bass) {
                    return Err(VoiceLeadingError::InvalidBassPitchClass { bass_pc: bass });
                }
                allowed.clear();
                allowed.insert(bass);
            }
        }
        let cands = nearest_pitches_for_chord(src, &allowed, range, per_voice_limit);
        if cands.is_empty() {
            return Ok(Vec::new());
        }
        per_voice_candidates.push(cands);
    }
    let search_cap = limit
        .saturating_mul(8)
        .max(MAX_CANDIDATES_PER_INVERSION * 4);
    let state = SearchState {
        from_voicing,
        chord: target,
        ranges,
        weights,
        per_voice_candidates: &per_voice_candidates,
        max_results: search_cap,
    };
    let mut raw = Vec::new();
    let mut current = Vec::with_capacity(n);
    search_voicings_dfs(&state, 0, &mut current, &mut raw);
    raw.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    raw.dedup_by(|a, b| a.2 == b.2);
    let mut out: Vec<Vec<u8>> = raw.into_iter().take(limit).map(|(_, _, v)| v).collect();
    if out.is_empty() && weights.require_all_pitch_classes {
        let mut relaxed = weights.clone();
        relaxed.require_all_pitch_classes = false;
        let state_relaxed = SearchState {
            from_voicing,
            chord: target,
            ranges,
            weights: &relaxed,
            per_voice_candidates: &per_voice_candidates,
            max_results: search_cap,
        };
        let mut raw_relaxed = Vec::new();
        let mut current_relaxed = Vec::with_capacity(n);
        search_voicings_dfs(&state_relaxed, 0, &mut current_relaxed, &mut raw_relaxed);
        raw_relaxed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        raw_relaxed.dedup_by(|a, b| a.2 == b.2);
        out = raw_relaxed
            .into_iter()
            .take(limit)
            .map(|(_, _, v)| v)
            .collect();
    }
    Ok(out)
}

pub fn solve_min_voice_leading(
    from_voicing: &[u8],
    target: &ChordSpec,
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
) -> Result<VoiceLeadingSolution, VoiceLeadingError> {
    validate_voicing(from_voicing, true)?;
    validate_ranges(ranges, from_voicing.len())?;
    let bass_candidates: Vec<Option<u8>> = match target.bass_pc {
        Some(bass) => vec![Some(bass)],
        None if weights.lock_bass_to_inversion => target
            .ordered_pitch_classes_from_root()
            .into_iter()
            .map(Some)
            .collect(),
        None => vec![None],
    };
    let mut best: Option<VoiceLeadingSolution> = None;
    for bass in bass_candidates {
        let voicings = enumerate_inversion_candidates(
            from_voicing,
            target,
            bass,
            ranges,
            weights,
            MAX_CANDIDATES_PER_INVERSION,
        )?;
        for v in voicings {
            let sol = build_solution(from_voicing, &v, target, ranges, weights)?;
            let replace = match &best {
                None => true,
                Some(cur) => {
                    (
                        sol.total_cost,
                        sol.total_l1_distance,
                        sol.max_voice_leap,
                        &sol.to_voicing,
                    ) < (
                        cur.total_cost,
                        cur.total_l1_distance,
                        cur.max_voice_leap,
                        &cur.to_voicing,
                    )
                }
            };
            if replace {
                best = Some(sol);
            }
        }
    }
    best.ok_or(VoiceLeadingError::NoFeasibleVoicing)
}

pub fn rank_all_inversions(
    from_voicing: &[u8],
    target: &ChordSpec,
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
) -> Result<Vec<InversionCandidateSummary>, VoiceLeadingError> {
    validate_voicing(from_voicing, true)?;
    validate_ranges(ranges, from_voicing.len())?;
    let ordered = target.ordered_pitch_classes_from_root();
    let mut summaries = Vec::with_capacity(ordered.len());
    for (idx, &bass_pc) in ordered.iter().enumerate() {
        let mut inv_target = target.clone();
        inv_target.bass_pc = Some(bass_pc);
        let mut inv_weights = weights.clone();
        inv_weights.lock_bass_to_inversion = true;
        if let Ok(sol) = solve_min_voice_leading(from_voicing, &inv_target, ranges, &inv_weights) {
            summaries.push(InversionCandidateSummary {
                inversion_index: idx,
                bass_pc,
                best_cost: sol.total_cost,
                total_l1_distance: sol.total_l1_distance,
                common_tones: sol.common_tones,
                voicing: sol.to_voicing,
            });
        }
    }
    if summaries.is_empty() {
        return Err(VoiceLeadingError::NoFeasibleVoicing);
    }
    summaries.sort_by(|a, b| {
        a.best_cost
            .cmp(&b.best_cost)
            .then(a.total_l1_distance.cmp(&b.total_l1_distance))
            .then(a.inversion_index.cmp(&b.inversion_index))
    });
    Ok(summaries)
}

pub fn solve_chord_progression(
    initial_voicing: &[u8],
    targets: &[ChordSpec],
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
) -> Result<ProgressionSolution, VoiceLeadingError> {
    validate_voicing(initial_voicing, true)?;
    validate_ranges(ranges, initial_voicing.len())?;
    if targets.is_empty() {
        return Err(VoiceLeadingError::EmptyProgression);
    }
    if targets.len() > MAX_PROGRESSION_LEN {
        return Err(VoiceLeadingError::ProgressionTooLong {
            count: targets.len(),
            max: MAX_PROGRESSION_LEN,
        });
    }
    let mut current = initial_voicing.to_vec();
    let mut steps = Vec::with_capacity(targets.len());
    let mut total_l1 = 0_u32;
    let mut total_cost = 0_u32;
    let mut total_common = 0_usize;
    let mut max_leap = 0_u32;
    for target in targets {
        let sol = solve_min_voice_leading(&current, target, ranges, weights)?;
        total_l1 = total_l1.saturating_add(sol.total_l1_distance);
        total_cost = total_cost.saturating_add(sol.total_cost);
        total_common = total_common.saturating_add(sol.common_tones);
        if sol.max_voice_leap > max_leap {
            max_leap = sol.max_voice_leap;
        }
        current = sol.to_voicing.clone();
        steps.push(sol);
    }
    Ok(ProgressionSolution {
        steps,
        total_l1_distance: total_l1,
        total_cost,
        total_common_tones: total_common,
        max_single_leap: max_leap,
    })
}

pub fn solve_chord_progression_dp(
    initial_voicing: &[u8],
    targets: &[ChordSpec],
    ranges: &[VoiceRange],
    weights: &VoiceLeadingWeights,
) -> Result<ProgressionSolution, VoiceLeadingError> {
    validate_voicing(initial_voicing, true)?;
    validate_ranges(ranges, initial_voicing.len())?;
    if targets.is_empty() {
        return Err(VoiceLeadingError::EmptyProgression);
    }
    if targets.len() > MAX_PROGRESSION_LEN {
        return Err(VoiceLeadingError::ProgressionTooLong {
            count: targets.len(),
            max: MAX_PROGRESSION_LEN,
        });
    }
    let mut layers: Vec<Vec<(Vec<u8>, u32, usize, Option<VoiceLeadingSolution>)>> = Vec::new();
    layers.push(vec![(initial_voicing.to_vec(), 0_u32, 0_usize, None)]);
    for target in targets {
        let prev_layer = &layers[layers.len() - 1];
        let mut next_map: BTreeMap<Vec<u8>, (u32, usize, VoiceLeadingSolution)> = BTreeMap::new();
        for (prev_idx, (prev_voicing, prev_cost, _, _)) in prev_layer.iter().enumerate() {
            let bass_list: Vec<Option<u8>> = match target.bass_pc {
                Some(b) => vec![Some(b)],
                None if weights.lock_bass_to_inversion => target
                    .ordered_pitch_classes_from_root()
                    .into_iter()
                    .map(Some)
                    .collect(),
                None => vec![None],
            };
            for bass in bass_list {
                let cands = enumerate_inversion_candidates(
                    prev_voicing,
                    target,
                    bass,
                    ranges,
                    weights,
                    MAX_DP_FRONTIER,
                )?;
                for v in cands {
                    let step_sol = build_solution(prev_voicing, &v, target, ranges, weights)?;
                    let acc_cost = prev_cost.saturating_add(step_sol.total_cost);
                    let replace = match next_map.get(&v) {
                        None => true,
                        Some((existing_cost, _, existing_sol)) => {
                            (acc_cost, step_sol.total_l1_distance)
                                < (*existing_cost, existing_sol.total_l1_distance)
                        }
                    };
                    if replace {
                        next_map.insert(v, (acc_cost, prev_idx, step_sol));
                    }
                }
            }
        }
        if next_map.is_empty() {
            return Err(VoiceLeadingError::NoFeasibleVoicing);
        }
        let mut next_layer: Vec<(Vec<u8>, u32, usize, Option<VoiceLeadingSolution>)> = next_map
            .into_iter()
            .map(|(v, (cost, p_idx, sol))| (v, cost, p_idx, Some(sol)))
            .collect();
        next_layer.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        if next_layer.len() > MAX_DP_FRONTIER {
            next_layer.truncate(MAX_DP_FRONTIER);
        }
        layers.push(next_layer);
    }
    let last_layer = &layers[layers.len() - 1];
    let mut best_end_idx = 0_usize;
    for (idx, item) in last_layer.iter().enumerate() {
        if item.1 < last_layer[best_end_idx].1 {
            best_end_idx = idx;
        }
    }
    let mut rev_steps = Vec::with_capacity(targets.len());
    let mut cursor = best_end_idx;
    for layer_idx in (1..layers.len()).rev() {
        let node = &layers[layer_idx][cursor];
        if let Some(step) = &node.3 {
            rev_steps.push(step.clone());
        }
        cursor = node.2;
    }
    rev_steps.reverse();
    let mut total_l1 = 0_u32;
    let mut total_cost = 0_u32;
    let mut total_common = 0_usize;
    let mut max_leap = 0_u32;
    for step in &rev_steps {
        total_l1 = total_l1.saturating_add(step.total_l1_distance);
        total_cost = total_cost.saturating_add(step.total_cost);
        total_common = total_common.saturating_add(step.common_tones);
        if step.max_voice_leap > max_leap {
            max_leap = step.max_voice_leap;
        }
    }
    Ok(ProgressionSolution {
        steps: rev_steps,
        total_l1_distance: total_l1,
        total_cost,
        total_common_tones: total_common,
        max_single_leap: max_leap,
    })
}

pub fn build_summary_map(solution: &VoiceLeadingSolution) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert(
        String::from("转位索引"),
        solution.inversion_index.to_string(),
    );
    map.insert(String::from("低音音级"), solution.bass_pc.to_string());
    map.insert(
        String::from("总半音移动距离"),
        solution.total_l1_distance.to_string(),
    );
    map.insert(
        String::from("最大单声部跳进"),
        solution.max_voice_leap.to_string(),
    );
    map.insert(
        String::from("共同音数量"),
        solution.common_tones.to_string(),
    );
    map.insert(String::from("总代价"), solution.total_cost.to_string());
    map.insert(
        String::from("平行五度次数"),
        solution.penalties.parallel_fifths.to_string(),
    );
    map.insert(
        String::from("平行八度次数"),
        solution.penalties.parallel_octaves.to_string(),
    );
    map.insert(
        String::from("声部交叉次数"),
        solution.penalties.voice_crossings.to_string(),
    );
    map
}

#[cfg(test)]
mod tests;
