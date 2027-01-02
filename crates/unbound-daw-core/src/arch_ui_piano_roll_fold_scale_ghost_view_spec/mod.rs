use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PianoRollViewError {
    InvalidMidiNote(u8),
    InvalidVelocity(u8),
    InvalidChannel(u8),
    InvalidNoteDuration { note_id: u64 },
    InvalidViewportRange { tick_start: u64, tick_end: u64 },
    InvalidPitchRange { min_midi: u8, max_midi: u8 },
    InvalidRowHeight(String),
    InvalidZoom(String),
    InvalidTicksPerBeat(u64),
    InvalidViewportHeight(String),
    InvalidOpacity(String),
    InvalidReferencePitch(String),
    EmptyScaleIntervals,
    InvalidScaleInterval(u8),
    DuplicateNoteId(u64),
    DuplicateTrackId(u64),
    ConflictingTrackFilter(u64),
    InvalidGhostLimit { field: String, value: usize },
}

impl PianoRollViewError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiNote(n) => {
                format!("无效的 MIDI 音高值：{n}（允许范围 0..=127）")
            }
            Self::InvalidVelocity(v) => {
                format!("无效的音符力度值：{v}（允许范围 1..=127）")
            }
            Self::InvalidChannel(c) => {
                format!("无效的 MIDI 通道值：{c}（允许范围 0..=15）")
            }
            Self::InvalidNoteDuration { note_id } => {
                format!("音符 {note_id} 的时值必须大于 0 刻度")
            }
            Self::InvalidViewportRange {
                tick_start,
                tick_end,
            } => {
                format!("视口时间范围无效：起始刻度 {tick_start} 必须小于结束刻度 {tick_end}")
            }
            Self::InvalidPitchRange { min_midi, max_midi } => {
                format!(
                    "视口音高范围无效：最低音高 {min_midi} 不能高于最高音高 {max_midi}，且均须在 0..=127 内"
                )
            }
            Self::InvalidRowHeight(raw) => {
                format!("行高参数无效：{raw}（须为有限正数且在 4.0..=128.0 像素之间）")
            }
            Self::InvalidZoom(raw) => {
                format!("水平缩放参数无效：{raw}（每拍像素数须为有限正数）")
            }
            Self::InvalidTicksPerBeat(tpb) => {
                format!("每拍刻度数无效：{tpb}（须大于 0）")
            }
            Self::InvalidViewportHeight(raw) => {
                format!("视口高度无效：{raw}（须为非负有限数）")
            }
            Self::InvalidOpacity(raw) => {
                format!("不透明度参数无效：{raw}（须为有限数且在 0.0..=1.0 之间）")
            }
            Self::InvalidReferencePitch(raw) => {
                format!("基准音高 A4 频率无效：{raw}（须为有限正数）")
            }
            Self::EmptyScaleIntervals => "自定义音阶的音程集合不能为空".to_string(),
            Self::InvalidScaleInterval(iv) => {
                format!("音阶音程偏移无效：{iv}（允许范围 0..=11）")
            }
            Self::DuplicateNoteId(id) => format!("存在重复的音符标识：{id}"),
            Self::DuplicateTrackId(id) => format!("存在重复的轨道标识：{id}"),
            Self::ConflictingTrackFilter(id) => {
                format!("轨道 {id} 同时出现在幽灵音符白名单与黑名单中")
            }
            Self::InvalidGhostLimit { field, value } => {
                format!("幽灵音符限制参数 {field} 无效：{value}（必须大于 0）")
            }
        }
    }
}

impl fmt::Display for PianoRollViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for PianoRollViewError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub fn from_index(index: u8) -> Self {
        match index % 12 {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn from_midi(midi: u8) -> Self {
        Self::from_index(midi)
    }

    pub fn as_index(self) -> u8 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub fn label_sharp(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "G#",
            Self::A => "A",
            Self::As => "A#",
            Self::B => "B",
        }
    }

    pub fn label_flat(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "Db",
            Self::D => "D",
            Self::Ds => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "Gb",
            Self::G => "G",
            Self::Gs => "Ab",
            Self::A => "A",
            Self::As => "Bb",
            Self::B => "B",
        }
    }

    pub fn is_black_key(self) -> bool {
        matches!(self, Self::Cs | Self::Ds | Self::Fs | Self::Gs | Self::As)
    }

    pub fn transpose(self, semitones: i8) -> Self {
        let base = i16::from(self.as_index());
        let shifted = (base + i16::from(semitones)).rem_euclid(12);
        Self::from_index(shifted as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNote(u8);

impl MidiNote {
    pub fn new(value: u8) -> Result<Self, PianoRollViewError> {
        if value > 127 {
            return Err(PianoRollViewError::InvalidMidiNote(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn pitch_class(self) -> PitchClass {
        PitchClass::from_midi(self.0)
    }

    pub fn octave(self) -> i8 {
        (self.0 as i8) / 12 - 1
    }

    pub fn format_name(self, use_flats: bool) -> String {
        let name = if use_flats {
            self.pitch_class().label_flat()
        } else {
            self.pitch_class().label_sharp()
        };
        format!("{name}{}", self.octave())
    }

    pub fn frequency_hz(self, a4_hz: f64) -> Result<f64, PianoRollViewError> {
        if !a4_hz.is_finite() || a4_hz <= 0.0 {
            return Err(PianoRollViewError::InvalidReferencePitch(format!(
                "{a4_hz}"
            )));
        }
        let semitone_delta = f64::from(self.0) - 69.0;
        Ok(a4_hz * 2.0_f64.powf(semitone_delta / 12.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    WholeTone,
    Chromatic,
    Custom,
}

impl ScaleKind {
    pub fn display_name_zh(self) -> &'static str {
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
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::Chromatic => "半音阶",
            Self::Custom => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapPreference {
    NearestDown,
    NearestUp,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleDefinition {
    pub root: PitchClass,
    pub kind: ScaleKind,
    pub intervals: BTreeSet<u8>,
}

impl ScaleDefinition {
    pub fn preset(root: PitchClass, kind: ScaleKind) -> Self {
        let raw: &[u8] = match kind {
            ScaleKind::Major => &[0, 2, 4, 5, 7, 9, 11],
            ScaleKind::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            ScaleKind::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            ScaleKind::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            ScaleKind::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            ScaleKind::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            ScaleKind::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            ScaleKind::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            ScaleKind::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            ScaleKind::PentatonicMajor => &[0, 2, 4, 7, 9],
            ScaleKind::PentatonicMinor => &[0, 3, 5, 7, 10],
            ScaleKind::Blues => &[0, 3, 5, 6, 7, 10],
            ScaleKind::WholeTone => &[0, 2, 4, 6, 8, 10],
            ScaleKind::Chromatic | ScaleKind::Custom => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        };
        let mut intervals = BTreeSet::new();
        for &iv in raw {
            intervals.insert(iv);
        }
        Self {
            root,
            kind,
            intervals,
        }
    }

    pub fn custom(root: PitchClass, intervals: BTreeSet<u8>) -> Result<Self, PianoRollViewError> {
        if intervals.is_empty() {
            return Err(PianoRollViewError::EmptyScaleIntervals);
        }
        for &iv in &intervals {
            if iv >= 12 {
                return Err(PianoRollViewError::InvalidScaleInterval(iv));
            }
        }
        Ok(Self {
            root,
            kind: ScaleKind::Custom,
            intervals,
        })
    }

    pub fn validate(&self) -> Result<(), PianoRollViewError> {
        if self.intervals.is_empty() {
            return Err(PianoRollViewError::EmptyScaleIntervals);
        }
        for &iv in &self.intervals {
            if iv >= 12 {
                return Err(PianoRollViewError::InvalidScaleInterval(iv));
            }
        }
        Ok(())
    }

    pub fn contains_pitch_class(&self, pc: PitchClass) -> bool {
        let offset = (i16::from(pc.as_index()) - i16::from(self.root.as_index())).rem_euclid(12);
        self.intervals.contains(&(offset as u8))
    }

    pub fn contains_midi(&self, midi: u8) -> bool {
        if midi > 127 {
            return false;
        }
        self.contains_pitch_class(PitchClass::from_midi(midi))
    }

    pub fn degree_of(&self, pc: PitchClass) -> Option<usize> {
        let offset =
            (i16::from(pc.as_index()) - i16::from(self.root.as_index())).rem_euclid(12) as u8;
        self.intervals
            .iter()
            .position(|&iv| iv == offset)
            .map(|idx| idx + 1)
    }

    pub fn in_scale_midi_notes(&self, min_midi: u8, max_midi: u8) -> Vec<u8> {
        let hi = max_midi.min(127);
        if min_midi > hi {
            return Vec::new();
        }
        let mut notes = Vec::new();
        for midi in min_midi..=hi {
            if self.contains_midi(midi) {
                notes.push(midi);
            }
        }
        notes
    }

    pub fn snap_note(&self, note: MidiNote, preference: SnapPreference) -> MidiNote {
        let val = note.value();
        if self.contains_midi(val) || self.intervals.is_empty() {
            return note;
        }
        let mut lower: Option<u8> = None;
        for d in 1..=12u8 {
            if val >= d {
                let candidate = val - d;
                if self.contains_midi(candidate) {
                    lower = Some(candidate);
                    break;
                }
            }
        }
        let mut upper: Option<u8> = None;
        for d in 1..=12u8 {
            let candidate = val.saturating_add(d);
            if candidate <= 127 && candidate != val && self.contains_midi(candidate) {
                upper = Some(candidate);
                break;
            }
        }
        let chosen = match (lower, upper) {
            (Some(lo), Some(hi)) => match preference {
                SnapPreference::Floor => lo,
                SnapPreference::Ceil => hi,
                SnapPreference::NearestDown => {
                    if val - lo <= hi - val {
                        lo
                    } else {
                        hi
                    }
                }
                SnapPreference::NearestUp => {
                    if hi - val <= val - lo {
                        hi
                    } else {
                        lo
                    }
                }
            },
            (Some(lo), None) => lo,
            (None, Some(hi)) => hi,
            (None, None) => val,
        };
        MidiNote(chosen)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEvent {
    pub id: u64,
    pub track_id: u64,
    pub clip_id: u64,
    pub pitch: MidiNote,
    pub start_tick: u64,
    pub duration_tick: u64,
    pub velocity: u8,
    pub muted: bool,
    pub channel: u8,
}

impl NoteEvent {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_tick)
    }

    pub fn validate(&self) -> Result<(), PianoRollViewError> {
        if self.duration_tick == 0 {
            return Err(PianoRollViewError::InvalidNoteDuration { note_id: self.id });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(PianoRollViewError::InvalidVelocity(self.velocity));
        }
        if self.channel > 15 {
            return Err(PianoRollViewError::InvalidChannel(self.channel));
        }
        Ok(())
    }

    pub fn overlaps_time(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick() && other.start_tick < self.end_tick()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVisualStyle {
    pub track_id: u64,
    pub name: String,
    pub color_rgb: (u8, u8, u8),
    pub order_index: u32,
    pub visible: bool,
    pub editable_as_ghost: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GhostOverlapState {
    None,
    OctaveDoubling,
    DissonantMinorSecond,
    UnisonWithPrimary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldMode {
    Unfolded,
    FoldToScale { include_used_notes: bool },
    FoldToUsedNotes { include_ghost_notes: bool },
    FoldToScaleOrUsed { include_ghost_notes: bool },
    FoldCustomWhitelist(BTreeSet<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhostColorMode {
    SourceTrackTint,
    UnifiedMutedTint,
    HarmonicHighlight,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GhostFilterPolicy {
    pub enabled: bool,
    pub include_muted_tracks: bool,
    pub include_muted_notes: bool,
    pub whitelist_tracks: BTreeSet<u64>,
    pub blacklist_tracks: BTreeSet<u64>,
    pub max_tracks: usize,
    pub max_notes: usize,
    pub opacity: f64,
    pub min_opacity: f64,
    pub color_mode: GhostColorMode,
    pub hide_out_of_scale: bool,
    pub highlight_conflicts: bool,
}

impl GhostFilterPolicy {
    pub fn validate(&self) -> Result<(), PianoRollViewError> {
        if self.max_tracks == 0 {
            return Err(PianoRollViewError::InvalidGhostLimit {
                field: "max_tracks".to_string(),
                value: 0,
            });
        }
        if self.max_notes == 0 {
            return Err(PianoRollViewError::InvalidGhostLimit {
                field: "max_notes".to_string(),
                value: 0,
            });
        }
        if !self.opacity.is_finite() || self.opacity < 0.0 || self.opacity > 1.0 {
            return Err(PianoRollViewError::InvalidOpacity(format!(
                "{}",
                self.opacity
            )));
        }
        if !self.min_opacity.is_finite() || self.min_opacity < 0.0 || self.min_opacity > 1.0 {
            return Err(PianoRollViewError::InvalidOpacity(format!(
                "{}",
                self.min_opacity
            )));
        }
        if let Some(&conflict) = self
            .whitelist_tracks
            .intersection(&self.blacklist_tracks)
            .next()
        {
            return Err(PianoRollViewError::ConflictingTrackFilter(conflict));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewViewport {
    pub tick_start: u64,
    pub tick_end: u64,
    pub min_midi: u8,
    pub max_midi: u8,
    pub row_height_px: f64,
    pub pixels_per_beat: f64,
    pub ticks_per_beat: u64,
    pub vertical_scroll_px: f64,
    pub viewport_height_px: f64,
    pub use_flat_labels: bool,
}

impl ViewViewport {
    pub fn validate(&self) -> Result<(), PianoRollViewError> {
        if self.tick_start >= self.tick_end {
            return Err(PianoRollViewError::InvalidViewportRange {
                tick_start: self.tick_start,
                tick_end: self.tick_end,
            });
        }
        if self.min_midi > 127 || self.max_midi > 127 || self.min_midi > self.max_midi {
            return Err(PianoRollViewError::InvalidPitchRange {
                min_midi: self.min_midi,
                max_midi: self.max_midi,
            });
        }
        if !self.row_height_px.is_finite() || self.row_height_px < 4.0 || self.row_height_px > 128.0
        {
            return Err(PianoRollViewError::InvalidRowHeight(format!(
                "{}",
                self.row_height_px
            )));
        }
        if !self.pixels_per_beat.is_finite() || self.pixels_per_beat <= 0.0 {
            return Err(PianoRollViewError::InvalidZoom(format!(
                "{}",
                self.pixels_per_beat
            )));
        }
        if self.ticks_per_beat == 0 {
            return Err(PianoRollViewError::InvalidTicksPerBeat(0));
        }
        if !self.viewport_height_px.is_finite() || self.viewport_height_px < 0.0 {
            return Err(PianoRollViewError::InvalidViewportHeight(format!(
                "{}",
                self.viewport_height_px
            )));
        }
        Ok(())
    }

    pub fn tick_to_x(&self, tick: u64) -> f64 {
        let delta = tick as f64 - self.tick_start as f64;
        (delta / self.ticks_per_beat as f64) * self.pixels_per_beat
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollViewConfig {
    pub fold_mode: FoldMode,
    pub scale: ScaleDefinition,
    pub ghost: GhostFilterPolicy,
    pub viewport: ViewViewport,
    pub primary_color_rgb: (u8, u8, u8),
    pub ghost_unified_rgb: (u8, u8, u8),
    pub conflict_color_rgb: (u8, u8, u8),
    pub show_out_of_scale_dimmed: bool,
    pub out_of_scale_opacity: f64,
}

impl PianoRollViewConfig {
    pub fn validate(&self) -> Result<(), PianoRollViewError> {
        self.scale.validate()?;
        self.ghost.validate()?;
        self.viewport.validate()?;
        if !self.out_of_scale_opacity.is_finite()
            || self.out_of_scale_opacity < 0.0
            || self.out_of_scale_opacity > 1.0
        {
            return Err(PianoRollViewError::InvalidOpacity(format!(
                "{}",
                self.out_of_scale_opacity
            )));
        }
        if let FoldMode::FoldCustomWhitelist(ref set) = self.fold_mode {
            for &midi in set {
                if midi > 127 {
                    return Err(PianoRollViewError::InvalidMidiNote(midi));
                }
            }
        }
        Ok(())
    }
}

pub fn default_view_config() -> PianoRollViewConfig {
    PianoRollViewConfig {
        fold_mode: FoldMode::Unfolded,
        scale: ScaleDefinition::preset(PitchClass::C, ScaleKind::Major),
        ghost: GhostFilterPolicy {
            enabled: true,
            include_muted_tracks: false,
            include_muted_notes: false,
            whitelist_tracks: BTreeSet::new(),
            blacklist_tracks: BTreeSet::new(),
            max_tracks: 8,
            max_notes: 512,
            opacity: 0.35,
            min_opacity: 0.12,
            color_mode: GhostColorMode::SourceTrackTint,
            hide_out_of_scale: false,
            highlight_conflicts: true,
        },
        viewport: ViewViewport {
            tick_start: 0,
            tick_end: 3840,
            min_midi: 36,
            max_midi: 84,
            row_height_px: 16.0,
            pixels_per_beat: 64.0,
            ticks_per_beat: 480,
            vertical_scroll_px: 0.0,
            viewport_height_px: 640.0,
            use_flat_labels: false,
        },
        primary_color_rgb: (64, 180, 255),
        ghost_unified_rgb: (140, 150, 165),
        conflict_color_rgb: (255, 96, 84),
        show_out_of_scale_dimmed: true,
        out_of_scale_opacity: 0.55,
    }
}

pub fn strict_scale_compose_config(root: PitchClass, kind: ScaleKind) -> PianoRollViewConfig {
    let mut cfg = default_view_config();
    cfg.fold_mode = FoldMode::FoldToScale {
        include_used_notes: false,
    };
    cfg.scale = ScaleDefinition::preset(root, kind);
    cfg.ghost.hide_out_of_scale = true;
    cfg.show_out_of_scale_dimmed = false;
    cfg
}

pub fn arrangement_ghost_review_config() -> PianoRollViewConfig {
    let mut cfg = default_view_config();
    cfg.fold_mode = FoldMode::FoldToScaleOrUsed {
        include_ghost_notes: true,
    };
    cfg.ghost.color_mode = GhostColorMode::HarmonicHighlight;
    cfg.ghost.highlight_conflicts = true;
    cfg.ghost.max_tracks = 16;
    cfg.ghost.max_notes = 1024;
    cfg
}

pub fn compact_used_notes_config(include_ghost_notes: bool) -> PianoRollViewConfig {
    let mut cfg = default_view_config();
    cfg.fold_mode = FoldMode::FoldToUsedNotes {
        include_ghost_notes,
    };
    cfg.viewport.row_height_px = 20.0;
    cfg
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldRow {
    pub row_index: usize,
    pub midi_note: u8,
    pub pitch_class: PitchClass,
    pub octave: i8,
    pub label: String,
    pub in_scale: bool,
    pub is_root: bool,
    pub is_black_key: bool,
    pub has_primary_notes: bool,
    pub has_ghost_notes: bool,
    pub y_top_px: f64,
    pub height_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldMapping {
    midi_to_row: BTreeMap<u8, usize>,
    row_to_midi: Vec<u8>,
    row_height_px: f64,
    hidden_note_count: usize,
}

impl FoldMapping {
    pub fn row_for_midi(&self, midi: u8) -> Option<usize> {
        self.midi_to_row.get(&midi).copied()
    }

    pub fn midi_for_row(&self, row_index: usize) -> Option<u8> {
        self.row_to_midi.get(row_index).copied()
    }

    pub fn row_count(&self) -> usize {
        self.row_to_midi.len()
    }

    pub fn total_height_px(&self) -> f64 {
        self.row_to_midi.len() as f64 * self.row_height_px
    }

    pub fn hidden_note_count(&self) -> usize {
        self.hidden_note_count
    }

    pub fn hit_test_y(&self, y_px: f64) -> Option<u8> {
        if !y_px.is_finite() || y_px < 0.0 || self.row_to_midi.is_empty() {
            return None;
        }
        let idx = (y_px / self.row_height_px).floor() as usize;
        self.midi_for_row(idx)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedNoteRect {
    pub note_id: u64,
    pub track_id: u64,
    pub clip_id: u64,
    pub pitch: u8,
    pub row_index: usize,
    pub x_px: f64,
    pub y_px: f64,
    pub width_px: f64,
    pub height_px: f64,
    pub velocity: u8,
    pub opacity: f64,
    pub color_rgb: (u8, u8, u8),
    pub is_ghost: bool,
    pub in_scale: bool,
    pub is_muted: bool,
    pub overlap_state: GhostOverlapState,
    pub clickable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollViewPlan {
    pub rows: Vec<FoldRow>,
    pub mapping: FoldMapping,
    pub primary_rects: Vec<RenderedNoteRect>,
    pub ghost_rects: Vec<RenderedNoteRect>,
    pub hidden_primary_notes: usize,
    pub hidden_ghost_notes: usize,
    pub truncated_ghost_notes: usize,
    pub conflict_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewAuditReport {
    pub passed: bool,
    pub total_rows: usize,
    pub primary_visible: usize,
    pub ghost_visible: usize,
    pub out_of_scale_primary: usize,
    pub out_of_scale_ghost: usize,
    pub conflict_count: usize,
    pub warnings: Vec<String>,
}

fn validate_notes_unique(
    notes: &[NoteEvent],
    seen: &mut BTreeSet<u64>,
) -> Result<(), PianoRollViewError> {
    for note in notes {
        note.validate()?;
        if !seen.insert(note.id) {
            return Err(PianoRollViewError::DuplicateNoteId(note.id));
        }
    }
    Ok(())
}

fn build_track_map(
    tracks: &[TrackVisualStyle],
) -> Result<BTreeMap<u64, &TrackVisualStyle>, PianoRollViewError> {
    let mut map = BTreeMap::new();
    for track in tracks {
        if map.contains_key(&track.track_id) {
            return Err(PianoRollViewError::DuplicateTrackId(track.track_id));
        }
        map.insert(track.track_id, track);
    }
    Ok(map)
}

fn note_in_viewport_time(note: &NoteEvent, vp: &ViewViewport) -> bool {
    note.start_tick < vp.tick_end && note.end_tick() > vp.tick_start
}

fn classify_ghost_overlap(ghost: &NoteEvent, primary_notes: &[&NoteEvent]) -> GhostOverlapState {
    let mut worst = GhostOverlapState::None;
    for primary in primary_notes {
        if !ghost.overlaps_time(primary) {
            continue;
        }
        let g = ghost.pitch.value();
        let p = primary.pitch.value();
        let diff = g.abs_diff(p);
        let state = if diff == 0 {
            GhostOverlapState::UnisonWithPrimary
        } else if diff == 1 || diff == 11 {
            GhostOverlapState::DissonantMinorSecond
        } else if diff.is_multiple_of(12) {
            GhostOverlapState::OctaveDoubling
        } else {
            GhostOverlapState::None
        };
        if state > worst {
            worst = state;
        }
    }
    worst
}

fn compute_fnv1a_step(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x1000_0000_01b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(prime);
    }
}

pub fn compute_view_fingerprint(
    rows: &[FoldRow],
    primary_rects: &[RenderedNoteRect],
    ghost_rects: &[RenderedNoteRect],
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for row in rows {
        compute_fnv1a_step(&mut hash, &row.row_index.to_le_bytes());
        compute_fnv1a_step(&mut hash, &[row.midi_note, u8::from(row.in_scale)]);
    }
    for rect in primary_rects.iter().chain(ghost_rects.iter()) {
        compute_fnv1a_step(&mut hash, &rect.note_id.to_le_bytes());
        compute_fnv1a_step(&mut hash, &rect.track_id.to_le_bytes());
        compute_fnv1a_step(&mut hash, &[rect.pitch, u8::from(rect.is_ghost)]);
        compute_fnv1a_step(&mut hash, &rect.row_index.to_le_bytes());
        compute_fnv1a_step(&mut hash, &rect.x_px.to_bits().to_le_bytes());
        compute_fnv1a_step(&mut hash, &rect.width_px.to_bits().to_le_bytes());
    }
    hash
}

pub fn verify_view_fingerprint(plan: &PianoRollViewPlan) -> bool {
    compute_view_fingerprint(&plan.rows, &plan.primary_rects, &plan.ghost_rects) == plan.fingerprint
}

pub fn build_piano_roll_view_plan(
    config: &PianoRollViewConfig,
    tracks: &[TrackVisualStyle],
    primary_notes: &[NoteEvent],
    ghost_notes: &[NoteEvent],
) -> Result<PianoRollViewPlan, PianoRollViewError> {
    config.validate()?;
    let mut seen_note_ids = BTreeSet::new();
    validate_notes_unique(primary_notes, &mut seen_note_ids)?;
    validate_notes_unique(ghost_notes, &mut seen_note_ids)?;
    let track_map = build_track_map(tracks)?;

    let vp = &config.viewport;
    let visible_primary: Vec<&NoteEvent> = primary_notes
        .iter()
        .filter(|n| note_in_viewport_time(n, vp))
        .collect();

    let mut allowed_ghost_tracks = BTreeSet::new();
    if config.ghost.enabled {
        let mut candidates: Vec<&TrackVisualStyle> = tracks
            .iter()
            .filter(|t| t.visible && t.editable_as_ghost)
            .filter(|t| config.ghost.include_muted_tracks || !t.muted)
            .filter(|t| {
                config.ghost.whitelist_tracks.is_empty()
                    || config.ghost.whitelist_tracks.contains(&t.track_id)
            })
            .filter(|t| !config.ghost.blacklist_tracks.contains(&t.track_id))
            .collect();
        candidates.sort_by_key(|t| (t.order_index, t.track_id));
        for t in candidates.into_iter().take(config.ghost.max_tracks) {
            allowed_ghost_tracks.insert(t.track_id);
        }
    }

    let mut filtered_ghost: Vec<&NoteEvent> = Vec::new();
    let mut hidden_ghost_notes = 0usize;
    if config.ghost.enabled {
        for note in ghost_notes {
            if !note_in_viewport_time(note, vp) {
                hidden_ghost_notes += 1;
                continue;
            }
            if !allowed_ghost_tracks.contains(&note.track_id) {
                hidden_ghost_notes += 1;
                continue;
            }
            if !config.ghost.include_muted_notes && note.muted {
                hidden_ghost_notes += 1;
                continue;
            }
            if config.ghost.hide_out_of_scale && !config.scale.contains_midi(note.pitch.value()) {
                hidden_ghost_notes += 1;
                continue;
            }
            filtered_ghost.push(note);
        }
    } else {
        hidden_ghost_notes = ghost_notes.len();
    }

    filtered_ghost.sort_by_key(|n| (n.start_tick, n.pitch.value(), n.track_id, n.id));
    let mut truncated_ghost_notes = 0usize;
    if filtered_ghost.len() > config.ghost.max_notes {
        truncated_ghost_notes = filtered_ghost.len() - config.ghost.max_notes;
        filtered_ghost.truncate(config.ghost.max_notes);
    }

    let mut primary_pitches = BTreeSet::new();
    for n in &visible_primary {
        let p = n.pitch.value();
        if p >= vp.min_midi && p <= vp.max_midi {
            primary_pitches.insert(p);
        }
    }
    let mut ghost_pitches = BTreeSet::new();
    for n in &filtered_ghost {
        let p = n.pitch.value();
        if p >= vp.min_midi && p <= vp.max_midi {
            ghost_pitches.insert(p);
        }
    }

    let mut visible_midi_set = BTreeSet::new();
    match &config.fold_mode {
        FoldMode::Unfolded => {
            for midi in vp.min_midi..=vp.max_midi {
                visible_midi_set.insert(midi);
            }
        }
        FoldMode::FoldToScale { include_used_notes } => {
            for midi in config.scale.in_scale_midi_notes(vp.min_midi, vp.max_midi) {
                visible_midi_set.insert(midi);
            }
            if *include_used_notes {
                for &p in &primary_pitches {
                    visible_midi_set.insert(p);
                }
            }
        }
        FoldMode::FoldToUsedNotes {
            include_ghost_notes,
        } => {
            for &p in &primary_pitches {
                visible_midi_set.insert(p);
            }
            if *include_ghost_notes {
                for &p in &ghost_pitches {
                    visible_midi_set.insert(p);
                }
            }
        }
        FoldMode::FoldToScaleOrUsed {
            include_ghost_notes,
        } => {
            for midi in config.scale.in_scale_midi_notes(vp.min_midi, vp.max_midi) {
                visible_midi_set.insert(midi);
            }
            for &p in &primary_pitches {
                visible_midi_set.insert(p);
            }
            if *include_ghost_notes {
                for &p in &ghost_pitches {
                    visible_midi_set.insert(p);
                }
            }
        }
        FoldMode::FoldCustomWhitelist(custom) => {
            for &p in custom {
                if p >= vp.min_midi && p <= vp.max_midi {
                    visible_midi_set.insert(p);
                }
            }
        }
    }

    let total_range_notes = usize::from(vp.max_midi - vp.min_midi) + 1;
    let hidden_note_count = total_range_notes.saturating_sub(visible_midi_set.len());

    let mut row_to_midi: Vec<u8> = visible_midi_set.into_iter().rev().collect();
    let mut midi_to_row = BTreeMap::new();
    let mut rows = Vec::with_capacity(row_to_midi.len());

    for (row_index, &midi) in row_to_midi.iter().enumerate() {
        midi_to_row.insert(midi, row_index);
        let note_obj = MidiNote(midi);
        let pc = note_obj.pitch_class();
        rows.push(FoldRow {
            row_index,
            midi_note: midi,
            pitch_class: pc,
            octave: note_obj.octave(),
            label: note_obj.format_name(vp.use_flat_labels),
            in_scale: config.scale.contains_pitch_class(pc),
            is_root: pc == config.scale.root,
            is_black_key: pc.is_black_key(),
            has_primary_notes: primary_pitches.contains(&midi),
            has_ghost_notes: ghost_pitches.contains(&midi),
            y_top_px: row_index as f64 * vp.row_height_px,
            height_px: vp.row_height_px,
        });
    }

    row_to_midi.shrink_to_fit();
    let mapping = FoldMapping {
        midi_to_row,
        row_to_midi,
        row_height_px: vp.row_height_px,
        hidden_note_count,
    };

    let mut primary_rects = Vec::new();
    let mut hidden_primary_notes = 0usize;
    for note in &visible_primary {
        let Some(row_index) = mapping.row_for_midi(note.pitch.value()) else {
            hidden_primary_notes += 1;
            continue;
        };
        let in_scale = config.scale.contains_midi(note.pitch.value());
        let x_start = vp.tick_to_x(note.start_tick.max(vp.tick_start));
        let x_end = vp.tick_to_x(note.end_tick().min(vp.tick_end));
        let width = (x_end - x_start).max(1.0);
        let opacity = if note.muted {
            0.3
        } else if !in_scale && config.show_out_of_scale_dimmed {
            config.out_of_scale_opacity
        } else {
            1.0
        };
        let color = track_map
            .get(&note.track_id)
            .map(|t| t.color_rgb)
            .unwrap_or(config.primary_color_rgb);
        primary_rects.push(RenderedNoteRect {
            note_id: note.id,
            track_id: note.track_id,
            clip_id: note.clip_id,
            pitch: note.pitch.value(),
            row_index,
            x_px: x_start,
            y_px: row_index as f64 * vp.row_height_px,
            width_px: width,
            height_px: vp.row_height_px,
            velocity: note.velocity,
            opacity,
            color_rgb: color,
            is_ghost: false,
            in_scale,
            is_muted: note.muted,
            overlap_state: GhostOverlapState::None,
            clickable: true,
        });
    }
    primary_rects.sort_by_key(|r| (r.row_index, r.x_px.to_bits(), r.note_id));

    let mut ghost_rects = Vec::new();
    let mut conflict_count = 0usize;
    for note in &filtered_ghost {
        let Some(row_index) = mapping.row_for_midi(note.pitch.value()) else {
            hidden_ghost_notes += 1;
            continue;
        };
        let in_scale = config.scale.contains_midi(note.pitch.value());
        let overlap_state = if config.ghost.highlight_conflicts {
            classify_ghost_overlap(note, &visible_primary)
        } else {
            GhostOverlapState::None
        };
        if matches!(
            overlap_state,
            GhostOverlapState::DissonantMinorSecond | GhostOverlapState::UnisonWithPrimary
        ) {
            conflict_count += 1;
        }
        let x_start = vp.tick_to_x(note.start_tick.max(vp.tick_start));
        let x_end = vp.tick_to_x(note.end_tick().min(vp.tick_end));
        let width = (x_end - x_start).max(1.0);
        let base_color = track_map
            .get(&note.track_id)
            .map(|t| t.color_rgb)
            .unwrap_or(config.ghost_unified_rgb);
        let color = match config.ghost.color_mode {
            GhostColorMode::SourceTrackTint => base_color,
            GhostColorMode::UnifiedMutedTint => config.ghost_unified_rgb,
            GhostColorMode::HarmonicHighlight => {
                if overlap_state == GhostOverlapState::DissonantMinorSecond {
                    config.conflict_color_rgb
                } else {
                    base_color
                }
            }
        };
        let opacity = config
            .ghost
            .opacity
            .max(config.ghost.min_opacity)
            .clamp(0.0, 1.0);
        ghost_rects.push(RenderedNoteRect {
            note_id: note.id,
            track_id: note.track_id,
            clip_id: note.clip_id,
            pitch: note.pitch.value(),
            row_index,
            x_px: x_start,
            y_px: row_index as f64 * vp.row_height_px,
            width_px: width,
            height_px: vp.row_height_px,
            velocity: note.velocity,
            opacity,
            color_rgb: color,
            is_ghost: true,
            in_scale,
            is_muted: note.muted,
            overlap_state,
            clickable: false,
        });
    }
    ghost_rects.sort_by_key(|r| (r.row_index, r.x_px.to_bits(), r.note_id));

    let fingerprint = compute_view_fingerprint(&rows, &primary_rects, &ghost_rects);
    Ok(PianoRollViewPlan {
        rows,
        mapping,
        primary_rects,
        ghost_rects,
        hidden_primary_notes,
        hidden_ghost_notes,
        truncated_ghost_notes,
        conflict_count,
        fingerprint,
    })
}

pub fn audit_view_plan(plan: &PianoRollViewPlan) -> ViewAuditReport {
    let mut warnings = Vec::new();
    let out_of_scale_primary = plan.primary_rects.iter().filter(|r| !r.in_scale).count();
    let out_of_scale_ghost = plan.ghost_rects.iter().filter(|r| !r.in_scale).count();
    if !verify_view_fingerprint(plan) {
        warnings.push("视图指纹校验失败，渲染计划可能已被篡改".to_string());
    }
    if plan.truncated_ghost_notes > 0 {
        warnings.push(format!(
            "有 {} 个幽灵音符因超出单屏上限而被截断",
            plan.truncated_ghost_notes
        ));
    }
    if plan.conflict_count > 0 {
        warnings.push(format!(
            "检测到 {} 处主轨与幽灵轨音高冲突或同音重叠",
            plan.conflict_count
        ));
    }
    let passed = verify_view_fingerprint(plan) && plan.truncated_ghost_notes == 0;
    ViewAuditReport {
        passed,
        total_rows: plan.rows.len(),
        primary_visible: plan.primary_rects.len(),
        ghost_visible: plan.ghost_rects.len(),
        out_of_scale_primary,
        out_of_scale_ghost,
        conflict_count: plan.conflict_count,
        warnings,
    }
}

#[cfg(test)]
mod tests;
