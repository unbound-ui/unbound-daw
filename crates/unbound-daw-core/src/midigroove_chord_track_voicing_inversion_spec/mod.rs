use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SYMBOL_LEN: usize = 32;
const MIN_CHORD_VOICES: usize = 3;
const MAX_CHORD_VOICES: usize = 8;
const MAX_INVERSION: u8 = 4;
const MIDI_MAX_NOTE: u8 = 127;
const PPQ: u64 = 960;
const DEFAULT_MAX_BASS_SPAN_SEMITONES: u8 = 12;
const DEFAULT_MAX_SINGLE_VOICE_LEAP_SEMITONES: u8 = 7;
const DEFAULT_MAX_TOTAL_MOVEMENT_SEMITONES: u16 = 16;

const TRIAD_MAJOR: [u8; 3] = [0, 4, 7];
const TRIAD_MINOR: [u8; 3] = [0, 3, 7];
const TRIAD_DIM: [u8; 3] = [0, 3, 6];
const TRIAD_AUG: [u8; 3] = [0, 4, 8];
const TRIAD_SUS2: [u8; 3] = [0, 2, 7];
const TRIAD_SUS4: [u8; 3] = [0, 5, 7];
const SEVENTH_DOM: [u8; 4] = [0, 4, 7, 10];
const SEVENTH_MAJ: [u8; 4] = [0, 4, 7, 11];
const SEVENTH_MIN: [u8; 4] = [0, 3, 7, 10];
const SEVENTH_HALF_DIM: [u8; 4] = [0, 3, 6, 10];
const SEVENTH_DIM: [u8; 4] = [0, 3, 6, 9];
const SIXTH_MAJ: [u8; 4] = [0, 4, 7, 9];
const SIXTH_MIN: [u8; 4] = [0, 3, 7, 9];
const ADD9_MAJ: [u8; 4] = [0, 4, 7, 14];
const NINTH_DOM: [u8; 5] = [0, 4, 7, 10, 14];
const NINTH_MAJ: [u8; 5] = [0, 4, 7, 11, 14];
const NINTH_MIN: [u8; 5] = [0, 3, 7, 10, 14];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoicingSpecError {
    EmptySymbol,
    SymbolTooLong {
        len: usize,
        max: usize,
    },
    InvalidRoot {
        text: String,
    },
    UnsupportedQuality {
        quality: String,
    },
    InvalidBassNote {
        text: String,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidVoicingSize {
        count: usize,
        min: usize,
        max: usize,
    },
    DuplicatePitchInVoicing {
        note: u8,
    },
    UnorderedVoicing {
        index: usize,
        prev: u8,
        current: u8,
    },
    InversionOutOfRange {
        inversion: u8,
        max: u8,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    OverlappingSegments {
        prev_end: u64,
        next_start: u64,
    },
    BassSpanExceeded {
        span_semitones: u8,
        limit_semitones: u8,
    },
    SingleVoiceLeapExceeded {
        voice_index: usize,
        leap_semitones: u8,
        limit_semitones: u8,
    },
    TotalMovementExceeded {
        total_movement: u16,
        limit_movement: u16,
    },
    VoiceCountMismatch {
        prev_count: usize,
        next_count: usize,
    },
    EmptyProgression,
}

impl fmt::Display for ChordVoicingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySymbol => write!(f, "和弦符号不能为空"),
            Self::SymbolTooLong { len, max } => {
                write!(f, "和弦符号长度 {len} 超过上限 {max}")
            }
            Self::InvalidRoot { text } => {
                write!(f, "无效的和弦根音：{text}")
            }
            Self::UnsupportedQuality { quality } => {
                write!(f, "不支持的和弦属性：{quality}")
            }
            Self::InvalidBassNote { text } => {
                write!(f, "无效的斜杠低音：{text}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高 {note} 超出合法范围 0..=127")
            }
            Self::InvalidVoicingSize { count, min, max } => {
                write!(f, "声部数量 {count} 超出合法范围 {min}..={max}")
            }
            Self::DuplicatePitchInVoicing { note } => {
                write!(f, "声部排列中存在重复音高 {note}")
            }
            Self::UnorderedVoicing {
                index,
                prev,
                current,
            } => {
                write!(f, "声部排列在第 {index} 处未严格升序：{prev} >= {current}")
            }
            Self::InversionOutOfRange { inversion, max } => {
                write!(f, "转位阶数 {inversion} 超出上限 {max}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "和弦段起止时间无效：start={start_tick} >= end={end_tick}"
                )
            }
            Self::OverlappingSegments {
                prev_end,
                next_start,
            } => {
                write!(
                    f,
                    "和弦段发生重叠：上段结束 {prev_end} > 下段开始 {next_start}"
                )
            }
            Self::BassSpanExceeded {
                span_semitones,
                limit_semitones,
            } => {
                write!(
                    f,
                    "低音跨度 {span_semitones} 半音超过上限 {limit_semitones} 半音"
                )
            }
            Self::SingleVoiceLeapExceeded {
                voice_index,
                leap_semitones,
                limit_semitones,
            } => {
                write!(
                    f,
                    "第 {voice_index} 声部跳进 {leap_semitones} 半音超过上限 {limit_semitones} 半音"
                )
            }
            Self::TotalMovementExceeded {
                total_movement,
                limit_movement,
            } => {
                write!(
                    f,
                    "总声部移动量 {total_movement} 半音超过上限 {limit_movement} 半音"
                )
            }
            Self::VoiceCountMismatch {
                prev_count,
                next_count,
            } => {
                write!(f, "相邻和弦声部数量不一致：{prev_count} != {next_count}")
            }
            Self::EmptyProgression => write!(f, "和弦进行列表不能为空"),
        }
    }
}

impl Error for ChordVoicingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Major6,
    Minor6,
    Add9,
    Dominant9,
    Major9,
    Minor9,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicingLayout {
    Close,
    Drop2,
    Drop3,
    Open,
    Spread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedChordSymbol {
    pub raw: String,
    pub root_pc: u8,
    pub quality: ChordQuality,
    pub bass_pc: u8,
    pub pitch_class_mask: u16,
    pub intervals: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub notes: Vec<u8>,
    pub inversion: u8,
    pub layout: VoicingLayout,
    pub bass_note: u8,
    pub top_note: u8,
    pub span_semitones: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingLimits {
    pub max_bass_span_semitones: u8,
    pub max_single_voice_leap_semitones: u8,
    pub max_total_movement_semitones: u16,
    pub require_same_voice_count: bool,
    pub forbid_parallel_fifths: bool,
    pub forbid_parallel_octaves: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingTransitionReport {
    pub from_bass: u8,
    pub to_bass: u8,
    pub bass_span_semitones: u8,
    pub total_movement_semitones: u16,
    pub max_single_voice_leap_semitones: u8,
    pub common_tone_count: usize,
    pub parallel_fifth_pairs: usize,
    pub parallel_octave_pairs: usize,
    pub smooth: bool,
    pub violations: Vec<ChordVoicingSpecError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackSegmentSpec {
    pub segment_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub symbol: ParsedChordSymbol,
    pub voicing: ChordVoicing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordProgressionSummary {
    pub segment_count: usize,
    pub transition_count: usize,
    pub smooth_transition_count: usize,
    pub total_movement_semitones: u16,
    pub max_bass_span_semitones: u8,
    pub quality_histogram: BTreeMap<String, usize>,
    pub root_pitch_classes: BTreeSet<u8>,
}

pub fn chord_track_ppq() -> u64 {
    PPQ
}

pub fn default_max_bass_span() -> u8 {
    DEFAULT_MAX_BASS_SPAN_SEMITONES
}

pub fn default_voice_leading_limits() -> VoiceLeadingLimits {
    VoiceLeadingLimits {
        max_bass_span_semitones: DEFAULT_MAX_BASS_SPAN_SEMITONES,
        max_single_voice_leap_semitones: DEFAULT_MAX_SINGLE_VOICE_LEAP_SEMITONES,
        max_total_movement_semitones: DEFAULT_MAX_TOTAL_MOVEMENT_SEMITONES,
        require_same_voice_count: true,
        forbid_parallel_fifths: true,
        forbid_parallel_octaves: true,
    }
}

pub fn quality_intervals(quality: ChordQuality) -> &'static [u8] {
    match quality {
        ChordQuality::Major => &TRIAD_MAJOR,
        ChordQuality::Minor => &TRIAD_MINOR,
        ChordQuality::Diminished => &TRIAD_DIM,
        ChordQuality::Augmented => &TRIAD_AUG,
        ChordQuality::Sus2 => &TRIAD_SUS2,
        ChordQuality::Sus4 => &TRIAD_SUS4,
        ChordQuality::Dominant7 => &SEVENTH_DOM,
        ChordQuality::Major7 => &SEVENTH_MAJ,
        ChordQuality::Minor7 => &SEVENTH_MIN,
        ChordQuality::HalfDiminished7 => &SEVENTH_HALF_DIM,
        ChordQuality::Diminished7 => &SEVENTH_DIM,
        ChordQuality::Major6 => &SIXTH_MAJ,
        ChordQuality::Minor6 => &SIXTH_MIN,
        ChordQuality::Add9 => &ADD9_MAJ,
        ChordQuality::Dominant9 => &NINTH_DOM,
        ChordQuality::Major9 => &NINTH_MAJ,
        ChordQuality::Minor9 => &NINTH_MIN,
    }
}

pub fn quality_label(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Major => "maj",
        ChordQuality::Minor => "min",
        ChordQuality::Diminished => "dim",
        ChordQuality::Augmented => "aug",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Dominant7 => "7",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Minor7 => "min7",
        ChordQuality::HalfDiminished7 => "m7b5",
        ChordQuality::Diminished7 => "dim7",
        ChordQuality::Major6 => "6",
        ChordQuality::Minor6 => "m6",
        ChordQuality::Add9 => "add9",
        ChordQuality::Dominant9 => "9",
        ChordQuality::Major9 => "maj9",
        ChordQuality::Minor9 => "min9",
    }
}

pub fn format_pitch_class(pc: u8) -> &'static str {
    match pc % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

pub fn pitch_class_mask_from_intervals(root_pc: u8, intervals: &[u8]) -> u16 {
    let mut mask = 0_u16;
    for interval in intervals {
        let pc = (root_pc.saturating_add(*interval)) % 12;
        mask |= 1_u16 << pc;
    }
    mask
}

fn parse_pitch_prefix(text: &str) -> Option<(u8, usize)> {
    let mut chars = text.chars();
    let letter = chars.next()?;
    let base: i8 = match letter {
        'C' | 'c' => 0,
        'D' | 'd' => 2,
        'E' | 'e' => 4,
        'F' | 'f' => 5,
        'G' | 'g' => 7,
        'A' | 'a' => 9,
        'B' | 'b' => 11,
        _ => return None,
    };
    let mut consumed = letter.len_utf8();
    let mut accidental: i8 = 0;
    if let Some(next) = chars.next() {
        match next {
            '#' => {
                accidental = 1;
                consumed += next.len_utf8();
            }
            'b' => {
                accidental = -1;
                consumed += next.len_utf8();
            }
            _ => {}
        }
    }
    let pc = (base + accidental).rem_euclid(12) as u8;
    Some((pc, consumed))
}

fn parse_quality(text: &str) -> Option<ChordQuality> {
    match text {
        "" | "maj" | "M" => Some(ChordQuality::Major),
        "m" | "min" | "-" => Some(ChordQuality::Minor),
        "dim" | "o" => Some(ChordQuality::Diminished),
        "aug" | "+" => Some(ChordQuality::Augmented),
        "sus2" => Some(ChordQuality::Sus2),
        "sus4" | "sus" => Some(ChordQuality::Sus4),
        "7" | "dom7" => Some(ChordQuality::Dominant7),
        "maj7" | "M7" => Some(ChordQuality::Major7),
        "m7" | "min7" | "-7" => Some(ChordQuality::Minor7),
        "m7b5" | "min7b5" => Some(ChordQuality::HalfDiminished7),
        "dim7" | "o7" => Some(ChordQuality::Diminished7),
        "6" | "maj6" => Some(ChordQuality::Major6),
        "m6" | "min6" => Some(ChordQuality::Minor6),
        "add9" => Some(ChordQuality::Add9),
        "9" | "dom9" => Some(ChordQuality::Dominant9),
        "maj9" | "M9" => Some(ChordQuality::Major9),
        "m9" | "min9" | "-9" => Some(ChordQuality::Minor9),
        _ => None,
    }
}

pub fn parse_chord_symbol(input: &str) -> Result<ParsedChordSymbol, ChordVoicingSpecError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChordVoicingSpecError::EmptySymbol);
    }
    if trimmed.len() > MAX_SYMBOL_LEN {
        return Err(ChordVoicingSpecError::SymbolTooLong {
            len: trimmed.len(),
            max: MAX_SYMBOL_LEN,
        });
    }
    let (main_part, bass_part) = match trimmed.split_once('/') {
        Some((left, right)) => (left.trim(), Some(right.trim())),
        None => (trimmed, None),
    };
    let (root_pc, root_len) =
        parse_pitch_prefix(main_part).ok_or_else(|| ChordVoicingSpecError::InvalidRoot {
            text: main_part.to_string(),
        })?;
    let quality_text = main_part.get(root_len..).unwrap_or("");
    let quality =
        parse_quality(quality_text).ok_or_else(|| ChordVoicingSpecError::UnsupportedQuality {
            quality: quality_text.to_string(),
        })?;
    let bass_pc = match bass_part {
        Some(bass_text) => {
            if bass_text.is_empty() {
                return Err(ChordVoicingSpecError::InvalidBassNote {
                    text: bass_text.to_string(),
                });
            }
            let (pc, consumed) = parse_pitch_prefix(bass_text).ok_or_else(|| {
                ChordVoicingSpecError::InvalidBassNote {
                    text: bass_text.to_string(),
                }
            })?;
            if consumed != bass_text.len() {
                return Err(ChordVoicingSpecError::InvalidBassNote {
                    text: bass_text.to_string(),
                });
            }
            pc
        }
        None => root_pc,
    };
    let intervals = quality_intervals(quality).to_vec();
    let mut pitch_class_mask = pitch_class_mask_from_intervals(root_pc, &intervals);
    pitch_class_mask |= 1_u16 << bass_pc;
    Ok(ParsedChordSymbol {
        raw: trimmed.to_string(),
        root_pc,
        quality,
        bass_pc,
        pitch_class_mask,
        intervals,
    })
}

pub fn invert_voicing(notes: &[u8], inversion: u8) -> Result<Vec<u8>, ChordVoicingSpecError> {
    if notes.len() < MIN_CHORD_VOICES || notes.len() > MAX_CHORD_VOICES {
        return Err(ChordVoicingSpecError::InvalidVoicingSize {
            count: notes.len(),
            min: MIN_CHORD_VOICES,
            max: MAX_CHORD_VOICES,
        });
    }
    if inversion > MAX_INVERSION {
        return Err(ChordVoicingSpecError::InversionOutOfRange {
            inversion,
            max: MAX_INVERSION,
        });
    }
    let mut out = notes.to_vec();
    for note in &out {
        if *note > MIDI_MAX_NOTE {
            return Err(ChordVoicingSpecError::InvalidMidiNote { note: *note });
        }
    }
    out.sort_unstable();
    let steps = usize::from(inversion);
    for _ in 0..steps {
        let lowest = out.remove(0);
        let raised = lowest
            .checked_add(12)
            .filter(|val| *val <= MIDI_MAX_NOTE)
            .ok_or(ChordVoicingSpecError::InvalidMidiNote {
                note: lowest.saturating_add(12),
            })?;
        out.push(raised);
        out.sort_unstable();
    }
    Ok(out)
}

fn apply_layout(notes: &mut [u8], layout: VoicingLayout) -> Result<(), ChordVoicingSpecError> {
    let len = notes.len();
    match layout {
        VoicingLayout::Close => {}
        VoicingLayout::Drop2 => {
            if len >= 4 {
                let idx = len - 2;
                let lowered = notes[idx]
                    .checked_sub(12)
                    .ok_or(ChordVoicingSpecError::InvalidMidiNote { note: 0 })?;
                notes[idx] = lowered;
            }
        }
        VoicingLayout::Drop3 => {
            if len >= 4 {
                let idx = len - 3;
                let lowered = notes[idx]
                    .checked_sub(12)
                    .ok_or(ChordVoicingSpecError::InvalidMidiNote { note: 0 })?;
                notes[idx] = lowered;
            }
        }
        VoicingLayout::Open => {
            for idx in (1..len).step_by(2) {
                let raised = notes[idx]
                    .checked_add(12)
                    .filter(|val| *val <= MIDI_MAX_NOTE)
                    .ok_or(ChordVoicingSpecError::InvalidMidiNote {
                        note: notes[idx].saturating_add(12),
                    })?;
                notes[idx] = raised;
            }
        }
        VoicingLayout::Spread => {
            if len >= 3 {
                let lowered = notes[0]
                    .checked_sub(12)
                    .ok_or(ChordVoicingSpecError::InvalidMidiNote { note: 0 })?;
                notes[0] = lowered;
                let last = len - 1;
                let raised = notes[last]
                    .checked_add(12)
                    .filter(|val| *val <= MIDI_MAX_NOTE)
                    .ok_or(ChordVoicingSpecError::InvalidMidiNote {
                        note: notes[last].saturating_add(12),
                    })?;
                notes[last] = raised;
            }
        }
    }
    notes.sort_unstable();
    Ok(())
}

pub fn validate_voicing(voicing: &ChordVoicing) -> Result<(), ChordVoicingSpecError> {
    let count = voicing.notes.len();
    if !(MIN_CHORD_VOICES..=MAX_CHORD_VOICES).contains(&count) {
        return Err(ChordVoicingSpecError::InvalidVoicingSize {
            count,
            min: MIN_CHORD_VOICES,
            max: MAX_CHORD_VOICES,
        });
    }
    if voicing.inversion > MAX_INVERSION {
        return Err(ChordVoicingSpecError::InversionOutOfRange {
            inversion: voicing.inversion,
            max: MAX_INVERSION,
        });
    }
    let mut seen = BTreeSet::new();
    for (idx, note) in voicing.notes.iter().enumerate() {
        if *note > MIDI_MAX_NOTE {
            return Err(ChordVoicingSpecError::InvalidMidiNote { note: *note });
        }
        if !seen.insert(*note) {
            return Err(ChordVoicingSpecError::DuplicatePitchInVoicing { note: *note });
        }
        if idx > 0 {
            let prev = voicing.notes[idx - 1];
            if prev >= *note {
                return Err(ChordVoicingSpecError::UnorderedVoicing {
                    index: idx,
                    prev,
                    current: *note,
                });
            }
        }
    }
    Ok(())
}

pub fn build_voicing(
    symbol: &ParsedChordSymbol,
    base_octave: i8,
    inversion: u8,
    layout: VoicingLayout,
) -> Result<ChordVoicing, ChordVoicingSpecError> {
    let base_midi = i16::from(base_octave) * 12 + 12 + i16::from(symbol.root_pc);
    let mut notes = Vec::with_capacity(symbol.intervals.len());
    for interval in &symbol.intervals {
        let raw = base_midi + i16::from(*interval);
        let note = u8::try_from(raw)
            .ok()
            .filter(|val| *val <= MIDI_MAX_NOTE)
            .ok_or(ChordVoicingSpecError::InvalidMidiNote {
                note: raw.clamp(0, i16::from(MIDI_MAX_NOTE)) as u8,
            })?;
        notes.push(note);
    }
    let mut inverted = invert_voicing(&notes, inversion)?;
    apply_layout(&mut inverted, layout)?;
    let bass_note = inverted[0];
    let top_note = inverted[inverted.len() - 1];
    let span_semitones = top_note.saturating_sub(bass_note);
    let voicing = ChordVoicing {
        notes: inverted,
        inversion,
        layout,
        bass_note,
        top_note,
        span_semitones,
    };
    validate_voicing(&voicing)?;
    Ok(voicing)
}

fn count_parallel_intervals(prev: &[u8], next: &[u8], target_mod: u8) -> usize {
    let mut count = 0usize;
    let pairs = prev.len().min(next.len());
    for i in 0..pairs {
        for j in (i + 1)..pairs {
            let prev_interval = prev[j].abs_diff(prev[i]) % 12;
            let next_interval = next[j].abs_diff(next[i]) % 12;
            let moved_i = prev[i] != next[i];
            let moved_j = prev[j] != next[j];
            let same_dir = (next[i] > prev[i] && next[j] > prev[j])
                || (next[i] < prev[i] && next[j] < prev[j]);
            if moved_i
                && moved_j
                && same_dir
                && prev_interval == target_mod
                && next_interval == target_mod
            {
                count += 1;
            }
        }
    }
    count
}

pub fn evaluate_voice_leading(
    prev: &ChordVoicing,
    next: &ChordVoicing,
    limits: &VoiceLeadingLimits,
) -> Result<VoiceLeadingTransitionReport, ChordVoicingSpecError> {
    validate_voicing(prev)?;
    validate_voicing(next)?;
    let mut violations = Vec::new();
    if limits.require_same_voice_count && prev.notes.len() != next.notes.len() {
        violations.push(ChordVoicingSpecError::VoiceCountMismatch {
            prev_count: prev.notes.len(),
            next_count: next.notes.len(),
        });
    }
    let bass_span_semitones = prev.bass_note.abs_diff(next.bass_note);
    if bass_span_semitones > limits.max_bass_span_semitones {
        violations.push(ChordVoicingSpecError::BassSpanExceeded {
            span_semitones: bass_span_semitones,
            limit_semitones: limits.max_bass_span_semitones,
        });
    }
    let paired = prev.notes.len().min(next.notes.len());
    let mut total_movement_semitones = 0_u16;
    let mut max_single_voice_leap_semitones = 0_u8;
    for idx in 0..paired {
        let leap = prev.notes[idx].abs_diff(next.notes[idx]);
        total_movement_semitones = total_movement_semitones.saturating_add(u16::from(leap));
        if leap > max_single_voice_leap_semitones {
            max_single_voice_leap_semitones = leap;
        }
        if leap > limits.max_single_voice_leap_semitones {
            violations.push(ChordVoicingSpecError::SingleVoiceLeapExceeded {
                voice_index: idx,
                leap_semitones: leap,
                limit_semitones: limits.max_single_voice_leap_semitones,
            });
        }
    }
    if total_movement_semitones > limits.max_total_movement_semitones {
        violations.push(ChordVoicingSpecError::TotalMovementExceeded {
            total_movement: total_movement_semitones,
            limit_movement: limits.max_total_movement_semitones,
        });
    }
    let prev_pcs: BTreeSet<u8> = prev.notes.iter().map(|note| note % 12).collect();
    let next_pcs: BTreeSet<u8> = next.notes.iter().map(|note| note % 12).collect();
    let common_tone_count = prev_pcs.intersection(&next_pcs).count();
    let parallel_fifth_pairs = if limits.forbid_parallel_fifths {
        count_parallel_intervals(&prev.notes, &next.notes, 7)
    } else {
        0
    };
    let parallel_octave_pairs = if limits.forbid_parallel_octaves {
        count_parallel_intervals(&prev.notes, &next.notes, 0)
    } else {
        0
    };
    let smooth = violations.is_empty() && parallel_fifth_pairs == 0 && parallel_octave_pairs == 0;
    Ok(VoiceLeadingTransitionReport {
        from_bass: prev.bass_note,
        to_bass: next.bass_note,
        bass_span_semitones,
        total_movement_semitones,
        max_single_voice_leap_semitones,
        common_tone_count,
        parallel_fifth_pairs,
        parallel_octave_pairs,
        smooth,
        violations,
    })
}

pub fn find_smoothest_inversion(
    prev: &ChordVoicing,
    next_symbol: &ParsedChordSymbol,
    base_octave: i8,
    layout: VoicingLayout,
    limits: &VoiceLeadingLimits,
) -> Result<(ChordVoicing, VoiceLeadingTransitionReport), ChordVoicingSpecError> {
    let max_inv = next_symbol
        .intervals
        .len()
        .saturating_sub(1)
        .min(usize::from(MAX_INVERSION)) as u8;
    let mut best: Option<(ChordVoicing, VoiceLeadingTransitionReport)> = None;
    for inv in 0..=max_inv {
        for octave_offset in -1_i8..=1_i8 {
            let candidate_octave = base_octave.saturating_add(octave_offset);
            let candidate = match build_voicing(next_symbol, candidate_octave, inv, layout) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let report = match evaluate_voice_leading(prev, &candidate, limits) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let replace = match &best {
                None => true,
                Some((_, best_report)) => {
                    (
                        report.smooth,
                        std::cmp::Reverse(report.total_movement_semitones),
                        std::cmp::Reverse(report.bass_span_semitones),
                    ) > (
                        best_report.smooth,
                        std::cmp::Reverse(best_report.total_movement_semitones),
                        std::cmp::Reverse(best_report.bass_span_semitones),
                    )
                }
            };
            if replace {
                best = Some((candidate, report));
            }
        }
    }
    best.ok_or(ChordVoicingSpecError::EmptyProgression)
}

pub fn validate_chord_track_segments(
    segments: &[ChordTrackSegmentSpec],
    limits: &VoiceLeadingLimits,
) -> Result<ChordProgressionSummary, ChordVoicingSpecError> {
    if segments.is_empty() {
        return Err(ChordVoicingSpecError::EmptyProgression);
    }
    let mut quality_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut root_pitch_classes: BTreeSet<u8> = BTreeSet::new();
    let mut transition_count = 0usize;
    let mut smooth_transition_count = 0usize;
    let mut total_movement_semitones = 0_u16;
    let mut max_bass_span_semitones = 0_u8;

    for (idx, seg) in segments.iter().enumerate() {
        if seg.start_tick >= seg.end_tick {
            return Err(ChordVoicingSpecError::InvalidTickRange {
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        validate_voicing(&seg.voicing)?;
        let label = quality_label(seg.symbol.quality).to_string();
        *quality_histogram.entry(label).or_insert(0) += 1;
        root_pitch_classes.insert(seg.symbol.root_pc);
        if idx > 0 {
            let prev = &segments[idx - 1];
            if prev.end_tick > seg.start_tick {
                return Err(ChordVoicingSpecError::OverlappingSegments {
                    prev_end: prev.end_tick,
                    next_start: seg.start_tick,
                });
            }
            let report = evaluate_voice_leading(&prev.voicing, &seg.voicing, limits)?;
            transition_count += 1;
            if report.smooth {
                smooth_transition_count += 1;
            }
            total_movement_semitones =
                total_movement_semitones.saturating_add(report.total_movement_semitones);
            if report.bass_span_semitones > max_bass_span_semitones {
                max_bass_span_semitones = report.bass_span_semitones;
            }
        }
    }

    Ok(ChordProgressionSummary {
        segment_count: segments.len(),
        transition_count,
        smooth_transition_count,
        total_movement_semitones,
        max_bass_span_semitones,
        quality_histogram,
        root_pitch_classes,
    })
}

pub fn lookup_segment_at_tick(
    segments: &[ChordTrackSegmentSpec],
    tick: u64,
) -> Option<&ChordTrackSegmentSpec> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn pitch_class_in_chord(symbol: &ParsedChordSymbol, midi_note: u8) -> bool {
    let pc = midi_note % 12;
    (symbol.pitch_class_mask & (1_u16 << pc)) != 0
}

#[cfg(test)]
mod tests;
