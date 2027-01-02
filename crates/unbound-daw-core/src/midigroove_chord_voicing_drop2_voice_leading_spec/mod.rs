use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_MIN: u8 = 0;
const MIDI_MAX: u8 = 127;
const OCTAVE_SEMITONES: i16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass(u8);

impl PitchClass {
    pub fn new(value: u8) -> Result<Self, VoicingError> {
        if value >= 12 {
            return Err(VoicingError::InvalidPitchClass(value));
        }
        Ok(Self(value))
    }

    pub fn from_midi(midi: u8) -> Result<Self, VoicingError> {
        if midi > MIDI_MAX {
            return Err(VoicingError::InvalidMidiNote(midi));
        }
        Ok(Self(midi % 12))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn transpose(self, semitones: i16) -> Self {
        let shifted = (i16::from(self.0) + semitones).rem_euclid(OCTAVE_SEMITONES);
        Self(shifted as u8)
    }

    pub fn label_zh(self) -> &'static str {
        match self.0 {
            0 => "C音",
            1 => "升C音",
            2 => "D音",
            3 => "降E音",
            4 => "E音",
            5 => "F音",
            6 => "升F音",
            7 => "G音",
            8 => "降A音",
            9 => "A音",
            10 => "降B音",
            _ => "B音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    Sus2Triad,
    Sus4Triad,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Major6,
    Minor6,
    Major9,
    Dominant9,
    Minor9,
    Dominant7Flat9,
    Dominant7Sharp9,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::MajorTriad => &[0, 4, 7],
            Self::MinorTriad => &[0, 3, 7],
            Self::DiminishedTriad => &[0, 3, 6],
            Self::AugmentedTriad => &[0, 4, 8],
            Self::Sus2Triad => &[0, 2, 7],
            Self::Sus4Triad => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Major6 => &[0, 4, 7, 9],
            Self::Minor6 => &[0, 3, 7, 9],
            Self::Major9 => &[0, 4, 7, 11, 14],
            Self::Dominant9 => &[0, 4, 7, 10, 14],
            Self::Minor9 => &[0, 3, 7, 10, 14],
            Self::Dominant7Flat9 => &[0, 4, 7, 10, 13],
            Self::Dominant7Sharp9 => &[0, 4, 7, 10, 15],
        }
    }

    pub fn voice_count(self) -> usize {
        self.intervals().len()
    }

    pub fn is_triad(self) -> bool {
        self.voice_count() == 3
    }

    pub fn is_seventh(self) -> bool {
        self.voice_count() == 4
    }

    pub fn is_ninth(self) -> bool {
        self.voice_count() == 5
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MajorTriad => "大三和弦",
            Self::MinorTriad => "小三和弦",
            Self::DiminishedTriad => "减三和弦",
            Self::AugmentedTriad => "增三和弦",
            Self::Sus2Triad => "挂二和弦",
            Self::Sus4Triad => "挂四和弦",
            Self::Major7 => "大七和弦",
            Self::Dominant7 => "属七和弦",
            Self::Minor7 => "小七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::MinorMajor7 => "小大七和弦",
            Self::Major6 => "大六和弦",
            Self::Minor6 => "小六和弦",
            Self::Major9 => "大九和弦",
            Self::Dominant9 => "属九和弦",
            Self::Minor9 => "小九和弦",
            Self::Dominant7Flat9 => "属七降九和弦",
            Self::Dominant7Sharp9 => "属七升九和弦",
        }
    }

    pub fn rootless_type_a_intervals(self) -> Option<[u8; 4]> {
        match self {
            Self::Major7 | Self::Major9 => Some([4, 7, 11, 14]),
            Self::Dominant7 | Self::Dominant9 => Some([4, 7, 10, 14]),
            Self::Minor7 | Self::Minor9 => Some([3, 7, 10, 14]),
            Self::HalfDiminished7 => Some([3, 6, 10, 14]),
            Self::Diminished7 => Some([3, 6, 9, 14]),
            Self::MinorMajor7 => Some([3, 7, 11, 14]),
            Self::Major6 => Some([4, 7, 9, 14]),
            Self::Minor6 => Some([3, 7, 9, 14]),
            Self::Dominant7Flat9 => Some([4, 7, 10, 13]),
            Self::Dominant7Sharp9 => Some([4, 7, 10, 15]),
            Self::MajorTriad
            | Self::MinorTriad
            | Self::DiminishedTriad
            | Self::AugmentedTriad
            | Self::Sus2Triad
            | Self::Sus4Triad => None,
        }
    }

    pub fn rootless_type_b_intervals(self) -> Option<[u8; 4]> {
        let type_a = self.rootless_type_a_intervals()?;
        let third = type_a[0];
        let fifth = type_a[1];
        let seventh = type_a[2];
        let ninth = type_a[3];
        Some([seventh, ninth, third + 12, fifth + 12])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingLayout {
    Close,
    Drop2,
    Drop3,
    RootlessA,
    RootlessB,
}

impl VoicingLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Close => "密集排列",
            Self::Drop2 => "次高音降八度排列",
            Self::Drop3 => "第三高音降八度排列",
            Self::RootlessA => "无根音A型排列",
            Self::RootlessB => "无根音B型排列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass_override: Option<PitchClass>,
}

impl ChordSymbol {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass_override: None,
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass_override = Some(bass);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingError {
    InvalidPitchClass(u8),
    InvalidMidiNote(u8),
    InvalidRange {
        min_midi: u8,
        max_midi: u8,
    },
    InvalidInversion {
        inversion: usize,
        voice_count: usize,
    },
    UnsupportedLayoutForChord {
        layout: VoicingLayout,
        quality: ChordQuality,
    },
    NoteOutOfMidiBounds {
        note: i16,
    },
    EmptyProgression,
    EmptyAllowedLayouts,
    NoFeasibleVoicing {
        chord_index: usize,
    },
    InvalidLowIntervalRule {
        interval: u8,
        min_midi: u8,
    },
}

impl fmt::Display for VoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitchClass(v) => {
                write!(f, "无效音级编号 {}，有效范围为 0 至 11", v)
            }
            Self::InvalidMidiNote(v) => {
                write!(f, "无效音高编号 {}，有效范围为 0 至 127", v)
            }
            Self::InvalidRange { min_midi, max_midi } => {
                write!(
                    f,
                    "无效音域范围 {} 至 {}，要求下限不高于上限且不超过 127",
                    min_midi, max_midi
                )
            }
            Self::InvalidInversion {
                inversion,
                voice_count,
            } => {
                write!(
                    f,
                    "无效转位索引 {}，当前和弦声部数为 {}",
                    inversion, voice_count
                )
            }
            Self::UnsupportedLayoutForChord { layout, quality } => {
                write!(
                    f,
                    "和弦类型「{}」不支持排列方式「{}」",
                    quality.label_zh(),
                    layout.label_zh()
                )
            }
            Self::NoteOutOfMidiBounds { note } => {
                write!(f, "计算所得音高 {} 超出标准音域 0 至 127", note)
            }
            Self::EmptyProgression => write!(f, "和弦进行列表为空，无法求解声部进行"),
            Self::EmptyAllowedLayouts => write!(f, "允许的和弦排列列表为空，无法构建候选排列"),
            Self::NoFeasibleVoicing { chord_index } => {
                write!(
                    f,
                    "第 {} 个和弦在当前音域与低音浊度约束下无可用候选排列",
                    chord_index + 1
                )
            }
            Self::InvalidLowIntervalRule { interval, min_midi } => {
                write!(
                    f,
                    "无效低音浊度规则：音程 {} 半音对应最低音高 {} 超出合法范围",
                    interval, min_midi
                )
            }
        }
    }
}

impl std::error::Error for VoicingError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Voicing {
    pub notes: Vec<u8>,
    pub layout: VoicingLayout,
    pub inversion: usize,
}

impl Voicing {
    pub fn lowest(&self) -> Option<u8> {
        self.notes.first().copied()
    }

    pub fn highest(&self) -> Option<u8> {
        self.notes.last().copied()
    }

    pub fn span_semitones(&self) -> u8 {
        match (self.lowest(), self.highest()) {
            (Some(lo), Some(hi)) => hi.saturating_sub(lo),
            _ => 0,
        }
    }

    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        self.notes.iter().map(|n| n % 12).collect()
    }

    pub fn transpose(&self, semitones: i16) -> Result<Self, VoicingError> {
        let mut shifted = Vec::with_capacity(self.notes.len());
        for &note in &self.notes {
            let next = i16::from(note) + semitones;
            if next < i16::from(MIDI_MIN) || next > i16::from(MIDI_MAX) {
                return Err(VoicingError::NoteOutOfMidiBounds { note: next });
            }
            shifted.push(next as u8);
        }
        Ok(Self {
            notes: shifted,
            layout: self.layout,
            inversion: self.inversion,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeConstraint {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl RangeConstraint {
    pub fn new(min_midi: u8, max_midi: u8) -> Result<Self, VoicingError> {
        if min_midi > max_midi || max_midi > MIDI_MAX {
            return Err(VoicingError::InvalidRange { min_midi, max_midi });
        }
        Ok(Self { min_midi, max_midi })
    }

    pub fn standard_keyboard() -> Self {
        Self {
            min_midi: 48,
            max_midi: 84,
        }
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.min_midi && note <= self.max_midi
    }

    pub fn center(self) -> u8 {
        self.min_midi + (self.max_midi - self.min_midi) / 2
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowIntervalLimitRule {
    limits: BTreeMap<u8, u8>,
}

impl LowIntervalLimitRule {
    pub fn standard_limits() -> Self {
        let mut limits = BTreeMap::new();
        limits.insert(1, 52);
        limits.insert(2, 50);
        limits.insert(3, 48);
        limits.insert(4, 46);
        limits.insert(5, 46);
        limits.insert(6, 47);
        limits.insert(7, 34);
        limits.insert(8, 41);
        limits.insert(9, 40);
        limits.insert(10, 38);
        limits.insert(11, 36);
        limits.insert(12, 24);
        Self { limits }
    }

    pub fn custom(limits: BTreeMap<u8, u8>) -> Result<Self, VoicingError> {
        for (&interval, &min_midi) in &limits {
            if interval == 0 || interval > 12 || min_midi > MIDI_MAX {
                return Err(VoicingError::InvalidLowIntervalRule { interval, min_midi });
            }
        }
        Ok(Self { limits })
    }

    pub fn min_lower_note_for_interval(&self, semitones: u8) -> Option<u8> {
        self.limits.get(&semitones).copied()
    }

    pub fn entries(&self) -> &BTreeMap<u8, u8> {
        &self.limits
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowIntervalViolation {
    pub lower_note: u8,
    pub upper_note: u8,
    pub interval_semitones: u8,
    pub min_allowed_lower_note: u8,
    pub deficit_semitones: u8,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeAuditReport {
    pub in_range: bool,
    pub out_of_range_notes: Vec<u8>,
    pub clamped_voicing: Voicing,
    pub octave_shifts_applied: Vec<i8>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMove {
    pub voice_index: usize,
    pub from_midi: u8,
    pub to_midi: u8,
    pub delta_semitones: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingTransition {
    pub voice_moves: Vec<VoiceMove>,
    pub total_semitone_distance: u32,
    pub voice_crossing_count: u32,
    pub common_tone_count: u32,
    pub parallel_perfect_count: u32,
    pub max_leap: u8,
    pub cost: u32,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub range: RangeConstraint,
    pub allowed_layouts: Vec<VoicingLayout>,
    pub low_interval_rules: LowIntervalLimitRule,
    pub reject_low_interval_violations: bool,
    pub low_interval_penalty: u32,
    pub voice_crossing_penalty: u32,
    pub parallel_perfect_penalty: u32,
    pub common_tone_bonus: u32,
    pub max_single_voice_leap: Option<u8>,
    pub large_leap_penalty: u32,
}

impl VoiceLeadingConfig {
    pub fn default_jazz() -> Self {
        Self {
            range: RangeConstraint::standard_keyboard(),
            allowed_layouts: vec![
                VoicingLayout::Close,
                VoicingLayout::Drop2,
                VoicingLayout::Drop3,
                VoicingLayout::RootlessA,
                VoicingLayout::RootlessB,
            ],
            low_interval_rules: LowIntervalLimitRule::standard_limits(),
            reject_low_interval_violations: false,
            low_interval_penalty: 18,
            voice_crossing_penalty: 24,
            parallel_perfect_penalty: 6,
            common_tone_bonus: 2,
            max_single_voice_leap: Some(7),
            large_leap_penalty: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingSolution {
    pub voicings: Vec<Voicing>,
    pub transitions: Vec<VoiceLeadingTransition>,
    pub total_semitone_distance: u32,
    pub total_voice_crossings: u32,
    pub total_low_interval_violations: usize,
    pub total_cost: u32,
    pub per_chord_lil_audits: Vec<Vec<LowIntervalViolation>>,
    pub per_chord_range_audits: Vec<RangeAuditReport>,
    pub summary_zh: String,
}

fn validate_and_push_note(notes: &mut Vec<u8>, candidate: i16) -> Result<(), VoicingError> {
    if candidate < i16::from(MIDI_MIN) || candidate > i16::from(MIDI_MAX) {
        return Err(VoicingError::NoteOutOfMidiBounds { note: candidate });
    }
    notes.push(candidate as u8);
    Ok(())
}

fn rotate_inversion(notes: &mut [u8], inversion: usize) -> Result<(), VoicingError> {
    let count = notes.len();
    if inversion >= count {
        return Err(VoicingError::InvalidInversion {
            inversion,
            voice_count: count,
        });
    }
    for _ in 0..inversion {
        let lowest = notes[0];
        let highest = notes[count - 1];
        let mut raised = i16::from(lowest) + OCTAVE_SEMITONES;
        while raised <= i16::from(highest) {
            raised += OCTAVE_SEMITONES;
        }
        if raised > i16::from(MIDI_MAX) {
            return Err(VoicingError::NoteOutOfMidiBounds { note: raised });
        }
        notes.rotate_left(1);
        notes[count - 1] = raised as u8;
    }
    notes.sort_unstable();
    Ok(())
}

fn anchor_root_near(root: PitchClass, base_octave_midi: u8) -> Result<i16, VoicingError> {
    if base_octave_midi > MIDI_MAX {
        return Err(VoicingError::InvalidMidiNote(base_octave_midi));
    }
    let octave_base = i16::from(base_octave_midi / 12) * OCTAVE_SEMITONES;
    let mut anchored = octave_base + i16::from(root.value());
    if anchored < i16::from(base_octave_midi) {
        anchored += OCTAVE_SEMITONES;
    }
    if anchored > i16::from(MIDI_MAX) {
        return Err(VoicingError::NoteOutOfMidiBounds { note: anchored });
    }
    Ok(anchored)
}

pub fn build_close_voicing(
    chord: &ChordSymbol,
    inversion: usize,
    base_octave_midi: u8,
) -> Result<Voicing, VoicingError> {
    let intervals = chord.quality.intervals();
    if inversion >= intervals.len() {
        return Err(VoicingError::InvalidInversion {
            inversion,
            voice_count: intervals.len(),
        });
    }
    let root_midi = anchor_root_near(chord.root, base_octave_midi)?;
    let mut notes = Vec::with_capacity(intervals.len());
    for &interval in intervals {
        validate_and_push_note(&mut notes, root_midi + i16::from(interval))?;
    }
    rotate_inversion(&mut notes, inversion)?;
    Ok(Voicing {
        notes,
        layout: VoicingLayout::Close,
        inversion,
    })
}

pub fn apply_voicing_layout(
    chord: &ChordSymbol,
    layout: VoicingLayout,
    inversion: usize,
    base_octave_midi: u8,
) -> Result<Voicing, VoicingError> {
    match layout {
        VoicingLayout::Close => build_close_voicing(chord, inversion, base_octave_midi),
        VoicingLayout::Drop2 => {
            if chord.quality.voice_count() < 4 {
                return Err(VoicingError::UnsupportedLayoutForChord {
                    layout,
                    quality: chord.quality,
                });
            }
            let mut close = build_close_voicing(chord, inversion, base_octave_midi)?;
            let target_idx = close.notes.len() - 2;
            let dropped = i16::from(close.notes[target_idx]) - OCTAVE_SEMITONES;
            if dropped < i16::from(MIDI_MIN) {
                return Err(VoicingError::NoteOutOfMidiBounds { note: dropped });
            }
            close.notes[target_idx] = dropped as u8;
            close.notes.sort_unstable();
            close.layout = VoicingLayout::Drop2;
            Ok(close)
        }
        VoicingLayout::Drop3 => {
            if chord.quality.voice_count() < 4 {
                return Err(VoicingError::UnsupportedLayoutForChord {
                    layout,
                    quality: chord.quality,
                });
            }
            let mut close = build_close_voicing(chord, inversion, base_octave_midi)?;
            let target_idx = close.notes.len() - 3;
            let dropped = i16::from(close.notes[target_idx]) - OCTAVE_SEMITONES;
            if dropped < i16::from(MIDI_MIN) {
                return Err(VoicingError::NoteOutOfMidiBounds { note: dropped });
            }
            close.notes[target_idx] = dropped as u8;
            close.notes.sort_unstable();
            close.layout = VoicingLayout::Drop3;
            Ok(close)
        }
        VoicingLayout::RootlessA => {
            let intervals = match chord.quality.rootless_type_a_intervals() {
                Some(v) => v,
                None => {
                    return Err(VoicingError::UnsupportedLayoutForChord {
                        layout,
                        quality: chord.quality,
                    });
                }
            };
            if inversion >= intervals.len() {
                return Err(VoicingError::InvalidInversion {
                    inversion,
                    voice_count: intervals.len(),
                });
            }
            let root_midi = anchor_root_near(chord.root, base_octave_midi)?;
            let mut notes = Vec::with_capacity(intervals.len());
            for interval in intervals {
                validate_and_push_note(&mut notes, root_midi + i16::from(interval))?;
            }
            rotate_inversion(&mut notes, inversion)?;
            Ok(Voicing {
                notes,
                layout: VoicingLayout::RootlessA,
                inversion,
            })
        }
        VoicingLayout::RootlessB => {
            let intervals = match chord.quality.rootless_type_b_intervals() {
                Some(v) => v,
                None => {
                    return Err(VoicingError::UnsupportedLayoutForChord {
                        layout,
                        quality: chord.quality,
                    });
                }
            };
            if inversion >= intervals.len() {
                return Err(VoicingError::InvalidInversion {
                    inversion,
                    voice_count: intervals.len(),
                });
            }
            let root_midi = anchor_root_near(chord.root, base_octave_midi)?;
            let mut notes = Vec::with_capacity(intervals.len());
            for interval in intervals {
                validate_and_push_note(&mut notes, root_midi + i16::from(interval))?;
            }
            rotate_inversion(&mut notes, inversion)?;
            Ok(Voicing {
                notes,
                layout: VoicingLayout::RootlessB,
                inversion,
            })
        }
    }
}

pub fn audit_low_interval_limits(
    voicing: &Voicing,
    rules: &LowIntervalLimitRule,
) -> Vec<LowIntervalViolation> {
    let mut violations = Vec::new();
    for idx in 0..voicing.notes.len() {
        for upper_idx in (idx + 1)..voicing.notes.len() {
            let lower = voicing.notes[idx];
            let upper = voicing.notes[upper_idx];
            let interval = upper.saturating_sub(lower);
            if interval == 0 || interval > 12 {
                continue;
            }
            if let Some(min_allowed) = rules.min_lower_note_for_interval(interval)
                && lower < min_allowed
            {
                let deficit = min_allowed - lower;
                let message = format!(
                    "低音浊度越界：音高 {} 与 {} 构成 {} 半音程，低于最低允许低音 {}（低了 {} 半音）",
                    lower, upper, interval, min_allowed, deficit
                );
                violations.push(LowIntervalViolation {
                    lower_note: lower,
                    upper_note: upper,
                    interval_semitones: interval,
                    min_allowed_lower_note: min_allowed,
                    deficit_semitones: deficit,
                    message,
                });
            }
        }
    }
    violations
}

pub fn audit_and_clamp_range(
    voicing: &Voicing,
    range: RangeConstraint,
) -> Result<RangeAuditReport, VoicingError> {
    if range.min_midi > range.max_midi || range.max_midi > MIDI_MAX {
        return Err(VoicingError::InvalidRange {
            min_midi: range.min_midi,
            max_midi: range.max_midi,
        });
    }
    let mut out_of_range_notes = Vec::new();
    let mut clamped_notes = Vec::with_capacity(voicing.notes.len());
    let mut octave_shifts_applied = Vec::with_capacity(voicing.notes.len());
    let mut diagnostics = Vec::new();

    for &note in &voicing.notes {
        if range.contains(note) {
            clamped_notes.push(note);
            octave_shifts_applied.push(0);
            continue;
        }
        out_of_range_notes.push(note);
        let mut adjusted = i16::from(note);
        let mut shifts: i8 = 0;
        while adjusted < i16::from(range.min_midi)
            && adjusted + OCTAVE_SEMITONES <= i16::from(range.max_midi)
        {
            adjusted += OCTAVE_SEMITONES;
            shifts += 1;
        }
        while adjusted > i16::from(range.max_midi)
            && adjusted - OCTAVE_SEMITONES >= i16::from(range.min_midi)
        {
            adjusted -= OCTAVE_SEMITONES;
            shifts -= 1;
        }
        let final_note = if adjusted < i16::from(range.min_midi) {
            diagnostics.push(format!(
                "音高 {} 经八度折返仍低于下限 {}，已钳位至边界 {}",
                note, range.min_midi, range.min_midi
            ));
            range.min_midi
        } else if adjusted > i16::from(range.max_midi) {
            diagnostics.push(format!(
                "音高 {} 经八度折返仍高于上限 {}，已钳位至边界 {}",
                note, range.max_midi, range.max_midi
            ));
            range.max_midi
        } else {
            diagnostics.push(format!(
                "音高 {} 超出固定音域 {} 至 {}，已通过 {} 个八度折返至 {}",
                note, range.min_midi, range.max_midi, shifts, adjusted
            ));
            adjusted as u8
        };
        clamped_notes.push(final_note);
        octave_shifts_applied.push(shifts);
    }

    clamped_notes.sort_unstable();
    let in_range = out_of_range_notes.is_empty();
    if in_range {
        diagnostics.push(format!(
            "全部 {} 个声部均位于固定音域 {} 至 {} 内",
            voicing.notes.len(),
            range.min_midi,
            range.max_midi
        ));
    }

    Ok(RangeAuditReport {
        in_range,
        out_of_range_notes,
        clamped_voicing: Voicing {
            notes: clamped_notes,
            layout: voicing.layout,
            inversion: voicing.inversion,
        },
        octave_shifts_applied,
        diagnostics,
    })
}

fn next_permutation(slice: &mut [usize]) -> bool {
    if slice.len() < 2 {
        return false;
    }
    let mut pivot = slice.len() - 2;
    while slice[pivot] >= slice[pivot + 1] {
        if pivot == 0 {
            return false;
        }
        pivot -= 1;
    }
    let mut swap_idx = slice.len() - 1;
    while slice[swap_idx] <= slice[pivot] {
        swap_idx -= 1;
    }
    slice.swap(pivot, swap_idx);
    slice[(pivot + 1)..].reverse();
    true
}

fn evaluate_assignment(
    prev_notes: &[u8],
    next_notes: &[u8],
    assignment: &[usize],
    config: &VoiceLeadingConfig,
) -> VoiceLeadingTransition {
    let pair_count = prev_notes.len().min(assignment.len());
    let mut voice_moves = Vec::with_capacity(pair_count);
    let mut total_semitone_distance: u32 = 0;
    let mut common_tone_count: u32 = 0;
    let mut max_leap: u8 = 0;
    let mut large_leap_excess: u32 = 0;

    for idx in 0..pair_count {
        let from_midi = prev_notes[idx];
        let to_midi = next_notes[assignment[idx]];
        let delta = i16::from(to_midi) - i16::from(from_midi);
        let dist = delta.unsigned_abs() as u8;
        total_semitone_distance += u32::from(dist);
        if dist == 0 {
            common_tone_count += 1;
        }
        if dist > max_leap {
            max_leap = dist;
        }
        if let Some(limit) = config.max_single_voice_leap
            && dist > limit
        {
            large_leap_excess += u32::from(dist - limit);
        }
        voice_moves.push(VoiceMove {
            voice_index: idx,
            from_midi,
            to_midi,
            delta_semitones: delta,
        });
    }

    let mut voice_crossing_count: u32 = 0;
    let mut parallel_perfect_count: u32 = 0;

    for i in 0..pair_count {
        for j in (i + 1)..pair_count {
            let prev_lo = prev_notes[i];
            let prev_hi = prev_notes[j];
            let next_lo = next_notes[assignment[i]];
            let next_hi = next_notes[assignment[j]];

            if next_lo > next_hi {
                voice_crossing_count += 1;
            }
            if next_lo > prev_hi || next_hi < prev_lo {
                voice_crossing_count += 1;
            }

            let delta_i = i16::from(next_lo) - i16::from(prev_lo);
            let delta_j = i16::from(next_hi) - i16::from(prev_hi);
            if delta_i != 0 && delta_i.signum() == delta_j.signum() {
                let prev_ic = prev_hi.abs_diff(prev_lo) % 12;
                let next_ic = next_hi.abs_diff(next_lo) % 12;
                if (prev_ic == 7 && next_ic == 7) || (prev_ic == 0 && next_ic == 0) {
                    parallel_perfect_count += 1;
                }
            }
        }
    }

    let mut cost = total_semitone_distance
        .saturating_add(voice_crossing_count.saturating_mul(config.voice_crossing_penalty))
        .saturating_add(parallel_perfect_count.saturating_mul(config.parallel_perfect_penalty))
        .saturating_add(large_leap_excess.saturating_mul(config.large_leap_penalty));
    let bonus = common_tone_count.saturating_mul(config.common_tone_bonus);
    cost = cost.saturating_sub(bonus);

    let mut diagnostics = Vec::new();
    if voice_crossing_count > 0 {
        diagnostics.push(format!("检测到 {} 处声部交叉或越位", voice_crossing_count));
    }
    if parallel_perfect_count > 0 {
        diagnostics.push(format!(
            "检测到 {} 处平行五度或八度进行",
            parallel_perfect_count
        ));
    }
    if common_tone_count > 0 {
        diagnostics.push(format!("保留 {} 个共同音原位不动", common_tone_count));
    }
    if diagnostics.is_empty() {
        diagnostics.push(format!(
            "平滑声部进行，半音总移动距离 {}，最大单声部跳进 {} 半音",
            total_semitone_distance, max_leap
        ));
    }

    VoiceLeadingTransition {
        voice_moves,
        total_semitone_distance,
        voice_crossing_count,
        common_tone_count,
        parallel_perfect_count,
        max_leap,
        cost,
        diagnostics,
    }
}

pub fn solve_pairwise_voice_leading(
    prev: &Voicing,
    next: &Voicing,
    config: &VoiceLeadingConfig,
) -> VoiceLeadingTransition {
    let n = next.notes.len();
    if prev.notes.is_empty() || n == 0 {
        return VoiceLeadingTransition {
            voice_moves: Vec::new(),
            total_semitone_distance: 0,
            voice_crossing_count: 0,
            common_tone_count: 0,
            parallel_perfect_count: 0,
            max_leap: 0,
            cost: 0,
            diagnostics: vec!["空声部排列，无需移动".to_string()],
        };
    }

    let mut perm: Vec<usize> = (0..n).collect();
    let mut best = evaluate_assignment(&prev.notes, &next.notes, &perm, config);
    while next_permutation(&mut perm) {
        let candidate = evaluate_assignment(&prev.notes, &next.notes, &perm, config);
        let better = candidate.cost < best.cost
            || (candidate.cost == best.cost
                && candidate.total_semitone_distance < best.total_semitone_distance)
            || (candidate.cost == best.cost
                && candidate.total_semitone_distance == best.total_semitone_distance
                && candidate.voice_crossing_count < best.voice_crossing_count);
        if better {
            best = candidate;
        }
    }
    best
}

fn enumerate_candidates(
    chord: &ChordSymbol,
    config: &VoiceLeadingConfig,
) -> Vec<(Voicing, Vec<LowIntervalViolation>, u32)> {
    let mut unique_by_notes: BTreeMap<Vec<u8>, (Voicing, Vec<LowIntervalViolation>, u32)> =
        BTreeMap::new();

    let min_base = config.range.min_midi.saturating_sub(12);
    let max_base = config.range.max_midi;

    for &layout in &config.allowed_layouts {
        let inv_limit = match layout {
            VoicingLayout::RootlessA | VoicingLayout::RootlessB => 4,
            VoicingLayout::Close | VoicingLayout::Drop2 | VoicingLayout::Drop3 => {
                chord.quality.voice_count()
            }
        };
        for inversion in 0..inv_limit {
            let mut octave_base = min_base;
            while octave_base <= max_base {
                if let Ok(voicing) = apply_voicing_layout(chord, layout, inversion, octave_base) {
                    let all_in_range = voicing.notes.iter().all(|&n| config.range.contains(n));
                    if all_in_range {
                        let violations =
                            audit_low_interval_limits(&voicing, &config.low_interval_rules);
                        if !config.reject_low_interval_violations || violations.is_empty() {
                            let lil_deficit: u32 = violations
                                .iter()
                                .map(|v| u32::from(v.deficit_semitones))
                                .sum();
                            let intrinsic_cost =
                                lil_deficit.saturating_mul(config.low_interval_penalty);
                            unique_by_notes.entry(voicing.notes.clone()).or_insert((
                                voicing,
                                violations,
                                intrinsic_cost,
                            ));
                        }
                    }
                }
                match octave_base.checked_add(12) {
                    Some(next_base) => octave_base = next_base,
                    None => break,
                }
            }
        }
    }

    unique_by_notes.into_values().collect()
}

pub fn solve_optimal_progression(
    chords: &[ChordSymbol],
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingSolution, VoicingError> {
    if chords.is_empty() {
        return Err(VoicingError::EmptyProgression);
    }
    if config.allowed_layouts.is_empty() {
        return Err(VoicingError::EmptyAllowedLayouts);
    }
    if config.range.min_midi > config.range.max_midi || config.range.max_midi > MIDI_MAX {
        return Err(VoicingError::InvalidRange {
            min_midi: config.range.min_midi,
            max_midi: config.range.max_midi,
        });
    }

    let mut stage_candidates: Vec<Vec<(Voicing, Vec<LowIntervalViolation>, u32)>> =
        Vec::with_capacity(chords.len());
    for (idx, chord) in chords.iter().enumerate() {
        let candidates = enumerate_candidates(chord, config);
        if candidates.is_empty() {
            return Err(VoicingError::NoFeasibleVoicing { chord_index: idx });
        }
        stage_candidates.push(candidates);
    }

    let range_center = i16::from(config.range.center());
    let mut dp_costs: Vec<Vec<u32>> = Vec::with_capacity(chords.len());
    let mut dp_parents: Vec<Vec<Option<usize>>> = Vec::with_capacity(chords.len());
    let mut dp_transitions: Vec<Vec<Option<VoiceLeadingTransition>>> =
        Vec::with_capacity(chords.len());

    let first_stage = &stage_candidates[0];
    let mut first_costs = Vec::with_capacity(first_stage.len());
    let mut first_parents = Vec::with_capacity(first_stage.len());
    let mut first_trans = Vec::with_capacity(first_stage.len());
    for (voicing, _, intrinsic) in first_stage {
        let avg_note = if voicing.notes.is_empty() {
            range_center
        } else {
            let sum: i32 = voicing.notes.iter().map(|&n| i32::from(n)).sum();
            (sum / voicing.notes.len() as i32) as i16
        };
        let center_bias = avg_note.abs_diff(range_center) as u32 / 4;
        first_costs.push(intrinsic.saturating_add(center_bias));
        first_parents.push(None);
        first_trans.push(None);
    }
    dp_costs.push(first_costs);
    dp_parents.push(first_parents);
    dp_transitions.push(first_trans);

    for step in 1..chords.len() {
        let prev_stage = &stage_candidates[step - 1];
        let curr_stage = &stage_candidates[step];
        let mut curr_costs = Vec::with_capacity(curr_stage.len());
        let mut curr_parents = Vec::with_capacity(curr_stage.len());
        let mut curr_trans = Vec::with_capacity(curr_stage.len());

        for (curr_voicing, _, intrinsic) in curr_stage {
            let mut best_cost = u32::MAX;
            let mut best_parent = 0usize;
            let mut best_transition: Option<VoiceLeadingTransition> = None;

            for (prev_idx, (prev_voicing, _, _)) in prev_stage.iter().enumerate() {
                let transition = solve_pairwise_voice_leading(prev_voicing, curr_voicing, config);
                let total = dp_costs[step - 1][prev_idx]
                    .saturating_add(transition.cost)
                    .saturating_add(*intrinsic);
                if total < best_cost {
                    best_cost = total;
                    best_parent = prev_idx;
                    best_transition = Some(transition);
                }
            }

            curr_costs.push(best_cost);
            curr_parents.push(Some(best_parent));
            curr_trans.push(best_transition);
        }

        dp_costs.push(curr_costs);
        dp_parents.push(curr_parents);
        dp_transitions.push(curr_trans);
    }

    let last_step = chords.len() - 1;
    let mut best_last_idx = 0usize;
    let mut best_total_cost = u32::MAX;
    for (idx, &cost) in dp_costs[last_step].iter().enumerate() {
        if cost < best_total_cost {
            best_total_cost = cost;
            best_last_idx = idx;
        }
    }

    let mut chosen_indices = vec![0usize; chords.len()];
    let mut cursor = best_last_idx;
    for step in (0..chords.len()).rev() {
        chosen_indices[step] = cursor;
        if let Some(parent) = dp_parents[step][cursor] {
            cursor = parent;
        }
    }

    let mut voicings = Vec::with_capacity(chords.len());
    let mut per_chord_lil_audits = Vec::with_capacity(chords.len());
    let mut per_chord_range_audits = Vec::with_capacity(chords.len());
    let mut transitions = Vec::with_capacity(chords.len().saturating_sub(1));
    let mut total_semitone_distance: u32 = 0;
    let mut total_voice_crossings: u32 = 0;
    let mut total_low_interval_violations: usize = 0;

    for (step, &cand_idx) in chosen_indices.iter().enumerate() {
        let (voicing, violations, _) = &stage_candidates[step][cand_idx];
        total_low_interval_violations += violations.len();
        let range_audit = audit_and_clamp_range(voicing, config.range)?;
        voicings.push(voicing.clone());
        per_chord_lil_audits.push(violations.clone());
        per_chord_range_audits.push(range_audit);

        if step > 0
            && let Some(trans) = dp_transitions[step][cand_idx].clone()
        {
            total_semitone_distance += trans.total_semitone_distance;
            total_voice_crossings += trans.voice_crossing_count;
            transitions.push(trans);
        }
    }

    let summary_zh = format!(
        "完成 {} 个和弦的最优声部进行求解：半音总移动距离 {}，声部交叉 {} 处，低音浊度告警 {} 处，综合代价 {}",
        chords.len(),
        total_semitone_distance,
        total_voice_crossings,
        total_low_interval_violations,
        best_total_cost
    );

    Ok(VoiceLeadingSolution {
        voicings,
        transitions,
        total_semitone_distance,
        total_voice_crossings,
        total_low_interval_violations,
        total_cost: best_total_cost,
        per_chord_lil_audits,
        per_chord_range_audits,
        summary_zh,
    })
}

#[cfg(test)]
mod tests;
