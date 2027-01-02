use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const GRID_ROWS: u8 = 8;
const GRID_COLS: u8 = 8;
const PAD_COUNT: usize = 64;
const PITCH_CLASSES: u8 = 12;
const MAX_MIDI_NOTE: u8 = 127;
const DEFAULT_BASE_MIDI_NOTE: u8 = 36;
const MIN_OCTAVE_OFFSET: i8 = -4;
const MAX_OCTAVE_OFFSET: i8 = 4;
const DEFAULT_ROOT_BRIGHTNESS: u8 = 127;
const DEFAULT_IN_SCALE_BRIGHTNESS: u8 = 84;
const DEFAULT_OUT_OF_SCALE_BRIGHTNESS: u8 = 20;
const DEFAULT_OUT_OF_SCALE_BRIGHT_LEVEL: u8 = 48;
const DEFAULT_OUT_OF_RANGE_BRIGHTNESS: u8 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleKind {
    Major,
    Minor,
    Dorian,
    Mixolydian,
    PentatonicMajor,
    PentatonicMinor,
    HarmonicMinor,
    MelodicMinor,
    Chromatic,
}

impl ScaleKind {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            ScaleKind::Major => &[0, 2, 4, 5, 7, 9, 11],
            ScaleKind::Minor => &[0, 2, 3, 5, 7, 8, 10],
            ScaleKind::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            ScaleKind::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            ScaleKind::PentatonicMajor => &[0, 2, 4, 7, 9],
            ScaleKind::PentatonicMinor => &[0, 3, 5, 7, 10],
            ScaleKind::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            ScaleKind::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            ScaleKind::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }

    pub fn degree_count(self) -> u8 {
        self.intervals().len() as u8
    }

    pub fn contains_offset(self, semitone_offset: u8) -> bool {
        let normalized = semitone_offset % PITCH_CLASSES;
        self.intervals().contains(&normalized)
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            ScaleKind::Major => "自然大调",
            ScaleKind::Minor => "自然小调",
            ScaleKind::Dorian => "多利亚调式",
            ScaleKind::Mixolydian => "混合利底亚调式",
            ScaleKind::PentatonicMajor => "大调五声音阶",
            ScaleKind::PentatonicMinor => "小调五声音阶",
            ScaleKind::HarmonicMinor => "和声小调",
            ScaleKind::MelodicMinor => "旋律小调",
            ScaleKind::Chromatic => "十二半音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridLayoutMode {
    InKey,
    Chromatic,
    Fourth,
    Third,
}

impl GridLayoutMode {
    pub fn default_row_step(self) -> u8 {
        match self {
            GridLayoutMode::InKey => 3,
            GridLayoutMode::Chromatic => 5,
            GridLayoutMode::Fourth => 5,
            GridLayoutMode::Third => 4,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            GridLayoutMode::InKey => "调内音阶布局",
            GridLayoutMode::Chromatic => "半音阶布局",
            GridLayoutMode::Fourth => "纯四度布局",
            GridLayoutMode::Third => "大三度布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadHighlightRole {
    Root,
    InScale,
    OutOfScale,
    OutOfRange,
}

impl PadHighlightRole {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            PadHighlightRole::Root => "根音高亮",
            PadHighlightRole::InScale => "调内音",
            PadHighlightRole::OutOfScale => "调外音",
            PadHighlightRole::OutOfRange => "超范围静音",
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            PadHighlightRole::Root => 3,
            PadHighlightRole::InScale => 2,
            PadHighlightRole::OutOfScale => 1,
            PadHighlightRole::OutOfRange => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadHighlightStyle {
    pub role: PadHighlightRole,
    pub brightness: u8,
    pub pulse_allowed: bool,
    pub label_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PadCoord {
    pub row: u8,
    pub col: u8,
}

impl PadCoord {
    pub fn new(row: u8, col: u8) -> Result<Self, GridScaleLayoutError> {
        if row >= GRID_ROWS || col >= GRID_COLS {
            return Err(GridScaleLayoutError::InvalidPadCoord { row, col });
        }
        Ok(Self { row, col })
    }

    pub fn linear_index(self) -> usize {
        (self.row as usize) * (GRID_COLS as usize) + (self.col as usize)
    }

    pub fn from_linear_index(index: usize) -> Result<Self, GridScaleLayoutError> {
        if index >= PAD_COUNT {
            return Err(GridScaleLayoutError::InvalidLinearIndex { index });
        }
        Ok(Self {
            row: (index / (GRID_COLS as usize)) as u8,
            col: (index % (GRID_COLS as usize)) as u8,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridScaleLayoutError {
    InvalidRootPitchClass { value: u8 },
    InvalidBaseMidiNote { value: u8 },
    InvalidOctaveOffset { value: i8 },
    InvalidRowStepOverride { value: u8, max_allowed: u8 },
    InvalidPadCoord { row: u8, col: u8 },
    InvalidLinearIndex { index: usize },
    InvalidMidiNote { value: u8 },
    BaseMidiNoteOverflow { base_note: u8, octave_offset: i8 },
    IncompatibleScaleForInKey,
}

impl fmt::Display for GridScaleLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GridScaleLayoutError::InvalidRootPitchClass { value } => {
                write!(f, "根音音级无效：{}，有效范围为 0 到 11。", value)
            }
            GridScaleLayoutError::InvalidBaseMidiNote { value } => {
                write!(f, "基准 MIDI 音高无效：{}，有效范围为 0 到 127。", value)
            }
            GridScaleLayoutError::InvalidOctaveOffset { value } => {
                write!(f, "八度偏移无效：{}，有效范围为 -4 到 4。", value)
            }
            GridScaleLayoutError::InvalidRowStepOverride { value, max_allowed } => {
                write!(
                    f,
                    "行步进覆盖值无效：{}，有效范围为 1 到 {}。",
                    value, max_allowed
                )
            }
            GridScaleLayoutError::InvalidPadCoord { row, col } => {
                write!(f, "打击垫坐标超出 8x8 矩阵范围：row={}，col={}。", row, col)
            }
            GridScaleLayoutError::InvalidLinearIndex { index } => {
                write!(f, "打击垫线性索引超出范围：{}，有效范围为 0 到 63。", index)
            }
            GridScaleLayoutError::InvalidMidiNote { value } => {
                write!(f, "MIDI 音高超出范围：{}，有效范围为 0 到 127。", value)
            }
            GridScaleLayoutError::BaseMidiNoteOverflow {
                base_note,
                octave_offset,
            } => {
                write!(
                    f,
                    "基准音高 {} 叠加八度偏移 {} 后超出 MIDI 0 到 127 范围。",
                    base_note, octave_offset
                )
            }
            GridScaleLayoutError::IncompatibleScaleForInKey => {
                write!(f, "调内音阶布局需要至少包含 1 个音级的有效音阶。")
            }
        }
    }
}

impl std::error::Error for GridScaleLayoutError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridScaleLayoutConfig {
    pub root_pitch_class: u8,
    pub scale: ScaleKind,
    pub layout_mode: GridLayoutMode,
    pub base_midi_note: u8,
    pub octave_offset: i8,
    pub row_step_override: Option<u8>,
    pub highlight_root_octaves: bool,
    pub dim_out_of_scale: bool,
}

impl Default for GridScaleLayoutConfig {
    fn default() -> Self {
        Self {
            root_pitch_class: 0,
            scale: ScaleKind::Major,
            layout_mode: GridLayoutMode::InKey,
            base_midi_note: DEFAULT_BASE_MIDI_NOTE,
            octave_offset: 0,
            row_step_override: None,
            highlight_root_octaves: true,
            dim_out_of_scale: true,
        }
    }
}

impl GridScaleLayoutConfig {
    pub fn validate(&self) -> Result<(), GridScaleLayoutError> {
        if self.root_pitch_class >= PITCH_CLASSES {
            return Err(GridScaleLayoutError::InvalidRootPitchClass {
                value: self.root_pitch_class,
            });
        }
        if self.base_midi_note > MAX_MIDI_NOTE {
            return Err(GridScaleLayoutError::InvalidBaseMidiNote {
                value: self.base_midi_note,
            });
        }
        if self.octave_offset < MIN_OCTAVE_OFFSET || self.octave_offset > MAX_OCTAVE_OFFSET {
            return Err(GridScaleLayoutError::InvalidOctaveOffset {
                value: self.octave_offset,
            });
        }
        let max_step = match self.layout_mode {
            GridLayoutMode::InKey => {
                let count = self.scale.degree_count();
                if count == 0 {
                    return Err(GridScaleLayoutError::IncompatibleScaleForInKey);
                }
                count
            }
            GridLayoutMode::Chromatic | GridLayoutMode::Fourth | GridLayoutMode::Third => {
                PITCH_CLASSES
            }
        };
        if let Some(step) = self.row_step_override {
            if step == 0 || step > max_step {
                return Err(GridScaleLayoutError::InvalidRowStepOverride {
                    value: step,
                    max_allowed: max_step,
                });
            }
        }
        let effective_base = i32::from(self.base_midi_note)
            + i32::from(self.octave_offset) * i32::from(PITCH_CLASSES);
        if effective_base < 0 || effective_base > i32::from(MAX_MIDI_NOTE) {
            return Err(GridScaleLayoutError::BaseMidiNoteOverflow {
                base_note: self.base_midi_note,
                octave_offset: self.octave_offset,
            });
        }
        Ok(())
    }

    pub fn effective_row_step(&self) -> u8 {
        self.row_step_override
            .unwrap_or_else(|| self.layout_mode.default_row_step())
    }

    pub fn effective_base_midi(&self) -> Result<u8, GridScaleLayoutError> {
        self.validate()?;
        let base = i32::from(self.base_midi_note)
            + i32::from(self.octave_offset) * i32::from(PITCH_CLASSES);
        Ok(base as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadCell {
    pub coord: PadCoord,
    pub midi_note: Option<u8>,
    pub pitch_class: Option<u8>,
    pub scale_degree: Option<u8>,
    pub octave: Option<i8>,
    pub is_root: bool,
    pub in_scale: bool,
    pub highlight_role: PadHighlightRole,
    pub brightness: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayoutSummary {
    pub layout_mode: GridLayoutMode,
    pub scale: ScaleKind,
    pub root_pitch_class: u8,
    pub total_pads: usize,
    pub active_midi_pads: usize,
    pub root_pad_count: usize,
    pub in_scale_pad_count: usize,
    pub out_of_scale_pad_count: usize,
    pub out_of_range_pad_count: usize,
    pub min_midi_note: Option<u8>,
    pub max_midi_note: Option<u8>,
    pub unique_pitch_classes: BTreeSet<u8>,
    pub midi_to_pad_count: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridScaleLayoutMatrix {
    pub config: GridScaleLayoutConfig,
    pub cells: Vec<PadCell>,
}

impl GridScaleLayoutMatrix {
    pub fn pad_at(&self, row: u8, col: u8) -> Result<&PadCell, GridScaleLayoutError> {
        let coord = PadCoord::new(row, col)?;
        self.cells
            .get(coord.linear_index())
            .ok_or(GridScaleLayoutError::InvalidPadCoord { row, col })
    }

    pub fn find_pads_for_midi(&self, midi_note: u8) -> Result<Vec<PadCoord>, GridScaleLayoutError> {
        if midi_note > MAX_MIDI_NOTE {
            return Err(GridScaleLayoutError::InvalidMidiNote { value: midi_note });
        }
        let mut coords = Vec::new();
        for cell in &self.cells {
            if cell.midi_note == Some(midi_note) {
                coords.push(cell.coord);
            }
        }
        Ok(coords)
    }

    pub fn find_root_pads(&self) -> Vec<PadCoord> {
        let mut coords = Vec::new();
        for cell in &self.cells {
            if cell.highlight_role == PadHighlightRole::Root {
                coords.push(cell.coord);
            }
        }
        coords
    }

    pub fn export_note_map(&self) -> BTreeMap<u8, Vec<PadCoord>> {
        let mut note_map: BTreeMap<u8, Vec<PadCoord>> = BTreeMap::new();
        for cell in &self.cells {
            if let Some(note) = cell.midi_note {
                note_map.entry(note).or_default().push(cell.coord);
            }
        }
        note_map
    }

    pub fn export_pad_to_midi(&self) -> BTreeMap<u8, u8> {
        let mut pad_map = BTreeMap::new();
        for cell in &self.cells {
            if let Some(note) = cell.midi_note {
                pad_map.insert(cell.coord.linear_index() as u8, note);
            }
        }
        pad_map
    }

    pub fn summary(&self) -> GridLayoutSummary {
        let mut active_midi_pads = 0usize;
        let mut root_pad_count = 0usize;
        let mut in_scale_pad_count = 0usize;
        let mut out_of_scale_pad_count = 0usize;
        let mut out_of_range_pad_count = 0usize;
        let mut min_midi_note: Option<u8> = None;
        let mut max_midi_note: Option<u8> = None;
        let mut unique_pitch_classes = BTreeSet::new();
        let mut midi_to_pad_count: BTreeMap<u8, usize> = BTreeMap::new();

        for cell in &self.cells {
            match cell.highlight_role {
                PadHighlightRole::Root => root_pad_count += 1,
                PadHighlightRole::InScale => in_scale_pad_count += 1,
                PadHighlightRole::OutOfScale => out_of_scale_pad_count += 1,
                PadHighlightRole::OutOfRange => out_of_range_pad_count += 1,
            }
            if let Some(note) = cell.midi_note {
                active_midi_pads += 1;
                *midi_to_pad_count.entry(note).or_insert(0) += 1;
                min_midi_note = Some(match min_midi_note {
                    Some(cur) if cur < note => cur,
                    _ => note,
                });
                max_midi_note = Some(match max_midi_note {
                    Some(cur) if cur > note => cur,
                    _ => note,
                });
            }
            if let Some(pc) = cell.pitch_class {
                unique_pitch_classes.insert(pc);
            }
        }

        GridLayoutSummary {
            layout_mode: self.config.layout_mode,
            scale: self.config.scale,
            root_pitch_class: self.config.root_pitch_class,
            total_pads: self.cells.len(),
            active_midi_pads,
            root_pad_count,
            in_scale_pad_count,
            out_of_scale_pad_count,
            out_of_range_pad_count,
            min_midi_note,
            max_midi_note,
            unique_pitch_classes,
            midi_to_pad_count,
        }
    }
}

pub fn grid_dimensions() -> (u8, u8) {
    (GRID_ROWS, GRID_COLS)
}

pub fn pitch_class_name(pitch_class: u8) -> Result<&'static str, GridScaleLayoutError> {
    match pitch_class {
        0 => Ok("C"),
        1 => Ok("C#"),
        2 => Ok("D"),
        3 => Ok("D#"),
        4 => Ok("E"),
        5 => Ok("F"),
        6 => Ok("F#"),
        7 => Ok("G"),
        8 => Ok("G#"),
        9 => Ok("A"),
        10 => Ok("A#"),
        11 => Ok("B"),
        _ => Err(GridScaleLayoutError::InvalidRootPitchClass { value: pitch_class }),
    }
}

pub fn derive_scale_degree(root_pitch_class: u8, scale: ScaleKind, pitch_class: u8) -> Option<u8> {
    if root_pitch_class >= PITCH_CLASSES || pitch_class >= PITCH_CLASSES {
        return None;
    }
    let offset = (pitch_class + PITCH_CLASSES - root_pitch_class) % PITCH_CLASSES;
    scale
        .intervals()
        .iter()
        .position(|interval| *interval == offset)
        .map(|idx| (idx + 1) as u8)
}

pub fn highlight_legend(
    config: &GridScaleLayoutConfig,
) -> BTreeMap<PadHighlightRole, PadHighlightStyle> {
    let out_brightness = if config.dim_out_of_scale {
        DEFAULT_OUT_OF_SCALE_BRIGHTNESS
    } else {
        DEFAULT_OUT_OF_SCALE_BRIGHT_LEVEL
    };
    let mut legend = BTreeMap::new();
    legend.insert(
        PadHighlightRole::Root,
        PadHighlightStyle {
            role: PadHighlightRole::Root,
            brightness: DEFAULT_ROOT_BRIGHTNESS,
            pulse_allowed: true,
            label_zh: PadHighlightRole::Root.display_name_zh(),
        },
    );
    legend.insert(
        PadHighlightRole::InScale,
        PadHighlightStyle {
            role: PadHighlightRole::InScale,
            brightness: DEFAULT_IN_SCALE_BRIGHTNESS,
            pulse_allowed: false,
            label_zh: PadHighlightRole::InScale.display_name_zh(),
        },
    );
    legend.insert(
        PadHighlightRole::OutOfScale,
        PadHighlightStyle {
            role: PadHighlightRole::OutOfScale,
            brightness: out_brightness,
            pulse_allowed: false,
            label_zh: PadHighlightRole::OutOfScale.display_name_zh(),
        },
    );
    legend.insert(
        PadHighlightRole::OutOfRange,
        PadHighlightStyle {
            role: PadHighlightRole::OutOfRange,
            brightness: DEFAULT_OUT_OF_RANGE_BRIGHTNESS,
            pulse_allowed: false,
            label_zh: PadHighlightRole::OutOfRange.display_name_zh(),
        },
    );
    legend
}

pub fn resolve_midi_note_for_pad(
    config: &GridScaleLayoutConfig,
    coord: PadCoord,
) -> Result<Option<u8>, GridScaleLayoutError> {
    config.validate()?;
    if coord.row >= GRID_ROWS || coord.col >= GRID_COLS {
        return Err(GridScaleLayoutError::InvalidPadCoord {
            row: coord.row,
            col: coord.col,
        });
    }
    let effective_base = i32::from(config.base_midi_note)
        + i32::from(config.octave_offset) * i32::from(PITCH_CLASSES);
    let row_step = config.effective_row_step();
    let midi_candidate = match config.layout_mode {
        GridLayoutMode::InKey => {
            let intervals = config.scale.intervals();
            let degree_count = intervals.len() as i32;
            let degree_index = i32::from(coord.row) * i32::from(row_step) + i32::from(coord.col);
            let octave_shift = degree_index / degree_count;
            let degree_in_octave = (degree_index % degree_count) as usize;
            let interval_semitone = i32::from(intervals[degree_in_octave]);
            let root_aligned_base = align_base_to_root(effective_base, config.root_pitch_class);
            root_aligned_base + octave_shift * i32::from(PITCH_CLASSES) + interval_semitone
        }
        GridLayoutMode::Chromatic | GridLayoutMode::Fourth | GridLayoutMode::Third => {
            effective_base + i32::from(coord.row) * i32::from(row_step) + i32::from(coord.col)
        }
    };
    if midi_candidate < 0 || midi_candidate > i32::from(MAX_MIDI_NOTE) {
        Ok(None)
    } else {
        Ok(Some(midi_candidate as u8))
    }
}

fn align_base_to_root(effective_base: i32, root_pitch_class: u8) -> i32 {
    let base_pc = effective_base.rem_euclid(i32::from(PITCH_CLASSES));
    let delta = (i32::from(root_pitch_class) - base_pc).rem_euclid(i32::from(PITCH_CLASSES));
    effective_base + delta
}

pub fn transpose_config(
    config: &GridScaleLayoutConfig,
    semitones: i8,
) -> Result<GridScaleLayoutConfig, GridScaleLayoutError> {
    config.validate()?;
    let next_root = (i32::from(config.root_pitch_class) + i32::from(semitones))
        .rem_euclid(i32::from(PITCH_CLASSES)) as u8;
    let next_config = GridScaleLayoutConfig {
        root_pitch_class: next_root,
        scale: config.scale,
        layout_mode: config.layout_mode,
        base_midi_note: config.base_midi_note,
        octave_offset: config.octave_offset,
        row_step_override: config.row_step_override,
        highlight_root_octaves: config.highlight_root_octaves,
        dim_out_of_scale: config.dim_out_of_scale,
    };
    next_config.validate()?;
    Ok(next_config)
}

pub fn build_grid_layout(
    config: &GridScaleLayoutConfig,
) -> Result<GridScaleLayoutMatrix, GridScaleLayoutError> {
    config.validate()?;
    let effective_base = config.effective_base_midi()?;
    let mut cells = Vec::with_capacity(PAD_COUNT);
    let out_of_scale_brightness = if config.dim_out_of_scale {
        DEFAULT_OUT_OF_SCALE_BRIGHTNESS
    } else {
        DEFAULT_OUT_OF_SCALE_BRIGHT_LEVEL
    };

    for row in 0..GRID_ROWS {
        for col in 0..GRID_COLS {
            let coord = PadCoord { row, col };
            let midi_note = resolve_midi_note_for_pad(config, coord)?;
            let cell = match midi_note {
                Some(note) => {
                    let pitch_class = note % PITCH_CLASSES;
                    let octave = (note / PITCH_CLASSES) as i8 - 1;
                    let scale_degree =
                        derive_scale_degree(config.root_pitch_class, config.scale, pitch_class);
                    let in_scale = scale_degree.is_some();
                    let is_root = pitch_class == config.root_pitch_class;
                    let highlight_root = if config.highlight_root_octaves {
                        is_root
                    } else {
                        is_root
                            && note
                                == align_base_to_root(
                                    i32::from(effective_base),
                                    config.root_pitch_class,
                                ) as u8
                    };
                    let (highlight_role, brightness) = if highlight_root {
                        (PadHighlightRole::Root, DEFAULT_ROOT_BRIGHTNESS)
                    } else if in_scale {
                        (PadHighlightRole::InScale, DEFAULT_IN_SCALE_BRIGHTNESS)
                    } else {
                        (PadHighlightRole::OutOfScale, out_of_scale_brightness)
                    };
                    PadCell {
                        coord,
                        midi_note: Some(note),
                        pitch_class: Some(pitch_class),
                        scale_degree,
                        octave: Some(octave),
                        is_root,
                        in_scale,
                        highlight_role,
                        brightness,
                    }
                }
                None => PadCell {
                    coord,
                    midi_note: None,
                    pitch_class: None,
                    scale_degree: None,
                    octave: None,
                    is_root: false,
                    in_scale: false,
                    highlight_role: PadHighlightRole::OutOfRange,
                    brightness: DEFAULT_OUT_OF_RANGE_BRIGHTNESS,
                },
            };
            cells.push(cell);
        }
    }

    Ok(GridScaleLayoutMatrix {
        config: config.clone(),
        cells,
    })
}

#[cfg(test)]
mod tests;
