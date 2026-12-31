use std::collections::BTreeMap;
use std::fmt;

#[cfg(test)]
mod tests;

const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const MASK_ALL_12: u16 = 0x0FFF;

const MAJOR_INTERVALS: [u8; 3] = [0, 4, 7];
const MINOR_INTERVALS: [u8; 3] = [0, 3, 7];
const DOMINANT7_INTERVALS: [u8; 4] = [0, 4, 7, 10];
const DIMINISHED7_INTERVALS: [u8; 4] = [0, 3, 6, 9];

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoicingError {
    EmptyNotes,
    MidiNoteOutOfRange { note: u8 },
    InvalidPitchClass { pitch_class: u8 },
    InvalidRange { min_midi: u8, max_midi: u8 },
    UnrecognizedChord { pitch_class_mask: u16 },
    NoCandidateVoicing { min_midi: u8, max_midi: u8 },
    EmptyProgression,
    InvalidOctave { octave: u8 },
}

impl fmt::Display for ChordVoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNotes => write!(f, "音符列表不能为空"),
            Self::MidiNoteOutOfRange { note } => {
                write!(f, "MIDI 音符超出有效范围 0..=127: {note}")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音高类别超出有效范围 0..=11: {pitch_class}")
            }
            Self::InvalidRange { min_midi, max_midi } => write!(
                f,
                "音域范围无效：最低音 {min_midi} 必须不大于最高音 {max_midi} 且不超过 127"
            ),
            Self::UnrecognizedChord { pitch_class_mask } => write!(
                f,
                "无法识别为支持的大/小/属七/减七和弦，音级掩码: 0x{pitch_class_mask:03x}"
            ),
            Self::NoCandidateVoicing { min_midi, max_midi } => write!(
                f,
                "在音域 {min_midi}..={max_midi} 内未找到合法的和弦转位配置"
            ),
            Self::EmptyProgression => write!(f, "和弦进行不能为空"),
            Self::InvalidOctave { octave } => {
                write!(f, "起始八度超出有效范围 0..=9: {octave}")
            }
        }
    }
}

impl std::error::Error for ChordVoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Diminished7,
}

impl ChordQuality {
    pub const ALL: [Self; 4] = [Self::Major, Self::Minor, Self::Dominant7, Self::Diminished7];

    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &MAJOR_INTERVALS,
            Self::Minor => &MINOR_INTERVALS,
            Self::Dominant7 => &DOMINANT7_INTERVALS,
            Self::Diminished7 => &DIMINISHED7_INTERVALS,
        }
    }

    pub const fn pitch_class_mask(self) -> u16 {
        match self {
            Self::Major => 0b0000_1001_0001,
            Self::Minor => 0b0000_1000_1001,
            Self::Dominant7 => 0b0100_1001_0001,
            Self::Diminished7 => 0b0010_0100_1001,
        }
    }

    pub const fn note_count(self) -> usize {
        match self {
            Self::Major | Self::Minor => 3,
            Self::Dominant7 | Self::Diminished7 => 4,
        }
    }

    pub const fn is_seventh(self) -> bool {
        matches!(self, Self::Dominant7 | Self::Diminished7)
    }

    pub const fn symbol_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Dominant7 => "7",
            Self::Diminished7 => "dim7",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Dominant7 => "属七和弦",
            Self::Diminished7 => "减七和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordSpec {
    pub root_pc: u8,
    pub quality: ChordQuality,
}

impl ChordSpec {
    pub fn new(root_pc: u8, quality: ChordQuality) -> Result<Self, ChordVoicingError> {
        if root_pc >= 12 {
            return Err(ChordVoicingError::InvalidPitchClass {
                pitch_class: root_pc,
            });
        }
        Ok(Self { root_pc, quality })
    }

    pub fn pitch_class_mask(self) -> u16 {
        rotate_mask_left(self.quality.pitch_class_mask(), self.root_pc)
    }

    pub fn symbol(self) -> String {
        format!(
            "{}{}",
            pitch_class_name(self.root_pc),
            self.quality.symbol_suffix()
        )
    }

    pub fn inversion_pitch_classes(self, inversion: u8) -> Vec<u8> {
        let intervals = self.quality.intervals();
        let len = intervals.len();
        let start = (inversion as usize) % len;
        let mut pcs = Vec::with_capacity(len);
        for offset in 0..len {
            let idx = (start + offset) % len;
            pcs.push((self.root_pc + intervals[idx]) % 12);
        }
        pcs
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub tonic_pc: u8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(tonic_pc: u8, mode: KeyMode) -> Result<Self, ChordVoicingError> {
        if tonic_pc >= 12 {
            return Err(ChordVoicingError::InvalidPitchClass {
                pitch_class: tonic_pc,
            });
        }
        Ok(Self { tonic_pc, mode })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HarmonicFunction {
    Tonic,
    Subdominant,
    Dominant,
    Secondary,
    Chromatic,
}

impl HarmonicFunction {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Tonic => "主功能",
            Self::Subdominant => "下属功能",
            Self::Dominant => "属功能",
            Self::Secondary => "副功能",
            Self::Chromatic => "半音功能",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::Tonic => 1,
            Self::Subdominant => 2,
            Self::Dominant => 3,
            Self::Secondary => 4,
            Self::Chromatic => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordAnalysis {
    pub chord: ChordSpec,
    pub bass_pc: u8,
    pub inversion: u8,
    pub symbol: String,
    pub pitch_class_mask: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordDegreeAnalysis {
    pub analysis: ChordAnalysis,
    pub degree_semitones: u8,
    pub roman_numeral: String,
    pub figure_suffix: &'static str,
    pub harmonic_function: HarmonicFunction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoicingRange {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl VoicingRange {
    pub fn new(min_midi: u8, max_midi: u8) -> Result<Self, ChordVoicingError> {
        if min_midi > max_midi || max_midi > 127 {
            return Err(ChordVoicingError::InvalidRange { min_midi, max_midi });
        }
        Ok(Self { min_midi, max_midi })
    }

    pub const fn default_keyboard() -> Self {
        Self {
            min_midi: 48,
            max_midi: 84,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParallelKind {
    Fifth,
    Octave,
}

impl ParallelKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Fifth => "平行五度",
            Self::Octave => "平行八度",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::Fifth => 1,
            Self::Octave => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelMotionViolation {
    pub lower_voice: usize,
    pub upper_voice: usize,
    pub kind: ParallelKind,
    pub prev_pair: (u8, u8),
    pub next_pair: (u8, u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingTransition {
    pub from_notes: Vec<u8>,
    pub to_notes: Vec<u8>,
    pub total_leap: u32,
    pub max_single_leap: u32,
    pub common_tones: u8,
    pub violations: Vec<ParallelMotionViolation>,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothVoicingCandidate {
    pub notes: Vec<u8>,
    pub inversion: u8,
    pub total_leap: u32,
    pub max_single_leap: u32,
    pub common_tones: u8,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoicingSearchPolicy {
    pub leap_weight: u32,
    pub parallel_fifth_penalty: u32,
    pub parallel_octave_penalty: u32,
}

impl VoicingSearchPolicy {
    pub const fn min_total_leap() -> Self {
        Self {
            leap_weight: 1,
            parallel_fifth_penalty: 0,
            parallel_octave_penalty: 0,
        }
    }

    pub const fn balanced() -> Self {
        Self {
            leap_weight: 1,
            parallel_fifth_penalty: 8,
            parallel_octave_penalty: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionAnalysisSummary {
    pub key: KeySignature,
    pub chord_analyses: Vec<ChordDegreeAnalysis>,
    pub transitions: Vec<VoiceLeadingTransition>,
    pub total_leap_semitones: u32,
    pub max_single_leap: u32,
    pub total_common_tones: u32,
    pub parallel_fifths_count: usize,
    pub parallel_octaves_count: usize,
    pub function_counts: BTreeMap<HarmonicFunction, usize>,
    pub score: u8,
    pub summary_hash: u64,
}

impl ProgressionAnalysisSummary {
    pub const fn grade_label_zh(&self) -> &'static str {
        if self.score >= 90 {
            "极佳"
        } else if self.score >= 75 {
            "良好"
        } else if self.score >= 60 {
            "尚可"
        } else {
            "需改进"
        }
    }
}

pub const fn pitch_class_name(pc: u8) -> &'static str {
    PITCH_CLASS_NAMES[(pc % 12) as usize]
}

pub const fn rotate_mask_left(mask: u16, semitones: u8) -> u16 {
    let shift = (semitones % 12) as u32;
    let masked = mask & MASK_ALL_12;
    if shift == 0 {
        masked
    } else {
        ((masked << shift) | (masked >> (12 - shift))) & MASK_ALL_12
    }
}

fn validate_notes(notes: &[u8]) -> Result<(), ChordVoicingError> {
    if notes.is_empty() {
        return Err(ChordVoicingError::EmptyNotes);
    }
    for &note in notes {
        if note > 127 {
            return Err(ChordVoicingError::MidiNoteOutOfRange { note });
        }
    }
    Ok(())
}

pub fn build_pitch_class_mask(notes: &[u8]) -> Result<u16, ChordVoicingError> {
    validate_notes(notes)?;
    let mut mask = 0_u16;
    for &note in notes {
        mask |= 1_u16 << (note % 12);
    }
    Ok(mask)
}

fn inversion_for_bass(chord: ChordSpec, bass_pc: u8) -> u8 {
    let delta = (bass_pc + 12 - chord.root_pc) % 12;
    for (idx, &interval) in chord.quality.intervals().iter().enumerate() {
        if interval == delta {
            return idx as u8;
        }
    }
    0
}

fn figure_suffix_for(quality: ChordQuality, inversion: u8) -> &'static str {
    if quality.is_seventh() {
        match inversion {
            0 => "7",
            1 => "65",
            2 => "43",
            3 => "42",
            _ => "7",
        }
    } else {
        match inversion {
            0 => "",
            1 => "6",
            2 => "64",
            _ => "",
        }
    }
}

pub fn recognize_chord(notes: &[u8]) -> Result<ChordAnalysis, ChordVoicingError> {
    validate_notes(notes)?;
    let mut sorted = notes.to_vec();
    sorted.sort_unstable();
    let bass_pc = sorted[0] % 12;
    let mask = build_pitch_class_mask(&sorted)?;

    for quality in ChordQuality::ALL {
        let mut candidate_roots = Vec::with_capacity(4);
        for root_pc in 0_u8..12 {
            if rotate_mask_left(quality.pitch_class_mask(), root_pc) == mask {
                candidate_roots.push(root_pc);
            }
        }
        if !candidate_roots.is_empty() {
            let chosen_root = if candidate_roots.contains(&bass_pc) {
                bass_pc
            } else {
                candidate_roots[0]
            };
            let chord = ChordSpec {
                root_pc: chosen_root,
                quality,
            };
            let inversion = inversion_for_bass(chord, bass_pc);
            let symbol = chord.symbol();
            return Ok(ChordAnalysis {
                chord,
                bass_pc,
                inversion,
                symbol,
                pitch_class_mask: mask,
            });
        }
    }

    Err(ChordVoicingError::UnrecognizedChord {
        pitch_class_mask: mask,
    })
}

fn classify_degree(key: KeySignature, chord: ChordSpec) -> (u8, &'static str, HarmonicFunction) {
    let degree = (chord.root_pc + 12 - key.tonic_pc) % 12;
    match (key.mode, degree, chord.quality) {
        (KeyMode::Major, 0, ChordQuality::Major) => (0, "I", HarmonicFunction::Tonic),
        (KeyMode::Major, 2, ChordQuality::Minor) => (2, "ii", HarmonicFunction::Subdominant),
        (KeyMode::Major, 2, ChordQuality::Dominant7) => (2, "V/V", HarmonicFunction::Secondary),
        (KeyMode::Major, 4, ChordQuality::Minor) => (4, "iii", HarmonicFunction::Tonic),
        (KeyMode::Major, 4, ChordQuality::Dominant7) => (4, "V/vi", HarmonicFunction::Secondary),
        (KeyMode::Major, 5, ChordQuality::Major) => (5, "IV", HarmonicFunction::Subdominant),
        (KeyMode::Major, 7, ChordQuality::Major) => (7, "V", HarmonicFunction::Dominant),
        (KeyMode::Major, 7, ChordQuality::Dominant7) => (7, "V", HarmonicFunction::Dominant),
        (KeyMode::Major, 9, ChordQuality::Minor) => (9, "vi", HarmonicFunction::Tonic),
        (KeyMode::Major, 9, ChordQuality::Dominant7) => (9, "V/ii", HarmonicFunction::Secondary),
        (KeyMode::Major, 11, ChordQuality::Diminished7) => (11, "vii°", HarmonicFunction::Dominant),
        (KeyMode::Minor, 0, ChordQuality::Minor) => (0, "i", HarmonicFunction::Tonic),
        (KeyMode::Minor, 0, ChordQuality::Major) => (0, "I", HarmonicFunction::Tonic),
        (KeyMode::Minor, 3, ChordQuality::Major) => (3, "III", HarmonicFunction::Tonic),
        (KeyMode::Minor, 5, ChordQuality::Minor) => (5, "iv", HarmonicFunction::Subdominant),
        (KeyMode::Minor, 7, ChordQuality::Major) => (7, "V", HarmonicFunction::Dominant),
        (KeyMode::Minor, 7, ChordQuality::Dominant7) => (7, "V", HarmonicFunction::Dominant),
        (KeyMode::Minor, 7, ChordQuality::Minor) => (7, "v", HarmonicFunction::Dominant),
        (KeyMode::Minor, 8, ChordQuality::Major) => (8, "VI", HarmonicFunction::Subdominant),
        (KeyMode::Minor, 10, ChordQuality::Major) => (10, "VII", HarmonicFunction::Subdominant),
        (KeyMode::Minor, 11, ChordQuality::Diminished7) => (11, "vii°", HarmonicFunction::Dominant),
        (_, d, ChordQuality::Dominant7) => (d, "V*", HarmonicFunction::Secondary),
        (_, d, ChordQuality::Diminished7) => (d, "°", HarmonicFunction::Chromatic),
        (_, d, ChordQuality::Major) => (d, "M*", HarmonicFunction::Chromatic),
        (_, d, ChordQuality::Minor) => (d, "m*", HarmonicFunction::Chromatic),
    }
}

pub fn recognize_chord_in_key(
    notes: &[u8],
    key: KeySignature,
) -> Result<ChordDegreeAnalysis, ChordVoicingError> {
    if key.tonic_pc >= 12 {
        return Err(ChordVoicingError::InvalidPitchClass {
            pitch_class: key.tonic_pc,
        });
    }
    let mut analysis = recognize_chord(notes)?;
    if analysis.chord.quality == ChordQuality::Diminished7 {
        let leading_pc = (key.tonic_pc + 11) % 12;
        if (analysis.pitch_class_mask & (1_u16 << leading_pc)) != 0 {
            let chord = ChordSpec {
                root_pc: leading_pc,
                quality: ChordQuality::Diminished7,
            };
            analysis.chord = chord;
            analysis.inversion = inversion_for_bass(chord, analysis.bass_pc);
            analysis.symbol = chord.symbol();
        }
    }
    let (degree_semitones, base_roman, harmonic_function) = classify_degree(key, analysis.chord);
    let figure_suffix = figure_suffix_for(analysis.chord.quality, analysis.inversion);
    let roman_numeral = format!("{base_roman}{figure_suffix}");
    Ok(ChordDegreeAnalysis {
        analysis,
        degree_semitones,
        roman_numeral,
        figure_suffix,
        harmonic_function,
    })
}

fn sorted_copy(notes: &[u8]) -> Result<Vec<u8>, ChordVoicingError> {
    validate_notes(notes)?;
    let mut copy = notes.to_vec();
    copy.sort_unstable();
    Ok(copy)
}

pub fn detect_parallel_motions(
    prev: &[u8],
    next: &[u8],
) -> Result<Vec<ParallelMotionViolation>, ChordVoicingError> {
    let p = sorted_copy(prev)?;
    let n = sorted_copy(next)?;
    let shared_voices = p.len().min(n.len());
    let mut violations = Vec::new();
    for i in 0..shared_voices {
        for j in (i + 1)..shared_voices {
            let move_i = i16::from(n[i]) - i16::from(p[i]);
            let move_j = i16::from(n[j]) - i16::from(p[j]);
            let same_dir = (move_i > 0 && move_j > 0) || (move_i < 0 && move_j < 0);
            if !same_dir {
                continue;
            }
            let prev_interval = p[j].abs_diff(p[i]);
            let next_interval = n[j].abs_diff(n[i]);
            if prev_interval > 0 && next_interval > 0 {
                if prev_interval % 12 == 7 && next_interval % 12 == 7 {
                    violations.push(ParallelMotionViolation {
                        lower_voice: i,
                        upper_voice: j,
                        kind: ParallelKind::Fifth,
                        prev_pair: (p[i], p[j]),
                        next_pair: (n[i], n[j]),
                    });
                } else if prev_interval % 12 == 0 && next_interval % 12 == 0 {
                    violations.push(ParallelMotionViolation {
                        lower_voice: i,
                        upper_voice: j,
                        kind: ParallelKind::Octave,
                        prev_pair: (p[i], p[j]),
                        next_pair: (n[i], n[j]),
                    });
                }
            }
        }
    }
    Ok(violations)
}

fn measure_leap_metrics(prev: &[u8], next: &[u8]) -> (u32, u32) {
    if prev.len() == next.len() {
        let mut total = 0_u32;
        let mut max_leap = 0_u32;
        for (&a, &b) in prev.iter().zip(next.iter()) {
            let d = u32::from(a.abs_diff(b));
            total += d;
            if d > max_leap {
                max_leap = d;
            }
        }
        return (total, max_leap);
    }

    let (longer, shorter) = if prev.len() >= next.len() {
        (prev, next)
    } else {
        (next, prev)
    };
    let mut total = 0_u32;
    let mut max_leap = 0_u32;
    for &note in longer {
        let mut best = u32::MAX;
        for &target in shorter {
            let d = u32::from(note.abs_diff(target));
            if d < best {
                best = d;
            }
        }
        if best < u32::MAX {
            total += best;
            if best > max_leap {
                max_leap = best;
            }
        }
    }
    (total, max_leap)
}

fn count_common_tones(prev: &[u8], next: &[u8]) -> u8 {
    let mut p_mask = 0_u16;
    for &note in prev {
        p_mask |= 1_u16 << (note % 12);
    }
    let mut n_mask = 0_u16;
    for &note in next {
        n_mask |= 1_u16 << (note % 12);
    }
    (p_mask & n_mask).count_ones() as u8
}

pub fn evaluate_transition(
    prev: &[u8],
    next: &[u8],
) -> Result<VoiceLeadingTransition, ChordVoicingError> {
    let from_notes = sorted_copy(prev)?;
    let to_notes = sorted_copy(next)?;
    let (total_leap, max_single_leap) = measure_leap_metrics(&from_notes, &to_notes);
    let common_tones = count_common_tones(&from_notes, &to_notes);
    let violations = detect_parallel_motions(&from_notes, &to_notes)?;
    let mut parallel_fifths = 0_usize;
    let mut parallel_octaves = 0_usize;
    for v in &violations {
        match v.kind {
            ParallelKind::Fifth => parallel_fifths += 1,
            ParallelKind::Octave => parallel_octaves += 1,
        }
    }
    Ok(VoiceLeadingTransition {
        from_notes,
        to_notes,
        total_leap,
        max_single_leap,
        common_tones,
        violations,
        parallel_fifths,
        parallel_octaves,
    })
}

pub fn build_close_voicing(
    chord: ChordSpec,
    inversion: u8,
    base_octave: u8,
) -> Result<Vec<u8>, ChordVoicingError> {
    if chord.root_pc >= 12 {
        return Err(ChordVoicingError::InvalidPitchClass {
            pitch_class: chord.root_pc,
        });
    }
    if base_octave > 9 {
        return Err(ChordVoicingError::InvalidOctave {
            octave: base_octave,
        });
    }
    let pcs = chord.inversion_pitch_classes(inversion);
    let mut notes = Vec::with_capacity(pcs.len());
    let base_midi = u16::from(base_octave + 1) * 12;
    let first = base_midi + u16::from(pcs[0]);
    if first > 127 {
        return Err(ChordVoicingError::MidiNoteOutOfRange {
            note: first.min(255) as u8,
        });
    }
    notes.push(first as u8);
    let mut prev_midi = first;
    for &pc in pcs.iter().skip(1) {
        let mut midi = (prev_midi / 12) * 12 + u16::from(pc);
        if midi <= prev_midi {
            midi += 12;
        }
        if midi > 127 {
            return Err(ChordVoicingError::MidiNoteOutOfRange {
                note: midi.min(255) as u8,
            });
        }
        notes.push(midi as u8);
        prev_midi = midi;
    }
    Ok(notes)
}

pub fn collect_inversion_candidates(
    chord: ChordSpec,
    range: VoicingRange,
) -> Result<Vec<(u8, Vec<u8>)>, ChordVoicingError> {
    if chord.root_pc >= 12 {
        return Err(ChordVoicingError::InvalidPitchClass {
            pitch_class: chord.root_pc,
        });
    }
    if range.min_midi > range.max_midi || range.max_midi > 127 {
        return Err(ChordVoicingError::InvalidRange {
            min_midi: range.min_midi,
            max_midi: range.max_midi,
        });
    }
    let inv_count = chord.quality.note_count() as u8;
    let mut candidates = Vec::new();
    for inv in 0..inv_count {
        for base_octave in 0_u8..=9 {
            let Ok(notes) = build_close_voicing(chord, inv, base_octave) else {
                continue;
            };
            let fits = notes
                .first()
                .zip(notes.last())
                .is_some_and(|(&lo, &hi)| lo >= range.min_midi && hi <= range.max_midi);
            if fits {
                candidates.push((inv, notes));
            }
        }
    }
    if candidates.is_empty() {
        return Err(ChordVoicingError::NoCandidateVoicing {
            min_midi: range.min_midi,
            max_midi: range.max_midi,
        });
    }
    Ok(candidates)
}

pub fn search_smooth_inversion(
    prev: &[u8],
    target: ChordSpec,
    range: VoicingRange,
) -> Result<SmoothVoicingCandidate, ChordVoicingError> {
    search_smooth_inversion_with_policy(prev, target, range, VoicingSearchPolicy::min_total_leap())
}

pub fn search_smooth_inversion_with_policy(
    prev: &[u8],
    target: ChordSpec,
    range: VoicingRange,
    policy: VoicingSearchPolicy,
) -> Result<SmoothVoicingCandidate, ChordVoicingError> {
    let prev_sorted = sorted_copy(prev)?;
    let candidates = collect_inversion_candidates(target, range)?;
    let mut best: Option<((u64, u32, u8, u32), SmoothVoicingCandidate)> = None;

    for (inversion, notes) in candidates {
        let transition = evaluate_transition(&prev_sorted, &notes)?;
        let parallel_penalty = (transition.parallel_fifths as u64)
            * u64::from(policy.parallel_fifth_penalty)
            + (transition.parallel_octaves as u64) * u64::from(policy.parallel_octave_penalty);
        let weighted_cost =
            u64::from(transition.total_leap) * u64::from(policy.leap_weight) + parallel_penalty;
        let pitch_sum: u32 = notes.iter().map(|&n| u32::from(n)).sum();
        let key = (
            weighted_cost,
            transition.max_single_leap,
            inversion,
            pitch_sum,
        );
        let candidate = SmoothVoicingCandidate {
            notes,
            inversion,
            total_leap: transition.total_leap,
            max_single_leap: transition.max_single_leap,
            common_tones: transition.common_tones,
            parallel_fifths: transition.parallel_fifths,
            parallel_octaves: transition.parallel_octaves,
        };
        let replace = match &best {
            None => true,
            Some((best_key, _)) => key < *best_key,
        };
        if replace {
            best = Some((key, candidate));
        }
    }

    match best {
        Some((_, candidate)) => Ok(candidate),
        None => Err(ChordVoicingError::NoCandidateVoicing {
            min_midi: range.min_midi,
            max_midi: range.max_midi,
        }),
    }
}

pub fn voice_progression(
    chords: &[ChordSpec],
    initial_octave: u8,
    range: VoicingRange,
    policy: VoicingSearchPolicy,
) -> Result<Vec<SmoothVoicingCandidate>, ChordVoicingError> {
    if chords.is_empty() {
        return Err(ChordVoicingError::EmptyProgression);
    }
    let first_notes = build_close_voicing(chords[0], 0, initial_octave)?;
    let first_fits = first_notes
        .first()
        .zip(first_notes.last())
        .is_some_and(|(&lo, &hi)| lo >= range.min_midi && hi <= range.max_midi);
    let initial_notes = if first_fits {
        first_notes
    } else {
        let candidates = collect_inversion_candidates(chords[0], range)?;
        candidates[0].1.clone()
    };

    let mut result = Vec::with_capacity(chords.len());
    result.push(SmoothVoicingCandidate {
        notes: initial_notes,
        inversion: 0,
        total_leap: 0,
        max_single_leap: 0,
        common_tones: chords[0].quality.note_count() as u8,
        parallel_fifths: 0,
        parallel_octaves: 0,
    });

    for &chord in chords.iter().skip(1) {
        let prev_notes = result[result.len() - 1].notes.clone();
        let next = search_smooth_inversion_with_policy(&prev_notes, chord, range, policy)?;
        result.push(next);
    }
    Ok(result)
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}

fn compute_score(
    total_leap: u32,
    max_single_leap: u32,
    transition_count: usize,
    parallel_fifths: usize,
    parallel_octaves: usize,
) -> u8 {
    let mut penalty = 0_u32;
    penalty = penalty.saturating_add((parallel_fifths as u32).saturating_mul(15));
    penalty = penalty.saturating_add((parallel_octaves as u32).saturating_mul(15));
    if transition_count > 0 {
        let avg_leap_x10 = (total_leap.saturating_mul(10)) / (transition_count as u32);
        if avg_leap_x10 > 40 {
            penalty = penalty.saturating_add((avg_leap_x10 - 40) / 3);
        }
    }
    if max_single_leap > 7 {
        penalty = penalty.saturating_add((max_single_leap - 7).saturating_mul(2));
    }
    100_u32.saturating_sub(penalty).min(100) as u8
}

pub fn analyze_progression(
    key: KeySignature,
    voicings: &[Vec<u8>],
) -> Result<ProgressionAnalysisSummary, ChordVoicingError> {
    if key.tonic_pc >= 12 {
        return Err(ChordVoicingError::InvalidPitchClass {
            pitch_class: key.tonic_pc,
        });
    }
    if voicings.is_empty() {
        return Err(ChordVoicingError::EmptyProgression);
    }

    let mut chord_analyses = Vec::with_capacity(voicings.len());
    let mut function_counts = BTreeMap::new();
    for voicing in voicings {
        let deg = recognize_chord_in_key(voicing, key)?;
        let count = function_counts.entry(deg.harmonic_function).or_insert(0);
        *count += 1;
        chord_analyses.push(deg);
    }

    let mut transitions = Vec::with_capacity(voicings.len().saturating_sub(1));
    let mut total_leap_semitones = 0_u32;
    let mut max_single_leap = 0_u32;
    let mut total_common_tones = 0_u32;
    let mut parallel_fifths_count = 0_usize;
    let mut parallel_octaves_count = 0_usize;

    for pair in voicings.windows(2) {
        let tr = evaluate_transition(&pair[0], &pair[1])?;
        total_leap_semitones = total_leap_semitones.saturating_add(tr.total_leap);
        if tr.max_single_leap > max_single_leap {
            max_single_leap = tr.max_single_leap;
        }
        total_common_tones = total_common_tones.saturating_add(u32::from(tr.common_tones));
        parallel_fifths_count += tr.parallel_fifths;
        parallel_octaves_count += tr.parallel_octaves;
        transitions.push(tr);
    }

    let score = compute_score(
        total_leap_semitones,
        max_single_leap,
        transitions.len(),
        parallel_fifths_count,
        parallel_octaves_count,
    );

    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_byte(hash, key.tonic_pc);
    hash = fnv1a_byte(
        hash,
        match key.mode {
            KeyMode::Major => 0,
            KeyMode::Minor => 1,
        },
    );
    for deg in &chord_analyses {
        hash = fnv1a_byte(hash, deg.analysis.chord.root_pc);
        hash = fnv1a_byte(hash, deg.analysis.inversion);
        hash = fnv1a_byte(hash, deg.harmonic_function.tag_byte());
        hash = fnv1a_bytes(hash, deg.roman_numeral.as_bytes());
    }
    for tr in &transitions {
        hash = fnv1a_u32(hash, tr.total_leap);
        hash = fnv1a_u32(hash, tr.max_single_leap);
        hash = fnv1a_byte(hash, tr.common_tones);
        for v in &tr.violations {
            hash = fnv1a_byte(hash, v.kind.tag_byte());
            hash = fnv1a_byte(hash, v.lower_voice as u8);
            hash = fnv1a_byte(hash, v.upper_voice as u8);
        }
    }
    hash = fnv1a_byte(hash, score);

    Ok(ProgressionAnalysisSummary {
        key,
        chord_analyses,
        transitions,
        total_leap_semitones,
        max_single_leap,
        total_common_tones,
        parallel_fifths_count,
        parallel_octaves_count,
        function_counts,
        score,
        summary_hash: hash,
    })
}
