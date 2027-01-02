use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleFoldError {
    InvalidMidiNote(u8),
    InvalidPitchClass(u8),
    InvalidMidiRange { min_midi: u8, max_midi: u8 },
    EmptyScaleIntervals,
    InvalidScaleInterval(u8),
    EmptyChordIntervals,
    InvalidChordInterval(u8),
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    InvalidRowHeight(u32),
    InvalidOpacity(u8),
    DuplicateChordId(u64),
    InvalidViewTickRange { start_tick: u64, end_tick: u64 },
    InvalidViewYRange { y_min: u32, y_max: u32 },
}

impl fmt::Display for ScaleFoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote(note) => {
                write!(f, "音高编号超出有效范围（0..=127）：{note}")
            }
            Self::InvalidPitchClass(pc) => {
                write!(f, "音级编号超出有效范围（0..=11）：{pc}")
            }
            Self::InvalidMidiRange { min_midi, max_midi } => {
                write!(
                    f,
                    "钢琴卷帘音域范围无效：最低音 {min_midi} 大于最高音 {max_midi} 或超出 0..=127"
                )
            }
            Self::EmptyScaleIntervals => write!(f, "音阶音程集合不能为空"),
            Self::InvalidScaleInterval(interval) => {
                write!(f, "音阶音程超出八度范围（0..=11）：{interval}")
            }
            Self::EmptyChordIntervals => write!(f, "和弦音程集合不能为空"),
            Self::InvalidChordInterval(interval) => {
                write!(f, "和弦音程超出八度范围（0..=11）：{interval}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "和弦区间无效：起始拍点 {start_tick} 必须小于结束拍点 {end_tick}"
                )
            }
            Self::InvalidRowHeight(bits) => {
                let height = f32::from_bits(*bits);
                write!(f, "钢琴卷帘行高无效（必须为有限正数）：{height}")
            }
            Self::InvalidOpacity(opacity) => {
                write!(f, "叠层透明度超出有效范围（0..=100）：{opacity}")
            }
            Self::DuplicateChordId(id) => write!(f, "存在重复的和弦叠层标识：{id}"),
            Self::InvalidViewTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "视图时间窗口无效：起始拍点 {start_tick} 必须小于结束拍点 {end_tick}"
                )
            }
            Self::InvalidViewYRange { y_min, y_max } => {
                let low = f32::from_bits(*y_min);
                let high = f32::from_bits(*y_max);
                write!(f, "视图纵向范围无效：上界 {low} 不能大于下界 {high}")
            }
        }
    }
}

impl std::error::Error for ScaleFoldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OverlayColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl OverlayColor {
    pub fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn with_opacity(self, opacity_percent: u8) -> Result<Self, ScaleFoldError> {
        let alpha = blend_alpha(self.alpha, opacity_percent)?;
        Ok(Self {
            red: self.red,
            green: self.green,
            blue: self.blue,
            alpha,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    Chromatic,
    Custom,
}

impl ScaleKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚",
            Self::Phrygian => "弗里几亚",
            Self::Lydian => "利底亚",
            Self::Mixolydian => "混合利底亚",
            Self::Locrian => "洛克里亚",
            Self::PentatonicMajor => "大调五声",
            Self::PentatonicMinor => "小调五声",
            Self::Blues => "布鲁斯",
            Self::Chromatic => "半音阶",
            Self::Custom => "自定义",
        }
    }

    pub fn resolved_intervals(self, custom: &[u8]) -> Result<BTreeSet<u8>, ScaleFoldError> {
        let raw: &[u8] = match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Custom => custom,
        };
        if raw.is_empty() {
            return Err(ScaleFoldError::EmptyScaleIntervals);
        }
        let mut set = BTreeSet::new();
        for &interval in raw {
            if interval >= 12 {
                return Err(ScaleFoldError::InvalidScaleInterval(interval));
            }
            set.insert(interval);
        }
        Ok(set)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleDefinition {
    pub root: u8,
    pub kind: ScaleKind,
    pub custom_intervals: Vec<u8>,
}

impl ScaleDefinition {
    pub fn new(
        root: u8,
        kind: ScaleKind,
        custom_intervals: Vec<u8>,
    ) -> Result<Self, ScaleFoldError> {
        let def = Self {
            root,
            kind,
            custom_intervals,
        };
        def.validate()?;
        Ok(def)
    }

    pub fn validate(&self) -> Result<(), ScaleFoldError> {
        if self.root >= 12 {
            return Err(ScaleFoldError::InvalidPitchClass(self.root));
        }
        let _ = self.kind.resolved_intervals(&self.custom_intervals)?;
        Ok(())
    }

    pub fn pitch_classes(&self) -> Result<BTreeSet<u8>, ScaleFoldError> {
        if self.root >= 12 {
            return Err(ScaleFoldError::InvalidPitchClass(self.root));
        }
        let intervals = self.kind.resolved_intervals(&self.custom_intervals)?;
        let mut classes = BTreeSet::new();
        for interval in intervals {
            classes.insert((self.root + interval) % 12);
        }
        Ok(classes)
    }

    pub fn contains_pitch_class(&self, pc: u8) -> Result<bool, ScaleFoldError> {
        if pc >= 12 {
            return Err(ScaleFoldError::InvalidPitchClass(pc));
        }
        let classes = self.pitch_classes()?;
        Ok(classes.contains(&pc))
    }

    pub fn contains_midi(&self, midi_note: u8) -> Result<bool, ScaleFoldError> {
        validate_midi_note(midi_note)?;
        self.contains_pitch_class(midi_note % 12)
    }

    pub fn display_label(&self) -> Result<String, ScaleFoldError> {
        self.validate()?;
        Ok(format!(
            "{} {}",
            pitch_class_name(self.root)?,
            self.kind.label_zh()
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldMode {
    Unfolded,
    ScaleOnly,
    ActiveNotesOnly,
    ScaleAndActive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollRow {
    pub midi_note: u8,
    pub row_index: usize,
    pub y_top: f32,
    pub row_height: f32,
    pub is_root: bool,
    pub in_scale: bool,
    pub is_black_key: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldProjection {
    pub mode: FoldMode,
    pub min_midi: u8,
    pub max_midi: u8,
    pub rows: Vec<PianoRollRow>,
    pub midi_to_row: BTreeMap<u8, usize>,
    pub total_height: f32,
}

impl FoldProjection {
    pub fn row_for_midi(&self, midi_note: u8) -> Option<&PianoRollRow> {
        let index = *self.midi_to_row.get(&midi_note)?;
        self.rows.get(index)
    }

    pub fn visible_count(&self) -> usize {
        self.rows.len()
    }

    pub fn hidden_count(&self) -> usize {
        let span = usize::from(self.max_midi) - usize::from(self.min_midi) + 1;
        span.saturating_sub(self.rows.len())
    }

    pub fn midi_at_y(&self, y: f32) -> Option<u8> {
        if !y.is_finite() || y < 0.0 || y >= self.total_height {
            return None;
        }
        self.rows
            .iter()
            .find(|row| y >= row.y_top && y < row.y_top + row.row_height)
            .map(|row| row.midi_note)
    }

    pub fn rows_in_y_range(
        &self,
        y_min: f32,
        y_max: f32,
    ) -> Result<Vec<&PianoRollRow>, ScaleFoldError> {
        if !y_min.is_finite() || !y_max.is_finite() || y_min > y_max {
            return Err(ScaleFoldError::InvalidViewYRange {
                y_min: y_min.to_bits(),
                y_max: y_max.to_bits(),
            });
        }
        let result = self
            .rows
            .iter()
            .filter(|row| row.y_top + row.row_height > y_min && row.y_top < y_max)
            .collect();
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    HalfDiminished,
    SuspendedTwo,
    SuspendedFour,
    PowerChord,
    Custom,
}

impl ChordQuality {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::DominantSeventh => "属七和弦",
            Self::MajorSeventh => "大七和弦",
            Self::MinorSeventh => "小七和弦",
            Self::HalfDiminished => "半减七和弦",
            Self::SuspendedTwo => "挂二和弦",
            Self::SuspendedFour => "挂四和弦",
            Self::PowerChord => "强力和弦",
            Self::Custom => "自定义和弦",
        }
    }

    pub fn resolved_intervals(self, custom: &[u8]) -> Result<BTreeSet<u8>, ScaleFoldError> {
        let raw: &[u8] = match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::DominantSeventh => &[0, 4, 7, 10],
            Self::MajorSeventh => &[0, 4, 7, 11],
            Self::MinorSeventh => &[0, 3, 7, 10],
            Self::HalfDiminished => &[0, 3, 6, 10],
            Self::SuspendedTwo => &[0, 2, 7],
            Self::SuspendedFour => &[0, 5, 7],
            Self::PowerChord => &[0, 7],
            Self::Custom => custom,
        };
        if raw.is_empty() {
            return Err(ScaleFoldError::EmptyChordIntervals);
        }
        let mut set = BTreeSet::new();
        for &interval in raw {
            if interval >= 12 {
                return Err(ScaleFoldError::InvalidChordInterval(interval));
            }
            set.insert(interval);
        }
        Ok(set)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpan {
    pub id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root: u8,
    pub quality: ChordQuality,
    pub custom_intervals: Vec<u8>,
    pub opacity_percent: u8,
}

impl ChordSpan {
    pub fn validate(&self) -> Result<(), ScaleFoldError> {
        if self.start_tick >= self.end_tick {
            return Err(ScaleFoldError::InvalidTickRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.root >= 12 {
            return Err(ScaleFoldError::InvalidPitchClass(self.root));
        }
        if self.opacity_percent > 100 {
            return Err(ScaleFoldError::InvalidOpacity(self.opacity_percent));
        }
        let _ = self.quality.resolved_intervals(&self.custom_intervals)?;
        Ok(())
    }

    pub fn pitch_classes(&self) -> Result<BTreeSet<u8>, ScaleFoldError> {
        self.validate()?;
        let intervals = self.quality.resolved_intervals(&self.custom_intervals)?;
        let mut classes = BTreeSet::new();
        for interval in intervals {
            classes.insert((self.root + interval) % 12);
        }
        Ok(classes)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps_range(&self, start_tick: u64, end_tick: u64) -> bool {
        self.start_tick < end_tick && self.end_tick > start_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HighlightRole {
    ChordRoot,
    ChordTone,
    ScaleRoot,
    ScaleTone,
    OutOfScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayTheme {
    pub chord_root: OverlayColor,
    pub chord_tone: OverlayColor,
    pub scale_root: OverlayColor,
    pub scale_tone: OverlayColor,
    pub out_of_scale: OverlayColor,
}

impl OverlayTheme {
    pub fn default_dark() -> Self {
        Self {
            chord_root: OverlayColor::new(255, 196, 61, 128),
            chord_tone: OverlayColor::new(92, 179, 255, 88),
            scale_root: OverlayColor::new(112, 214, 152, 72),
            scale_tone: OverlayColor::new(140, 170, 210, 42),
            out_of_scale: OverlayColor::new(24, 24, 28, 96),
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            chord_root: OverlayColor::new(255, 224, 0, 180),
            chord_tone: OverlayColor::new(0, 200, 255, 140),
            scale_root: OverlayColor::new(0, 230, 118, 120),
            scale_tone: OverlayColor::new(200, 215, 255, 80),
            out_of_scale: OverlayColor::new(10, 10, 12, 160),
        }
    }

    pub fn color_for(
        &self,
        role: HighlightRole,
        opacity_percent: u8,
    ) -> Result<OverlayColor, ScaleFoldError> {
        let base = match role {
            HighlightRole::ChordRoot => self.chord_root,
            HighlightRole::ChordTone => self.chord_tone,
            HighlightRole::ScaleRoot => self.scale_root,
            HighlightRole::ScaleTone => self.scale_tone,
            HighlightRole::OutOfScale => self.out_of_scale,
        };
        base.with_opacity(opacity_percent)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayCell {
    pub chord_id: u64,
    pub midi_note: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub y_top: f32,
    pub row_height: f32,
    pub role: HighlightRole,
    pub color: OverlayColor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordOverlayPlan {
    pub cells: Vec<OverlayCell>,
    pub role_counts: BTreeMap<HighlightRole, usize>,
}

impl ChordOverlayPlan {
    pub fn total_cells(&self) -> usize {
        self.cells.len()
    }

    pub fn cells_for_midi(&self, midi_note: u8) -> Vec<&OverlayCell> {
        self.cells
            .iter()
            .filter(|cell| cell.midi_note == midi_note)
            .collect()
    }

    pub fn cells_at_tick(&self, tick: u64) -> Vec<&OverlayCell> {
        self.cells
            .iter()
            .filter(|cell| tick >= cell.start_tick && tick < cell.end_tick)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlaySpecConfig {
    pub min_midi: u8,
    pub max_midi: u8,
    pub row_height: f32,
    pub fold_mode: FoldMode,
    pub scale: ScaleDefinition,
    pub show_scale_tint: bool,
    pub show_chord_overlay: bool,
    pub theme: OverlayTheme,
}

impl OverlaySpecConfig {
    pub fn validate(&self) -> Result<(), ScaleFoldError> {
        if self.min_midi > 127 || self.max_midi > 127 || self.min_midi > self.max_midi {
            return Err(ScaleFoldError::InvalidMidiRange {
                min_midi: self.min_midi,
                max_midi: self.max_midi,
            });
        }
        if !self.row_height.is_finite() || self.row_height <= 0.0 {
            return Err(ScaleFoldError::InvalidRowHeight(self.row_height.to_bits()));
        }
        self.scale.validate()?;
        Ok(())
    }
}

pub fn validate_midi_note(midi_note: u8) -> Result<(), ScaleFoldError> {
    if midi_note > 127 {
        return Err(ScaleFoldError::InvalidMidiNote(midi_note));
    }
    Ok(())
}

pub fn is_black_key(midi_note: u8) -> Result<bool, ScaleFoldError> {
    validate_midi_note(midi_note)?;
    let pc = midi_note % 12;
    Ok(matches!(pc, 1 | 3 | 6 | 8 | 10))
}

pub fn pitch_class_name(pc: u8) -> Result<&'static str, ScaleFoldError> {
    match pc {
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
        _ => Err(ScaleFoldError::InvalidPitchClass(pc)),
    }
}

pub fn format_pitch_label(midi_note: u8) -> Result<String, ScaleFoldError> {
    validate_midi_note(midi_note)?;
    let name = pitch_class_name(midi_note % 12)?;
    let octave = i16::from(midi_note / 12) - 1;
    Ok(format!("{name}{octave}"))
}

pub fn blend_alpha(base_alpha: u8, opacity_percent: u8) -> Result<u8, ScaleFoldError> {
    if opacity_percent > 100 {
        return Err(ScaleFoldError::InvalidOpacity(opacity_percent));
    }
    let scaled = (u16::from(base_alpha) * u16::from(opacity_percent) + 50) / 100;
    Ok(scaled.min(255) as u8)
}

pub fn build_fold_projection(
    config: &OverlaySpecConfig,
    active_notes: &BTreeSet<u8>,
) -> Result<FoldProjection, ScaleFoldError> {
    config.validate()?;
    for &note in active_notes {
        validate_midi_note(note)?;
    }
    let scale_pcs = config.scale.pitch_classes()?;
    let mut rows = Vec::new();
    let mut midi_to_row = BTreeMap::new();
    let mut y_cursor = 0.0_f32;

    for midi_note in (config.min_midi..=config.max_midi).rev() {
        let pc = midi_note % 12;
        let in_scale = scale_pcs.contains(&pc);
        let is_active = active_notes.contains(&midi_note);
        let keep = match config.fold_mode {
            FoldMode::Unfolded => true,
            FoldMode::ScaleOnly => in_scale,
            FoldMode::ActiveNotesOnly => is_active,
            FoldMode::ScaleAndActive => in_scale || is_active,
        };
        if !keep {
            continue;
        }
        let row_index = rows.len();
        rows.push(PianoRollRow {
            midi_note,
            row_index,
            y_top: y_cursor,
            row_height: config.row_height,
            is_root: pc == config.scale.root,
            in_scale,
            is_black_key: is_black_key(midi_note)?,
            is_active,
        });
        midi_to_row.insert(midi_note, row_index);
        y_cursor += config.row_height;
    }

    Ok(FoldProjection {
        mode: config.fold_mode,
        min_midi: config.min_midi,
        max_midi: config.max_midi,
        rows,
        midi_to_row,
        total_height: y_cursor,
    })
}

pub fn classify_note_role(
    midi_note: u8,
    scale: &ScaleDefinition,
    active_chord: Option<&ChordSpan>,
) -> Result<HighlightRole, ScaleFoldError> {
    validate_midi_note(midi_note)?;
    let scale_pcs = scale.pitch_classes()?;
    let pc = midi_note % 12;
    if let Some(chord) = active_chord {
        let chord_pcs = chord.pitch_classes()?;
        if pc == chord.root {
            return Ok(HighlightRole::ChordRoot);
        }
        if chord_pcs.contains(&pc) {
            return Ok(HighlightRole::ChordTone);
        }
    }
    if pc == scale.root {
        return Ok(HighlightRole::ScaleRoot);
    }
    if scale_pcs.contains(&pc) {
        return Ok(HighlightRole::ScaleTone);
    }
    Ok(HighlightRole::OutOfScale)
}

pub fn build_chord_overlay(
    config: &OverlaySpecConfig,
    projection: &FoldProjection,
    chords: &[ChordSpan],
    view_start_tick: u64,
    view_end_tick: u64,
) -> Result<ChordOverlayPlan, ScaleFoldError> {
    config.validate()?;
    if view_start_tick >= view_end_tick {
        return Err(ScaleFoldError::InvalidViewTickRange {
            start_tick: view_start_tick,
            end_tick: view_end_tick,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for chord in chords {
        chord.validate()?;
        if !seen_ids.insert(chord.id) {
            return Err(ScaleFoldError::DuplicateChordId(chord.id));
        }
    }

    let mut cells = Vec::new();
    let mut role_counts = BTreeMap::new();
    if !config.show_chord_overlay && !config.show_scale_tint {
        return Ok(ChordOverlayPlan { cells, role_counts });
    }

    let scale_pcs = config.scale.pitch_classes()?;
    for chord in chords {
        if !chord.overlaps_range(view_start_tick, view_end_tick) {
            continue;
        }
        let clipped_start = chord.start_tick.max(view_start_tick);
        let clipped_end = chord.end_tick.min(view_end_tick);
        let chord_pcs = chord.pitch_classes()?;

        for row in &projection.rows {
            let pc = row.midi_note % 12;
            let role = if config.show_chord_overlay && pc == chord.root {
                HighlightRole::ChordRoot
            } else if config.show_chord_overlay && chord_pcs.contains(&pc) {
                HighlightRole::ChordTone
            } else if config.show_scale_tint && pc == config.scale.root {
                HighlightRole::ScaleRoot
            } else if config.show_scale_tint && scale_pcs.contains(&pc) {
                HighlightRole::ScaleTone
            } else if config.show_scale_tint {
                HighlightRole::OutOfScale
            } else {
                continue;
            };
            let color = config.theme.color_for(role, chord.opacity_percent)?;
            *role_counts.entry(role).or_insert(0) += 1;
            cells.push(OverlayCell {
                chord_id: chord.id,
                midi_note: row.midi_note,
                start_tick: clipped_start,
                end_tick: clipped_end,
                y_top: row.y_top,
                row_height: row.row_height,
                role,
                color,
            });
        }
    }

    Ok(ChordOverlayPlan { cells, role_counts })
}

pub fn snap_note_to_scale(midi_note: u8, scale: &ScaleDefinition) -> Result<u8, ScaleFoldError> {
    validate_midi_note(midi_note)?;
    let scale_pcs = scale.pitch_classes()?;
    if scale_pcs.contains(&(midi_note % 12)) {
        return Ok(midi_note);
    }
    let mut best_note = midi_note;
    let mut best_distance = u8::MAX;
    for delta in 1..=12_u8 {
        if midi_note >= delta {
            let down = midi_note - delta;
            if scale_pcs.contains(&(down % 12)) && delta < best_distance {
                best_note = down;
                best_distance = delta;
            }
        }
        if let Some(up) = midi_note.checked_add(delta)
            && up <= 127
            && scale_pcs.contains(&(up % 12))
            && delta < best_distance
        {
            best_note = up;
            best_distance = delta;
        }
        if best_distance != u8::MAX {
            break;
        }
    }
    Ok(best_note)
}

pub fn compute_in_scale_ratio(
    notes: &[u8],
    scale: &ScaleDefinition,
) -> Result<f32, ScaleFoldError> {
    let scale_pcs = scale.pitch_classes()?;
    if notes.is_empty() {
        return Ok(1.0);
    }
    let mut matched = 0_usize;
    for &note in notes {
        validate_midi_note(note)?;
        if scale_pcs.contains(&(note % 12)) {
            matched += 1;
        }
    }
    Ok(matched as f32 / notes.len() as f32)
}

pub fn detect_diatonic_triads(
    scale: &ScaleDefinition,
) -> Result<Vec<(u8, ChordQuality)>, ScaleFoldError> {
    let scale_pcs = scale.pitch_classes()?;
    let ordered: Vec<u8> = scale_pcs.iter().copied().collect();
    let count = ordered.len();
    if count < 5 {
        return Ok(Vec::new());
    }
    let mut triads = Vec::new();
    for &root in &ordered {
        let third = (root + 4) % 12;
        let minor_third = (root + 3) % 12;
        let fifth = (root + 7) % 12;
        let dim_fifth = (root + 6) % 12;
        let aug_fifth = (root + 8) % 12;
        if scale_pcs.contains(&third) && scale_pcs.contains(&fifth) {
            triads.push((root, ChordQuality::Major));
        } else if scale_pcs.contains(&minor_third) && scale_pcs.contains(&fifth) {
            triads.push((root, ChordQuality::Minor));
        } else if scale_pcs.contains(&minor_third) && scale_pcs.contains(&dim_fifth) {
            triads.push((root, ChordQuality::Diminished));
        } else if scale_pcs.contains(&third) && scale_pcs.contains(&aug_fifth) {
            triads.push((root, ChordQuality::Augmented));
        }
    }
    Ok(triads)
}

#[cfg(test)]
mod tests;
