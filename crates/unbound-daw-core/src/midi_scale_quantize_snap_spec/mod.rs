use std::error::Error;
use std::fmt;

const MIDI_NOTE_MIN: u8 = 0;
const MIDI_NOTE_MAX: u8 = 127;
const PITCH_CLASSES: u8 = 12;
const FULL_OCTAVE_MASK: u16 = 0x0FFF;
const MAX_BATCH_NOTES: usize = 65_536;
const MAX_STRENGTH_PCT: u8 = 100;

const MASK_MAJOR: u16 = 0b1010_1011_0101;
const MASK_NATURAL_MINOR: u16 = 0b0101_1010_1101;
const MASK_HARMONIC_MINOR: u16 = 0b1001_1010_1101;
const MASK_MELODIC_MINOR: u16 = 0b1010_1010_1101;
const MASK_DORIAN: u16 = 0b0110_1010_1101;
const MASK_PHRYGIAN: u16 = 0b0101_1010_1011;
const MASK_LYDIAN: u16 = 0b1010_1101_0101;
const MASK_MIXOLYDIAN: u16 = 0b0110_1011_0101;
const MASK_LOCRIAN: u16 = 0b0101_0110_1011;
const MASK_MAJOR_PENTATONIC: u16 = 0b0010_1001_0101;
const MASK_MINOR_PENTATONIC: u16 = 0b0100_1010_1001;
const MASK_BLUES_MINOR: u16 = 0b0100_1110_1001;
const MASK_BLUES_MAJOR: u16 = 0b0010_1001_1101;

const INTERVALS_MAJOR: &[u8] = &[0, 2, 4, 5, 7, 9, 11];
const INTERVALS_NATURAL_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 10];
const INTERVALS_HARMONIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 11];
const INTERVALS_MELODIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 9, 11];
const INTERVALS_DORIAN: &[u8] = &[0, 2, 3, 5, 7, 9, 10];
const INTERVALS_PHRYGIAN: &[u8] = &[0, 1, 3, 5, 7, 8, 10];
const INTERVALS_LYDIAN: &[u8] = &[0, 2, 4, 6, 7, 9, 11];
const INTERVALS_MIXOLYDIAN: &[u8] = &[0, 2, 4, 5, 7, 9, 10];
const INTERVALS_LOCRIAN: &[u8] = &[0, 1, 3, 5, 6, 8, 10];
const INTERVALS_MAJOR_PENTATONIC: &[u8] = &[0, 2, 4, 7, 9];
const INTERVALS_MINOR_PENTATONIC: &[u8] = &[0, 3, 5, 7, 10];
const INTERVALS_BLUES_MINOR: &[u8] = &[0, 3, 5, 6, 7, 10];
const INTERVALS_BLUES_MAJOR: &[u8] = &[0, 2, 3, 4, 7, 9];

const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const BUILTIN_SCALES: [ScaleKind; 13] = [
    ScaleKind::Major,
    ScaleKind::NaturalMinor,
    ScaleKind::HarmonicMinor,
    ScaleKind::MelodicMinor,
    ScaleKind::Dorian,
    ScaleKind::Phrygian,
    ScaleKind::Lydian,
    ScaleKind::Mixolydian,
    ScaleKind::Locrian,
    ScaleKind::MajorPentatonic,
    ScaleKind::MinorPentatonic,
    ScaleKind::BluesMinor,
    ScaleKind::BluesMajor,
];

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    BluesMinor,
    BluesMajor,
    Custom(u16),
}

impl ScaleKind {
    pub fn all_builtin() -> &'static [ScaleKind] {
        &BUILTIN_SCALES
    }

    pub fn interval_mask(self) -> u16 {
        match self {
            ScaleKind::Major => MASK_MAJOR,
            ScaleKind::NaturalMinor => MASK_NATURAL_MINOR,
            ScaleKind::HarmonicMinor => MASK_HARMONIC_MINOR,
            ScaleKind::MelodicMinor => MASK_MELODIC_MINOR,
            ScaleKind::Dorian => MASK_DORIAN,
            ScaleKind::Phrygian => MASK_PHRYGIAN,
            ScaleKind::Lydian => MASK_LYDIAN,
            ScaleKind::Mixolydian => MASK_MIXOLYDIAN,
            ScaleKind::Locrian => MASK_LOCRIAN,
            ScaleKind::MajorPentatonic => MASK_MAJOR_PENTATONIC,
            ScaleKind::MinorPentatonic => MASK_MINOR_PENTATONIC,
            ScaleKind::BluesMinor => MASK_BLUES_MINOR,
            ScaleKind::BluesMajor => MASK_BLUES_MAJOR,
            ScaleKind::Custom(mask) => mask,
        }
    }

    pub fn intervals(self) -> Option<&'static [u8]> {
        match self {
            ScaleKind::Major => Some(INTERVALS_MAJOR),
            ScaleKind::NaturalMinor => Some(INTERVALS_NATURAL_MINOR),
            ScaleKind::HarmonicMinor => Some(INTERVALS_HARMONIC_MINOR),
            ScaleKind::MelodicMinor => Some(INTERVALS_MELODIC_MINOR),
            ScaleKind::Dorian => Some(INTERVALS_DORIAN),
            ScaleKind::Phrygian => Some(INTERVALS_PHRYGIAN),
            ScaleKind::Lydian => Some(INTERVALS_LYDIAN),
            ScaleKind::Mixolydian => Some(INTERVALS_MIXOLYDIAN),
            ScaleKind::Locrian => Some(INTERVALS_LOCRIAN),
            ScaleKind::MajorPentatonic => Some(INTERVALS_MAJOR_PENTATONIC),
            ScaleKind::MinorPentatonic => Some(INTERVALS_MINOR_PENTATONIC),
            ScaleKind::BluesMinor => Some(INTERVALS_BLUES_MINOR),
            ScaleKind::BluesMajor => Some(INTERVALS_BLUES_MAJOR),
            ScaleKind::Custom(_) => None,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            ScaleKind::Major => "自然大调（爱奥尼亚）",
            ScaleKind::NaturalMinor => "自然小调（艾奥利亚）",
            ScaleKind::HarmonicMinor => "和声小调",
            ScaleKind::MelodicMinor => "旋律小调",
            ScaleKind::Dorian => "多利亚调式",
            ScaleKind::Phrygian => "弗里几亚调式",
            ScaleKind::Lydian => "利底亚调式",
            ScaleKind::Mixolydian => "混合利底亚调式",
            ScaleKind::Locrian => "洛克里亚调式",
            ScaleKind::MajorPentatonic => "大调五声音阶",
            ScaleKind::MinorPentatonic => "小调五声音阶",
            ScaleKind::BluesMinor => "小调蓝调音阶",
            ScaleKind::BluesMajor => "大调蓝调音阶",
            ScaleKind::Custom(_) => "自定义音阶",
        }
    }

    pub fn degree_count(self) -> u8 {
        (self.interval_mask() & FULL_OCTAVE_MASK).count_ones() as u8
    }

    pub fn validate(self) -> Result<(), ScaleSnapError> {
        let mask = self.interval_mask();
        if (mask & !FULL_OCTAVE_MASK) != 0 {
            return Err(ScaleSnapError::InvalidScaleMask { mask });
        }
        if mask == 0 {
            return Err(ScaleSnapError::EmptyScaleMask);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SnapDirection {
    NearestPreferDown,
    NearestPreferUp,
    Up,
    Down,
}

impl SnapDirection {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            SnapDirection::NearestPreferDown => "最近音高（等距向下）",
            SnapDirection::NearestPreferUp => "最近音高（等距向上）",
            SnapDirection::Up => "向上吸附",
            SnapDirection::Down => "向下吸附",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum OutOfRangePolicy {
    ClampToBounds,
    Reject,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScaleSnapError {
    InvalidMidiNote {
        note: u8,
    },
    InvalidRootPitchClass {
        root_pc: u8,
    },
    EmptyScaleMask,
    InvalidScaleMask {
        mask: u16,
    },
    InvalidPitchRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidStrengthPercent {
        strength_pct: u8,
    },
    NoCandidateInRange {
        note: u8,
        min_note: u8,
        max_note: u8,
        direction: SnapDirection,
    },
    BatchLimitExceeded {
        count: usize,
        max_count: usize,
    },
    NoteOutOfRange {
        note: u8,
        min_note: u8,
        max_note: u8,
    },
}

impl fmt::Display for ScaleSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScaleSnapError::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音高编号：{note}（有效范围为 0..=127）")
            }
            ScaleSnapError::InvalidRootPitchClass { root_pc } => {
                write!(f, "无效的主音音级：{root_pc}（有效范围为 0..=11）")
            }
            ScaleSnapError::EmptyScaleMask => {
                write!(f, "音阶掩码不能为空，至少需要包含一个音级")
            }
            ScaleSnapError::InvalidScaleMask { mask } => {
                write!(f, "音阶掩码超出 12 音级低位范围：0x{mask:04X}")
            }
            ScaleSnapError::InvalidPitchRange { min_note, max_note } => {
                write!(
                    f,
                    "无效的音高范围：最低音 {min_note} 到最高音 {max_note}（须满足 0 <= 最低音 <= 最高音 <= 127）"
                )
            }
            ScaleSnapError::InvalidStrengthPercent { strength_pct } => {
                write!(
                    f,
                    "无效的量化强度百分比：{strength_pct}%（有效范围为 0..=100）"
                )
            }
            ScaleSnapError::NoCandidateInRange {
                note,
                min_note,
                max_note,
                direction,
            } => {
                write!(
                    f,
                    "音高 {note} 在范围 {min_note}..={max_note} 内按“{}”找不到可吸附的目标音阶音",
                    direction.display_name_zh()
                )
            }
            ScaleSnapError::BatchLimitExceeded { count, max_count } => {
                write!(f, "批量吸附音符数量 {count} 超过上限 {max_count}")
            }
            ScaleSnapError::NoteOutOfRange {
                note,
                min_note,
                max_note,
            } => {
                write!(f, "输入音高 {note} 超出允许范围 {min_note}..={max_note}")
            }
        }
    }
}

impl Error for ScaleSnapError {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ScaleSpec {
    pub root_pc: u8,
    pub kind: ScaleKind,
}

impl ScaleSpec {
    pub fn new(root_pc: u8, kind: ScaleKind) -> Result<Self, ScaleSnapError> {
        let spec = Self { root_pc, kind };
        spec.validate()?;
        Ok(spec)
    }

    pub fn custom(root_pc: u8, mask: u16) -> Result<Self, ScaleSnapError> {
        Self::new(root_pc, ScaleKind::Custom(mask))
    }

    pub fn validate(&self) -> Result<(), ScaleSnapError> {
        if self.root_pc >= PITCH_CLASSES {
            return Err(ScaleSnapError::InvalidRootPitchClass {
                root_pc: self.root_pc,
            });
        }
        self.kind.validate()
    }

    pub fn absolute_mask(&self) -> u16 {
        let relative = self.kind.interval_mask() & FULL_OCTAVE_MASK;
        let shift = self.root_pc % PITCH_CLASSES;
        if shift == 0 {
            return relative;
        }
        let left = (relative << shift) & FULL_OCTAVE_MASK;
        let right = relative >> (PITCH_CLASSES - shift);
        left | right
    }

    pub fn contains_pitch_class(&self, pitch_class: u8) -> bool {
        let pc = pitch_class % PITCH_CLASSES;
        (self.absolute_mask() & (1_u16 << pc)) != 0
    }

    pub fn contains_note(&self, note: u8) -> Result<bool, ScaleSnapError> {
        self.validate()?;
        ensure_midi_note(note)?;
        Ok(self.contains_pitch_class(note % PITCH_CLASSES))
    }

    pub fn degree_of_note(&self, note: u8) -> Result<Option<u8>, ScaleSnapError> {
        self.validate()?;
        ensure_midi_note(note)?;
        let offset = (note % PITCH_CLASSES + PITCH_CLASSES - self.root_pc) % PITCH_CLASSES;
        let rel_mask = self.kind.interval_mask() & FULL_OCTAVE_MASK;
        if (rel_mask & (1_u16 << offset)) == 0 {
            return Ok(None);
        }
        let lower_bits = rel_mask & ((1_u16 << offset) - 1);
        Ok(Some(lower_bits.count_ones() as u8))
    }

    pub fn scale_notes_in_range(
        &self,
        min_note: u8,
        max_note: u8,
    ) -> Result<Vec<u8>, ScaleSnapError> {
        self.validate()?;
        ensure_pitch_range(min_note, max_note)?;
        let mask = self.absolute_mask();
        let mut notes = Vec::new();
        for note in min_note..=max_note {
            let pc = note % PITCH_CLASSES;
            if (mask & (1_u16 << pc)) != 0 {
                notes.push(note);
            }
        }
        Ok(notes)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScaleQuantizeConfig {
    pub scale: ScaleSpec,
    pub direction: SnapDirection,
    pub min_note: u8,
    pub max_note: u8,
    pub strength_pct: u8,
    pub out_of_range: OutOfRangePolicy,
}

impl ScaleQuantizeConfig {
    pub fn default_for(scale: ScaleSpec) -> Result<Self, ScaleSnapError> {
        scale.validate()?;
        Ok(Self {
            scale,
            direction: SnapDirection::NearestPreferDown,
            min_note: MIDI_NOTE_MIN,
            max_note: MIDI_NOTE_MAX,
            strength_pct: MAX_STRENGTH_PCT,
            out_of_range: OutOfRangePolicy::ClampToBounds,
        })
    }

    pub fn validate(&self) -> Result<(), ScaleSnapError> {
        self.scale.validate()?;
        ensure_pitch_range(self.min_note, self.max_note)?;
        if self.strength_pct > MAX_STRENGTH_PCT {
            return Err(ScaleSnapError::InvalidStrengthPercent {
                strength_pct: self.strength_pct,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScaleSnapResult {
    pub source_note: u8,
    pub base_note: u8,
    pub target_scale_note: u8,
    pub quantized_note: u8,
    pub delta_semitones: i8,
    pub in_scale_before: bool,
    pub clamped: bool,
    pub changed: bool,
}

pub fn snap_note(
    note: u8,
    config: &ScaleQuantizeConfig,
) -> Result<ScaleSnapResult, ScaleSnapError> {
    config.validate()?;
    ensure_midi_note(note)?;

    let (base_note, clamped) = if note < config.min_note || note > config.max_note {
        match config.out_of_range {
            OutOfRangePolicy::ClampToBounds => (note.clamp(config.min_note, config.max_note), true),
            OutOfRangePolicy::Reject => {
                return Err(ScaleSnapError::NoteOutOfRange {
                    note,
                    min_note: config.min_note,
                    max_note: config.max_note,
                });
            }
        }
    } else {
        (note, false)
    };

    let abs_mask = config.scale.absolute_mask();
    let in_scale_before = mask_contains_note(abs_mask, note);
    let target_scale_note = find_target_note(
        base_note,
        abs_mask,
        config.min_note,
        config.max_note,
        config.direction,
    )?;

    let quantized_note = if config.strength_pct == MAX_STRENGTH_PCT {
        target_scale_note
    } else if config.strength_pct == 0 {
        base_note
    } else {
        let diff = i32::from(target_scale_note) - i32::from(base_note);
        let scaled = round_div_i32(
            diff * i32::from(config.strength_pct),
            i32::from(MAX_STRENGTH_PCT),
        );
        let candidate = i32::from(base_note) + scaled;
        candidate.clamp(i32::from(config.min_note), i32::from(config.max_note)) as u8
    };

    let delta_semitones = (i16::from(quantized_note) - i16::from(note)) as i8;
    let changed = quantized_note != note;

    Ok(ScaleSnapResult {
        source_note: note,
        base_note,
        target_scale_note,
        quantized_note,
        delta_semitones,
        in_scale_before,
        clamped,
        changed,
    })
}

pub fn snap_notes(
    notes: &[u8],
    config: &ScaleQuantizeConfig,
) -> Result<Vec<ScaleSnapResult>, ScaleSnapError> {
    config.validate()?;
    if notes.len() > MAX_BATCH_NOTES {
        return Err(ScaleSnapError::BatchLimitExceeded {
            count: notes.len(),
            max_count: MAX_BATCH_NOTES,
        });
    }
    let mut results = Vec::with_capacity(notes.len());
    for &note in notes {
        results.push(snap_note(note, config)?);
    }
    Ok(results)
}

pub fn fold_note_to_scale(
    note: u8,
    scale: &ScaleSpec,
    direction: SnapDirection,
) -> Result<u8, ScaleSnapError> {
    let config = ScaleQuantizeConfig {
        scale: *scale,
        direction,
        min_note: MIDI_NOTE_MIN,
        max_note: MIDI_NOTE_MAX,
        strength_pct: MAX_STRENGTH_PCT,
        out_of_range: OutOfRangePolicy::Reject,
    };
    Ok(snap_note(note, &config)?.quantized_note)
}

pub fn transpose_scale_degrees(
    note: u8,
    degree_steps: i32,
    scale: &ScaleSpec,
    min_note: u8,
    max_note: u8,
) -> Result<u8, ScaleSnapError> {
    scale.validate()?;
    ensure_midi_note(note)?;
    ensure_pitch_range(min_note, max_note)?;
    let abs_mask = scale.absolute_mask();
    let snapped = find_target_note(
        note.clamp(min_note, max_note),
        abs_mask,
        min_note,
        max_note,
        SnapDirection::NearestPreferDown,
    )?;

    if degree_steps == 0 {
        return Ok(snapped);
    }

    let scale_notes = scale.scale_notes_in_range(min_note, max_note)?;
    let Some(current_idx) = scale_notes.iter().position(|&n| n == snapped) else {
        return Err(ScaleSnapError::NoCandidateInRange {
            note,
            min_note,
            max_note,
            direction: SnapDirection::NearestPreferDown,
        });
    };

    let current_idx_i64 = match i64::try_from(current_idx) {
        Ok(value) => value,
        Err(_) => 0,
    };
    let target_idx = current_idx_i64.saturating_add(i64::from(degree_steps));
    let last_idx = scale_notes.len().saturating_sub(1) as i64;
    let clamped_idx = target_idx.clamp(0, last_idx) as usize;
    Ok(scale_notes[clamped_idx])
}

pub fn pitch_class_name(pitch_class: u8) -> Result<&'static str, ScaleSnapError> {
    if pitch_class >= PITCH_CLASSES {
        return Err(ScaleSnapError::InvalidRootPitchClass {
            root_pc: pitch_class,
        });
    }
    Ok(PITCH_CLASS_NAMES[pitch_class as usize])
}

pub fn format_midi_note_name(note: u8) -> Result<String, ScaleSnapError> {
    ensure_midi_note(note)?;
    let pc = (note % PITCH_CLASSES) as usize;
    let octave = i32::from(note / PITCH_CLASSES) - 1;
    Ok(format!("{}{octave}", PITCH_CLASS_NAMES[pc]))
}

fn ensure_midi_note(note: u8) -> Result<(), ScaleSnapError> {
    if note > MIDI_NOTE_MAX {
        return Err(ScaleSnapError::InvalidMidiNote { note });
    }
    Ok(())
}

fn ensure_pitch_range(min_note: u8, max_note: u8) -> Result<(), ScaleSnapError> {
    if min_note > max_note || max_note > MIDI_NOTE_MAX {
        return Err(ScaleSnapError::InvalidPitchRange { min_note, max_note });
    }
    Ok(())
}

fn mask_contains_note(abs_mask: u16, note: u8) -> bool {
    let pc = note % PITCH_CLASSES;
    (abs_mask & (1_u16 << pc)) != 0
}

fn find_target_note(
    note: u8,
    abs_mask: u16,
    min_note: u8,
    max_note: u8,
    direction: SnapDirection,
) -> Result<u8, ScaleSnapError> {
    if mask_contains_note(abs_mask, note) {
        return Ok(note);
    }
    match direction {
        SnapDirection::Up => {
            search_up(note, abs_mask, max_note).ok_or(ScaleSnapError::NoCandidateInRange {
                note,
                min_note,
                max_note,
                direction,
            })
        }
        SnapDirection::Down => {
            search_down(note, abs_mask, min_note).ok_or(ScaleSnapError::NoCandidateInRange {
                note,
                min_note,
                max_note,
                direction,
            })
        }
        SnapDirection::NearestPreferDown | SnapDirection::NearestPreferUp => {
            let down = search_down(note, abs_mask, min_note);
            let up = search_up(note, abs_mask, max_note);
            match (down, up) {
                (Some(d), Some(u)) => {
                    let dist_down = note - d;
                    let dist_up = u - note;
                    if dist_down < dist_up {
                        Ok(d)
                    } else if dist_up < dist_down {
                        Ok(u)
                    } else if direction == SnapDirection::NearestPreferUp {
                        Ok(u)
                    } else {
                        Ok(d)
                    }
                }
                (Some(d), None) => Ok(d),
                (None, Some(u)) => Ok(u),
                (None, None) => Err(ScaleSnapError::NoCandidateInRange {
                    note,
                    min_note,
                    max_note,
                    direction,
                }),
            }
        }
    }
}

fn search_up(start: u8, abs_mask: u16, max_note: u8) -> Option<u8> {
    let mut candidate = start;
    while candidate < max_note {
        candidate += 1;
        if mask_contains_note(abs_mask, candidate) {
            return Some(candidate);
        }
    }
    None
}

fn search_down(start: u8, abs_mask: u16, min_note: u8) -> Option<u8> {
    let mut candidate = start;
    while candidate > min_note {
        candidate -= 1;
        if mask_contains_note(abs_mask, candidate) {
            return Some(candidate);
        }
    }
    None
}

fn round_div_i32(numerator: i32, denominator: i32) -> i32 {
    if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    }
}

#[cfg(test)]
mod tests;
