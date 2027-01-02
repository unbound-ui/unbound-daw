use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const PITCH_BEND_MAX: u16 = 16383;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_HALF_SPAN: f64 = 8192.0;
const PITCH_BEND_POS_SPAN: f64 = 8191.0;

#[derive(Debug, Clone, PartialEq)]
pub enum TuningMapError {
    EmptyScalaFile,
    MissingScalaDescription,
    MissingScalaNoteCount,
    InvalidScalaNoteCount {
        raw: String,
    },
    ScalaEntryCountMismatch {
        required: usize,
        actual: usize,
    },
    InvalidScalaRatio {
        raw: String,
    },
    InvalidScalaCents {
        raw: String,
    },
    NonPositiveScalaPitch {
        raw: String,
    },
    InvalidKbmLine {
        line_index: usize,
        raw: String,
    },
    InvalidKbmRange {
        first_note: u8,
        last_note: u8,
    },
    InvalidKbmReferenceFreq {
        hz: f64,
    },
    InvalidKbmMapEntry {
        entry_index: usize,
        raw: String,
    },
    KbmEntryCountMismatch {
        required: usize,
        actual: usize,
    },
    MidiNoteOutOfRange {
        note: u8,
    },
    UnmappedMidiKey {
        note: u8,
    },
    PitchOutOfFiniteRange {
        note: u8,
    },
    InvalidMpePitchBendRange {
        semitones: f64,
    },
    InvalidMpeMemberChannels,
    MpePitchBendExceeded {
        semitone_offset: f64,
        max_range: f64,
    },
    MpeNoFreeChannel {
        note: u8,
    },
    MpeNoteNotActive {
        note: u8,
    },
    MpeChannelNotActive {
        channel: u8,
    },
}

impl fmt::Display for TuningMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScalaFile => write!(f, "Scala 律制文件为空"),
            Self::MissingScalaDescription => write!(f, "Scala 律制文件缺少描述行"),
            Self::MissingScalaNoteCount => write!(f, "Scala 律制文件缺少音程数量行"),
            Self::InvalidScalaNoteCount { raw } => {
                write!(f, "Scala 音程数量无效：{raw}")
            }
            Self::ScalaEntryCountMismatch { required, actual } => {
                write!(
                    f,
                    "Scala 音程条目数量不匹配：期望 {required}，实际 {actual}"
                )
            }
            Self::InvalidScalaRatio { raw } => {
                write!(f, "Scala 纯律比值格式无效：{raw}")
            }
            Self::InvalidScalaCents { raw } => {
                write!(f, "Scala 音分格式无效：{raw}")
            }
            Self::NonPositiveScalaPitch { raw } => {
                write!(f, "Scala 音高条目必须为正数：{raw}")
            }
            Self::InvalidKbmLine { line_index, raw } => {
                write!(f, "KBM 映射文件第 {line_index} 项无效：{raw}")
            }
            Self::InvalidKbmRange {
                first_note,
                last_note,
            } => {
                write!(
                    f,
                    "KBM 键位范围无效：起始键 {first_note} 大于结束键 {last_note}"
                )
            }
            Self::InvalidKbmReferenceFreq { hz } => {
                write!(f, "KBM 参考频率无效：{hz} Hz")
            }
            Self::InvalidKbmMapEntry { entry_index, raw } => {
                write!(f, "KBM 映射表第 {entry_index} 项无效：{raw}")
            }
            Self::KbmEntryCountMismatch { required, actual } => {
                write!(
                    f,
                    "KBM 映射表条目数量不匹配：期望 {required}，实际 {actual}"
                )
            }
            Self::MidiNoteOutOfRange { note } => {
                write!(f, "MIDI 键号超出 0..=127 范围：{note}")
            }
            Self::UnmappedMidiKey { note } => {
                write!(f, "MIDI 键号 {note} 未映射或为空键")
            }
            Self::PitchOutOfFiniteRange { note } => {
                write!(f, "MIDI 键号 {note} 计算出的频率非有限值")
            }
            Self::InvalidMpePitchBendRange { semitones } => {
                write!(f, "MPE 弯音范围无效：{semitones} 半音")
            }
            Self::InvalidMpeMemberChannels => {
                write!(f, "MPE 成员通道集合无效，必须包含 1..=15 内的非空通道")
            }
            Self::MpePitchBendExceeded {
                semitone_offset,
                max_range,
            } => {
                write!(
                    f,
                    "MPE 弯音偏差 {semitone_offset:.4} 半音超出允许范围 ±{max_range:.4} 半音"
                )
            }
            Self::MpeNoFreeChannel { note } => {
                write!(f, "MPE 无可用空闲通道用于分配 MIDI 键号 {note}")
            }
            Self::MpeNoteNotActive { note } => {
                write!(f, "MPE 回收失败：MIDI 键号 {note} 当前未激活")
            }
            Self::MpeChannelNotActive { channel } => {
                write!(f, "MPE 回收失败：通道 {channel} 当前未占用")
            }
        }
    }
}

impl Error for TuningMapError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScalaPitch {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl ScalaPitch {
    pub fn cents(&self) -> f64 {
        match *self {
            Self::Cents(value) => value,
            Self::Ratio {
                numerator,
                denominator,
            } => 1200.0 * ((numerator as f64) / (denominator as f64)).log2(),
        }
    }

    pub fn ratio(&self) -> f64 {
        match *self {
            Self::Cents(value) => (2.0_f64).powf(value / 1200.0),
            Self::Ratio {
                numerator,
                denominator,
            } => (numerator as f64) / (denominator as f64),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScalaScale {
    pub description: String,
    pub degrees: Vec<ScalaPitch>,
}

impl ScalaScale {
    pub fn parse_scl(input: &str) -> Result<Self, TuningMapError> {
        let mut lines = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with('!'));

        let description = lines
            .next()
            .ok_or(TuningMapError::EmptyScalaFile)?
            .to_string();

        let count_line = lines.next().ok_or(TuningMapError::MissingScalaNoteCount)?;
        let count_token = count_line
            .split_whitespace()
            .next()
            .ok_or(TuningMapError::MissingScalaNoteCount)?;
        let required_count =
            count_token
                .parse::<usize>()
                .map_err(|_| TuningMapError::InvalidScalaNoteCount {
                    raw: count_token.to_string(),
                })?;

        if required_count == 0 {
            return Err(TuningMapError::InvalidScalaNoteCount {
                raw: count_token.to_string(),
            });
        }

        let mut degrees = Vec::with_capacity(required_count);
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let token = match line.split_whitespace().next() {
                Some(t) => t,
                None => continue,
            };
            let pitch = parse_scala_pitch(token)?;
            degrees.push(pitch);
        }

        if degrees.len() != required_count {
            return Err(TuningMapError::ScalaEntryCountMismatch {
                required: required_count,
                actual: degrees.len(),
            });
        }

        Ok(Self {
            description,
            degrees,
        })
    }

    pub fn degree_count(&self) -> usize {
        self.degrees.len()
    }

    pub fn period_cents(&self) -> f64 {
        match self.degrees.last() {
            Some(last) => last.cents(),
            None => 1200.0,
        }
    }

    pub fn degree_cents(&self, index: usize) -> Option<f64> {
        if index == 0 {
            return Some(0.0);
        }
        self.degrees.get(index - 1).map(ScalaPitch::cents)
    }
}

fn parse_scala_pitch(token: &str) -> Result<ScalaPitch, TuningMapError> {
    if token.contains('.') {
        let value = token
            .parse::<f64>()
            .map_err(|_| TuningMapError::InvalidScalaCents {
                raw: token.to_string(),
            })?;
        if !value.is_finite() || value <= 0.0 {
            return Err(TuningMapError::NonPositiveScalaPitch {
                raw: token.to_string(),
            });
        }
        return Ok(ScalaPitch::Cents(value));
    }

    if let Some((num_str, den_str)) = token.split_once('/') {
        if den_str.contains('/') {
            return Err(TuningMapError::InvalidScalaRatio {
                raw: token.to_string(),
            });
        }
        let numerator = num_str
            .parse::<u64>()
            .map_err(|_| TuningMapError::InvalidScalaRatio {
                raw: token.to_string(),
            })?;
        let denominator =
            den_str
                .parse::<u64>()
                .map_err(|_| TuningMapError::InvalidScalaRatio {
                    raw: token.to_string(),
                })?;
        if numerator == 0 || denominator == 0 {
            return Err(TuningMapError::NonPositiveScalaPitch {
                raw: token.to_string(),
            });
        }
        return Ok(ScalaPitch::Ratio {
            numerator,
            denominator,
        });
    }

    let numerator = token
        .parse::<u64>()
        .map_err(|_| TuningMapError::InvalidScalaRatio {
            raw: token.to_string(),
        })?;
    if numerator == 0 {
        return Err(TuningMapError::NonPositiveScalaPitch {
            raw: token.to_string(),
        });
    }
    Ok(ScalaPitch::Ratio {
        numerator,
        denominator: 1,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KbmMappingEntry {
    Degree(i32),
    Unmapped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KbmMapping {
    pub map_size: usize,
    pub first_midi_note: u8,
    pub last_midi_note: u8,
    pub middle_note: u8,
    pub reference_midi_note: u8,
    pub reference_frequency_hz: f64,
    pub formal_octave_degree: usize,
    pub entries: Vec<KbmMappingEntry>,
}

impl KbmMapping {
    pub fn default_a440() -> Self {
        Self {
            map_size: 0,
            first_midi_note: 0,
            last_midi_note: MAX_MIDI_NOTE,
            middle_note: 60,
            reference_midi_note: 69,
            reference_frequency_hz: 440.0,
            formal_octave_degree: 0,
            entries: Vec::new(),
        }
    }

    pub fn parse_kbm(input: &str) -> Result<Self, TuningMapError> {
        let data_lines: Vec<&str> = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('!'))
            .collect();

        if data_lines.len() < 7 {
            return Err(TuningMapError::InvalidKbmLine {
                line_index: data_lines.len() + 1,
                raw: String::from("缺少必填头部字段"),
            });
        }

        let map_size = parse_kbm_usize(data_lines[0], 1)?;
        let first_midi_note = parse_kbm_midi(data_lines[1], 2)?;
        let last_midi_note = parse_kbm_midi(data_lines[2], 3)?;
        let middle_note = parse_kbm_midi(data_lines[3], 4)?;
        let reference_midi_note = parse_kbm_midi(data_lines[4], 5)?;
        let ref_token = first_token(data_lines[5]);
        let reference_frequency_hz =
            ref_token
                .parse::<f64>()
                .map_err(|_| TuningMapError::InvalidKbmLine {
                    line_index: 6,
                    raw: data_lines[5].to_string(),
                })?;
        if !reference_frequency_hz.is_finite() || reference_frequency_hz <= 0.0 {
            return Err(TuningMapError::InvalidKbmReferenceFreq {
                hz: reference_frequency_hz,
            });
        }
        let formal_octave_degree = parse_kbm_usize(data_lines[6], 7)?;

        if first_midi_note > last_midi_note {
            return Err(TuningMapError::InvalidKbmRange {
                first_note: first_midi_note,
                last_note: last_midi_note,
            });
        }

        let mut entries = Vec::with_capacity(map_size);
        let raw_entries = &data_lines[7..];
        if map_size > 0 && raw_entries.len() != map_size {
            return Err(TuningMapError::KbmEntryCountMismatch {
                required: map_size,
                actual: raw_entries.len(),
            });
        }

        if map_size > 0 {
            for (idx, line) in raw_entries.iter().enumerate() {
                let token = first_token(line);
                if token.eq_ignore_ascii_case("x") {
                    entries.push(KbmMappingEntry::Unmapped);
                } else {
                    let degree =
                        token
                            .parse::<i32>()
                            .map_err(|_| TuningMapError::InvalidKbmMapEntry {
                                entry_index: idx,
                                raw: token.to_string(),
                            })?;
                    entries.push(KbmMappingEntry::Degree(degree));
                }
            }
        }

        Ok(Self {
            map_size,
            first_midi_note,
            last_midi_note,
            middle_note,
            reference_midi_note,
            reference_frequency_hz,
            formal_octave_degree,
            entries,
        })
    }
}

fn first_token(line: &str) -> &str {
    match line.split_whitespace().next() {
        Some(token) => token,
        None => "",
    }
}

fn parse_kbm_usize(line: &str, line_index: usize) -> Result<usize, TuningMapError> {
    let token = first_token(line);
    token
        .parse::<usize>()
        .map_err(|_| TuningMapError::InvalidKbmLine {
            line_index,
            raw: line.to_string(),
        })
}

fn parse_kbm_midi(line: &str, line_index: usize) -> Result<u8, TuningMapError> {
    let token = first_token(line);
    let value = token
        .parse::<u8>()
        .map_err(|_| TuningMapError::InvalidKbmLine {
            line_index,
            raw: line.to_string(),
        })?;
    if value > MAX_MIDI_NOTE {
        return Err(TuningMapError::MidiNoteOutOfRange { note: value });
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningKeyResult {
    pub midi_note: u8,
    pub scale_degree: i64,
    pub octave_shift: i64,
    pub target_hz: f64,
    pub equal_temperament_hz: f64,
    pub semitone_offset: f64,
    pub cents_offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicrotonalTuningMap {
    scale: ScalaScale,
    mapping: KbmMapping,
}

impl MicrotonalTuningMap {
    pub fn new(scale: ScalaScale, mapping: KbmMapping) -> Result<Self, TuningMapError> {
        if scale.degrees.is_empty() {
            return Err(TuningMapError::InvalidScalaNoteCount {
                raw: String::from("0"),
            });
        }
        if mapping.first_midi_note > mapping.last_midi_note {
            return Err(TuningMapError::InvalidKbmRange {
                first_note: mapping.first_midi_note,
                last_note: mapping.last_midi_note,
            });
        }
        if !mapping.reference_frequency_hz.is_finite() || mapping.reference_frequency_hz <= 0.0 {
            return Err(TuningMapError::InvalidKbmReferenceFreq {
                hz: mapping.reference_frequency_hz,
            });
        }
        if mapping.map_size > 0 && mapping.entries.len() != mapping.map_size {
            return Err(TuningMapError::KbmEntryCountMismatch {
                required: mapping.map_size,
                actual: mapping.entries.len(),
            });
        }
        Ok(Self { scale, mapping })
    }

    pub fn from_scl_kbm(scl: &str, kbm: &str) -> Result<Self, TuningMapError> {
        let scale = ScalaScale::parse_scl(scl)?;
        let mapping = KbmMapping::parse_kbm(kbm)?;
        Self::new(scale, mapping)
    }

    pub fn scale(&self) -> &ScalaScale {
        &self.scale
    }

    pub fn mapping(&self) -> &KbmMapping {
        &self.mapping
    }

    fn note_to_scale_degree(&self, midi_note: u8) -> Result<i64, TuningMapError> {
        if midi_note > MAX_MIDI_NOTE {
            return Err(TuningMapError::MidiNoteOutOfRange { note: midi_note });
        }
        if midi_note < self.mapping.first_midi_note || midi_note > self.mapping.last_midi_note {
            return Err(TuningMapError::UnmappedMidiKey { note: midi_note });
        }
        let rel = i64::from(midi_note) - i64::from(self.mapping.middle_note);
        if self.mapping.map_size == 0 {
            return Ok(rel);
        }
        let map_len = self.mapping.map_size as i64;
        let cycle = rel.div_euclid(map_len);
        let slot = rel.rem_euclid(map_len) as usize;
        let entry = match self.mapping.entries.get(slot) {
            Some(found) => *found,
            None => KbmMappingEntry::Unmapped,
        };
        match entry {
            KbmMappingEntry::Unmapped => Err(TuningMapError::UnmappedMidiKey { note: midi_note }),
            KbmMappingEntry::Degree(degree) => {
                let formal_oct = if self.mapping.formal_octave_degree == 0 {
                    self.scale.degree_count() as i64
                } else {
                    self.mapping.formal_octave_degree as i64
                };
                Ok(cycle * formal_oct + i64::from(degree))
            }
        }
    }

    fn degree_to_cents(&self, scale_degree: i64) -> (i64, f64) {
        let len = self.scale.degree_count() as i64;
        let octave_shift = scale_degree.div_euclid(len);
        let step = scale_degree.rem_euclid(len) as usize;
        let step_cents = match self.scale.degree_cents(step) {
            Some(value) => value,
            None => 0.0,
        };
        let total_cents = (octave_shift as f64) * self.scale.period_cents() + step_cents;
        (octave_shift, total_cents)
    }

    pub fn resolve_midi_note(&self, midi_note: u8) -> Result<TuningKeyResult, TuningMapError> {
        let note_degree = self.note_to_scale_degree(midi_note)?;
        let ref_degree = self.note_to_scale_degree(self.mapping.reference_midi_note)?;
        let (octave_shift, note_cents) = self.degree_to_cents(note_degree);
        let (_, ref_cents) = self.degree_to_cents(ref_degree);

        let target_hz =
            self.mapping.reference_frequency_hz * (2.0_f64).powf((note_cents - ref_cents) / 1200.0);
        let equal_temperament_hz = self.mapping.reference_frequency_hz
            * (2.0_f64)
                .powf((f64::from(midi_note) - f64::from(self.mapping.reference_midi_note)) / 12.0);

        if !target_hz.is_finite() || target_hz <= 0.0 || !equal_temperament_hz.is_finite() {
            return Err(TuningMapError::PitchOutOfFiniteRange { note: midi_note });
        }

        let cents_offset = 1200.0 * (target_hz / equal_temperament_hz).log2();
        let semitone_offset = cents_offset / 100.0;

        Ok(TuningKeyResult {
            midi_note,
            scale_degree: note_degree,
            octave_shift,
            target_hz,
            equal_temperament_hz,
            semitone_offset,
            cents_offset,
        })
    }

    pub fn frequency_for_note(&self, midi_note: u8) -> Result<f64, TuningMapError> {
        Ok(self.resolve_midi_note(midi_note)?.target_hz)
    }

    pub fn build_full_table(&self) -> BTreeMap<u8, TuningKeyResult> {
        let mut table = BTreeMap::new();
        for note in 0..=MAX_MIDI_NOTE {
            if let Ok(entry) = self.resolve_midi_note(note) {
                table.insert(note, entry);
            }
        }
        table
    }

    pub fn unmapped_notes(&self) -> BTreeSet<u8> {
        let mut unmapped = BTreeSet::new();
        for note in 0..=MAX_MIDI_NOTE {
            if self.note_to_scale_degree(note).is_err() {
                unmapped.insert(note);
            }
        }
        unmapped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBend14Bit {
    pub value: u16,
    pub lsb: u8,
    pub msb: u8,
}

impl PitchBend14Bit {
    pub fn from_raw(value: u16) -> Self {
        let clamped = value.min(PITCH_BEND_MAX);
        let lsb = (clamped & 0x7f) as u8;
        let msb = ((clamped >> 7) & 0x7f) as u8;
        Self {
            value: clamped,
            lsb,
            msb,
        }
    }

    pub fn center() -> Self {
        Self::from_raw(PITCH_BEND_CENTER)
    }

    pub fn encode(
        semitone_offset: f64,
        bend_range_semitones: f64,
        clamp: bool,
    ) -> Result<Self, TuningMapError> {
        if !bend_range_semitones.is_finite() || bend_range_semitones <= 0.0 {
            return Err(TuningMapError::InvalidMpePitchBendRange {
                semitones: bend_range_semitones,
            });
        }
        if !semitone_offset.is_finite() {
            return Err(TuningMapError::MpePitchBendExceeded {
                semitone_offset,
                max_range: bend_range_semitones,
            });
        }
        let mut effective = semitone_offset;
        if effective.abs() > bend_range_semitones {
            if clamp {
                effective = effective.clamp(-bend_range_semitones, bend_range_semitones);
            } else {
                return Err(TuningMapError::MpePitchBendExceeded {
                    semitone_offset,
                    max_range: bend_range_semitones,
                });
            }
        }
        let normalized = effective / bend_range_semitones;
        let raw = if normalized >= 0.0 {
            (f64::from(PITCH_BEND_CENTER) + normalized * PITCH_BEND_POS_SPAN).round()
        } else {
            (f64::from(PITCH_BEND_CENTER) + normalized * PITCH_BEND_HALF_SPAN).round()
        };
        let clamped = raw.clamp(0.0, f64::from(PITCH_BEND_MAX)) as u16;
        Ok(Self::from_raw(clamped))
    }

    pub fn decode_semitones(&self, bend_range_semitones: f64) -> Result<f64, TuningMapError> {
        if !bend_range_semitones.is_finite() || bend_range_semitones <= 0.0 {
            return Err(TuningMapError::InvalidMpePitchBendRange {
                semitones: bend_range_semitones,
            });
        }
        let delta = i32::from(self.value) - i32::from(PITCH_BEND_CENTER);
        let normalized = if delta >= 0 {
            f64::from(delta) / PITCH_BEND_POS_SPAN
        } else {
            f64::from(delta) / PITCH_BEND_HALF_SPAN
        };
        Ok(normalized * bend_range_semitones)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeVoiceAllocation {
    pub channel: u8,
    pub midi_note: u8,
    pub target_hz: f64,
    pub semitone_offset: f64,
    pub pitch_bend: PitchBend14Bit,
    pub sequence: u64,
    pub stolen_from_note: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct MpeZoneAllocator {
    member_channels: BTreeSet<u8>,
    free_channels: BTreeSet<u8>,
    active_by_channel: BTreeMap<u8, MpeVoiceAllocation>,
    channel_by_note: BTreeMap<u8, u8>,
    bend_range_semitones: f64,
    allow_steal_oldest: bool,
    clamp_bend: bool,
    next_sequence: u64,
}

impl MpeZoneAllocator {
    pub fn new_lower_zone(
        member_count: u8,
        bend_range_semitones: f64,
        allow_steal_oldest: bool,
        clamp_bend: bool,
    ) -> Result<Self, TuningMapError> {
        if member_count == 0 || member_count > 15 {
            return Err(TuningMapError::InvalidMpeMemberChannels);
        }
        let mut channels = BTreeSet::new();
        for ch in 1..=member_count {
            channels.insert(ch);
        }
        Self::new_custom(
            channels,
            bend_range_semitones,
            allow_steal_oldest,
            clamp_bend,
        )
    }

    pub fn new_custom(
        channels: BTreeSet<u8>,
        bend_range_semitones: f64,
        allow_steal_oldest: bool,
        clamp_bend: bool,
    ) -> Result<Self, TuningMapError> {
        if channels.is_empty() || channels.iter().any(|ch| *ch == 0 || *ch > 15) {
            return Err(TuningMapError::InvalidMpeMemberChannels);
        }
        if !bend_range_semitones.is_finite() || bend_range_semitones <= 0.0 {
            return Err(TuningMapError::InvalidMpePitchBendRange {
                semitones: bend_range_semitones,
            });
        }
        Ok(Self {
            free_channels: channels.clone(),
            member_channels: channels,
            active_by_channel: BTreeMap::new(),
            channel_by_note: BTreeMap::new(),
            bend_range_semitones,
            allow_steal_oldest,
            clamp_bend,
            next_sequence: 1,
        })
    }

    pub fn member_channels(&self) -> &BTreeSet<u8> {
        &self.member_channels
    }

    pub fn active_count(&self) -> usize {
        self.active_by_channel.len()
    }

    pub fn free_count(&self) -> usize {
        self.free_channels.len()
    }

    pub fn active_allocations(&self) -> &BTreeMap<u8, MpeVoiceAllocation> {
        &self.active_by_channel
    }

    pub fn channel_for_note(&self, midi_note: u8) -> Option<u8> {
        self.channel_by_note.get(&midi_note).copied()
    }

    pub fn allocate_note(
        &mut self,
        midi_note: u8,
        tuning: &MicrotonalTuningMap,
    ) -> Result<MpeVoiceAllocation, TuningMapError> {
        let resolved = tuning.resolve_midi_note(midi_note)?;
        let pitch_bend = PitchBend14Bit::encode(
            resolved.semitone_offset,
            self.bend_range_semitones,
            self.clamp_bend,
        )?;

        if let Some(existing_channel) = self.channel_by_note.get(&midi_note).copied() {
            let seq = self.next_sequence;
            self.next_sequence = self.next_sequence.saturating_add(1);
            let allocation = MpeVoiceAllocation {
                channel: existing_channel,
                midi_note,
                target_hz: resolved.target_hz,
                semitone_offset: resolved.semitone_offset,
                pitch_bend,
                sequence: seq,
                stolen_from_note: Some(midi_note),
            };
            self.active_by_channel.insert(existing_channel, allocation);
            return Ok(allocation);
        }

        let (channel, stolen_from_note) = if let Some(free_ch) = self.free_channels.pop_first() {
            (free_ch, None)
        } else if self.allow_steal_oldest {
            let oldest = self
                .active_by_channel
                .iter()
                .min_by_key(|(_, voice)| (voice.sequence, voice.channel))
                .map(|(ch, voice)| (*ch, voice.midi_note));
            match oldest {
                Some((ch, prev_note)) => {
                    self.channel_by_note.remove(&prev_note);
                    (ch, Some(prev_note))
                }
                None => return Err(TuningMapError::MpeNoFreeChannel { note: midi_note }),
            }
        } else {
            return Err(TuningMapError::MpeNoFreeChannel { note: midi_note });
        };

        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let allocation = MpeVoiceAllocation {
            channel,
            midi_note,
            target_hz: resolved.target_hz,
            semitone_offset: resolved.semitone_offset,
            pitch_bend,
            sequence: seq,
            stolen_from_note,
        };
        self.active_by_channel.insert(channel, allocation);
        self.channel_by_note.insert(midi_note, channel);
        Ok(allocation)
    }

    pub fn release_note(&mut self, midi_note: u8) -> Result<(u8, PitchBend14Bit), TuningMapError> {
        let channel = self
            .channel_by_note
            .remove(&midi_note)
            .ok_or(TuningMapError::MpeNoteNotActive { note: midi_note })?;
        self.active_by_channel.remove(&channel);
        self.free_channels.insert(channel);
        Ok((channel, PitchBend14Bit::center()))
    }

    pub fn reclaim_channel(&mut self, channel: u8) -> Result<(u8, PitchBend14Bit), TuningMapError> {
        let voice = self
            .active_by_channel
            .remove(&channel)
            .ok_or(TuningMapError::MpeChannelNotActive { channel })?;
        self.channel_by_note.remove(&voice.midi_note);
        self.free_channels.insert(channel);
        Ok((voice.midi_note, PitchBend14Bit::center()))
    }

    pub fn reset_all(&mut self) -> Vec<(u8, PitchBend14Bit)> {
        let mut resets = Vec::with_capacity(self.active_by_channel.len());
        for channel in self.active_by_channel.keys().copied() {
            resets.push((channel, PitchBend14Bit::center()));
        }
        self.active_by_channel.clear();
        self.channel_by_note.clear();
        self.free_channels = self.member_channels.clone();
        resets
    }
}

#[cfg(test)]
mod tests;
