use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const PITCH_CLASS_COUNT: u8 = 12;
const OCTAVE_SEMITONES: i16 = 12;
const PERFECT_FIFTH_SEMITONES: u8 = 7;
const LEAP_THRESHOLD_SEMITONES: u8 = 7;
const MAX_EXTENSION_OFFSET: u8 = 23;

const MAJOR_TRIAD_INTERVALS: [u8; 3] = [0, 4, 7];
const MINOR_TRIAD_INTERVALS: [u8; 3] = [0, 3, 7];
const DIM_TRIAD_INTERVALS: [u8; 3] = [0, 3, 6];
const AUG_TRIAD_INTERVALS: [u8; 3] = [0, 4, 8];
const SUS2_INTERVALS: [u8; 3] = [0, 2, 7];
const SUS4_INTERVALS: [u8; 3] = [0, 5, 7];
const DOM7_INTERVALS: [u8; 4] = [0, 4, 7, 10];
const MAJ7_INTERVALS: [u8; 4] = [0, 4, 7, 11];
const MIN7_INTERVALS: [u8; 4] = [0, 3, 7, 10];
const HALF_DIM7_INTERVALS: [u8; 4] = [0, 3, 6, 10];
const DIM7_INTERVALS: [u8; 4] = [0, 3, 6, 9];
const MIN_MAJ7_INTERVALS: [u8; 4] = [0, 3, 7, 11];
const DOM9_INTERVALS: [u8; 5] = [0, 4, 7, 10, 14];
const MAJ9_INTERVALS: [u8; 5] = [0, 4, 7, 11, 14];
const MIN9_INTERVALS: [u8; 5] = [0, 3, 7, 10, 14];
const DOM11_INTERVALS: [u8; 6] = [0, 4, 7, 10, 14, 17];
const MAJ13_INTERVALS: [u8; 6] = [0, 4, 7, 11, 14, 21];
const DOM13_INTERVALS: [u8; 6] = [0, 4, 7, 10, 14, 21];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceLeadingError {
    InvalidPitchClass { value: u8 },
    InvalidTensionOffset { value: u8 },
    InvalidRegisterRange { min_midi: u8, max_midi: u8 },
    EmptyChordSequence,
    EmptyStyleSelection,
    MidiOutOfRange { value: i16 },
    InvalidPenaltyWeights,
    InconsistentVoiceCount { target_count: usize, actual: usize },
    InvalidInversionIndex { inversion: usize, tone_count: usize },
    NoValidVoicingCandidate { chord_index: usize },
    InsufficientVoiceCount { required: usize, available: usize },
}

impl fmt::Display for VoiceLeadingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitchClass { value } => {
                write!(f, "音级编号超出范围，应为 0..=11，实际为 {value}")
            }
            Self::InvalidTensionOffset { value } => {
                write!(f, "延伸音半音偏移超出范围，应为 0..=23，实际为 {value}")
            }
            Self::InvalidRegisterRange { min_midi, max_midi } => {
                write!(
                    f,
                    "音域上下限无效：最低音 {min_midi} 必须小于最高音 {max_midi} 且均在 MIDI 0..=127 范围内"
                )
            }
            Self::EmptyChordSequence => write!(f, "和弦序列不能为空"),
            Self::EmptyStyleSelection => write!(f, "允许的排列方式列表不能为空"),
            Self::MidiOutOfRange { value } => {
                write!(f, "计算得到的 MIDI 音高 {value} 超出合法范围 0..=127")
            }
            Self::InvalidPenaltyWeights => {
                write!(f, "声部进行惩罚权重必须为有限非负数值")
            }
            Self::InconsistentVoiceCount {
                target_count,
                actual,
            } => {
                write!(
                    f,
                    "相邻和弦声部数量不一致：预期 {target_count}，实际 {actual}"
                )
            }
            Self::InvalidInversionIndex {
                inversion,
                tone_count,
            } => {
                write!(
                    f,
                    "转位序号 {inversion} 超出和弦音数 {tone_count} 的合法范围"
                )
            }
            Self::NoValidVoicingCandidate { chord_index } => {
                write!(f, "第 {chord_index} 个和弦在当前音域约束下无法构造合法排列")
            }
            Self::InsufficientVoiceCount {
                required,
                available,
            } => {
                write!(
                    f,
                    "声部数量不足以应用目标排列方式：至少需要 {required} 个声部，当前仅有 {available} 个"
                )
            }
        }
    }
}

impl Error for VoiceLeadingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass(u8);

impl PitchClass {
    pub fn new(raw: u8) -> Result<Self, VoiceLeadingError> {
        if raw >= PITCH_CLASS_COUNT {
            return Err(VoiceLeadingError::InvalidPitchClass { value: raw });
        }
        Ok(Self(raw))
    }

    pub fn from_midi(midi: u8) -> Self {
        Self(midi % PITCH_CLASS_COUNT)
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn transpose(self, semitones: i8) -> Self {
        let shifted = (i16::from(self.0) + i16::from(semitones)).rem_euclid(OCTAVE_SEMITONES);
        Self(shifted as u8)
    }

    pub fn distance_to(self, other: Self) -> u8 {
        let diff = self.0.abs_diff(other.0);
        diff.min(PITCH_CLASS_COUNT - diff)
    }

    pub fn label(self) -> &'static str {
        match self.0 {
            0 => "C",
            1 => "C#",
            2 => "D",
            3 => "Eb",
            4 => "E",
            5 => "F",
            6 => "F#",
            7 => "G",
            8 => "Ab",
            9 => "A",
            10 => "Bb",
            _ => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    SuspendedSecond,
    SuspendedFourth,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    MinorMajorSeventh,
    DominantNinth,
    MajorNinth,
    MinorNinth,
    DominantEleventh,
    MajorThirteenth,
    DominantThirteenth,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::MajorTriad => &MAJOR_TRIAD_INTERVALS,
            Self::MinorTriad => &MINOR_TRIAD_INTERVALS,
            Self::DiminishedTriad => &DIM_TRIAD_INTERVALS,
            Self::AugmentedTriad => &AUG_TRIAD_INTERVALS,
            Self::SuspendedSecond => &SUS2_INTERVALS,
            Self::SuspendedFourth => &SUS4_INTERVALS,
            Self::DominantSeventh => &DOM7_INTERVALS,
            Self::MajorSeventh => &MAJ7_INTERVALS,
            Self::MinorSeventh => &MIN7_INTERVALS,
            Self::HalfDiminishedSeventh => &HALF_DIM7_INTERVALS,
            Self::DiminishedSeventh => &DIM7_INTERVALS,
            Self::MinorMajorSeventh => &MIN_MAJ7_INTERVALS,
            Self::DominantNinth => &DOM9_INTERVALS,
            Self::MajorNinth => &MAJ9_INTERVALS,
            Self::MinorNinth => &MIN9_INTERVALS,
            Self::DominantEleventh => &DOM11_INTERVALS,
            Self::MajorThirteenth => &MAJ13_INTERVALS,
            Self::DominantThirteenth => &DOM13_INTERVALS,
        }
    }

    pub fn tone_count(self) -> usize {
        self.intervals().len()
    }

    pub fn is_suspended(self) -> bool {
        matches!(self, Self::SuspendedSecond | Self::SuspendedFourth)
    }

    pub fn has_extensions(self) -> bool {
        matches!(
            self,
            Self::DominantNinth
                | Self::MajorNinth
                | Self::MinorNinth
                | Self::DominantEleventh
                | Self::MajorThirteenth
                | Self::DominantThirteenth
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MajorTriad => "大三和弦",
            Self::MinorTriad => "小三和弦",
            Self::DiminishedTriad => "减三和弦",
            Self::AugmentedTriad => "增三和弦",
            Self::SuspendedSecond => "挂二和弦",
            Self::SuspendedFourth => "挂四和弦",
            Self::DominantSeventh => "属七和弦",
            Self::MajorSeventh => "大七和弦",
            Self::MinorSeventh => "小七和弦",
            Self::HalfDiminishedSeventh => "半减七和弦",
            Self::DiminishedSeventh => "减七和弦",
            Self::MinorMajorSeventh => "小大七和弦",
            Self::DominantNinth => "属九和弦",
            Self::MajorNinth => "大九和弦",
            Self::MinorNinth => "小九和弦",
            Self::DominantEleventh => "属十一和弦",
            Self::MajorThirteenth => "大十三和弦",
            Self::DominantThirteenth => "属十三和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicingStyle {
    Close,
    Drop2,
    Drop3,
    Spread,
}

impl VoicingStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Close => "密集排列",
            Self::Drop2 => "Drop-2排列",
            Self::Drop3 => "Drop-3排列",
            Self::Spread => "开放展开排列",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass_override: Option<PitchClass>,
    pub extra_tensions: BTreeSet<u8>,
}

impl ChordSymbol {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass_override: None,
            extra_tensions: BTreeSet::new(),
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass_override = Some(bass);
        self
    }

    pub fn with_tension(mut self, offset: u8) -> Result<Self, VoiceLeadingError> {
        if offset > MAX_EXTENSION_OFFSET {
            return Err(VoiceLeadingError::InvalidTensionOffset { value: offset });
        }
        self.extra_tensions.insert(offset);
        Ok(self)
    }

    pub fn pitch_classes(&self) -> Vec<PitchClass> {
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for &interval in self.quality.intervals() {
            let pc = (self.root.value() + interval) % PITCH_CLASS_COUNT;
            if seen.insert(pc) {
                result.push(PitchClass(pc));
            }
        }
        for &tension in &self.extra_tensions {
            let pc = (self.root.value() + tension) % PITCH_CLASS_COUNT;
            if seen.insert(pc) {
                result.push(PitchClass(pc));
            }
        }
        result
    }

    pub fn pitch_class_set(&self) -> BTreeSet<u8> {
        self.pitch_classes()
            .into_iter()
            .map(PitchClass::value)
            .collect()
    }

    pub fn tone_count(&self) -> usize {
        self.pitch_classes().len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegisterRange {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl RegisterRange {
    pub fn new(min_midi: u8, max_midi: u8) -> Result<Self, VoiceLeadingError> {
        if min_midi >= max_midi || max_midi > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidRegisterRange { min_midi, max_midi });
        }
        Ok(Self { min_midi, max_midi })
    }

    pub fn piano_mid() -> Self {
        Self {
            min_midi: 36,
            max_midi: 84,
        }
    }

    pub fn contains(self, midi: u8) -> bool {
        midi >= self.min_midi && midi <= self.max_midi
    }

    pub fn span(self) -> u8 {
        self.max_midi - self.min_midi
    }

    pub fn clamp_octave_to_range(self, midi: i16) -> Option<u8> {
        let mut current = midi;
        let lo = i16::from(self.min_midi);
        let hi = i16::from(self.max_midi);
        while current < lo {
            current += OCTAVE_SEMITONES;
        }
        while current > hi {
            current -= OCTAVE_SEMITONES;
        }
        if current < lo || current > hi {
            return None;
        }
        Some(current as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceLeadingWeights {
    pub semitone_distance_weight: f64,
    pub parallel_fifth_penalty: f64,
    pub parallel_octave_penalty: f64,
    pub voice_crossing_penalty: f64,
    pub common_tone_retention_bonus: f64,
    pub leap_penalty_per_excess_semitone: f64,
    pub bass_override_mismatch_penalty: f64,
    pub register_edge_penalty: f64,
}

impl VoiceLeadingWeights {
    pub fn default_balanced() -> Self {
        Self {
            semitone_distance_weight: 1.0,
            parallel_fifth_penalty: 18.0,
            parallel_octave_penalty: 24.0,
            voice_crossing_penalty: 14.0,
            common_tone_retention_bonus: 3.0,
            leap_penalty_per_excess_semitone: 1.5,
            bass_override_mismatch_penalty: 12.0,
            register_edge_penalty: 0.5,
        }
    }

    pub fn strict_chorale() -> Self {
        Self {
            semitone_distance_weight: 1.2,
            parallel_fifth_penalty: 40.0,
            parallel_octave_penalty: 48.0,
            voice_crossing_penalty: 32.0,
            common_tone_retention_bonus: 4.5,
            leap_penalty_per_excess_semitone: 3.0,
            bass_override_mismatch_penalty: 18.0,
            register_edge_penalty: 1.0,
        }
    }

    pub fn modern_jazz() -> Self {
        Self {
            semitone_distance_weight: 1.0,
            parallel_fifth_penalty: 6.0,
            parallel_octave_penalty: 8.0,
            voice_crossing_penalty: 10.0,
            common_tone_retention_bonus: 3.5,
            leap_penalty_per_excess_semitone: 0.8,
            bass_override_mismatch_penalty: 10.0,
            register_edge_penalty: 0.25,
        }
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        let vals = [
            self.semitone_distance_weight,
            self.parallel_fifth_penalty,
            self.parallel_octave_penalty,
            self.voice_crossing_penalty,
            self.common_tone_retention_bonus,
            self.leap_penalty_per_excess_semitone,
            self.bass_override_mismatch_penalty,
            self.register_edge_penalty,
        ];
        if vals.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(VoiceLeadingError::InvalidPenaltyWeights);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedVoicing {
    pub chord: ChordSymbol,
    pub style: VoicingStyle,
    pub inversion: usize,
    pub notes: Vec<u8>,
}

impl RealizedVoicing {
    pub fn bass(&self) -> Option<u8> {
        self.notes.first().copied()
    }

    pub fn soprano(&self) -> Option<u8> {
        self.notes.last().copied()
    }

    pub fn span_semitones(&self) -> u8 {
        match (self.notes.first(), self.notes.last()) {
            (Some(&lo), Some(&hi)) => hi.saturating_sub(lo),
            _ => 0,
        }
    }

    pub fn pitch_class_set(&self) -> BTreeSet<u8> {
        self.notes.iter().map(|&n| n % PITCH_CLASS_COUNT).collect()
    }

    pub fn has_crossing(&self) -> bool {
        self.notes.windows(2).any(|w| w[0] > w[1])
    }

    pub fn is_within_range(&self, range: &RegisterRange) -> bool {
        self.notes.iter().all(|&n| range.contains(n))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMotion {
    pub voice_index: usize,
    pub from_midi: u8,
    pub to_midi: u8,
    pub delta: i16,
    pub distance: u8,
    pub is_common_tone: bool,
    pub is_large_leap: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionReport {
    pub motions: Vec<VoiceMotion>,
    pub total_semitone_distance: u32,
    pub max_voice_leap: u8,
    pub common_tones_retained: usize,
    pub common_tones_possible: usize,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
    pub voice_crossings: usize,
    pub total_cost: f64,
    pub inversion_used: usize,
    pub style_used: VoicingStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressionPlan {
    pub voicings: Vec<RealizedVoicing>,
    pub transitions: Vec<TransitionReport>,
    pub total_semitone_distance: u32,
    pub total_cost: f64,
    pub total_parallel_fifths: usize,
    pub total_parallel_octaves: usize,
    pub total_voice_crossings: usize,
    pub total_common_tones_retained: usize,
    pub style_histogram: BTreeMap<String, usize>,
}

fn build_close_notes(
    pcs: &[PitchClass],
    inversion: usize,
    target_bass_midi: u8,
) -> Result<Vec<i16>, VoiceLeadingError> {
    let count = pcs.len();
    if inversion >= count {
        return Err(VoiceLeadingError::InvalidInversionIndex {
            inversion,
            tone_count: count,
        });
    }
    let mut rotated = Vec::with_capacity(count);
    for idx in 0..count {
        rotated.push(pcs[(inversion + idx) % count]);
    }
    let base_pc = rotated[0].value();
    let target_pc = target_bass_midi % PITCH_CLASS_COUNT;
    let mut diff = i16::from(base_pc) - i16::from(target_pc);
    if diff > 6 {
        diff -= OCTAVE_SEMITONES;
    } else if diff < -6 {
        diff += OCTAVE_SEMITONES;
    }
    let first_midi = i16::from(target_bass_midi) + diff;
    let mut notes = Vec::with_capacity(count);
    notes.push(first_midi);
    for idx in 1..count {
        let prev = notes[idx - 1];
        let prev_pc = prev.rem_euclid(OCTAVE_SEMITONES);
        let cur_pc = i16::from(rotated[idx].value());
        let mut step = (cur_pc - prev_pc).rem_euclid(OCTAVE_SEMITONES);
        if step == 0 {
            step = OCTAVE_SEMITONES;
        }
        notes.push(prev + step);
    }
    Ok(notes)
}

fn apply_voicing_style(notes: &mut [i16], style: VoicingStyle) -> Result<(), VoiceLeadingError> {
    let len = notes.len();
    match style {
        VoicingStyle::Close => Ok(()),
        VoicingStyle::Drop2 => {
            if len < 3 {
                return Err(VoiceLeadingError::InsufficientVoiceCount {
                    required: 3,
                    available: len,
                });
            }
            notes[len - 2] -= OCTAVE_SEMITONES;
            notes.sort();
            Ok(())
        }
        VoicingStyle::Drop3 => {
            if len < 4 {
                return Err(VoiceLeadingError::InsufficientVoiceCount {
                    required: 4,
                    available: len,
                });
            }
            notes[len - 3] -= OCTAVE_SEMITONES;
            notes.sort();
            Ok(())
        }
        VoicingStyle::Spread => {
            if len < 3 {
                return Err(VoiceLeadingError::InsufficientVoiceCount {
                    required: 3,
                    available: len,
                });
            }
            for idx in (1..len).step_by(2) {
                notes[idx] += OCTAVE_SEMITONES;
            }
            notes.sort();
            Ok(())
        }
    }
}

fn clamp_voicing_to_range(notes: &[i16], range: &RegisterRange) -> Option<Vec<u8>> {
    if notes.is_empty() {
        return None;
    }
    let mut shifted = notes.to_vec();
    let lo = i16::from(range.min_midi);
    let hi = i16::from(range.max_midi);

    while shifted[0] < lo && shifted[shifted.len() - 1] + OCTAVE_SEMITONES <= hi {
        for note in &mut shifted {
            *note += OCTAVE_SEMITONES;
        }
    }
    while shifted[shifted.len() - 1] > hi && shifted[0] - OCTAVE_SEMITONES >= lo {
        for note in &mut shifted {
            *note -= OCTAVE_SEMITONES;
        }
    }

    let mut clamped = Vec::with_capacity(shifted.len());
    for note in shifted {
        let fitted = range.clamp_octave_to_range(note)?;
        clamped.push(fitted);
    }
    clamped.sort();
    Some(clamped)
}

pub fn build_voicing(
    chord: &ChordSymbol,
    style: VoicingStyle,
    inversion: usize,
    target_bass_midi: u8,
    range: &RegisterRange,
) -> Result<RealizedVoicing, VoiceLeadingError> {
    if target_bass_midi > MAX_MIDI_NOTE {
        return Err(VoiceLeadingError::MidiOutOfRange {
            value: i16::from(target_bass_midi),
        });
    }
    let pcs = chord.pitch_classes();
    let mut notes = build_close_notes(&pcs, inversion, target_bass_midi)?;
    apply_voicing_style(&mut notes, style)?;
    let clamped = clamp_voicing_to_range(&notes, range)
        .ok_or(VoiceLeadingError::NoValidVoicingCandidate { chord_index: 0 })?;
    Ok(RealizedVoicing {
        chord: chord.clone(),
        style,
        inversion,
        notes: clamped,
    })
}

pub fn build_voicing_candidates(
    chord: &ChordSymbol,
    allowed_styles: &[VoicingStyle],
    range: &RegisterRange,
) -> Result<Vec<RealizedVoicing>, VoiceLeadingError> {
    if allowed_styles.is_empty() {
        return Err(VoiceLeadingError::EmptyStyleSelection);
    }
    let pcs = chord.pitch_classes();
    let tone_count = pcs.len();
    let mut seen_notes = BTreeSet::new();
    let mut candidates = Vec::new();
    let min_target = range.min_midi;
    let max_target = range.max_midi;

    for &style in allowed_styles {
        let required = match style {
            VoicingStyle::Close => 1,
            VoicingStyle::Drop2 => 3,
            VoicingStyle::Drop3 => 4,
            VoicingStyle::Spread => 3,
        };
        if tone_count < required {
            continue;
        }
        for inversion in 0..tone_count {
            let mut target = min_target;
            while target <= max_target {
                let mut notes = build_close_notes(&pcs, inversion, target)?;
                if apply_voicing_style(&mut notes, style).is_ok()
                    && let Some(clamped) = clamp_voicing_to_range(&notes, range)
                    && seen_notes.insert(clamped.clone())
                {
                    candidates.push(RealizedVoicing {
                        chord: chord.clone(),
                        style,
                        inversion,
                        notes: clamped,
                    });
                }
                match target.checked_add(12) {
                    Some(next) => target = next,
                    None => break,
                }
            }
        }
    }
    if candidates.is_empty() {
        return Err(VoiceLeadingError::NoValidVoicingCandidate { chord_index: 0 });
    }
    Ok(candidates)
}

fn count_parallel_intervals(motions: &[VoiceMotion]) -> (usize, usize) {
    let mut parallel_fifths = 0usize;
    let mut parallel_octaves = 0usize;
    let count = motions.len();
    for i in 0..count {
        for j in (i + 1)..count {
            let m1 = &motions[i];
            let m2 = &motions[j];
            if m1.delta == 0 || m2.delta == 0 {
                continue;
            }
            let same_dir = (m1.delta > 0 && m2.delta > 0) || (m1.delta < 0 && m2.delta < 0);
            if !same_dir {
                continue;
            }
            let prev_interval = m2.from_midi.abs_diff(m1.from_midi) % PITCH_CLASS_COUNT;
            let next_interval = m2.to_midi.abs_diff(m1.to_midi) % PITCH_CLASS_COUNT;
            if prev_interval == PERFECT_FIFTH_SEMITONES && next_interval == PERFECT_FIFTH_SEMITONES
            {
                parallel_fifths += 1;
            } else if prev_interval == 0 && next_interval == 0 {
                parallel_octaves += 1;
            }
        }
    }
    (parallel_fifths, parallel_octaves)
}

fn count_voice_crossings(motions: &[VoiceMotion]) -> usize {
    let mut crossings = 0usize;
    let count = motions.len();
    for i in 0..count {
        for j in (i + 1)..count {
            let low = &motions[i];
            let high = &motions[j];
            if low.to_midi > high.to_midi
                || low.to_midi > high.from_midi
                || high.to_midi < low.from_midi
            {
                crossings += 1;
            }
        }
    }
    crossings
}

fn compute_edge_penalty(voicing: &RealizedVoicing, range: Option<&RegisterRange>) -> f64 {
    let Some(r) = range else {
        return 0.0;
    };
    let mut penalty = 0.0;
    for &note in &voicing.notes {
        if note == r.min_midi || note == r.max_midi {
            penalty += 1.0;
        }
    }
    penalty
}

fn build_transition_from_pairs(
    prev: &RealizedVoicing,
    next: &RealizedVoicing,
    pairs: Vec<(usize, u8, u8)>,
    weights: &VoiceLeadingWeights,
    range: Option<&RegisterRange>,
) -> TransitionReport {
    let prev_pcs = prev.pitch_class_set();
    let next_pcs = next.pitch_class_set();
    let common_tones_possible = prev_pcs.intersection(&next_pcs).count();

    let mut motions = Vec::with_capacity(pairs.len());
    let mut total_semitone_distance = 0u32;
    let mut max_voice_leap = 0u8;
    let mut common_tones_retained = 0usize;
    let mut excess_leap_total = 0u32;

    for (voice_index, from_midi, to_midi) in pairs {
        let delta = i16::from(to_midi) - i16::from(from_midi);
        let distance = from_midi.abs_diff(to_midi);
        let is_common_tone = from_midi == to_midi;
        let is_large_leap = distance > LEAP_THRESHOLD_SEMITONES;
        if is_common_tone {
            common_tones_retained += 1;
        }
        if distance > max_voice_leap {
            max_voice_leap = distance;
        }
        if is_large_leap {
            excess_leap_total += u32::from(distance - LEAP_THRESHOLD_SEMITONES);
        }
        total_semitone_distance += u32::from(distance);
        motions.push(VoiceMotion {
            voice_index,
            from_midi,
            to_midi,
            delta,
            distance,
            is_common_tone,
            is_large_leap,
        });
    }

    let (parallel_fifths, parallel_octaves) = count_parallel_intervals(&motions);
    let voice_crossings = count_voice_crossings(&motions);

    let bass_mismatch_penalty = match (next.chord.bass_override, next.bass()) {
        (Some(target_bass), Some(actual_bass))
            if actual_bass % PITCH_CLASS_COUNT != target_bass.value() =>
        {
            weights.bass_override_mismatch_penalty
        }
        _ => 0.0,
    };

    let edge_penalty = compute_edge_penalty(next, range) * weights.register_edge_penalty;

    let raw_cost = f64::from(total_semitone_distance) * weights.semitone_distance_weight
        + (parallel_fifths as f64) * weights.parallel_fifth_penalty
        + (parallel_octaves as f64) * weights.parallel_octave_penalty
        + (voice_crossings as f64) * weights.voice_crossing_penalty
        + f64::from(excess_leap_total) * weights.leap_penalty_per_excess_semitone
        + bass_mismatch_penalty
        + edge_penalty
        - (common_tones_retained as f64) * weights.common_tone_retention_bonus;

    TransitionReport {
        motions,
        total_semitone_distance,
        max_voice_leap,
        common_tones_retained,
        common_tones_possible,
        parallel_fifths,
        parallel_octaves,
        voice_crossings,
        total_cost: raw_cost.max(0.0),
        inversion_used: next.inversion,
        style_used: next.style,
    }
}

pub fn evaluate_transition(
    prev: &RealizedVoicing,
    next: &RealizedVoicing,
    weights: &VoiceLeadingWeights,
) -> Result<TransitionReport, VoiceLeadingError> {
    weights.validate()?;
    if prev.notes.len() != next.notes.len() {
        return Err(VoiceLeadingError::InconsistentVoiceCount {
            target_count: prev.notes.len(),
            actual: next.notes.len(),
        });
    }
    let pairs = prev
        .notes
        .iter()
        .zip(next.notes.iter())
        .enumerate()
        .map(|(idx, (&from_midi, &to_midi))| (idx, from_midi, to_midi))
        .collect();
    Ok(build_transition_from_pairs(
        prev, next, pairs, weights, None,
    ))
}

fn evaluate_transition_flexible(
    prev: &RealizedVoicing,
    next: &RealizedVoicing,
    weights: &VoiceLeadingWeights,
    range: &RegisterRange,
) -> TransitionReport {
    let min_len = prev.notes.len().min(next.notes.len());
    let mut pairs = Vec::with_capacity(min_len);
    for idx in 0..min_len {
        pairs.push((idx, prev.notes[idx], next.notes[idx]));
    }
    let mut report = build_transition_from_pairs(prev, next, pairs, weights, Some(range));
    let count_diff = prev.notes.len().abs_diff(next.notes.len());
    if count_diff > 0 {
        report.total_cost += (count_diff as f64) * 2.0 * weights.semitone_distance_weight;
    }
    report
}

fn initial_voicing_cost(
    voicing: &RealizedVoicing,
    weights: &VoiceLeadingWeights,
    range: &RegisterRange,
) -> f64 {
    let center = f64::from(range.min_midi) + f64::from(range.span()) * 0.5;
    let avg = if voicing.notes.is_empty() {
        center
    } else {
        voicing.notes.iter().map(|&n| f64::from(n)).sum::<f64>() / (voicing.notes.len() as f64)
    };
    let center_penalty = (avg - center).abs() * 0.15;
    let bass_penalty = match (voicing.chord.bass_override, voicing.bass()) {
        (Some(target_bass), Some(actual_bass))
            if actual_bass % PITCH_CLASS_COUNT != target_bass.value() =>
        {
            weights.bass_override_mismatch_penalty
        }
        _ => 0.0,
    };
    let edge_penalty = compute_edge_penalty(voicing, Some(range)) * weights.register_edge_penalty;
    center_penalty + bass_penalty + edge_penalty
}

pub fn solve_progression(
    chords: &[ChordSymbol],
    allowed_styles: &[VoicingStyle],
    range: &RegisterRange,
    weights: &VoiceLeadingWeights,
) -> Result<ProgressionPlan, VoiceLeadingError> {
    if chords.is_empty() {
        return Err(VoiceLeadingError::EmptyChordSequence);
    }
    if allowed_styles.is_empty() {
        return Err(VoiceLeadingError::EmptyStyleSelection);
    }
    weights.validate()?;

    let mut layers = Vec::with_capacity(chords.len());
    for (idx, chord) in chords.iter().enumerate() {
        let candidates =
            build_voicing_candidates(chord, allowed_styles, range).map_err(|err| match err {
                VoiceLeadingError::NoValidVoicingCandidate { .. } => {
                    VoiceLeadingError::NoValidVoicingCandidate { chord_index: idx }
                }
                other => other,
            })?;
        layers.push(candidates);
    }

    let first_len = layers[0].len();
    let mut dp_costs = Vec::with_capacity(layers.len());
    let mut dp_prev: Vec<Vec<Option<usize>>> = Vec::with_capacity(layers.len());
    let mut dp_reports: Vec<Vec<Option<TransitionReport>>> = Vec::with_capacity(layers.len());

    let mut first_row = Vec::with_capacity(first_len);
    let mut first_prev = Vec::with_capacity(first_len);
    let mut first_rep = Vec::with_capacity(first_len);
    for cand in &layers[0] {
        first_row.push(initial_voicing_cost(cand, weights, range));
        first_prev.push(None);
        first_rep.push(None);
    }
    dp_costs.push(first_row);
    dp_prev.push(first_prev);
    dp_reports.push(first_rep);

    for step in 1..layers.len() {
        let prev_layer = &layers[step - 1];
        let cur_layer = &layers[step];
        let prev_costs = &dp_costs[step - 1];
        let mut cur_costs = Vec::with_capacity(cur_layer.len());
        let mut cur_prev = Vec::with_capacity(cur_layer.len());
        let mut cur_reports = Vec::with_capacity(cur_layer.len());

        for cur_cand in cur_layer {
            let mut best_cost = f64::INFINITY;
            let mut best_idx = None;
            let mut best_report = None;

            for (prev_idx, prev_cand) in prev_layer.iter().enumerate() {
                let report = evaluate_transition_flexible(prev_cand, cur_cand, weights, range);
                let total = prev_costs[prev_idx] + report.total_cost;
                if total < best_cost {
                    best_cost = total;
                    best_idx = Some(prev_idx);
                    best_report = Some(report);
                }
            }
            cur_costs.push(best_cost);
            cur_prev.push(best_idx);
            cur_reports.push(best_report);
        }

        dp_costs.push(cur_costs);
        dp_prev.push(cur_prev);
        dp_reports.push(cur_reports);
    }

    let last_layer_idx = layers.len() - 1;
    let mut best_end_idx = 0usize;
    let mut best_total_cost = f64::INFINITY;
    for (idx, &cost) in dp_costs[last_layer_idx].iter().enumerate() {
        if cost < best_total_cost {
            best_total_cost = cost;
            best_end_idx = idx;
        }
    }

    let mut chosen_indices = vec![0usize; layers.len()];
    chosen_indices[last_layer_idx] = best_end_idx;
    let mut cursor = best_end_idx;
    for step in (1..layers.len()).rev() {
        let prev_idx = match dp_prev[step][cursor] {
            Some(v) => v,
            None => 0,
        };
        chosen_indices[step - 1] = prev_idx;
        cursor = prev_idx;
    }

    let mut voicings = Vec::with_capacity(layers.len());
    let mut style_histogram: BTreeMap<String, usize> = BTreeMap::new();
    for (step, &cand_idx) in chosen_indices.iter().enumerate() {
        let v = layers[step][cand_idx].clone();
        *style_histogram
            .entry(v.style.label_zh().to_string())
            .or_insert(0) += 1;
        voicings.push(v);
    }

    let mut transitions = Vec::with_capacity(layers.len().saturating_sub(1));
    let mut total_semitone_distance = 0u32;
    let mut total_parallel_fifths = 0usize;
    let mut total_parallel_octaves = 0usize;
    let mut total_voice_crossings = 0usize;
    let mut total_common_tones_retained = 0usize;

    for step in 1..layers.len() {
        let cand_idx = chosen_indices[step];
        if let Some(report) = dp_reports[step][cand_idx].clone() {
            total_semitone_distance += report.total_semitone_distance;
            total_parallel_fifths += report.parallel_fifths;
            total_parallel_octaves += report.parallel_octaves;
            total_voice_crossings += report.voice_crossings;
            total_common_tones_retained += report.common_tones_retained;
            transitions.push(report);
        }
    }

    Ok(ProgressionPlan {
        voicings,
        transitions,
        total_semitone_distance,
        total_cost: best_total_cost,
        total_parallel_fifths,
        total_parallel_octaves,
        total_voice_crossings,
        total_common_tones_retained,
        style_histogram,
    })
}

#[cfg(test)]
mod tests;
