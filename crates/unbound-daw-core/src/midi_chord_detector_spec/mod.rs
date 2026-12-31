#[cfg(test)]
mod tests;

use std::fmt;

const STANDARD_PPQ: u64 = 960;
const MAX_SOURCE_PPQ: u32 = 9600;
const PITCH_CLASS_COUNT: usize = 12;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CC: u8 = 127;
const MIDI_NOTE_SLOTS: usize = 128;
const DEFAULT_SUSTAIN_CC: u8 = 64;
const DEFAULT_SUSTAIN_THRESHOLD: u8 = 64;
const MAX_CANDIDATE_MATCHES: usize = 48;

const SHARP_NAMES: [&str; PITCH_CLASS_COUNT] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const FLAT_NAMES: [&str; PITCH_CLASS_COUNT] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

const ALL_QUALITIES: [ChordQuality; 31] = [
    ChordQuality::Major,
    ChordQuality::Minor,
    ChordQuality::Diminished,
    ChordQuality::Augmented,
    ChordQuality::Sus2,
    ChordQuality::Sus4,
    ChordQuality::Power5,
    ChordQuality::Major6,
    ChordQuality::Minor6,
    ChordQuality::Dominant7,
    ChordQuality::Major7,
    ChordQuality::Minor7,
    ChordQuality::HalfDiminished7,
    ChordQuality::Diminished7,
    ChordQuality::MinorMajor7,
    ChordQuality::Augmented7,
    ChordQuality::AugmentedMajor7,
    ChordQuality::Dominant7Sus4,
    ChordQuality::Dominant7Sus2,
    ChordQuality::Add9,
    ChordQuality::MinorAdd9,
    ChordQuality::Major69,
    ChordQuality::Dominant9,
    ChordQuality::Major9,
    ChordQuality::Minor9,
    ChordQuality::Dominant7b9,
    ChordQuality::Dominant7s9,
    ChordQuality::Dominant11,
    ChordQuality::Minor11,
    ChordQuality::Major13,
    ChordQuality::Dominant13,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordDetectorError {
    InvalidMidiNote { note: u8 },
    InvalidPitchClass { pitch_class: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidController { controller: u8 },
    InvalidPpq { ppq: u32 },
    TickOverflow { raw_tick: i64 },
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    BufferTooSmall { required: usize, actual: usize },
    SnapshotUnsorted { prev_tick: u64, next_tick: u64 },
    SnapshotOverlap { prev_end: u64, next_start: u64 },
}

impl fmt::Display for ChordDetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{note}，有效范围为 0..=127")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "无效的音级编号：{pitch_class}，有效范围为 0..=11")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的 MIDI 力度值：{velocity}，有效范围为 0..=127")
            }
            Self::InvalidController { controller } => {
                write!(
                    f,
                    "无效的 MIDI 控制器编号：{controller}，有效范围为 0..=127"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 分辨率：{ppq}，有效范围为 1..=9600")
            }
            Self::TickOverflow { raw_tick } => {
                write!(f, "刻度换算溢出：原始刻度 {raw_tick}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效的时间区间：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::BufferTooSmall { required, actual } => {
                write!(
                    f,
                    "输出缓冲区容量不足：需要 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::SnapshotUnsorted {
                prev_tick,
                next_tick,
            } => {
                write!(
                    f,
                    "和弦快照时间轴未按升序排列：前段起始 {prev_tick} 大于后段起始 {next_tick}"
                )
            }
            Self::SnapshotOverlap {
                prev_end,
                next_start,
            } => {
                write!(
                    f,
                    "和弦快照区间存在重叠：前段结束 {prev_end} 大于后段起始 {next_start}"
                )
            }
        }
    }
}

impl std::error::Error for ChordDetectorError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccidentalStyle {
    #[default]
    Sharp,
    Flat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Power5,
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major6,
    Minor6,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Augmented7,
    AugmentedMajor7,
    Dominant7Sus4,
    Dominant7Sus2,
    Add9,
    MinorAdd9,
    Major69,
    Dominant9,
    Major9,
    Minor9,
    Dominant7b9,
    Dominant7s9,
    Dominant11,
    Minor11,
    Major13,
    Dominant13,
}

impl ChordQuality {
    pub fn interval_mask(self) -> u16 {
        match self {
            Self::Power5 => mask_of(&[0, 7]),
            Self::Major => mask_of(&[0, 4, 7]),
            Self::Minor => mask_of(&[0, 3, 7]),
            Self::Diminished => mask_of(&[0, 3, 6]),
            Self::Augmented => mask_of(&[0, 4, 8]),
            Self::Sus2 => mask_of(&[0, 2, 7]),
            Self::Sus4 => mask_of(&[0, 5, 7]),
            Self::Major6 => mask_of(&[0, 4, 7, 9]),
            Self::Minor6 => mask_of(&[0, 3, 7, 9]),
            Self::Dominant7 => mask_of(&[0, 4, 7, 10]),
            Self::Major7 => mask_of(&[0, 4, 7, 11]),
            Self::Minor7 => mask_of(&[0, 3, 7, 10]),
            Self::HalfDiminished7 => mask_of(&[0, 3, 6, 10]),
            Self::Diminished7 => mask_of(&[0, 3, 6, 9]),
            Self::MinorMajor7 => mask_of(&[0, 3, 7, 11]),
            Self::Augmented7 => mask_of(&[0, 4, 8, 10]),
            Self::AugmentedMajor7 => mask_of(&[0, 4, 8, 11]),
            Self::Dominant7Sus4 => mask_of(&[0, 5, 7, 10]),
            Self::Dominant7Sus2 => mask_of(&[0, 2, 7, 10]),
            Self::Add9 => mask_of(&[0, 2, 4, 7]),
            Self::MinorAdd9 => mask_of(&[0, 2, 3, 7]),
            Self::Major69 => mask_of(&[0, 2, 4, 7, 9]),
            Self::Dominant9 => mask_of(&[0, 2, 4, 7, 10]),
            Self::Major9 => mask_of(&[0, 2, 4, 7, 11]),
            Self::Minor9 => mask_of(&[0, 2, 3, 7, 10]),
            Self::Dominant7b9 => mask_of(&[0, 1, 4, 7, 10]),
            Self::Dominant7s9 => mask_of(&[0, 3, 4, 7, 10]),
            Self::Dominant11 => mask_of(&[0, 2, 4, 5, 7, 10]),
            Self::Minor11 => mask_of(&[0, 2, 3, 5, 7, 10]),
            Self::Major13 => mask_of(&[0, 2, 4, 7, 9, 11]),
            Self::Dominant13 => mask_of(&[0, 2, 4, 7, 9, 10]),
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Power5 => "5",
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Major6 => "6",
            Self::Minor6 => "m6",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::Augmented7 => "aug7",
            Self::AugmentedMajor7 => "maj7#5",
            Self::Dominant7Sus4 => "7sus4",
            Self::Dominant7Sus2 => "7sus2",
            Self::Add9 => "add9",
            Self::MinorAdd9 => "madd9",
            Self::Major69 => "6/9",
            Self::Dominant9 => "9",
            Self::Major9 => "maj9",
            Self::Minor9 => "m9",
            Self::Dominant7b9 => "7b9",
            Self::Dominant7s9 => "7#9",
            Self::Dominant11 => "11",
            Self::Minor11 => "m11",
            Self::Major13 => "maj13",
            Self::Dominant13 => "13",
        }
    }

    pub fn zh_label(self) -> &'static str {
        match self {
            Self::Power5 => "强力和弦",
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Major6 => "大六和弦",
            Self::Minor6 => "小六和弦",
            Self::Dominant7 => "属七和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::MinorMajor7 => "小大七和弦",
            Self::Augmented7 => "增七和弦",
            Self::AugmentedMajor7 => "增大七和弦",
            Self::Dominant7Sus4 => "属七挂四和弦",
            Self::Dominant7Sus2 => "属七挂二和弦",
            Self::Add9 => "加九和弦",
            Self::MinorAdd9 => "小加九和弦",
            Self::Major69 => "六九和弦",
            Self::Dominant9 => "属九和弦",
            Self::Major9 => "大九和弦",
            Self::Minor9 => "小九和弦",
            Self::Dominant7b9 => "属七降九和弦",
            Self::Dominant7s9 => "属七升九和弦",
            Self::Dominant11 => "属十一和弦",
            Self::Minor11 => "小十一和弦",
            Self::Major13 => "大十三和弦",
            Self::Dominant13 => "属十三和弦",
        }
    }

    pub fn expected_tones(self) -> u8 {
        self.interval_mask().count_ones() as u8
    }

    pub fn is_triad(self) -> bool {
        matches!(
            self,
            Self::Major
                | Self::Minor
                | Self::Diminished
                | Self::Augmented
                | Self::Sus2
                | Self::Sus4
        )
    }

    pub fn is_seventh(self) -> bool {
        matches!(
            self,
            Self::Dominant7
                | Self::Major7
                | Self::Minor7
                | Self::HalfDiminished7
                | Self::Diminished7
                | Self::MinorMajor7
                | Self::Augmented7
                | Self::AugmentedMajor7
                | Self::Dominant7Sus4
                | Self::Dominant7Sus2
        )
    }

    pub fn is_extended(self) -> bool {
        self.expected_tones() >= 5
    }

    fn base_priority(self) -> i32 {
        match self {
            Self::Major | Self::Minor => 140,
            Self::Diminished | Self::Augmented => 128,
            Self::Sus4 | Self::Sus2 => 118,
            Self::Dominant7 | Self::Major7 | Self::Minor7 => 136,
            Self::HalfDiminished7 | Self::Diminished7 => 130,
            Self::Major6 | Self::Minor6 => 112,
            Self::MinorMajor7 => 122,
            Self::Augmented7 | Self::AugmentedMajor7 => 116,
            Self::Dominant7Sus4 | Self::Dominant7Sus2 => 120,
            Self::Add9 | Self::MinorAdd9 => 114,
            Self::Major69 => 110,
            Self::Dominant9 | Self::Major9 | Self::Minor9 => 134,
            Self::Dominant7b9 | Self::Dominant7s9 => 124,
            Self::Dominant11 | Self::Minor11 => 126,
            Self::Major13 | Self::Dominant13 => 132,
            Self::Power5 => 90,
        }
    }

    fn is_symmetric(self) -> bool {
        matches!(self, Self::Augmented | Self::Diminished7)
    }

    fn allows_omitted_fifth(self) -> bool {
        matches!(
            self,
            Self::Dominant7
                | Self::Major7
                | Self::Minor7
                | Self::MinorMajor7
                | Self::Dominant9
                | Self::Major9
                | Self::Minor9
                | Self::Dominant7b9
                | Self::Dominant7s9
                | Self::Dominant11
                | Self::Minor11
                | Self::Major13
                | Self::Dominant13
        )
    }

    fn inversion_tones(self) -> &'static [u8] {
        match self {
            Self::Power5 => &[0, 7],
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major6 => &[0, 4, 7, 9],
            Self::Minor6 => &[0, 3, 7, 9],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Augmented7 => &[0, 4, 8, 10],
            Self::AugmentedMajor7 => &[0, 4, 8, 11],
            Self::Dominant7Sus4 => &[0, 5, 7, 10],
            Self::Dominant7Sus2 => &[0, 2, 7, 10],
            Self::Add9 => &[0, 4, 7, 2],
            Self::MinorAdd9 => &[0, 3, 7, 2],
            Self::Major69 => &[0, 4, 7, 9, 2],
            Self::Dominant9 => &[0, 4, 7, 10, 2],
            Self::Major9 => &[0, 4, 7, 11, 2],
            Self::Minor9 => &[0, 3, 7, 10, 2],
            Self::Dominant7b9 => &[0, 4, 7, 10, 1],
            Self::Dominant7s9 => &[0, 4, 7, 10, 3],
            Self::Dominant11 => &[0, 4, 7, 10, 2, 5],
            Self::Minor11 => &[0, 3, 7, 10, 2, 5],
            Self::Major13 => &[0, 4, 7, 11, 2, 9],
            Self::Dominant13 => &[0, 4, 7, 10, 2, 9],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InversionKind {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
    SlashBass,
}

impl InversionKind {
    pub fn zh_label(self) -> &'static str {
        match self {
            Self::RootPosition => "原位",
            Self::FirstInversion => "第一转位",
            Self::SecondInversion => "第二转位",
            Self::ThirdInversion => "第三转位",
            Self::SlashBass => "斜杠低音",
        }
    }

    pub fn inversion_index(self) -> Option<u8> {
        match self {
            Self::RootPosition => Some(0),
            Self::FirstInversion => Some(1),
            Self::SecondInversion => Some(2),
            Self::ThirdInversion => Some(3),
            Self::SlashBass => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordDetectorConfig {
    pub accidental_style: AccidentalStyle,
    pub allow_power_chords: bool,
    pub allow_slash_chords: bool,
    pub allow_omitted_fifth: bool,
    pub prefer_bass_as_root_on_tie: bool,
    pub sustain_cc: u8,
    pub sustain_threshold: u8,
}

impl Default for ChordDetectorConfig {
    fn default() -> Self {
        Self {
            accidental_style: AccidentalStyle::Sharp,
            allow_power_chords: true,
            allow_slash_chords: true,
            allow_omitted_fifth: true,
            prefer_bass_as_root_on_tie: true,
            sustain_cc: DEFAULT_SUSTAIN_CC,
            sustain_threshold: DEFAULT_SUSTAIN_THRESHOLD,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetectedChord {
    pub root_pc: u8,
    pub bass_pc: u8,
    pub lowest_midi: u8,
    pub quality: ChordQuality,
    pub inversion: InversionKind,
    pub chord_mask: u16,
    pub matched_tones: u8,
    pub extra_tones: u8,
    pub omitted_tones: u8,
    pub confidence_permille: u16,
    pub is_slash: bool,
}

impl DetectedChord {
    pub fn format_symbol(&self, style: AccidentalStyle) -> Result<String, ChordDetectorError> {
        let root_name = note_name_for_pc(self.root_pc, style)?;
        let mut text = String::with_capacity(16);
        text.push_str(root_name);
        text.push_str(self.quality.symbol());
        if self.is_slash || self.root_pc != self.bass_pc {
            let bass_name = note_name_for_pc(self.bass_pc, style)?;
            text.push('/');
            text.push_str(bass_name);
        }
        Ok(text)
    }

    pub fn format_symbol_into(
        &self,
        style: AccidentalStyle,
        out: &mut [u8],
    ) -> Result<usize, ChordDetectorError> {
        let root_name = note_name_for_pc(self.root_pc, style)?.as_bytes();
        let suffix = self.quality.symbol().as_bytes();
        let need_slash = self.is_slash || self.root_pc != self.bass_pc;
        let bass_name = if need_slash {
            note_name_for_pc(self.bass_pc, style)?.as_bytes()
        } else {
            &[]
        };
        let required =
            root_name.len() + suffix.len() + if need_slash { 1 + bass_name.len() } else { 0 };
        if out.len() < required {
            return Err(ChordDetectorError::BufferTooSmall {
                required,
                actual: out.len(),
            });
        }
        let mut cursor = 0;
        out[cursor..cursor + root_name.len()].copy_from_slice(root_name);
        cursor += root_name.len();
        out[cursor..cursor + suffix.len()].copy_from_slice(suffix);
        cursor += suffix.len();
        if need_slash {
            out[cursor] = b'/';
            cursor += 1;
            out[cursor..cursor + bass_name.len()].copy_from_slice(bass_name);
            cursor += bass_name.len();
        }
        Ok(cursor)
    }

    pub fn format_zh_description(
        &self,
        style: AccidentalStyle,
    ) -> Result<String, ChordDetectorError> {
        let root_name = note_name_for_pc(self.root_pc, style)?;
        let quality_label = self.quality.zh_label();
        let inversion_label = self.inversion.zh_label();
        if self.root_pc != self.bass_pc {
            let bass_name = note_name_for_pc(self.bass_pc, style)?;
            Ok(format!(
                "{root_name} {quality_label}（{inversion_label}，低音 {bass_name}）"
            ))
        } else {
            Ok(format!("{root_name} {quality_label}（{inversion_label}）"))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub bass_pc: u8,
    pub chord_mask: u16,
    pub quality: ChordQuality,
    pub inversion: InversionKind,
}

impl ChordSegment {
    pub fn from_detected(
        start_tick: u64,
        end_tick: u64,
        chord: DetectedChord,
    ) -> Result<Self, ChordDetectorError> {
        if start_tick >= end_tick {
            return Err(ChordDetectorError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
            root_pc: chord.root_pc,
            bass_pc: chord.bass_pc,
            chord_mask: chord.chord_mask,
            quality: chord.quality,
            inversion: chord.inversion,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScoredCandidate {
    chord: DetectedChord,
    score: i32,
}

pub fn note_name_for_pc(
    pitch_class: u8,
    style: AccidentalStyle,
) -> Result<&'static str, ChordDetectorError> {
    if usize::from(pitch_class) >= PITCH_CLASS_COUNT {
        return Err(ChordDetectorError::InvalidPitchClass { pitch_class });
    }
    let idx = usize::from(pitch_class);
    Ok(match style {
        AccidentalStyle::Sharp => SHARP_NAMES[idx],
        AccidentalStyle::Flat => FLAT_NAMES[idx],
    })
}

pub fn standard_ppq() -> u64 {
    STANDARD_PPQ
}

pub fn rotate_mask_down(mask: u16, root_pc: u8) -> Result<u16, ChordDetectorError> {
    if usize::from(root_pc) >= PITCH_CLASS_COUNT {
        return Err(ChordDetectorError::InvalidPitchClass {
            pitch_class: root_pc,
        });
    }
    let trimmed = mask & 0x0FFF;
    let shift = u32::from(root_pc);
    let low = trimmed >> shift;
    let high = (trimmed << (12 - shift)) & 0x0FFF;
    Ok(low | high)
}

pub fn rotate_mask_up(relative_mask: u16, root_pc: u8) -> Result<u16, ChordDetectorError> {
    if usize::from(root_pc) >= PITCH_CLASS_COUNT {
        return Err(ChordDetectorError::InvalidPitchClass {
            pitch_class: root_pc,
        });
    }
    let trimmed = relative_mask & 0x0FFF;
    let shift = u32::from(root_pc);
    let low = (trimmed << shift) & 0x0FFF;
    let high = trimmed >> (12 - shift);
    Ok(low | high)
}

pub fn pitch_classes_to_mask(notes: &[u8]) -> Result<(u16, u8), ChordDetectorError> {
    let mut mask = 0_u16;
    let mut lowest = MAX_MIDI_NOTE;
    let mut has_note = false;
    for &note in notes {
        if note > MAX_MIDI_NOTE {
            return Err(ChordDetectorError::InvalidMidiNote { note });
        }
        has_note = true;
        if note < lowest {
            lowest = note;
        }
        let pc = note % (PITCH_CLASS_COUNT as u8);
        mask |= 1_u16 << pc;
    }
    if !has_note {
        return Ok((0, 0));
    }
    Ok((mask, lowest))
}

pub fn classify_inversion(
    root_pc: u8,
    bass_pc: u8,
    quality: ChordQuality,
) -> Result<InversionKind, ChordDetectorError> {
    if usize::from(root_pc) >= PITCH_CLASS_COUNT {
        return Err(ChordDetectorError::InvalidPitchClass {
            pitch_class: root_pc,
        });
    }
    if usize::from(bass_pc) >= PITCH_CLASS_COUNT {
        return Err(ChordDetectorError::InvalidPitchClass {
            pitch_class: bass_pc,
        });
    }
    if root_pc == bass_pc {
        return Ok(InversionKind::RootPosition);
    }
    let rel_bass = (bass_pc + (PITCH_CLASS_COUNT as u8) - root_pc) % (PITCH_CLASS_COUNT as u8);
    let tones = quality.inversion_tones();
    for (idx, &interval) in tones.iter().enumerate() {
        if interval == rel_bass {
            return Ok(match idx {
                0 => InversionKind::RootPosition,
                1 => InversionKind::FirstInversion,
                2 => InversionKind::SecondInversion,
                3 => InversionKind::ThirdInversion,
                _ => InversionKind::SlashBass,
            });
        }
    }
    Ok(InversionKind::SlashBass)
}

pub fn detect_chord(
    notes: &[u8],
    config: ChordDetectorConfig,
) -> Result<Option<DetectedChord>, ChordDetectorError> {
    if notes.is_empty() {
        return Ok(None);
    }
    let (mask, lowest_midi) = pitch_classes_to_mask(notes)?;
    Ok(detect_from_mask_and_bass(mask, lowest_midi, config))
}

pub fn detect_chord_candidates(
    notes: &[u8],
    config: ChordDetectorConfig,
    out: &mut [DetectedChord],
) -> Result<usize, ChordDetectorError> {
    if notes.is_empty() || out.is_empty() {
        return Ok(0);
    }
    let (mask, lowest_midi) = pitch_classes_to_mask(notes)?;
    Ok(collect_candidates(mask, lowest_midi, config, out))
}

pub fn validate_segments(segments: &[ChordSegment]) -> Result<(), ChordDetectorError> {
    let mut prev: Option<&ChordSegment> = None;
    for seg in segments {
        if seg.start_tick >= seg.end_tick {
            return Err(ChordDetectorError::InvalidTickRange {
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        if usize::from(seg.root_pc) >= PITCH_CLASS_COUNT {
            return Err(ChordDetectorError::InvalidPitchClass {
                pitch_class: seg.root_pc,
            });
        }
        if usize::from(seg.bass_pc) >= PITCH_CLASS_COUNT {
            return Err(ChordDetectorError::InvalidPitchClass {
                pitch_class: seg.bass_pc,
            });
        }
        if let Some(p) = prev {
            if seg.start_tick < p.start_tick {
                return Err(ChordDetectorError::SnapshotUnsorted {
                    prev_tick: p.start_tick,
                    next_tick: seg.start_tick,
                });
            }
            if seg.start_tick < p.end_tick {
                return Err(ChordDetectorError::SnapshotOverlap {
                    prev_end: p.end_tick,
                    next_start: seg.start_tick,
                });
            }
        }
        prev = Some(seg);
    }
    Ok(())
}

pub fn lookup_segment(segments: &[ChordSegment], tick: u64) -> Option<&ChordSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn normalize_tick_to_960(raw_tick: i64, source_ppq: u32) -> Result<i64, ChordDetectorError> {
    if source_ppq == 0 || source_ppq > MAX_SOURCE_PPQ {
        return Err(ChordDetectorError::InvalidPpq { ppq: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(STANDARD_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| ChordDetectorError::TickOverflow { raw_tick })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealtimeChordDetector {
    held_counts: [u8; MIDI_NOTE_SLOTS],
    sustained_counts: [u8; MIDI_NOTE_SLOTS],
    sustain_down: bool,
    config: ChordDetectorConfig,
}

impl Default for RealtimeChordDetector {
    fn default() -> Self {
        Self::new(ChordDetectorConfig::default())
    }
}

impl RealtimeChordDetector {
    pub fn new(config: ChordDetectorConfig) -> Self {
        Self {
            held_counts: [0; MIDI_NOTE_SLOTS],
            sustained_counts: [0; MIDI_NOTE_SLOTS],
            sustain_down: false,
            config,
        }
    }

    pub fn reset(&mut self) {
        self.held_counts = [0; MIDI_NOTE_SLOTS];
        self.sustained_counts = [0; MIDI_NOTE_SLOTS];
        self.sustain_down = false;
    }

    pub fn config(&self) -> ChordDetectorConfig {
        self.config
    }

    pub fn set_config(&mut self, config: ChordDetectorConfig) {
        self.config = config;
    }

    pub fn is_sustain_down(&self) -> bool {
        self.sustain_down
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) -> Result<(), ChordDetectorError> {
        if note > MAX_MIDI_NOTE {
            return Err(ChordDetectorError::InvalidMidiNote { note });
        }
        if velocity > MAX_MIDI_VELOCITY {
            return Err(ChordDetectorError::InvalidVelocity { velocity });
        }
        if velocity == 0 {
            return self.note_off(note);
        }
        let idx = usize::from(note);
        self.held_counts[idx] = self.held_counts[idx].saturating_add(1);
        Ok(())
    }

    pub fn note_off(&mut self, note: u8) -> Result<(), ChordDetectorError> {
        if note > MAX_MIDI_NOTE {
            return Err(ChordDetectorError::InvalidMidiNote { note });
        }
        let idx = usize::from(note);
        if self.held_counts[idx] > 0 {
            self.held_counts[idx] -= 1;
            if self.sustain_down {
                self.sustained_counts[idx] = self.sustained_counts[idx].saturating_add(1);
            }
        }
        Ok(())
    }

    pub fn control_change(&mut self, controller: u8, value: u8) -> Result<(), ChordDetectorError> {
        if controller > MAX_MIDI_CC {
            return Err(ChordDetectorError::InvalidController { controller });
        }
        if value > MAX_MIDI_CC {
            return Err(ChordDetectorError::InvalidVelocity { velocity: value });
        }
        if controller == self.config.sustain_cc {
            let pressed = value >= self.config.sustain_threshold;
            if self.sustain_down && !pressed {
                self.sustained_counts = [0; MIDI_NOTE_SLOTS];
            }
            self.sustain_down = pressed;
        }
        Ok(())
    }

    pub fn all_notes_off(&mut self) {
        self.held_counts = [0; MIDI_NOTE_SLOTS];
        if !self.sustain_down {
            self.sustained_counts = [0; MIDI_NOTE_SLOTS];
        }
    }

    pub fn all_sound_off(&mut self) {
        self.reset();
    }

    pub fn active_note_count(&self) -> usize {
        let mut count = 0_usize;
        for idx in 0..MIDI_NOTE_SLOTS {
            if self.held_counts[idx] > 0 || self.sustained_counts[idx] > 0 {
                count += 1;
            }
        }
        count
    }

    pub fn active_pitch_class_mask(&self) -> u16 {
        let mut mask = 0_u16;
        for idx in 0..MIDI_NOTE_SLOTS {
            if self.held_counts[idx] > 0 || self.sustained_counts[idx] > 0 {
                mask |= 1_u16 << (idx % PITCH_CLASS_COUNT);
            }
        }
        mask
    }

    pub fn lowest_active_note(&self) -> Option<u8> {
        for idx in 0..MIDI_NOTE_SLOTS {
            if self.held_counts[idx] > 0 || self.sustained_counts[idx] > 0 {
                return Some(idx as u8);
            }
        }
        None
    }

    pub fn detect_current(&self) -> Option<DetectedChord> {
        let lowest_midi = self.lowest_active_note()?;
        let mask = self.active_pitch_class_mask();
        detect_from_mask_and_bass(mask, lowest_midi, self.config)
    }
}

const fn mask_of(intervals: &[u8]) -> u16 {
    let mut mask = 0_u16;
    let mut idx = 0;
    while idx < intervals.len() {
        mask |= 1_u16 << (intervals[idx] % 12);
        idx += 1;
    }
    mask
}

fn rotate_down_unchecked(mask: u16, root_pc: u8) -> u16 {
    let trimmed = mask & 0x0FFF;
    let shift = u32::from(root_pc);
    let low = trimmed >> shift;
    let high = (trimmed << (12 - shift)) & 0x0FFF;
    low | high
}

fn classify_inversion_unchecked(root_pc: u8, bass_pc: u8, quality: ChordQuality) -> InversionKind {
    if root_pc == bass_pc {
        return InversionKind::RootPosition;
    }
    let rel_bass = (bass_pc + 12 - root_pc) % 12;
    let tones = quality.inversion_tones();
    for (idx, &interval) in tones.iter().enumerate() {
        if interval == rel_bass {
            return match idx {
                0 => InversionKind::RootPosition,
                1 => InversionKind::FirstInversion,
                2 => InversionKind::SecondInversion,
                3 => InversionKind::ThirdInversion,
                _ => InversionKind::SlashBass,
            };
        }
    }
    InversionKind::SlashBass
}

fn detect_from_mask_and_bass(
    mask: u16,
    lowest_midi: u8,
    config: ChordDetectorConfig,
) -> Option<DetectedChord> {
    let mut single = [DetectedChord {
        root_pc: 0,
        bass_pc: 0,
        lowest_midi: 0,
        quality: ChordQuality::Major,
        inversion: InversionKind::RootPosition,
        chord_mask: 0,
        matched_tones: 0,
        extra_tones: 0,
        omitted_tones: 0,
        confidence_permille: 0,
        is_slash: false,
    }; 1];
    let count = collect_candidates(mask, lowest_midi, config, &mut single);
    if count == 0 { None } else { Some(single[0]) }
}

fn collect_candidates(
    mask: u16,
    lowest_midi: u8,
    config: ChordDetectorConfig,
    out: &mut [DetectedChord],
) -> usize {
    let trimmed = mask & 0x0FFF;
    let active_pc_count = trimmed.count_ones() as u8;
    if active_pc_count < 2 || out.is_empty() {
        return 0;
    }
    let bass_pc = lowest_midi % (PITCH_CLASS_COUNT as u8);
    let mut buffer = [ScoredCandidate {
        chord: DetectedChord {
            root_pc: 0,
            bass_pc,
            lowest_midi,
            quality: ChordQuality::Major,
            inversion: InversionKind::RootPosition,
            chord_mask: trimmed,
            matched_tones: 0,
            extra_tones: 0,
            omitted_tones: 0,
            confidence_permille: 0,
            is_slash: false,
        },
        score: i32::MIN,
    }; MAX_CANDIDATE_MATCHES];
    let mut used = 0_usize;

    for root_pc in 0..(PITCH_CLASS_COUNT as u8) {
        if (trimmed & (1_u16 << root_pc)) == 0 {
            continue;
        }
        let rel_mask = rotate_down_unchecked(trimmed, root_pc);
        for &quality in &ALL_QUALITIES {
            if quality == ChordQuality::Power5 && !config.allow_power_chords {
                continue;
            }
            if quality == ChordQuality::Power5 && active_pc_count != 2 {
                continue;
            }
            let template = quality.interval_mask();
            let matched = (rel_mask & template).count_ones() as u8;
            let extra = (rel_mask & !template).count_ones() as u8;
            let missing_mask = template & !rel_mask;
            let omitted = missing_mask.count_ones() as u8;

            if extra > 0 {
                continue;
            }
            if omitted > 0 {
                let only_fifth_missing = missing_mask == (1_u16 << 7);
                if !(config.allow_omitted_fifth
                    && quality.allows_omitted_fifth()
                    && only_fifth_missing
                    && matched >= 3)
                {
                    continue;
                }
            }

            let inversion = classify_inversion_unchecked(root_pc, bass_pc, quality);
            let is_slash = inversion == InversionKind::SlashBass;
            if is_slash && !config.allow_slash_chords {
                continue;
            }

            let mut score = quality.base_priority();
            score += i32::from(matched) * 20;
            if omitted == 0 {
                score += 45;
            } else {
                score -= 28;
            }
            if root_pc == bass_pc {
                score += 36;
                if config.prefer_bass_as_root_on_tie && quality.is_symmetric() {
                    score += 8;
                }
            } else if is_slash {
                score -= 24;
            } else {
                score -= match inversion {
                    InversionKind::FirstInversion => 6,
                    InversionKind::SecondInversion => 10,
                    InversionKind::ThirdInversion => 12,
                    InversionKind::RootPosition => 0,
                    InversionKind::SlashBass => 24,
                };
            }

            let expected = quality.expected_tones();
            let confidence = if omitted == 0 {
                if root_pc == bass_pc { 1000 } else { 940 }
            } else {
                let ratio = (u32::from(matched) * 860) / u32::from(expected.max(1));
                ratio.min(900) as u16
            };

            let candidate = ScoredCandidate {
                chord: DetectedChord {
                    root_pc,
                    bass_pc,
                    lowest_midi,
                    quality,
                    inversion,
                    chord_mask: trimmed,
                    matched_tones: matched,
                    extra_tones: extra,
                    omitted_tones: omitted,
                    confidence_permille: confidence,
                    is_slash,
                },
                score,
            };
            insert_sorted(&mut buffer, &mut used, candidate);
        }
    }

    let copy_len = used.min(out.len());
    for idx in 0..copy_len {
        out[idx] = buffer[idx].chord;
    }
    copy_len
}

fn insert_sorted(
    buffer: &mut [ScoredCandidate; MAX_CANDIDATE_MATCHES],
    used: &mut usize,
    candidate: ScoredCandidate,
) {
    let mut pos = *used;
    for (idx, existing) in buffer.iter().take(*used).enumerate() {
        let better = candidate.score > existing.score
            || (candidate.score == existing.score
                && candidate.chord.root_pc < existing.chord.root_pc);
        if better {
            pos = idx;
            break;
        }
    }
    if pos >= MAX_CANDIDATE_MATCHES {
        return;
    }
    let limit = if *used < MAX_CANDIDATE_MATCHES {
        *used + 1
    } else {
        MAX_CANDIDATE_MATCHES
    };
    let mut idx = limit - 1;
    while idx > pos {
        buffer[idx] = buffer[idx - 1];
        idx -= 1;
    }
    buffer[pos] = candidate;
    *used = limit;
}
