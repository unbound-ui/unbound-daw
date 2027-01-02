use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_VOICES: usize = 8;
const MIN_MIDI_NOTE: u8 = 0;
const MAX_MIDI_NOTE: u8 = 127;
const LOW_REGISTER_CUTOFF: u8 = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceLeadingError {
    EmptyChordNotes,
    TooManyVoices {
        count: usize,
        max_voices: usize,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidPitchClass {
        pc: u8,
    },
    InvalidInversion {
        inversion: usize,
        voice_count: usize,
    },
    DropRequiresFourVoices {
        layout_name: String,
        voice_count: usize,
    },
    InvalidVoiceRange {
        min_note: u8,
        max_note: u8,
    },
    VoiceRangeUnreachable {
        pitch_class: u8,
        min_note: u8,
        max_note: u8,
    },
    NoteOverflow {
        base_note: u8,
        shift: i16,
    },
    InvalidWeightConfig {
        reason: String,
    },
    NoValidCandidate,
    EmptyProgression,
}

impl fmt::Display for VoiceLeadingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordNotes => write!(f, "和弦音符列表不能为空"),
            Self::TooManyVoices { count, max_voices } => {
                write!(f, "和弦声部数量 {} 超过上限 {}", count, max_voices)
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高 {} 超出合法范围 0..=127", note)
            }
            Self::InvalidPitchClass { pc } => {
                write!(f, "音级编号 {} 超出合法范围 0..=11", pc)
            }
            Self::InvalidInversion {
                inversion,
                voice_count,
            } => write!(f, "转位索引 {} 超过声部数量 {}", inversion, voice_count),
            Self::DropRequiresFourVoices {
                layout_name,
                voice_count,
            } => write!(
                f,
                "开放排列 {} 至少需要 4 个声部，当前仅有 {} 个声部",
                layout_name, voice_count
            ),
            Self::InvalidVoiceRange { min_note, max_note } => {
                write!(f, "音域上下界非法：下界 {} 大于上界 {}", min_note, max_note)
            }
            Self::VoiceRangeUnreachable {
                pitch_class,
                min_note,
                max_note,
            } => write!(
                f,
                "音域 {}..={} 内无法容纳目标音级 {}",
                min_note, max_note, pitch_class
            ),
            Self::NoteOverflow { base_note, shift } => {
                write!(f, "音高 {} 移位 {} 半音后越界 0..=127", base_note, shift)
            }
            Self::InvalidWeightConfig { reason } => {
                write!(f, "声部连接权重配置非法：{}", reason)
            }
            Self::NoValidCandidate => write!(f, "在当前音域与声部约束下未找到合法排列"),
            Self::EmptyProgression => write!(f, "和弦进行序列不能为空"),
        }
    }
}

impl Error for VoiceLeadingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Major6,
    Minor6,
    Sus2,
    Sus4,
    Dominant9,
    Major9,
    Minor9,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Major6 => &[0, 4, 7, 9],
            Self::Minor6 => &[0, 3, 7, 9],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Dominant9 => &[0, 4, 7, 10, 14],
            Self::Major9 => &[0, 4, 7, 11, 14],
            Self::Minor9 => &[0, 3, 7, 10, 14],
        }
    }

    pub fn display_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Major7 => "maj7",
            Self::Dominant7 => "7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::Major6 => "6",
            Self::Minor6 => "m6",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Dominant9 => "9",
            Self::Major9 => "maj9",
            Self::Minor9 => "m9",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSpec {
    pub root_pc: u8,
    pub quality: ChordQuality,
    pub bass_override_pc: Option<u8>,
}

impl ChordSpec {
    pub fn new(root_pc: u8, quality: ChordQuality) -> Result<Self, VoiceLeadingError> {
        let spec = Self {
            root_pc,
            quality,
            bass_override_pc: None,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn with_bass(
        root_pc: u8,
        quality: ChordQuality,
        bass_pc: u8,
    ) -> Result<Self, VoiceLeadingError> {
        let spec = Self {
            root_pc,
            quality,
            bass_override_pc: Some(bass_pc),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        if self.root_pc > 11 {
            return Err(VoiceLeadingError::InvalidPitchClass { pc: self.root_pc });
        }
        if let Some(bass) = self.bass_override_pc
            && bass > 11
        {
            return Err(VoiceLeadingError::InvalidPitchClass { pc: bass });
        }
        Ok(())
    }

    pub fn pitch_classes(&self) -> Result<Vec<u8>, VoiceLeadingError> {
        self.validate()?;
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for interval in self.quality.intervals() {
            let pc = (self.root_pc + (*interval % 12)) % 12;
            if seen.insert(pc) {
                out.push(pc);
            }
        }
        Ok(out)
    }

    pub fn chord_mask(&self) -> Result<u16, VoiceLeadingError> {
        self.validate()?;
        let mut mask = 0_u16;
        for interval in self.quality.intervals() {
            let pc = (self.root_pc + (*interval % 12)) % 12;
            mask |= 1_u16 << pc;
        }
        Ok(mask)
    }

    pub fn symbol(&self) -> Result<String, VoiceLeadingError> {
        self.validate()?;
        let root = pitch_class_name(self.root_pc)?;
        if let Some(bass) = self.bass_override_pc {
            let bass_name = pitch_class_name(bass)?;
            Ok(format!(
                "{}{}/{}",
                root,
                self.quality.display_suffix(),
                bass_name
            ))
        } else {
            Ok(format!("{}{}", root, self.quality.display_suffix()))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingLayout {
    ClosePosition,
    Drop2,
    Drop3,
    Drop2And4,
    SpreadOpen,
}

impl VoicingLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::ClosePosition => "ClosePosition",
            Self::Drop2 => "Drop2",
            Self::Drop3 => "Drop3",
            Self::Drop2And4 => "Drop2And4",
            Self::SpreadOpen => "SpreadOpen",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceRegisterConstraint {
    pub min_note: u8,
    pub max_note: u8,
    pub enforce_strict_ascending: bool,
    pub min_bass_gap_semitones: u8,
    pub max_adjacent_gap_semitones: u8,
    pub max_leap_semitones: u8,
    pub preferred_center_note: u8,
}

impl VoiceRegisterConstraint {
    pub fn default_piano() -> Self {
        Self {
            min_note: 40,
            max_note: 84,
            enforce_strict_ascending: true,
            min_bass_gap_semitones: 3,
            max_adjacent_gap_semitones: 16,
            max_leap_semitones: 9,
            preferred_center_note: 60,
        }
    }

    pub fn default_pad() -> Self {
        Self {
            min_note: 48,
            max_note: 79,
            enforce_strict_ascending: true,
            min_bass_gap_semitones: 4,
            max_adjacent_gap_semitones: 12,
            max_leap_semitones: 7,
            preferred_center_note: 64,
        }
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        if self.min_note > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote {
                note: self.min_note,
            });
        }
        if self.max_note > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote {
                note: self.max_note,
            });
        }
        if self.min_note > self.max_note {
            return Err(VoiceLeadingError::InvalidVoiceRange {
                min_note: self.min_note,
                max_note: self.max_note,
            });
        }
        if self.preferred_center_note < self.min_note || self.preferred_center_note > self.max_note
        {
            return Err(VoiceLeadingError::InvalidMidiNote {
                note: self.preferred_center_note,
            });
        }
        if self.max_adjacent_gap_semitones == 0 {
            return Err(VoiceLeadingError::InvalidWeightConfig {
                reason: String::from("相邻声部最大跨度必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingWeights {
    pub total_motion_weight: u32,
    pub max_leap_penalty_weight: u32,
    pub common_tone_bonus: u32,
    pub parallel_fifth_penalty: u32,
    pub parallel_octave_penalty: u32,
    pub contrary_motion_bonus: u32,
    pub voice_crossing_penalty: u32,
    pub center_drift_weight: u32,
    pub low_interval_limit_penalty: u32,
}

impl VoiceLeadingWeights {
    pub fn default_balanced() -> Self {
        Self {
            total_motion_weight: 10,
            max_leap_penalty_weight: 14,
            common_tone_bonus: 8,
            parallel_fifth_penalty: 120,
            parallel_octave_penalty: 140,
            contrary_motion_bonus: 4,
            voice_crossing_penalty: 200,
            center_drift_weight: 2,
            low_interval_limit_penalty: 90,
        }
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        if self.total_motion_weight == 0 && self.max_leap_penalty_weight == 0 {
            return Err(VoiceLeadingError::InvalidWeightConfig {
                reason: String::from("总位移权重与最大跳进惩罚不能同时为 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMotionMetrics {
    pub per_voice_deltas: Vec<i16>,
    pub total_semitone_motion: u32,
    pub max_single_leap: u16,
    pub common_tones_retained: usize,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
    pub contrary_motion_pairs: usize,
    pub voice_crossings: usize,
    pub low_interval_violations: usize,
    pub total_cost: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingSolution {
    pub chord_symbol: String,
    pub notes: Vec<u8>,
    pub inversion_used: usize,
    pub layout_used: VoicingLayout,
    pub metrics: VoiceMotionMetrics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionReport {
    pub steps: Vec<VoicingSolution>,
    pub total_motion: u32,
    pub average_motion_x100: u32,
    pub total_common_tones: usize,
    pub total_parallel_fifths: usize,
    pub total_parallel_octaves: usize,
    pub layout_histogram: BTreeMap<String, usize>,
    pub pitch_class_histogram: BTreeMap<u8, usize>,
}

pub fn pitch_class_name(pc: u8) -> Result<&'static str, VoiceLeadingError> {
    match pc {
        0 => Ok("C"),
        1 => Ok("C#"),
        2 => Ok("D"),
        3 => Ok("D#"),
        4 => Ok("E"),
        5 => Ok("F"),
        6 => Ok("F#"),
        7 => Ok("G"),
        8 => Ok("G#"),
        9 => Ok("A"),
        10 => Ok("A#"),
        11 => Ok("B"),
        _ => Err(VoiceLeadingError::InvalidPitchClass { pc }),
    }
}

pub fn format_midi_note(note: u8) -> Result<String, VoiceLeadingError> {
    if note > MAX_MIDI_NOTE {
        return Err(VoiceLeadingError::InvalidMidiNote { note });
    }
    let name = pitch_class_name(note % 12)?;
    let octave = (note / 12) as i8 - 1;
    Ok(format!("{}{}", name, octave))
}

fn validate_notes(notes: &[u8]) -> Result<(), VoiceLeadingError> {
    if notes.is_empty() {
        return Err(VoiceLeadingError::EmptyChordNotes);
    }
    if notes.len() > MAX_VOICES {
        return Err(VoiceLeadingError::TooManyVoices {
            count: notes.len(),
            max_voices: MAX_VOICES,
        });
    }
    for note in notes {
        if *note > MAX_MIDI_NOTE {
            return Err(VoiceLeadingError::InvalidMidiNote { note: *note });
        }
    }
    Ok(())
}

fn shift_note_checked(note: u8, shift: i16) -> Result<u8, VoiceLeadingError> {
    let candidate = i16::from(note) + shift;
    if candidate < i16::from(MIN_MIDI_NOTE) || candidate > i16::from(MAX_MIDI_NOTE) {
        return Err(VoiceLeadingError::NoteOverflow {
            base_note: note,
            shift,
        });
    }
    Ok(candidate as u8)
}

pub fn invert_close_voicing(notes: &[u8], inversion: usize) -> Result<Vec<u8>, VoiceLeadingError> {
    validate_notes(notes)?;
    if inversion >= notes.len() {
        return Err(VoiceLeadingError::InvalidInversion {
            inversion,
            voice_count: notes.len(),
        });
    }
    let mut sorted = notes.to_vec();
    sorted.sort_unstable();
    for _ in 0..inversion {
        let lowest = sorted.remove(0);
        let raised = shift_note_checked(lowest, 12)?;
        sorted.push(raised);
    }
    sorted.sort_unstable();
    Ok(sorted)
}

pub fn apply_voicing_layout(
    notes: &[u8],
    layout: VoicingLayout,
) -> Result<Vec<u8>, VoiceLeadingError> {
    validate_notes(notes)?;
    let mut sorted = notes.to_vec();
    sorted.sort_unstable();
    let len = sorted.len();
    match layout {
        VoicingLayout::ClosePosition => Ok(sorted),
        VoicingLayout::Drop2 => {
            if len < 4 {
                return Err(VoiceLeadingError::DropRequiresFourVoices {
                    layout_name: String::from(layout.label()),
                    voice_count: len,
                });
            }
            let idx = len - 2;
            sorted[idx] = shift_note_checked(sorted[idx], -12)?;
            sorted.sort_unstable();
            Ok(sorted)
        }
        VoicingLayout::Drop3 => {
            if len < 4 {
                return Err(VoiceLeadingError::DropRequiresFourVoices {
                    layout_name: String::from(layout.label()),
                    voice_count: len,
                });
            }
            let idx = len - 3;
            sorted[idx] = shift_note_checked(sorted[idx], -12)?;
            sorted.sort_unstable();
            Ok(sorted)
        }
        VoicingLayout::Drop2And4 => {
            if len < 4 {
                return Err(VoiceLeadingError::DropRequiresFourVoices {
                    layout_name: String::from(layout.label()),
                    voice_count: len,
                });
            }
            let idx_two = len - 2;
            let idx_four = len - 4;
            sorted[idx_two] = shift_note_checked(sorted[idx_two], -12)?;
            sorted[idx_four] = shift_note_checked(sorted[idx_four], -12)?;
            sorted.sort_unstable();
            Ok(sorted)
        }
        VoicingLayout::SpreadOpen => {
            if len >= 2 && sorted[0] >= 12 {
                sorted[0] = shift_note_checked(sorted[0], -12)?;
            }
            if len >= 3 && sorted[len - 1] <= 115 {
                let top_idx = len - 1;
                if sorted[top_idx] - sorted[top_idx - 1] < 5 {
                    sorted[top_idx] = shift_note_checked(sorted[top_idx], 12)?;
                }
            }
            sorted.sort_unstable();
            Ok(sorted)
        }
    }
}

pub fn build_chord_voicing(
    chord: &ChordSpec,
    base_octave: u8,
    inversion: usize,
    layout: VoicingLayout,
) -> Result<Vec<u8>, VoiceLeadingError> {
    chord.validate()?;
    let intervals = chord.quality.intervals();
    if inversion >= intervals.len() {
        return Err(VoiceLeadingError::InvalidInversion {
            inversion,
            voice_count: intervals.len(),
        });
    }
    let root_midi_i16 = (i16::from(base_octave) + 1) * 12 + i16::from(chord.root_pc);
    if root_midi_i16 < i16::from(MIN_MIDI_NOTE) || root_midi_i16 > i16::from(MAX_MIDI_NOTE) {
        return Err(VoiceLeadingError::InvalidMidiNote {
            note: root_midi_i16.clamp(0, 127) as u8,
        });
    }
    let root_midi = root_midi_i16 as u8;
    let mut close = Vec::with_capacity(intervals.len());
    for interval in intervals {
        close.push(shift_note_checked(root_midi, i16::from(*interval))?);
    }
    let inverted = invert_close_voicing(&close, inversion)?;
    let mut voiced = apply_voicing_layout(&inverted, layout)?;
    if let Some(bass_pc) = chord.bass_override_pc
        && let Some(first) = voiced.first_mut()
    {
        let diff = (i16::from(bass_pc) - i16::from(*first % 12)).rem_euclid(12);
        let candidate_down = i16::from(*first) - ((12 - diff) % 12);
        if candidate_down >= i16::from(MIN_MIDI_NOTE) {
            *first = candidate_down as u8;
        }
    }
    voiced.sort_unstable();
    Ok(voiced)
}

fn count_voice_crossings(notes: &[u8]) -> usize {
    let mut crossings = 0_usize;
    for pair in notes.windows(2) {
        if pair[0] > pair[1] {
            crossings += 1;
        }
    }
    crossings
}

fn count_low_interval_violations(notes: &[u8], min_bass_gap: u8) -> usize {
    let mut violations = 0_usize;
    for pair in notes.windows(2) {
        if pair[0] < LOW_REGISTER_CUTOFF && pair[1].saturating_sub(pair[0]) < min_bass_gap {
            violations += 1;
        }
    }
    violations
}

fn mean_note_distance(notes: &[u8], center: u8) -> u32 {
    if notes.is_empty() {
        return 0;
    }
    let sum: u32 = notes.iter().map(|n| u32::from(*n)).sum();
    let avg = sum / (notes.len() as u32);
    avg.abs_diff(u32::from(center))
}

pub fn analyze_voice_leading(
    prev: &[u8],
    next: &[u8],
    constraint: &VoiceRegisterConstraint,
    weights: &VoiceLeadingWeights,
) -> Result<VoiceMotionMetrics, VoiceLeadingError> {
    constraint.validate()?;
    weights.validate()?;
    validate_notes(next)?;
    if !prev.is_empty() {
        validate_notes(prev)?;
    }

    let voice_crossings = count_voice_crossings(next);
    let low_interval_violations =
        count_low_interval_violations(next, constraint.min_bass_gap_semitones);
    let center_drift = mean_note_distance(next, constraint.preferred_center_note);

    if prev.is_empty() {
        let total_cost = i64::from(voice_crossings as u32 * weights.voice_crossing_penalty)
            + i64::from(low_interval_violations as u32 * weights.low_interval_limit_penalty)
            + i64::from(center_drift * weights.center_drift_weight);
        return Ok(VoiceMotionMetrics {
            per_voice_deltas: vec![0; next.len()],
            total_semitone_motion: 0,
            max_single_leap: 0,
            common_tones_retained: 0,
            parallel_fifths: 0,
            parallel_octaves: 0,
            contrary_motion_pairs: 0,
            voice_crossings,
            low_interval_violations,
            total_cost,
        });
    }

    let pairs = prev.len().min(next.len());
    let mut deltas = Vec::with_capacity(pairs);
    let mut total_motion = 0_u32;
    let mut max_leap = 0_u16;
    let mut common_tones = 0_usize;

    for i in 0..pairs {
        let delta = i16::from(next[i]) - i16::from(prev[i]);
        deltas.push(delta);
        let abs_delta = delta.unsigned_abs();
        total_motion += u32::from(abs_delta);
        if abs_delta > max_leap {
            max_leap = abs_delta;
        }
        if delta == 0 {
            common_tones += 1;
        }
    }

    let mut parallel_fifths = 0_usize;
    let mut parallel_octaves = 0_usize;
    let mut contrary_pairs = 0_usize;

    for i in 0..pairs {
        for j in (i + 1)..pairs {
            let d1 = deltas[i];
            let d2 = deltas[j];
            if d1 != 0 && d2 != 0 && (d1 > 0) != (d2 > 0) {
                contrary_pairs += 1;
            }
            if d1 != 0 && d2 != 0 && (d1 > 0) == (d2 > 0) {
                let prev_interval = prev[i].abs_diff(prev[j]) % 12;
                let next_interval = next[i].abs_diff(next[j]) % 12;
                if prev_interval == 7 && next_interval == 7 {
                    parallel_fifths += 1;
                }
                if prev_interval == 0 && next_interval == 0 {
                    parallel_octaves += 1;
                }
            }
        }
    }

    let leap_excess = u32::from(max_leap.saturating_sub(u16::from(constraint.max_leap_semitones)));
    let total_cost = i64::from(total_motion * weights.total_motion_weight)
        + i64::from(u32::from(max_leap) * weights.max_leap_penalty_weight)
        + i64::from(leap_excess * 25)
        + i64::from(parallel_fifths as u32 * weights.parallel_fifth_penalty)
        + i64::from(parallel_octaves as u32 * weights.parallel_octave_penalty)
        + i64::from(voice_crossings as u32 * weights.voice_crossing_penalty)
        + i64::from(low_interval_violations as u32 * weights.low_interval_limit_penalty)
        + i64::from(center_drift * weights.center_drift_weight)
        - i64::from(common_tones as u32 * weights.common_tone_bonus)
        - i64::from(contrary_pairs as u32 * weights.contrary_motion_bonus);

    Ok(VoiceMotionMetrics {
        per_voice_deltas: deltas,
        total_semitone_motion: total_motion,
        max_single_leap: max_leap,
        common_tones_retained: common_tones,
        parallel_fifths,
        parallel_octaves,
        contrary_motion_pairs: contrary_pairs,
        voice_crossings,
        low_interval_violations,
        total_cost,
    })
}

fn fits_register_and_gaps(notes: &[u8], constraint: &VoiceRegisterConstraint) -> bool {
    if notes.is_empty() {
        return false;
    }
    for n in notes {
        if *n < constraint.min_note || *n > constraint.max_note {
            return false;
        }
    }
    if constraint.enforce_strict_ascending {
        for pair in notes.windows(2) {
            if pair[0] >= pair[1] {
                return false;
            }
        }
    }
    for pair in notes.windows(2) {
        if pair[1].saturating_sub(pair[0]) > constraint.max_adjacent_gap_semitones {
            return false;
        }
    }
    true
}

pub fn solve_next_voicing(
    prev: &[u8],
    chord: &ChordSpec,
    layout: VoicingLayout,
    constraint: &VoiceRegisterConstraint,
    weights: &VoiceLeadingWeights,
) -> Result<VoicingSolution, VoiceLeadingError> {
    chord.validate()?;
    constraint.validate()?;
    weights.validate()?;
    if !prev.is_empty() {
        validate_notes(prev)?;
    }

    let intervals = chord.quality.intervals();
    let effective_layout = if intervals.len() < 4
        && matches!(
            layout,
            VoicingLayout::Drop2 | VoicingLayout::Drop3 | VoicingLayout::Drop2And4
        ) {
        VoicingLayout::ClosePosition
    } else {
        layout
    };

    let min_oct = (constraint.min_note / 12).saturating_sub(1);
    let max_oct = (constraint.max_note / 12).saturating_add(1).min(9);

    let mut seen = BTreeSet::new();
    let mut best: Option<VoicingSolution> = None;
    let symbol = chord.symbol()?;

    for inv in 0..intervals.len() {
        for oct in min_oct..=max_oct {
            let Ok(base_notes) = build_chord_voicing(chord, oct, inv, effective_layout) else {
                continue;
            };
            if !fits_register_and_gaps(&base_notes, constraint) {
                continue;
            }
            if !seen.insert(base_notes.clone()) {
                continue;
            }
            let metrics = analyze_voice_leading(prev, &base_notes, constraint, weights)?;
            let replace = match &best {
                None => true,
                Some(current) => {
                    metrics.total_cost < current.metrics.total_cost
                        || (metrics.total_cost == current.metrics.total_cost
                            && base_notes < current.notes)
                }
            };
            if replace {
                best = Some(VoicingSolution {
                    chord_symbol: symbol.clone(),
                    notes: base_notes,
                    inversion_used: inv,
                    layout_used: effective_layout,
                    metrics,
                });
            }
        }
    }

    best.ok_or(VoiceLeadingError::NoValidCandidate)
}

pub fn solve_progression(
    chords: &[ChordSpec],
    layout: VoicingLayout,
    constraint: &VoiceRegisterConstraint,
    weights: &VoiceLeadingWeights,
) -> Result<ProgressionReport, VoiceLeadingError> {
    if chords.is_empty() {
        return Err(VoiceLeadingError::EmptyProgression);
    }
    constraint.validate()?;
    weights.validate()?;

    let mut steps = Vec::with_capacity(chords.len());
    let mut prev: Vec<u8> = Vec::new();
    let mut total_motion = 0_u32;
    let mut total_common_tones = 0_usize;
    let mut total_parallel_fifths = 0_usize;
    let mut total_parallel_octaves = 0_usize;
    let mut layout_histogram = BTreeMap::new();
    let mut pitch_class_histogram = BTreeMap::new();

    for chord in chords {
        let sol = solve_next_voicing(&prev, chord, layout, constraint, weights)?;
        total_motion += sol.metrics.total_semitone_motion;
        total_common_tones += sol.metrics.common_tones_retained;
        total_parallel_fifths += sol.metrics.parallel_fifths;
        total_parallel_octaves += sol.metrics.parallel_octaves;
        *layout_histogram
            .entry(String::from(sol.layout_used.label()))
            .or_insert(0) += 1;
        for note in &sol.notes {
            *pitch_class_histogram.entry(*note % 12).or_insert(0) += 1;
        }
        prev = sol.notes.clone();
        steps.push(sol);
    }

    let transitions = steps.len().saturating_sub(1) as u32;
    let average_motion_x100 = if transitions == 0 {
        0
    } else {
        total_motion * 100 / transitions
    };

    Ok(ProgressionReport {
        steps,
        total_motion,
        average_motion_x100,
        total_common_tones,
        total_parallel_fifths,
        total_parallel_octaves,
        layout_histogram,
        pitch_class_histogram,
    })
}

#[cfg(test)]
mod tests;
