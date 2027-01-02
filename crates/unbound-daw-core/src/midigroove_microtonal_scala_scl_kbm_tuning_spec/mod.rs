use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_SCALE_DEGREES: usize = 256;
const MAX_KBM_SIZE: usize = 128;
const MIDI_NOTE_COUNT: usize = 128;
const MIDI_MAX_NOTE: u8 = 127;
const STANDARD_A4_MIDI_NOTE: u8 = 69;
const STANDARD_A4_HZ: f64 = 440.0;
const MIN_REFERENCE_HZ: f64 = 1.0;
const MAX_REFERENCE_HZ: f64 = 100_000.0;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const MTS_FRACTION_STEPS: f64 = 16384.0;
const MAX_BEND_RANGE_SEMITONES: f64 = 96.0;
const MAX_ABS_DETUNE_CENTS: f64 = 2400.0;
const MAX_ABS_STRETCH_CENTS_PER_OCTAVE: f64 = 100.0;
const MAX_ABS_KEY_CALIBRATION_CENTS: f64 = 200.0;
const MAX_ABS_THERMAL_RATE_CENTS_PER_MIN: f64 = 50.0;
const SYNTONIC_COMMA_CENTS: f64 = 21.506_289_596_714_753;
const PYTHAGOREAN_COMMA_CENTS: f64 = 23.460_010_384_649_013;

#[derive(Debug, Clone, PartialEq)]
pub enum TuningSpecError {
    EmptySclInput,
    MissingNoteCount,
    InvalidNoteCount {
        line_number: usize,
        raw: String,
    },
    ScaleSizeOutOfBounds {
        count: usize,
        max: usize,
    },
    PitchCountMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidPitchToken {
        line_number: usize,
        raw: String,
    },
    NonPositivePitchValue {
        line_number: usize,
        cents: f64,
    },
    ZeroRatioDenominator {
        line_number: usize,
        raw: String,
    },
    NonMonotonicScale {
        degree_index: usize,
        prev_cents: f64,
        current_cents: f64,
    },
    IncompleteKbmHeader {
        found_fields: usize,
    },
    InvalidKbmField {
        field_name: &'static str,
        line_number: usize,
        raw: String,
    },
    InvalidMidiRange {
        first: u8,
        last: u8,
    },
    KbmMapSizeOutOfBounds {
        map_size: usize,
        max: usize,
    },
    KbmEntryCountMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidKbmEntry {
        line_number: usize,
        raw: String,
    },
    InvalidReferenceFrequency {
        hz: f64,
    },
    FormalOctaveOutOfRange {
        formal_octave_degree: usize,
        scale_size: usize,
    },
    MappedDegreeOutOfRange {
        kbm_slot: usize,
        degree: usize,
        scale_size: usize,
    },
    ReferenceNoteUnmapped {
        reference_note: u8,
    },
    MidiNoteOutOfRange {
        midi_note: u8,
    },
    InvalidDriftConfig {
        reason: String,
    },
    InvalidBendRange {
        semitones: f64,
    },
    InvalidFrequency {
        hz: f64,
    },
    InvalidMtsBytes {
        bytes: [u8; 3],
    },
}

impl fmt::Display for TuningSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySclInput => {
                write!(f, "Scala 音阶文本为空，缺少音阶描述与音级数量声明")
            }
            Self::MissingNoteCount => {
                write!(f, "Scala 音阶文本缺少音级数量声明行")
            }
            Self::InvalidNoteCount { line_number, raw } => {
                write!(f, "第 {} 行音级数量格式无效：{}", line_number, raw)
            }
            Self::ScaleSizeOutOfBounds { count, max } => {
                write!(f, "音阶音级数量 {} 超出允许范围（1..={}）", count, max)
            }
            Self::PitchCountMismatch { declared, actual } => {
                write!(
                    f,
                    "音阶声明音级数为 {}，实际解析到 {} 个音高条目",
                    declared, actual
                )
            }
            Self::InvalidPitchToken { line_number, raw } => {
                write!(f, "第 {} 行音高条目格式无效：{}", line_number, raw)
            }
            Self::NonPositivePitchValue { line_number, cents } => {
                write!(
                    f,
                    "第 {} 行音高值必须严格大于零，当前为 {:.4} 音分",
                    line_number, cents
                )
            }
            Self::ZeroRatioDenominator { line_number, raw } => {
                write!(f, "第 {} 行频率比值分母为零：{}", line_number, raw)
            }
            Self::NonMonotonicScale {
                degree_index,
                prev_cents,
                current_cents,
            } => {
                write!(
                    f,
                    "严格递增模式下第 {} 音级（{:.4} 音分）不大于前驱音级（{:.4} 音分）",
                    degree_index, current_cents, prev_cents
                )
            }
            Self::IncompleteKbmHeader { found_fields } => {
                write!(
                    f,
                    "Scala 键盘映射表（.kbm）头部字段不足，至少需要 7 项，当前仅有 {} 项",
                    found_fields
                )
            }
            Self::InvalidKbmField {
                field_name,
                line_number,
                raw,
            } => {
                write!(
                    f,
                    "键盘映射表第 {} 行字段「{}」无效：{}",
                    line_number, field_name, raw
                )
            }
            Self::InvalidMidiRange { first, last } => {
                write!(f, "MIDI 键位范围无效：起始键 {} 大于结束键 {}", first, last)
            }
            Self::KbmMapSizeOutOfBounds { map_size, max } => {
                write!(f, "键盘映射表周期长度 {} 超出允许上限 {}", map_size, max)
            }
            Self::KbmEntryCountMismatch { declared, actual } => {
                write!(
                    f,
                    "键盘映射表声明周期长度为 {}，实际解析到 {} 项映射",
                    declared, actual
                )
            }
            Self::InvalidKbmEntry { line_number, raw } => {
                write!(f, "键盘映射表第 {} 行映射条目无效：{}", line_number, raw)
            }
            Self::InvalidReferenceFrequency { hz } => {
                write!(
                    f,
                    "基准参考频率 {} Hz 超出有效范围（1.0..=100000.0 Hz）",
                    hz
                )
            }
            Self::FormalOctaveOutOfRange {
                formal_octave_degree,
                scale_size,
            } => {
                write!(
                    f,
                    "形式八度音级 {} 超出音阶总音级数 {}",
                    formal_octave_degree, scale_size
                )
            }
            Self::MappedDegreeOutOfRange {
                kbm_slot,
                degree,
                scale_size,
            } => {
                write!(
                    f,
                    "键盘映射槽位 {} 引用的音级 {} 越界（音阶总音级数 {}）",
                    kbm_slot, degree, scale_size
                )
            }
            Self::ReferenceNoteUnmapped { reference_note } => {
                write!(
                    f,
                    "参考基准键 MIDI {} 在当前键盘映射表中未映射，无法建立频率锚点",
                    reference_note
                )
            }
            Self::MidiNoteOutOfRange { midi_note } => {
                write!(f, "MIDI 键号 {} 超出合法范围（0..=127）", midi_note)
            }
            Self::InvalidDriftConfig { reason } => {
                write!(f, "音分漂移补偿配置无效：{}", reason)
            }
            Self::InvalidBendRange { semitones } => {
                write!(
                    f,
                    "弯音轮半音范围 {} 无效，必须位于 (0.0, 96.0] 区间内",
                    semitones
                )
            }
            Self::InvalidFrequency { hz } => {
                write!(f, "频率值 {} Hz 非法，必须为正有限数值", hz)
            }
            Self::InvalidMtsBytes { bytes } => {
                write!(
                    f,
                    "MIDI 调律标准三字节编码 [{}, {}, {}] 存在高于 127 的非法数据字节",
                    bytes[0], bytes[1], bytes[2]
                )
            }
        }
    }
}

impl std::error::Error for TuningSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SclPitchValue {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl SclPitchValue {
    pub fn to_cents(self) -> f64 {
        match self {
            Self::Cents(cents) => cents,
            Self::Ratio {
                numerator,
                denominator,
            } => {
                let ratio = (numerator as f64) / (denominator as f64);
                CENTS_PER_OCTAVE * ratio.log2()
            }
        }
    }

    pub fn to_frequency_ratio(self) -> f64 {
        match self {
            Self::Cents(cents) => cents_to_frequency_ratio(cents),
            Self::Ratio {
                numerator,
                denominator,
            } => (numerator as f64) / (denominator as f64),
        }
    }

    pub fn is_rational(self) -> bool {
        matches!(self, Self::Ratio { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SclParseOptions {
    pub require_strictly_ascending: bool,
    pub allow_extra_trailing_lines: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SclScale {
    pub description: String,
    pub entries: Vec<SclPitchValue>,
}

impl SclScale {
    pub fn parse(text: &str) -> Result<Self, TuningSpecError> {
        Self::parse_with_options(text, SclParseOptions::default())
    }

    pub fn parse_with_options(
        text: &str,
        options: SclParseOptions,
    ) -> Result<Self, TuningSpecError> {
        let mut non_comment_lines: Vec<(usize, &str)> = Vec::new();
        for (idx, raw_line) in text.lines().enumerate() {
            let line_number = idx + 1;
            let trimmed_start = raw_line.trim_start();
            if trimmed_start.starts_with('!') {
                continue;
            }
            non_comment_lines.push((line_number, raw_line));
        }

        if non_comment_lines.is_empty() {
            return Err(TuningSpecError::EmptySclInput);
        }

        let description = non_comment_lines[0].1.trim().to_string();

        let (count_line_number, count_raw) = non_comment_lines
            .get(1)
            .copied()
            .ok_or(TuningSpecError::MissingNoteCount)?;

        let count_token = match count_raw.trim().split_whitespace().next() {
            Some(tok) => tok,
            None => "",
        };
        let declared_count =
            count_token
                .parse::<usize>()
                .map_err(|_| TuningSpecError::InvalidNoteCount {
                    line_number: count_line_number,
                    raw: count_raw.trim().to_string(),
                })?;

        if declared_count == 0 || declared_count > MAX_SCALE_DEGREES {
            return Err(TuningSpecError::ScaleSizeOutOfBounds {
                count: declared_count,
                max: MAX_SCALE_DEGREES,
            });
        }

        let mut pitch_lines: Vec<(usize, &str)> = Vec::new();
        for &(line_number, line_text) in non_comment_lines.iter().skip(2) {
            if line_text.trim().is_empty() {
                continue;
            }
            pitch_lines.push((line_number, line_text));
        }

        if pitch_lines.len() < declared_count
            || (!options.allow_extra_trailing_lines && pitch_lines.len() != declared_count)
        {
            return Err(TuningSpecError::PitchCountMismatch {
                declared: declared_count,
                actual: pitch_lines.len(),
            });
        }

        let mut entries = Vec::with_capacity(declared_count);
        let mut prev_cents = 0.0_f64;

        for (slot_idx, &(line_number, line_text)) in
            pitch_lines.iter().take(declared_count).enumerate()
        {
            let token = match line_text.trim().split_whitespace().next() {
                Some(tok) => tok,
                None => "",
            };
            let pitch = parse_scl_pitch_token(line_number, token)?;
            let cents = pitch.to_cents();
            if !cents.is_finite() || cents <= 0.0 {
                return Err(TuningSpecError::NonPositivePitchValue { line_number, cents });
            }
            if options.require_strictly_ascending && cents <= prev_cents {
                return Err(TuningSpecError::NonMonotonicScale {
                    degree_index: slot_idx + 1,
                    prev_cents,
                    current_cents: cents,
                });
            }
            prev_cents = cents;
            entries.push(pitch);
        }

        Ok(Self {
            description,
            entries,
        })
    }

    pub fn note_count(&self) -> usize {
        self.entries.len()
    }

    pub fn period_cents(&self) -> f64 {
        match self.entries.last().copied() {
            Some(entry) => entry.to_cents(),
            None => CENTS_PER_OCTAVE,
        }
    }

    pub fn degree_cents(&self, degree: usize) -> Option<f64> {
        if degree == 0 {
            return Some(0.0);
        }
        self.entries
            .get(degree - 1)
            .copied()
            .map(SclPitchValue::to_cents)
    }

    pub fn is_strictly_ascending(&self) -> bool {
        let mut prev = 0.0_f64;
        for entry in &self.entries {
            let current = entry.to_cents();
            if current <= prev {
                return false;
            }
            prev = current;
        }
        true
    }

    pub fn to_scl_text(&self) -> String {
        let mut out = String::new();
        out.push_str("! Scala 音阶规范序列化输出\n");
        out.push_str(&self.description);
        out.push('\n');
        out.push_str(&format!("{}\n", self.entries.len()));
        out.push_str("!\n");
        for entry in &self.entries {
            match *entry {
                SclPitchValue::Cents(cents) => {
                    out.push_str(&format!("{:.6}\n", cents));
                }
                SclPitchValue::Ratio {
                    numerator,
                    denominator,
                } => {
                    out.push_str(&format!("{}/{}\n", numerator, denominator));
                }
            }
        }
        out
    }

    pub fn equal_temperament(
        divisions: usize,
        period_cents: f64,
        description: &str,
    ) -> Result<Self, TuningSpecError> {
        if divisions == 0 || divisions > MAX_SCALE_DEGREES {
            return Err(TuningSpecError::ScaleSizeOutOfBounds {
                count: divisions,
                max: MAX_SCALE_DEGREES,
            });
        }
        if !period_cents.is_finite() || period_cents <= 0.0 {
            return Err(TuningSpecError::NonPositivePitchValue {
                line_number: 1,
                cents: period_cents,
            });
        }
        let step = period_cents / (divisions as f64);
        let mut entries = Vec::with_capacity(divisions);
        for i in 1..=divisions {
            entries.push(SclPitchValue::Cents(step * (i as f64)));
        }
        Ok(Self {
            description: description.to_string(),
            entries,
        })
    }

    pub fn five_limit_just_intonation() -> Result<Self, TuningSpecError> {
        let ratios: [(u64, u64); 12] = [
            (16, 15),
            (9, 8),
            (6, 5),
            (5, 4),
            (4, 3),
            (45, 32),
            (3, 2),
            (8, 5),
            (5, 3),
            (9, 5),
            (15, 8),
            (2, 1),
        ];
        let mut entries = Vec::with_capacity(ratios.len());
        for (numerator, denominator) in ratios {
            let (n, d) = reduce_ratio(numerator, denominator);
            entries.push(SclPitchValue::Ratio {
                numerator: n,
                denominator: d,
            });
        }
        Ok(Self {
            description: String::from("五极限十二音纯律"),
            entries,
        })
    }

    pub fn pythagorean_12_tone() -> Result<Self, TuningSpecError> {
        let ratios: [(u64, u64); 12] = [
            (256, 243),
            (9, 8),
            (32, 27),
            (81, 64),
            (4, 3),
            (729, 512),
            (3, 2),
            (128, 81),
            (27, 16),
            (16, 9),
            (243, 128),
            (2, 1),
        ];
        let mut entries = Vec::with_capacity(ratios.len());
        for (numerator, denominator) in ratios {
            let (n, d) = reduce_ratio(numerator, denominator);
            entries.push(SclPitchValue::Ratio {
                numerator: n,
                denominator: d,
            });
        }
        Ok(Self {
            description: String::from("毕达哥拉斯十二音律"),
            entries,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KbmSlot {
    Mapped(usize),
    Unmapped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KbmMapping {
    pub map_size: usize,
    pub first_midi_note: u8,
    pub last_midi_note: u8,
    pub middle_note: u8,
    pub reference_note: u8,
    pub reference_freq_hz: f64,
    pub formal_octave_degree: usize,
    pub slots: Vec<KbmSlot>,
}

impl KbmMapping {
    pub fn default_linear(
        middle_note: u8,
        reference_note: u8,
        reference_freq_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        if middle_note > MIDI_MAX_NOTE {
            return Err(TuningSpecError::MidiNoteOutOfRange {
                midi_note: middle_note,
            });
        }
        if reference_note > MIDI_MAX_NOTE {
            return Err(TuningSpecError::MidiNoteOutOfRange {
                midi_note: reference_note,
            });
        }
        if !reference_freq_hz.is_finite()
            || reference_freq_hz < MIN_REFERENCE_HZ
            || reference_freq_hz > MAX_REFERENCE_HZ
        {
            return Err(TuningSpecError::InvalidReferenceFrequency {
                hz: reference_freq_hz,
            });
        }
        Ok(Self {
            map_size: 0,
            first_midi_note: 0,
            last_midi_note: MIDI_MAX_NOTE,
            middle_note,
            reference_note,
            reference_freq_hz,
            formal_octave_degree: 0,
            slots: Vec::new(),
        })
    }

    pub fn parse(text: &str) -> Result<Self, TuningSpecError> {
        let mut lines: Vec<(usize, &str)> = Vec::new();
        for (idx, raw_line) in text.lines().enumerate() {
            let line_number = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('!') {
                continue;
            }
            lines.push((line_number, trimmed));
        }

        if lines.len() < 7 {
            return Err(TuningSpecError::IncompleteKbmHeader {
                found_fields: lines.len(),
            });
        }

        let map_size = parse_kbm_usize("映射周期长度", lines[0].0, lines[0].1)?;
        if map_size > MAX_KBM_SIZE {
            return Err(TuningSpecError::KbmMapSizeOutOfBounds {
                map_size,
                max: MAX_KBM_SIZE,
            });
        }

        let first_midi_note = parse_kbm_midi_u8("起始 MIDI 键号", lines[1].0, lines[1].1)?;
        let last_midi_note = parse_kbm_midi_u8("结束 MIDI 键号", lines[2].0, lines[2].1)?;
        if first_midi_note > last_midi_note {
            return Err(TuningSpecError::InvalidMidiRange {
                first: first_midi_note,
                last: last_midi_note,
            });
        }

        let middle_note = parse_kbm_midi_u8("音阶原点键号", lines[3].0, lines[3].1)?;
        let reference_note = parse_kbm_midi_u8("参考基准键号", lines[4].0, lines[4].1)?;

        let freq_token = match lines[5].1.split_whitespace().next() {
            Some(tok) => tok,
            None => "",
        };
        let reference_freq_hz =
            freq_token
                .parse::<f64>()
                .map_err(|_| TuningSpecError::InvalidKbmField {
                    field_name: "参考基准频率",
                    line_number: lines[5].0,
                    raw: lines[5].1.to_string(),
                })?;

        if !reference_freq_hz.is_finite()
            || reference_freq_hz < MIN_REFERENCE_HZ
            || reference_freq_hz > MAX_REFERENCE_HZ
        {
            return Err(TuningSpecError::InvalidReferenceFrequency {
                hz: reference_freq_hz,
            });
        }

        let formal_octave_degree = parse_kbm_usize("形式八度音级", lines[6].0, lines[6].1)?;

        let entry_lines = &lines[7..];
        let mut slots = Vec::with_capacity(map_size);
        if map_size > 0 {
            if entry_lines.len() != map_size {
                return Err(TuningSpecError::KbmEntryCountMismatch {
                    declared: map_size,
                    actual: entry_lines.len(),
                });
            }
            for &(line_number, raw_entry) in entry_lines {
                let token = match raw_entry.split_whitespace().next() {
                    Some(tok) => tok,
                    None => "",
                };
                if token.eq_ignore_ascii_case("x") {
                    slots.push(KbmSlot::Unmapped);
                } else {
                    let degree =
                        token
                            .parse::<usize>()
                            .map_err(|_| TuningSpecError::InvalidKbmEntry {
                                line_number,
                                raw: raw_entry.to_string(),
                            })?;
                    slots.push(KbmSlot::Mapped(degree));
                }
            }
        }

        Ok(Self {
            map_size,
            first_midi_note,
            last_midi_note,
            middle_note,
            reference_note,
            reference_freq_hz,
            formal_octave_degree,
            slots,
        })
    }

    pub fn effective_formal_octave_degree(&self, scale: &SclScale) -> usize {
        if self.formal_octave_degree == 0 {
            scale.note_count()
        } else {
            self.formal_octave_degree
        }
    }

    pub fn validate_against_scale(&self, scale: &SclScale) -> Result<(), TuningSpecError> {
        let scale_size = scale.note_count();
        if scale_size == 0 || scale_size > MAX_SCALE_DEGREES {
            return Err(TuningSpecError::ScaleSizeOutOfBounds {
                count: scale_size,
                max: MAX_SCALE_DEGREES,
            });
        }
        if self.first_midi_note > self.last_midi_note {
            return Err(TuningSpecError::InvalidMidiRange {
                first: self.first_midi_note,
                last: self.last_midi_note,
            });
        }
        if self.middle_note > MIDI_MAX_NOTE {
            return Err(TuningSpecError::MidiNoteOutOfRange {
                midi_note: self.middle_note,
            });
        }
        if self.reference_note > MIDI_MAX_NOTE {
            return Err(TuningSpecError::MidiNoteOutOfRange {
                midi_note: self.reference_note,
            });
        }
        if !self.reference_freq_hz.is_finite()
            || self.reference_freq_hz < MIN_REFERENCE_HZ
            || self.reference_freq_hz > MAX_REFERENCE_HZ
        {
            return Err(TuningSpecError::InvalidReferenceFrequency {
                hz: self.reference_freq_hz,
            });
        }
        if self.formal_octave_degree > scale_size {
            return Err(TuningSpecError::FormalOctaveOutOfRange {
                formal_octave_degree: self.formal_octave_degree,
                scale_size,
            });
        }
        if self.map_size > MAX_KBM_SIZE {
            return Err(TuningSpecError::KbmMapSizeOutOfBounds {
                map_size: self.map_size,
                max: MAX_KBM_SIZE,
            });
        }
        if self.map_size > 0 {
            if self.slots.len() != self.map_size {
                return Err(TuningSpecError::KbmEntryCountMismatch {
                    declared: self.map_size,
                    actual: self.slots.len(),
                });
            }
            for (slot_idx, slot) in self.slots.iter().enumerate() {
                if let KbmSlot::Mapped(degree) = *slot {
                    if degree >= scale_size {
                        return Err(TuningSpecError::MappedDegreeOutOfRange {
                            kbm_slot: slot_idx,
                            degree,
                            scale_size,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn to_kbm_text(&self) -> String {
        let mut out = String::new();
        out.push_str("! Scala 键盘映射表规范序列化输出\n");
        out.push_str(&format!("{}\n", self.map_size));
        out.push_str(&format!("{}\n", self.first_midi_note));
        out.push_str(&format!("{}\n", self.last_midi_note));
        out.push_str(&format!("{}\n", self.middle_note));
        out.push_str(&format!("{}\n", self.reference_note));
        out.push_str(&format!("{:.6}\n", self.reference_freq_hz));
        out.push_str(&format!("{}\n", self.formal_octave_degree));
        for slot in &self.slots {
            match *slot {
                KbmSlot::Mapped(degree) => out.push_str(&format!("{}\n", degree)),
                KbmSlot::Unmapped => out.push_str("x\n"),
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiKeyMappingState {
    Unmapped,
    Mapped {
        period_index: i32,
        scale_degree: usize,
        cents_from_middle: f64,
        cents_from_reference: f64,
        frequency_hz: f64,
        deviation_from_12tet_cents: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiKeyTuning {
    pub midi_note: u8,
    pub state: MidiKeyMappingState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledTuningTable {
    pub scale_description: String,
    pub period_cents: f64,
    pub formal_octave_cents: f64,
    pub middle_note: u8,
    pub reference_note: u8,
    pub reference_freq_hz: f64,
    pub keys: BTreeMap<u8, MidiKeyTuning>,
}

impl CompiledTuningTable {
    pub fn compile(scale: &SclScale, mapping: &KbmMapping) -> Result<Self, TuningSpecError> {
        mapping.validate_against_scale(scale)?;

        let formal_octave_degree = mapping.effective_formal_octave_degree(scale);
        let formal_octave_cents = scale.degree_cents(formal_octave_degree).ok_or(
            TuningSpecError::FormalOctaveOutOfRange {
                formal_octave_degree,
                scale_size: scale.note_count(),
            },
        )?;

        let ref_relative =
            resolve_key_relative_cents(mapping.reference_note, scale, mapping, formal_octave_cents);
        let (_, _, ref_cents_from_middle) =
            ref_relative.ok_or(TuningSpecError::ReferenceNoteUnmapped {
                reference_note: mapping.reference_note,
            })?;

        let mut keys = BTreeMap::new();
        for note in 0..MIDI_NOTE_COUNT {
            let midi_note = note as u8;
            let state = if midi_note < mapping.first_midi_note || midi_note > mapping.last_midi_note
            {
                MidiKeyMappingState::Unmapped
            } else if let Some((period_index, scale_degree, cents_from_middle)) =
                resolve_key_relative_cents(midi_note, scale, mapping, formal_octave_cents)
            {
                let cents_from_reference = cents_from_middle - ref_cents_from_middle;
                let frequency_hz =
                    mapping.reference_freq_hz * cents_to_frequency_ratio(cents_from_reference);
                let tet12_hz = standard_12tet_frequency_hz(midi_note);
                let deviation_from_12tet_cents =
                    CENTS_PER_OCTAVE * (frequency_hz / tet12_hz).log2();
                MidiKeyMappingState::Mapped {
                    period_index,
                    scale_degree,
                    cents_from_middle,
                    cents_from_reference,
                    frequency_hz,
                    deviation_from_12tet_cents,
                }
            } else {
                MidiKeyMappingState::Unmapped
            };

            keys.insert(midi_note, MidiKeyTuning { midi_note, state });
        }

        Ok(Self {
            scale_description: scale.description.clone(),
            period_cents: scale.period_cents(),
            formal_octave_cents,
            middle_note: mapping.middle_note,
            reference_note: mapping.reference_note,
            reference_freq_hz: mapping.reference_freq_hz,
            keys,
        })
    }

    pub fn key(&self, midi_note: u8) -> Result<&MidiKeyTuning, TuningSpecError> {
        if midi_note > MIDI_MAX_NOTE {
            return Err(TuningSpecError::MidiNoteOutOfRange { midi_note });
        }
        self.keys
            .get(&midi_note)
            .ok_or(TuningSpecError::MidiNoteOutOfRange { midi_note })
    }

    pub fn frequency_hz(&self, midi_note: u8) -> Result<Option<f64>, TuningSpecError> {
        let entry = self.key(midi_note)?;
        match entry.state {
            MidiKeyMappingState::Unmapped => Ok(None),
            MidiKeyMappingState::Mapped { frequency_hz, .. } => Ok(Some(frequency_hz)),
        }
    }

    pub fn mapped_key_count(&self) -> usize {
        self.keys
            .values()
            .filter(|k| matches!(k.state, MidiKeyMappingState::Mapped { .. }))
            .count()
    }

    pub fn unmapped_keys(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for (note, entry) in &self.keys {
            if matches!(entry.state, MidiKeyMappingState::Unmapped) {
                set.insert(*note);
            }
        }
        set
    }

    pub fn nearest_midi_for_frequency(&self, target_hz: f64) -> Option<(u8, f64)> {
        if !target_hz.is_finite() || target_hz <= 0.0 {
            return None;
        }
        let mut best: Option<(u8, f64)> = None;
        for entry in self.keys.values() {
            if let MidiKeyMappingState::Mapped { frequency_hz, .. } = entry.state {
                let err_cents = CENTS_PER_OCTAVE * (target_hz / frequency_hz).log2();
                let replace = match best {
                    None => true,
                    Some((_, best_err)) => err_cents.abs() < best_err.abs(),
                };
                if replace {
                    best = Some((entry.midi_note, err_cents));
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriftCompensationPolicy {
    Bypass,
    ReferenceAnchorLock,
    AdaptiveAnchorPull {
        pull_rate_per_event: f64,
        max_step_cents: f64,
        deadband_cents: f64,
    },
    BoundedWindow {
        max_abs_drift_cents: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCompensationConfig {
    pub policy: DriftCompensationPolicy,
    pub master_detune_cents: f64,
    pub octave_stretch_cents_per_octave: f64,
    pub thermal_drift_cents_per_minute: f64,
    pub per_key_calibration_cents: BTreeMap<u8, f64>,
    pub mpe_bend_range_semitones: f64,
}

impl DriftCompensationConfig {
    pub fn default_mpe_48() -> Self {
        Self {
            policy: DriftCompensationPolicy::AdaptiveAnchorPull {
                pull_rate_per_event: 0.25,
                max_step_cents: 4.0,
                deadband_cents: 0.5,
            },
            master_detune_cents: 0.0,
            octave_stretch_cents_per_octave: 0.0,
            thermal_drift_cents_per_minute: 0.0,
            per_key_calibration_cents: BTreeMap::new(),
            mpe_bend_range_semitones: 48.0,
        }
    }

    pub fn validate(&self) -> Result<(), TuningSpecError> {
        if !self.master_detune_cents.is_finite()
            || self.master_detune_cents.abs() > MAX_ABS_DETUNE_CENTS
        {
            return Err(TuningSpecError::InvalidDriftConfig {
                reason: format!(
                    "全局主微调偏移 {} 音分超出范围（-2400.0..=2400.0）",
                    self.master_detune_cents
                ),
            });
        }
        if !self.octave_stretch_cents_per_octave.is_finite()
            || self.octave_stretch_cents_per_octave.abs() > MAX_ABS_STRETCH_CENTS_PER_OCTAVE
        {
            return Err(TuningSpecError::InvalidDriftConfig {
                reason: format!(
                    "八度拉伸系数 {} 音分/八度超出范围（-100.0..=100.0）",
                    self.octave_stretch_cents_per_octave
                ),
            });
        }
        if !self.thermal_drift_cents_per_minute.is_finite()
            || self.thermal_drift_cents_per_minute.abs() > MAX_ABS_THERMAL_RATE_CENTS_PER_MIN
        {
            return Err(TuningSpecError::InvalidDriftConfig {
                reason: format!(
                    "温漂速率 {} 音分/分钟超出范围（-50.0..=50.0）",
                    self.thermal_drift_cents_per_minute
                ),
            });
        }
        if !self.mpe_bend_range_semitones.is_finite()
            || self.mpe_bend_range_semitones <= 0.0
            || self.mpe_bend_range_semitones > MAX_BEND_RANGE_SEMITONES
        {
            return Err(TuningSpecError::InvalidBendRange {
                semitones: self.mpe_bend_range_semitones,
            });
        }
        for (&midi_note, &offset) in &self.per_key_calibration_cents {
            if midi_note > MIDI_MAX_NOTE {
                return Err(TuningSpecError::MidiNoteOutOfRange { midi_note });
            }
            if !offset.is_finite() || offset.abs() > MAX_ABS_KEY_CALIBRATION_CENTS {
                return Err(TuningSpecError::InvalidDriftConfig {
                    reason: format!(
                        "键号 {} 的单键微调校准值 {} 音分超出范围（-200.0..=200.0）",
                        midi_note, offset
                    ),
                });
            }
        }
        match self.policy {
            DriftCompensationPolicy::Bypass | DriftCompensationPolicy::ReferenceAnchorLock => {}
            DriftCompensationPolicy::AdaptiveAnchorPull {
                pull_rate_per_event,
                max_step_cents,
                deadband_cents,
            } => {
                if !pull_rate_per_event.is_finite()
                    || pull_rate_per_event <= 0.0
                    || pull_rate_per_event > 1.0
                {
                    return Err(TuningSpecError::InvalidDriftConfig {
                        reason: format!(
                            "自适应回拉速率 {} 必须位于 (0.0, 1.0] 区间内",
                            pull_rate_per_event
                        ),
                    });
                }
                if !max_step_cents.is_finite() || max_step_cents <= 0.0 {
                    return Err(TuningSpecError::InvalidDriftConfig {
                        reason: format!("单事件最大补偿步长 {} 音分必须大于零", max_step_cents),
                    });
                }
                if !deadband_cents.is_finite() || deadband_cents < 0.0 {
                    return Err(TuningSpecError::InvalidDriftConfig {
                        reason: format!("漂移回拉死区 {} 音分不能为负", deadband_cents),
                    });
                }
            }
            DriftCompensationPolicy::BoundedWindow {
                max_abs_drift_cents,
            } => {
                if !max_abs_drift_cents.is_finite() || max_abs_drift_cents < 0.0 {
                    return Err(TuningSpecError::InvalidDriftConfig {
                        reason: format!("漂移限幅窗口 {} 音分不能为负", max_abs_drift_cents),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompensatedNotePitch {
    pub midi_note: u8,
    pub raw_frequency_hz: f64,
    pub compensated_frequency_hz: f64,
    pub raw_cents_from_12tet: f64,
    pub applied_compensation_cents: f64,
    pub effective_cents_from_12tet: f64,
    pub mpe_base_midi_note: u8,
    pub mpe_pitch_bend_14bit: u16,
    pub mpe_quantization_error_cents: f64,
    pub mpe_clipped: bool,
    pub mts_three_byte: [u8; 3],
    pub mts_quantization_error_cents: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCalibrationReport {
    pub mapped_keys: usize,
    pub unmapped_keys: usize,
    pub clipped_mpe_keys: usize,
    pub max_abs_deviation_12tet_cents: f64,
    pub max_abs_mpe_quant_error_cents: f64,
    pub rms_mpe_quant_error_cents: f64,
    pub max_abs_mts_quant_error_cents: f64,
    pub worst_mpe_error_midi_note: Option<u8>,
    pub current_uncompensated_drift_cents: f64,
    pub diagnostic_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCompensator {
    config: DriftCompensationConfig,
    accumulated_comma_drift_cents: f64,
    elapsed_minutes: f64,
    compensated_event_count: u64,
    total_pull_applied_cents: f64,
    max_observed_raw_drift_cents: f64,
}

impl DriftCompensator {
    pub fn new(config: DriftCompensationConfig) -> Result<Self, TuningSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            accumulated_comma_drift_cents: 0.0,
            elapsed_minutes: 0.0,
            compensated_event_count: 0,
            total_pull_applied_cents: 0.0,
            max_observed_raw_drift_cents: 0.0,
        })
    }

    pub fn config(&self) -> &DriftCompensationConfig {
        &self.config
    }

    pub fn syntonic_comma_cents() -> f64 {
        SYNTONIC_COMMA_CENTS
    }

    pub fn pythagorean_comma_cents() -> f64 {
        PYTHAGOREAN_COMMA_CENTS
    }

    pub fn compensated_event_count(&self) -> u64 {
        self.compensated_event_count
    }

    pub fn total_pull_applied_cents(&self) -> f64 {
        self.total_pull_applied_cents
    }

    pub fn max_observed_raw_drift_cents(&self) -> f64 {
        self.max_observed_raw_drift_cents
    }

    pub fn current_raw_drift_cents(&self) -> f64 {
        self.accumulated_comma_drift_cents
            + self.elapsed_minutes * self.config.thermal_drift_cents_per_minute
    }

    pub fn reset_drift_state(&mut self) {
        self.accumulated_comma_drift_cents = 0.0;
        self.elapsed_minutes = 0.0;
        self.compensated_event_count = 0;
        self.total_pull_applied_cents = 0.0;
        self.max_observed_raw_drift_cents = 0.0;
    }

    pub fn inject_comma_drift(&mut self, delta_cents: f64) -> Result<f64, TuningSpecError> {
        if !delta_cents.is_finite() {
            return Err(TuningSpecError::InvalidDriftConfig {
                reason: String::from("注入的音差漂移量必须为有限数值"),
            });
        }
        self.accumulated_comma_drift_cents += delta_cents;
        let current = self.current_raw_drift_cents();
        if current.abs() > self.max_observed_raw_drift_cents {
            self.max_observed_raw_drift_cents = current.abs();
        }
        Ok(current)
    }

    pub fn advance_thermal_clock(&mut self, delta_minutes: f64) -> Result<f64, TuningSpecError> {
        if !delta_minutes.is_finite() || delta_minutes < 0.0 {
            return Err(TuningSpecError::InvalidDriftConfig {
                reason: String::from("温漂推进时长必须为非负有限数值"),
            });
        }
        self.elapsed_minutes += delta_minutes;
        let current = self.current_raw_drift_cents();
        if current.abs() > self.max_observed_raw_drift_cents {
            self.max_observed_raw_drift_cents = current.abs();
        }
        Ok(current)
    }

    pub fn evaluate_key(
        &mut self,
        table: &CompiledTuningTable,
        midi_note: u8,
    ) -> Result<Option<CompensatedNotePitch>, TuningSpecError> {
        let entry = table.key(midi_note)?;
        let MidiKeyMappingState::Mapped {
            cents_from_reference,
            frequency_hz,
            deviation_from_12tet_cents,
            ..
        } = entry.state
        else {
            return Ok(None);
        };

        let raw_drift = self.current_raw_drift_cents();
        let (policy_offset, state_pull) = self.compute_policy_compensation(raw_drift);
        if state_pull != 0.0 {
            self.accumulated_comma_drift_cents += state_pull;
            self.total_pull_applied_cents += state_pull.abs();
        }
        self.compensated_event_count = self.compensated_event_count.saturating_add(1);

        let pitch = self.build_compensated_pitch(
            midi_note,
            cents_from_reference,
            frequency_hz,
            deviation_from_12tet_cents,
            policy_offset,
        )?;
        Ok(Some(pitch))
    }

    pub fn evaluate_key_readonly(
        &self,
        table: &CompiledTuningTable,
        midi_note: u8,
    ) -> Result<Option<CompensatedNotePitch>, TuningSpecError> {
        let entry = table.key(midi_note)?;
        let MidiKeyMappingState::Mapped {
            cents_from_reference,
            frequency_hz,
            deviation_from_12tet_cents,
            ..
        } = entry.state
        else {
            return Ok(None);
        };

        let raw_drift = self.current_raw_drift_cents();
        let (policy_offset, _) = self.compute_policy_compensation(raw_drift);
        let pitch = self.build_compensated_pitch(
            midi_note,
            cents_from_reference,
            frequency_hz,
            deviation_from_12tet_cents,
            policy_offset,
        )?;
        Ok(Some(pitch))
    }

    pub fn audit_table(&self, table: &CompiledTuningTable) -> DriftCalibrationReport {
        let mut mapped_keys = 0_usize;
        let mut unmapped_keys = 0_usize;
        let mut clipped_mpe_keys = 0_usize;
        let mut max_abs_deviation_12tet_cents = 0.0_f64;
        let mut max_abs_mpe_quant_error_cents = 0.0_f64;
        let mut mpe_sq_sum = 0.0_f64;
        let mut max_abs_mts_quant_error_cents = 0.0_f64;
        let mut worst_mpe_error_midi_note: Option<u8> = None;

        for note in 0..MIDI_NOTE_COUNT {
            let midi_note = note as u8;
            match self.evaluate_key_readonly(table, midi_note) {
                Ok(Some(pitch)) => {
                    mapped_keys += 1;
                    if pitch.mpe_clipped {
                        clipped_mpe_keys += 1;
                    }
                    let abs_dev = pitch.effective_cents_from_12tet.abs();
                    if abs_dev > max_abs_deviation_12tet_cents {
                        max_abs_deviation_12tet_cents = abs_dev;
                    }
                    let abs_mpe = pitch.mpe_quantization_error_cents.abs();
                    mpe_sq_sum += abs_mpe * abs_mpe;
                    if abs_mpe > max_abs_mpe_quant_error_cents {
                        max_abs_mpe_quant_error_cents = abs_mpe;
                        worst_mpe_error_midi_note = Some(midi_note);
                    }
                    let abs_mts = pitch.mts_quantization_error_cents.abs();
                    if abs_mts > max_abs_mts_quant_error_cents {
                        max_abs_mts_quant_error_cents = abs_mts;
                    }
                }
                Ok(None) | Err(_) => {
                    unmapped_keys += 1;
                }
            }
        }

        let rms_mpe_quant_error_cents = if mapped_keys > 0 {
            (mpe_sq_sum / (mapped_keys as f64)).sqrt()
        } else {
            0.0
        };

        let current_uncompensated_drift_cents = self.current_raw_drift_cents();
        let worst_note_label = match worst_mpe_error_midi_note {
            Some(note) => format!("MIDI {}", note),
            None => String::from("无"),
        };

        let diagnostic_summary_zh = format!(
            "音阶「{}」校准审计完成：已映射 {} 键，未映射 {} 键，MPE 弯音削波 {} 键；最大 12-TET 偏差 {:.3} 音分；MPE 量化最大误差 {:.4} 音分（最差键：{}，均方根 {:.4} 音分）；MTS 三字节最大误差 {:.4} 音分；当前累计漂移 {:.3} 音分。",
            table.scale_description,
            mapped_keys,
            unmapped_keys,
            clipped_mpe_keys,
            max_abs_deviation_12tet_cents,
            max_abs_mpe_quant_error_cents,
            worst_note_label,
            rms_mpe_quant_error_cents,
            max_abs_mts_quant_error_cents,
            current_uncompensated_drift_cents
        );

        DriftCalibrationReport {
            mapped_keys,
            unmapped_keys,
            clipped_mpe_keys,
            max_abs_deviation_12tet_cents,
            max_abs_mpe_quant_error_cents,
            rms_mpe_quant_error_cents,
            max_abs_mts_quant_error_cents,
            worst_mpe_error_midi_note,
            current_uncompensated_drift_cents,
            diagnostic_summary_zh,
        }
    }

    fn compute_policy_compensation(&self, raw_drift: f64) -> (f64, f64) {
        match self.config.policy {
            DriftCompensationPolicy::Bypass => (raw_drift, 0.0),
            DriftCompensationPolicy::ReferenceAnchorLock => (0.0, -raw_drift),
            DriftCompensationPolicy::AdaptiveAnchorPull {
                pull_rate_per_event,
                max_step_cents,
                deadband_cents,
            } => {
                if raw_drift.abs() <= deadband_cents {
                    (raw_drift, 0.0)
                } else {
                    let excess = raw_drift.abs() - deadband_cents;
                    let step = (excess * pull_rate_per_event)
                        .min(max_step_cents)
                        .min(raw_drift.abs());
                    let pull = -raw_drift.signum() * step;
                    (raw_drift + pull, pull)
                }
            }
            DriftCompensationPolicy::BoundedWindow {
                max_abs_drift_cents,
            } => {
                let clamped = raw_drift.clamp(-max_abs_drift_cents, max_abs_drift_cents);
                let pull = clamped - raw_drift;
                (clamped, pull)
            }
        }
    }

    fn build_compensated_pitch(
        &self,
        midi_note: u8,
        cents_from_reference: f64,
        raw_frequency_hz: f64,
        raw_cents_from_12tet: f64,
        policy_residual_drift_cents: f64,
    ) -> Result<CompensatedNotePitch, TuningSpecError> {
        let octaves_from_reference = cents_from_reference / CENTS_PER_OCTAVE;
        let stretch_cents = octaves_from_reference * self.config.octave_stretch_cents_per_octave;
        let per_key_cents = match self.config.per_key_calibration_cents.get(&midi_note) {
            Some(offset) => *offset,
            None => 0.0,
        };

        let applied_compensation_cents = self.config.master_detune_cents
            + stretch_cents
            + per_key_cents
            + policy_residual_drift_cents;

        let compensated_frequency_hz =
            raw_frequency_hz * cents_to_frequency_ratio(applied_compensation_cents);
        let effective_cents_from_12tet = raw_cents_from_12tet + applied_compensation_cents;

        let (mpe_base_midi_note, mpe_pitch_bend_14bit, mpe_quantization_error_cents, mpe_clipped) =
            encode_mpe_pitch_bend(
                effective_cents_from_12tet,
                midi_note,
                self.config.mpe_bend_range_semitones,
            )?;

        let mts_three_byte = encode_mts_three_byte(compensated_frequency_hz)?;
        let decoded_mts_hz = decode_mts_three_byte(mts_three_byte)?;
        let mts_quantization_error_cents =
            CENTS_PER_OCTAVE * (decoded_mts_hz / compensated_frequency_hz).log2();

        Ok(CompensatedNotePitch {
            midi_note,
            raw_frequency_hz,
            compensated_frequency_hz,
            raw_cents_from_12tet,
            applied_compensation_cents,
            effective_cents_from_12tet,
            mpe_base_midi_note,
            mpe_pitch_bend_14bit,
            mpe_quantization_error_cents,
            mpe_clipped,
            mts_three_byte,
            mts_quantization_error_cents,
        })
    }
}

pub fn encode_mpe_pitch_bend(
    target_cents_from_12tet: f64,
    base_midi_note: u8,
    bend_range_semitones: f64,
) -> Result<(u8, u16, f64, bool), TuningSpecError> {
    if base_midi_note > MIDI_MAX_NOTE {
        return Err(TuningSpecError::MidiNoteOutOfRange {
            midi_note: base_midi_note,
        });
    }
    if !bend_range_semitones.is_finite()
        || bend_range_semitones <= 0.0
        || bend_range_semitones > MAX_BEND_RANGE_SEMITONES
    {
        return Err(TuningSpecError::InvalidBendRange {
            semitones: bend_range_semitones,
        });
    }
    if !target_cents_from_12tet.is_finite() {
        return Err(TuningSpecError::InvalidDriftConfig {
            reason: String::from("目标 12-TET 音分偏移量必须为有限数值"),
        });
    }

    let range_cents = bend_range_semitones * CENTS_PER_SEMITONE;
    let normalized = target_cents_from_12tet / range_cents;
    let clipped = !(-1.0..=1.0).contains(&normalized);
    let clamped = normalized.clamp(-1.0, 1.0);

    let raw_bend = if clamped >= 0.0 {
        f64::from(PITCH_BEND_CENTER) + clamped * f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
    } else {
        f64::from(PITCH_BEND_CENTER) + clamped * f64::from(PITCH_BEND_CENTER)
    };
    let pitch_bend_14bit = raw_bend.round().clamp(0.0, f64::from(PITCH_BEND_MAX)) as u16;

    let quantized_norm = if pitch_bend_14bit >= PITCH_BEND_CENTER {
        f64::from(pitch_bend_14bit - PITCH_BEND_CENTER)
            / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
    } else {
        -f64::from(PITCH_BEND_CENTER - pitch_bend_14bit) / f64::from(PITCH_BEND_CENTER)
    };
    let quantized_cents = quantized_norm * range_cents;
    let quantization_error_cents = quantized_cents - target_cents_from_12tet;

    Ok((
        base_midi_note,
        pitch_bend_14bit,
        quantization_error_cents,
        clipped,
    ))
}

pub fn encode_mts_three_byte(frequency_hz: f64) -> Result<[u8; 3], TuningSpecError> {
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(TuningSpecError::InvalidFrequency { hz: frequency_hz });
    }
    let midi_float =
        f64::from(STANDARD_A4_MIDI_NOTE) + 12.0 * (frequency_hz / STANDARD_A4_HZ).log2();
    if midi_float <= 0.0 {
        return Ok([0, 0, 0]);
    }
    let max_semitone = f64::from(MIDI_MAX_NOTE) + (MTS_FRACTION_STEPS - 1.0) / MTS_FRACTION_STEPS;
    if midi_float >= max_semitone {
        return Ok([MIDI_MAX_NOTE, MIDI_MAX_NOTE, MIDI_MAX_NOTE]);
    }

    let mut semitone = midi_float.floor() as u32;
    let frac = midi_float - f64::from(semitone);
    let mut frac_units = (frac * MTS_FRACTION_STEPS).round() as u32;
    if frac_units >= MTS_FRACTION_STEPS as u32 {
        frac_units = 0;
        semitone = (semitone + 1).min(u32::from(MIDI_MAX_NOTE));
    }

    let msb = ((frac_units >> 7) & 0x7F) as u8;
    let lsb = (frac_units & 0x7F) as u8;
    Ok([semitone as u8, msb, lsb])
}

pub fn decode_mts_three_byte(bytes: [u8; 3]) -> Result<f64, TuningSpecError> {
    if bytes[0] > MIDI_MAX_NOTE || bytes[1] > MIDI_MAX_NOTE || bytes[2] > MIDI_MAX_NOTE {
        return Err(TuningSpecError::InvalidMtsBytes { bytes });
    }
    let frac_units = (u32::from(bytes[1]) << 7) | u32::from(bytes[2]);
    let midi_float = f64::from(bytes[0]) + f64::from(frac_units) / MTS_FRACTION_STEPS;
    Ok(STANDARD_A4_HZ * 2.0_f64.powf((midi_float - f64::from(STANDARD_A4_MIDI_NOTE)) / 12.0))
}

pub fn frequency_to_12tet_cents(frequency_hz: f64) -> Result<f64, TuningSpecError> {
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(TuningSpecError::InvalidFrequency { hz: frequency_hz });
    }
    Ok(CENTS_PER_OCTAVE * (frequency_hz / STANDARD_A4_HZ).log2())
}

pub fn cents_to_frequency_ratio(cents: f64) -> f64 {
    2.0_f64.powf(cents / CENTS_PER_OCTAVE)
}

fn standard_12tet_frequency_hz(midi_note: u8) -> f64 {
    let semitone_delta = i32::from(midi_note) - i32::from(STANDARD_A4_MIDI_NOTE);
    STANDARD_A4_HZ * 2.0_f64.powf(f64::from(semitone_delta) / 12.0)
}

fn resolve_key_relative_cents(
    midi_note: u8,
    scale: &SclScale,
    mapping: &KbmMapping,
    formal_octave_cents: f64,
) -> Option<(i32, usize, f64)> {
    let delta = i32::from(midi_note) - i32::from(mapping.middle_note);
    if mapping.map_size == 0 {
        let scale_len = scale.note_count() as i32;
        if scale_len <= 0 {
            return None;
        }
        let period_index = delta.div_euclid(scale_len);
        let scale_degree = delta.rem_euclid(scale_len) as usize;
        let degree_cents = scale.degree_cents(scale_degree)?;
        let total_cents = degree_cents + f64::from(period_index) * formal_octave_cents;
        Some((period_index, scale_degree, total_cents))
    } else {
        let pattern_len = mapping.map_size as i32;
        let period_index = delta.div_euclid(pattern_len);
        let slot_index = delta.rem_euclid(pattern_len) as usize;
        let slot = mapping.slots.get(slot_index).copied()?;
        match slot {
            KbmSlot::Unmapped => None,
            KbmSlot::Mapped(scale_degree) => {
                let degree_cents = scale.degree_cents(scale_degree)?;
                let total_cents = degree_cents + f64::from(period_index) * formal_octave_cents;
                Some((period_index, scale_degree, total_cents))
            }
        }
    }
}

fn parse_scl_pitch_token(
    line_number: usize,
    token: &str,
) -> Result<SclPitchValue, TuningSpecError> {
    if token.is_empty() {
        return Err(TuningSpecError::InvalidPitchToken {
            line_number,
            raw: token.to_string(),
        });
    }
    if token.contains('.') {
        if token.contains('/') {
            return Err(TuningSpecError::InvalidPitchToken {
                line_number,
                raw: token.to_string(),
            });
        }
        let cents = token
            .parse::<f64>()
            .map_err(|_| TuningSpecError::InvalidPitchToken {
                line_number,
                raw: token.to_string(),
            })?;
        return Ok(SclPitchValue::Cents(cents));
    }

    if let Some((num_str, den_str)) = token.split_once('/') {
        if den_str.contains('/') {
            return Err(TuningSpecError::InvalidPitchToken {
                line_number,
                raw: token.to_string(),
            });
        }
        let numerator = num_str
            .parse::<u64>()
            .map_err(|_| TuningSpecError::InvalidPitchToken {
                line_number,
                raw: token.to_string(),
            })?;
        let denominator =
            den_str
                .parse::<u64>()
                .map_err(|_| TuningSpecError::InvalidPitchToken {
                    line_number,
                    raw: token.to_string(),
                })?;
        if denominator == 0 {
            return Err(TuningSpecError::ZeroRatioDenominator {
                line_number,
                raw: token.to_string(),
            });
        }
        if numerator == 0 {
            return Err(TuningSpecError::NonPositivePitchValue {
                line_number,
                cents: 0.0,
            });
        }
        let (n, d) = reduce_ratio(numerator, denominator);
        return Ok(SclPitchValue::Ratio {
            numerator: n,
            denominator: d,
        });
    }

    let numerator = token
        .parse::<u64>()
        .map_err(|_| TuningSpecError::InvalidPitchToken {
            line_number,
            raw: token.to_string(),
        })?;
    if numerator == 0 {
        return Err(TuningSpecError::NonPositivePitchValue {
            line_number,
            cents: 0.0,
        });
    }
    Ok(SclPitchValue::Ratio {
        numerator,
        denominator: 1,
    })
}

fn parse_kbm_usize(
    field_name: &'static str,
    line_number: usize,
    raw: &str,
) -> Result<usize, TuningSpecError> {
    let token = match raw.split_whitespace().next() {
        Some(tok) => tok,
        None => "",
    };
    token
        .parse::<usize>()
        .map_err(|_| TuningSpecError::InvalidKbmField {
            field_name,
            line_number,
            raw: raw.to_string(),
        })
}

fn parse_kbm_midi_u8(
    field_name: &'static str,
    line_number: usize,
    raw: &str,
) -> Result<u8, TuningSpecError> {
    let value = parse_kbm_usize(field_name, line_number, raw)?;
    if value > usize::from(MIDI_MAX_NOTE) {
        return Err(TuningSpecError::InvalidKbmField {
            field_name,
            line_number,
            raw: raw.to_string(),
        });
    }
    Ok(value as u8)
}

fn reduce_ratio(numerator: u64, denominator: u64) -> (u64, u64) {
    let divisor = gcd_u64(numerator, denominator);
    if divisor == 0 {
        (numerator, denominator)
    } else {
        (numerator / divisor, denominator / divisor)
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[cfg(test)]
mod tests;
