use std::error::Error;
use std::fmt;

const MAX_DEGREES: usize = 128;
const MAX_BEND_RANGE_SEMITONES: f64 = 96.0;
const MIDI_NOTE_COUNT: usize = 128;
const BEND_CENTER: f64 = 8192.0;
const BEND_MAX: f64 = 16383.0;
const BEND_MIN: f64 = 0.0;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const CENTS_PER_SEMITONE: f64 = 100.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SclTuningError {
    EmptyDocument,
    MissingDescription,
    MissingDegreeCount,
    InvalidDegreeCount {
        raw: String,
    },
    ZeroDegreeCount,
    TooManyDegrees {
        count: usize,
        limit: usize,
    },
    DegreeCountMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidPitchSyntax {
        line: usize,
        raw: String,
    },
    InvalidCentsValue {
        line: usize,
        raw: String,
    },
    InvalidRatioValue {
        line: usize,
        raw: String,
    },
    NonPositiveRatio {
        line: usize,
        raw: String,
    },
    InvalidPeriodCents {
        cents: String,
    },
    InvalidReferenceFreq {
        hz: String,
    },
    InvalidFrequency {
        hz: String,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidBendRange {
        semitones: String,
    },
    PitchOutOfRange {
        note: u8,
        deviation_cents: String,
        max_cents: String,
    },
}

impl fmt::Display for SclTuningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "音律文件内容为空"),
            Self::MissingDescription => write!(f, "缺少音律描述行"),
            Self::MissingDegreeCount => write!(f, "缺少音级数量行"),
            Self::InvalidDegreeCount { raw } => write!(f, "音级数量格式无效：{raw}"),
            Self::ZeroDegreeCount => write!(f, "音级数量必须大于零"),
            Self::TooManyDegrees { count, limit } => {
                write!(f, "音级数量超出上限：{count}（最大 {limit}）")
            }
            Self::DegreeCountMismatch { declared, actual } => {
                write!(
                    f,
                    "声明音级数与实际条目数不一致：声明 {declared}，实际 {actual}"
                )
            }
            Self::InvalidPitchSyntax { line, raw } => {
                write!(f, "第 {line} 行音高语法无效：{raw}")
            }
            Self::InvalidCentsValue { line, raw } => {
                write!(f, "第 {line} 行音分数值无效：{raw}")
            }
            Self::InvalidRatioValue { line, raw } => {
                write!(f, "第 {line} 行频率比数值无效：{raw}")
            }
            Self::NonPositiveRatio { line, raw } => {
                write!(f, "第 {line} 行频率比必须为正数：{raw}")
            }
            Self::InvalidPeriodCents { cents } => {
                write!(f, "周期音分必须为有限正数：{cents}")
            }
            Self::InvalidReferenceFreq { hz } => {
                write!(f, "基准频率必须为有限正数：{hz}")
            }
            Self::InvalidFrequency { hz } => {
                write!(f, "输入频率必须为有限正数：{hz}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号超出有效范围（0..=127）：{note}")
            }
            Self::InvalidBendRange { semitones } => {
                write!(f, "MPE 弯音范围必须为有限正数且不超过 96 半音：{semitones}")
            }
            Self::PitchOutOfRange {
                note,
                deviation_cents,
                max_cents,
            } => write!(
                f,
                "音符 {note} 的音分偏差超出 MPE 弯音范围：{deviation_cents} 音分（上限 ±{max_cents} 音分）"
            ),
        }
    }
}

impl Error for SclTuningError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PitchInterval {
    Cents(f64),
    Ratio { numerator: u64, denominator: u64 },
}

impl PitchInterval {
    pub fn to_cents(self) -> f64 {
        match self {
            Self::Cents(cents) => cents,
            Self::Ratio {
                numerator,
                denominator,
            } => ((numerator as f64) / (denominator as f64)).log2() * CENTS_PER_OCTAVE,
        }
    }

    pub fn to_ratio(self) -> f64 {
        match self {
            Self::Cents(cents) => 2.0_f64.powf(cents / CENTS_PER_OCTAVE),
            Self::Ratio {
                numerator,
                denominator,
            } => (numerator as f64) / (denominator as f64),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SclScale {
    pub description: String,
    pub degrees: Vec<PitchInterval>,
}

impl SclScale {
    pub fn parse(input: &str) -> Result<Self, SclTuningError> {
        let stripped = match input.strip_prefix('\u{feff}') {
            Some(rest) => rest,
            None => input,
        };
        if stripped.trim().is_empty() {
            return Err(SclTuningError::EmptyDocument);
        }

        let mut description: Option<String> = None;
        let mut declared_count: Option<usize> = None;
        let mut degrees: Vec<PitchInterval> = Vec::new();

        for (idx, raw_line) in stripped.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.starts_with('!') {
                continue;
            }
            if description.is_none() {
                description = Some(trimmed.to_string());
                continue;
            }
            if declared_count.is_none() {
                if trimmed.is_empty() {
                    continue;
                }
                let token = match trimmed.split_whitespace().next() {
                    Some(part) => part,
                    None => "",
                };
                let count =
                    token
                        .parse::<usize>()
                        .map_err(|_| SclTuningError::InvalidDegreeCount {
                            raw: token.to_string(),
                        })?;
                if count == 0 {
                    return Err(SclTuningError::ZeroDegreeCount);
                }
                if count > MAX_DEGREES {
                    return Err(SclTuningError::TooManyDegrees {
                        count,
                        limit: MAX_DEGREES,
                    });
                }
                declared_count = Some(count);
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }
            let token = match trimmed.split_whitespace().next() {
                Some(part) => part,
                None => "",
            };
            let interval = parse_pitch_token(token, line_no)?;
            degrees.push(interval);
        }

        let desc = description.ok_or(SclTuningError::MissingDescription)?;
        let count = declared_count.ok_or(SclTuningError::MissingDegreeCount)?;
        if degrees.len() != count {
            return Err(SclTuningError::DegreeCountMismatch {
                declared: count,
                actual: degrees.len(),
            });
        }

        let period = degrees.last().map_or(0.0, |entry| entry.to_cents());
        if !period.is_finite() || period <= 0.0 {
            return Err(SclTuningError::InvalidPeriodCents {
                cents: format!("{period:.6}"),
            });
        }

        Ok(Self {
            description: desc,
            degrees,
        })
    }

    pub fn degree_count(&self) -> usize {
        self.degrees.len()
    }

    pub fn period_cents(&self) -> f64 {
        self.degrees
            .last()
            .map_or(CENTS_PER_OCTAVE, |entry| entry.to_cents())
    }

    pub fn degree_cents(&self, step: isize) -> f64 {
        let len = self.degrees.len();
        if len == 0 {
            return 0.0;
        }
        let period = self.period_cents();
        let len_i = len as isize;
        let octaves = step.div_euclid(len_i);
        let rem = step.rem_euclid(len_i) as usize;
        let base_cents = if rem == 0 {
            0.0
        } else {
            self.degrees[rem - 1].to_cents()
        };
        (octaves as f64) * period + base_cents
    }

    pub fn format_scl(&self) -> String {
        let mut out = String::new();
        out.push_str(&self.description);
        out.push('\n');
        out.push_str(&format!("{}\n", self.degrees.len()));
        for interval in &self.degrees {
            match *interval {
                PitchInterval::Cents(cents) => {
                    out.push_str(&format!("{cents:.6}\n"));
                }
                PitchInterval::Ratio {
                    numerator,
                    denominator,
                } => {
                    if denominator == 1 {
                        out.push_str(&format!("{numerator}\n"));
                    } else {
                        out.push_str(&format!("{numerator}/{denominator}\n"));
                    }
                }
            }
        }
        out
    }

    pub fn equal_temperament(divisions: usize) -> Result<Self, SclTuningError> {
        if divisions == 0 {
            return Err(SclTuningError::ZeroDegreeCount);
        }
        if divisions > MAX_DEGREES {
            return Err(SclTuningError::TooManyDegrees {
                count: divisions,
                limit: MAX_DEGREES,
            });
        }
        let mut degrees = Vec::with_capacity(divisions);
        let step = CENTS_PER_OCTAVE / (divisions as f64);
        for i in 1..=divisions {
            if i == divisions {
                degrees.push(PitchInterval::Ratio {
                    numerator: 2,
                    denominator: 1,
                });
            } else {
                degrees.push(PitchInterval::Cents(step * (i as f64)));
            }
        }
        Ok(Self {
            description: format!("{divisions} 平均律"),
            degrees,
        })
    }

    pub fn pythagorean_12() -> Self {
        Self {
            description: "十二音毕达哥拉斯律".to_string(),
            degrees: vec![
                PitchInterval::Ratio {
                    numerator: 256,
                    denominator: 243,
                },
                PitchInterval::Ratio {
                    numerator: 9,
                    denominator: 8,
                },
                PitchInterval::Ratio {
                    numerator: 32,
                    denominator: 27,
                },
                PitchInterval::Ratio {
                    numerator: 81,
                    denominator: 64,
                },
                PitchInterval::Ratio {
                    numerator: 4,
                    denominator: 3,
                },
                PitchInterval::Ratio {
                    numerator: 729,
                    denominator: 512,
                },
                PitchInterval::Ratio {
                    numerator: 3,
                    denominator: 2,
                },
                PitchInterval::Ratio {
                    numerator: 128,
                    denominator: 81,
                },
                PitchInterval::Ratio {
                    numerator: 27,
                    denominator: 16,
                },
                PitchInterval::Ratio {
                    numerator: 16,
                    denominator: 9,
                },
                PitchInterval::Ratio {
                    numerator: 243,
                    denominator: 128,
                },
                PitchInterval::Ratio {
                    numerator: 2,
                    denominator: 1,
                },
            ],
        }
    }

    pub fn just_intonation_12() -> Self {
        Self {
            description: "十二音五度纯律".to_string(),
            degrees: vec![
                PitchInterval::Ratio {
                    numerator: 16,
                    denominator: 15,
                },
                PitchInterval::Ratio {
                    numerator: 9,
                    denominator: 8,
                },
                PitchInterval::Ratio {
                    numerator: 6,
                    denominator: 5,
                },
                PitchInterval::Ratio {
                    numerator: 5,
                    denominator: 4,
                },
                PitchInterval::Ratio {
                    numerator: 4,
                    denominator: 3,
                },
                PitchInterval::Ratio {
                    numerator: 45,
                    denominator: 32,
                },
                PitchInterval::Ratio {
                    numerator: 3,
                    denominator: 2,
                },
                PitchInterval::Ratio {
                    numerator: 8,
                    denominator: 5,
                },
                PitchInterval::Ratio {
                    numerator: 5,
                    denominator: 3,
                },
                PitchInterval::Ratio {
                    numerator: 9,
                    denominator: 5,
                },
                PitchInterval::Ratio {
                    numerator: 15,
                    denominator: 8,
                },
                PitchInterval::Ratio {
                    numerator: 2,
                    denominator: 1,
                },
            ],
        }
    }
}

fn parse_pitch_token(token: &str, line: usize) -> Result<PitchInterval, SclTuningError> {
    if token.is_empty() {
        return Err(SclTuningError::InvalidPitchSyntax {
            line,
            raw: token.to_string(),
        });
    }
    if token.contains('.') {
        if token.contains('/') {
            return Err(SclTuningError::InvalidPitchSyntax {
                line,
                raw: token.to_string(),
            });
        }
        let cents = token
            .parse::<f64>()
            .map_err(|_| SclTuningError::InvalidCentsValue {
                line,
                raw: token.to_string(),
            })?;
        if !cents.is_finite() {
            return Err(SclTuningError::InvalidCentsValue {
                line,
                raw: token.to_string(),
            });
        }
        return Ok(PitchInterval::Cents(cents));
    }
    if let Some((num_str, den_str)) = token.split_once('/') {
        if den_str.contains('/') || num_str.is_empty() || den_str.is_empty() {
            return Err(SclTuningError::InvalidPitchSyntax {
                line,
                raw: token.to_string(),
            });
        }
        let numerator = num_str
            .parse::<u64>()
            .map_err(|_| SclTuningError::InvalidRatioValue {
                line,
                raw: token.to_string(),
            })?;
        let denominator =
            den_str
                .parse::<u64>()
                .map_err(|_| SclTuningError::InvalidRatioValue {
                    line,
                    raw: token.to_string(),
                })?;
        if numerator == 0 || denominator == 0 {
            return Err(SclTuningError::NonPositiveRatio {
                line,
                raw: token.to_string(),
            });
        }
        return Ok(PitchInterval::Ratio {
            numerator,
            denominator,
        });
    }
    let numerator = token
        .parse::<u64>()
        .map_err(|_| SclTuningError::InvalidRatioValue {
            line,
            raw: token.to_string(),
        })?;
    if numerator == 0 {
        return Err(SclTuningError::NonPositiveRatio {
            line,
            raw: token.to_string(),
        });
    }
    Ok(PitchInterval::Ratio {
        numerator,
        denominator: 1,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KbmMapping {
    pub reference_midi_note: u8,
    pub reference_freq_hz: f64,
    pub middle_midi_note: u8,
    pub scale_degree_offset: i32,
}

impl KbmMapping {
    pub fn standard_a440() -> Self {
        Self {
            reference_midi_note: 69,
            reference_freq_hz: 440.0,
            middle_midi_note: 60,
            scale_degree_offset: 0,
        }
    }

    pub fn validate(&self) -> Result<(), SclTuningError> {
        if self.reference_midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote {
                note: self.reference_midi_note,
            });
        }
        if self.middle_midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote {
                note: self.middle_midi_note,
            });
        }
        if !self.reference_freq_hz.is_finite() || self.reference_freq_hz <= 0.0 {
            return Err(SclTuningError::InvalidReferenceFreq {
                hz: format!("{:.6}", self.reference_freq_hz),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TuningTable {
    pub scale: SclScale,
    pub mapping: KbmMapping,
    pub note_frequencies_hz: [f64; MIDI_NOTE_COUNT],
    pub note_cents_absolute: [f64; MIDI_NOTE_COUNT],
}

impl TuningTable {
    pub fn compile(scale: SclScale, mapping: KbmMapping) -> Result<Self, SclTuningError> {
        mapping.validate()?;
        if scale.degrees.is_empty() {
            return Err(SclTuningError::ZeroDegreeCount);
        }
        let period = scale.period_cents();
        if !period.is_finite() || period <= 0.0 {
            return Err(SclTuningError::InvalidPeriodCents {
                cents: format!("{period:.6}"),
            });
        }

        let ref_step = (mapping.reference_midi_note as isize) - (mapping.middle_midi_note as isize)
            + (mapping.scale_degree_offset as isize);
        let ref_degree_cents = scale.degree_cents(ref_step);
        let ref_abs_cents = (mapping.reference_midi_note as f64) * CENTS_PER_SEMITONE;

        let mut note_frequencies_hz = [0.0_f64; MIDI_NOTE_COUNT];
        let mut note_cents_absolute = [0.0_f64; MIDI_NOTE_COUNT];

        for note in 0..MIDI_NOTE_COUNT {
            let step = (note as isize) - (mapping.middle_midi_note as isize)
                + (mapping.scale_degree_offset as isize);
            let rel_cents = scale.degree_cents(step) - ref_degree_cents;
            note_frequencies_hz[note] =
                mapping.reference_freq_hz * 2.0_f64.powf(rel_cents / CENTS_PER_OCTAVE);
            note_cents_absolute[note] = ref_abs_cents + rel_cents;
        }

        Ok(Self {
            scale,
            mapping,
            note_frequencies_hz,
            note_cents_absolute,
        })
    }

    pub fn frequency_hz(&self, midi_note: u8) -> Result<f64, SclTuningError> {
        if midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote { note: midi_note });
        }
        Ok(self.note_frequencies_hz[midi_note as usize])
    }

    pub fn cents_deviation_from_12tet(&self, midi_note: u8) -> Result<f64, SclTuningError> {
        if midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote { note: midi_note });
        }
        let standard_cents = (midi_note as f64) * CENTS_PER_SEMITONE;
        Ok(self.note_cents_absolute[midi_note as usize] - standard_cents)
    }

    pub fn nearest_midi_note(&self, freq_hz: f64) -> Result<(u8, f64), SclTuningError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(SclTuningError::InvalidFrequency {
                hz: format!("{freq_hz:.6}"),
            });
        }
        let mut best_note: u8 = 0;
        let mut best_diff = f64::INFINITY;
        let mut best_signed = 0.0;
        for note in 0..MIDI_NOTE_COUNT {
            let ref_freq = self.note_frequencies_hz[note];
            let signed_cents = (freq_hz / ref_freq).log2() * CENTS_PER_OCTAVE;
            let abs_diff = signed_cents.abs();
            if abs_diff < best_diff {
                best_diff = abs_diff;
                best_note = note as u8;
                best_signed = signed_cents;
            }
        }
        Ok((best_note, best_signed))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpePitchBend {
    pub base_midi_note: u8,
    pub bend_14bit: u16,
    pub residual_cents: i32,
}

impl MpePitchBend {
    pub fn signed_bend(&self) -> i16 {
        (self.bend_14bit as i16) - (BEND_CENTER as i16)
    }

    pub fn to_midi_bytes(&self) -> [u8; 2] {
        let clamped = self.bend_14bit.min(BEND_MAX as u16);
        let lsb = (clamped & 0x7f) as u8;
        let msb = ((clamped >> 7) & 0x7f) as u8;
        [lsb, msb]
    }

    pub fn from_midi_bytes(lsb: u8, msb: u8) -> u16 {
        (((msb & 0x7f) as u16) << 7) | ((lsb & 0x7f) as u16)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MpeTuningSpec {
    pub bend_range_semitones: f64,
}

impl MpeTuningSpec {
    pub fn new(bend_range_semitones: f64) -> Result<Self, SclTuningError> {
        if !bend_range_semitones.is_finite()
            || bend_range_semitones <= 0.0
            || bend_range_semitones > MAX_BEND_RANGE_SEMITONES
        {
            return Err(SclTuningError::InvalidBendRange {
                semitones: format!("{bend_range_semitones:.4}"),
            });
        }
        Ok(Self {
            bend_range_semitones,
        })
    }

    pub fn encode_note(
        &self,
        table: &TuningTable,
        midi_note: u8,
    ) -> Result<MpePitchBend, SclTuningError> {
        let deviation_cents = table.cents_deviation_from_12tet(midi_note)?;
        self.encode_deviation_cents(midi_note, deviation_cents)
    }

    pub fn encode_deviation_cents(
        &self,
        midi_note: u8,
        deviation_cents: f64,
    ) -> Result<MpePitchBend, SclTuningError> {
        if midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote { note: midi_note });
        }
        let max_cents = self.bend_range_semitones * CENTS_PER_SEMITONE;
        if !deviation_cents.is_finite() || deviation_cents.abs() > max_cents + 1e-9 {
            return Err(SclTuningError::PitchOutOfRange {
                note: midi_note,
                deviation_cents: format!("{deviation_cents:.3}"),
                max_cents: format!("{max_cents:.3}"),
            });
        }
        let normalized = (deviation_cents / max_cents).clamp(-1.0, 1.0);
        let raw_bend = (BEND_CENTER + normalized * (BEND_CENTER - 1.0)).round();
        let clamped_bend = raw_bend.clamp(BEND_MIN, BEND_MAX) as u16;
        Ok(MpePitchBend {
            base_midi_note: midi_note,
            bend_14bit: clamped_bend,
            residual_cents: deviation_cents.round() as i32,
        })
    }

    pub fn decode_cents(&self, bend: MpePitchBend) -> f64 {
        let max_cents = self.bend_range_semitones * CENTS_PER_SEMITONE;
        let offset = (bend.bend_14bit as f64) - BEND_CENTER;
        (offset / (BEND_CENTER - 1.0)) * max_cents
    }

    pub fn encode_frequency_hz(
        &self,
        freq_hz: f64,
        reference_midi_note: u8,
        reference_freq_hz: f64,
    ) -> Result<MpePitchBend, SclTuningError> {
        if reference_midi_note >= MIDI_NOTE_COUNT as u8 {
            return Err(SclTuningError::InvalidMidiNote {
                note: reference_midi_note,
            });
        }
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(SclTuningError::InvalidFrequency {
                hz: format!("{freq_hz:.6}"),
            });
        }
        if !reference_freq_hz.is_finite() || reference_freq_hz <= 0.0 {
            return Err(SclTuningError::InvalidReferenceFreq {
                hz: format!("{reference_freq_hz:.6}"),
            });
        }
        let deviation_cents = (freq_hz / reference_freq_hz).log2() * CENTS_PER_OCTAVE;
        self.encode_deviation_cents(reference_midi_note, deviation_cents)
    }
}

#[cfg(test)]
mod tests;
