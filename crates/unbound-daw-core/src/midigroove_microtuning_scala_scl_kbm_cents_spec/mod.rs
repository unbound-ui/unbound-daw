use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicrotuningError {
    EmptyInput {
        kind: &'static str,
    },
    InvalidNoteCount {
        raw: String,
    },
    NoteCountOutOfRange {
        count: usize,
        max: usize,
    },
    EntryCountMismatch {
        wanted: usize,
        actual: usize,
    },
    InvalidRatioSyntax {
        line: usize,
        raw: String,
    },
    InvalidRatioDenominator {
        line: usize,
        raw: String,
    },
    InvalidRatioNumerator {
        line: usize,
        raw: String,
    },
    InvalidCentsValue {
        line: usize,
        raw: String,
    },
    NonPositiveInterval {
        line: usize,
        cents: String,
    },
    NonMonotonicInterval {
        index: usize,
        prev_cents: String,
        curr_cents: String,
    },
    KbmFieldMissing {
        field: &'static str,
    },
    KbmInvalidInteger {
        field: &'static str,
        raw: String,
    },
    KbmInvalidFloat {
        field: &'static str,
        raw: String,
    },
    KbmMidiNoteOutOfRange {
        field: &'static str,
        value: u64,
    },
    KbmInvalidMidiRange {
        first: u8,
        last: u8,
    },
    KbmMapSizeOutOfRange {
        size: usize,
        max: usize,
    },
    KbmInvalidFrequency {
        hz: String,
    },
    KbmInvalidMapEntry {
        index: usize,
        raw: String,
    },
    KbmDegreeOutOfRange {
        index: usize,
        degree: usize,
        limit: usize,
    },
    KbmFormalOctaveOutOfRange {
        formal_octave: usize,
        scale_len: usize,
    },
    KbmMapCountMismatch {
        wanted: usize,
        actual: usize,
    },
    ReferenceNoteOutOfRange {
        note: u8,
        first: u8,
        last: u8,
    },
    ReferenceNoteUnmapped {
        note: u8,
    },
    InvalidMappedFrequency {
        note: u8,
    },
}

impl fmt::Display for MicrotuningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput { kind } => write!(f, "{kind} 输入内容为空"),
            Self::InvalidNoteCount { raw } => write!(f, "音阶音数不是有效整数：{raw}"),
            Self::NoteCountOutOfRange { count, max } => {
                write!(f, "音阶音数超出允许范围：{count}（允许 1..={max}）")
            }
            Self::EntryCountMismatch { wanted, actual } => {
                write!(
                    f,
                    "音阶条目数量不匹配：声明 {wanted} 条，实际解析 {actual} 条"
                )
            }
            Self::InvalidRatioSyntax { line, raw } => {
                write!(f, "第 {line} 行纯律比值格式无效：{raw}")
            }
            Self::InvalidRatioDenominator { line, raw } => {
                write!(f, "第 {line} 行纯律比值分母必须为正整数：{raw}")
            }
            Self::InvalidRatioNumerator { line, raw } => {
                write!(f, "第 {line} 行纯律比值分子必须为正整数：{raw}")
            }
            Self::InvalidCentsValue { line, raw } => {
                write!(f, "第 {line} 行音分数值无效：{raw}")
            }
            Self::NonPositiveInterval { line, cents } => {
                write!(f, "第 {line} 行音程必须严格大于 0 音分：{cents}")
            }
            Self::NonMonotonicInterval {
                index,
                prev_cents,
                curr_cents,
            } => write!(
                f,
                "第 {index} 个音程未保持严格递增：前项 {prev_cents} 音分，当前 {curr_cents} 音分"
            ),
            Self::KbmFieldMissing { field } => write!(f, "键盘映射缺少必要字段：{field}"),
            Self::KbmInvalidInteger { field, raw } => {
                write!(f, "键盘映射字段 {field} 不是有效整数：{raw}")
            }
            Self::KbmInvalidFloat { field, raw } => {
                write!(f, "键盘映射字段 {field} 不是有效浮点数：{raw}")
            }
            Self::KbmMidiNoteOutOfRange { field, value } => {
                write!(
                    f,
                    "键盘映射字段 {field} 超出 MIDI 音符范围：{value}（允许 0..=127）"
                )
            }
            Self::KbmInvalidMidiRange { first, last } => {
                write!(f, "键盘映射起止音符无效：起始 {first} 大于结束 {last}")
            }
            Self::KbmMapSizeOutOfRange { size, max } => {
                write!(f, "键盘映射长度超出允许范围：{size}（允许 0..={max}）")
            }
            Self::KbmInvalidFrequency { hz } => {
                write!(f, "参考频率必须为有限正数：{hz} Hz")
            }
            Self::KbmInvalidMapEntry { index, raw } => {
                write!(f, "第 {index} 条键盘映射项无效：{raw}")
            }
            Self::KbmDegreeOutOfRange {
                index,
                degree,
                limit,
            } => write!(
                f,
                "第 {index} 条键盘映射引用了越界音阶度数：{degree}（上限 < {limit}）"
            ),
            Self::KbmFormalOctaveOutOfRange {
                formal_octave,
                scale_len,
            } => write!(
                f,
                "正式八度跨度超出音阶长度：{formal_octave}（允许 0..={scale_len}）"
            ),
            Self::KbmMapCountMismatch { wanted, actual } => {
                write!(
                    f,
                    "键盘映射条目数量不匹配：声明 {wanted} 条，实际解析 {actual} 条"
                )
            }
            Self::ReferenceNoteOutOfRange { note, first, last } => {
                write!(f, "参考音符 {note} 不在映射范围 {first}..={last} 内")
            }
            Self::ReferenceNoteUnmapped { note } => {
                write!(f, "参考音符 {note} 未映射到任何音阶度数")
            }
            Self::InvalidMappedFrequency { note } => {
                write!(f, "音符 {note} 计算得到的频率不是有限正数")
            }
        }
    }
}

impl std::error::Error for MicrotuningError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PureRatio {
    numerator: u64,
    denominator: u64,
}

impl PureRatio {
    pub fn new(numerator: u64, denominator: u64) -> Option<Self> {
        if numerator == 0 || denominator == 0 {
            return None;
        }
        let divisor = gcd_u64(numerator, denominator);
        Some(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub fn numerator(self) -> u64 {
        self.numerator
    }

    pub fn denominator(self) -> u64 {
        self.denominator
    }

    pub fn as_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn to_cents(self) -> f64 {
        1200.0 * self.as_f64().log2()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PitchInterval {
    Cents(f64),
    Ratio(PureRatio),
}

impl PitchInterval {
    pub fn to_cents(self) -> f64 {
        match self {
            Self::Cents(value) => value,
            Self::Ratio(ratio) => ratio.to_cents(),
        }
    }

    pub fn to_ratio_f64(self) -> f64 {
        match self {
            Self::Cents(value) => 2.0_f64.powf(value / 1200.0),
            Self::Ratio(ratio) => ratio.as_f64(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SclScale {
    description: String,
    intervals: Vec<PitchInterval>,
}

impl SclScale {
    pub fn parse(input: &str) -> Result<Self, MicrotuningError> {
        let mut lines = Vec::new();
        for (idx, raw_line) in input.lines().enumerate() {
            let trimmed = raw_line.trim();
            if trimmed.starts_with('!') {
                continue;
            }
            lines.push((idx + 1, trimmed));
        }

        if lines.is_empty() {
            return Err(MicrotuningError::EmptyInput { kind: "SCL" });
        }

        let description = lines[0].1.to_string();
        if lines.len() < 2 {
            return Err(MicrotuningError::InvalidNoteCount { raw: String::new() });
        }

        let count_token = match lines[1].1.split_whitespace().next() {
            Some(tok) => tok,
            None => {
                return Err(MicrotuningError::InvalidNoteCount {
                    raw: lines[1].1.to_string(),
                });
            }
        };

        let declared_count = match count_token.parse::<usize>() {
            Ok(v) => v,
            Err(_) => {
                return Err(MicrotuningError::InvalidNoteCount {
                    raw: count_token.to_string(),
                });
            }
        };

        let max_notes = 128usize;
        if declared_count == 0 || declared_count > max_notes {
            return Err(MicrotuningError::NoteCountOutOfRange {
                count: declared_count,
                max: max_notes,
            });
        }

        let mut raw_entries = Vec::new();
        for entry in &lines[2..] {
            if !entry.1.is_empty() {
                raw_entries.push(*entry);
            }
        }

        if raw_entries.len() != declared_count {
            return Err(MicrotuningError::EntryCountMismatch {
                wanted: declared_count,
                actual: raw_entries.len(),
            });
        }

        let mut intervals = Vec::with_capacity(declared_count);
        for (line_no, text) in raw_entries {
            let token = match text.split_whitespace().next() {
                Some(tok) => tok,
                None => continue,
            };
            let interval = parse_scl_interval(line_no, token)?;
            let cents = interval.to_cents();
            if !cents.is_finite() {
                return Err(MicrotuningError::InvalidCentsValue {
                    line: line_no,
                    raw: token.to_string(),
                });
            }
            if cents <= 0.0 {
                return Err(MicrotuningError::NonPositiveInterval {
                    line: line_no,
                    cents: format!("{cents:.6}"),
                });
            }
            intervals.push(interval);
        }

        validate_monotonic_intervals(&intervals)?;

        Ok(Self {
            description,
            intervals,
        })
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn len(&self) -> usize {
        self.intervals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.intervals.is_empty()
    }

    pub fn intervals(&self) -> &[PitchInterval] {
        &self.intervals
    }

    pub fn period_cents(&self) -> f64 {
        match self.intervals.last() {
            Some(last) => last.to_cents(),
            None => 1200.0,
        }
    }

    pub fn cents_for_degree(&self, degree: isize, formal_octave: usize) -> f64 {
        let effective_period = if formal_octave == 0 {
            self.intervals.len()
        } else {
            formal_octave
        };
        let period_cents = if effective_period == 0 {
            1200.0
        } else {
            self.intervals[effective_period - 1].to_cents()
        };
        let period_isize = effective_period as isize;
        let cycle = degree.div_euclid(period_isize);
        let step = degree.rem_euclid(period_isize) as usize;
        let step_cents = if step == 0 {
            0.0
        } else {
            self.intervals[step - 1].to_cents()
        };
        (cycle as f64) * period_cents + step_cents
    }

    pub fn twelve_tet_deviation_cents(&self) -> Vec<f64> {
        let count = self.intervals.len();
        let mut out = Vec::with_capacity(count);
        for (idx, interval) in self.intervals.iter().enumerate() {
            let equal_cents = ((idx + 1) as f64) * (1200.0 / 12.0);
            out.push(interval.to_cents() - equal_cents);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KbmMapping {
    map_size: usize,
    first_midi_note: u8,
    last_midi_note: u8,
    middle_note: u8,
    reference_note: u8,
    reference_frequency_hz: f64,
    formal_octave: usize,
    degrees: Vec<Option<usize>>,
}

impl KbmMapping {
    pub fn parse(input: &str) -> Result<Self, MicrotuningError> {
        let mut lines = Vec::new();
        for raw_line in input.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('!') {
                continue;
            }
            lines.push(trimmed);
        }

        if lines.is_empty() {
            return Err(MicrotuningError::EmptyInput { kind: "KBM" });
        }

        let map_size = parse_kbm_usize(lines.first().copied(), "映射长度")?;
        let max_map_size = 128usize;
        if map_size > max_map_size {
            return Err(MicrotuningError::KbmMapSizeOutOfRange {
                size: map_size,
                max: max_map_size,
            });
        }

        let first_midi_note = parse_kbm_midi(lines.get(1).copied(), "起始 MIDI 音符")?;
        let last_midi_note = parse_kbm_midi(lines.get(2).copied(), "结束 MIDI 音符")?;
        if first_midi_note > last_midi_note {
            return Err(MicrotuningError::KbmInvalidMidiRange {
                first: first_midi_note,
                last: last_midi_note,
            });
        }

        let middle_note = parse_kbm_midi(lines.get(3).copied(), "中心映射音符")?;
        let reference_note = parse_kbm_midi(lines.get(4).copied(), "参考音符")?;
        let reference_frequency_hz = parse_kbm_f64(lines.get(5).copied(), "参考频率")?;
        if !reference_frequency_hz.is_finite() || reference_frequency_hz <= 0.0 {
            return Err(MicrotuningError::KbmInvalidFrequency {
                hz: format!("{reference_frequency_hz}"),
            });
        }

        let formal_octave = parse_kbm_usize(lines.get(6).copied(), "正式八度跨度")?;
        let entry_lines = &lines[7..];
        if entry_lines.len() != map_size {
            return Err(MicrotuningError::KbmMapCountMismatch {
                wanted: map_size,
                actual: entry_lines.len(),
            });
        }

        let mut degrees = Vec::with_capacity(map_size);
        for (idx, line) in entry_lines.iter().enumerate() {
            let token = match line.split_whitespace().next() {
                Some(tok) => tok,
                None => {
                    return Err(MicrotuningError::KbmInvalidMapEntry {
                        index: idx,
                        raw: (*line).to_string(),
                    });
                }
            };
            if token == "x" || token == "X" {
                degrees.push(None);
            } else {
                match token.parse::<usize>() {
                    Ok(deg) => degrees.push(Some(deg)),
                    Err(_) => {
                        return Err(MicrotuningError::KbmInvalidMapEntry {
                            index: idx,
                            raw: token.to_string(),
                        });
                    }
                }
            }
        }

        Ok(Self {
            map_size,
            first_midi_note,
            last_midi_note,
            middle_note,
            reference_note,
            reference_frequency_hz,
            formal_octave,
            degrees,
        })
    }

    pub fn standard_12tet(reference_frequency_hz: f64) -> Result<Self, MicrotuningError> {
        if !reference_frequency_hz.is_finite() || reference_frequency_hz <= 0.0 {
            return Err(MicrotuningError::KbmInvalidFrequency {
                hz: format!("{reference_frequency_hz}"),
            });
        }
        Ok(Self {
            map_size: 0,
            first_midi_note: 0,
            last_midi_note: 127,
            middle_note: 60,
            reference_note: 69,
            reference_frequency_hz,
            formal_octave: 0,
            degrees: Vec::new(),
        })
    }

    pub fn map_size(&self) -> usize {
        self.map_size
    }

    pub fn first_midi_note(&self) -> u8 {
        self.first_midi_note
    }

    pub fn last_midi_note(&self) -> u8 {
        self.last_midi_note
    }

    pub fn middle_note(&self) -> u8 {
        self.middle_note
    }

    pub fn reference_note(&self) -> u8 {
        self.reference_note
    }

    pub fn reference_frequency_hz(&self) -> f64 {
        self.reference_frequency_hz
    }

    pub fn formal_octave(&self) -> usize {
        self.formal_octave
    }

    pub fn degrees(&self) -> &[Option<usize>] {
        &self.degrees
    }

    pub fn validate_against(&self, scale: &SclScale) -> Result<(), MicrotuningError> {
        if self.formal_octave > scale.len() {
            return Err(MicrotuningError::KbmFormalOctaveOutOfRange {
                formal_octave: self.formal_octave,
                scale_len: scale.len(),
            });
        }
        let limit = if self.formal_octave == 0 {
            scale.len()
        } else {
            self.formal_octave
        };
        for (idx, entry) in self.degrees.iter().enumerate() {
            if let Some(deg) = entry
                && *deg >= limit
            {
                return Err(MicrotuningError::KbmDegreeOutOfRange {
                    index: idx,
                    degree: *deg,
                    limit,
                });
            }
        }
        if self.reference_note < self.first_midi_note || self.reference_note > self.last_midi_note {
            return Err(MicrotuningError::ReferenceNoteOutOfRange {
                note: self.reference_note,
                first: self.first_midi_note,
                last: self.last_midi_note,
            });
        }
        if self.resolve_degree(self.reference_note, scale).is_none() {
            return Err(MicrotuningError::ReferenceNoteUnmapped {
                note: self.reference_note,
            });
        }
        Ok(())
    }

    pub fn resolve_degree(&self, midi_note: u8, scale: &SclScale) -> Option<isize> {
        if midi_note < self.first_midi_note || midi_note > self.last_midi_note {
            return None;
        }
        let offset = (midi_note as isize) - (self.middle_note as isize);
        if self.map_size == 0 {
            return Some(offset);
        }
        let period = if self.formal_octave == 0 {
            scale.len()
        } else {
            self.formal_octave
        } as isize;
        let map_len = self.map_size as isize;
        let cycle = offset.div_euclid(map_len);
        let slot = offset.rem_euclid(map_len) as usize;
        match self.degrees.get(slot).copied().flatten() {
            Some(deg) => Some(cycle * period + (deg as isize)),
            None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MappedNotePitch {
    pub midi_note: u8,
    pub scale_degree: isize,
    pub cents_from_reference: f64,
    pub frequency_hz: f64,
    pub deviation_from_12tet_cents: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonotonicityInversion {
    pub lower_midi_note: u8,
    pub upper_midi_note: u8,
    pub lower_cents: f64,
    pub upper_cents: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningTable {
    mapped: BTreeMap<u8, MappedNotePitch>,
    unmapped: BTreeSet<u8>,
    inversions: Vec<MonotonicityInversion>,
    min_frequency_hz: f64,
    max_frequency_hz: f64,
    max_abs_deviation_cents: f64,
}

impl TuningTable {
    pub fn build(scale: &SclScale, mapping: &KbmMapping) -> Result<Self, MicrotuningError> {
        mapping.validate_against(scale)?;

        let ref_degree = match mapping.resolve_degree(mapping.reference_note(), scale) {
            Some(deg) => deg,
            None => {
                return Err(MicrotuningError::ReferenceNoteUnmapped {
                    note: mapping.reference_note(),
                });
            }
        };
        let ref_cents = scale.cents_for_degree(ref_degree, mapping.formal_octave());
        let ref_hz = mapping.reference_frequency_hz();

        let mut mapped = BTreeMap::new();
        let mut unmapped = BTreeSet::new();
        let mut inversions = Vec::new();
        let mut prev_entry: Option<(u8, f64)> = None;
        let mut min_hz = f64::INFINITY;
        let mut max_hz = f64::NEG_INFINITY;
        let mut max_abs_dev = 0.0_f64;

        for note in mapping.first_midi_note()..=mapping.last_midi_note() {
            let deg = match mapping.resolve_degree(note, scale) {
                Some(d) => d,
                None => {
                    unmapped.insert(note);
                    continue;
                }
            };
            let abs_cents = scale.cents_for_degree(deg, mapping.formal_octave());
            let delta_cents = abs_cents - ref_cents;
            let freq_hz = ref_hz * 2.0_f64.powf(delta_cents / 1200.0);
            if !freq_hz.is_finite() || freq_hz <= 0.0 {
                return Err(MicrotuningError::InvalidMappedFrequency { note });
            }
            let equal_delta_cents = ((note as f64) - (mapping.reference_note() as f64)) * 100.0;
            let dev_cents = delta_cents - equal_delta_cents;

            if let Some((prev_note, prev_cents)) = prev_entry
                && delta_cents <= prev_cents
            {
                inversions.push(MonotonicityInversion {
                    lower_midi_note: prev_note,
                    upper_midi_note: note,
                    lower_cents: prev_cents,
                    upper_cents: delta_cents,
                });
            }
            prev_entry = Some((note, delta_cents));

            if freq_hz < min_hz {
                min_hz = freq_hz;
            }
            if freq_hz > max_hz {
                max_hz = freq_hz;
            }
            let abs_dev = dev_cents.abs();
            if abs_dev > max_abs_dev {
                max_abs_dev = abs_dev;
            }

            mapped.insert(
                note,
                MappedNotePitch {
                    midi_note: note,
                    scale_degree: deg,
                    cents_from_reference: delta_cents,
                    frequency_hz: freq_hz,
                    deviation_from_12tet_cents: dev_cents,
                },
            );
        }

        Ok(Self {
            mapped,
            unmapped,
            inversions,
            min_frequency_hz: min_hz,
            max_frequency_hz: max_hz,
            max_abs_deviation_cents: max_abs_dev,
        })
    }

    pub fn get(&self, midi_note: u8) -> Option<&MappedNotePitch> {
        self.mapped.get(&midi_note)
    }

    pub fn mapped(&self) -> &BTreeMap<u8, MappedNotePitch> {
        &self.mapped
    }

    pub fn unmapped(&self) -> &BTreeSet<u8> {
        &self.unmapped
    }

    pub fn inversions(&self) -> &[MonotonicityInversion] {
        &self.inversions
    }

    pub fn is_strictly_monotonic(&self) -> bool {
        self.inversions.is_empty()
    }

    pub fn min_frequency_hz(&self) -> f64 {
        self.min_frequency_hz
    }

    pub fn max_frequency_hz(&self) -> f64 {
        self.max_frequency_hz
    }

    pub fn max_abs_deviation_cents(&self) -> f64 {
        self.max_abs_deviation_cents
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

fn parse_scl_interval(line: usize, token: &str) -> Result<PitchInterval, MicrotuningError> {
    if let Some((num_raw, den_raw)) = token.split_once('/') {
        if den_raw.contains('/') {
            return Err(MicrotuningError::InvalidRatioSyntax {
                line,
                raw: token.to_string(),
            });
        }
        let numerator = match num_raw.parse::<u64>() {
            Ok(v) if v > 0 => v,
            _ => {
                return Err(MicrotuningError::InvalidRatioNumerator {
                    line,
                    raw: token.to_string(),
                });
            }
        };
        let denominator = match den_raw.parse::<u64>() {
            Ok(v) if v > 0 => v,
            _ => {
                return Err(MicrotuningError::InvalidRatioDenominator {
                    line,
                    raw: token.to_string(),
                });
            }
        };
        match PureRatio::new(numerator, denominator) {
            Some(ratio) => Ok(PitchInterval::Ratio(ratio)),
            None => Err(MicrotuningError::InvalidRatioSyntax {
                line,
                raw: token.to_string(),
            }),
        }
    } else if token.contains('.') {
        match token.parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(PitchInterval::Cents(value)),
            _ => Err(MicrotuningError::InvalidCentsValue {
                line,
                raw: token.to_string(),
            }),
        }
    } else {
        match token.parse::<u64>() {
            Ok(numerator) if numerator > 0 => match PureRatio::new(numerator, 1) {
                Some(ratio) => Ok(PitchInterval::Ratio(ratio)),
                None => Err(MicrotuningError::InvalidRatioSyntax {
                    line,
                    raw: token.to_string(),
                }),
            },
            _ => Err(MicrotuningError::InvalidCentsValue {
                line,
                raw: token.to_string(),
            }),
        }
    }
}

fn validate_monotonic_intervals(intervals: &[PitchInterval]) -> Result<(), MicrotuningError> {
    let mut prev_cents = 0.0_f64;
    for (idx, interval) in intervals.iter().enumerate() {
        let curr_cents = interval.to_cents();
        if idx > 0 && curr_cents <= prev_cents {
            return Err(MicrotuningError::NonMonotonicInterval {
                index: idx + 1,
                prev_cents: format!("{prev_cents:.6}"),
                curr_cents: format!("{curr_cents:.6}"),
            });
        }
        prev_cents = curr_cents;
    }
    Ok(())
}

fn parse_kbm_usize(raw: Option<&str>, field: &'static str) -> Result<usize, MicrotuningError> {
    let line = match raw {
        Some(v) => v,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    let token = match line.split_whitespace().next() {
        Some(tok) => tok,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    match token.parse::<usize>() {
        Ok(v) => Ok(v),
        Err(_) => Err(MicrotuningError::KbmInvalidInteger {
            field,
            raw: token.to_string(),
        }),
    }
}

fn parse_kbm_midi(raw: Option<&str>, field: &'static str) -> Result<u8, MicrotuningError> {
    let line = match raw {
        Some(v) => v,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    let token = match line.split_whitespace().next() {
        Some(tok) => tok,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    let value = match token.parse::<u64>() {
        Ok(v) => v,
        Err(_) => {
            return Err(MicrotuningError::KbmInvalidInteger {
                field,
                raw: token.to_string(),
            });
        }
    };
    if value > 127 {
        return Err(MicrotuningError::KbmMidiNoteOutOfRange { field, value });
    }
    Ok(value as u8)
}

fn parse_kbm_f64(raw: Option<&str>, field: &'static str) -> Result<f64, MicrotuningError> {
    let line = match raw {
        Some(v) => v,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    let token = match line.split_whitespace().next() {
        Some(tok) => tok,
        None => return Err(MicrotuningError::KbmFieldMissing { field }),
    };
    match token.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(MicrotuningError::KbmInvalidFloat {
            field,
            raw: token.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests;
