use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIDI_MIN_NOTE: u8 = 0;
const MIDI_MAX_NOTE: u8 = 127;
const SEMITONES_PER_OCTAVE: u8 = 12;
const PITCH_CLASS_MASK: u16 = 0x0FFF;
const ROOT_BIT: u16 = 0x0001;
const MAX_STRENGTH_PERMILLE: u16 = 1000;
const MIDI_NOTE_COUNT: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScaleQuantizeError {
    InvalidRootPitchClass { value: u8 },
    InvalidMidiNote { value: u8 },
    EmptyScaleMask,
    InvalidStrengthPermille { value: u16 },
    InvalidRangeBounds { low: u8, high: u8 },
    NoPitchInRange { low: u8, high: u8 },
}

impl fmt::Display for ScaleQuantizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRootPitchClass { value } => {
                write!(f, "根音音级超出有效范围（0..=11）：{value}")
            }
            Self::InvalidMidiNote { value } => {
                write!(f, "MIDI 音符编号超出有效范围（0..=127）：{value}")
            }
            Self::EmptyScaleMask => write!(f, "音阶掩码不能为空，至少需包含一个调内音级"),
            Self::InvalidStrengthPermille { value } => {
                write!(f, "吸附强度超出有效范围（0..=1000）：{value}")
            }
            Self::InvalidRangeBounds { low, high } => {
                write!(f, "音域边界无效：下界 {low} 大于上界 {high}")
            }
            Self::NoPitchInRange { low, high } => {
                write!(f, "指定音域 [{low}, {high}] 内不存在调内音符")
            }
        }
    }
}

impl Error for ScaleQuantizeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScalePreset {
    Chromatic,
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
}

impl ScalePreset {
    pub fn mask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::WholeTone => 0b0101_0101_0101,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Chromatic => "半音阶",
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
            Self::WholeTone => "全音阶",
        }
    }

    pub fn note_count(self) -> u8 {
        self.mask().count_ones() as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapDirection {
    NearestDownTie,
    NearestUpTie,
    Up,
    Down,
    ClosestToRoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfRangePolicy {
    ClampToRange,
    FoldOctave,
    KeepOriginal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleSpec {
    root_pc: u8,
    interval_mask: u16,
}

impl ScaleSpec {
    pub fn new(root_pc: u8, interval_mask: u16) -> Result<Self, ScaleQuantizeError> {
        if root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ScaleQuantizeError::InvalidRootPitchClass { value: root_pc });
        }
        let cleaned = interval_mask & PITCH_CLASS_MASK;
        if cleaned == 0 {
            return Err(ScaleQuantizeError::EmptyScaleMask);
        }
        Ok(Self {
            root_pc,
            interval_mask: cleaned | ROOT_BIT,
        })
    }

    pub fn from_preset(root_pc: u8, preset: ScalePreset) -> Result<Self, ScaleQuantizeError> {
        Self::new(root_pc, preset.mask())
    }

    pub fn root_pc(&self) -> u8 {
        self.root_pc
    }

    pub fn interval_mask(&self) -> u16 {
        self.interval_mask
    }

    pub fn absolute_mask(&self) -> u16 {
        let mut out = 0u16;
        for step in 0..SEMITONES_PER_OCTAVE {
            if (self.interval_mask & (1u16 << step)) != 0 {
                let pc = (self.root_pc + step) % SEMITONES_PER_OCTAVE;
                out |= 1u16 << pc;
            }
        }
        out
    }

    pub fn contains_pitch_class(&self, pitch_class: u8) -> Result<bool, ScaleQuantizeError> {
        if pitch_class >= SEMITONES_PER_OCTAVE {
            return Err(ScaleQuantizeError::InvalidRootPitchClass { value: pitch_class });
        }
        let rel = (pitch_class + SEMITONES_PER_OCTAVE - self.root_pc) % SEMITONES_PER_OCTAVE;
        Ok((self.interval_mask & (1u16 << rel)) != 0)
    }

    pub fn contains_note(&self, note: u8) -> Result<bool, ScaleQuantizeError> {
        validate_midi_note(note)?;
        self.contains_pitch_class(note % SEMITONES_PER_OCTAVE)
    }

    pub fn degree_of_note(&self, note: u8) -> Result<Option<u8>, ScaleQuantizeError> {
        validate_midi_note(note)?;
        let pc = note % SEMITONES_PER_OCTAVE;
        let rel = (pc + SEMITONES_PER_OCTAVE - self.root_pc) % SEMITONES_PER_OCTAVE;
        if (self.interval_mask & (1u16 << rel)) == 0 {
            return Ok(None);
        }
        let below_mask = (1u16 << rel).saturating_sub(1);
        let degree = (self.interval_mask & below_mask).count_ones() as u8;
        Ok(Some(degree))
    }

    pub fn pitch_classes(&self) -> Vec<u8> {
        let abs = self.absolute_mask();
        let mut out = Vec::with_capacity(abs.count_ones() as usize);
        for pc in 0..SEMITONES_PER_OCTAVE {
            if (abs & (1u16 << pc)) != 0 {
                out.push(pc);
            }
        }
        out
    }

    pub fn note_count(&self) -> u8 {
        self.interval_mask.count_ones() as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapOptions {
    pub direction: SnapDirection,
    pub strength_permille: u16,
    pub range_low: u8,
    pub range_high: u8,
    pub out_of_range: OutOfRangePolicy,
    pub preserve_if_in_scale: bool,
}

impl SnapOptions {
    pub fn default_nearest() -> Self {
        Self {
            direction: SnapDirection::NearestDownTie,
            strength_permille: MAX_STRENGTH_PERMILLE,
            range_low: MIDI_MIN_NOTE,
            range_high: MIDI_MAX_NOTE,
            out_of_range: OutOfRangePolicy::ClampToRange,
            preserve_if_in_scale: true,
        }
    }

    pub fn new(
        direction: SnapDirection,
        strength_permille: u16,
        range_low: u8,
        range_high: u8,
        out_of_range: OutOfRangePolicy,
        preserve_if_in_scale: bool,
    ) -> Result<Self, ScaleQuantizeError> {
        let opts = Self {
            direction,
            strength_permille,
            range_low,
            range_high,
            out_of_range,
            preserve_if_in_scale,
        };
        opts.validate()?;
        Ok(opts)
    }

    pub fn validate(&self) -> Result<(), ScaleQuantizeError> {
        validate_midi_note(self.range_low)?;
        validate_midi_note(self.range_high)?;
        if self.range_low > self.range_high {
            return Err(ScaleQuantizeError::InvalidRangeBounds {
                low: self.range_low,
                high: self.range_high,
            });
        }
        if self.strength_permille > MAX_STRENGTH_PERMILLE {
            return Err(ScaleQuantizeError::InvalidStrengthPermille {
                value: self.strength_permille,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapResult {
    pub original: u8,
    pub mapped: u8,
    pub semitone_delta: i16,
    pub was_in_scale: bool,
    pub was_clamped: bool,
    pub target_degree: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchSnapSummary {
    pub total_notes: usize,
    pub already_in_scale: usize,
    pub adjusted_notes: usize,
    pub clamped_notes: usize,
    pub total_abs_delta: u32,
    pub max_abs_delta: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScaleQuantizeReport {
    pub results: Vec<SnapResult>,
    pub summary: BatchSnapSummary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizeLut {
    table: [u8; MIDI_NOTE_COUNT],
}

impl QuantizeLut {
    pub fn compile(scale: &ScaleSpec, options: &SnapOptions) -> Result<Self, ScaleQuantizeError> {
        options.validate()?;
        let mut table = [0u8; MIDI_NOTE_COUNT];
        for (idx, slot) in table.iter_mut().enumerate() {
            let res = snap_note(scale, idx as u8, options)?;
            *slot = res.mapped;
        }
        Ok(Self { table })
    }

    pub fn map_note(&self, note: u8) -> Result<u8, ScaleQuantizeError> {
        validate_midi_note(note)?;
        Ok(self.table[usize::from(note)])
    }

    pub fn table(&self) -> &[u8; MIDI_NOTE_COUNT] {
        &self.table
    }
}

fn validate_midi_note(note: u8) -> Result<(), ScaleQuantizeError> {
    if note > MIDI_MAX_NOTE {
        return Err(ScaleQuantizeError::InvalidMidiNote { value: note });
    }
    Ok(())
}

fn is_in_scale_unchecked(scale: &ScaleSpec, note: u8) -> bool {
    let pc = note % SEMITONES_PER_OCTAVE;
    let rel = (pc + SEMITONES_PER_OCTAVE - scale.root_pc) % SEMITONES_PER_OCTAVE;
    (scale.interval_mask & (1u16 << rel)) != 0
}

fn circular_root_distance(root_pc: u8, note: u8) -> u8 {
    let pc = note % SEMITONES_PER_OCTAVE;
    let up = (pc + SEMITONES_PER_OCTAVE - root_pc) % SEMITONES_PER_OCTAVE;
    let down = (root_pc + SEMITONES_PER_OCTAVE - pc) % SEMITONES_PER_OCTAVE;
    up.min(down)
}

fn fold_note_into_range(note: u8, low: u8, high: u8) -> u8 {
    let mut cur = i16::from(note);
    let lo = i16::from(low);
    let hi = i16::from(high);
    let span = i16::from(SEMITONES_PER_OCTAVE);
    while cur < lo {
        cur += span;
    }
    while cur > hi {
        cur -= span;
    }
    if cur < lo {
        low
    } else if cur > hi {
        high
    } else {
        cur as u8
    }
}

fn find_nearest_in_bounds(
    scale: &ScaleSpec,
    anchor: u8,
    low: u8,
    high: u8,
    direction: SnapDirection,
) -> Result<u8, ScaleQuantizeError> {
    if is_in_scale_unchecked(scale, anchor) && anchor >= low && anchor <= high {
        return Ok(anchor);
    }
    let mut best_down: Option<u8> = None;
    let mut cur_down = anchor.min(high);
    if cur_down >= low {
        loop {
            if is_in_scale_unchecked(scale, cur_down) {
                best_down = Some(cur_down);
                break;
            }
            if cur_down == low {
                break;
            }
            cur_down -= 1;
        }
    }
    let mut best_up: Option<u8> = None;
    let mut cur_up = anchor.max(low);
    if cur_up <= high {
        loop {
            if is_in_scale_unchecked(scale, cur_up) {
                best_up = Some(cur_up);
                break;
            }
            if cur_up == high {
                break;
            }
            cur_up += 1;
        }
    }
    let chosen = match (direction, best_down, best_up) {
        (SnapDirection::Down, Some(d), _) => Some(d),
        (SnapDirection::Down, None, Some(u)) => Some(u),
        (SnapDirection::Up, _, Some(u)) => Some(u),
        (SnapDirection::Up, Some(d), None) => Some(d),
        (_, Some(d), None) => Some(d),
        (_, None, Some(u)) => Some(u),
        (SnapDirection::NearestDownTie, Some(d), Some(u)) => {
            let dd = anchor.abs_diff(d);
            let du = anchor.abs_diff(u);
            if dd <= du { Some(d) } else { Some(u) }
        }
        (SnapDirection::NearestUpTie, Some(d), Some(u)) => {
            let dd = anchor.abs_diff(d);
            let du = anchor.abs_diff(u);
            if du <= dd { Some(u) } else { Some(d) }
        }
        (SnapDirection::ClosestToRoot, Some(d), Some(u)) => {
            let dd = anchor.abs_diff(d);
            let du = anchor.abs_diff(u);
            if dd < du {
                Some(d)
            } else if du < dd {
                Some(u)
            } else {
                let rd = circular_root_distance(scale.root_pc, d);
                let ru = circular_root_distance(scale.root_pc, u);
                if rd <= ru { Some(d) } else { Some(u) }
            }
        }
        (_, None, None) => None,
    };
    chosen.ok_or(ScaleQuantizeError::NoPitchInRange { low, high })
}

fn apply_strength(original: u8, target: u8, strength_permille: u16) -> u8 {
    if strength_permille == 0 {
        return original;
    }
    if strength_permille >= MAX_STRENGTH_PERMILLE || original == target {
        return target;
    }
    let delta = i32::from(target) - i32::from(original);
    let numerator = delta * i32::from(strength_permille);
    let denom = i32::from(MAX_STRENGTH_PERMILLE);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    (i32::from(original) + rounded).clamp(i32::from(MIDI_MIN_NOTE), i32::from(MIDI_MAX_NOTE)) as u8
}

pub fn nearest_in_scale_note(
    scale: &ScaleSpec,
    note: u8,
    direction: SnapDirection,
) -> Result<u8, ScaleQuantizeError> {
    validate_midi_note(note)?;
    find_nearest_in_bounds(scale, note, MIDI_MIN_NOTE, MIDI_MAX_NOTE, direction)
}

pub fn snap_note(
    scale: &ScaleSpec,
    note: u8,
    options: &SnapOptions,
) -> Result<SnapResult, ScaleQuantizeError> {
    validate_midi_note(note)?;
    options.validate()?;
    let was_in_scale = is_in_scale_unchecked(scale, note);
    let out_of_range = note < options.range_low || note > options.range_high;
    if out_of_range && options.out_of_range == OutOfRangePolicy::KeepOriginal {
        let target_degree = scale.degree_of_note(note)?;
        return Ok(SnapResult {
            original: note,
            mapped: note,
            semitone_delta: 0,
            was_in_scale,
            was_clamped: false,
            target_degree,
        });
    }
    let (anchor, was_clamped) = if out_of_range {
        match options.out_of_range {
            OutOfRangePolicy::ClampToRange => {
                (note.clamp(options.range_low, options.range_high), true)
            }
            OutOfRangePolicy::FoldOctave => (
                fold_note_into_range(note, options.range_low, options.range_high),
                true,
            ),
            OutOfRangePolicy::KeepOriginal => (note, false),
        }
    } else {
        (note, false)
    };
    let target = if was_in_scale && !was_clamped && options.preserve_if_in_scale {
        anchor
    } else {
        find_nearest_in_bounds(
            scale,
            anchor,
            options.range_low,
            options.range_high,
            options.direction,
        )?
    };
    let mapped = apply_strength(note, target, options.strength_permille);
    let semitone_delta = i16::from(mapped) - i16::from(note);
    let target_degree = scale.degree_of_note(mapped)?;
    Ok(SnapResult {
        original: note,
        mapped,
        semitone_delta,
        was_in_scale,
        was_clamped,
        target_degree,
    })
}

pub fn snap_notes(
    scale: &ScaleSpec,
    notes: &[u8],
    options: &SnapOptions,
) -> Result<ScaleQuantizeReport, ScaleQuantizeError> {
    options.validate()?;
    let mut results = Vec::with_capacity(notes.len());
    let mut already_in_scale = 0usize;
    let mut adjusted_notes = 0usize;
    let mut clamped_notes = 0usize;
    let mut total_abs_delta = 0u32;
    let mut max_abs_delta = 0u8;
    for &note in notes {
        let res = snap_note(scale, note, options)?;
        if res.was_in_scale {
            already_in_scale += 1;
        }
        if res.mapped != res.original {
            adjusted_notes += 1;
        }
        if res.was_clamped {
            clamped_notes += 1;
        }
        let abs_delta = res.semitone_delta.unsigned_abs() as u8;
        total_abs_delta = total_abs_delta.saturating_add(u32::from(abs_delta));
        if abs_delta > max_abs_delta {
            max_abs_delta = abs_delta;
        }
        results.push(res);
    }
    Ok(ScaleQuantizeReport {
        results,
        summary: BatchSnapSummary {
            total_notes: notes.len(),
            already_in_scale,
            adjusted_notes,
            clamped_notes,
            total_abs_delta,
            max_abs_delta,
        },
    })
}

pub fn collect_in_scale_notes(
    scale: &ScaleSpec,
    low: u8,
    high: u8,
) -> Result<Vec<u8>, ScaleQuantizeError> {
    validate_midi_note(low)?;
    validate_midi_note(high)?;
    if low > high {
        return Err(ScaleQuantizeError::InvalidRangeBounds { low, high });
    }
    let mut out = Vec::new();
    for note in low..=high {
        if is_in_scale_unchecked(scale, note) {
            out.push(note);
        }
    }
    Ok(out)
}

pub fn scale_degree_shift(
    scale: &ScaleSpec,
    note: u8,
    steps: i16,
) -> Result<u8, ScaleQuantizeError> {
    validate_midi_note(note)?;
    let pool = collect_in_scale_notes(scale, MIDI_MIN_NOTE, MIDI_MAX_NOTE)?;
    if pool.is_empty() {
        return Err(ScaleQuantizeError::NoPitchInRange {
            low: MIDI_MIN_NOTE,
            high: MIDI_MAX_NOTE,
        });
    }
    let anchor = find_nearest_in_bounds(
        scale,
        note,
        MIDI_MIN_NOTE,
        MIDI_MAX_NOTE,
        SnapDirection::NearestDownTie,
    )?;
    let idx = match pool.iter().position(|&n| n == anchor) {
        Some(i) => i as isize,
        None => 0,
    };
    let target_idx = (idx + isize::from(steps)).clamp(0, (pool.len() - 1) as isize) as usize;
    Ok(pool[target_idx])
}

pub fn compute_scale_histogram(
    scale: &ScaleSpec,
    notes: &[u8],
) -> Result<BTreeMap<u8, usize>, ScaleQuantizeError> {
    let mut map: BTreeMap<u8, usize> = BTreeMap::new();
    for &note in notes {
        validate_midi_note(note)?;
        if let Some(degree) = scale.degree_of_note(note)? {
            *map.entry(degree).or_insert(0) += 1;
        }
    }
    Ok(map)
}

pub fn in_scale_ratio_permille(scale: &ScaleSpec, notes: &[u8]) -> Result<u16, ScaleQuantizeError> {
    if notes.is_empty() {
        return Ok(MAX_STRENGTH_PERMILLE);
    }
    let mut hits = 0u64;
    for &note in notes {
        if scale.contains_note(note)? {
            hits += 1;
        }
    }
    let total = notes.len() as u64;
    let ratio = (hits * u64::from(MAX_STRENGTH_PERMILLE) + total / 2) / total;
    Ok(ratio as u16)
}

#[cfg(test)]
mod tests;
