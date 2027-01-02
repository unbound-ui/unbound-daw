use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_VALID_BPM: f64 = 20.0;
const MAX_VALID_BPM: f64 = 400.0;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_STRETCH_HARD: f64 = 0.25;
const MAX_STRETCH_HARD: f64 = 4.0;
const ACID_FLAG_ONE_SHOT: u32 = 0x0001;
const ACID_FLAG_ROOT_NOTE_SET: u32 = 0x0002;
const ACID_FLAG_STRETCH_ENABLED: u32 = 0x0004;
const ACID_FLAG_DISK_BASED: u32 = 0x0008;
const ACID_FLAG_HIGH_OCTAVE: u32 = 0x0010;
const REX2_DEFAULT_PPQ: u32 = 15_360;
const REX2_LEGACY_PPQ: u32 = 960;
const EPSILON_F64: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum MetadataError {
    EmptyInput,
    TruncatedData {
        context: &'static str,
        needed: usize,
        available: usize,
    },
    InvalidContainerSignature {
        found: String,
    },
    UnsupportedChunkVersion {
        chunk_id: String,
        version: u32,
    },
    InvalidChunkSize {
        chunk_id: String,
        size: u64,
        available: usize,
    },
    ChunkOffsetOverflow {
        chunk_id: String,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidPitchName {
        name: String,
    },
    InvalidKeyTag {
        raw: String,
    },
    SliceOutOfBounds {
        index: usize,
        offset: u64,
        total_frames: u64,
    },
    NonMonotonicSlices {
        index: usize,
        prev_offset: u64,
        curr_offset: u64,
    },
    MissingRequiredChunk {
        container: &'static str,
        chunk_id: &'static str,
    },
    InvalidUtf8Field {
        field: &'static str,
    },
    InvalidStretchRatio {
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidSemitoneShift {
        shift: i8,
        limit: i8,
    },
    InvalidFormatTag {
        tag: u16,
    },
    InvalidPpqResolution {
        ppq: u32,
    },
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "输入音频元数据字节流为空"),
            Self::TruncatedData {
                context,
                needed,
                available,
            } => write!(
                f,
                "解析{}时数据被截断：需要 {} 字节，仅剩 {} 字节",
                context, needed, available
            ),
            Self::InvalidContainerSignature { found } => {
                write!(f, "无法识别的音频容器签名：{}", found)
            }
            Self::UnsupportedChunkVersion { chunk_id, version } => {
                write!(f, "数据块 {} 的版本 {} 不受支持", chunk_id, version)
            }
            Self::InvalidChunkSize {
                chunk_id,
                size,
                available,
            } => write!(
                f,
                "数据块 {} 长度 {} 超出可用字节数 {}",
                chunk_id, size, available
            ),
            Self::ChunkOffsetOverflow { chunk_id } => {
                write!(f, "数据块 {} 的偏移量计算发生整数溢出", chunk_id)
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "非法采样率：{} Hz（有效范围 8000 至 384000 Hz）",
                    sample_rate
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "非法声道数：{}（有效范围 1 至 64）", channels)
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "非法位深：{} 位", bit_depth)
            }
            Self::InvalidTempo { bpm } => {
                write!(
                    f,
                    "非法速度值：{:.3} BPM（有效范围 20.0 至 400.0 BPM）",
                    bpm
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "非法拍号：{}/{}", numerator, denominator),
            Self::InvalidMidiNote { note } => {
                write!(f, "非法 MIDI 根音编号：{}（有效范围 0 至 127）", note)
            }
            Self::InvalidPitchName { name } => {
                write!(f, "无法解析的音名标识：{}", name)
            }
            Self::InvalidKeyTag { raw } => {
                write!(f, "无法解析的调性标签：{}", raw)
            }
            Self::SliceOutOfBounds {
                index,
                offset,
                total_frames,
            } => write!(
                f,
                "切片 #{} 的采样偏移 {} 超出总帧数 {}",
                index, offset, total_frames
            ),
            Self::NonMonotonicSlices {
                index,
                prev_offset,
                curr_offset,
            } => write!(
                f,
                "切片时间表非单调递增：切片 #{} 偏移 {} 小于上一偏移 {}",
                index, curr_offset, prev_offset
            ),
            Self::MissingRequiredChunk {
                container,
                chunk_id,
            } => write!(f, "容器 {} 缺少必需的数据块 {}", container, chunk_id),
            Self::InvalidUtf8Field { field } => {
                write!(f, "字段 {} 包含非法 UTF-8 文本编码", field)
            }
            Self::InvalidStretchRatio {
                ratio,
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "时间拉伸比例 {:.4} 超出允许范围 [{:.4}, {:.4}]",
                ratio, min_ratio, max_ratio
            ),
            Self::InvalidSemitoneShift { shift, limit } => {
                write!(f, "半音移调量 {} 超出策略上限 ±{}", shift, limit)
            }
            Self::InvalidFormatTag { tag } => {
                write!(f, "不支持的音频编码格式标签：0x{:04X}", tag)
            }
            Self::InvalidPpqResolution { ppq } => {
                write!(f, "不支持的 PPQ 分辨率：{}", ppq)
            }
        }
    }
}

impl std::error::Error for MetadataError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainerKind {
    Wav,
    Aiff,
    Aifc,
    Caf,
    Rex2,
}

impl AudioContainerKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Wav => "WAV (RIFF/WAVE)",
            Self::Aiff => "AIFF (FORM/AIFF)",
            Self::Aifc => "AIFC (FORM/AIFC)",
            Self::Caf => "CAF (Core Audio Format)",
            Self::Rex2 => "REX2 (ReCycle 切片格式)",
        }
    }

    pub fn byte_order(self) -> ByteOrder {
        match self {
            Self::Wav => ByteOrder::LittleEndian,
            Self::Aiff | Self::Aifc | Self::Caf | Self::Rex2 => ByteOrder::BigEndian,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrder {
    LittleEndian,
    BigEndian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn to_semitone(self) -> u8 {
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

    pub fn from_midi(note: u8) -> Result<Self, MetadataError> {
        if note > MAX_MIDI_NOTE {
            return Err(MetadataError::InvalidMidiNote { note });
        }
        Ok(Self::from_semitone(note % 12))
    }

    pub fn from_name(raw: &str) -> Result<Self, MetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::InvalidPitchName {
                name: raw.to_string(),
            });
        }
        let mut chars = trimmed.chars();
        let base_char = match chars.next() {
            Some(c) => c.to_ascii_uppercase(),
            None => {
                return Err(MetadataError::InvalidPitchName {
                    name: raw.to_string(),
                });
            }
        };
        let base: i16 = match base_char {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => {
                return Err(MetadataError::InvalidPitchName {
                    name: raw.to_string(),
                });
            }
        };
        let rest: String = chars.collect();
        let accidental: i16 = match rest.as_str() {
            "" => 0,
            "#" | "♯" | "s" | "is" => 1,
            "b" | "♭" | "f" | "es" => -1,
            "##" | "x" => 2,
            "bb" => -2,
            _ => {
                return Err(MetadataError::InvalidPitchName {
                    name: raw.to_string(),
                });
            }
        };
        let normalized = (base + accidental).rem_euclid(12) as u8;
        Ok(Self::from_semitone(normalized))
    }

    pub fn en_name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::B => "B",
        }
    }

    pub fn enharmonic_flat_name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "Db",
            Self::D => "D",
            Self::DSharp => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "Gb",
            Self::G => "G",
            Self::GSharp => "Ab",
            Self::A => "A",
            Self::ASharp => "Bb",
            Self::B => "B",
        }
    }

    pub fn zh_name(self) -> &'static str {
        match self {
            Self::C => "C 音",
            Self::CSharp => "升 C / 降 D 音",
            Self::D => "D 音",
            Self::DSharp => "升 D / 降 E 音",
            Self::E => "E 音",
            Self::F => "F 音",
            Self::FSharp => "升 F / 降 G 音",
            Self::G => "G 音",
            Self::GSharp => "升 G / 降 A 音",
            Self::A => "A 音",
            Self::ASharp => "升 A / 降 B 音",
            Self::B => "B 音",
        }
    }

    pub fn transpose(self, semitones: i8) -> Self {
        let val = (i16::from(self.to_semitone()) + i16::from(semitones)).rem_euclid(12) as u8;
        Self::from_semitone(val)
    }

    pub fn shortest_delta_to(self, target: Self) -> i8 {
        let diff = (i16::from(target.to_semitone()) - i16::from(self.to_semitone())).rem_euclid(12);
        if diff > 6 {
            (diff - 12) as i8
        } else {
            diff as i8
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MusicalScaleMode {
    Major,
    Minor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    HarmonicMinor,
    MelodicMinor,
    Chromatic,
    Unknown,
}

impl MusicalScaleMode {
    pub fn from_token(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return Self::Unknown;
        }
        if lower == "maj"
            || lower == "major"
            || lower == "ionian"
            || lower == "大调"
            || lower == "m-maj"
        {
            return Self::Major;
        }
        if lower == "min"
            || lower == "minor"
            || lower == "aeolian"
            || lower == "m"
            || lower == "小调"
            || lower == "natural minor"
        {
            return Self::Minor;
        }
        if lower.contains("harmonic") {
            return Self::HarmonicMinor;
        }
        if lower.contains("melodic") {
            return Self::MelodicMinor;
        }
        if lower.contains("dorian") {
            return Self::Dorian;
        }
        if lower.contains("phrygian") {
            return Self::Phrygian;
        }
        if lower.contains("lydian") {
            return Self::Lydian;
        }
        if lower.contains("mixolydian") {
            return Self::Mixolydian;
        }
        if lower.contains("locrian") {
            return Self::Locrian;
        }
        if lower.contains("pentatonic") && lower.contains("min") {
            return Self::PentatonicMinor;
        }
        if lower.contains("pentatonic") {
            return Self::PentatonicMajor;
        }
        if lower.contains("chromatic") || lower.contains("neither") {
            return Self::Chromatic;
        }
        Self::Unknown
    }

    pub fn zh_name(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Chromatic => "半音阶",
            Self::Unknown => "未知调式",
        }
    }

    pub fn is_minor_family(self) -> bool {
        matches!(
            self,
            Self::Minor
                | Self::Dorian
                | Self::Phrygian
                | Self::Locrian
                | Self::PentatonicMinor
                | Self::HarmonicMinor
                | Self::MelodicMinor
        )
    }

    pub fn relative_major_offset(self) -> i8 {
        if self.is_minor_family() { 3 } else { 0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySignature {
    pub root: PitchClass,
    pub mode: MusicalScaleMode,
    pub confidence: f64,
}

impl KeySignature {
    pub fn new(root: PitchClass, mode: MusicalScaleMode, confidence: f64) -> Self {
        let clamped = if confidence.is_finite() {
            confidence.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            root,
            mode,
            confidence: clamped,
        }
    }

    pub fn parse_tag(raw: &str) -> Result<Self, MetadataError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MetadataError::InvalidKeyTag {
                raw: raw.to_string(),
            });
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 2 {
            let root =
                PitchClass::from_name(parts[0]).map_err(|_| MetadataError::InvalidKeyTag {
                    raw: raw.to_string(),
                })?;
            let mode_text = parts[1..].join(" ");
            let mode = MusicalScaleMode::from_token(&mode_text);
            if mode == MusicalScaleMode::Unknown {
                return Err(MetadataError::InvalidKeyTag {
                    raw: raw.to_string(),
                });
            }
            return Ok(Self::new(root, mode, 0.95));
        }
        let single = parts[0];
        let split_idx = single
            .char_indices()
            .skip(1)
            .find(|(_, c)| *c != '#' && *c != 'b' && *c != '♯' && *c != '♭')
            .map(|(idx, _)| idx);
        match split_idx {
            Some(idx) => {
                let (root_part, mode_part) = single.split_at(idx);
                let root =
                    PitchClass::from_name(root_part).map_err(|_| MetadataError::InvalidKeyTag {
                        raw: raw.to_string(),
                    })?;
                let mode = if mode_part == "m" || mode_part == "min" {
                    MusicalScaleMode::Minor
                } else if mode_part == "M" || mode_part == "maj" {
                    MusicalScaleMode::Major
                } else {
                    MusicalScaleMode::from_token(mode_part)
                };
                if mode == MusicalScaleMode::Unknown {
                    return Err(MetadataError::InvalidKeyTag {
                        raw: raw.to_string(),
                    });
                }
                Ok(Self::new(root, mode, 0.9))
            }
            None => {
                let root =
                    PitchClass::from_name(single).map_err(|_| MetadataError::InvalidKeyTag {
                        raw: raw.to_string(),
                    })?;
                Ok(Self::new(root, MusicalScaleMode::Major, 0.7))
            }
        }
    }

    pub fn is_minor(&self) -> bool {
        self.mode.is_minor_family()
    }

    pub fn relative_major_root(&self) -> PitchClass {
        self.root.transpose(self.mode.relative_major_offset())
    }

    pub fn shortest_semitone_delta(&self, target: &Self) -> i8 {
        if self.mode.is_minor_family() == target.mode.is_minor_family() {
            self.root.shortest_delta_to(target.root)
        } else {
            self.relative_major_root()
                .shortest_delta_to(target.relative_major_root())
        }
    }

    pub fn zh_label(&self) -> String {
        format!("{}{}", self.root.en_name(), self.mode.zh_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, MetadataError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if numerator == 0 || numerator > 64 || !valid_denom {
            return Err(MetadataError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn quarter_beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }

    pub fn bar_duration_sec(self, bpm: f64) -> f64 {
        if bpm <= 0.0 || !bpm.is_finite() {
            return 0.0;
        }
        self.quarter_beats_per_bar() * (60.0 / bpm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopPlaybackKind {
    OneShot,
    Loop,
    DiskBased,
    TempoLocked,
}

impl LoopPlaybackKind {
    pub fn zh_name(self) -> &'static str {
        match self {
            Self::OneShot => "单次触发",
            Self::Loop => "循环拉伸",
            Self::DiskBased => "磁盘流式循环",
            Self::TempoLocked => "速度锁定循环",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SliceKind {
    Transient,
    Downbeat,
    AcidMarker,
    RexSlice,
    AppleTransient,
    Manual,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliceMarker {
    pub index: usize,
    pub sample_offset: u64,
    pub end_sample_offset: Option<u64>,
    pub confidence: f32,
    pub beat_position: f64,
    pub label: String,
    pub slice_kind: SliceKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChunkHeader {
    pub id: [u8; 4],
    pub offset: usize,
    pub size: u64,
    pub payload_offset: usize,
    pub payload_end: usize,
}

impl RawChunkHeader {
    pub fn id_ascii(&self) -> String {
        fourcc_to_string(self.id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioStreamInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub total_frames: u64,
    pub duration_sec: f64,
}

impl AudioStreamInfo {
    pub fn new(
        sample_rate: u32,
        channels: u16,
        bit_depth: u16,
        total_frames: u64,
    ) -> Result<Self, MetadataError> {
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(MetadataError::InvalidSampleRate { sample_rate });
        }
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(MetadataError::InvalidChannelCount { channels });
        }
        if bit_depth == 0 || bit_depth > 64 {
            return Err(MetadataError::InvalidBitDepth { bit_depth });
        }
        let duration_sec = total_frames as f64 / f64::from(sample_rate);
        Ok(Self {
            sample_rate,
            channels,
            bit_depth,
            total_frames,
            duration_sec,
        })
    }

    pub fn bytes_per_frame(&self) -> u64 {
        let sample_bytes = u64::from(self.bit_depth.div_ceil(8));
        sample_bytes.saturating_mul(u64::from(self.channels))
    }

    pub fn frame_to_sec(&self, frame: u64) -> f64 {
        frame as f64 / f64::from(self.sample_rate)
    }

    pub fn sec_to_frame(&self, sec: f64) -> u64 {
        if sec <= 0.0 || !sec.is_finite() {
            return 0;
        }
        (sec * f64::from(self.sample_rate)).round() as u64
    }
}

pub struct BinaryCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BinaryCursor<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.data.len()
    }

    pub fn seek(&mut self, offset: usize) -> Result<(), MetadataError> {
        if offset > self.data.len() {
            return Err(MetadataError::TruncatedData {
                context: "游标定位",
                needed: offset,
                available: self.data.len(),
            });
        }
        self.pos = offset;
        Ok(())
    }

    pub fn skip(&mut self, count: usize, context: &'static str) -> Result<(), MetadataError> {
        let available = self.remaining();
        if count > available {
            return Err(MetadataError::TruncatedData {
                context,
                needed: count,
                available,
            });
        }
        self.pos += count;
        Ok(())
    }

    pub fn read_bytes(
        &mut self,
        len: usize,
        context: &'static str,
    ) -> Result<&'a [u8], MetadataError> {
        let available = self.remaining();
        if len > available {
            return Err(MetadataError::TruncatedData {
                context,
                needed: len,
                available,
            });
        }
        let start = self.pos;
        let end = start + len;
        self.pos = end;
        Ok(&self.data[start..end])
    }

    pub fn read_u8(&mut self, context: &'static str) -> Result<u8, MetadataError> {
        let b = self.read_bytes(1, context)?;
        Ok(b[0])
    }

    pub fn read_i8(&mut self, context: &'static str) -> Result<i8, MetadataError> {
        Ok(self.read_u8(context)? as i8)
    }

    pub fn read_u16_le(&mut self, context: &'static str) -> Result<u16, MetadataError> {
        let b = self.read_bytes(2, context)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u16_be(&mut self, context: &'static str) -> Result<u16, MetadataError> {
        let b = self.read_bytes(2, context)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn read_i16_be(&mut self, context: &'static str) -> Result<i16, MetadataError> {
        let b = self.read_bytes(2, context)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub fn read_u32_le(&mut self, context: &'static str) -> Result<u32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u32_be(&mut self, context: &'static str) -> Result<u32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32_le(&mut self, context: &'static str) -> Result<i32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32_be(&mut self, context: &'static str) -> Result<i32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u64_le(&mut self, context: &'static str) -> Result<u64, MetadataError> {
        let b = self.read_bytes(8, context)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_u64_be(&mut self, context: &'static str) -> Result<u64, MetadataError> {
        let b = self.read_bytes(8, context)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_i64_be(&mut self, context: &'static str) -> Result<i64, MetadataError> {
        let b = self.read_bytes(8, context)?;
        Ok(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_f32_le(&mut self, context: &'static str) -> Result<f32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_f32_be(&mut self, context: &'static str) -> Result<f32, MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok(f32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_f64_be(&mut self, context: &'static str) -> Result<f64, MetadataError> {
        let b = self.read_bytes(8, context)?;
        Ok(f64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_fourcc(&mut self, context: &'static str) -> Result<[u8; 4], MetadataError> {
        let b = self.read_bytes(4, context)?;
        Ok([b[0], b[1], b[2], b[3]])
    }

    pub fn read_pstring_padded(&mut self, context: &'static str) -> Result<String, MetadataError> {
        let len = usize::from(self.read_u8(context)?);
        let raw = self.read_bytes(len, context)?;
        if (len + 1) % 2 == 1 && self.remaining() > 0 {
            self.skip(1, context)?;
        }
        std::str::from_utf8(raw)
            .map(|s| s.to_string())
            .map_err(|_| MetadataError::InvalidUtf8Field { field: context })
    }

    pub fn read_cstr(&mut self, context: &'static str) -> Result<String, MetadataError> {
        let start = self.pos;
        let rel_null = self.data[start..].iter().position(|b| *b == 0);
        let end = match rel_null {
            Some(off) => start + off,
            None => {
                return Err(MetadataError::TruncatedData {
                    context,
                    needed: 1,
                    available: 0,
                });
            }
        };
        let slice = &self.data[start..end];
        self.pos = end + 1;
        std::str::from_utf8(slice)
            .map(|s| s.to_string())
            .map_err(|_| MetadataError::InvalidUtf8Field { field: context })
    }
}

pub fn fourcc_to_string(id: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in id {
        if b.is_ascii_graphic() || b == b' ' {
            out.push(b as char);
        } else {
            out.push('?');
        }
    }
    out
}

pub fn decode_ieee80_extended_be(bytes: [u8; 10]) -> f64 {
    let sign = if (bytes[0] & 0x80) != 0 { -1.0 } else { 1.0 };
    let exp_raw = i32::from(u16::from_be_bytes([bytes[0] & 0x7F, bytes[1]]));
    let mantissa = u64::from_be_bytes([
        bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
    ]);
    if exp_raw == 0 && mantissa == 0 {
        return 0.0;
    }
    if exp_raw == 0x7FFF {
        return if mantissa == 0 {
            sign * f64::INFINITY
        } else {
            f64::NAN
        };
    }
    let exponent = exp_raw - 16_383 - 63;
    let value = (mantissa as f64) * 2.0_f64.powi(exponent);
    sign * value
}

pub fn encode_ieee80_extended_be(value: f64) -> [u8; 10] {
    if !value.is_finite() || value == 0.0 {
        return [0u8; 10];
    }
    let sign_bit: u16 = if value < 0.0 { 0x8000 } else { 0 };
    let abs_val = value.abs();
    let log2_val = abs_val.log2().floor() as i32;
    let scaled = abs_val / 2.0_f64.powi(log2_val - 63);
    let mantissa = scaled.round() as u64;
    let exp_biased = (log2_val + 16_383) as u16;
    let exp_field = (sign_bit | (exp_biased & 0x7FFF)).to_be_bytes();
    let mant_bytes = mantissa.to_be_bytes();
    [
        exp_field[0],
        exp_field[1],
        mant_bytes[0],
        mant_bytes[1],
        mant_bytes[2],
        mant_bytes[3],
        mant_bytes[4],
        mant_bytes[5],
        mant_bytes[6],
        mant_bytes[7],
    ]
}

pub fn detect_container_kind(bytes: &[u8]) -> Result<AudioContainerKind, MetadataError> {
    if bytes.is_empty() {
        return Err(MetadataError::EmptyInput);
    }
    if bytes.len() < 4 {
        return Err(MetadataError::TruncatedData {
            context: "容器签名探测",
            needed: 4,
            available: bytes.len(),
        });
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    match &magic {
        b"RIFF" | b"RF64" => {
            if bytes.len() < 12 {
                return Err(MetadataError::TruncatedData {
                    context: "RIFF 容器头",
                    needed: 12,
                    available: bytes.len(),
                });
            }
            if &bytes[8..12] == b"WAVE" {
                Ok(AudioContainerKind::Wav)
            } else {
                Err(MetadataError::InvalidContainerSignature {
                    found: fourcc_to_string([bytes[8], bytes[9], bytes[10], bytes[11]]),
                })
            }
        }
        b"FORM" => {
            if bytes.len() < 12 {
                return Err(MetadataError::TruncatedData {
                    context: "FORM 容器头",
                    needed: 12,
                    available: bytes.len(),
                });
            }
            match &bytes[8..12] {
                b"AIFF" => Ok(AudioContainerKind::Aiff),
                b"AIFC" => Ok(AudioContainerKind::Aifc),
                other => Err(MetadataError::InvalidContainerSignature {
                    found: fourcc_to_string([other[0], other[1], other[2], other[3]]),
                }),
            }
        }
        b"caff" => Ok(AudioContainerKind::Caf),
        b"CAT " => {
            if bytes.len() < 12 {
                return Err(MetadataError::TruncatedData {
                    context: "REX2 容器头",
                    needed: 12,
                    available: bytes.len(),
                });
            }
            if &bytes[8..12] == b"REX2" {
                Ok(AudioContainerKind::Rex2)
            } else {
                Err(MetadataError::InvalidContainerSignature {
                    found: fourcc_to_string([bytes[8], bytes[9], bytes[10], bytes[11]]),
                })
            }
        }
        _ => Err(MetadataError::InvalidContainerSignature {
            found: fourcc_to_string(magic),
        }),
    }
}

pub fn walk_riff_chunks(bytes: &[u8]) -> Result<Vec<RawChunkHeader>, MetadataError> {
    if bytes.len() < 12 {
        return Err(MetadataError::TruncatedData {
            context: "RIFF 头部",
            needed: 12,
            available: bytes.len(),
        });
    }
    let mut cursor = BinaryCursor::new(bytes);
    cursor.seek(12)?;
    let mut chunks = Vec::new();
    while cursor.remaining() >= 8 {
        let offset = cursor.position();
        let id = cursor.read_fourcc("RIFF 块标识")?;
        let size = u64::from(cursor.read_u32_le("RIFF 块长度")?);
        let payload_offset = cursor.position();
        let payload_end = usize::try_from(size)
            .ok()
            .and_then(|s| payload_offset.checked_add(s))
            .ok_or_else(|| MetadataError::ChunkOffsetOverflow {
                chunk_id: fourcc_to_string(id),
            })?;
        if payload_end > bytes.len() {
            return Err(MetadataError::InvalidChunkSize {
                chunk_id: fourcc_to_string(id),
                size,
                available: bytes.len().saturating_sub(payload_offset),
            });
        }
        chunks.push(RawChunkHeader {
            id,
            offset,
            size,
            payload_offset,
            payload_end,
        });
        let padded_end = if size % 2 == 1 {
            payload_end.saturating_add(1).min(bytes.len())
        } else {
            payload_end
        };
        cursor.seek(padded_end)?;
    }
    Ok(chunks)
}

pub fn walk_form_chunks(bytes: &[u8]) -> Result<Vec<RawChunkHeader>, MetadataError> {
    if bytes.len() < 12 {
        return Err(MetadataError::TruncatedData {
            context: "FORM 头部",
            needed: 12,
            available: bytes.len(),
        });
    }
    let mut cursor = BinaryCursor::new(bytes);
    cursor.seek(12)?;
    let mut chunks = Vec::new();
    while cursor.remaining() >= 8 {
        let offset = cursor.position();
        let id = cursor.read_fourcc("FORM 块标识")?;
        let size = u64::from(cursor.read_u32_be("FORM 块长度")?);
        let payload_offset = cursor.position();
        let payload_end = usize::try_from(size)
            .ok()
            .and_then(|s| payload_offset.checked_add(s))
            .ok_or_else(|| MetadataError::ChunkOffsetOverflow {
                chunk_id: fourcc_to_string(id),
            })?;
        if payload_end > bytes.len() {
            return Err(MetadataError::InvalidChunkSize {
                chunk_id: fourcc_to_string(id),
                size,
                available: bytes.len().saturating_sub(payload_offset),
            });
        }
        chunks.push(RawChunkHeader {
            id,
            offset,
            size,
            payload_offset,
            payload_end,
        });
        let padded_end = if size % 2 == 1 {
            payload_end.saturating_add(1).min(bytes.len())
        } else {
            payload_end
        };
        cursor.seek(padded_end)?;
    }
    Ok(chunks)
}

pub fn walk_caf_chunks(bytes: &[u8]) -> Result<Vec<RawChunkHeader>, MetadataError> {
    let mut cursor = BinaryCursor::new(bytes);
    let magic = cursor.read_fourcc("CAF 签名")?;
    if &magic != b"caff" {
        return Err(MetadataError::InvalidContainerSignature {
            found: fourcc_to_string(magic),
        });
    }
    let version = cursor.read_u16_be("CAF 版本")?;
    if version != 1 {
        return Err(MetadataError::UnsupportedChunkVersion {
            chunk_id: "caff".to_string(),
            version: u32::from(version),
        });
    }
    let _flags = cursor.read_u16_be("CAF 标志位")?;
    let mut chunks = Vec::new();
    while cursor.remaining() >= 12 {
        let offset = cursor.position();
        let id = cursor.read_fourcc("CAF 块标识")?;
        let raw_size = cursor.read_i64_be("CAF 块长度")?;
        let payload_offset = cursor.position();
        let (size, payload_end) = if raw_size == -1 {
            let rem = bytes.len().saturating_sub(payload_offset);
            (rem as u64, bytes.len())
        } else if raw_size < 0 {
            return Err(MetadataError::InvalidChunkSize {
                chunk_id: fourcc_to_string(id),
                size: 0,
                available: bytes.len().saturating_sub(payload_offset),
            });
        } else {
            let sz = raw_size as u64;
            let end = usize::try_from(sz)
                .ok()
                .and_then(|s| payload_offset.checked_add(s))
                .ok_or_else(|| MetadataError::ChunkOffsetOverflow {
                    chunk_id: fourcc_to_string(id),
                })?;
            if end > bytes.len() {
                return Err(MetadataError::InvalidChunkSize {
                    chunk_id: fourcc_to_string(id),
                    size: sz,
                    available: bytes.len().saturating_sub(payload_offset),
                });
            }
            (sz, end)
        };
        chunks.push(RawChunkHeader {
            id,
            offset,
            size,
            payload_offset,
            payload_end,
        });
        cursor.seek(payload_end)?;
    }
    Ok(chunks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidChunkFlags {
    pub one_shot: bool,
    pub root_note_set: bool,
    pub stretch_enabled: bool,
    pub disk_based: bool,
    pub high_octave: bool,
}

impl AcidChunkFlags {
    pub fn from_bits(bits: u32) -> Self {
        Self {
            one_shot: (bits & ACID_FLAG_ONE_SHOT) != 0,
            root_note_set: (bits & ACID_FLAG_ROOT_NOTE_SET) != 0,
            stretch_enabled: (bits & ACID_FLAG_STRETCH_ENABLED) != 0,
            disk_based: (bits & ACID_FLAG_DISK_BASED) != 0,
            high_octave: (bits & ACID_FLAG_HIGH_OCTAVE) != 0,
        }
    }

    pub fn to_bits(self) -> u32 {
        let mut bits = 0u32;
        if self.one_shot {
            bits |= ACID_FLAG_ONE_SHOT;
        }
        if self.root_note_set {
            bits |= ACID_FLAG_ROOT_NOTE_SET;
        }
        if self.stretch_enabled {
            bits |= ACID_FLAG_STRETCH_ENABLED;
        }
        if self.disk_based {
            bits |= ACID_FLAG_DISK_BASED;
        }
        if self.high_octave {
            bits |= ACID_FLAG_HIGH_OCTAVE;
        }
        bits
    }

    pub fn playback_kind(self) -> LoopPlaybackKind {
        if self.one_shot {
            LoopPlaybackKind::OneShot
        } else if self.disk_based {
            LoopPlaybackKind::DiskBased
        } else if self.stretch_enabled {
            LoopPlaybackKind::TempoLocked
        } else {
            LoopPlaybackKind::Loop
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcidMetadata {
    pub flags: AcidChunkFlags,
    pub root_note: u8,
    pub root_pitch_class: Option<PitchClass>,
    pub raw_unknown_u16: u16,
    pub raw_reserved_f32: f32,
    pub num_beats: u32,
    pub meter: TimeSignature,
    pub tempo_bpm: f32,
}

pub fn parse_acid_chunk(payload: &[u8]) -> Result<AcidMetadata, MetadataError> {
    if payload.len() < 24 {
        return Err(MetadataError::TruncatedData {
            context: "WAV acid 数据块",
            needed: 24,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let flag_bits = cursor.read_u32_le("acid 标志位")?;
    let flags = AcidChunkFlags::from_bits(flag_bits);
    let root_note_u16 = cursor.read_u16_le("acid 根音")?;
    let root_note = (root_note_u16 & 0x00FF) as u8;
    let raw_unknown_u16 = cursor.read_u16_le("acid 保留字段")?;
    let raw_reserved_f32 = cursor.read_f32_le("acid 浮点保留字段")?;
    let num_beats = cursor.read_u32_le("acid 拍数")?;
    let meter_denominator = cursor.read_u16_le("acid 拍号分母")?;
    let meter_numerator = cursor.read_u16_le("acid 拍号分子")?;
    let tempo_bpm = cursor.read_f32_le("acid 速度 BPM")?;

    let root_pitch_class = if flags.root_note_set {
        Some(PitchClass::from_midi(root_note)?)
    } else if root_note <= MAX_MIDI_NOTE && root_note != 0 {
        Some(PitchClass::from_midi(root_note)?)
    } else {
        None
    };

    let meter = if meter_numerator == 0 && meter_denominator == 0 {
        TimeSignature::four_four()
    } else {
        TimeSignature::new(meter_numerator, meter_denominator)?
    };

    let tempo_f64 = f64::from(tempo_bpm);
    if !flags.one_shot
        && (!tempo_f64.is_finite() || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&tempo_f64))
    {
        return Err(MetadataError::InvalidTempo { bpm: tempo_f64 });
    }

    Ok(AcidMetadata {
        flags,
        root_note,
        root_pitch_class,
        raw_unknown_u16,
        raw_reserved_f32,
        num_beats,
        meter,
        tempo_bpm,
    })
}

pub fn encode_acid_chunk(meta: &AcidMetadata) -> Vec<u8> {
    let mut out = Vec::with_capacity(24);
    out.extend_from_slice(&meta.flags.to_bits().to_le_bytes());
    out.extend_from_slice(&u16::from(meta.root_note).to_le_bytes());
    out.extend_from_slice(&meta.raw_unknown_u16.to_le_bytes());
    out.extend_from_slice(&meta.raw_reserved_f32.to_le_bytes());
    out.extend_from_slice(&meta.num_beats.to_le_bytes());
    out.extend_from_slice(&meta.meter.denominator.to_le_bytes());
    out.extend_from_slice(&meta.meter.numerator.to_le_bytes());
    out.extend_from_slice(&meta.tempo_bpm.to_le_bytes());
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrcHeader {
    pub version: u32,
    pub slice_count: u32,
    pub flags: u32,
    pub reserved: u32,
    pub sample_rate_hint: Option<u32>,
    pub tempo_bpm_hint: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrcSliceEntry {
    pub id: u32,
    pub sample_offset: u64,
    pub length_samples: u64,
    pub slice_type: u32,
    pub data_position: u32,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrcMetadata {
    pub header: StrcHeader,
    pub slices: Vec<StrcSliceEntry>,
}

pub fn parse_strc_chunk(
    payload: &[u8],
    stream: &AudioStreamInfo,
) -> Result<StrcMetadata, MetadataError> {
    if payload.len() < 28 {
        return Err(MetadataError::TruncatedData {
            context: "WAV strc 数据块头",
            needed: 28,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let version = cursor.read_u32_le("strc 版本")?;
    if version != 1 && version != 2 {
        return Err(MetadataError::UnsupportedChunkVersion {
            chunk_id: "strc".to_string(),
            version,
        });
    }
    let slice_count = cursor.read_u32_le("strc 切片数量")?;
    let flags = cursor.read_u32_le("strc 标志位")?;
    let reserved = cursor.read_u32_le("strc 保留字段")?;
    let raw_sr = cursor.read_u32_le("strc 采样率提示")?;
    let raw_tempo = cursor.read_f64_be("strc 速度提示")?;
    let sample_rate_hint = if (MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&raw_sr) {
        Some(raw_sr)
    } else {
        None
    };
    let tempo_bpm_hint =
        if raw_tempo.is_finite() && (MIN_VALID_BPM..=MAX_VALID_BPM).contains(&raw_tempo) {
            Some(raw_tempo)
        } else {
            None
        };

    let entry_size = 24usize;
    let needed = (slice_count as usize).saturating_mul(entry_size);
    if cursor.remaining() < needed {
        return Err(MetadataError::TruncatedData {
            context: "WAV strc 切片条目表",
            needed,
            available: cursor.remaining(),
        });
    }

    let mut slices = Vec::with_capacity(slice_count as usize);
    let mut prev_offset: Option<u64> = None;
    for idx in 0..(slice_count as usize) {
        let id = cursor.read_u32_le("strc 切片 ID")?;
        let slice_type = cursor.read_u32_le("strc 切片类型")?;
        let sample_offset = cursor.read_u64_le("strc 切片采样偏移")?;
        let length_samples = cursor.read_u32_le("strc 切片长度")? as u64;
        let confidence = cursor.read_f32_le("strc 切片置信度")?.clamp(0.0, 1.0);
        if sample_offset > stream.total_frames {
            return Err(MetadataError::SliceOutOfBounds {
                index: idx,
                offset: sample_offset,
                total_frames: stream.total_frames,
            });
        }
        if let Some(prev) = prev_offset
            && sample_offset < prev
        {
            return Err(MetadataError::NonMonotonicSlices {
                index: idx,
                prev_offset: prev,
                curr_offset: sample_offset,
            });
        }
        prev_offset = Some(sample_offset);
        slices.push(StrcSliceEntry {
            id,
            sample_offset,
            length_samples,
            slice_type,
            data_position: idx as u32,
            confidence,
        });
    }

    Ok(StrcMetadata {
        header: StrcHeader {
            version,
            slice_count,
            flags,
            reserved,
            sample_rate_hint,
            tempo_bpm_hint,
        },
        slices,
    })
}

pub fn encode_strc_chunk(meta: &StrcMetadata) -> Vec<u8> {
    let count = meta.slices.len() as u32;
    let mut out = Vec::with_capacity(28 + meta.slices.len() * 24);
    out.extend_from_slice(&meta.header.version.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&meta.header.flags.to_le_bytes());
    out.extend_from_slice(&meta.header.reserved.to_le_bytes());
    let sr = match meta.header.sample_rate_hint {
        Some(v) => v,
        None => 0,
    };
    out.extend_from_slice(&sr.to_le_bytes());
    let bpm = match meta.header.tempo_bpm_hint {
        Some(v) => v,
        None => 0.0,
    };
    out.extend_from_slice(&bpm.to_be_bytes());
    for entry in &meta.slices {
        out.extend_from_slice(&entry.id.to_le_bytes());
        out.extend_from_slice(&entry.slice_type.to_le_bytes());
        out.extend_from_slice(&entry.sample_offset.to_le_bytes());
        out.extend_from_slice(&(entry.length_samples as u32).to_le_bytes());
        out.extend_from_slice(&entry.confidence.to_le_bytes());
    }
    out
}

pub fn parse_wav_fmt_chunk(payload: &[u8]) -> Result<(u16, u32, u16, u16), MetadataError> {
    if payload.len() < 16 {
        return Err(MetadataError::TruncatedData {
            context: "WAV fmt 数据块",
            needed: 16,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let format_tag = cursor.read_u16_le("WAV 编码格式")?;
    if !matches!(format_tag, 1 | 3 | 0xFFFE) {
        return Err(MetadataError::InvalidFormatTag { tag: format_tag });
    }
    let channels = cursor.read_u16_le("WAV 声道数")?;
    let sample_rate = cursor.read_u32_le("WAV 采样率")?;
    let _byte_rate = cursor.read_u32_le("WAV 字节率")?;
    let _block_align = cursor.read_u16_le("WAV 块对齐")?;
    let bit_depth = cursor.read_u16_le("WAV 位深")?;
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(MetadataError::InvalidSampleRate { sample_rate });
    }
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(MetadataError::InvalidChannelCount { channels });
    }
    if bit_depth == 0 || bit_depth > 64 {
        return Err(MetadataError::InvalidBitDepth { bit_depth });
    }
    Ok((channels, sample_rate, bit_depth, format_tag))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppleLoopCategory {
    Drums,
    Bass,
    Keys,
    Guitar,
    Vocals,
    Synth,
    Orchestral,
    Percussion,
    SoundEffects,
    Other,
}

impl AppleLoopCategory {
    pub fn from_token(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("drum") || lower.contains("kit") || lower.contains("beat") {
            Self::Drums
        } else if lower.contains("perc") || lower.contains("shaker") || lower.contains("conga") {
            Self::Percussion
        } else if lower.contains("bass") {
            Self::Bass
        } else if lower.contains("key") || lower.contains("piano") || lower.contains("organ") {
            Self::Keys
        } else if lower.contains("guitar") || lower.contains("gtr") {
            Self::Guitar
        } else if lower.contains("vocal") || lower.contains("voice") || lower.contains("choir") {
            Self::Vocals
        } else if lower.contains("synth") || lower.contains("pad") || lower.contains("lead") {
            Self::Synth
        } else if lower.contains("orch") || lower.contains("string") || lower.contains("brass") {
            Self::Orchestral
        } else if lower.contains("fx") || lower.contains("effect") || lower.contains("foley") {
            Self::SoundEffects
        } else {
            Self::Other
        }
    }

    pub fn is_percussive(self) -> bool {
        matches!(self, Self::Drums | Self::Percussion)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppleLoopMetadata {
    pub is_loop: bool,
    pub beat_count: f64,
    pub tempo_bpm: Option<f64>,
    pub time_signature: TimeSignature,
    pub key_signature: Option<KeySignature>,
    pub category: AppleLoopCategory,
    pub descriptors: Vec<String>,
    pub tags: BTreeMap<String, String>,
    pub transient_slices: Vec<SliceMarker>,
}

pub fn parse_caf_info_chunk(payload: &[u8]) -> Result<BTreeMap<String, String>, MetadataError> {
    if payload.len() < 4 {
        return Err(MetadataError::TruncatedData {
            context: "CAF info 数据块",
            needed: 4,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let count = cursor.read_u32_be("CAF info 条目数")?;
    let mut map = BTreeMap::new();
    for _ in 0..count {
        let key = cursor.read_cstr("CAF info 键名")?;
        let val = cursor.read_cstr("CAF info 键值")?;
        map.insert(key.trim().to_ascii_lowercase(), val.trim().to_string());
    }
    Ok(map)
}

pub fn encode_caf_info_chunk(tags: &BTreeMap<String, String>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    for (k, v) in tags {
        out.extend_from_slice(k.as_bytes());
        out.push(0);
        out.extend_from_slice(v.as_bytes());
        out.push(0);
    }
    out
}

pub fn parse_apple_trns_chunk(
    payload: &[u8],
    stream: &AudioStreamInfo,
    tempo_bpm: Option<f64>,
) -> Result<Vec<SliceMarker>, MetadataError> {
    if payload.len() < 8 {
        return Err(MetadataError::TruncatedData {
            context: "Apple Loops trns 数据块",
            needed: 8,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let version = cursor.read_u32_be("trns 版本")?;
    if version != 1 {
        return Err(MetadataError::UnsupportedChunkVersion {
            chunk_id: "trns".to_string(),
            version,
        });
    }
    let count = cursor.read_u32_be("trns 瞬态数量")? as usize;
    let needed = count.saturating_mul(16);
    if cursor.remaining() < needed {
        return Err(MetadataError::TruncatedData {
            context: "Apple Loops trns 瞬态表",
            needed,
            available: cursor.remaining(),
        });
    }
    let mut markers = Vec::with_capacity(count);
    let mut prev: Option<u64> = None;
    for idx in 0..count {
        let offset = cursor.read_u64_be("trns 瞬态帧偏移")?;
        let confidence = cursor.read_f32_be("trns 瞬态置信度")?.clamp(0.0, 1.0);
        let flags = cursor.read_u32_be("trns 瞬态标志")?;
        if offset > stream.total_frames {
            return Err(MetadataError::SliceOutOfBounds {
                index: idx,
                offset,
                total_frames: stream.total_frames,
            });
        }
        if let Some(p) = prev
            && offset < p
        {
            return Err(MetadataError::NonMonotonicSlices {
                index: idx,
                prev_offset: p,
                curr_offset: offset,
            });
        }
        prev = Some(offset);
        let sec = stream.frame_to_sec(offset);
        let beat_position = match tempo_bpm {
            Some(bpm) if bpm > 0.0 => sec * (bpm / 60.0),
            _ => 0.0,
        };
        let slice_kind = if (flags & 0x01) != 0 {
            SliceKind::Downbeat
        } else {
            SliceKind::AppleTransient
        };
        markers.push(SliceMarker {
            index: idx,
            sample_offset: offset,
            end_sample_offset: None,
            confidence,
            beat_position,
            label: format!("瞬态 {}", idx + 1),
            slice_kind,
        });
    }
    fill_slice_end_offsets(&mut markers, stream.total_frames);
    Ok(markers)
}

pub fn encode_apple_trns_chunk(markers: &[SliceMarker]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + markers.len() * 16);
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&(markers.len() as u32).to_be_bytes());
    for m in markers {
        out.extend_from_slice(&m.sample_offset.to_be_bytes());
        out.extend_from_slice(&m.confidence.to_be_bytes());
        let flags: u32 = if m.slice_kind == SliceKind::Downbeat {
            1
        } else {
            0
        };
        out.extend_from_slice(&flags.to_be_bytes());
    }
    out
}

pub fn parse_aiff_mark_chunk(
    payload: &[u8],
    stream: &AudioStreamInfo,
    tempo_bpm: Option<f64>,
) -> Result<Vec<SliceMarker>, MetadataError> {
    if payload.len() < 2 {
        return Err(MetadataError::TruncatedData {
            context: "AIFF MARK 数据块",
            needed: 2,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let count = usize::from(cursor.read_u16_be("MARK 标记数量")?);
    let mut markers = Vec::with_capacity(count);
    for idx in 0..count {
        let _id = cursor.read_u16_be("MARK 标记 ID")?;
        let pos = u64::from(cursor.read_u32_be("MARK 帧位置")?);
        let label = cursor.read_pstring_padded("MARK 标记名称")?;
        if pos > stream.total_frames {
            return Err(MetadataError::SliceOutOfBounds {
                index: idx,
                offset: pos,
                total_frames: stream.total_frames,
            });
        }
        let beat_position = match tempo_bpm {
            Some(bpm) if bpm > 0.0 => stream.frame_to_sec(pos) * (bpm / 60.0),
            _ => 0.0,
        };
        markers.push(SliceMarker {
            index: idx,
            sample_offset: pos,
            end_sample_offset: None,
            confidence: 0.85,
            beat_position,
            label,
            slice_kind: SliceKind::AppleTransient,
        });
    }
    markers.sort_by_key(|m| m.sample_offset);
    for (idx, m) in markers.iter_mut().enumerate() {
        m.index = idx;
    }
    fill_slice_end_offsets(&mut markers, stream.total_frames);
    Ok(markers)
}

pub fn parse_apple_basc_chunk(
    payload: &[u8],
) -> Result<(f64, TimeSignature, Option<KeySignature>, bool), MetadataError> {
    if payload.len() < 12 {
        return Err(MetadataError::TruncatedData {
            context: "Apple Loops basc 数据块",
            needed: 12,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let version = cursor.read_u32_be("basc 版本")?;
    if version != 1 {
        return Err(MetadataError::UnsupportedChunkVersion {
            chunk_id: "basc".to_string(),
            version,
        });
    }
    let num_beats = cursor.read_u32_be("basc 拍数")?;
    let time_sig_num = cursor.read_u16_be("basc 拍号分子")?;
    let time_sig_den = cursor.read_u16_be("basc 拍号分母")?;
    let meter = if time_sig_num == 0 && time_sig_den == 0 {
        TimeSignature::four_four()
    } else {
        TimeSignature::new(time_sig_num, time_sig_den)?
    };
    let mut key_sig = None;
    let mut is_loop = num_beats > 0;
    if cursor.remaining() >= 4 {
        let loop_type = cursor.read_u16_be("basc 循环类型")?;
        let key_type = cursor.read_u16_be("basc 调式类型")?;
        is_loop = loop_type != 1;
        if cursor.remaining() >= 2 {
            let root_midi = cursor.read_u16_be("basc 根音")?;
            let root_u8 = (root_midi & 0x00FF) as u8;
            if root_u8 <= MAX_MIDI_NOTE && key_type != 3 {
                let mode = match key_type {
                    1 => MusicalScaleMode::Minor,
                    2 => MusicalScaleMode::Major,
                    _ => MusicalScaleMode::Unknown,
                };
                if mode != MusicalScaleMode::Unknown {
                    key_sig = Some(KeySignature::new(
                        PitchClass::from_midi(root_u8)?,
                        mode,
                        0.92,
                    ));
                }
            }
        }
    }
    Ok((f64::from(num_beats), meter, key_sig, is_loop))
}

pub fn parse_apple_cate_chunk(
    payload: &[u8],
) -> Result<(AppleLoopCategory, Vec<String>), MetadataError> {
    let text = std::str::from_utf8(payload)
        .map_err(|_| MetadataError::InvalidUtf8Field { field: "cate" })?;
    let parts: Vec<String> = text
        .split(['\0', '\n', ';', ','])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let category = match parts.first() {
        Some(first) => AppleLoopCategory::from_token(first),
        None => AppleLoopCategory::Other,
    };
    Ok((category, parts))
}

pub fn extract_apple_loop_from_tags(
    tags: &BTreeMap<String, String>,
    stream: &AudioStreamInfo,
) -> Result<AppleLoopMetadata, MetadataError> {
    let mut tempo_bpm: Option<f64> = None;
    for key in ["tempo", "bpm", "nominal tempo", "beats per minute"] {
        if let Some(raw) = tags.get(key)
            && let Ok(val) = raw.trim().parse::<f64>()
        {
            if !val.is_finite() || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&val) {
                return Err(MetadataError::InvalidTempo { bpm: val });
            }
            tempo_bpm = Some(val);
            break;
        }
    }
    let mut beat_count = 0.0;
    for key in ["beats", "beat count", "num beats", "approximate beats"] {
        if let Some(raw) = tags.get(key)
            && let Ok(val) = raw.trim().parse::<f64>()
            && val.is_finite()
            && val >= 0.0
        {
            beat_count = val;
            break;
        }
    }
    if tempo_bpm.is_none() && beat_count > 0.0 && stream.duration_sec > EPSILON_F64 {
        let inferred = (beat_count / stream.duration_sec) * 60.0;
        if (MIN_VALID_BPM..=MAX_VALID_BPM).contains(&inferred) {
            tempo_bpm = Some(inferred);
        }
    }
    if beat_count == 0.0
        && let Some(bpm) = tempo_bpm
        && stream.duration_sec > EPSILON_F64
    {
        beat_count = (stream.duration_sec * bpm) / 60.0;
    }

    let time_signature = match tags.get("time signature") {
        Some(raw) => {
            let mut split = raw.split('/');
            let num_opt = split.next().and_then(|s| s.trim().parse::<u16>().ok());
            let den_opt = split.next().and_then(|s| s.trim().parse::<u16>().ok());
            match (num_opt, den_opt) {
                (Some(n), Some(d)) => TimeSignature::new(n, d)?,
                _ => TimeSignature::four_four(),
            }
        }
        None => TimeSignature::four_four(),
    };

    let key_signature = match (
        tags.get("key signature"),
        tags.get("key"),
        tags.get("root note"),
        tags.get("scale"),
    ) {
        (Some(full), _, _, _) => Some(KeySignature::parse_tag(full)?),
        (None, Some(full), _, _) => Some(KeySignature::parse_tag(full)?),
        (None, None, Some(root_raw), Some(scale_raw)) => {
            let combined = format!("{} {}", root_raw.trim(), scale_raw.trim());
            Some(KeySignature::parse_tag(&combined)?)
        }
        (None, None, Some(root_raw), None) => Some(KeySignature::parse_tag(root_raw)?),
        _ => None,
    };

    let category = match tags.get("category").or_else(|| tags.get("instrument")) {
        Some(raw) => AppleLoopCategory::from_token(raw),
        None => AppleLoopCategory::Other,
    };

    let descriptors: Vec<String> = match tags.get("descriptors") {
        Some(raw) => raw
            .split([',', ';'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        None => Vec::new(),
    };

    let is_loop = match tags.get("loop type").or_else(|| tags.get("is loop")) {
        Some(v) => {
            let lower = v.to_ascii_lowercase();
            lower != "one-shot" && lower != "oneshot" && lower != "false" && lower != "0"
        }
        None => beat_count > 0.0 || tempo_bpm.is_some(),
    };

    Ok(AppleLoopMetadata {
        is_loop,
        beat_count,
        tempo_bpm,
        time_signature,
        key_signature,
        category,
        descriptors,
        tags: tags.clone(),
        transient_slices: Vec::new(),
    })
}

pub fn parse_aiff_comm_chunk(payload: &[u8]) -> Result<(u16, u64, u16, u32), MetadataError> {
    if payload.len() < 18 {
        return Err(MetadataError::TruncatedData {
            context: "AIFF COMM 数据块",
            needed: 18,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let channels = cursor.read_u16_be("COMM 声道数")?;
    let total_frames = u64::from(cursor.read_u32_be("COMM 总帧数")?);
    let bit_depth = cursor.read_u16_be("COMM 位深")?;
    let sr_bytes_slice = cursor.read_bytes(10, "COMM 采样率")?;
    let mut sr_bytes = [0u8; 10];
    sr_bytes.copy_from_slice(sr_bytes_slice);
    let sr_f64 = decode_ieee80_extended_be(sr_bytes);
    if !sr_f64.is_finite()
        || sr_f64 < f64::from(MIN_SAMPLE_RATE)
        || sr_f64 > f64::from(MAX_SAMPLE_RATE)
    {
        return Err(MetadataError::InvalidSampleRate {
            sample_rate: sr_f64.max(0.0).min(f64::from(u32::MAX)) as u32,
        });
    }
    let sample_rate = sr_f64.round() as u32;
    Ok((channels, total_frames, bit_depth, sample_rate))
}

pub fn parse_caf_desc_chunk(payload: &[u8]) -> Result<(u32, u16, u16, [u8; 4]), MetadataError> {
    if payload.len() < 32 {
        return Err(MetadataError::TruncatedData {
            context: "CAF desc 数据块",
            needed: 32,
            available: payload.len(),
        });
    }
    let mut cursor = BinaryCursor::new(payload);
    let sr_f64 = cursor.read_f64_be("CAF desc 采样率")?;
    if !sr_f64.is_finite()
        || sr_f64 < f64::from(MIN_SAMPLE_RATE)
        || sr_f64 > f64::from(MAX_SAMPLE_RATE)
    {
        return Err(MetadataError::InvalidSampleRate {
            sample_rate: sr_f64.max(0.0).min(f64::from(u32::MAX)) as u32,
        });
    }
    let format_id = cursor.read_fourcc("CAF desc 格式标识")?;
    let _format_flags = cursor.read_u32_be("CAF desc 格式标志")?;
    let _bytes_per_packet = cursor.read_u32_be("CAF desc 每包字节数")?;
    let _frames_per_packet = cursor.read_u32_be("CAF desc 每包帧数")?;
    let channels_per_frame = cursor.read_u32_be("CAF desc 每帧声道数")?;
    let bits_per_channel = cursor.read_u32_be("CAF desc 位深")?;
    let channels = u16::try_from(channels_per_frame)
        .map_err(|_| MetadataError::InvalidChannelCount { channels: u16::MAX })?;
    let bit_depth =
        u16::try_from(bits_per_channel).map_err(|_| MetadataError::InvalidBitDepth {
            bit_depth: u16::MAX,
        })?;
    Ok((sr_f64.round() as u32, channels, bit_depth, format_id))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rex2Header {
    pub version: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub bars: u16,
    pub beats: u16,
    pub ppq_resolution: u32,
    pub total_frames: u64,
    pub slice_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rex2SliceEntry {
    pub index: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub length_frames: u64,
    pub ppq_position: u32,
    pub beat_position: f64,
    pub pitch_offset_cents: i32,
    pub gain_db: f32,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rex2Metadata {
    pub header: Rex2Header,
    pub slices: Vec<Rex2SliceEntry>,
    pub tags: BTreeMap<String, String>,
}

pub fn parse_rex2_slices(bytes: &[u8]) -> Result<Rex2Metadata, MetadataError> {
    if bytes.len() < 12 || &bytes[0..4] != b"CAT " || &bytes[8..12] != b"REX2" {
        let found = if bytes.len() >= 4 {
            fourcc_to_string([bytes[0], bytes[1], bytes[2], bytes[3]])
        } else {
            String::new()
        };
        return Err(MetadataError::InvalidContainerSignature { found });
    }
    let chunks = walk_form_chunks(bytes)?;
    let mut header_opt: Option<Rex2Header> = None;
    let mut slices: Vec<Rex2SliceEntry> = Vec::new();
    let mut tags: BTreeMap<String, String> = BTreeMap::new();

    for ch in &chunks {
        let payload = &bytes[ch.payload_offset..ch.payload_end];
        match &ch.id {
            b"HEAD" => {
                if payload.len() < 34 {
                    return Err(MetadataError::TruncatedData {
                        context: "REX2 HEAD 数据块",
                        needed: 34,
                        available: payload.len(),
                    });
                }
                let mut cur = BinaryCursor::new(payload);
                let version = cur.read_u16_be("REX2 版本")?;
                if version != 1 && version != 2 {
                    return Err(MetadataError::UnsupportedChunkVersion {
                        chunk_id: "HEAD".to_string(),
                        version: u32::from(version),
                    });
                }
                let channels = cur.read_u16_be("REX2 声道数")?;
                let sample_rate = cur.read_u32_be("REX2 采样率")?;
                let bit_depth = cur.read_u16_be("REX2 位深")?;
                let tempo_milli = cur.read_u32_be("REX2 速度毫 BPM")?;
                let tempo_bpm = f64::from(tempo_milli) / 1000.0;
                if !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&tempo_bpm) {
                    return Err(MetadataError::InvalidTempo { bpm: tempo_bpm });
                }
                let num = cur.read_u16_be("REX2 拍号分子")?;
                let den = cur.read_u16_be("REX2 拍号分母")?;
                let time_signature = TimeSignature::new(num, den)?;
                let bars = cur.read_u16_be("REX2 小节数")?;
                let beats = cur.read_u16_be("REX2 拍数")?;
                let ppq_resolution = cur.read_u32_be("REX2 PPQ 分辨率")?;
                if ppq_resolution != REX2_DEFAULT_PPQ && ppq_resolution != REX2_LEGACY_PPQ {
                    return Err(MetadataError::InvalidPpqResolution {
                        ppq: ppq_resolution,
                    });
                }
                let total_frames = u64::from(cur.read_u32_be("REX2 总帧数")?);
                let slice_count = cur.read_u32_be("REX2 切片数量")?;
                let _ = AudioStreamInfo::new(sample_rate, channels, bit_depth, total_frames)?;
                header_opt = Some(Rex2Header {
                    version,
                    channels,
                    sample_rate,
                    bit_depth,
                    tempo_bpm,
                    time_signature,
                    bars,
                    beats,
                    ppq_resolution,
                    total_frames,
                    slice_count,
                });
            }
            b"SLCE" => {
                let header = match &header_opt {
                    Some(h) => h.clone(),
                    None => {
                        return Err(MetadataError::MissingRequiredChunk {
                            container: "REX2",
                            chunk_id: "HEAD",
                        });
                    }
                };
                if payload.len() < 4 {
                    return Err(MetadataError::TruncatedData {
                        context: "REX2 SLCE 切片计数",
                        needed: 4,
                        available: payload.len(),
                    });
                }
                let mut cur = BinaryCursor::new(payload);
                let count = cur.read_u32_be("REX2 切片计数")? as usize;
                let needed = count.saturating_mul(20);
                if cur.remaining() < needed {
                    return Err(MetadataError::TruncatedData {
                        context: "REX2 SLCE 切片表",
                        needed,
                        available: cur.remaining(),
                    });
                }
                let mut prev_start: Option<u64> = None;
                for idx in 0..count {
                    let start_frame = u64::from(cur.read_u32_be("REX2 切片起始帧")?);
                    let length_frames = u64::from(cur.read_u32_be("REX2 切片帧长度")?);
                    let ppq_position = cur.read_u32_be("REX2 切片 PPQ")?;
                    let pitch_offset_cents = cur.read_i32_be("REX2 切片音高偏移")?;
                    let gain_db = cur.read_f32_be("REX2 切片增益")?;
                    if start_frame > header.total_frames {
                        return Err(MetadataError::SliceOutOfBounds {
                            index: idx,
                            offset: start_frame,
                            total_frames: header.total_frames,
                        });
                    }
                    if let Some(p) = prev_start
                        && start_frame < p
                    {
                        return Err(MetadataError::NonMonotonicSlices {
                            index: idx,
                            prev_offset: p,
                            curr_offset: start_frame,
                        });
                    }
                    prev_start = Some(start_frame);
                    let end_frame = start_frame
                        .saturating_add(length_frames)
                        .min(header.total_frames);
                    let beat_position = f64::from(ppq_position) / f64::from(header.ppq_resolution);
                    let bar_beats = header.time_signature.quarter_beats_per_bar();
                    let is_downbeat =
                        bar_beats > 0.0 && (beat_position % bar_beats).abs() < 1e-3 || idx == 0;
                    slices.push(Rex2SliceEntry {
                        index: idx as u32,
                        start_frame,
                        end_frame,
                        length_frames,
                        ppq_position,
                        beat_position,
                        pitch_offset_cents,
                        gain_db,
                        is_downbeat,
                    });
                }
            }
            b"INFO" => {
                if let Ok(parsed_tags) = parse_caf_info_chunk(payload) {
                    for (k, v) in parsed_tags {
                        tags.insert(k, v);
                    }
                }
            }
            _ => {}
        }
    }

    let header = match header_opt {
        Some(h) => h,
        None => {
            return Err(MetadataError::MissingRequiredChunk {
                container: "REX2",
                chunk_id: "HEAD",
            });
        }
    };

    Ok(Rex2Metadata {
        header,
        slices,
        tags,
    })
}

pub fn encode_rex2_fixture(meta: &Rex2Metadata) -> Vec<u8> {
    let mut head = Vec::with_capacity(34);
    head.extend_from_slice(&meta.header.version.to_be_bytes());
    head.extend_from_slice(&meta.header.channels.to_be_bytes());
    head.extend_from_slice(&meta.header.sample_rate.to_be_bytes());
    head.extend_from_slice(&meta.header.bit_depth.to_be_bytes());
    let tempo_milli = (meta.header.tempo_bpm * 1000.0).round() as u32;
    head.extend_from_slice(&tempo_milli.to_be_bytes());
    head.extend_from_slice(&meta.header.time_signature.numerator.to_be_bytes());
    head.extend_from_slice(&meta.header.time_signature.denominator.to_be_bytes());
    head.extend_from_slice(&meta.header.bars.to_be_bytes());
    head.extend_from_slice(&meta.header.beats.to_be_bytes());
    head.extend_from_slice(&meta.header.ppq_resolution.to_be_bytes());
    head.extend_from_slice(&(meta.header.total_frames as u32).to_be_bytes());
    head.extend_from_slice(&(meta.slices.len() as u32).to_be_bytes());

    let mut slce = Vec::with_capacity(4 + meta.slices.len() * 20);
    slce.extend_from_slice(&(meta.slices.len() as u32).to_be_bytes());
    for s in &meta.slices {
        slce.extend_from_slice(&(s.start_frame as u32).to_be_bytes());
        slce.extend_from_slice(&(s.length_frames as u32).to_be_bytes());
        slce.extend_from_slice(&s.ppq_position.to_be_bytes());
        slce.extend_from_slice(&s.pitch_offset_cents.to_be_bytes());
        slce.extend_from_slice(&s.gain_db.to_be_bytes());
    }

    let info = encode_caf_info_chunk(&meta.tags);

    let mut body = Vec::new();
    body.extend_from_slice(b"REX2");
    append_be_chunk(&mut body, *b"HEAD", &head);
    append_be_chunk(&mut body, *b"SLCE", &slce);
    if !meta.tags.is_empty() {
        append_be_chunk(&mut body, *b"INFO", &info);
    }

    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"CAT ");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn append_be_chunk(dst: &mut Vec<u8>, id: [u8; 4], payload: &[u8]) {
    dst.extend_from_slice(&id);
    dst.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    dst.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        dst.push(0);
    }
}

fn fill_slice_end_offsets(markers: &mut [SliceMarker], total_frames: u64) {
    let len = markers.len();
    for idx in 0..len {
        let next_start = if idx + 1 < len {
            markers[idx + 1].sample_offset
        } else {
            total_frames
        };
        if markers[idx].end_sample_offset.is_none() {
            markers[idx].end_sample_offset = Some(next_start.max(markers[idx].sample_offset));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedClipMetadata {
    pub container: AudioContainerKind,
    pub stream: AudioStreamInfo,
    pub loop_kind: LoopPlaybackKind,
    pub tempo_bpm: Option<f64>,
    pub beat_count: Option<f64>,
    pub time_signature: TimeSignature,
    pub key_signature: Option<KeySignature>,
    pub root_midi_note: Option<u8>,
    pub category: AppleLoopCategory,
    pub slices: Vec<SliceMarker>,
    pub tags: BTreeMap<String, String>,
    pub source_chunks: BTreeSet<String>,
    pub warnings: Vec<String>,
}

pub fn parse_wav_loop_metadata(bytes: &[u8]) -> Result<ParsedClipMetadata, MetadataError> {
    let chunks = walk_riff_chunks(bytes)?;
    let mut fmt_info: Option<(u16, u32, u16, u16)> = None;
    let mut data_size: u64 = 0;
    let mut acid_opt: Option<AcidMetadata> = None;
    let mut strc_payload_opt: Option<&[u8]> = None;
    let mut source_chunks = BTreeSet::new();
    let mut warnings = Vec::new();

    for ch in &chunks {
        source_chunks.insert(ch.id_ascii());
        let payload = &bytes[ch.payload_offset..ch.payload_end];
        match &ch.id {
            b"fmt " => fmt_info = Some(parse_wav_fmt_chunk(payload)?),
            b"data" => data_size = ch.size,
            b"acid" => acid_opt = Some(parse_acid_chunk(payload)?),
            b"strc" => strc_payload_opt = Some(payload),
            _ => {}
        }
    }

    let (channels, sample_rate, bit_depth, _fmt_tag) = match fmt_info {
        Some(v) => v,
        None => {
            return Err(MetadataError::MissingRequiredChunk {
                container: "WAV",
                chunk_id: "fmt ",
            });
        }
    };
    let bytes_per_frame = u64::from(bit_depth.div_ceil(8)).saturating_mul(u64::from(channels));
    let total_frames = if bytes_per_frame > 0 {
        data_size / bytes_per_frame
    } else {
        0
    };
    let stream = AudioStreamInfo::new(sample_rate, channels, bit_depth, total_frames)?;

    let mut tempo_bpm = None;
    let mut beat_count = None;
    let mut time_signature = TimeSignature::four_four();
    let mut root_midi_note = None;
    let mut key_signature = None;
    let mut loop_kind = LoopPlaybackKind::OneShot;

    if let Some(acid) = acid_opt {
        loop_kind = acid.flags.playback_kind();
        time_signature = acid.meter;
        if acid.num_beats > 0 {
            beat_count = Some(f64::from(acid.num_beats));
        }
        let acid_bpm = f64::from(acid.tempo_bpm);
        if (MIN_VALID_BPM..=MAX_VALID_BPM).contains(&acid_bpm) {
            tempo_bpm = Some(acid_bpm);
        }
        if let Some(pc) = acid.root_pitch_class {
            root_midi_note = Some(acid.root_note);
            key_signature = Some(KeySignature::new(pc, MusicalScaleMode::Major, 0.72));
        }
    }

    let mut slices = Vec::new();
    if let Some(strc_payload) = strc_payload_opt {
        let strc = parse_strc_chunk(strc_payload, &stream)?;
        if tempo_bpm.is_none() {
            tempo_bpm = strc.header.tempo_bpm_hint;
        }
        for (idx, s) in strc.slices.iter().enumerate() {
            let beat_position = match tempo_bpm {
                Some(bpm) if bpm > 0.0 => stream.frame_to_sec(s.sample_offset) * (bpm / 60.0),
                _ => 0.0,
            };
            slices.push(SliceMarker {
                index: idx,
                sample_offset: s.sample_offset,
                end_sample_offset: Some(
                    s.sample_offset
                        .saturating_add(s.length_samples)
                        .min(stream.total_frames),
                ),
                confidence: s.confidence,
                beat_position,
                label: format!("ACID 切片 {}", s.id),
                slice_kind: SliceKind::AcidMarker,
            });
        }
        if !slices.is_empty() && loop_kind == LoopPlaybackKind::OneShot {
            loop_kind = LoopPlaybackKind::TempoLocked;
        }
    }

    if tempo_bpm.is_none() {
        warnings.push("WAV 文件未包含有效速度元数据".to_string());
    }

    Ok(ParsedClipMetadata {
        container: AudioContainerKind::Wav,
        stream,
        loop_kind,
        tempo_bpm,
        beat_count,
        time_signature,
        key_signature,
        root_midi_note,
        category: AppleLoopCategory::Other,
        slices,
        tags: BTreeMap::new(),
        source_chunks,
        warnings,
    })
}

pub fn parse_aiff_apple_loop_metadata(bytes: &[u8]) -> Result<ParsedClipMetadata, MetadataError> {
    let container = detect_container_kind(bytes)?;
    let chunks = walk_form_chunks(bytes)?;
    let mut comm_info: Option<(u16, u64, u16, u32)> = None;
    let mut tags = BTreeMap::new();
    let mut basc_opt = None;
    let mut cate_opt = None;
    let mut mark_payload = None;
    let mut trns_payload = None;
    let mut source_chunks = BTreeSet::new();

    for ch in &chunks {
        source_chunks.insert(ch.id_ascii());
        let payload = &bytes[ch.payload_offset..ch.payload_end];
        match &ch.id {
            b"COMM" => comm_info = Some(parse_aiff_comm_chunk(payload)?),
            b"basc" => basc_opt = Some(parse_apple_basc_chunk(payload)?),
            b"cate" => cate_opt = Some(parse_apple_cate_chunk(payload)?),
            b"INFO" | b"info" => {
                let parsed = parse_caf_info_chunk(payload)?;
                for (k, v) in parsed {
                    tags.insert(k, v);
                }
            }
            b"MARK" => mark_payload = Some(payload),
            b"trns" => trns_payload = Some(payload),
            _ => {}
        }
    }

    let (channels, total_frames, bit_depth, sample_rate) = match comm_info {
        Some(v) => v,
        None => {
            return Err(MetadataError::MissingRequiredChunk {
                container: "AIFF",
                chunk_id: "COMM",
            });
        }
    };
    let stream = AudioStreamInfo::new(sample_rate, channels, bit_depth, total_frames)?;
    let mut apple = extract_apple_loop_from_tags(&tags, &stream)?;
    if let Some((beats, meter, key_opt, is_loop)) = basc_opt {
        if apple.beat_count == 0.0 && beats > 0.0 {
            apple.beat_count = beats;
            if apple.tempo_bpm.is_none() && stream.duration_sec > EPSILON_F64 {
                let inferred = (beats / stream.duration_sec) * 60.0;
                if (MIN_VALID_BPM..=MAX_VALID_BPM).contains(&inferred) {
                    apple.tempo_bpm = Some(inferred);
                }
            }
        }
        apple.time_signature = meter;
        if apple.key_signature.is_none() {
            apple.key_signature = key_opt;
        }
        apple.is_loop = is_loop;
    }
    if let Some((cat, desc)) = cate_opt {
        apple.category = cat;
        if apple.descriptors.is_empty() {
            apple.descriptors = desc;
        }
    }
    let mut slices = if let Some(tp) = trns_payload {
        parse_apple_trns_chunk(tp, &stream, apple.tempo_bpm)?
    } else if let Some(mp) = mark_payload {
        parse_aiff_mark_chunk(mp, &stream, apple.tempo_bpm)?
    } else {
        Vec::new()
    };
    fill_slice_end_offsets(&mut slices, stream.total_frames);

    let mut warnings = Vec::new();
    if apple.key_signature.is_none() {
        warnings.push("Apple Loops 元数据缺少调性标签".to_string());
    }

    Ok(ParsedClipMetadata {
        container,
        stream,
        loop_kind: if apple.is_loop {
            LoopPlaybackKind::Loop
        } else {
            LoopPlaybackKind::OneShot
        },
        tempo_bpm: apple.tempo_bpm,
        beat_count: if apple.beat_count > 0.0 {
            Some(apple.beat_count)
        } else {
            None
        },
        time_signature: apple.time_signature,
        key_signature: apple.key_signature,
        root_midi_note: None,
        category: apple.category,
        slices,
        tags: apple.tags,
        source_chunks,
        warnings,
    })
}

pub fn parse_caf_apple_loop_metadata(bytes: &[u8]) -> Result<ParsedClipMetadata, MetadataError> {
    let chunks = walk_caf_chunks(bytes)?;
    let mut desc_info: Option<(u32, u16, u16, [u8; 4])> = None;
    let mut data_size: u64 = 0;
    let mut tags = BTreeMap::new();
    let mut trns_payload = None;
    let mut cate_opt = None;
    let mut source_chunks = BTreeSet::new();

    for ch in &chunks {
        source_chunks.insert(ch.id_ascii());
        let payload = &bytes[ch.payload_offset..ch.payload_end];
        match &ch.id {
            b"desc" => desc_info = Some(parse_caf_desc_chunk(payload)?),
            b"data" => data_size = ch.size.saturating_sub(4),
            b"info" => {
                let parsed = parse_caf_info_chunk(payload)?;
                for (k, v) in parsed {
                    tags.insert(k, v);
                }
            }
            b"trns" => trns_payload = Some(payload),
            b"cate" => cate_opt = Some(parse_apple_cate_chunk(payload)?),
            _ => {}
        }
    }

    let (sample_rate, channels, bit_depth, _fmt_id) = match desc_info {
        Some(v) => v,
        None => {
            return Err(MetadataError::MissingRequiredChunk {
                container: "CAF",
                chunk_id: "desc",
            });
        }
    };
    let bytes_per_frame = u64::from(bit_depth.div_ceil(8)).saturating_mul(u64::from(channels));
    let total_frames = if bytes_per_frame > 0 {
        data_size / bytes_per_frame
    } else {
        0
    };
    let stream = AudioStreamInfo::new(sample_rate, channels, bit_depth, total_frames)?;
    let mut apple = extract_apple_loop_from_tags(&tags, &stream)?;
    if let Some((cat, desc)) = cate_opt {
        apple.category = cat;
        if apple.descriptors.is_empty() {
            apple.descriptors = desc;
        }
    }
    let slices = match trns_payload {
        Some(tp) => parse_apple_trns_chunk(tp, &stream, apple.tempo_bpm)?,
        None => Vec::new(),
    };
    let mut warnings = Vec::new();
    if apple.tempo_bpm.is_none() {
        warnings.push("CAF Apple Loops 未包含速度信息".to_string());
    }

    Ok(ParsedClipMetadata {
        container: AudioContainerKind::Caf,
        stream,
        loop_kind: if apple.is_loop {
            LoopPlaybackKind::Loop
        } else {
            LoopPlaybackKind::OneShot
        },
        tempo_bpm: apple.tempo_bpm,
        beat_count: if apple.beat_count > 0.0 {
            Some(apple.beat_count)
        } else {
            None
        },
        time_signature: apple.time_signature,
        key_signature: apple.key_signature,
        root_midi_note: None,
        category: apple.category,
        slices,
        tags: apple.tags,
        source_chunks,
        warnings,
    })
}

pub fn parse_rex2_metadata(bytes: &[u8]) -> Result<ParsedClipMetadata, MetadataError> {
    let rex = parse_rex2_slices(bytes)?;
    let stream = AudioStreamInfo::new(
        rex.header.sample_rate,
        rex.header.channels,
        rex.header.bit_depth,
        rex.header.total_frames,
    )?;
    let mut slices = Vec::with_capacity(rex.slices.len());
    for s in &rex.slices {
        slices.push(SliceMarker {
            index: s.index as usize,
            sample_offset: s.start_frame,
            end_sample_offset: Some(s.end_frame),
            confidence: 0.96,
            beat_position: s.beat_position,
            label: format!("REX 切片 {}", s.index + 1),
            slice_kind: if s.is_downbeat {
                SliceKind::Downbeat
            } else {
                SliceKind::RexSlice
            },
        });
    }
    let key_signature = match rex.tags.get("key") {
        Some(raw) => KeySignature::parse_tag(raw).ok(),
        None => None,
    };
    let mut source_chunks = BTreeSet::new();
    source_chunks.insert("HEAD".to_string());
    if !rex.slices.is_empty() {
        source_chunks.insert("SLCE".to_string());
    }
    if !rex.tags.is_empty() {
        source_chunks.insert("INFO".to_string());
    }
    let category = match rex.tags.get("category") {
        Some(raw) => AppleLoopCategory::from_token(raw),
        None => AppleLoopCategory::Drums,
    };
    Ok(ParsedClipMetadata {
        container: AudioContainerKind::Rex2,
        stream,
        loop_kind: LoopPlaybackKind::TempoLocked,
        tempo_bpm: Some(rex.header.tempo_bpm),
        beat_count: Some(f64::from(rex.header.beats)),
        time_signature: rex.header.time_signature,
        key_signature,
        root_midi_note: None,
        category,
        slices,
        tags: rex.tags,
        source_chunks,
        warnings: Vec::new(),
    })
}

pub fn parse_audio_clip_metadata(bytes: &[u8]) -> Result<ParsedClipMetadata, MetadataError> {
    match detect_container_kind(bytes)? {
        AudioContainerKind::Wav => parse_wav_loop_metadata(bytes),
        AudioContainerKind::Aiff | AudioContainerKind::Aifc => {
            parse_aiff_apple_loop_metadata(bytes)
        }
        AudioContainerKind::Caf => parse_caf_apple_loop_metadata(bytes),
        AudioContainerKind::Rex2 => parse_rex2_metadata(bytes),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataQualityReport {
    pub has_tempo: bool,
    pub has_key: bool,
    pub has_slices: bool,
    pub slice_count: usize,
    pub slice_density_per_beat: f64,
    pub is_monotonic_slices: bool,
    pub readiness_score: f64,
    pub issues: Vec<String>,
}

pub fn build_quality_report(meta: &ParsedClipMetadata) -> MetadataQualityReport {
    let has_tempo = meta.tempo_bpm.is_some();
    let has_key = meta.key_signature.is_some();
    let has_slices = !meta.slices.is_empty();
    let is_monotonic_slices = meta
        .slices
        .windows(2)
        .all(|w| w[1].sample_offset >= w[0].sample_offset);
    let beats = match meta.beat_count {
        Some(b) if b > 0.0 => b,
        _ => match meta.tempo_bpm {
            Some(bpm) if bpm > 0.0 => (meta.stream.duration_sec * bpm) / 60.0,
            _ => 0.0,
        },
    };
    let slice_density_per_beat = if beats > EPSILON_F64 {
        meta.slices.len() as f64 / beats
    } else {
        0.0
    };
    let mut issues = meta.warnings.clone();
    if !is_monotonic_slices {
        issues.push("切片偏移未按单调递增排列".to_string());
    }
    let mut score = 0.0;
    if has_tempo {
        score += 0.4;
    }
    if has_key {
        score += 0.25;
    }
    if has_slices {
        score += 0.25;
    }
    if is_monotonic_slices {
        score += 0.1;
    }
    MetadataQualityReport {
        has_tempo,
        has_key,
        has_slices,
        slice_count: meta.slices.len(),
        slice_density_per_beat,
        is_monotonic_slices,
        readiness_score: score,
        issues,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchAlgorithm {
    None,
    TapeRepitch,
    TransientSlice,
    PhaseVocoder,
    ElastiquePro,
    FormantPreserving,
}

impl StretchAlgorithm {
    pub fn zh_name(self) -> &'static str {
        match self {
            Self::None => "无需拉伸",
            Self::TapeRepitch => "磁带变调变速",
            Self::TransientSlice => "瞬态切片重排",
            Self::PhaseVocoder => "相位声码器",
            Self::ElastiquePro => "高质量弹性拉伸",
            Self::FormantPreserving => "共振峰保护移调",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMatchPolicy {
    pub allow_half_double_time: bool,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub snap_to_bar_grid: bool,
    pub prefer_slice_mode_for_drums: bool,
    pub pitch_preserve: bool,
    pub max_semitone_shift: i8,
}

impl TempoMatchPolicy {
    pub fn default_daw() -> Self {
        Self {
            allow_half_double_time: true,
            min_stretch_ratio: 0.5,
            max_stretch_ratio: 2.0,
            snap_to_bar_grid: true,
            prefer_slice_mode_for_drums: true,
            pitch_preserve: true,
            max_semitone_shift: 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectContext {
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub key_signature: Option<KeySignature>,
    pub sample_rate: u32,
    pub drop_position_beats: f64,
}

impl ProjectContext {
    pub fn new(
        tempo_bpm: f64,
        time_signature: TimeSignature,
        key_signature: Option<KeySignature>,
        sample_rate: u32,
        drop_position_beats: f64,
    ) -> Result<Self, MetadataError> {
        if !tempo_bpm.is_finite() || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&tempo_bpm) {
            return Err(MetadataError::InvalidTempo { bpm: tempo_bpm });
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(MetadataError::InvalidSampleRate { sample_rate });
        }
        Ok(Self {
            tempo_bpm,
            time_signature,
            key_signature,
            sample_rate,
            drop_position_beats: drop_position_beats.max(0.0),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMatchPlan {
    pub source_bpm: f64,
    pub effective_source_bpm: f64,
    pub target_bpm: f64,
    pub half_time_applied: bool,
    pub double_time_applied: bool,
    pub tempo_ratio: f64,
    pub stretch_factor: f64,
    pub playback_rate: f64,
    pub projected_duration_sec: f64,
    pub projected_beats: f64,
    pub projected_bars: f64,
    pub grid_snap_delta_beats: f64,
    pub algorithm: StretchAlgorithm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchTransposePlan {
    pub source_key: KeySignature,
    pub target_key: KeySignature,
    pub semitone_shift: i8,
    pub cents_shift: f64,
    pub pitch_ratio: f64,
    pub octave_wrapped: bool,
    pub requires_formant_preserve: bool,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemappedSlice {
    pub index: usize,
    pub original_sample_offset: u64,
    pub project_beat_offset: f64,
    pub project_time_sec: f64,
    pub duration_sec: f64,
    pub slice_kind: SliceKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipDropPlacementPlan {
    pub tempo_plan: TempoMatchPlan,
    pub pitch_plan: Option<PitchTransposePlan>,
    pub remapped_slices: Vec<RemappedSlice>,
    pub warnings: Vec<String>,
}

pub fn choose_stretch_algorithm(
    meta: &ParsedClipMetadata,
    stretch_factor: f64,
    semitone_shift: i8,
    policy: &TempoMatchPolicy,
) -> StretchAlgorithm {
    if (stretch_factor - 1.0).abs() < 1e-4 && semitone_shift == 0 {
        return StretchAlgorithm::None;
    }
    if !policy.pitch_preserve {
        return StretchAlgorithm::TapeRepitch;
    }
    if meta.category == AppleLoopCategory::Vocals && semitone_shift != 0 {
        return StretchAlgorithm::FormantPreserving;
    }
    if policy.prefer_slice_mode_for_drums
        && (meta.category.is_percussive() || meta.container == AudioContainerKind::Rex2)
        && !meta.slices.is_empty()
    {
        return StretchAlgorithm::TransientSlice;
    }
    if (stretch_factor - 1.0).abs() > 0.15 {
        StretchAlgorithm::ElastiquePro
    } else {
        StretchAlgorithm::PhaseVocoder
    }
}

pub fn compute_auto_tempo_match(
    meta: &ParsedClipMetadata,
    project: &ProjectContext,
    policy: &TempoMatchPolicy,
) -> Result<TempoMatchPlan, MetadataError> {
    if !project.tempo_bpm.is_finite()
        || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&project.tempo_bpm)
    {
        return Err(MetadataError::InvalidTempo {
            bpm: project.tempo_bpm,
        });
    }
    let source_bpm = match meta.tempo_bpm {
        Some(v) if v.is_finite() && (MIN_VALID_BPM..=MAX_VALID_BPM).contains(&v) => v,
        _ => {
            return Err(MetadataError::InvalidTempo { bpm: 0.0 });
        }
    };

    let mut effective_source = source_bpm;
    let mut half_time_applied = false;
    let mut double_time_applied = false;

    if policy.allow_half_double_time {
        let base_ratio = project.tempo_bpm / source_bpm;
        if base_ratio >= 1.65 {
            effective_source = source_bpm * 2.0;
            double_time_applied = true;
        } else if base_ratio <= 0.62 {
            effective_source = source_bpm * 0.5;
            half_time_applied = true;
        }
    }

    let tempo_ratio = project.tempo_bpm / effective_source;
    let stretch_factor = effective_source / project.tempo_bpm;
    let min_allowed = policy.min_stretch_ratio.max(MIN_STRETCH_HARD);
    let max_allowed = policy.max_stretch_ratio.min(MAX_STRETCH_HARD);
    if stretch_factor < min_allowed || stretch_factor > max_allowed {
        return Err(MetadataError::InvalidStretchRatio {
            ratio: stretch_factor,
            min_ratio: min_allowed,
            max_ratio: max_allowed,
        });
    }

    let projected_duration_sec = meta.stream.duration_sec * stretch_factor;
    let projected_beats = (projected_duration_sec * project.tempo_bpm) / 60.0;
    let bar_beats = project.time_signature.quarter_beats_per_bar();
    let projected_bars = if bar_beats > 0.0 {
        projected_beats / bar_beats
    } else {
        0.0
    };
    let grid_snap_delta_beats = if policy.snap_to_bar_grid && bar_beats > 0.0 {
        let snapped = (project.drop_position_beats / bar_beats).round() * bar_beats;
        snapped - project.drop_position_beats
    } else {
        0.0
    };

    let algorithm = choose_stretch_algorithm(meta, stretch_factor, 0, policy);

    Ok(TempoMatchPlan {
        source_bpm,
        effective_source_bpm: effective_source,
        target_bpm: project.tempo_bpm,
        half_time_applied,
        double_time_applied,
        tempo_ratio,
        stretch_factor,
        playback_rate: tempo_ratio,
        projected_duration_sec,
        projected_beats,
        projected_bars,
        grid_snap_delta_beats,
        algorithm,
    })
}

pub fn compute_pitch_transposition(
    meta: &ParsedClipMetadata,
    project: &ProjectContext,
    policy: &TempoMatchPolicy,
) -> Result<Option<PitchTransposePlan>, MetadataError> {
    let (source_key, target_key) = match (&meta.key_signature, &project.key_signature) {
        (Some(src), Some(dst)) => (src.clone(), dst.clone()),
        _ => return Ok(None),
    };
    if meta.category.is_percussive() {
        return Ok(None);
    }
    let semitone_shift = source_key.shortest_semitone_delta(&target_key);
    if semitone_shift.abs() > policy.max_semitone_shift {
        return Err(MetadataError::InvalidSemitoneShift {
            shift: semitone_shift,
            limit: policy.max_semitone_shift,
        });
    }
    let raw_diff =
        i16::from(target_key.root.to_semitone()) - i16::from(source_key.root.to_semitone());
    let octave_wrapped = raw_diff.abs() > 6;
    let cents_shift = f64::from(semitone_shift) * 100.0;
    let pitch_ratio = 2.0_f64.powf(f64::from(semitone_shift) / 12.0);
    let requires_formant_preserve =
        meta.category == AppleLoopCategory::Vocals && semitone_shift.abs() >= 2;
    let description_zh = if semitone_shift == 0 {
        format!("与工程调性 {} 完全匹配，无需移调", target_key.zh_label())
    } else if semitone_shift > 0 {
        format!(
            "从 {} 上移 +{} 半音至 {}",
            source_key.zh_label(),
            semitone_shift,
            target_key.zh_label()
        )
    } else {
        format!(
            "从 {} 下移 {} 半音至 {}",
            source_key.zh_label(),
            semitone_shift,
            target_key.zh_label()
        )
    };

    Ok(Some(PitchTransposePlan {
        source_key,
        target_key,
        semitone_shift,
        cents_shift,
        pitch_ratio,
        octave_wrapped,
        requires_formant_preserve,
        description_zh,
    }))
}

pub fn compute_slice_remap(
    slices: &[SliceMarker],
    stream: &AudioStreamInfo,
    tempo_plan: &TempoMatchPlan,
    drop_beats: f64,
) -> Vec<RemappedSlice> {
    let mut out = Vec::with_capacity(slices.len());
    for (idx, s) in slices.iter().enumerate() {
        let orig_sec = stream.frame_to_sec(s.sample_offset);
        let mapped_sec = orig_sec * tempo_plan.stretch_factor;
        let beat_offset = (mapped_sec * tempo_plan.target_bpm) / 60.0;
        let end_frame = match s.end_sample_offset {
            Some(e) => e,
            None if idx + 1 < slices.len() => slices[idx + 1].sample_offset,
            None => stream.total_frames,
        };
        let dur_frames = end_frame.saturating_sub(s.sample_offset);
        let mapped_dur_sec = stream.frame_to_sec(dur_frames) * tempo_plan.stretch_factor;
        out.push(RemappedSlice {
            index: s.index,
            original_sample_offset: s.sample_offset,
            project_beat_offset: drop_beats + tempo_plan.grid_snap_delta_beats + beat_offset,
            project_time_sec: mapped_sec,
            duration_sec: mapped_dur_sec,
            slice_kind: s.slice_kind,
        });
    }
    out
}

pub fn compute_drop_placement_plan(
    meta: &ParsedClipMetadata,
    project: &ProjectContext,
    policy: &TempoMatchPolicy,
) -> Result<ClipDropPlacementPlan, MetadataError> {
    let mut tempo_plan = compute_auto_tempo_match(meta, project, policy)?;
    let pitch_plan = compute_pitch_transposition(meta, project, policy)?;
    let shift = match &pitch_plan {
        Some(p) => p.semitone_shift,
        None => 0,
    };
    tempo_plan.algorithm = choose_stretch_algorithm(meta, tempo_plan.stretch_factor, shift, policy);
    let remapped_slices = compute_slice_remap(
        &meta.slices,
        &meta.stream,
        &tempo_plan,
        project.drop_position_beats,
    );
    let mut warnings = meta.warnings.clone();
    if tempo_plan.half_time_applied {
        warnings.push("已自动启用半速适配以控制拉伸伪影".to_string());
    }
    if tempo_plan.double_time_applied {
        warnings.push("已自动启用倍速适配以控制拉伸伪影".to_string());
    }
    if (tempo_plan.stretch_factor - 1.0).abs() > 0.35 && meta.slices.is_empty() {
        warnings.push("拉伸幅度较大且无瞬态切片信息，建议人工核验相位".to_string());
    }
    if meta.stream.sample_rate != project.sample_rate {
        warnings.push(format!(
            "素材采样率 {} Hz 与工程采样率 {} Hz 不一致，需重采样",
            meta.stream.sample_rate, project.sample_rate
        ));
    }
    Ok(ClipDropPlacementPlan {
        tempo_plan,
        pitch_plan,
        remapped_slices,
        warnings,
    })
}

pub fn audit_drop_plan_constraints(
    plan: &ClipDropPlacementPlan,
    policy: &TempoMatchPolicy,
) -> Vec<String> {
    let mut findings = Vec::new();
    let sf = plan.tempo_plan.stretch_factor;
    if sf < policy.min_stretch_ratio || sf > policy.max_stretch_ratio {
        findings.push(format!(
            "拉伸比例 {:.3} 超出策略区间 [{:.3}, {:.3}]",
            sf, policy.min_stretch_ratio, policy.max_stretch_ratio
        ));
    }
    if let Some(pp) = &plan.pitch_plan
        && pp.semitone_shift.abs() > policy.max_semitone_shift
    {
        findings.push(format!(
            "移调量 {} 半音超出上限 ±{}",
            pp.semitone_shift, policy.max_semitone_shift
        ));
    }
    for w in plan.remapped_slices.windows(2) {
        if w[1].project_beat_offset + EPSILON_F64 < w[0].project_beat_offset {
            findings.push(format!("重映射切片 #{} 拍位早于前一节点", w[1].index));
        }
    }
    findings
}

pub fn build_batch_drop_plans(
    clips: &[&ParsedClipMetadata],
    project: &ProjectContext,
    policy: &TempoMatchPolicy,
) -> Result<Vec<ClipDropPlacementPlan>, MetadataError> {
    let mut out = Vec::with_capacity(clips.len());
    for clip in clips {
        out.push(compute_drop_placement_plan(clip, project, policy)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
