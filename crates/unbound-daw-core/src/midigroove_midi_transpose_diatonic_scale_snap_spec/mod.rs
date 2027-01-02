use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransposeSnapError {
    InvalidMidiNote(i32),
    InvalidRootPitchClass(u8),
    InvalidRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidCustomScaleMask(u16),
    InvalidTransposeSemitones(i32),
    InvalidDegreeStep(i32),
    EmptyScale,
    OutOfRangeStrict {
        note: i32,
        min_note: u8,
        max_note: u8,
    },
    InvalidVelocity(u8),
    InvalidChannel(u8),
    DuplicateNoteId(u64),
    EmptyPresetName,
    PresetNotFound(String),
}

impl fmt::Display for TransposeSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote(note) => {
                write!(f, "非法的 MIDI 音高编号：{note}，有效范围为 0 至 127")
            }
            Self::InvalidRootPitchClass(pc) => {
                write!(f, "非法的根音音级：{pc}，有效范围为 0 至 11")
            }
            Self::InvalidRange { min_note, max_note } => {
                write!(
                    f,
                    "非法的音域边界：下界 {min_note}，上界 {max_note}，需满足 0 <= 下界 <= 上界 <= 127"
                )
            }
            Self::InvalidCustomScaleMask(mask) => {
                write!(
                    f,
                    "非法的自定义音阶掩码：0x{mask:04X}，有效位仅为低 12 位且至少包含一个音级"
                )
            }
            Self::InvalidTransposeSemitones(st) => {
                write!(f, "非法的半音移调偏移量：{st}，有效范围为 -127 至 127")
            }
            Self::InvalidDegreeStep(step) => {
                write!(
                    f,
                    "非法的调内音阶级数偏移量：{step}，有效范围为 -128 至 128"
                )
            }
            Self::EmptyScale => write!(f, "音阶定义为空，无法执行吸附或调内移调"),
            Self::OutOfRangeStrict {
                note,
                min_note,
                max_note,
            } => write!(
                f,
                "音高 {note} 越界，当前严格策略不允许超出音域 [{min_note}, {max_note}]"
            ),
            Self::InvalidVelocity(vel) => {
                write!(f, "非法的 MIDI 力度值：{vel}，有效范围为 0 至 127")
            }
            Self::InvalidChannel(ch) => {
                write!(f, "非法的 MIDI 通道号：{ch}，有效范围为 0 至 15")
            }
            Self::DuplicateNoteId(id) => write!(f, "音符批次存在重复标识：{id}"),
            Self::EmptyPresetName => write!(f, "音阶预设名称不能为空"),
            Self::PresetNotFound(name) => write!(f, "未找到指定的音阶预设：{name}"),
        }
    }
}

impl Error for TransposeSnapError {}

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
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    WholeTone,
    Chromatic,
    Custom(u16),
}

impl ScaleMode {
    pub fn pitch_class_mask(&self) -> Result<u16, TransposeSnapError> {
        let intervals: &[u8] = match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::WholeTone => &[0, 2, 4, 6, 8, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Custom(mask) => {
                if *mask == 0 || (*mask & !0x0FFF) != 0 {
                    return Err(TransposeSnapError::InvalidCustomScaleMask(*mask));
                }
                return Ok(*mask);
            }
        };
        let mut mask = 0u16;
        for interval in intervals {
            mask |= 1u16 << *interval;
        }
        Ok(mask)
    }

    pub fn intervals(&self) -> Result<Vec<u8>, TransposeSnapError> {
        let mask = self.pitch_class_mask()?;
        let mut out = Vec::new();
        for pc in 0u8..12 {
            if (mask & (1u16 << pc)) != 0 {
                out.push(pc);
            }
        }
        if out.is_empty() {
            return Err(TransposeSnapError::EmptyScale);
        }
        Ok(out)
    }

    pub fn degree_count(&self) -> Result<usize, TransposeSnapError> {
        Ok(self.pitch_class_mask()?.count_ones() as usize)
    }

    pub fn label_zh(&self) -> &'static str {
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
            Self::MajorPentatonic => "大调五声音阶",
            Self::MinorPentatonic => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::Chromatic => "半音阶",
            Self::Custom(_) => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    NearestUp,
    NearestDown,
    Floor,
    Ceil,
    IgnoreOutOfScale,
    FilterOutOfScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryFoldPolicy {
    Clamp,
    OctaveFold,
    OctaveFoldThenSnap,
    WrapModulo,
    Drop,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposeUnit {
    Semitones(i32),
    DiatonicDegrees(i32),
    Octaves(i32),
}

impl TransposeUnit {
    pub fn validate(&self) -> Result<(), TransposeSnapError> {
        match self {
            Self::Semitones(st) => {
                if !(-127..=127).contains(st) {
                    return Err(TransposeSnapError::InvalidTransposeSemitones(*st));
                }
            }
            Self::DiatonicDegrees(step) => {
                if !(-128..=128).contains(step) {
                    return Err(TransposeSnapError::InvalidDegreeStep(*step));
                }
            }
            Self::Octaves(oct) => {
                let st = oct.saturating_mul(12);
                if !(-127..=127).contains(&st) {
                    return Err(TransposeSnapError::InvalidTransposeSemitones(st));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchRange {
    pub min_note: u8,
    pub max_note: u8,
}

impl PitchRange {
    pub fn new(min_note: u8, max_note: u8) -> Result<Self, TransposeSnapError> {
        if min_note > max_note || max_note > 127 {
            return Err(TransposeSnapError::InvalidRange { min_note, max_note });
        }
        Ok(Self { min_note, max_note })
    }

    pub fn standard_midi() -> Self {
        Self {
            min_note: 0,
            max_note: 127,
        }
    }

    pub fn piano_88() -> Self {
        Self {
            min_note: 21,
            max_note: 108,
        }
    }

    pub fn contains(&self, note: i32) -> bool {
        note >= i32::from(self.min_note) && note <= i32::from(self.max_note)
    }

    pub fn width(&self) -> u8 {
        self.max_note
            .saturating_sub(self.min_note)
            .saturating_add(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleDefinition {
    pub root_pc: u8,
    pub mode: ScaleMode,
}

impl ScaleDefinition {
    pub fn new(root_pc: u8, mode: ScaleMode) -> Result<Self, TransposeSnapError> {
        if root_pc >= 12 {
            return Err(TransposeSnapError::InvalidRootPitchClass(root_pc));
        }
        let _ = mode.pitch_class_mask()?;
        Ok(Self { root_pc, mode })
    }

    pub fn absolute_mask(&self) -> Result<u16, TransposeSnapError> {
        let rel = self.mode.pitch_class_mask()?;
        let mut abs_mask = 0u16;
        for interval in 0u8..12 {
            if (rel & (1u16 << interval)) != 0 {
                let abs_pc = (interval + self.root_pc) % 12;
                abs_mask |= 1u16 << abs_pc;
            }
        }
        if abs_mask == 0 {
            return Err(TransposeSnapError::EmptyScale);
        }
        Ok(abs_mask)
    }

    pub fn contains_pitch_class(&self, pitch_class: u8) -> Result<bool, TransposeSnapError> {
        let mask = self.absolute_mask()?;
        let pc = pitch_class % 12;
        Ok((mask & (1u16 << pc)) != 0)
    }

    pub fn contains_note(&self, note: i32) -> Result<bool, TransposeSnapError> {
        let pc = note.rem_euclid(12) as u8;
        self.contains_pitch_class(pc)
    }

    pub fn degree_of_pitch_class(
        &self,
        pitch_class: u8,
    ) -> Result<Option<usize>, TransposeSnapError> {
        let rel = (i32::from(pitch_class % 12) - i32::from(self.root_pc)).rem_euclid(12) as u8;
        let intervals = self.mode.intervals()?;
        Ok(intervals.iter().position(|item| *item == rel))
    }

    pub fn all_notes_in_range(&self, range: PitchRange) -> Result<Vec<u8>, TransposeSnapError> {
        let mask = self.absolute_mask()?;
        let mut notes = Vec::new();
        for n in range.min_note..=range.max_note {
            let pc = n % 12;
            if (mask & (1u16 << pc)) != 0 {
                notes.push(n);
            }
        }
        Ok(notes)
    }

    pub fn step_diatonic(
        &self,
        note: i32,
        degrees: i32,
        fallback_direction: SnapDirection,
    ) -> Result<i32, TransposeSnapError> {
        if !(-128..=128).contains(&degrees) {
            return Err(TransposeSnapError::InvalidDegreeStep(degrees));
        }
        let intervals = self.mode.intervals()?;
        let count = intervals.len() as i32;
        if count == 0 {
            return Err(TransposeSnapError::EmptyScale);
        }
        let anchor = if self.contains_note(note)? {
            note
        } else {
            let dir = match fallback_direction {
                SnapDirection::IgnoreOutOfScale | SnapDirection::FilterOutOfScale => {
                    SnapDirection::NearestUp
                }
                other => other,
            };
            snap_raw_to_scale(note, *self, dir)?.unwrap_or(note)
        };
        let rel_anchor = anchor - i32::from(self.root_pc);
        let octave = rel_anchor.div_euclid(12);
        let rel_pc = rel_anchor.rem_euclid(12) as u8;
        let anchor_deg = intervals
            .iter()
            .position(|item| *item == rel_pc)
            .ok_or(TransposeSnapError::EmptyScale)? as i32;
        let target_index = octave
            .saturating_mul(count)
            .saturating_add(anchor_deg)
            .saturating_add(degrees);
        let target_oct = target_index.div_euclid(count);
        let target_deg = target_index.rem_euclid(count) as usize;
        let target_pc = i32::from(intervals[target_deg]);
        Ok(target_oct
            .saturating_mul(12)
            .saturating_add(target_pc)
            .saturating_add(i32::from(self.root_pc)))
    }

    pub fn compatibility_ratio(&self, other: &Self) -> Result<f64, TransposeSnapError> {
        let a = self.absolute_mask()?;
        let b = other.absolute_mask()?;
        let union = (a | b).count_ones();
        if union == 0 {
            return Ok(0.0);
        }
        let inter = (a & b).count_ones();
        Ok(f64::from(inter) / f64::from(union))
    }

    pub fn format_note_name(&self, note: u8) -> Result<String, TransposeSnapError> {
        if note > 127 {
            return Err(TransposeSnapError::InvalidMidiNote(i32::from(note)));
        }
        let names = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let pc = (note % 12) as usize;
        let octave = i32::from(note / 12) - 1;
        Ok(format!("{}{octave}", names[pc]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonicContext {
    pub source_scale: ScaleDefinition,
    pub target_scale: ScaleDefinition,
    pub transpose: TransposeUnit,
    pub snap_direction: SnapDirection,
    pub fold_policy: BoundaryFoldPolicy,
    pub range: PitchRange,
}

impl HarmonicContext {
    pub fn validate(&self) -> Result<(), TransposeSnapError> {
        let _ = self.source_scale.absolute_mask()?;
        let _ = self.target_scale.absolute_mask()?;
        self.transpose.validate()?;
        let _ = PitchRange::new(self.range.min_note, self.range.max_note)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub tick: u64,
    pub duration_ticks: u64,
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), TransposeSnapError> {
        if self.note > 127 {
            return Err(TransposeSnapError::InvalidMidiNote(i32::from(self.note)));
        }
        if self.velocity > 127 {
            return Err(TransposeSnapError::InvalidVelocity(self.velocity));
        }
        if self.channel > 15 {
            return Err(TransposeSnapError::InvalidChannel(self.channel));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldResult {
    pub note: Option<u8>,
    pub fold_count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformOutcome {
    pub note_id: u64,
    pub original_note: u8,
    pub transposed_raw: i32,
    pub folded_note: Option<u8>,
    pub snapped_note: Option<u8>,
    pub fold_count: i32,
    pub snap_delta: i32,
    pub was_in_source_scale: bool,
    pub was_folded: bool,
    pub was_dropped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchAuditReport {
    pub total_input: usize,
    pub kept_count: usize,
    pub dropped_count: usize,
    pub folded_count: usize,
    pub snapped_count: usize,
    pub exact_in_scale_count: usize,
    pub per_pitch_class_histogram: BTreeMap<u8, usize>,
    pub folded_by_id: BTreeSet<u64>,
    pub dropped_by_id: BTreeSet<u64>,
    pub outcomes: Vec<TransformOutcome>,
}

pub fn snap_raw_to_scale(
    raw_note: i32,
    scale: ScaleDefinition,
    direction: SnapDirection,
) -> Result<Option<i32>, TransposeSnapError> {
    if scale.contains_note(raw_note)? {
        return Ok(Some(raw_note));
    }
    match direction {
        SnapDirection::IgnoreOutOfScale => Ok(Some(raw_note)),
        SnapDirection::FilterOutOfScale => Ok(None),
        SnapDirection::Floor => {
            for dist in 1i32..=12 {
                let candidate = raw_note - dist;
                if scale.contains_note(candidate)? {
                    return Ok(Some(candidate));
                }
            }
            Err(TransposeSnapError::EmptyScale)
        }
        SnapDirection::Ceil => {
            for dist in 1i32..=12 {
                let candidate = raw_note + dist;
                if scale.contains_note(candidate)? {
                    return Ok(Some(candidate));
                }
            }
            Err(TransposeSnapError::EmptyScale)
        }
        SnapDirection::NearestUp => {
            for dist in 1i32..=12 {
                let up = raw_note + dist;
                if scale.contains_note(up)? {
                    return Ok(Some(up));
                }
                let down = raw_note - dist;
                if scale.contains_note(down)? {
                    return Ok(Some(down));
                }
            }
            Err(TransposeSnapError::EmptyScale)
        }
        SnapDirection::NearestDown => {
            for dist in 1i32..=12 {
                let down = raw_note - dist;
                if scale.contains_note(down)? {
                    return Ok(Some(down));
                }
                let up = raw_note + dist;
                if scale.contains_note(up)? {
                    return Ok(Some(up));
                }
            }
            Err(TransposeSnapError::EmptyScale)
        }
    }
}

pub fn fold_into_range(
    raw_note: i32,
    range: PitchRange,
    policy: BoundaryFoldPolicy,
) -> Result<FoldResult, TransposeSnapError> {
    let min_i = i32::from(range.min_note);
    let max_i = i32::from(range.max_note);
    if min_i > max_i || max_i > 127 {
        return Err(TransposeSnapError::InvalidRange {
            min_note: range.min_note,
            max_note: range.max_note,
        });
    }
    if raw_note >= min_i && raw_note <= max_i {
        return Ok(FoldResult {
            note: Some(raw_note as u8),
            fold_count: 0,
        });
    }
    match policy {
        BoundaryFoldPolicy::Clamp => {
            let clamped = raw_note.clamp(min_i, max_i) as u8;
            Ok(FoldResult {
                note: Some(clamped),
                fold_count: 0,
            })
        }
        BoundaryFoldPolicy::Drop => Ok(FoldResult {
            note: None,
            fold_count: 0,
        }),
        BoundaryFoldPolicy::Error => Err(TransposeSnapError::OutOfRangeStrict {
            note: raw_note,
            min_note: range.min_note,
            max_note: range.max_note,
        }),
        BoundaryFoldPolicy::WrapModulo => {
            let span = max_i - min_i + 1;
            let wrapped = min_i + (raw_note - min_i).rem_euclid(span);
            let folds = (raw_note - min_i).div_euclid(span);
            Ok(FoldResult {
                note: Some(wrapped as u8),
                fold_count: folds,
            })
        }
        BoundaryFoldPolicy::OctaveFold | BoundaryFoldPolicy::OctaveFoldThenSnap => {
            let mut cur = raw_note;
            let mut folds = 0i32;
            let mut steps = 0usize;
            while cur < min_i && steps < 32 {
                cur += 12;
                folds += 1;
                steps += 1;
                if cur > max_i {
                    cur = max_i;
                    break;
                }
            }
            while cur > max_i && steps < 64 {
                cur -= 12;
                folds -= 1;
                steps += 1;
                if cur < min_i {
                    cur = min_i;
                    break;
                }
            }
            let bounded = cur.clamp(min_i, max_i) as u8;
            Ok(FoldResult {
                note: Some(bounded),
                fold_count: folds,
            })
        }
    }
}

pub fn snap_note_within_range(
    note: u8,
    scale: ScaleDefinition,
    direction: SnapDirection,
    range: PitchRange,
) -> Result<Option<u8>, TransposeSnapError> {
    let raw = i32::from(note);
    let snapped = match snap_raw_to_scale(raw, scale, direction)? {
        Some(v) => v,
        None => return Ok(None),
    };
    if range.contains(snapped) {
        return Ok(Some(snapped as u8));
    }
    let min_i = i32::from(range.min_note);
    let max_i = i32::from(range.max_note);
    let mut best: Option<(i32, u8)> = None;
    for candidate in range.min_note..=range.max_note {
        if scale.contains_pitch_class(candidate % 12)? {
            let ci = i32::from(candidate);
            let dist = (ci - raw).abs();
            let replace = match best {
                None => true,
                Some((best_dist, best_note)) => {
                    if dist < best_dist {
                        true
                    } else if dist == best_dist {
                        match direction {
                            SnapDirection::NearestUp | SnapDirection::Ceil => candidate > best_note,
                            _ => candidate < best_note,
                        }
                    } else {
                        false
                    }
                }
            };
            if replace {
                best = Some((dist, candidate));
            }
        }
    }
    if let Some((_, best_note)) = best {
        return Ok(Some(best_note));
    }
    if matches!(direction, SnapDirection::FilterOutOfScale) {
        return Ok(None);
    }
    Ok(Some(raw.clamp(min_i, max_i) as u8))
}

#[derive(Debug, Clone, Default)]
pub struct HarmonicSnapEngine {
    presets: BTreeMap<String, ScaleDefinition>,
    history: Vec<TransformOutcome>,
}

impl HarmonicSnapEngine {
    pub fn new() -> Self {
        Self {
            presets: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn register_preset(
        &mut self,
        name: &str,
        scale: ScaleDefinition,
    ) -> Result<(), TransposeSnapError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(TransposeSnapError::EmptyPresetName);
        }
        let _ = scale.absolute_mask()?;
        self.presets.insert(trimmed.to_string(), scale);
        Ok(())
    }

    pub fn get_preset(&self, name: &str) -> Result<ScaleDefinition, TransposeSnapError> {
        self.presets
            .get(name.trim())
            .copied()
            .ok_or_else(|| TransposeSnapError::PresetNotFound(name.to_string()))
    }

    pub fn preset_names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn history(&self) -> &[TransformOutcome] {
        &self.history
    }

    pub fn transform_note(
        &mut self,
        event: &MidiNoteEvent,
        ctx: &HarmonicContext,
    ) -> Result<TransformOutcome, TransposeSnapError> {
        event.validate()?;
        ctx.validate()?;
        let in_source = ctx.source_scale.contains_pitch_class(event.note % 12)?;
        let raw_transposed = match ctx.transpose {
            TransposeUnit::Semitones(st) => i32::from(event.note).saturating_add(st),
            TransposeUnit::Octaves(oct) => {
                i32::from(event.note).saturating_add(oct.saturating_mul(12))
            }
            TransposeUnit::DiatonicDegrees(deg) => {
                ctx.source_scale
                    .step_diatonic(i32::from(event.note), deg, ctx.snap_direction)?
            }
        };

        let folded_res = fold_into_range(raw_transposed, ctx.range, ctx.fold_policy)?;
        let outcome = match folded_res.note {
            None => TransformOutcome {
                note_id: event.id,
                original_note: event.note,
                transposed_raw: raw_transposed,
                folded_note: None,
                snapped_note: None,
                fold_count: folded_res.fold_count,
                snap_delta: 0,
                was_in_source_scale: in_source,
                was_folded: false,
                was_dropped: true,
            },
            Some(folded_u8) => {
                let snapped_opt = snap_note_within_range(
                    folded_u8,
                    ctx.target_scale,
                    ctx.snap_direction,
                    ctx.range,
                )?;
                match snapped_opt {
                    None => TransformOutcome {
                        note_id: event.id,
                        original_note: event.note,
                        transposed_raw: raw_transposed,
                        folded_note: Some(folded_u8),
                        snapped_note: None,
                        fold_count: folded_res.fold_count,
                        snap_delta: 0,
                        was_in_source_scale: in_source,
                        was_folded: i32::from(folded_u8) != raw_transposed,
                        was_dropped: true,
                    },
                    Some(snapped_u8) => {
                        let snap_delta = i32::from(snapped_u8) - i32::from(folded_u8);
                        TransformOutcome {
                            note_id: event.id,
                            original_note: event.note,
                            transposed_raw: raw_transposed,
                            folded_note: Some(folded_u8),
                            snapped_note: Some(snapped_u8),
                            fold_count: folded_res.fold_count,
                            snap_delta,
                            was_in_source_scale: in_source,
                            was_folded: i32::from(folded_u8) != raw_transposed,
                            was_dropped: false,
                        }
                    }
                }
            }
        };
        self.history.push(outcome.clone());
        Ok(outcome)
    }

    pub fn transform_batch(
        &mut self,
        events: &[MidiNoteEvent],
        ctx: &HarmonicContext,
    ) -> Result<BatchAuditReport, TransposeSnapError> {
        ctx.validate()?;
        let mut seen_ids = BTreeSet::new();
        for ev in events {
            ev.validate()?;
            if !seen_ids.insert(ev.id) {
                return Err(TransposeSnapError::DuplicateNoteId(ev.id));
            }
        }
        let mut outcomes = Vec::with_capacity(events.len());
        let mut per_pc = BTreeMap::new();
        let mut folded_by_id = BTreeSet::new();
        let mut dropped_by_id = BTreeSet::new();
        let mut kept_count = 0usize;
        let mut dropped_count = 0usize;
        let mut folded_count = 0usize;
        let mut snapped_count = 0usize;
        let mut exact_in_scale_count = 0usize;

        for ev in events {
            let outcome = self.transform_note(ev, ctx)?;
            if outcome.was_folded {
                folded_count += 1;
                folded_by_id.insert(outcome.note_id);
            }
            if outcome.was_dropped {
                dropped_count += 1;
                dropped_by_id.insert(outcome.note_id);
            } else if let Some(snapped) = outcome.snapped_note {
                kept_count += 1;
                if outcome.snap_delta != 0 {
                    snapped_count += 1;
                } else {
                    exact_in_scale_count += 1;
                }
                let entry = per_pc.entry(snapped % 12).or_insert(0usize);
                *entry += 1;
            }
            outcomes.push(outcome);
        }

        Ok(BatchAuditReport {
            total_input: events.len(),
            kept_count,
            dropped_count,
            folded_count,
            snapped_count,
            exact_in_scale_count,
            per_pitch_class_histogram: per_pc,
            folded_by_id,
            dropped_by_id,
            outcomes,
        })
    }

    pub fn summarize_report_zh(&self, report: &BatchAuditReport) -> String {
        format!(
            "输入音符 {}，保留 {}，丢弃 {}，越界折叠 {}，吸附修正 {}，原位调内 {}",
            report.total_input,
            report.kept_count,
            report.dropped_count,
            report.folded_count,
            report.snapped_count,
            report.exact_in_scale_count
        )
    }
}

#[cfg(test)]
mod tests;
