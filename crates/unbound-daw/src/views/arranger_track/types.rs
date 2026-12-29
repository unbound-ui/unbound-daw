use unbound_daw_core::arranger_track::{
    ArrangerSection, ArrangerSectionId, ArrangerSectionKind, ArrangerTrackDocument,
};
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_ui::widgets::Draw2dColor;

pub const ARRANGER_LANE_HEIGHT_PX: f32 = 44.0;
pub const ARRANGER_BLOCK_INSET_Y_PX: f32 = 4.0;
pub const ARRANGER_EDGE_HANDLE_PX: f32 = 7.0;
pub const ARRANGER_MIN_BLOCK_WIDTH_PX: f32 = 24.0;

pub const fn arranger_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_ARRANGER_TRACK_PANEL: u64 = arranger_key("daw_arranger_track_panel");
pub const KEY_ARRANGER_TRACK_HEADER: u64 = arranger_key("daw_arranger_track_header");
pub const KEY_ARRANGER_TRACK_CANVAS: u64 = arranger_key("daw_arranger_track_canvas");
pub const KEY_ARRANGER_CONTEXT_STRIP: u64 = arranger_key("daw_arranger_context_strip");
pub const KEY_ARRANGER_ADD_BTN: u64 = arranger_key("daw_arranger_add_btn");
pub const KEY_ARRANGER_LOOP_BTN: u64 = arranger_key("daw_arranger_loop_btn");
pub const KEY_ARRANGER_DUPLICATE_BTN: u64 = arranger_key("daw_arranger_duplicate_btn");
pub const KEY_ARRANGER_CYCLE_KIND_BTN: u64 = arranger_key("daw_arranger_cycle_kind_btn");
pub const KEY_ARRANGER_DELETE_BTN: u64 = arranger_key("daw_arranger_delete_btn");
pub const KEY_ARRANGER_UNDO_BTN: u64 = arranger_key("daw_arranger_undo_btn");
pub const KEY_ARRANGER_REDO_BTN: u64 = arranger_key("daw_arranger_redo_btn");
pub const KEY_ARRANGER_KIND_BTN_BASE: u64 = arranger_key("daw_arranger_kind_btn");

pub const fn indexed_arranger_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangerHitTarget {
    SectionLeftEdge(ArrangerSectionId),
    SectionRightEdge(ArrangerSectionId),
    SectionBody(ArrangerSectionId),
    EmptyLane,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArrangerDragState {
    Reorder {
        section_id: ArrangerSectionId,
        origin_index: usize,
        pointer_x: f32,
        preview_target_index: usize,
        preview_insert_x: f32,
    },
    ResizeLeft {
        section_id: ArrangerSectionId,
        origin_start_tick: Tick,
        origin_duration_ticks: TickDuration,
        preview_start_tick: Tick,
        preview_duration_ticks: TickDuration,
    },
    ResizeRight {
        section_id: ArrangerSectionId,
        origin_start_tick: Tick,
        origin_duration_ticks: TickDuration,
        preview_duration_ticks: TickDuration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerTrackAction {
    SelectSection(Option<ArrangerSectionId>),
    AddSection {
        kind: ArrangerSectionKind,
        duration_bars: u64,
    },
    RenameSection {
        section_id: ArrangerSectionId,
        name: String,
    },
    CycleSectionKind(ArrangerSectionId),
    SetSectionKind {
        section_id: ArrangerSectionId,
        kind: ArrangerSectionKind,
    },
    LoopSection(ArrangerSectionId),
    DuplicateSection(ArrangerSectionId),
    DeleteSection(ArrangerSectionId),
    ReorderSection {
        section_id: ArrangerSectionId,
        target_index: usize,
    },
    ResizeSection {
        section_id: ArrangerSectionId,
        start_tick: Tick,
        duration_ticks: TickDuration,
    },
    OpenContextMenu(Option<ArrangerSectionId>),
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrangerLaneViewport {
    pub scroll_x_ticks: u64,
    pub pixels_per_tick: f32,
    pub ticks_per_bar: u64,
    pub canvas_width: f32,
    pub canvas_height: f32,
}

impl ArrangerLaneViewport {
    pub fn tick_to_x(self, tick: u64) -> f32 {
        (tick as f64 - self.scroll_x_ticks as f64) as f32 * self.pixels_per_tick.max(0.000_1)
    }

    pub fn x_to_tick(self, x: f32) -> u64 {
        let ppt = f64::from(self.pixels_per_tick.max(0.000_1));
        let raw = self.scroll_x_ticks as f64 + f64::from(x) / ppt;
        if raw <= 0.0 { 0 } else { raw.round() as u64 }
    }

    pub fn snap_tick_to_bar(self, tick: u64) -> u64 {
        let bar = self.ticks_per_bar.max(1);
        ((tick + bar / 2) / bar) * bar
    }
}

pub fn section_block_x_bounds(
    section: &ArrangerSection,
    viewport: ArrangerLaneViewport,
) -> (f32, f32) {
    let x0 = viewport.tick_to_x(section.start_tick.get());
    let x1 = viewport.tick_to_x(
        section
            .start_tick
            .get()
            .saturating_add(section.duration_ticks.get()),
    );
    (x0, x1.max(x0 + ARRANGER_MIN_BLOCK_WIDTH_PX))
}

pub fn hit_test_arranger_lane(
    document: &ArrangerTrackDocument,
    viewport: ArrangerLaneViewport,
    x: f32,
    y: f32,
) -> ArrangerHitTarget {
    if y < 0.0 || y > viewport.canvas_height {
        return ArrangerHitTarget::EmptyLane;
    }
    for section in &document.sections {
        let (x0, x1) = section_block_x_bounds(section, viewport);
        if x >= x0 && x <= x1 {
            let width = x1 - x0;
            let edge = ARRANGER_EDGE_HANDLE_PX.min(width * 0.25);
            if x - x0 <= edge {
                return ArrangerHitTarget::SectionLeftEdge(section.id);
            }
            if x1 - x <= edge {
                return ArrangerHitTarget::SectionRightEdge(section.id);
            }
            return ArrangerHitTarget::SectionBody(section.id);
        }
    }
    ArrangerHitTarget::EmptyLane
}

pub fn compute_reorder_preview(
    document: &ArrangerTrackDocument,
    viewport: ArrangerLaneViewport,
    pointer_x: f32,
) -> (usize, f32) {
    if document.sections.is_empty() {
        return (0, 0.0);
    }
    for (idx, section) in document.sections.iter().enumerate() {
        let (x0, x1) = section_block_x_bounds(section, viewport);
        let mid = (x0 + x1) * 0.5;
        if pointer_x < mid {
            return (idx, x0.clamp(1.0, (viewport.canvas_width - 2.0).max(1.0)));
        }
    }
    let last = &document.sections[document.sections.len() - 1];
    let (_, last_x1) = section_block_x_bounds(last, viewport);
    (
        document.sections.len() - 1,
        last_x1.clamp(1.0, (viewport.canvas_width - 2.0).max(1.0)),
    )
}

pub const fn section_palette_fill(color_index: u8, dark: bool) -> Draw2dColor {
    let rgba = match (color_index % 12, dark) {
        (0, true) => [28, 126, 144, 232],
        (0, false) => [42, 157, 178, 224],
        (1, true) => [46, 108, 196, 232],
        (1, false) => [59, 130, 224, 224],
        (2, true) => [116, 82, 196, 232],
        (2, false) => [136, 98, 220, 224],
        (3, true) => [212, 104, 42, 236],
        (3, false) => [232, 122, 52, 228],
        (4, true) => [186, 56, 118, 232],
        (4, false) => [212, 74, 138, 224],
        (5, true) => [42, 146, 96, 232],
        (5, false) => [52, 168, 112, 224],
        (6, true) => [110, 118, 132, 228],
        (6, false) => [132, 140, 156, 220],
        (7, true) => [188, 146, 36, 232],
        (7, false) => [212, 166, 44, 224],
        (8, true) => [186, 68, 68, 232],
        (8, false) => [212, 82, 82, 224],
        (9, true) => [54, 150, 150, 232],
        (9, false) => [66, 172, 172, 224],
        (10, true) => [146, 112, 64, 232],
        (10, false) => [168, 132, 78, 224],
        (_, true) => [92, 124, 176, 232],
        (_, false) => [108, 144, 200, 224],
    };
    Draw2dColor::Rgba(rgba)
}

pub const fn section_palette_accent(color_index: u8) -> Draw2dColor {
    let rgba = match color_index % 12 {
        0 => [92, 225, 245, 255],
        1 => [120, 184, 255, 255],
        2 => [186, 154, 255, 255],
        3 => [255, 178, 108, 255],
        4 => [255, 128, 190, 255],
        5 => [108, 234, 174, 255],
        6 => [196, 204, 218, 255],
        7 => [255, 218, 102, 255],
        8 => [255, 134, 134, 255],
        9 => [118, 238, 238, 255],
        10 => [232, 196, 134, 255],
        _ => [156, 194, 255, 255],
    };
    Draw2dColor::Rgba(rgba)
}
