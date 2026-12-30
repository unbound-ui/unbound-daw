use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_ui::math::Rect;

use crate::views::a11y_visual_guard::copy::{
    COPY_HIT_KIND_BUTTON, COPY_HIT_KIND_CUSTOM, COPY_HIT_KIND_FADER_THUMB,
    COPY_HIT_KIND_RESIZE_HANDLE, COPY_HIT_KIND_SPLITTER, COPY_HIT_KIND_TAB_ITEM,
    COPY_HIT_KIND_TRACK_CONTROL, COPY_SAMPLE_BOTTOM_HANDLE, COPY_SAMPLE_COMPACT_MUTE,
    COPY_SAMPLE_MIXER_FADER, COPY_SAMPLE_SPLITTER_LEFT, COPY_SAMPLE_SPLITTER_RIGHT,
    COPY_SAMPLE_TRANSPORT_PLAY,
};

pub const MIN_HIT_TARGET_PX: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitTargetKind {
    Button,
    Splitter,
    ResizeHandle,
    TrackControl,
    FaderThumb,
    TabItem,
    Custom,
}

impl HitTargetKind {
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Button => COPY_HIT_KIND_BUTTON,
            Self::Splitter => COPY_HIT_KIND_SPLITTER,
            Self::ResizeHandle => COPY_HIT_KIND_RESIZE_HANDLE,
            Self::TrackControl => COPY_HIT_KIND_TRACK_CONTROL,
            Self::FaderThumb => COPY_HIT_KIND_FADER_THUMB,
            Self::TabItem => COPY_HIT_KIND_TAB_ITEM,
            Self::Custom => COPY_HIT_KIND_CUSTOM,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitTargetCandidate {
    pub id: String,
    pub label: String,
    pub kind: HitTargetKind,
    pub visual_rect: Rect,
}

impl HitTargetCandidate {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        kind: HitTargetKind,
        visual_rect: Rect,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            visual_rect,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitTargetAuditEntry {
    pub id: String,
    pub label: String,
    pub kind: HitTargetKind,
    pub visual_rect: Rect,
    pub expanded_rect: Rect,
    pub width_deficit_px: f32,
    pub height_deficit_px: f32,
    pub passed: bool,
    pub needs_expansion: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitTargetAuditReport {
    pub min_target_px: f32,
    pub entries: Vec<HitTargetAuditEntry>,
    pub total_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub expanded_count: usize,
    pub failures_by_kind: BTreeMap<HitTargetKind, usize>,
}

impl HitTargetAuditReport {
    #[must_use]
    pub fn all_visual_passed(&self) -> bool {
        self.failed_count == 0
    }

    #[must_use]
    pub fn all_expanded_compliant(&self) -> bool {
        self.entries.iter().all(|entry| {
            entry.expanded_rect.size.x >= self.min_target_px
                && entry.expanded_rect.size.y >= self.min_target_px
        })
    }

    #[must_use]
    pub fn pass_rate_percent(&self) -> f32 {
        if self.total_count == 0 {
            100.0
        } else {
            (self.passed_count as f32 * 100.0) / (self.total_count as f32)
        }
    }

    #[must_use]
    pub fn violations(&self) -> Vec<&HitTargetAuditEntry> {
        self.entries.iter().filter(|entry| !entry.passed).collect()
    }
}

#[must_use]
pub fn compute_expanded_hit_rect(
    visual: Rect,
    min_size_px: f32,
    clamp_bounds: Option<Rect>,
) -> Rect {
    let min_dim = min_size_px.max(1.0);
    let target_w = visual.size.x.max(min_dim);
    let target_h = visual.size.y.max(min_dim);
    let center_x = visual.origin.x + visual.size.x * 0.5;
    let center_y = visual.origin.y + visual.size.y * 0.5;

    let mut x = center_x - target_w * 0.5;
    let mut y = center_y - target_h * 0.5;
    let mut w = target_w;
    let mut h = target_h;

    if let Some(bounds) = clamp_bounds {
        let max_w = bounds.size.x.max(0.0);
        let max_h = bounds.size.y.max(0.0);
        if w > max_w {
            w = max_w;
        }
        if h > max_h {
            h = max_h;
        }
        let min_x = bounds.origin.x;
        let max_x = bounds.origin.x + (max_w - w).max(0.0);
        let min_y = bounds.origin.y;
        let max_y = bounds.origin.y + (max_h - h).max(0.0);
        x = x.clamp(min_x, max_x);
        y = y.clamp(min_y, max_y);
    }

    Rect::new(x, y, w, h)
}

#[must_use]
pub fn audit_hit_targets(
    candidates: &[HitTargetCandidate],
    clamp_bounds: Option<Rect>,
) -> HitTargetAuditReport {
    audit_hit_targets_with_min(candidates, MIN_HIT_TARGET_PX, clamp_bounds)
}

#[must_use]
pub fn audit_hit_targets_with_min(
    candidates: &[HitTargetCandidate],
    min_target_px: f32,
    clamp_bounds: Option<Rect>,
) -> HitTargetAuditReport {
    let mut entries = Vec::with_capacity(candidates.len());
    let mut passed_count = 0usize;
    let mut failed_count = 0usize;
    let mut expanded_count = 0usize;
    let mut failures_by_kind: BTreeMap<HitTargetKind, usize> = BTreeMap::new();

    for candidate in candidates {
        let width_deficit = (min_target_px - candidate.visual_rect.size.x).max(0.0);
        let height_deficit = (min_target_px - candidate.visual_rect.size.y).max(0.0);
        let passed = width_deficit <= 0.0 && height_deficit <= 0.0;
        let expanded_rect = if passed {
            candidate.visual_rect
        } else {
            compute_expanded_hit_rect(candidate.visual_rect, min_target_px, clamp_bounds)
        };

        if passed {
            passed_count += 1;
        } else {
            failed_count += 1;
            expanded_count += 1;
            *failures_by_kind.entry(candidate.kind).or_insert(0) += 1;
        }

        entries.push(HitTargetAuditEntry {
            id: candidate.id.clone(),
            label: candidate.label.clone(),
            kind: candidate.kind,
            visual_rect: candidate.visual_rect,
            expanded_rect,
            width_deficit_px: width_deficit,
            height_deficit_px: height_deficit,
            passed,
            needs_expansion: !passed,
        });
    }

    HitTargetAuditReport {
        min_target_px,
        total_count: entries.len(),
        passed_count,
        failed_count,
        expanded_count,
        failures_by_kind,
        entries,
    }
}

#[must_use]
pub fn default_workspace_hit_target_samples() -> Vec<HitTargetCandidate> {
    vec![
        HitTargetCandidate::new(
            "splitter_left",
            COPY_SAMPLE_SPLITTER_LEFT,
            HitTargetKind::Splitter,
            Rect::new(220.0, 48.0, 6.0, 520.0),
        ),
        HitTargetCandidate::new(
            "splitter_right",
            COPY_SAMPLE_SPLITTER_RIGHT,
            HitTargetKind::Splitter,
            Rect::new(1040.0, 48.0, 6.0, 520.0),
        ),
        HitTargetCandidate::new(
            "bottom_drawer_handle",
            COPY_SAMPLE_BOTTOM_HANDLE,
            HitTargetKind::ResizeHandle,
            Rect::new(226.0, 540.0, 814.0, 3.0),
        ),
        HitTargetCandidate::new(
            "track_mute_compact",
            COPY_SAMPLE_COMPACT_MUTE,
            HitTargetKind::TrackControl,
            Rect::new(12.0, 88.0, 18.0, 18.0),
        ),
        HitTargetCandidate::new(
            "transport_play",
            COPY_SAMPLE_TRANSPORT_PLAY,
            HitTargetKind::Button,
            Rect::new(320.0, 10.0, 32.0, 28.0),
        ),
        HitTargetCandidate::new(
            "mixer_fader_thumb",
            COPY_SAMPLE_MIXER_FADER,
            HitTargetKind::FaderThumb,
            Rect::new(64.0, 600.0, 26.0, 24.0),
        ),
    ]
}
