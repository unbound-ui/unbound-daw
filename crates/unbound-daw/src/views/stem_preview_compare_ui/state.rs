use crate::views::studio_theme::DawThemeId;

pub const MAX_PREVIEW_COMPARE_PRIMITIVES: usize = 950;
pub const MAX_VISIBLE_PREVIEW_REGIONS: usize = 16;
pub const MAX_VISIBLE_SNAPSHOT_ITEMS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareSlotTab {
    BypassDry,
    SlotA,
    SlotB,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewRegionStrip {
    pub region_id: u64,
    pub start_ratio: f32,
    pub end_ratio: f32,
    pub gain_db: f32,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotIndicatorItem {
    pub snapshot_id: u64,
    pub label: String,
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemPreviewCompareViewModel {
    pub active_slot: CompareSlotTab,
    pub can_undo: bool,
    pub can_redo: bool,
    pub region_strips: Vec<PreviewRegionStrip>,
    pub snapshots: Vec<SnapshotIndicatorItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompareRenderStats {
    pub primitive_count: usize,
    pub rendered_regions: usize,
    pub rendered_snapshots: usize,
    pub theme_id: DawThemeId,
}

impl Default for StemPreviewCompareViewModel {
    fn default() -> Self {
        Self {
            active_slot: CompareSlotTab::SlotA,
            can_undo: false,
            can_redo: false,
            region_strips: Vec::new(),
            snapshots: Vec::new(),
        }
    }
}

#[must_use]
pub fn normalize_region_span(start_ratio: f32, end_ratio: f32) -> (f32, f32) {
    let s = if start_ratio.is_finite() {
        start_ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let e = if end_ratio.is_finite() {
        end_ratio.clamp(0.0, 1.0)
    } else {
        s
    };
    if e < s { (e, s) } else { (s, e) }
}

#[must_use]
pub fn normalize_gain_ratio(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return 0.0;
    }
    ((gain_db.clamp(-60.0, 12.0) + 60.0) / 72.0).clamp(0.0, 1.0)
}
