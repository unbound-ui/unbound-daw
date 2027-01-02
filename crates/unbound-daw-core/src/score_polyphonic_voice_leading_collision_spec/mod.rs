use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceSlot {
    Voice1,
    Voice2,
    Voice3,
    Voice4,
}

impl VoiceSlot {
    pub fn index(self) -> usize {
        match self {
            Self::Voice1 => 0,
            Self::Voice2 => 1,
            Self::Voice3 => 2,
            Self::Voice4 => 3,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Voice1),
            1 => Some(Self::Voice2),
            2 => Some(Self::Voice3),
            3 => Some(Self::Voice4),
            _ => None,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Voice1 => "第一声部",
            Self::Voice2 => "第二声部",
            Self::Voice3 => "第三声部",
            Self::Voice4 => "第四声部",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDurationKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl NoteDurationKind {
    pub fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }

    pub fn is_open_notehead(self) -> bool {
        matches!(self, Self::Whole | Self::Half)
    }

    pub fn flag_count(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub fn glyph_width(self) -> f32 {
        match self {
            Self::DoubleFlat => 1.75,
            Self::Flat => 0.95,
            Self::Natural => 0.85,
            Self::Sharp => 1.05,
            Self::DoubleSharp => 1.15,
        }
    }

    pub fn vertical_extents(self) -> (f32, f32) {
        match self {
            Self::DoubleFlat => (1.85, 0.75),
            Self::Flat => (1.85, 0.75),
            Self::Natural => (1.35, 1.35),
            Self::Sharp => (1.50, 1.50),
            Self::DoubleSharp => (0.60, 0.60),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDecisionMode {
    Auto,
    ForceUp,
    ForceDown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffBoundingBox {
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
}

impl StaffBoundingBox {
    pub fn new(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Self {
        Self {
            min_x: min_x.min(max_x),
            max_x: min_x.max(max_x),
            min_y: min_y.min(max_y),
            max_y: min_y.max(max_y),
        }
    }

    pub fn width(self) -> f32 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> f32 {
        self.max_y - self.min_y
    }

    pub fn center_x(self) -> f32 {
        (self.min_x + self.max_x) * 0.5
    }

    pub fn center_y(self) -> f32 {
        (self.min_y + self.max_y) * 0.5
    }

    pub fn translated(self, dx: f32, dy: f32) -> Self {
        Self {
            min_x: self.min_x + dx,
            max_x: self.max_x + dx,
            min_y: self.min_y + dy,
            max_y: self.max_y + dy,
        }
    }

    pub fn intersects_with_padding(self, other: Self, padding: f32) -> bool {
        let eps = 1e-4_f32;
        let pad = padding.max(0.0);
        let sep_x = self.max_x + pad <= other.min_x + eps || other.max_x + pad <= self.min_x + eps;
        let sep_y = self.max_y + pad <= other.min_y + eps || other.max_y + pad <= self.min_y + eps;
        !(sep_x || sep_y)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            max_x: self.max_x.max(other.max_x),
            min_y: self.min_y.min(other.min_y),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceCollisionConfig {
    pub notehead_width: f32,
    pub whole_notehead_width: f32,
    pub notehead_height: f32,
    pub stem_thickness: f32,
    pub min_stem_length: f32,
    pub unison_split_gap: f32,
    pub second_stem_overlap: f32,
    pub accidental_gap: f32,
    pub accidental_notehead_gap: f32,
    pub dot_gap: f32,
    pub dot_spacing: f32,
    pub dot_radius: f32,
    pub collision_padding: f32,
    pub max_dots: u8,
    pub max_voices: usize,
}

impl Default for VoiceCollisionConfig {
    fn default() -> Self {
        Self {
            notehead_width: 1.18,
            whole_notehead_width: 1.68,
            notehead_height: 0.96,
            stem_thickness: 0.12,
            min_stem_length: 3.50,
            unison_split_gap: 0.16,
            second_stem_overlap: 0.10,
            accidental_gap: 0.24,
            accidental_notehead_gap: 0.30,
            dot_gap: 0.34,
            dot_spacing: 0.42,
            dot_radius: 0.18,
            collision_padding: 0.04,
            max_dots: 3,
            max_voices: 4,
        }
    }
}

impl VoiceCollisionConfig {
    pub fn validate(&self) -> Result<(), VoiceCollisionError> {
        let positive_fields = [
            ("符头宽度", self.notehead_width),
            ("全音符符头宽度", self.whole_notehead_width),
            ("符头高度", self.notehead_height),
            ("符干粗细", self.stem_thickness),
            ("最小符干长度", self.min_stem_length),
            ("附点半径", self.dot_radius),
            ("附点间距", self.dot_spacing),
        ];
        for (label, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(VoiceCollisionError::InvalidConfigValue {
                    field: label.to_string(),
                    reason: "必须为大于零的有限浮点数".to_string(),
                });
            }
        }
        let non_negative_fields = [
            ("同度拆分间隙", self.unison_split_gap),
            ("二度符干微调量", self.second_stem_overlap),
            ("变音记号列间隙", self.accidental_gap),
            ("变音记号与符头间隙", self.accidental_notehead_gap),
            ("附点起始间隙", self.dot_gap),
            ("碰撞检测安全边距", self.collision_padding),
        ];
        for (label, value) in non_negative_fields {
            if !value.is_finite() || value < 0.0 {
                return Err(VoiceCollisionError::InvalidConfigValue {
                    field: label.to_string(),
                    reason: "必须为非负有限浮点数".to_string(),
                });
            }
        }
        if self.second_stem_overlap >= self.notehead_width * 0.5 {
            return Err(VoiceCollisionError::InvalidConfigValue {
                field: "二度符干微调量".to_string(),
                reason: "不能达到或超过符头宽度的一半".to_string(),
            });
        }
        if self.max_voices < 2 || self.max_voices > 4 {
            return Err(VoiceCollisionError::InvalidConfigValue {
                field: "最大声部数".to_string(),
                reason: "单谱表多声部上限必须在 2 到 4 之间".to_string(),
            });
        }
        if self.max_dots == 0 || self.max_dots > 3 {
            return Err(VoiceCollisionError::InvalidConfigValue {
                field: "最大附点数".to_string(),
                reason: "附点数上限必须在 1 到 3 之间".to_string(),
            });
        }
        Ok(())
    }

    pub fn notehead_width_for(&self, duration: NoteDurationKind) -> f32 {
        match duration {
            NoteDurationKind::Whole => self.whole_notehead_width,
            _ => self.notehead_width,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceCollisionError {
    InvalidConfigValue {
        field: String,
        reason: String,
    },
    EmptyNoteColumn {
        tick: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicatePitchInVoice {
        voice: VoiceSlot,
        staff_step: i16,
    },
    TooManyVoices {
        active_voices: usize,
        max_voices: usize,
    },
    DotCountOutOfRange {
        note_id: u64,
        dots: u8,
        max_dots: u8,
    },
    NonMonotonicFrameTick {
        previous_tick: u64,
        current_tick: u64,
    },
    LayoutCollisionDetected {
        kind: String,
        first_note_id: u64,
        second_note_id: u64,
    },
}

impl fmt::Display for VoiceCollisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfigValue { field, reason } => {
                write!(f, "排版配置参数“{}”无效：{}", field, reason)
            }
            Self::EmptyNoteColumn { tick } => {
                write!(f, "拍点 {} 的音符列为空，无法执行多声部碰撞排版", tick)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识 {}", note_id)
            }
            Self::DuplicatePitchInVoice { voice, staff_step } => {
                write!(
                    f,
                    "{}在同一拍点存在重复音位（线间步值 {}）",
                    voice.display_label(),
                    staff_step
                )
            }
            Self::TooManyVoices {
                active_voices,
                max_voices,
            } => {
                write!(
                    f,
                    "当前拍点包含 {} 个声部，超过单谱表允许的最大声部数 {}",
                    active_voices, max_voices
                )
            }
            Self::DotCountOutOfRange {
                note_id,
                dots,
                max_dots,
            } => {
                write!(
                    f,
                    "音符 {} 的附点数 {} 超过允许上限 {}",
                    note_id, dots, max_dots
                )
            }
            Self::NonMonotonicFrameTick {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "声部进行时间序列非严格递增：前拍点 {} 不小于当前拍点 {}",
                    previous_tick, current_tick
                )
            }
            Self::LayoutCollisionDetected {
                kind,
                first_note_id,
                second_note_id,
            } => {
                write!(
                    f,
                    "排版后仍检测到{}碰撞：音符 {} 与音符 {} 的避让盒存在重叠",
                    kind, first_note_id, second_note_id
                )
            }
        }
    }
}

impl std::error::Error for VoiceCollisionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceNoteInput {
    pub note_id: u64,
    pub voice: VoiceSlot,
    pub staff_step: i16,
    pub duration: NoteDurationKind,
    pub dots: u8,
    pub accidental: Option<AccidentalKind>,
    pub stem_preference: StemDecisionMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceColumnInput {
    pub tick: u64,
    pub notes: Vec<VoiceNoteInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteheadOffsetReason {
    None,
    SameVoiceSecond,
    CrossVoiceUnisonShared,
    CrossVoiceUnisonSplit,
    CrossVoiceSecondOffset,
    MultiVoiceClusterShift,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedNotehead {
    pub note_id: u64,
    pub voice: VoiceSlot,
    pub staff_step: i16,
    pub duration: NoteDurationKind,
    pub stem_direction: StemDirection,
    pub x_offset: f32,
    pub y_center: f32,
    pub shared_with_note_id: Option<u64>,
    pub offset_reason: NoteheadOffsetReason,
    pub bbox: StaffBoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedStem {
    pub voice: VoiceSlot,
    pub direction: StemDirection,
    pub x_center: f32,
    pub start_y: f32,
    pub end_y: f32,
    pub bbox: StaffBoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedDot {
    pub note_id: u64,
    pub voice: VoiceSlot,
    pub dot_index: u8,
    pub x_center: f32,
    pub y_center: f32,
    pub shifted_from_default: bool,
    pub bbox: StaffBoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedAccidental {
    pub note_id: u64,
    pub voice: VoiceSlot,
    pub kind: AccidentalKind,
    pub column_index: usize,
    pub x_center: f32,
    pub y_center: f32,
    pub bbox: StaffBoundingBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceCrossingKind {
    VerticalCrossing,
    VerticalUnisonOverlap,
    HorizontalVoiceOverlap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCrossingReport {
    pub tick: u64,
    pub upper_voice: VoiceSlot,
    pub lower_voice: VoiceSlot,
    pub upper_step: i16,
    pub lower_step: i16,
    pub crossing_steps: i16,
    pub kind: VoiceCrossingKind,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceColumnLayout {
    pub tick: u64,
    pub voice_stems: BTreeMap<VoiceSlot, StemDirection>,
    pub noteheads: Vec<PlacedNotehead>,
    pub stems: Vec<PlacedStem>,
    pub dots: Vec<PlacedDot>,
    pub accidentals: Vec<PlacedAccidental>,
    pub crossings: Vec<VoiceCrossingReport>,
    pub overall_bbox: StaffBoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLeadingSequenceReport {
    pub column_layouts: Vec<VoiceColumnLayout>,
    pub horizontal_overlaps: Vec<VoiceCrossingReport>,
}

pub fn step_to_staff_y(staff_step: i16) -> f32 {
    f32::from(staff_step) * 0.5
}

pub fn resolve_voice_column(
    input: &VoiceColumnInput,
    config: &VoiceCollisionConfig,
) -> Result<VoiceColumnLayout, VoiceCollisionError> {
    config.validate()?;
    validate_column_input(input, config)?;

    let mut notes_by_voice: BTreeMap<VoiceSlot, Vec<&VoiceNoteInput>> = BTreeMap::new();
    for note in &input.notes {
        notes_by_voice.entry(note.voice).or_default().push(note);
    }
    for group in notes_by_voice.values_mut() {
        group.sort_by_key(|n| (n.staff_step, n.note_id));
    }

    let voice_stems = decide_voice_stem_directions(&notes_by_voice);
    let crossings = detect_vertical_voice_crossings(input.tick, &notes_by_voice);
    let noteheads = layout_noteheads(&notes_by_voice, &voice_stems, config);
    let stems = build_voice_stems(&noteheads, &voice_stems, config);
    let dots = layout_augmentation_dots(input, &noteheads, &stems, config);
    let accidentals = layout_accidentals(input, &noteheads, &stems, config);

    let overall_bbox = compute_overall_bbox(&noteheads, &stems, &dots, &accidentals);

    let layout = VoiceColumnLayout {
        tick: input.tick,
        voice_stems,
        noteheads,
        stems,
        dots,
        accidentals,
        crossings,
        overall_bbox,
    };
    verify_layout_collision_free(&layout, config)?;
    Ok(layout)
}

pub fn analyze_voice_leading_sequence(
    frames: &[VoiceColumnInput],
    config: &VoiceCollisionConfig,
) -> Result<VoiceLeadingSequenceReport, VoiceCollisionError> {
    config.validate()?;
    let mut column_layouts = Vec::with_capacity(frames.len());
    let mut horizontal_overlaps = Vec::new();

    for window_idx in 0..frames.len() {
        if window_idx > 0 && frames[window_idx].tick <= frames[window_idx - 1].tick {
            return Err(VoiceCollisionError::NonMonotonicFrameTick {
                previous_tick: frames[window_idx - 1].tick,
                current_tick: frames[window_idx].tick,
            });
        }
        let layout = resolve_voice_column(&frames[window_idx], config)?;
        if window_idx > 0 {
            let overlaps =
                detect_horizontal_voice_overlaps(&frames[window_idx - 1], &frames[window_idx]);
            horizontal_overlaps.extend(overlaps);
        }
        column_layouts.push(layout);
    }

    Ok(VoiceLeadingSequenceReport {
        column_layouts,
        horizontal_overlaps,
    })
}

pub fn verify_layout_collision_free(
    layout: &VoiceColumnLayout,
    config: &VoiceCollisionConfig,
) -> Result<(), VoiceCollisionError> {
    let pad = config.collision_padding;

    for i in 0..layout.noteheads.len() {
        for j in (i + 1)..layout.noteheads.len() {
            let a = &layout.noteheads[i];
            let b = &layout.noteheads[j];
            let is_shared = a.shared_with_note_id == Some(b.note_id)
                || b.shared_with_note_id == Some(a.note_id);
            if is_shared {
                continue;
            }
            if a.bbox.intersects_with_padding(b.bbox, pad * 0.5) {
                return Err(VoiceCollisionError::LayoutCollisionDetected {
                    kind: "符头".to_string(),
                    first_note_id: a.note_id,
                    second_note_id: b.note_id,
                });
            }
        }
    }

    for i in 0..layout.dots.len() {
        for j in (i + 1)..layout.dots.len() {
            let a = &layout.dots[i];
            let b = &layout.dots[j];
            if a.bbox.intersects_with_padding(b.bbox, pad) {
                return Err(VoiceCollisionError::LayoutCollisionDetected {
                    kind: "附点".to_string(),
                    first_note_id: a.note_id,
                    second_note_id: b.note_id,
                });
            }
        }
        for nh in &layout.noteheads {
            if layout.dots[i].bbox.intersects_with_padding(nh.bbox, pad) {
                return Err(VoiceCollisionError::LayoutCollisionDetected {
                    kind: "附点与符头".to_string(),
                    first_note_id: layout.dots[i].note_id,
                    second_note_id: nh.note_id,
                });
            }
        }
    }

    for i in 0..layout.accidentals.len() {
        for j in (i + 1)..layout.accidentals.len() {
            let a = &layout.accidentals[i];
            let b = &layout.accidentals[j];
            if a.bbox.intersects_with_padding(b.bbox, pad) {
                return Err(VoiceCollisionError::LayoutCollisionDetected {
                    kind: "临时变音记号".to_string(),
                    first_note_id: a.note_id,
                    second_note_id: b.note_id,
                });
            }
        }
        for nh in &layout.noteheads {
            if layout.accidentals[i]
                .bbox
                .intersects_with_padding(nh.bbox, pad)
            {
                return Err(VoiceCollisionError::LayoutCollisionDetected {
                    kind: "临时变音记号与符头".to_string(),
                    first_note_id: layout.accidentals[i].note_id,
                    second_note_id: nh.note_id,
                });
            }
        }
    }

    Ok(())
}

fn validate_column_input(
    input: &VoiceColumnInput,
    config: &VoiceCollisionConfig,
) -> Result<(), VoiceCollisionError> {
    if input.notes.is_empty() {
        return Err(VoiceCollisionError::EmptyNoteColumn { tick: input.tick });
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_voice_steps = BTreeSet::new();
    let mut active_voices = BTreeSet::new();

    for note in &input.notes {
        if !seen_ids.insert(note.note_id) {
            return Err(VoiceCollisionError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if !seen_voice_steps.insert((note.voice, note.staff_step)) {
            return Err(VoiceCollisionError::DuplicatePitchInVoice {
                voice: note.voice,
                staff_step: note.staff_step,
            });
        }
        if note.dots > config.max_dots {
            return Err(VoiceCollisionError::DotCountOutOfRange {
                note_id: note.note_id,
                dots: note.dots,
                max_dots: config.max_dots,
            });
        }
        active_voices.insert(note.voice);
    }

    if active_voices.len() > config.max_voices {
        return Err(VoiceCollisionError::TooManyVoices {
            active_voices: active_voices.len(),
            max_voices: config.max_voices,
        });
    }
    Ok(())
}

fn decide_voice_stem_directions(
    notes_by_voice: &BTreeMap<VoiceSlot, Vec<&VoiceNoteInput>>,
) -> BTreeMap<VoiceSlot, StemDirection> {
    let mut result = BTreeMap::new();
    let mut auto_voices: Vec<(VoiceSlot, f32, i16, i16)> = Vec::new();

    for (&voice, notes) in notes_by_voice {
        let all_whole = notes.iter().all(|n| !n.duration.has_stem());
        if all_whole {
            result.insert(voice, StemDirection::None);
            continue;
        }
        let forced = notes.iter().find_map(|n| match n.stem_preference {
            StemDecisionMode::ForceUp => Some(StemDirection::Up),
            StemDecisionMode::ForceDown => Some(StemDirection::Down),
            StemDecisionMode::Auto => None,
        });
        if let Some(direction) = forced {
            result.insert(voice, direction);
            continue;
        }
        let min_step = notes.iter().map(|n| n.staff_step).min().map_or(0, |v| v);
        let max_step = notes.iter().map(|n| n.staff_step).max().map_or(0, |v| v);
        let sum_step: i32 = notes.iter().map(|n| i32::from(n.staff_step)).sum();
        let avg_step = (sum_step as f32) / (notes.len() as f32);
        auto_voices.push((voice, avg_step, min_step, max_step));
    }

    let total_voices = notes_by_voice.len();
    if total_voices == 1 {
        if let Some((voice, avg_step, min_step, max_step)) = auto_voices.first().copied() {
            let farthest_up = max_step.max(0);
            let farthest_down = (-min_step).max(0);
            let direction = if farthest_up > farthest_down {
                StemDirection::Down
            } else if farthest_down > farthest_up {
                StemDirection::Up
            } else if avg_step >= 0.0 {
                StemDirection::Down
            } else {
                StemDirection::Up
            };
            result.insert(voice, direction);
        }
        return result;
    }

    auto_voices.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
    });

    let count = auto_voices.len();
    for (rank, (voice, avg_step, _min_step, _max_step)) in auto_voices.into_iter().enumerate() {
        let direction = if count == 1 {
            if avg_step >= 0.0 {
                StemDirection::Up
            } else {
                StemDirection::Down
            }
        } else if rank == 0 {
            StemDirection::Up
        } else if rank + 1 == count {
            StemDirection::Down
        } else if rank * 2 < count {
            StemDirection::Up
        } else {
            StemDirection::Down
        };
        result.insert(voice, direction);
    }

    result
}

fn detect_vertical_voice_crossings(
    tick: u64,
    notes_by_voice: &BTreeMap<VoiceSlot, Vec<&VoiceNoteInput>>,
) -> Vec<VoiceCrossingReport> {
    let mut reports = Vec::new();
    let voice_list: Vec<VoiceSlot> = notes_by_voice.keys().copied().collect();

    for i in 0..voice_list.len() {
        for j in (i + 1)..voice_list.len() {
            let upper_voice = voice_list[i];
            let lower_voice = voice_list[j];
            let upper_notes = match notes_by_voice.get(&upper_voice) {
                Some(list) => list,
                None => continue,
            };
            let lower_notes = match notes_by_voice.get(&lower_voice) {
                Some(list) => list,
                None => continue,
            };
            let upper_lowest = match upper_notes.iter().map(|n| n.staff_step).min() {
                Some(v) => v,
                None => continue,
            };
            let lower_highest = match lower_notes.iter().map(|n| n.staff_step).max() {
                Some(v) => v,
                None => continue,
            };

            if upper_lowest < lower_highest {
                let crossing_steps = lower_highest - upper_lowest;
                reports.push(VoiceCrossingReport {
                    tick,
                    upper_voice,
                    lower_voice,
                    upper_step: upper_lowest,
                    lower_step: lower_highest,
                    crossing_steps,
                    kind: VoiceCrossingKind::VerticalCrossing,
                    description: format!(
                        "{}音位({})低于{}音位({})，发生 {} 步声部交叉",
                        upper_voice.display_label(),
                        upper_lowest,
                        lower_voice.display_label(),
                        lower_highest,
                        crossing_steps
                    ),
                });
            } else if upper_lowest == lower_highest {
                reports.push(VoiceCrossingReport {
                    tick,
                    upper_voice,
                    lower_voice,
                    upper_step: upper_lowest,
                    lower_step: lower_highest,
                    crossing_steps: 0,
                    kind: VoiceCrossingKind::VerticalUnisonOverlap,
                    description: format!(
                        "{}与{}在音位 {} 处发生同度重合",
                        upper_voice.display_label(),
                        lower_voice.display_label(),
                        upper_lowest
                    ),
                });
            }
        }
    }

    reports
}

fn detect_horizontal_voice_overlaps(
    prev: &VoiceColumnInput,
    curr: &VoiceColumnInput,
) -> Vec<VoiceCrossingReport> {
    let mut prev_ranges: BTreeMap<VoiceSlot, (i16, i16)> = BTreeMap::new();
    for note in &prev.notes {
        prev_ranges
            .entry(note.voice)
            .and_modify(|(lo, hi)| {
                *lo = (*lo).min(note.staff_step);
                *hi = (*hi).max(note.staff_step);
            })
            .or_insert((note.staff_step, note.staff_step));
    }

    let mut curr_ranges: BTreeMap<VoiceSlot, (i16, i16)> = BTreeMap::new();
    for note in &curr.notes {
        curr_ranges
            .entry(note.voice)
            .and_modify(|(lo, hi)| {
                *lo = (*lo).min(note.staff_step);
                *hi = (*hi).max(note.staff_step);
            })
            .or_insert((note.staff_step, note.staff_step));
    }

    let voices: Vec<VoiceSlot> = prev_ranges
        .keys()
        .filter(|v| curr_ranges.contains_key(v))
        .copied()
        .collect();

    let mut reports = Vec::new();
    for i in 0..voices.len() {
        for j in (i + 1)..voices.len() {
            let upper = voices[i];
            let lower = voices[j];
            let (prev_upper_lo, _) = prev_ranges[&upper];
            let (_, prev_lower_hi) = prev_ranges[&lower];
            let (curr_upper_lo, _) = curr_ranges[&upper];
            let (_, curr_lower_hi) = curr_ranges[&lower];

            if curr_upper_lo < prev_lower_hi {
                let diff = prev_lower_hi - curr_upper_lo;
                reports.push(VoiceCrossingReport {
                    tick: curr.tick,
                    upper_voice: upper,
                    lower_voice: lower,
                    upper_step: curr_upper_lo,
                    lower_step: prev_lower_hi,
                    crossing_steps: diff,
                    kind: VoiceCrossingKind::HorizontalVoiceOverlap,
                    description: format!(
                        "拍点 {} 处{}下行至音位 {}，越过{}前一拍音位 {}，构成声部超越",
                        curr.tick,
                        upper.display_label(),
                        curr_upper_lo,
                        lower.display_label(),
                        prev_lower_hi
                    ),
                });
            }
            if curr_lower_hi > prev_upper_lo {
                let diff = curr_lower_hi - prev_upper_lo;
                reports.push(VoiceCrossingReport {
                    tick: curr.tick,
                    upper_voice: upper,
                    lower_voice: lower,
                    upper_step: prev_upper_lo,
                    lower_step: curr_lower_hi,
                    crossing_steps: diff,
                    kind: VoiceCrossingKind::HorizontalVoiceOverlap,
                    description: format!(
                        "拍点 {} 处{}上行至音位 {}，越过{}前一拍音位 {}，构成声部超越",
                        curr.tick,
                        lower.display_label(),
                        curr_lower_hi,
                        upper.display_label(),
                        prev_upper_lo
                    ),
                });
            }
        }
    }

    reports
}

fn can_share_unison_notehead(
    existing: &PlacedNotehead,
    existing_dots: u8,
    candidate: &VoiceNoteInput,
    candidate_stem: StemDirection,
) -> bool {
    if existing.staff_step != candidate.staff_step {
        return false;
    }
    if existing.duration == NoteDurationKind::Whole || candidate.duration == NoteDurationKind::Whole
    {
        return false;
    }
    if existing.duration.is_open_notehead() != candidate.duration.is_open_notehead() {
        return false;
    }
    if existing_dots != candidate.dots {
        return false;
    }
    matches!(
        (existing.stem_direction, candidate_stem),
        (StemDirection::Up, StemDirection::Down) | (StemDirection::Down, StemDirection::Up)
    )
}

fn make_notehead_bbox(
    x_offset: f32,
    staff_step: i16,
    duration: NoteDurationKind,
    config: &VoiceCollisionConfig,
) -> StaffBoundingBox {
    let w = config.notehead_width_for(duration);
    let half_h = config.notehead_height * 0.5;
    let y = step_to_staff_y(staff_step);
    StaffBoundingBox::new(x_offset, x_offset + w, y - half_h, y + half_h)
}

fn layout_noteheads(
    notes_by_voice: &BTreeMap<VoiceSlot, Vec<&VoiceNoteInput>>,
    voice_stems: &BTreeMap<VoiceSlot, StemDirection>,
    config: &VoiceCollisionConfig,
) -> Vec<PlacedNotehead> {
    let mut placed: Vec<PlacedNotehead> = Vec::new();
    let mut note_dots_by_id: BTreeMap<u64, u8> = BTreeMap::new();

    for (&voice, voice_notes) in notes_by_voice {
        let stem_dir = voice_stems
            .get(&voice)
            .copied()
            .map_or(StemDirection::Up, |v| v);

        let same_voice_offsets = compute_same_voice_second_offsets(voice_notes, stem_dir, config);

        for note in voice_notes {
            note_dots_by_id.insert(note.note_id, note.dots);
            let base_offset = same_voice_offsets
                .get(&note.note_id)
                .copied()
                .map_or(0.0, |v| v);
            let mut reason = if base_offset.abs() > 1e-4 {
                NoteheadOffsetReason::SameVoiceSecond
            } else {
                NoteheadOffsetReason::None
            };

            let shared_target = placed.iter().find(|existing| {
                let existing_dots = note_dots_by_id
                    .get(&existing.note_id)
                    .copied()
                    .map_or(0, |v| v);
                existing.voice != voice
                    && existing.shared_with_note_id.is_none()
                    && can_share_unison_notehead(existing, existing_dots, note, stem_dir)
            });

            if let Some(target) = shared_target {
                let target_id = target.note_id;
                let target_x = target.x_offset;
                let target_bbox = target.bbox;
                placed.push(PlacedNotehead {
                    note_id: note.note_id,
                    voice,
                    staff_step: note.staff_step,
                    duration: note.duration,
                    stem_direction: stem_dir,
                    x_offset: target_x,
                    y_center: step_to_staff_y(note.staff_step),
                    shared_with_note_id: Some(target_id),
                    offset_reason: NoteheadOffsetReason::CrossVoiceUnisonShared,
                    bbox: target_bbox,
                });
                continue;
            }

            let mut x_offset = base_offset;
            let mut candidate_bbox =
                make_notehead_bbox(x_offset, note.staff_step, note.duration, config);

            let has_cross_unison = placed
                .iter()
                .any(|e| e.voice != voice && e.staff_step == note.staff_step);
            let has_cross_second = placed
                .iter()
                .any(|e| e.voice != voice && (e.staff_step - note.staff_step).abs() == 1);

            let mut shift_iterations = 0usize;
            while let Some(collider) = placed
                .iter()
                .find(|e| candidate_bbox.intersects_with_padding(e.bbox, config.collision_padding))
            {
                shift_iterations += 1;
                if has_cross_unison && shift_iterations == 1 {
                    x_offset = collider.bbox.max_x + config.unison_split_gap;
                    reason = NoteheadOffsetReason::CrossVoiceUnisonSplit;
                } else if has_cross_second && shift_iterations == 1 {
                    let step_shift = collider.bbox.max_x + config.collision_padding * 1.5;
                    x_offset = step_shift;
                    reason = NoteheadOffsetReason::CrossVoiceSecondOffset;
                } else {
                    x_offset = collider.bbox.max_x + config.unison_split_gap;
                    reason = NoteheadOffsetReason::MultiVoiceClusterShift;
                }
                candidate_bbox =
                    make_notehead_bbox(x_offset, note.staff_step, note.duration, config);
            }

            placed.push(PlacedNotehead {
                note_id: note.note_id,
                voice,
                staff_step: note.staff_step,
                duration: note.duration,
                stem_direction: stem_dir,
                x_offset,
                y_center: step_to_staff_y(note.staff_step),
                shared_with_note_id: None,
                offset_reason: reason,
                bbox: candidate_bbox,
            });
        }
    }

    placed.sort_by_key(|n| (n.voice, n.staff_step, n.note_id));
    placed
}

fn compute_same_voice_second_offsets(
    voice_notes: &[&VoiceNoteInput],
    stem_dir: StemDirection,
    config: &VoiceCollisionConfig,
) -> BTreeMap<u64, f32> {
    let mut offsets = BTreeMap::new();
    if voice_notes.len() <= 1 {
        return offsets;
    }

    let mut ordered: Vec<&VoiceNoteInput> = voice_notes.to_vec();
    match stem_dir {
        StemDirection::Down => {
            ordered.sort_by(|a, b| b.staff_step.cmp(&a.staff_step));
        }
        StemDirection::Up | StemDirection::None => {
            ordered.sort_by(|a, b| a.staff_step.cmp(&b.staff_step));
        }
    }

    let mut last_displaced = false;
    for i in 1..ordered.len() {
        let prev = ordered[i - 1];
        let curr = ordered[i];
        if (curr.staff_step - prev.staff_step).abs() == 1 && !last_displaced {
            let shift_mag =
                config.notehead_width_for(curr.duration) + config.collision_padding * 1.5;
            let signed_shift = match stem_dir {
                StemDirection::Down => -shift_mag,
                StemDirection::Up | StemDirection::None => shift_mag,
            };
            offsets.insert(curr.note_id, signed_shift);
            last_displaced = true;
        } else {
            last_displaced = false;
        }
    }

    offsets
}

fn build_voice_stems(
    noteheads: &[PlacedNotehead],
    voice_stems: &BTreeMap<VoiceSlot, StemDirection>,
    config: &VoiceCollisionConfig,
) -> Vec<PlacedStem> {
    let mut stems = Vec::new();
    let half_thick = config.stem_thickness * 0.5;

    for (&voice, &direction) in voice_stems {
        if direction == StemDirection::None {
            continue;
        }
        let voice_heads: Vec<&PlacedNotehead> = noteheads
            .iter()
            .filter(|n| n.voice == voice && n.duration.has_stem())
            .collect();
        if voice_heads.is_empty() {
            continue;
        }

        let min_y = voice_heads
            .iter()
            .map(|n| n.y_center)
            .fold(f32::INFINITY, f32::min);
        let max_y = voice_heads
            .iter()
            .map(|n| n.y_center)
            .fold(f32::NEG_INFINITY, f32::max);

        let anchor_head = voice_heads
            .iter()
            .min_by(|a, b| a.x_offset.abs().total_cmp(&b.x_offset.abs()))
            .copied()
            .map_or(voice_heads[0], |v| v);

        let max_flags = voice_heads
            .iter()
            .map(|n| n.duration.flag_count())
            .max()
            .map_or(0, |v| v);
        let extra_flag_length = if max_flags > 1 {
            f32::from(max_flags - 1) * 0.55
        } else {
            0.0
        };
        let min_len = config.min_stem_length + extra_flag_length;

        let (x_center, start_y, end_y) = match direction {
            StemDirection::Up => {
                let x = anchor_head.bbox.max_x - half_thick;
                let tip = (max_y + min_len).max(0.0);
                (x, min_y, tip)
            }
            StemDirection::Down => {
                let x = anchor_head.bbox.min_x + half_thick;
                let tip = (min_y - min_len).min(0.0);
                (x, max_y, tip)
            }
            StemDirection::None => continue,
        };

        let bbox = StaffBoundingBox::new(
            x_center - half_thick,
            x_center + half_thick,
            start_y.min(end_y),
            start_y.max(end_y),
        );
        stems.push(PlacedStem {
            voice,
            direction,
            x_center,
            start_y,
            end_y,
            bbox,
        });
    }

    stems
}

fn layout_augmentation_dots(
    input: &VoiceColumnInput,
    noteheads: &[PlacedNotehead],
    stems: &[PlacedStem],
    config: &VoiceCollisionConfig,
) -> Vec<PlacedDot> {
    let dots_by_id: BTreeMap<u64, u8> = input
        .notes
        .iter()
        .filter(|n| n.dots > 0)
        .map(|n| (n.note_id, n.dots))
        .collect();
    if dots_by_id.is_empty() {
        return Vec::new();
    }

    let max_head_right = noteheads
        .iter()
        .map(|n| n.bbox.max_x)
        .fold(0.0_f32, f32::max);
    let max_stem_right = stems
        .iter()
        .map(|s| s.bbox.max_x)
        .fold(max_head_right, f32::max);
    let base_dot_x = max_head_right.max(max_stem_right) + config.dot_gap + config.dot_radius;

    let mut dotted_heads: Vec<&PlacedNotehead> = noteheads
        .iter()
        .filter(|n| dots_by_id.contains_key(&n.note_id))
        .collect();
    dotted_heads.sort_by(|a, b| {
        b.staff_step
            .cmp(&a.staff_step)
            .then_with(|| a.voice.cmp(&b.voice))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });

    let mut placed_dots: Vec<PlacedDot> = Vec::new();

    for head in dotted_heads {
        let dot_count = dots_by_id.get(&head.note_id).copied().map_or(0, |v| v);
        if dot_count == 0 {
            continue;
        }
        let on_line = head.staff_step % 2 == 0;
        let preferred_step = if on_line {
            match head.stem_direction {
                StemDirection::Down if head.voice != VoiceSlot::Voice1 => head.staff_step - 1,
                _ => head.staff_step + 1,
            }
        } else {
            head.staff_step
        };

        let candidate_steps: Vec<i16> = if on_line {
            vec![
                preferred_step,
                if preferred_step > head.staff_step {
                    head.staff_step - 1
                } else {
                    head.staff_step + 1
                },
                preferred_step + 2,
                preferred_step - 2,
            ]
        } else {
            vec![
                head.staff_step,
                head.staff_step + 2,
                head.staff_step - 2,
                head.staff_step + 4,
                head.staff_step - 4,
            ]
        };

        let mut chosen_step = preferred_step;
        let mut chosen_x_start = base_dot_x;
        let mut found_slot = false;

        for &cand_step in &candidate_steps {
            let y = step_to_staff_y(cand_step);
            if dot_chain_clear(base_dot_x, y, dot_count, &placed_dots, noteheads, config) {
                chosen_step = cand_step;
                found_slot = true;
                break;
            }
        }

        if !found_slot {
            let y = step_to_staff_y(preferred_step);
            let mut shift_x = base_dot_x;
            while !dot_chain_clear(shift_x, y, dot_count, &placed_dots, noteheads, config) {
                shift_x += config.dot_spacing + config.dot_radius * 2.0 + config.collision_padding;
            }
            chosen_step = preferred_step;
            chosen_x_start = shift_x;
        }

        let shifted_from_default =
            chosen_step != preferred_step || (chosen_x_start - base_dot_x).abs() > 1e-4;
        let y_center = step_to_staff_y(chosen_step);

        for idx in 0..dot_count {
            let x_center = chosen_x_start + f32::from(idx) * config.dot_spacing;
            let bbox = StaffBoundingBox::new(
                x_center - config.dot_radius,
                x_center + config.dot_radius,
                y_center - config.dot_radius,
                y_center + config.dot_radius,
            );
            placed_dots.push(PlacedDot {
                note_id: head.note_id,
                voice: head.voice,
                dot_index: idx,
                x_center,
                y_center,
                shifted_from_default,
                bbox,
            });
        }
    }

    placed_dots
}

fn dot_chain_clear(
    start_x: f32,
    y_center: f32,
    dot_count: u8,
    existing_dots: &[PlacedDot],
    noteheads: &[PlacedNotehead],
    config: &VoiceCollisionConfig,
) -> bool {
    for idx in 0..dot_count {
        let x_center = start_x + f32::from(idx) * config.dot_spacing;
        let bbox = StaffBoundingBox::new(
            x_center - config.dot_radius,
            x_center + config.dot_radius,
            y_center - config.dot_radius,
            y_center + config.dot_radius,
        );
        if existing_dots
            .iter()
            .any(|d| bbox.intersects_with_padding(d.bbox, config.collision_padding))
        {
            return false;
        }
        if noteheads
            .iter()
            .any(|nh| bbox.intersects_with_padding(nh.bbox, config.collision_padding))
        {
            return false;
        }
    }
    true
}

fn layout_accidentals(
    input: &VoiceColumnInput,
    noteheads: &[PlacedNotehead],
    stems: &[PlacedStem],
    config: &VoiceCollisionConfig,
) -> Vec<PlacedAccidental> {
    let acc_by_id: BTreeMap<u64, AccidentalKind> = input
        .notes
        .iter()
        .filter_map(|n| n.accidental.map(|k| (n.note_id, k)))
        .collect();
    if acc_by_id.is_empty() {
        return Vec::new();
    }

    let min_head_left = noteheads
        .iter()
        .map(|n| n.bbox.min_x)
        .fold(0.0_f32, f32::min);
    let min_stem_left = stems
        .iter()
        .map(|s| s.bbox.min_x)
        .fold(min_head_left, f32::min);
    let right_anchor = min_head_left.min(min_stem_left) - config.accidental_notehead_gap;

    let mut acc_heads: Vec<(&PlacedNotehead, AccidentalKind)> = noteheads
        .iter()
        .filter_map(|nh| acc_by_id.get(&nh.note_id).map(|&k| (nh, k)))
        .collect();

    acc_heads.sort_by(|a, b| {
        b.0.staff_step
            .cmp(&a.0.staff_step)
            .then_with(|| a.0.voice.cmp(&b.0.voice))
            .then_with(|| a.0.note_id.cmp(&b.0.note_id))
    });

    let ordered = order_accidentals_outer_first(acc_heads);

    let mut columns: Vec<Vec<(u64, VoiceSlot, AccidentalKind, f32, f32, f32)>> = Vec::new();

    for (head, kind) in ordered {
        let y_center = head.y_center;
        let (up_ext, down_ext) = kind.vertical_extents();
        let min_y = y_center - down_ext;
        let max_y = y_center + up_ext;

        let mut assigned_col = None;
        for (col_idx, col_items) in columns.iter().enumerate() {
            let collides = col_items.iter().any(|item| {
                let item_min_y = item.4;
                let item_max_y = item.5;
                !(max_y + config.collision_padding <= item_min_y + 1e-4
                    || item_max_y + config.collision_padding <= min_y + 1e-4)
            });
            if !collides {
                assigned_col = Some(col_idx);
                break;
            }
        }

        let entry = (head.note_id, head.voice, kind, y_center, min_y, max_y);
        match assigned_col {
            Some(col_idx) => columns[col_idx].push(entry),
            None => columns.push(vec![entry]),
        }
    }

    let mut placed = Vec::new();
    let mut current_right_edge = right_anchor;

    for (col_idx, col_items) in columns.iter().enumerate() {
        let col_width = col_items
            .iter()
            .map(|item| item.2.glyph_width())
            .fold(0.0_f32, f32::max);
        let col_left_edge = current_right_edge - col_width;

        for &(note_id, voice, kind, y_center, min_y, max_y) in col_items {
            let w = kind.glyph_width();
            let max_x = current_right_edge;
            let min_x = max_x - w;
            let x_center = (min_x + max_x) * 0.5;
            let bbox = StaffBoundingBox::new(min_x, max_x, min_y, max_y);
            placed.push(PlacedAccidental {
                note_id,
                voice,
                kind,
                column_index: col_idx,
                x_center,
                y_center,
                bbox,
            });
        }

        current_right_edge = col_left_edge - config.accidental_gap;
    }

    placed.sort_by_key(|a| (a.column_index, a.voice, a.note_id));
    placed
}

fn order_accidentals_outer_first<'a>(
    sorted_desc: Vec<(&'a PlacedNotehead, AccidentalKind)>,
) -> Vec<(&'a PlacedNotehead, AccidentalKind)> {
    if sorted_desc.len() <= 2 {
        return sorted_desc;
    }
    let mut result = Vec::with_capacity(sorted_desc.len());
    let mut left = 0usize;
    let mut right = sorted_desc.len() - 1;
    let mut take_top = true;
    while left <= right {
        if take_top {
            result.push(sorted_desc[left]);
            left += 1;
        } else {
            result.push(sorted_desc[right]);
            if right == 0 {
                break;
            }
            right -= 1;
        }
        take_top = !take_top;
    }
    result
}

fn compute_overall_bbox(
    noteheads: &[PlacedNotehead],
    stems: &[PlacedStem],
    dots: &[PlacedDot],
    accidentals: &[PlacedAccidental],
) -> StaffBoundingBox {
    let mut acc: Option<StaffBoundingBox> = None;
    let mut include = |bbox: StaffBoundingBox| {
        acc = Some(match acc {
            Some(existing) => existing.union(bbox),
            None => bbox,
        });
    };

    for nh in noteheads {
        include(nh.bbox);
    }
    for st in stems {
        include(st.bbox);
    }
    for dt in dots {
        include(dt.bbox);
    }
    for ac in accidentals {
        include(ac.bbox);
    }

    match acc {
        Some(b) => b,
        None => StaffBoundingBox::new(0.0, 0.0, 0.0, 0.0),
    }
}

#[cfg(test)]
mod tests;
