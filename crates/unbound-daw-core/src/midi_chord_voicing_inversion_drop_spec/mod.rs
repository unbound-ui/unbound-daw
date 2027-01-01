use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MAX_MIDI_NOTE: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const OCTAVE_SEMITONES: i16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl PitchClass {
    pub fn from_semitone(semitone: u8) -> Self {
        match semitone % 12 {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }

    pub fn from_midi(midi_note: u8) -> Result<Self, ChordVoicingError> {
        validate_midi_note(midi_note)?;
        Ok(Self::from_semitone(midi_note))
    }

    pub fn semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::CSharp => 1,
            Self::D => 2,
            Self::DSharp => 3,
            Self::E => 4,
            Self::F => 5,
            Self::FSharp => 6,
            Self::G => 7,
            Self::GSharp => 8,
            Self::A => 9,
            Self::ASharp => 10,
            Self::B => 11,
        }
    }

    pub fn transpose(self, semitones: i16) -> Self {
        let shifted = (i16::from(self.semitone()) + semitones).rem_euclid(OCTAVE_SEMITONES);
        Self::from_semitone(shifted as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordCategory {
    Triad,
    Seventh,
    Extended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    AugmentedMajor7,
    Major9,
    Minor9,
    Dominant9,
    Dominant7Flat9,
    Dominant7Sharp9,
    Major11,
    Minor11,
    Dominant11,
    Major13,
    Minor13,
    Dominant13,
    Add9,
    SixNine,
}

impl ChordQuality {
    pub fn category(self) -> ChordCategory {
        match self {
            Self::Major
            | Self::Minor
            | Self::Diminished
            | Self::Augmented
            | Self::Sus2
            | Self::Sus4 => ChordCategory::Triad,
            Self::Major7
            | Self::Minor7
            | Self::Dominant7
            | Self::HalfDiminished7
            | Self::Diminished7
            | Self::MinorMajor7
            | Self::AugmentedMajor7 => ChordCategory::Seventh,
            Self::Major9
            | Self::Minor9
            | Self::Dominant9
            | Self::Dominant7Flat9
            | Self::Dominant7Sharp9
            | Self::Major11
            | Self::Minor11
            | Self::Dominant11
            | Self::Major13
            | Self::Minor13
            | Self::Dominant13
            | Self::Add9
            | Self::SixNine => ChordCategory::Extended,
        }
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::AugmentedMajor7 => &[0, 4, 8, 11],
            Self::Major9 => &[0, 4, 7, 11, 14],
            Self::Minor9 => &[0, 3, 7, 10, 14],
            Self::Dominant9 => &[0, 4, 7, 10, 14],
            Self::Dominant7Flat9 => &[0, 4, 7, 10, 13],
            Self::Dominant7Sharp9 => &[0, 4, 7, 10, 15],
            Self::Major11 => &[0, 4, 7, 11, 14, 17],
            Self::Minor11 => &[0, 3, 7, 10, 14, 17],
            Self::Dominant11 => &[0, 4, 7, 10, 14, 17],
            Self::Major13 => &[0, 4, 7, 11, 14, 21],
            Self::Minor13 => &[0, 3, 7, 10, 14, 21],
            Self::Dominant13 => &[0, 4, 7, 10, 14, 21],
            Self::Add9 => &[0, 4, 7, 14],
            Self::SixNine => &[0, 4, 7, 9, 14],
        }
    }

    pub fn voice_count(self) -> usize {
        self.intervals().len()
    }

    pub fn expected_pitch_classes(self, root: PitchClass) -> BTreeSet<PitchClass> {
        self.intervals()
            .iter()
            .map(|&interval| root.transpose(i16::from(interval)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Inversion {
    Root,
    First,
    Second,
    Third,
}

impl Inversion {
    pub fn steps(self) -> usize {
        match self {
            Self::Root => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Root => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicingLayout {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    Spread,
}

impl VoicingLayout {
    pub fn minimum_voices(self) -> usize {
        match self {
            Self::Close | Self::Spread => 3,
            Self::Drop2 | Self::Drop3 | Self::Drop2And4 => 4,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Close => 0,
            Self::Drop2 => 1,
            Self::Drop3 => 2,
            Self::Drop2And4 => 3,
            Self::Spread => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceRole {
    Bass,
    Inner,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchRange {
    pub min_note: u8,
    pub max_note: u8,
}

impl PitchRange {
    pub fn new(min_note: u8, max_note: u8) -> Result<Self, ChordVoicingError> {
        if min_note > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::InvalidMidiPitch { note: min_note });
        }
        if max_note > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::InvalidMidiPitch { note: max_note });
        }
        if min_note > max_note {
            return Err(ChordVoicingError::InvalidPitchRange { min_note, max_note });
        }
        Ok(Self { min_note, max_note })
    }

    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        let _ = Self::new(self.min_note, self.max_note)?;
        Ok(())
    }

    pub fn contains(&self, note: u8) -> bool {
        note >= self.min_note && note <= self.max_note
    }

    pub fn span(&self) -> u8 {
        self.max_note.saturating_sub(self.min_note)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityLayerPolicy {
    pub base_velocity: u8,
    pub bass_offset: i8,
    pub inner_offset: i8,
    pub top_offset: i8,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl VelocityLayerPolicy {
    pub fn balanced(base_velocity: u8) -> Result<Self, ChordVoicingError> {
        let policy = Self {
            base_velocity,
            bass_offset: 4,
            inner_offset: -6,
            top_offset: 8,
            min_velocity: MIN_VELOCITY,
            max_velocity: MAX_VELOCITY,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), ChordVoicingError> {
        if self.base_velocity < MIN_VELOCITY || self.base_velocity > MAX_VELOCITY {
            return Err(ChordVoicingError::InvalidVelocity {
                velocity: self.base_velocity,
            });
        }
        if self.min_velocity < MIN_VELOCITY || self.min_velocity > MAX_VELOCITY {
            return Err(ChordVoicingError::InvalidVelocity {
                velocity: self.min_velocity,
            });
        }
        if self.max_velocity < MIN_VELOCITY || self.max_velocity > MAX_VELOCITY {
            return Err(ChordVoicingError::InvalidVelocity {
                velocity: self.max_velocity,
            });
        }
        if self.min_velocity > self.max_velocity {
            return Err(ChordVoicingError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        Ok(())
    }

    pub fn velocity_for_role(&self, role: VoiceRole) -> Result<u8, ChordVoicingError> {
        self.validate()?;
        let offset = match role {
            VoiceRole::Bass => self.bass_offset,
            VoiceRole::Inner => self.inner_offset,
            VoiceRole::Top => self.top_offset,
        };
        let raw = i16::from(self.base_velocity) + i16::from(offset);
        let clamped = raw.clamp(i16::from(self.min_velocity), i16::from(self.max_velocity));
        Ok(clamped as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingSpec {
    pub root_midi: u8,
    pub quality: ChordQuality,
    pub inversion: Inversion,
    pub layout: VoicingLayout,
    pub range: PitchRange,
    pub allow_octave_folding: bool,
    pub deduplicate_pitches: bool,
    pub velocity_policy: VelocityLayerPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VoicedNote {
    pub midi_note: u8,
    pub pitch_class: PitchClass,
    pub velocity: u8,
    pub voice_index: usize,
    pub role: VoiceRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub notes: Vec<VoicedNote>,
    pub root_pitch_class: PitchClass,
    pub quality: ChordQuality,
    pub inversion: Inversion,
    pub layout: VoicingLayout,
    pub span_semitones: u8,
    pub pitch_classes: BTreeSet<PitchClass>,
}

impl ChordVoicing {
    pub fn midi_notes(&self) -> Vec<u8> {
        self.notes.iter().map(|n| n.midi_note).collect()
    }

    pub fn verify_pitch_class_conservation(&self) -> Result<(), ChordVoicingError> {
        let expected = self.quality.expected_pitch_classes(self.root_pitch_class);
        if self.pitch_classes != expected {
            return Err(ChordVoicingError::PitchClassConservationFailed {
                expected_count: expected.len(),
                actual_count: self.pitch_classes.len(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub candidate_inversions: Vec<Inversion>,
    pub candidate_layouts: Vec<VoicingLayout>,
    pub allow_octave_folding: bool,
    pub deduplicate_pitches: bool,
    pub max_single_voice_leap: Option<u8>,
    pub outer_voice_weight: u32,
    pub common_tone_bonus: u32,
}

impl VoiceLeadingConfig {
    pub fn standard() -> Self {
        Self {
            candidate_inversions: vec![
                Inversion::Root,
                Inversion::First,
                Inversion::Second,
                Inversion::Third,
            ],
            candidate_layouts: vec![
                VoicingLayout::Close,
                VoicingLayout::Drop2,
                VoicingLayout::Drop3,
                VoicingLayout::Drop2And4,
                VoicingLayout::Spread,
            ],
            allow_octave_folding: true,
            deduplicate_pitches: false,
            max_single_voice_leap: None,
            outer_voice_weight: 2,
            common_tone_bonus: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLeadingScore {
    pub total_semitone_displacement: u32,
    pub max_voice_leap: u8,
    pub common_tone_count: usize,
    pub weighted_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingSelection {
    pub voicing: ChordVoicing,
    pub score: VoiceLeadingScore,
    pub evaluated_candidates: usize,
    pub candidate_scores: BTreeMap<(Inversion, VoicingLayout), VoiceLeadingScore>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoicingError {
    InvalidMidiPitch {
        note: u8,
    },
    InvalidPitchRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidInversion {
        inversion_steps: usize,
        voice_count: usize,
    },
    InsufficientVoicesForLayout {
        required_voices: usize,
        actual_voices: usize,
    },
    PitchOutOfRange {
        note: i16,
        min_note: u8,
        max_note: u8,
    },
    RangeTooNarrowForFolding {
        min_note: u8,
        max_note: u8,
    },
    DuplicatePitchDetected {
        note: u8,
    },
    EmptyPitchInput,
    EmptyCandidatePool,
    NoFeasibleVoicingCandidate,
    PitchClassConservationFailed {
        expected_count: usize,
        actual_count: usize,
    },
    InvalidVoiceLeadingWeight,
}

impl Display for ChordVoicingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiPitch { note } => {
                write!(f, "非法音高值：{}，有效范围为 0 至 127", note)
            }
            Self::InvalidPitchRange { min_note, max_note } => {
                write!(f, "非法音域范围：下限 {} 大于上限 {}", min_note, max_note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "非法力度值：{}，有效范围为 1 至 127", velocity)
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "非法力度范围：最小力度 {} 大于最大力度 {}",
                    min_velocity, max_velocity
                )
            }
            Self::InvalidInversion {
                inversion_steps,
                voice_count,
            } => {
                write!(
                    f,
                    "转位阶数 {} 超出和弦声部数 {} 允许范围",
                    inversion_steps, voice_count
                )
            }
            Self::InsufficientVoicesForLayout {
                required_voices,
                actual_voices,
            } => {
                write!(
                    f,
                    "声部排列至少需要 {} 个声部，当前和弦仅有 {} 个声部",
                    required_voices, actual_voices
                )
            }
            Self::PitchOutOfRange {
                note,
                min_note,
                max_note,
            } => {
                write!(
                    f,
                    "音高 {} 超出允许音域范围 {} 至 {}",
                    note, min_note, max_note
                )
            }
            Self::RangeTooNarrowForFolding { min_note, max_note } => {
                write!(
                    f,
                    "音域 {} 至 {} 过窄，无法完成八度折叠而不越界",
                    min_note, max_note
                )
            }
            Self::DuplicatePitchDetected { note } => {
                write!(f, "检测到重复音高：{}", note)
            }
            Self::EmptyPitchInput => write!(f, "输入音高序列不能为空"),
            Self::EmptyCandidatePool => write!(f, "声部导进候选转位或排列集合不能为空"),
            Self::NoFeasibleVoicingCandidate => {
                write!(f, "在当前音域与约束条件下未找到可行的和弦排列候选")
            }
            Self::PitchClassConservationFailed {
                expected_count,
                actual_count,
            } => {
                write!(
                    f,
                    "音高类别守恒校验失败：期望 {} 个音高类别，实际 {} 个",
                    expected_count, actual_count
                )
            }
            Self::InvalidVoiceLeadingWeight => write!(f, "声部导进权重配置不能为零"),
        }
    }
}

impl Error for ChordVoicingError {}

fn validate_midi_note(note: u8) -> Result<(), ChordVoicingError> {
    if note > MAX_MIDI_NOTE {
        return Err(ChordVoicingError::InvalidMidiPitch { note });
    }
    Ok(())
}

pub fn build_root_position_pitches(
    root_midi: u8,
    quality: ChordQuality,
) -> Result<Vec<i16>, ChordVoicingError> {
    validate_midi_note(root_midi)?;
    let pitches: Vec<i16> = quality
        .intervals()
        .iter()
        .map(|&interval| i16::from(root_midi) + i16::from(interval))
        .collect();
    Ok(pitches)
}

pub fn apply_inversion(
    root_pitches: &[i16],
    inversion: Inversion,
) -> Result<Vec<i16>, ChordVoicingError> {
    if root_pitches.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    let steps = inversion.steps();
    if steps >= root_pitches.len() {
        return Err(ChordVoicingError::InvalidInversion {
            inversion_steps: steps,
            voice_count: root_pitches.len(),
        });
    }
    let mut canonical = root_pitches.to_vec();
    canonical.sort_unstable();
    for pitch in canonical.iter_mut().take(steps) {
        *pitch += OCTAVE_SEMITONES;
    }
    canonical.sort_unstable();
    Ok(canonical)
}

pub fn apply_voicing_layout(
    close_pitches: &[i16],
    layout: VoicingLayout,
) -> Result<Vec<i16>, ChordVoicingError> {
    if close_pitches.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    let required = layout.minimum_voices();
    if close_pitches.len() < required {
        return Err(ChordVoicingError::InsufficientVoicesForLayout {
            required_voices: required,
            actual_voices: close_pitches.len(),
        });
    }
    let mut pitches = close_pitches.to_vec();
    pitches.sort_unstable();
    let len = pitches.len();
    match layout {
        VoicingLayout::Close => {}
        VoicingLayout::Drop2 => {
            pitches[len - 2] -= OCTAVE_SEMITONES;
        }
        VoicingLayout::Drop3 => {
            pitches[len - 3] -= OCTAVE_SEMITONES;
        }
        VoicingLayout::Drop2And4 => {
            pitches[len - 2] -= OCTAVE_SEMITONES;
            pitches[len - 4] -= OCTAVE_SEMITONES;
        }
        VoicingLayout::Spread => {
            pitches[0] -= OCTAVE_SEMITONES;
            for (idx, pitch) in pitches.iter_mut().enumerate().skip(1) {
                if idx % 2 == 1 {
                    *pitch += OCTAVE_SEMITONES;
                }
            }
        }
    }
    pitches.sort_unstable();
    Ok(pitches)
}

pub fn fold_pitches_into_range(
    pitches: &[i16],
    range: PitchRange,
    allow_octave_folding: bool,
    deduplicate_pitches: bool,
) -> Result<Vec<u8>, ChordVoicingError> {
    range.validate()?;
    if pitches.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    let min_i = i16::from(range.min_note);
    let max_i = i16::from(range.max_note);
    let mut folded: Vec<u8> = Vec::with_capacity(pitches.len());

    for &raw_note in pitches {
        let mut current = raw_note;
        if allow_octave_folding {
            while current < min_i {
                current += OCTAVE_SEMITONES;
            }
            while current > max_i {
                current -= OCTAVE_SEMITONES;
            }
            if current < min_i || current > max_i {
                return Err(ChordVoicingError::RangeTooNarrowForFolding {
                    min_note: range.min_note,
                    max_note: range.max_note,
                });
            }
        } else if current < min_i || current > max_i {
            return Err(ChordVoicingError::PitchOutOfRange {
                note: current,
                min_note: range.min_note,
                max_note: range.max_note,
            });
        }
        if current < 0 || current > i16::from(MAX_MIDI_NOTE) {
            return Err(ChordVoicingError::PitchOutOfRange {
                note: current,
                min_note: range.min_note,
                max_note: range.max_note,
            });
        }
        folded.push(current as u8);
    }

    folded.sort_unstable();
    resolve_duplicates(folded, range, allow_octave_folding, deduplicate_pitches)
}

fn resolve_duplicates(
    mut notes: Vec<u8>,
    range: PitchRange,
    allow_octave_folding: bool,
    deduplicate_pitches: bool,
) -> Result<Vec<u8>, ChordVoicingError> {
    let mut used: BTreeSet<u8> = BTreeSet::new();
    let mut resolved: Vec<u8> = Vec::with_capacity(notes.len());

    for note in notes.drain(..) {
        if !used.contains(&note) {
            used.insert(note);
            resolved.push(note);
            continue;
        }
        if allow_octave_folding {
            let up = i16::from(note) + OCTAVE_SEMITONES;
            let down = i16::from(note) - OCTAVE_SEMITONES;
            if up <= i16::from(range.max_note) && !used.contains(&(up as u8)) {
                let candidate = up as u8;
                used.insert(candidate);
                resolved.push(candidate);
                continue;
            }
            if down >= i16::from(range.min_note) && !used.contains(&(down as u8)) {
                let candidate = down as u8;
                used.insert(candidate);
                resolved.push(candidate);
                continue;
            }
        }
        if deduplicate_pitches {
            continue;
        }
        return Err(ChordVoicingError::DuplicatePitchDetected { note });
    }

    resolved.sort_unstable();
    Ok(resolved)
}

pub fn assign_velocity_layers(
    sorted_notes: &[u8],
    policy: &VelocityLayerPolicy,
) -> Result<Vec<VoicedNote>, ChordVoicingError> {
    policy.validate()?;
    if sorted_notes.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    for &note in sorted_notes {
        validate_midi_note(note)?;
    }
    let len = sorted_notes.len();
    let mut voiced = Vec::with_capacity(len);
    for (idx, &midi_note) in sorted_notes.iter().enumerate() {
        let role = if len == 1 || idx == len - 1 {
            VoiceRole::Top
        } else if idx == 0 {
            VoiceRole::Bass
        } else {
            VoiceRole::Inner
        };
        let velocity = policy.velocity_for_role(role)?;
        let pitch_class = PitchClass::from_midi(midi_note)?;
        voiced.push(VoicedNote {
            midi_note,
            pitch_class,
            velocity,
            voice_index: idx,
            role,
        });
    }
    Ok(voiced)
}

pub fn build_chord_voicing(spec: &VoicingSpec) -> Result<ChordVoicing, ChordVoicingError> {
    validate_midi_note(spec.root_midi)?;
    spec.range.validate()?;
    spec.velocity_policy.validate()?;

    let root_pitch_class = PitchClass::from_midi(spec.root_midi)?;
    let root_pitches = build_root_position_pitches(spec.root_midi, spec.quality)?;
    let inverted = apply_inversion(&root_pitches, spec.inversion)?;
    let laid_out = apply_voicing_layout(&inverted, spec.layout)?;
    let final_notes = fold_pitches_into_range(
        &laid_out,
        spec.range,
        spec.allow_octave_folding,
        spec.deduplicate_pitches,
    )?;

    let voiced_notes = assign_velocity_layers(&final_notes, &spec.velocity_policy)?;
    let span_semitones = match (voiced_notes.first(), voiced_notes.last()) {
        (Some(low), Some(high)) => high.midi_note.saturating_sub(low.midi_note),
        _ => 0,
    };
    let pitch_classes: BTreeSet<PitchClass> = voiced_notes.iter().map(|n| n.pitch_class).collect();

    let voicing = ChordVoicing {
        notes: voiced_notes,
        root_pitch_class,
        quality: spec.quality,
        inversion: spec.inversion,
        layout: spec.layout,
        span_semitones,
        pitch_classes,
    };
    voicing.verify_pitch_class_conservation()?;
    Ok(voicing)
}

pub fn score_voice_leading(
    previous_notes: &[u8],
    candidate_notes: &[u8],
    outer_voice_weight: u32,
    common_tone_bonus: u32,
) -> Result<VoiceLeadingScore, ChordVoicingError> {
    if previous_notes.is_empty() || candidate_notes.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    if outer_voice_weight == 0 {
        return Err(ChordVoicingError::InvalidVoiceLeadingWeight);
    }
    for &note in previous_notes {
        validate_midi_note(note)?;
    }
    for &note in candidate_notes {
        validate_midi_note(note)?;
    }

    let mut prev_sorted = previous_notes.to_vec();
    prev_sorted.sort_unstable();
    let mut cand_sorted = candidate_notes.to_vec();
    cand_sorted.sort_unstable();

    let prev_set: BTreeSet<u8> = prev_sorted.iter().copied().collect();
    let common_tone_count = cand_sorted
        .iter()
        .filter(|note| prev_set.contains(note))
        .count();

    let mut total_displacement: u32 = 0;
    let mut weighted_displacement: u32 = 0;
    let mut max_leap: u8 = 0;

    if prev_sorted.len() == cand_sorted.len() {
        let len = cand_sorted.len();
        for idx in 0..len {
            let diff = prev_sorted[idx].abs_diff(cand_sorted[idx]);
            total_displacement += u32::from(diff);
            if diff > max_leap {
                max_leap = diff;
            }
            let weight = if idx == 0 || idx == len - 1 {
                outer_voice_weight
            } else {
                1
            };
            weighted_displacement += u32::from(diff) * weight;
        }
    } else {
        let cand_len = cand_sorted.len();
        for (idx, &cand) in cand_sorted.iter().enumerate() {
            let mut nearest_diff = u8::MAX;
            for &prev in &prev_sorted {
                let diff = prev.abs_diff(cand);
                if diff < nearest_diff {
                    nearest_diff = diff;
                }
            }
            total_displacement += u32::from(nearest_diff);
            if nearest_diff > max_leap {
                max_leap = nearest_diff;
            }
            let weight = if idx == 0 || idx == cand_len - 1 {
                outer_voice_weight
            } else {
                1
            };
            weighted_displacement += u32::from(nearest_diff) * weight;
        }
    }

    let bonus = (common_tone_count as u32).saturating_mul(common_tone_bonus);
    let weighted_cost = weighted_displacement.saturating_sub(bonus);

    Ok(VoiceLeadingScore {
        total_semitone_displacement: total_displacement,
        max_voice_leap: max_leap,
        common_tone_count,
        weighted_cost,
    })
}

pub fn select_optimal_voicing(
    previous_notes: &[u8],
    target_root_midi: u8,
    target_quality: ChordQuality,
    range: PitchRange,
    velocity_policy: VelocityLayerPolicy,
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingSelection, ChordVoicingError> {
    if previous_notes.is_empty() {
        return Err(ChordVoicingError::EmptyPitchInput);
    }
    for &note in previous_notes {
        validate_midi_note(note)?;
    }
    validate_midi_note(target_root_midi)?;
    range.validate()?;
    velocity_policy.validate()?;
    if config.outer_voice_weight == 0 {
        return Err(ChordVoicingError::InvalidVoiceLeadingWeight);
    }
    if config.candidate_inversions.is_empty() || config.candidate_layouts.is_empty() {
        return Err(ChordVoicingError::EmptyCandidatePool);
    }

    let mut unique_inversions: BTreeSet<Inversion> = BTreeSet::new();
    for &inv in &config.candidate_inversions {
        unique_inversions.insert(inv);
    }
    let mut unique_layouts: BTreeSet<VoicingLayout> = BTreeSet::new();
    for &layout in &config.candidate_layouts {
        unique_layouts.insert(layout);
    }

    let mut candidate_scores: BTreeMap<(Inversion, VoicingLayout), VoiceLeadingScore> =
        BTreeMap::new();
    let mut best: Option<(ChordVoicing, VoiceLeadingScore)> = None;

    for &inversion in &unique_inversions {
        for &layout in &unique_layouts {
            let spec = VoicingSpec {
                root_midi: target_root_midi,
                quality: target_quality,
                inversion,
                layout,
                range,
                allow_octave_folding: config.allow_octave_folding,
                deduplicate_pitches: config.deduplicate_pitches,
                velocity_policy,
            };
            let voicing = match build_chord_voicing(&spec) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let cand_notes = voicing.midi_notes();
            let score = score_voice_leading(
                previous_notes,
                &cand_notes,
                config.outer_voice_weight,
                config.common_tone_bonus,
            )?;
            if let Some(max_leap) = config.max_single_voice_leap {
                if score.max_voice_leap > max_leap {
                    continue;
                }
            }
            candidate_scores.insert((inversion, layout), score);

            let replace = match &best {
                None => true,
                Some((best_voicing, best_score)) => {
                    candidate_sort_key(&voicing, score)
                        < candidate_sort_key(best_voicing, *best_score)
                }
            };
            if replace {
                best = Some((voicing, score));
            }
        }
    }

    match best {
        Some((voicing, score)) => Ok(VoiceLeadingSelection {
            voicing,
            score,
            evaluated_candidates: candidate_scores.len(),
            candidate_scores,
        }),
        None => Err(ChordVoicingError::NoFeasibleVoicingCandidate),
    }
}

fn candidate_sort_key(
    voicing: &ChordVoicing,
    score: VoiceLeadingScore,
) -> (u32, u32, u8, Reverse<usize>, u8, u8, Vec<u8>) {
    (
        score.weighted_cost,
        score.total_semitone_displacement,
        score.max_voice_leap,
        Reverse(score.common_tone_count),
        voicing.layout.rank(),
        voicing.inversion.rank(),
        voicing.midi_notes(),
    )
}

#[cfg(test)]
mod tests;
