use std::error::Error;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MAX_PITCH_CLASS: u8 = 11;
const MIN_BASE_OCTAVE: i8 = -1;
const MAX_BASE_OCTAVE: i8 = 9;
const OCTAVE_SEMITONES: i16 = 12;
const PERFECT_FIFTH_CLASS: u8 = 7;
const OCTAVE_CLASS: u8 = 0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const MAJOR_TRIAD_INTERVALS: [u8; 3] = [0, 4, 7];
const MINOR_TRIAD_INTERVALS: [u8; 3] = [0, 3, 7];
const DIMINISHED_TRIAD_INTERVALS: [u8; 3] = [0, 3, 6];
const AUGMENTED_TRIAD_INTERVALS: [u8; 3] = [0, 4, 8];
const SUS2_INTERVALS: [u8; 3] = [0, 2, 7];
const SUS4_INTERVALS: [u8; 3] = [0, 5, 7];
const MAJOR7_INTERVALS: [u8; 4] = [0, 4, 7, 11];
const MINOR7_INTERVALS: [u8; 4] = [0, 3, 7, 10];
const DOMINANT7_INTERVALS: [u8; 4] = [0, 4, 7, 10];
const HALF_DIM7_INTERVALS: [u8; 4] = [0, 3, 6, 10];
const DIM7_INTERVALS: [u8; 4] = [0, 3, 6, 9];
const MINOR_MAJOR7_INTERVALS: [u8; 4] = [0, 3, 7, 11];
const SUS4_SEVENTH_INTERVALS: [u8; 4] = [0, 5, 7, 10];
const ADD9_INTERVALS: [u8; 4] = [0, 4, 7, 14];
const MAJOR9_INTERVALS: [u8; 5] = [0, 4, 7, 11, 14];
const MINOR9_INTERVALS: [u8; 5] = [0, 3, 7, 10, 14];
const DOMINANT9_INTERVALS: [u8; 5] = [0, 4, 7, 10, 14];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Sus4Seventh,
    Add9,
    Major9,
    Minor9,
    Dominant9,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::MajorTriad => &MAJOR_TRIAD_INTERVALS,
            Self::MinorTriad => &MINOR_TRIAD_INTERVALS,
            Self::DiminishedTriad => &DIMINISHED_TRIAD_INTERVALS,
            Self::AugmentedTriad => &AUGMENTED_TRIAD_INTERVALS,
            Self::Sus2 => &SUS2_INTERVALS,
            Self::Sus4 => &SUS4_INTERVALS,
            Self::Major7 => &MAJOR7_INTERVALS,
            Self::Minor7 => &MINOR7_INTERVALS,
            Self::Dominant7 => &DOMINANT7_INTERVALS,
            Self::HalfDiminished7 => &HALF_DIM7_INTERVALS,
            Self::Diminished7 => &DIM7_INTERVALS,
            Self::MinorMajor7 => &MINOR_MAJOR7_INTERVALS,
            Self::Sus4Seventh => &SUS4_SEVENTH_INTERVALS,
            Self::Add9 => &ADD9_INTERVALS,
            Self::Major9 => &MAJOR9_INTERVALS,
            Self::Minor9 => &MINOR9_INTERVALS,
            Self::Dominant9 => &DOMINANT9_INTERVALS,
        }
    }

    pub fn tone_count(self) -> usize {
        self.intervals().len()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MajorTriad => "大三和弦",
            Self::MinorTriad => "小三和弦",
            Self::DiminishedTriad => "减三和弦",
            Self::AugmentedTriad => "增三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::Dominant7 => "属七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::MinorMajor7 => "小大七和弦",
            Self::Sus4Seventh => "属七挂四和弦",
            Self::Add9 => "加九和弦",
            Self::Major9 => "大九和弦",
            Self::Minor9 => "小九和弦",
            Self::Dominant9 => "属九和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingLayout {
    Close,
    Open,
    Drop2,
    Drop3,
}

impl VoicingLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Close => "密集排列",
            Self::Open => "开放排列",
            Self::Drop2 => "降二声部排列",
            Self::Drop3 => "降三声部排列",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Close => 0,
            Self::Open => 1,
            Self::Drop2 => 2,
            Self::Drop3 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParallelKind {
    ParallelFifth,
    ParallelOctave,
}

impl ParallelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ParallelFifth => "平行五度",
            Self::ParallelOctave => "平行八度",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoicingSpecError {
    InvalidRootPitchClass(u8),
    InvalidPitchRange {
        min: u8,
        max: u8,
    },
    PitchOutOfMidiRange(i16),
    InvalidInversion {
        inversion: usize,
        tone_count: usize,
    },
    UnsupportedVoicingLayout {
        layout: VoicingLayout,
        tone_count: usize,
    },
    EmptyChordProgression,
    EmptyVoicing,
    EmptyAllowedLayouts,
    VoiceCountMismatch {
        prev_count: usize,
        next_count: usize,
    },
    InvalidBaseOctave(i8),
    NoMatchingVoicingCandidate {
        target_voices: usize,
    },
    InvalidWeights,
}

impl ChordVoicingSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidRootPitchClass(pc) => {
                format!("根音音高类无效：{pc}，允许范围为 0 到 {MAX_PITCH_CLASS}")
            }
            Self::InvalidPitchRange { min, max } => {
                format!(
                    "音域范围无效：下界 {min}、上界 {max}，须满足 0 <= 下界 <= 上界 <= {MAX_MIDI_PITCH}"
                )
            }
            Self::PitchOutOfMidiRange(pitch) => {
                format!("MIDI 音高越界：{pitch}，允许范围为 0 到 {MAX_MIDI_PITCH}")
            }
            Self::InvalidInversion {
                inversion,
                tone_count,
            } => {
                format!("和弦转位序号无效：{inversion}，该和弦共有 {tone_count} 个和弦音")
            }
            Self::UnsupportedVoicingLayout { layout, tone_count } => {
                format!(
                    "当前声部排列“{}”不支持 {tone_count} 音和弦",
                    layout.label_zh()
                )
            }
            Self::EmptyChordProgression => "和弦进行列表不能为空".to_string(),
            Self::EmptyVoicing => "声部音符列表不能为空".to_string(),
            Self::EmptyAllowedLayouts => "允许的声部排列列表不能为空".to_string(),
            Self::VoiceCountMismatch {
                prev_count,
                next_count,
            } => {
                format!("前后和弦声部数量不一致：前值 {prev_count}，后值 {next_count}")
            }
            Self::InvalidBaseOctave(octave) => {
                format!("基准八度无效：{octave}，允许范围为 {MIN_BASE_OCTAVE} 到 {MAX_BASE_OCTAVE}")
            }
            Self::NoMatchingVoicingCandidate { target_voices } => {
                format!("未找到满足声部数 {target_voices} 的可用转位或排列候选")
            }
            Self::InvalidWeights => "声部连接权重配置无效：距离权重须大于 0".to_string(),
        }
    }
}

impl fmt::Display for ChordVoicingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ChordVoicingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSpec {
    pub root_pitch_class: u8,
    pub quality: ChordQuality,
}

impl ChordSpec {
    pub fn new(root_pitch_class: u8, quality: ChordQuality) -> Result<Self, ChordVoicingSpecError> {
        let spec = Self {
            root_pitch_class,
            quality,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ChordVoicingSpecError> {
        if self.root_pitch_class > MAX_PITCH_CLASS {
            return Err(ChordVoicingSpecError::InvalidRootPitchClass(
                self.root_pitch_class,
            ));
        }
        Ok(())
    }

    pub fn max_inversion(&self) -> usize {
        self.quality.tone_count().saturating_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchRange {
    pub min_pitch: u8,
    pub max_pitch: u8,
}

impl PitchRange {
    pub fn new(min_pitch: u8, max_pitch: u8) -> Result<Self, ChordVoicingSpecError> {
        if min_pitch > max_pitch || max_pitch > MAX_MIDI_PITCH {
            return Err(ChordVoicingSpecError::InvalidPitchRange {
                min: min_pitch,
                max: max_pitch,
            });
        }
        Ok(Self {
            min_pitch,
            max_pitch,
        })
    }

    pub fn validate(&self) -> Result<(), ChordVoicingSpecError> {
        if self.min_pitch > self.max_pitch || self.max_pitch > MAX_MIDI_PITCH {
            return Err(ChordVoicingSpecError::InvalidPitchRange {
                min: self.min_pitch,
                max: self.max_pitch,
            });
        }
        Ok(())
    }

    pub fn clamp_pitch(&self, pitch: i16) -> u8 {
        let min_i = i16::from(self.min_pitch);
        let max_i = i16::from(self.max_pitch);
        let mut current = pitch;
        if max_i - min_i >= OCTAVE_SEMITONES - 1 {
            while current < min_i {
                current += OCTAVE_SEMITONES;
            }
            while current > max_i {
                current -= OCTAVE_SEMITONES;
            }
        }
        current.clamp(min_i, max_i) as u8
    }

    pub fn clamp_voicing(&self, pitches: &[i16]) -> Result<Vec<u8>, ChordVoicingSpecError> {
        self.validate()?;
        if pitches.is_empty() {
            return Err(ChordVoicingSpecError::EmptyVoicing);
        }
        let mut result: Vec<u8> = pitches.iter().map(|&p| self.clamp_pitch(p)).collect();
        result.sort_unstable();
        Ok(result)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicedChord {
    pub chord: ChordSpec,
    pub inversion: usize,
    pub layout: VoicingLayout,
    pub pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelViolation {
    pub kind: ParallelKind,
    pub lower_voice: usize,
    pub upper_voice: usize,
    pub prev_pair: (u8, u8),
    pub next_pair: (u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLeadingWeights {
    pub distance_weight: u32,
    pub parallel_fifth_penalty: u32,
    pub parallel_octave_penalty: u32,
    pub large_leap_threshold: u8,
    pub large_leap_penalty: u32,
}

impl Default for VoiceLeadingWeights {
    fn default() -> Self {
        Self {
            distance_weight: 10,
            parallel_fifth_penalty: 120,
            parallel_octave_penalty: 120,
            large_leap_threshold: 7,
            large_leap_penalty: 24,
        }
    }
}

impl VoiceLeadingWeights {
    pub fn validate(&self) -> Result<(), ChordVoicingSpecError> {
        if self.distance_weight == 0 {
            return Err(ChordVoicingSpecError::InvalidWeights);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingReport {
    pub total_distance: u32,
    pub max_leap: u8,
    pub common_tone_count: usize,
    pub parallel_violations: Vec<ParallelViolation>,
    pub voice_deltas: Vec<i16>,
    pub weighted_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionTransition {
    pub step_index: usize,
    pub voiced: VoicedChord,
    pub report: VoiceLeadingReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionVoicingPlan {
    pub initial: VoicedChord,
    pub transitions: Vec<ProgressionTransition>,
    pub total_movement_distance: u32,
    pub total_parallel_violations: usize,
    pub digest: u64,
}

pub fn invert_chord_pitches(
    chord: ChordSpec,
    base_octave: i8,
    inversion: usize,
) -> Result<Vec<i16>, ChordVoicingSpecError> {
    chord.validate()?;
    if !(MIN_BASE_OCTAVE..=MAX_BASE_OCTAVE).contains(&base_octave) {
        return Err(ChordVoicingSpecError::InvalidBaseOctave(base_octave));
    }
    let intervals = chord.quality.intervals();
    let tone_count = intervals.len();
    if inversion >= tone_count {
        return Err(ChordVoicingSpecError::InvalidInversion {
            inversion,
            tone_count,
        });
    }
    let base_root =
        (i16::from(base_octave) + 1) * OCTAVE_SEMITONES + i16::from(chord.root_pitch_class);
    let mut notes: Vec<i16> = intervals
        .iter()
        .map(|&iv| base_root + i16::from(iv))
        .collect();
    for _ in 0..inversion {
        let lowest = notes.remove(0);
        notes.push(lowest + OCTAVE_SEMITONES);
    }
    notes.sort_unstable();
    Ok(notes)
}

pub fn apply_voicing_layout(
    close_pitches: &[i16],
    layout: VoicingLayout,
) -> Result<Vec<i16>, ChordVoicingSpecError> {
    let tone_count = close_pitches.len();
    if tone_count == 0 {
        return Err(ChordVoicingSpecError::EmptyVoicing);
    }
    let mut notes = close_pitches.to_vec();
    notes.sort_unstable();
    match layout {
        VoicingLayout::Close => Ok(notes),
        VoicingLayout::Open => {
            if tone_count < 3 {
                return Err(ChordVoicingSpecError::UnsupportedVoicingLayout { layout, tone_count });
            }
            if tone_count == 3 {
                notes[1] -= OCTAVE_SEMITONES;
            } else {
                let mut offset = 2usize;
                while offset <= tone_count {
                    let idx = tone_count - offset;
                    notes[idx] -= OCTAVE_SEMITONES;
                    offset += 2;
                }
            }
            notes.sort_unstable();
            Ok(notes)
        }
        VoicingLayout::Drop2 => {
            if tone_count < 4 {
                return Err(ChordVoicingSpecError::UnsupportedVoicingLayout { layout, tone_count });
            }
            let idx = tone_count - 2;
            notes[idx] -= OCTAVE_SEMITONES;
            notes.sort_unstable();
            Ok(notes)
        }
        VoicingLayout::Drop3 => {
            if tone_count < 4 {
                return Err(ChordVoicingSpecError::UnsupportedVoicingLayout { layout, tone_count });
            }
            let idx = tone_count - 3;
            notes[idx] -= OCTAVE_SEMITONES;
            notes.sort_unstable();
            Ok(notes)
        }
    }
}

pub fn build_voiced_chord(
    chord: ChordSpec,
    base_octave: i8,
    inversion: usize,
    layout: VoicingLayout,
    range: PitchRange,
) -> Result<VoicedChord, ChordVoicingSpecError> {
    range.validate()?;
    let inverted = invert_chord_pitches(chord, base_octave, inversion)?;
    let laid_out = apply_voicing_layout(&inverted, layout)?;
    let pitches = range.clamp_voicing(&laid_out)?;
    Ok(VoicedChord {
        chord,
        inversion,
        layout,
        pitches,
    })
}

pub fn validate_midi_pitches(pitches: &[u8]) -> Result<(), ChordVoicingSpecError> {
    if pitches.is_empty() {
        return Err(ChordVoicingSpecError::EmptyVoicing);
    }
    for &p in pitches {
        if p > MAX_MIDI_PITCH {
            return Err(ChordVoicingSpecError::PitchOutOfMidiRange(i16::from(p)));
        }
    }
    Ok(())
}

pub fn detect_parallel_fifths_octaves(
    prev: &[u8],
    next: &[u8],
) -> Result<Vec<ParallelViolation>, ChordVoicingSpecError> {
    validate_midi_pitches(prev)?;
    validate_midi_pitches(next)?;
    if prev.len() != next.len() {
        return Err(ChordVoicingSpecError::VoiceCountMismatch {
            prev_count: prev.len(),
            next_count: next.len(),
        });
    }
    let mut violations = Vec::new();
    let count = prev.len();
    for lower in 0..count {
        for upper in (lower + 1)..count {
            let d_lower = i16::from(next[lower]) - i16::from(prev[lower]);
            let d_upper = i16::from(next[upper]) - i16::from(prev[upper]);
            let same_direction = (d_lower > 0 && d_upper > 0) || (d_lower < 0 && d_upper < 0);
            if !same_direction {
                continue;
            }
            let prev_ic = (i16::from(prev[upper]) - i16::from(prev[lower])).unsigned_abs() % 12;
            let next_ic = (i16::from(next[upper]) - i16::from(next[lower])).unsigned_abs() % 12;
            if prev_ic == u16::from(PERFECT_FIFTH_CLASS)
                && next_ic == u16::from(PERFECT_FIFTH_CLASS)
            {
                violations.push(ParallelViolation {
                    kind: ParallelKind::ParallelFifth,
                    lower_voice: lower,
                    upper_voice: upper,
                    prev_pair: (prev[lower], prev[upper]),
                    next_pair: (next[lower], next[upper]),
                });
            } else if prev_ic == u16::from(OCTAVE_CLASS) && next_ic == u16::from(OCTAVE_CLASS) {
                violations.push(ParallelViolation {
                    kind: ParallelKind::ParallelOctave,
                    lower_voice: lower,
                    upper_voice: upper,
                    prev_pair: (prev[lower], prev[upper]),
                    next_pair: (next[lower], next[upper]),
                });
            }
        }
    }
    Ok(violations)
}

pub fn evaluate_voice_leading(
    prev: &[u8],
    next: &[u8],
    weights: &VoiceLeadingWeights,
) -> Result<VoiceLeadingReport, ChordVoicingSpecError> {
    weights.validate()?;
    let parallel_violations = detect_parallel_fifths_octaves(prev, next)?;
    let mut voice_deltas = Vec::with_capacity(prev.len());
    let mut total_distance = 0u32;
    let mut max_leap = 0u8;
    let mut common_tone_count = 0usize;
    let mut large_leap_count = 0u32;

    for (&p, &n) in prev.iter().zip(next.iter()) {
        let delta = i16::from(n) - i16::from(p);
        let dist = delta.unsigned_abs() as u32;
        voice_deltas.push(delta);
        total_distance = total_distance.saturating_add(dist);
        let dist_u8 = dist.min(u32::from(u8::MAX)) as u8;
        if dist_u8 > max_leap {
            max_leap = dist_u8;
        }
        if delta == 0 {
            common_tone_count += 1;
        }
        if dist_u8 > weights.large_leap_threshold {
            large_leap_count = large_leap_count.saturating_add(1);
        }
    }

    let mut fifth_count = 0u32;
    let mut octave_count = 0u32;
    for v in &parallel_violations {
        match v.kind {
            ParallelKind::ParallelFifth => fifth_count = fifth_count.saturating_add(1),
            ParallelKind::ParallelOctave => octave_count = octave_count.saturating_add(1),
        }
    }

    let weighted_cost = total_distance
        .saturating_mul(weights.distance_weight)
        .saturating_add(fifth_count.saturating_mul(weights.parallel_fifth_penalty))
        .saturating_add(octave_count.saturating_mul(weights.parallel_octave_penalty))
        .saturating_add(large_leap_count.saturating_mul(weights.large_leap_penalty));

    Ok(VoiceLeadingReport {
        total_distance,
        max_leap,
        common_tone_count,
        parallel_violations,
        voice_deltas,
        weighted_cost,
    })
}

pub fn select_best_voicing_step(
    prev: &[u8],
    next_chord: ChordSpec,
    base_octave: i8,
    allowed_layouts: &[VoicingLayout],
    range: PitchRange,
    weights: &VoiceLeadingWeights,
) -> Result<(VoicedChord, VoiceLeadingReport), ChordVoicingSpecError> {
    validate_midi_pitches(prev)?;
    next_chord.validate()?;
    range.validate()?;
    weights.validate()?;
    if allowed_layouts.is_empty() {
        return Err(ChordVoicingSpecError::EmptyAllowedLayouts);
    }

    let target_voices = prev.len();
    let mut best: Option<(VoicedChord, VoiceLeadingReport)> = None;
    let tone_count = next_chord.quality.tone_count();

    for &layout in allowed_layouts {
        for inversion in 0..tone_count {
            let candidate =
                match build_voiced_chord(next_chord, base_octave, inversion, layout, range) {
                    Ok(c) => c,
                    Err(ChordVoicingSpecError::UnsupportedVoicingLayout { .. }) => continue,
                    Err(err) => return Err(err),
                };
            if candidate.pitches.len() != target_voices {
                continue;
            }
            let report = evaluate_voice_leading(prev, &candidate.pitches, weights)?;
            let replace = match &best {
                None => true,
                Some((prev_best, prev_report)) => {
                    let cand_key = (
                        report.weighted_cost,
                        report.total_distance,
                        candidate.inversion,
                        candidate.layout.code(),
                    );
                    let best_key = (
                        prev_report.weighted_cost,
                        prev_report.total_distance,
                        prev_best.inversion,
                        prev_best.layout.code(),
                    );
                    cand_key < best_key
                }
            };
            if replace {
                best = Some((candidate, report));
            }
        }
    }

    match best {
        Some(pair) => Ok(pair),
        None => Err(ChordVoicingSpecError::NoMatchingVoicingCandidate { target_voices }),
    }
}

fn fnv1a_byte(state: &mut u64, byte: u8) {
    *state ^= u64::from(byte);
    *state = state.wrapping_mul(FNV_PRIME);
}

fn fnv1a_voiced(state: &mut u64, voiced: &VoicedChord) {
    fnv1a_byte(state, voiced.chord.root_pitch_class);
    fnv1a_byte(state, voiced.chord.quality.tone_count() as u8);
    fnv1a_byte(state, voiced.inversion as u8);
    fnv1a_byte(state, voiced.layout.code());
    fnv1a_byte(state, voiced.pitches.len() as u8);
    for &p in &voiced.pitches {
        fnv1a_byte(state, p);
    }
}

pub fn voice_progression(
    chords: &[ChordSpec],
    base_octave: i8,
    initial_inversion: usize,
    initial_layout: VoicingLayout,
    allowed_layouts: &[VoicingLayout],
    range: PitchRange,
    weights: &VoiceLeadingWeights,
) -> Result<ProgressionVoicingPlan, ChordVoicingSpecError> {
    if chords.is_empty() {
        return Err(ChordVoicingSpecError::EmptyChordProgression);
    }
    let initial = build_voiced_chord(
        chords[0],
        base_octave,
        initial_inversion,
        initial_layout,
        range,
    )?;
    let mut transitions = Vec::with_capacity(chords.len().saturating_sub(1));
    let mut current_pitches = initial.pitches.clone();
    let mut total_movement_distance = 0u32;
    let mut total_parallel_violations = 0usize;
    let mut digest = FNV_OFFSET_BASIS;
    fnv1a_voiced(&mut digest, &initial);

    for (idx, &chord) in chords.iter().enumerate().skip(1) {
        let (voiced, report) = select_best_voicing_step(
            &current_pitches,
            chord,
            base_octave,
            allowed_layouts,
            range,
            weights,
        )?;
        total_movement_distance = total_movement_distance.saturating_add(report.total_distance);
        total_parallel_violations += report.parallel_violations.len();
        current_pitches = voiced.pitches.clone();
        fnv1a_voiced(&mut digest, &voiced);
        transitions.push(ProgressionTransition {
            step_index: idx,
            voiced,
            report,
        });
    }

    Ok(ProgressionVoicingPlan {
        initial,
        transitions,
        total_movement_distance,
        total_parallel_violations,
        digest,
    })
}

#[cfg(test)]
mod tests;
