use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_MIN_NOTE: u8 = 0;
const MIDI_MAX_NOTE: u8 = 127;
const SEMITONES_PER_OCTAVE: i16 = 12;
const MAX_VOICING_NOTES: usize = 16;
const MIN_OCTAVE_SHIFT: i8 = -8;
const MAX_OCTAVE_SHIFT: i8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum VoicingStyle {
    #[default]
    Close,
    Drop2,
    Drop3,
    Spread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RangeClampPolicy {
    #[default]
    Reject,
    Clamp,
    FoldOctave,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingError {
    EmptyChord,
    TooManyNotes {
        count: usize,
        max: usize,
    },
    InsufficientVoicesForStyle {
        style: VoicingStyle,
        count: usize,
        required: usize,
    },
    OutOfRangeInput {
        index: usize,
        note: u8,
    },
    OutOfRangeOutput {
        index: usize,
        note: i16,
    },
    InvalidRangeBounds {
        min_note: u8,
        max_note: u8,
    },
    InvalidOctaveShift {
        shift: i8,
    },
}

impl fmt::Display for VoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChord => write!(f, "和弦音符列表不能为空"),
            Self::TooManyNotes { count, max } => {
                write!(
                    f,
                    "和弦音符数量超出上限：当前 {count} 个，最大允许 {max} 个"
                )
            }
            Self::InsufficientVoicesForStyle {
                style,
                count,
                required,
            } => {
                write!(
                    f,
                    "声部排列 {style:?} 至少需要 {required} 个音符，当前仅提供 {count} 个"
                )
            }
            Self::OutOfRangeInput { index, note } => {
                write!(
                    f,
                    "输入音符超出 MIDI 有效音域 0..=127：索引 {index} 的音高为 {note}"
                )
            }
            Self::OutOfRangeOutput { index, note } => {
                write!(f, "转换后音符超出允许音域：索引 {index} 的音高为 {note}")
            }
            Self::InvalidRangeBounds { min_note, max_note } => {
                write!(
                    f,
                    "目标音域范围无效：下限 {min_note} 与上限 {max_note} 需满足 0 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidOctaveShift { shift } => {
                write!(
                    f,
                    "八度移位参数无效：当前值 {shift}，需位于 {MIN_OCTAVE_SHIFT}..={MAX_OCTAVE_SHIFT}"
                )
            }
        }
    }
}

impl std::error::Error for VoicingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingConfig {
    pub style: VoicingStyle,
    pub octave_shift: i8,
    pub min_note: u8,
    pub max_note: u8,
    pub clamp_policy: RangeClampPolicy,
    pub sort_output: bool,
    pub deduplicate_output: bool,
}

impl Default for VoicingConfig {
    fn default() -> Self {
        Self {
            style: VoicingStyle::Close,
            octave_shift: 0,
            min_note: MIDI_MIN_NOTE,
            max_note: MIDI_MAX_NOTE,
            clamp_policy: RangeClampPolicy::Reject,
            sort_output: true,
            deduplicate_output: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingAdjustment {
    pub original_note: u8,
    pub dropped_octaves: i8,
    pub octave_shifted: i16,
    pub final_note: u8,
    pub clamped: bool,
    pub folded_octaves: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingReport {
    pub style: VoicingStyle,
    pub input_sorted_notes: Vec<u8>,
    pub output_notes: Vec<u8>,
    pub adjustments: Vec<VoicingAdjustment>,
    pub clamped_count: usize,
    pub folded_count: usize,
    pub span_semitones: u8,
    pub pitch_class_counts: BTreeMap<u8, usize>,
    pub unique_pitch_classes: BTreeSet<u8>,
}

pub fn is_valid_midi_note(note: u8) -> bool {
    note <= MIDI_MAX_NOTE
}

pub fn required_voices(style: VoicingStyle) -> usize {
    match style {
        VoicingStyle::Close => 1,
        VoicingStyle::Drop2 => 2,
        VoicingStyle::Drop3 => 3,
        VoicingStyle::Spread => 2,
    }
}

pub fn validate_voicing_config(config: &VoicingConfig) -> Result<(), VoicingError> {
    if config.min_note > config.max_note || config.max_note > MIDI_MAX_NOTE {
        return Err(VoicingError::InvalidRangeBounds {
            min_note: config.min_note,
            max_note: config.max_note,
        });
    }
    if !(MIN_OCTAVE_SHIFT..=MAX_OCTAVE_SHIFT).contains(&config.octave_shift) {
        return Err(VoicingError::InvalidOctaveShift {
            shift: config.octave_shift,
        });
    }
    Ok(())
}

pub fn clamp_midi_note(note: i16, min_note: u8, max_note: u8) -> (u8, bool) {
    let min_i = i16::from(min_note);
    let max_i = i16::from(max_note);
    if note < min_i {
        (min_note, true)
    } else if note > max_i {
        (max_note, true)
    } else {
        (note as u8, false)
    }
}

pub fn fold_note_into_range(note: i16, min_note: u8, max_note: u8) -> (u8, i8, bool) {
    let min_i = i16::from(min_note);
    let max_i = i16::from(max_note);
    let mut current = note;
    let mut folded_octaves: i8 = 0;

    if max_i - min_i >= SEMITONES_PER_OCTAVE - 1 {
        while current < min_i {
            current += SEMITONES_PER_OCTAVE;
            folded_octaves = folded_octaves.saturating_add(1);
        }
        while current > max_i {
            current -= SEMITONES_PER_OCTAVE;
            folded_octaves = folded_octaves.saturating_sub(1);
        }
    }

    let (final_note, clamped) = clamp_midi_note(current, min_note, max_note);
    (final_note, folded_octaves, clamped)
}

fn voicing_octave_offset(style: VoicingStyle, index: usize, count: usize) -> i8 {
    match style {
        VoicingStyle::Close => 0,
        VoicingStyle::Drop2 => {
            if count >= 2 && index == count - 2 {
                -1
            } else {
                0
            }
        }
        VoicingStyle::Drop3 => {
            if count >= 3 && index == count - 3 {
                -1
            } else {
                0
            }
        }
        VoicingStyle::Spread => {
            if index % 2 == 1 {
                1
            } else {
                0
            }
        }
    }
}

pub fn apply_voicing(notes: &[u8], config: &VoicingConfig) -> Result<VoicingReport, VoicingError> {
    validate_voicing_config(config)?;
    if notes.is_empty() {
        return Err(VoicingError::EmptyChord);
    }
    if notes.len() > MAX_VOICING_NOTES {
        return Err(VoicingError::TooManyNotes {
            count: notes.len(),
            max: MAX_VOICING_NOTES,
        });
    }
    for (index, &note) in notes.iter().enumerate() {
        if !is_valid_midi_note(note) {
            return Err(VoicingError::OutOfRangeInput { index, note });
        }
    }

    let required = required_voices(config.style);
    if notes.len() < required {
        return Err(VoicingError::InsufficientVoicesForStyle {
            style: config.style,
            count: notes.len(),
            required,
        });
    }

    let mut input_sorted_notes = notes.to_vec();
    input_sorted_notes.sort_unstable();

    let count = input_sorted_notes.len();
    let global_shift_semitones = i16::from(config.octave_shift) * SEMITONES_PER_OCTAVE;
    let mut adjustments = Vec::with_capacity(count);
    let mut raw_output = Vec::with_capacity(count);
    let mut clamped_count = 0usize;
    let mut folded_count = 0usize;

    for (index, &original_note) in input_sorted_notes.iter().enumerate() {
        let dropped_octaves = voicing_octave_offset(config.style, index, count);
        let style_shift_semitones = i16::from(dropped_octaves) * SEMITONES_PER_OCTAVE;
        let octave_shifted =
            i16::from(original_note) + style_shift_semitones + global_shift_semitones;

        let (final_note, folded_octaves, clamped) = match config.clamp_policy {
            RangeClampPolicy::Reject => {
                let min_i = i16::from(config.min_note);
                let max_i = i16::from(config.max_note);
                if octave_shifted < min_i || octave_shifted > max_i {
                    return Err(VoicingError::OutOfRangeOutput {
                        index,
                        note: octave_shifted,
                    });
                }
                (octave_shifted as u8, 0, false)
            }
            RangeClampPolicy::Clamp => {
                let (val, was_clamped) =
                    clamp_midi_note(octave_shifted, config.min_note, config.max_note);
                (val, 0, was_clamped)
            }
            RangeClampPolicy::FoldOctave => {
                fold_note_into_range(octave_shifted, config.min_note, config.max_note)
            }
        };

        if clamped {
            clamped_count += 1;
        }
        if folded_octaves != 0 {
            folded_count += 1;
        }

        adjustments.push(VoicingAdjustment {
            original_note,
            dropped_octaves,
            octave_shifted,
            final_note,
            clamped,
            folded_octaves,
        });
        raw_output.push(final_note);
    }

    if config.sort_output {
        raw_output.sort_unstable();
    }

    let output_notes = if config.deduplicate_output {
        let mut seen = BTreeSet::new();
        let mut deduped = Vec::with_capacity(raw_output.len());
        for note in raw_output {
            if seen.insert(note) {
                deduped.push(note);
            }
        }
        deduped
    } else {
        raw_output
    };

    let mut pitch_class_counts = BTreeMap::new();
    let mut unique_pitch_classes = BTreeSet::new();
    for &note in &output_notes {
        let pc = note % 12;
        *pitch_class_counts.entry(pc).or_insert(0) += 1;
        unique_pitch_classes.insert(pc);
    }

    let span_semitones = match (output_notes.iter().min(), output_notes.iter().max()) {
        (Some(&low), Some(&high)) => high.saturating_sub(low),
        _ => 0,
    };

    Ok(VoicingReport {
        style: config.style,
        input_sorted_notes,
        output_notes,
        adjustments,
        clamped_count,
        folded_count,
        span_semitones,
        pitch_class_counts,
        unique_pitch_classes,
    })
}

pub fn batch_apply_voicings(
    chords: &[&[u8]],
    config: &VoicingConfig,
) -> Result<Vec<VoicingReport>, VoicingError> {
    validate_voicing_config(config)?;
    let mut reports = Vec::with_capacity(chords.len());
    for chord in chords {
        reports.push(apply_voicing(chord, config)?);
    }
    Ok(reports)
}

#[cfg(test)]
mod tests;
