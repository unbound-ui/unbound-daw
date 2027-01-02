use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_A4_HZ: f64 = 440.0;
const MIN_REFERENCE_FREQ_HZ: f64 = 1.0;
const MAX_REFERENCE_FREQ_HZ: f64 = 20_000.0;
const MAX_KBM_MAP_SIZE: usize = 128;
const MAX_MIDI_KEY: u8 = 127;
const MAX_ABS_CENTS_LIMIT: f64 = 24_000.0;
const DEFAULT_OCTAVE_CENTS: f64 = 1_200.0;
const DEFAULT_TWELVE_TET_SIZE: usize = 12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum ScalaTableError {
    EmptyInput,
    InvalidSclHeader {
        line: usize,
    },
    InvalidNoteCount {
        raw: String,
    },
    InvalidPitchValue {
        line: usize,
        raw: String,
    },
    NonPositiveRatio {
        line: usize,
        numerator: i64,
        denominator: i64,
    },
    NonFiniteCents {
        line: usize,
    },
    DegreeCountMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidKbmField {
        line: usize,
        field: &'static str,
        raw: String,
    },
    InvalidKbmSize {
        size: usize,
    },
    InvalidMidiKey {
        key: i32,
        field: &'static str,
    },
    InvalidKeyBounds {
        first: u8,
        last: u8,
    },
    InvalidReferenceFreq {
        freq_hz: f64,
    },
    InvalidOctaveDegree {
        octave_degree: usize,
        scale_size: usize,
    },
    EmptyMappingEntries,
    EmptyScaleEntries,
    DegreeOutOfRange {
        degree: usize,
        scale_size: usize,
    },
    KeyOutOfRange {
        key: u8,
    },
    CentsOutOfRange {
        cents: f64,
    },
    InvalidBendRange {
        semitones: f64,
    },
    InvalidRatioValue {
        ratio: f64,
    },
    DuplicatePeriodDivision,
}

impl ScalaTableError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyInput => "音律文件输入内容为空".to_string(),
            Self::InvalidSclHeader { line } => {
                format!("第 {line} 行缺少有效的 Scala (.scl) 文件头")
            }
            Self::InvalidNoteCount { raw } => {
                format!("音阶音数声明无效：{raw}")
            }
            Self::InvalidPitchValue { line, raw } => {
                format!("第 {line} 行音高定义语法无效：{raw}")
            }
            Self::NonPositiveRatio {
                line,
                numerator,
                denominator,
            } => format!("第 {line} 行频率比必须为正数：{numerator}/{denominator}"),
            Self::NonFiniteCents { line } => {
                format!("第 {line} 行音分数值不是有限浮点数")
            }
            Self::DegreeCountMismatch { declared, actual } => {
                format!("音阶音数不匹配：声明 {declared} 个，实际解析 {actual} 个")
            }
            Self::InvalidKbmField { line, field, raw } => {
                format!("第 {line} 行键盘映射字段“{field}”无效：{raw}")
            }
            Self::InvalidKbmSize { size } => {
                format!("键盘映射表长度 {size} 超出允许范围（0..=128）")
            }
            Self::InvalidMidiKey { key, field } => {
                format!("键盘映射字段“{field}”的 MIDI 键号 {key} 超出 0..=127")
            }
            Self::InvalidKeyBounds { first, last } => {
                format!("键盘映射键位范围无效：起始键 {first} 大于结束键 {last}")
            }
            Self::InvalidReferenceFreq { freq_hz } => {
                format!("参考基准频率无效：{freq_hz} Hz（需在 1.0..=20000.0 Hz 且为有限值）")
            }
            Self::InvalidOctaveDegree {
                octave_degree,
                scale_size,
            } => format!("八度等价音级索引 {octave_degree} 超出音阶长度 {scale_size}"),
            Self::EmptyMappingEntries => "键盘映射表不包含任何有效映射项".to_string(),
            Self::EmptyScaleEntries => "音律定义至少需要包含一个音级".to_string(),
            Self::DegreeOutOfRange { degree, scale_size } => {
                format!("音级索引 {degree} 超出音阶有效范围（0..{scale_size}）")
            }
            Self::KeyOutOfRange { key } => format!("MIDI 键号 {key} 超出 0..=127 范围"),
            Self::CentsOutOfRange { cents } => {
                format!("音分偏移值 {cents} 超出安全范围或非有限值")
            }
            Self::InvalidBendRange { semitones } => {
                format!("MPE 弯音范围无效：{semitones} 半音（需为正有限值）")
            }
            Self::InvalidRatioValue { ratio } => {
                format!("频率比值无效：{ratio}（需为正有限值）")
            }
            Self::DuplicatePeriodDivision => "音律周期音分必须为严格正数".to_string(),
        }
    }
}

impl fmt::Display for ScalaTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl core::error::Error for ScalaTableError {}

#[derive(Clone, Debug, PartialEq)]
pub enum SclPitchEntry {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl SclPitchEntry {
    pub fn to_cents(&self) -> Result<f64, ScalaTableError> {
        match self {
            Self::Cents(cents) => {
                if !cents.is_finite() || cents.abs() > MAX_ABS_CENTS_LIMIT {
                    return Err(ScalaTableError::CentsOutOfRange { cents: *cents });
                }
                Ok(*cents)
            }
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if *numerator == 0 || *denominator == 0 {
                    return Err(ScalaTableError::InvalidRatioValue { ratio: 0.0 });
                }
                let ratio = (*numerator as f64) / (*denominator as f64);
                freq_ratio_to_cents(ratio)
            }
        }
    }

    pub fn to_ratio(&self) -> Result<f64, ScalaTableError> {
        match self {
            Self::Cents(cents) => {
                if !cents.is_finite() || cents.abs() > MAX_ABS_CENTS_LIMIT {
                    return Err(ScalaTableError::CentsOutOfRange { cents: *cents });
                }
                Ok(cents_to_freq_ratio(*cents))
            }
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if *numerator == 0 || *denominator == 0 {
                    return Err(ScalaTableError::InvalidRatioValue { ratio: 0.0 });
                }
                let ratio = (*numerator as f64) / (*denominator as f64);
                if !ratio.is_finite() || ratio <= 0.0 {
                    return Err(ScalaTableError::InvalidRatioValue { ratio });
                }
                Ok(ratio)
            }
        }
    }

    pub fn format_scl(&self) -> String {
        match self {
            Self::Cents(cents) => format!("{cents:.6}"),
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if *denominator == 1 {
                    format!("{numerator}/1")
                } else {
                    format!("{numerator}/{denominator}")
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SclScale {
    pub description: String,
    pub entries: Vec<SclPitchEntry>,
}

impl SclScale {
    pub fn degree_count(&self) -> usize {
        self.entries.len()
    }

    pub fn period_cents(&self) -> Result<f64, ScalaTableError> {
        let last = self
            .entries
            .last()
            .ok_or(ScalaTableError::EmptyScaleEntries)?;
        let period = last.to_cents()?;
        if !period.is_finite() || period <= 0.0 {
            return Err(ScalaTableError::DuplicatePeriodDivision);
        }
        Ok(period)
    }

    pub fn degree_cents(&self, index: usize) -> Result<f64, ScalaTableError> {
        if index == 0 {
            return Ok(0.0);
        }
        let entry = self
            .entries
            .get(index - 1)
            .ok_or(ScalaTableError::DegreeOutOfRange {
                degree: index,
                scale_size: self.entries.len(),
            })?;
        entry.to_cents()
    }

    pub fn is_monotonic(&self) -> bool {
        let mut prev = 0.0_f64;
        for entry in &self.entries {
            match entry.to_cents() {
                Ok(cents) => {
                    if cents <= prev {
                        return false;
                    }
                    prev = cents;
                }
                Err(_) => return false,
            }
        }
        true
    }

    pub fn is_octave_equivalent(&self, tolerance_cents: f64) -> bool {
        if !tolerance_cents.is_finite() || tolerance_cents < 0.0 {
            return false;
        }
        match self.period_cents() {
            Ok(period) => (period - DEFAULT_OCTAVE_CENTS).abs() <= tolerance_cents,
            Err(_) => false,
        }
    }

    pub fn format_scl(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + 4);
        lines.push("! exported by unbound-daw".to_string());
        lines.push(self.description.clone());
        lines.push(self.entries.len().to_string());
        lines.push("!".to_string());
        for entry in &self.entries {
            lines.push(entry.format_scl());
        }
        lines.join("\n")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct KbmMapping {
    pub map_size: usize,
    pub first_midi_key: u8,
    pub last_midi_key: u8,
    pub middle_note: u8,
    pub reference_note: u8,
    pub reference_freq_hz: f64,
    pub octave_degree: usize,
    pub entries: Vec<Option<usize>>,
}

impl KbmMapping {
    pub fn standard_12tet() -> Self {
        let mut entries = Vec::with_capacity(DEFAULT_TWELVE_TET_SIZE);
        for degree in 0..DEFAULT_TWELVE_TET_SIZE {
            entries.push(Some(degree));
        }
        Self {
            map_size: DEFAULT_TWELVE_TET_SIZE,
            first_midi_key: 0,
            last_midi_key: MAX_MIDI_KEY,
            middle_note: 60,
            reference_note: 69,
            reference_freq_hz: DEFAULT_A4_HZ,
            octave_degree: DEFAULT_TWELVE_TET_SIZE,
            entries,
        }
    }

    pub fn chromatically_for_scale(
        scale_size: usize,
        reference_note: u8,
        reference_freq_hz: f64,
    ) -> Result<Self, ScalaTableError> {
        if scale_size == 0 {
            return Err(ScalaTableError::EmptyScaleEntries);
        }
        if scale_size > MAX_KBM_MAP_SIZE {
            return Err(ScalaTableError::InvalidKbmSize { size: scale_size });
        }
        if reference_note > MAX_MIDI_KEY {
            return Err(ScalaTableError::InvalidMidiKey {
                key: i32::from(reference_note),
                field: "reference_note",
            });
        }
        if !reference_freq_hz.is_finite()
            || reference_freq_hz < MIN_REFERENCE_FREQ_HZ
            || reference_freq_hz > MAX_REFERENCE_FREQ_HZ
        {
            return Err(ScalaTableError::InvalidReferenceFreq {
                freq_hz: reference_freq_hz,
            });
        }
        let mut entries = Vec::with_capacity(scale_size);
        for degree in 0..scale_size {
            entries.push(Some(degree));
        }
        Ok(Self {
            map_size: scale_size,
            first_midi_key: 0,
            last_midi_key: MAX_MIDI_KEY,
            middle_note: 60,
            reference_note,
            reference_freq_hz,
            octave_degree: scale_size,
            entries,
        })
    }

    pub fn validate(&self, scale: &SclScale) -> Result<(), ScalaTableError> {
        let scale_size = scale.degree_count();
        if scale_size == 0 {
            return Err(ScalaTableError::EmptyScaleEntries);
        }
        if self.map_size > MAX_KBM_MAP_SIZE {
            return Err(ScalaTableError::InvalidKbmSize {
                size: self.map_size,
            });
        }
        if self.first_midi_key > MAX_MIDI_KEY {
            return Err(ScalaTableError::InvalidMidiKey {
                key: i32::from(self.first_midi_key),
                field: "first_midi_key",
            });
        }
        if self.last_midi_key > MAX_MIDI_KEY {
            return Err(ScalaTableError::InvalidMidiKey {
                key: i32::from(self.last_midi_key),
                field: "last_midi_key",
            });
        }
        if self.first_midi_key > self.last_midi_key {
            return Err(ScalaTableError::InvalidKeyBounds {
                first: self.first_midi_key,
                last: self.last_midi_key,
            });
        }
        if self.middle_note > MAX_MIDI_KEY {
            return Err(ScalaTableError::InvalidMidiKey {
                key: i32::from(self.middle_note),
                field: "middle_note",
            });
        }
        if self.reference_note > MAX_MIDI_KEY {
            return Err(ScalaTableError::InvalidMidiKey {
                key: i32::from(self.reference_note),
                field: "reference_note",
            });
        }
        if !self.reference_freq_hz.is_finite()
            || self.reference_freq_hz < MIN_REFERENCE_FREQ_HZ
            || self.reference_freq_hz > MAX_REFERENCE_FREQ_HZ
        {
            return Err(ScalaTableError::InvalidReferenceFreq {
                freq_hz: self.reference_freq_hz,
            });
        }
        let effective_octave = if self.octave_degree == 0 {
            scale_size
        } else {
            self.octave_degree
        };
        if effective_octave > scale_size {
            return Err(ScalaTableError::InvalidOctaveDegree {
                octave_degree: self.octave_degree,
                scale_size,
            });
        }
        if self.map_size > 0 && self.entries.len() != self.map_size {
            return Err(ScalaTableError::InvalidKbmSize {
                size: self.entries.len(),
            });
        }
        for slot in &self.entries {
            if let Some(degree) = slot
                && *degree >= scale_size
            {
                return Err(ScalaTableError::DegreeOutOfRange {
                    degree: *degree,
                    scale_size,
                });
            }
        }
        Ok(())
    }

    pub fn format_kbm(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + 8);
        lines.push("! exported by unbound-daw".to_string());
        lines.push(self.map_size.to_string());
        lines.push(self.first_midi_key.to_string());
        lines.push(self.last_midi_key.to_string());
        lines.push(self.middle_note.to_string());
        lines.push(self.reference_note.to_string());
        lines.push(format!("{:.6}", self.reference_freq_hz));
        lines.push(self.octave_degree.to_string());
        for slot in &self.entries {
            match slot {
                Some(degree) => lines.push(degree.to_string()),
                None => lines.push("x".to_string()),
            }
        }
        lines.join("\n")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScalePresetKind {
    Equal12,
    JustIntonation5Limit,
    Pythagorean12,
    QuarterTone24,
    Slendro5,
    BohlenPierce13,
    MeanToneQuarterComma,
}

impl ScalePresetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Equal12 => "十二平均律",
            Self::JustIntonation5Limit => "五限纯律",
            Self::Pythagorean12 => "五度相生律",
            Self::QuarterTone24 => "二十四平均律（四分之一音）",
            Self::Slendro5 => "甘美兰斯伦德罗五声音阶",
            Self::BohlenPierce13 => "博伦-皮尔斯十三音音阶",
            Self::MeanToneQuarterComma => "四分之一音差中庸全音律",
        }
    }
}

pub fn build_preset_scale(preset: ScalePresetKind) -> SclScale {
    match preset {
        ScalePresetKind::Equal12 => {
            let mut entries = Vec::with_capacity(12);
            for step in 1..=12 {
                entries.push(SclPitchEntry::Cents((step as f64) * 100.0));
            }
            SclScale {
                description: "12-tone equal temperament".to_string(),
                entries,
            }
        }
        ScalePresetKind::JustIntonation5Limit => {
            let ratios = [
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
            let entries = ratios
                .iter()
                .map(|(n, d)| SclPitchEntry::Ratio {
                    numerator: *n,
                    denominator: *d,
                })
                .collect();
            SclScale {
                description: "5-limit just intonation".to_string(),
                entries,
            }
        }
        ScalePresetKind::Pythagorean12 => {
            let ratios = [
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
            let entries = ratios
                .iter()
                .map(|(n, d)| SclPitchEntry::Ratio {
                    numerator: *n,
                    denominator: *d,
                })
                .collect();
            SclScale {
                description: "Pythagorean 12-tone tuning".to_string(),
                entries,
            }
        }
        ScalePresetKind::QuarterTone24 => {
            let mut entries = Vec::with_capacity(24);
            for step in 1..=24 {
                entries.push(SclPitchEntry::Cents((step as f64) * 50.0));
            }
            SclScale {
                description: "24-tone equal temperament".to_string(),
                entries,
            }
        }
        ScalePresetKind::Slendro5 => {
            let cents = [240.0, 480.0, 720.0, 960.0, 1_200.0];
            let entries = cents.iter().map(|c| SclPitchEntry::Cents(*c)).collect();
            SclScale {
                description: "Slendro 5-tone approximation".to_string(),
                entries,
            }
        }
        ScalePresetKind::BohlenPierce13 => {
            let ratios = [
                (27, 25),
                (25, 21),
                (9, 7),
                (7, 5),
                (75, 49),
                (5, 3),
                (9, 5),
                (49, 25),
                (15, 7),
                (7, 3),
                (63, 25),
                (25, 9),
                (3, 1),
            ];
            let entries = ratios
                .iter()
                .map(|(n, d)| SclPitchEntry::Ratio {
                    numerator: *n,
                    denominator: *d,
                })
                .collect();
            SclScale {
                description: "Bohlen-Pierce just 13-tone tritave".to_string(),
                entries,
            }
        }
        ScalePresetKind::MeanToneQuarterComma => {
            let cents = [
                76.049, 193.157, 310.265, 386.314, 503.422, 579.471, 696.578, 772.627, 889.735,
                1_006.843, 1_082.892, 1_200.0,
            ];
            let entries = cents.iter().map(|c| SclPitchEntry::Cents(*c)).collect();
            SclScale {
                description: "Quarter-comma meantone".to_string(),
                entries,
            }
        }
    }
}

pub fn parse_scl(text: &str) -> Result<SclScale, ScalaTableError> {
    if text.trim().is_empty() {
        return Err(ScalaTableError::EmptyInput);
    }
    let mut non_comment = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('!') {
            continue;
        }
        non_comment.push((idx + 1, trimmed));
    }
    if non_comment.len() < 2 {
        return Err(ScalaTableError::InvalidSclHeader { line: 1 });
    }
    let description = non_comment[0].1.to_string();
    let count_line = non_comment[1];
    let declared_count = count_line
        .1
        .split_whitespace()
        .next()
        .ok_or_else(|| ScalaTableError::InvalidNoteCount {
            raw: count_line.1.to_string(),
        })?
        .parse::<usize>()
        .map_err(|_| ScalaTableError::InvalidNoteCount {
            raw: count_line.1.to_string(),
        })?;
    if declared_count == 0 {
        return Err(ScalaTableError::EmptyScaleEntries);
    }

    let mut entries = Vec::with_capacity(declared_count);
    for (line_no, raw) in non_comment.iter().skip(2) {
        if raw.is_empty() {
            continue;
        }
        let token = match raw.split_whitespace().next() {
            Some(value) => value,
            None => continue,
        };
        entries.push(parse_scl_pitch_token(token, *line_no)?);
    }

    if entries.len() != declared_count {
        return Err(ScalaTableError::DegreeCountMismatch {
            declared: declared_count,
            actual: entries.len(),
        });
    }

    Ok(SclScale {
        description,
        entries,
    })
}

fn parse_scl_pitch_token(token: &str, line: usize) -> Result<SclPitchEntry, ScalaTableError> {
    if token.contains('.') {
        let cents = token
            .parse::<f64>()
            .map_err(|_| ScalaTableError::InvalidPitchValue {
                line,
                raw: token.to_string(),
            })?;
        if !cents.is_finite() {
            return Err(ScalaTableError::NonFiniteCents { line });
        }
        if cents.abs() > MAX_ABS_CENTS_LIMIT {
            return Err(ScalaTableError::CentsOutOfRange { cents });
        }
        return Ok(SclPitchEntry::Cents(cents));
    }

    if let Some((num_raw, den_raw)) = token.split_once('/') {
        let num_signed =
            num_raw
                .trim()
                .parse::<i64>()
                .map_err(|_| ScalaTableError::InvalidPitchValue {
                    line,
                    raw: token.to_string(),
                })?;
        let den_signed =
            den_raw
                .trim()
                .parse::<i64>()
                .map_err(|_| ScalaTableError::InvalidPitchValue {
                    line,
                    raw: token.to_string(),
                })?;
        if num_signed <= 0 || den_signed <= 0 {
            return Err(ScalaTableError::NonPositiveRatio {
                line,
                numerator: num_signed,
                denominator: den_signed,
            });
        }
        let numerator =
            u64::try_from(num_signed).map_err(|_| ScalaTableError::NonPositiveRatio {
                line,
                numerator: num_signed,
                denominator: den_signed,
            })?;
        let denominator =
            u64::try_from(den_signed).map_err(|_| ScalaTableError::NonPositiveRatio {
                line,
                numerator: num_signed,
                denominator: den_signed,
            })?;
        return Ok(SclPitchEntry::Ratio {
            numerator,
            denominator,
        });
    }

    let whole_signed = token
        .parse::<i64>()
        .map_err(|_| ScalaTableError::InvalidPitchValue {
            line,
            raw: token.to_string(),
        })?;
    if whole_signed <= 0 {
        return Err(ScalaTableError::NonPositiveRatio {
            line,
            numerator: whole_signed,
            denominator: 1,
        });
    }
    let numerator = u64::try_from(whole_signed).map_err(|_| ScalaTableError::NonPositiveRatio {
        line,
        numerator: whole_signed,
        denominator: 1,
    })?;
    Ok(SclPitchEntry::Ratio {
        numerator,
        denominator: 1,
    })
}

pub fn parse_kbm(text: &str) -> Result<KbmMapping, ScalaTableError> {
    if text.trim().is_empty() {
        return Err(ScalaTableError::EmptyInput);
    }
    let mut values = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('!') {
            continue;
        }
        let token = match trimmed.split_whitespace().next() {
            Some(value) => value,
            None => continue,
        };
        values.push((idx + 1, token));
    }
    if values.len() < 7 {
        return Err(ScalaTableError::InvalidKbmField {
            line: values.last().map_or(1, |(l, _)| *l),
            field: "header",
            raw: "映射文件头不足 7 个必填字段".to_string(),
        });
    }

    let map_size = parse_usize_field(values[0], "map_size")?;
    if map_size > MAX_KBM_MAP_SIZE {
        return Err(ScalaTableError::InvalidKbmSize { size: map_size });
    }
    let first_midi_key = parse_midi_key_field(values[1], "first_midi_key")?;
    let last_midi_key = parse_midi_key_field(values[2], "last_midi_key")?;
    if first_midi_key > last_midi_key {
        return Err(ScalaTableError::InvalidKeyBounds {
            first: first_midi_key,
            last: last_midi_key,
        });
    }
    let middle_note = parse_midi_key_field(values[3], "middle_note")?;
    let reference_note = parse_midi_key_field(values[4], "reference_note")?;
    let reference_freq_hz =
        values[5]
            .1
            .parse::<f64>()
            .map_err(|_| ScalaTableError::InvalidKbmField {
                line: values[5].0,
                field: "reference_freq_hz",
                raw: values[5].1.to_string(),
            })?;
    if !reference_freq_hz.is_finite()
        || reference_freq_hz < MIN_REFERENCE_FREQ_HZ
        || reference_freq_hz > MAX_REFERENCE_FREQ_HZ
    {
        return Err(ScalaTableError::InvalidReferenceFreq {
            freq_hz: reference_freq_hz,
        });
    }
    let octave_degree = parse_usize_field(values[6], "octave_degree")?;

    let mut entries = Vec::with_capacity(map_size);
    if map_size > 0 {
        if values.len() < 7 + map_size {
            return Err(ScalaTableError::InvalidKbmSize {
                size: values.len().saturating_sub(7),
            });
        }
        for entry_item in values.iter().skip(7).take(map_size) {
            if entry_item.1.eq_ignore_ascii_case("x") {
                entries.push(None);
            } else {
                let degree = parse_usize_field(*entry_item, "mapping_entry")?;
                entries.push(Some(degree));
            }
        }
    }

    Ok(KbmMapping {
        map_size,
        first_midi_key,
        last_midi_key,
        middle_note,
        reference_note,
        reference_freq_hz,
        octave_degree,
        entries,
    })
}

fn parse_usize_field(
    (line, raw): (usize, &str),
    field: &'static str,
) -> Result<usize, ScalaTableError> {
    raw.parse::<usize>()
        .map_err(|_| ScalaTableError::InvalidKbmField {
            line,
            field,
            raw: raw.to_string(),
        })
}

fn parse_midi_key_field(
    (line, raw): (usize, &str),
    field: &'static str,
) -> Result<u8, ScalaTableError> {
    let signed = raw
        .parse::<i32>()
        .map_err(|_| ScalaTableError::InvalidKbmField {
            line,
            field,
            raw: raw.to_string(),
        })?;
    if signed < 0 || signed > i32::from(MAX_MIDI_KEY) {
        return Err(ScalaTableError::InvalidMidiKey { key: signed, field });
    }
    u8::try_from(signed).map_err(|_| ScalaTableError::InvalidMidiKey { key: signed, field })
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyTuningEntry {
    pub midi_key: u8,
    pub mapped: bool,
    pub scale_degree: Option<usize>,
    pub period_offset: i32,
    pub frequency_hz: f64,
    pub standard_12tet_hz: f64,
    pub cents_from_12tet: f64,
    pub cents_from_reference: f64,
    pub fractional_midi: f64,
}

impl KeyTuningEntry {
    pub fn pitch_bend_14bit(&self, bend_range_semitones: f64) -> Result<u16, ScalaTableError> {
        if !bend_range_semitones.is_finite() || bend_range_semitones <= 0.0 {
            return Err(ScalaTableError::InvalidBendRange {
                semitones: bend_range_semitones,
            });
        }
        let semitone_offset = self.cents_from_12tet / 100.0;
        let normalized = (semitone_offset / bend_range_semitones).clamp(-1.0, 1.0);
        let centered = 8_192.0 + normalized * 8_191.0;
        Ok(centered.round().clamp(0.0, 16_383.0) as u16)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TuningDeviationStats {
    pub mapped_count: usize,
    pub unmapped_count: usize,
    pub max_abs_deviation_cents: f64,
    pub mean_abs_deviation_cents: f64,
    pub min_deviation_cents: f64,
    pub max_deviation_cents: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableDiffReport {
    pub key_deltas_cents: BTreeMap<u8, f64>,
    pub max_delta_cents: f64,
    pub changed_key_count: usize,
    pub unmapped_mismatch_keys: BTreeSet<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MicrotuningTable {
    pub scale_name: String,
    pub reference_note: u8,
    pub reference_freq_hz: f64,
    pub period_cents: f64,
    pub entries: BTreeMap<u8, KeyTuningEntry>,
    pub unmapped_keys: BTreeSet<u8>,
}

impl MicrotuningTable {
    pub fn entry(&self, midi_key: u8) -> Result<&KeyTuningEntry, ScalaTableError> {
        if midi_key > MAX_MIDI_KEY {
            return Err(ScalaTableError::KeyOutOfRange { key: midi_key });
        }
        self.entries
            .get(&midi_key)
            .ok_or(ScalaTableError::KeyOutOfRange { key: midi_key })
    }

    pub fn frequency_hz(&self, midi_key: u8) -> Result<f64, ScalaTableError> {
        Ok(self.entry(midi_key)?.frequency_hz)
    }

    pub fn cents_offset_from_12tet(&self, midi_key: u8) -> Result<f64, ScalaTableError> {
        Ok(self.entry(midi_key)?.cents_from_12tet)
    }

    pub fn cents_offset_table(&self) -> [f64; 128] {
        let mut table = [0.0_f64; 128];
        for key in 0..=MAX_MIDI_KEY {
            if let Some(item) = self.entries.get(&key) {
                table[usize::from(key)] = item.cents_from_12tet;
            }
        }
        table
    }

    pub fn nearest_mapped_key(&self, target_freq_hz: f64) -> Option<u8> {
        if !target_freq_hz.is_finite() || target_freq_hz <= 0.0 {
            return None;
        }
        let mut best_key = None;
        let mut best_abs_cents = f64::INFINITY;
        for (key, item) in &self.entries {
            if !item.mapped || item.frequency_hz <= 0.0 {
                continue;
            }
            let diff_cents = ((target_freq_hz / item.frequency_hz).log2() * 1_200.0).abs();
            if diff_cents < best_abs_cents {
                best_abs_cents = diff_cents;
                best_key = Some(*key);
            }
        }
        best_key
    }

    pub fn deviation_stats(&self) -> TuningDeviationStats {
        let mut mapped_count = 0usize;
        let mut unmapped_count = 0usize;
        let mut abs_sum = 0.0_f64;
        let mut max_abs = 0.0_f64;
        let mut min_dev = f64::INFINITY;
        let mut max_dev = f64::NEG_INFINITY;

        for item in self.entries.values() {
            if !item.mapped {
                unmapped_count += 1;
                continue;
            }
            mapped_count += 1;
            let dev = item.cents_from_12tet;
            let abs_dev = dev.abs();
            abs_sum += abs_dev;
            if abs_dev > max_abs {
                max_abs = abs_dev;
            }
            if dev < min_dev {
                min_dev = dev;
            }
            if dev > max_dev {
                max_dev = dev;
            }
        }

        if mapped_count == 0 {
            return TuningDeviationStats {
                mapped_count: 0,
                unmapped_count,
                max_abs_deviation_cents: 0.0,
                mean_abs_deviation_cents: 0.0,
                min_deviation_cents: 0.0,
                max_deviation_cents: 0.0,
            };
        }

        TuningDeviationStats {
            mapped_count,
            unmapped_count,
            max_abs_deviation_cents: max_abs,
            mean_abs_deviation_cents: abs_sum / (mapped_count as f64),
            min_deviation_cents: min_dev,
            max_deviation_cents: max_dev,
        }
    }

    pub fn build_mpe_pitch_bend_map(
        &self,
        bend_range_semitones: f64,
    ) -> Result<BTreeMap<u8, u16>, ScalaTableError> {
        let mut map = BTreeMap::new();
        for (key, item) in &self.entries {
            if item.mapped {
                map.insert(*key, item.pitch_bend_14bit(bend_range_semitones)?);
            }
        }
        Ok(map)
    }

    pub fn to_mts_sysex_tuning_offsets(&self) -> BTreeMap<u8, [u8; 3]> {
        let mut map = BTreeMap::new();
        for (key, item) in &self.entries {
            if item.mapped {
                map.insert(*key, quantize_cents_to_mts_bytes(item.fractional_midi));
            }
        }
        map
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for byte in self.scale_name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        hash ^= u64::from(self.reference_note);
        hash = hash.wrapping_mul(FNV1A_PRIME);
        for byte in self.reference_freq_hz.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for (key, item) in &self.entries {
            hash ^= u64::from(*key);
            hash = hash.wrapping_mul(FNV1A_PRIME);
            hash ^= u64::from(u8::from(item.mapped));
            hash = hash.wrapping_mul(FNV1A_PRIME);
            let quantized_microcents = (item.cents_from_12tet * 1_000.0).round() as i64;
            for byte in quantized_microcents.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
        }
        hash
    }

    pub fn export_summary_zh(&self) -> String {
        let stats = self.deviation_stats();
        format!(
            "音律表“{}”：参考键 {} = {:.3} Hz，周期 {:.3} 音分，已映射 {} 键，未映射 {} 键，最大绝对偏移 {:.3} 音分，平均绝对偏移 {:.3} 音分，校验和 {:#018x}",
            self.scale_name,
            self.reference_note,
            self.reference_freq_hz,
            self.period_cents,
            stats.mapped_count,
            stats.unmapped_count,
            stats.max_abs_deviation_cents,
            stats.mean_abs_deviation_cents,
            self.checksum_fnv1a64()
        )
    }
}

pub fn compile_tuning_table(
    scale: &SclScale,
    mapping: &KbmMapping,
) -> Result<MicrotuningTable, ScalaTableError> {
    mapping.validate(scale)?;
    let scale_size = scale.degree_count();
    let period_cents = scale.period_cents()?;
    let effective_map_size = if mapping.map_size == 0 {
        scale_size
    } else {
        mapping.map_size
    };
    let effective_octave_degree = if mapping.octave_degree == 0 {
        scale_size
    } else {
        mapping.octave_degree
    };
    let octave_cents = scale.degree_cents(effective_octave_degree)?;
    if !octave_cents.is_finite() || octave_cents <= 0.0 {
        return Err(ScalaTableError::DuplicatePeriodDivision);
    }

    let ref_cents_rel = compute_relative_cents_from_middle(
        mapping.reference_note,
        mapping,
        scale,
        effective_map_size,
        octave_cents,
    )?
    .ok_or(ScalaTableError::EmptyMappingEntries)?;

    let mut entries = BTreeMap::new();
    let mut unmapped_keys = BTreeSet::new();

    for key in 0..=MAX_MIDI_KEY {
        let standard_12tet_hz = midi_to_standard_freq_hz(key, DEFAULT_A4_HZ);
        if key < mapping.first_midi_key || key > mapping.last_midi_key {
            unmapped_keys.insert(key);
            entries.insert(
                key,
                KeyTuningEntry {
                    midi_key: key,
                    mapped: false,
                    scale_degree: None,
                    period_offset: 0,
                    frequency_hz: standard_12tet_hz,
                    standard_12tet_hz,
                    cents_from_12tet: 0.0,
                    cents_from_reference: 0.0,
                    fractional_midi: f64::from(key),
                },
            );
            continue;
        }

        let rel = i32::from(key) - i32::from(mapping.middle_note);
        let map_len_i32 =
            i32::try_from(effective_map_size).map_err(|_| ScalaTableError::InvalidKbmSize {
                size: effective_map_size,
            })?;
        let period_offset = rel.div_euclid(map_len_i32);
        let map_index = usize::try_from(rel.rem_euclid(map_len_i32))
            .map_err(|_| ScalaTableError::EmptyMappingEntries)?;

        let mapped_degree = if mapping.map_size == 0 {
            Some(map_index % scale_size)
        } else {
            mapping.entries.get(map_index).copied().flatten()
        };

        match mapped_degree {
            None => {
                unmapped_keys.insert(key);
                entries.insert(
                    key,
                    KeyTuningEntry {
                        midi_key: key,
                        mapped: false,
                        scale_degree: None,
                        period_offset,
                        frequency_hz: standard_12tet_hz,
                        standard_12tet_hz,
                        cents_from_12tet: 0.0,
                        cents_from_reference: 0.0,
                        fractional_midi: f64::from(key),
                    },
                );
            }
            Some(degree) => {
                let degree_cents = scale.degree_cents(degree)?;
                let cents_from_middle = degree_cents + (period_offset as f64) * octave_cents;
                let cents_from_reference = cents_from_middle - ref_cents_rel;
                let frequency_hz =
                    mapping.reference_freq_hz * cents_to_freq_ratio(cents_from_reference);
                let cents_from_12tet = freq_ratio_to_cents(frequency_hz / standard_12tet_hz)?;
                let fractional_midi = f64::from(key) + cents_from_12tet / 100.0;
                entries.insert(
                    key,
                    KeyTuningEntry {
                        midi_key: key,
                        mapped: true,
                        scale_degree: Some(degree),
                        period_offset,
                        frequency_hz,
                        standard_12tet_hz,
                        cents_from_12tet,
                        cents_from_reference,
                        fractional_midi,
                    },
                );
            }
        }
    }

    Ok(MicrotuningTable {
        scale_name: scale.description.clone(),
        reference_note: mapping.reference_note,
        reference_freq_hz: mapping.reference_freq_hz,
        period_cents,
        entries,
        unmapped_keys,
    })
}

fn compute_relative_cents_from_middle(
    midi_key: u8,
    mapping: &KbmMapping,
    scale: &SclScale,
    effective_map_size: usize,
    octave_cents: f64,
) -> Result<Option<f64>, ScalaTableError> {
    let rel = i32::from(midi_key) - i32::from(mapping.middle_note);
    let map_len_i32 =
        i32::try_from(effective_map_size).map_err(|_| ScalaTableError::InvalidKbmSize {
            size: effective_map_size,
        })?;
    let period_offset = rel.div_euclid(map_len_i32);
    let map_index = usize::try_from(rel.rem_euclid(map_len_i32))
        .map_err(|_| ScalaTableError::EmptyMappingEntries)?;
    let degree = if mapping.map_size == 0 {
        Some(map_index % scale.degree_count())
    } else {
        mapping.entries.get(map_index).copied().flatten()
    };
    match degree {
        Some(deg) => {
            let deg_cents = scale.degree_cents(deg)?;
            Ok(Some(deg_cents + (period_offset as f64) * octave_cents))
        }
        None => Ok(None),
    }
}

pub fn compile_preset_table(
    preset: ScalePresetKind,
    reference_note: u8,
    reference_freq_hz: f64,
) -> Result<MicrotuningTable, ScalaTableError> {
    let scale = build_preset_scale(preset);
    let mapping = KbmMapping::chromatically_for_scale(
        scale.degree_count(),
        reference_note,
        reference_freq_hz,
    )?;
    compile_tuning_table(&scale, &mapping)
}

pub fn midi_to_standard_freq_hz(midi_key: u8, a4_hz: f64) -> f64 {
    let semitones_from_a4 = f64::from(midi_key) - 69.0;
    a4_hz * (semitones_from_a4 / 12.0).exp2()
}

pub fn freq_ratio_to_cents(ratio: f64) -> Result<f64, ScalaTableError> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(ScalaTableError::InvalidRatioValue { ratio });
    }
    Ok(ratio.log2() * DEFAULT_OCTAVE_CENTS)
}

pub fn cents_to_freq_ratio(cents: f64) -> f64 {
    (cents / DEFAULT_OCTAVE_CENTS).exp2()
}

pub fn quantize_cents_to_mts_bytes(fractional_midi: f64) -> [u8; 3] {
    let clamped = fractional_midi.clamp(0.0, 127.999_938_964_843_75);
    let semitone = clamped.floor() as u8;
    let frac = clamped - f64::from(semitone);
    let units = (frac * 16_384.0).round().clamp(0.0, 16_383.0) as u16;
    let msb = ((units >> 7) & 0x7f) as u8;
    let lsb = (units & 0x7f) as u8;
    [semitone & 0x7f, msb, lsb]
}

pub fn diff_tables(lhs: &MicrotuningTable, rhs: &MicrotuningTable) -> TableDiffReport {
    let mut key_deltas_cents = BTreeMap::new();
    let mut unmapped_mismatch_keys = BTreeSet::new();
    let mut max_delta_cents = 0.0_f64;
    let mut changed_key_count = 0usize;

    for key in 0..=MAX_MIDI_KEY {
        let l = lhs.entries.get(&key);
        let r = rhs.entries.get(&key);
        match (l, r) {
            (Some(le), Some(re)) => {
                if le.mapped != re.mapped {
                    unmapped_mismatch_keys.insert(key);
                    changed_key_count += 1;
                    continue;
                }
                if le.mapped {
                    let delta = re.cents_from_12tet - le.cents_from_12tet;
                    if delta.abs() > 1e-9 {
                        key_deltas_cents.insert(key, delta);
                        changed_key_count += 1;
                        if delta.abs() > max_delta_cents {
                            max_delta_cents = delta.abs();
                        }
                    }
                }
            }
            (None, None) => {}
            _ => {
                unmapped_mismatch_keys.insert(key);
                changed_key_count += 1;
            }
        }
    }

    TableDiffReport {
        key_deltas_cents,
        max_delta_cents,
        changed_key_count,
        unmapped_mismatch_keys,
    }
}

#[cfg(test)]
mod tests;
