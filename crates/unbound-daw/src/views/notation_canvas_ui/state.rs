use std::collections::BTreeSet;

use crate::views::notation_canvas_ui::copy::{
    COPY_DRAG_CHROMATIC, COPY_DRAG_DIATONIC, COPY_MODE_DUAL_SYNC, COPY_MODE_JIANPU_ONLY,
    COPY_MODE_STAFF_ONLY, solfege_label_for_degree,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MIN_CANVAS_ZOOM: f32 = 0.6;
pub const MAX_CANVAS_ZOOM: f32 = 2.5;
pub const DEFAULT_STAFF_SPACE_PX: f32 = 9.0;
pub const DEFAULT_MEASURE_WIDTH_SP: f32 = 24.0;
pub const DEFAULT_CLEF_GUTTER_SP: f32 = 6.0;
pub const MAX_FRAME_PRIMITIVES: usize = 1450;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotationViewMode {
    StaffOnly,
    JianpuOnly,
    #[default]
    DualSync,
}

impl NotationViewMode {
    pub const ALL: [Self; 3] = [Self::StaffOnly, Self::JianpuOnly, Self::DualSync];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StaffOnly => COPY_MODE_STAFF_ONLY,
            Self::JianpuOnly => COPY_MODE_JIANPU_ONLY,
            Self::DualSync => COPY_MODE_DUAL_SYNC,
        }
    }

    #[must_use]
    pub const fn shows_staff(self) -> bool {
        matches!(self, Self::StaffOnly | Self::DualSync)
    }

    #[must_use]
    pub const fn shows_jianpu(self) -> bool {
        matches!(self, Self::JianpuOnly | Self::DualSync)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClefKind {
    #[default]
    Treble,
    Bass,
    Alto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccidentalKind {
    #[default]
    None,
    Sharp,
    Flat,
    Natural,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteDurationKind {
    Whole,
    Half,
    #[default]
    Quarter,
    Eighth,
    Sixteenth,
}

impl NoteDurationKind {
    #[must_use]
    pub const fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }

    #[must_use]
    pub const fn is_hollow(self) -> bool {
        matches!(self, Self::Whole | Self::Half)
    }

    #[must_use]
    pub const fn beam_count(self) -> u8 {
        match self {
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::Whole | Self::Half | Self::Quarter => 0,
        }
    }

    #[must_use]
    pub const fn dash_count(self) -> u8 {
        match self {
            Self::Whole => 3,
            Self::Half => 1,
            Self::Quarter | Self::Eighth | Self::Sixteenth => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotationEventItem {
    pub id: u64,
    pub measure_index: usize,
    pub beat_position_milli: u32,
    pub midi_pitch: u8,
    pub staff_step: i16,
    pub duration: NoteDurationKind,
    pub is_rest: bool,
    pub accidental: AccidentalKind,
    pub beam_group: Option<u32>,
    pub jianpu_degree: u8,
    pub jianpu_octave_shift: i8,
}

impl NotationEventItem {
    #[must_use]
    pub fn x_in_measure_sp(self, measure_width_sp: f32) -> f32 {
        let ratio = (self.beat_position_milli as f32 / 4000.0).clamp(0.08, 0.92);
        ratio * measure_width_sp
    }

    #[must_use]
    pub fn with_midi_pitch(mut self, next_midi: u8, key_tonic_pc: u8) -> Self {
        let clamped = next_midi.clamp(21, 108);
        let delta = i16::from(clamped) - i16::from(self.midi_pitch);
        self.midi_pitch = clamped;
        self.staff_step = midi_to_diatonic_step(clamped);
        let rel_pc = (i16::from(clamped) - i16::from(key_tonic_pc)).rem_euclid(12) as u8;
        let (degree, acc) = pc_to_jianpu_and_accidental(rel_pc);
        self.jianpu_degree = degree;
        self.accidental = acc;
        let octave_delta = ((i16::from(clamped) - 60).div_euclid(12)) as i8;
        self.jianpu_octave_shift = octave_delta.clamp(-2, 2);
        let _ = delta;
        self
    }

    #[must_use]
    pub fn solfege_hint(self) -> &'static str {
        solfege_label_for_degree(self.jianpu_degree)
    }
}

#[derive(Debug, Clone)]
pub struct MeasureItem {
    pub index: usize,
    pub number: u32,
    pub width_sp: f32,
    pub events: Vec<NotationEventItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationCanvasScene {
    pub title: String,
    pub clef: ClefKind,
    pub key_tonic_pc: u8,
    pub measures: Vec<MeasureItem>,
}

impl NotationCanvasScene {
    #[must_use]
    pub fn total_width_sp(&self) -> f32 {
        let measures_w: f32 = self.measures.iter().map(|m| m.width_sp).sum();
        DEFAULT_CLEF_GUTTER_SP + measures_w
    }

    #[must_use]
    pub fn measure_start_x_sp(&self, measure_index: usize) -> f32 {
        let mut x = DEFAULT_CLEF_GUTTER_SP;
        for m in self.measures.iter().take(measure_index) {
            x += m.width_sp;
        }
        x
    }

    #[must_use]
    pub fn find_event(&self, event_id: u64) -> Option<NotationEventItem> {
        for measure in &self.measures {
            for event in &measure.events {
                if event.id == event_id {
                    return Some(*event);
                }
            }
        }
        None
    }

    #[must_use]
    pub fn sample_scene_16_measures() -> Self {
        let pattern: [(u8, NoteDurationKind, bool, u32); 8] = [
            (60, NoteDurationKind::Eighth, false, 150),
            (62, NoteDurationKind::Eighth, false, 600),
            (64, NoteDurationKind::Quarter, false, 1100),
            (65, NoteDurationKind::Quarter, false, 1750),
            (67, NoteDurationKind::Eighth, false, 2350),
            (69, NoteDurationKind::Eighth, false, 2800),
            (71, NoteDurationKind::Quarter, false, 3250),
            (72, NoteDurationKind::Quarter, false, 3700),
        ];
        let mut measures = Vec::with_capacity(16);
        let mut next_id = 1u64;
        for m_idx in 0..16 {
            let mut events = Vec::with_capacity(pattern.len());
            for (slot, (base_midi, dur, is_rest, beat_ms)) in pattern.iter().copied().enumerate() {
                let transpose = ((m_idx % 4) as u8) * 2;
                let midi = (base_midi + transpose).min(88);
                let rel_pc = midi % 12;
                let (degree, acc) = pc_to_jianpu_and_accidental(rel_pc);
                let beam_group = match dur {
                    NoteDurationKind::Eighth | NoteDurationKind::Sixteenth => {
                        Some((m_idx as u32) * 10 + (slot as u32 / 2))
                    }
                    _ => None,
                };
                let rest = is_rest || (m_idx % 5 == 4 && slot == 3);
                events.push(NotationEventItem {
                    id: next_id,
                    measure_index: m_idx,
                    beat_position_milli: beat_ms,
                    midi_pitch: midi,
                    staff_step: midi_to_diatonic_step(midi),
                    duration: dur,
                    is_rest: rest,
                    accidental: if rest { AccidentalKind::None } else { acc },
                    beam_group: if rest { None } else { beam_group },
                    jianpu_degree: if rest { 0 } else { degree },
                    jianpu_octave_shift: ((i16::from(midi) - 60).div_euclid(12)) as i8,
                });
                next_id += 1;
            }
            measures.push(MeasureItem {
                index: m_idx,
                number: (m_idx + 1) as u32,
                width_sp: DEFAULT_MEASURE_WIDTH_SP,
                events,
            });
        }
        Self {
            title: "示例双视图乐谱".to_string(),
            clef: ClefKind::Treble,
            key_tonic_pc: 0,
            measures,
        }
    }
}

impl PartialEq for MeasureItem {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
            && self.number == other.number
            && self.width_sp.to_bits() == other.width_sp.to_bits()
            && self.events == other.events
    }
}

impl Eq for MeasureItem {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotationEditIntent {
    SelectEvent {
        event_id: u64,
        additive: bool,
    },
    ClearSelection,
    TransposeEvents {
        target_midi_delta: i8,
        chromatic: bool,
        anchor_event_id: u64,
        primary_midi_pitch: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragTransposeSession {
    pub anchor_event_id: u64,
    pub original_midi: u8,
    pub current_midi: u8,
    pub start_y_px: f32,
    pub current_y_px: f32,
    pub chromatic: bool,
}

impl DragTransposeSession {
    #[must_use]
    pub fn mode_label(self) -> &'static str {
        if self.chromatic {
            COPY_DRAG_CHROMATIC
        } else {
            COPY_DRAG_DIATONIC
        }
    }

    #[must_use]
    pub fn midi_delta(self) -> i8 {
        (i16::from(self.current_midi) - i16::from(self.original_midi)).clamp(-36, 36) as i8
    }

    #[must_use]
    pub fn ghost_hint(self, key_tonic_pc: u8) -> String {
        let rel_pc = (i16::from(self.current_midi) - i16::from(key_tonic_pc)).rem_euclid(12) as u8;
        let (degree, _) = pc_to_jianpu_and_accidental(rel_pc);
        format!(
            "{} · {}",
            solfege_label_for_degree(degree),
            self.mode_label()
        )
    }
}

#[derive(Debug, Clone)]
pub struct NotationCanvasState {
    pub view_mode: NotationViewMode,
    pub theme_id: DawThemeId,
    pub zoom: f32,
    pub scroll_x_px: f32,
    pub playhead_x_sp: f32,
    pub follow_playhead: bool,
    pub selected_event_ids: BTreeSet<u64>,
    pub drag_session: Option<DragTransposeSession>,
    pub scene: NotationCanvasScene,
}

impl Default for NotationCanvasState {
    fn default() -> Self {
        Self {
            view_mode: NotationViewMode::DualSync,
            theme_id: DawThemeId::Dark,
            zoom: 1.0,
            scroll_x_px: 0.0,
            playhead_x_sp: DEFAULT_CLEF_GUTTER_SP + 4.0,
            follow_playhead: true,
            selected_event_ids: BTreeSet::new(),
            drag_session: None,
            scene: NotationCanvasScene::sample_scene_16_measures(),
        }
    }
}

impl NotationCanvasState {
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(MIN_CANVAS_ZOOM, MAX_CANVAS_ZOOM);
        } else {
            self.zoom = 1.0;
        }
    }

    #[must_use]
    pub fn sp_px(&self) -> f32 {
        DEFAULT_STAFF_SPACE_PX * self.zoom.clamp(MIN_CANVAS_ZOOM, MAX_CANVAS_ZOOM)
    }

    pub fn select_single(&mut self, event_id: u64) {
        self.selected_event_ids.clear();
        self.selected_event_ids.insert(event_id);
    }

    pub fn toggle_selection(&mut self, event_id: u64) {
        if !self.selected_event_ids.remove(&event_id) {
            self.selected_event_ids.insert(event_id);
        }
    }
}

#[must_use]
pub fn midi_to_diatonic_step(midi: u8) -> i16 {
    let octave = i16::from(midi / 12) - 1;
    let degree = match midi % 12 {
        0 | 1 => 0,
        2 | 3 => 1,
        4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        9 | 10 => 5,
        _ => 6,
    };
    octave * 7 + degree - 30
}

#[must_use]
pub fn diatonic_step_to_midi(step: i16) -> u8 {
    let abs_step = step + 30;
    let octave = abs_step.div_euclid(7);
    let degree = abs_step.rem_euclid(7);
    let semitone = match degree {
        0 => 0,
        1 => 2,
        2 => 4,
        3 => 5,
        4 => 7,
        5 => 9,
        _ => 11,
    };
    ((octave + 1) * 12 + semitone).clamp(21, 108) as u8
}

#[must_use]
pub const fn pc_to_jianpu_and_accidental(rel_pc: u8) -> (u8, AccidentalKind) {
    match rel_pc % 12 {
        0 => (1, AccidentalKind::None),
        1 => (1, AccidentalKind::Sharp),
        2 => (2, AccidentalKind::None),
        3 => (3, AccidentalKind::Flat),
        4 => (3, AccidentalKind::None),
        5 => (4, AccidentalKind::None),
        6 => (4, AccidentalKind::Sharp),
        7 => (5, AccidentalKind::None),
        8 => (5, AccidentalKind::Sharp),
        9 => (6, AccidentalKind::None),
        10 => (7, AccidentalKind::Flat),
        _ => (7, AccidentalKind::None),
    }
}
