use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const MUSICXML_VERSION: &str = "4.0";
pub const MUSICXML_DOCTYPE_PUBLIC: &str = "-//Recordare//DTD MusicXML 4.0 Partwise//EN";
pub const MUSICXML_DOCTYPE_SYSTEM: &str = "http://www.musicxml.org/dtds/partwise.dtd";
pub const MAX_MUSICXML_EXPORT_BYTES: usize = 32 * 1024 * 1024;
pub const MIN_TEMPO_BPM: u16 = 20;
pub const MAX_TEMPO_BPM: u16 = 320;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlError {
    EmptyTitle,
    InvalidDivisions(u32),
    InvalidTempo(u16),
    EmptyParts,
    InvalidPartId(String),
    DuplicatePartId(String),
    PartNotFound(String),
    EmptyMeasures(String),
    InvalidMeasureNumber { part_id: String, measure: u32 },
    DuplicateMeasureNumber { part_id: String, measure: u32 },
    InvalidTimeSignature { beats: u16, beat_type: u16 },
    InvalidKeyFifths(i8),
    InvalidClefLine { sign: String, line: u8 },
    InvalidMidiChannel { part_id: String, channel: u8 },
    InvalidMidiProgram { part_id: String, program: u8 },
    InvalidPitchAlter(i8),
    InvalidPitchOctave(i8),
    InvalidNoteDuration { part_id: String, measure: u32 },
    InvalidNoteDots(u8),
    InvalidVoice(u8),
    InvalidStaff(u8),
    InvalidSlurNumber(u8),
    UnclosedTie { part_id: String, voice: u8 },
    UnexpectedTieStop { part_id: String, voice: u8 },
    UnclosedSlur { part_id: String, number: u8 },
    UnexpectedSlurStop { part_id: String, number: u8 },
    ForbiddenControlChar(u32),
    OutputTooLarge(usize),
    MalformedXml(String),
    DigestMismatch { expected: String, actual: String },
}

impl fmt::Display for MusicXmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => write!(f, "乐谱标题不能为空"),
            Self::InvalidDivisions(v) => write!(f, "无效的四分音符细分值：{v}，必须大于零"),
            Self::InvalidTempo(bpm) => write!(
                f,
                "无效的速度值：{bpm}，允许范围为 {MIN_TEMPO_BPM} 至 {MAX_TEMPO_BPM}"
            ),
            Self::EmptyParts => write!(f, "声部列表为空，无法导出 MusicXML"),
            Self::InvalidPartId(id) => write!(f, "无效的声部编号：{id}"),
            Self::DuplicatePartId(id) => write!(f, "存在重复的声部编号：{id}"),
            Self::PartNotFound(id) => write!(f, "未找到指定的分谱声部：{id}"),
            Self::EmptyMeasures(id) => write!(f, "声部 {id} 不包含任何小节"),
            Self::InvalidMeasureNumber { part_id, measure } => {
                write!(f, "声部 {part_id} 存在无效小节号：{measure}")
            }
            Self::DuplicateMeasureNumber { part_id, measure } => {
                write!(f, "声部 {part_id} 存在重复小节号：{measure}")
            }
            Self::InvalidTimeSignature { beats, beat_type } => {
                write!(f, "无效拍号：{beats}/{beat_type}")
            }
            Self::InvalidKeyFifths(fifths) => {
                write!(f, "无效调号五度圈值：{fifths}，允许范围为 -7 至 7")
            }
            Self::InvalidClefLine { sign, line } => {
                write!(f, "谱号 {sign} 的谱线位置无效：{line}")
            }
            Self::InvalidMidiChannel { part_id, channel } => {
                write!(
                    f,
                    "声部 {part_id} 的 MIDI 通道无效：{channel}，允许范围为 1 至 16"
                )
            }
            Self::InvalidMidiProgram { part_id, program } => {
                write!(
                    f,
                    "声部 {part_id} 的 MIDI 音色号无效：{program}，允许范围为 1 至 128"
                )
            }
            Self::InvalidPitchAlter(alter) => {
                write!(f, "无效的音高升降半音值：{alter}，允许范围为 -2 至 2")
            }
            Self::InvalidPitchOctave(octave) => {
                write!(f, "无效的音高八度值：{octave}，允许范围为 0 至 9")
            }
            Self::InvalidNoteDuration { part_id, measure } => {
                write!(f, "声部 {part_id} 第 {measure} 小节存在零时值音符或休止符")
            }
            Self::InvalidNoteDots(dots) => write!(f, "无效的附点数量：{dots}，最大支持 3"),
            Self::InvalidVoice(voice) => write!(f, "无效的声部线条号：{voice}，必须大于零"),
            Self::InvalidStaff(staff) => write!(f, "无效的谱表编号：{staff}，必须大于零"),
            Self::InvalidSlurNumber(num) => {
                write!(f, "无效的圆滑线编号：{num}，允许范围为 1 至 16")
            }
            Self::UnclosedTie { part_id, voice } => {
                write!(f, "声部 {part_id} 线条 {voice} 存在未闭合的延音线")
            }
            Self::UnexpectedTieStop { part_id, voice } => {
                write!(f, "声部 {part_id} 线条 {voice} 存在悬空的延音线结束标记")
            }
            Self::UnclosedSlur { part_id, number } => {
                write!(f, "声部 {part_id} 存在未闭合的圆滑线编号：{number}")
            }
            Self::UnexpectedSlurStop { part_id, number } => {
                write!(f, "声部 {part_id} 存在悬空的圆滑线结束标记编号：{number}")
            }
            Self::ForbiddenControlChar(code) => {
                write!(f, "文本包含非法的 XML 1.0 控制字符码点：0x{code:X}")
            }
            Self::OutputTooLarge(len) => {
                write!(f, "导出的 MusicXML 字节数超出上限：{len}")
            }
            Self::MalformedXml(detail) => write!(f, "MusicXML 结构校验失败：{detail}"),
            Self::DigestMismatch { expected, actual } => {
                write!(f, "MusicXML 摘要校验不一致，期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for MusicXmlError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlExportMode {
    FullScore,
    SinglePart(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlClefSign {
    G,
    F,
    C,
    Percussion,
}

impl MusicXmlClefSign {
    fn as_xml(self) -> &'static str {
        match self {
            Self::G => "G",
            Self::F => "F",
            Self::C => "C",
            Self::Percussion => "percussion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlClef {
    pub sign: MusicXmlClefSign,
    pub line: u8,
    pub octave_change: i8,
}

impl MusicXmlClef {
    pub fn treble() -> Self {
        Self {
            sign: MusicXmlClefSign::G,
            line: 2,
            octave_change: 0,
        }
    }

    pub fn bass() -> Self {
        Self {
            sign: MusicXmlClefSign::F,
            line: 4,
            octave_change: 0,
        }
    }

    pub fn alto() -> Self {
        Self {
            sign: MusicXmlClefSign::C,
            line: 3,
            octave_change: 0,
        }
    }

    pub fn tenor() -> Self {
        Self {
            sign: MusicXmlClefSign::C,
            line: 4,
            octave_change: 0,
        }
    }

    pub fn percussion() -> Self {
        Self {
            sign: MusicXmlClefSign::Percussion,
            line: 2,
            octave_change: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlTimeSignature {
    pub beats: u16,
    pub beat_type: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlKeyMode {
    Major,
    Minor,
}

impl MusicXmlKeyMode {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlKeySignature {
    pub fifths: i8,
    pub mode: MusicXmlKeyMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl MusicXmlStep {
    fn as_xml(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlPitch {
    pub step: MusicXmlStep,
    pub alter: i8,
    pub octave: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlNoteType {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl MusicXmlNoteType {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Half => "half",
            Self::Quarter => "quarter",
            Self::Eighth => "eighth",
            Self::Sixteenth => "16th",
            Self::ThirtySecond => "32nd",
            Self::SixtyFourth => "64th",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlAccidental {
    Sharp,
    Flat,
    Natural,
    DoubleSharp,
    FlatFlat,
}

impl MusicXmlAccidental {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Flat => "flat",
            Self::Natural => "natural",
            Self::DoubleSharp => "double-sharp",
            Self::FlatFlat => "flat-flat",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlTieMark {
    Start,
    Stop,
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlSlurKind {
    Start,
    Stop,
    Continue,
}

impl MusicXmlSlurKind {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Continue => "continue",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlSlurMark {
    pub kind: MusicXmlSlurKind,
    pub number: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlDynamic {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Sfz,
    Fp,
}

impl MusicXmlDynamic {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Sfz => "sfz",
            Self::Fp => "fp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicXmlStem {
    Up,
    Down,
    None,
}

impl MusicXmlStem {
    fn as_xml(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlTranspose {
    pub diatonic: i8,
    pub chromatic: i8,
    pub octave_change: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlNote {
    pub pitch: Option<MusicXmlPitch>,
    pub duration: u32,
    pub voice: u8,
    pub staff: u8,
    pub note_type: MusicXmlNoteType,
    pub dots: u8,
    pub is_chord: bool,
    pub accidental: Option<MusicXmlAccidental>,
    pub stem: Option<MusicXmlStem>,
    pub tie: Option<MusicXmlTieMark>,
    pub slurs: Vec<MusicXmlSlurMark>,
    pub lyric_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlMeasure {
    pub number: u32,
    pub implicit: bool,
    pub divisions: Option<u32>,
    pub key_signature: Option<MusicXmlKeySignature>,
    pub time_signature: Option<MusicXmlTimeSignature>,
    pub clef: Option<MusicXmlClef>,
    pub transpose: Option<MusicXmlTranspose>,
    pub dynamics: BTreeMap<u32, MusicXmlDynamic>,
    pub notes: Vec<MusicXmlNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlPart {
    pub part_id: String,
    pub part_name: String,
    pub part_abbreviation: String,
    pub instrument_name: String,
    pub midi_channel: u8,
    pub midi_program: u8,
    pub transpose: Option<MusicXmlTranspose>,
    pub measures: Vec<MusicXmlMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlScoreMetadata {
    pub work_title: String,
    pub movement_title: String,
    pub composer: String,
    pub arranger: String,
    pub copyright: String,
    pub encoding_software: String,
    pub encoding_date: String,
    pub divisions_per_quarter: u32,
    pub tempo_bpm: Option<u16>,
    pub extra_credits: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlScore {
    pub metadata: MusicXmlScoreMetadata,
    pub parts: Vec<MusicXmlPart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlExportDigest {
    pub algorithm: &'static str,
    pub sha256_hex: String,
    pub fnv1a64_hex: String,
    pub byte_len: usize,
    pub part_count: usize,
    pub measure_count: usize,
    pub note_count: usize,
    pub rest_count: usize,
    pub tie_pair_count: usize,
    pub slur_pair_count: usize,
    pub dynamic_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlExportBundle {
    pub xml: String,
    pub suggested_filename: String,
    pub mode: MusicXmlExportMode,
    pub digest: MusicXmlExportDigest,
}

pub fn escape_xml_text(input: &str) -> Result<String, MusicXmlError> {
    escape_xml_inner(input, false)
}

pub fn escape_xml_attr(input: &str) -> Result<String, MusicXmlError> {
    escape_xml_inner(input, true)
}

fn escape_xml_inner(input: &str, escape_quotes: bool) -> Result<String, MusicXmlError> {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let code = ch as u32;
        if is_forbidden_xml_10_char(code) {
            return Err(MusicXmlError::ForbiddenControlChar(code));
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if escape_quotes => out.push_str("&quot;"),
            '\'' if escape_quotes => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    Ok(out)
}

fn is_forbidden_xml_10_char(code: u32) -> bool {
    !(code == 0x09
        || code == 0x0A
        || code == 0x0D
        || (0x20..=0xD7FF).contains(&code)
        || (0xE000..=0xFFFD).contains(&code)
        || (0x10000..=0x10FFFF).contains(&code))
}

fn is_valid_part_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

pub fn sanitize_export_filename(title: &str, suffix: &str) -> String {
    let mut stem = String::new();
    for ch in title.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            stem.push(ch);
        } else if ch.is_whitespace() && !stem.ends_with('_') && !stem.is_empty() {
            stem.push('_');
        }
    }
    let trimmed = stem.trim_matches(|c| c == '_' || c == '-' || c == '.');
    let base = if trimmed.is_empty() { "score" } else { trimmed };
    let safe_suffix: String = suffix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if safe_suffix.is_empty() {
        format!("{base}.musicxml")
    } else {
        format!("{base}_{safe_suffix}.musicxml")
    }
}

pub fn validate_score(score: &MusicXmlScore) -> Result<(), MusicXmlError> {
    if score.metadata.work_title.trim().is_empty() {
        return Err(MusicXmlError::EmptyTitle);
    }
    if score.metadata.divisions_per_quarter == 0 {
        return Err(MusicXmlError::InvalidDivisions(
            score.metadata.divisions_per_quarter,
        ));
    }
    if let Some(bpm) = score.metadata.tempo_bpm
        && !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm)
    {
        return Err(MusicXmlError::InvalidTempo(bpm));
    }
    escape_xml_text(&score.metadata.work_title)?;
    escape_xml_text(&score.metadata.movement_title)?;
    escape_xml_text(&score.metadata.composer)?;
    escape_xml_text(&score.metadata.arranger)?;
    escape_xml_text(&score.metadata.copyright)?;
    escape_xml_text(&score.metadata.encoding_software)?;
    escape_xml_text(&score.metadata.encoding_date)?;
    for (k, v) in &score.metadata.extra_credits {
        escape_xml_attr(k)?;
        escape_xml_text(v)?;
    }
    if score.parts.is_empty() {
        return Err(MusicXmlError::EmptyParts);
    }

    let mut seen_parts = BTreeSet::new();
    for part in &score.parts {
        validate_part(part, &mut seen_parts)?;
    }
    Ok(())
}

fn validate_part(
    part: &MusicXmlPart,
    seen_parts: &mut BTreeSet<String>,
) -> Result<(), MusicXmlError> {
    if !is_valid_part_id(&part.part_id) {
        return Err(MusicXmlError::InvalidPartId(part.part_id.clone()));
    }
    if !seen_parts.insert(part.part_id.clone()) {
        return Err(MusicXmlError::DuplicatePartId(part.part_id.clone()));
    }
    if !(1..=16).contains(&part.midi_channel) {
        return Err(MusicXmlError::InvalidMidiChannel {
            part_id: part.part_id.clone(),
            channel: part.midi_channel,
        });
    }
    if !(1..=128).contains(&part.midi_program) {
        return Err(MusicXmlError::InvalidMidiProgram {
            part_id: part.part_id.clone(),
            program: part.midi_program,
        });
    }
    escape_xml_text(&part.part_name)?;
    escape_xml_text(&part.part_abbreviation)?;
    escape_xml_text(&part.instrument_name)?;
    if part.measures.is_empty() {
        return Err(MusicXmlError::EmptyMeasures(part.part_id.clone()));
    }

    let mut seen_measures = BTreeSet::new();
    let mut open_ties: BTreeSet<u8> = BTreeSet::new();
    let mut open_slurs: BTreeSet<u8> = BTreeSet::new();

    for measure in &part.measures {
        if measure.number == 0 {
            return Err(MusicXmlError::InvalidMeasureNumber {
                part_id: part.part_id.clone(),
                measure: measure.number,
            });
        }
        if !seen_measures.insert(measure.number) {
            return Err(MusicXmlError::DuplicateMeasureNumber {
                part_id: part.part_id.clone(),
                measure: measure.number,
            });
        }
        if let Some(div) = measure.divisions
            && div == 0
        {
            return Err(MusicXmlError::InvalidDivisions(div));
        }
        if let Some(ts) = measure.time_signature
            && (ts.beats == 0 || ts.beat_type == 0 || !ts.beat_type.is_power_of_two())
        {
            return Err(MusicXmlError::InvalidTimeSignature {
                beats: ts.beats,
                beat_type: ts.beat_type,
            });
        }
        if let Some(ks) = measure.key_signature
            && !(-7..=7).contains(&ks.fifths)
        {
            return Err(MusicXmlError::InvalidKeyFifths(ks.fifths));
        }
        if let Some(clef) = measure.clef
            && (clef.line == 0 || clef.line > 5)
        {
            return Err(MusicXmlError::InvalidClefLine {
                sign: clef.sign.as_xml().to_string(),
                line: clef.line,
            });
        }
        for note in &measure.notes {
            if note.duration == 0 {
                return Err(MusicXmlError::InvalidNoteDuration {
                    part_id: part.part_id.clone(),
                    measure: measure.number,
                });
            }
            if note.dots > 3 {
                return Err(MusicXmlError::InvalidNoteDots(note.dots));
            }
            if note.voice == 0 {
                return Err(MusicXmlError::InvalidVoice(note.voice));
            }
            if note.staff == 0 {
                return Err(MusicXmlError::InvalidStaff(note.staff));
            }
            if let Some(pitch) = note.pitch {
                if !(-2..=2).contains(&pitch.alter) {
                    return Err(MusicXmlError::InvalidPitchAlter(pitch.alter));
                }
                if !(0..=9).contains(&pitch.octave) {
                    return Err(MusicXmlError::InvalidPitchOctave(pitch.octave));
                }
            }
            if let Some(lyric) = &note.lyric_text {
                escape_xml_text(lyric)?;
            }
            if let Some(tie) = note.tie {
                match tie {
                    MusicXmlTieMark::Start => {
                        open_ties.insert(note.voice);
                    }
                    MusicXmlTieMark::Stop => {
                        if !open_ties.remove(&note.voice) {
                            return Err(MusicXmlError::UnexpectedTieStop {
                                part_id: part.part_id.clone(),
                                voice: note.voice,
                            });
                        }
                    }
                    MusicXmlTieMark::Continue => {
                        if !open_ties.contains(&note.voice) {
                            return Err(MusicXmlError::UnexpectedTieStop {
                                part_id: part.part_id.clone(),
                                voice: note.voice,
                            });
                        }
                    }
                }
            }
            for slur in &note.slurs {
                if !(1..=16).contains(&slur.number) {
                    return Err(MusicXmlError::InvalidSlurNumber(slur.number));
                }
                match slur.kind {
                    MusicXmlSlurKind::Start => {
                        open_slurs.insert(slur.number);
                    }
                    MusicXmlSlurKind::Stop => {
                        if !open_slurs.remove(&slur.number) {
                            return Err(MusicXmlError::UnexpectedSlurStop {
                                part_id: part.part_id.clone(),
                                number: slur.number,
                            });
                        }
                    }
                    MusicXmlSlurKind::Continue => {
                        if !open_slurs.contains(&slur.number) {
                            return Err(MusicXmlError::UnexpectedSlurStop {
                                part_id: part.part_id.clone(),
                                number: slur.number,
                            });
                        }
                    }
                }
            }
        }
    }

    if let Some(&voice) = open_ties.iter().next() {
        return Err(MusicXmlError::UnclosedTie {
            part_id: part.part_id.clone(),
            voice,
        });
    }
    if let Some(&number) = open_slurs.iter().next() {
        return Err(MusicXmlError::UnclosedSlur {
            part_id: part.part_id.clone(),
            number,
        });
    }
    Ok(())
}

pub fn export_full_score(score: &MusicXmlScore) -> Result<MusicXmlExportBundle, MusicXmlError> {
    export_musicxml_40(score, MusicXmlExportMode::FullScore)
}

pub fn export_single_part(
    score: &MusicXmlScore,
    part_id: &str,
) -> Result<MusicXmlExportBundle, MusicXmlError> {
    export_musicxml_40(score, MusicXmlExportMode::SinglePart(part_id.to_string()))
}

pub fn export_musicxml_40(
    score: &MusicXmlScore,
    mode: MusicXmlExportMode,
) -> Result<MusicXmlExportBundle, MusicXmlError> {
    validate_score(score)?;

    let selected_parts: Vec<&MusicXmlPart> = match &mode {
        MusicXmlExportMode::FullScore => score.parts.iter().collect(),
        MusicXmlExportMode::SinglePart(target_id) => {
            let found = score
                .parts
                .iter()
                .find(|part| part.part_id == *target_id)
                .ok_or_else(|| MusicXmlError::PartNotFound(target_id.clone()))?;
            vec![found]
        }
    };

    let mut xml = String::with_capacity(4096);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<!DOCTYPE score-partwise PUBLIC \"{MUSICXML_DOCTYPE_PUBLIC}\" \"{MUSICXML_DOCTYPE_SYSTEM}\">\n"
    ));
    xml.push_str(&format!(
        "<score-partwise version=\"{MUSICXML_VERSION}\">\n"
    ));

    xml.push_str("  <work>\n");
    xml.push_str(&format!(
        "    <work-title>{}</work-title>\n",
        escape_xml_text(&score.metadata.work_title)?
    ));
    xml.push_str("  </work>\n");

    if !score.metadata.movement_title.trim().is_empty() {
        xml.push_str(&format!(
            "  <movement-title>{}</movement-title>\n",
            escape_xml_text(&score.metadata.movement_title)?
        ));
    }

    xml.push_str("  <identification>\n");
    if !score.metadata.composer.trim().is_empty() {
        xml.push_str(&format!(
            "    <creator type=\"composer\">{}</creator>\n",
            escape_xml_text(&score.metadata.composer)?
        ));
    }
    if !score.metadata.arranger.trim().is_empty() {
        xml.push_str(&format!(
            "    <creator type=\"arranger\">{}</creator>\n",
            escape_xml_text(&score.metadata.arranger)?
        ));
    }
    if !score.metadata.copyright.trim().is_empty() {
        xml.push_str(&format!(
            "    <rights>{}</rights>\n",
            escape_xml_text(&score.metadata.copyright)?
        ));
    }
    xml.push_str("    <encoding>\n");
    let software = if score.metadata.encoding_software.trim().is_empty() {
        "Unbound-DAW"
    } else {
        &score.metadata.encoding_software
    };
    xml.push_str(&format!(
        "      <software>{}</software>\n",
        escape_xml_text(software)?
    ));
    if !score.metadata.encoding_date.trim().is_empty() {
        xml.push_str(&format!(
            "      <encoding-date>{}</encoding-date>\n",
            escape_xml_text(&score.metadata.encoding_date)?
        ));
    }
    xml.push_str("    </encoding>\n");
    if !score.metadata.extra_credits.is_empty() {
        xml.push_str("    <miscellaneous>\n");
        for (name, value) in &score.metadata.extra_credits {
            xml.push_str(&format!(
                "      <miscellaneous-field name=\"{}\">{}</miscellaneous-field>\n",
                escape_xml_attr(name)?,
                escape_xml_text(value)?
            ));
        }
        xml.push_str("    </miscellaneous>\n");
    }
    xml.push_str("  </identification>\n");

    xml.push_str("  <part-list>\n");
    for part in &selected_parts {
        let escaped_id = escape_xml_attr(&part.part_id)?;
        let inst_id = format!("{escaped_id}-I1");
        xml.push_str(&format!("    <score-part id=\"{escaped_id}\">\n"));
        xml.push_str(&format!(
            "      <part-name>{}</part-name>\n",
            escape_xml_text(&part.part_name)?
        ));
        if !part.part_abbreviation.trim().is_empty() {
            xml.push_str(&format!(
                "      <part-abbreviation>{}</part-abbreviation>\n",
                escape_xml_text(&part.part_abbreviation)?
            ));
        }
        let inst_name = if part.instrument_name.trim().is_empty() {
            &part.part_name
        } else {
            &part.instrument_name
        };
        xml.push_str(&format!("      <score-instrument id=\"{inst_id}\">\n"));
        xml.push_str(&format!(
            "        <instrument-name>{}</instrument-name>\n",
            escape_xml_text(inst_name)?
        ));
        xml.push_str("      </score-instrument>\n");
        xml.push_str(&format!("      <midi-instrument id=\"{inst_id}\">\n"));
        xml.push_str(&format!(
            "        <midi-channel>{}</midi-channel>\n",
            part.midi_channel
        ));
        xml.push_str(&format!(
            "        <midi-program>{}</midi-program>\n",
            part.midi_program
        ));
        xml.push_str("      </midi-instrument>\n");
        xml.push_str("    </score-part>\n");
    }
    xml.push_str("  </part-list>\n");

    let mut measure_count = 0usize;
    let mut note_count = 0usize;
    let mut rest_count = 0usize;
    let mut tie_pair_count = 0usize;
    let mut slur_pair_count = 0usize;
    let mut dynamic_count = 0usize;

    for (part_index, part) in selected_parts.iter().enumerate() {
        let escaped_id = escape_xml_attr(&part.part_id)?;
        xml.push_str(&format!("  <part id=\"{escaped_id}\">\n"));

        for (measure_index, measure) in part.measures.iter().enumerate() {
            measure_count += 1;
            let implicit_attr = if measure.implicit {
                " implicit=\"yes\""
            } else {
                ""
            };
            xml.push_str(&format!(
                "    <measure number=\"{}\"{implicit_attr}>\n",
                measure.number
            ));

            let emit_initial_attributes = measure_index == 0;
            let effective_divisions = if emit_initial_attributes {
                Some(
                    measure
                        .divisions
                        .unwrap_or(score.metadata.divisions_per_quarter),
                )
            } else {
                measure.divisions
            };
            let effective_transpose = if emit_initial_attributes {
                measure.transpose.or(part.transpose)
            } else {
                measure.transpose
            };
            if effective_divisions.is_some()
                || measure.key_signature.is_some()
                || measure.time_signature.is_some()
                || measure.clef.is_some()
                || effective_transpose.is_some()
            {
                xml.push_str("      <attributes>\n");
                if let Some(div) = effective_divisions {
                    xml.push_str(&format!("        <divisions>{div}</divisions>\n"));
                }
                if let Some(ks) = measure.key_signature {
                    xml.push_str("        <key>\n");
                    xml.push_str(&format!("          <fifths>{}</fifths>\n", ks.fifths));
                    xml.push_str(&format!("          <mode>{}</mode>\n", ks.mode.as_xml()));
                    xml.push_str("        </key>\n");
                }
                if let Some(ts) = measure.time_signature {
                    xml.push_str("        <time>\n");
                    xml.push_str(&format!("          <beats>{}</beats>\n", ts.beats));
                    xml.push_str(&format!(
                        "          <beat-type>{}</beat-type>\n",
                        ts.beat_type
                    ));
                    xml.push_str("        </time>\n");
                }
                if let Some(clef) = measure.clef {
                    xml.push_str("        <clef>\n");
                    xml.push_str(&format!("          <sign>{}</sign>\n", clef.sign.as_xml()));
                    xml.push_str(&format!("          <line>{}</line>\n", clef.line));
                    if clef.octave_change != 0 {
                        xml.push_str(&format!(
                            "          <clef-octave-change>{}</clef-octave-change>\n",
                            clef.octave_change
                        ));
                    }
                    xml.push_str("        </clef>\n");
                }
                if let Some(tr) = effective_transpose {
                    xml.push_str("        <transpose>\n");
                    xml.push_str(&format!("          <diatonic>{}</diatonic>\n", tr.diatonic));
                    xml.push_str(&format!(
                        "          <chromatic>{}</chromatic>\n",
                        tr.chromatic
                    ));
                    if tr.octave_change != 0 {
                        xml.push_str(&format!(
                            "          <octave-change>{}</octave-change>\n",
                            tr.octave_change
                        ));
                    }
                    xml.push_str("        </transpose>\n");
                }
                xml.push_str("      </attributes>\n");
            }

            if part_index == 0
                && measure_index == 0
                && let Some(bpm) = score.metadata.tempo_bpm
            {
                xml.push_str("      <direction placement=\"above\">\n");
                xml.push_str("        <direction-type>\n");
                xml.push_str("          <metronome>\n");
                xml.push_str("            <beat-unit>quarter</beat-unit>\n");
                xml.push_str(&format!("            <per-minute>{bpm}</per-minute>\n"));
                xml.push_str("          </metronome>\n");
                xml.push_str("        </direction-type>\n");
                xml.push_str(&format!("        <sound tempo=\"{bpm}\"/>\n"));
                xml.push_str("      </direction>\n");
            }

            for (note_idx, note) in measure.notes.iter().enumerate() {
                if let Some(dynamic) = measure.dynamics.get(&(note_idx as u32)) {
                    dynamic_count += 1;
                    write_dynamic_direction(&mut xml, *dynamic);
                }

                xml.push_str("      <note>\n");
                if note.is_chord {
                    xml.push_str("        <chord/>\n");
                }
                if let Some(pitch) = note.pitch {
                    note_count += 1;
                    xml.push_str("        <pitch>\n");
                    xml.push_str(&format!("          <step>{}</step>\n", pitch.step.as_xml()));
                    if pitch.alter != 0 {
                        xml.push_str(&format!("          <alter>{}</alter>\n", pitch.alter));
                    }
                    xml.push_str(&format!("          <octave>{}</octave>\n", pitch.octave));
                    xml.push_str("        </pitch>\n");
                } else {
                    rest_count += 1;
                    xml.push_str("        <rest/>\n");
                }
                xml.push_str(&format!("        <duration>{}</duration>\n", note.duration));
                if let Some(tie) = note.tie {
                    match tie {
                        MusicXmlTieMark::Start => {
                            xml.push_str("        <tie type=\"start\"/>\n");
                        }
                        MusicXmlTieMark::Stop => {
                            tie_pair_count += 1;
                            xml.push_str("        <tie type=\"stop\"/>\n");
                        }
                        MusicXmlTieMark::Continue => {
                            xml.push_str("        <tie type=\"stop\"/>\n");
                            xml.push_str("        <tie type=\"start\"/>\n");
                        }
                    }
                }
                xml.push_str(&format!("        <voice>{}</voice>\n", note.voice));
                xml.push_str(&format!(
                    "        <type>{}</type>\n",
                    note.note_type.as_xml()
                ));
                for _ in 0..note.dots {
                    xml.push_str("        <dot/>\n");
                }
                if let Some(acc) = note.accidental {
                    xml.push_str(&format!(
                        "        <accidental>{}</accidental>\n",
                        acc.as_xml()
                    ));
                }
                if let Some(stem) = note.stem {
                    xml.push_str(&format!("        <stem>{}</stem>\n", stem.as_xml()));
                }
                xml.push_str(&format!("        <staff>{}</staff>\n", note.staff));
                if note.tie.is_some() || !note.slurs.is_empty() {
                    xml.push_str("        <notations>\n");
                    if let Some(tie) = note.tie {
                        match tie {
                            MusicXmlTieMark::Start => {
                                xml.push_str("          <tied type=\"start\"/>\n");
                            }
                            MusicXmlTieMark::Stop => {
                                xml.push_str("          <tied type=\"stop\"/>\n");
                            }
                            MusicXmlTieMark::Continue => {
                                xml.push_str("          <tied type=\"stop\"/>\n");
                                xml.push_str("          <tied type=\"start\"/>\n");
                            }
                        }
                    }
                    for slur in &note.slurs {
                        if slur.kind == MusicXmlSlurKind::Stop {
                            slur_pair_count += 1;
                        }
                        xml.push_str(&format!(
                            "          <slur type=\"{}\" number=\"{}\"/>\n",
                            slur.kind.as_xml(),
                            slur.number
                        ));
                    }
                    xml.push_str("        </notations>\n");
                }
                if let Some(lyric) = &note.lyric_text {
                    xml.push_str("        <lyric number=\"1\">\n");
                    xml.push_str("          <syllabic>single</syllabic>\n");
                    xml.push_str(&format!(
                        "          <text>{}</text>\n",
                        escape_xml_text(lyric)?
                    ));
                    xml.push_str("        </lyric>\n");
                }
                xml.push_str("      </note>\n");
            }

            let trailing_key = measure.notes.len() as u32;
            for (&idx, &dynamic) in &measure.dynamics {
                if idx >= trailing_key {
                    dynamic_count += 1;
                    write_dynamic_direction(&mut xml, dynamic);
                }
            }

            xml.push_str("    </measure>\n");
        }

        xml.push_str("  </part>\n");
    }

    xml.push_str("</score-partwise>\n");

    if xml.len() > MAX_MUSICXML_EXPORT_BYTES {
        return Err(MusicXmlError::OutputTooLarge(xml.len()));
    }

    verify_musicxml_well_formed(&xml)?;

    let bytes = xml.as_bytes();
    let digest = MusicXmlExportDigest {
        algorithm: "SHA-256",
        sha256_hex: sha256_hex(bytes),
        fnv1a64_hex: fnv1a_64_hex(bytes),
        byte_len: bytes.len(),
        part_count: selected_parts.len(),
        measure_count,
        note_count,
        rest_count,
        tie_pair_count,
        slur_pair_count,
        dynamic_count,
    };

    let suffix = match &mode {
        MusicXmlExportMode::FullScore => "full_score",
        MusicXmlExportMode::SinglePart(id) => id.as_str(),
    };
    let suggested_filename = sanitize_export_filename(&score.metadata.work_title, suffix);

    Ok(MusicXmlExportBundle {
        xml,
        suggested_filename,
        mode,
        digest,
    })
}

fn write_dynamic_direction(xml: &mut String, dynamic: MusicXmlDynamic) {
    xml.push_str("      <direction placement=\"below\">\n");
    xml.push_str("        <direction-type>\n");
    xml.push_str("          <dynamics>\n");
    xml.push_str(&format!("            <{}/>\n", dynamic.as_xml()));
    xml.push_str("          </dynamics>\n");
    xml.push_str("        </direction-type>\n");
    xml.push_str("      </direction>\n");
}

pub fn verify_musicxml_well_formed(xml: &str) -> Result<(), MusicXmlError> {
    if !xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>") {
        return Err(MusicXmlError::MalformedXml(
            "缺少标准 UTF-8 XML 声明头".to_string(),
        ));
    }
    if !xml.contains("<score-partwise version=\"4.0\">") {
        return Err(MusicXmlError::MalformedXml(
            "缺少 MusicXML 4.0 score-partwise 根节点".to_string(),
        ));
    }

    let mut stack: Vec<&str> = Vec::new();
    let mut rest = xml;
    while let Some(open_pos) = rest.find('<') {
        rest = &rest[open_pos + 1..];
        let Some(close_pos) = rest.find('>') else {
            return Err(MusicXmlError::MalformedXml(
                "存在未闭合的尖括号标签".to_string(),
            ));
        };
        let raw_tag = &rest[..close_pos];
        rest = &rest[close_pos + 1..];
        if raw_tag.starts_with('?') || raw_tag.starts_with('!') {
            continue;
        }
        if let Some(closing) = raw_tag.strip_prefix('/') {
            let name = closing.trim();
            let Some(expected) = stack.pop() else {
                return Err(MusicXmlError::MalformedXml(format!(
                    "出现多余的闭合标签：<{name}>"
                )));
            };
            if expected != name {
                return Err(MusicXmlError::MalformedXml(format!(
                    "标签闭合不匹配：期望 </{expected}>，实际 </{name}>"
                )));
            }
            continue;
        }
        let self_closing = raw_tag.ends_with('/');
        let inner = if self_closing {
            raw_tag.trim_end_matches('/').trim()
        } else {
            raw_tag.trim()
        };
        let name = inner.split_whitespace().next().unwrap_or("");
        if name.is_empty() {
            return Err(MusicXmlError::MalformedXml(
                "存在空的 XML 标签名".to_string(),
            ));
        }
        if !self_closing {
            stack.push(name);
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(MusicXmlError::MalformedXml(format!(
            "存在未闭合的开始标签：<{unclosed}>"
        )));
    }
    Ok(())
}

pub fn verify_export_bundle(bundle: &MusicXmlExportBundle) -> Result<(), MusicXmlError> {
    verify_musicxml_well_formed(&bundle.xml)?;
    let bytes = bundle.xml.as_bytes();
    let actual_sha256 = sha256_hex(bytes);
    if actual_sha256 != bundle.digest.sha256_hex {
        return Err(MusicXmlError::DigestMismatch {
            expected: bundle.digest.sha256_hex.clone(),
            actual: actual_sha256,
        });
    }
    let actual_fnv = fnv1a_64_hex(bytes);
    if actual_fnv != bundle.digest.fnv1a64_hex {
        return Err(MusicXmlError::DigestMismatch {
            expected: bundle.digest.fnv1a64_hex.clone(),
            actual: actual_fnv,
        });
    }
    Ok(())
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            let offset = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f_reg = h[5];
        let mut g = h[6];
        let mut h_reg = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f_reg) ^ ((!e) & g);
            let temp1 = h_reg
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h_reg = g;
            g = f_reg;
            f_reg = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f_reg);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(h_reg);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[cfg(test)]
mod tests;
