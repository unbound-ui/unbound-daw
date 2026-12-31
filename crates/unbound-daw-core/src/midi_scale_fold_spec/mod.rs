use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const DEFAULT_PPQ: u32 = 960;
pub const MIDI_PITCH_COUNT: usize = 128;
pub const MIDI_MIN_PITCH: u8 = 0;
pub const MIDI_MAX_PITCH: u8 = 127;
pub const MIDI_MAX_VELOCITY: u8 = 127;
pub const SEMITONES_PER_OCTAVE: u8 = 12;
pub const FULL_CHROMATIC_MASK: u16 = 0b0000_1111_1111_1111;
pub const DEFAULT_MAJOR_MASK: u16 = 0b0000_1010_1011_0101;
pub const DEFAULT_OCTAVE_OFFSET: i8 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleFoldError {
    InvalidRootPitchClass { actual: u8 },
    InvalidMidiPitch { actual: u8 },
    EmptyCustomScaleMask,
    InvalidCustomScaleMask { mask: u16 },
    InvalidPitchRange { min_pitch: u8, max_pitch: u8 },
    InvalidVelocity { actual: u8 },
    RowIndexOutOfBounds { index: usize, row_count: usize },
    NoVisibleRows,
    InvalidPpq { actual: u32 },
}

impl fmt::Display for ScaleFoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRootPitchClass { actual } => {
                write!(f, "根音音级无效：当前值为 {actual}，合法范围为 0 至 11。")
            }
            Self::InvalidMidiPitch { actual } => {
                write!(f, "MIDI 音高越界：当前值为 {actual}，合法范围为 0 至 127。")
            }
            Self::EmptyCustomScaleMask => {
                write!(f, "自定义音阶掩码不能为空，至少需要包含根音。")
            }
            Self::InvalidCustomScaleMask { mask } => {
                write!(
                    f,
                    "自定义音阶掩码非法：掩码 0x{mask:04x} 超出 12 位半音范围（0x0001 至 0x0FFF）。"
                )
            }
            Self::InvalidPitchRange {
                min_pitch,
                max_pitch,
            } => {
                write!(
                    f,
                    "音高区间无效：下限 {min_pitch} 不能大于上限 {max_pitch}，且须位于 0 至 127。"
                )
            }
            Self::InvalidVelocity { actual } => {
                write!(f, "力度值无效：当前值为 {actual}，合法范围为 0 至 127。")
            }
            Self::RowIndexOutOfBounds { index, row_count } => {
                write!(
                    f,
                    "折叠行索引越界：索引 {index} 超出当前总行数 {row_count}。"
                )
            }
            Self::NoVisibleRows => {
                write!(f, "当前折叠模式下没有可显示的音高行。")
            }
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "时间精度 PPQ 无效：当前值为 {actual}，必须大于 0 且不超过 9600。"
                )
            }
        }
    }
}

impl Error for ScaleFoldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScaleKind {
    Chromatic,
    #[default]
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
    DiminishedHalfWhole,
    DiminishedWholeHalf,
    HarmonicMajor,
    DoubleHarmonic,
    PhrygianDominant,
    LydianDominant,
    HungarianMinor,
    Hirajoshi,
    InSen,
    ChineseGong,
    Custom(u16),
}

impl ScaleKind {
    pub const BUILTIN_ALL: [Self; 24] = [
        Self::Chromatic,
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::Blues,
        Self::WholeTone,
        Self::DiminishedHalfWhole,
        Self::DiminishedWholeHalf,
        Self::HarmonicMajor,
        Self::DoubleHarmonic,
        Self::PhrygianDominant,
        Self::LydianDominant,
        Self::HungarianMinor,
        Self::Hirajoshi,
        Self::InSen,
        Self::ChineseGong,
    ];

    pub fn custom_checked(mask: u16) -> Result<Self, ScaleFoldError> {
        if mask == 0 {
            return Err(ScaleFoldError::EmptyCustomScaleMask);
        }
        if (mask & !FULL_CHROMATIC_MASK) != 0 {
            return Err(ScaleFoldError::InvalidCustomScaleMask { mask });
        }
        Ok(Self::Custom(mask | 0x0001))
    }

    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => DEFAULT_MAJOR_MASK,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::WholeTone => 0b0101_0101_0101,
            Self::DiminishedHalfWhole => 0b0110_1101_1011,
            Self::DiminishedWholeHalf => 0b1011_0110_1101,
            Self::HarmonicMajor => 0b1001_1011_0101,
            Self::DoubleHarmonic => 0b1001_1011_0011,
            Self::PhrygianDominant => 0b0101_1011_0011,
            Self::LydianDominant => 0b0110_1101_0101,
            Self::HungarianMinor => 0b1001_1100_1101,
            Self::Hirajoshi => 0b0001_1000_1101,
            Self::InSen => 0b0100_1010_0011,
            Self::ChineseGong => 0b0010_1001_0101,
            Self::Custom(mask) => (mask & FULL_CHROMATIC_MASK) | 0x0001,
        }
    }

    pub fn validate(self) -> Result<(), ScaleFoldError> {
        if let Self::Custom(mask) = self {
            if mask == 0 {
                return Err(ScaleFoldError::EmptyCustomScaleMask);
            }
            if (mask & !FULL_CHROMATIC_MASK) != 0 {
                return Err(ScaleFoldError::InvalidCustomScaleMask { mask });
            }
        }
        Ok(())
    }

    pub const fn degree_count(self) -> u32 {
        self.bitmask().count_ones()
    }

    pub fn intervals(self) -> Vec<u8> {
        let mask = self.bitmask();
        let mut out = Vec::with_capacity(SEMITONES_PER_OCTAVE as usize);
        for semitone in 0..SEMITONES_PER_OCTAVE {
            if (mask & (1_u16 << semitone)) != 0 {
                out.push(semitone);
            }
        }
        out
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Chromatic => "半音阶",
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克利亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音阶",
            Self::DiminishedHalfWhole => "半全减音阶",
            Self::DiminishedWholeHalf => "全半减音阶",
            Self::HarmonicMajor => "和声大调",
            Self::DoubleHarmonic => "双和声调式",
            Self::PhrygianDominant => "弗里几亚属调式",
            Self::LydianDominant => "利底亚属调式",
            Self::HungarianMinor => "匈牙利小调",
            Self::Hirajoshi => "平调子音阶",
            Self::InSen => "阴旋音阶",
            Self::ChineseGong => "宫调式五声",
            Self::Custom(_) => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySignature {
    pub root_pc: u8,
    pub scale: ScaleKind,
    pub prefer_flats: Option<bool>,
}

impl Default for KeySignature {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale: ScaleKind::Major,
            prefer_flats: None,
        }
    }
}

impl KeySignature {
    pub fn new(
        root_pc: u8,
        scale: ScaleKind,
        prefer_flats: Option<bool>,
    ) -> Result<Self, ScaleFoldError> {
        if root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ScaleFoldError::InvalidRootPitchClass { actual: root_pc });
        }
        scale.validate()?;
        Ok(Self {
            root_pc,
            scale,
            prefer_flats,
        })
    }

    pub fn validate(&self) -> Result<(), ScaleFoldError> {
        if self.root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ScaleFoldError::InvalidRootPitchClass {
                actual: self.root_pc,
            });
        }
        self.scale.validate()
    }

    pub const fn is_pitch_in_scale(&self, pitch: u8) -> bool {
        let rel = (pitch % SEMITONES_PER_OCTAVE + SEMITONES_PER_OCTAVE - (self.root_pc % 12))
            % SEMITONES_PER_OCTAVE;
        (self.scale.bitmask() & (1_u16 << rel)) != 0
    }

    pub const fn is_root_pitch(&self, pitch: u8) -> bool {
        (pitch % SEMITONES_PER_OCTAVE) == (self.root_pc % SEMITONES_PER_OCTAVE)
    }

    pub fn scale_degree_of(&self, pitch: u8) -> Option<u8> {
        let rel = (pitch % SEMITONES_PER_OCTAVE + SEMITONES_PER_OCTAVE - (self.root_pc % 12))
            % SEMITONES_PER_OCTAVE;
        let mask = self.scale.bitmask();
        if (mask & (1_u16 << rel)) == 0 {
            return None;
        }
        let lower_mask = (1_u16 << rel) - 1;
        let idx = (mask & lower_mask).count_ones() as u8;
        Some(idx + 1)
    }

    pub fn prefers_flats(&self) -> bool {
        if let Some(explicit) = self.prefer_flats {
            return explicit;
        }
        let minor_family = matches!(
            self.scale,
            ScaleKind::NaturalMinor
                | ScaleKind::HarmonicMinor
                | ScaleKind::MelodicMinor
                | ScaleKind::Dorian
                | ScaleKind::Phrygian
                | ScaleKind::Locrian
                | ScaleKind::PentatonicMinor
                | ScaleKind::Blues
                | ScaleKind::HungarianMinor
        );
        if minor_family {
            matches!(self.root_pc % 12, 2 | 7 | 0 | 5 | 10 | 3)
        } else {
            matches!(self.root_pc % 12, 5 | 10 | 3 | 8 | 1 | 6)
        }
    }

    pub fn display_label_zh(&self) -> String {
        let use_flats = self.prefers_flats();
        let root_name = pitch_class_name_basic(self.root_pc % 12, use_flats);
        format!("{root_name} {}", self.scale.display_name_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SnapDirection {
    #[default]
    NearestPreferDown,
    NearestPreferUp,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapResult {
    pub original_pitch: u8,
    pub snapped_pitch: u8,
    pub semitone_delta: i8,
    pub was_in_scale: bool,
    pub scale_degree: Option<u8>,
    pub octave: i8,
}

pub fn validate_midi_pitch(pitch: u8) -> Result<u8, ScaleFoldError> {
    if pitch > MIDI_MAX_PITCH {
        return Err(ScaleFoldError::InvalidMidiPitch { actual: pitch });
    }
    Ok(pitch)
}

pub fn validate_ppq(ppq: u32) -> Result<u32, ScaleFoldError> {
    if ppq == 0 || ppq > 9600 {
        return Err(ScaleFoldError::InvalidPpq { actual: ppq });
    }
    Ok(ppq)
}

pub const fn midi_octave(pitch: u8) -> i8 {
    (pitch / SEMITONES_PER_OCTAVE) as i8 + DEFAULT_OCTAVE_OFFSET
}

pub fn snap_pitch_to_scale(
    key: &KeySignature,
    pitch: u8,
    direction: SnapDirection,
) -> Result<SnapResult, ScaleFoldError> {
    key.validate()?;
    validate_midi_pitch(pitch)?;
    let was_in_scale = key.is_pitch_in_scale(pitch);
    let snapped_pitch = if was_in_scale {
        pitch
    } else {
        find_snapped_pitch(key, pitch, direction)
    };
    let semitone_delta = (i16::from(snapped_pitch) - i16::from(pitch)) as i8;
    Ok(SnapResult {
        original_pitch: pitch,
        snapped_pitch,
        semitone_delta,
        was_in_scale,
        scale_degree: key.scale_degree_of(snapped_pitch),
        octave: midi_octave(snapped_pitch),
    })
}

fn find_snapped_pitch(key: &KeySignature, pitch: u8, direction: SnapDirection) -> u8 {
    match direction {
        SnapDirection::Up => search_up(key, pitch)
            .or_else(|| search_down(key, pitch))
            .unwrap_or(pitch),
        SnapDirection::Down => search_down(key, pitch)
            .or_else(|| search_up(key, pitch))
            .unwrap_or(pitch),
        SnapDirection::NearestPreferDown => search_nearest(key, pitch, false),
        SnapDirection::NearestPreferUp => search_nearest(key, pitch, true),
    }
}

fn search_up(key: &KeySignature, pitch: u8) -> Option<u8> {
    for delta in 1..=SEMITONES_PER_OCTAVE {
        if let Some(candidate) = pitch.checked_add(delta)
            && candidate <= MIDI_MAX_PITCH
            && key.is_pitch_in_scale(candidate)
        {
            return Some(candidate);
        }
    }
    None
}

fn search_down(key: &KeySignature, pitch: u8) -> Option<u8> {
    for delta in 1..=SEMITONES_PER_OCTAVE {
        if let Some(candidate) = pitch.checked_sub(delta)
            && key.is_pitch_in_scale(candidate)
        {
            return Some(candidate);
        }
    }
    None
}

fn search_nearest(key: &KeySignature, pitch: u8, prefer_up: bool) -> u8 {
    for delta in 1..=SEMITONES_PER_OCTAVE {
        let down = pitch
            .checked_sub(delta)
            .filter(|&p| key.is_pitch_in_scale(p));
        let up = pitch
            .checked_add(delta)
            .filter(|&p| p <= MIDI_MAX_PITCH && key.is_pitch_in_scale(p));
        match (down, up, prefer_up) {
            (Some(d), Some(_), false) => return d,
            (Some(_), Some(u), true) => return u,
            (Some(d), None, _) => return d,
            (None, Some(u), _) => return u,
            (None, None, _) => {}
        }
    }
    pitch
}

pub fn snap_notes_batch(
    key: &KeySignature,
    pitches: &[u8],
    direction: SnapDirection,
) -> Result<Vec<SnapResult>, ScaleFoldError> {
    key.validate()?;
    let mut results = Vec::with_capacity(pitches.len());
    for &pitch in pitches {
        results.push(snap_pitch_to_scale(key, pitch, direction)?);
    }
    Ok(results)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DiatonicTransposeMode {
    #[default]
    SnapBeforeTranspose,
    PreserveChromaticOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeResult {
    pub original_pitch: u8,
    pub transposed_pitch: u8,
    pub degree_delta: i16,
    pub semitone_delta: i16,
    pub original_in_scale: bool,
    pub clamped_to_midi_bounds: bool,
}

pub fn transpose_diatonic(
    key: &KeySignature,
    pitch: u8,
    degree_delta: i16,
    mode: DiatonicTransposeMode,
) -> Result<TransposeResult, ScaleFoldError> {
    key.validate()?;
    validate_midi_pitch(pitch)?;
    let original_in_scale = key.is_pitch_in_scale(pitch);
    if degree_delta == 0 {
        let target = match mode {
            DiatonicTransposeMode::SnapBeforeTranspose if !original_in_scale => {
                find_snapped_pitch(key, pitch, SnapDirection::NearestPreferDown)
            }
            _ => pitch,
        };
        return Ok(TransposeResult {
            original_pitch: pitch,
            transposed_pitch: target,
            degree_delta: 0,
            semitone_delta: i16::from(target) - i16::from(pitch),
            original_in_scale,
            clamped_to_midi_bounds: false,
        });
    }

    let (base_pitch, chromatic_offset) = if original_in_scale {
        (pitch, 0_i16)
    } else {
        match mode {
            DiatonicTransposeMode::SnapBeforeTranspose => {
                let snapped = find_snapped_pitch(key, pitch, SnapDirection::NearestPreferDown);
                (snapped, 0_i16)
            }
            DiatonicTransposeMode::PreserveChromaticOffset => {
                let lower = search_down(key, pitch).unwrap_or(pitch);
                let offset = i16::from(pitch) - i16::from(lower);
                (lower, offset)
            }
        }
    };

    let (stepped, hit_bound) = step_scale_degrees(key, base_pitch, degree_delta);
    let raw_target = i16::from(stepped) + chromatic_offset;
    let clamped_to_midi_bounds = hit_bound
        || raw_target < i16::from(MIDI_MIN_PITCH)
        || raw_target > i16::from(MIDI_MAX_PITCH);
    let transposed_pitch =
        raw_target.clamp(i16::from(MIDI_MIN_PITCH), i16::from(MIDI_MAX_PITCH)) as u8;
    let semitone_delta = i16::from(transposed_pitch) - i16::from(pitch);

    Ok(TransposeResult {
        original_pitch: pitch,
        transposed_pitch,
        degree_delta,
        semitone_delta,
        original_in_scale,
        clamped_to_midi_bounds,
    })
}

fn step_scale_degrees(key: &KeySignature, start_pitch: u8, degree_delta: i16) -> (u8, bool) {
    let mut current = start_pitch;
    let mut hit_bound = false;
    let steps = degree_delta.unsigned_abs();
    if degree_delta > 0 {
        for _ in 0..steps {
            match find_next_scale_pitch_above(key, current) {
                Some(next) => current = next,
                None => {
                    hit_bound = true;
                    break;
                }
            }
        }
    } else {
        for _ in 0..steps {
            match find_next_scale_pitch_below(key, current) {
                Some(prev) => current = prev,
                None => {
                    hit_bound = true;
                    break;
                }
            }
        }
    }
    (current, hit_bound)
}

fn find_next_scale_pitch_above(key: &KeySignature, pitch: u8) -> Option<u8> {
    let mut candidate = pitch.checked_add(1)?;
    while candidate <= MIDI_MAX_PITCH {
        if key.is_pitch_in_scale(candidate) {
            return Some(candidate);
        }
        candidate = candidate.checked_add(1)?;
    }
    None
}

fn find_next_scale_pitch_below(key: &KeySignature, pitch: u8) -> Option<u8> {
    let mut candidate = pitch.checked_sub(1)?;
    loop {
        if key.is_pitch_in_scale(candidate) {
            return Some(candidate);
        }
        if candidate == MIDI_MIN_PITCH {
            return None;
        }
        candidate -= 1;
    }
}

pub fn transpose_diatonic_batch(
    key: &KeySignature,
    pitches: &[u8],
    degree_delta: i16,
    mode: DiatonicTransposeMode,
) -> Result<Vec<TransposeResult>, ScaleFoldError> {
    key.validate()?;
    let mut results = Vec::with_capacity(pitches.len());
    for &pitch in pitches {
        results.push(transpose_diatonic(key, pitch, degree_delta, mode)?);
    }
    Ok(results)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Accidental {
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
}

impl Accidental {
    pub const fn ascii_symbol(self) -> &'static str {
        match self {
            Self::Natural => "",
            Self::Sharp => "#",
            Self::Flat => "b",
            Self::DoubleSharp => "x",
            Self::DoubleFlat => "bb",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Natural => "还原",
            Self::Sharp => "升",
            Self::Flat => "降",
            Self::DoubleSharp => "重升",
            Self::DoubleFlat => "重降",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SpellingPolicy {
    #[default]
    AutoByKey,
    PreferSharps,
    PreferFlats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnharmonicSpelling {
    pub letter: char,
    pub accidental: Accidental,
    pub pitch_class: u8,
    pub octave: Option<i8>,
    pub label: String,
    pub label_with_octave: Option<String>,
}

const SHARP_SPELLINGS: [(char, Accidental); 12] = [
    ('C', Accidental::Natural),
    ('C', Accidental::Sharp),
    ('D', Accidental::Natural),
    ('D', Accidental::Sharp),
    ('E', Accidental::Natural),
    ('F', Accidental::Natural),
    ('F', Accidental::Sharp),
    ('G', Accidental::Natural),
    ('G', Accidental::Sharp),
    ('A', Accidental::Natural),
    ('A', Accidental::Sharp),
    ('B', Accidental::Natural),
];

const FLAT_SPELLINGS: [(char, Accidental); 12] = [
    ('C', Accidental::Natural),
    ('D', Accidental::Flat),
    ('D', Accidental::Natural),
    ('E', Accidental::Flat),
    ('E', Accidental::Natural),
    ('F', Accidental::Natural),
    ('G', Accidental::Flat),
    ('G', Accidental::Natural),
    ('A', Accidental::Flat),
    ('A', Accidental::Natural),
    ('B', Accidental::Flat),
    ('B', Accidental::Natural),
];

fn pitch_class_name_basic(pc: u8, use_flats: bool) -> String {
    let table = if use_flats {
        &FLAT_SPELLINGS
    } else {
        &SHARP_SPELLINGS
    };
    let (letter, accidental) = table[usize::from(pc % SEMITONES_PER_OCTAVE)];
    format!("{letter}{}", accidental.ascii_symbol())
}

pub fn resolve_use_flats(key: &KeySignature, policy: SpellingPolicy) -> bool {
    match policy {
        SpellingPolicy::AutoByKey => key.prefers_flats(),
        SpellingPolicy::PreferSharps => false,
        SpellingPolicy::PreferFlats => true,
    }
}

pub fn spell_pitch_class(
    key: &KeySignature,
    pitch_class: u8,
    policy: SpellingPolicy,
) -> Result<EnharmonicSpelling, ScaleFoldError> {
    key.validate()?;
    if pitch_class >= SEMITONES_PER_OCTAVE {
        return Err(ScaleFoldError::InvalidRootPitchClass {
            actual: pitch_class,
        });
    }
    let use_flats = resolve_use_flats(key, policy);
    let table = if use_flats {
        &FLAT_SPELLINGS
    } else {
        &SHARP_SPELLINGS
    };
    let (letter, accidental) = table[usize::from(pitch_class)];
    let label = format!("{letter}{}", accidental.ascii_symbol());
    Ok(EnharmonicSpelling {
        letter,
        accidental,
        pitch_class,
        octave: None,
        label,
        label_with_octave: None,
    })
}

pub fn spell_midi_pitch(
    key: &KeySignature,
    pitch: u8,
    policy: SpellingPolicy,
) -> Result<EnharmonicSpelling, ScaleFoldError> {
    key.validate()?;
    validate_midi_pitch(pitch)?;
    let pc = pitch % SEMITONES_PER_OCTAVE;
    let octave = midi_octave(pitch);
    let mut spelling = spell_pitch_class(key, pc, policy)?;
    let full = format!("{}{octave}", spelling.label);
    spelling.octave = Some(octave);
    spelling.label_with_octave = Some(full);
    Ok(spelling)
}

pub fn format_midi_label(pitch: u8, use_flats: bool) -> Result<String, ScaleFoldError> {
    validate_midi_pitch(pitch)?;
    let name = pitch_class_name_basic(pitch % SEMITONES_PER_OCTAVE, use_flats);
    let octave = midi_octave(pitch);
    Ok(format!("{name}{octave}"))
}

pub fn enharmonic_alternatives(
    pitch_class: u8,
) -> Result<Vec<(&'static str, Accidental)>, ScaleFoldError> {
    if pitch_class >= SEMITONES_PER_OCTAVE {
        return Err(ScaleFoldError::InvalidRootPitchClass {
            actual: pitch_class,
        });
    }
    let out = match pitch_class {
        0 => vec![
            ("C", Accidental::Natural),
            ("B#", Accidental::Sharp),
            ("Dbb", Accidental::DoubleFlat),
        ],
        1 => vec![
            ("C#", Accidental::Sharp),
            ("Db", Accidental::Flat),
            ("Bx", Accidental::DoubleSharp),
        ],
        2 => vec![
            ("D", Accidental::Natural),
            ("Cx", Accidental::DoubleSharp),
            ("Ebb", Accidental::DoubleFlat),
        ],
        3 => vec![("D#", Accidental::Sharp), ("Eb", Accidental::Flat)],
        4 => vec![("E", Accidental::Natural), ("Fb", Accidental::Flat)],
        5 => vec![("F", Accidental::Natural), ("E#", Accidental::Sharp)],
        6 => vec![("F#", Accidental::Sharp), ("Gb", Accidental::Flat)],
        7 => vec![
            ("G", Accidental::Natural),
            ("Fx", Accidental::DoubleSharp),
            ("Abb", Accidental::DoubleFlat),
        ],
        8 => vec![("G#", Accidental::Sharp), ("Ab", Accidental::Flat)],
        9 => vec![
            ("A", Accidental::Natural),
            ("Gx", Accidental::DoubleSharp),
            ("Bbb", Accidental::DoubleFlat),
        ],
        10 => vec![("A#", Accidental::Sharp), ("Bb", Accidental::Flat)],
        11 => vec![("B", Accidental::Natural), ("Cb", Accidental::Flat)],
        _ => Vec::new(),
    };
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OutOfScaleSeverity {
    Info,
    Warning,
    Critical,
}

impl OutOfScaleSeverity {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticNoteInput {
    pub note_id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfScaleFinding {
    pub note_id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub velocity: u8,
    pub severity: OutOfScaleSeverity,
    pub nearest_down: Option<u8>,
    pub nearest_up: Option<u8>,
    pub recommended_pitch: u8,
    pub semitone_distance: u8,
    pub spelling_label: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfScaleDiagnosticReport {
    pub key_label_zh: String,
    pub total_notes: usize,
    pub in_scale_count: usize,
    pub out_of_scale_count: usize,
    pub in_scale_ratio_milli: u16,
    pub findings: Vec<OutOfScaleFinding>,
}

pub fn diagnose_out_of_scale_notes(
    key: &KeySignature,
    notes: &[DiagnosticNoteInput],
    direction: SnapDirection,
) -> Result<OutOfScaleDiagnosticReport, ScaleFoldError> {
    key.validate()?;
    let mut in_scale_count = 0_usize;
    let mut findings = Vec::new();
    let use_flats = key.prefers_flats();

    for note in notes {
        validate_midi_pitch(note.pitch)?;
        if note.velocity > MIDI_MAX_VELOCITY {
            return Err(ScaleFoldError::InvalidVelocity {
                actual: note.velocity,
            });
        }
        if key.is_pitch_in_scale(note.pitch) {
            in_scale_count += 1;
            continue;
        }
        let nearest_down = search_down(key, note.pitch);
        let nearest_up = search_up(key, note.pitch);
        let recommended_pitch = find_snapped_pitch(key, note.pitch, direction);
        let semitone_distance = recommended_pitch.abs_diff(note.pitch);
        let severity = classify_out_of_scale_severity(semitone_distance, note.velocity);
        let spelling_label = format_midi_label(note.pitch, use_flats)?;
        let recommended_label = format_midi_label(recommended_pitch, use_flats)?;
        let message_zh = format!(
            "音符 #{id}（{spelling_label}，MIDI {pitch}，起音 {tick} tick）不在当前调式「{key_label}」内，偏离最近音阶音 {dist} 半音，建议吸附至 {recommended_label}（MIDI {rec}）。",
            id = note.note_id,
            pitch = note.pitch,
            tick = note.start_tick,
            key_label = key.display_label_zh(),
            dist = semitone_distance,
            rec = recommended_pitch,
        );
        findings.push(OutOfScaleFinding {
            note_id: note.note_id,
            pitch: note.pitch,
            start_tick: note.start_tick,
            velocity: note.velocity,
            severity,
            nearest_down,
            nearest_up,
            recommended_pitch,
            semitone_distance,
            spelling_label,
            message_zh,
        });
    }

    let total_notes = notes.len();
    let out_of_scale_count = findings.len();
    let in_scale_ratio_milli = if total_notes == 0 {
        1000
    } else {
        ((in_scale_count as u128 * 1000) / (total_notes as u128)) as u16
    };

    Ok(OutOfScaleDiagnosticReport {
        key_label_zh: key.display_label_zh(),
        total_notes,
        in_scale_count,
        out_of_scale_count,
        in_scale_ratio_milli,
        findings,
    })
}

fn classify_out_of_scale_severity(semitone_distance: u8, velocity: u8) -> OutOfScaleSeverity {
    if semitone_distance >= 2 || velocity >= 100 {
        OutOfScaleSeverity::Critical
    } else if velocity <= 32 {
        OutOfScaleSeverity::Info
    } else {
        OutOfScaleSeverity::Warning
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FoldMode {
    #[default]
    AllRows,
    InScaleOnly,
    InScalePlusUsedNotes,
    UsedNotesOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldRow {
    pub row_index: usize,
    pub pitch: u8,
    pub in_scale: bool,
    pub is_root: bool,
    pub scale_degree: Option<u8>,
    pub octave: i8,
    pub is_used: bool,
    pub spelling: EnharmonicSpelling,
    pub visible_reason_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleFoldMap {
    key: KeySignature,
    mode: FoldMode,
    rows: Vec<FoldRow>,
    pitch_to_row: [Option<usize>; MIDI_PITCH_COUNT],
}

impl ScaleFoldMap {
    pub fn build(
        key: KeySignature,
        mode: FoldMode,
        used_pitches: &BTreeSet<u8>,
        spelling_policy: SpellingPolicy,
    ) -> Result<Self, ScaleFoldError> {
        key.validate()?;
        for &pitch in used_pitches {
            validate_midi_pitch(pitch)?;
        }

        let mut rows = Vec::with_capacity(MIDI_PITCH_COUNT);
        let mut pitch_to_row = [None; MIDI_PITCH_COUNT];

        for pitch in (MIDI_MIN_PITCH..=MIDI_MAX_PITCH).rev() {
            let in_scale = key.is_pitch_in_scale(pitch);
            let is_used = used_pitches.contains(&pitch);
            let visible_reason_zh = match mode {
                FoldMode::AllRows => {
                    if in_scale {
                        "音阶内音高"
                    } else {
                        "全部音高展开"
                    }
                }
                FoldMode::InScaleOnly => {
                    if !in_scale {
                        continue;
                    }
                    "音阶内音高"
                }
                FoldMode::InScalePlusUsedNotes => {
                    if in_scale {
                        "音阶内音高"
                    } else if is_used {
                        "已用离调音保留"
                    } else {
                        continue;
                    }
                }
                FoldMode::UsedNotesOnly => {
                    if !is_used {
                        continue;
                    }
                    "已使用音高"
                }
            };

            let row_index = rows.len();
            pitch_to_row[usize::from(pitch)] = Some(row_index);
            let spelling = spell_midi_pitch(&key, pitch, spelling_policy)?;
            rows.push(FoldRow {
                row_index,
                pitch,
                in_scale,
                is_root: key.is_root_pitch(pitch),
                scale_degree: key.scale_degree_of(pitch),
                octave: midi_octave(pitch),
                is_used,
                spelling,
                visible_reason_zh,
            });
        }

        if rows.is_empty() {
            return Err(ScaleFoldError::NoVisibleRows);
        }

        Ok(Self {
            key,
            mode,
            rows,
            pitch_to_row,
        })
    }

    pub const fn key(&self) -> &KeySignature {
        &self.key
    }

    pub const fn mode(&self) -> FoldMode {
        self.mode
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn rows(&self) -> &[FoldRow] {
        &self.rows
    }

    pub fn row_for_pitch(&self, pitch: u8) -> Option<usize> {
        self.pitch_to_row.get(usize::from(pitch)).copied().flatten()
    }

    pub fn pitch_for_row(&self, row_index: usize) -> Option<u8> {
        self.rows.get(row_index).map(|row| row.pitch)
    }

    pub fn row_checked(&self, row_index: usize) -> Result<&FoldRow, ScaleFoldError> {
        self.rows
            .get(row_index)
            .ok_or(ScaleFoldError::RowIndexOutOfBounds {
                index: row_index,
                row_count: self.rows.len(),
            })
    }

    pub fn nearest_visible_pitch(&self, pitch: u8) -> Result<u8, ScaleFoldError> {
        validate_midi_pitch(pitch)?;
        if self.row_for_pitch(pitch).is_some() {
            return Ok(pitch);
        }
        self.rows
            .iter()
            .min_by_key(|row| (row.pitch.abs_diff(pitch), row.pitch))
            .map(|row| row.pitch)
            .ok_or(ScaleFoldError::NoVisibleRows)
    }

    pub fn visible_pitches_in_range(
        &self,
        min_pitch: u8,
        max_pitch: u8,
    ) -> Result<Vec<&FoldRow>, ScaleFoldError> {
        validate_midi_pitch(min_pitch)?;
        validate_midi_pitch(max_pitch)?;
        if min_pitch > max_pitch {
            return Err(ScaleFoldError::InvalidPitchRange {
                min_pitch,
                max_pitch,
            });
        }
        Ok(self
            .rows
            .iter()
            .filter(|row| row.pitch >= min_pitch && row.pitch <= max_pitch)
            .collect())
    }

    pub fn roundtrip_consistent(&self) -> bool {
        self.rows
            .iter()
            .enumerate()
            .all(|(idx, row)| row.row_index == idx && self.row_for_pitch(row.pitch) == Some(idx))
    }
}

#[cfg(test)]
mod tests;
