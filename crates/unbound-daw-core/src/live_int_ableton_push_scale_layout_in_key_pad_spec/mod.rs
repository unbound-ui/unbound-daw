use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PAD_GRID_ROWS: usize = 8;
const PAD_GRID_COLS: usize = 8;
const PAD_COUNT: usize = PAD_GRID_ROWS * PAD_GRID_COLS;
const SEMITONES_PER_OCTAVE: u8 = 12;
const MAX_MIDI_NOTE: i32 = 127;
const MIN_BASE_OCTAVE: i8 = -2;
const MAX_BASE_OCTAVE: i8 = 8;
const MIN_OCTAVE_SHIFT: i8 = -4;
const MAX_OCTAVE_SHIFT: i8 = 4;
const PUSH_HARDWARE_BASE_NOTE: u8 = 36;
const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleLayoutMode {
    Fourths,
    Thirds,
    Sequential,
}

impl ScaleLayoutMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Fourths => "四度布局",
            Self::Thirds => "三度布局",
            Self::Sequential => "序列布局",
        }
    }

    pub fn row_degree_step(&self) -> usize {
        match self {
            Self::Fourths => 3,
            Self::Thirds => 2,
            Self::Sequential => 8,
        }
    }

    pub fn row_semitone_step(&self) -> u8 {
        match self {
            Self::Fourths => 5,
            Self::Thirds => 3,
            Self::Sequential => 8,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Fourths => Self::Thirds,
            Self::Thirds => Self::Sequential,
            Self::Sequential => Self::Fourths,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFilterMode {
    InKey,
    Chromatic,
}

impl KeyFilterMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InKey => "调内音",
            Self::Chromatic => "半音阶",
        }
    }

    pub fn toggled(&self) -> Self {
        match self {
            Self::InKey => Self::Chromatic,
            Self::Chromatic => Self::InKey,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalePattern {
    Major,
    NaturalMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    HarmonicMinor,
    MelodicMinor,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    WholeTone,
    Custom(Vec<u8>),
}

impl ScalePattern {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::MajorPentatonic => "大调五声",
            Self::MinorPentatonic => "小调五声",
            Self::Blues => "布鲁斯",
            Self::WholeTone => "全音音阶",
            Self::Custom(_) => "自定义音阶",
        }
    }

    pub fn intervals(&self) -> Vec<u8> {
        match self {
            Self::Major => vec![0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => vec![0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => vec![0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => vec![0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => vec![0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => vec![0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => vec![0, 1, 3, 5, 6, 8, 10],
            Self::HarmonicMinor => vec![0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => vec![0, 2, 3, 5, 7, 9, 11],
            Self::MajorPentatonic => vec![0, 2, 4, 7, 9],
            Self::MinorPentatonic => vec![0, 3, 5, 7, 10],
            Self::Blues => vec![0, 3, 5, 6, 7, 10],
            Self::WholeTone => vec![0, 2, 4, 6, 8, 10],
            Self::Custom(values) => values.clone(),
        }
    }

    pub fn degree_count(&self) -> usize {
        self.intervals().len()
    }

    pub fn contains_offset(&self, semitone_offset: u8) -> bool {
        let normalized = semitone_offset % SEMITONES_PER_OCTAVE;
        self.intervals().contains(&normalized)
    }

    pub fn degree_of_offset(&self, semitone_offset: u8) -> Option<usize> {
        let normalized = semitone_offset % SEMITONES_PER_OCTAVE;
        self.intervals().iter().position(|&item| item == normalized)
    }

    pub fn validate(&self) -> Result<(), ScaleLayoutError> {
        if let Self::Custom(values) = self {
            if values.is_empty() {
                return Err(ScaleLayoutError::InvalidCustomScale {
                    reason: String::from("自定义音阶音程列表不能为空"),
                });
            }
            if values.len() > usize::from(SEMITONES_PER_OCTAVE) {
                return Err(ScaleLayoutError::InvalidCustomScale {
                    reason: String::from("自定义音阶音程数量不能超过 12 个"),
                });
            }
            if values.first().copied() != Some(0) {
                return Err(ScaleLayoutError::InvalidCustomScale {
                    reason: String::from("自定义音阶必须以根音偏移 0 开头"),
                });
            }
            let mut prev: Option<u8> = None;
            for &interval in values {
                if interval >= SEMITONES_PER_OCTAVE {
                    return Err(ScaleLayoutError::InvalidCustomScale {
                        reason: format!("音程偏移 {interval} 超出合法范围 0..=11"),
                    });
                }
                if let Some(last) = prev
                    && interval <= last
                {
                    return Err(ScaleLayoutError::InvalidCustomScale {
                        reason: String::from("自定义音阶音程必须严格递增且不可重复"),
                    });
                }
                prev = Some(interval);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadRole {
    Root,
    InScale,
    OutOfScale,
    OutOfRange,
}

impl PadRole {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Root => "根音高亮",
            Self::InScale => "调内音",
            Self::OutOfScale => "调外音",
            Self::OutOfRange => "超出音域",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadHighlightSpec {
    pub role: PadRole,
    pub palette_slot: u8,
    pub intensity_percent: u8,
    pub pulse_enabled: bool,
    pub is_root_highlighted: bool,
    pub label_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PadCoord {
    pub row: u8,
    pub col: u8,
}

impl PadCoord {
    pub fn new(row: u8, col: u8) -> Result<Self, ScaleLayoutError> {
        if usize::from(row) >= PAD_GRID_ROWS || usize::from(col) >= PAD_GRID_COLS {
            return Err(ScaleLayoutError::InvalidPadCoord { row, col });
        }
        Ok(Self { row, col })
    }

    pub fn pad_index(&self) -> usize {
        usize::from(self.row) * PAD_GRID_COLS + usize::from(self.col)
    }

    pub fn hardware_note(&self) -> u8 {
        PUSH_HARDWARE_BASE_NOTE + self.row * (PAD_GRID_COLS as u8) + self.col
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleLayoutConfig {
    pub root_pitch_class: u8,
    pub base_octave: i8,
    pub pattern: ScalePattern,
    pub layout_mode: ScaleLayoutMode,
    pub filter_mode: KeyFilterMode,
    pub octave_shift: i8,
    pub root_highlight_palette_slot: u8,
    pub in_scale_palette_slot: u8,
    pub out_of_scale_palette_slot: u8,
    pub active_root_palette_slot: u8,
    pub active_scale_palette_slot: u8,
    pub root_intensity_percent: u8,
    pub in_scale_intensity_percent: u8,
    pub out_of_scale_intensity_percent: u8,
    pub pulse_on_root: bool,
    pub active_midi_notes: BTreeSet<u8>,
}

impl Default for ScaleLayoutConfig {
    fn default() -> Self {
        Self {
            root_pitch_class: 0,
            base_octave: 1,
            pattern: ScalePattern::Major,
            layout_mode: ScaleLayoutMode::Fourths,
            filter_mode: KeyFilterMode::InKey,
            octave_shift: 0,
            root_highlight_palette_slot: 1,
            in_scale_palette_slot: 2,
            out_of_scale_palette_slot: 3,
            active_root_palette_slot: 5,
            active_scale_palette_slot: 6,
            root_intensity_percent: 100,
            in_scale_intensity_percent: 72,
            out_of_scale_intensity_percent: 20,
            pulse_on_root: true,
            active_midi_notes: BTreeSet::new(),
        }
    }
}

impl ScaleLayoutConfig {
    pub fn validate(&self) -> Result<(), ScaleLayoutError> {
        if self.root_pitch_class >= SEMITONES_PER_OCTAVE {
            return Err(ScaleLayoutError::InvalidRootPitchClass {
                value: self.root_pitch_class,
            });
        }
        if self.base_octave < MIN_BASE_OCTAVE || self.base_octave > MAX_BASE_OCTAVE {
            return Err(ScaleLayoutError::InvalidBaseOctave {
                value: self.base_octave,
            });
        }
        if self.octave_shift < MIN_OCTAVE_SHIFT || self.octave_shift > MAX_OCTAVE_SHIFT {
            return Err(ScaleLayoutError::InvalidOctaveShift {
                value: self.octave_shift,
            });
        }
        self.pattern.validate()?;
        validate_intensity("根音亮度", self.root_intensity_percent)?;
        validate_intensity("调内音亮度", self.in_scale_intensity_percent)?;
        validate_intensity("调外音亮度", self.out_of_scale_intensity_percent)?;
        for &note in &self.active_midi_notes {
            if i32::from(note) > MAX_MIDI_NOTE {
                return Err(ScaleLayoutError::InvalidMidiNote { note });
            }
        }
        Ok(())
    }

    pub fn base_midi_note(&self) -> i32 {
        let effective_octave = i32::from(self.base_octave) + i32::from(self.octave_shift);
        (effective_octave + 2) * i32::from(SEMITONES_PER_OCTAVE) + i32::from(self.root_pitch_class)
    }
}

fn validate_intensity(field: &'static str, value: u8) -> Result<(), ScaleLayoutError> {
    if value > 100 {
        return Err(ScaleLayoutError::InvalidIntensity { field, value });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadCellSpec {
    pub coord: PadCoord,
    pub midi_note: Option<u8>,
    pub pitch_class: Option<u8>,
    pub scale_degree: Option<usize>,
    pub note_label: Option<String>,
    pub highlight: PadHighlightSpec,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadGridSummary {
    pub total_pads: usize,
    pub playable_pads: usize,
    pub root_pad_count: usize,
    pub in_scale_pad_count: usize,
    pub out_of_scale_pad_count: usize,
    pub out_of_range_pad_count: usize,
    pub active_pad_count: usize,
    pub min_midi_note: Option<u8>,
    pub max_midi_note: Option<u8>,
    pub unique_midi_notes: BTreeSet<u8>,
    pub note_to_pads: BTreeMap<u8, Vec<PadCoord>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleLayoutSpec {
    pub config: ScaleLayoutConfig,
    pub cells: Vec<PadCellSpec>,
    pub summary: PadGridSummary,
}

impl ScaleLayoutSpec {
    pub fn cell_at(&self, row: u8, col: u8) -> Result<&PadCellSpec, ScaleLayoutError> {
        let coord = PadCoord::new(row, col)?;
        self.cells
            .get(coord.pad_index())
            .ok_or(ScaleLayoutError::InvalidPadCoord { row, col })
    }

    pub fn pads_for_midi_note(&self, note: u8) -> Vec<PadCoord> {
        self.summary
            .note_to_pads
            .get(&note)
            .cloned()
            .unwrap_or_default()
    }

    pub fn root_pads(&self) -> Vec<&PadCellSpec> {
        self.cells
            .iter()
            .filter(|cell| cell.highlight.role == PadRole::Root)
            .collect()
    }

    pub fn is_root_note(&self, note: u8) -> bool {
        i32::from(note) <= MAX_MIDI_NOTE
            && (note % SEMITONES_PER_OCTAVE) == self.config.root_pitch_class
    }

    pub fn resolve_midi_to_pads_map(&self) -> BTreeMap<u8, Vec<PadCoord>> {
        self.summary.note_to_pads.clone()
    }

    pub fn summary_report_zh(&self) -> String {
        let root_name = PITCH_CLASS_NAMES[usize::from(self.config.root_pitch_class)];
        format!(
            "音阶布局: {}{} | {} | {} | 打击垫总数={} 可演奏={} 根音={} 调内={} 调外={} 越界={} 激活={}",
            root_name,
            self.config.pattern.label_zh(),
            self.config.layout_mode.label_zh(),
            self.config.filter_mode.label_zh(),
            self.summary.total_pads,
            self.summary.playable_pads,
            self.summary.root_pad_count,
            self.summary.in_scale_pad_count,
            self.summary.out_of_scale_pad_count,
            self.summary.out_of_range_pad_count,
            self.summary.active_pad_count
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleLayoutError {
    InvalidRootPitchClass { value: u8 },
    InvalidBaseOctave { value: i8 },
    InvalidOctaveShift { value: i8 },
    InvalidCustomScale { reason: String },
    InvalidPadCoord { row: u8, col: u8 },
    InvalidMidiNote { note: u8 },
    InvalidIntensity { field: &'static str, value: u8 },
    InvariantViolation { reason: String },
}

impl fmt::Display for ScaleLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRootPitchClass { value } => {
                write!(f, "根音音级 {value} 无效，合法范围为 0..=11")
            }
            Self::InvalidBaseOctave { value } => {
                write!(f, "基础八度 {value} 无效，合法范围为 -2..=8")
            }
            Self::InvalidOctaveShift { value } => {
                write!(f, "八度偏移 {value} 无效，合法范围为 -4..=4")
            }
            Self::InvalidCustomScale { reason } => {
                write!(f, "自定义音阶配置无效：{reason}")
            }
            Self::InvalidPadCoord { row, col } => {
                write!(f, "打击垫坐标 ({row}, {col}) 越界，合法范围为 0..=7")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号 {note} 无效，合法范围为 0..=127")
            }
            Self::InvalidIntensity { field, value } => {
                write!(f, "{field} 百分比 {value} 无效，合法范围为 0..=100")
            }
            Self::InvariantViolation { reason } => {
                write!(f, "打击垫网格不变量校验失败：{reason}")
            }
        }
    }
}

impl std::error::Error for ScaleLayoutError {}

pub fn pitch_class_name(pitch_class: u8) -> Result<&'static str, ScaleLayoutError> {
    if pitch_class >= SEMITONES_PER_OCTAVE {
        return Err(ScaleLayoutError::InvalidRootPitchClass { value: pitch_class });
    }
    Ok(PITCH_CLASS_NAMES[usize::from(pitch_class)])
}

pub fn format_midi_note(note: u8) -> Result<String, ScaleLayoutError> {
    if i32::from(note) > MAX_MIDI_NOTE {
        return Err(ScaleLayoutError::InvalidMidiNote { note });
    }
    let pc = note % SEMITONES_PER_OCTAVE;
    let octave = i16::from(note / SEMITONES_PER_OCTAVE) - 2;
    let name = PITCH_CLASS_NAMES[usize::from(pc)];
    Ok(format!("{name}{octave}"))
}

fn compute_pad_midi_note(
    config: &ScaleLayoutConfig,
    row: usize,
    col: usize,
    intervals: &[u8],
) -> i32 {
    let base = config.base_midi_note();
    match config.filter_mode {
        KeyFilterMode::InKey => {
            let degree_count = intervals.len();
            let total_degree = row * config.layout_mode.row_degree_step() + col;
            let octave_offset = (total_degree / degree_count) as i32;
            let degree_index = total_degree % degree_count;
            let interval = i32::from(intervals[degree_index]);
            base + octave_offset * i32::from(SEMITONES_PER_OCTAVE) + interval
        }
        KeyFilterMode::Chromatic => {
            let semitone_offset =
                (row as i32) * i32::from(config.layout_mode.row_semitone_step()) + (col as i32);
            base + semitone_offset
        }
    }
}

fn build_highlight_for_role(
    config: &ScaleLayoutConfig,
    role: PadRole,
    is_active: bool,
) -> PadHighlightSpec {
    match role {
        PadRole::Root => PadHighlightSpec {
            role,
            palette_slot: if is_active {
                config.active_root_palette_slot
            } else {
                config.root_highlight_palette_slot
            },
            intensity_percent: if is_active {
                100
            } else {
                config.root_intensity_percent
            },
            pulse_enabled: config.pulse_on_root || is_active,
            is_root_highlighted: true,
            label_zh: role.label_zh(),
        },
        PadRole::InScale => PadHighlightSpec {
            role,
            palette_slot: if is_active {
                config.active_scale_palette_slot
            } else {
                config.in_scale_palette_slot
            },
            intensity_percent: if is_active {
                100
            } else {
                config.in_scale_intensity_percent
            },
            pulse_enabled: false,
            is_root_highlighted: false,
            label_zh: role.label_zh(),
        },
        PadRole::OutOfScale => PadHighlightSpec {
            role,
            palette_slot: if is_active {
                config.active_scale_palette_slot
            } else {
                config.out_of_scale_palette_slot
            },
            intensity_percent: if is_active {
                85
            } else {
                config.out_of_scale_intensity_percent
            },
            pulse_enabled: false,
            is_root_highlighted: false,
            label_zh: role.label_zh(),
        },
        PadRole::OutOfRange => PadHighlightSpec {
            role,
            palette_slot: 0,
            intensity_percent: 0,
            pulse_enabled: false,
            is_root_highlighted: false,
            label_zh: role.label_zh(),
        },
    }
}

pub fn map_midi_note_with_layout(
    config: &ScaleLayoutConfig,
    note: u8,
) -> Result<PadHighlightSpec, ScaleLayoutError> {
    config.validate()?;
    if i32::from(note) > MAX_MIDI_NOTE {
        return Err(ScaleLayoutError::InvalidMidiNote { note });
    }
    let pitch_class = note % SEMITONES_PER_OCTAVE;
    let offset =
        (pitch_class + SEMITONES_PER_OCTAVE - config.root_pitch_class) % SEMITONES_PER_OCTAVE;
    let role = if offset == 0 {
        PadRole::Root
    } else if config.pattern.contains_offset(offset) {
        PadRole::InScale
    } else {
        PadRole::OutOfScale
    };
    let is_active = config.active_midi_notes.contains(&note);
    Ok(build_highlight_for_role(config, role, is_active))
}

pub fn build_scale_layout_spec(
    config: &ScaleLayoutConfig,
) -> Result<ScaleLayoutSpec, ScaleLayoutError> {
    config.validate()?;
    let intervals = config.pattern.intervals();
    let mut cells = Vec::with_capacity(PAD_COUNT);
    let mut playable_pads = 0usize;
    let mut root_pad_count = 0usize;
    let mut in_scale_pad_count = 0usize;
    let mut out_of_scale_pad_count = 0usize;
    let mut out_of_range_pad_count = 0usize;
    let mut active_pad_count = 0usize;
    let mut min_midi_note: Option<u8> = None;
    let mut max_midi_note: Option<u8> = None;
    let mut unique_midi_notes = BTreeSet::new();
    let mut note_to_pads: BTreeMap<u8, Vec<PadCoord>> = BTreeMap::new();

    for row in 0..PAD_GRID_ROWS {
        for col in 0..PAD_GRID_COLS {
            let coord = PadCoord::new(row as u8, col as u8)?;
            let raw_note = compute_pad_midi_note(config, row, col, &intervals);
            if !(0..=MAX_MIDI_NOTE).contains(&raw_note) {
                out_of_range_pad_count += 1;
                cells.push(PadCellSpec {
                    coord,
                    midi_note: None,
                    pitch_class: None,
                    scale_degree: None,
                    note_label: None,
                    highlight: build_highlight_for_role(config, PadRole::OutOfRange, false),
                    is_active: false,
                });
                continue;
            }

            let midi_note = raw_note as u8;
            let pc = midi_note % SEMITONES_PER_OCTAVE;
            let offset =
                (pc + SEMITONES_PER_OCTAVE - config.root_pitch_class) % SEMITONES_PER_OCTAVE;
            let scale_degree = config.pattern.degree_of_offset(offset);
            let role = if offset == 0 {
                root_pad_count += 1;
                PadRole::Root
            } else if scale_degree.is_some() {
                in_scale_pad_count += 1;
                PadRole::InScale
            } else {
                out_of_scale_pad_count += 1;
                PadRole::OutOfScale
            };
            let is_active = config.active_midi_notes.contains(&midi_note);
            if is_active {
                active_pad_count += 1;
            }
            playable_pads += 1;
            min_midi_note = Some(match min_midi_note {
                Some(current) => current.min(midi_note),
                None => midi_note,
            });
            max_midi_note = Some(match max_midi_note {
                Some(current) => current.max(midi_note),
                None => midi_note,
            });
            unique_midi_notes.insert(midi_note);
            note_to_pads.entry(midi_note).or_default().push(coord);

            cells.push(PadCellSpec {
                coord,
                midi_note: Some(midi_note),
                pitch_class: Some(pc),
                scale_degree,
                note_label: Some(format_midi_note(midi_note)?),
                highlight: build_highlight_for_role(config, role, is_active),
                is_active,
            });
        }
    }

    let spec = ScaleLayoutSpec {
        config: config.clone(),
        cells,
        summary: PadGridSummary {
            total_pads: PAD_COUNT,
            playable_pads,
            root_pad_count,
            in_scale_pad_count,
            out_of_scale_pad_count,
            out_of_range_pad_count,
            active_pad_count,
            min_midi_note,
            max_midi_note,
            unique_midi_notes,
            note_to_pads,
        },
    };
    Ok(spec)
}

pub fn transpose_config(
    config: &ScaleLayoutConfig,
    semitone_delta: i8,
) -> Result<ScaleLayoutConfig, ScaleLayoutError> {
    config.validate()?;
    let mut next = config.clone();
    let shifted = i32::from(next.root_pitch_class) + i32::from(semitone_delta);
    let modulus = i32::from(SEMITONES_PER_OCTAVE);
    next.root_pitch_class = shifted.rem_euclid(modulus) as u8;
    next.validate()?;
    Ok(next)
}

pub fn shift_octave_config(
    config: &ScaleLayoutConfig,
    delta: i8,
) -> Result<ScaleLayoutConfig, ScaleLayoutError> {
    config.validate()?;
    let next_shift = i16::from(config.octave_shift) + i16::from(delta);
    if next_shift < i16::from(MIN_OCTAVE_SHIFT) || next_shift > i16::from(MAX_OCTAVE_SHIFT) {
        return Err(ScaleLayoutError::InvalidOctaveShift {
            value: next_shift.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8,
        });
    }
    let mut next = config.clone();
    next.octave_shift = next_shift as i8;
    Ok(next)
}

pub fn toggle_filter_mode(
    config: &ScaleLayoutConfig,
) -> Result<ScaleLayoutConfig, ScaleLayoutError> {
    config.validate()?;
    let mut next = config.clone();
    next.filter_mode = next.filter_mode.toggled();
    Ok(next)
}

pub fn cycle_layout_mode(config: &ScaleLayoutConfig) -> ScaleLayoutConfig {
    let mut next = config.clone();
    next.layout_mode = next.layout_mode.next();
    next
}

pub fn highlight_active_notes(
    config: &ScaleLayoutConfig,
    notes: &BTreeSet<u8>,
) -> Result<ScaleLayoutSpec, ScaleLayoutError> {
    let mut next = config.clone();
    next.active_midi_notes = notes.clone();
    build_scale_layout_spec(&next)
}

pub fn validate_pad_grid_invariants(spec: &ScaleLayoutSpec) -> Result<(), ScaleLayoutError> {
    if spec.cells.len() != PAD_COUNT {
        return Err(ScaleLayoutError::InvariantViolation {
            reason: format!("网格单元数量必须为 64，当前为 {}", spec.cells.len()),
        });
    }
    let counted_total = spec.summary.root_pad_count
        + spec.summary.in_scale_pad_count
        + spec.summary.out_of_scale_pad_count
        + spec.summary.out_of_range_pad_count;
    if counted_total != PAD_COUNT {
        return Err(ScaleLayoutError::InvariantViolation {
            reason: format!("角色统计之和 {counted_total} 与 64 不一致"),
        });
    }
    if spec.config.filter_mode == KeyFilterMode::InKey && spec.summary.out_of_scale_pad_count != 0 {
        return Err(ScaleLayoutError::InvariantViolation {
            reason: String::from("调内音模式下不允许出现调外音打击垫"),
        });
    }
    for (idx, cell) in spec.cells.iter().enumerate() {
        if cell.coord.pad_index() != idx {
            return Err(ScaleLayoutError::InvariantViolation {
                reason: format!(
                    "打击垫索引错位：期望 {idx}，实际 {}",
                    cell.coord.pad_index()
                ),
            });
        }
        if cell.highlight.role == PadRole::Root && !cell.highlight.is_root_highlighted {
            return Err(ScaleLayoutError::InvariantViolation {
                reason: String::from("根音打击垫未启用根音高亮标记"),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
