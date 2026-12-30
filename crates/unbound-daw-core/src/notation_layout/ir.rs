use crate::notation_layout::input_contract::{
    AccidentalKind, ArticulationKind, BarlineStyle, ClefKind, DurationKind, DynamicMarking, PartId,
    SpelledPitch, TimeSignatureSpec, VoiceLane,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl LayoutRect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn overlap_area(self, other: Self) -> f32 {
        let ox = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let oy = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        ox * oy
    }

    pub fn intersects(self, other: Self) -> bool {
        self.overlap_area(other) > 0.0
    }

    pub fn contains_point(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedNotehead {
    pub note_id: u64,
    pub event_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub onset_ticks: u64,
    pub duration_kind: DurationKind,
    pub pitch: SpelledPitch,
    pub stem_direction: StemDirection,
    pub is_filled: bool,
    pub x: f32,
    pub y: f32,
    pub rect: LayoutRect,
    pub articulations: BTreeSet<ArticulationKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedAccidental {
    pub note_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub kind: AccidentalKind,
    pub column: u8,
    pub x: f32,
    pub y: f32,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedStem {
    pub event_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub direction: StemDirection,
    pub x: f32,
    pub y_start: f32,
    pub y_end: f32,
    pub length: f32,
    pub thickness: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedBeam {
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub beam_level: u8,
    pub x_start: f32,
    pub y_start: f32,
    pub x_end: f32,
    pub y_end: f32,
    pub slope: f32,
    pub thickness: f32,
    pub event_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedDot {
    pub note_id: u64,
    pub dot_index: u8,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedLedgerLine {
    pub part_id: PartId,
    pub staff_index: u8,
    pub bar_index: u32,
    pub x_start: f32,
    pub x_end: f32,
    pub y: f32,
    pub thickness: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedRest {
    pub event_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub duration_kind: DurationKind,
    pub dots: u8,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedTie {
    pub start_note_id: u64,
    pub end_note_id: Option<u64>,
    pub part_id: PartId,
    pub staff_index: u8,
    pub bar_index: u32,
    pub x_start: f32,
    pub y_start: f32,
    pub x_end: f32,
    pub y_end: f32,
    pub arch_up: bool,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedLyric {
    pub lyric_id: u64,
    pub part_id: PartId,
    pub voice: VoiceLane,
    pub bar_index: u32,
    pub text: String,
    pub hyphen_to_next: bool,
    pub extend_to_next: bool,
    pub anchor_x: f32,
    pub baseline_y: f32,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedChordSymbol {
    pub chord_id: u64,
    pub bar_index: u32,
    pub label: String,
    pub anchor_x: f32,
    pub baseline_y: f32,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedDynamic {
    pub event_id: u64,
    pub part_id: PartId,
    pub staff_index: u8,
    pub bar_index: u32,
    pub marking: DynamicMarking,
    pub x: f32,
    pub y: f32,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaffLineGroup {
    pub part_id: PartId,
    pub staff_index: u8,
    pub top_y: f32,
    pub x_start: f32,
    pub x_end: f32,
    pub line_spacing: f32,
    pub clef: ClefKind,
    pub key_fifths: i8,
    pub time_signature: TimeSignatureSpec,
    pub show_clef: bool,
    pub show_key_signature: bool,
    pub show_time_signature: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedMeasure {
    pub bar_index: u32,
    pub part_id: PartId,
    pub rect: LayoutRect,
    pub barline_left_x: f32,
    pub barline_right_x: f32,
    pub barline_left: BarlineStyle,
    pub barline_right: BarlineStyle,
    pub noteheads: Vec<PlacedNotehead>,
    pub accidentals: Vec<PlacedAccidental>,
    pub stems: Vec<PlacedStem>,
    pub beams: Vec<PlacedBeam>,
    pub dots: Vec<PlacedDot>,
    pub ledger_lines: Vec<PlacedLedgerLine>,
    pub rests: Vec<PlacedRest>,
    pub ties: Vec<PlacedTie>,
    pub lyrics: Vec<PlacedLyric>,
    pub chords: Vec<PlacedChordSymbol>,
    pub dynamics: Vec<PlacedDynamic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedSystem {
    pub system_index: usize,
    pub page_index: usize,
    pub rect: LayoutRect,
    pub bar_indices: Vec<u32>,
    pub staff_lines: Vec<StaffLineGroup>,
    pub measures: Vec<EngravedMeasure>,
    pub justified_width: f32,
    pub target_width: f32,
    pub is_last_system: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedPage {
    pub page_index: usize,
    pub width: f32,
    pub height: f32,
    pub system_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitTargetKind {
    Notehead,
    Rest,
    Lyric,
    ChordSymbol,
    Measure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitTarget {
    pub target_id: u64,
    pub kind: HitTargetKind,
    pub part_id: PartId,
    pub bar_index: u32,
    pub page_index: usize,
    pub system_index: usize,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngravedScore {
    pub pages: Vec<EngravedPage>,
    pub systems: Vec<EngravedSystem>,
    pub measure_rects: BTreeMap<u32, LayoutRect>,
    pub hit_targets: Vec<HitTarget>,
}

impl EngravedScore {
    pub fn hit_test(&self, page_index: usize, px: f32, py: f32) -> Option<&HitTarget> {
        self.hit_targets
            .iter()
            .rev()
            .find(|t| t.page_index == page_index && t.rect.contains_point(px, py))
    }
}
