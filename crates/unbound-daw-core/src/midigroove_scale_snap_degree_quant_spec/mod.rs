use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_MIN: i16 = 0;
const MIDI_MAX: i16 = 127;
const OCTAVE_SEMITONES: i16 = 12;
const FULL_PITCH_CLASS_MASK: u16 = 0x0FFF;
const DEFAULT_MAX_DISPLACEMENT: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleQuantError {
    InvalidRootPitchClass { actual: u8 },
    EmptyScaleMask,
    MaskBitsOutOfRange { mask: u16 },
    InvalidFoldWindow { low: u8, high: u8 },
    MidiOutOfRange { raw_note: i16 },
    DisplacementExceeded { delta: u8, limit: u8 },
    InvalidCustomMode,
    DegreeOverflow { degree: i32, base_octave: i8 },
}

impl fmt::Display for ScaleQuantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidRootPitchClass { actual } => {
                write!(f, "根音音级超出 0..=11 范围，当前值为 {actual}")
            }
            Self::EmptyScaleMask => {
                write!(f, "音阶掩码不能为空，至少需要包含一个有效音级")
            }
            Self::MaskBitsOutOfRange { mask } => {
                write!(f, "音阶掩码包含超出 12 位的高位标志：{mask:#06x}")
            }
            Self::InvalidFoldWindow { low, high } => {
                write!(
                    f,
                    "八度折叠窗口非法：下界 {low} 必须不大于上界 {high} 且均位于 0..=127"
                )
            }
            Self::MidiOutOfRange { raw_note } => {
                write!(f, "MIDI 音符超出 0..=127 合法边界：{raw_note}")
            }
            Self::DisplacementExceeded { delta, limit } => {
                write!(f, "音阶吸附位移 {delta} 半音超过配置上限 {limit} 半音")
            }
            Self::InvalidCustomMode => {
                write!(f, "自定义音阶模式必须显式提供 12 位非空掩码")
            }
            Self::DegreeOverflow {
                degree,
                base_octave,
            } => {
                write!(f, "音级索引 {degree} 与基准八度 {base_octave} 计算结果溢出")
            }
        }
    }
}

impl std::error::Error for ScaleQuantError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    WholeTone,
    Chromatic,
    Custom,
}

impl ScaleMode {
    pub fn relative_mask(self) -> Option<u16> {
        match self {
            Self::Major => Some(0b1010_1011_0101),
            Self::NaturalMinor => Some(0b0101_1010_1101),
            Self::HarmonicMinor => Some(0b1001_1010_1101),
            Self::MelodicMinor => Some(0b1010_1010_1101),
            Self::Dorian => Some(0b0110_1010_1101),
            Self::Phrygian => Some(0b0101_1010_1011),
            Self::Lydian => Some(0b1010_1101_0101),
            Self::Mixolydian => Some(0b0110_1011_0101),
            Self::Locrian => Some(0b0101_0110_1011),
            Self::PentatonicMajor => Some(0b0010_1001_0101),
            Self::PentatonicMinor => Some(0b0100_1010_1001),
            Self::Blues => Some(0b0100_1110_1001),
            Self::WholeTone => Some(0b0101_0101_0101),
            Self::Chromatic => Some(FULL_PITCH_CLASS_MASK),
            Self::Custom => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声",
            Self::PentatonicMinor => "小调五声",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::Chromatic => "半音音阶",
            Self::Custom => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    NearestDown,
    NearestUp,
    Floor,
    Ceil,
    FoldInScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieBreakPolicy {
    PreferLower,
    PreferUpper,
    PreserveDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctaveFoldPolicy {
    ClampMidiRange,
    FoldIntoWindow { low: u8, high: u8 },
    RejectOutOfRange,
}

impl OctaveFoldPolicy {
    pub fn validate(self) -> Result<(), ScaleQuantError> {
        if let Self::FoldIntoWindow { low, high } = self
            && (low > high || high > MIDI_MAX as u8)
        {
            return Err(ScaleQuantError::InvalidFoldWindow { low, high });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSpec {
    root_pc: u8,
    mode: ScaleMode,
    mask: u16,
}

impl ScaleSpec {
    pub fn new(
        root_pc: u8,
        mode: ScaleMode,
        custom_mask: Option<u16>,
    ) -> Result<Self, ScaleQuantError> {
        if root_pc >= OCTAVE_SEMITONES as u8 {
            return Err(ScaleQuantError::InvalidRootPitchClass { actual: root_pc });
        }
        let raw_mask = match mode {
            ScaleMode::Custom => {
                let Some(mask) = custom_mask else {
                    return Err(ScaleQuantError::InvalidCustomMode);
                };
                mask
            }
            _ => match custom_mask {
                Some(mask) => mask,
                None => mode
                    .relative_mask()
                    .ok_or(ScaleQuantError::InvalidCustomMode)?,
            },
        };
        if raw_mask == 0 {
            return Err(ScaleQuantError::EmptyScaleMask);
        }
        if (raw_mask & !FULL_PITCH_CLASS_MASK) != 0 {
            return Err(ScaleQuantError::MaskBitsOutOfRange { mask: raw_mask });
        }
        let rotated = rotate_mask_left(raw_mask, root_pc);
        Ok(Self {
            root_pc,
            mode,
            mask: rotated,
        })
    }

    pub fn from_pitch_classes(
        root_pc: u8,
        pitch_classes: &BTreeSet<u8>,
    ) -> Result<Self, ScaleQuantError> {
        if root_pc >= OCTAVE_SEMITONES as u8 {
            return Err(ScaleQuantError::InvalidRootPitchClass { actual: root_pc });
        }
        if pitch_classes.is_empty() {
            return Err(ScaleQuantError::EmptyScaleMask);
        }
        let mut abs_mask: u16 = 0;
        for &pc in pitch_classes {
            if pc >= OCTAVE_SEMITONES as u8 {
                return Err(ScaleQuantError::InvalidRootPitchClass { actual: pc });
            }
            abs_mask |= 1_u16 << pc;
        }
        Ok(Self {
            root_pc,
            mode: ScaleMode::Custom,
            mask: abs_mask,
        })
    }

    pub fn root_pc(self) -> u8 {
        self.root_pc
    }

    pub fn mode(self) -> ScaleMode {
        self.mode
    }

    pub fn absolute_mask(self) -> u16 {
        self.mask
    }

    pub fn is_pitch_class_in_scale(self, pc: u8) -> bool {
        let norm = pc % (OCTAVE_SEMITONES as u8);
        (self.mask & (1_u16 << norm)) != 0
    }

    pub fn is_midi_note_in_scale(self, midi_note: u8) -> bool {
        self.is_pitch_class_in_scale(midi_note)
    }

    pub fn degree_count(self) -> u8 {
        self.mask.count_ones() as u8
    }

    pub fn degree_pitch_classes(self) -> BTreeMap<u8, u8> {
        let mut table = BTreeMap::new();
        let mut degree_idx: u8 = 0;
        for offset in 0..(OCTAVE_SEMITONES as u8) {
            let abs_pc = (self.root_pc + offset) % (OCTAVE_SEMITONES as u8);
            if self.is_pitch_class_in_scale(abs_pc) {
                table.insert(degree_idx, abs_pc);
                degree_idx = degree_idx.saturating_add(1);
            }
        }
        table
    }

    pub fn degree_of_pitch_class(self, pc: u8) -> Option<u8> {
        let target = pc % (OCTAVE_SEMITONES as u8);
        if !self.is_pitch_class_in_scale(target) {
            return None;
        }
        let mut degree_idx: u8 = 0;
        for offset in 0..(OCTAVE_SEMITONES as u8) {
            let abs_pc = (self.root_pc + offset) % (OCTAVE_SEMITONES as u8);
            if abs_pc == target {
                return Some(degree_idx);
            }
            if self.is_pitch_class_in_scale(abs_pc) {
                degree_idx = degree_idx.saturating_add(1);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapConfig {
    pub scale: ScaleSpec,
    pub direction: SnapDirection,
    pub tie_break: TieBreakPolicy,
    pub octave_fold: OctaveFoldPolicy,
    pub max_displacement_semitones: u8,
}

impl ScaleSnapConfig {
    pub fn with_defaults(scale: ScaleSpec) -> Self {
        Self {
            scale,
            direction: SnapDirection::NearestDown,
            tie_break: TieBreakPolicy::PreferLower,
            octave_fold: OctaveFoldPolicy::ClampMidiRange,
            max_displacement_semitones: DEFAULT_MAX_DISPLACEMENT,
        }
    }

    pub fn validate(self) -> Result<(), ScaleQuantError> {
        if self.scale.root_pc >= OCTAVE_SEMITONES as u8 {
            return Err(ScaleQuantError::InvalidRootPitchClass {
                actual: self.scale.root_pc,
            });
        }
        if self.scale.mask == 0 {
            return Err(ScaleQuantError::EmptyScaleMask);
        }
        if (self.scale.mask & !FULL_PITCH_CLASS_MASK) != 0 {
            return Err(ScaleQuantError::MaskBitsOutOfRange {
                mask: self.scale.mask,
            });
        }
        self.octave_fold.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedNoteResult {
    pub input_note: i16,
    pub output_note: u8,
    pub degree_index: u8,
    pub octave: i8,
    pub delta_semitones: i16,
    pub folded: bool,
    pub was_in_scale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleSnapBatchReport {
    pub results: Vec<QuantizedNoteResult>,
    pub moved_count: usize,
    pub folded_count: usize,
    pub max_abs_delta: u8,
    pub degree_histogram: BTreeMap<u8, usize>,
    pub present_pitch_classes: BTreeSet<u8>,
}

fn rotate_mask_left(mask: u16, shift: u8) -> u16 {
    let s = (shift % (OCTAVE_SEMITONES as u8)) as u32;
    let masked = mask & FULL_PITCH_CLASS_MASK;
    ((masked << s) | (masked >> (12 - s))) & FULL_PITCH_CLASS_MASK
}

fn pitch_class_i16(note: i16) -> u8 {
    note.rem_euclid(OCTAVE_SEMITONES) as u8
}

fn midi_octave_i16(note: i16) -> i8 {
    (note.div_euclid(OCTAVE_SEMITONES) - 1) as i8
}

pub fn fold_midi_note(
    raw_note: i16,
    policy: OctaveFoldPolicy,
) -> Result<(u8, bool), ScaleQuantError> {
    policy.validate()?;
    match policy {
        OctaveFoldPolicy::ClampMidiRange => {
            let clamped = raw_note.clamp(MIDI_MIN, MIDI_MAX);
            Ok((clamped as u8, clamped != raw_note))
        }
        OctaveFoldPolicy::RejectOutOfRange => {
            if !(MIDI_MIN..=MIDI_MAX).contains(&raw_note) {
                return Err(ScaleQuantError::MidiOutOfRange { raw_note });
            }
            Ok((raw_note as u8, false))
        }
        OctaveFoldPolicy::FoldIntoWindow { low, high } => {
            let lo = i16::from(low);
            let hi = i16::from(high);
            let mut val = raw_note;
            let mut folded = false;
            while val < lo {
                if val + OCTAVE_SEMITONES <= hi {
                    val += OCTAVE_SEMITONES;
                    folded = true;
                } else {
                    val = lo;
                    folded = true;
                    break;
                }
            }
            while val > hi {
                if val - OCTAVE_SEMITONES >= lo {
                    val -= OCTAVE_SEMITONES;
                    folded = true;
                } else {
                    val = hi;
                    folded = true;
                    break;
                }
            }
            Ok((val.clamp(MIDI_MIN, MIDI_MAX) as u8, folded))
        }
    }
}

fn find_nearest_in_scale_lower(note: i16, scale: ScaleSpec) -> Option<i16> {
    for step in 0..OCTAVE_SEMITONES {
        let candidate = note - step;
        if scale.is_pitch_class_in_scale(pitch_class_i16(candidate)) {
            return Some(candidate);
        }
    }
    None
}

fn find_nearest_in_scale_upper(note: i16, scale: ScaleSpec) -> Option<i16> {
    for step in 0..OCTAVE_SEMITONES {
        let candidate = note + step;
        if scale.is_pitch_class_in_scale(pitch_class_i16(candidate)) {
            return Some(candidate);
        }
    }
    None
}

fn choose_snapped_note(
    note: i16,
    scale: ScaleSpec,
    direction: SnapDirection,
    tie_break: TieBreakPolicy,
) -> Result<i16, ScaleQuantError> {
    let lower = find_nearest_in_scale_lower(note, scale).ok_or(ScaleQuantError::EmptyScaleMask)?;
    let upper = find_nearest_in_scale_upper(note, scale).ok_or(ScaleQuantError::EmptyScaleMask)?;
    let down_dist = (note - lower).abs();
    let up_dist = (upper - note).abs();

    let picked = match direction {
        SnapDirection::Floor => lower,
        SnapDirection::Ceil => upper,
        SnapDirection::NearestDown => {
            if down_dist < up_dist {
                lower
            } else if up_dist < down_dist {
                upper
            } else {
                match tie_break {
                    TieBreakPolicy::PreferUpper => upper,
                    TieBreakPolicy::PreferLower | TieBreakPolicy::PreserveDirection => lower,
                }
            }
        }
        SnapDirection::NearestUp => {
            if up_dist < down_dist {
                upper
            } else if down_dist < up_dist {
                lower
            } else {
                match tie_break {
                    TieBreakPolicy::PreferLower => lower,
                    TieBreakPolicy::PreferUpper | TieBreakPolicy::PreserveDirection => upper,
                }
            }
        }
        SnapDirection::FoldInScale => {
            let pc = pitch_class_i16(note);
            if scale.is_pitch_class_in_scale(pc) {
                note
            } else {
                match tie_break {
                    TieBreakPolicy::PreferUpper => upper,
                    TieBreakPolicy::PreferLower | TieBreakPolicy::PreserveDirection => lower,
                }
            }
        }
    };
    Ok(picked)
}

fn ensure_within_midi_with_scale(
    snapped: i16,
    scale: ScaleSpec,
    policy: OctaveFoldPolicy,
) -> Result<(u8, bool), ScaleQuantError> {
    let (folded_note, folded) = fold_midi_note(snapped, policy)?;
    if scale.is_midi_note_in_scale(folded_note) {
        return Ok((folded_note, folded));
    }
    let candidate = i16::from(folded_note);
    let lower =
        find_nearest_in_scale_lower(candidate, scale).ok_or(ScaleQuantError::EmptyScaleMask)?;
    let upper =
        find_nearest_in_scale_upper(candidate, scale).ok_or(ScaleQuantError::EmptyScaleMask)?;
    let (lo_bound, hi_bound) = match policy {
        OctaveFoldPolicy::FoldIntoWindow { low, high } => (i16::from(low), i16::from(high)),
        OctaveFoldPolicy::ClampMidiRange | OctaveFoldPolicy::RejectOutOfRange => {
            (MIDI_MIN, MIDI_MAX)
        }
    };
    let lower_ok = lower >= lo_bound && lower <= hi_bound;
    let upper_ok = upper >= lo_bound && upper <= hi_bound;
    if lower_ok && upper_ok {
        let down_dist = (candidate - lower).abs();
        let up_dist = (upper - candidate).abs();
        if up_dist < down_dist {
            Ok((upper as u8, true))
        } else {
            Ok((lower as u8, true))
        }
    } else if lower_ok {
        Ok((lower as u8, true))
    } else if upper_ok {
        Ok((upper as u8, true))
    } else {
        Err(ScaleQuantError::MidiOutOfRange {
            raw_note: candidate,
        })
    }
}

pub fn snap_note(
    raw_note: i16,
    config: ScaleSnapConfig,
) -> Result<QuantizedNoteResult, ScaleQuantError> {
    config.validate()?;
    let (prepared, pre_folded) = fold_midi_note(raw_note, config.octave_fold)?;
    let was_in_scale = config.scale.is_midi_note_in_scale(prepared);
    let snapped = if was_in_scale {
        i16::from(prepared)
    } else {
        choose_snapped_note(
            i16::from(prepared),
            config.scale,
            config.direction,
            config.tie_break,
        )?
    };
    let (output_note, post_folded) =
        ensure_within_midi_with_scale(snapped, config.scale, config.octave_fold)?;
    let delta_semitones = i16::from(output_note) - i16::from(prepared);
    let abs_delta = delta_semitones.unsigned_abs() as u8;
    if abs_delta > config.max_displacement_semitones {
        return Err(ScaleQuantError::DisplacementExceeded {
            delta: abs_delta,
            limit: config.max_displacement_semitones,
        });
    }
    let degree_index = config
        .scale
        .degree_of_pitch_class(output_note)
        .ok_or(ScaleQuantError::EmptyScaleMask)?;
    Ok(QuantizedNoteResult {
        input_note: raw_note,
        output_note,
        degree_index,
        octave: midi_octave_i16(i16::from(output_note)),
        delta_semitones,
        folded: pre_folded || post_folded,
        was_in_scale,
    })
}

pub fn snap_notes_batch(
    raw_notes: &[i16],
    config: ScaleSnapConfig,
) -> Result<ScaleSnapBatchReport, ScaleQuantError> {
    config.validate()?;
    let mut results = Vec::with_capacity(raw_notes.len());
    let mut moved_count: usize = 0;
    let mut folded_count: usize = 0;
    let mut max_abs_delta: u8 = 0;
    let mut degree_histogram = BTreeMap::new();
    let mut present_pitch_classes = BTreeSet::new();

    for &raw in raw_notes {
        let item = snap_note(raw, config)?;
        if item.delta_semitones != 0 {
            moved_count += 1;
        }
        if item.folded {
            folded_count += 1;
        }
        let abs_delta = item.delta_semitones.unsigned_abs() as u8;
        if abs_delta > max_abs_delta {
            max_abs_delta = abs_delta;
        }
        let count = degree_histogram.entry(item.degree_index).or_insert(0);
        *count += 1;
        present_pitch_classes.insert(item.output_note % (OCTAVE_SEMITONES as u8));
        results.push(item);
    }

    Ok(ScaleSnapBatchReport {
        results,
        moved_count,
        folded_count,
        max_abs_delta,
        degree_histogram,
        present_pitch_classes,
    })
}

pub fn quantize_degree_to_midi(
    scale: ScaleSpec,
    degree: i32,
    base_octave: i8,
    policy: OctaveFoldPolicy,
) -> Result<u8, ScaleQuantError> {
    policy.validate()?;
    let degree_map = scale.degree_pitch_classes();
    let count = i32::from(scale.degree_count());
    if count == 0 {
        return Err(ScaleQuantError::EmptyScaleMask);
    }
    let octave_shift = degree.div_euclid(count);
    let degree_in_octave = degree.rem_euclid(count) as u8;
    let abs_pc = degree_map
        .get(&degree_in_octave)
        .copied()
        .ok_or(ScaleQuantError::EmptyScaleMask)?;
    let offset_from_root = i32::from((abs_pc + (OCTAVE_SEMITONES as u8) - scale.root_pc) % 12);
    let total_octave = i32::from(base_octave)
        .checked_add(1)
        .and_then(|v| v.checked_add(octave_shift))
        .ok_or(ScaleQuantError::DegreeOverflow {
            degree,
            base_octave,
        })?;
    let raw_midi_i32 = total_octave
        .checked_mul(i32::from(OCTAVE_SEMITONES))
        .and_then(|v| v.checked_add(i32::from(scale.root_pc)))
        .and_then(|v| v.checked_add(offset_from_root))
        .ok_or(ScaleQuantError::DegreeOverflow {
            degree,
            base_octave,
        })?;
    let raw_midi = i16::try_from(raw_midi_i32).map_err(|_| ScaleQuantError::DegreeOverflow {
        degree,
        base_octave,
    })?;
    let (folded, _) = ensure_within_midi_with_scale(raw_midi, scale, policy)?;
    Ok(folded)
}

#[cfg(test)]
mod tests;
